import {phone} from './instrument-scoped-browser.mjs'
// Started by the Windows host integration test. Ephemeral grants arrive via
// stdin, never process arguments, environment, URLs, screenshots or logs.
import {instrument} from '../../../examples/instrument/sdk.mjs'
import assert from 'node:assert/strict'
const input = []
for await (const chunk of process.stdin) input.push(chunk)
const {url, origin, tokens, revoked} = JSON.parse(Buffer.concat(input))
assert.equal(new URL(url).hostname, '127.0.0.1')
const transport = (u, opts) => {
  assert.equal(u.origin,url)
  assert.equal(u.search,'')
  return fetch(u, {...opts,headers:{...opts.headers,Origin:origin}})
}
const [a,b] = tokens.map(t=>instrument(url,t,transport))
try {
  const before = await b.refresh()
  assert.equal(before.parameters.length,1)
  if (revoked) {
    await assert.rejects(a.refresh(), e=>[401,403].includes(e.status))
    assert.equal(before.parameters[0].value,1.2)
    assert.equal(before.parameters[0].active,false)
  } else {
    const target=before.parameters[0].reference
    assert.equal(target.parameter,'speed')
    const forbidden=await transport(new URL('/api/state',url),{headers:{'X-Schema-Token':tokens[0]}})
    assert.ok([401,403].includes(forbidden.status))
    if(process.env.STUDIO_TOUCH_GRANT==='1'){
      await phone({origin,url,tokens},async({context,page,status})=>{
        assert.equal(await page.textContent('#accepted'),'0.250 Hz')
        const r=await page.locator('#slider').boundingBox()
        const cdp=await context.newCDPSession(page)
        const touch=(type,t)=>cdp.send('Input.dispatchTouchEvent',{type,touchPoints:t==null?[]:[{x:r.x+r.width*t,y:r.y+r.height/2,id:9}]})
        await touch('touchStart',.6)
        await touch('touchMove',.85)
        await status('Previewing')
        const live=await b.refresh()
        assert.equal(live.revision,before.revision)
        assert.equal(live.parameters[0].active,true)
        await touch('touchCancel')
        await status('Connected')
        const back=await b.refresh()
        assert.equal(back.parameters[0].value,.25)
        assert.equal(back.revision,before.revision)
        assert.equal(await page.evaluate(()=>localStorage.length+sessionStorage.length),0)
        console.log('Scoped Chrome touch cancel + second-client feedback OK')
      })
    }
    await a.refresh()
    a.begin(target)
    for (const v of [0.3,0.6,0.8]){
      await a.update(v)
      const live=await b.refresh()
      assert.equal(live.revision,before.revision)
      assert.equal(live.parameters[0].authored,0.25)
      assert.equal(live.parameters[0].value,v)
    }
    b.begin(target)
    await assert.rejects(b.update(0.9))
    const end=await a.end(1.2)
    assert.equal(end.revision,before.revision+1)
    a.begin(target)
    await a.update(0.45)
    assert.equal((await b.refresh()).parameters[0].value,0.45)
    // Leave the second drag open for grant rotation by the host.
  }
}finally{a.disconnect();b.disconnect()}
