// Pass a standard Temple page and the loopback URL of --project-kit-only.
const assert=require('node:assert/strict')
const fs=require('node:fs/promises')
const state=p=>p.evaluate(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}'))
async function tap(p,key){
  await p.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.some(h=>h.key===k),key,{timeout:15000})
  const {x,y,w,h}=(await state(p)).hits.find(h=>h.key===key).r
  await p.mouse.click(x+w/2,y+h/2)
  await p.waitForTimeout(800)
}
async function projects(p){
  if(!(await state(p)).hits?.some(h=>h.key==='import:portable'))await tap(p,'open:Projects')
}
async function save(p){
  await projects(p)
  await tap(p,'portablechat')
  const [f]=await Promise.all([p.waitForEvent('download'),tap(p,'export:portable')])
  return fs.readFile(await f.path())
}
async function open(p,buffer,msg){
  await projects(p)
  const [picker]=await Promise.all([p.waitForEvent('filechooser'),tap(p,'import:portable')])
  await picker.setFiles({name:'kit.schema.json',mimeType:'application/json',buffer})
  await p.waitForFunction(m=>JSON.parse(document.querySelector('#studio').dataset.state).notice?.includes(m),msg,{timeout:12000})
    .catch(async()=>assert.fail((await state(p)).notice))
  await p.waitForTimeout(850)
  return (await state(p)).scene.triangles
}
module.exports=async function projectKit(page,base){
  await tap(page,'stagehand:example:1')
  await tap(page,'stagehand:apply')
  await tap(page,'builder:add:column')
  const initial=(await state(page)).scene.triangles
  const bytes=await save(page)
  const raw=JSON.parse(bytes)
  const files=new Map(raw.files)
  const chat='extensions/schema.stagehand/state.json'
  assert.ok(files.has(chat))
  const [,key]=raw.files.find(([file])=>file.endsWith('/temple-v1.glb'))
  assert.equal(key,'4e42d9189f79ef4c7bee938e19a4b910e83c1aa90ca2fd70c7df880c2d7ed4b9')
  raw.objects=raw.objects.filter(([hash])=>hash!==key)
  const ctx=await page.context().browser().newContext({viewport:{width:1550,height:960},serviceWorkers:'block'})
  try{
    const p=await ctx.newPage()
    await p.goto(base+'?workspace=build&inspect=motion')
    await p.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').scene?.fixtures?.length>0)
    await p.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve())))))
    await tap(p,'builder:add:box')
    await p.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).scene.triangles===12)
    await ctx.setOffline(true)
    const primitive=(await state(p)).scene.triangles
    assert.equal(primitive,12)
    await tap(p,'builder:add:column')
    assert.match((await state(p)).notice,/Temple kit/)
    assert.equal((await state(p)).scene.triangles,primitive)
    assert.equal(await open(p,Buffer.from(JSON.stringify(raw)),'Missing or corrupt'),primitive)
    assert.equal(await open(p,bytes,'Bundle loaded'),initial)
    if(!(await state(p)).hits.some(h=>h.key==='builder:add:door'))await tap(p,'open:Builder')
    await tap(p,'builder:add:door')
    const edited=(await state(p)).scene.triangles
    assert.ok(edited>initial)
    const out=await save(p)
    const returned=JSON.parse(out)
    assert.ok(returned.objects.some(([hash])=>hash===key))
    const restored=new Map(returned.files)
    for(const [name,digest] of files) {
      if(name===chat||name.startsWith('content/')||name.startsWith('resources/'))
        assert.equal(restored.get(name),digest,name)
    }
    assert.equal(await open(page,out,'Bundle loaded'),edited)
    console.log({primitive,initial,edited,bytes:out.length})
  } finally {await ctx.close()}
}
