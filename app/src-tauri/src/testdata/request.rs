//! A test-data request from start to finish: recognise it, screen it, ask the model for a specification
//! and turn that specification into the data and its note.

use serde_json::{Value, json};

use super::generate::generate;
use super::render::{Format, render};
use super::scan::scan;
use super::spec::{MAX_FIELDS, MAX_ROWS, parse};
use crate::chat::Mode;
use crate::chat::artifacts::Structured;
use crate::chat::engine::{Checked, Rejected};
use crate::policy::{Reason, Verdict, input::check_input};

pub const CATEGORY: &str = "Test data";
/// Asking for one of these before "test data" asks for that, not for data.
const OTHER_REQUESTS: [&str; 7] = [
    "test case",
    "test plan",
    "test strategy",
    "testing strategy",
    "requirement",
    "an email",
    "email about",
];
const MAX_VALUES: usize = 20;
const TYPES: [&str; 14] = [
    "full_name",
    "first_name",
    "last_name",
    "email",
    "phone",
    "card_number",
    "id",
    "address",
    "integer",
    "decimal",
    "date",
    "boolean",
    "enum",
    "string",
];

pub fn is_request(mode: Mode, text: &str) -> bool {
    let text = text.to_lowercase();
    mode != Mode::Note
        && text.find("test data").is_some_and(|at| {
            !OTHER_REQUESTS
                .iter()
                .any(|other| text.find(other).is_some_and(|o| o < at))
        })
}

/// Tier A check, before any model call. `Ok(true)` restricts the data to the curated edge cases.
pub fn screen(text: &str) -> Result<bool, Reason> {
    match check_input(text) {
        Verdict::Allow => Ok(false),
        Verdict::Restrict(_) => Ok(true),
        Verdict::Block(reason) => Err(reason),
    }
}

pub fn structured() -> Structured {
    let name = json!({"type": "string"});
    let field = json!({
        "type": "object",
        "properties": {
            "name": name,
            "type": {"type": "string", "enum": TYPES},
            "min": {"type": "integer"},
            "max": {"type": "integer"},
            "values": {"type": "array", "items": name, "maxItems": MAX_VALUES},
        },
        "required": ["name", "type"],
        "additionalProperties": false,
    });
    let schema: Value = json!({
        "type": "object",
        "properties": {
            "rows": {"type": "integer"},
            "fields": {"type": "array", "items": field, "maxItems": MAX_FIELDS},
            "edge_cases": {"type": "boolean"},
        },
        "required": ["rows", "fields"],
        "additionalProperties": false,
    });
    Structured {
        name: "test_data",
        category: CATEGORY,
        prompt: format!(
            "Write the test data specification as one JSON object and nothing else, in exactly this shape: {{\"rows\": number up to {MAX_ROWS}, \"fields\": [{{\"name\", \"type\": one of {}, \"min\", \"max\", \"values\": [for enum]}}], \"edge_cases\": true or false}}. Describe the fields only, never write the data. Names and values use letters, digits, spaces, - and _.",
            TYPES.join("/")
        ),
        schema,
    }
}

/// Specification to data: parse, generate, render, scan.
pub fn check(raw: &str, request: &str, restricted: bool, seed: u64) -> Result<Checked, Rejected> {
    let mut spec = parse(raw, request)?;
    spec.edge_cases |= restricted;
    let lower = request.to_lowercase();
    let asked = |word: &str| {
        lower
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w == word)
    };
    let format = if asked("csv") {
        Format::Csv
    } else {
        Format::Json
    };

    let output = render(&generate(&spec, seed), format);
    if output.rows == 0 {
        return Err(Rejected::Invalid);
    }
    if scan(&output.text).is_err() {
        return Err(Rejected::Unsafe(Reason::UnsafeOutput));
    }

    let mut note = vec!["Synthetic data. Not real people or accounts."];
    let parts = [
        (spec.rows_capped, "Limited to 200 rows."),
        (spec.fields_capped, "Limited to 20 fields."),
        (output.rows < spec.rows, "Cut to stay under 100 KB."),
        (spec.rows_assumed, "Assumed 10 rows."),
        (!asked("csv") && !asked("json"), "Assumed JSON."),
    ];
    note.extend(
        parts
            .iter()
            .filter(|(applies, _)| *applies)
            .map(|(_, text)| *text),
    );
    Ok(Checked {
        ext: None,
        text: output.text,
        note: Some(note.join(" ")),
    })
}
