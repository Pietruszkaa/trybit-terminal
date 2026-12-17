Summary: release notes for TryBit Terminal 0.6.0-pre, including what the package installs and what is still missing.

# TryBit Terminal 0.6.0-pre release notes

Released 2026-12-16. This is a pre-release for Linux on Wayland and X11.

The working tree after this pre-release adds saved tabs and session restore
(`session.toml`, with `ui.restore_session`), tab drag reorder, and a right-click tab menu
for rename, pin or unpin and duplicate. Phase 10 adds the snippet group palette, system
export directory chooser, full SSH config import with import all, cursor shape and blink
settings, link opening with an optional modifier, command-profile migration and recent
profiles in the palette. Phase 11 adds one slim sidebar rail with a Settings button in
the title bar while the rail is hidden, a theme-token widget style for lists and buttons,
more profile icons, a circular colour picker, numeric sliders with arrow buttons and
centred editable fields, a 50000 line scrollback limit, a first-run walkthrough
(`ui.onboarding`, true only in a newly written config and reopenable from Settings) with
a page per part of the window, its keys and a highlight on the UI it points at, a real
Language selector with English, and a font list loaded after the first frame. The
checks are in `docs/manual-verification.md` under Phase 9, Phase 10
and Phase 11.

## What is in this release

- A desktop terminal with tabs, split panes, scrollback, mouse selection, clipboard,
  configurable fonts and live colour themes.
- A right sidebar with profiles and snippets, a command palette, a tab switcher, a
  settings panel and editable key chords.
- SSH profiles and legacy command profiles. New profiles start as SSH; SSH profiles
  start the system `ssh`, pin `StrictHostKeyChecking=ask`, support jump hops and keep
  passwords in the desktop keyring through `secret-tool`, passed to `ssh` by the
  `trybit-terminal-askpass` helper.
- Per-profile look overrides for theme, font family and font size, chosen from lists
  in the profile popup.
- V1 notice tweaks: the tab bar is always shown, the logo can be switched off in
  settings and the tabs move into its place, profile names animate faster, profile
  tiles grow and push neighbours on hover, and the settings, snippets and new-profile
  tiles no longer draw popup names.
- V1 notice tweaks: Escape closes the profile and snippet popups, the tab close target
  is larger, the new-tab button is square with a larger `+`, the settings panel shows
  the theme lead colour and a language placeholder, memory shows a percentage, the
  command palette is wider, and the profile popup is narrower and taller with dropdowns
  for theme, font and size.
- Snippets pinned to separate profiles may share a key chord. A global snippet still
  conflicts with any other snippet on the same chord.
- Additional V1 tweaks: profile and snippet popups have an `×` close button at the top
  right, the status bar memory shows only a percentage, the empty Vault page is gone,
  profile names stay readable further down the rail, Export to file shows a small
  bottom-center popup with the saved path, and the Settings theme list shows the
  lowercase theme IDs (`dark`, `dark-red`, and so on).
- A `.tar.gz` package with the terminal, the askpass helper, a desktop entry
  (`io.trybit.Terminal`), an icon, a man page (`trybit-terminal(1)`), the licence,
  third-party notices and these release notes. Unpack it and run `./install.sh`;
  set `DESTDIR` or `PREFIX` to install into a staging root or a user prefix.

## What is missing

- Links are opened from the terminal (OSC 8 and visible HTTP/HTTPS URLs), with an
  optional link modifier key; cursor shape and blink are configurable in settings.
  Snippet groups open in a palette-like list from one chord, and the export directory is
  chosen through the system directory dialog.
- Custom theme editing (colours, rounding, borders, terminal grid background, logo
  colours) and a theme-based app icon are planned after v1. The built-in themes still
  change the whole window now.
- Translations beyond English, notifications, single-instance handoff, diagnostic
  logging with rotation and an image rendering engine are not built. Detaching tabs,
  splits or grids into separate windows is not built.
- There is no signed package, no distribution-native package format (`.deb`, `.rpm`
  or Flatpak) and no automatic updater. The package is a relocatable tarball.
- There is no plugin system and no extension API. Plugins are planned after v1.
- Windows is not supported. macOS is not built or tested in this release. Both are
  post-V1 platform work.
- There is no Docker manager yet.
- The terminal does not manage SSH keys itself and has no encrypted key export.
  It uses the system `ssh`, `~/.ssh/config`, the agent and `known_hosts`.
- SSH port forwarding and a jump-host picker are not built. Importing from
  `~/.ssh/config` now follows Include and resolves each literal Host alias with
  `ssh -G`, keeping host aliases, jump chains, explicit IdentityFile and agent settings;
  Import all creates every host at once.
- Font downloading is not built; the font picker uses installed fonts, and the
  bundled font is Liberation Mono Nerd Font Mono.
- Rendering limits: bold is synthetic (the normal glyph drawn twice), italic is a
  synthetic slant, a wide character draws only its first cell, strikethrough, dim,
  hidden and blink are not drawn, all underline styles look the same, and ligatures
  are not built.
- Not in v1 by design: SFTP, serial, telnet, Zmodem, quake/global hotkey mode,
  Tabby-compatible configuration or WezTerm Lua files, telemetry, accounts and
  cloud sync.
- The by-hand UI checklist in `docs/manual-verification.md` records what has and
  has not been checked by eye on a real desktop. The performance numbers and their
  measurement method are in `docs/perf/README.md`.
- All six v1 performance targets are met. On the final private 60 Hz run TryBit
  draws the echo frame at p50 0.331 ms, p95 0.757 ms against upstream's 0.386/
  0.776 ms (0.86 and 0.98 of upstream), and key to `presented` is p95 17.364 ms
  (1.04 frames). The 2-frame limit is met on the private rig; the owner's 180 Hz
  display was not re-measured for this build.
