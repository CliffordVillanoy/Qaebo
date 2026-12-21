// Urgent-change flow (UI plan v3 section 7.4): quick questions, then the result card C3. All content is canned.
import { h, icon, clear } from './dom.js';

export type Risk = 'high' | 'medium' | 'low';
export interface Item {
  text: string;
  mins: number;
  risk: Risk;
  done?: boolean;
}
export interface Card {
  title: string;
  basis: string;
  must: Item[];
  defer: Item[];
  summary: string;
  impacted: string[];
  plan: { at: string; text: string }[];
  assumptions: string[];
  notCovered: string[];
  open: { must: boolean; defer: boolean; plan: boolean };
}
export interface Question {
  text: string;
  chips: string[];
  hints?: string[];
  area?: { placeholder: string; help?: string; single?: boolean };
}

export const QUESTIONS: Question[] = [
  { text: 'How much time do you have?', chips: ['1 hour', '3 hours', '1 day', 'Other'] },
  { text: 'What does the change touch?', chips: ['Sign-in', 'Payments', 'Data', 'Other'] },
  { text: 'Is this going out today?', chips: ['Yes', 'Not sure'] },
];

export const URGENT_COPY = {
  intro: 'Got it. I have 3 quick questions. You can skip any of them.',
  skip: 'Skip',
  skipped: 'Skipped',
  progress: 'Ranking risks…',
  must: 'Must do',
  defer: 'Can defer',
  impacted: 'Impacted areas',
  plan: 'Time-boxed plan',
  assumptions: 'Assumptions',
  notCovered: 'Not covered',
  tests: 'Draft test cases for this test items',
  save: 'Save',
  saved: 'Saved to Urgent test items',
  why: { high: 'Core path. A failure blocks users.', medium: 'Common path. A failure is noticeable.', low: 'Rarely used. A failure is minor.' } as Record<Risk, string>,
  riskWord: { high: 'High', medium: 'Medium', low: 'Low' } as Record<Risk, string>,
  riskSymbol: { high: '▲', medium: '◆', low: '●' } as Record<Risk, string>,
};

const POOLS: Record<string, { text: string; mins: number; risk: Risk }[]> = {
  'Sign-in': [
    { text: 'Sign in with a valid account', mins: 10, risk: 'high' },
    { text: 'Wrong password shows a clear error', mins: 10, risk: 'high' },
    { text: 'Session stays active after refresh', mins: 15, risk: 'medium' },
    { text: 'Locked account shows the lock message', mins: 10, risk: 'medium' },
    { text: 'Remember-me keeps the user signed in', mins: 15, risk: 'low' },
    { text: 'Logout ends the session', mins: 5, risk: 'low' },
  ],
  Payments: [
    { text: 'Pay with a valid card', mins: 15, risk: 'high' },
    { text: 'No duplicate charge after a retry', mins: 20, risk: 'high' },
    { text: 'Declined card shows a clear error', mins: 10, risk: 'medium' },
    { text: 'Receipt shows the right total', mins: 10, risk: 'medium' },
    { text: 'Refund keeps the order status correct', mins: 20, risk: 'low' },
    { text: 'Currency formatting on the summary', mins: 5, risk: 'low' },
  ],
  Data: [
    { text: 'Existing records still open after the change', mins: 15, risk: 'high' },
    { text: 'New records save every required field', mins: 15, risk: 'high' },
    { text: 'Edit and save keeps old values', mins: 10, risk: 'medium' },
    { text: 'Export matches what is on screen', mins: 15, risk: 'medium' },
    { text: 'Empty and very long values', mins: 10, risk: 'low' },
    { text: 'Search still finds changed records', mins: 5, risk: 'low' },
  ],
  Other: [
    { text: 'The main flow works start to finish', mins: 15, risk: 'high' },
    { text: 'The changed screen shows correct data', mins: 10, risk: 'high' },
    { text: 'Related screens still work', mins: 15, risk: 'medium' },
    { text: 'Error messages still make sense', mins: 10, risk: 'medium' },
    { text: 'Layout on a small window', mins: 10, risk: 'low' },
    { text: 'Keyboard-only use', mins: 10, risk: 'low' },
  ],
};

/** Answers are in question order; undefined means the question was skipped. */
const IMPACTED: Record<string, string[]> = {
  'Sign-in': ['Sign-in and sign-out', 'Session handling', 'Account lock'],
  Payments: ['Checkout and payment', 'Receipts and refunds', 'Order status'],
  Data: ['Saving and editing records', 'Export', 'Search'],
  Other: ['The changed screen', 'Screens that use the same data'],
};

export function makeCard(answers: (string | undefined)[]): Card {
  const [time, area, today] = answers;
  const key = area && POOLS[area] ? area : 'Other';
  const mustCount = time === '1 hour' ? 2 : time === '1 day' ? 4 : 3;
  const pool = POOLS[key].map((i) => ({ ...i }));
  const assumptions: string[] = [];
  assumptions.push(time && time !== 'Other' ? `You have about ${time === '1 day' ? 'a day' : time}.` : 'You did not say how much time you have, so I assumed about 3 hours.');
  assumptions.push(area && area !== 'Other' ? `The change touches ${area.toLowerCase()}.` : 'You did not say what the change touches, so I used the main flow.');
  assumptions.push(today === 'Yes' ? 'The change goes out today.' : 'The release date is not fixed, so I ranked by risk only.');
  assumptions.push('The change is already built and in a test build.');
  const must = pool.slice(0, mustCount);
  const mustMins = must.reduce((n, i) => n + i.mins, 0);
  const budget = time === '1 hour' ? 60 : time === '1 day' ? 480 : 180;
  let at = 0;
  const plan = must.map((i) => {
    const row = { at: `${at}–${at + i.mins} min`, text: i.text };
    at += i.mins;
    return row;
  });
  plan.push({ at: `${at}–${Math.min(budget, at + 15)} min`, text: 'Write up results and tell the team' });
  const areaLabel = area && area !== 'Other' ? area.toLowerCase() : 'the main flow';
  const timeLabel = time && time !== 'Other' ? (time === '1 day' ? 'a day' : time) : 'about 3 hours';
  return {
    summary: `A change to ${areaLabel} with ${timeLabel} to test. The must-do checks take about ${mustMins} min and fit the time.`,
    impacted: IMPACTED[key],
    plan,
    title: 'Urgent-change analysis',
    basis: [time, area, today === 'Yes' ? 'Going out today' : null].filter((x) => x && x !== 'Other').join(' · ') || 'Based on my assumptions',
    must,
    defer: pool.slice(mustCount),
    assumptions,
    notCovered: ['Performance and load.', 'Accessibility.', 'Areas the change does not touch.'],
    open: { must: true, defer: false, plan: false },
  };
}

export interface CardActions {
  tests(): void;
  save(): void;
}

function badge(r: Risk): HTMLElement {
  return h('span', { class: `risk ${r}` }, h('span', { 'aria-hidden': 'true' }, URGENT_COPY.riskSymbol[r]), ' ', URGENT_COPY.riskWord[r]);
}

/** Result card C3. Expand state and ticks are kept on the card object and updated in place, so scrolling never jumps. */
export function buildCard(card: Card, act: CardActions): HTMLElement {
  const total = (items: Item[]) => items.reduce((n, i) => n + i.mins, 0);

  const planSection = (): HTMLElement => {
    const panel = h(
      'ol',
      { class: 'uc-plan', id: `uc-plan-${Math.random().toString(36).slice(2, 7)}` },
      ...card.plan.map((p) => h('li', {}, h('span', { class: 'uc-at' }, p.at), h('span', {}, p.text))),
    );
    const head = h(
      'button',
      { class: 'uc-head', type: 'button', 'aria-expanded': String(card.open.plan), 'aria-controls': panel.id },
      icon('chevron-right'),
      h('span', { class: 'uc-label' }, URGENT_COPY.plan),
    );
    panel.hidden = !card.open.plan;
    head.addEventListener('click', () => {
      card.open.plan = !card.open.plan;
      head.setAttribute('aria-expanded', String(card.open.plan));
      panel.hidden = !card.open.plan;
    });
    return h('section', { class: 'uc-section' }, head, panel);
  };

  const section = (key: 'must' | 'defer', label: string, items: Item[]): HTMLElement => {
    const panel = h('ul', { class: 'uc-list', id: `uc-${key}-${Math.random().toString(36).slice(2, 7)}` });
    items.forEach((it) => {
      const box = h('input', { type: 'checkbox', class: 'uc-check', 'aria-label': it.text });
      box.checked = !!it.done;
      box.addEventListener('change', () => {
        it.done = box.checked;
      });
      panel.append(
        h(
          'li',
          { class: 'uc-item' },
          h('label', {}, box, h('span', { class: 'uc-text' }, it.text)),
          h('span', { class: 'uc-meta' }, `${it.mins} min`),
          badge(it.risk),
          h('span', { class: 'uc-why' }, URGENT_COPY.why[it.risk]),
        ),
      );
    });
    const head = h(
      'button',
      { class: 'uc-head', type: 'button', 'aria-expanded': String(card.open[key]), 'aria-controls': panel.id },
      icon('chevron-right'),
      h('span', { class: 'uc-label' }, label),
      h('span', { class: 'uc-count' }, `${items.length} · about ${total(items)} min`),
    );
    panel.hidden = !card.open[key];
    head.addEventListener('click', () => {
      card.open[key] = !card.open[key];
      head.setAttribute('aria-expanded', String(card.open[key]));
      panel.hidden = !card.open[key];
    });
    return h('section', { class: 'uc-section' }, head, panel);
  };

  const plain = (label: string, lines: string[]) => h('section', { class: 'uc-plain' }, h('h4', {}, label), h('ul', {}, ...lines.map((l) => h('li', {}, l))));

  return h(
    'article',
    { class: 'uc', 'aria-label': card.title },
    h('header', { class: 'uc-top' }, h('h3', {}, card.title), h('p', { class: 'uc-basis' }, card.basis), h('p', { class: 'uc-summary' }, card.summary)),
    plain(URGENT_COPY.impacted, card.impacted),
    section('must', URGENT_COPY.must, card.must),
    section('defer', URGENT_COPY.defer, card.defer),
    planSection(),
    plain(URGENT_COPY.assumptions, card.assumptions),
    plain(URGENT_COPY.notCovered, card.notCovered),
    h(
      'footer',
      { class: 'uc-foot' },
      h('button', { class: 'btn primary', type: 'button', onclick: () => act.tests() }, URGENT_COPY.tests),
      h('button', { class: 'uc-save', type: 'button', title: URGENT_COPY.save, 'aria-label': URGENT_COPY.save, onclick: () => act.save() }, icon('save-doc')),
    ),
  );
}

export interface QState {
  step: number;
  chosen: number | null;
  typed: string;
}

/** One clarifying question: answer rows (not radio buttons), Back / Skip / Next or Proceed. */
export function buildQuestion(st: QState, act: { next(v: string | undefined): void; back(): void }, q: Question = QUESTIONS[st.step], total = QUESTIONS.length): HTMLElement {
  const last = st.step === total - 1;
  const root = h('div', { class: 'qc', role: 'group', 'aria-label': q.text });
  const isOther = (i: number | null) => i !== null && q.chips[i] === 'Other';
  const value = (): string | undefined => (q.area ? st.typed.trim() || undefined : st.chosen === null ? undefined : isOther(st.chosen) ? st.typed.trim() || undefined : q.chips[st.chosen]);
  const render = () => {
    clear(root);
    const rows = h(
      'div',
      { class: 'qc-rows' },
      ...q.chips.map((c, i) => {
        const on = st.chosen === i;
        if (on && isOther(i)) {
          // Other turns into a text field
          const input = h('input', { class: 'qc-row qc-other', type: 'text', placeholder: 'Type your answer', 'aria-label': 'Other: type your answer', value: st.typed });
          input.addEventListener('input', () => {
            st.typed = input.value;
            next.setAttribute('aria-disabled', String(!value()));
          });
          input.addEventListener('keydown', (e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              if (value()) act.next(value());
            }
            if (e.key === 'Escape' && !st.typed) {
              e.stopPropagation();
              st.chosen = null;
              render();
            }
          });
          setTimeout(() => input.focus({ preventScroll: true }));
          return input;
        }
        return h(
          'button',
          {
            class: 'qc-row' + (on ? ' on' : ''),
            type: 'button',
            'aria-pressed': String(on),
            onclick: () => {
              st.chosen = on ? null : i;
              st.typed = '';
              render();
              if (!isOther(i)) root.querySelectorAll<HTMLElement>('.qc-row')[i]?.focus({ preventScroll: true });
            },
          },
          h('span', { class: 'qc-text' }, c),
          q.hints?.[i] ? h('span', { class: 'qc-hint' }, q.hints[i]) : null,
        );
      }),
    );
    const area = q.area ? h('textarea', { class: 'qc-area', rows: q.area.single ? '1' : '3', placeholder: q.area.placeholder, 'aria-label': q.text, value: st.typed }) : null;
    if (area) {
      area.value = st.typed;
      area.addEventListener('input', () => {
        st.typed = area.value;
        next.setAttribute('aria-disabled', String(!value()));
      });
      area.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && (q.area?.single || e.ctrlKey || e.metaKey)) {
          e.preventDefault();
          if (value()) act.next(value());
        }
        if (e.key === 'Escape' && !st.typed) e.stopPropagation();
      });
      if (q.area?.single) area.classList.add('single');
      setTimeout(() => area.focus({ preventScroll: true }));
    }
    const next = h(
      'button',
      {
        class: 'btn primary',
        type: 'button',
        onclick: () => {
          if (value()) act.next(value());
        },
      },
      last ? 'Proceed' : 'Next',
    );
    next.setAttribute('aria-disabled', String(!value()));
    root.append(
      h('div', { class: 'qc-head' }, h('div', { class: 'qc-q', tabindex: '-1' }, q.text), h('div', { class: 'qc-step', 'aria-live': 'polite' }, `Question ${st.step + 1} of ${total}`)),
      area ?? rows,
      ...(area && q.area?.help ? [h('div', { class: 'qc-help' }, q.area.help)] : []),
      h(
        'div',
        { class: 'qc-actions' },
        st.step > 0 ? h('button', { class: 'lnk', type: 'button', onclick: () => act.back() }, 'Back') : null,
        h('span', { class: 'sp' }),
        h('button', { class: 'lnk', type: 'button', onclick: () => act.next(undefined) }, URGENT_COPY.skip),
        next,
      ),
    );
  };
  root.addEventListener('keydown', (e) => {
    const n = Number(e.key);
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement || q.area || !(n >= 1 && n <= q.chips.length) || e.ctrlKey || e.altKey || e.metaKey) return;
    st.chosen = n - 1;
    st.typed = '';
    render();
    root.querySelectorAll<HTMLElement>('.qc-row')[n - 1]?.focus({ preventScroll: true });
  });
  render();
  return root;
}
