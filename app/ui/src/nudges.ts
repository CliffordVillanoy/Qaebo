// Nudge catalog (wireframe N2) and error catalog (E1-E2). Wording only; Chat decides when to show them.
import { h, icon } from './dom.js';

export type NudgeLevel = 'all' | 'default' | 'proactive'; // lowest setting that shows it
export interface Nudge {
  id: string;
  text: string;
  button?: string;
  level: NudgeLevel;
  where: string;
}

export const NUDGES: Nudge[] = [
  { id: 'slow', text: 'This may run slower on this device.', button: 'Use anyway', level: 'all', where: 'Setup, AI model choice' },
  { id: 'framework', text: 'Playwright is the supported framework for now.', level: 'all', where: 'Chat, other framework' },
  { id: 'long', text: 'That is a lot. I used the most recent part.', level: 'all', where: 'Chat, very long input' },
  { id: 'tool', text: 'VS Code is not installed.', button: 'Open official website', level: 'all', where: 'Chat, open a tool' },
  { id: 'dictdl', text: 'Dictation needs a small download.', button: 'Download', level: 'all', where: 'Chat, first mic use' },
  { id: 'modes', text: 'Tip: switch modes in the menu. Your chat stays.', button: 'Open menu', level: 'default', where: 'Chat, fits another mode' },
  { id: 'save', text: 'Save this answer to Artifacts?', button: 'Save', level: 'proactive', where: 'Under an answer' },
  { id: 'focus', text: 'Your shift starts at 9:00. Start Focus?', button: 'Start Focus', level: 'proactive', where: 'By the mascot, at Time in' },
  { id: 'tasks', text: 'You have 3 open tasks due today.', button: 'Show tasks', level: 'proactive', where: 'Chat, once a day' },
];

export type ErrKind = 'Inline' | 'Setup' | 'Banner' | 'Refusal' | 'Toast' | 'Dialog' | 'Inline hint';
export interface Err {
  id: string;
  group: string;
  title: string;
  kind: ErrKind;
  text: string;
  buttons: string[];
}

export const ERRORS: Err[] = [
  { id: 'brain', group: 'AI model and answers', title: 'Qaebo stopped answering', kind: 'Inline', text: 'Your chat is safe. Restart Qaebo to keep going.', buttons: ['Restart'] },
  { id: 'format', group: 'AI model and answers', title: 'I could not format that', kind: 'Inline', text: 'The answer came out in a shape I cannot show.', buttons: ['Try again'] },
  {
    id: 'ram',
    group: 'AI model and answers',
    title: 'Qaebo needs more free memory',
    kind: 'Setup',
    text: 'Close some other apps, or choose a lighter AI model.',
    buttons: ['Choose a lighter AI model'],
  },
  { id: 'na', group: 'AI model and answers', title: 'Not available yet.', kind: 'Toast', text: 'This feature arrives in a later version.', buttons: [] },
  { id: 'paused', group: 'Downloads and setup', title: 'Download paused at 63 %', kind: 'Setup', text: 'The connection dropped. Your progress is kept.', buttons: ['Resume'] },
  { id: 'damaged', group: 'Downloads and setup', title: 'The file looks damaged', kind: 'Setup', text: 'The download did not finish cleanly.', buttons: ['Download again'] },
  {
    id: 'server',
    group: 'Downloads and setup',
    title: 'Can not reach the download server',
    kind: 'Setup',
    text: 'Check your connection, or use a file you already have.',
    buttons: ['Use a file I already have', 'Try again'],
  },
  { id: 'wrong', group: 'Downloads and setup', title: 'Something went wrong. Qaebo is recovering.', kind: 'Banner', text: 'Your chats and files are safe.', buttons: ['Show details'] },
  { id: 'hear', group: 'Dictation and tools', title: 'Qaebo can not hear you', kind: 'Inline', text: 'Microphone access is off for Qaebo.', buttons: ['How to allow', 'Type instead'] },
  { id: 'dl', group: 'Dictation and tools', title: 'Dictation needs a small download', kind: 'Setup', text: 'It is a one-time download.', buttons: ['Download'] },
  {
    id: 'vscode',
    group: 'Dictation and tools',
    title: 'VS Code is not installed',
    kind: 'Inline',
    text: 'Qaebo can not open it. Download it only from the official website.',
    buttons: ['Open official website'],
  },
  { id: 'refuse', group: 'Dictation and tools', title: 'Qaebo can not do that', kind: 'Refusal', text: 'That could change or remove files outside Qaebo.', buttons: ['Use the safe option'] },
  { id: 'save', group: 'Saving and data', title: 'Could not save', kind: 'Toast', text: 'The folder is full or not available.', buttons: ['Choose another folder', 'Try again'] },
  {
    id: 'repair',
    group: 'Saving and data',
    title: 'Qaebo’s data needs repair',
    kind: 'Dialog',
    text: 'Some saved data could not be read. Repair keeps what it can and never touches your artifacts.',
    buttons: ['Repair', 'Not now'],
  },
  { id: 'empty', group: 'Saving and data', title: 'Empty message', kind: 'Inline hint', text: 'Type a message to send.', buttons: [] },
  { id: 'busy', group: 'Saving and data', title: 'Qaebo is busy', kind: 'Inline hint', text: 'Wait for the answer, or stop it first.', buttons: ['Stop'] },
];

/** Errors that stop Qaebo from working. A closed notch shows one line and a dot for these, only a dot for the rest. */
export const BLOCKING = new Set(['brain', 'ram', 'damaged', 'server', 'wrong', 'repair']);

/** One inline nudge: circle-help icon, one sentence, at most one button, an x to dismiss. */
export function buildNudge(n: Nudge, onButton: () => void, dismiss: () => void): HTMLElement {
  return h(
    'div',
    { class: 'nudge tip', role: 'status', 'data-nudge': n.id },
    h('span', { class: 'nudge-text' }, icon('circle-help'), n.text),
    h(
      'span',
      { class: 'nudge-actions' },
      n.button ? h('button', { class: 'btn secondary small', type: 'button', onclick: onButton }, n.button) : null,
      h('button', { class: 'icon-btn small', type: 'button', title: 'Dismiss', 'aria-label': 'Dismiss', onclick: dismiss }, icon('x')),
    ),
  );
}

/** One error card: title, message, buttons. Dialog kind is shown by Chat in its own box. */
export function buildError(e: Err, onButton: (label: string) => void, dismiss: () => void): HTMLElement {
  return h(
    'div',
    { class: 'errcard ' + e.id, role: 'alert', 'data-err': e.id },
    h(
      'div',
      { class: 'errcard-t' },
      icon('error'),
      h('b', {}, e.title),
      h('button', { class: 'icon-btn small', type: 'button', title: 'Dismiss', 'aria-label': 'Dismiss', onclick: dismiss }, icon('x')),
    ),
    h('p', {}, e.text),
    e.buttons.length
      ? h('div', { class: 'errcard-a' }, ...e.buttons.map((b, i) => h('button', { class: 'btn small ' + (i ? 'ghost' : 'secondary'), type: 'button', onclick: () => onButton(b) }, b)))
      : null,
  );
}
