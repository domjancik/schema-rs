const assert=require('node:assert/strict')
const fs=require('node:fs')
module.exports=async function edgeSnap(page,base,snap=async()=>{}){
 const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}'))
 const settle=async()=>{
    const {frame}=await state()
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+4,frame)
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
 await click('builder:snap:edges')
 const start=await state()
 assert(start.scene.ortho)
 const [x,y]=await center('orbit')
 const ppm=start.stage.h/(2*start.orbit[2]*Math.tan(0.79/2))
 const column=[x-0.83*ppm,y+0.38*ppm]
 await drag(await center('builder:add:column'),column)
 const next=await state()
 assert(next.scene.triangles>start.scene.triangles)
 const door=[column[0]+ppm*1.31,column[1]+ppm*0.07]
 await drag(await center('builder:add:door'),door,'edges-contact')
 const placed=await state()
 assert.equal(placed.commands,start.commands+2)
 const doorKey=placed.hits.find(h=>h.key.startsWith('builder:axis:0:object:')).key.split(':').at(-1)
 const pivot=async()=>{
   const points=(await state()).hits.filter(h=>h.key==='builder:drag:object:'+doorKey)
   assert(points.length)
   const r=points[0].r
   return [r.x+r.w/2,r.y+r.h/2]
 }
 const actual=await pivot()
 assert(Math.abs(actual[0]-column[0]-ppm*1.2)<2,JSON.stringify({actual,column,ppm}))
 assert(Math.abs(actual[1]-column[1])<2)
 await drag(actual,[column[0]-ppm*1.32,column[1]-ppm*0.06],'edges-moving')
 const moved=await state()
 assert.equal(moved.commands,placed.commands+1)
 await click('open:Projects')
 const [download]=await Promise.all([page.waitForEvent('download'),click('export:portable')])
 const a=JSON.parse(fs.readFileSync(await download.path()))
 const file=new Map(a.files).get('config/scene.json')
 const nodes=Object.values(JSON.parse(Buffer.from(new Map(a.objects).get(file),'base64')).nodes)
 const location=kind=>nodes.find(n=>n.kind===kind).local.position
 const d=location('door'),c=location('column')
 console.log('Saved edge positions',d,c)
 assert(Math.abs(d[0]-c[0]+1.2)<0.00001)
 assert.deepEqual(d.slice(1),c.slice(1))
}
