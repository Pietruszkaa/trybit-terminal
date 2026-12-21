#!/bin/sh
# Summary: installs the unpacked TryBit Terminal package into PREFIX (default /usr).
# DESTDIR is prepended when set, for staging an install without root.
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
prefix=${PREFIX:-/usr}
dest="${DESTDIR:-}${prefix}"

install_file() {
    mode=$1
    src=$2
    dst=$3
    install -Dm "$mode" "$here/$src" "$dest/$dst"
}

install_file 755 bin/trybit-terminal bin/trybit-terminal
install_file 755 bin/trybit-terminal-askpass bin/trybit-terminal-askpass
install_file 644 share/applications/io.trybit.Terminal.desktop share/applications/io.trybit.Terminal.desktop
install_file 644 share/icons/hicolor/scalable/apps/io.trybit.Terminal.svg share/icons/hicolor/scalable/apps/io.trybit.Terminal.svg
install_file 644 share/man/man1/trybit-terminal.1.gz share/man/man1/trybit-terminal.1.gz
install_file 644 share/doc/trybit-terminal/LICENSE share/doc/trybit-terminal/LICENSE
install_file 644 share/doc/trybit-terminal/THIRD-PARTY-NOTICES.md share/doc/trybit-terminal/THIRD-PARTY-NOTICES.md
install_file 644 share/doc/trybit-terminal/RELEASE-NOTES.md share/doc/trybit-terminal/RELEASE-NOTES.md
install_file 644 share/licenses/trybit-terminal/liberation-mono-nerd-font.txt share/licenses/trybit-terminal/liberation-mono-nerd-font.txt
install_file 644 share/licenses/trybit-terminal/roboto.txt share/licenses/trybit-terminal/roboto.txt
install_file 644 share/licenses/trybit-terminal/lucide.txt share/licenses/trybit-terminal/lucide.txt

printf 'installed trybit-terminal %s under %s\n' "${VERSION:-unknown}" "$dest"
