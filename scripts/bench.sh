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
  local rev start end
  rev="$(git -C "$UPSTREAM_DIR" rev-parse HEAD)"
  printf 'rev %s\n' "$rev"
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

# The remaining metrics need a real window. They refuse to run unless the
# caller says yes, so a benchmark never appears on the owner's desktop by
# surprise.
need_window() {
  [ "${BENCH_ALLOW_WINDOW:-0}" = "1" ] || die "$1 needs a window; set BENCH_ALLOW_WINDOW=1 to allow it"
  need_bin
}

rss_kb() { awk '/^VmRSS:/ {print $2}' "/proc/$1/status" 2>/dev/null || printf '0'; }

# Starts the upstream binary in a window, waits, prints its peak RSS, and closes it.
window_rss() {
  local wait_s="$1" feed="$2" pid
  "$BIN" --always-new-process start ${feed:+-- $feed} >/dev/null 2>&1 &
  pid=$!
  sleep "$wait_s"
  if ! kill -0 "$pid" 2>/dev/null; then die "the binary exited before it could be measured"; fi
  rss_kb "$pid"
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
}

cmd_rss_idle() {
  need_window rss-idle
  printf 'rss_idle_kb %s\n' "$(window_rss 60)"
}

cmd_rss_full() {
  need_window rss-full
  printf 'rss_full_kb %s\n' "$(window_rss 30 "seq 1 2000000")"
}

cmd_start() {
  need_window start
  command -v strace >/dev/null || die "cold start needs strace for the first display write"
  printf 'cold_start: not measured yet, the app has no first-frame timestamp until phase 3\n'
}

cmd_latency() {
  need_window latency
  printf 'latency: not measured yet, no key injector on Wayland (see docs/perf/README.md)\n'
}

cmd_throughput() {
  need_window throughput
  local file start end
  file="${TRYBIT_BENCH_FILE:-/tmp/trybit-bench-200mb.txt}"
  if [ ! -f "$file" ]; then
    printf 'generating %s\n' "$file" >&2
    yes 'the quick brown fox jumps over the lazy dog 0123456789' | head -c 209715200 > "$file"
  fi
  start="$(now_ms)"
  window_rss 20 "cat $file" >/dev/null
  end="$(now_ms)"
  printf 'throughput_seconds %s\n' "$((end - start))"
  printf 'throughput_mb_s %s\n' "$((209715200 / 1024 / 1024 * 1000 / (end - start)))"
}

cmd_all() {
  mkdir -p "$RUNS"
  {
    printf '# run %s\n' "$(date -Is)"
    printf 'rev %s\n' "$(git -C "$UPSTREAM_DIR" rev-parse HEAD 2>/dev/null || printf unknown)"
    cmd_build
    cmd_size
    cmd_start || true
    cmd_rss_idle || true
    cmd_rss_full || true
    cmd_latency || true
    cmd_throughput || true
  } | tee "$RUNS/$(date +%Y%m%dT%H%M%S)-upstream.txt"
}

case "${1:-all}" in
  build) cmd_build ;;
  size) cmd_size ;;
  start) cmd_start ;;
  rss-idle) cmd_rss_idle ;;
  rss-full) cmd_rss_full ;;
  latency) cmd_latency ;;
  throughput) cmd_throughput ;;
  all) cmd_all ;;
  one) shift; "cmd_${1//-/_}" ;;
  *) die "usage: $0 [build|size|start|rss-idle|rss-full|latency|throughput|all|one <metric>]" ;;
esac
