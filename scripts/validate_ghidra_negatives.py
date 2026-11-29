"""Real client failure paths; does not simulate a successful Ghidra server."""
import argparse
import json
from pathlib import Path
import socket
import subprocess
import sys

ROOT=Path(__file__).resolve().parents[1]
if not __debug__:raise RuntimeError('run acceptance without -O')
parser=argparse.ArgumentParser()
parser.add_argument('--python',type=Path,required=True)
parser.add_argument('--thanos',type=Path,required=True)
parser.add_argument('--output',type=Path,required=True)
args=parser.parse_args();root=args.output.resolve();root.mkdir()
source=ROOT/'fixtures/fixture.trace';bad=root/'bad.trace'
value=json.loads(source.read_text());value['payload']['events'][0]['thread']=999
bad.write_text(json.dumps(value))
with socket.socket() as s:
    s.bind(('127.0.0.1',0));port=s.getsockname()[1]
results=[]
cases=[('tampered_trace',bad,[],"Rust trace/plan validation failed"),('invalid_register_map',source,['--register-map','r0=FAKE'],"Rust trace/plan validation failed"),('connection_refused',source,[],"ConnectionRefusedError")]
for name,trace,extra,expected in cases:
    output=root/name
    command=[str(args.python.absolute()),str(ROOT/'integrations/ghidra/client.py'),'--thanos',str(args.thanos.resolve()),'--trace',str(trace),'--connect','127.0.0.1:'+str(port),'--output',str(output),*extra]
    result=subprocess.run(command,text=True,capture_output=True,timeout=30)
    assert result.returncode!=0,(name,result.stdout,result.stderr)
    assert expected in result.stderr,(name,result.stderr)
    assert not (output/'export.json').exists()
    results.append(dict(case=name,exit_code=result.returncode,expected_failure=expected,no_success_artifact=True))
(root/'result.json').write_text(json.dumps({'checks':results},indent=2)+'\n');print(json.dumps(results))
