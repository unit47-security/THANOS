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
