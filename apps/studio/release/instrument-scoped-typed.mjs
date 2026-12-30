// Run by the Rust Studio test. Secrets arrive on stdin only.
import assert from 'node:assert/strict'
import {phone} from './instrument-scoped-browser.mjs'
import {instrument} from '../../../examples/instrument/sdk.mjs'
const bytes=[]
for await (const b of process.stdin)bytes.push(b)
const {url,origin,tokens,kind}=JSON.parse(Buffer.concat(bytes))
assert.equal(new URL(url).hostname,'127.0.0.1')
const transport=(u,opts)=>{
  assert.equal(u.href,url+'/api/remote/instruments')
  return fetch(u,{...opts,headers:{...opts.headers,Origin:origin}})
}
const [a,b]=tokens.map(token=>instrument(url,token,transport))
const sample={float:0.61,integer:9,enum:2,bool:true,color:'#478ADC80',vector:[1,2,3],string:'0.51',json:['fire']}[kind]
const state=async c=>{
  const s=await c.refresh()
  assert.equal(s.parameters.length,1)
  const d=s.parameters[0]
  assert.equal(d.kind,kind)
  assert.equal(d.writable,true)
  assert.equal('fixture' in d,false)
  return {...d,revision:s.revision}
}
try {
  const before=await state(a)
  const target=before.reference
  const base=before.typed_value
  assert.notDeepEqual(sample,base)
  assert.deepEqual(base,before.typed_default)
  const down=async(action,component=null)=>a.press(target,{component,action})
  const button=async(action,component)=>{
    const data=await down(action,component)
    const end=await a.release()
    assert.equal(data.revision,end.revision)
    return (await state(b)).typed_value
  }
  const forbidden={...target,parameter:'unassigned'}
  await assert.rejects(a.press(forbidden,{action:'reset'}))
  const active=await down({hold:{value:sample}})
  assert.equal(active.revision,before.revision)
  const observer=await state(b)
  assert.deepEqual(observer.typed_value,sample)
  assert.deepEqual(observer.typed_authored,base)
  assert.equal(observer.active,true)
  await assert.rejects(b.setTyped(target,sample),e=>e.status===409)
  await a.cancel()
  assert.deepEqual((await state(b)).typed_value,base)
  await a.setTyped(target,sample)
  assert.deepEqual((await state(b)).typed_value,sample)
  assert.deepEqual(await button({toggle:{a:sample,b:base}}),base)
  assert.deepEqual(await button({set:{value:sample}}),sample)
  assert.deepEqual(await button('reset'),base)
  if(kind==='bool'||kind==='enum')assert.equal(await button('cycle'),kind==='bool'?true:1)
  if(kind==='integer'||kind==='float'){
    await a.setTyped(target,sample)
    const delta=kind==='integer'?1:0.1
    assert.ok(Math.abs(await button({step:{delta}})-(sample+delta))<1e-6)
    assert.ok(Math.abs(await button({step:{delta:-delta}})-sample)<1e-6)
  }
  if(kind==='color')assert.equal(await button({step:{delta:-0.5}},3),'#FFFFFF80')
  if(kind==='vector')assert.deepEqual(await button({set:{value:0.55}},1),[0,0.55,0])
  await a.reset(target)
  assert.deepEqual((await state(b)).typed_value,base)
  if(process.env.STUDIO_TOUCH_GRANT==='1')await browserChecks(base)
  console.log(kind,'scoped SDK, second-client feedback and reset OK')
}finally{a.disconnect();b.disconnect()}

async function browserChecks(base){
  await phone({origin,url,tokens},async({page,context,status})=>{
    await page.setViewportSize({width:360,height:540})
    assert.equal(await page.textContent('#kind'),kind)
    const fill=async(id,v)=>{
      if(kind==='vector'){
        for(const [i,x] of v.entries())await page.fill(id+'-'+i,String(x))
      }else if(['enum','bool'].includes(kind))await page.selectOption(id,String(Number(v)))
      else await page.fill(id,kind==='json'?JSON.stringify(v):String(v))
    }
    const changed=async (expected,active=false)=>{
      for(let attempt=0;attempt<40;attempt++){
        const d=await state(b)
        const equal=kind==='float'?Math.abs(d.typed_value-expected)<1e-12:JSON.stringify(d.typed_value)===JSON.stringify(expected)
        if(equal&&d.active===active)return
        await new Promise(resolve=>setTimeout(resolve,40))
      }
      throw Error(kind+' expected value not observed, '+await page.textContent('#status'))
    }
    await fill('#value',sample)
    await page.tap('#apply')
    await changed(sample)
    await page.tap('#reset')
    await changed(base)
    await page.selectOption('#action','hold')
    await fill('#arg0',sample)
    const hold=page.locator('#hold')
    await hold.scrollIntoViewIfNeeded()
    const r=await hold.boundingBox()
    assert.ok(r.y+r.height<=540&&r.height>=44,kind+' hold target')
    assert.equal(await page.evaluate(()=>document.documentElement.scrollHeight<=innerHeight),true,kind+' should fit on a short phone')
    const cdp=await context.newCDPSession(page)
    const start=()=>cdp.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{x:r.x+r.width/2,y:r.y+r.height/2,id:7}]})
    await start()
    await changed(sample,true)
    if(kind==='color'){
      await new Promise(resolve=>setTimeout(resolve,2250))
      await changed(sample,true)
    }
    await page.waitForFunction(()=>document.querySelector('#restore').textContent.startsWith('Release to'))
    if(process.env.STUDIO_EVIDENCE&&['color','enum','vector'].includes(kind))
      await page.screenshot({path:process.env.STUDIO_EVIDENCE+'/grant-'+kind+'.png',fullPage:true})
    await cdp.send('Input.dispatchTouchEvent',{type:'touchCancel',touchPoints:[]})
    await changed(base)
    await status('Connected')
    if(kind==='vector'){
      await page.selectOption('#axis','1')
      await page.selectOption('#action','step')
      await page.tap('#plus')
      await changed([0,0.1,0])
      await page.tap('#minus')
      await changed([0,0,0])
    }
    if(kind==='string'){
      await page.fill('#value','0.74')
      const second=await state(b)
      await b.setTyped(second.reference,'0.81')
      await status('Value changed elsewhere')
      assert.equal(await page.inputValue('#value'),'0.74')
      assert.equal(await page.isDisabled('#apply'),true)
      await page.tap('#revert')
      assert.equal(await page.inputValue('#value'),'0.81')
    }
    if(kind==='bool'){
      await page.selectOption('#action','cycle')
      await page.tap('#cycle')
      await changed(true)
    }
    if(kind==='float'){
      await page.selectOption('#action','toggle')
      await page.fill('#arg0','0.9')
      await page.fill('#arg1','0.3')
      for(const x of [0.9,0.3,0.9,0.3]){
        await page.tap('#toggle')
        await changed(x)
      }
    }
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true)
    await page.tap('#leave')
    assert.equal(await page.evaluate(()=>localStorage.length+sessionStorage.length),0)
  })
}
