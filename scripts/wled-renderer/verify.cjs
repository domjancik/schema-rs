"use strict";
const fs = require("node:fs");

function proof(data) {
  const bytes = Uint8Array.from(atob(data), character => character.charCodeAt(0));
  const compiled = new WebAssembly.Module(bytes);
  if (WebAssembly.Module.imports(compiled).length !== 0) throw Error("Unexpected module imports");
  const newInstance = () => {
    const wasm = new WebAssembly.Instance(compiled).exports;
    wasm._initialize();
    if (wasm.abi_version() !== 1) throw Error("Unsupported renderer ABI");
    return wasm;
  };
  function cstr(wasm, pointer) {
    const memory = new Uint8Array(wasm.memory.buffer);
    const end = memory.indexOf(0, pointer);
    return new TextDecoder().decode(memory.subarray(pointer, end));
  }
  const probe = newInstance();
  const registry = Array.from({ length: probe.effect_count() }, (_, index) => [
    cstr(probe, probe.effect_name_ptr(index)), probe.effect_dimensions(index)
  ]);
  function create(name, width, height, seed) {
    const wasm = newInstance();
    const index = registry.findIndex(([label]) => label === name);
    if (index < 0 || wasm.init(width, height, index, seed) !== 1) {
      throw Error("Cannot initialize " + name);
    }
    wasm.set_colors(0xff8000, 0x000008, 0x0088ff);
    return { wasm, length: width * height };
  }
  function draw({ wasm, length }, time) {
    const pointer = wasm.draw(time);
    if (!pointer) throw Error("No pixel bank at " + time);
    return [...new Uint32Array(wasm.memory.buffer, pointer, length)];
  }
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  if (registry.length !== 223 || registry.filter(([, shape]) => (shape & 1) !== 0).length !== 167) {
    throw Error("Renderer registry no longer matches the pinned catalog");
  }
  const a = create("Fire 2012", 64, 1, 42);
  const b = create("Fire 2012", 64, 1, 43);
  const continuous = create("Fire 2012", 64, 1, 42);
  let differentSeed = false;
  for (let n = 0; n < 90; n++) {
    const now = n * 23;
    const frame = draw(a, now);
    if (!same(frame, draw(continuous, now))) throw Error("Other fixture advanced shared RNG");
    differentSeed = !same(frame, draw(b, now)) || differentSeed;
  }
  if (!differentSeed) throw Error("Changing seed did not change Fire 2012");
  const save = new Uint8Array(a.wasm.memory.buffer).slice();
  const sliders = 64 | (120 << 8) | (128 << 16) | (128 << 24);
  a.wasm.controls(sliders, 16 | (9 << 8));
  continuous.wasm.controls(sliders, 16 | (35 << 8));
  const sequence = Array.from({ length: 60 }, (_, n) => draw(a, (n + 90) * 23));
  const originalPalette = Array.from({ length: 60 }, (_, n) => draw(continuous, (n + 90) * 23));
  if (same(sequence, originalPalette)) throw Error("Palette change did not affect Fire 2012");
  const restored = { wasm: newInstance(), length: a.length };
  const grow = (save.length - restored.wasm.memory.buffer.byteLength) / 65536;
  if (grow > 0) restored.wasm.memory.grow(grow);
  new Uint8Array(restored.wasm.memory.buffer).set(save);
  restored.wasm.controls(sliders, 16 | (9 << 8));
  if (!same(sequence, Array.from({ length: 60 }, (_, n) => draw(restored, (n + 90) * 23)))) {
    throw Error("State diverged after restoring raw guest memory");
  }
  const matrix = create("Scrolling Text", 17, 9, 42);
  new Uint8Array(matrix.wasm.memory.buffer, matrix.wasm.text_ptr(), 5).set([83, 67, 78, 81, 0]);
  matrix.wasm.set_text();
  const panels = Array.from({ length: 90 }, (_, n) => draw(matrix, n * 23));
  if (panels.every(frame => !frame.some(Boolean)) || same(panels[0], panels[89])) {
    throw Error("Scrolling Text did not draw an animated matrix");
  }
  const loud = create("Gravimeter", 64, 1, 42);
  const silent = create("Gravimeter", 64, 1, 42);
  const input = new DataView(loud.wasm.memory.buffer, loud.wasm.audio_input(1));
  input.setFloat32(0, 170, true);
  input.setUint16(4, 170, true);
  silent.wasm.audio_input(1);
  if (Array.from({ length: 90 }, (_, n) => same(draw(loud, n * 23), draw(silent, n * 23))).every(Boolean)) {
    throw Error("Injected analysis did not change the audio renderer");
  }
  return { effects: registry.length, stripEffects: registry.filter(x => x[1] & 1).length,
    matrixEffects: registry.filter(x => x[1] & 2).length, checkpointBytes: save.length,
    independentReplayFrames: 90, restoredFrames: 60, paletteEdit: true, textMatrix: true, audioInput: true };
}

(async () => {
  const payload = fs.readFileSync(process.argv[2]).toString("base64");
  console.log("Node:", await proof(payload));
  const { chromium } = require(process.env.PLAYWRIGHT_MODULE);
  const browser = await chromium.launch({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage();
    console.log("Chrome:", await page.evaluate(proof, payload));
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
