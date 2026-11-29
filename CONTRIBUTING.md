# Contributing

Use Rust 1.91.1; commit Cargo.lock. Run the four quality commands in README before a PR.
Add original fixtures and regression tests for behavior changes. Document schema changes,
resource limits, missing evidence and compatibility. Keep crates modular and avoid unsafe
code. Native execution is restricted to the original rr fixture on an explicitly prepared
Linux host; do not add unknown targets or privileged host changes to default tests. Integrations must remain marked unavailable
until reproducible end-to-end tests pass. Never claim synthetic tests prove native replay.

Submit focused changes under MIT. Do not submit secrets or third-party memory dumps.
