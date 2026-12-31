// Exercise the actual extension menu while the non-modal invite editor is open.
// The issuer is intercepted. No credentials or invites leave the test context.
const assert=require('node:assert/strict')
module.exports=async function inviteLifecycle(page,base){
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const tap=async key=>{
    const hit=await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key===k),key)
    const {x,y,w,h}=(await hit.jsonValue()).r
    await page.mouse.click(x+w/2,y+h/2)
    const {frame}=await state()
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
  }
  const toggle=async id=>{
    await tap('display')
    await tap('menu:extensions')
    await tap('menu:extensions:schema.'+id)
  }
  await page.goto(base+'?workspace=build&inspect=motion')
  const form=page.locator('#aiInvite')
  await tap('stagehand:ai')
  await tap('stagehand:controls')
  await tap('menu:cloud:invite')
  await form.waitFor()
  await form.locator('[name=code]').fill('disposable-test')
  const code=await form.locator('[name=code]').elementHandle()
  await toggle('sharing')
  assert.equal(await form.count(),0,'Share disabled but its invite panel is still mounted')
  assert(await code.evaluate(el=>el.value===''))
  assert(!(await state()).hits.some(h=>h.key==='cloud:invite'))
  await toggle('sharing')
  await tap('stagehand:controls')
  await tap('menu:cloud:invite')
  assert.equal(await form.locator('[name=code]').inputValue(),'')
  // Keep the response pending until after the form closes. A server can
  // finish an already accepted request even when the client aborts it.
  await page.evaluate(()=>{
    const original=window.fetch
    window.fetch=(url,options)=>{
      if(url!=='/api/invites')return original(url,options)
      window.issuerSignal=options.signal
      return new Promise(resolve=>{
        window.finishInvite=()=>resolve(Response.json({invite:'x'.repeat(32)}))
      })
    }
  })
  const link=await form.locator('[name=link]').elementHandle()
  await form.locator('[name=code]').fill('disposable-test')
  await form.locator('[type=submit]').click()
  await page.waitForFunction(()=>window.issuerSignal && !window.issuerSignal.aborted)
  await toggle('stagehand')
  assert.equal(await form.count(),0)
  assert(await page.evaluate(()=>window.issuerSignal.aborted))
  await page.evaluate(()=>window.finishInvite())
  assert(await link.evaluate(el=>el.value==='' && el.hidden))
  assert(!(await state()).hits.some(h=>h.key==='stagehand:prompt'))
  assert((await state()).hits.some(h=>h.key==='open:Share'))
}
