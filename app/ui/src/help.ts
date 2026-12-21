// Help pane (wireframe H1-H3): flat rows, no dividers, no badges. Plain text only.
import { h, icon } from './dom.js';

const kbd = (...k: string[]) => h('span', { class: 'hp-k' }, ...k.map((x) => h('kbd', {}, x)));
const step = (ic: string | number, title: string, text: string, ex?: string) =>
  h(
    'div',
    { class: 'hp-row' },
    h('span', { class: 'hp-i' + (typeof ic === 'number' ? ' n' : '') }, typeof ic === 'number' ? String(ic) : icon(ic)),
    h('div', {}, h('b', {}, title), h('span', { class: 'hp-t' }, text), ex ? h('em', { class: 'hp-try' }, `“${ex}”`) : null),
  );
const sec = (t: string) => h('h3', { class: 'hp-sec' }, t);
const keys = (rows: [string, string[]][]) => h('div', { class: 'hp-keys' }, ...rows.flatMap(([t, k]) => [h('div', {}, t), kbd(...k)]));

export function buildHelpPane(openPrivacy: () => void): HTMLElement {
  return h(
    'div',
    { class: 'hp' },
    h('p', { class: 'hp-intro' }, 'Qaebo helps you test faster. It works on this computer, so nothing you type leaves it.'),
    sec('Get started'),
    step(1, 'Pick a mode', 'Open Menu, then Modes. Test, Plan and Note change what Qaebo writes.'),
    step(2, 'Type or speak', 'Say what you need in your own words.', 'Draft test cases for the login page'),
    step(3, 'Keep what you like', 'Save an answer to Artifacts, or copy it.'),
    sec('Modes'),
    step('flask-conical', 'Test', 'Test cases, test data and Playwright scripts.', 'Write a Playwright script that signs in'),
    step('list-checks', 'Plan', 'Analyze a requirement and plan your testing.', 'Urgent change: payment retry logic'),
    step('file-text', 'Note', 'Notes, tasks and drafts to remember.', 'Task: retest login lockout'),
    sec('Things you can ask'),
    step('list-checks', 'Urgent change', 'In Plan mode, say “urgent change”. Qaebo asks a few questions, then lists what to test first.'),
    step('bug-ticket', 'Bug ticket', 'Say “bug ticket”. Qaebo asks up to 9 questions. You can skip any of them.'),
    step('circle-help', 'Questions from Qaebo', 'Answer with a card button or type your answer in the chat box.'),
    step('code', 'Open a tool', 'Ask for VS Code, Postman or Notepad and Qaebo opens it.'),
    sec('Save and find'),
    step('artifacts', 'Artifacts', 'Open Menu, then Artifacts to find what you saved.'),
    step('recent', 'History and New chat', 'History lists past chats. Press Ctrl+N to start a new one. Undo brings the old one back.'),
    sec('Dictation'),
    step('mic', 'Speak instead of typing', 'Tap the mic, speak, then tap it again. Windows asks for microphone permission the first time. Speech is understood on this computer.'),
    sec('Focus'),
    step('timer', 'Work-shift clock', 'Menu, Focus. Set Time in, Lunch and Time out, then turn Focus on. Add up to 5 tasks. The chat stays hidden until you press Stop, then End focus shift.'),
    sec('Notch mode and moving Qaebo'),
    step('monitor', 'Notch mode', 'Settings, Notch mode keeps Qaebo at the top of the screen. Click Qaebo to open or close it.'),
    step('menu-lines', 'Move Qaebo', 'Hold and drag, or press Alt with an arrow key. Add Shift to go further. Not available in Notch mode.'),
    sec('Keyboard shortcuts'),
    keys([
      ['Send', ['Enter']],
      ['New line', ['Shift', 'Enter']],
      ['Switch mode', ['Alt', '1', '2', '3']],
      ['New chat', ['Ctrl', 'N']],
      ['Dictation', ['Ctrl', 'Shift', 'M']],
      ['Stop or close', ['Esc']],
    ]),
    sec('Privacy'),
    step('folder', 'Your data stays on this computer', 'Qaebo has no cloud AI and sends nothing you write. See what is stored and every connection Qaebo can make.'),
    h('button', { class: 'lnk hp-link', type: 'button', onclick: openPrivacy }, 'About privacy ›'),
  );
}
