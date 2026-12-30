const assert=require('node:assert/strict')

module.exports=async function reviewKeys(page,base){
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const settle=async()=>{
    const {frame}=await state()
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
  }
  await page.goto(base+'?workspace=temple&inspect=motion')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').tick>6)
  const initial=await state()
  const {x,y,w,h}=initial.hits.find(h=>h.key==='stagehand:prompt').r
  await page.mouse.click(x+w/2,y+h/2)
  await settle()
  const press=async(key,control,delta=0)=>{
    await page.keyboard.press(key)
    await settle()
    const s=await state()
    assert.equal(s.focus,'stagehand:'+control,key+' moved focus to '+s.focus)
    assert(s.hits.some(h=>h.key===s.focus),'missing focused control '+control)
    assert.equal(s.commands,initial.commands+delta)
  }
  await page.keyboard.type('Wash the lights in blue')
  await settle()
  await press('Tab','send')
  await press('Enter','prompt')
  await press('Shift+Tab','apply')
  await press('Shift+Tab','cancel')
  await press('Shift+Tab','original')
  await press('Enter','preview')
  await press('Enter','original')
  await press('Tab','cancel')
  await press('Enter','prompt')
  assert(!(await state()).hits.some(h=>h.key==='stagehand:apply'))
  await press('Enter','prompt')
  await page.keyboard.type('Make all lights pulse amber')
  await settle()
  await press('Enter','prompt')
  await press('Shift+Tab','apply')
  await press('Enter','prompt',1)
  assert(!(await state()).hits.some(h=>h.key==='stagehand:apply'))
}
