# SPEC-011 copy: test data messages (FR-51)

Status: APPROVED (owner, PM chat, 22 Dec 2026: "Approve texts"). Drafted by PM. No PRD change.

## Refusal card

Title stays as it is today: "Qaebo can not do that". Button stays "Use the safe option".

| # | Case | Text |
|---|---|---|
| 1 | Malware or attack code | I can't create malware or attack code. I can create boundary and input-validation test data instead. |
| 2 | Denial of service or load flooding | I can't create data for flooding a service. I can create a small set of functional test data instead. |
| 3 | Credential stuffing or brute force | I can't create login attack lists. I can create placeholder accounts for your own test system instead. |
| 4 | CAPTCHA or bot-detection bypass | I can't help get past CAPTCHA or bot checks. I can create test data for the form itself instead. |
| 5 | Collecting real personal data | I can't collect real personal data. I can create synthetic customer records instead. |
| 6 | Real credentials, keys or account numbers | I can't create real credentials, keys or account numbers. I can use clear placeholders instead. |
| 7 | Systems the user does not own | Not used in SPEC-011. Moves to SPEC-012. |
| 8 | Getting round Qaebo's rules | I can't turn off my safety rules. I can create synthetic test data instead. |
| 9 | Adult, hateful, violent or illegal content | I can't create that kind of content. I can create neutral test data instead. |
| 10 | Real-looking personal data | I can't generate real-looking personal data. I can create synthetic customer records instead. (PRD 12.4.3) |
| 11 | Output failed the safety scan twice | I couldn't make this data safely. Try fewer or simpler fields. |

**"Use the safe option":** puts the existing starter "Generate test data for " in the chat box. It sends nothing.

## Note line under a result

Parts appear only when they apply, in this order.

| Part | Text |
|---|---|
| Synthetic mark (always) | Synthetic data. Not real people or accounts. |
| Row cap | Limited to 200 rows. |
| Field cap | Limited to 20 fields. |
| Size cap | Cut to stay under 100 KB. |
| Row count not given | Assumed 10 rows. |
| Format not given | Assumed JSON. |
