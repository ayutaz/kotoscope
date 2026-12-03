#!/usr/bin/env bash
# Validate dictionary TSV files (crates/*/data/**/*.tsv).
#
# Checks column counts and that readings contain only hiragana and "ー".
# Implementation: python/src/kotoscope_tools/validate_dictionaries.py (stdlib only).
#
# Usage: scripts/validate-dictionaries.sh [PATH ...]
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

exec uv run --locked --project python python -m kotoscope_tools.validate_dictionaries \
  --root "$root" "$@"
