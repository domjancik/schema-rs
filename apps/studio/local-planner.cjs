const {timingSafeEqual}=require('node:crypto')
const {plan}=require('./release/cloud/stagehand.cjs')
const {route}=require('./release/cloud/providers.cjs')
const {draftPayload}=require('./release/cloud/access.cjs')

function localPlanner(env,planner=plan){
 const invite=env.STAGEHAND_INVITE
 if(!/^[a-zA-Z0-9_-]{32}$/.test(invite||''))throw Error('Set STAGEHAND_INVITE to a random 32-character local token.')
 const model=env.STAGEHAND_MODEL?.trim()
 const settings=env.STAGEHAND_PROVIDER?.trim()==='codex'
   ? {apiKey:'local',model:model||'default',fetchImpl:require('./release/cloud/codex-provider.cjs').codexFetch({model,executable:env.STAGEHAND_CODEX_EXE})}
   : route(env,true)
 if(!settings)throw Error('Check Stagehand provider settings.')
 let busy=false
 return async function handle(req,res){
   const finish=(code,body)=>res.writeHead(code,{'Content-Type':'application/json','Cache-Control':'no-store'}).end(JSON.stringify(body))
   const host='127.0.0.1:'+req.socket.localPort
   const headers=req.headers
   const native=headers.origin===undefined&&headers['x-stagehand-client']==='desktop'
   if(req.method!=='POST'||headers.host!==host||(!native&&headers.origin!=='http://'+host))
     return finish(403,{error:'Local Studio only.'})
   if(headers['content-type']?.split(';')[0].trim()!=='application/json')return finish(415,{error:'JSON required.'})
   let body,payload
   try{
     const chunks=[]
     let size=0
     for await(const chunk of req){
       if((size+=chunk.length)>1800000)return finish(413,{error:'Draft too large.'})
       chunks.push(chunk)
     }
     body=JSON.parse(Buffer.concat(chunks).toString())
     if(typeof body?.invite!=='string'||Buffer.byteLength(body.invite)!==32||!timingSafeEqual(Buffer.from(invite),Buffer.from(body.invite)))
       return finish(403,{error:'Invalid local Stagehand invite.'})
     payload=draftPayload(body)
   }catch{return finish(400,{error:'Invalid Stagehand request.'})}
   if(busy)return finish(429,{error:'Local planner is busy.'})
   busy=true
   try{return finish(200,await planner(payload,settings))}
   catch{return finish(502,{error:'Local draft failed. Check the configured provider or simplify the request.'})}
   finally{busy=false}
 }
}
module.exports={localPlanner}
