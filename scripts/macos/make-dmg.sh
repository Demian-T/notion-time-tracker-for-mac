#!/usr/bin/env bash
# Stage a DMG for the GPUI .app (Applications symlink + Lisez-moi).
#
# Reusable by the install/onboarding track: branded background / .DS_Store can
# drop into STAGE later (create-dmg / appdmg) without changing the .app front-end.
#
# Usage:
#   ./scripts/macos/make-dmg.sh [path/to/Notion Time Tracker.app]
#
# Env:
#   OUT_DIR=dist/macos
#   DMG_NAME="Notion Time Tracker GPUI.dmg"
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

OUT_DIR="${OUT_DIR:-dist/macos}"
APP_NAME="Notion Time Tracker"
APP_PATH="${1:-${OUT_DIR}/${APP_NAME}.app}"
DMG_NAME="${DMG_NAME:-Notion Time Tracker GPUI.dmg}"
DMG_PATH="${OUT_DIR}/${DMG_NAME}"
STAGE="${OUT_DIR}/dmg-root"
VOLNAME="Notion Time Tracker"

test -d "$APP_PATH" || {
  echo "missing .app: $APP_PATH (run scripts/macos/bundle-app.sh first)" >&2
  exit 1
}

echo "==> staging DMG root"
rm -rf "$STAGE"
mkdir -p "$STAGE"
ditto "$APP_PATH" "${STAGE}/${APP_NAME}.app"
ln -s /Applications "${STAGE}/Applications"
cp "${ROOT}/scripts/macos/Lisez-moi.txt" "${STAGE}/Lisez-moi.txt"

# Optional branded assets (install-onboarding). Present → copied; absent → OK.
if [[ -d "${ROOT}/scripts/macos/dmg-assets" ]]; then
  mkdir -p "${STAGE}/.background"
  if [[ -f "${ROOT}/scripts/macos/dmg-assets/background.png" ]]; then
    cp "${ROOT}/scripts/macos/dmg-assets/background.png" "${STAGE}/.background/background.png"
  fi
  if [[ -f "${ROOT}/scripts/macos/dmg-assets/DS_Store" ]]; then
    cp "${ROOT}/scripts/macos/dmg-assets/DS_Store" "${STAGE}/.DS_Store"
  fi
fi

echo "==> hdiutil create ${DMG_PATH}"
rm -f "$DMG_PATH"
hdiutil create \
  -volname "$VOLNAME" \
  -srcfolder "$STAGE" \
  -ov \
  -format UDZO \
  "$DMG_PATH"

echo "==> ready: ${DMG_PATH}"
echo "$DMG_PATH"
