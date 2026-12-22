# SPEC-010 result note: Guided flows

Status: coded on branch `spec-010-guided-flows`, nothing committed. Waiting for the owner's go.

## What was built

- **Core (`app/src-tauri/src/flow/`)**: one question-card engine for both flows. `FlowState` keeps the answers, the current question, Skip and Back; typed answers are cleaned (control characters removed, 1,000 characters, steps 4,000, one line except steps/expected/actual). Frontend/backend is only asked for Web and Mobile and its answer is dropped when the platform changes to API or Database.
- **Urgent flow (FR-62)**: the model only proposes ranked checks (JSON, schema checked). The core sorts by risk, splits Must do / Can defer by the time answer (1 hour 2, 1 day 4, else 3, always at least one deferred), builds the time-boxed plan, the assumptions and the basis line. Invalid or cut-off output gives the existing `format` error and Try again.
- **Bug flow (FR-68)**: the model writes only the one-line summary. The core checks it against the FR-68 rule (area – what – condition, no cause, no fix, nothing vague, at most 100 characters) and falls back silently: first sentence of the actual result, then of the expected result, then "Bug in <platform>". All other fields come from the answers; skipped fields are left out and shown as "Not provided".
- **Engine**: `ChatEngine::send_flow` with a per-reply `Finish` check; `accept_cut` lets the bug flow use its fallback when the reply is cut at the length cap. Plain chat and SPEC-009 artifacts use the same path unchanged.
- **IPC**: five new commands `flow_start`, `flow_answer`, `flow_back`, `flow_cancel`, `flow_finish`, deny by default (`build.rs`, `capabilities/default.json`). The reply is polled with the existing `chat_poll` / `chat_stop`.
- **UI**: in the desktop app the chat draws the question the core returns and polls the result card or ticket. In a plain browser the canned prototype flows stay as they were. No new strings, screens or styles; every question, chip and hint is checked against the frozen prototype copy by a Rust test.

## Checks run (local)

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`: clean.
- `cargo test`: lib 112 (17 new flow tests), chat integration 21 (5 new), all other suites pass.
- UI: ESLint, Prettier check, `tsc`, unit tests, `npm audit` (0), E2E 28 (9 new in `e2e/flows.spec.ts`), three runs in a row all green.
- New tests cover: Must count by time answer, risk order, plan rows, assumptions for skipped answers, every invalid-output switch (format error, nothing shown), every bug fallback step in order, hostile text in answers and in model output, Stop, Esc, Try again, Back keeping answers, API skipping the layer question, all questions skipped.

## Not checked

- Real model and real llama-server (no approved test GGUF yet, Q10): only the stub was used, so the bundled server's `json_schema` grammar behaviour for these two schemas is unverified.
- Real-app click-through of the two flows in the built desktop app.
- CI on Linux/Windows for this branch (not pushed).

## For the PM / Brainstorm (v0.1 candidates, no change made)

- Model-decided trigger: flows still start from the existing keyword rules (bug words; Plan mode with urgent/hotfix/change) as decided.
- Model text in the urgent card is escaped like SPEC-009, so `&lt;` can show literally.
- Provisional limits (4 to 10 checks, 5 to 60 minutes each, 6 impacted areas, 6 not-covered lines) to tune after real-model tests.
