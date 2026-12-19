//! logs\qaebo.log (PRD 16). A line is a time, an error code and numbers. Text parameters do not exist on purpose,
//! so a prompt, a title or artifact content cannot reach the log.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_BYTES: u64 = 512 * 1024;

pub struct Log(pub PathBuf);

impl Log {
    /// `context` is (name, number) pairs, for example `[("id", 7)]`.
    pub fn event(&self, code: &str, context: &[(&'static str, i64)]) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let mut line = format!("{now} {code}");
        for (name, value) in context {
            line.push_str(&format!(" {name}={value}"));
        }
        line.push('\n');
        // shortcut: one old file kept, not a rotation set; upgrade if logs ever need more history.
        if fs::metadata(&self.0).is_ok_and(|m| m.len() > MAX_BYTES) {
            let _ = fs::rename(&self.0, self.0.with_extension("old"));
        }
        // Logging must never break the action it describes.
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.0) {
            let _ = file.write_all(line.as_bytes());
        }
    }
}
