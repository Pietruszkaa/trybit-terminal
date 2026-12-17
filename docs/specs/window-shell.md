Summary: the window shell of phase 6: the title bar that carries the tabs, drawn with egui over a terminal grid that keeps its own painter, and how a click on it reaches the mux.

# The window shell

Phase 6's goal is the application feel: a title bar with the tabs, a right sidebar, a
palette, a tab switcher and a settings slide-out. The criteria are in `docs/charter.md`
and the shape is the owner's brief in `docs/ui-brief.md`.

## The title bar

A band of 38 points at the top of the window, above the panes. The tab bar is always shown; `ui.logo` switches only the logo:

```
 ●●● [1:sh] [2:vim ×]        +
```

- The logo is the brand's own drawing, `logo/trybit-dark.svg`, in one place: a
  chevron in `ui.chev`, then three dots in `ui.led1`, `ui.led2` and `ui.led3`. Its
  proportions are the drawing's, so the dots and the chevron keep their ratio at any size,
  and the whole logo stands 27 points high in the 38 point bar. With `ui.logo = false`
  the logo is hidden and the tabs start at the bar's left padding.
- A tab reads `N:title`: the custom name, or the name of the profile the tab was opened
  with, or `user@host`. A pinned tab draws the Lucide `pin` icon between its number and
  its title. The active tab is a rounded fill in `ui.accent` with `ui.accent_contrast`
  text; the others are `ui.text_muted`, and `ui.text` on `ui.surface_2` while the pointer
  is over them.
- Tabs can be dragged to a new place in the strip. The dragged tab follows the pointer
  horizontally, from the logo or the window's left border up to the window buttons.
  When it moves far enough over another tab's slot, that tab moves out of the way and
  the dragged tab takes its place on release. A pinned tab reorders only among pinned
  tabs, and an unpinned tab only among unpinned tabs; a drag across that line stops at
  the edge of its own group.
- The cross on the active tab closes that tab and every pane in it, and turns `ui.danger`
  under the pointer. Its hit area is 26 points square and the red fill covers almost the
  whole area. It is left out when the tab has no room for it, so a narrow window never
  shows half a button. A pinned tab shows no cross at all, even when active or hovered.
- `+` follows the last tab and opens a tab. It keeps its own slot at the strip's right end,
  is a 33 point square and draws a larger `+` than the tab's cross.
- Every tab has the same width, as a browser's do: 180 points while they fit, then less as
  they multiply, down to 90. A label longer than its tab is cut at the tab's edge.
- Past 90 points each the strip scrolls instead. The wheel over the strip moves it, and a
  new active tab is brought into view; the wheel then keeps its own place, so a tab can be
  scrolled out of sight on purpose.
- The cross is left out when a tab is too narrow for a label and a button together.
- One line in `ui.border` under the band, so the bar reads as its own row.

The band is 38 points tall, so at scale 1 it takes 38 physical pixels: the grid below it
is `(height - 38) / cell_height` rows. The grid
is drawn 1:1 inside that band: the shader turns pixels into clip space against the band's
height, and the pass viewport puts the band below the bar. A whole window height would
squeeze every row by the bar's share, and a band that kept the status bar's height would
squeeze them by that share. What is left below the last whole row takes the terminal's
background, so the window ends where the grid ends.

The `margin` key keeps an empty border around the grid, in logical pixels. It is taken
off the width and the height before the rows and columns are counted, and the viewport
and the shader's own area are inset by it, so the cells stay square and whole pixels.

## Clicks

`src/ui/title_bar/` draws the bar with egui and answers one `Action`. A click on a tab
shows it, on the cross closes it, on `+` opens one, and on the blank part does nothing.
A right press on a tab opens its own menu (`src/ui/tab_menu.rs`): Rename tab opens a text
field prefilled with the custom name, or empty for the default name; Enter or Save sets
the custom name and an empty value returns to the default title; Pin tab or Unpin tab
moves the tab into or out of the pinned group at the front; Duplicate tab copies the tab
and its split layout with fresh sessions and selects the copy. A pinned tab shows no
close cross and stays open when Close tab in the palette or Close current terminal asks
to close it; a split in a pinned tab can still lose a pane. Escape or Cancel closes the
rename field or menu.
The pointer reaches egui through `egui_winit::State`, and what egui uses never reaches the
terminal, which is what a text field in the settings panel will need. Every press lands on
a rect the previous frame drew: `Bar` keeps those rects, so `tests/title_bar/` aims a
click at the same place the picture put it, feeds raw input to an egui context, and reads
the action. Hover comes from the same response that decides the colour, so a lit tab and a
clickable tab cannot disagree.

The keyboard is the terminal's. `Shell::on_event` hands a key event to egui only while a
text field of the shell has the focus (`Shell::typing`), so every other key reaches the
program, Tab included. The reason is egui-winit's: it consumes Tab always, because Tab
moves egui's own focus to its first button, and from then on every key is consumed
because a widget holds the focus; in a terminal that is a frozen window. The shell is
driven by the pointer, except the popups whose fields take the keys while they are open:
the profile and snippet popups, and the command palette. `App::on_key` asks the same
question, so a typed key never reaches both. The window sends key events to `App::on_key`
even when egui consumed them, so Escape closes the profile and snippet popups too; typed
keys stop at `Shell::typing()` and never reach the terminal.

The window's chords are the file's: `[keys]` names one chord per action (the new tab, the
close, the two splits, the four focus moves, copy, paste, the sidebar toggle, this
panel and the command palette), each `Ctrl+Shift+letter` by default except the focus
moves, which use `Ctrl+Shift+Alt` and an arrow so no desktop, window manager or editor
takes them first. The panel's Keys group catches a new one for any of them. A chord no
action holds goes to the program, so no key does nothing by accident.

## The command palette

`Ctrl+Shift+P` opens the command palette (`src/ui/palette.rs`) near the top of the window.
The panel is 640 points wide, with a search field and one row per window action, with the
chord that also runs it at the right. The rows are the window's own actions (the Keys group's rows, the palette itself
aside), the four split sides, copy current path and export to file, the tabs (next,
previous, go to a tab, close the active tab), the focus and the split's size, the
scrollback's three moves, the profiles (open, edit, delete, new), the snippets (run one,
new) and the eight themes. The two split keys appear as the right and down rows, with
their chords; the left and up sides have no chord and run from the palette, as the
terminal's menu offers all four.

Typing narrows the list: a row stays while the query, in any case, is in its words or in
its chord. The first row that matches is selected, the up and down arrows move the
selection, and Enter or a press on a row runs it and closes the palette. Escape, a press
outside the palette or the chord again closes it with nothing run. While the palette is
out it holds the keyboard, as a popup does: `Shell::typing` is true, so the typed keys
reach the search field and not the program. The keys the palette reads (arrows, Enter,
Escape) are taken before the search field sees them, so the field neither moves its own
cursor nor takes a line break.

## The tab switcher

`Ctrl+Tab` walks the tabs forward and `Ctrl+Shift+Tab` walks them back, and while Ctrl is
held the switcher (`src/ui/switcher.rs`) lists every tab over the window with the active
one lit in `ui.accent`, as a browser or a desktop switcher does. Each press moves the
lit row and switches the tab at once, so letting Ctrl go keeps the tab that is lit. A
press on a row picks that tab and closes the list; the list also goes away when any
other key is pressed or the window loses the focus. A window with fewer than two tabs
shows no list. The list is drawn with the shell's own family and the theme's tokens.

## The sidebar

One slim rail at the right edge, under the title bar and above the status bar
(`src/ui/sidebar.rs`). The rail is 56 points across, and one tile per profile sits in
it, 38 points square. There is one mode: names slide out of the rail on hover. The old
folded, dynamic and unfolded modes, the `ui.sidebar_width` key and the unfold drag grip
are gone; `ui.sidebar = false` hides the rail and `Ctrl+Shift+B` toggles the same switch.
Settings has no sidebar switch. While the rail is hidden, a `Settings` button sits in
the title bar left of the window buttons, so the panel stays reachable.

- A profile is a tile with an icon and a background colour. The config names both beside
the command; the icon is a Lucide name (`terminal`, `server`, `globe`, `folder`, `cloud`,
`database`, `lock`, `key`, `git-branch`, `home`, `package`, `settings`, `scissors`, `cpu`,
`memory`, `disk`, `monitor`, `laptop`, `wifi`, `shield`, `rocket`, `mail`), and a name the set does not know
draws the fallback, the host. An absent colour takes `ui.surface_2`, and the first tile,
"Local", takes `ui.accent`. The icon's ink is dark on a light tile and light on a dark
one, so any colour a profile names stays readable.
- The pointer is read near the rail, not over a tile: the rail and a band 16 points
  beside it, plus the names themselves while they are out, so a hand that moves onto a name
  keeps it there. That lets the names respond as the hand moves down the rail instead of
  flicking on and off as it crosses the tiles. A hovered profile tile grows from 38 to 44
  points and pushes its profile neighbours away by up to 5 points, so the hovered tile is
  clear without an accent rim.
- A name slides out of the rail on hover, and the names above and below it with it,
  smaller the further they sit from the pointer. The size and the opacity follow a
  Gaussian falloff over 160 points, eased each frame with `1 - exp(-dt * 14)`, so several
  names stay readable and the column grows and shrinks around the pointer. A name grows
  from 78 to 100 percent of its size as it fades in, so it slides out rather than
  appearing. Only profile names slide out; the tiles for `+`, snippets and settings keep
  their icons without a popup name.
- The floating names draw over the grid on a layer of their own, above the rail and the
  grid and below every popup. Only the rail is part of the frame, so `layout::grid_for`
  takes the footprint as its `right` argument and `App::fit_grid` keeps the panes in step
  when the rail is shown or hidden. A shown rail takes 56 points from the grid; a hidden
  one takes none.
- The column's fill is `ui.surface`, with one line in `ui.border` on its inside edge, so
  the column and the grid read as two parts of one window. A name is a pill in
  `ui.surface_2` with a `ui.border` edge and its word in `ui.text`.
- A press on a tile starts a tab: "Local" in the configured shell, a profile in the
  profile's command.
- Under the profiles stands a `+` tile, and at the foot of the rail two more: the
  snippets and the settings. They use the same icon hover tint and draw no popup name.

## Profiles: making, changing, removing

A profile is an entry in `[profiles]`, and the rail is its list, so the rail can change it.

- The `+` under the profiles opens a popup (`src/ui/profile_form/mod.rs`) in the middle of
  the window. New profiles are **SSH** hosts; the form has no Command choice. Editing an
  older command profile shows its command with `Convert to snippet`, which turns it into
  a global snippet and removes the profile. The SSH form asks for the host, the user, the
  port and any hops (`user@host`, comma separated); it starts the system `ssh`, so
  `~/.ssh/config` and the agent keep working. A button reads the hosts out of
  `~/.ssh/config` through `ssh -G`, fills the form from one of them, and `Import all`
  creates every host as a profile. The popup is 540 points wide
  and uses the taller scroll area so fewer fields need scrolling. The `×` button at the
  top right and Escape close the popup and discard its edits.
- The icon is one of a curated list of the Lucide set (`src/ui/icons.rs`), drawn in a
  grid and shown on the tile; every name in the list is the file's `icon` value. The
  chosen icon is drawn above the list, at the top of the popup, and the list folds under
  it, so the picture stays in view while the list scrolls.
- The colour is a circular picker: a hue and saturation wheel with a marker on the
  current colour, and a brightness slider under it. A press or drag in the wheel sets
  hue by the angle and saturation by the distance from the middle. There is no hex
  field: the file keeps `#rrggbb`, and the picker writes it.
- Theme, font family and font size are dropdown lists at the bottom of the popup, not text
  fields. Each starts with `Use global`, which leaves the profile without an override and
  inherits the global setting.
- The identity file is chosen, never typed: a press opens the files of `~/.ssh` (or of
  home, when that directory is absent), a folder opens, a file is taken, and `Clear`
  leaves the field empty so `ssh` uses its own keys.
- The list `Import from ~/.ssh/config` opens folds away on a second press.
- `Create` is off until a name and something to start are there, and the popup says which
  one is missing.
- A right press on a profile's tile opens a small menu (`src/ui/profile_menu.rs`) with
  `Edit profile` and `Delete profile`. Edit opens the same popup with the profile's own
  values and `Save`; Delete takes the entry out of the config and the tile out of the
  rail.
- Every change writes the config file, so the file and the window always agree. The
  write is a full file in the shape `assets/config.toml` has (`Config::to_toml`), which
  means comments written by hand do not survive a change from the panel; the values do.

## Settings and snippets

The settings tile at the foot of the rail opens a panel beside the profiles
(`src/ui/settings.rs`). It comes in from beyond the window's right edge, over the rail and
the profile names, and slides back out when it closes. It takes the full height between
the tab bar and the window's floor. Its groups are a column on the left, and one group is
shown at a time on the right:

- **Look**: the theme with a swatch of its lead colour, the font family, the bold family
  (or the font's own bold cut), the font size, the weight of normal text and the weight of
  bold text;
- **Terminal**: the scrollback, the cursor shape, cursor blinking, the modifier needed to open links, and the directory "Export to file" writes to (chosen with `Choose…` in the system directory dialog, or cleared back to beside the program);
- **User interface**: the empty border around the grid, the logo switch, the `Show
  again` walkthrough button, the Language selector (English today), the status bar
  switch, whether a profile tab closes at the end, and the Restore tabs and sessions
  switch;
- **Status bar**: the style (percents or bars), the five switches of the band and the
  mounts it measures;
- **Keys**: one row per action, with the chord that runs it;
- **Snippets**: every snippet, with the popup behind `Edit` and `+ New snippet`
  (`docs/specs/snippets-and-keys.md`).

The empty Vault placeholder is gone because the system keyring holds profile passwords.
`Export to file` writes the focused pane's visible screen to the configured directory
and shows a small popup at the bottom center for four seconds with the saved path or the
error.

The tab bar is always shown. Its logo has the `ui.logo` switch in the User interface
group, and turning it off moves the tabs left into the logo's place.

Most controls are a choice, a switch or the name of an installed font. A numeric setting
(font size, weights, scrollback, margin) has a slider with a back and forward arrow
button and a field that takes a typed value; every one commits the same clamped number.
The disk mounts are typed as one line; a typed value is a draft while the field has the
keys, and it is put into the config when the field loses them, so the file is not
rewritten on every letter. A mount that is not a path from the root is not taken, and
the field goes back to the config's own value. A change is put into the config, applied
at once (a theme recolours the grid, a font rebuilds the atlas, a sidebar switch or the
margin moves the grid), and written to the file.

The shell pushes one set of egui visuals from the theme tokens each frame
(`src/ui/style.rs`), so buttons, fields, sliders, check boxes and scroll bars across the
settings panel, popups and palettes share rounded corners and the theme's surface,
border, accent and text colours. The palette, snippet palette and snippet list draw
their rows through the same helper.

## First-run walkthrough and startup

When `ui.onboarding` is true, a walkthrough appears over the window on start
(`src/ui/onboarding.rs`): pages for profiles, tabs and panes, snippets, settings and
themes, and the terminal. Each page gives more than one sentence, lists the keys that
work there, and points at the part of the window it describes with an accent frame and a
line from the card. Back, Skip and Next or Finish move through it. Skip, Finish or Escape
closes it and writes `ui.onboarding = false`, so it appears once. A newly written
first-run config sets the key true; a file that lacks the key defaults to false, so
existing configs do not show the walkthrough after an upgrade. A file with the key false
never opens it on start; `Show again` in the User interface group closes the settings
panel and opens it at once. There is no switch for it in Settings.

Startup draws the window with the tab bar, rail, status band and terminal grid first.
The list of installed font families for the settings panel's font chooser is collected
after the first frame (`Shell::load_families`), not while the shell is built, so the
first frame does not wait for the font database walk.

The panel is 740 points wide, with a 180 point column of groups: wide enough that the
longest theme label and the longest family name stay inside its edge. Its background and
its contents have one origin, the area's own, and the area is free to sit beyond the
window's right edge while it slides, so the two come in together rather than one before
the other. A press outside the panel, anywhere in the window, puts it away, and so does
Escape. A press on the settings tile puts it away as well. A press on a surface of the
shell, meaning the panel, a menu or the popup, stays with that surface: egui holds the pointer
over the whole area, so no press on it reaches the grid under it.

The theme list is the eight project themes: `dark`, `dark-red`, `dark-green`,
`dark-blue` and the same four light. The list shows those lowercase IDs, so each row
matches the `theme` value in the file. Each theme takes its chevron and its three dots
from `assets/themes/logo.toml`, the brand's own table. The six with a lead also take
their accent from the chevron; `dark` and `light` have no lead, so their accent is one of
the look's muted shades.

The status bar is switched off as a whole by `ui.status_bar`; it is not reserved and not
drawn, so it gives its points back to the grid. The tab bar is always shown.

The snippets tile above the settings tile opens the snippet list
(`src/ui/snippet_list.rs`), which sits beside the rail and grows up and left from the
tile: the snippets of the active profile's tab first, then the ones that belong to no
profile, then `+ New snippet`. A press types a snippet into the focused pane, and a
`Ctrl` press also presses Enter. A right press opens the snippet popup on it, where it can
be changed or removed (`src/ui/snippet_form.rs`); the same popup makes a new one. The
popup's `×` button at the top right, Escape and Cancel close it without saving. A
snippet pinned to a profile that is gone keeps its pin and shows `(gone)` in the
Snippets group.

The sidebar runs to the window's floor: the status bar fills the room to its left, so the
band does not cross under the rail. A press on a profile shows the last tab that profile
opened, or opens one when it has none; a Shift press always opens another tab. The rail
has no tile for this machine: the tab bar's "+" is that. A snippet key is shared only by
snippets pinned to separate profiles; the focused tab's profile chooses which one runs.
The `Snippet group` chord (`Ctrl+Shift+Space` by default) opens a palette-like list of
the snippets that run in the active profile, with a search field and Enter or a press to
run the chosen one.

## Links and the cursor

The terminal reads OSC 8 hyperlinks from the cell and plain `http://` or `https://` URLs
from the visible row under the pointer. When the pointer is over a link the cursor
becomes a hand. A click opens the link with `xdg-open` when the configured link key is
held; with `ui.link_key = ""` a plain click opens it. `cursor_style` picks block, bar or
underline, and `cursor_blink` keeps the cursor visible or blinks it; input resets the
blink to the visible phase.

## Selecting, copying and pasting

A press on the grid starts a selection at that cell, a drag moves its other end under the
pointer, and the release leaves it in place. A left press on a pane first gives that pane
the focus, so a press in another pane never selects in the old one. The selected cells take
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
Split  ▸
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
- Split opens a submenu of four sides: Right, Left, Up and Down. The focused pane is
  split in two halves with a divider between them, and the new pane goes on that side of
  the old one and takes the focus. Right and Left sit side by side; Up and Down stack.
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
text is rasterised a second time into egui's atlas, and one extra pass over a 38 point band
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
[cpu] 16%  [memory] 30%  [disk] / 85%      [down] 661 B/s  [up] 759 B/s
```

- The numbers are the machine's own, read at most once a second: processor load from the
  change in `/proc/stat`, memory use as a percentage from `/proc/meminfo`, one entry per
  mount named by `[status] disk_mounts` (default `["/"]`) measured with `statvfs`, and
  network speed from the change in `/proc/net/dev` over every interface but the loopback.
  The band does not look for disks by itself: two paths on one filesystem would show the
  same number twice, and only the owner knows which disks are worth a row.
- Every number has a switch in `[status]` (`cpu`, `memory`, `disk`, `network`, `progress`),
  and `ui.status_bar` takes the whole band away. With the band off the terminal gets those
  22 points back.
- `[status] style = "bars"` draws a 58 by 6 point track in place of a share's number, and
  fills it with `ui.accent` by the share. The track is `ui.surface_2` mixed with
  `ui.text_muted`, so it stands clear of the band's `ui.surface` instead of merging with
  it. A mount's name rides beside its bar.
- The progress line: a 2 point line along the band's bottom edge while the focused pane's
  program reports `OSC 9;4`. A share is `ui.accent` for its width, a failure is
  `ui.danger`, and a busy report with no share is a short `ui.text_muted` mark. Nothing
  guesses at progress from the text on the screen.
- A view that is not on the newest line says so at the band's right end, as `12 back` in
  `ui.accent` with an up arrow, so a screen with no cursor in view is not mistaken for a
  program that stopped. The word counts the rows above the newest line.
- `Shift+PageUp` and `Shift+PageDown` move the view a page, one line short of the screen,
  and `Shift+End` puts it back. One notch of the wheel is three lines. A key, a paste or a
  snippet puts the view back on the newest line, because each of them is input.
- A tab is named by where it goes, never by the program's escape-sequence title: a tab
  opened with a profile carries the profile's name, and every other one reads
  `user@host`, the name of the login and of the machine. A split does not rename the tab.
- A pane an SSH profile opened does not vanish when its session ends. A connection that
  was lost keeps the pane, writes `[connection lost: press a key to connect again]` into
  it, and starts the profile again on the next key or press in that pane. When `ssh`
  refused the host key, the pane writes `[host key refused: the host key changed; press
  a key to connect again]` instead. A session that ended by itself (`exit`) closes the tab
  while `ui.close_profile_tabs` is true, and waits for a key like a lost connection when it
  is false.
- The command palette ranks its rows by match score: word starts and adjacent letters
  score higher, so two letters of a profile's name put `Open profile: <name>` on top and
  Enter opens it. The focused tab's profile overrides the window's theme and font until a
  tab without an override gains the focus. A profile form entry for a password is masked,
  saved in the system keyring and referenced by entry name only.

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
  together with no threshold. The always-shown bar is 38 points high.
- **The three buttons** at the right end, each 34 points wide and full height: minimize,
  maximize (the same press again gives the screen back) and close. The close one turns
  `ui.danger` under the pointer. They are drawn with the interface icons.
- **The tabs**, one width for all, shrinking to 90 points and then scrolling under the
  wheel. A tab stands on the bar's floor and is rounded at its two upper corners only. Its
  cross shows on the tab under the pointer and on the active tab, centered in the tab's
  right corner; a pinned tab instead shows the Lucide `pin` icon before its title and no
  cross, and a tab without a cross keeps its whole width for its name. The cross owns its
  corner: the tab's own press area stops before it, so one press on the cross closes the
  tab, whatever tab it is on.
- **A close holds the width.** The tabs close ranks at once, so the next tab comes under
  the hand, but every tab keeps its width for 600 ms. A hand closing several therefore
  finds the same cross where it left it, and the width takes the free room when it stops.
- **The new-tab button** sits beside the last tab, as a browser's does, and keeps a slot of
  its own at the strip's right end, so no tab can run under it. It is a 33 point square
  standing on the bar's floor with the same upper corners, so it reads as the next tab. Its
  `+` is larger than the tab's cross.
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
