Summary: the phase 5 feature: one TOML config file and one tokens file per theme, what each key does, how a change reaches the window without a restart, and what a broken file does.

# Config and theme

Phase 5's goal is the opinionated look, escapable in one step. The criteria are in
`docs/charter.md`: the committed default file reproduces the window, the first-run swap
to `classic-dark` is one action, a theme change needs no restart, no hex outside the
tokens file, and every default is overridable.

## Files

| File | Who writes it | What it holds |
|---|---|---|
| `~/.config/trybit/terminal/config.toml` | the app, on first run | every setting, with every default written out |
| `assets/config.toml` | us | the same file, committed; the text the app writes |
| `assets/themes/trybit-dark.toml`, `assets/themes/classic-dark.toml` | us | the two built-in token sets, embedded in the binary |
| `~/.config/trybit/terminal/<name>.toml` | the user | an optional third theme; `theme = "<name>.toml"` |

`TRYBIT_TERMINAL_CONFIG` names another config file. The measurement scripts use it to
keep their runs out of the real one.

## The config keys

```toml
theme = "trybit-dark"     # a built-in name, or a theme file beside the config
font_family = "Adwaita Mono"
font_size = 15.0          # 6 to 48
scrollback = 3500         # 0 to 1,000,000
[ui]
tab_bar = true            # the off switch for the tab bar
```

Every key is optional in the file; a missing key takes the default, and the default file
writes all of them, so the file and the running window cannot disagree.

The "one action" of the first-run swap is the `theme` line: change its one value to
`classic-dark` and the whole window follows. There is no in-app theme key yet; the
palette and the switcher in phase 6 give it a key binding, and the config key stays the
one place a choice is stored.

## What a change does

A thread compares the modification time and size of the config and, when the theme is a
file, of the theme, every 500 ms. On a change it wakes the event loop, which reads both
files again and applies:

- the terminal palette of every open pane (`Emulator::set_theme`);
- the window clear colour and the chrome (`Renderer::set_background`, `compose`);
- the tab bar on or off, then the layout is recomputed.

`font_family` and `font_size` reload like everything else: the glyph atlas is rasterised
again in place, the cell size and the grid follow it, and the shell sees the new size in
its next window-size report. The window, the device and the surface are not rebuilt. A
family the system does not have falls back to the monospace face, the same as at start.

The old rule, replaced: `font_family` and `font_size` were read at start only, because the
glyph atlas was built once, and
rebuilding it live is its own change. A reload reports that in `findings.md` and the
docs; it is not silent.

## Errors

A file that does not parse, a key that is not known, a value outside its range, a theme
name that is not built in and not a file: each is reported to stderr with the file name
and the reason, and the last good settings stay in force. A missing file on first run is
not an error: the app writes `assets/config.toml` and uses it.

## Colours

There is no colour literal in Rust. `tests/theme.rs` scans `src/` for `#rrggbb` and
`0xrrggbb` and fails, with `src/colour.rs` exempt because that is where the type lives.
The terminal's 16 ANSI colours are the theme's own table, separate from the interface
tokens, as `project-style` requires.

The interface tokens that the style guide's CSS has values for (`chev`, `led1`, `led2`,
`led3`) are taken from `docs/logo/trybit-theme.css`. The owner approved the rest on
2026-12-12: `bg`, `surface`, `text`, `border` and `accent` (with the tokens built on
them) are a neutral ramp around the logo colours. The palette is no longer provisional.
`tests/theme.rs` keeps it readable: text on `bg` and on `surface` stays above 7:1, muted
text and the label on the accent stay above 4.5:1, and the border stays visible against
the background.
