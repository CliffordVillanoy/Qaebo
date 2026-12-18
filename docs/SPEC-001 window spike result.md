# SPEC-001 window spike result

Date: 18 Dec 2026. Machine: Windows 11, one monitor 1920x1080, scale 1.0. Build: Tauri 2.13.1 debug, unsigned.
Code: `app/src-tauri/src/spike.rs` (runs only with `QAEBO_SPIKE=1`). Evidence: `app/spike/` (scripts, logs, screenshots).

| # | Item | Result | Evidence |
|---|------|--------|----------|
| 1 | Frameless window | Pass (visual). No title bar or border drawn. Note: window style still reports caption bits and the outer rectangle is 496x489 (frame margin). | `run1-front.png`, `run2-diag2.png`, `run1.log` |
| 2 | Transparent window | Pass at window level: with the page background transparent, the desktop shows through. Not yet real: the prototype's `.stage` and panels paint opaque backgrounds. Needs a UI decision (owner, UI frozen). | `run3-transparent2.png` |
| 3 | Multi-DPI | Not testable here: one monitor at scale 1.0 only. Second monitor and mixed-DPI checks wait until after the v0 MVP. | `run1.log` (scale=1) |
| 4 | Notch placement | Pass for the top-centre rule: 480x480 logical at x=720, y=0 on 1920x1080 (computed in code, seen in screenshot). Rounded notch shape and clipping at the top edge are UI CSS, checked later. | `run2-diag2.png`, `run1.log` |
| 5 | Window-not-visible detection | Pass: minimise produces `hidden=true` (minimized=true) in the log; focus and resize events are logged. | `run4.log` |
| 6 | Windows notification detection, unsigned | Pass for delivery (retested 18 Dec, `QAEBO_SPIKE=1`). A minimised window is detected as hidden, the send returns Ok, and the "Qaebo spike" notification appears in the Windows notification centre (confirmed by the user), as does the PowerShell control toast. No popup banner appeared in screenshots for either, so the banner is not confirmed here; it likely depends on this PC's banner settings. | `toast-run.log`, `toast-1s.png`, `toast-3s.png`, `control-corner.png`, `run4.log` |
| 7 | Notification with signing | Not testable: no signing certificate. SignPath and signing are out of scope for v0 (Q9). | n/a |
| 8 | Minimum window size | Set to 456 x 480 logical (`tauri.conf.json`). Width is 440 px chat plus 8 px margin on each side (`clampTo` in `main.ts`). Height is provisional; confirm in the owner review. | `tauri.conf.json` |

## Follow-ups

- Owner: decide how the prototype paints transparent in Tauri mode (stage and panel backgrounds). UI is frozen, so this needs approval.
- Owner: confirm minimum height 480 px.
- Notification banner: delivery to the notification centre works. Check whether a popup banner appears on a device with banners on (post-MVP device check).
- Post-MVP: items 3 and 7, and the owed device and shell checks.
