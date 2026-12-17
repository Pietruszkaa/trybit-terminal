Summary: tabs and the split tree as pure data: the layout, the focus and the rectangles, with no window and no pty.

# `mux`

## Responsibility

Holds the tabs of one window and, in each tab, a tree of panes. Answers with
rectangles, the focused pane, and what a close does. Nothing here draws or spawns.

## API

| Call | What it does |
|---|---|
| `Mux::new(first)` | One window, one tab, one pane. |
| `next_pane()` | Hands out the next pane number. Numbers are never reused. |
| `split(pane, axis)` | Splits the focused pane and focuses the new one. |
| `close_focused()` | `Close::Pane`, `Close::Tab` or `Close::Window`, and the last one means the window should close. |
| `close_pane(pane)` | Closes a named pane, wherever it is, and moves the focus only if that pane had it. `None` when no tab holds it. |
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

## Pitfalls

- `close_focused` on the last pane of the last tab removes nothing and reports
  `Close::Window`. The caller closes the window.
- `focus_direction` compares centres, so a very uneven split can pick the diagonal
  neighbour. It is good enough for two and four panes; a region-based rule is later work.
- The tree is not saved anywhere yet. Session and layout restore is Phase 9 in `docs/specs/future-steps.md`.
