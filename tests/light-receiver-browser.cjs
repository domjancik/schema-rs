// Generate reference with SCHEMA_LIGHT_REFERENCE=target/light-receiver-reference.json
// cargo test --test light_receiver_rings. SCHEMA_LIGHT_PROJECT optionally supplies Kfir.
const assert = require('node:assert/strict');
const fs = require('node:fs'), path = require('node:path'), http = require('node:http');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE);
const root = path.resolve(process.env.SCHEMA_LIGHT_WASM || 'target/light-receiver-wasm');
const reference = JSON.parse(fs.readFileSync('target/light-receiver-reference.json', 'utf8'));
const server = http.createServer((req, res) => {
  const name = new URL(req.url, 'http://localhost').pathname;
  if (name === '/') return res.end('<title>Mapped light receiver regression</title>');
  const file = path.resolve(root, '.' + name);
  if (!file.startsWith(root + path.sep) || !fs.existsSync(file)) { res.writeHead(404); return res.end(); }
  res.setHeader('Content-Type', file.endsWith('.wasm') ? 'application/wasm' : 'text/javascript');
  fs.createReadStream(file).pipe(res);
});
(async () => {
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const browser = await chromium.launch({ channel: 'chrome', headless: true });
  try {
    const page = await browser.newPage();
    await page.goto('http://127.0.0.1:' + server.address().port);
    const result = await page.evaluate(async ({ project, frames }) => {
      const { default: init, BrowserEngine } = await import('/schema_web.js');
      await init();
      const e = new BrowserEngine(JSON.stringify(project));
      let maxError = 0, count = 0;
      for (const expected of frames) {
        e.request('/api/command', JSON.stringify({ command: { type: 'move_fixture', fixture: 'source', position: expected.position } }));
        const actual = JSON.parse(e.advance(0)).snapshot;
        if (actual.diagnostics.length) throw Error(JSON.stringify(actual.diagnostics));
        for (let i = 0; i < 18; i++) {
          const colors = actual.fixtures[i].result.colors;
          if (colors.length !== 360) throw Error('Missing pixel colors');
          colors.forEach((color, j) => color.forEach((v, k) => {
            maxError = Math.max(maxError, Math.abs(v - expected.snapshot.fixtures[i].result.colors[j][k]));
          }));
          count += colors.length;
        }
        if (JSON.stringify(actual.destination_universes) !== JSON.stringify(expected.snapshot.destination_universes)) throw Error('Routed DMX differs');
      }
      // The same build must preserve one long ordered strip and live plane rotation.
      const p = structuredClone(project), strip = p.fixtures[0], source = p.fixtures.at(-1);
      strip.id = 'strip'; strip.output = ''; strip.position = [0,0,0]; strip.rotation = [0,0,0];
      strip.universe = 0; strip.address = 1; strip.model = 'rgb'; strip.dmx_model = null; strip.dimmer = 1;
      strip.pixel_positions = Array.from({length:1120}, (_,i) => [0,i/1119,0]);
      source.output = ''; source.position = [0,0,0];
      p.fixtures = [strip, source]; p.output.channels_per_universe = 510;
      const node = (behavior,properties) => ({id:1,behavior,properties,children:[],drivers:{}});
      const stack = root => [{name:'Regression',root},null,null];
      p.content = {strip:stack(node('Create.Color.Color',{Color:'#72dec2'})),source:[null,null,null]};
      const long = new BrowserEngine(JSON.stringify(p));
      const command = c => long.request('/api/command', JSON.stringify({command:c}));
      command({type:'set_dimmer',fixture:'strip',value:.5});
      const checkpoint = long.checkpoint(); long.restore(checkpoint); command({type:'undo'});
      let snap = JSON.parse(long.advance(0)).snapshot;
      if(snap.diagnostics.length || snap.fixtures[0].result.colors.length !== 1120 || Object.keys(snap.universes).length !== 7) throw Error('Long strip/restore failed');
      for(let i=0;i<1120;i++) {
        const slot=i*3, actual=snap.universes[Math.floor(slot/510)].slice(slot%510,slot%510+3);
        if(JSON.stringify(actual)!=='[114,222,194]') throw Error('Long strip DMX truncation');
      }
      p.content.strip=stack(node('Create.Color.Pixel.Distance.Plane',{Fixture:'source',Radius:2,Axis:2}));
      p.content.source=stack(node('Create.Rotation.XYZ',{X:.25}));
      const plane=new BrowserEngine(JSON.stringify(p)); snap=JSON.parse(plane.advance(0)).snapshot;
      if(snap.diagnostics.length) throw Error(JSON.stringify(snap.diagnostics));
      snap.fixtures[0].result.colors.forEach((color,i)=>{
        if(Math.abs(color[0]-(1-i/1119/2))>1e-12) throw Error('Live plane rotation mismatch');
      });
      plane.request('/api/command',JSON.stringify({command:{type:'set_property',fixture:'source',layer:0,node:1,key:'X',value:0}}));
      if(!JSON.parse(plane.advance(0)).snapshot.fixtures[0].result.colors.every(c=>c[0]===1)) throw Error('Plane failed to follow changed rotation');
      return { frames: frames.length, pixel_samples: count, max_error: maxError, output_disabled: !project.output.enabled, long_strip_pixels:1120, long_strip_universes:7, live_plane_rotation:true, history_restore:true };
    }, reference);
    assert(result.max_error < 1e-12);
    assert.equal(result.pixel_samples, 19440);
    assert(result.output_disabled);
    fs.writeFileSync('target/light-receiver-browser.json', JSON.stringify(result, null, 2));
    console.log(result);
  } finally { await browser.close(); server.close(); }
})().catch(error => { console.error(error); server.close(); process.exitCode = 1; });
