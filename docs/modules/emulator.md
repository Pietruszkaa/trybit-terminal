Summary: the adapter over `wezterm-term`: our types on the outside, upstream's on the inside, and the only place an upstream type is named.

# `emulator`

## Responsibility

Wraps `wezterm_term::Terminal` so the rest of the program never names an upstream type.
Feeds output in, hands cells, titles, the cursor and the encoded input out. See ADR 0004.

## API

| Call | What it does |
|---|---|
| `Emulator::new(geometry, policy)` | An emulator with no pty; input goes nowhere. Used by tests and fixtures. |
| `Emulator::with_writer(geometry, policy, writer)` | The same, with the pty as the writer for encoded input. |
| `feed(bytes)` | Parses program output. A chunk may end mid-sequence. |
| `visible_cells()` | Rows of `Cell { ch, fg, bg, bold, italic, underline, cursor }`, with palette indices, true colour and reverse video already resolved. `cursor` carries a bar or underline cursor mark for the painter. |
| `hyperlink_at(row, col)` | The OSC 8 hyperlink URI on the visible cell, when one is set. |
| `visible_lines()`, `scrollback_rows()` | Text, and the rows above the visible area. |
| `history_lines()` | Text of every kept line, oldest first, including the visible rows, trimmed of blank ends. |
| `restore_history(lines)` | Feeds saved lines back into a new emulator, with control characters made spaces. |
| `default_colours()` | The palette's foreground and background. |
| `key_down(Key, Mods)` | Encodes one key press into the writer. |
| `resize(geometry)`, `title()`, `cursor_cell()` | The rest of what a pane needs. `CursorShape` and `CursorMark` are our own cursor types. |

## Invariants

- No other module imports `wezterm_*`. A rev bump is a change to this file.
- `Cell` is ours: `Colour { r, g, b }` of 8 bits per channel, no upstream colour type.
- `Geometry` is cells plus one cell size in pixels; the adapter multiplies, because
  upstream wants the whole grid in pixels.
- `cursor_cell()` returns `None` when the program hid the cursor. The visibility type
  lives in another upstream crate, so the check compares against its default.

## Pitfalls

- Upstream `key_down` writes to the writer it was given at construction. A terminal built
  without a writer sends nothing, which is why the fixtures use `new` and panes use
  `with_writer`.
- `Screen::visible_lines()` is `#[cfg(test)]` upstream, so the adapter reads
  `physical_rows`, `phys_row(0)` and `lines_in_phys_range`.
- `Screen::scrollback_rows()` returns the total line count, so the adapter subtracts the
  visible rows.
- Restored history is fed as plain text with CRLF after each line. It is not a saved
  escape stream, so colours and attributes of old scrollback are not restored.
