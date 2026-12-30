const test=require('node:test')
const assert=require('node:assert/strict')
const {gzipSync,gunzipSync}=require('node:zlib')
const {createHash}=require('node:crypto')
const {createHandler}=require('./access.cjs')
const invite='test'.repeat(8)
const env={COMMANDER_ADMIN_CODE:'local fixture',OPENAI_API_KEY:'unit-test'}
function studio(remaining=1,expires=Date.now()+60000){
 let used=0,version=1,data={remaining,expires},last
 const path='invites/'+createHash('sha256').update(invite).digest('hex')+'.bin'
 class Missing extends Error{}
 class Conflict extends Error{}
 const blob={
  BlobNotFoundError:Missing,BlobPreconditionFailedError:Conflict,
  async head(key){if(key!==path)throw new Missing();return {etag:'v'+version}},
  async get(key,opts){
   assert.equal(opts.access,'private');assert.equal(opts.useCache,false)
   return {stream:gzipSync(JSON.stringify(data)),blob:{etag:'v'+version}}
  },
  async put(key,body,opts){
   assert.equal(opts.access,'private');assert.equal(key,path)
   if(opts.ifMatch!=='v'+version)throw new Conflict()
   version++
   data=JSON.parse(gunzipSync(body))
  }
 }
 async function planner(payload,settings){
  assert.equal(settings.model,'gpt-6.3-astra')
  assert.equal(payload.invite,undefined)
  last=payload
  used++
  return {actions:[],reply:'ready'}
 }
 const serve=createHandler(blob,env,planner)
 async function request(change={},headers={}){
  const res={code:200,setHeader(){},json(v){this.body=v},status(n){this.code=n;return this}}
  const req={method:'POST',headers:{'content-type':'application/json',host:'local.test',origin:'https://local.test',...headers},body:{invite,prompt:'read the draft',context:{permissions:{lighting:true}},...change}}
  await serve(req,res)
  return res
 }
 return {request,remaining:()=>data.remaining,used:()=>used,last:()=>last}
}
test('authorized catalog reaches the planner without consuming a draft on malformed input',async()=>{
 const s=studio()
 const blockCatalog={'Create.Value.Trigger':{defaults:{Interval:2}}}
 assert.equal((await s.request({blockCatalog:[]})).code,400)
 assert.equal((await s.request({blockCatalog})).code,200)
 assert.deepEqual(s.last().blockCatalog,blockCatalog)
 assert.equal(s.remaining(),0)
})
test('authorized Studio command labels reach the planner without unrelated request fields',async()=>{
 const s=studio()
 const editorCommands={keyinsert:'Add input to selected Block'}
 assert.equal((await s.request({editorCommands,privateNote:'stay local'})).code,200)
 assert.deepEqual(s.last().editorCommands,editorCommands)
 assert.equal(s.last().privateNote,undefined)
})
test('private legacy grants support bounded and unlimited usage',async()=>{
 for(const limit of [1,200,'unlimited']){
  const s=studio(limit)
  const response=await s.request()
  assert.equal(response.code,200)
  assert.equal(response.body.reply,'ready')
  assert.equal(s.remaining(),limit==='unlimited'?limit:limit-1)
  if(limit===1)assert.equal((await s.request()).code,429)
 }
})
test('concurrent requests cannot overspend a single grant',async()=>{
 const s=studio()
 const outcomes=await Promise.all([s.request(),s.request()])
 assert.deepEqual(outcomes.map(x=>x.code).sort(),[200,409])
 assert.equal(s.used(),1)
})
test('admin, malformed input and wrong-origin calls cannot invoke the provider',async()=>{
 const s=studio()
 for(const body of [{invite:null},{invite:'x'.repeat(32)},{action:'invite',code:env.COMMANDER_ADMIN_CODE},{prompt:''},{context:null},{editorCommands:[]}]){
  assert.ok((await s.request(body)).code>=400)
 }
 assert.equal((await s.request({},{origin:'https://elsewhere.test'})).code,403)
 assert.equal((await studio(1,Date.now()-100).request()).code,403)
 assert.equal(s.used(),0)
 assert.equal(s.remaining(),1)
})
