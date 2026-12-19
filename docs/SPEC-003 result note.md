# SPEC-003 result note: AI model manager

Date: 19 Dec 2026. Coding chat: Senior Full-Stack Dev. Status: built and tested; owner items open (below). Nothing committed yet (Dev Ops commits on the owner's word).

## What was built (Rust, `app/src-tauri/src`)

| Module | Does | Spec |
|---|---|---|
| `models.rs`, `models.json` | Pinned model list (Quick, Balanced, Best quality), models folder `D:\Project Agent\Qaebo\data\models`, JSON index (installed, active, last repair time). **All three entries are placeholders** (name, URL, hash flagged `placeholder: true`); no hash was invented. | FR-02, Q10, Q75 |
| `download.rs` | Resumable HTTP range download, `.part` file kept on kill or restart, SHA-256 check, pause and resume, one download at a time, system proxy. Bad checksum gives `Damaged` and deletes the file; it is never marked ready. | FR-04, Q74 |
| `machine.rs` | RAM, free disk, GPU memory (DXGI, `windows` crate, no PowerShell). PRD thresholds as constants. Recommended badge logic. Download allowed only with model size plus 10 % free. | FR-03, FR-11 |
| `manager.rs` | Import (known file installs; unknown file needs the self-test and is removed if it fails; cancel leaves nothing), switch (start new server, health check, self-test, then stop the old one; on any failure the old model keeps running), repair check (missing or damaged, no silent fallback), repair confirmation above 100 MB, last repair time stored, delete (never the model in use, never the only one). | FR-05 to FR-08, Q73, Q75, Q78, Q79 |
| `sidecar.rs`, `bin/llama_stub.rs` | Server starts with `-m model`, exits early if the model cannot load, self-test is one chat request. Stub extended for these paths. | FR-06 |
| `model_commands.rs` | 17 IPC commands: list, machine check, status, download start, pause, resume, repair download, check, record repair, import, import cancel, accept unknown, discard unknown, switch, self-test, delete, and `model_pick_file` (native open-file dialog, .gguf only). Progress is read by polling, so no event permission. Each command has its own permission; the dialog plugin's own commands are **not** granted (0 `dialog:` entries in the capability file); everything else stays denied. | Expected output 1 |

Network: the only outbound code is the downloader (`reqwest`, blocking, native TLS, system proxy). The webview CSP is unchanged. The sidecar stays on 127.0.0.1.

## UI wiring (no visual change, no new strings, existing screens only)

Real commands when the desktop app is running; the prototype simulation keeps running for model downloads and the sample repair while the models are placeholders or nothing is installed:
- **First-run AI model step:** the "Recommended" badge, its description line and the slower-device warning now follow the machine check (RAM, GPU memory). Until the check loads, or in a browser, the prototype values apply. Strings used already exist in the Copy deck ("Recommended for your PC", "Good for most work").
- **First-run download step:** start, progress by polling, pause and resume, check (self-test through switch), failure cards.
- **"I already have a file…" (first run) and "Use a file I already have" (Change AI model, Fix):** native file dialog, import, known-list check, the existing "This file is not on the known list" warning (now shows the real file name), and use only after the self-test passes. Cancel stops the import.
- **Change AI model dialog:** download, pause and resume, switch with self-test, failure cards, installed and active models read from the manager once something is installed.
- **Settings > Repair:** once models are installed, the AI model check is real: nothing wrong gives "No problems found" and records the repair time; a missing or damaged model gives "One thing needs you" and "Download again" opens the Fix dialog (shows the size and asks first, Q73). It never switches to another model by itself.
- Failures reuse existing Copy deck cards: "The file looks damaged" (Download again), "Can not reach the download server" (Use a file I already have, Try again), "Could not save".
- New helper `modelapi.ts` with typed calls and tests.

## Test results

- `cargo test`: **38 passed, 0 failed** (16 unit, 6 downloader, 12 manager, 4 sidecar). `cargo fmt --check` clean. `cargo clippy --all-targets -D warnings` clean.
- UI tests (`npm test` in `app/ui`): **21 passed, 0 failed.** All built JS files pass `node --check`.
- Fault injection, all passing: connection cut mid-download then resume from the part file with a Range request (a new Downloader stands in for an app restart); wrong checksum; server ignoring Range; unreachable server; disk full while writing; broken read; one download at a time with pause then resume; corrupt model file (server exits at start); model that fails the self-test; unknown file; cancelled import; missing and damaged model found by the repair check.
- Switch failure paths keep the old model running and answering (tests assert the old server is still healthy).
- App check: the final debug build compiles with the new permissions and the dialog plugin, starts, and stays running. The first-run window appears at 504 x 202 as before.

## New crates (permissive licences only)

Direct additions: `reqwest` 0.13.5 (MIT OR Apache-2.0; features blocking, native-tls, system-proxy; used only in `download.rs`), `sha2` 0.11.3 (MIT OR Apache-2.0), `sysinfo` 0.38.4 (MIT), `windows` 0.101.0 (MIT OR Apache-2.0; only Win32_Graphics_Dxgi), `tauri-plugin-dialog` 2.9.0 (Apache-2.0 OR MIT; brings `tauri-plugin-fs` 2.8.0, Apache-2.0 OR MIT, and `rfd` 0.18.0, MIT).
Lock file: **37 crates added in total** since the last commit, all permissive: 21 MIT OR Apache-2.0, 5 MIT, 4 MIT/Apache-2.0, 4 Apache-2.0 OR MIT, 2 Zlib OR Apache-2.0 OR MIT, 1 Apache-2.0. Full list: `app/spike/new-crates.txt`.
`cargo audit` (advisory database of 19 Dec 2026, 469 crates): **0 vulnerabilities.** 3 "unmaintained" warnings: `zbus_names`, `zvariant`, `zvariant_derive`. They are Linux-only D-Bus crates from the notification plugin (added with the spike), not in the Windows build and not from this spec.

## Open points and items I could not click through

Owner or Brainstorm:
1. **Real model files.** `models.json` holds placeholders. Starting a download of a placeholder returns `not_pinned` and the screens fall back to the simulation, so setup stays usable. Owner/Brainstorm must supply real file names, URLs, sizes and SHA-256 (Q10).
2. **Self-test and switch with a real model are not verified.** All self-test and switch tests use the stub. The real `llama-server` was started without a model earlier (SPEC-001 step 6). Needs an owner-approved small test GGUF (name, source, size).
3. **Copy deck gap (Q79).** There is no wording for "the switch or self-test failed, old AI model kept, Try again". I reuse "The file looks damaged" (button: Download again). Not edited in the frozen deck; open for Brainstorm and the owner.
4. **No existing screen for two spec items.** The prototype has no place to show the **last repair time** (Q75; the time is stored and returned by `model_status`) and no screen to **delete an unused model** (Q78; `model_delete` is built and tested). Adding either needs a new UI element and wording, so it is left for the owner and UI/UX.

Technical:
5. **Downloader stall limit.** Blocking `reqwest` has no per-read timeout. TCP keep-alive catches dead connections, but a connection that stays open and silent delays pause until data arrives or it closes. Marked `shortcut:` in `download.rs`; the upgrade path is the async client.
6. **Folder space and Download disabled rule** in the first-run folder step still use the simulated folder list until SPEC-004. The backend already enforces model size plus 10 % free space (`not_enough_space`).
7. **Not clicked through in the running app.** The new screens and flows were checked by tests, `node --check`, the build and a start check, but I did not click through them: (a) real download progress, pause, resume and failure cards (no real file is pinned, so the screens use the simulation); (b) the native file dialog and the import flow, including the unknown-file warning; (c) Settings Repair with a real installed model; (d) the machine-check badge on a weaker computer (this PC's check gives Balanced). A second `Qaebo.exe` window from another chat also took my clicks earlier.
8. **Files changed outside the new modules:** `lib.rs`, `build.rs`, `capabilities/default.json`, `Cargo.toml`, `Cargo.lock`, `sidecar.rs`, `bin/llama_stub.rs`, `tests/sidecar.rs` (cargo fmt only), `onboarding.ts`, `chat.ts`, `brain.ts`. Everything under `D:\Project Agent\Qaebo` (Rust and the audit tool stay in `D:\Rust`).
