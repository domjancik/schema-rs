// Run against a packaged site. Use Chrome's real per-origin quota and restart
// the entire browser before reopening the project. No shared user profiles.
const assert=require('node:assert/strict')
const fs=require('node:fs/promises')
const os=require('node:os')
const path=require('node:path')
const {chromium}=require('playwright-core')
const serve=require('../serve.cjs')
const ready=require('./browser-port.cjs')
const chrome=require('./chrome.cjs')
const chat='extensions/schema.stagehand/state.json'
const options={...chrome,viewport:{width:1550,height:960},serviceWorkers:'block'}

async function withStudio(dir,base,workspace,run){
  const context=await chromium.launchPersistentContext(dir,options)
  try{
    const page=await context.newPage()
    const errors=[]
    page.on('pageerror',e=>errors.push(e.message))
    const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
    const tap=async key=>{
      const hit=await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key===k),key)
      const {x,y,w,h}=(await hit.jsonValue()).r
      const {frame}=await state()
      await page.mouse.click(x+w/2,y+h/2)
      await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame,{timeout:90000})
    }
    const projects=async()=>{
      if(!(await state()).hits.some(h=>h.key==='import:portable'))await tap('open:Projects')
    }
    const close=async()=>{
      const item=(await state()).hits.find(h=>h.key==='import:portable')
      if(item)await tap('close:'+item.pane)
    }
    const archive=async(include,expectChat=include)=>{
      await projects()
      if(include)await tap('portablechat')
      const [download]=await Promise.all([page.waitForEvent('download'),tap('export:portable')])
      const buffer=await fs.readFile(await download.path())
      const {files,objects}=JSON.parse(buffer)
      const data=new Map(objects)
      const rows=new Map(files.map(([key,id])=>[key,Buffer.from(data.get(id),'base64')]))
      assert.equal(rows.has(chat),expectChat)
      return {buffer,rows}
    }
    await page.goto(base+'?workspace='+workspace+'&inspect=motion')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').tick>6)
    await context.setOffline(true)
    await run({page,state,tap,projects,close,archive})
    assert.deepEqual(errors,[])
  }finally{await context.close()}
}

async function verify(base,profile){
  const prompt='Add animation from black using trigger with hold and attack decay'
  let original,edited,copy
  const stacks='content/init.json'
  const compare=({rows},expected)=>{
    for(const [name,bytes] of expected.rows){
      if(/^(content|extensions|resources|stacks)\//.test(name)||name==='config/scene.json')
        assert(rows.get(name)?.equals(bytes),name)
    }
  }
  await withStudio(profile,base,'temple',async({page,tap,archive,close})=>{
    await page.evaluate(()=>localStorage.setItem('test-space','x'.repeat(4100000)))
    await tap('builder:add:door')
    original=await archive(false)
    await close()
    await tap('stagehand:prompt')
    await page.keyboard.type(prompt)
    await page.keyboard.press('Enter')
    await tap('stagehand:apply')
    edited=await archive(true)
    assert.equal(JSON.parse(edited.rows.get(chat)).messages.at(-1).prompt,prompt)
    assert(!edited.rows.get(stacks).equals(original.rows.get(stacks)))
    const lamps=Object.entries(JSON.parse(edited.rows.get(stacks))).filter(([id])=>/^l(-\d+)?$/.test(id))
    assert.equal(lamps.length,9)
    for(const [id,[{root}]] of lamps){
      const envelope=root.drivers.Value
      assert.equal(envelope.behavior,'Modify.Value.AttackDecay',id)
      assert.equal(envelope.children[0].behavior,'Modify.Value.Hold',id)
      assert.equal(envelope.children[0].children[0].behavior,'Create.Value.Trigger',id)
    }
    await tap('save')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Project saved')
    const packed=await page.evaluate(()=>Object.entries(localStorage).find(([k])=>k.startsWith('schema-folder:saves/projects/'))?.[1])
    assert(packed.startsWith('schema-folder-zlib-v1:'))
    console.log('Compressed project saved',packed.length)
  })
  await withStudio(profile,base,'build',async({page,tap,projects,close,archive})=>{
    await projects()
    await tap('projects:0')
    await tap('projects:0')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).scene.triangles===883)
    compare(await archive(true),edited)
    await close()
    await tap('stagehand:undo')
    assert((await archive(false)).rows.get(stacks).equals(original.rows.get(stacks)))
    await close()
    await tap('stagehand:redo')
    copy=await archive(false)
    assert(copy.rows.get(stacks).equals(edited.rows.get(stacks)))
    assert.equal(await page.evaluate(()=>localStorage.getItem('test-space').length),4100000)
    console.log('Cold reopen, opt-in chat, undo and redo passed')
  })
  await withStudio('',base,'build',async({page,tap,projects,close,archive,state})=>{
    await projects()
    const [picker]=await Promise.all([page.waitForEvent('filechooser'),tap('import:portable')])
    await picker.setFiles({name:'copy.schema.json',mimeType:'application/json',buffer:copy.buffer})
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Bundle loaded')
    compare(await archive(true,false),copy)
    await close()
    const depth=(await state()).commands
    await tap('stagehand:example:1')
    await tap('stagehand:apply')
    // A fast GPU can present two frames before the queued click commits.
    await page.waitForFunction(before=>JSON.parse(document.querySelector('#studio').dataset.state).commands>before,depth)
    assert.equal((await state()).commands,depth+1)
    const recipient=await archive(true)
    assert(!recipient.rows.get(stacks).equals(copy.rows.get(stacks)))
    const messages=JSON.parse(recipient.rows.get(chat)).messages
    assert.equal(messages.length,1)
    assert.match(messages[0].prompt,/blue/i)
    await close()
    await tap('stagehand:undo')
    compare(await archive(false),copy)
    console.log('Independent offline editor changed the lights and undid the edit. Only its new chat was present.')
  })
}

async function main(){
  assert(process.env.STUDIO_TEST_SITE,'Set STUDIO_TEST_SITE to the packaged site')
  const profile=await fs.mkdtemp(path.join(os.tmpdir(),'studio-quota-'))
  const server=serve(0,process.env.STUDIO_TEST_SITE)
  try{
    await ready(server)
    await verify('http://127.0.0.1:'+server.address().port+'/',profile)
  }finally{
    server.close()
    await fs.rm(profile,{recursive:true,force:true,maxRetries:3})
  }
}
main().catch(e=>{console.error(e);process.exitCode=1})
