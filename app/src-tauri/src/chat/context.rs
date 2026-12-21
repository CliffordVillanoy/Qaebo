//! FR-33: fit the conversation into the usable context. Provisional v0 numbers; tune after real-model tests.

use super::{Role, Turn};

/// Context size the server is started with (`--ctx-size`).
pub const CTX_SIZE: u32 = 4096;
/// Most input (system prompt plus conversation) sent to the model, in estimated tokens.
pub const INPUT_BUDGET_TOKENS: usize = 3000;
/// Longest reply the model may write, in tokens.
pub const N_PREDICT: u32 = 1024;
/// Structured artifacts (SPEC-009) are JSON and need more room for the reply and less for the input.
pub const STRUCTURED_INPUT_BUDGET_TOKENS: usize = 2000;
pub const STRUCTURED_N_PREDICT: u32 = 2048;
/// No tokenizer is bundled, so a token is estimated as four characters.
const CHARS_PER_TOKEN: usize = 4;

const _: () = assert!(INPUT_BUDGET_TOKENS + N_PREDICT as usize <= CTX_SIZE as usize);
const _: () =
    assert!(STRUCTURED_INPUT_BUDGET_TOKENS + STRUCTURED_N_PREDICT as usize <= CTX_SIZE as usize);

pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(CHARS_PER_TOKEN)
}

pub struct Fitted {
    pub turns: Vec<Turn>,
    /// True when anything was left out, so the user is told (never silent).
    pub trimmed: bool,
}

/// Keeps the most recent turns that fit `budget`. The newest turn is always kept; when it is too long
/// alone, its beginning is cut and the most recent part stays. A reply cannot open the conversation.
pub fn fit(turns: Vec<Turn>, budget: usize) -> Fitted {
    let mut kept: Vec<Turn> = Vec::new();
    let (mut used, mut trimmed) = (0, false);
    for mut turn in turns.into_iter().rev() {
        let cost = estimate_tokens(&turn.text);
        if kept.is_empty() && cost > budget {
            turn.text = tail(&turn.text, budget * CHARS_PER_TOKEN);
            used = budget;
            trimmed = true;
        } else if used + cost <= budget {
            used += cost;
        } else {
            trimmed = true;
            break;
        }
        kept.push(turn);
    }
    kept.reverse();
    while kept.len() > 1 && kept[0].role == Role::Assistant {
        kept.remove(0);
        trimmed = true;
    }
    Fitted {
        turns: kept,
        trimmed,
    }
}

/// The last `max_chars` characters of `text`, cut on a character boundary.
fn tail(text: &str, max_chars: usize) -> String {
    let skip = text.chars().count().saturating_sub(max_chars);
    let start = text.char_indices().nth(skip).map_or(0, |(index, _)| index);
    text[start..].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(role: Role, text: &str) -> Turn {
        Turn {
            role,
            text: text.into(),
        }
    }

    #[test]
    fn short_conversation_is_untouched() {
        let turns = vec![turn(Role::User, "hi"), turn(Role::Assistant, "hello")];
        let fitted = fit(turns.clone(), 100);
        assert_eq!(fitted.turns, turns);
        assert!(!fitted.trimmed);
    }

    #[test]
    fn oldest_turns_go_first_and_it_is_reported() {
        let old = "a".repeat(400); // 100 tokens
        let turns = vec![
            turn(Role::User, &old),
            turn(Role::Assistant, &old),
            turn(Role::User, "new question"),
        ];
        let fitted = fit(turns, 120);
        assert!(fitted.trimmed);
        assert_eq!(fitted.turns, vec![turn(Role::User, "new question")]);
    }

    #[test]
    fn a_single_huge_message_keeps_its_most_recent_part() {
        let text = format!("{}{}", "x".repeat(1000), "END");
        let fitted = fit(vec![turn(Role::User, &text)], 10);
        assert!(fitted.trimmed);
        assert_eq!(fitted.turns[0].text.chars().count(), 40);
        assert!(fitted.turns[0].text.ends_with("END"));
    }

    #[test]
    fn cutting_never_splits_a_character() {
        let text = "é".repeat(100);
        let fitted = fit(vec![turn(Role::User, &text)], 5);
        assert_eq!(fitted.turns[0].text, "é".repeat(20));
    }

    #[test]
    fn a_reply_never_opens_the_conversation() {
        let turns = vec![
            turn(Role::User, &"u".repeat(40)),
            turn(Role::Assistant, "short"),
            turn(Role::User, &"v".repeat(40)),
        ];
        // Budget fits the reply and the last question but not the first question.
        let fitted = fit(turns, 12);
        assert!(fitted.trimmed);
        assert_eq!(fitted.turns.len(), 1);
        assert_eq!(fitted.turns[0].role, Role::User);
    }
}
