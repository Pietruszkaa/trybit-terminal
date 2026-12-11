#!/usr/bin/env bash
# Summary: checks that every docs file opens with a Summary line, that no template placeholder survived, and that local markdown links point at files that exist.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
failed=0
bad() { printf 'FAIL %s\n' "$*" >&2; failed=1; }

files() { find . -name '*.md' -not -path './target/*' -not -path './vendor/*' -not -path './screenshots/*' -type f | sort; }

# 1. Every markdown file under docs/ opens with a Summary line.
for file in $(find docs -name '*.md' -type f | sort); do
  if ! head -1 "$file" | grep -q '^Summary: '; then
    bad "$file: first line is not a Summary line"
  fi
done

# 2. No unreplaced template placeholder.
for file in $(files); do
  if grep -q -E '\{\{[^}]*\}\}' "$file"; then
    bad "$file: contains a {{ }} placeholder"
  fi
done

# 3. Local links resolve. http(s), mailto and pure anchors are skipped.
for file in $(files); do
  dir="$(dirname "$file")"
  for link in $(grep -o -E '\]\([^)#][^)]*\)' "$file" 2>/dev/null | sed -E 's/^\]\(//; s/\)$//'); do
    case "$link" in
      http*|mailto:*|'#'*) continue ;;
    esac
    target="${link%%#*}"
    if [ ! -e "$dir/$target" ] && [ ! -e "$target" ]; then
      bad "$file: link target missing: $link"
    fi
  done
done

[ "$failed" -eq 0 ] && printf 'docs ok: %s files\n' "$(files | wc -l)"
exit "$failed"
