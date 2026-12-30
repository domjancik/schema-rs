// Token supplied only over stdin by the isolated, output-disabled host test.
import {phone} from './instrument-scoped-browser.mjs'
import assert from 'node:assert/strict'
import {mkdir} from 'node:fs/promises'
const input=[]
for await(const b of process.stdin)input.push(b)
const setup=JSON.parse(Buffer.concat(input))
await phone(setup,async({page,status})=>{
  const tabs=page.getByRole('tab')
  const widgets=page.locator('#surface button')
  await tabs.first().waitFor()
  assert.deepEqual(await tabs.allTextContents(),['Wash','Motion'])
  const first=await widgets.first().getAttribute('data-widget')
  assert.equal(await widgets.count(),2)
  await tabs.last().tap()
  await page.locator('#surfaceTabs [aria-selected=true]').filter({hasText:'Motion'}).waitFor()
  assert.equal(await widgets.count(),1)
  assert.notEqual(await widgets.first().getAttribute('data-widget'),first)
  await tabs.last().press('ArrowLeft')
  assert.equal(await widgets.count(),2)
  assert.equal(await widgets.first().getAttribute('data-widget'),first)
  const hold=widgets.last()
  await hold.focus()
  await page.keyboard.down('Space')
  await status('Playing')
  await tabs.last().tap()
  await page.keyboard.up('Space')
  await status('Connected')
  await page.locator('#surfaceTabs [aria-selected=true]').filter({hasText:'Motion'}).waitFor()
  await tabs.first().tap()
  await mkdir('output/playwright',{recursive:true})
  for(const [width,height] of [[320,480],[680,320],[360,540]]){
    await page.setViewportSize({width,height})
    await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))))
    const size=await page.evaluate(()=>({
      width:document.documentElement.scrollWidth,height:document.documentElement.scrollHeight,
      tabs:document.querySelector('#surfaceTabs').offsetHeight,
      buttons:[...document.querySelectorAll('#surface button')].map(b=>b.getBoundingClientRect().height)
    }))
    assert.ok(size.width<=width&&size.height<=height+1&&size.tabs<=38&&size.buttons.every(h=>h>=44),JSON.stringify(size))
  }
  await page.screenshot({path:'output/playwright/surface-tabs.png'})
})
