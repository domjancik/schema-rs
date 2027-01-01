// Panel design review. Use a disposable local preview and simulated touch.
const assert = require('node:assert/strict')
const {mkdirSync} = require('node:fs')
const {join} = require('node:path')
const {chromium} = require('playwright-core')
const serve = require('../serve.cjs')
const ready = require('./browser-port.cjs')
const folder=process.argv[2]
assert(folder && process.env.STUDIO_TEST_SITE)
mkdirSync(folder,{recursive:true})
async function exercise(browser, base, mobile) {
  const context=await browser.newContext({serviceWorkers:'block',hasTouch:mobile,isMobile:mobile,
    viewport: mobile?{width:390,height:844}:{width:1550,height:960}})
  try {
    const page=await context.newPage()
    const errors=[]
    page.on('pageerror',e=>errors.push(String(e)))
    await page.goto(base+'?workspace=temple&inspect=motion')
    const read=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
    const settle=async(n=2)=>page.waitForFunction(t=>JSON.parse(document.querySelector('#studio').dataset.state).frame>t,(await read()).frame+n)
    await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').tick>6)
    const hit=async key=>{
      const target=(await read()).hits.find(h=>h.key===key)
      assert(target,'Missing '+key)
      return target.r
    }
    const tap=async key=>{
      const {x,y,w,h}=await hit(key)
      if(mobile)await page.touchscreen.tap(x+w/2,y+h/2)
      else await page.mouse.click(x+w/2,y+h/2)
      await settle()
    }
    const capture=async name=>{
      await page.waitForTimeout(330)
      const {x,y,w,h}=name==='access' ? await hit('stagehand:cancel') : await hit('stagehand:prompt')
      const viewport=page.viewportSize()
      const clip=mobile?undefined:{x:Math.max(0,x-22),y:45,width:viewport.width-Math.max(0,x-22),height:viewport.height-45}
      await page.screenshot({path:join(folder,(mobile?'phone-':'desk-')+name+'.png'),clip})
      console.log(name,{x,y,w,h})
    }
    if(mobile) await tap('phoneassistant')
    await capture('start')
    const initialPrompt=await hit('stagehand:prompt')
    assert(initialPrompt.h>=40,'Empty composer clips send')
    const below=async keys=>{
      const prompt=await hit('stagehand:prompt')
      for (const key of keys) {
        const control=await hit('stagehand:'+key)
        assert(control.y>=prompt.y+prompt.h+5,key+' belongs below the composer')
      }
    }
    await below(['local','ai','all','selected'])
    const label=async key=>(await read()).hits.find(h=>h.key==='stagehand:'+key).label
    assert.equal(await label('all'),'Entire scene')
    assert.equal(await label('selected'),'Selected only')
    await tap('stagehand:selected')
    await capture('selected')
    await tap('stagehand:all')
    const mode = await hit('stagehand:local')
    assert.equal(mode.y,initialPrompt.y+initialPrompt.h+5)
    assert.equal((await hit('stagehand:ai')).y,mode.y)
    if(!mobile)assert((await hit('stagehand:all')).y>mode.y+mode.h)
    const beforeSwitch=(await read()).commands
    await tap('stagehand:ai')
    await capture('ai')
    if(mobile){
      const chip=await hit('stagehand:context:selection')
      assert(chip.h>=44 && chip.w>=44)
      await tap('stagehand:context:selection')
      assert(!(await read()).hits.some(h=>h.key==='stagehand:context:selection'))
      await tap('stagehand:context:reset')
      await hit('stagehand:context:selection')
      assert.equal((await read()).commands,beforeSwitch)
    }
    assert.deepEqual(await hit('stagehand:local'),mode)
    await tap('stagehand:local')
    assert.equal((await read()).commands,beforeSwitch)
    if(mobile) {
      const access=await hit('stagehand:controls')
      assert(access.y+access.h<=initialPrompt.y,'Settings should be in the header')
      for(const key of ['prompt','ai','local','selected','all']){
        const r=await hit('stagehand:'+key)
        assert(r.h>=44 && r.w>=44,key+' has a small phone target')
      }
      assert(!(await read()).hits.some(h=>h.key==='cloud:invite'||h.key==='stagehand:lighting'))
      await tap('stagehand:controls')
      await capture('controls')
      await tap('menu:stagehand:local')
      await tap('stagehand:prompt')
      const editor=page.locator('textarea#typing')
      await editor.fill('First line')
      await editor.press('Enter')
      await editor.pressSequentially('Second line')
      await settle()
      assert.equal(await editor.inputValue(),'First line\nSecond line')
      assert((await hit('stagehand:prompt')).h>initialPrompt.h)
      await page.setViewportSize({width:390,height:480})
      await settle()
      const send=await hit('stagehand:send')
      assert(send.h>=44 && send.y+send.h<=480,'Send must remain above the keyboard')
      const box=await editor.boundingBox()
      assert(box && box.x+box.width<=send.x+1 && box.y+box.height<=480)
      assert.equal(await editor.inputValue(),'First line\nSecond line')
      await capture('keyboard')
      await editor.fill('')
      await editor.press('Escape')
      await page.setViewportSize({width:390,height:844})
      await settle()
      assert.equal((await read()).commands,beforeSwitch)
    } else {
      assert.equal(await label('lighting'),'Lighting · On · Color and animation')
      assert.equal(await label('lights'),'Lights · Off · Fixture setup and placement')
      await tap('stagehand:lighting')
      await tap('stagehand:selected')
      await tap('stagehand:all')
      assert.equal(await label('lighting'),'Lighting · Off · Color and animation')
      await tap('stagehand:lighting')
      await below(['undo','redo','lighting','emitters','lights','scene','local','ai','all','selected'])
    }
    const initial=(await read()).commands
    await tap('stagehand:example:1')
    await capture('review')
    assert(await page.locator('#typing').isHidden(),'Closing the keyboard must clear the editor overlay')
    await below(['local','ai','all','selected'])
    const reviewPrompt=await hit('stagehand:prompt')
    const summary=await hit('stagehand:details')
    const apply=await hit('stagehand:apply')
    assert(apply.y>=summary.y+summary.h && apply.y-summary.y<160,'Actions must follow the proposed changes')
    for(const key of ['original','cancel','apply']){
      const action=await hit('stagehand:'+key)
      assert(action.y===apply.y && action.y+action.h<reviewPrompt.y)
    }
    await tap('stagehand:details')
    await capture('changes')
    const details=await hit('stagehand:details')
    const expanded=await hit('stagehand:apply')
    assert(details.y+details.h+48<expanded.y,'Show the first change when opening the list')
    assert(expanded.y+expanded.h<reviewPrompt.y)
    if(mobile) {
      const latest=await hit('stagehand:latest')
      assert(latest.y>=reviewPrompt.y && latest.y+latest.h<=reviewPrompt.y+reviewPrompt.h)
      await tap('stagehand:latest')
      await settle()
      assert(!(await read()).hits.some(h=>h.key==='stagehand:latest'))
    }
    assert.deepEqual(await hit('stagehand:apply'),expanded)
    assert.deepEqual(await hit('stagehand:prompt'),reviewPrompt)
    await tap('stagehand:original')
    await capture('original')
    assert.deepEqual(await hit('stagehand:apply'),expanded)
    assert.equal((await hit('stagehand:preview')).y,expanded.y)
    await tap('stagehand:preview')
    assert.equal((await read()).commands,initial)
    await tap('stagehand:apply')
    assert.equal((await read()).commands,initial+1)
    await capture('applied')
    assert.deepEqual(await hit('stagehand:prompt'),initialPrompt)
    if (!mobile){
      await tap('stagehand:prompt')
      await page.keyboard.type('Make all lights pulse amber')
      await settle()
      await tap('stagehand:send')
      await capture('followup')
      await tap('stagehand:cancel')
      assert.equal((await read()).commands,initial+1)
      await tap('stagehand:example:4')
      await capture('access')
      await tap('stagehand:once')
      await tap('stagehand:cancel')
      assert.equal((await read()).commands,initial+1)
    }
    if(mobile){
      // Exercise the deployed pre-send gate with only a simulated endpoint.
      let requests=0
      await page.route('**/api/stagehand',async route=>{
        requests++
        assert(route.request().headers()['x-stagehand-recording'])
        const body=route.request().postDataJSON()
        const actions=[
          {op:'studio',command:'dimming.master',value:.7},
          {op:'studio',command:'control.group',ids:body.context.lightingTargets.slice(0,2),name:'Front',value:.6}
        ]
        await route.fulfill({json:{actions,reply:'Review brightness'}})
      })
      await page.evaluate(()=>{
        document.querySelector('script[src="./sharing.js"]').dataset.recording='30'
        sessionStorage.setItem('temple.invite','test'.repeat(8))
      })
      await tap('stagehand:ai')
      await tap('stagehand:prompt')
      await page.locator('textarea#typing').fill('Set master brightness and give the first two lights a group control')
      await settle()
      await tap('stagehand:send')
      const dialog=page.getByRole('dialog',{name:'Hosted Stagehand records chats'})
      await dialog.waitFor({timeout:10000})
      assert.equal(requests,0)
      await dialog.getByRole('button',{name:'Cancel'}).click()
      await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:send'))
      assert.equal(requests,0)
      await tap('stagehand:send')
      await dialog.getByRole('button',{name:'Continue and send'}).click()
      await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:prompt'))
      assert.equal(requests,1)
      await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:card:1'))
      await capture('deck')
      for(const h of (await read()).hits.filter(h=>/^stagehand:(card|deck):/.test(h.key))){
        assert(h.r.w>=44 && h.r.h>=44,h.key+' needs a full touch target')
      }
      await hit('slider:stagehand:group')
      await tap('stagehand:card:0')
      await hit('slider:stagehand:master')
      await tap('stagehand:cancel')
      assert.equal((await read()).commands,initial+1)
    }
    assert.deepEqual(errors,[])
  } finally {await context.close()}
}
async function main(){
  const server=serve(0,process.env.STUDIO_TEST_SITE)
  await ready(server)
  const base='http://127.0.0.1:'+server.address().port+'/'
  const browser=await chromium.launch(require('./chrome.cjs'))
  try {for (const mobile of [false,true]) await exercise(browser,base,mobile)}
  finally {await browser.close();server.close()}
}
main().catch(e=>{console.error(e);process.exit(1)})
