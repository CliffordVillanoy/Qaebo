// Panel: companion menu (left) + chat (C1/C2) + minimal Settings (theme, motion). All AI behaviour is canned.
import { h, icon, clear } from './dom.js';
import { copy, type Mode } from './copy.js';
import { mockReply } from './mock.js';
import { settings, setSetting, reducedMotion } from './store.js';
import type { Mascot } from './mascot.js';
import { QUESTIONS, URGENT_COPY, makeCard, buildCard, buildQuestion, type Card } from './urgent.js';
import { addArtifact, guessCategory, titleFrom, isArtifactView, artInModal, artBack, buildArtifacts, buildCategories, buildSaveDialog, buildConfirm, type Host } from './artifacts.js';
import { buildFocusPane, type Focus } from './focus.js';
import { tasks, parseTask, buildTasksPane, editTask, dueText, todayIso } from './tasks.js';
import { notes, buildNotesPane, openNote, saveNotes, reloadNotes } from './notes.js';
import { toolApi, listedTool, TOOLS, type ToolId } from './toolapi.js';
import { buildHelpPane } from './help.js';
import { buildPrivacy } from './privacy.js';
import { buildLicences } from './licences.js';
import { brainState, brainDef, buildChangeBrain, buildFixBrain, buildDownload, buildChecking, buildUnknownFile, type BrainId } from './brain.js';
import { buildRestartScreen, buildBusy, buildRepairProgress, buildRepairResult, CHECK_COUNT } from './maintenance.js';
import { NUDGES, ERRORS, BLOCKING, buildNudge, buildError } from './nudges.js';
import type { Nudge } from './nudges.js';
import { flowApi, type FlowView } from './flowapi.js';
import { BUG_RE, BUG_COPY, bugQuestions, bugSummary, makeTicket, ticketText, buildTicket, type BugAnswers, type BugKey, type Ticket } from './bug.js';
import { DATA_DIR } from './paths.js';
import { api, errorCardFor, fraction } from './modelapi.js';
import { storage, onStorageError } from './storageapi.js';
import { loadAll } from './persist.js';
import { whenLabel } from './when.js';
import { chatApi, turnsFrom, type Health } from './chatapi.js';

interface Msg {
  role: 'user' | 'qaebo' | 'divider';
  text: string;
  acts?: { label: string; fn: () => void; ghost?: boolean }[];
  structured?: boolean;
  /** Set when the engine is writing a structured artifact: the result arrives whole, not word by word. */
  kind?: string;
  ext?: string;
  /** Shown under a test-data result; never part of Copy or Save. */
  note?: string;
  /** A request the core refused: kept on screen, not sent to the model again. */
  refused?: boolean;
  /** A request the app handled itself: never sent to the model. */
  local?: boolean;
  full?: string;
  resumable?: boolean;
  question?: boolean;
  summary?: (string | undefined)[];
  card?: Card;
  ticket?: Ticket;
  analysis?: boolean;
  savedId?: number;
  bare?: boolean;
}
/** The request for a script or a review, read from the instruction only (the text before a pasted script). */
const SCRIPT_RE = /^(review\b.*\b(script|code)\b|.*\bplaywright\b.*\b(script|test)s?\b|.*\bscript\b.*\bplaywright\b)/i;
const instructionOf = (text: string) => text.split(/[\n:]/)[0];
/** The safe option of a refusal fills the chat box with the starter for what was asked. */
const SAFE_STARTERS: Record<string, string> = { 'Test scripts': 'Write a Playwright script', 'Code reviews': 'Review my script' };

interface Flow {
  kind: 'urgent' | 'bug';
  /** Set when the core runs the flow (desktop app): it owns the questions and answers. */
  view?: FlowView;
  step: number;
  answers: (string | undefined)[];
  bug: BugAnswers;
  topic: string;
  chosen: number | null;
  typed: string;
  msg: Msg | null;
}
type View = 'chat' | 'settings' | string; // other strings = placeholder screens
type Dictation = 'idle' | 'permission' | 'listening' | 'processing' | 'blocked';

export interface Hooks {
  close(): void;
  isOpen(): boolean;
  finishedWhileClosed(): void;
  menuWindow?(open: boolean): void;
  errorWhileClosed?(title: string, blocking: boolean): void;
  hintWhileClosed?(): void;
}

export class Chat {
  readonly el = h('section', { class: 'panel', 'aria-label': 'Qaebo' });
  mode: Mode = 'test';
  view: View = 'chat';
  generating = false;
  brainTimer = 0;
  maintBusy = false;
  restartError = false;
  repairRuns = 0;
  dlgLocked = false;
  devRestartFails = false;
  devRepairNeedsYou = false;
  dictation: Dictation = 'idle';
  private msgs: Msg[] = [];
  private retryFlow = false; // the last live flow reply failed: Try again asks the core again
  private lastKind: 'urgent' | 'bug' = 'urgent';
  private safeStarter = 'Generate test data';
  private flow: Flow | null = null; // urgent-change or bug-ticket questions in progress
  private micAllowed = false;
  private timers: number[] = [];
  private lower = h('div', { class: 'lower' });
  private threadWrap = h('div', { class: 'thread-wrap', 'data-open': 'false' });
  private thread = h('div', { class: 'thread', role: 'log', 'aria-label': 'Conversation', 'aria-live': 'polite' });
  private inline = h('div', { class: 'inline-slot' });
  private tips = h('div', { class: 'tips-slot' });
  private tipsSeen = new Set<string>();
  private answers = 0;
  private input = h('textarea', { class: 'input', rows: '1', placeholder: copy.inputPlaceholder, 'aria-label': copy.inputLabel });
  private sendBtn = h('button', { class: 'btn primary send', type: 'button' });
  private micBtn = h('button', { class: 'icon-btn mic', type: 'button' });
  private micStatus = h('span', { class: 'mic-status', 'aria-live': 'polite' });
  private toast = h('div', { class: 'toast', role: 'status' });
  private toastTimer = 0;
  private extra = h('div', { class: 'extra' });
  private modal = h('div', { class: 'modal-backdrop', hidden: true, 'data-open': 'false' });
  private modalTimer = 0;
  private dlg = h('div', { class: 'modal-backdrop', hidden: true, 'data-open': 'false' });
  private dlgReturn: HTMLElement | null = null;

  private mascot: Mascot;
  private hooks: Hooks;
  private focus: Focus;

  constructor(mascot: Mascot, hooks: Hooks, focus: Focus) {
    this.focus = focus;
    this.mascot = mascot;
    this.hooks = hooks;
    // A save that fails shows the catalog card: "Could not save", or the repair box when the data is unreadable.
    if (chatApi.available) window.setInterval(() => void this.watchHealth(), 3000);
    onStorageError((code) => this.showError(code === 'needs_repair' ? 'repair' : 'save'));
    window.addEventListener('focus', () => {
      if (!storage.available) return;
      void reloadNotes().then((changed) => {
        if (changed && this.view === 'Notes') this.renderMenuWindow();
      });
    });
    const plus = h(
      'button',
      { class: 'icon-btn plus', type: 'button', title: 'Add', 'aria-label': 'Add', 'aria-haspopup': 'true', onclick: () => (this.addPop.hidden ? this.openAdd() : this.closeAdd()) },
      icon('add'),
    );
    this.plusBtn = plus;
    this.renderAdd();
    const box = h('div', { class: 'compose' }, plus, this.input, h('div', { class: 'compose-actions' }, this.micStatus, this.sendBtn, this.micBtn));
    this.threadWrap.append(this.thread);
    this.lower.append(this.toast, this.inline, this.tips, this.extra);
    this.el.append(this.addPop, this.head, h('div', { class: 'chatbox' }, this.threadWrap, this.focus.strip, box), this.lower);
    this.setThreadOpen(false);

    this.input.addEventListener('input', () => {
      this.autoGrow();
      this.syncSend();
    });
    this.input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
        e.preventDefault();
        this.submit();
      }
    });
    this.sendBtn.addEventListener('click', () => this.submit(true));
    this.micBtn.addEventListener('click', () => this.toggleDictation());
    this.el.addEventListener('keydown', (e) => this.shortcuts(e));
    document.body.append(this.modal, this.dlg);
    this.dlg.addEventListener('keydown', (e) => this.dlgKeys(e));
    this.dlg.addEventListener('pointerdown', (e) => {
      if (e.target === this.dlg && !this.dlgLocked) this.closeDialog();
    });
    this.modal.addEventListener('pointerdown', (e) => {
      if (e.target === this.modal) this.setView('chat');
    });
    this.modal.addEventListener('keydown', (e) => this.modalKeys(e));
    document.addEventListener('pointerdown', (e) => {
      if (!this.addPop.hidden && !this.addPop.contains(e.target as Node) && !this.plusBtn.contains(e.target as Node)) this.closeAdd(false);
    });
    this.renderAll();
  }

  /** Called when the panel opens. */
  onOpen(): void {
    this.focusInput();
    this.dueTodayNudge();
  }

  /** Once a day, the first time the chat opens: tell how many open tasks are due today (Q64). */
  private dueTodayNudge(): void {
    const day = todayIso(),
      KEY = 'qaebo-proto-dueday';
    if (localStorage.getItem(KEY) === day) return;
    const n = tasks.open().filter((k) => k.due === day).length;
    if (!n) return;
    localStorage.setItem(KEY, day);
    window.setTimeout(() => this.nudge('tasks', false, false, { text: `You have ${n} open task${n > 1 ? 's' : ''} due today.` }), 700);
  }

  focusInput(): void {
    if (this.view === 'chat') this.input.focus();
  }

  // ---------- keyboard ----------
  private shortcuts(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      e.stopPropagation();
      if (!this.addPop.hidden) this.closeAdd();
      else if (this.flow?.msg) this.cancelFlow();
      else if (this.generating) this.stopGenerating();
      else if (this.dictation === 'listening') this.stopDictation();
      else if (isArtifactView(this.view)) this.setView(artBack(this.view));
      else this.hooks.close();
      return;
    }
    if (e.altKey && ['1', '2', '3'].includes(e.key)) {
      e.preventDefault();
      this.setMode((['test', 'plan', 'note'] as Mode[])[Number(e.key) - 1]);
    }
    if (e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === 'n') {
      e.preventDefault();
      this.newChat();
    }
    if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'm') {
      e.preventDefault();
      this.toggleDictation();
    }
  }

  // ---------- menu: one icon; click shows Artifacts, Modes, Focus, Settings, Help ----------
  private plusBtn!: HTMLElement;
  private headChip = h('span', { class: 'nhead-chip' });
  private head = h('div', { class: 'nhead-wrap' }, h('div', { class: 'nhead' }, h('b', {}, 'Qaebo'), this.headChip));
  private addPop = h('div', { class: 'add-pop', role: 'menu', 'aria-label': 'Add', hidden: true });
  private modeSent: Mode = 'test';
  private recents: { id?: number; title: string; when: string; msgs: Msg[] }[] = [];
  private chatKnown = new Map<number, string>();
  private openId: number | undefined; // saved row of the chat on screen, saved after every message
  private live: { id: number; end: 'done' | 'capped' | 'stopped' | null } | null = null; // the real reply being written
  private health: Health = 'ok';
  private chatChain: Promise<void> = Promise.resolve();
  private menuQ = '';

  /** Dev helpers for reviewing the hidden/visible states of + New chat. */
  devLoadRecents(): void {
    this.recents = [
      {
        title: 'Login page test cases',
        when: 'Yesterday',
        msgs: [
          { role: 'user', text: 'Draft test cases for the login page' },
          { role: 'qaebo', text: 'Here are 8 test cases for the login page:\n\n1. Valid email and password signs in.\n2. Wrong password shows a clear error.', structured: true },
        ],
      },
      {
        title: 'Checkout urgent change',
        when: '2 days ago',
        msgs: [
          { role: 'user', text: 'Urgent change: payment retry logic' },
          { role: 'qaebo', text: 'I assumed you have about 3 hours. Must do: payment retry limit, duplicate charge check.', structured: true },
        ],
      },
      {
        title: 'Sprint 14 notes',
        when: 'Last week',
        msgs: [
          { role: 'user', text: 'Note: regression suite runs Friday' },
          { role: 'qaebo', text: 'Noted: regression suite runs Friday.' },
        ],
      },
    ];
    this.renderAll();
  }

  devClearChats(): void {
    this.msgs = [];
    this.recents = [];
    this.persistRecents();
    this.renderAll();
  }

  /** Chats that were moved to History are saved; the buttons of an answer are not (they only work while it is on screen). */
  private persistRecents(): void {
    if (!storage.available) return;
    if (!this.msgs.length) this.openId = undefined;
    const open = this.msgs.length ? { id: this.openId, title: this.title(), when: copy.justNow, msgs: this.msgs } : null;
    const items = open ? [open, ...this.recents] : [...this.recents];
    this.chatChain = this.chatChain.then(async () => {
      const keep = new Set<number>();
      for (const r of items) {
        const record = { title: r.title, when: r.when, msgs: r.msgs.map(({ acts: _acts, full: _full, resumable: _resumable, ...rest }) => rest) };
        const text = JSON.stringify(record);
        if (r.id !== undefined && this.chatKnown.get(r.id) === text) {
          keep.add(r.id);
          continue;
        }
        const res = await storage.chatSave({ id: r.id, ...record });
        if (res.ok) {
          r.id = res.value;
          if (r === open) this.openId = res.value;
          this.chatKnown.set(res.value, text);
          keep.add(res.value);
        }
      }
      for (const id of [...this.chatKnown.keys()])
        if (!keep.has(id)) {
          await storage.chatRemove(id);
          this.chatKnown.delete(id);
        }
    });
  }

  /** Loads the saved chats into History (desktop app). */
  async loadHistory(): Promise<void> {
    const res = await storage.chatList();
    if (!res.ok) return;
    this.chatKnown.clear();
    this.recents = res.value.map((c) => {
      this.chatKnown.set(c.id!, JSON.stringify({ title: c.title, when: c.when, msgs: c.msgs }));
      return { id: c.id, title: c.title, when: whenLabel(c.updated ?? 0, c.when), msgs: c.msgs as Msg[] };
    });
    this.renderAll();
  }

  private title(): string {
    const first = this.msgs.find((m) => m.role === 'user')?.text ?? copy.untitled;
    return first.length > 34 ? `${first.slice(0, 33)}…` : first;
  }

  newChat(): void {
    this.flow = null;
    this.retryFlow = false;
    if (this.generating) this.finish(true);
    const prev = this.msgs;
    if (prev.length) {
      this.recents.unshift({ id: this.openId, title: this.title(), when: copy.justNow, msgs: prev });
      this.openId = undefined;
      this.msgs = [];
      this.persistRecents();
    }
    this.mascot.set('idle');
    this.modeSent = this.mode;
    this.view = 'chat';
    this.renderAll();
    this.focusInput();
    if (prev.length)
      this.showToast(
        copy.newChatStarted,
        copy.undo,
        () => {
          this.openId = this.recents.shift()?.id;
          this.msgs = prev;
          this.persistRecents();
          this.renderAll();
        },
        true,
      );
  }

  private openRecent(i: number): void {
    this.flow = null;
    this.retryFlow = false;
    if (this.generating) this.finish(true);
    const [item] = this.recents.splice(i, 1);
    if (this.msgs.length) this.recents.unshift({ id: this.openId, title: this.title(), when: copy.justNow, msgs: this.msgs });
    this.openId = item.id;
    this.msgs = item.msgs;
    this.persistRecents();
    this.modeSent = this.mode;
    this.view = 'chat';
    this.renderAll();
    this.focusInput();
  }

  setMode(m: Mode): void {
    const changed = m !== this.mode;
    const prev = this.mode;
    this.mode = m;
    if (changed)
      this.showToast(
        copy.modeSwitched(copy.modes[m].name),
        copy.undo,
        () => {
          this.mode = prev;
          this.renderAll();
          this.focusInput();
        },
        true,
      );
    this.view = 'chat';
    this.renderAll();
    this.focusInput();
  }

  setView(v: View): void {
    this.view = v;
    this.renderAll();
    if (v === 'chat') this.focusInput();
  }

  // ---------- rendering ----------
  renderAll(): void {
    const chat = this.view === 'chat';
    const modalView = ['settings', 'History', 'Focus', 'Help', 'Modes', 'Tasks', 'Notes'].includes(this.view) || artInModal(this.view);
    const chatLike = chat || modalView;
    this.setThreadOpen(chatLike && this.msgs.length > 0);
    this.extra.hidden = chatLike;
    this.input.placeholder = copy.modes[this.mode].empty;
    this.headChip.textContent = copy.modes[this.mode].name;
    if (chatLike) {
      this.renderThread();
      this.renderInline();
      this.syncSend();
      this.syncMic();
    }
    if (modalView) this.openModal();
    else this.closeModal();
    if (!chatLike) this.renderExtra();
  }

  private setThreadOpen(open: boolean): void {
    this.threadWrap.dataset.open = String(open);
    this.head.dataset.open = String(open);
    this.threadWrap.inert = !open;
  }

  /** + New chat shows only when there is an ongoing or a recent chat. */

  private renderThread(): void {
    this.setThreadOpen(this.msgs.length > 0 && this.view !== 'placeholder');
    if (!this.msgs.length) {
      window.setTimeout(() => {
        if (!this.msgs.length) clear(this.thread);
      }, 450);
      return;
    } // keep the old messages while the box folds shut
    clear(this.thread);
    this.msgs.forEach((m, i) => this.thread.append(this.bubble(m, i === this.msgs.length - 1 && this.generating)));
    const last = this.msgs[this.msgs.length - 1];
    const cardEl = last?.card || last?.ticket ? this.thread.querySelector<HTMLElement>(last.ticket ? '.tk' : '.uc') : last?.question ? this.thread.querySelector<HTMLElement>('.qc') : null;
    this.thread.scrollTop = cardEl ? Math.max(0, cardEl.getBoundingClientRect().top - this.thread.getBoundingClientRect().top + this.thread.scrollTop - 8) : this.thread.scrollHeight; // a result card is read from its top
  }

  private bubble(m: Msg, streaming = false): HTMLElement {
    if (m.role === 'divider') return h('div', { class: 'divider' }, h('span', {}, m.text));
    const icons = (save: boolean) =>
      h(
        'div',
        { class: 'msg-actions' },
        save ? h('button', { class: 'icon-btn msg-icon', type: 'button', title: copy.save, 'aria-label': copy.save, onclick: () => this.save(m) }, icon('save')) : null,
        h('button', { class: 'icon-btn msg-icon', type: 'button', title: copy.copy, 'aria-label': copy.copy, onclick: () => this.copyText(m.text) }, icon('copy')),
      );
    if (m.role === 'user') return h('div', { class: 'msg' }, h('div', { class: 'row user' }, h('div', { class: 'bubble' }, m.text)), icons(false));
    if (m.card) {
      return h(
        'div',
        { class: 'msg' },
        h(
          'div',
          { class: 'row qaebo' },
          h(
            'div',
            { class: 'qcol' },
            buildCard(m.card, {
              tests: () => {
                this.setMode('test');
                this.sendText('Draft test cases for this test items');
              },
              save: () => this.saveDirect(m, 'Urgent test items', m.card!.title, cardText(m.card!)),
            }),
          ),
        ),
      );
    }
    if (m.ticket) {
      const t = m.ticket;
      return h(
        'div',
        { class: 'msg' },
        h(
          'div',
          { class: 'row qaebo' },
          h(
            'div',
            { class: 'qcol' },
            buildTicket(t, {
              copy: () => this.copyText(ticketText(t)),
              save: () => this.saveDirect(m, 'Bug tickets', t.title, ticketText(t), 'Test'),
            }),
          ),
        ),
      );
    }
    if (m.question) {
      const f = this.flow;
      const act = { next: (v: string | undefined) => this.nextQuestion(v), back: () => this.backQuestion() };
      if (f?.msg === m) {
        if (f.view?.question) return h('div', { class: 'msg' }, h('div', { class: 'row qaebo' }, h('div', { class: 'qcol' }, buildQuestion(f, act, f.view.question, f.view.total))));
        if (f.kind === 'bug') {
          const list = bugQuestions(f.bug);
          return h('div', { class: 'msg' }, h('div', { class: 'row qaebo' }, h('div', { class: 'qcol' }, buildQuestion(f, act, list[f.step], list.length))));
        }
        return h('div', { class: 'msg' }, h('div', { class: 'row qaebo' }, h('div', { class: 'qcol' }, buildQuestion(f, act))));
      }
      return h('div', { class: 'msg' }, h('div', { class: 'sum' }, copy.stopped));
    }
    if (m.summary) {
      const line = h('div', { class: 'sum' });
      m.summary.forEach((a, i) => {
        if (i) line.append(' · ');
        line.append(a ? a : h('span', { class: 'sk' }, URGENT_COPY.skipped));
      });
      return h('div', { class: 'msg' }, line);
    }
    const body = h('div', { class: 'bubble' }, m.text || (m.resumable ? copy.stopped : ''));
    const acts = m.acts
      ? h('div', { class: 'msg-btns' }, ...m.acts.map((a) => h('button', { class: 'btn small ' + (a.ghost ? 'ghost' : 'secondary'), type: 'button', onclick: a.fn }, a.label)))
      : null;
    if (streaming) body.dataset.streaming = 'true';
    const note = m.note ? h('p', { class: 'tk-basis' }, m.note) : null;
    const row = h('div', { class: 'row qaebo' }, h('div', { class: 'qcol' }, body, note, acts));
    const done = !streaming && m.text.length > 0 && !m.bare;
    return h('div', { class: 'msg' }, row, done ? icons(!!m.structured && !m.resumable) : null);
  }

  private renderInline(): void {
    clear(this.inline);
    if (this.dictation === 'permission') {
      this.inline.append(
        h(
          'div',
          { class: 'nudge', role: 'status' },
          h('span', {}, copy.micExplain),
          h(
            'button',
            {
              class: 'btn secondary small',
              type: 'button',
              onclick: () => {
                this.micAllowed = true;
                this.startDictation();
              },
            },
            copy.micContinue,
          ),
        ),
      );
    }
    if (this.dictation === 'blocked') {
      this.inline.append(
        h(
          'div',
          { class: 'inline-msg error', role: 'alert' },
          icon('mic-off'),
          h('span', {}, copy.micBlocked),
          h('button', { class: 'btn ghost small', type: 'button' }, copy.micHowTo),
          h(
            'button',
            {
              class: 'btn ghost small',
              type: 'button',
              onclick: () => {
                this.dictation = 'idle';
                this.renderInline();
                this.syncMic();
                this.input.focus();
              },
            },
            copy.typeInstead,
          ),
        ),
      );
    }
  }

  private closeBtn(label: string): HTMLButtonElement {
    return h('button', { class: 'icon-btn close', type: 'button', title: label, 'aria-label': label, onclick: () => this.setView('chat') }, icon('x'));
  }

  private renderExtra(): void {
    clear(this.extra);
    if (isArtifactView(this.view)) {
      this.extra.append(buildArtifacts(this.view, this.artHost));
      if (!this.el.contains(document.activeElement)) this.extra.querySelector<HTMLElement>('.art')?.focus({ preventScroll: true }); // keeps Esc inside the panel
      return;
    }
    this.extra.append(h('div', { class: 'extra-head' }, h('h2', {}, this.view), this.closeBtn(copy.closeChat.replace('chat', 'panel'))));
    this.extra.append(h('p', { class: 'muted' }, copy.placeholder));
  }

  // ---------- settings modal (centred on screen) ----------
  private openModal(): void {
    window.clearTimeout(this.modalTimer);
    this.renderMenuWindow();
    if (this.modal.hidden) {
      this.hooks.menuWindow?.(true);
      this.modal.hidden = false;
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          this.modal.dataset.open = 'true';
        }),
      );
      this.modal.querySelector<HTMLElement>('.modal')?.focus();
    }
  }

  private closeModal(): void {
    if (this.modal.hidden || this.modal.dataset.open === 'false') return;
    this.hooks.menuWindow?.(false);
    this.modal.dataset.open = 'false';
    const ms = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--dur-base')) || 0;
    this.modalTimer = window.setTimeout(() => {
      this.modal.hidden = true;
    }, ms);
  }

  private modalKeys(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      e.stopPropagation();
      this.setView(isArtifactView(this.view) ? artBack(this.view) : 'chat');
      return;
    }
    if (e.key !== 'Tab') return;
    const items = [...this.modal.querySelectorAll<HTMLElement>('button')];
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

  private renderAdd(): void {
    const row = (label: string, ic: string, key: string | null, fn: () => void) =>
      h(
        'button',
        {
          class: 'menu-item',
          type: 'button',
          role: 'menuitem',
          onclick: () => {
            this.closeAdd(false);
            fn();
          },
        },
        icon(ic),
        h('span', { class: 'menu-label' }, label),
        key ? h('span', { class: 'menu-key' }, key) : null,
      );
    clear(this.addPop);
    const menuRow = row(copy.menuButton, 'menu-lines', null, () => this.setView('History'));
    menuRow.classList.add('row-menu'); // hidden in Notch mode: the corner Menu icon does the same job (Q97)
    this.addPop.append(
      row(copy.menu.newChat, 'new-chat', 'Ctrl+N', () => this.newChat()),
      row('Add files', 'add-files', null, () => this.showToast('Not available yet.', undefined, undefined, true)),
      h('div', { class: 'menu-sep', role: 'separator' }),
      menuRow,
      row(copy.menu.settings, 'settings', null, () => this.setView('settings')),
      row(copy.menu.help, 'circle-help', null, () => this.setView('Help')),
    );
  }

  private openAdd(): void {
    this.addPop.hidden = false;
    this.plusBtn.setAttribute('aria-expanded', 'true');
    const el = this.el.getBoundingClientRect(),
      pl = this.plusBtn.getBoundingClientRect();
    this.addPop.style.left = `${pl.left - el.left - 4}px`;
    const h = this.addPop.offsetHeight;
    // below the chat box by default; when there is no room (long thread), over the thread above it
    const below = pl.bottom + 14 + h < innerHeight - 8;
    this.addPop.style.top = `${(below ? pl.bottom + 14 : pl.top - h - 8) - el.top}px`;
    this.addPop.querySelector<HTMLElement>('button')?.focus();
  }

  private closeAdd(refocus = true): void {
    if (this.addPop.hidden) return;
    this.addPop.hidden = true;
    this.plusBtn.setAttribute('aria-expanded', 'false');
    if (refocus) this.plusBtn.focus();
  }

  // ---------- Menu window: sidebar + pane ----------
  private menuSelected(): string {
    const v = this.view;
    if (!artInModal(v)) return v;
    const from = v.startsWith('art:') ? artBack(v) : v;
    return from === 'archived' ? 'archived' : from === 'trash' ? 'trash' : 'Artifacts';
  }

  private renderMenuWindow(): void {
    const act = document.activeElement;
    const keep = act instanceof HTMLElement && this.modal.contains(act) ? (act.dataset.k ?? act.getAttribute('aria-label')) : null;
    const sel = this.menuSelected();
    const scroll = this.modal.querySelector('.mw-pane')?.scrollTop ?? 0;
    const M = copy.menu;
    const groups: [string, string, string, string?][][] = [
      [
        ['History', M.recentChats, 'recent'],
        ['Artifacts', copy.artifacts, 'artifacts'],
        ['Tasks', M.tasks, 'task'],
        ['Notes', M.notes, 'notes'],
        ['Modes', M.modes, 'modes', copy.modes[this.mode].name],
        ['Focus', M.focus, 'timer'],
      ],
      [
        ['archived', M.archived, 'archive'],
        ['trash', M.trash, 'trash'],
      ],
    ];
    const search = h('input', { class: 'mw-search-in', type: 'search', placeholder: copy.search, 'aria-label': copy.search, value: this.menuQ });
    const side = h('div', { class: 'mw-side' }, h('label', { class: 'mw-search' }, icon('search'), search));
    const filter = () => {
      const q = this.menuQ.trim().toLowerCase();
      side.querySelectorAll<HTMLElement>('.mw-nav').forEach((b) => {
        b.hidden = !!q && !(b.dataset.label ?? '').includes(q);
      });
      side.querySelectorAll<HTMLElement>('.mw-sep').forEach((x) => {
        x.hidden = !!q;
      });
      side.querySelector('.mw-none')?.remove();
      if (q && !side.querySelector('.mw-nav:not([hidden])')) side.append(h('p', { class: 'muted mw-none' }, copy.noMatch));
    };
    search.addEventListener('input', () => {
      this.menuQ = search.value;
      filter();
    });
    groups.forEach((g, i) => {
      if (i) side.append(h('div', { class: 'mw-sep' }));
      g.forEach(([view, label, ic, val]) => {
        side.append(
          h(
            'button',
            { class: 'mw-nav', type: 'button', 'data-k': view, 'data-label': label.toLowerCase(), 'aria-current': sel === view ? 'page' : undefined, onclick: () => this.setView(view) },
            icon(ic),
            h('span', {}, label),
            val ? h('span', { class: 'mw-val' }, val) : null,
          ),
        );
      });
    });
    filter();

    const pane = h('div', { class: 'mw-pane' + (artInModal(this.view) && this.view !== 'Artifacts' ? ' art-modal' : '') });
    const title = (t: string) => h('div', { class: 'modal-head' }, h('h2', {}, t));
    const v = this.view;
    if (v === 'History') {
      pane.append(
        title(M.recentChats),
        ...(this.recents.length
          ? this.recents.map((r, i) =>
              h('button', { class: 'cat-card', type: 'button', onclick: () => this.openRecent(i) }, h('span', { class: 'cat-name' }, r.title), h('span', { class: 'count' }, r.when)),
            )
          : [h('p', { class: 'muted history-empty' }, copy.noRecents)]),
      );
    } else if (v === 'Artifacts') {
      pane.append(buildCategories((to) => this.setView(to), null));
    } else if (artInModal(v)) {
      pane.append(buildArtifacts(v, this.artHost));
    } else if (v === 'Modes') {
      pane.append(
        title(M.modes),
        h(
          'div',
          { class: 'mw-modes', role: 'radiogroup', 'aria-label': copy.modeGroup },
          ...(['test', 'plan', 'note'] as Mode[]).map((m, i) => {
            const def = copy.modes[m];
            const radio = h('input', { type: 'radio', name: 'mode', value: m, class: 'radio-native' });
            radio.checked = this.mode === m;
            radio.addEventListener('change', () => this.setMode(m));
            return h(
              'label',
              { class: 'mw-mode', title: `${def.name} (Alt+${i + 1})` },
              radio,
              icon(def.icon),
              h('span', { class: 'mw-mode-t' }, h('b', {}, def.name), h('span', {}, def.desc)),
              h('span', { class: 'mw-dot' }),
            );
          }),
        ),
      );
    } else if (v === 'Focus') {
      pane.append(
        title(M.focus),
        buildFocusPane(
          this.focus,
          () => this.renderMenuWindow(),
          () => this.setView('chat'),
        ),
      );
    } else if (v === 'Tasks') {
      pane.append(
        title(M.tasks),
        buildTasksPane(this.uiHost, () => this.renderMenuWindow()),
      );
    } else if (v === 'Notes') {
      pane.append(
        title(M.notes),
        buildNotesPane({ ...this.uiHost, copy: (t) => this.copyText(t), notepad: (id) => void this.openNoteFile(id) }, () => this.renderMenuWindow()),
      );
    } else if (v === 'Help') {
      pane.append(
        title(M.help),
        buildHelpPane(() => this.openPrivacy()),
      );
    } else if (v === 'settings') {
      pane.append(title(copy.settings.title), this.settingsBody());
    } else {
      pane.append(title(v), h('p', { class: 'muted history-empty' }, copy.placeholder));
    }

    clear(this.modal);
    const solo = v === 'settings' || v === 'Help'; // own window, not part of Menu
    if (solo) pane.querySelector('.modal-head')?.remove();
    const label = solo ? (v === 'Help' ? M.help : copy.settings.title) : 'Menu';
    const dialog = h(
      'div',
      { class: 'modal mw' + (solo ? ' solo' : ''), tabindex: '-1', role: 'dialog', 'aria-modal': 'true', 'aria-label': label },
      h('div', { class: 'mw-bar' }, h('span', {}, label), this.closeBtn('Close')),
      h('div', { class: 'mw-body' }, solo ? null : side, pane),
    );
    this.modal.append(dialog);
    if (keep) pane.scrollTop = scroll; // a toggle must not jump the pane back to the top
    const target = keep ? [...dialog.querySelectorAll<HTMLElement>('[data-k], [aria-label]')].find((el) => (el.dataset.k ?? el.getAttribute('aria-label')) === keep) : null;
    if (target) target.focus({ preventScroll: true });
    else if (artInModal(v) && v !== 'Artifacts')
      pane.querySelector<HTMLElement>('.art')?.focus({ preventScroll: true }); // keeps Esc inside the dialog
    else (dialog.querySelector<HTMLElement>('.mw-nav[aria-current]') ?? dialog.querySelector<HTMLElement>('.mw-pane button, .mw-pane input'))?.focus({ preventScroll: true });
  }

  private settingsBody(): HTMLElement {
    const body = h('div', { class: 'mw-settings' });
    const S = copy.settings;
    const toggle = (label: string, on: boolean, set: (v: boolean) => void) =>
      h(
        'button',
        {
          class: 'switch',
          type: 'button',
          role: 'switch',
          'aria-checked': String(on),
          'aria-label': label,
          onclick: () => {
            set(!on);
            this.renderMenuWindow();
          },
        },
        h('span', { class: 'switch-knob' }),
      );
    const seg = (label: string, opts: [string, string][], cur: string, set: (v: string) => void) =>
      h(
        'div',
        { class: 'seg-group', role: 'radiogroup', 'aria-label': label },
        ...opts.map(([v, t]) => {
          const radio = h('input', { type: 'radio', name: label, value: v, class: 'radio-native' });
          radio.checked = cur === v;
          radio.addEventListener('change', () => {
            set(v);
            this.renderMenuWindow();
          });
          return h('label', { class: 'seg' }, radio, t);
        }),
      );
    const row = (title: string, desc: string | Node, control: Node) =>
      h('li', { class: 'setting-row' }, h('div', { class: 'setting-text' }, h('span', { class: 'setting-title' }, title), h('span', { class: 'setting-desc' }, desc)), control);
    const section = (title: string, ...rows: Node[]) => h('section', { class: 'setting-section' }, h('h3', {}, title), h('ul', { class: 'setting-list' }, ...rows));
    const info = row;
    const pick = (label: string, opts: Record<string, string>, cur: string, set: (v: string) => void) => {
      const sel = h('select', { class: 'art-sort set-select', 'aria-label': label }, ...Object.entries(opts).map(([v, t]) => h('option', { value: v }, t)));
      sel.value = cur;
      sel.addEventListener('change', () => {
        set(sel.value);
        this.renderMenuWindow();
      });
      return sel;
    };
    body.append(
      section(
        S.appearance,
        row(
          S.theme,
          S.themeDesc,
          seg(
            S.theme,
            [
              ['light', S.light],
              ['dark', S.dark],
              ['system', S.system],
            ],
            settings.theme,
            (v) => setSetting('theme', v as typeof settings.theme),
          ),
        ),
      ),
      section(
        S.motion,
        row(
          S.motionLevel,
          S.motionDesc,
          seg(
            S.motionLevel,
            [
              ['full', S.full],
              ['reduce', S.reduced],
            ],
            reducedMotion() ? 'reduce' : 'full',
            (v) => setSetting('motion', v as typeof settings.motion),
          ),
        ),
      ),
      section(
        S.notchTitle,
        row(
          S.notchLabel,
          S.notchDesc,
          toggle(S.notchLabel, settings.notch, (v) => setSetting('notch', v)),
        ),
      ),
      section(
        S.voice,
        row(
          S.response,
          S.responseDesc,
          pick(S.response, S.responses, settings.response, (v) => setSetting('response', v as typeof settings.response)),
        ),
        row(
          S.nudges,
          S.nudgesDesc,
          pick(S.nudges, S.nudgeLevels, settings.nudges, (v) => setSetting('nudges', v as typeof settings.nudges)),
        ),
        row(
          S.shiftAlert,
          S.shiftAlertDesc,
          toggle(S.shiftAlert, settings.shiftAlert, (v) => setSetting('shiftAlert', v)),
        ),
      ),
      section(
        S.privacy,
        info(S.offline, S.offlineDesc, h('span', { class: 'setting-val' }, S.onDevice)),
        info(S.aboutPrivacy, S.aboutPrivacyDesc, h('button', { class: 'btn secondary small', type: 'button', onclick: () => this.openPrivacy() }, S.read)),
      ),
      section(
        S.storage,
        info(S.folder, DATA_DIR, h('span', { class: 'setting-val' }, '1.4 GB')),
        info(S.artifacts, `${DATA_DIR}\\Artifacts`, h('span', { class: 'setting-val' }, '12 MB')),
        this.brainRow(info),
      ),
      section(
        S.maintenance,
        row(
          S.setupAgain,
          this.restartError ? h('span', { class: 'err-text' }, S.restartFailed) : S.setupAgainDesc,
          h('button', { class: 'btn secondary small', type: 'button', disabled: this.maintBusy, onclick: () => this.maint('restart') }, this.restartError ? S.tryAgain : S.run),
        ),
        row(
          S.repair,
          S.repairDesc,
          h('button', { class: 'btn secondary small', type: 'button', disabled: this.maintBusy, onclick: () => this.maint('repair') }, this.maintBusy ? S.repairing : S.repairBtn),
        ),
      ),
      section(S.about, info(S.version, S.versionDesc, h('button', { class: 'btn secondary small', type: 'button', onclick: () => this.openLicences() }, S.read))),
    );
    return body;
  }

  private brainRow(info: (t: string, d: string | Node, c: Node) => Node): Node {
    const S = copy.settings,
      b = brainState;
    const desc = b.missing
      ? h('span', { class: 'err-text' }, 'Something needs fixing. Press Fix to continue.')
      : b.dl
        ? `Downloading ${brainDef(b.dl.id).name}, ${Math.round(b.dl.pct)} %${b.dl.paused ? ' (paused)' : ''}`
        : S.brainDesc;
    const val = b.missing || b.dl ? null : h('span', { class: 'setting-val' }, `${brainDef(b.current).name} · ${brainDef(b.current).size}`);
    return info(
      S.brain,
      desc,
      h('span', { class: 'brain-ctl' }, val, h('button', { class: 'btn secondary small', type: 'button', onclick: () => this.openBrain() }, b.missing ? 'Fix' : b.dl ? 'Details' : 'Change')),
    );
  }

  /** True while model work is the prototype simulation (browser, or the owner has not pinned the real files yet). */
  private simulated = true;

  /** Real installed and active models replace the prototype's session state, but only once something is installed. */
  private async syncModels(): Promise<void> {
    const status = await api.status();
    if (!status.ok || status.value.installed.length === 0) return;
    const known = (id: string): id is BrainId => id === 'quick' || id === 'balanced' || id === 'best';
    brainState.downloaded = new Set(status.value.installed.filter(known));
    if (status.value.active && known(status.value.active)) brainState.current = status.value.active;
    this.simulated = false;
  }

  /** Change AI model (FR-07), Fix (FR-08), download and self-test. Real through the model manager when it can be, otherwise simulated. */
  private openBrain(): void {
    void this.syncModels().then(() => this.openBrainDialog());
  }

  private openBrainDialog(): void {
    const close = () => this.closeDialog();
    if (brainState.missing) {
      this.openDialog(
        buildFixBrain(
          close,
          () => this.startDownload(brainState.current, true),
          () => this.fileFlow(brainState.current, true),
        ),
      );
      return;
    }
    if (brainState.dl) {
      this.showDownload();
      return;
    }
    this.openDialog(
      buildChangeBrain(
        close,
        (id) => (brainState.downloaded.has(id) ? this.selfTest(id, false) : this.startDownload(id, false)),
        (id) => this.fileFlow(id, false),
      ),
    );
  }

  private fileFlow(id: BrainId, fix: boolean): void {
    if (api.available()) {
      void this.pickAndImport(id, fix);
      return;
    }
    this.openDialog(
      buildUnknownFile(
        () => this.openBrain(),
        () => {
          brainState.downloaded.add(id);
          this.selfTest(id, fix);
        },
      ),
    );
  }

  /** FR-05: native file dialog, then the known-list check. An unknown file is used only after the self-test passes. */
  private async pickAndImport(id: BrainId, fix: boolean): Promise<void> {
    const picked = await api.pickFile();
    if (!picked.ok) {
      this.showModelError('save', id, fix);
      return;
    }
    if (!picked.value) {
      this.openBrain();
      return;
    } // closed the dialog without a file
    this.openDialog(buildChecking(id));
    this.dlgLocked = true;
    const result = await api.importFile(picked.value);
    this.dlgLocked = false;
    if (!result.ok) {
      this.showModelError('save', id, fix);
      return;
    }
    this.simulated = false;
    const imported = result.value;
    if (imported.outcome === 'cancelled') {
      this.openBrain();
      return;
    }
    if (imported.outcome === 'known' && imported.id) {
      brainState.downloaded.add(imported.id as BrainId);
      this.selfTest(imported.id as BrainId, fix);
      return;
    }
    const name = picked.value.split(/[\\/]/).pop() ?? picked.value;
    this.openDialog(
      buildUnknownFile(
        () => void this.pickAndImport(id, fix),
        async () => {
          this.openDialog(buildChecking(id));
          this.dlgLocked = true;
          const accepted = await api.acceptUnknown(imported.sha256 ?? '');
          if (!accepted.ok) {
            this.showModelError(errorCardFor(accepted.error), id, fix);
            return;
          }
          brainState.downloaded.add(accepted.value as BrainId);
          this.selfTest(accepted.value as BrainId, fix);
        },
        name,
      ),
    );
  }

  private startDownload(id: BrainId, fix: boolean): void {
    if (!api.available()) {
      this.startSimulatedDownload(id, fix);
      return;
    }
    void (fix ? api.repairDownload(id) : api.startDownload(id)).then((started) => {
      if (started.ok) {
        this.simulated = false;
        brainState.dl = { id, pct: 0, paused: false, fix };
        this.pollModel(id, fix);
        this.showDownload();
        this.renderMenuWindow();
      } else if (started.error === 'not_pinned') {
        // The owner has not supplied the real file yet: keep the prototype flow working.
        this.simulated = true;
        this.startSimulatedDownload(id, fix);
      } else {
        this.showModelError(errorCardFor(started.error), id, fix);
      }
    });
  }

  /** Reads the real download state twice a second. */
  private pollModel(id: BrainId, fix: boolean): void {
    window.clearInterval(this.brainTimer);
    this.brainTimer = window.setInterval(async () => {
      const d = brainState.dl;
      if (!d) {
        window.clearInterval(this.brainTimer);
        return;
      }
      const status = await api.status();
      if (!status.ok) return;
      const s = status.value;
      d.pct = fraction(s) * 100;
      if (s.phase === 'ready') {
        window.clearInterval(this.brainTimer);
        brainState.dl = null;
        brainState.downloaded.add(id);
        this.selfTest(id, fix);
      } else if (s.phase === 'failed') {
        window.clearInterval(this.brainTimer);
        brainState.dl = null;
        this.renderMenuWindow();
        this.showModelError(errorCardFor(s.failure ?? 'other'), id, fix);
      } else {
        this.updateDownloadDialog(d);
      }
    }, 500);
  }

  private updateDownloadDialog(d: NonNullable<typeof brainState.dl>): void {
    const el = this.dlg.querySelector<HTMLElement>('.bc-dl');
    if (!el) return;
    const def = brainDef(d.id);
    el.firstElementChild!.textContent = `${((def.gb * d.pct) / 100).toFixed(1)} GB of ${def.gb} GB`;
    el.lastElementChild!.textContent = d.paused ? 'Paused' : `About ${Math.max(1, Math.round(((100 - d.pct) / 100) * def.gb * 1.2))} minutes left`;
    this.dlg.querySelector<HTMLElement>('.mt-bar i')!.style.width = `${d.pct}%`;
  }

  /** A failed download, check or switch. The old AI model stays in use (Q79). Reuses the prototype error cards. */
  private showModelError(card: 'damaged' | 'server' | 'save', id: BrainId, fix: boolean): void {
    this.dlgLocked = false;
    const error = ERRORS.find((e) => e.id === card) ?? ERRORS[0];
    this.openDialog(
      h(
        'div',
        { class: 'dlg' },
        buildError(
          error,
          (label) => {
            if (label === 'Use a file I already have') this.fileFlow(id, fix);
            else if (label === 'Choose another folder') this.closeDialog();
            else this.startDownload(id, fix); // Download again, Try again
          },
          () => this.closeDialog(),
        ),
      ),
    );
  }

  private startSimulatedDownload(id: BrainId, fix: boolean): void {
    brainState.dl = { id, pct: 0, paused: false, fix };
    window.clearInterval(this.brainTimer);
    this.brainTimer = window.setInterval(() => {
      const d = brainState.dl;
      if (!d || d.paused) return;
      d.pct = Math.min(100, d.pct + 4);
      if (d.pct >= 100) {
        window.clearInterval(this.brainTimer);
        brainState.dl = null;
        brainState.downloaded.add(d.id);
        this.selfTest(d.id, d.fix);
        return;
      }
      this.updateDownloadDialog(d);
    }, 300);
    this.showDownload();
    this.renderMenuWindow();
  }

  private showDownload(): void {
    this.openDialog(
      buildDownload(
        () => {
          const d = brainState.dl;
          if (d) {
            d.paused = !d.paused;
            if (!this.simulated) void (d.paused ? api.pause() : api.resume());
          }
          this.showDownload();
          this.renderMenuWindow();
        },
        () => {
          this.closeDialog();
          this.renderMenuWindow();
        },
      ),
    );
  }

  private selfTest(id: BrainId, fix: boolean): void {
    this.openDialog(buildChecking(id));
    this.dlgLocked = true;
    const finish = () => {
      this.dlgLocked = false;
      brainState.current = id;
      brainState.missing = false;
      this.closeDialog();
      this.renderMenuWindow();
      this.showToast(fix ? `Fixed. Qaebo uses ${brainDef(id).name} again.` : `Switched to ${brainDef(id).name}. Your chats and artifacts stay.`);
    };
    if (this.simulated || !api.available()) {
      window.setTimeout(finish, 2200);
      return;
    }
    // Real switch: the new model is started and tested first; on failure the old one keeps running.
    void api.switchTo(id).then((result) => {
      if (result.ok) finish();
      else this.showModelError(errorCardFor(result.error), id, fix);
    });
  }

  devBrainMissing(on: boolean): void {
    brainState.missing = on;
    this.renderMenuWindow();
  }

  /** Restart and Repair: run straight away when idle; ask first only if an answer or dictation would be cut off. */
  private maint(kind: 'restart' | 'repair'): void {
    if (this.maintBusy) return;
    const answer = this.generating || this.dictation === 'listening';
    if (!answer && !this.focus.active) {
      this.runMaint(kind);
      return;
    }
    this.openDialog(
      buildBusy(
        kind,
        answer,
        this.focus.active,
        () => this.closeDialog(),
        () => {
          this.closeDialog();
          if (this.generating) this.stopGenerating();
          if (this.dictation === 'listening') this.stopDictation();
          this.runMaint(kind);
        },
      ),
    );
  }

  /** Repairs unreadable saved data, only when the core reports it (the user pressed Repair). True when it was repaired. */
  private async repairStorage(): Promise<boolean> {
    const status = await storage.status();
    if (!status.ok || status.value !== 'needs_repair' || !(await storage.repair()).ok) return false;
    await loadAll();
    await this.loadHistory();
    return true;
  }

  /** What Repair found. Real when models are installed in the desktop app; never falls back to another model silently (Q78). */
  private async repairOutcome(): Promise<'fixed' | 'none' | 'needs'> {
    await this.syncModels();
    if (storage.available && (await this.repairStorage())) return 'fixed';
    if (!api.available() || this.simulated) return this.devRepairNeedsYou ? 'needs' : this.repairRuns++ === 0 ? 'fixed' : 'none';
    const found = await api.check();
    if (found.ok && found.value.length > 0) {
      brainState.missing = true;
      return 'needs';
    }
    void api.recordRepair();
    return 'none';
  }

  private runMaint(kind: 'restart' | 'repair'): void {
    if (kind === 'restart') {
      if (this.devRestartFails) {
        this.restartError = true;
        this.renderMenuWindow();
        return;
      }
      this.restartError = false;
      this.maintBusy = true;
      this.setView('chat');
      const scr = buildRestartScreen();
      document.body.append(scr);
      if (chatApi.available) {
        void chatApi.restart().then((done) => {
          scr.remove();
          this.maintBusy = false;
          if (done.ok) this.showToast('Qaebo restarted.');
          else {
            this.restartError = true;
            this.renderMenuWindow();
          }
        });
        return;
      }
      window.setTimeout(() => {
        scr.remove();
        this.maintBusy = false;
        this.showToast('Qaebo restarted.');
      }, 2400);
      return;
    }
    this.maintBusy = true;
    this.renderMenuWindow();
    let done = 0;
    const ret = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const swap = (el: HTMLElement) => {
      this.openDialog(el);
      this.dlgReturn = ret;
    };
    const show = () => {
      swap(buildRepairProgress(done));
      this.dlgLocked = true;
    };
    show();
    const tick = window.setInterval(() => {
      done++;
      if (done < CHECK_COUNT) {
        show();
        return;
      }
      window.clearInterval(tick);
      this.dlgLocked = false;
      this.maintBusy = false;
      void this.repairOutcome().then((kindOut) => {
        // The real check found a missing or damaged AI model: the Fix dialog shows the size and asks before downloading (Q73).
        const again = () => {
          this.closeDialog();
          if (!this.simulated && brainState.missing) this.openBrain();
          else this.showToast(copy.settings.later, undefined, undefined, true);
        };
        swap(buildRepairResult(kindOut, () => this.closeDialog(), again));
        this.renderMenuWindow();
      });
    }, 900);
  }

  // ---------- input ----------
  private autoGrow(): void {
    this.input.style.height = 'auto';
    this.input.style.height = `${Math.min(this.input.scrollHeight, 120)}px`;
  }

  /** The shift strip folds to one line while the chat is busy: an answer, dictation or an error card. */
  private syncStrip(): void {
    this.focus.setForced(this.generating || this.dictation === 'listening' || !!this.tips.querySelector('.errcard'));
  }

  private syncSend(): void {
    this.syncStrip();
    const empty = !this.input.value.trim();
    clear(this.sendBtn);
    this.sendBtn.hidden = false;
    if (this.generating) {
      this.sendBtn.append(icon('stop'));
      this.sendBtn.removeAttribute('aria-disabled');
      this.sendBtn.title = 'Stop (Esc)';
      this.sendBtn.setAttribute('aria-label', copy.stop);
    } else if (empty && this.pending()) {
      this.sendBtn.append(icon('play'));
      this.sendBtn.removeAttribute('aria-disabled');
      this.sendBtn.title = copy.resume;
      this.sendBtn.setAttribute('aria-label', copy.resume);
    } else {
      this.sendBtn.append(icon('send'));
      this.sendBtn.setAttribute('aria-label', copy.send);
      this.sendBtn.setAttribute('aria-disabled', String(empty));
      this.sendBtn.title = empty ? copy.sendDisabledTip : 'Send (Enter)';
      this.sendBtn.hidden = empty; // send shows only once something is typed
    }
  }

  private syncMic(): void {
    this.syncStrip();
    const d = this.dictation;
    clear(this.micBtn);
    this.micBtn.append(icon(d === 'blocked' ? 'mic-off' : 'mic'));
    const label = d === 'listening' ? copy.stopDictating : copy.dictate;
    this.micBtn.title = `${label} (Ctrl+Shift+M)`;
    this.micBtn.setAttribute('aria-label', label);
    this.micBtn.setAttribute('aria-pressed', String(d === 'listening'));
    this.micBtn.dataset.state = d;
    this.micStatus.textContent = d === 'listening' ? copy.listening : d === 'processing' ? copy.processing : '';
  }

  useStarter(name: string): void {
    this.input.value = copy.starterPrompts[name] ?? name;
    this.autoGrow();
    this.syncSend();
    this.input.focus();
    this.input.setSelectionRange(this.input.value.length, this.input.value.length);
  }

  // ---------- sending (mock) ----------
  private pending(): Msg | undefined {
    const last = this.msgs[this.msgs.length - 1];
    return !this.generating && last?.role === 'qaebo' && last.resumable ? last : undefined;
  }

  private submit(fromButton = false): void {
    if (this.generating) {
      this.stopGenerating();
      return;
    }
    const text = this.input.value.trim();
    const paused = this.pending();
    if (!text) {
      if (fromButton && paused) this.resume(paused);
      return;
    }
    this.input.value = '';
    this.autoGrow();
    this.tips.querySelectorAll('.tip').forEach((t) => t.remove());
    // A listed tool is opened by the app: the model never sees the request, so it works with no model loaded.
    // While a guided-flow question is open the text is its answer.
    const answering = !!this.flow?.msg;
    const tool = toolApi.available && !answering ? listedTool(text) : null;
    if (tool) {
      void this.openTool(tool, text);
      return;
    }
    if (!chatApi.available && text.length > 1500) this.nudge('long');
    else if (/cypress|selenium|puppeteer|testcafe/i.test(text)) this.nudge('framework');
    else if (this.mode === 'test' && /^(note|task|plan my|urgent)\b/i.test(text)) this.nudge('modes');
    else if (!(toolApi.available && answering)) this.toolNudge(text);
    if (/^(please\s+)?(start|begin|turn on|switch on)\b.*\b(focus|work shift|shift)\b/i.test(text)) {
      this.askStartFocus();
      return;
    }
    if (this.flow?.msg) {
      this.nextQuestion(text);
      return;
    } // typed text answers the open question
    this.msgs.forEach((m) => {
      m.resumable = false;
    });
    this.markMode();
    this.msgs.push({ role: 'user', text });
    this.persistRecents();
    const tn = this.mode === 'note' ? /^(task|note):\s*([\s\S]+)/i.exec(text) : null;
    if (tn) {
      this.capture(tn[1].toLowerCase() === 'task', tn[2]);
      return;
    }
    this.retryFlow = false;
    // A script request may mention bugs or urgency: it is still a script request.
    if (SCRIPT_RE.test(instructionOf(text))) {
      this.generate(text);
      return;
    }
    if (BUG_RE.test(text)) {
      this.startFlow('bug', text);
      return;
    }
    if (this.mode === 'plan' && /urgent|hotfix|last[- ]minute|change/i.test(text)) {
      this.startFlow('urgent', text);
      return;
    }
    this.generate(text);
  }

  private async openTool(id: ToolId, text: string): Promise<void> {
    this.msgs.forEach((m) => {
      m.resumable = false;
    });
    this.markMode();
    this.msgs.push({ role: 'user', text, local: true });
    this.persistRecents();
    this.renderThread();
    const { name, website } = TOOLS[id];
    const res = await toolApi.open(id);
    if (!res.ok) this.toolLine(`Qaebo can't open ${name}.`);
    else if (res.value === 'not_installed') this.toolLine(`Qaebo can't find ${name} on this computer.`, website ? () => void this.openWebsite(id) : undefined);
  }

  private async openWebsite(id: ToolId): Promise<void> {
    const res = await toolApi.website(id);
    if (!res.ok) this.toolLine(`Qaebo can't open ${TOOLS[id].name}.`);
  }

  private toolLine(text: string, website?: () => void): void {
    this.nudge('tool', false, true, { text, button: website ? 'Open official website' : undefined }, website);
  }

  private async openNoteFile(id: number): Promise<void> {
    if (!toolApi.available) {
      this.showToast(copy.settings.later, undefined, undefined, true);
      return;
    }
    await saveNotes();
    const res = await toolApi.openNote(id);
    if (!res.ok) this.showToast("Qaebo can't open this note.", undefined, undefined, true);
  }

  /** "Open X": VS Code is on the built-in list (shown as not installed, with the official website button). A tool that is not on the list gets the same line without a button. Postman and Notepad open, so no line. */
  private toolNudge(text: string): void {
    const m = /^(?:please\s+)?open\s+(.{1,40}?)[.!]?$/i.exec(text);
    if (!m) return;
    const name = m[1].trim();
    if (/^(the|my|a|an|this|that|new|settings?|help|menu|tasks?|notes?|artifacts?|chat|focus|modes?)\b/i.test(name)) return;
    if (/^(vs ?code|visual studio code)$/i.test(name)) {
      this.nudge('tool', false, true);
      return;
    }
    if (/^(postman|notepad)$/i.test(name)) return;
    this.nudge('tool', false, true, { text: `${name[0].toUpperCase()}${name.slice(1)} is not installed.`, button: undefined });
  }

  /** Starting Focus from chat is never silent: one tap confirms. */
  private askStartFocus(): void {
    const F = copy.focusUi;
    if (this.focus.active) {
      this.showToast('Your shift is already running.', undefined, undefined, true);
      return;
    }
    this.openDialog(
      h(
        'div',
        { class: 'dlg' },
        h('h2', {}, F.startTitle),
        h('p', {}, F.startBody),
        h(
          'div',
          { class: 'dlg-actions' },
          h('button', { class: 'btn ghost', type: 'button', onclick: () => this.closeDialog() }, 'Cancel'),
          h(
            'button',
            {
              class: 'btn primary',
              type: 'button',
              onclick: () => {
                this.closeDialog();
                if (!this.focus.start()) this.showToast(F.over, undefined, undefined, true);
              },
            },
            F.start,
          ),
        ),
      ),
    );
  }

  /** Note mode: "Task: ..." and "Note: ..." save at once and say where they went. */
  private capture(isTask: boolean, raw: string): void {
    const note = (text: string, acts: Msg['acts']) => {
      this.msgs.push({ role: 'qaebo', text, bare: true, acts });
      this.mascot.set('success');
      this.renderThread();
      this.syncSend();
      this.persistRecents();
    };
    if (isTask) {
      const { t, due } = parseTask(raw),
        k = tasks.add(t || raw.trim(), due);
      note(`Added to Tasks${due ? `, due ${dueText(due)}` : ''}.`, [
        { label: 'View tasks', fn: () => this.setView('Tasks') },
        {
          label: 'Change date',
          ghost: true,
          fn: () => {
            editTask(k.id);
            this.setView('Tasks');
          },
        },
      ]);
    } else {
      const n = notes.add(raw.trim());
      note('Saved as a note.', [
        {
          label: 'View note',
          fn: () => {
            openNote(n.id);
            this.setView('Notes');
          },
        },
        { label: 'Open in Notepad', ghost: true, fn: () => void this.openNoteFile(n.id) },
      ]);
    }
  }

  private uiHost = {
    toast: (t: string, a?: string, fn?: () => void) => this.showToast(t, a, fn, true),
    confirm: (title: string, body: string, yes: string, onYes: () => void) =>
      this.openDialog(
        buildConfirm(
          title,
          body,
          yes,
          () => {
            this.closeDialog();
            onYes();
          },
          () => this.closeDialog(),
        ),
      ),
  };

  /** A divider marks a mode change only once a message is sent in the new mode. */
  private markMode(): void {
    if (this.mode !== this.modeSent && this.msgs.length) this.msgs.push({ role: 'divider', text: copy.modeSwitched(copy.modes[this.mode].name) });
    this.modeSent = this.mode;
  }

  /** Send a message on the user's behalf (used by the result card buttons). */
  private sendText(text: string): void {
    this.msgs.forEach((m) => {
      m.resumable = false;
    });
    this.markMode();
    this.msgs.push({ role: 'user', text });
    this.persistRecents();
    this.generate(text);
  }

  // ---------- urgent-change flow (plan 7.4) ----------
  private startFlow(kind: 'urgent' | 'bug', topic = ''): void {
    const flow: Flow = { kind, step: 0, answers: [], bug: {}, topic, chosen: null, typed: '', msg: null };
    this.flow = flow;
    this.mascot.set('thinking');
    this.generating = true;
    this.syncSend();
    if (flowApi.available) void this.openLiveFlow(flow);
    else this.later(() => this.introduce(), 700);
    this.renderThread();
  }

  private introduce(): void {
    const f = this.flow;
    if (!f) return;
    this.msgs.push({ role: 'qaebo', text: f.kind === 'bug' ? BUG_COPY.intro : URGENT_COPY.intro, bare: true });
    this.mascot.set('idle');
    this.generating = false;
    this.ask();
  }

  /** Desktop app: the core keeps the questions and answers; the UI only draws the current view. */
  private async openLiveFlow(flow: Flow): Promise<void> {
    const started = await flowApi.start(flow.kind, flow.topic);
    if (this.flow !== flow) return;
    if (!started.ok) {
      this.flow = null;
      this.finish(true);
      this.showError('brain');
      return;
    }
    flow.view = started.value;
    this.later(() => this.introduce(), 700);
  }

  private ask(): void {
    const f = this.flow;
    if (!f) return;
    f.msg = { role: 'qaebo', text: '', question: true };
    this.msgs.push(f.msg);
    this.renderThread();
    this.syncSend();
    this.focusQuestion();
  }

  private flowList(f: Flow) {
    return f.kind === 'bug' ? bugQuestions(f.bug) : QUESTIONS;
  }

  /** Next or Proceed (value = chosen row or typed text) and Skip (value undefined). */
  private nextQuestion(value: string | undefined): void {
    const f = this.flow;
    if (!f?.msg) return;
    if (f.view) {
      void this.liveStep(f, flowApi.answer(value ?? null));
      return;
    }
    if (f.kind === 'bug') f.bug[bugQuestions(f.bug)[f.step].key] = value;
    else f.answers[f.step] = value;
    f.step += 1;
    f.chosen = null;
    f.typed = '';
    if (f.step < this.flowList(f).length) {
      this.renderThread();
      this.focusQuestion();
      return;
    }
    f.msg.question = false;
    f.msg.summary = f.kind === 'bug' ? bugSummary(f.bug) : QUESTIONS.map((_, i) => f.answers[i]);
    this.flow = null;
    this.renderThread();
    if (f.kind === 'bug')
      this.compose(BUG_COPY.progress, 'working', (m) => {
        m.ticket = makeTicket(f.bug, f.topic);
      });
    else
      this.compose(URGENT_COPY.progress, 'planning', (m) => {
        m.card = makeCard(f.answers);
      });
  }

  private backQuestion(): void {
    const f = this.flow;
    if (!f || f.step === 0) return;
    if (f.view) {
      void this.liveStep(f, flowApi.back());
      return;
    }
    f.step -= 1;
    const q = this.flowList(f)[f.step];
    const v = f.kind === 'bug' ? f.bug[(q as unknown as { key: BugKey }).key] : f.answers[f.step];
    const i = v ? q.chips.indexOf(v) : -1;
    const oi = q.chips.indexOf('Other');
    f.chosen = i >= 0 ? i : v && oi >= 0 ? oi : null;
    f.typed = v && i < 0 ? v : '';
    this.renderThread();
    this.focusQuestion();
  }

  /** Shows the view the core returned for Next, Skip or Back; after the last question the reply starts. */
  private async liveStep(f: Flow, step: ReturnType<typeof flowApi.back>): Promise<void> {
    const done = await step;
    if (this.flow !== f || !f.msg) return;
    if (!done.ok) {
      this.flow = null;
      this.finish(true);
      this.showError('brain');
      return;
    }
    const view = done.value;
    f.view = view;
    f.step = view.step;
    const q = view.question;
    const at = view.answer && q ? q.chips.indexOf(view.answer) : -1;
    const other = q ? q.chips.indexOf('Other') : -1;
    f.chosen = at >= 0 ? at : view.answer && other >= 0 ? other : null;
    f.typed = view.answer && at < 0 ? view.answer : '';
    if (!view.ready) {
      this.renderThread();
      this.focusQuestion();
      return;
    }
    f.msg.question = false;
    f.msg.summary = view.summary.map((a) => a ?? undefined);
    this.flow = null;
    this.renderThread();
    void this.generateFlow(f.kind);
  }

  /** The reply for a finished flow: one structured result (card or ticket), all or nothing. */
  private async generateFlow(kind: 'urgent' | 'bug'): Promise<void> {
    this.lastKind = kind;
    const msg: Msg = { role: 'qaebo', text: '', analysis: true };
    this.msgs.push(msg);
    this.retryFlow = true;
    this.generating = true;
    this.mascot.set(kind === 'bug' ? 'working' : 'planning');
    this.renderThread();
    this.syncSend();
    this.thread.setAttribute('aria-busy', 'true');
    this.later(() => {
      msg.text = kind === 'bug' ? BUG_COPY.progress : URGENT_COPY.progress;
      const live = this.thread.querySelector<HTMLElement>('[data-streaming]');
      if (live) live.textContent = msg.text;
    }, 1600);
    let sent = await flowApi.finish();
    for (let tries = 0; !sent.ok && sent.error.includes('starting') && tries < 360 && this.generating; tries++) {
      await new Promise((resolve) => window.setTimeout(resolve, 500));
      if (this.generating) sent = await flowApi.finish();
    }
    if (!this.generating) {
      if (sent.ok) void chatApi.stop(sent.value);
      return;
    } // stopped before the reply started
    if (!sent.ok) {
      this.failFlow(msg, 'brain');
      return;
    }
    const id = sent.value;
    this.live = { id, end: null };
    let text = '';
    while (this.live?.id === id && !this.live.end) {
      const polled = await chatApi.poll(id);
      if (this.live?.id !== id) return;
      if (!polled.ok) {
        this.failFlow(msg, 'brain');
        return;
      }
      text += polled.value.delta;
      if (polled.value.error) {
        this.failFlow(msg, polled.value.error);
        return;
      }
      if (polled.value.end === 'stopped') return;
      if (polled.value.end) {
        this.live.end = polled.value.end;
        break;
      }
      await new Promise((resolve) => window.setTimeout(resolve, 50));
    }
    if (this.live?.id !== id) return;
    try {
      const parsed = JSON.parse(text);
      msg.text = '';
      if (kind === 'bug') msg.ticket = parsed as Ticket;
      else msg.card = { ...(parsed as Card), open: { must: true, defer: false, plan: false } };
    } catch {
      this.failFlow(msg, 'format');
      return;
    }
    this.retryFlow = false;
    this.finish(false);
  }

  private failFlow(msg: Msg, code: string): void {
    this.msgs = this.msgs.filter((m) => m !== msg);
    this.finish(true);
    this.showError(code === 'busy' ? 'brain' : code);
  }

  /** The old button is gone after a re-render: put focus on the new question so Esc and screen readers keep working. */
  private focusQuestion(): void {
    this.thread.querySelector<HTMLElement>('.qc-q')?.focus({ preventScroll: true });
  }

  private cancelFlow(): void {
    const f = this.flow;
    if (!f) return;
    if (f.msg) {
      f.msg.question = false;
      f.msg.text = copy.stopped;
    }
    this.flow = null;
    if (f.view) void flowApi.cancel();
    this.mascot.set('idle');
    this.renderThread();
    this.syncSend();
  }

  /** Progress hint at 1.6 s, then the result card at 3.6 s. */
  private compose(progress: string, mascot: 'planning' | 'working', build: (m: Msg) => void): void {
    this.generating = true;
    this.mascot.set(mascot);
    const msg: Msg = { role: 'qaebo', text: '', analysis: true };
    this.msgs.push(msg);
    this.renderThread();
    this.syncSend();
    this.thread.setAttribute('aria-busy', 'true');
    this.later(() => {
      msg.text = progress;
      const live = this.thread.querySelector<HTMLElement>('[data-streaming]');
      if (live) live.textContent = msg.text;
    }, 1600);
    this.later(() => {
      msg.text = '';
      build(msg);
      this.finish(false);
    }, 3600);
  }

  private later(fn: () => void, ms: number): void {
    this.timers.push(window.setTimeout(fn, ms));
  }

  private generate(prompt: string): void {
    if (chatApi.available) {
      void this.generateLive();
      return;
    }
    this.generating = true;
    this.mascot.set('thinking');
    const reply = mockReply(this.mode, prompt);
    const msg: Msg = { role: 'qaebo', text: '', structured: reply.structured, full: reply.text };
    this.msgs.push(msg);
    this.renderThread();
    this.syncSend();
    this.thread.setAttribute('aria-busy', 'true');
    this.later(() => {
      this.mascot.set(this.mode === 'plan' ? 'planning' : 'working');
      this.stream(msg);
    }, 900);
  }

  /** Frame-by-frame reveal at a steady rate (about 110 characters per second). Continues from msg.text, so it also serves Resume. */
  private stream(msg: Msg): void {
    const start = performance.now() - msg.text.length / 0.11;
    const frame = (now: number) => {
      if (!this.generating) return;
      const full = msg.full ?? msg.text; // grows while a real reply is still arriving
      const n = msg.kind ? full.length : Math.min(full.length, Math.floor((now - start) * 0.11)); // a validated result is shown whole
      if (n !== msg.text.length) {
        msg.text = full.slice(0, n);
        const live = this.thread.querySelector<HTMLElement>('[data-streaming]');
        if (live) live.textContent = msg.text;
        this.thread.scrollTop = this.thread.scrollHeight;
      }
      if (n < full.length || (this.live && !this.live.end)) requestAnimationFrame(frame);
      else this.finish(this.live?.end === 'capped');
    };
    requestAnimationFrame(frame);
  }

  private resume(msg: Msg): void {
    if (this.generating) return;
    msg.resumable = false;
    if (chatApi.available) {
      void this.generateLive(msg);
      return;
    }
    this.generating = true;
    this.mascot.set(this.mode === 'plan' ? 'planning' : 'working');
    this.renderThread();
    this.syncSend();
    this.thread.setAttribute('aria-busy', 'true');
    this.stream(msg);
  }

  private stopGenerating(): void {
    this.finish(true);
  }

  /** A real reply from the model server (desktop app). `resume` continues a stopped answer from the text already shown. */
  private async generateLive(resume?: Msg): Promise<void> {
    const turns = turnsFrom(this.msgs);
    const msg: Msg = resume ?? { role: 'qaebo', text: '', structured: true };
    msg.full = msg.text;
    if (!resume) this.msgs.push(msg);
    this.generating = true;
    this.mascot.set('thinking');
    this.renderThread();
    this.syncSend();
    this.thread.setAttribute('aria-busy', 'true');
    let sent = await chatApi.send(this.mode, turns, settings.response);
    // The model chosen last time may still be loading after launch: wait for it instead of failing.
    for (let tries = 0; !sent.ok && sent.error.includes('starting') && tries < 360 && this.generating; tries++) {
      await new Promise((resolve) => window.setTimeout(resolve, 500));
      if (this.generating) sent = await chatApi.send(this.mode, turns, settings.response);
    }
    if (!this.generating) {
      if (sent.ok) void chatApi.stop(sent.value);
      return;
    } // stopped before the reply started
    if (!sent.ok) {
      const refusal = /refused:([^:]*):(.*)/.exec(sent.error);
      if (refusal) this.refuse(refusal[2], refusal[1]);
      else this.failLive('brain');
      return;
    }
    this.live = { id: sent.value, end: null };
    this.mascot.set(this.mode === 'plan' ? 'planning' : 'working');
    this.stream(msg);
    void this.pump(msg, sent.value);
  }

  /** Moves new text from the engine into the message; the frame loop in `stream` shows it at a steady rate. */
  private async pump(msg: Msg, id: number): Promise<void> {
    while (this.live?.id === id && !this.live.end) {
      const polled = await chatApi.poll(id);
      if (this.live?.id !== id) return;
      if (!polled.ok) {
        this.failLive('brain');
        return;
      }
      const { delta, trimmed, end, error, kind, note, ext } = polled.value;
      if (kind) msg.kind = kind;
      if (ext) msg.ext = ext;
      if (trimmed) this.nudge('long', true); // always told, every time (FR-33)
      if (delta) msg.full = (msg.full ?? '') + delta;
      if (error === 'refused') {
        this.refuse(note ?? '', msg.kind);
        return;
      }
      if (error) {
        this.failLive(error);
        return;
      }
      if (note) msg.note = note;
      if (end) {
        this.live.end = end;
        return;
      }
      await new Promise((resolve) => window.setTimeout(resolve, 50));
    }
  }

  /** The core refused the request (SPEC-011): nothing of the answer is kept, and the refusal card says why. */
  private refuse(reason: string, category = ''): void {
    this.safeStarter = SAFE_STARTERS[category] ?? 'Generate test data';
    if (this.msgs[this.msgs.length - 1]?.role === 'qaebo') this.msgs.pop();
    const request = this.msgs[this.msgs.length - 1];
    if (request?.role === 'user') request.refused = true;
    this.finish(true);
    this.showError('refuse', reason);
  }

  /** A failed reply keeps what was shown (Resume) and shows the frozen error entry. */
  private failLive(code: string): void {
    // A structured result is all or nothing: drop the empty message, "Try again" asks again.
    if (this.msgs[this.msgs.length - 1]?.kind) this.msgs.pop();
    this.finish(true);
    this.showError(code === 'busy' ? 'brain' : code);
  }

  /** Server health from the core: the banner while it recovers, the Restart card when restarts ran out. */
  private async watchHealth(): Promise<void> {
    const polled = await chatApi.health();
    if (!polled.ok || polled.value === this.health) return;
    const before = this.health;
    this.health = polled.value;
    if (polled.value === 'recovering') this.showError('wrong');
    else if (polled.value === 'down') this.showError('brain');
    else if (before !== 'ok') {
      this.tips.querySelectorAll('.errcard').forEach((t) => t.remove());
      this.mascot.set('idle');
      this.syncStrip();
    }
  }

  private finish(stopped: boolean): void {
    this.timers.forEach((t) => window.clearTimeout(t));
    this.timers = [];
    const live = this.live;
    this.live = null;
    if (live && !live.end) void chatApi.stop(live.id);
    this.generating = false;
    this.thread.removeAttribute('aria-busy');
    const last = this.msgs[this.msgs.length - 1];
    if (stopped && last?.role === 'qaebo' && last.kind) {
      // Stop on a structured result: the partial answer is discarded, nothing to resume.
      Object.assign(last, { text: copy.stopped, full: '', kind: undefined, structured: false });
    } else if (stopped && last?.role === 'qaebo' && (live ? !last.analysis : last.full && last.text.length < last.full.length)) last.resumable = true;
    if (stopped && last?.analysis && !last.card && !last.ticket) last.text = copy.stopped;
    if (stopped && this.flow) this.cancelFlow();
    this.mascot.set(stopped ? 'idle' : 'success');
    if (this.view === 'chat') {
      this.renderThread();
      this.syncSend();
    }
    if (!stopped && last?.role === 'qaebo' && last.text && ++this.answers % 4 === 1) this.nudge('save', false, true);
    if (!this.hooks.isOpen()) this.hooks.finishedWhileClosed();
    this.persistRecents();
  }

  /** Dev helper: simulate an answer finishing while the panel is closed. */
  simulateBackgroundAnswer(): void {
    this.msgs.push({ role: 'qaebo', text: 'Here are 3 extra edge cases I thought of while you were away.', structured: true });
    this.mascot.set('success');
    if (this.view === 'chat') this.renderThread();
    this.hooks.finishedWhileClosed();
  }

  // ---------- dictation (simulated) ----------
  private toggleDictation(): void {
    if (this.dictation === 'listening') this.stopDictation();
    else if (this.dictation === 'idle' || this.dictation === 'blocked') {
      if (!this.micAllowed) {
        this.dictation = 'permission';
        this.renderInline();
        this.syncMic();
      } else this.startDictation();
    }
  }

  private startDictation(): void {
    this.dictation = 'listening';
    this.mascot.set('listening');
    this.renderInline();
    this.syncMic();
    const words = 'Draft login tests for the sign-in page'.split(' ');
    this.input.value = '';
    this.input.focus();
    words.forEach((w, i) =>
      this.later(
        () => {
          if (this.dictation !== 'listening') return;
          this.input.value += (i ? ' ' : '') + w;
          this.autoGrow();
          this.syncSend();
        },
        500 + i * 350,
      ),
    );
    this.later(() => this.stopDictation(), 500 + words.length * 350 + 400);
  }

  stopDictation(): void {
    if (this.dictation !== 'listening') return;
    this.dictation = 'processing';
    this.syncMic();
    this.later(() => {
      this.dictation = 'idle';
      this.mascot.set('idle');
      this.syncMic();
      this.syncSend();
      this.input.focus();
    }, 600);
  }

  /** Dev helper: put the mic into the blocked error state. */
  simulateMicBlocked(): void {
    this.dictation = 'blocked';
    this.mascot.set('idle');
    if (this.view !== 'chat') this.setView('chat');
    this.renderInline();
    this.syncMic();
  }

  // ---------- toast ----------
  // ---------- artifacts: save dialog (C4), direct save, host for the Artifacts views ----------
  private modeLabel(): string {
    return { test: 'Test', plan: 'Plan', note: 'Note' }[this.mode];
  }
  private promptBefore(m: Msg): string {
    for (let i = this.msgs.indexOf(m) - 1; i >= 0; i--) if (this.msgs[i].role === 'user') return this.msgs[i].text;
    return '';
  }

  private saved(m: Msg, id: number, cat: string): void {
    m.savedId = id;
    this.showToast(`Saved to Artifacts › ${cat}`, copy.view, () => this.setView('art:' + id));
    this.mascot.set('success');
  }

  private save(m: Msg): void {
    if (m.savedId) {
      this.showToast('Already saved', copy.view, () => this.setView('art:' + m.savedId));
      return;
    }
    // A review keeps the request line only: the pasted script stays out of the artifact.
    const asked = this.promptBefore(m),
      prompt = m.kind === 'Code reviews' ? instructionOf(asked) : asked,
      mode = this.modeLabel();
    this.openDialog(
      buildSaveDialog(
        { title: titleFrom(prompt || m.text), cat: m.kind ?? guessCategory(mode, prompt) },
        (title, cat) => {
          const a = addArtifact({ title, cat, mode, prompt, body: m.text, ext: m.ext });
          this.closeDialog();
          this.saved(m, a.id, cat);
        },
        () => this.closeDialog(),
      ),
    );
  }

  private saveDirect(m: Msg, cat: string, title: string, body: string, mode = this.modeLabel()): void {
    if (m.savedId) {
      this.showToast('Already saved', copy.view, () => this.setView('art:' + m.savedId));
      return;
    }
    this.saved(m, addArtifact({ title, cat, mode, prompt: this.promptBefore(m), body }).id, cat);
  }

  private artHost: Host = {
    go: (v) => this.setView(v),
    toast: (t, a, fn) => this.showToast(t, a, fn),
    copy: (t) => this.copyText(t),
    confirm: (title, body, yes, onYes) =>
      this.openDialog(
        buildConfirm(
          title,
          body,
          yes,
          () => {
            this.closeDialog();
            onYes();
          },
          () => this.closeDialog(),
        ),
      ),
  };

  // ---------- nudges and errors (catalog in nudges.ts) ----------
  private nudgeAllowed(level: string): boolean {
    return level === 'all' || (level === 'default' && settings.nudges !== 'minimal') || (level === 'proactive' && settings.nudges === 'proactive');
  }

  /** Show a catalog nudge. Once per session unless forced (dev panel). Level rules decide the rest. */
  nudge(id: string, force = false, again = false, over?: Partial<Nudge>, action?: () => void): void {
    const base = NUDGES.find((x) => x.id === id);
    if (!base) return;
    const n: Nudge = over ? { ...base, ...over } : base;
    if (!force && !this.hooks.isOpen()) {
      if (this.nudgeAllowed(n.level)) this.hooks.hintWhileClosed?.();
      return;
    } // closed: never shown, only a dot on the mascot
    if (!force && (!this.nudgeAllowed(n.level) || (this.tipsSeen.has(id) && !again))) return;
    this.tipsSeen.add(id);
    if (this.view !== 'chat') this.setView('chat');
    this.tips.querySelectorAll('.tip').forEach((t) => t.remove());
    const go = () => {
      if (action) action();
      else if (id === 'modes') this.setView('Modes');
      else if (id === 'tasks') this.setView('Tasks');
      else if (id === 'save') {
        const m = [...this.msgs].reverse().find((x) => x.role === 'qaebo' && x.text);
        if (m) this.save(m);
      } else this.showToast(copy.settings.later, undefined, undefined, true);
      this.tips.querySelectorAll('.tip').forEach((t) => t.remove());
    };
    const el = buildNudge(n, go, () => el.remove());
    this.tips.append(el);
    // subtle: fades out by itself unless the pointer or focus is on it
    window.setTimeout(() => {
      if (el.isConnected && !el.matches(':hover, :focus-within')) {
        el.classList.add('fade');
        window.setTimeout(() => el.remove(), 400);
      }
    }, 8000);
  }

  /** Show a catalog error. Dialog kind opens the repair box, Toast kind uses the toast. */
  showError(id: string, reason?: string): void {
    const entry = ERRORS.find((x) => x.id === id);
    if (!entry) return;
    const e = reason ? { ...entry, text: reason } : entry;
    if (e.kind !== 'Dialog' && !this.hooks.isOpen()) this.hooks.errorWhileClosed?.(e.title, BLOCKING.has(e.id));
    if (this.view !== 'chat') this.setView('chat');
    const later = () => this.showToast(copy.settings.later, undefined, undefined, true);
    if (e.kind === 'Toast') {
      this.showToast(e.title + (e.buttons.length ? '' : ''), e.buttons[0], later, true);
      return;
    }
    if (e.kind === 'Dialog') {
      this.mascot.set('problem');
      this.openDialog(
        h(
          'div',
          { class: 'dlg dlg-error' },
          h('h2', {}, e.title),
          h('p', {}, e.text),
          h(
            'div',
            { class: 'dlg-actions' },
            h(
              'button',
              {
                class: 'btn ghost',
                type: 'button',
                onclick: () => {
                  this.closeDialog();
                  this.mascot.set('idle');
                },
              },
              e.buttons[1],
            ),
            h(
              'button',
              {
                class: 'btn primary',
                type: 'button',
                onclick: () => {
                  this.closeDialog();
                  this.mascot.set('idle');
                  if (e.id === 'repair' && storage.available) this.maint('repair');
                  else later();
                },
              },
              e.buttons[0],
            ),
          ),
        ),
      );
      return;
    }
    this.tips.querySelectorAll('.errcard').forEach((t) => t.remove());
    this.mascot.set(e.kind === 'Refusal' ? 'refusal' : 'problem');
    const drop = () => {
      this.tips.querySelectorAll('.errcard').forEach((t) => t.remove());
      this.mascot.set('idle');
      this.syncStrip();
    };
    const paused = this.pending();
    this.tips.append(
      buildError(
        e,
        (b) => {
          if (b === 'Stop') this.stopGenerating();
          else if (b === 'Restart' && chatApi.available) this.maint('restart');
          else if (b === 'Try again' && e.id === 'format') this.tryAgain(paused);
          else if (reason && e.id === 'refuse') this.useStarter(this.safeStarter);
          else later();
          drop();
        },
        drop,
      ),
    );
    this.syncStrip();
  }

  /** "Try again" on the format card: continue a stopped answer, or ask again when there is nothing to continue. */
  private lastFlowKind(): 'urgent' | 'bug' {
    return this.lastKind;
  }

  private tryAgain(paused?: Msg): void {
    if (this.retryFlow && !this.generating && flowApi.available) void this.generateFlow(this.lastFlowKind());
    else if (paused) this.resume(paused);
    else if (chatApi.available && this.msgs[this.msgs.length - 1]?.role === 'user' && !this.generating) void this.generateLive();
  }

  /** About privacy: opened from Settings and Help. Closes the Menu window first so the dialog sits alone. */
  private openPrivacy(): void {
    this.openDialog(buildPrivacy(() => this.closeDialog()));
    this.dlg.querySelector('.dlg-box')?.classList.add('priv');
  }

  /** Licences and third-party notices: opened from Settings, About. */
  private openLicences(): void {
    this.openDialog(buildLicences(() => this.closeDialog()));
    this.dlg.querySelector('.dlg-box')?.classList.add('lic');
  }

  private openDialog(content: HTMLElement): void {
    this.dlgReturn = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    clear(this.dlg);
    this.dlg.append(h('div', { class: 'modal dlg-box', tabindex: '-1', role: 'dialog', 'aria-modal': 'true', 'aria-label': content.querySelector('h2')?.textContent ?? 'Dialog' }, content));
    this.dlg.hidden = false;
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        this.dlg.dataset.open = 'true';
      }),
    );
    this.dlg.querySelector<HTMLElement>('.modal')?.focus();
  }

  private closeDialog(): void {
    this.dlg.dataset.open = 'false';
    window.setTimeout(() => {
      this.dlg.hidden = true;
      clear(this.dlg);
    }, 160);
    this.dlgReturn?.focus();
  }

  private dlgKeys(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      e.stopPropagation();
      if (!this.dlgLocked) this.closeDialog();
      return;
    }
    if (e.key !== 'Tab') return;
    const items = [...this.dlg.querySelectorAll<HTMLElement>('button, input, select, [tabindex="0"]')];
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
  private copyText(t: string): void {
    navigator.clipboard?.writeText(t).catch(() => undefined);
    this.showToast(copy.copied);
  }

  /** Shift ended by itself: one centred line right under the chat box. It leaves after 7 seconds or when the next tip comes. */
  shiftEnded(text: string): void {
    this.tips.querySelectorAll('.tip').forEach((t) => t.remove());
    const el = h('div', { class: 'shiftend tip', role: 'status' }, text);
    this.tips.append(el);
    window.setTimeout(() => el.remove(), 7000);
  }

  private toastWired = false;
  private toastHide: () => void = () => {};
  /** FR-116: toasts are plain (no icon), 5 s, with at most one link. `plain` is kept for older callers. */
  showToast(text: string, action?: string, onAction: () => void = () => this.setView(copy.menu.recent), _plain = false): void {
    clear(this.toast);
    this.toast.append(
      h('span', {}, text),
      ...(action
        ? [
            h(
              'button',
              {
                class: 'btn ghost small',
                type: 'button',
                onclick: () => {
                  this.toast.classList.remove('show');
                  onAction();
                },
              },
              action,
            ),
          ]
        : []),
    );
    this.toast.classList.add('show');
    window.clearTimeout(this.toastTimer);
    const hide = () => {
      this.toastTimer = window.setTimeout(() => this.toast.classList.remove('show'), 5000);
    };
    hide();
    // FR-116: 5 s, paused while the pointer is over it or keyboard focus is inside it, then 5 s again
    this.toast.onmouseenter = () => window.clearTimeout(this.toastTimer);
    this.toast.onmouseleave = () => {
      if (!this.toast.matches(':focus-within')) hide();
    };
    this.toastHide = hide;
    if (!this.toastWired) {
      this.toastWired = true;
      this.toast.addEventListener('focusin', () => window.clearTimeout(this.toastTimer));
      this.toast.addEventListener('focusout', () => {
        if (!this.toast.matches(':hover')) this.toastHide();
      });
    }
  }
}

/** Plain-text copy of an urgent-change card, stored as the artifact body. */
function cardText(c: Card): string {
  const items = (l: Card['must']) => l.map((i) => `- ${i.text} (${i.mins} min, ${i.risk})`).join('\n');
  return [
    c.title,
    c.summary,
    '',
    'Impacted areas:',
    ...c.impacted.map((x) => `- ${x}`),
    '',
    'Must do:',
    items(c.must),
    '',
    'Can defer:',
    items(c.defer),
    '',
    'Assumptions:',
    ...c.assumptions.map((x) => `- ${x}`),
    '',
    'Not covered:',
    ...c.notCovered.map((x) => `- ${x}`),
  ].join('\n');
}
