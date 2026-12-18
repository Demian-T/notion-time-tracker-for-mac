# macOS packaging (shared Tauri / GPUI)

Scripts for assembling, DMG-wrapping, and (later) notarizing Notion Time Tracker.
GPUI uses these now; the install/onboarding track can reuse the same DMG staging
and notary entry points once branded assets land under `dmg-assets/`.

| Script | Role |
| --- | --- |
| `bundle-app.sh` | Build `tracker-app` (gpui) → `Notion Time Tracker.app`, ad-hoc sign |
| `make-dmg.sh` | Stage app + Applications symlink + Lisez-moi → UDZO DMG |
| `notarize.sh` | Stub / fail-closed Developer ID + `notarytool` path |
| `Info.plist` | `LSUIElement`, min macOS 13, bundle id = Tauri |
| `entitlements.plist` | Hardened-runtime entitlements for notary |
| `Lisez-moi.txt` | French Gatekeeper / menu-bar install card |

## Arm64-first vs universal

Default CI and local builds are **arm64-first** (host / `aarch64-apple-darwin`).
That matches macos-15 GitHub runners and Demian’s Mac. For a universal binary:

```bash
UNIVERSAL=1 ./scripts/macos/bundle-app.sh
./scripts/macos/make-dmg.sh
```

Requires the `x86_64-apple-darwin` Rust target (`rustup target add x86_64-apple-darwin`).

## Dual-run contracts

- Bundle id: `com.github.demiant.notiontimetracker`
- Executable name inside `.app`: `tracker-app` (one-process fence / `pgrep -x`)
- Keychain + `state.json` path unchanged vs Tauri
- Do **not** delete `src-tauri/` / `ui/` here — cutover is a separate todo

## Quick path

```bash
./scripts/macos/bundle-app.sh
./scripts/macos/make-dmg.sh
# optional when Apple team secrets exist:
# APPLE_SIGNING_IDENTITY='Developer ID Application: …' ./scripts/macos/notarize.sh dist/macos/Notion\ Time\ Tracker\ GPUI.dmg
```
