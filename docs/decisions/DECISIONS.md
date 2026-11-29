# Architectural Decisions

Numbered decisions for `runnerctl`, each with its rationale.

1. Standard library only, no dependencies. Rationale: `AGENTS.md` mandates avoiding any dependency unless a task requires one, and the skeleton has an empty `[dependencies]`; stdlib-only keeps the build hermetic and the gate fast. (Historical: amended by decision 7 — the domain/config slice added five dependencies because the task required them.)
2. Edition 2024. Rationale: the crate manifest already declares edition 2024, so the decision is to keep it; it gives modern language semantics with no cost.
3. Cargo-only build and validation through `factory/checks.sh`. Why: every build, format, lint, test and release step goes through `cargo`, and the factory gate runs exactly the `checks.sh` commands, so there is a single source of truth for "does it pass".
4. Single binary crate with modules under `src/`. Because the deliverable is one CLI binary: `src/main.rs` stays a thin entry point and logic lives in sibling modules (`cli`, `error`, `commands/`), which keeps `main` testable and small. (Historical: amended by decision 8 — a library target `src/lib.rs` now sits alongside the binary.)
5. Docs-first Phase 0 before any code. Rationale: the repo has no requirements, specs or architecture yet, so discovery and architecture documentation must exist before feature work; this issue's gate is the approved architecture plus a complete plan.
6. No CI workflow in this phase. Because creating `.github/workflows` YAML is out of scope for Phase 0, and the absence of CI is recorded in `KNOWN_ISSUES.md` as a known gap instead of being silently fixed.
7. Dependencies added for the domain and configuration slice (factory issue #3). Rationale: that slice required TOML (de)serialization, serde derives, ULID generation, error derivation and config-dir lookup, so `toml`, `serde`, `ulid`, `thiserror` and `dirs` were added; decision 1's rule still governs — no dependency unless a task requires one.
8. Library target alongside the binary (factory issue #3). Rationale: the typed IDs, domain models, config and error types live in `src/lib.rs` so they are unit-testable and reusable, while `src/main.rs` stays a thin entry point returning `runnerctl::Result<()>`; the deliverable remains one CLI binary, amending decision 4.
