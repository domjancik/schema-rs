// Public Classic links grant read access only. Exercise real Rust import and
// server storage without touching a hosted project or transmitting invitations.
const assert=require('node:assert/strict')
const {gzipSync}=require('node:zlib')
const {createHandler}=require('./cloud/projects.cjs')
module.exports=async function classicLink(page,base,snap=async()=>{}){
  const context=page.context()
  const id='C'.repeat(32),rev='V'.repeat(32),secret='S'.repeat(32)
  const source='projects/'+id+'.bin'
  const bundle=structuredClone(require('../assets/temple/temple.json'))
  const parts=[{source:'Open box',position:[3,-1.25,2],scale:[2,1.5,3],pitch:.2,yaw:-.5,roll:.3}]
  // The editor and cloud layouts disagree. Use the scene's open box.
  bundle.project.authoring={version:1,templeParts:[{...parts[0],source:'Box'}],templeAngles:{l:50}}
  const document={name:'Classic box',bundle,selected:'l',scene:{parts,visible:true,eye:[-10,9,14],target:[0,1.55,0]},
    commander:{messages:[{role:'user',text:'classic-private-history'}],effects:[]}}
  const original=gzipSync(JSON.stringify({hash:secret,versions:[
    {rev:'H'.repeat(32),date:1741248000000,document:{...document,name:'Other version',scene:undefined}},
    {rev,date:1741161600000,document}]}))
  const files=new Map([[source,{etag:'original',bytes:original}]])
  const calls=[]
  class BlobNotFoundError extends Error {}
  class BlobPreconditionFailedError extends Error {}
  const serve=createHandler({
    BlobNotFoundError,BlobPreconditionFailedError,
    async head(key){if(!files.has(key))throw new BlobNotFoundError();return {etag:files.get(key).etag}},
    async get(key){return {stream:new Response(files.get(key).bytes).body}},
    async put(key,bytes,opts){
      assert.ok(key.startsWith('studio/projects/v1/'))
      assert.equal(files.get(key)?.etag,opts.ifMatch)
      files.set(key,{etag:String(files.size),bytes})
    }
  })
  await context.route('**/api/projects',async route=>{
    const body=route.request().postDataJSON()
    const res={code:200,setHeader(){},status(n){this.code=n;return this},json(data){this.data=data}}
    await serve({method:'POST',headers:{host:'test.local',origin:'https://test.local','content-type':'application/json'},body},res)
    calls.push({body,...res})
    await route.fulfill({status:res.code,json:res.data})
  })
  await context.addInitScript(()=>{
    if(location.hash.startsWith('#classic=')){
      const url=new URL(location.href)
      url.searchParams.set('inspect','motion')
      history.replaceState(null,'',url)
    }
  })
  const state=p=>p.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const tap=async(p,k)=>{
    const hit=await p.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key===k),k)
    const {x,y,w,h}=(await hit.jsonValue()).r
    await p.mouse.click(x+w/2,y+h/2)
  }
  await page.goto(base+'?workspace=temple&inspect=motion')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').scene?.triangles>500)
  const initial=(await state(page)).scene.triangles
  // Old bookmarks must work directly, even without using the import picker.
  // Each bookmark starts a fresh navigation, not a hash change in an open project.
  for(const [path,pinned] of [['',false],['',true],['classic.html',false]]){
    const direct=await context.newPage()
    const start=calls.length
    const fragment=new URLSearchParams({project:id,edit:secret,invite:secret})
    if(pinned)fragment.set('version',rev)
    await direct.goto(base+path+'?workspace=build&inspect=motion#'+fragment)
    if(pinned)await tap(direct,'projects:classic:scene')
    await direct.waitForFunction(n=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').scene?.triangles===n,pinned?10:12)
    assert.equal(calls.length,start+1)
    const {body,data}=calls[start]
    if(path||pinned)assert.deepEqual(body,pinned?{action:'classic',id,revision:rev}:{action:'classic',id})
    else assert.equal(body.classicFallback,true)
    assert.deepEqual(Object.keys(data),['classic'])
    assert.equal(await direct.evaluate(()=>location.hash), '')
    assert.equal(await direct.evaluate(()=>sessionStorage.getItem('temple.invite')),null)
    assert.deepEqual(files.get(source),{etag:'original',bytes:original})
    await direct.close()
  }
  calls.length=0
  await tap(page,'builder:add:door')
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).scene.triangles>n,initial)
  await tap(page,'open:Share')
  const before=await state(page)
  const link='https://schema-temple-builder.vercel.app/#project='+id+'&edit='+secret+'&invite='+secret+'&version='+rev
  page.once('dialog',d=>d.accept(link))
  const [copy]=await Promise.all([context.waitForEvent('page',{timeout:15000}),tap(page,'cloud:importClassic')])
  await tap(copy,'projects:classic:scene')
  await copy.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').scene?.triangles===10)
  assert.equal(new URL(copy.url()).hash,'')
  assert.equal(await copy.evaluate(()=>sessionStorage.getItem('temple.invite')),null)
  assert.deepEqual(calls.map(c=>c.body),[{action:'classic',id,revision:rev}])
  assert.equal((await state(page)).scene.triangles,before.scene.triangles)
  await tap(copy,'open:Share')
  await tap(copy,'cloud:create')
  await copy.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='cloud:edit'))
  const fork=calls[1]
  assert.equal(fork.code,200)
  assert.equal(fork.body.action,'create')
  assert.equal(fork.body.document.name,'Classic box')
  assert.equal(fork.body.document.bundle.project.authoring.schema_classic_import.source,'scene.parts')
  assert.equal(fork.body.document.bundle.project.output.enabled,false)
  assert.notEqual(fork.data.id,id)
  assert.notEqual(fork.data.token,secret)
  assert(!JSON.stringify(fork.body).includes('classic-private-history'))
  for(const value of [id,rev,secret])assert(!JSON.stringify(fork.body).includes(value))
  assert.deepEqual(files.get(source),{etag:'original',bytes:original})
  console.log('Classic snapshot opened as a separate Studio project with a fresh link and no shared chat')
  await copy.close()
  // A project link exposes the list before retrieving any version. Selection
  // pins the returned revision, even if a collaborator saves in the meantime.
  const browse=async()=>{
    page.once('dialog',d=>d.accept(link.split('&version=')[0]))
    await tap(page,'cloud:importClassic')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='cloud:classicVersion:1'))
    const last=calls.at(-1)
    assert.deepEqual(last.body,{action:'classicHistory',id})
    assert.doesNotMatch(JSON.stringify(last.data),/private-history|Classic box|Other version|bundle/)
    assert.equal((await state(page)).scene.triangles,before.scene.triangles)
    assert.equal(await page.evaluate(()=>sessionStorage.getItem('temple.invite')),null)
  }
  await browse()
  await snap('classic-versions')
  await tap(page,'cloud:cancelClassic')
  await browse()
  const [older]=await Promise.all([context.waitForEvent('page'),tap(page,'cloud:classicVersion:1')])
  await tap(older,'projects:classic:scene')
  await older.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).scene?.triangles===10)
  assert.deepEqual(calls.at(-1).body,{action:'classic',id,revision:rev})
  await older.close()
  await browse()
  const updated=JSON.parse(require('node:zlib').gunzipSync(original))
  updated.versions.unshift({rev:'N'.repeat(32),date:1741249000000,document})
  const newHead={etag:'collaborator',bytes:gzipSync(JSON.stringify(updated))}
  files.set(source,newHead)
  const [latest]=await Promise.all([context.waitForEvent('page'),tap(page,'cloud:classicVersion:0')])
  await latest.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').scene?.triangles===12)
  assert.deepEqual(calls.at(-1).body,{action:'classic',id,revision:'H'.repeat(32)})
  assert.equal((await state(page)).scene.triangles,before.scene.triangles)
  assert.deepEqual(files.get(source),newHead)
  await latest.close()
  console.log('Classic version selection, cancellation and authoring-only layout passed')
}
