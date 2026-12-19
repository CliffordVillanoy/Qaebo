//! Model manager (SPEC-003): what is installed, import, self-test, switch, repair checks and delete.
//! Switching never deletes anything and never leaves the user without a working model:
//! the new server is started and tested first, and the old one is stopped only after that passes.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::download::{Downloader, Phase, Status, copy_with_pause, matches_hash, sha256_file};
use crate::models::{Index, ModelSpec};
use crate::sidecar::{Endpoint, MODEL_STARTUP_TIMEOUT, Sidecar};

/// Q73: ask before a repair download above this size.
pub const REPAIR_CONFIRM_BYTES: u64 = 100 * 1024 * 1024;
const PENDING_IMPORT: &str = "import.pending";

#[derive(Debug, PartialEq, Eq)]
pub enum ImportOutcome {
    /// The file matches a pinned model and is installed.
    Known(String),
    /// Not on the pinned list: warn, and use it only after the self-test passes (`accept_unknown`).
    Unknown {
        sha256: String,
    },
    Cancelled,
}

/// The old model stays active after any of these (Q79).
#[derive(Debug, PartialEq, Eq)]
pub enum SwitchError {
    NotInstalled,
    StartFailed,
    SelfTestFailed,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DeleteError {
    NotInstalled,
    InUse,
    OnlyModel,
    Io(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    Missing(String),
    Damaged(String),
}

pub struct ModelManager {
    dir: RwLock<PathBuf>,
    server: PathBuf,
    catalog: Vec<ModelSpec>,
    pub downloader: Downloader,
    running: Mutex<Option<(String, Sidecar)>>,
    cancel: AtomicBool,
    index_lock: Mutex<()>,
}

impl ModelManager {
    pub fn new(dir: PathBuf, server: PathBuf, catalog: Vec<ModelSpec>) -> Self {
        ModelManager {
            dir: RwLock::new(dir),
            server,
            catalog,
            downloader: Downloader::default(),
            running: Mutex::new(None),
            cancel: AtomicBool::new(false),
            index_lock: Mutex::new(()),
        }
    }

    /// The folder the models live in. Changes when the user confirms another storage folder.
    pub fn dir(&self) -> PathBuf {
        self.dir.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Points new downloads and imports at another folder. Models already stored are not moved.
    /// Refused while a download is running, so a file never ends up half in each folder.
    pub fn set_dir(&self, dir: PathBuf) -> Result<(), &'static str> {
        if matches!(
            self.downloader.status().phase,
            Phase::Downloading | Phase::Paused | Phase::Verifying
        ) {
            return Err("busy");
        }
        *self.dir.write().unwrap_or_else(|e| e.into_inner()) = dir;
        Ok(())
    }

    pub fn catalog(&self) -> &[ModelSpec] {
        &self.catalog
    }

    pub fn spec(&self, id: &str) -> Option<&ModelSpec> {
        self.catalog.iter().find(|spec| spec.id == id)
    }

    pub fn index(&self) -> Index {
        Index::load(&self.dir())
    }

    pub fn model_path(&self, id: &str) -> PathBuf {
        match self.spec(id) {
            Some(spec) => self.dir().join(&spec.file_name),
            None => self.dir().join(format!("{id}.gguf")),
        }
    }

    pub fn download_status(&self) -> Status {
        let status = self.downloader.status();
        if let (Phase::Ready, Some(id)) = (&status.phase, &status.model_id) {
            let _ = self.update_index(|index| {
                if !index.installed.contains(id) {
                    index.installed.push(id.clone());
                }
            });
        }
        status
    }

    pub fn active_id(&self) -> Option<String> {
        self.running
            .lock()
            .expect("running lock")
            .as_ref()
            .map(|(id, _)| id.clone())
    }

    /// Where the running model's server listens, for the chat engine.
    pub fn endpoint(&self) -> Option<Endpoint> {
        self.running
            .lock()
            .expect("running lock")
            .as_ref()
            .map(|(_, server)| server.endpoint())
    }

    pub fn active_is_healthy(&self) -> bool {
        self.running
            .lock()
            .expect("running lock")
            .as_mut()
            .is_some_and(|(_, server)| server.is_healthy())
    }

    /// FR-06: one short prompt through the running model.
    pub fn self_test_active(&self) -> bool {
        self.running
            .lock()
            .expect("running lock")
            .as_ref()
            .is_some_and(|(_, server)| server.self_test())
    }

    pub fn stop_all(&self) {
        if let Some((_, mut server)) = self.running.lock().expect("running lock").take() {
            server.stop();
        }
    }

    /// Stops a running import (the Cancel button). Reset with `reset_cancel` before the next one.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn reset_cancel(&self) {
        self.cancel.store(false, Ordering::Relaxed);
    }

    fn update_index(&self, change: impl FnOnce(&mut Index)) -> io::Result<()> {
        let _guard = self.index_lock.lock().expect("index lock");
        let mut index = Index::load(&self.dir());
        change(&mut index);
        index.save(&self.dir())
    }

    // ---- import (FR-05) ----

    /// Copies a user-picked file in and checks it against the pinned list.
    pub fn import(&self, source: &Path) -> io::Result<ImportOutcome> {
        fs::create_dir_all(self.dir())?;
        let pending = self.dir().join(PENDING_IMPORT);
        let mut reader = File::open(source)?;
        let mut writer = File::create(&pending)?;
        let finished =
            copy_with_pause(&mut reader, &mut writer, &self.cancel, |_| {}).map_err(|error| {
                match error {
                    crate::download::CopyError::Read(error)
                    | crate::download::CopyError::Write(error) => error,
                }
            })?;
        drop(writer);
        if !finished {
            let _ = fs::remove_file(&pending);
            return Ok(ImportOutcome::Cancelled);
        }
        let sha256 = sha256_file(&pending)?;
        let known = self
            .catalog
            .iter()
            .find(|spec| !spec.placeholder && spec.sha256.eq_ignore_ascii_case(&sha256));
        match known {
            Some(spec) => {
                let (id, target) = (spec.id.clone(), self.dir().join(&spec.file_name));
                let _ = fs::remove_file(&target);
                fs::rename(&pending, &target)?;
                self.update_index(|index| {
                    if !index.installed.contains(&id) {
                        index.installed.push(id.clone());
                    }
                })?;
                Ok(ImportOutcome::Known(id))
            }
            None => Ok(ImportOutcome::Unknown { sha256 }),
        }
    }

    /// Uses a file that is not on the pinned list, but only if it passes the self-test. Returns its id.
    pub fn accept_unknown(&self, sha256: &str) -> Result<String, SwitchError> {
        let pending = self.dir().join(PENDING_IMPORT);
        if !pending.exists() {
            return Err(SwitchError::NotInstalled);
        }
        let id = format!("custom-{}", &sha256[..sha256.len().min(8)]);
        let mut test_server = match self.start_tested(&pending) {
            Ok(server) => server,
            Err(error) => {
                // A file that fails the self-test is never kept.
                self.discard_unknown();
                return Err(error);
            }
        };
        test_server.stop();
        let target = self.model_path(&id);
        let _ = fs::remove_file(&target);
        fs::rename(&pending, &target).map_err(|_| SwitchError::StartFailed)?;
        self.update_index(|index| index.installed.push(id.clone()))
            .map_err(|_| SwitchError::StartFailed)?;
        Ok(id)
    }

    /// Drops an unknown file the user decided not to use (or whose self-test failed).
    pub fn discard_unknown(&self) {
        let _ = fs::remove_file(self.dir().join(PENDING_IMPORT));
    }

    // ---- self-test and switch (FR-06, FR-07, Q79) ----

    fn start_tested(&self, model: &Path) -> Result<Sidecar, SwitchError> {
        let mut server =
            Sidecar::start_with_model(&self.server, Some(model), MODEL_STARTUP_TIMEOUT)
                .map_err(|_| SwitchError::StartFailed)?;
        if server.self_test() {
            Ok(server)
        } else {
            server.stop();
            Err(SwitchError::SelfTestFailed)
        }
    }

    /// Makes `id` the running model. On any failure the previous model keeps running.
    pub fn switch(&self, id: &str) -> Result<(), SwitchError> {
        let path = self.model_path(id);
        if !self
            .index()
            .installed
            .iter()
            .any(|installed| installed == id)
            || !path.exists()
        {
            return Err(SwitchError::NotInstalled);
        }
        if self.active_id().as_deref() == Some(id) && self.active_is_healthy() {
            return Ok(());
        }
        let started = self.start_tested(&path)?;
        let old = self
            .running
            .lock()
            .expect("running lock")
            .replace((id.to_string(), started));
        if let Some((_, mut old_server)) = old {
            old_server.stop();
        }
        let _ = self.update_index(|index| index.active = Some(id.to_string()));
        Ok(())
    }

    // ---- repair and delete (FR-08, Q73, Q75, Q78) ----

    /// Installed models that are missing or fail their pinned checksum. Never falls back to another model.
    pub fn check_installed(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        for id in self.index().installed {
            let path = self.model_path(&id);
            if !path.exists() {
                problems.push(Problem::Missing(id));
                continue;
            }
            let pinned = self.spec(&id).filter(|spec| !spec.placeholder);
            if let Some(spec) = pinned
                && !matches_hash(&path, &spec.sha256).unwrap_or(false)
            {
                problems.push(Problem::Damaged(id));
            }
        }
        problems
    }

    pub fn repair_needs_confirmation(size_bytes: u64) -> bool {
        size_bytes > REPAIR_CONFIRM_BYTES
    }

    /// Q75: remember when repair last finished, to show it in Settings.
    pub fn record_repair(&self) -> io::Result<()> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0);
        self.update_index(|index| index.last_repair_unix = Some(now))
    }

    /// Q78: delete only an unused model, never the one in use and never the only one.
    pub fn delete(&self, id: &str) -> Result<(), DeleteError> {
        let index = self.index();
        if !index.installed.iter().any(|installed| installed == id) {
            return Err(DeleteError::NotInstalled);
        }
        if self.active_id().as_deref() == Some(id) || index.active.as_deref() == Some(id) {
            return Err(DeleteError::InUse);
        }
        if index.installed.len() <= 1 {
            return Err(DeleteError::OnlyModel);
        }
        fs::remove_file(self.model_path(id)).map_err(|error| DeleteError::Io(error.to_string()))?;
        self.update_index(|index| index.installed.retain(|installed| installed != id))
            .map_err(|error| DeleteError::Io(error.to_string()))
    }
}

impl Drop for ModelManager {
    fn drop(&mut self) {
        self.stop_all();
    }
}
