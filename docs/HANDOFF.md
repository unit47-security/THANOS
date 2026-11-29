# THANOS — foundation handoff

Date: 2026-11-29. Status: **experimental foundation finalized for handoff**.
This closes the current engineering milestone; it does not declare the full roadmap or
native backend validation complete. No official release/tag is created by this handoff.

## Delivered

| Capability | Evidence/status |
| --- | --- |
| Trace v1/v2 integrity, validation and deterministic modeled replay | Implemented; unit/integration/CLI tests pass |
| Process/space scope, map/unmap, checkpoint navigation, bounded provenance | Implemented with conservative unknown/candidate semantics |
| rr original-fixture recorder and two-process replay comparator | Implemented; positive native recording/replay remains blocked by missing CPU PMU on the available Linux host |
| Ghidra Trace RMI modeled-state export and navigation | Genuine Ghidra 12.1.4/JDK21/macOS ARM64 tests pass, including independent saved-project reopen |
| Cross-platform core quality | 36 Rust tests, Python endpoint checks, formatting, Clippy, release builds and CLI smoke checks pass on hosted Linux/macOS/Windows |
| QEMU, large-trace storage and causal analysis | Subsequent roadmap phases; unimplemented |

Code/configuration validated by [CI run 46237289700](https://github.com/unit47-security/THANOS/actions/runs/46237289700)
at commit `22475fb6230c5b3e38b98ae4385bd0a1289e859e`. Subsequent changes before this handoff
are documentation and evidence only. Full reports: [current acceptance](ACCEPTANCE-010-011.md),
[roadmap](ROADMAP.md), [security boundaries](SECURITY-BOUNDARIES.md).

## Local delivery

`dist/` contains a source snapshot ZIP, the locally verified macOS ARM64 CLI bundle,
SHA256SUMS and a handoff manifest identifying the source commit and hashes. The source
snapshot is the portable delivery for the later Windows server; a Windows executable has
not been packaged or tested on that dedicated server. Build evidence from hosted Windows
CI does not certify an RDP session, that server's hardware, or external Ghidra integration.

Packages exclude .git, work directories, credentials, caches, virtual environments, Ghidra/
JDK installations, remote-server configuration and native partial-recording artifacts.
The macOS bundle includes the original fixtures, license, notices and handoff information.
The bundle is an engineering artifact, not a signed/notarized installer or an official
release. SHA-256 provides integrity, not publisher authentication.

## Subsequent Windows session

Use [WINDOWS-VALIDATION.md](WINDOWS-VALIDATION.md) once the user supplies access. No Windows
connection is configured or attempted in this handoff. Keep experiments in a dedicated
THANOS directory and retain actual command outputs. Core/Ghidra work on Windows is a
separate acceptance gate; the existing Ghidra acceptance launcher is macOS/POSIX-specific
and must be adapted and tested for the Windows venv/GUI environment.

The current rr adapter requires Linux x86-64 and working PMU access. A Windows RDP session
alone does not satisfy that prerequisite. Do not mark native replay complete or silently
substitute modeled replay. Determine the actual environment before choosing a compatible
Linux backend or the later QEMU system-replay path.

## Resuming work

1. Validate the dedicated Windows host and build/run the core there.
2. Adapt and genuinely verify Ghidra RMI/navigation on that host, preserving unknownness
   and process/thread/space identity; do not infer success from plan generation.
3. Resolve the native recording/replay prerequisite on a compatible Linux environment.
4. Continue QEMU, then measured large-trace storage, then evidence-qualified causal work.

The local main branch follows GitHub. Earlier local engineering histories remain on
local/mission-003-009 and local/phase-010-011. Nothing in those branches substitutes for
the published acceptance evidence.
