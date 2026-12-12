Summary: why the config and the themes are TOML files read with `serde`, why the theme tokens are committed files rather than Rust constants, and why the watcher is a 500 ms poll.

# ADR 0007: config and theme are TOML files

Date: 2026-12-12. Status: accepted.

## Context

Phase 5 needs an opinionated look that is escapable in one step, a theme change without a
restart, and "no hex outside the tokens file". The stack card already names `serde` and
`toml`; `findings.md` already chose TOML over Lua, one committed default file, and a
500 ms poll. This ADR records the shape those decisions take and the cost.

## Decision

- **The config is TOML**, parsed with `serde` into a struct with `deny_unknown_fields`.
  A key that is not known is an error, not a silent typo.
- **The themes are TOML files too**, under `assets/themes/`, embedded with `include_str!`.
  The interface tokens and the terminal's 16 ANSI colours live in the same file because
  they ship together; they stay separate tables because the style guide keeps the UI
  palette and the terminal palette apart.
- **`assets/config.toml` is the default file**, written on first run. It lists every key,
  so the file reproduces the window and no default is hidden in code.
- **Live reload is a poll**: a thread compares mtime and size every 500 ms and wakes the
  event loop through `EventLoopProxy`. No new dependency, no inotify edge cases.
- **Two new direct dependencies**: `serde` (derive) and `toml`. Both were already in the
  stack card. Removal plan: if a smaller TOML reader is wanted later, only
  `src/config/mod.rs` and `src/theme/mod.rs` change.

## Alternatives

- **Lua**: rejected in `findings.md`; it keeps 14k upstream lines and a scripting surface.
- **Environment variables only**: cannot express a file the user edits in one step, and
  the first-run swap would need a restart.
- **`notify`/inotify**: more precise, but a dependency and a thread for a feature that
  needs at most 500 ms of latency.
- **Colours as Rust constants**: would fail the "no hex outside the tokens file" rule and
  make a user theme impossible.

## Cost

- Two dependencies (the v1 budget is 20 direct crates; this makes 14).
- A 500 ms delay before a change appears.
- `font_size` and `font_family` reload with the rest of the file: the atlas is
  rasterised again in place and the shell sees the new size. The cost is that a font
  change re-rasterises every glyph and re-uploads one texture, which is rare enough.
- The interface token values were not on file. `trybit-dark.toml` uses a neutral ramp
  around the logo colours. The owner approved the palette on 2026-12-12.
