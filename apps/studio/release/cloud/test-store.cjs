// In-memory private Blob adapter shared by browser and service tests.
const assert = require('node:assert/strict')
const {createHandler} = require('./projects.cjs')
function setup(interrupt=()=>false,classic,readPart=bytes=>bytes) {
  const objects = new Map()
  if(classic)objects.set('projects/'+classic.id+'.bin',{
    bytes:require('node:zlib').gzipSync(JSON.stringify(classic)),etag:'original'
  })
  class BlobNotFoundError extends Error {}
  class BlobPreconditionFailedError extends Error {}
  let serial = 0
  const blob = {
    BlobNotFoundError, BlobPreconditionFailedError,
    async del(keys){for(const key of keys)objects.delete(key)},
    async head(key) {
      if (!objects.has(key)) throw new BlobNotFoundError()
      return {etag: objects.get(key).etag}
    },
    async get(key, options) {
      assert.equal(options.access, 'private')
      assert.equal(options.useCache, false)
      const stored=objects.get(key)?.bytes
      const bytes=key.includes('/assets/')?readPart(stored):stored
      return bytes ? {blob:{etag:"transport-encoding"},stream: new Response(bytes).body} : null
    },
    async put(key, bytes, options) {
      if(interrupt(key))throw new Error('Connection interrupted')
      assert.ok(key.startsWith('studio/projects/v1/') || /^invites\/[a-f0-9]{64}\.bin$/.test(key))
      assert.equal(options.access, 'private')
      assert.equal(options.addRandomSuffix, false)
      if (objects.get(key)?.etag !== options.ifMatch) throw new BlobPreconditionFailedError()
      if (objects.has(key)) assert.equal(options.allowOverwrite,true)
      objects.set(key,{bytes,etag:String(++serial)})
    }
  }
  const requestFor = handle => async (body, headers={}, method='POST') => {
    const res = {code:200, setHeader(k,v){this[k]=v},status(n){this.code=n;return this},json(v){this.data=v}}
    await handle({method,body,headers:{origin:'https://studio.test',host:'studio.test','content-type':'application/json',...headers}},res)
    assert.match(res['Cache-Control'],/no-store/)
    return res
  }
  // Exercise all handlers against the same private test store.
  return Object.assign(requestFor(createHandler(blob)),{blob,objects,requestFor})
}
module.exports=setup
