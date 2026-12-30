// node release/test-rollback.cjs previous/site candidate/site
// Exercise the actual packaged workers. Regenerating either would mask regressions.
const {chromium}=require('playwright-core')
const {assets}=require('./shell.cjs')
const http=require('node:http')
const fs=require('node:fs')
const path=require('node:path')
const assert=require('node:assert/strict')
const ready=require('./browser-port.cjs')
const [prior,next]=process.argv.slice(2)
let site=prior
const types={...assets,'sw.js':'text/javascript','version.json':'application/json'}
const server=http.createServer((req,res)=>{
  const name=new URL(req.url,'http://localhost').pathname.slice(1)||'index.html'
  if(req.method!=='GET'||!Object.hasOwn(types,name))return res.writeHead(404).end()
  res.writeHead(200,{'Content-Type':types[name],'Cache-Control':'no-cache'})
  res.write(fs.readFileSync(path.join(site,name)))
  res.end(site===next && name==='index.html' ? '<script>window.previewToolbar=true</script>' : '')
})
async function run(){
  const version=dir=>JSON.parse(fs.readFileSync(path.join(dir,'sw.js'),'utf8').split('\n')[0].split(' = ')[1])
  assert.notEqual(version(prior),version(next))
  server.listen(0,'127.0.0.1')
  await ready(server)
  const url='http://127.0.0.1:'+server.address().port+'/'
  const ctx=await chromium.launchPersistentContext('',{...require('./chrome.cjs'),viewport:{width:1550,height:960}})
  let page
  const rows=()=>page.evaluate(()=>JSON.stringify(Object.entries(localStorage).filter(([k])=>k.startsWith('schema-folder:saves/projects/')).sort()))
  const open=async()=>{
    page=await ctx.newPage()
    await page.goto(url+'?workspace=temple&inspect=motion')
    await page.waitForFunction(()=>navigator.serviceWorker.controller&&JSON.parse(document.querySelector('#studio').dataset.state||'{}').scene?.triangles>500)
    console.log('Opened',version(site).slice(0,12))
  }
  const change=async dir=>{
    const saved=await rows()
    site=dir
    // Chrome may defer an explicit update for over a minute. Keep the
    // installation deadline separate from activation after closing the tab.
    const target=version(dir).slice(0,12)
    console.log('Requesting worker',target)
    let timeout
    try{
      await Promise.race([
        page.evaluate(async()=>{await (await navigator.serviceWorker.ready).update()}),
        new Promise((_,reject)=>{
          timeout=setTimeout(()=>reject(Error('Worker update request timed out for '+target)),150000)
        })
      ])
    }finally{clearTimeout(timeout)}
    await page.waitForFunction(async()=>!!(await navigator.serviceWorker.ready).waiting)
    console.log('Worker installed, closing prior tab',target)
    assert.ok(saved===await rows())
    await page.close()
    const worker=ctx.serviceWorkers().at(-1)
    await worker.evaluate(async v=>{
      for(let i=0;i<160;i++){
        const keys=await caches.keys()
        if(!self.registration.waiting&&keys.length===1&&keys[0].endsWith(v))return
        await new Promise(resolve=>setTimeout(resolve,100))
      }
      throw Error('Worker failed to replace its cache')
    },version(dir))
  }
  const wait=key=>page.waitForFunction(key=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key===key),key)
  const tap=async key=>{
    await wait(key)
    const r=await page.evaluate(key=>JSON.parse(document.querySelector('#studio').dataset.state).hits.find(h=>h.key===key).r,key)
    await page.mouse.click(r.x+r.w/2,r.y+r.h/2)
    const frame=await page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state).frame)
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n,frame)
  }
  const archive=async()=>{
    await tap('portablechat')
    const [file]=await Promise.all([page.waitForEvent('download'),tap('export:portable')])
    const {files,objects}=JSON.parse(fs.readFileSync(await file.path()))
    const index=new Map(files),data=new Map(objects)
    const read=name=>JSON.parse(Buffer.from(data.get(index.get(name)),'base64'))
    return {
      nodes:read('config/scene.json').nodes,
      content:read('content/init.json'),
      chat:read('extensions/schema.stagehand/state.json').messages
    }
  }
  const reopen=async()=>{
    await tap('open:Projects')
    await tap('projects:0')
    await tap('projects:0')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).scene.triangles===883)
    if(!await page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='portablechat')))
      await tap('open:Projects')
    return archive()
  }
  try{
    await open()
    await change(next)
    await open()
    assert.equal(await page.evaluate(()=>window.previewToolbar),true)
    await tap('builder:add:door')
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).scene.triangles===883)
    await tap('stagehand:example:1')
    await tap('stagehand:apply')
    await tap('open:Projects')
    await tap('save')
    await wait('projects:0')
    const original=await archive()
    assert.match(original.chat.at(-1).prompt,/blue/i)
    assert.ok(Object.keys(original.content).length>=9)
    const saved=await rows()
    assert.ok(saved.length>100)
    console.log('Saved door, lighting and conversation')
    await change(prior)
    await open()
    assert.deepEqual(await reopen(),original)
    assert.ok(saved===await rows())
    console.log('Prior build opened candidate save unchanged')
    await change(next)
    await ctx.setOffline(true)
    page=await ctx.newPage()
    // Only ordinary editor URLs are cached. Enable the hit-test view after
    // navigation has been served, before Studio reads the document URL.
    await page.addInitScript(()=>history.replaceState(null,'','?workspace=temple&inspect=motion'))
    const response=await page.goto(url+'?workspace=temple')
    assert.ok(response.fromServiceWorker())
    assert.equal(response.url(),url+'?workspace=temple')
    await page.waitForFunction(()=>document.querySelector('#controls').textContent.includes('Temple section'))
    assert.equal(await page.evaluate(()=>window.previewToolbar),undefined)
    assert.deepEqual(await reopen(),original)
    assert.ok(saved===await rows())
    console.log('Restored candidate offline with local files intact')
  }finally{await ctx.close()}
}
run().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>server.close())
