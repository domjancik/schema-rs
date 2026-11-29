"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const { createHash } = require("node:crypto");
const http = require("node:http");
const path = require("node:path");
const { chromium } = require(process.env.PLAYWRIGHT_MODULE);

const root = path.resolve(process.env.SCHEMA_BROWSER_SITE || "target/browser-site");
const contentTypes = {
  ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript",
  ".json": "application/json", ".wasm": "application/wasm", ".css": "text/css",
  ".svg": "image/svg+xml",
};
assert(fs.existsSync(path.join(root, "wasm/schema_web_bg.wasm")), "Build the browser host first");
const pluginArtifact = process.env.SCHEMA_WLED_PLUGIN_WASM;
const publicOrigin = process.env.SCHEMA_WLED_PUBLIC_ORIGIN;
const extensionUrl = publicOrigin ? "/plugins/wled/wled-effect.wasm" : "/wled-development.wasm";
const server = http.createServer((request, response) => {
  const url = new URL(request.url, "http://localhost");
  if (pluginArtifact && url.pathname === "/wled-development.wasm") {
    response.setHeader("Content-Type", "application/wasm");
    fs.createReadStream(pluginArtifact).pipe(response);
    return;
  }
  const route = url.pathname === "/play" ? "/studio.html" : url.pathname;
  const file = path.resolve(root, "." + route);
  if (!file.startsWith(root + path.sep) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
    response.writeHead(404).end();
    return;
  }
  response.setHeader("Content-Type", contentTypes[path.extname(file)] || "application/octet-stream");
  fs.createReadStream(file).pipe(response);
});

async function testStudioWithoutPlugin(page, base) {
  await page.goto(base + (publicOrigin ? "/app?view=studio" : "/play?view=studio"));
  await page.waitForFunction(() => window.SchemaEngine?.kind === "browser" && document.querySelector("#world .block"));
  const catalog = await page.evaluate(() => SchemaEngine.request("/api/catalog"));
  const blocks = catalog.filter(row => row.key === "Create.Color.Pixel.WLED");
  if (process.env.SCHEMA_TEST_WLED_HOST_CATALOG) {
    assert.equal(blocks.length, 1, "Hosted package should supply exactly one WLED block");
    assert.equal(blocks[0].wled_modes.length, Number(process.env.SCHEMA_TEST_WLED_HOST_CATALOG));
  } else {
    assert.equal(blocks.length, 0);
  }
  assert.equal(catalog.filter(row => row.key === "Plugin.wled.WLED").length, 0);
}

async function testExternalStudio(page) {
  const manifest = JSON.parse(fs.readFileSync(process.env.SCHEMA_TEST_WLED_MANIFEST, "utf8"));
  await page.evaluate(async manifest => {
    const state = await SchemaEngine.request("/api/state");
    let revision = state.snapshot.revision;
    const catalog = await SchemaEngine.request("/api/catalog");
    if (!catalog.some(block => block.key === "Create.Color.Pixel.WLED")) {
      const bundle = JSON.parse(await SchemaEngine.request("/api/projects/bundle/raw"));
      bundle.plugins = {generation:1, packages:{wled:{folder:"wled",enabled:true,manifest}}};
      revision = (await SchemaEngine.request("/api/projects/bundle", {
        bundle, expected_revision:revision,
      })).revision;
    }
    await SchemaEngine.request("/api/import", {
      fixture:"fixture-1",layer:0,expected_revision:revision,
      yaml:"name: Studio plugin\nstack:\n  Create.Color.Pixel.WLED: {Effect: Solid}\n",
    });
    await refresh(true);
  },manifest);
  await page.locator('#world .block[data-node="1"]').click();
  const inspector = page.locator("#inspector");
  await inspector.getByText("Plugin effect", {exact:true}).waitFor();
  const select = inspector.getByLabel("WLED effect", {exact:true});
  const search = inspector.getByRole("searchbox", {name:"Search WLED effects"});
  await search.fill("Noise");
  await select.selectOption("Noise 1");
  await inspector.getByRole("button", {name:"Apply effect",exact:true}).click();
  await page.waitForFunction(async () =>
    (await SchemaEngine.request("/api/state")).project.content["fixture-1"][0].root.properties.Effect === "Noise 1");
  assert.equal(await inspector.getByRole("spinbutton",{name:"Speed",exact:true}).getAttribute("max"),"1");
  await search.fill("Solid");
  await select.selectOption("Solid");
  await inspector.getByRole("button", {name:"Apply effect",exact:true}).click();
  await page.waitForFunction(async () => {
    const data = await SchemaEngine.request("/api/state");
    return data.project.content["fixture-1"][0].root.properties.Effect === "Solid"
      && data.snapshot.diagnostics.length === 0;
  });
  assert.equal(await inspector.getByRole("spinbutton",{name:"Speed",exact:true}).count(),0);
  if (manifest.components[0].effect_modes["Fire 2012"]) {
    await search.fill("Fire");
    const fire = select.getByRole("option", {name:"Fire 2012", exact:true});
    assert.equal(await fire.evaluate(option => option.parentElement.label), "Fire");
    await select.selectOption("Fire 2012");
    await inspector.getByRole("button", {name:"Apply effect",exact:true}).click();
    await inspector.getByRole("spinbutton", {name:"Cooling",exact:true}).waitFor();
    await inspector.getByRole("spinbutton", {name:"Spark rate",exact:true}).waitFor();
    assert.equal(await inspector.getByRole("spinbutton", {name:"Columns",exact:true}).getAttribute("min"),"0");
  }
  if (manifest.components[0].effect_modes["PS Spray 1D"]) {
    await search.fill("Spray");
    const spray = select.getByRole("option", {name:"PS Spray 1D", exact:true});
    assert.equal(await spray.evaluate(option => option.parentElement.label), "Particles");
    await select.selectOption("PS Spray 1D");
    await inspector.getByRole("button", {name:"Apply effect",exact:true}).click();
    await inspector.getByRole("spinbutton", {name:"Position",exact:true}).waitFor();
    await inspector.getByRole("spinbutton", {name:"Gravity(+/-)",exact:true}).waitFor();
    assert.equal(await inspector.getByRole("spinbutton", {name:"Columns",exact:true}).count(),0);
  }
}

async function testExternalPixelPlugin(page) {
  const sha256 = createHash("sha256").update(fs.readFileSync(pluginArtifact)).digest("hex");
  const manifest = JSON.parse(fs.readFileSync(process.env.SCHEMA_TEST_WLED_MANIFEST, "utf8"));
  await page.evaluate(async ({sha256, manifest, extensionUrl}) => {
    const { SchemaPlayer } = await import("/schema-player.mjs");
    const options = {autoTick:false, persist:false};
    const extension = {id:"wled", url:extensionUrl, sha256};
    const player = await SchemaPlayer.create({...options, pixelExtensions:[extension]});
    const without = await SchemaPlayer.create(options);
    const check = (condition, message) => { if (!condition) throw Error(message); };
    try {
      const data = await player.request("/api/state");
      const fixture = data.project.fixtures[0];
      const bundle = JSON.parse(await player.request("/api/projects/bundle/raw"));
      bundle.project.fixtures = [fixture];
      bundle.project.content = {[fixture.id]: [null, null, null]};
      bundle.plugins = {generation:1, packages:{
        wled:{folder:"wled", enabled:true, manifest}
      }};
      const ready = await player.request("/api/projects/bundle", {bundle,expected_revision:data.snapshot.revision});
      await player.request("/api/import", {
        fixture:fixture.id, layer:0, expected_revision:ready.revision,
        yaml:"name: Browser external WLED\nstack:\n  Modify.Color.Dim:\n    Value: 0.5\n    in:\n      - Create.Color.Pixel.WLED:\n          Effect: Blink\n          Speed: 0.9803921568627451\n          Color: '#ff0000'\n          Background: '#0000ff'\n          Intensity:\n            Create.Value.Constant: {Value: 0.0}\n",
      });
      const pixel = frame => frame.snapshot.universes[fixture.universe].slice(0,3).join(",");
      const a = await player.advance(0);
      check(a.snapshot.diagnostics.length===0, a.snapshot.diagnostics.join("; "));
      check(pixel(a)==="128,0,0", "External WASM color did not compose through Dim");
      const b = await player.advance(0.046);
      check(pixel(b)==="0,0,128", "External WASM plugin did not advance");
      const checkpoint = await player.checkpointText();
      await player.restore(checkpoint);
      const restored = await player.advance(0.115);
      check(pixel(restored)==="128,0,0", "External WASM plugin did not restore");
      await without.restore(checkpoint);
      const missing = await without.advance(0.023);
      check(pixel(missing)==="0,0,0" && missing.snapshot.diagnostics.some(message=>message.includes("runtime unavailable")),
        "Missing extension should preserve the project and report dark output");
      const catalog = await player.request("/api/catalog");
      const entry = catalog.find(info => info.key==="Create.Color.Pixel.WLED");
      check(entry.wled_modes.length>=14, "Missing generated effect profiles");
      const snapshot = (await player.request("/api/state")).snapshot;
      await player.command({type:"set_wled_effect", fixture:fixture.id, layer:0, node:2, effect:"Solid"}, snapshot.revision);
      const profile = (await player.request("/api/state")).project.content[fixture.id][0].root.children[0];
      check(!("Intensity" in profile.properties) && profile.effect_presets.Blink.drivers.Intensity,
        "Effect switch leaked or lost a typed driven control");
      if (manifest.components[0].effect_modes["Fire 2012"]) {
        const current = await player.request("/api/state");
        const project = structuredClone(current.project);
        project.output.enabled = false;
        project.fixtures[0].pixel_positions = Array.from({length:72}, () => fixture.position);
        project.content[fixture.id] = [null, null, null];
        await player.command({type:"replace_project", project}, current.snapshot.revision);
        const fresh = (await player.request("/api/state")).snapshot;
        await player.request("/api/import", {
          fixture:fixture.id, layer:0, expected_revision:fresh.revision,
          yaml:`name: WLED matrix fire
stack:
  Modify.Color.Dim:
    Value: 0.5
    in:
      - Create.Color.Pixel.WLED:
          Effect: Fire 2012
          Columns: 6
          Speed: 0.27
          Intensity: 0.82
          Custom 2: 0.19
          Custom 3: 0.52
          Seed: 42
`,
        });
        for (let step = 0; step < 24; step++) await player.advance(0.023);
        const fireCheckpoint = await player.checkpointText();
        const fire = (await player.advance(0.023)).snapshot;
        const colors = fire.fixtures[0].result.colors;
        check(!fire.diagnostics.length, fire.diagnostics.join("; "));
        check(colors.length === 72 && new Set(colors.map(color => color.slice(0,3).join(","))).size > 2,
          "Fire should retain distinct heat across its separate matrix columns");
        check(colors.every(color => color.slice(0,3).every(channel => channel <= 0.5)),
          "Fire did not compose through Dim");
        await player.restore(fireCheckpoint);
        const again = (await player.advance(0.023)).snapshot;
        check(JSON.stringify(again.universes) === JSON.stringify(fire.universes),
          "Restoring a Schéma checkpoint changed the next Fire frame");
      }
      if (manifest.components[0].effect_modes["PS Spray 1D"]) {
        const current = await player.request("/api/state");
        const project = structuredClone(current.project);
        project.output.enabled = false;
        project.fixtures[0].pixel_positions = Array.from({length:63}, () => fixture.position);
        project.content[fixture.id] = [null, null, null];
        await player.command({type:"replace_project", project}, current.snapshot.revision);
        const fresh = (await player.request("/api/state")).snapshot;
        await player.request("/api/import", {
          fixture:fixture.id, layer:0, expected_revision:fresh.revision,
          yaml:'name: WLED particle spray\nstack:\n  Modify.Color.Dim:\n    Value: 0.5\n    in:\n      - Create.Color.Pixel.WLED:\n          Effect: PS Spray 1D\n          Speed: 0.64\n          Intensity:\n            Create.Value.Constant: {Value: 1.0}\n          Custom 1: 0.48\n          Custom 2: 0.72\n          Custom 3: 0.55\n          Option 2: true\n          Seed: 19\n',
        });
        for (let step = 0; step < 32; step++) await player.advance(.023);
        const sprayCheckpoint = await player.checkpointText();
        const frame = (await player.advance(.023)).snapshot;
        const colors = frame.fixtures[0].result.colors;
        check(!frame.diagnostics.length, frame.diagnostics.join("; "));
        check(colors.length === 63 && new Set(colors.map(color => color.slice(0,3).join(","))).size > 3,
          "Particle spray did not populate the imported strip");
        check(colors.every(color => color.slice(0,3).every(channel => channel <= 0.5)),
          "Particle spray did not compose through Dim");
        await player.restore(sprayCheckpoint);
        const repeated = (await player.advance(.023)).snapshot;
        check(JSON.stringify(repeated.universes) === JSON.stringify(frame.universes),
          "Restoring a Schéma checkpoint changed the next particle frame");
      }
      if (manifest.components[0].effect_modes.GEQ) {
        const current = await player.request("/api/state");
        const project = structuredClone(current.project);
        project.output.enabled = false;
        project.fixtures[0].pixel_positions = Array.from({length:72}, () => fixture.position);
        project.content[fixture.id] = [null, null, null];
        await player.command({type:"replace_project", project}, current.snapshot.revision);
        const fresh = (await player.request("/api/state")).snapshot;
        await player.request("/api/import", {
          fixture:fixture.id, layer:0, expected_revision:fresh.revision,
          yaml:`name: WLED spectrum display
stack:
  Create.Color.Pixel.WLED:
    Effect: GEQ
    Columns: 6
    Audio slot: 1
    Color: '#44cc66'
    Color 3: '#ffff00'
`,
        });
        const silent = (await player.advance(0.023)).snapshot;
        await player.input({type:"audio", slot:1, audio:{
          bands:Array.from({length:16}, (_, i) => i/16 + 0.2),
        }});
        const spectrum = (await player.advance(0.046)).snapshot;
        check(!spectrum.diagnostics.length, spectrum.diagnostics.join("; "));
        check(spectrum.fixtures[0].result.colors.length===72, "GEQ returned the wrong matrix size");
        check(JSON.stringify(silent.universes) !== JSON.stringify(spectrum.universes),
          "GEQ did not consume the host's supplied audio bands");
      }
      if (manifest.components[0].effect_modes["Scrolling Text"]) {
        const current = await player.request("/api/state");
        const project = structuredClone(current.project);
        project.output.enabled = false;
        project.fixtures[0].pixel_positions = Array.from({length:252}, () => fixture.position);
        project.content[fixture.id] = [null, null, null];
        await player.command({type:"replace_project", project}, current.snapshot.revision);
        const fresh = (await player.request("/api/state")).snapshot;
        await player.request("/api/import", {
          fixture:fixture.id, layer:0, expected_revision:fresh.revision,
          yaml:[
            "name: WLED text panel", "stack:", "  Create.Color.Pixel.WLED:",
            "    Effect: Scrolling Text", "    Columns: 28", "    Font: C64esque (9 px)",
            "    Text: 'LED'", "    Clock start: '2024-02-29T12:00:00'",
            "    Color: '#00ff00'", "    Background: '#000000'",
          ].join("\n"),
        });
        const hold = await player.checkpointText();
        const frame = (await player.advance(0.046)).snapshot;
        const colors = frame.fixtures[0].result.colors;
        check(!frame.diagnostics.length, frame.diagnostics.join("; "));
        check(colors.length === 252 && colors.some(color => color[1] !== 0)
          && colors.some(color => color[1] === 0), "Scrolling Text did not draw glyphs on the panel");
        await player.restore(hold);
        const repeated = (await player.advance(0.046)).snapshot;
        check(JSON.stringify(repeated.universes) === JSON.stringify(frame.universes),
          "Restoring a Schéma checkpoint changed the text matrix");
      }

      if (manifest.components[0].effect_modes.Puddlepeak) {
        const current = await player.request("/api/state");
        const project = structuredClone(current.project);
        project.output.enabled = false;
        project.fixtures[0].pixel_positions = Array.from({length:53}, () => fixture.position);
        project.content[fixture.id] = [null, null, null];
        await player.command({type:"replace_project", project}, current.snapshot.revision);
        const fresh = (await player.request("/api/state")).snapshot;
        await player.request("/api/import", {
          fixture:fixture.id, layer:0, expected_revision:fresh.revision,
          yaml:`name: WLED selected-bin peaks
stack:
  Create.Color.Pixel.WLED:
    Effect: Puddlepeak
    Custom 1: 0.11764705882352941
    Custom 2: 0.39215686274509803
    Intensity: 1
    Audio slot: 1
    Color: '#44cc66'
    Background: '#000000'
`,
        });
        const sendTone = async hz => {
          const sample_rate = 48000;
          const samples = Array.from({length:1024}, (_, i) => 0.72 * Math.sin(2 * Math.PI * i * hz / sample_rate));
          await player.input({type:"audio", slot:1, audio:{samples,sample_rate}});
          return (await player.advance(0.138)).snapshot;
        };
        const offBin = await sendTone(3000);
        const selectedBin = await sendTone(1292);
        check(!selectedBin.diagnostics.length, selectedBin.diagnostics.join("; "));
        check(offBin.fixtures[0].result.colors.every(color => color.slice(0,3).every(channel => channel === 0)),
          "Puddlepeak triggered on audio outside its selected bin");
        check(selectedBin.fixtures[0].result.colors.some(color => color[1] > 0.1),
          "Puddlepeak missed the tone in its selected bin");
      }
    } finally {
      player.dispose();
      without.dispose();
    }
  },{sha256,manifest,extensionUrl});
}

(async () => {
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  const browser = await chromium.launch({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1500, height: 1000 } });
    const errors = [], apiRequests = [];
    page.on("pageerror", error => errors.push(error.message));
    page.on("request", request => {
      if (new URL(request.url()).pathname.startsWith("/api/")) apiRequests.push(request.url());
    });
    if (pluginArtifact && !process.env.SCHEMA_TEST_WLED_HOST_CATALOG) {
      const sha256 = createHash("sha256").update(fs.readFileSync(pluginArtifact)).digest("hex");
      await page.addInitScript(sha256 => {
        window.SchemaPixelExtensions = [{id:"wled",url:"/wled-development.wasm",sha256}];
      },sha256);
    }
    await testStudioWithoutPlugin(page, publicOrigin || "http://127.0.0.1:" + server.address().port);
    if (pluginArtifact) {
      await testExternalPixelPlugin(page);
      await testExternalStudio(page);
    }
    assert.deepEqual(errors, []);
    assert.deepEqual(apiRequests, []);
    console.log("WLED pixel blocks passed in Chrome Studio and the WASM Worker");
  } finally {
    await browser.close();
    await new Promise(resolve => server.close(resolve));
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
  server.close();
});
