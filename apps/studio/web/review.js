// A chat review is a self-contained text snapshot. No project lookup, model
// call or authority to write a project. Treat even the status as untrusted.
;(() => {
  const maxLink = 8000
  const page = document.getElementById('chat-review')
  const tag = (parent, name, text, cls) => {
    const el = document.createElement(name)
    if (cls) el.className = cls
    if (text) el.textContent = text
    parent.append(el)
    return el
  }
  const style = `
    .sh-review{box-sizing:border-box;display:flex;flex-direction:column;gap:12px;color:#edf3fc;background:#101824;
      font:15px/1.45 system-ui,sans-serif;letter-spacing:normal;user-select:text;text-align:left;width:min(660px,96vw);
      max-height:94dvh;padding:18px;margin:auto;overflow:auto;color-scheme:dark;touch-action:auto}
    dialog.sh-review:not([open]){display:none}
    dialog.sh-review{border:1px solid #394c63;border-radius:15px;box-shadow:0 24px 70px #0009}
    dialog.sh-review::backdrop{background:#030811ad}
    main.sh-review{max-height:none;min-height:100dvh;padding-top:clamp(18px,6vh,56px)}
    .sh-review h1{margin:0;font-size:20px;font-weight:600}
    .sh-review p{margin:0;color:#bdcadb;font-size:14px}
    .sh-review header,.sh-review footer,.sh-review nav{display:flex;flex-wrap:wrap;align-items:center;gap:8px;justify-content:space-between}
    .sh-review :is(button,textarea){appearance:auto;background:#1b2738;border:1px solid #3a4c65;color:inherit;
      padding:9px 12px;font:inherit;font-size:14px;border-radius:8px;cursor:pointer}
    .sh-review .primary{color:#8ff2d7;border-color:#40786f;background:#173936}
    .sh-review button:disabled{opacity:.5;cursor:default}
    .sh-review section{display:grid;gap:10px;overflow-y:auto;min-height:96px;overscroll-behavior:contain;touch-action:pan-y}
    .sh-review :is(label,article){display:block;padding:13px;border:1px solid #2a394c;border-radius:10px;background:#151f2e}
    .sh-review label{cursor:pointer}.sh-review label:has(:checked){border-color:#54c6b0}
    .sh-review input{margin:0 9px 0 0;accent-color:#58d9bb;width:16px;height:16px;vertical-align:middle}
    .sh-review strong{color:#adbed6;font-size:13px}
    .sh-review .reply{color:#70e1c6}
    .sh-review .line{display:block;white-space:pre-wrap;overflow-wrap:anywhere;margin:4px 0 12px;unicode-bidi:plaintext}
    .sh-review .line:last-child{margin-bottom:0}
    .sh-review textarea{box-sizing:border-box;width:100%;cursor:text;resize:vertical}
    .sh-review [role=status]{color:#efcb8f}
    @media(max-width:460px){.sh-review{padding:12px;gap:9px}.sh-review button{font-size:13px;padding:9px}}
  `
  // The exact reviewed text is also checked against the authenticated revision
  // on submission. Only an explicit second action writes a report.
  function consent({title,note,text,confirm,check,cancelText}){
    return new Promise(resolve=>{
      const dialog=document.createElement('dialog')
      dialog.className='sh-review'
      dialog.setAttribute('aria-label',title)
      tag(dialog,'style',style)
      tag(dialog,'h1',title)
      tag(dialog,'p',note)
      const body=tag(dialog,'section')
      const excerpt=tag(body,'article',text,'line')
      excerpt.tabIndex=0
      const actions=tag(dialog,'footer')
      const cancel=tag(actions,'button',cancelText||'Cancel')
      const approve=tag(actions,'button',confirm,'primary')
      if(check){
        const label=document.createElement('label')
        const opt=tag(label,'input')
        opt.type='checkbox'
        label.append(check)
        actions.before(label)
        approve.disabled=true
        opt.onchange=()=>{approve.disabled=!opt.checked}
      }
      cancel.onclick=()=>dialog.close()
      approve.onclick=()=>dialog.close('approve')
      dialog.onclose=()=>{
        dialog.remove()
        resolve(dialog.returnValue==='approve')
      }
      document.body.append(dialog)
      dialog.showModal()
    })
  }
  if(!page)window.stagehandConsent=consent
  function render(root, turns, edit) {
    root.className = 'sh-review'
    tag(root,'style',style)
    const heading = tag(root,'header')
    tag(heading,'h1',edit ? 'Share chat only' : 'Stagehand conversation')
    if (edit) tag(heading,'button','Close').onclick = () => root.close()
    tag(root,'p',edit ?
      'The link contains the checked messages. Anyone with it can read them. It cannot be revoked. Check for private details before copying.' :
      'Shared text selected by the sender. It can be edited before sharing and doesn’t grant access to a Schéma project.')
    const controls = tag(root,'nav')
    const count = tag(controls,'p')
    const list = tag(root,'section')
    const checks = []
    for (const [prompt,reply,status] of turns) {
      const block = tag(list,edit ? 'label' : 'article')
      if (edit) {
        const box = tag(block,'input')
        box.type = 'checkbox'
        box.checked = checks.length === turns.length-1
        checks.push(box)
      }
      tag(block,'strong','You')
      tag(block,'span',prompt,'line')
      tag(block,'strong','Stagehand · '+status,'reply')
      tag(block,'span',reply,'line')
    }
    const actions = tag(root,'footer')
    const textButton = tag(actions,'button','Copy text')
    const linkButton = edit && tag(actions,'button','Copy chat link','primary')
    const feedback = tag(root,'p')
    feedback.setAttribute('role','status')
    const fallback = tag(root,'textarea')
    fallback.hidden = true
    fallback.readOnly = true
    fallback.setAttribute('aria-label','Select and copy manually')
    let selected, link, toggle, generation = 0
    function update() {
      generation++
      selected = turns.filter((_,i)=>!edit || checks[i].checked)
      count.textContent = edit ? selected.length+' of '+turns.length+' selected' : selected.length+' shared'
      textButton.disabled = !selected.length
      fallback.hidden = true
      fallback.value = ''
      feedback.textContent = ''
      if (!edit) return
      toggle.textContent=selected.length===turns.length?'Clear all':'Select all'
      const data = encodeURIComponent(JSON.stringify(selected)).replace(/[!'()*]/g,c=>'%'+c.charCodeAt(0).toString(16).toUpperCase())
      link = new URL('review.html',location.href).href+'#v1='+data
      const tooLong = link.length > maxLink || selected.length > 100
      linkButton.disabled = !selected.length || tooLong
      if (tooLong) feedback.textContent = 'Too long for one link. Select fewer exchanges or copy text.'
    }
    async function copy(value, message) {
      const current = generation
      try {
        await navigator.clipboard.writeText(value)
        if (current === generation) feedback.textContent = message
      } catch {
        if (current !== generation) return
        feedback.textContent = 'Clipboard unavailable. Copy the selected text below.'
        fallback.hidden = false
        fallback.value = value
        fallback.select()
      }
    }
    textButton.onclick = ()=>copy(selected.map(([p,r,s])=>'You\n'+p+'\n\nStagehand · '+s+'\n'+r).join('\n\n'),'Text copied')
    if (edit) {
      list.onchange = update
      toggle = tag(controls,'button','Select all')
      toggle.onclick = ()=>{
        const value = !checks.every(box=>box.checked)
        for (const box of checks) box.checked=value
        update()
      }
      linkButton.onclick = ()=>copy(link,'Chat link copied')
    }
    update()
  }
  function openSnapshot() {
    try {
      if (location.href.length>maxLink || !location.hash.startsWith('#v1=')) throw Error()
      const rows = JSON.parse(decodeURIComponent(location.hash.slice(4)))
      if (!Array.isArray(rows) || !rows.length || rows.length>100 ||
          !rows.every(row=>Array.isArray(row)&&row.length===3&&row.every(s=>typeof s==='string'))) throw Error()
      page.replaceChildren()
      render(page,rows,false)
    } catch {
      page.textContent = 'This chat link is incomplete or invalid. Ask the sender for a new link.'
    }
  }
  if (page) {
    window.addEventListener('hashchange',openSnapshot)
    openSnapshot()
    return
  }
  // The author may have pasted a link into the prompt. Show the same
  // redactions in the picker and both clipboard formats.
  const redact = text => text
    .replace(/\b(project|classic|edit|invite|token)=[A-Za-z0-9_-]{32,}/gi,'$1=[hidden]')
    .replace(/\bsk-[A-Za-z0-9_-]{20,}/g,'[hidden]')
  window.stagehandReview = rows => {
    if(document.querySelector('dialog.sh-review[open]'))return
    document.querySelector('dialog.sh-review')?.remove()
    const dialog=tag(document.body,'dialog')
    dialog.setAttribute('aria-label','Share chat only')
    dialog.onclose=()=>dialog.remove()
    for(const event of ['keydown','keyup','paste','copy','cut'])dialog.addEventListener(event,e=>e.stopPropagation())
    render(dialog,rows.map(row=>row.map(redact)),true)
    dialog.showModal()
    const list=dialog.querySelector('section')
    list.scrollTop=list.scrollHeight
  }
})()
