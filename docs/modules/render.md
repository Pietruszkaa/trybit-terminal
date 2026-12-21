Summary: the GPU side: one wgpu surface, one instanced quad pipeline, a glyph atlas and the offscreen path that writes a PNG.

# `render`

## Responsibility

Draws a grid of cells. Knows nothing about tabs, sessions or config: it takes cells and
puts their pixels on a surface.

## API

| Call | What it does |
|---|---|
| `Renderer::new(window, backends, background)` | Surface, adapter, device, pipeline. Asks for the adapter's own texture limit. |
| `Renderer::render(cells)` | Builds the quads, records one pass, presents. Returns the CPU and present times. |
| `Renderer::resize`, `size`, `cell_size`, `font_name`, `last_quads` | What the window and the measurements need. |
| `Offscreen::new_grid(cols, rows, background)`, `render`, `size` | A frame with no window, read back as pixels. |
| `write_png`, `read_png` | A picture on disk, and back. |
| `Atlas::build(size)`, `uv(ch, italic)` | The glyphs: upright, and slanted by 14 degrees. |

## Invariants

- One pipeline, one instance buffer, one atlas, two passes: backgrounds first, then
  glyphs, so a glyph's padding is not covered by a later cell's background.
- A background quad is drawn only when the cell's colour differs from the palette
  background, because the target is cleared to it.
- Row pitch on a readback is a multiple of 256 bytes.
- `tests/golden.rs` compares the 80x24 frame with `tests/golden/grid-80x24.png` byte for
  byte; `TRYBIT_UPDATE_GOLDEN=1` accepts a new one on purpose.
- Cells arrive with colours already resolved. The emulator builds one palette lookup
  table per cell fill for indexed colours and default foreground/background; the renderer
  does no colour resolution.
- The draw path reuses cell grids through `Emulator::fill_visible_cells` and
  `compose_with_cursor_into`; the allocating `compose` wrappers remain for tests and rare
  paths.

## Pitfalls

- `Limits::downlevel_defaults()` caps a texture side at 2048 px. Both the window and the
  offscreen path use `device_limits`, which takes the adapter's cap for that one field.
- The atlas is ASCII only: CJK draws blank until font fallback exists.
- Bold is a second draw one pixel over, italic is a shear, and every underline style is
  the same bar.
