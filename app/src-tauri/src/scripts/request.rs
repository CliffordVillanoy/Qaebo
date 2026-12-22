//! Is this a request for a script or for a review of one, and in which language (FR-53, FR-54).

use crate::chat::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    TypeScript,
    JavaScript,
    Python,
    Java,
    CSharp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Generate(Language),
    Review,
}

/// Asking for one of these before "script" asks for that, not for a script.
const OTHER_REQUESTS: [&str; 7] = [
    "test case",
    "test plan",
    "test data",
    "test strategy",
    "testing strategy",
    "requirement",
    "email about",
];
const VERBS: [&str; 8] = [
    "write", "generate", "create", "make", "give", "need", "selenium", "cypress",
];

/// The user's own words of a review: everything before the first line break or colon. What follows is the
/// pasted script, which is data.
pub fn instruction(text: &str) -> &str {
    let end = text.find(['\n', ':']).unwrap_or(text.len());
    text[..end].trim_end()
}

pub fn detect(mode: Mode, text: &str) -> Option<Request> {
    if mode == Mode::Note {
        return None;
    }
    let lower = text.to_lowercase();
    let head = instruction(&lower);
    // "://" would end the instruction of a generation request early, so generation reads the whole text.
    if head.starts_with("review")
        || head.contains("review this")
        || head.contains("review my")
        || head.contains("code review")
    {
        let about_code = ["script", "code", "playwright"]
            .iter()
            .any(|word| head.contains(word));
        if about_code && !head.contains("requirement") {
            return Some(Request::Review);
        }
    }
    let at = lower
        .find("script")
        .or_else(|| lower.find("playwright"))
        .or_else(|| lower.find("selenium"))
        .or_else(|| lower.find("cypress"))?;
    let other_first = OTHER_REQUESTS
        .iter()
        .any(|other| lower.find(other).is_some_and(|o| o < at));
    let asks = lower
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| VERBS.contains(&word));
    let named = lower.starts_with("playwright script");
    ((asks || named) && !other_first).then(|| Request::Generate(language(&lower)))
}

fn language(lower: &str) -> Language {
    let has = |any: &[&str]| {
        lower
            .split(|c: char| !c.is_alphanumeric() && c != '#')
            .any(|word| any.contains(&word))
    };
    if has(&["javascript", "js"]) {
        Language::JavaScript
    } else if has(&["python"]) {
        Language::Python
    } else if has(&["java"]) {
        Language::Java
    } else if has(&["c#", "csharp"]) {
        Language::CSharp
    } else {
        Language::TypeScript
    }
}
