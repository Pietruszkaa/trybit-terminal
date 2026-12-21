Summary: the event loop and the composition: which key does what, and how the tabs and panes become one cell grid.

# `app`

## Responsibility

Owns the window, the renderer, the tabs, and the sessions behind the panes. Turns keys
into shortcuts or into bytes for the shell, and keeps every pty the size of its pane.

## Keys

The window's own chords are the file's: `[keys]` holds one per action (`new_tab`,
`close_pane`, `split_horizontal`, `split_vertical`, `focus_left`, `focus_right`,
`focus_up`, `focus_down`, `copy`, `paste`, `sidebar`, `settings` and `palette`),
each a `Ctrl+Shift+letter` until the file or the settings panel's Keybinds group names
another; the four focus actions default to `Ctrl+Shift+Alt` with an arrow. The palette's
chord opens a search list over every window action; a chosen row runs the same function
its key, tile or menu row runs. A snippet chord picks the snippet whose pins match the
focused tab's profile, or a global snippet with no pins. Escape closes every shell popup,
including the profile and snippet forms. A chord no action holds falls through to the
program.
`Ctrl+Shift+Left / Right` resizes the split that holds the focused pane and `Ctrl+Tab` /
`Ctrl+Shift+Tab` walk the tabs with the switcher shown until Ctrl is let go; neither is in
the table. The snippet-group chord opens the snippet palette for the active profile.
Pointer moves over links set a hand cursor, and a click opens a link when the configured
modifiers match; `xdg-open` receives the URL as one argument. The cursor blink uses a
`WaitUntil` control flow and redraws only while a cursor is visible. The four focus actions move the focus to the
pane next in that direction. A left press on a pane also gives it the focus, before the
press selects text in it (`layout::pane_at` finds the pane under the pointer). `Shift`
with `PageUp` and `PageDown` moves the view over the scrollback by a
page, and `Shift+End` puts it back on the newest line; the wheel over the grid does the
same, three lines a notch. A key, a paste or a snippet sent to the program puts the view
back on the newest line. Anything else is encoded by the emulator and written to the
focused pane's pty.

## Composition

`compose` takes the layout, the grid size, the two colours and one `PaneView` per pane,
and returns the cells the renderer draws. `compose_with_cursor` takes the cursor shape;
`compose_with_cursor_into` writes into caller-owned `screen` and `scratch` buffers so the
draw path reuses cell grids across frames. A bar or underline cursor marks the cell
instead of reversing it:

1. every pane of the active tab is copied into its rectangle;
2. any cell of the pane area that no pane covers is a divider, painted halfway between
   the two colours;
3. the cursor of the focused pane is drawn as a reversed cell (block) or marked with
   the cursor colour (bar or underline); blinking hides it on the off phase.

The tab bar, sidebar and status bar are drawn by the egui shell around this grid, not
inside `compose`.

This is pure, so `tests/compose.rs` tests it and writes a picture with no window. `App`
keeps the reusable `screen` and `pane_scratch` buffers; rare paths keep the allocating
wrappers.

## Saved sessions

At startup the window is created and its session panes start first, then the renderer
and shell are built and the first frame draws the tab bar, rail, status band and grid.
The installed font families for the settings panel's font chooser are loaded after that
first frame (`Shell::load_families`), so the database walk does not delay it. When
`ui.onboarding` is true, the first-run walkthrough opens after one normal frame: the real
state is snapshotted, the window runs the built-in demo config in `src/ui/walkthrough/`,
and closing with `×` or `Finish` restores the snapshot and writes false to the config.
`Open walkthrough` from Settings starts the same mode fresh without changing the key.
All walkthrough state, writes and session saves are guarded in `src/app/walkthrough.rs`;
the real panes keep running during the mode.

The window is saved in `session.toml` beside the config file when the app exits and read
back on the next start when `ui.restore_session` is true. The file holds the tabs in
order, each split tree and ratio, the active tab, the focused pane, custom tab names,
pinned tabs, each pane's profile name and plain-shell working directory, and scrollback
text. Restored plain shell panes start in their saved directory when it can be read;
profile panes start their profile again, and a missing profile falls back to a plain
shell. Closing the last pane or tab on purpose sets `session_cleared`, so its session
file is removed instead of reopening the closed window; closing the window saves it.
With the switch off no file is read or written, and the old file is removed. A malformed
file is reported, the app opens one plain tab, and a startup notice (`src/ui/session_notice.rs`)
lets the user delete the broken file or keep it; keeping it stops the exit save from
overwriting it. See `docs/modules/session_store.md`.

## When a shell ends

`user_event` polls every session and reads its exit code. A pane whose child has ended
is closed unless `keeps_pane` keeps it for a profile tab: its session is dropped (which
kills and joins), `mux.close_pane` removes it, the ptys are resized to the new layout,
and the frame is redrawn. The focus moves only when the closed pane had it. If it was
the last pane of the last tab, the window closes and the process exits 0.

## The latency probe

`latency.rs` records five instants per key press: the key from the window system, the
child's answer reaching the emulator, our drawing of the frame being recorded (called by
`Renderer::render_marked`, which is why `render` takes that form), the frame being
handed to the compositor, and the compositor's own word on when it was shown.
`TRYBIT_TERMINAL_LATENCY_LOG=<path>` turns it on and it appends one line per press to
that file. Without the variable it is three branches per key. It is a measurement, not
a feature, so it has no config key.

## The frame and resize probes

Two more switches print instead of recording a file, and both are off unless named:

- `TRYBIT_FRAME_TIMING=1` prints one line per frame: the window's size, the surface's size
  and the milliseconds from the first shape to the frame being handed over.
- `TRYBIT_RESIZE_LOG=1` prints every resize the window hears, with how long it was after
  the last one, and then the frame it drew: its cost, how old the last resize was, and how
  long the desk took to show it (`shown`). It is how a slow resize is told apart from a
  slow frame: a frame whose cost is small and whose `shown` is large was drawn on time and
  shown late. This probe also binds `wp_presentation`, and it waits up to 20 ms for the
  desk's word, which makes each frame slower while it runs.

The probe prefix is `TRYBIT_`, while every setting in the config file uses
`TRYBIT_TERMINAL_` (ADR 0003): a probe is not a setting and never appears in the file.

`present.rs` supplies the fifth instant and runs only while the probe is on. It binds
`wp_presentation` on the connection that owns our surface, asks for feedback just before
the frame is committed, and reads the `presented` timestamp on `CLOCK_MONOTONIC`, which
is the clock the probe started on. It needs the surface, which `winit` does not expose, so
the build uses the vendored copy in `vendor/winit` whose one added accessor is
`WindowExtWayland::wayland_surface()`.

The recorded drawing instant is there to be compared with upstream's own log, which stops
there; the `presented` instant is the one the 2-frame limit is scored on. Both halves of
the input-latency budget are read against that: see `docs/perf/input-latency-method.md`.

## Invariants

- The grid is `window pixels / cell size`, and every pane's pty is resized to its own
  rectangle whenever the layout or the window changes.
- The loop waits when nothing happens: a frame is requested by a key, a layout change or
  a chunk from a reader thread, never by a timer.
- One renderer, one surface, one cell grid.
- `Shell` skips a quiet frame when a hash of its borrowed inputs, including the stats
  generation, matches the previous frame; `invalidate()` clears the hash.
- `config` stays the file's values. The window draws with the resolved look: the
  focused tab's profile theme and font over `config`. `refresh_look` applies it from
  `relayout`, and a font that does not build restores the previous view values.
- `Drop for App` drops the renderer before the window. The other order segfaults on
  Wayland, which is how the app's first exit check failed.

## Pitfalls

- A shortcut that changes the layout must call `relayout`, which resizes the ptys and
  asks for a frame. A pane whose pty was not resized draws at the old size.
- Changing the focused tab or closing a tab calls `relayout`, which is also what
  brings the new profile's look into force. A profile's password entry adds only the
  askpass environment to the child; the secret stays in the keyring.
- `App::draw` fills reusable `screen` and `pane_scratch` buffers through
  `Session::fill_cells` and `compose_with_cursor_into`. `selection_text`, export and the
  mouse-press path still use the allocating `compose()` wrappers.
- The tab title is the custom name when one is set, else the name of the profile the
  tab was opened with, else `user@host`. The pane's escape-sequence title is not used.
  A pinned tab refuses close requests through `Mux::close_focused_requested` and
  `Mux::tab_is_pinned`.
- A dead pane is still in `sessions`, so `compose` draws the words `Session::say` wrote
  into it. A key or a press in it calls `reconnect`, which replaces the session, not the
  pane. The pane of a profile that starts a command is never kept.
