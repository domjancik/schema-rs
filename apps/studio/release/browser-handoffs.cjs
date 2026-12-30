// Desktop matrix -> isolated offline Studio pages -> clean native receiver.
const fs=require('node:fs')
const path=require('node:path')
const {chromium}=require('playwright-core')
const transfer=require('./test-transfer.cjs')
const [site,source,destination]=process.argv.slice(2)
if(!site||!source||!destination)throw Error('Expected packaged site, handoff directory and new output directory')
const server=require('../serve.cjs')(0,path.resolve(site))
async function run(){
  await require('./browser-port.cjs')(server)
  const base='http://127.0.0.1:'+server.address().port+'/'
  const browser=await chromium.launch(require('./chrome.cjs'))
  try{
    for(const platform of ['windows-x64','macos-arm64','linux-x64']){
      const dir='handoff-'+platform,name=platform+'.schema.json'
      const buffer=fs.readFileSync(path.join(source,dir,name))
      const page=await browser.newPage({serviceWorkers:'block',viewport:{width:1550,height:960}})
      try{
        await page.route('**/*',route=>route.request().url().startsWith(base)?route.continue():route.abort())
        const bytes=await transfer(page,base,{buffer,name})
        fs.mkdirSync(path.join(destination,dir),{recursive:true})
        fs.writeFileSync(path.join(destination,dir,name),bytes,{flag:'wx'})
        console.log('Offline browser export',platform,bytes.length)
      }finally{await page.close()}
    }
  }finally{await browser.close()}
}
run().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>server.close())
