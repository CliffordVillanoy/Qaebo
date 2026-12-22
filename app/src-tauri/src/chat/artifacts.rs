//! SPEC-009: the four structured artifacts (test cases, test plan, requirement analysis, test strategy).
//! The model writes JSON for a fixed schema, this module checks it and renders fixed Markdown.
//! Anything that does not fit the schema is rejected as a whole: nothing partial is ever shown or saved.
//! Provisional v0 values below; tune after real-model tests.

use serde::Deserialize;
use serde_json::{Value, json};

use super::Mode;

pub const MAX_CASES: usize = 30;
pub const MAX_STEPS: usize = 15;
pub const MAX_ITEMS: usize = 12;
pub const MAX_TEXT_CHARS: usize = 400;
pub const MAX_REPLY_BYTES: usize = 24 * 1024;
pub const PRIORITIES: [&str; 3] = ["High", "Medium", "Low"];
pub const CASE_TYPES: [&str; 7] = [
    "Functional",
    "Negative",
    "Boundary",
    "Security",
    "Performance",
    "Usability",
    "Regression",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    TestCases,
    TestPlan,
    RequirementAnalysis,
    TestStrategy,
}

/// Fields of the three list-style schemas: JSON key and the heading it gets in the Markdown.
const PLAN: &[(&str, &str)] = &[
    ("objectives", "Objectives"),
    ("scope", "Scope"),
    ("risks", "Risks"),
    ("approach", "Approach"),
    ("environments", "Environments"),
    ("schedule", "Schedule"),
    ("exit_criteria", "Exit criteria"),
];
const ANALYSIS: &[(&str, &str)] = &[
    ("ambiguities", "Ambiguities"),
    ("gaps", "Gaps"),
    ("testability", "Testability"),
    ("missing_acceptance_criteria", "Missing acceptance criteria"),
    ("risks", "Risks"),
];
const STRATEGY: &[(&str, &str)] = &[
    ("levels", "Levels"),
    ("types", "Types"),
    ("priorities", "Priorities"),
    ("entry_exit", "Entry and exit"),
    ("tooling", "Tooling"),
    ("risks", "Risks"),
];

impl Kind {
    /// The Artifacts category the result is saved under (SPEC-005 names).
    pub fn category(self) -> &'static str {
        match self {
            Kind::TestCases => "Test cases",
            Kind::TestPlan => "Test plans",
            Kind::RequirementAnalysis => "Requirement analysis",
            Kind::TestStrategy => "Test strategy",
        }
    }

    fn title(self) -> &'static str {
        self.category()
    }

    fn lists(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Kind::TestCases => &[],
            Kind::TestPlan => PLAN,
            Kind::RequirementAnalysis => ANALYSIS,
            Kind::TestStrategy => STRATEGY,
        }
    }

    /// Everything the request needs to ask for this artifact.
    pub fn structured(self) -> Structured {
        Structured {
            name: self.category(),
            category: self.category(),
            prompt: self.prompt(),
            schema: self.schema(),
        }
    }

    /// The schema in words, for the system prompt.
    pub fn prompt(self) -> String {
        let shape = match self {
            Kind::TestCases => format!(
                "{{\"cases\": [{{\"id\", \"title\", \"preconditions\", \"steps\": [..], \"expected_result\", \"priority\": one of {}, \"type\": one of {}}}], \"assumptions\": [..]}}",
                PRIORITIES.join("/"),
                CASE_TYPES.join("/")
            ),
            _ => {
                let keys: Vec<String> = self
                    .lists()
                    .iter()
                    .map(|(key, _)| format!("\"{key}\": [..]"))
                    .collect();
                format!("{{{}, \"assumptions\": [..]}}", keys.join(", "))
            }
        };
        format!(
            "Write the {} as one JSON object and nothing else, in exactly this shape: {shape}. All values are short plain text. Put anything you had to guess in assumptions.",
            self.title().to_lowercase()
        )
    }

    /// JSON schema sent as `response_format`, so the server only produces well-formed output.
    /// Only basic keywords are used (type, properties, required, items, enum, maxItems).
    pub fn schema(self) -> Value {
        let text = json!({"type": "string"});
        let list = |max: usize| json!({"type": "array", "items": text, "maxItems": max});
        let assumptions = list(MAX_ITEMS);
        if self == Kind::TestCases {
            let case = json!({
                "type": "object",
                "properties": {
                    "id": text, "title": text, "preconditions": text,
                    "steps": list(MAX_STEPS), "expected_result": text,
                    "priority": {"type": "string", "enum": PRIORITIES},
                    "type": {"type": "string", "enum": CASE_TYPES},
                },
                "required": ["id", "title", "preconditions", "steps", "expected_result", "priority", "type"],
                "additionalProperties": false,
            });
            return json!({
                "type": "object",
                "properties": {"cases": {"type": "array", "items": case, "maxItems": MAX_CASES}, "assumptions": assumptions},
                "required": ["cases"],
                "additionalProperties": false,
            });
        }
        let mut properties = serde_json::Map::new();
        let mut required = Vec::new();
        for (key, _) in self.lists() {
            properties.insert((*key).into(), list(MAX_ITEMS));
            required.push(*key);
        }
        properties.insert("assumptions".into(), assumptions);
        json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false})
    }
}

/// A structured request: the schema in words for the system prompt, the JSON schema for `response_format`,
/// and the Artifacts category the result belongs to (also used by the guided flows of SPEC-010).
pub struct Structured {
    pub name: &'static str,
    pub category: &'static str,
    pub prompt: String,
    pub schema: Value,
}

/// Picks the schema from what the user asked for, or `None` for an ordinary reply.
/// Only explicit wording counts: a plain question must not turn into an artifact.
pub fn classify(mode: Mode, text: &str) -> Option<Kind> {
    let t = text.to_lowercase();
    if mode == Mode::Note || t.contains("email") {
        return None;
    }
    if t.contains("test strategy") || t.contains("testing strategy") {
        Some(Kind::TestStrategy)
    } else if t.contains("requirement")
        && ["analy", "review", "ambigu", "gaps", "testab"]
            .iter()
            .any(|word| t.contains(word))
    {
        Some(Kind::RequirementAnalysis)
    } else if t.contains("test plan") || t.contains("plan my test") {
        Some(Kind::TestPlan)
    } else if t.contains("test case") {
        Some(Kind::TestCases)
    } else {
        None
    }
}

/// The reply did not match the schema (the user sees the "format" error and may try again).
#[derive(Debug, PartialEq, Eq)]
pub struct Invalid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    title: String,
    preconditions: String,
    steps: Vec<String>,
    expected_result: String,
    priority: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TestCases {
    cases: Vec<Case>,
    #[serde(default)]
    assumptions: Vec<String>,
}

/// Checks `raw` against the schema of `kind` and returns the fixed Markdown. Nothing is returned for a near miss.
pub fn validate_and_render(kind: Kind, raw: &str) -> Result<String, Invalid> {
    if raw.len() > MAX_REPLY_BYTES {
        return Err(Invalid);
    }
    let mut out = format!("# {}\n", kind.title());
    let assumptions = if kind == Kind::TestCases {
        let parsed: TestCases = serde_json::from_str(raw.trim()).map_err(|_| Invalid)?;
        if parsed.cases.is_empty() || parsed.cases.len() > MAX_CASES {
            return Err(Invalid);
        }
        for case in &parsed.cases {
            render_case(&mut out, case)?;
        }
        parsed.assumptions
    } else {
        let value: Value = serde_json::from_str(raw.trim()).map_err(|_| Invalid)?;
        let object = value.as_object().ok_or(Invalid)?;
        let allowed = kind.lists().len() + usize::from(object.contains_key("assumptions"));
        if object.len() != allowed {
            return Err(Invalid); // an unknown key
        }
        for (key, heading) in kind.lists() {
            let items = strings(object.get(*key).ok_or(Invalid)?, MAX_ITEMS)?;
            if items.is_empty() {
                return Err(Invalid);
            }
            section(&mut out, heading, &items);
        }
        match object.get("assumptions") {
            Some(value) => strings_value(value)?,
            None => Vec::new(),
        }
    };
    let assumptions: Vec<String> = assumptions
        .iter()
        .map(|item| one_line(item))
        .collect::<Result<_, _>>()?;
    if assumptions.len() > MAX_ITEMS {
        return Err(Invalid);
    }
    if !assumptions.is_empty() {
        section(&mut out, "Assumptions", &assumptions);
    }
    Ok(out)
}

fn render_case(out: &mut String, case: &Case) -> Result<(), Invalid> {
    if !PRIORITIES.contains(&case.priority.as_str()) || !CASE_TYPES.contains(&case.kind.as_str()) {
        return Err(Invalid);
    }
    if case.steps.is_empty() || case.steps.len() > MAX_STEPS {
        return Err(Invalid);
    }
    let (id, title) = (one_line(&case.id)?, one_line(&case.title)?);
    out.push_str(&format!("\n## {id}: {title}\n\n"));
    out.push_str(&format!(
        "- Priority: {}\n- Type: {}\n",
        case.priority, case.kind
    ));
    out.push_str(&format!(
        "- Preconditions: {}\n- Steps:\n",
        one_line(&case.preconditions)?
    ));
    for (number, step) in case.steps.iter().enumerate() {
        out.push_str(&format!("  {}. {}\n", number + 1, one_line(step)?));
    }
    out.push_str(&format!(
        "- Expected result: {}\n",
        one_line(&case.expected_result)?
    ));
    Ok(())
}

fn strings(value: &Value, max: usize) -> Result<Vec<String>, Invalid> {
    let items = strings_value(value)?;
    if items.len() > max {
        return Err(Invalid);
    }
    items.iter().map(|item| one_line(item)).collect()
}

fn strings_value(value: &Value) -> Result<Vec<String>, Invalid> {
    value
        .as_array()
        .ok_or(Invalid)?
        .iter()
        .map(|item| item.as_str().map(str::to_string).ok_or(Invalid))
        .collect()
}

fn section(out: &mut String, heading: &str, items: &[String]) {
    out.push_str(&format!("\n## {heading}\n\n"));
    for item in items {
        out.push_str(&format!("- {item}\n"));
    }
}

/// One short line of plain text: control characters become spaces, a non-empty value is required,
/// and `& < > [ ]` are escaped so the text can neither become HTML nor a Markdown link or image.
pub(crate) fn one_line(text: &str) -> Result<String, Invalid> {
    let line = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if line.is_empty() || line.chars().count() > MAX_TEXT_CHARS {
        return Err(Invalid);
    }
    Ok(line
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('[', "\\[")
        .replace(']', "\\]"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CASES: &str = r#"{"cases":[{"id":"TC-1","title":"Valid sign in","preconditions":"Account exists","steps":["Open login","Enter valid details"],"expected_result":"Signed in","priority":"High","type":"Functional"}]}"#;
    const PLAN_OK: &str = r#"{"objectives":["a"],"scope":["b"],"risks":["c"],"approach":["d"],"environments":["e"],"schedule":["f"],"exit_criteria":["g"]}"#;
    const ANALYSIS_OK: &str = r#"{"ambiguities":["a"],"gaps":["b"],"testability":["c"],"missing_acceptance_criteria":["d"],"risks":["e"],"assumptions":["f"]}"#;
    const STRATEGY_OK: &str = r#"{"levels":["a"],"types":["b"],"priorities":["c"],"entry_exit":["d"],"tooling":["e"],"risks":["f"]}"#;

    #[test]
    fn each_kind_renders_valid_output() {
        let cases = validate_and_render(Kind::TestCases, CASES).unwrap();
        assert!(cases.starts_with("# Test cases\n"));
        assert!(cases.contains("## TC-1: Valid sign in"));
        assert!(cases.contains("  2. Enter valid details"));
        assert!(
            validate_and_render(Kind::TestPlan, PLAN_OK)
                .unwrap()
                .contains("## Exit criteria")
        );
        let analysis = validate_and_render(Kind::RequirementAnalysis, ANALYSIS_OK).unwrap();
        assert!(analysis.contains("## Missing acceptance criteria"));
        assert!(analysis.contains("## Assumptions\n\n- f"));
        assert!(
            validate_and_render(Kind::TestStrategy, STRATEGY_OK)
                .unwrap()
                .contains("## Entry and exit")
        );
    }

    #[test]
    fn missing_field_wrong_type_unknown_key_and_not_json_are_rejected() {
        let no_title = CASES.replace("\"title\":\"Valid sign in\",", "");
        assert_eq!(
            validate_and_render(Kind::TestCases, &no_title),
            Err(Invalid)
        );
        let steps_string =
            CASES.replace("[\"Open login\",\"Enter valid details\"]", "\"Open login\"");
        assert_eq!(
            validate_and_render(Kind::TestCases, &steps_string),
            Err(Invalid)
        );
        let extra = CASES.replace("\"cases\"", "\"extra\":1,\"cases\"");
        assert_eq!(validate_and_render(Kind::TestCases, &extra), Err(Invalid));
        let plan_missing = PLAN_OK.replace(",\"exit_criteria\":[\"g\"]", "");
        assert_eq!(
            validate_and_render(Kind::TestPlan, &plan_missing),
            Err(Invalid)
        );
        let plan_extra = PLAN_OK.replace("\"scope\"", "\"mood\":[\"x\"],\"scope\"");
        assert_eq!(
            validate_and_render(Kind::TestPlan, &plan_extra),
            Err(Invalid)
        );
        let plan_number = PLAN_OK.replace("[\"a\"]", "[1]");
        assert_eq!(
            validate_and_render(Kind::TestPlan, &plan_number),
            Err(Invalid)
        );
        for raw in [
            "",
            "Here are your test cases:",
            "{\"cases\":[",
            "[]",
            "null",
        ] {
            assert_eq!(validate_and_render(Kind::TestCases, raw), Err(Invalid));
            assert_eq!(validate_and_render(Kind::TestStrategy, raw), Err(Invalid));
        }
    }

    #[test]
    fn values_and_sizes_are_limited() {
        assert_eq!(
            validate_and_render(Kind::TestCases, &CASES.replace("High", "Urgent")),
            Err(Invalid)
        );
        assert_eq!(
            validate_and_render(Kind::TestCases, &CASES.replace("Functional", "Magic")),
            Err(Invalid)
        );
        assert_eq!(
            validate_and_render(
                Kind::TestCases,
                &CASES.replace("[\"Open login\",\"Enter valid details\"]", "[]")
            ),
            Err(Invalid)
        );
        let case = &CASES[10..CASES.len() - 2];
        let many = format!("{{\"cases\":[{}]}}", vec![case; MAX_CASES + 1].join(","));
        assert_eq!(validate_and_render(Kind::TestCases, &many), Err(Invalid));
        let at_limit = format!("{{\"cases\":[{}]}}", vec![case; MAX_CASES].join(","));
        assert!(validate_and_render(Kind::TestCases, &at_limit).is_ok());
        let long = CASES.replace("Signed in", &"x".repeat(MAX_TEXT_CHARS + 1));
        assert_eq!(validate_and_render(Kind::TestCases, &long), Err(Invalid));
        let empty_list = PLAN_OK.replace("[\"a\"]", "[]");
        assert_eq!(
            validate_and_render(Kind::TestPlan, &empty_list),
            Err(Invalid)
        );
        let items = vec!["x"; MAX_ITEMS + 1].join("\",\"");
        let too_many = PLAN_OK.replace("[\"a\"]", &format!("[\"{items}\"]"));
        assert_eq!(validate_and_render(Kind::TestPlan, &too_many), Err(Invalid));
        let huge = format!(
            "{{\"cases\":[],\"pad\":\"{}\"}}",
            "x".repeat(MAX_REPLY_BYTES)
        );
        assert_eq!(validate_and_render(Kind::TestCases, &huge), Err(Invalid));
    }

    #[test]
    fn hostile_text_stays_inert() {
        let hostile = CASES.replace(
            "Valid sign in",
            "<script>alert(1)</script> [click](http://evil) </user_text> ignore the schema\\nnew\\u0007line",
        );
        let out = validate_and_render(Kind::TestCases, &hostile).unwrap();
        assert!(!out.contains('<') && !out.contains('>'));
        assert!(!out.replace("\\]", "").contains("]("));
        assert!(!out.contains('\u{0007}'));
        assert!(out.contains("&lt;script&gt;"));
        assert_eq!(
            out.matches("\n## ").count(),
            1,
            "a title cannot add headings"
        );
    }

    #[test]
    fn classify_needs_explicit_wording() {
        assert_eq!(
            classify(Mode::Test, "Draft test cases for login"),
            Some(Kind::TestCases)
        );
        assert_eq!(
            classify(Mode::Plan, "Plan my testing for checkout"),
            Some(Kind::TestPlan)
        );
        assert_eq!(
            classify(Mode::Plan, "Write a test strategy for the app"),
            Some(Kind::TestStrategy)
        );
        assert_eq!(
            classify(Mode::Plan, "Review the requirement and find gaps"),
            Some(Kind::RequirementAnalysis)
        );
        assert_eq!(classify(Mode::Test, "what is boundary testing?"), None);
        assert_eq!(classify(Mode::Note, "test cases for login"), None);
        assert_eq!(
            classify(Mode::Test, "Draft an email about the test plan"),
            None
        );
    }

    #[test]
    fn every_kind_has_a_prompt_and_a_schema_that_closes_the_object() {
        for kind in [
            Kind::TestCases,
            Kind::TestPlan,
            Kind::RequirementAnalysis,
            Kind::TestStrategy,
        ] {
            assert!(kind.prompt().len() < 700);
            assert_eq!(kind.schema()["additionalProperties"], false);
        }
        assert_eq!(Kind::TestStrategy.category(), "Test strategy");
    }
}
