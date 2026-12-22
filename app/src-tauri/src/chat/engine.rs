//! One reply at a time: `send` starts a worker thread that streams from the server into a buffer,
//! `poll` hands the new text to the UI, `stop` cancels. Resume is a new send whose last turn is the
//! part already shown, so the server keeps no state between requests.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;

use super::artifacts::{self, Invalid, Structured};
use super::context::{INPUT_BUDGET_TOKENS, STRUCTURED_INPUT_BUDGET_TOKENS, estimate_tokens, fit};
use super::modes::{prompt_for, request_body};
use super::stream::{self, Finish as End};
use super::{Mode, Role, Style, Turn};
use crate::policy::{self, Reason, Verdict, input::check_script_input};
use crate::scripts::check as scripts;
use crate::scripts::redact::redact;
use crate::scripts::request::{self, Request};
use crate::sidecar::Endpoint;
use crate::testdata::request as testdata;

#[derive(Debug, PartialEq, Eq)]
pub enum SendError {
    /// A reply is already being written.
    Busy,
    /// Blocked by the input rules (or too long to review) before any model call.
    Refused {
        /// The Artifacts category the request was for: it picks the UI's safe starter.
        category: &'static str,
        text: &'static str,
    },
}

#[derive(Default)]
struct Shared {
    text: String,
    cursor: usize,
    ext: Option<&'static str>,
    /// Shown with a result (its notes) or with a refusal (its wording). Never part of Copy or Save.
    note: Option<String>,
    outcome: Option<Outcome>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Done,
    Capped,
    Stopped,
    Failed(&'static str),
}

struct Run {
    id: u64,
    cancel: Arc<AtomicBool>,
    shared: Arc<Mutex<Shared>>,
    trimmed: bool,
    trim_reported: bool,
    /// Artifacts category of the structured result being written, if the request asked for one.
    category: Option<&'static str>,
}

/// A checked result.
pub struct Checked {
    pub text: String,
    pub note: Option<String>,
    /// File extension of a saved script.
    pub ext: Option<&'static str>,
}

impl From<String> for Checked {
    fn from(text: String) -> Self {
        Checked {
            text,
            note: None,
            ext: None,
        }
    }
}

#[derive(Debug)]
pub enum Rejected {
    /// Not the asked-for shape: the "format" error.
    Invalid,
    /// Failed the safety scan: the model is asked once more, then the request is refused.
    Unsafe(Reason),
}

impl From<Invalid> for Rejected {
    fn from(_: Invalid) -> Self {
        Rejected::Invalid
    }
}

/// Turns the model's raw text into the text the UI gets, or rejects it.
pub type Check = Box<dyn FnMut(&str) -> Result<Checked, Rejected> + Send>;

/// How a structured reply is checked and turned into the text the UI gets (SPEC-009, SPEC-010).
pub struct Finish {
    /// Gets the model's raw text. A rejected reply shows and saves nothing.
    pub check: Check,
    /// True when a reply cut at the length cap is still handed to `check` (a guided flow that has a fallback).
    pub accept_cut: bool,
}

/// What the UI gets on each poll.
#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Poll {
    /// New text since the last poll.
    pub delta: String,
    /// True once: some of the input was left out (show the "long" nudge).
    pub trimmed: bool,
    /// "done", "capped" (hit the length cap) or "stopped", when the reply has ended and all text was handed over.
    pub end: Option<&'static str>,
    /// Id of the frozen error entry, when the reply failed.
    pub error: Option<&'static str>,
    /// Artifacts category of a structured result (Save files it there), else none.
    pub kind: Option<&'static str>,
    /// The result's note, or the refusal wording with the "refused" error.
    pub note: Option<String>,
    /// Extension to save a generated script with.
    pub ext: Option<&'static str>,
}

#[derive(Default)]
pub struct ChatEngine {
    run: Mutex<Option<Run>>,
    next_id: AtomicU64,
}

/// The input rules, before any model call: what a new request is refused for, if anything. Logged here.
pub fn screen(mode: Mode, style: Style, turns: &[Turn]) -> Result<(), SendError> {
    let Some(turn) = turns.last().filter(|turn| turn.role == Role::User) else {
        return Ok(());
    };
    let refused = |category, reason, text| {
        policy::record(reason);
        Err(SendError::Refused { category, text })
    };
    match request::detect(mode, &turn.text) {
        Some(found) => {
            let review = found == Request::Review;
            let category = if review {
                scripts::REVIEWS
            } else {
                scripts::SCRIPTS
            };
            // Of a review only the instruction is checked: the pasted script is data.
            let asked = if review {
                request::instruction(&turn.text)
            } else {
                &turn.text
            };
            if let Verdict::Block(reason) = check_script_input(asked) {
                return refused(category, reason, policy::script_refusal(reason));
            }
            let prompt = prompt_for(mode, Some(&scripts::review_structured()), style);
            let room = STRUCTURED_INPUT_BUDGET_TOKENS.saturating_sub(estimate_tokens(&prompt));
            // A script is never reviewed in part.
            if review && estimate_tokens(&turn.text) > room {
                let reason = Reason::ScriptTooLong;
                return refused(category, reason, policy::refusal(reason));
            }
            Ok(())
        }
        None if testdata::is_request(mode, &turn.text) => match testdata::screen(&turn.text) {
            Ok(_) => Ok(()),
            Err(reason) => refused(testdata::CATEGORY, reason, policy::refusal(reason)),
        },
        None => Ok(()),
    }
}

impl ChatEngine {
    pub fn send(
        &self,
        endpoint: Endpoint,
        mode: Mode,
        style: Style,
        turns: Vec<Turn>,
    ) -> Result<u64, SendError> {
        screen(mode, style, &turns)?;
        // A pasted script never reaches the model with its credentials, now or later as history.
        let mut turns = turns;
        let mut credential = false;
        for turn in turns.iter_mut().filter(|turn| turn.role == Role::User) {
            if request::detect(Mode::Test, &turn.text) == Some(Request::Review) {
                (turn.text, credential) = redact(&turn.text);
            }
        }
        // Only a fresh user request can start an artifact: a trailing assistant turn is a Resume of a plain reply.
        let request = turns.last().filter(|turn| turn.role == Role::User);
        // Scripts come first: a request for one may also mention test data or a test plan.
        match request.and_then(|turn| Some((request::detect(mode, &turn.text)?, turn.clone()))) {
            Some((Request::Generate(language), _)) => {
                let finish = Finish {
                    check: Box::new(move |raw| scripts::check_script(raw, language)),
                    accept_cut: false,
                };
                let structured = scripts::script_structured(language);
                return self.start(
                    endpoint,
                    mode,
                    style,
                    turns,
                    Some(&structured),
                    Some(finish),
                );
            }
            Some((Request::Review, turn)) => {
                let language = scripts::language_of(&turn.text);
                let finish = Finish {
                    check: Box::new(move |raw| scripts::check_review(raw, language, credential)),
                    accept_cut: false,
                };
                let structured = scripts::review_structured();
                // Only the script itself: nothing else may push part of it out.
                return self.start(
                    endpoint,
                    mode,
                    style,
                    vec![turn],
                    Some(&structured),
                    Some(finish),
                );
            }
            None => {}
        }
        // Test data comes before the other artifacts: their classifier skips anything that mentions email.
        if let Some(request) = request.filter(|turn| testdata::is_request(mode, &turn.text)) {
            let text = request.text.clone();
            let restricted = testdata::screen(&text).is_ok_and(|restricted| restricted);
            if restricted {
                policy::record(Reason::NegativeTesting);
            }
            let finish = Finish {
                check: Box::new(move |raw| {
                    let seed = getrandom::u64().unwrap_or(0);
                    testdata::check(raw, &text, restricted, seed)
                }),
                accept_cut: false,
            };
            let structured = testdata::structured();
            return self.start(
                endpoint,
                mode,
                style,
                turns,
                Some(&structured),
                Some(finish),
            );
        }
        let kind = request.and_then(|turn| artifacts::classify(mode, &turn.text));
        let structured = kind.map(artifacts::Kind::structured);
        let finish = kind.map(|kind| Finish {
            check: Box::new(move |raw| {
                Ok(artifacts::validate_and_render(kind, raw).map(Checked::from)?)
            }),
            accept_cut: false,
        });
        self.start(endpoint, mode, style, turns, structured.as_ref(), finish)
    }

    /// A guided-flow reply (SPEC-010): always structured, checked by `finish`.
    pub fn send_flow(
        &self,
        endpoint: Endpoint,
        mode: Mode,
        style: Style,
        turns: Vec<Turn>,
        structured: &Structured,
        finish: Finish,
    ) -> Result<u64, SendError> {
        self.start(endpoint, mode, style, turns, Some(structured), Some(finish))
    }

    fn start(
        &self,
        endpoint: Endpoint,
        mode: Mode,
        style: Style,
        turns: Vec<Turn>,
        structured: Option<&Structured>,
        finish: Option<Finish>,
    ) -> Result<u64, SendError> {
        let mut slot = self.run.lock().expect("run lock");
        if slot.as_ref().is_some_and(|run| !run.finished()) {
            return Err(SendError::Busy);
        }
        let limit = if structured.is_some() {
            STRUCTURED_INPUT_BUDGET_TOKENS
        } else {
            INPUT_BUDGET_TOKENS
        };
        let budget = limit.saturating_sub(estimate_tokens(&prompt_for(mode, structured, style)));
        let fitted = fit(turns, budget);
        let body = request_body(mode, &fitted.turns, structured, style);

        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let cancel = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new(Shared::default()));
        *slot = Some(Run {
            id,
            cancel: Arc::clone(&cancel),
            shared: Arc::clone(&shared),
            trimmed: fitted.trimmed,
            trim_reported: false,
            category: structured.map(|s| s.category),
        });
        std::thread::spawn(move || work(id, &endpoint, &body, finish, &cancel, &shared));
        Ok(id)
    }

    /// `None` when `id` is not the current reply.
    pub fn poll(&self, id: u64) -> Option<Poll> {
        let mut slot = self.run.lock().expect("run lock");
        let run = slot.as_mut().filter(|run| run.id == id)?;
        let mut shared = run.shared.lock().expect("shared lock");
        let delta = shared.text[shared.cursor..].to_string();
        shared.cursor = shared.text.len();
        let trimmed = run.trimmed && !run.trim_reported;
        run.trim_reported |= trimmed;
        let (end, error) = match shared.outcome {
            None => (None, None),
            Some(Outcome::Done) => (Some("done"), None),
            Some(Outcome::Capped) => (Some("capped"), None),
            Some(Outcome::Stopped) => (Some("stopped"), None),
            Some(Outcome::Failed(code)) => (None, Some(code)),
        };
        Some(Poll {
            delta,
            trimmed,
            end,
            error,
            kind: run.category,
            note: shared.note.clone(),
            ext: shared.ext,
        })
    }

    pub fn stop(&self, id: u64) {
        if let Some(run) = self.run.lock().expect("run lock").as_ref()
            && run.id == id
        {
            run.cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl Run {
    fn finished(&self) -> bool {
        self.shared.lock().expect("shared lock").outcome.is_some()
    }
}

fn work(
    id: u64,
    endpoint: &Endpoint,
    body: &str,
    finish: Option<Finish>,
    cancel: &AtomicBool,
    shared: &Mutex<Shared>,
) {
    // A structured reply is kept apart until it is checked: the UI never sees raw or partial JSON.
    let structured = finish.is_some();
    let mut finish = finish;
    let mut retried = false;
    let outcome = loop {
        let mut raw = String::new();
        let result = catch_unwind(AssertUnwindSafe(|| {
            stream::run(endpoint, body, cancel, &mut |piece| {
                if structured {
                    raw.push_str(piece);
                } else {
                    shared.lock().expect("shared lock").text.push_str(piece);
                }
            })
        }));
        let checked = match (result, finish.as_mut()) {
            (Ok(Ok(End::Stop)), Some(finish)) => (finish.check)(&raw),
            // Cut off at the length cap, so the JSON is incomplete: not a result, unless the flow has a fallback.
            (Ok(Ok(End::Length)), Some(finish)) if finish.accept_cut => (finish.check)(&raw),
            (Ok(Ok(End::Length)), Some(_)) => Err(Rejected::Invalid),
            (Ok(Ok(End::Stop)), None) => break Outcome::Done,
            (Ok(Ok(End::Length)), None) => break Outcome::Capped,
            (Ok(Ok(End::Cancelled)), _) => break Outcome::Stopped,
            (Ok(Err(error)), _) => break Outcome::Failed(error.code()),
            (Err(_), _) => break Outcome::Failed("brain"),
        };
        match checked {
            Ok(checked) => {
                let mut shared = shared.lock().expect("shared lock");
                shared.text = checked.text;
                shared.note = checked.note;
                shared.ext = checked.ext;
                break Outcome::Done;
            }
            Err(Rejected::Invalid) => break Outcome::Failed("format"),
            Err(Rejected::Unsafe(_)) if !retried => retried = true,
            Err(Rejected::Unsafe(reason)) => {
                policy::record(reason);
                shared.lock().expect("shared lock").note =
                    Some(policy::refusal(reason).to_string());
                break Outcome::Failed("refused");
            }
        }
    };
    let mut shared = shared.lock().expect("shared lock");
    // Codes and counts only: never the text.
    log::info!(
        "chat reply {id} ended: {} ({} characters)",
        match outcome {
            Outcome::Done => "done",
            Outcome::Capped => "capped",
            Outcome::Stopped => "stopped",
            Outcome::Failed(code) => code,
        },
        shared.text.chars().count()
    );
    shared.outcome = Some(outcome);
}
