//! IPC commands for tools. They take a tool id or a note id, never a name, path, argument or address.
//! Async so the registry and file work stays off the main thread. The log gets a code and numbers only.

use tauri::State;

use super::system::System;
use super::{Opened, Tool, open, open_file, spawn, website};
use crate::storage::commands::Storage;

fn known(id: &str, storage: &Storage) -> Result<Tool, String> {
    Tool::from_id(id).ok_or_else(|| {
        storage.log("tool_unknown", &[]);
        "unknown_tool".to_string()
    })
}

/// "opened" or "not_installed".
#[tauri::command]
pub async fn tool_open(id: String, storage: State<'_, Storage>) -> Result<&'static str, String> {
    let tool = known(&id, &storage)?;
    let (code, result) = match open(tool, &System, &spawn) {
        Ok(Opened::Opened) => ("tool_opened", Ok("opened")),
        Ok(Opened::NotInstalled) => ("tool_not_installed", Ok("not_installed")),
        Err(error) => ("tool_launch_failed", Err(error.code().to_string())),
    };
    storage.log(code, &[("tool", tool.number())]);
    result
}

#[tauri::command]
pub async fn tool_website(id: String, storage: State<'_, Storage>) -> Result<(), String> {
    let tool = known(&id, &storage)?;
    let result = website(tool, &System, &spawn).map_err(|error| error.code().to_string());
    let code = if result.is_ok() {
        "website_opened"
    } else {
        "website_failed"
    };
    storage.log(code, &[("tool", tool.number())]);
    result
}

/// Opens a note's own file in Notepad.
#[tauri::command]
pub async fn note_open(id: i64, storage: State<'_, Storage>) -> Result<(), String> {
    let file = storage.run(|store| store.note_file(id))?;
    let result = open_file(&file, &System, &spawn).map_err(|error| error.code().to_string());
    let code = if result.is_ok() {
        "note_opened"
    } else {
        "note_open_failed"
    };
    storage.log(code, &[("id", id)]);
    result
}
