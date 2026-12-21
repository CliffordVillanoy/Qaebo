# SPEC-009: Structured artifacts, part 1 (test cases, test plan, requirement analysis, test strategy)

Status: GO (owner, PM chat, 21 Dec 2026: "Yes, approve SPEC-009 after SPEC-008"). Queued after SPEC-008; not sent until SPEC-008 is done. Coding chat: Project Senior Full-Stack Dev. Depends on SPEC-005 (artifact store), SPEC-006 (chat engine, modes), SPEC-007 (bundled server). Real-model quality checks wait for Q10 and an approved test GGUF.

## Main goal

Turn chat answers for the four most used QA outputs into fixed-schema, validated artifacts the user can Save: test cases (FR-50), test plan (FR-52), requirement analysis (FR-60) and test strategy (FR-61). This is the first slice of milestone M3 (PRD 18): the model writes content, the Rust core enforces the schema, validates the output and stores the file.

## Details

- **Languages:** Rust (schemas, mode controller extensions, output validator, artifact write); TypeScript (render the validated result in the existing chat and Artifacts screens, no redesign).
- **Requirements covered:** FR-50, FR-52, FR-60, FR-61; FR-35 (Save and Copy); FR-80 to FR-86 only as far as saving a new artifact of these four types goes (list, search, archive and trash already exist from SPEC-005).
- **Schemas (fixed, owner-visible):**
  - Test cases: ID, title, preconditions, steps, expected result, priority, type (PRD FR-50).
  - Test plan: objectives, scope, risks, approach, environments, schedule, exit criteria (FR-52).
  - Requirement analysis: ambiguities, gaps, testability, missing acceptance criteria, risks (FR-60).
  - Test strategy: levels, types, priorities, entry and exit, tooling, risks (FR-61).
  - Save as Markdown files under the chosen folder, one file per artifact, with the metadata SPEC-005 already stores. The artifact category and file extension reuse SPEC-005 rules.
- **Flow (PRD 14.2):** UI, validated IPC command, mode controller picks the schema and prompt for the request, `llama-server` returns structured output, the validator checks it against the schema, the UI shows it escaped, Save writes the file. Invalid or partial output is never saved silently: show the existing "formatting failed" error entry with a retry.
- **Questions:** at most 3 short clarifying questions through the existing question card (FR-63); skipped items become stated assumptions in the artifact. Reuse the card as built in the prototype, no redesign.
- **Safety (PRD 12):** user text is delimited data, never instructions; output is escaped; no script or HTML runs. Output validation is schema-level only here; the full content policy is M5.
- **Response style (FR-99):** Concise, Formal and Explanatory change wording only, never the schema.
- **Privacy:** no prompts or artifact content in logs (as SPEC-005 and SPEC-006).
- **Models:** tests use the stub extended to return canned structured output, plus malformed and partial cases. A real-model check needs an approved small test GGUF (Q10).
- **Storage rule:** all files stay under `D:\Project Agent\Qaebo`; Rust in `D:\Rust` is the only exception. No new crate without PM OK; no new strings or screens (frozen Copy deck and UI).

Skills/plugins: ponytail:ponytail; superpowers:test-driven-development; agent-skills:security-and-hardening; agent-skills:incremental-implementation; agent-skills:api-and-interface-design.

Language: Rust, TypeScript.

## Expected output

1. Rust schemas and prompts for the four artifact types, mode controller selection, and a schema validator.
2. Chat and Artifacts screens showing validated results (escaped), with Save and Copy working for the four types.
3. Retry path on invalid output using the existing error entry.
4. Tests: validator unit tests (valid, missing field, wrong type, oversize, injection text), integration tests against the extended stub, save-to-store test.
5. Result note in `docs/` listing schemas as built, what the stub covers, and what is not verified with a real model.

## Definition of done

- A request for test cases, a test plan, requirement analysis or a test strategy returns a validated structured result and Save writes a file listed in Artifacts.
- Output that fails the schema is not saved and shows the retry error; nothing crashes.
- Text from the prompt cannot change the schema or run as HTML or script (test with hostile text).
- Skipped clarifying questions appear as stated assumptions.
- No prompts or artifact content in logs.
- `cargo test`, clippy and UI tests green locally and in CI (Linux and Windows jobs).

## Out of scope

- Test data generation (FR-51), Playwright script generation and review (FR-53 to FR-55), urgent-change flow (FR-62), bug ticket and email drafts (FR-67, FR-68), notes and tasks shortcuts: separate specs after this one.
- Full content policy and prompt-injection corpus (M5).
- Real-model quality and speed tuning (benchmark spec).
- Any new screen, string or visual change; refinement items go to v0.1.
