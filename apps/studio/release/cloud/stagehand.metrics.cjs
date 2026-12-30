'use strict'
// Run: node apps/studio/release/cloud/stagehand.metrics.cjs
// All inputs and planner replies are scripted. Never fall back to global fetch.
const assert=require('node:assert/strict')
const {plan}=require('./stagehand.cjs')
const legacy='legacy-compatibility',enhanced='enhanced'
const answer=actions=>({actions,reply:'Scripted response'})
const inspect=(...refs)=>({inspect:refs,actions:[]})
const choose=(id,node)=>({id,layer:1,node})
const edit=(id,node)=>({op:'block',ids:[id],layer:1,node,behavior:'Create.Value.LFO',
 action:'set',property:'Period',value:4})
const lamp=i=>'lamp-'+i
const tint=i=>({op:'tint',ids:[lamp(i)],color:'#ff'+i.toString(16).padStart(4,'0')})
const driver=id=>({id,behavior:'Create.Value.LFO',properties:{Period:2},edits:{set:['Period']}})
const tree=(id,nodes)=>({id,layer:1,nodes})
function scenarios(){
 const bulk=Array.from({length:300},(_,i)=>tint(i))
 const chunks=[]
 for(let offset=0;offset<bulk.length;offset+=64){
  const segment={...answer(bulk.slice(offset,offset+64)),batch:{offset,total:bulk.length}}
  if(offset===64)chunks.push({...segment,batch:{offset:0,total:bulk.length}})
  chunks.push(segment)
 }
 const one=lamp(0),two=lamp(1)
 const editOne=edit(one,177),editTwo=edit(two,7)
 return [
  {name:'small edit',prompt:'Tint the first lamp red',expected:[tint(0)],
   base:[answer([tint(0)])],next:[answer([tint(0)])]},
  {name:'deep driver',prompt:'Set the period of driver 177 on lamp-0 to 4 seconds',
   expected:[editOne],trees:[tree(one,Array.from({length:180},(_,i)=>driver(i+1)))],
   base:[inspect({id:one,layer:1}),answer([editOne])],
   next:[inspect(choose(one,177)),answer([editOne])]},
  {name:'ambiguous duplicate ID',prompt:'Set block 7 of lamp-1 to 4 seconds. Leave lamp-0 unchanged.',
   expected:[editTwo],trees:[tree(one,[driver(7)]),tree(two,[driver(7)])],
   base:[inspect(choose(one,7),choose(two,7)),answer([editTwo])],
   next:[inspect({workflow:'commands',kind:'inspect',op:'block',...choose(two,7)}),answer([editTwo])]},
  {name:'unsupported command',prompt:'Invoke an unregistered operation',expected:[],
   base:[answer([{op:'notRegistered'}])],next:[inspect({workflow:'commands',kind:'search',text:'notRegistered'}),answer([])]},
  {name:'large rig',prompt:'Apply an individual red gradient across 300 lamps',expected:bulk,count:300,
   base:[answer(bulk)],next:chunks}
 ]
}

function provider(script,usage){
 let calls=0,requestBytes=0
 return {
  apiKey:'test-only',model:'mock',
  fetchImpl:async(_,{body})=>{
   requestBytes+=Buffer.byteLength(body)
   const reply=script[calls++]
   assert.ok(reply,'Unexpected planner call')
   return {ok:true,json:async()=>({status:'completed',usage:usage?.[calls-1],
    output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(reply)}]}]})}
  },
  verify:metrics=>{
   assert.equal(calls,script.length)
   assert.equal(metrics.calls,calls)
   assert.equal(metrics.requestBytes,requestBytes)
  }
 }
}
function payload(s,modern){
 return {prompt:s.prompt,trees:s.trees||[],history:[],context:{
  permissions:{lighting:true,selected_only:false},
  fixtures:Array.from({length:s.count||2},(_,i)=>({id:lamp(i)})),
  ...(modern?{actionBatches:true,batchRepair:true,draftRefs:true}:{})
 }}
}
async function compare(s,flow){
 const modern=flow===enhanced,source=provider(modern?s.next:s.base)
 let metrics,result
 const request=plan(payload(s,modern),{...source,onMetrics:value=>{metrics=value}})
 if(!modern&&s.name==='large rig')await assert.rejects(request,/Too many actions/)
 else if(!modern&&s.name==='unsupported command')await assert.rejects(request,/Unsupported Stagehand command/)
 else result=await request
 source.verify(metrics)
 const actual=result?.actions||[]
 if(result)assert.deepEqual(actual,s.expected)
 const matched=actual.length
 assert.equal(metrics.actions,matched)
 assert.equal(metrics.targetedFixtures,result?matched:null)
 assert.equal(metrics.retries,modern&&s.name==='large rig'?1:0)
 assert.equal(metrics.inputTokens,null)
 assert.equal(metrics.outputTokens,null)
 assert.ok(Number.isFinite(metrics.latencyMs)&&metrics.latencyMs>=0)
 // Wall time is measured by the opt-in hook, deliberately omitted from the
 // deterministic comparison because these calls have no real model latency.
 const {latencyMs,...stable}=metrics
 return {scenario:s.name,flow,...stable,expectedTargets:s.expected.length,matchedTargets:matched,
  coverage:s.expected.length?matched/s.expected.length:null,undoVerified:null,liveLatencyMs:null}
}
async function audit(){
 const secret='PRIVATE-DO-NOT-REPORT'
 const s=scenarios()[0],data=payload(s,true)
 data.prompt=secret+' 🌈'
 data.onMetrics=()=>{throw Error('Request data must never select a metrics sink')}
 const replies=[inspect({id:lamp(0),layer:1}),answer([tint(0)])]
 const usage={input_tokens:71,output_tokens:9,other:secret}
 for(const complete of [true,false]){
  let report
  const source=provider(replies,complete?[usage,usage]:[usage])
  const result=await plan(data,{...source,onMetrics:m=>{report=m;throw Error('observer failed')}})
  assert.deepEqual(result,answer([tint(0)]))
  source.verify(report)
  assert.equal(report.inputTokens,complete?142:null)
  assert.equal(report.outputTokens,complete?18:null)
  assert.ok(!JSON.stringify(report).includes(secret))
  assert.ok(!JSON.stringify(report).includes(lamp(0)))
 }
 let failure
 await assert.rejects(plan(data,{apiKey:'test',model:'mock',fetchImpl:async()=>{throw Error(secret)},
  onMetrics:m=>{failure=m}}),new RegExp(secret))
 assert.equal(failure.outcome,'failed')
 assert.equal(failure.calls,1)
 assert.equal(failure.inputTokens,null)
 assert.ok(!JSON.stringify(failure).includes(secret))
}
async function run(){
 await audit()
 const rows=[]
 for(const s of scenarios())for(const flow of [legacy,enhanced])rows.push(await compare(s,flow))
 return {method:[
  'Both flows run the current hosted planner. Legacy compatibility disables batching and uses older scripted inspection choices. It does not reconstruct an older deployment.',
  'Synthetic replies test protocol behavior, not model quality. The large legacy reply deliberately exceeds the single-response limit. The enhanced script includes one invalid offset.',
  'Request bytes sum UTF-8 planner-to-provider bodies, excluding transport headers. No usage or network latency is simulated.',
  'Coverage requires exact expected action equality including fixture, layer and node where applicable. Empty targets have no ratio. Only Rust can verify apply and undo.'
 ],rows}
}
if(require.main===module)run().then(r=>console.log(JSON.stringify(r,null,2))).catch(error=>{console.error(error);process.exitCode=1})
module.exports={run}
