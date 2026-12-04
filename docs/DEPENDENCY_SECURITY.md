# Dependency security policy

This document describes how `runnerctl` tracks dependency vulnerabilities, how
transient failures of the advisory service are handled, how an advisory can be
accepted as an exception, and why the former `cargo-deny` job was retired.

## The audit job

The `dependency-security` job in `.github/workflows/ci.yml` installs the
prebuilt `cargo-audit` binary via `taiki-e/install-action` and runs
`cargo audit` against the committed `Cargo.lock`. It runs on every trigger:
pull requests and pushes to `Singh`, the nightly `schedule` (daily 06:00 UTC
cron), and manual `workflow_dispatch` runs. Unlike the build/test jobs it is
not gated on `github.event_name != 'schedule'`, so advisories are re-checked
every night even when no PRs are open.

## Retry and reporting policy

The advisory database (`RustSec`) is fetched from the network on each run. If
that service is temporarily unavailable, `cargo audit` fails for reasons that
have nothing to do with our dependencies. To avoid such false failures the
job wraps `cargo audit` in a retry loop of at most 3 attempts with a short
backoff (5s, then 10s).

Reporting rules:

- **Scheduled-run failure:** informational only. It never blocks PRs, never
  opens issues and never pages anyone; the next nightly run or the next PR
  will surface the advisory again. Fix it as part of ordinary dependency
  maintenance.
- **PR-run failure:** triaged per this document. Either bump the affected
  dependency, or record an accepted advisory exception (below) if no fix is
  available or the vulnerability does not apply to how `runnerctl` uses the
  crate.

## Accepting an advisory exception

When an advisory must be accepted rather than fixed, do all of this in the
same PR so the exception is reviewable:

1. Link the RUSTSEC advisory and state the justification (no fix available,
   unreachable code path, maintainer-wontfix, etc.) and an expiry or override
   reason.
2. Add an `ignore` entry for the advisory id to the `.cargo/audit.toml` file
   in the repository (this is where `cargo audit` 0.23+ discovers its
   configuration):

   ```toml
   [advisories]
   ignore = [
       # RUSTSEC-2024-0001: unmaintained crate, unreachable from runnerctl
       # code paths; revisit when <crate> ships a release (expires 2025-06)
       "RUSTSEC-2024-0001",
   ]
   ```

   `cargo audit` picks up `.cargo/audit.toml` automatically from the working
   directory of the Cargo workspace.
3. Reference the advisory in the PR description and keep the ignore list
   short-lived: entries with a fix available should be removed as soon as the
   dependency is bumped.

The currently accepted exception is `RUSTSEC-2026-0459` (bundled SQLite,
CVE-2026-119375, via `rusqlite`/`libsqlite3-sys`): the fix ships in
`libsqlite3-sys` 0.39 with `rusqlite` 0.41, and the bump is deferred to a
follow-up issue. Its `ignore` entry lives in `.cargo/audit.toml`; remove it
when that upgrade lands.

## History: the retired cargo-deny job

Before this audit job, CI ran `EmbarkStudios/cargo-deny-action` scoped to the
advisories check, with a root `deny.toml` policy file that recorded two
accepted advisories: `RUSTSEC-2026-0459` (bundled SQLite CVE) and
`RUSTSEC-2026-0543` (unmaintained `chrono`). That job was replaced by
`cargo audit`: the `RUSTSEC-2026-0459` exception was migrated to
`.cargo/audit.toml` (see above) and `deny.toml` was deleted. `RUSTSEC-2026-0543`
needed no migration — `cargo audit` reports unmaintained crates as warnings,
which do not fail the job — and replacing `chrono` remains deferred to a
follow-up issue.

`cargo-deny` would add, over `cargo audit`:

- **Licenses:** a license allow-list (`deny.toml` `[licenses]`).
- **Bans:** forbidding specific crates and detecting duplicate versions.
- **Sources:** restricting crates.io plus selected registries/Git sources.

Adopting it requires writing and maintaining a `deny.toml` policy for the
workspace and deciding those allow-lists — a separate decision. Until then
`cargo audit` covers the vulnerability dimension, and Dependabot
(`.github/dependabot.yml`, `cargo` and `github-actions` ecosystems, weekly)
covers version updates.
