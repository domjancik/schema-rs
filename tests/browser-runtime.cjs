const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const http = require('node:http');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE);
const root = path.resolve('target/browser-site');
assert(fs.existsSync(path.join(root, 'studio.html')), 'Build the browser host first');
const types = {'.html':'text/html','.js':'text/javascript','.mjs':'text/javascript','.wasm':'application/wasm','.json':'application/json','.css':'text/css','.svg':'image/svg+xml'};
const server = http.createServer((req,res) => {
  const url = new URL(req.url,'http://localhost');
  let name = ['/play','/app'].includes(url.pathname) ? '/studio.html' : url.pathname === '/mobile' ? '/mobile.html' : url.pathname === '/preview' ? '/preview.html' : url.pathname;
  const file = path.resolve(root,'.'+name);
  const config=JSON.parse(fs.readFileSync(path.resolve('scripts/publication/vercel.json'),'utf8'));
  const policy=config.headers.find(group=>group.source===url.pathname)||config.headers[0];
  for(const header of policy.headers)res.setHeader(header.key,header.value);
  if (!file.startsWith(root+path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {res.writeHead(404);res.end();return;}
  res.setHeader('Content-Type',types[path.extname(file)]||'application/octet-stream');
  fs.createReadStream(file).pipe(res);
});
(async()=>{
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
  const base=process.env.SCHEMA_BROWSER_URL||'http://127.0.0.1:'+server.address().port;
  const browser=await chromium.launch({channel:'chrome',headless:true});
  try {
    const page=await browser.newPage(), errors=[], apiRequests=[];
    page.on('pageerror',error=>errors.push(error.message));
    page.on('console',message=>{if(message.type()==='error'&&/violates.*Content Security Policy|Refused.*security policy/i.test(message.text()))errors.push(message.text().slice(-400));});
    page.on('request',request=>{if(new URL(request.url()).pathname.startsWith('/api/'))apiRequests.push(request.url());});
    await page.goto(base+'/play?view=studio');
    await page.waitForFunction(()=>window.SchemaEngine?.kind==='browser'&&document.querySelector('#world .block'));
    const state=()=>page.evaluate(()=>SchemaEngine.request('/api/state'));
    await page.getByRole('button',{name:'System logs',exact:true}).click();
    const logs = page.locator('#system-logs-dialog');
    await logs.locator('.system-log-row').first().waitFor();
    assert((await logs.innerText()).includes('Schéma engine started'));
    const logsBefore = await page.evaluate(()=>SchemaEngine.request('/api/state'));
    const journal = await page.evaluate(()=>SchemaEngine.request('/api/logs',{after:0,limit:1}));
    assert.equal(journal.entries.length,1);
    const logsAfter = await page.evaluate(()=>SchemaEngine.request('/api/state'));
    assert.equal(logsAfter.snapshot.revision,logsBefore.snapshot.revision);
    assert.deepEqual(logsAfter.project,logsBefore.project);
    assert(!('logs' in logsAfter));
    await logs.screenshot({path:'target/system-logs-studio.png'});
    await logs.getByRole('button',{name:'Close',exact:true}).click();
    const previousView = await page.getByLabel('View type',{exact:true}).first().inputValue();
    await page.getByLabel('View type',{exact:true}).first().selectOption('logs');
    await page.locator('.workspace-panel .system-log-row').first().waitFor();
    await page.getByLabel('View type',{exact:true}).first().selectOption(previousView);

    const original=await state();
    assert.equal(original.project.output.enabled,false);
    await page.evaluate(async()=>{
      const data=await SchemaEngine.request('/api/state');
      await SchemaEngine.request('/api/import',{fixture:'fixture-1',layer:0,yaml:'name: Web motion\nstack:\n  Create.Value.LFO: {Period: 1, Type: 0}\n',expected_revision:data.snapshot.revision});
    });
    const a=await state();await page.waitForTimeout(180);const b=await state();
    assert.notEqual(a.snapshot.fixtures[0].result.value,b.snapshot.fixtures[0].result.value);
    await page.evaluate(async()=>{
      const data=await SchemaEngine.request('/api/state');
      await SchemaEngine.request('/api/command',{expected_revision:data.snapshot.revision,command:{type:'set_dimmer',fixture:'fixture-1',value:0.37}});
      await SchemaEngine.request('/api/session/save',{});
    });
    const changed=await state();
    const conflict=await page.evaluate(async()=>{try{await SchemaEngine.request('/api/command',{expected_revision:0,command:{type:'undo'}});return false;}catch(e){return e.message.includes('Revision conflict');}});
    assert(conflict);
    await page.reload();
    await page.waitForFunction(()=>window.SchemaEngine?.kind==='browser'&&document.querySelector('#world .block'));
    const restored=await state();assert.equal(restored.project.fixtures[0].dimmer,0.37);assert.equal(restored.snapshot.revision,changed.snapshot.revision);assert(restored.snapshot.can_undo);
    await page.evaluate(async()=>{const d=await SchemaEngine.request('/api/state');await SchemaEngine.request('/api/command',{expected_revision:d.snapshot.revision,command:{type:'undo'}});});
    assert.equal((await state()).project.fixtures[0].dimmer,original.project.fixtures[0].dimmer);
    const beforeBusy=await state();await page.evaluate(()=>{const end=performance.now()+220;while(performance.now()<end){}});const afterBusy=await state();assert(afterBusy.snapshot.frame>beforeBusy.snapshot.frame+3,'Worker continues while UI thread is busy');
    await page.evaluate(async()=>{const d=await SchemaEngine.request('/api/state');await SchemaEngine.request('/api/projects/save',{id:'browser-test',title:'Browser test',overwrite:false,expected_revision:d.snapshot.revision});});
    assert((await page.evaluate(()=>SchemaEngine.request('/api/projects'))).projects.some(p=>p.id==='browser-test'));
    const guarded=await page.evaluate(async()=>{const {SchemaPlayer}=await import('/schema-player.mjs');let locked=false,invalid=false;try{await SchemaPlayer.create({persist:true,sessionId:sessionStorage.getItem('schema-browser-session')});}catch(e){locked=e.message.includes('already open');}const before=await SchemaEngine.request('/api/state');const player=await SchemaEngine.ready;try{await player.restore({version:999});}catch{invalid=true;}const after=await SchemaEngine.request('/api/state');return locked&&invalid&&before.snapshot.revision===after.snapshot.revision;});assert(guarded);
    await page.evaluate(async()=>{await SchemaEngine.request('/api/project/save',{name:'partial',scope:'layout'});await SchemaEngine.request('/api/project/save',{name:'partial',scope:'content',fixtures:['fixture-1'],layer:0});const d=await SchemaEngine.request('/api/state');await SchemaEngine.request('/api/projects/load',{id:'partial',expected_revision:d.snapshot.revision});});
    const unavailable=await page.evaluate(async()=>{const d=await SchemaEngine.request('/api/state');try{await SchemaEngine.request('/api/command',{expected_revision:d.snapshot.revision,command:{type:'set_output',config:{...d.project.output,enabled:true}}});return false;}catch(e){return e.message.includes('unavailable');}});assert(unavailable);
    await page.evaluate(async()=>{const d=await SchemaEngine.request('/api/state');await SchemaEngine.request('/api/projects/load',{id:'browser-test',expected_revision:d.snapshot.revision});});
    await page.evaluate(()=>refresh(true));
    await page.locator('.workspace-panel[data-view="setup"] [aria-label="View type"]').selectOption('scene');
    await page.locator('.workspace-panel[data-view="scene"]').getByRole('button',{name:'3D',exact:true}).click();
    const beforePlacement=await state();
    await page.getByRole('button',{name:'Place selected fixture',exact:true}).click();
    const placement=page.getByRole('dialog',{name:'Fixture position',exact:true});
    await placement.getByLabel('Y position (m)',{exact:true}).fill('2.5');
    await placement.getByRole('button',{name:'Apply position',exact:true}).click();
    await page.waitForFunction(()=>ui.data.project.fixtures[0].position[1]===2.5);
    assert.equal((await state()).snapshot.revision,beforePlacement.snapshot.revision+1);
    await page.locator('#undo').click();
    await page.waitForFunction(position=>JSON.stringify(ui.data.project.fixtures[0].position)===JSON.stringify(position),beforePlacement.project.fixtures[0].position);
    assert.deepEqual((await state()).project,beforePlacement.project);
    // Preview panels must never navigate the protected Studio inside an iframe.
    await page.locator('.workspace-panel[data-view=scene]').getByRole('combobox',{name:'View type',exact:true}).selectOption('gpu');
    const previewFrame=await (await page.locator('iframe.panel-preview').elementHandle()).contentFrame();
    await previewFrame.waitForFunction(()=>Number(document.querySelector('#preview-stats')?.dataset.frames)>1);
    assert.equal(await previewFrame.locator('a[href], #scene-preview').count(),0);
    assert.equal(await previewFrame.locator('#preview-close').isVisible(),false);
    await previewFrame.press('#preview-canvas','Escape');
    assert.equal(await previewFrame.locator('#scene-preview-dialog').isVisible(),true);
    await page.goto(base+'/preview?quality=low&backend=webgl');
    await page.waitForFunction(()=>Number(document.querySelector('#preview-stats')?.dataset.frames)>1);
    await page.getByRole('button',{name:'Return to Studio',exact:true}).click();
    await page.waitForURL('**/app?view=studio');
    await page.waitForFunction(()=>window.SchemaEngine?.kind==='browser'&&document.querySelector('#world .block'));
    assert.deepEqual((await state()).project,beforePlacement.project,'Preview navigation preserves authored state');
    await page.goto(base+'/animation-demo.html');
    await page.waitForFunction(()=>document.querySelector('.shape').style.getPropertyValue('--schema-value')!=='');
    const css=await page.locator('.shape').first().getAttribute('style');await page.waitForTimeout(100);assert.notEqual(await page.locator('.shape').first().getAttribute('style'),css);
    await page.getByRole('button',{name:'Pause',exact:true}).click();
    await page.waitForFunction(()=>window.demoPlayer?.lastFrame?.paused===true);
    await page.goto(base+'/mobile');
    await page.waitForFunction(()=>window.SchemaEngine?.kind==='browser');
    const mobile=await page.evaluate(()=>SchemaEngine.request('/api/state'));assert.equal(mobile.project.fixtures.length,8);
    await page.evaluate(()=>SchemaLogs.open());
    await page.locator('#system-logs-dialog .system-log-row').first().waitFor();
    await page.locator('#system-logs-dialog').getByRole('button',{name:'Close',exact:true}).click();
    await page.locator('.app-menu summary').click();
    await page.getByRole('button',{name:'Servers',exact:true}).click();
    const servers=page.getByRole('dialog',{name:'Servers',exact:true});
    await servers.getByLabel('Server address',{exact:true}).fill('stage.local:8787');
    await servers.getByLabel('Server name',{exact:true}).fill('Test stage');
    await servers.getByRole('button',{name:'Save server',exact:true}).click();
    await page.evaluate(async()=>{const s=await SchemaEngine.request('/api/state');await SchemaEngine.request('/api/command',{expected_revision:s.snapshot.revision,command:{type:'set_dimmer',fixture:'fixture-3',value:.42}})});
    const beforeUpdate=await state();
    const blockedReload=await page.evaluate(async()=>{
      const state=await SchemaEngine.request('/api/state'),input=document.querySelector('#servers-dialog [aria-label="Server address"]');
      input.addEventListener('blur',()=>{SchemaEngine.request('/api/command',{expected_revision:state.snapshot.revision-1,command:{type:'undo'}}).catch(()=>{});},{once:true});
      input.focus();
      try{await SchemaAppNavigation.prepare();return false;}catch(error){return /Revision conflict/.test(error.message);}
    });
    assert(blockedReload,'A field commit that fails during preparation must block app reload');

    await page.route('**/browser-build.json',route=>route.fulfill({json:{source_commit:'a'.repeat(40)}}));
    await servers.getByRole('button',{name:'Check for app updates',exact:true}).click();
    await servers.getByRole('button',{name:'Update app now',exact:true}).waitFor();
    await Promise.all([page.waitForEvent('domcontentloaded'),servers.getByRole('button',{name:'Update app now',exact:true}).click()]);
    await page.waitForFunction(()=>SchemaEngine?.kind==='browser'&&document.querySelector('#save')&&SchemaAppUpdates);
    assert.deepEqual((await state()).project,beforeUpdate.project,'App reload preserves the authored project');
    assert((await state()).snapshot.can_undo,'App reload preserves undo');
    assert.equal(await page.evaluate(()=>SchemaServersCore.repository(localStorage).list()[0].origin),'http://stage.local:8787');
    await page.evaluate(async()=>{const s=await SchemaEngine.request('/api/state');await SchemaEngine.request('/api/command',{expected_revision:s.snapshot.revision,command:{type:'undo'}})});
    assert.notEqual((await state()).project.fixtures.find(f=>f.id==='fixture-3').dimmer,.42);
    await page.evaluate(async()=>{const s=await SchemaEngine.request('/api/state');await SchemaEngine.request('/api/command',{expected_revision:s.snapshot.revision,command:{type:'redo'}})});
    assert.deepEqual((await state()).project,beforeUpdate.project);
    await page.unroute('**/browser-build.json');
    const deterministic=await page.evaluate(async()=>{const {SchemaPlayer}=await import('/schema-player.mjs');const a=await SchemaPlayer.create({autoTick:false}),b=await SchemaPlayer.create({autoTick:false});try{const x=await a.advance(.1),y=await b.advance(.1);const same=JSON.stringify(x.snapshot.fixtures)===JSON.stringify(y.snapshot.fixtures);await a.request('/api/import',{fixture:'fixture-1',layer:0,yaml:'name: Script test\nstack:\n  Script.Value: {Code: \"0.25 + 0.5\"}\n',expected_revision:0});const scripted=await a.advance(.1);const scriptWorks=scripted.snapshot.fixtures[0].result.value===.75;a.dispose();let rejected=false;try{await a.advance(.1);}catch{rejected=true;}return same&&rejected&&scriptWorks;}finally{a.dispose();b.dispose();}});assert(deterministic);
    assert.deepEqual(apiRequests,[],'No engine API requests leave the browser');
    assert.deepEqual(errors,[]);

    const held=await page.evaluate(async()=>{
      const {SchemaPlayer}=await import('/schema-player.mjs');
      const player=await SchemaPlayer.create({autoTick:false});
      try {
        await player.request('/api/import',{fixture:'fixture-1',layer:0,expected_revision:0,
          yaml:"name: Hold\nstack:\n  Modify.SampleAndHold:\n    Sample: true\n    in:\n      - Create.Value: {Value: 0.25}"});
        const first=await player.advance(.1);
        const root=first.project.content['fixture-1'][0].root;
        const set=(node,key,value)=>({type:'set_property',fixture:'fixture-1',layer:0,node,key,value});
        await player.request('/api/command',{expected_revision:first.snapshot.revision,
          command:{type:'batch',commands:[set(root.id,'Sample',false),set(root.children[0].id,'Value',.9)]}});
        return (await player.advance(.1)).snapshot.fixtures[0].result.value;
      } finally {player.dispose();}
    });
    assert.equal(held,.25);
    const dimmed=await page.evaluate(async()=>{
      const {SchemaPlayer}=await import('/schema-player.mjs');
      const player=await SchemaPlayer.create({autoTick:false});
      try {
        await player.request('/api/import',{fixture:'fixture-1',layer:0,expected_revision:0,
          yaml:"name: Color\nstack:\n  Create.Color:\n    Color: '#ff00ff33'\n    Dim by incoming value: true\n    in:\n      - Create.Value: {Value: 0.5}"});
        const bank=(await player.advance(.1)).snapshot.fixtures[0].result;
        return [bank.colors[0],bank.value];
      } finally {player.dispose();}
    });
    assert.deepEqual(dimmed,[[.5,0,.5,.2],.5]);
    const authoring=await page.evaluate(async()=>{
      const request=(path,body)=>SchemaEngine.request(path,body),state=()=>request('/api/state');
      const command=async command=>request('/api/command',{command,expected_revision:(await state()).snapshot.revision});
      await command({type:'save_checkpoint',name:'WASM before bundle'});
      const before=await state(),fixture=before.project.fixtures[0],root=before.project.content[fixture.id][0].root;
      await command({type:'set_node_bypassed',fixture:fixture.id,layer:0,node:root.id,bypassed:true});
      const yaml=await request('/api/export/'+fixture.id+'/0');
      if(!yaml.includes('bypassed'))return false;
      await command({type:'history_jump',offset:-1});
      if((await state()).project.content[fixture.id][0].root.bypassed)return false;
      const bundle=await request('/api/projects/bundle');bundle.project.name='WASM portable';bundle.resources['browser/example.bin']=[5,8,13];
      bundle.project.authoring={...bundle.project.authoring,version:1,palette:{version:1,groups:[{name:'Basics',blocks:['Create.Value.Constant','Plugin.demo.Gain']}]}};
      bundle.plugins.packages.demo={folder:'gain',enabled:true,manifest:{api_version:1,id:'demo',version:'1.0.0',components:[{name:'Gain',description:'Portable native graph',defaults:{Gain:2},graph:{'Modify.Value.MapTo':{Minimum:0,Maximum:'$Gain',in:[{'Plugin.Input':null}]}}}]}};
      await request('/api/projects/bundle',{bundle,expected_revision:(await state()).snapshot.revision});
      const catalog=await request('/api/catalog');if(!catalog.some(b=>b.key==='Plugin.demo.Gain'))return false;
      const report=await request('/api/usage');
      if(!report.blocks[root.behavior]?.installed.instances||report.blocks['Plugin.demo.Gain'])return false;
      if((await state()).project.authoring.palette.groups[0].blocks.join(',')!=='Create.Value,Plugin.demo.Gain')return false;
      await command({type:'set_debug_focus',target:{fixture:fixture.id,layer:0,node:root.id}});
      await request('/api/session/save',{});
      const session=await request('/api/session');return session.project.name==='WASM portable'&&!session.project.output.enabled&&session.resources['browser/example.bin'][2]===13&&!!session.checkpoints['WASM before bundle']&&session.undo.length>0;
    });
    assert(authoring,'Actual WASM supports bypass, atomic history, checkpoints and portable resources/components');
    await page.reload();await page.waitForFunction(()=>SchemaEngine?.kind==='browser'&&document.querySelector('#save'));
    const recovered=await page.evaluate(()=>SchemaEngine.request('/api/session'));
    assert.equal(recovered.project.name,'WASM portable');assert(recovered.checkpoints['WASM before bundle']);assert.deepEqual(recovered.resources['browser/example.bin'],[5,8,13]);assert(!recovered.snapshot.debug_focus,'Debug output never resumes after reload');assert.equal(recovered.project.output.enabled,false);assert(recovered.undo.length>0);
    assert.deepEqual(errors,[]);assert.deepEqual(apiRequests,[]);
    console.log('WASM authoring, portable resources/plugins, checkpoint/history persistence, transient debug, editing and Worker isolation passed');
  } finally {await browser.close();server.close();}
})().catch(e=>{console.error(e);server.close();process.exitCode=1;});
