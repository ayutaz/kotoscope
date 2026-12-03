#!/usr/bin/env bash
# Build the kotoscope CLI and place it where Tauri's `externalBin` expects it
# (src-tauri/binaries/kotoscope-<target-triple>[.exe]), so that
#   npm run tauri build -- --config src-tauri/tauri.bundle.conf.json
# bundles it next to the app executable. The app looks for the CLI there first, then on PATH.
#
# Usage: apps/desktop/scripts/prepare-sidecar.sh [--debug]
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
desktop="$(cd "$here/.." && pwd)"
repo="$(cd "$desktop/../.." && pwd)"

profile=release
cargo_flags=(--release)
if [ "${1:-}" = "--debug" ]; then
  profile=debug
  cargo_flags=()
fi

triple="$(rustc -vV | sed -n 's/^host: //p')"
if [ -z "$triple" ]; then
  echo "error: cannot determine the host target triple from rustc -vV" >&2
  exit 1
fi

exe=""
case "$triple" in
  *windows*) exe=".exe" ;;
esac

(cd "$repo" && cargo build "${cargo_flags[@]}" --locked -p kotoscope-cli)

target_dir="${CARGO_TARGET_DIR:-$repo/target}"
case "$target_dir" in
  /* | [A-Za-z]:*) ;;
  *) target_dir="$repo/$target_dir" ;;
esac

src="$target_dir/$profile/kotoscope$exe"
dest_dir="$desktop/src-tauri/binaries"
dest="$dest_dir/kotoscope-$triple$exe"
mkdir -p "$dest_dir"
cp "$src" "$dest"
echo "sidecar: $dest"
