// Shared by the loopback server and release builds. Never enumerate a directory
// here: only these public files can enter the offline cache.
const fs = require('node:fs')
const path = require('node:path')
const {createHash} = require('node:crypto')
const assets = {
  'index.html': 'text/html; charset=utf-8',
  'manifest.webmanifest': 'application/manifest+json',
  'install.js': 'text/javascript',
  'sharing.js': 'text/javascript',
  'review.js': 'text/javascript',
  'review.html': 'text/html; charset=utf-8',
  'capture.js': 'text/javascript',
  'timeline-audio.js': 'text/javascript',
  'studio.js': 'text/javascript',
  'studio_bg.wasm': 'application/wasm',
  'schema-logo-dark-512.png': 'image/png',
  'icon-192.png': 'image/png',
  'icon-maskable-512.png': 'image/png',
  'apple-touch-icon.png': 'image/png',
}
function worker(dir) {
  const read = name => fs.readFileSync(path.join(dir, name))
  const files = Object.keys(assets).map(name => [
    name === 'index.html' ? './' : './' + name,
    'sha256-' + createHash('sha256').update(read(name)).digest('base64')
  ])
  const code = fs.readFileSync(path.join(__dirname, 'offline.js'), 'utf8')
  const version = createHash('sha256').update(JSON.stringify(files)).update(code).digest('hex')
  // Preview hosts append scripts to online HTML. Ship the exact offline document
  // in the worker so deployment-specific content never enters the cache.
  return 'const version = ' + JSON.stringify(version) + '\nconst files = ' + JSON.stringify(files) +
    '\nconst offlineHTML = ' + JSON.stringify(read('index.html').toString('utf8')) +
    '\nconst reviewHTML = ' + JSON.stringify(read('review.html').toString('utf8')) + '\n' + code
}
module.exports = {assets, worker}
