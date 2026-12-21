// Restart and Repair screens (wireframe R1-R6). Sample content: the real checks come from the installer manifest.
import { h, icon } from './dom.js';

export type StepState = 'ok' | 'fix' | 'bad' | 'run' | 'wait';
export type RepairKind = 'fixed' | 'none' | 'needs';

const CHECKS = [
  { title: 'Installation files', doing: 'Checking files', done: 'Checked 214 files' },
  { title: 'AI models', doing: 'Checking Qwen3-4B-Instruct-2507', done: 'Checked' },
  { title: 'Speech recognition', doing: 'Checking speech files', done: 'Checked' },
  { title: 'Saved data', doing: 'Checking saved data', done: 'Checked' },
];
export const CHECK_COUNT = CHECKS.length;

const note = (t: string) => h('div', { class: 'mt-note' }, icon('circle-help'), t);
const step = (state: StepState, title: string, desc: string) =>
  h(
    'div',
    { class: `mt-step ${state}` },
    h('div', { class: 'mt-tx' }, h('b', {}, title), h('span', {}, desc)),
    h('span', { class: 'mt-dot', 'aria-hidden': 'true' }, state === 'ok' || state === 'fix' ? icon('check') : state === 'bad' ? '!' : ''),
  );

/** R1: shown while Qaebo restarts. Idle only; no buttons. */
export function buildRestartScreen(): HTMLElement {
  return h(
    'div',
    { class: 'mt-restart', role: 'status' },
    h('div', { class: 'mt-restart-in' }, h('h2', {}, 'Restarting Qaebo'), h('p', {}, 'Your chats and files stay.'), h('div', { class: 'mt-bar ind' }, h('i'))),
  );
}

/** R2: the busy dialog. Keep working is a plain text button. */
export function buildBusy(kind: 'restart' | 'repair', answer: boolean, shift: boolean, keep: () => void, go: () => void): HTMLElement {
  const word = kind === 'restart' ? 'Restart' : 'Repair';
  const body =
    answer && shift
      ? `${word} anyway? This stops the current answer. Your work shift keeps running. Your chats and files stay.`
      : shift
        ? `${word} anyway? Your work shift keeps running. Your chats and files stay.`
        : `${word} anyway? This stops the current answer. Your chats and files stay.`;
  return h(
    'div',
    { class: 'dlg' },
    h('h2', {}, shift && !answer ? 'Your work shift is running' : 'Qaebo is still working'),
    h('p', {}, body),
    h('div', { class: 'dlg-actions' }, h('button', { class: 'btn ghost', type: 'button', onclick: keep }, 'Keep working'), h('button', { class: 'btn primary', type: 'button', onclick: go }, word)),
  );
}

/** R3: `done` checks finished, the next one running. */
export function buildRepairProgress(done: number): HTMLElement {
  return h(
    'div',
    { class: 'dlg mt-dlg', 'aria-live': 'polite' },
    h('h2', {}, 'Repairing Qaebo'),
    h('p', {}, 'Keep Qaebo open until this finishes.'),
    h('div', { class: 'mt-steps' }, ...CHECKS.map((c, i) => (i < done ? step('ok', c.title, c.done) : i === done ? step('run', c.title, c.doing) : step('wait', c.title, 'Waiting')))),
    h('div', { class: 'mt-bar' }, h('i', { style: `width:${Math.round((done / CHECKS.length) * 100 + 8)}%` })),
    note('Repair never deletes your chats, notes, tasks or artifacts.'),
  );
}

/** R4 and R5: the result. */
export function buildRepairResult(kind: RepairKind, close: () => void, again: () => void): HTMLElement {
  const rows =
    kind === 'fixed'
      ? [
          step('ok', CHECKS[0].title, CHECKS[0].done),
          step('fix', CHECKS[1].title, 'Replaced one damaged file'),
          step('ok', CHECKS[2].title, 'Checked'),
          step('fix', CHECKS[3].title, 'Rebuilt the search index'),
        ]
      : kind === 'needs'
        ? [
            step('ok', CHECKS[0].title, CHECKS[0].done),
            step('bad', CHECKS[1].title, 'Qwen3-4B-Instruct-2507 looks damaged.'),
            step('ok', CHECKS[2].title, 'Checked'),
            step('ok', CHECKS[3].title, 'Checked'),
          ]
        : CHECKS.map((c) => step('ok', c.title, c.done));
  const title = kind === 'needs' ? 'One thing needs you' : kind === 'fixed' ? 'Repair finished' : 'No problems found';
  const sum = kind === 'needs' ? 'Repair could not fix the AI model.' : kind === 'fixed' ? 'Fixed 2 things. Everything else was fine.' : 'Everything is working as it should.';
  return h(
    'div',
    { class: 'dlg mt-dlg' },
    h('h2', {}, title),
    h('div', { class: 'mt-sum' + (kind === 'needs' ? ' warn' : '') }, icon(kind === 'needs' ? 'circle-help' : 'check'), h('b', {}, sum)),
    h('div', { class: 'mt-steps' }, ...rows),
    note('Your chats, notes, tasks and artifacts were not changed.'),
    h(
      'div',
      { class: 'dlg-actions' },
      ...(kind === 'needs'
        ? [h('button', { class: 'btn ghost', type: 'button', onclick: close }, 'Close'), h('button', { class: 'btn primary', type: 'button', onclick: again }, 'Download again')]
        : [h('button', { class: 'btn primary', type: 'button', onclick: close }, 'Done')]),
    ),
  );
}
