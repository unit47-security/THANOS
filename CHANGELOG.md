# Changelog

## Unreleased — Mission 001

- Modular Rust foundation and cross-platform CI definition.
- Version 1 typed trace envelope, canonical serialization and SHA-256 integrity.
- Bounded synthetic forward replay, checkpoint validation and first divergence.
- Byte-level observed write provenance, overlap/partial writes and unknown evidence.
- JSON CLI, original fixtures, negative and tamper tests.
- Documented rr, QEMU and Ghidra adapter contracts; no operational adapters.

## Unreleased — roadmap points 3–9

- Strict duplicate-key and numeric identity/address alias rejection for v1/v2.
- Schema v2 with process/address-space scope, map/unmap, permissions and declared coverage.
- Verified checkpoint seeks and bidirectional modeled timeline navigation.
- Scoped range write/invalidation history; conservative sampled/conflicting origins.
- Experimental original-fixture rr recorder, manifests and artifact verification.
- libFuzzer/AddressSanitizer harness and cross-platform/scoped CI checks.
- Ubuntu native recorder attempt fails explicitly at perf hardware-counter access.

## Unreleased — native replay and Ghidra integration

- Experimental two-process native rr replay comparison with immutable input checks and
  explicitly limited stdout/exit observations; native success gate remains blocked by PMU.
- Validated Rust Ghidra display plans and official Python Trace RMI transport.
- Genuine Ghidra navigation/read-back, UNKNOWN state and register/address-space isolation.
- Independent JVM saved-project reopen acceptance for original v1 and v2 fixtures.
- Input/endpoint/replacement rejection tests and scoped capability declarations.

## Foundation handoff — 2026-11-29

- Finalized the current experimental milestone, delivery/status documentation and a
  dedicated Windows validation handoff. No full-roadmap completion or official release.
- Prepared source and macOS ARM64 engineering artifacts with commit/hash manifests;
  dedicated Windows host and positive native rr acceptance remain outstanding.
