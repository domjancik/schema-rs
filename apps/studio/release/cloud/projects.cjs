'use strict'
// Private, capability-addressed documents. Only the Rust engine interprets stacks.
const {randomBytes,createHash,timingSafeEqual} = require('node:crypto')
const {gzipSync,gunzipSync} = require('node:zlib')
const {setTimeout:delay}=require('node:timers/promises')
const prefix = 'studio/projects/v1/'
const limit = 2_000_000
const partSize=2*1024*1024
const resourceLimit=8*1024*1024
// A hosted project must also be safe to reopen as a native Studio folder.
function filename(names,name,studio=false) {
  check(typeof name==='string' && Buffer.byteLength(name)<=(studio?505:200))
  check(!/[\\:*?"<>|\p{Cc}\p{Cs}]/u.test(name))
  const parts=name.split('/')
  check(parts.length<=23)
  for(const part of parts) {
    check(part && Buffer.byteLength(part)<=255 && !/[. ]$/.test(part))
    const stem=part.split('.')[0].trimEnd()
    check(!/^(CON|PRN|AUX|NUL|CONIN\$|CONOUT\$|COM\d|LPT\d)$/i.test(stem))
  }
  const path=(studio?'studio/':'resources/')+name.toLowerCase()
  check(!names.has(path))
  names.add(path)
}
function checkDirectories(names) {
  for(const path of names) {
    for(let i=path.indexOf('/');i>=0;i=path.indexOf('/',i+1))check(!names.has(path.slice(0,i)))
  }
}
function manifest(files) {
  check(Array.isArray(files) && files.length>0 && files.length<=256)
  // Keep the editor's local undo history out of the hosted inventory.
  const names=new Set(['studio/editor.json'])
  let total=0,attachments=false
  for(const entry of files) {
    check(Array.isArray(entry))
    const studio=entry.length===3 && entry[0]==='studio'
    check(studio || entry.length===2)
    const [name,n]=studio?entry.slice(1):entry
    filename(names,name,studio)
    if(studio)attachments=true
    check(Number.isSafeInteger(n) && n>=0)
    total+=n
  }
  checkDirectories(names)
  if(total>resourceLimit)fail(413,'Project resources exceed 8 MiB.')
  check(total>0 || attachments)
  return total
}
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
  const names=new Set()
  for(const [name,bytes] of Object.entries(b.resources)) {
    filename(names,name)
    check(Array.isArray(bytes) && bytes.every(n=>Number.isInteger(n)&&n>=0&&n<=255))
  }
  checkDirectories(names)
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
  // Only a retained revision can address its private parts. Clients never supply storage keys.
  const partPath=(id,part)=>prefix+'assets/'+id+'/'+part.key+'.bin'
  async function discard(id,pack) {
    if(!pack?.parts.length)return
    try{await blob.del(pack.parts.map(p=>partPath(id,p)))}catch{/* Already unreachable via the API. */}
  }
  async function read(key,justPublished=false) {
    // Blob reads immediately after publication can fail before a version
    // is visible. Repeat only the read, including both revision checks.
    const delays=[0,200,600]
    for(const wait of delays){
      if(wait)await delay(wait)
      const last=wait===delays.at(-1)
      try{
        const row=await readOnce(key)
        if(row || !justPublished || last)return row
      }catch(error){
        if(error.publicError)throw error
        // Never log provider exceptions, request bodies or capability paths.
        if(process.env.VERCEL)console.warn(last?'Studio storage read failed':'Retrying Studio storage read')
        if(last)throw error
      }
    }
  }
  async function readOnce(key) {
    let meta
    try {meta=await blob.head(key)}
    catch(e) {if(e instanceof blob.BlobNotFoundError)return null;throw e}
    if(!meta.etag) throw Error('Missing version')
    // Compare storage revisions. HTTP tags may describe a compressed representation.
    const item=await blob.get(key,{access:'private',useCache:false})
    if(!item) return null
    if((await blob.head(key)).etag!==meta.etag)fail(409,conflict)
    const bytes=await new Response(item.stream).arrayBuffer()
    return {etag:meta.etag,data:JSON.parse(gunzipSync(bytes,{maxOutputLength:limit*5+1024*1024}))}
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
    if(action==='classic'||action==='classicHistory'){
      // Classic view links already grant read access. Never accept an edit
      // token here, return a grant, or pass a Classic path to the writer.
      const {id}=req.body
      check(Object.keys(req.body).every(k=>['action','id','revision'].includes(k)))
      check(valid(id) && (revision===undefined || valid(revision)))
      const row=await read('projects/'+id+'.bin')
      const versions=row?.data?.versions
      if(action==='classicHistory'){
        check(revision===undefined)
        if(!Array.isArray(versions)||!versions.length)fail(404,'Classic project unavailable.')
        // Only a view capability is required. Do not return documents, names,
        // credentials or conversation text before a revision is selected.
        return {classicHistory:versions.slice(0,5).map(({rev,date,document})=>{
          check(valid(rev))
          return {rev,date:Number.isSafeInteger(date)&&date>0&&date<=8640000000000000?date:null,
            chat:!!document?.commander?.messages?.length}
        })}
      }
      const item=revision===undefined ? versions?.[0] : versions?.find(v=>v.rev===revision)
      if(!item)fail(404,revision===undefined?'Classic project unavailable.':'Classic version unavailable.')
      const {name,bundle,scene,selected,commander}=item.document
      const committed=bundle?.project?.authoring?.templeParts
      check(scene===undefined||object(scene))
      check(committed!==undefined||scene?.parts!==undefined)
      for(const layout of [committed,scene?.parts]){
        if(layout!==undefined)check(Array.isArray(layout)&&layout.length<=1500)
      }
      const copy=portable({name:name?.trim()||'Classic Temple',bundle})
      const {parts,visible,eye,target}=scene||{}
      copy.scene={parts,visible,eye,target}
      if(typeof selected==='string')copy.selected=selected
      if(commander)copy.commander={messages:commander.messages,effects:commander.effects}
      size(copy,limit)
      return {classic:copy}
    }
    const creating=action==='create', recovering=action==='recover'
    // Only the browser that initiated creation can check a lost reply.
    // A receipt is a bearer secret. Never persist it or use a view ID as one.
    const receipt=req.body.creationKey
    if(receipt!==undefined || recovering){
      check((creating||recovering) && valid(receipt) && req.body.id===undefined && req.body.token===undefined)
      if(recovering)check(Object.keys(req.body).length===2)
    }
    check(creating || recovering || (['transcript','open','history','save','rotate','upload','publish','download'].includes(action) && valid(req.body.id)))
    const capability=role=>digest('studio-create-v1/'+role+'/'+receipt).subarray(0,24).toString('base64url')
    const id=receipt ? capability('view') : creating ? uid() : req.body.id
    let token=receipt ? capability('edit') : creating ? uid() : req.body.token
    const key=prefix+id+'.bin'
    const row=creating ? null : await read(key,recovering)
    // Only an unversioned view link can designate either store. Never forward
    // an edit capability or retry a write against the Classic namespace.
    if(!row && action==='open' && revision===undefined && req.body.classicFallback===true)
      return run({method:req.method,headers:h,body:{action:'classic',id}})
    if(!creating && !row)fail(404,'Project unavailable.')
    const project=creating ? {hash:digest(token).toString('hex'),versions:[]} : row.data
    const writable=valid(token) && timingSafeEqual(digest(token),Buffer.from(project.hash,'hex'))
    const versions=project.versions
    const history=()=>versions.map(({rev,date,document})=>({rev,date,chat:hasChat(document)}))
    if(recovering){
      if(!writable || versions.length!==1 || Date.now()-versions[0].date>5*60*1000)
        fail(404,'Project unavailable.')
      return {id,token,rev:versions[0].rev,history:history()}
    }
    if(action==='transcript'){
      if(!writable)fail(403,'An edit link is required.')
      const {format='json'}=req.body
      check(valid(revision) && ['json','markdown'].includes(format))
      const item=versions.find(v=>v.rev===revision)
      if(item?.chatConsent!==true)fail(404,'No shared transcript for that revision.')
      const {extensions,bundle}=item.document
      const scene=bundle.project.scene
      const records=[extensions,scene?.extensions].filter(x=>object(x)&&Object.hasOwn(x,chatKey))
      const chat=records[0]?.[chatKey]
      if(records.length!==1 || (scene?.extension_versions?.[chatKey]??1)!==1 ||
        chat?.version!==1 || !Array.isArray(chat.messages) || chat.messages.length>100)
        fail(409,'Unsupported transcript version or layout.')
      const clean=text=>text.replace(/(?:https?:\/\/|#(?:v1|edit|project|token|invite)=)\S+/gi,'[link]')
        .replace(/\b(?:bearer|token|password|pin|api[_-]?key)\s*[:=]?\s+\S+/gi,'[redacted]')
        .replace(/\b(?:token|password|pin|api[_-]?key)[:=]\S+/gi,'[redacted]')
        .replace(/[a-zA-Z0-9_-]{32,}/g,'[redacted]')
      const messages=[]
      for(const t of chat.messages){
        if(!object(t)||!['status','prompt','reply'].every(k=>typeof t[k]==='string'))
          fail(409,'Invalid transcript entry.')
        if(!['Draft','Draft answer','Discarded'].includes(t.status))
          messages.push({prompt:clean(t.prompt),reply:clean(t.reply)})
      }
      if(format==='json')return {revision,messages}
      const quote=text=>text.split(/\r\n?|\n/).map(line=>'    '+line).join('\n')
      return {revision,markdown:messages.map(t=>'## User\n\n'+quote(t.prompt)+'\n\n## Stagehand\n\n'+quote(t.reply)).join('\n\n')}
    }
    if(action==='history'){
      if(!versions.length)fail(404,'Project unavailable.')
      // A link includes all retained revisions. Check the disclosure without
      // sending any project, attachment, credential or conversation content.
      return {history:history(),writable}
    }
    if(action==='open'||action==='download') {
      check(revision===undefined || valid(revision))
      const version=revision ? versions.find(x=>x.rev===revision) : versions[0]
      if(!version) fail(404,'Version unavailable.')
      if(action==='download'){
        const index=req.body.index
        check(valid(revision) && Number.isInteger(index) && index>=0 && index<version.pack?.parts.length)
        const part=version.pack.parts[index]
        const item=await blob.get(partPath(id,part),{access:'private',useCache:false})
        if(!item)fail(409,'Project resource unavailable. Reopen the project.')
        const bytes=Buffer.from(await new Response(item.stream).arrayBuffer())
        if(bytes.length!==part.length || digest(bytes).toString('hex')!==part.hash)
          fail(409,'Project resource damaged. Open an earlier version.')
        return {data:bytes.toString('base64')}
      }
      if(version.pack){
        if(req.body.transfer!==1)fail(409,'Update Studio to open this project with embedded files.')
        if(req.body.studioFiles!==1 && version.pack.files.some(entry=>entry.length===3))
          fail(409,'Update Studio to open this project with attachments.')
        version.document.bundle.resources={}
        return {document:version.document,files:version.pack.files,count:version.pack.parts.length,rev:version.rev,writable,history:history()}
      }
      return {document:version.document,rev:version.rev,writable,history:history()}
    }
    if(!writable)fail(403,'An edit link is required.')
    if(!creating && versions[0]?.rev!==base)fail(409,conflict)
    const pending=project.pending
    if(action==='upload'||action==='publish'){
      if(!pending || req.body.upload!==pending.upload)fail(409,conflict)
      if(Date.now()-pending.started>30*60*1000)fail(409,'Upload expired. Save again.')
      const remaining=pending.total-pending.parts.length*partSize
      if(action==='upload'){
        const {index,data}=req.body
        check(index===pending.parts.length && remaining>0 && typeof data==='string' && data.length<=Math.ceil(partSize/3)*4)
        const bytes=Buffer.from(data,'base64')
        check(bytes.length===Math.min(partSize,remaining) && bytes.toString('base64')===data)
        const part={key:uid(),length:bytes.length,hash:digest(bytes).toString('hex')}
        await blob.put(partPath(id,part),bytes,{access:'private',addRandomSuffix:false,contentType:'application/octet-stream'})
        pending.parts.push(part)
        // An ambiguous write failure might already have committed. Never delete a referenced part.
        try{await write(key,project,row.etag)}
        catch(e){if(e instanceof blob.BlobPreconditionFailedError)await discard(id,{parts:[part]});throw e}
        return {received:index+1}
      }
      check(remaining<=0)
    }
    if(!creating && !versions.length && action!=='publish')fail(409,conflict)
    let expired
    delete project.pending
    if(action==='rotate') {
      token=uid()
      project.hash=digest(token).toString('hex')
    } else {
      const data=portable(document,req.body.includeChat)
      if(req.body.files!==undefined){
        check(['create','save'].includes(action) && !Object.keys(data.bundle.resources).length)
        const total=manifest(req.body.files)
        if(creating)await reserve()
        project.pending={files:req.body.files,total,upload:uid(),started:Date.now(),parts:[]}
        await write(key,project,row?.etag)
        await discard(id,pending)
        return {id,upload:project.pending.upload,...(creating?{token}:{})}
      }
      if(creating)await reserve()
      const version={rev:uid(),date:Date.now(),document:data,chatConsent:req.body.includeChat===true && hasChat(data)}
      if(action==='publish'){
        check(!Object.keys(data.bundle.resources).length)
        version.pack={files:pending.files,parts:pending.parts}
        data.bundle.resources=null // Old readers must reject instead of silently losing assets.
      }
      versions.unshift(version)
      expired=versions.splice(5)[0]?.pack
    }
    await write(key,project,row?.etag)
    if(action!=='publish')await discard(id,pending)
    await discard(id,expired)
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
