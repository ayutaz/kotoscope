#!/usr/bin/env bash
# Builds the KotoScope engine C ABI (crates/kotoscope-ffi) as a universal static library for the
# macOS IME: libkotoscope_ffi.a with the symbols of Sources/CKotoScope/include/kotoscope.h.
#
# Usage: platforms/macos/scripts/build-ffi.sh
#   then: KOTOSCOPE_FFI_LIB=<printed path> swift test          (in platforms/macos)
#         KOTOSCOPE_FFI_LIB=<printed path> scripts/build-app.sh
#
# Environment:
#   ARCHS                     "arm64 x86_64" (default, universal) | "arm64" | "x86_64"
#   OUT                       output library (default: platforms/macos/build/ffi/libkotoscope_ffi.a)
#   CARGO_TARGET_DIR          cargo's target directory (default: <repo>/target)
#   MACOSX_DEPLOYMENT_TARGET  minimum macOS (default: 13.0, same as Package.swift)
#
# Missing rustup targets are reported, never installed automatically.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO="$(cd "$ROOT/../.." && pwd)"
ARCHS="${ARCHS:-arm64 x86_64}"
OUT="${OUT:-$ROOT/build/ffi/libkotoscope_ffi.a}"
TARGET_DIR="${CARGO_TARGET_DIR:-$REPO/target}"
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-13.0}"
SYMBOLS=(ks_engine_new ks_engine_free ks_engine_call ks_string_free ks_version)

die() { echo "build-ffi: $*" >&2; exit 1; }

[[ "$(uname -s)" == Darwin ]] || die "macOS only"
case "$TARGET_DIR" in /*) ;; *) TARGET_DIR="$REPO/$TARGET_DIR" ;; esac

triples=()
for a in $ARCHS; do
  case "$a" in
    arm64 | aarch64) triples+=(aarch64-apple-darwin) ;;
    x86_64) triples+=(x86_64-apple-darwin) ;;
    *) die "unknown arch $a (use arm64 and/or x86_64)" ;;
  esac
done
(( ${#triples[@]} > 0 )) || die "ARCHS is empty"

if command -v rustup >/dev/null; then
  installed="$(cd "$REPO" && rustup target list --installed)"
  missing=()
  for t in "${triples[@]}"; do
    grep -qx "$t" <<< "$installed" || missing+=("$t")
  done
  if (( ${#missing[@]} > 0 )); then
    die "rust target(s) not installed: ${missing[*]}
  install with: (cd \"$REPO\" && rustup target add ${missing[*]})
  or build fewer architectures, e.g. ARCHS=arm64"
  fi
fi

libs=()
for t in "${triples[@]}"; do
  echo "build-ffi: cargo build --release -p kotoscope-ffi --target $t (MACOSX_DEPLOYMENT_TARGET=$MACOSX_DEPLOYMENT_TARGET)"
  (cd "$REPO" && CARGO_TARGET_DIR="$TARGET_DIR" cargo build --release -p kotoscope-ffi --target "$t")
  lib="$TARGET_DIR/$t/release/libkotoscope_ffi.a"
  [[ -f "$lib" ]] || die "missing $lib"
  libs+=("$lib")
done

mkdir -p "$(dirname "$OUT")"
rm -f "$OUT"
if (( ${#libs[@]} == 1 )); then
  cp "${libs[0]}" "$OUT"
else
  lipo -create "${libs[@]}" -output "$OUT"
fi

lipo -info "$OUT"
# The objects also carry Rust's LLVM bitcode section, which Xcode's nm cannot parse; use the
# llvm-nm of the pinned toolchain (component llvm-tools-preview, see rust-toolchain.toml).
host="$(cd "$REPO" && rustc -vV | sed -n 's/^host: //p')"
NM="$(cd "$REPO" && rustc --print sysroot)/lib/rustlib/$host/bin/llvm-nm"
[[ -x "$NM" ]] || die "llvm-nm not found at $NM (rustup component add llvm-tools-preview)"
exported="$("$NM" -gU --defined-only "$OUT" 2>/dev/null)" || die "llvm-nm failed on $OUT"
for s in "${SYMBOLS[@]}"; do
  grep -Eq " T _${s}\$" <<< "$exported" || die "symbol $s is not exported by $OUT"
done
echo "build-ffi: exports ${SYMBOLS[*]}"
echo "build-ffi: $OUT"
