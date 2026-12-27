// Disposable projection check. No browser, hardware, network or scene tick.
const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const engine = path.resolve(__dirname, "../..");
const fixture = process.argv[2] || path.join(engine, "examples/instruments/breathing-speed.json");
const input = fs.readFileSync(fixture);
assert.equal(JSON.parse(input).output.enabled, false);
const target = path.join(engine, "target");
fs.mkdirSync(target, { recursive: true });
const cwd = fs.mkdtempSync(path.join(target, "surface-wasm-"));
const name = "surface_capture_" + path.basename(cwd).slice(-6).toLowerCase();
fs.mkdirSync(path.join(cwd, "src"));
fs.copyFileSync(path.join(__dirname, "capture.rs"), path.join(cwd, "src/lib.rs"));
fs.copyFileSync(path.join(engine, "Cargo.lock"), path.join(cwd, "Cargo.lock"));
fs.writeFileSync(path.join(cwd, "breathing.json"), input);
fs.writeFileSync(path.join(cwd, "Cargo.toml"), `
[package]
name = "${name}"
version = "0.0.0"
edition = "2021"
[workspace]
[lib]
crate-type = ["cdylib"]
[dependencies]
schema-rs = { path = "../..", default-features = false, features = ["browser"] }
serde_json = "1"
`);
const arch = "wasm32-unknown-unknown";
execFileSync("cargo", ["build", "--offline", "--target", arch], {
  cwd, stdio: "inherit",
  env: { ...process.env, CARGO_TARGET_DIR: target, CARGO_BUILD_JOBS: "1",
    CARGO_INCREMENTAL: "0", CARGO_PROFILE_DEV_DEBUG: "0" },
});
const wasm = new WebAssembly.Module(fs.readFileSync(path.join(target, arch, "debug", name + ".wasm")));
const imports = {};
for (const entry of WebAssembly.Module.imports(wasm)) {
  (imports[entry.module] ??= {})[entry.name] = () => {
    throw Error("Unexpected browser dependency " + entry.name);
  };
}
const client = new WebAssembly.Instance(wasm, imports);
for (const [w, h] of [[1280, 720], [320, 480]]) {
  const sliderWidth = client.exports.capture(w, h);
  assert.equal(sliderWidth, w / 2);
  console.log({ w, h, sliderWidth });
}
