# SPEC-012 result note: Playwright script generation and review (FR-53 to FR-55)

Status: coded on branch `spec-012-playwright` (off main `f2a7b06`). Not pushed. Date: 22 Dec 2026.

## What was built

- **Requests (`src/scripts/request.rs`):** a script or review request is recognised outside Note mode. TypeScript is the default; JavaScript, Python, Java and C# are picked from the request.
- **Tier A rules (`src/policy/`):** unowned target, load and performance, and the earlier cases, all before any model call. A review is checked on its instruction line only, because the pasted script is data. A corpus (`tests/script_corpus.json`: 15 block, 8 allow) runs in `cargo test`.
- **Scan (`src/scripts/scan.rs`):** per language, with an allow list of imports. Run on every generated script and on every code suggestion in a review. A failure asks the model once more, then refuses.
- **Header:** added by code, in the comment style of the language.
- **Review (`src/scripts/check.rs`):** findings under the six areas, rendered as fixed Markdown, saved under "Code reviews".
- **Credentials (`src/scripts/redact.rs`):** hardcoded values are replaced with `<redacted>` before the model sees a pasted script, and the approved finding is added by code.
- **Long scripts:** a script over the input budget is refused before the model. It is never reviewed in part.
- **Save:** Test scripts get `.ts`, `.js`, `.py`, `.java` or `.cs`. A saved review keeps only the request line as its prompt.
- **UI:** script requests skip the bug ticket and urgent change flows. "Use the safe option" fills the starter that matches the request.
- **No execution:** no code path runs, imports or compiles generated or pasted code. No new command, crate or npm package.

## Limits (provisional constants)

Model reply up to 24 KiB, 12 findings, 2 KiB per suggested snippet, loops up to 100 iterations.

## Scan and redaction limits

- The scan matches patterns. It is not a parser, so determined obfuscation can pass it. The header tells the tester to review the script before running it.
- Redaction can miss a credential passed by position (`login('bob', 'x')`) or filled into a selector that does not name it (`#pw`). This gap is a v0.1 item.
- Redaction applies to messages recognised as review requests. A script pasted without a review request is not redacted.
- A pasted password stays in Recent chats as typed (noted for v0.1).
- After an app restart, a script moved to another category and back to Test scripts is saved as `.ts`.

## Differences from the plan

- A script or review request is now recognised in the UI as well, so that a mention of a bug report or an urgent change does not start a guided flow.

## Checks run (local, Windows)

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (204 pass); ESLint, Prettier, `tsc`, 28 unit and 37 E2E tests pass; `npm audit` 0 vulnerabilities; `cargo audit` passes with 3 "unmaintained" warnings (no dependency changed).

The first full E2E run had 2 failures in `cards.spec.ts` (the Note title field). Both passed alone and in the second full run (37 of 37). The cause was not investigated.

## Not verified

- No real model: script quality, review quality and the scan's false refusal rate are untested (waits for Q10 and an approved test GGUF).
- The built desktop app was not clicked through.
- CI (Linux and Windows) has not run yet.
