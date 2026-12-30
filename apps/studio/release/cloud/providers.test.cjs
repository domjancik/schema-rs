const test=require('node:test')
const assert=require('node:assert/strict')
const {route}=require('./providers.cjs')
const {localPlanner}=require('../../local-planner.cjs')
const serve=require('../../serve.cjs')
const invite='example_'.repeat(4)
const env={STAGEHAND_INVITE:invite,OPENAI_API_KEY:'example',STAGEHAND_MODEL:'chosen'}
test('deploy config selects model and credentials without implicit fallback',()=>{
 assert.equal(route(env).model,'chosen')
 assert.equal(route({...env,STAGEHAND_PROVIDER:'codex'}),null)
 assert.equal(route({...env,STAGEHAND_PROVIDER:'unknown'}),null)
 assert.equal(route({...env,STAGEHAND_PROVIDER:'responses',STAGEHAND_ENDPOINT:'https://example.com/responses'}),null)
 assert.equal(route({...env,STAGEHAND_PROVIDER:'responses',STAGEHAND_ENDPOINT:'http://example.com/responses',STAGEHAND_API_KEY:'test'}),null)
})
test('custom Responses endpoint uses only dedicated key and refuses redirects',async()=>{
 let seen
 const r=route({...env,STAGEHAND_PROVIDER:'responses',STAGEHAND_ENDPOINT:'http://127.0.0.1:1234/v1/responses',STAGEHAND_API_KEY:'dedicated'},true,(url,opts)=>{seen={url,opts}})
 assert.equal(r.apiKey,'dedicated')
 await r.fetchImpl('ignored',{})
 assert.equal(seen.url,'http://127.0.0.1:1234/v1/responses')
 assert.equal(seen.opts.redirect,'error')
})
test('local planner checks host, origin and invite, strips routing fields, supports native and browser',async t=>{
 let calls=0
 const server=serve(0,undefined,localPlanner(env,async(payload,settings)=>{
   calls++
   assert.equal(settings.model,'chosen')
   assert.equal(payload.model,undefined)
   assert.equal(payload.invite,undefined)
   return {reply:'ok',actions:[]}
 }))
 t.after(()=>server.close())
 await require('node:events').once(server,'listening')
 const origin='http://127.0.0.1:'+server.address().port
 const request=(headers={},patch={})=>fetch(origin+'/api/stagehand',{method:'POST',headers:{'content-type':'application/json',origin,...headers},body:JSON.stringify({invite,model:'spoof',prompt:'test',context:{permissions:{}},...patch})})
 assert.equal((await request({origin:'https://invalid.test'})).status,403)
 assert.equal((await request({},{invite:'x'.repeat(32)})).status,403)
 assert.equal((await request({},{context:null})).status,400)
 assert.equal((await request()).status,200)
 const native=await fetch(origin+'/api/stagehand',{method:'POST',headers:{'content-type':'application/json','x-stagehand-client':'desktop'},body:JSON.stringify({invite,prompt:'test',context:{permissions:{}}})})
 assert.equal(native.status,200)
 assert.equal(calls,2)
})
