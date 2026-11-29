# Project Discovery

Complete inventory of the `runnerctl` repository as of Phase 0 (commit
`22d5e5d` "Install software factory", branch `Singh`).

## Top-level structure

| Path | Description |
| --- | --- |
| `AGENTS.md` | Project instructions: cargo-only, standard library only today, validation via `factory/checks.sh` |
| `Cargo.toml` | Crate manifest: `runnerctl` 0.1.0, edition 2024, empty `[dependencies]` |
| `Cargo.lock` | Lockfile listing only the `runnerctl` package itself |
| `src/main.rs` | The entire program: `fn main() { println!("Hello, world!"); }` |
| `.gitignore` | Ignores `target/` and `factory/jobs/` |
| `.claude/agents/*.md` | Agent role definitions used by the software factory (approver, builder, intake, reviewers, spec-writer) |
| `.claude/skills/factory/SKILL.md` | Factory skill documentation |
| `factory/` | Software-factory tooling: `bin/{gate,job,route}`, `checks.sh`, `config.json`, `dashboard.html`; `factory/jobs/` is gitignored state |

## Existing documentation

- `AGENTS.md` — canonical repo instructions (fresh checkout, validation, software factory).
- `.claude/agents/*.md` — role prompts for the factory pipeline.
- `.claude/skills/factory/SKILL.md` — how `/factory run` works.

No other documentation exists: there is no `docs/` tree, no `README.md`, and
no markdown specification files.

## Specifications

No runnerctl or gitui specification files exist anywhere in this repository.
A recursive case-insensitive grep for `gitui` over the whole tree returns no
matches, and there are no spec files of any kind. The issue's request to
"inspect the runnerctl specifications and the gitui specification" therefore
resolves to the finding: not present.

## Workflow YAML files

No `.github/workflows` directory exists and no `.yml`/`.yaml` files exist
anywhere in the repository. There are no CI workflow YAML files; this absence
is recorded as a known issue rather than fixed in Phase 0.

## Functional requirements

None beyond the skeleton: the crate must build with `cargo build --locked`,
run with `cargo run --` printing `Hello, world!`, and pass the checks in
`factory/checks.sh`. No product or feature requirements for `runnerctl` are
defined anywhere in the repo.

## Build and testing environment

- rustup toolchain, cargo 1.100.1 / rustc 1.100.1, Linux.
- Edition 2024, standard library only, zero dependencies.
- No env files to copy, no services to start.
- Run the CLI with `cargo run -- <args>` from the repo root.
- Validation (identical to the factory gate, `factory/checks.sh`):
  `cargo fmt --all -- --check`, `cargo check --locked --all-targets`,
  `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`,
  `cargo build --locked`.

## Git state

- Single commit: `22d5e5d` "Install software factory".
- Branch: `Singh` (the main branch).
- Remote: `origin` = `git@github.com:imanpr33trai/runnerctl.git`.
- Working tree clean at discovery time.
