// Artifacts (UI plan v12): categories, lists, viewer/editor, archive, trash, save dialog. All data is mock and lives in memory.
import { h, icon, clear } from './dom.js';
import { tasks } from './tasks.js';
import { notes } from './notes.js';
import { storage, makeSync } from './storageapi.js';

export const CATS: [string, string][] = [
  ['Requirement analysis', 'cat-flask'],
  ['Test plans', 'cat-checks'],
  ['Test strategy', 'test-strategy'],
  ['Urgent test items', 'cat-timer'],
  ['Test cases', 'cat-file'],
  ['Test data', 'test-data'],
  ['Test scripts', 'code'],
  ['Code reviews', 'code-review'],
  ['Bug tickets', 'bug-ticket'],
  ['Email drafts', 'cat-send'],
];
/** All categories dialog: the same categories, grouped by what they are used for. */
export const GROUPS: [string, string[]][] = [
  ['Plan and analyse', ['Requirement analysis', 'Test plans', 'Test strategy', 'Urgent test items']],
  ['Create tests', ['Test cases', 'Test data', 'Test scripts', 'Code reviews']],
  ['Report and daily work', ['Bug tickets', 'Email drafts']],
];
const HINT: Record<string, string> = {
  'Test cases': 'Draft some in Test mode.',
  'Test data': 'Ask for test data in Test mode.',
  'Test plans': 'Draft one in Plan mode.',
  'Test scripts': 'Ask for a Playwright script in Test mode.',
  'Code reviews': 'Paste a script in Test mode to review it.',
  'Requirement analysis': 'Paste a requirement in Plan mode.',
  'Test strategy': 'Ask for one in Plan mode.',
  'Urgent test items': 'Say “urgent change” in Plan mode.',
  'Email drafts': 'Draft one in Note mode.',
  'Bug tickets': 'Type “bug ticket” in the chat box.',
};

export interface Artifact {
  id: number;
  title: string;
  cat: string;
  mode: string;
  model: string;
  when: string;
  order: number;
  prompt: string;
  body: string;
  state: 'active' | 'archived' | 'trash';
  /** Language extension of a new test script; the core keeps it in the file name. */
  ext?: string;
}

const t0 = Date.now();
const seed = (id: number, title: string, cat: string, mode: string, when: string, hoursAgo: number, prompt: string, body: string): Artifact => ({
  id,
  title,
  cat,
  mode,
  model: 'Bundled model',
  when,
  order: t0 - hoursAgo * 3600e3,
  prompt,
  body,
  state: 'active',
});

const samples = (): Artifact[] => [
  seed(
    1,
    'Login happy path tests',
    'Test cases',
    'Test',
    'Today 10:12',
    1,
    'Draft test cases for the login page',
    '1. Valid email and password signs in.\n2. Wrong password shows a clear error.\n3. Empty fields show required messages.\n4. Locked account shows the lock message.\n5. Session stays active after refresh.\n6. Logout ends the session.\n7. Expired session returns to sign-in.\n8. Remember-me keeps the user signed in.',
  ),
  seed(
    2,
    'Password reset test cases',
    'Test cases',
    'Test',
    'Today 09:40',
    2,
    'Draft test cases for password reset',
    '1. Reset link arrives within a minute.\n2. Expired link shows a clear message.\n3. New password must meet the rules.\n4. Old password stops working.\n5. Link works only once.',
  ),
  seed(
    3,
    'Checkout error cases',
    'Test cases',
    'Test',
    'Yesterday',
    28,
    'Draft negative test cases for checkout',
    '1. Declined card shows a clear error.\n2. Empty cart blocks checkout.\n3. Price change during checkout is shown.\n4. Double-click on Pay charges once.',
  ),
  seed(
    4,
    'Search filter cases',
    'Test cases',
    'Test',
    'Mon',
    80,
    'Draft test cases for search filters',
    '1. Filter by date range.\n2. Filter by status.\n3. Combined filters narrow results.\n4. Clear all resets the list.',
  ),
  seed(
    5,
    'Release 2.4 test plan',
    'Test plans',
    'Plan',
    'Yesterday',
    30,
    'Draft a test plan for release 2.4',
    'Scope: sign-in, payments, reports.\nOut of scope: admin tools.\nEntry: build deployed to Test.\nExit: no open high-severity bugs.\nSchedule: 3 days.',
  ),
  seed(
    6,
    'Payments regression plan',
    'Test plans',
    'Plan',
    'Last week',
    150,
    'Draft a regression plan for payments',
    'Core flows first: pay, refund, retry.\nThen edge cases: declined, partial, duplicate.\nFinish with receipts and totals.',
  ),
];
// In the desktop app the list starts empty and is loaded from storage; the samples are for a plain browser only.
export const store: Artifact[] = storage.available ? [] : samples();
let seq = store.length + 1;
const sync = makeSync<Artifact>({ save: (a) => storage.artifactSave(a), remove: (id) => storage.artifactDelete(id) });
/** Saves what changed since the last call. The screens call it after each edit. */
export const syncArtifacts = (): void => {
  void sync.flush(store);
};

/** Loads the saved artifacts (desktop app). */
export async function loadArtifacts(): Promise<void> {
  const res = await storage.artifactList();
  if (!res.ok) return;
  store.splice(0, store.length, ...res.value);
  sync.baseline(store);
  seq = Math.max(0, ...store.map((a) => a.id)) + 1;
}

export const count = (cat: string) => store.filter((a) => a.cat === cat && a.state === 'active').length;
export const stateCount = (s: Artifact['state']) => store.filter((a) => a.state === s).length;
export const find = (id: number) => store.find((a) => a.id === id);

export function addArtifact(d: { title: string; cat: string; mode: string; prompt: string; body: string; ext?: string }): Artifact {
  const a: Artifact = { ...d, id: seq++, model: 'Bundled model', when: `Today ${new Date().toTimeString().slice(0, 5)}`, order: Date.now(), state: 'active' };
  store.unshift(a);
  syncArtifacts();
  return a;
}

/** Best-guess category for the save dialog. */
export function guessCategory(mode: string, prompt: string): string {
  const p = prompt.toLowerCase();
  if (/email/.test(p)) return 'Email drafts';
  if (/test data/.test(p)) return 'Test data';
  if (/script|playwright/.test(p)) return /review/.test(p) ? 'Code reviews' : 'Test scripts';
  if (/requirement/.test(p)) return 'Requirement analysis';
  if (/strategy/.test(p)) return 'Test strategy';
  if (/test plan|plan my/.test(p) || mode === 'Plan') return 'Test plans';
  if (mode === 'Note') return 'Email drafts';
  return 'Test cases';
}

export function titleFrom(prompt: string): string {
  const t = prompt.replace(/^(draft|write|generate)\s+/i, '').trim();
  const s = t.charAt(0).toUpperCase() + t.slice(1);
  return s.length > 60 ? s.slice(0, 59) + '…' : s;
}

export const isArtifactView = (v: string) => v === 'Recently saved' || v === 'archived' || v === 'trash' || v.startsWith('cat:') || v.startsWith('art:');

/** Artifacts, Archived and Trash (lists and items) open inside a modal. */
export const artInModal = (v: string) => v === 'Artifacts' || isArtifactView(v);

/** Where Back and Esc go from a given Artifacts view. */
export const artBack = (v: string) => (v.startsWith('art:') ? ui.from : v === 'archived' || v === 'trash' ? 'chat' : 'Artifacts');

export interface Host {
  go(view: string): void;
  toast(text: string, action?: string, onAction?: () => void): void;
  copy(text: string): void;
  confirm(title: string, body: string, yes: string, onYes: () => void): void;
}

const ui = { q: '', sort: 'date' as 'date' | 'name', editing: false, menu: null as number | null, from: 'Recently saved', last: '' };

const preview = (a: Artifact) => a.body.replace(/\s+/g, ' ').slice(0, 90);

export function buildArtifacts(view: string, host: Host): HTMLElement {
  if (view !== ui.last) {
    ui.q = '';
    ui.menu = null;
    if (!view.startsWith('art:')) ui.editing = false;
    ui.last = view;
  }
  const root = h('div', { class: 'art', tabindex: '-1' });
  const here = () => host.go(view);

  const head = (title: string, sub: string | null, back: string | null) =>
    h(
      'div',
      { class: 'extra-head' },
      h(
        'div',
        { class: 'art-title' },
        back ? h('button', { class: 'icon-btn small', type: 'button', title: 'Back', 'aria-label': 'Back', onclick: () => host.go(back) }, icon('arrow-left')) : null,
        h('h2', {}, title),
        sub ? h('span', { class: 'count' }, sub) : null,
      ),
      h('button', { class: 'icon-btn close', type: 'button', title: 'Close panel', 'aria-label': 'Close panel', onclick: () => host.go('chat') }, icon('x')),
    );

  const setState = (a: Artifact, s: Artifact['state'], msg: string, undoTo: Artifact['state'] = a.state) => {
    a.state = s;
    syncArtifacts();
    host.toast(msg, 'Undo', () => {
      a.state = undoTo;
      syncArtifacts();
      host.go(view);
    });
    host.go(view.startsWith('art:') ? ui.from : view);
  };
  const archive = (a: Artifact) => setState(a, 'archived', 'Archived');
  const del = (a: Artifact) => setState(a, 'trash', 'Moved to Trash');
  const restore = (a: Artifact) => {
    a.state = 'active';
    syncArtifacts();
    host.toast('Restored');
    host.go(view.startsWith('art:') ? ui.from : view);
  };
  const saveFile = (a: Artifact) => host.toast(`Saved “${a.title}.md” to your artifacts folder`);
  const forever = (a: Artifact) =>
    host.confirm(`Delete “${a.title}” forever?`, 'This can’t be undone.', 'Delete forever', () => {
      store.splice(store.indexOf(a), 1);
      syncArtifacts();
      host.go(view.startsWith('art:') ? ui.from : view);
    });

  // ---------- A3 viewer / editor ----------
  if (view.startsWith('art:')) {
    const a = find(Number(view.slice(4)));
    if (!a) {
      root.append(head('Not found', null, ui.from));
      return root;
    }
    const gone = a.state === 'trash';
    const title = h('input', { class: 'art-name', type: 'text', value: a.title, 'aria-label': 'Title', readonly: gone });
    title.addEventListener('input', () => {
      if (title.value.trim()) a.title = title.value;
    });
    title.addEventListener('blur', () => {
      title.value = a.title;
      syncArtifacts();
    });
    const saved = h('span', { class: 'art-saved', 'aria-live': 'polite' });
    let timer = 0;
    const body =
      ui.editing && !gone
        ? (() => {
            const t = h('textarea', { class: 'art-edit', rows: '10', 'aria-label': 'Edit content' });
            t.value = a.body;
            t.addEventListener('input', () => {
              a.body = t.value;
              saved.textContent = 'Saving…';
              window.clearTimeout(timer);
              timer = window.setTimeout(() => {
                syncArtifacts();
                saved.textContent = 'Saved';
              }, 600);
            });
            setTimeout(() => t.focus({ preventScroll: true }));
            return t;
          })()
        : h('pre', { class: 'art-body' }, a.body);
    const act = (label: string, ic: string, fn: () => void, danger = false, size = '') =>
      h('button', { class: 'icon-btn art-act' + (danger ? ' danger' : '') + (size ? ' ' + size : ''), type: 'button', title: label, 'aria-label': label, onclick: fn }, icon(ic));
    root.append(
      head(a.cat, null, ui.from),
      title,
      h('p', { class: 'art-meta' }, a.when),
      h(
        'div',
        { class: 'art-box' },
        body,
        gone
          ? null
          : act(ui.editing ? 'Done' : 'Edit', ui.editing ? 'check' : 'edit', () => {
              ui.editing = !ui.editing;
              here();
            }),
      ),
      saved,
      h(
        'div',
        { class: 'art-actions' },
        gone ? act('Restore', 'restore', () => restore(a)) : null,
        act('Copy', 'copy', () => host.copy(a.body)),
        a.state === 'active' ? act('Archive', 'archive', () => archive(a)) : null,
        a.state === 'archived' ? act('Restore', 'restore', () => restore(a)) : null,
        act('Save as file', 'save-doc', () => saveFile(a), false, 'big'),
        gone ? act('Delete forever', 'delete', () => forever(a), true) : act('Delete', 'delete', () => del(a), true),
      ),
    );
    return root;
  }

  // ---------- A1 / category / A4 / A5 lists ----------
  const isCat = view.startsWith('cat:');
  const cat = isCat ? view.slice(4) : '';
  const wanted: Artifact['state'] = view === 'archived' ? 'archived' : view === 'trash' ? 'trash' : 'active';
  const label = view === 'Recently saved' ? 'Recently saved' : view === 'archived' ? 'Archive' : view === 'trash' ? 'Trash' : cat;
  let items = store.filter((a) => a.state === wanted && (!isCat || a.cat === cat));
  /** Deleted tasks and notes wait in the same Trash (Q61, Q63). */
  const extras =
    view === 'trash'
      ? [
          ...tasks.by('trash').map((k) => ({ title: k.t, kind: 'Task', restore: () => tasks.state(k.id, 'open'), gone: () => tasks.remove(k.id) })),
          ...notes.trashed().map((n) => ({ title: n.title, kind: 'Note', restore: () => notes.restore(n.id), gone: () => notes.purge(n.id) })),
        ]
      : [];
  const total = items.length + extras.length;
  const q = ui.q.trim().toLowerCase();
  if (q) items = items.filter((a) => (a.title + ' ' + a.body).toLowerCase().includes(q));
  items = ui.sort === 'name' ? items.sort((a, b) => a.title.localeCompare(b.title)) : items.sort((a, b) => b.order - a.order);
  if (view === 'Recently saved') items = items.slice(0, 10);

  const search = h('input', { class: 'art-search', type: 'search', placeholder: 'Search title and content', 'aria-label': 'Search', value: ui.q });
  search.addEventListener('input', () => {
    ui.q = search.value;
    ui.menu = null;
    host.go(view);
    setTimeout(() => {
      const s = document.querySelector<HTMLInputElement>('.art-search');
      s?.focus();
      s?.setSelectionRange(s.value.length, s.value.length);
    });
  });
  const sort = h('select', { class: 'art-sort', 'aria-label': 'Sort' }, h('option', { value: 'date' }, 'Newest first'), h('option', { value: 'name' }, 'Name A–Z'));
  sort.value = ui.sort;
  sort.addEventListener('change', () => {
    ui.sort = sort.value as 'date' | 'name';
    host.go(view);
  });

  root.append(head(label, null, view === 'archived' || view === 'trash' ? null : 'Artifacts'));
  if (view === 'trash' && total)
    root.append(
      h(
        'div',
        { class: 'art-note' },
        h('span', {}, 'Items stay here until you delete them forever.'),
        h(
          'button',
          {
            class: 'lnk danger',
            type: 'button',
            onclick: () =>
              host.confirm('Empty Trash?', `This deletes ${total} item${total > 1 ? 's' : ''} forever. This can’t be undone.`, 'Empty Trash', () => {
                for (let i = store.length - 1; i >= 0; i--) if (store[i].state === 'trash') store.splice(i, 1);
                syncArtifacts();
                extras.forEach((x) => x.gone());
                host.go(view);
              }),
          },
          'Empty Trash',
        ),
      ),
    );
  if (total) root.append(h('div', { class: 'art-tools' }, search, sort));

  const list = h('ul', { class: 'art-list' });
  items.forEach((a) => {
    const open = () => {
      ui.from = view;
      ui.editing = false;
      host.go('art:' + a.id);
    };
    const menuItem = (txt: string, fn: () => void, danger = false) =>
      h(
        'button',
        {
          class: 'menu-item' + (danger ? ' danger' : ''),
          type: 'button',
          onclick: () => {
            ui.menu = null;
            fn();
          },
        },
        txt,
      );
    const menu =
      ui.menu === a.id
        ? h(
            'div',
            { class: 'art-menu', role: 'menu' },
            ...(a.state === 'active'
              ? [
                  menuItem('Edit', () => {
                    ui.from = view;
                    ui.editing = true;
                    host.go('art:' + a.id);
                  }),
                  menuItem('Copy', () => host.copy(a.body)),
                  menuItem('Save as file', () => saveFile(a)),
                  menuItem('Archive', () => archive(a)),
                  menuItem('Delete', () => del(a), true),
                ]
              : [menuItem('Open', open), menuItem('Copy', () => host.copy(a.body)), menuItem('Delete', () => del(a), true)]),
          )
        : null;
    const more = h(
      'button',
      {
        class: 'icon-btn small',
        type: 'button',
        title: 'More',
        'aria-label': `More actions for ${a.title}`,
        'aria-expanded': String(ui.menu === a.id),
        onclick: () => {
          ui.menu = ui.menu === a.id ? null : a.id;
          host.go(view);
        },
      },
      icon('ellipsis'),
    );
    const actions =
      a.state === 'trash'
        ? [h('button', { class: 'lnk', type: 'button', onclick: () => restore(a) }, 'Restore'), h('button', { class: 'lnk danger', type: 'button', onclick: () => forever(a) }, 'Delete forever')]
        : a.state === 'archived'
          ? [h('button', { class: 'lnk', type: 'button', onclick: () => restore(a) }, 'Restore'), more]
          : [h('button', { class: 'lnk', type: 'button', onclick: open }, 'Open'), more];
    if (menu) setTimeout(() => menu.scrollIntoView({ block: 'nearest' })); // the menu may hang below the last row
    list.append(
      h(
        'li',
        { class: 'art-row' },
        h(
          'div',
          { class: 'art-row-main' },
          h('button', { class: 'art-row-title', type: 'button', onclick: open }, a.title),
          h('div', { class: 'art-meta' }, `${view === 'Recently saved' || wanted !== 'active' ? a.cat + ' · ' : ''}${a.when}`),
          h('div', { class: 'art-prev' }, preview(a)),
        ),
        h('div', { class: 'art-row-act' }, ...actions),
        menu,
      ),
    );
  });
  const q2 = q ? extras.filter((x) => x.title.toLowerCase().includes(q)) : extras;
  q2.forEach((x) =>
    list.append(
      h(
        'li',
        { class: 'art-row' },
        h('div', { class: 'art-row-main' }, h('span', { class: 'art-row-title' }, x.title), h('div', { class: 'art-meta' }, x.kind)),
        h(
          'div',
          { class: 'art-row-act' },
          h(
            'button',
            {
              class: 'lnk',
              type: 'button',
              onclick: () => {
                x.restore();
                host.toast('Restored');
                host.go(view);
              },
            },
            'Restore',
          ),
          h(
            'button',
            {
              class: 'lnk danger',
              type: 'button',
              onclick: () =>
                host.confirm(`Delete “${x.title}” forever?`, 'This can’t be undone.', 'Delete forever', () => {
                  x.gone();
                  host.go(view);
                }),
            },
            'Delete forever',
          ),
        ),
      ),
    ),
  );
  if (items.length || q2.length) root.append(list);
  else
    root.append(
      h(
        'p',
        { class: 'muted art-empty' },
        q
          ? `Nothing matches “${ui.q}”.`
          : view === 'trash'
            ? 'Trash is empty.'
            : view === 'archived'
              ? 'Nothing in Archive.'
              : view === 'Recently saved'
                ? 'Nothing saved yet. Save a reply with the Save icon.'
                : `No ${label.toLowerCase()} yet. ${HINT[cat] ?? ''}`,
      ),
    );
  return root;
}

/** All categories dialog content (same look as Settings, a little wider). */
export function buildCategories(pick: (view: string) => void, close: HTMLElement | null): HTMLElement {
  const card = (label: string, ic: string, to: string) => h('button', { class: 'cat-card', type: 'button', onclick: () => pick(to) }, icon(ic), h('span', { class: 'cat-name' }, label));
  const ic = (c: string) => CATS.find(([n]) => n === c)![1];
  return h(
    'div',
    {},
    h('div', { class: 'modal-head' }, h('h2', {}, 'Artifacts'), close),
    h(
      'div',
      { class: 'modal-body cat-body' },
      card('Recently saved', 'cat-clock', 'Recently saved'),
      ...GROUPS.map(([g, cats]) => h('section', { class: 'cat-group' }, h('h3', {}, g), h('div', { class: 'cat-grid' }, ...cats.map((c) => card(c, ic(c), 'cat:' + c))))),
    ),
  );
}

/** C4 Save dialog content: title and category prefilled, Save and Cancel. */
export function buildSaveDialog(draft: { title: string; cat: string }, onSave: (title: string, cat: string) => void, onCancel: () => void): HTMLElement {
  const title = h('input', { class: 'qc-input dlg-field', type: 'text', value: draft.title, 'aria-label': 'Title' });
  const cat = h('select', { class: 'dlg-field', 'aria-label': 'Category' }, ...CATS.map(([c]) => h('option', { value: c }, c)));
  cat.value = draft.cat;
  const save = h('button', { class: 'btn primary', type: 'button' }, 'Save');
  const go = () => {
    if (title.value.trim()) onSave(title.value.trim(), cat.value);
  };
  save.addEventListener('click', go);
  title.addEventListener('input', () => save.setAttribute('aria-disabled', String(!title.value.trim())));
  title.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      go();
    }
  });
  setTimeout(() => {
    title.focus();
    title.select();
  });
  const root = h(
    'div',
    { class: 'dlg' },
    h('h2', {}, 'Save to Artifacts'),
    h('label', {}, h('span', {}, 'Title'), title),
    h('label', {}, h('span', {}, 'Category'), cat),
    h('div', { class: 'dlg-actions' }, h('button', { class: 'btn ghost', type: 'button', onclick: onCancel }, 'Cancel'), save),
  );
  return root;
}

/** Plain confirmation dialog for permanent deletion. */
export function buildConfirm(title: string, body: string, yes: string, onYes: () => void, onCancel: () => void): HTMLElement {
  return h(
    'div',
    { class: 'dlg' },
    h('h2', {}, title),
    h('p', {}, body),
    h(
      'div',
      { class: 'dlg-actions' },
      h('button', { class: 'btn ghost', type: 'button', onclick: onCancel }, 'Cancel'),
      h('button', { class: 'btn primary danger', type: 'button', onclick: onYes }, yes),
    ),
  );
}

export { clear };
