'use strict'
// Private, detached support snapshots. Project sharing alone never creates one.
const {createHash,randomBytes,timingSafeEqual}=require('node:crypto')
const projects=require('./projects.cjs')
const ttlDays=7
const valid=v=>typeof v==='string' && /^[A-Za-z0-9_-]{32}$/.test(v)
const digest=v=>createHash('sha256').update(v).digest()
const fail=(status,message)=>{throw Object.assign(new Error(message),{status,reportError:true})}
function check(ok){if(!ok)fail(400,'Invalid report request.')}
const quote=text=>text.split(/\r\n?|\n/).map(line=>'    '+line).join('\n')
function clean(text){
  // The project transcript endpoint already removes URLs and common secrets.
  return text.replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/g,'')
    .replace(/\b[\w.+-]+@[\w.-]+\.[a-z]{2,}\b/gi,'[email]')
    .replace(/\b(?:secret|passphrase|invitation|invite|access[_-]?key)\s*[:=]\s*\S+/gi,'[redacted]')
}

function createHandler(blob,{secret=process.env.STAGEHAND_REPORT_SECRET,now=Date.now}={}){
  const project=projects.createHandler(blob)
  async function authorized(req,action){
    const {id,token,revision}=req.body
    check(valid(id))
    if(!valid(token))fail(403,'An edit link is required.')
    const response={code:200,setHeader(){},status(code){this.code=code;return this},json(data){this.data=data}}
    await project({method:req.method,headers:req.headers,body:{action,id,token,revision}},response)
    if(response.code!==200)fail(response.code,response.data.error)
    if(action==='history' && !response.data.writable)fail(403,'An edit link is required.')
    return response.data
  }
  function staff(h){
    const auth=h.authorization
    if(typeof secret!=='string'||secret.trim().length<32||typeof auth!=='string'||
      !timingSafeEqual(digest(auth),digest('Bearer '+secret)))fail(403,'Staff authorization required.')
  }
  const key=id=>'studio/projects/v1/reports/'+id+'.json'
  async function run(req){
    if(req.method!=='POST')fail(405,'POST required.')
    const h=req.headers
    if(h['content-type']?.split(';')[0].trim().toLowerCase()!=='application/json')fail(415,'JSON required.')
    const body=req.body
    check(body && typeof body==='object' && !Array.isArray(body))
    const {action,id,revision,reportId,format='json'}=body
    const fields=keys=>check(Object.keys(body).every(k=>k==='action'||keys.includes(k)))
    if(action==='preview'||action==='submit'){
      if(typeof secret!=='string'||secret.trim().length<32)fail(503,'Reports are not configured.')
      const submit=action==='submit'
      fields(submit?['id','token','revision','consent','preview']:['id','token','revision'])
      if(submit)check(body.consent===true&&typeof body.preview==='string')
      const data=await authorized(req,'transcript')
      const messages=data.messages.map(t=>({prompt:clean(t.prompt),reply:clean(t.reply)}))
      if(!messages.length)fail(409,'No completed messages to share.')
      const owner=digest(id).toString('hex')
      const preview=digest(JSON.stringify({owner,revision,messages,ttlDays})).toString('base64url')
      if(!submit)return {revision,messages,preview,ttlDays}
      if(body.preview!==preview)fail(409,'Preview the report again before sharing.')
      const reportId=randomBytes(24).toString('base64url')
      const expiresAt=now()+ttlDays*86400000
      const bytes=Buffer.from(JSON.stringify({version:1,owner,revision,messages,expiresAt}))
      await blob.put(key(reportId),bytes,{access:'private',contentType:'application/json',addRandomSuffix:false,allowOverwrite:false})
      return {reportId,expiresAt}
    }
    check(valid(reportId))
    const ownerDelete=action==='delete' && id!==undefined
    if(ownerDelete){
      fields(['id','token','reportId'])
      await authorized(req,'history')
    }else{
      check(action==='download'||action==='delete')
      fields(action==='download'?['reportId','format']:['reportId'])
      check(format==='json'||format==='markdown')
      staff(h)
    }
    const path=key(reportId)
    const item=await blob.get(path,{access:'private',useCache:false})
    if(!item)fail(404,'Report unavailable.')
    const data=await new Response(item.stream).json()
    if(ownerDelete && data.owner!==digest(id).toString('hex'))fail(404,'Report unavailable.')
    if(action==='delete'){
      await blob.del([path])
      return {deleted:true}
    }
    // Enforce expiry even if lazy cleanup fails.
    if(!Number.isSafeInteger(data.expiresAt)||data.expiresAt<=now()){
      try{await blob.del([path])}catch{}
      fail(404,'Report unavailable.')
    }
    const result={version:1,revision:data.revision,expiresAt:data.expiresAt}
    if(format==='markdown')result.markdown=data.messages.map(t=>
      '## User\n\n'+quote(t.prompt)+'\n\n## Stagehand\n\n'+quote(t.reply)).join('\n\n')
    else result.messages=data.messages
    return result
  }
  return async(req,res)=>{
    res.setHeader('Cache-Control','private, no-store')
    res.setHeader('Referrer-Policy','no-referrer')
    try{return res.json(await run(req))}
    catch(e){
      if(e.reportError)return res.status(e.status).json({error:e.message})
      return res.status(500).json({error:'Report storage unavailable.'})
    }
  }
}
module.exports=(req,res)=>createHandler(require('@vercel/blob'))(req,res)
module.exports.createHandler=createHandler
