const path = require('node:path'), http = require('node:http'), fs = require('node:fs')
const {assets, worker} = require('./release/shell.cjs')
module.exports = function serve(port, dir = path.join(__dirname, 'web'), planner) {
  return http.createServer((req, res) => {
    if(planner && req.url==='/api/stagehand')return planner(req,res)
    const requested = new URL(req.url, 'http://127.0.0.1').pathname.slice(1)
    const file = !requested || requested==='classic.html' ? 'index.html' : requested
    res.setHeader('Cache-Control', 'no-cache')
    if (file === 'sw.js') {
      res.setHeader('Content-Type', 'text/javascript')
      try { res.end(worker(dir)) } catch { res.writeHead(503).end() }
      return
    }
    if (file==='instrument-surface.mjs'||file==='instrument.mjs'||file==='instrument.html'||file==='instrument-sdk.mjs') {
      res.setHeader('Content-Type',file.endsWith('.html')?'text/html; charset=utf-8':'text/javascript')
      fs.createReadStream(path.join(dir,file)).on('error',()=>res.writeHead(404).end()).pipe(res)
      return
    }
    if (!Object.hasOwn(assets, file)) return res.writeHead(404).end()
    res.setHeader('Content-Type', assets[file])
    if(file==='studio_bg.wasm'){
      try{res.setHeader('Content-Length',fs.statSync(path.join(dir,file)).size)}
      catch{return res.writeHead(404).end()}
    }
    fs.createReadStream(path.join(dir, file)).on('error', () => res.writeHead(404).end()).pipe(res)
  }).listen(port, '127.0.0.1')
}
if (require.main === module) { module.exports(8751,undefined,process.env.STAGEHAND_PROVIDER?require('./local-planner.cjs').localPlanner(process.env):undefined); console.log('http://127.0.0.1:8751/') }
