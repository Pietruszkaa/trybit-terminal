#!/usr/bin/env bash
# Summary: the pre-commit and CI check set from agents.md §P: format, lint, tests, docs, licences, documentation links.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

failed=0
step() {
  local name="$1"; shift
  printf '\n== %s\n' "$name"
  if "$@"; then
    printf 'ok: %s\n' "$name"
  else
    printf 'FAILED: %s\n' "$name" >&2
    failed=1
  fi
}

# Docs and links work now; the cargo steps need a package, which arrives in phase 2.
step "docs" ./scripts/check-docs.sh
step "notices" python3 scripts/notices.py --check

if [ -f Cargo.toml ]; then
  step "fmt" cargo fmt --all --check
  step "clippy" cargo clippy --workspace --all-targets --all-features -- -D warnings
  step "test" cargo test --workspace --all-features
  step "doc" env RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
  if command -v cargo-deny >/dev/null; then
    step "deny" cargo deny check
  else
    printf '\n== deny\nFAILED: cargo-deny is not installed, install it with: cargo install cargo-deny --locked\n' >&2
    failed=1
  fi
else
  printf '\n== cargo\nskipped: no Cargo.toml yet (phase 1 has no package)\n'
fi

exit "$failed"
