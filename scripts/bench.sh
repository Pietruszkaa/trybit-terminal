#!/usr/bin/env bash
# Summary: the performance harness for the six metrics in docs/perf/README.md. Measures the pinned upstream build; our binary is added in a later phase.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH_DIR="${TRYBIT_BENCH_DIR:-$HOME/.cache/trybit/terminal/baseline}"
UPSTREAM_DIR="$BENCH_DIR/wezterm"
BIN="$UPSTREAM_DIR/target/release/wezterm"
RUNS="$ROOT/docs/perf/runs"

die() { printf '%s\n' "$*" >&2; exit 1; }
now_ms() { date +%s%3N; }
need_bin() { [ -x "$BIN" ] || die "no binary at $BIN; run: ./scripts/bench.sh build"; }

cmd_build() {
  [ -d "$UPSTREAM_DIR" ] || die "no checkout at $UPSTREAM_DIR; run: ./scripts/upstream.sh clone"
  local start end
  printf 'rev %s\n' "$(git -C "$UPSTREAM_DIR" rev-parse HEAD)"
  start="$(date +%s)"
  cargo build --release -j "$(nproc)" --manifest-path "$UPSTREAM_DIR/Cargo.toml"
  end="$(date +%s)"
  printf 'build_seconds %s\n' "$((end - start))"
}

cmd_size() {
  need_bin
  local raw stripped tmp
  raw="$(stat -c %s "$BIN")"
  tmp="$(mktemp)"
  cp "$BIN" "$tmp"
  strip "$tmp"
  stripped="$(stat -c %s "$tmp")"
  rm -f "$tmp"
  printf 'binary_raw_bytes %s\n' "$raw"
  printf 'binary_stripped_bytes %s\n' "$stripped"
}

# The window metrics refuse to run unless the caller says yes, so a benchmark
# never appears on the owner's desktop by surprise.
need_window() {
  [ "${BENCH_ALLOW_WINDOW:-0}" = "1" ] || die "$1 needs a window; set BENCH_ALLOW_WINDOW=1 to allow it"
  need_bin
}

vm_kb() { awk -v key="$2" '$1 == key {print $2}' "/proc/$1/status" 2>/dev/null || printf '0'; }

# Starts the upstream binary in a window, waits, then prints RSS and peak RSS.
window_rss() {
  local wait_s="$1" pid rss peak
  shift
  "$BIN" start --always-new-process -- "$@" >/dev/null 2>&1 &
  pid=$!
  sleep "$wait_s"
  if ! kill -0 "$pid" 2>/dev/null; then die "the binary exited before it could be measured"; fi
  rss="$(vm_kb "$pid" VmRSS:)"
  peak="$(vm_kb "$pid" VmHWM:)"
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  printf '%s %s' "$rss" "$peak"
}

cmd_rss_idle() {
  need_window rss-idle
  read -r rss peak <<< "$(window_rss 60 sh)"
  printf 'rss_idle_kb %s\nrss_idle_peak_kb %s\n' "$rss" "$peak"
}

cmd_rss_full() {
  need_window rss-full
  read -r rss peak <<< "$(window_rss 12 sh -c 'seq 1 2000000; sleep 30')"
  printf 'rss_full_kb %s\nrss_full_peak_kb %s\n' "$rss" "$peak"
}

# Time from process start until a shell inside the window can run a command.
# This is a lower bound of time to a usable terminal, not the first frame:
# upstream has no frame timestamp we can read.
cmd_start() {
  need_window start
  local n="${1:-3}" marker t0 t1 pid value
  for _ in $(seq 1 "$n"); do
    marker="$(mktemp)"
    : > "$marker"
    t0="$(now_ms)"
    "$BIN" start --always-new-process -- sh -c "date +%s%3N > $marker" >/dev/null 2>&1 &
    pid=$!
    for _ in $(seq 1 200); do [ -s "$marker" ] && break; sleep 0.05; done
    t1="$(cat "$marker" 2>/dev/null || printf 0)"
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    rm -f "$marker"
    [ "${t1:-0}" -gt 0 ] 2>/dev/null || die "the shell never started"
    value=$((t1 - t0))
    printf 'start_to_shell_ms %s\n' "$value"
  done
}

cmd_latency() {
  local log
  log="${TMPDIR:-/tmp}/trybit-latency.log"
  TRYBIT_TERMINAL_LATENCY_LOG="$log" SHELL=/bin/sh \
    ./scripts/latency.sh "$log" ./target/release/trybit-terminal || die "the latency harness failed"
  python3 scripts/latency_stats.py "$log"
}

cmd_throughput() {
  need_window throughput
  local file marker t0 t1 pid
  file="${TRYBIT_BENCH_FILE:-/tmp/trybit-bench-200mb.txt}"
  if [ ! -f "$file" ]; then
    printf 'generating %s (200 MB)\n' "$file" >&2
    yes 'the quick brown fox jumps over the lazy dog 0123456789' | head -c 209715200 > "$file" || true
  fi
  marker="$(mktemp)"
  : > "$marker"
  t0="$(now_ms)"
  "$BIN" start --always-new-process -- sh -c "cat $file; date +%s%3N > $marker" >/dev/null 2>&1 &
  pid=$!
  for _ in $(seq 1 2400); do [ -s "$marker" ] && break; sleep 0.05; done
  t1="$(cat "$marker" 2>/dev/null || printf 0)"
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  rm -f "$marker"
  [ "${t1:-0}" -gt 0 ] 2>/dev/null || die "the transfer never finished within 120 s"
  printf 'throughput_seconds %s\n' "$((t1 - t0))"
  printf 'throughput_mb_s %s\n' "$((209715200 / 1024 / 1024 * 1000 / (t1 - t0)))"
}

cmd_all() {
  mkdir -p "$RUNS"
  {
    printf '# run %s\n' "$(date -Is)"
    printf 'rev %s\n' "$(git -C "$UPSTREAM_DIR" rev-parse HEAD 2>/dev/null || printf unknown)"
    cmd_size
    cmd_start 3 || true
    cmd_rss_idle || true
    cmd_rss_full || true
    cmd_latency || true
    cmd_throughput || true
  } | tee "$RUNS/$(date +%Y%m%dT%H%M%S)-upstream.txt"
}

case "${1:-all}" in
  build) cmd_build ;;
  size) cmd_size ;;
  start) shift; cmd_start "${1:-3}" ;;
  rss-idle) cmd_rss_idle ;;
  rss-full) cmd_rss_full ;;
  latency) cmd_latency ;;
  throughput) cmd_throughput ;;
  all) cmd_all ;;
  one) shift; "cmd_${1//-/_}" ;;
  *) die "usage: $0 [build|size|start|rss-idle|rss-full|latency|throughput|all|one <metric>]" ;;
esac
