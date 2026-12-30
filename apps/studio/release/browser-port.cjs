const {once}=require('node:events')

// Windows can assign 6566 or 10080 to listen(0). Chromium blocks both
// before sending a request. Rebind on loopback without changing browser flags.
const {randomInt}=require('node:crypto')
module.exports=async function browserPort(server){
  await once(server,'listening')
  const {address,port}=server.address()
  if(address!=='127.0.0.1')throw Error('Expected a disposable loopback server')
  if(port>10080)return
  await new Promise(resolve=>server.close(resolve))
  // listen(0) can immediately reissue the same port on Windows.
  for(let attempt=0;attempt<16;attempt++){
    server.listen(randomInt(49152,65536),address)
    try {
      await once(server,'listening')
      return
    } catch(error){
      if(!['EADDRINUSE','EACCES'].includes(error.code))throw error
    }
  }
  throw Error('Could not obtain a browser-compatible loopback port')
}
