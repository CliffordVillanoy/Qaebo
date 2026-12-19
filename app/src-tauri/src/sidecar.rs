//! Supervises the llama-server sidecar: loopback only, bearer token, start / health / self-test / stop.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const HEALTH_PATH: &str = "/health";
const CHAT_PATH: &str = "/v1/chat/completions";
const STARTUP_TIMEOUT: Duration = Duration::from_secs(10);
/// Loading a real model from disk can take much longer than starting without one.
pub const MODEL_STARTUP_TIMEOUT: Duration = Duration::from_secs(180);
const POLL_INTERVAL: Duration = Duration::from_millis(100);
const IO_TIMEOUT: Duration = Duration::from_secs(2);
const SELF_TEST_TIMEOUT: Duration = Duration::from_secs(120);
const TOKEN_BYTES: usize = 32;

/// Where a running server listens and the token it wants. No Debug on purpose: the token never reaches a log.
#[derive(Clone)]
pub struct Endpoint {
    pub port: u16,
    pub token: String,
}

pub struct Sidecar {
    child: Child,
    port: u16,
    token: String,
}

impl Sidecar {
    /// Starts the server with no model and waits until its health check passes.
    pub fn start(executable: &Path) -> Result<Self, String> {
        Self::start_with_model(executable, None, STARTUP_TIMEOUT)
    }

    /// Starts the server on a free loopback port, optionally loading `model`, and waits for health.
    pub fn start_with_model(
        executable: &Path,
        model: Option<&Path>,
        startup_timeout: Duration,
    ) -> Result<Self, String> {
        let port = free_loopback_port()?;
        let token = new_token()?;
        let mut command = Command::new(executable);
        command.args(["--host", "127.0.0.1", "--port", &port.to_string()]);
        if let Some(model) = model {
            command.arg("-m").arg(model);
            command.args(["--ctx-size", &crate::chat::context::CTX_SIZE.to_string()]);
        }
        // The token goes in the environment, not argv, so other local processes cannot list it.
        let child = command
            .env("LLAMA_API_KEY", &token)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("cannot start sidecar: {error}"))?;

        let mut sidecar = Sidecar { child, port, token };
        let deadline = Instant::now() + startup_timeout;
        while Instant::now() < deadline {
            if sidecar.is_healthy() {
                return Ok(sidecar);
            }
            // A server that cannot load its model exits at once; do not wait out the timeout.
            if let Ok(Some(status)) = sidecar.child.try_wait() {
                return Err(format!("sidecar exited during start ({status})"));
            }
            std::thread::sleep(POLL_INTERVAL);
        }
        sidecar.stop();
        Err("sidecar did not become healthy in time".into())
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn endpoint(&self) -> Endpoint {
        Endpoint {
            port: self.port,
            token: self.token.clone(),
        }
    }

    /// True when the health endpoint answers 200 to this sidecar's token.
    pub fn is_healthy(&mut self) -> bool {
        matches!(
            get_status(self.port, HEALTH_PATH, Some(&self.token)),
            Some(200)
        )
    }

    /// FR-06: one short prompt through the server. True only for a 200 reply that has an answer in it.
    pub fn self_test(&self) -> bool {
        let body = r#"{"messages":[{"role":"user","content":"Say OK."}],"max_tokens":8}"#;
        request(
            self.port,
            "POST",
            CHAT_PATH,
            Some(&self.token),
            Some(body),
            SELF_TEST_TIMEOUT,
        )
        .is_some_and(|(status, reply)| status == 200 && reply.contains("\"choices\""))
    }

    pub fn stop(&mut self) {
        // shortcut: kill, not a graceful shutdown; fine while the server holds no state, revisit later.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Sidecar {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Sends a GET to 127.0.0.1 and returns the HTTP status code, if any came back.
pub fn get_status(port: u16, path: &str, token: Option<&str>) -> Option<u16> {
    request(port, "GET", path, token, None, IO_TIMEOUT).map(|(status, _)| status)
}

fn request(
    port: u16,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&str>,
    timeout: Duration,
) -> Option<(u16, String)> {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&address, IO_TIMEOUT).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(IO_TIMEOUT)).ok()?;
    let auth = token.map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
    let payload = body.unwrap_or("");
    let content = if body.is_some() {
        format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            payload.len()
        )
    } else {
        String::new()
    };
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{auth}{content}Connection: close\r\n\r\n{payload}"
    );
    stream.write_all(head.as_bytes()).ok()?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response).ok()?;
    let text = String::from_utf8_lossy(&response).into_owned();
    let status = text.split_whitespace().nth(1)?.parse().ok()?;
    let reply = text
        .split_once("\r\n\r\n")
        .map_or(String::new(), |(_, rest)| rest.to_string());
    Some((status, reply))
}

/// Asks the OS for a free port, then releases it. shortcut: small race before the sidecar binds it.
fn free_loopback_port() -> Result<u16, String> {
    let listener =
        TcpListener::bind(("127.0.0.1", 0)).map_err(|error| format!("no free port: {error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    Ok(port)
}

fn new_token() -> Result<String, String> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes).map_err(|error| format!("no secure random source: {error}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_is_64_hex_chars_and_differs_each_time() {
        let first = new_token().unwrap();
        let second = new_token().unwrap();
        assert_eq!(first.len(), TOKEN_BYTES * 2);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }
}
