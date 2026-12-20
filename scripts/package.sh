#!/usr/bin/env bash
# Summary: builds the release binary and a relocatable tar.gz package, then unpacks and staging-installs it to check the desktop entry, man page and notices.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

die() { printf 'package: %s\n' "$*" >&2; exit 1; }
command -v python3 >/dev/null || die "python3 is needed"
VERSION="$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["package"]["version"])')"
ARCH="$(uname -m)"
NAME="trybit-terminal-$VERSION-$ARCH"
DIST="$ROOT/dist"
STAGE="$DIST/$NAME"
TARBALL="$DIST/$NAME.tar.gz"

if [ "${TRYBIT_SKIP_BUILD:-0}" != "1" ]; then
  cargo build --release --locked --bin trybit-terminal --bin trybit-terminal-askpass || die "release build failed"
fi
[ -x target/release/trybit-terminal ] || die "missing target/release/trybit-terminal"
[ -x target/release/trybit-terminal-askpass ] || die "missing target/release/trybit-terminal-askpass"

python3 scripts/notices.py || die "notices generation failed"
[ -s THIRD-PARTY-NOTICES.md ] || die "missing THIRD-PARTY-NOTICES.md"
[ -s LICENSE ] || die "missing LICENSE"
[ -s docs/release-notes.md ] || die "missing docs/release-notes.md"

rm -rf "$STAGE" "$TARBALL"
mkdir -p \
  "$STAGE/bin" \
  "$STAGE/share/applications" \
  "$STAGE/share/icons/hicolor/scalable/apps" \
  "$STAGE/share/man/man1" \
  "$STAGE/share/doc/trybit-terminal" \
  "$STAGE/share/licenses/trybit-terminal"

install -m755 target/release/trybit-terminal "$STAGE/bin/trybit-terminal"
install -m755 target/release/trybit-terminal-askpass "$STAGE/bin/trybit-terminal-askpass"
install -m644 packaging/io.trybit.Terminal.desktop "$STAGE/share/applications/io.trybit.Terminal.desktop"
install -m644 logo/trybit-dark.svg "$STAGE/share/icons/hicolor/scalable/apps/io.trybit.Terminal.svg"
gzip -9n -c packaging/trybit-terminal.1 > "$STAGE/share/man/man1/trybit-terminal.1.gz"
install -m644 LICENSE "$STAGE/share/doc/trybit-terminal/LICENSE"
install -m644 THIRD-PARTY-NOTICES.md "$STAGE/share/doc/trybit-terminal/THIRD-PARTY-NOTICES.md"
install -m644 docs/release-notes.md "$STAGE/share/doc/trybit-terminal/RELEASE-NOTES.md"
install -m644 LICENSES/liberation-mono-nerd-font.txt "$STAGE/share/licenses/trybit-terminal/liberation-mono-nerd-font.txt"
install -m644 LICENSES/roboto.txt "$STAGE/share/licenses/trybit-terminal/roboto.txt"
install -m644 LICENSES/lucide.txt "$STAGE/share/licenses/trybit-terminal/lucide.txt"
install -m755 packaging/install.sh "$STAGE/install.sh"

tar --sort=name --mtime='UTC 2026-12-16' --owner=0 --group=0 --numeric-owner \
  -C "$DIST" -czf "$TARBALL" "$NAME"

# Check that the package itself installs the desktop entry, man page and notices into a
# staging root. No root privileges are needed.
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
tar -xzf "$TARBALL" -C "$TMP"
DESTDIR="$TMP/root" PREFIX=/usr VERSION="$VERSION" "$TMP/$NAME/install.sh" >/dev/null
for file in \
  usr/bin/trybit-terminal \
  usr/bin/trybit-terminal-askpass \
  usr/share/applications/io.trybit.Terminal.desktop \
  usr/share/icons/hicolor/scalable/apps/io.trybit.Terminal.svg \
  usr/share/man/man1/trybit-terminal.1.gz \
  usr/share/doc/trybit-terminal/LICENSE \
  usr/share/doc/trybit-terminal/THIRD-PARTY-NOTICES.md \
  usr/share/doc/trybit-terminal/RELEASE-NOTES.md \
  usr/share/licenses/trybit-terminal/roboto.txt \
  usr/share/licenses/trybit-terminal/lucide.txt; do
  [ -e "$TMP/root/$file" ] || die "installed package is missing $file"
done
gzip -t "$TMP/root/usr/share/man/man1/trybit-terminal.1.gz" || die "installed man page is not valid gzip"
if command -v desktop-file-validate >/dev/null; then
  desktop-file-validate "$TMP/root/usr/share/applications/io.trybit.Terminal.desktop" || die "desktop entry is invalid"
fi
printf 'package: %s (%s bytes)\n' "${TARBALL#"$ROOT"/}" "$(stat -c %s "$TARBALL")"
printf 'install check ok: desktop entry, icon, man page, licence and notices install into a staging root\n'
