// Typed calls to the tool commands (SPEC-013) and the requests they answer. Desktop app only: in a plain
// browser `available` is false and the prototype behaviour stays. Only an id goes to the core.

import { tauriInvoke, type Result } from './modelapi.js';

export type ToolId = 'vscode' | 'notepad' | 'postman' | 'browser';

export const TOOLS: Record<ToolId, { name: string; website: boolean }> = {
  vscode: { name: 'VS Code', website: true },
  notepad: { name: 'Notepad', website: false },
  postman: { name: 'Postman', website: true },
  browser: { name: 'the browser', website: false },
};

const REQUEST = /^(?:please\s+)?open\s+(?:(?:the|my)\s+)?(vs ?code|visual studio code|notepad|postman|(?:web )?browser)(?:\s+please)?[.!]?$/i;

/** The listed tool a chat message asks to open, and nothing else in the message. */
export function listedTool(text: string): ToolId | null {
  const name = REQUEST.exec(text)?.[1].toLowerCase();
  if (!name) return null;
  if (name === 'notepad' || name === 'postman') return name;
  return name.endsWith('browser') ? 'browser' : 'vscode';
}

type Invoke = (command: string, args?: object) => Promise<unknown>;

export function makeToolApi(invoke: Invoke | undefined) {
  const call = async <T>(command: string, args: object): Promise<Result<T>> => {
    if (!invoke) return { ok: false, error: 'unavailable' };
    try {
      return { ok: true, value: (await invoke(command, args)) as T };
    } catch (error) {
      return { ok: false, error: String(error) };
    }
  };
  return {
    available: invoke !== undefined,
    open: (id: ToolId) => call<'opened' | 'not_installed'>('tool_open', { id }),
    website: (id: ToolId) => call<null>('tool_website', { id }),
    openNote: (id: number) => call<null>('note_open', { id }),
  };
}

export const toolApi = makeToolApi(tauriInvoke);
