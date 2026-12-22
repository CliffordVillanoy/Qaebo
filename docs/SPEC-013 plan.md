# SPEC-013 plan: Open tools and Open in Notepad (FR-70 to FR-75, FR-65)

Status: APPROVED (owner, PM chat, 22 Dec 2026: "Approve plan"), with start page A, both new messages, and the PRD question 89 line for not-installed. No code yet. Branch `spec-013-open-tools` off main `7932722` when coding starts. No new crate, no new npm dependency.

Spec: `docs/SPEC-013 Open tools.md`.

## 1. What exists and what gets in the way

- `chat.ts` `toolNudge`: shows "{Name} is not installed." for any "open X". "open browser" would show "Browser is not installed.", and "open the browser" is skipped.
- After the nudge, "open VS Code" is still sent to the model.
- `toolNudge` runs before the guided-flow check. With real launching, a bug-ticket step such as "Open browser" would start a program.
- The "Open official website" button and both "Open in Notepad" buttons show the "later" toast.
- Note edits autosave after about 0.4 s, so the file may not exist yet when the button is pressed.
- On the development machine VS Code is in `D:\Microsoft VS Code\`. Fixed known paths alone miss it; the registry finds it.

## 2. Design

### Core (`src/tools/`)

- `Tool { VsCode, Notepad, Postman, Browser }`, parsed from the ids `vscode`, `notepad`, `postman`, `browser`. Any other id is rejected.
- `find(tool, probe) -> Option<PathBuf>`. `Probe` supplies registry values, known folders and "file exists", so tests use fake inputs on Windows and Linux.

| Tool | Looked up in this order | Arguments |
|---|---|---|
| VS Code | App Paths `code.exe`; Uninstall entries named "Microsoft Visual Studio Code" or "... (User)" (`InstallLocation\Code.exe`); `%LOCALAPPDATA%\Programs\Microsoft VS Code`; `%ProgramFiles%\Microsoft VS Code` | none |
| Postman | Uninstall entry `Postman` (`InstallLocation\Postman.exe`); `%LOCALAPPDATA%\Postman` | none |
| Notepad | `%SystemRoot%\System32\notepad.exe` only | none, or the note file |
| Browser | `%SystemRoot%\explorer.exe`, which hands the address to the default browser | the start page constant |

- A path from the registry is used only if it is absolute, on a local drive, has the expected file name and exists.
- Launch: `Command::new(full path)` with an argument array. No shell, no PATH search, no waiting. `ELECTRON_RUN_AS_NODE` is removed from the child, or VS Code would not open its window when it is set.
- Website: `explorer.exe` with the hardcoded address. Only `vscode` and `postman` have one.
- Registry reading needs the feature `Win32_System_Registry` on the existing `windows` crate.

### Commands (deny by default)

| Command | Input | Result |
|---|---|---|
| `tool_open` | tool id | `opened`, `not_installed`, or error `unknown_tool` / `launch_failed` |
| `tool_website` | tool id | ok, or error `unknown_tool` / `no_website` / `launch_failed` |
| `note_open` | note id | ok, or error `not_found` / `launch_failed` |

`note_open` reads the note's own `rel_path`, passes it through `files::confine` inside the notes folder, checks that the file exists, and gives it to Notepad as the only argument. No command accepts a name, path, argument or address.

Log: one line in `logs\qaebo.log` with the result code and a number for the tool.

### UI (desktop app only; the plain-browser preview is unchanged)

- New `toolapi.ts`, shaped like `chatapi.ts`.
- A listed request is exactly "open [the|my] VS Code / Visual Studio Code / Notepad / Postman / browser / web browser", with an optional "please". It calls `tool_open` and is not sent to the model, now or later as history. It works with no model loaded.
- `not_installed`: the existing nudge, with "Open official website" for VS Code and Postman.
- Other "open X" texts keep today's behaviour (nudge without a button, and a model reply), because "open bugs in checkout" also matches.
- While a guided-flow question is open, the text is the answer and nothing opens.
- "Open in Notepad" (note screen and chat reply): save pending edits, then `note_open`.

## 3. Tasks (test first)

1. Tool list and `find` with a fake probe: each source, order, rejected registry paths, unknown ids.
2. Launch and website with a fake spawner (no real program starts): exact path and argument array, `no_website`, `launch_failed`.
3. `note_open`: right file, unknown id, missing file, a `rel_path` that points outside the notes folder.
4. Real probe (`cfg(windows)`), the three commands, `build.rs`, capability, logging.
5. UI wiring and E2E with mocked IPC: opened, not installed with website button, unlisted name, flow answer opens nothing, note button saves then opens.
6. Gates and `SPEC-013 result note.md` with the manual check list.

## 4. For owner approval

### Addresses

| Use | Address | Checked 22 Dec 2026 |
|---|---|---|
| VS Code website | `https://code.visualstudio.com/download` | page "Download Visual Studio Code", Microsoft |
| Postman website | `https://www.postman.com/downloads/` | page "Download Postman", Postman, Inc. |
| Browser start page | `https://github.com/CliffordVillanoy/Qaebo` (recommended) | the project's own page |

Start page choices:

- **A, project page (recommended):** neutral, not a search engine, under the owner's control.
- **B, `https://example.com`:** IANA says its web service is best-effort and not meant for production use.
- **C, no address (the browser's own home page):** differs from FR-74 and needs extra lookup of the default browser.

With A or B, the browser contacts that site, and the privacy screen's "Vendor pages" row does not mention it. Adding a row needs new wording.

### Missing messages (no existing string fits; proposed, not yet used)

| Case | Proposed text |
|---|---|
| An installed tool or a website fails to open | Qaebo can't open {Tool}. |
| A note fails to open in Notepad | Qaebo can't open this note. |

On success nothing is shown: the program's window is the answer.

## 5. Decisions for PM

1. **Not-installed wording.** The spec says to use "{Tool} is not installed." PRD question 89 records "Qaebo can't find {Tool} on this computer." as accepted for v0. Recommendation: follow the spec now, unless the owner picks the PRD line.
2. **Changes made in Notepad.** Qaebo does not reread a note until restart, and a later edit in Qaebo overwrites what was saved in Notepad. Recommendation: reload notes when the Qaebo window gets focus again and no edit is pending (small addition to this spec).
3. **Windows feature.** OK to add `Win32_System_Registry` (no new crate).
4. **Unlisted "open X".** OK to keep today's behaviour (section 2, UI).

## 6. Limits

- A portable copy with no registry entry and outside the known folders is reported as not installed.
- `HKCU` entries can be changed by any program running as the user. The file-name check limits this, but does not prevent a replaced `Code.exe`.
- "opened" means the program was started, not that its window appeared.
- The path shown on the note screen is a sample and does not match the real file name. This is older than this spec and is not changed here.
- Real launching is checked only by the owner's manual check on Windows.

## 7. Approval (owner, relayed by PM, 22 Dec 2026: "Approve plan")

Confirmed in the dev chat by the owner: "Code SPEC-013".

- Addresses as in section 4; start page is choice A, the project page.
- Messages approved: "Qaebo can't open {Tool}." and "Qaebo can't open this note."
- Not-installed line: "Qaebo can't find {Tool} on this computer." (PRD question 89).
- Reload notes on window focus when no edit is pending: yes.
- `Win32_System_Registry` feature: OK.
- Unlisted "open X": unchanged.
