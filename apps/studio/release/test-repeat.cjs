const assert=require('node:assert/strict')
const fs=require('node:fs')
module.exports=async function repeatAssembly(page,base,snap=async()=>{}){
 // Observe actual WebGPU submissions independently of the scene diagnostics.
 await page.addInitScript(()=>{
   const proto=GPURenderPassEncoder.prototype,draw=proto.drawIndexed,set=proto.setPipeline
   const labels=new WeakMap()
   window.columnDraws={camera:0,shadow:0}
   proto.setPipeline=function(p){labels.set(this,p.label);return set.apply(this,arguments)}
   proto.drawIndexed=function(indices,count,first,offset,instance){
     if(indices===30 && count===4 && instance===1){
       if(labels.get(this)==='vs')window.columnDraws.camera++
       if(labels.get(this)==='project_shadow')window.columnDraws.shadow++
     }
     return draw.apply(this,arguments)
   }
 })
 const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}'))
 const settle=async()=>{
    const {frame}=await state()
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
 }
 const center=async key=>{
   const node=(await state()).hits.find(h=>h.key===key)
   assert(node,key)
   const {x,y,w,h}=node.r
   return [x+w/2,y+h/2]
 }
 const click=async key=>{await page.mouse.click(...await center(key));await settle()}
 const drag=async(from,to,name)=>{
   await page.mouse.move(...from)
   await page.mouse.down()
   await page.mouse.move(...to,{steps:14})
   await settle()
   if(name)await snap(name)
   await page.mouse.up()
   await settle()
 }
 await page.goto(base+'?workspace=build&inspect=motion')
 await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').tick>6)
 await click('scene:menu')
 await click('menu:scene:plan')
 const start=await state()
 const [x,y]=await center('orbit')
 const ppm=start.stage.h/(2*start.orbit[2]*Math.tan(0.79/2))
 await drag(await center('builder:add:column'),[x-3*ppm,y])
 const one=await state()
 await click('hierarchy:repeat')
 await click('hierarchy:repeat:ring')
 await snap('repeat-ring')
 await click('hierarchy:repeat:apply')
 const ring=await state()
 assert.equal(ring.commands,one.commands+1)
 assert.equal(ring.scene.triangles-start.scene.triangles,4*(one.scene.triangles-start.scene.triangles))
 assert.equal(ring.scene.meshTriangles,one.scene.meshTriangles)
 const draws=await page.evaluate(()=>window.columnDraws)
 assert(draws.camera>0 && draws.shadow>0,JSON.stringify(draws))
 await snap('repeat-result')
 await page.keyboard.press('Control+z')
 await settle()
 assert.equal((await state()).scene.triangles,one.scene.triangles)
 await click('hierarchy:repeat')
 await click('hierarchy:repeat:z')
 await click('hierarchy:repeat:reverse')
 await click('hierarchy:repeat:wider')
 await click('hierarchy:repeat:more')
 await click('hierarchy:repeat:apply')
 await click('open:Projects')
 const [download]=await Promise.all([page.waitForEvent('download'),click('export:portable')])
 const a=JSON.parse(fs.readFileSync(await download.path()))
 const file=new Map(a.files).get('config/scene.json')
 const nodes=Object.values(JSON.parse(Buffer.from(new Map(a.objects).get(file),'base64')).nodes)
 const columns=nodes.filter(n=>n.kind==='column').map(n=>n.local.position)
 console.log('Repeated column positions',columns)
 assert.equal(columns.length,5)
 const z=columns.map(p=>p[2]).sort((a,b)=>b-a)
 for(let i=1;i<5;i++)assert(Math.abs(z[0]-z[i]-1.3*i)<1e-6)
}
