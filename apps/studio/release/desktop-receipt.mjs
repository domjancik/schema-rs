// Called only after the extracted desktop preview has passed its workspace check.
import {createHash} from 'node:crypto'
import {readFileSync,writeFileSync} from 'node:fs'
import {join} from 'node:path'

const {PLATFORM:platform,GITHUB_SHA:commit,SCHEMA_CAPTURE_REVISION:capture}=process.env
if(!/^[a-f0-9]{40}$/.test(commit)||capture!==commit)throw Error('Expected the capture preview revision')
if(!['windows-x64','macos-arm64','linux-x64'].includes(platform))throw Error('Unsupported platform')
const version=readFileSync(new URL('../Cargo.toml',import.meta.url),'utf8').match(/^version\s*=\s*"([\d.]+)"/m)?.[1]
if(!version)throw Error('Missing Studio version')
const archive='Schema-Studio-'+platform+(platform==='windows-x64'?'.zip':'.tar.gz')
const sha256=createHash('sha256').update(readFileSync(join('dist',archive))).digest('hex')
const receipt={version:version+'-preview+'+commit.slice(0,12),commit,engine:commit,platform,
  channel:'capture-preview',archive,sha256}
writeFileSync(join('dist','SHA256SUMS'),sha256+'  '+archive+'\n',{flag:'wx'})
writeFileSync(join('dist','version.json'),JSON.stringify(receipt,null,2)+'\n',{flag:'wx'})
console.log(receipt.version,platform,sha256)
