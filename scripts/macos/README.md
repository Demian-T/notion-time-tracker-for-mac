# macOS packaging (shared Tauri / GPUI)

Scripts for assembling, branding, DMG-wrapping, and (later) notarizing Notion Time Tracker.
GPUI uses these now; Tauri CI also calls `make-dmg.sh` so both shells share the same install surface.

| Script / asset | Role |
| --- | --- |
| `bundle-app.sh` | Build `tracker-app` (gpui) → `Notion Time Tracker.app`, ad-hoc sign |
| `make-dmg.sh` | Branded DMG: Applications symlink, FR/EN card, background, window bounds, volume icon |
| `notarize.sh` | Stub / fail-closed Developer ID + `notarytool` path |
| `Info.plist` | `LSUIElement`, min macOS 13, bundle id = Tauri |
| `entitlements.plist` | Hardened-runtime entitlements for notary |
| `Lisez-moi.txt` | French + English Gatekeeper / menu-bar install card (shipped in the DMG) |
| `dmg-assets/` | `background.png`, `VolumeIcon.icns` |
| `NOTARIZATION.md` | Secrets checklist + pipeline until Apple team exists |

## Arm64-first vs universal

Default CI and local GPUI builds are **arm64-first** (host / `aarch64-apple-darwin`).
That matches macos-15 GitHub runners and Demian’s Mac. For a universal binary:

```bash
UNIVERSAL=1 ./scripts/macos/bundle-app.sh
./scripts/macos/make-dmg.sh
```

Requires the `x86_64-apple-darwin` Rust target (`rustup target add x86_64-apple-darwin`).
Tauri CI still builds `universal-apple-darwin` via `npm run tauri`.

## Dual-run contracts

- Bundle id: `com.github.demiant.notiontimetracker`
- Executable name inside GPUI `.app`: `tracker-app` (one-process fence / `pgrep -x`)
- Keychain + `state.json` path unchanged vs Tauri
- Do **not** delete `src-tauri/` / `ui/` here — cutover is a separate todo

## Quick path (GPUI, ad-hoc — Alex share)

```bash
./scripts/macos/bundle-app.sh
./scripts/macos/make-dmg.sh
# optional when Apple team secrets exist:
# APPLE_SIGNING_IDENTITY='Developer ID Application: …' ./scripts/macos/notarize.sh dist/macos/Notion\ Time\ Tracker\ GPUI.dmg
```

Headless / no Finder branding: `SKIP_BRANDING=1 ./scripts/macos/make-dmg.sh`.

## Notarization secrets (stub until Apple team)

Documented in [`NOTARIZATION.md`](./NOTARIZATION.md). Manual workflow:
[`.github/workflows/notarize.yml`](../../.github/workflows/notarize.yml) (`workflow_dispatch`).
Do not gate jobs in `ci.yml` with `if: secrets.*` — that invalidates the whole workflow.
Ad-hoc DMGs remain the default `ci` artifact.
