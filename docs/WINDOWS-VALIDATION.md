# Dedicated Windows server — next acceptance session

Preparation only. The dedicated server and Remote Desktop connection have **not** been
accessed or tested. No credentials, RDP settings, firewall changes or software installation
on that server are part of the current handoff.

## Establish the actual host

Record Windows edition/build, CPU architecture, available RAM/disk, session constraints,
and existing Git/Rust/Python/Java/Ghidra versions. Select a new THANOS work directory.
Use the source snapshot or clone the published repository at the manifest's source commit.
Verify package SHA-256, e.g. `Get-FileHash .\THANOS-foundation-source.zip -Algorithm SHA256`.
Do not assume that a hosted Windows CI pass verifies the dedicated machine.

## Core checks (PowerShell, after required tools are available)

```powershell
rustup toolchain install 1.91.1 --profile minimal --component rustfmt --component clippy
cargo fmt --all -- --check
cargo fmt --manifest-path fuzz/Cargo.toml --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
python -m unittest discover -s integrations/ghidra/tests -v
.\target\release\thanos.exe doctor --json
.\target\release\thanos.exe trace validate fixtures/fixture.trace --artifact fixtures/original.txt --json
.\target\release\thanos.exe replay fixtures/scoped.trace --until 13 --from-checkpoint --json
.\target\release\thanos.exe replay navigate fixtures/scoped.trace --events 22,10,13,12 --json
.\target\release\thanos.exe memory history fixtures/scoped.trace --space 1 --address 0x1000 --length 3 --json
.\target\release\thanos.exe provenance fixtures/scoped.trace --event 13 --json
.\target\release\thanos.exe ghidra plan fixtures/scoped.trace --output NEW_PLAN.json --register-map r0=RAX --json
```

Required compiler/linker setup must match the actual Rust Windows target. Record exit codes
and outputs instead of claiming success from the existence of thanos.exe. No command above
records an unknown target binary. A display plan alone is not an RMI connection test.

## External Ghidra gate

Use a compatible Ghidra distribution and its own ghidratrace/protobuf wheels in an isolated
venv. Adapt the current acceptance launcher for Windows executable/venv paths and validate
its genuine GUI startup. Bind only to loopback. Repeat original v1 and v2 imports, actual
active/view snapshot changes, known/UNKNOWN memory, explicit register mapping, space/thread
isolation, and independent JVM saved-project reopen. Retain observed results and tool/source
hashes. The current validated configuration is macOS ARM64/Ghidra 12.1.4/JDK21, not Windows.

## Native replay and later stages

The rr implementation is Linux-only. Inspect any available Linux backend and actual PMU
support before attempting a genuine original-fixture record followed by replay-compare.
Do not assume Windows, virtualization or RDP exposes suitable counters. Do not disable
host protections or create a paid cloud instance merely to force the gate through.

QEMU system record/replay is a distinct later adapter; it is not currently implemented.
Large-trace indexing/storage and causal analysis also remain unfinished. Update the roadmap
only when each stated acceptance gate has real evidence.
