# SPEC-011: Test data generation and the data safety layer (FR-51)

Status: GO (owner, PM chat, 22 Dec 2026: "Approve and send"). Sent to the coding chat on 22 Dec 2026. Coding chat: Project Senior Full-Stack Dev. Depends on SPEC-005 (artifact store), SPEC-006 (chat engine), SPEC-009 (structured artifacts). Real-model checks wait for Q10 and an approved test GGUF.

## Main goal

A tester asks for test data and gets synthetic rows as CSV or JSON that they can Copy and Save. The model only designs the data specification. Code produces the values, so identity-like and financial data is synthetic by construction (FR-51, PRD 12.4). This also builds the first part of the safety policy that Playwright scripts (the next spec) will reuse.

## Details

- **Languages:** Rust (policy module, generators, specification schema, output scan); TypeScript (show the result in the existing chat and Artifacts screens, no redesign).
- **Requirements covered:** FR-51; PRD 12.4 phase 1 items 1, 2, 3, 4, 7, 9 (for test data), item 8 (refusal UX), and the test-data part of item 10 (corpus).
- **Flow:** request, Tier A input check in code, model returns a JSON specification (fields, types, formats, rules, edge cases, row count), schema check, generators produce the values, output scan, show, Save.
- **Generators:** names, emails on `example.com` / `example.org`, phone numbers in fictional ranges, published test card numbers, placeholder IDs and addresses, plus numbers, dates, booleans, enums, strings by length, and boundary/empty/unicode cases. Tier B strings come only from a small curated data file. The model never supplies identity or financial values; a field of that kind always uses its generator, whatever the specification says.
- **Output scan:** Luhn-valid numbers outside the published test ranges, national-ID formats, secret or token patterns, non-reserved email domains. A failure regenerates once, then refuses.
- **Limits (provisional, constants):** maximum rows, fields and file size. A request above the limit is capped and the cap is stated in the result.
- **Format:** JSON by default, CSV when the request says so. CSV needs a `.csv` extension (SPEC-005 currently maps "Test data" to `.json`). CSV cells that start with `=`, `+`, `-`, `@`, tab or carriage return must be neutralised against spreadsheet formula injection.
- **Refusal:** short reason plus a safe alternative, shown with the existing refusal mascot state and nudge style. The wording must come from the Copy deck or the PRD examples. If a needed message does not exist there, list it in the plan and wait; do not write new strings on your own.
- **Questions:** no new question card; missing details become stated assumptions (same decision as SPEC-009).
- **Logging:** event code, tier and timestamp only. No prompts, rows or content.
- **Storage rule:** everything stays under `D:\Project Agent\Qaebo`; Rust in `D:\Rust` is the only exception. No new crate or npm package without PM OK.
- **Process:** write `SPEC-011 plan.md` first and wait for approval before coding.

## Skills/plugins

ponytail:ponytail; superpowers:writing-plans; superpowers:test-driven-development; agent-skills:security-and-hardening; agent-skills:incremental-implementation.

## Expected output

1. A Rust policy module: tiers A/B/C, typed verdict (`allow`, `restrict`, `block`) with reason code, central refusal-message map, Tier A input rules.
2. Specification schema, synthetic generators, curated Tier B data file and output scan.
3. Test data results in chat and Artifacts with Copy and Save (JSON and CSV).
4. Tests: generator property tests (never a non-reserved email domain or a Luhn-valid number outside the test ranges), scan failing cases, policy corpus v1 for test data (should-block and should-allow) running in CI, stub integration tests, UI E2E.
5. `SPEC-011 result note.md` in `docs/`: what was built, the limits, what is not verified with a real model.

## Definition of done

- A test data request returns synthetic rows with the requested fields and count, and Save writes a `.json` or `.csv` file listed under Test data.
- Identity-like and financial values always come from the generators, including when the model or the user text supplies its own.
- Every Tier A corpus case for test data is refused before any model call; allowed cases are not refused.
- Output that fails the scan is never shown or saved.
- Invalid model output shows the existing "I could not format that" card; nothing crashes.
- CSV opened in a spreadsheet runs no formula.
- No prompts or generated data in logs.
- `cargo fmt`, clippy, `cargo test`, lint, format check, typecheck, unit and E2E tests green locally and in CI (Linux and Windows).

## Out of scope

- Playwright script generation and review, and the script static scan and header (FR-53 to FR-55; PRD 12.4 items 5 and 6): next spec, SPEC-012.
- The model-based input classifier (PRD 12.4.3 layer 2) and the full policy corpus across all modes (M5).
- Policy rules for emails, notes and plain chat beyond what this flow needs.
- New screens or visual changes; refinement items go to v0.1.
