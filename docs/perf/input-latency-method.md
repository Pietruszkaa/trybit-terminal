Summary: how the input-latency budget will be measured: what a measurement needs, three rigs to host it with their costs, and the open questions. Nothing here is built.

# Measuring input latency

The budget is in `README.md`: at most 1.00 of upstream at the same display rate, and at most 2 frames, measured on `2560x1440@180.00`. This note works out how to take that measurement without typing into whatever window happens to have focus. It is a plan; no code exists for it.

## What the budget needs

A measurement has three parts: a key delivered to a client the harness chooses, a known frame boundary (which frame shows the echo), and a clock on that frame. The clock is the hard part, and the second of the two limits is only two refreshes wide: 11.11 ms at 180 Hz.

## Why today's spike cannot do it

- `wtype` speaks `zwp_virtual_keyboard_manager_v1`. KWin 6.8.3 does not offer that protocol (`wayland-info`, 2026-12-12), and even where it exists it types into the focused surface.
- `ydotool` goes through `/dev/uinput`, so it reaches the compositor as real hardware input and also lands in the focused window. `/dev/uinput` here is `root:input` with an ACL; a run needs either that ACL or root.
- The synthetic feed in `grid-spike` starts after the input path, so it is a lower bound that skips both the window system and the compositor.
- `wgpu` gives no present timestamp. `Surface::get_current_texture` and `present()` say when the submit ended, not when the frame reached the display, and wgpu 25 does not read `wp_presentation` feedback.

What the session does offer, checked with `wayland-info` and `kwin_wayland --help-all` on 2026-12-12: `wp_presentation` v2 (clock `CLOCK_MONOTONIC`), `org_kde_kwin_fake_input` v6, `zkde_screencast_unstable_v1`, `wp_fifo_manager_v1`, PipeWire running, and `kwin_wayland --virtual --width --height --output-count --no-lockscreen`.

## Three rigs that could host it

| Rig | What it gives | What it costs | What it cannot do |
|---|---|---|---|
| **A. Private KWin session** (`kwin_wayland --virtual --socket wayland-trybit`) | Focus belongs to the harness, so a key cannot land in the owner's windows. The owner's session is untouched. Same compositor family as the owner's desktop. | A second KWin instance to start and stop, plus a client and a capture stream inside it. | The virtual output's refresh is not a command-line option (only width, height and output count), so the rate is the backend's own and probably not 180 Hz. No real photons. |
| **B. The real session on its own virtual desktop** | The real 180 Hz mode, real presentation feedback, real pixels, and the mode the budget names. | Takes the owner's screen for the run: a desktop switch, a focused window that is ours, and a check that the window really has focus before each press. Two minutes per binary per series. | It is the owner's live session, so a stray key can reach the wrong window. It needs the owner's consent per run or a fixed measurement time. |
| **C. Our own compositor** (smithay or wlroots) with an output set to 180 Hz | Total control: focus, frame clock and present timestamps all inside our code. No KDE-only protocol, no portal. Works headless. | A compositor is a project, not a script, and it becomes a test tool that we keep. It also leaves the shipped app untested on the compositor that users have. | It measures our compositor's frame, not the owner's. |

Recommended split: **B for the number, A for a cheap regression run.** B is the only rig that measures the mode the budget names. A is worth having because it is non-intrusive, but its rate must be checked first; if it is 60 Hz, its 2-frame limit is 33.36 ms and it cannot score the budget.

## The observer both binaries share

Neither binary can report its own present time, so the frame is found from outside. KWin's `zkde_screencast_unstable_v1` streams a window's frames; each frame is stamped on arrival with `CLOCK_MONOTONIC`, the same clock as `wp_presentation`. The echo is found by comparing the frame with the one before the press, at the cell the cursor was on. From that: the press instant, the first frame that holds the echo, and a count of frames between them.

The capture path adds a constant delay: a compositor copy, PipeWire, and our stamp. It is the same for both binaries, so the ratio against upstream is clean even without knowing it. The 2-frame limit is not, because that delay is not zero and not known.

## Measuring the offset

A small client of ours draws a known change and reads its own `wp_presentation` `presented` timestamp for that frame. The difference between that timestamp and the arrival stamp of the same frame in the capture is the offset. Subtract it from both binaries' capture numbers.

If the offset varies by more than half a frame between runs, the absolute half of the budget cannot be scored this way. The alternatives are a `wgpu` change to read presentation feedback (a vendored wgpu is heavy, so this is an upstream patch and its own conversation) or hardware.

## Parts to write, and what each depends on

| Part | Depends on | Note |
|---|---|---|
| Injector | `org_kde_kwin_fake_input`, or `ydotool` plus the `/dev/uinput` ACL | Must confirm focus before each press and record the press instant on the same clock |
| Capture client | `zkde_screencast_unstable_v1` and PipeWire | KWin's own protocol is not a standard one; a portal path would add a consent dialog |
| Offset client | a Wayland surface of ours, `wp_presentation` | Also the only place a real present timestamp is read |
| Harness | all three | 200 presses, p50 and p95, in frames and in milliseconds, with the mode named |
| Per-run cost | a focused window and 200 presses | About two minutes per binary; the series must be long enough for p95 to mean something |

Known risks: the fake-input protocol may refuse a client that is not the portal; `zkde_screencast` is KDE-only, so the rig is not portable to X11 or GNOME; upstream WezTerm may not start on a virtual output without a DRM device; and a compositor that drops frames under the capture load would bias both numbers.

## Open questions, for one short probe

Each is minutes, and each changes the plan:

1. Does `org_kde_kwin_fake_input` accept our client, or only the portal? Try a client that authenticates and sends one key.
2. What refresh does `kwin_wayland --virtual` give its output, and can `kscreen-doctor` inside that session change it?
3. Does upstream WezTerm at the pinned rev start and render on that virtual output?

## What stays unmeasured

True photon time. A photodiode and a 240 fps camera give 4.2 ms quanta, about one frame at 180 Hz, so that route cannot resolve a 2-frame limit either. It is not recommended.

The measurement above ends at the compositor's present of the frame that holds the echo. What the monitor adds after that is the same for both binaries and is outside the budget.
