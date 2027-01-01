// Only the provider response is scripted. Studio evaluates the real proposed lamps.
const assert=require('node:assert/strict')
module.exports=async function liveDraft(page,base,palette=false){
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
 await page.route('**/api/stagehand',async route=>{
  const body=route.request().postDataJSON()
  const {context}=body
  if(actions==='clear'){
   const physical=context.fixtures.filter(f=>!f.virtual)
   const helpers=context.fixtures.filter(f=>f.virtual)
   actions=[...context.objects.filter(o=>!o.fixture).map(o=>({op:'removeObject',id:o.id})),
    ...physical.map(f=>({op:'removeLight',id:f.id})),
    {op:'removeSources',sources:helpers.map(f=>f.id)}]
  }
  const answer={reply:'Review',actions}
  if(palette&&actions.some(a=>a.command==='saved.share')){
   const json=await require('./cloud/stagehand.cjs').plan(body,{apiKey:'dummy',model:'unit',fetchImpl:async()=>({ok:true,json:async()=>({
    status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(answer)}]}]
   })})})
   return route.fulfill({json})
  }
  return route.fulfill({json:answer})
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
 if(palette){
  const id=ids[0], layer=1
  const anchor={id,layer,node:1,property:'Fader'}
  const tree={behavior:'Combine.Select',properties:{Mode:10,Fader:0},inputs:
   ['#ffb466','#ff0000'].map(Color=>({behavior:'Create.Color',properties:{Color}}))}
  actions=[
   {op:'block',action:'remove',ids:[id],layer:1,node:1,behavior:'Modify.Color.Dim'},
   {op:'block',action:'remove',ids:[id],layer:1,node:2,behavior:'Create.Color'},
   {op:'block',action:'remove',ids:[id],layer:1,node:3,behavior:'Create.Position'},
   {op:'block',action:'createTree',ids:[id],layer,tree},
   {op:'studio',command:'parameter.expose',...anchor},
   {op:'studio',command:'saved.share',name:'Festival palette',targets:ids.map(fixture=>({fixture,layer}))},
   {op:'studio',command:'surface.shared',name:'Palette',targets:[anchor],states:[{label:'Warm',value:0},{label:'Red',value:1}]}
  ]
  if(palette==='bool'){
   const property='Dim by incoming value'
   actions[3].tree={behavior:'Create.Color',properties:{Color:'#ffffff',[property]:false},inputs:[{behavior:'Create.Value',properties:{Value:.1}}]}
   actions[4].property=property
   actions[6]={op:'studio',command:'surface.shared',name:'Dim',targets:[{...anchor,property}]}
   await send('One actual dim toggle on all five linked lights')
   const click=async prefix=>{
    const h=await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio').dataset.state).hits.find(h=>h.key.startsWith(k)),prefix,{timeout:8000})
    const {x,y,w,h:height}=(await h.jsonValue()).r
    await page.mouse.click(x+w/2,y+height/2,{delay:70})
   }
   await levels(.98,1)
   for(const on of [true,false,true]){
    await click('stagehand:shared-typed:')
    await levels(...(on?[.09,.11]:[.98,1]))
   }
   assert.equal((await read()).commands,before.commands+1)
   await tap('apply')
   await levels(.09,.11)
   assert.equal((await read()).commands,before.commands+2)
   await click('reuse:definition:')
   await click('instrument:value:')
   await levels(.98,1)
   await tap('undo')
   await levels(.09,.11)
   await click('widgets')
   await click('menu:open:Event input')
   await click('event:surface:toggle')
   await click('event:surface:page:0')
   await click('instrument:widget:')
   await levels(.98,1)
   await click('instrument:widget:')
   await levels(.09,.11)
   assert.equal((await read()).commands,before.commands+4)
   await tap('undo')
   await levels(.98,1)
   await tap('undo')
   await levels(.09,.11)
   await tap('undo')
   await levels(.74,.76)
   return
  }
  await send('Give the five spots a single linked Warm or Red switch')
  const track=await hit('slider:stagehand:shared')
  const check=red=>page.waitForFunction(({ids,red})=>{
   const scene=JSON.parse(document.querySelector('#studio').dataset.state).scene
   return ids.every(id=>{
    const [point,[r,g,b]]=scene.fixtures.find(f=>f.id===id).pixels[0]
    return Math.abs(point[0]-(ids.indexOf(id)-2))<.01&&r>.5&&(red?g<.03&&b<.03:g>.2&&g<.9&&b>.04&&b<.55)
   })
  },{ids,red},{timeout:6000})
  await check(false)
  for(const red of [true,false,true]){
   await page.mouse.click(track.x+track.w*(red?.8:.2),track.y+track.h/2,{delay:70})
   await check(red)
  }
  assert.equal((await read()).commands,before.commands+1)
  await tap('apply')
  await check(true)
  assert.equal((await read()).commands,before.commands+2)
  const toggle=(await read()).hits.find(h=>h.key.startsWith('reuse:definition:'))
  assert(toggle,'Inspector offers Edit definition')
  await page.mouse.click(toggle.r.x+toggle.r.w/2,toggle.r.y+toggle.r.h/2,{delay:65})
  const fader=(await read()).hits.find(h=>h.key.startsWith('slider:public:')).r
  await page.mouse.move(fader.x+fader.w*.94,fader.y+fader.h/2)
  await page.mouse.down()
  await page.mouse.move(fader.x+1,fader.y+fader.h/2,{steps:9})
  await check(false)
  await page.mouse.up()
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).commands===n,before.commands+3,{timeout:4000})
  await tap('undo')
  await check(true)
  await tap('undo')
  await levels(.5,1)
  return
 }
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
