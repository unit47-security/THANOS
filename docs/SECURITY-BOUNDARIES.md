# Security boundaries

This prototype reads data and reconstructs a synthetic state. The modeled engine does not execute traces or artifacts. The separate experimental rr
command can execute only our original built-in fixture under an explicitly selected rr
recorder on Linux; no arbitrary target executable is accepted. The Rust libraries have no unsafe blocks. It is not a sandbox, exploit analyzer or native deterministic recorder.

A valid digest is not a trusted producer signature. Metadata can be fabricated. A modeled
read matching a preceding write is an observation in supplied total order; it does not
prove physical execution, instruction semantics, a happens-before relation or causal data
flow. Cross-thread attribution has the same restriction. Missing, truncated, conflicting
or explicitly invalidated evidence remains unknown. Unknown reads do not initialize
memory. Checkpoint memory seeds state but supplies no write origin.

Trace input is size-limited before parsing. Range overflow and structural limits are
checked. CLI artifact hashing currently reads the supplied artifact into memory; use
trusted small fixtures, not an unbounded service endpoint. No network service is exposed.
A bounded libFuzzer/AddressSanitizer campaign was performed; it is not an independent
security audit or proof of general robustness. See the current acceptance report. Trace bytes, paths and error messages can contain
sensitive data; redact before sharing. Integration contracts must keep launch authorization,
network exposure, storage overlays and external software trust explicit.


Schema v2 adds scoped identities, mapping lifetimes and producer-declared coverage. Neither
complete coverage nor process identity is authenticated. Checkpoint seeking verifies the
entire modeled trace before caching; a malicious prefix cannot be bypassed through a later
checkpoint. Backward navigation does not reverse a native process. Provenance remains an
interpretation of supplied observations and can be queried on a trace with replay conflicts.

The native rr adapter is experimental and not a sandbox. It inherits the caller's OS
permissions and trusted rr/software environment. Its child timeout is a bounded supervisor,
not a cgroup disk/RSS limit. Its post-run file verifier rejects symlinks/special files and
caps artifact sizes. Failed directories contain diagnostics/partial artifacts and should be
reviewed before cleanup. No privileged configuration change or arbitrary target execution
is performed automatically. Tool availability alone never passes the recording E2E gate.


Native replay comparison consumes trusted self-generated rr recordings, clones verified
artifacts, and launches rr twice with isolated working directories. SHA-256 is not producer
authentication; a manifest/fixture hash does not sandbox forged native event streams.
No untrusted native stream was executed during this milestone. Positive native replay
acceptance remains blocked by absent hardware counters.

Ghidra export uses only literal loopback endpoints and a matching external client package.
The source is validated and replayed before connection. Data maps to an explicit display
layout; it does not become evidence of real CPU execution. UNKNOWN bytes are tagged unknown
and are never read back as current known evidence. The acceptance creates isolated settings,
cache, temp and project directories; it does not change an existing user project or bind a
public RMI port. Register mappings are explicit, bounded and validated before RMI creation.
