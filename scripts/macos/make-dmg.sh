#!/usr/bin/env bash
# Branded DMG for Notion Time Tracker (GPUI or Tauri .app).
#
# Stages:
#   - Notion Time Tracker.app
#   - Applications → /Applications symlink
#   - bilingual install card (Lisez-moi.txt)
#   - background.png + Finder window bounds / icon positions
#   - optional volume icon (.VolumeIcon.icns)
#
# Note: `hdiutil create -srcfolder` skips dotfiles, so branding assets are
# copied onto a mounted RW image instead of relying on -srcfolder alone.
#
# Usage:
#   ./scripts/macos/make-dmg.sh [path/to/Notion Time Tracker.app]
#
# Env:
#   OUT_DIR=dist/macos
#   DMG_NAME="Notion Time Tracker GPUI.dmg"
#   VOLNAME="Notion Time Tracker"
#   SKIP_BRANDING=1   skip AppleScript layout / volume icon (flat UDZO only)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

OUT_DIR="${OUT_DIR:-dist/macos}"
APP_NAME="Notion Time Tracker"
APP_PATH="${1:-${OUT_DIR}/${APP_NAME}.app}"
DMG_NAME="${DMG_NAME:-Notion Time Tracker GPUI.dmg}"
DMG_PATH="${OUT_DIR}/${DMG_NAME}"
STAGE="${OUT_DIR}/dmg-root"
VOLNAME="${VOLNAME:-Notion Time Tracker}"
ASSETS="${ROOT}/scripts/macos/dmg-assets"
RW_DMG="${OUT_DIR}/.dmg-rw-tmp.dmg"
MOUNT_DIR=""

cleanup() {
  if [[ -n "${MOUNT_DIR}" && -d "${MOUNT_DIR}" ]]; then
    hdiutil detach "${MOUNT_DIR}" -quiet -force 2>/dev/null || true
  fi
  rm -f "${RW_DMG}"
}
trap cleanup EXIT

test -d "$APP_PATH" || {
  echo "missing .app: $APP_PATH (run scripts/macos/bundle-app.sh first)" >&2
  exit 1
}

echo "==> staging visible DMG root"
rm -rf "$STAGE"
mkdir -p "$STAGE"
ditto "$APP_PATH" "${STAGE}/${APP_NAME}.app"
ln -sf /Applications "${STAGE}/Applications"
cp "${ROOT}/scripts/macos/Lisez-moi.txt" "${STAGE}/Lisez-moi.txt"

mkdir -p "$OUT_DIR"
rm -f "$DMG_PATH" "$RW_DMG"

if [[ "${SKIP_BRANDING:-0}" == "1" ]]; then
  echo "==> hdiutil create (unbranded) ${DMG_PATH}"
  hdiutil create \
    -volname "$VOLNAME" \
    -srcfolder "$STAGE" \
    -ov \
    -format UDZO \
    "$DMG_PATH"
  echo "==> ready: ${DMG_PATH}"
  echo "$DMG_PATH"
  exit 0
fi

# Estimate RW size from staged content + headroom for branding / Finder metadata.
STAGE_KB="$(du -sk "$STAGE" | awk '{print $1}')"
SIZE_MB="$(( (STAGE_KB / 1024) + 50 ))"
if (( SIZE_MB < 80 )); then
  SIZE_MB=80
fi

echo "==> creating blank RW DMG (${SIZE_MB}MB) for branded layout"
# Blank images cannot use -format UDRW without -srcfolder; default UDIF is RW.
hdiutil create \
  -ov \
  -volname "$VOLNAME" \
  -size "${SIZE_MB}m" \
  -fs HFS+ \
  -fsargs "-c c=64,a=16,e=16" \
  "$RW_DMG"

MOUNT_OUT="$(hdiutil attach -readwrite -noverify -noautoopen "$RW_DMG")"
# Paths contain spaces ("/Volumes/Notion Time Tracker"); do not use awk $NF.
MOUNT_DIR="$(echo "$MOUNT_OUT" | sed -n 's#.*\(/Volumes/.*\)#\1#p' | head -1)"
test -n "$MOUNT_DIR" && [[ -d "$MOUNT_DIR" ]] || {
  echo "failed to mount RW DMG" >&2
  echo "$MOUNT_OUT" >&2
  exit 1
}

echo "==> copying app + Applications + Lisez-moi onto volume"
# ditto/cp onto the volume so we can also place dotfiles (hdiutil -srcfolder skips them).
ditto "${STAGE}/${APP_NAME}.app" "${MOUNT_DIR}/${APP_NAME}.app"
ln -sf /Applications "${MOUNT_DIR}/Applications"
cp "${STAGE}/Lisez-moi.txt" "${MOUNT_DIR}/Lisez-moi.txt"

mkdir -p "${MOUNT_DIR}/.background"
if [[ -f "${ASSETS}/background.png" ]]; then
  cp "${ASSETS}/background.png" "${MOUNT_DIR}/.background/background.png"
else
  echo "warning: missing ${ASSETS}/background.png" >&2
fi

if [[ -f "${MOUNT_DIR}/.background/background.png" ]]; then
  echo "==> applying Finder window layout"
  # Finder needs a moment after attach before AppleScript can configure the window.
  sleep 1
  set +e
  osascript <<EOF
tell application "Finder"
  tell disk "${VOLNAME}"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {200, 120, 860, 540}
    set viewOptions to the icon view options of container window
    set arrangement of viewOptions to not arranged
    set icon size of viewOptions to 96
    set background picture of viewOptions to file ".background:background.png"
    set position of item "${APP_NAME}.app" of container window to {140, 180}
    set position of item "Applications" of container window to {500, 180}
    try
      set position of item "Lisez-moi.txt" of container window to {320, 320}
    end try
    update without registering applications
    delay 1
    close
  end tell
end tell
EOF
  ASCRIPT_STATUS=$?
  set -e
  if [[ "$ASCRIPT_STATUS" -ne 0 ]]; then
    echo "warning: Finder layout AppleScript failed (DMG still usable)" >&2
  fi
  if command -v SetFile >/dev/null 2>&1; then
    SetFile -a V "${MOUNT_DIR}/.background" 2>/dev/null || true
  fi
else
  echo "warning: no background on volume — skipping Finder branding" >&2
fi

# Volume icon after Finder layout — some macOS versions drop a pre-layout .VolumeIcon.icns.
if [[ -f "${ASSETS}/VolumeIcon.icns" ]]; then
  ditto "${ASSETS}/VolumeIcon.icns" "${MOUNT_DIR}/.VolumeIcon.icns"
  if command -v SetFile >/dev/null 2>&1; then
    SetFile -a C "$MOUNT_DIR" 2>/dev/null || true
    SetFile -a V "${MOUNT_DIR}/.VolumeIcon.icns" 2>/dev/null || true
  else
    xattr -wx com.apple.FinderInfo "0000000000000000040000000000000000000000000000000000000000000000" "$MOUNT_DIR" 2>/dev/null || true
  fi
  if [[ ! -f "${MOUNT_DIR}/.VolumeIcon.icns" ]]; then
    echo "warning: volume icon missing after copy" >&2
  fi
fi

sync || true
# Close any Finder window still holding the volume, then detach with retries.
osascript -e "tell application \"Finder\" to try
  close (every window whose name is \"${VOLNAME}\")
end try" >/dev/null 2>&1 || true
sleep 1
DETACH_OK=0
for _ in 1 2 3 4 5; do
  if hdiutil detach "$MOUNT_DIR" -quiet 2>/dev/null; then
    DETACH_OK=1
    break
  fi
  sleep 1
  hdiutil detach "$MOUNT_DIR" -force -quiet 2>/dev/null && DETACH_OK=1 && break
  sleep 1
done
if [[ "$DETACH_OK" -ne 1 ]]; then
  echo "failed to detach ${MOUNT_DIR}" >&2
  exit 1
fi
MOUNT_DIR=""

echo "==> converting to compressed UDZO ${DMG_PATH}"
hdiutil convert "$RW_DMG" -format UDZO -imagekey zlib-level=9 -o "$DMG_PATH"
rm -f "$RW_DMG"

echo "==> ready: ${DMG_PATH}"
echo "$DMG_PATH"
