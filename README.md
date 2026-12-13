# Notion Time Tracker

Menu-bar time tracker for macOS 13 and later. It reads active projects from one Notion database and writes one time entry into another. The window is the same timer as the original artifact: who, project, start, stop. There is no pause in this version.

It is a menu-bar app (`LSUIElement`). Option-Shift-M starts or stops the timer from anywhere.

## Configure the integration

Create one internal Notion integration and share only the two databases with it: Time Tracking, and Projects.

Open the app. Réglages asks for four things.

1. The integration token. It is stored in the macOS Keychain under the service `Notion Time Tracker`. The window cannot read it back.
2. The Time Tracking database, as a Notion link or a data source id.
3. The Projects database, the same way. Only pages whose Status is not `Complete` are listed.
4. Each person: a display name and their Notion user id.

The default field names are `Name`, `Projects`, `Start Time`, `End Time`, `Team Member`, `Entry ID`, and `Status` / `Complete`. Change them only if the database uses other names. `Tester la connexion` checks the schema before anything is saved.

A finished task becomes one page. The title is the project name, an em dash, and the local date (`YYYY-MM-DD`). Start and end are UTC datetimes. `Entry ID` is a UUID. If the send fails, the entry stays on disk and is sent later. A retry looks up that `Entry ID` before creating another page.

## Open the ad hoc build

The GitHub Actions artifact is a DMG. The app inside is signed ad hoc (`codesign -`). Gatekeeper will not treat it as a notarized app.

1. Open the DMG and copy `Notion Time Tracker` to Applications.
2. Control-click the app and choose Open, then Open again.
3. If macOS still says the app is damaged, run `xattr -dr com.apple.quarantine` on the copied app and open it again.

There is no auto-updater in this version.
