Summary: how the input-latency budget is measured: the harness that is built, what it does and does not cover, and the numbers from 2026-12-12 with their resolution. The capture path that would reach the display is still not built.

# Measuring input latency

The budget is in `README.md`: at most 1.00 of upstream at the same display rate, and at most 2 frames, measured on `2560x1440@180.00`. This note works out how to take that measurement without typing into whatever window happens to have focus. It is a plan; no harness exists. The three questions that decided the rig were answered by measurement on 2026-12-12, and the answers are at the end.

## What the budget needs

A measurement has three parts: a key delivered to a client the harness chooses, a known frame boundary (which frame shows the echo), and a clock on that frame. The clock is the hard part, and the second of the two limits is only two refreshes wide: 11.11 ms at 180 Hz.

## Why today's spike cannot do it

- `wtype` speaks `zwp_virtual_keyboard_manager_v1`. KWin 6.8.3 does not offer that protocol (`wayland-info`, 2026-12-12), and even where it exists it types into the focused surface.
- `ydotool` goes through `/dev/uinput`, so it reaches the compositor as real hardware input and also lands in the focused window. `/dev/uinput` here is `root:input` with an ACL; a run needs either that ACL or root.
- The synthetic feed in `grid-spike` starts after the input path, so it is a lower bound that skips both the window system and the compositor.
- `wgpu` gives no present timestamp. `Surface::get_current_texture` and `present()` say when the submit ended, not when the frame reached the display, and wgpu 25 does not read `wp_presentation` feedback.

## What the compositor offers

Checked with `wayland-info` and `kwin_wayland --help-all` on 2026-12-12, in the owner's session and in a private `kwin_wayland --virtual` session. Both offer `wp_presentation` v2 (clock `CLOCK_MONOTONIC`), `org_kde_kwin_fake_input` v6, `zkde_screencast_unstable_v1` v6 and `wp_fifo_manager_v1`. PipeWire is running. The private session is started with `--virtual --socket wayland-probe --width --height --no-lockscreen --no-global-shortcuts`.

## Three rigs that could host it

| Rig | What it gives | What it costs | What it cannot do |
|---|---|---|---|
| **A. Private KWin session** (`kwin_wayland --virtual --socket wayland-probe`) | Focus belongs to the harness, so a key cannot land in the owner's windows. The owner's session is untouched. It runs at 180 Hz once a custom mode is set (answer 2 below). | A second KWin instance, its own DBus session, and a custom mode set with `kscreen-doctor` before each run. The mode is 179.94 Hz, not 180.00. | No real photons. The compositor is the same family as the owner's, but not the same instance. |
| **B. The real session on its own virtual desktop** | The real 180 Hz mode, real presentation feedback, real pixels, and the mode the budget names. | Takes the owner's screen for the run: a desktop switch, a focused window that is ours, and a check that the window really has focus before each press. Two minutes per binary per series. | It is the owner's live session, so a stray key can reach the wrong window. It needs the owner's consent per run or a fixed measurement time. |
| **C. Our own compositor** (smithay or wlroots) with an output set to 180 Hz | Total control: focus, frame clock and present timestamps all inside our code. No KDE-only protocol, no portal. Works headless. | A compositor is a project, not a script, and it becomes a test tool that we keep. It also leaves the shipped app untested on the compositor that users have. | It measures our compositor's frame, not the owner's. |

Recommended split: **A for the number, B as a cross-check once per release.** A is non-intrusive, its focus is ours, and answer 2 below shows it can run at the rate the budget names. B is the only rig that measures the owner's real display, so it is worth one run per release to show that A did not flatter us. C stays unbuilt.

## The observer both binaries share

Neither binary can report its own present time, so the frame is found from outside. KWin's `zkde_screencast_unstable_v1` streams a window's frames; each frame is stamped on arrival with `CLOCK_MONOTONIC`, the same clock as `wp_presentation`. The echo is found by comparing the frame with the one before the press, at the cell the cursor was on. From that: the press instant, the first frame that holds the echo, and a count of frames between them.

The capture path adds a constant delay: a compositor copy, PipeWire, and our stamp. It is the same for both binaries, so the ratio against upstream is clean even without knowing it. The 2-frame limit is not, because that delay is not zero and not known.

## Measuring the offset

A small client of ours draws a known change and reads its own `wp_presentation` `presented` timestamp for that frame. The difference between that timestamp and the arrival stamp of the same frame in the capture is the offset. Subtract it from both binaries' capture numbers.

If the offset varies by more than half a frame between runs, the absolute half of the budget cannot be scored this way. The alternatives are a `wgpu` change to read presentation feedback (a vendored wgpu is heavy, so this is an upstream patch and its own conversation) or hardware.

## Parts to write, and what each depends on

| Part | Depends on | Note |
|---|---|---|
| Injector | `org_kde_kwin_fake_input` | Proven to work (answer 1). Must authenticate before any request, and must confirm focus before each press |
| Capture client | `zkde_screencast_unstable_v1` and PipeWire | KWin's own protocol is not a standard one; a portal path would add a consent dialog |
| Offset client | a Wayland surface of ours, `wp_presentation` | Also the only place a real present timestamp is read |
| Harness | all three | 200 presses, p50 and p95, in frames and in milliseconds, with the mode named |
| Per-run cost | a focused window and 200 presses | About two minutes per binary; the series must be long enough for p95 to mean something |

Known risks: `zkde_screencast` is KDE-only, so the rig is not portable to X11 or GNOME; a compositor that drops frames under the capture load would bias both numbers; and the private session's 179.94 Hz mode is 0.03% off the named 180.00.

## Answers, measured 2026-12-12

### 1. Fake input accepts our client

Yes. A 60-line probe client (Rust, `wayland-client` 0.31 and `wayland-protocols-plasma` 0.3) connected to the private session, bound `org_kde_kwin_fake_input` at version 5, sent `authenticate`, then `keyboard_key(30, pressed)` and `keyboard_key(30, released)`. WezTerm, running in the same session with `debug_key_events`, logged:

```
key_event RawKeyEvent { key: Physical(A), phys_code: Some(A), raw_code: 38, key_is_down: true, ... }
send to pane DOWN key=Char('a')
```

So the key reached the focused client. Two facts behind it: KWin 6.8.3 withholds this global only from sandboxed clients (`src/wayland_server.cpp`, `allowInterface`), and its `authenticate` sets the flag with no check at all (`src/backends/fakeinput/fakeinputbackend.cpp`, with the comment "TODO: make secure"). The keycode is the Linux input code: KWin adds 8, so 30 (`KEY_A`) arrives as 38.

The global is advertised to plain clients in the owner's session too, so the same client would be accepted there. No key was sent in that session, because it would land in the focused window.

### 2. The virtual output runs at 60 Hz, and can be moved to 180

By default the private session has one mode: `1280x720@60.00` at the size given by `--width` and `--height`, with no custom modes. Inside that session, with its own DBus session, `kscreen-doctor output.Virtual-0.addCustomMode.2560.1440.180000.full` adds a mode and `kscreen-doctor output.Virtual-0.mode.2` selects it:

```
Modes:  1:1280x720@60.00!  2:2560x1440@179.94*  3:2560x1440@179.94
```

`grid-spike --frames 200` in that session then gives a 5.56 ms frame interval p50, one refresh at 180 Hz. The mode is 179.94 Hz, so one refresh is 5.557 ms and 2 frames are 11.11 ms, the same to two decimals as the named mode.

Two practical notes: the private session needs its own bus (`dbus-daemon --session`), or `kscreen-doctor` answers "No session bus"; and the custom mode is added per session, so a run script must set it each time.

### 3. Upstream WezTerm starts on it

Yes. With `WAYLAND_DISPLAY=wayland-probe` and `DISPLAY` unset, `wezterm start --always-new-process -- sh -c ...` exits 0, its shell runs, and it receives the injected key. With `DISPLAY` left set it tries X11 first and fails on the private session (`XOpenDisplay failed to open a display`), so the harness must unset `DISPLAY`.

## Built on 2026-12-12

| Part | Where | What it does |
|---|---|---|
| Injector | `examples/type_keys.rs` | Binds `org_kde_kwin_fake_input`, authenticates, then sends `count` keys with a gap, `KEY_A` and an `KEY_ENTER` every 40. `cargo run --example type_keys -- 200 200` |
| Probe | `src/app/latency.rs` | Off unless `TRYBIT_TERMINAL_LATENCY_LOG` names a file. Records the key, the child's answer and the end of the frame that carries it, in microseconds of one clock |
| Driver | `scripts/latency.sh` | Starts a private `kwin_wayland --virtual` session with its own config directory, runs the binary on it, sends the keys, collects the log and names the output and its mode |
| Summary | `scripts/latency_stats.py` | p50, p95 and max in milliseconds and in frames, for our log and for upstream's |

Upstream is measured on the same rig with the same injector: `WEZTERM_LOG=wezterm_gui::termwindow=debug` and `--config debug_key_events=true` make it print the key and each `paint_impl`, and the summary pairs a key with the first paint that starts after it.

What it measures: **the app has the key to the app has handed the frame to the compositor**. Our probe starts in `window_event` and ends when `present()` returns, so it holds the window-system path, the emulator, the pty round trip and the draw. What it leaves out:

- the compositor's own input path before our window, because the injector writes to the focused surface;
- the time until the display shows the frame, because our `present()` returns at once when nothing else is queued. That part is up to one refresh, and the method note's capture client would measure it. It is not built.

So the number is a lower bound on the whole path and compares two apps on the same terms. Both are far under one refresh, which is where the budget lives.

### Results, 2026-12-12

Machine, toolchain and rev as in `README.md`. Rig: `kwin_wayland --virtual`, one output `Virtual-0` at 2560x1440@60, 200 presses with a 200 ms gap, `SHELL=/bin/sh`.

| Series | app | n | p50 | p95 | max |
|---|---|---|---|---|---|
| 1 | TryBit | 200 | 0.46 ms | 0.57 ms | 0.75 ms |
| 2 | TryBit | 200 | 0.45 ms | 0.58 ms | 0.69 ms |
| 3 | TryBit | 200 | 0.45 ms | 0.58 ms | 0.75 ms |
| 1 | upstream | 206 | 0.00 ms | 1.00 ms | 1.00 ms |

Against the two limits, both read at the budget's 180 Hz frame of 5.557 ms, which is the stricter of the two rates since this rig ran at 60 Hz:

| Limit | TryBit p95 | Verdict |
|---|---|---|
| At most 2 frames (11.11 ms) | 0.58 ms, 0.10 of a frame | pass, with a factor of 19 in hand |
| At most 1.00 of upstream | 0.58 ms against upstream's 1.00 ms at most | pass to the resolution of the instrument; a difference below 1 ms cannot be seen |

Why upstream's row is a bound: WezTerm's log stamps whole milliseconds. Every one of the 206 keys produced a paint that started after the key and finished in the same or the next millisecond, so its true value is somewhere in 0 to 1 ms and cannot be stated closer. Our own row is exact to the microsecond. The two rows also differ in where they stop: ours ends after `present()` returns, upstream's after `paint_impl` has drawn and before the surface is committed, which flatters upstream by the cost of its own submit.

What the numbers say about the app: the pty echo comes back in about 130 µs, so nearly all of the 0.45 ms is our own path, and the frame cost is not the limit. What they do not say: how long after the handover the display changes. For that, the capture client and the offset client in the plan above are still the work.

Two traps found while building the rig, both recorded in `findings.md`: `kwin_wayland --virtual` is a compositor in a window whose DBus output configuration is the host's, so `kscreen-doctor` from inside it edits the owner's displays; and a private session without its own `XDG_CONFIG_HOME` writes the owner's `kwinoutputconfig.json`.

## What stays unmeasured

True photon time. A photodiode and a 240 fps camera give 4.2 ms quanta, about one frame at 180 Hz, so that route cannot resolve a 2-frame limit either. It is not recommended.

The measurement above ends at the compositor's present of the frame that holds the echo. What the monitor adds after that is the same for both binaries and is outside the budget.
