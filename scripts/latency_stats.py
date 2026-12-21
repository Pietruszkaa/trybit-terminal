#!/usr/bin/env python3
"""Summary of an input-latency log, in milliseconds and in frames.

Two formats are read.

`trybit` lines hold the app's own clock in microseconds:
`key_us=<a> echo_us=<b> drawn_us=<c> present_us=<d>`. Two intervals come out of them:

- `drawn - key`, the app has the key to the app has finished drawing the frame that
  shows it. Upstream's log can report the same point, so this is the pair for the
  parity limit.
- `present - key`, the same but after the frame was handed to the compositor. This is
  our own full path; whether it is below one frame is what the 2-frame limit asks.

A line with `action=<name>` is a window chord (palette, settings, sidebar, split):
there is no child echo, so its key, drawn and present instants are used directly.
A `startup ...` line records the first shell output, the frame that shows it and
the shown time in the compositor's clock.

WezTerm log lines hold a wall clock; the width of its timestamp is whatever the logger
was built with, so the first field is taken as it is. A `key_event ... key_is_down: true`
line is paired with the first `paint_impl` that starts after it: `paint_impl before
call_draw` marks the start of a frame and `paint_impl elapsed=` marks the end of its
draw, which is the same point as our `drawn`.
"""
import os
import statistics
import sys

# Frames are the unit that travels between displays; the rate is the one the run used.
REFRESH_HZ = float(os.environ.get("LATENCY_REFRESH_HZ", "179.94"))
FRAME_MS = 1000.0 / REFRESH_HZ


def percent(samples, fraction):
    samples = sorted(samples)
    index = min(len(samples) - 1, int(round(fraction * len(samples))))
    return samples[index]


def report(label, samples, frames_of):
    if not samples:
        return
    p50 = statistics.median(samples)
    p95 = percent(samples, 0.95)
    print(
        f"{label}: n={len(samples)} p50={p50:.3f} ms ({frames_of(p50):.2f} frames) "
        f"p95={p95:.3f} ms ({frames_of(p95):.2f} frames) "
        f"max={max(samples):.3f} ms ({frames_of(max(samples)):.2f} frames)"
    )


def fields(line):
    return dict(part.split("=", 1) for part in line.split() if "=" in part)


def interval(record, start, end):
    return (int(record[end]) - int(record[start])) / 1000.0


def presented_of(record):
    value = int(record.get("presented_us", "-1"))
    return None if value < 0 else value


def trybit(lines):
    drawn, total, shown = [], [], []
    startup = []
    actions = {}
    order = []
    for line in lines:
        if "=" not in line or line.startswith("#"):
            continue
        record = fields(line)
        if "startup" in record:
            startup.append(record)
            continue
        if "action" in record and "key_us" in record:
            name = record["action"]
            if name not in actions:
                actions[name] = {"drawn": [], "present": [], "shown": []}
                order.append(name)
            actions[name]["drawn"].append(interval(record, "key_us", "drawn_us"))
            actions[name]["present"].append(interval(record, "key_us", "present_us"))
            if presented_of(record) is not None:
                actions[name]["shown"].append(interval(record, "key_us", "presented_us"))
            continue
        if "key_us" in record and "present_us" in record:
            key = int(record["key_us"])
            drawn.append((int(record.get("drawn_us", record["present_us"])) - key) / 1000.0)
            total.append((int(record["present_us"]) - key) / 1000.0)
            if presented_of(record) is not None:
                shown.append((presented_of(record) - key) / 1000.0)
    return drawn, total, shown, startup, actions, order


def stamp(line):
    text = line.split(" ", 1)[0]
    hours, minutes, rest = text.split(":")
    return (int(hours) * 3600 + int(minutes) * 60 + float(rest)) * 1000.0


def presses(stamps, window=1.0):
    """One entry per press: the app logs the same key more than once, microseconds apart."""
    out = []
    for at in sorted(set(stamps)):
        if not out or at - out[-1] > window:
            out.append(at)
    return out


def wezterm(lines):
    starts, ends, keys, open_paint = [], [], [], None
    for line in lines:
        if "paint_impl before call_draw" in line:
            open_paint = stamp(line)
        elif "paint_impl elapsed=" in line:
            if open_paint is not None:
                starts.append(open_paint)
                ends.append(stamp(line))
                open_paint = None
        elif "key_event" in line and "key_is_down: true" in line:
            keys.append(stamp(line))
    out = []
    for at in presses(keys):
        for start, end in zip(starts, ends):
            if start >= at:
                out.append(end - at)
                break
    return out


def main():
    path = sys.argv[1]
    lines = open(path, errors="replace").read().splitlines()
    drawn, total, shown, startup, actions, order = trybit(lines)
    if total or actions or startup:
        if total:
            report("trybit drawn", drawn, lambda ms: ms / FRAME_MS)
            report("trybit present", total, lambda ms: ms / FRAME_MS)
            if shown:
                report("trybit presented", shown, lambda ms: ms / FRAME_MS)
            else:
                print("trybit presented: no samples (the compositor sent no feedback)")
        if startup:
            for record in startup:
                echo = int(record.get("echo_us", 0)) / 1000.0
                drawn_ms = int(record.get("drawn_us", 0)) / 1000.0
                present_ms = int(record.get("present_us", 0)) / 1000.0
                shown_ms = (
                    int(record["presented_us"]) / 1000.0
                    if presented_of(record) is not None
                    else None
                )
                wall = record.get("presented_wall_ns", "-1")
                print(
                    "trybit startup: "
                    f"first_output={echo:.3f} ms drawn={drawn_ms:.3f} ms "
                    f"present={present_ms:.3f} ms "
                    f"presented={'none' if shown_ms is None else f'{shown_ms:.3f} ms'} "
                    f"presented_wall_ns={wall}"
                )
        if actions:
            all_drawn = [value for name in order for value in actions[name]["drawn"]]
            all_present = [value for name in order for value in actions[name]["present"]]
            all_shown = [value for name in order for value in actions[name]["shown"]]
            report("trybit ui drawn", all_drawn, lambda ms: ms / FRAME_MS)
            report("trybit ui present", all_present, lambda ms: ms / FRAME_MS)
            if all_shown:
                report("trybit ui presented", all_shown, lambda ms: ms / FRAME_MS)
            for name in order:
                report(
                    f"trybit action {name} drawn",
                    actions[name]["drawn"],
                    lambda ms: ms / FRAME_MS,
                )
                if actions[name]["shown"]:
                    report(
                        f"trybit action {name} presented",
                        actions[name]["shown"],
                        lambda ms: ms / FRAME_MS,
                    )
        return
    paints = wezterm(lines)
    if paints:
        report("wezterm painted", paints, lambda ms: ms / FRAME_MS)
        return
    print(f"{path}: no samples found")


main()
