// Browser transport only. The Rust project and panel own all authored state.
(() => {
  let recordingSession
  window.stagehandRecordingSession=async()=>{
    if(!document.querySelector('script[data-recording="30"]'))return null
    if(!recordingSession){
      const ok=await window.stagehandConsent({
        title:'Hosted Stagehand records chats',
        note:'For 30 days, Temple admins can review your messages, recent chat history, replies, scene and stack context, proposed edits and errors to diagnose and replay problems.',
        text:'Keep sensitive details out of prompts and project labels. Cancel to stay local. Local recipes are never recorded.',
        confirm:'Continue and send'
      })
      if(!ok)throw Error('Cancelled')
      recordingSession=crypto.randomUUID()
    }
    return recordingSession
  }
  const fragment = new URLSearchParams(location.hash.slice(1))
  window.addEventListener('hashchange',()=>{
    const next=new URLSearchParams(location.hash.slice(1))
    if(!next.has('project')&&!next.has('invite')&&!next.has('classic')) return
    if(confirm('Open this link and discard any unsaved changes?')) location.reload()
    else history.replaceState(null,'',location.pathname+location.search)
  })
  const opening = fragment.get('project')
  const snapshot = fragment.get('revision') ?? fragment.get('version')
  const classic = fragment.get('classic')
  const editor = snapshot === null ? fragment.get('edit') : null
  function acceptInvite(){
    if(classic!==null||snapshot!==null||!fragment.has('invite'))return
    const invite = fragment.get('invite')
    if (/^[A-Za-z0-9_-]{32}$/.test(invite)) sessionStorage.setItem('temple.invite',invite)
  }
  if(!opening)acceptInvite()
  if (classic!==null || opening || fragment.has('invite') || editor)
    history.replaceState(null,'',location.pathname+location.search)
  let active, pending, classicSource, result='', epoch=0
  // An editor in a different tab can publish chat or rotate the edit link.
  // Only refresh the disclosure. Advancing active.base would let a stale
  // document overwrite a newer version on the next Save.
  async function checkLink(source,edit,cancel){
    const timeout=AbortSignal.timeout(15000)
    const res=await fetch('/api/projects',{method:'POST',headers:{'Content-Type':'application/json'},
      body:JSON.stringify({action:'history',id:source.id,token:edit?source.token:undefined}),
      cache:'no-store',redirect:'error',signal:cancel?AbortSignal.any([cancel,timeout]):timeout})
    if(!res.ok)throw Error('Cannot check this link. Try again.')
    const {history,writable}=await res.json()
    if(active!==source)throw Error('Project changed. Review sharing again.')
    if(!Array.isArray(history)||!history.length||!history.every(v=>typeof v?.rev==='string'&&typeof v.chat==='boolean'&&Number.isFinite(v.date)))
      throw Error('Cannot verify shared history.')
    return {history,writable:writable===true}
  }
  const sameHistory=(a,b)=>a.length===b.length&&a.every((v,i)=>v.rev===b[i].rev&&v.chat===b[i].chat)
  const newerVersion=source=>!!source?.history.length && source.history[0].rev!==source.base
  const link = (edit,revision=active.snapshot) => {
    const url = new URL('/',location.origin)
    const hash = new URLSearchParams({project:active.id})
    if (revision) hash.set('revision',revision)
    if (edit) hash.set('edit',active.token)
    url.hash=hash.toString()
    return url.href
  }
  const emit = (message,extra={},source=active) => {
    result=JSON.stringify({message,linked:!!source,write:!!source?.token,
      savedChat:!!source?.history.some(v=>v.rev===source.base&&v.chat===true),snapshot:!!source?.snapshot,newerVersion:newerVersion(source),chatInHistory:source?.history.some(v=>v.chat!==false)??false,
      versions:source?.history.map(({date,chat})=>
        new Date(date).toLocaleString(undefined,{dateStyle:'medium',timeStyle:'medium'})+(chat?' · Chat':''))||[],...extra})
  }
  window.studioCloudTake=()=>{const value=result;result='';return value}
  let closeInvite=()=>{}
  window.studioCloudCloseInvite=()=>closeInvite()
  window.studioCloudReset=()=>{closeInvite();document.querySelector('dialog.sh-review')?.close();active=null;classicSource=null;result='';epoch++}
  // Keep administrator credentials and bearer links out of the Rust document,
  // inspection data, command history and rendered scene. This panel is non-modal.
  function invitePanel() {
    if(document.querySelector('#aiInvite'))return
    const panel=document.createElement('aside')
    panel.id='aiInvite'
    panel.setAttribute('aria-label','Stagehand invites')
    panel.innerHTML=`
    <style>
    #aiInvite{position:fixed;z-index:999;top:74px;right:16px;width:min(350px,calc(100vw - 32px));max-height:calc(100dvh - 92px);overflow:auto;padding:17px;box-sizing:border-box;border:1px solid #42556a;border-radius:10px;background:#141d2b;color:#eff4ff;box-shadow:0 12px 42px #0009;font:13px/1.45 system-ui;user-select:text}
    #aiInvite form,#aiInvite label{display:grid;gap:7px}
    #aiInvite form{gap:13px;margin:0}
    #aiInvite header,#aiInvite .option{display:flex;align-items:center;gap:9px}
    #aiInvite header{justify-content:space-between;font-size:15px}
    #aiInvite small{color:#afbed0;font-size:12px}
    #aiInvite input:not([type=checkbox]),#aiInvite button{box-sizing:border-box;width:100%;background:#0b131f;border:1px solid #39495d;border-radius:6px;color:inherit;padding:9px;font:inherit}
    #aiInvite input{accent-color:#77dec6;min-width:0}
    #aiInvite button{cursor:pointer;background:#26334a;font-weight:600}
    #aiInvite button[type=submit]{background:#77dec6;color:#0a1720}
    #aiInvite header button{padding:3px 8px;width:auto}
    #aiInvite :disabled{opacity:.55;cursor:default}
    #aiInvite output{color:#ffd397}
    #aiInvite [hidden]{display:none}
    </style>
    <form autocomplete="off" method="post">
    <header><strong>Stagehand · AI invite</strong><button type="button" aria-label="Close invite panel">×</button></header>
    <button type="button" data-mode>Revoke an existing invite…</button>
    <small data-info>Each link lasts seven days. AI requests are billed to the host. Share the link privately.</small>
    <label hidden>AI invite link<input type="password" name="targetLink" autocomplete="off" maxlength="2048"></label>
    <label>Administrator code<input type="password" name="code" autocomplete="off" maxlength="512" required></label>
    <label>Draft requests<input name="quota" type="number" min="1" step="1" value="50" required></label>
    <label class="option"><input name="unlimited" type="checkbox">Unlimited drafts</label>
    <label class="option"><input name="project" type="checkbox">Include project editing access</label>
    <small data-tip></small>
    <button type="submit">Create invite link</button>
    <output aria-live="polite"></output>
    <input name="link" aria-label="AI invite link" readonly hidden>
    <button type="button" data-copy hidden>Copy invite link</button>
    </form>`
    document.body.append(panel)
    const form=panel.querySelector('form')
    const {code,quota,unlimited,project,link,targetLink}=form.elements
    const mode=form.querySelector('[data-mode]'),info=form.querySelector('[data-info]')
    const instructions=info.textContent
    let revoking=false
    const status=form.querySelector('output'), submit=form.querySelector('[type=submit]')
    const copy=form.querySelector('[data-copy]'),tip=form.querySelector('[data-tip]')
    const controller=new AbortController()
    closeInvite=()=>{
      controller.abort()
      code.value=link.value=targetLink.value=''
      panel.remove()
      closeInvite=()=>{}
    }
    panel.querySelector('header button').onclick=closeInvite
    for(const type of ['keydown','keyup','keypress','paste','copy','cut','pointerdown','wheel']){
      panel.addEventListener(type,e=>{
        e.stopPropagation()
        if(type==='keydown'&&e.key==='Escape')closeInvite()
      })
    }
    let reviewed=active?.history,editReplaced=false
    project.disabled=!active?.token
    tip.textContent=project.disabled?'To include editing, save a shared project first.':'Project editing is optional and can outlast AI access.'
    if(!project.disabled && active.history.some(v=>v.chat!==false))
      tip.textContent+=' Project links also share saved chat history.'
    unlimited.onchange=()=>{
      quota.disabled=unlimited.checked
      status.textContent=unlimited.checked?'Anyone with the link can spend without a draft limit until it expires.':''
    }
    mode.onclick=()=>{
      revoking=!revoking
      mode.textContent=revoking?'Create an invite instead':'Revoke an existing invite…'
      info.textContent=revoking?'Stop new AI requests for everyone using this invite. Existing drafts and project editing access stay intact. To stop editing too, replace the edit link in Share.':instructions
      for(const input of [quota,project,unlimited])input.parentElement.hidden=revoking
      tip.hidden=revoking
      targetLink.parentElement.hidden=!revoking
      targetLink.required=revoking
      targetLink.value=revoking?link.value:''
      link.value=code.value=status.textContent=''
      link.hidden=copy.hidden=true
      code.parentElement.hidden=submit.hidden=false
      submit.textContent=revoking?'Revoke AI access':'Create invite link'
      quota.disabled=revoking||unlimited.checked
      project.disabled=revoking||editReplaced||!active?.token
      unlimited.disabled=revoking
      const focus=revoking&&!targetLink.value?targetLink:code
      focus.focus()
    }
    code.focus()
    form.onsubmit=async e=>{
      e.preventDefault()
      if(submit.disabled)return
      if(revoking){
        let token
        try{
          const url=new URL(targetLink.value.trim())
          const params=new URLSearchParams(url.hash.slice(1))
          if(url.origin===location.origin&&params.getAll('invite').length===1)token=params.get('invite')
        }catch{}
        if(!/^[-_a-zA-Z0-9]{32}$/.test(token||'')){
          status.textContent='Paste an AI invite link from this site.'
          return
        }
        const body=JSON.stringify({action:'revoke',code:code.value,invite:token})
        code.value=''
        mode.disabled=submit.disabled=targetLink.disabled=true
        status.textContent='Revoking AI access…'
        try{
          const response=await fetch('/api/invites',{method:'POST',headers:{'Content-Type':'application/json'},body,signal:controller.signal,cache:'no-store',redirect:'error'})
          const data=await response.json()
          if(controller.signal.aborted)return
          if(!response.ok||data.revoked!==true){
            status.textContent=data.error||'Could not revoke AI access.'
            return
          }
          targetLink.value=''
          status.textContent='AI access revoked. Project access is unchanged.'
        }catch{status.textContent='Could not confirm revocation. Try again.'}
        finally{mode.disabled=submit.disabled=targetLink.disabled=false}
        return
      }
      const limit=unlimited.checked?'unlimited':quota.valueAsNumber
      if(limit!=='unlimited'&&(!Number.isSafeInteger(limit)||limit<1))return
      const url=new URL(project.checked&&active?.token?window.location.origin+'/#'+new URLSearchParams({project:active.id,edit:active.token}):window.location.origin+'/')
      const fragment=new URLSearchParams(url.hash.slice(1))
      const body=JSON.stringify({action:'invite',code:code.value,limit})
      code.value=''
      mode.disabled=submit.disabled=unlimited.disabled=project.disabled=quota.disabled=true
      copy.hidden=link.hidden=true
      status.textContent='Creating invite…'
      try{
        if(fragment.has('edit')){
          const {history,writable}=await checkLink(active,true,controller.signal)
          if(controller.signal.aborted)return
          if(!writable){
            editReplaced=true
            project.checked=false
            project.disabled=true
            tip.textContent='This edit link was replaced. You can still invite someone to use AI only.'
            status.textContent='No invite created.'
            return
          }
          if(!sameHistory(reviewed,history)){
            reviewed=history
            tip.textContent=history.some(v=>v.chat)?'The project link now includes saved chat history.':'The project link includes all saved versions.'
            status.textContent='Versions changed. Review access and enter the code again.'
            return
          }
        }
        const response=await fetch('/api/invites',{method:'POST',headers:{'Content-Type':'application/json'},body,signal:controller.signal,cache:'no-store',redirect:'error'})
        const data=await response.json()
        if(controller.signal.aborted)return
        if(!response.ok||!/^[-_a-zA-Z0-9]{32}$/.test(data.invite||'')){
          status.textContent=data.error||'Could not issue invite.'
          return
        }
        fragment.set('invite',data.invite)
        url.hash=fragment.toString()
        link.value=url.href
        copy.hidden=link.hidden=false
        for(const input of [quota,unlimited,project])input.disabled=true
        submit.hidden=code.parentElement.hidden=true
        status.textContent=(limit==='unlimited'?'Unlimited drafts':limit+' drafts')+' · 7 days · '+(fragment.has('edit')?'Includes editing':'AI only')
      }catch{status.textContent='Invite service unavailable.'}
      finally{
        mode.disabled=submit.disabled=false
        if(link.hidden){
          unlimited.disabled=false
          quota.disabled=unlimited.checked
          project.disabled=editReplaced||!active?.token
        }
      }
    }
    copy.onclick=async()=>{
      link.select()
      try{await navigator.clipboard.writeText(link.value);status.textContent='Invite copied.'}
      catch{status.textContent='Copy the selected link.'}
    }
  }
  window.studioCloudStart=()=>{
    if(classic!==null){
      window.studioCloud(JSON.stringify({action:'classic',id:classic,revision:fragment.get('version')??undefined}))
      return true
    }
    if(!opening) return false
    window.studioCloud(JSON.stringify({action:'open',id:opening,token:editor||undefined,revision:snapshot??undefined}))
    return true
  }
  async function report(source,remove){
    if(!source?.token)throw Error('Open an editable project first.')
    const {id,token,base:revision}=source
    const current=()=>active===source && source.token===token && source.base===revision
    async function post(payload){
      if(!current())throw Error('Project changed. Review again.')
      const res=await fetch('/api/reports',{method:'POST',headers:{'Content-Type':'application/json'},
        body:JSON.stringify({id,token,...payload}),cache:'no-store',redirect:'error',signal:AbortSignal.timeout(20000)})
      if(res.status===503)throw Error('Reports are off on this server. Use Share chat only.')
      if(!res.ok)throw Error(res.status===403?'Edit access required.':'Report unavailable. Check the saved version.')
      return res.json()
    }
    if(remove){
      const reportId=prompt('Paste the report ID to permanently delete it from this project.')
      if(!reportId)return 'Kept reports'
      if(!/^[A-Za-z0-9_-]{32}$/.test(reportId))throw Error('Invalid report ID.')
      if(!confirm('Delete this development report?'))return 'Kept report'
      await post({action:'delete',reportId})
      return 'Report deleted'
    }
    const data=await post({action:'preview',revision})
    if(!current() || !Array.isArray(data.messages)||data.revision!==revision||data.ttlDays!==7)throw Error('Preview unavailable.')
    const text=data.messages.map(m=>'You\n'+m.prompt+'\n\nStagehand\n'+m.reply).join('\n\n')
    const ok=await window.stagehandConsent({title:'Review development report',
      note:'From the saved version. Developers with the report ID can read this text and its revision for seven days. Check for personal details. No scene or unsaved messages are attached.',
      text,confirm:'Send report',check:'I agree to share this redacted conversation with developers.'})
    if(!ok)return 'Report cancelled'
    const info=await post({action:'submit',revision,preview:data.preview,consent:true})
    if(!current())return 'Project changed'
    const removeNow=await window.stagehandConsent({title:'Report ready',
      note:'Save this ID to share with developers or delete the report later. Access ends '+new Date(info.expiresAt).toLocaleString()+'.',
      text:info.reportId,confirm:'Delete report',cancelText:'Done'})
    if(removeNow){
      await post({action:'delete',reportId:info.reportId})
      return 'Report deleted'
    }
    return 'Report sent'
  }
  window.studioCloud=async raw=>{
    const r=JSON.parse(raw)
    const {action}=r
    if(action==='review'){window.stagehandReview(r.rows);return}
    if(action==='invite'){invitePanel();return}
    if(action==='accept'){active=pending;pending=null;return}
    if(action==='discard'){pending=null;return}
    const base=epoch
    let sentWrite=false
    try{
      if(action==='report'||action==='removeReport'){
        const message=await report(active,action==='removeReport')
        if(base===epoch)emit(message)
        return
      }
      if((action==='save'||action==='create')&&r.includeChat){
        const chat=r.document.bundle.project.scene?.extensions?.['schema.stagehand']
        if(chat){
          if(chat.version!==1||!Array.isArray(chat.messages))throw Error('Cannot review this chat format. Save without chat.')
          const text=chat.messages.map(m=>'You\n'+m.prompt+'\n\nStagehand · '+m.status+'\n'+m.reply).join('\n\n')
          const ok=await window.stagehandConsent({title:'Review chat before saving',
            note:chat.messages.length+' exchanges. Anyone with this project link can read them. Saved versions may keep earlier conversations. Applied edits also retain their change history.',
            text,confirm:'Save with chat'})
          if(base!==epoch)return
          if(!ok){emit('Save cancelled');return}
        }
      }
      if(action==='cancelClassic'){
        classicSource=null
        emit('Import cancelled')
        return
      }
      if(action==='classicVersion'){
        const version=classicSource?.rows[r.index]?.rev
        if(!version)throw Error('Choose a Classic link again.')
        openClassic(classicSource.id,version)
        classicSource=null
        return
      }
      if(action==='importClassic'){
        classicSource=null
        const raw=prompt('Paste a Classic Temple Builder link. Choose a saved version to open as a separate Studio copy.')
        if(!raw){emit('Import cancelled');return}
        let url
        try{url=new URL(raw.trim())}catch{}
        const params=new URLSearchParams(url?.hash.slice(1))
        const id=params.get('project'), version=params.get('version')
        const valid=v=>typeof v==='string' && /^[A-Za-z0-9_-]{32}$/.test(v)
        if(url?.origin!=='https://schema-temple-builder.vercel.app'||url.pathname!=='/'||
          url.username||url.password||params.has('revision')||!valid(id)||(version!==null&&!valid(version)))
          throw Error('Use a Classic Temple project or version link.')
        if(version!==null){
          openClassic(id,version)
          return
        }
        const {reply}=await post({action:'classicHistory',id})
        if(base!==epoch)return
        const rows=reply.classicHistory
        if(!Array.isArray(rows)||!rows.length||rows.length>5||!rows.every(v=>valid(v?.rev)))
          throw Error('Classic history unavailable.')
        const classicVersions=rows.map(({date,chat},i)=>{
          const when=date?new Date(date).toLocaleString(undefined,{dateStyle:'short',timeStyle:'medium'}):'Version '+(rows.length-i)
          return (chat?'Chat · ':'')+when
        })
        classicSource={id,rows}
        emit('Choose a Classic version',{classicVersions})
        return
      }
      if(action==='version'){
        const item=active?.history[r.index]
        if(!item)throw Error('Version unavailable')
        window.open(link(false,item.rev),'_blank','noopener,noreferrer')
        emit('Allow pop-ups to open a new tab.')
        return
      }
      if(action==='refresh'){
        if(!active)throw Error('Open a shared project first')
        await refreshVersions(active,base)
        return
      }
      if(action==='edit'||action==='view'){
        if (!active || action==='edit'&&!active.token) throw Error('Create a shared project first')
        const {history,writable}=await checkLink(active,action==='edit')
        if(base!==epoch)return
        const changed=!sameHistory(active.history,history)
        active.history=history
        if(action==='edit'&&!writable){
          delete active.token
          closeInvite()
          emit('Edit link replaced. Save a copy.')
          return
        }
        if(active.snapshot&&!history.some(v=>v.rev===active.snapshot)){
          emit('Version expired. Save a copy.')
          return
        }
        if(changed){
          emit(history.some(v=>v.chat)?'Chat included. Review before copying.':'Versions changed. Review before copying.')
          return
        }
        await navigator.clipboard.writeText(link(action==='edit'))
        if(base===epoch) emit(action==='edit'?'Edit link copied':'View link copied')
        return
      }
      if(action==='rotate'&&!confirm('Replace the edit link? Previous editors will lose write access.')){
        emit('Kept current edit link');return
      }
      if(action==='save'||action==='rotate'){
        if(!active?.token)throw Error('Create a separate copy first')
        if(newerVersion(active))throw Error('Newer version online. Save a copy.')
        const {id,token,base}=active
        Object.assign(r,{id,token,base})
      }
      if(action==='save' && active?.legacyKeys?.length){
        // Preserve the old wire layout only on the original link. Rust
        // supplies the current, privacy-filtered values for every save.
        const scene=r.document.bundle.project.scene
        const records=scene?.extensions||{}
        r.document.extensions=Object.fromEntries(active.legacyKeys
          .filter(id=>Object.hasOwn(records,id)).map(id=>[id,records[id]]))
        for(const id of active.legacyKeys){
          if(!active.mirrored.has(id) && !Object.hasOwn(scene?.extension_versions||{},id))delete records[id]
        }
      }
      async function post(body){
        if(base!==epoch)throw Error('Project changed')
        // Only a final write can have advanced the shared head or revoked
        // our editor link if the connection dies before we read its reply.
        sentWrite=body.action==='rotate'||(action==='save'&&
          (body.action==='publish'||(body.action==='save'&&!r.parts)))
        const res=await fetch('/api/projects',{method:'POST',headers:{'Content-Type':'application/json'},
          body:JSON.stringify(body),cache:'no-store',redirect:'error',signal:AbortSignal.timeout(30000)})
        const reply=await res.json()
        if(!res.ok)
          throw Object.assign(Error(reply.error||'Transfer failed'),{status:res.status})
        return {res,reply}
      }
      function openClassic(id,version){
        const target=new URL('/?workspace=build',location.origin)
        target.hash=new URLSearchParams({classic:id,version}).toString()
        window.open(target.href,'_blank','noopener,noreferrer')
        emit('Allow pop-ups to open the Classic copy.')
      }
      const {parts,...request}=r
      if(action==='create'){
        const bytes=crypto.getRandomValues(new Uint8Array(24))
        request.creationKey=btoa(String.fromCharCode(...bytes)).replaceAll('+','-').replaceAll('/','_')
      }
      if(action==='open'){request.transfer=1;request.studioFiles=1}
      async function commit(body){
        const creating=action==='create' && (body.action==='publish'||!parts)
        const confirmed=reply=>reply?.id && reply.rev && reply.history?.length===1 &&
          reply.history[0]?.rev===reply.rev && (body.action==='publish'?reply.id===body.id:reply.token)
        try{
          const result=await post(body)
          if(creating && !confirmed(result.reply))throw Error('Version not saved')
          return result
        }catch(error){
          if(!creating || base!==epoch || error.status<500)throw error
          // Metadata only. Never replay the upload or accept a different head.
          try{
            const recovered=await post({action:'recover',creationKey:request.creationKey})
            if(confirmed(recovered.reply))return recovered
          }catch{}
          throw Error('Save unconfirmed. Download a backup.')
        }
      }
      let {res,reply}=await commit(request)
      if(action==='classic'){
        if(base!==epoch)return
        if(!reply.classic)throw Error('Classic reader unavailable')
        emit('Classic copy',{classic:reply.classic},null)
        return
      }
      if(parts){
        if(!reply.upload||!reply.id)throw Error('Hosting update required for project files')
        const ticket={id:reply.id,token:reply.token||r.token,base:r.base,upload:reply.upload}
        for(const [index,data] of parts.entries()){
          const ack=await post({...ticket,action:'upload',index,data})
          if(ack.reply.received!==index+1)throw Error('Incomplete project upload')
        }
        reply=(await commit({...ticket,action:'publish',document:r.document,includeChat:r.includeChat})).reply
        if(action==='create')reply.token=ticket.token
      }
      if(base!==epoch)return
      if(!res.ok||!reply.rev)throw Error(reply.error||'Version not saved')
      const history=reply.history||[]
      if(action==='open'){
        let resources={}
        if(reply.files){
          const emptyAllowed=reply.files.some(entry=>entry[0]==='studio'&&entry.length===3)
          if(!Number.isInteger(reply.count)||reply.count<(emptyAllowed?0:1)||reply.count>4)throw Error('Invalid project resource count')
          const parts=[]
          for(let index=0;index<reply.count;index++){
            const part=await post({action:'download',id:r.id,revision:reply.rev,index})
            parts.push(part.reply.data)
          }
          if(base!==epoch)return
          resources={files:reply.files,parts}
        }
        const legacyKeys=Object.keys(reply.document.extensions||{})
        acceptInvite()
        const inner=reply.document.bundle.project.scene?.extensions||{}
        pending={id:r.id,token:reply.writable&&!r.revision?r.token:undefined,base:reply.rev,
          snapshot:r.revision,history,legacyKeys,mirrored:new Set(legacyKeys.filter(id=>Object.hasOwn(inner,id)))}
        emit(r.revision?'Snapshot · Share to save a copy':reply.writable?'Opened for editing':'Opened a view copy',
          {bundle:reply.document.bundle,legacyExtensions:reply.document.extensions,...resources},pending)
      } else {
        if(action!=='save')closeInvite()
        active={id:reply.id,token:action==='save'?active.token:reply.token,base:reply.rev,history,
          legacyKeys:action==='create'?[]:active?.legacyKeys,mirrored:action==='create'?null:active?.mirrored}
        emit(action==='save'?'Version saved':action==='rotate'?'Copy your new edit link':'Saved. Choose a link to copy.',
          {saved:action==='create'||action==='save'})
      }
    }catch(e){
      if(base!==epoch)return
      if((action==='save'||action==='rotate') && (e.status===409||e.status===403)){
        try { await refreshVersions(active,base,e.message);return }
        catch { if(base!==epoch)return }
      }
      if(sentWrite && (!e.status || e.status>=500)){
        // A newer revision could also belong to another editor. Keep the
        // original base, dirty state and undo history until the user reviews it.
        const message=action==='save'?'Save unconfirmed. Download a backup.':'Link change unconfirmed. Refresh versions.'
        try { await refreshVersions(active,base,message) }
        catch { if(base===epoch)emit(message) }
        return
      }
      emit(e instanceof SyntaxError?'Hosted sharing unavailable':e.message||'Could not share')
    }
  }
  async function refreshVersions(source,base,failure){
    // Refresh metadata only. Never rebase this tab or retry a failed write.
    const {history,writable}=await checkLink(source,!!source.token)
    if(base!==epoch || source!==active)return
    source.history=history
    if(source.token&&!writable){
      delete source.token
      closeInvite()
      emit('Edit link replaced. Save a copy.')
    }else if(newerVersion(source)){
      emit('Local work kept. Latest opens read-only.')
    }else{
      emit(failure||'Saved versions up to date')
    }
  }
})()
