// Change brain (wireframe B0-B6). Session-only state; sizes follow the setup screen. Downloads and tests are simulated.
import { h, icon } from './dom.js';
import { isHeavy, isRecommended } from './modelapi.js';

export type BrainId = 'quick' | 'balanced' | 'best';
export interface BrainDef {
  id: BrainId;
  name: string;
  desc: string;
  size: string;
  gb: number;
  heavy?: boolean;
}
export const BRAINS: BrainDef[] = [
  { id: 'quick', name: 'Quick', desc: 'Fast on any computer', size: 'about 1 GB', gb: 1 },
  { id: 'balanced', name: 'Balanced', desc: 'Good for most work', size: 'about 2.5 GB', gb: 2.5 },
  { id: 'best', name: 'Best quality', desc: 'Needs a stronger computer', size: 'about 5 GB', gb: 5, heavy: true },
];
// A model the user brought (not on the pinned list) has no entry: show it under the generic name.
export const brainDef = (id: BrainId): BrainDef => BRAINS.find((b) => b.id === id) ?? { id, name: 'AI model', desc: '', size: '', gb: 0 };

export const brainState = {
  current: 'balanced' as BrainId,
  downloaded: new Set<BrainId>(['balanced', 'quick']),
  dl: null as null | { id: BrainId; pct: number; paused: boolean; fix: boolean },
  missing: false,
};
export const FREE_GB = 42;

const note = (t: string, warn = false) => h('div', { class: 'bn' + (warn ? ' warn' : '') }, icon('circle-help'), t);
const actions = (...kids: (Node | null)[]) => h('div', { class: 'dlg-actions' }, ...kids.filter((k): k is Node => !!k));
const btn = (label: string, cls: string, fn: () => void) => h('button', { class: 'btn ' + cls, type: 'button', onclick: fn }, label);

/** B1 and B2: pick a brain. `go` switches or starts a download; `file` opens the unknown-file check. */
export function buildChangeBrain(cancel: () => void, go: (id: BrainId) => void, file: (id: BrainId) => void): HTMLElement {
  let sel: BrainId = brainState.current;
  const root = h('div', { class: 'dlg bc-dlg' });
  const draw = () => {
    root.replaceChildren();
    const def = brainDef(sel),
      same = sel === brainState.current,
      have = brainState.downloaded.has(sel);
    const cards = BRAINS.map((b) => {
      const r = h('input', { type: 'radio', name: 'brain-pick', class: 'radio-native', value: b.id }) as HTMLInputElement;
      r.checked = b.id === sel;
      r.addEventListener('change', () => {
        sel = b.id;
        draw();
        root.querySelector<HTMLElement>(`input[value="${b.id}"]`)?.focus();
      });
      return h(
        'label',
        { class: 'bcard' },
        r,
        h('span', { class: 'bc-rd' }, h('i')),
        h(
          'span',
          { class: 'bc-tx' },
          h(
            'b',
            {},
            b.name,
            b.id === brainState.current ? h('span', { class: 'bc-tag' }, 'In use') : brainState.downloaded.has(b.id) ? h('span', { class: 'bc-tag mu' }, 'Downloaded') : null,
            isRecommended(b.id, b.id === 'balanced') ? h('span', { class: 'bc-tag good' }, 'Recommended') : null,
          ),
          h('span', {}, b.desc),
        ),
        h('span', { class: 'bc-sz' }, b.size),
      );
    });
    root.append(
      h('h2', {}, 'Change AI model'),
      h('p', {}, 'Pick the AI model Qaebo uses to answer. Your chats and artifacts stay.'),
      h('div', { class: 'bc', role: 'radiogroup', 'aria-label': 'AI model' }, ...cards),
    );
    if (!have) {
      root.append(
        ...(isHeavy(def.id, def.heavy === true) ? [note('This may run slower on this device. You can still use it.')] : []),
        h(
          'div',
          { class: 'bc-meter' },
          h('div', {}, h('span', {}, `Needs ${def.size}`), h('span', {}, `${FREE_GB} GB free on D:`)),
          h('div', { class: 'mt-bar' }, h('i', { style: `width:${Math.min(100, Math.round((def.gb / FREE_GB) * 100))}%` })),
        ),
      );
    }
    root.append(
      h(
        'div',
        { class: 'dlg-actions bc-act' },
        have ? h('span') : h('button', { class: 'lnk', type: 'button', onclick: () => file(sel) }, 'Use a file I already have'),
        h(
          'span',
          { class: 'bc-btns' },
          btn('Cancel', 'ghost', cancel),
          h(
            'button',
            {
              class: 'btn primary',
              type: 'button',
              'aria-disabled': same ? 'true' : null,
              onclick: () => {
                if (!same) go(sel);
              },
            },
            have ? `Switch to ${def.name}` : 'Download and switch',
          ),
        ),
      ),
    );
  };
  draw();
  return root;
}

/** B6 Fix: the brain in use is missing or damaged. */
export function buildFixBrain(cancel: () => void, again: () => void, file: () => void): HTMLElement {
  const def = brainDef(brainState.current);
  return h(
    'div',
    { class: 'dlg' },
    h('h2', {}, 'Fix Qaebo'),
    h('p', {}, `Download ${def.name} again, or use a file you already have. Your chats and artifacts stay.`),
    h('div', { class: 'bc-meter' }, h('div', {}, h('span', {}, `Needs ${def.size}`), h('span', {}, `${FREE_GB} GB free on D:`))),
    h(
      'div',
      { class: 'dlg-actions bc-act' },
      h('button', { class: 'lnk', type: 'button', onclick: file }, 'Use a file I already have'),
      h('span', { class: 'bc-btns' }, btn('Cancel', 'ghost', cancel), btn('Download again', 'primary', again)),
    ),
  );
}

/** B3: download progress. Rebuilt on every tick. */
export function buildDownload(pause: () => void, close: () => void): HTMLElement {
  const d = brainState.dl;
  if (!d) return h('div');
  const def = brainDef(d.id),
    done = (def.gb * d.pct) / 100,
    left = Math.max(1, Math.round(((100 - d.pct) / 100) * def.gb * 1.2));
  return h(
    'div',
    { class: 'dlg', 'aria-live': 'polite' },
    h('h2', {}, `Downloading ${def.name}`),
    h('p', {}, d.fix ? 'Qaebo downloads it again, then checks it.' : `Qaebo keeps answering with ${brainDef(brainState.current).name} until this finishes, then switches.`),
    h('div', { class: 'mt-bar' }, h('i', { style: `width:${d.pct}%` })),
    h('div', { class: 'bc-dl' }, h('span', {}, `${done.toFixed(1)} GB of ${def.gb} GB`), h('span', {}, d.paused ? 'Paused' : `About ${left} minutes left`)),
    note('If the connection drops, the download pauses and keeps its progress.'),
    actions(btn(d.paused ? 'Resume' : 'Pause', 'ghost', pause), btn('Close', 'primary', close)),
  );
}

/** B4: the one-question self-test. */
export function buildChecking(id: BrainId): HTMLElement {
  return h(
    'div',
    { class: 'dlg mt-dlg', 'aria-live': 'polite' },
    h('h2', {}, `Checking ${brainDef(id).name}`),
    h('p', {}, 'Qaebo runs one short test before it switches. This takes a few seconds.'),
    h('div', { class: 'mt-bar ind' }, h('i')),
  );
}

/** B5: a file that is not on the known list. */
export function buildUnknownFile(other: () => void, use: () => void, fileName = 'my-model-q4.gguf'): HTMLElement {
  return h(
    'div',
    { class: 'dlg' },
    h('h2', {}, 'This file is not on the known list'),
    h('p', {}, h('span', {}, 'Qaebo cannot confirm that '), h('b', {}, fileName), h('span', {}, ' is safe and complete. Only use a file from a source you trust.')),
    note('A damaged or changed model file can give wrong answers or stop working. Qaebo checks it with one short test before it uses it.', true),
    actions(btn('Choose another file', 'ghost', other), btn('Use it anyway', 'primary', use)),
  );
}
