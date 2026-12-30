// Two separate profiles, the real project handler, and a disposable private store.
// Never send the project, token or draft to an external service.
const assert=require('node:assert/strict')
const memoryStore=require('./cloud/test-store.cjs')

module.exports=async function previewIsolation(page,base){
  const viewer=await page.context().browser().newContext({serviceWorkers:'block',viewport:{width:1550,height:960}})
  const serve=memoryStore()
  const errors=[]
  const requests=[]
  const route=async r=>{
    const body=r.request().postDataJSON()
    const res=await serve(body)
    requests.push({body,...res})
    await r.fulfill({status:res.code,json:res.data})
  }
  const state=p=>p.evaluate(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}'))
  const wait=(p,k)=>p.waitForFunction(key=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key===key),k)
  const tap=async(p,k)=>{
    const hit=await wait(p,k)
    const {x,y,w,h}=(await hit.jsonValue()).r
    await p.mouse.click(x+w/2,y+h/2)
  }
  const triangles=(p,n)=>p.waitForFunction(n=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').scene?.triangles===n,n)
  const prompt='Place a column'
  const committed=(bundle,applied)=>{
    const {project}=bundle
    assert.equal(project.output.enabled,false)
    const kinds=Object.values(project.scene.nodes).map(n=>n.kind)
    assert.equal(kinds.filter(k=>k==='box').length,1)
    assert.equal(kinds.filter(k=>k==='column').length,Number(applied))
    const messages=project.scene.extensions?.['schema.stagehand']?.messages||[]
    if(applied){
      assert.equal(messages.length,1)
      assert.equal(messages[0].status,'Applied')
      const {changes}=messages[0].applied
      assert.equal(changes.length,1)
      assert.equal(changes[0].kind,'object')
      assert.equal(project.scene.nodes[changes[0].id].kind,'column')
      assert(JSON.stringify(messages[0]).includes(prompt))
    }else{
      assert.equal(messages.length,0)
      assert(!JSON.stringify(bundle).includes(prompt))
    }
  }
  try{
    await viewer.route('**/*',r=>{
      const url=new URL(r.request().url())
      if(url.origin===new URL(base).origin&&!url.pathname.startsWith('/api/'))return r.continue()
      errors.push('Unexpected viewer request')
      return r.abort()
    })
    for(const context of [page.context(),viewer])await context.route(base+'api/projects',route)
    const reader=await viewer.newPage()
    reader.on('pageerror',e=>errors.push(e.message))
    const open=async(id,expected,applied)=>{
      await reader.goto(base+'?inspect=motion&visit='+Number(applied)+'#project='+id)
      await triangles(reader,expected)
      const result=requests.at(-1)
      assert.equal(result.body.action,'open')
      assert(!result.body.token)
      assert.equal(result.code,200)
      assert.equal(result.data.writable,false)
      assert.deepEqual(result.data.history.map(h=>h.chat),applied?[true,false]:[false])
      committed(result.data.document.bundle,applied)
    }
    await page.goto(base+'?workspace=build&inspect=motion')
    await tap(page,'builder:add:box')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).scene.triangles>0)
    const before=await state(page)
    await tap(page,'stagehand:scene')
    await tap(page,'stagehand:example:5')
    await wait(page,'stagehand:apply')
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).scene.triangles>n,before.scene.triangles)
    const preview=await state(page)
    assert.equal(preview.commands,before.commands)
    await tap(page,'open:Share')
    await tap(page,'cloud:chat')
    await tap(page,'cloud:create')
    await wait(page,'cloud:edit')
    const first=requests.find(r=>r.body.action==='create')
    assert.equal(first.code,200)
    assert.equal(first.body.includeChat,true)
    committed(first.body.document.bundle,false)
    await open(first.data.id,before.scene.triangles,false)
    await page.keyboard.press('Escape')
    await tap(page,'stagehand:apply')
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).commands===n,before.commands+1)
    await triangles(page,preview.scene.triangles)
    await tap(page,'open:Share')
    await tap(page,'cloud:chat')
    await tap(page,'cloud:save')
    await page.getByRole('button',{name:'Save with chat',exact:true}).click()
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Version saved')
    const second=requests.find(r=>r.body.action==='save')
    assert.equal(second.code,200)
    assert.equal(second.body.base,first.data.rev)
    assert.equal(second.body.includeChat,true)
    committed(second.body.document.bundle,true)
    await open(first.data.id,preview.scene.triangles,true)
    assert.deepEqual(errors,[])
    console.log('Only the applied module and chat reached the viewer. Capture remained disarmed.')
  }finally{
    await viewer.close()
  }
}
