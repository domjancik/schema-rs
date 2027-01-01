// Capture-only mobile workspace. No network or model requests.
const assert=require('node:assert/strict')
module.exports=async function sheet(page,base){
 const read=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
 const hit=async key=>{
  const handle=await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key===k),key,{timeout:8000})
  return (await handle.jsonValue()).r
 }
 const tap=async key=>{
  const {x,y,w,h}=await hit(key)
  await page.touchscreen.tap(x+w/2,y+h/2)
  const {frame}=await read()
  await page.waitForFunction(f=>JSON.parse(document.querySelector('#studio').dataset.state).frame>f+2,frame)
 }
 await page.goto(base+'?workspace=temple&inspect=motion')
 await tap('phoneassistant')
 const before=(await read()).commands
 const split=await hit('bar:0')
 await tap('bar:0')
 assert((await hit('bar:0')).y<split.y)
 await tap('bar:0')
 assert((await hit('bar:0')).y>split.y)
 await tap('stagehand:prompt')
 await page.keyboard.type('Make the selected lights turn slowly from amber to blue')
 await page.setViewportSize({width:390,height:470})
 await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:prompt'&&h.r.y+h.r.h<=470))
 assert((await hit('stagehand:prompt')).h>=44)
 await page.setViewportSize({width:390,height:844})
 await hit('bar:0')
 await tap('stagehand:ai')
 assert(!(await read()).hits.some(h=>h.key==='cloud:invite'))
 await tap('stagehand:controls')
 await hit('menu:cloud:invite')
 await tap('menu:stagehand:local')
 await tap('phoneassistant')
 await hit('orbit')
 assert.equal((await read()).commands,before)
}
