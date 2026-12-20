Summary: the design for a Material Design overhaul of the egui shell: one shared rule layer over the existing theme tokens, shared controls, new Settings navigation and labels, an onboarding that simulates actions, auto-hiding profile names, a shared snackbar, soft shadows and Roboto for the UI.

# Material UI overhaul

Status: approved by the owner, 2026-12-19. Not built yet.

## Intent

The shell works, but it has no shared design rules. Controls have different sizes, corners,
colours in different states and no clear focus state. Settings is hard to navigate and some
labels do not say what the setting does. Onboarding points at parts of the window and moves on
without showing what they do.

The overhaul puts Material Design in charge of the look of the default themes. Material is a
good all-round system and much of the existing design already follows its ideas. A shared set
of Material rules gives every control the same states, sizes, shapes and motion. That is the
main gain: consistency.

## Goals

- One shared rule layer for colour roles, shapes, text styles, spacing, motion and shadows.
- One set of shared controls, used by every screen. Every control has the same states:
  enabled, hovered, focused, pressed, selected and disabled.
- Every screen of the egui shell uses these rules: title bar and tabs, sidebar, status bar,
  palette, switcher, menus, popups, forms, Settings and onboarding.
- Settings has clear group names, clear row labels, a visible selected state and a search field.
- Onboarding lets the user try each part in a small live demo. It does not only point at it.
- Profile names over the grid hide by themselves when the mouse rests still.
- The existing bottom notice becomes a shared snackbar and carries more short news.
- Soft shadows mark floating layers. Roboto is the UI font. The grid keeps its own font.
- The sidebar can sit on the right or the left edge, chosen in the config. The default is
  the right, as today.

## Non-goals

- No new colour themes, no generated colour palettes and no change to token values. The eight
  built-in themes and their TOML files stay as they are. A custom theme file keeps working,
  because every Material role is derived from the existing tokens.
- No theme editor. Custom theming stays a future feature.
- No change to the terminal grid: its font, cell size, colours, cursor and rendering stay.
- No change to the shell layout. The title bar stays 38 pt high, the rail 56 pt wide with 38 pt
  tiles, the tabs 180 to 90 pt, the cross 26 pt, `+` 33 pt, the palette 640 pt wide and the
  settings slide-out 740 pt wide.
- No Material page layout: no bottom navigation, no floating action button, no top app bar,
  no navigation drawer, no ripple on the shell, no side panel on the left.
- No new config keys. No new dependency.
- No change to keybindings, snippets, profiles, session restore or the mux. The sidebar
  toggle key stays the same.

## Constraints

- egui 0.32 and wgpu 25 (ADR 0008). Widgets are drawn with `egui::Painter` or egui widgets.
- No colour literal in Rust code (ADR 0008). Every colour comes from a theme token, or is
  blended from tokens by a helper.
- The keyboard stays with the terminal, except in popups and the palette where a field has
  focus (`Shell::typing()`). Onboarding and Settings fields keep that rule.
- Every shown word lives in `src/ui/strings.rs`.
- `docs/ui-brief.md` is the owner's text. It keeps the brief's shell: one rail of tiles,
  settings sliding out over it, no tab strip, close on outside click or Escape. With the
  owner's approval of this design, the rail's side can be right or left (see "Switchable
  sidebar side"). One answer is added to the brief in the owner's words. The rest of the
  brief stands.
- ADR 0008 says the shell uses the terminal font family. The code today already gives egui a
  separate UI face (`ui_face`). This design records that change in a new ADR 0011 and keeps
  the grid on the terminal font.
- Tests run headless with an `egui::Context` and synthetic `RawInput` (`tests/`). No test
  needs a window or a GPU.

## Approaches

Three ways were considered.

1. **Shared rules first, then every screen.** Build the rule layer and the shared controls,
   then roll them through the screens two or three at a time. One place changes a rule, so
   every screen agrees and a review is easy. The first screen changes only after the base is
   ready.
2. **One screen first, then copy the pattern.** Rebuild Settings first, then copy its parts
   to the other screens. The change is visible early, but screens can drift apart and need
   clean-up later.
3. **Onboarding first.** Rebuild onboarding with simulated actions first, then the shell and
   Settings. The part the owner cares about most comes first, but onboarding shows only a few
   controls and the shell stays old for a long time.

The owner picked **Approach 1**. The rest of this document describes that design.

## The rule layer

New module `src/ui/material/` with small files: `roles.rs` (colour roles), `type_scale.rs`
(text styles), `shape.rs`, `space.rs`, `motion.rs`, `elev.rs` (shadows), and `mod.rs`. It
replaces the loose constants in `src/ui/style.rs`; `style.rs` becomes the place that pushes
the rules into egui's visuals, as it does today. No screen writes its own radius, duration or
state alpha.

### Colour roles

A role is a function of `Theme.ui`. No new token is stored and the theme files do not change.

| Material role | Source |
|---|---|
| `background` | `ui.bg` |
| `surface` | `ui.surface` |
| `bar` (title bar, rail and status bar fill) | `ui.surface`, or halfway to `ui.surface_2` when `ui.surface` equals `terminal.background` |
| `surface_container` | `ui.surface_2` |
| `surface_container_high` | `surface_2` blended 6 % toward `ui.text` |
| `surface_container_highest` | `surface_2` blended 10 % toward `ui.text` |
| `on_surface` | `ui.text` |
| `on_surface_variant` | `ui.text_muted` |
| `outline` | `ui.border` |
| `primary` | `ui.accent` |
| `on_primary` | `ui.accent_contrast` |
| `primary_container` | `ui.surface` blended 22 % toward `ui.accent` |
| `on_primary_container` | `ui.text` |
| `error` | `ui.danger` |
| `on_error` | `ink(ui.danger)` from `src/theme/mod.rs` |
| `success`, `warning` | `ui.success`, `ui.warning` |
| `inverse_surface` | `ui.text` (snackbar fill) |
| `inverse_on_surface` | `ui.bg` |
| `scrim` | `ui.bg` at 62 % alpha (onboarding and modal backdrop) |

### State layers

A state is a layer of the content colour over the container. It is one helper,
`state_layer(container, content, state)`.

| State | Layer alpha |
|---|---|
| Enabled | 0 % |
| Hovered | 8 % |
| Focused (focus ring is added on top) | 10 % |
| Pressed | 10 % |
| Dragged | 16 % |
| Disabled content | 38 % of the content colour, or `text_muted` where that is close to it |
| Disabled container | 12 % of `ui.text` over the surface |

The content colour is `on_surface` for neutral containers, `on_primary` for an `accent` fill
and `primary` for text and outlined buttons. Selection in lists and navigation uses
`primary_container` with `primary` text and an icon, or `accent` with `on_primary` for a
strong selection such as the active tab in the title bar and a selected row of the palette.

### Shape

| Token | Value (pt) | Used on |
|---|---|---|
| `extra_small` | 4 | badges, small tags |
| `small` | 8 | buttons, icon buttons, text fields, settings rows, list rows, snackbar, name pills use full |
| `medium` | 12 | cards, menus, switcher, sidebar tiles, combo boxes |
| `large` | 16 | popups, palette, forms, profile and snippet popups |
| `extra_large` | 28 | onboarding card |
| `full` | height / 2 | chips, profile name pills, round swatches |

Row radius 6 becomes `small` (8); window and menu radii already used by egui move into the
tokens.

### Corners where the bars meet

Owner decision, 2026-12-20. The round corners stay off the bottom of the tabs. A tab has
`small` (8 pt) on its two top corners and square corners at the bottom, where it stands on
the title bar's floor. The cross hover box and the `+` button follow the same corners.

The rounded corner is the one where the shell bands meet: the inner corner where the rail
joins the title bar at the top, and the inner corner where the rail joins the status bar
at the bottom. Each of those two corners gets a concave fillet in `small` (8 pt), filled
with the band's `surface`, so the rail turns into the bar with a curve. The long 1 pt
border lines between the bars and the grid are removed. A short 1 pt line in `outline`,
set in from both ends, marks only where two bars touch: across the rail's width under the
title bar, and down the rail's inner edge beside the status bar. The fillet has no outline; its curve shows
as the bar fill against the grid. The bars take the `bar` role for their fill: in the
light look, where `ui.surface` and the terminal background are both white, it is a light
tone halfway to `ui.surface_2`, so the bar edge shows against the grid with no border
line. The dark look keeps `ui.surface`.

The fillet paints over the grid's corner; the grid rectangle and the layout do not change.
With the sidebar hidden there is no junction to round and no seam line. With the status bar
hidden only the top junction is rounded and there is no rail/status seam. The rail's side
(right or left) mirrors the fillets and the seams. The free ends of the bars and the
window's outer corners stay square.

### Text styles

The UI font is Roboto. The grid font does not change.

| Style | Size / line (pt) | Weight | Used on |
|---|---|---|---|
| `headline_small` | 24 / 32 | 400 | onboarding page title |
| `title_large` | 22 / 28 | 400 | onboarding title on the first page |
| `title_medium` | 16 / 24 | 500 | popup titles, Settings group heading |
| `body_large` | 16 / 24 | 400 | onboarding body text |
| `body_medium` | 14 / 20 | 400 | settings row labels, menus, palette rows, fields |
| `body_small` | 12 / 16 | 400 | hints, muted values, status bar numbers |
| `label_large` | 14 / 20 | 500 | buttons, tabs, navigation items, chips, snackbar |
| `label_medium` | 12 / 16 | 500 | tags, key chord chips, step dots |
| `label_small` | 11 / 16 | 500 | compact badges |

Weight 500 is the medium cut; 400 is the regular cut. Bold (700) is used only where the
terminal font already has a bold face; the UI does not add a bold cut.

### Spacing

One 4 pt grid: 4, 8, 12, 16, 24, 32. Control heights: 28 pt for a compact button or field,
32 pt for a standard button or field, 36 pt for a settings row. The fixed shell sizes listed
under Non-goals stay; padding inside them may move by up to 4 pt to sit on the grid. The
settings column, popup padding and menu padding use the grid.

### Motion

| Token | Time | Easing | Used on |
|---|---|---|---|
| `short` | 120 ms | ease-out, `cubic-bezier(0.2, 0, 0, 1)` | hover, press, focus, state change, chip and tab colour |
| `medium` | 200 ms | same | popups and menus open and close, onboarding card changes page, snackbar enters and leaves |
| `long` | 240 ms | same | the Settings slide, the sidebar name falloff keeps its current ease |

The Settings slide keeps its current behaviour and only aligns its duration to `long`. Motion
never delays an action: a click takes effect on the same frame, and the picture catches up.

### Elevation

| Level | Used on | Shadow |
|---|---|---|
| 0 | shell, title bar, sidebar, status bar, settings rows | none, tonal surface and a border |
| 1 | menus, tab switcher, combo drop-downs | soft: 2 pt down, 8 pt blur |
| 2 | palette, popups and forms, settings panel edge, snackbar, onboarding card | soft: 6 pt down, 20 pt blur |
| 3 | modal dialogs (session notice) | soft: 10 pt down, 28 pt blur |

The shadow colour is derived from `ui.bg`: darkened towards black and drawn with alpha 0.28
(level 1), 0.36 (level 2) and 0.44 (level 3). egui's `Shadow` carries the same fields. The
helper lives in `elev.rs`; no screen writes a shadow itself.

### Roboto

`assets/fonts/Roboto-Regular.ttf` and `assets/fonts/Roboto-Medium.ttf` are bundled under the
Apache 2.0 licence and added to the notices file and packaging. `set_font_with` uses Roboto
as the `Proportional` family. The system UI face becomes the fallback for a glyph Roboto
lacks, then the terminal face. The grid keeps its own font and atlas, as today. This is
recorded in `docs/decisions/0011-material-design-system.md` together with the rule layer.

## Shared controls

New module `src/ui/controls/` builds every control on the rule layer. Each control takes a
`State` (enabled, hovered, focused, pressed, selected, disabled) and a shape, and paints from
the tokens. egui has no focus ring for a pointer shell, so the shared code draws a 2 pt
`primary` ring with a 2 pt offset for a focused field, the palette row and a dialog button.

| Control | Replaces | Notes |
|---|---|---|
| `button` | egui `Button`, `ui.button` | filled, tonal, outlined, text and danger kinds; 32 pt high |
| `icon_button` | icon clicks in the title bar, sidebar, popups | 28 or 33 pt slot; states from the sidebar hover tint |
| `switch` | `egui::Checkbox::without_text` | pill track, thumb slides with `short`; on is `primary`, off is `surface_highest` with `outline` |
| `segmented` | `stepped` arrows and `selectable_label` pairs | two or more segments; selection is `primary_container` |
| `select` | `egui::ComboBox` | menu shape `medium`, menu elevation 1 |
| `slider` | `egui::Slider` plus arrows | track `primary`, handle `primary`, value field uses `body_medium` |
| `text_field` | `egui::TextEdit` | `outline` border; `primary` 2 pt on focus; error in `error` |
| `nav_item` | Settings left column rows | icon and label; selected pill in `primary_container` |
| `row` | `row()` in `style.rs` | settings and list row; hover layer, selected fill, 8 pt corner |
| `tile` | sidebar tiles | keeps the 38 pt size and profile colour; icon in `ink`; states use a layer |
| `card` | onboarding card | `surface_container` fill, `medium` corner, elevation 1 |
| `popup_frame` | each popup's own frame | `surface_container_high`, `large` corner, elevation 2, 1 pt `outline` border |
| `chip` | key chord tags, profile tags | `full` shape, `label_medium`, `surface_container_high` |
| `snackbar` | `Toast` in `shell.rs` | fill `inverse_surface`, text `inverse_on_surface`, elevation 2 |

The tab, title bar, cross and `+` stay custom-painted. They take their colours and timings
from the rule layer and keep their spec sizes: the bar 38 pt, the tab 180 to 90 pt, the
cross 26 pt and `+` 33 pt. Tabs, the cross box and `+` have `small` top corners and
straight bottom corners (see "Corners where the bars meet"). The cross still turns
`ui.danger` under the pointer.

## Screen rollout

The screens change in this order, with the tests for each step.

1. **Title bar and tabs.** Restyle to the rule layer. The active tab keeps its accent fill.
   Hover and press use state layers and `short` motion. Add the focus ring for the rename
   field. No change to drag, pin, scroll or close behaviour.
2. **Sidebar and status bar.** Step 2 also adds the sidebar side switch (below). Tiles use
   the `tile` control. Name pills use `body_medium` in a `full` pill. Add the idle hide
   (below). The status bar uses `body_small` and the `on_surface_variant` colour, with the
   same segment order and icons.
3. **Floating layers.** Context menu, profile menu, tab menu, switcher, palette, snippet
   list, snippet palette, profile form, snippet form and session notice move to
   `popup_frame`, `menu` elevation and the shared controls. The palette keeps its 640 pt
   width, its search rules and its row order.
4. **Settings.** New navigation, labels and search (below), plus the shared controls.
5. **Onboarding.** New live demo flow (below).
6. **Snackbar and docs.** The shared snackbar replaces `Toast` and takes the new messages.
   ADR 0011 is added and the affected specs (`window-shell.md`, `config-and-theme.md`) are
   updated to match what was built.

## Switchable sidebar side

The owner approved a change to the brief's one right sidebar: the sidebar can sit on the
right edge or the left edge of the window. The right side is the default, so an existing
config and an existing window look the same as today.

- **Config key:** `ui.sidebar_side = "right"` or `"left"`. A missing key means `"right"`,
  so an old config file keeps working. Any other value is refused at load with an error
  that names the key and the two accepted values, as the config module does for its other
  choices. The key is written out in `assets/config.toml` with its default, like every
  other key, and `Config::to_toml` writes it back.
- **Live change:** a change of the key in the config file moves the rail on the next
  frame. No restart is needed, as for the other look settings. The side applies at once;
  there is no slide from one edge to the other.
- **Rail geometry:** the rail keeps its 56 pt width, its 38 pt tiles, its colours and its
  order (profiles, then `+`, snippets and settings at the foot). Only the edge changes.
  Its inside border, the 16 pt hover band beside it, the name pills and the tile push on
  neighbours all mirror to the inner side, so they still draw over the grid and away from
  the window edge. The names still draw on their own layer over the grid and below every
  popup.
- **Grid:** a shown rail takes 56 pt from the grid on its own side: on the right today,
  on the left when the side is left. A hidden rail takes none. The panes are fitted again
  when the side changes, through the same path that fits them when the rail is shown or
  hidden. The title bar and the status bar still span the full window width.
- **Settings panel:** the slide-out still opens over the rail and from the rail's edge.
  It keeps its 740 pt width, its full height between the title bar and the window floor,
  its groups and its close rule. On the left side it comes in from the left edge, so it
  still covers the rail and not the opposite side of the grid.
- **Settings fallback button:** while the rail is hidden, the title-bar Settings button
  keeps its place left of the window buttons, on both sides. Its look is the one builder's
  choice listed at the end.
- **Other overlays:** the onboarding highlight and pointer follow the targets they point
  at, so they follow the rail and settings to the new side without a change of their own.
- **Not changed:** the `Ctrl+Shift+B` rail toggle, the `[keys] sidebar` chord, the rail's
  icons and order, and the profile hover falloff.

## Settings: navigation and labels

The panel keeps its slide-out, its right edge, the 740 pt width, the 180 pt left column and
the close rule (outside click, Escape, and the `×`). Only its navigation and words change.

- The left column becomes a list of `nav_item` rows with an icon and a label. The selected
  row is a `primary_container` pill with `primary` text and icon. The groups keep their order
  and count, but two get a plain name:

  | Old group name | New group name | Icon idea |
  |---|---|---|
  | Look | Appearance | palette |
  | Terminal | Terminal | terminal |
  | User interface | Window | window |
  | Status bar | Status bar | activity |
  | Keys | Keybinds | keyboard |
  | Snippets | Snippets | scissors |

- A search field sits at the top of the left column: "Search settings". Typing filters every
  row by its label and group name, in any case, and shows the matching rows under their
  group heading. A matching row opens its group when clicked. An empty field shows the
  selected group as today. "No setting matches." when nothing matches. Escape clears the
  search first, and a second Escape closes the panel.
- Row labels say what the setting does. The value sits on the right, as today.

  | Group | Old label | New label |
  |---|---|---|
  | Appearance | Theme | Theme |
  | Appearance | Font | Terminal font |
  | Appearance | Bold font | removed from the panel; `font_bold_family` stays a config key |
  | Appearance | Font size | Font size |
  | Appearance | Weight | Normal text weight |
  | Appearance | Bold weight | Bold text weight |
  | Terminal | Scrollback | Scrollback lines |
  | Terminal | Cursor shape | Cursor shape |
  | Terminal | Cursor blinking | Blinking cursor |
  | Terminal | Open links with | Open links with |
  | Terminal | Export directory | Export folder |
  | Terminal | (value) Empty: beside the program | Default: beside the program |
  | Terminal | Clear | Reset |
  | Window | Margin | Space around the terminal |
  | Window | Show logo | Show logo |
  | Window | Walkthrough / Show again | Walkthrough / Open walkthrough |
  | Window | Language | Language |
  | Window | Status bar | Status bar |
  | Window | Close a profile tab at the end | Close profile tab when it ends |
  | Window | Restore tabs and sessions | Restore tabs and sessions |
  | Status bar | Style | Numbers shown as |
  | Status bar | Show | Items to show |
  | Status bar | Processor, Memory, Disks, Network, Progress | same |
  | Status bar | Mounts | Mount points |
  | Status bar | (hint) / and /home, comma separated | Separate with commas |
  | Keybinds | rows | keep their words |
  | Snippets | rows | keep their words |

- The "Status bar" switch in Window and the "Status bar" group are different things. The row
  becomes "Show status bar". The group stays "Status bar".
- A row that changes a value shows the change at once, as today. No Save button.
- Free values stay file-only (the export folder is chosen with the system dialog).

## Onboarding with simulated actions (superseded)

Superseded on 2026-12-20 by `docs/specs/walkthrough.md`: the window runs a built-in demo
config while the walkthrough is open, the pointed parts are live, and snippets get the
longest topic. The practice card described in this section has been replaced by that
built walkthrough.

The walkthrough stays a modal overlay with Skip, Back, Next, Finish, Escape and the
`ui.onboarding` rule. It keeps the five pages in the same order: Profiles, Tabs, Snippets,
Settings, Terminal. The card grows to 560 pt wide. The window behind it is dimmed with
`scrim` and does not take clicks. The highlight and pointer to the real part stay, but they
become a small line under the demo.

Each page has a **practice area**: a small live demo built from the shared controls and a
local copy of the state in `onboarding::State`. The demo changes nothing in the real window
or the config. The user can click, hover and (in fields) type in it. A line under the demo
says "Demo only. Your window and settings stay as they are." When the user tries the main
action, a small "Done" mark appears; Next is always enabled.

```
┌──────────────────────────────────────────────────────┐
│ Tabs and panes                                    ×  │
│                                                      │
│ Open tabs from the title bar. Drag one to move it.   │
│                                                      │
│  ┌────────────────────────────────────────────────┐  │
│  │ ●●● [1:shell] [2:logs ×]  +                    │  │  ← demo title bar
│  └────────────────────────────────────────────────┘  │
│  Demo only. Your window and settings stay as they    │
│  are.                                    ✓ Try +     │
│                                                      │
│  Ctrl+Shift+D  Split side by side                    │
│  Ctrl+Shift+E  Split stacked                         │
│                                                      │
│  Skip                         Back   Next            │
└──────────────────────────────────────────────────────┘
```

The five practice areas:

1. **Profiles.** A mini rail with three sample tiles. Hover slides the names out, as in the
   real rail. A click opens a demo tab in a tiny window frame and types the profile name
   into a demo terminal line. A right click shows a demo menu with "Edit profile" and
   "Delete profile" (both safe: they show a short note that the real menu works the same
   way). Try action: click a tile.
2. **Tabs.** A demo title bar with two tabs and `+`. `+` adds a demo tab up to three; a click
   on a tab makes it active; `×` closes a tab; a drag reorders two tabs. Try action: press
   `+`.
3. **Snippets.** A demo snippet list of two sample snippets and a demo terminal line. A click
   types the snippet text into the demo line with a short type-on effect; Ctrl+click also
   "runs" it and shows a new prompt line. Try action: run a snippet.
4. **Settings.** A small preview window and two real controls: a Theme select and a switch.
   The select switches the preview between the real dark and light looks; the switch turns
   the preview's status bar on and off. The real config does not change. Try action: change
   the theme.
5. **Terminal.** A demo terminal panel with sample shell output and a real demo scrollbar.
   The wheel and Shift+PageUp/PageDown move the demo scrollback; Shift+End returns to the
   newest line. The page also shows the real key list. Try action: scroll back one page.

The page keys list loses none of its rows. Long key lists fold under a "Keys" line on a page
to keep the card short; the design leaves the exact fold open.

The demo's local state is plain Rust and is tested headless: each page's try action reaches
its "Done" state, and no demo action raises a `Chosen` value that changes the real window or
the config.

## Auto-hide profile names

Only the floating names hide. The names draw over the grid beside the rail, so they must
not stay in the way. The sidebar keeps a timer of the last pointer movement it saw.

- Pointer movement of 1 pt or more resets the timer to zero and shows the names again.
- After 1500 ms with no movement, the names fade out. The tiles keep their hover growth and
  the push on neighbours: only the names go away.
- When the user starts typing in the terminal, the names hide at once. A key that reaches
  the terminal clears them; a key that belongs to a popup field does not. They come back
  when the pointer moves over the rail again.
- A pointer that leaves the rail hides the names at once, as today.
- The falloff over 160 pt, the name pill and the 38 to 44 pt growth stay. Only the idle
  and typing rules are new.
- The timer uses egui's input clock (`input.time`), not `Instant`, so tests can drive it.

No config key is added.

## Snackbar

`Toast` in `shell.rs` becomes the shared `snackbar` control. It shows at the bottom center,
above the status bar when the status bar is shown, and at the window floor when it is not.
It keeps the current behaviour: one line, four seconds, and the newest message replaces the
old one. An error message stays six seconds and shows a small `error` mark.

- Fill is `inverse_surface`, text and action are `inverse_on_surface`, shape `small`,
  elevation 2, max width 480 pt, one or two lines. Long text is cut with `…` in the middle
  of a path, as the export path needs.
- Messages in this overhaul: export result (existing), "Profile saved" after a create or
  edit, "Profile deleted", "Snippet saved", "Snippet deleted", a keyring or config write
  failure (error), and the count after "Import from ~/.ssh/config" (for example "3 profiles
  imported"). "No settings changed" and "Settings saved" are not shown: settings apply at
  once and the file save is quiet.
- The snackbar takes no focus and does not stop the keyboard.

## Verification

Headless tests only, as today. Each rollout step updates the tests it touches:
`tests/title_bar/`, `tests/sidebar.rs`, `tests/status_bar.rs`, `tests/palette.rs`,
`tests/switcher.rs`, `tests/settings.rs`, `tests/walkthrough.rs` (replacing the old
`tests/onboarding.rs`). New tests cover the logic
that is not pixel work:

- Role mapping and state layers: same token set gives the same roles; no state alpha
  out of range; `ink` stays readable on `danger`.
- Shadow helper: levels grow in offset and blur; the colour comes from `ui.bg`.
- Motion tokens: `short` < `medium` < `long`; an action is applied on the same frame.
- Sidebar names timer: movement shows names; 1499 ms keeps them; 1500 ms hides them;
  another movement shows them again; a key to the terminal hides them at once; a key to a
  popup field does not; leaving the rail hides at once. Tiles keep their growth while the
  names are hidden.
- Snackbar: replace, timeout of info and error, path cut in the middle.
- Settings search: filter by label and group, empty query, no match, Escape clears first.
- Sidebar side: a missing key reads as `"right"`; `"left"` parses; an unknown value is
  refused with the key's name; the key round-trips through `to_toml`. The rail, its names,
  the hover band and the settings panel sit on the chosen edge, and the grid keeps the
  rail's 56 pt on that side (and none while the rail is hidden). A live change of the key
  moves the rail and refits the grid on the next frame.
- Onboarding: try action per page, and no page raises a real window or config change.
- No colour literal in the new code (the existing check stays green).

Manual check, recorded in `docs/manual-verification.md` as the project does today: each screen
in dark and light, one coloured theme, a small window (tabs shrink, cross hides) and a
wide window; the sidebar on the right and on the left, including the names band, the
grid fit and the settings slide-out; keyboard silence in the terminal outside popups.

## What is left to the builder

- The exact control sizes within the constraints above, icon choice for Settings groups, and
  the easing curve constants that match the tokens.
- Exact copy for the new onboarding sentences, the demo labels and the snackbar messages in
  `strings.rs`, and the order of the snackbar messages.
- The demo art for each onboarding page: sample profile names, sample snippet text, sample
  terminal lines, and how the preview window is framed.
- How the modules are split inside `src/ui/material/` and `src/ui/controls/`, and the test
  file names.
- Whether the title bar Settings button (shown while the rail is hidden) uses the filled,
  tonal or text button kind.
- Whether the rail and the settings panel get a side transition when `ui.sidebar_side`
  changes; this design applies the new side on the next frame.
