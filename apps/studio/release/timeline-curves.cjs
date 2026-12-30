// Capture an isolated WASM debug trial. No user storage, external hosts or hardware.
const {chromium}=require('playwright-core')
const {once}=require('node:events')
const assert=require('node:assert/strict')
const fs=require('node:fs')
async function run(){
 const server=require('../serve.cjs')(0)
 await once(server,'listening')
 const origin='http://127.0.0.1:'+server.address().port
 let browser
 try {
   browser=await chromium.launch({channel:'chrome',headless:true,args:['--mute-audio','--enable-unsafe-webgpu']})
   const page=await browser.newPage({viewport:{width:1216,height:1020},serviceWorkers:'block'})
   await page.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort())
   page.on('pageerror',e=>console.error(e.message))
   page.on('console',m=>{if(m.type()==='error')console.error(m.text().slice(0,500))})
   await page.goto(origin+'/?inspect=motion&trial=timeline-curves')
   const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state||'{}'))
   const hit=async key=>(await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key===k&&h.r.h>4),key,{timeout:20000})).jsonValue()
   async function click(key,f=0.5){
     const {r}=await hit(key)
     const before=(await state()).frame
     await page.mouse.click(r.x+r.w*f,r.y+r.h/2)
     await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+2,before)
   }
   fs.mkdirSync('output/playwright',{recursive:true})
   try {
     await hit('seq:lane:wash-2')
     await click('slider:seq:seek',1/24)
     for(const [i,name] of ['Hold','Linear','Ease in','Ease out','Smooth'].entries()){
       assert.equal((await hit('seq:transition:'+i)).label,name)
       await click('seq:transition:'+i)
       const label=(await hit('field:seq:value')).label
       const v=Number(label.split(/\s+/).pop())
       const expected=[0.14,0.4925,0.228125,0.756875,0.3603125][i]
       assert.ok(Math.abs(v-expected)<0.002,name+' at 1s read '+label)
     }
     await click('seq:segment:wash-1:2')
     await click('seq:transition:0')
     await click('seq:point:wash-0:2')
     await click('slider:seq:seek',0.43125)
     await page.mouse.move(2,2)
     await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='field:seq:seek' && h.label.startsWith('10.3')))
     const s=await state()
     console.log(s.notice,s.error,s.hits.filter(h=>h.key.startsWith('field:seq:')).map(h=>h.label))
     assert.ok(!s.error)
     await page.screenshot({path:'output/playwright/timeline-curves.png'})
   }catch(e){
     const s=await state()
     console.error(s.error,s.notice,s.hits?.filter(h=>h.key.startsWith('field:seq:')).map(h=>h.label))
     await page.screenshot({path:'target/curves-error.png'})
     throw e
   }
 }finally{await browser?.close();server.close()}
}
run().catch(e=>{console.error(e);process.exitCode=1})
