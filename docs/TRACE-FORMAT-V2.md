# Trace format v2

v2 is a separate explicit schema. No automatic reinterpretation of v1 scope is performed.
`Document` dispatches versions 1 and 2; unknown versions fail. Envelope/hash rules follow
v1: SHA-256 of compact typed JSON `{schema_version,payload}`, excluding the integrity field.
This is integrity, not authenticity. Unknown fields and duplicate keys at every object
level are rejected. Identity/address map keys must be canonical decimal u64 strings;
numeric register names remain ordinary strings. The strict parser retains the standard
JSON depth limit and checks the input byte cap before parsing. It performs additional
passes to reject duplicates and numeric aliases; it is not a streaming parser.

## Wire field order

- Envelope: schema_version (=2), payload, integrity_sha256.
- Payload: metadata, processes, address_spaces, checkpoints, events.
- Metadata: execution_id, session_id, architecture, platform, address_bits, byte_order,
  backend (=synthetic-v2), artifact_sha256, memory_coverage (=complete or sampled).
- Process: id, address_space. IDs are positive and unique; address_spaces contains positive
  unique IDs. Processes can explicitly share one space. A process's binding is fixed for
  the trace; fork/exec/exit and dynamic process rebinding are not modeled.
- Event: id, process, thread, address_space, checkpoint, kind. Event scope must match its
  process binding. Threads are positive IDs scoped by process. The total order is supplied
  by strictly increasing event IDs, not inferred from clocks or cross-thread causality.
- State: memory (space -> address -> byte), registers (process -> thread -> name -> u64),
  mappings (space -> sorted array of mappings). Mapping: address, length, read, write,
  execute. Checkpoint: id, after_event, state. Only one initial checkpoint at event 0.

Kinds retain instruction/register/read/write/gap field order from v1; v2 additionally has
`map` with field `mapping`, and `unmap` with fields address, length. Map/unmap lengths are
u64 nonzero checked ranges; byte observations/gaps remain limited to 4096 bytes.

## Execution model

Mappings must be nonoverlapping. A memory access or unmap must be wholly contained in
one mapping; spanning adjacent mappings is deliberately rejected in this prototype.
Read/write/instruction observations require the corresponding mapping permission. Mapping
violations are explicit invalid-model errors (exit 2), not expected-value divergences.
Partial unmap splits a mapping and removes covered known memory. Remap begins a new,
unknown lifetime; an old address does not retain its previous write origin. Gap events
invalidate known bytes without changing mappings. Instruction evidence does not execute
or validate CPU semantics. Registers use independent process/thread banks.

Writes update only covered bytes. Reads/before-assertions compare known bytes; unknown
checks increment unknown_observations and do not initialize memory. Checkpoints assert
exact known state, including mapping partitions. Empty containers in explicitly supplied
checkpoints are part of that exact representation; generated fixtures use normalized
nonempty memory/mapping containers. Multiple checkpoints at the same event must all agree.

Session construction validates the whole trace and all checkpoints, caching verified
states and cumulative unknown-check counts. Seeking clones the nearest preceding verified
checkpoint and applies the suffix. Exact-checkpoint seeks apply zero further events.
Backward navigation reconstructs earlier modeled state; it is not native reverse execution.
The linear replay API validates only execution transitions up to the selected event, while
still checking the entire envelope's structure and integrity.

## Provenance

Queries are per address space. Each read byte reports observed value, supplier or candidate,
writer process/thread and evidence reason. Complete coverage is a declaration by the trace
producer, not an independently verified fact. Only matching writes in declared complete
order receive `write_event`. Sampled traces receive candidate_write_event only. Unknown
origins distinguish absent recording, checkpoint bytes, gaps, unmaps/remaps, evicted history,
conflicting observations and earlier conflicts. A conflicting earlier read invalidates the
old attribution even if a later read happens to match that old write again. No causal graph
is inferred. History queries include intersecting writes and lifetime/gap invalidations.
Queries inspect structurally valid supplied observations independently of replay; they do
not certify that every transition in a potentially inconsistent trace is executable.

## Limits

Input/canonical output: 16 MiB; events: 100000; checkpoints: 256; process identities: 4096;
space identities: 4096; live mappings: 4096; known memory: 1000000 bytes across spaces;
known registers: 100000 across processes/threads; memory/instruction/gap observations:
1..4096 bytes. IDs and descriptive strings: 1..128 bytes, no control characters; register
names: 1..64 bytes. Checked range arithmetic supports the last u64 address without wrap.
CLI range queries are 1..4096 bytes; history capacity is 1..100000, default 1024. Navigation
requests contain 1..256 event IDs. Limits reject oversized collections and state; they
are not a hard process-RSS guarantee. See security boundaries before using hostile input.
