Summary: the window shell of phase 6: the title bar that carries the tabs, drawn in the cell grid, and how a click on it reaches the mux.

# The window shell

Phase 6's goal is the application feel: a title bar with the tabs, a right sidebar, a
palette, a tab switcher and a settings slide-out. The criteria are in `docs/charter.md`
and the shape is the owner's brief in `docs/ui-brief.md`.

## The title bar

One row at the top of the grid, above the panes (`ui.tab_bar`, default on):

```
 ●●● 1:sh 2:vim×  ...  +
```

- The three dots are the logo, in the `led1`, `led2` and `led3` tokens on `ui.surface`.
- A tab reads `N:title`, the pane's title, or `shell` when the pane has none. The
  active tab is `ui.accent_contrast` on `ui.accent`, bold; the others are `ui.text_muted`
  on `ui.surface`.
- The cross after the active tab closes that tab and every pane in it. It is drawn only
  when the whole label fits, so a narrow bar never shows a button on half a word.
- `+` sits in the last column and opens a tab. It never moves, so it is always in the
  same place whatever the titles are.
- A long title is cut at the room that is left; the row is always exactly as wide as the
  window.

## Clicks

`src/ui/title_bar.rs` builds one list of spans, and the same list both paints the row and
answers `hit(column)`. A click on a label shows that tab, on the cross closes it, on `+`
opens one, and on the blank part of the bar does nothing. The app turns the pointer
position into a column with the cell size, and only row 0 is the bar.

The sidebar toggle key and the other hotkeys come with the pieces that use them, so a key
in the file never does nothing.

## Why cells and not egui

The charter's module map names egui for panels. The bar is drawn in the cell grid
instead: it is one row of text, the renderer already draws text, clicks resolve to a
column without a widget tree, and the bar can then be tested and rendered to a picture
without a window. The cost is that hover, drag and reordering a tab by dragging need
more work than egui would need; they are not in phase 6. If a later panel needs real
interaction state (scrolling, text fields), that panel can still be egui on the same
surface.

## Colours reach the picture unchanged

`tests/pixels.rs` draws one cell of a known colour and reads the pixel back. The surface
and the offscreen target are sRGB, so `Colour::rgba` hands the shader linear values; a
colour passed through as it is would show lighter than the theme says (`#1b1f26` showed
as `#5b626c`), which is what the first version of the bar did before the test existed.
