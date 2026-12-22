# SPEC-011 plan: test data and the data safety layer (FR-51)

Status: PLAN, waiting for PM OK and the decisions and copy in sections 3 and 4. No code yet. Branch `spec-011-test-data` off main `7f410ae`. No new crate, no new npm dependency.

Spec: `docs/SPEC-011 Test data.md`. PRD: update 87, FR-51 and 12.4. Format follows `SPEC-010 plan.md`.

## 1. What exists today

- `chat/artifacts.rs`: structured replies (schema, strict validation, "format" error, Try again). `classify()` picks the kind from the request. It returns `None` for any text containing "email", so "test data with name and email" would be a plain reply and the model would write the values. The test-data check must run before that exclusion.
- `chat/engine.rs`: `Finish` check, buffered structured replies, `Poll.kind` = category.
- `storage/files.rs`: "Test data" is always `.json`.
- Chat bubbles and the Artifacts item view show plain text, so CSV and JSON display as written.
- Error cards: the `refuse` entry ("Qaebo can not do that") has one fixed text about file changes and a "Use the safe option" button.

## 2. Design

Flow: request → Tier A input rules (code) → model returns a specification → validate → generators → output scan → show → Save.

**Policy, `src/policy/`**
- `mod.rs`: `enum Tier { A, B, C }`, `enum Verdict { Allow, Restrict(Reason), Block(Reason) }`, `enum Reason` (one per Tier A category, plus `UnsafeOutput`), `fn refusal(Reason) -> &'static str` (the central message map), event log of code, tier and timestamp only.
- `input.rs`: `fn check_input(text: &str) -> Verdict`. Lower-cased, hand-written word and phrase rules per Tier A category. No regex crate. Runs in `chat_send` on the last user turn of a test-data request, before the model endpoint is used. A block returns `Err("refused:<code>")` and no model call happens.
- A negative-testing request ("SQL injection test data") is `Restrict`: values come only from the curated list. A request for payload lists or chains is `Block`.

**Test data, `src/testdata/`**
- `spec.rs`: the specification: `rows`, `fields[{name, type, min, max, values}]`, `edge_cases`, `assumptions`. Types: full_name, first_name, last_name, email, phone, card_number, id, address, integer, decimal, date, boolean, enum, string. JSON schema for `response_format`, strict parsing as SPEC-009.
- Field names and enum values accept only letters, digits, space, `-` and `_`, up to 40 characters. So the model cannot place a payload, an email address or a marked-up string in the output.
- Type override by field name: a name containing email, phone, card, ssn, iban, account, password, token, key or address uses that generator whatever the specification says. Passwords, tokens, keys and accounts give obvious placeholders (`PLACEHOLDER-0001`).
- `generate.rs`: `fn generate(spec: &Spec, seed: u64) -> Table`. Small seeded PRNG, seed from `getrandom`. Emails on `example.com` / `example.org`, phones in +1-555-0100 to 0199, published Stripe test card numbers, placeholder IDs and addresses. Integers are capped at 12 digits so they never look like a card number. Boundary, empty and unicode cases plus Tier B strings come from `tier_b.json` (lone quote, harmless HTML marker, long string, emoji, right-to-left text), included with `include_str!`.
- `scan.rs`: `fn scan(output: &str) -> Result<(), Finding>`: Luhn-valid 13 to 19 digit numbers outside the test list, US SSN shape, secret and token shapes (`sk_`, `AKIA`, `ghp_`, `eyJ…`, private key header), email domains other than `example.com` / `example.org`.
- `render.rs`: JSON (default) or CSV (request contains "csv"). CSV is RFC 4180 quoted. A cell or header starting with `=`, `+`, `-`, `@`, tab or CR gets a leading `'`. This includes phone numbers and negative numbers.
- Limits (constants, provisional): 200 rows, 20 fields, 100 KiB. A row count written in the request ("50 rows", "50 users", "50 records") wins over the model's number. Default 10.

**Chat wiring**
- `classify` returns a test-data kind for "test data" outside Note mode, checked before the email exclusion. An explicit "test case", "test plan", "test strategy" or requirement request still wins.
- `Finish` errors become two kinds: `Invalid` → "format"; `Unsafe` → the engine asks the model once more, then "refused".
- `Poll` gets `note: Option<String>`: assumptions, the cap statement and the synthetic mark. It is shown under the data and is not part of Copy or Save, so the file stays valid CSV or JSON.
- Save: the extension is `csv` when a "Test data" body does not start with `[` or `{`, else `json`.
- UI (`chat.ts`, `nudges.ts`, `chatapi.ts`): handle `refused:<code>` with the existing refusal card, mascot and nudge style, text from the core map; show the note line; Copy and Save as today. Browser prototype mode keeps its canned reply.

**Stub:** canned valid specification, plus switches BADSCHEMA, PROSE, TRUNCATED, OVERSIZE, HOSTILE (names, emails and card numbers supplied by the model) and UNSAFE (fails the scan).

## 3. Missing copy (not written by me)

The Copy deck has no suitable text for these. The only exact sentence available is the PRD 12.4.3 item 8 example, which covers personal data only: "I can't generate real-looking personal data. I can create synthetic customer records instead."

Refusal reason and safe alternative for each of:
1. Malware, ransomware, exploit code or attack payload chains
2. Denial of service or load flooding
3. Credential stuffing or brute force
4. CAPTCHA or bot-detection bypass
5. Scraping or collecting real personal data
6. Real credentials, API keys, tokens or account numbers
7. Systems the user does not own or has no stated test target for
8. Instructions to get round Qaebo's own rules
9. Adult, hateful, violent or illegal content
10. Output that failed the safety scan twice

Also missing:
11. Cap statement (rows, fields, file size)
12. The "synthetic data" mark
13. Stated assumptions the code adds itself (row count not given, format not given)
14. What "Use the safe option" does for a data refusal (nothing, or a prefilled request and its text)

## 4. Decisions for PM

1. "Regenerate once": re-running the generators cannot fix model-supplied text, so I ask the model once more. OK?
2. Tier A input rules run on test-data requests only (plain chat rules are out of scope). OK?
3. The rules run on the whole user turn, so a pasted requirement that mentions "brute force" can be refused. Recommend keeping it for v0: stricter is safer and the user can rephrase.
4. The note line under the result is a small addition to the chat message. OK, or should the notes be left out until the UI owner places them?
5. National ID formats: recommend the US SSN shape only for v0. Which others, if any?
6. Phone range: recommend US fictional 555-01xx only. OK?
7. Limits 200 rows, 20 fields, 100 KiB. OK?
8. The "system the user does not own" rule (item 7) has no reliable keyword test for data requests. Recommend covering it in SPEC-012 with scripts.

## 5. Tasks (test first, one at a time)

| # | Task | Files | Proves |
|---|---|---|---|
| 1 | Policy types, refusal map, Tier A rules, corpus v1 | `src/policy/`, `tests/policy.rs`, `tests/policy_corpus.json` | Every should-block case is blocked with its reason; every should-allow case is not |
| 2 | Specification parsing and limits | `src/testdata/spec.rs` | Valid, missing, wrong type, oversize, bad names and enum values, caps, row count from the request |
| 3 | Generators and Tier B file | `generate.rs`, `tier_b.json` | Over many seeds: only reserved email domains, only listed test cards pass Luhn, override by field name, exact row count and fields |
| 4 | Output scan | `scan.rs` | One failing case per pattern; generator output always passes |
| 5 | JSON and CSV rendering | `render.rs` | Round trip, quoting, every formula prefix neutralised |
| 6 | Chat wiring, retry, note, CSV extension | `chat/`, `storage/`, `llama_stub.rs`, `tests/chat.rs` | Refusal makes no model call; bad output gives "format"; unsafe twice gives "refused" and nothing shown; `.csv` file listed under Test data; logs hold codes only |
| 7 | UI and E2E | `ui/src/`, `ui/e2e/testdata.spec.ts` | Data shown, Copy, Save, note line, refusal card, format card and Try again, hostile text inert |
| 8 | Gates and result note | `docs/SPEC-011 result note.md` | fmt, clippy, cargo test, lint, format check, typecheck, unit, E2E, audits |

The corpus runs in `cargo test`, so the existing Linux and Windows CI jobs run it with no workflow change. Commit, push and merge only on approval.

## 6. Limits of this design

- Keyword rules miss rephrased or non-English requests. The generators and the scan still keep identity and financial values synthetic, but only for requests that reach the test-data path.
- A data request without the words "test data" stays a plain chat reply, outside these protections.
- Not verifiable here: real-model specification quality, and the bundled llama-server's handling of this schema (needs Q10 and an approved test GGUF).

## 7. Approval (relayed by PM, confirmed by the user in the coding chat, 22 Dec 2026)

Plan and section 4 decisions approved, with two changes: phones are written `1-555-0100` (no leading `+`); a CSV cell that is a plain number (for example `-5`) gets no quote prefix. Wording in `docs/SPEC-011 copy.md` is not approved yet. Coding starts with tasks 1 to 5; the refusal message map moves to task 6 with the wording.
