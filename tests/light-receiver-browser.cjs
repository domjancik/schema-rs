// Generate reference with SCHEMA_LIGHT_REFERENCE=target/light-receiver-reference.json
// cargo test --test light_receiver_rings. SCHEMA_LIGHT_PROJECT optionally supplies Kfir.
const assert = require('node:assert/strict');
const fs = require('node:fs'), path = require('node:path'), http = require('node:http');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE);
const root = path.resolve('target/light-receiver-wasm');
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
      return { frames: frames.length, pixel_samples: count, max_error: maxError, output_disabled: !project.output.enabled };
    }, reference);
    assert(result.max_error < 1e-12);
    assert.equal(result.pixel_samples, 19440);
    assert(result.output_disabled);
    fs.writeFileSync('target/light-receiver-browser.json', JSON.stringify(result, null, 2));
    console.log(result);
  } finally { await browser.close(); server.close(); }
})().catch(error => { console.error(error); server.close(); process.exitCode = 1; });
