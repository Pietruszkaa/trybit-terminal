#!/usr/bin/env bash
# Summary: the performance harness for the six metrics in docs/perf/README.md. Measures the pinned upstream build and the TryBit release binary.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH_DIR="${TRYBIT_BENCH_DIR:-$HOME/.cache/trybit/terminal/baseline}"
UPSTREAM_DIR="$BENCH_DIR/wezterm"
UPSTREAM_BIN="$UPSTREAM_DIR/target/release/wezterm"
TRYBIT_BIN="${TRYBIT_BENCH_BIN:-$ROOT/target/release/trybit-terminal}"
RUNS="$ROOT/docs/perf/runs"

die() { printf '%s\n' "$*" >&2; exit 1; }
now_ms() { date +%s%3N; }
need_bin() { [ -x "$UPSTREAM_BIN" ] || die "no binary at $UPSTREAM_BIN; run: ./scripts/bench.sh build"; }
need_trybit() { [ -x "$TRYBIT_BIN" ] || die "no binary at $TRYBIT_BIN; run: ./scripts/bench.sh build"; }

cmd_build() {
  [ -d "$UPSTREAM_DIR" ] || die "no checkout at $UPSTREAM_DIR; run: ./scripts/upstream.sh clone"
  local start end
  printf 'rev %s\n' "$(git -C "$UPSTREAM_DIR" rev-parse HEAD)"
  start="$(date +%s)"
  cargo build --release -j "$(nproc)" --manifest-path "$UPSTREAM_DIR/Cargo.toml"
  end="$(date +%s)"
  printf 'build_seconds %s\n' "$((end - start))"
  start="$(date +%s)"
  cargo build --release --locked --bin trybit-terminal --bin trybit-terminal-askpass --manifest-path "$ROOT/Cargo.toml"
  end="$(date +%s)"
  printf 'trybit_build_seconds %s\n' "$((end - start))"
}

stripped_size() {
  local bin="$1" tmp size
  tmp="$(mktemp)"
  cp "$bin" "$tmp"
  strip "$tmp"
  size="$(stat -c %s "$tmp")"
  rm -f "$tmp"
  printf '%s' "$size"
}

cmd_size() {
  need_bin
  need_trybit
  local up_raw up_strip our_raw our_strip ratio verdict
  up_raw="$(stat -c %s "$UPSTREAM_BIN")"
  up_strip="$(stripped_size "$UPSTREAM_BIN")"
  our_raw="$(stat -c %s "$TRYBIT_BIN")"
  our_strip="$(stripped_size "$TRYBIT_BIN")"
  ratio="$(awk -v a="$our_strip" -v b="$up_strip" 'BEGIN { printf "%.3f", a / b }')"
  verdict="$(awk -v a="$our_strip" -v b="$up_strip" 'BEGIN { print (a / b <= 0.60) ? "met" : "missed" }')"
  printf 'upstream_raw_bytes %s\n' "$up_raw"
  printf 'upstream_stripped_bytes %s\n' "$up_strip"
  printf 'trybit_raw_bytes %s\n' "$our_raw"
  printf 'trybit_stripped_bytes %s\n' "$our_strip"
  printf 'size_ratio %s\n' "$ratio"
  printf 'size_verdict %s (limit 0.60)\n' "$verdict"
}

# The window metrics refuse to run unless the caller says yes, so a benchmark
# never appears on the owner's desktop by surprise.
need_window() {
  [ "${BENCH_ALLOW_WINDOW:-0}" = "1" ] || die "$1 needs a window; set BENCH_ALLOW_WINDOW=1 to allow it"
  need_bin
  need_trybit
}

vm_kb() { awk -v key="$2" '$1 == key {print $2}' "/proc/$1/status" 2>/dev/null || printf '0'; }

# A tiny shell that runs one command. TryBit takes its shell from SHELL and has no
# command-line arguments, so the harness gives it this wrapper as its shell.
make_shell() {
  local wrapper command
  wrapper="$(mktemp)"
  command="$1"
  {
    printf '#!/bin/sh\n'
    printf '%s\n' "$command"
  } > "$wrapper"
  chmod +x "$wrapper"
  printf '%s' "$wrapper"
}

window_rss() { # kind wait_s
  local kind="$1" wait_s="$2" pid rss peak wrapper=""
  case "$kind" in
    upstream-idle)
      "$UPSTREAM_BIN" start --always-new-process -- sh >/dev/null 2>&1 & ;;
    upstream-full)
      "$UPSTREAM_BIN" start --always-new-process -- sh -c 'seq 1 2000000; sleep 30' >/dev/null 2>&1 & ;;
    trybit-idle)
      SHELL=/bin/sh "$TRYBIT_BIN" >/dev/null 2>&1 & ;;
    trybit-full)
      wrapper="$(make_shell 'seq 1 2000000; sleep 30')"
      SHELL="$wrapper" "$TRYBIT_BIN" >/dev/null 2>&1 & ;;
    *)
      die "unknown rss kind: $kind" ;;
  esac
  pid=$!
  sleep "$wait_s"
  if ! kill -0 "$pid" 2>/dev/null; then
    [ -n "$wrapper" ] && rm -f "$wrapper"
    die "the binary exited before it could be measured"
  fi
  rss="$(vm_kb "$pid" VmRSS:)"
  peak="$(vm_kb "$pid" VmHWM:)"
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  [ -n "$wrapper" ] && rm -f "$wrapper"
  printf '%s %s' "$rss" "$peak"
}

cmd_rss_idle() {
  need_window rss-idle
  local up_rss up_peak our_rss our_peak ratio verdict
  read -r up_rss up_peak <<< "$(window_rss upstream-idle 60)" || true
  read -r our_rss our_peak <<< "$(window_rss trybit-idle 60)" || true
  ratio="$(awk -v a="$our_rss" -v b="$up_rss" 'BEGIN { printf "%.3f", a / b }')"
  verdict="$(awk -v a="$our_rss" -v b="$up_rss" 'BEGIN { print (a / b <= 0.70) ? "met" : "missed" }')"
  printf 'upstream_rss_idle_kb %s\nupstream_rss_idle_peak_kb %s\n' "$up_rss" "$up_peak"
  printf 'trybit_rss_idle_kb %s\ntrybit_rss_idle_peak_kb %s\n' "$our_rss" "$our_peak"
  printf 'rss_idle_ratio %s\nrss_idle_verdict %s (limit 0.70)\n' "$ratio" "$verdict"
}

cmd_rss_full() {
  need_window rss-full
  local up_rss up_peak our_rss our_peak ratio verdict
  # window_rss waits 12 s for each binary.
  read -r up_rss up_peak <<< "$(window_rss upstream-full 12)" || true
  read -r our_rss our_peak <<< "$(window_rss trybit-full 12)" || true
  ratio="$(awk -v a="$our_rss" -v b="$up_rss" 'BEGIN { printf "%.3f", a / b }')"
  verdict="$(awk -v a="$our_rss" -v b="$up_rss" 'BEGIN { print (a / b <= 0.70) ? "met" : "missed" }')"
  printf 'upstream_rss_full_kb %s\nupstream_rss_full_peak_kb %s\n' "$up_rss" "$up_peak"
  printf 'trybit_rss_full_kb %s\ntrybit_rss_full_peak_kb %s\n' "$our_rss" "$our_peak"
  printf 'rss_full_ratio %s\nrss_full_verdict %s (limit 0.70)\n' "$ratio" "$verdict"
}

start_one() { # kind n
  local kind="$1" n="${2:-3}" i marker wrapper t0 t1 pid value
  for i in $(seq 1 "$n"); do
    marker="$(mktemp)"
    wrapper=""
    : > "$marker"
    t0="$(now_ms)"
    if [ "$kind" = upstream ]; then
      "$UPSTREAM_BIN" start --always-new-process -- sh -c "date +%s%3N > $marker" >/dev/null 2>&1 &
    else
      wrapper="$(make_shell "date +%s%3N > $marker")"
      SHELL="$wrapper" "$TRYBIT_BIN" >/dev/null 2>&1 &
    fi
    pid=$!
    for _ in $(seq 1 200); do [ -s "$marker" ] && break; sleep 0.05; done
    t1="$(cat "$marker" 2>/dev/null || printf 0)"
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    [ -n "$wrapper" ] && rm -f "$wrapper"
    rm -f "$marker"
    [ "${t1:-0}" -gt 0 ] 2>/dev/null || { printf 'the shell never started\n' >&2; return 1; }
    value=$((t1 - t0))
    printf '%s_start_to_shell_ms %s\n' "$kind" "$value"
  done
}

cmd_start() {
  need_window start
  start_one upstream "${1:-3}"
  start_one trybit "${1:-3}"
}

cmd_throughput() {
  need_window throughput
  local file marker wrapper t0 t1 pid kind
  file="${TRYBIT_BENCH_FILE:-/tmp/trybit-bench-200mb.txt}"
  if [ ! -f "$file" ]; then
    printf 'generating %s (200 MB)\n' "$file" >&2
    yes 'the quick brown fox jumps over the lazy dog 0123456789' | head -c 209715200 > "$file" || true
  fi
  for kind in upstream trybit; do
    marker="$(mktemp)"
    wrapper=""
    : > "$marker"
    t0="$(now_ms)"
    if [ "$kind" = upstream ]; then
      "$UPSTREAM_BIN" start --always-new-process -- sh -c "cat $file; date +%s%3N > $marker" >/dev/null 2>&1 &
    else
      wrapper="$(make_shell "cat $file; date +%s%3N > $marker")"
      SHELL="$wrapper" "$TRYBIT_BIN" >/dev/null 2>&1 &
    fi
    pid=$!
    for _ in $(seq 1 2400); do [ -s "$marker" ] && break; sleep 0.05; done
    t1="$(cat "$marker" 2>/dev/null || printf 0)"
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    [ -n "$wrapper" ] && rm -f "$wrapper"
    rm -f "$marker"
    [ "${t1:-0}" -gt 0 ] 2>/dev/null || die "the $kind transfer never finished within 120 s"
    printf '%s_throughput_ms %s\n' "$kind" "$((t1 - t0))"
    printf '%s_throughput_mb_s %s\n' "$kind" "$((209715200 / 1024 / 1024 * 1000 / (t1 - t0)))"
  done
}

cmd_latency() {
  local log
  log="${TMPDIR:-/tmp}/trybit-latency.log"
  TRYBIT_TERMINAL_LATENCY_LOG="$log" \
    ./scripts/latency.sh "$log" ./target/release/trybit-terminal || die "the latency harness failed"
  python3 scripts/latency_stats.py "$log"
}

cmd_all() {
  mkdir -p "$RUNS"
  {
    printf '# run %s\n' "$(date -Is)"
    printf 'rev %s\n' "$(git -C "$UPSTREAM_DIR" rev-parse HEAD 2>/dev/null || printf unknown)"
    printf 'host %s\n' "$(uname -srmo)"
    cmd_size
    cmd_start 3 || true
    cmd_rss_idle || true
    cmd_rss_full || true
    cmd_latency || true
    cmd_throughput || true
  } | tee "$RUNS/$(date +%Y%m%dT%H%M%S)-all.txt"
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
