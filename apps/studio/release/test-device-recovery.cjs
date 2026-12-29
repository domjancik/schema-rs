// Fresh isolated Chrome page. Destroy only the page's own real WebGPU device.
const assert=require('node:assert/strict')
const fs=require('node:fs/promises')
module.exports=async function deviceRecovery(page,base,snapshot=async()=>{}){
  const marker='test-only-private-invite'.padEnd(32,'0')
  await page.addInitScript(()=>{
    const request=GPUAdapter.prototype.requestDevice
    GPUAdapter.prototype.requestDevice=async function(...args){
      const device=await request.apply(this,args)
      window.loseTestDevice=()=>device.destroy()
      return device
    }
  })
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}'))
  const ready=()=>page.waitForFunction(()=>{
    const s=JSON.parse(document.querySelector('#studio')?.dataset.state||'{}')
    return s.scene?.triangles>500 && s.tick>5
  })
  const tap=async key=>{
    const handle=await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio').dataset.state).hits.find(h=>h.key===k),key)
    const {x,y,w,h}=(await handle.jsonValue()).r
    const before=(await state()).tick
    await page.mouse.click(x+w/2,y+h/2)
    await page.waitForFunction(t=>JSON.parse(document.querySelector('#studio').dataset.state).tick>t+4,before)
  }
  const download=async action=>{
    const [file]=await Promise.all([page.waitForEvent('download'),action()])
    const bytes=await fs.readFile(await file.path())
    const archive=JSON.parse(bytes)
    assert.equal(archive.format,'schema.project')
    const objects=new Map(archive.objects.map(([id,encoded])=>[id,Buffer.from(encoded,'base64')]))
    const files=new Map(archive.files.map(([name,id])=>[name,objects.get(id)]))
    assert(!Buffer.concat([...objects.values()]).includes(marker))
    return {bytes,files}
  }
  const chat='extensions/schema.stagehand/state.json'
  await page.goto(base+'?workspace=temple&inspect=motion')
  await ready()
  await page.evaluate(m=>sessionStorage.setItem('temple.invite',m),marker)
  const original=(await state()).scene.triangles
  await tap('builder:add:column')
  const placed=(await state()).scene.triangles
  assert(placed>original)
  await tap('stagehand:example:1')
  await tap('stagehand:apply')
  await tap('open:Projects')
  await tap('portablechat')
  const committed=await download(()=>tap('export:portable'))
  assert(committed.files.has(chat))
  await page.keyboard.press('Escape')
  await page.waitForTimeout(650)
  const count=(await state()).commands
  await tap('stagehand:example:2')
  assert((await state()).hits.some(h=>h.key==='stagehand:apply'))
  assert.equal((await state()).commands,count)
  await page.evaluate(()=>window.loseTestDevice())
  await page.waitForSelector('#recovery[open]',{timeout:15000})
  await snapshot('graphics-recovery')
  const box=page.locator('#recover-chat')
  assert.equal(await box.isChecked(),false)
  assert.equal(await page.locator('#recover-file').evaluate(e=>e===document.activeElement),true)
  const get=()=>download(()=>page.locator('#recover-file').click())
  const clean=await get()
  assert(!clean.files.has(chat))
  await box.check()
  const restored=await get()
  assert.deepEqual(restored.files.get(chat),committed.files.get(chat))
  for(const [name,data] of committed.files){
    if(name.startsWith('content/')||name.startsWith('resources/')||name.startsWith('extensions/')){
      if(name!==chat)assert(data.equals(clean.files.get(name)),name)
      assert(data.equals(restored.files.get(name)),name)
    }
  }
  await page.keyboard.press('Escape')
  assert(await page.locator('#recovery').isVisible())
  page.once('dialog',d=>d.accept())
  await Promise.all([page.waitForEvent('load'),page.locator('#recover-reload').click()])
  await ready()
  await tap('open:Projects')
  const [picker]=await Promise.all([page.waitForEvent('filechooser'),tap('import:portable')])
  await picker.setFiles({name:'recovery.schema.json',mimeType:'application/json',buffer:restored.bytes})
  await page.waitForFunction(n=>{
    const s=JSON.parse(document.querySelector('#studio').dataset.state)
    return s.notice==='Bundle loaded' && s.scene.triangles===n
  },placed)
  console.log({original,placed,reopened:(await state()).scene.triangles})
}
