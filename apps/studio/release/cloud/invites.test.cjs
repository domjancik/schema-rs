const test=require('node:test')
const assert=require('node:assert/strict')
const {gunzipSync}=require('node:zlib')
const {createHandler}=require('./invites.cjs')
const setup=require('./test-store.cjs')

const code='local-admin-test'
const env={COMMANDER_ADMIN_CODE:code,OPENAI_API_KEY:'local-provider-test'}
const issue={action:'invite',code}
const admin=(store,settings=env)=>store.requestFor(createHandler(store.blob,settings))

test('Stagehand issues independent seven-day grants with private, Classic-readable quota rows',async()=>{
  const store=setup(),manage=admin(store)
  for(const limit of [undefined,51,Number.MAX_SAFE_INTEGER,'unlimited']){
    const before=Date.now()
    const result=await manage(limit===undefined?issue:{...issue,limit})
    assert.equal(result.code,200)
    const {invite,remaining,expires}=result.data
    assert.match(invite,/^[-_a-zA-Z0-9]{32}$/)
    assert.equal(remaining,limit??50)
    const week=7*86400000
    assert.ok(expires>=before+week && expires<=Date.now()+week)
    assert.deepEqual(result.data,{invite,remaining,expires})
    const key='invites/'+require('node:crypto').createHash('sha256').update(invite).digest('hex')+'.bin'
    assert.deepEqual(JSON.parse(gunzipSync(store.objects.get(key).bytes)),{remaining,expires})
  }
  assert.equal(store.objects.size,4)
})

test('Invite administration requires a configured host, same-origin browser and administrator',async()=>{
  const store=setup(),manage=admin(store)
  for(const settings of [{...env,OPENAI_API_KEY:'REPLACE_ME'},{COMMANDER_ADMIN_CODE:code},
    {...env,COMMANDER_ADMIN_CODE:'too-short'},{...env,COMMANDER_ADMIN_CODE:'REPLACE_ME'}]){
    assert.equal((await admin(store,settings)(issue)).code,503)
  }
  for(const body of [issue,{action:'revoke',code,invite:'r'.repeat(32)}]){
    assert.equal((await manage(body,{},'GET')).code,405)
    assert.equal((await manage(body,{'content-type':'text/plain'})).code,415)
    for(const headers of [{origin:'https://other.test'},{origin:'http://studio.test'},
      {origin:undefined,'x-stagehand-client':'desktop'}]){
      assert.equal((await manage(body,headers)).code,403)
    }
    const denied=await manage({...body,code:'wrong-admin-code'})
    assert.equal(denied.code,403)
    for(const secret of [code,'wrong-admin-code',env.OPENAI_API_KEY,'r'.repeat(32)])
      assert.ok(!JSON.stringify(denied.data).includes(secret))
  }
  for(const limit of [null,0,-1,0.5,Number.MAX_SAFE_INTEGER+1,'50',false])
    assert.equal((await manage({...issue,limit})).code,400)
  for(const invite of [null,'i'.repeat(31),'i'.repeat(33),'https://studio.test/#invite='+'i'.repeat(32)])
    assert.equal((await manage({action:'revoke',code,invite})).code,400)
  assert.equal(store.objects.size,0)
})

test('Revocation survives a concurrent quota write, without needing a configured provider',async()=>{
  const store=setup(),manage=admin(store)
  const {invite}=(await manage(issue)).data
  const other=(await manage(issue)).data.invite
  const revoke=admin(store,{COMMANDER_ADMIN_CODE:code})
  const cancel={action:'revoke',invite,code}
  let calls=0
  const request=store.requestFor(require('./access.cjs').createHandler(store.blob,env,
    async()=>{calls++;return {actions:[]}}))
  const draft=async invite=>(await request({invite,prompt:'Draft',context:{permissions:{}}})).code
  // Pause the next write after reading its revision. Exercise both orderings.
  async function race(first,second){
    const put=store.blob.put
    let started,resume
    const writing=new Promise(resolve=>{started=resolve})
    const paused=new Promise(resolve=>{resume=resolve})
    store.blob.put=async(...args)=>{
      store.blob.put=put
      started()
      await paused
      return put(...args)
    }
    const delayed=first()
    await writing
    const winner=await second()
    resume()
    return [await delayed,winner]
  }
  const expire=async invite=>(await revoke({...cancel,invite})).code
  assert.deepEqual(await race(()=>draft(invite),()=>expire(invite)),[409,200])
  assert.equal(await draft(invite),403)
  assert.equal(calls,0)
  assert.deepEqual(await race(()=>expire(other),()=>draft(other)),[409,200])
  assert.equal(calls,1)
  assert.equal(await draft(other),200)
  assert.equal(await expire(other),200)
  assert.equal(await draft(other),403)
  assert.equal(calls,2)
})
