// Run after building web/, with Chrome and playwright-core available.
// A fresh non-private profile gives Chrome real installability checks. Never
// accept an installation prompt or write shortcuts to the user's desktop.
const { test } = require('node:test')
const assert = require('node:assert/strict')
const { chromium } = require('playwright-core')
const browserPort = require('./browser-port.cjs')
const { assets } = require('./shell.cjs')
const serve = require('../serve.cjs')
const fs = require('node:fs/promises')
const path = require('node:path')
const os = require('node:os')

// Chrome can wait 60 seconds before requesting sw.js after the offline reload.
test('Studio is installable and can open its captured editor offline', { timeout: 180000 }, async t => {
  // Change the shell on a temporary origin without touching development files.
  const dir = await fs.mkdtemp(path.join(os.tmpdir(), 'studio-pwa-'))
  t.after(() => fs.rm(dir, {recursive:true, force:true}))
  await Promise.all(Object.keys(assets).map(name =>
    fs.copyFile(path.join(process.env.STUDIO_TEST_SITE||path.join(__dirname,'../web'),name), path.join(dir,name))))
  const server = serve(0, dir)
  t.after(() => server.close())
  await browserPort(server)
  const url = 'http://127.0.0.1:' + server.address().port + '/'
  const context = await chromium.launchPersistentContext('', {
    ...require('./chrome.cjs'), hasTouch: true, viewport: {width: 360, height: 640}
  })
  t.after(() => context.close())
  const errors = []
  const page = await context.newPage()
  await require('./graphics-probe.cjs')(page)
  page.on('pageerror', error => errors.push(error.message))
  const cdp = await context.newCDPSession(page)
  await cdp.send('Page.enable')
  await page.goto(url)
  await page.waitForSelector('#controls button', {state:'attached'})
  await page.waitForFunction(() => navigator.serviceWorker.controller !== null)
  const manifest = await cdp.send('Page.getAppManifest')
  assert.deepEqual(manifest.errors, [])
  assert.equal(JSON.parse(manifest.data).display, 'standalone')
  assert.deepEqual((await cdp.send('Page.getInstallabilityErrors')).installabilityErrors, [])
  const cached = await page.evaluate(async () => {
    const keys = await caches.keys()
    const cache = await caches.open(keys.find(name => name.startsWith('schema-studio:')))
    return (await cache.keys()).map(req => req.url).sort()
  })
  assert.deepEqual(cached, Object.keys(assets).map(name => url + (name === 'index.html' ? '' : name)).sort())
  await context.setOffline(true)
  await page.reload()
  await page.waitForSelector('#controls button', {state:'attached'})
  await page.waitForSelector('#loading', {state:'detached'})
  // The preview opens on Stage. Shift+H there hides overlays. Handheld
  // uses the same shortcut in the standard editor.
  const controls=()=>page.locator('#controls button').allTextContents()
  const hasKit=labels=>labels.some(label=>label.startsWith('Place Column'))
  if(hasKit(await controls())){
    await page.keyboard.press('Shift+H')
    await page.waitForFunction(()=>!document.querySelector('#controls').textContent.includes('Place Column'))
    await page.keyboard.press('Escape')
    await page.waitForFunction(()=>document.querySelector('#controls').textContent.includes('Place Column'))
  }
  const studio=await page.goto(url+'?workspace=studio')
  assert(studio.fromServiceWorker())
  await page.waitForSelector('#controls button', {state:'attached'})
  assert(!hasKit(await controls()))
  await page.keyboard.press('Shift+H')
  await page.waitForFunction(() => document.querySelector('#controls').textContent.includes('Edit Block'))
  assert.equal(await page.evaluate(async () => {
    try { await fetch('./api/status'); return true } catch { return false }
  }), false)
  await context.setOffline(false)
  const index = path.join(dir, 'index.html')
  const title = await page.title()
  await fs.writeFile(index, (await fs.readFile(index, 'utf8')).replace('</title>', ' update</title>'))
  await page.evaluate(async () => (await navigator.serviceWorker.ready).update().then(() => true))
  await page.waitForFunction(async () => !!(await navigator.serviceWorker.ready).waiting)
  assert.equal(await page.title(), title)
  await page.close()
  // A new page opened immediately can keep the old worker alive. Observe
  // activation from the worker instead of depending on an arbitrary delay.
  const worker = context.serviceWorkers().at(-1)
  await worker.evaluate(async () => {
    for (let i = 0; i < 80; i++) {
      if (!self.registration.waiting && (await caches.keys()).length === 1) return
      await new Promise(resolve => setTimeout(resolve, 100))
    }
    throw new Error('Old cache is still retained')
  })
  await context.setOffline(true)
  const updated = await context.newPage()
  await updated.goto(url)
  await updated.waitForSelector('#controls button', {state:'attached'})
  assert.equal(await updated.title(), title + ' update')
  await updated.setViewportSize({width:1550,height:960})
  if(process.env.GITHUB_ACTIONS==='true'||process.env.SCHEMA_PREVIEW==='1'){
    await updated.reload()
    await updated.waitForSelector('#controls button',{state:'attached'})
    const labels=await updated.locator('#controls button').allTextContents()
    assert.equal(labels.some(label=>label.startsWith('Temple section')),process.env.SCHEMA_TEMPLE_DEFAULT==='1','default workspace')
  }
  updated.on('pageerror',error=>errors.push(error.message))
  for(const [entry,door,temple] of [
    ['?workspace=build',true,false],
    ['?workspace=temple',true,true],
    ['index.html?workspace=build&extensions=stagehand',false,false],
  ]){
    const response=await updated.goto(url+entry)
    assert(response.fromServiceWorker(),entry)
    assert.equal(updated.url(),url+entry)
    await updated.waitForSelector('#controls button',{state:'attached'})
    const controls=await updated.locator('#controls button').allTextContents()
    assert(controls.some(label=>label.startsWith('Local recipes')),entry)
    assert.equal(controls.some(label=>label.startsWith('Place Door')),door,entry)
    assert.equal(controls.some(label=>label.startsWith('Temple section')),temple,entry)
  }
  const keys=await updated.evaluate(async()=>{
    const cache=await caches.open((await caches.keys())[0])
    return (await cache.keys()).map(request=>request.url).sort()
  })
  assert.deepEqual(keys,cached)
  for(const entry of ['?workspace=build&project=test','?workspace=build&workspace=studio','api/projects?workspace=build']){
    await assert.rejects(updated.goto(url+entry),/ERR_INTERNET_DISCONNECTED/)
  }
  assert.deepEqual(errors, [])
})
