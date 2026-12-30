// Fresh Chrome context with service workers blocked. Real handler, disposable Blob store.
const assert = require('node:assert/strict')
const {createHandler} = require('./cloud/projects.cjs')
module.exports = async function exerciseRecovery(page,base,{privacy=false,glb=false,large=false,stale=false,duringSave=false,legacy=false,localCopy=false,conflict=false}={}) {
  const context=page.context(), files=new Map(), calls=[]
  class BlobNotFoundError extends Error {}
  class BlobPreconditionFailedError extends Error {}
  let serial=0
  const store={
    BlobNotFoundError,BlobPreconditionFailedError,
    async del(keys){for(const key of keys)files.delete(key)},
    async head(key){
      if(!files.has(key))throw new BlobNotFoundError()
      return {etag:files.get(key).etag}
    },
    async get(key){return {stream:new Response(files.get(key).bytes).body}},
    async put(key,bytes,options){
      if(files.get(key)?.etag!==options.ifMatch)throw new BlobPreconditionFailedError()
      files.set(key,{bytes,etag:String(++serial)})
    }
  }
  const serve=createHandler(store)
  async function exchange(body){
    const res={code:200,setHeader(){},status(n){this.code=n;return this},json(data){this.data=data}}
    await serve({method:'POST',headers:{host:'test.local',origin:'https://test.local','content-type':'application/json'},body},res)
    return res
  }
  const upload=Promise.withResolvers()
  const projectRoute=async route=>{
    const body=route.request().postDataJSON()
    const res=await exchange(body)
    calls.push({body,...res})
    if((conflict==='lostReply' && ['save','rotate'].includes(body.action)) ||
       (conflict==='lostCreate' && body.action==='create') ||
       (large && body.action==='publish' && calls.length===4)){
      assert.equal(res.code,200)
      return route.fulfill({status:200,contentType:'application/json',body:'{"rev":'})
    }
    if(duringSave && body.action==='create')await upload.promise
    await route.fulfill({status:res.code,json:res.data})
  }
  await context.route('**/api/projects', projectRoute)
  await context.addInitScript(()=>{
    if(location.hash.includes('revision='))history.replaceState(null,'','/?inspect=motion'+location.hash)
  })
  const state=p=>p.evaluate(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}'))
  async function tap(p,key){
    await p.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.some(h=>h.key===k),key,{timeout:15000})
    const {x,y,w,h}=(await state(p)).hits.find(hit=>hit.key===key).r
    await p.mouse.click(x+w/2,y+h/2)
    if(!privacy && !duringSave && !stale && !legacy && !localCopy && !conflict && !large)return p.waitForTimeout(650)
    // Software WebGPU may present less than one frame per second. Let
    // Studio consume the pointer event and paint the resulting control set.
    const {frame}=await state(p)
    await p.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
  }
  if(large){
    await page.goto(base+'?workspace=build&inspect=motion')
    const steps=require('node:fs').readFileSync(require('node:path').join(__dirname,'../Examples/Steps.glb'))
    // Pad the embedded binary chunk to span two requests without changing geometry.
    const buffer=Buffer.concat([steps,Buffer.alloc(2*1024*1024,173)])
    buffer.writeUInt32LE(buffer.length,8)
    const bin=20+steps.readUInt32LE(12)
    assert.equal(steps.readUInt32LE(bin+4),0x004e4942)
    buffer.writeUInt32LE(steps.readUInt32LE(bin)+buffer.length-steps.length,bin)
    const [picker]=await Promise.all([page.waitForEvent('filechooser'),tap(page,'builder:import')])
    await picker.setFiles({name:'Large.glb',mimeType:'model/gltf-binary',buffer})
    const ready=()=>page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').scene?.triangles===192)
    await ready()
    await tap(page,'open:Share')
    await tap(page,'cloud:create')
    const wait=async n=>{for(let i=0;i<120&&calls.length<n;i++)await page.waitForTimeout(250);assert.equal(calls.length,n)}
    await wait(5)
    assert.deepEqual(calls.map(c=>[c.body.action,c.code]),[['create',200],['upload',200],['upload',200],['publish',200],['recover',200]])
    const initial=calls[0].data
    assert.equal(calls[4].data.rev,calls[3].data.rev)
    assert.equal(calls[4].data.token,initial.token)
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='cloud:save'))
    const link=base+'?inspect=motion#project='+initial.id
    await page.goto('about:blank')
    await page.goto(link+'&edit='+initial.token)
    await ready()
    await wait(8)
    assert(buffer.equals(Buffer.concat(calls.slice(6,8).map(c=>Buffer.from(c.data.data,'base64')))))
    await tap(page,'open:Share')
    await tap(page,'cloud:save')
    await wait(12)
    assert.equal(calls[11].code,200)
    assert.equal(calls[11].data.history.length,2)
    await page.goto('about:blank')
    await page.goto(link+'&revision='+calls[3].data.rev)
    await ready()
    await tap(page,'open:Share')
    assert(!(await state(page)).hits.some(h=>h.key==='cloud:save'))
    assert(calls.slice(12).every(c=>!c.body.token))
    console.log('Two-part project, edit save and read-only history verified',buffer.length)
    return
  }
  await page.goto(base+'?workspace=temple&inspect=motion')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').scene?.triangles>500)
  await page.waitForTimeout(1000)
  if(localCopy){
    const ready=()=>page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state)
      .hits.some(h=>h.key==='cloud:edit'))
    const close=async()=>{
      const panel=(await state(page)).hits.find(h=>['cloud:create','projects:copy'].includes(h.key))
      await tap(page,'close:'+panel.pane)
      await page.waitForFunction(()=>!JSON.parse(document.querySelector('#studio').dataset.state)
        .hits.some(h=>['cloud:create','projects:copy'].includes(h.key)))
    }
    await tap(page,'open:Share')
    await tap(page,'cloud:create')
    await ready()
    const original=calls.at(-1).data
    await tap(page,'cloud:chat')
    await close()
    await tap(page,'open:Projects')
    await tap(page,'save')
    await close()
    await tap(page,'open:Share')
    await ready()
    await close()
    await tap(page,'open:Projects')
    await tap(page,'projects:copy')
    await close()
    await tap(page,'open:Share')
    const {hits}=await state(page)
    assert.equal(hits.find(h=>h.key==='cloud:create')?.label,'Create shared project')
    assert.match(hits.find(h=>h.key==='cloud:chat')?.label,/No chat/)
    assert(!hits.some(h=>/^cloud:(edit|view|save|rotate|version)/.test(h.key)))
    await tap(page,'cloud:create')
    await ready()
    const fork=calls.at(-1).data
    assert(fork.id && fork.id!==original.id)
    assert(fork.token && fork.token!==original.token)
    assert.equal(calls.at(-1).body.includeChat,false)
    assert(!calls.some(c=>c.body.action==='save'))
    return
  }
  if(legacy){
    await tap(page,'open:Share')
    await tap(page,'cloud:create')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='cloud:edit'))
    const documentCopy=structuredClone(calls.at(-1).body.document)
    const notes={version:7,items:[11,4]}
    documentCopy.extensions={'vendor.notes':notes,'schema.stagehand':{version:1,messages:[]}}
    const seed=async()=>{
      const link=await exchange({action:'create',document:documentCopy,includeChat:true})
      assert.equal(link.code,200)
      await page.goto('about:blank')
      await page.goto(base+'?inspect=motion#project='+link.data.id+'&edit='+link.data.token)
    }
    await seed()
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').notice==='Opened for editing')
    await tap(page,'open:Share')
    await tap(page,'cloud:save')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Version saved')
    const saved=calls.at(-1).body.document
    assert.deepEqual(saved.extensions,{'vendor.notes':notes})
    assert(!saved.bundle.project.scene.extensions?.['vendor.notes'])
    await tap(page,'cloud:create')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Saved. Choose a link to copy.')
    const fork=calls.at(-1).body.document
    assert(!fork.extensions)
    assert.deepEqual(fork.bundle.project.scene.extensions['vendor.notes'],notes)
    assert(!fork.bundle.project.scene.extensions['schema.stagehand'])
    documentCopy.bundle.project.scene.extensions??={}
    documentCopy.bundle.project.scene.extensions['vendor.notes']={items:[99]}
    await seed()
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').notice?.includes('Conflicting copies'))
    await tap(page,'widgets')
    await tap(page,'menu:open:Share')
    assert(!(await state(page)).hits.some(h=>h.key==='cloud:save'))
    return
  }
  if(duringSave){
    const label=async ()=>(await state(page)).hits.find(h=>h.key==='cloud:save')?.label
    const count=()=>Object.keys(calls.at(-1).body.document.bundle.project.scene.nodes).length
    let initial
    try{
      await tap(page,'open:Share')
      await tap(page,'cloud:create')
      initial=count()
      await page.keyboard.press('Escape')
      await tap(page,'builder:add:box')
    }finally{upload.resolve()}
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Saved · newer edits still local')
    await tap(page,'open:Share')
    assert.equal(await label(),'Save local changes')
    await tap(page,'cloud:save')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Version saved')
    assert.equal(calls.at(-1).body.base,calls[0].data.rev)
    assert.equal(count(),initial+1)
    assert.equal(await label(),'Save new version')
    await page.keyboard.press('Escape')
    await tap(page,'stagehand:undo')
    await tap(page,'open:Share')
    assert.equal(await label(),'Save local changes')
    await page.keyboard.press('Escape')
    await tap(page,'stagehand:redo')
    await tap(page,'open:Share')
    assert.equal(await label(),'Save new version')
    return
  }
  if(conflict){
    await tap(page,'open:Share')
    await tap(page,'cloud:create')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='cloud:save'))
    const first=calls.at(-1),{id,token,rev}=first.data
    const original=(await state(page)).scene.triangles
    if(conflict==='lostCreate'){
      assert.deepEqual(calls.map(c=>c.body.action),['create','recover'])
      assert.deepEqual(calls[1].data,calls[0].data)
      assert.deepEqual(Object.keys(calls[1].body).sort(),['action','creationKey'])
      assert(!JSON.stringify(await state(page)).includes(calls[0].body.creationKey))
      await page.keyboard.press('Escape')
      await tap(page,'builder:add:door')
      await tap(page,'open:Share')
      assert.equal((await state(page)).hits.find(h=>h.key==='cloud:save')?.label,'Save local changes')
      await tap(page,'cloud:save')
      await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state)
        .hits.some(h=>h.key==='cloud:save'&&h.label==='Save new version'))
      assert.deepEqual(calls.map(c=>c.body.action),['create','recover','save'])
      assert.equal(calls[2].body.id,id)
      assert.equal(calls[2].body.base,rev)
      assert.equal(calls[2].body.token,token)
      assert(!JSON.stringify(calls[2].body).includes(calls[0].body.creationKey))
      assert.equal(calls[2].data.history.length,2)
      return
    }
    await page.keyboard.press('Escape')
    await tap(page,'builder:add:door')
    const local=await state(page)
    assert(local.scene.triangles>original)
    await tap(page,'open:Share')
    const publish=base=>exchange({action:'save',id,token,base,document:first.body.document})
    const lost=conflict==='lostReply'
    const next=lost?null:await publish(rev)
    if(next)assert.equal(next.code,200)
    await tap(page,'cloud:save')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='cloud:latest'))
    assert.deepEqual(calls.map(c=>[c.body.action,c.code]),[['create',200],['save',lost?200:409],['history',200]])
    assert.equal(calls[1].body.base,rev)
    assert(!calls[2].body.document && !calls[2].data.document)
    assert(!(await state(page)).hits.some(h=>['cloud:save','cloud:rotate'].includes(h.key)))
    const newer=await publish((next||calls[1]).data.rev)
    assert.equal(newer.code,200)
    await tap(page,'cloud:refresh')
    assert.equal(calls.at(-1).body.action,'history')
    const opened=context.waitForEvent('page')
    await tap(page,'cloud:latest')
    const other=await opened
    await tap(other,'open:Share')
    assert.equal(calls.at(-1).body.revision,newer.data.rev)
    assert(!calls.at(-1).body.token)
    assert(!(await state(other)).hits.some(h=>h.key==='cloud:save'))
    assert.equal((await state(other)).scene.triangles,original)
    await other.close()
    assert.equal((await state(page)).scene.triangles,local.scene.triangles)
    assert.equal((await state(page)).commands,local.commands)
    await tap(page,'cloud:create')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='cloud:save'))
    const copy=calls.at(-1)
    assert.equal(copy.body.action,'create')
    assert.notEqual(copy.data.id,id)
    assert(!copy.body.token)
    assert.deepEqual(copy.body.document.bundle.project.scene,calls[1].body.document.bundle.project.scene)
    assert.equal((await exchange({action:'history',id})).data.history[0].rev,newer.data.rev)
    if(lost){
      page.once('dialog',dialog=>dialog.accept())
      await tap(page,'cloud:rotate')
      await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Edit link replaced. Save a copy.')
      assert.deepEqual(calls.slice(-2).map(c=>c.body.action),['rotate','history'])
      assert.equal(calls.at(-1).body.id,copy.data.id)
      assert.equal(calls.at(-1).data.writable,false)
      assert(!(await state(page)).hits.some(h=>['cloud:save','cloud:rotate','cloud:edit'].includes(h.key)))
      assert.equal((await state(page)).scene.triangles,local.scene.triangles)
      assert.equal((await state(page)).commands,local.commands)
    }
    return
  }
  if(stale){
    await page.evaluate(()=>{
      window.copies=[]
      Object.defineProperty(navigator,'clipboard',{value:{writeText:async value=>window.copies.push(value.includes('edit='))}})
    })
    const copies=()=>page.evaluate(()=>window.copies)
    const label=async key=>(await state(page)).hits.find(h=>h.key===key)?.label
    await tap(page,'open:Share')
    await tap(page,'cloud:create')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='cloud:edit'))
    const first=calls.at(-1),{id,token,rev}=first.data
    assert.doesNotMatch(await label('cloud:edit'),/includes chat/)
    await tap(page,'cloud:view')
    await page.waitForFunction(()=>window.copies.length===1)
    assert.deepEqual(await copies(),[false])
    const other=structuredClone(first.body.document)
    const scene=other.bundle.project.scene
    scene.extensions??={}
    scene.extension_versions??={}
    scene.extensions['schema.stagehand']={version:1,messages:[{prompt:'other-private-note',reply:'local',status:'Applied'}]}
    scene.extension_versions['schema.stagehand']=1
    const next=await exchange({action:'save',id,token,base:rev,document:other,includeChat:true})
    assert.equal(next.code,200)
    if(new URL(base).hostname==='127.0.0.1'){
      let issued=0
      await context.route('**/api/invites',async route=>{
        issued++
        await route.fulfill({json:{invite:'a'.repeat(32)}})
      })
      await page.evaluate(()=>window.studioCloud(JSON.stringify({action:'invite'})))
      const panel=page.locator('#aiInvite')
      await panel.locator('[name=project]').check()
      const submit=async()=>{
        await panel.locator('[name=code]').fill('disposable')
        await panel.locator('[type=submit]').click()
      }
      await submit()
      await panel.locator('output').filter({hasText:'Versions changed'}).waitFor()
      assert.equal(issued,0)
      assert.match(await panel.locator('[data-tip]').innerText(),/chat history/)
      await submit()
      await panel.locator('[data-copy]').waitFor()
      assert.equal(issued,1)
      await panel.locator('header button').click()
    }
    await tap(page,'cloud:view')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='cloud:edit'&&h.label.includes('includes chat')))
    assert.deepEqual(await copies(),[false])
    const checked=calls.at(-1)
    assert.equal(checked.body.action,'history')
    assert(!checked.body.token && !checked.data.document)
    assert.match(await label('cloud:edit'),/includes chat/)
    assert.match(await label('cloud:create'),/without chat/)
    await tap(page,'cloud:edit')
    await page.waitForFunction(()=>window.copies.length===2)
    assert.deepEqual(await copies(),[false,true])
    assert(await label('cloud:latest'))
    assert.equal(await label('cloud:save'),undefined)
    assert.equal((await exchange({action:'rotate',id,token,base:next.data.rev})).code,200)
    await tap(page,'cloud:edit')
    await page.waitForFunction(()=>!JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='cloud:edit'))
    assert.deepEqual(await copies(),[false,true])
    assert.equal(await label('cloud:edit'),undefined)
    assert(await label('cloud:view'))
    return
  }
  if(privacy){
    const testInvite='disposable'.padEnd(32,'0')
    await page.evaluate(value=>sessionStorage.setItem('temple.invite',value),testInvite)
    await tap(page,'stagehand:example:1')
    await tap(page,'stagehand:apply')
    await tap(page,'open:Share')
    await tap(page,'cloud:chat')
    await tap(page,'cloud:create')
    const review=page.getByRole('dialog',{name:'Review chat before saving'})
    await review.waitFor()
    assert.equal(calls.length,0)
    const shown=await review.locator('article').textContent()
    await review.getByText('Cancel',{exact:true}).click()
    assert.equal(calls.length,0)
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Save cancelled')
    await tap(page,'cloud:create')
    await review.getByText('Save with chat',{exact:true}).click()
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='cloud:report'))
    const first=calls[0]
    assert(!JSON.stringify(first.body).includes(testInvite))
    assert.equal(first.body.includeChat,true)
    const record=first.body.document.bundle.project.scene.extensions['schema.stagehand']
    const prompt=record.messages.at(-1).prompt
    assert(prompt.length>3)
    assert(shown.includes(prompt))
    assert(shown.includes(record.messages.at(-1).reply))
    const reports=require('./cloud/reports.cjs').createHandler(store,{secret:'test-'.repeat(8)})
    const actions=[]
    await page.route('**/api/reports',async route=>{
      const body=route.request().postDataJSON()
      actions.push(body.action)
      const reply={code:200,setHeader(){},status(n){this.code=n;return this},json(data){this.data=data}}
      await reports({method:'POST',headers:{host:'test.local',origin:'https://test.local','content-type':'application/json'},body},reply)
      await route.fulfill({status:reply.code,json:reply.data})
    })
    await tap(page,'cloud:report')
    const dialog=page.getByRole('dialog',{name:'Review development report'})
    await dialog.waitFor()
    assert((await dialog.textContent()).includes(prompt))
    const submit=dialog.getByText('Send report',{exact:true})
    assert(await submit.isDisabled())
    assert.deepEqual(actions,['preview'])
    await dialog.getByRole('checkbox').check()
    await submit.click()
    const receipt=page.getByRole('dialog',{name:'Report ready'})
    await receipt.waitFor()
    assert.match(await receipt.locator('article').textContent(),/^[A-Za-z0-9_-]{32}$/)
    await receipt.getByText('Delete report',{exact:true}).click()
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Report deleted')
    assert.deepEqual(actions,['preview','submit','delete'])
    const label=async key=>(await state(page)).hits.find(h=>h.key===key)?.label
    // The click can be painted before the project handler finishes. Wait for
    // this write and for Studio to consume its result before the next edit.
    const write=async (p,action)=>{
      const [response]=await Promise.all([
        p.waitForResponse(r=>new URL(r.url()).pathname==='/api/projects' &&
          r.request().method()==='POST' && r.request().postDataJSON().action===action),
        tap(p,'cloud:'+action)
      ])
      assert.equal(response.status(),200)
      assert.equal(await response.finished(),null)
      const {frame}=await state(p)
      await p.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
    }
    assert.match(await label('cloud:view'),/includes chat/)
    assert.match(await label('cloud:chat'),/No chat/)
    await write(page,'save')
    assert.equal(calls[1].body.includeChat,false)
    assert(!JSON.stringify(calls[1].body.document).includes(prompt))
    assert.deepEqual(calls[1].data.history.map(v=>v.chat),[false,true])
    assert.match(await label('cloud:edit'),/includes chat/)
    assert.match(await label('cloud:create'),/without chat/)
    await write(page,'create')
    const copy=calls[2]
    assert(!JSON.stringify(copy.body).includes(testInvite))
    assert.equal(copy.body.action,'create')
    assert(!copy.body.token && !copy.body.id && !copy.body.includeChat)
    assert.notEqual(copy.data.id,first.data.id)
    assert.notEqual(copy.data.token,first.data.token)
    assert.deepEqual(copy.data.history.map(v=>v.chat),[false])
    assert.deepEqual(copy.body.document,calls[1].body.document)
    assert.equal(await label('cloud:edit'),'Copy edit link')
    // Removing AI access must leave the project link and its permissions intact.
    await page.evaluate(()=>sessionStorage.removeItem('temple.invite'))
    await write(page,'save')
    assert.equal(calls[3].code,200)
    assert.equal(calls[3].body.id,copy.data.id)
    // Simulate a different user with no cookies, local project or AI invite.
    const clean=await context.browser().newContext({serviceWorkers:'block',viewport:page.viewportSize()})
    // Release the sender's GPU before cold-starting another Studio. The
    // recipient must restore the saved copy without a running sender.
    await page.goto('about:blank')
    await clean.route('**/*',route=>route.request().url().startsWith(base)&&
      !new URL(route.request().url()).pathname.startsWith('/api/')?route.continue():route.abort())
    await clean.route('**/api/projects',projectRoute)
    const recipient=await clean.newPage()
    try {
      await recipient.goto(base+'?inspect=motion#project='+copy.data.id+'&edit='+copy.data.token)
      await recipient.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}')
        .notice==='Opened for editing',null,{timeout:60000})
      assert.equal(await recipient.evaluate(()=>sessionStorage.getItem('temple.invite')),null)
      assert.equal(calls[4].body.action,'open')
      assert.equal(calls[4].body.id,copy.data.id)
      assert(!JSON.stringify(calls[4].data).includes(prompt))
      assert(!JSON.stringify(calls[4].data).includes('schema.stagehand'))
      assert(!JSON.stringify(calls[4].data).includes(first.data.token))
      const before=await state(recipient)
      await tap(recipient,'builder:add:column')
      const after=await state(recipient)
      assert.equal(after.commands,before.commands+1)
      assert(after.scene.triangles>before.scene.triangles)
      await tap(recipient,'open:Share')
      await write(recipient,'save')
      assert.equal(calls[5].code,200)
      assert.equal(calls[5].body.id,copy.data.id)
      const nodes=doc=>doc.bundle.project.scene.nodes
      const prior=nodes(calls[4].data.document)
      const added=Object.entries(nodes(calls[5].body.document)).filter(([id])=>!Object.hasOwn(prior,id))
      assert.deepEqual(added.map(([,node])=>node.kind),['column'])
      assert.deepEqual(calls[5].data.history.map(v=>v.chat),[false,false,false])
    } finally { await clean.close() }
    return
  }
  if(glb){
    const kit=(await state(page)).scene.triangles
    const [picker]=await Promise.all([page.waitForEvent('filechooser'),tap(page,'builder:import')])
    await picker.setFiles(require('node:path').join(__dirname,'../Examples/Steps.glb'))
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).scene.triangles>n,kit)
    await tap(page,'builder:library:kit')
  }
  await tap(page,'builder:add:door')
  const original=(await state(page)).scene.triangles
  await tap(page,'open:Share')
  await tap(page,'cloud:create')
  assert.equal(calls[0].code,200)
  const first=calls[0].data
  if(glb)assert.equal(Object.keys(calls[0].body.document.bundle.resources).length,1)
  await page.goto('about:blank')
  await page.goto(base+'?inspect=motion#project='+first.id+'&edit='+first.token)
  if(glb)await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').scene?.triangles===n,original)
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
  if(glb)for(const i of [2,4])assert.deepEqual(calls[i].body.document.bundle.resources,calls[0].body.document.bundle.resources)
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
