// Use the unpatched 21-light portable project from stage_atlas_projects.
// Drive a box with a real stack while keeping the saved project output disabled.
const assert = require('node:assert/strict')
const {createHash} = require('node:crypto')
const fs = require('node:fs')
const path = require('node:path')

function movingBox(directory) {
  const archive = JSON.parse(fs.readFileSync(path.join(directory,'21.schema.json')))
  const objects = new Map(archive.objects)
  function edit(name, change) {
    const file = archive.files.find(([key]) => key === name)
    const value = JSON.parse(Buffer.from(objects.get(file[1]),'base64'))
    change(value)
    const bytes = Buffer.from(JSON.stringify(value))
    file[1] = createHash('sha256').update(bytes).digest('hex')
    objects.set(file[1],bytes.toString('base64'))
  }
  let box
  edit('config/scene.json', ({nodes}) => {
    const entries = Object.entries(nodes)
    const parent = entries.find(([,n]) => n.fixture === 'spot-16')[0]
    box = entries.find(([,n]) => n.kind === 'box')[0]
    nodes[box].parent = parent
    nodes[box].local = {position:[0,0,5],rotation:[-0.25,0,0],scale:[1,1,1]}
  })
  edit('content/init.json', stacks => {
    stacks['spot-16'][0].root.children = [{
      id:2, behavior:'Create.Position.Bezier',
      properties:{P0:[-4,6,4],P1:[-2,6,4],P2:[2,6,4],P3:[4,6,4],
        Loop:true, Duration:3, 'Ping Pong':true}
    }]
  })
  const used = new Set(archive.files.map(([,key]) => key))
  archive.objects = [...objects].filter(([key]) => used.has(key))
  return {box, buffer:Buffer.from(JSON.stringify(archive))}
}

module.exports = async function testParent(page, base, directory) {
  const {box,buffer} = movingBox(directory)
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  await page.addInitScript(() => {
    window.materialUploads = 0
    const write = GPUQueue.prototype.writeTexture
    GPUQueue.prototype.writeTexture = function (destination) {
      if (destination.texture.label === 'Stage material image') window.materialUploads++
      return write.apply(this,arguments)
    }
  })
  await page.goto(new URL('?workspace=temple&inspect=motion', base).href)
  const tap = async key => {
    const hit = await page.waitForFunction(k =>
      JSON.parse(document.querySelector('#studio')?.dataset.state || '{}').hits?.find(h => h.key === k), key)
    const {x,y,w,h} = (await hit.jsonValue()).r
    await page.mouse.click(x+w/2,y+h/2)
  }
  await tap('open:Projects')
  const [picker] = await Promise.all([page.waitForEvent('filechooser'),tap('import:portable')])
  await picker.setFiles({name:'motion.schema.json',mimeType:'application/json',buffer})
  await page.waitForFunction(() => JSON.parse(document.querySelector('#studio').dataset.state).notice === 'Bundle loaded')
  await page.keyboard.press('Escape')
  const rows = await page.evaluate(async box => {
    const rows = []
    for (let i=0;i<24;i++) {
      await new Promise(resolve => setTimeout(resolve,100))
      const s = JSON.parse(document.querySelector('#studio').dataset.state)
      const hit = s.hits.find(h => h.key === 'builder:drag:object:'+box)
      if (hit) rows.push([s.scene.generation,hit.r.x,s.commands,window.materialUploads])
    }
    return rows
  },box)
  const unique = i => new Set(rows.map(r => r[i])).size
  console.log({samples:rows.length,meshes:unique(0),pickPositions:unique(1),historyStates:unique(2),
    repeatedTextureWrites:rows.at(-1)?.[3] - rows[0]?.[3]})
  assert.ok(unique(0)>5,'Animated parent must update the mesh')
  assert.ok(unique(1)>5,'Pick bounds must follow the moving mesh')
  assert.equal(unique(2),1,'Animation must not create edits')
  assert.ok(rows[0][3] > 0,'Probe must see initial material uploads')
  assert.equal(unique(3),1,'Moving the caster must reuse unchanged textures')
  assert.deepEqual(errors,[])
}
