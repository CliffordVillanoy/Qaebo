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
use crate::sidecar::Endpoint;

#[derive(Debug, PartialEq, Eq)]
pub enum SendError {
    /// A reply is already being written.
    Busy,
}

#[derive(Default)]
struct Shared {
    text: String,
    cursor: usize,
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

/// Turns the model's raw text into the text the UI gets, or rejects it.
pub type Check = Box<dyn FnOnce(&str) -> Result<String, Invalid> + Send>;

/// How a structured reply is checked and turned into the text the UI gets (SPEC-009, SPEC-010).
pub struct Finish {
    /// Gets the model's raw text. An error is the "format" error: nothing is shown or saved.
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
}

#[derive(Default)]
pub struct ChatEngine {
    run: Mutex<Option<Run>>,
    next_id: AtomicU64,
}

impl ChatEngine {
    pub fn send(
        &self,
        endpoint: Endpoint,
        mode: Mode,
        style: Style,
        turns: Vec<Turn>,
    ) -> Result<u64, SendError> {
        // Only a fresh user request can start an artifact: a trailing assistant turn is a Resume of a plain reply.
        let kind = turns
            .last()
            .filter(|turn| turn.role == Role::User)
            .and_then(|turn| artifacts::classify(mode, &turn.text));
        let structured = kind.map(artifacts::Kind::structured);
        let finish = kind.map(|kind| Finish {
            check: Box::new(move |raw| artifacts::validate_and_render(kind, raw)),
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
    let accept_cut = finish.as_ref().is_some_and(|finish| finish.accept_cut);
    let check = |raw: &str| match finish {
        Some(finish) => match (finish.check)(raw) {
            Ok(text) => {
                shared.lock().expect("shared lock").text = text;
                Outcome::Done
            }
            Err(_) => Outcome::Failed("format"),
        },
        None => Outcome::Failed("format"),
    };
    let outcome = match (result, structured) {
        (Ok(Ok(End::Stop)), true) => check(&raw),
        // Cut off at the length cap, so the JSON is incomplete: not a result, unless the flow has a fallback.
        (Ok(Ok(End::Length)), true) if accept_cut => check(&raw),
        (Ok(Ok(End::Length)), true) => Outcome::Failed("format"),
        (Ok(Ok(End::Stop)), false) => Outcome::Done,
        (Ok(Ok(End::Length)), false) => Outcome::Capped,
        (Ok(Ok(End::Cancelled)), _) => Outcome::Stopped,
        (Ok(Err(error)), _) => Outcome::Failed(error.code()),
        (Err(_), _) => Outcome::Failed("brain"),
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
