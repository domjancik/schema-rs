// Exercise the escape route while the first cloud request has no response.
// The recipient gets only the file. It must not inherit browser state or a link.
const assert=require('node:assert/strict')
const fs=require('node:fs')

module.exports=async function stalledBackup(page,base){
  const wait=(p,key)=>p.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}')
    .hits?.find(h=>h.key===k),key)
  const tap=async(p,key)=>{
    const {x,y,w,h}=(await (await wait(p,key)).jsonValue()).r
    await p.mouse.click(x+w/2,y+h/2)
  }
  const download=async p=>{
    const [file]=await Promise.all([p.waitForEvent('download'),tap(p,'cloud:backup')])
    return fs.readFileSync(await file.path())
  }
  const unpack=buffer=>{
    const {objects,files}=JSON.parse(buffer)
    const data=new Map(objects)
    return new Map(files.map(([name,id])=>[name,Buffer.from(data.get(id),'base64')]))
  }
  const chat='extensions/schema.stagehand/state.json'
  const prompt='Add animation from black using trigger with hold and attack decay'
  const pasted='Abcd_19-'.repeat(4)
  const shared='Explain this #edit=[hidden]'
  let ai
  await page.addInitScript(()=>sessionStorage.setItem('temple.invite','i'.repeat(32)))
  await page.route('**/api/stagehand',async route=>{
    ai=route.request().postDataJSON()
    await route.fulfill({json:{actions:[],reply:'Keep #invite='+pasted+' private'}})
  })
  const pending=Promise.withResolvers(),release=Promise.withResolvers()
  const requests=[]
  await page.route('**/api/projects',async route=>{
    requests.push(route.request().postDataJSON())
    pending.resolve(route.request().postDataJSON())
    await release.promise
    await route.fulfill({status:200,body:'temporarily unavailable',contentType:'text/plain'})
  })
  await page.goto(base+'?workspace=temple&inspect=motion')
  await tap(page,'stagehand:example:0')
  await tap(page,'stagehand:cancel')
  await tap(page,'stagehand:prompt')
  await page.keyboard.type(prompt)
  await page.keyboard.press('Enter')
  await tap(page,'stagehand:apply')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).commands===1)
  await tap(page,'stagehand:ai')
  await wait(page,'stagehand:controls')
  await tap(page,'stagehand:prompt')
  await page.keyboard.type('Explain this #edit='+pasted)
  const response=page.waitForResponse('**/api/stagehand')
  await page.keyboard.press('Enter')
  await response
  assert.equal(ai.prompt,shared)
  assert.equal(ai.invite,'i'.repeat(32))
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits
    .some(h=>/^stagehand:reuse:[1-9]/.test(h.key)))
  await tap(page,'open:Share')
  await tap(page,'cloud:chat')
  await tap(page,'cloud:create')
  await page.getByRole('button',{name:'Save with chat',exact:true}).click()
  let raw
  try {
    const sent=await pending.promise
    assert.equal(sent.action,'create')
    assert.equal(sent.includeChat,true)
    const messages=sent.document.bundle.project.scene.extensions['schema.stagehand'].messages
    assert.deepEqual(messages.map(m=>m.prompt),[prompt,shared])
    assert.equal(messages[1].reply,'Keep #invite=[hidden] private')
    assert(!JSON.stringify(sent.document).includes(pasted))
    raw=await download(page)
    assert.equal(requests.length,1)
  } finally {release.resolve()}
  const before=unpack(raw)
  assert.deepEqual(JSON.parse(before.get(chat)).messages.map(m=>m.prompt),[prompt,shared])
  for(const data of before.values())assert(!data.includes(pasted))
  const lamps=Object.entries(JSON.parse(before.get('content/init.json'))).filter(([id])=>/^l(-\d+)?$/.test(id))
  assert.equal(lamps.length,9)
  for(const [id,[{root}]] of lamps){
    assert.equal(root.behavior,'Modify.Color.Dim',id)
    const envelope=root.drivers.Value
    assert.equal(envelope.behavior,'Modify.Value.AttackDecay',id)
    assert.equal(envelope.children[0].behavior,'Modify.Value.Hold',id)
    assert.equal(envelope.children[0].children[0].behavior,'Create.Value.Trigger',id)
  }
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Save unconfirmed. Download a backup.')
  assert.deepEqual(requests.map(r=>r.action),['create','recover'])
  assert.deepEqual(Object.keys(requests[1]).sort(),['action','creationKey'])
  assert(!raw.includes(requests[0].creationKey))
  const receiver=await page.context().browser().newContext({serviceWorkers:'block',viewport:{width:1550,height:960}})
  try {
    await receiver.route('**/*',r=>new URL(r.request().url()).origin===new URL(base).origin?r.continue():r.abort())
    const other=await receiver.newPage()
    await other.goto(base+'?workspace=build&inspect=motion')
    await tap(other,'open:Projects')
    await receiver.setOffline(true)
    const [chooser]=await Promise.all([other.waitForEvent('filechooser'),tap(other,'import:portable')])
    await chooser.setFiles({name:'backup.schema.json',mimeType:'application/json',buffer:raw})
    await other.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Bundle loaded')
    await other.keyboard.press('Escape')
    await tap(other,'open:Share')
    const controls=await other.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.map(h=>h.key))
    assert(!controls.includes('cloud:save'))
    assert(!unpack(await download(other)).has(chat))
    await tap(other,'cloud:chat')
    const restored=unpack(await download(other))
    for(const [name,data] of before){
      if(/^(content|extensions|resources|stacks)\//.test(name)||name==='config/scene.json')
        assert.deepEqual(restored.get(name),data,name)
    }
  } finally {await receiver.close()}
}
