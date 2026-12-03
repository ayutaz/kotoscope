#!/usr/bin/env bash
# Run benchmarks on a fixed, dedicated machine and keep the results locally.
#
# GitHub-hosted runners are noisy, so CI only flags large regressions (+30%).
# For precise numbers run this script on fixed hardware (AC power, no other
# load). Results go to benchmarks/results/local/<UTC timestamp>-<git sha>/
# (ignored by git) and are compared with the previous local run.
#
# Usage: scripts/bench-local.sh [--threshold-pct N] [-- <extra cargo bench args>]
#
# Environment:
#   CARGO_TARGET_DIR  respected (defaults to target/)
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

threshold=10
extra=()
while [ $# -gt 0 ]; do
  case "$1" in
    --threshold-pct)
      threshold="$2"
      shift 2
      ;;
    --)
      shift
      extra=("$@")
      break
      ;;
    -h | --help)
      sed -n '2,13p' "$0"
      exit 0
      ;;
    *)
      echo "unknown option: $1" >&2
      exit 2
      ;;
  esac
done

target_dir="${CARGO_TARGET_DIR:-$root/target}"
results_root="$root/benchmarks/results/local"
sha="$(git rev-parse --short HEAD 2>/dev/null || echo unknown)"
if [ -n "$(git status --porcelain 2>/dev/null)" ]; then sha="$sha-dirty"; fi
out="$results_root/$(date -u +%Y%m%dT%H%M%SZ)-$sha"
previous="$(find "$results_root" -mindepth 1 -maxdepth 1 -type d 2>/dev/null | sort | tail -n 1 || true)"

mkdir -p "$out"
{
  echo "date: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "commit: $sha"
  echo "host: $(uname -a)"
  rustc --version
  if command -v sysctl >/dev/null 2>&1; then sysctl -n machdep.cpu.brand_string 2>/dev/null || true; fi
  if [ -r /proc/cpuinfo ]; then grep -m1 'model name' /proc/cpuinfo || true; fi
} >"$out/environment.txt"

rm -rf "$target_dir/criterion"
cargo bench --workspace --locked "${extra[@]+"${extra[@]}"}" 2>&1 | tee "$out/cargo-bench.log"
if [ -d "$target_dir/criterion" ]; then
  cp -R "$target_dir/criterion" "$out/criterion"
fi

# CLI benchmark (only if the subcommand exists).
cargo build --release --locked -p kotoscope-cli
cli="$target_dir/release/kotoscope"
if "$cli" benchmark run --help >/dev/null 2>&1; then
  "$cli" benchmark run --json >"$out/cli-benchmark.json"
else
  echo "kotoscope benchmark run is not available yet; skipping CLI benchmark"
fi

echo "results: $out"
if [ -n "$previous" ] && [ -d "$previous/criterion" ] && [ -d "$out/criterion" ]; then
  uv run --locked --project python python -m kotoscope_tools.bench_compare \
    --baseline "$previous/criterion" --current "$out/criterion" --threshold-pct "$threshold"
else
  echo "no previous local criterion results to compare with"
fi
