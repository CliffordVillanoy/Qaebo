//! Local storage (SPEC-005): artifacts and notes as files, everything else in SQLite, all under the chosen data folder.
//!
//! Layout: `artifacts\<category>\`, `notes\`, `db\qaebo.sqlite`, `logs\` (and `models\`, owned by the model manager).
//! The store is only ever opened after the user confirmed a folder, so nothing exists on disk before that.

pub mod commands;
pub mod error;
pub mod files;
pub mod log;
pub mod migrations;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use error::{Error, Result};
use log::Log;

type Writer = fn(&Path, &[u8]) -> Result<()>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artifact {
    pub id: i64,
    pub title: String,
    pub cat: String,
    pub mode: String,
    pub model: String,
    pub when: String,
    pub order: i64,
    pub prompt: String,
    pub body: String,
    /// "active", "archived" or "trash".
    pub state: String,
    /// Language extension of a new test script; not stored, the file name keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub at: i64,
    #[serde(default)]
    pub gone: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: i64,
    pub t: String,
    pub due: Option<String>,
    /// "open", "done", "archived" or "trash".
    pub state: String,
    pub at: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chat {
    #[serde(default)]
    pub id: Option<i64>,
    pub title: String,
    pub when: String,
    /// Unix seconds of the last save, set by the core. The UI builds the "Yesterday" style label from it.
    #[serde(default)]
    pub updated: i64,
    /// Messages exactly as the UI keeps them. The core does not read them.
    pub msgs: Vec<serde_json::Value>,
}

pub struct Store {
    root: PathBuf,
    conn: Mutex<Connection>,
    pub log: Log,
    write: Writer,
    /// Files that loaded as empty because they could not be read. The screen holds the empty text, so they are
    /// not saved over until a later load has read them.
    unread: Mutex<HashSet<PathBuf>>,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn preview(body: &str) -> String {
    body.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(90)
        .collect()
}

fn require(confirmed: bool) -> Result<()> {
    if confirmed {
        Ok(())
    } else {
        Err(Error::ConfirmRequired)
    }
}

impl Store {
    /// Creates the folders and opens the database. An unreadable or newer database gives `NeedsRepair`
    /// and is left exactly as it is.
    pub fn open(root: &Path) -> Result<Store> {
        for folder in ["db", "artifacts", "notes", "logs"] {
            fs::create_dir_all(root.join(folder))?;
        }
        let mut conn = Connection::open(root.join("db").join("qaebo.sqlite"))?;
        conn.query_row("PRAGMA journal_mode=WAL", [], |row| row.get::<_, String>(0))?;
        conn.pragma_update(None, "synchronous", "FULL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let check: String = conn.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
        if check != "ok" {
            return Err(Error::NeedsRepair);
        }
        migrations::migrate(&mut conn)?;
        files::remove_stale_temps(&root.join("artifacts"));
        files::remove_stale_temps(&root.join("notes"));
        Ok(Store {
            root: root.to_path_buf(),
            conn: Mutex::new(conn),
            log: Log(root.join("logs").join("qaebo.log")),
            write: files::write_atomic,
            unread: Mutex::default(),
        })
    }

    /// Repair, only after the user chose it: keeps the damaged database next to the new one, starts a fresh database
    /// and rebuilds the artifact and note index from the files. Chats, tasks and settings in the damaged database are not recovered.
    pub fn repair(root: &Path) -> Result<Store> {
        let stamp = now_secs();
        let db = root.join("db");
        for suffix in ["", "-wal", "-shm"] {
            let from = db.join(format!("qaebo.sqlite{suffix}"));
            if from.exists() {
                fs::rename(
                    &from,
                    db.join(format!("qaebo.sqlite{suffix}.damaged-{stamp}")),
                )?;
            }
        }
        let store = Store::open(root)?;
        store.rebuild_index()?;
        store.log.event("repair_done", &[]);
        Ok(store)
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn artifacts_dir(&self) -> PathBuf {
        self.root.join("artifacts")
    }

    fn notes_dir(&self) -> PathBuf {
        self.root.join("notes")
    }

    fn read_body(&self, base: PathBuf, rel: &str, id: i64) -> String {
        let Ok(path) = files::confine(&base, rel) else {
            self.log.event("file_unreadable", &[("id", id)]);
            return String::new();
        };
        match fs::read_to_string(&path) {
            Ok(text) => {
                self.unread().remove(&path);
                text
            }
            Err(error) => {
                self.log.event("file_unreadable", &[("id", id)]);
                // A file that is gone holds nothing to protect.
                if error.kind() != ErrorKind::NotFound {
                    self.unread().insert(path);
                }
                String::new()
            }
        }
    }

    fn unread(&self) -> MutexGuard<'_, HashSet<PathBuf>> {
        self.unread
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Refuses a save that would replace (or move away from) a file whose text was never read.
    fn keep_unreadable(&self, base: &Path, rel: &str) -> Result<()> {
        let path = files::confine(base, rel)?;
        match fs::read_to_string(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Ok(_) if !self.unread().contains(&path) => Ok(()),
            _ => Err(Error::Unreadable),
        }
    }

    fn remove_file(&self, base: PathBuf, rel: &str) {
        if let Ok(path) = files::confine(&base, rel) {
            let _ = fs::remove_file(path);
        }
    }

    // ---------- artifacts ----------

    pub fn artifact_list(&self) -> Result<Vec<Artifact>> {
        let rows: Vec<(Artifact, String)> = {
            let conn = self.conn();
            let mut statement = conn.prepare("SELECT id, title, category, mode, model, when_text, sort_order, prompt, state, rel_path FROM artifacts ORDER BY sort_order DESC, id DESC")?;
            statement
                .query_map([], |row| {
                    let artifact = Artifact {
                        ext: None,
                        id: row.get(0)?,
                        title: row.get(1)?,
                        cat: row.get(2)?,
                        mode: row.get(3)?,
                        model: row.get(4)?,
                        when: row.get(5)?,
                        order: row.get(6)?,
                        prompt: row.get(7)?,
                        body: String::new(),
                        state: row.get(8)?,
                    };
                    Ok((artifact, row.get(9)?))
                })?
                .collect::<std::result::Result<_, _>>()?
        };
        Ok(rows
            .into_iter()
            .map(|(mut artifact, rel)| {
                artifact.body = self.read_body(self.artifacts_dir(), &rel, artifact.id);
                artifact
            })
            .collect())
    }

    pub fn artifact_save(&self, a: &Artifact) -> Result<()> {
        let dir = files::category_dir(&a.cat)?;
        if !["active", "archived", "trash"].contains(&a.state.as_str()) {
            return Err(Error::BadName);
        }
        let conn = self.conn();
        let existing: Option<String> = conn
            .query_row(
                "SELECT rel_path FROM artifacts WHERE id = ?1",
                [a.id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(old) = &existing {
            self.keep_unreadable(&self.artifacts_dir(), old)?;
        }
        let rel = match &existing {
            Some(old) if old.starts_with(&format!("{dir}/")) => old.clone(),
            _ => format!(
                "{dir}/{}-{}.{}",
                a.id,
                files::slug(&a.title),
                files::extension_for_artifact(&a.cat, &a.body, a.ext.as_deref())
            ),
        };
        let path = files::confine(&self.artifacts_dir(), &rel)?;
        (self.write)(&path, a.body.as_bytes())?;
        conn.execute(
            "INSERT INTO artifacts (id, title, category, mode, model, when_text, sort_order, prompt, preview, rel_path, state)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(id) DO UPDATE SET title = ?2, category = ?3, mode = ?4, model = ?5, when_text = ?6, sort_order = ?7, prompt = ?8, preview = ?9, rel_path = ?10, state = ?11",
            params![a.id, a.title, a.cat, a.mode, a.model, a.when, a.order, a.prompt, preview(&a.body), rel, a.state],
        )?;
        if let Some(old) = existing.filter(|old| *old != rel) {
            self.remove_file(self.artifacts_dir(), &old);
        }
        Ok(())
    }

    /// Delete forever. The UI has already asked the user; the core refuses without the flag.
    pub fn artifact_delete(&self, id: i64, confirmed: bool) -> Result<()> {
        require(confirmed)?;
        let conn = self.conn();
        let rel: String = conn
            .query_row(
                "SELECT rel_path FROM artifacts WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::NotFound)?;
        conn.execute("DELETE FROM artifacts WHERE id = ?1", [id])?;
        self.remove_file(self.artifacts_dir(), &rel);
        Ok(())
    }

    // ---------- notes ----------

    pub fn note_list(&self) -> Result<Vec<Note>> {
        let rows: Vec<(Note, String)> = {
            let conn = self.conn();
            let mut statement =
                conn.prepare("SELECT id, title, at, state, rel_path FROM notes ORDER BY at DESC")?;
            statement
                .query_map([], |row| {
                    let state: String = row.get(3)?;
                    Ok((
                        Note {
                            id: row.get(0)?,
                            title: row.get(1)?,
                            body: String::new(),
                            at: row.get(2)?,
                            gone: state == "trash",
                        },
                        row.get(4)?,
                    ))
                })?
                .collect::<std::result::Result<_, _>>()?
        };
        Ok(rows
            .into_iter()
            .map(|(mut note, rel)| {
                note.body = self.read_body(self.notes_dir(), &rel, note.id);
                note
            })
            .collect())
    }

    /// The file of one note, for Notepad. Only a file that exists inside the notes folder.
    pub fn note_file(&self, id: i64) -> Result<PathBuf> {
        let rel: String = self
            .conn()
            .query_row("SELECT rel_path FROM notes WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?
            .ok_or(Error::NotFound)?;
        let path = files::confine(&self.notes_dir(), &rel)?;
        if path.is_file() {
            Ok(path)
        } else {
            Err(Error::NotFound)
        }
    }

    pub fn note_save(&self, n: &Note) -> Result<()> {
        let conn = self.conn();
        let existing: Option<String> = conn
            .query_row("SELECT rel_path FROM notes WHERE id = ?1", [n.id], |row| {
                row.get(0)
            })
            .optional()?;
        if let Some(old) = &existing {
            self.keep_unreadable(&self.notes_dir(), old)?;
        }
        let rel = existing.unwrap_or_else(|| format!("{}-{}.md", n.id, files::slug(&n.title)));
        let path = files::confine(&self.notes_dir(), &rel)?;
        (self.write)(&path, n.body.as_bytes())?;
        conn.execute(
            "INSERT INTO notes (id, title, rel_path, at, state) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET title = ?2, at = ?4, state = ?5",
            params![
                n.id,
                n.title,
                rel,
                n.at,
                if n.gone { "trash" } else { "active" }
            ],
        )?;
        Ok(())
    }

    pub fn note_delete(&self, id: i64, confirmed: bool) -> Result<()> {
        require(confirmed)?;
        let conn = self.conn();
        let rel: String = conn
            .query_row("SELECT rel_path FROM notes WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?
            .ok_or(Error::NotFound)?;
        conn.execute("DELETE FROM notes WHERE id = ?1", [id])?;
        self.remove_file(self.notes_dir(), &rel);
        Ok(())
    }

    // ---------- tasks ----------

    pub fn task_list(&self) -> Result<Vec<Task>> {
        let conn = self.conn();
        let mut statement =
            conn.prepare("SELECT id, title, due, state, at_text FROM tasks ORDER BY id")?;
        let tasks = statement
            .query_map([], |row| {
                Ok(Task {
                    id: row.get(0)?,
                    t: row.get(1)?,
                    due: row.get(2)?,
                    state: row.get(3)?,
                    at: row.get(4)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(tasks)
    }

    pub fn task_save(&self, t: &Task) -> Result<()> {
        if !["open", "done", "archived", "trash"].contains(&t.state.as_str()) {
            return Err(Error::BadName);
        }
        self.conn().execute(
            "INSERT INTO tasks (id, title, due, state, at_text) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET title = ?2, due = ?3, state = ?4, at_text = ?5",
            params![t.id, t.t, t.due, t.state, t.at],
        )?;
        Ok(())
    }

    pub fn task_delete(&self, id: i64, confirmed: bool) -> Result<()> {
        require(confirmed)?;
        match self
            .conn()
            .execute("DELETE FROM tasks WHERE id = ?1", [id])?
        {
            0 => Err(Error::NotFound),
            _ => Ok(()),
        }
    }

    // ---------- trash ----------

    /// Empty Trash: deletes every trashed artifact, note and task for good. Only on the user's action.
    pub fn trash_empty(&self, confirmed: bool) -> Result<usize> {
        require(confirmed)?;
        let mut removed = 0;
        for (table, base) in [
            ("artifacts", self.artifacts_dir()),
            ("notes", self.notes_dir()),
        ] {
            let rows: Vec<(i64, String)> = {
                let conn = self.conn();
                let mut statement = conn.prepare(&format!(
                    "SELECT id, rel_path FROM {table} WHERE state = 'trash'"
                ))?;
                statement
                    .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                    .collect::<std::result::Result<_, _>>()?
            };
            for (id, rel) in rows {
                self.conn()
                    .execute(&format!("DELETE FROM {table} WHERE id = ?1"), [id])?;
                self.remove_file(base.clone(), &rel);
                removed += 1;
            }
        }
        removed += self
            .conn()
            .execute("DELETE FROM tasks WHERE state = 'trash'", [])?;
        Ok(removed)
    }

    // ---------- chats ----------

    pub fn chat_list(&self) -> Result<Vec<Chat>> {
        let conn = self.conn();
        let mut chats = conn.prepare(
            "SELECT id, title, when_text, updated FROM chats ORDER BY updated DESC, id DESC",
        )?;
        let heads: Vec<(i64, String, String, i64)> = chats
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })?
            .collect::<std::result::Result<_, _>>()?;
        let mut messages =
            conn.prepare("SELECT data FROM messages WHERE chat_id = ?1 ORDER BY seq")?;
        let mut out = Vec::with_capacity(heads.len());
        for (id, title, when, updated) in heads {
            let texts: Vec<String> = messages
                .query_map([id], |row| row.get(0))?
                .collect::<std::result::Result<_, _>>()?;
            let msgs = texts
                .iter()
                .map(|text| serde_json::from_str(text).map_err(|_| Error::NeedsRepair))
                .collect::<Result<_>>()?;
            out.push(Chat {
                id: Some(id),
                title,
                when,
                updated,
                msgs,
            });
        }
        Ok(out)
    }

    /// Saves a whole chat in one transaction and returns its id.
    pub fn chat_save(&self, chat: &Chat) -> Result<i64> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let id = match chat.id {
            Some(id)
                if tx.execute(
                    "UPDATE chats SET title = ?2, when_text = ?3, updated = ?4 WHERE id = ?1",
                    params![id, chat.title, chat.when, now_secs() as i64],
                )? > 0 =>
            {
                id
            }
            _ => {
                tx.execute(
                    "INSERT INTO chats (title, when_text, updated) VALUES (?1, ?2, ?3)",
                    params![chat.title, chat.when, now_secs() as i64],
                )?;
                tx.last_insert_rowid()
            }
        };
        tx.execute("DELETE FROM messages WHERE chat_id = ?1", [id])?;
        for (seq, message) in chat.msgs.iter().enumerate() {
            tx.execute(
                "INSERT INTO messages (chat_id, seq, data) VALUES (?1, ?2, ?3)",
                params![id, seq as i64, message.to_string()],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    /// Takes a chat out of the list when the UI reopens it as the current chat. Not a user "delete chat" (out of scope, Q56).
    pub fn chat_remove(&self, id: i64) -> Result<()> {
        self.conn()
            .execute("DELETE FROM chats WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---------- settings ----------

    pub fn setting_all(&self) -> Result<HashMap<String, String>> {
        let conn = self.conn();
        let mut statement = conn.prepare("SELECT key, value FROM settings")?;
        let all = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(all)
    }

    pub fn setting_set(&self, key: &str, value: &str) -> Result<()> {
        let key_ok = !key.is_empty()
            && key.len() <= 64
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
        if !key_ok || value.len() > 10_000 {
            return Err(Error::BadName);
        }
        self.conn().execute("INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2", params![key, value])?;
        Ok(())
    }

    // ---------- repair ----------

    /// Index rows for every artifact and note file found. Titles come from the file names; prompts, modes and states are lost.
    fn rebuild_index(&self) -> Result<()> {
        let id_and_title = |name: &str| -> Option<(i64, String)> {
            let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
            let (id, slug) = stem.split_once('-')?;
            let title = slug.replace('-', " ");
            let mut chars = title.chars();
            let title = chars
                .next()
                .map(|c| c.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default();
            Some((id.parse().ok()?, title))
        };
        let modified_ms = |path: &Path| {
            fs::metadata(path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_millis() as i64)
        };
        let conn = self.conn();
        for category in fs::read_dir(self.artifacts_dir())?
            .flatten()
            .filter(|e| e.path().is_dir())
        {
            let cat = category.file_name().to_string_lossy().into_owned();
            if files::category_dir(&cat).is_err() {
                continue;
            }
            for file in fs::read_dir(category.path())?.flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                let Some((id, title)) = id_and_title(&name) else {
                    continue;
                };
                let body = fs::read_to_string(file.path()).unwrap_or_default();
                conn.execute(
                    "INSERT OR IGNORE INTO artifacts (id, title, category, mode, model, when_text, sort_order, prompt, preview, rel_path, state) VALUES (?1, ?2, ?3, '', '', '', ?4, '', ?5, ?6, 'active')",
                    params![id, title, cat, modified_ms(&file.path()), preview(&body), format!("{cat}/{name}")],
                )?;
            }
        }
        for file in fs::read_dir(self.notes_dir())?.flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let Some((id, title)) = id_and_title(&name) else {
                continue;
            };
            conn.execute("INSERT OR IGNORE INTO notes (id, title, rel_path, at, state) VALUES (?1, ?2, ?3, ?4, 'active')", params![id, title, name, modified_ms(&file.path())])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
