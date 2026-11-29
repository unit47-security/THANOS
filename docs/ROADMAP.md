# THANOS roadmap

Numbering follows the table agreed with the user. Current implemented extensions include points 10–11; native rr acceptance remains gated by point 9.
Completion requires the listed evidence; code presence alone does not validate a backend.

| Point | Phase | Deliverable / acceptance | Current status |
| --- | --- | --- | --- |
| 1 | CH-00 foundation | MIT Rust workspace, governance, build | Complete locally |
| 2 | CH-01 trace core | Versioned deterministic format, integrity, rejection tests | Complete; v1 retained |
| 3 | Initial CH-03 replay/provenance | Synthetic replay, divergence, bounded observed history | Complete; extended tests pass on macOS/Ubuntu |
| 4 | GitHub and cross-platform CI | Public code; green Linux/macOS/Windows build and tests | Complete: public repository; Linux/macOS/Windows quality jobs and Linux fuzz job passed |
| 5 | Format robustness | Fuzz target, bounded campaign, ambiguous-input and limit tests | Complete for the documented bounded campaign; not a general security proof |
| 6 | Extended trace core | Explicit processes/spaces, map/unmap, observation coverage | Implemented and tested as schema v2; v1 remains readable |
| 7 | Checkpoint navigation | Verified checkpoint resumes; forward/backward modeled navigation equal to linear replay | Implemented and tested; no native reverse execution |
| 8 | Extended provenance | Scoped range history, invalidations, explicit missing/conflicting origins | Implemented and tested; sampled coverage yields candidates only |
| 9 | rr recording adapter | Original program recorded on Linux; native hashes/version manifest verified | Code implemented; original ELF execution passes; actual rr recording blocked by unavailable hardware PMU on the provided EC2 host |
| 10 | rr replay/observations | Real replay control, cursor mapping and two coherent replays | Bounded two-process replay comparison implemented; successful native E2E remains blocked by point 9. Native cursor/state export unfinished |
| 11 | Ghidra Trace RMI | Real export/navigation with read-back E2E test | Real Trace RMI import, navigation and saved-project reopen validated for original fixtures on Ghidra 12.1.4/macOS ARM64 |
| 12 | QEMU record/replay | Original guest, repeatable replay, overlay/checkpoint E2E test | Design only |
| 13 | Large traces | Incremental storage/indexing with measured resource usage | Deferred |
| 14 | Experimental causal relationships | Every relationship exposes evidence/rule/limits | Deferred |
| 15 | Release candidate | Review, packaging and all declared capabilities validated | Deferred; no official release |

See [points 10–11 acceptance](ACCEPTANCE-010-011.md) and [points 3–9 acceptance](ACCEPTANCE-003-009.md) for commands, measurements and outstanding gates.
