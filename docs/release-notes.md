Summary: release notes for TryBit Terminal 1.0.0, including what the package installs and what is still missing.

# TryBit Terminal 1.0.0 release notes

Released 2026-12-17. This is the first full release for Linux on Wayland and X11.

## What is in this release

- A desktop terminal with tabs, split panes, scrollback, mouse selection, clipboard,
  configurable fonts and eight built-in colour themes with live reload. Custom theme
  files beside the config also load and reload without a restart.
- An own window shell: a title bar with the logo dots and tabs, drag tab reorder, a
  right-click tab menu for rename, pin or unpin and duplicate, a tab switcher
  (`Ctrl+Tab` / `Ctrl+Shift+Tab`) and a status bar with processor, memory percentage,
  disks, network and reported progress. The tab bar is always shown; the logo can be
  switched off in settings and the tabs move into its place.
- One slim sidebar rail with profile tiles and hover names. `Ctrl+Shift+B` shows and
  hides it; when it is hidden, a Settings button in the title bar opens the panel.
- Saved tabs and session restore in `session.toml` (`ui.restore_session`): layout,
  ratios, active tab, custom names, pinned tabs, profiles, working directories and
  scrollback. A broken session file opens a notice with Keep and Delete.
- SSH profiles and legacy command profiles. New profiles start as SSH; SSH profiles
  start the system `ssh`, pin `StrictHostKeyChecking=ask`, support jump hops and keep
  passwords in the desktop keyring through `secret-tool`, passed to `ssh` by the
  `trybit-terminal-askpass` helper. Profiles can override theme, font family and font
  size, pick an icon from the curated set and pick a colour with a hue/saturation wheel
  and brightness slider.
- SSH config import from `~/.ssh/config`: follows Include and resolves Host aliases
  with `ssh -G`, keeps aliases, jump chains, explicit IdentityFile and agent settings,
  and can import every host at once. Older command profiles can be converted to a
  global snippet from the edit form.
- Snippets with profile pins and key chords. Snippets pinned to separate profiles may
  share a key chord; a global snippet still conflicts with any other snippet on the
  same chord. The snippet group palette opens from `Ctrl+Shift+Space`.
- A command palette (`Ctrl+Shift+P`) that searches every window action and profile,
  ranks recent profiles first and keeps a wide layout for long action names.
- A settings panel with theme-token styling in dark and light themes, numeric sliders
  with arrow buttons and centred editable fields, a font list loaded after the first
  frame, a system directory chooser for the export directory, cursor shape and blink
  settings, link opening with an optional modifier, a real Language selector with
  English, editable key chords and theme swatches. Numeric fields keep their draft while
  focused and commit on Enter or leave; scrollback stops at 50000 lines.
- Terminal links: OSC 8 and visible HTTP/HTTPS links open in the desktop browser, with
  an optional link modifier. A plain click selects text when a modifier is set.
- A first-run walkthrough (`ui.onboarding`, true only in a newly written config and
  reopenable with Show again in Settings): one page per part of the window, a highlight
  on the UI it points at and the keys for that part. Back, Next, Skip, Finish and Escape
  work, and dismissing it writes `onboarding = false`.
- Export to file shows a small bottom-center popup with the saved path. Profile and
  snippet popups have an `×` close button. The empty Vault page is gone; passwords stay
  under Host credentials in the profile popup.
- A `.tar.gz` package with the terminal, the askpass helper, a desktop entry
  (`io.trybit.Terminal`), an icon, a man page (`trybit-terminal(1)`), the licence,
  third-party notices and these release notes. Unpack it and run `./install.sh`;
  set `DESTDIR` or `PREFIX` to install into a staging root or a user prefix.

## What is missing

- Custom theme editing (colours, rounding, borders, terminal grid background, logo
  colours) and a theme-based app icon are planned after v1. The built-in themes still
  change the whole window now.
- Translations beyond English, notifications, single-instance handoff, diagnostic
  logging with rotation, an image rendering engine and detached tabs, splits or grids
  in separate windows are not built.
- There is no signed package, no distribution-native package format (`.deb`, `.rpm`
  or Flatpak) and no automatic updater. The package is a relocatable tarball.
- There is no plugin system and no extension API. Plugins are planned after v1.
- Windows is not supported. macOS is not built or tested in this release. Both are
  post-V1 platform work.
- There is no Docker manager yet.
- The terminal does not manage SSH keys itself and has no encrypted key export. It
  uses the system `ssh`, `~/.ssh/config`, the agent and `known_hosts`.
- SSH port forwarding and a jump-host picker are not built. Jump hops use profiles.
- Font downloading is not built; the font picker uses installed fonts, and the bundled
  font is Liberation Mono Nerd Font Mono.
- Rendering limits: bold is synthetic (the normal glyph drawn twice), italic is a
  synthetic slant, a wide character draws only its first cell, strikethrough, dim,
  hidden and blink are not drawn, all underline styles look the same, and ligatures
  are not built.
- Not in v1 by design: SFTP, serial, telnet, Zmodem, quake/global hotkey mode,
  Tabby-compatible configuration or WezTerm Lua files, telemetry, accounts and cloud
  sync.
- The by-hand UI checklist in `docs/manual-verification.md` records what has and has
  not been checked by eye on a real desktop. The performance numbers and their
  measurement method are in `docs/perf/README.md`.
- All six v1 performance targets are met on the final build: binary 0.564 of upstream,
  idle memory 0.370, full-scrollback memory 0.395, cold start 32 ms against 49 ms,
  throughput 28 MB/s against 23 MB/s, and private 60 Hz input-to-presented p95
  16.745 ms (1.00 frames, parity 0.89 at p50 and 0.58 at p95 against the same upstream
  baseline). The measurement table and its notes are in `docs/perf/README.md`; the
  owner's 180 Hz display was not re-measured for this build, so the 2-frame limit is
  reported on the private 60 Hz run.
