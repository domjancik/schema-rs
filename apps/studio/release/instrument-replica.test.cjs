// Run with node --test against Studio's staged web directory. Only the isolated
// local origin is allowed. No browser profiles, real projects or device ports.
const {test} = require('node:test')
const assert = require('node:assert/strict')
const browserPort = require('./browser-port.cjs')
const fs = require('node:fs')
const path = require('node:path')
const {chromium} = require('playwright-core')
const serve = require('../serve.cjs')
const web = path.resolve(process.env.STUDIO_REPLICA_WEB || path.join(__dirname, '../web'))
const fixture = process.env.STUDIO_REPLICA_PROJECT ||
  path.join(__dirname, '../../../examples/instruments/breathing-speed.json')
const K1 = 'instrument:control:K1'
const K2 = 'instrument:control:K2'
const controls = 'event:surface:replica:'

function captureProject() {
  const project = JSON.parse(fs.readFileSync(fixture, 'utf8'))
  assert.equal(project.output.enabled, false)
  assert.equal(project.authoring.instrument_bindings.bindings[0].source.device, 'mpd218')
  return JSON.stringify({
    layout: {root:{Leaf:1}, items:{1:'Event input'}, floats:[], next:2},
    doc:{project,fixture:'fixture-1',layer:0,selection:1,route:[],show:{cues:[],current:null,manual:{},managed:[]}},
    library:[],undo:[],history:[]
  })
}

async function session(t, touch, inspector = false, chat = false, planner) {
  assert.ok(fs.existsSync(path.join(web,'studio_bg.wasm')), 'Stage the integrated Studio WASM in STUDIO_REPLICA_WEB')
  const server = serve(0,web,planner)
  await browserPort(server)
  t.after(() => server.close())
  const origin = 'http://127.0.0.1:' + server.address().port
  const browser = await chromium.launch(require('./chrome.cjs'))
  t.after(() => browser.close())
  const viewport = touch ? {width:390,height:760} : {width:1180,height:1150}
  const page = await browser.newPage({viewport,hasTouch:touch,serviceWorkers:'block'})
  await page.route('**/*', r => new URL(r.request().url()).origin===origin ? r.continue() : r.abort())
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  const document = JSON.parse(captureProject())
  if (chat) document.layout.items[1] = 'Stagehand'
  if(chat==='render'){
    const project=document.doc.project
    document.doc.layer=1
    project.fixtures[0].position=[0,2,0]
    project.content['fixture-1'][1]={name:'Blue fill',root:{id:1,behavior:'Create.Color',properties:{Color:'#0033ff'},children:[],drivers:{}}}
  }
  if (inspector) {
    if (!chat) document.layout.items[1] = 'Inspector'
    const project = document.doc.project
    delete project.authoring.instrument_bindings
    project.content['fixture-1'][0].root = {
      id:1, behavior:'Create.Value.LFO', properties:{Type:2}, children:[], drivers:{}
    }
  }
  await page.addInitScript(data => {
    if (location.origin===data.origin) localStorage.setItem('atelier-session-1',data.save)
  }, {origin,save:JSON.stringify(document)})
  await page.goto(origin+'/?inspect=motion'+(chat?'&extensions=stagehand':''))
  const state = () => page.locator('#studio').evaluate(el => JSON.parse(el.dataset.state || '{}'))
  const find = async (prefix, text='') => {
    const handle = await page.waitForFunction(({prefix,text}) => {
      const state = JSON.parse(document.querySelector('#studio')?.dataset.state || '{}')
      return state.hits?.find(h => h.key.startsWith(prefix) && h.label.includes(text) && h.r.h>4 && h.r.w>4)
    }, {prefix,text}, {timeout:15000})
    const hit = await handle.jsonValue()
    await handle.dispose()
    return hit
  }
  const tap = async (key,text) => {
    const {r} = await find(key,text)
    const [x,y] = [r.x+r.w/2,r.y+r.h/2]
    if (touch) await page.touchscreen.tap(x,y)
    else await page.mouse.click(x,y)
  }
  await tap('open:Projects')
  await tap('projects:0')
  await page.waitForFunction(() => /Project opened|Unsaved work/.test(JSON.parse(document.querySelector('#studio').dataset.state).notice))
  if ((await state()).notice.startsWith('Unsaved work')) await tap('projects:0')
  await page.waitForFunction(() => JSON.parse(document.querySelector('#studio').dataset.state).notice==='Project opened')
  if (inspector || chat) return {page,state,find,tap,errors}
  if (touch) {
    await tap('widgets')
    await tap('menu:open:Event input')
  }
  await tap('event:surface:toggle')
  await tap('event:surface:page:1')
  await find(K1,'0.250 Hz')
  const hits = (await state()).hits.filter(h => h.key.startsWith('instrument:control:'))
  assert.equal(new Set(hits.map(h=>h.key)).size,22)
  for (const {r} of hits) {
    assert.ok(r.x>=0 && r.y>=0 && r.x+r.w<=viewport.width+1 && r.y+r.h<=viewport.height+1)
  }
  const capture = async name => {
    if(process.env.STUDIO_INSTRUMENT_EVIDENCE){
      const dir=path.resolve(__dirname,'../.engine-evidence')
      fs.mkdirSync(dir,{recursive:true})
      await page.screenshot({path:path.join(dir,name+'.png')})
    }
  }
  await capture(touch?'phone':'desktop')
  return {page,state,find,tap,errors,capture}
}

test('MPD218 pickup changes accepted speed before one release edit', {timeout:90000}, async t => {
  const {page,state,find,errors} = await session(t,false)
  const {r} = await find(K1)
  const initial = await state()
  const x = r.x+r.w/2
  await page.mouse.move(x,r.y+r.h-1)
  await page.mouse.down()
  try {
    await find(K1,'Waiting for pickup')
    await page.mouse.move(x,r.y+1,{steps:5})
    await find(K1,'Picked up')
    await page.mouse.move(x,r.y+r.h/2,{steps:4})
    await find(K1,'0.28')
    const during = await state()
    assert.equal(during.commands, initial.commands)
    assert.equal(during.rev, initial.rev)
    assert.ok(during.tick > initial.tick)
  } finally {
    await page.mouse.up()
  }
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).commands===n+1,initial.commands)
  await page.keyboard.press('Control+z')
  await find(K1,'0.250 Hz')
  assert.deepEqual(errors,[])
})

test('touch switches banks without moving a pinned assignment', {timeout:90000}, async t => {
  const {find,tap,state,errors} = await session(t,true)
  await tap(controls+'add')
  await find(controls+'next','B')
  await find(K1,'Unassigned')
  await tap(controls+'prev')
  await find(K1,'0.250 Hz')
  await tap(K1)
  await tap(controls+'pin')
  await find(K1,'pinned')
  const count = (await state()).commands
  await tap(controls+'next')
  await find(controls+'next','B')
  await find(K1,'pinned')
  assert.equal((await state()).commands,count)
  await tap(K2)
  await tap(controls+'assign')
  await tap('menu:'+controls+'assign:', 'Breathing speed')
  await find(K2,'Breathing speed')
  assert.equal((await state()).commands,count+1)
  await tap(controls+'prev')
  await find(K2,'Unassigned')
  await find(K1,'pinned')
  assert.deepEqual(errors,[])
})

test('Surface brightness tab commits one master change on release',async t=>{
  const {page,state,find,tap,errors}=await session(t,false)
  await tap('event:surface:page:0')
  await tap('event:surface:generate')
  await tap('event:surface:tab:new')
  await tap('menu:event:surface:tab:brightness')
  const {r}=await find('instrument:widget:','Project master')
  const before=(await state()).commands
  await page.mouse.move(r.x+r.w*.7,r.y+r.h/2)
  await page.mouse.down()
  await page.mouse.move(r.x+r.w*.31,r.y+r.h/2,{steps:5})
  assert.equal((await state()).commands,before)
  await page.mouse.up()
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).commands===n+1,before)
  assert.deepEqual(errors,[])
})

for(const touch of [false,true])test('surface tabs switch independently on '+(touch?'touch':'desktop'),{timeout:90000},async t=>{
  const {page,state,find,tap,errors}=await session(t,touch)
  const tab='event:surface:tab:', widget='instrument:widget:'
  await tap('event:surface:page:0')
  await tap('event:surface:generate')
  const first=await find(tab+'pick:')
  const original=await find(widget)
  await tap(tab+'new')
  await tap('menu:'+tab+'start:')
  // A single widget can still belong to the original tab while creation
  // is pending. Wait for the new tab and its own widget in the same frame.
  await page.waitForFunction(({tab,widget,prior,control})=>{
    const hits=JSON.parse(document.querySelector('#studio').dataset.state).hits
    return hits.some(h=>h.key.startsWith(tab+'pick:')&&h.key!==prior)
      && hits.some(h=>h.key.startsWith(widget)&&h.key!==control)
      && !hits.some(h=>h.key===control)
  },{tab,widget,prior:first.key,control:original.key})
  const single=async()=>page.waitForFunction(prefix=>{
    const hits=JSON.parse(document.querySelector('#studio').dataset.state).hits
    return hits.filter(h=>h.key.startsWith(prefix)).length===1
  },widget)
  await single()
  const second=(await state()).hits.find(h=>h.key.startsWith(tab+'pick:')&&h.key!==first.key)
  assert.ok(second)
  const created=await find(widget)
  assert.notEqual(original.key,created.key)
  const edits=(await state()).commands
  await tap(first.key)
  await find(original.key)
  await tap(second.key)
  await find(created.key)
  assert.equal((await state()).commands,edits)
  await tap('event:surface:page:2')
  await tap('event:surface:add:slider')
  await page.waitForFunction(prefix=>JSON.parse(document.querySelector('#studio').dataset.state).hits.filter(h=>h.key.startsWith(prefix)).length===2,widget)
  await page.keyboard.press('Control+z')
  await single()
  assert.deepEqual(errors,[])
})

test('touch on a generated surface previews, cancels, commits once and undoes', {timeout:90000}, async t=>{
  const {page,state,find,tap,errors,capture}=await session(t,true)
  await tap('event:surface:page:0')
  await tap('event:surface:generate')
  const key='instrument:widget:'
  const {r}=await find(key,'0.250')
  await capture('surface')
  const initial=await state()
  const cdp=await page.context().newCDPSession(page)
  const send=(type,t)=>cdp.send('Input.dispatchTouchEvent',{type,touchPoints:t==null?[]:[{x:r.x+r.w*t,y:r.y+r.h*.6,id:3}]})
  await send('touchStart',.55)
  await send('touchMove',.8)
  await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key.startsWith(k)&&h.label.includes('Breathing speed')&&!h.label.includes('0.250')),key,{timeout:5000})
  assert.equal((await state()).commands,initial.commands)
  await send('touchCancel')
  await find(key,'0.250')
  assert.equal((await state()).commands,initial.commands)
  await send('touchStart',.3)
  await send('touchMove',.9)
  await send('touchEnd')
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).commands===n+1,initial.commands)
  await page.keyboard.press('Control+z')
  await find(key,'0.250')
  await tap('event:surface:page:2')
  await find('event:surface:add:slider')
  await capture('layout')
  assert.deepEqual(errors,[])
})

test('measure browser pointer to accepted K1 value and hold without committing', {timeout:90000},async t=>{
  const {page,state,find,errors}=await session(t,false)
  const {r}=await find(K1)
  const baseline=await state()
  const x=r.x+r.w/2
  await page.mouse.move(x,r.y+r.h-1)
  await page.mouse.down()
  try {
    await page.mouse.move(x,r.y+1,{steps:6})
    await find(K1,'Picked up')
    await page.evaluate(key=>{
      const el=document.querySelector('#studio')
      const read=()=> JSON.parse(el.dataset.state).hits.find(h=>h.key===key)?.label.match(/[0-9.]+ Hz/)?.[0]
      let prev=read(),start
      const result=window.probe={samples:[],frames:[],prev}
      window.addEventListener('pointermove',()=>{start=performance.now()},{capture:true})
      let last=performance.now()
      new MutationObserver(()=>{
        const now=performance.now()
        result.frames.push(now-last)
        last=now
        const current=read()
        if(start && current && current!==prev) {
          result.samples.push(now-start)
          start=0
        }
        prev=current
      }).observe(el,{attributes:true,attributeFilter:['data-state']})
    },K1)
    await page.waitForTimeout(180)
    for(let i=0;i<24;i++){
      await page.mouse.move(x,r.y+r.h*(.18+.62*((i*7)%23)/22))
      await page.waitForFunction(n=>window.probe.samples.length>n,i,{timeout:2500})
    }
    const {samples,frames}=await page.evaluate(()=>window.probe)
    const report=series=>{
      const sorted=series.slice().sort((a,b)=>a-b)
      return [series.length,...[.5,.95,.99].map(q=>Number(sorted[Math.ceil(q*sorted.length)-1].toFixed(2)))]
    }
    console.log('Chrome · count, p50 / p95 / p99 ms', {pointerToAccepted:report(samples),frameIntervals:report(frames.slice(1))})
    await page.waitForTimeout(2200)
    assert.equal((await state()).commands,baseline.commands)
  } finally { await page.mouse.up() }
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).commands===n+1,baseline.commands,{timeout:5000})
  assert.deepEqual(errors,[])
})

test('assignment shows the fixture, offers pad actions and unassigns in one edit', {timeout:90000}, async t => {
  const {page, state, find, tap, errors, capture} = await session(t, false)
  const knob='instrument:control:K3'
  const param='instrument:parameter:'
  const start = (await state()).commands
  const move = async (key,text) => {
    const {r} = await find(key,text)
    await page.mouse.move(r.x+r.w/2,r.y+r.h/2,{steps:4})
  }
  await move(param,'Breathing speed')
  await page.mouse.down()
  await move('instrument:control:P1')
  await capture('pad-preview')
  await page.mouse.up()
  await find('menu:event:surface:button:hold')
  await page.keyboard.press('Escape')
  await find(knob,'Unassigned')
  assert.equal((await state()).commands,start)
  await move(param,'Breathing speed')
  await page.mouse.down()
  await move(knob)
  assert.ok((await state()).drag?.startsWith(param))
  assert.equal((await state()).commands,start)
  await capture('assign-preview')
  await page.mouse.up()
  await find(knob,'Wash 01')
  assert.equal((await state()).commands,start+1)
  await tap(controls+'assign')
  await tap('menu:'+controls+'unbind')
  await find(knob,'Unassigned')
  assert.equal((await state()).commands,start+2)
  await page.keyboard.press('Control+z')
  await find(knob,'Wash 01')
  assert.deepEqual(errors,[])
})

test('touch Learn consumes a continuous control without playing it and can be cancelled', {timeout:90000}, async t=>{
  const {page,state,find,tap,errors}=await session(t,true)
  const before=(await state()).commands
  const arm=async()=>{
    await tap('instrument:parameter:','Breathing speed')
    await tap('menu:event:surface:learn:')
    await find('event:surface:cancel-learn')
  }
  await arm()
  await tap('event:surface:cancel-learn')
  assert.equal((await state()).commands,before)
  await arm()
  await tap('instrument:control:P1')
  await find('menu:event:surface:button:hold')
  await page.keyboard.press('Escape')
  await arm()
  assert.equal((await state()).commands,before)
  await tap('instrument:control:K4')
  await find('instrument:control:K4','0.250 Hz')
  assert.equal((await state()).commands,before+1)
  assert.equal((await state()).hits.some(h=>h.key==='event:surface:cancel-learn'),false)
  assert.deepEqual(errors,[])
})

test('switching virtual controllers isolates shared IDs and restores the saved bank', {timeout:90000}, async t => {
  const {tap,find,page,state,errors,capture}=await session(t,true)
  const op='event:surface:profile:'
  await tap(op+'pick')
  await capture('profiles')
  await tap('menu:'+op+'select:lpd8')
  await find(op+'pick','LPD8')
  await find(K1,'Unassigned')
  assert.equal((await state()).hits.filter(h=>h.key.startsWith('instrument:control:')).length,16)
  await tap(K1)
  await tap(controls+'assign')
  await tap('menu:'+controls+'assign:', 'Breathing speed')
  await find(K1,'Breathing speed')
  await tap(op+'pick')
  await tap('menu:'+op+'select:gamepad')
  await find('instrument:control:X','Unassigned')
  assert.equal((await state()).hits.some(h=>h.key===K1),false)
  await page.keyboard.press('Control+z')
  await find(K1,'Breathing speed')
  await tap(op+'pick')
  await tap('menu:'+op+'select:mpd218')
  await find(K1,'0.250 Hz')
  assert.deepEqual(errors,[])
})

test('profile copy, rename, export and undo use real project authoring', {timeout:90000}, async t => {
  const {tap,find,page,state,errors,capture}=await session(t,false)
  const op='event:surface:profile:'
  const manage=async action=>{
    await tap(op+'manage')
    await tap('menu:'+op+action)
  }
  const enter=async text=>{
    await page.locator('#typing').waitFor({state:'visible'})
    await page.locator('#typing').fill(text)
    await page.keyboard.press('Enter')
  }
  const initial=await state()
  await manage('copy')
  await enter('Stage desk')
  await find(op+'pick','Stage desk')
  await find(K1,'Unassigned')
  assert.equal((await state()).commands,initial.commands+1)
  await tap(K1)
  await manage('label')
  await enter('Pulse')
  await find(K1,'Pulse')
  await capture('custom-desk')
  const download=page.waitForEvent('download')
  await manage('export')
  const data=JSON.parse(fs.readFileSync(await (await download).path(),'utf8'))
  assert.equal(data.label,'Stage desk')
  assert.equal(data.controls[0].label,'Pulse')
  assert.equal(data.controls[0].id,'K1')
  assert.deepEqual(data.matches,[])
  await page.keyboard.press('Control+z')
  await find(K1,'K1')
  await page.keyboard.press('Control+z')
  await find(K1,'0.250 Hz')
  assert.deepEqual(errors,[])
})

test('import a mixed layout, change its address and match its declared name', {timeout:90000}, async t=>{
  const {tap,find,page,errors,capture}=await session(t,false)
  const op='event:surface:profile:'
  const act=async (menu,action,text)=>{
    await tap(op+menu)
    await tap('menu:'+op+action)
    const field=page.locator('#typing')
    await field.fill(text)
    await field.press('Enter')
    await field.waitFor({state:'hidden',timeout:5000})
  }
  const desk={version:1,id:'aux:1',label:'Side desk',extent:[4,2],matches:['Aux bus'],controls:[
    {id:'K1',label:'Drive',xy:[0,0],size:[2,2],channel:16,message:{absolute:38}},
    {id:'x:0',label:'Sweep',xy:[2,0],size:[1,2],message:'axis',axis:4},
    {id:'hit',label:'Tap',xy:[3,0],message:{note:13}}
  ]}
  await act('pick','import',JSON.stringify(desk))
  const {r:d}=await find(K1,'Drive')
  const {r:s}=await find('instrument:control:x:0','Sweep')
  assert.ok(d.w>1.9*s.w && d.h===s.h)
  await tap(K1)
  await act('manage','control',JSON.stringify({...desk.controls[0],label:'Brightness',message:{absolute:75}}))
  await find(K1,'Brightness')
  await tap('instrument:control:x:0')
  await tap(controls+'assign')
  await tap('menu:'+controls+'assign:', 'Breathing speed')
  await find('instrument:control:x:0','Breathing speed')
  await capture('mixed-layout')
  await tap(op+'pick')
  await tap('menu:'+op+'auto')
  await find(K1,'0.250 Hz')
  await act('pick','match','aux BUS')
  await find(K1,'Brightness')
  await find('instrument:control:x:0','Breathing speed')
  assert.deepEqual(errors,[])
})

test('parameter navigation follows the exposed binding from Inspector to Surface without another edit', {timeout:90000}, async t=>{
  const {state,find,tap,errors}=await session(t,false)
  await tap('event:surface:page:0')
  await tap('event:surface:generate')
  await find('instrument:widget:')
  const count=(await state()).commands
  await tap('instrument:parameter:','Breathing speed')
  const inspect=await find('menu:event:surface:inspect:')
  await tap(inspect.key)
  const token=inspect.key.slice('menu:event:surface:inspect:'.length)
  await tap('instrument:menu:'+token)
  await find('menu:instrument:reveal:','Show in Stack')
  const open=await find('menu:instrument:reveal:','Open on Surface')
  await tap(open.key)
  await find('event:surface:add:slider')
  assert.equal((await state()).commands,count)
  assert.deepEqual(errors,[])
})

test('Inspector exposes a default oscillator period in one click and one undo', {timeout:60000}, async t=>{
  const {page,state,find,tap,errors}=await session(t,false,true)
  const action='instrument:expose:Period'
  const button=await find(action,'frequency in Hz')
  const slider=await find('slider:prop:Period')
  assert.ok(button.r.x>=slider.r.x+slider.r.w)
  const before=await state()
  await tap(action)
  await find('slider:public:','Hz')
  await find('instrument:menu:','Manage exposed')
  assert.equal((await state()).commands,before.commands+1)
  await page.keyboard.press('Control+z')
  await find(action)
  assert.equal((await state()).hits.some(h=>h.key.startsWith('slider:public:')),false)
  assert.deepEqual(errors,[])
})

test('Note buttons preview a hold then toggle two authored values once per press', {timeout:90000}, async t=>{
  const {page,state,find,tap,errors,capture}=await session(t,false)
  const pad='instrument:control:P1'
  const field=page.locator('#typing')
  const setup=async(action)=>{
    await tap(controls+'assign')
    await tap('menu:'+controls+'assign:', 'Breathing speed')
    await find('menu:event:surface:button:hold')
    await capture('pad-actions')
    await tap('menu:event:surface:button:'+action)
  }
  const enter=async value=>{
    await field.fill(value,{timeout:4000})
    await field.press('Enter')
  }
  await tap(pad)
  await setup('hold')
  await enter('0.7')
  const {r}=await find(pad,'Hold')
  const before=(await state()).commands
  await page.mouse.move(r.x+r.w/2,r.y+r.h/2)
  await page.mouse.down()
  try {
    await find(K1,'0.700 Hz')
    await capture('pad-held')
    assert.equal((await state()).commands,before)
  } finally { await page.mouse.up() }
  await find(K1,'0.250 Hz')
  assert.equal((await state()).commands,before)
  await setup('a')
  await enter('0.2')
  await enter('0.8')
  await find(pad,'↔')
  const count=(await state()).commands
  for (const [i, value] of ['0.200','0.800','0.200'].entries()) {
    await tap(pad)
    await find(K1,value+' Hz')
    assert.equal((await state()).commands,count+i+1)
  }
  await page.keyboard.press('Control+z')
  await find(K1,'0.800 Hz')
  assert.deepEqual(errors,[])
})

test('touch adds paired decrement and increment controls, then cancels a held Note', {timeout:90000}, async t=>{
  const {page,state,find,tap,errors,capture}=await session(t,true)
  const param='instrument:parameter:'
  const widget='instrument:widget:'
  const action='menu:event:surface:button:'
  const enter=async value=>{
    const field=page.locator('#typing')
    await field.fill(value,{timeout:4000})
    await field.press('Enter')
  }
  await tap(param,'Breathing speed')
  await tap(action+'pair:')
  await enter('0.1')
  await tap('event:surface:page:0')
  await find(widget,'− 0.1')
  await capture('step-pair')
  await tap(widget,'− 0.1')
  await find(widget,'0.15')
  await tap(widget,'+ 0.1')
  await find(widget,'0.25')
  await tap('event:surface:page:1')
  await find(K1,'0.250 Hz')
  await tap(param,'Breathing speed')
  await tap('menu:event:surface:learn:')
  const pad='instrument:control:P1'
  await tap(pad)
  await tap(action+'hold')
  await enter('0.63')
  const {r}=await find(pad,'Hold')
  const count=(await state()).commands
  const cdp=await page.context().newCDPSession(page)
  await cdp.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x:r.x+r.w/2,y:r.y+r.h/2,id:3}]})
  await find(K1,'0.630 Hz')
  await cdp.send('Input.dispatchTouchEvent',{type:'touchCancel',touchPoints:[]})
  await find(K1,'0.250 Hz')
  assert.equal((await state()).commands,count)
  assert.deepEqual(errors,[])
})

test('exposed enum uses a chooser, edits the underlying option and undoes', {timeout:60000}, async t=>{
  const {page,find,tap,errors}=await session(t,false,true)
  await tap('instrument:expose:Type')
  const before=await find('instrument:value:')
  await tap('instrument:value:')
  const option=await find('menu:instrument:option:1:')
  await tap(option.key)
  // The previous value is still visible until the next published frame.
  const after=await find('instrument:value:',option.label)
  assert.notEqual(after.label,before.label)
  await page.keyboard.press('Control+z')
  await find('instrument:value:',before.label)
  assert.deepEqual(errors,[])
})

async function selectSlash(page,tap,query,command=query){
  await page.keyboard.type('/'+query)
  // The unfiltered slash menu also contains this command, at another position.
  const key='stagehand:slash:'+command
  await page.waitForFunction(key=>{
    const hits=JSON.parse(document.querySelector('#studio').dataset.state).hits
    const commands=hits.filter(h=>h.key.startsWith('stagehand:slash:'))
    return commands.length===1 && commands[0].key===key
  },key)
  await tap(key)
}

test('Stagehand opens an exposed driver through its typed parameter link', {timeout:120000}, async t=>{
  const {page,state,find,tap,errors}=await session(t,false,false,true)
  await tap('stagehand:prompt')
  const count=(await state()).commands
  await selectSlash(page,tap,'para','parameters')
  const link=await find('instrument:reveal:', 'Show in Stack')
  assert.deepEqual(JSON.parse(link.key.slice('instrument:reveal:'.length)),[{instance:'wash-a',parameter:'speed'},'stack'])
  await find('instrument:reveal:', 'Show in Inspector')
  if(process.env.STAGEHAND_SHOT) await page.screenshot({path:process.env.STAGEHAND_SHOT})
  await tap(link.key)
  await find('block:4')
  assert.equal((await state()).commands,count)
  assert.deepEqual(errors,[])
})

test('Stagehand inline slider edits a Surface target only in the draft', {timeout:120000},async t=>{
  const {page,state,tap,find,errors}=await session(t,false,false,true)
  const count=(await state()).commands
  await tap('stagehand:prompt')
  await selectSlash(page,tap,'parameters')
  const slider=()=>find('slider:stagehand:param:', 'Breathing speed')
  const before=await slider()
  const {x,y,w,h}=before.r
  await page.mouse.move(x+w*.3,y+h*.5)
  await page.mouse.down()
  await page.mouse.move(x+w*.8,y+h*.5,{steps:6})
  assert.equal((await state()).commands,count)
  assert(!(await state()).hits.some(a=>a.key==='stagehand:apply'))
  await page.mouse.up()
  await find('stagehand:apply')
  assert.notEqual((await slider()).label,before.label)
  await tap('stagehand:cancel')
  assert.equal((await state()).commands,count)
  await tap('stagehand:prompt')
  await selectSlash(page,tap,'parameters')
  assert.equal((await slider()).label,before.label)
  assert.deepEqual(errors,[])
})

test('Stagehand combines an inline edit and surface in one reversible proposal',{timeout:150000},async t=>{
  const {page,state,find,tap,errors}=await session(t,false,false,true)
  const count=(await state()).commands
  await tap('stagehand:prompt')
  await selectSlash(page,tap,'parameters')
  await tap('stagehand:adjust:', 'Increase Breathing speed')
  await find('stagehand:apply')
  assert.equal((await state()).commands,count)
  await tap('stagehand:generate-controls')
  await find('stagehand:adjust:', 'Decrease Breathing speed')
  await page.waitForFunction(()=>!JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:generate-controls'))
  if(process.env.STAGEHAND_SHOT) await page.screenshot({path:process.env.STAGEHAND_SHOT.replace('.png','-surface.png')})
  assert.equal((await state()).commands,count)
  await tap('stagehand:apply')
  await find('instrument:reveal:','Open on Surface')
  assert.equal((await state()).commands,count+1)
  await tap('stagehand:undo')
  await page.waitForFunction(()=>!JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key.startsWith('instrument:reveal:')&&h.label.includes('Open on Surface')))
  await tap('stagehand:redo')
  await tap('instrument:reveal:','Open on Surface')
  await find('event:surface:add:slider')
  assert.deepEqual(errors,[])
})

test('Stagehand batches 65 operations as a single preview and undo',{timeout:120000},async t=>{
  const {plan}=require('./cloud/stagehand.cjs')
  const {localPlanner}=require('../local-planner.cjs')
  const env={STAGEHAND_INVITE:'d'.repeat(32),STAGEHAND_MODEL:'mock-model',OPENAI_API_KEY:'mock-key',STAGEHAND_PROVIDER:'openai'}
  let calls=0,requests=0
  const planner=localPlanner(env,async(input,settings)=>{
    requests++
    assert.equal(input.invite,undefined)
    assert.equal(input.context.actionBatches,true)
    const answer=await plan(input,{...settings,fetchImpl:async(url,opts)=>{
      assert.equal(JSON.parse(opts.body).model,'mock-model')
      assert.equal(opts.headers.Authorization,'Bearer mock-key')
      const offset=calls++===0?0:64
      const actions=Array.from({length:offset===0?64:1},(_,i)=>({op:'tint',ids:['fixture-1'],color:'#ff00'+(offset+i).toString(16).padStart(2,'0')}))
      const text=JSON.stringify({actions,batch:{offset,total:65},reply:'One wash'})
      return {ok:true,json:async()=>({status:'completed',output:[{type:'message',content:[{type:'output_text',text}]}]})}
    }})
    assert.equal(answer.actions.length,65)
    return answer
  })
  const {page,state,find,tap,errors}=await session(t,false,false,true,planner)
  await page.evaluate(token=>sessionStorage.setItem('temple.invite',token),env.STAGEHAND_INVITE)
  await tap('stagehand:ai')
  await require('./accept-test-recording.cjs')(page)
  const count=(await state()).commands
  await tap('stagehand:prompt')
  await page.keyboard.type('Test a long wash')
  await tap('stagehand:send')
  await find('stagehand:apply')
  assert.equal((await state()).commands,count)
  assert.equal(calls,2)
  assert.equal(requests,1)
  await tap('stagehand:apply')
  await find('stagehand:copy-transcript')
  assert.equal((await state()).commands,count+1)
  await tap('stagehand:undo')
  await page.waitForFunction(()=>!JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:copy-transcript'))
  assert.deepEqual(errors,[])
})

test('Stagehand scrubs the offline block trace without editing',{timeout:120000},async t=>{
  const {page,state,find,tap,errors}=await session(t,false,false,true)
  const before=(await state()).commands
  await tap('stagehand:prompt')
  await selectSlash(page,tap,'trace')
  await find('stagehand:sample:4','1.000 s')
  await tap('stagehand:sample:4')
  await find('stagehand:sample:close')
  await find('stagehand:trace-target:','Show Value driver')
  if(process.env.STAGEHAND_SHOT)await page.screenshot({path:process.env.STAGEHAND_SHOT.replace('.png','-trace.png')})
  await tap('stagehand:trace-target:','Show Value driver')
  await find('block:2')
  assert.equal((await state()).commands,before)
  assert.deepEqual(errors,[])
})

test('Stagehand investigates a long interval then zooms in before answering',{timeout:120000},async t=>{
  const {plan}=require('./cloud/stagehand.cjs')
  const {localPlanner}=require('../local-planner.cjs')
  const env={STAGEHAND_INVITE:'e'.repeat(32),OPENAI_API_KEY:'mock-key',STAGEHAND_PROVIDER:'openai'}
  const observations=[]
  const planner=localPlanner(env,async(input,settings)=>{
    const data=input.context.animation
    observations.push(data)
    const actions=observations.length===1?[{op:'inspectAnimation',start:0,duration:60,count:17}]:
       observations.length===2?[{op:'inspectAnimation',start:41.5,duration:0.04,count:9}]:[]
    const text=JSON.stringify({actions,reply:'Checked the transition'})
    return plan(input,{...settings,fetchImpl:async()=>({ok:true,json:async()=>({status:'completed',output:[{type:'message',content:[{type:'output_text',text}]}]})})})
  })
  const {page,state,find,tap,errors}=await session(t,false,false,true,planner)
  await page.evaluate(token=>sessionStorage.setItem('temple.invite',token),env.STAGEHAND_INVITE)
  await tap('stagehand:ai')
  await require('./accept-test-recording.cjs')(page)
  const before=(await state()).commands
  await tap('stagehand:prompt')
  await page.keyboard.type('Where is the fastest transition?')
  await tap('stagehand:send')
  await find('stagehand:copy-transcript')
  assert.deepEqual(observations.map(o=>o.remaining),[2,1,0])
  const [overview,detail]=observations[2].measurements
  assert.equal(overview.time.length,17)
  assert.ok(Math.abs(overview.time.at(-1)-60)<1e-6)
  assert.ok(Math.abs(detail.time[0]-41.5)<1e-6)
  assert.ok(Math.abs(detail.time.at(-1)-41.54)<1e-6)
  assert.equal(detail.block.length>0,true)
  assert.equal((await state()).commands,before)
  assert.deepEqual(errors,[])
})

test('Stagehand compares a timed draft across views without edits',{timeout:120000},async t=>{
 const {page,state,find,tap,errors}=await session(t,false,false,true)
 const before=(await state()).commands
 await tap('stagehand:example:1')
 await tap('stagehand:slash:compare')
 for(const key of ['camera','front','side','top','emitters'])await tap('stagehand:compare:'+key)
 if(process.env.STAGEHAND_SHOT)await page.screenshot({path:process.env.STAGEHAND_SHOT.replace('.png','-compare.png')})
 await tap('stagehand:compare:close')
 await find('stagehand:apply')
 assert.equal((await state()).commands,before)
 assert.deepEqual(errors,[])
})

test('Stagehand renders and scrubs isolated fixture and layer previews',{timeout:120000},async t=>{
 const {page,state,find,tap,errors}=await session(t,false,false,'render')
 const before=(await state()).commands
 await tap('stagehand:prompt')
 await selectSlash(page,tap,'sample')
 await tap('stagehand:render:camera')
 await find('stagehand:render:96')
 await tap('stagehand:render:top')
 await tap('stagehand:render:320')
 await tap('stagehand:sample:4')
 const top=await find('stagehand:render:camera')
 const bottom=await find('stagehand:render:96')
 await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,(await state()).frame)
 const screenshot=await page.screenshot({path:process.env.STAGEHAND_SHOT?.replace('.png','-frame.png')})
 const contrast=await page.evaluate(async({png,left,y})=>{
   const img=await createImageBitmap(new Blob([Uint8Array.from(atob(png),s=>s.charCodeAt(0))],{type:'image/png'}))
   const canvas=document.createElement('canvas')
   canvas.width=img.width;canvas.height=img.height
   const ctx=canvas.getContext('2d')
   ctx.drawImage(img,0,0)
   const rgb=x=>[...ctx.getImageData(x,y,5,5).data].filter((_,i)=>i%4!==3)
   return Math.max(...rgb(left+176).map((v,i)=>Math.abs(v-rgb(left+533)[i])))
 },{png:screenshot.toString('base64'),left:top.r.x,y:Math.round((top.r.y+top.r.h+bottom.r.y)/2)})
 assert.ok(contrast>12,'fixture and layer renders must show different light at the beam center, got '+contrast)
 await find('stagehand:render:off')
 if(process.env.STAGEHAND_SHOT)await page.screenshot({path:process.env.STAGEHAND_SHOT.replace('.png','-frame.png')})
 await tap('stagehand:render:off')
 await find('stagehand:render:camera')
 assert.equal((await state()).commands,before)
 assert.deepEqual(errors,[])
})
test('Stagehand exposes a typed enum and pins an inline control before Apply',{timeout:120000},async t=>{
 const {page,state,find,tap,errors}=await session(t,false,true,true)
 const before=(await state()).commands
 await tap('stagehand:prompt')
 await selectSlash(page,tap,'expose')
 await find('stagehand:apply')
 await tap('stagehand:pin:')
 await find('stagehand:pin:','Unpin')
 const option=await find('stagehand:typed:','Continuous')
 await tap(option.key)
 await page.waitForFunction(key=>!JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key===key),option.key)
 await find('stagehand:typed:','Continuous')
 await find('stagehand:apply')
 if(process.env.STAGEHAND_SHOT)await page.screenshot({path:process.env.STAGEHAND_SHOT.replace('.png','-choices.png')})
 assert.equal((await state()).commands,before)
 await tap('stagehand:apply')
 await find('stagehand:copy-transcript')
 assert.equal((await state()).commands,before+1)
 await tap('stagehand:undo')
 assert.deepEqual(errors,[])
})
