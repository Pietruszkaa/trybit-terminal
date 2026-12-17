Summary: tabs and the split tree as pure data: the layout, the focus and the rectangles, with no window and no pty.

# `mux`

## Responsibility

Holds the tabs of one window and, in each tab, a tree of panes. Answers with
rectangles, the focused pane, and what a close does. Nothing here draws or spawns.

## API

| Call | What it does |
|---|---|
| `Mux::new(first)` | One window, one tab, one pane. |
| `Mux::restore(tabs, active)` | Builds a window from saved tabs, puts pinned tabs first and keeps the active pane; `None` on an invalid tree. |
| `next_pane()` | Hands out the next pane number. Numbers are never reused. |
| `split(pane, axis)` | Splits the focused pane and focuses the new one. |
| `close_focused()` | `Close::Pane`, `Close::Tab` or `Close::Window`, and the last one means the window should close. |
| `close_focused_requested()` | The same, but a pinned tab with one pane refuses the request with `None`. |
| `close_pane(pane)` | Closes a named pane, wherever it is, and moves the focus only if that pane had it. `None` when no tab holds it. |
| `rename_tab(index, name)` | Sets a trimmed custom tab name, or clears it with `None` or a blank name. |
| `set_pinned(index, pinned)` | Pins or unpins a tab, keeping pinned tabs at the front and the focus on its pane. |
| `reorder_tab(from, to)` | Moves a tab within its pinned or unpinned group; a target across that line is clamped. |
| `duplicate_tab(index)` | Copies a tab with fresh pane numbers and the same split tree, name and pin; the copy takes the focus. |
| `tab_is_pinned(index)` | True when the tab refuses a close request. |
| `focus_next()`, `focus_previous()`, `focus_direction(dir, area)` | Moves the focus. |
| `resize_focused(delta)` | Changes the ratio of the split that holds the focused pane. |
| `Tab::rects(area)` | Every pane of a tab with its rectangle. |

## Invariants

- A split spends one cell on the divider, so `first.width + 1 + second.width == area.width`
  for a horizontal split, and the same for rows.
- A ratio stays between 0.1 and 0.9.
- A pane has at least one cell in each direction: `divide` clamps the first share to the
  usable space.
- Panes never overlap. `tests/mux.rs` checks cells for duplicates.
- The focus always names a pane that exists: closing a pane moves the focus to another
  pane of the tab, closing a tab selects a neighbour.
- `close_pane` on a pane that does not hold the focus leaves the focus alone, so a
  shell that ends in the background pane does not steal the keyboard.
- Pinned tabs always sit at the front. Pinned tabs reorder only among pinned tabs, and
  unpinned tabs only among unpinned tabs. Pinning and unpinning keep the focus on the
  same pane.
- A pinned tab with one pane refuses `close_focused_requested`; a split in a pinned tab
  can still lose a pane and the tab stays open. `close_pane` itself does not refuse, so
  a shell that ends naturally still goes away.
- `duplicate_tab` hands out fresh pane numbers that never collide with an existing pane,
  even if a caller split with a pane number beyond the next one.
- `Mux::restore` keeps the active tab's focused pane and the next pane number past every
  restored pane. The saved file is read and validated by `session_store`
  (`docs/modules/session_store.md`).

## Pitfalls

- `close_focused` on the last pane of the last tab removes nothing and reports
  `Close::Window`. The caller closes the window.
- `focus_direction` compares centres, so a very uneven split can pick the diagonal
  neighbour. It is good enough for two and four panes; a region-based rule is later work.
