// Build in a fresh allowlisted directory. Deployment is explicitly opt-in.
import {execFileSync} from 'node:child_process'
import {copyFileSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync, renameSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {join, resolve} from 'node:path'
import {checkMain} from '../../../docs/coordination/check-main.mjs'

const studio = fileURLToPath(new URL('../', import.meta.url))
const [flag, project, linked] = process.argv.slice(2)
const projectOnly = flag === '--project-kit-only' && process.argv.length === 3
if (flag && !projectOnly && (flag !== '--deploy' || !linked || !/^[a-z0-9-]+$/.test(project)))
  throw Error('Usage: node release/preview.mjs [--project-kit-only | --deploy project-name linked-directory]')
const json = path => JSON.parse(readFileSync(path, 'utf8'))
const link = linked && json(resolve(linked, '.vercel/project.json'))
if (link && (link.projectName !== project || !link.projectId?.startsWith('prj_') || !link.orgId))
  throw Error('Project link does not match the requested Vercel project')
const cli = process.env.VERCEL_CLI && resolve(process.env.VERCEL_CLI)
const target = resolve(process.env.CARGO_TARGET_DIR || join(studio, '../../target'))
const env = {...process.env, SCHEMA_PREVIEW:'1', CARGO_TARGET_DIR:target}
// Keep the ordinary Studio channel independent of the Temple deployment.
env.SCHEMA_TEMPLE_DEFAULT = project === 'schema-temple-builder' ||
  (!linked && !projectOnly && process.env.SCHEMA_TEMPLE_DEFAULT === '1') ? '1' : '0'
const run = (bin, args, capture=false, cwd=studio) => execFileSync(bin, args, {
  cwd, env, encoding:'utf8', stdio:['ignore',capture?'pipe':'inherit','inherit']
})?.trim()
function revision() {
  if (run('git',['status','--porcelain'],true)) throw Error('Commit changes before building a labeled preview')
  return run('git',['rev-parse','HEAD'],true)
}
const commit = revision()
if (linked) checkMain(commit)
// Different worktrees can share a Cargo cache with older source timestamps.
env.SCHEMA_PREVIEW_REVISION = commit
const bindgen = process.env.WASM_BINDGEN || 'wasm-bindgen'
if (run(bindgen,['--version'],true) !== 'wasm-bindgen 0.2.129') throw Error('Expected wasm-bindgen 0.2.129')
run(process.execPath,['release/prepare.mjs'])
run('cargo',['+1.96.0','build','--locked','--profile','studio-release','--lib','--target','wasm32-unknown-unknown',
  ...(projectOnly ? ['--no-default-features'] : [])])
run(bindgen,[join(target,'wasm32-unknown-unknown/studio-release/atelier.wasm'),
  '--target','web','--out-name','studio','--out-dir','web'])
const builds = join(target,'studio-previews')
mkdirSync(builds,{recursive:true})
const stage = mkdtempSync(join(builds,'stage-'))
run(process.execPath,['release/site.mjs','preview',commit,join(stage,'site')])
if (projectOnly) {
  const mesh = readFileSync(join(studio,'assets/temple/temple.glb'))
  if (readFileSync(join(studio,'web/studio_bg.wasm')).includes(mesh))
    throw Error('Project-only build still contains the Temple mesh')
}
if (revision() !== commit) throw Error('Checkout changed during the build')
const info = json(join(stage,'site/version.json'))
const dir = join(builds,info.version+'-'+stage.slice(-6))
renameSync(stage,dir)
const site = join(dir,'site')
console.log('Preview files', site)
if (link) {
  // Keep handlers, their dependencies and the CLI project link out of public/.
  const host=join(dir,'host')
  mkdirSync(join(host,'.vercel'),{recursive:true})
  mkdirSync(join(host,'api'))
  mkdirSync(join(host,'cloud'))
  copyFileSync(join(studio,'release/cloud/commands.json'),join(host,'cloud/commands.json'))
  mkdirSync(join(host,'public'))
  const config=json(join(site,'vercel.json'))
  for (const name of (await import('node:fs')).readdirSync(site)){
    if(name!=='vercel.json') copyFileSync(join(site,name),join(host,'public',name))
  }
  for (const name of ['access','providers','stagehand','reports','projects','invites','diagnostics']) {
    copyFileSync(join(studio,'release/cloud',name+'.cjs'),join(host,'cloud',name+'.cjs'))
  }
  for (const [route,handler] of [['projects','projects'],['reports','reports'],['stagehand','access'],['invites','invites']]) {
    writeFileSync(join(host,'api',route+'.js'),"module.exports=require('../cloud/"+handler+".cjs')\n")
  }
  if(env.SCHEMA_TEMPLE_DEFAULT==='1'){
    copyFileSync(join(studio,'release/diagnostics.html'),join(host,'public/diagnostics.html'))
    writeFileSync(join(host,'api/stagehand.js'),"const {createHandler}=require('../cloud/access.cjs')\nmodule.exports=createHandler(require('@vercel/blob'),{...process.env,STAGEHAND_RECORDING:'30'})\n")
    writeFileSync(join(host,'api/expire.js'),"module.exports=require('../cloud/diagnostics.cjs').cleanup\n")
    config.crons=[{path:'/api/expire',schedule:'13 3 * * *'}]
  }
  writeFileSync(join(host,'package.json'),JSON.stringify({private:true,dependencies:{'@vercel/blob':'3.0.1'}}))
  writeFileSync(join(host,'vercel.json'),JSON.stringify({...config,outputDirectory:'public',
    installCommand:'npm install --no-audit --no-fund --ignore-scripts',
    functions:{'api/stagehand.js':{maxDuration:90}}}))
  writeFileSync(join(host,'.vercel/project.json'), JSON.stringify({
    orgId:link.orgId, projectId:link.projectId, projectName:project
  }))
  const args = ['deploy','--yes','--environment','preview','--json','--no-color',
    '--meta','studioVersion='+info.version,'--meta','studioCommit='+commit]
  checkMain(commit)
  const result = JSON.parse(run(cli ? process.execPath : 'vercel',cli ? [cli,...args] : args,true,host))
  const {url,id,environment,readyState} = result.deployment ?? result
  if (readyState !== 'READY' || environment !== 'preview' || !/^https:\/\/[a-z0-9-]+\.vercel\.app\/?$/.test(url))
    throw Error('Unexpected Vercel response. Check project deployments before retrying.')
  const record = {...info,project,id,url,deployedAt:new Date().toISOString()}
  writeFileSync(join(dir,'deployment.json'),JSON.stringify(record,null,2)+'\n')
  console.log(url)
}
