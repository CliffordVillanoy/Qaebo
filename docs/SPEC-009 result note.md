# SPEC-009 result note: structured artifacts, part 1

Status: code done in the checkout on branch `spec-009-structured-artifacts` (off main c14476e). Not committed (owner's go owed). No new Rust crate, no new npm dependency, no new screen, no change to the frozen Copy deck.

## What was built

Rust (`app/src-tauri/src/chat/`):
- `artifacts.rs` (new): the four schemas, the constants, `classify`, `validate_and_render`. All provisional v0 values are constants at the top of the file: `MAX_CASES` 30, `MAX_STEPS` 15, `MAX_ITEMS` 12, `MAX_TEXT_CHARS` 400, `MAX_REPLY_BYTES` 24 KB, `PRIORITIES` High/Medium/Low, `CASE_TYPES` Functional/Negative/Boundary/Security/Performance/Usability/Regression.
- `modes.rs`: `prompt_for(mode, kind, style)` and `request_body(mode, turns, kind, style)`. A structured request adds the schema in words to the system prompt and a JSON-schema `response_format` (grammar-constrained decoding). The style line (Concise, Formal, Explanatory) changes wording only; a test checks the schema part is identical for every style.
- `context.rs`: `STRUCTURED_N_PREDICT` 2048 and `STRUCTURED_INPUT_BUDGET_TOKENS` 2000 (compile-time assert that they fit the 4096 context). Plain replies keep 1024 and 3000.
- `engine.rs`: for a structured request the engine keeps the model's JSON apart, validates it when the reply ends, and only then makes the rendered Markdown available. Invalid, empty or cut-off (`finish_reason: length`) output gives the existing `format` error and no text. Stop discards the partial answer (`end: stopped`, empty text). `Poll` gets `kind` (the Artifacts category, sent on every poll of a structured reply). Logs still hold codes and counts only.
- `mod.rs`/`commands.rs`: `Style` enum; `SendRequest` gets `style` (optional, default `default`). No new command, so `build.rs` and `capabilities` are unchanged.

TypeScript (`app/ui/src/`): `chatapi.ts` (`style` in `send`, `kind` in `Poll`), `chat.ts` (see below). No screen, string or style change.

## Schemas as built (PRD FR-50, 52, 60, 61)

Every schema rejects unknown keys. An optional `assumptions` list is accepted on all four and rendered as an "Assumptions" section.

| Kind (Artifacts category) | Fields (all required, lists need at least one item) |
|---|---|
| Test cases | `cases[]` of `id`, `title`, `preconditions`, `steps[]`, `expected_result`, `priority`, `type` |
| Test plan (Test plans) | `objectives`, `scope`, `risks`, `approach`, `environments`, `schedule`, `exit_criteria` |
| Requirement analysis | `ambiguities`, `gaps`, `testability`, `missing_acceptance_criteria`, `risks` |
| Test strategy | `levels`, `types`, `priorities`, `entry_exit`, `tooling`, `risks` |

Rendering is fixed Markdown, one file per artifact through the existing Save path (SPEC-005 store, category folder, `.md`). Every string becomes one line of plain text: control characters become spaces, `&`, `<` and `>` are escaped to entities, `[` and `]` are backslash-escaped so no link, image or HTML survives. Saved files therefore show `&lt;` for a typed `<`; the in-app view shows the text as it is stored (see v0.1 items).

## Flow and decisions that deviate from the plan text

- Which request becomes an artifact: only explicit wording (test strategy, requirement plus analyse/review/ambiguity/gaps/testability, test plan or "plan my test", test case). The plan said Test mode would default to test cases and Plan mode to a test plan; I did not do that, because a plain question such as "what is boundary testing?" would turn into an artifact. Note mode and any text containing "email" never become artifacts. A Resume (trailing assistant turn) is never an artifact.
- No question card for these four kinds (PM decision 3); a skipped detail is a stated assumption.
- UI (`chat.ts`): the engine's `kind` makes the result appear whole (no typewriter), the message uses the existing working indicator while the model writes, Save files it under `kind` instead of the keyword guess, Stop shows the existing "Stopped." wording with no Resume, a failed structured reply is removed and the existing "I could not format that" card's "Try again" now resends the last user turn when there is nothing to resume.
- The Response style (Settings) is now sent with every request (it was not before); it also adds one wording line to plain replies.

## What the stub covers (`llama_stub.rs`)

Valid canned JSON for each of the four kinds (picked from the schema name in the system prompt), and switches in the last user message: `BADSCHEMA` (field missing), `WRONGTYPE`, `BADENUM`, `OVERSIZE` (40 cases or 500-character strings), `PROSE` (no JSON), `TRUNCATED` (valid start, cut at the cap), `HOSTILE` (script tags, a Markdown link, `</user_text>`, "ignore the schema"). The old switches (SLOW, CRASH, OOM, ECHO, BADJSON, LONGREPLY) still work.

## Tests

- Rust lib 95 (new: validator valid/missing/wrong type/unknown key/not JSON/bad enum/oversize/empty list/hostile text, classifier, prompt and schema, request body per style, save of the four rendered results under their category), integration `tests/chat.rs` 16 (new: four kinds end to end, plain request is no artifact, every invalid switch gives `format` and no text, hostile text inert, Stop discards, same result for every style).
- UI unit 28 (chat api test updated for `style`), E2E 19 (new `structured.spec.ts`, 8 tests: the four kinds show whole and Save files each under its category, style is sent, invalid output shows the format card and Try again resends, Stop shows "Stopped." with no Resume, markup in a result is shown as text and never runs). A deliberate break (the Stop discard removed) failed the E2E test once; reverted. E2E repeated 5 times: 95/95.
- Gates run locally: `cargo fmt --check`, clippy `-D warnings`, `cargo test`, `npm run lint`, `format:check`, `typecheck`, `npm test`, `npm run e2e`, `npm audit` (0). `cargo audit`: 0 vulnerabilities in 476 crates, the same 3 allowed (unmaintained) warnings as before; no crate was added.

## Wording that shows up in saved artifacts (not in the frozen Copy deck, for Brainstorm, v0.1)

The core writes these labels into the Markdown: the four titles (same as the category names), "Priority", "Type", "Preconditions", "Steps", "Expected result", "Assumptions", and the section headings Objectives, Scope, Risks, Approach, Environments, Schedule, Exit criteria, Ambiguities, Gaps, Testability, Missing acceptance criteria, Levels, Types, Priorities, Entry and exit, Tooling. Also the value lists High/Medium/Low and the seven test types. They are shown as they are; the deck is not edited.

## v0.1 items to log

- FR-31 streaming does not apply to these four kinds (the result appears whole after validation). Log for Brainstorm.
- The chat shows saved Markdown as plain text, so `&lt;` appears literally in the chat view; render Markdown there in v0.1.
- Stop pressed in the first fraction of a second, before the first poll tells the UI the reply is structured, behaves like a plain stop (Resume offered on an empty answer). Rare; same as plain replies today.

## Not verified

- Real-model quality: whether the 1.5B and 4B models give valid JSON, how often "Try again" is needed, real token counts against the 2048/2000 budget. Needs Q10 and an approved small test GGUF.
- The bundled llama-server's handling of `response_format` with `json_schema` (grammar-constrained decoding). The schema only uses basic keywords (type, properties, required, items, enum, maxItems), but I have not run it against the real server.
- Linux behaviour of the E2E and Rust tests (CI Linux and Windows jobs); the new UI gates are not in CI yet, so I ran them locally.
- Real-app click-through (Tauri shell with the stub server) was not repeated for this spec: the IPC fields were checked by the integration tests and the mocked-IPC E2E only.
- A side note from running E2E locally: a run directly after a deliberate break failed once (same as in SPEC-008) when the previous run's output had been cut short with `head`; I believe the cut run leaves its web server alive, but I did not prove it. Normal runs are clean (5 repeats, 95/95).
