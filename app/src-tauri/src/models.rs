//! Pinned model list, model folder and the small index of installed models.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// App data folder until SPEC-004 adds the user-chosen folder.
pub const DATA_DIR: &str = r"D:\Project Agent\Qaebo\data";
const CATALOG_JSON: &str = include_str!("../models.json");
const INDEX_FILE: &str = "index.json";

/// One pinned model. `placeholder: true` means name, url and hash are not real yet (owner to supply, Q10).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ModelSpec {
    pub id: String,
    pub name: String,
    pub model: String,
    pub file_name: String,
    pub url: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub placeholder: bool,
}

pub fn catalog() -> Vec<ModelSpec> {
    serde_json::from_str(CATALOG_JSON).expect("models.json is valid")
}

pub fn models_dir() -> PathBuf {
    Path::new(DATA_DIR).join("models")
}

/// Which models are on disk, which one runs, and when repair last ran. Stored as JSON beside the models.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct Index {
    pub active: Option<String>,
    pub installed: Vec<String>,
    pub last_repair_unix: Option<u64>,
}

impl Index {
    pub fn load(dir: &Path) -> Index {
        fs::read_to_string(dir.join(INDEX_FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        // Write then rename so a crash never leaves a half-written index.
        let temp = dir.join(format!("{INDEX_FILE}.tmp"));
        fs::write(&temp, text)?;
        fs::rename(temp, dir.join(INDEX_FILE))
    }
}

#[cfg(test)]
pub(crate) fn test_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("test-tmp")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_lists_quick_balanced_best_in_order() {
        let ids: Vec<String> = catalog().into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["quick", "balanced", "best"]);
    }

    #[test]
    fn unpinned_entries_are_marked_as_placeholders() {
        for model in catalog() {
            if model.sha256 == "PLACEHOLDER" || model.url == "PLACEHOLDER" {
                assert!(
                    model.placeholder,
                    "{} must be flagged as a placeholder",
                    model.id
                );
            }
        }
    }

    #[test]
    fn models_live_under_the_project_data_folder() {
        assert!(models_dir().starts_with(r"D:\Project Agent\Qaebo\data"));
    }

    #[test]
    fn index_round_trips_and_defaults_when_missing() {
        let dir = test_dir("index-roundtrip");
        assert_eq!(Index::load(&dir), Index::default());
        let index = Index {
            active: Some("balanced".into()),
            installed: vec!["balanced".into()],
            last_repair_unix: Some(42),
        };
        index.save(&dir).unwrap();
        assert_eq!(Index::load(&dir), index);
    }
}
