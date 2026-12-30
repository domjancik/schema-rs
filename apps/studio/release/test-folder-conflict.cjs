// Two revisions on one disposable origin. Never run on an existing user profile.
const assert = require('node:assert/strict')
module.exports = async function folderConflict(page, base) {
  const prefix = 'schema-folder:saves/projects/'
  const state = () => page.evaluate(() => JSON.parse(document.querySelector('#studio').dataset.state))
  const rows = () => page.evaluate(prefix => Object.entries(localStorage).filter(([key]) => key.startsWith(prefix)), prefix)
  const tap = async key => {
    await page.waitForFunction(k => JSON.parse(document.querySelector('#studio').dataset.state || '{}').hits?.some(h => h.key === k), key)
    const before = await state()
    const {x,y,w,h} = before.hits.find(h => h.key === key).r
    await page.mouse.click(x+w/2,y+h/2)
    await page.waitForFunction(t => JSON.parse(document.querySelector('#studio').dataset.state).tick > t+1, before.tick)
  }
  await page.setViewportSize({width:390,height:844})
  await page.goto(base+'?inspect=motion&extensions=none')
  assert.equal((await rows()).length,0)
  await tap('open:Projects')
  await tap('save')
  const [[key, raw]] = await rows()
  // Another editor changes only the inventory and one unknown attachment.
  const files = JSON.parse(raw)
  const manifest = JSON.parse(Buffer.from(files['schema.json'],'base64'))
  manifest.studio.push('vendor/remote.bin')
  files['schema.json'] = Buffer.from(JSON.stringify(manifest)).toString('base64')
  files['studio/vendor/remote.bin'] = 'AAEC'
  const external = JSON.stringify(files)
  await page.evaluate(([k,v]) => localStorage.setItem(k,v),[key,external])
  await tap('savecontent')
  await tap('save')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice!=='Saving project…')
  assert.match((await state()).notice,/changed outside Studio/)
  await tap('projects:copy')
  const updated = await rows()
  assert.equal(updated.length,2)
  assert.equal(updated.find(([id]) => id===key)[1],external)
  const copy = JSON.parse(updated.find(([id]) => id!==key)[1])
  assert.equal(copy['studio/vendor/remote.bin'],undefined)
  const fork = JSON.parse(Buffer.from(copy['schema.json'],'base64'))
  assert.notEqual(fork.id,manifest.id)
  assert.equal(Object.keys(fork.stacks).length,Object.keys(manifest.stacks).length+1)
  assert(!fork.studio.includes('vendor/remote.bin'))
}
