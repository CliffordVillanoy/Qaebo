//! File side of storage: file names, confinement to the storage folders and atomic writes (FR-85, FR-86).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::error::{Error, Result};

const MAX_SLUG: usize = 50;
const TEMP_MARK: &str = ".qaebo-tmp-";
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Names Windows reserves, with or without an extension.
fn reserved(stem: &str) -> bool {
    let up = stem.to_ascii_uppercase();
    matches!(up.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((up.starts_with("COM") || up.starts_with("LPT"))
            && up.len() == 4
            && matches!(up.as_bytes()[3], b'1'..=b'9'))
}

/// A readable, safe file-name part made from free text: letters, digits and single dashes only.
pub fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let mut out: String = out.trim_end_matches('-').chars().take(MAX_SLUG).collect();
    out = out.trim_end_matches('-').to_string();
    if out.is_empty() || reserved(&out) {
        out.insert_str(0, "item-");
    }
    out
}

/// Folder name for a category. Kept readable (spaces allowed) so a rebuilt index can show the category again.
pub fn category_dir(category: &str) -> Result<String> {
    let name = category.trim();
    let valid = !name.is_empty()
        && name.chars().count() <= 60
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '_')
        && !reserved(name);
    if valid {
        Ok(name.to_string())
    } else {
        Err(Error::BadName)
    }
}

/// File extension for an artifact category (FR-85: .md .csv .json .ts .js .py .txt). Unknown categories get .txt.
pub fn extension_for(category: &str) -> &'static str {
    match category {
        "Requirement analysis"
        | "Test plans"
        | "Test strategy"
        | "Urgent test items"
        | "Test cases"
        | "Code reviews"
        | "Bug tickets"
        | "Email drafts" => "md",
        "Test data" => "json",
        "Test scripts" => "ts",
        _ => "txt",
    }
}

/// Test data is JSON or CSV; its content says which.
pub fn extension_of(category: &str, body: &str) -> &'static str {
    match extension_for(category) {
        "json" if !body.starts_with(['[', '{']) => "csv",
        extension => extension,
    }
}

/// A test script keeps the extension of its language, from a fixed list.
pub fn extension_for_artifact(category: &str, body: &str, language: Option<&str>) -> &'static str {
    const SCRIPTS: [&str; 5] = ["ts", "js", "py", "java", "cs"];
    let chosen = language.and_then(|ext| SCRIPTS.into_iter().find(|known| *known == ext));
    match chosen {
        Some(ext) if category == "Test scripts" => ext,
        _ => extension_of(category, body),
    }
}

/// Resolves a relative path inside `base`. Rejects absolute, drive, UNC, `..`, stream (`:`), reserved and empty parts.
/// The result is checked lexically and, when it exists, through links as well.
pub fn confine(base: &Path, relative: &str) -> Result<PathBuf> {
    if relative.is_empty() || relative.contains(':') || relative.starts_with(['/', '\\']) {
        return Err(Error::BadName);
    }
    let mut path = base.to_path_buf();
    for part in relative.split(['/', '\\']) {
        let ok = !part.is_empty()
            && part != "."
            && part != ".."
            && !part.ends_with(['.', ' '])
            && !part
                .chars()
                .any(|c| c.is_control() || "<>\"|?*".contains(c))
            && !reserved(part.split('.').next().unwrap_or(""));
        if !ok {
            return Err(Error::BadName);
        }
        path.push(part);
    }
    if path.components().any(|c| matches!(c, Component::ParentDir)) || !path.starts_with(base) {
        return Err(Error::BadName);
    }
    // A folder inside the storage folder that is really a link to elsewhere must not leak writes.
    if let (Ok(real), Ok(real_base)) = (
        nearest_existing(&path).and_then(fs::canonicalize),
        fs::canonicalize(base),
    ) && !real.starts_with(&real_base)
    {
        return Err(Error::BadName);
    }
    Ok(path)
}

fn nearest_existing(path: &Path) -> io::Result<PathBuf> {
    let mut current = path;
    while !current.exists() {
        current = current
            .parent()
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    }
    Ok(current.to_path_buf())
}

/// Writes through a temporary file in the same folder, flushes it to disk, then renames it over the target.
/// A crash or an error leaves either the old file or the new one, never a partial file.
/// `write` is a parameter so tests can fail it half way (disk full) or stop it (kill).
pub fn write_atomic_with(
    target: &Path,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> Result<()> {
    let folder = target.parent().ok_or(Error::BadName)?;
    fs::create_dir_all(folder)?;
    let name = target.file_name().ok_or(Error::BadName)?.to_string_lossy();
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = folder.join(format!("{name}{TEMP_MARK}{}-{counter}", std::process::id()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        write(&mut file)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map_err(Error::from)
}

pub fn write_atomic(target: &Path, bytes: &[u8]) -> Result<()> {
    write_atomic_with(target, |file| file.write_all(bytes))
}

/// Removes temporary files an interrupted write left behind. Called when the store opens.
pub fn remove_stale_temps(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            remove_stale_temps(&path);
        } else if entry.file_name().to_string_lossy().contains(TEMP_MARK) {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn test_dir(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp")
            .join("storage-files")
            .join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn slug_makes_safe_readable_names() {
        assert_eq!(slug("Login happy path tests"), "login-happy-path-tests");
        assert_eq!(slug("  ../../Évil: name?*  "), "évil-name");
        assert_eq!(slug("CON"), "item-con");
        assert_eq!(slug("???"), "item-");
        assert!(slug(&"a".repeat(500)).len() <= MAX_SLUG);
    }

    #[test]
    fn category_dir_accepts_the_real_categories_only_in_safe_form() {
        assert_eq!(
            category_dir("Requirement analysis").unwrap(),
            "Requirement analysis"
        );
        for bad in [
            "",
            "..",
            "a/b",
            r"a\b",
            "a:b",
            "CON",
            "x*y",
            &"a".repeat(61),
        ] {
            assert!(matches!(category_dir(bad), Err(Error::BadName)), "{bad}");
        }
    }

    #[test]
    fn extensions_follow_the_category_and_default_to_txt() {
        assert_eq!(extension_for("Test cases"), "md");
        assert_eq!(extension_for("Test scripts"), "ts");
        assert_eq!(extension_for("Test data"), "json");
        assert_eq!(extension_of("Test data", "[\n  {}\n]"), "json");
        assert_eq!(extension_of("Test data", "name,email\r\n"), "csv");
        assert_eq!(extension_of("Test cases", "name,email"), "md");
        assert_eq!(extension_for("Something else"), "txt");
    }

    #[test]
    fn confine_rejects_traversal_and_bad_names() {
        let base = test_dir("confine");
        assert!(confine(&base, "Test cases/1-login.md").is_ok());
        for bad in [
            "",
            "..",
            "../x",
            "a/../../x",
            r"..\x",
            "/abs",
            r"\\server\share\x",
            "C:\\x",
            "a:b",
            "a/b.md:stream",
            "CON",
            "a/NUL.txt",
            "a/b.",
            "a/ b ",
            "a//b",
            "a/<b>",
            "a/b|c",
            "a/*",
        ] {
            assert!(
                matches!(confine(&base, bad), Err(Error::BadName)),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn atomic_write_creates_replaces_and_leaves_no_temp_file() {
        let dir = test_dir("atomic-ok");
        let file = dir.join("sub").join("a.md");
        write_atomic(&file, b"one").unwrap();
        write_atomic(&file, b"two").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"two");
        assert_eq!(fs::read_dir(dir.join("sub")).unwrap().count(), 1);
    }

    #[test]
    fn disk_full_in_the_middle_keeps_the_old_file_and_reports_disk_full() {
        let dir = test_dir("disk-full");
        let file = dir.join("a.md");
        write_atomic(&file, b"old content").unwrap();
        let result = write_atomic_with(&file, |f| {
            f.write_all(b"new par")?;
            Err(io::Error::from(io::ErrorKind::StorageFull))
        });
        assert!(matches!(result, Err(Error::DiskFull)));
        assert_eq!(fs::read(&file).unwrap(), b"old content");
        assert_eq!(
            fs::read_dir(&dir).unwrap().count(),
            1,
            "the temporary file must be removed"
        );
    }

    #[test]
    fn a_failed_first_write_leaves_no_file_at_all() {
        let dir = test_dir("first-fail");
        let file = dir.join("new.md");
        let _ = write_atomic_with(&file, |_| Err(io::Error::other("boom")));
        assert!(!file.exists());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    }

    #[test]
    fn stale_temp_files_are_removed_and_real_files_are_kept() {
        let dir = test_dir("stale");
        fs::create_dir_all(dir.join("c")).unwrap();
        fs::write(dir.join("c").join(format!("a.md{TEMP_MARK}1-1")), b"half").unwrap();
        fs::write(dir.join("c").join("a.md"), b"whole").unwrap();
        remove_stale_temps(&dir);
        assert_eq!(fs::read_dir(dir.join("c")).unwrap().count(), 1);
        assert_eq!(fs::read(dir.join("c").join("a.md")).unwrap(), b"whole");
    }
}
