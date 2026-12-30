// Run the real administrator handler with disposable storage and no provider.
const assert=require('node:assert/strict')
const {createHandler}=require('./cloud/invites.cjs')
const setup=require('./cloud/test-store.cjs')
module.exports=async function admin(page,base){
  const store=setup(), code='disposable-admin'
  const env={COMMANDER_ADMIN_CODE:code,OPENAI_API_KEY:'fake-key'}
  const serve=store.requestFor(createHandler(store.blob,env))
  // Exercise the real Preview hostname without contacting Vercel. Only the
  // local package and in-memory invite handler may serve this page.
  const origin='https://schema-temple-builder-studio-preview.vercel.app'
  assert.equal(new URL(base).hostname,'127.0.0.1')
  await page.route('**/*',async route=>{
    const url=new URL(route.request().url())
    if(url.origin!==origin||url.pathname.startsWith('/api/'))return route.abort()
    const response=await page.request.get(base+url.pathname.slice(1),{maxRedirects:0})
    await route.fulfill({response})
  })
  const calls=[]
  await page.route('**/api/invites',async route=>{
    const request=route.request(),body=request.postDataJSON()
    assert.equal(request.method(),'POST')
    calls.push(body)
    const res=await serve(body)
    await route.fulfill({status:res.code,json:res.data})
  })
  await page.goto(origin+'/?workspace=build&inspect=motion')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').tick>5)
  const open=()=>page.evaluate(()=>window.studioCloud(JSON.stringify({action:'invite'})))
  await open()
  const form=page.locator('#aiInvite'), target=form.locator('[name=targetLink]')
  assert(await form.locator('[type=submit]').isEnabled())
  assert(await form.locator('[data-mode]').isEnabled())
  const submit=async()=>{
    await form.locator('[name=code]').fill(code)
    await form.locator('[type=submit]').click()
  }
  await submit()
  const link=form.locator('[name=link]')
  await link.waitFor()
  assert.deepEqual(calls,[{action:'invite',code,limit:50}])
  const url=new URL(await link.inputValue()),hash=new URLSearchParams(url.hash.slice(1))
  const invite=hash.get('invite')
  assert.equal(url.origin,origin)
  assert.equal(invite.length,32)
  let plans=0
  const draft=store.requestFor(require('./cloud/access.cjs').createHandler(store.blob,env,async()=>{
    plans++
    return {actions:[],reply:'Ready'}
  }))
  const request={prompt:'Describe the selection',context:{permissions:{}}}
  assert.equal((await draft(request)).code,403)
  assert.equal((await draft({...request,invite})).code,200)
  assert.equal(plans,1)
  await form.locator('header button').click()
  await open()
  await form.locator('[data-mode]').click()
  await target.fill('https://elsewhere.invalid/#invite='+invite)
  await submit()
  await form.locator('output').filter({hasText:'from this site'}).waitFor()
  assert.equal(calls.length,1)
  hash.set('project','p'.repeat(32))
  hash.set('edit','e'.repeat(32))
  url.hash=hash.toString()
  await target.fill(url.href)
  await submit()
  await form.locator('output').filter({hasText:'AI access revoked'}).waitFor()
  assert.deepEqual(calls[1],{action:'revoke',code,invite})
  assert.equal((await draft({...request,invite})).code,403)
  assert.equal(plans,1)
  assert.equal(await target.inputValue(),'')
  assert.equal(await form.locator('[name=code]').inputValue(),'')
  const state=await page.locator('#studio').getAttribute('data-state')
  for(const secret of [invite,code,hash.get('edit')])assert(!state.includes(secret))
  await form.locator('[data-mode]').click()
  await form.locator('[name=unlimited]').check()
  await submit()
  await link.waitFor()
  assert.equal(calls[2].limit,'unlimited')
  assert.notEqual(new URLSearchParams(new URL(await link.inputValue()).hash.slice(1)).get('invite'),invite)
}
