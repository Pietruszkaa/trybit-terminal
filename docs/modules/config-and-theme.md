Summary: the config file and the theme tokens: what is read, what is validated, how a change reaches the window, and the rules a change must keep.

# Config and theme

## Config (`src/config/`)

`Config` is the running settings. `Config::path()` returns `TRYBIT_TERMINAL_CONFIG` when
set, else `$XDG_CONFIG_HOME/trybit/terminal/config.toml` (or `~/.config/...`).

- `Config::load(path)` reads and validates; every failure is a `String` with the file name
  and the reason.
- `Config::parse(text, dir)` is the pure part; `dir` is where a theme path resolves.
- `Config::load_or_first_run(path)` is what the app calls: a good file wins, a missing file
  is written from `assets/config.toml`, a broken file keeps the defaults and reports.
- `Config::write_default(path)` creates the directory and writes the committed template.
- `watch_paths(path, config)` lists the config and, when the theme is a file, the theme.

`src/config/watch.rs` wakes the app. `spawn(paths, every, on_change)` starts a thread that
compares the mtime and size of each path, and calls the closure once per change. The
returned flag stops it. `POLL` is 500 ms.

Invariants:
- every default is a key in `assets/config.toml`; `tests/config.rs` checks that the file
  parses to `Config::default()`; the tab bar is always shown, and `ui.logo` controls the
  logo;
- an unknown key is refused (`deny_unknown_fields`), not ignored;
- a broken file never stops the app and never replaces the last good settings;
- two snippets may share a key when both have non-empty pins and share no pin; a global
  snippet conflicts with every other snippet on the same key;
- `font_family` and `font_size` reload like the colours: `App::apply_font` asks the
  renderer for a new atlas, takes the new cell size, and recomputes the grid; a font
  that does not build leaves the old one in place. `font_size` is logical:
  `font_pixels(size, scale)` gives the pixels the atlas is rasterised at.
- the watch list is rebuilt on every reload (`App::retarget_watch`), because a config
  that starts naming a theme file would otherwise leave that file unwatched.

## Theme (`src/theme/`)

`Theme` has `ui: Ui` (the 15 interface tokens), `terminal: Terminal` (foreground,
background, cursor, selection) and `ansi: [Colour; 16]`, in `ANSI_NAMES` order.

- `Theme::parse(text)` requires every token; the error names the token, not the line.
- `Theme::builtin(name)` reads one of `BUILTINS`; `Theme::load(choice, dir)` takes a
  built-in name or a path relative to the config directory.
- `Theme::default()` is `dark`, built from `assets/themes/trybit-dark.toml` and the
  logo tokens.
- `SELECTION_ALPHA` is how much of `terminal.selection` covers a selected cell.

Rules:
- no colour literal outside `src/colour.rs`; `tests/theme.rs` scans `src/` and fails;
- the ANSI table is the terminal's, the interface tokens are the chrome's; the style
  guide keeps them apart;
- a theme change is applied by `Emulator::set_theme`, `Renderer::set_background` and the
  next `compose`; no restart.

`Colour` (`src/colour.rs`) is the program's only colour type: hex parse and format,
`rgba` for the renderer, `mix` and `blend` for chrome and overlays.

`Atlas` (`src/render/atlas.rs`) rasterises on demand: `ensure` takes the characters of
the frame, adds the ones it does not have, and bumps `generation` so the painter uploads
the texture again. `Chain` answers which system face has a character, trying the faces
that answered recently first; without that, each new CJK character pays a scan of every
face on the machine.

The interface palette was approved on 2026-12-12: logo tokens from the style guide, a
neutral ramp around them for the rest, with `tests/theme.rs` checking the contrast. See
`docs/specs/config-and-theme.md`.
