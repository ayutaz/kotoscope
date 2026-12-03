#!/usr/bin/env bash
# Scan public OSS repositories with the KotoScope CLI (nightly evaluation).
#
# Reads repository URLs from benchmarks/oss-repos.txt (one "URL [REF]" per
# line, "#" comments allowed), shallow-clones each into a work directory and
# runs `kotoscope scan --json`. The CLI is still under development: if the
# `scan` subcommand does not exist yet, the script exits 0 with a notice.
#
# Usage: scripts/nightly-oss-eval.sh <kotoscope-binary> <work-dir> <output-dir>
set -euo pipefail

if [ $# -ne 3 ]; then
  echo "usage: $0 <kotoscope-binary> <work-dir> <output-dir>" >&2
  exit 2
fi
cli="$1"
work="$2"
out="$3"

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
list="$root/benchmarks/oss-repos.txt"

if [ ! -f "$list" ]; then
  echo "::notice::benchmarks/oss-repos.txt not found; skipping OSS scan evaluation"
  exit 0
fi
if ! "$cli" scan --help >/dev/null 2>&1; then
  echo "::notice::'kotoscope scan' is not available yet; skipping OSS scan evaluation"
  exit 0
fi

mkdir -p "$work" "$out"
status=0
while read -r url ref _; do
  case "$url" in '' | '#'*) continue ;; esac
  name="$(basename "$url" .git)"
  dest="$work/$name"
  echo "==> $url ${ref:-}"
  if [ -n "${ref:-}" ]; then
    git clone --quiet --depth 1 --branch "$ref" -- "$url" "$dest"
  else
    git clone --quiet --depth 1 -- "$url" "$dest"
  fi
  if ! "$cli" scan --json "$dest" >"$out/$name.json" 2>"$out/$name.stderr.log"; then
    echo "::warning::scan failed for $url"
    status=1
  fi
done <"$list"
exit "$status"
