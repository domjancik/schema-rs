// Run from a Chrome Playwright page with ?workspace=temple&inspect=1.
const assert=require('node:assert/strict')
module.exports=async function exerciseTools(page) {
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const hit=async key=>{
    const item=(await state()).hits.find(h=>h.key===key)
    assert(item,key)
    const {x,y,w,h}=item.r
    return [x+w/2,y+h/2]
  }
  const tick=async()=> {
    const {tick}=await state()
    await page.waitForFunction(t=>JSON.parse(document.querySelector('#studio').dataset.state).tick>t+5,tick)
  }
  const tap=async key=>{await page.mouse.click(...await hit(key));await tick()}
  const drag=async (key,[x,y])=>{
    await page.mouse.move(...await hit(key))
    await page.mouse.down()
    await page.mouse.move(x,y,{steps:9})
    await page.mouse.up()
    await tick()
  }
  const [x,y]=await hit('orbit')
  const start=await state()
  for(const [i,name] of ['door','column','fixture'].entries()) {
    const before=await state()
    await drag('builder:add:'+name,[x+210-i*182,y+120])
    const s=await state()
    if(i<2) {
      assert(s.scene.triangles>before.scene.triangles)
      const axis=s.hits.find(h=>h.key.startsWith('builder:axis:0:'))
      assert(axis)
      await drag(axis.key,[axis.r.x+44,axis.r.y])
      assert((await state()).scene.generation>s.scene.generation)
    } else {
      assert.equal(s.scene.fixtures.length,start.scene.fixtures.length+1)
      assert(s.fixture.startsWith('spot-'))
    }
  }
  await tap('stagehand:example:1')
  await tap('stagehand:apply')
  await tick()
  const edited=await state()
  assert.match(edited.notice,/Stagehand/)
  const blue=s=>s.scene.fixtures.filter(f=>/^l(-\d+)?$/.test(f.id)).some(f=>f.pixels[0][1][2]>f.pixels[0][1][0]*1.4)
  assert(blue(edited),'Blue wash must change evaluated Temple lamps')
  await tap('stagehand:undo')
  await tick()
  assert(!blue(await state()))
  await tap('stagehand:redo')
  await tick()
  assert(blue(await state()))
  await tap('open:Share')
  await hit('cloud:create')
}
