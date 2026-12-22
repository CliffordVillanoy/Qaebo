# SPEC-010 plan: guided flows (question card engine, urgent change, bug ticket)

Status: PLAN, waiting for PM OK and the decisions in section 9. Branch `spec-010-guided-flows` (off main e7925eb). No code yet. No new crate, no new npm dependency.

## 1. What exists today (prototype, frozen)

Both flows already run in the browser prototype with canned content: the question card, the progress hint, the urgent result card, the bug ticket card, Copy ticket, Save, Back, Skip, Esc ("Stopped."). The flow state lives in `chat.ts` (`this.flow`), the answers feed `makeCard` (urgent, built from fixed pools of canned checks) and `makeTicket` (bug, deterministic summary line). The question texts, chips, hints, labels and the card words are the frozen copy in `urgent.ts` and `bug.ts`. SPEC-010 moves the state and the result generation into the Rust core and the model; the screens stay.

## 2. Flow definitions (PRD 8.3, FR-62, FR-63, FR-68, plus the prototype copy that covers each card)

Urgent change (Plan mode, FR-62), 3 questions, all skippable, up to 4 chips plus typed answer:
1. "How much time do you have?" chips 1 hour / 3 hours / 1 day / Other
2. "What does the change touch?" chips Sign-in / Payments / Data / Other
3. "Is this going out today?" chips Yes / Not sure
Intro line "Got it. I have 3 quick questions. You can skip any of them.", progress hint "Ranking risks…". Note: the PRD names the third question as "what else is missing"; the prototype (frozen) asks "Is this going out today?". I use the prototype.

Bug ticket (any mode, FR-68), up to 9 questions, all skippable, in this order, with the frozen texts from `bug.ts`: platform (Web/Mobile/API/Database), frontend or backend (asked only for Web and Mobile), environment (Dev/Test/UAT or Staging/Production), build or version (typed), severity (Critical/High/Medium/Low, with hints), priority (Highest/High/Medium/Low, with hints), test steps (multi-line), expected result, actual result. Intro "Got it. I will ask a few quick questions so the ticket is ready for Jira. You can skip any of them.", progress "Writing the ticket…".

Missing copy: none found so far. Every question, chip, hint, label, badge and progress line already exists in the prototype. If I find a gap while coding I list it for Brainstorm and do not invent text.

## 3. Question card engine (FR-63), in Rust

New `app/src-tauri/src/flow/`:
- `defs.rs`: one definition format (ordered questions, up to 4 chips, optional hints, typed-answer option with `single` or multi-line, skippable) and the two flows above. The bug flow's question list depends on the platform answer.
- `state.rs`: `FlowState { kind, topic, answers: Vec<Option<String>>, step }` with `answer(value)`, `skip()`, `back()`, `cancel()`. Back keeps answers. Answers are clamped (1,000 characters, steps 4,000; control characters removed). One flow at a time.
- IPC commands (all listed in `build.rs` and `capabilities/default.json`): `flow_start(kind, topic)`, `flow_answer(value | null)` (null = Skip), `flow_back`, `flow_cancel`, `flow_finish` (starts the model call and returns a run id; the UI polls it with the existing `chat_poll` and stops it with `chat_stop`). Each of the first four returns the view the UI draws: question number and total, text, chips, hints, typed-answer settings, the answer already stored for this step, and `ready: true` after the last answer.
- The UI keeps only what is on screen (which row is highlighted, text being typed); keys 1 to 4 and Up/Down stay in the existing UI.

## 4. Urgent-change result (FR-62)

- Prompt: change description (the user's message) and the three answers, each inside `<user_text>` delimiters, plus the schema in words and a JSON-schema `response_format` (same mechanism as SPEC-009). The model returns `summary`, `impacted[]`, `items[]` (each `text`, `mins` 5 to 60, `risk` high/medium/low; 4 to 10 items) and `not_covered[]`.
- The core, not the model, decides what depends on the time answer: it sorts the items by risk and splits them into Must do and Can defer with the prototype's rule (1 hour gives 2 must-do, 3 hours or skipped or other gives 3, 1 day gives 4); it computes the time-boxed plan ranges and the closing "Write up results and tell the team" step, and it writes the assumption lines from the answers using the prototype's sentences (skipped answers become stated assumptions). The risk reason shown per item is the frozen generic line per risk. So the Must-do count and the plan times are deterministic and testable.
- Validation as SPEC-009 (strict JSON, enums, counts, 400 characters per string, control characters out, `&`, `<`, `>`, `[`, `]` escaped). Invalid or cut-off output gives the existing `format` error and nothing is saved ("Try again" re-runs `flow_finish` with the stored answers).
- The card JSON is sent to the UI in the poll text; the UI builds the existing card from it. Save and Copy stay the UI functions as built (category Urgent test items).

## 5. Bug ticket result (FR-68)

- Everything except the Summary comes from the user's answers, copied by the core: platform line ("Web · Frontend"), environment, build, severity, priority, steps (numbered by the core if the user did not number them), expected, actual. A skipped field reads "Not provided". The model cannot add or change facts because it is not asked for them.
- The model drafts only the Summary line, from the answers inside `<user_text>`. The validator enforces the FR-68 rule: one line, form Area – what went wrong – condition (en dash or the prototype's hyphen), 80 characters target with a hard limit of 100, no cause words (because, caused by, due to, probably), no fix words (should, fix, needs to), none of the vague words (broken, not working), no HTML or Markdown link.
- If the draft fails the rule, or the model output is invalid or cut off, the core uses the FR-68 fallbacks without an error: first sentence of the actual result, then of the expected result, then "Bug in <platform>" (the prototype's `summaryLine` logic moves into the core). The user can always edit the Summary in place (existing UI).
- Copy ticket and Save stay the UI functions as built (Artifacts › Bug tickets).

## 6. Triggers

Today: `BUG_RE` (bug ticket, bug report, defect, write up this bug) in any mode; the urgent flow starts in Plan mode on the words urgent, hotfix, last-minute, change; the prototype also has the menu entry (Q24, accepted for v0). I keep these keyword triggers, unchanged, as the deterministic path. The model-decided trigger (FR-68, "the model decides") is not built in this spec, see decision 1.

## 7. Stub (`llama_stub.rs`)

Canned valid urgent JSON (8 items, mixed risks) and a canned bug summary JSON, chosen by the schema name in the system prompt, plus switches in the answers: BADSCHEMA, WRONGTYPE, BADENUM, OVERSIZE, PROSE, TRUNCATED, HOSTILE (as SPEC-009), and for the summary BADSUMMARY (vague word, cause guess, too long, no separator) to exercise the fallback.

## 8. Tests

- Flow state (Rust): start, answer, skip, back keeps answers, cancel, the bug branching (layer skipped for API and Database), clamping, one flow at a time, wrong order calls.
- Validators: urgent (valid, missing, wrong type, enum, counts, escaping, hostile), Must/Defer split per time answer, plan times, assumptions for skipped answers; bug summary rule (each banned class, length, separator, fallbacks 1 to 3), "Not provided", numbered steps.
- Integration against the stub: both flows start to finish, invalid and truncated urgent output gives `format` and no result, bad summary uses the fallback, Stop mid-generation, hostile answers inert, no answers or ticket text in logs.
- UI unit and E2E (SPEC-008 mocked IPC): urgent flow question card to result card (Must-do count follows the time answer), Skip, Back keeps answers, Esc shows "Stopped.", Stop during the progress hint, the format card and Try again, the bug flow through 9 questions with Skip on each, field order, "Not provided", Copy ticket text, Save lists it, hostile answer shown as text.
- Local gates before reporting: cargo fmt, clippy `-D warnings`, cargo test, lint, format:check, typecheck, unit, e2e, npm and cargo audit.

## 9. Decisions for PM

1. Model-decided trigger: I recommend not building it in this spec. It costs one extra model call before every message that did not match a keyword (seconds on a CPU) and a 1.5B model will misfire; the keyword path plus the menu entry already cover the flows. Revisit when a real model benchmark exists.
2. Bug Summary that fails the rule uses the FR-68 fallback silently instead of showing the retry error (the other fields are the user's own text, so nothing invented is saved). The urgent result still shows the retry error on invalid output. OK?
3. Urgent result: the model only proposes ranked checks; the core splits Must/Defer by the time answer, computes plan times and writes the assumptions. The per-item "reason" is the frozen generic line per risk, not model text. OK?
4. Browser prototype mode (no desktop app) keeps the canned local flows exactly as today; the core path is used only when the chat engine is available. OK?
5. The third urgent question follows the prototype, not the PRD wording ("what else is missing"). OK?
6. Five new IPC commands, all deny-by-default permissions added to `build.rs` and `capabilities`. OK?

## 10. Not verifiable by me

Real-model behaviour (valid JSON from the 1.5B and 4B models, summary quality, how often a retry is needed, token counts) and the bundled llama-server's grammar handling: need Q10 and a test GGUF. Real-app click-through only if I rebuild the shell with the stub; Linux E2E and Rust tests are covered by CI on the PR.
