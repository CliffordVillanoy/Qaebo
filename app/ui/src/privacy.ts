// About privacy dialog (wireframe P1-P4): four tabs, no footer, closes with the x or Esc.
import { h, icon } from './dom.js';
import { DATA_DIR } from './paths.js';

const kv = (k: string, v: string) => h('div', { class: 'pv-kv' }, h('span', {}, k), h('b', {}, v));
const table = (head: string[], rows: string[][]) =>
  h(
    'table',
    { class: 'pv-tbl' },
    h('thead', {}, h('tr', {}, ...head.map((x) => h('th', { scope: 'col' }, x)))),
    h('tbody', {}, ...rows.map((r) => h('tr', {}, ...r.map((c, i) => (i ? h('td', {}, c) : h('th', { scope: 'row' }, c)))))),
  );
const lead = (b: string, t: string) => h('p', { class: 'pv-p' }, h('b', {}, b + ' '), t);

const TABS: [string, string, () => Node[]][] = [
  [
    'overview',
    'Overview',
    () => [
      h(
        'div',
        { class: 'pv-kvs' },
        kv('AI model', 'Runs on this computer'),
        kv('Speech recognition', 'Runs on this computer'),
        kv('Cloud services', 'None used'),
        kv('Accounts', 'None'),
        kv('Analytics and crash reports', 'None'),
        kv('Your files', `${DATA_DIR} · 1.4 GB`),
      ),
      lead('Private by construction.', 'Qaebo has no cloud AI. The model and speech recognition run here, so there is nothing to send.'),
      lead('You decide what is saved.', 'Answers are kept only when you save them. Chats stay in History until you delete them.'),
      lead('Plain logs.', 'Logs hold error codes only. They never contain what you typed or said.'),
    ],
  ],
  [
    'data',
    'Your data',
    () => [
      table(
        ['Data', 'Stored in', 'Leaves this computer', 'Kept until'],
        [
          ['Chats and messages', 'db\\qaebo.sqlite', 'Never', 'You delete the folder'],
          ['Artifacts you save', 'Artifacts\\', 'Never', 'You empty Trash'],
          ['Notes and tasks', 'Notes\\ and db', 'Never', 'You delete them'],
          ['Settings', 'db\\qaebo.sqlite', 'Never', 'You delete the folder'],
          ['AI and speech models', 'models\\', 'Never', 'You delete the folder'],
          ['Logs (error codes only)', 'logs\\', 'Never', 'You delete the folder'],
        ],
      ),
      h('p', { class: 'pv-foot' }, `Folder: ${DATA_DIR}. Settings, Storage shows the size of each part.`),
    ],
  ],
  [
    'network',
    'Network',
    () => [
      table(
        ['Connection', 'When', 'What is sent'],
        [
          ['Model download', 'Setup, or when you pick another AI model', 'A request for the model file. No personal data.'],
          ['Vendor pages', 'When you click Open official website', 'Your browser opens the official website of the software. Qaebo sends nothing.'],
          ['AI engine and speech', 'Always', 'Stays on this computer. Loopback only.'],
        ],
      ),
      h('h3', { class: 'pv-h' }, 'Check it yourself'),
      h(
        'ol',
        { class: 'pv-ol' },
        h('li', {}, 'Turn off Wi-Fi or block Qaebo in Windows Firewall.'),
        h('li', {}, 'Ask Qaebo anything.'),
        h('li', {}, 'It still answers. That shows nothing needs the internet.'),
      ),
    ],
  ],
  [
    'controls',
    'Your controls',
    () => [
      table(
        ['I want to', 'How'],
        [
          ['See what Qaebo saved', 'Menu, Artifacts. Settings, Storage shows the size.'],
          ['Remove an artifact', 'Menu, Artifacts, open it, then Delete. It waits in Trash.'],
          ['Empty Trash for good', 'Menu, Trash, then Empty Trash. This cannot be undone.'],
          ['Find the Qaebo folder', 'Settings, Storage shows where it is.'],
          ['Remove everything Qaebo saved', `Close Qaebo, then delete the Qaebo folder (${DATA_DIR}).`],
        ],
      ),
      h(
        'div',
        { class: 'nudge pv-note' },
        h(
          'span',
          { class: 'nudge-text' },
          icon('circle-help'),
          'The information you enter into Qaebo remains yours. You may remove it at any time, and Qaebo will not keep anything you have chosen to delete.',
        ),
      ),
    ],
  ],
];

export function buildPrivacy(close: () => void): HTMLElement {
  const panels = TABS.map(([id, , body]) => h('div', { class: 'pv-panel', id: `pv-${id}`, role: 'tabpanel', 'aria-labelledby': `pvt-${id}`, tabindex: '0', hidden: true }, ...body()));
  const tabs = TABS.map(([id, label]) => h('button', { class: 'pv-tab', type: 'button', role: 'tab', id: `pvt-${id}`, 'aria-controls': `pv-${id}` }, label));
  const select = (i: number, focus = false) => {
    tabs.forEach((t, j) => {
      t.setAttribute('aria-selected', String(i === j));
      t.tabIndex = i === j ? 0 : -1;
      panels[j].hidden = i !== j;
    });
    if (focus) tabs[i].focus();
  };
  tabs.forEach((t, i) => {
    t.addEventListener('click', () => select(i));
    t.addEventListener('keydown', (e) => {
      const n = e.key === 'ArrowRight' ? (i + 1) % tabs.length : e.key === 'ArrowLeft' ? (i + tabs.length - 1) % tabs.length : e.key === 'Home' ? 0 : e.key === 'End' ? tabs.length - 1 : -1;
      if (n >= 0) {
        e.preventDefault();
        select(n, true);
      }
    });
  });
  select(0);
  return h(
    'div',
    { class: 'pv' },
    h(
      'div',
      { class: 'pv-head' },
      h('div', {}, h('h2', {}, 'About privacy'), h('span', { class: 'pv-ver' }, 'Qaebo 0.1.0 · Privacy summary updated 10 Dec 2026')),
      h('button', { class: 'icon-btn close', type: 'button', title: 'Close', 'aria-label': 'Close', onclick: close }, icon('x')),
    ),
    h('div', { class: 'pv-ban' }, h('b', {}, 'Everything stays on this computer'), h('span', {}, 'Nothing you type, say or save is sent anywhere.')),
    h('div', { class: 'pv-tabs', role: 'tablist', 'aria-label': 'Privacy topics' }, ...tabs),
    h('div', { class: 'pv-body' }, ...panels),
  );
}
