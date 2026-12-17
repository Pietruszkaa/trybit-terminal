Summary: the release checklist and the one-command flow that bumps the version, checks, packages, checksums, tags, pushes and uploads the GitHub release.

# Release checklist

Use this list for every TryBit Terminal release. `scripts/release.sh` runs the
mechanical steps in one pass and can be re-run after a failure.

## Before running the script

1. Write `docs/release-notes.md` for the new version. Its heading must be
   `# TryBit Terminal <version> release notes`, and its first line must stay a
   `Summary:` line.
2. Update `docs/perf/README.md` with a fresh benchmark table when rendering,
   input, the emulator adapter, scrollback or startup changed. Run
   `BENCH_ALLOW_WINDOW=1 ./scripts/bench.sh all` and record the numbers and the
   machine, toolchain and upstream rev. This step is not in the script because
   the benchmark opens real windows on the desktop.
3. Check the manual UI list in `docs/manual-verification.md`.
4. Commit the notes, the performance record and the checklist changes so the
   working tree is clean.

## One-command flow

```sh
./scripts/release.sh 1.0.1 --dry-run   # validates and prints what will happen
./scripts/release.sh 1.0.1
```

The script does these steps in order and stops at the first failure:

1. Checks the version format, the release-notes heading, a clean working tree
   and the GitHub repository name from `origin`.
2. Sets the version in `Cargo.toml`, `Cargo.lock` and
   `packaging/trybit-terminal.1` (today's date in the man page header).
3. Runs `./scripts/ci.sh` and `./scripts/package.sh`.
4. Writes `dist/trybit-terminal-<version>-<arch>.tar.gz.sha256`.
5. Scans the tracked files for token and private-key patterns.
6. Commits the version bump as `chore(release): prepare TryBit Terminal <version>`,
   creates the annotated tag `v<version>` and pushes `main` and the tag to
   `origin`.
7. Creates the GitHub release `v<version>` with these release notes, or updates
   an existing one, then uploads the `.tar.gz` and `.sha256` assets. An asset
   that already matches its local SHA-256 is skipped; a changed asset is
   replaced. The script checks the GitHub digest after each upload.

Options:

- `--dry-run` validates the inputs and prints the steps. It changes no file and
  makes no commit, tag, push or upload.
- `--skip-checks` skips `./scripts/ci.sh` and reuses the current release
  binaries (`TRYBIT_SKIP_BUILD=1 ./scripts/package.sh`). Use it only to retry the
  upload after the checks already passed.

The script reads `GITHUB_TOKEN` from the environment, or from
`~/.config/agents/github.env` when the variable is not set. It never prints the
token. There is no `gh` CLI dependency: the GitHub calls use `python3` and the
GitHub REST API.

## Re-running and failures

- If the push or upload fails after the commit and tag exist, fix the problem
  and run the same command again. The commit, tag and unchanged assets are
  skipped.
- If the tag exists and does not point at the current `HEAD`, the script stops.
  Move the tag on purpose or use a new version; the script never force-pushes.
- The script never runs `git push --force`, never rewrites history and never
  deletes a release.

## After the release

1. Check the release page `https://github.com/<owner>/<repo>/releases/tag/v<version>`
   and download the checksum to confirm the published hash.
2. Make the repository public if this is the first public release. Before that,
   scan the whole history for secrets.
3. Keep the by-hand results in `docs/manual-verification.md` and the state in
   `progress.md`.

## By hand (same order)

```sh
# bump Cargo.toml, Cargo.lock and packaging/trybit-terminal.1
./scripts/ci.sh
./scripts/package.sh
(cd dist && sha256sum trybit-terminal-<version>-<arch>.tar.gz > trybit-terminal-<version>-<arch>.tar.gz.sha256)
git add Cargo.toml Cargo.lock packaging/trybit-terminal.1
git commit -m "chore(release): prepare TryBit Terminal <version>"
git tag -a v<version> -m "TryBit Terminal <version>"
git push origin main
git push origin refs/tags/v<version>
# upload the .tar.gz and .sha256 to the GitHub release v<version>
```
