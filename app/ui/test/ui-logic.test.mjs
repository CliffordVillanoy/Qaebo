// UI logic tests (SPEC-001 step 9). Run after build: npm test (in app/ui). Imports the built ES modules in dist/.
import { test } from 'node:test';
import assert from 'node:assert/strict';

const focus = await import('../dist/focus.js');
const bug = await import('../dist/bug.js');
const artifacts = await import('../dist/artifacts.js');
const notes = await import('../dist/notes.js');
const { copy } = await import('../dist/copy.js');

test('fmtTime formats minutes in 12 and 24 hour clocks', () => {
  assert.equal(focus.fmtTime(905, '24'), '15:05');
  assert.equal(focus.fmtTime(905, '12'), '3:05');
});

test('parseTime reads 12 hour input with AM/PM and 24 hour input', () => {
  assert.equal(focus.parseTime('3:45', '12', true), 945);
  assert.equal(focus.parseTime('15:45', '24', false), 945);
});

test('parseTime rejects text that is not a time', () => {
  assert.equal(focus.parseTime('soon', '24', false), null);
});

test('bugQuestions skips the layer question for API and Database platforms', () => {
  const api = bug.bugQuestions({ platform: 'API' }).map((q) => q.key ?? q.id);
  const web = bug.bugQuestions({ platform: 'Web' }).map((q) => q.key ?? q.id);
  assert.equal(api.includes('layer'), false);
  assert.equal(web.includes('layer'), true);
});

test('bugSummary counts steps and marks expected and actual results', () => {
  const summary = bug.bugSummary({ platform: 'Web', layer: 'Frontend', steps: '1. Open page\n2. Click save\n\n', exp: 'Saved', act: '' });
  assert.ok(summary.includes('2 steps'));
  assert.ok(summary.includes('Expected'));
  assert.equal(summary.includes('Actual'), false);
});

test('makeTicket builds a title of about 80 characters or less from the topic word', () => {
  const ticket = bug.makeTicket({ platform: 'Web', layer: 'Frontend', env: 'Staging', act: 'The save button does nothing when the form is empty and the user clicks it twice in a row quickly' }, 'Bug in checkout total');
  assert.ok(ticket.title.startsWith('Checkout - '));
  assert.ok(ticket.title.length <= 80, `title too long: ${ticket.title.length}`);
  assert.ok(ticket.title.endsWith('- in Staging'));
});

test('makeTicket numbers steps written without numbers', () => {
  const ticket = bug.makeTicket({ platform: 'API', steps: 'Send request\nRead reply' });
  assert.equal(ticket.steps, '1. Send request\n2. Read reply');
});

test('makeTicket uses the skipped basis when a field is missing', () => {
  const complete = bug.makeTicket({ platform: 'API', env: 'Dev', build: '1', sev: 'High', pri: 'P1', steps: '1. x', exp: 'a', act: 'b' });
  const partial = bug.makeTicket({ platform: 'API' });
  assert.notEqual(complete.basis, partial.basis);
});

test('ticketText lists fields in Jira order with a placeholder for missing values', () => {
  const text = bug.ticketText(bug.makeTicket({ platform: 'API', act: 'Fails' }));
  const order = ['Summary:', 'Platform:', 'Environment:', 'Build/version:', 'Severity:', 'Priority:', 'Steps to reproduce:', 'Expected result:', 'Actual result:'];
  let at = -1;
  for (const label of order) {
    const next = text.indexOf(label);
    assert.ok(next > at, `${label} out of order or missing`);
    at = next;
  }
  assert.ok(text.endsWith('Fails'));
});

test('guessCategory maps prompts to the save categories', () => {
  assert.equal(artifacts.guessCategory('Chat', 'draft an email to the team'), 'Email drafts');
  assert.equal(artifacts.guessCategory('Chat', 'write a playwright script for login'), 'Test scripts');
  assert.equal(artifacts.guessCategory('Chat', 'review this playwright script'), 'Code reviews');
  assert.equal(artifacts.guessCategory('Plan', 'anything'), 'Test plans');
  assert.equal(artifacts.guessCategory('Chat', 'something else'), 'Test cases');
});

test('titleFrom capitalises and caps long prompts at 60 characters', () => {
  assert.equal(artifacts.titleFrom('write login tests'), 'Login tests');
  const long = artifacts.titleFrom('x'.repeat(100));
  assert.equal(long.length, 60);
  assert.ok(long.endsWith('…'));
});

test('notePath slugs the title into a markdown file name', () => {
  const path = notes.notePath({ id: 9, title: 'Retest plan for login!', body: '', at: 0 });
  assert.ok(path.endsWith('retest-plan-for-login.md'));
  assert.ok(path.startsWith('D:\\Project Agent\\Qaebo\\data\\notes\\'), 'notes must stay under the project folder');
});

test('ticket area skips request verbs, so the title names the subject', () => {
  const ticket = bug.makeTicket({ platform: 'Web', env: 'Staging', act: 'x' }, 'write a bug ticket for checkout total');
  assert.ok(ticket.title.startsWith('Checkout - '));
});

test('user-facing copy never says "brain" and names the model "AI model"', () => {
  const values = [];
  const walk = (node) => {
    if (typeof node === 'string') values.push(node);
    else if (node && typeof node === 'object') Object.values(node).forEach(walk);
  };
  walk(copy);
  const offenders = values.filter((v) => /brain/i.test(v));
  assert.deepEqual(offenders, []);
  assert.ok(values.includes('AI model'));
});

test('data folder is inside the project folder and no screen shows the old D:\\Qaebo path', async () => {
  const { DATA_DIR } = await import('../dist/paths.js');
  assert.ok(DATA_DIR.startsWith('D:\\Project Agent\\Qaebo\\'));
  const { readFileSync, readdirSync } = await import('node:fs');
  const files = readdirSync(new URL('../dist/', import.meta.url)).filter((f) => f.endsWith('.js'));
  const hits = files.filter((f) => readFileSync(new URL(`../dist/${f}`, import.meta.url), 'utf8').includes('D:\\\\Qaebo'));
  assert.deepEqual(hits, []);
});
