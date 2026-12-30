// Simulate both clipboard outcomes. Never read or write the OS clipboard.
const assert=require('node:assert/strict')
async function denial(page,base){
 if(base){
  await page.goto(base+'?workspace=build&inspect=motion')
  await page.waitForFunction(()=>typeof globalThis.copyStagehand==='function'&&document.querySelector('#studio')?.dataset.state)
 }else{
  // Exercise the actual browser bridge without loading a renderer or project.
  const html=require('node:fs').readFileSync(require('node:path').join(__dirname,'../web/index.html'),'utf8')
  const dialog=html.slice(html.indexOf('<style>\n#transcriptCopy'.replace('\n',html.includes('\r\n')?'\r\n':'\n')),html.indexOf('<dialog id="installHelp"'))
  const bridge=html.slice(html.indexOf('const transcriptDialog='),html.indexOf('globalThis.downloadText='))
  assert(dialog.includes('transcriptTitle')&&bridge.includes('globalThis.copyStagehand'))
  await page.setContent('<!doctype html><button id="studio">Studio</button>'+dialog)
  await page.addScriptTag({content:bridge})
 }
 const input='## You\n\n    Schéma\n    </textarea><script>throw 1</script>\n'
 const dialog=page.locator('#transcriptCopy')
 const field=dialog.locator('textarea')
 await page.evaluate(()=>{
  globalThis.downloadText=(name,text)=>{globalThis.mockFile={name,text}}
  document.execCommand=key=>key==='copy'&&document.activeElement.tagName==='TEXTAREA'
  document.querySelector('#studio').focus()
 })
 assert.equal(await page.evaluate(text=>copyStagehand(text),input),true)
 assert.equal(await dialog.isVisible(),false)
 assert.equal(await field.inputValue(),'')
 for(const mode of ['deny','throw']){
  assert.equal(await page.evaluate(({mode,input})=>{
   document.execCommand=()=>{if(mode==='throw')throw new DOMException('Blocked','NotAllowedError');return false}
   return copyStagehand(input)
  },{mode,input}),false)
  await dialog.waitFor({state:'visible'})
  assert.equal(await field.inputValue(),input)
  const selection=()=>field.evaluate(el=>[el===document.activeElement,el.selectionStart,el.selectionEnd,el.readOnly])
  assert.deepEqual(await selection(),[true,0,input.length,true])
  await field.evaluate(el=>el.setSelectionRange(0,0))
  await dialog.locator('[data-select]').click()
  assert.deepEqual(await selection(),[true,0,input.length,true])
  assert.equal(await dialog.evaluate(el=>el.scrollWidth<=el.clientWidth),true)
  assert.equal(await page.evaluate(()=>globalThis.mockFile),undefined)
  if(mode==='throw'){
   await dialog.locator('[data-download]').click()
   assert.deepEqual(await page.evaluate(()=>globalThis.mockFile),{name:'Stagehand transcript.md',text:input})
   await dialog.getByRole('button',{name:'Close'}).click()
  }else await page.keyboard.press('Escape')
  await dialog.waitFor({state:'hidden'})
  await page.waitForFunction(()=>!document.querySelector('#transcriptCopy textarea').value)
 }
}
module.exports=denial
if(require.main===module)(async()=>{
 const browser=await require('playwright-core').chromium.launch(require('./chrome.cjs'))
 try{
  for(const width of [390,1280]){
   const page=await browser.newPage({viewport:{width,height:800}})
   await denial(page)
   await page.close()
  }
  console.log('Stagehand clipboard success, denial, exception and manual fallback passed')
 }finally{await browser.close()}
})().catch(error=>{console.error(error);process.exitCode=1})
