# Test Report

## Test strategy

- Unit tests in-module (`#[cfg(test)]`), run with `cargo test --locked`.
- A `compile_fail` doctest on `Id<T>` proving that `Id<Repository>` cannot be
  used as `Id<Workflow>` (compile-time type safety).
- Full validation through `factory/checks.sh`: `cargo fmt --all -- --check`,
  `cargo check --locked --all-targets`, `cargo clippy --locked --all-targets
  -- -D warnings`, `cargo test --locked`, `cargo build --locked`.

## Current status (snapshot at commit `b79a9c5dce8d5583bc6c0d78181617289fd69a3b`)

`cargo test --locked` passes with 81 unit tests plus 1 doctest, 0 failures.
Per-suite counts from the actual run:

| Suite | Unit tests | Covers |
| --- | --- | --- |
| runnerctl (bin) | 0 | — |
| runnerctl-cli | 15 | clap parsing of every subcommand (`fleet`, `ssh profile`, `tui`, `--quiet` position-independence, ULID rejection) |
| runnerctl-domain | 45 | `Id<T>` (uniqueness, nil sentinel, serde, invalid-ULID rejection), domain model serde round-trips, config load/save incl. SSH profiles, `GitHubClient` construction and payload deserialization, `FleetRegistry`, Tailscale `Peer` parsing/classification |
| runnerctl-error | 0 | — |
| runnerctl-store | 12 | schema creation/migrations, legacy `fleet.toml` import, runner CRUD transactions, event log |
| runnerctl-tui | 9 | screen cycling, render helpers |
| **Total** | **81** | |

Doc-tests: 1, in `runnerctl-domain` — the `compile_fail` doctest on `Id<T>`,
which passes by failing to compile, as intended. All other crates report
0 doctests. Every suite reports `test result: ok`.

Snapshot verification: the numbers above were re-taken from
`cargo test --locked` output; spot-checks confirmed runnerctl-cli = 15 and
runnerctl-store = 12.

## Manual network tests (GitHub API)

`GitHubClient` (`crates/runnerctl-domain/src/github.rs`) talks to the live
`https://api.github.com`. No mock HTTP server dependency is added (AGENTS.md:
no dependency unless a task requires one), so the request query/headers, the
401-to-`invalid GitHub token` mapping
(`crates/runnerctl-domain/src/github.rs:49-50,78-79`), other HTTP error
mapping, and end-to-end command output are verified manually against the real
API with these checks (run these where credentials and network exist; the
final-acceptance environment had neither):

1. `cargo run -- github auth login <VALID_TOKEN>`, then
   `cargo run -- github auth status` — must print `Authenticated as @{login}`.
2. `cargo run -- github auth login <INVALID_TOKEN>`, then
   `cargo run -- github auth status` — must print `invalid GitHub token` on
   stderr and exit non-zero.
3. `cargo run -- github repo list` with a valid token — must print one
   `owner/name (visibility) — url` line per repository from
   `GET /user/repos?per_page=100&affiliation=owner,collaborator,organization_member`.
4. `cargo run -- github auth logout` — must remove the token from
   `~/.config/runnerctl/config.toml`, and a following
   `cargo run -- github auth status` must fail with the "not logged in" hint
   and exit non-zero (no network needed; verified offline in
   `FINAL_IMPLEMENTATION_REPORT.md`).

## Offline end-to-end checks (final acceptance)

`FINAL_IMPLEMENTATION_REPORT.md` records the full command exercise with a
scratch `HOME`: `version`; `fleet create/list/status/inspect/events`; `ssh
profile add/list/show/remove`; the offline error paths of `github auth
status` / `github repo list` and an unknown `fleet status` ULID — all with
observed output and exit codes.
