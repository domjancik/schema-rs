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

async function testStudio(page, base) {
  await page.goto(base + "/play?view=studio");
  await page.waitForFunction(() => window.SchemaEngine?.kind === "browser" && document.querySelector("#world .block"));
  await page.evaluate(async () => {
    const data = await SchemaEngine.request("/api/state");
    const catalog = await SchemaEngine.request("/api/catalog");
    if (catalog.filter(row => row.key.startsWith("Create.Color.Pixel.WLED")).length !== 1) {
      throw Error("WLED blocks are missing from the actual WASM catalog");
    }
    await SchemaEngine.request("/api/import", {
      fixture: "fixture-1", layer: 0, expected_revision: data.snapshot.revision,
      yaml: "name: Studio chase\nstack:\n  Create.Color.Pixel.WLED: {Effect: Chase, Color: '#ff0000', Speed: 0.0}\n",
    });
    await refresh(true);
  });
  await page.locator('#world .block[data-node="1"]').click();
  await page.getByRole("heading", { name: "WLED", exact: true }).waitFor();
  const search = page.getByRole("searchbox", { name: "Search WLED effects" });
  await search.fill("Color cycle");
  await page.getByLabel("WLED effect", {exact: true}).selectOption("Colorloop");
  await page.getByRole("button", {name:"Apply effect",exact:true}).click();
  await page.waitForFunction(async () => {
    const data = await SchemaEngine.request("/api/state");
    return data.project.content["fixture-1"][0].root.properties.Effect === "Colorloop";
  });
  assert.equal(await page.getByRole("spinbutton", {name:"Width",exact:true}).count(),0);
  await search.fill("Chase");
  await page.getByLabel("WLED effect", {exact: true}).selectOption("Chase");
  await page.getByRole("button", {name:"Apply effect",exact:true}).click();
  await page.waitForFunction(async () => {
    const data = await SchemaEngine.request("/api/state");
    const root = data.project.content["fixture-1"][0].root;
    return root.properties.Effect === "Chase" && root.properties.Color === "#ff0000";
  });
  const speed = page.getByRole("spinbutton", { name: "Speed", exact: true });
  assert.equal(await speed.getAttribute("min"), "0");
  assert.equal(await speed.getAttribute("max"), "1");
  assert.equal(await page.getByLabel("Background", { exact: true }).getAttribute("type"), "color");
  await page.getByRole("radio", { name: "Rainbow", exact: true }).click();
  await page.waitForFunction(async () => {
    const data = await SchemaEngine.request("/api/state");
    return data.project.content["fixture-1"][0].root.properties.Palette === 1;
  });
  await speed.fill("0.75");
  await speed.press("Enter");
  await page.waitForFunction(async () => {
    const data = await SchemaEngine.request("/api/state");
    return data.project.content["fixture-1"][0].root.properties.Speed === 0.75;
  });
  const preview = await page.evaluate(() => SchemaEngine.request("/api/state"));
  assert.equal(preview.project.output.enabled, false);
  assert.equal(preview.snapshot.diagnostics.length, 0);
  assert(preview.snapshot.fixtures[0].result.colors.length > 0);
}

async function testWorker(page) {
  await page.evaluate(async () => {
    const { SchemaPlayer } = await import("/schema-player.mjs");
    const player = await SchemaPlayer.create({ autoTick: false, persist: false });
    const check = (value, message) => { if (!value) throw Error(message); };
    let revision = 0;
    async function command(edit) {
      revision = (await player.command(edit, revision)).revision;
    }
    const importScene = async (fixture, yaml) => {
      const result = await player.request("/api/import", { fixture, layer: 0, yaml, expected_revision: revision });
      revision = result.revision;
    };
    const twinkle = "name: Counted sparks\nstack:\n  Create.Color.Pixel.WLED: {Effect: Twinkle, Speed: 0.5, Intensity: 0.75, Seed: 184}\n";
    try {
      const state = await player.request("/api/state");
      const project = structuredClone(state.project);
      project.fixtures = project.fixtures.slice(0, 2);
      project.fixtures.forEach((fixture, i) => {
        fixture.address = 1 + 3 * i;
        fixture.pixel_positions = Array.from({ length: [1, 13][i] }, () => fixture.position);
      });
      project.content = Object.fromEntries(project.fixtures.map(fixture => [fixture.id, [null, null, null]]));
      await command({ type: "replace_project", project });
      for (const fixture of project.fixtures) await importScene(fixture.id, twinkle);
      await player.advance(0);
      const first = (await player.advance(0.25)).snapshot;
      check(!first.diagnostics.length, "WASM rejected a valid WLED stack");
      check(first.fixtures[0].result.colors.length === 1 && first.fixtures[1].result.colors.length === 13, "Wrong WASM pixel counts");
      await command({ type: "pause", paused: true });
      const checkpoint = await player.checkpointText();
      check(JSON.parse(checkpoint).undo.length > 0, "WLED authoring history missing");
      await player.restore(checkpoint);
      const paused = (await player.advance(0.25)).snapshot;
      check(JSON.stringify(paused.universes) === JSON.stringify(first.universes), "Paused checkpoint changed output");
      await command({ type: "pause", paused: false });
      const next = (await player.advance(0.125)).snapshot;
      check(JSON.stringify(next.universes) !== JSON.stringify(first.universes), "WLED phase did not advance");
      const before = await player.checkpointText();
      let rejected = false;
      try {
        await command({ type: "set_property", fixture: project.fixtures[0].id, layer: 0, node: 1, key: "Intensity", value: 1.1 });
      } catch (error) {
        rejected = error.message.includes("Intensity");
      }
      check(rejected && await player.checkpointText() === before, "Invalid edit changed the WLED session");

      const matrixProject = structuredClone((await player.request("/api/state")).project);
      matrixProject.fixtures = matrixProject.fixtures.slice(0, 1);
      const panel = matrixProject.fixtures[0];
      panel.pixel_positions = Array.from({length: 6}, () => panel.position);
      matrixProject.content = {[panel.id]: [null, null, null]};
      await command({ type: "replace_project", project: matrixProject });
      const matrix = "name: Panel wiring\nstack:\n  Modify.Color.Pixel.MatrixOrder:\n    Columns: 3\n    Layout: Serpentine rows\n    in:\n      - Script.Pixel:\n          Code: '[(pixel+1)/255,0,0]'\n";
      await importScene(panel.id, matrix);
      const wired = await player.advance(0);
      const red = wired.snapshot.universes[panel.universe].slice(0, 18).filter((_, index) => index % 3 === 0);
      check(JSON.stringify(red) === "[1,2,3,6,5,4]", "Matrix row order changed in WASM");
      const panelResult = await player.request("/api/import", {
        fixture: panel.id, layer: 0, expected_revision: revision,
        yaml: "name: Plasma panel\nstack:\n  Create.Color.Pixel.WLED: {Effect: Plasma Rotozoom, Columns: 3, Speed: 0.0}\n",
      });
      revision = panelResult.revision;
      const plasma = await player.advance(0);
      const colors = plasma.snapshot.fixtures[0].result.colors;
      check(colors.length === 6 && JSON.stringify(colors[0]) !== JSON.stringify(colors[3]),
        "Native matrix did not distinguish two rows");
      const meter = await player.request("/api/import", {
        fixture: panel.id, layer: 0, expected_revision: revision,
        yaml: "name: Audio meter\nstack:\n  Create.Color.Pixel.WLED: {Effect: Gravimeter, Audio slot: 1}\n",
      });
      revision = meter.revision;
      const silent = await player.advance(0);
      await player.input({type:"audio", slot:1, audio:{level:0.85}});
      const audioFrame = await player.advance(0.05);
      check(JSON.stringify(silent.snapshot.universes) !== JSON.stringify(audioFrame.snapshot.universes),
        "Native meter did not respond to audio input");
      await importScene(panel.id, "name: Copy panel\nstack:\n  Create.Color.Pixel.WLED:\n    Effect: Copy Segment\n    Source Columns: 2\n    Columns: 3\n    Transpose: true\n    in:\n      - Script.Pixel: {Code: '[(pixel+1)/255,0,0]'}\n");
      const copied = (await player.advance(0)).snapshot;
      check(!copied.diagnostics.length, copied.diagnostics.join("; "));
      const copyRed = copied.universes[panel.universe].slice(0, 18).filter((_, index) => index % 3 === 0);
      check(JSON.stringify(copyRed) === "[1,3,5,2,4,6]", "WASM Copy Segment did not transpose the child");

      await importScene(panel.id, "name: GIF strip\nstack:\n  Create.Color.Pixel.WLED: {Effect: Image, Image: demo.gif}\n");
      const bundle = JSON.parse(await player.request("/api/projects/bundle/raw"));
      bundle.resources ??= {};
      bundle.resources["demo.gif"] = [
        71, 73, 70, 56, 57, 97, 2, 0, 1, 0, 128, 0, 0, 255, 0, 0, 0, 0, 255,
        33, 249, 4, 4, 10, 0, 0, 0, 44, 0, 0, 0, 0, 2, 0, 1, 0, 0, 2, 2, 68, 10, 0,
        33, 249, 4, 4, 10, 0, 0, 0, 44, 0, 0, 0, 0, 2, 0, 1, 0, 0, 2, 2, 12, 10, 0, 59,
      ];
      revision = (await player.request("/api/projects/bundle", {bundle, expected_revision: revision})).revision;
      await player.advance(0);
      const gif = (await player.advance(0.125)).snapshot;
      check(!gif.diagnostics.length, gif.diagnostics.join("; "));
      const gifPixels = gif.universes[panel.universe].slice(0, 18);
      check(JSON.stringify(gifPixels) === "[0,0,255,0,0,255,0,0,255,255,0,0,255,0,0,255,0,0]",
        "WASM Image did not advance the bundled GIF");
      await player.restore(await player.checkpointText());
      const gifNext = (await player.advance(0.125)).snapshot;
      check(gifNext.universes[panel.universe][0] === 255, "Restored GIF did not loop");

      await importScene(panel.id, "name: Continuous oscillator\nstack:\n  Create.Value.LFO: {Period: 1, Type: Sawtooth, Clock mode: Continuous}\n");
      await player.advance(0);
      await player.advance(0.25);
      await command({type:"set_property", fixture:panel.id, layer:0, node:1, key:"Period", value:2});
      const continuous = (await player.advance(0)).snapshot.fixtures[0].result.value;
      check(continuous === 0.25, "Period edit jumped continuous oscillator phase");
      const oscillatorCheckpoint = await player.checkpointText();
      await player.restore(oscillatorCheckpoint);
      const progressing = (await player.advance(0.25)).snapshot.fixtures[0].result.value;
      check(progressing === 0.375, "Restored oscillator changed rate or phase");
      await command({type:"set_property", fixture:panel.id, layer:0, node:1, key:"Clock mode", value:0});
      const tick = (await player.advance(0)).snapshot;
      const locked = tick.fixtures[0].result.value;
      check(Math.abs(locked - (tick.time / 2) % 1) < 1e-12, "Clock-locked oscillator did not follow engine time");
    } finally {
      player.dispose();
    }
  });
}

async function testExternalStudio(page) {
  const manifest = JSON.parse(fs.readFileSync(process.env.SCHEMA_TEST_WLED_MANIFEST, "utf8"));
  await page.evaluate(async manifest => {
    const state = await SchemaEngine.request("/api/state");
    const bundle = JSON.parse(await SchemaEngine.request("/api/projects/bundle/raw"));
    bundle.plugins = {generation:1, packages:{wled:{folder:"wled",enabled:true,manifest}}};
    const revision = (await SchemaEngine.request("/api/projects/bundle", {
      bundle, expected_revision:state.snapshot.revision,
    })).revision;
    await SchemaEngine.request("/api/import", {
      fixture:"fixture-1",layer:0,expected_revision:revision,
      yaml:"name: Studio plugin\nstack:\n  Plugin.wled.WLED: {Effect: Solid}\n",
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
  await page.evaluate(async ({sha256, manifest}) => {
    const { SchemaPlayer } = await import("/schema-player.mjs");
    const options = {autoTick:false, persist:false};
    const extension = {id:"wled", url:"/wled-development.wasm", sha256};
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
        yaml:"name: Browser external WLED\nstack:\n  Modify.Color.Dim:\n    Value: 0.5\n    in:\n      - Plugin.wled.WLED:\n          Effect: Blink\n          Speed: 0.9803921568627451\n          Color: '#ff0000'\n          Background: '#0000ff'\n          Intensity:\n            Create.Value.Constant: {Value: 0.0}\n",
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
      const entry = catalog.find(info => info.key==="Plugin.wled.WLED");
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
      - Plugin.wled.WLED:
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
          yaml:'name: WLED particle spray\nstack:\n  Modify.Color.Dim:\n    Value: 0.5\n    in:\n      - Plugin.wled.WLED:\n          Effect: PS Spray 1D\n          Speed: 0.64\n          Intensity:\n            Create.Value.Constant: {Value: 1.0}\n          Custom 1: 0.48\n          Custom 2: 0.72\n          Custom 3: 0.55\n          Option 2: true\n          Seed: 19\n',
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
      if (manifest.components[0].effect_modes.Image) {
        const current = await player.request("/api/state");
        const bundle = JSON.parse(await player.request("/api/projects/bundle/raw"));
        bundle.project.fixtures[0].pixel_positions = Array.from({length:6}, () => fixture.position);
        bundle.project.content[fixture.id] = [null, null, null];
        bundle.project.output.enabled = false;
        bundle.resources["test/two-color.gif"] = [
          71,73,70,56,57,97,2,0,1,0,128,0,0,255,0,0,0,0,255,33,249,4,4,10,0,0,0,
          44,0,0,0,0,2,0,1,0,0,2,2,68,10,0,33,249,4,4,10,0,0,0,44,0,0,0,0,2,0,1,0,
          0,2,2,12,10,0,59,
        ];
        const ready = await player.request("/api/projects/bundle",
          {bundle,expected_revision:current.snapshot.revision});
        const edit = await player.request("/api/import", {
          fixture:fixture.id,layer:0,expected_revision:ready.revision,
          yaml:"name: Browser GIF input\nstack:\n  Plugin.wled.WLED:\n    Effect: Image\n    Resource: test/two-color.gif\n    Speed: 0.5\n    Intensity: 0.0\n",
        });
        const image = await player.advance(0);
        check(!image.snapshot.diagnostics.length, image.snapshot.diagnostics.join("; "));
        check(pixel(image)==="255,0,0", "GIF resource did not render its first frame");
        const saved = await player.checkpointText();
        const later = await player.advance(.125);
        check(pixel(later)==="0,0,255", "GIF resource did not advance with the engine clock");
        await player.restore(saved);
        check(pixel(await player.advance(.125))===pixel(later), "GIF resource did not resume from its checkpoint");
        const copied = await player.request("/api/import", {
          fixture:fixture.id,layer:0,expected_revision:(await player.request("/api/state")).snapshot.revision,
          yaml:"name: Browser copy input\nstack:\n  Plugin.wled.WLED:\n    Effect: Copy Segment\n    Columns: 3\n    Source Columns: 2\n    Option 1: true\n    in:\n      - Script.Pixel: {Code: '[(pixel+1)/16,0,0]'}\n",
        });
        const copy = await player.advance(0);
        check(copied.revision > edit.revision && !copy.snapshot.diagnostics.length, copy.snapshot.diagnostics.join("; "));
        check(JSON.stringify(copy.snapshot.fixtures[0].result.colors.map(pixel=>Math.round(pixel[0]*255)))
          ===JSON.stringify([1,3,5,2,4,6].map(i=>Math.round(i*255/16))), "Copy Segment did not transpose the incoming pixel bank");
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
  Plugin.wled.WLED:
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
    } finally {
      player.dispose();
      without.dispose();
    }
  },{sha256,manifest});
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
    if (pluginArtifact) {
      const sha256 = createHash("sha256").update(fs.readFileSync(pluginArtifact)).digest("hex");
      await page.addInitScript(sha256 => {
        window.SchemaPixelExtensions = [{id:"wled",url:"/wled-development.wasm",sha256}];
      },sha256);
    }
    await testStudio(page, "http://127.0.0.1:" + server.address().port);
    await testWorker(page);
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
