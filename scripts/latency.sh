#!/usr/bin/env bash
# Runs one terminal in a private compositor and sends it keys.
#
# Usage: scripts/latency.sh <log> <binary> [args...]
# Environment: LATENCY_KEYS (default 200), LATENCY_GAP_MS (default 200).
#
# The keys come from examples/type_keys through KWin's fake-input protocol, so they
# reach only the private session and never the owner's windows.
#
# The private session is `kwin_wayland --virtual`, which is a compositor in a window:
# its clients see one output named Virtual-0, and its output configuration is the
# host's. So this script never calls kscreen-doctor. An earlier version did, and the
# custom mode it added landed in the owner's kwinoutputconfig.json; the private
# session now gets its own XDG_CONFIG_HOME so it cannot write that file either.
set -u
cd "$(dirname "$0")/.." || exit 1

log=${1:?usage: latency.sh <log> <binary> [args...]}
shift
binary=${1:?usage: latency.sh <log> <binary> [args...]}
shift
keys=${LATENCY_KEYS:-200}
gap=${LATENCY_GAP_MS:-200}
socket="wayland-latency-$$"
config=$(mktemp -d /tmp/trybit-latency-config.XXXXXX)
mode=/tmp/trybit-latency-mode.log

rm -f "$log" "$log.app" "$mode" /tmp/trybit-latency-kwin.log
XDG_CONFIG_HOME="$config" setsid dbus-run-session -- bash -c "
    kwin_wayland --virtual --socket $socket --width 2560 --height 1440 \
        --no-lockscreen --no-global-shortcuts
" > /tmp/trybit-latency-kwin.log 2>&1 &
compositor=$!
sleep 6

# The output the client sees, with its mode, so a run always names what it ran on.
WAYLAND_DISPLAY="$socket" timeout 5 wayland-info 2>/dev/null |
    grep -A12 "name: Virtual-0" | grep -E "name:|width:|height:|refresh:" |
    sed 's/^[[:space:]]*//' > "$mode"
if [ ! -s "$mode" ]; then
    echo "the private session has no output:" >&2
    tail -5 /tmp/trybit-latency-kwin.log >&2
    kill -- -"$compositor" 2>/dev/null
    exit 1
fi

env -u DISPLAY WAYLAND_DISPLAY="$socket" "$binary" "$@" >> "$log.app" 2>&1 &
app=$!
sleep 6
if ! kill -0 "$app" 2>/dev/null; then
    echo "the terminal did not start; its output:" >&2
    tail -5 "$log.app" >&2
    kill -- -"$compositor" 2>/dev/null
    exit 1
fi

WAYLAND_DISPLAY="$socket" cargo run -q --example type_keys -- "$keys" "$gap"
sleep 2
kill "$app" 2>/dev/null
wait "$app" 2>/dev/null
kill -- -"$compositor" 2>/dev/null
rm -rf "$config"
echo "output: $(tr '\n' ' ' < "$mode")"
echo "log: $log ($(wc -l < "$log" 2>/dev/null || echo 0) line(s)), app output: $log.app"
