const assert=require('node:assert/strict')

module.exports=async function recipeTarget(page,base){
  await page.goto(base+'?workspace=temple&inspect=motion')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').tick>6)
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const tap=async key=>{
    const {hits,frame}=await state()
    const {x,y,w,h}=hits.find(item=>item.key===key).r
    await page.mouse.click(x+w/2,y+h/2)
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+2,frame)
  }
  const before=await state()
  await tap('stagehand:prompt')
  await page.keyboard.type('Make only these lights blue')
  await page.keyboard.press('Enter')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:apply'))
  assert.equal((await state()).commands,before.commands)
  await tap('stagehand:apply')
  const blue=s=>s.scene.fixtures.filter(f=>/^l(-\d+)?$/.test(f.id)&&f.pixels[0][1][2]>f.pixels[0][1][0]*1.4).map(f=>f.id)
  assert.deepEqual(blue(before),[])
  assert.deepEqual(blue(await state()),[before.fixture])
  assert.equal((await state()).commands,before.commands+1)
  await tap('stagehand:undo')
  assert.deepEqual(blue(await state()),[])
}
