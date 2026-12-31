const assert=require('node:assert/strict')
const {plan}=require('./cloud/stagehand.cjs')

module.exports=async function savedJourney(page,base){
  let turn=0,failure
  await page.addInitScript(()=>sessionStorage.setItem('temple.invite','offline'.padEnd(32,'0')))
  await page.route('**/api/stagehand',async route=>{
    try{
      const body=route.request().postDataJSON()
      const fixture=body.context.lightingTargets
      assert.equal(body.context.savedStacks,1)
      assert(Array.isArray(body.savedCatalog.items))
      const first=body.savedCatalog.items.find(x=>x.name==='Test fireflies')
      const targets=fixture.slice(1,5).map(fixture=>({fixture,layer:1}))
      assert.equal(targets.length,4)
      if(turn===0)assert(!first)
      else assert(first)
      if(turn>1)assert.equal(first.uses.length,turn===2?4:0)
      const actions=turn===0?[{op:'studio',command:'saved.save',name:'Test fireflies',targets:[{fixture:fixture[0],layer:1}]}]:
        turn===1?[{op:'studio',command:'saved.link',id:first.id,targets}]:[]
      const answer={reply:actions.length?'Review saved stack changes':'Checked linked fixtures',actions}
      const json=await plan(body,{apiKey:'dummy',model:'unit',fetchImpl:async()=>({ok:true,json:async()=>({
        status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(answer)}]}]
      })})})
      turn++
      await route.fulfill({json})
    }catch(e){failure=e;await route.fulfill({json:{error:'Offline validation failed'}})}
  })
  await page.goto(base+'?workspace=temple&inspect=motion')
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const frame=async()=>page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+2,(await state()).frame)
  async function tap(key){
    const hit=await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key==='stagehand:'+k),key,{timeout:12000})
    const {x,y,w,h}=(await hit.jsonValue()).r
    await page.mouse.click(x+w/2,y+h/2,{delay:65})
    await frame()
  }
  async function ask(text){
    await tap('prompt')
    await page.keyboard.type(text)
    await frame()
    const reply=page.waitForResponse('**/api/stagehand',{timeout:12000})
    await page.keyboard.press('Enter')
    if(!turn&&await page.evaluate(()=>document.querySelector('script[src="./sharing.js"]')?.dataset.recording==='30'))
      await page.getByRole('button',{name:'Continue and send'}).click()
    await reply
    if(failure)throw failure
    await frame()
  }
  await tap('ai')
  const before=(await state()).commands
  await ask('Save the first lamp animation as Test fireflies')
  assert.equal((await state()).commands,before)
  await tap('apply')
  await ask('Use that as a shared stack on the next four lamps')
  assert.equal((await state()).commands,before+1)
  await tap('apply')
  assert.equal((await state()).commands,before+2)
  await ask('How many linked lights use it?')
  await tap('undo')
  assert.equal((await state()).commands,before+1)
  await ask('And now?')
  assert.equal(turn,4)
}
