# Test Report

## Test strategy

- Unit tests in-module (`#[cfg(test)]`), run with `cargo test --locked`.
- A `compile_fail` doctest on `Id<T>` proving that `Id<Repository>` cannot be
  used as `Id<Workflow>` (compile-time type safety).
- Full validation through `factory/checks.sh`: `cargo fmt --all -- --check`,
  `cargo check --locked --all-targets`, `cargo clippy --locked --all-targets
  -- -D warnings`, `cargo test --locked`, `cargo build --locked`.

## Current status

`cargo test --locked` runs 10 unit tests — ID generation uniqueness, nil
sentinel, serde round-trip and invalid-ULID rejection (`src/id.rs`),
per-model serde round-trips (`src/domain.rs`), and config missing-file and
save/load round-trip (`src/config.rs`) — plus 1 doctest. Unit tests report
`test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured`; the doctest
passes by failing to compile, as intended.
