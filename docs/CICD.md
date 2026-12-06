# CI/CD pipelines

This document describes the three GitHub Actions pipelines, the security
posture they share, and the runbook for cutting a release. It also records
the audit (2026-12-04) that produced the current architecture.

## Pipelines

| Pipeline | File | Trigger | Builds | Publishes |
|---|---|---|---|---|
| PR CI | [`.github/workflows/pr-ci.yml`](../.github/workflows/pr-ci.yml) | `pull_request` → `Singh`, manual dispatch | Validation (gates, release build, cross-platform) | No |
| Push CI | [`.github/workflows/push-ci.yml`](../.github/workflows/push-ci.yml) | `push` to `Singh` / `factory/**` / `ci/**`, nightly schedule, manual dispatch | Validation (gates, release build, cross-platform) | No |
| Release CD | [`.github/workflows/release.yml`](../.github/workflows/release.yml) | `v*` tag push, manual dispatch (dry-run) | Linux x86_64 only | Yes (tag pushes only) |

The three responsibilities are deliberately kept in separate files with
separate triggers and permissions:

- **PR CI** decides whether a change is safe to merge. It runs with only
  `contents: read`, references no secrets, and is therefore safe for fork
  pull requests. It can never create a release or upload release assets.
- **Push CI** validates the committed state of the default branch and
  development branches independently of PR validation. It has the same
  read-only posture. The nightly `schedule` trigger runs only the dependency
  audit; the build jobs are gated off with `if: github.event_name != 'schedule'`.
  A `summary` job writes a per-job results table to the run's job summary.
  Tag pushes are not a trigger (the `branches:` filter excludes them).
- **Release CD** builds, verifies and publishes the release assets. Only a
  `vX.Y.Z` tag push reaches the publish job; a manual `workflow_dispatch`
  run is a dry-run that performs the identical build/package/checksum stages
  and uploads workflow artifacts for inspection, but never publishes.

## Shared validation jobs (PR CI and Push CI)

| Job | What it does |
|---|---|
| `lint-workflows` | Runs `actionlint` over every workflow file. actionlint is installed directly from its GitHub release with SHA256 verification — not through a third-party installer action (see *Audit* below). |
| `quality-gates` | Runs `factory/checks.sh`: `cargo fmt --check`, `cargo check --locked --all-targets`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `cargo build --locked`. Workspace-root cargo commands cover the whole workspace; the workspace declares no features, so `--workspace --all-features` would be a no-op. Failure logs are uploaded as a diagnostic artifact. |
| `build-release` | `cargo build --workspace --release --locked`. |
| `cross-platform` | `cargo build --locked` + `cargo test --locked` on `ubuntu-24.04-arm`, `macos-latest`, `macos-15-intel`, `windows-latest`. `fail-fast: false` so one platform's failure doesn't hide another's. |
| `dependency-security` | `cargo audit` (up to 3 attempts with backoff; advisory DB fetches are occasionally flaky). Accepted exceptions live in `.cargo/audit.toml`. |
| `summary` (push CI only) | Writes the job-results table to the run summary. |

macOS and Windows appear in the cross-platform matrix for compatibility
validation only; **they are not release targets** and the release pipeline's
verification fails if a non-Linux x86_64 asset ever appears.

## Required checks (repo settings, owner action)

Making the PR CI checks *required* is a repository-settings change that
needs admin access; the pipelines are built for it but it cannot be applied
from CI itself. A repo admin can enforce it with:

```bash
# one-time: get the check names from any PR CI run, then
gh api repos/imanpr33trai/runnerctl/branches/Singh/protection -X PUT \
  --input - <<'JSON'
{
  "required_status_checks": {
    "strict": true,
    "contexts": [
      "Lint workflows (actionlint)",
      "Quality gates (fmt, check, clippy, test, build)",
      "Release build (--workspace --release --locked)",
      "Cross-platform build & test (ubuntu-24.04-arm)",
      "Cross-platform build & test (macos-latest)",
      "Cross-platform build & test (macos-15-intel)",
      "Cross-platform build & test (windows-latest)",
      "Dependency audit (cargo-audit)"
    ]
  },
  "enforce_admins": true,
  "required_pull_request_reviews": {"required_approving_review_count": 1},
  "restrictions": null
}
JSON
```

With that in place, a failing PR CI check blocks merging. The check names
come from the `name:` fields on the jobs in `pr-ci.yml`; adjust them
together if job names ever change.

## Security posture

- Every workflow and the publish job declare explicit least-privilege
  permissions. Validation workflows hold `contents: read`; only release.yml's
  `publish` job holds `contents: write`, and it is reachable only for a
  validated version tag.
- Every third-party action is pinned to a full 40-character commit SHA, with
  the resolved version in a trailing comment. Upgrade an action by bumping
  the SHA together with the comment — never by floating a mutable tag.
  Dependabot (`.github/dependabot.yml`, weekly) proposes updates for both
  the cargo and github-actions ecosystems; apply its version bumps by
  re-resolving the new tag to a commit SHA.
- Event data is never interpolated into shell scripts: values that scripts
  need (tag name, ref, event name, job results) are passed through `env:`.
- Every job sets `timeout-minutes` so a hung step cannot burn runner minutes.
- Concurrency groups cancel superseded runs: per-PR in PR CI; per-ref on
  pushes in Push CI (scheduled/manual runs never cancel anything). Release
  runs are never cancelled.

## Release pipeline stages

1. **`version`** — extracts the workspace version from the root `Cargo.toml`,
   requires the tag to match `^v[0-9]+\.[0-9]+\.[0-9]+$` and to equal the
   workspace version exactly, and prepares release notes (curated
   `.github/releases/<tag>.md` if present, otherwise generated locally from
   the commit history since the previous tag (the generate-notes REST
   endpoint needs `contents: write`, which this read-only job must not hold)
   and merged PRs).
2. **`gates`** — `factory/checks.sh` quality gates.
3. **`build`** — single native job for `x86_64-unknown-linux-gnu`
   (ubuntu-latest). Builds `cargo build --release --locked --target x86_64-unknown-linux-gnu`,
   packages both `.tar.gz` and `.zip` archives from the same binary, verifies
   each archive contains exactly one file (`runnerctl`), runs `--version`/`--help`
   smoke tests, and generates per-archive SHA256 checksums.
4. **`bundle`** — assembles the single `SHA256SUMS` manifest, asserts it has
   exactly two entries, and verifies both archives against it. Runs on
   dry-runs too, so a manual run yields inspectable archives + checksums.
   Also re-verifies each archive's contents.
5. **`publish`** (tag pushes only, `contents: write`) — re-verifies the
   checksums, creates the release **as a draft**, uploads the two archives
   plus `SHA256SUMS` (`--clobber`, so reruns are idempotent), then verifies
   the draft: exact expected asset set (two archives + SHA256SUMS), no
   non-Linux-x86_64 assets, tag consistency, checksums re-checked after
   download, and binary executes correctly from both archives. Only then
   flips the draft to published and re-verifies public visibility. A job
   summary lists the published assets.

## Release runbook

```bash
# 1. Bump [workspace.package].version in the root Cargo.toml and commit it.
# 2. Tag exactly that version — the tag must match, or the pipeline refuses.
git tag v0.2.0
git push origin v0.2.0
```

Pushing the tag runs the release workflow: watch it under
**Actions → Release**. Nothing publishes from branch pushes or PRs.

**Dry run** (no tag needed): **Actions → Release → Run workflow**, or:

```bash
gh workflow run release.yml
gh run watch   # then check the run summary and the uploaded artifacts
```

**Troubleshooting a failed release run:**

- *version job fails* — the tag doesn't match `^vX.Y.Z$` or the workspace
  version. Fix the tag or bump `Cargo.toml`; both must agree.
- *gates fail* — run `factory/checks.sh` locally; the failure is a normal
  quality-gate failure.
- *build job fails* — the run summary and the job log show the target;
  reproduce with `cargo build --release --locked --target x86_64-unknown-linux-gnu`.
- *publish fails at asset verification* — the release stays a **draft** with
  the verified-good assets omitted or the conflicting ones visible; inspect
  the log (it prints expected vs. found asset names), fix the cause, and
  re-run the tag workflow: it reuses the draft and `--clobber`-uploads the
  correct assets. Delete the draft release first if you want a clean slate.
- *post-publish check fails* — the release is already public but failed its
  final verification; treat the release as suspect, delete it, and re-run
  the workflow from the same tag.

## Audit (2026-12-04) — why the architecture looks like this

Findings at commit `4df3b4` (merge of PR #40), run
[#47307071919](https://github.com/imanpr33trai/runnerctl/actions/runs/47307071919):

1. **One workflow carried three responsibilities.** `ci.yml` handled PRs,
   branch pushes *and* tag pushes (duplicating release validation on every
   tag). It was split into `pr-ci.yml` / `push-ci.yml`, and tags were
   removed from branch-push triggers.
2. **`actionlint` installation failure (exit 76).** The `taiki-e/install-action`
   installer stopped supporting `actionlint@1.7.12` and its
   `cargo-binstall` fallback failed, breaking the lint job. Root-cause fix:
   actionlint is now downloaded directly from its GitHub release with
   SHA256 checksum verification — no third-party installer database in the
   path. To upgrade actionlint, bump `ACTIONLINT_VERSION` in both
   `lint-workflows` jobs.
3. **Windows test failures (3 tests in `runnerctl-cli`).** The tests isolated
   config paths by setting `HOME`/`XDG_CONFIG_HOME`, but on Windows
   `dirs::config_dir()` resolves from the real user profile and ignores the
   environment — redirection no-ops, concurrent tests race on the real
   `%APPDATA%\runnerctl\config.toml`, the first panic poisons the shared
   test mutex, and two more tests fail with `PoisonError`. Fix: the
   functions under test now accept explicit paths (`check_config_file_at`,
   `Config::load_from`), so the tests point at temp paths and run on every
   platform. `cargo build` on Windows also warned about two imports that
   only compiled on non-Windows; those imports are now cfg-scoped.
4. **`macos-15-intel` was cancelled**, not failed — `fail-fast` (now
   `false`) cancelled it when Windows failed.
5. **release.yml gaps**: floating action tags (violated the repo's pinning
   policy — now pinned), checksum assembly only inside the publish job (so
   dry-runs produced no `SHA256SUMS` — now a separate `bundle` job), no
   assertion of the exact published asset set or the absence of macOS
   assets (now enforced), releases visible while incomplete (now
   draft-then-publish), and no job timeouts or run summaries (now added).
6. **Already in good shape and preserved**: least-privilege permissions,
   SHA-pinned actions in ci.yml, Dependabot config, `--locked` everywhere,
   concurrency cancellation, retry logic on `cargo audit`, and the
   Linux/Windows-only release matrix from PR #40.
7. **Found by the first real tag push (v0.1.0, 2026-12-04)**: the inherited
   fallback called the `generate-notes` REST endpoint, which requires
   `contents: write`; the read-only version job got HTTP 403 and the run
   failed before any build. Fixed by generating notes locally from the git
   history (`fetch-depth: 0` + `git log` between tags), keeping the whole
   pre-publish pipeline read-only. No release was created by the failed run.

**2026-12-06 Update — Simplified to Linux x86_64 only:**

The release pipeline was further simplified to build only Linux x86_64
(`x86_64-unknown-linux-gnu`). The previous matrix included ARM64 Linux and
Windows x86_64, but the project's primary use case is Linux x86_64 runners.
This change:

- Reduces build time and complexity
- Produces two archive formats (.tar.gz and .zip) from the same binary
- Archives contain only the binary (no README, no release notes)
- SHA256SUMS contains exactly two entries

`crates/runnerctl/tests/workflow_yaml.rs` encodes the invariants above as
regression tests (permissions, triggers, pinning, matrix, publish gating).