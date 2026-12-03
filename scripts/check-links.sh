#!/usr/bin/env bash
# Check Markdown files for broken relative links and anchors (offline; external
# URLs are not fetched).
#
# Implementation: python/src/kotoscope_tools/check_links.py (stdlib only).
#
# Usage: scripts/check-links.sh [PATH ...]
#   Without PATH, checks the Markdown files git tracks or would track
#   (git-ignored files are skipped).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

if [ $# -eq 0 ] && git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  # Only files git would track: skips ignored caches such as datasets/cache/.
  files=()
  while IFS= read -r -d '' f; do
    [ -f "$f" ] && files+=("$f")
  done < <(git ls-files -z --cached --others --exclude-standard -- '*.md')
  if [ "${#files[@]}" -eq 0 ]; then
    echo "no markdown files found"
    exit 0
  fi
  set -- "${files[@]}"
fi

exec uv run --locked --project python python -m kotoscope_tools.check_links \
  --root "$root" "$@"
