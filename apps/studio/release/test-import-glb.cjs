const assert=require('node:assert/strict')
const fs=require('node:fs')
module.exports=async function importGlb(page,base,snap=async()=>{}){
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
 const buffer=fs.readFileSync(require('node:path').join(__dirname,'../Examples/Steps.glb'))
 const initial=await state()
 const [chooser]=await Promise.all([page.waitForEvent('filechooser'),click('builder:import')])
 await chooser.setFiles({name:'Steps.glb',mimeType:'model/gltf-binary',buffer})
 await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).scene.triangles>n,initial.scene.triangles)
 await settle()
 const one=await state()
 assert.equal(one.commands,initial.commands+1)
 const row=one.hits.find(h=>h.key.startsWith('builder:add:reuse:'))
 assert(row)
 const [x,y]=await center('orbit')
 await drag(await center(row.key),[x+190,y+30],'glb-drag')
 const two=await state()
 assert.equal(two.scene.triangles,2*one.scene.triangles-initial.scene.triangles)
 assert.equal(two.scene.meshTriangles,one.scene.meshTriangles)
 await snap('glb-placed')
 await click('open:Projects')
 const [download]=await Promise.all([page.waitForEvent('download'),click('export:portable')])
 const portable=fs.readFileSync(await download.path())
 const a=JSON.parse(portable)
 const refs=a.files.filter(([name])=>name.startsWith('resources/schema.builder/')&&name.endsWith('.glb'))
 assert.equal(refs.length,1)
 assert(buffer.equals(Buffer.from(new Map(a.objects).get(refs[0][1]),'base64')))
 const nodes=Object.values(JSON.parse(Buffer.from(new Map(a.objects).get(new Map(a.files).get('config/scene.json')),'base64')).nodes)
 const items=nodes.filter(n=>n.kind==='glb')
 assert.equal(items.length,2)
 assert.notDeepEqual(items[0].local.position,items[1].local.position)
 await page.goto(base+'?workspace=build&inspect=motion&reopen=1')
 await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').tick>6)
 await click('open:Projects')
 await page.context().setOffline(true)
 const [picker]=await Promise.all([page.waitForEvent('filechooser'),click('import:portable')])
 await picker.setFiles({name:'modules.schema.json',mimeType:'application/json',buffer:portable})
 await page.waitForFunction(n=>{
   const s=JSON.parse(document.querySelector('#studio').dataset.state)
   return s.notice==='Bundle loaded' && s.scene.triangles===n
 },two.scene.triangles)
 assert.equal((await state()).scene.meshTriangles,one.scene.meshTriangles)
 console.log('Offline GLB instances',items.length,'shared resources',refs.length,'triangles',two.scene.triangles)
 // Keep the archive valid while breaking the model's own content address.
 // Studio should still load the project and let us supply the exact original.
 const damaged=Buffer.from('unreadable model')
 const digest=require('node:crypto').createHash('sha256').update(damaged).digest('hex')
 const record=a.objects.find(([hash])=>hash===refs[0][1])
 record[0]=refs[0][1]=digest
 record[1]=damaged.toString('base64')
 if(!(await state()).hits.some(h=>h.key==='import:portable'))await click('open:Projects')
 const [broken]=await Promise.all([page.waitForEvent('filechooser'),click('import:portable')])
 await broken.setFiles({name:'damaged.schema.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify(a))})
 await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice?.includes('missing or damaged GLB'))
 const partial=await state()
 assert.match(partial.notice,/Steps.*\+ GLB/)
 assert.equal(partial.scene.triangles,initial.scene.triangles)
 if(!partial.hits.some(h=>h.key==='builder:import'))await click('open:Builder')
 const [repair]=await Promise.all([page.waitForEvent('filechooser'),click('builder:import')])
 await repair.setFiles({name:'renamed.glb',mimeType:'model/gltf-binary',buffer})
 await page.waitForFunction(n=>{
   const s=JSON.parse(document.querySelector('#studio').dataset.state)
   return s.notice?.includes('Restored GLB') && s.scene.triangles===n
 },two.scene.triangles)
 assert.equal((await state()).commands,partial.commands+1)
 assert.equal((await state()).scene.meshTriangles,one.scene.meshTriangles)
}
