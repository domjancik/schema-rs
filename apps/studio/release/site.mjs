// Only these assets may be served. No project files, engine sources or local saves.
import {readFile, writeFile, mkdir, copyFile, readdir} from 'node:fs/promises'
import {createHash} from 'node:crypto'
import {join} from 'node:path'
import shell from './shell.cjs'
const [channel, commit, out] = process.argv.slice(2)
if (!['preview','stable'].includes(channel) || !/^[0-9a-f]{40}$/.test(commit) || !out)
  throw Error('Usage: node release/site.mjs preview|stable <commit> <new-directory>')
const sdk = await readFile('../../examples/instrument/sdk.mjs')
const wasm = await readFile('web/studio_bg.wasm')
if (!WebAssembly.validate(wasm)) throw Error('Invalid Studio WebAssembly module')
const pkg = (await readFile('Cargo.toml','utf8')).split('[package]')[1].split('[')[0]
const release = pkg.match(/^version\s*=\s*"([^"]+)"/m)[1]
const label = release + (channel==='preview' ? '-preview' : '') + '+' + commit.slice(0,12)
const title = 'Schéma Studio · ' + label
const html = (await readFile('web/index.html','utf8'))
  .replace('<script src="./sharing.js"',process.env.SCHEMA_TEMPLE_DEFAULT==='1'
    ? '<script data-recording="30" src="./sharing.js"' : '<script src="./sharing.js"')
  .replace('<title>Schéma Studio</title>','<title>'+title+'</title>')
  .replace('data-wasm-bytes="0"', 'data-wasm-bytes="'+wasm.byteLength+'"')
if(!html.includes('data-wasm-bytes="'+wasm.byteLength+'"'))throw Error('Missing Studio binary size')
if (!html.includes('<title>'+title+'</title>')) throw Error('Missing Studio title')
await mkdir(out)
await writeFile(join(out,'index.html'),html)
const manifest = JSON.parse(await readFile('web/manifest.webmanifest','utf8'))
manifest.name = title
if (channel === 'preview') manifest.short_name = 'Studio Preview'
await writeFile(join(out,'manifest.webmanifest'), JSON.stringify(manifest,null,2)+'\n')
for(const file of ['vercel.json', ...Object.keys(shell.assets)]) {
  if (file === 'studio_bg.wasm') await writeFile(join(out,file),wasm)
  else if (file !== 'index.html' && file !== 'manifest.webmanifest')
    await copyFile(join('web',file), join(out,file))
}
// Restricted controllers require a live host. Keep them out of the offline editor cache.
for (const file of ['instrument.html','instrument.mjs','instrument-surface.mjs','instrument-sdk.mjs']) {
  const asset = await readFile(join('web',file))
  if (file==='instrument-sdk.mjs' && !asset.equals(sdk))
    throw Error('Stale instrument SDK. Run node release/prepare.mjs')
  await writeFile(join(out,file),asset)
}
await writeFile(join(out,'sw.js'),shell.worker(out))
const notices = await Promise.all(['schema-rs','inter','space-grotesk','icons'].map(async name =>
  name+'\n'+await readFile('assets/'+name+'-license.txt','utf8')))
await writeFile(join(out,'notices.txt'),notices.join('\n\n'))
const digest = createHash('sha256')
for (const name of (await readdir(out)).sort()) {
  digest.update(name+'\0').update(createHash('sha256').update(await readFile(join(out,name))).digest())
}
const artifact = digest.digest('hex')
const version={version:label+'.'+artifact.slice(0,12), channel, commit, engine:commit, artifact,
  wasm:createHash('sha256').update(wasm).digest('hex')}
await writeFile(join(out,'version.json'),JSON.stringify(version)+'\n')
console.log(version)
