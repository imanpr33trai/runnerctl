# runnerctl

`runnerctl` is a command-line tool for controlling a fleet of self-hosted runners: it keeps a local fleet registry of runners, jobs and repositories, manages SSH profiles, queries GitHub for workflow runs, and ships an interactive terminal UI (`runnerctl tui`). See the [`docs/`](docs/) tree for requirements, architecture and decisions.

## Install

Prebuilt binaries are attached to each [GitHub release](https://github.com/imanpr33trai/runnerctl/releases). Every release publishes two archives for Linux x86_64:

```
runnerctl-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz
runnerctl-vX.Y.Z-x86_64-unknown-linux-gnu.zip
```

Each archive contains exactly one file: the `runnerctl` binary. A `SHA256SUMS` manifest covers both archives.

macOS and Windows binaries are intentionally not published; on macOS or Windows, [install from source](#install-from-source).

### Linux (x86_64)

```sh
curl -LO https://github.com/imanpr33trai/runnerctl/releases/download/vX.Y.Z/runnerctl-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz
sha256sum -c SHA256SUMS   # after downloading SHA256SUMS from the same release
tar -xzf runnerctl-vX.Y.Z-x86_64-unknown-linux-gnu.tar.gz
mkdir -p ~/.local/bin
install runnerctl-vX.Y.Z-x86_64-unknown-linux-gnu/runnerctl ~/.local/bin/
```

Make sure `~/.local/bin` is on your `PATH` by adding this to `~/.bashrc` or `~/.zshrc`:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

### Verifying a download

Every release ships a `SHA256SUMS` manifest in `sha256sum -c` format. Download it into the same directory as the archives, then from that directory:

```sh
sha256sum -c SHA256SUMS
```

Each line must report `OK`; a `FAILED` line means the archive is corrupted or was tampered with.

## Install from source

With a Rust toolchain (cargo 1.100+) installed:

```sh
cargo install --path crates/runnerctl
```

## How releases are produced

Releases are built by [`.github/workflows/release.yml`](.github/workflows/release.yml):

- **Tag push**: pushing a `vX.Y.Z` tag runs quality gates, builds the Linux x86_64 binary, packages both `.tar.gz` and `.zip` archives from the same binary, and publishes a GitHub Release. Bumping the version is manual.
- **Dry run**: running the workflow manually from the Actions tab ("Run workflow") executes gates, builds, packaging and checksum verification but never publishes anything; the archives and `SHA256SUMS` land in the run's artifacts for inspection.
- **Release notes**: if a curated file `.github/releases/<tag>.md` exists it is used as the release body; otherwise notes are generated from the commit history since the previous tag (merge-commit subjects carry their PR numbers). Curated notes are NOT bundled into the archives (archives contain only the binary).

Pull requests and branch pushes are validated by the separate PR CI / Push CI workflows, which never publish anything; the [CI/CD documentation](docs/CICD.md) covers the pipeline split, the security posture and release troubleshooting.

### Cutting a release

1. Bump `version` under `[workspace.package]` in the root `Cargo.toml` and commit the change. The tag **must** match this version exactly, or the release workflow fails before building anything.
2. Tag and push:

   ```sh
   git tag v0.2.0
   git push origin v0.2.0
   ```

3. Watch the run under **Actions → Release**. When it finishes, the release is live with the two archives plus `SHA256SUMS`.

If a release job fails, see the troubleshooting section in [docs/CICD.md](docs/CICD.md).

Homebrew, AUR and other package-manager packaging is planned future work.