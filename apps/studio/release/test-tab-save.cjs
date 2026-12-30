// Two actual Studio pages sharing one disposable browser origin.
const assert = require('node:assert/strict')
module.exports = async function race(a, base) {
  const b = await a.context().newPage()
  const pages = [a,b]
  const state = p => p.evaluate(() => JSON.parse(document.querySelector('#studio').dataset.state))
  const tap = async (p,key) => {
    await p.waitForFunction(k => JSON.parse(document.querySelector('#studio').dataset.state || '{}').hits?.some(h=>h.key===k),key)
    const before = await state(p)
    const {x,y,w,h} = before.hits.find(h=>h.key===key).r
    await p.mouse.click(x+w/2,y+h/2)
    await p.waitForFunction(t => JSON.parse(document.querySelector('#studio').dataset.state).tick>t+1,before.tick)
  }
  const open = async p => {
    await p.setViewportSize({width:390,height:844})
    await p.goto(base+'?inspect=motion&extensions=none')
    await tap(p,'open:Projects')
  }
  const rows = () => a.evaluate(() => Object.entries(localStorage).filter(([key])=>key.startsWith('schema-folder:saves/projects/')))
  const stacks = raw => Object.keys(JSON.parse(Buffer.from(JSON.parse(raw)['schema.json'],'base64')).stacks).length
  const settle = p => p.waitForFunction(()=>/Project saved|Another tab|changed outside Studio/.test(JSON.parse(document.querySelector('#studio').dataset.state).notice))
  try {
    await open(a)
    assert.equal((await rows()).length,0)
    await tap(a,'save')
    const [[key,raw]] = await rows()
    const id = key.split('/').pop()
    await open(b)
    await tap(b,'projects:0')
    await tap(b,'projects:0')
    assert.equal((await state(b)).notice,'Project opened')
    // Force contention, including the save-before-export path. No write or download is allowed.
    await b.evaluate(id => new Promise(ready=>{
      window.testFolderReleased=navigator.locks.request('schema-folder:'+id,()=>new Promise(release=>{
        window.unlockTestFolder=release
        ready()
      }))
    }),id)
    let downloads=0
    a.on('download',()=>downloads++)
    await tap(a,'savecontent')
    await tap(a,'saveexport')
    await a.waitForFunction(()=>/Another tab/.test(JSON.parse(document.querySelector('#studio').dataset.state).notice))
    assert.equal((await rows())[0][1],raw)
    assert.equal(downloads,0)
    await b.evaluate(()=>{window.unlockTestFolder();return window.testFolderReleased})
    if(!(await state(b)).hits.some(h=>h.key==='savecontent')) await tap(b,'open:Projects')
    await tap(b,'savecontent')
    await tap(b,'savecontent')
    // Distinct local stack inventories, same original baseline.
    // A can still be showing the previous forced conflict. Observe each
    // real Web Lock completing before reading the outcome of this race.
    await Promise.all(pages.map(p=>p.evaluate(()=>{
      const request=navigator.locks.request.bind(navigator.locks)
      navigator.locks.request=(name,...args)=>{
        const result=request(name,...args)
        if(name.startsWith('schema-folder:'))result.then(()=>{window.raceCompleted=true})
        return result
      }
    })))
    await Promise.all(pages.map(p=>tap(p,'save')))
    await Promise.all(pages.map(p=>p.waitForFunction(()=>window.raceCompleted===true)))
    await Promise.all(pages.map(settle))
    const results=await Promise.all(pages.map(async p=>(await state(p)).notice))
    assert.equal(results.filter(n=>n==='Project saved').length,1,JSON.stringify(results))
    const loser=results.findIndex(n=>/Another tab|changed outside Studio/.test(n))
    assert.notEqual(loser,-1)
    const committed=(await rows())[0][1]
    assert.equal(stacks(committed),stacks(raw)+2-loser)
    await tap(pages[loser],'projects:copy')
    const saved=await rows()
    assert.equal(saved.length,2)
    assert.equal(saved.find(([k])=>k===key)[1],committed)
    assert.equal(stacks(saved.find(([k])=>k!==key)[1]),stacks(raw)+1+loser)
    const download=pages[1-loser].waitForEvent('download')
    await tap(pages[1-loser],'saveexport')
    await download
    assert.equal(await a.evaluate(async()=> (await navigator.locks.query()).held.some(l=>l.name.startsWith('schema-folder:'))),false)
    console.log('Folder save race',results)
  } finally {
    await b.close()
  }
}
