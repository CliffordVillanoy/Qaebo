//! Supervises the llama-server sidecar: loopback only, bearer token, start / health / stop.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const HEALTH_PATH: &str = "/health";
const STARTUP_TIMEOUT: Duration = Duration::from_secs(10);
const POLL_INTERVAL: Duration = Duration::from_millis(100);
const IO_TIMEOUT: Duration = Duration::from_secs(2);
const TOKEN_BYTES: usize = 32;

pub struct Sidecar {
    child: Child,
    port: u16,
    token: String,
}

impl Sidecar {
    /// Starts the server on a free loopback port and waits until its health check passes.
    pub fn start(executable: &Path) -> Result<Self, String> {
        let port = free_loopback_port()?;
        let token = new_token()?;
        // The token goes in the environment, not argv, so other local processes cannot list it.
        let child = Command::new(executable)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .env("LLAMA_API_KEY", &token)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("cannot start sidecar: {error}"))?;

        let mut sidecar = Sidecar { child, port, token };
        let deadline = Instant::now() + STARTUP_TIMEOUT;
        while Instant::now() < deadline {
            if sidecar.is_healthy() {
                return Ok(sidecar);
            }
            std::thread::sleep(POLL_INTERVAL);
        }
        sidecar.stop();
        Err("sidecar did not become healthy in time".into())
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// True when the health endpoint answers 200 to this sidecar's token.
    pub fn is_healthy(&mut self) -> bool {
        matches!(
            get_status(self.port, HEALTH_PATH, Some(&self.token)),
            Some(200)
        )
    }

    pub fn stop(&mut self) {
        // shortcut: kill, not a graceful shutdown; fine for a stateless stub, revisit with the real server.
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
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&address, IO_TIMEOUT).ok()?;
    stream.set_read_timeout(Some(IO_TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(IO_TIMEOUT)).ok()?;
    let auth = token.map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
    let request =
        format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\n{auth}Connection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).ok()?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response).ok()?;
    let head = String::from_utf8_lossy(&response);
    head.split_whitespace().nth(1)?.parse().ok()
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
