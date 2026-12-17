Summary: one pane's terminal: the pty, the emulator, and the threads that move bytes between them without blocking the event loop.

# `session` and `pty`

## Responsibility

`Session` is one terminal in one pane: a child process on a pty, an emulator fed by its
output, and the state the pane needs. `Pty` owns the child and the pseudo terminal.

## API

| Call | What it does |
|---|---|
| `Session::spawn(program, args, geometry, cell, wake)` | Starts the child, the emulator and the reader thread. `wake` is called after every chunk. |
| `Session::spawn_with_env(program, args, env, geometry, cell, wake)` | The same with extra environment values for the child, such as the askpass entry name. |
| `Session::text()` | The visible screen as plain text, used to recognise an SSH host key refusal. |
| `Session::poll()` | Feeds everything the child wrote since the last call. Returns whether the screen may have changed. |
| `Session::key(key, mods)` | Encodes one key press and writes it to the pty. |
| `Session::paste(text)` | Writes text without key encoding, wrapped in the bracketed-paste markers when the program asked for them (DECSET 2004). |
| `Session::cwd()` | The directory the child works in, read from `/proc/<pid>/cwd`. |
| `Session::resize(geometry)` | Resizes the emulator and the pty, which sends `SIGWINCH`. |
| `Session::cells()`, `cursor_cell()`, `title()` | What the pane shows. |
| `Session::link_at(row, col)` | The OSC 8 or plain HTTP/HTTPS link at a visible cell. |
| `Session::exit_code()`, `close()` | The child's end. `close` kills it and joins the reader. |

## Invariants

- The reader thread never touches the emulator. It sends chunks over a bounded channel
  (256 chunks of at most 8 KiB) and wakes the loop. A full channel blocks the reader,
  which is the backpressure.
- Writes go through a queue of 64 chunks and a writer thread, so a program that stops
  reading cannot block the event loop.
- One pty per pane, with its own size. `resize` does nothing when the size did not change.
- Dropping a session kills the child and joins the reader thread. The writer thread is
  not joined: it ends when the last write handle drops.

## Session restore hooks

- `Session::spawn_with_env_in` takes an optional working directory and passes it to the
  pty's command builder; `Pty::spawn_with_env_in` does the same at the pty layer.
- `Session::cwd()` reads `/proc/<pid>/cwd` for the saved directory of a plain shell.
- `Session::history_lines()` returns the emulator's kept text for the session file, and
  `Session::restore_history(lines)` feeds it back before the new child's output is polled.

## Pitfalls

- `Pty::kill` must not join the writer thread. The emulator still holds a write handle
  at that moment, so the queue cannot close and the join would hang. This was a real
  deadlock during phase 4.
- The grid is copied out on every frame (`cells()`), which is fine at 80x24 and at
  300x100 (measured 0.59 ms for the quads) but is the first thing the damage model
  should remove.
- A child that writes and never reads fills the channel; the tests must poll or the
  child blocks for ever.
