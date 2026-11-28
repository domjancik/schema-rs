"""Verify routed output UI on a disposable loopback host with live output disabled."""
import argparse, json, os, pathlib, shutil, socket, subprocess, tempfile, time, urllib.request
parser=argparse.ArgumentParser();parser.add_argument('--binary',type=pathlib.Path,required=True);parser.add_argument('--test',action='append',choices=['output-panel','artnet-routing','driver-ranges']);args=parser.parse_args()
port=6993
with socket.socket() as probe:
    if probe.connect_ex(('127.0.0.1',port))==0:raise SystemExit('Test port is occupied')
with tempfile.TemporaryDirectory(prefix='schema-artnet-routing-') as folder:
    root=pathlib.Path(folder);exe=root/args.binary.name;shutil.copy2(args.binary,exe)
    env=os.environ.copy();env.pop('SCHEMA_TOKEN',None);env['SCHEMA_URL']=f'http://127.0.0.1:{port}'
    stop=root/'stop';log=(root/'server.log').open('w')
    proc=subprocess.Popen([str(exe),'serve','--bind',f'127.0.0.1:{port}','--project',str(root/'project'),'--shutdown-file',str(stop)],env=env,stdout=log,stderr=log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
    try:
        for attempt in range(100):
            try:
                data=json.load(urllib.request.urlopen(env['SCHEMA_URL']+'/api/state',timeout=1))
                assert not data['project']['output']['enabled'];break
            except Exception:
                if proc.poll() is not None:raise RuntimeError('Disposable server exited')
                time.sleep(.1)
        else:raise RuntimeError('Disposable server failed to start')
        for name in args.test or ['output-panel','artnet-routing']:
            subprocess.run(['node','tests/'+name+'-browser.cjs'],env=env,check=True,timeout=120)
    finally:
        stop.write_text('stop');proc.wait(timeout=20);log.close()
