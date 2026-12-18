# tracker-app (GPUI shell)

In-tree GPUI menu-bar shell for Notion Time Tracker. **Does not replace** the Tauri app in `src-tauri/` / `ui/` during dual-run.

## Run

```bash
cargo +beta run -p tracker-app --features gpui
```

Requires:

- macOS 13+
- Rust **beta** or newer (`gpui` 0.3 / `gpui-macros` needs `trim_prefix`)
- Full Xcode **or** the crate’s `runtime_shaders` feature so CLT-only machines can build without `xcrun metal`

## Dual-run (important)

Both shells share Keychain (`Notion Time Tracker` / `notion-integration`) and
`~/Library/Application Support/com.github.demiant.notiontimetracker/state.json`.

**Do not run GPUI and Tauri at the same time.** Launch refuses if `notion-time-tracker`
or another `tracker-app` is already running (one-process fence). Phase 1+ GPUI is
**load-only** for `state.json` on open (no gap close / save on launch).

## Platform services

- Keychain SecretStore (same service/account)
- ⌥⇧M via `global-hotkey` → toggle timer (Tauri parity)
- 2 s beat loop: sleep/lock close, beat, projects TTL (15 m), offline flush
- Quit closes open task at last beat
- User notifications (long-run 3 h + Autoriser)
- Tray title clock + idle/run icons + tooltip
- Panel placement clamped to `NSScreen.visibleFrame` (work_area)
- Liquid Glass / Popover material (not Blurred-only)

## CI note

Default builds omit `gpui`, so Ubuntu/stable Tauri CI stays unchanged. macOS CI adds a smoke build with `--features gpui` on beta.
