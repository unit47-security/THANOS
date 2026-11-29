"""THANOS offline modeled-state export via Ghidra's genuine Trace RMI client."""
import argparse
import hashlib
import ipaddress
import json
import socket
import subprocess
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

SCHEMA = '''<context>
<schema name="ThanosSession"><interface name="EventScope"/><attribute name="Processes" schema="Processes"/></schema>
<schema name="Processes" canonical="yes"><element schema="Process"/></schema>
<schema name="Process"><interface name="Aggregate"/><interface name="Process"/><attribute name="Threads" schema="Threads"/></schema>
<schema name="Threads" canonical="yes"><element schema="Thread"/></schema>
<schema name="Thread"><interface name="Aggregate"/><interface name="Thread"/><attribute name="Stack" schema="Stack"/></schema>
<schema name="Stack" canonical="yes"><interface name="Stack"/><element schema="Frame"/></schema>
<schema name="Frame"><interface name="Aggregate"/><interface name="StackFrame"/><attribute name="Registers" schema="Registers"/></schema>
<schema name="Registers" canonical="yes"><interface name="RegisterContainer"/><element schema="Register"/></schema>
<schema name="Register"><interface name="Register"/><attribute name="Value" schema="STRING"/></schema>
</context>'''

def loopback_endpoint(text):
    host, separator, port = text.rpartition(':')
    if not separator or host != '127.0.0.1' or not ipaddress.ip_address(host).is_loopback:
        raise ValueError('only literal IPv4 loopback 127.0.0.1 is supported')
    port = int(port)
    if not 1 <= port <= 65535:
        raise ValueError('invalid port')
    return host, port

def export(args):
    endpoint = loopback_endpoint(args.connect)
    root = args.output.resolve()
    root.mkdir()  # Exclusive new directory, never replace an earlier export.
    command = [str(args.thanos.resolve()),'ghidra','plan',str(args.trace.resolve()),'--output',str(root/'plan.json'),'--json']
    if args.register_map:
        command += ['--register-map',args.register_map]
    result = subprocess.run(command,capture_output=True,text=True,timeout=60)
    (root/'plan-command.json').write_text(json.dumps(dict(arguments=command,code=result.returncode,stdout=result.stdout,stderr=result.stderr),indent=2))
    if result.returncode:
        raise RuntimeError('Rust trace/plan validation failed: '+result.stdout+result.stderr)
    plan = json.loads((root/'plan.json').read_text())
    source_hash = hashlib.sha256(args.trace.read_bytes()).hexdigest()
    if source_hash != plan['source_sha256']:
        raise ValueError('source changed during plan generation')
    from ghidratrace.client import Client,MethodRegistry,Address,AddressRange,RegVal,Schedule
    from ghidratrace import sch
    pool = ThreadPoolExecutor(max_workers=1)
    sock = socket.create_connection(endpoint,timeout=15)
    sock.settimeout(120)
    client = Client(sock,'THANOS modeled observations',MethodRegistry(pool))
    trace = None
    try:
        name = 'THANOS_'+source_hash[:12]
        trace = client.create_trace(name,plan['language'],plan['compiler'],extra=None)
        tx = trace.start_tx('THANOS schema and identities')
        objects = {}
        def obj(path):
            if path not in objects:
                objects[path] = trace.create_object(path)
                objects[path].insert()
            return objects[path]
        spaces = sorted({space for f in plan['frames'] for space in f['state']['memory']},key=int)
        banks = sorted({(process,thread) for f in plan['frames'] for process,threads in f['state']['registers'].items() for thread in threads})
        try:
            root_object = trace.create_root_object(SCHEMA,'ThanosSession')
            root_object.set_value('SourceSHA256',source_hash,sch.STRING)
            root_object.set_value('LayoutOnly',True,sch.BOOL)
            obj('Processes')
            for process,thread in banks:
                obj('Processes['+process+']')
                obj('Processes['+process+'].Threads')
                thread_path = 'Processes['+process+'].Threads['+thread+']'
                obj(thread_path)
                obj(thread_path+'.Stack')
                obj(thread_path+'.Stack[0]')
                registers = thread_path+'.Stack[0].Registers'
                obj(registers)
                trace.create_overlay_space('register',registers)
            for space in spaces:
                trace.create_overlay_space('ram','space_'+space)
            tx.commit()
        except BaseException:
            tx.abort()
            raise
        previous = {}
        for frame in plan['frames']:
            event = frame['event']
            tx = trace.start_tx('THANOS event '+str(event))
            try:
                trace.snapshot('THANOS event '+str(event),time=Schedule(event))
                root_object.set_value('Event',event,sch.LONG)
                current = {(space,int(a)):value for space,mem in frame['state']['memory'].items() for a,value in mem.items()}
                for (space,address) in previous.keys()-current.keys():
                    area = AddressRange('space_'+space,address,address)
                    trace.delete_bytes(area)
                    trace.set_memory_state(area,'unknown')
                for (space,address),value in current.items():
                    if previous.get((space,address)) != value:
                        trace.put_bytes(Address('space_'+space,address),bytes([value]))
                    # Every full-state frame explicitly reasserts knownness.
                    trace.set_memory_state(AddressRange('space_'+space,address,address),'known')
                for process,threads in frame['state']['registers'].items():
                    for thread,registers in threads.items():
                        path = 'Processes['+process+'].Threads['+thread+'].Stack[0].Registers'
                        values = []
                        for source,value in registers.items():
                            if not source.isascii() or not source.replace('_','').isalnum():
                                raise ValueError('register name cannot be represented in a Ghidra key path')
                            reg = obj(path+'['+source+']')
                            reg.set_value('Value',hex(value),sch.STRING)
                            if source in plan['register_map']:
                                values.append(RegVal(plan['register_map'][source],value.to_bytes(8,'big')))
                        if values:
                            skipped = trace.put_registers(path,values)
                            if skipped:
                                raise ValueError('Ghidra rejected mapped registers: '+repr(skipped))
                previous = current
                tx.commit()
            except BaseException:
                tx.abort()
                raise
        trace.save()
        if hashlib.sha256(args.trace.read_bytes()).hexdigest() != source_hash:
            raise ValueError('source changed during RMI export')
        report = dict(export_version=1,source_sha256=source_hash,trace_name=name,frames=len(plan['frames']),layout_only=True,language=plan['language'],register_map=plan['register_map'],transport='actual_trace_rmi',navigation_verified=False)
        (root/'export.json').write_text(json.dumps(report,indent=2)+'\n')
        print(json.dumps(report),flush=True)
        if args.wait_for:
            deadline = time.monotonic()+90
            while not args.wait_for.exists():
                if time.monotonic()>deadline:
                    raise TimeoutError('integration observer did not finish')
                time.sleep(0.05)
        return report
    finally:
        client.close()
        pool.shutdown(wait=False,cancel_futures=True)

if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--thanos',type=Path,required=True)
    parser.add_argument('--trace',type=Path,required=True)
    parser.add_argument('--connect',required=True)
    parser.add_argument('--output',type=Path,required=True)
    parser.add_argument('--register-map',default='')
    parser.add_argument('--wait-for',type=Path)
    export(parser.parse_args())
