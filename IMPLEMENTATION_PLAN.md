# Implementation Plan

Phased plan for `runnerctl`. Phase 0 is documentation only and gates this
issue; later phases build the stdlib-only CLI foundation once product
requirements exist.

## Phase 0 — Project discovery and architecture (current phase)

Deliver the 8 documentation files (`docs/PROJECT_DISCOVERY.md`,
`docs/REQUIREMENTS.md`, `docs/architecture/ARCHITECTURE.md`,
`docs/decisions/DECISIONS.md`, `IMPLEMENTATION_PLAN.md`,
`IMPLEMENTATION_PROGRESS.md`, `TEST_REPORT.md`, `KNOWN_ISSUES.md`) plus an
additive pointer in `AGENTS.md`. No code changes.

Done means: all 8 files exist, the acceptance checks in the issue pass, and
`factory/checks.sh` still passes unchanged.

## Phase 1 — CLI foundation (not started)

Argument parsing in `src/cli.rs`, a crate error type in `src/error.rs`, and
subcommand dispatch from a thin `src/main.rs`, stdlib only.

Done means: `cargo run -- <args>` parses arguments and dispatches to a
subcommand; invalid input exits non-zero with a stderr message; unit tests
cover parsing and dispatch; `factory/checks.sh` passes.

## Phase 2 — Error handling and exit codes (not started)

Uniform error reporting: every fallible path returns the crate error type,
`main` maps it to stderr plus exit code.

Done means: no `unwrap`/`panic` on user input paths, tests cover error cases,
`cargo clippy --locked --all-targets -- -D warnings` passes.

## Phase 3 — Unit test coverage (not started)

Grow `#[cfg(test)]` coverage across all modules to the project's target.

Done means: `cargo test --locked` passes with meaningful coverage of the
foundation modules and `factory/checks.sh` passes.

## Later phases

Feature phases for `runnerctl` are intentionally undefined: no product
requirements exist in-repo yet (see `docs/REQUIREMENTS.md` and
`KNOWN_ISSUES.md`). They will be planned once requirements are defined.
