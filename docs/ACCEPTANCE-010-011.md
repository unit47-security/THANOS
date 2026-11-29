# Native replay comparison and Ghidra Trace RMI — acceptance

2026-11-29. Experimental development; no official release.

## Delivered and actual scope

| Area | Implementation | Actual validation |
| --- | --- | --- |
| Native rr replay | Two independent `rr replay -a` processes, separate native input copies, source integrity/version checks, atomic comparison evidence | Code and rejection/comparison-unit tests pass. Positive native E2E remains blocked by absent CPU PMU and therefore no successful rr recording |
| Ghidra Trace RMI | Validated Rust v1/v2 display plans and matching official Python client | Genuine Ghidra 12.1.4/JDK21/macOS ARM64 import, read-back and navigation pass |
| Saved trace | Real Ghidra project/trace database | Closed first JVM, independently reopened project in a second JVM, repeated navigation/read-back successfully |
| QEMU, large traces, causal analysis | Later roadmap phases | Not implemented or claimed operational in this milestone |

The native comparator compares only backend exit status and exact emitted original-fixture
bytes (`AB\n`, length and SHA-256). Stderr is retained/hashed but not compared. It does not
certify whole memory/register equivalence or implement native event/cursor export. A missing
or invalid recording cannot start replay or create a success report. Pure unit comparison
of fabricated observation structs is explicitly not native execution evidence.

## Genuine Ghidra evidence

The original v1 fixture exported 4 modeled frames through real Trace RMI. The observer
selected events **12 -> 10 -> 11**, asserting both DebuggerTraceManager current snap and the
actual program-view snap. At 0x1000 it read **0x42 -> 0x41 -> 0x41**, with explicit source
r0 -> native-display RAX mapping and RAX=1. It then terminated Ghidra, reopened the saved
project in an independent JVM without an RMI producer, and repeated those checks.

The original v2 fixture exported 16 frames. Actual navigation **22 -> 13 -> 16 -> 10**
verified separate `space_1`/`space_2` overlays, partial-write bytes, UNKNOWN state after
unmap/remap and gap invalidation, and independent process/thread register overlays with
RAX values 1 and 9. Reopening the saved project in a new JVM preserved the same results.
Across the two fixtures, **14 actual navigation/read-back requests** passed, including
independent reopen requests. This is real Ghidra navigation of **modeled observations**,
not proof of native CPU execution or native rr import.

Machine-readable evidence:

- [v1 RMI/navigation/reopen](validation/ghidra-rmi-v1.json)
- [v2 RMI/navigation/reopen](validation/ghidra-rmi-v2.json)
- [negative client paths](validation/ghidra-negative.json)

Each positive report binds the source fixture, client, Java server, acceptance script and
built THANOS executable with SHA-256. Those hashes were checked against the final local
files before recording acceptance. Successful reports come from `work/ghidra/final-v1`
and `work/ghidra/final-v2`; failed development attempts are excluded. Full project files,
venvs, logs and isolated Ghidra settings remain in ignored work/, not in the public repo.

The normal Debugger live-target mode can keep the view at its latest snap. Acceptance
explicitly sets **RO_TRACE** before historical navigation; this exposed/fixed a real view
selection issue instead of relaxing the active/view-snap assertions. The supplied
ThanosOfflineTimeline.java helper enables that mode for an existing Debugger tool.
UNKNOWN memory reports null values, even when Ghidra retains older underlying bytes.

Three actual client-negative cases passed with no export-success artifact: tampered source,
invalid register mapping, and a genuine loopback connection refusal. Mid-transaction
network loss/recovery has not been E2E-tested; abort handling exists but is not certified.

## Commands and local quality

```sh
cargo fmt --all -- --check
cargo fmt --manifest-path fuzz/Cargo.toml --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo build --workspace --release --locked --offline
python -m unittest discover -s integrations/ghidra/tests -v
```

Local macOS ARM64: formatting/Clippy pass; **36 Rust tests** pass, 0 failed/ignored;
Python endpoint unit test and its rejection subcases pass; release build succeeds.
The genuine Ghidra checks use existing Ghidra 12.1.4 and JDK 21, with official ghidratrace
and protobuf wheels from that distribution in new isolated venvs. No global settings,
existing Ghidra project, public RMI listener or unknown target binary was used.

Reproduce the positive integration for each original fixture:

```sh
python scripts/validate_ghidra_rmi.py \
  --ghidra-home /PATH/ghidra_12.1.4_PUBLIC \
  --java-home /PATH/JDK21 \
  --thanos target/release/thanos \
  --trace fixtures/fixture.trace \
  --output NEW_VALIDATION_DIRECTORY
```

Repeat with fixtures/scoped.trace. Use an actual graphical environment. The acceptance
launches Ghidra services and a Time window; it is not a simulated RMI server. See
[integration usage](../integrations/ghidra/README.md) for ordinary Debugger connection use.

## Native acceptance prerequisite

A fresh read-only check on the authorized Ubuntu t3.medium still exposed only software,
power, uprobe, breakpoint, tracepoint, kprobe and msr event sources, with no CPU PMU.
The existing failed rr attempt has no valid manifest. No successful native replay pair
was manufactured from it, and no new paid EC2 instance or global host configuration change
was made. The adapter needs a trusted recording from a PMU-capable Linux host to pass the
remaining positive gate. Capability flags for validated rr replay remain false.

## Platform/publication evidence

Ubuntu tests, Clippy and release build all passed. The native comparison command returned
exit 2 because the prior failed recording has no success manifest; it created no comparison
artifact. The source archive was SHA-256
`9503eb8a39384cdaccbcf4070fb129adc8c41b27572aabd4f05753f9a967e801`.
See [Ubuntu result](validation/phase-10-11-ubuntu.json).

Core/display-plan unit tests are portable; the genuine external Ghidra integration is validated only on the
specific macOS/Ghidra/JDK configuration above. CI smoke checks display-plan creation and
Python endpoint validation; it does not pretend to run external Ghidra or rr.


### Hosted CI completed

Code/configuration commit `22475fb6230c5b3e38b98ae4385bd0a1289e859e` passed
[GitHub Actions run 46237289700](https://github.com/unit47-security/THANOS/actions/runs/46237289700):

| Job | Observed result |
| --- | --- |
| Ubuntu quality | PASS: 36 Rust tests; Python endpoint unit; formatting, Clippy, release build and CLI/display-plan smoke checks |
| macOS quality | PASS: 36 Rust tests; Python endpoint unit; formatting, Clippy, release build and CLI/display-plan smoke checks |
| Windows quality | PASS: 36 Rust tests; Python endpoint unit; formatting, Clippy, release build and CLI/display-plan smoke checks |
| Linux parser/model fuzz | PASS: 12441 runs in 31 seconds; no detected failure |

[Machine-readable CI evidence](validation/phase-10-11-ci.json). The fuzz job exercises the
existing parser/model harness, not native rr subprocesses or Ghidra network code. Final
report-only updates use `[skip ci]`; the validated runtime/configuration code is unchanged.

## Remaining gates and sequence

- Complete positive native recording and two independent native replays on a PMU-capable
  Linux host. Keep whole-state/register equivalence and cursor export unclaimed until tested.
- The real Ghidra import/navigation/reopen gate is complete only for the documented original
  modeled fixtures/configuration; rr-native import and mid-transaction disconnect recovery
  remain unfinished.
- QEMU, large-trace storage and evidence-qualified causal analysis remain the subsequent
  roadmap stages. This milestone implements no speculative version of those modules while
  the prior native gate remains unresolved.
- No official release or tag, new paid cloud instance, unknown target execution or global
  machine/security setting change was performed.
