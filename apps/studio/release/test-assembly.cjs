// A portable source is read into the open project. The source chat must stay
// behind even when both exports explicitly include their own conversations.
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')

module.exports = async function assembly(page, base) {
  const state = () => page.evaluate(() => JSON.parse(document.querySelector('#studio').dataset.state))
  const wait = key => page.waitForFunction(k =>
    JSON.parse(document.querySelector('#studio')?.dataset.state || '{}').hits?.some(h => h.key === k), key)
  async function start(step) {
    await page.goto(base+'?workspace=build&inspect=motion&assemblyTest='+step)
    await wait('builder:add:door')
  }
  async function tap(key) {
    await wait(key)
    const {x,y,w,h} = (await state()).hits.find(hit => hit.key === key).r
    await page.mouse.click(x+w/2,y+h/2)
    const {frame} = await state()
    await page.waitForFunction(n => JSON.parse(document.querySelector('#studio').dataset.state).frame > n+1, frame)
  }
  async function selectFile(key, buffer) {
    const [picker] = await Promise.all([page.waitForEvent('filechooser'), tap(key)])
    await picker.setFiles({name:'entrance.schema.json',mimeType:'application/json',buffer})
  }
  async function archive() {
    await tap('open:Projects')
    await tap('portablechat')
    const [download] = await Promise.all([page.waitForEvent('download'), tap('export:portable')])
    const buffer = await fs.readFile(await download.path())
    const data = JSON.parse(buffer)
    const objects = new Map(data.objects.map(([hash,value]) => [hash,Buffer.from(value,'base64')]))
    const files = new Map(data.files.map(([name,hash]) => [name,objects.get(hash)]))
    const read = name => JSON.parse(files.get(name))
    return {
      buffer, files, objects, nodes:read('config/scene.json').nodes,
      fixtures:read('layouts/main.json'), content:read('content/init.json')
    }
  }
  const chat = 'extensions/schema.stagehand/state.json'
  const snapshot = s => ({
    history:s.commands, triangles:s.scene.triangles,
    lights:s.scene.fixtures.map(({id,setup}) => [id,setup])
  })
  await start('source')
  await tap('builder:add:door')
  await tap('builder:toplight:parent')
  const lamp = (await state()).fixture
  await tap('stagehand:example:1')
  await tap('stagehand:apply')
  const source = await archive()
  const turn = JSON.parse(source.files.get(chat)).messages.at(-1)
  assert.match(turn.prompt,/blue/i)
  assert(source.content[lamp].some(Boolean))

  await start('target')
  await tap('builder:add:box')
  const before = snapshot(await state())
  const review = async () => {
    await tap('builder:library:project')
    await selectFile('builder:assembly:file',source.buffer)
    await tap('builder:assembly:pick:0')
    await wait('builder:assembly:apply')
    assert.deepEqual(snapshot(await state()),before)
  }
  await review()
  await tap('builder:assembly:cancel')
  assert.deepEqual(snapshot(await state()),before)
  assert(!(await state()).hits.some(h => h.key === 'builder:assembly:apply'))
  await review()
  await tap('builder:assembly:apply')
  const applied = snapshot(await state())
  assert.equal(applied.history,before.history+1)
  assert(applied.triangles > before.triangles)
  const added = applied.lights.filter(([id]) => !before.lights.some(([old]) => old === id))
  assert.equal(added.length,1)
  const [[id]] = added
  await tap('stagehand:undo')
  assert.deepEqual(snapshot(await state()),before)
  await tap('stagehand:redo')
  assert.deepEqual(snapshot(await state()),applied)

  const merged = await archive()
  const nodes = Object.values(merged.nodes)
  assert.equal(nodes.filter(n => n.kind === 'box').length,1)
  assert.equal(nodes.filter(n => n.kind === 'door').length,1)
  const child = nodes.find(n => n.fixture === id)
  assert.equal(merged.nodes[child.parent].kind,'door')
  const light = merged.fixtures.find(f => f.id === id)
  assert.deepEqual([light.output,light.universe,light.address],[':none',0,1])
  assert.deepEqual(merged.content[id],source.content[lamp])
  assert(!merged.files.has(chat))
  for (const bytes of merged.objects.values()) assert(!bytes.includes(turn.prompt))

  await start('reopen')
  await tap('open:Projects')
  await page.context().setOffline(true)
  try {
    await selectFile('import:portable',merged.buffer)
    await page.waitForFunction(n => {
      const s = JSON.parse(document.querySelector('#studio').dataset.state)
      return s.notice === 'Bundle loaded' && s.scene.triangles === n
    },applied.triangles)
    const restored = snapshot(await state())
    assert.deepEqual(restored.lights,applied.lights)
  } finally {
    await page.context().setOffline(false)
  }
}
