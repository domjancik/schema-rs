// Canvas2D backend for Studio's Rust drawing list. Widget layout, hit boxes,
// normalization and labels come from Studio. Only the host edits the program.
import init,{surface_frame,surface_position} from './studio.js'
let ready
const color=n=>'#'+n.toString(16).padStart(6,'0')
function draw(canvas,{width,height,ops}){
  const scale=Math.min(devicePixelRatio||1,2)
  const w=Math.round(width*scale),h=Math.round(height*scale)
  if(w!==canvas.width||h!==canvas.height){canvas.width=w;canvas.height=h}
  const ctx=canvas.getContext('2d')
  ctx.setTransform(w/width,0,0,h/height,0,0)
  ctx.clearRect(0,0,width,height)
  ctx.textBaseline='middle'
  ctx.lineCap='round'
  for(const [op,a,b,c,d,e] of ops){
    switch(op){
      case 'clip':ctx.save();ctx.beginPath();ctx.rect(a.x,a.y,a.w,a.h);ctx.clip();break
      case 'pop':ctx.restore();break
      case 'fill':
        ctx.fillStyle=color(c)
        ctx.beginPath();ctx.roundRect(a.x,a.y,a.w,a.h,b);ctx.fill()
        break
      case 'line':
        ctx.strokeStyle=color(d);ctx.lineWidth=c
        ctx.beginPath();ctx.moveTo(...a);ctx.lineTo(...b);ctx.stroke()
        break
      case 'text':
      case 'number':
        ctx.fillStyle=color(d)
        ctx.font=(e?600:400)+' '+c+'px '+(op==='number'?'ui-monospace,monospace':'system-ui,sans-serif')
        ctx.fillText(b,a[0],a[1]+c*.575)
        break
      default: throw Error('Unsupported drawing command')
    }
  }
}

export async function player(host,client,announce,onFailure){
  await (ready??=init())
  const canvas=document.createElement('canvas')
  canvas.setAttribute('aria-hidden','true')
  host.replaceChildren(canvas)
  const buttons=new Map()
  let pending,gesture,closed,data,stamp,message
  const viewport=host.parentElement
  const available=()=>viewport.clientHeight
  let width=host.clientWidth, height=available()
  function position(event){
    const r=event.currentTarget.getBoundingClientRect()
    return Array.from(surface_position(r.width,r.height,event.clientX-r.left,event.clientY-r.top))
  }
  function failed(e){
    if(closed)return
    pending=gesture=null
    message='Control busy or changed. Try again.'
    onFailure(e)
  }
  function start(event,hit){
    if(gesture||pending||closed||event.button!==0||!event.isPrimary)return
    event.preventDefault()
    event.currentTarget.setPointerCapture(event.pointerId)
    message=''
    const id=hit.id, button=hit.kind==='Button'
    gesture={pointer:event.pointerId,id,button}
    try{
      if(button)client.pressWidget(id).catch(failed)
      else{
        client.beginWidget(id)
        client.updateWidget(position(event)).catch(failed)
      }
      paint()
    }catch(e){failed(e)}
  }
  function move(event){
    if(gesture?.pointer===event.pointerId&&!gesture.button)
      client.updateWidget(position(event)).catch(failed)
  }
  async function finish(event,cancel){
    if(!gesture||event&&event.pointerId!==gesture.pointer)return
    const {button}=gesture
    gesture=null
    pending=true
    try{
      if(cancel)await client.cancel()
      else if(button)await client.release()
      else await client.endWidget(position(event))
      pending=false
      paint()
    }catch(e){failed(e)}
  }
  async function nudge(hit,key,step){
    const position=[...buttons.get(hit.id).position]
    const axis=hit.kind==='XY Pad'&&['ArrowUp','ArrowDown'].includes(key)?1:0
    const direction=['ArrowUp','ArrowRight'].includes(key)?1:-1
    position[axis]=Math.min(1,Math.max(0,position[axis]+direction*step))
    message=''
    pending=true
    try{
      client.beginWidget(hit.id)
      await client.updateWidget(position)
      await client.endWidget(position)
      pending=false
      paint()
    }catch(e){failed(e)}
  }
  function overlay(hit){
    const b=document.createElement('button')
    b.dataset.widget=hit.id
    b.dataset.kind=hit.kind
    b.onpointerdown=e=>start(e,hit)
    b.onpointermove=move
    b.onpointerup=e=>finish(e,false)
    b.onlostpointercapture=b.onpointercancel=e=>finish(e,true)
    b.oncontextmenu=e=>e.preventDefault()
    b.onkeydown=e=>{
      if(hit.kind!=='Button'){
        if(['ArrowUp','ArrowDown','ArrowLeft','ArrowRight'].includes(e.key)){
          e.preventDefault()
          if(!pending&&!gesture)nudge(hit,e.key,e.shiftKey?0.1:0.01)
        }
        return
      }
      if(!['Enter',' '].includes(e.key))return
      e.preventDefault()
      if(e.repeat||gesture||pending)return
      gesture={pointer:'key',id:hit.id,button:true}
      client.pressWidget(hit.id).catch(failed)
      paint()
    }
    b.onkeyup=e=>{if(['Enter',' '].includes(e.key))finish({pointerId:'key'},false)}
    b.onblur=()=>finish({pointerId:'key'},true)
    host.append(b)
    return b
  }
  function paint(){
    if(closed||!data||!host.clientWidth)return
    const {parameters}=data
    const mode=gesture?'Playing':pending?'Sending':'Connected'
    announce(message||mode,message?'error':gesture?'live':'')
    if(!gesture)height=available()
    const key=JSON.stringify([host.clientWidth,height,devicePixelRatio,gesture?.id,parameters])
    if(key===stamp)return
    const frame=JSON.parse(surface_frame(JSON.stringify(data),host.clientWidth,gesture?.id,height))
    host.style.height=frame.height+'px'
    draw(canvas,frame)
    for(const hit of frame.hits){
      const button=buttons.get(hit.id)??overlay(hit)
      buttons.set(hit.id,button)
      const {x,y,w,h}=hit.r
      Object.assign(button.style,{left:x+'px',top:y+'px',width:w+'px',height:h+'px'})
      button.position=hit.position
      button.setAttribute('aria-label',hit.label)
      if(hit.kind==='Slider'){
        button.setAttribute('role','slider')
        button.setAttribute('aria-valuenow',String(100*hit.position[0]))
        button.setAttribute('aria-valuetext',hit.label)
      }else if(hit.kind==='XY Pad'){
        button.setAttribute('aria-description','Use arrow keys to adjust X and Y. Shift for larger steps.')
      }
      if(hit.kind==='Button')button.setAttribute('aria-pressed',String(hit.id===gesture?.id))
    }
    stamp=key
  }
  const observer=new ResizeObserver(()=>{
    if(width===host.clientWidth&&(gesture||height===available()))return
    if(gesture)finish(null,true)
    width=host.clientWidth
    paint()
  })
  observer.observe(viewport)
  return {
    show(snapshot){data=snapshot;paint()},
    cancel(){return finish(null,true)},
    close(){closed=true;observer.disconnect();host.replaceChildren();host.style.height=''}
  }
}
