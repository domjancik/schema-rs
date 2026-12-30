// Pass a Playwright Chromium browser, Studio base URL and the directory written
// by stage_atlas_projects. These probes live only in disposable browser pages.
const assert = require('node:assert/strict')
const path = require('node:path')

function probe() {
  const stats = window.atlas = { times: [], passes: 0, tiles: [], count: -1 }
  const requestDevice=GPUAdapter.prototype.requestDevice
  GPUAdapter.prototype.requestDevice=async function(){
    const device=await requestDevice.apply(this,arguments)
    device.lost.then(info=>{
      if(info.reason!=='destroyed')console.error('Stage device lost',info.message)
    })
    return device
  }
  const createTexture = GPUDevice.prototype.createTexture
  GPUDevice.prototype.createTexture = function (desc) {
    const texture = createTexture.apply(this, arguments)
    if(desc.label === 'Stage shadow atlas'){
      stats.device=this
      stats.size=texture.width
    }
    return texture
  }
  const createBuffer = GPUDevice.prototype.createBuffer
  GPUDevice.prototype.createBuffer = function (desc) {
    if (desc.label === 'Stage camera and spotlights' && this.adapterInfo) {
      const {vendor, architecture, description} = this.adapterInfo
      stats.adapter = {vendor, architecture, description}
    }
    return createBuffer.apply(this, arguments)
  }
  const write = GPUQueue.prototype.writeBuffer
  GPUQueue.prototype.writeBuffer = function (buffer, offset, data, start = 0, size) {
    if (stats.motion && buffer.label === 'Shadow projection matrices') stats.projectionWrites++
    if (stats.motion && buffer.label === 'Stage mesh') {
      const unit = data.BYTES_PER_ELEMENT || 1
      const bytes = size === undefined ? data.byteLength - start * unit : size * unit
      stats.motion.push({time:performance.now(), bytes, offset, capacity:buffer.size})
    }
    if (buffer.label === 'Stage camera and spotlights' && offset === 0) {
      const unit = data.BYTES_PER_ELEMENT || 1
      const frame = new Float32Array(data.buffer ?? data, (data.byteOffset || 0) + start * unit,
        size === undefined ? undefined : size * unit / 4)
      stats.count = frame[20]
      stats.times.push([performance.now(), stats.count])
      // stage_shadows.rs writes six vec4s followed by seven per active light.
      stats.frame = frame.slice(0, 24 + 28 * stats.count)
      stats.queue = this
    }
    return write.apply(this, arguments)
  }
  const shadowPasses = new WeakSet()
  const begin = GPUCommandEncoder.prototype.beginRenderPass
  GPUCommandEncoder.prototype.beginRenderPass = function (desc) {
    const pass = begin.apply(this, arguments)
    if (desc.label === 'Stage shadow updates') {
      stats.passes++
      stats.view = desc.depthStencilAttachment.view
      shadowPasses.add(pass)
    }
    return pass
  }
  const viewport = GPURenderPassEncoder.prototype.setViewport
  GPURenderPassEncoder.prototype.setViewport = function (x, y, w, h) {
    if (shadowPasses.has(this)) stats.tiles.push([x, y, w, h])
    return viewport.apply(this, arguments)
  }
  const scissor = GPURenderPassEncoder.prototype.setScissorRect
  GPURenderPassEncoder.prototype.setScissorRect = function (x,y,w,h) {
    if (stats.motion && shadowPasses.has(this)) {
      const [left,top,width,height] = stats.tiles.at(-1)
      if (x<left || y<top || x+w>left+width || y+h>top+height || !w || !h)
        throw Error('Shadow redraw escaped its tile')
      stats.pixels += w*h
    }
    return scissor.apply(this, arguments)
  }
}

// Read Depth24Plus through the same texture binding as the receivers. No
// changes to production texture usage, render passes or shader code.
async function shadowDigest() {
  const {device,view,queue} = window.atlas
  const size = window.atlas.size
  await queue.onSubmittedWorkDone()
  const bytes = size * size * 4
  const storage = device.createBuffer({size:bytes,usage:GPUBufferUsage.STORAGE|GPUBufferUsage.COPY_SRC})
  const read = device.createBuffer({size:bytes,usage:GPUBufferUsage.MAP_READ|GPUBufferUsage.COPY_DST})
  try {
    const module = device.createShaderModule({code:`
      @group(0) @binding(0) var atlas:texture_depth_2d;
      @group(0) @binding(1) var<storage,read_write> depths:array<f32>;
      @compute @workgroup_size(8,8)
      fn main(@builtin(global_invocation_id) p:vec3u) {
        depths[p.y*textureDimensions(atlas).x+p.x] = textureLoad(atlas,vec2i(p.xy),0);
      }`})
    const pipeline = await device.createComputePipelineAsync({layout:'auto',compute:{module,entryPoint:'main'}})
    const group = device.createBindGroup({layout:pipeline.getBindGroupLayout(0),entries:[
      {binding:0,resource:view},{binding:1,resource:{buffer:storage}}
    ]})
    const encoder = device.createCommandEncoder()
    const pass = encoder.beginComputePass()
    pass.setPipeline(pipeline)
    pass.setBindGroup(0,group)
    pass.dispatchWorkgroups(size/8,size/8)
    pass.end()
    encoder.copyBufferToBuffer(storage,0,read,0,bytes)
    queue.submit([encoder.finish()])
    await read.mapAsync(GPUMapMode.READ)
    const data = read.getMappedRange()
    if(!new Float32Array(data).some(v=>v>0 && v<1))throw Error('No caster depth in shadow atlas')
    const digest = await crypto.subtle.digest('SHA-256',data)
    return Array.from(new Uint8Array(digest),v=>v.toString(16).padStart(2,'0')).join('')
  } finally {
    read.destroy()
    storage.destroy()
  }
}

async function settledDepth(page) {
  // Studio exposes updated hit targets before submitting the corresponding
  // GPU work. Wait for two more Stage uploads before fencing the queue.
  const count = await page.evaluate(()=>window.atlas.times.length)
  await page.waitForFunction(n=>window.atlas.times.length>=n+2,count)
  return page.evaluate(shadowDigest)
}

async function dragBox(page,tap,lights,samples,warmup,reopen) {
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const center=({r})=>[r.x+r.w/2,r.y+r.h/2]
  const projects=(await state()).hits.find(h=>h.key==='import:portable')
  if(projects)await tap('close:'+projects.pane)
  await tap('builder:snap:free')
  const start=await state()
  const [x,y]=center(start.hits.find(h=>h.key==='orbit'))
  await page.mouse.move(...center(start.hits.find(h=>h.key==='builder:add:box')))
  await page.mouse.down()
  await page.mouse.move(x+155,y+108,{steps:10})
  const frame=(await state()).frame
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
  await page.mouse.up()
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key.startsWith('builder:axis:0:object:')),null,{timeout:3000})
    .catch(async()=>{throw Error('Box placement failed: '+(await state()).notice)})
  const placed=await state()
  const id=placed.hits.find(h=>h.key.startsWith('builder:axis:0:object:')).key.split(':').pop()
  const box=s=>s.hits.filter(h=>h.key==='builder:drag:object:'+id).sort((a,b)=>b.r.w*b.r.h-a.r.w*a.r.h)[0]
  const [a,b]=center(box(placed))
  const original = reopen && await settledDepth(page)
  await page.mouse.move(a,b)
  await page.mouse.down()
  await page.mouse.move(a-12,b,{steps:3})
  await page.evaluate(async()=>{
    await window.atlas.queue.onSubmittedWorkDone()
    Object.assign(window.atlas,{motion:[],tiles:[],times:[],pixels:0,projectionWrites:0})
  })
  // Use real pointer events. Intervals include Chromium input scheduling.
  await page.mouse.move(a-250,b-45,{steps:samples+warmup})
  const result=await page.evaluate(async()=>{
    const {queue,motion,tiles,times}=window.atlas
    await queue.onSubmittedWorkDone()
    window.atlas.motion=null
    const {pixels,projectionWrites}=window.atlas
    const total=tiles.reduce((sum,[,,w,h])=>sum+w*h,0)
    return {motion,tiles:tiles.length,pixels,total,projectionWrites,counts:[...new Set(times.map(t=>t[1]))]}
  })
  await page.mouse.up()
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).commands>n,placed.commands)
  const moved=await state()
  assert.equal(moved.commands,placed.commands+1)
  assert.notDeepEqual(center(box(moved)),[a,b])
  assert.deepEqual(result.counts,[lights])
  assert.ok(result.tiles>0,'Caster never changed shadows')
  assert.ok(result.pixels>0 && result.pixels<result.total,'Expected partial tile redraws during motion')
  assert.equal(result.projectionWrites,0,'A moving box rewrote stationary spotlight projections')
  const writes=result.motion.slice(warmup)
  assert.ok(writes.length>=samples/2,'Insufficient moving frames: '+writes.length)
  assert.ok(writes.every(w=>w.bytes===64 && w.offset===writes[0].offset &&
    w.offset%64===0 && w.offset+w.bytes<=w.capacity),'Expected just the moving box matrix')
  const dt=writes.map((w,i)=>w.time-result.motion[i+warmup-1].time).sort((a,b)=>a-b)
  const percentile=p=>+dt[Math.ceil(dt.length*p)-1].toFixed(2)
  if(reopen){
    const movedDepth = await settledDepth(page)
    assert.notEqual(movedDepth,original,'Moving the box did not change shadow depth')
    await reopen(movedDepth)
  }
  const beforeUndo = reopen && await page.evaluate(()=>window.atlas.passes)
  await tap('stagehand:undo')
  await page.waitForFunction(({id,a,b})=>JSON.parse(document.querySelector('#studio').dataset.state).hits
    .some(h=>h.key==='builder:drag:object:'+id && h.r.x+h.r.w/2===a && h.r.y+h.r.h/2===b),{id,a,b})
  if(reopen){
    // Camera uploads continue while the renderer schedules a shadow update.
    // Require a new depth pass before comparing its full contents.
    await page.waitForFunction(n=>window.atlas.passes>n,beforeUndo)
    assert.equal(await settledDepth(page),original,'Undo changed the original shadow map')
  }
  return {updates:writes.length,medianMs:percentile(.5),p95Ms:percentile(.95),tiles:result.tiles,
    redrawPercent:+(100*result.pixels/result.total).toFixed(2),projectionWrites:result.projectionWrites,
    writeBytes:[...new Set(writes.map(w=>w.bytes))],capacity:writes[0].capacity}
}

async function run(page, base, directory, lights, suffix, samples, warmup, timeout, motion, reopen, archive) {
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  page.on('console', m => {
    if (/GPUValidationError|device lost|invalid (bind group|command buffer)/i.test(m.text()))
      errors.push(m.text())
  })
  await page.addInitScript(probe)
  await page.goto(new URL('?workspace=temple&inspect=motion', base).href)
  const tap = async key => {
    const hit = await page.waitForFunction(k =>
      JSON.parse(document.querySelector('#studio')?.dataset.state || '{}').hits?.find(h => h.key === k),
      key, {timeout:15000})
    const {x, y, w, h} = (await hit.jsonValue()).r
    await page.mouse.click(x + w / 2, y + h / 2)
  }
  await tap('open:Projects')
  if(archive)await page.context().setOffline(true)
  const [picker] = await Promise.all([page.waitForEvent('filechooser'), tap('import:portable')])
  await page.evaluate(() => { window.atlas.tiles = [] })
  await picker.setFiles(archive || path.resolve(directory, lights + suffix + '.schema.json'))
  await page.waitForFunction(() =>
    JSON.parse(document.querySelector('#studio').dataset.state).notice === 'Bundle loaded')
  await page.keyboard.press('Escape')
  await page.waitForFunction(n => window.atlas.count === n && window.atlas.tiles.length >= n, lights)
    .catch(async e => {
      const snapshot = await page.evaluate(() => ({
        active:window.atlas.count, updates:window.atlas.tiles.length,
        notice:JSON.parse(document.querySelector('#studio').dataset.state).notice
      }))
      throw new Error(`Expected ${lights} lights. Observed ${JSON.stringify(snapshot)}`, {cause:e})
    })
  // The floating Projects pane can cover the view cube on small screens.
  // Escape sometimes only clears focus after returning from the file picker.
  const pickerPane = await page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state)
    .hits.find(h=>h.key==='import:portable')?.pane)
  if(pickerPane!==undefined){
    await tap('close:'+pickerPane)
    await page.waitForFunction(()=>!JSON.parse(document.querySelector('#studio').dataset.state)
      .hits.some(h=>h.key==='import:portable'))
  }
  const tiles = await page.evaluate(() => window.atlas.tiles.slice(-window.atlas.count))
  assert.equal(new Set(tiles.map(t => t.join(','))).size, lights)
  const side = tiles[0][2]
  assert.ok(tiles.every(([x,y,w,h]) => w === side && h === side && x % side === 0 && y % side === 0))

  const sample = async () => {
    await page.evaluate(() => { window.atlas.times = [] })
    await page.waitForFunction(n => window.atlas.times.length >= n, samples+warmup, {timeout})
      .catch(async e=>{
        const observed=await page.evaluate(()=>({frames:window.atlas.times.length,lights:window.atlas.count}))
        throw new Error('Atlas cadence timeout '+JSON.stringify({observed,errors}),{cause:e})
      })
    return page.evaluate(async ({samples,warmup}) => {
      const {times, queue, frame, passes, count} = window.atlas
      const intervals = times.slice(warmup,warmup+samples).map(([t],i) => t - times[warmup-1+i][0]).sort((a,b) => a-b)
      const stage = JSON.parse(document.querySelector('#studio').dataset.state).hits.find(h => h.key === 'orbit')
      const rgb = [], slots = []
      for (let i = 24; i < frame.length; i += 28) {
        rgb.push(Array.from(frame.slice(i+20, i+23)))
        slots.push([frame[i+24],frame[i+25]])
      }
      try { await queue.onSubmittedWorkDone() }
      catch(e) { throw new Error(JSON.stringify({adapter:window.atlas.adapter,count,intervals,error:e.message})) }
      return {
        count, passes, rgb, slots, camera:Array.from(frame.slice(0,16)),
        adapter:window.atlas.adapter, viewport:[stage.r.w,stage.r.h],
        stable:times.every(([,n]) => n === count),
        medianMs:+((intervals[Math.floor((samples-1)/2)]+intervals[Math.floor(samples/2)])/2).toFixed(2),
        p95Ms:+intervals[Math.ceil(samples*0.95)-1].toFixed(2),
        jsHeapMiB:performance.memory && +(performance.memory.usedJSHeapSize/1048576).toFixed(1)
      }
    },{samples,warmup})
  }
  const first = await sample()
  assert.equal(first.count, lights)
  assert.ok(first.stable)
  // This fixture uses a fixed Create.Color, so compare captured bytes after
  // reversing capture::Light::color's conversion to normalized shader values.
  for (const c of first.rgb) assert.deepEqual(c.map(v => Math.round(v * 255)), [64,32,16])
  assert.equal(new Set(first.slots.map(t => t.join(','))).size, lights)
  if(archive)return {depth:await page.evaluate(shadowDigest),slots:first.slots,rgb:first.rgb,errors}
  let reopenedDepth
  const roundTrip = async expected => {
    await tap('open:Projects')
    const [copy] = await Promise.all([page.waitForEvent('download'),tap('export:portable')])
    const file = {name:copy.suggestedFilename(),mimeType:'application/json',
      buffer:await require('node:fs/promises').readFile(await copy.path())}
    const projects = await page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state)
      .hits.find(h=>h.key==='export:portable'))
    if(projects)await tap('close:'+projects.pane)
    const fresh = await page.context().browser().newPage({viewport:page.viewportSize(),serviceWorkers:'block'})
    try {
      const saved = await run(fresh,base,directory,lights,suffix,4,2,timeout,false,false,file)
      assert.deepEqual(saved.errors,[])
      assert.deepEqual(saved.slots,first.slots)
      assert.deepEqual(saved.rgb,first.rgb)
      assert.equal(saved.depth,expected,'Offline reopen changed the moved shadow map')
      reopenedDepth=saved.depth
    } finally { await fresh.close() }
  }
  let drag
  if(motion){
    try { drag=await dragBox(page,tap,lights,samples,warmup,reopen && roundTrip) }
    catch(error){
      console.error('Stage motion failed',{lights,adapter:first.adapter,viewport:first.viewport,errors})
      throw error
    }
  }
  const settled=motion ? await sample() : first
  await tap('cube:front')
  await page.waitForFunction(camera=>camera.some((v,i)=>v!==window.atlas.frame[i]),first.camera,{timeout:15000})
  const front = await sample()
  assert.ok(front.stable)
  assert.equal(front.count, lights)
  assert.notDeepEqual(front.camera, first.camera)
  assert.equal(front.passes, settled.passes, 'Camera movement redrew shadows')
  assert.deepEqual(front.slots, first.slots)
  assert.deepEqual(front.rgb, first.rgb)
  assert.deepEqual(errors, [])
  const summary = ({medianMs,p95Ms,jsHeapMiB}) => ({medianMs,p95Ms,jsHeapMiB})
  return {lights, samples, warmup, adapter:first.adapter, viewport:first.viewport, tile:side,
    initial:summary(first), front:summary(front),drag,reopenedDepth}
}

module.exports = async function stageAtlas(browser, base, directory, {counts = [9,21,57], suffix = '', samples=32, warmup=8, timeout=60000, viewport={width:1550,height:960},motion=false,reopen=false} = {}) {
  assert(!reopen || motion,'Offline comparison requires a moving caster')
  assert(Number.isInteger(samples) && samples>=2 && Number.isInteger(warmup) && warmup>=1)
  for (const lights of counts) {
    const page = await browser.newPage({viewport, serviceWorkers:'block'})
    try {
      const result = await run(page, base, directory, lights, suffix, samples, warmup, timeout,motion,reopen)
      console.log(JSON.stringify(result))
    } finally {
      await page.close()
    }
  }
}
module.exports.probe=probe

// Reproduce the release check against an assembled preview, including offline
// import. The server only binds to loopback and never uses a live project URL.
async function main(){
  const {STUDIO_TEST_SITE:site,STAGE_BENCH_DIR:directory}=process.env
  assert(site && directory,'Set STUDIO_TEST_SITE and STAGE_BENCH_DIR first')
  const {version}=JSON.parse(require('node:fs').readFileSync(path.join(site,'version.json'),'utf8'))
  const {chromium}=require('playwright-core')
  const server=require('../serve.cjs')(0,site)
  try {
    await require('./browser-port.cjs')(server)
    const base='http://127.0.0.1:'+server.address().port+'/'
    const browser=await chromium.launch(require('./chrome.cjs'))
    try {
      console.log(JSON.stringify({version,chrome:browser.version()}))
      const compact=process.argv.includes('--compact')
      await module.exports(browser,base,directory,{
        suffix:'-patched',motion:true,reopen:true,timeout:180000,
        ...(compact ? {viewport:{width:1024,height:620},samples:8,warmup:2} : {})
      })
    } finally { await browser.close() }
  } finally { server.close() }
}
if(require.main===module)main().catch(error=>{console.error(error);process.exitCode=1})
