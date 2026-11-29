# Bounded fuzzing

The `trace` libFuzzer target exercises raw v1/v2 decoding and deterministic roundtrips,
then re-seals structure-aware mutations of the original v2 fixture to reach state-machine
and provenance code past the integrity gate. It never launches rr or a target program.

```sh
rustup toolchain install nightly-2026-11-29 --profile minimal
cargo +nightly-2026-11-29 install cargo-fuzz --version 0.13.2 --locked
cargo +nightly-2026-11-29 fuzz run trace -- -max_total_time=45 -max_len=16384 -rss_limit_mb=1024 -seed=47009
```

AddressSanitizer is enabled by cargo-fuzz. Generated corpus/artifacts and build output are
ignored; three original seeds and the fuzz lockfile are committed. CI runs a shorter
30-second campaign on Linux. A bounded successful campaign is evidence for tested inputs,
not proof that every malformed trace is safe. See the current acceptance report for actual
runs, resource observations and untested dimensions. Full-size 16 MiB rejection is a
regression test; this short fuzz campaign caps generated inputs at 16 KiB.
