// Use only with an empty, disposable Studio origin. Damage our own test save.
const assert = require('node:assert/strict')
module.exports = async function localRecovery(page, base, packed = false) {
  const prefix = 'schema-folder:saves/projects/'
  const state = () => page.evaluate(() => JSON.parse(document.querySelector('#studio').dataset.state))
  const rows = () => page.evaluate(prefix => Object.entries(localStorage).filter(([key]) => key.startsWith(prefix)), prefix)
  const read = key => page.evaluate(k => localStorage.getItem(k), key)
  const tag = 'schema-folder-zlib-v1:'
  const unpack = raw => raw.startsWith(tag)
    ? require('node:zlib').inflateSync(Buffer.from(raw.slice(tag.length),'base64')).toString()
    : raw
  const manifest = raw => JSON.parse(Buffer.from(JSON.parse(unpack(raw))['schema.json'], 'base64'))
  const hit = async key => {
    const handle = await page.waitForFunction(k => JSON.parse(document.querySelector('#studio')?.dataset.state || '{}').hits?.find(h => h.key === k), key)
    return handle.jsonValue()
  }
  const tap = async key => {
    const {x,y,w,h} = (await hit(key)).r
    const before = (await state()).frame
    await page.mouse.click(x+w/2, y+h/2)
    await page.waitForFunction(n => JSON.parse(document.querySelector('#studio').dataset.state).frame > n+1, before)
  }
  const save = async () => {
    await tap('save')
    await page.waitForFunction(() => JSON.parse(document.querySelector('#studio').dataset.state).notice === 'Project saved')
  }
  await page.setViewportSize({width:390,height:844})
  await page.goto(base+'?inspect=motion&extensions=none')
  assert.equal((await rows()).length, 0)
  await tap('open:Projects')
  await tap('savecontent')
  await save()
  const [[key, first]] = await rows()
  const original = manifest(first)
  assert.equal(key, prefix+original.id)
  assert.equal(Object.keys(original.stacks).length, 1)
  if (packed) await page.evaluate(() => {
    const put = Storage.prototype.setItem
    window.rejectPacked = true
    Storage.prototype.setItem = function(key,value) {
      if (key.startsWith('schema-folder:') && (window.rejectPacked || value.startsWith('{')))
        throw new DOMException('Disposable storage limit','QuotaExceededError')
      return put.call(this,key,value)
    }
  })
  await tap('savecontent')
  if (packed) {
    await tap('save')
    await page.waitForFunction(() => JSON.parse(document.querySelector('#studio').dataset.state).notice.includes('storage full'))
    assert.equal(await read(key),first)
    await page.evaluate(() => {window.rejectPacked=false})
  }
  await save()
  const latest = await read(key)
  assert.equal(Object.keys(manifest(latest).stacks).length, 2)
  const backupKey = 'schema-folder:saves/recovery/'+original.id
  const backup = await read(backupKey)
  if (packed) {
    assert(latest.startsWith(tag) && backup.startsWith(tag))
    assert.equal(unpack(backup),first)
    await page.reload()
    await tap('open:Projects')
    assert.doesNotMatch((await hit('projects:0')).label,/^Recover copy/)
  }
  assert.deepEqual(manifest(backup).stacks, original.stacks)

  // Simulate a truncated current folder. Recovery must survive a cold start.
  const damaged = latest.slice(0, -4)
  await page.evaluate(([k,v]) => localStorage.setItem(k,v), [key,damaged])
  await page.reload()
  await tap('open:Projects')
  assert.match((await hit('projects:0')).label, /^Recover copy/)
  await tap('projects:0')
  // A rendered frame can precede the result of the open request. Only
  // confirm replacement when Studio actually asks for it.
  const outcome = await page.waitForFunction(() => {
    const {notice} = JSON.parse(document.querySelector('#studio').dataset.state)
    return notice.startsWith('Recovered copy') ? 'opened'
      : notice.includes('select again') ? 'confirm' : false
  })
  if (await outcome.jsonValue() === 'confirm') await tap('projects:0')
  await page.waitForFunction(() => JSON.parse(document.querySelector('#studio').dataset.state).notice.startsWith('Recovered copy'))
  assert.equal((await rows()).length, 1, 'Recovery should open an unsaved draft')
  if (!(await state()).hits.some(h => h.key === 'save')) await tap('open:Projects')
  await save()
  const saved = await rows()
  assert.equal(saved.length, 2)
  assert.equal(await read(key), damaged)
  assert.equal(await read(backupKey), backup)
  const [newKey, copy] = saved.find(([k]) => k !== key)
  const restored = manifest(copy)
  assert.notEqual(restored.id, original.id)
  assert.equal(newKey, prefix+restored.id)
  assert.deepEqual(restored.stacks, original.stacks)
}
