# SPEC-006 plan: Chat engine

Status: plan for PM review. No code written.

## Approach

1. **Rust `chat` module** (`src-tauri/src/chat/`): `modes.rs` (per-mode short system prompt, tool allowlist = empty in this spec, fixed text; user text always sent as delimited data), `context.rs` (trim to usable context, keeps most recent part, returns `trimmed: bool`), `client.rs` (blocking HTTP/1.1 over loopback `TcpStream` to `llama-server` `/v1/chat/completions`, `stream: true`, bearer token; SSE parser; cancel flag checked between chunks, closing the socket on Stop), `validate.rs` (output skeleton: strip control chars, size cap; UI still escapes with `textContent`).
2. **IPC commands** (deny-by-default permissions, same pattern as SPEC-005): `chat_send(mode, messages)` returns a stream id, tokens pushed as Tauri events (`chat://token`, `chat://done`, `chat://error`); `chat_stop(id)`; Resume = new `chat_send` with the partial reply as an assistant prefix, so no server state.
3. **Supervision** (`sidecar.rs` + new `supervisor.rs`): health check every few seconds, on failure restart up to 3 times in 5 minutes with growing delay, then stay in "recovering" (frozen "Something went wrong. Qaebo is recovering." entry) until the user retries. No unbounded loops. Restart reuses the ready model from SPEC-003.
4. **UI** (`chat.ts`, new `chatapi.ts`): replace `mockReply` + `stream()` with the real event stream, same caret, same Send/Stop/Resume buttons, same Copy-but-no-Save for stopped replies. Plain browser (no Tauri) keeps the canned replies so the prototype and UI tests still work. Error cards use the existing frozen entries (server stopped, out of memory, formatting failed, busy). Trim notice uses the frozen `long` line. No new strings, no new screens.
5. **Privacy:** log codes and counts only. No prompt or reply text in any log or error.
6. **Tests (TDD):** extend `llama_stub` with `/v1/chat/completions` (SSE tokens, slow mode for Stop, 401 without token, forced crash). Unit tests for trim, SSE parser, modes. Integration: send, stop, resume, kill server and see restart within limit, restart limit reached, wrong token rejected, non-loopback bind not possible. UI logic tests for the stream state machine. Real-binary integration test only when a test GGUF is approved (not available now: reported as not verified).

## Chat save (the SPEC-005 limit)

Today the open chat is saved only when it moves to History (New chat). With a real engine, a crash or kill during a long reply would lose the whole chat. **Recommendation: save per message, in this spec.** After each finished or stopped reply, and after each user message, the UI calls the existing `chat_save` (already writes through SQLite with an id; no new command). A partial reply is saved as stopped, so Resume still works after restart is not promised (stays out of scope). This removes the SPEC-005 limit. Cost: a small change in `chat.ts` and one test. Needs PM yes.

## Questions for PM

1. Save per message as above? (recommended: yes)
2. Usable context size: the stub and `llama-server` default is the model's context. I propose a fixed `--ctx-size 4096` for v0, trim to ~3000 tokens of input, counting tokens as characters / 4 (no tokenizer crate). OK?
3. Max reply length: cap `n_predict` at 1024 for v0. OK?
4. No new crate planned (std TCP + existing `serde_json`). If a crate is needed it comes to PM first.

## Cannot be verified now

Real model end to end (Q10, no test GGUF), real out-of-memory, real server crash on real model, CI time. Will be listed in the result note.
