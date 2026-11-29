# Trace format v1

UTF-8 JSON envelope fields, in canonical serialization order:
`schema_version` (u32, exactly 1), `payload`, `integrity_sha256` (64 lowercase hex).
Unknown fields, duplicate object keys at all levels, invalid numeric types, malformed JSON and
unsupported versions are rejected. Input whitespace and field order are normalized.
Numeric identity/address map keys must use canonical decimal spelling; aliases such as
`01` are rejected. Numeric register names are ordinary strings. v1 remains a typed semantic
format, not a byte-exact JSON signature standard. Do not use it for JSON authentication.

SHA-256 covers compact serde_json serialization of the typed object
`{"schema_version":1,"payload":...}`. Struct fields use declaration order in thanos-core;
maps use Rust BTreeMap ordering (numeric keys numerically sorted, serialized as decimal
strings); arrays retain order. Optional values serialize as null. The integrity field
itself is excluded. `Trace::to_bytes` emits the canonical complete envelope. The original
fixture is also independently encoded with Python. Re-encoding the same model is stable
on supported targets; any wire-model changes require a schema version change.

Payload order: metadata, checkpoints, events. Metadata order: execution_id, session_id,
architecture, platform, address_bits (32 or 64), byte_order (little/big), backend
(exactly synthetic-v1), artifact_sha256. IDs and descriptive architecture/platform
strings must be nonempty, <=128 UTF-8 bytes and contain no control characters.
Architecture is descriptive; address_bits is authoritative. Bytes are explicitly ordered
at increasing addresses; byte_order is metadata, not an implicit byte conversion.

Checkpoint fields: id, after_event, state. State fields: memory (address -> byte),
registers (thread -> name -> u64). Initial state can be supplied by one checkpoint at
0; subsequent checkpoint states assert complete known state. Checkpoint IDs are unique.
All nonzero after_event values must exist. Event fields: id (u64 >0), thread (u64 >0),
checkpoint (null or post-state checkpoint ID), kind. Event IDs strictly increase.

Kinds use `type` first:

- instruction: address, bytes (instruction evidence; no decoding or execution).
- register: name, before (null or u64), after (u64).
- read: address, bytes (observed byte values).
- write: address, before (null or equal-length byte array), bytes (new values).
- gap: address, length (u32): missing write evidence invalidates the range.

No explicit origin is fabricated for checkpoint bytes, absent memory or unknown register
values. There are no allocations, unmaps, processes, virtual address spaces or native
syscall semantics in v1. A future adapter must declare coverage and map its semantics
explicitly; raw backend logs are not this format.

Limits: input 16 MiB, 100000 events, 1..4096 bytes per memory/instruction/gap event,
1000000 known memory bytes in replay/checkpoint, register names 1..64 bytes. Address
ranges use checked arithmetic and fit address_bits. Loading reads at most limit+1 bytes.
The standard JSON parser recursion limit remains enabled. The prototype is bounded
but not a hard-real-time parser; do not treat limits as adversarial service isolation.

The artifact hash identifies external bytes. `trace validate` validates the recorded
hash's syntax and envelope integrity; `--artifact PATH` additionally compares the actual
artifact bytes. No artifact is executed. SHA-256 detects accidental or unrecomputed
modification, not forgery: an attacker can recompute the envelope digest. Preserve trusted
hashes separately if authenticity is required. A correctly re-sealed inconsistent trace
can validate structurally and then fail replay.

For scoped process/address-space traces see [v2](TRACE-FORMAT-V2.md).
