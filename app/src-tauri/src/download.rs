//! Model download: HTTP range resume, SHA-256 check, pause and resume, one download at a time.
//! This is the only outbound network code in the app (SPEC-003).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::header::{CONTENT_RANGE, RANGE};
use sha2::{Digest, Sha256};

use crate::models::ModelSpec;

pub const PART_SUFFIX: &str = ".part";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const KEEPALIVE: Duration = Duration::from_secs(30);
const BUFFER_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Checksum did not match: "The file looks damaged".
    Damaged,
    /// Could not reach the server or the connection broke: "Can not reach the download server".
    Server,
    /// The disk is full.
    DiskFull,
    Other(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Downloading,
    Paused,
    Verifying,
    Ready,
    Failed(Failure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub phase: Phase,
    pub model_id: Option<String>,
    pub received: u64,
    pub total: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum StartError {
    /// A download or its checksum check is already running.
    Busy,
    NothingToResume,
}

pub struct Downloader {
    status: Arc<Mutex<Status>>,
    pause: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
    last: Mutex<Option<(ModelSpec, PathBuf)>>,
}

impl Default for Downloader {
    fn default() -> Self {
        Downloader {
            status: Arc::new(Mutex::new(Status {
                phase: Phase::Idle,
                model_id: None,
                received: 0,
                total: 0,
            })),
            pause: Arc::new(AtomicBool::new(false)),
            worker: Mutex::new(None),
            last: Mutex::new(None),
        }
    }
}

impl Downloader {
    pub fn status(&self) -> Status {
        self.status.lock().expect("status lock").clone()
    }

    /// Starts (or restarts) a download of `spec` into `dir`. A kept `.part` file is resumed.
    pub fn start(&self, spec: ModelSpec, dir: PathBuf) -> Result<(), StartError> {
        {
            let mut status = self.status.lock().expect("status lock");
            if matches!(status.phase, Phase::Downloading | Phase::Verifying) {
                return Err(StartError::Busy);
            }
            *status = Status {
                phase: Phase::Downloading,
                model_id: Some(spec.id.clone()),
                received: 0,
                total: spec.size_bytes,
            };
        }
        self.pause.store(false, Ordering::Relaxed);
        *self.last.lock().expect("last lock") = Some((spec.clone(), dir.clone()));
        let (status, pause) = (Arc::clone(&self.status), Arc::clone(&self.pause));
        let handle = std::thread::spawn(move || run(&spec, &dir, &status, &pause));
        *self.worker.lock().expect("worker lock") = Some(handle);
        Ok(())
    }

    pub fn pause(&self) {
        self.pause.store(true, Ordering::Relaxed);
    }

    pub fn resume(&self) -> Result<(), StartError> {
        let last = self.last.lock().expect("last lock").clone();
        let (spec, dir) = last.ok_or(StartError::NothingToResume)?;
        self.start(spec, dir)
    }

    /// Blocks until the running download thread ends. Used by tests.
    pub fn wait(&self) {
        let handle = self.worker.lock().expect("worker lock").take();
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }
}

/// Hex SHA-256 of a file, read in chunks.
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; BUFFER_BYTES];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub fn matches_hash(path: &Path, expected: &str) -> io::Result<bool> {
    Ok(sha256_file(path)?.eq_ignore_ascii_case(expected))
}

fn set_phase(status: &Mutex<Status>, phase: Phase) {
    status.lock().expect("status lock").phase = phase;
}

fn run(spec: &ModelSpec, dir: &Path, status: &Arc<Mutex<Status>>, pause: &AtomicBool) {
    if let Err(error) = fs::create_dir_all(dir) {
        return set_phase(status, Phase::Failed(classify_write(&error)));
    }
    let part = dir.join(format!("{}{PART_SUFFIX}", spec.file_name));
    let progress = |received: u64, total: u64| {
        let mut state = status.lock().expect("status lock");
        state.received = received;
        state.total = total;
    };
    match fetch(&spec.url, &part, pause, &progress, true) {
        Err(failure) => set_phase(status, Phase::Failed(failure)),
        Ok(Fetched::Paused) => set_phase(status, Phase::Paused),
        Ok(Fetched::Complete) => {
            set_phase(status, Phase::Verifying);
            match matches_hash(&part, &spec.sha256) {
                Ok(true) => {
                    let finished = dir.join(&spec.file_name);
                    let _ = fs::remove_file(&finished);
                    match fs::rename(&part, &finished) {
                        Ok(()) => set_phase(status, Phase::Ready),
                        Err(error) => {
                            set_phase(status, Phase::Failed(Failure::Other(error.to_string())))
                        }
                    }
                }
                Ok(false) => {
                    // A damaged file is never kept, so a retry starts clean.
                    let _ = fs::remove_file(&part);
                    set_phase(status, Phase::Failed(Failure::Damaged));
                }
                Err(error) => set_phase(status, Phase::Failed(Failure::Other(error.to_string()))),
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Fetched {
    Complete,
    Paused,
}

fn client() -> Result<Client, Failure> {
    // System proxy settings are used by default (reqwest "system-proxy").
    Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(None)
        // shortcut: blocking reqwest has no per-read timeout, so a connection that stays open but silent
        // delays pause; keep-alive only catches dead peers. Upgrade to the async client if that matters.
        .tcp_keepalive(KEEPALIVE)
        .build()
        .map_err(|_| Failure::Server)
}

/// Downloads `url` into `part`, resuming from its current length with a Range request.
fn fetch(
    url: &str,
    part: &Path,
    pause: &AtomicBool,
    progress: &dyn Fn(u64, u64),
    may_restart: bool,
) -> Result<Fetched, Failure> {
    let have = fs::metadata(part).map(|meta| meta.len()).unwrap_or(0);
    let mut request = client()?.get(url);
    if have > 0 {
        request = request.header(RANGE, format!("bytes={have}-"));
    }
    let mut response = request.send().map_err(|_| Failure::Server)?;
    let (mut file, offset, total) = match response.status().as_u16() {
        206 => {
            let total = response
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.rsplit('/').next())
                .and_then(|value| value.parse::<u64>().ok())
                .unwrap_or(have + response.content_length().unwrap_or(0));
            let file = OpenOptions::new()
                .append(true)
                .open(part)
                .map_err(|error| classify_write(&error))?;
            (file, have, total)
        }
        // The server ignored the range (or there was no part file): start from the beginning.
        200 => {
            let file = File::create(part).map_err(|error| classify_write(&error))?;
            (file, 0, response.content_length().unwrap_or(0))
        }
        // The kept part is not a prefix of the file (for example the file changed): start again once.
        416 if may_restart => {
            let _ = fs::remove_file(part);
            return fetch(url, part, pause, progress, false);
        }
        _ => return Err(Failure::Server),
    };
    let mut received = offset;
    progress(received, total);
    let finished = copy_with_pause(&mut response, &mut file, pause, |bytes| {
        received += bytes;
        progress(received, total);
    })
    .map_err(classify)?;
    Ok(if finished {
        Fetched::Complete
    } else {
        Fetched::Paused
    })
}

#[derive(Debug)]
pub enum CopyError {
    Read(io::Error),
    Write(io::Error),
}

/// Copies until the reader ends. Returns Ok(false) if `pause` was set first.
pub fn copy_with_pause<R: Read, W: Write>(
    reader: &mut R,
    writer: &mut W,
    pause: &AtomicBool,
    mut on_bytes: impl FnMut(u64),
) -> Result<bool, CopyError> {
    let mut buffer = vec![0u8; BUFFER_BYTES];
    loop {
        if pause.load(Ordering::Relaxed) {
            return Ok(false);
        }
        let read = reader.read(&mut buffer).map_err(CopyError::Read)?;
        if read == 0 {
            return Ok(true);
        }
        writer
            .write_all(&buffer[..read])
            .map_err(CopyError::Write)?;
        on_bytes(read as u64);
    }
}

pub fn classify(error: CopyError) -> Failure {
    match error {
        CopyError::Read(_) => Failure::Server,
        CopyError::Write(error) => classify_write(&error),
    }
}

fn classify_write(error: &io::Error) -> Failure {
    if error.kind() == io::ErrorKind::StorageFull {
        Failure::DiskFull
    } else {
        Failure::Other(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::test_dir;

    struct LimitedWriter(usize);
    impl Write for LimitedWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.0 < buf.len() {
                return Err(io::Error::from(io::ErrorKind::StorageFull));
            }
            self.0 -= buf.len();
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn disk_full_while_writing_is_reported_as_disk_full() {
        let mut data: &[u8] = &[7u8; 200_000];
        let result = copy_with_pause(
            &mut data,
            &mut LimitedWriter(1000),
            &AtomicBool::new(false),
            |_| {},
        );
        assert_eq!(classify(result.unwrap_err()), Failure::DiskFull);
    }

    #[test]
    fn a_broken_read_is_reported_as_a_server_failure() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::from(io::ErrorKind::ConnectionReset))
            }
        }
        let result = copy_with_pause(
            &mut Broken,
            &mut io::sink(),
            &AtomicBool::new(false),
            |_| {},
        );
        assert_eq!(classify(result.unwrap_err()), Failure::Server);
    }

    #[test]
    fn pause_stops_the_copy_before_any_data_moves() {
        let mut data: &[u8] = &[1u8; 1000];
        let mut out = Vec::new();
        let finished =
            copy_with_pause(&mut data, &mut out, &AtomicBool::new(true), |_| {}).unwrap();
        assert!(!finished);
        assert!(out.is_empty());
    }

    #[test]
    fn sha256_matches_the_known_value_for_abc() {
        let dir = test_dir("sha-abc");
        let file = dir.join("abc.bin");
        fs::write(&file, b"abc").unwrap();
        assert_eq!(
            sha256_file(&file).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(
            matches_hash(
                &file,
                "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
            )
            .unwrap()
        );
        assert!(!matches_hash(&file, "00").unwrap());
    }

    #[test]
    fn resume_without_a_previous_download_is_an_error() {
        assert_eq!(
            Downloader::default().resume(),
            Err(StartError::NothingToResume)
        );
    }
}
