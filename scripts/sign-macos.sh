#!/usr/bin/env bash
# Sign macOS binaries with a Developer ID certificate (used by release.yml).
#
# Required environment (repository secrets in CI):
#   MACOS_CERTIFICATE_P12_BASE64  base64-encoded .p12 (Developer ID Application)
#   MACOS_CERTIFICATE_PASSWORD    password of the .p12
#   MACOS_SIGNING_IDENTITY        e.g. "Developer ID Application: Example (TEAMID)"
#
# Exits 0 without signing when the certificate is not configured, so forks and
# dry runs produce unsigned development artifacts. Prints "signed" or
# "unsigned" as the last line of stdout.
#
# Usage: scripts/sign-macos.sh <binary> [<binary> ...]
set -euo pipefail

if [ $# -eq 0 ]; then
  echo "usage: $0 <binary> [...]" >&2
  exit 2
fi

if [ -z "${MACOS_CERTIFICATE_P12_BASE64:-}" ] || [ -z "${MACOS_SIGNING_IDENTITY:-}" ]; then
  echo "macOS signing certificate not configured; leaving binaries unsigned" >&2
  echo unsigned
  exit 0
fi

tmp="${RUNNER_TEMP:-$(mktemp -d)}"
keychain="$tmp/kotoscope-signing.keychain-db"
p12="$tmp/kotoscope-signing.p12"
keychain_password="$(openssl rand -hex 24)"

cleanup() {
  rm -f "$p12"
  security delete-keychain "$keychain" >/dev/null 2>&1 || true
}
trap cleanup EXIT

printf '%s' "$MACOS_CERTIFICATE_P12_BASE64" | base64 --decode >"$p12"
security create-keychain -p "$keychain_password" "$keychain"
security set-keychain-settings -lut 21600 "$keychain"
security unlock-keychain -p "$keychain_password" "$keychain"
security import "$p12" -P "${MACOS_CERTIFICATE_PASSWORD:-}" -A -t cert -f pkcs12 -k "$keychain"
security set-key-partition-list -S apple-tool:,apple: -s -k "$keychain_password" "$keychain" >/dev/null
# shellcheck disable=SC2046 # word splitting of the existing keychain list is intended
security list-keychains -d user -s "$keychain" $(security list-keychains -d user | tr -d '"')

for bin in "$@"; do
  codesign --force --options runtime --timestamp \
    --keychain "$keychain" --sign "$MACOS_SIGNING_IDENTITY" "$bin" >&2
  codesign --verify --strict --verbose=2 "$bin" >&2
done
echo signed
