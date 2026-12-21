Summary: the performance contract for TryBit Terminal: what gets measured, how, on what, and what counts as a claim. Phase 1 fills the numbers, nothing else does.

# Performance contract

No document, commit message, release note or chat reply says "lighter" or "faster" without a comparison to the baseline below, on the machine below, at the pinned rev below.

## Baseline

| Field | Value |
|---|---|
| Upstream | `wezterm/wezterm` |
| Pinned rev | `01821526971234923bc13a67bb3296556b56260f` (2026-12-10, "overlays: add ctrl-u and ctrl-w filter shortcuts (#8027)") |
| Build | `cargo build --release` in the upstream tree, no local patches |
| Date of build | 2026-12-11 |
| Machine | AMD Ryzen 5 5500, 12 threads, 15 GB RAM, Linux 7.3.6-arch1-2, Intel Arc B580, Mesa EGL 1.5, KDE Plasma Wayland |
| Toolchain | `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1` |

## Measured upstream, 2026-12-11

Command: `cargo build --release -j 6` in `~/.cache/trybit/terminal/baseline/wezterm`, no patches, no extra flags.

| Metric | Upstream value | How |
|---|---|---|
| Clean release build | 334 s (5 min 34 s), 547 crates | one run, `-j 6`, from an empty `target/` |
| Binary, unstripped | 37,822,080 B (36.1 MiB) | `stat -c %s` on `target/release/wezterm` |
| Binary, stripped | 29,282,624 B (27.9 MiB) | `strip` on a copy, then `stat -c %s` |
| Build directory | 2.2 GB | `du -sh target/release` |
| Version string | `wezterm 20261210-091211-01821526` | `wezterm --version` |
| Start to a usable shell | 48 ms, median of 3 (48, 49, 48) | `./scripts/bench.sh start 3`: process start until `sh` inside the window runs `date` |
| Idle RSS | 100,840 kB (98.5 MiB), median of 3 (100,816 / 101,288 / 100,840) | `./scripts/bench.sh rss-idle`: window with `sh`, read after 60 s |
| Full-scrollback RSS | 109,388 kB (106.8 MiB) | `./scripts/bench.sh rss-full`: `seq 1 2000000` then read after 12 s, default scrollback of 3,500 lines |
| Throughput | 8,412 ms for 200 MB, 23 MB/s, median of 3 (8,412 / 8,426 / 8,383) | `./scripts/bench.sh throughput`: `cat` of a 200 MB file until it returns |
| Input-to-photon latency | met: key to `presented` p95 10.207 ms on the owner's 180 Hz display, which is 1.84 frames; parity also met: see "Input latency, measured" below | the app times itself to the handover, and reads `wp_presentation` for its own surface through a vendored `winit` |

Two honest notes on the numbers above. The start figure is **process start to a usable shell**, not to the first frame: upstream has no frame timestamp we can read, so it is a lower bound. The first idle run measured 111,280 kB with a cold font cache; the three runs above came after it. A ratio against these numbers is only valid when both binaries are measured the same way.

Dropped frames during the throughput run are not counted yet: it needs a frame counter we add with our own renderer in phase 3.

## The six metrics

1. Cold start to first frame. From process start to the first presented frame with a shell prompt, median of ten runs, measured by the app's own timestamp and confirmed with `strace -T` on the first `write` to the display socket.
2. Binary size. `strip`ped release binary, bytes, plus installed data directory size.
3. Resident memory at idle. Shell prompt, no output, five minutes after start, `VmRSS` from `/proc/<pid>/status`.
4. Resident memory with a full scrollback. After `seq 1 2000000`, once the scrollback limit is reached.
5. Input-to-photon latency. A key press to the frame that shows its echo, p50 and p95 of at least 200 presses, using the same injector for both binaries. The harness is built (`scripts/latency.sh`), and the number it gives ends when the app hands the frame over, not when the display shows it. See `input-latency-method.md` and "Input latency, measured" below.
6. Throughput. Time to consume a 200 MB high-volume output file (`cat` of a generated text file), reported as MB/s and as dropped-frame count during the run.

## Renderer spike, phase 3 (2026-12-11)

`./target/release/grid-spike --frames 120`, 80x24 grid, 60 Hz display, vsync.

| Metric | GL | Vulkan |
|---|---|---|
| Frame interval p50 / p95 | 16.68 / 16.83 ms | 16.66 / 17.03 ms |
| CPU per frame p50 / p95 | 0.24 / 0.28 ms | 16.60 / 16.97 ms |
| `present()` p50 / p95 | 16.41 / 16.59 ms | 0.03 / 0.04 ms |
| Synthetic input to present p50 / p95 | 16.69 / 16.74 ms | 16.76 / 17.00 ms |

An absolute `p95 <= 16 ms` budget cannot be met on a 60 Hz display: one refresh is 16.7 ms, so the floor is already above it. The owner replaced that figure with a display-relative budget on 2026-12-12; see "Budget change" below. Every figure here is our own code measured against itself; the upstream comparison for input latency is still missing, because the upstream binary has no equivalent counter.

## Cells with colours (2026-12-12)

`./target/release/grid-spike --frames 60 --backend <gl|vulkan>`, 80x24 grid, same machine and toolchain as above. The painter now draws one background quad and one glyph quad per cell: 3,841 quads instead of 206.

| Metric | GL | Vulkan |
|---|---|---|
| Frame interval p50 / p95 | 5.55 / 5.86 ms | 5.54 / 5.78 ms |
| CPU per frame p50 / p95 | 0.26 / 0.38 ms | 5.49 / 5.73 ms |
| `present()` p50 / p95 | 5.25 / 5.57 ms | 0.03 / 0.04 ms |

After bold, italic and underline (2026-12-12) the same command gives 3,889 quads and the same interval and CPU figures within 0.02 ms on both backends: GL 0.27 ms CPU and 5.27 ms present, Vulkan 5.49 ms CPU and 0.03 ms present. The picture row that holds every attribute costs 48 quads.

After background culling (2026-12-12) the frame holds 1,981 quads, and GL CPU is 0.26 ms. The interval stays at 5.55 ms, because the display is the limit, not the CPU.

## Why the interval fell from 16.7 ms to 5.5 ms (2026-12-12)

It did not fall because of a change in this program. The output runs at 180 Hz now, and one refresh at 180 Hz is 5.56 ms, which is the measured interval to within 0.01 ms. `kscreen-doctor -o` reports `2560x1440@180.00*` as the current mode of `DP-1`, with VRR never and HDR enabled. The interval follows the display in both directions: the phase 3 runs at 16.7 ms were one refresh at 60 Hz, and today's runs are one refresh at 180 Hz.

Evidence:

- The binary from before the colour and attribute work, built at rev `42fe97f`, gives 5.55 ms today on both backends. The code did not cause it.
- `~/.config/kwinoutputconfig.json` was written at 13:52:43 today, and the journal shows the lock screen coming up at 13:52:41 and the output being configured again. That is the only display configuration event in this boot.
- The interval is exactly one period, p95 within 0.15 ms of p50, over 300 frames on both backends. A free-running loop would not sit on 5.55 ms.

Not proven: that the output was at 60 Hz during the phase 3 runs. The arithmetic fits (16.67 ms is one refresh at 60 Hz), but no log records the earlier mode. The owner can confirm whether the refresh rate or HDR changed at 13:52 today. The 60 Hz run below measures what this code does on a 60 Hz mode, which is the part that can be measured today.

## Display at 60 Hz, measured (2026-12-12)

The output was put on mode 1 with `kscreen-doctor output.DP-1.mode.1`. `kscreen-doctor -o` then reported `2560x1440@59.95*`, and the mode was put back to `2560x1440@180.00*` afterwards. HDR stayed enabled throughout.

`./target/release/grid-spike --frames 300 --backend <gl|vulkan>`, 80x24 grid, 1,981 quads:

| Metric | GL | Vulkan |
|---|---|---|
| Frame interval p50 / p95 | 16.68 / 16.79 ms | 16.69 / 16.84 ms |
| CPU per frame p50 / p95 | 0.29 / 0.36 ms | 16.62 / 16.76 ms |
| `present()` p50 / p95 | 16.36 / 16.50 ms | 0.03 / 0.05 ms |
| Synthetic input to present p50 / p95 | 16.68 / 16.81 ms | 16.57 / 16.68 ms |

One refresh at 59.95 Hz is 16.68 ms. The measured interval is 16.68 ms on GL and 16.69 ms on Vulkan, so the loop sits on one refresh and does not free-run. This is the same 16.7 ms as the phase 3 table, measured on a known mode: the code gives exactly one refresh at 60 Hz, so the phase 3 interval was the display and not a missing pace.

## 300x100 cells (2026-12-12)

`--grid` was added to the spike: `./target/release/grid-spike --frames 300 --grid 300x100 --backend <gl|vulkan>`. The grid is 30,000 cells, the window and the surface are 2700x2000 px at cell 9x20 px, and the frame holds 30,061 quads. The window is larger than the 2560x1440 output, so the compositor shows only the part that fits; the surface really is 2700x2000 and the spike draws all of it.

At 180 Hz:

| Metric | GL | Vulkan |
|---|---|---|
| Frame interval p50 / p95 | 5.56 / 5.70 ms | 5.55 / 5.73 ms |
| CPU per frame p50 / p95 | 0.59 / 0.76 ms | 5.49 / 5.67 ms |
| `present()` p50 / p95 | 4.95 / 5.13 ms | 0.03 / 0.05 ms |
| Synthetic input to present p50 / p95 | 5.48 / 5.55 ms | 5.45 / 5.59 ms |

At 60 Hz:

| Metric | GL | Vulkan |
|---|---|---|
| Frame interval p50 / p95 | 16.69 / 16.81 ms | 16.69 / 16.84 ms |
| CPU per frame p50 / p95 | 0.57 / 0.66 ms | 16.62 / 16.77 ms |
| `present()` p50 / p95 | 16.09 / 16.25 ms | 0.03 / 0.05 ms |
| Synthetic input to present p50 / p95 | 16.59 / 16.72 ms | 16.59 / 16.68 ms |

What this says about rebuilding every quad per frame: on GL, going from 1,981 quads at 80x24 to 30,061 quads at 300x100 raises the CPU cost of a frame from 0.25 ms to 0.59 ms. That is 0.34 ms for 28,080 more quads, about 12 ns each. It is 3.5% of one refresh at 60 Hz and 10.6% of one refresh at 180 Hz, and the interval stays on one refresh on both modes. So a full rebuild holds at 300x100 without a damage model, and the damage model is a GPU-work and power question, not a CPU-cost one. The Vulkan CPU figure contains the present wait (`present()` itself is 0.03 ms), so it bounds the build cost from above and cannot be split further.

Two notes on the run. Both backends show one long frame at start (`max` 695 ms on GL and 21.9 ms on Vulkan) while the 2700x2000 surface is created and first shown; p50 and p95 do not contain it. The first attempt failed with `Surface width and height must be within the maximum supported texture size. Requested was (2700, 2000), maximum extent for either dimension is 2048`: the spike asked for `Limits::downlevel_defaults()`, and that cap is a choice in our code, not a hardware limit. The renderer now takes the adapter's `max_texture_dimension_2d` and keeps the rest of the downlevel set.

## Consequence for the budgets

The old absolute `p95 <= 16 ms` figure was one refresh at 60 Hz, so it was never reachable on that mode. The budget adopted on 2026-12-12 is display-relative, and it names the mode it is measured on (below).

## Budget change, 2026-12-12

The owner adopted the input-latency budget proposed at the end of the renderer spike, replacing the phase 1 figure in `docs/charter.md` row 6. It has two limits, and both must hold:

1. **At most 1.00 of upstream, at the same display rate.** Upstream and TryBit are timed on the same display mode in the same session, with the same injector. This is the parity limit: it says we did not make input slower than the terminal we came from.
2. **At most 2 frames.** One frame is one refresh of the mode in use, so the limit follows the display, not a millisecond figure that is wrong on every other display.

Display mode this budget is measured on: `2560x1440@180.00` on `DP-1`, VRR `Never`, HDR enabled (`kscreen-doctor -o`, 2026-12-12). One refresh there is 5.56 ms, so the 2-frame limit is 11.11 ms, and at `2560x1440@59.95` the same rule gives 33.36 ms. The mode is named because the frame period sets the limit: a run at another mode reports its own period, and the 2-frame limit is computed from it, not from 11.11 ms.

Why these two and not one: the ratio catches a regression against upstream, and the frame limit catches a design where the wait for the display is most of the time. A budget with only the ratio would pass a renderer that is slow in step with a slow upstream, and a budget with only milliseconds would be unreachable on some displays and loose on others.

The measurement is unchanged: a key press to the frame that shows its echo, p50 and p95 of at least 200 presses, the same injector for both binaries. It is still not measured here, for the reason in the baseline table, and the rig that would take it is planned in `input-latency-method.md`.

## Local sessions (2026-12-12)

The renderer's path did not change in phase 4: the window drew one cell grid, composed from the tab bar and the panes at that time. The tab bar moved to the egui shell in phase 6. `./target/release/grid-spike --frames 300 --backend gl`, same machine and mode as above:

| Metric | 80x24, 1,981 quads | 300x100, 30,061 quads |
|---|---|---|
| Frame interval p50 / p95 | 5.56 / 5.71 ms | 5.57 / 5.79 ms |
| CPU per frame p50 / p95 | 0.26 / 0.30 ms | 0.58 / 0.75 ms |
| `present()` p50 / p95 | 5.28 / 5.42 ms | 4.97 / 5.21 ms |

Both rows match the 300x100 table above within 0.01 ms, so the phase added no cost to the drawing path.

Not measured in this phase: the app's own frame cost, because `compose` copies each pane's grid every frame and the app has no timing output yet; and the input-latency budget, because the harness is planned and not built (`input-latency-method.md`). The six-metric suite (`./scripts/bench.sh all`) was not run in phase 4; it needs a window and the upstream build, and nothing in this phase touched startup or memory.

## Input latency, measured (2026-12-12)

`./scripts/latency.sh <log> <binary>`: a private `kwin_wayland --virtual` session, one output `Virtual-0` at 2560x1440@60, keys from `examples/type_keys.rs` through `org_kde_kwin_fake_input`, 200 presses with a 200 ms gap, `SHELL=/bin/sh`. The interval is the app has the key to the app has handed the frame to the compositor; the plan for it is `input-latency-method.md`.

Both binaries in microseconds, 200 presses each, the same injector, in the private session:

| App | the app has the key to the echo's frame is drawn | key to the handover |
|---|---|---|
| TryBit | p50 0.345 ms, p95 0.444 ms, max 0.589 ms | p50 0.444 ms, p95 0.575 ms, max 0.707 ms |
| upstream `0182152` + log patch | p50 0.363 ms, p95 0.530 ms, max 0.856 ms | not reported |

Upstream's own log stamps whole milliseconds, so the latency run uses a build with one patch to the log format, kept in `scripts/patches/wezterm-log-micros.patch`. The code under test is untouched and the baseline build for the other metrics stays unpatched.

| Limit | Reading | Verdict |
|---|---|---|
| At most 1.00 of upstream | 0.345/0.363 = 0.95 at p50, 0.444/0.530 = 0.84 at p95 | met |
| At most 2 frames (11.111 ms at 180 Hz) | key to `presented` p50 7.050 ms, p95 10.207 ms, max 10.557 ms on `DP-1` at 179.998 Hz; the compositor reports a 5,555,617 ns frame | met |

Three limits on these numbers, all of them written down rather than smoothed over:

- The display part is measured: the app asks the compositor for `wp_presentation` feedback on its own surface, just before the commit, and records the `presented` timestamp on `CLOCK_MONOTONIC`. That needed one accessor in a vendored `winit`; `wgpu` reads no feedback itself. Two rigs are run: the private 60 Hz session for regression, and the owner's 180 Hz display for the budget. The 180 Hz number is the one the budget is scored on.
- The capture route is no longer needed for the number, but it is now known to work: the portal's `OpenPipeWireRemote` returns an fd, no consent dialog appears on this machine, and the stream delivers `BGRA` frames of 2560x1440 in CPU memory (`docs/perf/input-latency-method.md`). A separate PipeWire consumer cannot attach to KWin's screencast node without that fd, and the node offers `BGRA` and `BGRx` rather than `DMA_DRM`, so the earlier DMA-BUF claim in this file was wrong.
- The rig's output is 60 Hz, not the named 180 Hz, because a private session takes its output configuration from the host. The interval holds no wait for the display, so the 180 Hz frame is the right one to score it against, and it is the tighter limit.
- Both binaries are compared at the point their own logs can report: ours before the submit, upstream at the end of `paint_impl` and before its commit.

The driver sandboxes the private compositor with `bwrap` so it cannot read or write the owner's output configuration, proves that before it runs, and compares a fingerprint of the owner's display state afterwards. `kscreen-doctor` is never called from inside the session.

## Phase 8 final measurements (2026-12-16)

Measured on the same machine, depot and toolchain as the baseline, with the pinned upstream rev `0182152` and TryBit 0.6.0-pre at commit `e591700` plus the phase 8 changes. The private rig is `kwin_wayland --virtual` under `bwrap`, 2560x1440@60, fresh isolated config directories. Start is the median of three runs; RSS is read from `/proc/<pid>/status`; throughput is the 200 MB file through the pty.

| Metric | Upstream | TryBit | Ratio | Verdict |
|---|---|---|---|---|
| Binary, stripped | 29,282,624 B | 17,522,432 B | 0.598 | met (at most 0.60) |
| Idle RSS | 109,264 kB | 41,404 kB | 0.379 | met (at most 0.70) |
| Full-scrollback RSS | 107,588 kB | 39,176 kB | 0.364 | met (at most 0.70) |
| Cold start, median of 3 | 49 ms (51, 42, 49) | 27 ms (31, 27, 27) | 0.551 | met (at most 1.00) |
| Throughput, 200 MB | 8,420 ms, 23 MB/s | 7,413 ms, 26 MB/s | 1.14 (speed) | met (at least 1.00) |
| Input latency, private 60 Hz, 200 keys | key to first paint p50 0.386 ms, p95 0.776 ms | key to drawn p50 0.331 ms, p95 0.757 ms; key to `presented` p50 9.011 ms, p95 17.364 ms (1.04 frames) | parity 0.86 at p50, 0.98 at p95; 1.04 frames | met |

Notes on the input-latency row:

- The parity half compares key-to-drawn against upstream's first paint after the same key event, as in phase 4. The latency build of upstream, with the microsecond log patch, was built temporarily for this run and the baseline binary and source were restored unpatched. TryBit's probe leaves `pre_present_notify`'s frame-callback pacing off while `TRYBIT_TERMINAL_LATENCY_LOG` is set; otherwise the probe's read of the shared Wayland connection consumes the frame callback that winit waits for and delays the next redraw until the next input event.
- Parity was met in phase 4, regressed when the egui shell arrived in phase 6, and is met again on the final build. The 2.014 ms reading came first from the harness: `scripts/latency.sh` did not pin `SHELL=/bin/sh`, so TryBit inherited `/usr/bin/zsh` while upstream ran with `sh`, and zsh's line editor added about 0.4–0.5 ms to each echo. The script now sets `SHELL=/bin/sh`. The remaining cost was in our frame path: the renderer drew an empty glyph quad for each space cell, copied a 400 KB scratch buffer each frame and made two grid passes; the egui shell rebuilt its layout and sampled `/proc` on echo frames; single-pane compose copied a blank grid; pty writes went through the writer thread; and the atlas hashed every cell. The final build skips blank cells, uses one quad pass, caches the shell frame, refreshes stats after present, skips unchanged buffer uploads, takes a direct pty write path, uses a non-blocking read and an ASCII atlas table. On the final 200-key run the drawn part is p50 0.331 ms, p95 0.757 ms, 0.86 and 0.98 of upstream, so parity is **met**. A second run lost one key in the injector (199 keys) and measured drawn p50 0.331 ms, p95 0.694 ms; both runs are under upstream. The owner's 180 Hz display was not re-measured in phase 8, so the 2-frame result here is the private 60 Hz reading of 1.04 frames against the 33.33 ms limit; the 11.111 ms limit at 180 Hz is not measured on this build.

## V1 release measurements (2026-12-17)

Measured on the same machine, depot and toolchain as the baseline, with the pinned upstream rev `0182152` and the TryBit 1.0.0 release build (tag `v1.0.0`). `./scripts/bench.sh all` with `BENCH_ALLOW_WINDOW=1`; the latency step ran the private 60 Hz rig under `bwrap`, and its log was scored with `LATENCY_REFRESH_HZ=60`.

| Metric | Upstream | TryBit | Ratio | Verdict |
|---|---|---|---|---|
| Binary, stripped | 29,282,624 B | 16,509,864 B | 0.564 | met (at most 0.60) |
| Idle RSS | 98,616 kB | 36,512 kB | 0.370 | met (at most 0.70) |
| Full-scrollback RSS | 107,584 kB | 42,460 kB | 0.395 | met (at most 0.70) |
| Cold start, median of 3 | 49 ms (63, 46, 49) | 32 ms (38, 31, 32) | 0.653 | met (at most 1.00) |
| Throughput, 200 MB | 8,685 ms, 23 MB/s | 7,056 ms, 28 MB/s | 1.23 (speed) | met (at least 1.00) |
| Input latency, private 60 Hz, 200 keys | key to first paint p50 0.386 ms, p95 0.776 ms (phase 8 baseline run) | key to drawn p50 0.342 ms, p95 0.451 ms; key to `presented` p50 8.885 ms, p95 16.745 ms (1.00 frames) | parity 0.89 at p50, 0.58 at p95; 1.00 frames | met |

Notes on the release run:

- The first release build was 17,886,968 B stripped, 0.611 of upstream, over the 0.60 limit. The release profile now sets `panic = "abort"` (no unwind tables or landing pads; tests and debug builds keep unwind). The rebuilt binary is 16,509,864 B, 0.564.
- The input-latency row pairs the final TryBit run with the upstream first-paint baseline from phase 8: `./scripts/bench.sh all` measures TryBit only, and the patched upstream latency binary was not kept. The upstream figure is from the same pinned rev, machine, toolchain and injector. The private 60 Hz rig gave 200 TryBit key samples and 191 `presented` samples; the 2-frame limit at 60 Hz is 33.33 ms, so p95 16.745 ms (1.00 frames) is met. The owner's 180 Hz display was not re-measured for this build.
- The size and memory rows are from windows started by the harness on the desktop; idle RSS was read after 60 s, full-scrollback RSS after `seq 1 2000000` and 12 s.

## 1.1.0 release measurements (2026-12-20)

Measured on the same machine and pinned upstream rev `0182152` with the 1.1.0 release build. `./scripts/bench.sh all` with `BENCH_ALLOW_WINDOW=1`; the latency step ran the private 60 Hz rig under `bwrap` and was scored with `LATENCY_REFRESH_HZ=60`. The upstream latency binary was built with the microsecond log patch, measured once, and the baseline source and binaries were restored unpatched afterwards.

| Metric | Upstream | TryBit | Ratio | Verdict |
|---|---|---|---|---|
| Binary, stripped | 29,282,624 B | 17,539,464 B | 0.599 | met (at most 0.60) |
| Idle RSS | 122,356 kB | 37,740 kB | 0.308 | met (at most 0.70) |
| Full-scrollback RSS | 120,000 kB | 43,004 kB | 0.358 | met (at most 0.70) |
| Cold start, median of 3 | 69 ms (126, 69, 47) | 35 ms (49, 35, 34) | 0.507 | met (at most 1.00) |
| Throughput, 200 MB | 8,332 ms, 24 MB/s | 6,748 ms, 29 MB/s | 1.21 (speed) | met (at least 1.00) |
| Input latency, private 60 Hz, 200 keys | painted p50 0.443 ms, p95 0.582 ms | drawn p50 0.581 ms, p95 0.748 ms; presented p50 10.559 ms, p95 17.252 ms (1.04 frames) | parity 1.31 at p50, 1.29 at p95; 1.04 frames | parity missed; 2-frame limit met |

Notes on the run:

- The latency parity limit is missed in this session. A second TryBit run gave drawn p50 0.591 ms, p95 0.735 ms, and a third with shell timing gave p50 0.579 ms, p95 0.696 ms. The installed 1.0.0 binary measured p50 0.602 ms, p95 0.724 ms in the same session, so 1.1.0 did not regress against 1.0.0; the difference from the 1.0.0 release table is the session, not this release. The 2-frame limit at 60 Hz is 33.33 ms, so p95 17.252 ms (1.04 frames) is met.
- The size ratio is 0.599, just under the 0.60 limit. The added Roboto UI fonts and Material controls account for the growth from the 1.0.0 binary.
- The idle and full-scrollback upstream readings differ from the 1.0.0 table because the baseline process measured higher memory in this session; both ratios stay well under 0.70.

## Post-1.1.0 cleanup measurements (2026-12-21)

Measured on the same machine and pinned upstream rev `0182152` with the post-1.1.0
cleanup build. `CARGO_NET_OFFLINE=true BENCH_ALLOW_WINDOW=1 LATENCY_REFRESH_HZ=60 ./scripts/bench.sh all`;
the latency step ran the private 60 Hz rig under `bwrap`. Raw run:
`docs/perf/runs/20261221T182951-all.txt`. Machine: AMD Ryzen 5 5500, 12 threads, 15 GB
RAM, Linux 7.3.9-arch1-1, Intel Arc B580, KDE Plasma Wayland. Toolchain:
`rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1`. Upstream rev:
`01821526971234923bc13a67bb3296556b56260f`.

| Metric | Upstream | TryBit | Ratio | Verdict |
|---|---|---|---|---|
| Binary, stripped | 29,288,336 B | 13,737,264 B | 0.469 | met (at most 0.60; 0.55 target met) |
| Idle RSS | 111,532 kB | 35,760 kB | 0.321 | met (at most 0.70) |
| Full-scrollback RSS | 119,852 kB | 44,360 kB | 0.370 | met (at most 0.70) |
| Cold start, median of 3 | 49 ms (57, 49, 49) | 13 ms (13, 18, 12) | 0.265 | met (at most 1.00) |
| Throughput, 200 MB | 8,359 ms, 23 MB/s | 7,281 ms, 27 MB/s | 1.15 (speed) | met (at least 1.00) |
| Input latency, private 60 Hz, 200 keys | painted p50 0.443 ms, p95 0.582 ms (1.1.0 session baseline) | drawn p50 0.422 ms, p95 0.575 ms; presented p50 9.530 ms, p95 16.896 ms (1.01 frames) | parity 0.95 at p50, 0.99 at p95; 1.01 frames | met |

Notes on the run:

- The first cleanup build (release profile default `opt-level`, with `winit`'s unused
  `wayland-csd-adwaita` feature disabled) was 17,214,184 B stripped, ratio 0.588, above the
  0.55 target. The `opt-level = "s"` experiment from TASK-019 gave 13,737,264 B, ratio
  0.469; it is kept because all six budgets pass. The earlier default-`opt-level` benchmark
  run measured 6,849 ms (29 MB/s) throughput and drawn p95 0.533 ms; `opt-level = "s"`
  throughput is 6% slower and drawn p95 8% higher, both differences are under the 10% re-run
  threshold and still meet the budgets. `wezterm-term` vendoring (TASK-018) was not started because the size
  target is met without it.
- `./scripts/bench.sh all` measures TryBit only. The upstream latency row is the
  first-paint baseline from the 1.1.0 session on the same pinned rev, machine, toolchain and
  injector, as in the 1.1.0 table; the 2-frame limit at 60 Hz is 33.33 ms, so p95 16.896 ms
  (1.01 frames) is met.
- Compared with the 1.1.0 record (`20261220T220026-all.txt`), the stripped binary fell from
  17,539,464 B (0.599) to 13,737,264 B (0.469); idle RSS fell from 37,740 kB to 35,760 kB,
  full-scrollback RSS was 43,004 kB then and 44,360 kB now, cold start was 35 ms then and
  13 ms now, throughput was 6,748 ms then and 7,281 ms now, and drawn p95 latency was
  0.748 ms then and 0.575 ms now. Parity was missed in the 1.1.0 session and is met here.

## Real-app harness baseline (2026-12-21)

Measured on the same machine, depot and toolchain as the baseline, with upstream rev
`01821526971234923bc13a67bb3296556b56260f` and TryBit commit `0645750` plus the harness
changes. Command:
`CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=2 BENCH_ALLOW_WINDOW=1 LATENCY_REFRESH_HZ=60 ./scripts/bench.sh all`.
Raw run: `docs/perf/runs/20261221T203012-all.txt`. Machine: AMD Ryzen 5 5500, 12
threads, 15 GB RAM, Linux 7.3.9-arch1-1, Intel Arc B580, KDE Plasma Wayland. Toolchain:
`rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1`.

The harness now measures the real app with one isolated config and session per window:

- **Default scenario:** one shell pane, dark theme, 3,500-line scrollback, sidebar and
  status bar, no restored session.
- **Rich scenario:** six profiles, five profile-pinned snippets and one global snippet,
  sidebar on the right, status bar and a restored two-tab window whose active tab has
  three split panes (profiles `build`, `logs`, `notes`). Every TryBit window gets a
  fresh `TRYBIT_TERMINAL_CONFIG`; the owner's config and session are never read or
  written.
- **Start is process start to the first presented frame that shows shell output** for
  TryBit, median of ten runs, default and rich. The app writes the compositor's
  `presented_wall_ns` in its `startup` line and the harness compares it with the
  clock taken just before exec. Upstream has no first-frame timestamp in its log, so
  its row is still process start until `sh` runs a marker command; that is a lower
  bound and not a like-for-like first-frame comparison. The old 13 ms TryBit figure
  measured shell start only, not the first frame; the new ~111 ms figure is the first
  frame and must not be compared with that old 13 ms number.
- **RSS** is read from `/proc/<pid>/status` after 60 s idle and after `seq 1 2000000`
  plus 12 s, for upstream and for both TryBit scenarios.
- **Throughput** is a 200 MB `cat` through the pty, for upstream, TryBit default and
  TryBit rich. Dropped frames are still not counted: the app has no frame counter.
- **Input latency** runs in the private 60 Hz `bwrap` session: upstream default with
  the microsecond log patch, TryBit default echo, TryBit rich echo with the two-tab
  session restored, and TryBit rich UI action chords. The harness builds the patched
  upstream latency binary when it is missing, saves both `wezterm` and `wezterm-gui`
  under `$BENCH_DIR/wezterm-latency-bin/`, and restores the baseline binaries and clean
  source afterwards. Echo runs measure key to drawn, key to handover and key to
  `presented` (`wp_presentation`).
- **UI action run:** ten chords 400 ms apart: `palette`, `escape`, `settings`, `escape`,
  `sidebar`, `sidebar`, `snippet_group`, `escape`, `split_horizontal`, `close_pane`.
  It sets `TRYBIT_TERMINAL_NO_PRESENT=1`, so the probe does not read presentation
  feedback on the shared Wayland socket. An open panel (palette, settings, snippets)
  requests continuous redraws; reading the shared socket every frame lost injected
  input in the smoke tests. The UI run therefore reports key-to-drawn and key-to-
  handover, not key-to-`presented`.

| Metric | Upstream | TryBit | Ratio | Verdict |
|---|---|---|---|---|
| Binary, stripped | 29,288,336 B | 13,739,248 B | 0.469 | met (at most 0.60; 0.55 target met) |
| Idle RSS | 117,672 kB | 33,764 kB default; 33,904 kB rich | 0.287 default; 0.288 rich | met (at most 0.70) |
| Full-scrollback RSS | 122,636 kB | 37,228 kB default; 37,308 kB rich | 0.304 default; 0.304 rich | met (at most 0.70) |
| Cold start, median of 10 | start to shell 43.5 ms (43, 43, 43, 43, 43, 44, 44, 44, 44, 46) | first presented frame default 111.475 ms (108.554–115.824); rich 113.322 ms (109.732–116.113) | not computed directly (different end points) | TryBit first-frame measured; upstream is a lower bound |
| Throughput, 200 MB | 8,490 ms, 23 MB/s | 7,114 ms, 28 MB/s default; 7,499 ms, 26 MB/s rich | 1.19 speed default; 1.13 rich | met (at least 1.00) |
| Echo latency, private 60 Hz, 200 keys | painted p50 0.437 ms, p95 3.454 ms | default drawn p50 0.337 / p95 0.437 ms, presented p50 9.985 / p95 16.902 ms (1.01 frames); rich drawn p50 0.395 / p95 0.520 ms, presented p50 10.337 / p95 17.228 ms (1.03 frames) | default 0.77 at p50, 0.13 at p95; rich 0.90 at p50, 0.15 at p95 | parity met; 2-frame limit met (limit 33.33 ms at 60 Hz) |
| UI actions, rich, 10 chords | not reported | drawn p50 9.009 ms, p95 50.649 ms (0.54 / 3.04 frames); handover p50 9.091 ms, p95 50.758 ms (0.55 / 3.05 frames) | n/a | baseline only (not a budget row); see per-action note |

Notes on the run:

- **UI action timings:** `palette` 26.736 ms, `close_pane` 50.649 ms (3.04 frames),
  `settings` 9.648 ms, `escape` p50 8.450 / p95 10.137 ms, `sidebar` p50 9.009 / p95
  9.387 ms, `snippet_group` 8.136 ms, `split_horizontal` 8.141 ms (all key-to-drawn).
  `close_pane` is the clear outlier; this is a baseline observation, not a pass/fail
  budget. The UI action numbers have no `presented` sample by design.
- **Echo latency:** upstream painted p95 3.454 ms is higher than the 0.582 ms in the
  1.1.0 session, while p50 is 0.437 ms; parity is still met. The 2-frame limit at the
  private rig's 60 Hz is 33.33 ms, so both TryBit echo runs meet it. The owner's 180 Hz
  display was not measured in this run (`BENCH_REAL_DISPLAY=1` enables that optional
  step with one click). Startup `presented` values in the latency runs are `-1` when
  the 20 ms feedback wait timed out; the dedicated `start` runs all got a real
  `presented_wall_ns`.
- **Start method:** `./scripts/bench.sh start` times TryBit from just before exec to
  the compositor's shown timestamp for the frame that carries the first shell output.
  Each run re-checks that the rich session restored (`session: restored 2 tab`).
- **Rich scenario cost:** rich throughput is 5.4% slower than default (7,499 vs 7,114
  ms) and startup is 1.7% slower (113.322 vs 111.475 ms); both stay inside the
  existing budgets.

## Startup profile (2026-12-21)

Profile of the default scenario's start to first presented frame, before any
optimization work. Same machine, rev and toolchain as the baseline above. Ten runs,
median **111.348 ms** (min 106.883 ms, max 118.112 ms), using fresh isolated configs
and the same shell wrapper and `TRYBIT_TERMINAL_LATENCY_LOG` probe as
`./scripts/bench.sh start`. This matches the unprofiled baseline (111.475 ms).

The work used temporary `TRYBIT_START_TIMING` callback marks in a release build. The
marks ran about 50 times per start and are removed again, so the source carries no
profiling code from this measurement. Raw mark data:
`docs/perf/runs/20261221-startup-profile.json`.

The timeline has two frames: the first frame is drawn before the queued shell-output
event is handled, then the startup frame draws the output. The child's first pty
output arrives 8.255 ms after process start (0.86 ms after spawn), but the event loop
handles the output event at 100.677 ms, right after the first frame. That costs an
empty first frame and its display wait.

| Stage | Median | Share of 111.348 ms |
|---|---|---|
| Process exec and dynamic loader to `main` | 1.610 ms | 1.4% |
| Event loop build (winit/Wayland) | 2.680 ms | 2.4% |
| Config load, file watch, `App::new` | 0.255 ms | 0.2% |
| Window creation | 1.328 ms | 1.2% |
| Shell process spawn on pty | 0.860 ms | 0.8% |
| wgpu instance | 7.676 ms | 6.9% |
| wgpu surface + adapter | 7.153 ms | 6.4% |
| wgpu device | 5.277 ms | 4.7% |
| Surface configure (swapchain) | 3.020 ms | 2.7% |
| `fontdb::Database::load_system_fonts` | 49.585 ms | 44.5% |
| Font chain setup after database | 1.878 ms | 1.7% |
| Atlas build after font chain | 1.616 ms | 1.5% |
| Atlas `write_texture` | 4.658 ms | 4.2% |
| Painter pipeline creation | 0.613 ms | 0.6% |
| `Shell::new` (egui fonts, state, renderer) | 1.136 ms | 1.0% |
| Relayout after resume | 0.537 ms | 0.5% |
| First frame draw (egui + grid + submit) | 2.720 ms | 2.4% |
| First frame wait for presented | 6.319 ms | 5.7% |
| Startup frame draw | 0.759 ms | 0.7% |
| Startup frame wait for presented | 9.942 ms | 8.9% |

The medians do not add exactly (109.622 ms listed, 111.348 ms total) because each
stage median comes from runs with different totals; the remainder is small setup and
stat work between marks.

**Biggest costs:**

1. **System font database walk: 49.585 ms, 44.5%.** `font::database()` calls
   `load_system_fonts()` on every start. The machine has 2,559 faces in 2,470 unique
   files (about 1.1 GB under `/usr/share/fonts` and 47 MB under the user font
directory). This single call is larger than everything after it in the renderer setup.
2. **wgpu setup: 23.126 ms, 20.8%.** Instance 7.676 ms, surface and adapter 7.153 ms,
   device 5.277 ms, swapchain configure 3.020 ms. This is Vulkan initialization and
   adapter creation on the Intel Arc B580 machine.
3. **Display waits and the empty first frame: 16.261 ms, 14.6%.** The first frame
   waits 6.319 ms for presentation and the startup frame waits 9.942 ms. The first
   wait is on a frame with no shell output; the shell output was ready at 8.255 ms but
   its event was handled only at 100.677 ms, after the first frame and its wait.
4. **Atlas first texture upload: 4.658 ms, 4.2%.** Texture creation is 0.031 ms; the
   cost is almost all in the first `queue.write_texture` call. The atlas is small
   (16 columns, about 30 KB), so this is wgpu/driver first-upload overhead, not data
   volume.
5. **Font chain and atlas build after the database: 3.494 ms, 3.1%.** Sorting 2,470
   candidate faces and parsing the 2.8 MB bundled primary face costs 1.878 + 1.616
   ms.
6. **First frame drawing: 2.720 ms, 2.4%.** First egui run and tessellation is
   1.937 ms; grid drawing, shell paint, submit and present are about 0.77 ms.

Smaller setup costs are event loop 2.68 ms, window 1.33 ms, shell 0.86 ms, `Shell::new`
1.14 ms, relayout 0.54 ms, pipeline creation 0.61 ms, and pre-main loader 1.61 ms.
The startup frame itself costs 0.759 ms to draw; its 9.942 ms presentation wait is the
last display refresh wait.

## Startup optimization (2026-12-21)

Two startup costs from the profile were changed:

- **Bundled fonts only at startup.** `font::database()` no longer calls
  `load_system_fonts()`. It loads only the bundled terminal face (with bundled Roboto
  already used by the shell), so the ~50 ms system font scan is gone from startup.
  Configs that name a system font fall back to the bundled face for now; changing to
  system fonts is left for a later change and must not block startup when added.
- **Poll pty output before the first frame.** `App::draw` polls pending session output
  once before composing the first frame, so the first presented frame can carry the
  shell prompt instead of drawing an empty frame and waiting for it to be shown.

Full harness verification:
`CARGO_NET_OFFLINE=true BENCH_ALLOW_WINDOW=1 LATENCY_REFRESH_HZ=60 ./scripts/bench.sh all`.
Raw run: `docs/perf/runs/20261221T210907-all.txt`. Same machine, upstream rev
`01821526971234923bc13a67bb3296556b56260f` and toolchain as the baseline; TryBit commit
`0645750` plus the harness and startup changes.

| Metric | Before | After | Change |
|---|---|---|---|
| Start to first presented frame, default, median of 10 | 111.475 ms | 50.607 ms | -54.6% |
| Start to first presented frame, rich, median of 10 | 113.322 ms | 53.987 ms | -52.4% |
| Binary, stripped | 13,739,248 B | 13,628,280 B | -110,968 B |
| Size ratio to upstream | 0.469 | 0.465 | met (target 0.55) |
| Idle RSS, default / rich | 33,764 / 33,904 kB | 30,656 / 31,260 kB | -9.2% / -7.8% |
| Full-scrollback RSS, default / rich | 37,228 / 37,308 kB | 34,524 / 35,720 kB | -7.3% / -4.3% |
| Throughput 200 MB, default / rich | 7,114 / 7,499 ms | 7,080 / 7,432 ms | -0.5% / -0.9% |
| Echo drawn p50 / p95, default | 0.337 / 0.437 ms | 0.335 / 0.425 ms | unchanged range |
| Echo drawn p50 / p95, rich | 0.395 / 0.520 ms | 0.391 / 0.496 ms | unchanged range |
| Echo presented p95, default / rich | 16.902 / 17.228 ms (1.01 / 1.03 frames) | 17.232 / 16.900 ms (1.03 / 1.01 frames) | met (2-frame limit 33.33 ms) |

Notes on the verification run:

- Upstream start to shell was 42.0 ms median in this run (TryBit's row is first
  presented frame, so the two end points still differ). Rich start is 53.987 ms.
- Ratios in this run: idle RSS 0.260 (upstream 118,024 kB), full RSS 0.280 (upstream
  123,348 kB), throughput 1.19 speed default and 1.14 rich (upstream 8,440 ms,
  23 MB/s). All size, memory, throughput and latency budgets remain met.
- Echo parity against this session's upstream painted value (p50 0.448 ms, p95
  4.045 ms) is 0.75 at p50 and 0.11 at p95 for the default run, and 0.87 / 0.12 for
  rich. The row is well inside the 2-frame limit at the private rig's 60 Hz.
- UI action timings in this run: drawn p50 12.029 ms, p95 50.699 ms; `close_pane` is
  still the 50.699 ms outlier. This row is a feature baseline, not a budget row.
- The owner's 180 Hz display and dropped-frame counting were not measured, as in the
  baseline run.

## Harness review re-check (2026-12-21)

Re-run after the harness and startup cleanup: the startup probe now writes a `startup`
line (instead of `startup_us=0 ...`), the session poll loop is one helper, the harness
throughput output has no duplicate line, and the upstream latency build restores the
baseline on failure. Command:
`CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=2 BENCH_ALLOW_WINDOW=1 LATENCY_REFRESH_HZ=60 ./scripts/bench.sh all`.
Raw run: `docs/perf/runs/20261221T214022-all.txt`. Same machine, upstream rev
`01821526971234923bc13a67bb3296556b56260f` and toolchain; TryBit commit `0645750` plus
the uncommitted harness and startup changes.

| Metric | Upstream | TryBit | Ratio | Verdict |
|---|---|---|---|---|
| Binary, stripped | 29,288,336 B | 13,628,184 B | 0.465 | met (at most 0.60; 0.55 target met) |
| Idle RSS | 117,440 kB | 30,696 kB default; 31,332 kB rich | 0.261 default; 0.267 rich | met (at most 0.70) |
| Full-scrollback RSS | 125,056 kB | 34,528 kB default; 34,968 kB rich | 0.276 default; 0.280 rich | met (at most 0.70) |
| Cold start, median of 10 | start to shell 43 ms (39, 41, 42, 42, 43, 43, 43, 43, 45, 49) | first presented frame default 50.892 ms (44.991–53.419); rich 54.067 ms (49.720–57.391) | not computed directly (different end points) | TryBit first-frame measured; upstream is a lower bound |
| Throughput, 200 MB | 8,487 ms, 23 MB/s | 7,257 ms, 27 MB/s default; 7,667 ms, 26 MB/s rich | 1.17 speed default; 1.11 rich | met (at least 1.00) |
| Echo latency, private 60 Hz, 200 keys | painted p50 0.447 ms, p95 3.499 ms | default drawn p50 0.333 / p95 0.428 ms, presented p50 8.941 / p95 16.972 ms (1.02 frames); rich drawn p50 0.389 / p95 0.527 ms, presented p50 9.767 / p95 16.777 ms (1.01 frames) | default 0.75 at p50, 0.12 at p95; rich 0.87 at p50, 0.15 at p95 | parity met; 2-frame limit met (limit 33.33 ms at 60 Hz) |
| UI actions, rich, 10 chords | not reported | drawn p50 3.819 ms, p95 50.707 ms (0.23 / 3.04 frames); handover p50 3.923 ms, p95 50.789 ms (0.24 / 3.05 frames) | n/a | baseline only (not a budget row); see per-action note |

Notes on the run:

- **`startup` line checked end to end:** all 20 TryBit start runs (10 default, 10 rich)
  wrote a `startup` line with `echo_us`, `drawn_us`, `present_us`, `presented_us` and a
  real `presented_wall_ns`, and the harness parsed each one to its first presented
  frame. Every rich run also passed the two-tab session restore check. Echo logs had
  201 key samples plus the `startup` line.
- **UI action timings:** `palette` 7.325 ms, `escape` p50 3.577 / p95 5.063 ms,
  `settings` 4.346 ms, `sidebar` p50 3.819 / p95 3.935 ms, `snippet_group` 3.702 ms,
  `split_horizontal` 2.852 ms, `close_pane` 50.707 ms (3.04 frames), all key-to-drawn.
  `close_pane` is still the only large outlier.
- **Startup and budgets:** default 50.892 ms and rich 54.067 ms are close to the earlier
  50.607 ms and 53.987 ms; all size, memory, throughput and latency budgets stay met.
- The owner's 180 Hz display and dropped-frame counting were not measured, as before.

## Comparison rule

- Every metric is reported as a pair: upstream value, TryBit value, ratio.
- A ratio is a claim only with the machine, the toolchain, the rev and the command line in the same table.
- Two runs that differ by more than 10% are re-run before a number is written down.
- A metric we could not measure is written as "not measured" with the reason. It is not estimated.

## v1 budgets
Frozen on 2026-12-11 against the baseline above. A change to a budget needs the owner's approval. One change has been made: the input-latency budget, by the owner on 2026-12-12 ("Budget change" above).

Targets, all relative to the phase 1 baseline. Measured on the final 1.0.0 build on 2026-12-17; see "V1 release measurements" above. All six targets were met on 1.0.0. The 1.1.0 run met five of six and missed latency parity in its session; see "1.1.0 release measurements" above.

| Metric | v1 target |
|---|---|
| Binary size | at most 0.60 of upstream |
| Idle RSS | at most 0.70 of upstream |
| Full-scrollback RSS | at most 0.70 of upstream |
| Cold start | at most 1.00 of upstream |
| Input-to-photon p95 | at most 1.00 of upstream at the same display rate, and at most 2 frames; measured on `2560x1440@180.00`, where 2 frames are 11.111 ms; 1.0.0 private 60 Hz run: 2-frame met (1.00 frames p95, 16.745 ms), parity met (0.89 at p50, 0.58 at p95) |
| Throughput | at least 1.00 of upstream |

Rationale for the ratios: we remove the GUI layer and Lua, and keep the emulator, so memory and binary size should fall by construction, while input latency and throughput are set by the emulator and must not regress. A ratio we cannot meet is evidence that the UI replacement is heavier than the UI we removed, which is a design problem and not a marketing one.

## Commands

| Purpose | Command |
|---|---|
| Build both binaries | `./scripts/bench.sh build` |
| All six metrics | `./scripts/bench.sh all` |
| One metric | `./scripts/bench.sh one <start\|size\|rss-idle\|rss-full\|latency\|throughput>` |
| Build patched upstream latency binary | `./scripts/bench.sh build-upstream-latency` |
| Compare with the last recorded run | `./scripts/bench.sh compare` |
| Compare two recorded runs | `./scripts/bench.sh compare <old> <new>` |
| Input latency, private 60 Hz rig | `./scripts/latency.sh <log> ./target/release/trybit-terminal` |
| Input latency, owner's display | `./scripts/latency-real.sh <log> ./target/release/trybit-terminal`, with the window clicked once |

The scripts are `scripts/bench.sh` and `scripts/upstream.sh`. A metric that needs a window refuses to run unless `BENCH_ALLOW_WINDOW=1` is set, and a metric we cannot take prints the reason instead of a number.

## Report format

One table per run, fields `metric | upstream | trybit | ratio | verdict`, and a line under it naming machine, rev and date. A phase that touches rendering, input, the emulator adapter or scrollback policy runs `all` and adds the table to `progress.md`.
