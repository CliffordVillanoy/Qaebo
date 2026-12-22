# SPEC-013 result note: Open tools and Open in Notepad (FR-70 to FR-75, FR-65)

Status: coded on branch `spec-013-open-tools` (off main `7932722`). Not pushed. Date: 22 Dec 2026.

## What was built

- **Core (`src/tools/`):** the fixed list (VS Code, Notepad, Postman, browser), the install check (registry and known folders, read only), and launch with a full path and an argument array. No shell and no PATH search.
- **Commands:** `tool_open`, `tool_website`, `note_open`, deny by default. They take a tool id or a note id only.
- **Addresses:** `https://code.visualstudio.com/download`, `https://www.postman.com/downloads/`, start page `https://github.com/CliffordVillanoy/Qaebo`.
- **Chat (desktop app):** "open VS Code / Notepad / Postman / browser" is handled by the app, never sent to the model, and works with no model loaded. An answer to a guided-flow question opens nothing.
- **Notes:** "Open in Notepad" saves a pending edit, then opens that note's file. Notes are read again when the window gets focus, unless something is unsaved.
- **Unreadable files (data integrity fix, 22 Dec):** a note or artifact whose existing file cannot be read as text (for example saved from Notepad as UTF-16) is never saved over or moved. The existing "Could not save" message shows. A test for each asserts that the file bytes are unchanged.
- **Messages:** "Qaebo can't find {Tool} on this computer.", "Qaebo can't open {Tool}." and "Qaebo can't open this note." For the browser, {Tool} reads "the browser".
- **Plain-browser preview:** unchanged.
- **Log:** a result code and a number.
- **Dependencies:** no new crate or npm package. The feature `Win32_System_Registry` was added to the `windows` crate.

## Checks run (local, Windows)

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (218 pass); ESLint, Prettier, `tsc`, 28 unit and 48 E2E tests pass; `npm audit` 0 vulnerabilities; `cargo audit` passes with 3 "unmaintained" warnings.

The real install lookup was run once on the development machine, without starting anything: it found VS Code in `D:\Microsoft VS Code\`, Postman, Notepad and Explorer.

One full E2E run during the fix had 11 failures spread over unrelated specs and took 1.9 minutes instead of about 40 seconds. The next full run passed 48 of 48. An earlier run had 1 failure in `cards.spec.ts`, which also showed during SPEC-012. The cause of these intermittent failures was not found.

## Manual check list (owner, built app on Windows)

1. "open VS Code", "open Notepad", "open Postman": each window appears.
2. "open browser": the project page opens in the default browser.
3. With a tool uninstalled (or on a machine without it): the "can't find" line appears, and "Open official website" opens the vendor page.
4. Notes, New note, type, press "Open in Notepad" at once: Notepad shows the text.
5. Change and save in Notepad, return to Qaebo: the note shows the change.
6. Close Qaebo while the opened programs run: they stay open.
7. Save a note from Notepad as "UTF-16 LE", return to Qaebo and type in it: "Could not save" shows and the file is unchanged.

## Limits

- A portable copy with no registry entry and outside the known folders is reported as not found.
- `HKCU` entries can be changed by any program running as the user. The file-name check limits this, but does not prevent a replaced `Code.exe`. A mapped network drive with a drive letter is accepted.
- "opened" means the program was started, not that its window appeared.
- An unreadable file shows as empty text. It also cannot be archived, moved to Trash or renamed in Qaebo, and text typed over it is lost on restart. "Delete forever" still deletes it, after the usual confirmation.
- After the file is repaired, a note can be saved again once the window gets focus with nothing unsaved. An artifact, or a note with a failed save, needs a restart.
- "Could not save" says the folder is full or not available, which is not the reason here.
- A change saved in Notepad while the same note has an unsaved edit in Qaebo is overwritten.
- The line with the website button fades after about 8 seconds, like other nudges.
- The path shown on the note screen is a sample and does not match the real file name (older than this spec).

## For v0.1

- The privacy screen's "Vendor pages" row does not mention the start page. The wording is not changed.

## Not verified

- No program or website was actually started: the manual check list above is open.
- Window focus reload was tested with a simulated focus event, not in the built app.
- CI (Linux and Windows) has not run, because nothing is pushed.
