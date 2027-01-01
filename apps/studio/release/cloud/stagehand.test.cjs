const test=require('node:test')
const assert=require('node:assert/strict')
const {plan}=require('./stagehand.cjs')
const input={
  invite:'project-invite-never-send',prompt:'Keep the base breathing, just set blue',history:[],
  context:{permissions:{lighting:true,emitters:true,lights:false,scene:false,selected_only:true,fixtures:['wash-1']},fixtures:[{id:'wash-1'},{id:'wash-2'}]},
  trees:[{id:'wash-1',layer:1,nodes:[{id:7,behavior:'Create.Color',properties:{Color:'#ff00aa'}}]},
    {id:'wash-2',layer:2,nodes:[{id:3,behavior:'hidden'}]}]
}
function provider(...plans) {
  const calls=[]
  return {calls,options:{apiKey:'dummy',model:'unit-test-model',fetchImpl:async (url,options)=>{
    assert.equal(url,'https://api.openai.com/v1/responses')
    calls.push(JSON.parse(options.body))
    const result=plans.shift()
    return {ok:true,json:async()=>({status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(result)}]}]})}
  }}}
}
const requestData=call=>JSON.parse(call.input.slice(call.input.indexOf('{')))
test('Studio discovery tracks selected owners and separates review from writable scope',async()=>{
 const context={studioCommands:1,fixtures:[{id:'p'},{id:'v',virtual:true}],
  permissions:{lighting:true,emitters:true,selected_only:true,fixtures:['v']},stackTargets:['p','v']}
 const answer={reply:'Inspect',actions:[]}
 const describe={workflow:'commands',kind:'describe',op:'parameter.show'}
 const inspect=async c=>{
  const {calls,options}=provider({inspect:[describe]},answer)
  await plan({...input,context:c},options)
  return requestData(calls[1]).inspection[0]
 }
 assert.equal((await inspect(context)).category,'emitters')
 assert.deepEqual((await inspect({...context,permissions:{...context.permissions,selected_only:false}})).categories,['lighting','emitters'])
 for(const stackTargets of [[],['v']]){
  const {calls,options}=provider(answer)
  await plan({...input,context:{...context,stackTargets}},options)
  assert.doesNotMatch(calls[0].instructions,/control\.group|dimming\.master/)
  if(!stackTargets.length)assert.doesNotMatch(calls[0].instructions,/parameter\.show/)
 }
 const c={...context,allowOnce:true,reviewTargets:['p','v'],permissions:{...context.permissions,lighting:false,emitters:false}}
 const show={op:'studio',command:'parameter.show',id:'v',layer:1,node:1}
 const {calls,options}=provider({...answer,actions:[show]})
 await plan({...input,context:c},options)
 assert.deepEqual(requestData(calls[0]).context.stackTargets,[])
 assert.deepEqual(requestData(calls[0]).context.reviewTargets,['v'])
 assert.match((await inspect(c)).summary,/approval/)
 await assert.rejects(plan({...input,context:c},provider({...answer,actions:[{...show,id:'p'}]}).options),/Unsupported/)
 const master={...answer,actions:[{op:'studio',command:'dimming.master',value:.4}]}
 await plan({...input,context:{...c,permissions:{lighting:false}}},provider(master).options)
 await assert.rejects(plan({...input,context:c},provider(master).options),/Unsupported/)
})
test('typed Studio advertises a native Boolean toggle and accepts one binding without numeric states',async()=>{
 const context={studioCommands:1,sharedSurface:1,typedSurface:1,permissions:{lighting:true},fixtures:[{id:'spot'}]}
 const target={id:'spot',layer:1,node:2,property:'Dim by incoming value'}
 const action={op:'studio',command:'surface.shared',name:'Dim',targets:[target]}
 const answer={reply:'Toggle',actions:[action]}
 const ask={workflow:'commands',kind:'describe',op:'surface.shared'}
 const scenario={context,history:[],prompt:'Make this an actual toggle'}
 const {calls,options}=provider({inspect:[ask]},answer)
 assert.deepEqual(await plan(scenario,options),answer)
 assert.match(calls[0].instructions,/writable bool property directly/)
 assert.match(requestData(calls[1]).inspection[0].summary,/Boolean toggle/)
 const old=provider({inspect:[ask]},answer)
 await plan({...scenario,context:{...context,typedSurface:undefined}},old.options)
 assert.doesNotMatch(requestData(old.calls[1]).inspection[0].summary,/Boolean toggle/)
 await assert.rejects(plan(scenario,provider({...answer,actions:[{...action,targets:[target,target]}]}).options),/Unsupported/)
})
test('one switch targets five inspected properties without widening the selection',async()=>{
 const fixtures=Array.from({length:5},(_,i)=>({id:'L'+(i+1)}))
 const context={studioCommands:1,sharedSurface:1,permissions:{lighting:true},fixtures}
 const scenario={context,history:[],prompt:'Make one Warm / Red switch for these five lights'}
 const targets=fixtures.map(({id})=>({id,layer:1,node:2,property:'Value'}))
 const action={op:'studio',command:'surface.shared',name:'Palette',targets,states:[{label:'Warm',value:0},{label:'Red',value:1}]}
 const answer={reply:'One switch',actions:[action]}
 assert.deepEqual(await plan(scenario,provider(answer).options),answer)
 for(const patch of [{sharedSurface:undefined},{permissions:{lighting:true,selected_only:true,fixtures:['L1']}}]){
   await assert.rejects(plan({...scenario,context:{...context,...patch}},provider(answer).options),/Unsupported/)
 }
 for(const patch of [{targets:[]},{states:[action.states[0],action.states[0]]},{targets:[{...targets[0],node:-1}]}]){
   await assert.rejects(plan(scenario,provider({...answer,actions:[{...action,...patch}]}).options),/Unsupported/)
 }
})
test('Studio discovery and proposals share scoped command descriptors',async()=>{
 const fixtures=Array.from({length:18},(_,i)=>({id:'L'+(i+1)}))
 const context={studioCommands:1,master:1,permissions:{lighting:true,selected_only:false},fixtures}
 const scenario={context,history:[],prompt:'way darker, expose a global parameter for me to tweak the brightness'}
 const action={op:'studio',command:'dimming.master',value:0.12}
 const answer={reply:'Adjust master brightness',actions:[action]}
 const describe=op=>({workflow:'commands',kind:'describe',op})
 const {calls,options}=provider({inspect:[describe('dimming.master'),describe('look.capture')]},answer)
 assert.deepEqual(await plan(scenario,options),answer)
 const data=requestData(calls[1])
 assert.equal(data.inspection[0].args.command,action.command)
 assert.equal(data.inspection[1].args.command,'look.capture')
 assert.equal(data.context.master,1)
 assert.match(calls[0].instructions,/never independent Dim/)
 for(const patch of [{studioCommands:undefined},{permissions:{lighting:false}},{permissions:{lighting:true,selected_only:true,fixtures:['L1']}}]){
   await assert.rejects(plan({...scenario,context:{...context,...patch}},provider(answer).options),/Unsupported/)
 }
 for(const patch of [{value:1.1},{command:'shell'},{id:'L2'}]){
   await assert.rejects(plan(scenario,provider({...answer,actions:[{...action,...patch}]}).options),/Unsupported/)
 }
 const actions=[{op:'studio',command:'look.capture',name:'Before'},
  {op:'studio',command:'control.group',ids:['L1','L2'],name:'Side',value:0.5},
  ...['parameter.show','parameter.expose','surface.generate'].map(command=>({op:'studio',command,id:'L1',layer:1,node:2}))]
 assert.deepEqual((await plan(scenario,provider({...answer,actions}).options)).actions,actions)
})
test('virtual stacks share block discovery without expanding all lights or selection',async()=>{
 const id='motion-1'
 const context={...input.context,stackTargets:[id],fixtures:[...input.context.fixtures,{id,virtual:true}],
  permissions:{...input.context.permissions,lighting:false,fixtures:[id]}}
 const node={id:1,behavior:'Light.Emitter',edits:{set:['Intensity','Falloff']}}
 const ref={workflow:'commands',kind:'inspect',op:'block',id,layer:1,node:1}
 const action={op:'block',action:'set',ids:[id],layer:1,node:1,behavior:node.behavior,property:'Intensity',value:0.25}
 const request={...input,context,trees:[{id,layer:1,nodes:[node]}]}
 const {calls,options}=provider({inspect:[ref]},{actions:[action],reply:'Dim'})
 assert.deepEqual((await plan(request,options)).actions,[action])
 const data=requestData(calls[1])
 assert.deepEqual(data.context.lightingTargets,[])
 assert.deepEqual(data.context.stackTargets,[id])
 assert.deepEqual(data.inspection[0].edits,node.edits)
 assert.equal(data.inspection[0].category,'emitters')
 for(const deny of [{emitters:false},{fixtures:['wash-1']}]){
  await assert.rejects(plan({...request,context:{...context,permissions:{...context.permissions,...deny}}},
    provider({inspect:[ref]}).options),/scope|unavailable/)
 }
})
test('Entire scene separates focus from edit scope and discovers live graph tools',async()=>{
 const context={...input.context,permissions:{...input.context.permissions,selected_only:false}}
 const blockCatalog={'Create.Value.Trigger':{defaults:{Interval:2}}}
 const {calls,options}=provider({inspect:[{workflow:'catalog'},{id:'wash-2',layer:2}],actions:[]},{reply:'Inspected',actions:[]})
 await plan({...input,context,blockCatalog},options)
 const data=requestData(calls[1])
 assert.deepEqual(data.context.lightingTargets,['wash-1','wash-2'])
 assert.equal(data.context.permissions.fixtures,undefined)
 assert.deepEqual(data.context.focusedFixtures,['wash-1'])
 assert.deepEqual(data.inspection[0].blocks,blockCatalog)
 assert.equal(data.inspection[1].nodes[0].id,3)
 assert.match(calls[1].instructions,/wrapTree/)
 assert.match(calls[1].instructions,/rootId/)
 assert.deepEqual(context.permissions.fixtures,['wash-1'])
})
test('discover selected Studio workflow and exact mix inputs in one inspection',async()=>{
 const request={...input,editorCommands:{keyinsert:'Add input to selected Block',quit:'private command'},
  trees:[{id:'wash-1',layer:1,nodes:[{id:8,behavior:'Combine.Add',inputs:[7],edits:{insertColor:{maxIndex:1}}}]},input.trees[1]]}
 const add={op:'block',ids:['wash-1'],layer:1,node:8,behavior:'Combine.Add',action:'insertColor',index:1,value:'#112233'}
 const {calls,options}=provider({inspect:[{workflow:'blocks',id:'wash-1',layer:1},{workflow:'drivers'},{workflow:'blocks',id:'wash-2',layer:2}],actions:[]},{reply:'Add blue',actions:[add]})
 assert.deepEqual((await plan(request,options)).actions,[add])
 assert.deepEqual(requestData(calls[0]).availableWorkflows,['blocks','drivers','spatial'])
 assert.doesNotMatch(calls[0].input,/keyinsert|maxIndex/)
 const [mix,drivers,other]=requestData(calls[1]).inspection
 assert.equal(mix.nodes[0].edits.insertColor.maxIndex,1)
 assert.deepEqual(mix.help.commands,{keyinsert:'Add input to selected Block'})
 assert.equal(drivers.workflow,'drivers')
 assert.deepEqual(other,{id:'wash-2',layer:2,outsideSelection:true})
 assert.doesNotMatch(calls[1].input,/private command|hidden/)
})
test('workflow discovery follows permissions and never dispatches raw commands',async()=>{
 for(const workflow of ['blocks','drivers','spatial','hierarchy','quit','__proto__']){
  const {calls,options}=provider({inspect:[{workflow}],actions:[]})
  await assert.rejects(plan({...input,context:{permissions:{lighting:false,scene:true,builder:false}}},options),/workflow unavailable/)
  assert.deepEqual(requestData(calls[0]).availableWorkflows,[])
  assert.equal(calls.length,1)
 }
})
test('inspect exact stack on demand, no invite, no hidden tree or previous action',async()=>{
 const {calls,options}=provider(
  {inspect:[{id:'wash-1',layer:1}],reply:'Reading the base stack',actions:[]},
  {reply:'Change only block 7',actions:[{op:'block',ids:['wash-1'],node:7,behavior:'Create.Color',layer:1,action:'set',property:'Color',value:'#0000ff'}]}
 )
 const answer=await plan(input,options)
 assert.equal(answer.actions.length,1)
 assert.equal(calls.length,2)
 assert.equal(calls[0].model,'unit-test-model')
 assert.equal(calls[0].store,false)
 assert.ok(!calls[0].input.includes('#ff00aa'))
 assert.ok(calls[1].input.includes('#ff00aa'))
 assert.ok(!JSON.stringify(calls).includes(input.invite))
 assert.ok(!JSON.stringify(calls).includes('hidden'))
})
test('offer post-mix tint separately from editing the inactive base color',async()=>{
 const tint={op:'tint',ids:'selected',color:'#366cff'}
 const {calls,options}=provider({reply:'Keep the animated wash, turn it blue',actions:[tint]})
 const answer=await plan({...input,prompt:'Turn the wash blue'},options)
 assert.deepEqual(answer.actions,[tint])
 assert.match(calls[0].instructions,/prefer \{"op":"tint"/)
})
test('disallow arbitrary Studio actions and transport commands',async()=>{
 for(const op of ['arm','script','raw','output','godmode']){
   const {options}=provider({reply:'done',actions:[{op}]})
   await assert.rejects(plan(input,options),/unsupported/i)
 }
})
test('provider failure is private and cannot apply changes',async()=>{
 await assert.rejects(plan(input,{apiKey:'key',model:'model',fetchImpl:async()=>({ok:false,status:429})}),/429/)
})
test('inspect deep driver matches and immediate wiring without unrelated or unselected nodes',async()=>{
 const nodes=[...Array.from({length:60},(_,i)=>({id:i+1,behavior:'unrelated'})),
   {id:61,behavior:'Modify.Color.Dim',inputs:[]},
   {id:62,behavior:'Modify.Value.Hold',driverOf:['Value',61],inputs:[63]},
   {id:63,behavior:'Create.Value.Trigger',inputs:[]},
   {id:64,behavior:'Create.Value.LFO',driverOf:['Time',62]}]
 const ref={id:'wash-1',layer:1}
 const {calls,options}=provider({inspect:[{...ref,behavior:'Modify.Value.Hold'},{...ref,node:63},
  {id:'wash-2',layer:2,node:3}]},{actions:[],reply:'Read'})
 await plan({...input,trees:[{...ref,nodes},input.trees[1]]},options)
 const [hold,trigger,hidden]=requestData(calls[1]).inspection
 assert.deepEqual(hold.matches,[62])
 assert.equal(hold.partial,true)
 assert.deepEqual(hold.nodes.map(n=>n.id),[61,62,63,64])
 assert.deepEqual(trigger.nodes.map(n=>n.id),[62,63])
 assert.equal(hidden.outsideSelection,true)
 assert.doesNotMatch(calls[1].input,/unrelated|hidden/)
})

test('equivalent long layers share inspection details but different settings stay independent',async()=>{
 const nodes=Array.from({length:160},(_,id)=>({id,behavior:'Create.Color',properties:{Color:'#101010'}}))
 const trees=[1,2,3].map(layer=>({id:'wash-1',layer,nodes:structuredClone(nodes)}))
 trees[2].nodes[150].properties.Color='#333333'
 const {calls,options}=provider({inspect:trees.map(({id,layer})=>({id,layer}))},{actions:[],reply:'Read'})
 await plan({...input,trees},options)
 const [a,b,c]=requestData(calls[1]).inspection
 assert.equal(a.nodes.length,160)
 assert.deepEqual(b.sameNodesAs,{id:'wash-1',layer:1})
 assert.equal(b.nodes,undefined)
 assert.equal(c.nodes[150].properties.Color,'#333333')
 assert.equal(trees[1].nodes.length,160)
})

test('no unbounded inspection requests and no implicit retries',async()=>{
 const inspect={inspect:[{id:'wash-1',layer:1}]}
 const {calls,options}=provider(inspect,inspect)
 await assert.rejects(plan(input,options),/inspect/i)
 assert.equal(calls.length,2)
})
test('support read-only answers and single-emitter range sweeps',async()=>{
 for(const result of [{actions:[],reply:'The base is lit.'},{actions:[{op:'spatial',ids:'all',source:'new',radiusFrom:0,radius:10}],reply:'Grow one source.'}]){
  const {options}=provider(result)
  assert.deepEqual(await plan(input,options),result)
 }
})
test('without Builder both planning passes exclude geometry and retain fixture inspection',async()=>{
 const context={...input.context,objects:[{id:'hidden-node',kind:'door'}],
  permissions:{...input.context.permissions,builder:false,lights:true,scene:true,object:'hidden-node'}}
 const acts=[{op:'light',id:'wash-1',angle:35},{op:'tint',ids:'selected',color:'#0066ff'}]
 const {calls,options}=provider(
  {inspect:[{id:'wash-1',layer:1}],actions:[],reply:'Inspect'},
  {actions:acts,reply:'Adjust the beam and color.'}
 )
 assert.deepEqual((await plan({...input,context},options)).actions,acts)
 assert.equal(calls.length,2)
 for(const request of calls){
  assert.doesNotMatch(request.instructions,/op":"place|duplicateObject|removeObject|Geometry parenting|Scene scales/)
  assert.match(request.instructions,/Builder is disabled/)
  assert.match(request.instructions,/"op":"addLight"/)
  assert.doesNotMatch(request.input,/hidden-node|"scene":true/)
  assert.match(request.input,/wash-1/)
 }
 assert.match(calls[1].input,/#ff00aa/)
 assert.equal(context.permissions.object,'hidden-node')
})
test('disabled Builder rejects entire mixed proposals, including before inspection',async()=>{
 const context={permissions:{lighting:true,builder:false,scene:true}}
 for(const op of ['place','object','removeObject','duplicateObject','mirrorObject','removeBranch','parent']){
  const actions=[{op:'tint',color:'#0077ff',ids:'all'},{op}]
  const {calls,options}=provider({actions,reply:'Change scene',...(op==='place'?{inspect:[{id:'wash-1',layer:1}]}:{})})
  await assert.rejects(plan({...input,context},options),/Builder is disabled/)
  assert.equal(calls.length,1)
 }
})
const coreContext={...input.context,hierarchy:true,pending:true,
 permissions:{...input.context.permissions,builder:false,lights:true,scene:true,object:'hidden-node',selected_only:false},
 objects:[
  {id:'hidden-node',kind:'door',name:'Secret entrance'},
  {id:'rig',kind:'group',name:'Rig',parent:'hidden-node',finish:'clay'},
  {id:'lamp',kind:'fixture',fixture:'wash-1',parent:'rig',metadata:{module:'hidden-node'}}
 ]}
test('core-only Stagehand can refine a pending group and parent exact fixtures across inspection',async()=>{
 const actions=[
  {op:'place',kind:'group',name:'Another'},
  {op:'object',id:'rig',name:'Front'},
  {op:'parent',id:'lamp',parent:null},
  {op:'parent',id:'wash-2',parent:'rig'},
  {op:'parent',id:'rig',parent:'wash-1'}
 ]
 const {calls,options}=provider({inspect:[{id:'wash-1',layer:1}],actions:[]},{actions,reply:'Edit the rig.'})
 assert.deepEqual((await plan({...input,context:coreContext},options)).actions,actions)
 assert.equal(calls.length,2)
 for(const call of calls){
  assert.match(call.instructions,/groups and fixture parenting/)
  assert.doesNotMatch(call.instructions,/topOf|"kind":"door"/)
  assert.match(call.input,/"scene":true/)
  assert.match(call.input,/"parent":"rig"/)
  assert.doesNotMatch(call.input,/hidden-node|Secret entrance|finish|clay/)
 }
 assert.equal(coreContext.objects[1].parent,'hidden-node')
})
test('one draft groups existing and new lights without Builder or guessed IDs',async()=>{
 const context={...coreContext,draftRefs:true}
 const actions=[
  {op:'place',kind:'group',as:'rig'},
  {op:'parent',id:'wash-1',parent:{ref:'rig'}},
  {op:'addLight',as:'key'},
  {op:'parent',id:{ref:'key'},parent:{ref:'rig'}},
  {op:'object',id:{ref:'rig'},position:[1,0,0]},
  {op:'place',kind:'group',as:'child',parent:{ref:'key'}},
  {op:'light',id:{ref:'key'},angle:22},
  {op:'addLight',copyOf:{ref:'key'}},
  {op:'tint',ids:['wash-1',{ref:'key'}],color:'#4488ff'}
 ]
 const {calls,options}=provider({inspect:[{workflow:'hierarchy'}],actions:[]},{actions,reply:'Group and tint.'})
 assert.deepEqual((await plan({...input,context},options)).actions,actions)
 for(const call of calls){
  assert.match(call.instructions,/"parent":\{"ref":"rig"\}/)
  assert.doesNotMatch(call.instructions,/topOf|"kind":"door"|request a follow-up/)
  assert.doesNotMatch(call.input,/hidden-node|Secret entrance|next turn/)
 }
 assert.match(requestData(calls[1]).inspection[0].steps.join(' '),/ref/)
})
test('Builder proposes a parented entrance spotlight and targets it in one draft',async()=>{
 const context={...coreContext,draftRefs:true,permissions:{...coreContext.permissions,builder:true}}
 const actions=[
  {op:'place',kind:'door',as:'entry'},
  {op:'addLight',as:'spot',topOf:{ref:'entry'},follow:true},
  {op:'cue',ids:[{ref:'spot'}],name:'Pulse',cue:{effect:'pulse'}}
 ]
 const {calls,options}=provider({actions,reply:'Create the entrance.'})
 assert.deepEqual((await plan({...input,context},options)).actions,actions)
 assert.match(calls[0].instructions,/"topOf":\{"ref":"entry"\}/)
 assert.match(calls[0].instructions,/"ids":\[\{"ref":"spot"\}\]/)
 const core=async list=>plan({...input,context:{...coreContext,draftRefs:true}},provider({actions:list,reply:''}).options)
 await assert.rejects(core(actions),/Builder is disabled/)
 await assert.rejects(core([{op:'place',kind:'group',as:'rig'},{op:'object',id:{ref:'rig'},finish:'clay'}]),/Builder is disabled/)
 await assert.rejects(core([{op:'place',kind:'group',as:'rig'},{op:'parent',id:{ref:'rig'},parent:'hidden-node'}]),/Builder is disabled/)
})
test('world aim requires client support and a single valid light target',async()=>{
 const context={...coreContext,aimAt:true,permissions:{...coreContext.permissions,builder:true}}
 const action={op:'addLight',position:[4,0,1],aimAt:[0,2,1]}
 const {calls,options}=provider({actions:[action],reply:'Aim inward.'})
 assert.deepEqual((await plan({...input,context},options)).actions,[action])
 assert.match(calls[0].instructions,/placementBounds.center/)
 const run=(a,client=context)=>plan({...input,context:client},provider({actions:[a],reply:'Aim.'}).options)
 await assert.rejects(run(action,coreContext),/aimAt/)
 for(const bad of [{rotation:[0,0,0]},{op:'removeLight'},{aimAt:null},{aimAt:[1,2]},{aimAt:[0,'2',0]}])
  await assert.rejects(run({...action,...bad}),/aimAt/)
})
test('Builder can propose a spotlight pair on the local top of a new door',async()=>{
 const context={...coreContext,draftRefs:true,topSides:true,permissions:{...coreContext.permissions,builder:true}}
 const actions=[
  {op:'place',kind:'door',as:'entry'},
  {op:'addLight',topOf:{ref:'entry'},topSide:'left',follow:true},
  {op:'addLight',topOf:{ref:'entry'},topSide:'right',follow:true}
 ]
 const {calls,options}=provider({inspect:[{workflow:'hierarchy'}],actions:[]},{actions,reply:'Place a pair.'})
 assert.deepEqual((await plan({...input,context},options)).actions,actions)
 for(const {instructions} of calls){
  assert.match(instructions,/"topSide":"left"/)
  assert.match(instructions,/"topSide":"right"/)
  assert.match(instructions,/local top/)
 }
 const single={op:'addLight',topOf:'door-1',topSide:'left'}
 assert.deepEqual((await plan({...input,context:{...context,draftRefs:false}},
  provider({actions:[single],reply:'Place one.'}).options)).actions,[single])
})
test('top-side placement needs the explicit capability, Builder and a valid module target',async()=>{
 const context={...coreContext,topSides:true,permissions:{...coreContext.permissions,builder:true}}
 const add={op:'addLight',topOf:'door-1',topSide:'left'}
 for(const client of [{...context,topSides:undefined},{...context,topSides:false},{...context,topSides:1},{...coreContext,topSides:true}]){
  const {calls,options}=provider({actions:[add],reply:''})
  await assert.rejects(plan({...input,context:client},options),/topSide|Builder is disabled/)
  assert.doesNotMatch(calls[0].instructions,/topSide/)
 }
 const legacy={op:'addLight',topOf:'door-1',follow:false}
 assert.deepEqual((await plan({...input,context:{...context,topSides:undefined}},
  provider({actions:[legacy],reply:''}).options)).actions,[legacy])
 for(const action of [
   {...add,op:'light'}, {...add,op:'place'}, {...add,position:[0,0,0]},
   ...[undefined,null,0,' ',false,[]].map(topOf=>({...add,topOf})),
   ...['center','Left','',1,false,null,{}].map(topSide=>({...add,topSide}))
 ]){
   const {calls,options}=provider({inspect:[{workflow:'hierarchy'}],actions:[action]})
   await assert.rejects(plan({...input,context},options),/topSide/)
   assert.equal(calls.length,1)
 }
})
test('proposal references are local, typed, unique, and declared before use',async()=>{
 const context={...coreContext,draftRefs:true,permissions:{...coreContext.permissions,builder:true}}
 const group={op:'place',kind:'group',as:'a'}
 const light={op:'addLight',as:'b'}
 const child={op:'parent',id:'wash-1',parent:{ref:'a'}}
 for(const actions of [
  [child,group],[group,group],[group,{op:'light',id:'wash-1',as:'c'}],
  ...['','bad name','x'.repeat(49),42].map(as=>[{...group,as}]),
  [group,{...child,parent:{ref:'a',extra:true}}],[group,{...child,parent:{ref:'missing'}}],
  [group,{op:'cue',ids:[{ref:'a'}]}],[group,{op:'addLight',copyOf:{ref:'a'}}],
  [group,{op:'light',id:{ref:'a'}}],[light,{op:'object',id:{ref:'b'}}],
  [light,{op:'addLight',parent:{ref:'b'}}],[light,{op:'addLight',topOf:{ref:'b'}}],
  [group,{op:'block',parent:{ref:'a'}}],[group,{op:'removeBranch',id:'rig',parent:{ref:'a'}}],
  [light,{op:'tint',ids:{ref:'b'}}],[light,{op:'addLight',parent:'rig'}]
 ])await assert.rejects(plan({...input,context},provider({actions,reply:''}).options),/reference/i)
 await assert.rejects(plan({...input,context},provider({inspect:[{workflow:'hierarchy'}],actions:[group]},{actions:[child],reply:''}).options),/reference/i)
})
test('clients without draft references still use the two-turn hierarchy workflow',async()=>{
 const {calls,options}=provider({inspect:[{workflow:'hierarchy'}],actions:[]},{reply:'Create a group.',actions:[{op:'place',kind:'group'}]})
 await plan({...input,context:coreContext},options)
 assert.match(calls[0].instructions,/request a follow-up/)
 assert.doesNotMatch(calls[0].instructions,/"ref":/)
 assert.match(requestData(calls[1]).inspection[0].steps.join(' '),/next turn/)
 const actions=[{op:'place',kind:'group',as:'rig'},{op:'parent',id:'wash-1',parent:{ref:'rig'}}]
 await assert.rejects(plan({...input,context:coreContext},provider({actions,reply:''}).options),/reference/i)
})
test('core hierarchy access never grants geometry operations or module placement options',async()=>{
 for(const action of [
  {op:'place',kind:'door'},{op:'place',kind:'group',parent:'hidden-node'},
  {op:'object',id:'rig',finish:'chalk'},{op:'addLight',topOf:'rig'},{op:'addLight',follow:false},
  {op:'parent',id:'wash-1',parent:'hidden-node'},
  ...['parent','object','removeObject','removeBranch','mirrorObject','duplicateObject'].map(op=>({op,id:'hidden-node',parent:'rig'}))
 ]){
  const {calls,options}=provider({inspect:[{id:'wash-1',layer:1}],actions:[{op:'place',kind:'group'},action]})
  await assert.rejects(plan({...input,context:coreContext},options),/Builder is disabled/)
  assert.equal(calls.length,1)
 }
 const context={...coreContext,permissions:{...coreContext.permissions,scene:false}}
 const {options}=provider({reply:'Create group.',actions:[{op:'place',kind:'group'}]})
 await assert.rejects(plan({...input,context},options),/Enable Scene/)
})
test('one-time review allows proposing a protected group but never activates Builder',async()=>{
 const context={...coreContext,allowOnce:true,permissions:{...coreContext.permissions,scene:false}}
 const actions=[{op:'place',kind:'group'}]
 const {calls,options}=provider({reply:'Review Scene access',actions})
 assert.deepEqual((await plan({...input,context},options)).actions,actions)
 assert.match(calls[0].instructions,/one-time approval/)
 assert.equal(requestData(calls[0]).context.permissions.scene,false)
 const blocked=provider({actions:[{op:'place',kind:'box'}],reply:'Place box'})
 await assert.rejects(plan({...input,context},blocked.options),/Builder is disabled/)
})
test('selected inspection omits other stacks and teaches numeric driver edits',async()=>{
 const context={...input.context,fixtures:[{id:'wash-1'},{id:'wash-2',layers:[{name:'private-layer'}]}]}
 const action={op:'block',ids:['wash-1'],node:7,behavior:'Modify.Color.Dim',layer:1,action:'animate',
   property:'Value',period:4,wave:'sine',range:[0.2,1]}
 const trees=[{id:'wash-1',layer:1,nodes:[{id:7,behavior:action.behavior,numericTargets:['Value']}]},input.trees[1]]
 const {calls,options}=provider({inspect:[{id:'wash-1',layer:1},{id:'wash-2',layer:2}],actions:[]},
   {reply:'Animate the selected dimmer',actions:[action]})
 assert.deepEqual((await plan({...input,trees,context},options)).actions,[action])
 assert.match(calls[1].input,/outsideSelection/)
 assert.match(calls[1].input,/numericTargets/)
 for(const call of calls){
   assert.doesNotMatch(call.input,/private-layer|hidden/)
   assert.match(call.instructions,/driverBehavior/)
 }
})
test('enabled and legacy clients retain scene planning',async()=>{
 for(const permissions of [{scene:true,builder:true},{scene:true}]){
  const context={permissions,objects:[{id:'entrance',kind:'door'}]}
  const result={actions:[{op:'duplicateObject',id:'entrance'}],reply:'Copy the entrance.'}
  const {calls,options}=provider(result)
  assert.deepEqual(await plan({...input,context},options),result)
  assert.match(calls[0].instructions,/"op":"place"/)
  assert.match(calls[0].input,/entrance/)
 }
})

const batched={...input,context:{...input.context,actionBatches:true,draftRefs:true}}
function segment(offset,n,total=65) {
 return {batch:{offset,total},reply:'Draft '+(offset+n),
  actions:Array.from({length:n},(_,i)=>({op:'block',ids:['wash-1'],layer:1,node:i+offset+1,action:'bypass',value:true}))}
}
test('assemble 65 actions after one inspection without publishing intermediate replies',async()=>{
 const a=segment(0,64),b=segment(64,1)
 const {calls,options}=provider({inspect:[{id:'wash-1',layer:1}]},a,b)
 assert.deepEqual(await plan(batched,options),{actions:[...a.actions,...b.actions],reply:'Draft 65'})
 assert.equal(calls.length,3)
 assert.deepEqual(requestData(calls[2]).continuation,{offset:64,total:65,previous:a.actions})
 assert.ok(!calls[2].input.includes(input.invite))
})
test('the aggregate accepts eight complete chunks and shares validated draft handles',async()=>{
 const chunks=Array.from({length:8},(_,i)=>segment(i*64,64,512))
 chunks[0].actions[0]={op:'addLight',as:'beam'}
 chunks[7].actions[63]={op:'light',id:{ref:'beam'}}
 const result=await plan(batched,provider(...chunks).options)
 assert.equal(result.actions.length,512)
 assert.deepEqual(result.actions.at(-1).id,{ref:'beam'})
})
test('bad continuations reject the entire proposal and never fall back to the prefix',async()=>{
 for(const next of [segment(63,1),segment(64,0),segment(64,1,66),segment(64,2),
  {actions:[],reply:'incomplete'},{inspect:[{id:'wash-1',layer:1}]},
  {...segment(64,1),actions:[{op:'unsupported'}]},
  {...segment(64,1),actions:[{op:'light',id:{ref:'undeclared'}}]}]){
  const {options,calls}=provider(segment(0,64),next)
  await assert.rejects(plan(batched,options),/No changes applied/)
  assert.equal(calls.length,2)
 }
})
test('reject oversized responses, impossible totals and unsupported batch clients',async()=>{
 for(const first of [segment(0,65),segment(0,64,513),segment(0,1,512),
   {...segment(0,1,1),actions:[{op:'block',description:'é'.repeat(56000)}]}]){
  await assert.rejects(plan(batched,provider(first).options),/No changes applied/)
 }
 await assert.rejects(plan(input,provider(segment(0,64)).options),/Incomplete/)
})

test('animation windows require client support, valid bounds and no simultaneous edits',async()=>{
 const op={op:'inspectAnimation',start:51.2,duration:0.05,count:17}
 const run=(actions,remaining=1)=>plan({prompt:'inspect',context:{permissions:{lighting:true},animation:{remaining}}},{apiKey:'test',model:'test',fetchImpl:async()=>({ok:true,json:async()=>({status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify({actions,reply:'inspect'})}]}]})})})
 assert.deepEqual((await run([op])).actions,[op])
 for(const invalid of [{start:-1},{duration:100},{duration:0},{count:34},{count:1.5},{id:'outside'}])await assert.rejects(run([{...op,...invalid}]))
 await assert.rejects(run([op],0))
 await assert.rejects(run([op,op]))
})

const repairing={...batched,context:{...batched.context,batchRepair:true}}
test('retry only a rejected continuation, retaining the inspected prefix and fixed total',async()=>{
 const a=segment(0,64),b=segment(64,1)
 const bad={...b,actions:[{op:'light',id:{ref:'missing'}}],reply:'never include rejected text'}
 const {calls,options}=provider({inspect:[{id:'wash-1',layer:1}]},a,bad,b)
 const answer=await plan(repairing,options)
 assert.deepEqual(answer,{actions:[...a.actions,...b.actions],reply:b.reply})
 assert.equal(calls.length,4)
 const original=requestData(calls[2]),next=requestData(calls[3])
 assert.match(next.continuation.correction,/handles/)
 delete next.continuation.correction
 assert.deepEqual(next,original)
 assert.ok(!calls[3].input.includes(bad.reply))
})
test('repair a middle chunk once and clear correction context for the final suffix',async()=>{
 const a=segment(0,64,130),b=segment(64,64,130),c=segment(128,2,130)
 const {calls,options}=provider(a,segment(0,64,130),b,c)
 const result=await plan(repairing,options)
 assert.deepEqual(result.actions,[...a.actions,...b.actions,...c.actions])
 assert.equal(requestData(calls[3]).continuation.correction,undefined)
})
test('repeated error, replayed prefix and exhausted repair budget never publish partial edits',async()=>{
 const a=segment(0,64),bad=segment(63,1),replay={...segment(64,1),actions:a.actions.slice(0,1)}
 for(const next of [replay,bad]){
  const {calls,options}=provider(a,bad,next)
  await assert.rejects(plan(repairing,options),/Incomplete/)
  assert.equal(calls.length,3)
 }
 const {calls,options}=provider(segment(0,64,512),segment(0,64,512))
 await assert.rejects(plan(repairing,options),/Incomplete/)
 assert.equal(calls.length,2)
})
test('suffix recovery never retries inspection, access or service failures',async()=>{
 const restricted={...repairing,context:{...repairing.context,permissions:{...repairing.context.permissions,builder:false}}}
 for(const next of [{inspect:[{id:'wash-1',layer:1}]},{actions:[{op:'inspectAnimation'}]},
    {actions:[{op:'place',kind:'column'}]},undefined]){
  const {calls,options}=provider(segment(0,64),next)
  await assert.rejects(plan(restricted,options))
  assert.equal(calls.length,2)
 }
})

test('discover scoped operations by keyword and query with a second page, then describe',async()=>{
 const lookup=(kind,fields)=>({workflow:'commands',kind,...fields})
 const {calls,options}=provider(
  {inspect:[lookup('search',{text:'COLOR'}),lookup('query',{category:'lighting',limit:2})]},
  {inspect:[lookup('query',{category:'lighting',limit:2,offset:2}),lookup('describe',{op:'color'})]},
  {actions:[],reply:'Read only'})
 assert.deepEqual(await plan(input,options),{actions:[],reply:'Read only'})
 const [search,first]=requestData(calls[1]).inspection
 assert.ok(search.items.some(e=>e.op==='color'))
 assert.equal(first.next,2)
 const [second,description]=requestData(calls[2]).inspection
 assert.equal(new Set([...first.items,...second.items].map(e=>e.op)).size,4)
 assert.match(description.args,/layer/)
 assert.deepEqual(requestData(calls[2]).discovery,[search,first])
})
test('inspect an allowed block without leaking sibling nodes, command strings or external targets',async()=>{
 const ref={workflow:'commands',kind:'inspect',op:'block',id:'wash-1',layer:1,node:7}
 const request={...input,trees:[{...input.trees[0],nodes:[
  {...input.trees[0].nodes[0],edits:{bypass:true}},{id:8,behavior:'private sibling'}]},input.trees[1]]}
 const {calls,options}=provider({inspect:[ref]},{actions:[],reply:'Read'})
 await plan(request,options)
 const [info]=requestData(calls[1]).inspection
 assert.equal(info.behavior,'Create.Color')
 assert.deepEqual(info.edits,{bypass:true})
 assert.doesNotMatch(calls[1].input,/private sibling/)
 await assert.rejects(plan(request,provider({inspect:[{...ref,id:'wash-2',layer:2,node:3}]}).options),/scope/)
})
test('deny unsupported commands, disabled categories, oversized pages and side effects',async()=>{
 for(const fields of [
  {kind:'search',text:'',limit:9},{kind:'query',offset:-1},{kind:'query',category:'shell'},
  {kind:'describe',op:'addLight'},{kind:'describe',op:'object'},
  {kind:'describe',op:'validate'},{kind:'describe',op:'preview'},{kind:'describe',op:'diff'},
  {kind:'describe',op:'constructor'},{kind:'invoke',op:'tint'},{kind:'query',command:'open:Stack'}
 ]){
  const {calls,options}=provider({inspect:[{workflow:'commands',...fields}]})
  await assert.rejects(plan(input,options),/discovery|unavailable/)
  assert.equal(calls.length,1)
 }
 const inspect=[{workflow:'commands',kind:'query'}]
 await assert.rejects(plan(input,provider({inspect,actions:[{op:'tint'}]}).options),/discovery/)
 await assert.rejects(plan(input,provider({inspect:Array(5).fill(inspect[0])}).options),/discovery/)
 const {calls,options}=provider({inspect},{inspect},{inspect})
 await assert.rejects(plan(input,options),/Inspection limit/)
 assert.equal(calls.length,3)
 await assert.rejects(plan(input,provider({actions:inspect,reply:'run'}).options),/Unsupported/)
})
test('empty scene and virtual deletion respect client version, fixture kind and selection',async()=>{
 const context={...input.context,virtualRemoval:true,fixtures:[...input.context.fixtures,{id:'helper',virtual:true}]}
 const draft={reply:'Delete unused helper',actions:[{op:'removeSources',sources:['helper']}]}
 const request={...input,context}
 await assert.rejects(plan(request,provider(draft).options),/virtual fixture/)
 context.permissions={...context.permissions,selected_only:false}
 const {calls,options}=provider(draft)
 assert.deepEqual((await plan(request,options)).actions,draft.actions)
 assert.match(calls[0].instructions,/including the last spotlight/)
 assert.doesNotMatch(calls[0].instructions,/Only managed sources/)
 const old=provider({reply:'Check',actions:[]})
 await plan(input,old.options)
 assert.match(old.calls[0].instructions,/Only managed sources/)
 draft.actions[0].sources=['wash-1']
 await assert.rejects(plan(request,provider(draft).options),/virtual fixture/)
})
test('discovery respects selected-only, Builder, scene and lighting restrictions',async()=>{
 const context={...input.context,permissions:{...input.context.permissions,builder:false,lighting:false,lights:true,scene:true}}
 const {calls,options}=provider({inspect:[{workflow:'commands',kind:'query'}]},{actions:[],reply:'Read'})
 await plan({...input,context},options)
 assert.deepEqual(requestData(calls[1]).inspection[0].items.map(e=>e.op),['removeSources','light','removeLight'])
})

test('editor hints remain data and never authorize a new stack',async()=>{
 const focusHints={panel:'Inspector',block:{fixture:'wash-2',layer:1,node:3,behavior:'Create.Color'},property:{key:'Color'}}
 const {calls,options}=provider({reply:'Select the fixture first',actions:[]})
 await plan({...input,context:{...input.context,focusHints}},options)
 const {context}=requestData(calls[0])
 assert.deepEqual(context.focusHints,focusHints)
 assert.deepEqual(context.stackTargets,['wash-1'])
 assert.match(calls[0].instructions,/focusHints/)
 assert.ok(!calls[0].instructions.includes('wash-2'))
})

function savedRig(selected=false){
 const fixtures=Array.from({length:20},(_,i)=>({id:'lamp-'+i}))
 const uses=fixtures.map(f=>({fixture:f.id,layer:1,node:1}))
 const context={studioCommands:1,savedStacks:1,fixtures,permissions:{lighting:true,selected_only:selected,fixtures:fixtures.slice(0,4).map(f=>f.id)}}
 const item={id:'wash',name:'Warm',behavior:'Modify.Color.Dim',uses,fields:[{path:'',property:'Value',value:0.3}]}
 return {...input,context,savedCatalog:{items:[item]}}
}
test('prefer one definition for five lights and check every owner before a definition edit',async()=>{
 const rig=savedRig(), restricted=savedRig(true)
 rig.context.savedReferences=restricted.context.savedReferences=1
 const targets=rig.context.fixtures.slice(0,5).map(f=>({fixture:f.id,layer:1}))
 const share={op:'studio',command:'saved.share',name:'Pulse',targets}
 const set={op:'studio',command:'saved.set',id:'wash',path:'',property:'Value',value:0.42}
 const run=(data,action)=>plan(data,provider({actions:[action],reply:'Preview'}).options)
 const {calls,options}=provider({actions:[share],reply:'Share'})
 await plan(rig,options)
 assert.match(calls[0].instructions,/Prefer one shared stack definition/)
 await run(rig,set)
 for(const action of [share,set]){
  await assert.rejects(run(restricted,action))
  await assert.rejects(run(savedRig(),action))
 }
 for(const bad of [{...share,targets:targets.slice(0,1)},{...set,path:'/private'},{...set,targets},{...set,value:{}}])await assert.rejects(run(rig,bad))
})
test('inspect saved definitions and field pages without sending the entire shelf to the model',async()=>{
 const req=savedRig(true), ref={workflow:'commands',kind:'saved'}
 const {calls,options}=provider({inspect:[ref]},{inspect:[{...ref,id:'wash',limit:2}]},{actions:[],reply:'Review'})
 await plan(req,options)
 assert.ok(!calls[0].input.includes('Warm'))
 const summary=requestData(calls[1]).inspection[0].items[0]
 assert.equal(summary.visibleUses,4)
 assert.equal(summary.restricted,true)
 const page=requestData(calls[2]).inspection[0]
 assert.equal(page.uses.next,2)
 assert.equal(page.fields.items[0].property,'Value')
 assert.ok(!JSON.stringify(page).includes('lamp-5'))
})
test('review shared edits against every implicit use, with local override and detach scoped to one',async()=>{
 const targets=[{fixture:'lamp-0',layer:1}]
 const update={op:'studio',command:'saved.update',id:'wash',targets}
 const run=(data,action)=>plan(data,provider({actions:[action],reply:'Preview'}).options)
 await assert.rejects(run(savedRig(true),update))
 await run(savedRig(),update)
 const patch={...update,command:'saved.override',path:'',property:'Value',value:0.1}
 await run(savedRig(true),patch)
 await run(savedRig(true),{...update,command:'saved.unique'})
 await run(savedRig(true),{op:'studio',command:'saved.consolidate',name:'Pair',targets:[...targets,{fixture:'lamp-1',layer:1}]})
 for(const bad of [{...patch,path:'/private'},{...patch,extra:true},{...update,command:'saved.export'},{...update,targets:[{fixture:'lamp-0',layer:0}]},{...update,command:'saved.link',targets:[...targets,...targets]}])await assert.rejects(run(savedRig(),bad))
 const old=savedRig();delete old.context.savedStacks
 await assert.rejects(run(old,update))
})

test('saved catalogue passes the hosted payload filter, stays version gated, and supports discovery',async()=>{
 const {draftPayload}=require('./access.cjs')
 const rig=savedRig()
 assert.throws(()=>draftPayload({...rig,savedCatalog:{items:[null]}}))
 const input=draftPayload({...rig,personal:[{id:'not-in-project'}]})
 assert.equal(input.personal,undefined)
 assert.equal(input.savedCatalog.items[0].id,'wash')
 const inspect=[{workflow:'commands',kind:'describe',op:'saved.update'}]
 const {calls,options}=provider({inspect},{reply:'Review the source',actions:[]})
 await plan(input,options)
 assert.equal(requestData(calls[1]).inspection[0].args.command,'saved.update')
 const off={...input,context:{...input.context,savedStacks:undefined}}
 await assert.rejects(plan(off,provider({inspect}).options))
})
