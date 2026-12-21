// Tasks: one list shared with Focus (plan v25/v27, wireframe T1-T4). Stored in SQLite by the core (SPEC-005).
import { h, icon, clear } from './dom.js';
import { storage, makeSync } from './storageapi.js';

export type TState = 'open' | 'done' | 'archived' | 'trash';
export interface Task {
  id: number;
  t: string;
  due: string | null;
  state: TState;
  at: string;
}
export interface UiHost {
  toast(text: string, action?: string, fn?: () => void): void;
  confirm(title: string, body: string, yes: string, onYes: () => void): void;
}

const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
const plus = (n: number) => {
  const d = new Date();
  d.setDate(d.getDate() + n);
  return iso(d);
};
export const todayIso = () => iso(new Date());
const parse = (s: string) => {
  const [y, m, d] = s.split('-').map(Number);
  return new Date(y, m - 1, d);
};
const days = (s: string) => Math.round((parse(s).getTime() - parse(todayIso()).getTime()) / 864e5);
const short = (s: string) => parse(s).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });
const long = (s: string) => parse(s).toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', month: 'short' });
export function dueText(s: string | null): string {
  if (!s) return '';
  const n = days(s);
  return n === 0 ? 'Today' : n === 1 ? 'Tomorrow' : n < 0 ? `Overdue · ${long(s)}` : long(s);
}

let seq = 10;
let list: Task[] = [];
const subs = new Set<() => void>();
function seed(): Task[] {
  const t = (id: number, name: string, due: string | null, state: TState = 'open', at = ''): Task => ({ id, t: name, due, state, at });
  return [
    t(1, 'Retest login lockout', plus(-2)),
    t(2, 'Send test summary to the team', plus(0)),
    t(3, 'Review payment retry change', plus(0)),
    t(4, 'Update regression checklist', plus(2)),
    t(5, 'Ask about staging data refresh', null),
    t(6, 'Write checkout test cases', null, 'done'),
    t(7, 'Update sprint 14 test plan', null, 'done'),
    t(8, 'Check cookie banner copy', null, 'archived', plus(-7)),
    t(9, 'Retest password reset email', null, 'archived', plus(-9)),
    t(10, 'Sort old bug tickets', null, 'archived', plus(-13)),
  ];
}
// In the desktop app the list starts empty and is loaded from storage; the sample tasks are for a plain browser only.
list = storage.available ? [] : seed();
seq = Math.max(10, ...list.map((x) => x.id));
const sync = makeSync<Task>({ save: (k) => storage.taskSave(k), remove: (id) => storage.taskDelete(id) });
const save = () => {
  void sync.flush(list);
  subs.forEach((f) => f());
};

/** Loads the saved tasks (desktop app). */
export async function loadTasks(): Promise<void> {
  const res = await storage.taskList();
  if (!res.ok) return;
  list = res.value;
  sync.baseline(list);
  seq = Math.max(0, ...list.map((x) => x.id));
  subs.forEach((f) => f());
}

export const tasks = {
  all: () => list,
  by: (s: TState) => list.filter((x) => x.state === s),
  /** Open tasks, soonest due first, undated last. */
  open: () => list.filter((x) => x.state === 'open').sort((a, b) => (a.due ?? '9999').localeCompare(b.due ?? '9999') || a.id - b.id),
  add(t: string, due: string | null = null): Task {
    const k: Task = { id: ++seq, t, due, state: 'open', at: '' };
    list.push(k);
    save();
    return k;
  },
  set(id: number, patch: Partial<Task>): void {
    const k = list.find((x) => x.id === id);
    if (k) {
      Object.assign(k, patch);
      save();
    }
  },
  state(id: number, state: TState): void {
    tasks.set(id, { state, at: state === 'archived' ? todayIso() : '' });
  },
  remove(id: number): void {
    list = list.filter((x) => x.id !== id);
    save();
  },
  onChange: (f: () => void): void => {
    subs.add(f);
  },
  reset(): void {
    list = seed();
    seq = 10;
    save();
  },
};

/** Parse "due friday", "due tomorrow", "due today" at the end of a typed task. */
const cap = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);
export function parseTask(text: string): { t: string; due: string | null } {
  const m = /[,\s]+due\s+(today|tomorrow|mon|tue|wed|thu|fri|sat|sun)\w*$/i.exec(text);
  if (!m) return { t: cap(text.trim()), due: null };
  const w = m[1].toLowerCase();
  let n = 0;
  if (w === 'tomorrow') n = 1;
  else if (w !== 'today') {
    const want = ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'].indexOf(w);
    n = (want - new Date().getDay() + 7) % 7 || 7;
  }
  return { t: cap(text.slice(0, m.index).trim()), due: plus(n) };
}

// ---------- pane (Menu, Tasks) ----------
type Tab = 'open' | 'done' | 'archived';
const ui: { tab: Tab; edit: number | null; menu: number | null; newDue: string | null } = { tab: 'open', edit: null, menu: null, newDue: null };
/** Used by the chat buttons ("Change date"). */
export function editTask(id: number): void {
  ui.tab = 'open';
  ui.edit = id;
  ui.menu = null;
}

function datePick(value: string | null, set: (v: string | null) => void, label: (t: string) => Node): HTMLElement {
  const input = h('input', { type: 'date', class: 'tk-date', tabindex: '-1', 'aria-hidden': 'true', 'aria-label': 'Due date', value: value ?? '' });
  input.addEventListener('change', () => {
    set(input.value || null);
    btn.setAttribute('aria-label', 'Due date: ' + (input.value ? dueText(input.value) : 'No date'));
  });
  const btn = h(
    'button',
    {
      class: 'tk-chip',
      type: 'button',
      'aria-label': 'Due date: ' + (value ? dueText(value) : 'No date'),
      onclick: () => {
        try {
          input.showPicker();
        } catch {
          input.focus();
        }
      },
    },
    label(value ? dueText(value) : 'No date'),
  );
  return h('span', { class: 'tk-pick' }, btn, input);
}

export function buildTasksPane(host: UiHost, again: () => void): HTMLElement {
  const wrap = h('div', { class: 'tk-pane' });
  const seg = h(
    'div',
    { class: 'tk-seg', role: 'radiogroup', 'aria-label': 'Show' },
    ...(
      [
        ['open', 'Open'],
        ['done', 'Done'],
        ['archived', 'Archived'],
      ] as [Tab, string][]
    ).map(([v, t]) => {
      const r = h('input', { type: 'radio', name: 'tk-tab', value: v, class: 'radio-native' });
      r.checked = ui.tab === v;
      r.addEventListener('change', () => {
        ui.tab = v;
        ui.edit = null;
        ui.menu = null;
        again();
      });
      return h('label', { class: 'seg' }, r, t);
    }),
  );
  wrap.append(h('div', { class: 'tk-head' }, seg));

  /** Delete goes to Trash with Undo, like an artifact (Q61). */
  const trash = (k: Task) => {
    const prev = k.state;
    tasks.state(k.id, 'trash');
    host.toast('Task moved to Trash', 'Undo', () => {
      tasks.state(k.id, prev);
      again();
    });
    again();
  };
  const chg = (fn: () => void) => () => {
    ui.menu = null;
    ui.edit = null;
    fn();
    again();
  };
  const row = (k: Task): HTMLElement => {
    const box = h(
      'button',
      { class: 'tk-cb', type: 'button', role: 'checkbox', 'aria-checked': String(k.state === 'done'), 'aria-label': k.t, onclick: chg(() => tasks.state(k.id, k.state === 'done' ? 'open' : 'done')) },
      k.state === 'done' ? icon('check') : null,
    );
    const late = !!k.due && k.state === 'open' && days(k.due) < 0;
    const more = h(
      'button',
      {
        class: 'tk-mo',
        type: 'button',
        'aria-label': `More for ${k.t}`,
        'aria-haspopup': 'menu',
        'aria-expanded': String(ui.menu === k.id),
        'data-id': String(k.id),
        onclick: () => {
          ui.menu = ui.menu === k.id ? null : k.id;
          again();
        },
      },
      icon('ellipsis'),
    );
    const r = h(
      'div',
      { class: 'tk-row' + (k.state === 'done' ? ' done' : '') },
      box,
      h('span', { class: 'tk-nm' }, k.t),
      h('span', { class: 'tk-due' + (late ? ' late' : '') }, k.state === 'done' ? '' : dueText(k.due)),
      more,
    );
    if (ui.menu === k.id) {
      const mi = (ic: string, t: string, fn: () => void, cls = '') => h('button', { class: 'tk-mi ' + cls, type: 'button', role: 'menuitem', onclick: fn }, icon(ic), t);
      const items: Node[] = [];
      if (k.state === 'open')
        items.push(
          mi('edit', 'Edit', () => {
            ui.menu = null;
            ui.edit = k.id;
            again();
          }),
          mi('timer', 'Change date', () => {
            ui.menu = null;
            ui.edit = k.id;
            again();
          }),
        );
      const prev = k.state;
      items.push(
        mi(
          'archive',
          'Archive',
          chg(() => {
            tasks.state(k.id, 'archived');
            host.toast('Task archived', 'Undo', () => {
              tasks.state(k.id, prev);
              again();
            });
          }),
        ),
        h('hr', {}),
        mi(
          'delete',
          'Delete',
          () => {
            ui.menu = null;
            again();
            trash(k);
          },
          'danger',
        ),
      );
      const menu = h(
        'div',
        {
          class: 'tk-menu',
          role: 'menu',
          onkeydown: (e: KeyboardEvent) => {
            if (e.key === 'Escape') {
              e.stopPropagation();
              ui.menu = null;
              again();
              setTimeout(() => document.querySelector<HTMLElement>(`.tk-mo[data-id="${k.id}"]`)?.focus());
              return;
            }
            const its = [...menu.querySelectorAll<HTMLElement>('.tk-mi')],
              i = its.indexOf(document.activeElement as HTMLElement);
            const to = e.key === 'ArrowDown' ? (i + 1) % its.length : e.key === 'ArrowUp' ? (i - 1 + its.length) % its.length : e.key === 'Home' ? 0 : e.key === 'End' ? its.length - 1 : -1;
            if (to >= 0) {
              e.preventDefault();
              its[to]!.focus();
            }
          },
        },
        ...items,
      );
      r.append(menu);
      setTimeout(() => {
        menu.scrollIntoView({ block: 'nearest' });
        menu.querySelector<HTMLElement>('.tk-mi')?.focus();
      });
    }
    return r;
  };

  const editor = (k: Task): HTMLElement => {
    const name = h('input', { class: 'tk-in', type: 'text', value: k.t, maxlength: '80', 'aria-label': 'Task' });
    let due = k.due;
    const dp = datePick(
      due,
      (v) => {
        due = v;
        (dp.firstChild as HTMLElement).replaceChildren(`${v ? dueText(v) : 'No date'}`);
      },
      (t) => document.createTextNode(t),
    );
    const saveIt = () => {
      const v = name.value.trim();
      if (!v) {
        name.focus();
        return;
      }
      tasks.set(k.id, { t: v, due });
      ui.edit = null;
      again();
    };
    name.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        saveIt();
      } else if (e.key === 'Escape') {
        e.stopPropagation();
        ui.edit = null;
        again();
      }
    });
    const box = h(
      'div',
      { class: 'tk-edit' },
      h('label', {}, 'Task', name),
      h('label', {}, 'Due date', dp),
      h(
        'div',
        { class: 'tk-erow' },
        h(
          'button',
          {
            class: 'btn ghost danger-t',
            type: 'button',
            onclick: () => {
              ui.edit = null;
              trash(k);
            },
          },
          icon('delete'),
          'Delete',
        ),
        h('button', { class: 'btn ghost', type: 'button', onclick: chg(() => tasks.state(k.id, 'archived')) }, icon('archive'), 'Archive'),
        h('span', { class: 'tk-sp' }),
        h(
          'button',
          {
            class: 'btn secondary',
            type: 'button',
            onclick: () => {
              ui.edit = null;
              again();
            },
          },
          'Cancel',
        ),
        h('button', { class: 'btn primary', type: 'button', onclick: saveIt }, 'Save'),
      ),
    );
    setTimeout(() => {
      name.focus();
      box.scrollIntoView({ block: 'nearest' });
    });
    return box;
  };

  if (ui.tab === 'open') {
    const input = h('input', { class: 'tk-add-in', type: 'text', placeholder: 'Add a task', 'aria-label': 'Add a task', maxlength: '80' });
    const add = () => {
      const v = input.value.trim();
      if (!v) return;
      tasks.add(v, ui.newDue);
      ui.newDue = null;
      again();
    };
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        add();
      }
    });
    wrap.append(
      h(
        'div',
        { class: 'tk-add' },
        icon('add'),
        input,
        datePick(
          ui.newDue,
          (v) => {
            ui.newDue = v;
            again();
          },
          (t) => document.createTextNode(t),
        ),
      ),
    );
    const groups: [string, Task[]][] = [
      ['Overdue', []],
      ['Today', []],
      ['This week', []],
      ['Later', []],
      ['No date', []],
    ];
    tasks.open().forEach((k) => {
      const n = k.due ? days(k.due) : null;
      groups[n === null ? 4 : n < 0 ? 0 : n === 0 ? 1 : n <= 7 ? 2 : 3][1].push(k);
    });
    const any = groups.some(([, g]) => g.length);
    groups.forEach(([name, g]) => {
      if (g.length) wrap.append(h('div', { class: 'tk-gh' }, name), ...g.map((k) => (ui.edit === k.id ? editor(k) : row(k))));
    });
    if (!any) wrap.append(h('p', { class: 'muted tk-empty' }, 'No open tasks. Add one above.'));
  } else if (ui.tab === 'done') {
    const g = tasks.by('done');
    wrap.append(...(g.length ? g.map(row) : [h('p', { class: 'muted tk-empty' }, 'Nothing done yet.')]));
  } else {
    const g = tasks.by('archived');
    wrap.append(
      ...(g.length
        ? g.map((k) =>
            h(
              'div',
              { class: 'tk-row ar' },
              h('span', { class: 'tk-nm' }, k.t),
              h('span', { class: 'tk-due' }, k.at ? short(k.at) : ''),
              h('button', { class: 'tk-mo restore', type: 'button', title: 'Restore', 'aria-label': `Restore ${k.t}`, onclick: chg(() => tasks.state(k.id, 'open')) }, icon('restore')),
            ),
          )
        : [h('p', { class: 'muted tk-empty' }, 'No archived tasks.')]),
    );
  }
  return wrap;
}
export { clear };
