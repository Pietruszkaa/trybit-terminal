<div align="center">
<img src="https://capsule-render.vercel.app/api?type=waving&color=6ea8ff&height=90&section=header" width="100%" />

<div align="left">
    <picture>
        <source media="(prefers-color-scheme: dark)" srcset="logo/trybit-dark.svg">
        <img alt="TryBit Terminal logo" src="logo/trybit-light.svg" width="180">
    </picture>

<h1>TryBit Terminal</h1>

<picture><source media="(prefers-color-scheme: dark)" srcset="https://www.shieldcn.dev/badge/-Rust-000000.svg?logo=rust&amp;variant=branded&amp;size=sm&amp;mode=dark"><img alt="Rust" src="https://www.shieldcn.dev/badge/-Rust-000000.svg?logo=rust&amp;variant=branded&amp;size=sm&amp;mode=light"></picture>

[![license](https://shieldcn.dev/github/vercel/next.js/license.svg)](https://github.com/vercel/next.js)
<picture><source media="(prefers-color-scheme: dark)" srcset="https://www.shieldcn.dev/github/release/pietruszkaa/trybit-terminal.svg?size=sm&amp;mode=dark"><img alt="Release" src="https://www.shieldcn.dev/github/release/pietruszkaa/trybit-terminal.svg?size=sm&amp;mode=light"></picture>
<picture><source media="(prefers-color-scheme: dark)" srcset="https://www.shieldcn.dev/github/commits/pietruszkaa/trybit-terminal.svg?variant=secondary&amp;size=sm&amp;mode=dark"><img alt="Commits" src="https://www.shieldcn.dev/github/commits/pietruszkaa/trybit-terminal.svg?variant=secondary&amp;size=sm&amp;mode=light"></picture>

TryBit Terminal is a desktop terminal for Linux (Wayland and X11) built on the
`wezterm-term` emulation core. It adds SSH profiles, snippets, themes, a right-hand
profile rail, a command palette and a settings panel in one native Rust window.

<img width="2560" height="1396" alt="Zrzut ekranu_20261218_000257" src="https://github.com/user-attachments/assets/1485ff3c-422a-4428-bb07-aeecabedd029" />

<img src="https://raw.githubusercontent.com/Mayur-Pagote/README_Design_Kit/main/public/Assets/Blue%20Line.gif" width="100%" height="2px" />

## Requirements

- Linux with Wayland or X11.
- Rust and Cargo for a build from source.
- Python 3 for the packaging and notices scripts.
- `secret-tool` and a Secret Service provider for saved SSH passwords.
- System `ssh` for SSH profiles.

## Installation

Build the terminal and the askpass helper from a checkout:

```sh
cargo build --release --locked --bin trybit-terminal --bin trybit-terminal-askpass
```

To build a relocatable package with a desktop entry, icon and man page, run:

```sh
./scripts/package.sh
```

The script writes `dist/trybit-terminal-<version>-<arch>.tar.gz`. The archive contains
`install.sh`, which installs into `/usr` by default; set `PREFIX` or `DESTDIR` to change
the destination. See [docs/packaging.md](docs/packaging.md) for details.

## Configuration

On first run the terminal writes `~/.config/trybit/terminal/config.toml` from
[assets/config.toml](assets/config.toml). Set `TRYBIT_TERMINAL_CONFIG` to use another
config file. The file holds the theme, font, profiles, snippets, key chords, status bar
switches and interface settings; changes are watched and applied without a restart.
The full key reference is in
[docs/specs/config-and-theme.md](docs/specs/config-and-theme.md).

## Quick start

```sh
cargo run --bin trybit-terminal
```

## What it does

- Tabs and split panes with scrollback, mouse selection, clipboard support and
  configurable fonts.
- Eight built-in themes with a bundled LiterationMono Nerd Font Mono face.
- SSH profiles that start the system `ssh`, support jump hops and keep passwords in the
  desktop keyring through the `trybit-terminal-askpass` helper.
- Saved snippets with profile pins and keyboard chords.
- A right sidebar rail, command palette, tab switcher and settings panel with editable
  key chords and live config reload.
- A status bar for processor, memory, disks, network and reported progress.

## Documentation

- [Window shell and interface](docs/specs/window-shell.md)
- [Profiles and SSH](docs/specs/profiles-and-ssh.md)
- [Snippets and keys](docs/specs/snippets-and-keys.md)
- [Packaging](docs/packaging.md)
- [Roadmap and future steps](docs/specs/future-steps.md)
- [Manual verification checklist](docs/manual-verification.md)
- [Performance method and results](docs/perf/README.md)
- [Project charter](docs/charter.md)

## Testing

```sh
cargo test --workspace --all-features
```

`./scripts/ci.sh` runs the documentation, notices, formatting, lint, test and API
documentation checks; it also runs `cargo deny check` when `cargo-deny` is installed.

## Changelog

See [release notes](docs/release-notes.md).

## Credits

Emulation comes from WezTerm's `wezterm-term` crate. Icons are from Lucide and the
bundled font is Liberation Mono with Nerd Fonts patches (LiterationMono Nerd Font Mono).
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) lists the licences for these and other
dependencies.

## License

TryBit Terminal is released under the MIT licence. See [LICENSE](LICENSE).

<div align="center">
  <img src="https://capsule-render.vercel.app/api?type=waving&color=6ea8ff&height=90&section=footer" width="100%" />
</div>
