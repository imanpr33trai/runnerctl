# Architecture

Proposed architecture for `runnerctl`, consistent with the current skeleton
and the conventions in `AGENTS.md`.

## Constraints

- Standard library only: no external dependencies, and no dependency is added
  unless a future task requires one (`AGENTS.md`).
- Edition 2024, single binary crate named `runnerctl`.
- All building, formatting, linting and testing goes through `cargo`, and all
  validation goes through the `factory/checks.sh` commands.

## Layout

`src/main.rs` stays a thin entry point: it parses the process arguments and
delegates to modules under `src/`, keeping `main` itself free of logic.

Proposed module layout under `src/` (to be introduced when code lands, not in
Phase 0):

- `src/main.rs` — entry point; calls into the CLI module and exits with a
  status code.
- `src/cli.rs` — command-line argument parsing (stdlib `std::env::args`).
- `src/error.rs` — a single crate error type used by all modules.
- `src/commands/` — subcommand dispatch, one module per subcommand, each
  returning `Result<(), Error>`.

## Error handling

A crate-local error type in `src/error.rs` implementing `std::error::Error`;
`main` maps it to a message on stderr and a non-zero exit code. No panics on
expected input paths.

## Testing

Unit tests in-module (`#[cfg(test)]`) run with `cargo test --locked`. The
crate currently has zero tests. All validation additionally goes through
`cargo fmt --all -- --check`, `cargo check --locked --all-targets`,
`cargo clippy --locked --all-targets -- -D warnings`, and
`cargo build --locked` via `factory/checks.sh`.

## Scope note

This architecture introduces no features: it only describes how the
stdlib-only CLI foundation (argument parsing, subcommand dispatch, error
handling, unit tests) will be structured once feature requirements exist.
