Summary: what `src/emulator/` exposes to the rest of the program, which upstream types stay inside it, and how a rev bump is handled.

# ADR 0004: the emulator adapter surface

Status: accepted 2026-12-11 (phase 2), written before the first line of adapter code.
Upstream: `wezterm-term` at `01821526971234923bc13a67bb3296556b56260f`. Read from `~/.cache/trybit/terminal/baseline/wezterm`.

## The problem

`wezterm-term` has no released version and no semver. Its `Terminal` type, its cell and line types and its configuration trait all change without notice. If those types spread through our crates, a rev bump becomes a refactor of the whole program. The adapter is the one place we pay that cost. This ADR fixes its surface now, while the surface is small.

## Facts read from the pinned source

- `Terminal::new(size: TerminalSize, config: Arc<dyn TerminalConfiguration + Send + Sync>, term_program: &str, term_version: &str, writer: Box<dyn Write + Send>) -> Terminal`. The writer receives encoded input and answerback, not the screen.
- `TerminalSize { rows, cols, pixel_width, pixel_height, dpi }`.
- `TerminalConfiguration` declares 15 methods and **one** is required: `color_palette()`. The rest have defaults: `scrollback_size` (3500), `enable_csi_u_key_encoding` (false), `enable_kitty_graphics` (false), `enable_kitty_keyboard` (false), `unicode_version` (9), `bidi_mode` (off), `enq_answerback` (empty), `generation` (0).
- `Terminal` derefs to `TerminalState`: `screen() -> &Screen`, `advance_bytes(&[u8])`, `set_clipboard(&Arc<dyn Clipboard>)`.
- `Screen::visible_lines()` exists but is `#[cfg(test)]`, so it is not available to us. The screen does expose `physical_rows`, `phys_row(VisibleRowIndex)` and `lines_in_phys_range(Range<PhysRowIndex>) -> Vec<Line>`, which is what the adapter uses. A `Line` gives `as_str() -> Cow<str>`. `Screen::scrollback_rows()` is misnamed upstream: it returns `self.lines.len()`, the total line count including the visible rows, so the adapter subtracts `physical_rows` itself.
- Line feeds without a carriage return stair-step, as in a real terminal: the kernel's pty layer adds the `\r` in normal use, and a fixture that feeds raw bytes must write `\r\n`.
- `ColorPalette` is not re-exported at the crate root; its path is `wezterm_term::color::ColorPalette`.
- The crate's own tests build a terminal with a small config struct and a `Vec<u8>` writer, so the minimum viable adapter is small.

## Decision

`src/emulator/` is a facade with these rules.

1. **One module, one public type, no upstream types outside.** The public surface is `Emulator` and its methods. No other module names `wezterm_*`. `cargo tree` shows the dependency; the compiler enforces the rest.
2. **Upstream types in signatures are forbidden.** Methods take and return our types: `Emulator::new(Geometry, Policy)`, `feed(&[u8])`, `visible_lines() -> Vec<String>`, `scrollback_rows() -> usize`, `cursor() -> Cursor`. `Line`, `Cell` and `SrgbaTuple` do not cross the boundary; if a caller needs colour, the adapter converts to our own colour type at the edge (phase 5, with the theme tokens).
3. **Horizontal geometry lives in the adapter.** `TerminalSize` needs pixel sizes; the adapter takes ours as `Geometry { rows, cols, cell_width_px, cell_height_px, dpi }` and translates. Callers never see `TerminalSize`.
4. **Every configuration default is a decision we make, not an accident.** The first version pins: scrollback 3500, kitty graphics off, kitty keyboard off, CSI-u off, unicode version 9, bidi off, no answerback. Each one becomes a config key when a phase needs it, and then it comes from `src/config/`, not from a literal in the adapter.
5. **The writer is the pty.** `Terminal::new` needs a writer for answerback and encoded input. Phase 2 passes a sink; phase 4 passes the pty writer. The adapter never opens a pty itself.
6. **Clipboard stays a trait call.** OSC 52 reaches the host through `set_clipboard`, wired in phase 7 from `src/secrets/` and the platform layer. The adapter does not touch the OS clipboard.
7. **Errors are ours.** Upstream panics on impossible states; we do not wrap that in `Result`. A fixture that panics is a bug report upstream, not an error path of ours.

## Amendment, 2026-12-12: colours cross the boundary

Rule 2 said colour would wait for the theme tokens. The renderer needed it earlier, so the facade now has three more of our own types:

- `Colour { r, g, b }`, 8 bits per channel, sRGB, opaque. Alpha is dropped because a terminal cell background is opaque; the window's own opacity is a later config key.
- `Cell { ch, fg, bg, bold, italic, underline }`, one per cell. `ch` is the first character of the cell, and a blank cell is a space. The three flags come from upstream's intensity, italic and underline attributes; the underline style, strikethrough, dim and blink are not carried yet.
- `Emulator::visible_cells() -> Vec<Vec<Cell>>` and `Emulator::default_colours() -> (Colour, Colour)`.

The adapter does three conversions at the edge, so the renderer never resolves anything: palette index to RGB through the terminal's own palette, true colour to RGB, and the reverse-video swap of the pair. Upstream's `CellRef`, `CellAttributes` and `ColourAttribute` stay inside the module.

Known gap, recorded rather than hidden: a wide character occupies two cells upstream, and the second cell arrives as padding with no text, so it stays a blank with default colours. The picture of a full-width character therefore shows its left half only until the atlas and the shape run learn about widths.

## Bumping the rev

1. Change the `rev` in `Cargo.toml`, then `cargo build`. The errors are all in `src/emulator/`; if they are not, rule 1 was broken and the fix is to move the leak back.
2. Re-run the fixtures and `./scripts/bench.sh all`.
3. Note in the commit message: the new rev, the upstream commits that touch the crates we use, and any change in behaviour the fixtures show.
4. A bump is its own item, with the owner's approval, per ADR 0001 rule 3.

## Alternatives and their cost

| Alternative | Cost |
|---|---|
| Expose `wezterm_term::Terminal` directly and let every module use it | Zero code now; a rev bump edits every module, and the renderer grows a dependency on a type that is free to change. |
| Write our own screen model and copy upstream lines into it each frame | Clean independence; pays a full copy of the visible screen per frame and a second source of truth for cells, colours and attributes. It also throws away upstream's stable-row and sequence-number work. |
| Wrap in a trait object for testability (`dyn TerminalEmulator`) | Fakes for tests; an extra indirection on the hot path and a mocking burden for a crate that can be tested headless already, as its own tests show. |

## Consequences

- Good: a rev bump touches one file. The renderer can be written against a small, stable vocabulary. The fixtures in `tests/fixtures/` test the adapter, not upstream's parser.
- Cost: every new feature needs a deliberate addition to the facade, and a conversion at the edge. That is the work that keeps the boundary honest.
- Cost: we give up types the renderer would find convenient (`Line`, `Cell`), so phase 3's renderer asks the adapter for what it needs instead of reading upstream structures.
