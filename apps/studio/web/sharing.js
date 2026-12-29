// Browser transport only. The Rust project and panel own all authored state.
(() => {
  const fragment = new URLSearchParams(location.hash.slice(1))
  window.addEventListener('hashchange',()=>{
    const next=new URLSearchParams(location.hash.slice(1))
    if(!next.has('project')&&!next.has('invite')) return
    if(confirm('Open this link and discard any unsaved changes?')) location.reload()
    else history.replaceState(null,'',location.pathname+location.search)
  })
  const opening = fragment.get('project')
  const editor = fragment.get('edit')
  if (fragment.has('invite')) {
    const invite = fragment.get('invite')
    if (/^[A-Za-z0-9_-]{32}$/.test(invite)) sessionStorage.setItem('temple.invite',invite)
  }
  if (opening || fragment.has('invite') || editor)
    history.replaceState(null,'',location.pathname+location.search)
  let active, pending, result='', epoch=0
  const link = edit => {
    const url = new URL('/',location.origin)
    const hash = new URLSearchParams({project:active.id})
    if (edit) hash.set('edit',active.token)
    url.hash=hash.toString()
    return url.href
  }
  const emit = (message,extra={}) => {
    result=JSON.stringify({message,linked:!!active,write:!!active?.token,...extra})
  }
  window.studioCloudTake=()=>{const value=result;result='';return value}
  window.studioCloudReset=()=>{active=null;result='';epoch++}
  window.studioCloudStart=()=>{
    if(!opening) return false
    window.studioCloud(JSON.stringify({action:'open',id:opening,token:editor||undefined}))
    return true
  }
  window.studioCloud=async raw=>{
    const r=JSON.parse(raw)
    const {action}=r
    if(action==='accept'){active=pending;pending=null;return}
    const base=epoch
    try{
      if(action==='edit'||action==='view'){
        if (!active || action==='edit'&&!active.token) throw Error('Create a shared project first')
        await navigator.clipboard.writeText(link(action==='edit'))
        if(base===epoch) emit(action==='edit'?'Edit link copied':'View link copied')
        return
      }
      if(action==='rotate'&&!confirm('Replace the edit link? Previous editors will lose write access.')){
        emit('Kept current edit link');return
      }
      if(action==='save'||action==='rotate') Object.assign(r,active)
      const res=await fetch('/api/projects',{method:'POST',headers:{'Content-Type':'application/json'},
        body:JSON.stringify(r),cache:'no-store',redirect:'error',signal:AbortSignal.timeout(30000)})
      const reply=await res.json()
      if(base!==epoch)return
      if(action==='open' && res.status===404 && location.hostname==='schema-temple-builder.vercel.app'){
        // Original Temple links use the same fragment but a separate store.
        location.replace('/classic.html#'+fragment.toString())
        return
      }
      if(!res.ok||!reply.rev)throw Error(reply.error||'Version not saved')
      if(action==='open'){
        pending={id:r.id,token:reply.writable?r.token:undefined,base:reply.rev}
        emit(reply.writable?'Opened for editing':'Opened a view copy',
          {bundle:reply.document.bundle,linked:true,write:reply.writable})
      } else {
        active={id:reply.id,token:reply.token||active?.token,base:reply.rev}
        emit(action==='save'?'Version saved':action==='rotate'?'Copy your new edit link':'Saved. Choose a link to copy.')
      }
    }catch(e){if(base===epoch)emit(e instanceof SyntaxError?'Hosted sharing unavailable':e.message||'Could not share')}
  }
})()
