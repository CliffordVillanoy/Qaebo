// Licences and third-party notices (wireframe L1-L4). Sample data: names and licences must be checked against the real SBOM before release.
import { h, icon, clear } from './dom.js';

type Group = 'app' | 'models' | 'icons';
interface Comp {
  name: string;
  desc: string;
  ver: string;
  lic: string;
  group: Group;
  used: string;
  tag?: 'In use' | 'Not downloaded';
}

const COMPS: Comp[] = [
  { name: 'Tauri', desc: 'Application shell', ver: '2.1', lic: 'MIT or Apache-2.0', group: 'app', used: 'Application window and shell' },
  { name: 'WebView2 Runtime', desc: 'Shows the Qaebo window', ver: 'Microsoft', lic: 'Microsoft licence terms', group: 'app', used: 'Showing the Qaebo window' },
  { name: 'llama.cpp (llama-server)', desc: 'Runs the AI model on this computer', ver: 'b4400', lic: 'MIT', group: 'app', used: 'Running the AI model' },
  { name: 'sherpa-onnx', desc: 'Speech to text on this computer', ver: '1.10', lic: 'Apache-2.0', group: 'app', used: 'Dictation' },
  { name: 'SQLite', desc: 'Local database for chats, tasks and settings', ver: '3.46', lic: 'Public domain', group: 'app', used: 'Saving chats, tasks and settings' },
  { name: 'Rust libraries', desc: 'Core of the app (184 packages)', ver: 'see list', lic: 'MIT, Apache-2.0 and others', group: 'app', used: 'Core of the app' },
  { name: 'JavaScript libraries', desc: 'The Qaebo interface (12 packages)', ver: 'see list', lic: 'MIT and others', group: 'app', used: 'The Qaebo interface' },
  { name: 'Qwen3-4B-Instruct-2507', desc: 'Balanced', ver: '2507', lic: 'Apache-2.0', group: 'models', used: 'Answering in Balanced', tag: 'In use' },
  { name: 'Qwen2.5-Coder-1.5B-Instruct', desc: 'Quick', ver: '1.5B', lic: 'Apache-2.0', group: 'models', used: 'Answering in Quick', tag: 'Not downloaded' },
  { name: 'Qwen3.5 9B', desc: 'Best quality', ver: '9B', lic: 'Apache-2.0', group: 'models', used: 'Answering in Best quality', tag: 'Not downloaded' },
  { name: 'SVG Repo icons', desc: 'Menu, mode, chat and action icons', ver: 'n/a', lic: 'Varies by icon', group: 'icons', used: 'Icons across the app' },
];

const TABS: [string, string, Group | null][] = [
  ['all', 'All', null],
  ['app', 'App and runtime', 'app'],
  ['models', 'AI models', 'models'],
  ['icons', 'Icons and assets', 'icons'],
];
const GROUPS: [Group, string][] = [
  ['app', 'App and runtime'],
  ['models', 'AI models'],
  ['icons', 'Icons and assets'],
];

const MIT = (who: string) =>
  `MIT License\n\nCopyright (c) ${who}\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;
const noticeText = (c: Comp) =>
  c.name.startsWith('llama.cpp')
    ? MIT('2023-2024 The ggml authors')
    : c.lic === 'MIT'
      ? MIT(c.name)
      : `${c.name}\nLicence: ${c.lic}\n\n[Sample text. The full licence text ships with this component.]`;

const norm = (s: string) => s.toLowerCase();
const matches = (c: Comp, q: string) => !q || norm(`${c.name} ${c.lic} ${c.desc}`).includes(norm(q));

export function buildLicences(close: () => void): HTMLElement {
  let tab = 0,
    query = '';
  const root = h('div', { class: 'lc' });
  const closeBtn = h('button', { class: 'icon-btn close', type: 'button', title: 'Close', 'aria-label': 'Close', onclick: close }, icon('x'));
  const head = h('div', { class: 'lc-head' }, h('div', {}, h('h2', {}, 'Licences and third-party notices'), h('span', { class: 'lc-ver' }, 'Qaebo 0.1.0')), closeBtn);

  const open = (c: Comp) => {
    clear(root);
    const text = noticeText(c);
    root.append(
      head,
      h(
        'div',
        { class: 'lc-detail' },
        h('button', { class: 'lnk lc-back', type: 'button', onclick: list }, icon('arrow-left'), 'All components'),
        h('h3', { class: 'lc-name' }, c.name),
        h(
          'div',
          { class: 'lc-meta' },
          ...[
            ['Version', c.ver],
            ['Licence', c.lic],
            ['Used for', c.used],
          ].map(([k, v]) => h('div', {}, h('span', {}, k), h('b', {}, v))),
        ),
        h('pre', { class: 'lc-text', tabindex: '0', 'aria-label': 'Licence text' }, text),
      ),
    );
    root.querySelector<HTMLElement>('.lc-back')?.focus();
  };

  const row = (c: Comp) => {
    const go = () => open(c);
    return h(
      'tr',
      {
        class: 'lc-row',
        tabindex: '0',
        role: 'button',
        'aria-label': `${c.name}, ${c.lic}`,
        onclick: go,
        onkeydown: (e: KeyboardEvent) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            go();
          }
        },
      },
      h('td', { class: 'n' }, h('b', {}, c.name, c.tag ? h('span', { class: 'lc-tag' + (c.tag === 'In use' ? '' : ' mu') }, c.tag) : null), h('span', {}, c.desc)),
      h('td', { class: 'v' }, c.ver),
      h('td', { class: 'l' }, c.lic),
    );
  };

  const list = () => {
    clear(root);
    const want = TABS[tab][2];
    const shown = COMPS.filter((c) => matches(c, query));
    const search = h('input', { class: 'lc-search', type: 'search', placeholder: 'Search components and licences', 'aria-label': 'Search components and licences', value: query }) as HTMLInputElement;
    search.addEventListener('input', () => {
      query = search.value;
      const pos = search.selectionStart;
      render();
      const s = root.querySelector<HTMLInputElement>('.lc-search');
      s?.focus();
      s?.setSelectionRange(pos, pos);
    });
    const tabs = TABS.map(([, label], i) =>
      h(
        'button',
        {
          class: 'pv-tab',
          type: 'button',
          role: 'tab',
          'aria-selected': String(i === tab),
          onclick: () => {
            tab = i;
            render();
          },
        },
        label,
      ),
    );
    const rows: Node[] = [];
    for (const [g, label] of GROUPS) {
      const items = shown.filter((c) => c.group === g && (!want || want === g));
      if (!items.length) continue;
      rows.push(h('tr', { class: 'g' }, h('td', { colspan: '3' }, label)), ...items.map(row));
    }
    const count = shown.filter((c) => !want || c.group === want).length;
    root.append(
      ...[
        head,
        h('div', { class: 'lc-searchbox' }, icon('search'), search),
        h('div', { class: 'pv-tabs', role: 'tablist', 'aria-label': 'Licence groups' }, ...tabs),
        h(
          'div',
          { class: 'lc-body' },
          want === 'models'
            ? h(
                'div',
                { class: 'nudge lc-hint' },
                h(
                  'span',
                  { class: 'nudge-text' },
                  icon('circle-help'),
                  'Models are not part of the installer. The full licence text is installed with a model when you download it; until then only its licence name is shown.',
                ),
              )
            : null,
          count
            ? h('table', { class: 'lc-tbl' }, h('thead', {}, h('tr', {}, h('th', {}, 'Component'), h('th', {}, 'Version'), h('th', {}, 'Licence'))), h('tbody', {}, ...rows))
            : h('p', { class: 'lc-empty' }, `No component matches “${query}”.`),
        ),
        query ? h('div', { class: 'lc-foot' }, `${count} of ${COMPS.length} components match “${query}”.`) : null,
      ].filter((x) => x !== null),
    );
  };
  const render = list;
  list();
  return root;
}
