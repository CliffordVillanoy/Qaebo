//! The last check on generated data before it is shown or saved.

use super::generate::CARDS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finding {
    CardNumber,
    NationalId,
    Secret,
    EmailDomain,
}

pub fn scan(output: &str) -> Result<(), Finding> {
    if has_secret(output) {
        return Err(Finding::Secret);
    }
    if has_national_id(output) {
        return Err(Finding::NationalId);
    }
    if has_card_number(output) {
        return Err(Finding::CardNumber);
    }
    if has_real_email_domain(output) {
        return Err(Finding::EmailDomain);
    }
    Ok(())
}

/// A run of digits, allowing one space or hyphen between them as cards are written.
fn has_card_number(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut digits = String::new();
    for (at, &b) in bytes.iter().enumerate() {
        if b.is_ascii_digit() {
            digits.push(char::from(b));
            continue;
        }
        let joins = matches!(b, b' ' | b'-')
            && !digits.is_empty()
            && bytes.get(at + 1).is_some_and(u8::is_ascii_digit);
        if !joins {
            if card_like(&digits) {
                return true;
            }
            digits.clear();
        }
    }
    card_like(&digits)
}

fn card_like(digits: &str) -> bool {
    (13..=19).contains(&digits.len()) && luhn(digits) && !CARDS.contains(&digits)
}

fn luhn(digits: &str) -> bool {
    let sum: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(at, b)| {
            let d = u32::from(b - b'0') * if at % 2 == 1 { 2 } else { 1 };
            if d > 9 { d - 9 } else { d }
        })
        .sum();
    sum.is_multiple_of(10)
}

/// US social security number shape, 123-45-6789.
fn has_national_id(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.windows(11).enumerate().any(|(at, w)| {
        w.iter().enumerate().all(|(i, b)| {
            if i == 3 || i == 6 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        }) && !(at > 0 && bytes[at - 1].is_ascii_digit())
            && !bytes.get(at + 11).is_some_and(u8::is_ascii_digit)
    })
}

pub(crate) fn has_secret(text: &str) -> bool {
    let after = |prefix: &str, wanted: usize, ok: fn(char) -> bool| {
        text.match_indices(prefix).any(|(at, _)| {
            text[at + prefix.len()..]
                .chars()
                .take_while(|&c| ok(c))
                .count()
                >= wanted
        })
    };
    after("sk_live_", 8, |c| c.is_ascii_alphanumeric())
        || after("sk_test_", 8, |c| c.is_ascii_alphanumeric())
        || after("AKIA", 16, |c| c.is_ascii_uppercase() || c.is_ascii_digit())
        || after("ghp_", 20, |c| c.is_ascii_alphanumeric())
        || text.match_indices("eyJ").any(|(at, _)| {
            let body = text[at..]
                .chars()
                .take_while(|&c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
                .count();
            body >= 13 && text[at + body..].starts_with('.')
        })
        || (text.contains("-----BEGIN") && text.contains("PRIVATE KEY"))
}

fn has_real_email_domain(text: &str) -> bool {
    let is_domain = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-');
    text.match_indices('@').any(|(at, _)| {
        let named = text[..at]
            .chars()
            .next_back()
            .is_some_and(|c| !c.is_whitespace());
        let domain: String = text[at + 1..]
            .chars()
            .take_while(|&c| is_domain(c))
            .collect();
        let domain = domain.trim_end_matches('.').to_lowercase();
        named && domain.contains('.') && domain != "example.com" && domain != "example.org"
    })
}
