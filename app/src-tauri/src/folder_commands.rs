//! IPC commands for the storage-folder step (SPEC-004). The webview names a folder; the checks happen here.
//! Errors go to the UI as short codes, like the model commands.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use tauri::State;
use tauri_plugin_dialog::DialogExt;

use crate::folders::{self, Places};
use crate::machine;
use crate::manager::ModelManager;
use crate::models::{self, DATA_DIR};
use crate::storage::commands::Storage;

#[derive(Serialize)]
pub struct FolderView {
    path: String,
    /// "system_folder", "read_only" or "bad_name"; none when the folder can be used.
    issue: Option<&'static str>,
    /// "OneDrive", "Dropbox" or "Google Drive" when the folder is cloud-synced.
    cloud: Option<&'static str>,
    free_bytes: u64,
}

fn view(report: folders::Report) -> FolderView {
    let free_bytes = machine::read(&report.path).free_disk_bytes;
    FolderView {
        path: report.path.to_string_lossy().into_owned(),
        issue: report.issue.map(folders::Issue::code),
        cloud: report.cloud.map(folders::Cloud::name),
        free_bytes,
    }
}

/// Where models go at start-up: the remembered folder when it is still usable, otherwise the default.
pub fn startup_models_dir() -> PathBuf {
    remembered_folder().map_or_else(models::models_dir, |folder| {
        folders::models_dir_for(&folder)
    })
}

/// The folder the user confirmed earlier, when it is still usable.
pub fn remembered_folder() -> Option<PathBuf> {
    let folder = folders::load_choice(Path::new(DATA_DIR))?;
    // No write test at start-up: it would touch the disk before the user has done anything.
    let report = folders::check_with(&folder.to_string_lossy(), &Places::from_system(), &|_| {
        Ok(())
    });
    report.issue.is_none().then_some(report.path)
}

#[tauri::command]
pub async fn folder_check(path: String) -> Result<FolderView, String> {
    tauri::async_runtime::spawn_blocking(move || view(folders::check(&path)))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn folder_default() -> Result<FolderView, String> {
    folder_check(DATA_DIR.to_string()).await
}

/// Native folder picker. The dialog plugin's own commands stay denied: the webview can only ask for this one.
#[tauri::command]
pub async fn folder_pick(app: tauri::AppHandle) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .blocking_pick_folder()
            .and_then(|picked| picked.into_path().ok())
            .map(|path| path.to_string_lossy().into_owned())
    })
    .await
    .map_err(|error| error.to_string())
}

/// The user confirmed this folder. Checks it again, points new model files at `<folder>\models`
/// and remembers the choice. Files already stored stay where they are.
#[tauri::command]
pub async fn folder_use(
    path: String,
    manager: State<'_, Arc<ModelManager>>,
    storage: State<'_, Storage>,
) -> Result<String, String> {
    let manager = Arc::clone(&manager);
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        let report = folders::check(&path);
        if report.issue.is_some() {
            return Err("not_allowed".to_string());
        }
        manager
            .set_dir(folders::models_dir_for(&report.path))
            .map_err(str::to_string)?;
        folders::save_choice(Path::new(DATA_DIR), &report.path).map_err(|_| "save_failed")?;
        Ok(report.path)
    })
    .await
    .map_err(|error| error.to_string())??;
    // The folder is confirmed: only now is the data folder created and the storage opened (SPEC-005).
    storage.open_at(&chosen);
    Ok(chosen.to_string_lossy().into_owned())
}
