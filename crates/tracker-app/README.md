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

**Do not run GPUI and Tauri at the same time.** Two writers race on `state.json.tmp`,
⌥⇧M only registers in one process, and you get two trays. Phase 1 GPUI is
**load-only** for `state.json` (no gap close / save on launch); Tauri remains the
writer until cutover.

## Phase 1 scaffold

- `Application` + Cap-style tray / PopUp panel (from Phase 0)
- Global actions + menus (`TogglePanel`, `DismissPanel`, `ShowSettings`, `Quit`, `PasteField`)
- `AppState` Entity: **load** shared `state.json` (no launch save); Keychain names unchanged
- Empty Réglages shell (settings-parity ports the form later)
- Same Application Support path as Tauri: `com.github.demiant.notiontimetracker/state.json`

## CI note

Default builds omit `gpui`, so Ubuntu/stable Tauri CI stays unchanged. macOS CI adds a smoke build with `--features gpui` on beta.
