#!/usr/bin/env bash
# Builds KotoScope.app (InputMethodKit input method) from the Swift package.
#
# Usage: platforms/macos/scripts/build-app.sh
#
# Environment:
#   BUILDER        swiftpm (default) | xcodebuild
#   CONFIGURATION  release (default) | debug
#   ARCHS          architectures for swiftpm, e.g. "arm64 x86_64" (default: host arch)
#   OUT            output directory (default: platforms/macos/build)
#   VERSION        CFBundleShortVersionString (default: 0.1.0)
#   BUILD_NUMBER   CFBundleVersion (default: 1)
#   SIGN_IDENTITY  "-" ad-hoc (default, runs only on this Mac) | "" skip signing |
#                  "Developer ID Application: ..." (adds hardened runtime + secure timestamp)
#   KOTOSCOPE_FFI_LIB  absolute path of libkotoscope_ffi.a (scripts/build-ffi.sh); when set,
#                  KotoScope candidates are enabled.
#   SCRATCH_PATH   swiftpm build directory (--scratch-path; default: platforms/macos/.build)
#
# This script never installs the app or touches input-source settings.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO="$(cd "$ROOT/../.." && pwd)"
cd "$ROOT"

BUILDER="${BUILDER:-swiftpm}"
CONFIGURATION="${CONFIGURATION:-release}"
ARCHS="${ARCHS:-$(uname -m)}"
OUT="${OUT:-$ROOT/build}"
VERSION="${VERSION:-0.1.0}"
BUILD_NUMBER="${BUILD_NUMBER:-1}"
SIGN_IDENTITY="${SIGN_IDENTITY--}"
SCRATCH_PATH="${SCRATCH_PATH:-}"
PRODUCT=KotoScopeIME
APP="$OUT/KotoScope.app"

die() { echo "build-app: $*" >&2; exit 1; }

if [[ -n "${KOTOSCOPE_FFI_LIB:-}" ]]; then
  [[ -f "$KOTOSCOPE_FFI_LIB" ]] || die "KOTOSCOPE_FFI_LIB=$KOTOSCOPE_FFI_LIB does not exist"
  echo "build-app: linking KotoScope engine $KOTOSCOPE_FFI_LIB"
else
  echo "build-app: KOTOSCOPE_FFI_LIB not set — building without KotoScope candidates (AzooKey only)"
fi

case "$BUILDER" in
  swiftpm)
    arch_args=()
    for a in $ARCHS; do arch_args+=(--arch "$a"); done
    [[ -n "$SCRATCH_PATH" ]] && arch_args+=(--scratch-path "$SCRATCH_PATH")
    swift build -c "$CONFIGURATION" --product "$PRODUCT" "${arch_args[@]}"
    BIN_DIR="$(swift build -c "$CONFIGURATION" --product "$PRODUCT" "${arch_args[@]}" --show-bin-path)"
    ;;
  xcodebuild)
    xc_config="$(tr '[:lower:]' '[:upper:]' <<< "${CONFIGURATION:0:1}")${CONFIGURATION:1}"
    xcodebuild -scheme "$PRODUCT" -configuration "$xc_config" -destination 'generic/platform=macOS' \
      -derivedDataPath "$OUT/DerivedData" build \
      CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY=""
    BIN_DIR="$OUT/DerivedData/Build/Products/$xc_config"
    ;;
  *) die "unknown BUILDER=$BUILDER" ;;
esac

[[ -x "$BIN_DIR/$PRODUCT" ]] || die "executable not found: $BIN_DIR/$PRODUCT"

# AzooKey default dictionary (Apache-2.0), from the SwiftPM resource bundle. The emoji dictionary in
# the same bundle has no license statement upstream and is deliberately not copied.
DICT="$(find "$BIN_DIR" -type d -name Dictionary -path '*KanaKanjiConverterModuleWithDefaultDictionary.bundle*' -print -quit)"
[[ -n "$DICT" && -d "$DICT/louds" ]] || die "AzooKey dictionary not found under $BIN_DIR"

# Package checkouts (SwiftPM: .build/checkouts, xcodebuild: DerivedData/SourcePackages/checkouts).
CHECKOUTS="${SCRATCH_PATH:-$ROOT/.build}/checkouts"
[[ "$BUILDER" == xcodebuild ]] && CHECKOUTS="$OUT/DerivedData/SourcePackages/checkouts"
[[ -d "$CHECKOUTS" ]] || die "package checkouts not found: $CHECKOUTS"
DICT_LICENSE="$CHECKOUTS/AzooKeyKanaKanjiConverter/Sources/KanaKanjiConverterModuleWithDefaultDictionary/azooKey_dictionary_storage/LICENSE"
[[ -f "$DICT_LICENSE" ]] || die "dictionary license not found: $DICT_LICENSE"

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/Licenses"
cp "$BIN_DIR/$PRODUCT" "$APP/Contents/MacOS/$PRODUCT"
sed -e "s/__VERSION__/$VERSION/" -e "s/__BUILD__/$BUILD_NUMBER/" "$ROOT/Resources/Info.plist" > "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist" >/dev/null
printf 'APPL????' > "$APP/Contents/PkgInfo"
ditto "$DICT" "$APP/Contents/Resources/AzooKeyDictionary"
swift "$ROOT/scripts/make-icons.swift" "$APP/Contents/Resources"

cp "$ROOT/THIRD_PARTY_NOTICES.md" "$APP/Contents/Resources/Licenses/"
cp "$REPO/LICENSE-MIT" "$REPO/LICENSE-APACHE" "$APP/Contents/Resources/Licenses/"
cp "$DICT_LICENSE" "$APP/Contents/Resources/Licenses/azooKey_dictionary_storage-LICENSE.txt"
# License of every linked Swift package (MIT notices must ship with the binary).
for pkg in "$CHECKOUTS"/*/; do
  name="$(basename "$pkg")"
  lic="$(find "$pkg" -maxdepth 1 -type f \( -iname 'LICENSE*' -o -iname 'COPYING*' \) -print -quit)"
  [[ -n "$lic" ]] || die "no license file in package $name"
  cp "$lic" "$APP/Contents/Resources/Licenses/$name-LICENSE.txt"
done

# Swift 6.2 back-deployment libraries referenced through @rpath (e.g. libswiftCompatibilitySpan.dylib,
# built into macOS 26 but missing on macOS 13–15) are embedded in Contents/Frameworks.
TOOLCHAIN_LIB="$(cd "$(dirname "$(xcrun --find swift)")/../lib" && pwd)"
EMBEDDED=()
while read -r dep; do
  lib="$(basename "$dep")"
  src="$(find "$TOOLCHAIN_LIB" -path "*/macosx/$lib" -print -quit)"
  [[ -n "$src" ]] || die "back-deployment library $lib not found in $TOOLCHAIN_LIB"
  mkdir -p "$APP/Contents/Frameworks"
  cp "$src" "$APP/Contents/Frameworks/$lib"
  EMBEDDED+=("$APP/Contents/Frameworks/$lib")
done < <(otool -L "$APP/Contents/MacOS/$PRODUCT" | awk '/@rpath\/libswift/ {print $1}' | sort -u)
if (( ${#EMBEDDED[@]} > 0 )); then
  install_name_tool -add_rpath @executable_path/../Frameworks "$APP/Contents/MacOS/$PRODUCT"
  echo "build-app: embedded ${EMBEDDED[*]##*/}"
fi

if [[ -z "$SIGN_IDENTITY" ]]; then
  echo "build-app: signing skipped (SIGN_IDENTITY empty)"
elif [[ "$SIGN_IDENTITY" == "-" ]]; then
  for f in ${EMBEDDED[@]+"${EMBEDDED[@]}"}; do codesign --force --sign - "$f"; done
  codesign --force --sign - "$APP"
  echo "build-app: ad-hoc signed (development build, runs only on this Mac)"
else
  for f in ${EMBEDDED[@]+"${EMBEDDED[@]}"}; do
    codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$f"
  done
  codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$APP"
  echo "build-app: signed with $SIGN_IDENTITY (notarize before distributing; see README)"
fi

"$APP/Contents/MacOS/$PRODUCT" --self-test
echo "build-app: $APP"
