const assert=require('node:assert/strict')
const fs=require('node:fs')
module.exports=async function litDoor(page,base,snap=async()=>{},pair=false){
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const settle=async()=>{
    const {frame}=await state()
    await page.waitForFunction(f=>JSON.parse(document.querySelector('#studio').dataset.state).frame>f+1,frame)
  }
  const click=async key=>{
    const h=await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio').dataset.state).hits.find(h=>h.key===k)?.r,key)
    const {x,y,w,h:height}=await h.jsonValue()
    await page.mouse.click(x+w/2,y+height/2)
    await settle()
  }
  await page.goto(base+'?workspace=build&inspect=motion')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state||'{}').tick>6)
  const before=await state()
  if(pair){
    await click('builder:add:door')
    await click('builder:focus')
    await snap('pair-options')
    await click('builder:toplight:pair')
    const direct=await state()
    assert.equal(direct.commands,before.commands+2)
    const lamps=direct.scene.fixtures.filter(f=>!before.scene.fixtures.some(old=>old.id===f.id))
    assert.equal(lamps.length,2)
    assert.notDeepEqual(lamps[0].setup.slice(0,3),lamps[1].setup.slice(0,3))
    await snap('pair-direct')
    await click('stagehand:undo')
    assert.equal((await state()).scene.fixtures.length,before.scene.fixtures.length)
    await click('stagehand:undo')
    assert.equal((await state()).scene.triangles,before.scene.triangles)
  }
  const start=await state()
  await click('stagehand:prompt')
  await page.keyboard.type(pair?'Add a door with two blue lights':'Add a door with a blue light')
  await settle()
  await page.keyboard.press('Enter')
  await settle()
  const review=await state()
  assert.equal(review.commands,start.commands)
  assert(!review.hits.some(h=>h.key==='stagehand:apply'))
  assert.equal(review.scene.fixtures.length,before.scene.fixtures.length)
  await snap('lit-door-approval')
  await click('stagehand:once')
  assert.equal((await state()).commands,start.commands)
  await click('stagehand:apply')
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).scene.fixtures.length>n,before.scene.fixtures.length)
  const after=await state()
  const added=after.scene.fixtures.filter(f=>!before.scene.fixtures.some(old=>old.id===f.id))
  assert.equal(added.length,pair?2:1)
  assert.equal(after.commands,start.commands+1)
  assert(after.scene.triangles>before.scene.triangles)
  await snap('lit-door-applied')
  await click('stagehand:undo')
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).scene.fixtures.length===n,before.scene.fixtures.length)
  assert.equal((await state()).scene.triangles,before.scene.triangles)
  await click('stagehand:redo')
  await click('open:Projects')
  const [copy]=await Promise.all([page.waitForEvent('download'),click('export:portable')])
  const bundle=JSON.parse(fs.readFileSync(await copy.path()))
  const key=new Map(bundle.files).get('config/scene.json')
  const scene=JSON.parse(Buffer.from(new Map(bundle.objects).get(key),'base64'))
  const light=Object.values(scene.nodes).find(n=>n.fixture===added[0].id)
  assert.equal(scene.nodes[light.parent].kind,'door')
  assert(light.local.position[1]>0)
  if(pair){
    const other=Object.values(scene.nodes).find(n=>n.fixture===added[1].id)
    assert.equal(other.parent,light.parent)
    assert.equal(other.local.position[1],light.local.position[1])
    assert.notDeepEqual(other.local.position,light.local.position)
    for(const i of [0,2])assert(Math.abs(other.local.position[i]+light.local.position[i])<1e-6)
  }
  const text=bundle.objects.map(([,value])=>Buffer.from(value,'base64').toString()).join('')
  assert.match(text,/#366cff/i)
  assert.doesNotMatch(text,/Add a door with|"ref":"base"/)
  if(pair && process.env.STUDIO_TEST_BROWSER_FILE){
    fs.copyFileSync(await copy.path(),process.env.STUDIO_TEST_BROWSER_FILE,fs.constants.COPYFILE_EXCL)
  }
  if(pair && process.env.STUDIO_TEST_DESKTOP_BIN){
    const path=require('node:path')
    const tmp=fs.mkdtempSync(path.join(require('node:os').tmpdir(),'studio-return-'))
    const file=path.join(tmp,'edited.schema.json')
    try{
      const output=require('node:child_process').execFileSync(path.resolve(process.env.STUDIO_TEST_DESKTOP_BIN),
        ['--check-workspace'],{cwd:tmp,encoding:'utf8',timeout:60000,windowsHide:true,env:{...process.env,
          ATELIER_CAPTURE:'1',STUDIO_TEST_BROWSER_INPUT:await copy.path(),STUDIO_TEST_BROWSER_RETURN:file}})
      assert.match(output,/Browser transfer OK/)
      await page.goto(base+'?workspace=build&inspect=motion')
      await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state||'{}').tick>6)
      await click('open:Projects')
      await page.context().setOffline(true)
      const [picker]=await Promise.all([page.waitForEvent('filechooser'),click('import:portable')])
      await picker.setFiles(file)
      await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).notice==='Bundle loaded')
      const received=await state()
      assert.equal(received.scene.triangles,after.scene.triangles)
      assert.equal(received.scene.fixtures.length,after.scene.fixtures.length)
      for(const prior of after.scene.fixtures){
        const lamp=received.scene.fixtures.find(f=>f.id===prior.id)
        const expected=prior.setup.slice(0,3)
        if(added.some(f=>f.id===prior.id))expected[0]+=2
        expected.forEach((value,i)=>assert(Math.abs(lamp.setup[i]-value)<1e-5,prior.id))
      }
      await snap('pair-return')
      console.log('Chrome reopened the native edit offline with both lights moved and all other poses intact.')
    }finally{
      fs.rmSync(tmp,{recursive:true,force:true})
    }
  }
}
