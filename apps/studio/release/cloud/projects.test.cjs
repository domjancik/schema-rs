const {test} = require('node:test')
const assert = require('node:assert/strict')
const setup = require('./test-store.cjs')
function sample() {
  return {name:'Stage',extensions:{future:{version:8,data:[1,2]}},bundle:{version:2,assets:{},plugins:{generation:0,packages:{}},resources:{'a/light.dat':[255,0]},
    project:{name:'Stage',version:2,fixtures:[{id:'wash'}],content:{wash:[null]},authoring:{version:1,custom:{n:5}},
      output:{enabled:false,target:'192.168.1.1:6454',fps:30,device:'serial',destinations:{strip:{target:'192.168.1.2:6454',channels_per_universe:510}}}}}}
}

test('a delayed read after creation or overwrite never repeats a write or changes its base',async()=>{
  const api=setup(),creationKey='z'.repeat(32),document=sample()
  const {id,token,rev}=(await api({action:'create',creationKey,document})).data
  const {get,head}=api.blob
  let attempts=0
  api.blob.head=async key=>{
    if(!attempts++)throw new api.blob.BlobNotFoundError()
    return head(key)
  }
  assert.equal((await api({action:'recover',creationKey})).data.rev,rev)
  api.blob.head=head
  const save={action:'save',id,token,base:rev,document}
  const next=await api(save)
  assert.equal(next.code,200)
  attempts=0
  api.blob.get=async(...args)=>{
    if(!attempts++)throw Error('Transient read failure')
    return get(...args)
  }
  assert.equal((await api(save)).code,409)
  assert.equal(attempts,2)
  const current=(await api({action:'history',id,token})).data
  assert.deepEqual(current.history.map(r=>r.rev),[next.data.rev,rev])
})

test('creation receipt expires five minutes after publishing',async t=>{
  const api=setup(),creationKey='x'.repeat(32)
  const first=await api({action:'create',creationKey,document:sample()})
  const published=first.data.history[0].date
  t.mock.method(Date,'now',()=>published+300001)
  assert.equal((await api({action:'recover',creationKey})).code,404)
  const {id,token}=first.data
  assert.equal((await api({action:'history',id,token})).data.writable,true)
})

test('creation receipt only recovers its published first version with current editing access',async()=>{
  const api=setup(),document=sample(),creationKey='r'.repeat(32)
  const recover={action:'recover',creationKey}
  assert.equal((await api(recover)).code,404)
  const create={action:'create',creationKey,document}
  const first=await api(create)
  assert.equal(first.code,200)
  const {id,token,rev}=first.data
  assert.deepEqual((await api(recover)).data,first.data)
  assert.equal(api.objects.size,2)
  for(const item of api.objects.values()){
    const raw=require('node:zlib').gunzipSync(item.bytes).toString()
    assert(!raw.includes(creationKey) && !raw.includes(token))
  }
  assert.equal((await api({...recover,creationKey:id})).code,404)
  assert.equal((await api({...recover,creationKey:token})).code,404)
  assert.equal((await api({...recover,id})).code,400)
  assert.equal((await api({...create,creationKey:'bad'})).code,400)
  assert.equal((await api({...create,token})).code,400)
  assert.equal((await api(create)).code,409)
  assert.deepEqual((await api(recover)).data,first.data)
  assert.equal((await api({action:'rotate',id,token,base:rev})).code,200)
  assert.equal((await api(recover)).code,404)
  const other={...create,creationKey:'s'.repeat(32)}
  const second=(await api(other)).data
  assert.notEqual(second.id,id)
  assert.equal((await api({action:'save',id:second.id,token:second.token,base:second.rev,document})).code,200)
  assert.equal((await api({...recover,creationKey:other.creationKey})).code,404)
})

test('unfinished attachment uploads cannot be recovered as saved projects',async()=>{
  const api=setup(),document=sample(),creationKey='m'.repeat(32)
  document.bundle.resources={}
  const recover={action:'recover',creationKey}
  const {id,token,upload}=(await api({action:'create',document,creationKey,files:[['a',1]]})).data
  assert.equal((await api(recover)).code,404)
  const ticket={id,token,upload}
  assert.equal((await api({...ticket,action:'upload',index:0,data:'AQ=='})).code,200)
  assert.equal((await api(recover)).code,404)
  const published=await api({...ticket,action:'publish',document})
  assert.equal(published.code,200)
  assert.deepEqual((await api(recover)).data,{...published.data,token})
})

test('Classic view access reads just the selected version as a separate project',async()=>{
  const id='a'.repeat(32),rev='b'.repeat(32)
  const old={...sample(),name:'Old',scene:{parts:[],token:'removed'},invite:'removed',
    commander:{messages:[{role:'user',text:'hello'}],effects:[],token:'removed'}}
  const api=setup(()=>false,{id,hash:'removed',versions:[
    {rev:'c'.repeat(32),document:{...old,name:'Latest'}},{rev,document:old}]})
  const request={action:'classic',id,revision:rev}
  const {code,data}=await api(request)
  assert.equal(code,200)
  assert.deepEqual(Object.keys(data),['classic'])
  assert.equal(data.classic.name,'Old')
  assert.deepEqual(data.classic.commander.messages,old.commander.messages)
  assert.equal(data.classic.bundle.project.output.target,'127.0.0.1:6454')
  assert.doesNotMatch(JSON.stringify(data),/removed|192\.168|Latest/)
  assert.equal((await api({action:'classic',id})).data.classic.name,'Latest')
  const link={action:'open',id,token:'e'.repeat(32),classicFallback:true}
  assert.deepEqual((await api(link)).data,(await api({action:'classic',id})).data)
  assert.equal((await api({...link,revision:rev})).code,404)
  for(const action of ['save','rotate','history'])
    assert.equal((await api({...link,action})).code,404)
  assert.equal((await api({...request,revision:'d'.repeat(32)})).code,404)
  assert.equal((await api({...request,token:'e'.repeat(32)})).code,400)
  assert.equal((await api({...request,id:'../other'})).code,400)
  for(const action of ['save','rotate','open'])assert.equal((await api({action,id})).code,404)
})

test('Classic history returns only version labels and grants no editor access',async()=>{
  const id='a'.repeat(32),rev='b'.repeat(32),head='c'.repeat(32)
  const document={...sample(),commander:{messages:[{role:'user',text:'private'}]},token:'secret'}
  document.bundle.project.authoring.templeParts=[]
  const api=setup(()=>false,{id,hash:'secret',versions:[
    {rev:head,date:12345,document},{rev,document:{...document,commander:undefined}}]})
  const request={action:'classicHistory',id}
  assert.deepEqual((await api(request)).data,{classicHistory:[
    {rev:head,date:12345,chat:true},{rev,date:null,chat:false}]})
  for(const bad of [{token:id},{revision:rev},{id:'../../other'},{invite:'secret'}])
    assert.equal((await api({...request,...bad})).code,400)
  const copy=await api({action:'classic',id,revision:rev})
  assert.equal(copy.code,200)
  assert.deepEqual(copy.data.classic.bundle.project.authoring.templeParts,[])
  assert.doesNotMatch(JSON.stringify(copy.data),/secret|private/)
  for(const invalid of [{},{scene:{parts:null}},{scene:{parts:Array(1501).fill({})}}]){
    const broken=setup(()=>false,{id,versions:[{rev,document:{...sample(),...invalid}}]})
    assert.equal((await broken({action:'classic',id})).code,400)
  }
})

test('multipart files stay private until publish, tied to the exact revision and editor',async()=>{
  const api=setup(), document=sample()
  document.bundle.resources={}
  const files=[['a.glb',2097151],['b.glb',2]]
  const {id,token,upload}= (await api({action:'create',document,files})).data
  const put={action:'upload',id,token,upload,index:0,data:Buffer.alloc(2097152,42).toString('base64')}
  const publish={action:'publish',id,token,upload,document}
  assert.equal((await api({action:'open',id,transfer:1})).code,404)
  assert.equal((await api({action:'history',id,token})).code,404)
  assert.equal((await api({...put,token:null})).code,403)
  assert.equal((await api({...put,data:'AA=='})).code,400)
  assert.equal((await api(put)).code,200)
  assert.equal((await api(put)).code,400)
  assert.equal((await api(publish)).code,400)
  assert.equal((await api({...put,index:1,data:'AQ=='})).code,200)
  const first=await api(publish)
  assert.equal(first.code,200)
  const revision=first.data.rev
  assert.equal((await api({action:'open',id})).code,409)
  const open={action:'open',transfer:1,id}
  const read=(await api(open)).data
  assert.deepEqual(read.files,files)
  assert.equal(read.count,2)
  assert.equal(read.writable,false)
  assert(!JSON.stringify(read).includes(token))
  const get={action:'download',id,index:0,revision}
  assert.equal((await api(get)).data.data===put.data,true)
  assert.equal((await api({...get,index:1})).data.data,'AQ==')
  assert.equal((await api({...get,index:2})).code,400)
  assert.equal((await api({...get,revision:undefined})).code,400)
  const next={action:'save',id,token,base:revision,document,files}
  assert.equal((await api({...next,token:null})).code,403)
  const draft=(await api(next)).data
  assert.equal((await api({...put,base:revision,upload:draft.upload})).code,200)
  assert.equal((await api(open)).data.rev,revision)
  assert.equal((await api({...get,index:1})).data.data,'AQ==')
  const saved=await api({...next,files:undefined})
  assert.equal(saved.code,200)
  assert.equal((await api({...publish,upload:draft.upload,base:revision})).code,409)
  assert.equal((await api({...get,index:1})).data.data,'AQ==')
  let base=saved.data.rev
  for(let i=0;i<4;i++)base=(await api({action:'save',id,token,base,document})).data.rev
  assert.equal((await api(get)).code,404)
})

test('mixed resource and attachment revisions require a capable reader and verify the stored bytes',async()=>{
  let damage
  const api=setup(undefined,undefined,bytes=>damage==='missing'?null:damage==='changed'?Buffer.alloc(bytes.length):bytes)
  const document=sample()
  document.bundle.resources={}
  const files=[['rig/data',2],['studio','rig/data',3],['studio','other/empty',0]]
  const {id,token,upload}=(await api({action:'create',document,files})).data
  const bytes=Buffer.from([255,0,1,2,3]).toString('base64')
  const part={action:'upload',id,token,upload,index:0,data:bytes}
  assert.equal((await api(part)).code,200)
  const first=await api({action:'publish',id,token,upload,document})
  assert.equal(first.code,200)
  const revision=first.data.rev,open={action:'open',id,transfer:1,studioFiles:1}
  for(const flags of [{transfer:undefined},{studioFiles:undefined},{studioFiles:true},{transfer:2}])
    assert.equal((await api({...open,...flags})).code,409)
  const read=(await api(open)).data
  assert.deepEqual(read.files,files)
  assert.equal(read.count,1)
  assert.equal(read.writable,false)
  assert(!JSON.stringify(read).includes(token))
  const download={action:'download',id,revision,index:0}
  assert.equal((await api(download)).data.data,bytes)
  const saved=await api({action:'save',id,token,base:revision,document})
  assert.equal(saved.code,200)
  assert.equal((await api({action:'open',id})).data.rev,saved.data.rev)
  assert.equal((await api({action:'open',id,revision,transfer:1})).code,409)
  assert.deepEqual((await api({...open,revision})).data.files,files)
  for(damage of ['missing','changed'])assert.equal((await api(download)).code,409)
  damage=null
  assert.equal((await api(download)).data.data,bytes)
})

test('zero-length Studio attachments survive publication with no binary parts',async()=>{
  const api=setup(),document=sample()
  document.bundle.resources={}
  const files=[['studio','notes/empty.bin',0]]
  const {id,token,upload}=(await api({action:'create',document,files})).data
  const open={action:'open',id,token,transfer:1,studioFiles:1}
  assert.equal((await api(open)).code,404)
  assert.equal((await api({action:'upload',id,token,upload,index:0,data:''})).code,400)
  const {data:{rev}}=await api({action:'publish',id,token,upload,document})
  const {data}=await api(open)
  assert.equal(data.rev,rev)
  assert.deepEqual(data.files,files)
  assert.equal(data.count,0)
  assert.equal(data.writable,true)
  assert.equal((await api({...open,studioFiles:undefined})).code,409)
  assert.equal((await api({action:'download',id,revision:rev,index:0})).code,400)
})

test('shared inventories enforce portable paths, namespace separation and combined quotas',async()=>{
  const api=setup(),document=sample()
  document.bundle.resources={}
  const create=files=>api({action:'create',document,files})
  const studio=name=>['studio',name,1]
  const invalid=['','..','a/..','/x','y//z','a:b','a\\b','a\u0085b','x?','a.','a ','con.in','x/AUX','COM1.txt',
    'EDItor.JSON','editor.json/deeper','x/'.repeat(23)+'y','ä'.repeat(128),'x'.repeat(255)+'/'+'y'.repeat(250)]
  for(const name of invalid)assert.equal((await create([studio(name)])).code,400,name)
  for(const files of [
    [studio('a/b'),studio('A/B')],[studio('A'),studio('a/b')],[studio('a/b/c'),studio('A')],
    [['a',1],['A',1]],[['A/b',1],['a',1]],[['x',0]],[['extra','a',1]],[['studio','a',-1]],
    [['studio','a',1,2]],[['studio','a','1']],[[null,2]],[studio('a'),...Array.from({length:256},(_,i)=>[String(i),1])]
  ])assert.equal((await create(files)).code,400)
  assert.equal((await create([['a',8388608],studio('a')])).code,413)
  assert.equal((await create([['a',8388607],studio('a')])).code,200)
  assert.equal((await create([['editor.json',1],studio('nested/editor.json')])).code,200)
  assert.equal((await create([studio('x'.repeat(255)+'/'+'y'.repeat(249))])).code,200)
})

test('multipart limits, interrupted writes and link rotation preserve the published head',async()=>{
  let interrupted=false
  const api=setup(key=>interrupted&&key.includes('/assets/')),document=sample()
  document.bundle.resources={}
  const {id,token,rev:base}=(await api({action:'create',document})).data
  const save={action:'save',id,token,base,document}
  for(const files of [[['../b',1]],[['a',1],['a',2]],[['a',-1]],[]])assert.equal((await api({...save,files})).code,400)
  assert.equal((await api({...save,files:[['a',8388609]]})).code,413)
  const {upload}=(await api({...save,files:[['a',1]]})).data
  const part={action:'upload',id,token,base,upload,index:0,data:'AQ=='}
  interrupted=true
  assert.equal((await api(part)).code,500)
  assert.equal((await api({action:'open',id})).data.rev,base)
  interrupted=false
  assert.equal((await api(part)).code,200)
  const rotated=(await api({action:'rotate',id,token,base})).data
  const publish={action:'publish',id,token,base,upload,document}
  assert.equal((await api(publish)).code,403)
  assert.equal((await api({...publish,token:rotated.token})).code,409)
  assert.equal((await api({action:'open',id})).data.rev,base)
})
test('edit authority stays separate, portable resources and unknown contributions survive',async()=>{
  const api=setup(),document=sample()
  const {id,token,rev}= (await api({action:'create',document})).data
  const read=(await api({action:'open',id})).data
  assert.equal(read.writable,false)
  assert.equal(read.rev,rev)
  assert.equal(JSON.stringify(read).includes(token),false)
  assert.equal(JSON.stringify(read).includes('192.168.'),false)
  assert.equal(JSON.stringify(read).includes('serial'),false)
  const o=read.document.bundle.project.output
  assert.notEqual(o.target,o.destinations.strip.target)
  assert.equal(o.destinations.strip.channels_per_universe,510)
  assert.deepEqual(read.document.extensions,document.extensions)
  assert.deepEqual(read.document.bundle.resources,document.bundle.resources)
  assert.deepEqual(read.document.bundle.project.authoring,document.bundle.project.authoring)
  assert.equal((await api({action:'save',id,base:rev,document})).code,403)
  const rotated=(await api({action:'rotate',id,token,base:rev})).data
  assert.notEqual(rotated.token,token)
  assert.equal((await api({action:'save',id,token,base:rev,document})).code,403)
  assert.equal((await api({action:'open',id,token:rotated.token})).data.writable,true)
})
test('link checks disclose version flags and current authority without sending the project',async()=>{
  const api=setup(),document=sample()
  document.extensions={'schema.stagehand':{messages:['private-test']}}
  const {id,token,rev}=(await api({action:'create',document,includeChat:false})).data
  const saved=(await api({action:'save',id,token,base:rev,document,includeChat:true})).data
  const history=saved.history
  assert.deepEqual(history.map(v=>v.chat),[true,false])
  assert.deepEqual((await api({action:'history',id})).data,{history,writable:false})
  assert.deepEqual((await api({action:'history',id,token})).data,{history,writable:true})
  assert.deepEqual(Object.keys(history[0]).sort(),['chat','date','rev'])
  await api({action:'rotate',id,token,base:saved.rev})
  assert.deepEqual((await api({action:'history',id,token})).data,{history,writable:false})
})
test('removing a Stagehand invite leaves editing intact and neither credential grants the other capability',async()=>{
  const api=setup(), document=sample()
  const env={OPENAI_API_KEY:'test-provider-key',COMMANDER_ADMIN_CODE:'test-admin-code'}
  const code=env.COMMANDER_ADMIN_CODE
  const manage=api.requestFor(require('./invites.cjs').createHandler(api.blob,env))
  const issued=await manage({action:'invite',code,limit:'unlimited'})
  assert.equal(issued.code,200)
  const {invite}=issued.data
  let calls=0
  const plan=api.requestFor(require('./access.cjs').createHandler(api.blob,env,
    async()=>{calls++;return {actions:[],reply:'ready'}}))
  async function draft(credential){
    return (await plan({invite:credential,prompt:'private draft',context:{permissions:{lighting:true}}})).code
  }
  const {id,token,rev}= (await api({action:'create',document})).data
  for(const credential of [token,invite]){
    assert.equal((await manage({action:'invite',code:credential})).code,403)
    assert.equal((await manage({action:'revoke',code:credential,invite})).code,403)
  }
  assert.equal(await draft(invite),200)
  assert.equal(await draft(token),403)
  assert.equal((await api({action:'save',id,token:invite,base:rev,document})).code,403)
  const revoked=await manage({action:'revoke',code,invite})
  assert.equal(revoked.code,200)
  assert.deepEqual(revoked.data,{revoked:true})
  assert.equal(await draft(invite),403)
  assert.equal(calls,1)
  document.name='Still editable'
  const saved=await api({action:'save',id,token,base:rev,document})
  assert.equal(saved.code,200)
  const reader=(await api({action:'open',id})).data
  assert.equal(reader.document.name,document.name)
  assert.equal(reader.writable,false)
  assert.equal(reader.history.length,2)
  for(const {rev:revision} of reader.history){
    const version=await api({action:'open',id,revision})
    assert.equal(version.code,200)
    assert.equal(version.data.rev,revision)
    for(const secret of [invite,token,'test-provider-key','test-admin-code','private draft'])
      assert(!JSON.stringify(version.data).includes(secret))
  }
})
test('new chat-free history excludes Stagehand records without changing older links or effect data',async()=>{
  const api=setup(), document=sample()
  const chat={version:1,messages:[{prompt:'private prompt',reply:'private reply'}]}
  const effects={'wash':{radius:3}}
  document.bundle.project.scene={
    version:1,extensions:{'schema.stagehand':chat,'schema.effects':effects},
    extension_versions:{'schema.stagehand':1,'schema.effects':1}
  }
  document.extensions['schema.stagehand']=chat
  const first=(await api({action:'create',document,includeChat:true})).data
  assert.deepEqual(first.history.map(h=>h.chat),[true])
  assert(!JSON.stringify(first.history).includes('private'))
  const {id,token,rev:base}=first
  const saved=(await api({action:'save',document,id,token,base,includeChat:false})).data
  assert.deepEqual(saved.history.map(h=>h.chat),[false,true])
  const old=(await api({action:'open',id,revision:base})).data
  assert.deepEqual(old.document.bundle.project.scene.extensions['schema.stagehand'],chat)
  assert(!old.writable)
  const copy=(await api({action:'create',document:old.document,includeChat:false})).data
  assert.deepEqual(copy.history.map(h=>h.chat),[false])
  assert.notEqual(copy.id,id)
  assert.notEqual(copy.token,token)
  assert.equal((await api({action:'open',id:copy.id,revision:base})).code,404)
  for(const project of [copy.id,id]){
    const opened=(await api({action:'open',id:project})).data
    assert(!JSON.stringify(opened).includes('private'))
    assert(!JSON.stringify(opened).includes('schema.stagehand'))
    assert.deepEqual(opened.document.bundle.project.scene.extensions['schema.effects'],effects)
    assert.deepEqual(opened.document.extensions.future,document.extensions.future)
  }
  assert.equal((await api({action:'create',document,includeChat:'no'})).code,400)
})
test('interrupted uploads preserve the head and a restored copy has separate access and history',async()=>{
  let drop=false
  const api=setup(()=>drop)
  const original=sample()
  const {id,token,rev}= (await api({action:'create',document:original})).data
  const newer=sample()
  newer.name='New edit'
  const save={action:'save',id,token,base:rev,document:newer}
  drop=true
  assert.equal((await api(save)).code,500)
  drop=false
  const intact=(await api({action:'open',id})).data
  assert.equal(intact.rev,rev)
  assert.equal(intact.document.name,original.name)
  const head=(await api(save)).data
  const prior=(await api({action:'open',id,revision:rev})).data
  const copy=(await api({action:'create',document:prior.document})).data
  assert.notEqual(copy.id,id)
  assert.notEqual(copy.token,token)
  assert.equal(copy.history.length,1)
  assert.equal((await api({action:'save',id:copy.id,token,base:copy.rev,document:newer})).code,403)
  assert.equal((await api({action:'save',id,token:copy.token,base:head.rev,document:original})).code,403)
  assert.equal((await api({action:'open',id})).data.rev,head.rev)
  assert.deepEqual((await api({action:'open',id:copy.id})).data.document,intact.document)
})
test('concurrent writers, stale edits and version retention',async()=>{
  const api=setup(),document=sample()
  const {id,token,rev}=(await api({action:'create',document})).data
  const save=base=>api({action:'save',id,token,base,document})
  document.name='Second'
  const both=await Promise.all([save(rev),save(rev)])
  assert.deepEqual(both.map(r=>r.code).sort(),[200,409])
  assert.equal((await save(rev)).code,409)
  assert.equal((await api({action:'open',id,revision:rev})).data.document.name,'Stage')
  let head=both.find(r=>r.code===200).data
  for(let i=0;i<5;i++)head=(await save(head.rev)).data
  assert.equal(head.history.length,5)
  assert.equal((await api({action:'open',id,revision:rev})).code,404)
})
test('reject bad origins, methods, armed outputs, oversized and unsafe data',async()=>{
  const api=setup(),create={action:'create',document:sample()}
  assert.equal((await api(create,{origin:'https://other.test'})).code,403)
  assert.equal((await api(create,{},'GET')).code,405)
  assert.equal((await api(create,{'content-type':'text/plain'})).code,415)
  for(const edit of [d=>d.bundle.project.output.enabled=true,d=>d.bundle.resources['../file']=[0],d=>d.bundle.resources.a=[256],d=>d.token='secret',d=>d.bundle.project.fixtures.push({id:'wash'}),d=>d.bundle.project.content.wash='bad']){
    const d=sample();edit(d)
    assert.equal((await api({action:'create',document:d})).code,400)
  }
  create.document.extensions.text='a'.repeat(2000000)
  assert.equal((await api(create)).code,413)
})

test('disabled Open DMX topology survives sharing without serial or machine override',async()=>{
  const api=setup(),document=sample()
  Object.assign(document.bundle.project.output,{transport:'open_dmx',device:'TEST123',universe:7})
  const {id}=(await api({action:'create',document})).data
  const {data}=await api({action:'open',id})
  const out=data.document.bundle.project.output
  assert.equal(out.enabled,false)
  assert.equal(out.transport,'open_dmx')
  assert.equal(out.device,'UNASSIGNED')
  assert.equal(out.universe,7)
  assert.equal(JSON.stringify(data).includes('TEST123'),false)
})
test('a missing or malformed capability cannot expose history or replace the head',async()=>{
  const api=setup(),document=sample()
  const {id,rev,token}=(await api({action:'create',document})).data
  assert.equal((await api({action:'open',id:'../path'})).code,400)
  assert.equal((await api({action:'open',id:'A'.repeat(32)})).code,404)
  assert.equal((await api({action:'rotate',id,base:rev,token:'x'.repeat(32)})).code,403)
  assert.equal((await api({action:'save',id,token,document})).code,409)
  assert.equal((await api({action:'open',id,token})).data.rev,rev)
})

test('transcript is explicitly opted in per retained revision and requires the current editor',async()=>{
  const api=setup(),document=sample()
  const turn={prompt:'Set red',reply:'Ok https://example.test/#edit=private',status:'Applied',applied:{secret:'private'}}
  document.extensions['schema.stagehand']={version:1,messages:[turn,...['Draft','Discarded','Draft answer'].map(status=>({...turn,status,prompt:'private'}))]}
  const {id,token,rev}= (await api({action:'create',document})).data
  const get=(revision,extra={})=>api({action:'transcript',id,token,revision,...extra})
  assert.equal((await get(rev)).code,404)
  const v=(await api({action:'save',id,token,base:rev,document,includeChat:true})).data.rev
  assert.equal((await get(v,{token:undefined})).code,403)
  assert.equal((await get(undefined)).code,400)
  assert.deepEqual((await get(v)).data,{revision:v,messages:[{prompt:'Set red',reply:'Ok [link]'}]})
  const latest=(await api({action:'save',id,token,base:v,document,includeChat:false})).data.rev
  assert.equal((await get(latest)).code,404)
  const md=(await get(v,{format:'markdown'})).data.markdown
  assert.match(md,/Set red/)
  assert.doesNotMatch(md,/private/)
  await api({action:'rotate',id,token,base:latest})
  assert.equal((await get(v)).code,403)
})
