const assert=require('node:assert/strict')
const fs=require('node:fs')
module.exports=async function historyGlb(page,base){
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

 const ready=async()=>page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').tick>6)
 await page.goto(base+'?workspace=build&inspect=motion')
 await ready()
 const file=fs.readFileSync(require('node:path').join(__dirname,'../Examples/Steps.glb'))
 const buffer=Buffer.concat([file,Buffer.alloc(512*1024,173)])
 buffer.writeUInt32LE(buffer.length,8)
 const offset=20+file.readUInt32LE(12)
 buffer.writeUInt32LE(file.readUInt32LE(offset)+buffer.length-file.length,offset)
 const [chooser]=await Promise.all([page.waitForEvent('filechooser'),click('builder:import')])
 await chooser.setFiles({name:'Steps.glb',mimeType:'model/gltf-binary',buffer})
 await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).scene.triangles===192)
 await settle()
 await click('builder:library:kit')
 for(let i=0;i<12;i++)await click('builder:add:column')
 const before=await state()
 assert.equal(before.scene.triangles,312)
 await click('save')
 const sizes=await page.evaluate(()=>{
    const folder=Object.entries(localStorage).find(([k])=>k.startsWith('schema-folder:saves/projects/'))
    if(!folder)return null
    const f=JSON.parse(folder[1])
    return {editor:atob(f['studio/editor.json']).length,assets:Object.keys(f).filter(k=>k.endsWith('.glb')).map(k=>atob(f[k]).length),stored:folder[1].length}
 })
 console.log('Saved GLB with 12 edits',sizes)
 assert(sizes && sizes.editor<buffer.length)
 assert.deepEqual(sizes.assets,[buffer.length])
 await page.reload()
 await ready()
 await click('open:Projects')
 await click('projects:0')
 await click('projects:0')
 await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Project opened')
 await settle()
 assert.equal((await state()).scene.triangles,312)
 await page.keyboard.press('Control+z')
 await settle()
 assert.equal((await state()).scene.triangles,302)
 await page.keyboard.press('Control+Shift+z')
 await settle()
 assert.equal((await state()).scene.triangles,312)
 console.log('Project folder reopened with undo and redo')
}
