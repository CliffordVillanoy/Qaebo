// Notes: list, search, edit in place (owner decision, plan v26). Stored as .md files in the notes folder by the core (SPEC-005).
import { h, icon } from './dom.js';
import type { UiHost } from './tasks.js';
import { DATA_DIR } from './paths.js';
import { storage, makeSync } from './storageapi.js';

export interface Note {
  id: number;
  title: string;
  body: string;
  at: number;
  gone?: boolean;
}
const DAY = 864e5;
let seq = 4;
let list: Note[] = [];
function seed(): Note[] {
  const n = Date.now();
  return [
    {
      id: 1,
      title: 'Retest plan for login',
      body: 'Lockout after 5 tries, check the message, then the unlock mail.\n\nThen session refresh after 30 minutes idle.\n\nAsk the BA about the retry limit per device.',
      at: n - 60e3,
    },
    { id: 2, title: 'Questions for the BA', body: 'Is the retry limit per user or per device? What happens on the 4th failed payment?', at: n - 2 * DAY },
    { id: 3, title: 'Staging data', body: 'Refresh happens Thursdays. Ask before running destructive tests.', at: n - 7 * DAY },
    { id: 4, title: 'Release 2.4.1 notes', body: 'Build 318. Known issue: slow invoice export on large accounts.', at: n - 13 * DAY },
  ];
}
// In the desktop app the list starts empty and is loaded from storage; the sample notes are for a plain browser only.
list = storage.available ? [] : seed();
seq = Math.max(4, ...list.map((x) => x.id));
const sync = makeSync<Note>({ save: (n) => storage.noteSave(n), remove: (id) => storage.noteDelete(id), clean: (n) => ({ ...n, gone: !!n.gone }) });
const store = () => {
  void sync.flush(list);
};

/** Loads the saved notes (desktop app). */
export async function loadNotes(): Promise<void> {
  const res = await storage.noteList();
  if (!res.ok) return;
  list = res.value;
  sync.baseline(list);
  seq = Math.max(0, ...list.map((x) => x.id));
}
/** An edit still waiting for its autosave. */
let commitPending: (() => void) | null = null;

/** Saves what is typed, including an edit still waiting for its autosave. */
export function saveNotes(): Promise<void> {
  commitPending?.();
  return sync.flush(list);
}

const contents = (notes: Note[]) => JSON.stringify([...notes].sort((a, b) => a.id - b.id).map((n) => [n.id, n.title, n.body, n.at, !!n.gone]));

/** Reads the notes again, for changes made in Notepad, unless something here is not saved. True when they changed. */
export async function reloadNotes(): Promise<boolean> {
  await sync.settled();
  // Asked first: the core lets a repaired file be saved over once it was read, so it is read only when the result can be used.
  if (commitPending || sync.dirty(list)) return false;
  const res = await storage.noteList();
  if (!res.ok || commitPending || sync.dirty(list) || contents(res.value) === contents(list)) return false;
  list = res.value;
  sync.baseline(list);
  seq = Math.max(seq, ...list.map((x) => x.id));
  return true;
}
const live = () => list.filter((x) => !x.gone).sort((a, b) => b.at - a.at);
const slug = (t: string) =>
  (
    t
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-|-$/g, '') || 'note'
  ).slice(0, 40);
/** Notes live under the project folder (storage rule), not a separate D: folder. */
const NOTES_DIR = `${DATA_DIR}\\notes`;
export const notePath = (n: Note) => `${NOTES_DIR}\\${slug(n.title)}.md`;
function when(t: number): string {
  const d = Math.floor((Date.now() - t) / DAY);
  return d < 1 ? 'Today' : d === 1 ? 'Yesterday' : new Date(t).toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', month: 'short' });
}

export const notes = {
  add(body: string, title = ''): Note {
    const first = body
      .split('\n')[0]
      .trim()
      .replace(/^./, (c) => c.toUpperCase());
    const n: Note = { id: ++seq, title: title || (first.length > 40 ? first.slice(0, 39) + '…' : first) || 'Untitled note', body, at: Date.now() };
    list.push(n);
    store();
    return n;
  },
  reset(): void {
    list = seed();
    seq = 4;
    store();
  },
  trashed: () => list.filter((x) => x.gone),
  restore(id: number): void {
    const k = list.find((x) => x.id === id);
    if (k) {
      k.gone = false;
      store();
    }
  },
  purge(id: number): void {
    list = list.filter((x) => x.id !== id);
    store();
  },
};

const ui: { open: number | null; q: string } = { open: null, q: '' };
/** Used by the chat button "View note". */
export function openNote(id: number): void {
  ui.open = id;
}
export function closeNote(): void {
  ui.open = null;
}

export function buildNotesPane(host: UiHost & { copy(t: string): void; notepad(id: number): void }, again: () => void): HTMLElement {
  const wrap = h('div', { class: 'nt-pane' });
  const cur = ui.open !== null ? list.find((x) => x.id === ui.open && !x.gone) : undefined;
  if (!cur) {
    ui.open = null;
    const q = h('input', { class: 'nt-search-in', type: 'search', placeholder: 'Search notes', 'aria-label': 'Search notes', value: ui.q });
    const body = h('div', { class: 'nt-list' });
    const paint = () => {
      const k = ui.q.trim().toLowerCase();
      const rows = live().filter((n) => !k || (n.title + ' ' + n.body).toLowerCase().includes(k));
      body.replaceChildren(
        ...(rows.length
          ? rows.map((n) =>
              h(
                'button',
                {
                  class: 'nt-row',
                  type: 'button',
                  onclick: () => {
                    ui.open = n.id;
                    again();
                  },
                },
                h('b', {}, n.title),
                h('span', { class: 'nt-dt' }, when(n.at)),
                h('span', { class: 'nt-sn' }, n.body.replace(/\s+/g, ' ')),
              ),
            )
          : [h('p', { class: 'muted tk-empty' }, k ? 'No match.' : 'No notes yet. Select New note to start one.')]),
      );
    };
    q.addEventListener('input', () => {
      ui.q = q.value;
      paint();
    });
    paint();
    wrap.append(
      h(
        'div',
        { class: 'tk-head' },
        h('span', { class: 'tk-sp' }),
        h(
          'button',
          {
            class: 'btn primary',
            type: 'button',
            'aria-label': 'New note',
            onclick: () => {
              const n = notes.add('', 'Untitled note');
              ui.open = n.id;
              again();
            },
          },
          icon('add'),
          'New note',
        ),
      ),
      h('label', { class: 'nt-search' }, icon('search'), q),
      body,
      h('p', { class: 'nt-foot' }, `Notes are saved as files in ${NOTES_DIR}.`),
    );
    return wrap;
  }
  const title = h('input', { class: 'nt-title', type: 'text', value: cur.title, maxlength: '80', 'aria-label': 'Note title' });
  const text = h('textarea', { class: 'nt-body', 'aria-label': 'Note text', placeholder: 'Write your note' });
  text.value = cur.body;
  const status = h('span', { class: 'nt-status' }, 'Saved'),
    path = h('code', {}, notePath(cur));
  let t = 0;
  const commit = () => {
    window.clearTimeout(t);
    commitPending = null;
    cur.title = title.value.trim() || 'Untitled note';
    cur.body = text.value;
    cur.at = Date.now();
    store();
    path.textContent = notePath(cur);
    status.textContent = 'Saved just now';
  };
  const edit = () => {
    window.clearTimeout(t);
    status.textContent = 'Saving…';
    commitPending = commit;
    t = window.setTimeout(commit, 400);
  };
  title.addEventListener('input', edit);
  text.addEventListener('input', edit);
  const back = () => {
    window.clearTimeout(t);
    commitPending = null;
    cur.title = title.value.trim() || 'Untitled note';
    cur.body = text.value;
    store();
    ui.open = null;
    again();
  };
  wrap.append(
    h('button', { class: 'nt-back', type: 'button', onclick: back }, icon('arrow-left'), 'Notes'),
    title,
    text,
    h('div', { class: 'nt-meta' }, icon('file-text'), path, status),
    h(
      'div',
      { class: 'tk-erow' },
      h('button', { class: 'btn primary', type: 'button', onclick: () => host.notepad(cur.id) }, icon('file-text'), 'Open in Notepad'),
      h('button', { class: 'btn ghost', type: 'button', onclick: () => host.copy(text.value) }, icon('copy'), 'Copy'),
      h('span', { class: 'tk-sp' }),
      h(
        'button',
        {
          class: 'btn ghost danger-t',
          type: 'button',
          onclick: () =>
            host.confirm('Delete this note?', 'It moves to Trash. You can undo right after.', 'Delete', () => {
              cur.gone = true;
              store();
              ui.open = null;
              again();
              host.toast('Note moved to Trash', 'Undo', () => {
                cur.gone = false;
                store();
                again();
              });
            }),
        },
        icon('delete'),
        'Delete',
      ),
    ),
  );
  return wrap;
}
