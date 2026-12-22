// Typed calls to the guided flows in the core (SPEC-010). Desktop app only: in a plain browser the chat keeps the
// canned prototype flows. The reply itself is polled with the chat API (`chatApi.poll`, `chatApi.stop`).

import { tauriInvoke, type Result } from './modelapi.js';
import type { Question } from './urgent.js';

export type FlowKind = 'urgent' | 'bug';
export interface FlowView {
  kind: FlowKind;
  /** Zero-based number of the current question, and how many are asked. */
  step: number;
  total: number;
  /** Null once every question has an answer or a skip (`ready`). */
  question: Question | null;
  /** The stored answer for this step (after Back). */
  answer: string | null;
  ready: boolean;
  /** One entry per asked question for the thread line; null reads "Skipped". */
  summary: (string | null)[];
}

type Invoke = (command: string, args?: object) => Promise<unknown>;

export function makeFlowApi(invoke: Invoke | undefined) {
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
    start: (kind: FlowKind, topic: string) => call<FlowView>('flow_start', { request: { kind, topic } }),
    /** A null value is Skip. */
    answer: (value: string | null) => call<FlowView>('flow_answer', { value }),
    back: () => call<FlowView>('flow_back'),
    cancel: () => call<null>('flow_cancel'),
    /** Starts the model reply and returns its run id. Errors: "starting", "no_model", "busy". */
    finish: () => call<number>('flow_finish'),
  };
}

export const flowApi = makeFlowApi(tauriInvoke);
