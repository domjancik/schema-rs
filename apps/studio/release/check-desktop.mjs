// Run inside the extraction directory. Only release inputs belong in the package.
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
import {lstatSync,readFileSync,readdirSync} from 'node:fs'
import {join} from 'node:path'
import {execFileSync} from 'node:child_process'

const {PLATFORM, GITHUB_SHA, GITHUB_REF_NAME}=process.env
assert.match(GITHUB_SHA,/^[0-9a-f]{40}$/)
assert.ok(GITHUB_REF_NAME)
assert.ok(['windows-x64','linux-x64','macos-arm64'].includes(PLATFORM))
const windows=PLATFORM==='windows-x64'
const binary=windows?'Schema-Studio.exe':'Schema-Studio'
const root='Schema-Studio'
const expected=[binary,'README.md','START.txt','BUILD.txt','icons-license.txt',
  'inter-license.txt','schema-rs-license.txt','space-grotesk-license.txt']
const pilot=process.env.SCHEMA_CAPTURE_REVISION
const suffix=windows?'cmd':PLATFORM==='macos-arm64'?'command':'sh'
if(pilot)expected.push('Open Temple.'+suffix,'Open Builder.'+suffix)
assert.deepEqual(readdirSync('.'),[root])
assert.ok(lstatSync(root).isDirectory())
assert.deepEqual(readdirSync(root).sort(),expected.sort())
for(const name of expected){
  const stat=lstatSync(join(root,name))
  assert.ok(stat.isFile()&&stat.size>0,name)
}
const read=name=>readFileSync(join(root,name),'utf8').replaceAll('\r\n','\n')
if(pilot){
  assert.equal(pilot,GITHUB_SHA)
  const version=execFileSync(join(root,binary),['--version'],{encoding:'utf8'}).trim()
  assert.ok(version.endsWith(' capture-preview '+GITHUB_SHA))
  assert.match(read('START.txt'),/cannot send local lighting output/)
  for(const [title,mode] of [['Temple','temple'],['Builder','build']]){
    const name='Open '+title+'.'+suffix
    const entry=windows?'@echo off\n"%~dp0Schema-Studio.exe"':'#!/bin/sh\nexec "$(dirname "$0")/Schema-Studio"'
    assert.equal(read(name),entry+' --workspace='+mode+'\n')
    if(!windows)assert.ok(lstatSync(join(root,name)).mode&0o111)
  }
}
assert.equal(read('BUILD.txt'),[
  'Schéma Studio '+GITHUB_REF_NAME,'Commit '+GITHUB_SHA,'Platform '+PLATFORM,'Engine '+GITHUB_SHA,''
].join('\n'))
for(const arg of ['--workspace=build','--workspace=temple','--check-workspace'])
  assert.ok(read('START.txt').includes(binary+' '+arg))
const archive=root+'-'+PLATFORM+(windows?'.zip':'.tar.gz')
const digest=file=>createHash('sha256').update(readFileSync(file)).digest('hex')
assert.equal(digest(join(root,binary)),digest(join('..',root,binary)))
console.log('Verified desktop archive',archive,GITHUB_SHA,digest(join('..','dist',archive)))
