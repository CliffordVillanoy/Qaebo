//! Removes hardcoded credentials from a pasted script before the model sees it (FR-54): a credential is
//! flagged, never repeated. It errs on the side of removing: a flagged line loses all its string values.

use super::scan::{CREDENTIAL_NAMES, literal_credential};
use crate::testdata::scan::has_secret;

const REDACTED: &str = "<redacted>";

/// The text without its credentials, and whether any was found.
pub fn redact(text: &str) -> (String, bool) {
    let mut found = false;
    // The previous line named a credential and was not finished: its value is on this line.
    let mut carried = false;
    let lines: Vec<String> = text
        .split('\n')
        .map(|line| {
            let lower = line.to_lowercase();
            let named = CREDENTIAL_NAMES.iter().any(|name| lower.contains(name));
            let comment = lower.trim_start().starts_with(['/', '#', '*']);
            let flagged = carried
                || literal_credential(&lower)
                || has_secret(line)
                || (lower.contains("://") && lower.contains('@'))
                || (comment && named);
            carried = named && line.trim_end().ends_with(['=', ':', '(', ',']);
            if !flagged {
                return line.to_string();
            }
            found = true;
            let without = blank_strings(line);
            if comment || without == line {
                REDACTED.to_string()
            } else {
                without
            }
        })
        .collect();
    let clean = lines.join("\n");
    (clean, found)
}

fn blank_strings(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        out.push(c);
        if !matches!(c, '"' | '\'' | '`') {
            continue;
        }
        out.push_str(REDACTED);
        let mut escaped = false;
        for inner in chars.by_ref() {
            if inner == c && !escaped {
                out.push(c);
                break;
            }
            escaped = inner == '\\' && !escaped;
        }
    }
    out
}
