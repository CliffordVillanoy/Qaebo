//! Kill in the middle of a write (SPEC-005 fault injection). The test starts itself as a child process that
//! stops half way through an atomic write; the parent kills it and checks what is on disk.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use app_lib::storage::files::{remove_stale_temps, write_atomic, write_atomic_with};

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("storage-kill")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs only inside the child (QAEBO_KILL_DIR set): writes half the new content, marks "half written", then hangs.
#[test]
fn child_writer() {
    let Ok(dir) = std::env::var("QAEBO_KILL_DIR") else {
        return;
    };
    let dir = PathBuf::from(dir);
    let _ = write_atomic_with(&dir.join("a.md"), |file| {
        file.write_all(b"NEW CONTENT, first half ")?;
        file.flush()?;
        fs::write(dir.join("half-written"), b"1")?;
        std::thread::sleep(Duration::from_secs(120));
        file.write_all(b"second half")
    });
}

fn kill_during_write(name: &str, old: Option<&[u8]>) -> PathBuf {
    let dir = scratch(name);
    if let Some(old) = old {
        write_atomic(&dir.join("a.md"), old).unwrap();
    }
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["child_writer", "--exact", "--nocapture"])
        .env("QAEBO_KILL_DIR", &dir)
        .spawn()
        .unwrap();
    let start = Instant::now();
    while !dir.join("half-written").exists() {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "child never reached the write"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    dir
}

#[test]
fn a_kill_mid_write_leaves_the_old_file_whole() {
    let dir = kill_during_write("old-kept", Some(b"OLD CONTENT"));
    assert_eq!(fs::read(dir.join("a.md")).unwrap(), b"OLD CONTENT");
    remove_stale_temps(&dir);
    let left: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains("qaebo-tmp"))
        .collect();
    assert!(left.is_empty(), "stale temp file must be cleaned: {left:?}");
}

#[test]
fn a_kill_mid_first_write_leaves_no_broken_target() {
    let dir = kill_during_write("first-write", None);
    assert!(
        !dir.join("a.md").exists(),
        "a half-written file must never appear under the real name"
    );
    remove_stale_temps(&dir);
    assert!(!fs::read_dir(&dir).unwrap().any(|e| {
        e.unwrap()
            .file_name()
            .to_string_lossy()
            .contains("qaebo-tmp")
    }));
}
