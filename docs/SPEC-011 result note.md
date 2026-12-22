# SPEC-011 result note: test data and the data safety layer (FR-51)

Status: coded on branch `spec-011-test-data` (off main `7f410ae`). Not committed, not pushed. Date: 22 Dec 2026.

## What was built

- **Policy (`src/policy/`):** tiers, typed verdict (allow, restrict, block), Tier A keyword rules, the central refusal map with the approved wording, and a corpus (`tests/policy_corpus.json`: 22 block, 4 restrict, 10 allow) run by `cargo test`.
- **Test data (`src/testdata/`):** strict specification schema, generators, Tier B curated file, output scan, JSON and CSV rendering, request screening and the note line.
- **Chat:** a "test data" request (not in Note mode) is screened before any model call, answered with a specification, and turned into data by code. A scan failure asks the model once more, then refuses. Invalid output shows the existing "I could not format that" card.
- **Save:** Test data files are `.json` or `.csv` according to the content.
- **UI:** the note line under the result (existing caption style), the existing refusal card with the approved text, "Use the safe option" fills `Generate test data for ` and sends nothing. A refused request is not sent to the model again.
- **Log:** tier, reason code and time only.

## Limits (provisional constants)

200 rows, 20 fields, 100 KiB; 10 rows when the request gives no count; names and enum values up to 40 characters (letters, digits, space, `-`, `_`), up to 6 digits in an enum value.

## Differences from the plan

- The row count comes from the request only ("20 users", "50 rows"); the model's number is ignored, so that "Assumed 10 rows." is always true.
- Model-written assumptions are not asked for or shown: the approved note has fixed parts only.
- Not every field name containing "card" becomes a card number ("card holder" is a person's name, "card type" keeps the model's type).
- One older storage test now expects `.csv` for a "Test data" body that is not JSON.

## Checks run (local, Windows)

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (185 pass); ESLint, Prettier, `tsc`, 28 unit and 33 E2E tests pass; `npm audit` 0 vulnerabilities; `cargo audit` passes with 3 "unmaintained" warnings (no dependency changed).

## Not verified

- A real model and the bundled llama-server with this schema (needs Q10 and an approved test GGUF). Only the stub was used.
- A click-through of the built desktop app.
- CI (Linux and Windows): the branch is not pushed.

## Known limits, v0.1 candidates

- The keyword rules miss rephrased and non-English requests.
- A request without the words "test data" (also a follow-up such as "make it 50 rows") is a plain chat reply, outside these protections.
- An enum value under a field name the override does not know can still be a person's name written by the model.
- Counts written in other forms ("twenty users", "20 test accounts") are not read; 10 rows are produced and the note says so.
- Rows with identity fields never get edge-case values.
