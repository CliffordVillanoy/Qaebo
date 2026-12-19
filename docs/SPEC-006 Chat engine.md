# SPEC-006: Chat engine (real replies through llama-server)

Status: APPROVED by the owner (PM chat, 20 Dec 2026), queued last. Not started until PM sends it. Coding chat: Project Senior Full-Stack Dev. Depends on SPEC-003 (a ready AI model) and SPEC-005 (chat storage).

## Main goal

Replace the prototype's canned replies with real streamed replies from the bundled `llama-server`, through a mode controller in the Rust core, so Test, Plan and Note mode chat works end to end with Send, Stop and Resume.

## Details

- **Languages:** Rust (mode controller, request to `llama-server`, streaming, output validation); TypeScript (wire the existing chat UI to the real stream, no redesign).
- **Requirements covered:** FR-30, FR-31 (streaming, Stop, Resume), FR-33 (trim long input and say so), FR-34 (escaped output, no script execution), FR-35 (Save and Copy), FR-41 (modes), PRD 14.2 (data flow) and M2.
- **Data flow (PRD 14.2):** UI, validated IPC command, mode controller (select prompt, schema and allowlist), `llama-server` on loopback with a token, structured response, output validator, UI render (escaped).
- **Server:** the real `llama-server` b13468 (CPU build, MIT) from `tools\llama\bin`; loopback only; token in `LLAMA_API_KEY`; the token is enforced on `/v1/*` endpoints, since `/health` is open by design.
- **Streaming (FR-31):** steady rate with a caret; Send becomes Stop while generating and Resume after Stop; a stopped reply keeps Copy but not Save.
- **Context (FR-33):** when input exceeds the usable context, trim safely, tell the user in one line what was used, never fail silently ("That is a lot. I used the most recent part." nudge, frozen wording).
- **Modes (FR-41):** per-mode system prompt and tool allowlist; keep prompts short. In this spec only plain chat answers, the question cards are not rebuilt. Structured artifact schemas (FR-50 and later) are separate specs.
- **Safety (PRD 12):** all user and external text is delimited data, never instructions; a fixed system prompt; destructive actions stay reversible or confirmed. Phase 1 input and output policy checks are a skeleton only here; the full content policy is M5.
- **Errors:** use the 16 frozen error entries (Copy deck) for server stopped, out of memory, formatting failed, busy. Supervise the sidecar: health check, auto-restart with limits, safe "Qaebo is recovering" state, no unbounded retries.
- **Privacy:** no prompts or replies in logs.
- **Models:** needs a ready AI model from SPEC-003; real GGUF files need the owner's approval to download, so tests use a small approved test file or the stub.
- **Storage rule:** all files stay under `D:\Project Agent\Qaebo`; Rust in `D:\Rust` is the only exception.

Skills/plugins: ponytail:ponytail; superpowers:test-driven-development; agent-skills:security-and-hardening; agent-skills:debugging-and-error-recovery; agent-skills:incremental-implementation.

Language: Rust, TypeScript.

## Expected output

1. Rust mode controller and a client for `llama-server` with streaming, cancel and resume.
2. The prototype chat wired to real streaming replies, no visual change.
3. Sidecar supervision with health check, limited auto-restart and the recovering state.
4. Tests: a `llama-server` stub for unit tests, plus an integration test with the real binary when a test model is approved.
5. Result note in `docs/`.

## Definition of done

- A message in Test, Plan and Note mode returns a streamed reply from the real server.
- Stop and Resume work; a stopped reply has Copy but not Save.
- Long input is trimmed with the one-line notice.
- Output is escaped; no HTML or script runs.
- Killing `llama-server` shows the error card and the sidecar restarts within the limit.
- Only loopback connections; token enforced on `/v1/*`.
- No prompts or replies in logs.
- `cargo test`, clippy and UI tests green locally and in CI.

## Out of scope

- Structured artifact schemas, urgent-change flow, bug ticket, test data, scripts (separate specs).
- Dictation and speech engine.
- Full content policy and prompt-injection corpus (M5).
- GPU build and performance tuning (benchmark spec).
- Web search and file import (v0.2).
