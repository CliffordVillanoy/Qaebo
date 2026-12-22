//! IPC commands for the guided flows. Each is listed in build.rs and the capability file (deny by default).
//! The reply is polled with the chat commands (`chat_poll`, `chat_stop`).

use std::sync::Arc;

use serde::Deserialize;
use tauri::State;

use super::results;
use super::{FlowEngine, FlowError, FlowKind, View};
use crate::chat::engine::ChatEngine;
use crate::chat::supervisor::Shared;
use crate::chat::{Mode, Style};
use crate::manager::ModelManager;

#[derive(Deserialize)]
pub struct StartRequest {
    kind: FlowKind,
    /// What the user typed to start the flow.
    #[serde(default)]
    topic: String,
}

#[tauri::command]
pub fn flow_start(request: StartRequest, flows: State<FlowEngine>) -> View {
    flows.start(request.kind, &request.topic)
}

/// `None` is Skip.
#[tauri::command]
pub fn flow_answer(value: Option<String>, flows: State<FlowEngine>) -> Result<View, String> {
    flows
        .with(|flow| flow.answer(value.as_deref()))
        .map_err(|e| e.code().to_string())
}

#[tauri::command]
pub fn flow_back(flows: State<FlowEngine>) -> Result<View, String> {
    flows
        .with(|flow| flow.back())
        .map_err(|e| e.code().to_string())
}

#[tauri::command]
pub fn flow_cancel(flows: State<FlowEngine>) {
    flows.cancel();
}

/// Starts the model reply for the finished questions and returns its id. The flow stays, so Try again can call this again.
/// Errors: "starting", "no_model", "busy", "no_flow", "wrong_step".
#[tauri::command]
pub fn flow_finish(
    flows: State<FlowEngine>,
    chat: State<ChatEngine>,
    manager: State<Arc<ModelManager>>,
    shared: State<Arc<Shared>>,
) -> Result<u64, String> {
    let state = flows
        .snapshot()
        .ok_or(FlowError::None)
        .and_then(|flow| {
            if flow.is_ready() {
                Ok(flow)
            } else {
                Err(FlowError::Phase)
            }
        })
        .map_err(|e| e.code().to_string())?;
    let endpoint = manager.endpoint().ok_or(if shared.starting() {
        "starting"
    } else {
        "no_model"
    })?;
    let (structured, turns, finish) = results::prepare(&state);
    chat.send_flow(
        endpoint,
        Mode::Test,
        Style::Default,
        turns,
        &structured,
        finish,
    )
    .map_err(|_| "busy".to_string())
}
