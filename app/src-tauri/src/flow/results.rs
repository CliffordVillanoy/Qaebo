//! SPEC-010: what each guided flow sends to the model and how its reply becomes the card (urgent) or
//! the ticket (bug). The model only ranks checks (urgent) or writes one summary line (bug); everything
//! else comes from the user's answers or fixed rules in this file.

use serde::Deserialize;
use serde_json::{Value, json};

use super::{FlowKind, FlowState};
use crate::chat::artifacts::{Invalid, Structured, one_line};
use crate::chat::engine::{Checked, Finish};
use crate::chat::{Role, Turn};

pub const URGENT_CATEGORY: &str = "Urgent test items";
pub const BUG_CATEGORY: &str = "Bug tickets";
const MIN_ITEMS: usize = 4;
const MAX_ITEMS: usize = 10;
const MAX_NOT_COVERED: usize = 6;
const MAX_IMPACTED: usize = 6;
const SUMMARY_TARGET: usize = 80;
const SUMMARY_HARD: usize = 100;

pub fn structured(kind: FlowKind) -> Structured {
    match kind {
        FlowKind::Urgent => Structured {
            name: "urgent_change",
            category: URGENT_CATEGORY,
            prompt: format!(
                "Rank the checks for an urgent change as one JSON object and nothing else, in exactly this shape: {{\"summary\": one sentence, \"impacted\": [areas the change affects], \"items\": [{{\"text\": a short check, \"mins\": whole minutes 5 to 60, \"risk\": one of high/medium/low}}], \"not_covered\": [things these checks leave out]}}. Give {MIN_ITEMS} to {MAX_ITEMS} checks. All values are short plain text."
            ),
            schema: json!({
                "type": "object",
                "properties": {
                    "summary": {"type": "string"},
                    "impacted": {"type": "array", "items": {"type": "string"}, "maxItems": MAX_IMPACTED},
                    "items": {"type": "array", "maxItems": MAX_ITEMS, "items": {
                        "type": "object",
                        "properties": {
                            "text": {"type": "string"},
                            "mins": {"type": "integer"},
                            "risk": {"type": "string", "enum": ["high", "medium", "low"]},
                        },
                        "required": ["text", "mins", "risk"],
                        "additionalProperties": false,
                    }},
                    "not_covered": {"type": "array", "items": {"type": "string"}, "maxItems": MAX_NOT_COVERED},
                },
                "required": ["summary", "impacted", "items", "not_covered"],
                "additionalProperties": false,
            }),
        },
        FlowKind::Bug => Structured {
            name: "bug_summary",
            category: BUG_CATEGORY,
            prompt: format!(
                "Write the bug summary as one JSON object and nothing else, in exactly this shape: {{\"summary\": one line}}. Use the form: Area – what fails – condition. At most {SUMMARY_TARGET} characters. Say what is wrong, not why, and do not suggest a fix."
            ),
            schema: json!({
                "type": "object",
                "properties": {"summary": {"type": "string"}},
                "required": ["summary"],
                "additionalProperties": false,
            }),
        },
    }
}

/// Everything the engine needs to run the flow's reply: the schema, the user turn and how the reply is checked.
pub fn prepare(flow: &FlowState) -> (Structured, Vec<Turn>, Finish) {
    let state = flow.clone();
    let finish = match flow.kind {
        FlowKind::Urgent => Finish {
            check: Box::new(move |raw| Ok(urgent_card(&state, raw).map(Checked::from)?)),
            accept_cut: false,
        },
        FlowKind::Bug => Finish {
            check: Box::new(move |raw| Ok(bug_ticket(&state, raw).into())),
            accept_cut: true,
        },
    };
    let turn = Turn {
        role: Role::User,
        text: user_turn(flow),
    };
    (structured(flow.kind), vec![turn], finish)
}

/// The single user turn for the model: the topic and the answers, labelled. Skipped answers are left out.
pub fn user_turn(flow: &FlowState) -> String {
    let mut out = String::new();
    if !flow.topic.is_empty() {
        out.push_str(&format!("Request: {}\n", flow.topic));
    }
    let defs: &[super::Question] = match flow.kind {
        FlowKind::Urgent => &super::URGENT,
        FlowKind::Bug => &super::BUG,
    };
    for (question, answer) in defs.iter().zip(&flow.answers) {
        if let Some(answer) = answer {
            out.push_str(&format!("{}: {answer}\n", question.text));
        }
    }
    out
}

// ---------- urgent ----------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawItem {
    text: String,
    mins: i64,
    risk: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawUrgent {
    summary: String,
    impacted: Vec<String>,
    items: Vec<RawItem>,
    not_covered: Vec<String>,
}

fn risk_rank(risk: &str) -> Option<u8> {
    match risk {
        "high" => Some(0),
        "medium" => Some(1),
        "low" => Some(2),
        _ => None,
    }
}

fn answer_chip(flow: &FlowState, key: &str) -> Option<String> {
    flow.answer_of(key)
        .filter(|a| *a != "Other")
        .map(str::to_string)
}

/// Builds the card JSON the UI draws (the UI adds the open/closed state).
pub fn urgent_card(flow: &FlowState, raw: &str) -> Result<String, Invalid> {
    let parsed: RawUrgent = serde_json::from_str(raw.trim()).map_err(|_| Invalid)?;
    if !(MIN_ITEMS..=MAX_ITEMS).contains(&parsed.items.len())
        || parsed.impacted.len() > MAX_IMPACTED
        || parsed.not_covered.len() > MAX_NOT_COVERED
    {
        return Err(Invalid);
    }
    let mut items = Vec::new();
    for item in &parsed.items {
        if !(5..=60).contains(&item.mins) {
            return Err(Invalid);
        }
        items.push((
            one_line(&item.text)?,
            item.mins,
            risk_rank(&item.risk).ok_or(Invalid)?,
            item.risk.clone(),
        ));
    }
    // Stable: the model's order is kept inside one risk level.
    items.sort_by_key(|item| item.2);

    let time = flow.answer_of("time");
    let area = flow.answer_of("area");
    let today = flow.answer_of("today");
    let must_count = match time {
        Some("1 hour") => 2,
        Some("1 day") => 4,
        _ => 3,
    }
    .min(items.len() - 1);
    let budget = match time {
        Some("1 hour") => 60,
        Some("1 day") => 480,
        _ => 180,
    };
    let row = |(text, mins, _, risk): &(String, i64, u8, String)| json!({"text": text, "mins": mins, "risk": risk});
    let must: Vec<Value> = items[..must_count].iter().map(row).collect();
    let defer: Vec<Value> = items[must_count..].iter().map(row).collect();

    let mut at = 0;
    let mut plan: Vec<Value> = items[..must_count]
        .iter()
        .map(|(text, mins, ..)| {
            let entry = json!({"at": format!("{at}–{} min", at + mins), "text": text});
            at += mins;
            entry
        })
        .collect();
    plan.push(json!({"at": format!("{at}–{} min", budget.min(at + 15)), "text": "Write up results and tell the team"}));
    let must_mins = at;

    let time_label = time
        .filter(|t| *t != "Other")
        .map(|t| if t == "1 day" { "a day" } else { t });
    let assumptions = [
        match time_label {
            Some(label) => format!("You have about {label}."),
            None => "You did not say how much time you have, so I assumed about 3 hours.".into(),
        },
        match area.filter(|a| *a != "Other") {
            Some(area) => format!("The change touches {}.", area.to_lowercase()),
            None => "You did not say what the change touches, so I used the main flow.".into(),
        },
        if today == Some("Yes") {
            "The change goes out today.".into()
        } else {
            "The release date is not fixed, so I ranked by risk only.".into()
        },
        "The change is already built and in a test build.".into(),
    ];
    let basis: Vec<String> = [
        answer_chip(flow, "time"),
        answer_chip(flow, "area"),
        (today == Some("Yes")).then(|| "Going out today".to_string()),
    ]
    .into_iter()
    .flatten()
    .collect();
    let lines = |list: &[String]| {
        list.iter()
            .map(|s| one_line(s))
            .collect::<Result<Vec<_>, _>>()
    };
    let summary = format!(
        "{} The must-do checks take about {must_mins} min.",
        one_line(&parsed.summary)?.trim_end_matches('.').to_string() + "."
    );
    Ok(json!({
        "title": "Urgent-change analysis",
        "basis": if basis.is_empty() { "Based on my assumptions".to_string() } else { basis.join(" · ") },
        "must": must,
        "defer": defer,
        "summary": summary,
        "impacted": lines(&parsed.impacted)?,
        "plan": plan,
        "assumptions": assumptions,
        "notCovered": lines(&parsed.not_covered)?,
    })
    .to_string())
}

// ---------- bug ----------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSummary {
    summary: String,
}

const CAUSE_WORDS: [&str; 5] = ["because", "caused by", "due to", "probably", "likely"];
const FIX_WORDS: [&str; 4] = ["should", "fix", "needs to", "must be"];
const VAGUE_WORDS: [&str; 3] = ["broken", "not working", "doesn't work"];

/// The FR-68 summary rule: one line, "Area – what – condition", no cause, no fix, nothing vague.
fn valid_summary(text: &str) -> Option<String> {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = line.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    let parts = line.split(" – ").count().max(line.split(" - ").count());
    let ok = line.chars().count() <= SUMMARY_HARD
        && !line.is_empty()
        && parts >= 2
        && !line
            .chars()
            .any(|c| matches!(c, '<' | '>' | '\n') || c.is_control())
        && !line.contains("](")
        && !has(&CAUSE_WORDS)
        && !has(&FIX_WORDS)
        && !has(&VAGUE_WORDS);
    ok.then_some(line)
}

fn first_sentence(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = flat.find(['.', '!', '?']).map_or(flat.len(), |i| i + 1);
    flat[..end].trim_end_matches(['.', '!', '?']).to_string()
}

fn shorten(text: &str) -> String {
    if text.chars().count() <= SUMMARY_TARGET {
        return text.to_string();
    }
    let cut: String = text.chars().take(SUMMARY_TARGET - 1).collect();
    format!("{}…", cut.trim_end())
}

/// FR-68 fallback, in order: the first sentence of what actually happened, of what was expected, "Bug in <platform>".
pub fn fallback_title(flow: &FlowState) -> String {
    for key in ["act", "exp"] {
        if let Some(answer) = flow.answer_of(key) {
            let sentence = first_sentence(answer);
            if !sentence.is_empty() {
                return shorten(&sentence);
            }
        }
    }
    format!(
        "Bug in {}",
        flow.answer_of("platform").unwrap_or("the product")
    )
}

fn numbered(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let user_numbered = lines.iter().any(|l| {
        let digits = l.chars().take_while(char::is_ascii_digit).count();
        digits > 0 && matches!(l[digits..].chars().next(), Some('.' | ')'))
    });
    if user_numbered {
        lines.join("\n")
    } else {
        lines
            .iter()
            .enumerate()
            .map(|(i, l)| format!("{}. {l}", i + 1))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Builds the ticket JSON. Never fails: a bad or missing model line falls back to the user's own words.
pub fn bug_ticket(flow: &FlowState, raw: &str) -> String {
    let model_line = serde_json::from_str::<RawSummary>(raw.trim())
        .ok()
        .and_then(|s| valid_summary(&s.summary));
    let title = model_line.unwrap_or_else(|| fallback_title(flow));
    let platform = match (flow.answer_of("platform"), flow.answer_of("layer")) {
        (Some(p), Some(l)) => format!("{p} · {l}"),
        (Some(p), None) => p.to_string(),
        (None, _) => "Not provided".to_string(),
    };
    let skipped = flow.answers.iter().enumerate().any(|(i, a)| {
        a.is_none()
            && !(flow.kind == FlowKind::Bug
                && super::BUG[i].key == "layer"
                && matches!(flow.answer_of("platform"), Some("API" | "Database")))
    });
    let mut ticket = json!({
        "title": title,
        "platform": platform,
        "basis": if skipped { "Some answers were skipped." } else { "Based on your answers." },
    });
    for (field, key) in [
        ("env", "env"),
        ("build", "build"),
        ("sev", "sev"),
        ("pri", "pri"),
        ("exp", "exp"),
        ("act", "act"),
    ] {
        if let Some(value) = flow.answer_of(key) {
            ticket[field] = json!(value);
        }
    }
    if let Some(steps) = flow.answer_of("steps") {
        ticket["steps"] = json!(numbered(steps));
    }
    ticket.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn urgent_flow(time: Option<&str>, area: Option<&str>, today: Option<&str>) -> FlowState {
        let mut flow = FlowState::new(FlowKind::Urgent, "payment fix");
        for a in [time, area, today] {
            flow.answer(a).unwrap();
        }
        flow
    }

    const MODEL: &str = r#"{"summary":"A change to payments","impacted":["Checkout"],"items":[
        {"text":"Low one","mins":5,"risk":"low"},{"text":"High one","mins":15,"risk":"high"},
        {"text":"Medium one","mins":10,"risk":"medium"},{"text":"High two","mins":20,"risk":"high"},
        {"text":"Medium two","mins":10,"risk":"medium"},{"text":"Low two","mins":5,"risk":"low"}],
        "not_covered":["Load"]}"#;

    fn card(flow: &FlowState, raw: &str) -> Value {
        serde_json::from_str(&urgent_card(flow, raw).unwrap()).unwrap()
    }

    #[test]
    fn items_are_ranked_by_risk_and_must_count_follows_the_time_answer() {
        for (time, must) in [
            (Some("1 hour"), 2),
            (Some("3 hours"), 3),
            (Some("1 day"), 4),
            (None, 3),
            (Some("Other"), 3),
        ] {
            let c = card(&urgent_flow(time, Some("Payments"), Some("Yes")), MODEL);
            assert_eq!(c["must"].as_array().unwrap().len(), must, "{time:?}");
            assert_eq!(c["defer"].as_array().unwrap().len(), 6 - must);
        }
        let c = card(
            &urgent_flow(Some("1 hour"), Some("Payments"), Some("Yes")),
            MODEL,
        );
        assert_eq!(c["must"][0]["text"], "High one");
        assert_eq!(c["must"][1]["text"], "High two");
        assert_eq!(
            c["defer"][0]["text"], "Medium one",
            "stable inside a risk level"
        );
        assert_eq!(c["plan"][0]["at"], "0–15 min");
        assert_eq!(c["plan"][1]["at"], "15–35 min");
        assert_eq!(
            c["plan"][2],
            json!({"at": "35–50 min", "text": "Write up results and tell the team"})
        );
        assert_eq!(c["basis"], "1 hour · Payments · Going out today");
    }

    #[test]
    fn skipped_answers_become_stated_assumptions() {
        let c = card(&urgent_flow(None, None, None), MODEL);
        assert_eq!(c["basis"], "Based on my assumptions");
        let a = c["assumptions"].as_array().unwrap();
        assert!(a[0].as_str().unwrap().contains("assumed about 3 hours"));
        assert!(a[1].as_str().unwrap().contains("main flow"));
        assert!(a[2].as_str().unwrap().contains("ranked by risk only"));
    }

    #[test]
    fn invalid_urgent_output_is_rejected_as_a_whole() {
        let flow = urgent_flow(Some("3 hours"), Some("Data"), Some("Yes"));
        let few = r#"{"summary":"s","impacted":[],"items":[{"text":"a","mins":5,"risk":"low"}],"not_covered":[]}"#;
        for bad in [
            "not json",
            few,
            &MODEL.replace(r#""mins":15"#, r#""mins":500"#),
            &MODEL.replace(r#""mins":15"#, r#""mins":2"#),
            &MODEL.replace(r#""risk":"high""#, r#""risk":"urgent""#),
            &MODEL.replace(r#""not_covered""#, r#""extra":1,"not_covered""#),
            &MODEL.replace("High one", ""),
            &MODEL[..MODEL.len() - 30],
        ] {
            assert_eq!(urgent_card(&flow, bad), Err(Invalid), "{bad}");
        }
    }

    #[test]
    fn hostile_urgent_text_is_escaped() {
        let flow = urgent_flow(Some("3 hours"), None, None);
        let hostile = MODEL.replace("High one", "<script>x</script> [a](http://evil)");
        let out = urgent_card(&flow, &hostile).unwrap();
        assert!(!out.contains('<') && !out.replace("\\\\]", "").contains("]("));
    }

    fn bug_flow(answers: [Option<&str>; 9]) -> FlowState {
        let mut flow = FlowState::new(FlowKind::Bug, "bug ticket");
        for a in answers {
            if flow.is_ready() {
                break;
            }
            flow.answer(a).unwrap();
        }
        flow
    }

    #[test]
    fn a_good_model_summary_is_used_and_the_rest_comes_from_the_answers() {
        let flow = bug_flow([
            Some("Web"),
            Some("Frontend"),
            Some("Test"),
            Some("2.4.1"),
            Some("High"),
            Some("Highest"),
            Some("open page\nclick pay"),
            Some("Paid"),
            Some("Error shown"),
        ]);
        let t: Value = serde_json::from_str(&bug_ticket(
            &flow,
            r#"{"summary":"Checkout – Pay button does nothing – on second click"}"#,
        ))
        .unwrap();
        assert_eq!(
            t["title"],
            "Checkout – Pay button does nothing – on second click"
        );
        assert_eq!(t["platform"], "Web · Frontend");
        assert_eq!(t["steps"], "1. open page\n2. click pay");
        assert_eq!(t["basis"], "Based on your answers.");
        assert_eq!(t["env"], "Test");
    }

    #[test]
    fn every_fallback_step_works_in_order() {
        let none = [None; 9];
        let ticket = |flow: &FlowState, raw: &str| {
            serde_json::from_str::<Value>(&bug_ticket(flow, raw)).unwrap()
        };
        // 1. first sentence of what actually happened
        let mut a = none;
        a[7] = Some("It worked.");
        a[8] = Some("Page crashes on save. Then the app freezes.");
        assert_eq!(
            ticket(&bug_flow(a), "prose")["title"],
            "Page crashes on save"
        );
        // 2. first sentence of what was expected
        a[8] = None;
        assert_eq!(ticket(&bug_flow(a), "{}")["title"], "It worked");
        // 3. "Bug in <platform>"
        let mut b = none;
        b[0] = Some("API");
        assert_eq!(ticket(&bug_flow(b), "")["title"], "Bug in API");
        // long sentence is shortened
        let long = "x".repeat(300);
        let mut c = none;
        c[8] = Some(&long);
        let title = ticket(&bug_flow(c), "")["title"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(title.chars().count() <= SUMMARY_TARGET && title.ends_with('…'));
    }

    #[test]
    fn a_bad_model_summary_falls_back_silently() {
        let mut a = [None; 9];
        a[8] = Some("Wrong total");
        let flow = bug_flow(a);
        for bad in [
            "Checkout – total wrong because of rounding",
            "Checkout – should show the right total",
            "Checkout – broken",
            "no separator at all",
            "Checkout – <b>total</b> wrong",
            "Checkout – [x](http://e) wrong",
            &format!("Checkout – {}", "w".repeat(120)),
            "not json",
        ] {
            let raw = if bad.starts_with("not") {
                bad.to_string()
            } else {
                json!({"summary": bad}).to_string()
            };
            let t: Value = serde_json::from_str(&bug_ticket(&flow, &raw)).unwrap();
            assert_eq!(t["title"], "Wrong total", "{bad}");
        }
    }

    #[test]
    fn skipped_fields_are_left_out_and_basis_says_so() {
        let flow = bug_flow([None; 9]);
        let t: Value = serde_json::from_str(&bug_ticket(&flow, "")).unwrap();
        assert_eq!(t["platform"], "Not provided");
        assert_eq!(t["basis"], "Some answers were skipped.");
        assert!(t.get("env").is_none() && t.get("steps").is_none());
        assert_eq!(t["title"], "Bug in the product");
    }

    #[test]
    fn user_numbered_steps_are_kept_and_api_has_no_layer() {
        let flow = bug_flow([
            Some("API"),
            Some("Test"),
            Some("1"),
            Some("High"),
            Some("High"),
            Some("1. call\n2) check"),
            Some("a"),
            Some("b"),
            None,
        ]);
        let t: Value = serde_json::from_str(&bug_ticket(&flow, "")).unwrap();
        assert_eq!(t["platform"], "API");
        assert_eq!(t["steps"], "1. call\n2) check");
    }

    #[test]
    fn the_model_turn_holds_labelled_answers_only() {
        let flow = urgent_flow(Some("1 hour"), None, Some("Yes"));
        let turn = user_turn(&flow);
        assert!(
            turn.contains("Request: payment fix")
                && turn.contains("How much time do you have?: 1 hour")
        );
        assert!(!turn.contains("What does the change touch?"));
    }
}
