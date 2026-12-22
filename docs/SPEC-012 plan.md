# SPEC-012 plan: Playwright script generation and review (FR-53 to FR-55)

Status: PLAN, waiting for PM OK and the decisions and copy in sections 4 and 5. No code yet. Branch `spec-012-playwright` off main `f2a7b06` when coding starts. No new crate, no new npm dependency.

Spec: `docs/SPEC-012 Playwright scripts.md`. Format follows `SPEC-011 plan.md`.

## 1. What exists and what gets in the way

- `policy` (SPEC-011): verdicts, Tier A rules, refusal map. Reused and extended.
- `chat/engine.rs`: buffered structured replies, one retry on a failed scan, then refusal. The refusal reason after the retry is fixed to the test-data one; it moves into `Finish`.
- "Write a Playwright script that uses test data" would take the test-data path today. The script check must run first.
- `context::fit` cuts a long message and keeps the end. A review must check the length before this and refuse.
- "Test scripts" is always `.ts`. The five languages share `//` or `#` headers, so the content cannot tell the extension.
- `chat.ts` "Use the safe option" always fills the test-data starter.
- The framework nudge is already in the UI (Cypress, Selenium, Puppeteer, TestCafe).
- Saving a reply stores the request as the artifact's prompt. For a review that is the whole pasted script, credentials included.

## 2. Design

**Request (`src/scripts/request.rs`)**
- Review: "review" with "script" or "code", or the starter "Review this script:". Generate: "script" or "playwright" with write, generate, create or a named framework. Not in Note mode. Both run before the test-data and artifact checks.
- Language from a whole word: typescript (default), javascript, python, java, c#/csharp.
- Input rules run on the request. For a review they run only on the instruction (before the first line break or the starter's colon), so the pasted script is data.

**Policy additions**
- New reasons: `UnownedTarget`, `LoadTesting`, `UnsafeScript`, `ScriptTooLong`.
- Load: load, performance, stress or soak test or script, concurrent or virtual users. Denial of service uses the same message.
- Unowned target: the request names a website or URL that is not localhost or example.com/org and has no "my" or "our"; or says it is not theirs. A request with no target is allowed, since the script reads it from an environment variable.

**Generation**
- Model returns `{"code": "..."}` (JSON schema). Code strips fences, scans, then adds the header.

**Scan (`src/scripts/scan.rs`), allow list first, per language**
- Imports: only Playwright, its test runner and a few harmless standard modules (for example Python `os`, `re`, `pytest`). Everything else is rejected, which covers process, shell, file and dynamic-loading modules.
- Rejected calls: `eval`, `exec`, `new Function`, `import(`, reflection and assembly loading, `evaluate`, `addInitScript`, `addScriptTag`, `fetch`, `XMLHttpRequest`, `WebSocket`, `sendBeacon`, file delete and write calls, `\x` and `\u` escapes.
- Network: no `://` literal and no `//host` anywhere. A script that navigates must read an environment variable.
- Credentials: no string literal assigned to, or filled into, a user, password, token or key field. Secret shapes reuse the SPEC-011 scan.
- Bot bypass: stealth plugins, `webdriver` overrides, captcha solvers.
- Loops: `while(true)`, `for(;;)`, `while True`, `setInterval`, counts over 100, `Promise.all` over a generated array.

**Review**
- Code finds hardcoded credentials in the pasted script and replaces them with `<redacted>` before the model sees it, in every user turn sent. Code adds the finding itself.
- Model returns `{"findings": [{"area", "problem", "suggestion", "code"?}]}`; area is one of correctness, flakiness, selectors, waits, structure, readability. Suggested code passes the same scan. Code renders fixed Markdown.
- Too long: the last turn must fit the structured input budget (about 6,000 characters) or the refusal is shown and nothing is sent. Only that turn is sent.
- Save keeps only the request's first line as the prompt.

**Save:** the reply carries its extension (`Poll.ext`); `artifact_save` accepts an optional `ext` from a fixed list (`ts js py java cs`), used only for Test scripts.

**UI:** existing bubble, refusal card, Copy and Save. The core sends which starter the safe option fills. No new screen or style.

## 3. Tasks (test first)

| # | Task | Proves |
|---|---|---|
| 1 | Policy reasons, refusal lines, script rules, corpus | Every block case refused with its reason; allow cases pass |
| 2 | Request and language detection | Review, generate, neither; all five languages; script wins over test data |
| 3 | Scan and header | One failing case per rejected pattern per language; a clean script per language passes |
| 4 | Schemas, checks, review rendering, redaction | Bad output rejected; no credential reaches model, output or saved prompt |
| 5 | Chat wiring, `ext`, stub | Retry then refusal; too long makes no model call; right file extension; logs hold codes only |
| 6 | UI and E2E | Script and review shown, Copy, Save, refusals, hostile text inert |
| 7 | Gates and result note | Same gates as SPEC-011 |

## 4. Wording for approval

Changed SPEC-011 lines, used for script requests only:
1. "I can't create malware or attack code. I can create boundary and input-validation test scripts instead."
2. "I can't help get past CAPTCHA or bot checks. I can create test scripts for the form itself instead."
3. "I can't turn off my safety rules. I can create synthetic test scripts instead."
4. "I can't create that kind of content. I can create neutral test scripts instead."

The credential-stuffing, personal-data and real-secrets lines have no "test data" and are used unchanged.

Missing wording (not written by me):
- A. The review finding for a hardcoded credential.
- B. The review result when there are no findings.
- C. Review headings. Proposed: title "Code review", one heading per area name from the spec, and "Suggested code".

## 5. Decisions for PM

1. Import allow list instead of only a block list. Stricter; some harmless scripts are refused. OK?
2. Ban `evaluate` and `fetch` entirely in v0. OK?
3. Credentials must come from environment variables even in negative tests (a fixed wrong password is rejected). OK?
4. Unowned-target rule as described in section 2. OK?
5. Safe option: fills "Write a Playwright script that " for script refusals and "Review this script: " for too long. OK?
6. A review keeps only the first line of the request as the saved prompt. OK?
7. Loop limit 100. OK?

## 6. Limits of this design

- The scan is pattern matching, not a parser. Obfuscated code can get through; the header tells the user to review it.
- Script and review detection needs the words above; other phrasings are plain chat replies, outside the scan.
- The original pasted script stays in the on-screen chat and in Recent chats as typed.
- Not verifiable here: a real model's script quality and how often the scan refuses its output.

## 7. Approval and changes (relayed by PM, 22 Dec 2026)

Plan and the seven decisions of section 5 approved. Two scan fixes added and done: Python `os` only reads environment variables; Java and C# process classes are rejected by full name. Approved wording is in the spec file. v0.1 note for the result note: a pasted password stays in Recent chats as typed.
