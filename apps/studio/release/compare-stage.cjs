// Compare the real integrated workspace with the archived Three.js viewport.
// The classic modules and atlas fixtures are local inputs, never shipped with Studio.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict')
const {probe}=require('./test-stage-atlas.cjs')
const viewport={width:1550,height:960}
const fresh=browser=>browser.newPage({viewport,deviceScaleFactor:1,serviceWorkers:'block'})
async function timing(page){
  await page.evaluate(()=>window.atlas.times=[])
  await page.waitForFunction(()=>atlas.times.length>=81,null,{timeout:90000})
  return page.evaluate(()=>{
    const a=atlas.times.slice(16,81).map(row=>row[0])
    const dt=a.slice(1).map((t,i)=>t-a[i]).sort((a,b)=>a-b)
    return {medianMs:+((dt[31]+dt[32])/2).toFixed(2),p95Ms:+dt[60].toFixed(2)}
  })
}
async function capture(page,clip,file){
  const png=await page.screenshot({clip,path:file})
  return page.evaluate(async encoded=>{
    const raw=Uint8Array.from(atob(encoded),x=>x.charCodeAt(0))
    const image=await createImageBitmap(new Blob([raw],{type:'image/png'}))
    const c=new OffscreenCanvas(image.width,image.height).getContext('2d')
    c.drawImage(image,0,0)
    const pixels=c.getImageData(0,0,image.width,image.height).data
    let luma=0,black=0,clipped=0
    const n=pixels.length/4
    for(let i=0;i<pixels.length;i+=4){
      const y=0.2126*pixels[i]+0.7152*pixels[i+1]+0.0722*pixels[i+2]
      luma+=y
      if(y<8)black++
      if(Math.max(pixels[i],pixels[i+1],pixels[i+2])>=250)clipped++
    }
    return {meanLuma:+(luma/n).toFixed(1),darkPct:+(100*black/n).toFixed(2),clippedPct:+(100*clipped/n).toFixed(2)}
  },png.toString('base64'))
}
async function studio(page,base,fixture,count,file,angle){
  await page.addInitScript(probe)
  await page.goto(new URL('?workspace=temple&inspect=motion',base).href)
  const hit=async key=>(await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key===k)?.r,key)).jsonValue()
  const tap=async key=>{const r=await hit(key);await page.mouse.click(r.x+r.w/2,r.y+r.h/2)}
  await tap('open:Projects')
  const [picker]=await Promise.all([page.waitForEvent('filechooser'),tap('import:portable')])
  await picker.setFiles(fixture)
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Bundle loaded'&&atlas.count===n,count)
  await page.keyboard.press('Escape')
  const close=await page.evaluate(()=>{
    const hits=JSON.parse(document.querySelector('#studio').dataset.state).hits
    const file=hits.find(h=>h.key==='import:portable')?.r
    return file && hits.filter(h=>h.key.startsWith('close:')&&h.r.y<file.y)
      .sort((a,b)=>Math.hypot(a.r.x-file.x-file.w,a.r.y-file.y)-Math.hypot(b.r.x-file.x-file.w,b.r.y-file.y))[0]?.key
  })
  if(close)await tap(close)
  await page.waitForFunction(()=>!JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='import:portable'))
  await tap('scene:menu')
  await tap('menu:scene:resolution')
  await tap('menu:scene:res-full')
  if(angle==='corner'){
    for(const view of ['iso','perspective']){
      await tap('scene:views')
      await tap('menu:scene:'+view)
    }
  }
  const r=await hit('orbit')
  await page.mouse.move(r.x+r.w/2,r.y+r.h/2)
  await page.keyboard.press('Shift+h')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).stageView.clean)
  const perf=await timing(page)
  const sample=await page.evaluate(()=>{
    const s=JSON.parse(document.querySelector('#studio').dataset.state)
    const f=Array.from(atlas.frame)
    const lamps=Array.from({length:f[20]},(_,i)=>{
      const a=24+28*i
      const dir=[f[a+3],f[a+7],f[a+11]]
      const fov=2*Math.atan(1/Math.hypot(f[a],f[a+4],f[a+8]))
      const rotation=[-Math.atan2(dir[1],Math.hypot(dir[0],dir[2])),Math.atan2(dir[0],dir[2]),0].map(v=>v/(2*Math.PI))
      return {id:'light-'+i,name:'Lamp '+i,position:f.slice(a+16,a+19),rotation,dir,angle:fov*180/Math.PI,rgb:[f.slice(a+20,a+23).map(x=>Math.round(255*x))]}
    })
    const {x,y,w,h}=s.hits.find(h=>h.key==='orbit').r
    return {clip:{x:Math.round(x),y:Math.round(y),width:Math.round(w),height:Math.round(h)},eye:f.slice(16,19),target:s.scene.target,ambient:f[21],lamps,adapter:atlas.adapter,scale:s.stageView.scale,triangles:s.scene.triangles}
  })
  assert.equal(sample.lamps.length,count)
  assert.equal(sample.scale,1)
  if(angle==='corner'){
    const offset=sample.eye.map((v,i)=>v-sample.target[i])
    assert(offset.every(v=>v>0&&Math.abs(v-offset[0])<1e-4))
  }
  for(const l of sample.lamps)assert.deepEqual(l.rgb[0],[64,32,16])
  sample.metrics={...perf,...await capture(page,sample.clip,file)}
  return sample
}
async function classic(page,root,sample,file,box){
  const html=fs.readFileSync(path.join(root,'index.html'),'utf8').split('<script')[0]
    .replace(/<iframe.*?<\/iframe>/g,'').replace(/<link[^>]*>/g,'')+
    '<style>body{margin:0;visibility:hidden}#view{visibility:visible;position:fixed;inset:0}canvas{display:block;width:100%;height:100%}#hint{display:none}</style>'+
    '<script>window.$=id=>document.getElementById(id)</script><script type=module src="/builder.mjs"></script></body></html>'
  const {width,height}=sample.clip
  await page.setViewportSize({width,height})
  await page.route('**/*',route=>{
    const u=new URL(route.request().url())
    if(u.origin!=='http://127.0.0.1')return route.abort()
    if(u.pathname==='/')return route.fulfill({contentType:'text/html',body:html})
    if(/^\/temple-panel-[012]\.png$/.test(u.pathname))return route.fulfill({path:path.join(root,u.pathname.slice(1)),contentType:'image/png'})
    if(!/^\/(builder|geometry|gizmo|scene-three|kit)\.mjs$|^\/temple\.glb$/.test(u.pathname))return route.abort()
    return route.fulfill({path:path.join(root,u.pathname.slice(1)),contentType:u.pathname.endsWith('glb')?'model/gltf-binary':'text/javascript'})
  })
  await page.goto('http://127.0.0.1/?verify')
  await page.waitForFunction(()=>window.debugView)
  const info=await page.evaluate(({eye,target,lamps,ambient,box})=>{
    const {camera,renderer,scene}=debugView
    camera.fov=.79*180/Math.PI
    camera.updateProjectionMatrix()
    const layout=templeScene.capture()
    if(box)layout.parts.push({source:'Box',original:false,position:box.position,scale:box.scale,yaw:0})
    templeScene.restore({...layout,eye,target})
    window.state={lamps,selected:null}
    window.frame={lights:lamps}
    window.refresh(window.state)
    $('grid').click();$('handles').click()
    for(const child of scene.children)if(child.isHemisphereLight)child.intensity*=ambient
    const delta=lamps.map(l=>{
      const light=debugView.lamps.get(l.id).light
      const actual=light.target.position.clone().sub(light.position).normalize().toArray()
      return Math.max(...actual.map((v,i)=>Math.abs(v-l.dir[i])))
    })
    window.atlas={times:[]}
    const original=renderer.render
    renderer.render=function(s,c){
      if(c===camera)atlas.times.push([performance.now()])
      return original.apply(this,arguments)
    }
    let triangles=0
    for(const p of debugView.parts)p.traverse(o=>{
      if(!o.isMesh)return
      if(['Paint-png','Natural Oak1','*1'].includes(o.material.name)&&!o.material.map)throw Error('Missing cutout texture '+o.material.name)
      triangles+=(o.geometry.index||o.geometry.attributes.position).count/3
    })
    return {error:Math.max(...delta),eye:camera.position.toArray(),triangles,parts:debugView.parts.length}
  },{...sample,box})
  assert(info.error<1e-5,JSON.stringify(info))
  assert(info.eye.every((v,i)=>Math.abs(v-sample.eye[i])<1e-4))
  return {...info,...await timing(page),...await capture(page,{x:0,y:0,width,height},file)}
}
module.exports=async function compare(browser,base,root,atlasDir,out,counts=[9,21,57],angles=['overview']){
  fs.mkdirSync(out,{recursive:true})
  const rows=[]
  for(const count of counts)for(const angle of angles){
    assert(['overview','corner'].includes(angle))
    const prefix=angle==='overview'?String(count):count+'-'+angle
    const fixture=path.resolve(atlasDir,count+'.schema.json')
    const a=JSON.parse(fs.readFileSync(fixture))
    const scene=JSON.parse(Buffer.from(new Map(a.objects).get(new Map(a.files).get('config/scene.json')),'base64'))
    const box=Object.values(scene.nodes).find(n=>n.kind==='box')?.local
    const errors=[]
    const run=async fn=>{
      const page=await fresh(browser)
      page.on('pageerror',e=>{console.error(e.message.slice(0,200));errors.push(e.message)})
      try{return await fn(page)}finally{await page.close()}
    }
    const sample=await run(page=>studio(page,base,fixture,count,path.join(out,prefix+'-studio.png'),angle))
    const prior=await run(page=>classic(page,root,sample,path.join(out,prefix+'-classic.png'),box))
    assert.deepEqual(errors,[])
    assert.equal(sample.triangles,prior.triangles,'Expected the full Temple, door frames and box in both views')
    const {lamps,metrics,...view}=sample
    const row={count,angle,view,studio:metrics,classic:prior}
    console.log(JSON.stringify(row))
    rows.push(row)
  }
  fs.writeFileSync(path.join(out,'comparison.json'),JSON.stringify({chrome:browser.version(),rows},null,2))
}
