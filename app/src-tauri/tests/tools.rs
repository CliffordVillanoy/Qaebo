//! SPEC-013: the fixed tool list, the install check and launching. No test starts a real program.

use app_lib::tools::Tool;

#[test]
fn only_the_four_listed_ids_name_a_tool() {
    for (id, tool) in [
        ("vscode", Tool::VsCode),
        ("notepad", Tool::Notepad),
        ("postman", Tool::Postman),
        ("browser", Tool::Browser),
    ] {
        assert_eq!(Tool::from_id(id), Some(tool));
    }
    for bad in [
        "",
        "cmd",
        "VSCode",
        "vscode.exe",
        "vscode ",
        r"..\cmd",
        "C:\\x.exe",
    ] {
        assert_eq!(Tool::from_id(bad), None, "{bad}");
    }
}

#[test]
fn only_vs_code_and_postman_have_a_website_and_the_addresses_are_the_approved_ones() {
    assert_eq!(
        Tool::VsCode.website(),
        Some("https://code.visualstudio.com/download")
    );
    assert_eq!(
        Tool::Postman.website(),
        Some("https://www.postman.com/downloads/")
    );
    assert_eq!(Tool::Notepad.website(), None);
    assert_eq!(Tool::Browser.website(), None);
}

#[cfg(windows)] // the paths in these tests are Windows paths
mod windows_paths {
    use std::cell::RefCell;
    use std::io;
    use std::path::{Path, PathBuf};

    use app_lib::tools::system::System;
    use app_lib::tools::{
        Entry, Error, Folder, Launch, Opened, Probe, Tool, find, open, open_file, website,
    };

    #[derive(Default)]
    struct Machine {
        app_paths: Vec<(&'static str, &'static str)>,
        installed: Vec<Entry>,
        files: Vec<&'static str>,
    }

    impl Probe for Machine {
        fn folder(&self, folder: Folder) -> Option<PathBuf> {
            Some(PathBuf::from(match folder {
                Folder::LocalAppData => r"C:\Users\t\AppData\Local",
                Folder::ProgramFiles => r"C:\Program Files",
                Folder::Windows => r"C:\Windows",
            }))
        }
        fn app_paths(&self, exe: &str) -> Vec<String> {
            self.app_paths
                .iter()
                .filter(|(name, _)| *name == exe)
                .map(|(_, path)| path.to_string())
                .collect()
        }
        fn installed(&self) -> Vec<Entry> {
            self.installed.clone()
        }
        fn is_file(&self, path: &Path) -> bool {
            self.files.iter().any(|file| Path::new(file) == path)
        }
    }

    const REGISTERED: &str = r"D:\Microsoft VS Code\Code.exe";
    const USER_COPY: &str = r"C:\Users\t\AppData\Local\Programs\Microsoft VS Code\Code.exe";
    const SYSTEM_COPY: &str = r"C:\Program Files\Microsoft VS Code\Code.exe";
    const POSTMAN: &str = r"C:\Users\t\AppData\Local\Postman\Postman.exe";
    const NOTEPAD: &str = r"C:\Windows\System32\notepad.exe";
    const EXPLORER: &str = r"C:\Windows\explorer.exe";

    fn entry(key: &str, name: &str, location: &str) -> Entry {
        Entry {
            key: key.into(),
            name: name.into(),
            location: location.into(),
        }
    }

    #[test]
    fn vs_code_is_found_by_app_paths_then_the_uninstall_entry_then_the_usual_folders() {
        let all = Machine {
            app_paths: vec![("Code.exe", "\"D:\\Microsoft VS Code\\Code.exe\"")],
            installed: vec![entry(
                "x_is1",
                "Microsoft Visual Studio Code (User)",
                r"E:\Code\",
            )],
            files: vec![REGISTERED, r"E:\Code\Code.exe", USER_COPY, SYSTEM_COPY],
        };
        assert_eq!(find(Tool::VsCode, &all), Some(PathBuf::from(REGISTERED)));
        let entry_only = Machine {
            app_paths: vec![],
            ..all
        };
        assert_eq!(
            find(Tool::VsCode, &entry_only),
            Some(PathBuf::from(r"E:\Code\Code.exe"))
        );
        let folders = Machine {
            files: vec![USER_COPY, SYSTEM_COPY],
            ..Machine::default()
        };
        assert_eq!(find(Tool::VsCode, &folders), Some(PathBuf::from(USER_COPY)));
        let system = Machine {
            files: vec![SYSTEM_COPY],
            ..Machine::default()
        };
        assert_eq!(
            find(Tool::VsCode, &system),
            Some(PathBuf::from(SYSTEM_COPY))
        );
    }

    #[test]
    fn another_product_entry_is_not_vs_code() {
        let insiders = Machine {
            installed: vec![entry(
                "x",
                "Microsoft Visual Studio Code Insiders",
                r"E:\Code\",
            )],
            files: vec![r"E:\Code\Code.exe"],
            ..Machine::default()
        };
        assert_eq!(find(Tool::VsCode, &insiders), None);
    }

    #[test]
    fn a_registry_path_must_be_local_absolute_named_right_and_exist() {
        for bad in [
            r"\\server\share\Code.exe",
            r"Code.exe",
            r"D:Code.exe",
            r"D:\evil\cmd.exe",
            r"D:\gone\Code.exe",
        ] {
            let machine = Machine {
                app_paths: vec![("Code.exe", bad)],
                files: vec![
                    r"\\server\share\Code.exe",
                    r"Code.exe",
                    r"D:Code.exe",
                    r"D:\evil\cmd.exe",
                ],
                ..Machine::default()
            };
            assert_eq!(find(Tool::VsCode, &machine), None, "{bad}");
        }
    }

    #[test]
    fn postman_is_found_by_its_uninstall_entry_or_its_folder_and_notepad_only_in_system32() {
        let registered = Machine {
            installed: vec![entry("Postman", "Postman x86_64 11.0", r"D:\Postman")],
            files: vec![r"D:\Postman\Postman.exe"],
            ..Machine::default()
        };
        assert_eq!(
            find(Tool::Postman, &registered),
            Some(PathBuf::from(r"D:\Postman\Postman.exe"))
        );
        let folder = Machine {
            files: vec![POSTMAN],
            ..Machine::default()
        };
        assert_eq!(find(Tool::Postman, &folder), Some(PathBuf::from(POSTMAN)));
        let hijack = Machine {
            app_paths: vec![("notepad.exe", r"D:\evil\notepad.exe")],
            files: vec![r"D:\evil\notepad.exe", NOTEPAD],
            ..Machine::default()
        };
        assert_eq!(find(Tool::Notepad, &hijack), Some(PathBuf::from(NOTEPAD)));
    }

    /// Reads the real registry and folders; starts nothing.
    #[test]
    fn the_real_machine_answers_the_install_check() {
        assert!(find(Tool::Notepad, &System).is_some());
        assert!(find(Tool::Browser, &System).is_some());
        assert!(!System.installed().is_empty());
    }

    /// Runs `action` with a spawner that only records.
    fn recorded<T>(
        action: impl FnOnce(&dyn Fn(&Launch) -> io::Result<()>) -> T,
    ) -> (T, Vec<(PathBuf, Vec<String>)>) {
        let started = RefCell::new(Vec::new());
        let result = action(&|launch: &Launch| {
            let args = launch
                .args
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            started.borrow_mut().push((launch.program.clone(), args));
            Ok(())
        });
        (result, started.into_inner())
    }

    fn start(program: &str, args: &[&str]) -> (PathBuf, Vec<String>) {
        (
            PathBuf::from(program),
            args.iter().map(|a| a.to_string()).collect(),
        )
    }

    #[test]
    fn opening_starts_the_found_program_with_fixed_arguments() {
        let machine = Machine {
            files: vec![USER_COPY, NOTEPAD, EXPLORER],
            ..Machine::default()
        };
        let (result, started) = recorded(|spawn| open(Tool::VsCode, &machine, spawn));
        assert_eq!(result, Ok(Opened::Opened));
        assert_eq!(started, [start(USER_COPY, &[])]);
        let (_, started) = recorded(|spawn| open(Tool::Browser, &machine, spawn));
        assert_eq!(
            started,
            [start(
                EXPLORER,
                &["https://github.com/CliffordVillanoy/Qaebo"]
            )]
        );
        let (result, started) = recorded(|spawn| open(Tool::Postman, &machine, spawn));
        assert_eq!(result, Ok(Opened::NotInstalled));
        assert!(started.is_empty());
    }

    #[test]
    fn a_website_and_a_file_are_the_only_argument() {
        let machine = Machine {
            files: vec![NOTEPAD, EXPLORER],
            ..Machine::default()
        };
        let (result, started) = recorded(|spawn| website(Tool::Postman, &machine, spawn));
        assert_eq!(result, Ok(()));
        assert_eq!(
            started,
            [start(EXPLORER, &["https://www.postman.com/downloads/"])]
        );
        let (result, started) = recorded(|spawn| website(Tool::Notepad, &machine, spawn));
        assert_eq!(result, Err(Error::NoWebsite));
        assert!(started.is_empty());
        let note = Path::new(r"D:\data\notes\1-a note.md");
        let (result, started) = recorded(|spawn| open_file(note, &machine, spawn));
        assert_eq!(result, Ok(()));
        assert_eq!(started, [start(NOTEPAD, &[r"D:\data\notes\1-a note.md"])]);
    }

    #[test]
    fn a_program_that_does_not_start_is_reported() {
        let machine = Machine {
            files: vec![USER_COPY],
            ..Machine::default()
        };
        let fail = |_: &Launch| Err(io::Error::other("no"));
        assert_eq!(
            open(Tool::VsCode, &machine, &fail),
            Err(Error::LaunchFailed)
        );
        assert_eq!(
            website(Tool::VsCode, &machine, &fail),
            Err(Error::LaunchFailed)
        );
        assert_eq!(
            open_file(Path::new(r"D:\a.md"), &machine, &fail),
            Err(Error::LaunchFailed)
        );
    }
}
