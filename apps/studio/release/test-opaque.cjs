// Disposable Chrome on ?workspace=temple&inspect=motion. No external provider.
const assert=require('node:assert/strict')
const fs=require('node:fs/promises')
module.exports=async function opaque(page){
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const tap=async key=>{
    await page.waitForFunction(key=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key===key),key,{timeout:10000})
    const {x,y,w,h}=(await state()).hits.find(h=>h.key===key).r
    await page.mouse.click(x+w/2,y+h/2)
    await page.waitForTimeout(600)
  }
  const download=async key=>{
    const [file]=await Promise.all([page.waitForEvent('download'),tap(key)])
    return JSON.parse(await fs.readFile(await file.path()))
  }
  await tap('open:Projects')
  const original=await download('saveexport')
  const scene=original.project.scene
  const data={anchor:Object.keys(scene.nodes)[0],points:[1,2,3]}
  scene.extensions={...scene.extensions,'vendor.notes':data}
  scene.extension_versions={...scene.extension_versions,'vendor.notes':5}
  const [picker]=await Promise.all([page.waitForEvent('filechooser'),tap('import:portable')])
  await picker.setFiles({name:'notes.bundle.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(original))})
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Bundle loaded')
  await page.keyboard.press('Escape')
  await tap('builder:add:box')
  const before=await state()
  const key=before.hits.find(h=>h.key.startsWith('builder:delete:object:')).key
  await tap(key)
  const after=await state()
  assert.match(after.notice,/vendor\.notes v5/)
  assert.equal(after.commands,before.commands)
  assert.equal(after.scene.triangles,before.scene.triangles)
  if(!(await state()).hits.some(h=>h.key==='projects:copy')) await tap('open:Projects')
  // The original is still in the browser library. Give the import its own ID.
  await tap('projects:copy')
  const saved=await download('saveexport')
  assert.deepEqual(saved.project.scene.extensions['vendor.notes'],data)
  assert.equal(saved.project.scene.extension_versions['vendor.notes'],5)
  assert.ok(saved.project.scene.nodes[key.split(':').at(-1)])
  const lighting=await download('export:lighting')
  assert.ok(!lighting.project.scene.extensions)
  assert.equal(lighting.project.fixtures.length,original.project.fixtures.length)
  console.log('Opaque extension preserved and deletion refused. Lighting copy exported.')
}
