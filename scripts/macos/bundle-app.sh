#!/usr/bin/env bash
# Assemble crates/tracker-app into Notion Time Tracker.app (GPUI shell).
#
# Default: arm64-first release build (matches macos-15 CI runners).
# Universal (arm64 + x86_64): UNIVERSAL=1 ./scripts/macos/bundle-app.sh
#
# Binary stays named `tracker-app` so the dual-run pgrep fence keeps working.
# Bundle id matches Tauri: com.github.demiant.notiontimetracker
#
# Env:
#   UNIVERSAL=1          lipo aarch64 + x86_64 into one binary
#   SKIP_BUILD=1         reuse existing target/.../release/tracker-app
#   OUT_DIR=dist/macos   where the .app is written
#   RUST_TOOLCHAIN=beta  cargo +$RUST_TOOLCHAIN (gpui 0.3 needs beta+)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

OUT_DIR="${OUT_DIR:-dist/macos}"
APP_NAME="Notion Time Tracker"
APP_PATH="${OUT_DIR}/${APP_NAME}.app"
BIN_NAME="tracker-app"
RUST_TOOLCHAIN="${RUST_TOOLCHAIN:-beta}"
MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-13.0}"
export MACOSX_DEPLOYMENT_TARGET

mkdir -p "$OUT_DIR"

build_one() {
  local triple="$1"
  echo "==> cargo +${RUST_TOOLCHAIN} build -p tracker-app --release --features gpui --target ${triple}"
  cargo "+${RUST_TOOLCHAIN}" build -p tracker-app --bin tracker-app --release --features gpui --target "${triple}"
}

if [[ "${SKIP_BUILD:-0}" != "1" ]]; then
  if [[ "${UNIVERSAL:-0}" == "1" ]]; then
    build_one aarch64-apple-darwin
    build_one x86_64-apple-darwin
    mkdir -p "target/universal-apple-darwin/release"
    lipo -create \
      -output "target/universal-apple-darwin/release/${BIN_NAME}" \
      "target/aarch64-apple-darwin/release/${BIN_NAME}" \
      "target/x86_64-apple-darwin/release/${BIN_NAME}"
    BIN_SRC="target/universal-apple-darwin/release/${BIN_NAME}"
  else
    # Host-only (arm64-first on Apple Silicon). Avoid --target so artifacts land in target/release/.
    echo "==> cargo +${RUST_TOOLCHAIN} build -p tracker-app --release --features gpui"
    cargo "+${RUST_TOOLCHAIN}" build -p tracker-app --bin tracker-app --release --features gpui
    BIN_SRC="target/release/${BIN_NAME}"
  fi
else
  if [[ "${UNIVERSAL:-0}" == "1" ]]; then
    BIN_SRC="target/universal-apple-darwin/release/${BIN_NAME}"
  else
    BIN_SRC="target/release/${BIN_NAME}"
  fi
fi

test -f "$BIN_SRC" || {
  echo "missing binary: $BIN_SRC" >&2
  exit 1
}

echo "==> assembling ${APP_PATH}"
rm -rf "$APP_PATH"
mkdir -p "${APP_PATH}/Contents/MacOS" "${APP_PATH}/Contents/Resources"

cp "$BIN_SRC" "${APP_PATH}/Contents/MacOS/${BIN_NAME}"
chmod +x "${APP_PATH}/Contents/MacOS/${BIN_NAME}"

# Plist template; short version tracks workspace package version when available.
PLIST_SRC="${ROOT}/scripts/macos/Info.plist"
cp "$PLIST_SRC" "${APP_PATH}/Contents/Info.plist"
if command -v python3 >/dev/null 2>&1; then
  VERSION="$(python3 - <<'PY'
import pathlib, re
text = pathlib.Path("Cargo.toml").read_text()
m = re.search(r'(?m)^version\s*=\s*"([^"]+)"', text)
print(m.group(1) if m else "1.0.0")
PY
)"
  /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString ${VERSION}" "${APP_PATH}/Contents/Info.plist" >/dev/null
  /usr/libexec/PlistBuddy -c "Set :CFBundleVersion ${VERSION}" "${APP_PATH}/Contents/Info.plist" >/dev/null
fi

ICNS_SRC="${ROOT}/src-tauri/icons/icon.icns"
if [[ -f "$ICNS_SRC" ]]; then
  cp "$ICNS_SRC" "${APP_PATH}/Contents/Resources/AppIcon.icns"
fi

# Ad-hoc sign is enough for spike / internal dual-run. notarize.sh upgrades later.
IDENTITY="${CODESIGN_IDENTITY:--}"
echo "==> codesign (${IDENTITY})"
if [[ "$IDENTITY" == "-" ]]; then
  codesign --force --deep --sign - "$APP_PATH"
else
  ENTITLEMENTS="${ROOT}/scripts/macos/entitlements.plist"
  codesign --force --deep --options runtime --entitlements "$ENTITLEMENTS" --sign "$IDENTITY" "$APP_PATH"
fi
codesign --verify --deep --verbose=2 "$APP_PATH"

ARCH_NOTE="arm64-first (host)"
if [[ "${UNIVERSAL:-0}" == "1" ]]; then
  ARCH_NOTE="universal (arm64 + x86_64)"
fi
echo "==> ready: ${APP_PATH} [${ARCH_NOTE}]"
echo "$APP_PATH"
