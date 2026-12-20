# SPEC-007 result note: Bundle llama-server (app side)

Status: app side built on branch `spec-007-bundle-llama` (off main a55c513). Not committed. CI side (verified download, notices, release job) is Dev Ops.

## What was built

- `app/src-tauri/src/sidecar_path.rs`: resolves where `llama-server.exe` is. Install: `<folder of app.exe>\llama\llama-server.exe`. Debug builds only: `QAEBO_LLAMA_SERVER` override, then `tools\llama\bin` found by walking up from the exe. A release build ignores both, so it never reads outside its install folder. If nothing exists the install path is returned, so starting fails and the existing frozen "Qaebo stopped answering" card shows (no new string or screen). Replaces the old logic in `lib.rs` (`llama-server.exe` beside app.exe).
- `app/src-tauri/tauri.bundle.conf.json`: the 23 files as resources under `llama\`. Separate from `tauri.conf.json` on purpose: Tauri checks resource files at build time and `tools\` is not in git, so a normal build, clippy and `cargo test` (CI) must not need them.
- `app/scripts/smoke-llama.ps1` (not under `app/spike/`, which is git-ignored): copies a folder to a clean temp folder, starts the server on a free loopback port with a token, checks `/health` 200, `/v1/models` 401 without the token, all listening sockets on 127.0.0.1, and that no process is left after stop. Exit 0 pass, 1 fail.

## Files bundled (23 of 24) and why

Tested by starting `llama-server.exe` from copies of the folder: all 24 start; without `ggml-rpc.dll` starts; without `mtmd.dll` or `libomp.dll` it fails to load.
- Dropped: `ggml-rpc.dll` (remote-procedure backend, a network feature the app never uses).
- Kept, needed: `llama-server.exe`, `llama.dll`, `llama-common.dll`, `llama-server-impl.dll`, `ggml.dll`, `ggml-base.dll`, `mtmd.dll`, `libomp.dll`.
- Kept: all 13 `ggml-cpu-*.dll` variants (about 22 MB unpacked): ggml picks the fastest for the user's CPU at run time. **They stay until the benchmark spec.**
- Kept: `LICENSE-LLVM-OpenMP` (notice file).
Size of the 23 files: 49.1 MB unpacked, 19.5 MB as a plain zip (measured locally). Installer size is not measured yet.

## How to use (Dev Ops)

```
tools\llama\bin  <- extracted, hash-verified zip (b13468)
cd app
npx tauri build --config src-tauri/tauri.bundle.conf.json          # installer + portable
powershell -NoProfile -File scripts\smoke-llama.ps1 -Dir <folder with the bundled llama>   # e.g. src-tauri\target\release\llama
```
Without `--config` nothing changes (no `tools\` needed).

## Checks run

fmt, clippy -D warnings, cargo test (lib 87 incl. 5 new path tests that run on Windows only because they use Windows paths; chat 10, download 6, manager 12, sidecar 4, storage_kill 3), `tauri build --debug --no-bundle --config ...` copies exactly 23 files to `target\debug\llama` (no `ggml-rpc.dll`), smoke script PASS on that folder, smoke script FAIL (exit 1) on a folder without the server.

## Not verified

- A packaged installer or portable zip (needs the release job and `tools\llama\bin` in CI; no installer tool was downloaded here).
- Final installer/zip sizes against the 50 MB target; the estimate is below it.
- Which CPU variant loads on a given machine, and a real model start from the bundle (Q10).
- A clean Windows machine without `tools\` and the app finding the server in a real install folder (only the path logic is tested).
- The bad-hash CI test and notices/SBOM (Dev Ops).
