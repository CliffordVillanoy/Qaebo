// Typed calls to the storage commands (SPEC-005) and the write-through helper the screens use.
// Desktop app only: in a plain browser every call reports "unavailable" and the screens keep their sample data in memory.

import { tauriInvoke, type Result } from './modelapi.js';
import type { Artifact } from './artifacts.js';
import type { Note } from './notes.js';
import type { Task } from './tasks.js';

export interface ChatRecord {
  id?: number;
  title: string;
  when: string;
  updated?: number;
  msgs: unknown[];
}
export type StorageStatus = 'not_ready' | 'ready' | 'needs_repair' | string;

type Invoke = (command: string, args?: object) => Promise<unknown>;

export function makeStorageApi(invoke: Invoke | undefined) {
  const call = async <T>(command: string, args: object = {}): Promise<Result<T>> => {
    if (!invoke) return { ok: false, error: 'unavailable' };
    try {
      return { ok: true, value: (await invoke(command, args)) as T };
    } catch (error) {
      return { ok: false, error: String(error) };
    }
  };
  return {
    available: invoke !== undefined,
    status: () => call<StorageStatus>('storage_status'),
    /** Only after the user pressed Repair. */
    repair: () => call<string>('storage_repair', { confirmed: true }),
    artifactList: () => call<Artifact[]>('artifact_list'),
    artifactSave: (artifact: Artifact) => call<null>('artifact_save', { artifact }),
    artifactDelete: (id: number) => call<null>('artifact_delete', { id, confirmed: true }),
    noteList: () => call<Note[]>('note_list'),
    noteSave: (note: Note) => call<null>('note_save', { note }),
    noteDelete: (id: number) => call<null>('note_delete', { id, confirmed: true }),
    taskList: () => call<Task[]>('task_list'),
    taskSave: (task: Task) => call<null>('task_save', { task }),
    taskDelete: (id: number) => call<null>('task_delete', { id, confirmed: true }),
    chatList: () => call<ChatRecord[]>('chat_list'),
    chatSave: (chat: ChatRecord) => call<number>('chat_save', { chat }),
    chatRemove: (id: number) => call<null>('chat_remove', { id }),
    settingAll: () => call<Record<string, string>>('setting_all'),
    settingSet: (key: string, value: string) => call<null>('setting_set', { key, value }),
  };
}

export const storage = makeStorageApi(tauriInvoke);

let errorHandler: (code: string) => void = () => {};
/** The chat registers how a failed save is shown (the catalog "Could not save" toast, or the repair dialog). */
export const onStorageError = (fn: (code: string) => void): void => {
  errorHandler = fn;
};
const QUIET = new Set(['not_ready', 'unavailable']);
let lastShown = 0;
function report(code: string): void {
  if (QUIET.has(code) || Date.now() - lastShown < 5000) return;
  lastShown = Date.now();
  errorHandler(code);
}

/**
 * Keeps a list that a screen edits in memory in step with storage. The screens call `flush(list)` after a change;
 * records that are new or changed are saved, records that are gone are deleted (the screen has already asked the user).
 * Calls run one after another so the last state wins.
 */
export function makeSync<T extends { id: number }>(opts: { save: (r: T) => Promise<Result<unknown>>; remove: (id: number) => Promise<Result<unknown>>; clean?: (r: T) => unknown }) {
  const known = new Map<number, string>();
  const key = (r: T) => JSON.stringify(opts.clean ? opts.clean(r) : r);
  let chain: Promise<void> = Promise.resolve();
  return {
    /** The list as loaded from storage: nothing to save yet. */
    baseline(items: T[]): void {
      known.clear();
      items.forEach((r) => known.set(r.id, key(r)));
    },
    /** Whether something is not saved yet, for example after a failed save. */
    dirty(items: T[]): boolean {
      const ids = new Set(items.map((r) => r.id));
      return items.some((r) => known.get(r.id) !== key(r)) || [...known.keys()].some((id) => !ids.has(id));
    },
    /** Resolves when the saves already asked for are done. */
    settled: (): Promise<void> => chain,
    flush(items: T[]): Promise<void> {
      const snapshot = items.map((r) => [r, key(r)] as const);
      const ids = new Set(items.map((r) => r.id));
      chain = chain.then(async () => {
        for (const [r, text] of snapshot) {
          if (known.get(r.id) === text) continue;
          const res = await opts.save(r);
          if (res.ok) known.set(r.id, text);
          else report(res.error);
        }
        for (const id of [...known.keys()]) {
          if (ids.has(id)) continue;
          const res = await opts.remove(id);
          if (res.ok || res.error === 'not_found') known.delete(id);
          else report(res.error);
        }
      });
      return chain;
    },
  };
}
