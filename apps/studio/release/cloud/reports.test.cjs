'use strict'
const {test}=require('node:test')
const assert=require('node:assert/strict')
const setup=require('./test-store.cjs')
const {createHandler}=require('./reports.cjs')
const secret='test-only-'.repeat(4)
const staff={authorization:'Bearer '+secret}
function document(status='Applied'){
  const messages=[{status,prompt:'User\nhello@example.org',reply:'https://example.org/abc secret=example',applied:{transaction:'hidden'}},
    {status:'Draft',prompt:'private',reply:'hidden'}]
  return {name:'not in reports',bundle:{version:2,plugins:{packages:{}},assets:{},resources:{},
    project:{version:2,name:'private scene',content:{},fixtures:[],output:{enabled:false,fps:30},
      scene:{extensions:{'schema.stagehand':{version:1,messages}}}}}}
}
async function fixture(){
  const api=setup()
  let time=1000
  const report=api.requestFor(createHandler(api.blob,{secret,now:()=>time}))
  const create=async(includeChat=true,status)=> {
    const {id,token,rev}=(await api({action:'create',includeChat,document:document(status)})).data
    return {id,token,revision:rev}
  }
  const input={action:'preview',...await create()}
  const preview=await report(input)
  assert.equal(preview.code,200)
  assert.ok(![...api.objects.keys()].some(k=>k.includes('/reports/')))
  const submit={...input,action:'submit',consent:true,preview:preview.data.preview}
  return {api,report,create,input,preview:preview.data,submit,advance:t=>{time=t}}
}

test('report requires current edit authority, saved chat, separate consent and matching preview',async()=>{
  const {api,report,create,input,submit}=await fixture()
  assert.equal((await report({...input,token:undefined})).code,403)
  assert.equal((await report(input,{origin:'https://other.test'})).code,403)
  assert.equal((await report({...input,...await create(false)})).code,404)
  assert.equal((await report({...input,...await create(true,'Discarded')})).code,409)
  assert.equal((await report({...submit,consent:false})).code,400)
  assert.equal((await report({...submit,messages:[]})).code,400)
  assert.equal((await report({...submit,...await create()})).code,409)
  const next=await api({action:'save',id:input.id,token:input.token,base:input.revision,document:document(),includeChat:true})
  assert.equal((await report({...submit,revision:next.data.rev})).code,409)
  await api({action:'rotate',id:input.id,token:input.token,base:next.data.rev})
  assert.equal((await report(submit)).code,403)
  assert.ok(![...api.objects.keys()].some(k=>k.includes('/reports/')))
})

test('staff export only contains the reviewed text and approved metadata',async()=>{
  const {api,report,preview,submit}=await fixture()
  const {reportId,expiresAt}=(await report(submit)).data
  assert.match(reportId,/^[A-Za-z0-9_-]{32}$/)
  assert.equal(expiresAt,1000+7*86400000)
  const read={action:'download',reportId}
  assert.equal((await report(read)).code,403)
  assert.equal((await report(read,{authorization:'Bearer '+submit.token})).code,403)
  assert.equal((await report(read,staff,'GET')).code,405)
  const disabled=api.requestFor(createHandler(api.blob,{secret:''}))
  assert.equal((await disabled(read,staff)).code,403)
  assert.deepEqual(preview.messages,[{prompt:'User\n[email]',reply:'[link] [redacted]'}])
  const exported=(await report(read,staff)).data
  assert.deepEqual(exported,{version:1,revision:submit.revision,expiresAt,messages:preview.messages})
  const md=(await report({...read,format:'markdown'},staff)).data.markdown
  assert.equal(md,'## User\n\n    User\n    [email]\n\n## Stagehand\n\n    [link] [redacted]')
  const stored=[...api.objects].find(([key])=>key.includes('/reports/'))[1].bytes.toString()
  for(const text of [submit.id,submit.token,'hidden','example','private','not in reports'])assert.ok(!stored.includes(text))
})

test('owner can delete after token rotation and unrelated editors cannot',async()=>{
  const {api,report,create,submit}=await fixture()
  const {reportId}=(await report(submit)).data
  const other=await create()
  const del={action:'delete',reportId,id:submit.id,token:submit.token}
  assert.equal((await report({...del,id:other.id,token:other.token})).code,404)
  const rotated=await api({action:'rotate',id:submit.id,token:submit.token,base:submit.revision})
  assert.equal((await report(del)).code,403)
  assert.deepEqual((await report({...del,token:rotated.data.token})).data,{deleted:true})
  assert.equal((await report({action:'download',reportId},staff)).code,404)
})

test('staff deletion and expiry both block retrieval',async()=>{
  const {report,submit,advance}=await fixture()
  const a=(await report(submit)).data,b=(await report(submit)).data
  assert.deepEqual((await report({action:'delete',reportId:a.reportId},staff)).data,{deleted:true})
  assert.equal((await report({action:'download',reportId:a.reportId},staff)).code,404)
  advance(b.expiresAt)
  assert.equal((await report({action:'download',reportId:b.reportId},staff)).code,404)
})

test('unconfigured report access cannot collect a conversation',async()=>{
 const {api,input}=await fixture()
 const disabled=api.requestFor(createHandler(api.blob,{secret:''}))
 assert.equal((await disabled(input)).code,503)
})
