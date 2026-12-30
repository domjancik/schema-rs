// Run on a fresh Chrome page with an isolated profile and WebGPU.
const assert = require('node:assert/strict')
module.exports = async function exerciseExtensions(page, base) {
  const calls = []
  const observe = request => {
    if (new URL(request.url()).pathname.startsWith('/api/')) calls.push(request.method())
  }
  page.on('request', observe)
  const state = () => page.evaluate(() => JSON.parse(document.querySelector('#studio').dataset.state))
  const wait = async key => page.waitForFunction(k => {
    const snapshot = document.querySelector('#studio')?.dataset.state
    return snapshot && JSON.parse(snapshot).hits.some(h => h.key === k)
  }, key, {timeout:key==='orbit'?45000:15000})
  const tap = async key => {
    await wait(key)
    const before = await state()
    const {x,y,w,h} = before.hits.find(item => item.key === key).r
    await page.mouse.click(x+w/2,y+h/2)
    await page.waitForFunction(t => JSON.parse(document.querySelector('#studio').dataset.state).tick > t+3, before.tick)
  }
  try {
    for (const list of ['none','stagehand','builder','builder,stagehand']) {
      await page.goto(base+'?workspace=build&inspect=motion&extensions='+list)
      await wait('orbit')
      const keys = (await state()).hits.map(h => h.key)
      const builder = list.includes('builder')
      const assistant = list.includes('stagehand')
      assert.equal(keys.includes('builder:add:box'),builder,list)
      assert.equal(keys.includes('stagehand:prompt'),assistant,list)
      assert.equal(keys.includes('stagehand:scene'),assistant,list)
      assert(!keys.includes('open:Share'))
      if (list === 'stagehand') {
        await tap('stagehand:scene')
        await tap('stagehand:example:5')
        await tap('stagehand:apply')
        assert.match((await state()).notice,/Stagehand/)
        await tap('stagehand:example:1')
        await tap('stagehand:apply')
        assert.match((await state()).notice,/Stagehand/)
      }
    }
    await tap('builder:add:box')
    const saved = await state()
    assert(saved.scene.triangles > 0)
    await tap('display')
    await tap('menu:extensions')
    await tap('menu:extensions:schema.builder')
    await wait('extensions:schema.builder')
    const hidden = await state()
    assert.equal(hidden.scene.triangles,0)
    assert(!hidden.hits.some(h => h.key.startsWith('builder:')))
    assert(hidden.hits.some(h => h.key === 'stagehand:scene'))
    await tap('extensions:schema.builder')
    await wait('builder:add:box')
    const restored = await state()
    assert.equal(restored.scene.triangles,saved.scene.triangles)
    assert.equal(restored.commands,saved.commands)
    assert(!restored.hits.some(h => h.key === 'open:Builder'))
    await tap('close:1')
    await tap('open:Builder')
    await wait('builder:add:box')
    const reopened = await state()
    assert(!reopened.hits.some(h => h.key === 'open:Builder'))
    assert.equal(reopened.scene.triangles,saved.scene.triangles)
    assert.equal(reopened.commands,saved.commands)
    assert.equal(calls.length,0)
  } finally {
    page.off('request',observe)
  }
}
