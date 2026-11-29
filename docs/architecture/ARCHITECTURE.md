# Architecture

Architecture for `runnerctl`, consistent with the landed domain and
configuration slice and the conventions in `AGENTS.md`.

## Constraints

- Edition 2024. The crate started standard-library-only; the domain and
  configuration slice added the `toml`, `serde`, `ulid`, `thiserror` and
  `dirs` dependencies because the task required them. No further dependency
  is added unless a task requires one (`AGENTS.md`).
- One library target (`src/lib.rs`) plus a thin binary (`src/main.rs`) in the
  `runnerctl` package.
- All building, formatting, linting and testing goes through `cargo`, and all
  validation goes through the `factory/checks.sh` commands.

## Layout

`src/main.rs` stays a thin entry point: it returns `runnerctl::Result<()>`,
loads the configuration with `?`, and keeps `main` itself free of logic.

Landed module layout under `src/`:

- `src/main.rs` — entry point; loads the config and returns
  `runnerctl::Result<()>`, so failures print to stderr and exit non-zero.
- `src/lib.rs` — library root exposing the public modules and re-exporting the
  key types.
- `src/id.rs` — typed ULID identifiers `Id<T>`; the phantom type parameter
  keeps IDs of different domain types apart at compile time.
- `src/domain.rs` — core domain models (`Repository`, `Workflow`, `Job`,
  `Step`) with typed IDs and serde derives.
- `src/config.rs` — TOML configuration at `~/.config/runnerctl/config.toml`
  with `Config::load()` (missing file yields an empty config) and
  `Config::save()`; holds the optional `github_token`.
- `src/github.rs` — async GitHub REST API client (`GitHubClient`) built on
  `reqwest` (rustls TLS) and `tokio`: `get_user()` validates a token via
  `GET /user`, `list_repos()` fetches `GET /user/repos`. The API base URL is
  the `https://api.github.com` constant; a 401 maps to a clean
  "invalid GitHub token" CLI error.
- `src/error.rs` — the single crate error type (`Error`, `Result`) used by all
  modules.

Planned but not yet landed: `src/cli.rs` for command-line argument parsing
(stdlib `std::env::args`) and `src/commands/` for subcommand dispatch, one
module per subcommand, each returning `Result<(), Error>`.

## Error handling

A crate-local error type in `src/error.rs` (thiserror) implementing
`std::error::Error`; `main` returns `runnerctl::Result<()>`, so the runtime
maps it to a message on stderr and a non-zero exit code. No panics on
expected input paths.

## Testing

Unit tests in-module (`#[cfg(test)]`) plus a `compile_fail` doctest on
`Id<T>` proving that a cross-type ID assignment does not compile; run with
`cargo test --locked`. The crate currently has 10 unit tests and 1 doctest.
All validation additionally goes through
`cargo fmt --all -- --check`, `cargo check --locked --all-targets`,
`cargo clippy --locked --all-targets -- -D warnings`, and
`cargo build --locked` via `factory/checks.sh`.

## Scope note

The domain and configuration slice adds typed IDs, four domain models and
TOML config; the CLI foundation (argument parsing, subcommand dispatch)
remains to be built once feature requirements exist.
