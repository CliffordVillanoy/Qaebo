pub mod sidecar;
pub mod spike;

use std::path::PathBuf;
use std::sync::Mutex;

use sidecar::Sidecar;
use tauri::{LogicalSize, Manager, RunEvent};

#[derive(Default)]
struct SidecarSlot(Mutex<Option<Sidecar>>);

/// Path to llama-server: QAEBO_LLAMA_SERVER overrides, otherwise the file beside the app.
fn sidecar_path() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("QAEBO_LLAMA_SERVER") {
        return Ok(PathBuf::from(path));
    }
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    Ok(exe.with_file_name("llama-server.exe"))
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .manage(SidecarSlot::default())
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![
            sidecar_start,
            sidecar_health,
            sidecar_stop,
            set_window_layout,
            cancel_setup
        ])
        .setup(|app| {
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
        }
    });
}

/// Stops the sidecar if one is running, so no llama-server outlives the app.
fn stop_running(slot: &SidecarSlot) {
    if let Some(mut running) = slot.0.lock().ok().and_then(|mut guard| guard.take()) {
        running.stop();
    }
}
