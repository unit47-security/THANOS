# Integration contracts — design only

QEMU remains design-only. Ghidra now has a validated bounded modeled-state Trace RMI exporter
(see integrations/ghidra/README.md). rr has experimental original-fixture recording
code (`implemented: true`), but its successful-recording gate remains false after the
Ubuntu test failed. Ghidra reports a scoped RMI export/navigation E2E pass; native rr validation stays false.
Doctor never infers operational capability from an executable's presence. These contracts
are proposed THANOS interfaces, not implemented backend APIs. Native trace import is
rejected by schema v1's synthetic backend gate.

## Common adapter protocol

A future adapter accepts an explicit `AdapterRequest` containing backend/version,
execution/session IDs, artifact path + SHA-256, architecture/platform, output directory,
resource limits and user-approved launch arguments (argument vector, never shell text).
`probe()` returns availability, exact external version, supported operations and failure
reasons. `record(request)` returns a manifest only after process success, durable output,
checksums and coverage declaration. `open(manifest)` validates versions and checksums.
`seek(cursor)` returns backend cursor + observed state; `export(range)` emits ordered
THANOS events with source cursor per event and explicit gaps. Failure returns typed
unsupported/dependency/integrity/divergence/backend errors, never fabricated success.

The manifest must retain native artifacts unchanged, exact versions/arguments, target
hashes, ordering rules, omitted data, address-space mapping and normalization version.
Native cursor -> THANOS event ID mapping is stored, not inferred from timestamps. Future
schema changes are required for native backend IDs and multiple address spaces. Exporting
a sparse debugger sample must never be advertised as exhaustive memory-write history.

## rr process adapter

External requirements: Linux, an rr-supported CPU/kernel/performance-counter environment,
rr and GDB versions pinned in the manifest. Proposed recording launch: `rr record -o
OUTPUT -- PROGRAM ARGS`; replay: `rr replay TRACE_DIR`, controlled through a dedicated
GDB integration. Validate actual CLI flags against the pinned release before implementation.
Cursor: rr event/ticks + task identity, with explicit mapping to ordered exported events.
Capture exit status, native trace directory hashes and register/memory coverage. rr's
native recording is not an instruction/memory write stream: use debugger observations or
additional instrumentation and declare gaps. Do not assume parallel execution fidelity,
unsupported device access or all kernel interactions are covered. No macOS/Windows rr
support is claimed. E2E gate: compile our own tiny program on Linux, record/replay it,
compare checkpoint bytes and registers twice, then verify exported cursor mappings.

Sources: [rr documentation](https://rr-project.org/),
[rr project and requirements](https://github.com/rr-debugger/rr).

## QEMU whole-system adapter

External requirements: pinned qemu-system build with record/replay support, supported
machine/devices, immutable base disk and explicit overlays. Use TCG/icount and
`-icount shift=auto,rr=record,rrfile=LOG` then `rr=replay`. Each block device needs
blkreplay plumbing; explicitly disable networking with `-net none` or configure replay
filters. Preserve machine options, firmware/disk hashes and initial snapshot. KVM is not
the proposed execution path. Cursor: replay instruction count + snapshot identity via
QMP replay queries/seek facilities verified against the pinned QAPI. Memory export must
declare virtual vs physical address space; native replay logs alone do not enumerate
all writes. E2E gate: original tiny guest, disk overlay isolation, record/replay twice,
seek to a known checkpoint and verify bytes/cursor; test unsupported device rejection.

Source: [QEMU record/replay](https://www.qemu.org/docs/master/system/replay.html).

## Ghidra Trace RMI adapter

External requirements: pinned Ghidra Debugger distribution, its compatible Python
`ghidratrace` package and Java/Python requirements for that release. Ghidra is the server
and the adapter the Trace RMI client. Use a user-configured loopback connection only.
Proposed export: create trace with explicit language/compiler mapping; start transactions,
create snapshots, populate memory/register observations, and commit. Map each event ID
to a signed snapshot key stored in a side table (reject u64 values above i64::MAX rather
than wrap). Unknown bytes must remain unknown in Ghidra. Timeline selection navigates
observations; it does not execute the target. Initial capability is export/navigation,
not live record/replay. E2E gate: connect to real Ghidra, export original fixture, navigate
snapshots 10/11/12 and read back 0x41/0x41/0x42 with exact thread/register mapping; rollback
on disconnect and validate saved/reopened trace. The implemented bounded subset and actual connection results are documented below.

Sources: [TraceRmiService](https://ghidra.re/ghidra_docs/api/ghidra/app/services/TraceRmiService.html),
[official Python client](https://github.com/NationalSecurityAgency/ghidra/blob/master/Ghidra/Debug/Debugger-rmi-trace/src/main/py/src/ghidratrace/client.py).

Research date: 2026-11-29. Upstream master documentation can change; pin versions before
implementing. The tests in this repository do not substitute for these E2E gates.

## Implemented rr recording subset (points 3–9)

Commands: `rr probe`, `rr record-fixture --output NEW_DIRECTORY [--rr PATH]`, and
`rr verify DIRECTORY`. GNU timeout supervises recorder/pack calls with 30-second deadlines.
Only the built-in original Linux x86-64 ELF is accepted: it changes one stack byte from
0x41 to 0x42 and then newline, writing each value to stdout. No arbitrary target path,
custom shell command or recorder flags are accepted. The matching assembly is in
fixtures/rr/fixture.S; the generated ELF layout has unit tests and was directly executed
on Ubuntu with stdout hex 41420a and exit 0.

A successful record additionally requires exact stdout, exit 0, successful `rr pack` and
nonempty checked native artifacts. The versioned manifest retains rr version, target hash,
argument vector, native file hashes/sizes, stdout hash, coverage and replay_validated=false.
`verify` checks those artifacts without invoking rr. SHA-256 manifests are not signatures.
Failures retain logs and partial output, never a success manifest. Post-run artifact limits
are 128 MiB, 4096 files, depth 16; symlinks and special files are rejected. These are not
runtime disk quotas or a sandbox. Partial directories are never reused or overwritten.

Tested external rr: Ubuntu package 5.7.0-2ubuntu0.24.04.1 (reports rr version 5.7.0).
The available EC2 host denied perf_event_open; generic branch and raw rr-counter diagnostics
also failed as root. No global sysctl, IAM, security-group or SSH change was made. A capable
Linux host is still required for successful native recording acceptance. Point 10 native
replay/export is deliberately outside this implementation.

Flag references: [official record implementation](https://github.com/rr-debugger/rr/blob/master/src/RecordCommand.cc),
[official replay implementation](https://github.com/rr-debugger/rr/blob/master/src/ReplayCommand.cc).
Actual acceptance is pinned to the tested installed version, not inferred from upstream master.


## Current points 10–11 implementation

The earlier contracts are the design baseline. Implemented subsets and actual tests now
live in integrations/rr/README.md and integrations/ghidra/README.md. Native replay comparison
code uses two independent processes and compares only declared stdout/exit observations;
no successful native execution is claimed on the PMU-less host. Ghidra's actual RMI
export/navigation and independent saved-project reopen passed on macOS ARM64, Ghidra 12.1.4
and JDK 21. These imported sources are synthetic v1/v2 observations, not rr-native traces.
See ACCEPTANCE-010-011.md for the exact evidence and unfinished cursor/native-state work.
