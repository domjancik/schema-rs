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
    window.queueStats.times.length=0
    window.queueStats.peak=window.queueStats.pending
    await new Promise(resolve=>setTimeout(resolve,10000))
    const end=state()
    const {times,peak}=window.queueStats
    times.sort((a,b)=>a-b)
    return {fps:+(1000*(end.frame-start.frame)/(performance.now()-now)).toFixed(2),
      maxPending:peak,medianQueueMs:times[Math.floor(times.length/2)]??null,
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
    await page.addInitScript(()=>{
      const stats=window.queueStats={pending:0,peak:0,times:[]}
      const done=GPUQueue.prototype.onSubmittedWorkDone
      GPUQueue.prototype.onSubmittedWorkDone=function(){
        const start=performance.now()
        const work=done.call(this)
        stats.peak=Math.max(stats.peak,++stats.pending)
        work.then(()=>{stats.pending--;stats.times.push(performance.now()-start)},()=>{stats.pending--})
        return work
      }
    })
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
      for(const result of [baseline,edited]){
        assert(result.maxPending>=1 && result.maxPending<=2,'Unexpected WebGPU queue depth')
        if(process.env.STUDIO_TEST_MIN_UPDATES)
          assert(result.fps>=Number(process.env.STUDIO_TEST_MIN_UPDATES),'Below requested Studio updates per second')
      }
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
