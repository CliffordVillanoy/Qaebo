// Bug ticket flow (Artifacts › Bug tickets): up to 7 short questions, then a Jira-ready ticket card. All content is canned.
import { h, icon } from './dom.js';
import type { Question } from './urgent.js';

export type BugKey = 'platform' | 'layer' | 'env' | 'build' | 'sev' | 'pri' | 'steps' | 'exp' | 'act';
export type BugAnswers = Partial<Record<BugKey, string>>;
export interface BugQuestion extends Question {
  key: BugKey;
}

/** Typing "bug ticket", "bug report", "defect" or "write up this bug" starts the flow in any mode. */
export const BUG_RE = /bug ticket|bug report|defect|write up (this|the|a) bug/i;

export const BUG_COPY = {
  intro: 'Got it. I will ask a few quick questions so the ticket is ready for Jira. You can skip any of them.',
  progress: 'Writing the ticket…',
  copy: 'Copy ticket',
  save: 'Save',
  saved: 'Saved to Artifacts › Bug tickets',
  notGiven: 'Not provided',
  attach: 'Attach before filing',
  attachItems: ['Screenshot or screen recording', 'Console, network or server log'],
  fields: { platform: 'Platform', env: 'Environment', build: 'Build/version', sev: 'Severity', pri: 'Priority', steps: 'Steps to reproduce', exp: 'Expected result', act: 'Actual result' },
  basis: 'Based on your answers.',
  basisSkipped: 'Some answers were skipped.',
};

const SEV = ['Critical', 'High', 'Medium', 'Low'];
const PRI = ['Highest', 'High', 'Medium', 'Low'];

const DEFS: Record<BugKey, BugQuestion> = {
  platform: { key: 'platform', text: 'Which platform?', chips: ['Web', 'Mobile', 'API', 'Database'] },
  layer: { key: 'layer', text: 'Frontend or backend?', chips: ['Frontend', 'Backend'] },
  env: { key: 'env', text: 'Which environment?', chips: ['Dev', 'Test', 'UAT or Staging', 'Production'] },
  build: { key: 'build', text: 'Which build or version?', chips: [], area: { placeholder: 'e.g. 2.4.1 build 318', single: true } },
  sev: { key: 'sev', text: 'How severe is it?', chips: SEV, hints: ['System down or data loss', 'Main feature broken', 'Feature works with a workaround', 'Minor or cosmetic'] },
  pri: { key: 'pri', text: 'What priority?', chips: PRI, hints: ['Fix now', 'Fix this sprint', 'Plan it', 'When time allows'] },
  steps: { key: 'steps', text: 'What are the test steps?', chips: [], area: { placeholder: 'One step per line', help: 'One step per line. Ctrl+Enter for Next.' } },
  exp: { key: 'exp', text: 'What did you expect?', chips: [], area: { placeholder: 'What should have happened' } },
  act: { key: 'act', text: 'What actually happened?', chips: [], area: { placeholder: 'What happened instead' } },
};

/** The question list for the answers so far: frontend or backend is only asked for Web and Mobile. */
export function bugQuestions(a: BugAnswers): BugQuestion[] {
  const keys: BugKey[] = ['platform'];
  if (a.platform !== 'API' && a.platform !== 'Database') keys.push('layer');
  keys.push('env', 'build', 'sev', 'pri', 'steps', 'exp', 'act');
  return keys.map((k) => DEFS[k]);
}

/** One line shown in the thread after the last question. Undefined entries read "Skipped". */
export function bugSummary(a: BugAnswers): (string | undefined)[] {
  const steps = a.steps ? a.steps.split('\n').filter((l) => l.trim()).length : 0;
  const out: (string | undefined)[] = [a.platform];
  if (a.platform !== 'API' && a.platform !== 'Database') out.push(a.layer);
  out.push(a.env, a.build, a.sev, a.pri, steps ? `${steps} step${steps > 1 ? 's' : ''}` : undefined, a.exp ? 'Expected' : undefined, a.act ? 'Actual' : undefined);
  return out;
}

export interface Ticket {
  title: string;
  platform: string; // e.g. "Web · Frontend"
  env?: string;
  build?: string;
  sev?: string;
  pri?: string;
  steps?: string;
  exp?: string;
  act?: string;
  basis: string;
  saved?: boolean;
}

function numbered(text: string): string {
  const lines = text
    .split('\n')
    .map((l) => l.trim())
    .filter(Boolean);
  return lines.some((l) => /^\d+[.)]/.test(l)) ? lines.join('\n') : lines.map((l, i) => `${i + 1}. ${l}`).join('\n');
}

// Words that are not the subject: prepositions, articles and request verbs ("write a bug for ...").
const STOP = new Set([
  'in',
  'on',
  'the',
  'a',
  'an',
  'for',
  'of',
  'at',
  'to',
  'with',
  'about',
  'this',
  'that',
  'write',
  'draft',
  'log',
  'file',
  'raise',
  'create',
  'make',
  'report',
  'ticket',
  'bug',
  'up',
  'please',
]);

/** "Area - what went wrong - condition", about 80 characters. The area is the first topic word of what the user typed. */
function summaryLine(a: BugAnswers, topic: string, platform: string): string {
  const first = (t?: string) =>
    (t ?? '')
      .split(/(?<=[.!?])\s|\n/)[0]
      .trim()
      .replace(/[.!?]$/, '');
  const wrong = first(a.act).replace(/^(the|a|an)\s+/i, '');
  if (!wrong) return first(a.exp) || `Bug in ${a.platform ?? 'the product'}`; // too little info
  const word = topic
    .replace(BUG_RE, ' ')
    .replace(/^[\s:,-]+/, '')
    .split(/[\s:,]+/)
    .find((w) => w && !STOP.has(w.toLowerCase()));
  const area = word ? word[0].toUpperCase() + word.slice(1) : platform;
  const cond = a.env ? ` - in ${a.env}` : '';
  const max = 80 - area.length - cond.length - 6;
  return `${area} - ${wrong.length > max ? wrong.slice(0, Math.max(20, max - 1)) + '…' : wrong}${cond}`;
}

export function makeTicket(a: BugAnswers, topic = ''): Ticket {
  const platform = [a.platform, a.layer].filter(Boolean).join(' · ') || BUG_COPY.notGiven;
  const skipped = (['platform', 'env', 'build', 'sev', 'pri', 'steps', 'exp', 'act'] as BugKey[]).some((k) => !a[k]);
  return {
    title: summaryLine(a, topic, platform),
    platform,
    env: a.env,
    build: a.build,
    sev: a.sev,
    pri: a.pri,
    steps: a.steps ? numbered(a.steps) : undefined,
    exp: a.exp,
    act: a.act,
    basis: skipped ? BUG_COPY.basisSkipped : BUG_COPY.basis,
  };
}

/** Plain text in Jira field order, for Copy ticket. */
export function ticketText(t: Ticket): string {
  const n = BUG_COPY.notGiven;
  return [
    `Summary: ${t.title}`,
    `Platform: ${t.platform}`,
    `Environment: ${t.env ?? n}`,
    `Build/version: ${t.build ?? n}`,
    `Severity: ${t.sev ?? n}`,
    `Priority: ${t.pri ?? n}`,
    '',
    'Steps to reproduce:',
    t.steps ?? n,
    '',
    'Expected result:',
    t.exp ?? n,
    '',
    'Actual result:',
    t.act ?? n,
  ].join('\n');
}

const SEV_RISK: Record<string, [string, string]> = { Critical: ['high', '▲'], High: ['high', '▲'], Medium: ['medium', '◆'], Low: ['low', '●'] };

export function buildTicket(t: Ticket, act: { copy(): void; save(): void }): HTMLElement {
  const miss = () => h('span', { class: 'gap' }, BUG_COPY.notGiven);
  const sev = t.sev ? h('span', { class: `risk ${SEV_RISK[t.sev]?.[0] ?? 'medium'}` }, h('span', { 'aria-hidden': 'true' }, SEV_RISK[t.sev]?.[1] ?? '◆'), ' ', t.sev) : miss();
  const pri = t.pri ? h('span', { class: 'pri' }, t.pri) : miss();
  const title = h('input', { class: 'tk-title-in', type: 'text', 'aria-label': 'Summary', value: t.title });
  title.addEventListener('input', () => {
    t.title = title.value;
  });
  const sec = (label: string, body: Node) => h('section', { class: 'tk-sec' }, h('h4', {}, label), body);
  const text = (v: string | undefined, pre = false) => (v ? h(pre ? 'pre' : 'p', {}, v) : h('p', {}, miss()));
  const F = BUG_COPY.fields;
  return h(
    'article',
    { class: 'tk', 'aria-label': 'Bug ticket' },
    h('header', { class: 'tk-head' }, title),
    h(
      'dl',
      { class: 'tk-grid' },
      h('dt', {}, F.platform),
      h('dd', {}, t.platform),
      h('dt', {}, F.env),
      h('dd', {}, t.env ?? miss()),
      h('dt', {}, F.build),
      h('dd', {}, t.build ?? miss()),
      h('dt', {}, F.sev),
      h('dd', {}, sev),
      h('dt', {}, F.pri),
      h('dd', {}, pri),
    ),
    h('p', { class: 'tk-basis' }, t.basis),
    sec(F.steps, text(t.steps, true)),
    sec(F.exp, text(t.exp)),
    sec(F.act, text(t.act)),
    sec(
      BUG_COPY.attach,
      h('ul', { class: 'ev' }, ...BUG_COPY.attachItems.map((l) => h('li', {}, h('label', {}, h('input', { type: 'checkbox', class: 'uc-check' }), h('span', { class: 'uc-text' }, l))))),
    ),
    h(
      'footer',
      { class: 'uc-foot' },
      h('button', { class: 'btn primary', type: 'button', onclick: () => act.copy() }, BUG_COPY.copy),
      h('button', { class: 'uc-save', type: 'button', title: BUG_COPY.save, 'aria-label': BUG_COPY.save, onclick: () => act.save() }, icon('save-doc')),
    ),
  );
}
