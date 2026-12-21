#!/usr/bin/env bash
# Summary: runs the release flow in one repeatable pass: version bump, checks, package and checksum, commit, tag, push and GitHub release upload.
#
# Usage: scripts/release.sh <version> [--dry-run] [--skip-checks]
#
#   <version>       Release version, for example 1.0.1. The release notes must already
#                   carry the heading "# TryBit Terminal <version> release notes".
#   --dry-run       Validate and print the steps; change no file, commit, tag, push or upload.
#   --skip-checks   Skip scripts/ci.sh and the release build in scripts/package.sh.
#
# The script needs a clean working tree. It reads GITHUB_TOKEN from the environment or
# from ~/.config/agents/github.env and never prints the token.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

die() { printf 'release: %s\n' "$*" >&2; exit 1; }
say() { printf '\n== %s\n' "$*"; }

usage() {
  awk 'NR == 1 { next } /^#/ { sub(/^# ?/, ""); print; next } { exit }' "$0"
}

VERSION=""
DRY_RUN=0
SKIP_CHECKS=0
while [ "$#" -gt 0 ]; do
  case "$1" in
    --dry-run) DRY_RUN=1 ;;
    --skip-checks) SKIP_CHECKS=1 ;;
    -h|--help) usage; exit 0 ;;
    -*) die "unknown option: $1" ;;
    *)
      [ -z "$VERSION" ] || die "only one version may be given"
      VERSION="$1"
      ;;
  esac
  shift
done
[ -n "$VERSION" ] || { usage >&2; exit 2; }
printf '%s\n' "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' \
  || die "version must look like 1.2.3 or 1.2.3-rc.1, got: $VERSION"
[ -f docs/release-notes.md ] || die "missing docs/release-notes.md"
grep -Fqx "# TryBit Terminal $VERSION release notes" docs/release-notes.md \
  || die "docs/release-notes.md has no heading: # TryBit Terminal $VERSION release notes"
[ -z "$(git status --porcelain)" ] || die "working tree is not clean; commit or stash changes first"

ORIGIN="$(git remote get-url origin 2>/dev/null || true)"
REPO="$(printf '%s\n' "$ORIGIN" | sed -E 's#^(https://github.com/|git@github.com:)##; s#\.git$##; s#/$##')"
printf '%s\n' "$REPO" | grep -Eq '^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$' || die "origin is not a GitHub repository: $ORIGIN"
TAG="v$VERSION"
CURRENT="$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["package"]["version"])')"

say "release $VERSION for $REPO (current version $CURRENT)"
if [ "$DRY_RUN" = 1 ]; then
  say "dry run: no file, git or GitHub change"
fi

# --- 1. Version bump -------------------------------------------------------------
say "version bump"
if [ "$CURRENT" = "$VERSION" ]; then
  printf 'already at %s\n' "$VERSION"
elif [ "$DRY_RUN" = 1 ]; then
  printf 'would set Cargo.toml, Cargo.lock and packaging/trybit-terminal.1 to %s\n' "$VERSION"
else
  python3 - "$VERSION" <<'PY'
import datetime, pathlib, re, sys
version = sys.argv[1]
def sub_once(path, pattern, repl, flags=0):
    file = pathlib.Path(path)
    text = file.read_text()
    new, count = re.subn(pattern, repl, text, count=1, flags=flags)
    if count != 1:
        sys.exit(f"release: could not update {path}")
    file.write_text(new)
sub_once("Cargo.toml", r'(?m)^(version\s*=\s*")[^"]+(")', rf'\g<1>{version}\g<2>')
sub_once(
    "Cargo.lock",
    r'(?ms)(\[\[package\]\]\nname = "trybit-terminal"\nversion = ")[^"]+(")',
    rf'\g<1>{version}\g<2>',
)
date = datetime.date.today().isoformat()
sub_once(
    "packaging/trybit-terminal.1",
    r'^(\.TH TRYBIT-TERMINAL 1 )"[^"]+"( )"trybit-terminal [^"]+"',
    rf'\g<1>"{date}"\g<2>"trybit-terminal {version}"',
    re.M,
)
PY
  printf 'set version %s in Cargo.toml, Cargo.lock and the man page\n' "$VERSION"
fi

# --- 2. Checks and package -------------------------------------------------------
if [ "$SKIP_CHECKS" = 1 ]; then
  say "checks skipped"
elif [ "$DRY_RUN" = 1 ]; then
  say "would run ./scripts/ci.sh and ./scripts/package.sh"
else
  say "checks (scripts/ci.sh)"
  ./scripts/ci.sh
fi
ARCH="$(uname -m)"
NAME="trybit-terminal-$VERSION-$ARCH"
TARBALL="dist/$NAME.tar.gz"
CHECKSUM="$TARBALL.sha256"
if [ "$DRY_RUN" = 1 ]; then
  say "would build dist/$NAME.tar.gz and write its .sha256"
else
  say "package"
  if [ "$SKIP_CHECKS" = 1 ]; then
    TRYBIT_SKIP_BUILD=1 ./scripts/package.sh
  else
    ./scripts/package.sh
  fi
  [ -s "$TARBALL" ] || die "missing $TARBALL"
  (cd dist && sha256sum "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
  printf 'package: %s (%s bytes)\nchecksum: %s\n' \
    "$TARBALL" "$(stat -c %s "$TARBALL")" "$(cut -d' ' -f1 "$CHECKSUM")"
fi

# --- 3. Secret scan of the tracked tree ------------------------------------------
say "secret scan"
if git grep -I -n -E '(ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|gho_[A-Za-z0-9]{20,}|AKIA[0-9A-Z]{16}|-----BEGIN [A-Z ]*PRIVATE KEY-----)' -- .; then
  die "secret-like text found in tracked files"
fi
printf 'no token or private key patterns in tracked files\n'

# --- 4. Commit, tag, push --------------------------------------------------------
say "commit, tag and push"
if [ "$DRY_RUN" = 1 ]; then
  [ "$CURRENT" = "$VERSION" ] && printf 'no version commit needed\n' || printf 'would commit the version bump\n'
  if git rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
    printf 'tag %s exists\n' "$TAG"
  else
    printf 'would create tag %s\n' "$TAG"
  fi
  printf 'would push main and %s to origin\n' "$TAG"
else
  if [ -n "$(git status --porcelain)" ]; then
    git add Cargo.toml Cargo.lock packaging/trybit-terminal.1
    git commit -m "chore(release): prepare TryBit Terminal $VERSION"
  fi
  if git rev-parse -q --verify "refs/tags/$TAG" >/dev/null; then
    [ "$(git rev-list -n1 "$TAG")" = "$(git rev-parse HEAD)" ] \
      || die "tag $TAG exists and does not point at HEAD; move it on purpose before retrying"
  else
    git tag -a "$TAG" -m "TryBit Terminal $VERSION"
  fi
  git push origin HEAD:main
  git push origin "refs/tags/$TAG"
fi

# --- 5. GitHub release and assets ------------------------------------------------
if [ "$DRY_RUN" = 1 ]; then
  say "would create or update the GitHub release $TAG and upload the package and checksum"
  printf 'release URL: https://github.com/%s/releases/tag/%s\n' "$REPO" "$TAG"
  exit 0
fi
say "GitHub release $TAG"
if [ -z "${GITHUB_TOKEN:-}" ] && [ -f "$HOME/.config/agents/github.env" ]; then
  GITHUB_TOKEN="$(set -a; . "$HOME/.config/agents/github.env" >/dev/null 2>&1 || true; set +a; printf '%s' "${GITHUB_TOKEN:-}")"
fi
[ -n "${GITHUB_TOKEN:-}" ] || die "set GITHUB_TOKEN or put it in ~/.config/agents/github.env"
export GITHUB_TOKEN
python3 - "$REPO" "$TAG" docs/release-notes.md "$TARBALL" "$CHECKSUM" <<'PY'
import hashlib, json, os, pathlib, sys, urllib.error, urllib.parse, urllib.request

repo, tag, notes_file, *asset_paths = sys.argv[1:]
token = os.environ["GITHUB_TOKEN"]
api = f"https://api.github.com/repos/{repo}"
headers = {
    "Authorization": f"Bearer {token}",
    "Accept": "application/vnd.github+json",
    "X-GitHub-Api-Version": "2022-11-28",
    "User-Agent": "trybit-release",
}


def call(url, method="GET", data=None, content_type="application/json"):
    request = urllib.request.Request(url, data=data, method=method, headers=headers)
    if content_type:
        request.add_header("Content-Type", content_type)
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()


def fail(what, status, body):
    try:
        message = json.loads(body).get("message", "")
    except Exception:
        message = ""
    sys.exit(f"release: {what} failed (HTTP {status}) {message}".rstrip())


def digest(path):
    sha = hashlib.sha256()
    with open(path, "rb") as file:
        for block in iter(lambda: file.read(1 << 20), b""):
            sha.update(block)
    return "sha256:" + sha.hexdigest()


notes = pathlib.Path(notes_file).read_text()
status, body = call(f"{api}/releases/tags/{tag}")
if status == 404:
    payload = json.dumps({
        "tag_name": tag,
        "name": f"TryBit Terminal {tag}",
        "body": notes,
        "draft": False,
        "prerelease": False,
        "make_latest": "true",
    }).encode()
    status, body = call(f"{api}/releases", method="POST", data=payload)
    if status not in (200, 201):
        fail("release creation", status, body)
    print(f"created release {tag}")
elif status == 200:
    release = json.loads(body)
    if release.get("body") != notes:
        payload = json.dumps({"body": notes, "name": f"TryBit Terminal {tag}"}).encode()
        status, body = call(f"{api}/releases/{release['id']}", method="PATCH", data=payload)
        if status != 200:
            fail("release update", status, body)
        print(f"updated release notes for {tag}")
    else:
        print(f"release {tag} already exists")
else:
    fail("release lookup", status, body)

release = json.loads(body)
existing = {asset["name"]: asset for asset in release.get("assets", [])}
for path in asset_paths:
    file = pathlib.Path(path)
    wanted = digest(file)
    old = existing.get(file.name)
    if old and old.get("digest") == wanted:
        print(f"asset unchanged: {file.name}")
        continue
    if old:
        status, body = call(f"{api}/releases/assets/{old['id']}", method="DELETE")
        if status not in (200, 204, 404):
            fail(f"asset replace {file.name}", status, body)
    upload_url = release["upload_url"].split("{")[0]
    url = f"{upload_url}?name={urllib.parse.quote(file.name)}"
    status, body = call(url, method="POST", data=file.read_bytes(), content_type="application/octet-stream")
    if status not in (200, 201):
        fail(f"asset upload {file.name}", status, body)
    uploaded = json.loads(body)
    if uploaded.get("digest") != wanted:
        sys.exit(f"release: uploaded digest for {file.name} does not match the local file")
    print(f"uploaded asset: {file.name} ({file.stat().st_size} bytes)")

print(release["html_url"])
PY
printf '\nrelease done: https://github.com/%s/releases/tag/%s\n' "$REPO" "$TAG"
