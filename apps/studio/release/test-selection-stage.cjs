const assert=require('node:assert/strict')

module.exports=async function selectionStage(page,base){
  await page.goto(base+'?workspace=temple&inspect=motion')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio')?.dataset.state||'{}').tick>6)
  const state=()=>page.evaluate(()=>JSON.parse(document.querySelector('#studio').dataset.state))
  const settle=async()=>{
    const {frame}=await state()
    await page.waitForFunction(n=>JSON.parse(document.querySelector('#studio').dataset.state).frame>n+2,frame)
  }
  const center=({x,y,w,h})=>[x+w/2,y+h/2]
  const initial=await state()
  const markers=initial.hits.filter(h=>/^builder:drag:light:l(-\d+)?$/.test(h.key))
    .map(h=>({id:h.key.slice('builder:drag:light:'.length),xy:center(h.r),key:h.key}))
  assert(markers.length>=2,'missing projected Temple lamps')
  const visible=markers.filter(({xy:[x,y],key})=>initial.hits.findLast(({r})=>
    x>=r.x&&y>=r.y&&x<=r.x+r.w&&y<=r.y+r.h)?.key===key)
  assert(visible.length>=2,'two lamp markers should be clickable')
  const a=visible.find(m=>m.id!==initial.fixture)
  const far=(m,n)=>Math.hypot(m.xy[0]-n.xy[0],m.xy[1]-n.xy[1])
  const b=visible.toSorted((m,n)=>far(a,n)-far(a,m))[0]
  const click=async xy=>{await page.mouse.click(...xy);await settle()}
  const shift=async fn=>{
    await page.keyboard.down('Shift')
    try{await fn()}finally{await page.keyboard.up('Shift')}
  }
  await click(a.xy)
  assert.equal((await state()).fixture,a.id)
  await shift(()=>click(b.xy))
  assert.deepEqual((await state()).group,[a.id,b.id].sort())
  const draw=async(tool,path,add=false)=>{
    const button=(await state()).hits.find(h=>h.key==='stagearea:'+tool)
    assert(button,'missing '+tool)
    await click(center(button.r))
    const stroke=async()=>{
      await page.mouse.move(...path[0])
      await page.mouse.down()
      for(const xy of path.slice(1))await page.mouse.move(...xy,{steps:3})
      await page.mouse.up()
    }
    if(add)await shift(stroke)
    else await stroke()
    await settle()
    assert(!(await state()).hits.some(h=>h.key==='stagesweep'))
  }
  const corners=({xy:[x,y]})=>[[x-6,y-6],[x+6,y-6],[x+6,y+6],[x-6,y+6]]
  const box=corners(a)
  await draw('box',[box[0],box[2]])
  const inside=(m,n)=>Math.abs(m.xy[0]-n.xy[0])<=6&&Math.abs(m.xy[1]-n.xy[1])<=6
  assert.deepEqual((await state()).group,markers.filter(m=>inside(m,a)).map(m=>m.id).sort())
  await draw('circle',[b.xy,[b.xy[0]+7,b.xy[1]]])
  assert.deepEqual((await state()).group,markers.filter(m=>far(m,b)<=7).map(m=>m.id).sort())
  await draw('lasso',box,true)
  const final=await state()
  assert.deepEqual(final.group,markers.filter(m=>inside(m,a)||far(m,b)<=7).map(m=>m.id).sort())
  assert.deepEqual(final.orbit,initial.orbit)
  assert.equal(final.commands,initial.commands)
  await click(center(final.hits.find(h=>h.key==='stagehand:prompt').r))
  await page.keyboard.type('Make these lights blue')
  await page.keyboard.press('Enter')
  await page.waitForFunction(()=>JSON.parse(document.querySelector('#studio').dataset.state).hits.some(h=>h.key==='stagehand:apply'))
  await click(center((await state()).hits.find(h=>h.key==='stagehand:apply').r))
  const applied=await state()
  assert.equal(applied.commands,initial.commands+1)
  const blue=applied.scene.fixtures.filter(f=>/^l(-\d+)?$/.test(f.id)
    &&f.pixels[0][1][2]>f.pixels[0][1][0]*1.4)
  assert.deepEqual(blue.map(f=>f.id).sort(),final.group)
}
