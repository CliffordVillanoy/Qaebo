//! IPC commands for storage (SPEC-005). Errors reach the UI as short codes only.
//! Commands are async so SQLite work stays off the main thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tauri::State;

use super::error::{Error, Result};
use super::{Artifact, Chat, Note, Store, Task};

enum Slot {
    /// No folder confirmed yet: nothing exists on disk.
    NotReady,
    Ready(Arc<Store>),
    /// Unreadable or newer data. Nothing is touched until the user chooses Repair.
    NeedsRepair(PathBuf),
    Failed(&'static str),
}

pub struct Storage {
    slot: Mutex<Slot>,
}

impl Default for Storage {
    fn default() -> Self {
        Storage {
            slot: Mutex::new(Slot::NotReady),
        }
    }
}

impl Storage {
    fn lock(&self) -> std::sync::MutexGuard<'_, Slot> {
        self.slot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Opens the store in a confirmed data folder and returns the resulting status code.
    pub fn open_at(&self, root: &Path) -> &'static str {
        let slot = match Store::open(root) {
            Ok(store) => Slot::Ready(Arc::new(store)),
            Err(Error::NeedsRepair) => Slot::NeedsRepair(root.to_path_buf()),
            Err(other) => Slot::Failed(other.code()),
        };
        *self.lock() = slot;
        self.status()
    }

    pub fn status(&self) -> &'static str {
        match &*self.lock() {
            Slot::NotReady => "not_ready",
            Slot::Ready(_) => "ready",
            Slot::NeedsRepair(_) => "needs_repair",
            Slot::Failed(code) => code,
        }
    }

    fn store(&self) -> std::result::Result<Arc<Store>, String> {
        match &*self.lock() {
            Slot::Ready(store) => Ok(Arc::clone(store)),
            Slot::NotReady => Err("not_ready".into()),
            Slot::NeedsRepair(_) => Err("needs_repair".into()),
            Slot::Failed(code) => Err((*code).into()),
        }
    }

    pub(crate) fn run<T>(
        &self,
        action: impl FnOnce(&Store) -> Result<T>,
    ) -> std::result::Result<T, String> {
        let store = self.store()?;
        action(&store).map_err(|error| {
            store.log.event(error.code(), &[]);
            error.code().to_string()
        })
    }

    /// A log line for work outside the store. Before a folder is confirmed there is no log to write to.
    pub(crate) fn log(&self, code: &str, context: &[(&'static str, i64)]) {
        if let Ok(store) = self.store() {
            store.log.event(code, context);
        }
    }

    fn repair(&self) -> std::result::Result<&'static str, String> {
        let root = match &*self.lock() {
            Slot::NeedsRepair(root) => root.clone(),
            _ => return Err("not_needed".into()),
        };
        let store = Store::repair(&root).map_err(|error| error.code().to_string())?;
        *self.lock() = Slot::Ready(Arc::new(store));
        Ok("ready")
    }
}

type St<'a> = State<'a, Storage>;

#[tauri::command]
pub async fn storage_status(storage: St<'_>) -> Result2<&'static str> {
    Ok(storage.status())
}

/// The user pressed Repair (the UI asks first). `confirmed` makes that explicit to the core.
#[tauri::command]
pub async fn storage_repair(confirmed: bool, storage: St<'_>) -> Result2<&'static str> {
    if !confirmed {
        return Err("confirm_required".into());
    }
    storage.repair()
}

type Result2<T> = std::result::Result<T, String>;

#[tauri::command]
pub async fn artifact_list(storage: St<'_>) -> Result2<Vec<Artifact>> {
    storage.run(|s| s.artifact_list())
}
#[tauri::command]
pub async fn artifact_save(artifact: Artifact, storage: St<'_>) -> Result2<()> {
    storage.run(|s| s.artifact_save(&artifact))
}
#[tauri::command]
pub async fn artifact_delete(id: i64, confirmed: bool, storage: St<'_>) -> Result2<()> {
    storage.run(|s| s.artifact_delete(id, confirmed))
}

#[tauri::command]
pub async fn note_list(storage: St<'_>) -> Result2<Vec<Note>> {
    storage.run(|s| s.note_list())
}
#[tauri::command]
pub async fn note_save(note: Note, storage: St<'_>) -> Result2<()> {
    storage.run(|s| s.note_save(&note))
}
#[tauri::command]
pub async fn note_delete(id: i64, confirmed: bool, storage: St<'_>) -> Result2<()> {
    storage.run(|s| s.note_delete(id, confirmed))
}

#[tauri::command]
pub async fn task_list(storage: St<'_>) -> Result2<Vec<Task>> {
    storage.run(|s| s.task_list())
}
#[tauri::command]
pub async fn task_save(task: Task, storage: St<'_>) -> Result2<()> {
    storage.run(|s| s.task_save(&task))
}
#[tauri::command]
pub async fn task_delete(id: i64, confirmed: bool, storage: St<'_>) -> Result2<()> {
    storage.run(|s| s.task_delete(id, confirmed))
}

#[tauri::command]
pub async fn trash_empty(confirmed: bool, storage: St<'_>) -> Result2<usize> {
    storage.run(|s| s.trash_empty(confirmed))
}

#[tauri::command]
pub async fn chat_list(storage: St<'_>) -> Result2<Vec<Chat>> {
    storage.run(|s| s.chat_list())
}
#[tauri::command]
pub async fn chat_save(chat: Chat, storage: St<'_>) -> Result2<i64> {
    storage.run(|s| s.chat_save(&chat))
}
#[tauri::command]
pub async fn chat_remove(id: i64, storage: St<'_>) -> Result2<()> {
    storage.run(|s| s.chat_remove(id))
}

#[tauri::command]
pub async fn setting_all(storage: St<'_>) -> Result2<HashMap<String, String>> {
    storage.run(|s| s.setting_all())
}
#[tauri::command]
pub async fn setting_set(key: String, value: String, storage: St<'_>) -> Result2<()> {
    storage.run(|s| s.setting_set(&key, &value))
}
