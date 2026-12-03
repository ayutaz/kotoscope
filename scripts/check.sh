#!/usr/bin/env bash
# Run the CI checks locally (roughly what .github/workflows/ci.yml runs on one OS).
#
# Usage: scripts/check.sh [--rust-only | --python-only] [--no-release] [--keep-going]
#
#   --rust-only    run only the Rust checks
#   --python-only  run only the Python / dictionary / docs checks
#   --no-release   skip the release build + CLI smoke test (faster)
#   --keep-going   run every step and report all failures at the end
#
# Environment:
#   CARGO_TARGET_DIR  respected as usual (use a separate dir when building in parallel)
set -uo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root" || exit 1

run_rust=1
run_python=1
run_release=1
keep_going=0
for arg in "$@"; do
  case "$arg" in
    --rust-only) run_python=0 ;;
    --python-only) run_rust=0 ;;
    --no-release) run_release=0 ;;
    --keep-going) keep_going=1 ;;
    -h | --help)
      sed -n '2,13p' "$0"
      exit 0
      ;;
    *)
      echo "unknown option: $arg" >&2
      exit 2
      ;;
  esac
done

failed=()

step() {
  local name="$1"
  shift
  printf '\n==> %s\n' "$name"
  if ! "$@"; then
    failed+=("$name")
    if [ "$keep_going" -eq 0 ]; then
      printf '\nFAILED: %s\n' "$name" >&2
      exit 1
    fi
  fi
}

in_python() { (cd python && "$@"); }

smoke_cli() {
  local target_dir="${CARGO_TARGET_DIR:-target}"
  local bin="$target_dir/release/kotoscope"
  [ -x "$bin.exe" ] && bin="$bin.exe"
  "$bin" --version | grep -E '^kotoscope [0-9]' && "$bin" --help >/dev/null
}

if [ "$run_rust" -eq 1 ]; then
  step "cargo fmt --check" cargo fmt --all -- --check
  step "cargo clippy" cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
  step "cargo test (all targets)" cargo test --workspace --all-targets --all-features --locked
  step "cargo test (doc)" cargo test --workspace --doc --all-features --locked
  step "cargo doc" env RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked
  if [ "$run_release" -eq 1 ]; then
    step "cargo build --release (cli)" cargo build --release --locked -p kotoscope-cli
    step "CLI smoke test" smoke_cli
  fi
fi

if [ "$run_python" -eq 1 ]; then
  step "uv sync" in_python uv sync --locked
  step "ruff check" in_python uv run --locked ruff check .
  step "ruff format --check" in_python uv run --locked ruff format --check .
  step "mypy" in_python uv run --locked mypy
  step "pytest" in_python uv run --locked pytest
  step "dictionary validation" scripts/validate-dictionaries.sh
  step "markdown links" scripts/check-links.sh
  if command -v shellcheck >/dev/null 2>&1; then
    step "shellcheck scripts" shellcheck scripts/*.sh
  else
    echo "shellcheck not installed; skipping"
  fi
fi

if [ "${#failed[@]}" -gt 0 ]; then
  printf '\nFailed steps:\n' >&2
  printf '  - %s\n' "${failed[@]}" >&2
  exit 1
fi
printf '\nAll checks passed.\n'
