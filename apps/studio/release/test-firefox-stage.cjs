// Use packaged sites and a disposable headed Firefox profile on a WebGPU host.
const assert=require('node:assert/strict')
const fs=require('node:fs')
const path=require('node:path')
const {firefox}=require('playwright-core')
const serve=require('../serve.cjs')
const ready=require('./browser-port.cjs')
const review=require('./test-review-keys.cjs')

async function sample(page){
  return page.evaluate(async()=>{
    const state=()=>JSON.parse(document.querySelector('#studio').dataset.state)
    const start=state(),now=performance.now()
    await new Promise(resolve=>setTimeout(resolve,10000))
    const end=state()
    return {fps:+(1000*(end.frame-start.frame)/(performance.now()-now)).toFixed(2),
      ticks:end.tick-start.tick,fixtures:end.scene.fixtures.length,
      triangles:end.scene.triangles,scale:end.display.scene}
  })
}

async function check(browser,site){
  const version=JSON.parse(fs.readFileSync(path.join(site,'version.json'))).version
  const server=serve(0,site)
  try{
    await ready(server)
    const base='http://127.0.0.1:'+server.address().port+'/'
    const page=await browser.newPage({viewport:{width:1550,height:960},serviceWorkers:'block'})
    const errors=[]
    page.on('pageerror',error=>errors.push(error.message))
    try{
      await page.goto(base+'?workspace=temple&inspect=motion')
      assert(await page.evaluate(async()=>!!await navigator.gpu?.requestAdapter()),'Firefox needs a WebGPU adapter')
      await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').tick>10)
      await page.waitForTimeout(5000)
      const baseline=await sample(page)
      assert.equal(baseline.fixtures,15)
      assert.equal(baseline.triangles,845)
      assert(baseline.ticks>0 && baseline.fps>0)
      console.log(JSON.stringify({version,firefox:browser.version(),baseline}))
      await review(page,base)
      const edited=await sample(page)
      assert.equal(edited.fixtures,baseline.fixtures+1)
      assert(edited.ticks>0 && edited.fps>0)
      assert.deepEqual(errors,[])
      console.log(JSON.stringify({version,edited}))
    }finally{await page.close()}
  }finally{server.close()}
}

async function main(){
  const sites=process.argv.slice(2)
  assert(sites.length,'Pass at least one packaged site directory')
  for(const site of sites){
    console.log('Opening',site)
    // Each build gets a fresh profile and GPU process.
    const browser=await firefox.launch({headless:false,executablePath:firefox.executablePath(),
      firefoxUserPrefs:{'dom.webgpu.enabled':true}})
    const deadline=setTimeout(()=>{console.error('Firefox check exceeded two minutes');process.exitCode=1;void browser.close()},120000)
    try{await check(browser,site)}
    finally{clearTimeout(deadline);await browser.close()}
  }
}
main().catch(error=>{console.error(error);process.exitCode=1})
