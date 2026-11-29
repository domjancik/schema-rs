const test=require('node:test'),assert=require('node:assert/strict'),O=require('../web/output-core.js');
const p={dmx_models:{uv:{slots:[{},{}]}},fixtures:[{id:'a',model:'dimmer',dmx_model:'uv',address:1,universe:0,pixel_positions:[[0,0,0]]},{id:'b',model:'dimmer',address:3,universe:0,pixel_positions:[[0,0,0]]}]};
test('footprints reserve constant slots and universe usage includes every occupied byte',()=>{assert.equal(O.footprint(p,p.fixtures[0]),2);assert.deepEqual(O.usage(p,0).slice(0,4).map(f=>f?.id||null),['a','a','b',null]);});
test('drag to a vacant address is exact and occupied destinations reindex atomically',()=>{let cmd=O.patch(p,'a',0,10);assert.equal(cmd.commands[0].fixture.address,10);cmd=O.patch(p,'b',0,1);assert.deepEqual(cmd.commands.map(c=>[c.fixture.id,c.fixture.address]),[['b',1],['a',2]]);assert.throws(()=>O.patch(p,'a',32767,512),/32767/);assert.equal(p.fixtures[0].address,1);});
test('daily dimming preview wraps between the last and first keyframes',()=>{assert.equal(O.level({enabled:true,master:1,points:[{minute:360,level:0},{minute:1080,level:1}]},0),0.5);assert.equal(O.time(60),'01:00');assert.equal(O.minute('23:59'),1439);});

test('routed usage includes spillover and repack keeps complete logical strips',()=>{
 const q={output:{channels_per_universe:512,destinations:{wled:{target:'127.0.0.1:1',channels_per_universe:510}}},dmx_models:{},fixtures:[{id:'strip',name:'Strip',output:'wled',universe:1,address:1,model:'rgb',pixel_positions:Array(360).fill([0,0,0])},{id:'next',name:'Next',output:'wled',universe:3,address:61,model:'rgb',pixel_positions:Array(360).fill([0,0,0])}]};
 assert.equal(O.usage(q,2,'wled').filter(Boolean).length,510);
 assert.equal(O.usage(q,1,'').filter(Boolean).length,0);
 assert.deepEqual(O.spans(q,q.fixtures[0]).map(s=>[s.universe,s.start,s.length,s.offset]),[[1,0,510,0],[2,0,510,510],[3,0,60,1020]]);
 const cmd=O.patch(q,'next',2,1,'wled');assert.deepEqual(cmd.commands.map(c=>[c.fixture.id,c.fixture.universe,c.fixture.address]),[['next',1,1],['strip',3,61]]);
 assert.equal(q.fixtures[0].address,1);
 assert.throws(()=>O.patch(q,'next',1,511,'wled'),/510/);
});

test('ordinary zero-pixel system hosts reserve no channels',()=>{const host={id:'world',name:'World',model:'rgb',universe:0,address:1,pixel_positions:[]};assert.equal(O.footprint(p,host),0);assert.deepEqual(O.spans(p,host),[]);assert.equal(O.range(p,host),'No DMX channels');});
