#!/usr/bin/env bash
# anco（AzooKeyKanaKanjiConverter）で条件ごとに変換評価を行い、正規化した結果 JSON を保存する。
#
#   ビルド（build.sh）→ 入力の変換（make-inputs）→ 条件ごとに anco evaluate → normalize → summary
#
# 使い方:
#   benchmarks/azookey/run.sh                       # 配線確認用サンプル（samples/）で全条件を実行
#   benchmarks/azookey/run.sh --cases PATH/conversion.jsonl --split test \
#       --dict alpha=PATH/alpha.jsonl --dict beta=PATH/beta.jsonl \
#       --cross-project alpha=beta --cross-project beta=alpha \
#       [--condition baseline --condition kotoscope ...] [--n-best 10] [--out DIR]
#
# 既定の条件: baseline と oracle は常に、kotoscope は --dict があるとき、
#             cross-project は --cross-project があるときに実行する。
# 出力: DIR（既定 benchmarks/results/local/azookey-<UTC時刻>）に
#   inputs/<condition>.anco-input.json, inputs/<condition>.manifest.json,
#   raw/<condition>.anco-output.json（anco の出力そのまま）, <condition>.json（正規化）, run.json
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
SAMPLES="$HERE/samples"

CASES=""
SPLIT=""
N_BEST=10
OUT=""
DICTS=()
CROSS=()
CONDS=()
while [ $# -gt 0 ]; do
  case "$1" in
    --cases) CASES="$2"; shift 2 ;;
    --split) SPLIT="$2"; shift 2 ;;
    --dict) DICTS+=("$2"); shift 2 ;;
    --cross-project) CROSS+=("$2"); shift 2 ;;
    --condition) CONDS+=("$2"); shift 2 ;;
    --n-best) N_BEST="$2"; shift 2 ;;
    --out) OUT="$2"; shift 2 ;;
    -h|--help) sed -n '2,18p' "$0"; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

if [ -z "$CASES" ]; then
  echo "note: --cases が無いので配線確認用サンプルで実行する（ベンチ結果ではない）" >&2
  CASES="$SAMPLES/conversion.jsonl"
  DICTS=("alpha=$SAMPLES/alpha.dictionary.jsonl" "beta=$SAMPLES/beta.dictionary.jsonl")
  CROSS=("alpha=beta" "beta=alpha")
fi
if [ ${#CONDS[@]} -eq 0 ]; then
  CONDS=(baseline)
  [ ${#DICTS[@]} -gt 0 ] && CONDS+=(kotoscope)
  CONDS+=(oracle)
  [ ${#CROSS[@]} -gt 0 ] && CONDS+=(cross-project)
fi
[ -n "$OUT" ] || OUT="$ROOT/benchmarks/results/local/azookey-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir -p "$OUT/inputs" "$OUT/raw"

ANCO="$("$HERE/build.sh" | tail -1)"
COMMIT="$(tr -d '[:space:]' < "$HERE/PINNED_COMMIT")"

tools() { uv run --quiet --project "$ROOT/python" python -m kotoscope_tools.anco "$@"; }

args=(make-inputs --cases "$CASES" --out-dir "$OUT/inputs")
[ -n "$SPLIT" ] && args+=(--split "$SPLIT")
for d in ${DICTS[@]+"${DICTS[@]}"}; do args+=(--dict "$d"); done
for c in ${CROSS[@]+"${CROSS[@]}"}; do args+=(--cross-project "$c"); done
for c in "${CONDS[@]}"; do args+=(--condition "$c"); done
tools "${args[@]}"

results=()
for c in "${CONDS[@]}"; do
  echo "evaluate: $c" >&2
  "$ANCO" evaluate "$OUT/inputs/$c.anco-input.json" --config_n_best "$N_BEST" --stable \
    --output "$OUT/raw/$c.anco-output.json"
  tools normalize --anco-output "$OUT/raw/$c.anco-output.json" \
    --manifest "$OUT/inputs/$c.manifest.json" --commit "$COMMIT" --out "$OUT/$c.json"
  results+=("$OUT/$c.json")
done

cat > "$OUT/run.json" <<JSON
{
  "engine": "anco@$COMMIT",
  "cases": "$CASES",
  "split": "${SPLIT}",
  "n_best": $N_BEST,
  "anco_options": ["--config_n_best", "$N_BEST", "--stable"],
  "conditions": [$(printf '"%s",' "${CONDS[@]}" | sed 's/,$//')],
  "swift": "$(swift --version 2>&1 | head -1 | sed 's/"/\\"/g')",
  "created_utc": "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
}
JSON

tools summary --cases "$CASES" --k 1 --k 5 --k "$N_BEST" "${results[@]}"
echo "results: $OUT" >&2
