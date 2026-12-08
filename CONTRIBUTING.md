# Contributing to `ucrawl`

Contributions are welcome! Please keep changes focused, well-tested, and easy to review.

## Prerequisites

- A Rust toolchain meeting the minimum supported Rust version (`rust-version` in [Cargo.toml](Cargo.toml)) with `rustfmt` and `clippy` installed.
- Optional: [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) for local dependency license, ban, source, and advisory checks.

## Local Workflow

```bash
# Build
cargo build

# Run tests
cargo test

# Check formatting
cargo fmt --all -- --check

# Run Clippy with warnings denied
cargo clippy --all-targets -- -D warnings

# Run dependency policy checks (if cargo-deny is installed)
cargo deny check
```

## Pull Request Expectations

- Open an issue first for major feature changes or architectural changes so we can align on direction.
- Keep pull requests small and scoped to a single concern.
- Add or update unit/integration tests for bug fixes and new behavior (keep tests offline and deterministic; avoid live network calls in default tests).
- Ensure `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo deny check` pass before requesting review.
- Do not introduce dependencies with licenses incompatible with this project's MIT license.
