const assert=require('node:assert/strict')
const {chromium}=require('playwright-core')
const fs=require('node:fs')
async function test(){
 const b=await chromium.launch({channel:'chrome'})
 try{
 const page=await b.newPage({viewport:{width:390,height:844}})
 const row={session:'abcd1234',status:502,stage:'planner',outcome:'failed',at:Date.now(),calls:2,ms:214,key:'demo',trace:'trace'}
 const html=fs.readFileSync(__dirname+'/diagnostics.html','utf8')
 await page.route('**/*',r=>{
 const u=new URL(r.request().url())
 if(u.pathname==='/diagnostics.html')return r.fulfill({contentType:'text/html',body:html})
 if(u.pathname!=='/api/invites')return r.abort()
 const {action,code}=r.request().postDataJSON()
 if(code!=='test')return r.fulfill({status:403,json:{}})
 return r.fulfill({json:action==='diagnostics'?{rows:[row]}:{...row,reason:'Invalid draft',payload:{prompt:'<img src=x onerror=alert(1)>'}}})
 })
 await page.goto('https://test.local/diagnostics.html')
 const login=async value=>{
 await page.getByLabel('Administrator code').fill(value)
 await page.getByText('Load recent').click()
 }
 await login('bad')
 await page.getByText(/Request failed/).waitFor()
 await login('test')
 await page.getByLabel('Errors only').check()
 await page.getByText(/502/).click()
 await page.getByText('Invalid draft').waitFor()
 assert.equal(await page.locator('article img').count(),0)
 assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth))
 const [file]=await Promise.all([page.waitForEvent('download'),page.getByText('Download replay').click()])
 assert.equal(JSON.parse(fs.readFileSync(await file.path())).status,502)
 await page.getByText('Lock',{exact:true}).click()
 assert.equal(await page.locator('article').textContent(),'')
 console.log('Dashboard login, filtering, text isolation, mobile layout, replay export and lock passed')
 }finally{await b.close()}
}
test().catch(e=>{console.error(e);process.exitCode=1})
