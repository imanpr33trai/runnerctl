# Known Issues

Known gaps, limitations and open questions as of Phase 0.

1. No product requirements for `runnerctl` exist in-repo; the intended
   purpose of the tool is undefined and must be resolved before feature work.
2. No runnerctl or gitui specification files exist anywhere in the
   repository; there is no specification to summarize.
3. No CI workflow YAML files (`.github/workflows/`) exist, so nothing runs
   `factory/checks.sh` automatically on push or PR.
4. No tests yet: `cargo test --locked` passes with 0 tests.
5. Open question: what should `runnerctl` actually do? Answering it is a
   prerequisite for planning any phase beyond the CLI foundation.
