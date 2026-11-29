"""Real Ghidra Trace RMI import and actual DebuggerTraceManager navigation acceptance."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time
import sys

ROOT=Path(__file__).resolve().parents[1]
if not __debug__:
    raise RuntimeError("integration acceptance requires assertions enabled; do not use -O")

def wait_file(path,process,timeout=60):
    deadline=time.monotonic()+timeout
    while not path.exists():
        if process.poll() is not None:
            raise RuntimeError('process exited before '+str(path))
        if time.monotonic()>deadline:
            raise TimeoutError(str(path))
        time.sleep(0.05)
    return json.loads(path.read_text())

def main(args):
    if args.trace.name not in ['fixture.trace','scoped.trace'] or args.trace.read_bytes()!=(ROOT/'fixtures'/args.trace.name).read_bytes():
        raise ValueError('acceptance requires byte-exact original repository fixture')
    work=args.output.resolve();work.mkdir()
    for name in ['requests','responses','classes','settings','cache','tmp']:(work/name).mkdir()
    java=args.java_home/'bin/java';javac=args.java_home/'bin/javac'
    jars=sorted(args.ghidra_home.glob('Ghidra/**/lib/*.jar'))
    classpath=os.pathsep.join(str(p.resolve()) for p in jars)
    compile_command=[str(javac),'-proc:none','-cp',classpath,'-d',str(work/'classes'),str(ROOT/'integrations/ghidra/java/ThanosTraceRmiServer.java'),str(ROOT/'integrations/ghidra/java/ThanosOfflineTimeline.java')]
    result=subprocess.run(compile_command,capture_output=True,text=True,timeout=60)
    (work/'javac.log').write_text(result.stdout+result.stderr)
    if result.returncode:raise RuntimeError('Java harness compilation failed: '+result.stderr)
    venv=work/'venv';subprocess.run([sys.executable,'-m','venv',str(venv)],check=True,timeout=60)
    python=venv/'bin/python';wheels=args.ghidra_home/'Ghidra/Debug/Debugger-rmi-trace/pypkg/dist'
    subprocess.run([str(python),'-m','pip','install','--no-index','--find-links',str(wheels),'ghidratrace'],check=True,capture_output=True,timeout=60)
    command=[str(java),'-Xmx1G','-Djava.awt.headless=false','-Djava.system.class.loader=ghidra.GhidraClassLoader',
             '-Dapplication.settingsdir='+str(work/'settings'),'-Dapplication.cachedir='+str(work/'cache'),'-Dapplication.tempdir='+str(work/'tmp'),'-Djava.io.tmpdir='+str(work/'tmp'),
             '-cp',str(work/'classes')+os.pathsep+classpath,'ThanosTraceRmiServer',str(args.ghidra_home.resolve()),str(work)]
    command_for_server=command[:]
    log=open(work/'ghidra.log','w');server=subprocess.Popen(command,stdout=log,stderr=subprocess.STDOUT)
    client=None
    report={'real_trace_rmi':False,'real_navigation':False,'checks':[],
            'harness_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
            'client_sha256':hashlib.sha256((ROOT/'integrations/ghidra/client.py').read_bytes()).hexdigest(),
            'server_sha256':hashlib.sha256((ROOT/'integrations/ghidra/java/ThanosTraceRmiServer.java').read_bytes()).hexdigest(),
            'thanos_binary_sha256':hashlib.sha256(args.thanos.read_bytes()).hexdigest()}
    try:
        ready=wait_file(work/'ready.json',server)
        command=[str(python),str(ROOT/'integrations/ghidra/client.py'),'--thanos',str(args.thanos.resolve()),'--trace',str(args.trace.resolve()),'--connect','127.0.0.1:'+str(ready['port']),'--output',str(work/'export'),'--register-map','r0=RAX','--wait-for',str(work/'observer-finished')]
        client_log=open(work/'client.log','w');client=subprocess.Popen(command,stdout=client_log,stderr=subprocess.STDOUT)
        exported=wait_file(work/'export/export.json',client)
        report.update(ghidra_version=ready['ghidra_version'],source_sha256=exported['source_sha256'],real_trace_rmi=True)
        # Independent, explicit original-fixture expected values, not copied from export plan.
        if args.trace.name=='fixture.trace':
            queries=[(12,[('space_1',4096,66)],[(1,1,1)]),(10,[('space_1',4096,65)],[(1,1,1)]),(11,[('space_1',4096,65)],[(1,1,1)])]
        elif args.trace.name=='scoped.trace':
            queries=[(22,[('space_1',4096,None),('space_2',4096,90)],[(1,1,1),(2,1,9)]),(13,[('space_1',4096,65),('space_1',4097,68),('space_1',4098,67)],[(1,1,1)]),(16,[('space_1',4097,None)],[(1,1,1)]),(10,[('space_1',4096,65),('space_2',4096,None)],[(1,1,1)])]
        else:raise ValueError('acceptance supports only the two original named fixtures')
        def inspect_all(requests,responses):
            checked=[]
            for index,(snap,memory,registers) in enumerate(queries):
                request={'action':'inspect','trace_name':exported['trace_name'],'snap':snap,'memory':[dict(space=s,address=str(a)) for s,a,_ in memory],
                         'registers':[dict(space='Processes['+str(p)+'].Threads['+str(t)+'].Stack[0].Registers',name='RAX') for p,t,_ in registers]}
                name=f'{index:03}.json';pending=requests/(name+'.pending');pending.write_text(json.dumps(request));pending.rename(requests/name)
                actual=wait_file(responses/name,server)
                if 'error' in actual:raise RuntimeError(actual['error'])
                assert actual['active_snap']==snap and actual['view_snap']==snap,actual
                for (_,_,value),observed in zip(memory,actual['memory']):
                    assert observed['value']==value,(snap,observed,value)
                    assert (observed['state']=='KNOWN')==(value is not None),(snap,observed)
                for (_,_,value),observed in zip(registers,actual['registers']):assert int(observed['value_hex'],16)==value
                checked.append(dict(event=snap,result=actual))
            return checked
        report['checks']=inspect_all(work/'requests',work/'responses')
        report['real_navigation']=True
        (work/'observer-finished').write_text('done')
        client.wait(timeout=15)
        if client.returncode:raise RuntimeError('Trace RMI client failed; inspect client.log')
        name='999.json';(work/'requests'/name).write_text(json.dumps({'action':'shutdown'}))
        wait_file(work/'responses'/name,server);server.wait(timeout=15)
        if server.returncode:raise RuntimeError('Ghidra shutdown failed')
        # Reopen the persisted project in an independent JVM with no Trace RMI client.
        for name in ['requests-reopen','responses-reopen']:(work/name).mkdir()
        reopen_log=open(work/'ghidra-reopen.log','w')
        server=subprocess.Popen(command_for_server+['reopen'],stdout=reopen_log,stderr=subprocess.STDOUT)
        reopened=wait_file(work/'ready-reopen.json',server)
        assert reopened['reopened_from_project'] and reopened['pid']!=ready['pid']
        report['reopened_checks']=inspect_all(work/'requests-reopen',work/'responses-reopen')
        report['saved_project_reopened_in_independent_jvm']=True
        (work/'requests-reopen/999.json').write_text(json.dumps({'action':'shutdown'}))
        wait_file(work/'responses-reopen/999.json',server);server.wait(timeout=15)
        if server.returncode:raise RuntimeError('reopened Ghidra shutdown failed')
        (work/'result.json').write_text(json.dumps(report,indent=2)+'\n')
        print(json.dumps(report))
    finally:
        for process in [client,server]:
            if process and process.poll() is None:
                process.terminate()
                try:process.wait(timeout=5)
                except subprocess.TimeoutExpired:process.kill();process.wait()
        log.close()

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--ghidra-home',type=Path,required=True)
    parser.add_argument('--java-home',type=Path,required=True)
    parser.add_argument('--thanos',type=Path,required=True)
    parser.add_argument('--trace',type=Path,required=True)
    parser.add_argument('--output',type=Path,required=True)
    main(parser.parse_args())
