//! Downloader tests against a local range-capable HTTP server (no real network).

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use app_lib::download::{Downloader, Failure, Phase, StartError, sha256_file};
use app_lib::models::ModelSpec;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Default)]
struct Behaviour {
    /// Close the first response after this many body bytes (a killed connection).
    cut_first_after: Option<usize>,
    /// Always answer 200 with the whole file, as a server without range support does.
    ignore_range: bool,
    /// Pause between 16 KB writes, in milliseconds.
    slow_ms: u64,
}

struct TestServer {
    url: String,
    /// Range start of each request (None when no Range header was sent).
    ranges: Arc<Mutex<Vec<Option<u64>>>>,
}

fn hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn test_data(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i * 31 % 251) as u8).collect()
}

fn serve(data: Vec<u8>, behaviour: Behaviour) -> TestServer {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/model.gguf", listener.local_addr().unwrap());
    let ranges = Arc::new(Mutex::new(Vec::new()));
    let (seen, count) = (Arc::clone(&ranges), Arc::new(AtomicUsize::new(0)));
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (data, seen, count) = (data.clone(), Arc::clone(&seen), Arc::clone(&count));
            thread::spawn(move || respond(stream, &data, behaviour, &seen, &count));
        }
    });
    TestServer { url, ranges }
}

fn respond(
    mut stream: TcpStream,
    data: &[u8],
    behaviour: Behaviour,
    seen: &Mutex<Vec<Option<u64>>>,
    count: &AtomicUsize,
) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut range_start = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
            break;
        }
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
            range_start = value.trim().trim_end_matches('-').parse::<u64>().ok();
        }
    }
    seen.lock().unwrap().push(range_start);
    let request_number = count.fetch_add(1, Ordering::SeqCst);
    let (head, body) = match range_start {
        Some(start) if !behaviour.ignore_range => {
            let body = &data[start as usize..];
            let head = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {start}-{}/{}\r\nConnection: close\r\n\r\n",
                body.len(),
                data.len() - 1,
                data.len()
            );
            (head, body)
        }
        _ => (
            format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                data.len()
            ),
            data,
        ),
    };
    if stream.write_all(head.as_bytes()).is_err() {
        return;
    }
    let limit = match (request_number, behaviour.cut_first_after) {
        (0, Some(cut)) => cut.min(body.len()),
        _ => body.len(),
    };
    for chunk in body[..limit].chunks(16 * 1024) {
        if stream.write_all(chunk).is_err() {
            return;
        }
        if behaviour.slow_ms > 0 {
            thread::sleep(Duration::from_millis(behaviour.slow_ms));
        }
    }
    // Dropping the stream here closes it; with a cut this leaves the client short of Content-Length.
}

fn spec(url: &str, data: &[u8], sha256: String) -> ModelSpec {
    ModelSpec {
        id: "test".into(),
        name: "Test".into(),
        model: "test".into(),
        file_name: "test.gguf".into(),
        url: url.into(),
        size_bytes: data.len() as u64,
        sha256,
        placeholder: false,
    }
}

fn dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("download")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_full_download_is_verified_and_marked_ready() {
    let data = test_data(300_000);
    let server = serve(data.clone(), Behaviour::default());
    let (downloader, dir) = (Downloader::default(), dir("full"));
    downloader
        .start(spec(&server.url, &data, hex(&data)), dir.clone())
        .unwrap();
    downloader.wait();
    assert_eq!(downloader.status().phase, Phase::Ready);
    assert_eq!(sha256_file(&dir.join("test.gguf")).unwrap(), hex(&data));
    assert!(!dir.join("test.gguf.part").exists());
}

#[test]
fn a_cut_connection_keeps_the_part_file_and_resumes_with_a_range_request() {
    let data = test_data(400_000);
    let server = serve(
        data.clone(),
        Behaviour {
            cut_first_after: Some(100_000),
            ..Behaviour::default()
        },
    );
    let (downloader, dir) = (Downloader::default(), dir("resume"));
    let model = spec(&server.url, &data, hex(&data));

    downloader.start(model.clone(), dir.clone()).unwrap();
    downloader.wait();
    assert_eq!(downloader.status().phase, Phase::Failed(Failure::Server));
    let kept = std::fs::metadata(dir.join("test.gguf.part")).unwrap().len();
    assert!(
        kept > 0 && kept < data.len() as u64,
        "part file should be partial, was {kept}"
    );

    // A new Downloader stands in for an app restart: it only has the files on disk.
    let after_restart = Downloader::default();
    after_restart.start(model, dir.clone()).unwrap();
    after_restart.wait();
    assert_eq!(after_restart.status().phase, Phase::Ready);
    assert_eq!(sha256_file(&dir.join("test.gguf")).unwrap(), hex(&data));
    let ranges = server.ranges.lock().unwrap().clone();
    assert_eq!(ranges[0], None);
    assert_eq!(
        ranges[1],
        Some(kept),
        "second request must resume where the part file ended"
    );
}

#[test]
fn a_wrong_checksum_is_reported_as_damaged_and_never_ready() {
    let data = test_data(50_000);
    let server = serve(data.clone(), Behaviour::default());
    let (downloader, dir) = (Downloader::default(), dir("damaged"));
    downloader
        .start(
            spec(&server.url, &data, hex(b"something else")),
            dir.clone(),
        )
        .unwrap();
    downloader.wait();
    assert_eq!(downloader.status().phase, Phase::Failed(Failure::Damaged));
    assert!(!dir.join("test.gguf").exists());
    assert!(
        !dir.join("test.gguf.part").exists(),
        "a damaged file must not be kept"
    );
}

#[test]
fn a_server_without_range_support_restarts_from_the_beginning() {
    let data = test_data(120_000);
    let server = serve(
        data.clone(),
        Behaviour {
            ignore_range: true,
            ..Behaviour::default()
        },
    );
    let (downloader, dir) = (Downloader::default(), dir("no-range"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("test.gguf.part"), &data[..30_000]).unwrap();
    downloader
        .start(spec(&server.url, &data, hex(&data)), dir.clone())
        .unwrap();
    downloader.wait();
    assert_eq!(downloader.status().phase, Phase::Ready);
    assert_eq!(sha256_file(&dir.join("test.gguf")).unwrap(), hex(&data));
}

#[test]
fn an_unreachable_server_is_a_server_failure_and_keeps_nothing() {
    let data = test_data(1000);
    let closed_port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let (downloader, dir) = (Downloader::default(), dir("unreachable"));
    downloader
        .start(
            spec(
                &format!("http://127.0.0.1:{closed_port}/m.gguf"),
                &data,
                hex(&data),
            ),
            dir,
        )
        .unwrap();
    downloader.wait();
    assert_eq!(downloader.status().phase, Phase::Failed(Failure::Server));
}

#[test]
fn only_one_download_runs_at_a_time_and_pause_then_resume_finishes() {
    let data = test_data(600_000);
    let server = serve(
        data.clone(),
        Behaviour {
            slow_ms: 20,
            ..Behaviour::default()
        },
    );
    let (downloader, dir) = (Downloader::default(), dir("one-at-a-time"));
    let model = spec(&server.url, &data, hex(&data));

    downloader.start(model.clone(), dir.clone()).unwrap();
    assert_eq!(
        downloader.start(model.clone(), dir.clone()),
        Err(StartError::Busy)
    );

    downloader.pause();
    downloader.wait();
    assert_eq!(downloader.status().phase, Phase::Paused);

    downloader.resume().unwrap();
    downloader.wait();
    assert_eq!(downloader.status().phase, Phase::Ready);
    assert_eq!(sha256_file(&dir.join("test.gguf")).unwrap(), hex(&data));
}
