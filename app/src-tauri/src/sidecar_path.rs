//! Where llama-server.exe is found (SPEC-007). In an install it sits in the `llama` folder beside app.exe.
//! Only debug builds (development) may look elsewhere: the `QAEBO_LLAMA_SERVER` override and `tools\llama\bin`.
//! A release build never reads outside its install folder.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub const SERVER_FILE: &str = "llama-server.exe";
const BUNDLE_DIR: &str = "llama";

pub fn bundled(exe_dir: &Path) -> PathBuf {
    exe_dir.join(BUNDLE_DIR).join(SERVER_FILE)
}

/// Development layout: `tools\llama\bin` in the nearest parent folder that has it (the repository root).
fn dev_copy(exe_dir: &Path, exists: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    exe_dir
        .ancestors()
        .map(|dir| {
            dir.join("tools")
                .join("llama")
                .join("bin")
                .join(SERVER_FILE)
        })
        .find(|path| exists(path))
}

/// The path to start. When nothing exists the install path is returned, so starting it fails with a clear
/// error (the existing "stopped answering" card) instead of pointing at an unrelated place.
pub fn resolve(
    exe_dir: &Path,
    env_override: Option<OsString>,
    debug_build: bool,
    exists: &dyn Fn(&Path) -> bool,
) -> PathBuf {
    if debug_build && let Some(path) = env_override {
        return PathBuf::from(path);
    }
    let installed = bundled(exe_dir);
    if exists(&installed) {
        return installed;
    }
    if debug_build && let Some(path) = dev_copy(exe_dir, exists) {
        return path;
    }
    installed
}

#[cfg(all(test, windows))] // the paths in these tests are Windows paths
mod tests {
    use super::*;

    fn only(paths: &'static [&'static str]) -> impl Fn(&Path) -> bool {
        move |path| paths.iter().any(|p| Path::new(p) == path)
    }

    const EXE: &str = r"C:\Program Files\Qaebo";
    const INSTALLED: &str = r"C:\Program Files\Qaebo\llama\llama-server.exe";
    const DEV_EXE: &str = r"D:\repo\app\src-tauri\target\debug";
    const DEV_COPY: &str = r"D:\repo\tools\llama\bin\llama-server.exe";

    #[test]
    fn an_install_uses_the_llama_folder_beside_the_app() {
        let found = resolve(Path::new(EXE), None, false, &only(&[INSTALLED]));
        assert_eq!(found, PathBuf::from(INSTALLED));
    }

    #[test]
    fn a_release_build_ignores_the_override_and_the_tools_folder() {
        let exists = only(&[DEV_COPY]);
        let env = Some(OsString::from(r"D:\elsewhere\llama-server.exe"));
        let found = resolve(Path::new(DEV_EXE), env, false, &exists);
        assert_eq!(found, bundled(Path::new(DEV_EXE)));
    }

    #[test]
    fn a_debug_build_falls_back_to_the_tools_folder() {
        let found = resolve(Path::new(DEV_EXE), None, true, &only(&[DEV_COPY]));
        assert_eq!(found, PathBuf::from(DEV_COPY));
    }

    #[test]
    fn a_debug_build_prefers_the_bundle_then_the_override() {
        let both = only(&[
            r"D:\repo\app\src-tauri\target\debug\llama\llama-server.exe",
            DEV_COPY,
        ]);
        assert_eq!(
            resolve(Path::new(DEV_EXE), None, true, &both),
            bundled(Path::new(DEV_EXE))
        );
        let env = Some(OsString::from(r"D:\x\llama-server.exe"));
        assert_eq!(
            resolve(Path::new(DEV_EXE), env, true, &both),
            PathBuf::from(r"D:\x\llama-server.exe")
        );
    }

    #[test]
    fn nothing_found_gives_the_install_path_so_start_fails_clearly() {
        let found = resolve(Path::new(EXE), None, true, &only(&[]));
        assert_eq!(found, PathBuf::from(INSTALLED));
    }
}
