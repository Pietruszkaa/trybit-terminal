Summary: the session file beside the config: tabs, splits, names, pins, profiles, working directories and scrollback, saved and validated on load.

# `session_store`

## Responsibility

Saves the open window between runs and reads it back into a fresh `Mux`. The file is
`session.toml` beside the config file, so `TRYBIT_TERMINAL_CONFIG` keeps test runs out of
the real session too. `ui.restore_session` is the off switch: when it is false nothing is
read or written, and the old file is removed.

## API

| Call | What it does |
|---|---|
| `PaneState { profile, cwd, scrollback }` | What one pane needs to restore its profile or plain shell, working directory and history. |
| `WindowState::capture(mux, states)` | Snapshots the tabs, trees, names, pins, focus and pane states. |
| `WindowState::to_toml()`, `from_toml(text)` | Writes and validates the file text. Every index, pane, ratio and node is checked. |
| `WindowState::save(path)`, `load(path)` | Atomic write through `session.toml.tmp`, and a read where a missing file is fine. |
| `WindowState::into_restored()` | Builds a fresh `Mux` with pinned tabs first and maps each new pane to its state. |

## File shape

The file is plain TOML. Layout nodes are a flat list by index; a leaf names a pane index
and a split names its axis, ratio and two node indices. Pane states are local to the tab.

```toml
active = 0

[[tabs]]
title = "work"
pinned = true
focus = 1
root = 2

[[tabs.nodes]]
pane = 0

[[tabs.nodes]]
pane = 1

[[tabs.nodes]]
axis = "horizontal"
ratio = 0.5
first = 0
second = 1

[[tabs.panes]]
profile = "box"
scrollback = ["$ ls", "notes.txt"]

[[tabs.panes]]
cwd = "/home/lester/project"
```

## Limits and invariants

- At most 256 tabs, 64 panes per tab and 5000 scrollback lines per pane are kept; the
  newest lines survive when a capture or load has more. A single line is capped at 4096
  characters, and a file larger than 16 MiB is refused before it is read.
- Every tab has a root node, every node is used once, every pane is in one leaf, the focus
  is in the tree, ratios are finite and from 0.1 to 0.9, and the active tab exists. A bad
  file returns an error with its reason; the app logs it, starts a fresh window, and
  shows a notice with Keep file and Delete session file. Delete removes the file at
  once. Keep leaves it in place and stops that run from saving over it on exit.
- A saved custom name is trimmed, and a blank name becomes the default title. Profiles
  are names only; the app resolves them against the current config and falls back to a
  plain shell when a profile is gone.
- Scrollback lines are put back with control characters replaced by spaces, so saved text
  cannot replay an escape sequence.

## Pitfalls

- `Session::history_lines` includes the visible rows as well as the scrollback above them.
  Putting them back before the new child's first output leaves the old text above the new
  prompt.
- The app writes the session in `Drop` while the sessions still hold their working
  directories. Closing the last pane or tab on purpose sets `session_cleared`, so the old
  file is removed instead of bringing that closed window back on the next start.
