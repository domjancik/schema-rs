// Change only the Temple Builder test alias. No writes without --apply.
import {execFileSync} from 'node:child_process'
import {createHash} from 'node:crypto'
import {readFileSync,readdirSync} from 'node:fs'
import {join,resolve} from 'node:path'
import {pathToFileURL} from 'node:url'
import {setTimeout as delay} from 'node:timers/promises'
import {checkMain} from '../../../docs/coordination/check-main.mjs'

const project='schema-temple-builder'
const preview=project+'-studio-preview.vercel.app'
const production=project+'.vercel.app'
const json=file=>JSON.parse(readFileSync(file,'utf8'))
const check=(ok,message)=>{if(!ok)throw Error(message)}
const same=(a,b)=>['version','commit','engine','channel','artifact','wasm'].every(k=>a[k]===b[k])

export function record(dir){
  const r=json(join(dir,'deployment.json'))
  const site=join(dir,'site')
  check(r.project===project && r.channel==='preview' && /^[a-f0-9]{40}$/.test(r.commit)
    && r.engine===r.commit && /^dpl_[A-Za-z0-9]+$/.test(r.id)
    && /^https:\/\/schema-temple-builder-[a-z0-9]+-domjanciks-projects\.vercel\.app$/.test(r.url)
    && same(r,json(join(site,'version.json'))),'Expected a matching Temple preview record and site')
  // site.mjs computes this before writing version.json.
  const hash=createHash('sha256')
  for(const name of readdirSync(site).sort()){
    if(name==='version.json')continue
    const bytes=readFileSync(join(site,name))
    hash.update(name+'\0').update(createHash('sha256').update(bytes).digest())
  }
  check(hash.digest('hex')===r.artifact &&
    createHash('sha256').update(readFileSync(join(site,'studio_bg.wasm'))).digest('hex')===r.wasm &&
    /^\d+\.\d+\.\d+-preview\+/.test(r.version) &&
    r.version.endsWith('+'+r.commit.slice(0,12)+'.'+r.artifact.slice(0,12)),
    'The packaged site no longer matches its build record')
  return r
}

export async function switchPreview(from,to,host,apply=false){
  check(from.id!==to.id && from.version!==to.version,'Choose two distinct deployments')
  const verify=(deployment,r)=>{
    check(deployment.name===project && deployment.projectId===host.projectId &&
      deployment.readyState==='READY' && deployment.target===null &&
      deployment.id===r.id && deployment.url===new URL(r.url).hostname &&
      deployment.meta?.studioCommit===r.commit && deployment.meta?.studioVersion===r.version,
      'Preview identity, environment or revision changed. Check the deployment before proceeding.')
  }
  const live=host.inspect(production)
  check(live.name===project && live.projectId===host.projectId && live.target==='production'
    && live.id && live.id!==to.id && live.id!==from.id,'Unexpected production deployment')
  verify(host.inspect(preview),from)
  verify(host.inspect(to.id),to)
  check(same(await host.version(),from),'Public preview version differs from the expected source')
  if(!apply)return 'Verified only. No alias was changed.'
  host.checkMain(to.commit)
  // Re-read after the network checks. The alias API has no compare-and-swap.
  verify(host.inspect(preview),from)
  host.assign(to.id,preview)
  check(host.inspect(production).id===live.id,'Production changed concurrently. Check both aliases.')
  verify(host.inspect(preview),to)
  for(let attempt=0;attempt<8;attempt++){
    if(same(await host.version(),to))return 'Verified public preview '+to.version
    await delay(1500)
  }
  throw Error('Alias assigned but public version did not converge. Inspect before retrying.')
}

if(process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href){
  const [linked,source,destination,flag,...extra]=process.argv.slice(2)
  check(destination && !extra.length && (flag===undefined||flag==='--apply'),
    'Usage: node release/switch-preview.mjs linked-directory current-build target-build [--apply]')
  const link=json(resolve(linked,'.vercel/project.json'))
  check(link.projectName===project && link.projectId?.startsWith('prj_') && link.orgId,'Wrong Vercel project')
  const cli=process.env.VERCEL_CLI && resolve(process.env.VERCEL_CLI)
  function run(args){
    return execFileSync(cli?process.execPath:'vercel',cli?[cli,...args]:args,
      {cwd:resolve(linked),stdio:['ignore','pipe','inherit'],encoding:'utf8',timeout:45000,maxBuffer:4e6})
  }
  const from=record(source),to=record(destination)
  console.log(preview,from.version,'->',to.version)
  console.log(await switchPreview(from,to,{
    projectId:link.projectId,
    checkMain,
    inspect:id=>JSON.parse(run(['api','/v13/deployments/'+id,'--method','GET'])),
    assign:(id,alias)=>run(['alias','set',id,alias]),
    version:async()=>{
      const res=await fetch('https://'+preview+'/version.json',{redirect:'error',cache:'no-store',signal:AbortSignal.timeout(15000)})
      check(res.ok,'Public preview metadata unavailable')
      return res.json()
    }
  },flag==='--apply'))
}
