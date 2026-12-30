// Usage: node release/test-temple-reference.cjs <Classic root> <Studio site> <output>
const assert=require('node:assert/strict')
const fs=require('node:fs')
const path=require('node:path')
const {createHash}=require('node:crypto')
const {chromium}=require('playwright-core')
const {probe}=require('./test-stage-atlas.cjs')
const [classic,site,out]=process.argv.slice(2).map(x=>path.resolve(x))
assert(classic&&site&&out,'Supply the Classic root, packaged site and output directory')
const version=JSON.parse(fs.readFileSync(path.join(site,'version.json'))).version
const digest=file=>createHash('sha256').update(fs.readFileSync(file)).digest('hex')
const asset=(root,name)=>path.join(classic,root,name)
assert.equal(JSON.parse(fs.readFileSync(asset('public','temple.json'))).project.output.enabled,false)
const summary={version,classic:{builder:digest(asset('public','builder.mjs')),kit:digest(asset('public','temple.glb')),
 wasm:digest(asset('studio/web','studio_bg.wasm'))},samples:120}
const types={html:'text/html',mjs:'text/javascript',js:'text/javascript',wasm:'application/wasm',css:'text/css',
 glb:'model/gltf-binary',png:'image/png',json:'application/json',webmanifest:'application/manifest+json'}
// Only local static assets. No calls to the original host, planner or output APIs.
async function serveClassic(route){
 const url=new URL(route.request().url())
 const match=/^\/(studio\/)?([\w.-]+)?$/.exec(url.pathname)
 if(!match||url.origin!=='http://127.0.0.1:18983'||route.request().method()!=='GET')return route.abort()
 const name=match[2]||'index.html',type=types[path.extname(name).slice(1)]
 const file=asset(match[1]?'studio/web':'public',name)
 if(!type||!fs.existsSync(file))return route.fulfill({status:404})
 return route.fulfill({path:file,contentType:type})
}
const sleepFrames=async(page,n)=>page.evaluate(async n=>{while(n--)await new Promise(requestAnimationFrame)},n)
async function cadence(page,which){
 await sleepFrames(page,30)
 return page.evaluate(async({n,which})=>{
  const log=which==='studio'?window.atlas.times:window.renderTimes
  log.length=0
  const end=performance.now()+30000
  while(log.length<=n&&performance.now()<end)await new Promise(requestAnimationFrame)
  if(log.length<=n)throw Error('Insufficient render samples')
  const dt=log.slice(1,n+1).map(([t],i)=>t-log[i][0]).sort((a,b)=>a-b)
  return {medianMs:+dt[Math.floor(n*.5)].toFixed(2),p95Ms:+dt[Math.ceil(n*.95)-1].toFixed(2)}
 },{n:summary.samples,which})
}
async function run(){
 fs.mkdirSync(out,{recursive:true})
 const server=require('../serve.cjs')(0,site)
 await require('./browser-port.cjs')(server)
 const browser=await chromium.launch(require('./chrome.cjs'))
 const viewport={width:1550,height:960},errors=[]
 summary.chrome=browser.version()
 const open=async()=>{
  const p=await browser.newPage({viewport,serviceWorkers:'block'})
  p.on('pageerror',e=>errors.push(e.message))
  return p
 }
 try{
  const p=await open()
  const base='http://127.0.0.1:'+server.address().port
  await p.route('**/*',r=>r.request().url().startsWith(base+'/')?r.continue():r.abort())
  await p.addInitScript(probe)
  await p.goto(base+'/?workspace=temple&inspect=motion')
  await p.waitForFunction(()=>window.atlas.count===9)
  const tap=async key=>{
   const hit=await p.waitForFunction(k=>JSON.parse(document.querySelector('#studio').dataset.state).hits.find(h=>h.key===k),key)
   const {x,y,w,h}=(await hit.jsonValue()).r
   await p.mouse.click(x+w/2,y+h/2)
   await sleepFrames(p,12)
  }
  summary.studio=await cadence(p,'studio')
  await tap('pause')
  const frames=[]
  for(const name of ['overview','orbit']){
   if(name==='orbit'){
    const {x,y,width,height}=frames[0].clip
    await p.mouse.move(x+width*.15,y+height*.65)
    await p.mouse.down()
    await p.mouse.move(x+width*.42,y+height*.58,{steps:16})
    await p.mouse.up()
    await sleepFrames(p,12)
   }
   const data=await p.evaluate(()=>{
    const s=JSON.parse(document.querySelector('#studio').dataset.state)
    const {x,y,w:width,h:height}=s.hits.find(h=>h.key==='orbit').r
    return {clip:{x,y,width,height},frame:Array.from(window.atlas.frame),scale:s.display.scene,adapter:window.atlas.adapter}
   })
   assert.equal(data.frame[19],1,'Expected perspective')
   assert.equal(data.frame[20],9,'Expected nine illuminated lamps')
   frames.push({name,...data})
   await p.screenshot({clip:data.clip,path:path.join(out,'studio-'+name+'.png')})
  }
  assert.deepEqual(frames[0].frame.slice(24),frames[1].frame.slice(24))
  const [a,b]=frames.map(({frame:m})=>[m[3],m[7],m[11]])
  assert(a.reduce((sum,x,i)=>sum+x*b[i],0)/Math.hypot(...a)/Math.hypot(...b)<.98,'Expected an orbit')
  await p.close()
  const c=await open()
  await c.route('**/*',serveClassic)
  await c.goto('http://127.0.0.1:18983/?verify')
  await c.waitForFunction(()=>window.debugView?.lamps.size===9&&window.frame?.lights?.length)
  const {width,height}=frames[0].clip
  await c.addStyleTag({content:'#view{position:fixed!important;inset:0 auto auto 0!important;width:'+width+'px!important;height:'+height+'px!important;z-index:99999!important}'})
  await sleepFrames(c,10)
  await c.evaluate(()=>{
   const {renderer,camera}=debugView,render=renderer.render
   window.renderTimes=[]
   renderer.render=function(scene,view,...args){
    if(view===camera){
     window.renderTimes.push([performance.now()])
     if(window.viewMatrix){
      const m=window.viewMatrix
      camera.position.fromArray(m,16)
      camera.fov=.79*180/Math.PI
      camera.updateProjectionMatrix()
      camera.lookAt(camera.position.clone().add(camera.position.clone().set(m[3],m[7],m[11])))
      camera.updateMatrixWorld(true)
      window.projected=camera.projectionMatrix.clone().multiply(camera.matrixWorldInverse).toArray()
     }
    }
    return render.call(this,scene,view,...args)
   }
  })
  // Measure both live renderers before freezing the same nine light inputs.
  await c.evaluate(m=>{window.viewMatrix=m},frames[0].frame)
  summary.three=await cadence(c,'classic')
  summary.viewport=[width,height]
  summary.scale=frames[0].scale
  summary.adapter=frames[0].adapter
  for(const {name,frame} of frames){
   const lamps=await c.evaluate(m=>{
    window.viewMatrix=m
    const {lamps}=debugView
    const lights=[]
    for(let i=24;i<m.length;i+=28){
     const pos=m.slice(i+16,i+19)
     const entry=[...lamps].find(([,l])=>l.light.position.distanceTo(l.light.position.clone().fromArray(pos))<.001)
     if(!entry)throw Error('No original lamp at '+pos)
     const [id,{light}]=entry
     const dir=light.target.position.clone().sub(light.position).normalize()
     if(dir.distanceTo(dir.clone().set(m[i+3],m[i+7],m[i+11]))>.001)throw Error('Direction mismatch '+id)
     const angle=Math.atan(1/Math.hypot(m[i],m[i+4],m[i+8]))
     if(Math.abs(angle-light.angle)>.001)throw Error('Beam angle mismatch '+id+' '+angle+' '+light.angle)
     lights.push({id,rgb:[m.slice(i+20,i+23).map(x=>Math.round(x*255))]})
    }
    window.capture=()=>{}
    window.frame={lights}
    return lights
   },frame)
   assert.equal(new Set(lamps.map(l=>l.id)).size,9)
   await sleepFrames(c,10)
   const canvas=c.locator('#view canvas')
   const projected=await c.evaluate(()=>window.projected)
   projected.forEach((x,i)=>{
    // WebGL and WebGPU have different depth ranges.
    if(i%4!==2)assert(Math.abs(x-frame[i])<.001,'Projection mismatch '+i+' '+x+' '+frame[i])
   })
   const actual=await c.evaluate(ids=>ids.map(id=>{
    const {light}=debugView.lamps.get(id)
    return light.color.toArray().map(x=>Math.round(x*light.intensity*255/210))
   }),lamps.map(l=>l.id))
   assert.deepEqual(actual,lamps.map(l=>l.rgb[0]))
   assert.deepEqual(await canvas.evaluate(el=>[el.width,el.height]),[width,height])
   const box=await canvas.boundingBox()
   assert.equal(box.width,width)
   assert.equal(box.height,height)
   await canvas.screenshot({path:path.join(out,'classic-'+name+'.png')})
   summary[name]={eye:frame.slice(16,19),forward:[frame[3],frame[7],frame[11]],lamps}
  }
  assert.deepEqual(errors,[])
  fs.writeFileSync(path.join(out,'comparison.json'),JSON.stringify(summary,null,2)+'\n')
  console.log({...summary,overview:undefined,orbit:undefined})
 }catch(error){console.error(errors);throw error}
 finally{await browser.close();server.close()}
}
run().catch(e=>{console.error(e);process.exitCode=1})
