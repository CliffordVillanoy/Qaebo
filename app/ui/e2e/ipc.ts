// A fake Tauri IPC for the browser: `window.__TAURI_INTERNALS__.invoke` answers from scripted data, so no
// Tauri build and no model is needed. Settings are plain JSON because the script runs inside the page.
import type { Page } from '@playwright/test';

export interface Poll {
  delta: string;
  trimmed: boolean;
  end: 'done' | 'capped' | 'stopped' | null;
  error: string | null;
  /** Artifacts category of a structured result; the core sends it on every poll of such a reply. */
  kind?: string | null;
}

export interface IpcOptions {
  /** `folder_check` answer for any path. */
  folderIssue?: 'system_folder' | 'read_only' | 'bad_name' | null;
  /** `chat_poll` answers in order; after the last one the reply keeps running until Stop. */
  polls?: Poll[];
  /** Like `polls`, one script per reply: the first reply uses the first, the second the second, and so on (the last repeats). */
  scripts?: Poll[][];
  /** What the Browse button returns. */
  pickedFolder?: string;
  /** The model is installed and the setup screens are skipped (default). Set `setup: true` to see the first run. */
  installed?: boolean;
  setup?: boolean;
}

declare global {
  interface Window {
    /** `storage` is what `storage_status` says; anything but `ready` makes every save fail with that code. */
    __ipc: { calls: { command: string; args: unknown }[]; storage: string };
  }
}

export async function mockIpc(page: Page, options: IpcOptions = {}): Promise<void> {
  await page.addInitScript((opt) => {
    if (!opt.setup) localStorage.setItem('qaebo-proto-onboarding', '{"done":true}');
    const calls: { command: string; args: unknown }[] = [];
    const notes: unknown[] = [];
    const tasks: unknown[] = [];
    const chats: unknown[] = [];
    let pollIndex = 0;
    let stopped = false;
    let sends = 0;
    let downloaded = false;
    const folder = (issue: string | null) => ({ path: 'C:\\Users\\Test\\Documents\\Qaebo', issue, cloud: null, free_bytes: 200 * 2 ** 30 });
    const models = ['quick', 'balanced', 'best'].map((id) => ({
      id,
      name: id,
      model: id,
      size_bytes: 2 ** 30,
      installed: !!opt.installed && id === 'balanced',
      active: !!opt.installed && id === 'balanced',
      placeholder: false,
      meets_minimum: true,
      recommended: id === 'balanced',
      download_allowed: true,
    }));
    const state = { calls, storage: 'ready' };
    const saveOk = () => {
      if (state.storage !== 'ready') throw state.storage;
    };
    const handlers: Record<string, (args: Record<string, unknown>) => unknown> = {
      model_list: () => models,
      model_status: () => {
        const ready = !!opt.installed || downloaded;
        return {
          phase: ready ? 'ready' : 'idle',
          failure: null,
          model_id: null,
          received: ready ? 1 : 0,
          total: 1,
          active: ready ? 'balanced' : null,
          installed: ready ? ['balanced'] : [],
          last_repair_unix: null,
        };
      },
      model_download_start: () => ((downloaded = true), null),
      model_switch: () => null,
      folder_pick: () => opt.pickedFolder ?? null,
      model_check: () => [],
      model_self_test: () => true,
      folder_check: () => folder(opt.folderIssue ?? null),
      folder_default: () => folder(null),
      folder_use: (args) => String(args.path),
      storage_status: () => state.storage,
      note_list: () => notes,
      note_save: (args) => (saveOk(), notes.push(args.note), null),
      task_list: () => tasks,
      task_save: (args) => (saveOk(), tasks.push(args.task), null),
      artifact_list: () => [],
      artifact_save: () => (saveOk(), null),
      chat_list: () => chats,
      chat_save: (args) => (saveOk(), chats.push(args.chat), chats.length),
      setting_all: () => ({}),
      setting_set: () => null,
      chat_health: () => 'ok',
      chat_send: () => {
        pollIndex = 0;
        sends++;
        stopped = false;
        return 1;
      },
      chat_poll: () => {
        if (stopped) return { delta: '', trimmed: false, end: 'stopped', error: null };
        const scripts = opt.scripts ?? [opt.polls ?? [{ delta: '', trimmed: false, end: 'done', error: null }]];
        const polls = scripts[Math.min(sends, scripts.length) - 1];
        // Past the script: a reply that is still running (no text, no end) until Stop.
        return polls[pollIndex++] ?? { delta: '', trimmed: false, end: null, error: null };
      },
      chat_stop: () => ((stopped = true), null),
    };
    window.__ipc = state;
    (window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
      invoke: async (command: string, args: Record<string, unknown> = {}) => {
        calls.push({ command, args });
        return handlers[command]?.(args) ?? null;
      },
    };
  }, options);
}
