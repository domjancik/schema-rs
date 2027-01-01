// Reuse private Commander invite rows so moving between clients never resets a quota.
const {createHash}=require('node:crypto')
const {gzipSync,gunzipSync}=require('node:zlib')
const {plan}=require('./stagehand.cjs')
const diagnostics=require('./diagnostics.cjs')

function fail(status,message){ throw Object.assign(Error(message),{status,publicError:true}) }
const object=v=>v!==null && typeof v==='object' && !Array.isArray(v)
const conflict='Another draft used this invite. Try again.'
const {route}=require('./providers.cjs')
function draftPayload(body){
  const {prompt,history=[],context,trees=[],editorCommands={},blockCatalog,savedCatalog}=body
  if(body.action!==undefined || typeof prompt!=='string'||!prompt.trim()||prompt.length>4000||
     !object(context)||!object(context.permissions)||!Array.isArray(history)||history.length>8||
     (savedCatalog!==undefined&&(!object(savedCatalog)||!Array.isArray(savedCatalog.items)||Buffer.byteLength(JSON.stringify(savedCatalog))>150000||
       savedCatalog.items.some(i=>!object(i)||typeof i.id!=='string'||!Array.isArray(i.uses)||!Array.isArray(i.fields)||
        i.uses.some(t=>!object(t)||typeof t.fixture!=='string')||i.fields.some(f=>!object(f)))))||
     (!object(blockCatalog)&&blockCatalog!==undefined)||!object(editorCommands)||!Array.isArray(trees)||Buffer.byteLength(JSON.stringify(body))>1800000||
     JSON.stringify({prompt,history,context}).length>155000)fail(400,'Invalid or oversized Stagehand draft.')
  return {prompt,history,context,trees,editorCommands,blockCatalog,...(savedCatalog===undefined?{}:{savedCatalog})}
}
function createHandler(blob,env=process.env,planner=plan){
 async function run({method,headers,body},state){
  if(method!=='POST')fail(405,'POST required.')
  const native=!headers.origin && headers['x-stagehand-client']==='desktop'
  if(!native&&(!headers.host||headers.origin!=='https://'+headers.host))fail(403,'Same-origin requests only.')
  if(headers['content-type']?.split(';')[0].trim().toLowerCase()!=='application/json')fail(415,'JSON required.')
  if(!object(body)||!/^[-_a-zA-Z0-9]{32}$/.test(typeof body.invite==='string'?body.invite:''))fail(403,'A Stagehand invite is required.')
  const payload=draftPayload(body),invite=body.invite
  const session=headers['x-stagehand-recording']
  if(env.STAGEHAND_RECORDING==='30'&&!/^[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}$/.test(session||''))
   fail(428,'Reload Studio to review the hosted chat recording notice.')
  const settings=route(env)
  if(!settings||!(env.COMMANDER_ADMIN_CODE?.trim().length>=12))fail(503,'Stagehand AI is waiting for host configuration.')
  const path='invites/'+createHash('sha256').update(invite).digest('hex')+'.bin'
  const meta=await blob.head(path)
  // Compare storage revisions. HTTP tags may describe a compressed representation.
    const row=await blob.get(path,{access:'private',useCache:false})
  if(!row)fail(403,'Invalid or expired Stagehand invite.')
  if(!meta?.etag||(await blob.head(path)).etag!==meta.etag)fail(409,conflict)
  const data=JSON.parse(gunzipSync(await new Response(row.stream).arrayBuffer(),{maxOutputLength:8192}))
  if(!Number.isSafeInteger(data.expires)||data.expires<=Date.now())fail(403,'Invalid or expired Stagehand invite.')
  if(data.remaining!=='unlimited'&&(!Number.isSafeInteger(data.remaining)||data.remaining<1))fail(429,'This invite has no drafts left.')
  if(env.STAGEHAND_RECORDING==='30'){
   const d=state.record=diagnostics.begin(session,settings.model,env)
   d.stage='quota'
   state.secrets=[invite,settings.apiKey,env.COMMANDER_ADMIN_CODE.trim()]
   settings.onMetrics=m=>{d.metrics=m}
   settings.onResponse=r=>{d.responses.push(r)}
  }
  if(data.remaining!=='unlimited'){
   await blob.put(path,gzipSync(JSON.stringify({...data,remaining:data.remaining-1})),{
    access:'private',addRandomSuffix:false,contentType:'application/octet-stream',allowOverwrite:true,ifMatch:meta.etag
   })
  }
  try{
    if(state.record)Object.assign(state.record,{stage:'planner',payload})
    const result=await planner(payload,settings)
    if(state.record)Object.assign(state.record,{stage:'complete',result})
    return result
  }catch(e){
    if(state.record)state.record.reason=e.name==='TimeoutError'?'timeout':
      /^(Too many actions|Invalid |Incomplete |Unsupported |Inspection limit|Too much context|AI service unavailable|Builder is disabled|Enable Scene)/.test(e.message)
       ?e.message.slice(0,160):'planner failure'
    fail(502,'Stagehand could not finish this draft. Try Local recipes or simplify the request.')
  }
 }
 return async(req,res)=>{
  res.setHeader('Cache-Control','private, no-store')
  const state={}
  async function finish(status,data){
   const d=state.record
   if(d){
    res.setHeader('X-Stagehand-Trace',d.trace)
    try{await diagnostics.save(blob,d,status,state.secrets)}
    catch{console.error('Stagehand recording failed',d.trace)}
   }
   if(status>=500)console.error('Stagehand request failed',status,d?.stage||'access',d?.trace||'')
   return res.status(status).json(data)
  }
  try{return finish(200,await run(req,state))}
  catch(e){
   if(e instanceof blob.BlobNotFoundError)return finish(403,{error:'Invalid or expired Stagehand invite.'})
   if(e instanceof blob.BlobPreconditionFailedError)return finish(409,{error:conflict})
   if(e.publicError)return finish(e.status,{error:e.message})
   return finish(500,{error:'Stagehand invite service unavailable.'})
  }
 }
}
module.exports=(req,res)=>createHandler(require('@vercel/blob'))(req,res)
module.exports.createHandler=createHandler

module.exports.draftPayload=draftPayload
