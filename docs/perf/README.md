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
| Cold start to first frame | not measured | needs a window on the desktop |
| Idle RSS | not measured | needs a window on the desktop |
| Full-scrollback RSS | not measured | needs a window on the desktop |
| Input-to-photon latency | not measured | needs a window and a key injector |
| Throughput | not measured | needs a window on the desktop |

The five window metrics are the only ones left in phase 1, and they are blocked on one question for the owner: may a WezTerm window sit on the desktop for about four minutes while it is measured?

## The six metrics

1. Cold start to first frame. From process start to the first presented frame with a shell prompt, median of ten runs, measured by the app's own timestamp and confirmed with `strace -T` on the first `write` to the display socket.
2. Binary size. `strip`ped release binary, bytes, plus installed data directory size.
3. Resident memory at idle. Shell prompt, no output, five minutes after start, `VmRSS` from `/proc/<pid>/status`.
4. Resident memory with a full scrollback. After `seq 1 2000000`, once the scrollback limit is reached.
5. Input-to-photon latency. A key press to the frame that shows its echo, p50 and p95 of at least 200 presses, using the same injector for both binaries.
6. Throughput. Time to consume a 200 MB high-volume output file (`cat` of a generated text file), reported as MB/s and as dropped-frame count during the run.

## Comparison rule

- Every metric is reported as a pair: upstream value, TryBit value, ratio.
- A ratio is a claim only with the machine, the toolchain, the rev and the command line in the same table.
- Two runs that differ by more than 10% are re-run before a number is written down.
- A metric we could not measure is written as "not measured" with the reason. It is not estimated.

## v1 budgets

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
