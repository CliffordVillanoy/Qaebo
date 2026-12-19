//! Streaming client for llama-server on loopback: one POST, a chunked server-sent-events reply, cancel on
//! the caller's flag. No external HTTP crate: the traffic is one fixed request to 127.0.0.1.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::sidecar::Endpoint;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
/// How often a waiting read wakes up to look at the cancel flag.
const POLL: Duration = Duration::from_millis(100);
/// A real model on a slow CPU may need a long time to read a long prompt before the first word.
const IDLE_LIMIT: Duration = Duration::from_secs(300);
/// Safety net far above what `N_PREDICT` tokens can produce.
const MAX_REPLY_CHARS: usize = 32_000;

#[derive(Debug, PartialEq, Eq)]
pub enum Finish {
    /// The model ended its answer.
    Stop,
    /// The reply hit the length cap.
    Length,
    /// The caller stopped it.
    Cancelled,
}

/// Why a reply failed. `code` is the id of the frozen error entry the UI shows.
#[derive(Debug, PartialEq, Eq)]
pub enum ChatError {
    /// Server stopped, unreachable, refused the token or dropped the connection ("brain").
    Server,
    /// The reply was not in the expected shape ("format").
    Format,
    /// The server ran out of memory ("ram").
    Memory,
    /// The server is busy with another request ("busy").
    Busy,
}

impl ChatError {
    pub fn code(&self) -> &'static str {
        match self {
            ChatError::Server => "brain",
            ChatError::Format => "format",
            ChatError::Memory => "ram",
            ChatError::Busy => "busy",
        }
    }
}

/// Sends `body` and passes each piece of reply text to `on_text` as it arrives.
pub fn run(
    endpoint: &Endpoint,
    body: &str,
    cancel: &AtomicBool,
    on_text: &mut dyn FnMut(&str),
) -> Result<Finish, ChatError> {
    let address = SocketAddr::from(([127, 0, 0, 1], endpoint.port));
    let mut socket =
        TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).map_err(|_| ChatError::Server)?;
    socket
        .set_read_timeout(Some(POLL))
        .and_then(|()| socket.set_write_timeout(Some(CONNECT_TIMEOUT)))
        .map_err(|_| ChatError::Server)?;
    let head = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nAccept: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        endpoint.token,
        body.len()
    );
    socket
        .write_all(head.as_bytes())
        .and_then(|()| socket.write_all(body.as_bytes()))
        .map_err(|_| ChatError::Server)?;

    let mut reader = BufReader::new(socket);
    let (status, chunked) = match read_head(&mut reader, cancel)? {
        Some(head) => head,
        None => return Ok(Finish::Cancelled),
    };
    if status != 200 {
        return Err(classify(status, &mut reader));
    }
    let mut body = Body::new(reader, chunked);
    read_events(&mut body, cancel, on_text)
}

fn classify(status: u16, reader: &mut BufReader<TcpStream>) -> ChatError {
    let mut text = String::new();
    let _ = reader.take(4096).read_to_string(&mut text);
    let lower = text.to_ascii_lowercase();
    if lower.contains("out of memory") || lower.contains("failed to allocate") {
        ChatError::Memory
    } else if status == 503 {
        ChatError::Busy
    } else {
        ChatError::Server
    }
}

/// Reads the status line and headers. `None` when cancelled while waiting for the server to answer.
fn read_head(
    reader: &mut BufReader<TcpStream>,
    cancel: &AtomicBool,
) -> Result<Option<(u16, bool)>, ChatError> {
    let (mut status, mut chunked) = (None, false);
    let mut idle = Instant::now();
    let mut line = Vec::new();
    loop {
        match reader.read_until(b'\n', &mut line) {
            Ok(0) => return Err(ChatError::Server),
            Ok(_) if line.ends_with(b"\n") => {
                let text = String::from_utf8_lossy(&line)
                    .trim_end()
                    .to_ascii_lowercase();
                line.clear();
                idle = Instant::now();
                if text.is_empty() {
                    return status
                        .map(|code| Some((code, chunked)))
                        .ok_or(ChatError::Server);
                }
                if status.is_none() {
                    status = text.split_whitespace().nth(1).and_then(|c| c.parse().ok());
                } else if text.starts_with("transfer-encoding:") && text.contains("chunked") {
                    chunked = true;
                }
            }
            Ok(_) => {}
            Err(error) if is_timeout(&error) => {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                if idle.elapsed() > IDLE_LIMIT {
                    return Err(ChatError::Server);
                }
            }
            Err(_) => return Err(ChatError::Server),
        }
    }
}

fn read_events(
    body: &mut Body,
    cancel: &AtomicBool,
    on_text: &mut dyn FnMut(&str),
) -> Result<Finish, ChatError> {
    let mut pending: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 4096];
    let (mut idle, mut sent) = (Instant::now(), 0usize);
    let mut finish = None;
    loop {
        // Checked on every pass, not only when a read times out: a fast model never leaves the socket idle.
        if cancel.load(Ordering::Relaxed) {
            return Ok(Finish::Cancelled);
        }
        match body.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => {
                idle = Instant::now();
                pending.extend_from_slice(&chunk[..count]);
                while let Some(end) = pending.iter().position(|&b| b == b'\n') {
                    let line: Vec<u8> = pending.drain(..=end).collect();
                    match event(&line)? {
                        Event::Text(text) => {
                            sent += text.chars().count();
                            on_text(&text);
                            if sent > MAX_REPLY_CHARS {
                                return Ok(Finish::Length);
                            }
                        }
                        Event::Finish(done) => finish = Some(done),
                        Event::Done => return Ok(finish.unwrap_or(Finish::Stop)),
                        Event::Nothing => {}
                    }
                }
            }
            Err(error) if is_timeout(&error) => {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(Finish::Cancelled);
                }
                if idle.elapsed() > IDLE_LIMIT {
                    return Err(ChatError::Server);
                }
            }
            Err(_) => return Err(ChatError::Server),
        }
    }
    // The connection ended: fine only when the model had said it was finished.
    finish.ok_or(ChatError::Server)
}

enum Event {
    Text(String),
    Finish(Finish),
    Done,
    Nothing,
}

/// One server-sent-events line. Only `data:` lines matter.
fn event(line: &[u8]) -> Result<Event, ChatError> {
    let text = String::from_utf8_lossy(line);
    let Some(data) = text.trim_end().strip_prefix("data:") else {
        return Ok(Event::Nothing);
    };
    let data = data.trim();
    if data == "[DONE]" {
        return Ok(Event::Done);
    }
    let value: serde_json::Value = serde_json::from_str(data).map_err(|_| ChatError::Format)?;
    if let Some(error) = value.get("error") {
        let lower = error.to_string().to_ascii_lowercase();
        return Err(if lower.contains("memory") || lower.contains("allocate") {
            ChatError::Memory
        } else {
            ChatError::Server
        });
    }
    let choice = &value["choices"][0];
    if let Some(reason) = choice["finish_reason"].as_str() {
        return Ok(Event::Finish(if reason == "length" {
            Finish::Length
        } else {
            Finish::Stop
        }));
    }
    match choice["delta"]["content"].as_str() {
        Some(piece) if !piece.is_empty() => Ok(Event::Text(clean(piece))),
        _ => Ok(Event::Nothing),
    }
}

/// Output validation skeleton (full policy is M5): control characters are dropped. The UI shows the text
/// with `textContent`, so it is never read as HTML.
pub fn clean(text: &str) -> String {
    text.chars()
        .filter(|c| *c == '\n' || *c == '\t' || !c.is_control())
        .collect()
}

fn is_timeout(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
    )
}

/// The reply body, with HTTP chunking removed. A timed-out read can be repeated: state only moves forward on success.
struct Body {
    reader: BufReader<TcpStream>,
    chunked: bool,
    left: usize,
    crlf_due: bool,
    done: bool,
    line: Vec<u8>,
}

impl Body {
    fn new(reader: BufReader<TcpStream>, chunked: bool) -> Self {
        Body {
            reader,
            chunked,
            left: 0,
            crlf_due: false,
            done: false,
            line: Vec::new(),
        }
    }

    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if !self.chunked {
            return self.reader.read(out);
        }
        loop {
            if self.done {
                return Ok(0);
            }
            if self.left > 0 {
                let want = self.left.min(out.len());
                let got = self.reader.read(&mut out[..want])?;
                self.left -= got;
                self.crlf_due = self.left == 0 && got > 0;
                return Ok(got);
            }
            // Between chunks: the line end after the data, then the next size line.
            if self.reader.read_until(b'\n', &mut self.line)? == 0 {
                return Ok(0);
            }
            if !self.line.ends_with(b"\n") {
                continue;
            }
            let text = String::from_utf8_lossy(&self.line).trim().to_string();
            self.line.clear();
            if self.crlf_due {
                self.crlf_due = false;
                continue;
            }
            let size = text.split(';').next().unwrap_or("");
            self.left = usize::from_str_radix(size, 16)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad chunk size"))?;
            self.done = self.left == 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_lines_become_text_and_finish() {
        let text = event(b"data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n").unwrap();
        assert!(matches!(text, Event::Text(t) if t == "Hi"));
        let end = event(b"data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"length\"}]}\n");
        assert!(matches!(end, Ok(Event::Finish(Finish::Length))));
        assert!(matches!(event(b"data: [DONE]\n"), Ok(Event::Done)));
        assert!(matches!(event(b": keep-alive\n"), Ok(Event::Nothing)));
        assert!(matches!(event(b"\n"), Ok(Event::Nothing)));
    }

    #[test]
    fn broken_json_is_a_format_error() {
        assert!(matches!(event(b"data: {oops\n"), Err(ChatError::Format)));
    }

    #[test]
    fn an_error_object_is_classified() {
        let oom = event(b"data: {\"error\":{\"message\":\"out of memory\"}}\n");
        assert!(matches!(oom, Err(ChatError::Memory)));
        let other = event(b"data: {\"error\":{\"message\":\"boom\"}}\n");
        assert!(matches!(other, Err(ChatError::Server)));
    }

    #[test]
    fn control_characters_are_dropped_but_layout_stays() {
        assert_eq!(clean("a\u{0}b\u{7}c\nd\te\u{1b}[0m"), "abc\nd\te[0m");
    }

    #[test]
    fn error_codes_match_the_catalog_ids() {
        assert_eq!(ChatError::Server.code(), "brain");
        assert_eq!(ChatError::Format.code(), "format");
        assert_eq!(ChatError::Memory.code(), "ram");
    }
}
