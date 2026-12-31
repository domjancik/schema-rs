// Run in a fresh browser context. File transfers stay in memory.
const assert=require('node:assert/strict')
module.exports=async function transfer(page,base){
  const read=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const wait=async n=>page.waitForFunction(n=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').frame>n+2,n)
  async function press(pattern){
    const h=await page.waitForFunction(re=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.find(h=>new RegExp(re).test(h.key)),pattern,{timeout:6500})
    const {x,y,w,h:height}=(await h.jsonValue()).r
    await page.mouse.move(x+w/2,y+height/2)
    await wait((await read()).frame)
    await page.mouse.click(x+w/2,y+height/2,{delay:60})
    await wait((await read()).frame)
  }
  async function row(op){
    for(let i=0;i<6;i++){
      const keys=(await read()).hits.map(h=>h.key)
      if(keys.some(k=>k.startsWith('menu:reuse:'+op+':')))break
      if(!keys.some(k=>k.startsWith('menu:reuse:next:')))break
      await press('^menu:reuse:next:')
    }
    await press('^menu:reuse:'+op+':')
  }
  const open=()=>press('^reuse$')
  const commands=async n=>page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).commands===n,n,{timeout:6000})
  await page.goto(base+'?workspace=temple&inspect=motion')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').tick>10)
  const initial=(await read()).commands
  try{
    await open()
    await row('save-layer')
    await page.locator('#typing').fill('Temple pulse')
    await page.keyboard.press('Enter')
    await commands(initial+1)
    await open()
    await row('item')
    await row('keep')
    await open()
    await row('item')
    const download=page.waitForEvent('download',{timeout:10000})
    await row('export')
    const parts=[]
    for await(const part of await (await download).createReadStream())parts.push(part)
    const buffer=Buffer.concat(parts)
    const pkg=JSON.parse(buffer)
    assert.deepEqual(Object.keys(pkg).sort(),['id','stack','version'])
    assert.equal(pkg.stack.name,'Temple pulse')
    await page.keyboard.press('Control+z')
    await commands(initial)
    await open()
    await row('storage')
    await row('personal')
    await commands(initial+1)
    await page.keyboard.press('Control+z')
    await commands(initial)
    await open()
    await row('storage')
    const chooser=page.waitForEvent('filechooser',{timeout:10000})
    await row('import')
    await (await chooser).setFiles({name:'pulse.schema.json',mimeType:'application/json',buffer})
    await commands(initial+1)
    await open()
    await row('item')
    await row('link')
    await row('target')
    await row('confirm')
    await commands(initial+2)
    await open()
    await row('local')
    await row('unique')
    await row('confirm')
    await commands(initial+3)
  }catch(e){
    const s=await read()
    console.error('Saved stacks',s.commands,s.hits.filter(h=>/^(menu:reuse|reuse$)/.test(h.key)).map(h=>h.key))
    if(process.env.SAVED_CAPTURE)await page.screenshot({path:process.env.SAVED_CAPTURE})
    throw e
  }
}
