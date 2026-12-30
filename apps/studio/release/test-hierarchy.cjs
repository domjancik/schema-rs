// In a disposable Chrome context disable the network after launch.
const assert=require('node:assert/strict')
module.exports=async function exerciseHierarchy(page,base){
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}'))
  const keyReady=k=>page.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.some(h=>h.key===k),k,{timeout:10000})
  async function tap(k){
    await keyReady(k)
    const {x,y,w,h}=(await state()).hits.find(h=>h.key===k).r
    await page.mouse.click(x+w/2,y+h/2)
    await page.waitForTimeout(550)
  }
  await page.goto(base+'?workspace=build&extensions=none&inspect=motion')
  await keyReady('widgets')
  await page.context().setOffline(true)
  try {
    await tap('widgets')
    await tap('menu:open:Hierarchy')
    await keyReady('hierarchy:group')
    const initial=await state()
    assert(!initial.hits.some(h=>/^(builder:|stagehand:|cloud:)/.test(h.key)))
    const ids=initial.hits.filter(h=>h.key.startsWith('hierarchy:mark:light:')).slice(0,2).map(h=>h.key.slice('hierarchy:mark:light:'.length))
    assert.equal(ids.length,2)
    for(const id of ids)await tap('hierarchy:mark:light:'+id)
    await tap('hierarchy:group')
    const grouped=await state()
    const poses=s=>s.scene.fixtures.map(f=>f.setup)
    assert.equal(grouped.commands,initial.commands+1)
    assert.deepEqual(poses(grouped),poses(initial))
    await tap('field:hierarchy:p:1')
    await page.keyboard.press('Control+a')
    await page.keyboard.type('2')
    await page.keyboard.press('Enter')
    await page.waitForTimeout(800)
    const moved=await state()
    assert.equal(moved.commands,initial.commands+2)
    for(const f of moved.scene.fixtures) {
      const expected=[...initial.scene.fixtures.find(g=>g.id===f.id).setup]
      if(ids.includes(f.id))expected[1]=2
      assert.deepEqual(f.setup,expected)
    }
    await tap('undo')
    assert.deepEqual(poses(await state()),poses(initial))
    await tap('redo')
    assert.deepEqual(poses(await state()),poses(moved))
    await page.keyboard.press('Delete')
    await page.waitForTimeout(600)
    const removed=await state()
    assert.equal(removed.commands,moved.commands+1)
    assert.deepEqual(poses(removed),poses(moved))
    assert(!removed.hits.some(h=>h.key.startsWith('hierarchy:delete:')))
  } finally {await page.context().setOffline(false)}
}
