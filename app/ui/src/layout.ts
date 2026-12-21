// Window size for the first-run setup card (fits the card, centred) or the normal app window. Desktop app only.
type Invoke = (command: string, args: object) => Promise<unknown>;

let current: boolean | null = null;

export function setWindowLayout(setup: boolean): void {
  if (setup === current) return;
  current = setup;
  const invoke = (window as unknown as { __TAURI_INTERNALS__?: { invoke: Invoke } }).__TAURI_INTERNALS__?.invoke;
  invoke?.('set_window_layout', { setup }).catch(() => {
    /* not running in the desktop app */
  });
}

/** Cancel on the setup card closes the app. */
export function cancelSetup(): void {
  const invoke = (window as unknown as { __TAURI_INTERNALS__?: { invoke: Invoke } }).__TAURI_INTERNALS__?.invoke;
  invoke?.('cancel_setup', {}).catch(() => {
    /* not running in the desktop app */
  });
}
