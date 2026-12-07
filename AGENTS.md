# AGENTS.md

`runnerctl` is a Rust command-line tool (edition 2024). It started standard-library-only; the domain and configuration slice added the `toml`, `serde`, `ulid`, `thiserror` and `dirs` dependencies. The workspace foundation added `clap`, `tracing`, and `tracing-subscriber`. Keep changes small, use `cargo` for everything, and avoid adding a dependency unless the task requires one.

## Workspace layout

The repo is a Cargo workspace (`members = ["crates/*"]`, resolver 2):

- `crates/runnerctl/` — the `runnerctl` binary; `main()` parses the CLI, initializes the JSON `tracing` subscriber (controlled by `RUST_LOG`; the global `--quiet`/`-q` and `--json` flags force level `error`) and delegates to `runnerctl_cli`.
- `crates/runnerctl-cli/` — `clap` command parsing and the `run()` entry point: the `config` group (`init`, `validate`, `show`), the `doctor` command and the `completions <bash|zsh|fish>` generator; the global `--json` flag makes every non-TUI command print one machine-readable JSON document.
- `crates/runnerctl-tui/` — the interactive terminal UI behind `runnerctl tui` (ratatui + crossterm): app shell with a central `Action` dispatch plus the Overview, Fleet, SSH profiles and Repositories screens; GitHub data loads in tokio tasks off the render thread.
- `crates/runnerctl-domain/` — core domain types (`Runner`, `Job`, `Repository`) plus the SQLite-backed fleet registry: `FleetRegistry` in `src/registry.rs`, persisted via `runnerctl-store` at `~/.local/share/runnerctl/runnerctl.db` (with a one-time import of a legacy `~/.config/runnerctl/fleet.toml`), loaded on startup and written on every mutation (same pattern as `Config`).
- `crates/runnerctl-store/` — the SQLite storage layer (rusqlite, bundled): `Store` in `src/lib.rs`, a versioned-migration database with `foreign_keys`, integrity checks and transactions; holds the runner rows, an append-only event log (`fleet events`) and the legacy-import flag.
- `crates/runnerctl-error/` — `Error` enum, `Result` alias, `Context` trait.

Shared dependency versions live in `[workspace.dependencies]` at the root.

## Fresh checkout

Install a Rust toolchain with `rustup` (cargo 1.100+), then run `cargo build`.
There are no env files to copy and no services to start. Run the CLI with
`cargo run -- <args>` from the repo root.

## Validation

Run the same checks the factory's gate runs, from the repo root:

```bash
cargo fmt --all -- --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```

`factory/checks.sh` runs all of them. Keep checks non-interactive and never rewrite files in a check: no `cargo fmt` without `--check`, no snapshot updates.

`.github/workflows/release.yml` (separate from `ci.yml`) builds and publishes multi-platform releases on `v*` tag pushes; manual `workflow_dispatch` runs are a non-publishing dry-run. `ci.yml` runs on push/PR to `Singh`, a nightly `schedule` (audit only) and manual dispatch, with workflow-level read-only permissions and SHA-pinned actions; it lints workflow YAML with `actionlint` and audits dependencies with `cargo audit` (retry policy and advisory-exception process in `docs/DEPENDENCY_SECURITY.md`, which Dependabot complements with weekly `cargo` and `github-actions` updates). Workflow YAML is syntax-checked by `crates/runnerctl/tests/workflow_yaml.rs` under `cargo test`, so a malformed workflow file fails the factory gate.

## Software factory

`/factory run` builds every open GitHub issue labeled `factory` through intake → spec → build → gate → review → approve, one PR per issue. State is in `factory/jobs/` (gitignored); `factory/bin/job` is its only writer. Checks: `factory/checks.sh`. Dashboard: `cd factory && python3 -m http.server`, then open http://localhost:8000/dashboard.html.

Each job works in its own git worktree, a full checkout of the repo at `.worktrees/<job-id>` (gitignored). A tool run from the repo root that doesn't read `.gitignore` sees those copies too; exclude `.worktrees/` in its config.

## Documentation

Project discovery, requirements, architecture and tracking docs live in the `docs/` tree and the repo root: `docs/PROJECT_DISCOVERY.md`, `docs/REQUIREMENTS.md`, `docs/architecture/ARCHITECTURE.md`, `docs/decisions/DECISIONS.md`, `docs/CICD.md` (CI/CD pipelines and release runbook), `IMPLEMENTATION_PLAN.md`, `IMPLEMENTATION_PROGRESS.md`, `TEST_REPORT.md`, `KNOWN_ISSUES.md`, `FINAL_IMPLEMENTATION_REPORT.md`.
