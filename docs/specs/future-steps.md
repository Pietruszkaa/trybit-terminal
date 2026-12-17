Summary: the remaining TryBit Terminal work after the V1 pass, ordered into phases by priority, including missing charter items and ideas from the owner's notices list.

# Future steps

This file holds work that is not in the V1 build. The phases below are ordered by
importance. Phase 11 comes next; the custom theme and image work waits until after the
V1 release.

## Missing from the plan

Some items were promised in `docs/charter.md`, named in the module map or requested in
the owner's notes but had no phase line and no release-note entry:

- Session and layout restore. The charter promises a layout that survives a reboot,
  and the module map gave `src/mux/` a saved layout. V1 kept tabs and splits only in
  memory and did not list the gap; Phase 9 adds `src/session_store/` and `session.toml`.
- Link opening. The owner's notices list asks for an optional required key to open
  links.
- Images. The emulation parser is upstream's, but the adapter has no image host or
  renderer, so an image protocol produces no picture.
- Zoom, notifications, single-instance handoff and diagnostic logging. These appear in
  the charter's module map or feature intent, but the V1 build has none of them.
- Docker manager. It was named at the start of development and asked for again in the
  owner's notes, but had no phase. Phase 14 covers it after V1.
- Windows build. The charter says Windows comes later and V1 is Linux only, but there
  was no phase for it. Phase 15 covers the platform work after V1.

## Phase 9: tabs and session restore (done)

This phase closes the largest V1 gap and the tab workflow requests. It is on the
working tree; see `docs/modules/mux.md`, `docs/modules/session_store.md` and
`docs/specs/window-shell.md`.

- Save open tabs, splits, the active tab and each pane's profile name between app
  sessions, and restore them on the next start. Restore scrollback text where the
  emulator exposes it. Plain shells start again in their saved working directory when
  the directory can be read.
- Rearrange tabs by dragging. Pinned tabs move to the front, stay open when Close or
  Close current terminal asks to close them, and can be reordered only among other
  pinned tabs.
- Right-click a tab for a context menu: change the tab name to a custom name, pin or
  unpin the tab, and duplicate the tab with its split layout.
- Keep the custom tab name in the saved session when the tab is restored.

## Phase 10: terminal and snippet workflow (done)

This phase adds the snippet group palette, system export directory chooser, full SSH
config import, cursor shape and blink settings, link opening with an optional modifier,
command-profile migration and recent profiles in the palette. See
`docs/specs/config-and-theme.md`, `docs/specs/snippets-and-keys.md`,
`docs/specs/profiles-and-ssh.md` and `docs/specs/window-shell.md`.

- Snippet groups: one key chord opens a palette-like list of the snippets in a group
  for the active profile. A press runs the chosen snippet. Keep the existing
  per-snippet chords and profile pins.
- Export directory chosen through the system file dialog instead of typing a path in
  settings.
- Overhaul `~/.ssh/config` import to use the system ssh resources. Keep jump chains,
  IdentityFile, keys and agent settings, Include and Match rules and host aliases, so
  an imported host behind a jump host connects through it with its own key. Import
  every host at once instead of one from the form.
- Cursor shape setting: block, vertical bar or underline. Add a cursor blinking switch
  with a default on setting, both stored in the config.
- Optional required key for opening links. The default is no required key. The
  terminal detects URLs over the pointer and opens them through the desktop.
- Finish the command-profile retirement. Old command profiles show a migration path to
  a snippet; the Command choice is gone from the profile form while old configs still
  load and start.
- Recent profiles in the command palette, ranked beside the config profiles.

## Phase 11: shell polish and startup (done)

Done on 2026-12-17; see `docs/specs/window-shell.md` and
`docs/specs/config-and-theme.md`.

- Stylized lists and buttons across the settings panel, sidebar popups, palette and
  snippet list, following the same theme tokens (`src/ui/style.rs`).
- Removed the unfolded and dynamic sidebar modes: one slim rail whose names slide out
  on hover. `ui.sidebar` is now the on/off switch, `Ctrl+Shift+B` toggles it, the old
  mode words and `ui.sidebar_width` are read and migrated, `[keys] sidebar_mode` is read
  as `[keys] sidebar`, and the unfold grip is gone.
- More profile icons in the curated Lucide set (key, shield, wifi, monitor, laptop,
  rocket, mail, for 22 in all).
- Circular hue/saturation wheel with a brightness slider in the profile popup instead
  of the three RGB sliders.
- Numeric settings use a slider with back and forward arrows and an editable field.
- First-run onboarding walkthrough under `ui.onboarding`, shown once and written false
  when dismissed.
- The first frame shows the bar, rail, status band and grid; the settings font list is
  loaded after the first frame (`Shell::load_families`).
- Language is a validated config key (`language = "en"`) with an enabled selector;
  English is the only entry. Translations, notifications, single-instance handoff and
  diagnostic logging with rotation remain open after V1.

## Phase 12: custom themes and app icon (after V1 release)

- Theme editor for colours, corner rounding, UI element borders and the terminal grid
  background. A new custom theme starts from the dark defaults.
- Logo colours are editable for a custom theme. Built-in themes keep their bundled
  logo colours.
- App icon changes with the active theme.

## Phase 13: images and detached windows (after V1 release)

- Image engine: connect the emulator's image protocol to a host in the adapter and
  draw images in the grid with size limits.
- Detaching tabs, splits or grids into separate windows, with the window state saved
  in the session.

## Phase 14: Docker manager (after V1 release)

- A Docker manager through the system Docker CLI or socket: list containers and images,
  start, stop, restart and remove containers, show logs and open a terminal in a
  container. Keep credentials and daemon setup in Docker, not in the config. Details
  still need design.

## Phase 15: Windows build (after V1 release)

- Port windowing, shell rendering, pty sessions, askpass and keyring access, packaging
  and desktop integration to Windows. Linux stays the primary V1 platform; macOS
  remains separate work.

## SSH keys, profiles and fonts

These items remain after the phases above:

- SSH keys kept in the terminal: make an Ed25519 key in a passphrase-protected file
  under the config directory, keep the passphrase in the desktop secret service, and
  pass the key to `ssh` through `SSH_AUTH_SOCK` or `-i`.
- Secure export of those keys: one file encrypted with a long password through `age`
  with scrypt, with plain-text decrypt instructions beside it. Nothing is written
  unencrypted.
- SSH port forwards, and a jump host picked from a list of the config's SSH profiles
  rather than typed by name.
- Font downloader for Nerd Fonts: fetch one family to `~/.local/share/fonts/trybit/`,
  check the archive hash, and add it without a restart.
- A bold family of its own beside the bold weight, when a family's bold cut is a
  separate face.

## Settings and limits

- Zoom for the focused pane, and close guards for programs that ask before they quit.
- Free text where the keyboard is worth taking: a font file path, and other path
  values that do not have a picker yet.
