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
| Input-to-photon latency | not measured | needs a photon timestamp; `wtype` and `ydotool` exist, but they type into the focused window and there is no frame source to time against |

Two honest notes on the numbers above. The start figure is **process start to a usable shell**, not to the first frame: upstream has no frame timestamp we can read, so it is a lower bound. The first idle run measured 111,280 kB with a cold font cache; the three runs above came after it. A ratio against these numbers is only valid when both binaries are measured the same way.

Dropped frames during the throughput run are not counted yet: it needs a frame counter we add with our own renderer in phase 3.

## The six metrics

1. Cold start to first frame. From process start to the first presented frame with a shell prompt, median of ten runs, measured by the app's own timestamp and confirmed with `strace -T` on the first `write` to the display socket.
2. Binary size. `strip`ped release binary, bytes, plus installed data directory size.
3. Resident memory at idle. Shell prompt, no output, five minutes after start, `VmRSS` from `/proc/<pid>/status`.
4. Resident memory with a full scrollback. After `seq 1 2000000`, once the scrollback limit is reached.
5. Input-to-photon latency. A key press to the frame that shows its echo, p50 and p95 of at least 200 presses, using the same injector for both binaries.
6. Throughput. Time to consume a 200 MB high-volume output file (`cat` of a generated text file), reported as MB/s and as dropped-frame count during the run.

## Renderer spike, phase 3 (2026-12-11)

`./target/release/grid-spike --frames 120`, 80x24 grid, 60 Hz display, vsync.

| Metric | GL | Vulkan |
|---|---|---|
| Frame interval p50 / p95 | 16.68 / 16.83 ms | 16.66 / 17.03 ms |
| CPU per frame p50 / p95 | 0.24 / 0.28 ms | 16.60 / 16.97 ms |
| `present()` p50 / p95 | 16.41 / 16.59 ms | 0.03 / 0.04 ms |
| Synthetic input to present p50 / p95 | 16.69 / 16.74 ms | 16.76 / 17.00 ms |

The `input-to-photon p95 <= 16 ms` budget below cannot be met on a 60 Hz display: one refresh is 16.7 ms, so the floor is already above the budget. The budget needs the owner's decision before phase 8. Every figure here is our own code measured against itself; the upstream comparison for input latency is still missing, because the upstream binary has no equivalent counter.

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

Not proven: that the output was at 60 Hz during the phase 3 runs. The arithmetic fits (16.67 ms is one refresh at 60 Hz), but no log records the earlier mode. The owner can confirm whether the refresh rate or HDR changed at 13:52 today.

Consequence for the budgets: `input-to-photon p95 <= 16 ms` is one refresh at 60 Hz, so it was never reachable on that mode. At 180 Hz one refresh is 5.56 ms and the budget is reachable in principle. The budget still needs the owner's decision, and it must name the display mode it is measured on.

## Comparison rule

- Every metric is reported as a pair: upstream value, TryBit value, ratio.
- A ratio is a claim only with the machine, the toolchain, the rev and the command line in the same table.
- Two runs that differ by more than 10% are re-run before a number is written down.
- A metric we could not measure is written as "not measured" with the reason. It is not estimated.

## v1 budgets
Frozen on 2026-12-11 against the baseline above. A change to a budget needs the owner's approval.

Targets, all relative to the phase 1 baseline. They are targets until phase 8 measures them.

| Metric | v1 target |
|---|---|
| Binary size | at most 0.60 of upstream |
| Idle RSS | at most 0.70 of upstream |
| Full-scrollback RSS | at most 0.70 of upstream |
| Cold start | at most 1.00 of upstream |
| Input-to-photon p95 | at most 16 ms and at most 1.00 of upstream |
| Throughput | at least 1.00 of upstream |

Rationale for the ratios: we remove the GUI layer and Lua, and keep the emulator, so memory and binary size should fall by construction, while input latency and throughput are set by the emulator and must not regress. A ratio we cannot meet is evidence that the UI replacement is heavier than the UI we removed, which is a design problem and not a marketing one.

## Commands

| Purpose | Command |
|---|---|
| Build both binaries | `./scripts/bench.sh build` |
| All six metrics | `./scripts/bench.sh all` |
| One metric | `./scripts/bench.sh one <start\|size\|rss-idle\|rss-full\|latency\|throughput>` |
| Compare with the last recorded run | `./scripts/bench.sh compare` |

The scripts are `scripts/bench.sh` and `scripts/upstream.sh`. A metric that needs a window refuses to run unless `BENCH_ALLOW_WINDOW=1` is set, and a metric we cannot take prints the reason instead of a number.

## Report format

One table per run, fields `metric | upstream | trybit | ratio | verdict`, and a line under it naming machine, rev and date. A phase that touches rendering, input, the emulator adapter or scrollback policy runs `all` and adds the table to `progress.md`.
