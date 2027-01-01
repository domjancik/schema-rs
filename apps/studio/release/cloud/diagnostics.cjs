// Private hosted turn records. Never persist HTTP requests, headers or raw provider envelopes.
const {randomUUID,createHash}=require('node:crypto')
const {gzipSync,gunzipSync}=require('node:zlib')
const prefix='stagehand/diagnostics/v1/'
const ttl=30*86400000
const max=9999999999999
const format=/^(\d{13})-([a-f0-9]{16})-([a-f0-9]{32})-(\d{3})-(\d+)-(\d+)-(answer|proposal|failed|inspection)\.gz$/
function summary(key){
 const m=format.exec(key)
 if(!m)return null
 return {key,at:max-Number(m[1]),session:m[2],trace:m[3],status:+m[4],ms:+m[5],calls:+m[6],outcome:m[7]}
}
function sanitize(input,secrets){
 function mask(s){
  for(const secret of secrets)if(secret)s=s.replaceAll(secret,'[removed]')
  return s.replace(/(?:https?:\/\/|data:|#(?:project|edit|invite)=)\S+|Bearer\s+\S+|[\w.+-]+@[\w.-]+|(?:sk-|[A-Za-z0-9_-]{28})[a-zA-Z0-9_-]+|(?:password|token|admin.?code|api.?key|invite)\s*[:=]\s*\S+/gi,'[removed]')
 }
 function walk(v,n){
  if(n>64)return '[depth limit]'
  if(typeof v==='string')return mask(v)
  if(Array.isArray(v))return v.map(x=>walk(x,n+1))
  if(v&&typeof v==='object')return Object.fromEntries(Object.entries(v)
   .filter(([k])=>! /^(invite|edit|token|secret|password|authorization|adminCode|apiKey|cookie|bundle|resources|files|credentials)$/i.test(k))
   .map(([k,x])=>[mask(k),walk(x,n+1)]))
  return v
 }
 return walk(input,0)
}
function begin(session,model,env){
 const record={version:1,at:Date.now(),trace:randomUUID().replaceAll('-',''),
  session:createHash('sha256').update(session).digest('hex').slice(0,16),
  model,build:env.VERCEL_DEPLOYMENT_ID,stage:'invite',responses:[]}
 return record
}
async function save(blob,d,status,secrets){
 const ms=Date.now()-d.at
 const outcome=d.metrics?.outcome||(status===200?'answer':'failed')
 const key=[max-d.at,d.session,d.trace,status,ms,d.metrics?.calls||0,outcome].join('-')+'.gz'
 const meta=summary(key)
 if(!meta)throw Error('Invalid trace')
 const clean=sanitize({model:d.model,payload:d.payload,result:d.result,reason:d.reason},secrets)
 clean.responses=d.responses.map(r=>{
  try{return {...r,text:JSON.stringify(sanitize(JSON.parse(r.text),secrets))}}
  catch{return sanitize(r,secrets)}
 })
 const raw=JSON.stringify({...meta,...clean,build:d.build,version:1,stage:d.stage,metrics:d.metrics})
 if(Buffer.byteLength(raw)>3800000)throw Error('Oversized trace')
 await blob.put(prefix+key,gzipSync(raw),{access:'private',contentType:'application/octet-stream',allowOverwrite:false,addRandomSuffix:false})
}
async function read(blob,body){
 const cutoff=Date.now()-ttl
 if(body.action==='diagnostics'){
  const cursor=body.cursor
  if(cursor!==undefined&&(typeof cursor!=='string'||cursor.length>2048))return null
  const r=await blob.list({prefix,limit:100,cursor})
  const rows=r.blobs.filter(b=>b.pathname.startsWith(prefix)).map(b=>summary(b.pathname.slice(prefix.length))).filter(s=>s&&s.at>cutoff)
  return {rows,cursor:r.hasMore?r.cursor:undefined}
 }
 const s=typeof body.key==='string'&&summary(body.key)
 if(!s||s.at<=cutoff)return null
 const r=await blob.get(prefix+s.key,{access:'private',useCache:false})
 if(!r)return null
 return JSON.parse(gunzipSync(await new Response(r.stream).arrayBuffer(),{maxOutputLength:3800000}))
}
async function prune(blob,now=Date.now()){
 let cursor,removed=0
 do{
  const page=await blob.list({prefix,limit:1000,cursor})
  const keys=page.blobs.map(b=>b.pathname).filter(k=>{
   const item=k.startsWith(prefix)&&summary(k.slice(prefix.length))
   return item&&item.at<=now-ttl
  })
  if(keys.length){await blob.del(keys);removed+=keys.length}
  cursor=page.hasMore?page.cursor:undefined
 }while(cursor)
 return removed
}
async function cleanup(req,res){
 res.setHeader('Cache-Control','no-store')
 if(req.method!=='GET'||req.headers['user-agent']!=='vercel-cron/1.0')return res.status(404).end()
 if(process.env.CRON_SECRET&&req.headers.authorization!=='Bearer '+process.env.CRON_SECRET)return res.status(403).end()
 try{await prune(require('@vercel/blob'));return res.status(204).end()}
 catch{return res.status(500).end()}
}
module.exports={begin,save,read,prune,cleanup}
