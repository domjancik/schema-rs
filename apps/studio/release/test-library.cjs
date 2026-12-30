const assert=require('node:assert/strict')
const fs=require('node:fs')
module.exports=async function library(page,base,snap=async()=>{}){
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
 const search=async text=>{
   await click('field:builder:search')
   await page.keyboard.type(text)
   await page.keyboard.press('Enter')
   await settle()
 }
 await search('pillar')
 const found=await state()
 const tiles=found.hits.filter(h=>h.key.startsWith('builder:add:')).map(h=>h.key)
 assert.deepEqual(tiles.sort(),['builder:add:column','builder:add:short','builder:add:tall'])
 assert.equal(found.commands,start.commands)
 await drag(await center('builder:add:tall'),[x-2.4*ppm,y])
 await click('builder:library:project')
 const placed=await state()
 const source=placed.hits.find(h=>h.key.startsWith('builder:add:reuse:'))
 assert(source)
 await snap('library-project')
 await drag(await center(source.key),[x+2.4*ppm,y],'library-ghost')
 const after=await state()
 assert.equal(after.commands,placed.commands+1)
 assert.equal(after.hits.filter(h=>h.key.startsWith('builder:add:reuse:')).length,2)
 await click('builder:library:clear')
 await search('copy')
 assert.equal((await state()).hits.filter(h=>h.key.startsWith('builder:add:reuse:')).length,1)
 await click('open:Projects')
 const [download]=await Promise.all([page.waitForEvent('download'),click('export:portable')])
 const a=JSON.parse(fs.readFileSync(await download.path()))
 const file=new Map(a.files).get('config/scene.json')
 const nodes=Object.values(JSON.parse(Buffer.from(new Map(a.objects).get(file),'base64')).nodes)
 const towers=nodes.filter(n=>n.kind==='tall').map(n=>n.local.position[0]).sort((a,b)=>a-b)
 console.log('Saved project library towers',towers)
 assert.deepEqual(towers,[-2.4,2.4])
}
