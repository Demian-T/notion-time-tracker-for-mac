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

## Open the ad hoc build

The GitHub Actions artifact is a DMG. The app inside is signed ad hoc (`codesign -`). Gatekeeper will not treat it as a notarized app. Same ladder as the DMG **Lisez-moi** card:

1. Open the DMG and drag `Notion Time Tracker.app` to **Applications**.
2. Eject the volume. Open the app **from Applications** (Spotlight / Launchpad) — look in the **menu bar**, not the Dock.
3. If Gatekeeper blocks: Control-click the app → Open → Open.
4. Last resort (Applications copy only):

```bash
xattr -dr com.apple.quarantine "/Applications/Notion Time Tracker.app"
```

Do not launch from the DMG volume. There is no auto-updater in this version.
