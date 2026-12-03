#!/usr/bin/env bash
# Detect which optional components exist in the repository.
#
# CI jobs for components that do not exist yet (fuzz/, platforms/, integrations/,
# apps/) are skipped based on these outputs. `hashFiles()` cannot be used in a
# job-level `if:`, so a small "detect" job runs this script first.
#
# Usage: scripts/ci-detect.sh            # prints key=value lines
#        GITHUB_OUTPUT=out scripts/ci-detect.sh   # also appends to $GITHUB_OUTPUT
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

exists() {
  if [ -e "$1" ]; then echo true; else echo false; fi
}

any_file() {
  # any_file <dir> <find-args...>: true if find matches at least one file.
  local dir="$1"
  shift
  if [ -d "$dir" ] && [ -n "$(find "$dir" "$@" -print -quit 2>/dev/null)" ]; then
    echo true
  else
    echo false
  fi
}

outputs=(
  "fuzz=$(exists fuzz/Cargo.toml)"
  "macos=$(exists platforms/macos/Package.swift)"
  "macos_installer=$(exists platforms/macos/scripts/package.sh)"
  "windows=$(exists platforms/windows/Cargo.toml)"
  "windows_installer=$(exists platforms/windows/scripts/package.ps1)"
  "vscode=$(exists integrations/vscode/package.json)"
  "shell=$(any_file integrations/shell -type f -name '*.sh')"
  "desktop=$(exists apps/desktop)"
  "python=$(exists python/pyproject.toml)"
  "dictionaries=$(any_file crates -path '*/data/*' -name '*.tsv')"
  "oss_eval=$(exists benchmarks/oss-repos.txt)"
)

for line in "${outputs[@]}"; do
  echo "$line"
  if [ -n "${GITHUB_OUTPUT:-}" ]; then
    echo "$line" >>"$GITHUB_OUTPUT"
  fi
done

# CodeQL language matrix (JSON) for languages whose sources exist.
langs='"actions","rust"'
[ "$(exists python/pyproject.toml)" = true ] && langs="$langs,\"python\""
[ "$(exists integrations/vscode/package.json)" = true ] && langs="$langs,\"javascript-typescript\""
echo "codeql_languages=[$langs]"
if [ -n "${GITHUB_OUTPUT:-}" ]; then
  echo "codeql_languages=[$langs]" >>"$GITHUB_OUTPUT"
fi
