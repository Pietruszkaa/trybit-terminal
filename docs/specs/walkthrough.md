Summary: the design of the walkthrough mode: the real window runs a built-in demo config while a guide card leads the user through live controls, with a longer topic for snippets and a plain data list that makes new topics easy to add.

# Walkthrough mode

Status: built, 2026-12-20. It replaces the practice card in
`docs/specs/material-ui.md` ("Onboarding with simulated actions") and the walkthrough
text in `docs/specs/window-shell.md`. The code is in `src/ui/walkthrough/`
(`model.rs` topics and steps, `demo.rs` built-in demo config, `mod.rs` card and runner)
and `src/app/walkthrough.rs` (snapshot, restore and session save); the headless tests are
in `tests/walkthrough.rs`.

## Intent

The walkthrough shows painted copies of controls in a card. The user can click the copies,
but learns nothing about the real window, and the card breaks when it is opened again from
Settings. The walkthrough becomes a real mode of the window. The window itself shows a
built-in demo config while the walkthrough is open, and a small guide card points at the
parts one at a time. The pointed part is live. The user tries the real controls and real
features on safe demo data. The user's own config, tabs and sessions stay untouched and
return when the walkthrough closes.

Snippets get the longest topic. They have the most options and are the easiest to confuse:
two lists, pins, the Ctrl press, keys, conflict rules and two places to edit.

## Goals

- The walkthrough runs on the real window, with the real controls, in a real shell.
- A built-in demo config holds demo profiles, demo snippets and sample terminal text. No
  SSH, no keyring, no network and no user file.
- A guide card points at one live part at a time. A live part takes input as usual; the
  rest of the window takes no input while the card is open.
- The walkthrough closes only with its close button (`×`) and with `Finish` on the last
  step. No outside press and no `Escape` close it.
- The walkthrough behaves the same on first start and on every later open from Settings.
- The Snippets topic explains every option with a live step.
- The topic and step list is plain data. A new feature gets a topic or a step by adding
  entries, strings and a target. The runner, card and restore stay the same.

## Non-goals

- No new config key and no new dependency. `ui.onboarding` stays the first-run switch.
- No change to what a feature does outside the walkthrough.
- No guided overlay on top of the user's own tabs and profiles. The demo config is the
  only source of data in the walkthrough.
- No second tutorial file and no tutorial data on disk. The demo config is built in.
- No change to the onboarding card frame, scrim colour or type styles in
  `docs/specs/material-ui.md`.

## Entering and leaving the mode

When the walkthrough opens, the app takes a snapshot of the real state, swaps the window
to the demo config, and starts at the first step of the first topic. When it closes, the
snapshot goes back.

- **First start:** the window draws one normal frame, then opens when `ui.onboarding` is
  true, as today.
- **From Settings:** `Open walkthrough` closes the Settings panel at once, with no slide,
  and opens the walkthrough on the same frame or the next. The old collision between the
  sliding panel and the card cannot happen.
- **Fresh each time:** each open starts at the first step with a fresh demo config. The
  second open is the same as the first.
- **Snapshot:** profiles, snippets, keys, the look settings (theme, fonts, language), the
  real tabs and their panes, the active tab, the split layout and the status bar state.
  The real panes keep running in the background while the window shows the demo panes;
  nothing is killed. Restore puts them back as they were.
- **No writes in the mode:** every change made in the walkthrough goes to the in-memory
  demo config. Nothing is written to the config file, the session file or the keyring.
  - A config or theme change from the file watcher that arrives while the walkthrough is
    open is held. The walkthrough keeps the config it started with. The latest real config
    applies at close.
  - Session save is suspended while the walkthrough is open. If the app closes during the
    walkthrough, it saves the snapshot's real tabs, never the demo tabs.
- **Closing:** the close button on every step and `Finish` on the last step leave the mode
  in the same way. `ui.onboarding` becomes false only when the walkthrough was the
  first-run one and it was closed in either way. A walkthrough opened from Settings
  changes no config key.

## Guide card

The card is the existing onboarding card: 560 pt wide, the extra-large corner, elevation
2, `scrim` backdrop and the shared type styles. It keeps the topic name, a title, the body
text, a progress line (`Step n of m`), a `Done` mark, the topic's key list and the
`Back`, `Next` or `Finish` buttons. `Next` is always enabled. A close button (`×`) sits at
the top right of every step.

- **Live regions:** each step names one or more live regions: window parts that stay fully
  usable, with a highlight in `primary` like today's target outline. The header bar, the
  rail tile, the focused pane, a list or form, the settings panel, a popup.
- **Scrim:** the scrim covers the window outside the live regions and the card. A press on
  the scrim does nothing: it neither reaches the window behind nor closes the walkthrough.
- **Card:** the card sits beside the live regions and never covers them. In a small window
  it moves above or below them, as today. The card takes no keys for its buttons.
- **Keyboard:** keys go to the live region as in the normal window. Typing in a focused
  pane reaches the terminal. Typing in a field reaches the field. `Escape` does its normal
  job inside a live region (a popup closes, a field loses focus) and never closes the
  walkthrough. The buttons of the card are reached with the pointer, as in the shell.
- **Done:** a step shows a `Done` mark when the user does its try action. `Next` never
  waits for it. Going back and forward keeps the marks of the topic.
- **Note:** the line under the card reads that this is walkthrough mode and that the
  user's own tabs and settings return when it closes (exact words in `strings.rs`).

## Topics and steps

A **topic** is a named group with a title, one or more **steps** and the key rows that
topic shows. A **step** is one card: its title, body, live regions, try action, done rule
and the demo seed it needs. The runner walks the flat list of steps and knows nothing
about what a step is for.

The topics, in this order:

| Topic | Steps | What the user tries |
|---|---|---|
| Profiles | 2 | Hover a demo tile and see its name slide out. Press a tile to open its demo tab. Right-click it for the profile menu. Use `+` to open the new-profile form. |
| Tabs | 2 | Press `+`, pick and close a tab, drag one to a new place. Right-click a tab for rename, pin and duplicate; split the pane. |
| Snippets | 4 | The four steps in the next section. |
| Settings | 1 | Open Settings, change the theme and see the window change, turn the status bar on and off. |
| Terminal | 1 | Scroll the demo scrollback with the wheel, `Shift+PageUp`/`PageDown` and `Shift+End`. Copy and paste. |

The key rows are the same on each topic as today's pages. They keep all their rows. A
long list folds under a `Keys` line on the card.

### The Snippets topic

Each step points at one part or one pair of parts and states one idea. All words live in
`src/ui/strings.rs`.

1. **The list and its two groups.** Live region: the snippets tile, then the snippet
   list. Body: the snippets tile opens the list. The top group is the snippets pinned to
   the profile of the focused tab; they show only while that profile is active. The bottom
   group is the global snippets; they show in every profile. Try: press the snippets tile
   and open the list.
2. **Type or run.** Live region: the snippet list and the focused terminal pane. Body:
   a press on a row types the snippet's text into the focused pane, without Enter. A
   `Ctrl` press also presses Enter, so the line runs. The snippet's own key does the same
   as a plain press. Try: press one row plainly and one row with `Ctrl`.
3. **Make one.** Live region: the list's `+ New snippet` button, then the snippet form.
   The form has these fields and rules, stated on the card:
   - **Name:** unique. A taken name refuses `Save` and says so.
   - **Text:** what the snippet types. An empty text refuses `Save`.
   - **Profiles:** no profile chosen means the snippet runs in every terminal. One or more
     chosen profiles pin it to those profiles only. A pin whose profile is gone shows
     `(gone)` beside the name and stays until the user presses it off, so saving never
     drops a host by itself.
   - **Key (optional):** a press on the key button listens for the next chord. `Clear`
     removes it. A chord that the window itself answers is refused with that action's
     name. A chord another snippet holds is allowed only when the two pin lists do not
     overlap; a global snippet overlaps every snippet. `Save` is off while the key
     conflicts, and the form says why.
   - **Save / Create / Delete / Cancel:** `Delete` in the edit form removes the snippet.
     `Cancel`, the form's `×` and `Escape` close the form without saving.
   Try: create a global snippet, give it a key, and save it. Done when the snippet is
   saved in the demo config.
4. **Find and manage.** Live regions: the snippet group palette (`Ctrl+Shift+Space`) and
   Settings → Snippets. Body: the snippet group palette lists the snippets that run in the
   active profile (pinned to it plus global) with search by name or text; arrows move,
   `Enter` or a press types the chosen snippet. It does not create or edit. Settings →
   Snippets lists every snippet in the config, including ones pinned only to profiles that
   are not active, with `Edit`, `Delete` and `+ New snippet`. A right press on a row in the
   snippet list opens the same form on that snippet. Try: open the snippet palette with
   its chord, then open Settings → Snippets.

The four steps can be reached in any order with `Back` and `Next`; each try action changes
only the demo config.

## The demo config

The demo config is a built-in `Config` value, built in code, not read from or written to
disk. It takes the user's look: theme, fonts, language and window settings stay the
user's. It replaces the data and the keys the walkthrough tries:

- **Profiles:** three local profiles that start the local shell with a short built-in
  start script. The script prints the sample prompt and sample lines, then hands over to
  the shell. It is created under the system temp folder and removed at close. No SSH
  profile, no password, no key, no keyring entry and no network.
- **Snippets:** four demo snippets that show every option: one global with a key, one
  pinned to a demo profile with a key, one global without a key, and one pinned to another
  demo profile without a key. The text of each is a harmless command that prints a line
  (for example an `echo` or a listing of a demo name), so typing or running it gives
  visible output in the demo pane. The demo keys are chosen from chords the window's own
  actions do not hold.
- **Keys:** the demo config may bind the window chords the walkthrough steps use, so the
  steps do not depend on the user's keymap.
- **Status and terminal:** the status bar is shown so its step has something to switch,
  and the terminal scrollback holds enough sample lines to scroll back.

The builder chooses the exact demo names and text; they live in `strings.rs` or beside
the demo seed in the walkthrough module.

## Adding a new topic or step

The walkthrough is data, not a chain of special cases:

- A list of topics, each a list of steps. Adding a feature means adding an entry to the
  list and its strings. If the step points at a part of the window that has no target yet,
  add one variant to the target list and record its rectangle where that part is drawn.
- The step model holds everything a step needs: title, body, live target or targets, try
  action, done rule, optional demo seed (a profile, a snippet, a key). A step without a
  done rule simply has no `Done` mark.
- The runner manages the step index, the card, the scrim, the live regions, the marks and
  the snapshot. It does not grow when a topic is added.
- A new topic goes at the end of the list. The order in the list is the order on screen.
- A demo need is a seed entry of the same demo config builder. It needs no restore code:
  the whole demo config is discarded at close.

Features already planned in `docs/specs/future-steps.md` that will get a topic or a step
this way: the custom theme editor (colours, rounding, borders, background), SSH keys and
port forwards, the font downloader, image support, detached tabs and windows, the Docker
manager, zoom, notifications and translations. Their steps will use the same target
rectangles the settings panel and the menus already record.

## Tests

Headless, as the rest of the shell tests:

- Opening from Settings while the panel is sliding closes the panel at once and leaves the
  walkthrough open and live. The second open is the same as the first.
- A press on the scrim and `Escape` outside a live field do not close the walkthrough.
  `Escape` inside a live popup closes only that popup. The close button closes every step,
  and `Finish` closes the last step.
- Entering snapshots the real state; closing restores it exactly (profiles, snippets,
  keys, look, tabs, panes, active tab, split layout).
- No step action and no close writes the config file, the session file or the keyring. A
  close during the walkthrough saves the snapshot's tabs, not the demo tabs.
- On every step, the live regions take a press and the scrim takes none. The card rect
  does not overlap a live region.
- The four Snippets steps each reach `Done`. The form checks show in the demo: taken
  name, empty text, a key held by a window action, a key held by an overlapping snippet,
  and a key allowed by non-overlapping pins.
- `ui.onboarding` becomes false only after a first-run walkthrough. A walkthrough from
  Settings leaves it as it was.
- A test step added to the list needs no runner change: the runner reaches it, shows its
  card and its target.
- No colour literal in the new code.

## Manual check

In `docs/manual-verification.md` when built: first start and open from Settings, in the
default window and in a small window. On the first start, the user's own tabs return after
close. Every snippet option is tried once: both groups, press versus `Ctrl` press, a
snippet key, the form fields and their refusals, the palette and Settings → Snippets.
Outside presses and `Escape` do not leave the walkthrough; a popup inside a live region
still closes with `Escape`. Settings → Snippets and the config file are unchanged after
the walkthrough closes.

## What is left to the builder

- The module split under `src/ui/` (for example `src/ui/walkthrough/` for steps, runner,
  card and demo seed), the exact step model fields and test file names.
- The exact demo names, sample lines, demo snippet text and demo keys.
- The exact wording of the cards, the progress line, the `Done` mark and the note under
  the card, all in `src/ui/strings.rs`.
- Which of the Profiles and Tabs steps share a demo state, and how the `Keys` line folds.
- Whether the card marks a step done on the first try action or waits for all of them
  when a step lists two (as in "press plainly and with `Ctrl`"); the design expects the
  first one.
