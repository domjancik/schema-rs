'use strict'
// Private, capability-addressed documents. Only the Rust engine interprets stacks.
const {randomBytes,createHash,timingSafeEqual} = require('node:crypto')
const {gzipSync,gunzipSync} = require('node:zlib')
const prefix = 'studio/projects/v1/'
const limit = 2_000_000
const uid = () => randomBytes(24).toString('base64url')
const digest = token => createHash('sha256').update(token).digest()
const valid = id => typeof id === 'string' && /^[a-zA-Z0-9_-]{32}$/.test(id)
const object = v => v !== null && typeof v === 'object' && !Array.isArray(v)
const fail = (status,message) => {throw Object.assign(new Error(message),{status,publicError:true})}
const conflict = 'A newer revision exists. Reload or save a copy.'
function check(ok) {
  if (!ok) fail(400,'Invalid project document or request.')
}
function size(value,max) {
  if (Buffer.byteLength(JSON.stringify(value)) > max) fail(413,'Project too large for hosted sharing.')
}
const chatKey='schema.stagehand'
function hasChat(document) {
  return [document.extensions,document.bundle.project.scene?.extensions]
    .some(records=>object(records) && Object.hasOwn(records,chatKey))
}
function portable(document,includeChat) {
  check(object(document) && Object.keys(document).every(k=>['name','bundle','extensions'].includes(k)))
  check(typeof document.name==='string' && document.name.trim() && document.name.length<=128)
  check(document.extensions===undefined || object(document.extensions))
  size(document,limit)
  const copy=structuredClone(document)
  const b=copy.bundle,p=b?.project,o=p?.output
  check(object(b) && object(p) && [1,2].includes(b.version) && [1,2].includes(p.version))
  // Older clients sent the document alone. Keep their explicit contents intact.
  check(includeChat===undefined || typeof includeChat==='boolean')
  if(includeChat===false) {
    if(copy.extensions)delete copy.extensions[chatKey]
    if(object(p.scene?.extensions))delete p.scene.extensions[chatKey]
    if(object(p.scene?.extension_versions))delete p.scene.extension_versions[chatKey]
  }
  check(object(b.plugins) && object(b.plugins.packages) && object(b.assets) && object(b.resources))
  check(object(p.content) && Array.isArray(p.fixtures) && typeof p.name==='string')
  const ids=new Set()
  for(const f of p.fixtures) {
    check(typeof f?.id==='string' && f.id && !ids.has(f.id))
    check(Object.hasOwn(p.content,f.id) && Array.isArray(p.content[f.id]))
    ids.add(f.id)
  }
  check(Object.keys(b.resources).length<=256)
  for(const [name,bytes] of Object.entries(b.resources)) {
    check(Buffer.byteLength(name)<=200 && !/[\\:\x00-\x1f\x7f]/.test(name))
    check(name.split('/').every(v=>v && v!=='.' && v!=='..'))
    check(Array.isArray(bytes) && bytes.every(n=>Number.isInteger(n)&&n>=0&&n<=255))
  }
  check(object(o) && o.enabled===false)
  o.target='127.0.0.1:6454'
  check(['art_net','open_dmx',undefined].includes(o.transport))
  check(Number.isInteger(o.fps) && o.fps>=1 && o.fps<=(o.transport==='open_dmx'?40:44))
  check([510,512,undefined].includes(o.channels_per_universe))
  if(o.transport==='open_dmx') o.device='UNASSIGNED'
  else delete o.device
  if(o.destinations!==undefined) {
    check(object(o.destinations))
    const keys=Object.keys(o.destinations).sort()
    check(keys.length<=64)
    keys.forEach((key,i)=>{
      const dest=o.destinations[key]
      check(object(dest) && [510,512,undefined].includes(dest.channels_per_universe))
      dest.target='127.0.'+Math.floor((i+2)/256)+'.'+((i+2)%256)+':6454'
    })
  }
  size(copy,limit)
  return copy
}
function createHandler(blob) {
  async function read(key) {
    let meta
    try {meta=await blob.head(key)}
    catch(e) {if(e instanceof blob.BlobNotFoundError)return null;throw e}
    if(!meta.etag) throw Error('Missing version')
    // Compare storage revisions. HTTP tags may describe a compressed representation.
    const item=await blob.get(key,{access:'private',useCache:false})
    if(!item) return null
    if((await blob.head(key)).etag!==meta.etag)fail(409,conflict)
    const bytes=await new Response(item.stream).arrayBuffer()
    return {etag:meta.etag,data:JSON.parse(gunzipSync(bytes,{maxOutputLength:limit*5+65536}))}
  }
  async function write(key,data,etag) {
    await blob.put(key,gzipSync(JSON.stringify(data)),{
      access:'private',addRandomSuffix:false,contentType:'application/octet-stream',
      ...(etag ? {allowOverwrite:true,ifMatch:etag} : {})
    })
  }
  async function reserve() {
    const path=prefix+'limits/'+new Date().toISOString().slice(0,10)+'.bin'
    const row=await read(path)
    if(row?.data>=200) fail(429,'Daily project creation limit reached.')
    await write(path,(row?.data??0)+1,row?.etag)
  }
  async function run(req) {
    if(req.method!=='POST')fail(405,'POST required.')
    const h=req.headers
    if(!h.host || h.origin!=='https://'+h.host)fail(403,'Same-origin requests only.')
    if(h['content-type']?.split(';')[0].trim().toLowerCase()!=='application/json')fail(415,'JSON required.')
    check(object(req.body))
    const {action,base,revision,document}=req.body
    const creating=action==='create'
    check(creating || (['open','save','rotate'].includes(action) && valid(req.body.id)))
    const id=creating ? uid() : req.body.id
    let token=creating ? uid() : req.body.token
    const key=prefix+id+'.bin'
    const row=creating ? null : await read(key)
    if(!creating && !row)fail(404,'Project unavailable.')
    const project=creating ? {hash:digest(token).toString('hex'),versions:[]} : row.data
    const writable=valid(token) && timingSafeEqual(digest(token),Buffer.from(project.hash,'hex'))
    const versions=project.versions
    const history=()=>versions.map(({rev,date,document})=>({rev,date,chat:hasChat(document)}))
    if(action==='open') {
      check(revision===undefined || valid(revision))
      const version=revision ? versions.find(x=>x.rev===revision) : versions[0]
      if(!version) fail(404,'Version unavailable.')
      return {document:version.document,rev:version.rev,writable,history:history()}
    }
    if(!writable)fail(403,'An edit link is required.')
    if(!creating && versions[0].rev!==base)fail(409,conflict)
    if(action==='rotate') {
      token=uid()
      project.hash=digest(token).toString('hex')
    } else {
      const data=portable(document,req.body.includeChat)
      if(creating)await reserve()
      versions.unshift({rev:uid(),date:Date.now(),document:data})
      versions.splice(5)
    }
    await write(key,project,row?.etag)
    const result={id,rev:versions[0].rev,history:history()}
    if(creating || action==='rotate')result.token=token
    return result
  }
  return async (req,res)=>{
    res.setHeader('Cache-Control','private, no-store')
    res.setHeader('Referrer-Policy','no-referrer')
    try {return res.json(await run(req))}
    catch(e) {
      if(e instanceof blob.BlobPreconditionFailedError)return res.status(409).json({error:conflict})
      if(e.publicError)return res.status(e.status).json({error:e.message})
      return res.status(500).json({error:'Project storage unavailable.'})
    }
  }
}
module.exports=(req,res)=>createHandler(require('@vercel/blob'))(req,res)
module.exports.createHandler=createHandler
