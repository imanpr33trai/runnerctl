# Implementation Progress

Tracking document for the phases in `IMPLEMENTATION_PLAN.md` and the phase
issues (#1–#13). Statuses verified at commit
`b79a9c5dce8d5583bc6c0d78181617289fd69a3b` (final-acceptance base).

| Phase | Status | Progress notes |
| --- | --- | --- |
| Phase 0 — Project discovery and architecture | Done | Merged via PR #14 |
| Phase 1 — Rust workspace foundation | Done | Merged via PR #16; workspace crates, `clap` CLI, `version`, `github auth` |
| Phase 2 — Domain and configuration | Done | Merged via PR #15; `Id<T>`, domain models, TOML `Config`, `runnerctl_error` with `Error`/`Result`/`Context` |
| Phase 3 — GitHub Actions engine (auth & repo-list slice) | Done | Merged via PR #17; `github auth login\|status\|logout`, `github repo list` with `reqwest`/`tokio` |
| Phase 4 — Tailscale and correlation engine | Done (slice) | Merged via PR #18; `Peer` models, `parse_tailscale_status`, tag helpers in `crates/runnerctl-domain/src/tailscale.rs`; the correlation engine slice was not built (see `KNOWN_ISSUES.md`) |
| Phase 5 — Runner lifecycle and fleet management (first slice) | Done (slice) | Merged via PR #19; `FleetRegistry`, `Runner` lifecycle (`Requested`→`Provisioning`→`Ready`/`Failed`→`Running`/`Idle`→`Terminated`), `fleet` CLI |
| Phase 6 — Logs and monitoring engine | Not started | No PR ever opened; no workflow-run/job/step/log command exists |
| Phase 7 — SSH and networking (profile data slice) | Done (slice) | Merged via PR #20; `SshProfile` in `crates/runnerctl-domain/src/ssh.rs`, `Config::ssh_profiles` map, `ssh profile add\|list\|show\|remove` CLI; no connect execution |
| Phase 8 — Unified TUI (first slice) | Done (slice) | Merged via PR #21; `runnerctl tui` with Overview/Fleet/SSH profiles/Repositories screens |
| Phase 9 — Storage and recovery (foundation) | Done (slice) | Merged via PR #26; `runnerctl-store` crate (rusqlite bundled): versioned-migration SQLite at `~/.local/share/runnerctl/runnerctl.db`, `FleetRegistry` moved off `fleet.toml` with a one-time crash-safe import, append-only event log, `fleet events` CLI |
| Phase 10 — CLI and diagnostics | In review | Open as PR #28 (`--json`, exit codes, completions, config group, `doctor`); none of it is in the base commit |
| Phase 11 — Production hardening | Done (partial) | Merged via PR #27; cross-platform CI matrix (`ubuntu-24.04-arm`, `macos-latest`, `macos-15-intel`, `windows-latest`) plus a cargo-deny dependency-security check gating on RustSec advisories (two findings accepted in `deny.toml`); written security review, performance/reliability testing, packaging, release automation and snapshot testing are deferred to follow-up issues (#23–#25) |
| Phase 12 — Final acceptance | In progress | Issue #13; `FINAL_IMPLEMENTATION_REPORT.md` and this tracking-doc refresh are the deliverables |
| Later feature phases | Not started | See `KNOWN_ISSUES.md` and `IMPLEMENTATION_PLAN.md` |
