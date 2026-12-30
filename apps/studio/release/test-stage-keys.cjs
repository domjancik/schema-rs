const assert=require('node:assert/strict')

module.exports=async function shortcuts(page,base,snap=async()=>{}){
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const frame=async()=>{
    const {frame}=await state()
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
  }
  const point=async key=>{
    const hit=(await state()).hits.find(h=>h.key===key)
    assert(hit,key)
    const {x,y,w,h}=hit.r
    return [x+w/2,y+h/2]
  }
  const click=async k=>{await page.mouse.click(...await point(k));await frame()}
  const press=async k=>{await page.keyboard.press(k);await frame()}
  const open=async()=>{
    await page.goto(base+'?workspace=build&inspect=motion')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state||'{}').tick>6)
  }
  const bind=async(name,id,chord)=>{
    await press('Control+,')
    await page.keyboard.type(name)
    await frame()
    await click('cmd:run:'+id)
    await press(chord)
    await snap('shortcut-'+name.replaceAll(' ','-'))
    await click('cmd:confirm')
    await press('Escape')
  }
  await open()
  const initial=await state()
  await bind('rotate tool','builder:tool:r','Control+Shift+g')
  await bind('toggle grid','scene:grid','Control+Shift+y')
  assert.equal((await state()).commands,initial.commands)
  await open()
  await click('builder:add:box')
  await click('builder:focus')
  await page.mouse.move(...await point('orbit'))
  const start=await state()
  const tools=start.hits.filter(h=>h.key==='builder:tool:r')
  assert(tools.length>=2)
  for(const h of tools)assert.match(h.label,/(Ctrl|Cmd)\+Shift\+G/)
  await press('Control+Shift+g')
  assert((await state()).hits.some(h=>h.key.startsWith('builder:axis:')&&h.label.startsWith('Rotate ')))
  await press('Alt+1')
  assert.equal((await state()).stageView.grid,start.stageView.grid)
  await press('Control+Shift+y')
  assert.equal((await state()).stageView.grid,!start.stageView.grid)
  await snap('shortcut-rotate')
  await press('w')
  assert((await state()).hits.some(h=>h.key.startsWith('builder:axis:')&&h.label.startsWith('Move ')))
  assert.equal((await state()).commands,start.commands)
}
