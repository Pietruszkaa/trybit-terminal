#!/usr/bin/env bash
# Summary: the real-app performance harness: size, start to first presented frame,
# memory, throughput and input latency (shell echo, split/session restore and UI chords).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH_DIR="${TRYBIT_BENCH_DIR:-$HOME/.cache/trybit/terminal/baseline}"
UPSTREAM_DIR="$BENCH_DIR/wezterm"
UPSTREAM_BIN="$UPSTREAM_DIR/target/release/wezterm"
UPSTREAM_LATENCY_BIN="${TRYBIT_UPSTREAM_LATENCY_BIN:-$BENCH_DIR/wezterm-latency-bin/wezterm}"
UPSTREAM_LATENCY_PATCH="$ROOT/scripts/patches/wezterm-log-micros.patch"
TRYBIT_BIN="${TRYBIT_BENCH_BIN:-$ROOT/target/release/trybit-terminal}"
RUNS="$ROOT/docs/perf/runs"
START_RUNS="${BENCH_START_RUNS:-10}"
IDLE_SECONDS="${BENCH_IDLE_SECONDS:-60}"
FULL_SECONDS="${BENCH_FULL_SECONDS:-12}"
LATENCY_KEYS="${BENCH_LATENCY_KEYS:-200}"
LATENCY_GAP_MS="${BENCH_LATENCY_GAP_MS:-200}"
UI_ACTIONS="${BENCH_UI_ACTIONS:-palette escape settings escape sidebar sidebar snippet_group escape split_horizontal close_pane}"
UI_GAP_MS="${BENCH_UI_GAP_MS:-400}"

die() { printf '%s\n' "$*" >&2; exit 1; }
now_ms() { date +%s%3N; }
now_ns() {
  if [ -n "${EPOCHREALTIME:-}" ]; then
    local t="${EPOCHREALTIME/./}"
    t="${t/,/}"
    printf '%s000' "$t"
  else
    date +%s%N
  fi
}
need_bin() { [ -x "$UPSTREAM_BIN" ] || die "no binary at $UPSTREAM_BIN; run: ./scripts/bench.sh build"; }
need_trybit() { [ -x "$TRYBIT_BIN" ] || die "no binary at $TRYBIT_BIN; run: ./scripts/bench.sh build"; }

median() {
  sort -n | awk '{a[NR]=$1} END {
    if (NR == 0) exit
    if (NR % 2) printf "%.3f\n", a[(NR+1)/2]
    else printf "%.3f\n", (a[NR/2] + a[NR/2+1]) / 2
  }'
}

cmd_build() {
  [ -d "$UPSTREAM_DIR" ] || die "no checkout at $UPSTREAM_DIR; run: ./scripts/upstream.sh clone"
  local start end
  printf 'rev %s\n' "$(git -C "$UPSTREAM_DIR" rev-parse HEAD)"
  start="$(date +%s)"
  CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
    cargo build --release --offline -j "${CARGO_BUILD_JOBS:-2}" --manifest-path "$UPSTREAM_DIR/Cargo.toml"
  end="$(date +%s)"
  printf 'build_seconds %s\n' "$((end - start))"
  start="$(date +%s)"
  CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
    cargo build --release --offline --locked -j "${CARGO_BUILD_JOBS:-2}" \
      --bin trybit-terminal --bin trybit-terminal-askpass --manifest-path "$ROOT/Cargo.toml"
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
  local up_raw up_strip our_raw our_strip ratio verdict target
  up_raw="$(stat -c %s "$UPSTREAM_BIN")"
  up_strip="$(stripped_size "$UPSTREAM_BIN")"
  our_raw="$(stat -c %s "$TRYBIT_BIN")"
  our_strip="$(stripped_size "$TRYBIT_BIN")"
  ratio="$(awk -v a="$our_strip" -v b="$up_strip" 'BEGIN { printf "%.3f", a / b }')"
  verdict="$(awk -v a="$our_strip" -v b="$up_strip" 'BEGIN { print (a / b <= 0.60) ? "met" : "missed" }')"
  target="$(awk -v a="$our_strip" -v b="$up_strip" 'BEGIN { print (a / b <= 0.55) ? "met" : "missed" }')"
  printf 'upstream_raw_bytes %s\n' "$up_raw"
  printf 'upstream_stripped_bytes %s\n' "$up_strip"
  printf 'trybit_raw_bytes %s\n' "$our_raw"
  printf 'trybit_stripped_bytes %s\n' "$our_strip"
  printf 'size_ratio %s\n' "$ratio"
  printf 'size_verdict %s (limit 0.60)\n' "$verdict"
  printf 'size_target_verdict %s (target 0.55)\n' "$target"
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
  local wrapper command="$1"
  wrapper="$(mktemp "${TMPDIR:-/tmp}/trybit-bench-shell.XXXXXX")"
  {
    printf '#!/bin/sh\n'
    printf '%s\n' "$command"
  } > "$wrapper"
  chmod +x "$wrapper"
  printf '%s' "$wrapper"
}

# The benchmark configs are written fresh, so a run never reads or writes the owner's
# config or session file. The default case is a plain shell. The rich case has profiles,
# snippets and a restored two-tab window with three split panes in the active tab.
prepare_run_dir() { # variant -> directory path on stdout
  local variant="$1" dir
  dir="$(mktemp -d "${TMPDIR:-/tmp}/trybit-bench.XXXXXX")"
  if [ "$variant" = rich ]; then
    cat > "$dir/config.toml" <<'EOF'
theme = "dark"
font_family = "LiterationMono Nerd Font Mono"
font_size = 14.0
scrollback = 3500

[profiles.build]
command = "sh"
icon = "terminal"
colour = "#2f6f4f"

[profiles.logs]
command = "sh"
icon = "server"
colour = "#3a5a78"

[profiles.monitor]
command = "sh"
icon = "globe"
colour = "#6b4f2a"

[profiles.notes]
command = "sh"
icon = "folder"
colour = "#5a4a78"

[profiles.deploy]
command = "sh"
icon = "terminal"

[profiles.docs]
command = "sh"
icon = "folder"

[snippets.status]
text = "git status --short"
profiles = ["build", "logs"]

[snippets.logs]
text = "journalctl --user -n 50"
profiles = ["logs"]

[snippets.tests]
text = "cargo test --offline --workspace"
profiles = ["build"]

[snippets.monitor]
text = "ps -eo pid,comm,%cpu,%mem --sort=-%cpu | head"
profiles = ["monitor"]

[snippets.notes]
text = "ls -la"
profiles = ["notes"]

[snippets.all]
text = "date -Is"

[ui]
logo = true
tab_numbers = true
status_bar = true
close_profile_tabs = true
restore_session = true
sidebar = true
sidebar_side = "right"
onboarding = false
recent_profiles = ["build", "logs", "monitor"]
EOF
    cat > "$dir/session.toml" <<'EOF'
active = 0

[[tabs]]
title = "work"
focus = 0
root = 4

[[tabs.nodes]]
pane = 0

[[tabs.nodes]]
pane = 1

[[tabs.nodes]]
axis = "vertical"
ratio = 0.5
first = 0
second = 1

[[tabs.nodes]]
pane = 2

[[tabs.nodes]]
axis = "horizontal"
ratio = 0.5
first = 2
second = 3

[[tabs.panes]]

[[tabs.panes]]
profile = "build"

[[tabs.panes]]
profile = "logs"

[[tabs]]
title = "notes"
focus = 0
root = 0

[[tabs.nodes]]
pane = 0

[[tabs.panes]]
profile = "notes"
EOF
  else
    cat > "$dir/config.toml" <<'EOF'
theme = "dark"
font_family = "LiterationMono Nerd Font Mono"
font_size = 14.0
scrollback = 3500

[ui]
onboarding = false
restore_session = false
sidebar = true
status_bar = true
EOF
  fi
  printf '%s' "$dir"
}

trybit_config() { printf '%s/config.toml' "$1"; }

stop_run() { # pid dir wrapper
  kill "$1" 2>/dev/null || true
  wait "$1" 2>/dev/null || true
  if [ -n "$2" ]; then rm -rf "$2"; fi
  if [ -n "$3" ]; then rm -f "$3"; fi
}

# The first presented frame that shows shell output. The app writes the compositor's
# shown timestamp in `presented_wall_ns`; the start instant is taken just before exec.
start_first_frame() { # variant count
  local variant="$1" count="${2:-$START_RUNS}" i dir wrapper log pid t0 wall ms
  for i in $(seq 1 "$count"); do
    dir="$(prepare_run_dir "$variant")"
    wrapper="$(make_shell "printf 'bench-ready\n'; exec /bin/sh")"
    log="$dir/startup.log"
    t0="$(now_ns)"
    TRYBIT_TERMINAL_LATENCY_LOG="$log" \
      TRYBIT_TERMINAL_CONFIG="$(trybit_config "$dir")" \
      SHELL="$wrapper" "$TRYBIT_BIN" >/dev/null 2>"$dir/stderr" &
    pid=$!
    wall="-1"
    for _ in $(seq 1 1000); do
      if [ -s "$log" ]; then
        wall="$(awk -F'presented_wall_ns=' '/^startup /{print $2}' "$log" | tail -1)"
        if [ -n "$wall" ] && [ "$wall" != "-1" ]; then break; fi
      fi
      if ! kill -0 "$pid" 2>/dev/null; then break; fi
      sleep 0.01
    done
    if [ -z "$wall" ] || [ "$wall" = "-1" ]; then
      tail -5 "$dir/stderr" >&2 || true
      stop_run "$pid" "$dir" "$wrapper"
      die "the $variant run gave no first presented frame"
    fi
    if [ "$variant" = rich ] && ! grep -q 'session: restored 2 tab' "$dir/stderr"; then
      tail -10 "$dir/stderr" >&2 || true
      stop_run "$pid" "$dir" "$wrapper"
      die "the rich startup run did not restore the two-tab session"
    fi
    ms="$(awk -v s="$t0" -v e="$wall" 'BEGIN { printf "%.3f", (e - s) / 1000000 }')"
    stop_run "$pid" "$dir" "$wrapper"
    printf 'sample trybit_%s_start_to_first_frame_ms %s\n' "$variant" "$ms"
  done
}

start_to_shell_upstream() { # n
  local n="${1:-$START_RUNS}" i marker t0 t1 value
  for i in $(seq 1 "$n"); do
    marker="$(mktemp "${TMPDIR:-/tmp}/trybit-bench-marker.XXXXXX")"
    : > "$marker"
    t0="$(now_ms)"
    "$UPSTREAM_BIN" --config-file /dev/null start --always-new-process -- \
      sh -c "date +%s%3N > $marker" >/dev/null 2>&1 &
    local pid=$!
    for _ in $(seq 1 200); do [ -s "$marker" ] && break; sleep 0.05; done
    t1="$(cat "$marker" 2>/dev/null || printf 0)"
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    rm -f "$marker"
    [ "${t1:-0}" -gt 0 ] 2>/dev/null || die "the upstream shell never started"
    value=$((t1 - t0))
    printf 'sample upstream_start_to_shell_ms %s\n' "$value"
  done
}

cmd_start() {
  local count="${1:-$START_RUNS}"
  need_window start
  printf '# start: upstream process start to shell marker\n'
  start_to_shell_upstream "$count"
  printf '# start: TryBit process start to first presented frame with shell output\n'
  start_first_frame default "$count"
  start_first_frame rich "$count"
}

window_rss() { # kind wait_s
  local kind="$1" wait_s="$2" pid rss peak wrapper="" dir=""
  case "$kind" in
    upstream-idle)
      "$UPSTREAM_BIN" --config-file /dev/null start --always-new-process -- sh >/dev/null 2>&1 & ;;
    upstream-full)
      "$UPSTREAM_BIN" --config-file /dev/null start --always-new-process -- \
        sh -c 'seq 1 2000000; sleep 30' >/dev/null 2>&1 & ;;
    trybit-default-idle)
      dir="$(prepare_run_dir default)"
      wrapper="$(make_shell "printf 'bench-ready\n'; exec /bin/sh")"
      TRYBIT_TERMINAL_CONFIG="$(trybit_config "$dir")" SHELL="$wrapper" \
        "$TRYBIT_BIN" >/dev/null 2>&1 & ;;
    trybit-rich-idle)
      dir="$(prepare_run_dir rich)"
      wrapper="$(make_shell "printf 'bench-ready\n'; exec /bin/sh")"
      TRYBIT_TERMINAL_CONFIG="$(trybit_config "$dir")" SHELL="$wrapper" \
        "$TRYBIT_BIN" >/dev/null 2>&1 & ;;
    trybit-default-full)
      dir="$(prepare_run_dir default)"
      wrapper="$(make_shell 'seq 1 2000000; sleep 30')"
      TRYBIT_TERMINAL_CONFIG="$(trybit_config "$dir")" SHELL="$wrapper" \
        "$TRYBIT_BIN" >/dev/null 2>&1 & ;;
    trybit-rich-full)
      dir="$(prepare_run_dir rich)"
      wrapper="$(make_shell 'seq 1 2000000; sleep 30')"
      TRYBIT_TERMINAL_CONFIG="$(trybit_config "$dir")" SHELL="$wrapper" \
        "$TRYBIT_BIN" >/dev/null 2>&1 & ;;
    *)
      die "unknown rss kind: $kind" ;;
  esac
  pid=$!
  sleep "$wait_s"
  if ! kill -0 "$pid" 2>/dev/null; then
    [ -n "$wrapper" ] && rm -f "$wrapper"
    [ -n "$dir" ] && rm -rf "$dir"
    die "$kind exited before it could be measured"
  fi
  rss="$(vm_kb "$pid" VmRSS:)"
  peak="$(vm_kb "$pid" VmHWM:)"
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  [ -n "$wrapper" ] && rm -f "$wrapper"
  [ -n "$dir" ] && rm -rf "$dir"
  printf '%s %s' "$rss" "$peak"
}

cmd_rss_idle() {
  need_window rss-idle
  local up_rss up_peak our_rss our_peak rich_rss rich_peak ratio verdict
  read -r up_rss up_peak <<< "$(window_rss upstream-idle "$IDLE_SECONDS")" || true
  read -r our_rss our_peak <<< "$(window_rss trybit-default-idle "$IDLE_SECONDS")" || true
  read -r rich_rss rich_peak <<< "$(window_rss trybit-rich-idle "$IDLE_SECONDS")" || true
  ratio="$(awk -v a="$our_rss" -v b="$up_rss" 'BEGIN { printf "%.3f", a / b }')"
  verdict="$(awk -v a="$our_rss" -v b="$up_rss" 'BEGIN { print (a / b <= 0.70) ? "met" : "missed" }')"
  printf 'rss_idle_wait_s %s\n' "$IDLE_SECONDS"
  printf 'upstream_rss_idle_kb %s\nupstream_rss_idle_peak_kb %s\n' "$up_rss" "$up_peak"
  printf 'trybit_rss_idle_kb %s\ntrybit_rss_idle_peak_kb %s\n' "$our_rss" "$our_peak"
  printf 'trybit_rich_rss_idle_kb %s\ntrybit_rich_rss_idle_peak_kb %s\n' "$rich_rss" "$rich_peak"
  printf 'rss_idle_ratio %s\nrss_idle_verdict %s (limit 0.70)\n' "$ratio" "$verdict"
}

cmd_rss_full() {
  need_window rss-full
  local up_rss up_peak our_rss our_peak rich_rss rich_peak ratio verdict
  read -r up_rss up_peak <<< "$(window_rss upstream-full "$FULL_SECONDS")" || true
  read -r our_rss our_peak <<< "$(window_rss trybit-default-full "$FULL_SECONDS")" || true
  read -r rich_rss rich_peak <<< "$(window_rss trybit-rich-full "$FULL_SECONDS")" || true
  ratio="$(awk -v a="$our_rss" -v b="$up_rss" 'BEGIN { printf "%.3f", a / b }')"
  verdict="$(awk -v a="$our_rss" -v b="$up_rss" 'BEGIN { print (a / b <= 0.70) ? "met" : "missed" }')"
  printf 'rss_full_wait_s %s\n' "$FULL_SECONDS"
  printf 'upstream_rss_full_kb %s\nupstream_rss_full_peak_kb %s\n' "$up_rss" "$up_peak"
  printf 'trybit_rss_full_kb %s\ntrybit_rss_full_peak_kb %s\n' "$our_rss" "$our_peak"
  printf 'trybit_rich_rss_full_kb %s\ntrybit_rich_rss_full_peak_kb %s\n' "$rich_rss" "$rich_peak"
  printf 'rss_full_ratio %s\nrss_full_verdict %s (limit 0.70)\n' "$ratio" "$verdict"
}

throughput_one() { # kind file
  local kind="$1" file="$2" marker wrapper="" dir="" pid t0 t1
  marker="$(mktemp "${TMPDIR:-/tmp}/trybit-bench-marker.XXXXXX")"
  : > "$marker"
  t0="$(now_ms)"
  case "$kind" in
    upstream)
      "$UPSTREAM_BIN" --config-file /dev/null start --always-new-process -- \
        sh -c "cat $file; date +%s%3N > $marker" >/dev/null 2>&1 & ;;
    trybit-default)
      dir="$(prepare_run_dir default)"
      wrapper="$(make_shell "cat $file; date +%s%3N > $marker")"
      TRYBIT_TERMINAL_CONFIG="$(trybit_config "$dir")" SHELL="$wrapper" \
        "$TRYBIT_BIN" >/dev/null 2>&1 & ;;
    trybit-rich)
      dir="$(prepare_run_dir rich)"
      wrapper="$(make_shell "cat $file; date +%s%3N > $marker")"
      TRYBIT_TERMINAL_CONFIG="$(trybit_config "$dir")" SHELL="$wrapper" \
        "$TRYBIT_BIN" >/dev/null 2>&1 & ;;
    *) die "unknown throughput kind: $kind" ;;
  esac
  pid=$!
  for _ in $(seq 1 2400); do [ -s "$marker" ] && break; sleep 0.05; done
  t1="$(cat "$marker" 2>/dev/null || printf 0)"
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  [ -n "$wrapper" ] && rm -f "$wrapper"
  [ -n "$dir" ] && rm -rf "$dir"
  rm -f "$marker"
  [ "${t1:-0}" -gt 0 ] 2>/dev/null || die "the $kind transfer never finished within 120 s"
  printf '%s_throughput_ms %s\n' "$kind" "$((t1 - t0))"
  printf '%s_throughput_mb_s %s\n' "$kind" "$((209715200 / 1024 / 1024 * 1000 / (t1 - t0)))"
}

cmd_throughput() {
  need_window throughput
  local file
  file="${TRYBIT_BENCH_FILE:-/tmp/trybit-bench-200mb.txt}"
  if [ ! -f "$file" ]; then
    printf 'generating %s (200 MB)\n' "$file" >&2
    yes 'the quick brown fox jumps over the lazy dog 0123456789' | head -c 209715200 > "$file" || true
  fi
  throughput_one upstream "$file"
  throughput_one trybit-default "$file"
  throughput_one trybit-rich "$file"
  printf 'throughput_dropped_frames not_measured (the app has no dropped-frame counter)\n'
}

# The upstream latency binary keeps the same code and has one patch to the logger
# timestamp. Build it once, save it under the benchmark directory, and restore the
# unpatched source and baseline binary afterwards.
cmd_build_upstream_latency() {
  need_bin
  if [ -x "$UPSTREAM_LATENCY_BIN" ] && [ "${BENCH_REBUILD_LATENCY:-0}" != "1" ]; then
    printf 'upstream_latency_bin %s (already built)\n' "$UPSTREAM_LATENCY_BIN"
    return
  fi
  [ -d "$UPSTREAM_DIR" ] || die "no checkout at $UPSTREAM_DIR; run: ./scripts/upstream.sh clone"
  [ -z "$(git -C "$UPSTREAM_DIR" status --porcelain)" ] || \
    die "the upstream checkout has local changes; clean it before building the latency binary"
  local saved saved_gui gui="$UPSTREAM_DIR/target/release/wezterm-gui"
  [ -x "$gui" ] || die "no GUI binary at $gui"
  saved="$(mktemp "${TMPDIR:-/tmp}/trybit-bench-wezterm.XXXXXX")"
  saved_gui="$(mktemp "${TMPDIR:-/tmp}/trybit-bench-wezterm-gui.XXXXXX")"
  cp "$UPSTREAM_BIN" "$saved"
  cp "$gui" "$saved_gui"
  restore_upstream() {
    cp "$saved" "$UPSTREAM_BIN"
    cp "$saved_gui" "$gui"
    rm -f "$saved" "$saved_gui"
    git -C "$UPSTREAM_DIR" checkout -- env-bootstrap/src/ringlog.rs
  }
  trap restore_upstream EXIT
  git -C "$UPSTREAM_DIR" apply -p0 "$UPSTREAM_LATENCY_PATCH"
  (
    cd "$UPSTREAM_DIR"
    CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
      cargo clean --offline -p env-bootstrap >/dev/null
    CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" \
      cargo build --release --offline -j "${CARGO_BUILD_JOBS:-2}"
  )
  mkdir -p "$(dirname "$UPSTREAM_LATENCY_BIN")"
  cp "$UPSTREAM_BIN" "$UPSTREAM_LATENCY_BIN"
  cp "$gui" "$(dirname "$UPSTREAM_LATENCY_BIN")/wezterm-gui"
  restore_upstream
  trap - EXIT
  printf 'upstream_latency_bin %s\n' "$UPSTREAM_LATENCY_BIN"
}

ensure_upstream_latency() {
  [ -x "$UPSTREAM_LATENCY_BIN" ] || cmd_build_upstream_latency
}

run_trybit_latency() { # name variant mode
  local name="$1" variant="$2" mode="$3" dir log
  dir="$(prepare_run_dir "$variant")"
  log="$dir/latency.log"
  printf '\n# latency %s (config=%s, mode=%s)\n' "$name" "$variant" "$mode"
  if [ "$mode" = ui ]; then
    TRYBIT_TERMINAL_LATENCY_LOG="$log" TRYBIT_TERMINAL_NO_PRESENT=1 \
      TRYBIT_TERMINAL_CONFIG="$(trybit_config "$dir")" \
      SHELL=/bin/sh LATENCY_ACTIONS="$UI_ACTIONS" LATENCY_GAP_MS="$UI_GAP_MS" \
      ./scripts/latency.sh "$log" "$TRYBIT_BIN"
  else
    TRYBIT_TERMINAL_LATENCY_LOG="$log" \
      TRYBIT_TERMINAL_CONFIG="$(trybit_config "$dir")" \
      SHELL=/bin/sh LATENCY_KEYS="$LATENCY_KEYS" LATENCY_GAP_MS="$LATENCY_GAP_MS" \
      ./scripts/latency.sh "$log" "$TRYBIT_BIN"
  fi
  if [ "$variant" = rich ] && ! grep -q 'session: restored 2 tab' "$log.app"; then
    printf 'latency: the rich run did not restore the two-tab session\n' >&2
    tail -10 "$log.app" >&2 || true
    rm -rf "$dir"
    die "the rich session was not restored"
  fi
  LATENCY_REFRESH_HZ=60 python3 scripts/latency_stats.py "$log"
  rm -rf "$dir"
}

run_upstream_latency() { # name
  local name="$1" dir log stats
  ensure_upstream_latency
  dir="$(mktemp -d "${TMPDIR:-/tmp}/trybit-bench-upstream.XXXXXX")"
  log="$dir/latency.log"
  printf 'return { debug_key_events = true }\n' > "$dir/wezterm.lua"
  printf '\n# latency %s (upstream %s, log patch)\n' "$name" "$UPSTREAM_LATENCY_BIN"
  WEZTERM_LOG=wezterm_gui::termwindow=debug \
    LATENCY_KEYS="$LATENCY_KEYS" LATENCY_GAP_MS="$LATENCY_GAP_MS" \
    ./scripts/latency.sh "$log" "$UPSTREAM_LATENCY_BIN" \
      --config-file "$dir/wezterm.lua" \
      start --always-new-process -- sh
  stats="$log"
  [ -s "$stats" ] || stats="$log.app"
  LATENCY_REFRESH_HZ=60 python3 scripts/latency_stats.py "$stats"
  rm -rf "$dir"
}

cmd_latency() {
  need_trybit
  run_upstream_latency upstream-default
  run_trybit_latency trybit-default default echo
  run_trybit_latency trybit-rich rich echo
  run_trybit_latency trybit-rich-ui rich ui
}

cmd_latency_real() {
  need_trybit
  local dir log frame_ns refresh
  dir="$(prepare_run_dir default)"
  log="$dir/latency.log"
  TRYBIT_TERMINAL_CONFIG="$(trybit_config "$dir")" \
    ./scripts/latency-real.sh "$log" "$TRYBIT_BIN"
  frame_ns="$(grep -o 'compositor frame period [0-9]*' "$log.app" | tail -1 | grep -o '[0-9]*$' || true)"
  if [ -n "$frame_ns" ]; then
    refresh="$(awk -v ns="$frame_ns" 'BEGIN { printf "%.3f", 1e9 / ns }')"
    LATENCY_REFRESH_HZ="$refresh" python3 scripts/latency_stats.py "$log"
  else
    LATENCY_REFRESH_HZ=60 python3 scripts/latency_stats.py "$log"
  fi
  rm -rf "$dir"
}

cmd_compare() {
  local files=() old new
  if [ "$#" -ge 2 ]; then
    old="$1"
    new="$2"
  else
    mapfile -t files < <(ls -1t "$RUNS"/*-all.txt 2>/dev/null || true)
    [ "${#files[@]}" -ge 2 ] || die "need two recorded runs under $RUNS"
    new="${files[0]}"
    old="${files[1]}"
  fi
  python3 - "$old" "$new" <<'PY'
import sys

def read(path):
    values = {}
    for line in open(path, errors="replace"):
        parts = line.strip().split()
        if len(parts) == 2:
            try:
                values[parts[0]] = float(parts[1])
            except ValueError:
                pass
    return values

old_path, new_path = sys.argv[1], sys.argv[2]
old, new = read(old_path), read(new_path)
print(f"old {old_path}")
print(f"new {new_path}")
for key in old:
    if key not in new:
        continue
    before, after = old[key], new[key]
    if before == 0:
        change = "n/a"
    else:
        change = f"{(after - before) / before * 100:+.1f}%"
    print(f"{key:42s} {before:12.3f} -> {after:12.3f}  {change}")
PY
}

cmd_all() {
  need_window all
  mkdir -p "$RUNS"
  local file
  file="$RUNS/$(date +%Y%m%dT%H%M%S)-all.txt"
  {
    printf '# run %s\n' "$(date -Is)"
    printf 'upstream_rev %s\n' "$(git -C "$UPSTREAM_DIR" rev-parse HEAD 2>/dev/null || printf unknown)"
    printf 'trybit_commit %s\n' "$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || printf unknown)"
    printf 'trybit_worktree %s changed file(s)\n' "$(git -C "$ROOT" status --porcelain 2>/dev/null | wc -l)"
    printf 'host %s\n' "$(uname -srmo)"
    printf 'machine %s\n' "$(LC_ALL=C lscpu 2>/dev/null | awk -F: '/Model name/{gsub(/^ +/, "", $2); print $2; exit}' || printf unknown)"
    printf 'rustc %s\n' "$(rustc --version 2>/dev/null || printf unknown)"
    printf 'cargo %s\n' "$(cargo --version 2>/dev/null || printf unknown)"
    printf 'idle_wait_s %s\n' "$IDLE_SECONDS"
    printf 'full_wait_s %s\n' "$FULL_SECONDS"
    printf 'start_runs %s\n' "$START_RUNS"
    printf 'latency_keys %s\n' "$LATENCY_KEYS"
    printf 'ui_actions %s\n' "$UI_ACTIONS"
    printf '# size\n'
    cmd_size
    printf '\n# start\n'
    cmd_start
    printf '\n# rss-idle\n'
    cmd_rss_idle
    printf '\n# rss-full\n'
    cmd_rss_full
    printf '\n# throughput\n'
    cmd_throughput
    printf '\n# latency\n'
    cmd_latency
    printf '\n# latency-real (not run unless BENCH_REAL_DISPLAY=1)\n'
    if [ "${BENCH_REAL_DISPLAY:-0}" = "1" ]; then
      cmd_latency_real
    else
      printf 'latency_real not_measured (needs the owner display and one click)\n'
    fi
  } 2>&1 | tee "$file"
}

case "${1:-all}" in
  build) cmd_build ;;
  build-upstream-latency) shift; cmd_build_upstream_latency ;;
  size) cmd_size ;;
  start) shift; cmd_start "${1:-}" ;;
  rss-idle) cmd_rss_idle ;;
  rss-full) cmd_rss_full ;;
  latency) cmd_latency ;;
  latency-real) cmd_latency_real ;;
  throughput) cmd_throughput ;;
  compare) shift; cmd_compare "$@" ;;
  all) cmd_all ;;
  one) shift; "cmd_${1//-/_}" ;;
  *) die "usage: $0 [build|build-upstream-latency|size|start|rss-idle|rss-full|latency|latency-real|throughput|all|compare|one <metric>]" ;;
esac
