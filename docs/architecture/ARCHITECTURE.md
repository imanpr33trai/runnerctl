# Architecture

Architecture for `runnerctl`, consistent with the landed workspace
foundation, domain and configuration slice, and GitHub auth/repo-list slice,
and the conventions in `AGENTS.md`.

## Constraints

- Edition 2024. The repo started standard-library-only; the domain and
  configuration slice added the `toml`, `serde`, `ulid`, `thiserror` and
  `dirs` dependencies, the workspace foundation added `clap`, `tracing` and
  `tracing-subscriber`, and the GitHub slice added `reqwest` (rustls TLS) and
  `tokio` because the tasks required them. No further dependency is added
  unless a task requires one (`AGENTS.md`).
- A Cargo workspace (`members = ["crates/*"]`, resolver 2) with shared
  dependency versions in `[workspace.dependencies]` at the root.
- All building, formatting, linting and testing goes through `cargo`, and all
  validation goes through the `factory/checks.sh` commands.

## Layout

Five crates under `crates/`:

- `crates/runnerctl/` — the `runnerctl` binary; `src/main.rs` parses the
  CLI, initializes the JSON `tracing` subscriber (controlled by `RUST_LOG`;
  the global `--quiet`/`-q` and `--json` flags force level `error`) and
  delegates to `runnerctl_cli::run_cli()`, returning
  `runnerctl_error::Result<()>` so failures print an error message on stderr
  and exit with the error class's code (see Error handling).
- `crates/runnerctl-cli/` — `clap` command parsing and the `run()` entry
  point in `src/lib.rs`: the `github` group with `auth login|status|logout`
  and `repo list`, executed on a `tokio` runtime; the `ssh` group with
  `ssh profile add|list|show|remove` for managing SSH connection profiles,
  executed synchronously; the `fleet` group with `fleet create|list|inspect`
  for managing runner fleets; the `config` group with
  `config init|validate|show` for the config file; the `doctor` command with
  environment diagnostics (optional `--online` token validation); the
  `completions <bash|zsh|fish>` subcommand generating shell completion
  scripts via `clap_complete`; and the `tui` subcommand, run on a `tokio`
  runtime, launching the interactive terminal UI. The global `--json` flag
  makes every non-TUI, non-completions command print one compact
  machine-readable JSON document on stdout instead of human text.
- `crates/runnerctl-domain/` — core types and configuration:
  - `src/lib.rs` — library root exposing the public modules and re-exporting
    the key types.
  - `src/id.rs` — typed ULID identifiers `Id<T>`; the phantom type parameter
    keeps IDs of different domain types apart at compile time.
  - `src/domain.rs` — core domain models (`Repository`, `Workflow`, `Job`,
    `Step`) with typed IDs and serde derives, plus the GitHub API response
    type `RepositoryListItem`.
  - `src/config.rs` — TOML configuration at `~/.config/runnerctl/config.toml`
    with `Config::load()` (missing file yields an empty config) and
    `Config::save()`; holds the optional `github_token` and a map of
    `ssh_profiles` keyed by label.
  - `src/github.rs` — async GitHub REST API client (`GitHubClient`) built on
    `reqwest` (rustls TLS) and `tokio`: `get_user()` validates a token via
    `GET /user`, `list_repos()` fetches `GET /user/repos`. The API base URL is
    the `https://api.github.com` constant; a 401 maps to a clean
    "invalid GitHub token" CLI error.
  - `src/ssh.rs` — SSH connection profiles (`SshProfile`) with fields
    `label`, `host`, `port`, `user`, `identity_file`, `known_hosts_file`,
    `extra_args`; persisted in `Config::ssh_profiles` map keyed by label.
  - `src/registry.rs` — SQLite-backed fleet registry (`FleetRegistry`) at
    `~/.local/share/runnerctl/runnerctl.db` (via `runnerctl-store`, with a
    one-time import of a legacy `~/.config/runnerctl/fleet.toml`) with
    `Runner` lifecycle
    (`Requested`→`Provisioning`→`Ready`/`Failed`→`Running`/`Idle`→`Terminated`).
  - `src/tailscale.rs` — Tailscale peer domain models (`Peer`, `PeerId`,
    `PeerStatus`, `TransportType`, `PeerTags`) and JSON parsing via
    `parse_tailscale_status` for `tailscale status --json` output.
- `crates/runnerctl-store/` — the SQLite storage layer (`Store`) built on
  rusqlite (bundled): a versioned-migration database at
  `~/.local/share/runnerctl/runnerctl.db` opened with `foreign_keys = ON` and
  an integrity check; holds the runner rows, an append-only event log
  (`events`, surfaced by `fleet events`) and a `meta` key/value table, plus
  the crash-safe one-time import of the legacy `fleet.toml` registry (renamed
  to `fleet.toml.imported` after a successful import).
- `crates/runnerctl-error/` — the shared error type (`Error`, `Result`,
  `Context` trait) used by all crates.
- `crates/runnerctl-tui/` — the interactive terminal UI behind
  `runnerctl tui` (ratatui + crossterm): an app shell (raw mode, alternate
  screen, render loop dispatching every key to a central `Action` enum,
  terminal restore on quit/error/panic) and four screens — Overview, Fleet
  with runner details, SSH profiles with details, and Repositories, whose
  GitHub fetch runs in a spawned tokio task reporting through an mpsc
  channel so nothing blocks the render thread.

## Error handling

A shared error crate `crates/runnerctl-error/` (thiserror) implementing
`std::error::Error`; `main` returns `runnerctl_error::Result<()>`, so the
runtime maps it to a message on stderr and a non-zero exit code. No panics on
expected input paths.

Exit codes are pinned per error class by `Error::exit_code()` and
`Error::class()`:

| code | class (`class()`) | variants |
|---|---|---|
| 0 | — | success |
| 1 | `general` | `Io`, `Cli`, `Context`, and doctor reporting failed checks |
| 2 | — | clap usage errors (clap's own) |
| 10 | `config` | `ConfigIo`, `ConfigParse`, `ConfigWrite`, `Dirs` |
| 11 | `registry` | `RegistryIo`, `RegistryParse`, `RegistryWrite`, `Store` |
| 12 | `not_found` | `NotFound` |

With the global `--json` flag, every non-TUI, non-completions command prints
exactly one compact JSON document on stdout; on failure, main instead prints
exactly one JSON error object `{"error":{"code":"<class>","message":"…"}}` on
stderr and exits with the class's code. Clap's own usage errors always stay
human on stderr with exit 2.

## Testing

Unit tests in-module (`#[cfg(test)]`) plus a `compile_fail` doctest on
`Id<T>` proving that a cross-type ID assignment does not compile; run with
`cargo test --locked`. The workspace currently has 67 unit tests and 1
doctest. `GitHubClient`'s live HTTP behavior (request query/headers, 401
mapping, other HTTP errors, end-to-end command output) is covered by the
manual network checks documented in `TEST_REPORT.md`, because no mock HTTP
server dependency is added. All validation additionally goes through
`cargo fmt --all -- --check`, `cargo check --locked --all-targets`,
`cargo clippy --locked --all-targets -- -D warnings`, and
`cargo build --locked` via `factory/checks.sh`.

## Scope note

Landed so far: the workspace foundation, the domain and configuration slice,
the CLI foundation with the `github auth` / `github repo` command group, and
the shared error crate. Workflow and run management against the GitHub
Actions API remains for later feature phases once product requirements
exist (see `IMPLEMENTATION_PLAN.md` and `KNOWN_ISSUES.md`).
