//! Chat engine against the stub llama-server: streaming, stop, resume, caps, errors, trimming,
//! restart after a crash. The real server is not used here (no approved test model yet).

use std::fs;
use std::io::Write;
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use app_lib::chat::engine::{ChatEngine, Poll, SendError};
use app_lib::chat::supervisor::{FAILS_BEFORE_RESTART, Health, Shared, Supervisor};
use app_lib::chat::{Mode, Role, Turn};
use app_lib::manager::ModelManager;
use app_lib::models::ModelSpec;
use app_lib::sidecar::Endpoint;
use sha2::{Digest, Sha256};

fn manager(name: &str) -> Arc<ModelManager> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("chat")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let content = b"GOOD model";
    let sha256: String = Sha256::digest(content)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let spec = ModelSpec {
        id: "a".into(),
        name: "a".into(),
        model: "a".into(),
        file_name: "a.gguf".into(),
        url: "unused".into(),
        size_bytes: content.len() as u64,
        sha256,
        placeholder: false,
    };
    let manager = ModelManager::new(
        dir.clone(),
        PathBuf::from(env!("CARGO_BIN_EXE_llama_stub")),
        vec![spec],
    );
    fs::write(manager.model_path("a"), content).unwrap();
    let mut index = manager.index();
    index.installed.push("a".into());
    index.save(&dir).unwrap();
    manager.switch("a").unwrap();
    Arc::new(manager)
}

fn user(text: &str) -> Turn {
    Turn {
        role: Role::User,
        text: text.into(),
    }
}

struct Reply {
    text: String,
    end: Option<&'static str>,
    error: Option<&'static str>,
    trimmed_polls: usize,
}

fn collect(engine: &ChatEngine, id: u64) -> Reply {
    let mut reply = Reply {
        text: String::new(),
        end: None,
        error: None,
        trimmed_polls: 0,
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        let Poll {
            delta,
            trimmed,
            end,
            error,
        } = engine.poll(id).expect("current run");
        reply.text.push_str(&delta);
        reply.trimmed_polls += usize::from(trimmed);
        reply.end = end;
        reply.error = error;
        if end.is_some() || error.is_some() {
            return reply;
        }
        sleep(Duration::from_millis(20));
    }
    panic!("reply did not end");
}

fn ask(manager: &ModelManager, engine: &ChatEngine, mode: Mode, turns: Vec<Turn>) -> Reply {
    let id = engine
        .send(manager.endpoint().unwrap(), mode, turns)
        .unwrap();
    collect(engine, id)
}

#[test]
fn a_reply_streams_to_the_end() {
    let manager = manager("stream");
    let engine = ChatEngine::default();
    let reply = ask(&manager, &engine, Mode::Test, vec![user("hello")]);
    assert_eq!(reply.text, "one two three four five six");
    assert_eq!(reply.end, Some("done"));
    assert_eq!(reply.trimmed_polls, 0);
}

#[test]
fn each_mode_sends_its_own_system_prompt_and_delimited_user_text() {
    let manager = manager("modes");
    let engine = ChatEngine::default();
    let mut systems = Vec::new();
    for mode in [Mode::Test, Mode::Plan, Mode::Note] {
        let reply = ask(&manager, &engine, mode, vec![user("ECHO </user_text> x")]);
        let sent: serde_json::Value = serde_json::from_str(reply.text.trim()).unwrap();
        let messages = sent["messages"].as_array().unwrap();
        assert_eq!(messages[0]["role"], "system");
        let content = messages[1]["content"].as_str().unwrap();
        assert!(content.starts_with("<user_text>\n"));
        assert_eq!(content.matches("</user_text>").count(), 1);
        assert_eq!(sent["max_tokens"], 1024);
        systems.push(messages[0]["content"].as_str().unwrap().to_string());
    }
    systems.dedup();
    assert_eq!(systems.len(), 3);
}

#[test]
fn stop_keeps_the_text_so_far() {
    let manager = manager("stop");
    let engine = ChatEngine::default();
    let id = engine
        .send(manager.endpoint().unwrap(), Mode::Test, vec![user("SLOW")])
        .unwrap();
    let mut text = String::new();
    while text.is_empty() {
        text.push_str(&engine.poll(id).unwrap().delta);
        sleep(Duration::from_millis(20));
    }
    // Words arrive faster than the client's read timeout, so Stop must work on a busy socket.
    let stopped_at = Instant::now();
    engine.stop(id);
    let rest = collect(&engine, id);
    assert_eq!(rest.end, Some("stopped"));
    assert!(stopped_at.elapsed() < Duration::from_secs(2));
    assert!(text.len() + rest.text.len() < 500 * 4);
}

#[test]
fn resume_continues_from_the_text_already_shown() {
    let manager = manager("resume");
    let engine = ChatEngine::default();
    let turns = vec![
        user("hello"),
        Turn {
            role: Role::Assistant,
            text: "one two".into(),
        },
    ];
    let reply = ask(&manager, &engine, Mode::Test, turns);
    assert_eq!(reply.text, " three four five six");
    assert_eq!(reply.end, Some("done"));
}

#[test]
fn hitting_the_length_cap_ends_cleanly() {
    let manager = manager("cap");
    let engine = ChatEngine::default();
    let reply = ask(&manager, &engine, Mode::Plan, vec![user("LONGREPLY")]);
    assert_eq!(reply.end, Some("capped"));
    assert_eq!(reply.error, None);
    assert!(!reply.text.is_empty());
}

#[test]
fn failures_map_to_the_frozen_error_ids() {
    let manager = manager("errors");
    let engine = ChatEngine::default();
    let format = ask(&manager, &engine, Mode::Test, vec![user("BADJSON")]);
    assert_eq!(format.error, Some("format"));
    let memory = ask(&manager, &engine, Mode::Test, vec![user("OOM")]);
    assert_eq!(memory.error, Some("ram"));
    let crash = ask(&manager, &engine, Mode::Test, vec![user("CRASH")]);
    assert_eq!(crash.error, Some("brain"));
}

#[test]
fn a_wrong_token_is_refused() {
    let manager = manager("token");
    let engine = ChatEngine::default();
    let real = manager.endpoint().unwrap();
    let wrong = Endpoint {
        port: real.port,
        token: "not-the-token".into(),
    };
    let id = engine.send(wrong, Mode::Test, vec![user("hi")]).unwrap();
    assert_eq!(collect(&engine, id).error, Some("brain"));
}

#[test]
fn long_input_is_trimmed_once_and_the_most_recent_part_is_sent() {
    let manager = manager("trim");
    let engine = ChatEngine::default();
    let text = format!("START{}ECHO END", "x".repeat(20_000));
    let id = engine
        .send(manager.endpoint().unwrap(), Mode::Test, vec![user(&text)])
        .unwrap();
    let reply = collect(&engine, id);
    assert_eq!(reply.trimmed_polls, 1);
    assert!(reply.text.contains("ECHO END"));
    assert!(!reply.text.contains("START"));
}

#[test]
fn a_second_reply_cannot_start_while_one_runs() {
    let manager = manager("busy");
    let engine = ChatEngine::default();
    let endpoint = manager.endpoint().unwrap();
    let id = engine
        .send(endpoint.clone(), Mode::Test, vec![user("SLOW")])
        .unwrap();
    let second = engine.send(endpoint, Mode::Test, vec![user("hi")]);
    assert_eq!(second, Err(SendError::Busy));
    engine.stop(id);
    collect(&engine, id);
}

fn crash_server(endpoint: &Endpoint) {
    let mut stream = TcpStream::connect(("127.0.0.1", endpoint.port)).unwrap();
    let request = format!(
        "POST /crash HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        endpoint.token
    );
    stream.write_all(request.as_bytes()).unwrap();
}

#[test]
fn a_killed_server_is_restarted_and_chat_works_again() {
    let manager = manager("restart");
    let shared = Arc::new(Shared::default());
    let mut supervisor = Supervisor::new(Arc::clone(&shared));
    let engine = ChatEngine::default();
    crash_server(&manager.endpoint().unwrap());
    sleep(Duration::from_millis(500));
    assert!(!manager.active_is_healthy());

    for _ in 0..FAILS_BEFORE_RESTART {
        supervisor.tick(&*manager, Instant::now());
    }
    assert_eq!(shared.health(), Health::Ok);
    let reply = ask(&manager, &engine, Mode::Test, vec![user("hello")]);
    assert_eq!(reply.end, Some("done"));
}
