# SPEC-005 result note: local storage

## Goal
Replace the prototype's browser storage with real local storage in the Rust core: artifacts and notes as files, everything else in SQLite, atomic writes, no data loss on a crash or full disk.

## What was built
- `src-tauri/src/storage/`
  - `files.rs`: safe names (`slug`, `category_dir`, `extension_for`), confinement (`confine`), atomic write (`write_atomic`, `write_atomic_with`), stale temp clean-up.
  - `migrations.rs`: numbered migrations, `PRAGMA user_version`. A database newer than the app is refused and left alone.
  - `mod.rs`: `Store` (artifacts, notes, tasks, chats and messages, settings, Trash, repair).
  - `log.rs`: `logs\qaebo.log`. A line has a time, a code and numbers only. There is no text parameter, so a prompt, title or content cannot be logged.
  - `commands.rs`: 17 IPC commands (`storage_status`, `storage_repair`, `artifact_*`, `note_*`, `task_*`, `trash_empty`, `chat_*`, `setting_*`), each with its permission. Errors are short codes (`bad_name`, `disk_full`, `needs_repair`, `not_found`, `confirm_required`, `not_ready`).
- Layout under the confirmed folder (default `D:\Project Agent\Qaebo\data`): `artifacts\<category>\<id>-<slug>.<ext>`, `notes\<id>-<slug>.md`, `db\qaebo.sqlite`, `logs\`, `models\` (model manager).
- The store opens only after `folder_use` (user confirmed a folder) or at start when `folder.json` exists. Before that nothing exists on disk. `folder_use` is the only place that creates `data\`.
- UI: `storageapi.ts` (typed calls and the write-through helper), `persist.ts` (load at start), `when.ts` (History labels). `tasks.ts`, `notes.ts`, `artifacts.ts`, `store.ts` (settings), `chat.ts` (History) read and write through the core. No visual change, no new string, no new screen.
- File extensions: `.md` for text categories, `.json` for Test data, `.ts` for Test scripts, `.txt` for anything unknown.

## Behaviour
- Save, edit, archive, trash, restore, delete forever and Empty Trash work for artifacts, tasks and notes. Delete forever and Empty Trash need `confirmed: true`; the existing UI dialogs ask first. Trash empties only on the user's action.
- Chats appear in History after a restart.
- Unreadable or newer data: store enters `needs_repair`, every command returns that code, nothing is overwritten and the app never starts blank. The existing "Qaebo's data needs repair" dialog opens; its Repair button runs the existing Repair flow, which now repairs storage first. Repair keeps the damaged database as `qaebo.sqlite.damaged-<time>`, starts a fresh database and rebuilds the artifact and note index from the files.
- A failed save shows the existing "Could not save" card (disk full or other), at most once per 5 seconds.
- Window position and Focus-shift state stay in localStorage (PM decision). Settings keep a localStorage mirror so the theme is right on first paint; storage is the source of truth.
- Seed data is dropped in the app; the empty states of every list already exist in the UI. A plain browser still shows the samples.

## Tests
- Rust: 31 storage unit tests (layout, round trip, edit, move category, states, delete confirm, empty Trash, hostile titles, bad categories, disk full keeps old content, chats survive restart, settings, corrupt database, newer database, repair, stale temp, log never holds titles/prompts/content) plus migrations and files tests; 2 integration tests that kill a child process in the middle of a write (old file stays whole, no broken file under the real name). `cargo test` all pass, `cargo fmt --check` and `clippy -D warnings` clean.
- UI: 26 tests pass (3 new: History labels, write-through sync, storage api).

## Clicked through in the running app (debug build)
- Chose a test folder with Browse, pressed Download: the layout (`artifacts`, `db`, `logs`, `notes`) and `data\folder.json` appeared only then.
- Sent a chat message, saved the answer with Save: the file `artifacts\Test cases\1-test-cases-for-the-login-page.md` and its index row were written.
- New chat, then closed and restarted the app: History shows the chat, Artifacts shows the saved artifact.
- The test data was written to `D:\Project Agent\Qaebo\work\storage-test`, the pointer `data\folder.json` and the empty `data\` folder were removed afterwards.

## Not clicked through
- Tasks and Notes screens (add, edit, archive, trash, restore) and Settings changes through the real storage; covered by Rust tests and the write-through unit test.
- Repair dialog and the "Could not save" card with real faults (covered by Rust fault-injection tests, not by clicking).
- Disk full on a real full disk.

## New crates (PM approved)
`rusqlite 0.44.0` (MIT, `bundled`), `libsqlite3-sys 0.41.0` (MIT, compiles SQLite from C source), `fallible-iterator 0.3.0` (MIT/Apache-2.0), `fallible-streaming-iterator 0.1.9` (MIT/Apache-2.0), `hashlink 0.12.3` (MIT OR Apache-2.0). `Cargo.lock` also lists the wasm-only `rsqlite-vfs` and `sqlite-wasm-rs`; they are not built on Windows. SQLite itself is public domain.
- `cargo audit`: 0 vulnerabilities; the same 3 Linux-only "unmaintained" warnings as before (zbus_names, zvariant, zvariant_derive).
- CI build time: not measured. SQLite is compiled once from C (`cc` with MSVC on the Windows runner); expect roughly +20 to +60 seconds on a cold cache and nothing on a cached build. Check the first CI run.

## Known limits
- The chat that is open when the app closes is not saved. Only chats moved to History (New chat) are stored. Buttons inside saved answers (`acts`) are not saved.
- If the database is unreadable, Repair loses chats, tasks and settings; artifacts and notes are rebuilt from the files with titles from file names. Their prompt, mode, model and Trash/Archive state are lost (all return as active). The damaged database is kept.
- Artifact and note bodies are read into memory at start (`artifact_list`, `note_list`). Fine for MVP sizes; load on open if lists grow large.
- A kill between the file write and the index update can leave a new file body with an old index preview; the next save fixes it.
- Empty Trash from the UI deletes each trashed item through the core (`confirmed: true` per item); the `trash_empty` command exists and is tested but the UI does not call it.
- Settings write is fire-and-forget, with a localStorage mirror for the first paint.
- History labels ("Today", "Yesterday", "N days ago", "Last week") use "Today" for the same day, as notes do.
- A computer that finished the first-run setup in an older build has no `folder.json`, so storage stays closed ("not_ready") and nothing is saved. Reset the first-run setup there (development machines only; a new install always confirms a folder first).
