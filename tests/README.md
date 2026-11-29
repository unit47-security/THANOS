# Test layout

Cargo discovers engine and CLI integration tests in crates/thanos-cli/tests. Shared-model
unit tests live in core/trace. Fixtures are original, repository-owned synthetic data.
Run `cargo test --workspace --locked` from the workspace root. No native target is launched.
See docs/ACCEPTANCE.md for actual validation results and platform limitations.
