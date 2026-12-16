"""Public release boundaries: only verified binaries and explicit public inputs."""
import importlib.util,json,pathlib,tarfile,tempfile,unittest,sys
ROOT=pathlib.Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('public_release',ROOT/'scripts/build_public_release.py')
release=importlib.util.module_from_spec(spec);sys.modules[spec.name]=release;spec.loader.exec_module(release)
class PublicRelease(unittest.TestCase):
 def test_wrong_architecture_is_rejected_before_packaging(self):
  with tempfile.TemporaryDirectory() as t:
   p=pathlib.Path(t)/'binary';p.write_bytes(b'MZ'+bytes(100))
   with self.assertRaises(ValueError):release.validate_elf(p,'linux-arm64')
 def test_linux_archive_and_manifest_are_complete_and_public_only(self):
  with tempfile.TemporaryDirectory() as t:
   root=pathlib.Path(t);binary=root/'schema-rs';data=bytearray(64);data[:6]=b'\x7fELF\x02\x01';data[18:20]=(183).to_bytes(2,'little');binary.write_bytes(data)
   notices=root/'notices';notices.mkdir();(notices/'LICENSE').write_text('test notice')
   archive=release.package_linux(binary,root/'out','linux-arm64','abc1234',notices)
   with tarfile.open(archive) as tar:
    names=tar.getnames();self.assertIn('Schema-s/schema-rs',names);self.assertIn('Schema-s/install.sh',names)
    self.assertFalse(any('.session' in n or 'access.json' in n or 'schema-project' in n for n in names))
    self.assertEqual(tar.getmember('Schema-s/schema-rs').mode,0o755)
 def test_site_export_does_not_publish_a_nonexistent_engine(self):
  with tempfile.TemporaryDirectory() as t:
   root=pathlib.Path(t);downloads=root/'downloads';downloads.mkdir();(downloads/'latest.json').write_text('{}');(downloads/'private.json').write_text('must never publish');(downloads/'Schema-s-macos-universal.zip').write_bytes(b'unsigned stale build')
   release.export_site(root/'site',downloads)
   html=(root/'site/index.html').read_text(encoding='utf8')
   self.assertIn('/connect?view=studio',html);self.assertNotIn('href="/?view=studio"',html)
   self.assertFalse((root/'site/downloads/Schema-s-macos-universal.zip').exists());self.assertFalse((root/'site/downloads/private.json').exists());self.assertFalse((root/'site/app.js').exists());self.assertFalse((root/'site/schema-project').exists())
 def test_studio_only_upload_cannot_replace_the_landing(self):
  import subprocess
  with tempfile.TemporaryDirectory() as temp:
   root=pathlib.Path(temp); downloads=root/'downloads'; downloads.mkdir()
   site=root/'site'; release.export_site(site,downloads)
   command=json.loads((site/'vercel.json').read_bytes())['buildCommand']
   self.assertEqual(command,'node verify-landing.mjs')
   check=subprocess.run(command.split(),cwd=site,capture_output=True,text=True)
   self.assertNotEqual(check.returncode,0)
   for name in ('showcase.css','scene-worker.js','index.html'):
    self.assertIn(name,check.stderr)
 def test_hero_rejects_overlapping_worker_policy_before_publication(self):
  import subprocess,shutil
  with tempfile.TemporaryDirectory() as temp:
   site=pathlib.Path(temp)
   shutil.copyfile(ROOT/'scripts/publication/verify-landing.mjs',site/'verify-landing.mjs')
   (site/'landing-files.json').write_text('{}')
   config=json.loads((ROOT/'scripts/publication/vercel.json').read_bytes())
   config['headers'].append({'source':'/(.*)','headers':[{'key':'Content-Security-Policy','value':"script-src 'self'"}]})
   (site/'vercel.json').write_text(json.dumps(config))
   check=subprocess.run(['node','verify-landing.mjs'],cwd=site,capture_output=True,text=True)
   self.assertNotEqual(check.returncode,0)
   self.assertIn('WASM-enabled CSP for /scene-worker.js',check.stderr)
 def test_mac_public_import_requires_notarized_matching_commit_and_hash(self):
  import zipfile,hashlib,plistlib
  with tempfile.TemporaryDirectory() as t:
   root=pathlib.Path(t);archive=root/'Schema-s-macos-universal.zip'
   with zipfile.ZipFile(archive,'w') as z:
    z.writestr('Schema-s.app/Contents/Resources/BUILD.json',json.dumps({'commit':'abc1234','platform':'macos-universal'}))
    z.writestr('Schema-s.app/Contents/Info.plist',plistlib.dumps({'CFBundleIdentifier':'tools.scenic.schema-s'}))
   with self.assertRaises(ValueError):release.verify_macos_release(archive,'abc1234')
   proof={'commit':'abc1234','platform':'macos-universal','notarized':True,'sha256':hashlib.sha256(archive.read_bytes()).hexdigest(),'bytes':archive.stat().st_size,'filename':archive.name}
   sidecar=root/(archive.name+'.release.json');sidecar.write_text(json.dumps(proof))
   self.assertEqual(release.verify_macos_release(archive,'abc1234')['filename'],archive.name)
   with self.assertRaises(ValueError):release.verify_macos_release(archive,'def5678')
   proof['notarized']=False;sidecar.write_text(json.dumps(proof))
   with self.assertRaises(ValueError):release.verify_macos_release(archive,'abc1234')
   proof['notarized']=True;proof['sha256']='0'*64;sidecar.write_text(json.dumps(proof))
   with self.assertRaises(ValueError):release.verify_macos_release(archive,'abc1234')
 def test_unsigned_mac_preview_requires_explicit_label_and_matching_metadata(self):
  import zipfile,hashlib,plistlib
  with tempfile.TemporaryDirectory() as t:
   root=pathlib.Path(t);archive=root/'Schema-s-macos-universal-unsigned.zip'
   metadata={'commit':'abc1234','platform':'macos-universal','distribution':'unsigned-preview','signing':'ad-hoc','notarized':False}
   with zipfile.ZipFile(archive,'w') as z:
    z.writestr('Schema-s.app/Contents/Resources/BUILD.json',json.dumps(metadata))
    z.writestr('Schema-s.app/Contents/Info.plist',plistlib.dumps({'CFBundleIdentifier':'tools.scenic.schema-s'}))
   proof={**metadata,'sha256':hashlib.sha256(archive.read_bytes()).hexdigest(),'bytes':archive.stat().st_size,'filename':archive.name}
   sidecar=root/(archive.name+'.release.json');sidecar.write_text(json.dumps(proof))
   result=release.verify_macos_release(archive,'abc1234');self.assertEqual(result['signing'],'ad-hoc');self.assertFalse(result['notarized'])
   downloads=root/'downloads';downloads.mkdir();windows=downloads/'Schema-s-Windows-x64.zip';windows.write_bytes(b'existing native release');old={'filename':windows.name,'sha256':hashlib.sha256(windows.read_bytes()).hexdigest(),'bytes':windows.stat().st_size}
   (downloads/'latest.json').write_text(json.dumps({'available':True,'commit':'old1234','platforms':{'windows-x64':old},**old}));(downloads/'install.sh').write_text('# installer')
   release.add_macos_release(downloads,archive,'abc1234')
   updated=json.loads((downloads/'latest.json').read_text());self.assertEqual(updated['commit'],'old1234');self.assertEqual(updated['platforms']['windows-x64'],old);self.assertEqual(updated['platforms']['macos-universal']['commit'],'abc1234')
   proof['distribution']='release';sidecar.write_text(json.dumps(proof))
   with self.assertRaises(ValueError):release.verify_macos_release(archive,'abc1234')
 def test_browser_publication_verifies_artifacts_before_copying_and_preserves_landing(self):
  import hashlib
  with tempfile.TemporaryDirectory() as t:
   p=pathlib.Path(t);browser=p/'browser';browser.mkdir();site=p/'site';site.mkdir();(site/'index.html').write_text('landing')
   (browser/'studio.html').write_text('studio');(browser/'index.html').write_text('editor')
   files={name:hashlib.sha256((browser/name).read_bytes()).hexdigest() for name in ['studio.html','index.html']}
   (browser/'browser-build.json').write_text(json.dumps({'version':1,'files':files}))
   release.install_browser(site,browser);self.assertEqual((site/'index.html').read_text(),'landing');self.assertEqual((site/'studio.html').read_text(),'studio');self.assertNotIn('index.html',json.loads((site/'browser-build.json').read_text())['files'])
   (browser/'studio.html').write_text('tampered')
   with self.assertRaises(ValueError):release.install_browser(site,browser)
 def test_wled_publication_requires_the_full_catalog_and_verified_source(self):
  import hashlib,io,zipfile
  with tempfile.TemporaryDirectory() as t:
   root=pathlib.Path(t)
   site=root/'site'
   selection=set(range(220))-{53,77,142,169,170,171}
   def package(name, ids, tampered=False):
    commit='a'*40
    modes={str(effect):{'upstream_id':effect} for effect in ids}
    source=io.BytesIO()
    with zipfile.ZipFile(source,'w') as git_archive:
     git_archive.comment=commit.encode()
     for filename in ['Cargo.lock','LICENSE','src/lib.rs']: git_archive.writestr(filename,'test')
    entries={
     'plugin.json':json.dumps({'id':'wled','version':'1','components':[{'name':'WLED','effect_modes':modes}]}).encode(),
     'browser/wled-effect.wasm':b'\0asm\x01\0\0\0',
     'LICENSE':b'EUPL',
     'NOTICE':b'test',
     f'source/wled-effect-{commit[:12]}.zip':source.getvalue(),
    }
    files={key:{'bytes':len(data),'sha256':hashlib.sha256(data).hexdigest()} for key,data in entries.items()}
    build={'format':1,'protocol':1,'effect_count':len(ids),'source_commit':commit,'id':'wled','version':'1','files':files}
    path=root/name
    with zipfile.ZipFile(path,'w') as archive:
     archive.writestr('build.json',json.dumps(build))
     for key,value in entries.items(): archive.writestr(key,value+b'changed' if tampered and key=='NOTICE' else value)
    return path
   with self.assertRaises(ValueError):release.install_wled_plugin(site,package('incomplete.zip',selection-{1}))
   with self.assertRaises(ValueError):release.install_wled_plugin(site,package('tampered.zip',selection,True))
   self.assertFalse(site.exists())
   candidate=package('full.zip',selection)
   release.install_wled_plugin(site,candidate)
   config=json.loads((site/'pixel-extensions.json').read_text())['extensions'][0]
   self.assertEqual(config['id'],'wled')
   self.assertEqual(config['sha256'],release.digest(site/'plugins/wled/wled-effect.wasm'))
   self.assertEqual((site/'plugins/wled/wled-effect.zip').read_bytes(),candidate.read_bytes())
 def test_published_wled_package_is_reused_only_at_the_pinned_digest(self):
  import hashlib,io
  from unittest.mock import patch
  with tempfile.TemporaryDirectory() as t:
   root=pathlib.Path(t)
   lock=root/'wled-release.json'
   dest=root/'wled-effect.zip'
   payload=b'signed-off release'
   lock.write_text(json.dumps({'sha256':hashlib.sha256(payload).hexdigest(),'bytes':len(payload)}))
   with patch.object(release, 'urlopen', return_value=io.BytesIO(payload)) as fetch:
    release.fetch_wled_release(lock,dest)
    self.assertEqual(dest.read_bytes(),payload)
    self.assertEqual(fetch.call_args.args[0].full_url,'https://schema-s.vercel.app/plugins/wled/wled-effect.zip')
   with patch.object(release,'urlopen',return_value=io.BytesIO(b'x'*len(payload))):
    with self.assertRaisesRegex(ValueError,'checksum'):
     release.fetch_wled_release(lock,dest)
if __name__=='__main__':unittest.main()
