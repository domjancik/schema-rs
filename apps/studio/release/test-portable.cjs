// Run in a clean Chrome context on ?workspace=temple&inspect=motion.
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
module.exports = async function portable(page) {
  const base = new URL(page.url())
  const state = () => page.evaluate(() => JSON.parse(document.querySelector('#studio').dataset.state))
  const tap = async key => {
    await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key===k),key,{timeout:10000})
    const hit = (await state()).hits.find(h => h.key === key)
    assert.ok(hit, key)
    const {x,y,w,h} = hit.r
    await page.mouse.click(x+w/2,y+h/2)
    await page.waitForTimeout(650)
  }
  const save = async () => {
    const [f] = await Promise.all([page.waitForEvent('download'),tap('export:portable')])
    const bytes = await fs.readFile(await f.path())
    const data = JSON.parse(bytes)
    assert.equal(data.format,'schema.project')
    assert.ok(!data.files.some(([file])=>file==='editor.json'))
    const kit = data.files.find(([file])=>file.endsWith('/temple-v1.glb'))
    assert.ok(kit)
    const glb = Buffer.from(data.objects.find(([key])=>key===kit[1])[1],'base64')
    assert.equal(glb.subarray(0,4).toString(),'glTF')
    assert.equal(glb.length,2646968)
    return bytes
  }
  await tap('builder:add:door')
  const triangles = (await state()).scene.triangles
  assert.ok(triangles>0)
  await tap('open:Projects')
  let bytes = await save()
  for(const providers of ['&extensions=none','']){
    base.search='?workspace=build&inspect=motion'+providers
    await page.goto(base.href)
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.length)
    await page.waitForTimeout(900)
    await page.context().setOffline(true)
    try {
      await tap('open:Projects')
      const [picker]=await Promise.all([page.waitForEvent('filechooser'),tap('import:portable')])
      await picker.setFiles({name:'scene.schema.json',mimeType:'application/json',buffer:bytes})
      await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Bundle loaded',null,{timeout:12000})
      const s=await state()
      console.log({providers,notice:s.notice,triangles:s.scene?.triangles,size:bytes.length})
      if (!providers) assert.equal(s.scene.triangles,triangles)
      if (!s.hits.some(h=>h.key==='export:portable')) await tap('open:Projects')
      bytes=await save()
    } finally { await page.context().setOffline(false) }
  }
}
