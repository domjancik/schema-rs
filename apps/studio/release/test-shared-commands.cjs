// Use real planner and Studio. Substitute only the model, never a live invite.
const assert=require('node:assert/strict')
const {plan}=require('./cloud/stagehand.cjs')
module.exports=async function sharedCommands(page,base){
 const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
 const render=async()=>page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,(await state()).frame)
 const hit=async key=>{
  await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.some(h=>h.key===k),key,{timeout:15000})
  return (await state()).hits.find(h=>h.key===key).r
 }
 const tap=async key=>{
  const {x,y,w,h}=await hit('stagehand:'+key)
  await page.mouse.click(x+w/2,y+h/2)
  await render()
 }
 const turns=[
  ['Save the current animation as a Look',{op:'studio',command:'look.capture',name:'Before'}],
  ['Make it feel underwater',{op:'tint',ids:'all',color:'#0088ff'}],
  ['way darker, expose a global parameter for me to tweak the brightness',{op:'studio',command:'dimming.master',value:0.12}],
  ['What is the master now?',null],
  ['And after undo?',null],
  ['Show the master at 70% and a separate brightness control for the first two lamps','pair']
 ]
 let failure
 const received=[]
 await page.route('**/api/stagehand',async route=>{
  try{
   const body=route.request().postDataJSON()
   const [prompt,action]=turns[received.length]
   assert.equal(body.prompt,prompt)
   assert.equal(body.context.studioCommands,1)
   received.push(body.context.master)
   const actions=action==='pair'?[
    {op:'studio',command:'dimming.master',value:.7},
    {op:'studio',command:'control.group',ids:body.context.lightingTargets.slice(0,2),name:'Front',value:.6}
   ]:action?[action]:[]
   const result={reply:action?'Preview change':'Read current level',actions}
   const json=await plan(body,{apiKey:'dummy',model:'unit',fetchImpl:async()=>({ok:true,json:async()=>({
    status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(result)}]}]
   })})})
   await route.fulfill({json})
  }catch(e){failure=e;await route.fulfill({json:{error:'Test proposal failed'}})}
 })
 await page.addInitScript(()=>sessionStorage.setItem('temple.invite','offline'.padEnd(32,'0')))
 await page.goto(base+'?workspace=temple&inspect=motion')
 await tap('ai')
 const initial=(await state()).commands
 async function ask(i){
  await tap('prompt')
  await page.keyboard.type(turns[i][0])
  await render()
  const response=page.waitForResponse('**/api/stagehand')
  await page.keyboard.press('Enter')
  if(i===0&&await page.evaluate(()=>document.querySelector('script[src="./sharing.js"]')?.dataset.recording==='30'))
   await page.getByRole('button',{name:'Continue and send'}).click()
  await response
  if(failure)throw failure
  await render()
 }
 for(let i=0;i<3;i++){
  await ask(i)
  await hit('stagehand:apply')
  if(i===2){
   const {x,y,w,h}=await hit('slider:stagehand:master')
   await page.mouse.move(x+w*.12,y+h/2)
   await page.mouse.down()
   await page.mouse.move(x+w*.5,y+h/2,{steps:5})
   await page.mouse.up()
   await render()
  }
  assert.equal((await state()).commands,initial+i)
  await tap('apply')
  assert.equal((await state()).commands,initial+i+1)
 }
 await ask(3)
 assert(Math.abs(received[3]-.5)<.04,JSON.stringify(received))
 await tap('undo')
 assert.equal((await state()).commands,initial+2)
 await ask(4)
 assert.equal(received[4],received[0])
 await ask(5)
 await hit('slider:stagehand:group')
 await tap('card:0')
 await hit('slider:stagehand:master')
 await tap('card:1')
 await hit('slider:stagehand:group')
 const tool=async op=>{
  const key=(await state()).hits.find(h=>h.key.startsWith('stagehand:deck:'+op+':'))?.key
  assert(key,'Missing card tool '+op)
  await tap(key.slice('stagehand:'.length))
 }
 await tool('collapse')
 assert(!(await state()).hits.some(h=>h.key==='slider:stagehand:group'))
 await tool('collapse')
 await hit('slider:stagehand:group')
 await tool('pin')
 await tap('card:1')
 await hit('slider:stagehand:master')
 await tool('left')
 await tap('card:1')
 await hit('slider:stagehand:group')
 await tool('promote')
 await tool('dismiss')
 await hit('slider:stagehand:master')
 assert(!(await state()).hits.some(h=>h.key==='stagehand:card:1'))
 assert.equal((await state()).commands,initial+2)
 await tap('apply')
 assert.equal((await state()).commands,initial+3)
 await tap('undo')
 assert.equal((await state()).commands,initial+2)
}
