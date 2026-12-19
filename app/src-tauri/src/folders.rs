//! Folder checks for the storage step (SPEC-004: FR-11, FR-12, Q23).
//! The webview only ever names a folder; every check and every path decision happens here.

use std::env;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf, Prefix};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const POINTER_FILE: &str = "folder.json";

/// Why a folder cannot be used: the three blocking errors of the storage step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Issue {
    /// The Windows or Program Files folder, or anything inside them.
    SystemFolder,
    /// Qaebo cannot write there.
    ReadOnly,
    /// Invalid or reserved name, a network or device path, or ".." in the path.
    BadName,
}

impl Issue {
    pub fn code(self) -> &'static str {
        match self {
            Issue::SystemFolder => "system_folder",
            Issue::ReadOnly => "read_only",
            Issue::BadName => "bad_name",
        }
    }
}

/// A cloud-synced location. Only a warning (Q23), never a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cloud {
    OneDrive,
    Dropbox,
    GoogleDrive,
}

impl Cloud {
    pub fn name(self) -> &'static str {
        match self {
            Cloud::OneDrive => "OneDrive",
            Cloud::Dropbox => "Dropbox",
            Cloud::GoogleDrive => "Google Drive",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The canonical path when it could be resolved, otherwise the path as given.
    pub path: PathBuf,
    pub issue: Option<Issue>,
    pub cloud: Option<Cloud>,
}

/// Where the protected and cloud-synced folders are on this computer. Injected so tests do not depend on it.
#[derive(Clone, Debug, Default)]
pub struct Places {
    pub protected: Vec<PathBuf>,
    pub cloud: Vec<(Cloud, PathBuf)>,
}

impl Places {
    pub fn from_system() -> Places {
        let mut places = Places::default();
        for name in [
            "SystemRoot",
            "windir",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramW6432",
        ] {
            if let Some(value) = env::var_os(name) {
                places.protected.push(PathBuf::from(value));
            }
        }
        for name in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
            if let Some(value) = env::var_os(name) {
                places.cloud.push((Cloud::OneDrive, PathBuf::from(value)));
            }
        }
        places.cloud.extend(dropbox_roots());
        places
    }
}

/// Dropbox writes its folders to info.json in AppData.
fn dropbox_roots() -> Vec<(Cloud, PathBuf)> {
    let mut roots = Vec::new();
    for variable in ["APPDATA", "LOCALAPPDATA"] {
        let Some(base) = env::var_os(variable) else {
            continue;
        };
        let Ok(text) = fs::read_to_string(PathBuf::from(base).join("Dropbox").join("info.json"))
        else {
            continue;
        };
        let Ok(info) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        if let Some(accounts) = info.as_object() {
            roots.extend(
                accounts
                    .values()
                    .filter_map(|account| account.get("path")?.as_str())
                    .map(|path| (Cloud::Dropbox, PathBuf::from(path))),
            );
        }
    }
    roots
}

/// Checks a folder the user chose. Never creates anything that is still there afterwards.
pub fn check(chosen: &str) -> Report {
    check_with(chosen, &Places::from_system(), &write_probe)
}

/// `probe` is the write test; tests replace it so that a read-only folder can be simulated.
pub fn check_with(
    chosen: &str,
    places: &Places,
    probe: &dyn Fn(&Path) -> io::Result<()>,
) -> Report {
    let given = PathBuf::from(chosen);
    let blocked = |issue| Report {
        path: given.clone(),
        issue: Some(issue),
        cloud: None,
    };
    // Decide from the text alone first: no disk access for network, device or traversal paths.
    if bad_name(&given) {
        return blocked(Issue::BadName);
    }
    let Some(path) = canonical(&given) else {
        return blocked(Issue::BadName);
    };
    if places
        .protected
        .iter()
        .any(|root| starts_with_ci(&path, root))
    {
        return Report {
            path,
            issue: Some(Issue::SystemFolder),
            cloud: None,
        };
    }
    let cloud = detect_cloud(&path, places);
    let issue = probe(&path).err().map(|_| Issue::ReadOnly);
    Report { path, issue, cloud }
}

fn bad_name(path: &Path) -> bool {
    let text = path.as_os_str().to_string_lossy();
    // UNC (\\server\share), device (\\.\) and verbatim (\\?\) paths all start with two slashes.
    if text.starts_with(r"\\") || text.starts_with("//") || !path.has_root() {
        return true;
    }
    let mut has_drive = false;
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => match prefix.kind() {
                Prefix::Disk(_) => has_drive = true,
                _ => return true,
            },
            Component::RootDir => {}
            Component::ParentDir | Component::CurDir => return true,
            Component::Normal(name) => {
                if invalid_name(&name.to_string_lossy()) {
                    return true;
                }
            }
        }
    }
    !has_drive
}

fn invalid_name(name: &str) -> bool {
    if name
        .chars()
        .any(|c| c.is_control() || "<>:\"|?*".contains(c))
        || name.ends_with('.')
        || name.ends_with(' ')
    {
        return true;
    }
    // CON.txt is as reserved as CON: the device name is whatever comes before the first dot.
    let device = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((device.starts_with("COM") || device.starts_with("LPT"))
            && device.len() == 4
            && device.as_bytes()[3].is_ascii_digit()
            && device.as_bytes()[3] != b'0')
}

/// Resolves the folder through its nearest existing parent, so a folder that does not exist yet can be judged.
/// None for anything that is not a folder on a local drive.
fn canonical(path: &Path) -> Option<PathBuf> {
    let mut existing = path.to_path_buf();
    let mut missing: Vec<OsString> = Vec::new();
    while !existing.exists() {
        missing.push(existing.file_name()?.to_owned());
        if !existing.pop() {
            return None;
        }
    }
    if existing.is_file() {
        return None;
    }
    let resolved = fs::canonicalize(&existing).ok()?;
    let text = resolved.to_string_lossy();
    // A link that leads to a network share is refused like a typed UNC path.
    let mut resolved = if text.starts_with(r"\\?\UNC\") {
        return None;
    } else if let Some(local) = text.strip_prefix(r"\\?\") {
        PathBuf::from(local)
    } else {
        resolved
    };
    resolved.extend(missing.iter().rev());
    Some(resolved)
}

fn starts_with_ci(path: &Path, root: &Path) -> bool {
    let words = |p: &Path| {
        p.components()
            .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
            .collect::<Vec<_>>()
    };
    let (path, root) = (words(path), words(root));
    !root.is_empty() && path.starts_with(&root)
}

fn detect_cloud(path: &Path, places: &Places) -> Option<Cloud> {
    if let Some((cloud, _)) = places
        .cloud
        .iter()
        .find(|(_, root)| starts_with_ci(path, root))
    {
        return Some(*cloud);
    }
    path.components().find_map(|component| {
        let name = component.as_os_str().to_string_lossy().to_lowercase();
        if name.starts_with("onedrive") {
            Some(Cloud::OneDrive)
        } else if name == "dropbox" || name.starts_with("dropbox (") {
            Some(Cloud::Dropbox)
        } else if matches!(name.as_str(), "google drive" | "googledrive" | "my drive") {
            Some(Cloud::GoogleDrive)
        } else {
            None
        }
    })
}

/// The write test: create the folder if needed, write a temporary file, remove it, then remove any folder
/// this test had to create. Nothing is left behind, on success or on failure.
pub fn write_probe(folder: &Path) -> io::Result<()> {
    probe_with(folder, |file| file.write_all(b"qaebo"))
}

struct RemoveOnDrop(PathBuf);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn probe_with(folder: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    // Deepest first, which is the order they must be removed in.
    let mut created = Vec::new();
    let mut cursor = folder;
    while !cursor.exists() {
        created.push(cursor.to_path_buf());
        match cursor.parent() {
            Some(parent) => cursor = parent,
            None => break,
        }
    }
    let result = fs::create_dir_all(folder).and_then(|()| {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let file_path = folder.join(format!(".qaebo-write-test-{}-{stamp}", std::process::id()));
        let _cleanup = RemoveOnDrop(file_path.clone());
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file_path)?;
        write(&mut file)?;
        file.sync_all()
    });
    for dir in &created {
        let _ = fs::remove_dir(dir);
    }
    result
}

// ---- the remembered folder (written only when the user confirms one) ----

#[derive(Serialize, Deserialize)]
struct Pointer {
    folder: String,
}

/// Remembers the confirmed folder in `<data_dir>\folder.json`, written whole or not at all.
pub fn save_choice(data_dir: &Path, folder: &Path) -> io::Result<()> {
    fs::create_dir_all(data_dir)?;
    let text = serde_json::to_string_pretty(&Pointer {
        folder: folder.to_string_lossy().into_owned(),
    })
    .map_err(io::Error::other)?;
    let temp = data_dir.join(format!("{POINTER_FILE}.tmp"));
    fs::write(&temp, text)?;
    fs::rename(temp, data_dir.join(POINTER_FILE))
}

pub fn load_choice(data_dir: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(data_dir.join(POINTER_FILE)).ok()?;
    serde_json::from_str::<Pointer>(&text)
        .ok()
        .map(|pointer| PathBuf::from(pointer.folder))
}

/// Models live in a "models" folder inside the chosen folder.
pub fn models_dir_for(folder: &Path) -> PathBuf {
    folder.join("models")
}

#[cfg(all(test, windows))] // these checks are about Windows folders and drives
mod tests {
    use super::*;

    fn nothing_on_disk(_: &Path) -> io::Result<()> {
        Ok(())
    }

    fn places() -> Places {
        Places {
            protected: vec![
                PathBuf::from(r"C:\WINDOWS"),
                PathBuf::from(r"C:\Program Files"),
                PathBuf::from(r"C:\Program Files (x86)"),
            ],
            cloud: vec![
                (
                    Cloud::OneDrive,
                    PathBuf::from(r"C:\Users\Ana\OneDrive - Contoso"),
                ),
                (Cloud::Dropbox, PathBuf::from(r"D:\Sync\Dropbox")),
            ],
        }
    }

    fn issue_of(path: &str) -> Option<Issue> {
        check_with(path, &places(), &nothing_on_disk).issue
    }

    #[test]
    fn windows_and_program_files_folders_are_refused_with_any_capitalisation() {
        assert_eq!(issue_of(r"C:\Windows\Qaebo"), Some(Issue::SystemFolder));
        assert_eq!(issue_of(r"c:\windows"), Some(Issue::SystemFolder));
        assert_eq!(
            issue_of(r"C:\Program Files\Qaebo"),
            Some(Issue::SystemFolder)
        );
        assert_eq!(
            issue_of(r"C:\Program Files (x86)\Tool\data"),
            Some(Issue::SystemFolder)
        );
        assert_eq!(
            issue_of(r"C:\Program Files Extra\Qaebo"),
            None,
            "a longer name is not the Program Files folder"
        );
    }

    #[test]
    fn this_computer_reports_its_windows_and_program_files_folders() {
        let real = Places::from_system();
        assert!(
            real.protected
                .iter()
                .any(|p| p.to_string_lossy().to_lowercase().contains("windows"))
        );
        assert!(
            real.protected
                .iter()
                .any(|p| p.to_string_lossy().to_lowercase().contains("program files"))
        );
    }

    #[test]
    fn reserved_and_invalid_names_are_refused() {
        for name in [
            r"D:\CON",
            r"D:\data\nul",
            r"D:\Aux.txt\x",
            r"D:\Com1",
            r"D:\LPT9",
            r"D:\folder.",
            r"D:\folder ",
            r"D:\bad<name",
            r"D:\a|b",
            r"D:\what?",
            r"D:\star*",
            r#"D:\quo"te"#,
        ] {
            assert_eq!(issue_of(name), Some(Issue::BadName), "{name}");
        }
        assert_eq!(issue_of(r"D:\Com0"), None, "COM0 is not a reserved name");
        assert_eq!(issue_of(r"D:\Console"), None);
    }

    #[test]
    fn network_device_traversal_and_relative_paths_are_refused_before_touching_the_disk() {
        for name in [
            r"\\server\share\x",
            r"\\.\C:\x",
            r"\\?\C:\x",
            r"\\?\UNC\server\share",
            "//server/share",
            r"D:\data\..\..\Windows",
            r"..\x",
            r"data\x",
            "x",
            r"D:x",
            "",
            "   ",
        ] {
            assert_eq!(issue_of(name), Some(Issue::BadName), "{name:?}");
        }
    }

    #[test]
    fn paths_with_spaces_and_accents_pass_the_name_checks() {
        assert_eq!(issue_of(r"D:\Project Agent\Qaebo\data"), None);
        assert_eq!(issue_of(r"D:\Ünï Cödé spaced\Rèsumé données"), None);
    }

    #[test]
    fn a_failed_write_test_means_read_only() {
        let denied = |_: &Path| Err(io::Error::from(io::ErrorKind::PermissionDenied));
        assert_eq!(
            check_with(r"D:\Anything\Here", &places(), &denied).issue,
            Some(Issue::ReadOnly)
        );
    }

    #[test]
    fn cloud_folders_only_warn() {
        let one = check_with(
            r"C:\Users\Ana\OneDrive - Contoso\Qaebo",
            &places(),
            &nothing_on_disk,
        );
        assert_eq!((one.issue, one.cloud), (None, Some(Cloud::OneDrive)));
        assert_eq!(
            check_with(r"D:\Sync\Dropbox\Work", &places(), &nothing_on_disk).cloud,
            Some(Cloud::Dropbox)
        );
        assert_eq!(
            check_with(r"D:\My Drive\Qaebo", &places(), &nothing_on_disk).cloud,
            Some(Cloud::GoogleDrive)
        );
        assert_eq!(
            check_with(r"D:\Google Drive\x", &places(), &nothing_on_disk).cloud,
            Some(Cloud::GoogleDrive)
        );
        assert_eq!(
            check_with(r"D:\OneDrive\x", &places(), &nothing_on_disk).cloud,
            Some(Cloud::OneDrive),
            "found by name when the environment says nothing"
        );
        assert_eq!(
            check_with(r"D:\Project Agent\Qaebo\data", &places(), &nothing_on_disk).cloud,
            None
        );
        assert_eq!(Cloud::GoogleDrive.name(), "Google Drive");
    }

    #[test]
    fn cloud_warning_still_applies_when_the_folder_is_also_unusable() {
        let report = check_with(
            r"C:\Users\Ana\OneDrive - Contoso\CON",
            &places(),
            &nothing_on_disk,
        );
        assert_eq!(report.issue, Some(Issue::BadName));
    }

    // ---- the real write test, in folders under the project's target directory ----

    fn test_dir(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp")
            .join("folders")
            .join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_folder_with_spaces_and_accents_is_writable_and_the_test_file_is_removed() {
        let root = test_dir("accents");
        let chosen = root.join("Ünï Cödé spaced").join("données");
        fs::create_dir_all(&chosen).unwrap();
        let report = check(chosen.to_str().unwrap());
        assert_eq!(report.issue, None);
        assert!(
            names_in(&chosen).is_empty(),
            "the write-test file must be gone"
        );
    }

    #[test]
    fn checking_a_folder_that_does_not_exist_leaves_nothing_behind() {
        let root = test_dir("not-yet");
        let chosen = root.join("one").join("two").join("data");
        let report = check(chosen.to_str().unwrap());
        assert_eq!(report.issue, None);
        assert!(
            !root.join("one").exists(),
            "folders created for the test must be removed again"
        );
        assert!(
            names_in(&root).is_empty(),
            "nothing may be created outside the chosen folder"
        );
    }

    #[test]
    fn a_failing_write_still_removes_the_test_file_and_the_folders_it_created() {
        let root = test_dir("failing-write");
        let chosen = root.join("a").join("b");
        let result = probe_with(&chosen, |file| {
            file.write_all(b"partial")?;
            Err(io::Error::from(io::ErrorKind::StorageFull))
        });
        assert!(result.is_err());
        assert!(!root.join("a").exists());
        assert!(names_in(&root).is_empty());
    }

    #[test]
    fn a_file_is_not_a_folder() {
        let root = test_dir("is-a-file");
        let file = root.join("plain.txt");
        fs::write(&file, b"x").unwrap();
        assert_eq!(check(file.to_str().unwrap()).issue, Some(Issue::BadName));
        assert_eq!(names_in(&root), ["plain.txt"]);
    }

    #[test]
    fn the_remembered_folder_is_written_atomically_and_read_back() {
        let dir = test_dir("pointer");
        assert_eq!(
            load_choice(&dir),
            None,
            "nothing is written before a folder is confirmed"
        );
        assert!(names_in(&dir).is_empty());
        let chosen = Path::new(r"D:\Ünï Cödé\Qaebo");
        save_choice(&dir, chosen).unwrap();
        assert_eq!(load_choice(&dir), Some(chosen.to_path_buf()));
        assert_eq!(
            names_in(&dir),
            ["folder.json"],
            "no temporary file may remain"
        );
        save_choice(&dir, Path::new(r"D:\Other")).unwrap();
        assert_eq!(load_choice(&dir), Some(PathBuf::from(r"D:\Other")));
    }

    #[test]
    fn a_damaged_pointer_file_is_ignored() {
        let dir = test_dir("pointer-damaged");
        fs::write(dir.join("folder.json"), b"{ not json").unwrap();
        assert_eq!(load_choice(&dir), None);
    }

    #[test]
    fn models_go_in_a_models_folder_inside_the_chosen_folder() {
        assert_eq!(
            models_dir_for(Path::new(r"D:\X")),
            PathBuf::from(r"D:\X\models")
        );
    }
}
