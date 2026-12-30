const assert=require('node:assert/strict')
module.exports=async function twoStages(page,snap=async()=>{}){
 const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
 const tick=async()=>{
   const {frame}=await state()
   await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+3,frame)
 }
 const hit=async(key,pane)=>{
   const s=await state()
   const h=s.hits.find(h=>h.key===key && (!pane||h.pane===pane))
   if(!h)throw Error('Missing '+key+' in '+pane+' '+JSON.stringify(s.hits.filter(h=>/^(menu:|builder:axis:|orbit)/.test(h.key)).slice(0,18).map(h=>[h.key,h.pane])))
   return h.r
 }
 const click=async(key,pane)=>{
   const r=await hit(key,pane)
   await page.mouse.click(r.x+(key.startsWith('pane:')?15:r.w/2),r.y+r.h/2)
   await tick()
 }
 await click('scene:menu')
 await click('menu:scene:monitor')
 const panes=(await state()).hits.filter(h=>h.key==='orbit')
 assert.equal(panes.length,2)
 const [a,b]=panes.map(h=>h.pane)
 assert(!panes.some(h=>!h.pane))
 assert(!(await state()).hits.some(h=>h.key==='scene:menu'&&h.pane===b))
 const monitor=await hit('orbit',b)
 await page.mouse.move(monitor.x+monitor.w/2,monitor.y+monitor.h/2)
 await page.keyboard.press('Shift+h')
 await tick()
 await click('scene:menu',b)
 await click('menu:scene:resolution')
 await click('menu:scene:res-eco')
 await click('scene:ambient',b)
 await click('menu:scene:dark')
 await click('scene:grid',b)
 await click('scene:clean',b)
 const clean=await state()
 assert.equal(clean.stageView.pane,b)
 assert(clean.stageView.clean&&!clean.stageView.grid&&clean.stageView.scale<=0.5)
 assert.equal(clean.scene.ambient,0)
 assert(!clean.hits.some(h=>h.pane===b && h.key.startsWith('builder:')))
 await click('scene:menu',a)
 await click('menu:scene:resolution')
 await click('menu:scene:res-full')
 const main=await state()
 assert.equal(main.stageView.pane,a)
 assert(main.stageView.grid&&!main.stageView.clean)
 assert.equal(main.stageView.scale,1)
 assert.equal(main.scene.ambient,0.25)
 assert.equal(main.commands,clean.commands)
 await snap('stage-monitor')
 const r=await hit('orbit',b)
 await page.mouse.move(r.x+r.w/2,r.y+r.h/2)
 await page.keyboard.press('Shift+h')
 await tick()
 assert.equal((await state()).stageView.pane,b)
 assert(!(await state()).stageView.clean)
 await click('scene:menu',b)
 await click('menu:scene:plan')
 await click('builder:add:fixture')
 const added=await state(), id=added.fixture
 assert(id.startsWith('spot-'))
 const position=s=>s.scene.fixtures.find(f=>f.id===id).setup
 const key='builder:axis:0:light:'+id
 let prior=added
 for(const pane of [a,b]){
   const tip=await hit(key,pane)
   await page.mouse.move(tip.x+tip.w/2,tip.y+tip.h/2)
   await page.mouse.down()
   await page.mouse.move(tip.x+tip.w/2+38,tip.y+tip.h/2,{steps:8})
   await page.mouse.up()
   await tick()
   const result=await state()
   assert.equal(result.fixture,id)
   assert.equal(result.stageView.pane,pane)
   assert.equal(result.commands,prior.commands+1)
   assert.notEqual(position(result)[0],position(prior)[0])
   assert.deepEqual(position(result).slice(1),position(prior).slice(1))
   assert(result.hits.some(h=>h.pane===a && h.key===key)&&result.hits.some(h=>h.pane===b && h.key===key))
   console.log(id,pane,position(result),result.stageView)
   prior=result
 }
 await snap('stage-dual')
}
