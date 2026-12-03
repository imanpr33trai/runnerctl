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
| Phase 10 — CLI and diagnostics | In review | Scripting interface: global `--json` (pinned payload schemas, one JSON error object on stderr), exit codes per error class (`Error::exit_code()`/`class()`), `config init|validate|show` with token redaction, `doctor` (optional `--online`), `completions <bash|zsh|fish>` via `clap_complete` |
| Later feature phases | Not started | Blocked on product requirements; see `KNOWN_ISSUES.md` |
