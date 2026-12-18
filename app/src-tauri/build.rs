fn main() {
    // Each app command gets an allow-<name> permission, so capabilities must list it explicitly.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "sidecar_start",
            "sidecar_health",
            "sidecar_stop",
            "set_window_layout",
            "cancel_setup",
        ]),
    ))
    .expect("failed to run tauri-build");
}
