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


def trybit(lines):
    drawn, total, shown = [], [], []
    for line in lines:
        if not line.startswith("key_us="):
            continue
        field = dict(part.split("=", 1) for part in line.split())
        key = int(field["key_us"])
        drawn.append((int(field.get("drawn_us", field["present_us"])) - key) / 1000.0)
        total.append((int(field["present_us"]) - key) / 1000.0)
        shown_us = int(field.get("presented_us", "-1"))
        if shown_us >= 0:
            shown.append((shown_us - key) / 1000.0)
    return drawn, total, shown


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
    drawn, total, shown = trybit(lines)
    if total:
        report("trybit drawn", drawn, lambda ms: ms / FRAME_MS)
        report("trybit present", total, lambda ms: ms / FRAME_MS)
        if shown:
            report("trybit presented", shown, lambda ms: ms / FRAME_MS)
        else:
            print("trybit presented: no samples (the compositor sent no feedback)")
        return
    paints = wezterm(lines)
    if paints:
        report("wezterm painted", paints, lambda ms: ms / FRAME_MS)
        return
    print(f"{path}: no samples found")


main()
