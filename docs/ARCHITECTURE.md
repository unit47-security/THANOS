# Architecture — original foundation and scoped extension

CH-00 establishes a modular MIT Rust workspace. CH-01 defines an ordered, versioned
trace with canonical integrity verification. Initial CH-03 implements forward replay
and bounded byte-level provenance for synthetic events only. Chapter scope here follows
the mission request; no broader chapter specification was supplied.

Dependency direction: CLI -> replay/provenance -> trace -> core. Core owns serializable
models, errors and limits; trace owns validation, I/O and SHA-256; replay owns state
transitions; provenance owns retained observed write history. No crate launches a process.
All mutable state is local to a function invocation. Ordered maps make results stable.

Events have a single explicit total order, independent of thread identity. IDs strictly
increase (gaps allowed) and are not timestamps. All threads share one modeled address
space; register banks are per thread. Instruction records are observations only.
Register events apply `after`; optional `before` asserts an already known value.
Writes validate optional prior bytes, then replace the covered bytes. Reads validate
known bytes without initializing unknown memory. Gaps invalidate covered modeled bytes.
Unknown expected-state checks increment `unknown_observations`; they cannot certify
complete execution equivalence. Replay reports the first mismatch in event order and
ascending address order. `--until` includes exactly the selected existing event.

An initial checkpoint (after_event 0) seeds modeled state. Later checkpoints assert the
entire known state after their event; they do not silently repair divergences. Checkpoint
references must point to the same event's post-state. Replay always starts at the initial
state and advances; seeking acceleration and reverse replay are deferred.

Provenance independently examines retained writes preceding a selected read. Each byte
is attributed to its most recent retained write only when the byte agrees. Conflicts,
gaps and evicted history return unknown origin. This is observed order attribution,
not proof of data-flow causality, CPU semantics, race freedom or completeness. A read
can be investigated even if another event would diverge during full replay.

CLI history retains at most 1024 matching writes; provenance retains the last 1024
writes globally. Library callers may choose 1..100000. Eviction removes origins only
when still owned by the evicted write; overlapping newer writes survive. The result
exposes truncation. Resource limits are specified in TRACE-FORMAT.md.

## Points 3–9 extension

`thanos-core::v2`, `thanos-trace::v2`, `thanos-replay::v2` and
`thanos-provenance::v2` implement the scoped model without changing v1 wire semantics.
`Document` dispatches both schemas. `Session` verifies all checkpoints once before indexed
forward/backward modeled navigation. v1/v2 provenance invalidates an old origin on a
contradictory intervening read. v2 adds range history and explicit reason codes.

`thanos-rr` is a sixth, separate crate for the original-fixture native recording adapter.
CLI -> rr -> trace/core; it has no dependency on modeled replay. rr native artifacts stay
outside the synthetic trace format, in a versioned recording manifest. No native replay,
export or debugger control is implemented by this milestone. The failure path preserves
backend errors and never emits a successful recording manifest. Native fixture execution
and recording require Linux x86-64; the modeled engine remains portable Rust.

See TRACE-FORMAT-V2.md and ACCEPTANCE-003-009.md for current semantics, tests and status.


## Native replay comparison and Ghidra display bridge

`thanos-rr::replay_compare` verifies the native recording, clones its input artifacts and
supervises two independent native replay processes. It certifies only the explicitly
compared fixture output/exit observations, and only after a genuine successful run; the
available host cannot yet pass that gate. It does not populate the modeled event schema.

`thanos-ghidra` is a seventh crate. It validates source v1/v2 traces and reconstructs bounded
frame states through the existing replay engines. A Python adapter uses the matching
Ghidra-distributed ghidratrace client. Every address space gets a distinct RAM overlay;
register banks are separated by process/thread, with optional explicit display mappings.
UNKNOWN state survives gaps/unmaps. The Java acceptance talks to real Ghidra services and
checks active coordinates and program-view snapshots, not just a locally fabricated JSON.
A second independent JVM verifies persisted trace navigation. Ghidra is a renderer of
modeled evidence here, not an implementation of native CPU replay.
