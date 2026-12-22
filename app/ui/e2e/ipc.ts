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
  /** A test-data note, or the refusal wording with the "refused" error. */
  note?: string | null;
  /** Extension of a generated script. */
  ext?: string | null;
}

export interface IpcOptions {
  /** `folder_check` answer for any path. */
  folderIssue?: 'system_folder' | 'read_only' | 'bad_name' | null;
  /** `chat_poll` answers in order; after the last one the reply keeps running until Stop. */
  polls?: Poll[];
  /** Like `polls`, one script per reply: the first reply uses the first, the second the second, and so on (the last repeats). */
  scripts?: Poll[][];
  /** `chat_send` fails with this error, like a refused request. */
  sendError?: string;
  /** `tool_open` answer (default "opened"). */
  toolResult?: 'opened' | 'not_installed';
  /** `tool_open`, `tool_website` and `note_open` fail with this code. */
  openError?: string;
  /** What the Browse button returns. */
  pickedFolder?: string;
  /** The model is installed and the setup screens are skipped (default). Set `setup: true` to see the first run. */
  installed?: boolean;
  setup?: boolean;
}

declare global {
  interface Window {
    /** `storage` is what `storage_status` says; anything but `ready` makes every save fail with that code. */
    __ipc: { calls: { command: string; args: unknown }[]; storage: string; notes: { id: number; body: string }[] };
  }
}

export async function mockIpc(page: Page, options: IpcOptions = {}): Promise<void> {
  await page.addInitScript((opt) => {
    if (!opt.setup) localStorage.setItem('qaebo-proto-onboarding', '{"done":true}');
    const calls: { command: string; args: unknown }[] = [];
    const notes: { id: number; body: string }[] = [];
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
    const state = { calls, storage: 'ready', notes };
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
      note_list: () => notes.map((n) => ({ ...n })),
      note_save: (args) => {
        saveOk();
        // A copy, as real IPC serialises: the app must not share the object.
        const note = { ...(args.note as { id: number; body: string }) };
        const at = notes.findIndex((n) => n.id === note.id);
        if (at < 0) notes.push(note);
        else notes[at] = note;
        return null;
      },
      tool_open: () => {
        if (opt.openError) throw opt.openError;
        return opt.toolResult ?? 'opened';
      },
      tool_website: () => {
        if (opt.openError) throw opt.openError;
        return null;
      },
      note_open: () => {
        if (opt.openError) throw opt.openError;
        return null;
      },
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
        if (opt.sendError) throw opt.sendError;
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
    // Guided flows (SPEC-010): the same question lists and Back/Skip rules as the core, without the model.
    const chip = (key: string, text: string, chips: string[], extra: object = {}) => ({ key, text, chips, ...extra });
    const area = (placeholder: string, extra: object = {}) => ({ placeholder, single: false, ...extra });
    const defs: Record<string, { key: string; text: string; chips: string[]; area?: object; hints?: string[] }[]> = {
      urgent: [
        chip('time', 'How much time do you have?', ['1 hour', '3 hours', '1 day', 'Other']),
        chip('area', 'What does the change touch?', ['Sign-in', 'Payments', 'Data', 'Other']),
        chip('today', 'Is this going out today?', ['Yes', 'Not sure']),
      ],
      bug: [
        chip('platform', 'Which platform?', ['Web', 'Mobile', 'API', 'Database']),
        chip('layer', 'Frontend or backend?', ['Frontend', 'Backend']),
        chip('env', 'Which environment?', ['Dev', 'Test', 'UAT or Staging', 'Production']),
        chip('build', 'Which build or version?', [], { area: area('e.g. 2.4.1 build 318', { single: true }) }),
        chip('sev', 'How severe is it?', ['Critical', 'High', 'Medium', 'Low'], { hints: ['System down or data loss', 'Main feature broken', 'Feature works with a workaround', 'Minor or cosmetic'] }),
        chip('pri', 'What priority?', ['Highest', 'High', 'Medium', 'Low'], { hints: ['Fix now', 'Fix this sprint', 'Plan it', 'When time allows'] }),
        chip('steps', 'What are the test steps?', [], { area: area('One step per line', { help: 'One step per line. Ctrl+Enter for Next.' }) }),
        chip('exp', 'What did you expect?', [], { area: area('What should have happened') }),
        chip('act', 'What actually happened?', [], { area: area('What happened instead') }),
      ],
    };
    let flow: { kind: string; answers: (string | null)[]; step: number } | null = null;
    const active = () => {
      const all = defs[flow!.kind];
      return all.map((_, i) => i).filter((i) => !(flow!.kind === 'bug' && all[i].key === 'layer' && ['API', 'Database'].includes(flow!.answers[0] ?? '')));
    };
    const view = () => {
      const list = active();
      const at = list[flow!.step];
      return {
        kind: flow!.kind,
        step: Math.min(flow!.step, list.length - 1),
        total: list.length,
        question: at === undefined ? null : defs[flow!.kind][at],
        answer: at === undefined ? null : flow!.answers[at],
        ready: flow!.step >= list.length,
        summary: list.map((i) => flow!.answers[i]),
      };
    };
    Object.assign(handlers, {
      flow_start: (args: Record<string, unknown>) => {
        const request = args.request as { kind: string };
        flow = { kind: request.kind, answers: defs[request.kind].map(() => null), step: 0 };
        return view();
      },
      flow_answer: (args: Record<string, unknown>) => {
        flow!.answers[active()[flow!.step]] = (args.value as string | null) ?? null;
        flow!.step++;
        return view();
      },
      flow_back: () => ((flow!.step = Math.max(0, flow!.step - 1)), view()),
      flow_cancel: () => ((flow = null), null),
      flow_finish: () => {
        pollIndex = 0;
        sends++;
        stopped = false;
        return 1;
      },
    });
    window.__ipc = state;
    (window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
      invoke: async (command: string, args: Record<string, unknown> = {}) => {
        calls.push({ command, args });
        return handlers[command]?.(args) ?? null;
      },
    };
  }, options);
}
