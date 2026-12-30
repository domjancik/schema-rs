const {test} = require('node:test')
const assert = require('node:assert/strict')
const {createHandler} = require('./projects.cjs')
function setup(interrupt=()=>false,classic) {
  const objects = new Map()
  if(classic)objects.set('projects/'+classic.id+'.bin',{
    bytes:require('node:zlib').gzipSync(JSON.stringify(classic)),etag:'original'
  })
  class BlobNotFoundError extends Error {}
  class BlobPreconditionFailedError extends Error {}
  let serial = 0
  const blob = {
    BlobNotFoundError, BlobPreconditionFailedError,
    async del(keys){for(const key of keys)objects.delete(key)},
    async head(key) {
      if (!objects.has(key)) throw new BlobNotFoundError()
      return {etag: objects.get(key).etag}
    },
    async get(key, options) {
      assert.equal(options.access, 'private')
      assert.equal(options.useCache, false)
      return {blob:{etag:"transport-encoding"},stream: new Response(objects.get(key).bytes).body}
    },
    async put(key, bytes, options) {
      if(interrupt(key))throw new Error('Connection interrupted')
      assert.ok(key.startsWith('studio/projects/v1/'))
      assert.equal(options.access, 'private')
      assert.equal(options.addRandomSuffix, false)
      if (objects.get(key)?.etag !== options.ifMatch) throw new BlobPreconditionFailedError()
      if (objects.has(key)) assert.equal(options.allowOverwrite,true)
      objects.set(key,{bytes,etag:String(++serial)})
    }
  }
  const handle = createHandler(blob)
  return async (body, headers={}, method='POST') => {
    const res = {code:200, setHeader(k,v){this[k]=v},status(n){this.code=n;return this},json(v){this.data=v}}
    await handle({method,body,headers:{origin:'https://studio.test',host:'studio.test','content-type':'application/json',...headers}},res)
    assert.match(res['Cache-Control'],/no-store/)
    return res
  }
}
function sample() {
  return {name:'Stage',extensions:{future:{version:8,data:[1,2]}},bundle:{version:2,assets:{},plugins:{generation:0,packages:{}},resources:{'a/light.dat':[255,0]},
    project:{name:'Stage',version:2,fixtures:[{id:'wash'}],content:{wash:[null]},authoring:{version:1,custom:{n:5}},
      output:{enabled:false,target:'192.168.1.1:6454',fps:30,device:'serial',destinations:{strip:{target:'192.168.1.2:6454',channels_per_universe:510}}}}}}
}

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
  assert.equal((await api({...request,revision:'d'.repeat(32)})).code,404)
  assert.equal((await api({...request,token:'e'.repeat(32)})).code,400)
  assert.equal((await api({...request,id:'../other'})).code,400)
  for(const action of ['save','rotate','open'])assert.equal((await api({action,id})).code,404)
})

test('multipart files stay private until publish, tied to the exact revision and editor',async()=>{
  const api=setup(), document=sample()
  document.bundle.resources={}
  const files=[['a.glb',2097151],['b.glb',2]]
  const {id,token,upload}= (await api({action:'create',document,files})).data
  const put={action:'upload',id,token,upload,index:0,data:Buffer.alloc(2097152,42).toString('base64')}
  const publish={action:'publish',id,token,upload,document}
  assert.equal((await api({action:'open',id,transfer:1})).code,404)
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
