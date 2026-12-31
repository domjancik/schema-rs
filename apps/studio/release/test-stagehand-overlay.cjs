const assert=require('node:assert/strict')

module.exports=async function overlay(page){
  const read=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  async function click(pattern){
    const handle=await page.waitForFunction(source=>JSON.parse(document.querySelector('#studio').dataset.state)
      .hits.find(h=>new RegExp(source).test(h.key)),pattern.source,{timeout:8000})
    const {x,y,w,h}=(await handle.jsonValue()).r
    await page.mouse.move(x+w/2,y+h/2)
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+2,(await read()).frame)
    await page.mouse.click(x+w/2,y+h/2,{delay:80})
  }
  const initial=(await read()).commands
  const close=(await read()).hits.filter(h=>h.key.startsWith('close:')).sort((a,b)=>b.r.x-a.r.x)[0]
  await click(new RegExp('^'+close.key+'$'))
  await click(/^askpanel:[1-9]/)
  await click(/^stagehand:prompt$/)
  await page.keyboard.type('Amber pulse')
  await page.keyboard.press('Enter')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:apply'))
  await click(/^askpanel:0$/)
  await page.waitForFunction(()=>!JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:prompt'))
  await click(/^stagehand:original$/)
  await click(/^stagehand:preview$/)
  const start=await read()
  await page.waitForTimeout(1200)
  const frames=(await read()).frame-start.frame
  console.log('Overlay preview frames over 1.2 seconds',frames)
  assert(frames>1)
  assert.equal(start.commands,initial)
  await click(/^stagehand:cancel$/)
  await page.waitForFunction(()=>!JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:apply'))
  assert.equal((await read()).commands,initial)
}
