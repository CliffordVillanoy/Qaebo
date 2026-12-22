//! IPC commands for the chat engine. Each is listed in build.rs and the capability file (deny by default).

use std::sync::Arc;

use serde::Deserialize;
use tauri::State;

use super::engine::{ChatEngine, Poll, SendError};
use super::supervisor::{Health, Shared};
use super::{Mode, Role, Style, Turn};
use crate::manager::ModelManager;
use crate::policy;
use crate::testdata::request as testdata;

#[derive(Deserialize)]
pub struct SendRequest {
    mode: Mode,
    /// Settings, Response. Older callers may omit it.
    #[serde(default)]
    style: Style,
    turns: Vec<Turn>,
}

/// Starts a reply and returns its id. Errors: "starting" (the model is still loading), "no_model", "busy".
#[tauri::command]
pub fn chat_send(
    request: SendRequest,
    engine: State<ChatEngine>,
    manager: State<Arc<ModelManager>>,
    shared: State<Arc<Shared>>,
) -> Result<u64, String> {
    if request.turns.is_empty() {
        return Err("empty".into());
    }
    // A blocked test-data request is refused even while no model is ready.
    if let Some(turn) = request.turns.last()
        && turn.role == Role::User
        && testdata::is_request(request.mode, &turn.text)
        && let Err(reason) = testdata::screen(&turn.text)
    {
        policy::record(reason);
        return Err(format!("refused:{}", policy::refusal(reason)));
    }
    let endpoint = manager.endpoint().ok_or(if shared.starting() {
        "starting"
    } else {
        "no_model"
    })?;
    engine
        .send(endpoint, request.mode, request.style, request.turns)
        .map_err(|error| match error {
            SendError::Busy => "busy".to_string(),
            SendError::Refused(text) => format!("refused:{text}"),
        })
}

#[tauri::command]
pub fn chat_poll(id: u64, engine: State<ChatEngine>) -> Result<Poll, String> {
    engine.poll(id).ok_or_else(|| "gone".to_string())
}

#[tauri::command]
pub fn chat_stop(id: u64, engine: State<ChatEngine>) {
    engine.stop(id);
}

#[tauri::command]
pub fn chat_health(shared: State<Arc<Shared>>) -> Health {
    shared.health()
}

/// The Restart button: brings the model server back and gives the supervisor a fresh start.
#[tauri::command]
pub async fn chat_restart(
    manager: State<'_, Arc<ModelManager>>,
    shared: State<'_, Arc<Shared>>,
) -> Result<(), String> {
    let (manager, shared) = (Arc::clone(&manager), Arc::clone(&shared));
    tauri::async_runtime::spawn_blocking(move || {
        let id = manager
            .active_id()
            .or_else(|| manager.index().active)
            .ok_or("no_model")?;
        shared.set(Health::Recovering);
        let outcome = manager.switch(&id);
        shared.request_reset();
        shared.set(if outcome.is_ok() {
            Health::Ok
        } else {
            Health::Down
        });
        outcome.map_err(|_| "restart_failed".to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}
