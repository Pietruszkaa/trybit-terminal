#!/usr/bin/env python3
"""Summary of an input-latency log, in milliseconds and in frames.

Two formats are read. `trybit` lines hold the app's own clock:
`key_us=<a> echo_us=<b> present_us=<c>`, and the interval is `c - a`.
WezTerm log lines hold a wall clock with milliseconds; a `key_event ... key_down: true`
line is paired with the next `paint_impl elapsed=` line after it.
"""
import statistics
import sys

FRAME_MS = 1000.0 / 179.94


def trybit(lines):
    out = []
    for line in lines:
        if not line.startswith("key_us="):
            continue
        fields = dict(part.split("=", 1) for part in line.split())
        out.append((int(fields["present_us"]) - int(fields["key_us"])) / 1000.0)
    return out


def stamp(line):
    text = line[:12]
    hours, minutes, rest = text.split(":")
    return (int(hours) * 3600 + int(minutes) * 60 + float(rest)) * 1000.0


def wezterm(lines):
    """Pairs a key with the paint that started after it.

    `paint_impl before call_draw` is written when the frame starts, `paint_impl elapsed`
    when its draw is done, so the pair gives the frame the echo went into and the moment
    the app finished it. A key is paired only with a paint that starts after it: a paint
    already running cannot show the echo.
    """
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
    for at in sorted(set(keys)):
        for start, end in zip(starts, ends):
            if start >= at:
                out.append(end - at)
                break
    return out


def main():
    path = sys.argv[1]
    lines = open(path, errors="replace").read().splitlines()
    samples = trybit(lines)
    kind = "trybit"
    if not samples:
        samples = wezterm(lines)
        kind = "wezterm"
    if not samples:
        print(f"{path}: no samples found")
        return
    samples.sort()
    p50 = statistics.median(samples)
    p95 = samples[min(len(samples) - 1, int(round(0.95 * len(samples))))]
    print(
        f"{kind}: n={len(samples)} p50={p50:.2f} ms ({p50 / FRAME_MS:.2f} frames) "
        f"p95={p95:.2f} ms ({p95 / FRAME_MS:.2f} frames) "
        f"max={samples[-1]:.2f} ms ({samples[-1] / FRAME_MS:.2f} frames)"
    )


main()
