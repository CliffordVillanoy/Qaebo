# SPEC-004: Real folder checks (storage step and folder safety)

Status: APPROVED by the owner (PM chat, 20 Dec 2026), queued after SPEC-003. Not started until PM sends it. Coding chat: Project Senior Full-Stack Dev.

## Main goal

Replace the simulated folder checks in the first-run storage step with real checks in the Rust core (FR-11, FR-12), so that Qaebo only uses a safe, writable folder and warns about cloud-synced folders. The owner approved the folder-safety screens (16 Dec 2026), so this is shell work behind existing UI.

## Details

- **Languages:** Rust (path handling, checks, free-space read); TypeScript (call the commands from the existing storage step, no redesign).
- **Requirements covered:** FR-11 (folder step), FR-12 (folder safety), Q23 (cloud-synced folder: warn only).
- **Default folder:** `D:\Project Agent\Qaebo\data` (owner, 18 Dec 2026). The step shows "Use the default folder" when another path is chosen.
- **Checks (FR-12):**
  1. Canonicalize the path.
  2. Must be writable: write a temporary file, then remove it.
  3. Reject system folders (the Windows and Program Files directories), read-only locations, and invalid or reserved names (CON, PRN, NUL, trailing dots, illegal characters).
  4. Paths with spaces and accented characters must work.
  5. If the path is inside a cloud-synced location (OneDrive, Dropbox, Google Drive), show the one-line warning with Choose another folder and Continue (warn only, Q23).
- **Space meter (FR-11):** read free space on the drive; Download (or Add file when importing) is disabled while free space is below the model size plus about 10 %.
- **Errors:** the three blocking folder errors disable the primary button and use the frozen Copy deck wording (section 5). Continue after the OneDrive warning starts the action.
- **Security:** the model never supplies a path. Reject path traversal and UNC or device paths. Use allowlist logic: only the chosen folder and its children.
- **Storage rule:** everything stays under `D:\Project Agent\Qaebo`; Rust in `D:\Rust` is the only exception.

Skills/plugins: ponytail:ponytail; superpowers:test-driven-development; agent-skills:security-and-hardening; agent-skills:debugging-and-error-recovery.

Language: Rust, TypeScript.

## Expected output

1. Rust module with IPC commands: check folder, read free space, detect cloud-synced location.
2. The existing prototype storage step wired to those commands, no visual change.
3. Tests for each rejection case, the warn-only case and a path with spaces and accents.
4. Result note in `docs/`.

## Definition of done

- Each blocking case (system folder, read-only, reserved name) disables the primary button with the approved wording.
- A OneDrive path shows the warning, and Continue works.
- A path with spaces or accents works; a traversal or device path is rejected.
- The temporary write-test file is always removed, including on failure.
- No file is created outside the chosen folder.
- `cargo test`, clippy and UI tests green locally and in CI.

## Out of scope

- Blocking cloud-synced folders (Q23 is warn only).
- Moving existing data between folders.
- Any UI redesign or new wording (frozen Copy deck; owner approval needed).
- Android and non-Windows paths.
