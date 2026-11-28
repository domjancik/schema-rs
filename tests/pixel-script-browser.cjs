"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs"), path = require("node:path"), http = require("node:http");
const { chromium } = require(process.env.PLAYWRIGHT_MODULE);
const root = path.resolve("target/browser-site");
const types = {".html":"text/html", ".js":"text/javascript", ".mjs":"text/javascript", ".wasm":"application/wasm", ".json":"application/json"};
const server = http.createServer((req, res) => {
  const url = new URL(req.url, "http://localhost");
  if (url.pathname === "/test") { res.setHeader("Content-Type", "text/html"); res.end("<!doctype html><title>Pixel script regression</title>"); return; }
  const file = path.resolve(root, "." + url.pathname);
  if (!file.startsWith(root + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) { res.writeHead(404).end(); return; }
  res.setHeader("Content-Type", types[path.extname(file)] || "application/octet-stream");
  fs.createReadStream(file).pipe(res);
});
(async () => {
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  const browser = await chromium.launch({channel:"chrome", headless:true});
  try {
    const page = await browser.newPage();
    const errors = [], apiRequests = [];
    page.on("pageerror", e => errors.push(e.message));
    page.on("request", req => { if (new URL(req.url()).pathname.startsWith("/api/")) apiRequests.push(req.url()); });
    await page.goto(`http://127.0.0.1:${server.address().port}/test`);
    const proof = await page.evaluate(async () => {
      const { SchemaPlayer } = await import("/schema-player.mjs");
      const player = await SchemaPlayer.create({autoTick:false, persist:false});
      const check = (value, message) => { if (!value) throw Error(message); };
      let revision = 0;
      const command = async command => { const result = await player.command(command, revision); revision = result.revision; };
      const lengths = [1, 7, 13, 37];
      const gradient = "[u, If(pixel == 1.0, 1.0, 0.0), 0.0]";
      const setup = async (code, sizes = lengths) => {
        const project = structuredClone((await player.request("/api/state")).project);
        project.fixtures = project.fixtures.slice(0, 4); project.content = {}; project.output.enabled = false;
        let address = 1;
        project.fixtures.forEach((fixture, index) => {
          fixture.position = [-3 + 2 * index, 0, 0]; fixture.universe = 0; fixture.address = address; address += sizes[index] * 3;
          fixture.pixel_positions = Array.from({length:sizes[index]}, (_, i) => [1000 + i, 20, 30]);
          project.content[fixture.id] = [{name:"Native pixels", root:{id:1, behavior:"Script.Pixel", properties:{Code:code, Color:"#ffffff"}, children:[], drivers:{}}}, null, null];
        });
        await command({type:"replace_project", project});
      };
      try {
        check((await player.request("/api/catalog")).some(item => item.key === "Script.Pixel"), "Pixel script missing from browser catalog");
        await setup(gradient);
        let state = await player.advance(0);
        const compareGradient = state => {
          check(!state.project.output.enabled && !state.snapshot.diagnostics.length, "Output enabled or gradient diagnosed");
          state.snapshot.fixtures.forEach((fixture, index) => {
            const colors = fixture.result.colors;
            check(colors.length === lengths[index], "Pixel count changed");
            colors.forEach((rgba, pixel) => {
              const expected = [pixel / Math.max(1, lengths[index] - 1), pixel === 1 ? 1 : 0, 0, 1];
              check(rgba.every((v, c) => Math.abs(v - expected[c]) < 1e-12), "Gradient or single-pixel u differs");
              for (let channel = 0; channel < 3; channel++) check(state.snapshot.universes[0][fixture.fixture.address - 1 + pixel * 3 + channel] === Math.round(expected[channel] * 255), "Encoded RGB differs");
            });
          });
        };
        compareGradient(state);
        const firstId = state.project.fixtures[0].id;
        const exported = await player.request(`/api/export/${firstId}/0`);
        const yaml = typeof exported === "string" ? exported : exported.yaml;
        check(yaml.split("Script.Pixel:").length === 2 && !yaml.includes("Pixel.Segment"), "ScenicScript expanded the native block");
        const imported = await player.request("/api/import", {fixture:firstId, layer:0, yaml, expected_revision:revision}); revision = imported.revision;
        compareGradient(await player.advance(0));
        const checkpoint = await player.checkpointText();
        check(JSON.parse(checkpoint).undo.length > 0, "History absent from session");
        await command({type:"undo"}); await command({type:"redo"});
        await player.restore(checkpoint); revision = (await player.request("/api/state")).snapshot.revision;
        compareGradient(await player.advance(0));
        const before = await player.checkpointText();
        let rejected = false;
        try { await command({type:"set_property", fixture:firstId, layer:0, node:1, key:"Code", value:"let ="}); } catch { rejected = true; }
        check(rejected && await player.checkpointText() === before, "Malformed edit changed state or history");
        const band = "Max(0.0,1.0-4.0*Abs(If(t%8.0<4.0,u,(3.0-x)/6.0)-t%4.0/4.0))";
        const mix = "(0.5-0.5*Cos(1.5707963268*t))";
        await setup(`[${band}*(1.0-${mix}),0.647059*${band}*(1.0-${mix}),${band}*${mix}]`, [7,13,24,36]);
        for (let step = 0; step < 161; step++) {
          state = await player.advance(.05); const t = state.snapshot.time;
          check(!state.snapshot.diagnostics.length, "Sweep diagnosed");
          const blue = .5 - .5 * Math.cos(1.5707963268 * t);
          state.snapshot.fixtures.forEach(fixture => fixture.result.colors.forEach((rgba, pixel, pixels) => {
            const position = t % 8 < 4 ? pixel / (pixels.length - 1) : (3 - fixture.fixture.position[0]) / 6;
            const power = Math.max(0, 1 - 4 * Math.abs(position - t % 4 / 4));
            const expected = [power * (1-blue), .647059 * power * (1-blue), power * blue, 1];
            check(rgba.every((v,c) => Math.abs(v-expected[c]) < 1e-10), `Sweep mismatch at ${t}/${pixel}`);
          }));
        }
        for (const code of ["[u,1.0]", "[u,false,1.0]", "while true {}", "Sqrt(-1.0)", "if pixel==2.0 {[1.0,0.0]} else {[1.0,0.0,0.0]}"]) {
          await setup("[0.0,1.0,0.0]", [7,13,24,36]);
          await command({type:"set_property", fixture:firstId, layer:0, node:1, key:"Code", value:code});
          state = await player.advance(.05);
          check(state.snapshot.diagnostics.some(message => message.includes("pixel script failed")), "Invalid script did not diagnose");
          check(state.snapshot.universes[0].slice(0,21).every(value => value === 0), "Failed fixture partially lit");
          check(JSON.stringify(state.snapshot.universes[0].slice(21,24)) === "[0,255,0]", "Neighbor stopped after script failure");
        }
        await setup("2");
        await command({type:"set_property", fixture:firstId, layer:0, node:1, key:"Color", value:"#ff8000"});
        state = await player.advance(0);
        check(JSON.stringify(state.snapshot.universes[0].slice(0,3)) === "[255,128,0]", "Scalar brightness/Color conversion differs");
        return {sweepFrames:161, invalidPrograms:5, singlePixel:true, scenicRoundtrip:true, sessionHistory:true};
      } finally { player.dispose(); }
    });
    assert.deepEqual(errors, []); assert.deepEqual(apiRequests, []);
    console.log("Script.Pixel browser/WASM worker passed", proof);
  } finally { await browser.close(); await new Promise(resolve => server.close(resolve)); }
})().catch(error => { console.error(error); process.exitCode = 1; server.close(); });
