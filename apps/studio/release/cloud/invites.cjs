// Administrator-only endpoint. Never forward credentials to the planning service.
const {createHash,randomBytes,timingSafeEqual}=require('node:crypto')
const {gzipSync}=require('node:zlib')
const digest=value=>createHash('sha256').update(value).digest()
const path=invite=>'invites/'+digest(invite).toString('hex')+'.bin'
const options={access:'private',addRandomSuffix:false,contentType:'application/octet-stream'}
const fail=(status,message)=>{throw Object.assign(Error(message),{status,publicError:true})}
function createHandler(blob,env=process.env){
  async function run({method,headers,body}){
    if(method!=='POST')fail(405,'POST required.')
    if(!headers.host||headers.origin!=='https://'+headers.host)fail(403,'Same-origin requests only.')
    if(headers['content-type']?.split(';')[0].trim().toLowerCase()!=='application/json')fail(415,'JSON required.')
    const admin=env.COMMANDER_ADMIN_CODE?.trim()
    if(!admin||admin.length<12||admin==='REPLACE_ME')fail(503,'Stagehand invites are not configured.')
    const {code,action,limit=50,invite}=body||{}
    if(typeof code!=='string'||code.length>512||!timingSafeEqual(digest(code),digest(admin)))
      fail(403,'Invalid administrator code.')
    if(action==='diagnostics'||action==='trace'){
      const result=await require('./diagnostics.cjs').read(blob,body)
      if(!result)fail(404,'Recording unavailable.')
      return result
    }
    if(action==='revoke'){
      if(typeof invite!=='string'||!/^[-_a-zA-Z0-9]{32}$/.test(invite))fail(400,'Enter a valid AI invite.')
      // Both readers reject an expired row. A concurrent quota update cannot
      // resurrect the invite because both writes require the current ETag.
      const key=path(invite)
      const current=await blob.head(key)
      if(!current?.etag)fail(404,'Invite not found.')
      await blob.put(key,gzipSync(JSON.stringify({expires:0,remaining:0})),
        {...options,allowOverwrite:true,ifMatch:current.etag})
      return {revoked:true}
    }
    if(action!=='invite')fail(400,'Unknown invite action.')
    const provider=require('./providers.cjs').route(env)
    if(!provider)fail(503,'Stagehand AI is not configured.')
    if(limit!=='unlimited'&&(!Number.isSafeInteger(limit)||limit<1))fail(400,'Choose a positive whole number or Unlimited.')
    const token=randomBytes(24).toString('base64url')
    const row={expires:Date.now()+7*86400000,remaining:limit}
    await blob.put(path(token),gzipSync(JSON.stringify(row)),{...options,allowOverwrite:false})
    return {invite:token,...row}
  }
  return async(req,res)=>{
    res.setHeader('Cache-Control','private, no-store')
    res.setHeader('Referrer-Policy','no-referrer')
    try{return res.json(await run(req))}
    catch(e){
      if(e instanceof blob.BlobNotFoundError)return res.status(404).json({error:'Invite not found.'})
      if(e instanceof blob.BlobPreconditionFailedError)return res.status(409).json({error:'Invite changed. Try again.'})
      if(e.publicError)return res.status(e.status).json({error:e.message})
      return res.status(500).json({error:'Invite service unavailable.'})
    }
  }
}
module.exports=(req,res)=>createHandler(require('@vercel/blob'))(req,res)
module.exports.createHandler=createHandler
