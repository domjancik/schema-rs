const test=require('node:test')
const assert=require('node:assert/strict')
const {plan}=require('./stagehand.cjs')
const input={
  invite:'project-invite-never-send',prompt:'Keep the base breathing, just set blue',history:[],
  context:{permissions:{lighting:true,emitters:true,lights:false,scene:false,selected_only:true,fixtures:['wash-1']},fixtures:[{id:'wash-1'},{id:'wash-2'}]},
  trees:[{id:'wash-1',layer:1,nodes:[{id:7,behavior:'Create.Color',properties:{Color:'#ff00aa'}}]},
    {id:'wash-2',layer:2,nodes:[{id:3,behavior:'hidden'}]}]
}
function provider(...plans) {
  const calls=[]
  return {calls,options:{apiKey:'dummy',model:'unit-test-model',fetchImpl:async (url,options)=>{
    assert.equal(url,'https://api.openai.com/v1/responses')
    calls.push(JSON.parse(options.body))
    const result=plans.shift()
    return {ok:true,json:async()=>({status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(result)}]}]})}
  }}}
}
test('inspect exact stack on demand, no invite, no hidden tree or previous action',async()=>{
 const {calls,options}=provider(
  {inspect:[{id:'wash-1',layer:1}],reply:'Reading the base stack',actions:[]},
  {reply:'Change only block 7',actions:[{op:'block',ids:['wash-1'],node:7,behavior:'Create.Color',layer:1,action:'set',property:'Color',value:'#0000ff'}]}
 )
 const answer=await plan(input,options)
 assert.equal(answer.actions.length,1)
 assert.equal(calls.length,2)
 assert.equal(calls[0].model,'unit-test-model')
 assert.equal(calls[0].store,false)
 assert.ok(!calls[0].input.includes('#ff00aa'))
 assert.ok(calls[1].input.includes('#ff00aa'))
 assert.ok(!JSON.stringify(calls).includes(input.invite))
 assert.ok(!JSON.stringify(calls).includes('hidden'))
})
test('offer post-mix tint separately from editing the inactive base color',async()=>{
 const tint={op:'tint',ids:'selected',color:'#366cff'}
 const {calls,options}=provider({reply:'Keep the animated wash, turn it blue',actions:[tint]})
 const answer=await plan({...input,prompt:'Turn the wash blue'},options)
 assert.deepEqual(answer.actions,[tint])
 assert.match(calls[0].instructions,/prefer \{"op":"tint"/)
})
test('disallow arbitrary Studio actions and transport commands',async()=>{
 for(const op of ['arm','script','raw','output','godmode']){
   const {options}=provider({reply:'done',actions:[{op}]})
   await assert.rejects(plan(input,options),/unsupported/i)
 }
})
test('provider failure is private and cannot apply changes',async()=>{
 await assert.rejects(plan(input,{apiKey:'key',model:'model',fetchImpl:async()=>({ok:false,status:429})}),/429/)
})
test('no unbounded inspection requests and no implicit retries',async()=>{
 const inspect={inspect:[{id:'wash-1',layer:1}]}
 const {calls,options}=provider(inspect,inspect)
 await assert.rejects(plan(input,options),/inspect/i)
 assert.equal(calls.length,2)
})
test('support read-only answers and single-emitter range sweeps',async()=>{
 for(const result of [{actions:[],reply:'The base is lit.'},{actions:[{op:'spatial',ids:'all',source:'new',radiusFrom:0,radius:10}],reply:'Grow one source.'}]){
  const {options}=provider(result)
  assert.deepEqual(await plan(input,options),result)
 }
})
