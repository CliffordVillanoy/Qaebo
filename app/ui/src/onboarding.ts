// Onboarding O1-O6 (UI plan v3 section 7.1). Mock data only: no real download, folder picker or model.
import { h, icon, clear } from './dom.js';
import type { Mascot } from './mascot.js';
import { setWindowLayout, cancelSetup } from './layout.js';
import { ERRORS, buildError } from './nudges.js';
import { api, errorCardFor, fit, folderInfo, fraction, isHeavy, isRecommended, megabytesPerSecond, refreshFit } from './modelapi.js';
import type { FolderCheck, FolderInfo, Result } from './modelapi.js';
import { buildUnknownFile } from './brain.js';
import { DATA_DIR } from './paths.js';

export type Step = 'setup' | 'welcome' | 'brain' | 'folder' | 'download' | 'provider';
const STEPS: Step[] = ['setup', 'welcome', 'brain', 'folder', 'download', 'provider'];
const COUNTED: Step[] = ['welcome', 'brain', 'folder', 'download']; // bundled path only
type Provider = 'lmstudio' | 'ollama';
type BrainId = 'quick' | 'balanced' | 'best';
interface Brain {
  id: BrainId;
  name: string;
  desc: string;
  size: string;
  gb: number;
  recommended?: boolean;
  heavy?: boolean;
}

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
  private chosen: FolderInfo | null = null; // the core's checked folder; null in a plain browser, where the sample folders apply
  private pickingFolder = false;
  private pending = 0; // folder highlighted in the picker, applied by Select
  private heavyAsked = false;
  private importing = false;
  private progress = 0; // 0..1
  private paused = false;
  private phase: 'download' | 'check' | 'done' | 'failed' | 'unknown' = 'download';
  private unknown: { sha256: string; name: string } | null = null;
  private failure: 'damaged' | 'server' | 'save' | null = null;
  private real = false; // true while the real model manager is doing the download
  private sample = { bytes: 0, at: 0, speed: 0 };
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
    } catch {
      /* first run */
    }
    if (api.available()) {
      void refreshFit().then(() => {
        if (this.active && this.step === 'brain') this.render();
      });
      void this.showFolder(api.defaultFolder());
    }
  }

  /** True when onboarding was finished earlier. */
  static isDone(): boolean {
    try {
      return JSON.parse(localStorage.getItem(KEY) ?? '{}').done === true;
    } catch {
      return false;
    }
  }

  static reset(): void {
    try {
      localStorage.removeItem(KEY);
    } catch {
      /* ignore */
    }
  }

  private save(extra: object = {}): void {
    try {
      localStorage.setItem(KEY, JSON.stringify({ step: this.step, brain: this.brain, folder: this.folder, ...extra }));
    } catch {
      /* ignore */
    }
  }

  start(from?: Step): void {
    if (from) this.step = from;
    this.hidden(false);
    this.render();
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        this.el.dataset.open = 'true';
      }),
    );
  }

  hide(then?: () => void): void {
    window.clearInterval(this.timer);
    this.mascot.setLoading(false);
    delete this.el.parentElement?.dataset.ob;
    this.el.dataset.open = 'false';
    const ms = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--dur-slow')) || 0;
    window.setTimeout(() => {
      this.hidden(true);
      then?.();
    }, ms);
  }

  private hidden(v: boolean): void {
    this.el.hidden = v;
  }

  get active(): boolean {
    return !this.el.hidden;
  }

  /** Dev panel: jump straight to a step. */
  jump(n: Step): void {
    window.clearInterval(this.timer);
    window.clearTimeout(this.timer);
    this.importing = false;
    this.paused = false;
    this.pickingFolder = false;
    if (n === 'download') {
      this.step = 'folder';
      this.hidden(false);
      this.beginDownload();
    } else {
      this.step = n;
      this.hidden(false);
      this.render();
    }
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        this.el.dataset.open = 'true';
      }),
    );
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
    const head = h(
      'div',
      { class: 'ob-head' },
      h('h2', { class: 'ob-title' + (this.finished() ? ' ok' : ''), tabindex: '-1' }, this.title()),
      COUNTED.includes(s) && !this.finished() ? h('span', { class: 'ob-count' }, `${COUNTED.indexOf(s) + 1} of ${TOTAL}`) : null,
    );
    const body = h('div', { class: 'ob-body' }, ...this.body());
    this.el.append(head, body, h('div', { class: 'ob-actions' }, ...this.actions()));
    this.el.querySelector<HTMLElement>('.ob-title')?.focus();
    const win = this.el.parentElement;
    if (win) win.dataset.ob = s === 'setup' ? 'card' : s === 'download' ? 'below' : 'center';
    setWindowLayout(s === 'setup');
    this.mascot.setLoading(s === 'download' && (this.phase === 'download' || this.phase === 'check'));
    this.mascot.set(s === 'download' ? (this.phase === 'done' ? 'success' : this.phase === 'failed' ? 'problem' : 'working') : 'idle');
  }

  private finished(): boolean {
    return this.step === 'download' && this.phase === 'done';
  }

  private title(): string {
    switch (this.step) {
      case 'setup':
        return 'Choose Qaebo setup';
      case 'welcome':
        return 'Hi, I’m Qaebo.';
      case 'brain':
        return 'Choose Qaebo’s AI model';
      case 'folder':
        return this.pickingFolder ? 'Select a folder' : 'Choose a storage folder';
      case 'download':
        return this.finished() ? 'Qaebo’s setup is successful' : this.importing ? 'Adding your AI model file' : 'Getting the AI model';
      default:
        return 'Choose an AI model provider';
    }
  }

  private body(): Node[] {
    switch (this.step) {
      case 'setup':
        return [
          this.radios(
            'Setup',
            [
              ['bundled', 'Bundled AI model'],
              ['provider', 'Connect to an AI model provider'],
            ],
            this.mode,
            (v) => {
              this.mode = v as 'bundled' | 'provider';
            },
          ),
        ];
      case 'welcome':
        return [h('p', {}, 'I am your testing assistant for all your software testing needs.'), h('p', { class: 'ob-strong' }, 'Everything stays on this computer.')];
      case 'brain':
        return this.bodyBrain();
      case 'folder':
        return this.bodyFolder();
      case 'download':
        return this.bodyDownload();
      default:
        return [
          this.radios(
            'Provider',
            [
              ['lmstudio', 'LM Studio'],
              ['ollama', 'Ollama'],
            ],
            this.provider,
            (v) => {
              this.provider = v as Provider;
            },
            true,
          ),
        ];
    }
  }

  /** Radio card list; re-renders on change and keeps focus on the chosen option. */
  private radios(label: string, opts: [string, string][], value: string | null, set: (v: string) => void, soon = false): Node {
    const list = h('div', { class: 'ob-list plain', role: 'radiogroup', 'aria-label': label });
    for (const [id, name] of opts) {
      const r = h('input', { type: 'radio', name: label, value: id, class: 'radio-native' });
      r.checked = value === id;
      r.addEventListener('change', () => {
        set(id);
        this.render();
        this.el.querySelector<HTMLElement>(`input[value="${id}"]`)?.focus();
      });
      list.append(
        h(
          'label',
          { class: 'ob-card compact' },
          r,
          h('span', { class: 'ob-radio', 'aria-hidden': 'true' }),
          h('span', { class: 'ob-text' }, h('span', { class: 'ob-name' }, name)),
          soon ? h('span', { class: 'ob-badge' }, 'Coming soon') : null,
        ),
      );
    }
    return list;
  }

  /** The line under each name. With the machine check loaded, "Recommended for your PC" follows the badge. */
  private descFor(b: Brain): string {
    if (!fit.loaded) return b.desc;
    if (isRecommended(b.id, false)) return 'Recommended for your PC';
    return b.id === 'balanced' ? 'Good for most work' : b.desc;
  }

  private bodyBrain(): Node[] {
    const out: Node[] = [h('p', { class: 'muted' }, 'Everything stays on this computer.')];
    const list = h('div', { class: 'ob-list', role: 'radiogroup', 'aria-label': 'AI model' });
    for (const b of BRAINS) {
      const r = h('input', { type: 'radio', name: 'brain', value: b.id, class: 'radio-native' });
      r.checked = this.brain === b.id;
      r.addEventListener('change', () => {
        this.brain = b.id;
        this.heavyAsked = isHeavy(b.id, b.heavy === true);
        this.save();
        this.render();
        this.el.querySelector<HTMLElement>(`input[value="${b.id}"]`)?.focus();
      });
      list.append(
        h(
          'label',
          { class: 'ob-card' },
          r,
          h('span', { class: 'ob-radio', 'aria-hidden': 'true' }),
          h(
            'span',
            { class: 'ob-text' },
            h('span', { class: 'ob-name' }, b.name, isRecommended(b.id, b.recommended === true) ? h('span', { class: 'ob-badge good' }, 'Recommended') : null),
            h('span', { class: 'ob-desc' }, `${this.descFor(b)} · ${b.size}`),
          ),
        ),
      );
    }
    out.push(list);
    if (this.heavyAsked && isHeavy(this.brain, this.brain === 'best')) {
      out.push(
        h(
          'div',
          { class: 'nudge', role: 'status' },
          h('span', { class: 'nudge-text' }, icon('error'), 'This may run slower on this device.'),
          h(
            'span',
            { class: 'nudge-actions' },
            h(
              'button',
              {
                class: 'btn ghost small',
                type: 'button',
                onclick: () => {
                  this.brain = (fit.loaded ? fit.recommended : 'balanced') as BrainId;
                  this.heavyAsked = false;
                  this.save();
                  this.render();
                },
              },
              'Change',
            ),
            h(
              'button',
              {
                class: 'btn ghost small',
                type: 'button',
                onclick: () => {
                  this.heavyAsked = false;
                  this.render();
                },
              },
              'Use anyway',
            ),
          ),
        ),
      );
    }
    return out;
  }

  /** The folder on screen: the core's checked folder in the app, the sample list in a plain browser. */
  private current(): FolderInfo {
    return this.chosen ?? FOLDERS[this.folder];
  }

  private isDefaultFolder(): boolean {
    return this.chosen ? this.chosen.path.toLowerCase() === DATA_DIR.toLowerCase() : this.folder === 0;
  }

  private async showFolder(check: Promise<Result<FolderCheck>>): Promise<void> {
    const result = await check;
    if (!result.ok) return;
    this.chosen = folderInfo(result.value);
    if (this.active && this.step === 'folder') this.render();
  }

  private async browseFolder(): Promise<void> {
    const picked = await api.pickFolder();
    if (picked.ok && picked.value) await this.showFolder(api.checkFolder(picked.value));
  }

  private browse(): void {
    if (api.available()) void this.browseFolder();
    else {
      this.pending = this.folder;
      this.pickingFolder = true;
      this.render();
    }
  }

  private useDefaultFolder(): void {
    if (api.available()) {
      void this.showFolder(api.defaultFolder());
      return;
    }
    this.folder = 0;
    this.save();
    this.render();
  }

  private bodyFolder(): Node[] {
    if (this.pickingFolder) return this.bodyPicker();
    const f = this.current();
    const need = BRAINS.find((b) => b.id === this.brain)!.gb + 1;
    const short = f.freeGb < need;
    const out: Node[] = [
      h('p', { class: 'muted' }, 'Qaebo keeps the AI model and your saved work here.'),
      h(
        'div',
        { class: 'ob-path' + (f.err ? ' bad' : '') },
        icon('folder'),
        h('span', { class: 'ob-path-text', title: f.path }, f.path),
        h('button', { class: 'btn ghost small', type: 'button', onclick: () => this.browse() }, 'Browse'),
      ),
      h(
        'div',
        { class: 'ob-space' + (short ? ' short' : '') },
        h(
          'div',
          { class: 'progress', role: 'img', 'aria-label': `Needs about ${need} GB of ${f.freeGb} GB free` },
          h('span', { class: 'progress-fill', style: `width:${Math.min(100, (need / f.freeGb) * 100)}%` }),
        ),
        h('p', { class: 'ob-desc' }, `Needs about ${need} GB · ${f.freeGb} GB free on ${f.path[0]}:`),
      ),
    ];
    if (!this.isDefaultFolder()) out.push(h('button', { class: 'btn ghost small ob-reset', type: 'button', onclick: () => this.useDefaultFolder() }, 'Use the default folder'));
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
      r.addEventListener('change', () => {
        this.pending = i;
        this.render();
        this.el.querySelector<HTMLElement>(`input[name="folder"]:checked`)?.focus();
      });
      list.append(
        h(
          'label',
          { class: 'ob-card compact' },
          r,
          h('span', { class: 'ob-radio', 'aria-hidden': 'true' }),
          h('span', { class: 'ob-text' }, h('span', { class: 'ob-name' }, o.path), h('span', { class: 'ob-desc' }, o.free)),
        ),
      );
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
        h(
          'div',
          { class: 'progress', role: 'progressbar', 'aria-valuemin': '0', 'aria-valuemax': '100', 'aria-valuenow': String(Math.round(this.progress * 100)), 'aria-label': 'Download progress' },
          h('span', { class: 'progress-fill', style: `width:${this.progress * 100}%` }),
        ),
      );
      if (!this.paused) out.push(h('p', { class: 'ob-desc' }, `${got} of ${total} GB · 95 MB/s · about ${left} s left`));
      if (this.paused) out.push(h('div', { class: 'inline-msg', role: 'status' }, h('span', {}, `Download paused at ${Math.round(this.progress * 100)} %.`)));
    } else if (this.phase === 'check') {
      out.push(
        h('div', { class: 'progress indeterminate', role: 'progressbar', 'aria-label': 'Checking' }, h('span', { class: 'progress-fill' })),
        h('p', { class: 'ob-desc' }, this.progress < 1 ? 'Checking the file…' : 'Checking that the AI model works…'),
      );
    } else if (this.phase === 'unknown' && this.unknown) {
      out.push(
        buildUnknownFile(
          () => void this.runImport(),
          () => void this.useUnknown(),
          this.unknown.name,
        ),
      );
    } else if (this.phase === 'failed') {
      const card = ERRORS.find((e) => e.id === this.failure) ?? ERRORS[0];
      out.push(
        buildError(
          card,
          (label) => this.onErrorButton(label),
          () => {
            this.importing = false;
            this.go('brain');
          },
        ),
      );
    } else {
      out.push(h('p', { class: 'muted' }, 'Saved in ' + this.current().path));
    }
    return out;
  }

  private actions(): Node[] {
    const primary = (label: string, fn: () => void, disabled = false) =>
      h(
        'button',
        {
          class: 'btn primary ob-btn',
          type: 'button',
          'aria-disabled': disabled ? 'true' : undefined,
          onclick: () => {
            if (!disabled) fn();
          },
        },
        label,
      );
    const secondary = (label: string, fn: () => void) => h('button', { class: 'btn secondary', type: 'button', onclick: fn }, label);
    const link = (label: string, fn: () => void) => h('button', { class: 'btn ghost small ob-link', type: 'button', onclick: fn }, label);
    switch (this.step) {
      case 'setup':
        return [
          h('button', { class: 'btn ghost ob-cancel', type: 'button', onclick: () => cancelSetup() }, 'Cancel'),
          primary('Next', () => this.go(this.mode === 'provider' ? 'provider' : 'welcome'), this.mode === null),
        ];
      case 'welcome':
        return [secondary('Back', () => this.go('setup')), primary('Next', () => this.go('brain'))];
      case 'brain':
        return [
          link('I already have a file…', () => {
            this.importing = true;
            this.go('folder');
          }),
          secondary('Back', () => this.go('welcome')),
          primary('Next', () => this.go('folder')),
        ];
      case 'folder': {
        if (this.pickingFolder)
          return [
            secondary('Cancel', () => {
              this.pickingFolder = false;
              this.render();
            }),
            primary('Select', () => {
              this.folder = this.pending;
              this.pickingFolder = false;
              this.save();
              this.render();
            }),
          ];
        const need = BRAINS.find((b) => b.id === this.brain)!.gb + 1;
        const f = this.current();
        const low = f.freeGb < need || !!f.err;
        if (f.warn)
          return [
            secondary('Back', () => {
              this.importing = false;
              this.go('brain');
            }),
            secondary('Choose another folder', () => this.browse()),
            primary('Continue', () => this.beginDownload()),
          ];
        return [
          secondary('Back', () => {
            this.importing = false;
            this.go('brain');
          }),
          primary(this.importing ? 'Add file' : 'Download', () => this.beginDownload(), low),
        ];
      }
      case 'download':
        if (this.phase === 'unknown') return [];
        if (this.phase === 'failed')
          return [
            secondary('Cancel', () => {
              this.importing = false;
              this.go('brain');
            }),
          ];
        if (this.phase === 'download')
          return [
            secondary('Cancel', () => {
              if (this.real) void api.pause();
              window.clearInterval(this.timer);
              this.importing = false;
              this.go('brain');
            }),
            primary(this.paused ? 'Resume' : 'Pause', () => this.togglePause()),
          ];
        if (this.phase === 'check')
          return this.importing
            ? [
                secondary('Cancel', () => {
                  if (this.real) void api.importCancel();
                  this.importing = false;
                  this.go('brain');
                }),
              ]
            : [];
        return [
          primary('Meet Qaebo', () => {
            this.save({ done: true });
            setWindowLayout(false);
            this.onDone();
          }),
        ];
      default:
        return [
          secondary('Back', () => this.go('setup')),
          primary(
            'Next',
            () => {
              /* providers are not available yet */
            },
            true,
          ),
        ];
    }
  }

  // ---------- mock download / import ----------
  /** The user pressed Download, Add file or Continue: the core confirms the folder first, then the flow starts. */
  private beginDownload(): void {
    if (!api.available() || !this.chosen) {
      this.startFlow();
      return;
    }
    void api.useFolder(this.chosen.path).then((result) => {
      if (result.ok) {
        this.chosen = { ...this.chosen!, path: result.value };
        this.startFlow();
        return;
      }
      if (result.error === 'not_allowed') {
        void this.showFolder(api.checkFolder(this.chosen!.path));
        return;
      }
      this.step = 'download';
      this.fail('save');
    });
  }

  private startFlow(): void {
    this.step = 'download';
    this.progress = 0;
    this.paused = false;
    this.phase = this.importing ? 'check' : 'download';
    this.save({ step: 'folder' });
    this.render();
    if (this.phase === 'check') {
      if (api.available()) void this.runImport();
      else this.runCheck();
    } else void this.runDownload();
  }

  /** Real download when the desktop app has a pinned file for this model; otherwise the prototype simulation. */
  private async runDownload(): Promise<void> {
    this.real = false;
    if (api.available()) {
      const started = await api.startDownload(this.brain);
      if (started.ok) {
        this.real = true;
        this.poll();
        return;
      }
      if (started.error !== 'not_pinned') {
        this.fail(errorCardFor(started.error));
        return;
      }
      // not_pinned: the owner has not supplied the real file yet, so the simulation keeps setup usable.
    }
    this.runSimulatedDownload();
  }

  private togglePause(): void {
    this.paused = !this.paused;
    window.clearInterval(this.timer);
    if (this.real) {
      void (this.paused ? api.pause() : api.resume());
      if (!this.paused) this.poll();
    } else if (!this.paused) {
      this.runSimulatedDownload();
    }
    this.render();
  }

  /** Reads the real download state twice a second. */
  private poll(): void {
    window.clearInterval(this.timer);
    this.sample = { bytes: 0, at: Date.now(), speed: 0 };
    this.timer = window.setInterval(async () => {
      const status = await api.status();
      if (!status.ok) return;
      const s = status.value;
      this.progress = fraction(s);
      const now = Date.now();
      this.sample = { bytes: s.received, at: now, speed: megabytesPerSecond(this.sample.bytes, s.received, now - this.sample.at) || this.sample.speed };
      if (s.phase === 'ready') {
        window.clearInterval(this.timer);
        void this.activate();
        return;
      }
      if (s.phase === 'failed') {
        window.clearInterval(this.timer);
        this.fail(errorCardFor(s.failure ?? 'other'));
        return;
      }
      this.updateProgress();
    }, 500);
  }

  /** The file is on disk and verified: run the self-test by starting the model (FR-06). */
  private async activate(): Promise<void> {
    this.phase = 'check';
    this.progress = 1;
    this.render(); // "Checking that the AI model works…"
    const result = await api.switchTo(this.brain);
    if (result.ok) {
      this.phase = 'done';
      this.render();
    } else this.fail(errorCardFor(result.error));
  }

  private fail(card: 'damaged' | 'server' | 'save'): void {
    window.clearInterval(this.timer);
    this.failure = card;
    this.phase = 'failed';
    this.render();
  }

  /** FR-05: pick a file, check it against the known list, and only use an unknown file after the self-test. */
  private async runImport(): Promise<void> {
    this.real = true;
    const picked = await api.pickFile();
    if (!picked.ok) {
      this.fail('save');
      return;
    }
    if (!picked.value) {
      this.step = 'folder';
      this.phase = 'download';
      this.render();
      return;
    } // closed the dialog without a file
    this.phase = 'check';
    this.progress = 0;
    this.render();
    const result = await api.importFile(picked.value);
    if (!result.ok) {
      this.fail('save');
      return;
    }
    const imported = result.value;
    if (imported.outcome === 'cancelled') return;
    if (imported.outcome === 'known' && imported.id) {
      this.brain = imported.id as BrainId;
      await this.activate();
      return;
    }
    this.unknown = { sha256: imported.sha256 ?? '', name: picked.value.split(/[\\/]/).pop() ?? picked.value };
    this.phase = 'unknown';
    this.render();
  }

  private async useUnknown(): Promise<void> {
    if (!this.unknown) return;
    this.phase = 'check';
    this.progress = 1;
    this.render();
    const accepted = await api.acceptUnknown(this.unknown.sha256);
    if (!accepted.ok) {
      this.fail(errorCardFor(accepted.error));
      return;
    }
    const switched = await api.switchTo(accepted.value);
    if (switched.ok) {
      this.phase = 'done';
      this.render();
    } else this.fail(errorCardFor(switched.error));
  }

  private onErrorButton(label: string): void {
    if (label === 'Use a file I already have') {
      this.importing = true;
      this.go('folder');
    } else if (label === 'Choose another folder') this.go('folder');
    else this.beginDownload(); // Download again, Try again, Resume
  }

  private runSimulatedDownload(): void {
    this.timer = window.setInterval(() => {
      this.progress = Math.min(1, this.progress + 1 / DOWNLOAD_TICKS);
      if (this.progress >= 1) {
        window.clearInterval(this.timer);
        this.phase = 'check';
        this.runCheck();
        return;
      }
      this.updateProgress();
    }, TICK_MS);
  }

  private runCheck(): void {
    this.phase = 'check';
    this.progress = 0;
    this.render();
    this.timer = window.setTimeout(() => {
      this.progress = 1;
      this.render(); // "Checking that the AI model works…"
      this.timer = window.setTimeout(() => {
        this.phase = 'done';
        this.render();
      }, 1600);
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
    const speed = this.real ? this.sample.speed : 95;
    const left = this.real ? (speed > 0 ? Math.max(1, Math.ceil(((1 - this.progress) * b.gb * 1000) / speed)) : 0) : Math.max(1, Math.ceil(((1 - this.progress) * DOWNLOAD_TICKS * TICK_MS) / 1000));
    const text = this.el.querySelector<HTMLElement>('.ob-body .ob-desc');
    if (text) text.textContent = `${(this.progress * b.gb).toFixed(1)} of ${b.gb} GB · ${Math.round(speed)} MB/s · about ${left} s left`;
  }
}
