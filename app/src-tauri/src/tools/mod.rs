//! The fixed list of tools Qaebo opens (SPEC-013, FR-70 to FR-75). Programs, arguments and addresses are
//! decided here: nothing from the user or the model reaches them.

pub mod commands;
pub mod system;

use std::ffi::OsString;
use std::io;
use std::path::{Component, Path, PathBuf, Prefix};
use std::process::{Command, Stdio};

/// Approved by the owner (SPEC-013 plan).
const START_PAGE: &str = "https://github.com/CliffordVillanoy/Qaebo";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    VsCode,
    Notepad,
    Postman,
    Browser,
}

impl Tool {
    pub fn from_id(id: &str) -> Option<Tool> {
        match id {
            "vscode" => Some(Tool::VsCode),
            "notepad" => Some(Tool::Notepad),
            "postman" => Some(Tool::Postman),
            "browser" => Some(Tool::Browser),
            _ => None,
        }
    }

    /// The tool's number in the log, which takes numbers only.
    pub fn number(self) -> i64 {
        self as i64 + 1
    }

    /// The vendor's download page. Notepad ships with Windows and the browser needs no download.
    pub fn website(self) -> Option<&'static str> {
        match self {
            Tool::VsCode => Some("https://code.visualstudio.com/download"),
            Tool::Postman => Some("https://www.postman.com/downloads/"),
            Tool::Notepad | Tool::Browser => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Folder {
    LocalAppData,
    ProgramFiles,
    Windows,
}

/// One registry uninstall entry.
#[derive(Clone, Debug)]
pub struct Entry {
    pub key: String,
    pub name: String,
    pub location: String,
}

/// What the install check may ask the machine. Tests answer with made-up values.
pub trait Probe {
    fn folder(&self, folder: Folder) -> Option<PathBuf>;
    /// The full paths registered for a program under App Paths.
    fn app_paths(&self, exe: &str) -> Vec<String>;
    fn installed(&self) -> Vec<Entry>;
    fn is_file(&self, path: &Path) -> bool;
}

/// A program to start: a full path and an argument array, never a shell line.
#[derive(Debug)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<OsString>,
}

pub type Spawn<'a> = &'a dyn Fn(&Launch) -> io::Result<()>;

#[derive(Debug, PartialEq, Eq)]
pub enum Opened {
    Opened,
    NotInstalled,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    NoWebsite,
    LaunchFailed,
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::NoWebsite => "no_website",
            Error::LaunchFailed => "launch_failed",
        }
    }
}

/// An absolute path with a drive letter, the expected file name, and a file behind it.
fn usable(path: &Path, exe: &str, probe: &dyn Probe) -> bool {
    let on_drive = matches!(
        path.components().next(),
        Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_))
    );
    on_drive
        && path.is_absolute()
        && path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(exe))
        && probe.is_file(path)
}

/// Where the tool's program is, or `None` when it is not installed.
pub fn find(tool: Tool, probe: &dyn Probe) -> Option<PathBuf> {
    let under = |folder, parts: &[&str]| {
        probe
            .folder(folder)
            .map(|base| parts.iter().fold(base, |path, part| path.join(part)))
    };
    let registered = |exe: &str, wanted: &dyn Fn(&Entry) -> bool| {
        probe
            .installed()
            .into_iter()
            .filter(|entry| wanted(entry))
            .map(|entry| Path::new(entry.location.trim_matches('"')).join(exe))
            .collect::<Vec<_>>()
    };
    let (exe, candidates): (&str, Vec<PathBuf>) = match tool {
        Tool::VsCode => {
            let exe = "Code.exe";
            let mut paths: Vec<PathBuf> = probe
                .app_paths(exe)
                .iter()
                .map(|path| PathBuf::from(path.trim_matches('"')))
                .collect();
            paths.extend(registered(exe, &|entry| {
                matches!(
                    entry.name.as_str(),
                    "Microsoft Visual Studio Code" | "Microsoft Visual Studio Code (User)"
                )
            }));
            let folder = "Microsoft VS Code";
            paths.extend(under(Folder::LocalAppData, &["Programs", folder, exe]));
            paths.extend(under(Folder::ProgramFiles, &[folder, exe]));
            (exe, paths)
        }
        Tool::Postman => {
            let exe = "Postman.exe";
            let mut paths = registered(exe, &|entry| entry.key == "Postman");
            paths.extend(under(Folder::LocalAppData, &["Postman", exe]));
            (exe, paths)
        }
        // Windows' own programs: the registry is not asked, so it cannot redirect them.
        Tool::Notepad => {
            let exe = "notepad.exe";
            let path = under(Folder::Windows, &["System32", exe]);
            (exe, path.into_iter().collect())
        }
        Tool::Browser => {
            // Explorer hands an address to the default browser.
            let exe = "explorer.exe";
            (exe, under(Folder::Windows, &[exe]).into_iter().collect())
        }
    };
    candidates.into_iter().find(|path| usable(path, exe, probe))
}

fn start(program: PathBuf, argument: Option<OsString>, spawn: Spawn) -> Result<(), Error> {
    let launch = Launch {
        program,
        args: argument.into_iter().collect(),
    };
    spawn(&launch).map_err(|_| Error::LaunchFailed)
}

pub fn open(tool: Tool, probe: &dyn Probe, spawn: Spawn) -> Result<Opened, Error> {
    let Some(program) = find(tool, probe) else {
        // Windows always has a browser: a missing Explorer is a failure, not "not installed".
        return match tool {
            Tool::Browser => Err(Error::LaunchFailed),
            _ => Ok(Opened::NotInstalled),
        };
    };
    let address = (tool == Tool::Browser).then(|| START_PAGE.into());
    start(program, address, spawn)?;
    Ok(Opened::Opened)
}

pub fn website(tool: Tool, probe: &dyn Probe, spawn: Spawn) -> Result<(), Error> {
    let address = tool.website().ok_or(Error::NoWebsite)?;
    let browser = find(Tool::Browser, probe).ok_or(Error::LaunchFailed)?;
    start(browser, Some(address.into()), spawn)
}

/// Opens one of Qaebo's own files in Notepad. The caller resolves the file.
pub fn open_file(file: &Path, probe: &dyn Probe, spawn: Spawn) -> Result<(), Error> {
    let notepad = find(Tool::Notepad, probe).ok_or(Error::LaunchFailed)?;
    start(notepad, Some(file.into()), spawn)
}

/// Starts the program and lets it go: Qaebo neither waits for it nor closes it.
pub fn spawn(launch: &Launch) -> io::Result<()> {
    let mut command = Command::new(&launch.program);
    command
        .args(&launch.args)
        // Set, VS Code would run as a script host and open no window.
        .env_remove("ELECTRON_RUN_AS_NODE")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // A started tool must not keep Qaebo's own folder in use.
    if let Some(windows) = std::env::var_os("SystemRoot") {
        command.current_dir(windows);
    }
    command.spawn().map(drop)
}
