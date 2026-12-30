// Chrome, fresh capture-only Temple workspace with inspect=motion.
const assert = require('node:assert/strict')
const fs = require('node:fs/promises')
module.exports = async function classic(page, source, snap=async()=>{}) {
  const bundle=structuredClone(source)
  const parts=[
    {source:0,original:true,position:[0,0,0],scale:[1,1,1],yaw:0},
    {source:'Open box',position:[3,-1.25,2],scale:[2,1.5,3],pitch:0.2,yaw:-0.5,roll:0.3}
  ]
  bundle.project.authoring={version:1,templeParts:parts,templeAngles:{l:50},custom:'keep-me'}
  const doc={name:'Classic test',bundle,selected:'l-002',token:'omit-me',
    scene:{parts,visible:false,eye:[-10,9,14],target:[0,1.55,0]},
    commander:{messages:[{role:'user',text:'private-test-message'}]}}
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const tap=async key=>{
    const hit=(await state()).hits.find(h=>h.key===key)
    assert.ok(hit,key)
    const {x,y,w,h}=hit.r
    await page.mouse.click(x+w/2,y+h/2)
    await page.waitForTimeout(800)
  }
  const projects=async()=>{
    if(!(await state()).hits.some(h=>h.key==='import:portable')) await tap('open:Projects')
  }
  const open=async(buffer,notice)=>{
    await projects()
    const [picker]=await Promise.all([page.waitForEvent('filechooser'),tap('import:portable')])
    await picker.setFiles({name:'test.json',mimeType:'application/json',buffer})
    await page.waitForFunction(text=>JSON.parse(document.querySelector('#studio').dataset.state).notice?.includes(text),notice,{timeout:12000})
      .catch(async()=>assert.fail((await state()).notice))
    await page.waitForTimeout(900)
    return state()
  }
  const first=await open(Buffer.from(JSON.stringify(doc)),'Classic copy')
  assert.equal(first.scene.triangles,10)
  await tap('builder:originals')
  const triangles=(await state()).scene.triangles
  assert.ok(triangles>10)
  await projects()
  const [file]=await Promise.all([page.waitForEvent('download'),tap('export:portable')])
  const bytes=await fs.readFile(await file.path())
  const data=JSON.parse(bytes)
  const text=data.objects.map(([,b])=>Buffer.from(b,'base64').toString()).join('')
  assert.doesNotMatch(text,/omit-me|private-test-message/)
  assert.match(text,/keep-me/)
  assert.match(text,/schema_classic_import/)
  doc.scene.parts=parts.slice(1)
  assert.equal((await open(Buffer.from(JSON.stringify(doc)),'disagree')).scene.triangles,triangles)
  await snap('classic-compare')
  await tap('projects:classic:next')
  await snap('classic-absent')
  await tap('projects:classic:prev')
  await tap('projects:classic:cancel')
  assert.equal((await state()).scene.triangles,triangles)
  await open(Buffer.from(JSON.stringify(doc)),'disagree')
  await tap('projects:classic:scene')
  assert.equal((await state()).scene.triangles,10)
  await open(Buffer.from(JSON.stringify(doc)),'disagree')
  await tap('projects:classic:project')
  await tap('builder:originals')
  assert.equal((await state()).scene.triangles,triangles)
  assert.equal((await open(bytes,'Bundle loaded')).scene.triangles,triangles)
  console.log({notice:first.notice,fixture:first.fixture,triangles,bytes:bytes.length})
}
