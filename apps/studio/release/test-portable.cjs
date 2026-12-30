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
    assert.ok(!data.files.some(([file])=>file==='editor.json'||file==='studio/editor.json'))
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

// Exercise both export choices on one applied conversation. Inspect every
// decoded object, including any bytes outside the manifest file list.
module.exports.conversation = async function conversation(page) {
  const tap = async key => {
    // The engine tick can advance before SwiftShader presents the updated
    // controls. Read the current hit box after layout and wait for a draw
    // after input, including toggles that leave the same button available.
    const hit=await page.waitForFunction(k=>{
      const s=JSON.parse(document.querySelector('#studio')?.dataset.state||'{}')
      const control=s.hits?.find(h=>h.key===k)
      return control && s.frame>2 && control.r
    },key)
    const {x,y,w,h}=await hit.jsonValue()
    await page.mouse.click(x+w/2,y+h/2)
    const frame=await page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state).frame)
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n,frame)
  }
  const marker='local-test'.padEnd(32,'0')
  await page.evaluate(value=>sessionStorage.setItem('temple.invite',value),marker)
  const save=async()=>{
    const [download]=await Promise.all([page.waitForEvent('download'),tap('export:portable')])
    const archive=JSON.parse(await fs.readFile(await download.path()))
    const objects=new Map(archive.objects.map(([hash,encoded])=>[hash,Buffer.from(encoded,'base64')]))
    const files=new Map(archive.files.map(([name,hash])=>[name,objects.get(hash)]))
    assert(!files.has('studio/editor.json') && !files.has('editor.json'))
    const bytes=Buffer.concat([...objects.values()])
    assert(!bytes.includes(marker))
    return {files,bytes}
  }
  await tap('stagehand:example:1')
  await tap('stagehand:apply')
  await tap('stagehand:changes:0')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state)
    .hits.some(h=>h.key==='stagehand:changes:0'&&h.label==='Hide changes'))
  await tap('open:Projects')
  const without=await save()
  await tap('portablechat')
  const included=await save()
  const removed=await save()
  const chat='extensions/schema.stagehand/state.json'
  const turn=JSON.parse(included.files.get(chat)).messages.at(-1)
  assert(turn.prompt.length>3 && turn.reply.length>3)
  assert.match(turn.applied.transaction,/^[a-f0-9-]{36}$/)
  assert.equal(turn.applied.changes.length,9)
  assert(turn.applied.changes.every(c=>c.kind==='light'&&c.id&&c.label.includes(c.id)))
  for(const copy of [without,removed]) {
    assert(!copy.files.has(chat))
    for(const text of [turn.prompt,turn.reply,turn.applied.transaction,'schema.stagehand'])
      assert(!copy.bytes.includes(text),'Stagehand content in export without chat')
    assert.deepEqual(copy.files.get('content/init.json'),included.files.get('content/init.json'))
  }
}
