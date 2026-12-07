# runnerctl

`runnerctl` is a command-line tool for controlling a fleet of self-hosted runners: it keeps a local fleet registry of runners, jobs and repositories, manages SSH profiles, queries GitHub for workflow runs, and ships an interactive terminal UI (`runnerctl tui`). See the [`docs/`](docs/) tree for requirements, architecture and decisions.

## Install

Prebuilt binaries are attached to each [GitHub release](https://github.com/imanpr33trai/runnerctl/releases). Every release publishes a raw binary for Linux x86_64:

```
runnerctl-vX.Y.Z-x86_64-unknown-linux-gnu
```

This is the raw ELF executable, not an archive. A `SHA256SUMS` manifest covers the binary.

macOS and Windows binaries are intentionally not published; on macOS or Windows, [install from source](#install-from-source).

### Linux (x86_64)

```sh
curl -LO https://github.com/imanpr33trai/runnerctl/releases/download/vX.Y.Z/runnerctl-vX.Y.Z-x86_64-unknown-linux-gnu
curl -LO https://github.com/imanpr33trai/runnerctl/releases/download/vX.Y.Z/SHA256SUMS
sha256sum -c SHA256SUMS
chmod +x runnerctl-vX.Y.Z-x86_64-unknown-linux-gnu
mkdir -p ~/.local/bin
install runnerctl-vX.Y.Z-x86_64-unknown-linux-gnu ~/.local/bin/runnerctl
runnerctl --version
```

Make sure `~/.local/bin` is on your `PATH` by adding this to `~/.bashrc` or `~/.zshrc`:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

### Verifying a download

Every release ships a `SHA256SUMS` manifest in `sha256sum -c` format. Download it into the same directory as the binary, then from that directory:

```sh
sha256sum -c SHA256SUMS
```

The line must report `OK`; a `FAILED` line means the binary is corrupted or was tampered with.

## Install from source

With a Rust toolchain (cargo 1.100+) installed:

```sh
cargo install --path crates/runnerctl
```

## How releases are produced

Releases are built by [`.github/workflows/release.yml`](.github/workflows/release.yml):

- **Tag push**: pushing a `vX.Y.Z` tag runs quality gates, builds the Linux x86_64 binary, and publishes a GitHub Release with the raw binary. Bumping the version is manual.
- **Dry run**: running the workflow manually from the Actions tab ("Run workflow") executes gates, builds, and checksum verification but never publishes anything; the binary and `SHA256SUMS` land in the run's artifacts for inspection.
- **Release notes**: if a curated file `.github/releases/<tag>.md` exists it is used as the release body; otherwise notes are generated from the commit history since the previous tag (merge-commit subjects carry their PR numbers). Curated notes are NOT bundled into the release (release contains only the binary and SHA256SUMS).

Pull requests and branch pushes are validated by the separate PR CI / Push CI workflows, which never publish anything; the [CI/CD documentation](docs/CICD.md) covers the pipeline split, the security posture and release troubleshooting.

### Cutting a release

1. Bump `version` under `[workspace.package]` in the root `Cargo.toml` and commit the change. The tag **must** match this version exactly, or the release workflow fails before building anything.
2. Tag and push:

   ```sh
   git tag v0.2.0
   git push origin v0.2.0
   ```

3. Watch the run under **Actions → Release**. When it finishes, the release is live with the raw binary plus `SHA256SUMS`.

If a release job fails, see the troubleshooting section in [docs/CICD.md](docs/CICD.md).

Homebrew, AUR and other package-manager packaging is planned future work.