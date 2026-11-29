"""Run original-fixture CLI acceptance, never a native target or backend recorder."""
import argparse
import json
import platform
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('--binary', type=Path, required=True)
parser.add_argument('--output', type=Path, required=True)
args = parser.parse_args()
binary = args.binary.resolve()
commands = [
 ['doctor'],
 ['trace','validate','fixtures/fixture.trace','--artifact','fixtures/original.txt'],
 ['trace','validate','fixtures/scoped.trace','--artifact','fixtures/original.txt'],
 ['replay','fixtures/fixture.trace'],
 ['replay','fixtures/fixture.trace','--until','12'],
 ['replay','fixtures/scoped.trace'],
 ['replay','fixtures/scoped.trace','--until','13'],
 ['replay','fixtures/scoped.trace','--until','13','--from-checkpoint'],
 ['replay','navigate','fixtures/scoped.trace','--events','22,10,13,12'],
 ['memory','history','fixtures/scoped.trace','--space','1','--address','0x1000','--length','3'],
 ['provenance','fixtures/scoped.trace','--event','13'],
 ['provenance','fixtures/scoped.trace','--event','16'],
 ['memory','history','fixtures/fixture.trace','--address','0x1000'],
 ['provenance','fixtures/fixture.trace','--event','11'],
 ['rr','probe','--rr','/nonexistent-thanos-rr'],
]
results = []
for command in commands:
    result = subprocess.run([str(binary),*command,'--json'],cwd=ROOT,capture_output=True,text=True,timeout=10)
    if result.returncode:
        raise RuntimeError((command,result.returncode,result.stdout,result.stderr))
    results.append(dict(arguments=command,exit_code=0,result=json.loads(result.stdout)))
assert [x['write_event'] for x in results[10]['result']['origins']] == [10,12,10]
assert results[11]['result']['origins'][0]['write_event'] is None
assert results[13]['result']['origins'][0]['write_event'] == 10
assert results[6]['result']['state'] == results[7]['result']['state']
a = subprocess.check_output([str(binary),'replay','fixtures/scoped.trace','--json'],cwd=ROOT,timeout=10)
b = subprocess.check_output([str(binary),'replay','fixtures/scoped.trace','--json'],cwd=ROOT,timeout=10)
assert a == b
report = dict(platform=platform.system()+' '+platform.machine(),repeated_replay_identical=True,commands=results)
args.output.parent.mkdir(parents=True,exist_ok=True)
args.output.write_text(json.dumps(report,indent=2)+'\n')
print(json.dumps(dict(commands_passed=len(results),repeated_replay_identical=True)))
