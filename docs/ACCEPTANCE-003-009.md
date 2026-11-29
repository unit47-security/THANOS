# Roadmap points 3–9 — validation record

Date: 2026-11-29. Experimental candidate; no official release.

## Implemented

- Retained v1 behavior and fixture; strict object duplicate-key and numeric identity/address
  alias rejection; corrected old-write attribution after a conflicting intervening read.
- Scoped schema v2 with process/thread/address-space identity, mappings and permissions,
  map/unmap lifetimes, declared complete/sampled observation coverage and collection limits.
- Verified checkpoint sessions; exact-checkpoint resumes and arbitrary forward/backward
  modeled seeks agree with linear replay. Full-prefix verification cannot be bypassed.
- Scoped range history with write/gap/map/unmap evidence; byte-specific unknown reasons,
  bounded history, writer identity, sampled candidate distinction and no causal inference.
- Experimental rr original-fixture recorder, native artifact manifest/verifier and explicit
  failure paths. Native replay/export (point 10) remains outside scope.
- Public GitHub repository created through the user's existing Safari session after the
  UNIT-47 token could not create it. Publication/hosted CI results are recorded below.

## Local macOS ARM64 checks

Rust 1.91.1 (ed61e7d7e); isolated toolchain under /private/tmp/thanos-cargo and
/private/tmp/thanos-rustup. Actual commands, from the repository:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo build --workspace --release --locked --offline
```

All passed: 28 tests, zero failures/ignored; optimized CLI built. Tests include nine scoped
v2 cases plus v1 regressions and CLI integration. Native rr availability is not claimed
on macOS. Original-fixture ELF bytes/layout are unit-tested; no unknown binary was executed.

## Bounded fuzz campaign

Actual toolchain: nightly 1.102.0 (6181cc4f0, nightly-2026-11-29), cargo-fuzz 0.13.2,
libfuzzer-sys 0.4.13, AddressSanitizer enabled. Command:

```sh
cargo +nightly fuzz run trace -- -max_total_time=45 -max_len=16384 -rss_limit_mb=1024 -seed=47009
```

Completed with exit 0: **62047 executions in 46 seconds**, libFuzzer final coverage counter
4731, features 11585, observed RSS 485 MiB. No crash or sanitizer error detected in that
bounded campaign. These are libFuzzer counters, not percentages or a complete security
assessment. It exercises raw decoding and re-sealed mutations reaching modeled replay and
provenance. Generated inputs were capped at 16 KiB; separate tests cover 16 MiB rejection.
Native rr subprocesses are not fuzzed. The full local log is retained in ignored work/
(fuzz-trace.log); reproducible harness, lockfile and original seeds are committed.

## Ubuntu server validation

Authorized existing host: Ubuntu 24.04 x86-64, kernel 7.0.0-1014-aws, EC2 t3.medium,
Intel Xeon Platinum 8259CL. Access through existing AWS SSO/SSM; no SSH key was needed.
Work directory: `/home/ssm-user/thanos-mission-003-009`, commands run as `ssm-user`.
Rust 1.91.1 and official Ubuntu GCC/binutils/rr packages were extracted locally; no global
package installation, sysctl, IAM, security-group, firewall or SSH changes were made.

The initial transferred candidate passed cargo test (26 tests), Clippy with -D warnings
and release build. The final source archive (local code commit 0326cde) passed formatting,
Clippy with -D warnings, all 28 tests, and release build. Its tar.gz SHA-256 is
`99879e55202bf883a2ce8cbc781dcaab21f7fe379af678962cc861ef771c3ffa`.
Final JSON command results are recorded below.
Exact source snapshots are identified by SHA-256 in the local/remote work evidence.

### Actual native rr attempt

External software: Ubuntu rr package 5.7.0-2ubuntu0.24.04.1, reports `rr version 5.7.0`.
Commands through the built CLI:

```sh
thanos rr probe --rr LOCAL_TOOLS/usr/bin/rr --json
thanos rr record-fixture --rr LOCAL_TOOLS/usr/bin/rr --output NEW_DIRECTORY --json
```

Probe found rr and Linux x86-64, with recording_e2e_passed=false. The actual record returned
exit 2; rr exited 1 with `Permission denied to use 'perf_event_open'`. No successful manifest
was created. The generated original fixture was then directly executed: exit 0, stdout
hex **41420a** (`AB\n`), SHA-256
`1d1e9c3690c5147e3a6195d00ad09da322c1008f1df2c6f7059d06c915a35530`.

Read-only PMU diagnostics as root also failed: `branches:u` and raw `r5101c4:u` were not
supported. Sysfs exposed breakpoint/kprobe/msr/power/software/tracepoint/uprobe event
sources and no CPU PMU. The nonprivileged perf_event_paranoid value was 4 and was unchanged.
Therefore successful native recording acceptance for **point 9 remains blocked on this
host**. Merely running the original program does not pass that gate. A compatible Linux
host exposing the required PMU is needed; no new paid EC2 instance was created.

## Final publication and CI

Code published at https://github.com/unit47-security/THANOS using the UNIT-47 connector;
Git CLI had no HTTPS credential. The published code tree at abf1258 matches the local
code candidate. The initial hosted run passed Linux/macOS; Windows caught CRLF checkout
conversion of the hashed original.txt artifact. Added .gitattributes to preserve evidence
bytes (rather than changing the expected SHA-256). The corrected hosted run passed all jobs.
No tag or official release.

The reproducible scripts/validate_cli.py passed 15 macOS release CLI invocations plus two
byte-identical repeat replays. Full actual JSON is in validation/macos-cli.json.


### Final hosted CI evidence

Validated code/configuration commit: `605fa388fa2bceb7c677a1b0b60d2d3e3c333097`.
[GitHub Actions run 46235244991](https://github.com/unit47-security/THANOS/actions/runs/46235244991)
completed successfully:

| Job | Result |
| --- | --- |
| Ubuntu quality | PASS: formatting (workspace and fuzz), Clippy, 28 tests, release build and CLI checks |
| macOS quality | PASS: formatting (workspace and fuzz), Clippy, 28 tests, release build and CLI checks |
| Windows quality | PASS: formatting (workspace and fuzz), Clippy, 28 tests, release build and CLI checks |
| Linux libFuzzer/ASan | PASS: 10100 runs in 31 seconds; observed RSS 464 MiB; no detected crash |

Machine-readable observations: [github-ci.json](validation/github-ci.json),
[macos-cli.json](validation/macos-cli.json), [ubuntu-summary.json](validation/ubuntu-summary.json).
The Ubuntu acceptance runner passed 15 commands and repeatability checks; all **13**
host-independent result hashes match macOS exactly (doctor/backend availability excluded).
The original scoped fixture generator reproduced the committed fixture without a diff.

Final updates after that validated commit are documentation/evidence only and use `[skip ci]`
to avoid repeating unchanged code checks. The local-only engineering history is preserved
on branch `local/mission-003-009`; local `main` follows the connector-published GitHub history.

## Scope conclusion

Points **3–8** meet their stated bounded acceptance gates. Point **9** has recording adapter
code, an original executable fixture and genuine failure-path evidence, but its successful
native recording gate is **not complete** on the provided EC2 host. Capability declarations
remain false for validated rr recording/replay. No official release, tag, new EC2 instance
or speculative module beyond point 9 was created.
