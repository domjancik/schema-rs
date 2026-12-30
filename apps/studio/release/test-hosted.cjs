// Explicit opt-in. This creates one retained, synthetic, capture-only project.
// Use a disposable browser. Never log URL fragments, requests or response bodies.
const assert = require('node:assert/strict')
const origin = 'https://schema-temple-builder-studio-preview.vercel.app'
const endpoint = origin + '/api/projects'
const state = page => page.evaluate(() => JSON.parse(document.querySelector('#studio')?.dataset.state || '{}'))
async function tap(page,key) {
  await page.bringToFront()
  const hit = await page.waitForFunction(key =>
    JSON.parse(document.querySelector('#studio')?.dataset.state || '{}').hits?.find(h => h.key === key),key)
  const {x,y,w,h} = (await hit.jsonValue()).r
  await page.mouse.click(x+w/2,y+h/2)
  await page.waitForTimeout(550)
}
async function exchange(page,action,trigger,status=200) {
  const [res] = await Promise.all([
    page.waitForResponse(r=>r.url()===endpoint && r.request().postDataJSON().action===action),
    trigger()
  ])
  if(res.status()!==status)console.log('Unexpected',action,'HTTP',res.status(),'expected',status)
  assert.equal(res.status(),status,action+' status')
  assert.match(res.headers()['cache-control'],/no-store/)
  const data=await res.json()
  if(status===200){
    assert(data.rev && data.history.every(h=>h.chat===false))
    assert(!data.document?.bundle.project.output.enabled)
  }
  console.log(action,status,data.history?.length ?? 'conflict')
  return data
}
async function copy(page,mode){
  await page.evaluate(()=>{window.testLink=null})
  await tap(page,'cloud:'+mode)
  await page.waitForFunction(()=>!!window.testLink)
  const url=await page.evaluate(()=>window.testLink)
  assert(url && new URL(url).origin===origin)
  const params=new URLSearchParams(new URL(url).hash.slice(1))
  assert(params.get('project') && !params.has('invite'))
  assert.equal(params.has('edit'),mode==='edit')
  return params
}
module.exports=async function hosted(browser,{createTestProject=false,loseCreationReply=false}={}){
  assert.equal(createTestProject,true,'Live storage requires explicit opt-in')
  const contexts=[]
  async function fresh(){
    const context=await browser.newContext({viewport:{width:1550,height:960},serviceWorkers:'block'})
    contexts.push(context)
    const page=await context.newPage()
    await page.addInitScript(()=>{
      // Exercise Copy without touching the operator's system clipboard.
      Object.defineProperty(navigator,'clipboard',{value:{writeText:async value=>{window.testLink=value}}})
    })
    await page.route('**/api/stagehand',route=>route.abort())
    return page
  }
  async function open(params,triangles,writable,versions){
    const page=await fresh()
    const data=await exchange(page,'open',()=>page.goto(origin+'/?inspect=motion#'+params))
    assert.equal(data.writable,writable)
    assert.equal(data.history.length,versions)
    assert(!data.token)
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}')
      .hits?.some(h=>h.key==='builder:add:column'))
    await page.waitForTimeout(950)
    const actual=(await state(page)).scene.triangles
    console.log('Reopened geometry',actual,'expected',triangles)
    assert.equal(actual,triangles)
    assert(await page.evaluate(()=>!location.hash && !sessionStorage.getItem('temple.invite')))
    return page
  }
  try{
    const owner=await fresh()
    owner.on('response',r=>{
      if(r.url()===endpoint && r.request().postDataJSON().action==='history')
        console.log('History HTTP',r.status())
    })
    await owner.goto(origin+'/?workspace=temple&inspect=motion')
    await owner.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').scene?.triangles>500)
    await owner.waitForTimeout(1100)
    const original=(await state(owner)).scene.triangles
    await tap(owner,'builder:add:door')
    const initial=(await state(owner)).scene.triangles
    console.log('Added door',original,initial)
    assert(initial>original)
    await tap(owner,'open:Share')
    let created
    if(loseCreationReply){
      await owner.route(endpoint,async route=>{
        if(route.request().postDataJSON().action!=='create')return route.continue()
        if(created)return route.abort()
        const response=await route.fetch({maxRedirects:0,maxRetries:0})
        if(!response.ok())return route.fulfill({response})
        created=await response.json()
        return route.fulfill({status:200,contentType:'application/json',body:'{"rev":'})
      })
    }
    const first=await exchange(owner,loseCreationReply?'recover':'create',()=>tap(owner,'cloud:create'))
    if(loseCreationReply){
      assert(created && created.id===first.id && created.token===first.token && created.rev===first.rev)
      assert.equal(first.history.length,1)
    }
    const edit=await copy(owner,'edit')
    const view=await copy(owner,'view')
    assert(edit.get('project')===first.id && edit.get('edit')===first.token)
    assert(view.get('project')===first.id)
    const editor=await open(edit,initial,true,1)
    console.log('Open editor')
    await tap(editor,'builder:add:column')
    const changed=(await state(editor)).scene.triangles
    assert(changed>initial)
    await tap(editor,'open:Share')
    const save=await exchange(editor,'save',()=>tap(editor,'cloud:save'))
    assert(save.rev!==first.rev && save.history[1].rev===first.rev)
    // Let the browser finish its automatic metadata check even when the
    // storage service returns an unexpected status. Still fail that response.
    const conflictError=await exchange(owner,'save',()=>tap(owner,'cloud:save'),409)
      .then(()=>null,error=>error)
    await owner.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state)
      .hits.some(h=>h.key==='cloud:latest'))
    assert(!(await state(owner)).hits.some(h=>h.key==='cloud:save'||h.key==='cloud:rotate'))
    const [latest,loaded]=await Promise.all([
      owner.context().waitForEvent('page'),
      owner.context().waitForEvent('response',res=>res.url()===endpoint && res.request().postDataJSON().action==='open'),
      tap(owner,'cloud:latest')
    ])
    const request=loaded.request().postDataJSON()
    assert(request.revision===save.rev && !request.token)
    assert(loaded.ok() && (await loaded.json()).writable===false)
    await latest.waitForFunction(()=>!location.hash && [...document.querySelectorAll('#controls button')]
      .some(b=>b.textContent.startsWith('Place Column')))
    assert(await latest.evaluate(()=>window.opener===null && !sessionStorage.getItem('temple.invite')))
    await latest.close()
    assert.equal((await state(owner)).scene.triangles,initial)
    await owner.context().close()
    await editor.context().close()
    const reader=await open(view,changed,false,2)
    await tap(reader,'open:Share')
    assert(!(await state(reader)).hits.some(h=>h.key==='cloud:save'))
    await reader.context().close()
    const old=new URLSearchParams(view)
    old.set('revision',first.rev)
    const snapshot=await open(old,initial,false,2)
    await snapshot.context().close()
    const reopened=await open(edit,changed,true,2)
    await tap(reopened,'open:Share')
    assert((await state(reopened)).hits.some(h=>h.key==='cloud:save'))
    if(conflictError)throw conflictError
    console.log('Independent editor, viewer, conflict and snapshot verified',initial,changed)
  }finally{
    await Promise.all(contexts.map(c=>c.close()))
  }
}
