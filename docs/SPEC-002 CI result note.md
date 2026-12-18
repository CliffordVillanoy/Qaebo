# SPEC-002 CI result note

Status: workflows written, not yet run on GitHub (no green run yet). Owner: Dev Ops chat.

## Workflows

| File | Trigger | Runner |
|---|---|---|
| `.github/workflows/ci.yml` | push to main, pull request, manual (docs, design, assets, work and `*.md` changes skip it) | ubuntu-latest |
| `.github/workflows/release.yml` | manual or tag `v*` only | windows-latest |

## Jobs

| Job | Command | When | Last green run |
|---|---|---|---|
| ui | `npm run build` then `node --test` in `app/ui` (not `npm test`: its `test/` path argument fails on Node 24) | every run | none yet |
| rust | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` in `app/src-tauri` | every run | none yet |
| audit | `npm audit --audit-level=high` in `app`; `cargo audit` in `app/src-tauri` | PR and manual only | none yet |
| release / windows | audit gate, `npx tauri build --bundles nsis`, `sha256sum`, `npm sbom`, `cargo cyclonedx` | manual or tag only | none yet |

Release artifact `qaebo-windows` holds: the NSIS installer (per user, unsigned), `SHA256SUMS`, `sbom-npm.cdx.json`, `sbom-cargo.cdx.json`. Retention 7 days. The workflow does not publish a release page (owner decision).

## Free-tier choices (limits checked on docs.github.com, 2026-12-18)

- Free plan: $12 of included compute (about 2,000 Linux minutes, private repos only) and 500 MB artifact and package storage; cache is a separate 10 GB per repo. Standard runners are free in public repos. Windows costs about 1.7x Linux on private repos.
- Repo is public, so minutes are not the limit; the design still holds if it goes private: Linux for every-push jobs, Windows only on manual or tag.
- `concurrency` cancels superseded runs. Rust and npm caches are on. Artifact retention is 7 days. All actions are pinned to commit SHAs. Workflow token is read-only.

## Baseline before the first run (local, Windows)

- `cargo clippy -D warnings`: pass. `cargo test`: pass (4 tests). `npm audit`: 0 vulnerabilities. `npm test` in `app/ui`: build passes on a clean clone.
- `cargo fmt --check`: **fails** in `build.rs`, `src/lib.rs`, `src/sidecar.rs`, `src/main.rs`, `src/bin/llama_stub.rs`, `tests/sidecar.rs`. The rust job stays red until the coding chat runs `cargo fmt`.

## Not covered yet

- TypeScript lint and format (ESLint, Prettier, `tsc` strict): no config in the repo.
- Playwright E2E with mocked IPC and Tauri WebDriver: no tests yet.
- Integration with fault injection, policy corpus in CI: not written yet.
- Third-party licence notices and release notes in the release job.
- The Linux `cargo` run and the Windows build are untested until the first GitHub run.
- Not checked: whether `actions/checkout` handles this repo's SHA-256 object format (the first run settles it).
