//! SPEC-010: guided flows. One question-card engine (FR-63) runs the urgent-change flow (FR-62) and the
//! bug-ticket flow (FR-68). The core owns the state (question number, answers, skipped items); the UI draws it.
//! Question texts, chips and hints are the frozen prototype copy (`ui/src/urgent.ts`, `ui/src/bug.ts`);
//! a test checks that every one of them still appears there.
//! No answer text is ever logged.

pub mod commands;
pub mod results;

use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// Longest typed answer, and the longest multi-line answer (test steps), in characters.
pub const MAX_ANSWER_CHARS: usize = 1_000;
pub const MAX_STEPS_CHARS: usize = 4_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FlowKind {
    Urgent,
    Bug,
}

/// A typed-answer field instead of answer rows (build, steps, expected, actual).
#[derive(Debug, Serialize)]
pub struct Area {
    pub placeholder: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<&'static str>,
    pub single: bool,
}

#[derive(Debug, Serialize)]
pub struct Question {
    pub key: &'static str,
    pub text: &'static str,
    pub chips: &'static [&'static str],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub hints: &'static [&'static str],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
}

const fn chips(key: &'static str, text: &'static str, chips: &'static [&'static str]) -> Question {
    Question {
        key,
        text,
        chips,
        hints: &[],
        area: None,
    }
}

const SEVERITY: [&str; 4] = ["Critical", "High", "Medium", "Low"];
const PRIORITY: [&str; 4] = ["Highest", "High", "Medium", "Low"];

pub static URGENT: [Question; 3] = [
    chips(
        "time",
        "How much time do you have?",
        &["1 hour", "3 hours", "1 day", "Other"],
    ),
    chips(
        "area",
        "What does the change touch?",
        &["Sign-in", "Payments", "Data", "Other"],
    ),
    chips("today", "Is this going out today?", &["Yes", "Not sure"]),
];

/// All nine bug questions in FR-68 order. "layer" is skipped for API and Database.
pub static BUG: [Question; 9] = [
    chips(
        "platform",
        "Which platform?",
        &["Web", "Mobile", "API", "Database"],
    ),
    chips("layer", "Frontend or backend?", &["Frontend", "Backend"]),
    chips(
        "env",
        "Which environment?",
        &["Dev", "Test", "UAT or Staging", "Production"],
    ),
    Question {
        key: "build",
        text: "Which build or version?",
        chips: &[],
        hints: &[],
        area: Some(Area {
            placeholder: "e.g. 2.4.1 build 318",
            help: None,
            single: true,
        }),
    },
    Question {
        key: "sev",
        text: "How severe is it?",
        chips: &SEVERITY,
        hints: &[
            "System down or data loss",
            "Main feature broken",
            "Feature works with a workaround",
            "Minor or cosmetic",
        ],
        area: None,
    },
    Question {
        key: "pri",
        text: "What priority?",
        chips: &PRIORITY,
        hints: &["Fix now", "Fix this sprint", "Plan it", "When time allows"],
        area: None,
    },
    Question {
        key: "steps",
        text: "What are the test steps?",
        chips: &[],
        hints: &[],
        area: Some(Area {
            placeholder: "One step per line",
            help: Some("One step per line. Ctrl+Enter for Next."),
            single: false,
        }),
    },
    Question {
        key: "exp",
        text: "What did you expect?",
        chips: &[],
        hints: &[],
        area: Some(Area {
            placeholder: "What should have happened",
            help: None,
            single: false,
        }),
    },
    Question {
        key: "act",
        text: "What actually happened?",
        chips: &[],
        hints: &[],
        area: Some(Area {
            placeholder: "What happened instead",
            help: None,
            single: false,
        }),
    },
];

#[derive(Debug, PartialEq, Eq)]
pub enum FlowError {
    /// No flow is running.
    None,
    /// The flow is not asking a question (all answered), or still asking (not ready to finish).
    Phase,
    /// Back on the first question.
    First,
}

impl FlowError {
    pub fn code(&self) -> &'static str {
        match self {
            FlowError::None => "no_flow",
            FlowError::Phase => "wrong_step",
            FlowError::First => "first_question",
        }
    }
}

/// What the UI draws for the current step.
#[derive(Debug, Serialize)]
pub struct View {
    pub kind: FlowKind,
    /// Zero-based number of the current question.
    pub step: usize,
    pub total: usize,
    /// The current question; none once every question has an answer or a skip (`ready`).
    pub question: Option<&'static Question>,
    /// The stored answer for this step (after Back), for the card to show again.
    pub answer: Option<String>,
    pub ready: bool,
    /// One line per question for the thread after the last one; none entries read "Skipped".
    pub summary: Vec<Option<String>>,
}

#[derive(Clone, Debug)]
pub struct FlowState {
    pub kind: FlowKind,
    /// What the user typed to start the flow (the change, the bug).
    pub topic: String,
    /// One slot per question of the full definition; inactive questions stay empty.
    pub answers: Vec<Option<String>>,
    step: usize,
}

/// Keeps printable text; multi-line answers keep their line breaks. Empty becomes no answer.
pub fn clean(text: &str, multiline: bool, max_chars: usize) -> Option<String> {
    let kept: String = text
        .chars()
        .filter(|c| !c.is_control() || (multiline && *c == '\n'))
        .collect();
    let lines: Vec<&str> = kept.lines().map(str::trim).collect();
    let joined = if multiline {
        lines
            .into_iter()
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        kept.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let cut: String = joined.chars().take(max_chars).collect();
    (!cut.is_empty()).then_some(cut)
}

impl FlowState {
    pub fn new(kind: FlowKind, topic: &str) -> Self {
        let defs = Self::defs_of(kind);
        FlowState {
            kind,
            topic: clean(topic, false, MAX_ANSWER_CHARS).unwrap_or_default(),
            answers: vec![None; defs.len()],
            step: 0,
        }
    }

    fn defs_of(kind: FlowKind) -> &'static [Question] {
        match kind {
            FlowKind::Urgent => &URGENT,
            FlowKind::Bug => &BUG,
        }
    }

    /// Indexes into the full definition of the questions that are asked now.
    fn active(&self) -> Vec<usize> {
        (0..self.answers.len())
            .filter(|&index| {
                !(self.kind == FlowKind::Bug
                    && BUG[index].key == "layer"
                    && matches!(self.answers[0].as_deref(), Some("API" | "Database")))
            })
            .collect()
    }

    pub fn answer_of(&self, key: &str) -> Option<&str> {
        let index = Self::defs_of(self.kind).iter().position(|q| q.key == key)?;
        self.answers[index].as_deref()
    }

    pub fn view(&self) -> View {
        let defs = Self::defs_of(self.kind);
        let active = self.active();
        let ready = self.step >= active.len();
        let current = active.get(self.step).copied();
        View {
            kind: self.kind,
            step: self.step.min(active.len().saturating_sub(1)),
            total: active.len(),
            question: current.map(|index| &defs[index]),
            answer: current.and_then(|index| self.answers[index].clone()),
            ready,
            summary: active.iter().map(|&i| self.summary_of(i)).collect(),
        }
    }

    /// The short form shown in the thread: the answer itself, or a count for the long ones.
    fn summary_of(&self, index: usize) -> Option<String> {
        let answer = self.answers[index].clone()?;
        Some(match Self::defs_of(self.kind)[index].key {
            "steps" => {
                let count = answer.lines().filter(|l| !l.trim().is_empty()).count();
                format!("{count} step{}", if count > 1 { "s" } else { "" })
            }
            "exp" => "Expected".into(),
            "act" => "Actual".into(),
            _ => answer,
        })
    }

    /// Stores the answer (`None` = Skip) for the current question and moves on.
    pub fn answer(&mut self, value: Option<&str>) -> Result<View, FlowError> {
        let active = self.active();
        let index = *active.get(self.step).ok_or(FlowError::Phase)?;
        let question = &Self::defs_of(self.kind)[index];
        let (multiline, max) = match question.key {
            "steps" => (true, MAX_STEPS_CHARS),
            "exp" | "act" => (true, MAX_ANSWER_CHARS),
            _ => (false, MAX_ANSWER_CHARS),
        };
        self.answers[index] = value.and_then(|text| clean(text, multiline, max));
        if self.kind == FlowKind::Bug && question.key == "platform" {
            // A platform without a frontend or backend drops an earlier answer to that question.
            if matches!(self.answers[0].as_deref(), Some("API" | "Database")) {
                self.answers[1] = None;
            }
        }
        self.step += 1;
        Ok(self.view())
    }

    /// Back keeps every answer.
    pub fn back(&mut self) -> Result<View, FlowError> {
        if self.step == 0 {
            return Err(FlowError::First);
        }
        self.step = self.step.min(self.active().len()) - 1;
        Ok(self.view())
    }

    pub fn is_ready(&self) -> bool {
        self.step >= self.active().len()
    }
}

/// The one running flow. Starting a new one replaces it; Esc, Stop and a finished result clear it.
#[derive(Default)]
pub struct FlowEngine {
    state: Mutex<Option<FlowState>>,
}

impl FlowEngine {
    pub fn start(&self, kind: FlowKind, topic: &str) -> View {
        let state = FlowState::new(kind, topic);
        let view = state.view();
        *self.state.lock().expect("flow lock") = Some(state);
        view
    }

    pub fn with<T>(
        &self,
        f: impl FnOnce(&mut FlowState) -> Result<T, FlowError>,
    ) -> Result<T, FlowError> {
        let mut slot = self.state.lock().expect("flow lock");
        f(slot.as_mut().ok_or(FlowError::None)?)
    }

    /// A copy of the running flow, for the worker that checks the reply.
    pub fn snapshot(&self) -> Option<FlowState> {
        self.state.lock().expect("flow lock").clone()
    }

    pub fn cancel(&self) {
        *self.state.lock().expect("flow lock") = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bug() -> FlowState {
        FlowState::new(FlowKind::Bug, "bug ticket for login")
    }

    #[test]
    fn urgent_has_three_questions_and_asks_them_in_order() {
        let mut flow = FlowState::new(FlowKind::Urgent, "release moved up");
        let view = flow.view();
        assert_eq!((view.step, view.total), (0, 3));
        assert_eq!(view.question.unwrap().key, "time");
        flow.answer(Some("3 hours")).unwrap();
        flow.answer(Some("Payments")).unwrap();
        assert!(!flow.is_ready());
        let view = flow.answer(None).unwrap();
        assert!(view.ready && view.question.is_none());
        assert_eq!(
            view.summary,
            vec![Some("3 hours".into()), Some("Payments".into()), None]
        );
        assert_eq!(flow.answer(Some("x")).unwrap_err(), FlowError::Phase);
    }

    #[test]
    fn skip_leaves_the_question_empty_and_back_keeps_answers() {
        let mut flow = bug();
        flow.answer(Some("Web")).unwrap();
        flow.answer(None).unwrap(); // layer skipped
        let view = flow.back().unwrap();
        assert_eq!(view.question.unwrap().key, "layer");
        assert_eq!(view.answer, None);
        let view = flow.back().unwrap();
        assert_eq!(view.answer.as_deref(), Some("Web"), "Back keeps the answer");
        assert_eq!(flow.back().unwrap_err(), FlowError::First);
    }

    #[test]
    fn frontend_or_backend_is_only_asked_for_web_and_mobile() {
        for (platform, total) in [("Web", 9), ("Mobile", 9), ("API", 8), ("Database", 8)] {
            let mut flow = bug();
            let view = flow.answer(Some(platform)).unwrap();
            assert_eq!(view.total, total, "{platform}");
            if total == 8 {
                assert_eq!(view.question.unwrap().key, "env");
            }
        }
        // Changing the platform after Back drops the frontend answer.
        let mut flow = bug();
        flow.answer(Some("Web")).unwrap();
        flow.answer(Some("Frontend")).unwrap();
        flow.back().unwrap();
        flow.back().unwrap();
        flow.answer(Some("API")).unwrap();
        assert_eq!(flow.answer_of("layer"), None);
    }

    #[test]
    fn a_bug_flow_can_be_skipped_all_the_way() {
        let mut flow = bug();
        let mut view = flow.view();
        while !view.ready {
            view = flow.answer(None).unwrap();
        }
        assert!(flow.is_ready());
        assert_eq!(view.total, 9);
        assert!(view.summary.iter().all(Option::is_none));
    }

    #[test]
    fn answers_are_cleaned_and_clamped() {
        assert_eq!(
            clean("  a \t b\u{7}\n c ", false, 100).as_deref(),
            Some("a b c")
        );
        assert_eq!(
            clean("1. open\n\n 2. click\u{7}", true, 100).as_deref(),
            Some("1. open\n2. click")
        );
        assert_eq!(clean("   \n ", false, 10), None);
        assert_eq!(
            clean(&"x".repeat(5_000), false, MAX_ANSWER_CHARS)
                .unwrap()
                .chars()
                .count(),
            MAX_ANSWER_CHARS
        );
        let mut flow = bug();
        for _ in 0..6 {
            flow.answer(None).unwrap();
        }
        let view = flow.answer(Some(&"step\n".repeat(2_000))).unwrap();
        assert_eq!(
            view.summary[6].as_deref().map(|s| s.ends_with("steps")),
            Some(true)
        );
        assert!(flow.answer_of("steps").unwrap().chars().count() <= MAX_STEPS_CHARS);
    }

    #[test]
    fn the_engine_runs_one_flow_and_cancel_clears_it() {
        let engine = FlowEngine::default();
        assert_eq!(engine.with(|f| f.back()).unwrap_err(), FlowError::None);
        engine.start(FlowKind::Urgent, "change");
        engine.with(|f| f.answer(Some("1 hour"))).unwrap();
        engine.start(FlowKind::Bug, "bug ticket");
        assert_eq!(engine.with(|f| Ok(f.kind)).unwrap(), FlowKind::Bug);
        engine.cancel();
        assert_eq!(engine.with(|f| f.back()).unwrap_err(), FlowError::None);
    }

    /// The questions, chips and hints must stay the frozen prototype copy.
    #[test]
    fn every_question_text_chip_and_hint_is_in_the_frozen_prototype_copy() {
        let urgent = include_str!("../../../ui/src/urgent.ts");
        let bug = include_str!("../../../ui/src/bug.ts");
        for (questions, source) in [(&URGENT[..], urgent), (&BUG[..], bug)] {
            for q in questions {
                let quoted = |s: &str| {
                    source.contains(&format!("'{s}'")) || source.contains(&format!("\"{s}\""))
                };
                assert!(quoted(q.text), "{}", q.text);
                for chip in q.chips.iter().chain(q.hints) {
                    assert!(quoted(chip), "{chip}");
                }
                if let Some(area) = &q.area {
                    assert!(quoted(area.placeholder), "{}", area.placeholder);
                    if let Some(help) = area.help {
                        assert!(quoted(help), "{help}");
                    }
                }
            }
        }
    }
}
