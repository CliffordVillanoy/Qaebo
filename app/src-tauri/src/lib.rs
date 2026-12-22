pub mod chat;
pub mod download;
pub mod flow;
pub mod folder_commands;
pub mod folders;
pub mod machine;
pub mod manager;
pub mod model_commands;
pub mod models;
pub mod policy;
pub mod scripts;
pub mod sidecar;
pub mod sidecar_path;
pub mod spike;
pub mod storage;
pub mod testdata;
pub mod tools;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use chat::commands::*;
use flow::commands::*;
use folder_commands::*;
use manager::ModelManager;
use model_commands::*;
use sidecar::Sidecar;
use storage::commands::*;
use tauri::{LogicalSize, Manager, RunEvent};
use tools::commands::*;

#[derive(Default)]
struct SidecarSlot(Mutex<Option<Sidecar>>);

/// Path to llama-server: the bundled copy in the install folder (see `sidecar_path`).
fn sidecar_path() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let dir = exe.parent().ok_or("no install folder")?;
    Ok(sidecar_path::resolve(
        dir,
        std::env::var_os("QAEBO_LLAMA_SERVER"),
        cfg!(debug_assertions),
        &|path| path.exists(),
    ))
}

#[tauri::command]
fn sidecar_start(slot: tauri::State<SidecarSlot>) -> Result<(), String> {
    let mut guard = slot
        .0
        .lock()
        .map_err(|_| "sidecar state unavailable".to_string())?;
    if guard.as_mut().is_some_and(|running| running.is_healthy()) {
        return Ok(());
    }
    guard.take();
    *guard = Some(Sidecar::start(&sidecar_path()?)?);
    Ok(())
}

#[tauri::command]
fn sidecar_health(slot: tauri::State<SidecarSlot>) -> Result<bool, String> {
    let mut guard = slot
        .0
        .lock()
        .map_err(|_| "sidecar state unavailable".to_string())?;
    Ok(guard.as_mut().is_some_and(|running| running.is_healthy()))
}

#[tauri::command]
fn sidecar_stop(slot: tauri::State<SidecarSlot>) -> Result<(), String> {
    let mut guard = slot
        .0
        .lock()
        .map_err(|_| "sidecar state unavailable".to_string())?;
    if let Some(mut running) = guard.take() {
        running.stop();
    }
    Ok(())
}

/// First-run setup shows only the card, so the window fits it. The app window returns to its normal size afterwards.
#[tauri::command]
fn set_window_layout(window: tauri::WebviewWindow, setup: bool) -> Result<(), String> {
    let fail = |error: tauri::Error| error.to_string();
    if setup {
        window
            .set_min_size(None::<LogicalSize<f64>>)
            .map_err(fail)?;
        window
            .set_size(LogicalSize::new(504.0, 202.0))
            .map_err(fail)?;
    } else {
        window
            .set_min_size(Some(LogicalSize::new(456.0, 480.0)))
            .map_err(fail)?;
        window
            .set_size(LogicalSize::new(800.0, 600.0))
            .map_err(fail)?;
    }
    window.center().map_err(fail)
}

/// Cancel on the first-run setup card: close the app.
#[tauri::command]
fn cancel_setup(app: tauri::AppHandle) {
    app.exit(0);
}

/// A folder the user confirmed earlier: open its storage now. Without folder.json nothing is created.
fn open_remembered_storage(app: &tauri::AppHandle) {
    if let Some(folder) = folder_commands::remembered_folder() {
        app.state::<storage::commands::Storage>().open_at(&folder);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // If the server path cannot be found the manager still starts; starting a model then reports the error.
    let server = sidecar_path().unwrap_or_else(|_| PathBuf::from("llama-server.exe"));
    let models = Arc::new(ModelManager::new(
        folder_commands::startup_models_dir(),
        server,
        models::catalog(),
    ));
    let health = Arc::new(chat::supervisor::Shared::default());
    chat::supervisor::start_active(Arc::clone(&models), Arc::clone(&health));
    chat::supervisor::spawn(Arc::clone(&models), Arc::clone(&health));
    let app = tauri::Builder::default()
        .manage(SidecarSlot::default())
        .manage(models)
        .manage(health)
        .manage(chat::engine::ChatEngine::default())
        .manage(flow::FlowEngine::default())
        .manage(storage::commands::Storage::default())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            sidecar_start,
            sidecar_health,
            sidecar_stop,
            set_window_layout,
            cancel_setup,
            model_list,
            machine_check,
            model_status,
            model_download_start,
            model_download_pause,
            model_download_resume,
            model_repair_download,
            model_check,
            model_record_repair,
            model_import,
            model_import_cancel,
            model_pick_file,
            model_accept_unknown,
            model_discard_unknown,
            model_switch,
            model_self_test,
            model_delete,
            folder_check,
            folder_default,
            folder_pick,
            folder_use,
            storage_status,
            storage_repair,
            artifact_list,
            artifact_save,
            artifact_delete,
            note_list,
            note_save,
            note_delete,
            task_list,
            task_save,
            task_delete,
            trash_empty,
            chat_list,
            chat_save,
            chat_remove,
            setting_all,
            setting_set,
            chat_send,
            chat_poll,
            chat_stop,
            chat_health,
            chat_restart,
            flow_start,
            flow_answer,
            flow_back,
            flow_cancel,
            flow_finish,
            tool_open,
            tool_website,
            note_open
        ])
        .setup(|app| {
            open_remembered_storage(app.handle());
            if spike::enabled() {
                spike::start(app.handle());
            }
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            stop_running(&handle.state::<SidecarSlot>());
            handle.state::<Arc<ModelManager>>().stop_all();
        }
    });
}

/// Stops the sidecar if one is running, so no llama-server outlives the app.
fn stop_running(slot: &SidecarSlot) {
    if let Some(mut running) = slot.0.lock().ok().and_then(|mut guard| guard.take()) {
        running.stop();
    }
}
