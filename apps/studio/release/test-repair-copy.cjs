// Only the provider and clipboard are simulated. Never access the system clipboard.
const assert=require('node:assert/strict')
module.exports=async function repairAndCopy(page,base){
 const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
 const tap=async key=>{
  const hit=await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>h.key===k),key)
  const {x,y,w,h}=(await hit.jsonValue()).r
  await page.mouse.click(x+w/2,y+h/2)
  const {frame}=await state()
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
 }
 await page.addInitScript(()=>{
  sessionStorage.setItem('temple.invite','d'.repeat(32))
  document.execCommand=command=>{
   if(command!=='copy')return false
   window.copied=document.activeElement.value
   return true
  }
 })
 const calls=[]
 const secret='e'.repeat(32)
 await page.route('**/api/stagehand',async route=>{
  const {prompt,context,history}=route.request().postDataJSON()
  calls.push({prompt,permissions:context.permissions,history})
  await route.fulfill({json:{actions:[{op:'tint',ids:'all',color:calls.length===1?'blue':'#3366ff'}],
   reply:calls.length===1?'Rejected response':'Blue wash #edit='+secret}})
 })
 await page.goto(base+'?workspace=build&inspect=motion')
 await tap('stagehand:ai')
 await require('./accept-test-recording.cjs')(page)
 const before=await state()
 await tap('stagehand:prompt')
 await page.keyboard.type('Blue wash #invite='+secret)
 await page.keyboard.press('Enter')
 await tap('stagehand:apply')
 assert.equal(calls.length,2)
 assert.equal((await state()).commands,before.commands+1)
 assert.deepEqual(calls[0].permissions,calls[1].permissions)
 assert.deepEqual(calls[1].history,[])
 assert.ok(!JSON.stringify(calls).includes(secret))
 assert.match(calls[1].prompt,/Choose a hex color/)
 await tap('stagehand:copy-transcript')
 const copied=await page.evaluate(()=>window.copied)
 assert.ok(copied.includes('#invite=[hidden]')&&copied.includes('#edit=[hidden]'))
 assert.ok(!copied.includes(secret))
 assert.doesNotMatch(copied,/Rejected response|Choose a hex color/)
 assert.equal(copied.match(/## You/g)?.length,1)
 assert.equal((await state()).commands,before.commands+1)
}
