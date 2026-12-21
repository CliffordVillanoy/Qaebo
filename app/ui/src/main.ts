import { NUDGES, ERRORS } from './nudges.js';
import { h, icon } from './dom.js';
import { copy } from './copy.js';
import { apply, reducedMotion, settings, onSettings } from './store.js';
import { Mascot, MASCOT_STATES, type MascotState } from './mascot.js';
import { Chat } from './chat.js';
import { Onboarding } from './onboarding.js';
import { Focus } from './focus.js';
import { loadAll } from './persist.js';

apply();

const stage = document.getElementById('stage') as HTMLElement;
const mascot = new Mascot();
const win = h('div', { class: 'window', 'data-open': 'false', 'data-layout': 'wide' });
const badge = h('span', { class: 'badge', hidden: true, 'aria-label': 'New answer' });
const mascotBtn = h('button', { class: 'mascot-btn', type: 'button', 'aria-expanded': 'false', 'aria-label': copy.openChat }, mascot.art, badge, mascot.status);
const strip = h('button', { class: 'notch-strip', type: 'button', tabindex: '-1', 'aria-hidden': 'true', onclick: () => mascotBtn.click() });
const dock = h('div', { class: 'dock' }, mascotBtn, strip);

let greeted = false;
let foldedForMenu = false;
let problem = '';
let endedLine = false,
  endedTimer = 0;
const RANK = { hint: 1, answer: 2, error: 3 };
/** One dot on the mascot: red for a problem, green for a new answer, blue for a hint. The higher one wins. */
function setBadge(kind: keyof typeof RANK): void {
  const cur = badge.dataset.kind as keyof typeof RANK | undefined;
  if (!badge.hidden && cur && RANK[cur] > RANK[kind]) return;
  badge.hidden = false;
  badge.dataset.kind = kind;
  badge.setAttribute('aria-label', kind === 'error' ? 'Problem' : kind === 'hint' ? 'Hint waiting' : 'New answer');
}
const focus = new Focus(mascot);
const chat = new Chat(
  mascot,
  {
    close: () => closePanel(),
    isOpen: () => win.dataset.open === 'true' || win.dataset.open === 'opening',
    finishedWhileClosed: () => {
      if (win.dataset.open === 'false' || win.dataset.open === 'closing') {
        setBadge('answer');
        showReady();
      }
    },
    // Menu window open: the notch folds to closed and comes back when the window closes
    menuWindow: (open) => {
      if (!settings.notch) return;
      if (open && win.dataset.open === 'true') {
        foldedForMenu = true;
        closePanel(true);
      } else if (!open && foldedForMenu) {
        foldedForMenu = false;
        window.setTimeout(openPanel, notchMs() + 40);
      }
    },
    // closed notch: a blocking error shows one line and a dot, a minor error only a dot
    errorWhileClosed: (title, blocking) => {
      setBadge('error');
      problem = blocking ? title : '';
      syncStatus();
    },
    // closed notch: a nudge is never shown, only a quiet dot
    hintWhileClosed: () => setBadge('hint'),
  },
  focus,
);
// Saved data (SPEC-005): load it, and offer Repair when it is unreadable. Before the first folder is confirmed there is nothing to load.
void loadAll().then((status) => {
  if (status === 'needs_repair') chat.showError('repair');
});
void chat.loadHistory();
const ob = new Onboarding(mascot, () =>
  ob.hide(() => {
    mascot.set('greeting');
    mascotBtn.focus();
  }),
);
// Notch mode: Menu and Settings sit in the upper right corner of the open notch, also during a work shift
const corner = h(
  'div',
  { class: 'ncorner' },
  h('button', { class: 'icon-btn small', type: 'button', title: copy.menuButton, 'aria-label': copy.menuButton, onclick: () => chat.setView('History') }, icon('new-menu')),
  h('button', { class: 'icon-btn small', type: 'button', title: copy.menu.settings, 'aria-label': copy.menu.settings, onclick: () => chat.setView('settings') }, icon('settings')),
);
win.append(chat.el, ob.el, dock, corner);
stage.append(h('div', { class: 'taskbar', 'aria-hidden': 'true' }), win);

// ---- closed notch: one status line (Answer ready, Thinking, Listening) next to the mascot ----
let ready = false,
  readyTimer = 0;
function syncStatus(): void {
  const closed = settings.notch && win.dataset.open === 'false' && !focus.active;
  const s = !closed
    ? ''
    : problem
      ? 'problem'
      : endedLine
        ? 'ended'
        : ready
          ? 'ready'
          : mascot.state === 'listening'
            ? 'listening'
            : ['thinking', 'working', 'planning', 'inspecting'].includes(mascot.state)
              ? 'thinking'
              : '';
  if (s) {
    const label = s === 'problem' ? problem : s === 'ended' ? copy.focusUi.ended : s === 'ready' ? copy.notch.ready : s === 'listening' ? copy.notch.listening : copy.notch.thinking;
    const extra =
      s === 'ended'
        ? null
        : s === 'ready' || s === 'problem'
          ? h('span', { class: 'pill' }, copy.notch.open)
          : s === 'listening'
            ? h('span', { class: 'wave' }, ...[6, 12, 18, 10, 16, 8, 14].map((n) => h('i', { style: `--h:${n}px` })))
            : h('span', { class: 'dots' }, h('i'), h('i'), h('i'));
    strip.replaceChildren(...[h('span', { class: 't' }, label), extra].filter((n): n is HTMLElement => !!n));
    win.dataset.status = s;
  } else {
    delete win.dataset.status;
    strip.replaceChildren();
  }
}
function showReady(): void {
  ready = true;
  window.clearTimeout(readyTimer);
  readyTimer = window.setTimeout(() => {
    ready = false;
    syncStatus();
  }, 6000);
  syncStatus();
}
mascot.onChange(syncStatus);

// ---- Focus: no chat box while a shift runs. Card under the mascot, or in the notch (clock beside the mascot, tasks when open) ----
function syncFocus(): void {
  if (focus.active) win.dataset.focus = 'on';
  else delete win.dataset.focus;
  if (settings.notch) {
    dock.append(focus.clock);
    focus.card.remove();
  } else {
    focus.slot.append(focus.clock);
    win.append(focus.card);
  } // the card shows only while the chat is closed; the strip lives in the chat
  focus.setCompact(settings.notch);
  syncStatus();
  if (focus.active && !settings.notch)
    requestAnimationFrame(() => {
      // keep the whole card on screen
      const lack = Math.max(0, focus.card.getBoundingClientRect().bottom + 16 - innerHeight);
      if (lack) moveTo(off.x, off.y - lack, true);
    });
}
focus.onChange(syncFocus);
/** The shift ended by itself: one line, inside the closed notch, or under the chat box (which comes back). */
function showEnded(): void {
  if (settings.notch && win.dataset.open === 'false') {
    endedLine = true;
    window.clearTimeout(endedTimer);
    endedTimer = window.setTimeout(() => {
      endedLine = false;
      syncStatus();
    }, 7000);
    syncStatus();
    return;
  }
  openPanel();
  chat.shiftEnded(copy.focusUi.ended);
}
focus.onEnded(() => {
  showEnded();
  if (!settings.shiftAlert) return;
  mascot.set('success');
  window.setTimeout(() => {
    if (mascot.state === 'success' && !focus.active) mascot.set('idle');
  }, 4000);
});

const notchMs = () => parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--dur-notch')) || 0;
const slowMs = () => parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--dur-slow')) || 0;

function openPanel(): void {
  if (win.dataset.open === 'true' || win.dataset.open === 'opening') return;
  badge.hidden = true;
  delete badge.dataset.kind;
  problem = '';
  endedLine = false;
  window.clearTimeout(endedTimer);
  ready = false;
  window.clearTimeout(readyTimer);
  win.dataset.open = 'opening';
  syncStatus(); // window grows first; mascot stays anchored
  mascotBtn.setAttribute('aria-expanded', 'true');
  mascotBtn.ariaLabel = copy.closeChat;
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      win.dataset.open = 'true';
    }),
  );
  chat.onOpen();
  fitOpen();
  if (!greeted) {
    greeted = true;
    mascot.set('greeting');
  }
}

function closePanel(fold = false): void {
  if (win.dataset.open !== 'true') return;
  win.dataset.open = 'closing'; // CSS animation out, then shrink the window
  mascotBtn.setAttribute('aria-expanded', 'false');
  mascotBtn.ariaLabel = copy.openChat;
  window.setTimeout(
    () => {
      win.dataset.open = 'false';
      if (!fold) mascotBtn.focus();
      syncStatus();
    },
    settings.notch ? notchMs() : slowMs(),
  );
}

// ---- drag Qaebo anywhere on screen: hold the icon and move; Alt+arrow keys move it too ----
const POS = 'qaebo-proto-pos';
let off = { x: 0, y: 0 };
try {
  const p = JSON.parse(localStorage.getItem(POS) ?? '{}');
  if (Number.isFinite(p.x) && Number.isFinite(p.y)) off = { x: p.x, y: p.y };
} catch {
  /* no saved position */
}
const place = (): void => {
  win.style.translate = settings.notch ? '' : `${off.x}px ${off.y}px`;
};
const syncNotch = (): void => {
  win.dataset.notch = String(settings.notch);
  place();
  syncFocus();
};
onSettings(syncNotch);
/** Keep the icon fully on screen (and, when open, the 440 px chat inside the width). */
function clampTo(x: number, y: number, wide = false): { x: number; y: number } {
  const b = mascotBtn.getBoundingClientRect(),
    w = win.getBoundingClientRect();
  const b0 = { l: b.left - off.x, t: b.top - off.y, r: b.right - off.x, b: b.bottom - off.y };
  let minX = -b0.l,
    maxX = innerWidth - b0.r;
  if (wide) {
    const w0l = w.left - off.x,
      w0r = w.right - off.x;
    minX = Math.max(minX, 8 - w0l);
    maxX = Math.min(maxX, innerWidth - 8 - w0r);
  }
  return { x: Math.min(Math.max(x, minX), Math.max(minX, maxX)), y: Math.min(Math.max(y, -b0.t), Math.max(-b0.t, innerHeight - b0.b)) };
}
const save = (): void => {
  try {
    localStorage.setItem(POS, JSON.stringify(off));
  } catch {
    /* storage unavailable */
  }
};
function moveTo(x: number, y: number, wide = false): void {
  if (settings.notch) return;
  off = clampTo(x, y, wide);
  place();
  save();
}
function fitOpen(): void {
  if (settings.notch) return; // an open chat needs room: inside the width, and about 300 px under the icon
  const b = mascotBtn.getBoundingClientRect();
  const lack = Math.max(0, b.bottom + 300 - innerHeight);
  moveTo(off.x, off.y - lack, true);
}
let drag: { id: number; sx: number; sy: number; ox: number; oy: number; on: boolean } | null = null;
let swallow = false;
mascotBtn.addEventListener('pointerdown', (e) => {
  if (ob.active || settings.notch || e.button !== 0) return;
  drag = { id: e.pointerId, sx: e.clientX, sy: e.clientY, ox: off.x, oy: off.y, on: false };
  mascotBtn.setPointerCapture(e.pointerId); // a fast flick must not lose the icon
});
mascotBtn.addEventListener('pointermove', (e) => {
  if (!drag || e.pointerId !== drag.id) return;
  if (!drag.on) {
    if (Math.hypot(e.clientX - drag.sx, e.clientY - drag.sy) < 6) return; // a click, not a drag
    drag.on = true;
    win.classList.add('dragging');
  }
  off = clampTo(drag.ox + e.clientX - drag.sx, drag.oy + e.clientY - drag.sy);
  place();
});
const endDrag = (e: PointerEvent): void => {
  if (!drag || e.pointerId !== drag.id) return;
  if (drag.on) {
    swallow = true;
    setTimeout(() => {
      swallow = false;
    });
    win.classList.remove('dragging');
    if (win.dataset.open === 'true') fitOpen();
    else save();
  }
  drag = null;
};
mascotBtn.addEventListener('pointerup', endDrag);
mascotBtn.addEventListener('pointercancel', endDrag);
mascotBtn.addEventListener(
  'click',
  (e) => {
    if (swallow) {
      e.stopImmediatePropagation();
      e.preventDefault();
    }
  },
  true,
);
mascotBtn.addEventListener('keydown', (e) => {
  if (!e.altKey || !e.key.startsWith('Arrow')) return;
  e.preventDefault();
  const d = e.shiftKey ? 80 : 20;
  moveTo(off.x + (e.key === 'ArrowRight' ? d : e.key === 'ArrowLeft' ? -d : 0), off.y + (e.key === 'ArrowDown' ? d : e.key === 'ArrowUp' ? -d : 0), win.dataset.open === 'true');
});
addEventListener('resize', () => moveTo(off.x, off.y));
syncNotch();
requestAnimationFrame(() => moveTo(off.x, off.y)); // a saved position from a bigger screen is pulled back in

mascotBtn.addEventListener('click', () => {
  if (ob.active) return;
  if (win.dataset.open === 'true') closePanel();
  else openPanel();
});
if (!Onboarding.isDone()) ob.start();
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && win.dataset.open === 'true') closePanel();
  if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'd') {
    e.preventDefault();
    dev.hidden = !dev.hidden;
  }
});

// ---- hidden dev panel (Ctrl+Shift+D) ----
const dev = h('aside', { class: 'dev', hidden: true, 'aria-label': 'Developer panel' }, h('h2', {}, 'Dev panel'));
const sec = (t: string) => dev.append(h('h3', {}, t));
sec('Mascot state');
const grid = h('div', { class: 'dev-grid' });
MASCOT_STATES.forEach((s: MascotState) => grid.append(h('button', { class: 'btn secondary small', type: 'button', onclick: () => mascot.set(s) }, s)));
dev.append(grid);
sec('Layout and events');
dev.append(
  h(
    'button',
    {
      class: 'btn secondary small',
      type: 'button',
      onclick: () => {
        closePanel();
        window.setTimeout(() => chat.simulateBackgroundAnswer(), slowMs() + 50);
      },
    },
    'Answer finishes while closed',
  ),
  h('button', { class: 'btn secondary small', type: 'button', onclick: () => chat.simulateMicBlocked() }, 'Mic blocked'),
  h('button', { class: 'btn secondary small', type: 'button', onclick: () => chat.devLoadRecents() }, 'Load sample recent chats'),
  h(
    'button',
    {
      class: 'btn secondary small',
      type: 'button',
      onclick: () => {
        Onboarding.reset();
        location.reload();
      },
    },
    'Restart onboarding',
  ),
  h('button', { class: 'btn secondary small', type: 'button', onclick: () => chat.devClearChats() }, 'Clear all chats'),
);
sec('Nudges');
const nGrid = h('div', { class: 'dev-grid' });
NUDGES.forEach((n) =>
  nGrid.append(
    h(
      'button',
      {
        class: 'btn secondary small',
        type: 'button',
        title: n.text,
        onclick: () => {
          openPanel();
          chat.nudge(n.id, true);
        },
      },
      n.id + ' (' + n.level + ')',
    ),
  ),
);
dev.append(nGrid);
sec('Errors');
const eGrid = h('div', { class: 'dev-grid' });
ERRORS.forEach((e) =>
  eGrid.append(
    h(
      'button',
      {
        class: 'btn secondary small',
        type: 'button',
        title: e.title,
        onclick: () => {
          openPanel();
          chat.showError(e.id);
        },
      },
      (e.id === 'brain' ? 'AI model' : e.id) + ' (' + e.kind + ')',
    ),
  ),
);
dev.append(eGrid);
sec('Restart and Repair');
const flag = (label: string, key: 'devRestartFails' | 'devRepairNeedsYou') => {
  const b = h('button', { class: 'btn secondary small', type: 'button', 'aria-pressed': 'false' }, label + ': off');
  b.addEventListener('click', () => {
    chat[key] = !chat[key];
    b.textContent = `${label}: ${chat[key] ? 'on' : 'off'}`;
    b.setAttribute('aria-pressed', String(chat[key]));
  });
  return b;
};
dev.append(flag('Restart fails', 'devRestartFails'), flag('Repair needs you', 'devRepairNeedsYou'));
const bm = h('button', { class: 'btn secondary small', type: 'button', 'aria-pressed': 'false' }, 'AI model file missing: off');
bm.addEventListener('click', () => {
  const on = bm.getAttribute('aria-pressed') !== 'true';
  chat.devBrainMissing(on);
  bm.setAttribute('aria-pressed', String(on));
  bm.textContent = `AI model file missing: ${on ? 'on' : 'off'}`;
});
dev.append(bm);
sec('Focus shift');
dev.append(
  h('button', { class: 'btn secondary small', type: 'button', onclick: () => focus.start() }, 'Start shift'),
  h('button', { class: 'btn secondary small', type: 'button', onclick: () => focus.pretend(10 * 60) }, 'Pretend it is 10:00'),
  h('button', { class: 'btn secondary small', type: 'button', onclick: () => focus.pretend(14 * 60 + 47) }, 'Pretend it is 14:47'),
  h('button', { class: 'btn secondary small', type: 'button', onclick: () => focus.pretend(18 * 60 + 30) }, 'Pretend it is 18:30'),
  h('button', { class: 'btn secondary small', type: 'button', onclick: () => focus.pretend(null) }, 'Use the real clock'),
  h('button', { class: 'btn secondary small', type: 'button', onclick: () => focus.jump('lunch') }, 'Jump to Lunch'),
  h('button', { class: 'btn secondary small', type: 'button', onclick: () => focus.jump('overtime') }, 'Jump to Overtime'),
  h('button', { class: 'btn secondary small', type: 'button', onclick: () => focus.jump('end') }, '5 s before the end'),
);
sec('Onboarding screens');
const obGrid = h('div', { class: 'dev-grid' });
(['setup', 'welcome', 'brain', 'folder', 'download', 'provider'] as const).forEach((n, i) =>
  obGrid.append(
    h(
      'button',
      {
        class: 'btn secondary small',
        type: 'button',
        onclick: () => {
          closePanel();
          ob.jump(n);
        },
      },
      `O${i + 1} ${n === 'brain' ? 'AI model' : n}`,
    ),
  ),
);
dev.append(obGrid);
document.body.append(dev);

// Test hooks for screenshots only (no data leaves the page).
(window as unknown as { qaebo: object }).qaebo = { open: openPanel, close: closePanel, mascot, chat, focus, reducedMotion };

// continue or end a shift left on before a restart; last, so everything it opens (the chat, the position) is set up
focus.resume();
