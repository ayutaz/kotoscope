#!/usr/bin/env bash
# Fetch the *code* repositories of KotoScope-Bench projects at their pinned commits
# (from datasets/kotoscope-bench/v0/sources.lock.json, role == "code") into
# datasets/cache/code/<project>. These are what `kotoscope benchmark run` scans to build
# project dictionaries. The Japanese documentation repositories used to create the gold
# data are NOT scanned, so gold text never enters the dictionary.
#
# Usage: scripts/fetch-bench-sources.sh [--split dev|test|all] [--only <project>]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
LOCK="$ROOT/datasets/kotoscope-bench/v0/sources.lock.json"
MANIFEST="$ROOT/datasets/kotoscope-bench/v0/manifest.json"
DEST="$ROOT/datasets/cache/code"
SPLIT="all"
ONLY=""
while [ $# -gt 0 ]; do
  case "$1" in
    --split) SPLIT="$2"; shift 2 ;;
    --only) ONLY="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
mkdir -p "$DEST"
python3 - "$LOCK" "$MANIFEST" "$SPLIT" "$ONLY" <<'PY' |
import json, sys
lock, manifest, split, only = sys.argv[1:5]
splits = {s["project"]: s["split"] for s in json.load(open(manifest))["sources"]}
for s in json.load(open(lock)):
    if s.get("role") != "code" or not s.get("project"):
        continue
    p = s["project"]
    if only and p != only:
        continue
    if split != "all" and splits.get(p) != split:
        continue
    print(p, s["repo_url"], s["commit"])
PY
while read -r project url commit; do
  dir="$DEST/$project"
  if [ -d "$dir/.git" ] && [ "$(git -C "$dir" rev-parse HEAD 2>/dev/null)" = "$commit" ]; then
    echo "ok      $project @ ${commit:0:7}"
    continue
  fi
  rm -rf "$dir"
  mkdir -p "$dir"
  git -C "$dir" init -q
  git -C "$dir" remote add origin "$url"
  # Shallow fetch of exactly the pinned commit. Hooks are never run by fetch/checkout here.
  git -C "$dir" -c core.hooksPath=/dev/null fetch -q --depth 1 origin "$commit"
  git -C "$dir" -c core.hooksPath=/dev/null -c advice.detachedHead=false checkout -q FETCH_HEAD
  echo "fetched $project @ ${commit:0:7}"
done
