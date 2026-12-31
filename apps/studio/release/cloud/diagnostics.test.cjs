const test=require('node:test')
const assert=require('node:assert/strict')
const {gzipSync}=require('node:zlib')
const {randomUUID}=require('node:crypto')
const {plan}=require('./stagehand.cjs')
const {replay}=require('./replay.cjs')
const {prune}=require('./diagnostics.cjs')
const env={OPENAI_API_KEY:'key-12345',COMMANDER_ADMIN_CODE:'private-code-1234',STAGEHAND_RECORDING:'30'}
const invite='i'.repeat(32),code=env.COMMANDER_ADMIN_CODE
const session=randomUUID()
function fixture(status=200){
 const files=new Map()
 const blob={
  BlobNotFoundError:class extends Error{},BlobPreconditionFailedError:class extends Error{},
  head:async()=>({etag:'original'}),
  get:async key=>({stream:key.startsWith('invites/')?gzipSync(JSON.stringify({remaining:'unlimited',expires:Date.now()+100000})):files.get(key)}),
  async put(key,b,opts){assert.equal(opts.access,'private');assert.equal(opts.allowOverwrite,false);files.set(key,b)},
  list:async()=>({blobs:[...files.keys()].map(pathname=>({pathname}))}),
  del:async keys=>keys.forEach(k=>files.delete(k))
 }
 const access=require('./access.cjs').createHandler(blob,env,(payload,opts)=>plan(payload,{...opts,fetchImpl:async()=>({
  ok:status===200,status,json:async()=>({status:'completed',usage:{input_tokens:220,output_tokens:10},
  output:[{type:'message',content:[{type:'output_text',text:JSON.stringify({actions:[],reply:'Blue lamp'})}]}]})
 })}))
 const admin=require('./invites.cjs').createHandler(blob,env)
 async function call(handler,body,headers={}){
  const res={code:200,setHeader(){},status(n){this.code=n;return this},json(data){this.data=data}}
  await handler({method:'POST',headers:{host:'test.local',origin:'https://test.local','content-type':'application/json',...headers},body},res)
  return res
 }
 const draft={invite,prompt:'Blue lamp '+invite+' '+code+' https://test.local/#edit=private',context:{permissions:{lighting:true},token:'hidden'},apiKey:'hidden'}
 return {files,blob,send:header=>call(access,draft,{'x-stagehand-recording':header}),read:(action,key,password=code)=>call(admin,{action,key,code:password})}
}
for(const status of [200,429])test('record, isolate and replay provider '+status,async()=>{
 const f=fixture(status)
 assert.equal((await f.send()).code,428)
 assert.equal(f.files.size,0)
 assert.equal((await f.send(session)).code,status===200?200:502)
 assert.equal((await f.read('diagnostics',null,'wrong')).code,403)
 const {rows}= (await f.read('diagnostics')).data
 assert.equal(rows.length,1)
 assert.equal(rows[0].calls,1)
 const key=rows[0].key
 assert.equal((await f.read('trace',key,'wrong')).code,403)
 assert.equal((await f.read('trace','../other')).code,404)
 const d=(await f.read('trace',key)).data
 for(const sensitive of [invite,session,code,env.OPENAI_API_KEY,'hidden','https://'])assert(!JSON.stringify(d).includes(sensitive))
 assert.equal(d.responses[0].status,status)
 assert.equal((await replay(d)).matched,true)
 assert.equal(await prune(f.blob),0)
 assert.equal(await prune(f.blob,Date.now()+31*86400000),1)
 assert.equal(f.files.size,0)
})
test('recording outages do not lose a model reply',async()=>{
 const f=fixture()
 f.blob.put=async()=>{throw Error('offline')}
 assert.equal((await f.send(session)).data.reply,'Blue lamp')
})
