// Run with a disposable browser profile and only the locally built Studio site.
const {test}=require('node:test')
const assert=require('node:assert/strict')
const {chromium}=require('playwright-core')
const serve=require('../serve.cjs')
const ready=require('./browser-port.cjs')

for(const mobile of [true,false]) test('Saved stacks · '+(mobile?'touch':'desktop'),{timeout:120000},async t=>{
  const server=serve(0,process.env.STUDIO_TEST_SITE)
  t.after(()=>server.close())
  await ready(server)
  const base='http://127.0.0.1:'+server.address().port+'/'
  const browser=await chromium.launch(require('./chrome.cjs'))
  t.after(()=>browser.close())
  const page=await browser.newPage({serviceWorkers:'block',hasTouch:mobile,isMobile:mobile,
    viewport:mobile?{width:360,height:720}:{width:1480,height:900}})
  await page.route('**/*',route=>route.request().url().startsWith(base)?route.continue():route.abort())
  const errors=[]
  page.on('pageerror',e=>errors.push(e.message))
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state||'{}'))
  const tap=async(key,text='')=>{
    // Presentation is asynchronous. Wait for the newly opened menu, and for
    // the previous one to leave before clicking the layer strip underneath.
    await page.waitForFunction(([key,text])=>{
      const {hits}=JSON.parse(document.querySelector('#studio').dataset.state)
      if(key==='reuse'&&hits.some(h=>h.key.startsWith('menu:reuse:')))return false
      return hits.some(h=>h.key.startsWith(key)&&h.label.includes(text))
    },[key,text],{timeout:8000}).catch(()=>{})
    const before=await state()
    const hit=before.hits.find(h=>h.key.startsWith(key)&&h.label.includes(text))
    if(!hit&&process.env.SAVED_SHOTS)await page.screenshot({path:process.env.SAVED_SHOTS+'-'+mobile+'-failed.png'})
    assert(hit,'Missing '+key+' '+text+' · '+before.notice+' · '+JSON.stringify(before.hits.filter(h=>h.key.includes('reuse'))))
    const {x,y,w,h}=hit.r
    if(mobile&&key.startsWith('menu:reuse:'))assert(h>=44&&w>=44)
    if(mobile)await page.touchscreen.tap(x+w/2,y+h/2)
    else await page.mouse.click(x+w/2,y+h/2)
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+4,before.frame)
  }
  const choose=(op,label)=>tap('menu:reuse:'+op+':',label)
  await page.goto(base+'?inspect=motion&workspace=build&extensions=none')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state||'{}').tick>5)
  if(mobile&&!(await state()).hits.some(h=>h.key==='reuse'))await tap('open:Stack')
  const initial=(await state()).commands
  await tap('reuse')
  await choose('save-layer')
  await page.locator('#typing').fill('House glow')
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+2,(await state()).frame)
  await page.keyboard.press('Enter')
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).commands===n+1,initial)
  await page.locator('#typing').waitFor({state:'hidden'})
  await tap('reuse')
  if(process.env.SAVED_SHOTS)await page.screenshot({path:process.env.SAVED_SHOTS+'-'+mobile+'.png'})
  await choose('item','House glow')
  await choose('link')
  await choose('target','Layer')
  assert.equal((await state()).commands,initial+1)
  await choose('confirm')
  assert.equal((await state()).commands,initial+2)
  await tap('reuse')
  await choose('local','House glow')
  await choose('unique')
  await choose('confirm')
  assert.equal((await state()).commands,initial+3)
  await tap('reuse')
  await choose('item','House glow')
  await choose('delete')
  await choose('delete-now')
  assert.equal((await state()).commands,initial+4)
  await tap('undo')
  await tap('reuse')
  await choose('item','House glow')
  assert.equal((await state()).commands,initial+3)
  assert.deepEqual(errors,[])
})
