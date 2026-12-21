// Focus: a work shift (Time in, Lunch, Time out, optional Overtime). One clock, up to 5 tasks, no chat box while it runs.
// Clock = time left until Time out; in Lunch the lunch time left; in Overtime it counts up. Tasks are mock data (no Tasks module yet).
import { tasks as tasksStore } from './tasks.js';
import { h, icon, clear } from './dom.js';
import { copy } from './copy.js';
import type { Mascot } from './mascot.js';

export interface Shift {
  fmt: '12' | '24';
  tin: number;
  lunch: number;
  lunchLen: number;
  tout: number;
  ot: boolean;
  otUntil: number;
}

const KEY = 'qaebo-proto-focus';
const MAX_TASKS = 5;
const DEFAULT: Shift = { fmt: '12', tin: 540, lunch: 720, lunchLen: 60, tout: 1080, ot: false, otUntil: 1230 };
const F = copy.focusUi;

const pad = (n: number) => String(n).padStart(2, '0');
const isMin = (v: unknown): v is number => typeof v === 'number' && Number.isInteger(v) && v >= 0 && v < 1440;

let wasOn = false;
function load(): Shift {
  const s = { ...DEFAULT };
  try {
    const p = JSON.parse(localStorage.getItem(KEY) ?? '{}');
    if (p.fmt === '12' || p.fmt === '24') s.fmt = p.fmt;
    for (const k of ['tin', 'lunch', 'tout', 'otUntil'] as const) if (isMin(p[k])) s[k] = p[k];
    if (Number.isInteger(p.lunchLen) && p.lunchLen >= 5 && p.lunchLen <= 180) s.lunchLen = p.lunchLen;
    if (typeof p.ot === 'boolean') s.ot = p.ot;
    wasOn = p.on === true;
  } catch {
    /* no saved shift */
  }
  return check(s) ? { ...DEFAULT } : s;
}

/** The reason a shift is invalid, or '' when it is fine. */
function check(s: Shift): string {
  if (s.tout <= s.tin) return F.errOut;
  if (s.lunchLen < 5 || s.lunchLen > 180) return F.errLen;
  if (s.lunch < s.tin || s.lunch + s.lunchLen > s.tout) return F.errLunch;
  if (s.ot && s.otUntil <= s.tout) return F.errOt;
  return '';
}

export function fmtTime(m: number, fmt: '12' | '24'): string {
  if (fmt === '24') return `${pad(Math.floor(m / 60))}:${pad(m % 60)}`;
  return `${Math.floor(m / 60) % 12 || 12}:${pad(m % 60)}`;
}
/** Reads "9", "930", "9:30", "9:30 pm" or "21:30". In 12-hour mode a missing am/pm keeps the current one. */
export function parseTime(txt: string, fmt: '12' | '24', pm: boolean): number | null {
  const m = /^\s*(\d{1,2})(?::?(\d{2}))?\s*([ap]m?)?\s*$/i.exec(txt);
  if (!m) return null;
  const hh = Number(m[1]),
    mm = m[2] ? Number(m[2]) : 0,
    ap = m[3]?.toLowerCase();
  if (mm > 59 || hh > 23) return null;
  if (fmt === '24' || hh > 12 || hh === 0) return ap ? null : hh * 60 + mm;
  return ((hh % 12) + ((ap ? ap.startsWith('p') : pm) ? 12 : 0)) * 60 + mm;
}

export type Phase = 'work' | 'lunch' | 'over';

export class Focus {
  readonly shift: Shift = load();
  active = false;
  /** Last pane error (a time that does not fit the shift). */
  err = '';
  /** Shown under the Focus switch (for example when the shift has already ended). */
  notice = '';
  /** Dev panel only: seconds added to the real clock. */
  skew = 0;
  private wasOn = false;
  private endedFns = new Set<() => void>();
  /** The first 5 open tasks of the Tasks list, plus any ticked during this shift so they do not vanish at once. */
  private ticked = new Set<number>();
  private get tasks(): { id: number; t: string; done: boolean }[] {
    const open = tasksStore.open().map((k) => k.id);
    const keep = new Set([...open.slice(0, MAX_TASKS), ...this.ticked]);
    return tasksStore
      .all()
      .filter((k) => keep.has(k.id) && k.state !== 'archived')
      .sort((a, b) => (a.due ?? '9999').localeCompare(b.due ?? '9999') || a.id - b.id)
      .slice(0, MAX_TASKS)
      .map((k) => ({ id: k.id, t: k.t, done: k.state === 'done' }));
  }
  private adding = false;
  private expanded = false; // Notch mode: show all tasks instead of the first three
  private timer = 0;
  private listeners = new Set<() => void>();
  private mascot: Mascot;
  private dlg = h('div', { class: 'modal-backdrop', hidden: true, 'data-open': 'false' });
  private dlgFrom: HTMLElement | null = null;

  /** The strip above the chat box: clock, end time, tasks, End shift. It collapses by hand or while the chat is busy. */
  readonly strip = h('section', { class: 'fstrip', 'aria-label': 'Work shift', hidden: true });
  private sClock = h('span', { class: 'fs-clock' });
  private userCollapsed = false;
  private forced = false;
  private lastPhase: Phase = 'work';
  readonly clock = h('div', { class: 'fclock', hidden: true });
  readonly slot = h('div', { class: 'fslot' });
  private list = h('div', { class: 'ftasks' });
  readonly card = h('section', { class: 'fcard', 'aria-label': 'Focus shift', hidden: true }, this.slot, h('div', { class: 'fsep' }), this.list);
  private word = h('div', { class: 'fword' });
  private digits = h('div', { class: 'fdisp', role: 'timer', 'aria-live': 'off' });
  private stopBtn = h('button', { class: 'frb', type: 'button', 'aria-label': F.stop, title: F.stop, onclick: () => this.askStop() }, h('span', { class: 'fsq' }));

  constructor(mascot: Mascot) {
    this.mascot = mascot;
    this.wasOn = wasOn;
    this.clock.append(this.word, this.digits, h('div', { class: 'fbtns' }, this.stopBtn));
    this.dlg.addEventListener('keydown', (e) => this.dlgKeys(e));
    this.dlg.addEventListener('pointerdown', (e) => {
      if (e.target === this.dlg) this.closeDlg();
    });
    document.body.append(this.dlg);
    this.paint();
    this.renderTasks();
    tasksStore.onChange(() => this.renderTasks());
  }

  onChange(fn: () => void): void {
    this.listeners.add(fn);
  }
  private emit(): void {
    this.listeners.forEach((fn) => fn());
  }

  save(): void {
    try {
      localStorage.setItem(KEY, JSON.stringify({ ...this.shift, on: this.active }));
    } catch {
      /* storage unavailable */
    }
  }

  // ---------- clock: real time ----------
  /** Seconds since midnight now. */
  private now(): number {
    const d = new Date();
    return ((d.getHours() * 60 + d.getMinutes()) * 60 + d.getSeconds() + this.skew) % 86400;
  }
  private get toutS(): number {
    return this.shift.tout * 60;
  }
  private get endS(): number {
    return this.toutS + (this.shift.ot ? (this.shift.otUntil - this.shift.tout) * 60 : 0);
  }
  private get lunchS(): number {
    return this.shift.lunch * 60;
  }
  private get lunchE(): number {
    return this.lunchS + this.shift.lunchLen * 60;
  }
  /** True when Time out (and Overtime, if on) has already passed. */
  ended(): boolean {
    return this.now() >= this.endS;
  }

  phase(): Phase {
    const n = this.now();
    if (n >= this.toutS) return 'over';
    return n >= this.lunchS && n < this.lunchE ? 'lunch' : 'work';
  }
  /** Seconds the clock shows now: time left to Time out, lunch left, or Overtime counting up. */
  seconds(): number {
    const p = this.phase(),
      n = this.now();
    return p === 'over' ? n - this.toutS : p === 'lunch' ? this.lunchE - n : this.toutS - n;
  }
  private text(): string {
    const s = Math.max(0, this.seconds());
    return `${pad(Math.floor(s / 3600))}:${pad(Math.floor(s / 60) % 60)}:${pad(s % 60)}`;
  }
  private spoken(): string {
    const s = Math.max(0, this.seconds()),
      hr = Math.floor(s / 3600),
      mi = Math.floor(s / 60) % 60;
    const t = [hr ? `${hr} ${hr === 1 ? 'hour' : 'hours'}` : '', mi || !hr ? `${mi} ${mi === 1 ? 'minute' : 'minutes'}` : ''].filter(Boolean).join(' ');
    const p = this.phase();
    return p === 'over' ? `Overtime, ${t}` : p === 'lunch' ? `${t} left of lunch` : `${t} left in your shift`;
  }

  private paint(): void {
    const t = this.text(),
      p = this.phase();
    clear(this.digits);
    t.split(':').forEach((part, i) => {
      if (i) this.digits.append(h('span', { class: 'fcol' }, ':'));
      this.digits.append(h('span', { class: 'fdg' }, part));
    });
    this.digits.setAttribute('aria-label', this.spoken());
    this.word.textContent = p === 'lunch' ? F.lunch : p === 'over' ? F.otT : '';
    this.sClock.textContent = t;
    if (p !== this.lastPhase) {
      this.lastPhase = p;
      this.renderStrip();
    }
  }

  private tick(): void {
    if (this.ended()) {
      this.end();
      this.endedFns.forEach((fn) => fn());
      return;
    } // Time out reached (Overtime off) or Overtime until reached
    this.paint();
    this.syncMascot();
  }
  private syncMascot(): void {
    const want = this.phase() === 'lunch' ? 'break' : 'focus';
    if (this.mascot.state !== want) this.mascot.set(want);
  }

  /** Called once after the listeners are set: a shift left on before a restart continues; one that ended meanwhile says so. */
  resume(): void {
    if (!this.wasOn) return;
    this.wasOn = false;
    if (this.ended()) {
      this.save();
      this.endedFns.forEach((fn) => fn());
    } else this.start();
  }
  onEnded(fn: () => void): void {
    this.endedFns.add(fn);
  }

  /** Starts the shift. After Time out it does not start and sets the notice. */
  start(): boolean {
    if (this.active) return true;
    this.notice = '';
    if (this.ended()) {
      this.notice = F.over;
      this.emit();
      return false;
    }
    this.active = true;
    this.err = '';
    this.adding = false;
    window.clearInterval(this.timer);
    this.timer = window.setInterval(() => this.tick(), 1000);
    this.clock.hidden = false;
    this.card.hidden = false;
    this.strip.hidden = false;
    this.userCollapsed = false;
    this.lastPhase = this.phase();
    this.paint();
    this.renderTasks();
    this.syncMascot();
    this.save();
    this.emit();
    return true;
  }
  end(): void {
    if (!this.active) return;
    this.active = false;
    this.expanded = false;
    window.clearInterval(this.timer);
    this.clock.hidden = true;
    this.card.hidden = true;
    this.strip.hidden = true;
    this.closeDlg(false);
    this.mascot.set('idle');
    this.save();
    this.emit();
  }
  /** Dev panel: pretend it is a time of day, or jump to a point in the shift. */
  pretend(min: number | null): void {
    this.skew = min === null ? 0 : min * 60 - (this.now() - this.skew);
    if (this.active) {
      this.paint();
      this.syncMascot();
    }
  }
  jump(to: 'lunch' | 'overtime' | 'end'): void {
    if (to !== 'lunch' && !this.shift.ot) {
      this.shift.ot = true;
      if (this.shift.otUntil <= this.shift.tout) this.shift.otUntil = Math.min(1439, this.shift.tout + 150);
    } // the dev jump needs Overtime on
    const target = to === 'lunch' ? this.lunchS + 5 : to === 'overtime' ? this.toutS + 5 : this.endS - 5;
    this.skew = target - (this.now() - this.skew);
    if (!this.active) this.start();
    this.paint();
    this.syncMascot();
  }

  // ---------- tasks (max 5) ----------
  private renderTasks(): void {
    const compact = this.card.classList.contains('compact');
    const shown = compact && !this.expanded ? this.tasks.slice(0, 3) : this.tasks;
    const ul = h(
      'ul',
      { class: 'ftl' },
      ...shown.map((k) => {
        const box = h(
          'button',
          {
            class: 'fcb',
            type: 'button',
            role: 'checkbox',
            'aria-checked': String(k.done),
            'aria-label': k.t,
            onclick: () => {
              this.ticked.add(k.id);
              tasksStore.state(k.id, k.done ? 'open' : 'done');
            },
          },
          k.done ? icon('check') : null,
        );
        return h('li', { class: 'ftk' + (k.done ? ' done' : '') }, box, h('span', { class: 'ft' }, k.t));
      }),
    );
    const tail: Node[] = [];
    if (compact) {
      if (this.tasks.length > 3)
        tail.push(
          h(
            'button',
            {
              class: 'fmore',
              type: 'button',
              'aria-expanded': String(this.expanded),
              onclick: () => {
                this.expanded = !this.expanded;
                this.renderTasks();
              },
            },
            this.expanded ? F.less : F.more(this.tasks.length - 3),
          ),
        );
    } else if (this.adding) {
      const input = h('input', { class: 'fadd-in', type: 'text', placeholder: F.addPh, 'aria-label': F.addPh, maxlength: '60' });
      const done = (save: boolean) => {
        const v = input.value.trim();
        this.adding = false;
        if (save && v) tasksStore.add(v);
        this.renderTasks();
      };
      input.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') {
          e.preventDefault();
          done(true);
        } else if (e.key === 'Escape') {
          e.stopPropagation();
          done(false);
        }
      });
      input.addEventListener('blur', () => {
        if (this.adding) done(true);
      });
      tail.push(h('div', { class: 'fadd' }, icon('add'), input));
      setTimeout(() => input.focus());
    } else if (this.tasks.length < MAX_TASKS)
      tail.push(
        h(
          'button',
          {
            class: 'fadd',
            type: 'button',
            onclick: () => {
              this.adding = true;
              this.renderTasks();
            },
          },
          icon('add'),
          F.add,
        ),
      ); // 5 shown: no Add a task
    this.list.replaceChildren(h('div', { class: 'fthead' }, h('b', {}, F.tasks)), ul, ...tail);
    this.renderStrip();
  }
  /** Notch mode shows the first three tasks only. */
  setCompact(on: boolean): void {
    this.card.classList.toggle('compact', on);
    if (!on) this.expanded = false;
    this.renderTasks();
  }

  // ---------- strip above the chat box ----------
  /** The chat tells the strip it is busy (dictating, making an answer, showing an error): the strip folds to one line meanwhile. */
  setForced(on: boolean): void {
    if (on !== this.forced) {
      this.forced = on;
      this.renderStrip();
    }
  }
  private endText(): string {
    const sh = this.shift,
      p = this.phase();
    return p === 'lunch' ? F.backAt(fmtTime(sh.lunch + sh.lunchLen, sh.fmt)) : p === 'over' ? F.until(fmtTime(sh.otUntil, sh.fmt)) : F.endsAt(fmtTime(sh.tout, sh.fmt));
  }
  private renderStrip(): void {
    const collapsed = this.userCollapsed || this.forced,
      p = this.phase();
    this.strip.dataset.collapsed = String(collapsed);
    this.sClock.textContent = this.text();
    const head = h(
      'div',
      { class: 'fs-h' },
      icon('timer'),
      this.sClock,
      p !== 'work' ? h('span', { class: 'fs-chip' }, p === 'lunch' ? F.lunch : F.otT) : null,
      h('span', { class: 'fs-end' }, this.endText()),
      h('span', { class: 'fs-sp' }),
      h('button', { class: 'fs-btn', type: 'button', onclick: () => this.askStop() }, F.endBtn),
      h(
        'button',
        {
          class: 'fs-x',
          type: 'button',
          'aria-expanded': String(!collapsed),
          'aria-label': collapsed ? F.showTasks : F.hideTasks,
          title: collapsed ? F.showTasks : F.hideTasks,
          onclick: () => {
            this.userCollapsed = !collapsed;
            this.forced = false;
            this.renderStrip();
          },
        },
        icon('chevron-right'),
      ),
    );
    if (collapsed) {
      this.strip.replaceChildren(head);
      return;
    }
    const open = tasksStore.open().length,
      extra = Math.max(0, open - this.tasks.filter((k) => !k.done).length);
    const rows = this.tasks.map((k) =>
      h(
        'div',
        { class: 'fs-t' + (k.done ? ' done' : '') },
        h(
          'button',
          {
            class: 'fcb',
            type: 'button',
            role: 'checkbox',
            'aria-checked': String(k.done),
            'aria-label': k.t,
            onclick: () => {
              this.ticked.add(k.id);
              tasksStore.state(k.id, k.done ? 'open' : 'done');
            },
          },
          k.done ? icon('check') : null,
        ),
        h('span', {}, k.t),
      ),
    );
    this.strip.replaceChildren(head, ...rows);
    if (extra) this.strip.append(h('div', { class: 'fs-more' }, F.more(extra)));
  }

  // ---------- stop dialog ----------
  askStop(): void {
    this.dlgFrom = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    clear(this.dlg);
    this.dlg.append(
      h(
        'div',
        { class: 'modal dlg-box', tabindex: '-1', role: 'dialog', 'aria-modal': 'true', 'aria-label': F.stopTitle },
        h(
          'div',
          { class: 'dlg' },
          h('h2', {}, F.stopTitle),
          h('p', {}, F.stopBody),
          h(
            'div',
            { class: 'dlg-actions' },
            h('button', { class: 'btn ghost', type: 'button', onclick: () => this.closeDlg() }, F.cancel),
            h('button', { class: 'btn primary danger', type: 'button', onclick: () => this.end() }, F.end),
          ),
        ),
      ),
    );
    this.dlg.hidden = false;
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        this.dlg.dataset.open = 'true';
      }),
    );
    this.dlg.querySelector<HTMLElement>('.modal')?.focus();
  }
  private closeDlg(refocus = true): void {
    this.dlg.dataset.open = 'false';
    window.setTimeout(() => {
      if (this.dlg.dataset.open === 'false') {
        this.dlg.hidden = true;
        clear(this.dlg);
      }
    }, 160);
    if (refocus) this.dlgFrom?.focus();
  }
  private dlgKeys(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      e.stopPropagation();
      this.closeDlg();
      return;
    }
    if (e.key !== 'Tab') return;
    const items = [...this.dlg.querySelectorAll<HTMLElement>('button')];
    const first = items[0],
      last = items[items.length - 1];
    if (e.shiftKey && document.activeElement === first) {
      e.preventDefault();
      last.focus();
    } else if (!e.shiftKey && document.activeElement === last) {
      e.preventDefault();
      first.focus();
    }
  }
}

// ---------- Menu, Focus pane ----------
export function buildFocusPane(f: Focus, again: () => void, started: () => void): HTMLElement {
  const S = f.shift;
  const apply = (next: Partial<Shift>): void => {
    const cand = { ...S, ...next };
    f.notice = '';
    f.err = check(cand);
    if (!f.err) {
      Object.assign(S, cand);
      f.save();
    }
    again();
  };
  const row = (title: string, desc: string, ...ctl: Node[]) =>
    h(
      'li',
      { class: 'setting-row' },
      h('div', { class: 'setting-text' }, h('span', { class: 'setting-title' }, title), h('span', { class: 'setting-desc' }, desc)),
      h('div', { class: 'frow-ctl' }, ...ctl),
    );
  const sw = (label: string, on: boolean, set: (v: boolean) => void) =>
    h('button', { class: 'switch', type: 'button', role: 'switch', 'aria-checked': String(on), 'aria-label': label, onclick: () => set(!on) }, h('span', { class: 'switch-knob' }));
  const section = (title: string, ...rows: Node[]) => h('section', { class: 'setting-section' }, title ? h('h3', {}, title) : null, h('ul', { class: 'setting-list' }, ...rows));

  const time = (label: string, get: () => number, set: (m: number) => void): HTMLElement => {
    const m = get(),
      pm = m >= 720;
    const input = h('input', { class: 'ftt', type: 'text', inputmode: 'numeric', value: fmtTime(m, S.fmt), 'aria-label': label, size: '5' });
    const commit = () => {
      const v = parseTime(input.value, S.fmt, pm);
      if (v === null) {
        f.err = F.errTime;
        again();
        return;
      }
      if (v !== get()) set(v);
      else again();
    };
    input.addEventListener('change', commit);
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') input.blur();
    }); // blur fires change once, so the pane is not rebuilt twice
    const ap =
      S.fmt === '12'
        ? h(
            'div',
            { class: 'fap', role: 'radiogroup', 'aria-label': `${label} AM or PM` },
            ...(['AM', 'PM'] as const).map((t) =>
              h(
                'button',
                {
                  class: 'fap-b',
                  type: 'button',
                  role: 'radio',
                  'aria-checked': String((t === 'PM') === pm),
                  onclick: () => {
                    if ((t === 'PM') !== pm) set(pm ? m - 720 : m + 720);
                  },
                },
                t,
              ),
            ),
          )
        : null;
    return h('div', { class: 'ftc' }, input, ap);
  };
  const fmtGroup = h(
    'div',
    { class: 'seg-group', role: 'radiogroup', 'aria-label': F.fmt },
    ...(
      [
        ['12', F.h12],
        ['24', F.h24],
      ] as const
    ).map(([v, t]) => {
      const r = h('input', { type: 'radio', name: 'tfmt', value: v, class: 'radio-native', 'data-k': 'tfmt-' + v });
      r.checked = S.fmt === v;
      r.addEventListener('change', () => {
        S.fmt = v;
        f.save();
        f.err = '';
        again();
      });
      return h('label', { class: 'seg' }, r, t);
    }),
  );

  return h(
    'div',
    { class: 'mw-settings focus-pane' },
    section(
      '',
      row(
        F.switchT,
        F.switchD,
        sw(F.switchT, f.active, (on) => {
          if (on) {
            if (f.start()) started();
          } else {
            f.notice = '';
            f.end();
          }
          again();
        }),
      ),
    ),
    f.notice ? h('p', { class: 'fnote', role: 'status' }, f.notice) : null,
    section(
      F.shift,
      row(F.fmt, F.fmtD, fmtGroup),
      row(
        F.tin,
        F.tinD,
        time(
          F.tin,
          () => S.tin,
          (v) => apply({ tin: v }),
        ),
      ),
      row(
        F.lunchS,
        F.lunchSD,
        time(
          F.lunchS,
          () => S.lunch,
          (v) => apply({ lunch: v, lunchLen: S.lunch + S.lunchLen - v }),
        ),
      ), // the end stays; the length follows
      row(
        F.lunchE,
        F.lunchED,
        time(
          F.lunchE,
          () => S.lunch + S.lunchLen,
          (v) => apply({ lunchLen: v - S.lunch }),
        ),
      ),
      row(
        F.tout,
        F.toutD,
        time(
          F.tout,
          () => S.tout,
          (v) => apply({ tout: v }),
        ),
      ),
    ),
    f.err ? h('p', { class: 'ferr', role: 'alert' }, f.err) : null,
    section(
      F.ot,
      row(
        F.otT,
        F.otD,
        sw(F.otT, S.ot, (v) => apply({ ot: v })),
      ),
      ...(S.ot
        ? [
            row(
              F.otUntil,
              F.otUntilD,
              time(
                F.otUntil,
                () => S.otUntil,
                (v) => apply({ otUntil: v }),
              ),
            ),
          ]
        : []),
    ),
  );
}
