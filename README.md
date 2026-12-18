# Notion Time Tracker

Menu-bar time tracker for macOS 13 and later. It reads active projects from one Notion database and writes one time entry into another. The window is the same timer as the original artifact: who, project, start, stop. There is no pause in this version.

The app has no Dock icon. It lives in the menu bar. Option-Shift-M starts or stops the timer from anywhere.

**Pour Alex (install + onboarding) :** see [docs/alex-handoff.md](docs/alex-handoff.md) — French one-pager (DMG → menu bar → wizard → which DBs to share). The DMG ships the same Gatekeeper steps in `Lisez-moi.txt`.

## Configure the integration

Use one **internal** Notion integration (shared NC token for v1). Share **only** the two databases with it: **Time Tracking** and **Projects**.

On first launch, Réglages opens as a short wizard: Connecter → Bases → Personnes → Tester → Première tâche. After that, full Réglages still covers:

1. The integration token. It is stored in the macOS Keychain under the service `Notion Time Tracker`. The window cannot read it back.
2. The Time Tracking database, as a Notion link or a data source id.
3. The Projects database, the same way. Only pages whose Status is not `Complete` are listed.
4. Each person: a display name and their Notion user id.

The default field names are `Name`, `Projects`, `Start Time`, `End Time`, `Team Member`, `Entry ID`, and `Status` / `Complete`. Change them only if the database uses other names. `Tester la connexion` checks the schema before anything is saved.

A finished task becomes one page. The title is `<project> — YYYY-MM-DD`. Start and end are UTC datetimes. `Entry ID` is a UUID. If the send fails, the entry stays on disk and is sent later. A retry looks up that `Entry ID` before creating another page.

## Install from the DMG (ad-hoc share)

GitHub Actions uploads a branded DMG (`Notion Time Tracker.dmg` for Tauri, `Notion Time Tracker GPUI.dmg` for the GPUI shell). The app inside is signed ad hoc (`codesign -`) until Developer ID notarization is wired — see [`scripts/macos/NOTARIZATION.md`](scripts/macos/NOTARIZATION.md). Same ladder as the DMG **Lisez-moi** card (FR + EN).

### Français

1. Ouvrez le DMG et **glissez** `Notion Time Tracker.app` dans **Applications** (ne lancez pas depuis le volume).
2. Éjectez le volume.
3. Ouvrez l’app depuis Applications (Spotlight / Launchpad).
4. Cherchez l’icône dans la **barre des menus** (à droite) — **pas** dans le Dock.
5. Si Gatekeeper bloque : **Contrôle-clic** → Ouvrir → Ouvrir.
6. Dernier recours (copie Applications uniquement) :

```bash
xattr -dr com.apple.quarantine "/Applications/Notion Time Tracker.app"
```

### English

1. Open the DMG and **drag** `Notion Time Tracker.app` into **Applications** (do not run from the volume).
2. Eject the volume.
3. Open the app from Applications (Spotlight / Launchpad).
4. Look in the **menu bar** (right side) — **not** the Dock.
5. If Gatekeeper blocks: **Control-click** → Open → Open.
6. Last resort (Applications copy only):

```bash
xattr -dr com.apple.quarantine "/Applications/Notion Time Tracker.app"
```

There is no auto-updater in this version.

## Packaging scripts

Shared Tauri / GPUI path under [`scripts/macos/`](scripts/macos/README.md): `bundle-app.sh`, branded `make-dmg.sh`, fail-closed `notarize.sh`. Notarization is a separate manual workflow (see `NOTARIZATION.md`) until Apple team secrets exist.
