# SPEC-010: Guided flows (question card engine, urgent-change flow, bug ticket)

Status: GO (owner, PM chat, 21 Dec 2026: "Yes, approve SPEC-010 and send it"). Sent to the coding chat on 21 Dec 2026. Coding chat: Project Senior Full-Stack Dev. Depends on SPEC-006 (chat engine), SPEC-009 (schema validator and artifact save). Real-model checks wait for Q10 and an approved test GGUF.

## Main goal

Make the two multi-step flows work for real: the urgent-change flow in Plan mode (FR-62) and the bug ticket (FR-68), both driven by one reusable clarifying question card engine (FR-63). The prototype screens stay as built; the Rust core now runs the flow state, collects answers, calls the model with the answers as delimited data, validates the result and saves it.

## Details

- **Languages:** Rust (flow state machine, question definitions, schemas, validators, mode controller hooks); TypeScript (connect the existing question card and result cards to real flow commands, no redesign).
- **Requirements covered:** FR-62, FR-63, FR-68; FR-35 (Save and Copy); FR-83 and FR-86 as far as saving into Artifacts and Bug tickets goes; PRD 8.3 (urgent-change flow) and 12 (safety).
- **Question card engine (FR-63):**
  - One flow definition format in Rust: ordered questions, up to 4 suggested answers, optional typed answer, skippable, Back keeps answers, Esc cancels with "Stopped.".
  - The core owns the state (question number, answers, skipped items); the UI renders it. Skipped or unanswered items become stated assumptions in the final result.
  - Keyboard behaviour (keys 1 to 4, Up and Down) stays in the existing UI.
- **Urgent-change flow (FR-62, PRD 8.3):**
  - Up to 3 short questions (time available, affected area, and what else is missing), then a progress hint ("Ranking risks…") with Stop available at any time.
  - Result card: Must do and Can defer lists, tick boxes, risk badges (symbol, word, colour). The Must-do count depends on the time available.
  - The model returns structured output; the validator checks it; failures show the existing "formatting failed" error entry with a retry. Nothing is saved silently.
- **Bug ticket (FR-68):**
  - Available from any mode. Trigger: the model decides from the request, with the menu fallback the prototype has (Q24). Keep the keyword trigger as a deterministic fallback.
  - Up to 9 skippable questions in the order given in FR-68 (platform, frontend or backend, environment, build or version, severity, priority, test steps, expected result, actual result).
  - Result card in Jira field order with an editable Summary, "Not provided" for skipped fields, severity badge, and the "Attach before filing" checklist.
  - Summary rule from FR-68: *Area – what went wrong – condition*, about 80 characters, no cause guesses, no proposed fix, and the fallbacks listed there. The model must not invent facts the user did not give.
  - Copy ticket puts plain text in field order on the clipboard only on user action; Save stores it under Artifacts › Bug tickets through the SPEC-005 store. Nothing is sent anywhere.
- **Safety (PRD 12):** all answers and typed text are delimited data, never instructions; output is escaped; no script or HTML runs; typed content follows the content policy skeleton from SPEC-006 (full policy is M5).
- **Privacy:** no answers or ticket text in logs.
- **Models:** tests use the stub extended with canned flow results, plus malformed and partial cases. A real-model check needs an approved small test GGUF (Q10).
- **Storage rule:** all files stay under `D:\Project Agent\Qaebo`; Rust in `D:\Rust` is the only exception. No new crate without PM OK; no new strings or screens (frozen Copy deck and UI).

Skills/plugins: ponytail:ponytail; superpowers:test-driven-development; agent-skills:security-and-hardening; agent-skills:incremental-implementation; agent-skills:api-and-interface-design.

Language: Rust, TypeScript.

## Expected output

1. A reusable flow engine in Rust with flow definitions for urgent change and bug ticket, and IPC commands to start, answer, skip, go back, cancel and finish a flow.
2. The prototype question card and result cards wired to those commands, no visual change.
3. Validators for the urgent-change result and the bug ticket, including the Summary rule and the "Not provided" rule.
4. Tests: flow state tests (skip, back, cancel, Esc), validator unit tests, hostile-text tests, integration tests against the extended stub, save and copy tests.
5. Result note in `docs/` with what is built, what the stub covers and what is not verified with a real model.

## Definition of done

- The urgent-change flow runs from question card to result card with Stop available throughout; the Must-do count follows the time answer.
- The bug ticket flow runs through all 9 questions with Skip on each, and the result card matches the Jira field order; Copy ticket and Save work.
- Skipped answers appear as "Not provided" (bug ticket) or stated assumptions (urgent change).
- Invalid model output is never saved; the retry error shows; nothing crashes.
- Hostile text in an answer cannot change the schema or run as HTML or script.
- No answers or ticket text in logs.
- `cargo test`, clippy and UI tests green locally and in CI (Linux and Windows jobs).

## Out of scope

- Test data (FR-51), Playwright script generation and review (FR-53 to FR-55), emails (FR-67), chat shortcuts for Task and Note (FR-65, FR-66), open-a-tool (FR-70 to FR-75): later specs.
- Full content policy and prompt-injection corpus (M5).
- Tracker integration of any kind (the product stays offline).
- Real-model quality and speed tuning (benchmark spec).
- Any new screen, string or visual change; refinement items go to v0.1.
