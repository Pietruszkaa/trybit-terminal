Summary: where to look in the code: one row per module, with its responsibility and its details file.

# Code map

The tree is one package with a library and three binaries. Dependencies flow one way:
`app` → `session`, `mux`; `session` → `emulator`, `pty`; `render` is called by `app` and
knows nothing about sessions or layout.

| Module | Responsibility | Depends on | Details |
|---|---|---|---|
| `src/main.rs` | Arguments, then the window. Nothing else. | `app` | none |
| `src/app/mod.rs` | The event loop: window, keys, shortcuts, wiring, session save and restore. | `session`, `session_store`, `mux`, `render` | `docs/modules/app.md` |
| `src/app/chrome.rs` | Which edge of the window a pointer is on, and the direction to resize in. | `winit` | `docs/specs/window-shell.md` |
| `src/app/compose.rs` | The panes of the active tab as one cell grid. | `emulator`, `mux` | `docs/modules/app.md` |
| `src/app/latency.rs` | The input-latency probe, off unless a variable names a file. | nothing | `docs/modules/app.md` |
| `src/app/present.rs` | `wp_presentation` feedback for our own surface, only while the probe is on. | `wayland-client`, `wayland-protocols` | `docs/modules/app.md` |
| `src/app/walkthrough.rs` | The demo state shown while the walkthrough runs, and the switch back to real sessions. | `app`, `ui` | `docs/specs/walkthrough.md` |
| `src/clipboard.rs` | Clipboard text copy and paste through the desktop protocol. | `arboard` | `docs/specs/window-shell.md` |
| `src/keys.rs` | Key chords, defaults and action names. | nothing | `docs/specs/snippets-and-keys.md` |
| `src/ssh_config.rs` | Reads `~/.ssh/config`, follows `Include` files and resolves hosts through `ssh -G`. | nothing | `docs/specs/profiles-and-ssh.md` |
| `src/lib.rs` | Library root: exports the modules used by the binaries and tests. | all modules | none |
| `src/colour.rs` | The program's only colour type: hex, blends. | nothing | `docs/modules/config-and-theme.md` |
| `src/links.rs` | Finds HTTP/HTTPS URLs in a row and opens them with `xdg-open`. | nothing | `docs/specs/window-shell.md` |
| `src/config/mod.rs` | The TOML config: defaults, validation, first-run file, SSH argument list. | `theme`, `serde`, `toml` | `docs/modules/config-and-theme.md` |
| `src/private_file.rs` | Private config, session and export writes: owner-only files and new-file exports. | nothing | none |
| `src/profile/mod.rs` | Profile look overrides, their resolution over the config, and the launcher's search score. | `config` | `docs/specs/profiles-and-ssh.md` |
| `src/ssh/mod.rs` | Host key refusal recognition and the askpass environment for the SSH child. | `config`, `secrets` | `docs/specs/profiles-and-ssh.md` |
| `src/secrets/mod.rs` | The redacted `Secret` type, the keyring through `secret-tool`, and the askpass helper core. | nothing | `docs/specs/profiles-and-ssh.md` |
| `src/bin/trybit-terminal-askpass.rs` | The helper `ssh` runs for a keyring password; prints only the value. | `secrets` | `docs/specs/profiles-and-ssh.md` |
| `src/config/watch.rs` | Wakes the app when the config or theme file changes. | nothing | `docs/modules/config-and-theme.md` |
| `src/ui/mod.rs` | The window shell: title bar, sidebar, status bar, settings and popups. | `theme`, `egui` | `docs/specs/window-shell.md` |
| `src/ui/shell.rs` | The one egui context: events in, one frame of widgets, shapes drawn into the grid's render pass. | `egui`, `egui-winit`, `egui-wgpu`, `winit` | `docs/specs/window-shell.md` |
| `src/ui/layout.rs` | The bar's band in pixels and the rows the terminal keeps below it. | nothing | `docs/specs/window-shell.md` |
| `src/ui/style.rs` | The theme's tokens as egui visuals, and the shared list-row drawing. | `egui`, `theme` | `docs/specs/window-shell.md` |
| `src/ui/walkthrough/` | The walkthrough mode: data-driven topics and steps (`model.rs`), built-in demo config (`demo.rs`), and the guide card, scrim, live regions and marks (`mod.rs`). | `egui`, `theme`, `config` | `docs/specs/walkthrough.md` |
| `src/ui/context_menu.rs` | The terminal's right-press menu. | `egui`, `theme` | `docs/specs/window-shell.md` |
| `src/ui/corners.rs` | Corner fillets over the bands and the grid. | `egui`, `theme` | `docs/specs/material-ui.md` |
| `src/ui/controls/` | Shared buttons, fields, choices, frames, rows, snackbar and list painting. | `egui`, `theme` | `docs/specs/material-ui.md` |
| `src/ui/material/` | Material roles, elevation, motion, shape, spacing and type scale. | `egui`, `theme` | `docs/specs/material-ui.md` |
| `src/ui/palette.rs` | The search list over every window action. | `egui`, `theme`, `keys` | `docs/specs/window-shell.md` |
| `src/ui/profile_form/` | The new and edit profile popup, its layout, validation and credential fields. | `egui`, `theme`, `config` | `docs/specs/profiles-and-ssh.md` |
| `src/ui/profile_menu.rs` | The right-press menu on a profile tile. | `egui`, `theme` | `docs/specs/window-shell.md` |
| `src/ui/session_notice.rs` | The startup notice for a session file that could not be restored. | `egui`, `theme` | `docs/modules/session_store.md` |
| `src/ui/settings.rs` | The settings panel: pages, search, key capture and edits. | `egui`, `theme`, `config` | `docs/specs/window-shell.md` |
| `src/ui/sidebar.rs` | The profile rail, its tiles, names and hover motion. | `egui`, `theme`, `config` | `docs/specs/window-shell.md` |
| `src/ui/snippet_form.rs` | The new and edit snippet popup. | `egui`, `theme`, `config` | `docs/specs/snippets-and-keys.md` |
| `src/ui/snippet_list.rs` | The snippet list opened from the snippets tile. | `egui`, `theme` | `docs/specs/snippets-and-keys.md` |
| `src/ui/snippet_palette.rs` | The search list over the snippets that run in the active profile. | `egui`, `theme` | `docs/specs/snippets-and-keys.md` |
| `src/ui/switcher.rs` | The tab switcher shown while `Ctrl+Tab` walks the tabs. | `egui`, `theme` | `docs/specs/window-shell.md` |
| `src/ui/title_bar/` | The logo dots, the tabs, drag reorder, the close cross, the new-tab button, and the bar and tab menus. | `egui`, `theme` | `docs/specs/window-shell.md` |
| `src/ui/tab_menu.rs` | A tab's right-click menu and rename popup. | `egui`, `theme` | `docs/specs/window-shell.md` |
| `src/font.rs` | The face the binary brings with it, and the database both layers ask. | `fontdb` | `docs/specs/window-shell.md` |
| `src/ui/icons.rs` | The interface icons, as strokes on Lucide's 24 unit grid. | `egui` | `docs/decisions/0009-lucide-icons.md` |
| `src/ui/status_bar.rs` | The bottom band: the machine's numbers, and the progress line. | `egui`, `stats`, `config`, `theme` | `docs/specs/window-shell.md` |
| `src/ui/strings.rs` | Every user-facing string, in one place. | nothing | `docs/specs/window-shell.md` |
| `src/stats/mod.rs` | The machine's own numbers from `/proc` and `statvfs`, sampled once a second. | `libc` | `docs/specs/window-shell.md` |
| `src/theme/mod.rs` | The colour tokens, the built-in themes, the ANSI table. | `colour`, `serde`, `toml` | `docs/modules/config-and-theme.md` |
| `src/emulator/mod.rs` | The only place that names a `wezterm-term` type. | upstream | `docs/modules/emulator.md` |
| `src/session/mod.rs` | One pane's terminal: pty, emulator and the reader thread. | `emulator`, `pty` | `docs/modules/session.md` |
| `src/session_store/mod.rs` | The session file: snapshot, validation and restore into a `Mux`. | `mux`, `serde`, `toml` | `docs/modules/session_store.md` |
| `src/pty/mod.rs` | Spawning, resizing, reading and writing a child on `portable-pty`. | `portable-pty` | `docs/modules/session.md` |
| `src/mux/mod.rs` | Tabs, names, pins, the split tree and the rectangles it produces. | nothing | `docs/modules/mux.md` |
| `src/render/mod.rs` | The window surface and one frame: the grid below the bar, then the shell, in one submit. | `wgpu`, `winit`, `ui` | `docs/modules/render.md` |
| `src/render/painter.rs` | Glyphs, colours, quads: the drawing work. | `wgpu` | `docs/modules/render.md` |
| `src/render/offscreen.rs` | A frame with no window, as pixels and a PNG. | `wgpu`, `png` | `docs/modules/render.md` |
| `src/render/atlas.rs` | The glyph atlas, upright and slanted. | `swash` | `docs/modules/render.md` |
| `src/bin/grid-spike.rs` | The measuring tool: frames, timings, a PNG. | the library | `docs/perf/README.md` |
| `src/bin/fixtures.rs` | The phase 2 check: fixtures in, screens out. | `emulator` | `tests/fixtures.rs` |
| `examples/type_keys.rs` | The latency harness's injector, through KWin's fake input. | nothing | `docs/perf/input-latency-method.md` |

## Entry points

- The product starts at `src/main.rs` → `app::run` → `App::resumed`.
- A pane starts at `Session::spawn`, which starts `Pty::spawn` and the reader thread.
- A frame starts at `App::draw`, which calls `compose` and then `Renderer::render`.

## Where to look

- "Why does a key not reach the shell?" → `src/app/mod.rs` (`translate`, `on_key`),
  then `src/emulator/mod.rs` (`key_down`).
- "Why is the screen empty?" → the reader thread in `src/session/mod.rs`, then
  `src/app/mod.rs` (`user_event`, `draw`).
- "Why is the layout wrong?" → `src/mux/mod.rs` (`rects`, `divide`).
- "Why does a pixel look wrong?" → `src/render/painter.rs`, then `src/render/atlas.rs`.
- "What is the performance claim?" → `docs/perf/README.md`.
- "Where does a colour come from?" → `assets/themes/*.toml`, then `src/theme/mod.rs`;
  a literal in the code is a test failure.
- "Why does the window not match my config?" → `src/config/mod.rs` (`load`), then the
  `config:` lines on stderr.
- "What should I check by hand?" → `docs/manual-verification.md`.
