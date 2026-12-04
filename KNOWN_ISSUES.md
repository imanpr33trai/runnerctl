# Known Issues

Gaps and limitations observed during final acceptance (issue #13), verified
at commit `b79a9c5dce8d5583bc6c0d78181617289fd69a3b`. Evidence for each item
is in `FINAL_IMPLEMENTATION_REPORT.md`.

## Acceptance gaps (scenario outcomes)

1. No workflow-run/jobs/steps/logs monitoring: there is no command to see
   GitHub Actions runs, jobs, steps or live logs (scenario C).
2. No Tailscale peer discovery CLI: `Peer` models and a status parser exist
   in `crates/runnerctl-domain/src/tailscale.rs`, but no command invokes
   `tailscale` or exposes discovery (scenario D).
3. No peer-to-run correlation: no correlation or confidence code exists
   anywhere in the workspace (scenario E).
4. No SSH connect execution: `ssh profile` commands only store, list, show
   and remove configuration; nothing dials a host (scenario F).
5. No port forwarding or managed tunnels (scenario G).
6. No `fleet stop`/terminate command: `terminated` exists only as a
   deserializable state and nothing transitions a runner's state after
   creation (scenario H).
7. No JSON output mode: every command prints fixed human-oriented text, so
   scripted consumption relies on exit codes and line formats (scenario K).
8. No `README.md` at the repo root: the documentation set has no
   front-door document for a new user (scenario L).
9. No session/daemon reconciliation beyond registry reload from SQLite
   (scenario I).

## Deferred work

10. Phase 11 deliverables deferred to follow-up issues: written security
    review, performance/reliability testing, packaging, release automation
    and snapshot testing. Open follow-ups: #25 (CI fixes), #23 (release
    pipeline), #24 (workflow hardening); phase 10 (CLI and diagnostics —
    `--json`, completions, `doctor`) is open as PR #28.
11. `RUSTSEC-2026-0459` (bundled-SQLite CVE; fix needs a `rusqlite` upgrade)
    is accepted in `audit.toml`; `RUSTSEC-2026-0543` (unmaintained `chrono`;
    needs a replacement) is reported as a warning by `cargo audit`.
12. `GitHubClient` has no mock HTTP server, so live-API behavior (401
    mapping, pagination, error bodies) is only verified by the manual
    network checks in `TEST_REPORT.md`.
