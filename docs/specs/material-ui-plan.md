Summary: the step-by-step phase plan for the Material UI overhaul: shared controls, then each screen, with the checks that close each phase.

# Material UI overhaul: phase plan

The design is `docs/specs/material-ui.md`. This plan splits the rebuild into eight phases.
Phase 0 is done. Each later phase ends with a working window, green tests and a short
report. A phase does not start before the one before it is green.

## Why phases

The shell is about 9,000 lines across 20 files. Every screen changes. A single pass would
be hard to check and hard to roll back. Each phase here touches one screen or one shared
piece, so a failure points at one thing.

## Phase 0: rules and Roboto (done)

- `src/ui/material/`: roles, state layers, shape, space, type scale, motion, elevation.
- Phase 1 added `src/ui/controls/`: buttons, icon buttons, switch, segmented, select, text
  field, slider, nav item, row, tile, chip, card, menu, popup and dialog frames, and the
  snackbar model and look. `style::row` now forwards to the shared row.
- `src/ui/style.rs` pushes the roles and text styles into egui.
- Bundled Roboto Regular and Medium, fallback chain, licence, notices and package checks.
- `docs/decisions/0011-material-design-system.md`.
- Checks: rule-layer unit tests, existing egui tests, clippy, fmt.

## Phase 1: shared controls (done)

Build `src/ui/controls/`: `button`, `icon_button`, `switch`, `segmented`, `select`, `slider`,
`text_field`, `nav_item`, `row`, `tile`, `card`, `popup_frame`, `chip` and `snackbar`.
Each control takes its state (enabled, hovered, focused, pressed, selected, disabled) and
draws from the rule layer. Focus rings are drawn by the shared code.

- Keep the current public words and sizes where a screen already depends on them.
- Move `style::row` and `style::row_ink` to the row control; keep the old names as thin
  forwarders while screens migrate.
- Checks: headless tests for one state per control (state layer changes the fill, disabled
  dims, focused draws a ring, popup elevation level 2); clippy; fmt.

## Phase 2: title bar and tabs (done)

Restyle `title_bar/strip.rs`, `tabs.rs`, `chrome.rs`, `title_bar/mod.rs`. Keep the 38 pt
bar, the 180 to 90 pt tabs, the 26 pt cross, the 33 pt `+`, pin and drag behaviour, scroll
and the rename field. Add the focus ring to the rename field and the add-tab and
Settings buttons.

- Done: the bar, tabs, cross, `+`, Settings button and window buttons take their colours,
  states, shape and type from the rule layer and the shared paint helpers. The active tab
  keeps its accent fill; inactive tabs take `surface_container` with
  `on_surface_variant` text; hover, press and drag use state layers. `TAB_CORNERS` uses
  the small shape token on all four corners. The rename field has a focus ring.
- Checks: `tests/title_bar/` passes (32 tests); clippy; fmt.

## Phase 3: sidebar, status bar and the side switch (done)

- Sidebar tiles use the tile control. Name pills use `body_medium` in a `full` pill.
- Add the name auto-hide: 1500 ms idle with no pointer move, or a key that reaches the
  terminal, hides the names. Tiles keep their growth. Movement shows the names again.
  Use egui's input clock.
- Status bar takes the body-small style and the `on_surface_variant` colour. Segment order
  and icons stay.
- Add `ui.sidebar_side = "right" | "left"` to the config: parse, validate, write in
  `assets/config.toml`, write back in `to_toml`. Default is right. The rail, its names
  band, the hover band and the settings slide-out use the chosen edge. A shown rail takes
  56 pt from the grid on that side; a hidden rail takes none. A live change refits the grid
  on the next frame.
- Update `docs/specs/config-and-theme.md` and `docs/specs/window-shell.md`.
- Built: sidebar tiles paint through `controls::row::paint_tile`; name pills use
  `body_medium` in a `full` pill; names hide after 1500 ms of still pointer or on a key
  for the terminal (field keys keep them) on egui's input clock; status bar uses
  `body_small` and `on_surface_variant`; `ui.sidebar_side` (right default, left) is
  parsed, validated, written in `assets/config.toml` and `to_toml`; the rail, its names,
  hover band, popup edge and the settings slide-out mirror to the chosen edge, and the
  grid takes the rail's room on that side (`layout::sidebar_offset`, renderer `left`
  offset). `docs/specs/config-and-theme.md` and `window-shell.md` updated.
- Checks: sidebar timer tests (1499 ms keeps, 1500 ms hides, key hides, field key does not,
  movement shows, tiles keep growth); config tests (missing key = right, left parses, bad
  value refused, round-trip); layout tests for both sides and the hidden rail;
  `tests/sidebar.rs` (13 tests), `tests/status_bar.rs` (6), `tests/config.rs` (42),
  `tests/title_bar/` (32); clippy; fmt. Manual check with both sides is still open; the
  app was not run, so the look and the two sides were not seen by eye.

## Phase 4: floating layers (done)

Move menus, the switcher, the palette, the snippet lists, the popups and forms, and the
session notice onto `popup_frame`, the shared controls and the elevation levels. Keep the
palette 640 pt wide, its search rules and its row order. Keep every popup's size and close
rule.

- Done: every floating layer uses `controls::frame` (`menu`/`popup`/`dialog`), keeps its
  old inner margin, and paints rows with `row::paint_row` and role inks in `body_medium` /
  `body_small` type. Buttons, fields, selects and sliders come from the shared controls;
  the forms keep their widths and heights. The session notice uses the level-3 dialog.
  Every popup size, row order, search rule and close rule stays as before.
- Checks: `tests/context_menu.rs`, `tests/switcher.rs`, `tests/palette.rs`,
  `tests/session_notice.rs`, `tests/snippets.rs`, `tests/title_bar/` pass;
  `tests/floating.rs` checks that every floating layer draws a blurred elevation shadow
  with its `surface_container_high` frame over it. The app was not run, so the look was
  not seen by eye.

## Phase 5: Settings (done)

- Left column uses `nav_item` with an icon and a clear selected state.
- Group names: Look becomes Appearance, User interface becomes Window. Row labels change
  as the design's table says, all words in `strings.rs`.
- Add the search field: filter by row label and group, case does not matter, click a
  match to open its group, no match says so, Escape clears first and closes second.
- Shared controls replace the loose buttons, switches, selects and sliders.
- The panel comes from the rail's side (Phase 3) and closes as today.
- Done: the left column has a `Search settings` field and `NavItem` rows with icons;
  the groups are Appearance, Terminal, Window, Status bar, Keys and Snippets, with the
  new row labels from the design table. The search filters labels and group names in any
  case, shows matching rows under their headings, opens a group on a press and says
  `No setting matches.` when nothing matches. Escape clears the search first and closes
  the panel on the second press (also through the window Escape path). Buttons, switches,
  selects, the segmented style choice, slider and text fields come from the shared
  controls. `docs/specs/config-and-theme.md` names the Window group.
- Checks: `tests/settings.rs` (10 tests, including the label table, search by label and
  group, no match and the two-step Escape); clippy; fmt; docs. The app was not run, so a
  manual pass through every group with a mouse is still open.

## Phase 6: Onboarding (done, later replaced)

Replaced on 2026-12-20 by the built walkthrough in `docs/specs/walkthrough.md`; its
tests are now `tests/walkthrough.rs` and the old `src/ui/onboarding.rs` is gone. This
phase is kept as history.

- Card 560 pt wide with `card` shape, `scrim` backdrop and the demo practice area per page.
- Five pages in the same order: Profiles, Tabs, Snippets, Settings, Terminal. Each demo has
  its own local state, a "Demo only." line, a Done mark on the try action, and Next always
  on. The key lists stay.
- Done: `frame::onboarding` gives the walkthrough card the extra-large corner and level-2
  shadow. The card is 560 pt wide over a full-screen `scrim` at `SCRIM_ALPHA` (0.62) that
  takes clicks before the window behind. The five pages keep all key rows, use shared
  controls (`Button`, `IconButton`, `select`, `Switch`, `chip`, `paint_tile`) and keep
  their practice state in `onboarding::State`: Profiles (hover name slide, tile click opens
  a demo tab and types the name, safe right-click menu), Tabs (`+` up to three, select,
  close, drag reorder), Snippets (type-on, Ctrl+click runs and adds a prompt), Settings
  (live preview, Theme select and status bar switch, real config untouched), Terminal
  (sample scrollback, wheel, Shift+PageUp/PageDown and Shift+End, demo scrollbar). Each
  demo updates only local state and answers Done; Skip, Finish, Escape or a press on the
  dimmed window outside the card dismisses the walkthrough. All words live in
  `strings.rs`.
- Checks: `tests/onboarding.rs` (6 tests: first page and Escape, outside press dismissal,
  card beside target and pointer, 560 pt card over scrim with note/keys, all five pages
  keep their keys and Next,
  every practice try action reaches Done and leaves the walkthrough open); a unit test
  that the practice state resets when the walkthrough opens again; `cargo clippy
  --workspace --all-targets --all-features --offline -- -D warnings`; `cargo fmt --all
  --check`. The app was not run, so the look and a manual pass through all five pages is
  still open.

## Phase 7: snackbar, docs and final pass (done)

- Replace `Toast` with the shared snackbar. Messages: export result, profile saved,
  profile deleted, snippet saved, snippet deleted, keyring or config write failure, SSH
  import count. Info 4 s, error 6 s, newest replaces the old one. Cut long paths in the
  middle.
- Update `docs/specs/window-shell.md`, `docs/specs/config-and-theme.md` and
  `docs/manual-verification.md`.
- Remove the forwarders left in Phase 1 and the old constants no screen uses.
- Final checks: `cargo fmt --all --check`, clippy with `-D warnings`, `cargo test
  --workspace --all-features`, `scripts/check-docs.sh`, `python3 scripts/notices.py
  --check`, a grep that no colour literal entered `src/ui/`, and the manual check in dark,
  light, one coloured theme, a small window and the sidebar on both sides.
- Done: `Shell` holds `controls::snackbar::Snackbar` on egui's input clock; the old `Toast`
  struct and popup are gone. The shell draws the shared snackbar above the status band when
  it is shown and at the floor when it is off, and repaints when its time is up. Messages
  wired: export result, `Profile saved` after create or edit, `Profile deleted`, `Snippet
  saved` after save or migration, `Snippet deleted` from the snippet popup and Settings,
  the count after SSH import, config write failures, and keyring failures from the profile
  form (the form stays open with its inline error). Info lasts 4 s, errors 6 s, the newest
  replaces the old one, and `snackbar::show` cuts text over 100 characters in the middle
  through `cut_path`. `Profile form` gained an `Error` answer so a keyring failure reaches
  the snackbar without closing the form. `style::row` and `style::row_ink` forwarders are
  removed; no unused UI constant remained. `window-shell.md`, `config-and-theme.md` and
  `manual-verification.md` now describe the Material groups, shared snackbar, practice
  walkthrough and a new unchecked Material UI manual pass.
- Checks: `cargo fmt --all --check`; clippy with `-D warnings`; `cargo test --offline
  --workspace --all-features`; `scripts/check-docs.sh`; `python3 scripts/notices.py
  --check`; a colour-literal grep over `src/ui/`; and the new and existing snackbar tests.
  `tests/atlas.rs` now asks for a code point no installed face claims, because Font Awesome
  7 on the test machine maps U+0378. The app was not run, so the light/dark and coloured-theme pass, the small window and the
  sidebar on both sides remain unchecked by eye in `docs/manual-verification.md`.

## Phase 8: walkthrough mode, snippets and corners (corners built; walkthrough designed)

The owner settled this follow-up design on 2026-12-20. The walkthrough design is
`docs/specs/walkthrough.md`; the corner rule is "Corners where the bars meet" in
`docs/specs/material-ui.md`. The corners are built (see below); the walkthrough and its
snippets topic are still designed only, and replace Phase 6's practice card when built.

- **Corners (built 2026-12-20):** the tab fill, its cross box and the `+` button use
  `small` on the top two corners and square corners at the bottom. A `small` fillet joins
  the rail to the title bar and to the status bar at the inner corner, on both rail
  sides, only where both bands are shown. The long border lines between the bars and the
  grid are removed; short `outline` lines mark only where two bars touch: across the
  rail's width under the title bar, and down the rail's inner edge beside the status bar.
  The fillet is fill only. When `ui.surface` equals the terminal background (both white in
  the light look), the bars take a `bar` role halfway to `ui.surface_2`, so their edge
  shows against the grid with no border line; the dark look keeps `ui.surface`. The
  grid rect does not change. `src/ui/corners.rs` holds the fillet geometry and seam spans;
  `title_bar::show` and `sidebar::show` take the rail side and band state they need.
  Checks: `tests/title_bar/` (32 tests), clippy, fmt; the look was not viewed by eye.
- **Settings polish (2026-12-20):** the seam lines stop short of both ends of their
  band (8 pt at the rail width, 4 pt at the status height). The Settings rows keep a fixed
  200 pt name column and cut a long name, so every control starts at the same point; the
  Theme select keeps the same 300 pt width as the font select.
  The separate bold font row is removed from the panel (`font_bold_family` stays a config
  and profile key). Select boxes and their lists use 12 by 8 pt padding, the search hint
  is centred in its box, and the group is named Keybinds with the keyboard icon.
- **Settings values and profile form (2026-12-20):** settings value boxes use a centred,
  compact `value_field` (28 pt high; numeric box 52 pt, text box 240 pt); the step box is
  28 pt high. The profile popup is a small form: Connection, Host credentials, Tile colour
  (wheel beside the brightness slider, with the hex value) and Look overrides (three
  dropdowns in one row). Related fields share rows, and the icon grid and import list sit
  in cards inside the popup.
- **Walkthrough mode:** a built-in demo config (local demo profiles, demo snippets, sample
  lines, no SSH, no user file, no config or session write) is swapped in while the
  walkthrough is open and the snapshot is restored at close. The guide card points at
  live regions; the scrim takes no input; only the close button and `Finish` leave the
  mode; no outside press and no `Escape` close it. First start and open from Settings
  behave the same; opening from Settings closes the panel at once.
- **Snippets topic:** four steps (the list and its groups, type versus `Ctrl` press, the
  form and its rules for name, text, profiles, gone pins, key conflicts, and where to
  find and manage snippets: the snippet group palette and Settings → Snippets).
- **Adding topics:** topics and steps are data; a new feature adds entries, strings, a
  target rectangle and optional demo seed. The runner, card and restore do not change.
  Planned future topics are named in the walkthrough spec.
- Checks when built: headless tests from the walkthrough spec; corner tests in
  `tests/title_bar/` for square tab bottoms and fillet geometry on both sides with the
  status bar on and off; clippy; fmt; the manual pass from the spec recorded in
  `docs/manual-verification.md`. On build, update `docs/specs/window-shell.md` and
  `docs/specs/snippets-and-keys.md` to match.

## Rules for every phase

- No colour literal in Rust code. No new dependency and no new config key except
  `ui.sidebar_side` in Phase 3.
- Fixed shell sizes from the design do not change.
- Every shown word goes to `src/ui/strings.rs`.
- The keyboard stays with the terminal outside popups and fields.
- A phase is done when its checks pass and the window builds. I report what I ran and what
  I could not check by eye.
