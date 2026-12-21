const test=require('node:test');const assert=require('node:assert/strict');const fs=require('node:fs');const path=require('node:path');const vm=require('node:vm');
test('Merge is a Combine block and retired Tool keys are absent', () => {
  const metadata = JSON.parse(fs.readFileSync(path.join(__dirname, '../web/block-metadata.json'), 'utf8'));
  assert.equal(metadata['Combine.Merge'].category, 'Combine');
  assert.equal(metadata['Combine.Merge'].icon, 'icons/Combine.Merge.svg');
  assert.equal(metadata['Tool.Merge'], undefined);
  assert(!Object.keys(metadata).some(key => key.includes('.Deprecated.') || key.startsWith('S.Pong.')));
  const blocks = Object.entries(metadata).map(([key, block]) => ({ key, ...block }));
  assert.equal(library().search(blocks, 'Combine.Merge', {category:'Combine'})[0]?.key, 'Combine.Merge');
});
test('exact creator keys win over family and fuzzy matches', () => {
  const metadata = JSON.parse(fs.readFileSync(path.join(__dirname, '../web/block-metadata.json'), 'utf8'));
  const blocks = Object.entries(metadata).map(([key, block]) => ({ key, ...block }));
  for (const key of ['Create.Color', 'Create.Value', 'Create.Position', 'Create.Color.Grayscale']) {
    assert.equal(library().search(blocks, key)[0]?.key, key);
  }
  assert.equal(library().search(blocks, 'grayscale')[0]?.key, 'Create.Color.Grayscale');
});
function library(){const context={};vm.createContext(context);const source=fs.readFileSync(path.join(__dirname,'../web/catalog-browser.js'),'utf8');vm.runInContext(source,context);return context.SchemaCatalog;}
const rows=[{key:'Modify.Value.Clamp',name:'Clamp value',category:'Modify',domain:'Value',summary:'Keep a value inside bounds.',description:'Limit a number to a range.',keywords:['limit','bound'],extension:false},{key:'Create.Value.LFO',name:'Oscillator',category:'Create',domain:'Value',summary:'Generate a repeating wave.',description:'Sine, triangle and sawtooth.',keywords:['lfo','wave','periodic'],extension:false},{key:'Spatial.Distance',name:'Spatial distance',category:'Spatial',domain:'Spatial',summary:'Distance to another fixture or point.',description:'Measure distance in metres.',keywords:['fixture','position','falloff'],extension:true}];
test('fuzzy browsing ranks transposed typos, abbreviations and synonyms',()=>{const l=library();assert.equal(l.search(rows,'clmap')[0].key,'Modify.Value.Clamp');assert.equal(l.search(rows,'lfo')[0].key,'Create.Value.LFO');assert.equal(l.search(rows,'distnce')[0].key,'Spatial.Distance');assert.equal(l.search(rows,'bound')[0].key,'Modify.Value.Clamp');assert.equal(l.search(rows,'fixture distance')[0].key,'Spatial.Distance');});
test('category, domain, scope and favorites filters combine',()=>{const l=library();assert.equal(l.search(rows,'',{category:'Create',domain:'Value',scope:'native'}).length,1);assert.equal(l.search(rows,'',{category:'Spatial',scope:'native'}).length,0);assert.equal(l.search(rows,'',{category:'favorites',favorites:['Create.Value.LFO']})[0].key,'Create.Value.LFO');assert.equal(l.search(rows,'nonsenseunrelated').length,0);});
test('every metadata entry has a unique standalone accessible SVG and description',()=>{const metadata=JSON.parse(fs.readFileSync(path.join(__dirname,'../web/block-metadata.json'),'utf8'));const icons=new Set();for(const[key,m]of Object.entries(metadata)){assert(m.name&&m.category&&m.domain&&m.summary&&m.description.length>50,key);assert(m.keywords.length>=2,key);const svg=fs.readFileSync(path.join(__dirname,'../web',m.icon),'utf8');assert(svg.includes('<svg')&&svg.includes('<title')&&svg.includes('<desc')&&svg.includes('viewBox="0 0 48 48"'),key);assert(!/<script|\bon\w+=|(?:href|src)=/i.test(svg),key);assert(!icons.has(svg),key);icons.add(svg);}const documented=JSON.parse(fs.readFileSync(path.join(__dirname,'../docs/documented-catalog.json'),'utf8'));const retired=Object.keys(documented).filter(key=>!metadata[key]).sort();
assert.deepEqual(retired,['Combine.Crossfade','Pick.Alternate','Pick.Audio.Beat','Pick.Audio.Power','Pick.BPM','Pick.Channel','Pick.Controller','Pick.Group','Pick.LTP','Pick.Time','Test.Widgets.FilePicker']);
assert.deepEqual([...new Set(Object.values(metadata).map(m=>m.category))].sort(),['Action','Combine','Create','Modify']);
assert.equal(Object.keys(metadata).length,189);});
