Summary: release notes for TryBit Terminal 1.1.0, including the Material UI pass, the new walkthrough, settings and profile form fixes, and what is still missing.

# TryBit Terminal 1.1.0 release notes

Released 2026-12-21. This release brings the Material UI pass, a live walkthrough, and a set of settings and profile form fixes.

## What is in this release

- A Material design layer over the whole window: theme colour roles with no colour literals
  in the UI, Roboto for the interface text, tonal controls, rounded shapes, soft shadows and
  snackbars for short notices. The bundled Roboto font is added under the Apache License 2.0.
- The dark theme now uses the Tabby Gruvbox Dark ANSI palette for the ANSI grid colours and
  a near-black background; neutral interface text stays white.
- A new walkthrough replaces the first-run onboarding. It opens on a built-in demo config and
  shows five topics with ten steps, with live controls, try actions and a Done mark. It covers
  profiles, tabs, snippets, settings and the terminal. Closing it restores the real window and
  never writes the demo state to the config, session or keyring. `Open walkthrough` in
  Settings opens it again at any time.
- The settings panel is rebuilt with shared Material controls and a `Search settings` field.
  Groups are Appearance, Terminal, Window, Status bar, Keybinds and Snippets. Row labels line
  up with their controls, the theme selection list has no colour preview dot, the stepper
  arrows have a tonal background, and the Export folder row fits its path and Reset button.
- Sidebar rail side (`ui.sidebar_side`): the rail and settings panel can sit on the left or
  right edge. The grid makes room on that side.
- Tab numbers can be switched on or off in Settings → Window (`ui.tab_numbers`, default true).
  The tab close cross has rounded corners on all sides, and a pinned tab shows its pin in the
  close-button slot.
- The profile form is rebuilt with centred fields, more space between rows, a scrollable
  content area that stays inside the window, and a larger close button with a hover fill.
- The terminal context menu stays inside the window. Its Split and profile submenus open on
  the right, flip to the left when there is no room, and move up past the bottom edge.
- Improvements from 1.0.0 follow-ups: the title bar keeps a stable named UI font and text
  selection stores physical line numbers so it stays on its text when the view scrolls.
- A `.tar.gz` package with the terminal, askpass helper, desktop entry, icon, man page,
  licences, third-party notices and these release notes. Unpack it and run `./install.sh`.

## What is missing

- Custom theme editing and a theme-based app icon are still planned after this release.
- Translations beyond English, notifications, single-instance handoff, diagnostic logging with
  rotation, image rendering and detached tabs or panes are not built.
- There is no signed package, distribution-native package (`.deb`, `.rpm` or Flatpak) or
  automatic updater.
- There is no plugin system or extension API.
- Windows is not supported. macOS is not built or tested in this release.
- There is no Docker manager yet.
- The terminal uses the system `ssh`, `~/.ssh/config`, agent and `known_hosts`; it does not
  manage SSH keys itself, and jump hops use profiles rather than a picker.
- Font downloading is not built; the font picker uses installed fonts and the bundled fonts.
- Rendering limits remain: bold and italic are synthetic, a wide character draws only its
  first cell, some attributes (strikethrough, dim, hidden, blink) are not drawn, and ligatures
  are not built.
- Not in this release by design: SFTP, serial, telnet, Zmodem, quake/global hotkey mode,
  Tabby-compatible configuration or WezTerm Lua files, telemetry, accounts and cloud sync.
- The by-hand UI checklist in `docs/manual-verification.md` records what has and has not been
  checked by eye on a real desktop. The performance numbers and their measurement method are
  in `docs/perf/README.md`. The 1.1.0 run met the size, memory, start, throughput and 2-frame
  latency limits, but missed the latency parity limit against upstream in that session
  (drawn p50 0.581 ms against 0.443 ms; the 1.0.0 binary measured 0.602 ms in the same
  session).
