#!/usr/bin/env bash
# Runs one terminal in the owner's own session and sends it keys.
#
# Usage: scripts/latency-real.sh <log> <binary> [args...]
# Environment: LATENCY_KEYS (default 200), LATENCY_GAP_MS (default 200).
#
# This is rig B in docs/perf/input-latency-method.md: the real display, the real
# compositor, the mode the budget names. It is intrusive by nature: the window takes the
# focus of the owner's session for the length of the run, and KWin's fake-input protocol
# types into whatever has the focus. So the run has three guards and no way around them:
#
#   1. It never starts a key until the app itself has printed `latency: focus true`.
#   2. It watches that line during the run and stops the injector on `focus false`, so a
#      window that loses the focus gets no more keys.
#   3. It never reads or writes the display configuration: the frame period it prints
#      comes from the compositor's own answer to the app.
set -u
cd "$(dirname "$0")/.." || exit 1

log=${1:?usage: latency-real.sh <log> <binary> [args...]}
shift
binary=${1:?usage: latency-real.sh <log> <binary> [args...]}
shift
keys=${LATENCY_KEYS:-200}
gap=${LATENCY_GAP_MS:-200}
# Seconds to wait for the window to be focused. KWin can refuse a focus request from a
# process the user did not start with a click, so the window must be clicked once.
focus_wait=${LATENCY_FOCUS_WAIT:-60}

fail() {
    printf 'latency: %s\n' "$1" >&2
    exit "${2:-1}"
}

[ -n "${WAYLAND_DISPLAY:-}" ] || fail "no WAYLAND_DISPLAY: this is the owner's session, not a private one" 2

# Build the injector before the window opens, so the keys start on time.
cargo build -q --example type_keys || fail "the injector did not build" 2
injector_bin=target/debug/examples/type_keys

rm -f "$log" "$log.app"
TRYBIT_TERMINAL_LATENCY_LOG="$log" SHELL=/bin/sh "$binary" "$@" >> "$log.app" 2>&1 &
app=$!
trap 'kill "$app" 2>/dev/null; wait "$app" 2>/dev/null' EXIT

# Guard 1: the keys wait for the app's own word that it has the focus.
printf 'a TryBit window is open: click it once to give it the focus\n'
focused=0
for _ in $(seq 1 $((focus_wait * 2))); do
    if ! kill -0 "$app" 2>/dev/null; then
        tail -5 "$log.app" >&2
        fail "the terminal did not start"
    fi
    if [ "$(grep "latency: focus" "$log.app" | tail -1)" = "latency: focus true" ]; then
        focused=1
        break
    fi
    sleep 0.5
done
[ "$focused" = 1 ] || {
    tail -5 "$log.app" >&2
    fail "the window never took the focus, so no keys were sent" 2
}

# A focus that lasts: the window may take the focus, lose it to the window that had it
# before, and take it again. The keys wait until the focus has held for three seconds.
sleep 3
if [ "$(grep "latency: focus" "$log.app" | tail -1)" != "latency: focus true" ]; then
    fail "the window lost the focus while settling, so no keys were sent" 2
fi

"$injector_bin" "$keys" "$gap" &
injector=$!
# Guard 2: a window that loses the focus gets no more keys.
while kill -0 "$injector" 2>/dev/null; do
    if grep -q "latency: focus false" "$log.app"; then
        kill "$injector" 2>/dev/null
        wait "$injector" 2>/dev/null
        fail "the window lost the focus during the run; the keys were stopped" 4
    fi
    sleep 0.5
done
wait "$injector" 2>/dev/null

sleep 1
kill "$app" 2>/dev/null
wait "$app" 2>/dev/null
trap - EXIT

frame_ns=$(grep -o "compositor frame period [0-9]*" "$log.app" | tail -1 | grep -o "[0-9]*$")
printf 'lines: %s, app output: %s\n' "$(wc -l < "$log" 2>/dev/null || echo 0)" "$log.app"
if [ -n "$frame_ns" ]; then
    printf 'frame period: %s ns, so score with LATENCY_REFRESH_HZ=%s\n' \
        "$frame_ns" "$(awk -v ns="$frame_ns" 'BEGIN { printf "%.3f", 1e9 / ns }')"
else
    printf 'frame period: the compositor sent no feedback, so use the 60 Hz rig result\n'
fi
