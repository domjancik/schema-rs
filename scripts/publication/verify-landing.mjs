import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const site = resolve(process.argv[2] ?? ".");
const read = (name) => readFileSync(resolve(site, name));
const files = JSON.parse(readFileSync(new URL("./landing-files.json", import.meta.url)));
const failures = [];
if (!read("verify-landing.mjs").equals(readFileSync(new URL(import.meta.url)))) {
  failures.push("Staged verifier differs from release tooling");
}

if (JSON.parse(read("vercel.json")).buildCommand !== "node verify-landing.mjs") {
  failures.push("vercel.json must run node verify-landing.mjs");
}
for (const [name, expected] of Object.entries(files)) {
  try {
    const hash = createHash("sha256").update(read(name)).digest("hex");
    if (hash !== expected) failures.push(name + " (checksum differs)");
  } catch (error) {
    failures.push(name + " (" + error.code + ")");
  }
}
if (failures.length) {
  console.error("Public landing check failed. Restore the approved landing bundle before publishing.");
  console.error(failures.join("\n"));
  process.exitCode = 1;
} else {
  console.log("Verified " + Object.keys(files).length + " public landing and manual files.");
}
import { createServer } from "node:http";
import { mkdtempSync, rmSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { createRequire } from "node:module";
import { execFileSync } from "node:child_process";

// Serve only the pinned landing files. Apply the staged document and worker
// policies, including overlapping rules, so a second restrictive CSP fails.
async function checkHero() {
  const { headers } = JSON.parse(read("vercel.json"));
  const policies = path => headers.filter(rule => new RegExp("^(?:" + rule.source + ")$").test(path))
    .flatMap(rule => rule.headers.filter(h => h.key.toLowerCase() === "content-security-policy").map(h => h.value));
  const workerPolicy = policies("/scene-worker.js");
  if (workerPolicy.length !== 1 || !workerPolicy[0].includes("'wasm-unsafe-eval'"))
    throw Error("Expected one WASM-enabled CSP for /scene-worker.js");
  // Studio owns these two hashes and may update them on every release.
  const studio = JSON.parse(read("browser-build.json")).files;
  const runtime = new Set(["wasm/schema_web.js", "wasm/schema_web_bg.wasm"]);
  for (const name of runtime) {
    if (createHash("sha256").update(read(name)).digest("hex") !== studio[name])
      throw Error("Studio runtime checksum differs: " + name);
  }
  const server = createServer((req, res) => {
    const path = new URL(req.url, "http://localhost").pathname;
    const csp = policies(path);
    if (csp.length) res.setHeader("Content-Security-Policy", csp);
    if (path === "/") {
      res.setHeader("Content-Type", "text/html");
      return res.end("<!doctype html><title>Hero worker check</title>");
    }
    const name = path === "/docs/reference/blocks" ? "docs/reference/blocks.html"
      : path === "/example-editor/" ? "example-editor/index.html" : path.slice(1);
    if (!Object.hasOwn(files, name) && !runtime.has(name)) { res.writeHead(404); return res.end(); }
    const types = {html:"text/html",css:"text/css",svg:"image/svg+xml",js:"text/javascript", mjs:"text/javascript", wasm:"application/wasm", json:"application/json", png:"image/png", glb:"model/gltf-binary"};
    res.setHeader("Content-Type", types[name.split(".").pop()] || "application/octet-stream");
    res.end(read(name));
  });
  const scratch = mkdtempSync(resolve(tmpdir(), "schema-hero-"));
  let browser;
  try {
    const local = [process.env.CHROME_PATH, "C:/Program Files/Google/Chrome/Application/chrome.exe",
      "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/usr/bin/chromium", "/usr/bin/google-chrome"].find(p => p && existsSync(p));
    const require = createRequire(resolve(scratch, "probe.cjs"));
    const dependencies = [];
    if (!process.env.PUPPETEER_CORE) dependencies.push("puppeteer-core@24.16.0");
    if (!local) dependencies.push("@sparticuz/chromium@138.0.2");
    if (dependencies.length) {
      // Keep browser tooling out of the static output and disable install scripts.
      execFileSync(process.platform === "win32" ? "npm.cmd" : "npm",
        ["install","--ignore-scripts","--no-audit","--no-fund","--no-save",...dependencies],
        {cwd:scratch,timeout:120000,shell:process.platform === "win32",stdio:"inherit"});
    }
    const puppeteer = require(process.env.PUPPETEER_CORE || "puppeteer-core");
    const pkg = local ? null : require("@sparticuz/chromium");
    const chromium = pkg?.default ?? pkg;
    browser = await puppeteer.launch({executablePath:local || await chromium.executablePath(),
      args:chromium?.args || [], headless:true});
    await new Promise((ok,fail) => server.once("error",fail).listen(0,"127.0.0.1",ok));
    const page = await browser.newPage();
    await page.goto("http://127.0.0.1:" + server.address().port);
    // A missing panel texture or blocked fetch
    // silently produces opaque walls even while all nine lamps are running.
    await page.evaluate(async () => {
      const {THREE} = await import("/assets/vendor/scene-three.mjs");
      const {loadTempleRig} = await import("/temple-rig.js");
      const scene = new THREE.Scene();
      const {lights} = await loadTempleRig(scene);
      const maps = new Set();
      scene.traverse(node => {
        const map = node.material?.map;
        if (map?.image?.width && map.image.height && node.material.alphaTest > 0) maps.add(map);
      });
      if (maps.size !== 3 || Object.keys(lights).length !== 9)
        throw Error("Temple requires three decoded panel textures and nine lights. Check the document CSP.");
    });
    console.log("Temple rig passed: three panel textures and nine lights.");
    const workerURL = read("scene.js").toString().match(/new Worker\(new URL\(['"]([^'"]*scene-worker\.js[^'"]*)['"]/);
    if (!workerURL) throw Error("Cannot locate the hero worker in scene.js");
    await page.evaluate(async url => {
      const shows = [
        ["temple",27,["warm","moving-source"]],
        ["car",512,["bulbs","headlights","spots","uv","blinkers"]],
        ["rings",19440,["mint","fire","flash","drift"]],
        ["ball",3360,["dual-distance","xbox"]],
        ["uroboros",1638,["glass","osc"]]
      ];
      for (const [scene,length,presets] of shows) for (const preset of presets) {
        const worker = new Worker(url,{type:"module"});
        try {
          await new Promise((ok,fail) => {
            const timeout = setTimeout(()=>fail(Error(scene+"/"+preset+" worker timed out")),30000);
            let first, frame=0;
            worker.onerror=e=>fail(Error(scene+"/"+preset+": "+e.message));
            worker.onmessage=({data})=>{
              const rgb=data.colors;
              if(data.error || !(rgb instanceof Uint8Array) || rgb.length!==length)
                return fail(Error(scene+"/"+preset+": "+(data.error || "unexpected fixture output")));
              if(first && Object.keys(data.activity ?? {}).length && rgb.some((v,i)=>v>0 && v!==first[i])){
                clearTimeout(timeout); ok(); return;
              }
              first ??= rgb;
              if(++frame>60)return fail(Error(scene+"/"+preset+": no changing light output"));
              worker.postMessage({generation:1,dt:.1,time:frame*.1,trigger:frame/60});
            };
            worker.postMessage({generation:1,scene,preset,dt:.05,time:0});
          });
        } finally { worker.terminate(); }
      }
    },workerURL[1]);
    console.log("Shared Studio engine passed in Chromium: changing fixture output and block activity for all 15 hero presets.");
    // Exercise the manual's independent WASM worker and same-origin editor.
    await page.goto("http://127.0.0.1:" + server.address().port + "/docs/reference/blocks#Modify.Color.Dim");
    try {
      await page.waitForFunction(() => {
        const points = document.querySelector(".example-display polyline")?.getAttribute("points");
        const editor = document.querySelector("iframe")?.contentDocument;
        return points?.trim().split(/\s+/).length >= 3 &&
          editor?.querySelector("#world")?.textContent.includes("Dim");
      }, {timeout:20000});
    } catch (error) {
      const status = await page.evaluate(() => [document.querySelector("#count")?.textContent,
        document.querySelector(".example-display code")?.textContent,
        document.querySelector("iframe")?.contentDocument?.querySelector("#world")?.textContent?.slice(0,100)]);
      throw Error("Block catalog, Dim output or embedded editor failed: "+JSON.stringify(status), {cause:error});
    }
    console.log("Manual passed: block catalog, Dim editor and live fixture output.");
  } finally {
    await browser?.close();
    server.close();
    rmSync(scratch,{recursive:true,force:true});
  }
}

if (!failures.length) await checkHero();
