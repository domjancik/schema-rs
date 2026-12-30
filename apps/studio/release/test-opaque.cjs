// Disposable Chrome on ?workspace=temple&inspect=motion. No external provider.
const assert=require('node:assert/strict')
const fs=require('node:fs/promises')
module.exports=async function opaque(page){
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const tap=async key=>{
    await page.waitForFunction(key=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key===key),key,{timeout:10000})
    const {x,y,w,h}=(await state()).hits.find(h=>h.key===key).r
    await page.mouse.click(x+w/2,y+h/2)
    const {frame}=await state()
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
  }
  const download=async key=>{
    const [file]=await Promise.all([page.waitForEvent('download'),tap(key)])
    return JSON.parse(await fs.readFile(await file.path()))
  }
  await tap('open:Projects')
  const original=await download('saveexport')
  const plan=await page.evaluate(()=>{
    const canvas=document.createElement('canvas')
    canvas.width=64
    canvas.height=32
    canvas.getContext('2d').fillRect(0,0,16,16)
    return canvas.toDataURL('image/png').split(',')[1]
  })
  original.project.map_images={top:{name:'floor.png',data:plan,center:[1.5,-3],width_m:8,opacity:0.4,visible:true}}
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
  assert.deepEqual(saved.project.map_images,original.project.map_images)
  assert.deepEqual(saved.project.scene.extensions['vendor.notes'],data)
  assert.equal(saved.project.scene.extension_versions['vendor.notes'],5)
  assert.ok(saved.project.scene.nodes[key.split(':').at(-1)])
  const lighting=await download('export:lighting')
  assert.ok(!JSON.stringify(lighting).includes(plan))
  assert.ok(!lighting.project.map_images)
  assert.ok(!lighting.project.scene.extensions)
  assert.equal(lighting.project.fixtures.length,original.project.fixtures.length)
  const edits=(await state()).commands
  await tap('projects:check')
  assert.match((await state()).notice,/review warnings/)
  assert.equal((await state()).commands,edits)
  await tap('projects:check')
  console.log('Opaque extension preserved and deletion refused. Lighting copy exported.')
  // An unsupported conversation must never be decoded and overwritten.
  // A shareable copy can omit it without changing the original project.
  const privateText='future-private-message-384'
  const chat={version:9,custom:[privateText]}
  scene.extensions['schema.stagehand']=chat
  scene.extension_versions['schema.stagehand']=9
  const [future]=await Promise.all([page.waitForEvent('filechooser'),tap('import:portable')])
  await future.setFiles({name:'future.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(original))})
  await page.waitForFunction(()=>{
    const s=JSON.parse(document.querySelector('#studio').dataset.state)
    return s.notice==='Bundle loaded' && !s.hits.some(h=>h.key.startsWith('stagehand:'))
  },null,{timeout:12000})
  if(!(await state()).hits.some(h=>h.key==='export:portable'))await tap('open:Projects')
  const detached=await download('export:portable')
  const mapKey=new Map(detached.files).get('layouts/map-images.json')
  assert.ok(mapKey,'Editable archive must contain the floor plan')
  assert.deepEqual(JSON.parse(Buffer.from(new Map(detached.objects).get(mapKey),'base64')),original.project.map_images)
  const contains=(archive,value)=>archive.objects.some(([,b])=>Buffer.from(b,'base64').includes(value))
  assert.ok(!contains(detached,privateText))
  await tap('portablechat')
  const complete=await download('export:portable')
  const path='extensions/schema.stagehand/state.json'
  const keyForChat=new Map(complete.files).get(path)
  assert.deepEqual(JSON.parse(Buffer.from(new Map(complete.objects).get(keyForChat),'base64')),chat)
  assert.ok(contains(complete,privateText))
  const next=await download('export:portable')
  assert.ok(!contains(next,privateText),'Chat consent must expire after one export')
  console.log('Newer Stagehand record protected, excluded by default, and retained on opt-in.')
}
