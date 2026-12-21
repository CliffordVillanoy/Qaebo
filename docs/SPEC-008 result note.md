# SPEC-008 result note: UI quality gates

Status: code done in the checkout on branch `spec-008-ui-gates` (off main 486cd21). Not committed (owner's go owed). CI wiring is Dev Ops' part and is not done.

## What was added (all in `app/ui`)

- `eslint.config.js`: ESLint 10 flat config, `@eslint/js` recommended + `typescript-eslint` recommended (not type-aware).
- `.prettierrc.json`, `.prettierignore`: single quotes, print width 200, `endOfLine: auto`. Prettier checks TypeScript, JS, JSON only; CSS, HTML and Markdown are ignored (a style pass over them was not asked for and would touch the frozen look files).
- `tsconfig.json`: `strict`, `noEmit`, covers `src` and `e2e`. The build is still `node build.mjs` (strips types, no check); `npm run typecheck` is the new gate.
- `playwright.config.ts`, `e2e/` (6 files, 11 tests), scripts `lint`, `format`, `format:check`, `typecheck`, `e2e` in `package.json`, `package-lock.json`.
- `.gitignore`: `.cache/`, `app/ui/test-results/`, `app/ui/playwright-report/`.

## Code changes to pass the checks (no visible change, no new strings)

Formatting: Prettier rewrote 24 files (whitespace and line breaks only). `git diff -w` is the real change.

Type errors fixed (6):
- `storageapi.ts`: `ChatRecord` gets `updated?: number` (the core already sends it); `chat.ts` uses `c.updated ?? 0`. Same runtime result.
- `chat.ts`: `q as unknown as { key: BugKey }` (the cast was always a lie to the compiler; runtime unchanged).
- `copy.ts`: duplicate `notes: 'Notes'` key in the same object removed (same value).
- `licences.ts`: `.filter((x) => x !== null)` instead of a wrong type predicate.
- `onboarding.ts`: the optional paragraph is pushed with `if (!this.paused)` instead of pushing `null`. Same output order.

Lint errors fixed (4 real ones): unused imports `artCount`, `stateCount`, `CATS` and an unused `toast` helper in `chat.ts`; a ternary used as a statement in `main.ts` is now `if/else`. The unused `plain` parameter of `showToast` is renamed `_plain` (kept for older callers).

## Rules turned off or relaxed

None turned off. One option set: `@typescript-eslint/no-unused-vars` with `ignoreRestSiblings` and `^_` ignore patterns, because the code uses the rest-omit idiom `({ acts: _acts, ...rest })` on purpose. Node `.mjs` scripts get the two globals they use (`console`, `URL`) instead of adding a `globals` package.

## New dev dependencies (exact versions, `package-lock.json`)

| Package | Version | Licence |
|---|---|---|
| eslint | 10.17.0 | MIT |
| @eslint/js | 10.0.1 | MIT |
| typescript-eslint | 8.76.0 | MIT |
| prettier | 3.10.3 | MIT |
| typescript | 6.0.3 | Apache-2.0 |
| @playwright/test | 1.66.1 | Apache-2.0 |

TypeScript 7.1.2 was tried first: `typescript-eslint` 8.76.0 declares `typescript >=4.8.4 <6.1.0`, npm refused the install, so the newest compatible TypeScript (6.0.3) is used. PM was told in the plan; to move to 7 later, upgrade `typescript-eslint` first.

All 101 installed packages (transitive included), counted with `license-checker-rseidelsohn --summary` (run once with `npx`, not added): MIT 71, Apache-2.0 16, BSD-2-Clause 5, ISC 5, BlueOak-1.0.0 2, BSD-3-Clause 1. No GPL or unknown licence. `npm audit`: 0 vulnerabilities (none high or critical). Nothing is shipped in the app or installer.

Playwright's Chromium (about 1 GB with the headless shell and ffmpeg) is downloaded to `D:\Project Agent\Qaebo\.cache\ms-playwright`; the npm cache is `.cache\npm`. A system-wide `PLAYWRIGHT_BROWSERS_PATH` on this PC pointed to another project; `playwright.config.ts` overrides it locally (not in CI) so tests always use the project folder.

## E2E tests (mocked IPC, headless Chromium, `npm run e2e`)

The mock is `e2e/ipc.ts`: it injects `window.__TAURI_INTERNALS__.invoke` before the page loads and answers each command from scripted data. No Tauri build, no model, no network. Strings are the frozen ones.

1. First run: bundled model, model step (Recommended badge), folder step, Download, "Qaebo’s setup is successful" (`setup.spec.ts`)
2. Folder step: Windows folder error, "Use the default folder" clears it (`setup.spec.ts`)
3. Send a message, streamed reply, request sent to the core with the user turn (`chat.spec.ts`)
4. Stop keeps the text, Resume sends the text so far as the last assistant turn (`chat.spec.ts`)
5. Copy shows "Copied" and puts the reply on the clipboard; Save opens "Save to Artifacts" and stores it (`chat.spec.ts`)
6. Notes: new note, title and text saved (`notes-tasks.spec.ts`)
7. Tasks: add a task, listed and saved (`notes-tasks.spec.ts`)
8. "Could not save" toast when a save fails (`cards.spec.ts`)
9. "Qaebo’s data needs repair" dialog, Repair calls `storage_repair` (`cards.spec.ts`)
10. Privacy pane opens from Settings (`panes.spec.ts`)
11. Licences pane opens from Settings, About (`panes.spec.ts`)

Local result: 11 passed in about 8 s; 88 passed with `--repeat-each=8` (no flake). One unexplained failure of the Stop test happened once right after a deliberate-break run and did not come back in 3 normal runs plus the 88-run repeat; watch it in CI.

## Deliberate breaks (shown once, reverted, not merged)

- Lint: added an unused variable to `src/main.ts`, `npm run lint` exit 1.
- Type: `const typeBreak: number = "a"` in `src/main.ts`, `npm run typecheck` exit 2 (`TS2322`).
- E2E: changed the `resume` label to "Continue" in `src/copy.ts`; `npm run e2e` failed the Stop/Resume test (1 failed, 10 passed).

After reverting: lint, format check, typecheck, `npm test` (28 pass) and e2e (11 pass) all green.

## Not covered / not verified

- Linux behaviour: all runs were on Windows. Unverified until Dev Ops' CI run (path, fonts, timing can differ).
- CI wiring, caching and extra minutes: not done by me. I could not reach the Dev Ops session to send it the needs list, so it is in the PM message; the list is: `npm ci`, `npm run lint`, `npm run format:check`, `npm run typecheck`, `npm run build` + `npm test`, `npx playwright install --with-deps chromium`, `npm run e2e`; cache `~/.npm` (key `app/ui/package-lock.json`) and the Playwright browsers (key: `@playwright/test` version); upload `app/ui/test-results` and `playwright-report` only on failure; report extra minutes (target: UI job under 5 minutes warm).
- Real Tauri shell, real model, real storage, real clipboard permission prompts: out of scope (mocked IPC).
- Frozen flows the spec did not list (trim nudge, reply cap, format/RAM cards, Restart button, recovering banner, Repair dialog from Settings, import of a file): no E2E test.
- Prettier does not check CSS, HTML or Markdown. ESLint is not type-aware (no `recommended-type-checked`).
- Screenshot diffing, accessibility and contrast: not done (v0.1).
