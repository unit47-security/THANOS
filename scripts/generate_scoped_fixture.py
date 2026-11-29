"""Original schema-v2 fixture producer, independent of Rust serialization."""
import hashlib
import json
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
def event(ident, kind, process=1, space=1, checkpoint=None):
    return dict(id=ident,process=process,thread=1,address_space=space,checkpoint=checkpoint,kind=kind)
def mapping(address=4096,length=16):
    return dict(address=address,length=length,read=True,write=True,execute=True)
def checkpoint(name, after, second):
    return dict(id=name,after_event=after,state=dict(memory={'1':{'4096':65,'4097':second,'4098':67}},registers={'1':{'1':{'r0':1}}},mappings={'1':[mapping()],'2':[mapping()]}))
artifact=(ROOT/'fixtures/original.txt').read_bytes()
payload=dict(metadata=dict(execution_id='scoped-execution-001',session_id='scoped-session-001',architecture='synthetic-byte-machine',platform='modeled',address_bits=64,byte_order='little',backend='synthetic-v2',artifact_sha256=hashlib.sha256(artifact).hexdigest(),memory_coverage='complete'),processes=[dict(id=1,address_space=1),dict(id=2,address_space=2)],address_spaces=[1,2],checkpoints=[checkpoint('after-write',10,66),checkpoint('after-partial-write',12,68)],events=[
 event(1,dict(type='map',mapping=mapping())),
 event(2,dict(type='map',mapping=mapping()),2,2),
 event(9,dict(type='register',name='r0',before=None,after=1)),
 event(10,dict(type='write',address=4096,before=None,bytes=[65,66,67]),checkpoint='after-write'),
 event(11,dict(type='read',address=4096,bytes=[65])),
 event(12,dict(type='write',address=4097,before=[66],bytes=[68]),checkpoint='after-partial-write'),
 event(13,dict(type='read',address=4096,bytes=[65,68,67])),
 event(14,dict(type='unmap',address=4097,length=1)),
 event(15,dict(type='map',mapping=mapping(4097,1))),
 event(16,dict(type='read',address=4097,bytes=[68])),
 event(17,dict(type='write',address=4096,before=None,bytes=[90]),2,2),
 event(18,dict(type='read',address=4096,bytes=[90]),2,2),
 event(19,dict(type='gap',address=4096,length=1)),
 event(20,dict(type='read',address=4096,bytes=[65])),
 event(21,dict(type='register',name='r0',before=None,after=9),2,2),
 event(22,dict(type='instruction',address=4098,bytes=[67])),
])
trace=dict(schema_version=2,payload=payload)
trace['integrity_sha256']=hashlib.sha256(json.dumps(trace,separators=(',',':')).encode()).hexdigest()
(ROOT/'fixtures/scoped.trace').write_text(json.dumps(trace,separators=(',',':')))
