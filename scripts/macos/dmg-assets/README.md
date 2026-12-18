# DMG branding assets

Used by `scripts/macos/make-dmg.sh`:

| File | Role |
| --- | --- |
| `background.png` | Finder window backdrop (660×420); icon slots left=app, right=Applications |
| `VolumeIcon.icns` | Custom volume icon (copied from `src-tauri/icons/icon.icns`) |

Regenerate the background (optional, needs Pillow):

```bash
python3 scripts/macos/dmg-assets/generate-background.py
```

`SKIP_BRANDING=1 ./scripts/macos/make-dmg.sh` builds a flat UDZO without
AppleScript layout (useful if Finder automation fails).
