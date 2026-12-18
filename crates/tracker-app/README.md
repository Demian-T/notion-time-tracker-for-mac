# tracker-app (GPUI Phase 0 spike)

Minimal macOS spike for the Rust/GPUI rewrite hard gate. **Does not replace** the Tauri app in `src-tauri/` / `ui/`.

## Run

```bash
cargo +beta run -p tracker-app --bin tracker-app-spike --features gpui-spike
```

Requires:

- macOS 13+
- Rust **beta** or newer (`gpui` 0.3 / `gpui-macros` needs `trim_prefix`)
- Full Xcode **or** the crate’s `runtime_shaders` feature (default here) so CLT-only machines can build without `xcrun metal`

## What it proves

1. Cap-style AppKit `NSStatusItem` + button screen rect  
2. GPUI `WindowKind::PopUp` under the tray, clamped to `NSScreen.visibleFrame`  
3. `ActivationPolicy::Accessory` (no Dock)  
4. Focus dismiss + Escape  
5. ⌥⇧M via `global-hotkey`  
6. One text field with Cmd+V paste  
7. `WindowBackgroundAppearance::Blurred` + 14px radius (interim; product bar = Liquid Glass / Popover)  
8. Optional Keychain round-trip under service `Notion Time Tracker`

## CI note

Default builds omit `gpui-spike`, so Ubuntu/stable Tauri CI stays unchanged. macOS CI adds a smoke build of this binary with `--features gpui-spike` on beta.
