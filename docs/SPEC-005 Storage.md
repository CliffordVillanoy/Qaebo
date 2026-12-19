# SPEC-005: Local storage (SQLite index and artifact files)

Status: APPROVED by the owner (PM chat, 20 Dec 2026), queued after SPEC-004. Not started until PM sends it. Coding chat: Project Senior Full-Stack Dev.

## Main goal

Replace the prototype's browser storage keys with the real local storage in the Rust core: artifacts as files plus a SQLite index, and chats, messages, tasks, notes and settings in SQLite. Writes are atomic and data is never lost on a crash or full disk.

## Details

- **Languages:** Rust (SQLite access, file writes, path confinement, IPC commands); TypeScript (replace the browser storage calls with IPC calls, no UI change).
- **Requirements covered:** FR-85, FR-86, FR-32 (chats and History storage), FR-65 and FR-66 (notes and tasks storage), FR-80 to FR-84 (artifacts), FR-83 (Trash), PRD 14.3 and 16 (data and privacy).
- **File layout (PRD 14.3), under the chosen data folder (default `D:\Project Agent\Qaebo\data`):** `models/`, `artifacts/<category>/`, `notes/`, `db/qaebo.sqlite`, `logs/`.
- **SQLite:** parameterized queries only. Tables for artifact index, chats, messages, tasks, notes metadata and settings. Migrations with a version number.
- **Artifacts (FR-85):** each artifact is a file (`.md`, `.csv`, `.json`, `.ts`, `.js`, `.py`, `.txt`) plus an index row (title, date, category, mode, model name, original prompt, preview). Writes are atomic: write a temp file, then rename.
- **Confinement (FR-86):** all file operations stay inside the artifacts and notes folders; file names are sanitized; path traversal is rejected.
- **Trash and Archive (FR-83):** Delete moves to Trash with Undo; Empty Trash and Delete forever ask first. Trash holds artifacts, tasks and notes. Trash empties only on user action (PRD 16).
- **Data integrity (PRD 10):** on unreadable data, stop and offer Repair; never start blank or overwrite. Fault injection: kill mid-write, disk full.
- **Privacy (PRD 16):** logs hold error codes and redacted context, never prompts or artifact content. No telemetry.
- **Migration from the prototype:** none required; the prototype data is test data.
- **Storage rule:** all files stay under `D:\Project Agent\Qaebo`; Rust in `D:\Rust` is the only exception.

Skills/plugins: ponytail:ponytail; superpowers:test-driven-development; agent-skills:security-and-hardening; agent-skills:debugging-and-error-recovery; agent-skills:incremental-implementation.

Language: Rust, TypeScript.

## Expected output

1. Rust storage module and a migration set for `qaebo.sqlite`.
2. IPC commands for artifacts, chats, messages, tasks, notes, settings, Trash and Archive.
3. The prototype screens reading and writing through these commands, no visual change.
4. Tests for atomic writes, path confinement, sanitization and fault injection (kill mid-write, disk full).
5. Result note in `docs/`.

## Definition of done

- Save, open, edit, archive, delete, restore and empty Trash work for artifacts, tasks and notes through the real storage.
- Chats appear in History and survive an app restart.
- A kill during a write leaves either the old or the new file, never a broken one.
- Disk full gives an error and loses no data.
- A path traversal or a bad file name is rejected.
- Logs contain no prompt or artifact content.
- `cargo test`, clippy and UI tests green locally and in CI.

## Out of scope

- Version history of edits (FR-87, P2).
- Search ranking beyond title and content match, and sort by date or name (covered by FR-84; a later spec if needed).
- Chat deletion, Delete logs and Clear all (v0.1, Q56).
- Cloud sync or backup.
- Import of external files (v0.2).
