'use strict'
const test=require('node:test')
const assert=require('node:assert/strict')
const {EventEmitter}=require('node:events')
const {PassThrough}=require('node:stream')
const {codexFetch}=require('./codex-provider.cjs')
const body=JSON.stringify({input:'user request',instructions:'Return JSON',model:'default'})
function setup({change={},after,timeoutMs=1000,model}={}){
 const sent=[],options=[]
 let killed=false
 const spawn=(exe,args,opts)=>{
  options.push({exe,args,opts})
  const c=Object.assign(new EventEmitter(),{stdin:new PassThrough(),stdout:new PassThrough()})
  c.kill=()=>{killed=true;c.emit('close',0)}
  const reply=obj=>c.stdout.write(JSON.stringify(obj)+'\n')
  c.stdin.on('data',b=>{
   const m=JSON.parse(b)
   sent.push(m)
   queueMicrotask(()=>{
    if(m.id===1)reply({id:1,result:{}})
    if(m.id===2)reply({id:2,result:{
     approvalPolicy:'never',sandbox:{type:'readOnly',networkAccess:false},
     thread:{id:'t',ephemeral:true},isolatedDynamicTools:true,...change}})
    if(m.id===3){
     reply({id:3,result:{turn:{id:'u'}}})
     if(after)return after(reply,c)
     const item={type:'agentMessage',text:'{"reply":"Schéma","actions":[]}'}
     const msg=Buffer.from(JSON.stringify({method:'item/completed',params:{threadId:'t',turnId:'u',item}})+'\n')
     const offset=msg.indexOf('é')+1
     c.stdout.write(msg.subarray(0,offset))
     c.stdout.write(msg.subarray(offset))
     reply({method:'turn/completed',params:{threadId:'t',turn:{id:'u',status:'completed'}}})
    }
   })
  })
  return c
 }
 const request=signal=>codexFetch({model,spawn,timeoutMs})('unused',{body,signal,headers:{Authorization:'private-header'}})
 return {sent,options,request,killed:()=>killed}
}
test('fresh tool-free process, local model default, complete Unicode output only',async()=>{
 const s=setup()
 const result=await s.request()
 assert.equal(JSON.parse((await result.json()).output[0].content[0].text).reply,'Schéma')
 const {opts,args}=s.options[0]
 assert.equal(opts.shell,false)
 assert.notEqual(opts.cwd,process.cwd())
 assert.equal(opts.env.OPENAI_API_KEY,undefined)
 assert.equal(opts.env.CODEX_HOME,undefined)
 assert.deepEqual(opts.stdio,['pipe','pipe','ignore'])
 assert.equal(args.includes('user request'),false)
 assert.equal(JSON.stringify(s.sent).includes('private-header'),false)
 assert.deepEqual(s.sent.map(m=>m.method),['initialize','initialized','thread/start','turn/start'])
 const params=s.sent[2].params
 assert.equal(params.model,undefined)
 assert.equal(params.approvalPolicy,'never')
 assert.equal(params.sandbox,'read-only')
 assert.equal(params.ephemeral,true)
 assert.equal(params.isolatedDynamicTools,true)
 assert.deepEqual(params.dynamicTools,[])
 assert.deepEqual(params.environments,[])
 assert.equal(JSON.stringify(params).includes('user request'),false)
 assert.ok(s.killed())
})
test('reject incomplete isolation before sending input',async()=>{
 for(const change of [{isolatedDynamicTools:undefined},{approvalPolicy:'on-request'},
    {sandbox:{type:'workspaceWrite'}},{sandbox:{type:'readOnly',networkAccess:true}},
    {thread:{id:'t',ephemeral:false}},{instructionSources:['private-file']}]){
  const s=setup({change})
  await assert.rejects(s.request(),/isolated/)
  assert.equal(s.sent.length,3)
  assert.ok(s.killed())
 }
})
test('refuse approvals, malformed streams, private errors, output overflow and incomplete turns',async()=>{
 for(const after of [
  reply=>reply({method:'requestApproval',id:4}),
  reply=>reply({error:{message:'private'}}),
  (_,c)=>c.stdout.write('bad-json\n'),
  (_,c)=>c.stdout.write('x'.repeat(2000001)),
  reply=>reply({method:'item/completed',params:{threadId:'t',turnId:'u',item:{type:'agentMessage',text:'x'.repeat(110001)}}}),
  reply=>reply({method:'turn/completed',params:{threadId:'t',turn:{id:'u',status:'failed'}}}),
 ]){
  const s=setup({after})
  await assert.rejects(s.request(),/^Error: Local Codex planner failed\. No changes applied\.$/)
  assert.ok(s.killed())
 }
})
test('timeout and abort terminate the subprocess',async()=>{
 const s=setup({after:()=>{},timeoutMs:15})
 await assert.rejects(s.request(),/timed out/)
 assert.ok(s.killed())
 const a=setup({after:()=>{}})
 const controller=new AbortController()
 const request=a.request(controller.signal)
 controller.abort()
 await assert.rejects(request,/cancelled/)
 assert.ok(a.killed())
})

if(process.env.STAGEHAND_ISOLATION_PROBE==='1'){
const {spawn}=require('node:child_process')

let started=false
const fake=(exe,args,opts)=>{
 const c=spawn(exe,args,opts)
 const write=c.stdin.write.bind(c.stdin)
 c.stdin.write=raw=>{
  const msg=JSON.parse(raw)
  if(msg.method==='turn/start'){
   started=true
   console.log('Isolation confirmed; intercepted turn before child write')
   c.kill()
   return true
  }
  console.log('Sending',msg.method)
  return write(raw)
 }
 c.stdout.on('data',b=>{
  for(const line of b.toString().split('\n')){
   try {const m=JSON.parse(line);if(m.error)console.log('error code',m.error.code); if(m.id===2)console.log(m.result?.isolatedDynamicTools,m.result?.thread?.ephemeral,m.result?.sandbox?.type,m.result?.approvalPolicy,m.result?.instructionSources?.length)}catch{}
  }
 })
 return c
}
codexFetch({spawn:fake,timeoutMs:12000})('',{body:JSON.stringify({instructions:'',input:''})}).catch(e=>{if(!started){console.log(e.message);process.exitCode=1}})

}
