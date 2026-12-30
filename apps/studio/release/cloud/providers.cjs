// Routing comes exclusively from the server environment. Never reuse OpenAI
// credentials for another host or automatically fail over to a second service.
function route(env,local=false,send=globalThis.fetch){
 const kind=env.STAGEHAND_PROVIDER?.trim()||'openai'
 const model=env.STAGEHAND_MODEL?.trim()||'gpt-6.3-astra'
 if(kind!=='responses'&&kind!=='openai')return null
 const apiKey=(kind==='responses'?env.STAGEHAND_API_KEY:env.OPENAI_API_KEY)?.trim()
 if(!apiKey||apiKey==='REPLACE_ME')return null
 if(kind==='openai')return {apiKey,model}
 if(!env.STAGEHAND_MODEL?.trim())return null
 let endpoint
 try{endpoint=new URL(env.STAGEHAND_ENDPOINT)}catch{return null}
 if(endpoint.username||endpoint.password||endpoint.search||endpoint.hash)return null
 if(endpoint.protocol!=='https:'&&!(local&&endpoint.protocol==='http:'&&endpoint.hostname==='127.0.0.1'))return null
 return {apiKey,model,fetchImpl:(_,opts)=>send(endpoint.href,{...opts,redirect:'error'})}
}
module.exports={route}
