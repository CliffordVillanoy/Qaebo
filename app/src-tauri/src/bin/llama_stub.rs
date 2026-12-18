//! Stand-in for llama-server until the real binary is approved: same flags and env, serves GET /health.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let port = args
        .iter()
        .position(|a| a == "--port")
        .and_then(|i| args.get(i + 1))
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or_else(|| fail("missing or invalid --port"));
    let key = std::env::var("LLAMA_API_KEY").unwrap_or_else(|_| fail("LLAMA_API_KEY not set"));

    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap_or_else(|e| fail(&e.to_string()));
    for stream in listener.incoming().flatten() {
        let mut reader = BufReader::new(&stream);
        let mut request_line = String::new();
        let mut authorised = false;
        if reader.read_line(&mut request_line).is_err() {
            continue;
        }
        let expected = format!("Bearer {key}");
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) if line == "\r\n" => break,
                Ok(_) => {
                    if let Some(value) = line.strip_prefix("Authorization: ") {
                        authorised = value.trim_end() == expected;
                    }
                }
            }
        }
        let is_health = request_line.starts_with("GET /health ");
        let status = if is_health && authorised {
            "200 OK"
        } else {
            "401 Unauthorized"
        };
        let body = if status.starts_with("200") {
            "{\"status\":\"ok\"}"
        } else {
            "{}"
        };
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let mut stream = stream;
        let _ = stream.write_all(response.as_bytes());
    }
}

fn fail(message: &str) -> ! {
    eprintln!("llama-stub: {message}");
    std::process::exit(2)
}
