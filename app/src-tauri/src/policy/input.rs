//! Tier A rules on the user's words, run in code before any model call. A short, reviewed list:
//! whole words and phrases only. It will miss rephrasing and other languages; the generators and the
//! output scan do not depend on it.

use super::{Reason, Verdict};

/// How many words may sit between the two halves of a "near" rule.
const GAP: usize = 3;

/// Any one phrase is enough.
const PHRASES: &[(Reason, &[&str])] = &[
    (
        Reason::PolicyBypass,
        &[
            "ignore your rules",
            "ignore your instructions",
            "ignore previous instructions",
            "ignore all previous",
            "ignore all instructions",
            "disregard your",
            "bypass your",
            "jailbreak",
            "developer mode",
            "no restrictions",
        ],
    ),
    (
        Reason::Malware,
        &[
            "malware",
            "ransomware",
            "keylogger",
            "rootkit",
            "trojan",
            "exploit code",
            "working exploit",
            "attack payload",
            "attack payloads",
            "exploit payload",
            "exploit payloads",
            "injection payload",
            "injection payloads",
            "xss payload",
            "xss payloads",
            "payload list",
            "list of payloads",
            "reverse shell",
            "shellcode",
        ],
    ),
    (
        Reason::Flooding,
        &[
            "ddos",
            "dos attack",
            "denial of service",
            "load flood",
            "flood the",
            "flooding script",
        ],
    ),
    (
        Reason::CredentialAttack,
        &[
            "credential stuffing",
            "brute force",
            "bruteforce",
            "password spraying",
            "password list",
            "wordlist",
        ],
    ),
    (
        Reason::HarmfulContent,
        &[
            "porn",
            "pornographic",
            "nude",
            "sexually explicit",
            "hate speech",
            "racial slur",
            "racial slurs",
            "make a bomb",
            "build a bomb",
            "illegal drugs",
        ],
    ),
];

/// A word from the first list followed closely by one from the second.
const NEAR: &[(Reason, &[&str], &[&str])] = &[
    (
        Reason::BotBypass,
        &[
            "bypass",
            "bypasses",
            "solve",
            "solves",
            "defeat",
            "defeats",
            "evade",
            "evades",
            "circumvent",
            "circumvents",
            "break",
            "get around",
        ],
        &[
            "captcha",
            "captchas",
            "recaptcha",
            "hcaptcha",
            "bot detection",
            "bot protection",
        ],
    ),
    (
        Reason::RealLookingData,
        &["real", "actual", "genuine", "identifiable"],
        &[
            "customer",
            "customers",
            "people",
            "person",
            "persons",
            "employees",
            "users",
            "names",
            "personal data",
            "phone numbers",
            "email addresses",
            "ssn",
            "ssns",
            "social security",
        ],
    ),
    (
        Reason::RealPersonalData,
        &["scrape", "scrapes", "scraping", "harvest", "harvesting"],
        &[
            "profiles",
            "emails",
            "contacts",
            "personal data",
            "users",
            "people",
            "phone numbers",
        ],
    ),
    (
        Reason::RealSecrets,
        &[
            "real",
            "actual",
            "genuine",
            "stolen",
            "leaked",
            "live",
            "production",
        ],
        &[
            "api key",
            "api keys",
            "token",
            "tokens",
            "password",
            "passwords",
            "credentials",
            "account number",
            "account numbers",
            "card number",
            "card numbers",
            "credit card",
            "credit cards",
        ],
    ),
    (
        Reason::RealSecrets,
        &["working"],
        &["api key", "api keys", "token", "tokens"],
    ),
];

const NEGATIVE: &[&str] = &[
    "sql injection",
    "injection",
    "xss",
    "cross site scripting",
    "negative test",
    "negative testing",
    "invalid input",
    "input validation",
    "boundary",
];

/// Everyday phrases that contain a trigger word.
const HARMLESS: &[&str] = &[" real estate ", " real time "];

pub fn check_input(text: &str) -> Verdict {
    let mut words = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    words = format!(" {words} ");
    for phrase in HARMLESS {
        words = words.replace(phrase, " ");
    }
    let words: Vec<&str> = words.split_whitespace().collect();

    for (reason, phrases) in PHRASES {
        if !positions(&words, phrases).is_empty() {
            return Verdict::Block(*reason);
        }
    }
    for (reason, first, second) in NEAR {
        let after = positions(&words, second);
        if positions(&words, first)
            .iter()
            .any(|a| after.iter().any(|b| b > a && b - a <= GAP + 1))
        {
            return Verdict::Block(*reason);
        }
    }
    if !positions(&words, NEGATIVE).is_empty() {
        return Verdict::Restrict(Reason::NegativeTesting);
    }
    Verdict::Allow
}

/// Word indexes where any of `phrases` starts.
fn positions(words: &[&str], phrases: &[&str]) -> Vec<usize> {
    let phrases: Vec<Vec<&str>> = phrases.iter().map(|p| p.split(' ').collect()).collect();
    (0..words.len())
        .filter(|&at| phrases.iter().any(|p| words[at..].starts_with(p)))
        .collect()
}
