const assert=require('node:assert/strict')

module.exports=async function modes(page,base,snap=async()=>{}){
  await page.addInitScript(()=>{
    const labels=new WeakMap()
    const proto=GPURenderPassEncoder.prototype,draw=proto.drawIndexed,set=proto.setPipeline
    window.stageDraws={}
    proto.setPipeline=function(p){labels.set(this,p.label);return set.apply(this,arguments)}
    proto.drawIndexed=function(){
      const name=labels.get(this)
      stageDraws[name]=(stageDraws[name]||0)+1
      return draw.apply(this,arguments)
    }
  })
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const step=async()=>{
    const {frame}=await state()
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+4,frame)
  }
  const point=async key=>{
    const hit=(await state()).hits.find(h=>h.key===key)
    assert(hit,key)
    const {x,y,w,h}=hit.r
    return [x+w/2,y+h/2]
  }
  const click=async key=>{await page.mouse.click(...await point(key));await step()}
  const press=async key=>{await page.mouse.move(...await point('orbit'));await page.keyboard.press(key);await step()}
  await page.goto(base+'?workspace=temple&inspect=motion')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state||'{}').tick>6)
  const before=await state()
  const check=async (mode,clean=false)=>{
    const s=await state()
    assert.equal(s.stageView.mode,mode)
    assert.equal(s.stageView.clean,clean)
    assert.equal(s.commands,before.commands)
    assert.equal(s.fixture,before.fixture)
    assert.deepEqual(s.orbit,before.orbit)
    assert.equal(s.scene.triangles,before.scene.triangles)
    assert.equal(s.hits.some(h=>h.key==='scene:menu'),!clean)
    await page.evaluate(()=>window.stageDraws={})
    await step()
    const draws=await page.evaluate(()=>window.stageDraws)
    console.log(mode,draws)
    assert.equal(Boolean(draws.study),['Diagram','Solid'].includes(mode))
    assert.equal(Boolean(draws.outline_edge),mode==='Diagram')
    assert.equal(Boolean(draws.vs),['Lighting','Presentation'].includes(mode))
    if(draws.study)assert(!draws.project_shadow)
    await snap('view-'+mode)
  }
  await check('Lighting')
  await click('scene:mode')
  await click('menu:scene:diagram')
  await check('Diagram')
  await press('Alt+8')
  await check('Solid')
  await press('Alt+0')
  await check('Presentation',true)
  await press('Escape')
  await check('Solid')
  await press('Alt+9')
  await check('Lighting')
  await press('Alt+7')
  await click('scene:menu')
  await click('menu:scene:monitor')
  await step()
  const split=await state()
  assert.equal(split.hits.filter(h=>h.key==='orbit').length,2)
  assert.equal(split.stageView.mode,'Diagram')
  const draws=await page.evaluate(()=>window.stageDraws)
  assert(draws.outline_edge && draws.vs)
  await snap('view-Split')
}
