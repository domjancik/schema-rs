const assert=require('node:assert/strict')
const {plan}=require('./cloud/stagehand.cjs')

// Real WASM client, Rust-generated descriptors and hosted planner. The model
// transport is deterministic and no invite, quota or network service is used.
module.exports=async function studioWorkflow(page,base){
 const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
 const tap=async key=>{
  const {x,y,w,h}=(await state()).hits.find(h=>h.key===key).r
  await page.mouse.click(x+w/2,y+h/2)
  await page.waitForTimeout(250)
 }
 let failure,passes=0
 await page.route('**/api/stagehand',async route=>{
  try{
   const payload=route.request().postDataJSON()
   const {id,layer}=payload.trees.find(t=>t.nodes[0]?.edits?.bypass)
   const answer=await plan(payload,{apiKey:'dummy',model:'test',fetchImpl:async(_,opts)=>{
    const {input}=JSON.parse(opts.body)
    const data=JSON.parse(input.slice(input.indexOf('{')))
    assert(!input.includes(payload.invite))
    let result
    if(++passes===1){
     assert(data.availableWorkflows.includes('blocks'))
     assert(!input.includes('keyinsert'))
     result={inspect:[{workflow:'blocks',id,layer}],actions:[],reply:'Read stack'}
    }else{
     const tree=data.inspection[0],node=tree.nodes[0]
     assert.equal(tree.help.commands.bypass,'Bypass or enable Block')
     assert(node.edits.bypass)
     result={reply:'Toggle bypass',actions:[{op:'block',ids:[id],layer,node:node.id,behavior:node.behavior,action:'bypass',value:!node.bypassed}]}
    }
    return {ok:true,json:async()=>({status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(result)}]}]})}
   }})
   await route.fulfill({json:answer})
  }catch(e){failure=e;await route.fulfill({json:{error:'Workflow test failed'}})}
 })
 await page.addInitScript(()=>sessionStorage.setItem('temple.invite','test-only'.padEnd(32,'0')))
 await page.goto(base+'?workspace=temple&inspect=motion')
 await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').hits?.some(h=>h.key==='stagehand:ai'))
 const before=(await state()).commands
 await tap('stagehand:ai')
 await tap('stagehand:prompt')
 await page.keyboard.type('Toggle bypass on the first lamp root')
 await page.keyboard.press('Enter')
 try{
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:apply'),null,{timeout:10000})
 }catch(e){throw failure||e}
 assert.equal(passes,2)
 assert.equal((await state()).commands,before)
 await tap('stagehand:apply')
 assert.equal((await state()).commands,before+1)
 await tap('stagehand:undo')
}
