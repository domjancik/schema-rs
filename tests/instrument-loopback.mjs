import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { instrument } from "../examples/instrument/sdk.mjs";

const {PANEL_URL: host, WEB_GRANT, AGENT_GRANT, SCHEMA_TEST_BINARY} = process.env;
assert.ok(SCHEMA_TEST_BINARY);
const client = instrument(host, WEB_GRANT);
const initial = await client.refresh();
assert.equal(initial.parameters.length,1);
assert.ok(Math.abs(initial.parameters[0].value - Math.sqrt(0.08)) < 1e-12);
const target = initial.parameters[0].reference;
assert.deepEqual(target,{instance:"wash-a",parameter:"speed"});
const run = (args,input) => execFileSync(SCHEMA_TEST_BINARY,args,{
  encoding:"utf8",input,timeout:8000,
  env:{...process.env, SCHEMA_TOKEN:AGENT_GRANT, NO_PROXY:"127.0.0.1"},
});
const connected = ["connected","--server",host];
const offline = ["offline","--project",process.env.CAPTURE_PROJECT];
const discovery = JSON.parse(run([...offline,"instruments"]));
assert.equal(discovery.parameters.length,Number(process.env.PARAMETER_COUNT || 2));
assert.deepEqual(discovery.parameters.find(p=>p.reference.instance===target.instance && p.reference.parameter===target.parameter),initial.parameters[0]);
const offlineEdit = {action:"set",target,value:1.2,expected_revision:discovery.revision};
const local = JSON.parse(run([...offline,"instrument","--input","-"],JSON.stringify(offlineEdit)));
assert.equal(local.parameters.find(p=>p.reference.instance===target.instance && p.reference.parameter===target.parameter).value,1.2);
assert.deepEqual(JSON.parse(run([...connected,"instruments"])),initial);
client.begin(target);
const edited = JSON.parse(run([...connected,"instrument","--input","-"],
  JSON.stringify({target,action:"set",value:0.4,expected_revision:initial.revision})));
assert.equal(edited.parameters[0].value,0.4);
await assert.rejects(client.end(0.7),{status:409});
assert.deepEqual(await client.refresh(),edited);
const call = (id,name,args) => JSON.stringify({id,jsonrpc:"2.0",method:"tools/call",
  params:{name,arguments:args}}) + "\n";
const offlineResults = run(["mcp",...offline],
  call(1,"schema_instruments",{})+call(2,"schema_instrument",offlineEdit)+
  call(3,"schema_capture",{frames:1})).trim().split("\n")
  .map(line => JSON.parse(line).result.structuredContent);
assert.deepEqual(offlineResults[0],discovery);
assert.deepEqual(offlineResults[1],local);
assert.equal(offlineResults[2].snapshot.revision,local.revision);
assert.equal(offlineResults[2].project.output.enabled,false);
const results = run(["mcp",...connected,"--allow-write"],
  call(1,"schema_instruments",{}) + call(2,"schema_instrument",{
    target,action:"reset",expected_revision:edited.revision
  })).trim().split("\n").map(line => JSON.parse(line).result.structuredContent);
assert.deepEqual(results[0],edited);
assert.equal(results[1].parameters[0].value,0.25);
assert.deepEqual(await client.refresh(),results[1]);
const pressing = client.press(target,{action:{hold:{value:0.9}}});
const releasing = client.cancel();
assert.equal((await pressing).parameters[0].typed_value,0.9);
assert.equal((await releasing).parameters[0].typed_value,0.25);
client.begin(target);
const mid = await client.update(0.5);
assert.equal(mid.revision,results[1].revision);
assert.equal(mid.parameters[0].authored,0.25);
assert.equal(mid.parameters[0].active,true);
const other = instrument(host,AGENT_GRANT);
assert.equal((await other.refresh()).parameters[0].value,0.5);
await assert.rejects(other.set(target,0.1),{status:409});
await client.update(0.75);
assert.equal((await other.refresh()).parameters[0].value,0.75);
await client.cancel();
assert.equal((await other.refresh()).parameters[0].value,0.25);
client.begin(target);
await client.update(0.8);
const replay = await fetch(host+"/api/remote/instruments",{method:"POST",
  headers:{"X-Schema-Token":WEB_GRANT,"Content-Type":"application/json"},
  body:JSON.stringify({expected_revision:mid.revision,target,action:"end",sequence:2,value:0.3})});
assert.equal(replay.status,409);
await Promise.all(Array.from({length:40},(_,i)=>client.update(0.8+i/100)));
assert.equal((await other.refresh()).parameters[0].value,0.8+39/100);
const accepted = await client.end(1.2);
client.disconnect();
await assert.rejects(client.set(target,0.3));
assert.deepEqual(await client.refresh(),accepted);
assert.equal(accepted.parameters[0].value,1.2);
assert.equal(accepted.parameters[0].active,false);
assert.equal(accepted.revision,mid.revision+1);
other.disconnect();
const denied = await fetch(host+"/api/command",{method:"POST",
  headers:{"X-Schema-Token":WEB_GRANT,"Content-Type":"application/json"},
  body:JSON.stringify({expected_revision:accepted.revision,
    command:{type:"replace_layer",fixture:"fixture-1",layer:0,stack:null}})});
assert.equal(denied.status,403);
client.disconnect();
