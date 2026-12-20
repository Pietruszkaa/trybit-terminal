Summary: the phase 5 feature: one TOML config file and one tokens file per theme, what each key does, how a change reaches the window without a restart, and what a broken file does.

# Config and theme

Phase 5's goal is the opinionated look, escapable in one step. The criteria are in
`docs/charter.md`: the committed default file reproduces the window, the first-run swap
to `light` is one action, a theme change needs no restart, no hex outside the
tokens file, and every default is overridable.

## Files

| File | Who writes it | What it holds |
|---|---|---|
| `~/.config/trybit/terminal/config.toml` | the app, on first run | every setting, with every default written out |
| `~/.config/trybit/terminal/session.toml` | the app, on exit | open tabs, splits, names, pins, profiles, working directories and scrollback |
| `assets/config.toml` | us | the same file, committed; the text the app writes |
| `assets/themes/trybit-dark.toml`, `assets/themes/trybit-light.toml` | us | the two base looks, embedded in the binary; not selectable names |
| `assets/themes/logo.toml` | us | the brand's logo colours for each theme, from `logo/trybit-theme.css` |
| `~/.config/trybit/terminal/<name>.toml` | the user | an optional third theme; `theme = "<name>.toml"` |

`TRYBIT_TERMINAL_CONFIG` names another config file. The measurement scripts use it to
keep their runs out of the real one.

## The config keys

```toml
theme = "dark"            # a theme name, or a theme file beside the config
language = "en"           # interface language; English is the only one today
font_family = "LiterationMono Nerd Font Mono"
font_size = 14.0          # 6 to 48
font_weight = 400         # 100 to 900, as Tabby's font weight
font_bold_family = ""     # empty: the normal family
font_bold_weight = 700    # 100 to 900
cursor_style = "block"    # block, bar or underline
cursor_blink = true       # false keeps the cursor steady
margin = 0                # 0 to 64 px of empty border around the grid
export_dir = ""           # where Export to file writes; empty: beside the program
scrollback = 3500         # 0 to 50,000
[ui]
logo = true                # false hides the logo and moves the tabs left
tab_numbers = true         # false drops the `2:` prefix from tab labels
status_bar = true         # the off switch for the band at the bottom
close_profile_tabs = true # close a profile tab when its session ends by itself
restore_session = true    # false saves nothing and starts a fresh window
link_key = ""             # empty opens on a plain click; else Ctrl, Shift, Alt or a combo
recent_profiles = []      # names opened most recently, newest first
sidebar = true             # false hides the slim rail
sidebar_side = "right"     # "right" or "left": the edge the rail sits on
onboarding = true          # false never shows the walkthrough; a missing key is false
[keys]                    # one chord per action; an action named here takes its chord
new_tab = "Ctrl+Shift+T"
sidebar = "Ctrl+Shift+B"   # a missing action keeps its default chord
focus_left = "Ctrl+Shift+Alt+Left"
palette = "Ctrl+Shift+P"
snippet_group = "Ctrl+Shift+Space"
[status]
style = "percent"         # or "bars": a small bar instead of a percentage
[profiles]                # optional: a name and the command it starts
work = "fish -l"

[profiles.box]            # or a table, with the tile, look and an SSH host
icon = "server"
colour = "#2f6f4f"
theme = "light"           # optional: applies while this profile's tab is focused
font_family = "DejaVu Sans Mono" # optional; empty or absent inherits
font_size = 16            # optional, 6 to 48
font_weight = 500         # optional, 100 to 900
# font_bold_family and font_bold_weight are optional too
[profiles.box.ssh]
host = "box.example.org"
user = "lester"
port = 22
hops = ["gate"]          # a host, or the name of another SSH profile
key = "~/.ssh/id_ed25519" # optional: passed to ssh with -i
password = "box"          # optional: name of a system keyring entry, never the password
```

Saved commands have a table of their own. A snippet's `profiles` is the list of profiles it
belongs to, and a name no profile has is a past host: the snippet shows `(gone)` beside it
in the settings panel's Snippets group until a profile with that name exists again. Two
snippets may share a `key` when both are pinned to profiles and share no pin; a global
snippet (no pins) conflicts with every other snippet on the same key:

```toml
[snippets]
status = "git status"       # the short form: text alone
[snippets.logs]
text = "journalctl -u box"  # a snippet must type something
profiles = ["box"]          # optional, and more than one is allowed
key = "Ctrl+L"              # optional
```

An SSH profile starts the system `ssh` with `-o StrictHostKeyChecking=ask`, `-p`, `-J`
and `user@host` as needed, so its keys, agent and `~/.ssh/config` are the machine's own
and a changed host key is refused. A profile table carries either `command` or `ssh`,
never both; the popup writes them that way and the file is read back with the same rule.
`password` names a keyring entry, not a secret; the profile popup stores the value in the
system keyring and writes only the entry name here. A profile's `theme` and font fields
override the global look while its tab has the keyboard (see `docs/specs/profiles-and-ssh.md`).

`export_dir` is a path from the root, or a path that starts with `~`, and the app makes
the directory when it is not there. Empty means the program's own directory, the same
as before the key existed. The settings panel chooses the directory with the desktop's
directory dialog (`zenity`, or `kdialog` when zenity is absent).

`cursor_style` picks the cursor shape, and `cursor_blink` switches blinking off when
false. `ui.link_key` is the modifier a click must hold to open a link; empty opens on a
plain click, and the other values are `Ctrl`, `Shift`, `Alt`, `Ctrl+Shift`, `Ctrl+Alt`,
`Shift+Alt` and `Ctrl+Shift+Alt`. `ui.recent_profiles` is written by the app when a
profile opens and ranks those profiles first in the command palette. Old command
profiles in `[profiles]` still load and start; the profile form offers to turn one into a
snippet and no longer offers a Command type.

`ui.tab_numbers` shows or hides the number before each tab title; the Window group has
a switch for it. `ui.sidebar` shows or hides the slim rail; `Ctrl+Shift+B` toggles the same switch
at runtime, and a `Settings` button appears in the title bar while the rail is hidden,
so Settings stays available when the rail is off. `ui.sidebar_side` picks the edge the
rail sits on: `"right"` (the default, and what a missing key means) or `"left"`. Any
other value is refused at load with an error that names the key. A change of the side
in the file moves the rail and the settings slide-out on the next frame, with no
restart. The old `sidebar = "folded"|"dynamic"|
"unfolded"` mode words and `sidebar_width` key are still read and then written back as
the single switch. The old `[keys] sidebar_mode` chord name is read as `[keys] sidebar`.
The Settings panel has no sidebar switch. `ui.onboarding` records the first-run
walkthrough: the newly written default file sets it true, and the close button (`×`) or
`Finish` on the last step of the first-run walkthrough writes false so it shows once. A file that lacks the key defaults to false, so an
existing config never sees the walkthrough after an upgrade. The Window group has an
`Open walkthrough` button that opens the walkthrough at once without changing the key.
The shared snackbar reports profile and snippet saves and deletes, the count after an
SSH config import, and a config or keyring write failure as an error; settings changes
apply at once and save quietly, so they show no `Settings saved` message.
The scrollback limit is 0 to 50,000 lines; a larger value is refused at load.
`language` is checked against the supported list; English (`"en"`) is the only code
until translations arrive.

`ui.restore_session` saves the open window in `session.toml` beside the config file when
the app exits, and restores it on the next start. It puts back tabs, splits, the active
tab, custom names, pinned tabs, pane profile names, plain-shell working directories and
scrollback text. With `restore_session = false` nothing is read or written, and the old
session file is removed. `session.toml` is a separate file from the config, so editing
config keys does not rewrite it.

Every key is optional in the file; a missing key takes the default, and the default file
writes all of them, so the file and the running window cannot disagree. `[profiles]` is
the one table with no default: it is empty unless the file names a command, and each
entry is a name and a program with its arguments, split on spaces and started with no
shell in between. The terminal's menu offers them under "New terminal with profile".

The "one action" of the first-run swap is the `theme` line: change its one value to
`light` and the whole window follows. It can also be changed in the settings panel, and
the config key stays the one place a choice is stored.

Eight themes come from the two TryBit looks: `dark`, `dark-red`, `dark-green`,
`dark-blue` and `light`, `light-red`, `light-green`, `light-blue`. The two base files are
not names of their own: `Theme::builtin` reads one of them, then takes `chev`, `led1` to
`led3` from `assets/themes/logo.toml`, the brand's own table. A theme with a leading
colour also takes `ui.accent` from that chevron, and `ui.accent_contrast` is whichever of
black and white reads better on it. The plain `dark` and `light` themes have no lead, so
their accent is one of the look's muted shades and their chevron is the look's own.

## What a change does

A thread compares the modification time and size of the config and, when the theme is a
file, of the theme, every 500 ms. On a change it wakes the event loop, which reads both
files again and applies:

- the terminal palette of every open pane (`Emulator::set_theme`);
- the window clear colour and the chrome (`Renderer::set_background`, `compose`);
- the logo on or off at the start of the always-shown tab bar, then the layout is
  recomputed.

`font_family`, `font_size`, `font_weight`, `font_bold_family`, `font_bold_weight` and
`margin` reload like everything else: the glyph atlas is rasterised again in place, the
cell size and the grid follow it, and the shell sees the new size in its next
window-size report. The window, the device and the surface are not rebuilt. A family the
system does not have falls back to the bundled face and then to the monospace face, the
same as at start, and the log says which face is on the screen.

A family name is matched exactly first. A name that differs only in case and spacing is
tried next, so `Literation Mono Nerd Font Mono` finds the `LiterationMono Nerd Font Mono`
family inside the file. That matters because a family that silently falls back looks
exactly like a font setting that does nothing.

Normal text asks the family for a face at `font_weight`; bold text asks for
`font_bold_weight` (`font_bold_family` when it is set). When the family has a face at that
weight, its glyphs are drawn. When the chosen face is a variable font, its `wght` axis
takes the weight. When it is a single-cut face, a heavier weight thickens the outline; a
lighter weight than the face's own cut stays as it is. The log names the bold face, so a
real bold cut is never mistaken for a thickened one.

`margin` is the empty border the grid keeps from every edge of the window, in logical
pixels. It is taken off the grid before the rows and columns are counted, so a margin
never hides a cell.

The cell that `font_size` gives is the face's own line box (its ascent and descent and
line gap), so the rows sit as close together as the face asks and no closer.

`font_size` is in logical points, not pixels. The atlas is rasterised at
`font_size * scale`, where `scale` is the window's scale factor, so the text keeps its
apparent size on a display with scale 2. When the window moves to a display with another
scale, `WindowEvent::ScaleFactorChanged` rasters the font again and recomputes the grid;
nothing restarts.

The atlas holds only the characters the screen uses. A character is rasterised the first
time it appears, and the atlas grows by rows when it fills. The work is metered so no
frame stalls: one frame spends at most 3 ms and adds at most 16 glyphs, and one step of
a face scan spends at most 1.5 ms and resumes on the next frame. When the budget runs
out the frame is drawn with what is ready and `Renderer::pending` asks for another
frame.

The data of the faces in use is kept in memory: a collection like the 18 MB Noto CJK is
not read again for every character. The cache holds at most 4 faces, at most 64 MB in
total, and it does not keep a face bigger than 32 MB. Faces that only the scan asks for
are not kept: only a face that answered is.

A kept face is copied in over several frames, one 1 MB piece at a time, and it is used
only once the copy is done. Until then the face is read from the system as before. One
frame has one budget for all of this work: 3 ms for the new glyphs and the copy together,
so the copy cannot push a frame past its own deadline. A full 80x24 screen of new Chinese
text fills in about 1.7 s of wall time, most of it rasterising hinted glyphs, with no frame
over 4.9 ms on the measuring machine, and the face is read 2,285 times for the first such
screen and not at all for the next one. A character the configured
face lacks is looked for in the system's other faces, monospaced first, and drawn from
whichever has it: that is how CJK, Hebrew, Cyrillic, box drawing and symbols appear. A
glyph wider than a cell is drawn smaller to stay inside its box. Colour fonts are not
drawn; only outline glyphs are used.

The watcher follows the config: a reload that changes `theme` from a built-in name to a
file drops the old watcher and starts one over the new files, so edits to the new theme
file apply without a restart.

`scrollback` reaches the emulator: each new session starts with the configured limit, so
600 lines of output with `scrollback = 40` keep 40.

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
`led3`) are taken from `logo/trybit-theme.css`. The owner approved the rest on
2026-12-12: `bg`, `surface`, `text`, `border` and `accent` (with the tokens built on
them) are a neutral ramp around the logo colours. The palette is no longer provisional.
`tests/theme.rs` keeps it readable: text on `bg` and on `surface` stays above 7:1, muted
text and the label on the accent stay above 4.5:1, and the border stays visible against
the background. The dark terminal's coloured ANSI entries are Gruvbox Dark from Tabby's
community colour schemes, on a `#0d0d0d` dark-grey grid background; neutral text stays
white.
