# SPEC-004 result note: real folder checks

## Goal
Replace the simulated storage-folder step with real checks (FR-11, FR-12, Q23). No new screen, no new string, no new crate.

## What was built
- `src-tauri/src/folders.rs`: folder checks, cloud detection, write test, remembered-folder pointer file.
- `src-tauri/src/folder_commands.rs`: commands `folder_check`, `folder_default`, `folder_pick` (native folder dialog), `folder_use`. Each has its permission in `build.rs` and `capabilities/default.json`.
- `ModelManager::dir()` is now changeable (`set_dir`, refused with `busy` while a download runs). Models go to `<chosen>\models`; files already stored are not moved.
- `ui/src/onboarding.ts`, `ui/src/modelapi.ts`: the storage step uses the core's checks inside the app. A plain browser keeps the sample folders. Wording is the frozen deck text.

## Behaviour
- Refused (blocking, deck wording): Windows or Program Files folders; folders Qaebo cannot write to; reserved or invalid names (CON, PRN, AUX, NUL, COM1-9, LPT1-9, trailing dot or space, `<>:"|?*`); UNC, device and `\\?\` paths; any `..`; relative paths; a file instead of a folder.
- Warning only: OneDrive, Dropbox, Google Drive (environment variables, Dropbox `info.json`, folder-name match).
- Write test: temporary file, always removed (also on failure); folders created for the test are removed again. Checking a folder leaves nothing on disk.
- `data\folder.json` is written only by `folder_use`, when the user presses Download, Add file or Continue. Written atomically (temp file, rename). `data\` is not created before that. At start-up the pointer is used when still valid, otherwise the default `data\models`.
- Download is disabled for a refused folder. The core still enforces model size + 10 % free space (`not_enough_space`).

## Tests
- Rust: 15 new tests in `folders.rs` (all cases above, spaces and accents, no leftovers, nothing outside the chosen folder, pointer file). Full `cargo test`, `cargo fmt --check`, `clippy -D warnings` pass.
- UI: 2 new tests (deck wording, command names). `npm test`: 23 pass.

## Clicked through in the running app (debug build)
- Setup, welcome, AI model, storage folder step shows the real default folder and real free space (D:).
- Browse opens the native folder picker. Choosing `C:\Windows\System32` shows the Windows-folder error, disables Download, shows "Use the default folder".
- "Use the default folder" returns to `D:\Project Agent\Qaebo\data` and enables Download. `data\` was not created.

## Not clicked through
- Cloud warning (needs a real OneDrive/Dropbox folder), read-only and reserved-name errors, Download or Add file with a real folder (writes `folder.json`; the model entries are still placeholders), the "Could not save" card.
- These paths are covered by the Rust tests only.

## Known limits
- iCloud, Box and Nextcloud folders are not detected (PM decision).
- A drive letter that does not exist is reported as an invalid name.
- Cloud detection by folder name can mislabel a folder that merely starts with "OneDrive".
- The storage meter keeps the prototype figure (model size + 1 GB); the core enforces size + 10 %.
- The chosen folder is not remembered across an interrupted setup until Download is pressed.
