//! The real machine behind `Probe`: environment folders, the file system and the registry (read only).

use std::path::{Path, PathBuf};

use super::{Entry, Folder, Probe};

pub struct System;

impl Probe for System {
    fn folder(&self, folder: Folder) -> Option<PathBuf> {
        let name = match folder {
            Folder::LocalAppData => "LOCALAPPDATA",
            Folder::ProgramFiles => "ProgramFiles",
            Folder::Windows => "SystemRoot",
        };
        std::env::var_os(name).map(PathBuf::from)
    }

    fn app_paths(&self, exe: &str) -> Vec<String> {
        registry::app_paths(exe)
    }

    fn installed(&self) -> Vec<Entry> {
        registry::installed()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }
}

#[cfg(windows)]
mod registry {
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_SZ, RegCloseKey,
        RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
    };
    use windows::core::{PCWSTR, PWSTR};

    use super::Entry;

    const APP_PATHS: &str = r"Software\Microsoft\Windows\CurrentVersion\App Paths";
    const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
    const UNINSTALL_32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    /// A text value; `None` for the key's default value. Missing or over-long values read as absent.
    fn text(root: HKEY, key: &str, value: Option<&str>) -> Option<String> {
        let key = wide(key);
        let value = value.map(wide);
        let name = value
            .as_ref()
            .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr()));
        let mut buffer = [0u16; 1024];
        let mut bytes = size_of_val(&buffer) as u32;
        // SAFETY: the strings end in zero and outlive the call; `bytes` is the size of `buffer`.
        let status = unsafe {
            RegGetValueW(
                root,
                PCWSTR(key.as_ptr()),
                name,
                RRF_RT_REG_SZ,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
        };
        if status.is_err() {
            return None;
        }
        let length = buffer.iter().position(|&c| c == 0)?;
        Some(String::from_utf16_lossy(&buffer[..length]))
    }

    fn subkeys(root: HKEY, key: &str) -> Vec<String> {
        let key = wide(key);
        let mut handle = HKEY::default();
        // SAFETY: the key name ends in zero; `handle` is closed below when the open succeeds.
        let opened =
            unsafe { RegOpenKeyExW(root, PCWSTR(key.as_ptr()), None, KEY_READ, &mut handle) };
        if opened.is_err() {
            return Vec::new();
        }
        let mut names = Vec::new();
        for index in 0.. {
            let mut buffer = [0u16; 256]; // a key name is at most 255 characters
            let mut length = buffer.len() as u32;
            // SAFETY: `length` is the size of `buffer`; the other outputs are not asked for.
            let status = unsafe {
                RegEnumKeyExW(
                    handle,
                    index,
                    Some(PWSTR(buffer.as_mut_ptr())),
                    &mut length,
                    None,
                    None,
                    None,
                    None,
                )
            };
            if status.is_err() {
                break;
            }
            names.push(String::from_utf16_lossy(&buffer[..length as usize]));
        }
        // SAFETY: `handle` was opened above and is not used again.
        let _ = unsafe { RegCloseKey(handle) };
        names
    }

    pub fn app_paths(exe: &str) -> Vec<String> {
        let key = format!(r"{APP_PATHS}\{exe}");
        [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
            .into_iter()
            .filter_map(|root| text(root, &key, None))
            .collect()
    }

    pub fn installed() -> Vec<Entry> {
        let places = [
            (HKEY_CURRENT_USER, UNINSTALL),
            (HKEY_LOCAL_MACHINE, UNINSTALL),
            (HKEY_LOCAL_MACHINE, UNINSTALL_32),
        ];
        let mut entries = Vec::new();
        for (root, base) in places {
            for key in subkeys(root, base) {
                let path = format!(r"{base}\{key}");
                let Some(location) = text(root, &path, Some("InstallLocation")) else {
                    continue;
                };
                let name = text(root, &path, Some("DisplayName")).unwrap_or_default();
                entries.push(Entry {
                    key,
                    name,
                    location,
                });
            }
        }
        entries
    }
}

#[cfg(not(windows))]
mod registry {
    use super::Entry;

    pub fn app_paths(_exe: &str) -> Vec<String> {
        Vec::new()
    }

    pub fn installed() -> Vec<Entry> {
        Vec::new()
    }
}
