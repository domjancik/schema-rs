// Exercise the real Studio document and clean exports. Only the proposal is a double.
const assert=require('node:assert/strict')
const fs=require('node:fs')
module.exports=async function driverReplacement(page,base){
 const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
 const tap=async key=>{
  const hit=await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key===k),key)
  const {x,y,w,h}=(await hit.jsonValue()).r
  await page.mouse.click(x+w/2,y+h/2)
  const {frame}=await state()
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
 }
 const backup=async()=>{
  await tap('open:Share')
  const [download]=await Promise.all([page.waitForEvent('download'),tap('cloud:backup')])
  const {files,objects}=JSON.parse(fs.readFileSync(await download.path()))
  const content=new Map(files).get('content/init.json')
  await page.keyboard.press('Escape')
  return JSON.parse(Buffer.from(new Map(objects).get(content),'base64'))
 }
 let calls=0,fixture
 await page.addInitScript(()=>sessionStorage.setItem('temple.invite','d'.repeat(32)))
 await page.route('**/api/stagehand',async route=>{
  calls++
  const {trees,context}=route.request().postDataJSON()
  fixture=context.active.fixture
  const owner=trees.find(t=>t.id===fixture&&t.layer===1).nodes[0]
  const pin=owner.edits.rangeOrDetach.Value
  await route.fulfill({json:{reply:'Replace the dimmer driver',actions:[{
    op:'block',action:'connect',ids:[fixture],layer:1,node:owner.id,behavior:owner.behavior,
    property:'Value',...pin,tree:{behavior:'Create.Value.Trigger'}
  }]}})
 })
 await page.goto(base+'?workspace=build&inspect=motion')
 const before=await backup()
 await tap('stagehand:ai')
 await tap('stagehand:prompt')
 const history=(await state()).commands
 await page.keyboard.type('Replace the dimmer driver with a trigger and keep the existing range')
 await page.keyboard.press('Enter')
 await tap('stagehand:apply')
 assert.equal(calls,1)
 assert.equal((await state()).commands,history+1)
 const after=await backup()
 const old=before[fixture][0].root,next=after[fixture][0].root
 assert.deepEqual(old.driver_ranges.Value,[0.04,0.91])
 assert.equal(next.drivers.Value.behavior,'Create.Value.Trigger')
 assert.notEqual(next.drivers.Value.id,old.drivers.Value.id)
 const expected=structuredClone(before)
 expected[fixture][0].root.drivers.Value=next.drivers.Value
 assert.deepEqual(after,expected)
 await tap('stagehand:undo')
 assert.deepEqual(await backup(),before)
}
