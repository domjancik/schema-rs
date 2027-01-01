// Only the provider response is scripted. Studio evaluates the real proposed lamps.
const assert=require('node:assert/strict')
module.exports=async function liveDraft(page,base){
 const read=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
 const hit=async key=>(await (await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key===k),key,{timeout:7000})).jsonValue()).r
 async function tap(key){
  const {x,y,w,h}=await hit('stagehand:'+key)
  await page.mouse.click(x+w/2,y+h/2,{delay:55})
  await page.waitForFunction(f=>JSON.parse(document.querySelector('#studio').dataset.state).frame>f+2,(await read()).frame)
 }
 const ids=[]
 const levels=async (lo,hi)=>page.waitForFunction(({ids,lo,hi})=>{
  const {scene}=JSON.parse(document.querySelector('#studio').dataset.state)
  return ids.every(id=>{
   const f=scene.fixtures.find(f=>f.id===id)
   const x=f?.pixels[0]?.[1][0]
   return f?.captured&&x>=lo&&x<=hi
  })
 },{ids,lo,hi},{timeout:5000})
 let actions=[]
 await page.addInitScript(()=>sessionStorage.setItem('temple.invite','offline'.padEnd(32,'0')))
 await page.route('**/api/stagehand',route=>{
  const {context}=route.request().postDataJSON()
  if(actions==='clear'){
   const physical=context.fixtures.filter(f=>!f.virtual)
   const helpers=context.fixtures.filter(f=>f.virtual)
   actions=[...context.objects.filter(o=>!o.fixture).map(o=>({op:'removeObject',id:o.id})),
    ...physical.map(f=>({op:'removeLight',id:f.id})),
    {op:'removeSources',sources:helpers.map(f=>f.id)}]
  }
  return route.fulfill({json:{reply:'Review',actions}})
 })
 await page.goto(base+'?workspace=temple&inspect=motion')
 await tap('ai')
 await require('./accept-test-recording.cjs')(page)
 const before=await read()
 const original=before.scene.fixtures.map(f=>f.id)
 const send=async text=>{
  await tap('prompt')
  await page.keyboard.type(text)
  await page.keyboard.press('Enter')
 }
 actions=Array.from({length:5},(_,i)=>({op:'addLight',position:[i-2,4,0],angle:41}))
 await send('Add five spotlights')
 await tap('once')
 await hit('stagehand:apply')
 ids.push(...(await read()).scene.fixtures.map(f=>f.id).filter(id=>!original.includes(id)))
 assert.equal(ids.length,5)
 await levels(.01,1)
 assert.equal((await read()).commands,before.commands)
 await tap('apply')
 const targets=ids.map(id=>({id,layer:1,node:1,property:'Value'}))
 actions=[{op:'studio',command:'surface.shared',name:'Five spots',targets}]
 await send('Give me one shared fade control for these five lamps')
 const {x,y,w,h}=await hit('slider:stagehand:shared')
 await page.mouse.move(x+w*.75,y+h/2)
 await page.mouse.down()
 await page.mouse.move(x+w*.12,y+h/2,{steps:6})
 await levels(0,.4)
 await page.mouse.move(x+w*.96,y+h/2,{steps:6})
 await levels(.55,1)
 assert.equal((await read()).commands,before.commands+1)
 await page.mouse.up()
 await tap('apply')
 assert.equal((await read()).commands,before.commands+2)
 await tap('undo')
 assert.equal((await read()).commands,before.commands+1)
 await tap('undo')
 assert.deepEqual((await read()).scene.fixtures.map(f=>f.id),original)
 actions='clear'
 await send('Clear the entire scene including the unused controllers')
 await tap('once')
 assert.equal((await read()).scene.fixtures.length,0)
 await tap('apply')
 assert.equal((await read()).scene.fixtures.length,0)
 assert.equal((await read()).commands,before.commands+1)
 await tap('undo')
 assert.deepEqual((await read()).scene.fixtures.map(f=>f.id),original)
}
