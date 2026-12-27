// Load the approved origin from disk. Block all traffic except the disposable API.
import {createRequire} from 'node:module'
import assert from 'node:assert/strict'

export async function phone({origin,url,tokens},check){
  assert.equal(new URL(url).hostname,'127.0.0.1')
  const {chromium}=createRequire(import.meta.url)('playwright-core')
  const browser=await chromium.launch({channel:'chrome',headless:true})
  try{
    const context=await browser.newContext({viewport:{width:360,height:650},hasTouch:true,serviceWorkers:'block'})
    await context.grantPermissions(['local-network-access'],{origin})
    const page=await context.newPage()
    page.setDefaultTimeout(4800)
    const errors=[]
    page.on('pageerror',error=>errors.push(error.name))
    const assets=['studio.js','studio_bg.wasm','instrument-surface.mjs','instrument.html','instrument.mjs','instrument-sdk.mjs','schema-logo-dark-512.png']
    await page.route('**/*',r=>{
      const req=new URL(r.request().url())
      const name=req.pathname.slice(1)
      if(req.search||req.hash)return r.abort()
      if(req.origin===origin&&assets.includes(name))return r.fulfill({path:'web/'+name,...(name.endsWith('.wasm')?{contentType:'application/wasm'}:{})})
      if(req.origin===url&&name==='api/remote/instruments')return r.continue()
      return r.abort()
    })
    await page.goto(origin+'/instrument.html')
    await page.fill('#host',url)
    await page.locator('#token').evaluate((el,value)=>{el.value=value},tokens[0])
    await page.tap('#login button')
    const status=text=>page.waitForFunction(text=>document.querySelector('#status').innerText.startsWith(text),text)
    await status('Connected')
    assert.equal(await page.inputValue('#token'),'')
    await check({context,page,status})
    assert.deepEqual(errors,[])
  } finally {await browser.close()}
}
