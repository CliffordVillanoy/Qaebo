# SPEC-007 plan: Bundle llama-server (app side)

Status: plan for PM review. No code written. Branch will be `spec-007-bundle-llama` off main a55c513 in my checkout once approved.

## Which of the 24 files are kept (tested, not guessed)

I copied `tools\llama\bin` three times under `work\bundle-test` and started `llama-server.exe` on loopback from each copy:

| Test | Result |
|---|---|
| all 24 files | starts |
| without `ggml-rpc.dll` | starts |
| without `ggml-rpc.dll` and `mtmd.dll` | fails to load (missing library) |
| without `ggml-rpc.dll` and `libomp.dll` | fails to load (missing library) |

Decision: **bundle 23 files, drop `ggml-rpc.dll`** (248 KB, the remote-procedure backend: network feature the app never uses, a surface to avoid).
- Keep `llama-server.exe`, `llama.dll`, `llama-common.dll`, `llama-server-impl.dll`, `ggml.dll`, `ggml-base.dll`, `mtmd.dll`, `libomp.dll`: the server does not start without them (mtmd and libomp tested; the rest are the server's own parts).
- Keep all 13 `ggml-cpu-*.dll` (about 22 MB unpacked): ggml picks the fastest one for the user's CPU at run time. Dropping variants makes some CPUs slower for a size saving the 50 MB target does not need. Revisit in the benchmark spec. Not tested with a real model (Q10), so which variant loads is not verified.
- Keep `LICENSE-LLVM-OpenMP` as a notice file next to the binaries.

Expected size: the original zip is 27.7 MB for all 24 files, so installer about 28 MB for llama plus the app (about 8 MB): about 36 MB, under the 50 MB target. Real numbers come from the first release build.

## Approach

1. **Bundle config in a separate file** `app/src-tauri/tauri.bundle.conf.json` (resources map `tools/llama/bin/<file>` to `llama/<file>`, 23 entries), used only by the release build as `tauri build --config src-tauri/tauri.bundle.conf.json`. Reason: Tauri checks resource files at build time, and `tools\` is not in git, so putting them in `tauri.conf.json` would break fmt/clippy/test builds in CI. Dev Ops adds that flag to the release job.
2. **Run-time path** (`src/sidecar_path.rs`, small pure function with tests): in the install: `<folder of app.exe>\llama\llama-server.exe`. In a debug build only: if that is missing, walk up from the exe to `tools\llama\bin\llama-server.exe` (the existing dev path). The env override `QAEBO_LLAMA_SERVER` is kept for debug builds only; release builds ignore it, so nothing outside the install folder is ever read in a release.
3. **Missing or failing binary:** no new code path: the model start fails and the existing frozen "Qaebo stopped answering" card shows (Restart), as today. One test pins that a missing path gives an error, not a panic.
4. **Smoke test:** `app/spike/smoke-llama.ps1 -Dir <folder>`: copies the folder to a clean temp folder, starts `llama-server.exe` on a free loopback port with a token, checks `/health` 200, checks `/v1/models` 401 without the token, checks every listening socket of the process is 127.0.0.1, stops it and confirms no process is left. Run it on the packaged folder (`target\release\llama`) or on an installed copy. Dev Ops calls it in the release job.
5. **Result note** `docs/SPEC-007 result note.md` with the kept list, sizes, not-verified list.

## What I need from Dev Ops (via PM, after plan approval)

- Release job: download `llama-b13468-bin-win-cpu-x64.zip` from the official release, verify SHA-256 `5706b686...3692c` (fail on mismatch, plus a deliberate bad-hash test), cache it, extract to `tools\llama\bin`, then run `tauri build --config src-tauri/tauri.bundle.conf.json` and the smoke script on the bundle.
- Notices and SBOM: llama.cpp MIT text (the zip has no LICENSE file; take it from the b13468 tag) and `LICENSE-LLVM-OpenMP`; add both to the third-party notices.
- Report installer and portable zip sizes against 50 MB.

## Cannot verify on my side

Packaged installer build with the resources (needs the release job and `tools\llama\bin` in CI), which CPU variant loads, real-model start from the bundle (Q10), size numbers, a clean Windows machine without `tools\`.
