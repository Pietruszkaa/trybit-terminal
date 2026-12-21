Summary: how the release package is built and installed, what it contains, and how third-party notices are generated and checked.

# Packaging

## Build a package

```sh
./scripts/package.sh
```

The script builds `trybit-terminal` and `trybit-terminal-askpass` in release mode,
regenerates `THIRD-PARTY-NOTICES.md`, and writes
`dist/trybit-terminal-<version>-<arch>.tar.gz`. The icon comes from
`logo/trybit-dark.svg`. The script unpacks the archive into a temporary directory and
runs its `install.sh` with `DESTDIR` set, checking that the desktop entry, icon, man page,
licence and notices all install. Set `TRYBIT_SKIP_BUILD=1` to reuse the current release
binaries. `./scripts/release.sh <version>` runs the full release flow: version
bump, checks, package, checksum, commit, tag, push and GitHub upload. See
[releasing.md](releasing.md) for the checklist.

## Package contents

| Path in the archive | Installed path (`PREFIX=/usr`) |
|---|---|
| `bin/trybit-terminal` | `/usr/bin/trybit-terminal` |
| `bin/trybit-terminal-askpass` | `/usr/bin/trybit-terminal-askpass` |
| `share/applications/io.trybit.Terminal.desktop` | `/usr/share/applications/io.trybit.Terminal.desktop` |
| `share/icons/hicolor/scalable/apps/io.trybit.Terminal.svg` | `/usr/share/icons/hicolor/scalable/apps/io.trybit.Terminal.svg` |
| `share/man/man1/trybit-terminal.1.gz` | `/usr/share/man/man1/trybit-terminal.1.gz` |
| `share/doc/trybit-terminal/LICENSE` | `/usr/share/doc/trybit-terminal/LICENSE` |
| `share/doc/trybit-terminal/THIRD-PARTY-NOTICES.md` | `/usr/share/doc/trybit-terminal/THIRD-PARTY-NOTICES.md` |
| `share/doc/trybit-terminal/RELEASE-NOTES.md` | `/usr/share/doc/trybit-terminal/RELEASE-NOTES.md` |
| `share/licenses/trybit-terminal/` | `/usr/share/licenses/trybit-terminal/` |
| `install.sh` | the installer run from the unpacked archive |

## Install from the package

```sh
tar -xzf dist/trybit-terminal-1.2.0-x86_64.tar.gz
cd trybit-terminal-1.2.0-x86_64
./install.sh                 # /usr/local or /usr with root; PREFIX overrides
```

`DESTDIR=/tmp/stage PREFIX=/usr ./install.sh` stages the files without root. The
askpass helper installs beside `trybit-terminal`, because the SSH profile looks for
it in the running binary's directory.

## Third-party notices

`python3 scripts/notices.py` asks `cargo metadata` for the dependency graph, reads
each package's licence files, and writes `THIRD-PARTY-NOTICES.md`. Crates whose
published package omits a licence file get the standard licence text for their
declared expression with the crate authors. The bundled font and Lucide icon
licences come from `LICENSES/`, and the Tabby design-attribution notice is included
even though no Tabby code is used.

`python3 scripts/notices.py --check` fails when the committed notices file is
stale. `scripts/ci.sh` runs that check. The release notes live in
`docs/release-notes.md`.
