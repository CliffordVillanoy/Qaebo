# SPEC-008: UI quality gates in CI (TypeScript lint, strict type check, Playwright E2E)

Status: GO (owner, PM chat, 21 Dec 2026: "send spec-008"). Sent to the coding chat on 21 Dec 2026. Coding chat: Project Senior Full-Stack Dev (configs, tests). CI wiring: Project Dev Ops. Depends on SPEC-002 (CI), SPEC-006 (chat UI wired), SPEC-007 (merged first, to avoid two CI changes at once).

## Main goal

Close the CI items SPEC-002 left open for the UI: TypeScript lint and format, a strict type check, and Playwright end-to-end tests with mocked IPC, so a broken screen or a TypeScript mistake fails the pipeline before MVP exit. No change to what the user sees.

## Details

- **Languages:** TypeScript, JSON and YAML config; no Rust change expected.
- **Why now:** SPEC-002 result note lists three gaps: no ESLint/Prettier/`tsc` strict config in the repo, no Playwright E2E tests, no policy corpus. The policy corpus belongs to M5 (content policy) and stays out. The M0 spike items (multi-DPI, signed notification delivery) wait until after the MVP (owner), so they stay out too.
- **Lint and type check:**
  - ESLint with a recommended TypeScript rule set, Prettier for format, `tsc --noEmit` with `strict` on. Dev dependencies only (no runtime dependency, nothing shipped in the app).
  - Fix what the checks find with the smallest edits that keep behaviour; if a rule would need a large refactor, turn that rule off with a one-line reason and list it in the result note. No UI or copy changes.
  - Every new npm dev dependency: licence check and `npm audit`, listed in the result note.
- **Playwright E2E (mocked IPC):**
  - Run the built UI in headless Chromium with a mock of the Tauri IPC (`invoke` and polling commands), so no Tauri build and no model is needed.
  - Cover the core flows of the frozen prototype: first-run setup (bundled path, model step, folder step with the Windows-folder error and the default-folder link), send a message and see a streamed reply, Stop and Resume, Save and Copy on a reply, Notes and Tasks open and save, the "data needs repair" and "Could not save" cards, and the privacy and licences panes open.
  - Tests use the existing frozen strings, no new copy.
  - No screenshot diffing in this spec (kept for the v0.1 visual pass).
- **CI wiring (Dev Ops):**
  - Add lint, format check, type check and E2E to the UI job; cache the npm and Playwright browser downloads to save free-tier minutes; report extra minutes per run.
  - E2E runs on Linux only (it tests the web UI, not Windows behaviour). Tauri WebDriver tests against the real shell stay a later spec.
  - Playwright's browser download is a network step in CI only; nothing is added to the app or the installer.
- **Storage rule:** all files stay under `D:\Project Agent\Qaebo`. No new Rust crate. npm dev dependencies need PM OK first.

Skills/plugins: ponytail:ponytail; superpowers:test-driven-development; agent-skills:browser-testing-with-devtools; agent-skills:ci-cd-and-automation; agent-skills:incremental-implementation.

Language: TypeScript, YAML.

## Expected output

1. ESLint, Prettier and `tsc` strict configs in `app/ui`, with the existing code passing.
2. A Playwright setup with an IPC mock and tests for the flows listed above.
3. UI job in CI running lint, format check, type check and E2E, with caching.
4. Result note in `docs/`: rules turned off and why, new dev dependencies and licences, test list, CI minutes added, what is not covered.

## Definition of done

- `npm run lint`, `npm run format:check`, `npm run typecheck` and `npm run e2e` pass locally and in CI; a deliberate lint error and a deliberate type error each fail the job (shown once, not merged).
- E2E covers every flow in Details and fails if a flow is broken (shown once with a deliberate break, not merged).
- No visible UI change and no new strings; existing unit tests (28) still pass.
- `npm audit` shows no high or critical findings, or they are listed for the owner.
- CI free-tier impact reported; UI job stays under 5 minutes warm.

## Out of scope

- Policy corpus and prompt-injection tests (M5).
- Tauri WebDriver tests against the real shell, installer smoke test beyond SPEC-007.
- Multi-DPI, notification delivery and other M0 spike items (after MVP).
- Screenshot or visual regression tests, accessibility audit, contrast checks (v0.1).
- Real model tests (Q10 hashes and test GGUF still owed).
