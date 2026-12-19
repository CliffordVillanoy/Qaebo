# SPEC-006 result note: Chat engine

Status: built and tested against the stub llama-server. Not committed. The real model was not available, so real-server end to end is NOT verified.

## What was built

- Rust `src-tauri/src/chat/`: `modes.rs` (short system prompt per mode, empty tool allowlist, user text delimited in `<user_text>` tags the user cannot close), `context.rs` (limits and trimming), `stream.rs` (loopback HTTP client, chunked server-sent events, cancel, output clean-up), `engine.rs` (one reply at a time, buffer, poll, stop), `supervisor.rs` (health check and limited restart), `commands.rs` (five IPC commands).
- IPC: `chat_send`, `chat_poll`, `chat_stop`, `chat_health`, `chat_restart` (listed in `build.rs` and the capability file). Resume is a new send whose last turn is the part already shown.
- The app now starts the AI model chosen last time at launch (`start_active`). Before this nothing started it after a restart of the app, so chat could not have worked. While it loads, a send waits (up to 3 min) instead of failing.
- Server started with `--ctx-size 4096`. Token stays in `LLAMA_API_KEY`, loopback only, bearer token required on `/v1/*` (checked by tests).
- UI: `chatapi.ts`, and `chat.ts` wired to the real stream with the same caret, Send/Stop/Resume, Copy-only for stopped replies. Plain browser keeps the canned replies. No new string, no new screen.
- Save per message: the open chat is saved through the existing `chat_save` after each user message and each finished or stopped reply, and it keeps its row when moved to History. The SPEC-005 limit "open chat not saved until New chat" is gone (question-card flows are saved at the next message).
- Restart button on the "Qaebo stopped answering" card now calls the real restart.

## Provisional constants (one place: `chat/context.rs`, `chat/supervisor.rs`)

ctx 4096, input budget 3000 tokens (characters / 4), reply cap 1024 tokens, health check every 3 s, restart after 2 missed checks, at most 3 restarts in 5 min, then the "stopped answering" card until the user presses Restart. Tune after real-model tests.

## Behaviour

- Trim: oldest turns go first; a single huge message keeps its most recent part. The frozen nudge "That is a lot. I used the most recent part." shows every time something was left out.
- Reply cap reached: ends as a stopped answer (Copy, Resume), not an error.
- Errors use the frozen entries: server stopped/connection lost -> `brain`, bad reply shape -> `format`, out of memory -> `ram`, recovering banner -> `wrong`. "Busy" has no frozen chat entry; the UI blocks a second send, and an engine busy answer is shown as `brain`.
- Logs: only codes and character counts (`chat reply N ended: done (123 characters)`). No prompt, reply or token.

## Checks

`cargo fmt --check`, `clippy --all-targets -D warnings`, `cargo test` (lib 82, chat 10, download 6, manager 12, sidecar 4, storage_kill 3) and `npm test` (28) all pass. No new crate. `cargo audit` was started again (no dependency changed since SPEC-005).

Real app + stub server (clicked through): streamed reply with Save and Copy; killing the server -> restarted within about 10 s and the next message worked; Stop keeps the text, shows Copy only and a Resume button; Resume continues the text; chat saved in SQLite after the first message, before New chat.

## Not verified / not clicked through

- Real `llama-server` with a real GGUF (Q10): streaming, Resume with a trailing assistant message (the stub honours it; the real server's behaviour must be checked), `--ctx-size`, real out-of-memory text, speed, trim numbers.
- Real-app click: the trim nudge, the cap (`LONGREPLY`), `format` and `ram` cards, the Restart button on the error card, the "recovering" banner (it can be shorter than the 3 s UI poll), Plan and Note mode in the app (covered by Rust tests only).
- Integration test with the real binary and a test model (waits for an approved GGUF). CI time not measured.
- A killed server during the very first token wait of a real model; no memory-pressure test.

## Known limits

- Resume continues from the text shown; text the model wrote after the Stop press is dropped.
- Token counts are estimated (characters / 4).
- A restart while the user switches models at the same moment is not guarded (small race).
- Test data: `work\chat-test` (stub model folder) can be deleted by the owner.
