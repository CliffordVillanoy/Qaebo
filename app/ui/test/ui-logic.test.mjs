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
  const ticket = bug.makeTicket(
    { platform: 'Web', layer: 'Frontend', env: 'Staging', act: 'The save button does nothing when the form is empty and the user clicks it twice in a row quickly' },
    'Bug in checkout total',
  );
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

test('model api maps failures to the existing error cards', async () => {
  const { errorCardFor } = await import('../dist/modelapi.js');
  assert.equal(errorCardFor('damaged'), 'damaged');
  assert.equal(errorCardFor('self_test_failed'), 'damaged');
  assert.equal(errorCardFor('server'), 'server');
  assert.equal(errorCardFor('disk_full'), 'save');
  assert.equal(errorCardFor('not_enough_space'), 'save');
  assert.equal(errorCardFor('anything else'), 'save');
});

test('model api progress and speed helpers', async () => {
  const { fraction, megabytesPerSecond } = await import('../dist/modelapi.js');
  assert.equal(fraction({ received: 50, total: 200 }), 0.25);
  assert.equal(fraction({ received: 300, total: 200 }), 1);
  assert.equal(fraction({ received: 5, total: 0 }), 0);
  assert.equal(megabytesPerSecond(0, 50_000_000, 500), 100);
  assert.equal(megabytesPerSecond(10, 10, 500), 0);
});

test('model api turns a rejected command into an error code and works without the desktop app', async () => {
  const { makeApi } = await import('../dist/modelapi.js');
  const calls = [];
  const ok = makeApi(async (command, args) => {
    calls.push([command, args]);
    return null;
  });
  assert.deepEqual(await ok.startDownload('balanced'), { ok: true, value: null });
  assert.deepEqual(calls, [['model_download_start', { id: 'balanced' }]]);
  const failing = makeApi(async () => {
    throw 'not_pinned';
  });
  assert.deepEqual(await failing.startDownload('quick'), { ok: false, error: 'not_pinned' });
  const none = makeApi(undefined);
  assert.equal(none.available(), false);
  assert.deepEqual(await none.status(), { ok: false, error: 'unavailable' });
});

test('every error card the model wiring can show exists with the Copy deck wording', async () => {
  const { ERRORS } = await import('../dist/nudges.js');
  const byId = Object.fromEntries(ERRORS.map((e) => [e.id, e]));
  assert.equal(byId.damaged.title, 'The file looks damaged');
  assert.deepEqual(byId.damaged.buttons, ['Download again']);
  assert.equal(byId.server.title, 'Can not reach the download server');
  assert.deepEqual(byId.server.buttons, ['Use a file I already have', 'Try again']);
  assert.equal(byId.save.title, 'Could not save');
});

test('machine fit decides the badge and the warning, with the prototype values until it loads', async () => {
  const { fit, isRecommended, isHeavy } = await import('../dist/modelapi.js');
  assert.equal(isRecommended('balanced', true), true);
  assert.equal(isHeavy('best', true), true);
  fit.loaded = true;
  fit.recommended = 'quick';
  fit.meets = { quick: true, balanced: false, best: false };
  assert.equal(isRecommended('balanced', true), false);
  assert.equal(isRecommended('quick', false), true);
  assert.equal(isHeavy('balanced', false), true);
  assert.equal(isHeavy('quick', false), false);
});

test('file, repair and import calls use the matching commands', async () => {
  const { makeApi } = await import('../dist/modelapi.js');
  const calls = [];
  const api = makeApi(async (command, args) => {
    calls.push([command, args]);
    return null;
  });
  await api.pickFile();
  await api.importFile('D:\\x.gguf');
  await api.acceptUnknown('abc');
  await api.check();
  await api.recordRepair();
  await api.repairDownload('balanced');
  assert.deepEqual(
    calls.map((c) => c[0]),
    ['model_pick_file', 'model_import', 'model_accept_unknown', 'model_check', 'model_record_repair', 'model_repair_download'],
  );
  assert.deepEqual(calls[5][1], { id: 'balanced', confirmed: true });
});

test('folderInfo uses the frozen deck wording for the three blocking errors and the cloud warning', async () => {
  const { folderInfo } = await import('../dist/modelapi.js');
  const base = { path: 'D:\\X', cloud: null, free_bytes: 5 * 2 ** 30 };
  assert.equal(folderInfo({ ...base, issue: 'system_folder' }).err, 'Qaebo can not use this folder. Windows folders are not allowed.');
  assert.equal(folderInfo({ ...base, issue: 'read_only' }).err, 'Qaebo can not save here. This folder is read-only.');
  assert.equal(folderInfo({ ...base, issue: 'bad_name' }).err, 'Qaebo can not use this name. Choose another folder name.');
  assert.equal(folderInfo({ ...base, issue: null, cloud: 'Dropbox' }).warn, 'Dropbox may upload files in this folder.');
  assert.deepEqual(folderInfo({ ...base, issue: null }), { path: 'D:\\X', freeGb: 5, warn: '', err: '' });
});

test('the folder api passes the chosen path to the core and reports a missing app as unavailable', async () => {
  const { makeApi } = await import('../dist/modelapi.js');
  const calls = [];
  const api = makeApi(async (command, args) => {
    calls.push([command, args]);
    return 'ok';
  });
  await api.checkFolder('D:\\A');
  await api.useFolder('D:\\A');
  await api.defaultFolder();
  await api.pickFolder();
  assert.deepEqual(
    calls.map((c) => c[0]),
    ['folder_check', 'folder_use', 'folder_default', 'folder_pick'],
  );
  assert.deepEqual(calls[1][1], { path: 'D:\\A' });
  assert.deepEqual(await makeApi(undefined).checkFolder('D:\\A'), { ok: false, error: 'unavailable' });
});

test('history labels follow the save time', async () => {
  const { whenLabel } = await import('../dist/when.js');
  const now = Date.UTC(2026, 11, 19, 12) / 1000;
  const ago = (d) => now - d * 86400;
  assert.equal(whenLabel(ago(0), 'x', now), 'Today');
  assert.equal(whenLabel(ago(1), 'x', now), 'Yesterday');
  assert.equal(whenLabel(ago(3), 'x', now), '3 days ago');
  assert.equal(whenLabel(ago(8), 'x', now), 'Last week');
  assert.equal(whenLabel(0, 'Just now', now), 'Just now');
});

test('write-through sync saves new and changed records, deletes removed ones, and reports failures once', async () => {
  const { makeSync, onStorageError } = await import('../dist/storageapi.js');
  const calls = [];
  const sync = makeSync({
    save: async (r) => {
      calls.push(['save', r.id]);
      return r.id === 9 ? { ok: false, error: 'disk_full' } : { ok: true, value: null };
    },
    remove: async (id) => {
      calls.push(['remove', id]);
      return { ok: true, value: null };
    },
  });
  const errors = [];
  onStorageError((code) => errors.push(code));
  const list = [
    { id: 1, t: 'a' },
    { id: 2, t: 'b' },
  ];
  sync.baseline(list);
  await sync.flush(list);
  assert.deepEqual(calls, [], 'loaded records are not written back');
  list[0].t = 'changed';
  list.push({ id: 3, t: 'new' });
  list.splice(1, 1);
  await sync.flush(list);
  assert.deepEqual(calls, [
    ['save', 1],
    ['save', 3],
    ['remove', 2],
  ]);
  calls.length = 0;
  await sync.flush(list);
  assert.deepEqual(calls, [], 'an unchanged list writes nothing');
  list.push({ id: 9, t: 'x' });
  await sync.flush(list);
  await sync.flush(list);
  assert.deepEqual(errors, ['disk_full'], 'one error card, not one per retry');
});

test('without the desktop app the storage api reports unavailable and the screens keep their samples', async () => {
  const { makeStorageApi, storage } = await import('../dist/storageapi.js');
  assert.equal(storage.available, false);
  assert.deepEqual(await makeStorageApi(undefined).taskList(), { ok: false, error: 'unavailable' });
  const calls = [];
  const api = makeStorageApi(async (c, a) => {
    calls.push([c, a]);
    return null;
  });
  await api.artifactDelete(4);
  await api.storageRepair?.();
  await api.repair();
  await api.settingSet('theme', 'dark');
  assert.deepEqual(calls, [
    ['artifact_delete', { id: 4, confirmed: true }],
    ['storage_repair', { confirmed: true }],
    ['setting_set', { key: 'theme', value: 'dark' }],
  ]);
});

test('chat api sends the mode and turns, polls by id, and reports a missing app as unavailable', async () => {
  const { makeChatApi } = await import('../dist/chatapi.js');
  const calls = [];
  const api = makeChatApi(async (command, args) => {
    calls.push([command, args]);
    return 7;
  });
  await api.send('plan', [{ role: 'user', text: 'hi' }], 'concise');
  await api.poll(7);
  await api.stop(7);
  await api.health();
  await api.restart();
  assert.deepEqual(
    calls.map((c) => c[0]),
    ['chat_send', 'chat_poll', 'chat_stop', 'chat_health', 'chat_restart'],
  );
  assert.deepEqual(calls[0][1], { request: { mode: 'plan', style: 'concise', turns: [{ role: 'user', text: 'hi' }] } });
  assert.deepEqual(calls[1][1], { id: 7 });
  const none = makeChatApi(undefined);
  assert.equal(none.available, false);
  assert.deepEqual(await none.send('test', [], 'default'), { ok: false, error: 'unavailable' });
});

test('the model sees user text and real answers only, with a stopped answer as the last turn for Resume', async () => {
  const { turnsFrom } = await import('../dist/chatapi.js');
  const turns = turnsFrom([
    { role: 'user', text: 'one' },
    { role: 'qaebo', text: 'answer one' },
    { role: 'divider', text: 'Switched to Plan mode' },
    { role: 'user', text: 'two' },
    { role: 'qaebo', text: 'Saved as a note.', bare: true },
    { role: 'qaebo', text: 'card', card: {} },
    { role: 'qaebo', text: '' },
    { role: 'qaebo', text: 'partial ans' },
  ]);
  assert.deepEqual(
    turns.map((t) => `${t.role}:${t.text}`),
    ['user:one', 'assistant:answer one', 'user:two', 'assistant:partial ans'],
  );
});
