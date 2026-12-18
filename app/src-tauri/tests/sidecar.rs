use app_lib::sidecar::{Sidecar, get_status};
use std::path::Path;

fn stub() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_llama_stub"))
}

#[test]
fn starts_reports_healthy_and_stops() {
    let mut sidecar = Sidecar::start(stub()).expect("stub should start");
    assert!(sidecar.is_healthy());
    sidecar.stop();
    assert!(!sidecar.is_healthy());
}

#[test]
fn rejects_requests_without_the_token() {
    let mut sidecar = Sidecar::start(stub()).expect("stub should start");
    assert_eq!(get_status(sidecar.port(), "/health", None), Some(401));
    assert_eq!(
        get_status(sidecar.port(), "/health", Some("wrong")),
        Some(401)
    );
    sidecar.stop();
}

#[test]
fn missing_executable_is_an_error() {
    let result = Sidecar::start(Path::new("does-not-exist.exe"));
    assert!(result.is_err());
}
