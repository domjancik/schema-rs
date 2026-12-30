// Studio creates the real grants and passes secrets only through stdin.
import assert from 'node:assert/strict'
import {phone} from './instrument-scoped-browser.mjs'
import {instrument} from '../../../examples/instrument/sdk.mjs'
const bytes=[]
for await(const b of process.stdin)bytes.push(b)
const {url,origin,tokens,surface}=JSON.parse(Buffer.concat(bytes))
assert.equal(new URL(url).hostname,'127.0.0.1')
const transport=(u,opts)=>{
  assert.equal(u.href,url+'/api/remote/instruments')
  return fetch(u,{...opts,headers:{...opts.headers,Origin:origin}})
}
const [a,b]=tokens.map(t=>instrument(url,t,transport))
const param=(s,name='level')=>s.parameters.find(d=>d.reference.parameter===name)
async function compact(page,mode){
  for(const [width,height] of [[320,480],[680,320],[360,540]]){
    await page.setViewportSize({width,height})
    await page.evaluate(()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done))))
    const sizes=await page.evaluate(()=>{
      const rect=selector=>document.querySelector(selector).getBoundingClientRect()
      return {
        width:document.documentElement.scrollWidth,
        height:document.documentElement.scrollHeight,
        top:rect('header').bottom,
        bank:rect('#bank').height,
        bankWidth:document.querySelector('#bank').scrollWidth,
        player:rect('#surface').height,
        cells:[...document.querySelectorAll('#surface button')].map(b=>b.getBoundingClientRect().height),
        buttons:rect('#buttons').bottom,
      }
    })
    assert.ok(sizes.width<=width&&sizes.top<=45,JSON.stringify(sizes))
    if(mode==='surface'){
      assert.ok(sizes.cells.every(h=>h>=44))
      assert.ok(sizes.player>=height-sizes.top-1&&sizes.height<=height+1,JSON.stringify(sizes))
    }else{
      assert.ok(sizes.bank<=44&&sizes.bankWidth<=width&&sizes.buttons<=height,JSON.stringify(sizes))
    }
    if(process.env.STUDIO_EVIDENCE&&width===680)await page.screenshot({path:process.env.STUDIO_EVIDENCE+'/landscape-'+mode+'.png'})
    if(process.env.STUDIO_EVIDENCE&&width===360)await page.screenshot({path:process.env.STUDIO_EVIDENCE+'/compact-'+mode+'.png'})
  }
}
try{
  const sa=await a.refresh(), sb=await b.refresh()
  assert.equal(sa.scope,'surface')
  assert.deepEqual(sa.surface,surface)
  assert.equal(sb.scope,'instrument')
  assert.equal(sb.instance,'wash-b')
  assert.ok(!sb.surface)
  for(const [s,id] of [[sa,'wash-a'],[sb,'wash-b']]){
    assert.equal(s.parameters.length,2)
    assert.ok(s.parameters.every(d=>d.reference.instance===id))
  }
  const [slider,row,xy]=surface.root.children
  const [hold,reset]=row.children
  await assert.rejects(a.setTyped(param(sa).reference,0.25))
  await assert.rejects(b.setTyped(param(sa).reference,0.25))
  await a.refresh()
  await b.refresh()
  assert.equal(param(await a.pressWidget(hold.id)).typed_value,0.4)
  b.begin(param(sb).reference)
  await b.update(0.55)
  await b.cancel()
  assert.equal(param(await a.release()).typed_value,param(sa).typed_value)
  a.beginWidget(xy.id)
  await a.updateWidget([0.75,0.33])
  await a.cancel()
  assert.equal((await a.refresh()).revision,sa.revision)
  a.beginWidget(xy.id)
  await a.updateWidget([0.6,0.2])
  await a.endWidget([0.5,0.32])
  const after=await a.refresh()
  assert.equal(after.revision,sa.revision+1)
  assert.equal(param(after).typed_value,0.32)
  assert.notEqual(param(after,'speed').typed_value,param(sa,'speed').typed_value)
  if(process.env.STUDIO_TOUCH_GRANT==='1'){
    await phone({url,origin,tokens},async({page,context,status})=>{
      assert.equal(await page.locator('#surface button').count(),4)
      assert.ok(await page.isHidden('#controls')&&await page.isHidden('#detail'))
      await compact(page,'surface')
      const cdp=await context.newCDPSession(page)
      async function touch(type,w,x=0.5,y=0.5){
        const r=await page.locator('[data-widget="'+w.id+'"]').boundingBox()
        await cdp.send('Input.dispatchTouchEvent',{type:'touch'+type,touchPoints:['End','Cancel'].includes(type)?[]:[{x:r.x+r.width*x,y:r.y+r.height*y,id:7}]})
      }
      async function observe(value,active){
        for(let i=0;i<45;i++){
          const d=param(await a.refresh())
          if(Math.abs(d.typed_value-value)<0.012&&d.active===active)return
          await page.waitForTimeout(45)
        }
        throw Error('Missing widget feedback for '+value+' '+await page.textContent('#status'))
      }
      await touch('Start',hold)
      await observe(0.4,true)
      await touch('Cancel',hold)
      await observe(0.32,false)
      await status('Connected')
      await touch('Start',slider,0.35)
      await touch('Move',slider,0.72)
      await observe(0.72,true)
      await touch('End',slider)
      await observe(0.72,false)
      await status('Connected')
      await page.locator('[data-kind="Slider"]').press('Shift+ArrowLeft')
      await observe(0.62,false)
      await status('Connected')
      await touch('Start',xy,0.37,0.23)
      await observe(0.77,true)
      await touch('End',xy)
      await observe(0.77,false)
      await status('Connected')
      if(process.env.STUDIO_EVIDENCE)await page.screenshot({path:process.env.STUDIO_EVIDENCE+'/grant-surface.png',fullPage:true})
      await touch('Start',reset)
      await touch('End',reset)
      await observe(param(sa).typed_default,false)
      assert.equal(await page.evaluate(()=>localStorage.length+sessionStorage.length),0)
    })
    await phone({url,origin,tokens:[tokens[1]]},async({page})=>{
      assert.equal(await page.textContent('#instance'),'wash-b')
      assert.equal(await page.locator('#bank button').count(),2)
      await page.locator('#bank button').filter({hasText:param(sb).label}).tap()
      await compact(page,'instrument')
      await page.fill('#value','0.62')
      await page.tap('#apply')
      await page.waitForFunction(()=>document.querySelector('#accepted').textContent.startsWith('0.620'))
      if(process.env.STUDIO_EVIDENCE)await page.screenshot({path:process.env.STUDIO_EVIDENCE+'/grant-instrument.png',fullPage:true})
    })
  }else{
    await b.refresh()
    await b.setTyped(param(sb).reference,0.62)
  }
  assert.equal(param(await b.refresh()).typed_value,0.62)
  assert.equal(param(await b.refresh(),'speed').typed_value,param(sb,'speed').typed_value)
}finally{a.disconnect();b.disconnect()}
