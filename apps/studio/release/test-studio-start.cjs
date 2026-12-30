// The loader must survive module compilation AND asynchronous WebGPU setup.
const assert=require('node:assert/strict')
const fs=require('node:fs/promises')
const path=require('node:path')

// Deliver the real binary in three deliberately uneven chunks. An encoded
// Content-Length must never be compared with the decoded stream.
exports.progress=async(page,base)=>{
  await page.addInitScript(()=>{
    const fetch=window.fetch
    window.fetch=async(...args)=>{
      const response=await fetch(...args)
      if(!response.url.endsWith('/studio_bg.wasm'))return response
      const bytes=new Uint8Array(await response.arrayBuffer())
      window.binaryBytes=bytes.length
      const length=bytes.length
      const stream=new ReadableStream({start(c){
        let offset=0
        window.feed=fraction=>{
          const end=Math.floor(length*fraction)
          c.enqueue(bytes.subarray(offset,end))
          offset=end
          if(end===length)c.close()
        }
      }})
      const headers=new Headers(response.headers)
      if(Number(document.querySelector('#loading').dataset.wasmBytes)){
        headers.set('Content-Encoding','gzip')
        headers.set('Content-Length',String(Math.floor(length/5)))
      }
      return new Response(stream,{headers})
    }
    const adapter=navigator.gpu.requestAdapter.bind(navigator.gpu)
    navigator.gpu.requestAdapter=async(...args)=>{
      await new Promise(resolve=>{window.allowAdapter=resolve})
      const a=await adapter(...args)
      const device=a.requestDevice.bind(a)
      a.requestDevice=async(...args)=>{
        await new Promise(resolve=>{window.allowDevice=resolve})
        return device(...args)
      }
      return a
    }
    window.phases=[]
    addEventListener('studio-compiled',()=>{
      const step=window.studioStartupPhase,show=window.studioFirstFrame
      window.studioStartupPhase=phase=>{step(phase);window.phases.push(phase)}
      window.studioFirstFrame=()=>{show();window.phases.push('presented')}
    })
  })
  await page.goto(base,{waitUntil:'domcontentloaded'})
  await page.waitForFunction(()=>!!window.feed)
  const read=()=>page.locator('#loading').evaluate(el=>Number(el.style.getPropertyValue('--progress')))
  for(const fraction of [.25,.75]){
    await page.evaluate(n=>window.feed(n),fraction)
    const expected=await page.evaluate(n=>.8*Math.floor(binaryBytes*n)/binaryBytes,fraction)
    await page.waitForFunction(v=>Math.abs(Number(document.querySelector('#loading').style.getPropertyValue('--progress'))-v)<1e-6,expected)
    if(process.env.STUDIO_SYMBOL_CAPTURE)await page.locator('#loading svg').screenshot({path:path.join(process.env.STUDIO_SYMBOL_CAPTURE,'progress-'+fraction+'.png')})
    await page.waitForTimeout(150)
    assert(Math.abs(await read()-expected)<1e-6,'progress moved while the stream was stalled')
    const drawn=await page.locator('#loading .draw').evaluate(el=>parseFloat(getComputedStyle(el).strokeDasharray))
    assert(Math.abs(drawn-expected)<1e-5,'rendered stroke disagrees with decoded byte count')
  }
  await page.evaluate(()=>window.feed(1))
  await page.waitForFunction(()=>!!window.allowAdapter)
  const compiled=await read()
  assert(compiled>.8&&compiled<1)
  await page.evaluate(()=>window.allowAdapter())
  await page.waitForFunction(()=>!!window.allowDevice)
  const adapter=await read()
  assert(adapter>compiled&&adapter<1)
  await page.evaluate(()=>window.allowDevice())
  await page.waitForSelector('#loading',{state:'detached'})
  assert.deepEqual(await page.evaluate(()=>window.phases),['adapter','device','initialized','presented'])
}

exports.handoff=async(page,base)=>{
  const svg=await fs.readFile(path.join(__dirname,'../assets/schema-symbol.svg'),'utf8')
  const expected=svg.match(/ d="([^"]+)"/)[1]
  await page.addInitScript(()=>{
    const acquire=GPUCanvasContext.prototype.getCurrentTexture
    const submit=GPUQueue.prototype.submit
    let acquired=false,submitted=false
    GPUCanvasContext.prototype.getCurrentTexture=function(...args){
      if(this.canvas.id==='studio')acquired=true
      return acquire.apply(this,args)
    }
    GPUQueue.prototype.submit=function(...args){
      const result=submit.apply(this,args)
      if(acquired)submitted=true
      return result
    }
    const adapter=navigator.gpu.requestAdapter.bind(navigator.gpu)
    navigator.gpu.requestAdapter=async(...args)=>{
      await new Promise(resolve=>{window.allowAdapter=resolve})
      return adapter(...args)
    }
    addEventListener('studio-compiled',()=>{
      const show=window.studioFirstFrame
      window.studioFirstFrame=()=>{
        window.presented={submitted,visible:!!document.querySelector('#loading:not([data-state])')}
        show()
      }
    })
  })
  for(const motion of ['no-preference','reduce']){
    await page.emulateMedia({reducedMotion:motion})
    if(motion==='reduce')await page.reload()
    else await page.goto(base+'?inspect=motion')
    await page.waitForFunction(()=>!!window.allowAdapter)
    const logo=page.locator('#loading svg')
    assert(await logo.isVisible())
    assert.equal(await logo.getAttribute('viewBox'),'-16 -16 544 544')
    assert.equal(await logo.locator('path').getAttribute('d'),expected)
    assert.equal(await logo.locator('path').getAttribute('stroke'),'#72DEC2')
    assert.equal(await logo.evaluate(el=>el.getAnimations({subtree:true}).length),motion==='reduce'?0:1)
    if(process.env.STUDIO_SYMBOL_CAPTURE)await logo.screenshot({path:path.join(process.env.STUDIO_SYMBOL_CAPTURE,motion+'.png')})
    await page.evaluate(()=>window.allowAdapter())
    await page.waitForSelector('#loading',{state:'detached'})
    assert.deepEqual(await page.evaluate(()=>window.presented),{submitted:true,visible:true})
    await page.waitForSelector('#controls button',{state:'attached'})
    if(process.env.STUDIO_SYMBOL_CAPTURE)await page.screenshot({path:path.join(process.env.STUDIO_SYMBOL_CAPTURE,'toolbar.png'),clip:{x:0,y:0,width:600,height:72}})
  }
}
exports.failure=async(page,base)=>{
  // A truncated binary exercises compileStreaming without a synthetic network console error.
  await page.route('**/studio_bg.wasm',r=>r.fulfill({status:200,contentType:'application/wasm',body:'incomplete'}))
  await page.goto(base)
  const retry=page.getByRole('button',{name:'Reload Studio'})
  await retry.waitFor()
  assert.match(await page.locator('#loading p').textContent(),/Could not start/)
  assert.equal(await page.locator('#loading svg').evaluate(el=>el.getAnimations({subtree:true}).length),0)
  await page.unroute('**/studio_bg.wasm')
  await retry.click()
  await page.waitForSelector('#controls button',{state:'attached'})
  await page.waitForSelector('#loading',{state:'detached'})
}
