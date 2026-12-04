# Final Implementation Report

> Snapshot of the repository at base commit `b79a9c5dce8d5583bc6c0d78181617289fd69a3b`
> (recorded with `git rev-parse HEAD` in the build worktree before any commit was
> added on the acceptance branch; `git merge-base --is-ancestor` confirms it is an
> ancestor of the branch). This report describes that commit only, not later changes.

All commands below were run against the debug binary built from that commit
(`cargo build --locked` → `target/debug/runnerctl`) with `HOME`,
`XDG_CONFIG_HOME` and `XDG_DATA_HOME` pointed at a scratch directory, so the
real user config (`~/.config/runnerctl/config.toml`) and fleet database
(`~/.local/share/runnerctl/runnerctl.db`) were untouched. The build
environment has no GitHub credentials for runnerctl, no Tailscale network and
no remote SSH hosts; scenarios that need those carry the dedicated label with
a note of what was verified locally instead.

## Label vocabulary

- **implemented + tested** — the feature exists and is backed by a named unit
  test or a command run for this report with its observed output.
- **partially implemented** — part of the scenario exists; each sub-part is
  labeled explicitly.
- **not verifiable in this environment** — an implementation exists but needs
  credentials, network or remote hosts this environment lacks; what could not
  be exercised is always stated.
- **unavailable** — there is no implementation.

## Command surface

Every subcommand in the `Cli`/`Command` enums of
`crates/runnerctl-cli/src/lib.rs` (walked against the file at lines 15–197):

| Command | What it does today |
| --- | --- |
| `-q, --quiet` (global) | Forces the tracing log level to `error`, suppressing the JSON `INFO` line on stderr. |
| `version` | Prints `runnerctl 0.1.0`. |
| `github auth login <TOKEN>` | Saves a GitHub personal access token to `~/.config/runnerctl/config.toml`; makes no network call. |
| `github auth status` | Validates the stored token against the live GitHub API and prints `Authenticated as @<login>`. |
| `github auth logout` | Removes the stored token from the config file. |
| `github repo list` | Lists repositories visible to the stored token via the live GitHub API, one `owner/name (visibility) — url` line each. |
| `fleet list` | Prints a table of all runners in the SQLite fleet registry. |
| `fleet status <ID>` | Prints the fields of one runner; the ID must be a valid ULID. |
| `fleet create <LABEL> --profile <PROFILE> [--repo <ULID>] [--workflow <ULID>]` | Inserts a runner row in state `requested` into the SQLite registry, appends a `runner.created` event, prints the new ULID. |
| `fleet inspect <ID>` | Prints the runner fields plus its raw TOML serialization. |
| `fleet events [--runner <ULID>]` | Lists the append-only fleet event log (oldest first), optionally filtered by runner. |
| `ssh profile add <LABEL> --host <HOST> [--port <P>] [--user <U>] [--identity-file <PATH>] [--known-hosts-file <PATH>] [--extra-args <ARG>]...` | Stores an SSH connection profile in `~/.config/runnerctl/config.toml`. |
| `ssh profile list` | Prints a table of stored SSH profiles. |
| `ssh profile show <LABEL>` | Prints all fields of one SSH profile. |
| `ssh profile remove <LABEL>` | Removes an SSH profile from the config file. |
| `tui` | Launches the interactive terminal UI (Overview / Fleet / SSH profiles / Repositories screens; fetches only `get_user` and `list_repos` from GitHub). |

That is the complete surface — there are no other subcommands. In particular
there is no workflow-run/job/step/log command, no `tailscale` command, no
`ssh connect`, no `fleet stop`, and no JSON output flag.

## Quality-gate results (run for this report at the base commit)

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | pass |
| `cargo check --locked --all-targets` | pass |
| `cargo clippy --locked --all-targets -- -D warnings` | pass |
| `cargo test --locked` | pass — 81 unit tests + 1 doctest, 0 failures |
| `cargo build --locked` | pass |

Per-suite test counts from the `cargo test --locked` output:

| Suite | Unit tests | Doctests |
| --- | --- | --- |
| runnerctl (bin) | 0 | 0 |
| runnerctl-cli | 15 | 0 |
| runnerctl-domain | 45 | 1 (`compile_fail` doctest on `Id<T>`) |
| runnerctl-error | 0 | 0 |
| runnerctl-store | 12 | 0 |
| runnerctl-tui | 9 | 0 |
| **Total** | **81** | **1** |

## Local command exercise (observed output)

Scratch `HOME` as described above. Exit codes: 0 for every successful
command, 1 for every error case below.

- `runnerctl version` → `runnerctl 0.1.0`
- `runnerctl -q fleet create build-1 --profile linux` → `01M8XZYCDGZ26HD2GY7THEYNN9`
- `runnerctl -q fleet status 01M8XZYCDGZ26HD2GY7THEYNN9` →
  `ID: 01M8XZYCDGZ26HD2GY7THEYNN9` / `LABEL: build-1` / `STATE: Requested` /
  `PROFILE: linux` / `REPOSITORY: -` / `WORKFLOW: -`
- `runnerctl -q fleet inspect 01M8XZYCDGZ26HD2GY7THEYNN9` → the same field
  lines, then the raw TOML (`id`, `label`, `state = "requested"`, `profile`)
- `runnerctl -q fleet events` → one row:
  `2026-12-03T13:01:49.873456Z | runner.created | 01M8XZYCDGZ26HD2GY7THEYNN9 | build-1`
- `runnerctl -q ssh profile add dev --host 10.0.0.5 --port 2222 --user deploy
  --identity-file ~/.ssh/id_ed25519` → `SSH profile 'dev' added.`
- `runnerctl -q ssh profile list` → `dev | 10.0.0.5 | 2222 | deploy`
- `runnerctl -q ssh profile show dev` → `LABEL/HOST/PORT/USER/IDENTITY_FILE`
  lines with `KNOWN_HOSTS_FILE: -` and `EXTRA_ARGS: -`
- `runnerctl -q ssh profile remove dev` → `SSH profile 'dev' removed.`; a
  following `ssh profile list` → `No SSH profiles configured.`
- `runnerctl -q github auth login <TOKEN>` → `GitHub token saved to
  ~/.config/runnerctl/config.toml`; the config file then contained
  `github_token = "<TOKEN>"` and an empty `[ssh_profiles]` table
- `runnerctl -q github auth logout` → `GitHub token removed from
  ~/.config/runnerctl/config.toml`
- `runnerctl -q github auth status` (no token stored) → `Error: not logged
  in: run \`runnerctl github auth login <TOKEN>\` first`, exit 1
- `runnerctl -q github repo list` (no token stored) → the same not-logged-in
  error, exit 1
- `runnerctl -q fleet status 01ARZ3NDEKTSV4RRFFQ69G5FAV` (unknown ID) →
  `Error: runner not found: 01ARZ3NDEKTSV4RRFFQ69G5FAV`, exit 1

Without `-q`, every command also prints one JSON `INFO` line on stderr, e.g.
`{"timestamp":"2026-12-03T13:00:23.178765Z","level":"INFO","fields":{"message":"starting
runnerctl","version":"0.1.0"},"target":"runnerctl"}`.

## Label summary

| Scenario | Label |
| --- | --- |
| A. Configure | partially implemented |
| B. Provision | partially implemented |
| C. Monitor | unavailable |
| D. Discover | partially implemented |
| E. Correlate | unavailable |
| F. Connect | partially implemented |
| G. Forward ports | unavailable |
| H. Manage | partially implemented |
| I. Recover | partially implemented |
| J. Diagnose | partially implemented |
| K. Automate | partially implemented |
| L. Release | partially implemented |

## Scenario A. Configure — developer configures GitHub repository, branch, remote runner profiles

Label: **partially implemented**

- A1. GitHub token configuration — **implemented + tested**. `github auth
  login/logout` ran in the scratch HOME with the output recorded above; the
  config file was shown to contain `github_token = "<TOKEN>"`. Unit tests:
  `load_missing_file_returns_default`, `save_load_round_trip`,
  `load_legacy_config_without_ssh_profiles`
  (`crates/runnerctl-domain/src/config.rs:63,82,174`).
- A2. GitHub repository listing — **implemented; live API not verifiable in
  this environment**. `github repo list` exists
  (`crates/runnerctl-cli/src/lib.rs:94-97,273-281`) and its offline
  not-logged-in error path was exercised (exit 1, output above); the live
  `GET /user/repos` call needs a token and network access this environment
  lacks. What was verified locally: request construction and payload
  deserialization (`user_response_deserializes_login`,
  `client_constructs_with_github_base_url`,
  `crates/runnerctl-domain/src/github.rs:102,110`) and the 401 → `invalid
  GitHub token` mapping (`crates/runnerctl-domain/src/github.rs:49-50,78-79`).
- A3. Branch configuration — **unavailable**. No branch flag exists on any
  command of the enum walk above and no branch key exists in `Config`
  (`crates/runnerctl-domain/src/config.rs:13-18`: only `github_token`,
  `default_profile`, `ssh_profiles`; `grep -in branch` over the CLI and
  config sources returns nothing).
- A4. Remote runner profiles — **implemented + tested**. All four
  `ssh profile` commands ran end-to-end (output above). Unit tests:
  `parses_ssh_profile_add`, `parses_ssh_profile_add_extra_args_with_hyphen_values`,
  `parses_ssh_profile_add_minimal`, `rejects_ssh_profile_add_without_host`
  (`crates/runnerctl-cli/src/lib.rs:682-772`) and
  `save_load_round_trip_with_ssh_profiles`
  (`crates/runnerctl-domain/src/config.rs:115`).

## Scenario B. Provision — launch one or multiple remote environments

Label: **partially implemented**

- B1. Local runner record creation — **implemented + tested**. `fleet create`
  inserted a runner in state `requested` into the SQLite registry and printed
  its ULID (output above); a second `fleet create` in the same scratch HOME
  succeeded, so multiple runners are supported. Unit test:
  `create_runner_appends_event_in_one_transaction`
  (`crates/runnerctl-store/src/lib.rs:610`).
- B2. Remote environment launch — **unavailable**. No provisioning backend
  exists: nothing in the workspace contacts SSH, a cloud API or CI to create
  a machine (`grep -rn "process::Command\|Command::new" crates/` returns
  nothing — the binary never spawns a process). The states `provisioning` and
  `ready` exist only as data (`crates/runnerctl-domain/src/registry.rs:172-173`)
  and no code transitions a runner into or out of them.

## Scenario C. Monitor — see all associated workflow runs, jobs, steps, live logs

Label: **unavailable**

No workflow-run, job, step or log command exists. The enum walk above is the
complete command surface and contains none; `grep -rin "workflow_run\|list_logs\|\"logs\"\|jobs"`
over `crates/runnerctl-cli/src/` matches only the crate doc comment. `Job` and
`Step` are domain model types (`crates/runnerctl-domain/src/domain.rs`) that
are never fetched from any API. `fleet events` shows only local registry
lifecycle events, not workflow runs.

## Scenario D. Discover — identify available Tailscale peers without requiring tags

Label: **partially implemented** (the unavailable part is explicit)

- D1. Tailscale peer domain layer — **implemented + tested**. `Peer`,
  `PeerStatus::classify`, `PeerTags::is_tagged` and `parse_tailscale_status`
  — including untagged peers — exist in
  `crates/runnerctl-domain/src/tailscale.rs:72,101,194`. Unit tests:
  `parse_tailscale_status_untagged_peer`,
  `parse_tailscale_status_multiple_peers`, `peer_tags_helpers`,
  `peer_classify_status_method`, `peer_json_round_trip`,
  `parse_tailscale_status_numeric_id_fallback`.
- D2. Peer discovery from a real Tailscale network — **unavailable**. No
  `tailscale` subcommand exists in the CLI enum and `grep -rn tailscale`
  over `crates/runnerctl-cli/` and `crates/runnerctl-tui/` returns nothing;
  `parse_tailscale_status` is called only by its own module's tests, so
  runnerctl never invokes `tailscale` or reads its output. Live discovery
  would additionally be **not verifiable in this environment** (no Tailscale
  network).

## Scenario E. Correlate — associate candidate peers with workflow runs using confidence-based evidence

Label: **unavailable**

No correlation or confidence code exists anywhere:
`grep -rin "correlat\|confidence" crates/ --include="*.rs"` returns nothing.
There is also no workflow-run data to correlate against (scenario C is
unavailable). Phase 4's issue title mentions a "Correlation Engine"; only the
Tailscale model slice of PR #18 was built.

## Scenario F. Connect — connect to ready remote environment using SSH

Label: **partially implemented** (profiles stored; connection execution never built)

- F1. SSH profile management — **implemented + tested**. All four
  `ssh profile` commands ran end-to-end with the output recorded above, and
  the profile round-trips through the config file
  (`save_load_round_trip_with_ssh_profiles`,
  `crates/runnerctl-domain/src/config.rs:115`). Profiles carry host, port,
  user, identity file, known-hosts file and extra args
  (`crates/runnerctl-domain/src/ssh.rs`).
- F2. SSH connection execution — **unavailable**. No `ssh connect` command
  exists and nothing invokes the `ssh` binary anywhere in the workspace
  (`grep -rn "process::Command\|Command::new" crates/` returns nothing);
  `SshProfile` is configuration data only. A live connection would
  additionally be **not verifiable in this environment** (no remote SSH
  hosts).

## Scenario G. Forward ports — access remote development servers through managed tunnels

Label: **unavailable**

No port-forwarding code exists:
`grep -rin "forward\|tunnel" crates/ --include="*.rs"` returns nothing, and
the command-surface walk above contains no forwarding command. This also
depends on scenario F (SSH connection execution), which is unavailable.

## Scenario H. Manage — inspect, monitor, stop individual runners without affecting unrelated environments

Label: **partially implemented**

- H1. Inspect and monitor individual runners — **implemented + tested**.
  `fleet status <ID>`, `fleet inspect <ID>` and `fleet events` all ran with
  the output recorded above; an unknown ULID fails cleanly with exit 1.
  Runners are independent rows in the SQLite store, so operating on one does
  not touch others (store tests `replace_runners_replaces_all_rows`,
  `remove_runner_appends_event_only_when_removed`,
  `crates/runnerctl-store/src/lib.rs:701,633`). Monitoring is limited to the
  local registry state — there is no live or remote monitoring.
- H2. Stop/terminate a runner — **unavailable**. No `fleet stop` or terminate
  command exists; `terminated` appears only as a deserializable state string
  (`crates/runnerctl-domain/src/registry.rs:177`) and no command transitions
  a runner's state after creation.

## Scenario I. Recover — restart runnerctl and recover session visibility through reconciliation

Label: **partially implemented**

- I1. Cross-restart state recovery — **implemented + tested**. All state
  lives in SQLite at `~/.local/share/runnerctl/runnerctl.db` (versioned
  migrations, foreign keys, integrity checks, and a one-time crash-safe
  import of a legacy `~/.config/runnerctl/fleet.toml`). Every CLI invocation
  is a new process that reloads the registry from the store: `fleet create`
  in one invocation, then `fleet list` in a later invocation, printed the
  same runner `01M8XZYCDGZ26HD2GY7THEYNN9`. Store tests:
  `open_creates_schema_once`, `open_rejects_database_from_newer_version`,
  `import_runs_once_and_renames_legacy_file`, `import_commits_before_rename`,
  `import_fails_on_unparseable_legacy_file`
  (`crates/runnerctl-store/src/lib.rs:545-825`).
- I2. Session/daemon reconciliation — **unavailable**. runnerctl has no
  session, daemon or live-agent state to reconcile: there is nothing beyond
  the persisted registry rows and the append-only event log, and no
  reconciliation pass that re-syncs runner states from the outside world.

## Scenario J. Diagnose — investigate failures through integrated diagnostics and actionable error messages

Label: **partially implemented**

- J1. Actionable CLI error messages with non-zero exit codes — **implemented
  + tested**. Offline evidence with observed output: the not-logged-in hint
  (exit 1), the unknown-runner error (exit 1), and invalid-ULID rejection at
  parse time (test `rejects_invalid_runner_ulid`,
  `crates/runnerctl-cli/src/lib.rs:650`). The 401 → `invalid GitHub token`
  mapping is in code at `crates/runnerctl-domain/src/github.rs:49-50,78-79`;
  exercising it against the live API is **not verifiable in this
  environment** (no credentials).
- J2. Integrated failure diagnostics — **unavailable**. No diagnostics
  command (doctor, debug, log streaming, failure investigation) exists; the
  only observability is the JSON `tracing` output on stderr, controlled by
  `RUST_LOG` and `-q`.

## Scenario K. Automate — use application through non-interactive CLI commands and JSON output

Label: **partially implemented**

- K1. Non-interactive CLI — **implemented + tested**. Every command in the
  surface table is non-interactive, and all of them were scripted end-to-end
  in the scratch HOME with recorded exit codes (0 on success, 1 on error).
  The global `-q/--quiet` flag parses in any position (test
  `parses_global_quiet_flag_in_any_position`,
  `crates/runnerctl-cli/src/lib.rs:668`) and was observed to suppress the
  JSON log line.
- K2. JSON output — **unavailable**. No `--json` or output-format flag exists
  in the CLI enum (`grep -n json crates/runnerctl-cli/src/lib.rs` matches
  only the tracing log line, which is stderr logging, not command output);
  command output is fixed human-oriented text.

## Scenario L. Release — application builds, passes quality gates, has complete documentation, is distributable

Label: **partially implemented**

- L1. Build and quality gates — **implemented + tested**. All five gate
  checks pass at the base commit; results and exact test counts are recorded
  in the quality-gate table above.
- L2. CI quality gates — **implemented**; CI runs **not verifiable in this
  environment**. `.github/workflows/ci.yml` exists at the base commit with a
  cross-platform matrix (`ubuntu-24.04-arm`, `macos-latest`,
  `macos-15-intel`, `windows-latest`) and a cargo-deny job scoped to the
  advisories check; two RustSec findings are accepted in `deny.toml` with
  reasons (`RUSTSEC-2026-0459` bundled-SQLite CVE, `RUSTSEC-2026-0543`
  unmaintained chrono). Whether the hosted runners are green could not be
  observed here.
- L3. Documentation — **partially implemented**. The in-repo doc set is
  complete for the built slices (`AGENTS.md`, `IMPLEMENTATION_PLAN.md`,
  `docs/REQUIREMENTS.md`, `docs/architecture/ARCHITECTURE.md`,
  `docs/decisions/DECISIONS.md`, plus the tracking docs refreshed by this
  job), but there is **no `README.md` at the repo root** — a new user has no
  front-door document.
- L4. Packaging and distribution — **unavailable**. No release workflow,
  install script, package manifest or published binaries exist; the binary
  is local `cargo build` output only. Release automation is tracked in open
  follow-up issues (#23 release pipeline, #24 workflow hardening, #25 CI
  fixes; phase 10 is open as PR #28).
