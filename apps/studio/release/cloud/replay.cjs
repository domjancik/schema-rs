// Run only the server planner with saved model outputs. No remote provider or Studio writes.
const {plan}=require('./stagehand.cjs')
const {isDeepStrictEqual}=require('node:util')
async function replay(turn){
 if(turn.version!==1||!turn.payload||!Array.isArray(turn.responses))throw Error('Expected a planner recording')
 let calls=0,metrics,result,failed=false
 try{
  result=await plan(turn.payload,{apiKey:'offline',model:turn.model,onMetrics:m=>{metrics=m},
   fetchImpl:async()=>{
    const r=turn.responses[calls++]
    if(!r)throw Error('No recorded provider response')
    return {ok:r.status===200,status:r.status,json:async()=>({status:r.completed?'completed':'incomplete',
      output:[{type:'message',content:[{type:'output_text',text:r.text}]}]})}
   }})
 }catch{failed=true}
 return {calls,failed,metrics,matched:calls===turn.responses.length&&
  (failed?turn.status===502&&calls>0:isDeepStrictEqual(result,turn.result))}
}
if(require.main===module)replay(JSON.parse(require('node:fs').readFileSync(process.argv[2],'utf8'))).then(r=>{
 console.log(JSON.stringify(r,null,2));if(!r.matched)process.exitCode=1
}).catch(()=>{console.error('Invalid replay file');process.exitCode=1})
module.exports={replay}
