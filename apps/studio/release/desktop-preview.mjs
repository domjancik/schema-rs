// Build and verify an isolated capture-only desktop archive. No upload.
import {execFileSync} from 'node:child_process'
import {copyFileSync,mkdirSync,mkdtempSync,readFileSync,writeFileSync} from 'node:fs'
import {createHash} from 'node:crypto'
import {fileURLToPath} from 'node:url'
import {join,resolve,basename} from 'node:path'

const studio=fileURLToPath(new URL('../',import.meta.url))
const platform=({'win32-x64':'windows-x64','darwin-arm64':'macos-arm64','linux-x64':'linux-x64'})[process.platform+'-'+process.arch]
if(!platform)throw Error('Expected Windows or Linux x64, or macOS arm64')
const windows=process.platform==='win32'
const target=resolve(process.env.CARGO_TARGET_DIR||join(studio,'../../target'))
const env={...process.env,CARGO_TARGET_DIR:target.replaceAll('\\','/'),PLATFORM:platform,SCHEMA_PREVIEW:'1'}
const run=(bin,args,cwd=studio,capture=false)=>execFileSync(bin,args,{
  cwd,env,encoding:'utf8',stdio:['ignore',capture?'pipe':'inherit','inherit']
})?.trim()
function revision(){
  if(run('git',['status','--porcelain'],studio,true))throw Error('Commit changes before packaging a desktop preview')
  return run('git',['rev-parse','HEAD'],studio,true)
}
const commit=revision()
const version=readFileSync(join(studio,'Cargo.toml'),'utf8').match(/^version\s*=\s*"([\d.]+)"/m)?.[1]
if(!version)throw Error('Missing Studio version')
const label=version+'-preview+'+commit.slice(0,12)
Object.assign(env,{SCHEMA_CAPTURE_REVISION:commit,GITHUB_REF_NAME:label,GITHUB_SHA:commit})
run(process.execPath,['release/prepare.mjs'])
run('cargo',['+1.96.0','build','--locked','--profile','studio-release','--bin','atelier'])
if(revision()!==commit)throw Error('Checkout changed during desktop build')
const builds=join(target,'studio-desktop')
mkdirSync(builds,{recursive:true})
const stage=mkdtempSync(join(builds,label+'-'+platform+'-'))
mkdirSync(join(stage,'assets'))
for(const name of ['README.md',...['icons','inter','schema-rs','space-grotesk'].map(n=>'assets/'+n+'-license.txt')])
  copyFileSync(join(studio,name),join(stage,name))
run(process.env.GIT_BASH||'bash',[join(studio,'release/desktop.sh').replaceAll('\\','/')],stage)
const archive=join(stage,'dist','Schema-Studio-'+platform+(windows?'.zip':'.tar.gz'))
const extracted=join(stage,'extracted')
mkdirSync(extracted)
run(windows?join(process.env.SystemRoot,'System32/tar.exe'):'tar',['-xf',archive],extracted)
run(process.execPath,[join(studio,'release/check-desktop.mjs')],extracted)
const binary=join(extracted,'Schema-Studio','Schema-Studio'+(windows?'.exe':''))
const check=mkdtempSync(join(stage,'check-'))
// A package check must never consume or write a developer's transfer fixture.
for(const key of Object.keys(env))if(key.startsWith('STUDIO_TEST_'))delete env[key]
delete env.ATELIER_CAPTURE
delete env.SCHEMA_CAPTURE_REVISION
const result=run(binary,['--check-workspace'],check,true)
if(!result.includes('Capture preview OK: '+commit)||!result.includes('Workspace OK:'))throw Error('Offline verification failed')
if(revision()!==commit)throw Error('Checkout changed during verification')
const sha256=createHash('sha256').update(readFileSync(archive)).digest('hex')
writeFileSync(join(stage,'dist','SHA256SUMS'),sha256+'  '+basename(archive)+'\n',{flag:'wx'})
writeFileSync(join(stage,'dist','version.json'),JSON.stringify({version:label,commit,engine:commit,platform,
  channel:'capture-preview',archive:basename(archive),sha256},null,2)+'\n',{flag:'wx'})
console.log(result)
console.log('Verified local desktop preview',archive)
