//! IPC commands for the model manager (SPEC-003). Slow work runs on a blocking thread.
//! Errors go to the UI as short codes (for example "not_pinned"), not as prose.

use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use tauri::State;
use tauri_plugin_dialog::DialogExt;

use crate::download::{Failure, Phase, StartError};
use crate::machine::{self, Machine};
use crate::manager::{DeleteError, ImportOutcome, ModelManager, Problem, SwitchError};

type Manager<'a> = State<'a, Arc<ModelManager>>;

#[derive(Serialize)]
pub struct ModelView {
    id: String,
    name: String,
    model: String,
    size_bytes: u64,
    installed: bool,
    active: bool,
    /// True while the name, url and hash are placeholders: the owner has not pinned them yet.
    placeholder: bool,
    meets_minimum: bool,
    recommended: bool,
    download_allowed: bool,
}

#[derive(Serialize)]
pub struct MachineView {
    ram_gb: f64,
    vram_gb: f64,
    free_disk_bytes: u64,
    recommended: String,
}

#[derive(Serialize)]
pub struct StatusView {
    phase: &'static str,
    failure: Option<&'static str>,
    model_id: Option<String>,
    received: u64,
    total: u64,
    active: Option<String>,
    installed: Vec<String>,
    last_repair_unix: Option<u64>,
}

#[derive(Serialize)]
pub struct ImportView {
    outcome: &'static str,
    id: Option<String>,
    sha256: Option<String>,
}

#[derive(Serialize)]
pub struct ProblemView {
    id: String,
    kind: &'static str,
}

#[tauri::command]
pub fn model_list(manager: Manager) -> Vec<ModelView> {
    let machine = machine::read(&manager.dir());
    let index = manager.index();
    let recommended = machine::recommended(&machine);
    manager
        .catalog()
        .iter()
        .map(|spec| ModelView {
            id: spec.id.clone(),
            name: spec.name.clone(),
            model: spec.model.clone(),
            size_bytes: spec.size_bytes,
            installed: index.installed.contains(&spec.id),
            active: index.active.as_ref() == Some(&spec.id),
            placeholder: spec.placeholder,
            meets_minimum: machine::meets_minimum(&machine, &spec.id),
            recommended: spec.id == recommended,
            download_allowed: machine::download_allowed(machine.free_disk_bytes, spec.size_bytes),
        })
        .collect()
}

#[tauri::command]
pub fn machine_check(manager: Manager) -> MachineView {
    let Machine {
        ram_gb,
        vram_gb,
        free_disk_bytes,
    } = machine::read(&manager.dir());
    let recommended = machine::recommended(&Machine {
        ram_gb,
        vram_gb,
        free_disk_bytes,
    })
    .to_string();
    MachineView {
        ram_gb,
        vram_gb,
        free_disk_bytes,
        recommended,
    }
}

#[tauri::command]
pub fn model_status(manager: Manager) -> StatusView {
    let download = manager.download_status();
    let index = manager.index();
    let (phase, failure) = match download.phase {
        Phase::Idle => ("idle", None),
        Phase::Downloading => ("downloading", None),
        Phase::Paused => ("paused", None),
        Phase::Verifying => ("verifying", None),
        Phase::Ready => ("ready", None),
        Phase::Failed(Failure::Damaged) => ("failed", Some("damaged")),
        Phase::Failed(Failure::Server) => ("failed", Some("server")),
        Phase::Failed(Failure::DiskFull) => ("failed", Some("disk_full")),
        Phase::Failed(Failure::Other(_)) => ("failed", Some("other")),
    };
    StatusView {
        phase,
        failure,
        model_id: download.model_id,
        received: download.received,
        total: download.total,
        active: manager.active_id().or(index.active),
        installed: index.installed,
        last_repair_unix: index.last_repair_unix,
    }
}

fn start_download(manager: &ModelManager, id: &str) -> Result<(), String> {
    let spec = manager.spec(id).cloned().ok_or("unknown_model")?;
    // Nothing is fetched until the owner has pinned the real file, name and hash for this model.
    if spec.placeholder {
        return Err("not_pinned".into());
    }
    let free = machine::read(&manager.dir()).free_disk_bytes;
    if !machine::download_allowed(free, spec.size_bytes) {
        return Err("not_enough_space".into());
    }
    manager
        .downloader
        .start(spec, manager.dir())
        .map_err(|error| match error {
            StartError::Busy => "busy".to_string(),
            StartError::NothingToResume => "nothing_to_resume".to_string(),
        })
}

#[tauri::command]
pub fn model_download_start(id: String, manager: Manager) -> Result<(), String> {
    start_download(&manager, &id)
}

#[tauri::command]
pub fn model_download_pause(manager: Manager) {
    manager.downloader.pause();
}

#[tauri::command]
pub fn model_download_resume(manager: Manager) -> Result<(), String> {
    manager
        .downloader
        .resume()
        .map_err(|_| "nothing_to_resume".to_string())
}

/// Repair download (Q73): above about 100 MB the UI must ask first, then call again with `confirmed`.
#[tauri::command]
pub fn model_repair_download(id: String, confirmed: bool, manager: Manager) -> Result<(), String> {
    let size = manager
        .spec(&id)
        .map(|spec| spec.size_bytes)
        .ok_or("unknown_model")?;
    if ModelManager::repair_needs_confirmation(size) && !confirmed {
        return Err("confirm_required".into());
    }
    start_download(&manager, &id)
}

#[tauri::command]
pub fn model_check(manager: Manager) -> Vec<ProblemView> {
    manager
        .check_installed()
        .into_iter()
        .map(|problem| match problem {
            Problem::Missing(id) => ProblemView {
                id,
                kind: "missing",
            },
            Problem::Damaged(id) => ProblemView {
                id,
                kind: "damaged",
            },
        })
        .collect()
}

#[tauri::command]
pub fn model_record_repair(manager: Manager) -> Result<(), String> {
    manager.record_repair().map_err(|error| error.to_string())
}

async fn blocking<T: Send + 'static>(
    manager: &Manager<'_>,
    work: impl FnOnce(Arc<ModelManager>) -> T + Send + 'static,
) -> Result<T, String> {
    let manager = Arc::clone(manager);
    tauri::async_runtime::spawn_blocking(move || work(manager))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn model_import(path: String, manager: Manager<'_>) -> Result<ImportView, String> {
    blocking(&manager, move |manager| {
        manager.reset_cancel();
        match manager.import(&PathBuf::from(path)) {
            Ok(ImportOutcome::Known(id)) => Ok(ImportView {
                outcome: "known",
                id: Some(id),
                sha256: None,
            }),
            Ok(ImportOutcome::Unknown { sha256 }) => Ok(ImportView {
                outcome: "unknown",
                id: None,
                sha256: Some(sha256),
            }),
            Ok(ImportOutcome::Cancelled) => Ok(ImportView {
                outcome: "cancelled",
                id: None,
                sha256: None,
            }),
            Err(error) => Err(error.to_string()),
        }
    })
    .await?
}

/// Native "open file" dialog for "Use a file I already have". Only .gguf files; returns the path or None if cancelled.
/// The dialog plugin's own commands stay denied: the webview can only ask for this one picker.
#[tauri::command]
pub async fn model_pick_file(app: tauri::AppHandle) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("AI model", &["gguf"])
            .blocking_pick_file()
            .and_then(|picked| picked.into_path().ok())
            .map(|path| path.to_string_lossy().into_owned())
    })
    .await
    .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn model_import_cancel(manager: Manager) {
    manager.cancel();
}

fn switch_error(error: SwitchError) -> String {
    match error {
        SwitchError::NotInstalled => "not_installed",
        SwitchError::StartFailed => "start_failed",
        SwitchError::SelfTestFailed => "self_test_failed",
    }
    .to_string()
}

#[tauri::command]
pub async fn model_accept_unknown(sha256: String, manager: Manager<'_>) -> Result<String, String> {
    blocking(&manager, move |manager| {
        manager.accept_unknown(&sha256).map_err(switch_error)
    })
    .await?
}

#[tauri::command]
pub fn model_discard_unknown(manager: Manager) {
    manager.discard_unknown();
}

/// Starts the model, runs the self-test, then swaps. On failure the old model keeps running (Q79).
#[tauri::command]
pub async fn model_switch(id: String, manager: Manager<'_>) -> Result<(), String> {
    blocking(&manager, move |manager| {
        manager.switch(&id).map_err(switch_error)
    })
    .await?
}

#[tauri::command]
pub fn model_self_test(manager: Manager) -> bool {
    manager.self_test_active()
}

#[tauri::command]
pub fn model_delete(id: String, manager: Manager) -> Result<(), String> {
    manager.delete(&id).map_err(|error| match error {
        DeleteError::NotInstalled => "not_installed".to_string(),
        DeleteError::InUse => "in_use".to_string(),
        DeleteError::OnlyModel => "only_model".to_string(),
        DeleteError::Io(message) => message,
    })
}
