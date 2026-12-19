//! Model manager tests against the stub llama-server (no real model, no network).

use std::fs;
use std::path::PathBuf;

use app_lib::manager::{
    DeleteError, ImportOutcome, ModelManager, Problem, REPAIR_CONFIRM_BYTES, SwitchError,
};
use app_lib::models::ModelSpec;
use sha2::{Digest, Sha256};

fn hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn spec(id: &str, content: &[u8]) -> ModelSpec {
    ModelSpec {
        id: id.into(),
        name: id.into(),
        model: id.into(),
        file_name: format!("{id}.gguf"),
        url: "unused".into(),
        size_bytes: content.len() as u64,
        sha256: hex(content),
        placeholder: false,
    }
}

struct Fixture {
    manager: ModelManager,
    dir: PathBuf,
}

/// A manager whose catalogue holds models "a" and "b", with a fresh folder per test.
fn fixture(name: &str) -> Fixture {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("manager")
        .join(name);
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("models");
    fs::create_dir_all(&dir).unwrap();
    let catalog = vec![spec("a", b"GOOD model a"), spec("b", b"GOOD model b")];
    let manager = ModelManager::new(
        dir.clone(),
        PathBuf::from(env!("CARGO_BIN_EXE_llama_stub")),
        catalog,
    );
    Fixture { manager, dir }
}

fn install(fixture: &Fixture, id: &str, content: &[u8]) {
    fs::write(fixture.manager.model_path(id), content).unwrap();
    let mut index = fixture.manager.index();
    index.installed.push(id.into());
    index.save(&fixture.dir).unwrap();
}

fn write_source(fixture: &Fixture, name: &str, content: &[u8]) -> PathBuf {
    let path = fixture.dir.parent().unwrap().join(name);
    fs::write(&path, content).unwrap();
    path
}

#[test]
fn importing_a_known_file_installs_it() {
    let f = fixture("import-known");
    let source = write_source(&f, "mine.gguf", b"GOOD model a");
    assert_eq!(
        f.manager.import(&source).unwrap(),
        ImportOutcome::Known("a".into())
    );
    assert!(f.manager.model_path("a").exists());
    assert_eq!(f.manager.index().installed, ["a"]);
}

#[test]
fn an_unknown_file_is_not_installed_until_it_passes_the_self_test() {
    let f = fixture("import-unknown-ok");
    let source = write_source(&f, "other.gguf", b"GOOD some other model");
    let ImportOutcome::Unknown { sha256 } = f.manager.import(&source).unwrap() else {
        panic!("should be unknown")
    };
    assert!(
        f.manager.index().installed.is_empty(),
        "nothing is installed before the self-test"
    );
    let id = f.manager.accept_unknown(&sha256).unwrap();
    assert!(id.starts_with("custom-"));
    assert_eq!(f.manager.index().installed, [id]);
}

#[test]
fn an_unknown_file_that_fails_the_self_test_is_refused_and_removed() {
    let f = fixture("import-unknown-bad");
    let source = write_source(&f, "bad.gguf", b"NOSELFTEST broken model");
    let ImportOutcome::Unknown { sha256 } = f.manager.import(&source).unwrap() else {
        panic!("should be unknown")
    };
    assert_eq!(
        f.manager.accept_unknown(&sha256),
        Err(SwitchError::SelfTestFailed)
    );
    assert!(f.manager.index().installed.is_empty());
    f.manager.discard_unknown();
    assert!(!f.dir.join("import.pending").exists());
}

#[test]
fn cancelling_an_import_leaves_nothing_behind() {
    let f = fixture("import-cancel");
    let source = write_source(&f, "big.gguf", b"GOOD model a");
    f.manager.cancel();
    assert_eq!(f.manager.import(&source).unwrap(), ImportOutcome::Cancelled);
    assert!(!f.dir.join("import.pending").exists());
    assert!(f.manager.index().installed.is_empty());
    f.manager.reset_cancel();
    assert_eq!(
        f.manager.import(&source).unwrap(),
        ImportOutcome::Known("a".into())
    );
}

#[test]
fn switching_starts_the_new_model_then_stops_the_old_one() {
    let f = fixture("switch-ok");
    install(&f, "a", b"GOOD model a");
    install(&f, "b", b"GOOD model b");
    f.manager.switch("a").unwrap();
    assert_eq!(f.manager.active_id().as_deref(), Some("a"));
    f.manager.switch("b").unwrap();
    assert_eq!(f.manager.active_id().as_deref(), Some("b"));
    assert!(f.manager.active_is_healthy());
    assert_eq!(f.manager.index().active.as_deref(), Some("b"));
    assert!(
        f.manager.model_path("a").exists(),
        "switching never deletes a model"
    );
}

#[test]
fn a_failed_self_test_keeps_the_old_model_running() {
    let f = fixture("switch-selftest-fails");
    install(&f, "a", b"GOOD model a");
    install(&f, "b", b"NOSELFTEST model b");
    f.manager.switch("a").unwrap();
    assert_eq!(f.manager.switch("b"), Err(SwitchError::SelfTestFailed));
    assert_eq!(f.manager.active_id().as_deref(), Some("a"));
    assert!(
        f.manager.active_is_healthy(),
        "the old server must still answer"
    );
    assert_eq!(f.manager.index().active.as_deref(), Some("a"));
}

#[test]
fn a_model_that_cannot_load_keeps_the_old_model_running() {
    let f = fixture("switch-start-fails");
    install(&f, "a", b"GOOD model a");
    install(&f, "b", b"CORRUPT model b");
    f.manager.switch("a").unwrap();
    assert_eq!(f.manager.switch("b"), Err(SwitchError::StartFailed));
    assert_eq!(f.manager.active_id().as_deref(), Some("a"));
    assert!(f.manager.active_is_healthy());
}

#[test]
fn switching_to_a_model_that_is_not_installed_is_refused() {
    let f = fixture("switch-missing");
    assert_eq!(f.manager.switch("a"), Err(SwitchError::NotInstalled));
}

#[test]
fn repair_check_finds_missing_and_damaged_models_without_falling_back() {
    let f = fixture("repair-check");
    install(&f, "a", b"GOOD model a");
    install(&f, "b", b"GOOD model b");
    fs::remove_file(f.manager.model_path("a")).unwrap();
    fs::write(f.manager.model_path("b"), b"GOOD model b but changed").unwrap();
    let problems = f.manager.check_installed();
    assert_eq!(
        problems,
        [Problem::Missing("a".into()), Problem::Damaged("b".into())]
    );
    assert_eq!(
        f.manager.active_id(),
        None,
        "repair must not start another model by itself"
    );
}

#[test]
fn repair_asks_for_confirmation_above_100_mb() {
    assert!(!ModelManager::repair_needs_confirmation(
        REPAIR_CONFIRM_BYTES
    ));
    assert!(ModelManager::repair_needs_confirmation(
        REPAIR_CONFIRM_BYTES + 1
    ));
}

#[test]
fn repair_time_is_remembered() {
    let f = fixture("repair-time");
    assert_eq!(f.manager.index().last_repair_unix, None);
    f.manager.record_repair().unwrap();
    assert!(
        f.manager
            .index()
            .last_repair_unix
            .is_some_and(|t| t > 1_700_000_000)
    );
}

#[test]
fn delete_refuses_the_model_in_use_and_the_only_model() {
    let f = fixture("delete-rules");
    install(&f, "a", b"GOOD model a");
    assert_eq!(f.manager.delete("a"), Err(DeleteError::OnlyModel));
    install(&f, "b", b"GOOD model b");
    f.manager.switch("a").unwrap();
    assert_eq!(f.manager.delete("a"), Err(DeleteError::InUse));
    assert_eq!(f.manager.delete("b"), Ok(()));
    assert!(!f.manager.model_path("b").exists());
    assert_eq!(f.manager.index().installed, ["a"]);
    assert_eq!(f.manager.delete("zzz"), Err(DeleteError::NotInstalled));
}
