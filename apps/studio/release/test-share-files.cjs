// Use the real API handler and two isolated profiles. No live cloud writes.
const assert=require('node:assert/strict')
const fs=require('node:fs/promises')
const store=require('./cloud/test-store.cjs')
const decode=raw=>JSON.parse(Buffer.from(raw,'base64'))
const encode=data=>Buffer.from(JSON.stringify(data)).toString('base64')
module.exports=async function shareFiles(page,base) {
  const viewer=await page.context().browser().newContext({serviceWorkers:'block',viewport:{width:1550,height:960}})
  const serve=store(), calls=[]
  const legacy={'vendor.notes':{version:8,items:[2,5]},'schema.stagehand':{
    version:1,messages:[{prompt:'legacy-private-test',reply:'Done',status:'Applied'}]
  }}
  const route=async r=>{
    const req=r.request().postDataJSON()
    // Model an old writer that stored records outside the portable bundle.
    if(req.action==='publish' && !calls.some(c=>c.action==='publish')){
      req.document.extensions=legacy
      req.includeChat=true
    }
    const result=await serve(req)
    calls.push({action:req.action,code:result.code,id:result.data.id})
    await r.fulfill({status:result.code,json:result.data})
  }
  const state=p=>p.evaluate(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}'))
  const tap=async(p,k)=>{
    const hit=await p.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key===k),k)
      .catch(()=>{throw Error('Missing action '+k)})
    const {x,y,w,h}=(await hit.jsonValue()).r
    await p.mouse.click(x+w/2,y+h/2)
    const frame=(await state(p)).frame
    await p.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
  }
  const wait=(p,key)=>p.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.some(h=>h.key===k),key)
  try {
    await viewer.route('**/*',r=>r.request().url().startsWith(base)&&!r.request().url().startsWith(base+'api/')?r.continue():r.abort())
    for(const c of [page.context(),viewer])await c.route(base+'api/projects',route)
    await page.setViewportSize({width:390,height:844})
    await page.goto(base+'?inspect=motion')
    await tap(page,'open:Projects')
    await tap(page,'save')
    const [key,raw]=await page.evaluate(()=>Object.entries(localStorage).find(([k])=>k.startsWith('schema-folder:saves/projects/')))
    const files=JSON.parse(raw)
    const manifest=decode(files['schema.json'])
    const bytes=Buffer.alloc(2*1024*1024+31,135)
    bytes[0]=0
    bytes[bytes.length-1]=255
    manifest.studio.push('vendor/data.bin','vendor/empty')
    files['schema.json']=encode(manifest)
    files['studio/vendor/data.bin']=bytes.toString('base64')
    files['studio/vendor/empty']=''
    await page.evaluate(([key,value])=>localStorage.setItem(key,value),[key,JSON.stringify(files)])
    await page.reload()
    await tap(page,'open:Projects')
    await tap(page,'projects:0')
    await tap(page,'projects:0')
    assert.equal((await state(page)).notice,'Project opened')
    if(!(await state(page)).hits.some(h=>h.key==='savecontent'))await tap(page,'open:Projects')
    await tap(page,'savecontent')
    await page.keyboard.press('Escape')
    await page.setViewportSize({width:1550,height:960})
    // Both layouts have a Widgets trigger. Wait for the desktop hit map
    // before clicking so the previous phone coordinates cannot win the resize.
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state)
      .hits.some(h=>h.key==='widgets'&&h.r.x>850))
    await tap(page,'widgets')
    await tap(page,'menu:open:Share')
    await tap(page,'cloud:create')
    await wait(page,'cloud:edit')
    assert.deepEqual(calls.map(c=>c.action),['create','upload','upload','publish'])
    const recipient=await viewer.newPage()
    await recipient.goto(base+'?inspect=motion#project='+calls[0].id)
    await recipient.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').notice==='Opened a view copy')
    assert.deepEqual(calls.slice(4).map(c=>c.action),['open','download','download'])
    assert(calls.every(c=>c.code===200))
    await tap(recipient,'open:Projects')
    const [file]=await Promise.all([recipient.waitForEvent('download'),tap(recipient,'export:portable')])
    const copy=JSON.parse(await fs.readFile(await file.path()))
    const paths=new Map(copy.files), objects=new Map(copy.objects)
    assert(!paths.has('studio/editor.json'))
    assert.equal(objects.get(paths.get('studio/vendor/empty')),'')
    assert(Buffer.from(objects.get(paths.get('studio/vendor/data.bin')),'base64').equals(bytes))
    const received=decode(objects.get(paths.get('schema.json')))
    assert.equal(Object.keys(received.stacks).length,Object.keys(manifest.stacks).length+1)
    const vendorPath='extensions/vendor.notes/state.json'
    assert(paths.has(vendorPath),'Hosted extension omitted from portable copy')
    assert.deepEqual(decode(objects.get(paths.get(vendorPath))),legacy['vendor.notes'])
    assert(![...objects.values()].some(raw=>Buffer.from(raw,'base64').includes('legacy-private-test')))
    await tap(recipient,'portablechat')
    const [full]=await Promise.all([recipient.waitForEvent('download'),tap(recipient,'export:portable')])
    const opted=JSON.parse(await fs.readFile(await full.path()))
    const chat=new Map(opted.files).get('extensions/schema.stagehand/state.json')
    assert.deepEqual(decode(new Map(opted.objects).get(chat)),legacy['schema.stagehand'])
    console.log('Two attachments and one locally saved stack reached an independent viewer.')
  } finally {await viewer.close()}
}
