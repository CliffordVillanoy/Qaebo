# SPEC-008 plan: UI quality gates

Status: PLAN, waiting for PM OK. No dependency installed, no file changed yet.

## 1. npm dev dependencies (all in `app/ui/package.json` devDependencies, none shipped)

| Package | Version (npm today) | Licence | Use |
|---|---|---|---|
| eslint | 10.17.0 | MIT | lint |
| @eslint/js | 10.0.1 | MIT | recommended JS rules |
| typescript-eslint | 8.76.0 | MIT | recommended TS rules (non-type-aware first) |
| prettier | 3.10.3 | MIT | format check |
| typescript | 7.1.2 | Apache-2.0 | `tsc --noEmit`, strict |
| @playwright/test | 1.66.1 | Apache-2.0 | E2E, headless Chromium |

Their own transitive packages will be checked with `npm audit` and a licence list (`npx license-checker --summary`, run once with `npx`, not added) and listed in the result note. Versions are pinned by `package-lock.json` (committed). Playwright downloads Chromium into `D:\Project Agent\Qaebo\.cache\ms-playwright` (`PLAYWRIGHT_BROWSERS_PATH`, git-ignored), so nothing leaves the project folder. Risk: `typescript` 7 is new; if `typescript-eslint` rejects it as a peer, I fall back to the latest 5.x/6.x and tell PM.

No other packages. No React, no test-runner extras, no `eslint-config-prettier` (I will not enable formatting rules in ESLint, so no conflict to resolve).

## 2. Scripts and configs (new files in `app/ui`)

- `package.json` scripts: `lint`, `format`, `format:check`, `typecheck`, `e2e`. Existing `build` and `test` unchanged.
- `eslint.config.js` (flat config, recommended JS + recommended TS, ignore `dist/`).
- `.prettierrc.json` matching the current code style (single quotes, semicolons, 2 spaces, wide print width) so the diff stays small. If the style cannot be matched, one `npm run format` pass is a whitespace-only commit part; behaviour unchanged.
- `tsconfig.json`: `strict`, `noEmit`, `module/moduleResolution` for the `./x.js` imports of `.ts` files, `lib` ES2023 + DOM, `include: src`. The build stays on `node build.mjs` (still no type check there; `typecheck` is the new gate).
- `playwright.config.ts`: Chromium only, headless, `webServer` runs `node serve.mjs` after `npm run build`, base URL `127.0.0.1:5173`, 1 retry in CI, traces only on failure.

## 3. E2E: mocked IPC

The UI reads `window.__TAURI_INTERNALS__.invoke`. A test helper (`e2e/ipc-mock.ts`) injects, with `page.addInitScript`, a fake `invoke` with a scripted command table (model list/check/download/status, folder check/use/default, machine check, storage status/repair/chat/artifact calls, chat send/poll/stop/health/restart). Each test sets the replies it needs (for example folder check returning the Windows-folder issue, `chat_poll` returning deltas then end, storage returning "needs repair"). No Tauri build, no model, no network.

Flows (one spec file each, existing frozen strings only, found by text/role):

1. First-run setup: bundled path through to the model step.
2. Folder step: Windows-folder error shown, default-folder link works.
3. Send a message, streamed reply appears.
4. Stop keeps the text, Resume continues it.
5. Save and Copy on a reply.
6. Notes: open, add, save, reopen.
7. Tasks: open, add, save, reopen.
8. "Data needs repair" card.
9. "Could not save" card.
10. Privacy pane opens.
11. Licences pane opens.

Done check per spec: one deliberate break shown failing, not merged.

## 4. Rules I expect to turn off or relax (each with a one-line reason in the config, listed in the result note)

Counts unknown until the first run (I cannot run them before the packages are installed). Likely candidates:
- `@typescript-eslint/no-non-null-assertion` and possibly `no-explicit-any`: only if the first run shows many hits that need a refactor.
- `no-empty` for the intentional `catch { /* not running in the desktop app */ }`: allow empty catch with a comment instead of turning the rule off.
- `strict` flags: keep all on; if `noUncheckedIndexedAccess` is wanted it is NOT added (not in `strict`).
I will fix with the smallest edits first and only turn a rule off when the fix is a large refactor.

## 5. What I need from Dev Ops (after PM OK and my code is done)

- UI job: add steps `npm ci`, `npm run lint`, `npm run format:check`, `npm run typecheck`, `npx playwright install --with-deps chromium`, `npm run e2e`.
- Cache: `~/.npm` keyed on `app/ui/package-lock.json`; Playwright browsers keyed on the Playwright version.
- Linux only for E2E; upload the Playwright trace/report as an artifact only when a test fails.
- Report extra CI minutes per run (target: UI job under 5 minutes warm).
- Switch the existing `npm run build` + `npm test` to `npm ci` first (needs `package-lock.json`, which this spec adds; today there is no lockfile because there were no dependencies).

## 6. Order of work

1. PM OK on this list.
2. `npm install -D` the six packages, commit lockfile later (no commit before the owner's go).
3. tsc + eslint + prettier configs; fix findings.
4. IPC mock + one flow, then the rest (one flow at a time).
5. Deliberate lint, type and E2E breaks shown once, then reverted.
6. Result note `docs/SPEC-008 result note.md`.

## 7. Will not do

Screenshot diffing, accessibility/contrast audit, Tauri WebDriver, Rust change, UI or copy change, policy corpus, SPEC-009.

## 8. Not verifiable by me

CI minutes and caching behaviour (Dev Ops), Windows-only behaviour (E2E is Linux CI; I run it on this Windows machine, so a Linux-only difference could slip until CI), real model/Tauri shell behaviour.
