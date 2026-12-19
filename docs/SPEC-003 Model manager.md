# SPEC-003: AI model manager (download, resume, verify, import, switch)

Status: GO (owner approved SPEC-003 to 006 in the PM chat, 20 Dec 2026; this is the first to build). Coding chat: Project Senior Full-Stack Dev. CI checks: Dev Ops chat.

## Main goal

Build the real AI model manager in the Tauri core so the first-run setup and Settings can download, verify, import, switch and repair the AI model, replacing the simulated flows in the prototype. It must deliver what the prototype only simulates: resume with checksum (Q74) and the failure path with Try again (Q79).

## Details

- **Languages:** Rust (download, hashing, file handling, state machine, `llama-server` restart); TypeScript (wire the existing prototype screens to the real commands, no redesign).
- **Requirements covered:** FR-02 to FR-08 and FR-11 (download button rules). Q10 (model hosting), Q73 to Q80 (Refinement Items Document, group D).
- **UI baseline:** the frozen prototype and `docs/Copy deck v0 (frozen).md`. Wording is "AI model" everywhere. No UI redesign. Any UI change needs owner approval.
- **Models (PRD 15):** Quick (Qwen2.5-Coder-1.5B-Instruct, about 1.0 to 1.1 GB), Balanced default (Qwen3-4B-Instruct-2507, about 2.5 GB), Best quality (Qwen3.5 9B, about 5.3 GB). Exact GGUF file names, sources and SHA-256 are pinned in the repo and need the owner's decision (Q10: Hugging Face direct links with pinned SHA-256 published in the repo). Until pinned, use a small test file and the stub.
- **Download (FR-04):** resumable (HTTP range), progress, pause and resume, verifies the pinned SHA-256 after download, respects system proxy settings, never two downloads at once. A restart during a download keeps the partial file and resumes it, then verifies the checksum (Q74). A bad checksum shows "The file looks damaged" with Download again.
- **Import (FR-05):** user picks a file; verify against the known list; an unknown file shows the warning and may be used only after the self-test passes. Cancel stops the check and returns to the AI model step.
- **Self-test (FR-06):** one short prompt through `llama-server` before declaring the AI model ready.
- **Switch (FR-07, Q79, Q80):** switching never deletes artifacts. Start the new server, health-check it, then swap and stop the old one; no restart. If the download or the self-test fails, keep the old AI model and show Try again.
- **Repair (FR-08, Q73, Q75, Q78):** missing or damaged AI model never falls back silently to another one; Fix offers Download again or Use a file I already have. Ask before a repair download above about 100 MB, with the size shown (Q73). Show the last repair time in Settings (Q75). Delete an unused model only with a confirmation, never the one in use or the only one (Q78).
- **Machine check (FR-03):** read RAM, GPU/VRAM and free disk; the "Recommended for your computer" badge; thresholds come from the benchmark (Q7), so use the PRD proposed values for now and keep them as constants.
- **Folder rules (FR-11):** Download is disabled while free space is below the model size plus about 10 %. Models go under `D:\Project Agent\Qaebo\data\models` by default. Folder checks are SPEC-004.
- **Network:** the only outbound connection in v0 is the model download. No telemetry. Sidecar stays loopback only.
- **Storage rule:** every file stays under `D:\Project Agent\Qaebo` (Rust toolchain in `D:\Rust` is the only exception).
- **Downloads of real models need the owner's explicit approval** (file name, source, size). Not granted in this spec.

Skills/plugins: ponytail:ponytail; superpowers:test-driven-development; agent-skills:security-and-hardening; agent-skills:debugging-and-error-recovery; agent-skills:incremental-implementation.

Language: Rust, TypeScript.

## Expected output

1. Rust model manager module with typed IPC commands: list, check machine, start download, pause, resume, verify, import, self-test, switch, repair, delete.
2. State machine for download, verify, self-test and switch, with the failure and resume paths tested.
3. Prototype screens wired to the real commands, no visual change.
4. A pinned model list file in the repo with file names, sources and SHA-256 (values supplied by the owner).
5. Unit and integration tests, including fault injection (kill mid-download, disk full, corrupt file, unknown file).
6. Result note in `docs/` listing what was tested, with a small test GGUF if the owner approves a download.

## Definition of done

- A download interrupted by kill or restart resumes and passes the checksum (Q74).
- A wrong checksum shows "The file looks damaged" and never marks the model ready.
- A failed switch keeps the old AI model and shows Try again (Q79).
- Importing a known file passes; an unknown file warns and needs the self-test.
- Only one download runs at a time; pause and resume work.
- No outbound connection other than the pinned model download; sidecar stays on loopback.
- All user-facing text matches the frozen Copy deck.
- `cargo test`, clippy and UI tests green locally and in CI.

## Out of scope

- Real GGUF downloads until the owner approves each file.
- Benchmark harness and final thresholds (separate spec).
- LM Studio and Ollama provider path (v0.2).
- Dictation model download (separate spec).
- GPU (Vulkan or CUDA) build (question 8, M1 evaluation).
- Auto-update and signing (v0.2, Q9).
