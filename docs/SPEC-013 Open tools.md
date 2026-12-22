# SPEC-013: Open tools and Open in Notepad (FR-70 to FR-75, FR-65)

Status: GO (owner, PM chat, 22 Dec 2026: "Approve and send"). Sent to the coding chat on 22 Dec 2026. Coding chat: Project Senior Full-Stack Dev. Depends on SPEC-005 (note files) and SPEC-006 (chat). Needs no model, so it can be fully checked without Q10.

## Main goal

A tester types "open VS Code", "open Notepad", "open Postman" or "open browser" and Qaebo opens it, or says it is not installed. "Open in Notepad" on a note works. The model has no part in choosing what runs.

## Details

- **Languages:** Rust (tool list, install check, launch); TypeScript (call the new commands from the existing chat lines, nudge and Notes buttons, no redesign).
- **Requirements covered:** FR-70 to FR-75; the "Open in Notepad" part of FR-65.
- **Fixed list:** VS Code, Notepad, Postman, browser. The UI sends a tool id from that list, never a name, path, argument or URL.
- **Install check (FR-71):** registry uninstall and App Paths entries plus fixed known paths, in Rust.
- **Launch (FR-72):** resolved full path with an argument array. No shell, no `cmd /c`, no PATH search.
- **Not installed (FR-73):** the line "Qaebo can't find {Tool} on this computer." (PRD question 89, accepted for v0). For a listed tool, "Open official website" opens a hardcoded vendor address in the default browser. A tool that is not on the list gets the line with no button. Qaebo never downloads or runs installers.
- **Open browser (FR-74):** opens only the allowlisted start page.
- **Open in Notepad:** the UI sends the note id; the core resolves the note's own file inside the notes folder and passes it as the only argument.
- **IPC:** new commands deny by default, as in earlier specs.
- **Browser preview:** the plain-browser prototype keeps its current behaviour.
- **Strings:** existing ones only. List any missing message in the plan and wait.
- **Logging:** tool id and result code only.
- **Storage rule:** everything stays under `D:\Project Agent\Qaebo`; Rust in `D:\Rust` is the only exception. No new crate or npm package without PM OK.
- **Process:** write `SPEC-013 plan.md` first and wait for approval before coding. The plan lists every official address and the browser start page for the owner to approve (PRD questions 85 and on FR-74).

## Skills/plugins

ponytail:ponytail; superpowers:writing-plans; superpowers:test-driven-development; agent-skills:security-and-hardening; agent-skills:api-and-interface-design.

## Expected output

1. Rust tool module: fixed list, install check, launch, website opening, note opening.
2. Chat "open X" requests and the Notes "Open in Notepad" buttons wired to it.
3. Tests: detection with fake registry and path inputs, launch arguments without starting real programs, rejection of unknown ids and paths outside the notes folder, UI E2E with mocked IPC.
4. `SPEC-013 result note.md` in `docs/`, with a short manual check list for the built app.

## Definition of done

- Each listed tool opens when installed; a missing one shows the line and, for listed tools, the website button.
- No input from the user or the model can change the program, arguments or address that runs.
- "Open in Notepad" opens that note's file.
- `cargo fmt`, clippy, `cargo test`, lint, format check, typecheck, unit and E2E tests green locally and in CI (Linux and Windows).
- The manual check on a real Windows machine is run by the owner and recorded.

## Out of scope

- Other IDEs or tools, and user-added tools.
- Model-decided tool opening.
- Downloading or installing anything.
- Email drafts (FR-67): next spec.
- New screens or visual changes.
