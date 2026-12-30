// The loader must survive module compilation AND asynchronous WebGPU setup.
const assert=require('node:assert/strict')
const fs=require('node:fs/promises')
const path=require('node:path')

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
