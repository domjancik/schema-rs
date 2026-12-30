// Consume only the synthetic project archives. The executable comes from the
// local checkout, built without embedded Temple assets.
const fs=require('node:fs')
const path=require('node:path')
const os=require('node:os')
const {execFileSync}=require('node:child_process')
const [directory,binary]=process.argv.slice(2)
if(!directory||!binary)throw Error('Expected the handoff directory and local Studio executable')
const failed=[]
for(const platform of ['windows-x64','macos-arm64','linux-x64']){
  const file=path.resolve(directory,'handoff-'+platform,platform+'.schema.json')
  console.log('Reading',platform)
  if(!fs.statSync(file,{throwIfNoEntry:false})?.size){
    console.error('Missing or empty project for',platform)
    failed.push(platform)
    continue
  }
  const env={...process.env,ATELIER_CAPTURE:'1'}
  for(const key of Object.keys(env))if(key.startsWith('STUDIO_TEST_'))delete env[key]
  env.STUDIO_TEST_HANDOFF_INPUT=file
  const cwd=fs.mkdtempSync(path.join(os.tmpdir(),'studio-receiver-'))
  try{
    const output=execFileSync(path.resolve(binary),['--check-workspace'],{cwd,env,encoding:'utf8',timeout:120000})
    process.stdout.write(output)
    if(!output.includes('Offline handoff OK'))throw Error('Receiver did not verify the project')
  }catch(error){
    console.error(platform,error.message)
    failed.push(platform)
  }finally{
    fs.rmSync(cwd,{recursive:true,force:true,maxRetries:3})
  }
}
if(failed.length){
  console.error('Handoff verification incomplete for',failed.join(', '))
  process.exitCode=1
}
