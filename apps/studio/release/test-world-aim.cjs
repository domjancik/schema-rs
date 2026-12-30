const assert=require('node:assert/strict')
module.exports=async function worldAim(page,base){
 const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
 const tap=async key=>{
  const hit=await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key===k),key)
  const {x,y,w,h}=(await hit.jsonValue()).r
  await page.mouse.click(x+w/2,y+h/2)
  const {frame}=await state()
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
 }
 const send=async text=>{
  await tap('stagehand:prompt')
  await page.keyboard.type(text)
  await page.keyboard.press('Enter')
 }
 const requests=[]
 await page.addInitScript(()=>sessionStorage.setItem('temple.invite','d'.repeat(32)))
 await page.route('**/api/stagehand',async route=>{
  const {context}=route.request().postDataJSON()
  requests.push(context)
  const y=context.grid.floorY
  const actions=[{op:'place',name:'Raised cube',kind:'box',position:[2,y+1.5,-3],scale:[2,2,2]}]
  for(const [x,z] of [[4,0],[-4,0],[0,4],[0,-4]])
   actions.push({op:'addLight',position:[2+x,y,-3+z],aimAt:[2,y+2.7,-3],angle:35})
  await route.fulfill({json:{reply:'Aim at center',actions:requests.length===1?actions:[]}})
 })
 await page.goto(base+'?workspace=build&inspect=motion')
 await tap('stagehand:ai')
 const before=await state()
 await send('Aim four ground lights at a raised cube')
 await tap('stagehand:once')
 assert.equal((await state()).commands,before.commands)
 await tap('stagehand:apply')
 assert.equal((await state()).commands,before.commands+1)
 await Promise.all([page.waitForResponse(response=>response.url().endsWith('/api/stagehand')),send('Check the beam directions')])
 const after=requests[1]
 assert.equal(after.aimAt,true)
 const center=after.objects.find(o=>o.name==='Raised cube').placementBounds.center
 const lights=after.fixtures.filter(f=>!requests[0].fixtures.some(a=>a.id===f.id))
 assert.equal(lights.length,4)
 for(const f of lights){
  const delta=center.map((v,i)=>v-f.position[i])
  assert.ok(f.beamDirection[1]>0)
  assert.ok(delta.every((v,i)=>Math.abs(v/Math.hypot(...delta)-f.beamDirection[i])<1e-5))
 }
 // A network response can arrive before the Studio frame accepts the reply.
 await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:reuse:1'))
 await tap('stagehand:undo')
 await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).scene.fixtures.length===n,before.scene.fixtures.length)
 assert.equal((await state()).scene.fixtures.length,before.scene.fixtures.length)
}
