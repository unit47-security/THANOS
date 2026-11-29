# Mission 001 acceptance — 2026-11-29

Historical first foundation report. Current work and validation are in
[points 3–9 acceptance](ACCEPTANCE-003-009.md).

## Delivered locally

CH-00 local foundation: MIT license; five-crate modular Rust workspace; pinned toolchain;
lockfile; README, security/contribution policy, changelog; docs, fixtures, tests and
GitHub Actions matrix. Git initialized on main with intended origin
https://github.com/unit47-security/THANOS.git. Remote creation/publication is deferred
by the user after GitHub returned 403 for creation. No release or push performed.

CH-01: versioned metadata/event/checkpoint model, checked ordering and address ranges,
canonical typed serialization, SHA-256 integrity and optional external artifact verification.
Malformed, incompatible and tampered input is rejected with explicit errors.

Initial CH-03: working synthetic forward replay through an inclusive existing event,
modeled state reconstruction, first divergence reporting and repeated deterministic
results. Bounded observed write provenance supports overlap, partial writes, truncation,
missing evidence and conflicts; it makes no inferred causal claim.

## Actual local verification

Host: macOS ARM64 (`aarch64-apple-darwin`). Toolchain: rustc 1.91.1
(ed61e7d7e, 2025-11-07), isolated under /private/tmp/thanos-rustup and
/private/tmp/thanos-cargo. The system shell profile was not changed. Temporary toolchain
paths may disappear; install the pinned toolchain normally for subsequent development.

Commands run from the repository, using the isolated cargo executable and CARGO_HOME /
RUSTUP_HOME above:

| Command | Observed result |
| --- | --- |
| `cargo test --workspace --locked --offline` | PASS: 15 tests; 0 failed/ignored |
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS; no warnings |
| `cargo build --workspace --release --locked --offline` | PASS; optimized arm64 Mach-O `target/release/thanos` |
| `git diff --check` | PASS |

Tests: 3 unit tests (address boundaries, SHA-256 known answer, unknown field rejection),
9 engine integration tests and 3 CLI integration tests. Coverage includes malformed and
oversized input, incompatible schema, tampering, address overflow, invalid IDs/backends,
checkpoint state/reference failures, register and write-before mismatches, unknown reads,
thread register isolation, overlapping/partial writes, history eviction, gaps/conflicts,
repeatability, and success/error exit codes including integrity=3 and divergence=4.
No benchmark, fuzzing campaign or independent audit was performed.

Seven release-binary command invocations passed, recorded with their actual JSON outputs
in [CLI-VALIDATION.json](CLI-VALIDATION.json):

```sh
target/release/thanos doctor --json
target/release/thanos trace validate fixtures/fixture.trace --json
target/release/thanos trace validate fixtures/fixture.trace --artifact fixtures/original.txt --json
target/release/thanos replay fixtures/fixture.trace --json
target/release/thanos replay fixtures/fixture.trace --until 12 --json
target/release/thanos memory history fixtures/fixture.trace --address 0x1000 --json
target/release/thanos provenance fixtures/fixture.trace --event 11 --json
```

The provenance result for event 11 is write event 10; final modeled memory at 0x1000 is
66 (0x42). Two additional release-binary replay invocations produced byte-identical JSON.
Only repository-built THANOS test/CLI executables ran; no unknown target binary ran.

## Supported scope and remaining work

The synthetic core uses portable Rust and has CI configured for Linux, macOS and Windows.
Only macOS ARM64 has actually been built/run locally; hosted matrix jobs have not run.
Cross-platform support is therefore intended, not yet verified on Linux/Windows.

rr, QEMU and Ghidra have concrete documented adapter contracts and false capability
manifests. No adapter implementation or end-to-end backend validation exists. Native
recording, real program replay, CPU emulation, reverse execution, multi-process address
spaces and inferred causal graphs remain unfinished. See INTEGRATIONS.md for upstream
sources and proposed backend acceptance gates. SHA-256 integrity is not authenticity.
This is a local foundation candidate, not an official validated public release.
