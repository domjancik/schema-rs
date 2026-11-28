"use strict";
const assert = require("node:assert/strict");
const { chromium } = require(process.env.PLAYWRIGHT_MODULE);
const base = process.env.SCHEMA_URL;
if (!base) throw Error("Use an isolated output-disabled engine");
(async () => {
  const browser = await chromium.launch({channel:"chrome",headless:true});
  try {
    const page = await browser.newPage({viewport:{width:1500,height:1000},hasTouch:true});
    page.setDefaultTimeout(10000);
    const errors=[];page.on("pageerror",e=>errors.push(e.message));
    const state=()=>page.url().startsWith(base) ? page.evaluate(()=>fetch("/api/state",{cache:"no-store"}).then(r=>r.json())) : page.request.get(base+"/api/state").then(r=>r.json());
    const waitState=async predicate=>{
      const deadline=Date.now()+10000;
      while(Date.now()<deadline){
        const data=await state();if(predicate(data))return data;
        await page.waitForTimeout(30);
      }
      throw Error('Expected authored publication did not arrive');
    };
    const command=async command=>{
      const current=await state();
      const response=await page.request.post(base+"/api/command",{data:{command,expected_revision:current.snapshot.revision}});
      assert.equal(response.status(),200,await response.text());
    };
    const before=await state();assert.equal(before.project.output.enabled,false);
    await page.goto(base+"/?view=studio");
    await page.getByRole("button",{name:"Output design",exact:true}).click();
    await page.locator(".studio-output").getByRole("button",{name:"Connection",exact:true}).click();
    const dialog=page.getByRole("dialog",{name:"Output design"});
    await dialog.getByRole("button",{name:"+ Add Art-Net destination",exact:true}).click();
    await dialog.getByLabel("Destination ID",{exact:true}).fill("wled-test");
    await dialog.getByLabel("Controller IP:port",{exact:true}).fill("127.0.0.1:16099");
    await dialog.getByLabel("Universe packing",{exact:true}).selectOption("510");
    await dialog.getByRole("button",{name:"Save output connection",exact:true}).click();
    const p=(await waitState(data=>!!data.project.output.destinations?.['wled-test'])).project;
    assert(p.output.destinations?.["wled-test"],JSON.stringify(p.output));
    const fixture={...p.fixtures[0],output:'wled-test',universe:1,address:1,pixel_positions:Array.from({length:360},()=>[0,0,0])};
    p.fixtures=[fixture];p.content={[fixture.id]:p.content[fixture.id]};
    await command({type:'replace_project',project:p});
    await page.waitForFunction(()=>ui.data.project.fixtures.length===1&&ui.data.project.fixtures[0].pixel_positions.length===360);
    await dialog.getByRole("button",{name:"Close output",exact:true}).click();
    await page.locator(".studio-output").getByRole("button",{name:"Patch",exact:true}).click();
    await dialog.getByLabel("Output destination",{exact:true}).selectOption('wled-test');
    await dialog.getByLabel("Art-Net universe",{exact:true}).fill('2');
    await dialog.getByLabel("Art-Net universe",{exact:true}).press('Tab');
    assert.equal(await dialog.locator('.universe-slot.occupied').count(),510);
    assert.equal(await dialog.locator('.universe-padding').count(),2);
    assert.match(await dialog.locator('.patch-fixture small').textContent(),/U1:1–U3:60/);
    assert.match(await dialog.locator('.universe-slot[data-address="1"]').getAttribute('title'),/slot 511/);
    const source=await dialog.locator('.patch-fixture strong').boundingBox();
    const target=await dialog.locator('.universe-slot[data-address="4"]').boundingBox();
    await page.mouse.move(source.x+20,source.y+8);await page.mouse.down();
    await page.mouse.move(target.x+target.width/2,target.y+target.height/2,{steps:8});await page.mouse.up();
    await waitState(data=>{const f=data.project.fixtures[0];return f.universe===2&&f.address===4;});
    const after=await state();assert.equal(after.project.fixtures[0].output,'wled-test');assert.equal(after.project.output.enabled,false);
    await dialog.getByRole('button',{name:'Close output',exact:true}).click();
    const monitor=page.locator('.studio-output');
    await monitor.getByLabel('DMX destination',{exact:true}).selectOption('wled-test');
    await monitor.getByLabel('DMX universe',{exact:true}).selectOption('2');
    await page.waitForFunction(()=>document.querySelector('.output-universe span')?.textContent.includes('507 / 510'));
    await monitor.getByRole('button',{name:'Patch',exact:true}).click();
    await page.setViewportSize({width:390,height:844});
    const touchSource=await dialog.locator('.patch-fixture strong').boundingBox();
    const touchTarget=await dialog.locator('.universe-slot[data-address="1"]').boundingBox();
    const touch=await page.context().newCDPSession(page);
    const start={x:touchSource.x+20,y:touchSource.y+8};
    const end={x:touchTarget.x+touchTarget.width/2,y:touchTarget.y+touchTarget.height/2};
    await touch.send('Input.dispatchTouchEvent',{type:'touchStart',touchPoints:[{...start,id:1}]});
    for(let step=1;step<=8;step++)await touch.send('Input.dispatchTouchEvent',{type:'touchMove',touchPoints:[{x:start.x+(end.x-start.x)*step/8,y:start.y+(end.y-start.y)*step/8,id:1}]});
    await touch.send('Input.dispatchTouchEvent',{type:'touchEnd',touchPoints:[]});
    await waitState(data=>{const f=data.project.fixtures[0];return f.universe===2&&f.address===1;});
    await page.screenshot({path:'target/artnet-routing-mobile.png'});
    assert(await dialog.evaluate(d=>d.scrollWidth<=d.clientWidth+2),'Output dialog has horizontal overflow');
    assert.deepEqual(errors,[]);
    console.log('Destination creation, 510-channel continuation, grouped patch tooltips, touch-pointer drag, and mobile layout passed.');
  } finally {await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
