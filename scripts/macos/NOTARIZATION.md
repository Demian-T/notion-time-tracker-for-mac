# Notarization path (stub — no Apple cert required yet)

**Status:** Ad-hoc (`codesign -`) + install card for Alex. Developer ID + notarization
lands when Demian has an Apple Developer team. Do **not** commit certificates or API keys.

## Pipeline (when secrets exist)

1. **Hardened runtime + entitlements** — `scripts/macos/entitlements.plist`  
   (`network.client`, JIT/unsigned-exec memory for GPUI/Metal as needed).
2. **Sign `.app`** with `Developer ID Application: …` (deep sign).  
   `CODESIGN_IDENTITY=… ./scripts/macos/bundle-app.sh` or `./scripts/macos/notarize.sh path/to.app`.
3. **Build branded DMG** — `./scripts/macos/make-dmg.sh`.
4. **Sign the DMG**, then submit:  
   `xcrun notarytool submit "$DMG" --key … --key-id … --issuer … --wait`
5. **Staple** — `xcrun stapler staple "$DMG"` (and optionally the `.app`).
6. **Verify** — `spctl --assess --type open --verbose "$DMG"` on a clean Mac user.

`scripts/macos/notarize.sh` implements steps 2 / 4–5 and **exits 2** when secrets are missing (fail-closed).

## GitHub Actions secrets (names only — stub)

Create these in the repo settings when the team is ready. Until then, leave them unset.

| Secret | Purpose |
| --- | --- |
| `APPLE_CERTIFICATE_BASE64` | Base64-encoded `.p12` Developer ID Application cert |
| `APPLE_CERTIFICATE_PASSWORD` | Password for the `.p12` |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: Notion Consulting (TEAMID)` |
| `APPLE_API_KEY` | Contents of App Store Connect AuthKey_*.p8 (or path after write) |
| `APPLE_API_KEY_ID` | Key ID |
| `APPLE_API_ISSUER` | Issuer UUID |

**CI shape:** Do **not** put `if: secrets.*` on a job inside `.github/workflows/ci.yml`.
Actions rejects that expression (`Unrecognized named-value: 'secrets'`) and aborts the
whole push/PR run with **zero jobs** (seen on PR #16). Notarization lives in the manual
workflow [`.github/workflows/notarize.yml`](../../.github/workflows/notarize.yml)
(`workflow_dispatch` only). Ad-hoc DMGs stay the default `ci` artifacts.

Optional local / CI env aliases used by `notarize.sh`:

- `APPLE_SIGNING_IDENTITY`
- `APPLE_API_KEY` (path to `.p8` file)
- `APPLE_API_KEY_ID`
- `APPLE_API_ISSUER`

## Local dry-run (no cert)

```bash
./scripts/macos/notarize.sh
# → prints pipeline, exits 2
```

## Apple reference

[Notarizing macOS software before distribution](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)
