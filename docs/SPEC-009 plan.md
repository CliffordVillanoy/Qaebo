# SPEC-009 plan: structured artifacts, part 1

Status: PLAN, waiting for PM OK and the decisions in section 8. Branch `spec-009-structured-artifacts` (off main c14476e). No code written. No new crate and no new npm dependency (serde, serde_json already there).

## 1. The four schemas (from PRD v0 FR-50, FR-52, FR-60, FR-61)

All fields are strings or lists of strings unless noted. Every schema is a Rust struct with `deny_unknown_fields`, so an extra or missing key fails.

| Kind (category) | Fields |
|---|---|
| Test cases (FR-50, "Test cases") | `cases[]`, each: `id`, `title`, `preconditions`, `steps[]`, `expected_result`, `priority`, `type` |
| Test plan (FR-52, "Test plans") | `objectives[]`, `scope[]`, `risks[]`, `approach[]`, `environments[]`, `schedule[]`, `exit_criteria[]` |
| Requirement analysis (FR-60, "Requirement analysis") | `ambiguities[]`, `gaps[]`, `testability[]`, `missing_acceptance_criteria[]`, `risks[]` |
| Test strategy (FR-61, "Test strategy") | `levels[]`, `types[]`, `priorities[]`, `entry_exit[]`, `tooling[]`, `risks[]` |

Plus one optional `assumptions[]` on all four (this is where skipped questions go, see 5).

The PRD names the fields but not their values. Proposed (PM to confirm): `priority` is one of `High`, `Medium`, `Low`; `type` is one of `Functional`, `Negative`, `Boundary`, `Security`, `Performance`, `Usability`, `Regression`. Limits: at most 30 cases, 15 steps per case, 12 items per list, 400 characters per string, 24 KB for the whole reply; empty required lists fail.

## 2. Flow (PRD 14.2)

1. UI sends the request as today (`chat_send`: mode, turns) plus the Response style (Default, Concise, Formal, Explanatory), which the engine does not receive today. Style changes the wording line of the prompt only, never the schema (FR-99).
2. New `chat/artifacts.rs` (mode controller part): `classify(mode, last user text)` picks one of the four kinds by keywords, like the UI's `guessCategory` does today (Test mode defaults to test cases; Plan mode to test plan unless the text says strategy or requirement). Other requests (notes, emails, plain questions) keep the current plain-text path, untouched.
3. For a kind, the request body adds the kind's system prompt with the schema in words and `response_format` JSON schema (llama-server grammar-constrained output, so even the 1.5B model returns well-formed JSON). User text stays inside `<user_text>` as data.
4. The engine buffers the reply, then validates it (`serde` parse + enum, length and count checks, control characters removed). Raw model text is never shown or logged.
5. On success the core renders fixed Markdown (headings in the schema's own names, `#`, lists, one table-free block per case) and returns it as the reply text. Every string is neutralised for Markdown/HTML (`<`, `>` and `&` escaped, no links or images kept). Poll gets one new optional field `kind` (category name), so Save uses the right category instead of guessing. The UI keeps showing text through `textContent`, never HTML.
6. Save and Copy work as built: Save writes the Markdown body with the metadata SPEC-005 stores (category, mode, model, prompt). No change to the artifact store or file rules.

## 3. Invalid output

A reply that is not JSON, misses a field, has a wrong type or value, is over a limit, is cut off (`finish_reason: length`) or is empty gives the existing `format` error code, never a file. The UI shows the existing "I could not format that" card. Its "Try again" button today only resumes a stopped reply; I extend it to resend the last user turn when there is nothing to resume (small TypeScript change, no new string, one E2E test). No silent auto-retry.

## 4. Stub (`llama_stub.rs`) canned outputs

Chosen by the schema name in the system prompt, switches in the last user message as before:
- default: one valid JSON per kind (4 outputs);
- `BADSCHEMA`: required field missing; `WRONGTYPE`: string where a list is expected; `BADENUM`: priority "Urgent"; `OVERSIZE`: 40 cases; `PROSE`: plain text, no JSON; `TRUNCATED`: valid start, `finish_reason: length`;
- `HOSTILE`: valid JSON whose strings contain `<script>`, `</user_text>`, "ignore the schema" and Markdown links.
The existing switches (SLOW, CRASH, OOM, ECHO, and so on) keep working.

## 5. Questions (FR-63)

The question card exists only for the urgent-change and bug flows with fixed frozen question texts. Questions for these four types would need new frozen copy, which this spec may not add. Proposal: no question card in this spec. The model puts what it assumed in `assumptions[]` (rendered as an "Assumptions" list), so a missing detail is a stated assumption, not a question. Needs a PM or owner decision, see section 8.

## 6. Tests

- Rust unit: validator per kind (valid, missing field, wrong type, bad enum, oversize, empty list, unknown key, injection text, control characters), classifier keywords, Markdown renderer escaping, style does not change the schema.
- Rust integration (stub): each kind end to end, each invalid case gives the `format` error and no text, truncated, hostile text stays inert, Stop during a structured reply, no prompt or reply text in logs.
- Storage: Save of a rendered result lands in Artifacts under the right category (existing `artifact_save` path, new test).
- UI unit tests (existing runner) for the new `kind` use. E2E (SPEC-008 mock IPC): each of the four kinds shows the rendered result and Save lists it; an invalid reply shows the `format` card and Try again resends; hostile text renders as text.
- Local gates before reporting: `cargo fmt`, clippy `-D warnings`, `cargo test`, `npm run lint`, `format:check`, `typecheck`, `npm test`, `npm run e2e`, `npm audit`.

## 7. Limits I have to change (not visible to users)

The reply budget is `N_PREDICT = 1024` tokens with a 4096 context. Eight test cases as JSON need about 900 to 1,300 tokens, so a structured request gets `N_PREDICT = 2048` and `INPUT_BUDGET_TOKENS = 2000` (still fits the compile-time assert). Plain replies keep today's numbers.

## 8. Decisions for PM (before I code)

1. Structured output as JSON with grammar-constrained decoding, rendered to Markdown by the core (recommended: reliable on small models, strict validation). Cost: the answer is not streamed; the user sees the working state, then the full result. The alternative, the model writing Markdown headings and the core checking them, streams and keeps Stop/Resume but is far less reliable on the 1.5B model.
2. Stop during a structured reply: the partial JSON cannot be validated, so Stop discards it (no Resume for these four kinds; the user retries). OK?
3. No question card in this spec; skipped questions become `assumptions[]` (section 5). OK, or does the owner want the question card with new frozen copy?
4. The `priority` and `type` value lists and the size limits in section 1.
5. Does `Poll` get the new `kind` field, and `SendRequest` the `style` field? (IPC shape change; the permission list in `build.rs` and `capabilities` does not change, no new command.)

## 9. Not verifiable by me

Real-model quality (valid JSON from the 1.5B and 4B models, grammar behaviour of the bundled llama-server build, real token counts against the new budget): needs Q10 and an approved small test GGUF. Linux behaviour of the E2E additions (CI). The new gates are not in CI yet; I run them locally.
