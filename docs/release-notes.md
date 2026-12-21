Summary: release notes for TryBit Terminal 1.2.0, with faster startup, owner-only config and session files, and the codebase cleanup after 1.1.0.

# TryBit Terminal 1.2.0 release notes

Released 2026-12-21. This release cuts startup time, makes local config, session and export files owner-only, and folds in the cleanup work after 1.1.0.

## What is in this release

- Faster startup. The app loads only the bundled terminal font at startup instead of scanning system fonts, and it polls pending terminal output before the first frame. In the recorded run, the first presented frame came at 50.892 ms default and 54.067 ms rich, against 111.475 ms and 113.322 ms in 1.1.0. The stripped binary is 13,628,184 B (1.1.0: 13,739,248 B), and idle RSS is 30,696 kB default and 31,332 kB rich (1.1.0: 33,764 kB and 33,904 kB).
- Owner-only files. Config, session and export files are created with mode 0600, and new directories with mode 0700. Session saves write a new temporary file and rename it into place. Exports pick a new name (`-2`, `-3` and so on) instead of replacing an existing file or following a symlink. Saving a config also tightens the mode of an older file.
- Cleanup after 1.1.0. Dead UI code is removed, the SSH config parser is merged, pty descriptor lifetime is hardened, emulator and compose buffers are reused, the shell frame cache is tighter, and several small allocations are gone. Unused winit features are disabled, release builds use `opt-level = "s"`, and third-party notices were regenerated. `cargo deny check` passes.
- Dependency notes. The project records why RUSTSEC-2026-0253 (`lru` 0.16.4) is not reachable, and the status of the unmaintained `adler`, `paste` and `ttf-parser` warnings. None of the four warnings is a known vulnerability reachable in TryBit today.
- Documentation and repository cleanup. Internal planning notes and stale generated files were removed from the tree. Project text was cleaned up and corrected where it no longer matched the app, including the config file name, font loading and the sidebar description.
- The `.tar.gz` package contains the terminal, askpass helper, desktop entry, icon, man page, licences, third-party notices and these release notes. Unpack it and run `./install.sh`.

## What is missing

- Custom theme editing and a theme-based app icon are still planned.
- Translations beyond English, notifications, single-instance handoff, diagnostic logging with rotation, image rendering and detached tabs or panes are not built.
- There is no signed package, distribution-native package (`.deb`, `.rpm` or Flatpak) or automatic updater.
- There is no plugin system or extension API.
- Windows is not supported. macOS is not built or tested in this release.
- There is no Docker manager yet.
- The terminal uses the system `ssh`, `~/.ssh/config`, agent and `known_hosts`; it does not manage SSH keys itself, and jump hops use profiles rather than a picker.
- Font downloading is not built. The font picker lists the bundled faces, and a config that names a system family falls back to the bundled face.
- Rendering limits remain: bold and italic are synthetic, a wide character draws only its first cell, some attributes (strikethrough, dim, hidden, blink) are not drawn, and ligatures are not built.
- Not in this release by design: SFTP, serial, telnet, Zmodem, quake/global hotkey mode, Tabby-compatible configuration or WezTerm Lua files, telemetry, accounts and cloud sync.
- The by-hand UI checklist in `docs/manual-verification.md` still has open items: the Material visual pass, the walkthrough, the snippet group palette, the snackbar, SSH config import and the first-run walkthrough have not all been checked by eye on a real desktop. The performance method and all run tables are in `docs/perf/README.md`. The 2026-12-21 run met the size, memory, start, throughput and latency budgets, including latency parity against upstream at the private 60 Hz rig; the owner's 180 Hz display and dropped-frame counting were not measured.
