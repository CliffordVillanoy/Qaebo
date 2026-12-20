# SPEC-007: Bundle llama-server into the app and the release build

Status: APPROVED to send by the owner (PM chat, 20 Dec 2026: "send spec 007 to dev chat"). Coding chat: Project Senior Full-Stack Dev (app side). CI side (fetch, hash check, release job) belongs to Project Dev Ops and goes through PM. Depends on SPEC-001 (sidecar), SPEC-002 (CI) and SPEC-006 (chat engine).

## Main goal

Ship the pinned `llama-server` (llama.cpp release b13468, CPU build, MIT) inside the installer and the portable zip, so the installed app finds and starts it without anything under `tools\`, and CI verifies its SHA-256 before it is packaged (Q9).

## Details

- **Languages:** Rust (find the bundled binary at run time, start it); Tauri config (bundle resources); GitHub Actions YAML (Dev Ops).
- **Pinned source:** llama.cpp tag b13468, file `llama-b13468-bin-win-cpu-x64.zip`, 27,687,061 bytes, SHA-256 `5706b68670a49b95b18ef7a4d2a35accc9c6d1ab8c3bf1829facec4979f3692c` (from the release; already matched locally, see PRD update 80/81). Repo licence MIT. The zip also contains `LICENSE-LLVM-OpenMP` (Apache 2.0 with LLVM Exceptions, `libomp.dll`).
- **App side (dev chat):**
  - Bundle `llama-server.exe` and the DLLs it needs (only what the CPU build requires, not the whole 24-file folder if some files are not needed; list what was kept and why) as app resources.
  - At run time resolve the server path from the app's resource folder. In development keep the existing `tools\llama\bin` path as a fallback. The path logic must not read anything outside the install folder.
  - Bundled server stays loopback only, token in `LLAMA_API_KEY`, no model argument until SPEC-003 starts one (unchanged behaviour).
  - If the binary is missing or fails to start, show the existing error entry, never a blank screen.
- **CI side (Dev Ops, sent by PM after the app side plan is approved):**
  - Release job downloads the pinned zip from the official llama.cpp GitHub release, verifies the SHA-256 above, and fails the job on any mismatch. Cache the verified zip to save free-tier minutes.
  - Licence notices: add MIT (llama.cpp) and Apache 2.0 with LLVM Exceptions (OpenMP) to the third-party notices and the SBOM.
  - Installer size: report the installer and zip size after bundling. The PRD 5.3 target is about 50 MB for the installer; the release asset cap in SPEC-002 still applies. If the size is above the target, report it to PM, do not drop files silently.
- **Smoke test:** after the build, a scripted check starts the packaged app (or just the packaged `llama-server.exe`) in a clean folder, confirms `/health`, confirms 127.0.0.1 only, and stops it with no process left. Real model not needed.
- **Models:** not bundled. Real GGUF files stay a download (SPEC-003) and need the owner's approval of the exact file.
- **Storage rule:** all files stay under `D:\Project Agent\Qaebo`; Rust in `D:\Rust` is the only exception. No new crate without PM OK.

Skills/plugins: ponytail:ponytail; superpowers:test-driven-development; agent-skills:ci-cd-and-automation; agent-skills:security-and-hardening; agent-skills:incremental-implementation.

Language: Rust, YAML, TypeScript only if the error card needs wiring.

## Expected output

1. Tauri bundle config and Rust path resolution for the bundled `llama-server`, with the dev fallback.
2. A CI step (Dev Ops) that downloads, verifies and caches the pinned zip, and fails on a hash mismatch.
3. Updated licence notices and SBOM entries.
4. A smoke test for the packaged binary (health, loopback only, clean stop).
5. A short result note in `docs/` with the list of bundled files, final installer and zip sizes, and what was not verified.

## Definition of done

- The built installer and portable zip contain `llama-server.exe` and its needed DLLs; the app starts the server from the install folder.
- A wrong hash makes the CI job fail (shown by a deliberate test with a bad value).
- Notices list llama.cpp (MIT) and OpenMP (Apache 2.0 with LLVM Exceptions).
- Smoke test passes: `/health` ok, only 127.0.0.1, no process left after stop.
- Sizes are reported against the 50 MB target.
- `cargo test`, clippy and UI tests green locally and in CI (Linux and Windows jobs).

## Out of scope

- Real model download or a real-model end-to-end test (needs the Q10 hashes and an approved test GGUF).
- GPU builds, Vulkan or CUDA variants, performance tuning.
- Code signing and SmartScreen (Q9, after release).
- Auto-update of `llama-server`.
- TypeScript lint, Playwright E2E, policy corpus (separate CI item).
