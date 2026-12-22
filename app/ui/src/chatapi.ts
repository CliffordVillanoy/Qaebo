// Typed calls to the chat engine (SPEC-006). Desktop app only: in a plain browser `available` is false
// and the chat keeps its canned prototype replies.

import { tauriInvoke, type Result } from './modelapi.js';
import type { Mode } from './copy.js';

export interface Turn {
  role: 'user' | 'assistant';
  text: string;
}
/** Id of a frozen error entry. */
export type ChatErrorId = 'brain' | 'format' | 'ram' | 'busy' | 'refused';
export interface Poll {
  delta: string;
  trimmed: boolean;
  end: 'done' | 'capped' | 'stopped' | null;
  error: ChatErrorId | null;
  /** Artifacts category when the reply is a validated structured result (SPEC-009); Save files it there. */
  kind: string | null;
  /** The note under a test-data result, or the refusal wording with the 'refused' error (SPEC-011). */
  note: string | null;
  /** Extension a generated script is saved with (SPEC-012). */
  ext: string | null;
}
export type Health = 'ok' | 'recovering' | 'down';

type Invoke = (command: string, args?: object) => Promise<unknown>;

export function makeChatApi(invoke: Invoke | undefined) {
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
    /** Starts a reply and returns its id. A last turn from the assistant is the part already shown (Resume). */
    send: (mode: Mode, turns: Turn[], style: string) => call<number>('chat_send', { request: { mode, style, turns } }),
    poll: (id: number) => call<Poll>('chat_poll', { id }),
    stop: (id: number) => call<null>('chat_stop', { id }),
    health: () => call<Health>('chat_health'),
    restart: () => call<null>('chat_restart'),
  };
}

export const chatApi = makeChatApi(tauriInvoke);

interface Shown {
  role: 'user' | 'qaebo' | 'divider';
  text: string;
  card?: unknown;
  ticket?: unknown;
  question?: boolean;
  summary?: unknown;
  bare?: boolean;
  analysis?: boolean;
  refused?: boolean;
  /** Handled by the app itself, such as opening a tool. */
  local?: boolean;
}

/** The messages the model should see: user text and real answers, not dividers, cards, questions or status lines. */
export function turnsFrom(msgs: Shown[]): Turn[] {
  const turns: Turn[] = [];
  for (const m of msgs) {
    if (m.role === 'user') {
      if (!m.refused && !m.local) turns.push({ role: 'user', text: m.text }); // a refused or app-handled request is never sent
    } else if (m.role === 'qaebo' && m.text && !m.card && !m.ticket && !m.question && !m.summary && !m.bare && !m.analysis) turns.push({ role: 'assistant', text: m.text });
  }
  return turns;
}
