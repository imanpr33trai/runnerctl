# Requirements

Functional requirements identifiable in the repository today.

## Current requirements (skeleton only)

1. The crate builds with `cargo build --locked`.
2. The binary runs with `cargo run --` and prints `Hello, world!`.
3. The repository passes `factory/checks.sh` (`cargo fmt --all -- --check`,
   `cargo check --locked --all-targets`, `cargo clippy --locked --all-targets
   -- -D warnings`, `cargo test --locked`, `cargo build --locked`).

## Product requirements

No product or feature requirements for `runnerctl` are defined anywhere in
the repo yet — none exist beyond the skeleton behavior above. The intended
purpose of the tool is not specified in-repo; that gap is tracked in
`KNOWN_ISSUES.md` and must be resolved before any feature work begins.
