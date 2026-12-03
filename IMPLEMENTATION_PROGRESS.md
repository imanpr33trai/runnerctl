# Implementation Progress

Tracking document for the phases in `IMPLEMENTATION_PLAN.md`.

| Phase | Status | Progress notes |
| --- | --- | --- |
| Phase 0 — Project discovery and architecture | Done | Merged via PR #14; the 8 documentation files exist |
| Phase 1 — CLI foundation | Done | `clap` setup, `run()`, `version`, `github auth login|status|logout`, `github repo list` |
| Phase 2 — Error handling and exit codes | Done | `runnerctl_error` crate with `Error`, `Result`, `Context` trait |
| Phase 3 — Unit test coverage | Done | Unit tests for domain, config, CLI; `cargo test --locked` passes |
| Phase 4 — GitHub Actions auth/repo-list | Done | `github auth login|status|logout`, `github repo list` with `reqwest`/`tokio` |
| Phase 5 — Tailscale peer domain models | In review | `src/tailscale.rs` with `Peer`, `PeerId`, `parse_tailscale_status`, `PeerId` numeric ID fallback |
| Phase 6 — Runner lifecycle & fleet registry | Merged | `FleetRegistry`, `Runner` lifecycle (`Requested`→`Provisioning`→`Ready`/`Failed`→`Running`/`Idle`→`Terminated`), `fleet` CLI |
| Phase 7 — SSH connection profiles (data slice) | In review | `SshProfile` in `src/ssh.rs`, `Config::ssh_profiles` map, `ssh profile add|list|show|remove` CLI |
| Phase 9 — Storage and recovery (foundation) | In review | `runnerctl-store` crate (rusqlite bundled): versioned-migration SQLite at `~/.local/share/runnerctl/runnerctl.db`, `FleetRegistry` moved off `fleet.toml` with a one-time crash-safe import, append-only event log, `fleet events` CLI |
| Phase 11 — Production hardening | In review | Cross-platform CI matrix (`ubuntu-24.04-arm`, `macos-latest`, `macos-15-intel`, `windows-latest`) plus a cargo-deny dependency-security check gating on RustSec advisories (the two current findings — bundled-SQLite CVE `RUSTSEC-2026-0459` and unmaintained `chrono` `RUSTSEC-2026-0543` — are accepted in `deny.toml` with reasons pending a `rusqlite` upgrade and a `chrono` replacement); the remaining Phase 11 deliverables (written security review, performance/reliability testing, complete documentation, packaging, release automation, snapshot testing) are deferred to follow-up issues |
| Later feature phases | Not started | Blocked on product requirements; see `KNOWN_ISSUES.md` |
