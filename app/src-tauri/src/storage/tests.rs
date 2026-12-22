use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::error::Error;
use super::*;

fn dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("test-tmp")
        .join("storage")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn artifact(id: i64, title: &str, cat: &str, body: &str) -> Artifact {
    Artifact {
        ext: None,
        id,
        title: title.into(),
        cat: cat.into(),
        mode: "Test".into(),
        model: "Bundled model".into(),
        when: "Today 10:12".into(),
        order: id * 1000,
        prompt: "Draft tests".into(),
        body: body.into(),
        state: "active".into(),
    }
}

fn names(folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    all.sort();
    all
}

#[test]
fn opening_creates_the_layout_and_nothing_else() {
    let root = dir("layout").join("data");
    Store::open(&root).unwrap();
    assert_eq!(names(&root), ["artifacts", "db", "logs", "notes"]);
    assert!(root.join("db").join("qaebo.sqlite").exists());
}

#[test]
fn an_artifact_is_a_file_plus_an_index_row_and_reads_back() {
    let root = dir("artifact");
    let store = Store::open(&root).unwrap();
    store
        .artifact_save(&artifact(
            1,
            "Login happy path tests",
            "Test cases",
            "1. Valid sign in.\n2. Wrong password.",
        ))
        .unwrap();
    assert_eq!(
        fs::read_to_string(root.join("artifacts/Test cases/1-login-happy-path-tests.md")).unwrap(),
        "1. Valid sign in.\n2. Wrong password."
    );
    let list = store.artifact_list().unwrap();
    assert_eq!(
        list,
        vec![artifact(
            1,
            "Login happy path tests",
            "Test cases",
            "1. Valid sign in.\n2. Wrong password."
        )]
    );
}

#[test]
fn editing_keeps_one_file_and_changes_its_content() {
    let root = dir("edit");
    let store = Store::open(&root).unwrap();
    store
        .artifact_save(&artifact(1, "Plan", "Test plans", "v1"))
        .unwrap();
    store
        .artifact_save(&artifact(1, "A new title", "Test plans", "v2"))
        .unwrap();
    assert_eq!(names(&root.join("artifacts/Test plans")), ["1-plan.md"]);
    assert_eq!(store.artifact_list().unwrap()[0].body, "v2");
    assert_eq!(store.artifact_list().unwrap()[0].title, "A new title");
}

#[test]
fn changing_the_category_moves_the_file() {
    let root = dir("move");
    let store = Store::open(&root).unwrap();
    store
        .artifact_save(&artifact(1, "Data", "Test cases", "x"))
        .unwrap();
    store
        .artifact_save(&artifact(1, "Data", "Test data", "x"))
        .unwrap();
    assert!(!root.join("artifacts/Test cases/1-data.md").exists());
    assert!(root.join("artifacts/Test data/1-data.csv").exists());
}

#[test]
fn archive_trash_and_restore_change_state_and_keep_the_file() {
    let root = dir("states");
    let store = Store::open(&root).unwrap();
    let mut a = artifact(1, "Plan", "Test plans", "body");
    store.artifact_save(&a).unwrap();
    for state in ["archived", "trash", "active"] {
        a.state = state.into();
        store.artifact_save(&a).unwrap();
        assert_eq!(store.artifact_list().unwrap()[0].state, state);
        assert!(root.join("artifacts/Test plans/1-plan.md").exists());
    }
}

#[test]
fn delete_forever_needs_the_confirmation_flag_and_then_removes_row_and_file() {
    let root = dir("forever");
    let store = Store::open(&root).unwrap();
    store
        .artifact_save(&artifact(1, "Plan", "Test plans", "body"))
        .unwrap();
    assert!(matches!(
        store.artifact_delete(1, false),
        Err(Error::ConfirmRequired)
    ));
    assert_eq!(store.artifact_list().unwrap().len(), 1);
    store.artifact_delete(1, true).unwrap();
    assert!(store.artifact_list().unwrap().is_empty());
    assert!(names(&root.join("artifacts/Test plans")).is_empty());
    assert!(matches!(
        store.artifact_delete(1, true),
        Err(Error::NotFound)
    ));
}

#[test]
fn bad_categories_and_states_are_rejected_before_anything_is_written() {
    let root = dir("bad-input");
    let store = Store::open(&root).unwrap();
    for cat in ["../escape", "a/b", r"..\x", "C:", "CON", ""] {
        assert!(
            matches!(
                store.artifact_save(&artifact(1, "x", cat, "b")),
                Err(Error::BadName)
            ),
            "{cat:?}"
        );
    }
    let mut a = artifact(2, "x", "Test cases", "b");
    a.state = "deleted".into();
    assert!(matches!(store.artifact_save(&a), Err(Error::BadName)));
    assert!(store.artifact_list().unwrap().is_empty());
    assert_eq!(names(&root).len(), 4, "nothing created outside the layout");
}

#[test]
fn a_hostile_title_becomes_a_safe_file_name_inside_the_category_folder() {
    let root = dir("hostile-title");
    let store = Store::open(&root).unwrap();
    store
        .artifact_save(&artifact(
            7,
            r"..\..\Windows\evil:stream*?.md",
            "Test cases",
            "b",
        ))
        .unwrap();
    let found = names(&root.join("artifacts/Test cases"));
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("7-") && !found[0].contains(['\\', '/', ':', '*', '?']),
        "{found:?}"
    );
    assert_eq!(names(&root.join("artifacts")), ["Test cases"]);
}

#[test]
fn a_disk_full_save_keeps_the_old_content_and_the_old_row() {
    let root = dir("disk-full");
    let mut store = Store::open(&root).unwrap();
    store
        .artifact_save(&artifact(1, "Plan", "Test plans", "old body"))
        .unwrap();
    store.write = |_, _| Err(io::Error::from(io::ErrorKind::StorageFull).into());
    assert!(matches!(
        store.artifact_save(&artifact(1, "Plan", "Test plans", "new body")),
        Err(Error::DiskFull)
    ));
    store.write = files::write_atomic;
    let list = store.artifact_list().unwrap();
    assert_eq!(list[0].body, "old body");
    assert_eq!(list[0].title, "Plan");
}

#[test]
fn notes_are_markdown_files_and_trash_restore_and_purge_work() {
    let root = dir("notes");
    let store = Store::open(&root).unwrap();
    let mut note = Note {
        id: 1,
        title: "Retest plan for login".into(),
        body: "Lockout after 5 tries.".into(),
        at: 1000,
        gone: false,
    };
    store.note_save(&note).unwrap();
    assert_eq!(
        fs::read_to_string(root.join("notes/1-retest-plan-for-login.md")).unwrap(),
        "Lockout after 5 tries."
    );
    note.gone = true;
    store.note_save(&note).unwrap();
    assert!(store.note_list().unwrap()[0].gone);
    note.gone = false;
    note.body = "Edited".into();
    store.note_save(&note).unwrap();
    assert_eq!(store.note_list().unwrap(), vec![note.clone()]);
    assert!(matches!(
        store.note_delete(1, false),
        Err(Error::ConfirmRequired)
    ));
    store.note_delete(1, true).unwrap();
    assert!(store.note_list().unwrap().is_empty());
    assert!(names(&root.join("notes")).is_empty());
}

#[test]
fn tasks_save_change_state_and_delete() {
    let store = Store::open(&dir("tasks")).unwrap();
    let mut task = Task {
        id: 1,
        t: "Retest login".into(),
        due: Some("2026-12-21".into()),
        state: "open".into(),
        at: String::new(),
    };
    store.task_save(&task).unwrap();
    task.state = "archived".into();
    task.at = "2026-12-19".into();
    store.task_save(&task).unwrap();
    assert_eq!(store.task_list().unwrap(), vec![task.clone()]);
    task.state = "bogus".into();
    assert!(matches!(store.task_save(&task), Err(Error::BadName)));
    assert!(matches!(
        store.task_delete(1, false),
        Err(Error::ConfirmRequired)
    ));
    store.task_delete(1, true).unwrap();
    assert!(store.task_list().unwrap().is_empty());
}

#[test]
fn empty_trash_removes_only_trashed_items_and_asks_first() {
    let root = dir("empty-trash");
    let store = Store::open(&root).unwrap();
    let mut gone = artifact(1, "Gone", "Test cases", "x");
    gone.state = "trash".into();
    store.artifact_save(&gone).unwrap();
    store
        .artifact_save(&artifact(2, "Kept", "Test cases", "y"))
        .unwrap();
    store
        .note_save(&Note {
            id: 1,
            title: "Gone note".into(),
            body: "n".into(),
            at: 1,
            gone: true,
        })
        .unwrap();
    store
        .note_save(&Note {
            id: 2,
            title: "Kept note".into(),
            body: "n".into(),
            at: 2,
            gone: false,
        })
        .unwrap();
    store
        .task_save(&Task {
            id: 1,
            t: "gone".into(),
            due: None,
            state: "trash".into(),
            at: String::new(),
        })
        .unwrap();
    store
        .task_save(&Task {
            id: 2,
            t: "kept".into(),
            due: None,
            state: "open".into(),
            at: String::new(),
        })
        .unwrap();
    assert!(matches!(
        store.trash_empty(false),
        Err(Error::ConfirmRequired)
    ));
    assert_eq!(store.artifact_list().unwrap().len(), 2);
    assert_eq!(store.trash_empty(true).unwrap(), 3);
    assert_eq!(store.artifact_list().unwrap()[0].title, "Kept");
    assert_eq!(store.note_list().unwrap().len(), 1);
    assert_eq!(store.task_list().unwrap().len(), 1);
    assert_eq!(names(&root.join("artifacts/Test cases")), ["2-kept.md"]);
}

#[test]
fn chats_and_messages_survive_a_restart_in_order() {
    let root = dir("chats");
    let msgs = vec![
        serde_json::json!({"who": "me", "text": "Draft login tests"}),
        serde_json::json!({"who": "q", "text": "Here you go", "buttons": ["Save"]}),
    ];
    let id = {
        let store = Store::open(&root).unwrap();
        store
            .chat_save(&Chat {
                id: None,
                title: "Login tests".into(),
                when: "Just now".into(),
                updated: 0,
                msgs: msgs.clone(),
            })
            .unwrap()
    };
    let store = Store::open(&root).unwrap();
    let list = store.chat_list().unwrap();
    assert_eq!(
        (
            list.len(),
            list[0].id,
            list[0].title.as_str(),
            list[0].msgs.clone()
        ),
        (1, Some(id), "Login tests", msgs.clone())
    );
    assert!(list[0].updated > 0, "the core stamps the save time");
    let mut longer = msgs;
    longer.push(serde_json::json!({"who": "me", "text": "More"}));
    assert_eq!(
        store
            .chat_save(&Chat {
                id: Some(id),
                title: "Login tests".into(),
                when: "Today".into(),
                updated: 0,
                msgs: longer.clone()
            })
            .unwrap(),
        id
    );
    assert_eq!(store.chat_list().unwrap()[0].msgs, longer);
    store.chat_remove(id).unwrap();
    assert!(store.chat_list().unwrap().is_empty());
}

#[test]
fn settings_round_trip_and_reject_odd_keys() {
    let store = Store::open(&dir("settings")).unwrap();
    store.setting_set("theme", "dark").unwrap();
    store.setting_set("theme", "light").unwrap();
    assert_eq!(store.setting_all().unwrap()["theme"], "light");
    for key in ["", "a b", "../x", &"k".repeat(65)] {
        assert!(
            matches!(store.setting_set(key, "v"), Err(Error::BadName)),
            "{key:?}"
        );
    }
}

#[test]
fn everything_survives_closing_and_reopening() {
    let root = dir("reopen");
    {
        let store = Store::open(&root).unwrap();
        store
            .artifact_save(&artifact(1, "Plan", "Test plans", "body"))
            .unwrap();
        store
            .task_save(&Task {
                id: 1,
                t: "t".into(),
                due: None,
                state: "open".into(),
                at: String::new(),
            })
            .unwrap();
        store.setting_set("theme", "dark").unwrap();
    }
    let store = Store::open(&root).unwrap();
    assert_eq!(store.artifact_list().unwrap().len(), 1);
    assert_eq!(store.task_list().unwrap().len(), 1);
    assert_eq!(store.setting_all().unwrap().len(), 1);
}

#[test]
fn an_unreadable_database_gives_needs_repair_and_is_left_untouched() {
    let root = dir("corrupt");
    Store::open(&root).unwrap();
    let db = root.join("db").join("qaebo.sqlite");
    let garbage = b"this is not a database, it is long enough to look like one. ".repeat(100);
    fs::write(&db, &garbage).unwrap();
    for sidecar in ["-wal", "-shm"] {
        let _ = fs::remove_file(root.join("db").join(format!("qaebo.sqlite{sidecar}")));
    }
    assert!(matches!(Store::open(&root), Err(Error::NeedsRepair)));
    assert_eq!(
        fs::read(&db).unwrap(),
        garbage,
        "the damaged file must not be changed or replaced"
    );
}

#[test]
fn a_database_from_a_newer_app_gives_needs_repair_and_is_not_downgraded() {
    let root = dir("newer");
    Store::open(&root).unwrap();
    {
        let conn = Connection::open(root.join("db").join("qaebo.sqlite")).unwrap();
        conn.pragma_update(None, "user_version", migrations::LATEST + 5)
            .unwrap();
    }
    assert!(matches!(Store::open(&root), Err(Error::NeedsRepair)));
    let conn = Connection::open(root.join("db").join("qaebo.sqlite")).unwrap();
    assert_eq!(migrations::version(&conn).unwrap(), migrations::LATEST + 5);
}

#[test]
fn repair_keeps_the_damaged_copy_and_rebuilds_artifacts_and_notes_from_files() {
    let root = dir("repair");
    {
        let store = Store::open(&root).unwrap();
        store
            .artifact_save(&artifact(
                3,
                "Checkout error cases",
                "Test cases",
                "1. Declined card.",
            ))
            .unwrap();
        store
            .note_save(&Note {
                id: 2,
                title: "Staging data".into(),
                body: "Refresh on Thursdays".into(),
                at: 5,
                gone: false,
            })
            .unwrap();
        store
            .task_save(&Task {
                id: 1,
                t: "lost".into(),
                due: None,
                state: "open".into(),
                at: String::new(),
            })
            .unwrap();
    }
    let garbage = b"broken broken broken broken broken broken broken broken ".repeat(200);
    fs::write(root.join("db").join("qaebo.sqlite"), &garbage).unwrap();
    for sidecar in ["-wal", "-shm"] {
        let _ = fs::remove_file(root.join("db").join(format!("qaebo.sqlite{sidecar}")));
    }
    assert!(matches!(Store::open(&root), Err(Error::NeedsRepair)));
    let store = Store::repair(&root).unwrap();
    let artifacts = store.artifact_list().unwrap();
    assert_eq!(
        (
            artifacts.len(),
            artifacts[0].id,
            artifacts[0].cat.as_str(),
            artifacts[0].title.as_str(),
            artifacts[0].body.as_str()
        ),
        (
            1,
            3,
            "Test cases",
            "Checkout error cases",
            "1. Declined card."
        )
    );
    assert_eq!(store.note_list().unwrap()[0].title, "Staging data");
    assert!(
        store.task_list().unwrap().is_empty(),
        "tasks in a damaged database are a known loss"
    );
    let damaged: Vec<_> = names(&root.join("db"))
        .into_iter()
        .filter(|n| n.contains(".damaged-"))
        .collect();
    assert_eq!(damaged.len(), 1);
    let kept = fs::read(root.join("db").join(&damaged[0])).unwrap();
    assert_eq!(kept, garbage);
}

#[test]
fn stale_temp_files_from_a_killed_write_are_cleaned_on_open() {
    let root = dir("stale-open");
    Store::open(&root).unwrap();
    fs::create_dir_all(root.join("artifacts/Test plans")).unwrap();
    fs::write(
        root.join("artifacts/Test plans/1-plan.md.qaebo-tmp-9-9"),
        b"half",
    )
    .unwrap();
    Store::open(&root).unwrap();
    assert!(names(&root.join("artifacts/Test plans")).is_empty());
}

#[test]
fn the_log_holds_codes_and_numbers_but_never_titles_prompts_or_content() {
    let root = dir("log");
    let mut store = Store::open(&root).unwrap();
    let mut secret = artifact(4, "SECRET-TITLE", "Test cases", "SECRET-BODY");
    secret.prompt = "SECRET-PROMPT".into();
    store.artifact_save(&secret).unwrap();
    store.write = |_, _| Err(io::Error::from(io::ErrorKind::StorageFull).into());
    let _ = store.artifact_save(&secret);
    store.log.event("disk_full", &[("id", 4)]);
    // A missing file logs too.
    store.write = files::write_atomic;
    fs::remove_file(root.join("artifacts/Test cases/4-secret-title.md")).unwrap();
    let _ = store.artifact_list().unwrap();
    let log = fs::read_to_string(root.join("logs").join("qaebo.log")).unwrap();
    assert!(
        log.contains("disk_full id=4") && log.contains("file_unreadable id=4"),
        "{log}"
    );
    assert!(!log.to_uppercase().contains("SECRET"), "{log}");
}

/// SPEC-009: a validated structured result saves as a Markdown file in the folder of its category and is listed.
#[test]
fn a_rendered_structured_result_is_saved_under_its_category() {
    use crate::chat::artifacts::{Kind, validate_and_render};
    let root = dir("structured");
    let store = Store::open(&root).unwrap();
    let samples = [
        (
            Kind::TestCases,
            r#"{"cases":[{"id":"TC-1","title":"Sign in","preconditions":"Account","steps":["Open"],"expected_result":"In","priority":"High","type":"Functional"}]}"#,
        ),
        (
            Kind::TestPlan,
            r#"{"objectives":["a"],"scope":["b"],"risks":["c"],"approach":["d"],"environments":["e"],"schedule":["f"],"exit_criteria":["g"]}"#,
        ),
        (
            Kind::RequirementAnalysis,
            r#"{"ambiguities":["a"],"gaps":["b"],"testability":["c"],"missing_acceptance_criteria":["d"],"risks":["e"]}"#,
        ),
        (
            Kind::TestStrategy,
            r#"{"levels":["a"],"types":["b"],"priorities":["c"],"entry_exit":["d"],"tooling":["e"],"risks":["f"]}"#,
        ),
    ];
    for (id, (kind, raw)) in (1..).zip(samples) {
        let markdown = validate_and_render(kind, raw).unwrap();
        store
            .artifact_save(&artifact(id, "Result", kind.category(), &markdown))
            .unwrap();
        let file = root
            .join("artifacts")
            .join(kind.category())
            .join(format!("{id}-result.md"));
        assert_eq!(fs::read_to_string(file).unwrap(), markdown);
    }
    let cats: Vec<String> = store
        .artifact_list()
        .unwrap()
        .into_iter()
        .map(|a| a.cat)
        .collect();
    assert_eq!(cats.len(), 4);
    for kind in [
        Kind::TestCases,
        Kind::TestPlan,
        Kind::RequirementAnalysis,
        Kind::TestStrategy,
    ] {
        assert!(cats.iter().any(|c| c == kind.category()));
    }
}

#[test]
fn a_test_script_is_saved_with_the_extension_of_its_language() {
    let root = dir("script-ext");
    let store = Store::open(&root).unwrap();
    let mut a = artifact(1, "Login", "Test scripts", "# x");
    a.ext = Some("py".into());
    store.artifact_save(&a).unwrap();
    assert!(root.join("artifacts/Test scripts/1-login.py").exists());
    let mut b = artifact(2, "Other", "Test scripts", "x");
    b.ext = Some("exe".into());
    store.artifact_save(&b).unwrap();
    assert!(root.join("artifacts/Test scripts/2-other.ts").exists());
    let mut c = artifact(3, "Plan", "Test plans", "x");
    c.ext = Some("py".into());
    store.artifact_save(&c).unwrap();
    assert!(root.join("artifacts/Test plans/3-plan.md").exists());
}

#[test]
fn a_notes_own_file_is_found_by_id_and_nothing_else() {
    let root = dir("note-file");
    let store = Store::open(&root).unwrap();
    let note = Note {
        id: 1,
        title: "Login checks".into(),
        body: "one".into(),
        at: 1,
        gone: false,
    };
    store.note_save(&note).unwrap();
    let file = store.note_file(1).unwrap();
    assert_eq!(file, root.join("notes").join("1-login-checks.md"));
    assert!(matches!(store.note_file(2), Err(Error::NotFound)));

    fs::remove_file(&file).unwrap();
    assert!(matches!(store.note_file(1), Err(Error::NotFound)));

    store
        .conn()
        .execute("UPDATE notes SET rel_path = '../qaebo.db' WHERE id = 1", [])
        .unwrap();
    assert!(matches!(store.note_file(1), Err(Error::BadName)));
}

/// What Notepad writes when the user picks UTF-16: not readable as text here.
const NOT_UTF8: &[u8] = &[0xFF, 0xFE, b'h', 0, b'i', 0];

#[test]
fn a_note_file_that_cannot_be_read_is_never_saved_over() {
    let root = dir("unreadable-note");
    let store = Store::open(&root).unwrap();
    let mut note = Note {
        id: 1,
        title: "Login checks".into(),
        body: "one".into(),
        at: 1,
        gone: false,
    };
    store.note_save(&note).unwrap();
    let file = store.note_file(1).unwrap();
    fs::write(&file, NOT_UTF8).unwrap();

    note.body = String::new();
    assert!(matches!(store.note_save(&note), Err(Error::Unreadable)));
    assert_eq!(fs::read(&file).unwrap(), NOT_UTF8);

    // Loaded as empty: still refused after the file is repaired, until it has been loaded properly.
    assert_eq!(store.note_list().unwrap()[0].body, "");
    fs::write(&file, "repaired").unwrap();
    assert!(matches!(store.note_save(&note), Err(Error::Unreadable)));
    assert_eq!(fs::read_to_string(&file).unwrap(), "repaired");
    assert_eq!(store.note_list().unwrap()[0].body, "repaired");
    note.body = "repaired and edited".into();
    store.note_save(&note).unwrap();
}

#[test]
fn an_artifact_file_that_cannot_be_read_is_never_saved_over_or_moved() {
    let root = dir("unreadable-artifact");
    let store = Store::open(&root).unwrap();
    let mut saved = artifact(1, "Plan", "Test plans", "one");
    store.artifact_save(&saved).unwrap();
    let folder = root.join("artifacts").join("Test plans");
    let file = folder.join(&names(&folder)[0]);
    fs::write(&file, NOT_UTF8).unwrap();

    saved.body = String::new();
    assert!(matches!(
        store.artifact_save(&saved),
        Err(Error::Unreadable)
    ));
    saved.cat = "Test cases".into(); // moving would delete the old file
    assert!(matches!(
        store.artifact_save(&saved),
        Err(Error::Unreadable)
    ));
    assert_eq!(fs::read(&file).unwrap(), NOT_UTF8);
}

#[test]
fn a_file_removed_outside_the_app_can_be_saved_again() {
    let root = dir("removed-note");
    let store = Store::open(&root).unwrap();
    let note = Note {
        id: 1,
        title: "Gone".into(),
        body: "one".into(),
        at: 1,
        gone: false,
    };
    store.note_save(&note).unwrap();
    fs::remove_file(store.note_file(1).unwrap()).unwrap();
    store.note_list().unwrap();
    store.note_save(&note).unwrap();
    assert!(store.note_file(1).is_ok());
}
