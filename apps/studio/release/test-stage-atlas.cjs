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
      shadowPasses.add(pass)
    }
    return pass
  }
  const viewport = GPURenderPassEncoder.prototype.setViewport
  GPURenderPassEncoder.prototype.setViewport = function (x, y, w, h) {
    if (shadowPasses.has(this)) stats.tiles.push([x, y, w, h])
    return viewport.apply(this, arguments)
  }
}

async function run(page, base, directory, lights, suffix, samples, warmup, timeout) {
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
  const [picker] = await Promise.all([page.waitForEvent('filechooser'), tap('import:portable')])
  await page.evaluate(() => { window.atlas.tiles = [] })
  await picker.setFiles(path.resolve(directory, lights + suffix + '.schema.json'))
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
  await tap('cube:front')
  await page.waitForFunction(camera=>camera.some((v,i)=>v!==window.atlas.frame[i]),first.camera,{timeout:15000})
  const front = await sample()
  assert.ok(front.stable)
  assert.equal(front.count, lights)
  assert.notDeepEqual(front.camera, first.camera)
  assert.equal(front.passes, first.passes, 'Camera movement redrew shadows')
  assert.deepEqual(front.slots, first.slots)
  assert.deepEqual(front.rgb, first.rgb)
  assert.deepEqual(errors, [])
  const summary = ({medianMs,p95Ms,jsHeapMiB}) => ({medianMs,p95Ms,jsHeapMiB})
  return {lights, samples, warmup, adapter:first.adapter, viewport:first.viewport, tile:side,
    initial:summary(first), front:summary(front)}
}

module.exports = async function stageAtlas(browser, base, directory, {counts = [9,21,57], suffix = '', samples=32, warmup=8, timeout=60000, viewport={width:1550,height:960}} = {}) {
  assert(Number.isInteger(samples) && samples>=2 && Number.isInteger(warmup) && warmup>=1)
  for (const lights of counts) {
    const page = await browser.newPage({viewport, serviceWorkers:'block'})
    try {
      const result = await run(page, base, directory, lights, suffix, samples, warmup, timeout)
      console.log(JSON.stringify(result))
    } finally {
      await page.close()
    }
  }
}
module.exports.probe=probe
