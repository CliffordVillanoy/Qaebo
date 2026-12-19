# SPEC-002 CI result note

Status: CI green on PR #2 (merged as `ab64677`). Release workflow ran green once manually (run 50310459598); notices and release notes added afterwards, see the release row. Owner: Dev Ops chat.

## Workflows

| File | Trigger | Runner |
|---|---|---|
| `.github/workflows/ci.yml` | push to main, pull request, manual (docs, design, assets, work and `*.md` changes skip it) | ubuntu-latest |
| `.github/workflows/release.yml` | manual or tag `v*` only | windows-latest |

## Jobs

| Job | Command | When | Last green run |
|---|---|---|---|
| ui | `npm run build` then `node --test` in `app/ui` (not `npm test`: its `test/` path argument fails on Node 24) | every run | 50308406325 (PR #2) |
| rust | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` in `app/src-tauri` | every run | 50308406325 (PR #2) |
| audit | `npm audit --audit-level=high` in `app`; `cargo audit` in `app/src-tauri` | PR and manual only | 50308406325 (PR #2) |
| release / windows | audit gate, `npx tauri build --bundles nsis`, `cargo cyclonedx`, `npm sbom`, `cargo about generate about.hbs`, release notes from `git log`, `sha256sum` | manual or tag only | 50310459598 (without notices and release notes) |

Release artifact `qaebo-windows` holds: the NSIS installer (per user, unsigned), the portable zip `Qaebo_<version>_x64-portable.zip` (`Qaebo.exe`, `LICENSE`, `THIRD-PARTY-NOTICES.txt`), `THIRD-PARTY-NOTICES.txt`, `RELEASE_NOTES.md`, `sbom-npm.cdx.json`, `sbom-cargo.cdx.json` and `SHA256SUMS` (hashes of every other file, so every download has a published SHA-256). Retention 7 days. The workflow does not publish a release page (owner decision).

- **Notices:** `cargo about` reads `app/src-tauri/about.toml` (accepted licences, Windows target only) and `about.hbs`. It fails if a shipped crate uses a licence not on the list. The npm side ships no packages (the Tauri CLI is a build tool). Qaebo itself is MIT (see `LICENSE`); `Cargo.toml` has `publish = false` so cargo-about skips it.
- **Release notes:** version from `tauri.conf.json`, commit, an unsigned-installer note, and the commits since the previous `v*` tag (last 30 commits if there is no tag).

## Approval

- Owner wording relayed by the PM chat: "I approved the CI push". The owner also approved each step in the Dev Ops chat (hold lifted with "push now"; "set up the CI workflows now"; "Push branch and PR"; squash-merge of PR #2 and PR #3; "yes, add the portable zip to release.yml").
- Owner wording relayed by the PM chat for PR #4 (portable zip, squash-merged as `dffb14d`): "Yes, I approved the PR merge".

## Free-tier choices (limits checked on docs.github.com, 2026-12-18)

- Free plan: $12 of included compute (about 2,000 Linux minutes, private repos only) and 500 MB artifact and package storage; cache is a separate 10 GB per repo. Standard runners are free in public repos. Windows costs about 1.7x Linux on private repos.
- Repo is public, so minutes are not the limit; the design still holds if it goes private: Linux for every-push jobs, Windows only on manual or tag.
- `concurrency` cancels superseded runs. Rust and npm caches are on. Artifact retention is 7 days. All actions are pinned to commit SHAs. Workflow token is read-only.
- Measured: CI run 50308406325 took about 4 minutes on Linux; release run 50310459598 took about 5m40s on Windows.

## Found on the first runs

- `npm test` failed on Node 24 (path argument `test/`); CI uses `node --test` directly.
- `cargo fmt --check` failed on 6 files; formatted in `8c443aa`.
- `actions/checkout` works on this repo's SHA-256 object format.
- `cargo audit` reports 3 allowed "unmaintained" warnings; they do not fail the job.

## Not covered yet

- TypeScript lint and format (ESLint, Prettier, `tsc` strict): no config in the repo.
- Playwright E2E with mocked IPC and Tauri WebDriver: no tests yet.
- Integration with fault injection and the policy corpus in CI: not written yet.
- The installer and the portable zip are not run or smoke-tested in CI.
- Question 9 still owed: SHA-256 of the llama-server binary (b13468 CPU zip, `5706b68670a49b95b18ef7a4d2a35accc9c6d1ab8c3bf1829facec4979f3692c`) and of the models (Q10); neither is bundled or fetched in CI yet.
- Updater key: v0.2, out of scope in SPEC-002.
