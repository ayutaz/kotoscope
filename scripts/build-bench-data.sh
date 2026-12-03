#!/usr/bin/env bash
# Build KotoScope-Bench v0 end to end: cache -> generate -> check -> manifest.
#
#   scripts/build-bench-data.sh               # fetch pinned commits (network) + build + check
#   scripts/build-bench-data.sh --offline     # no network: rebuild from datasets/cache
#   scripts/build-bench-data.sh --refresh     # re-pin every repository to its latest commit
#   scripts/build-bench-data.sh --refresh-wikidata   # re-query Wikidata labels (network)
#
# Network steps: `fetch` (gh api + shallow sparse git clones into datasets/cache/) and,
# only when asked, `wikidata`. Everything else runs offline from the cache plus the
# committed files in datasets/kotoscope-bench/v0/ (sources.lock.json, annotations/).
# LLM readings (annotations/llm_readings.jsonl) are committed and never regenerated
# here; `llm-request` lists any term that still lacks one.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OFFLINE=0
REFRESH=""
REFRESH_WIKIDATA=0
for arg in "$@"; do
  case "$arg" in
    --offline) OFFLINE=1 ;;
    --refresh) REFRESH="--refresh" ;;
    --refresh-wikidata) REFRESH_WIKIDATA=1 ;;
    -h|--help) sed -n '2,14p' "$0"; exit 0 ;;
    *) echo "unknown option: $arg" >&2; exit 2 ;;
  esac
done

cd "$ROOT/python"
run() { uv run python -W ignore::DeprecationWarning -m kotoscope_tools.bench_data "$@" --root "$ROOT"; }

if [[ $OFFLINE -eq 0 ]]; then
  echo "== fetch (network: gh api, git)"
  run fetch $REFRESH
  if [[ $REFRESH_WIKIDATA -eq 1 ]]; then
    echo "== wikidata (network)"
    run wikidata
  fi
else
  [[ -d "$ROOT/datasets/cache" ]] || { echo "datasets/cache missing; run without --offline" >&2; exit 1; }
fi

echo "== llm-request (offline)"
run llm-request
TODO="$ROOT/datasets/cache/llm_request.tsv"
if [[ -s "$TODO" ]]; then
  echo "note: $(wc -l < "$TODO") terms have no LLM reading yet; they are left out (see $TODO)" >&2
fi

echo "== build (offline)"
run build > "$ROOT/datasets/cache/build-stats.json"

echo "== check (offline)"
run check
uv run pytest -q -p no:warnings tests/bench_data

echo "done: datasets/kotoscope-bench/v0/{terms,conversion}.jsonl, manifest.json"
