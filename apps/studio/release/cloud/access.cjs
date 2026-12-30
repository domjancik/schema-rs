// Reuse private Commander invite rows so moving between clients never resets a quota.
const {createHash}=require('node:crypto')
const {gzipSync,gunzipSync}=require('node:zlib')
const {plan}=require('./stagehand.cjs')

function fail(status,message){ throw Object.assign(Error(message),{status,publicError:true}) }
const object=v=>v!==null && typeof v==='object' && !Array.isArray(v)
const conflict='Another draft used this invite. Try again.'
const {route}=require('./providers.cjs')
function draftPayload(body){
  const {prompt,history=[],context,trees=[],editorCommands={},blockCatalog}=body
  if(body.action!==undefined || typeof prompt!=='string'||!prompt.trim()||prompt.length>4000||
     !object(context)||!object(context.permissions)||!Array.isArray(history)||history.length>8||
     (!object(blockCatalog)&&blockCatalog!==undefined)||!object(editorCommands)||!Array.isArray(trees)||Buffer.byteLength(JSON.stringify(body))>1800000||
     JSON.stringify({prompt,history,context}).length>155000)fail(400,'Invalid or oversized Stagehand draft.')
  return {prompt,history,context,trees,editorCommands,blockCatalog}
}
function createHandler(blob,env=process.env,planner=plan){
 async function run({method,headers,body}){
  if(method!=='POST')fail(405,'POST required.')
  const native=!headers.origin && headers['x-stagehand-client']==='desktop'
  if(!native&&(!headers.host||headers.origin!=='https://'+headers.host))fail(403,'Same-origin requests only.')
  if(headers['content-type']?.split(';')[0].trim().toLowerCase()!=='application/json')fail(415,'JSON required.')
  if(!object(body)||!/^[-_a-zA-Z0-9]{32}$/.test(typeof body.invite==='string'?body.invite:''))fail(403,'A Stagehand invite is required.')
  const payload=draftPayload(body),invite=body.invite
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
  if(data.remaining!=='unlimited'){
   if(!Number.isSafeInteger(data.remaining)||data.remaining<1)fail(429,'This invite has no drafts left.')
   await blob.put(path,gzipSync(JSON.stringify({...data,remaining:data.remaining-1})),{
    access:'private',addRandomSuffix:false,contentType:'application/octet-stream',allowOverwrite:true,ifMatch:meta.etag
   })
  }
  try{
    return await planner(payload,settings)
  }catch{
    fail(502,'Stagehand could not finish this draft. Try Local recipes or simplify the request.')
  }
 }
 return async(req,res)=>{
  res.setHeader('Cache-Control','private, no-store')
  try{return res.json(await run(req))}
  catch(e){
   if(e instanceof blob.BlobNotFoundError)return res.status(403).json({error:'Invalid or expired Stagehand invite.'})
   if(e instanceof blob.BlobPreconditionFailedError)return res.status(409).json({error:conflict})
   if(e.publicError)return res.status(e.status).json({error:e.message})
   return res.status(500).json({error:'Stagehand invite service unavailable.'})
  }
 }
}
module.exports=(req,res)=>createHandler(require('@vercel/blob'))(req,res)
module.exports.createHandler=createHandler

module.exports.draftPayload=draftPayload
