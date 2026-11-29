# rr recording and replay comparison

Experimental Rust implementation: crates/thanos-rr. Linux x86-64 original-fixture only.

```sh
thanos rr record-fixture --rr /usr/bin/rr --output NEW_RECORDING --json
thanos rr verify NEW_RECORDING --json
thanos rr replay-compare NEW_RECORDING --rr /usr/bin/rr --output NEW_COMPARISON --json
```

Replay comparison requires a valid successful recording, exact rr version agreement and
GNU timeout. It checks the recording, copies native artifacts to two independent directories,
starts **two independent `rr replay -a` processes**, checks exact original-fixture stdout and
backend exit status, and re-verifies the original source artifacts before/after execution.
A success comparison is written atomically only after both replays succeed and agree.
Failure retains diagnostics/observations but no successful comparison marker.

Compared evidence is deliberately limited to backend exit status and emitted fixture byte
values (`AB\n`, including byte length and SHA-256). Stderr is retained and hashed but not
compared because it is backend diagnostics. Whole-memory/register equivalence and native
cursor-to-event export are **not** implemented or implied by equal stdout.

The available Ubuntu EC2 host still has no CPU PMU. Recording fails before a valid manifest
exists, so **no successful pair of native replays has been run**. The comparison algorithm
has unit/CLI rejection tests; those do not certify native E2E execution. Capability flags
for validated recording/replay stay false. Do not replace this gate with a synthetic model,
mock backend or a direct execution of the fixture.

Use only trusted self-generated rr artifacts: hashes detect changes but do not authenticate
a forged rr stream or sandbox its replay. A matching fixture file hash alone does not prove
that arbitrary supplied native logs contain only that program's execution.

[Contracts](../../docs/INTEGRATIONS.md) · [current acceptance](../../docs/ACCEPTANCE-010-011.md).
