#!/usr/bin/env bash
# Sentence-level KotoScope-Bench evaluation with azooKey anco, end to end:
#   1. kotoscope benchmark run   (builds per-project dictionaries from pinned code checkouts)
#   2. inputs for anco           (project cases of projects that have a dictionary; general
#                                 cases repeated once per project dictionary = regression check)
#   3. run.sh                    (baseline / kotoscope / oracle / cross-project)
#   4. kotoscope benchmark score (metrics, bootstrap CIs, McNemar vs. baseline)
#
# Usage: benchmarks/azookey/run-kotoscope-bench.sh --split dev|test [--out DIR] [--kotoscope BIN]
# Prerequisites: scripts/fetch-bench-sources.sh --split <split>; benchmarks/azookey/build.sh.
# Tune on dev only. Run test once per release (docs/benchmarks/protocol.md).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
SPLIT=""; OUT=""; BIN=""
while [ $# -gt 0 ]; do
  case "$1" in
    --split) SPLIT="$2"; shift 2 ;;
    --out) OUT="$2"; shift 2 ;;
    --kotoscope) BIN="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
case "$SPLIT" in dev|test) ;; *) echo "--split dev|test is required" >&2; exit 2 ;; esac
OUT="${OUT:-$ROOT/benchmarks/results/local/kotoscope-bench-$SPLIT-$(date -u +%Y%m%dT%H%M%SZ)}"
if [ -z "$BIN" ]; then
  cargo build --release --locked -p kotoscope-cli --manifest-path "$ROOT/Cargo.toml"
  BIN="${CARGO_TARGET_DIR:-$ROOT/target}/release/kotoscope"
fi
mkdir -p "$OUT"
cd "$ROOT"

"$BIN" benchmark run --split "$SPLIT" --sources datasets/cache/code --output "$OUT/terms"

DICTS="$OUT/terms/dictionaries"
PROJECTS=()
while IFS= read -r f; do PROJECTS+=("$(basename "$f" .jsonl)"); done \
  < <(find "$DICTS" -maxdepth 1 -name '*.jsonl' | sort)
if [ "${#PROJECTS[@]}" -lt 2 ]; then
  echo "need at least two project dictionaries (cross-project condition); got ${#PROJECTS[@]}" >&2
  exit 1
fi
python3 - "$SPLIT" "$OUT" "${PROJECTS[@]}" <<'PY'
import json, sys
split, out, *projects = sys.argv[1:]
rows = [json.loads(l) for l in open("datasets/kotoscope-bench/v0/conversion.jsonl", encoding="utf-8")]
rows = [r for r in rows if r["split"] == split]
proj = [r for r in rows if r.get("project") in projects]
general = [r for r in rows if not r.get("project")]
skipped = sorted({r["project"] for r in rows if r.get("project") and r["project"] not in projects})
expanded = []
for p in projects:
    for r in general:
        q = dict(r); q["id"] = f'{r["id"]}@{p}'; q["project"] = p; expanded.append(q)
def dump(path, items):
    with open(path, "w", encoding="utf-8") as f:
        for r in items:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
dump(f"{out}/cases-project.jsonl", proj)
dump(f"{out}/cases-general.jsonl", expanded)
json.dump({"projects": projects, "project_cases": len(proj), "general_cases": len(general),
           "general_cases_expanded": len(expanded), "projects_without_dictionary": skipped},
          open(f"{out}/inputs.json", "w"), indent=2)
PY

DICT_ARGS=(); CROSS_ARGS=()
n=${#PROJECTS[@]}
for i in "${!PROJECTS[@]}"; do
  p="${PROJECTS[$i]}"; next="${PROJECTS[$(( (i + 1) % n ))]}"
  DICT_ARGS+=(--dict "$p=$DICTS/$p.jsonl")
  CROSS_ARGS+=(--cross-project "$p=$next")
done
benchmarks/azookey/run.sh --cases "$OUT/cases-project.jsonl" --split "$SPLIT" \
  "${DICT_ARGS[@]}" "${CROSS_ARGS[@]}" --n-best 10 --out "$OUT/anco-project" &
benchmarks/azookey/run.sh --cases "$OUT/cases-general.jsonl" --split "$SPLIT" \
  "${DICT_ARGS[@]}" --condition baseline --condition kotoscope --n-best 10 --out "$OUT/anco-general"
wait

ENGINE="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["engine"])' "$OUT/anco-project/baseline.json")"
"$BIN" benchmark score --split "$SPLIT" --baseline "$ENGINE/baseline" --output "$OUT/score-project" \
  --candidates "$OUT/anco-project/baseline.json" --candidates "$OUT/anco-project/kotoscope.json" \
  --candidates "$OUT/anco-project/cross-project.json" --candidates "$OUT/anco-project/oracle.json"
"$BIN" benchmark score --split "$SPLIT" --baseline "$ENGINE/baseline" --output "$OUT/score-general" \
  --candidates "$OUT/anco-general/baseline.json" --candidates "$OUT/anco-general/kotoscope.json"
echo "results: $OUT"
