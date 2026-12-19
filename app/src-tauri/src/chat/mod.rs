//! Chat engine (SPEC-006): mode prompts, context trimming, the streaming client for llama-server,
//! the run registry behind the IPC commands, and the supervisor that restarts a dead server.
//! No prompt or reply text is ever logged here: only codes and counts.

pub mod commands;
pub mod context;
pub mod engine;
pub mod modes;
pub mod stream;
pub mod supervisor;

use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Test,
    Plan,
    Note,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

/// One message of the conversation. A trailing assistant turn is the part of an answer already shown (Resume).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Turn {
    pub role: Role,
    pub text: String,
}
