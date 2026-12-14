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
squeeze every row by the bar's share, and a band that kept the status bar's height would
squeeze them by that share. What is left below the last whole row takes the terminal's
background, so the window ends where the grid ends.

The `margin` key keeps an empty border around the grid, in logical pixels. It is taken
off the width and the height before the rows and columns are counted, and the viewport
and the shader's own area are inset by it, so the cells stay square and whole pixels.

## Clicks

`src/ui/title_bar.rs` draws the bar with egui and answers one `Action`. A click on a tab
shows it, on the cross closes it, on `+` opens one, and on the blank part does nothing.
The pointer reaches egui through `egui_winit::State`, and what egui uses never reaches the
terminal, which is what a text field in the settings panel will need. Every press lands on
a rect the previous frame drew: `Bar` keeps those rects, so `tests/title_bar.rs` aims a
click at the same place the picture put it, feeds raw input to an egui context, and reads
the action. Hover comes from the same response that decides the colour, so a lit tab and a
clickable tab cannot disagree.

The keyboard is the terminal's. `Shell::on_event` never hands a key event to egui, so
every key reaches the program, Tab included. The reason is egui-winit's: it consumes Tab
always, because Tab moves egui's own focus to its first button, and from then on every key
is consumed because a widget holds the focus; in a terminal that is a frozen window. The
shell is driven by the pointer. A text field in the settings panel is the change that
hands keys over again, and this is written down here so it is a decision and not a bug.

The sidebar toggle key and the other hotkeys come with the pieces that use them, so a key
in the file never does nothing.

## Selecting, copying and pasting

A press on the grid starts a selection at that cell, a drag moves its other end under the
pointer, and the release leaves it in place. The selected cells take
`terminal.selection` behind their text at `SELECTION_ALPHA`, so a selection is the theme's
colour and not a second palette. A press on a bar or on the menu starts no selection.

`Ctrl+Shift+C` copies the selection, and `Ctrl+Shift+V` pastes the clipboard into the
focused program. These are the two keys every terminal uses, and they are the only ones
that touch the clipboard from the keyboard. The clipboard is `arboard` (MIT or
Apache-2.0): the Wayland data-control protocol first, X11 as the fallback. A clipboard
that cannot be opened is a line in the log, not a stopped window.

## The terminal's menu

A right press on the grid opens the terminal's own menu, at the pointer:

```
Copy
Paste
──────
Copy current path
Export to file
──────
New terminal
New terminal with profile  ▸
──────
Close current terminal
```

- Copy is the selection; with nothing selected the row is grey and does nothing.
- Paste writes the clipboard to the focused program, with the bracketed-paste markers
  when the program asked for them.
- Copy current path puts the directory the child works in on the clipboard, read from
  `/proc/<pid>/cwd`.
- Export to file writes the visible screen to `trybit-<unix seconds>.txt`. The file goes
  to the config's `export_dir`; with that unset it goes beside the program. The path is
  written to the log.
- A selection holds only lines with text: blank lines above and below it are not part of
  it, and the space right of the last character is not copied. A press in the empty
  screen below the last line starts no selection.
- New terminal opens a tab in the configured shell; New terminal with profile lists the
  `[profiles]` of the config and starts the one chosen, and is grey when the file names
  none.
- Close current terminal closes the focused pane, and the window with the last pane.
- A left press outside the menu, or Escape, closes it. Escape reaches the program when no
  menu is open.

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

## The status bar

A band of 22 points at the bottom (`ui.status_bar`, default on), drawn in the same egui
frame as the title bar. Each number carries an icon from the Lucide set (ADR 0009), drawn
as strokes rather than a font:

```
[cpu] 16%  [memory] 4.9 GB / 16.6 GB  [disk] / 85%      [down] 661 B/s  [up] 759 B/s
```

- The numbers are the machine's own, read at most once a second: processor load from the
  change in `/proc/stat`, memory as used and total from `/proc/meminfo`, one entry per
  mount named by `[status] disk_mounts` (default `["/"]`) measured with `statvfs`, and
  network speed from the change in `/proc/net/dev` over every interface but the loopback.
  The band does not look for disks by itself: two paths on one filesystem would show the
  same number twice, and only the owner knows which disks are worth a row.
- Every number has a switch in `[status]` (`cpu`, `memory`, `disk`, `network`, `progress`),
  and `ui.status_bar` takes the whole band away. With the band off the terminal gets those
  22 points back.
- The progress line: a 2 point line along the band's bottom edge while the focused pane's
  program reports `OSC 9;4`. A share is `ui.accent` for its width, a failure is
  `ui.danger`, and a busy report with no share is a short `ui.text_muted` mark. Nothing
  guesses at progress from the text on the screen.
- The tab of a pane that has set no title of its own reads `user@host`, the name of the
  login and of the machine, so a tab says where the session is.

## The face

The window brings its own: `assets/fonts/LiterationMonoNerdFontMono-Regular.ttf`, the
Liberation Mono outlines with the Nerd Fonts patches, under the SIL Open Font Licence in
`LICENSES/liberation-mono-nerd-font.txt`. `font_family` names it by default
(`LiterationMono Nerd Font Mono`), and `font_size` is 14 pixels. The face is loaded into the
same font database as the system's faces, so the grid and the shell ask one place for a
glyph, and a character the bundled face does not have still comes from the system.

The cell is the face's own line box: its ascent and its descent and the gap it asks
between lines, rounded up. A made-up multiplier spaces the lines further apart than the
face was drawn for, and the text then looks like another face. The cell is as wide as the
face's advance for `M`, rounded up, so the columns never overlap. Glyphs are rasterised at
the set size with the outline's own curves and no hinting, which gives the same letter
height as a program that draws the same file through the system's font engine.

When the config names the bundle, the bytes in the binary are the ones drawn, found by
their source and not by their name: a machine may keep another cut of the same family on
its disk (an italic, a bold) and the database may hand that one over instead.

An empty `font_family` means this bundle, not "whatever the desktop calls monospace". The
generic family is answered from a set of faces that has no order, so asking it drew a
different face on different runs of the same program, and the golden image could not stay
the same. The same rule sets the order a glyph falls back in: monospaced faces first, then
by family name.

The bar's words are not the terminal's: the title bar and the status bar use the desktop's
own UI face (the system's sans family), so the window reads like the rest of the desktop,
while every cell of the grid stays in the terminal's monospace face. A machine with no sans
family falls back to the terminal's face. When the family `font_family` names is not
installed, the log says so once, with the face that was drawn instead.

## The title bar

The window has no desktop frame (`with_decorations(false)`), so the bar is the frame, and it
carries what a frame carries:

- **The handle.** A press anywhere on the bar that is not on a tab or a button asks the
  desktop to move the window (`Window::drag_window`), so the hand and the window move
  together with no threshold. The bar is 38 points high, in `ui.tab_bar`'s band.
- **The three buttons** at the right end, each 34 points wide and full height: minimize,
  maximize (the same press again gives the screen back) and close. The close one turns
  `ui.danger` under the pointer. They are drawn with the interface icons.
- **The tabs**, one width for all, shrinking to 90 points and then scrolling under the
  wheel. A tab stands on the bar's floor and is rounded at its two upper corners only. Its
  cross shows on the tab under the pointer and on the active tab, centered in the tab's
  right corner; a tab without a cross keeps its whole width for its name. The cross owns
  its corner: the tab's own press area stops before it, so one press on the cross closes
  the tab, whatever tab it is on.
- **A close holds the width.** The tabs close ranks at once, so the next tab comes under
  the hand, but every tab keeps its width for 600 ms. A hand closing several therefore
  finds the same cross where it left it, and the width takes the free room when it stops.
- **The new-tab button** sits beside the last tab, as a browser's does, and keeps a slot of
  its own at the strip's right end, so no tab can run under it. It is a small tab of its
  own: 26 points wide, standing on the bar's floor with the same upper corners, so it reads
  as the next tab. Its `+` is drawn large enough to fill it.
- **The menu.** A right press on the bar that is not on a tab or a button asks the desktop
  for its own window menu (`Window::show_window_menu`), which on Wayland is the desk's
  menu with its own actions, its own resize options and its own look. A desktop without a
  window menu gets the bar's own: New tab, Minimize, Maximize, Close, closed by a press
  outside it or Escape. Both menus are as wide as their widest word plus their padding,
  never wider.
- **The edges and corners** resize the window: a 6 point strip along each edge, twice as
  many pixels on a dense display so it looks the same size, with the corner winning where
  two strips meet. The room of the three window buttons is left out, so a press on the far
  edge of the close button still closes the window. The pointer over a strip gets the
  matching resize arrow, and a press there asks the desktop to resize from that edge
  (`Window::drag_resize_window`). The
  strips belong to the window, not to a band, so they work with the status bar switched
  off.
- **The menu** opens on a right press on the bar itself (not on a tab or a button): New tab,
  Minimize, Maximize, Close. A left press outside it, or Escape, closes it.
- **An idle window draws nothing.** egui asks for a repaint when it is told about a
  redraw, so the shell hears the input and not the frames. Before that rule the window drew
  at the display's rate for as long as it was open, and every one of those frames was time
  a resize waited for.
- **Frames are paced by the desk.** Every frame calls `Window::pre_present_notify` before it
  is handed over, which on Wayland asks for a frame callback and lets winit pace the next
  redraw to it: one frame per refresh, drawn at the newest size, instead of a frame for
  every size the pointer passed through. The present mode is pinned to `Fifo` rather than
  `AutoVsync`, which prefers `FifoRelaxed` where the desk offers it: a mode that presents
  faster than the desk shows is a queue of sizes waiting to be played back.
- **A resize always draws.** Every size the window takes is drawn at once, even when the
  cell grid did not change: the bands are laid out to the window's own size, so a frame
  that is skipped leaves the window behind the pointer.
