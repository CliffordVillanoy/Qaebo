// Onboarding O1-O6 (UI plan v3 section 7.1). Mock data only: no real download, folder picker or model.
import { h, icon, clear } from './dom.js';
import type { Mascot } from './mascot.js';
import { setWindowLayout, cancelSetup } from './layout.js';
import { DATA_DIR } from './paths.js';

export type Step = 'setup' | 'welcome' | 'brain' | 'folder' | 'download' | 'provider';
const STEPS: Step[] = ['setup', 'welcome', 'brain', 'folder', 'download', 'provider'];
const COUNTED: Step[] = ['welcome', 'brain', 'folder', 'download']; // bundled path only
type Provider = 'lmstudio' | 'ollama';
type BrainId = 'quick' | 'balanced' | 'best';
interface Brain { id: BrainId; name: string; desc: string; size: string; gb: number; recommended?: boolean; heavy?: boolean }

const BRAINS: Brain[] = [
  { id: 'quick', name: 'Quick', desc: 'Fast on any computer', size: 'about 1 GB', gb: 1 },
  { id: 'balanced', name: 'Balanced', desc: 'Recommended for your PC', size: 'about 2.5 GB', gb: 2.5, recommended: true },
  { id: 'best', name: 'Best quality', desc: 'Needs a stronger PC', size: 'about 5 GB', gb: 5, heavy: true },
];

const FOLDERS = [
  { path: DATA_DIR, free: '240 GB free', freeGb: 240, warn: '', err: '' },
  // Sample folders that show the folder checks (FR-12). The real checks run in the app.
  { path: 'C:\\Users\\You\\OneDrive\\Qaebo', free: '86 GB free, OneDrive', freeGb: 86, warn: 'OneDrive may upload files in this folder.', err: '' },
  { path: 'C:\\Windows\\Qaebo', free: 'Windows folder', freeGb: 86, warn: '', err: 'Qaebo can not use this folder. Windows folders are not allowed.' },
  { path: 'C:\\Program Files\\Qaebo', free: 'Read-only', freeGb: 86, warn: '', err: 'Qaebo can not save here. This folder is read-only.' },
  { path: 'D:\\CON', free: 'Reserved name', freeGb: 86, warn: '', err: 'Qaebo can not use this name. Choose another folder name.' },
];

const KEY = 'qaebo-proto-onboarding';
const TOTAL = COUNTED.length;
const TICK_MS = 100;
const DOWNLOAD_TICKS = 110; // about 11 s of mock download

export class Onboarding {
  readonly el = h('section', { class: 'ob', 'aria-label': 'Set up Qaebo', 'data-open': 'false', hidden: true });
  private step: Step = 'setup';
  private provider: Provider | null = null;
  private mode: 'bundled' | 'provider' | null = null;
  private brain: BrainId = 'balanced';
  private folder = 0;
  private pickingFolder = false;
  private pending = 0; // folder highlighted in the picker, applied by Select
  private heavyAsked = false;
  private importing = false;
  private progress = 0; // 0..1
  private paused = false;
  private phase: 'download' | 'check' | 'done' = 'download';
  private timer = 0;
  private mascot: Mascot;
  private onDone: () => void;

  constructor(mascot: Mascot, onDone: () => void) {
    this.mascot = mascot;
    this.onDone = onDone;
    try {
      const saved = JSON.parse(localStorage.getItem(KEY) ?? '{}');
      if (STEPS.includes(saved.step)) this.step = saved.step === 'download' ? 'folder' : saved.step; // resume at the last completed step
      if (BRAINS.some((b) => b.id === saved.brain)) this.brain = saved.brain;
      if (saved.folder >= 0 && saved.folder < FOLDERS.length) this.folder = saved.folder;
    } catch { /* first run */ }
  }

  /** True when onboarding was finished earlier. */
  static isDone(): boolean {
    try { return JSON.parse(localStorage.getItem(KEY) ?? '{}').done === true; } catch { return false; }
  }

  static reset(): void { try { localStorage.removeItem(KEY); } catch { /* ignore */ } }

  private save(extra: object = {}): void {
    try { localStorage.setItem(KEY, JSON.stringify({ step: this.step, brain: this.brain, folder: this.folder, ...extra })); } catch { /* ignore */ }
  }

  start(from?: Step): void {
    if (from) this.step = from;
    this.hidden(false);
    this.render();
    requestAnimationFrame(() => requestAnimationFrame(() => { this.el.dataset.open = 'true'; }));
  }

  hide(then?: () => void): void {
    window.clearInterval(this.timer);
    this.mascot.setLoading(false);
    delete this.el.parentElement?.dataset.ob;
    this.el.dataset.open = 'false';
    const ms = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--dur-slow')) || 0;
    window.setTimeout(() => { this.hidden(true); then?.(); }, ms);
  }

  private hidden(v: boolean): void { this.el.hidden = v; }

  get active(): boolean { return !this.el.hidden; }

  /** Dev panel: jump straight to a step. */
  jump(n: Step): void {
    window.clearInterval(this.timer); window.clearTimeout(this.timer);
    this.importing = false; this.paused = false; this.pickingFolder = false;
    if (n === 'download') { this.step = 'folder'; this.hidden(false); this.beginDownload(); } else { this.step = n; this.hidden(false); this.render(); }
    requestAnimationFrame(() => requestAnimationFrame(() => { this.el.dataset.open = 'true'; }));
  }

  private go(step: Step): void {
    window.clearInterval(this.timer);
    this.step = step;
    this.pickingFolder = false;
    if (step !== 'download') this.save();
    this.render();
  }

  // ---------- rendering ----------
  private render(): void {
    clear(this.el);
    const s = this.step;
    const head = h('div', { class: 'ob-head' },
      h('h2', { class: 'ob-title' + (this.finished() ? ' ok' : ''), tabindex: '-1' }, this.title()),
      COUNTED.includes(s) && !this.finished() ? h('span', { class: 'ob-count' }, `${COUNTED.indexOf(s) + 1} of ${TOTAL}`) : null);
    const body = h('div', { class: 'ob-body' }, ...this.body());
    this.el.append(head, body, h('div', { class: 'ob-actions' }, ...this.actions()));
    this.el.querySelector<HTMLElement>('.ob-title')?.focus();
    const win = this.el.parentElement;
    if (win) win.dataset.ob = s === 'setup' ? 'card' : s === 'download' ? 'below' : 'center';
    setWindowLayout(s === 'setup');
    this.mascot.setLoading(s === 'download' && this.phase !== 'done');
    this.mascot.set(s === 'download' ? (this.phase === 'done' ? 'success' : 'working') : 'idle');
  }

  private finished(): boolean { return this.step === 'download' && this.phase === 'done'; }

  private title(): string {
    switch (this.step) {
      case 'setup': return 'Choose Qaebo setup';
      case 'welcome': return 'Hi, I’m Qaebo.';
      case 'brain': return 'Choose Qaebo’s AI model';
      case 'folder': return this.pickingFolder ? 'Select a folder' : 'Choose a storage folder';
      case 'download': return this.finished() ? 'Qaebo’s setup is successful' : this.importing ? 'Adding your AI model file' : 'Getting the AI model';
      default: return 'Choose an AI model provider';
    }
  }

  private body(): Node[] {
    switch (this.step) {
      case 'setup': return [this.radios('Setup', [['bundled', 'Bundled AI model'], ['provider', 'Connect to an AI model provider']], this.mode, (v) => { this.mode = v as 'bundled' | 'provider'; })];
      case 'welcome': return [h('p', {}, 'I am your testing assistant for all your software testing needs.'), h('p', { class: 'ob-strong' }, 'Everything stays on this computer.')];
      case 'brain': return this.bodyBrain();
      case 'folder': return this.bodyFolder();
      case 'download': return this.bodyDownload();
      default: return [this.radios('Provider', [['lmstudio', 'LM Studio'], ['ollama', 'Ollama']], this.provider, (v) => { this.provider = v as Provider; }, true)];
    }
  }

  /** Radio card list; re-renders on change and keeps focus on the chosen option. */
  private radios(label: string, opts: [string, string][], value: string | null, set: (v: string) => void, soon = false): Node {
    const list = h('div', { class: 'ob-list plain', role: 'radiogroup', 'aria-label': label });
    for (const [id, name] of opts) {
      const r = h('input', { type: 'radio', name: label, value: id, class: 'radio-native' });
      r.checked = value === id;
      r.addEventListener('change', () => { set(id); this.render(); this.el.querySelector<HTMLElement>(`input[value="${id}"]`)?.focus(); });
      list.append(h('label', { class: 'ob-card compact' }, r, h('span', { class: 'ob-radio', 'aria-hidden': 'true' }),
        h('span', { class: 'ob-text' }, h('span', { class: 'ob-name' }, name)), soon ? h('span', { class: 'ob-badge' }, 'Coming soon') : null));
    }
    return list;
  }

  private bodyBrain(): Node[] {
    const out: Node[] = [h('p', { class: 'muted' }, 'Everything stays on this computer.')];
    const list = h('div', { class: 'ob-list', role: 'radiogroup', 'aria-label': 'AI model' });
    for (const b of BRAINS) {
      const r = h('input', { type: 'radio', name: 'brain', value: b.id, class: 'radio-native' });
      r.checked = this.brain === b.id;
      r.addEventListener('change', () => { this.brain = b.id; this.heavyAsked = b.heavy === true; this.save(); this.render(); this.el.querySelector<HTMLElement>(`input[value="${b.id}"]`)?.focus(); });
      list.append(h('label', { class: 'ob-card' }, r, h('span', { class: 'ob-radio', 'aria-hidden': 'true' }),
        h('span', { class: 'ob-text' },
          h('span', { class: 'ob-name' }, b.name, b.recommended ? h('span', { class: 'ob-badge good' }, 'Recommended') : null),
          h('span', { class: 'ob-desc' }, `${b.desc} · ${b.size}`))));
    }
    out.push(list);
    if (this.heavyAsked && this.brain === 'best') {
      out.push(h('div', { class: 'nudge', role: 'status' }, h('span', { class: 'nudge-text' }, icon('error'), 'This may run slower on this device.'),
        h('span', { class: 'nudge-actions' },
          h('button', { class: 'btn ghost small', type: 'button', onclick: () => { this.brain = 'balanced'; this.heavyAsked = false; this.save(); this.render(); } }, 'Change'),
          h('button', { class: 'btn ghost small', type: 'button', onclick: () => { this.heavyAsked = false; this.render(); } }, 'Use anyway'))));
    }
    return out;
  }

  private bodyFolder(): Node[] {
    if (this.pickingFolder) return this.bodyPicker();
    const f = FOLDERS[this.folder];
    const need = BRAINS.find((b) => b.id === this.brain)!.gb + 1;
    const short = f.freeGb < need;
    const out: Node[] = [h('p', { class: 'muted' }, 'Qaebo keeps the AI model and your saved work here.'),
      h("div", { class: "ob-path" + (f.err ? " bad" : "") }, icon("folder"), h('span', { class: 'ob-path-text', title: f.path }, f.path),
        h('button', { class: 'btn ghost small', type: 'button', onclick: () => { this.pending = this.folder; this.pickingFolder = true; this.render(); } }, 'Browse…')),
      h('div', { class: 'ob-space' + (short ? ' short' : '') },
        h('div', { class: 'progress', role: 'img', 'aria-label': `Needs about ${need} GB of ${f.freeGb} GB free` }, h('span', { class: 'progress-fill', style: `width:${Math.min(100, (need / f.freeGb) * 100)}%` })),
        h('p', { class: 'ob-desc' }, `Needs about ${need} GB · ${f.freeGb} GB free on ${f.path[0]}:`)),
    ];
    if (this.folder !== 0) out.push(h('button', { class: 'btn ghost small ob-reset', type: 'button', onclick: () => { this.folder = 0; this.save(); this.render(); } }, 'Use the default folder'));
    if (f.warn) out.push(h('div', { class: 'nudge warn', role: 'status' }, icon('circle-help'), h('span', {}, f.warn)));
    if (f.err) out.push(h('div', { class: 'inline-msg error', role: 'alert' }, icon('error'), h('span', {}, f.err)));
    return out;
  }

  /** Stand-in for the Windows folder picker (the prototype has no file access). */
  private bodyPicker(): Node[] {
    const list = h('div', { class: 'ob-list plain', role: 'radiogroup', 'aria-label': 'Folder' });
    FOLDERS.forEach((o, i) => {
      const r = h('input', { type: 'radio', name: 'folder', class: 'radio-native' });
      r.checked = i === this.pending;
      r.addEventListener('change', () => { this.pending = i; this.render(); this.el.querySelector<HTMLElement>(`input[name="folder"]:checked`)?.focus(); });
      list.append(h('label', { class: 'ob-card compact' }, r, h('span', { class: 'ob-radio', 'aria-hidden': 'true' }),
        h('span', { class: 'ob-text' }, h('span', { class: 'ob-name' }, o.path), h('span', { class: 'ob-desc' }, o.free))));
    });
    return [list];
  }

  private bodyDownload(): Node[] {
    const b = BRAINS.find((x) => x.id === this.brain)!;
    const total = b.gb;
    const out: Node[] = [];
    if (this.phase === 'download') {
      const got = (this.progress * total).toFixed(1);
      const left = Math.max(1, Math.ceil(((1 - this.progress) * DOWNLOAD_TICKS * TICK_MS) / 1000));
      out.push(
        h('div', { class: 'progress', role: 'progressbar', 'aria-valuemin': '0', 'aria-valuemax': '100', 'aria-valuenow': String(Math.round(this.progress * 100)), 'aria-label': 'Download progress' }, h('span', { class: 'progress-fill', style: `width:${this.progress * 100}%` })),
        this.paused ? null : h('p', { class: 'ob-desc' }, `${got} of ${total} GB · 95 MB/s · about ${left} s left`));
      if (this.paused) out.push(h('div', { class: 'inline-msg', role: 'status' }, h('span', {}, `Download paused at ${Math.round(this.progress * 100)} %.`)));
    } else if (this.phase === 'check') {
      out.push(h('div', { class: 'progress indeterminate', role: 'progressbar', 'aria-label': 'Checking' }, h('span', { class: 'progress-fill' })),
        h('p', { class: 'ob-desc' }, this.progress < 1 ? 'Checking the file…' : 'Checking that the AI model works…'));
    } else {
      out.push(h('p', { class: 'muted' }, 'Saved in ' + FOLDERS[this.folder].path));
    }
    return out;
  }

  private actions(): Node[] {
    const primary = (label: string, fn: () => void, disabled = false) => h('button', { class: 'btn primary ob-btn', type: 'button', 'aria-disabled': disabled ? 'true' : undefined, onclick: () => { if (!disabled) fn(); } }, label);
    const secondary = (label: string, fn: () => void) => h('button', { class: 'btn secondary', type: 'button', onclick: fn }, label);
    const link = (label: string, fn: () => void) => h('button', { class: 'btn ghost small ob-link', type: 'button', onclick: fn }, label);
    switch (this.step) {
      case 'setup': return [h('button', { class: 'btn ghost ob-cancel', type: 'button', onclick: () => cancelSetup() }, 'Cancel'), primary('Next', () => this.go(this.mode === 'provider' ? 'provider' : 'welcome'), this.mode === null)];
      case 'welcome': return [secondary('Back', () => this.go('setup')), primary('Next', () => this.go('brain'))];
      case 'brain': return [link('I already have a file…', () => { this.importing = true; this.go('folder'); }), secondary('Back', () => this.go('welcome')), primary('Next', () => this.go('folder'))];
      case 'folder': {
        if (this.pickingFolder) return [secondary('Cancel', () => { this.pickingFolder = false; this.render(); }), primary('Select', () => { this.folder = this.pending; this.pickingFolder = false; this.save(); this.render(); })];
        const need = BRAINS.find((b) => b.id === this.brain)!.gb + 1;
        const f = FOLDERS[this.folder];
        const low = f.freeGb < need || !!f.err;
        if (f.warn) return [secondary('Back', () => { this.importing = false; this.go('brain'); }), secondary('Choose another folder', () => { this.pending = this.folder; this.pickingFolder = true; this.render(); }), primary('Continue', () => this.beginDownload())];
        return [secondary('Back', () => { this.importing = false; this.go('brain'); }), primary(this.importing ? 'Add file' : 'Download', () => this.beginDownload(), low)];
      }
      case 'download':
        if (this.phase === 'download') return [secondary('Cancel', () => { this.importing = false; this.go('brain'); }), primary(this.paused ? 'Resume' : 'Pause', () => { this.paused = !this.paused; this.paused ? window.clearInterval(this.timer) : this.runDownload(); this.render(); })];
        if (this.phase === 'check') return this.importing ? [secondary('Cancel', () => { this.importing = false; this.go('brain'); })] : [];
        return [primary('Meet Qaebo', () => { this.save({ done: true }); setWindowLayout(false); this.onDone(); })];
      default: return [secondary('Back', () => this.go('setup')), primary('Next', () => { /* providers are not available yet */ }, true)];
    }
  }

  // ---------- mock download / import ----------
  private beginDownload(): void {
    this.step = 'download'; this.progress = 0; this.paused = false; this.phase = this.importing ? 'check' : 'download';
    this.save({ step: 'folder' });
    this.render();
    if (this.phase === 'check') this.runCheck(); else this.runDownload();
  }

  private runDownload(): void {
    this.timer = window.setInterval(() => {
      this.progress = Math.min(1, this.progress + 1 / DOWNLOAD_TICKS);
      if (this.progress >= 1) { window.clearInterval(this.timer); this.phase = 'check'; this.runCheck(); return; }
      this.updateProgress();
    }, TICK_MS);
  }

  private runCheck(): void {
    this.phase = 'check'; this.progress = 0; this.render();
    this.timer = window.setTimeout(() => {
      this.progress = 1; this.render(); // "Checking that the AI model works…"
      this.timer = window.setTimeout(() => { this.phase = 'done'; this.render(); }, 1600);
    }, 1200);
  }

  /** Update the bar and text without rebuilding, so buttons keep focus while downloading. */
  private updateProgress(): void {
    const fill = this.el.querySelector<HTMLElement>('.progress-fill');
    const bar = this.el.querySelector<HTMLElement>('.progress');
    if (!fill || !bar) return;
    fill.style.width = `${this.progress * 100}%`;
    bar.setAttribute('aria-valuenow', String(Math.round(this.progress * 100)));
    const b = BRAINS.find((x) => x.id === this.brain)!;
    const left = Math.max(1, Math.ceil(((1 - this.progress) * DOWNLOAD_TICKS * TICK_MS) / 1000));
    const text = this.el.querySelector<HTMLElement>('.ob-body .ob-desc');
    if (text) text.textContent = `${(this.progress * b.gb).toFixed(1)} of ${b.gb} GB · 95 MB/s · about ${left} s left`;
  }
}
