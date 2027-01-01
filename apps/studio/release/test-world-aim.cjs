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
 // Use the real access handlers. Only storage and the model are disposable.
 const store=require('./cloud/test-store.cjs')()
 const code='test-world-aim-admin'
 const env={COMMANDER_ADMIN_CODE:code,OPENAI_API_KEY:'test-only'}
 const admin=store.requestFor(require('./cloud/invites.cjs').createHandler(store.blob,env))
 const issued=await admin({action:'invite',code,limit:4})
 assert.equal(issued.code,200)
 const {invite}=issued.data
 const requests=[],statuses=[]
 const authorize=store.requestFor(require('./cloud/access.cjs').createHandler(store.blob,env,async payload=>{
  assert(!JSON.stringify(payload).includes(invite))
  const {context}=payload
  requests.push(context)
  const y=context.grid.floorY
  const actions=[{op:'place',name:'Raised cube',kind:'box',position:[2,y+1.5,-3],scale:[2,2,2]}]
  for(const [x,z] of [[4,0],[-4,0],[0,4],[0,-4]])
   actions.push({op:'addLight',position:[2+x,y,-3+z],aimAt:[2,y+2.7,-3],angle:35})
  const refine=requests.length===2?context.fixtures
    .filter(f=>!requests[0].fixtures.some(a=>a.id===f.id))
    .map(f=>({op:'light',id:f.id,angle:22})):[]
  return {reply:'Aim at center',actions:requests.length===1?actions:refine}
 }))
 await page.route('**/api/stagehand',async route=>{
  const response=await authorize(route.request().postDataJSON())
  statuses.push(response.code)
  await route.fulfill({status:response.code,json:response.data})
 })
 await page.goto(base+'?workspace=build&inspect=motion#invite='+invite)
 await tap('stagehand:ai')
 await require('./accept-test-recording.cjs')(page)
 assert(!page.url().includes(invite))
 const before=await state()
 await send('Aim four ground lights at a raised cube')
 await tap('stagehand:once')
 assert.equal((await state()).commands,before.commands)
 const rendered=async n=>page.waitForFunction(({n,old})=>{
  const {scene}=JSON.parse(document.querySelector('#studio').dataset.state)
  const added=scene.fixtures.filter(f=>!old.includes(f.id))
  return added.length===n&&added.every(f=>f.captured&&f.pixels.some(([,rgb])=>rgb.some(c=>c>0)))
 },{n,old:before.scene.fixtures.map(f=>f.id)},{timeout:8000})
 await rendered(4)
 await tap('stagehand:original')
 await rendered(0)
 await tap('stagehand:preview')
 await rendered(4)
 assert.equal((await state()).commands,before.commands)
 await Promise.all([page.waitForResponse(response=>response.url().endsWith('/api/stagehand')),send('Narrow those four beams to 22 degrees')])
 const draft=requests[1]
 assert.equal(draft.pending,true)
 const proposed=draft.fixtures.filter(f=>!requests[0].fixtures.some(a=>a.id===f.id))
 assert.equal(proposed.length,4)
 assert.ok(proposed.every(f=>f.angle===35))
 const cube=draft.objects.find(o=>o.name==='Raised cube')
 assert.ok(cube.placementBounds.center[1]>draft.grid.floorY)
 await tap('stagehand:once')
 assert.equal((await state()).commands,before.commands)
 await tap('stagehand:apply')
 assert.equal((await state()).commands,before.commands+1)
 await Promise.all([page.waitForResponse(response=>response.url().endsWith('/api/stagehand')),send('Check the beam directions')])
 const after=requests[2]
 assert.equal(after.pending,false)
 assert.equal(after.aimAt,true)
 const center=after.objects.find(o=>o.name==='Raised cube').placementBounds.center
 const lights=after.fixtures.filter(f=>!requests[0].fixtures.some(a=>a.id===f.id))
 assert.equal(lights.length,4)
 assert.deepEqual(lights.map(f=>f.id),proposed.map(f=>f.id))
 assert.deepEqual(after.objects.find(o=>o.id===cube.id).placementBounds,cube.placementBounds)
 for(const f of lights){
  assert.equal(f.angle,22)
  assert.deepEqual(f.beamDirection,proposed.find(o=>o.id===f.id).beamDirection)
  const delta=center.map((v,i)=>v-f.position[i])
  assert.ok(f.beamDirection[1]>0)
  assert.ok(delta.every((v,i)=>Math.abs(v/Math.hypot(...delta)-f.beamDirection[i])<1e-5))
 }
 // A network response can arrive before the Studio frame accepts the reply.
 await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:reuse:2'))
 assert.deepEqual(statuses,[200,200,200])
 // One draft remains. Revocation must block it before invoking the model.
 assert.equal((await admin({action:'revoke',code,invite})).code,200)
 await Promise.all([page.waitForResponse(r=>r.url().endsWith('/api/stagehand')),send('Widen the same four beams')])
 assert.deepEqual(statuses,[200,200,200,403])
 assert.equal(requests.length,3)
 // Wait until Studio has consumed the rejection and repainted the editor.
 await page.waitForFunction(()=>{
  const {hits}=JSON.parse(document.querySelector('#studio').dataset.state)
  return hits.some(h=>h.key==='stagehand:prompt')&&!hits.some(h=>h.key==='stagehand:cancel')
 })
 assert.equal((await state()).commands,before.commands+1)
 await tap('stagehand:undo')
 await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).scene.fixtures.length===n,before.scene.fixtures.length)
 assert.equal((await state()).scene.fixtures.length,before.scene.fixtures.length)
}
