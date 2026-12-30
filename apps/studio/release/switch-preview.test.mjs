import {test} from 'node:test'
import assert from 'node:assert/strict'
import {switchPreview,record} from './switch-preview.mjs'
import {createHash} from 'node:crypto'
import {mkdtempSync,mkdirSync,writeFileSync,rmSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'

test('verify the packaged files and reject modified assets or mismatched manifests',t=>{
  const dir=mkdtempSync(join(tmpdir(),'studio-preview-record-'))
  t.after(()=>rmSync(dir,{recursive:true,force:true}))
  const site=join(dir,'site')
  mkdirSync(site)
  const wasm=createHash('sha256').update('test').digest('hex')
  const artifact=createHash('sha256').update('studio_bg.wasm\0').update(Buffer.from(wasm,'hex')).digest('hex')
  const commit='d'.repeat(40)
  const metadata={channel:'preview',commit,engine:commit,wasm,artifact,
    version:'0.4.1-preview+'+commit.slice(0,12)+'.'+artifact.slice(0,12)}
  writeFileSync(join(dir,'deployment.json'),JSON.stringify({...metadata,project:'schema-temple-builder',
    url:'https://schema-temple-builder-test-domjanciks-projects.vercel.app',id:'dpl_test'}))
  writeFileSync(join(site,'version.json'),JSON.stringify(metadata))
  writeFileSync(join(site,'studio_bg.wasm'),'test')
  assert.equal(record(dir).artifact,artifact)
  writeFileSync(join(site,'studio_bg.wasm'),'changed')
  assert.throws(()=>record(dir),/packaged site/)
  writeFileSync(join(site,'version.json'),JSON.stringify({...metadata,channel:'stable'}))
  assert.throws(()=>record(dir),/matching Temple preview/)
})

function fixture(){
  const projectId='prj_test',name='schema-temple-builder'
  const builds=['current','prior'].map(id=>({id,commit:id,version:id,channel:'preview',
    url:'https://'+name+'-'+id+'-domjanciks-projects.vercel.app'}))
  const deployments=builds.map(r=>({id:r.id,name,projectId,url:new URL(r.url).hostname,
    readyState:'READY',target:null,meta:{studioCommit:r.commit,studioVersion:r.version}}))
  const production={id:'live',target:'production',name,projectId}
  let active=0
  const writes=[]
  const host={projectId,version:()=>builds[active],
    checkMain:()=>{},
    inspect(key){
      if(key===name+'.vercel.app')return production
      if(key===name+'-studio-preview.vercel.app')return deployments[active]
      return deployments.find(d=>d.id===key)
    },
    assign(id,alias){writes.push([id,alias]); active=deployments.findIndex(d=>d.id===id)}
  }
  return {builds,deployments,production,host,writes}
}

test('inspection is read-only and an explicit switch is reversible on the testing alias',async()=>{
  const {builds:[current,prior],host,writes}=fixture()
  await switchPreview(current,prior,host)
  assert.deepEqual(writes,[])
  await switchPreview(current,prior,host,true)
  await switchPreview(prior,current,host,true)
  assert.deepEqual(writes,[['prior','schema-temple-builder-studio-preview.vercel.app'],
    ['current','schema-temple-builder-studio-preview.vercel.app']])
})

test('refuse stale records, other projects, incomplete builds and production',async()=>{
  for(const change of [{target:'production'},{readyState:'ERROR'},{projectId:'other'},
    {meta:{}},{url:'another.vercel.app'}]){
    const {builds:[a,b],deployments,host,writes}=fixture()
    Object.assign(deployments[1],change)
    await assert.rejects(switchPreview(a,b,host,true),/identity/)
    assert.deepEqual(writes,[])
  }
  const {builds:[a,b],production,host,writes}=fixture()
  production.id=b.id
  await assert.rejects(switchPreview(a,b,host,true),/production/)
  assert.deepEqual(writes,[])
})

test('a stale target build prevents alias assignment even with a current checkout',async()=>{
  const {builds:[a,b],host,writes}=fixture()
  host.checkMain=commit=>{assert.equal(commit,b.commit);throw Error('stale candidate')}
  await assert.rejects(switchPreview(a,b,host,true),/stale candidate/)
  assert.deepEqual(writes,[])
})

test('a concurrent alias change between inspection and assignment aborts the write',async()=>{
  const {builds:[a,b],deployments,host,writes}=fixture()
  host.version=()=>{deployments[0].id='concurrent';return a}
  await assert.rejects(switchPreview(a,b,host,true),/identity/)
  assert.deepEqual(writes,[])
})
