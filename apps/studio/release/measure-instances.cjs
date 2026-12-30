// Pass a fresh Chromium page and a Studio base URL. Watch real GPU queue
// writes while moving one object in a row of 16 identical dome assemblies.
const assert=require('node:assert/strict')
module.exports=async function repeatedMotion(page,base,expectSharing=true){
  await page.addInitScript(()=>{
    const write=GPUQueue.prototype.writeBuffer
    window.meshWrites=[]
    GPUQueue.prototype.writeBuffer=function(buffer,offset,data,start=0,size){
      if(buffer.label==='Stage mesh' && (buffer.usage&(GPUBufferUsage.VERTEX|GPUBufferUsage.INDEX))){
        const unit=data.BYTES_PER_ELEMENT||1
        meshWrites.push(size===undefined?data.byteLength-start*unit:size*unit)
      }
      return write.apply(this,arguments)
    }
  })
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state||'{}'))
  const settle=async()=>{
    const {frame}=await state()
    await page.waitForFunction(f=>JSON.parse(document.querySelector('#studio').dataset.state).frame>f+3,frame)
  }
  const point=async key=>{
    const item=(await state()).hits.find(h=>h.key===key)
    assert(item,key)
    const {x,y,w,h}=item.r
    return [x+w/2,y+h/2]
  }
  const click=async key=>{await page.mouse.click(...await point(key));await settle()}
  await page.goto(base+'?workspace=build&inspect=motion')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state||'{}').tick>6)
  await click('scene:menu')
  await click('menu:scene:plan')
  await click('builder:snap:free')
  await click('builder:add:dome')
  await click('hierarchy:repeat')
  for(let i=4;i<16;i++)await click('hierarchy:repeat:more')
  await page.evaluate(()=>meshWrites.length=0)
  await click('hierarchy:repeat:apply')
  const s=await state()
  assert.equal(s.scene.triangles,16*1024)
  const pivot=s.hits.find(h=>h.key.startsWith('builder:drag:object:'))
  assert(pivot)
  const initial=await page.evaluate(()=>meshWrites.splice(0))
  const [cx,cy]=await point('orbit')
  const x=cx-24,y=cy+21
  await page.mouse.move(x,y)
  await page.mouse.down()
  await page.mouse.move(x-98,y+115,{steps:24})
  await page.mouse.up()
  await settle()
  const moved=await state()
  assert.equal(moved.commands,s.commands+1)
  const writes=await page.evaluate(()=>meshWrites.slice())
  assert(writes.length)
  console.log({triangles:s.scene.triangles,mesh:s.scene.meshTriangles,initial,writes})
  if(expectSharing){
    assert.equal(s.scene.meshTriangles,1024)
    assert(writes.every(n=>n===17*64),'Only the transform stream should change')
  }
}
