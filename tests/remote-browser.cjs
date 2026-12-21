// Run after cargo build. Serve only synthetic page content and a disposable loopback engine.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const net = require("node:net");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const { chromium } = require(process.env.PLAYWRIGHT_MODULE);
const origins = ["https://schema-studio.domj.net", "https://schema-preview.domj.net"];
async function test() {
  const listener = net.createServer().listen(0, "127.0.0.1");
  await once(listener,"listening");
  const addr = "127.0.0.1:" + listener.address().port;
  await new Promise(resolve => listener.close(resolve));
  const dir = fs.mkdtempSync(path.join(os.tmpdir(),"schema-pair-"));
  const exe = path.resolve("target/debug/schema-rs" + (process.platform === "win32" ? ".exe" : ""));
  const node = spawn(exe, ["serve","--project",dir,"--bind",addr,"--fresh-session"], {
    cwd:dir, windowsHide:true, stdio:"inherit",
    env:{ ...process.env, SCHEMA_TOKEN:"1234", SCHEMA_STUDIO_ORIGINS:origins.join(",") }
  });
  let browser,portal;
  try {
    const proxy = net.createServer().listen(0,"127.0.0.1");
    await once(proxy,"listening");
    const port = proxy.address().port;
    await new Promise(resolve=>proxy.close(resolve));
    const config = path.join(dir,"portal.json");
    fs.writeFileSync(config,JSON.stringify({schema_token:"1234",admin_pin:"012345",
      allowed_hosts:["127.0.0.1"],upstream_port:Number(addr.split(":")[1]),studio_origins:origins}));
    portal = spawn(process.env.PYTHON || "python",["-B","scripts/deploy/captive_portal.py",
      "--bind","127.0.0.1","--config",config,"--port",String(port)],{stdio:"inherit",windowsHide:true});
    browser = await chromium.launch({channel:"chrome",headless:true});
    for(const base of ["http://"+addr,"http://127.0.0.1:"+port]) {
    for (let i=0;i<100;i++) {
      if (await fetch(base+"/api/remote/login").then(r=>r.ok).catch(()=>false)) break;
      await new Promise(resolve=>setTimeout(resolve,100));
    }
    for (const origin of origins) {
      const ctx = await browser.newContext();
      await ctx.grantPermissions(["local-network-access"],{origin});
      await ctx.route("**/*", route=>{
        const url = new URL(route.request().url());
        if(url.origin===origin) return route.fulfill({contentType:"text/html", body:"<title>Pairing test</title>"});
        if(url.origin===base) return route.continue();
        return route.abort();
      });
      const page = await ctx.newPage();

      await page.goto(origin);
      const result = await page.evaluate(async base=>{
        const api = (path,token,payload)=>fetch(base+"/api/"+path,{
          credentials:"omit", redirect:"error",
          headers:{...(token?{"X-Schema-Token":token}:{}),...(payload?{"Content-Type":"application/json"}:{})},
          method:payload?"POST":"GET",body:payload?JSON.stringify(payload):undefined
        });
        const info = await (await api("remote/login")).json();
        const {token} = await (await api("remote/login",null,{pin:"1234"})).json();
        const state = await (await api("state/compact",token)).json();
        if(state.project.output.enabled!==false) throw Error("Expected capture only");
        const edit = await api("command",token,{expected_revision:state.snapshot.revision,
          command:{type:"set_dimmer",fixture:"fixture-1",value:0.43}});
        const logout = await api("remote/logout",token,{});
        return [info.auth, edit.status, logout.status, (await api("state",token)).status];
      },base);
      assert.deepEqual(result,["pin",200,204,401]);
      console.log(base,origin, "Chrome pairing, command and logout passed");
      await ctx.close();
    }
    }
  } finally {
    if(portal?.exitCode===null && portal.pid){const exited=once(portal,"exit");portal.kill();await exited;}
    if (node.exitCode===null && node.pid) {const exited=once(node,"exit");node.kill();await exited;}
    await browser?.close();
    if(path.dirname(dir)===path.resolve(os.tmpdir()) && path.basename(dir).startsWith("schema-pair-"))
      fs.rmSync(dir,{recursive:true,force:true});
  }
}
test().catch(error=>{console.error(error);process.exitCode=1});
