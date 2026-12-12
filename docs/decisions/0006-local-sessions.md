Summary: chooses how a pane connects to a child process, how bytes move between the pty and the emulator, and where the layout lives, for phase 4's local sessions.

# ADR 0006: local sessions, ptys and the split tree

Status: accepted in phase 4, 2026-12-12.
Date: 2026-12-12.

## The problem

A terminal window has to run a shell, send it keys, show what it prints, and do that
for several panes and tabs at once, each with its own size. Three questions follow:
who owns the child process, how do its bytes reach the emulator without blocking the
event loop, and where does the layout live.

## Decision

**The pty is `portable-pty`.** `src/pty/` spawns the child, hands out a reader and a
bounded write queue, and owns resize and the exit status. It is the same crate the
upstream terminal uses, it is MIT, and it is already in `findings.md` as the choice
for this job. Writing the syscalls ourselves would add per-OS code for a problem we
do not need to solve.

**One `Session` per pane, with a reader thread and a bounded channel.** The reader
thread never touches the emulator. It reads up to 8 KiB, sends it over a channel of
256 chunks and calls the wake callback. The event loop drains the channel and feeds
the emulator. A full channel blocks the reader, which is the backpressure: a program
that prints without end fills the pty, not our memory. At most 2 MiB waits in the
channel.

**Writes go through a queue and a thread.** The emulator encodes keys into a
`WriteQueue`, and the session keeps a second handle for pasted text. A writer thread
writes each chunk to the pty. A program that stops reading cannot block the event
loop, and the queue has 64 slots.

**Key encoding is upstream's.** `Terminal::key_down` writes the encoded bytes to the
writer, using the modes the program set (application cursor keys, modifyOtherKeys and
the rest). `src/emulator/` exposes our own `Key` and `Mods` so no other module names
an upstream type, and the adapter maps them.

**The layout is pure data in `src/mux/`.** Tabs hold a tree of panes; a split divides
its area and spends one cell on the divider. The tree answers with rectangles. No
window, so it is tested headless.

**The window draws one cell grid.** `app::compose` turns the tab bar and the panes into
a single `Vec<Vec<Cell>>` and the renderer draws it. The renderer keeps knowing nothing
about tabs, splits or ptys.

## Alternatives, and their cost

| Choice | Cost |
|---|---|
| **`portable-pty` and a channel (chosen)** | A second dependency from the same upstream (MIT), a thread per pane, and a grid copy per pane per frame until the damage model exists. |
| Own pty code | Per-OS `openpty`, `ioctl` and `fork` handling that we would have to test on every platform we claim. |
| `Mutex<Emulator>` shared with the reader thread | The reader holds a lock the event loop needs, so a fast program turns into lock contention and can stall input. |
| Reader thread feeding the emulator directly | No backpressure: a program that prints without end grows our memory until the process dies. |
| The painter drawing panes at offsets | The renderer would learn about layout, and the damage model would then need to know it too. |

## What this leaves for later

- **Damage model.** Every frame rebuilds the whole grid and every quad. Measured at
  300x100 cells: 0.59 ms of CPU for 30,061 quads, so it holds for now
  (`docs/perf/README.md`). It is a GPU-work and power question, not a latency one.
- **Font fallback.** The atlas is ASCII only, so CJK draws blank in the window.
- **Scrollback in the window**, mouse reporting, IME, bracketed paste and the
  close guard that asks before killing a running program.
