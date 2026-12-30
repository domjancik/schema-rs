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
  // A pulse refinement only edits the LFO period. Unknown references must
  // keep resolving to the same blocks, including the dimmer's driver tree.
  const closeProjects=async()=>{
    const panel=(await state()).hits.find(h=>h.key==='import:portable')
    if(panel)await tap('close:'+panel.pane)
  }
  await closeProjects()
  await tap('stagehand:example:0')
  await tap('stagehand:apply')
  await tap('open:Projects')
  const pulse=(await download('saveexport')).project
  const expected=structuredClone(pulse.content)
  const links=Object.entries(pulse.scene.extensions['schema.effects'])
  assert.equal(links.length,9)
  function* walk(node){
    yield node
    for(const child of [...(node.children||[]),...Object.values(node.drivers||{})])yield* walk(child)
  }
  for(const [id,row] of links){
    const branch=[...walk(expected[id][0].root)].find(n=>n.id===row['Stagehand pulse'].root)
    const clocks=[...walk(branch)].filter(n=>n.behavior==='Create.Value.LFO')
    assert.equal(clocks.length,1)
    assert.equal(clocks[0].properties.Period,3)
    clocks[0].properties.Period=4.5
  }
  await closeProjects()
  const depth=(await state()).commands
  await tap('stagehand:prompt')
  await page.keyboard.type('Make it slower')
  await page.keyboard.press('Enter')
  await tap('stagehand:apply')
  assert.equal((await state()).commands,depth+1)
  await tap('open:Projects')
  const refined=(await download('saveexport')).project
  assert.deepEqual(refined.content,expected)
  assert.deepEqual(refined.scene.extensions['vendor.notes'],data)
  await closeProjects()
  await tap('stagehand:undo')
  await tap('open:Projects')
  assert.deepEqual((await download('saveexport')).project.content,pulse.content)
  console.log('Nine pulse clocks refined without changing block IDs. Undo restored every stack.')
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
