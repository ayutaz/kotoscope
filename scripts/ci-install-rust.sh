#!/usr/bin/env bash
# Install the Rust toolchain pinned in rust-toolchain.toml on a CI runner.
#
# Most GitHub-hosted images ship rustup, but some ARM images may not. This
# script installs rustup when it is missing (without a default toolchain) and
# then installs the toolchain + components declared in rust-toolchain.toml.
#
# Usage: scripts/ci-install-rust.sh [extra-target ...]
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

if ! command -v rustup >/dev/null 2>&1; then
  echo "rustup not found; installing rustup"
  case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN* | Windows_NT)
      case "$(uname -m)" in
        aarch64 | arm64) host=aarch64-pc-windows-msvc ;;
        *) host=x86_64-pc-windows-msvc ;;
      esac
      tmp="${RUNNER_TEMP:-${TMPDIR:-/tmp}}"
      curl --proto '=https' --tlsv1.2 -sSfL -o "$tmp/rustup-init.exe" \
        "https://static.rust-lang.org/rustup/dist/${host}/rustup-init.exe"
      "$tmp/rustup-init.exe" -y --default-toolchain none --profile minimal
      cargo_bin="$USERPROFILE\\.cargo\\bin"
      ;;
    *)
      curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs |
        sh -s -- -y --default-toolchain none --profile minimal
      cargo_bin="$HOME/.cargo/bin"
      ;;
  esac
  if [ -n "${GITHUB_PATH:-}" ]; then
    echo "$cargo_bin" >>"$GITHUB_PATH"
  fi
  export PATH="$HOME/.cargo/bin:$PATH"
fi

# rustup >= 1.28 installs the toolchain from rust-toolchain.toml with no args;
# `rustup show` triggers the same for older versions.
rustup toolchain install || rustup show active-toolchain || rustup show

for target in "$@"; do
  rustup target add "$target"
done

rustc --version
cargo --version
