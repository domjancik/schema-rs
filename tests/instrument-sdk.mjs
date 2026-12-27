import test from "node:test";
import assert from "node:assert/strict";
import { instrument } from "../examples/instrument/sdk.mjs";

const target = { instance: "a", parameter: "speed" };
function fixture() {
  const calls = [];
  let revision = 3, status = 200, value = 0.25;
  const client = instrument("https://example.test", "sr1_test", async (url, options) => {
    assert.equal(String(url), "https://example.test/api/remote/instruments");
    assert.equal(options.headers["X-Schema-Token"], "sr1_test");
    assert.equal(options.credentials, "omit");
    assert.equal(options.redirect, "error");
    const body = options.body && JSON.parse(options.body);
    calls.push(body);
    if (status !== 200) return Response.json({error:"rejected"}, {status});
    if (body) {
      assert.equal(body.expected_revision, revision++);
      value = body.value ?? 0.25;
    }
    return Response.json({revision, parameters:[{reference:target, value, writable:true}],
      actions:[{action:"reset",target}]});
  });
  return {client,calls,respond(code) { status = code; }, advance() { revision++; }};
}

test("drafts cancel without writes, one release accepts 1.2 Hz and reset is explicit", async () => {
  const {client,calls} = fixture();
  await assert.rejects(client.set(target,1.2));
  await client.refresh();
  client.begin(target);
  client.cancel();
  await assert.rejects(client.end(1.2));
  assert.equal(calls.length,1);
  client.begin(target);
  assert.equal((await client.end(1.2)).parameters[0].value,1.2);
  assert.deepEqual(calls[1],{action:"set",target,value:1.2,expected_revision:3});
  assert.equal((await client.reset(target)).parameters[0].value,0.25);
});

test("stale writers, authorization and timeouts require a fresh read without replay", async () => {
  for (const status of [409,401,403,504]) {
    const {client,calls,respond,advance} = fixture();
    await client.refresh();
    client.begin(target);
    advance();
    respond(status);
    await assert.rejects(client.end(1.2),{status});
    respond(200);
    await assert.rejects(client.reset(target));
    assert.equal(calls.length,2);
    await client.refresh();
    await client.set(target,1.2);
    assert.equal(calls[3].expected_revision,4);
    await assert.rejects(client.set({...target,instance:"b"},1));
    client.disconnect();
    await assert.rejects(client.set(target,1));
  }
});

test("disconnect aborts an in-flight subscription and rejects the stale response", async () => {
  let release;
  const client = instrument("https://example.test","sr1_test", () =>
    new Promise(resolve => { release = resolve; }));
  let seen = 0;
  client.subscribe(() => seen++, () => seen++);
  client.disconnect();
  release(Response.json({revision:1,parameters:[],actions:[]}));
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(seen,0);
  await assert.rejects(client.set(target,1.2));
});

test("polling pauses during a draft and resumes with current values after cancellation", async () => {
  const {client,calls,advance} = fixture();
  const updates = [];
  try {
    client.subscribe(value => updates.push(value.revision), assert.fail, 250);
    await new Promise(resolve => setImmediate(resolve));
    client.begin(target);
    advance();
    await new Promise(resolve => setTimeout(resolve,300));
    assert.equal(calls.length,1);
    client.cancel();
    await new Promise(resolve => setTimeout(resolve,300));
    assert.deepEqual(updates.slice(0,2),[3,4]);
    assert.ok(calls.every(body => !body));
  } finally { client.disconnect(); }
});

test("stream coalesces bursts, renews a stationary hold and flushes the final sample", async () => {
  let revision = 0, sequence = 1;
  const actions = [];
  const client = instrument("https://example.test","sr1_test",async (_url,options) => {
    if (options.body) {
      const event = JSON.parse(options.body);
      assert.equal(event.sequence, sequence++);
      actions.push(event);
      if (event.action === "end") revision++;
    }
    return Response.json({revision,next_sequence:sequence,parameters:[{reference:target,writable:true}],actions:[]});
  });
  try {
    await client.refresh();
    client.begin(target);
    await Promise.all(Array.from({length:100},(_,i)=>client.update(i/100)));
    assert.deepEqual(actions.map(a=>a.value),[0,0.99]);
    await new Promise(resolve => setTimeout(resolve,550));
    assert.equal(actions[2].action,"update");
    assert.equal(actions[2].value,0.99);
    const last = client.update(1.1);
    const accepted = await client.end(1.2);
    await last;
    assert.equal(accepted.revision,1);
    assert.equal(actions.at(-1).action,"end");
    assert.equal(actions.at(-1).value,1.2);
    client.begin(target);
    await client.update(0.3);
    await client.cancel();
    assert.equal(actions.at(-1).action,"cancel");
  } finally { client.disconnect(); }
});

test("quick press during polling releases after the accepted edge and keeps typed payloads", async () => {
  let sequence = 1, revision = 0, unblock;
  const calls = [];
  let block = false;
  const client = instrument("https://example.test","sr1_test",async (_,options) => {
    if (!options.body && block) await new Promise(resolve => { unblock = resolve; });
    if (options.body) {
      const event = JSON.parse(options.body);
      calls.push(event);
      assert.equal(event.sequence, sequence++);
      assert.equal(event.expected_revision,revision);
      if (event.action === "press" || event.action === "set_typed") revision++;
    }
    return Response.json({revision,next_sequence:sequence,parameters:[{reference:target,writable:true}],actions:[]});
  });
  try {
    await client.refresh();
    block = true;
    const stop = client.subscribe(()=>{},assert.fail);
    const button = {action:{toggle:{a:false,b:true}}};
    const pressing = client.press(target,button);
    const cancelling = client.cancel();
    unblock();
    await Promise.all([pressing,cancelling]);
    stop();
    assert.deepEqual(calls.map(c=>c.action),["press","release"]);
    assert.deepEqual(calls[0].button,button);
    assert.equal(calls[1].press_sequence,1);
    await client.setTyped(target,[1,2,3]);
    assert.deepEqual(calls[2].value,[1,2,3]);
    await client.press(target,{action:{hold:{value:"#112233"}}});
    await new Promise(resolve=>setTimeout(resolve,570));
    await client.release();
    assert.deepEqual(calls.slice(3).map(c=>c.action),["press","heartbeat","release"]);
    assert.equal(calls.at(-1).press_sequence,4);
  } finally { client.disconnect(); }
});

test("surface sends widget IDs and normalized edges only, including quick taps", async () => {
  let seq=1;
  const sent=[];
  const client=instrument("https://example.test","test",async(_,options)=>{
    if(options.body){
      const e=JSON.parse(options.body);
      assert.equal(e.action,"widget");
      assert.equal(e.sequence,seq++);
      for(const field of ["target","value","button"]) assert.ok(!(field in e));
      sent.push(e);
    }
    return Response.json({revision:0,scope:"surface",next_sequence:seq,parameters:[],actions:[]});
  });
  try {
    await client.refresh();
    client.beginWidget(2);
    await client.updateWidget([0.2,0.4]);
    await client.endWidget([1,0]);
    const down=client.pressWidget(3);
    await Promise.all([down,client.cancel()]);
    client.beginWidget(4);
    await client.endWidget([0.3,0]);
    assert.deepEqual(sent.map(e=>[e.widget,e.event,e.start_sequence]),[
      [2,"begin",undefined],[2,"end",1],[3,"press",undefined],[3,"release",3],
      [4,"begin",undefined],[4,"end",5]]);
  } finally {client.disconnect();}
});
