"use strict";
const assert=require('node:assert/strict');
const {chromium}=require(process.env.PLAYWRIGHT_MODULE);
const base=process.env.SCHEMA_URL;if(!base)throw Error('Use an isolated output-disabled engine');
(async()=>{
 const browser=await chromium.launch({channel:'chrome',headless:true});
 try{
  const page=await browser.newPage({viewport:{width:1500,height:1000}}),errors=[];
  page.on('pageerror',error=>errors.push(error.message));
  const state=()=>page.request.get(base+'/api/state').then(response=>response.json());
  async function waitState(predicate){const end=Date.now()+10000;while(Date.now()<end){const data=await state();if(predicate(data))return data;await page.waitForTimeout(30);}const latest=await state();console.log('LAST',latest.snapshot.revision,JSON.stringify(latest.project.content['fixture-1'][0].root.driver_ranges),latest.snapshot.fixtures[0].result.value,await page.locator('#status').textContent());throw Error('Expected driver publication did not arrive');}
  let data=await state();assert.equal(data.project.output.enabled,false);
  const stack={name:'Driver endpoints',root:{id:1,behavior:'Create.Value.Constant',properties:{Value:.1},children:[],drivers:{Value:{id:2,behavior:'Create.Value.Constant',properties:{Value:.25},children:[],drivers:{}}}}};
  const response=await page.request.post(base+'/api/command',{data:{expected_revision:data.snapshot.revision,command:{type:'replace_layer',fixture:'fixture-1',layer:0,stack}}});assert.equal(response.status(),200,await response.text());
  await page.goto(base+'/?view=studio');await page.locator('#world .block[data-node="1"]').click();
  await page.getByLabel('Value driver from',{exact:true}).fill('10');await page.getByLabel('Value driver to',{exact:true}).fill('-10');
  await page.getByRole('button',{name:'Save endpoints',exact:true}).click();
  const owner=d=>d.project.content['fixture-1'][0].root;
  data=await waitState(d=>owner(d).driver_ranges?.Value?.[0]===10&&d.snapshot.fixtures[0].result.value===5);
  assert.deepEqual(owner(data).driver_ranges.Value,[10,-10]);
  await page.reload();await page.locator('#world .block[data-node="1"]').click();
  assert.equal(await page.getByLabel('Value driver from',{exact:true}).inputValue(),'10');assert.equal(await page.getByLabel('Value driver to',{exact:true}).inputValue(),'-10');
  await page.locator('#inspector .driver-btn[title="Edit driver"]').click();
  await page.getByLabel('Value driver from',{exact:true}).fill('2');await page.getByLabel('Value driver to',{exact:true}).fill('6');
  await page.getByRole('button',{name:'Save endpoints',exact:true}).click();
  data=await waitState(d=>owner(d).driver_ranges?.Value?.[0]===2&&d.snapshot.fixtures[0].result.value===3);
  await page.getByRole('button',{name:'Remove current driver',exact:true}).click();
  data=await waitState(d=>!owner(d).drivers.Value);assert(!owner(data).driver_ranges);assert.equal(owner(data).properties.Value,.1);
  await page.getByRole('button',{name:'Undo',exact:true}).click();
  data=await waitState(d=>!!owner(d).drivers.Value);assert.deepEqual(owner(data).driver_ranges.Value,[2,6]);
  assert.equal(data.project.output.enabled,false);assert.deepEqual(errors,[]);
  await page.screenshot({path:'target/driver-endpoints-studio.png'});
  console.log('Studio endpoint save, mapped output, reload, driver-pane editing, clear cleanup and undo passed.');
 }finally{await browser.close();}
})().catch(error=>{console.error(error);process.exitCode=1;});
