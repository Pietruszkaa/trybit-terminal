#!/usr/bin/env bash
# Summary: keeps the upstream WezTerm pin visible: shows the pinned rev, the upstream head, and whether they differ; clones the baseline checkout.
set -euo pipefail
set -o pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BENCH_DIR="${TRYBIT_BENCH_DIR:-$HOME/.cache/trybit/terminal/baseline}"
UPSTREAM_DIR="$BENCH_DIR/wezterm"
REMOTE="https://github.com/wezterm/wezterm.git"

die() { printf '%s\n' "$*" >&2; exit 1; }

pinned_rev() {
  if [ -f "$ROOT/Cargo.toml" ]; then
    local rev
    rev="$(grep -o -E 'rev *= *"[0-9a-f]{40}"' "$ROOT/Cargo.toml" | head -1 | grep -o -E '[0-9a-f]{40}' || true)"
    if [ -n "$rev" ]; then printf '%s' "$rev"; return; fi
  fi
  # Phase 1 records the rev in the performance contract before any Cargo.toml exists.
  grep -o -E '\b[0-9a-f]{40}\b' "$ROOT/docs/perf/README.md" | head -1
}

cmd_status() {
  local pinned head
  pinned="$(pinned_rev)"
  head="$(git ls-remote "$REMOTE" refs/heads/main | cut -f1)"
  [ -n "$pinned" ] || die "no pinned rev found in Cargo.toml or docs/perf/README.md"
  printf 'pinned   %s\n' "$pinned"
  printf 'upstream %s\n' "$head"
  if [ "$pinned" = "$head" ]; then
    printf 'state    current\n'
  else
    printf 'state    behind; a bump is its own phase item (ADR 0001 rule 3)\n'
  fi
  if [ -d "$UPSTREAM_DIR" ]; then
    printf 'checkout %s\n' "$(git -C "$UPSTREAM_DIR" rev-parse HEAD)"
  else
    printf 'checkout missing; run: %s clone\n' "$0"
  fi
}

cmd_clone() {
  [ -d "$UPSTREAM_DIR" ] && die "checkout already exists at $UPSTREAM_DIR"
  mkdir -p "$BENCH_DIR"
  git clone --depth 1 --branch main "$REMOTE" "$UPSTREAM_DIR"
  git -C "$UPSTREAM_DIR" rev-parse HEAD
}

cmd_head() { git ls-remote "$REMOTE" refs/heads/main | cut -f1; }

case "${1:-status}" in
  status) cmd_status ;;
  clone) cmd_clone ;;
  head) cmd_head ;;
  *) die "usage: $0 [status|clone|head]" ;;
esac
