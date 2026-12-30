// Chrome export from the packaged paired-light journey on 3a33c16.
// Replace only the exact kit bytes to avoid duplicating the embedded mesh.
const assert=require('node:assert/strict')
const fs=require('node:fs')
const path=require('node:path')
const {gzipSync,gunzipSync}=require('node:zlib')
const {createHash}=require('node:crypto')
const kit=fs.readFileSync(path.join(__dirname,'../assets/temple/temple.glb'),'base64')
const file=path.join(__dirname,'browser-transfer.gz')
const digest='553b6cad3d6f6dfc1fc50a93ed58d957912bf47327fb220b8eadd6025214b9d4'
const check=buffer=>assert.equal(createHash('sha256').update(buffer).digest('hex'),digest)
if(process.argv[2]==='--pack'){
  const raw=fs.readFileSync(process.argv[3])
  check(raw)
  const small=raw.toString().replace(kit,'@TEMPLE@')
  assert(small.length<100000)
  fs.writeFileSync(file,gzipSync(small),{flag:'wx'})
}else{
  const small=gunzipSync(fs.readFileSync(file),{maxOutputLength:100000})
  const raw=Buffer.from(small.toString().replace('@TEMPLE@',kit))
  check(raw)
  fs.writeFileSync(process.argv[2],raw,{flag:'wx'})
}
