const assert=require('node:assert/strict')
const {plan}=require('./cloud/stagehand.cjs')
const {createHandler}=require('./cloud/access.cjs')
const {gzipSync,gunzipSync}=require('node:zlib')
const {createHash}=require('node:crypto')

// Real WASM client, Rust-generated descriptors and hosted planner. The model
// transport is deterministic and no invite, quota or network service is used.
module.exports=async function studioWorkflow(page,base){
 const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
 const rendered=async()=>{
  const {frame}=await state()
  await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+1,frame)
 }
 const tap=async key=>{
  const {x,y,w,h}=(await state()).hits.find(h=>h.key===key).r
  await page.mouse.click(x+w/2,y+h/2)
  await rendered()
 }
 const invite='test-only'.padEnd(32,'0')
 const path='invites/'+createHash('sha256').update(invite).digest('hex')+'.bin'
 const prompt='Toggle bypass on the first lamp root and add a Trigger Hold Attack Decay envelope to all lights'
 let failure,passes=0,remaining=1,requests=0
 const blob={
  BlobNotFoundError:class extends Error{},BlobPreconditionFailedError:class extends Error{},
  async head(key){assert.equal(key,path);return {etag:'one'}},
  async get(){return {stream:gzipSync(JSON.stringify({remaining,expires:Date.now()+60000}))}},
  async put(key,body){assert.equal(key,path);remaining=JSON.parse(gunzipSync(body)).remaining}
 }
 await page.route('**/api/stagehand',async route=>{
  try{
   const body=route.request().postDataJSON()
   assert.match(route.request().headers()['x-stagehand-recording'],/^[a-f0-9-]{36}$/)
   requests++
   assert.equal(body.prompt,prompt)
   const {id,layer}=body.trees.find(t=>t.nodes[0]?.edits?.bypass)
   const handler=createHandler(blob,{OPENAI_API_KEY:'dummy',COMMANDER_ADMIN_CODE:'test-only-host'},(payload,settings)=>plan(payload,{...settings,fetchImpl:async(_,opts)=>{
    const {input}=JSON.parse(opts.body)
    const data=JSON.parse(input.slice(input.indexOf('{')))
    assert(!input.includes(invite))
    let result
    if(++passes===1){
     assert(data.availableWorkflows.includes('blocks'))
     assert(data.availableWorkflows.includes('catalog'))
     assert.equal(data.context.lightingTargets.length,9)
     assert.equal(data.context.permissions.fixtures,undefined)
     assert(!input.includes('keyinsert'))
     result={inspect:[{workflow:'blocks',id,layer},{workflow:'catalog'}],actions:[],reply:'Read stack'}
    }else{
     const tree=data.inspection[0],node=tree.nodes[0]
     assert.equal(tree.help.commands.bypass,'Bypass or enable Block')
     assert(node.edits.bypass)
     const catalog=data.inspection[1].blocks
     for(const key of ['Create.Value.Trigger','Modify.Value.Hold','Modify.Value.AttackDecay','Modify.Color.Dim'])assert(catalog[key],key)
     const actions=[{op:'block',ids:[id],layer,node:node.id,behavior:node.behavior,action:'bypass',value:!node.bypassed}]
     for(const target of data.context.lightingTargets){
      const root=data.context.fixtures.find(f=>f.id===target).layers.find(l=>l.layer===1)
      assert(root.graph&&root.rootId)
      const trigger={behavior:'Create.Value.Trigger',properties:{Interval:2}}
      const hold={behavior:'Modify.Value.Hold',inputs:[trigger]}
      const envelope={behavior:'Modify.Value.AttackDecay',inputs:[hold]}
      actions.push({op:'block',ids:[target],layer:1,node:root.rootId,behavior:root.root,
       action:'wrapTree',tree:{behavior:'Modify.Color.Dim',drivers:{Value:envelope}}})
     }
     result={reply:'Toggle bypass and wrap all nine lamp roots',actions}
    }
    return {ok:true,json:async()=>({status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(result)}]}]})}
   }}))
   const res={code:200,setHeader(){},status(n){this.code=n;return this},json(data){this.body=data}}
   await handler({method:route.request().method(),headers:{host:'local.test',origin:'https://local.test',
    'content-type':route.request().headers()['content-type']},body},res)
   assert.equal(res.code,200,JSON.stringify(res.body))
   await route.fulfill({json:res.body})
  }catch(e){failure=e;await route.fulfill({json:{error:'Workflow test failed'}})}
 })
 await page.addInitScript(key=>sessionStorage.setItem('temple.invite',key),invite)
 await page.goto(base+'?workspace=temple&inspect=motion')
 await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.some(h=>h.key==='stagehand:ai'))
 const before=(await state()).commands
 await page.evaluate(()=>{document.querySelector('script[src="./sharing.js"]').dataset.recording='30'})
 const cancelled=page.evaluate(()=>window.stagehandRecordingSession().then(()=>false,()=>true))
 await page.getByRole('button',{name:'Cancel',exact:true}).click()
 assert(await cancelled)
 assert.equal(requests,0)
 await tap('stagehand:ai')
 assert(!(await state()).hits.some(h=>h.key==='cloud:invite'),'Invite controls leaked into conversation')
 await tap('stagehand:prompt')
 assert.equal((await state()).focus,'stagehand:prompt')
 await page.keyboard.type(prompt)
 await rendered()
 await page.keyboard.press('Enter')
 await page.getByRole('button',{name:'Continue and send'}).click()
 try{
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:apply'))
 }catch(e){
  const {focus,commands}=await state()
  console.log('Workflow progress',{focus,commands,requests,passes,remaining})
  throw failure||e
 }
 assert.equal(requests,1)
 assert.equal(passes,2)
 assert.equal(remaining,0)
 assert.equal((await state()).commands,before)
 await tap('stagehand:apply')
 assert.equal((await state()).commands,before+1)
 await tap('stagehand:undo')
 assert.equal((await state()).commands,before)
}
