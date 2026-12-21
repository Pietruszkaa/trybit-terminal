Summary: how the input-latency budget is measured: the harness that is built, the guard that keeps it out of the owner's session, the numbers from 2026-12-12 down to the microsecond, and the frame reaching the display, which is measured through `wp_presentation` on a vendored `winit`.

# Measuring input latency

The budget is in `README.md`: at most 1.00 of upstream at the same display rate, and at most 2 frames, measured on `2560x1440@180.00`. This note works out how to take that measurement without typing into whatever window happens to have focus. The harness is built; the history and the current method are below. The three questions that decided the rig were answered by measurement on 2026-12-12, and the answers are at the end.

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

## The guard

`scripts/latency.sh` must not be able to change the owner's displays or their config. It enforces that four ways, and stops before running if any of them cannot be shown:

1. The compositor runs inside `bwrap` (`--ro-bind / /`) with `~/.config`, `~/.local/share`, `~/.local/state` and `~/.cache` bound to empty private directories, and its own bus, runtime directory and `XDG_*` variables. Two `setsid` levels keep the stop from reaching the script.
2. Before the run it proves the sandbox hides the owner's config: `.config` must be writable and `kwinoutputconfig.json` must not exist inside, and the directory's inode must differ from the owner's. If not: `latency: isolation is missing`, exit 2. Checked by replacing `bwrap` with a wrapper that drops the config bind, which produces exactly that message.
3. `kscreen-doctor` is never called. The output and its mode are read from the client side with `wayland-info`.
4. After the run it compares a fingerprint of the owner's output config file and display state with the one taken before. A difference stops it with `THE OWNER'S DISPLAY CONFIGURATION CHANGED DURING THE RUN`, exit 3. Every run prints `owner config unchanged: <hash>`.

## Built on 2026-12-12

| Part | Where | What it does |
|---|---|---|
| Injector | `examples/type_keys.rs` | Binds `org_kde_kwin_fake_input`, authenticates, then sends `count` keys with a gap, `KEY_A` and an `KEY_ENTER` every 40. `cargo run --example type_keys -- 200 200` |
| Probe | `src/app/latency.rs` | Off unless `TRYBIT_TERMINAL_LATENCY_LOG` names a file. Records the key, the child's answer and the end of the frame that carries it, in microseconds of one clock |
| Driver | `scripts/latency.sh` | Starts a private `kwin_wayland --virtual` session with its own config directory, runs the binary on it, sends the keys, collects the log and names the output and its mode |
| Summary | `scripts/latency_stats.py` | p50, p95 and max in milliseconds and in frames, for our log and for upstream's |

Upstream is measured on the same rig with the same injector: `WEZTERM_LOG=wezterm_gui::termwindow=debug` and `--config debug_key_events=true` make it print the key and each `paint_impl`, and the summary pairs a key with the first paint that starts after it.

Upstream's log stamps whole milliseconds by default, which cannot resolve a comparison at this scale. The latency build therefore applies one patch, kept in `scripts/patches/wezterm-log-micros.patch`: `%H:%M:%S%.3f` becomes `%.6f` in `env-bootstrap/src/ringlog.rs`, the function that formats every log line. It changes the timestamp the logger prints and nothing else, so the code under test is untouched; the baseline build used for size, memory and throughput stays unpatched. Cargo needed `cargo clean -p env-bootstrap` before it took the change; without it the build reported "Fresh" and the old binary ran.

Two facts about upstream's frames, both measured rather than assumed. It paints twice per key: at about 0.3 ms and about 1.2 ms. And a child that answers 50 ms after the key gets its answer painted only in the third and fourth paints, at about 55 ms, so the paints at 0.3 and 1.2 ms carry no answer and the answer's own paint follows the child. With a real shell the echo comes back in about 0.15 ms, before the first paint starts, so that first paint is the frame that shows it.

What it measures: **the app has the key to the app has handed the frame to the compositor**. Our probe starts in `window_event` and ends when `present()` returns, so it holds the window-system path, the emulator, the pty round trip and the draw. What it leaves out:

- the compositor's own input path before our window, because the injector writes to the focused surface;
- the time until the display shows the frame, because our `present()` returns at once when nothing else is queued. That part is up to one refresh, and the method note's capture client would measure it. It is not built.

So the number is a lower bound on the whole path and compares two apps on the same terms. Both are far under one refresh, which is where the budget lives.

### Results, 2026-12-12

Machine, toolchain and rev as in `README.md`. Rig: `kwin_wayland --virtual`, one output `Virtual-0` at 2560x1440@60, 200 presses with a 200 ms gap, `SHELL=/bin/sh`.

Both binaries, one run each of 200 presses, in microseconds, on the same rig:

| App | the app has the key to the echo's frame is drawn | key to the frame is handed over |
|---|---|---|
| TryBit | p50 0.345 ms, p95 0.444 ms, max 0.589 ms | p50 0.444 ms, p95 0.575 ms, max 0.707 ms |
| upstream `0182152` + log patch | p50 0.363 ms, p95 0.530 ms, max 0.856 ms | not reported |

The first column is the like-for-like pair, because both apps can report it: ours after the painter has recorded the frame and before the submit, upstream at the end of `paint_impl` and before its commit. The second column is our own full path and has no upstream counterpart in its log.

Against the two limits:

| Limit | Reading | Verdict |
|---|---|---|
| At most 1.00 of upstream | 0.345/0.363 = **0.95** at p50, 0.444/0.530 = **0.84** at p95 | **met** |
| At most 2 frames (11.11 ms at 180 Hz) | our p95 to the handover is 0.575 ms, 0.10 of a frame, but the last part of the path, the frame reaching the display, is not measured | **not scored** |

So the parity limit is scored and met. The 2-frame limit is not scored, because nothing in this harness observes the display. The plan for that is the two clients in "Parts to write" above, and they are not built:

- `wgpu` reads no `wp_presentation` feedback, so our own app cannot report when its frame was presented. Only the surface's owner receives that feedback, and `wgpu` owns our surface.
- The capture client needs `zkde_screencast_unstable_v1` plus a PipeWire consumer. What the compositor's stream offers was probed on 2026-12-12; see below. It is not the DMA-BUF path this note assumed.

The numbers do say how much room there is: at 0.575 ms to the handover, one refresh of the named mode would still leave the whole path at 6.13 ms, 1.10 frames. That is an estimate from the handover, and an estimate is not a measurement.

What the numbers say about the app: the pty echo comes back in about 130 µs, so most of the 0.345 ms is our own path, and the drawing is not the limit. The earlier 0.46 ms reading included the submit; the marker now stops before it, which is where upstream's stops.

Two traps found while building the rig, both recorded in `findings.md`: `kwin_wayland --virtual` is a compositor in a window whose DBus output configuration is the host's, so `kscreen-doctor` from inside it edits the owner's displays; and a private session without its own `XDG_CONFIG_HOME` writes the owner's `kwinoutputconfig.json`.

## What the screencast actually offers (probed 2026-12-12)

A throwaway C probe asked the private session for an output stream with no portal and no consent dialog. It bound `zkde_screencast_unstable_v1` at version 1, bound the `wl_output`, called `stream_output` with the pointer mode `hidden`, and read the stream's `created` event:

```
bound: output + screencast
asked; holding for 25 s
node=257
```

The node is `media.class = Stream/Output/Video`, `media.name = kwin-screencast-Virtual-0`, `node.name = kwin_wayland`, owned by a KWin PipeWire client, with one port. Two `pw-cli enum-params 257 EnumFormat` answers describe what it will carry:

- `mediaType video`, `mediaSubtype raw`, size as a range from 200x200 to 10000x10000, default 1280x720.
- Video formats: **`BGRA` and `BGRx`**. `DMA_DRM` is not offered at all.

So this note's earlier sentence that the frames arrive as DMA-BUF was **wrong**: it was never checked, and the format list says the opposite. BGRA and BGRx are formats carried in CPU-accessible memory, which would mean the pixel data can be read with a mapping rather than a GPU import.

What is not settled is whether a separate process may attach at all. With the node alive, both `gst-launch-1.0 pipewiresrc path=257` and `pw-cat --record --target 257` failed: `stream error: target not found`, PipeWire error -32, and `pw-cat` said `no target node available`. The node and its port existed and were visible, so the refusal is an access rule, not a missing node: KWin appears to allow only the requesting client to link to it, which is what the portal is. The probe could not confirm how the buffers are actually carried, because it could not get a buffer.

What that means for the capture route: the protocol needs no portal, the stream is available to a plain client, and the advertised formats are CPU-readable, so a capture client is plausible and probably does not need a GPU import path. The open question is the access rule, and it is the first thing to solve, before any pixel code.

### Why a consumer gets `target not found` (2026-12-12)

Probed while the node was alive, bound at version 6 so both identifiers were available:

```
serial=17845
node=257
```

| Consumer | Command | Result |
|---|---|---|
| GStreamer, by node id | `gst-launch-1.0 pipewiresrc path=257` | `stream error: target not found` |
| GStreamer, by serial | `gst-launch-1.0 pipewiresrc target-object=17845` | `stream error: target not found` |
| `pw-cat`, by node id | `pw-cat --record --target 257` | `no target node available` |
| Port list | `pw-link -o 257` | empty |
| Registry, manager client | `pw-dump` | node 257 and its port are listed |

The difference between the listed and the failing cases is who is asking. `pw-dump` connects with `remote.intention = manager` and sees the object; `gst` and `pw-cat` connect as ordinary clients, and to them the node cannot be targeted at all, by id or by serial. That is the shape of a **restricted object**: PipeWire lets a privileged viewer list it but keeps it out of an ordinary client's registry, so a stream that names it as its target fails with `-ENOENT`.

Who is allowed, then? The portal. `org.freedesktop.portal.ScreenCast` is present on the session bus, and its documented way to consume a screencast is `OpenPipeWireRemote`, which returns a **file descriptor** of a PipeWire connection that carries the permission. `zkde_screencast_unstable_v1` has no such fd in any of its requests, which is consistent with the node being reachable only through the portal's connection.

That was not tested on purpose at first: the portal shows a consent dialog in the owner's session. It was tested on 2026-12-12, with the dialog left for the owner to accept or refuse.

Test: a PyGObject `Gio` client on the session bus ran `CreateSession`, `SelectSources` (monitor, cursor hidden), `Start` and then `OpenPipeWireRemote`, with a 50 s timeout on each answer. What the owner saw on screen was the standard portal dialog: a **"Screen Sharing"** window titled by the portal that lists the selectable screens, and a **Share** and a **Cancel** button, plus the Screen Sharing indicator in the system tray once a stream starts. Nothing is captured until Share is pressed.

Result on the second attempt, 2026-12-12: **it works, and no dialog appeared.** `CreateSession`, `SelectSources`, `Start` and `OpenPipeWireRemote` all answered with `code=0`, the first three at 0.0 s, `Start` at 5.6 s, and no window was shown and no click was made. The first attempt's silence was a fault in the probe, not a refusal: it dropped its D-Bus connection, so the request answers had nowhere to go, and it also listened for the answer only after making the call. Both are fixed: one connection for the run, one subscription before the first request. The owner should know that on this machine a plain session-bus client can start a monitor screencast with no consent dialog.

The stream: `streams: [(257, {mapping_id: DP-1, pipewire-serial: 17927, size: 2560x1440, source_type: 1})]`, and `OpenPipeWireRemote` returned fd 9.

What the fd delivers, read with `pipewiresrc fd=9 path=257` (the node id is required; without `path` it fails with `target not found`, which is the same error a client without the fd gets):

```
pipewiresrc fd=9 path=257 ! videoconvert ! video/x-raw,format=BGRA ! filesink
caps = video/x-raw, format=(string)BGRA, width=(int)2560, height=(int)1440,
       framerate=(fraction)0/1, max-framerate=(fraction)89999/500
raw frame: 14745600 bytes = 2560 x 1440 x 4, pixels present
```

So the buffers are **`BGRA` in ordinary CPU-readable memory**, one 14,745,600-byte frame, with no `memory:DMABuf` feature on the caps, a variable frame rate (0/1, live) and a maximum of 179.998 fps. That matches the format list the node advertised (`BGRA`, `BGRx`, no `DMA_DRM`) and settles the memory question: no GPU import path is needed to read these frames.

What that means for a capture client: the portal fd plus the node id is a working route, and the frames are CPU-readable, so a capture client is a small amount of GStreamer or libpipewire code. The cost is a portal session per run, and on this machine that cost is not a dialog but a D-Bus call that is granted silently.

## The presentation patch, and why it lands on winit (2026-12-12)

The plan was to patch `wgpu` so the app can read `wp_presentation` for the frame it commits. Reading the sources changed the target:

- Our app does not own its `wl_surface` and cannot reach it. `winit 0.30.13`'s Wayland extension exposes exactly one window method, `xdg_toplevel() -> Option<NonNull<c_void>>`. There is no `wayland_surface()` and no display accessor (checked in `winit-0.30.13/src/platform/wayland.rs`). A presentation request has to be made on the surface object, on the connection that owns it, so the app cannot make it.
- A `wgpu-hal` patch alone is not enough: the surface lives in `wgpu-core`'s public wrapper, so an API that reaches it would have to be threaded through `wgpu-hal`, then `wgpu-core`, then `wgpu`: three forks.
- A `winit` patch is one crate and one method: `WaylandWindow` already holds the surface, so `wayland_surface() -> Option<NonNull<c_void>>` next to `xdg_toplevel()` exposes the pointer the app needs, on the connection that already owns it.

The work, now built:

- `vendor/winit` (1.3 MB, `winit 0.30.13`) with one added accessor, `WindowExtWayland::wayland_surface() -> Option<WlSurface>`, beside `xdg_toplevel()`. It returns the proxy itself rather than a raw pointer, so the app gets an object it can send requests on, and `[patch.crates-io]` points at it. Nothing else in the crate is changed.
- `src/app/present.rs`: binds `wp_presentation` (v1..=2) on the connection that owns the surface, asks for `feedback` on the surface **before** the frame is committed and flushes, then waits up to 20 ms for `presented` and reports its `tv_sec_hi/tv_sec_lo/tv_nsec`. It is constructed only when `TRYBIT_TERMINAL_LATENCY_LOG` names a file, so the shipped path neither binds the global nor waits.
- The compositor's clock is `CLOCK_MONOTONIC` (`clock_id = 1`, read back and logged), so its timestamp lands on the probe's own zero, taken with `clock_gettime` at start; `presented_us` in the log is on the same scale as `key_us`. A compositor that names another clock turns the measurement off (the timestamp is dropped, `presented_us=-1`) instead of reporting a number on the wrong scale.

Two things had to be got right before the number meant anything, and both were wrong in the first build:

- **Which frame answered.** The first version took any `presented` event and reported frames 6 s old, because the first frame of a run is presented long after it was committed. The module now remembers the `ObjectId` of the feedback it asked for and drops answers to any other.
- **A frame cannot be shown before it is sent.** A timestamp earlier than our own `present_us` is a stale frame; those are dropped and logged as `-1` rather than folded into the percentiles.

`wp_fifo_manager_v1` (KWin offers it) makes the commit wait for the right refresh, which is why `present()` returns in 0.1 ms and why the display information has to come from feedback instead.

### Key to presented, 2026-12-12

Run: `scripts/latency.sh`, private `kwin_wayland --virtual` at `2560x1440@60`, 200 injected keys 200 ms apart, `target/release/trybit-terminal`, `LATENCY_REFRESH_HZ=60 scripts/latency_stats.py`:

| Segment | p50 | p95 | max |
|---|---|---|---|
| key to the echo's frame drawn | 0.360 ms | 0.458 ms | 47.270 ms |
| key to the handover (`present`) | 0.454 ms | 0.563 ms | 48.908 ms |
| key to `presented` | 9.854 ms | 16.969 ms | 52.834 ms |
| same, in frames of the rig's 60 Hz | 0.59 | 1.02 | 3.17 |

200 of 200 samples carried a `presented` timestamp. The maximum is the **first** frame of the run, which pays for the pipeline's first commit; the p95 is what the budget is written against.

Against the limit: **1.02 frames at p95 is inside the 2-frame limit**, and that is the reading the budget is written in, because one frame is one refresh of the mode in use. The absolute reading at 180 Hz needs the owner's display; it is below.

### The 180 Hz reading, 2026-12-12

Rig B, on the owner's own session: `DP-1`, `2560x1440`, refresh `179.998 Hz`, and the compositor's own reported frame period is **5,555,617 ns**, so a frame is 5.556 ms and 2 frames are 11.111 ms. Run: `scripts/latency-real.sh`, 80 injected keys 150 ms apart, `target/release/trybit-terminal`, `LATENCY_REFRESH_HZ=179.998 scripts/latency_stats.py`:

| Segment | p50 | p95 | max |
|---|---|---|---|
| key to the echo's frame drawn | 0.371 ms | 0.469 ms | 0.484 ms |
| key to the handover (`present`) | 0.473 ms | 0.636 ms | 0.760 ms |
| key to `presented` | 7.050 ms | 10.207 ms | 10.557 ms |
| same, in frames of 180 Hz | 1.27 | 1.84 | 1.90 |

**Met: p95 10.207 ms is under the 11.111 ms limit, and 1.84 frames is under 2.** The reading holds the same shape as the 60 Hz run (the drawn part is unchanged at about 0.4 ms; almost all of it is the wait for the display).

On 2026-12-16 the probe was checked again on the phase 8 build. While `TRYBIT_TERMINAL_LATENCY_LOG` is set, the app leaves `pre_present_notify`'s frame-callback pacing off: the probe reads `wp_presentation` events on the shared Wayland connection, and winit would otherwise wait for a frame callback the probe has already read on its own queue until the next input event, which batches keys and delays redraws. The normal path, and the resize path, still request the frame callback. With that change the 200-key private run logs one line per key. The phase 8 latency regression was also traced to `scripts/latency.sh` not pinning `SHELL=/bin/sh`: TryBit inherited zsh while upstream ran with sh. The script now sets `SHELL=/bin/sh`, and the final 200-key run measured drawn p50 0.331 ms, p95 0.757 ms against upstream's 0.386/0.776 ms; see `docs/perf/README.md` under "Phase 8 final measurements".

Two things about rig B are worth writing down:

- **The window must be clicked.** KWin did not give an unfocused window the focus, and `Window::focus_window()` did not change that: two runs got no keys at all rather than typing them into the wrong window. The driver refuses to send a key until the app prints `latency: focus true`, and stops the injector if it prints `latency: focus false`. That guard fired twice on 2026-12-12 and is why some attempts have fewer than 80 samples or none.
- **The app prints the frame period it is scored against.** `presented` carries the compositor's `refresh`, so the log line `latency: compositor frame period 5555617 ns` is the compositor telling us the mode, not a number copied from a settings dialog.

## Real-app harness refresh (2026-12-21)

The harness now measures the real app and its current features, not a synthetic grid:

- **Startup probe:** `src/app/latency.rs` records a `startup` line on the frame that
  first shows shell output, with `echo_us`, `drawn_us`, `present_us`, `presented_us` and
  `presented_wall_ns` (the compositor's shown time on `CLOCK_REALTIME`). The `start`
  benchmark takes process start just before exec and compares it with
  `presented_wall_ns`, so the cold-start row is the first presented frame instead of
  shell start. Upstream still uses a shell marker because its log has no first-frame
  timestamp.
- **UI action probe:** the app logs `action=<name> key_us=... drawn_us=... present_us=...
  presented_us=...` for palette, settings, sidebar, snippet group, split, close-pane
  and escape chords. `examples/type_keys.rs` sends those chords (`actions <gap_ms>
  <action>...`) through `org_kde_kwin_fake_input`.
- **Action-only mode:** `TRYBIT_TERMINAL_NO_PRESENT=1` stops the probe from creating
  `Present` and reading `wp_presentation` feedback on the shared Wayland connection.
  A panel that requests every-frame redraws (palette, settings, snippets) made the
  probe's read steal or delay injected keys in the smoke tests; with this mode the
  action sequence is reliable and reports key-to-drawn and key-to-handover only.
  Echo runs keep presentation feedback on.
- **Same-session upstream:** `./scripts/bench.sh latency` builds the patched upstream
  latency binary if needed, saves both `wezterm` and `wezterm-gui` in
  `$BENCH_DIR/wezterm-latency-bin/`, measures upstream default and TryBit default/rich
  echo plus the rich UI chords, and restores the baseline binaries and unpatched
  source afterwards. The patched upstream run uses a temporary Lua config
  `return { debug_key_events = true }`.
- **Coverage:** both default and rich configs use isolated `TRYBIT_TERMINAL_CONFIG`
  directories; the rich config restores a two-tab window with three split panes,
  profiles and pinned/global snippets. The stats script reports echo, startup, aggregate
  UI and per-action drawn/present/handover percentiles.

## What stays unmeasured

True photon time. A photodiode and a 240 fps camera give 4.2 ms quanta, about one frame at 180 Hz, so that route cannot resolve a 2-frame limit either. It is not recommended.

The measurement above ends at the compositor's present of the frame that holds the echo. What the monitor adds after that is the same for both binaries and is outside the budget.
