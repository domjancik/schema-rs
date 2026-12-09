"""Build a small, explicit public site and verified native release archives."""
import argparse, hashlib, io, json, pathlib, re, shutil, struct, tarfile, tempfile, tomllib, zipfile
from urllib.request import Request, urlopen
ROOT = pathlib.Path(__file__).resolve().parents[1]
PLATFORMS = {'linux-x64': ('x86_64', 62), 'linux-arm64': ('ARM64', 183)}

def digest(path): return hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()

def validate_elf(binary, platform):
    header = pathlib.Path(binary).read_bytes()[:64]
    if platform not in PLATFORMS or len(header) < 64 or header[:6] != b'\x7fELF\x02\x01' or struct.unpack('<H', header[18:20])[0] != PLATFORMS[platform][1]:
        raise ValueError('Expected a Linux 64-bit little-endian ELF for ' + platform)

def package_linux(binary, output, platform, commit, notices):
    binary, output, notices = map(pathlib.Path, (binary, output, notices))
    validate_elf(binary, platform)
    if not notices.is_dir() or not any(notices.iterdir()): raise ValueError('Dependency notices required')
    output.mkdir(parents=True, exist_ok=True)
    archive = output / ('Schema-s-' + platform + '.tar.gz')
    with tarfile.open(archive.with_suffix('.tmp'), 'w:gz') as tar:
        def add(source, name, executable=False):
            info = tar.gettarinfo(str(source), 'Schema-s/' + name)
            info.uid = info.gid = 0; info.uname = info.gname = ''; info.mode = 0o755 if executable else 0o644
            with open(source, 'rb') as content: tar.addfile(info, content)
        add(binary, 'schema-rs', True)
        add(ROOT/'scripts/publication/install.sh', 'install.sh', True)
        add(ROOT/'scripts/publication/install_linux.py', 'install_linux.py')
        add(ROOT/'docs/linux.md', 'README.md')
        add(ROOT/'LICENSE', 'LICENSE.txt')
        add(ROOT/'web/vendor/THREE-LICENSE.txt', 'THIRD_PARTY_NOTICES/three/LICENSE.txt')
        add(ROOT/'web/vendor/QR-LICENSES.txt', 'THIRD_PARTY_NOTICES/QR-LICENSES.txt')
        add(ROOT/'web/vendor/scene-three.mjs.LEGAL.txt', 'THIRD_PARTY_NOTICES/three/BUNDLE_NOTICES.txt')
        add(ROOT/'web/scene-assets/carpushit-provenance.json', 'SCENE_ASSET_PROVENANCE.json')
        for path in sorted(notices.rglob('*')):
            if path.is_file(): add(path, 'THIRD_PARTY_NOTICES/' + path.relative_to(notices).as_posix())
        metadata = json.dumps({'commit':commit,'platform':platform,'sha256':digest(binary)},indent=2).encode()
        import io
        info=tarfile.TarInfo('Schema-s/BUILD.json');info.size=len(metadata);info.mode=0o644;tar.addfile(info,io.BytesIO(metadata))
    archive.with_suffix('.tmp').replace(archive)
    return archive

def verify_macos_release(archive, commit):
    """Import only artifacts attested by the native signing/notarization job.

    The job and its artifact transport are trusted; this sidecar is not a substitute
    for codesign/notarytool. Do not accept arbitrary uploads as release artifacts.
    """
    import zipfile, plistlib
    archive=pathlib.Path(archive)
    if archive.name not in ['Schema-s-macos-universal.zip','Schema-s-macos-universal-unsigned.zip']: raise ValueError('Expected universal Mac release')
    try:
        proof=json.loads(archive.with_name(archive.name+'.release.json').read_text(encoding='utf8'))
        preview=archive.name.endswith('-unsigned.zip')
        valid_distribution=(proof.get('distribution')=='unsigned-preview' and proof.get('signing')=='ad-hoc' and proof.get('notarized') is False) if preview else proof.get('notarized') is True
        if (not valid_distribution or proof.get('commit') != commit or
            proof.get('platform') != 'macos-universal' or proof.get('filename') != archive.name or
            proof.get('sha256') != digest(archive) or proof.get('bytes') != archive.stat().st_size):
            raise ValueError('Mac release attestation mismatch')
        with zipfile.ZipFile(archive) as z:
            metadata=json.loads(z.read('Schema-s.app/Contents/Resources/BUILD.json'))
            info=plistlib.loads(z.read('Schema-s.app/Contents/Info.plist'))
            if preview and any(metadata.get(key)!=proof.get(key) for key in ['distribution','signing','notarized']): raise ValueError('Unsigned Mac preview metadata mismatch')
            if metadata.get('commit') != commit or metadata.get('platform') != 'macos-universal' or info.get('CFBundleIdentifier') != 'tools.scenic.schema-s':
                raise ValueError('Mac bundle metadata mismatch')
    except (OSError, KeyError, json.JSONDecodeError, zipfile.BadZipFile, plistlib.InvalidFileException) as error:
        raise ValueError('Native notarized Mac release and attestation required') from error
    return {key:proof[key] for key in ['filename','sha256','bytes','notarized','distribution','signing','commit'] if key in proof}

def add_macos_release(downloads, archive, commit):
    """Update one platform without relabeling older native artifacts as a new build."""
    downloads=pathlib.Path(downloads);archive=pathlib.Path(archive)
    metadata=verify_macos_release(archive,commit)
    manifest=json.loads((downloads/'latest.json').read_text(encoding='utf8'))
    for entry in manifest.get('platforms',{}).values():
        file=downloads/entry['filename']
        if file.stat().st_size!=entry['bytes'] or digest(file)!=entry['sha256']: raise ValueError('Existing release checksum mismatch')
    destination=downloads/archive.name
    if archive.resolve()!=destination.resolve():shutil.copyfile(archive,destination)
    manifest.setdefault('platforms',{})['macos-universal']=metadata
    checksum=''.join(f"{entry['sha256']}  {entry['filename']}\n" for entry in manifest['platforms'].values())
    if (downloads/'install.sh').is_file():checksum+=digest(downloads/'install.sh')+'  install.sh\n'
    (downloads/'SHA256SUMS.txt').write_text(checksum,encoding='utf8')
    pending=downloads/'latest.json.tmp';pending.write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf8');pending.replace(downloads/'latest.json')
    return manifest

def install_browser(destination, browser):
    browser=pathlib.Path(browser).resolve();destination=pathlib.Path(destination)
    manifest=json.loads((browser/'browser-build.json').read_text(encoding='utf8'))
    if manifest.get('version') != 1: raise ValueError('Unknown browser artifact version')
    preserved={'index.html','welcome.html','landing.js','landing.css','vercel.json','landing-files.json','verify-landing.mjs'}
    verified=[]
    for name,expected in manifest['files'].items():
        relative=pathlib.PurePosixPath(name)
        if relative.is_absolute() or any(part.startswith('.') for part in relative.parts) or relative.parts[0]=='downloads': raise ValueError('Invalid browser artifact path')
        source=browser.joinpath(*relative.parts)
        if source.is_symlink() or not source.resolve().is_relative_to(browser) or digest(source)!=expected: raise ValueError('Browser artifact checksum mismatch')
        if name not in preserved: verified.append((name,source))
    for name,source in verified:
        target=destination/name;target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(source,target)
    manifest['files']={name:manifest['files'][name] for name,_ in verified}
    (destination/'browser-build.json').write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf8')

def install_wled_plugin(destination, package):
    """Publish the verified browser module and its matching separately licensed archive."""
    destination, package = map(pathlib.Path, (destination, package))
    if package.stat().st_size > 32 * 1024 * 1024:
        raise ValueError('WLED plugin archive is too large')
    with zipfile.ZipFile(package) as archive:
        entries = archive.infolist()
        if len(entries) > 256 or sum(info.file_size for info in entries) > 64 * 1024 * 1024:
            raise ValueError('WLED plugin archive exceeds the file or data limit')
        build_bytes = archive.read('build.json')
        build = json.loads(build_bytes)
        commit = build.get('source_commit', '')
        if (build.get('format'), build.get('protocol'), build.get('id'), build.get('effect_count')) != (1, 1, 'wled', 214) or not re.fullmatch('[0-9a-f]{40}', commit):
            raise ValueError('A complete 214-mode WLED build is required')
        proof = build.get('files')
        if not isinstance(proof, dict) or set(proof) | {'build.json'} != {info.filename for info in entries} or len(entries) != len(proof) + 1:
            raise ValueError('WLED plugin archive does not match its file list')

        source_path = f'source/wled-effect-{commit[:12]}.zip'
        required = {'plugin.json', 'browser/wled-effect.wasm', 'LICENSE', 'NOTICE', source_path}
        if not required <= proof.keys():
            raise ValueError('WLED plugin is missing its module, source or notices')

        files = {}
        for name, metadata in proof.items():
            if name not in required and not re.fullmatch(
                r'(native/[a-z0-9_-]+/schema-wled-effect-runner(?:\.exe)?|THIRD_PARTY_NOTICES/(?:dependencies/[\w.-]+/)?[\w.-]+)', name
            ):
                raise ValueError('Unrecognized WLED plugin file name')
            data = archive.read(name)
            if len(data) != metadata.get('bytes') or hashlib.sha256(data).hexdigest() != metadata.get('sha256'):
                raise ValueError('WLED plugin archive checksum mismatch')
            if name in required:
                files[name] = data

        manifest = json.loads(files['plugin.json'])
        components = manifest['components']
        actual = [mode['upstream_id'] for mode in components[0]['effect_modes'].values()]
        expected = set(range(220)) - {53, 77, 142, 169, 170, 171}
        if (manifest.get('id') != 'wled' or manifest.get('version') != build.get('version')
            or len(components) != 1 or components[0]['name'] != 'WLED'
            or len(actual) != len(expected) or set(actual) != expected):
            raise ValueError('WLED plugin manifest differs from the in-scope effect registry')
        if files['browser/wled-effect.wasm'][:8] != b'\0asm\x01\0\0\0':
            raise ValueError('Expected a WLED WebAssembly module')
        with zipfile.ZipFile(io.BytesIO(files[source_path])) as source:
            if source.comment.decode('ascii') != commit or not {'Cargo.lock', 'LICENSE', 'src/lib.rs'} <= set(source.namelist()):
                raise ValueError('WLED plugin source does not match its build')

    root = destination / 'plugins' / 'wled'
    root.mkdir(parents=True, exist_ok=True)
    for name in ['plugin.json', 'browser/wled-effect.wasm', 'LICENSE', 'NOTICE', source_path]:
        (root / pathlib.PurePosixPath(name).name).write_bytes(files[name])
    shutil.copyfile(package, root / 'wled-effect.zip')
    (root / 'build.json').write_bytes(build_bytes)
    config = {'protocol': 1, 'extensions': [{
        'id': 'wled',
        'url': '/plugins/wled/wled-effect.wasm',
        'sha256': proof['browser/wled-effect.wasm']['sha256'],
        'manifest_url': '/plugins/wled/plugin.json',
        'manifest_sha256': proof['plugin.json']['sha256'],
    }]}
    (destination / 'pixel-extensions.json').write_text(json.dumps(config, indent=2) + '\n', encoding='utf8')


def fetch_wled_release(lock, destination):
    """Carry the separately published package into subsequent core releases."""
    proof = json.loads(lock.read_bytes())
    expected = proof['sha256']
    size = proof['bytes']
    if not re.fullmatch('[0-9a-f]{64}', expected) or not isinstance(size, int) or not 0 < size <= 16 * 1024 * 1024:
        raise ValueError('Invalid WLED release pin')
    request = Request('https://schema-s.vercel.app/plugins/wled/wled-effect.zip',
                      headers={'Cache-Control': 'no-cache'})
    with urlopen(request, timeout=45) as response:
        package = response.read(size + 1)
    if len(package) != size or hashlib.sha256(package).hexdigest() != expected:
        raise ValueError('Published WLED package checksum mismatch')
    destination.write_bytes(package)


def export_site(destination, downloads, browser=None, wled_plugin=None):
    destination, downloads = map(pathlib.Path, (destination, downloads))
    destination.mkdir(parents=True, exist_ok=True)
    html=(ROOT/'web/welcome.html').read_text(encoding='utf8')
    html=html.replace('href="/?view=studio"','href="/connect?view=studio"').replace('href="/mobile"','href="/connect?view=mobile"')
    html=html.replace('<script defer src="/install-ui.js"></script>','')
    html=html.replace('<link rel="manifest" href="/app.webmanifest">','')
    html=html.replace('<button class="button" data-install>Install on your phone</button>','<a class="button" href="/connect?view=mobile">Install on your phone</a>')
    html=html.replace('/downloads/SHA256SUMS.txt','/downloads/SHA256SUMS.txt')
    (destination/'index.html').write_text(html,encoding='utf8')
    for name in ['landing.css','landing.js','favicon.ico','app-icon-192.png','app-icon-512.png']:
        shutil.copyfile(ROOT/'web'/name,destination/name)
    for name in ['servers-core.js','servers-ui.js','servers.css','app-updates.js','interface.css']:
        shutil.copyfile(ROOT/'web'/name,destination/name)
    (destination/'vendor').mkdir(exist_ok=True)
    for name in ['qrcode.js','jsQR.js','QR-LICENSES.txt','QR-VERSIONS.json']:
        shutil.copyfile(ROOT/'web/vendor'/name,destination/'vendor'/name)
    for name in ['connect.html','connect.js']:
        shutil.copyfile(ROOT/'scripts/publication'/name,destination/name)
    target=destination/'downloads';target.mkdir(exist_ok=True)
    manifest=json.loads((downloads/'latest.json').read_text(encoding='utf8')) if (downloads/'latest.json').is_file() else {}
    mac=manifest.get('platforms',{}).get('macos-universal',{})
    for path in downloads.iterdir():
        if path.name in ['Schema-s-macos-universal.zip','Schema-s-macos-universal-unsigned.zip'] and (mac.get('filename') != path.name or not (mac.get('notarized') is True or mac.get('distribution')=='unsigned-preview' and mac.get('signing')=='ad-hoc' and mac.get('notarized') is False) or mac.get('sha256') != digest(path)): continue
        if path.is_file() and (path.name in {'latest.json','SHA256SUMS.txt','install.sh','Schema-s-Windows-x64.zip','Schema-s-linux-x64.tar.gz','Schema-s-linux-arm64.tar.gz','Schema-s-macos-universal.zip','Schema-s-macos-universal-unsigned.zip'}): shutil.copyfile(path,target/path.name)
    for name in ('vercel.json', 'landing-files.json', 'verify-landing.mjs'):
        shutil.copyfile(ROOT/'scripts/publication'/name, destination/name)
    shutil.copyfile(ROOT/'docs/linux.md',destination/'linux.txt')
    shutil.copyfile(ROOT/'docs/macos.md',destination/'macos.txt')
    if wled_plugin and not browser:
        raise ValueError("The hosted WLED plugin requires a browser app")
    if browser:
        install_browser(destination,browser)
        commit=json.loads((pathlib.Path(browser)/'browser-build.json').read_text())['source_commit']
        connect=destination/'connect.html'
        html=connect.read_text(encoding='utf8').replace('<html ','<html data-app-host="browser" ',1)
        html=html.replace('</head>','<meta name="schema-app-build" content="'+commit+'"></head>',1)
        connect.write_text(html,encoding='utf8')
    lock = ROOT / 'scripts/publication/wled-release.json'
    if wled_plugin:
        if lock.is_file() and digest(wled_plugin) != json.loads(lock.read_bytes())['sha256']:
            raise ValueError('WLED package differs from the release pin')
        install_wled_plugin(destination, wled_plugin)
    elif browser:
        if lock.is_file():
            with tempfile.TemporaryDirectory(prefix='schema-wled-release-') as directory:
                package = pathlib.Path(directory) / 'wled-effect.zip'
                fetch_wled_release(lock, package)
                install_wled_plugin(destination, package)


def main():
    p=argparse.ArgumentParser();p.add_argument('--browser',type=pathlib.Path);p.add_argument('--wled-plugin',type=pathlib.Path);p.add_argument('--linux-x64',type=pathlib.Path,required=True);p.add_argument('--linux-arm64',type=pathlib.Path,required=True);p.add_argument('--macos',type=pathlib.Path);p.add_argument('--windows',type=pathlib.Path,required=True);p.add_argument('--notices',type=pathlib.Path,required=True);p.add_argument('--commit',required=True);p.add_argument('--output',type=pathlib.Path,default=ROOT/'target/publication/downloads');p.add_argument('--site',type=pathlib.Path,default=ROOT/'target/publication/site');a=p.parse_args()
    if not __import__('re').fullmatch('[0-9a-f]{7,40}',a.commit): raise ValueError('Source commit required')
    a.output.mkdir(parents=True,exist_ok=True)
    version=tomllib.loads((ROOT/'Cargo.toml').read_text())['package']['version']+'-preview'
    artifacts={}
    for platform,binary in [('linux-x64',a.linux_x64),('linux-arm64',a.linux_arm64)]:
        file=package_linux(binary,a.output,platform,a.commit,a.notices)
        artifacts[platform]={'filename':file.name,'sha256':digest(file),'bytes':file.stat().st_size}
    with __import__('zipfile').ZipFile(a.windows) as z:
        if 'Schema-s/schema-rs.exe' not in z.namelist(): raise ValueError('Invalid Windows package')
    windows=a.output/'Schema-s-Windows-x64.zip';shutil.copyfile(a.windows,windows)
    artifacts['windows-x64']={'filename':windows.name,'sha256':digest(windows),'bytes':windows.stat().st_size}
    if a.macos:
        artifacts['macos-universal']=verify_macos_release(a.macos,a.commit)
        shutil.copyfile(a.macos,a.output/a.macos.name)
    shutil.copyfile(ROOT/'scripts/publication/bootstrap.sh',a.output/'install.sh')
    manifest={'available':True,'version':version,'commit':a.commit,**artifacts['windows-x64'],'platforms':artifacts}
    (a.output/'latest.json').write_text(json.dumps(manifest,indent=2)+'\n',encoding='utf8')
    (a.output/'SHA256SUMS.txt').write_text(''.join(f"{v['sha256']}  {v['filename']}\n" for v in artifacts.values())+digest(a.output/'install.sh')+'  install.sh\n',encoding='utf8')
    export_site(a.site,a.output,a.browser,a.wled_plugin)
    print(json.dumps(manifest,indent=2))
if __name__=='__main__':main()
