Summary: the window shell of phase 6: the title bar that carries the tabs, drawn with egui over a terminal grid that keeps its own painter, and how a click on it reaches the mux.

# The window shell

Phase 6's goal is the application feel: a title bar with the tabs, a right sidebar, a
palette, a tab switcher and a settings slide-out. The criteria are in `docs/charter.md`
and the shape is the owner's brief in `docs/ui-brief.md`.

## The title bar

A band of 34 points at the top of the window, above the panes (`ui.tab_bar`, default on):

```
 ●●● [1:sh] [2:vim ×]        +
```

- The logo is the brand's own drawing, `docs/logo/trybit-dark.svg`, in one place: a
  chevron in `ui.chev`, then three dots in `ui.led1`, `ui.led2` and `ui.led3`. Its
  proportions are the drawing's, so the dots and the chevron keep their ratio at any size,
  and the whole logo stands 27 points high in the 34 point bar.
- A tab reads `N:title`, the pane's title, or `shell` when the pane has none. The active
  tab is a rounded fill in `ui.accent` with `ui.accent_contrast` text; the others are
  `ui.text_muted`, and `ui.text` on `ui.surface_2` while the pointer is over them.
- The cross on the active tab closes that tab and every pane in it, and turns `ui.danger`
  under the pointer. It is left out when the tab has no room for it, so a narrow window
  never shows half a button.
- `+` sits at the right end and opens a tab. It never moves, so it is always in the same
  place whatever the titles are.
- Every tab has the same width, as a browser's do: 180 points while they fit, then less as
  they multiply, down to 90. A label longer than its tab is cut at the tab's edge.
- Past 90 points each the strip scrolls instead. The wheel over the strip moves it, and a
  new active tab is brought into view; the wheel then keeps its own place, so a tab can be
  scrolled out of sight on purpose.
- The cross is left out when a tab is too narrow for a label and a button together.
- One line in `ui.border` under the band, so the bar reads as its own row.

The band is 34 points tall, so at scale 1 it takes 34 physical pixels: the grid below it
is `(height - 34) / cell_height` rows, and the whole window when the bar is off. The grid
is drawn 1:1 inside that band: the shader turns pixels into clip space against the band's
height, and the pass viewport puts the band below the bar. A whole window height would
squeeze every row by the bar's share. What is left below the last whole row takes the
terminal's background, so the window ends where the grid ends.

## Clicks

`src/ui/title_bar.rs` draws the bar with egui and answers one `Action`. A click on a tab
shows it, on the cross closes it, on `+` opens one, and on the blank part does nothing.
The pointer reaches egui through `egui_winit::State`, and what egui uses never reaches the
terminal, which is what a text field in the settings panel will need. Every press lands on
a rect the previous frame drew: `Bar` keeps those rects, so `tests/title_bar.rs` aims a
click at the same place the picture put it, feeds raw input to an egui context, and reads
the action. Hover comes from the same response that decides the colour, so a lit tab and a
clickable tab cannot disagree.

The sidebar toggle key and the other hotkeys come with the pieces that use them, so a key
in the file never does nothing.

## Why egui, and what it costs

The first bar was drawn as cells in the grid. It was cheap and testable, but it could not
hover and it read as terminal text. ADR 0008 records the change to egui 0.32: the release
that pairs with wgpu 25, drawn into the render pass the grid is already in, so there is one
surface, one frame and one submit. The terminal grid keeps our own painter and our own
atlas; egui never draws a character of the terminal.

The grid is placed below the bar with the render pass's viewport, not with an offset in the
shader, so the cell geometry does not change. The bar draws in the terminal's own family,
given to egui through `fontdb`, so the two layers show one face. The costs accepted: the
text is rasterised a second time into egui's atlas, and one extra pass over a 34 point band
per frame, measured in `progress.md`.

## Colours reach the picture unchanged

`tests/pixels.rs` draws one cell of a known colour and reads the pixel back. The surface
and the offscreen target are sRGB, so `Colour::rgba` hands the shader linear values; a
colour passed through as it is would show lighter than the theme says (`#1b1f26` showed
as `#5b626c`), which is what the first version of the bar did before the test existed.
