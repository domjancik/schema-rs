// Synthetic Windows export from offline_temple_round_trip. Avoid a duplicate
// 2.6 MB kit in git. The digest covers the complete original download.
const assert=require('node:assert/strict')
const fs=require('node:fs')
const path=require('node:path')
const {gunzipSync}=require('node:zlib')
const {createHash}=require('node:crypto')
function transfer(){
  const packed=fs.readFileSync(path.join(__dirname,'windows-transfer.gz'))
  const kit=fs.readFileSync(path.join(__dirname,'../assets/temple/temple.glb'),'base64')
  const buffer=Buffer.from(gunzipSync(packed,{maxOutputLength:2000000}).toString().replace('@TEMPLE@',kit))
  assert.equal(createHash('sha256').update(buffer).digest('hex'),
    'a864d4658932a6ddee8750f42ab2a1c61432f8d450bd45c2e24730322979d8c2')
  return buffer
}
if(require.main===module)fs.writeFileSync(process.argv[2],transfer(),{flag:'wx'})
module.exports=async function offlineTransfer(page,base,handoff){
  const buffer=handoff?.buffer??transfer()
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const click=async key=>{
    const hit=await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}')
      .hits?.find(h=>h.key===k),key)
    const {x,y,w,h}=(await hit.jsonValue()).r
    await page.mouse.click(x+w/2,y+h/2)
  }
  await page.goto(base+'?workspace=build&inspect=motion')
  await click('open:Projects')
  await page.context().setOffline(true)
  const [picker]=await Promise.all([page.waitForEvent('filechooser'),click('import:portable')])
  await picker.setFiles({name:handoff?.name??'windows.schema.json',mimeType:'application/json',buffer})
  await page.waitForFunction(edited=>{
    const s=JSON.parse(document.querySelector('#studio').dataset.state)
    // Temple mesh plus a new door, with three timber beams on each of four doors.
    return s.notice==='Bundle loaded' && s.scene.triangles===883 && s.scene.fixtures.some(f=>
      f.id==='l' && f.pixels.some(([,rgb])=>edited?rgb.some(x=>x>0):rgb[2]>rgb[0]*1.4))
  },!!handoff)
  const lamp=(await state()).scene.fixtures.find(f=>f.id==='l')
  const expected=handoff?[1,3.6491646759981977,-0.57]:[-1,2.6491646759981977,-0.57]
  expected.forEach((value,i)=>assert(Math.abs(lamp.setup[i]-value)<1e-5,JSON.stringify(lamp.setup)))
  if(!(await state()).hits.some(h=>h.key==='export:portable')) await click('open:Projects')
  await click('portablechat')
  await page.waitForFunction(t=>JSON.parse(document.querySelector('#studio').dataset.state).tick>t+3,(await state()).tick)
  const [copy]=await Promise.all([page.waitForEvent('download'),click('export:portable')])
  const bytes=fs.readFileSync(await copy.path())
  const output=JSON.parse(bytes),input=JSON.parse(buffer)
  const files=new Map(output.files)
  const source=new Map(input.files)
  for(const required of ['extensions/schema.stagehand/state.json','resources/schema.builder/temple-v1.glb',
    'config/scene.json','content/init.json'])assert(source.has(required),required)
  if(handoff){
    for(const name of ['extensions/schema.effects/state.json','extensions/vendor.labels/state.json',
      'studio/vendor.labels/palette.bin','layouts/map-images.json','config/outputs.json'])assert(source.has(name),name)
    assert.equal(output.files.length,source.size)
    const originals=new Map(input.objects),returned=new Map(output.objects)
    for(const [name,key] of source){
      assert.equal(files.get(name),key,name)
      assert(originals.has(key)&&returned.get(key)===originals.get(key),'Changed bytes in '+name)
    }
    return bytes
  }
  for(const [name,key] of source){
    if(/^(extensions|resources|content|stacks)\//.test(name)||name==='config/scene.json')
      assert.equal(files.get(name),key,name)
  }
}
