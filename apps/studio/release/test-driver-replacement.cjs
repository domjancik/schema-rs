// Exercise the real Studio document and clean exports. Only the proposal is a double.
const assert=require('node:assert/strict')
const fs=require('node:fs')
module.exports=async function driverReplacement(page,base,{deep=false}={}){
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
  const {nodes}=trees.find(t=>t.id===fixture&&t.layer===1)
  const owner=nodes[0]
  if(deep){
    const block={op:'block',ids:[fixture],layer:1}
    if(calls===1){
      const inputs=Array.from({length:55},()=>({behavior:'Create.Color',properties:{Color:'#102030'}}))
      return route.fulfill({json:{reply:'Add the comparison branches',actions:[
        {...block,action:'wrapTree',node:owner.id,behavior:owner.behavior,tree:{behavior:'Combine.Add',inputs}}
      ]}})
    }
    const last=nodes.find(n=>n.id===owner.inputs.at(-1))
    if(!last||nodes.indexOf(last)<48)return route.fulfill({json:{reply:'Last branch inaccessible',actions:[]}})
    return route.fulfill({json:{reply:'Change only the last branch',actions:[
      {...block,action:'set',node:last.id,behavior:last.behavior,property:'Color',value:'#fedcba'}
    ]}})
  }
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
 if(deep){
  await page.keyboard.type('Wrap this lamp in an additive mix with 55 new colors')
  await page.keyboard.press('Enter')
  await tap('stagehand:apply')
  const mixed=await backup()
  const expected=structuredClone(mixed)
  assert.equal(expected[fixture][0].root.children.length,56)
  expected[fixture][0].root.children.at(-1).properties.Color='#fedcba'
  await tap('stagehand:prompt')
  await page.keyboard.type('Change only the last color to #fedcba')
  await page.keyboard.press('Enter')
  await tap('stagehand:apply')
  assert.equal(calls,2)
  assert.equal((await state()).commands,history+2)
  assert.deepEqual(await backup(),expected)
  await tap('stagehand:undo')
  assert.deepEqual(await backup(),mixed)
  await tap('stagehand:undo')
  assert.deepEqual(await backup(),before)
  return
 }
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
