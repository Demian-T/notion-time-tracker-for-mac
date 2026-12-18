#!/usr/bin/env bash
# Notarization stub — same path for Tauri and GPUI once Apple team secrets exist.
#
# Required env (fail closed if missing):
#   APPLE_SIGNING_IDENTITY   e.g. "Developer ID Application: …"
#   APPLE_API_KEY            path to AuthKey_*.p8  (or APPLE_ID + APPLE_APP_PASSWORD)
#   APPLE_API_KEY_ID
#   APPLE_API_ISSUER
#
# Usage:
#   APPLE_SIGNING_IDENTITY=… ./scripts/macos/notarize.sh dist/macos/Notion\ Time\ Tracker\ GPUI.dmg
#
# Until secrets are configured this script prints the pipeline and exits 2.
# See scripts/macos/NOTARIZATION.md for the GitHub Actions secret names.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
TARGET="${1:-}"

cat <<'EOF'
Notion Time Tracker — notarization path (shared Tauri / GPUI)

Docs: scripts/macos/NOTARIZATION.md

1. Sign .app with Developer ID + hardened runtime:
     codesign --force --deep --options runtime \
       --entitlements scripts/macos/entitlements.plist \
       --sign "$APPLE_SIGNING_IDENTITY" "Notion Time Tracker.app"
2. Build branded DMG (scripts/macos/make-dmg.sh), then sign the DMG.
3. Submit:
     xcrun notarytool submit "$DMG" --key "$APPLE_API_KEY" \
       --key-id "$APPLE_API_KEY_ID" --issuer "$APPLE_API_ISSUER" --wait
4. Staple: xcrun stapler staple "$DMG"  (and optionally the .app)
5. Verify: spctl --assess --type open --verbose "$DMG"

Ad-hoc (`codesign -`) remains the default for spike / dual-run / PR artifacts.
GitHub secrets (unset = skip notarize job): APPLE_CERTIFICATE_BASE64,
APPLE_CERTIFICATE_PASSWORD, APPLE_SIGNING_IDENTITY, APPLE_API_KEY,
APPLE_API_KEY_ID, APPLE_API_ISSUER.
EOF

if [[ -z "${APPLE_SIGNING_IDENTITY:-}" ]]; then
  echo >&2
  echo "notarize.sh: APPLE_SIGNING_IDENTITY unset — keeping ad-hoc path." >&2
  exit 2
fi

if [[ -z "$TARGET" || ! -e "$TARGET" ]]; then
  echo "usage: $0 <path-to-.app-or-.dmg>" >&2
  exit 1
fi

ENTITLEMENTS="${ROOT}/scripts/macos/entitlements.plist"

if [[ "$TARGET" == *.app || "$TARGET" == *.app/ ]]; then
  codesign --force --deep --options runtime \
    --entitlements "$ENTITLEMENTS" \
    --sign "$APPLE_SIGNING_IDENTITY" \
    "$TARGET"
  codesign --verify --deep --verbose=2 "$TARGET"
  echo "signed .app; build a DMG then re-run this script on the DMG to submit."
  exit 0
fi

if [[ -z "${APPLE_API_KEY:-}" || -z "${APPLE_API_KEY_ID:-}" || -z "${APPLE_API_ISSUER:-}" ]]; then
  echo "notarize.sh: need APPLE_API_KEY + APPLE_API_KEY_ID + APPLE_API_ISSUER for notarytool" >&2
  exit 2
fi

codesign --force --sign "$APPLE_SIGNING_IDENTITY" "$TARGET" || true
xcrun notarytool submit "$TARGET" \
  --key "$APPLE_API_KEY" \
  --key-id "$APPLE_API_KEY_ID" \
  --issuer "$APPLE_API_ISSUER" \
  --wait
xcrun stapler staple "$TARGET"
echo "notarized + stapled: $TARGET"
