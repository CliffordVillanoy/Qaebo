//! Stand-in for llama-server until a real model is approved: same flags and env, serves GET /health
//! and POST /v1/chat/completions (plain or streamed). A model file whose text starts with CORRUPT makes
//! it exit at start (a model that cannot load); one that starts with NOSELFTEST starts but answers chat
//! with an error.
//!
//! Test switches, read from the text of the last user message in a chat request:
//! SLOW (one word every 20 ms, faster than the client's 100 ms read timeout, many words), LONGREPLY (ends with finish_reason "length"), BADJSON
//! (a data line that is not JSON), OOM (500 "out of memory"), CRASH (exits mid-reply), ECHO (the whole
//! request body comes back as the reply). POST /crash with a valid token exits the process.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;

const REPLY: &[&str] = &["one", " two", " three", " four", " five", " six"];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value_of = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let port = value_of("--port")
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or_else(|| fail("missing or invalid --port"));
    let key = std::env::var("LLAMA_API_KEY").unwrap_or_else(|_| fail("LLAMA_API_KEY not set"));

    let mut chat_works = true;
    if let Some(model) = value_of("-m") {
        let head = fs::read(&model).unwrap_or_else(|_| fail("model file not found"));
        if head.starts_with(b"CORRUPT") {
            fail("model could not be loaded");
        }
        chat_works = !head.starts_with(b"NOSELFTEST");
    }

    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap_or_else(|e| fail(&e.to_string()));
    let key = Arc::new(key);
    for stream in listener.incoming().flatten() {
        let key = Arc::clone(&key);
        // One thread per connection, like the real server: health checks answer while a reply streams.
        std::thread::spawn(move || handle(stream, &key, chat_works));
    }
}

fn handle(stream: TcpStream, key: &str, chat_works: bool) {
    let mut reader = BufReader::new(&stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    let expected = format!("Bearer {key}");
    let (mut authorised, mut length) = (false, 0usize);
    loop {
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) if line == "\r\n" => break,
            Ok(_) => {
                if let Some(value) = line.strip_prefix("Authorization: ") {
                    authorised = value.trim_end() == expected;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length: ") {
                    length = value.trim().parse().unwrap_or(0);
                }
            }
        }
    }
    let mut body = vec![0u8; length];
    let _ = reader.read_exact(&mut body);
    let body = String::from_utf8_lossy(&body).into_owned();
    let mut stream = &stream;

    if !authorised {
        return plain(&mut stream, "401 Unauthorized", "{}");
    }
    if request_line.starts_with("POST /crash ") {
        std::process::exit(3);
    }
    if request_line.starts_with("GET /health ") {
        return plain(&mut stream, "200 OK", "{\"status\":\"ok\"}");
    }
    if request_line.starts_with("POST /v1/chat/completions ") {
        if !chat_works {
            return plain(
                &mut stream,
                "500 Internal Server Error",
                "{\"error\":\"model failed\"}",
            );
        }
        return chat(&mut stream, &body);
    }
    plain(&mut stream, "404 Not Found", "{}")
}

fn plain(stream: &mut &TcpStream, status: &str, reply: &str) {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
        reply.len()
    );
    let _ = stream.write_all(response.as_bytes());
}

fn chat(stream: &mut &TcpStream, body: &str) {
    let request: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let messages = request["messages"].as_array().cloned().unwrap_or_default();
    let last = messages.last().cloned().unwrap_or_default();
    // The switches come from the last user message, also when the last message is a reply to resume.
    let text = messages
        .iter()
        .rev()
        .find(|message| message["role"] == "user")
        .and_then(|message| message["content"].as_str())
        .unwrap_or("")
        .to_string();
    let prefix = last["content"].as_str().unwrap_or("");
    if text.contains("OOM") {
        return plain(
            stream,
            "500 Internal Server Error",
            "{\"error\":{\"message\":\"failed to allocate: out of memory\"}}",
        );
    }
    if request["stream"] != true {
        return plain(
            stream,
            "200 OK",
            "{\"choices\":[{\"message\":{\"content\":\"OK\"}}]}",
        );
    }

    let mut words: Vec<String> = REPLY.iter().map(|w| w.to_string()).collect();
    if text.contains("SLOW") {
        words = (0..500).map(|i| format!(" w{i}")).collect();
    }
    if text.contains("ECHO") {
        words = vec![body.to_string()];
    }
    // Resume: the last message is the part of the answer already shown, so only the rest comes back.
    if last["role"] == "assistant" {
        let mut skip = prefix.len();
        words.retain(|w| {
            let keep = skip == 0;
            skip = skip.saturating_sub(w.len());
            keep
        });
    }

    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n";
    if stream.write_all(head.as_bytes()).is_err() {
        return;
    }
    let slow = text.contains("SLOW");
    for (i, word) in words.iter().enumerate() {
        if text.contains("CRASH") && i == 2 {
            std::process::exit(4);
        }
        let delta = serde_json::json!({"choices":[{"delta":{"content": word}}]});
        if !send(stream, &format!("data: {delta}\n\n")) {
            return;
        }
        if text.contains("BADJSON") && i == 1 {
            let _ = send(stream, "data: {not json\n\n");
        }
        if slow {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let reason = if text.contains("LONGREPLY") {
        "length"
    } else {
        "stop"
    };
    let end = serde_json::json!({"choices":[{"delta":{},"finish_reason": reason}]});
    let _ = send(stream, &format!("data: {end}\n\ndata: [DONE]\n\n"));
    let _ = stream.write_all(b"0\r\n\r\n");
}

/// One HTTP chunk; false when the client has gone away.
fn send(stream: &mut &TcpStream, data: &str) -> bool {
    let chunk = format!("{:x}\r\n{data}\r\n", data.len());
    stream.write_all(chunk.as_bytes()).is_ok() && stream.flush().is_ok()
}

fn fail(message: &str) -> ! {
    eprintln!("llama-stub: {message}");
    std::process::exit(2)
}
