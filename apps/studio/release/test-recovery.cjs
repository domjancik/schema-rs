// Fresh Chrome context with service workers blocked. Real handler, disposable Blob store.
const assert = require('node:assert/strict')
const {createHandler} = require('./cloud/projects.cjs')
module.exports = async function exerciseRecovery(page,base) {
  const context=page.context(), files=new Map(), calls=[]
  class BlobNotFoundError extends Error {}
  class BlobPreconditionFailedError extends Error {}
  let serial=0
  const serve=createHandler({
    BlobNotFoundError,BlobPreconditionFailedError,
    async head(key){
      if(!files.has(key))throw new BlobNotFoundError()
      return {etag:files.get(key).etag}
    },
    async get(key){return {stream:new Response(files.get(key).bytes).body}},
    async put(key,bytes,options){
      if(files.get(key)?.etag!==options.ifMatch)throw new BlobPreconditionFailedError()
      files.set(key,{bytes,etag:String(++serial)})
    }
  })
  await context.route('**/api/projects', async route=>{
    const body=route.request().postDataJSON()
    const res={code:200,setHeader(){},status(n){this.code=n;return this},json(data){this.data=data}}
    await serve({method:'POST',headers:{host:'test.local',origin:'https://test.local','content-type':'application/json'},body},res)
    calls.push({body,...res})
    await route.fulfill({status:res.code,json:res.data})
  })
  await context.addInitScript(()=>{
    if(location.hash.includes('revision='))history.replaceState(null,'','/?inspect=motion'+location.hash)
  })
  const state=p=>p.evaluate(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}'))
  async function tap(p,key){
    await p.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.some(h=>h.key===k),key,{timeout:15000})
    const {x,y,w,h}=(await state(p)).hits.find(hit=>hit.key===key).r
    await p.mouse.click(x+w/2,y+h/2)
    await p.waitForTimeout(650)
  }
  await page.goto(base+'?workspace=temple&inspect=motion')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').scene?.triangles>500)
  await page.waitForTimeout(1000)
  await tap(page,'builder:add:door')
  const original=(await state(page)).scene.triangles
  await tap(page,'open:Share')
  await tap(page,'cloud:create')
  assert.equal(calls[0].code,200)
  const first=calls[0].data
  await page.goto('about:blank')
  await page.goto(base+'?inspect=motion#project='+first.id+'&edit='+first.token)
  await tap(page,'builder:add:column')
  const changed=(await state(page)).scene.triangles
  assert(changed>original)
  await tap(page,'open:Share')
  await tap(page,'cloud:save')
  assert.equal(calls[2].code,200)
  if(!(await state(page)).hits.some(h=>h.key==='cloud:version:1')){
    await page.mouse.wheel(0,260)
    await page.waitForTimeout(800)
  }
  const opened=context.waitForEvent('page',{timeout:22000}).catch(()=>null)
  await tap(page,'cloud:version:1')
  const other=await opened
  await tap(other,'open:Share')
  assert.equal(await other.evaluate(()=>window.opener===null && !location.hash),true)
  assert.equal(calls[3].body.revision,first.rev)
  assert(!calls[3].body.token)
  assert.equal((await state(other)).scene.triangles,changed-10)
  assert(!(await state(other)).hits.some(h=>h.key==='cloud:save'))
  await tap(other,'cloud:create')
  assert.equal(calls[4].body.action,'create')
  assert.equal(calls[4].code,200)
  assert(!calls[4].body.token)
  assert.notEqual(calls[4].data.id,first.id)
  assert.notEqual(calls[4].data.token,first.token)
  assert.equal(calls[4].data.history.length,1)
  const project=i=>calls[i].body.document.bundle.project
  assert(project(0).scene)
  assert.deepEqual(project(4).scene,project(0).scene)
  assert.notDeepEqual(project(4).scene,project(2).scene)
  await other.close()
  assert.equal((await state(page)).scene.triangles,changed)
  await page.mouse.wheel(0,-450)
  await page.waitForTimeout(750)
  await tap(page,'cloud:save')
  assert.equal(calls[5].body.id,first.id)
  assert.equal(calls[5].code,200)
  assert.equal(calls[5].data.history.length,3)
}
