// Run against a staged Studio web build. No user profile, node, or output.
const {chromium}=require('playwright-core')
const {once}=require('node:events')
const assert=require('node:assert/strict')
const fs=require('node:fs')
async function run(){
 const server=require('../serve.cjs')(0)
 await once(server,'listening')
 const origin='http://127.0.0.1:'+server.address().port
 let browser
 try{
   browser=await chromium.launch({channel:'chrome',headless:true,args:['--mute-audio','--enable-unsafe-webgpu']})
   const page=await browser.newPage({viewport:{width:1360,height:960},serviceWorkers:'block'})
   await page.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort())
   page.on('pageerror',e=>console.error(e.message))
   await page.addInitScript(()=>{
     const play=HTMLMediaElement.prototype.play
     HTMLMediaElement.prototype.play=function(...args){
       if(this.src.startsWith('blob:'))window.testAudio=this
       return play.apply(this,args)
     }
   })
   await page.goto(origin+'/?inspect=motion')
   async function find(prefix){
     const handle=await page.waitForFunction(prefix=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key.startsWith(prefix)&&h.r.h>4),prefix,{timeout:30000})
     return handle.jsonValue()
   }
   async function click(prefix){
     console.log('Checking',prefix)
     const {r}=await find(prefix)
     await page.mouse.click(r.x+r.w/2,r.y+r.h/2)
   }
   fs.mkdirSync('output/playwright',{recursive:true})
   try{
     await click('widgets')
     await click('menu:open:Timeline')
     await click('seq:new')
     const chooser=page.waitForEvent('filechooser')
     await click('seq:audio')
     const wav=Buffer.alloc(32044)
     wav.write('RIFF');wav.writeUInt32LE(wav.length-8,4);wav.write('WAVEfmt ',8)
     wav.writeUInt32LE(16,16);wav.writeUInt16LE(1,20);wav.writeUInt16LE(1,22)
     wav.writeUInt32LE(8000,24);wav.writeUInt32LE(16000,28);wav.writeUInt16LE(2,32);wav.writeUInt16LE(16,34)
     wav.write('data',36);wav.writeUInt32LE(wav.length-44,40)
     await (await chooser).setFiles({name:'Silence.wav',mimeType:'audio/wav',buffer:wav})
     assert.match((await find('seq:clip:')).label,/Silence/)
     await click('seq:play')
     await find('seq:pause')
     await page.waitForFunction(()=>window.testAudio?.currentTime>0.12 && !window.testAudio.paused)
     await click('seq:pause')
     await find('seq:play')
     await page.waitForFunction(()=>window.testAudio?.paused)
     await click('seq:grid')
     await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='seq:grid' && h.label.includes('Beats')))
     await page.screenshot({path:'output/playwright/timeline.png'})
     console.log('Timeline web smoke passed')
   }catch(e){
     console.log(await page.locator('#studio').evaluate(el=>{
       const s=JSON.parse(el.dataset.state||'{}')
       return [s.notice,s.hits?.map(h=>h.key).filter(k=>/seq|Timeline|widgets/.test(k))]
     }))
     await page.screenshot({path:'output/playwright/timeline-error.png'})
     throw e
   }
 }finally{await browser?.close();server.close()}
}
run().catch(e=>{console.error(e);process.exitCode=1})
