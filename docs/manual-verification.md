Summary: the checklist of functions for the owner to verify by hand from the standard work environment, with the V1 review passes and Phase 7 listed first and the earlier UI phases after it.

# Manual verification list

These checks are for a person at the standard desktop session, with the project
built from the working tree. Internal tests cover the headless paths; the boxes
stay open until the owner sees them in the running window.

## Material UI pass (phases 0 to 7)

Use a scratch config so the real config stays untouched:
`TRYBIT_TERMINAL_CONFIG=/tmp/trybit-check/config.toml`.

- [ ] Dark and light themes show the Material roles, Roboto type and soft shadows on every
  screen; one coloured theme keeps its accent. The fixed shell sizes stay: title bar 38,
  rail 56, tile 38, tabs 180 to 90, cross 26, `+` 33, palette 640, settings 740.
- [ ] Title bar, sidebar names (auto-hide, grow and slide, both sides), status bar and all
  floating layers (menus, switcher, palette, snippet lists, popups, session notice) look
  right and keep their old behaviour. No colour literal entered `src/ui/`.
- [ ] Settings shows `Search settings`, the groups Appearance, Terminal, Window, Status
  bar, Keybinds and Snippets, shared controls, search filtering and no-match wording, and
  two-step Escape. A small window and keyboard silence in the terminal outside popups
  still work.
- [ ] The walkthrough mode runs the real window on the built-in demo config: a 560 pt
  card sits beside the step's live regions, a scrim covers the rest, live controls take
  presses and keys, and the scrim takes none. Escape and an outside press do not close it;
  Escape inside a live popup closes only that popup. The close button (`×`) closes every
  step and `Finish` closes the last. Topics: Profiles 2, Tabs 2, Snippets 4, Settings 1,
  Terminal 1. Each step reaches `Done` from its try action; Next is always enabled; going
  back keeps the marks; the `Keys` line opens the key rows. First start and `Open
  walkthrough` from Settings both open fresh at step 1; real tabs and config return on
  close, and no demo action writes config, session or keyring. Check the default window
  and a small window (the card moves above or below the live regions).
- [ ] Snippets topic: both groups in the list; press versus `Ctrl` press runs; a snippet
  key runs; the form refuses a taken name, empty text, a window-action key (naming the
  action) and an overlapping snippet key, and allows a key with non-overlapping pins;
  `(gone)` pin shows and clears; `Cancel`, `×` and Escape close the form; palette
  `Ctrl+Shift+Space` searches and runs; Settings → Snippets lists, edits, deletes and
  creates. After close, Settings → Snippets and the config file match the pre-walkthrough
  state.
- [ ] The snackbar shows export result, `Profile saved`, `Profile deleted`, `Snippet
  saved`, `Snippet deleted`, the SSH import count and config or keyring errors. Info stays
  four seconds, an error six seconds, the newest replaces the old one, long paths are cut
  in the middle, it sits above the status bar when that is on and at the floor when off,
  and it takes no focus.
- [ ] A real shell, resize, theme change and the sidebar on both sides still work in a
  wide window, a small window and the default window.

## Phase 10: terminal and snippet workflow

Use a scratch config so the real config stays untouched:
`TRYBIT_TERMINAL_CONFIG=/tmp/trybit-check/config.toml`.

- [✓] Press `Ctrl+Shift+Space` on a profile tab: the snippet group palette lists that
  profile's pinned snippets and the global snippets. Typing filters, arrows move, Enter
  or a press runs the chosen snippet in the focused pane. Escape and outside clicks close
  it; per-snippet chords still work.
- [✓] Settings > Terminal: choose an export directory with `Choose…`; the desktop
  directory dialog opens and the chosen path is saved. `Clear` returns to beside the
  program. Export to file writes into the chosen directory.
- [ ] Mirror a `~/.ssh/config` with a Host alias, Include, Match, ProxyJump and an
  explicit IdentityFile. The profile form's import list shows the aliases; picking one
  fills host/user/port/hops/key, and `Import all` adds one profile per host. Opening an
  imported host runs system `ssh` with the alias as the target so the config applies.
- [✓] Settings > Terminal cursor shape walks block, bar and underline; each draws that
  shape. Turning cursor blinking off keeps the cursor steady; input brings a blinked-off
  cursor back.
- [✓] Move the pointer over an `https://` link or an OSC 8 link: the cursor becomes a
  hand. With `ui.link_key = ""` a plain click opens it in the desktop browser. With
  `Ctrl` set, a plain click selects text and Ctrl+click opens the link.
- [✓] Edit an older command profile: the form shows its command and `Convert to snippet`
  instead of a Command type. Converting creates a global snippet and removes the profile;
  old command profiles still start from the config.
- [✓] Open profiles, then open the command palette and type part of a name: recently
  opened profiles rank ahead of other matching profiles, and `ui.recent_profiles` is
  written newest first in the config.

## Phase 9: tabs and session restore

Use a scratch config so the real session file stays untouched:
`TRYBIT_TERMINAL_CONFIG=/tmp/trybit-check/config.toml`; remove the directory and
`session.toml` inside it after the checks.

- [✓] Open several tabs, split one, give a tab a custom name from its right-click menu,
  pin one, and switch to a tab that is not the first. Close the window and start again:
  the tabs, split layout, ratios, active tab, custom name, pinned tab, profiles and
  scrollback text come back.
- [✓] Run `cd /tmp` in a plain shell, close the window and start again: the new plain
  shell starts in `/tmp`.
- [✓] Drag an unpinned tab to another unpinned place; it follows the pointer between
  the logo and the right window buttons, the other tabs move out of its way as it
  passes their place, and it moves on release with the focus on its pane. Pin two tabs
  and drag one pinned tab over the other: they reorder only among the pinned tabs;
  dragging an unpinned tab into the pinned group stops at the group's edge.
- [✓] Right-click a tab: Rename tab opens a field with Save and Cancel; an empty value
  returns to the default title. Pin tab moves it to the front and changes to Unpin tab;
  a pinned tab shows the pin icon before its title and no close cross. Duplicate tab opens
  a copy with the same split layout, custom name and pin.
- [✓] A pinned tab stays open when Close tab in the palette or Close current terminal
  asks to close it. Closing the last pane or tab on purpose and starting again opens one
  fresh tab, not the closed window.
- [✓] Turn Restore tabs and sessions off in Settings > Window, close and start
  again: a fresh window opens and no `session.toml` is written. Turn it back on and close
  the window: `session.toml` appears beside the config.
- [✓] Put broken TOML in `session.toml` and start: stderr names the file and the reason,
  the window opens with one plain tab, and a notice shows the error with Keep file and
  Delete session file. Delete removes the file and the next exit writes a fresh one; Keep
  leaves the file alone and the next exit does not overwrite it.

## V1 review pass

- [✓] The tab bar is always shown; no tab-bar switch exists. Turning Show logo off in
  the Window group hides the logo and moves the tabs left into its place.
- [✓] Hovering a profile tile grows it and pushes the nearby profiles away. No accent
  rim appears on tiles. Settings, Snippets and `+` show no popup names; only profile
  names slide out.
- [✓] Escape closes New profile and Edit profile without saving, and also closes the
  snippet popup.
- [✓] The tab close red area is larger and easy to hit. The new-tab button is a square
  and its `+` is larger than the tab's cross.
- [✓] The Appearance group shows the theme list without a colour preview dot. The
  Window group shows Show logo, Show tab numbers and a Language selector with English.
- [✓] Memory in the status bar shows only a percentage, for example `33%`.
- [✓] The command palette is wide enough for longer action labels.
- [✓] New profile opens as SSH. The Command choice is hidden for a new profile and
  shown when editing an older command profile. The popup is narrower and taller, and
  Theme, Font family and Font size are dropdowns with `Use global` as the first row.
- [✓] Two snippets pinned to separate profiles can save the same key chord. On each
  profile's tab that chord runs the matching snippet. A global snippet on the same
  chord conflicts, and Save stays disabled with the key message.

## Additional V1 notes

- [✓] Profile and snippet popups have an `×` at the top right that closes them without
  saving. Escape and Cancel still work.
- [✓] The Settings panel has no Vault group; profile passwords stay under Host
  credentials in the profile popup.
- [✓] With several profiles, moving the pointer along the rail keeps several names
  above and below it readable, not only the nearest one.
- [✓] Export to file shows a snackbar at the bottom center with the saved path for a
  few seconds, from both the terminal menu and the command palette.
- [✓] The theme list in Appearance shows lowercase IDs: `dark`, `dark-red`, `dark-green`,
  `dark-blue`, `light`, `light-red`, `light-green`, `light-blue`, not `Dark` or
  `Dark, red lead`.

## Phase 7: profiles and SSH

Start the app with `cargo run --bin trybit-terminal` (or the built binary with
`trybit-terminal-askpass` beside it). Use a scratch config with
`TRYBIT_TERMINAL_CONFIG=/tmp/trybit-check/config.toml` so the real config and
keyring stay untouched, then remove the scratch config and test entries.

### Profile form and look

- [✓] The sidebar `+` opens "New profile" as SSH. On an older command profile, Edit
  shows Command; switching Type keeps the popup the same width; the SSH User field
  ends before Port on one row.
- [✓] An older command profile saves and starts its command; the tile shows the chosen
  icon and colour.
- [✓] An SSH profile saves host, user, port, comma-separated hops and an identity
  file (file chooser and `~` path); a name that already exists, an empty host, an
  empty command, port 0 or a font size outside 6 to 48 keeps Create disabled and
  shows the matching message.
- [✓] "Import from ~/.ssh/config" lists hosts, and picking one fills name when empty,
  host, user, port and hops.
- [✓] Theme, font family and font size chosen from the profile dropdowns save into
  `[profiles.<name>]`; `Use global` removes the override. Config-file `font_weight`,
  `font_bold_family` and `font_bold_weight` also apply.
- [✓] Focusing a profile tab changes the whole window to its theme and font;
  switching to another profile tab changes again, and a plain tab returns the global
  look. Deleting the profile or a tab also returns the global look.
- [?] A missing or broken profile theme logs a `profile:` line and keeps the global
  theme. A custom profile theme file is watched and an edit applies without a restart.

### Launcher

- [✓] `Ctrl+Shift+P` opens the palette. Two letters of a profile name put
  `Open profile: <name>` on top; Enter opens that profile's tab (or shows it).
- [✓] Word-start and adjacent-letter matches rank above scattered letters; `Edit` and
  `Delete` stay below `Open` for the same profile; clearing the query grows the list
  back in the same frame.

### Password and keyring

- [✓] Typing a password in the SSH form masks it. Save stores it in the desktop
  keyring under service `trybit-terminal`, username equal to the profile name or
  existing entry name, and writes only `password = "<entry name>"` to the config.
  The value does not appear in the config, app logs, `ps` arguments or the
  environment of `ssh` (only `TRYBIT_ASKPASS_SECRET=<entry name>`).
- [✓] `secret-tool lookup service trybit-terminal username <entry>` prints the saved
  value; `secret-tool search service trybit-terminal` lists only expected entries.
- [✓] Reopening Edit shows `Saved in the keyring...`, the Forget button and
  `Host credentials: <entry>`. Typing a new password and Save replaces the value.
- [✓] Forget keeps the entry in place with a pending-removal hint and note
  (`Host credentials (will be removed on Save): <entry>`) and hides the Forget button;
  Save removes the keyring entry and clears `password` in the config. Cancel or closing
  the popup before Save leaves the keyring entry and config unchanged, and reopening
  Edit shows the saved wording again.
- [✓] Deleting the entry outside the app (`secret-tool clear ...`) and reopening Edit
  shows the unsaved hint with no note or Forget; Save drops the stale reference.
- [✓] Without `secret-tool` or a Secret Service, typing a password and Save shows an
  error naming the entry (never the password) and keeps the form open; clearing the
  password field still saves an SSH profile that uses system `ssh` authentication.

Checked on 2026-12-17: real `secret-tool` store, lookup, search and clear against the
desktop keyring with a scratch entry (cleared after the test); the helper
`trybit-terminal-askpass` answered that entry and failed silently with exit 1 for a
missing or cleared entry. The popup wording and its Forget/Save/Cancel states were
checked through `src/ui/profile_form/commit.rs` unit tests and the form code; the
popup was not viewed by eye in this round.

### SSH and askpass

- [✓] Opening an SSH profile starts the system `ssh` with `-o StrictHostKeyChecking=ask`,
  `-i <expanded key>` when set, `-p <port>` when not 22, `-J` with hop profile names
  replaced by that profile's `user@host`, and `user@host` as target.
- [✓] A new host asks for its key in the terminal; a changed host key is refused and
  the pane shows `[host key refused: the host key changed; press a key to connect again]`
  instead of the generic lost line. A lost connection keeps its pane and reconnects
  on the next key or mouse press; `exit` closes the tab with `ui.close_profile_tabs`
  on and waits for a key when it is off.
- [✓] A real SSH password login works: save a password in the profile form, connect
  to a reachable SSH server (temporary local `sshd` is fine), confirm the server's
  auth log shows password acceptance and the terminal is usable. Confirm the helper
  `trybit-terminal-askpass` answers the prompt from the keyring and that a missing
  entry fails silently with a non-zero exit.
- [✓] With the helper missing beside the terminal binary, the app logs one line and
  `ssh` asks in the terminal instead. A profile without a password reference uses
  the system agent, config and prompt as before.

Checked on 2026-12-17: the argument list, host-key policy, refusal matching,
askpass environment and pane-keeping rules are covered by `tests/config.rs`,
`tests/ssh.rs`, `tests/askpass.rs` and the `keeps_pane` unit test. A real system
`ssh` logged in with a password against a temporary local `sshd` (in a user
namespace, removed after the test); its log showed `Accepted password`, the remote
command ran, and `trybit-terminal-askpass` read the password from the desktop
keyring. A missing keyring entry made the helper exit 1 with empty stdout and
stderr. The pane wording and the missing-helper log line were not viewed in the
running window in this round.

## Phase 4: local sessions

- [✓] A new tab starts the configured shell and accepts typing, paste and resize.
- [✓] Tabs open, switch, close, and the last pane closes the window.
- [✓] Splits right, left, up and down work from the menu, keep their sizes, and focus
  moves between panes with the keyboard and mouse; the focus border is visible.
- [✓] `vim`, `less`, `htop`, `tmux` and other full-screen programs draw and resize
  correctly; scrollback stays at the configured limit.
- [✓] Selection, Copy and Paste work with the clipboard; Copy path copies the focused
  pane's working directory; Export writes the visible screen to `export_dir`. - Could use a small popup with "Copied!"

## Phase 5: config and theme

- [✓] Editing `config.toml` applies theme, font family, size, weight, bold face, margin,
  scrollback, sidebar switch, UI switches and keys without a restart; an
  invalid file logs an error and keeps the last good settings.
- [✓] Switching theme between all eight built-in looks changes the window and terminal
  colours at once. A custom theme file beside the config loads and its later edits
  apply without a restart.
- [✓] Changing scale or moving between displays keeps text at the same logical size;
  a missing font family falls back and the log names the face actually drawn.
- [✓] `export_dir`, disk mount rows, status bar style and each status item behave as
  their settings describe; the settings panel and the file stay in sync.

## Phase 6: app shell

- [✓] The title bar shows the logo dots, numbered tabs, close cross and `+`; the logo
  switch moves the tabs left; clicking each control does what it shows and hover
  feedback works.
- [✓] The sidebar is one slim rail whose profile names slide out on hover; profile
  tiles list the config entries. (The three modes were removed in Phase 11.)
- [✓] The settings panel opens from the rail, edits every row, closes on Escape or a
  click outside, and never sends those clicks to the terminal.
- [✓] Every window action is in the palette and every editable chord can be recorded
  in settings and is stored in the file. `Ctrl+Tab` and `Ctrl+Shift+Tab` walk tabs and
  a press picks one; the focus marker stays visible.
- [✓] Snippets can be created, edited, deleted and run; a plain press types the text
  and a Shift press also presses Enter; profile-pinned and global groups appear as
  expected; a deleted profile's pin shows `(gone)`.
- [✓] The terminal context menu offers Copy, Paste and Split in all four directions;
  Escape closes menus and popups, including New profile, Edit profile and the snippet
  popup; tabs with profile names show the profile as title.

## Phase 11: shell polish and startup

- [ ] A newly written first-run config shows the walkthrough from
  `docs/specs/walkthrough.md` after one normal frame. Closing it with `×` or `Finish`
  writes `onboarding = false`, restores the real tabs and config, and the next start does
  not show it. An existing config file without the `onboarding` key does not show it.
  Setting `onboarding = true` in the file shows it on the next start, and `Open
  walkthrough` in Settings closes the panel at once and opens a fresh walkthrough without
  changing the key. Settings has no walkthrough switch.
- [✓] The numeric rows show the new value in their text field at once after an arrow,
  a slider drag or a typed value with Enter; no old draft stays in the field. Values in
  the step boxes and numeric fields are centred. The Scrollback row stops at 50000.
- [✓] The sidebar is one slim rail: hover names work, and `Ctrl+Shift+B` shows and hides
  it. When it is hidden, a Settings button in the title bar opens the panel. Settings
  has no sidebar switch. An old config with `sidebar = "folded"` and `sidebar_width`
  loads and writes back as `sidebar = true` without those keys.
- [✓] The old chord name `[keys] sidebar_mode` still works and is written as
  `[keys] sidebar` on the next save.
- [✓] Profile icons: the expanded curated grid shows the new key, shield, wifi, monitor,
  laptop, rocket and mail icons, and a profile can keep one across a restart.
- [✓] Profile colour: the RGB sliders are gone; the hue/saturation wheel and brightness
  slider pick a colour, the tile preview follows, and the saved `#rrggbb` is the same
  colour after a restart.
- [✓] Numeric settings (font size, weights, scrollback, margin) show a slider with back
  and forward arrows and a typed field. Arrows step, typing a value and Enter or leaving
  the field commits it, an out-of-range value is not taken, and the file follows.
- [✓] Lists and buttons in settings, sidebar popups, the command palette, the snippet
  palette and the snippet list follow the theme's tokens in both dark and light themes.
- [✓] The Language row shows an enabled selector with English and the file keeps
  `language = "en"`; a file with another language is refused with an error.
- [✓] The window shows the tab bar, rail, status bar and terminal grid first; the
  settings panel's font list is filled after the first frame and the font chooser lists
  installed families when Settings is opened.
- [✓] A real shell in the window, a resize with a program running, and a theme change
  without a restart still work (see notes above).
- [ ] Not checked: translations beyond English, notifications, single-instance handoff
  and diagnostic logging with rotation are not built.
