// Capture-only smoke tests for the same browser artifact used by the preview.
const {test,before,after}=require('node:test')
const assert=require('node:assert/strict')
const browserPort = require('./browser-port.cjs')
const {chromium}=require('playwright-core')
const serve=require('../serve.cjs')
let server,browser,base
before(async()=>{
  server=serve(0,process.env.STUDIO_TEST_SITE)
  await browserPort(server)
  base='http://127.0.0.1:'+server.address().port+'/'
  browser=await chromium.launch(require('./chrome.cjs'))
})
after(async()=>{
  try {await browser?.close()} finally {server?.close()}
})

// A complete extension round trip requires several software-rendered
// project loads. Keep hardware budgets unchanged on development machines.
const journeyTimeout=process.env.STUDIO_TEST_MESA?360000:180000
function exercise(name,run,{expectSaveConflict=false,expectRevokedInvite=false,isolatedGPU=false,timeout=journeyTimeout,...options}={}){
  test(name,{timeout},async t=>{
    // Destroying multiple devices in one Chrome GPU process affects later
    // software-renderer sessions, even in fresh browser contexts.
    const host=isolatedGPU?await chromium.launch(require('./chrome.cjs')):browser
    if(isolatedGPU)t.after(()=>host.close())
    const context=await host.newContext({serviceWorkers:'block',viewport:{width:1550,height:960},...options})
    if(!isolatedGPU)t.after(()=>context.close())
    const page=await context.newPage()
    const errors=[]
    const log=message=>errors.push(message.slice(0,700))
    page.on('pageerror',e=>log(e.stack||e.message))
    page.on('console',m=>{
      if(m.type()==='error'){
        if(expectSaveConflict && m.location().url===base+'api/projects' && /status of 409\b/.test(m.text())){
          expectSaveConflict=false
          return
        }
        if(expectRevokedInvite && m.location().url===base+'api/stagehand' && /status of 403\b/.test(m.text())){
          expectRevokedInvite=false
          return
        }
        log(m.text())
      }
      if(m.type()==='info' && m.text().startsWith('Studio adapter '))t.diagnostic(m.text())
    })
    // Canvas hit regions can remain interactive after the GPU has stopped
    // presenting frames. Fail the smoke test if the live device was lost.
    await page.addInitScript(()=>{
      if(!globalThis.GPUAdapter)return
      const request=GPUAdapter.prototype.requestDevice
      GPUAdapter.prototype.requestDevice=async function(...args){
        const device=await request.apply(this,args)
        console.info('Studio adapter',this.info?.architecture||'unreported')
        device.addEventListener('uncapturederror',e=>console.error(e.error.message))
        device.lost.then(info=>{
          if(info.reason!=='destroyed')console.error('Studio GPU lost: '+info.message)
        })
        return device
      }
    })
    await context.route('**/*',route=>{
      const url=new URL(route.request().url())
      if(url.origin===new URL(base).origin && !url.pathname.startsWith('/api/'))return route.continue()
      log('Unexpected request outside the offline Studio shell')
      return route.abort()
    })
    try {
      await run(page,base)
      assert.deepEqual(errors,[])
    } catch(error) {
      const summary=await page.evaluate(()=>({
        gpu:Boolean(navigator.gpu),
        loading:document.querySelector('#loading')?.textContent,
        controls:document.querySelectorAll('#controls button').length
      })).catch(()=>({closed:true}))
      t.diagnostic(JSON.stringify({summary,errors:errors.slice(0,4)}))
      throw error
    }
  })
}

async function temple(page,base){
  await page.goto(base+'?workspace=temple&inspect=motion')
  await page.waitForFunction(()=>{
    const s=JSON.parse(document.querySelector('#studio')?.dataset.state||'{}')
    return s.tick>5 && s.scene?.triangles>500 && s.hits?.some(h=>h.key==='builder:add:door')
  })
}
exercise('Studio symbol follows real bytes and GPU milestones',require('./test-studio-start.cjs').progress)
exercise('Studio symbol waits for first presentation on cold and warm startup',require('./test-studio-start.cjs').handoff)
exercise('Studio symbol stops on a failed download and supports reload',require('./test-studio-start.cjs').failure)
exercise('Studio explains an unavailable WebGPU adapter without a blank canvas',async(page,base)=>{
  await page.addInitScript(()=>Object.defineProperty(navigator.gpu,'requestAdapter',{value:async()=>null}))
  await page.goto(base+'?inspect=motion')
  await page.waitForFunction(()=>document.querySelector('#loading')?.textContent.includes('No WebGPU adapter'))
  assert(await page.getByRole('button',{name:'Reload Studio'}).isVisible())
  assert.equal(await page.locator('#controls button').count(),0)
})
exercise('Local fork detaches the hosted editor while ordinary Save keeps it',
  (page,base)=>require('./test-recovery.cjs')(page,base,{localCopy:true}))
exercise('Editor providers mount independently without hosted services',require('./test-extensions.cjs'))
exercise('Assembly import previews a parented lamp and preserves the destination',
  require('./test-assembly.cjs'),{timeout:process.env.STUDIO_TEST_MESA?360000:180000})
exercise('Stagehand discovers Studio workflows before drafting a block edit',require('./test-studio-workflow.cjs'))
exercise('Stagehand offers manual transcript copy when clipboard access fails',require('./test-copy-denial.cjs'))
exercise('Stagehand repairs one invalid tint and masks copied transcript credentials',require('./test-repair-copy.cjs'))
exercise('Stagehand aims four ground lights at a raised box in one edit and keeps undo after invite revocation',
  require('./test-world-aim.cjs'),{expectRevokedInvite:true})
exercise('Stagehand driver replacement preserves mapping and undoes exactly',require('./test-driver-replacement.cjs'))
exercise('Stagehand edits a virtual stack with Lighting off and undoes exactly',
 (page,base)=>require('./test-driver-replacement.cjs')(page,base,{virtual:true}))
exercise('Stagehand inspects and edits a late branch of a large mix',
  (page,base)=>require('./test-driver-replacement.cjs')(page,base,{deep:true}))
exercise('Stagehand drafts stay private until Apply',require('./test-preview-isolation.cjs'))
exercise('Stagehand renders new lights and a shared fade during drag before Apply',require('./test-live-draft.cjs'))
exercise('Stagehand switches five linked spots between warm and red in one definition',(page,base)=>require('./test-live-draft.cjs')(page,base,true))
exercise('Stagehand toggles a native Boolean across five linked lights',(page,base)=>require('./test-live-draft.cjs')(page,base,'bool'))
exercise('Stagehand saves, links four lights and undoes the shared edit',require('./test-saved-stagehand.cjs'))
exercise('Saved stacks export, undo, restore from device, import, link and detach',require('./test-saved-transfer.cjs'))
exercise('Stagehand workspace overlay compares and discards a draft without docking',async(page,base)=>{
  await temple(page,base)
  await require('./test-stagehand-overlay.cjs')(page)
},{viewport:{width:1550,height:960},reducedMotion:'reduce'})
exercise('Stagehand phone sheet preserves the workspace and separates access from chat',require('./test-stagehand-sheet.cjs'),{viewport:{width:390,height:844},hasTouch:true,isMobile:true})
exercise('Stagehand shared commands capture a Look and drag a master in one undoable draft',require('./test-shared-commands.cjs'))
exercise('Stagehand change lists are included only with an opted-in conversation',async(page,base)=>{
  await temple(page,base)
  await require('./test-portable.cjs').conversation(page)
})
// The full keyboard journey waits through dozens of rendered focus changes.
// Keep the individual Playwright deadlines, even on software WebGPU.
exercise('Stagehand receives Stage Shift, box, circle and lasso fixture selections',require('./test-selection-stage.cjs'))
exercise('Touch Stage selection, placement, pinch, chat review and stack editing',async(page,base)=>{
  await temple(page,base)
  await require('./test-mobile-stage.cjs')(page,undefined,base)
},{hasTouch:true,isMobile:true,viewport:{width:390,height:844},deviceScaleFactor:2,timeout:300000})
exercise('Stagehand narrows a local recipe to these lights in Entire scene',require('./test-recipe-target.cjs'))
exercise('Stagehand keyboard review keeps focus through comparison, cancel and apply',require('./test-review-keys.cjs'),{timeout:process.env.STUDIO_TEST_MESA?360000:180000})
exercise('Share downloads a recoverable backup during a stalled upload',require('./test-stalled-backup.cjs'))
exercise('Shared projects preserve attached files and library stacks',require('./test-share-files.cjs'))
exercise('Hosted extensions keep their original wire format, migrate on copy and reject conflicts',
  (page,base)=>require('./test-recovery.cjs')(page,base,{legacy:true}))
exercise('Stagehand places a lit door in one approved proposal with one undo',require('./test-lit-door.cjs'))
exercise('Builder and Stagehand place a separated spotlight pair on a door',(page,base)=>require('./test-lit-door.cjs')(page,base,undefined,true))
exercise('Local recovery opens an independent copy after current folder damage',require('./test-local-recovery.cjs'))
exercise('Local recovery retains compressed saves and backups under quota pressure',
  (page,base)=>require('./test-local-recovery.cjs')(page,base,true))
exercise('Stagehand invite administration isolates the AI token when revoking a combined link',require('./test-invite-admin.cjs'))
exercise('Disabling Share or Stagehand closes invite controls and cancels pending issuance',require('./test-invite-lifecycle.cjs'))
exercise('Share tracks edits during upload, subsequent save, undo and redo',
  (page,base)=>require('./test-recovery.cjs')(page,base,{duringSave:true}))
exercise('Share rechecks chat history and rotated permissions before copying a stale link',
  (page,base)=>require('./test-recovery.cjs')(page,base,{stale:true}))
exercise('Share refreshes a conflict without rebasing or losing the local scene',
  (page,base)=>require('./test-recovery.cjs')(page,base,{conflict:true}),{expectSaveConflict:true})
exercise('Share checks history after a lost save reply without retrying the write',
  (page,base)=>require('./test-recovery.cjs')(page,base,{conflict:'lostReply'}))
exercise('Share recovers a lost creation reply and saves the next edit to the same project',
  (page,base)=>require('./test-recovery.cjs')(page,base,{conflict:'lostCreate'}))
exercise('Share recovers a multipart publication and restores the exact geometry file',
  (page,base)=>require('./test-recovery.cjs')(page,base,{large:true}))
exercise('Classic version links create independent Studio copies',require('./test-classic-link.cjs'))
exercise('Classic channel review retains the saved view only after approval',async(page,base)=>{
  await temple(page,base)
  const bundle=structuredClone(require('../assets/temple/temple.json'))
  bundle.project.fixtures.find(f=>f.id==='l-002').address=1
  const scene={parts:[{source:'Box',position:[0,0,0],scale:[1,1,1],yaw:0}],eye:[-10,9,14],target:[0,1.55,0]}
  const buffer=Buffer.from(JSON.stringify({bundle,scene,selected:'l-002'}))
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const tap=async key=>{
    await page.waitForFunction(k=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key===k),key)
    const {x,y,w,h}=(await state()).hits.find(h=>h.key===key).r
    await page.mouse.click(x+w/2,y+h/2)
  }
  const before=await state()
  for(const choice of ['cancel','apply']){
    if(!(await state()).hits.some(h=>h.key==='import:portable'))await tap('open:Projects')
    const [picker]=await Promise.all([page.waitForEvent('filechooser'),tap('import:portable')])
    await picker.setFiles({name:'conflict.json',mimeType:'application/json',buffer})
    await tap('menu:repatch:'+choice)
    await page.waitForFunction(()=>!JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='menu:repatch:cancel'))
    const current=await state()
    if(choice==='cancel'){
      assert.equal(current.scene.triangles,before.scene.triangles)
      assert.deepEqual(current.orbit,before.orbit)
      assert.equal(current.fixture,before.fixture)
    }else{
      assert.equal(current.fixture,'l-002')
      assert.ok(Math.abs(current.orbit[2]-Math.hypot(10,9-1.55,14))<0.001)
    }
  }
})
exercise('Stage switches between editing and presentation views per pane',require('./test-stage-modes.cjs'))
exercise('Stage shortcuts persist across reloads and update both toolbars',require('./test-stage-keys.cjs'))
exercise('Chat review shares only selected text without project access',async(page,base)=>{
  await temple(page,base)
  await require('./test-chat-review.cjs')(page,base)
})
exercise('Unknown extensions survive editing and private history stays opt-in',async(page,base)=>{
  await temple(page,base)
  await require('./test-opaque.cjs')(page)
})
exercise('Lighting export keeps the edited Temple rig without optional editors',async(page,base)=>{
  const fs=require('node:fs/promises')
  const dir=process.env.STUDIO_CAPTURE_PAIR||await fs.mkdtemp(require('node:path').join(require('node:os').tmpdir(),'studio-pair-'))
  try {
    if(process.env.STUDIO_CAPTURE_PAIR)await fs.mkdir(dir)
    await temple(page,base)
    await require('./test-playback.cjs')(page,dir)
  } finally {
    if(!process.env.STUDIO_CAPTURE_PAIR)await fs.rm(dir,{recursive:true,force:true})
  }
})
exercise('Builder aligns both sides of an off-grid column',require('./test-builder-edges.cjs'))
exercise('Builder finishes and top lights persist across a Stagehand undo',require('./test-finishes.cjs'))
exercise('Builder finds kit variants and places project copies',require('./test-library.cjs'))
exercise('Builder embeds GLB instances and restores them offline',require('./test-import-glb.cjs'))
exercise('Builder repeats a ring, undoes and saves a reversed row',require('./test-repeat.cjs'))
exercise('Builder places and transforms meshes and Stagehand changes evaluated lamps',async(page,base)=>{
  await temple(page,base)
  await require('./test-tools.cjs')(page)
})
exercise('Frame queue waits for a slow first submission before drawing again',async(page,base)=>{
  await page.addInitScript(()=>{
    const done=GPUQueue.prototype.onSubmittedWorkDone
    window.queuedFrames=0
    GPUQueue.prototype.onSubmittedWorkDone=function(...args){
      const work=done.apply(this,args)
      if(++window.queuedFrames>2)return work
      const gate=new Promise(resolve=>{window.releaseFrame=resolve})
      return Promise.all([work,gate]).then(()=>{})
    }
  })
  await page.goto(base+'?workspace=temple&inspect=motion')
  for(const expected of [1,2]){
    await page.waitForFunction(n=>window.queuedFrames>=n,expected)
    // Delay only the completion callback. The browser must keep processing
    // animation frames without submitting another copy of the scene.
    await page.evaluate(async()=>{
      await new Promise(resolve=>setTimeout(resolve,100))
      for(let i=0;i<4;i++)await new Promise(requestAnimationFrame)
    })
    assert.equal(await page.evaluate(()=>window.queuedFrames),expected)
    await page.evaluate(()=>window.releaseFrame())
  }
  await page.waitForFunction(()=>window.queuedFrames>=5)
})

exercise('Device loss preserves applied edits with conversation opt-in',require('./test-device-recovery.cjs'))
for(const failure of ['unavailable','unresponsive']){
 exercise('Device replacement offers a recovery file when '+failure,async(page,base)=>{
  await page.addInitScript(mode=>{
    const adapter=GPU.prototype.requestAdapter
    window.requests=0
    GPU.prototype.requestAdapter=async function(...args){
      if(++window.requests>1)return mode==='unavailable'?null:new Promise(()=>{})
      const result=await adapter.apply(this,args)
      const request=result.requestDevice.bind(result)
      result.requestDevice=async opts=>{
        const device=await request(opts)
        window.destroyForTest=()=>{
          window.deviceLossDelivered=false
          device.lost.then(()=>{window.deviceLossDelivered=true})
          device.destroy()
        }
        return device
      }
      return result
    }
  },failure)
  await temple(page,base)
  await page.evaluate(()=>window.destroyForTest())
  // Keep the device loss and the UI response deadlines separate. A hung
  // device.lost promise must never stall the whole test process.
  await page.waitForFunction(()=>window.deviceLossDelivered,null,{timeout:30000})
  if(failure==='unresponsive')await page.waitForSelector('#restoring',{timeout:5000})
  await page.waitForSelector('#recovery[open] #recover-file')
  assert.equal(await page.locator('#restoring').isVisible(),false)
  assert.equal(await page.evaluate(()=>window.requests),2)
  assert.equal(await page.locator('#recover-chat').isChecked(),false)
 },{isolatedGPU:true})
}
exercise('Offline Studio restores a Windows project edited without providers',require('./test-transfer.cjs'))

exercise('Stagehand report consent and fresh chat-free copy',
  (page,base)=>require('./test-recovery.cjs')(page,base,{privacy:true}),{isolatedGPU:true})
