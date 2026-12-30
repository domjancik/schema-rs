// Run on a disposable Chrome profile, workspace=temple&inspect=motion.
const assert=require('node:assert/strict')
const fs=require('node:fs')
module.exports=async function exportPair(page,directory){
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const tap=async key=>{
    await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key===k),key,{timeout:10000})
    const {x,y,w,h}=(await state()).hits.find(h=>h.key===key).r
    await page.mouse.click(x+w/2,y+h/2)
    const {frame}=await state()
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
  }
  const download=async (key,name)=>{
    const [file]=await Promise.all([page.waitForEvent('download',{timeout:15000}),tap(key)])
    const path=require('node:path').join(directory,name+'.bundle.json')
    await file.saveAs(path)
    return JSON.parse(fs.readFileSync(path,'utf8'))
  }
  await tap('builder:add:door')
  await tap('builder:toplight:parent')
  const lamp=(await state()).fixture
  assert(lamp.startsWith('spot-'))
  await tap('stagehand:example:1')
  await tap('stagehand:apply')
  const before=await state()
  await tap('open:Projects')
  await tap('projects:check')
  assert.match((await state()).notice,/both exports ready/)
  await tap('open:Projects')
  assert.equal((await state()).hits.filter(h=>h.key==='export:portable').length,1)
  await tap('projects:check')
  const lighting=await download('export:lighting','lighting')
  assert.equal((await state()).commands,before.commands)
  assert.match((await state()).hits.find(h=>h.key==='saveexport')?.label,/with chat/)
  const full=await download('saveexport','full')
  assert(full.project.scene.extensions['schema.stagehand'])
  assert(Object.keys(full.project.scene.nodes).length>Object.keys(lighting.project.scene.nodes).length)
  assert(!lighting.project.scene.extensions)
  assert(!lighting.project.output.enabled)
  assert.deepEqual(lighting.project.content,full.project.content)
  for(const {project} of [full,lighting]){
    assert.equal(project.fixtures.length,16)
    assert.equal(project.fixtures.find(f=>f.id===lamp).output,':none')
    const child=Object.values(project.scene.nodes).find(n=>n.fixture===lamp)
    assert(child.parent && project.scene.nodes[child.parent])
  }
}
