# THANOS

UNIT-47 execution recording, deterministic replay and memory-provenance research framework.
Experimental foundation, **not an official release**. MIT licensed.

Current milestone finalized for handoff: [delivery status](docs/HANDOFF.md) and
[next Windows-server acceptance](docs/WINDOWS-VALIDATION.md).

The Rust workspace implements versioned synthetic traces, deterministic state reconstruction,
checkpoint navigation and conservative observed memory provenance. Schema v2 adds explicit
process/address-space scope, map/unmap and declared observation coverage; v1 remains readable.
Instruction events are observations, not CPU emulation. Native arbitrary-program replay is
not implemented. The rr fixture recorder is experimental: its Ubuntu attempt failed at
hardware-counter access and no successful recording is claimed.

## Build

Rust 1.91.1 with rustfmt and Clippy:

```sh
cargo build --workspace --release --locked
cargo test --workspace --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo install --path crates/thanos-cli --locked
```

The installed command is `thanos`; before installation use `cargo run -p thanos-cli --`.
CI runs on Linux/macOS/Windows and has a separate bounded libFuzzer/AddressSanitizer job.
See the [current acceptance report](docs/ACCEPTANCE-010-011.md) for actual results and limitations.

## Investigate original fixtures

```sh
thanos doctor --json
thanos trace validate fixtures/fixture.trace --artifact fixtures/original.txt --json
thanos replay fixtures/fixture.trace --until 12 --json
thanos provenance fixtures/fixture.trace --event 11 --json
thanos trace validate fixtures/scoped.trace --artifact fixtures/original.txt --json
thanos replay fixtures/scoped.trace --until 13 --from-checkpoint --json
thanos replay navigate fixtures/scoped.trace --events 22,10,13,12 --json
thanos memory history fixtures/scoped.trace --space 1 --address 0x1000 --length 3 --json
thanos provenance fixtures/scoped.trace --event 13 --capacity 1024 --json
```

v1 event 11 attributes its byte to write 10. v2 event 13 attributes three bytes to
writes 10/12/10; event 16 has no write origin after unmap/remap. Sampled coverage returns
only a candidate, never an established supplier. These are claims about supplied evidence,
not proof that a real CPU executed the synthetic trace or that an inferred cause is valid.

JSON output is available with `--json`; default success output is pretty JSON. Exit codes:
0 success; 2 invalid input/I/O/backend failure; 3 integrity/schema version; 4 first modeled
replay divergence. Inspect `evidence`, `unknown_observations` and truncation fields even
when the command succeeds. `--from-checkpoint` fully verifies the trace once before seeking;
ordinary `--until` can investigate a valid prefix of a later-diverging trace.

## Experimental rr fixture recording (Linux x86-64)

```sh
thanos rr probe --rr /usr/bin/rr --json
thanos rr record-fixture --rr /usr/bin/rr --output NEW_DIRECTORY --json
thanos rr verify NEW_DIRECTORY --json
```

Only our built-in, original ELF fixture can be launched. It modifies one stack byte and
writes `AB\n`. Recording needs rr, GNU timeout, ptrace and working PMU access. A failed
record leaves diagnostics and **no success manifest**. Native replay comparison is implemented but not yet validated successfully on the available PMU-less host. Do not interpret executable availability as validated backend capability.

[Roadmap table](docs/ROADMAP.md) · [architecture](docs/ARCHITECTURE.md) ·
[v1 format](docs/TRACE-FORMAT.md) · [v2 format](docs/TRACE-FORMAT-V2.md) ·
[integrations](docs/INTEGRATIONS.md) · [security boundaries](docs/SECURITY-BOUNDARIES.md) ·
[fuzzing](fuzz/README.md)

**UNIT-47 IS EVERYONE.**

*Build freely. Think independently. Share openly.*


## Ghidra Trace RMI and native replay comparison

```sh
thanos rr replay-compare TRUSTED_RECORDING --rr /usr/bin/rr --output NEW_COMPARISON --json
thanos ghidra plan fixtures/scoped.trace --output NEW_PLAN.json --register-map r0=RAX --json
```

The native comparison starts two independent rr processes, but requires a successful rr
recording; that prerequisite remains blocked on the current server. Equal fixture output
is not whole-memory/register equivalence. [rr details](integrations/rr/README.md).

The [Ghidra adapter](integrations/ghidra/README.md) exports modeled observations via genuine
Trace RMI. Real navigation, UNKNOWN memory, register/space isolation and a saved-project
reopen passed on Ghidra 12.1.4/JDK 21/macOS ARM64. This does not import native rr execution.
[Current acceptance](docs/ACCEPTANCE-010-011.md). QEMU, large-trace storage and inferred
causal analysis remain later phases; no speculative advanced module is claimed complete.
