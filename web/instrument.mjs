import {instrument} from './instrument-sdk.mjs'

const el=id=>document.getElementById(id)
const main=document.querySelector('main')
const slider=el('slider'), axis=el('axis'), choice=el('action')
const axes=kind=>kind==='vector'?'XYZ':kind==='color'?'RGBA':''
const numeric=kind=>kind==='float'||kind==='integer'
const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b)
const number=x=>String(+x.toPrecision(8))
const display=(d,v)=>{
  switch(d.kind){
    case 'integer': return String(v)
    case 'float': return v.toFixed(3)
    case 'bool': return v?'On':'Off'
    case 'enum': return d.options[v]??String(v)
    case 'vector': return v.map((x,i)=>'XYZ'[i]+' '+number(x)).join('  ')
    case 'json': return JSON.stringify(v)
    default: return String(v)
  }
}
function element(tag,props={},...children){
  const node=Object.assign(document.createElement(tag),props)
  node.append(...children)
  return node
}
function options(list){return list.map(([id,text])=>new Option(text,id))}
function scalar(id,kind){
  return element('input',{id,type:'number',required:true,step:kind==='integer'?'1':'any',inputMode:'decimal'})
}
function readNumber(input){
  if(!input.reportValidity()||!Number.isFinite(input.valueAsNumber))throw Error('Enter a valid number.')
  return input.valueAsNumber
}

// The direct editor and every button argument use the same value codec.
function field(d,id,title,initial){
  const kind=d.kind
  const root=element('div',{className:'editor'})
  const row=element('label',{htmlFor:id},title,root)
  let read,write
  if(kind==='vector'){
    const inputs=[...'XYZ'].map((axis,i)=>{
      const input=scalar(id+'-'+i,'float')
      input.setAttribute('aria-label',title+' '+axis)
      root.append(element('label',{},axis,input))
      return input
    })
    read=()=>inputs.map(readNumber)
    write=v=>inputs.forEach((input,i)=>input.value=v[i])
  }else if(kind==='color'){
    const picker=element('input',{type:'color'})
    picker.setAttribute('aria-label',title+' picker')
    const text=element('input',{id,required:true,pattern:'#[0-9a-fA-F]{6}([0-9a-fA-F]{2})?',maxLength:9})
    picker.oninput=()=>text.value=picker.value.toUpperCase()+text.value.slice(7,9)
    text.oninput=()=>{if(text.validity.valid)picker.value=text.value.slice(0,7)}
    root.append(picker,text)
    read=()=>{
      if(!text.reportValidity())throw Error('Use #RRGGBB or #RRGGBBAA.')
      return text.value.toUpperCase()
    }
    write=v=>{text.value=v;picker.value=v.slice(0,7)}
  }else if(kind==='enum'||kind==='bool'){
    const names=kind==='enum'?d.options:['Off','On']
    const select=element('select',{id},...options(names.map((name,i)=>[i,name])))
    root.append(select)
    read=()=>kind==='bool'?select.value==='1':Number(select.value)
    write=v=>select.value=Number(v)
  }else if(numeric(kind)){
    const input=scalar(id,kind)
    root.append(input)
    read=()=>readNumber(input)
    write=v=>input.value=v
  }else{
    const input=element('textarea',{id,rows:kind==='json'?4:2,spellcheck:false})
    root.append(input)
    read=()=>{
      if(kind==='string')return input.value
      try{return JSON.parse(input.value)}catch{throw Error('Check the JSON syntax.')}
    }
    write=v=>input.value=kind==='json'?JSON.stringify(v,null,2):v
  }
  write(initial)
  return {row,read,write}
}

let client, item, snapshot, editor, editing, drag, holding, busy, signature, error
let surface, loading, selected, sessionScope
const accepted=d=>d.typed_value??d.value
const authored=d=>d.typed_authored??d.authored
function announce(message,tone=''){
  const status=el('status')
  if(status.textContent!==message)status.textContent=message
  status.title=snapshot&&!tone?message+' · Revision '+snapshot.revision:message
  status.dataset.tone=tone
}
function disconnect(message){
  const previous=client
  surface?.close()
  surface=loading=selected=sessionScope=undefined
  document.body.classList.remove("surface")
  el("bank").replaceChildren()
  el("instance").textContent=el("surfaceName").textContent=""
  client=item=snapshot=editor=editing=drag=holding=busy=signature=error=undefined
  if(previous)previous.cancel().catch(()=>{}).finally(()=>previous.disconnect())
  main.hidden=true
  for(const id of ['editor','fields','buttons','accepted','label','restore','axis','action','info','status'])el(id).replaceChildren()
  el('token').value=''
  el('login').hidden=false
  el('message').hidden=false
  el('message').textContent=message
}
async function failure(c,e){
  if(c!==client)return
  if([400,409,422].includes(e.status)){
    drag=holding=busy=false
    error=e.status===409?'The control changed or is in use. Check the current value.':'The host rejected this value. Check the setting.'
    try{await c.refresh();return}catch{}
  }
  if(c===client)disconnect('Control unavailable. Check the host and grant, then reconnect.')
}

function render(){
  if(!item)return
  for(const b of el('bank').children)b.disabled=!!(drag||holding||busy)
  const d=item, value=accepted(d), base=authored(d)
  const elsewhere=d.active&&!holding&&!drag
  const locked=busy||elsewhere
  const stale=editing&&!same(editing.base,base)
  const text=display(d,value)+(d.unit?' '+d.unit:'')
  el('accepted').textContent=text
  el('accepted').classList.toggle('long',['string','json'].includes(d.kind))
  el('restore').textContent=(d.active?'Release to '+display(d,base):'Default '+display(d,d.typed_default??d.default))+(d.unit?' '+d.unit:'')
  if(!editing&&!drag)editor.write(base)
  el('revert').hidden=!editing
  el('apply').disabled=!!(locked||stale||drag||holding)
  for(const control of main.querySelectorAll('#controls input,#controls select,#controls textarea,#buttons button')){
    control.disabled=!!(locked||drag||holding&&control!==el('hold'))
  }
  for(const input of el('editor').querySelectorAll('input,select,textarea'))input.disabled=!!(locked||drag||holding)
  el('reset').disabled=!!(busy||holding||drag||d.active||!snapshot.actions.some(a=>a.action==='reset'&&a.target?.instance===d.reference.instance&&a.target?.parameter===d.reference.parameter))
  if(el('hold'))el('hold').setAttribute('aria-pressed',String(!!holding))
  if(!el('sliderRow').hidden){
    slider.disabled=!!(locked||holding)
    slider.setAttribute('aria-valuetext',text)
    if(!drag)slider.value=d.curve==='log'?Math.log(value/d.min)/Math.log(d.max/d.min):(value-d.min)/(d.max-d.min)
  }
  const state=elsewhere?'Controlled elsewhere':holding?'Holding':drag?'Previewing':busy?'Sending':'Connected'
  if(stale)announce('Value changed elsewhere. Use current before editing again.','error')
  else if(error)announce(error,'error')
  else announce(state,holding||drag?'live':'')
}
function instrumentList(s){
  el('instance').title=el('instance').textContent=s.instance
  el('bank').setAttribute('aria-label',s.parameters.length+' exposed controls')
  const bank=el('bank')
  for(const [i,d] of s.parameters.entries()){
    let b=bank.children[i]
    if(!b){
      b=element('button',{},element('strong'),element('span'))
      b.onclick=()=>{
        if(drag||holding||busy||selected===i)return
        if(editing){announce('Apply or discard your edit before switching controls.','error');return}
        selected=i
        signature=error=undefined
        show(snapshot)
        b.scrollIntoView({block:'nearest',inline:'nearest'})
      }
      bank.append(b)
    }
    b.setAttribute('aria-pressed',String(selected===i))
    b.title=d.label
    b.firstChild.textContent=d.label
    b.lastChild.textContent=(d.active?'● ':'')+display(d,accepted(d))+(d.unit?' '+d.unit:'')
  }
}
async function loadSurface(c){
  try{
    const {player}=await import('./instrument-surface.mjs')
    if(c!==client)return
    const view=await player(el('surface'),c,announce,e=>failure(c,e))
    if(c!==client){view.close();return}
    surface=view
    surface.show(snapshot)
  }catch{
    if(c===client)disconnect('Could not load the shared surface. Check that the Studio web build matches this host.')
  }
}
function show(s){
  const mode=s.scope??'parameter'
  if(!sessionScope){
    sessionScope=mode
    selected=0
    el('kind').hidden=el('label').hidden=mode!=='parameter'
    el('detail').hidden=el('reset').hidden=el('controls').hidden=mode==='surface'
    el('surfaceCard').hidden=mode!=='surface'
    el('instrumentCard').hidden=mode!=='instrument'
    document.body.classList.toggle('surface',mode==='surface')
  }
  if(mode!==sessionScope||!s.parameters.length)return disconnect('Assignment changed. Reconnect to continue.')
  snapshot=s
  if(mode==='surface'){
    el('login').hidden=el('message').hidden=true
    main.hidden=false
    el('surfaceName').textContent=s.surface?.name||'Shared surface'
    if(surface)surface.show(s)
    else if(!loading){
      announce('Loading Studio surface…')
      loading=loadSurface(client)
    }
    return
  }
  if(mode==='instrument')instrumentList(s)
  const d=s.parameters[selected]
  if(!d||(mode!=='instrument'&&s.parameters.length!==1)||!d.writable||accepted(d)==null)return disconnect('Control unavailable. Ask for a new assignment.')
  d.kind??='float'
  const key=JSON.stringify([d.reference,d.kind,d.options,d.button_actions,d.component_actions,d.min,d.max])
  if(signature&&key!==signature)return disconnect('Control definition changed. Reconnect to use the new assignment.')
  item=d
  if(!signature){
    signature=key
    el('login').hidden=el('message').hidden=true
    main.hidden=false
    el('kind').hidden=mode!=='parameter'||d.label.trim().toLowerCase()===d.kind
    el('kind').textContent=d.kind
    el('sliderRow').hidden=!(numeric(d.kind)&&d.max>d.min)
    for(const [id,v] of [['low',d.min],['high',d.max]])el(id).textContent=v+' '+d.unit
    editor=field(d,'value','',authored(d))
    el('editor').replaceChildren(editor.row)
    if(d.kind!=='vector')el('editor').querySelector('input:not([type=color]),textarea,select').setAttribute('aria-label','Exact value')
    initActions()
  }
  el('label').textContent=d.label
  render()
}
async function send(fn){
  if(!client||busy||drag||holding||item.active)return
  const c=client
  busy=true
  error=''
  render()
  try{
    await fn(c,item.reference)
    if(c===client){busy=false;render()}
  }catch(e){await failure(c,e)}
}
function attempt(fn){
  try{error='';fn()}catch(e){error=e.message;render()}
}
el('login').onsubmit=e=>{
  e.preventDefault()
  try{
    const c=client=instrument(el('host').value,el('token').value)
    el('login').hidden=true
    el('message').textContent='Checking shared controls…'
    c.subscribe(s=>{if(c===client)show(s)},e=>failure(c,e))
  }catch{disconnect('Enter a host address without a path.')}
  finally{el('token').value=''}
}
el('editor').oninput=()=>{
  editing??={base:authored(item)}
  error=''
  render()
}
el('revert').onclick=()=>{editing=null;error='';render()}
el('mainEdit').onsubmit=e=>{
  e.preventDefault()
  if(el('apply').disabled)return
  attempt(()=>{
    const v=editor.read()
    send(async(c,target)=>{
      if(item.typed_value!==undefined)await c.setTyped(target,v)
      else await c.set(target,v)
      if(c===client)editing=null
    })
  })
}
el('reset').onclick=()=>{editing=null;send((c,target)=>c.reset(target))}
el('leave').onclick=window.onpagehide=()=>disconnect('Disconnected')

// Controllers send intent. The host validates, resolves components, clamps
// steps, toggles, and owns the lifetime of every temporary change.
function initActions(){
  el('controls').hidden=!item.button_actions?.length
  if(el('controls').hidden)return
  const names=item.component_actions?.length?[...axes(item.kind)]:[]
  axis.replaceChildren(...options([['','Whole value'],...names.map((name,i)=>[i,name])]))
  el('axisRow').hidden=!names.length
  axis.onchange=actionChoices
  choice.onchange=configure
  actionChoices()
}
function actionChoices(){
  const actions=axis.value===''?item.button_actions:item.component_actions
  const names={step:'Step − / +',cycle:item.kind==='bool'?'Toggle':'Cycle',set:'Set value',reset:'Reset',toggle:'Toggle A / B',hold:'Hold'}
  choice.replaceChildren(...options(actions.map(action=>[action,names[action]])))
  if(actions.includes('step'))choice.value='step'
  else if(actions.includes('cycle'))choice.value='cycle'
  configure()
}
function configure(){
  const component=axis.value===''?null:Number(axis.value)
  const d=component==null?item:{kind:'float'}
  let value=authored(item)
  if(component!=null){
    if(item.kind==='color'){
      const i=1+component*2
      value=Number.parseInt(value.slice(i,i+2)||'ff',16)/255
    }else value=value[component]
  }
  const make=action=>({action,component})
  const fields=el('fields'),buttons=el('buttons')
  fields.replaceChildren()
  buttons.replaceChildren()
  error=''
  function add(title,initial=value,kind=d.kind){
    const fieldEditor=field({...d,kind},'arg'+fields.childElementCount,title,initial)
    fields.append(fieldEditor.row)
    return fieldEditor.read
  }
  function button(id,title,fn){
    const b=element('button',{id,textContent:title})
    if(fn)b.onclick=()=>attempt(()=>{
      const action=make(fn())
      send(async(c,target)=>{
        await c.press(target,action)
        await c.release()
      })
    })
    buttons.append(b)
    return b
  }
  let info='One edit per press'
  switch(choice.value){
    case 'step':{
      const step=add('Step size',d.kind==='integer'?1:0.1)
      for(const [id,sign] of [['minus',-1],['plus',1]]){
        button(id,sign<0?'− Decrease':'+ Increase',()=>{
          const delta=step()
          if(delta<=0)throw Error('Choose a positive step size.')
          return {step:{delta:sign*delta}}
        })
      }
      break
    }
    case 'cycle':
      button('cycle',item.kind==='bool'?'Toggle on / off':'Next option',()=>'cycle')
      break
    case 'hold':{
      const read=add('While held',d.kind==='bool'?!value:value)
      const b=button('hold','Press and hold')
      info='Release to restore the underlying value'
      b.oncontextmenu=e=>e.preventDefault()
      function start(id){
        if(b.disabled||holding||busy||drag||item.active)return
        attempt(()=>{
          const action=make({hold:{value:read()}})
          const c=client
          holding={id}
          render()
          c.press(item.reference,action).catch(e=>failure(c,e))
        })
      }
      b.onpointerdown=e=>{
        if(e.button!==0||!e.isPrimary)return
        e.preventDefault()
        b.setPointerCapture(e.pointerId)
        start(e.pointerId)
      }
      b.onpointerup=e=>endHold(false,e.pointerId)
      b.onlostpointercapture=b.onpointercancel=e=>endHold(true,e.pointerId)
      b.onkeydown=e=>{
        if([' ','Enter'].includes(e.key)){
          e.preventDefault()
          if(!e.repeat)start('key')
        }
      }
      b.onkeyup=e=>{if([' ','Enter'].includes(e.key))endHold(false,'key')}
      b.onblur=()=>endHold(true,'key')
      break
    }
    case 'toggle':{
      const a=add('Value A'),b=add('Value B',d.kind==='bool'?!value:value)
      button('toggle','Toggle A / B',()=>{
        const pair={a:a(),b:b()}
        if(same(pair.a,pair.b))throw Error('Choose two different values.')
        return {toggle:pair}
      })
      break
    }
    case 'set':{
      const read=add('Value to set')
      button('set','Set value',()=>({set:{value:read()}}))
      break
    }
    case 'reset':
      button('default','Reset '+(axis.value===''?'value':axis.selectedOptions[0].text),()=>'reset')
      break
  }
  const single=fields.childElementCount===1&&!fields.querySelector('textarea,input[type=color],.editor>label')
  el('actionRow').classList.toggle('wide',el('axisRow').hidden&&!single)
  el('info').textContent=info
  render()
}
async function endHold(cancel,id){
  if(!holding||holding.id!==id)return
  const c=client
  busy=true
  holding=null
  render()
  try{
    await (cancel?c.cancel():c.release())
    if(c===client){busy=false;render()}
  }catch(e){await failure(c,e)}
}

function scaled(){
  const {curve,min,max}=item,t=slider.valueAsNumber
  return curve==='log'?min*Math.pow(max/min,t):min+(max-min)*t
}
slider.oninput=()=>{
  const c=client
  try{
    if(!drag){
      error=''
      c.begin(item.reference)
      drag=true
    }
    c.update(scaled()).catch(e=>failure(c,e))
  }catch(e){failure(c,e)}
}
async function finish(cancel){
  if(!client||!drag)return
  const c=client
  const value=scaled()
  busy=true
  drag=false
  try{
    await (cancel?c.cancel():c.end(value))
    if(c===client){busy=false;render()}
  }catch(e){await failure(c,e)}
}
function cancel(){
  if(surface)surface.cancel()
  else if(holding)endHold(true,holding.id)
  else if(drag)finish(true)
}
slider.onchange=()=>finish(false)
slider.onpointercancel=window.onblur=cancel
document.onvisibilitychange=()=>{if(document.hidden)cancel()}
window.onkeydown=e=>{if(e.key==='Escape')cancel()}
