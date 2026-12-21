#!/usr/bin/env bash
# Runs one terminal in a private compositor and sends it keys.
#
# Usage: scripts/latency.sh <log> <binary> [args...]
# Environment: LATENCY_KEYS (default 200), LATENCY_GAP_MS (default 200).
#
# The keys come from examples/type_keys through KWin's fake-input protocol, so they
# reach only the private session and never the owner's windows.
#
# The guard: the compositor runs inside a bubblewrap sandbox whose `~/.config`,
# `~/.local/share`, `~/.local/state` and `~/.cache` are empty private directories, so
# it cannot read or write the owner's output configuration. The session also gets its
# own bus and its own runtime directory. Before the run the script proves the sandbox
# hides the owner's config, and after the run it compares a fingerprint of the owner's
# output configuration and display state. Any of those failing stops it loudly.
#
# Why this exists: the first version of this script ran the compositor on the owner's
# shared config and called kscreen-doctor inside the session. Two custom modes landed
# in the owner's kwinoutputconfig.json on HDMI-A-3 and were removed by hand.
set -u
cd "$(dirname "$0")/.." || exit 1

log=${1:?usage: latency.sh <log> <binary> [args...]}
shift
binary=${1:?usage: latency.sh <log> <binary> [args...]}
shift
keys=${LATENCY_KEYS:-200}
gap=${LATENCY_GAP_MS:-200}
settle=${LATENCY_SETTLE_S:-6}
socket="wayland-latency-$$"
work=$(mktemp -d /tmp/trybit-latency.XXXXXX)
mode="$work/output.txt"
owner_config="${XDG_CONFIG_HOME:-$HOME/.config}/kwinoutputconfig.json"

fail() {
    printf 'latency: %s\n' "$1" >&2
    exit "${2:-1}"
}

for dir in config data state cache run; do
    mkdir -p "$work/$dir"
done
chmod 700 "$work/run"

# The one tool that can change a display is kscreen-doctor, so it is not used at all.
# What the private output is gets read from the client side instead (wayland-info).

fingerprint() {
    {
        if [ -f "$owner_config" ]; then
            sha256sum "$owner_config"
        else
            echo "no output config file"
        fi
        # Read-only: the owner's mode list, geometry and custom modes.
        kscreen-doctor -o 2>/dev/null | grep -E '^Output|^	(Geometry|Modes|Custom modes|enabled|replication)'
    } | sha256sum | cut -d' ' -f1
}

sandbox=(
    bwrap --ro-bind / / \
        --bind /tmp /tmp \
        --bind "$work/config" "$HOME/.config" \
        --bind "$work/data" "$HOME/.local/share" \
        --bind "$work/state" "$HOME/.local/state" \
        --bind "$work/cache" "$HOME/.cache" \
        --dev-bind /dev /dev \
        --proc /proc \
        --unshare-pid \
        --die-with-parent \
        --setenv HOME "$HOME" \
        --setenv XDG_CONFIG_HOME "$work/config" \
        --setenv XDG_DATA_HOME "$work/data" \
        --setenv XDG_STATE_HOME "$work/state" \
        --setenv XDG_CACHE_HOME "$work/cache" \
        --setenv XDG_RUNTIME_DIR "$work/run" \
        --setenv WAYLAND_DISPLAY "" \
        --setenv DISPLAY ""
)

# The guard has to be able to prove itself before anything starts.
command -v bwrap >/dev/null || fail "bwrap is not installed, so the private session cannot be kept out of the owner's files. Not running." 2
if ! "${sandbox[@]}" sh -c 'test -w "$HOME/.config" && test ! -e "$HOME/.config/kwinoutputconfig.json"'; then
    fail "isolation is missing: the sandboxed session can see the owner's config. Not running." 2
fi
if [ "$("${sandbox[@]}" stat -c %i "$HOME/.config")" = "$(stat -c %i "${XDG_CONFIG_HOME:-$HOME/.config}")" ]; then
    fail "isolation is missing: the sandboxed ~/.config is the owner's directory. Not running." 2
fi

before=$(fingerprint)
rm -f "$log" "$log.app" /tmp/trybit-latency-kwin.log

# `setsid` gives the compositor its own process group, so stopping it cannot take this
# script with it.
setsid "${sandbox[@]}" dbus-run-session -- kwin_wayland --virtual \
    --socket "$socket" --width 2560 --height 1440 \
    --no-lockscreen --no-global-shortcuts \
    > /tmp/trybit-latency-kwin.log 2>&1 &
compositor=$!
sleep 6

kill -0 "$compositor" 2>/dev/null || {
    tail -5 /tmp/trybit-latency-kwin.log >&2
    fail "the private compositor did not start"
}
[ -S "$work/run/$socket" ] || fail "the private compositor made no socket in its own runtime directory"

stop_compositor() {
    kill -- -"$compositor" 2>/dev/null
    wait "$compositor" 2>/dev/null
}
trap 'stop_compositor; rm -rf "$work"' EXIT

XDG_RUNTIME_DIR="$work/run" WAYLAND_DISPLAY="$socket" timeout 5 wayland-info 2>/dev/null |
    grep -A12 "name: Virtual-" | grep -E "name:|width:|height:|refresh:" |
    sed 's/^[[:space:]]*//' > "$mode"
[ -s "$mode" ] || fail "the private session has no output to report"

env -u DISPLAY SHELL=/bin/sh XDG_RUNTIME_DIR="$work/run" WAYLAND_DISPLAY="$socket" "$binary" "$@" \
    >> "$log.app" 2>&1 &
app=$!
sleep "$settle"
if ! kill -0 "$app" 2>/dev/null; then
    tail -5 "$log.app" >&2
    fail "the terminal did not start"
fi

if [ -n "${LATENCY_ACTIONS:-}" ]; then
    read -r -a action_list <<< "$LATENCY_ACTIONS"
    XDG_RUNTIME_DIR="$work/run" WAYLAND_DISPLAY="$socket" \
        cargo run -q --example type_keys -- actions "$gap" "${action_list[@]}"
else
    XDG_RUNTIME_DIR="$work/run" WAYLAND_DISPLAY="$socket" \
        cargo run -q --example type_keys -- "$keys" "$gap"
fi
sleep 2
kill "$app" 2>/dev/null
wait "$app" 2>/dev/null
stop_compositor

after=$(fingerprint)
if [ "$before" != "$after" ]; then
    fail "THE OWNER'S DISPLAY CONFIGURATION CHANGED DURING THE RUN. Before: $before After: $after" 3
fi

echo "output: $(tr '\n' ' ' < "$mode")"
printf 'owner config unchanged: %s\n' "$after"
lines=0
if [ -f "$log" ]; then
    lines=$(wc -l < "$log")
fi
echo "log: $log ($lines line(s)), app output: $log.app"
