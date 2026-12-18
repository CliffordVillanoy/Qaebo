//! M0 window spike (SPEC-001). Runs only when QAEBO_SPIKE=1. Results go to stderr with the prefix SPIKE.

use std::time::Duration;

use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewWindow, WindowEvent};
use tauri_plugin_notification::NotificationExt;

const ENV_SWITCH: &str = "QAEBO_SPIKE";
const NOTCH_WIDTH: f64 = 480.0;
const NOTCH_HEIGHT: f64 = 480.0;
const WATCH_INTERVAL: Duration = Duration::from_millis(500);
const WATCH_LIMIT: Duration = Duration::from_secs(120);

pub fn enabled() -> bool {
    std::env::var(ENV_SWITCH).is_ok_and(|value| value == "1")
}

/// Starts the spike: notch placement, state logging, and a hidden-window notification test.
pub fn start(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        eprintln!("SPIKE error no main window");
        return;
    };
    if let Err(error) = place_notch(&window) {
        eprintln!("SPIKE placement error {error}");
    }
    log_state(&window, "start");
    let logged = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(focused) => log_state(&logged, &format!("focused={focused}")),
        WindowEvent::Resized(_) => log_state(&logged, "resized"),
        _ => {}
    });
    watch_until_hidden(app.clone(), window);
}

/// Top centre of the primary monitor, flush with the top edge.
fn place_notch(window: &WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = window.primary_monitor()? else {
        eprintln!("SPIKE placement no primary monitor");
        return Ok(());
    };
    let scale = monitor.scale_factor();
    let area = monitor.size();
    let origin = monitor.position();
    window.set_size(LogicalSize::new(NOTCH_WIDTH, NOTCH_HEIGHT))?;
    let window_width = (NOTCH_WIDTH * scale).round() as i32;
    let x = origin.x + (area.width as i32 - window_width) / 2;
    let y = origin.y;
    window.set_position(PhysicalPosition::new(x, y))?;
    eprintln!(
        "SPIKE placement scale={scale} monitor={}x{} window_physical={window_width}x{} at={x},{y}",
        area.width,
        area.height,
        (NOTCH_HEIGHT * scale).round() as i32
    );
    Ok(())
}

fn is_hidden(window: &WebviewWindow) -> bool {
    !window.is_visible().unwrap_or(false) || window.is_minimized().unwrap_or(false)
}

fn log_state(window: &WebviewWindow, reason: &str) {
    eprintln!(
        "SPIKE state reason={reason} visible={:?} minimized={:?} focused={:?} hidden={}",
        window.is_visible(),
        window.is_minimized(),
        window.is_focused(),
        is_hidden(window)
    );
}

/// Polls until the window is hidden, then sends one notification (the shift-end case).
fn watch_until_hidden(app: AppHandle, window: WebviewWindow) {
    std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + WATCH_LIMIT;
        while std::time::Instant::now() < deadline {
            if is_hidden(&window) {
                let result = app
                    .notification()
                    .builder()
                    .title("Qaebo spike")
                    .body("Shift ended (spike test: window hidden)")
                    .show();
                match result {
                    Ok(()) => eprintln!("SPIKE notify sent while hidden"),
                    Err(error) => eprintln!("SPIKE notify error {error}"),
                }
                return;
            }
            std::thread::sleep(WATCH_INTERVAL);
        }
        eprintln!("SPIKE notify watch timed out; window never hidden");
    });
}
