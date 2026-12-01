# Test Report

## Test strategy

- Unit tests in-module (`#[cfg(test)]`), run with `cargo test --locked`.
- A `compile_fail` doctest on `Id<T>` proving that `Id<Repository>` cannot be
  used as `Id<Workflow>` (compile-time type safety).
- Full validation through `factory/checks.sh`: `cargo fmt --all -- --check`,
  `cargo check --locked --all-targets`, `cargo clippy --locked --all-targets
  -- -D warnings`, `cargo test --locked`, `cargo build --locked`.

## Current status

`cargo test --locked` runs 15 unit tests — ID generation uniqueness, nil
sentinel, serde round-trip and invalid-ULID rejection
(`crates/runnerctl-domain/src/id.rs`), per-model serde round-trips plus
`RepositoryListItem::full_name` and GitHub-payload deserialization
(`crates/runnerctl-domain/src/domain.rs`), config missing-file and
save/load round-trip (`crates/runnerctl-domain/src/config.rs`), and
`GitHubClient` construction and `UserResponse` deserialization
(`crates/runnerctl-domain/src/github.rs`) — plus 1 doctest. Unit tests report
`test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured`; the doctest
passes by failing to compile, as intended.

## Manual network tests (GitHub API)

`GitHubClient` (`crates/runnerctl-domain/src/github.rs`) talks to the live
`https://api.github.com`. No mock HTTP server dependency is added (AGENTS.md:
no dependency unless a task requires one; the phase-3 spec assumes no
`mockito`), so the request query/headers, the 401-to-"invalid GitHub token"
mapping, other HTTP error mapping, and end-to-end command output are
verified manually against the real API with these checks:

1. `cargo run -- github auth login <VALID_TOKEN>`, then
   `cargo run -- github auth status` — must print `Authenticated as @{login}`
   (spec acceptance criterion 4; needs network).
2. `cargo run -- github auth login <INVALID_TOKEN>`, then
   `cargo run -- github auth status` — must print `invalid GitHub token` on
   stderr and exit non-zero (criterion 5; needs network).
3. `cargo run -- github repo list` with a valid token — must print one
   `owner/name (visibility) — url` line per repository from
   `GET /user/repos?per_page=100&affiliation=owner,collaborator,organization_member`
   (criterion 7; needs network).
4. `cargo run -- github auth logout` — must remove the token from
   `~/.config/runnerctl/config.toml`, and a following
   `cargo run -- github auth status` must fail with the "not logged in" hint
   and exit non-zero (criteria 3 and 6; no network needed).
