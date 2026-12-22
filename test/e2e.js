'use strict';

// End-to-end check of the app's server, from the outside: it starts the program cargo built and talks
// to it over HTTP, as the page does. Run with: npm test (which builds it first).
// Everything it talks to is a stand-in started here (Plaid, the Plaid command-line tool, and four kinds
// of AI provider), every key is made up, and it works in throwaway folders: nothing touches real data.

const { spawn } = require('node:child_process');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const ROOT = path.join(__dirname, '..');
const NAME = 'Brooklet';
// E2E_BASE moves every port, so two runs can go side by side.
const BASE = Number(process.env.E2E_BASE) || 4391;
const FAKE = BASE, APP = BASE + 1, APP2 = BASE + 2, APP3 = BASE + 3, LLM = BASE + 4;
const WINDOWS = process.platform === 'win32';
// The server under test: the debug build, unless BROOKLET_BIN names another (a release build, say).
const BIN = path.resolve(process.env.BROOKLET_BIN || path.join(process.env.CARGO_TARGET_DIR || path.join(ROOT, 'target'), 'debug', WINDOWS ? 'brooklet.exe' : 'brooklet'));
if (!fs.existsSync(BIN)) {
  console.error('There is no server at ' + BIN + '. Build it first: cargo build -p brooklet');
  process.exit(1);
}
const VERSION = fs.readFileSync(path.join(ROOT, 'Cargo.toml'), 'utf8').match(/^version\s*=\s*"([^"]+)"/m)[1];
const SERVER = 'the server';
const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'app-e2e-'));
const dataDir2 = fs.mkdtempSync(path.join(os.tmpdir(), 'app-e2e-ai-'));
const dataDir3 = fs.mkdtempSync(path.join(os.tmpdir(), 'app-e2e-ask-'));
const kids = [];
const flagFile = name => path.join(__dirname, name);
const FLAGS = ['.fake-ai-signed-out', '.fake-ai-filing-broken', '.fake-cli-extra', '.fake-plaid-cancel', '.fake-plaid-no-return'];

function start(file, env, ready) {
  return new Promise((resolve, reject) => {
    const own = file === SERVER;
    const child = spawn(own ? BIN : process.execPath, own ? [] : [file], { cwd: ROOT, env: Object.assign({}, process.env, env), stdio: ['ignore', 'pipe', 'pipe'] });
    kids.push(child);
    let out = '';
    const onData = d => { out += d; if (out.indexOf(ready) >= 0) resolve(child); };
    child.stdout.on('data', onData); child.stderr.on('data', onData);
    child.on('exit', code => reject(new Error(file + ' exited early (' + code + '): ' + out)));
    setTimeout(() => reject(new Error(file + ' did not start: ' + out)), 8000);
  });
}

// What the app would otherwise pick up from this computer's environment or a .env file: all set here.
const CLEAN = { PLAID_BASE_URL: 'http://127.0.0.1:' + FAKE, PLAID_CLIENT_ID: '', PLAID_SECRET: '', PLAID_ENV: '', PLAID_COUNTRY_CODES: '', PLAID_REDIRECT_URI: '', PLAID_CLI: 'off', AI_CLI: 'off', AI_CLI_FLAGS: '', ANTHROPIC_API_KEY: '', ANTHROPIC_AUTH_TOKEN: '', ANTHROPIC_BASE_URL: 'http://127.0.0.1:' + (LLM + 2) };

const client = port => {
  const base = 'http://127.0.0.1:' + port;
  const send = (p, body, headers) => fetch(base + p, {
    method: 'POST',
    headers: Object.assign({ 'Content-Type': 'application/json', 'X-Requested-With': 'local-app' }, headers || {}),
    body: JSON.stringify(body || {})
  }).then(async r => ({ status: r.status, body: await r.json() }));
  return { base: base, get: p => fetch(base + p).then(async r => ({ status: r.status, body: await r.json() })), post: send, data: () => fetch(base + '/api/data').then(r => r.json()) };
};
const seen = () => fetch('http://127.0.0.1:' + FAKE + '/_seen').then(r => r.json());
const llmSeen = port => fetch('http://127.0.0.1:' + port + '/_seen').then(r => r.json());
const byId = (data, id) => data.transactions.find(t => t.id === id);
const mode600 = file => { if (!WINDOWS) assert.equal(fs.statSync(file).mode & 0o777, 0o600, file); };

let passed = 0;
async function step(name, fn) { await fn(); passed++; console.log('ok   ' + name); }

async function main() {
  FLAGS.forEach(f => fs.rmSync(flagFile(f), { force: true }));
  await start('test/fake-plaid.js', { FAKE_PORT: String(FAKE) }, 'fake plaid ready');
  await start('test/fake-llm.js', { FAKE_LLM_PORT: String(LLM) }, 'fake llm ready');
  await start(SERVER, Object.assign({}, CLEAN, { PORT: String(APP), DATA_DIR: dataDir }), NAME + ' is running');
  const a = client(APP);

  // ---------- a fresh copy ----------

  await step('starts empty, with nothing set up and nothing loaded from anywhere else', async () => {
    const page = await fetch(a.base + '/');
    assert.equal(page.status, 200);
    const csp = page.headers.get('content-security-policy');
    assert.match(csp, /script-src 'self';/);
    assert.match(csp, /connect-src 'self';/);
    for (const file of ['/app.js', '/chat.js', '/budgets.js', '/settings.js', '/accounts.js', '/setup.js', '/linked.html', '/linked.js', '/theme.js', '/styles.css', '/icon.svg']) assert.equal((await fetch(a.base + file)).status, 200, file);
    const d = await a.data();
    assert.deepEqual([d.mode, d.sample, d.transactions, d.items, d.currency, d.app.name], ['empty', false, [], [], 'USD', NAME]);
    assert.deepEqual([d.plaid.configured, d.ai.provider, d.ai.available], [false, 'off', false]);
    assert.deepEqual([d.plaid.toolLinks, d.settings.welcomed, d.settings.aiAsked, d.settings.budgetsAsked], [0, false, false, false], 'a new person: nothing found, not welcomed yet, and not asked about AI or budgets');
    assert.ok(d.categories.length > 40 && d.categories.every(c => c.code && c.label && c.emoji && d.groups[c.group]));
  });

  await step('refuses requests that do not come from its own page', async () => {
    const noHeader = await fetch(a.base + '/api/sync', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: '{}' });
    assert.equal(noHeader.status, 403);
    assert.equal((await a.post('/api/sync', {}, { Origin: 'https://evil.example' })).status, 403);
    // fetch() will not send a made-up Host header, so use a raw request to play a rebinding attacker.
    const wrongHost = await new Promise((resolve, reject) => {
      require('node:http').get({ host: '127.0.0.1', port: APP, path: '/api/data', headers: { Host: 'evil.example' } }, res => { res.resume(); resolve(res.statusCode); }).on('error', reject);
    });
    assert.equal(wrongHost, 403);
    for (const p of ['/../Cargo.toml', '/.env', '/data/settings.json', '/package.json']) assert.equal((await fetch(a.base + p)).status, 404, p);
  });

  // ---------- sample data, files and typing ----------

  await step('sample data comes and goes like any other account', async () => {
    assert.deepEqual((await a.post('/api/sample', {})).body, { on: true });
    let d = await a.data();
    assert.deepEqual([d.mode, d.sample, d.items.map(i => [i.source, i.institution])], ['live', true, [['sample', 'Sample data']]]);
    assert.ok(d.transactions.length > 80);
    d.transactions.forEach(t => assert.ok(t.label !== 'Uncategorized' && d.groups[t.group], JSON.stringify(t)));
    assert.ok(d.spending.cats.length > 8 && d.spending.income.avg > 3000);
    const count = d.transactions.length;
    await a.post('/api/sample', { on: true });
    assert.equal((await a.data()).transactions.length, count, 'adding it twice does not double it');
    await a.post('/api/categorize', { ids: [d.transactions[0].id], code: 'TRANSFER' });
    assert.deepEqual((await a.post('/api/sample', { on: false })).body, { on: false });
    d = await a.data();
    assert.deepEqual([d.mode, d.sample, d.transactions.length], ['empty', false, 0]);
    assert.deepEqual(JSON.parse(fs.readFileSync(path.join(dataDir, 'choices.json'), 'utf8')), {}, 'a choice made on a sample row goes with it');
  });

  const CSV1 = 'Date,Description,Amount\n2026-12-01,Mystery Shop 12,-20.00\n2026-12-02,"Greenleaf Market, Main St",-35.10\n2026-12-03,Salary ACME,1500\nnot a date,Broken row,5\n';
  await step('imports a bank\'s CSV file after showing what it read, and skips rows it already has', async () => {
    const preview = await a.post('/api/import/csv', { text: CSV1, account: 'My Bank' });
    assert.equal(preview.status, 200, JSON.stringify(preview.body));
    assert.deepEqual([preview.body.read, preview.body.fresh, preview.body.duplicates, preview.body.skipped, preview.body.imported], [3, 3, 0, 1, undefined]);
    assert.deepEqual(preview.body.options.columns, { date: 0, description: 1, amount: 2, debit: -1, credit: -1, category: -1 });
    assert.deepEqual(preview.body.preview[1], { date: '2026-12-02', name: 'Greenleaf Market, Main St', amount: -35.1 });
    assert.equal((await a.data()).mode, 'empty', 'a preview saves nothing');
    const done = await a.post('/api/import/csv', { text: CSV1, account: 'My Bank', commit: true });
    assert.equal(done.body.imported, 3);
    const d = await a.data();
    assert.deepEqual([d.mode, d.transactions.length, d.items.map(i => [i.institution, i.source, i.accounts])], ['live', 3, [['My Bank', 'csv', 1]]]);
    const pay = d.transactions.find(t => /Salary/.test(t.name));
    assert.deepEqual([pay.amount, pay.kind, pay.account], [1500, 'income', 'My Bank']);
    const again = await a.post('/api/import/csv', { text: CSV1 + '2026-12-04,New Cafe,-4.50\n', account: 'My Bank', commit: true });
    assert.deepEqual([again.body.imported, again.body.duplicates], [1, 3]);
    assert.equal((await a.data()).transactions.length, 4);
    // A file imported under the name you have since given the account adds to it; it does not start a second one.
    assert.deepEqual((await a.post('/api/item/rename', { item: 'csv-my-bank', name: 'Chequing' })).body, { name: 'Chequing' });
    const renamed = await a.post('/api/import/csv', { text: CSV1, account: 'chequing', commit: true });
    assert.deepEqual([renamed.body.imported, renamed.body.duplicates, renamed.body.account], [0, 3, 'Chequing']);
    assert.deepEqual([(await a.data()).items.map(i => i.id), (await a.data()).transactions.length], [['csv-my-bank'], 4]);
    await a.post('/api/item/rename', { item: 'csv-my-bank', name: '' });
    assert.deepEqual((await a.post('/api/sync', {})).body, { added: 0, modified: 0, removed: 0, errors: [] }, 'a file has nothing to sync');
  });

  await step('reads other layouts: semicolons, day-first dates, decimal commas, separate in and out columns', async () => {
    const text = 'Buchungstag;Verwendungszweck;Soll;Haben\n03.12.2026;Bäckerei Krume;4,80;\n31.12.2026;Gehalt;;2.150,00\n';
    const r = await a.post('/api/import/csv', { text: text, account: 'Euro Bank' });
    assert.deepEqual(r.body.preview, [{ date: '2026-12-03', name: 'Bäckerei Krume', amount: -4.8 }, { date: '2026-12-31', name: 'Gehalt', amount: 2150 }]);
    // Spending written as positive numbers, and month-first dates, set by hand.
    const flipped = await a.post('/api/import/csv', { text: 'When,What,How much\n12/05/2026,Coffee,3.50\n', account: 'Card', options: { flip: true, dayFirst: false } });
    assert.deepEqual(flipped.body.preview, [{ date: '2026-12-05', name: 'Coffee', amount: -3.5 }]);
    assert.equal((await a.post('/api/import/csv', { text: '   ' })).status, 400);
    assert.equal((await a.post('/api/import/csv', { text: 'just some words\nand more words\n', commit: true })).status, 400);
    assert.equal((await a.data()).transactions.length, 4);
  });

  await step('takes a transaction typed in by hand', async () => {
    const r = await a.post('/api/tx/add', { date: '2026-12-05', name: 'Farmers market (cash)', amount: -12.5, category: 'FOOD_AND_DRINK_GROCERIES' });
    assert.equal(r.status, 200, JSON.stringify(r.body));
    const d = await a.data(), t = byId(d, r.body.id);
    assert.deepEqual([t.date, t.amount, t.label, t.account, t.manual, t.chosen], ['2026-12-05', -12.5, 'Groceries', 'Cash', true, true]);
    assert.equal(d.items.filter(i => i.source === 'manual').length, 1);
    await a.post('/api/tx/add', { date: '2026-12-06', name: 'Birthday money', amount: 50 });
    assert.equal((await a.data()).items.filter(i => i.source === 'manual').length, 1);
    for (const bad of [{ date: '2026-02-30', name: 'x', amount: 1 }, { date: '2026-12-05', name: '', amount: 1 }, { date: '2026-12-05', name: 'x', amount: 0 }, { date: '2026-12-05', name: 'x', amount: 'lots' }, { date: '2026-12-05', name: 'x', amount: 1, category: 'NOPE' }]) {
      assert.equal((await a.post('/api/tx/add', bad)).status, 400, JSON.stringify(bad));
    }
  });

  // ---------- your own categories and settings ----------

  await step('lets you rename, add and remove categories, and tidies up after a removal', async () => {
    const added = await a.post('/api/categories', { add: { label: 'Hobbies', emoji: '🎨', group: 'travel' } });
    assert.match(added.body.code, /^X_[A-F0-9]{10}$/);
    const code = added.body.code;
    assert.equal((await a.post('/api/categories', { add: { label: 'hobbies', emoji: '🎨', group: 'travel' } })).status, 409);
    assert.equal((await a.post('/api/categories', { add: { label: '', group: 'travel' } })).status, 400);
    assert.equal((await a.post('/api/categories', { add: { label: 'Nowhere', group: 'nope' } })).status, 400);
    const cafe = (await a.data()).transactions.find(t => t.name === 'New Cafe');
    await a.post('/api/categorize', { ids: [cafe.id], code: code });
    await a.post('/api/budgets', { caps: { [code]: 60 } });
    let d = await a.data();
    assert.deepEqual([byId(d, cafe.id).label, byId(d, cafe.id).group, d.budgets[code]], ['Hobbies', 'travel', 60]);
    assert.deepEqual(d.categories.filter(c => c.added).map(c => [c.label, c.emoji, c.group, c.kind]), [['Hobbies', '🎨', 'travel', 'expense']]);

    await a.post('/api/categories', { edit: { code: code, label: 'Crafts', group: 'shopping' } });
    await a.post('/api/categories', { edit: { code: 'FOOD_AND_DRINK_RESTAURANT', label: 'Eating out', emoji: '🍜' } });
    d = await a.data();
    assert.deepEqual([byId(d, cafe.id).label, byId(d, cafe.id).group], ['Crafts', 'shopping']);
    const eat = d.categories.find(c => c.code === 'FOOD_AND_DRINK_RESTAURANT');
    assert.deepEqual([eat.label, eat.emoji, eat.edited], ['Eating out', '🍜', true]);
    assert.equal((await a.post('/api/categories', { edit: { code: 'TRANSFER', label: 'Moves' } })).status, 404, 'the built-in Transfers and Uncategorized stay as they are');
    await a.post('/api/categories', { reset: 'FOOD_AND_DRINK_RESTAURANT' });
    assert.equal((await a.data()).categories.find(c => c.code === 'FOOD_AND_DRINK_RESTAURANT').label, 'Restaurants & Bars');

    assert.equal((await a.post('/api/categories', { remove: 'FOOD_AND_DRINK_GROCERIES' })).status, 404, 'only your own can be removed');
    await a.post('/api/categories', { remove: code });
    d = await a.data();
    assert.deepEqual([d.categories.some(c => c.added), d.budgets, byId(d, cafe.id).chosen], [false, {}, false]);
    mode600(path.join(dataDir, 'categories.json'));
  });

  await step('shows amounts in the currency you choose', async () => {
    const r = await a.post('/api/settings', { currency: 'EUR' });
    assert.equal(r.body.general.currency, 'EUR');
    assert.equal((await a.data()).currency, 'EUR');
    assert.equal((await a.post('/api/settings', { currency: 'XXX' })).status, 400);
    await a.post('/api/settings', { currency: 'USD' });
  });

  // ---------- Plaid, with keys typed into Settings ----------

  await step('keeps the Plaid keys you type in Settings, and never hands them back', async () => {
    assert.equal((await a.post('/api/link/start', {})).body.code, 'NOT_CONFIGURED');
    assert.equal((await a.post('/api/settings', { plaid: { clientId: 'abc', secret: 'x' } })).status, 400);
    assert.equal((await a.post('/api/settings', { plaid: { countries: ['ZZ'] } })).status, 400);
    assert.equal((await a.post('/api/settings', { plaid: { env: 'staging' } })).status, 400);
    const r = await a.post('/api/settings', { plaid: { clientId: 'test-client-id', secret: 'test-secret', env: 'sandbox', countries: ['ca', 'US', 'CA'] } });
    assert.equal(r.status, 200, JSON.stringify(r.body));
    assert.deepEqual([r.body.plaid.configured, r.body.plaid.source, r.body.plaid.env, r.body.plaid.countries], [true, 'settings', 'sandbox', ['CA', 'US']]);
    const out = JSON.stringify([r.body, (await a.get('/api/settings')).body, await a.data()]);
    assert.doesNotMatch(out, /test-client-id|test-secret/);
    assert.match(fs.readFileSync(path.join(dataDir, 'secrets.json'), 'utf8'), /test-secret/);
    assert.doesNotMatch(fs.readFileSync(path.join(dataDir, 'settings.json'), 'utf8'), /test-secret|test-client-id/);
    mode600(path.join(dataDir, 'secrets.json'));
    if (!WINDOWS) assert.equal(fs.statSync(dataDir).mode & 0o077, 0);
  });

  await step('says whether Plaid accepts the saved keys, before any bank is connected', async () => {
    assert.deepEqual((await a.post('/api/plaid/check', {})).body, { ok: true, env: 'sandbox' });
    const asked = (await seen()).pop();
    assert.deepEqual([asked.path, asked.body.count, asked.body.country_codes], ['/institutions/get', 1, ['CA', 'US']]);
    await a.post('/api/settings', { plaid: { clientId: 'wrong-client-id', secret: 'wrong-secret' } });
    const bad = await a.post('/api/plaid/check', {});
    assert.deepEqual([bad.status, bad.body.code], [400, 'INVALID_API_KEYS']);
    assert.match(bad.body.error, /did not accept these keys.*Sandbox one\.$/);
    await a.post('/api/settings', { plaid: { clientId: 'test-client-id', secret: 'test-secret' } });
    assert.equal((await a.post('/api/plaid/check', {})).body.ok, true);
  });

  await step('opening links and saving files through the system is for the desktop app only', async () => {
    for (const p of ['/api/desktop/open', '/api/desktop/save']) {
      const r = await a.post(p, { url: 'https://example.com/', name: 'x.csv', text: 'a,b' });
      assert.deepEqual([r.status, r.body.code], [404, 'NOT_DESKTOP'], p);
    }
    assert.equal((await a.data()).app.desktop, false);
  });

  await step('connects a bank on Plaid\'s own page, then picks up the result by itself', async () => {
    const begun = await a.post('/api/link/start', {});
    assert.equal(begun.status, 200, JSON.stringify(begun.body));
    assert.equal(begun.body.url, 'https://secure.plaid.test/hl/link-test-token');
    const made = (await seen()).pop();
    assert.equal(made.path, '/link/token/create');
    assert.deepEqual([made.body.products, made.body.country_codes, made.body.transactions.days_requested, made.body.client_name, made.body.redirect_uri],
      [['transactions'], ['CA', 'US'], 730, NAME, undefined]);
    // Plaid is told where to send the person when they are done: a page this app serves on this computer.
    assert.deepEqual(made.body.hosted_link, { completion_redirect_uri: a.base + '/linked.html?id=' + begun.body.id });
    const landed = await fetch(made.body.hosted_link.completion_redirect_uri);
    assert.deepEqual([landed.status, landed.headers.get('content-type')], [200, 'text/html; charset=utf-8']);
    assert.match(await landed.text(), /linked\.js/);
    assert.match(made.body.user.client_user_id, /^local-/);
    assert.deepEqual((await a.post('/api/link/check', { id: begun.body.id })).body, { done: false }, 'still on Plaid\'s page');
    assert.deepEqual((await a.post('/api/link/check', { id: begun.body.id })).body, { done: false, finished: true }, 'done there: said at once, before anything is fetched');
    assert.equal((await a.data()).items.filter(i => i.source === 'plaid').length, 0);
    const done = await a.post('/api/link/check', { id: begun.body.id });
    assert.deepEqual(done.body, { done: true, added: 5, modified: 0, removed: 0, banks: ['First Test Bank'] });
    assert.equal((await a.post('/api/link/check', { id: begun.body.id })).body.code, 'LINK_EXPIRED', 'an attempt is used once');
    const d = await a.data();
    assert.equal(d.transactions.filter(t => /^t\d$/.test(t.id)).length, 5);
    assert.deepEqual(d.items.filter(i => i.source === 'plaid').map(i => [i.institution, i.accounts, Boolean(i.lastSync), i.error]), [['First Test Bank', 1, true, null]]);
    const pay = byId(d, 't1'), rent = byId(d, 't2'), groc = byId(d, 't3'), card = byId(d, 't4'), coffee = byId(d, 't5');
    assert.deepEqual([pay.amount, pay.kind, pay.group, pay.label], [2840, 'income', 'income', 'Paychecks']);
    assert.deepEqual([rent.amount, rent.kind, rent.group, rent.label], [-2150, 'expense', 'housing', 'Rent']);
    assert.deepEqual([groc.name, groc.date, groc.amount, groc.group, groc.label], ['Loblaws', '2026-12-02', -80.5, 'food', 'Groceries']);
    assert.match(groc.logo, /^https:\/\//);
    assert.equal(card.kind, 'transfer');
    assert.equal(coffee.pending, true);
    assert.equal(pay.account, 'Chequing (…0418)');
    // Each bank says which accounts it holds and how much it brought, and each transaction says where it is from.
    const bank = d.items.find(i => i.source === 'plaid');
    assert.deepEqual([bank.accountList.map(x => [x.name, x.mask]), bank.transactions, typeof bank.addedAt], [[['Chequing', '0418']], 5, 'string']);
    assert.deepEqual([pay.item, pay.accountId], [bank.id, bank.accountList[0].id]);
  });

  await step('keeps the bank\'s access token on disk only, readable by this user only', async () => {
    const file = path.join(dataDir, 'items.json');
    assert.match(fs.readFileSync(file, 'utf8'), /access-test-token/);
    mode600(file);
    assert.doesNotMatch(JSON.stringify([await a.data(), (await a.get('/api/settings')).body]), /access-test-token|test-secret/);
  });

  await step('applies new, changed and removed transactions on the next sync', async () => {
    // Changed while it was still pending. The bank gives it a new id when it settles.
    assert.equal((await a.post('/api/edit', { id: 't5', name: 'Coffee with Sam', category: 'ENTERTAINMENT_SPORTING_EVENTS_AMUSEMENT_PARKS_AND_MUSEUMS' })).status, 200);
    const r = await a.post('/api/sync', {});
    assert.deepEqual([r.body.added, r.body.modified, r.body.removed, r.body.errors.length], [1, 1, 1, 0]);
    const d = await a.data();
    assert.equal(byId(d, 't5'), undefined);
    assert.deepEqual([byId(d, 't6').pending, byId(d, 't6').name, byId(d, 't6').cat, byId(d, 't6').bank], [false, 'Coffee with Sam', 'ENTERTAINMENT_SPORTING_EVENTS_AMUSEMENT_PARKS_AND_MUSEUMS', { name: 'STARBUCKS' }], 'what was changed about it moved along');
    await a.post('/api/edit', { id: 't6', name: 'STARBUCKS', category: '' });
    assert.deepEqual([byId(await a.data(), 't6').bank, byId(await a.data(), 't6').label], [undefined, 'Coffee Shops']);
    assert.equal(byId(d, 't3').amount, -82.5);
    const again = await a.post('/api/sync', {});
    assert.deepEqual([again.body.added, again.body.modified, again.body.removed], [0, 0, 0]);
    const calls = (await seen()).filter(c => c.path === '/transactions/sync');
    assert.equal(calls[calls.length - 1].body.cursor, 'c3');
  });

  await step('repairs a connection on the same page, and takes a cancelled attempt for what it is', async () => {
    const begun = await a.post('/api/link/start', { item: 'item-test-1' });
    assert.equal(begun.body.url, 'https://secure.plaid.test/hl/link-update-token');
    const made = (await seen()).pop();
    assert.deepEqual([made.body.access_token, made.body.products, made.body.hosted_link], ['access-test-token', undefined, { completion_redirect_uri: a.base + '/linked.html?id=' + begun.body.id }]);
    assert.deepEqual(made.body.update, { account_selection_enabled: true }, 'the same page lets you change which accounts are shared');
    assert.deepEqual((await a.post('/api/link/check', { id: begun.body.id })).body, { done: false });
    assert.deepEqual((await a.post('/api/link/check', { id: begun.body.id })).body, { done: false, finished: true });
    const done = (await a.post('/api/link/check', { id: begun.body.id })).body;
    assert.deepEqual([done.done, done.repaired, done.added], [true, true, 0]);
    assert.equal((await a.post('/api/link/start', { item: 'nope' })).status, 404);
    assert.equal((await a.post('/api/link/check', { id: 'nope' })).status, 404);

    fs.writeFileSync(flagFile('.fake-plaid-cancel'), '');
    try {
      const count = (await a.data()).transactions.length;
      const second = await a.post('/api/link/start', {});
      await a.post('/api/link/check', { id: second.body.id });
      assert.deepEqual((await a.post('/api/link/check', { id: second.body.id })).body, { done: false, finished: true });
      assert.deepEqual((await a.post('/api/link/check', { id: second.body.id })).body, { done: true, cancelled: true });
      assert.equal((await a.data()).transactions.length, count);
    } finally { fs.rmSync(flagFile('.fake-plaid-cancel'), { force: true }); }

    // Should Plaid not take the return address, the bank can still be connected without one.
    fs.writeFileSync(flagFile('.fake-plaid-no-return'), '');
    try {
      const third = await a.post('/api/link/start', {});
      assert.deepEqual([third.status, third.body.url], [200, 'https://secure.plaid.test/hl/link-test-token']);
      assert.deepEqual((await seen()).slice(-2).map(c => [c.path, Boolean(c.body.hosted_link.completion_redirect_uri)]), [['/link/token/create', true], ['/link/token/create', false]]);
    } finally { fs.rmSync(flagFile('.fake-plaid-no-return'), { force: true }); }
  });

  await step('one bank can be refreshed by itself, and given a name of your own', async () => {
    const one = await a.post('/api/sync', { item: 'item-test-1' });
    assert.deepEqual([one.status, one.body.errors], [200, []]);
    assert.equal((await seen()).filter(c => c.path === '/transactions/sync').pop().body.access_token, 'access-test-token');
    assert.equal((await a.post('/api/sync', { item: 'nope' })).status, 404);
    assert.deepEqual((await a.post('/api/item/rename', { item: 'item-test-1', name: '  Everyday <b>  bank ' })).body, { name: 'Everyday b bank' });
    let bank = (await a.data()).items.find(i => i.id === 'item-test-1');
    assert.deepEqual([bank.institution, bank.bank], ['Everyday b bank', 'First Test Bank']);
    assert.deepEqual((await a.post('/api/item/rename', { item: 'item-test-1', name: '' })).body, { name: 'First Test Bank' });
    bank = (await a.data()).items.find(i => i.id === 'item-test-1');
    assert.deepEqual([bank.institution, bank.bank], ['First Test Bank', 'First Test Bank']);
    assert.equal((await a.post('/api/item/rename', { item: 'nope', name: 'x' })).status, 404);
    // The bank sent "CARD  PAYMENT" with two spaces. A rule typed the way it reads still finds it.
    assert.equal((await a.post('/api/rules', { preview: { text: 'card payment' } })).body.count, 1);
  });

  // ---------- your data ----------

  await step('a backup holds everything but the keys, and a restore puts it all back', async () => {
    await a.post('/api/budgets', { caps: { FOOD_AND_DRINK_GROCERIES: 400 } });
    const before = await a.data();
    const saved = (await a.post('/api/backup', {})).body;
    const files = Object.keys(saved.files).sort();
    assert.deepEqual([saved.version, files], [VERSION, ['budgets.json', 'categories.json', 'choices.json', 'edits.json', 'items.json', 'settings.json', 'transactions.json']]);
    assert.doesNotMatch(JSON.stringify(saved), /test-secret|test-client-id/);
    assert.equal((await a.post('/api/erase', {})).status, 400, 'erasing asks for the word');
    assert.equal((await a.data()).transactions.length, before.transactions.length);
    assert.deepEqual((await a.post('/api/erase', { confirm: 'erase' })).body, { erased: true });
    assert.ok((await seen()).some(c => c.path === '/item/remove'), 'the bank connection is ended at Plaid too');
    const empty = await a.data();
    assert.deepEqual([empty.mode, empty.transactions.length, empty.budgets, empty.plaid.configured], ['empty', 0, {}, false]);
    assert.deepEqual(fs.readdirSync(dataDir).filter(f => /\.json$/.test(f)), []);

    for (const bad of [{}, { backup: 'nope' }, { backup: { files: {} } }, { backup: { files: { 'transactions.json': {}, 'items.json': 'x' } } }]) assert.equal((await a.post('/api/restore', bad)).status, 400);
    const r = await a.post('/api/restore', { backup: Object.assign({}, saved, { files: Object.assign({ 'secrets.json': { stray: 1 }, '../evil.json': {} }, saved.files) }) });
    assert.deepEqual(r.body, { restored: files.length, transactions: Object.keys(saved.files['transactions.json']).length });
    assert.deepEqual(fs.readdirSync(dataDir).filter(f => /\.json$/.test(f)).sort(), files, 'only the app\'s own files are written');
    const after = await a.data();
    assert.deepEqual([after.transactions, after.budgets], [before.transactions, before.budgets]);
    assert.equal(after.plaid.configured, false, 'keys are typed in again after a restore');
  });

  await step('disconnects a bank at Plaid and removes its data', async () => {
    await a.post('/api/settings', { plaid: { clientId: 'test-client-id', secret: 'test-secret', env: 'sandbox', countries: ['CA'] } });
    const calls = (await seen()).length;
    const r = await a.post('/api/disconnect', { item: 'item-test-1' });
    assert.deepEqual(r.body, { warning: null, kept: false });
    assert.deepEqual((await seen()).slice(calls).map(c => c.path), ['/item/remove']);
    const d = await a.data();
    assert.ok(d.transactions.length > 0 && d.transactions.every(t => !/^t\d$/.test(t.id)), 'the other accounts stay');
    assert.equal((await a.post('/api/disconnect', { item: 'nope' })).status, 404);
    await a.post('/api/settings', { plaid: { forget: true } });
    assert.equal((await a.data()).plaid.configured, false);
  });

  // ---------- a second copy: a bank link the Plaid command-line tool holds, and the AI providers ----------

  await start(SERVER, Object.assign({}, CLEAN, {
    PORT: String(APP2), DATA_DIR: dataDir2, PLAID_CLI: flagFile('fake-cli.js'), AI_CLI: flagFile('fake-ai.js'),
    PLAID_CLIENT_ID: 'test-client-id', PLAID_SECRET: 'test-secret', PLAID_ENV: 'sandbox', PLAID_COUNTRY_CODES: 'CA'
  }), NAME + ' is running');
  const b = client(APP2);
  const get2 = p => b.get(p).then(r => r.body), post2 = b.post;

  await step('a bank link the Plaid command-line tool holds is offered, and taken up only when asked for', async () => {
    const offered = await b.data();
    assert.deepEqual([offered.mode, offered.items.length, offered.plaid.toolLinks], ['empty', 0, 1], 'found and counted, nothing added');
    assert.deepEqual((await post2('/api/sync', {})).body, { added: 0, modified: 0, removed: 0, errors: [] }, 'a refresh does not take it up either');
    assert.deepEqual([(await b.data()).mode, fs.existsSync(path.join(dataDir2, 'items.json'))], ['empty', false]);
    assert.deepEqual((await post2('/api/import-cli', {})).body, { imported: 1 });
  });

  await step('reuses a bank link the Plaid command-line tool already holds, reading through the tool', async () => {
    const before = await b.data();
    assert.deepEqual([before.mode, before.plaid.toolLinks], ['live', 0]);
    assert.deepEqual([before.plaid.configured, (await get2('/api/settings')).plaid.source], [true, 'env'], 'keys in the environment work too');
    assert.deepEqual(before.items.map(i => [i.id, i.institution, i.source, i.lastSync]), [['item-cli-1', 'Maple Test Bank', 'cli', null]]);
    const calls = (await seen()).length;
    const r = await post2('/api/sync', {});
    assert.deepEqual([r.body.added, r.body.removed, r.body.errors.length], [6, 0, 0], JSON.stringify(r.body));
    assert.equal((await seen()).length, calls, 'no direct Plaid calls for a link the tool holds');
    const d = await b.data();
    assert.equal(d.transactions.length, 6);
    assert.deepEqual(d.items.map(i => [i.accounts, Boolean(i.lastSync)]), [[2, true]]);
    const groc = byId(d, 'c1'), pay = byId(d, 'c2'), move = byId(d, 'c3'), odd = byId(d, 'c4'), coffee = byId(d, 'c5');
    assert.deepEqual([groc.name, groc.amount, groc.group, groc.label, groc.account], ['Super C 1234', -61.2, 'food', 'Groceries', 'Credit card (…7911)']);
    assert.deepEqual([pay.amount, pay.kind, pay.label], [2500, 'income', 'Paychecks']);
    assert.equal(move.kind, 'transfer');
    assert.deepEqual([odd.kind, odd.label], ['expense', 'Uncategorized']);
    assert.equal(coffee.label, 'Coffee Shops');
    assert.deepEqual((await post2('/api/sync', {})).body, { added: 0, modified: 0, removed: 0, errors: [] });
    fs.readdirSync(dataDir2).filter(f => /\.json$/.test(f)).forEach(f => assert.doesNotMatch(fs.readFileSync(path.join(dataDir2, f), 'utf8'), /access-|test-secret|\*{6}/, f));
    assert.equal((await post2('/api/link/start', { item: 'item-cli-1' })).status, 409);
  });

  await step('remembers a category you pick for a merchant, and can go back to automatic', async () => {
    const r = await post2('/api/categorize', { id: 'c4', code: 'FOOD_AND_DRINK_GROCERIES' });
    assert.deepEqual(r.body, { merchant: 'Corner Shop 77', count: 1 });
    let odd = byId(await b.data(), 'c4');
    assert.deepEqual([odd.label, odd.group, odd.chosen], ['Groceries', 'food', true]);
    assert.equal((await post2('/api/categorize', { id: 'c3', code: 'RENT_AND_UTILITIES_RENT' })).status, 200);
    assert.deepEqual([byId(await b.data(), 'c3').kind, byId(await b.data(), 'c3').label], ['expense', 'Rent']);
    assert.equal((await post2('/api/categorize', { id: 'c4', code: 'NOT_A_CATEGORY' })).status, 400);
    assert.equal((await post2('/api/categorize', { id: 'nope', code: 'TRANSFER' })).status, 404);
    await post2('/api/categorize', { id: 'c4', code: '' });
    await post2('/api/categorize', { id: 'c3', code: '' });
    odd = byId(await b.data(), 'c4');
    assert.deepEqual([odd.label, odd.chosen], ['Uncategorized', false]);
  });

  await step('sets a category for just the picked transactions, over the merchant\'s', async () => {
    await post2('/api/categorize', { id: 'c1', code: 'FOOD_AND_DRINK_RESTAURANT' });
    const r = await post2('/api/categorize', { ids: ['c1', 'c6', 'nope'], code: 'GENERAL_MERCHANDISE_GIFTS_AND_NOVELTIES' });
    assert.deepEqual(r.body, { count: 2 });
    let d = await b.data();
    assert.deepEqual([byId(d, 'c1').label, byId(d, 'c6').label, byId(d, 'c6').group], ['Gifts', 'Gifts', 'gifts']);
    assert.deepEqual((await post2('/api/categorize', { ids: ['c1', 'c6'], code: '' })).body, { count: 2 });
    d = await b.data();
    assert.deepEqual([byId(d, 'c1').label, byId(d, 'c6').label], ['Restaurants & Bars', 'Shopping']);
    await post2('/api/categorize', { id: 'c1', code: '' });
    assert.equal(byId(await b.data(), 'c1').label, 'Groceries');
    assert.equal((await post2('/api/categorize', { ids: [], code: 'TRANSFER' })).status, 400);
    assert.equal((await post2('/api/categorize', { ids: ['nope'], code: 'TRANSFER' })).status, 404);
  });

  await step('changes a transaction\'s date and deletes it here only, and both can be undone', async () => {
    let r = await post2('/api/set-date', { id: 'c5', date: '2026-11-30' });
    assert.deepEqual(r.body, { name: 'Tim Hortons', date: '2026-11-30', original: '2026-12-07' });
    let t = byId(await b.data(), 'c5');
    assert.deepEqual([t.date, t.bankDate], ['2026-11-30', '2026-12-07']);
    assert.equal((await post2('/api/set-date', { id: 'c5', date: '2026-02-30' })).status, 400);
    assert.equal((await post2('/api/set-date', { id: 'c5', date: 'yesterday' })).status, 400);
    assert.equal((await post2('/api/set-date', { id: 'nope', date: '2026-11-30' })).status, 404);
    await post2('/api/sync', {});
    assert.equal(byId(await b.data(), 'c5').date, '2026-11-30', 'a sync keeps the changed date');
    await post2('/api/set-date', { id: 'c5', date: null });
    t = byId(await b.data(), 'c5');
    assert.deepEqual([t.date, t.bankDate], ['2026-12-07', null]);

    r = await post2('/api/delete', { ids: ['c4', 'c5', 'nope'] });
    assert.deepEqual(r.body, { count: 2 });
    let d = await b.data();
    assert.deepEqual([d.transactions.length, d.deleted, byId(d, 'c4'), byId(d, 'c5')], [4, 2, undefined, undefined]);
    await post2('/api/sync', {});
    assert.equal((await b.data()).transactions.length, 4, 'a sync does not bring deleted transactions back');
    assert.deepEqual((await post2('/api/restore-deleted', { ids: ['c4'] })).body, { count: 1 });
    assert.deepEqual((await post2('/api/restore-deleted', {})).body, { count: 1 });
    d = await b.data();
    assert.deepEqual([d.transactions.length, d.deleted], [6, 0]);
    assert.equal((await post2('/api/delete', { ids: [] })).status, 400);
    assert.equal((await post2('/api/delete', { ids: ['nope'] })).status, 404);
    assert.equal((await post2('/api/restore-deleted', {})).status, 400);
  });

  // (How an average month is worked out is tested inside the server itself: crates/brooklet/src/budgets.rs.)

  await step('any part of a transaction can be changed, a sync keeps it, and it can all be put back', async () => {
    const before = byId(await b.data(), 'c5'), total = async () => (await b.data()).spending.cats.reduce((s, c) => s + (c.months['2026-12'] || 0), 0), was = await total();
    const r = await post2('/api/edit', { id: 'c5', name: '  Coffee <b>with</b>  Sam ', amount: -30, foreign: { amount: 20, currency: 'EUR' }, date: '2026-12-08', category: 'ENTERTAINMENT_SPORTING_EVENTS_AMUSEMENT_PARKS_AND_MUSEUMS' });
    assert.equal(r.status, 200, JSON.stringify(r.body));
    await post2('/api/sync', {});
    let t = byId(await b.data(), 'c5');
    assert.deepEqual([t.amount, t.date, t.cat, t.foreign, t.bank], [-30, '2026-12-08', 'ENTERTAINMENT_SPORTING_EVENTS_AMUSEMENT_PARKS_AND_MUSEUMS', { amount: 20, currency: 'EUR' }, { name: before.name, amount: before.amount, date: before.date }]);
    assert.match(t.name, /^Coffee .*Sam$/); assert.doesNotMatch(t.name, /[<>]/);
    assert.equal(Math.round((await total() - was) * 100), Math.round((-before.amount * -1 + 30) * 100), 'the totals follow the changed amount');
    // Money the other way moves it to the other side of the books.
    await post2('/api/edit', { id: 'c5', amount: 30, category: '' });
    t = byId(await b.data(), 'c5');
    assert.deepEqual([t.amount, t.foreign], [30, { amount: 20, currency: 'EUR' }], 'what is left out stays as it was');
    await post2('/api/edit', { id: 'c5', amount: 30, foreign: null });
    assert.equal(byId(await b.data(), 'c5').foreign, undefined);
    // A rule finds it by the bank's wording and by the new name.
    for (const text of ['tim hortons', 'sam']) assert.ok((await post2('/api/rules', { preview: { text: text, when: 'any' } })).body.examples.includes(t.name), text);
    // Every value of the bank's given back leaves no trace.
    await post2('/api/edit', { id: 'c5', name: before.name, amount: before.amount, date: before.date });
    assert.deepEqual(byId(await b.data(), 'c5'), before);
    // Nothing is saved when any part of it is wrong.
    for (const bad of [{ name: '  ' }, { amount: 0 }, { amount: 'lots' }, { amount: 1e12 }, { date: '2026-02-30' }, { category: 'NOPE' }, { amount: -5, foreign: { amount: 4, currency: 'XXX' } }, { amount: -5, foreign: { amount: 0, currency: 'EUR' } }, { foreign: { amount: 4, currency: 'EUR' } }, {}])
      assert.equal((await post2('/api/edit', Object.assign({ id: 'c5' }, 'name' in bad || !Object.keys(bad).length ? {} : { name: 'Half saved' }, bad))).status, 400, JSON.stringify(bad));
    assert.deepEqual(byId(await b.data(), 'c5'), before);
    assert.equal((await post2('/api/edit', { id: 'nope', name: 'x' })).status, 404);
  });

  await step('a name and a category can be for every transaction from a merchant', async () => {
    const d0 = await b.data(), one = byId(d0, 'c1'), kin = d0.transactions.filter(t => t.merchant === one.merchant).map(t => t.id);
    const r = await post2('/api/edit', { id: 'c1', name: 'The grocer', category: 'GENERAL_MERCHANDISE_GIFTS_AND_NOVELTIES', all: true });
    assert.deepEqual([r.status, r.body.name, r.body.count], [200, 'The grocer', kin.length]);
    let d = await b.data();
    assert.ok(kin.every(id => byId(d, id).name === 'The grocer' && byId(d, id).label === 'Gifts'));
    assert.deepEqual(d.transactions.filter(t => t.name === 'The grocer').map(t => t.id).sort(), kin.slice().sort(), 'and nothing else');
    // One of them can still go its own way, back to the bank's name included.
    await post2('/api/edit', { id: 'c1', name: one.name });
    assert.equal(byId(await b.data(), 'c1').name, one.name);
    assert.deepEqual(Object.values((await post2('/api/backup', {})).body.files['names.json']), ['The grocer'], 'names are part of a backup');
    await post2('/api/edit', { id: 'c1', name: one.name, category: '', all: true });
    d = await b.data();
    assert.deepEqual(kin.map(id => byId(d, id)), kin.map(id => byId(d0, id)));
  });

  await step('keeps a monthly budget per spending category, and nothing else', async () => {
    const d = await b.data();
    assert.deepEqual(d.budgets, {});
    assert.equal(d.spending.cats.find(c => c.code === 'FOOD_AND_DRINK_GROCERIES').months['2026-12'], 61.2);
    const r = await post2('/api/budgets', { caps: { FOOD_AND_DRINK_GROCERIES: 400, FOOD_AND_DRINK_COFFEE: '25.50', INCOME_WAGES: 100, TRANSFER: 50, NOPE: 5, TRAVEL_FLIGHTS: -3 } });
    assert.deepEqual(r.body, { budgets: { FOOD_AND_DRINK_GROCERIES: 400, FOOD_AND_DRINK_COFFEE: 25.5 }, changed: 2 });
    assert.deepEqual((await b.data()).budgets, { FOOD_AND_DRINK_GROCERIES: 400, FOOD_AND_DRINK_COFFEE: 25.5 });
    mode600(path.join(dataDir2, 'budgets.json'));
    assert.deepEqual((await post2('/api/budgets', { caps: { FOOD_AND_DRINK_COFFEE: null, FOOD_AND_DRINK_GROCERIES: 400 } })).body, { budgets: { FOOD_AND_DRINK_GROCERIES: 400 }, changed: 1 });
    assert.equal((await post2('/api/budgets', { caps: { NOPE: 5 } })).status, 400);
    assert.equal((await post2('/api/budgets', {})).status, 400);
    assert.deepEqual((await post2('/api/budgets', { caps: { TRAVEL_FLIGHTS: 300 }, replace: true })).body, { budgets: { TRAVEL_FLIGHTS: 300 }, changed: 1 });
  });

  // ---------- AI: the same questions through every kind of provider ----------

  const ask = (text, extra) => post2('/api/ai/chat', Object.assign({ messages: [{ role: 'user', text: text }] }, extra || {}));
  const HISTORY = [{ role: 'user', text: 'first question' }, { role: 'assistant', text: 'first answer' }, { role: 'user', text: 'second question' }];
  const VIEW = { from: '2026-12-01', to: '2026-12-31' };
  const facts = 'rows=6 secret=false view=true history=true';

  await step('the command-line tool: runs locked down, with the chosen model and effort', async () => {
    const st = await get2('/api/ai/status?fresh=1');
    assert.deepEqual([st.provider.id, st.available, st.ready], ['cli', true, true]);
    assert.deepEqual(st.models, [
      { id: 'test-model-a', label: 'Test Model A', first: 'high', efforts: [{ id: 'low', label: 'Low' }, { id: 'high', label: 'High' }] },
      { id: 'test-model-b', label: 'Test Model B', first: 'medium', efforts: [{ id: 'medium', label: 'Medium' }] },
      { id: 'test-solo', label: 'Solo (Plain)', first: null, efforts: [] }
    ]);
    assert.deepEqual(st.efforts.map(e => e.id), ['low', 'medium', 'high', 'xhigh']);
    const r = await post2('/api/ai/chat', { model: 'test-model-a', effort: 'low', view: VIEW, messages: HISTORY });
    assert.equal(r.status, 200, JSON.stringify(r.body));
    assert.equal(r.body.reply, 'ECHO model=test-model-a effort=low locked=true format=json cwd=ai-workdir ' + facts);
    assert.deepEqual([r.body.actions, r.body.sent, r.body.usage.input, r.body.usage.output], [[], 6, 1200, 80]);
    assert.match((await ask('hello')).body.reply, /model=- effort=- locked=true/);
    assert.match((await ask('hello', { model: 'test-model-a' })).body.reply, /model=test-model-a effort=high /, 'a model with efforts gets its first listed one by default');
    assert.match((await ask('hello', { model: 'test-solo', effort: 'high' })).body.reply, /model=test-solo effort=- /, 'a model with no efforts is sent none');
    assert.match((await ask('hello', { effort: 'xhigh' })).body.reply, /model=- effort=xhigh /, 'an effort alone goes to the default model');
    const wrong = await ask('hello', { model: 'test-model-b', effort: 'high' });
    assert.equal(wrong.status, 400);
    assert.match(wrong.body.error, /Test Model B has no "High" thinking effort\. Pick one of: Medium\./);
    assert.equal((await ask('x', { model: 'bad model; rm' })).status, 400);
    assert.equal((await ask('x', { effort: 'ludicrous' })).status, 400);
    assert.equal((await post2('/api/ai/chat', { messages: [] })).status, 400);
    const broke = await ask('please break');
    assert.deepEqual([broke.status, broke.body.code], [502, 'AI_ERROR']);
    assert.match(broke.body.error, /model overloaded/);
    assert.deepEqual(fs.readdirSync(path.join(dataDir2, 'ai-workdir')), []);
  });

  await step('a signed-out command-line tool is reported plainly and never waited on', async () => {
    fs.writeFileSync(flagFile('.fake-ai-signed-out'), '');
    try {
      const st = await get2('/api/ai/status?fresh=1');
      assert.deepEqual([st.available, st.ready, st.code], [true, false, 'AI_SIGN_IN']);
      assert.match(st.note, /not signed in/);
      const r = await ask('hello');
      assert.deepEqual([r.status, r.body.code], [401, 'AI_SIGN_IN']);
      const began = Date.now();
      const hung = await ask('hang');
      assert.deepEqual([hung.status, hung.body.code], [401, 'AI_SIGN_IN']);
      assert.ok(Date.now() - began < 5000, 'a tool that waits on a login link is ended, not waited for');
      assert.ok(!/accounts\.example/.test(JSON.stringify(hung.body)), 'the login link is not passed on');
    } finally { fs.rmSync(flagFile('.fake-ai-signed-out'), { force: true }); }
    assert.equal((await get2('/api/ai/status?fresh=1')).ready, true);
  });

  await step('rules of your own file by what the description says, under your own choices and over everything else', async () => {
    const GROCERIES = 'FOOD_AND_DRINK_GROCERIES', SHOPPING = 'GENERAL_MERCHANDISE_OTHER_GENERAL_MERCHANDISE';
    assert.deepEqual((await post2('/api/rules', { preview: { text: 'corner shop' } })).body, { count: 1, examples: ['Corner Shop 77'] });
    assert.deepEqual((await post2('/api/rules', { preview: { text: 'corner shop', when: 'in' } })).body, { count: 0, examples: [] });
    assert.deepEqual((await post2('/api/rules', { preview: { text: 'c' } })).body, { count: 0, examples: [] });
    const made = await post2('/api/rules', { add: { text: '  Corner   SHOP ', category: GROCERIES, when: 'out' } });
    assert.deepEqual([made.status, made.body.replaced, typeof made.body.id], [200, false, 'string']);
    let d = await b.data();
    assert.deepEqual([byId(d, 'c4').label, byId(d, 'c4').by, byId(d, 'c4').chosen], ['Groceries', 'rule', false]);
    assert.deepEqual(d.rules.map(r => [r.text, r.when, r.code, r.label, r.count]), [['Corner SHOP', 'out', GROCERIES, 'Groceries', 1]]);
    // A shorter rule that also matches loses to the longer one; one for money in does not apply to money out.
    await post2('/api/rules', { add: { text: 'shop', category: SHOPPING } });
    await post2('/api/rules', { add: { text: 'corner shop 77', category: SHOPPING, when: 'in' } });
    d = await b.data();
    assert.deepEqual([byId(d, 'c4').label, d.rules.map(r => r.count)], ['Groceries', [1, 0, 0]]);
    // The same words again replace the rule instead of adding a second one.
    const again = await post2('/api/rules', { add: { text: 'CORNER shop', category: SHOPPING, when: 'out' } });
    assert.deepEqual([again.body.replaced, again.body.id], [true, made.body.id]);
    d = await b.data();
    assert.deepEqual([byId(d, 'c4').label, d.rules.length], ['Shopping', 3]);
    // A category you pick for the merchant still wins, and the rule is back when you undo that.
    await post2('/api/categorize', { id: 'c4', code: 'FOOD_AND_DRINK_COFFEE' });
    assert.deepEqual([byId(await b.data(), 'c4').label, byId(await b.data(), 'c4').by], ['Coffee Shops', 'you']);
    await post2('/api/categorize', { id: 'c4', code: '' });
    assert.equal(byId(await b.data(), 'c4').by, 'rule');
    assert.deepEqual([(await post2('/api/rules', { add: { text: 'x', category: GROCERIES } })).status, (await post2('/api/rules', { add: { text: 'xyz', category: 'NOT_A_CATEGORY' } })).status, (await post2('/api/rules', { remove: 'nope' })).status, (await post2('/api/rules', {})).status], [400, 400, 404, 400]);
    assert.equal((await post2('/api/backup', {})).body.files['rules.json'].length, 3);
    mode600(path.join(dataDir2, 'rules.json'));
    for (const r of d.rules) assert.deepEqual((await post2('/api/rules', { remove: r.id })).body, { removed: true });
    d = await b.data();
    assert.deepEqual([byId(d, 'c4').label, byId(d, 'c4').by, d.rules], ['Uncategorized', 'auto', []]);
    // Two rules with the same words: the one for money out wins over the one for both, though it came second.
    await post2('/api/rules', { add: { text: 'corner shop', category: SHOPPING } });
    await post2('/api/rules', { add: { text: 'corner shop', category: GROCERIES, when: 'out' } });
    d = await b.data();
    assert.deepEqual([byId(d, 'c4').label, d.rules.map(r => [r.when, r.count])], ['Groceries', [['any', 0], ['out', 1]]]);
    for (const r of d.rules) await post2('/api/rules', { remove: r.id });
    assert.deepEqual((await b.data()).rules, []);
  });

  const openaiUrl = 'http://127.0.0.1:' + LLM + '/v1';
  await step('an OpenAI-compatible server: lists its chat models and answers with the one chosen', async () => {
    let s = await post2('/api/settings', { ai: { provider: 'custom', baseUrl: openaiUrl + '/', key: 'wrong-key' } });
    assert.deepEqual([s.body.ai.provider, s.body.ai.hasKey.custom, s.body.ai.urls.custom], ['custom', true, openaiUrl]);
    let st = await get2('/api/ai/status?fresh=1');
    assert.deepEqual([st.provider.id, st.ready, st.code], ['custom', false, 'AI_KEY']);
    assert.equal((await ask('hello', { model: 'big-model' })).body.code, 'AI_KEY');

    s = await post2('/api/settings', { ai: { provider: 'custom', key: 'test-ai-key', model: 'big-model' } });
    assert.doesNotMatch(JSON.stringify([s.body, await b.data(), await get2('/api/settings')]), /test-ai-key/);
    st = await get2('/api/ai/status?fresh=1');
    assert.deepEqual([st.ready, st.models.map(m => m.id), st.model, st.suggested.small], [true, ['big-model', 'small-mini', 'plain-model'], 'big-model', 'small-mini']);
    const r = await post2('/api/ai/chat', { view: VIEW, messages: HISTORY });
    assert.equal(r.status, 200, JSON.stringify(r.body));
    assert.equal(r.body.reply, 'ECHO model=big-model effort=- stream=false tools=false ' + facts);
    assert.deepEqual([r.body.model, r.body.usage], ['big-model', { input: 1200, output: 80, thinking: 40, cached: 0 }]);
    assert.match((await ask('hello', { model: 'small-mini', effort: 'high' })).body.reply, /model=small-mini effort=high /);
    const plain = await ask('hello', { model: 'plain-model', effort: 'high' });
    assert.match(plain.body.reply, /model=plain-model effort=- /, 'a model that takes no thinking effort is asked again without one');
    assert.equal(plain.body.effort, null);
    assert.equal((await ask('think aloud')).body.reply, 'The answer is 4.', 'a model\'s scratch work is not shown');
    assert.deepEqual([(await ask('hello', { model: 'gone-model' })).body.code, (await ask('refuse this')).body.code, (await ask('please break')).body.code], ['AI_NO_MODEL', 'AI_REFUSED', 'AI_ERROR']);
    const sent = (await llmSeen(LLM)).filter(c => c.path === '/v1/chat/completions').pop();
    assert.deepEqual([sent.body.messages[0].role, sent.body.messages.length], ['system', 2]);

    await post2('/api/settings', { ai: { provider: 'custom', baseUrl: 'http://127.0.0.1:9/v1' } });
    st = await get2('/api/ai/status?fresh=1');
    assert.deepEqual([st.ready, st.code], [false, 'AI_UNREACHABLE']);
    assert.equal((await post2('/api/settings', { ai: { provider: 'custom', baseUrl: 'ftp://nope' } })).status, 400);
    assert.equal((await post2('/api/settings', { ai: { provider: 'made-up' } })).status, 400);
    await post2('/api/settings', { ai: { provider: 'custom', baseUrl: openaiUrl } });
  });

  await step('Ollama: asks the local server for a window big enough, and sends no key', async () => {
    const s = await post2('/api/settings', { ai: { provider: 'ollama', baseUrl: 'http://127.0.0.1:' + (LLM + 1) } });
    assert.equal(s.body.ai.provider, 'ollama');
    const st = await get2('/api/ai/status?fresh=1');
    assert.deepEqual([st.provider.local, st.ready, st.models.map(m => [m.id, m.label])], [true, true, [['tiny:1b', 'tiny:1b · 1B'], ['large:27b', 'large:27b · 27B']]]);
    assert.match((await ask('hello')).body.reply, /model=tiny:1b /, 'with none chosen, a local provider uses the first model it lists');
    await post2('/api/settings', { ai: { provider: 'ollama', model: 'large:27b', smallModel: 'tiny:1b' } });
    const r = await post2('/api/ai/chat', { view: VIEW, messages: HISTORY });
    assert.equal(r.status, 200, JSON.stringify(r.body));
    assert.equal(r.body.reply, 'ECHO model=large:27b ctx=8192 stream=false key=false ' + facts);
    assert.deepEqual(r.body.usage, { input: 900, output: 60, thinking: 0, cached: 0 });
    assert.equal((await ask('hello', { model: 'gone:1b' })).body.code, 'AI_NO_MODEL');
    assert.equal((await b.data()).ai.local, true);
  });

  await step('Anthropic: streams the answer through the SDK, with caching, effort and fallbacks set', async () => {
    const s = await post2('/api/settings', { ai: { provider: 'anthropic', key: 'wrong-key' } });
    assert.equal(s.body.ai.provider, 'anthropic');
    let st = await get2('/api/ai/status?fresh=1');
    assert.deepEqual([st.ready, st.code], [false, 'AI_KEY']);
    await post2('/api/settings', { ai: { provider: 'anthropic', key: 'test-ai-key' } });
    st = await get2('/api/ai/status?fresh=1');
    assert.deepEqual([st.ready, st.models.map(m => [m.id, m.efforts.length]), st.suggested], [true, [['claude-opus-5-5', 5], ['claude-haiku-5-5', 5], ['claude-plain-1', 0]], { model: 'claude-opus-5-5', small: 'claude-haiku-5-5' }]);
    const r = await post2('/api/ai/chat', { view: VIEW, messages: HISTORY, effort: 'high' });
    assert.equal(r.status, 200, JSON.stringify(r.body));
    assert.equal(r.body.reply, 'ECHO model=claude-opus-5-5 effort=high stream=true cache=ephemeral thinking=- fallbacks=default beta=server-side-fallback-2026-07-01 ' + facts);
    assert.deepEqual([r.body.model, r.body.effort, r.body.usage], ['claude-opus-5-5', 'high', { input: 1200, output: 80, thinking: 0, cached: 1000 }]);
    const plain = await ask('hello', { model: 'claude-plain-1', effort: 'high' });
    assert.match(plain.body.reply, /model=claude-plain-1 effort=- stream=true cache=ephemeral thinking=- fallbacks=- beta=- /, 'an older model gets no effort and no fallback setting');
    assert.deepEqual([(await ask('refuse this')).body.code, (await ask('please break')).status], ['AI_REFUSED', 502]);
    const sent = (await llmSeen(LLM + 2)).filter(c => c.path.indexOf('/v1/messages') === 0).pop();
    assert.deepEqual([sent.body.temperature, sent.body.thinking, sent.body.max_tokens > 1000], [undefined, undefined, true]);
  });

  // ---------- AI: what it may propose, through each provider in turn ----------

  const PROVIDERS = [
    ['custom', { provider: 'custom', model: 'big-model', smallModel: 'small-mini' }],
    ['ollama', { provider: 'ollama' }],
    ['anthropic', { provider: 'anthropic' }],
    ['cli', { provider: 'cli' }]
  ];
  for (const [name, choice] of PROVIDERS) {
    await step(name + ': proposes changes that apply only when approved; bad ones are dropped', async () => {
      await post2('/api/settings', { ai: choice });
      assert.equal((await get2('/api/ai/status?fresh=1')).ready, true);
      const before = await b.data();
      const r = await ask('fix it');
      assert.equal(r.status, 200, JSON.stringify(r.body));
      assert.equal(r.body.reply, 'I would file the corner shop under groceries, move the coffee and drop the transfer.');
      assert.deepEqual(r.body.actions.map(x => [x.type, x.ids || x.id, x.category || x.date || null]), [
        ['set_category', ['c4'], 'FOOD_AND_DRINK_GROCERIES'], ['set_date', 'c5', '2026-12-01'], ['delete', ['c3'], null]
      ]);
      assert.equal(r.body.skipped, 2);
      assert.match(r.body.actions[0].summary, /^Set 1 transaction \(Corner Shop 77\) to .* Groceries$/);
      assert.deepEqual((await b.data()).transactions, before.transactions, 'nothing changes until approved');

      const done = await post2('/api/ai/apply', { actions: r.body.actions.concat([{ type: 'delete', ids: ['nope'] }, { type: 'set_date', id: 'c1', date: '2026-13-45' }]) });
      assert.deepEqual(done.body, { applied: 3, changed: 3, created: 0, rules: 0, deleted: ['c3'], skipped: 2 });
      const d = await b.data();
      assert.deepEqual([byId(d, 'c4').label, byId(d, 'c5').date, byId(d, 'c3'), d.deleted], ['Groceries', '2026-12-01', undefined, 1]);
      assert.equal((await post2('/api/ai/apply', { actions: [{ type: 'delete', ids: ['nope'] }] })).status, 400);
      await post2('/api/restore-deleted', {});
      await post2('/api/set-date', { id: 'c5', date: null });
      await post2('/api/categorize', { ids: ['c4'], code: '' });
      assert.deepEqual((await b.data()).transactions, before.transactions);
    });

    await step(name + ': suggests budgets from the category totals only, and saves nothing by itself', async () => {
      const r = await post2('/api/ai/budgets', {});
      assert.equal(r.status, 200, JSON.stringify(r.body));
      assert.deepEqual(r.body.suggestions, [
        { code: 'FOOD_AND_DRINK_GROCERIES', amount: 100, why: 'Averages 61 a month' },
        { code: 'FOOD_AND_DRINK_COFFEE', amount: 20, why: 'One coffee so far' }
      ]);
      assert.match(r.body.advice, /^These caps use a small part of the income\. totalsOnly=true partial=true model=/);
      assert.deepEqual((await b.data()).budgets, { TRAVEL_FLIGHTS: 300 });
    });
  }

  await step('the chat can rename a transaction and correct its amount, once approved', async () => {
    const before = byId(await b.data(), 'c5'), r = await ask('correct the coffee');
    assert.deepEqual([r.body.actions.map(x => [x.type, x.id, x.name || x.amount]), r.body.skipped], [[['rename', 'c5', r.body.actions[0].name], ['set_amount', 'c5', 9.75]], 3]);
    assert.match(r.body.actions[0].summary, /^Rename Tim Hortons \(2026-12-07\) to “Coffee .*run/);
    assert.match(r.body.actions[1].summary, /^Change Tim Hortons \(2026-12-07\) from \$[\d.]+ to \$9\.75$/);
    assert.deepEqual(byId(await b.data(), 'c5'), before, 'nothing changes until approved');
    assert.equal((await post2('/api/ai/apply', { actions: r.body.actions })).body.applied, 2);
    const t = byId(await b.data(), 'c5');
    assert.deepEqual([t.amount, t.name, t.bank.name], [-9.75, r.body.actions[0].name, 'Tim Hortons']);
    await post2('/api/edit', { id: 'c5', name: before.name, amount: before.amount });
    assert.deepEqual(byId(await b.data(), 'c5'), before);
  });

  await step('the chat can set budgets and create a category of your own, once approved', async () => {
    let r = await ask('plan my budgets');
    assert.equal(r.status, 200, JSON.stringify(r.body));
    assert.match(r.body.reply, /budgetsListed=true$/);
    assert.deepEqual(r.body.actions.map(x => [x.type, x.category, x.amount === undefined ? null : x.amount]), [
      ['set_budget', 'FOOD_AND_DRINK_GROCERIES', 250], ['set_budget', 'FOOD_AND_DRINK_COFFEE', 30.5], ['remove_budget', 'TRAVEL_FLIGHTS', null]
    ]);
    assert.equal(r.body.skipped, 3, 'income, a negative amount and a cap that is not set are dropped');
    assert.match(r.body.actions[0].summary, /^Set the monthly budget for .* Groceries to \$250$/);
    assert.match(r.body.actions[2].summary, /^Remove the monthly budget for .* Travel & Vacation \(now \$300\)$/);
    assert.deepEqual((await b.data()).budgets, { TRAVEL_FLIGHTS: 300 }, 'nothing changes until approved');
    assert.deepEqual((await post2('/api/ai/apply', { actions: r.body.actions })).body, { applied: 3, changed: 3, created: 0, rules: 0, deleted: [], skipped: 0 });
    assert.deepEqual((await b.data()).budgets, { FOOD_AND_DRINK_GROCERIES: 250, FOOD_AND_DRINK_COFFEE: 30.5 });

    r = await ask('make a hobbies category');
    assert.equal(r.status, 200, JSON.stringify(r.body));
    assert.deepEqual(r.body.actions.map(x => [x.type, x.name || x.category, x.group || x.amount || x.ids]), [
      ['create_category', 'Hobbies', 'travel'], ['set_category', 'NEW:Hobbies', ['c6']], ['set_budget', 'NEW:Hobbies', 40], ['create_category', 'Nowhere', 'other']
    ]);
    assert.equal(r.body.skipped, 0, 'a category that already exists is simply not made again; a group that does not exist becomes Other');
    assert.match(r.body.actions[0].summary, /^Create the category 🎨 Hobbies in Travel & Lifestyle$/);
    assert.equal((await b.data()).categories.some(c => c.added), false);
    const done = await post2('/api/ai/apply', { actions: r.body.actions });
    assert.deepEqual([done.body.applied, done.body.created, done.body.skipped], [4, 2, 0]);
    let d = await b.data();
    const made = d.categories.find(c => c.added && c.label === 'Hobbies');
    assert.deepEqual([made.emoji, made.group, byId(d, 'c6').label, d.budgets[made.code], d.categories.filter(c => c.added).length], ['🎨', 'travel', 'Hobbies', 40, 2]);
    for (const c of d.categories.filter(x => x.added)) await post2('/api/categories', { remove: c.code });
    await post2('/api/budgets', { caps: {}, replace: true });
    d = await b.data();
    assert.deepEqual([byId(d, 'c6').label, d.budgets], ['Shopping', {}]);
  });

  await step('what you tell the AI about yourself goes with every request, and its instructions can be reworded', async () => {
    await post2('/api/settings', { ai: { provider: 'custom', baseUrl: openaiUrl, model: 'big-model' } });
    const system = async () => (await llmSeen(LLM)).filter(c => c.path === '/v1/chat/completions').pop().body.messages[0].content;
    let view = await get2('/api/settings');
    assert.deepEqual([view.ai.notes, view.ai.prompts], ['', { chat: '', filing: '', budgets: '' }]);
    assert.match(view.ai.defaults.chat, /^You are the assistant inside a personal finance app/);
    assert.match(view.ai.defaults.filing, /^You file bank transactions into categories/);
    assert.match(view.ai.defaults.budgets, /^You are helping someone set monthly budget caps/);
    await ask('hello');
    const plain = await system();
    assert.match(plain, /^You are the assistant inside a personal finance app/);
    assert.doesNotMatch(plain, /WHAT THIS PERSON WANTS YOU TO KNOW/);
    assert.match(plain, /FILING RULES the user has set \(description contains \| money \| category code\): none yet/);

    view = (await post2('/api/settings', { aiNotes: '  I am paid twice a month.\nThe corner shop is groceries.  ', aiPrompts: { chat: ' Answer in one short sentence. ', filing: view.ai.defaults.filing } })).body;
    assert.deepEqual([view.ai.notes, view.ai.prompts], ['I am paid twice a month.\nThe corner shop is groceries.', { chat: 'Answer in one short sentence.', filing: '', budgets: '' }], 'the app\'s own wording saved back is not a wording of your own');
    await ask('hello');
    const mine = await system();
    assert.match(mine, /^Answer in one short sentence\.\nDo not use any tools: do not read or write files, run commands or browse\. Reply in plain text[^\n]*\n\nWHAT THIS PERSON WANTS YOU TO KNOW[^\n]*\nI am paid twice a month\.\nThe corner shop is groceries\.\n/);
    assert.match(mine, /MAKING CHANGES\. You cannot change anything yourself\./, 'the part the app relies on is still there');
    assert.doesNotMatch(mine, /You are the assistant inside a personal finance app/);

    // The budget suggestions and the filing carry the notes too.
    assert.equal((await post2('/api/ai/budgets', {})).status, 200);
    assert.match(await system(), /^You are helping someone set monthly budget caps[\s\S]*WHAT THIS PERSON WANTS YOU TO KNOW[^\n]*\nI am paid twice a month\./);

    view = (await post2('/api/settings', { aiNotes: '', aiPrompts: { chat: '' } })).body;
    assert.deepEqual([view.ai.notes, view.ai.prompts.chat], ['', '']);
    await ask('hello');
    assert.equal(await system(), plain);
  });

  await step('the chat can add a rule of your own, once approved', async () => {
    const r = await ask('always file the corner shop');
    assert.equal(r.status, 200, JSON.stringify(r.body));
    assert.deepEqual(r.body.actions.map(x => [x.type, x.text, x.when, x.category]), [['create_rule', 'corner shop', 'out', 'FOOD_AND_DRINK_GROCERIES']]);
    assert.equal(r.body.skipped, 2, 'one letter is not a rule, and neither is a category that does not exist');
    assert.match(r.body.actions[0].summary, /^Add a rule: money out with “corner shop” in its description goes to .* Groceries$/);
    assert.deepEqual((await b.data()).rules, [], 'nothing changes until approved');
    assert.deepEqual((await post2('/api/ai/apply', { actions: r.body.actions })).body, { applied: 1, changed: 0, created: 0, rules: 1, deleted: [], skipped: 0 }, 'a rule is counted as a rule, not as a transaction');
    let d = await b.data();
    assert.deepEqual([d.rules.map(x => [x.text, x.when, x.count]), byId(d, 'c4').label, byId(d, 'c4').by], [[['corner shop', 'out', 1]], 'Groceries', 'rule']);
    await ask('hello');
    assert.match((await llmSeen(LLM)).filter(c => c.path === '/v1/chat/completions').pop().body.messages[0].content, /FILING RULES the user has set[^\n]*\ncorner shop \| out \| FOOD_AND_DRINK_GROCERIES\n/);
    await post2('/api/rules', { remove: d.rules[0].id });
    d = await b.data();
    assert.deepEqual([d.rules, byId(d, 'c4').label], [[], 'Uncategorized']);
  });

  const settled = async () => { for (let i = 0; i < 100; i++) { const d = await b.data(); if (!d.auto.running) return d; await new Promise(r => setTimeout(r, 50)); } throw new Error('filing never finished'); };

  await step('a merchant it has not seen is filed by the small model once; your own choice still comes first', async () => {
    await post2('/api/settings', { ai: { provider: 'custom', model: 'big-model', smallModel: 'small-mini' } });
    const filings = async () => (await llmSeen(LLM)).filter(c => c.path === '/v1/chat/completions' && /^You file bank transactions/.test(c.body.messages[0].content));
    let d = await settled();
    assert.deepEqual([d.auto.on, d.auto.effort, d.auto.available, d.auto.count, d.auto.last], [true, 'low', true, 0, null]);
    assert.ok(d.transactions.every(t => t.by !== 'ai'), 'merchants already here are left as they are');
    fs.writeFileSync(flagFile('.fake-cli-extra'), ''); fs.writeFileSync(flagFile('.fake-ai-filing-broken'), '');
    try {
      assert.equal((await post2('/api/sync', {})).body.added, 4);
      d = await settled();
      assert.deepEqual([d.auto.last.asked, d.auto.last.filed, byId(d, 'c7').by, byId(d, 'c7').label], [3, 0, 'auto', 'Uncategorized'], 'a run that fails files nothing');
      assert.match(d.auto.last.error, /not with categories/);
      const sent = (await filings()).pop().body;
      const toFile = sent.messages.map(m => m.content).join('\n').split('NEW MERCHANTS TO FILE')[1];
      assert.deepEqual([sent.model, /Zesty Noodle Bar 22/.test(toFile), /Super C/.test(toFile)], ['small-mini', true, false], 'the small model is asked, about new merchants only');
      fs.rmSync(flagFile('.fake-ai-filing-broken'), { force: true });
      const FORMAT = /\nOne entry per merchant: "n" is its number in the list of new merchants, and "category" is a code from the CATEGORIES list[^\n]*Set "sure" to false when the description does not tell you what the merchant is: do not guess\.\n/;
      assert.match(sent.messages[0].content, FORMAT);
      assert.match(sent.messages[0].content, /\nThe first guess comes from simple keyword rules/);
      // Reworded instructions for filing still carry what each part of the reply means, and the rule about tools.
      await post2('/api/settings', { aiPrompts: { filing: 'You file bank transactions into categories, strictly.' } });
      // "Check now" also asks about the one merchant that was here already with no category at all.
      assert.deepEqual((await post2('/api/auto/run', {})).body, { asked: 4, filed: 1, left: 0 });
      const reworded = (await filings()).pop().body.messages[0].content;
      assert.match(reworded, /^You file bank transactions into categories, strictly\.\nDo not use any tools: do not read or write files, run commands or browse\. Reply with only the block described here\.\n/);
      assert.match(reworded, FORMAT);
      assert.doesNotMatch(reworded, /The first guess comes from simple keyword rules/);
      await post2('/api/settings', { aiPrompts: { filing: '' } });
      d = await b.data();
      assert.deepEqual([byId(d, 'c7').by, byId(d, 'c7').label, byId(d, 'c7').chosen], ['ai', 'Restaurants & Bars', false]);
      assert.deepEqual([byId(d, 'c8').by, byId(d, 'c8').label], ['auto', 'Uncategorized'], 'a merchant the model is not sure of is left alone');
      assert.deepEqual([byId(d, 'c9').by, byId(d, 'c9').label, byId(d, 'c10').by, byId(d, 'c10').label], ['auto', 'Groceries', 'auto', 'Subscriptions']);
      assert.deepEqual([d.auto.count, d.auto.recent.map(x => [x.name, x.label, x.overruled]), d.auto.last.error, d.auto.last.model], [1, [['Zesty Noodle Bar 22', 'Restaurants & Bars', false]], null, 'small-mini']);
      const at = d.auto.last.at, calls = (await filings()).length;
      await post2('/api/sync', {});
      d = await settled();
      assert.deepEqual([d.auto.last.at, (await filings()).length], [at, calls], 'a sync does not ask twice about the same merchant');
      // Your own category wins over the AI's, and taking yours away brings the AI's back.
      await post2('/api/categorize', { id: 'c7', code: 'FOOD_AND_DRINK_GROCERIES' });
      d = await b.data();
      assert.deepEqual([byId(d, 'c7').by, byId(d, 'c7').label, d.auto.recent[0].overruled], ['you', 'Groceries', true]);
      await post2('/api/categorize', { id: 'c7', code: '' });
      assert.equal(byId(await b.data(), 'c7').by, 'ai');
      assert.equal((await post2('/api/auto/forget', { key: d.auto.recent[0].key })).status, 200);
      d = await b.data();
      assert.deepEqual([byId(d, 'c7').by, byId(d, 'c7').label, d.auto.count], ['auto', 'Uncategorized', 0]);
      assert.equal((await post2('/api/auto/forget', { key: 'nope' })).status, 404);
      await post2('/api/auto/run', {});
      assert.equal(byId(await b.data(), 'c7').by, 'auto', 'a filing you undid is not made again');
      assert.deepEqual((await post2('/api/settings', { autoCat: false })).body.auto, { on: false, effort: 'low' });
      assert.equal((await post2('/api/settings', { autoEffort: 'ludicrous' })).status, 400);
    } finally { fs.rmSync(flagFile('.fake-cli-extra'), { force: true }); fs.rmSync(flagFile('.fake-ai-filing-broken'), { force: true }); }
    assert.equal((await post2('/api/sync', {})).body.removed, 4);
    await post2('/api/settings', { autoCat: true });
  });

  await step('a file with no categories in it is filed by AI as it is imported', async () => {
    const r = await post2('/api/import/csv', { text: 'Date,Description,Amount\n2026-12-09,Pottery Barn Door 9,-42.00\n2026-12-10,Mystery 4410,-7.00\n', account: 'Old Card', commit: true });
    assert.equal(r.body.imported, 2);
    await new Promise(res => setTimeout(res, 150));
    const d = await settled();
    const pot = d.transactions.find(t => /Pottery/.test(t.name)), odd = d.transactions.find(t => /Mystery 4410/.test(t.name));
    assert.deepEqual([pot.by, pot.label, odd.by, odd.label], ['ai', 'Entertainment & Recreation', 'auto', 'Uncategorized'], JSON.stringify(d.auto.last));
    await post2('/api/disconnect', { item: 'csv-old-card' });
    assert.equal((await b.data()).transactions.length, 6);
  });

  await step('stopping a question ends the run, so the next question is not blocked', async () => {
    for (const choice of [{ provider: 'custom' }, { provider: 'cli' }]) {
      await post2('/api/settings', { ai: choice });
      const stop = new AbortController();
      const slow = fetch(b.base + '/api/ai/chat', {
        method: 'POST', signal: stop.signal,
        headers: { 'Content-Type': 'application/json', 'X-Requested-With': 'local-app' },
        body: JSON.stringify({ messages: [{ role: 'user', text: 'take your time' }] })
      }).catch(e => e.name);
      await new Promise(r => setTimeout(r, 400));
      assert.equal((await ask('hello')).body.code, 'AI_BUSY');
      stop.abort();
      assert.equal(await slow, 'AbortError');
      await new Promise(r => setTimeout(r, 400));
      const next = await ask('hello');
      assert.equal(next.status, 200, choice.provider + ': ' + JSON.stringify(next.body));
    }
  });

  await step('with AI off, nothing is asked and nothing is sent', async () => {
    const before = (await llmSeen(LLM)).length;
    await post2('/api/settings', { ai: { provider: 'off' } });
    const st = await get2('/api/ai/status?fresh=1');
    assert.deepEqual([st.provider.id, st.available, st.ready], ['off', false, false]);
    assert.deepEqual([(await ask('hello')).status, (await post2('/api/ai/budgets', {})).status], [503, 503]);
    assert.deepEqual((await post2('/api/auto/run', {})).body, { asked: 0, filed: 0, off: false });
    assert.equal((await llmSeen(LLM)).length, before);
    assert.equal((await a.post('/api/ai/chat', { messages: [{ role: 'user', text: 'hello' }] })).status, 503, 'and it is off until a provider is chosen');
    await post2('/api/settings', { ai: { provider: 'custom', key: '' } });
    assert.deepEqual([(await get2('/api/settings')).ai.hasKey.custom, fs.readFileSync(path.join(dataDir2, 'secrets.json'), 'utf8').indexOf('wrong-key')], [false, -1], 'an empty key removes the saved one');
  });

  await step('merchant logos stay off until the option is turned on', async () => {
    let d = await b.data();
    assert.equal(d.settings.logos, false);
    assert.ok(d.transactions.every(t => t.logo === null));
    assert.equal((await post2('/api/settings', { logos: true })).body.logos, true);
    d = await b.data();
    assert.equal(byId(d, 'c6').logo, 'https://www.dollarama.com/favicon.ico');
    assert.equal(byId(d, 'c4').logo, null);
    // A person's own merchants, from logos.json in the data folder: tried first, and only real web addresses count.
    const c4 = byId(d, 'c4').name;
    fs.writeFileSync(path.join(dataDir2, 'logos.json'), JSON.stringify({ [c4.toUpperCase()]: 'www.example.com', dollarama: 'javascript:alert(1)' }));
    d = await b.data();
    assert.equal(byId(d, 'c4').logo, 'https://www.example.com/favicon.ico');
    assert.equal(byId(d, 'c6').logo, 'https://www.dollarama.com/favicon.ico', 'an entry that is not a web address is skipped');
    fs.unlinkSync(path.join(dataDir2, 'logos.json'));
    await post2('/api/settings', { logos: false });
    assert.equal(byId(await b.data(), 'c6').logo, null);
  });

  await step('removing the tool\'s link from the app leaves it in place for the tool', async () => {
    const removals = async () => (await seen()).filter(c => c.path === '/item/remove').length;
    const count = await removals();
    const r = await post2('/api/disconnect', { item: 'item-cli-1' });
    assert.deepEqual(r.body, { warning: null, kept: true });
    assert.equal(await removals(), count);
    let d = await b.data();
    assert.deepEqual([d.mode, d.plaid.toolLinks], ['empty', 1], 'gone from the app, and on offer again');
    await post2('/api/sync', {});
    d = await b.data();
    assert.deepEqual([d.mode, d.plaid.toolLinks], ['empty', 1]);
    assert.deepEqual((await post2('/api/import-cli', {})).body, { imported: 1 });
    d = await b.data();
    assert.deepEqual([d.mode, d.plaid.toolLinks], ['live', 0]);
  });

  await step('an AI found on this computer is offered, and nothing is used until someone says so', async () => {
    const tool = path.join(__dirname, 'fake-ai.js');
    fs.writeFileSync(path.join(dataDir3, 'settings.json'), JSON.stringify({ ai: { cliPath: tool, urls: { ollama: 'http://127.0.0.1:' + (LLM + 1), lmstudio: 'http://127.0.0.1:9' } } }));
    await start(SERVER, Object.assign({}, CLEAN, { PORT: String(APP3), DATA_DIR: dataDir3, AI_CLI: '' }), NAME + ' is running');
    const c = client(APP3), offered = async () => (await c.get('/api/settings')).body.ai.providers.some(p => p.id === 'cli');
    let d = await c.data();
    assert.deepEqual([d.ai.provider, d.ai.available, d.settings.aiAsked], ['off', false, false]);
    if (!WINDOWS) assert.equal(await offered(), true, 'the command-line tool is on the list');
    // Looking says what is running and how many models it has, and chooses nothing.
    assert.deepEqual((await c.post('/api/ai/look', {})).body, { found: [{ id: 'ollama', models: 2 }] });
    d = await c.data();
    assert.deepEqual([d.ai.provider, d.settings.aiAsked], ['off', false]);
    // The answer is remembered, whichever it is.
    await c.post('/api/settings', { aiAsked: true });
    d = await c.data();
    assert.deepEqual([d.ai.provider, d.settings.aiAsked], ['off', true]);
    // A first set of budgets goes by the last two whole months, and the AI is sent those two and no others.
    const csv = 'Date,Description,Amount\n' + ['2026-08-02', '2026-09-05', '2026-10-05', '2026-11-05', '2026-12-05'].map((day, i) => day + ',Super C,-' + (100 + i * 10)).join('\n') + '\n';
    await c.post('/api/import/csv', { text: csv, account: 'A file', options: {}, commit: true });
    d = await c.data();
    assert.deepEqual([d.settings.budgetsAsked, d.spending.recent], [false, [{ key: '2026-10', partial: false }, { key: '2026-11', partial: false }]]);
    await c.post('/api/settings', { ai: { provider: 'ollama', model: 'large:27b', smallModel: 'tiny:1b' } });
    assert.equal((await c.post('/api/ai/budgets', { months: 2 })).status, 200);
    const sent = JSON.stringify((await llmSeen(LLM + 1)).pop().body);
    assert.match(sent, /code \| category \| group \| 2026-10 \| 2026-11 \| cap set now/);
    assert.doesNotMatch(sent, /2026-0[89]|2026-12 |2026-12\*/, 'no other month');
    await c.post('/api/settings', { budgetsAsked: true });
    d = await c.data();
    assert.deepEqual([d.settings.budgetsAsked, d.budgets], [true, {}], 'asked, and nothing set by asking');
    fs.writeFileSync(path.join(dataDir3, 'settings.json'), JSON.stringify({ ai: { cliPath: tool } }));
    // Where the tool has been filing since before the app asked, it carries on.
    if (!WINDOWS) {
      fs.writeFileSync(path.join(dataDir3, 'auto.json'), JSON.stringify({ since: '2026-01-01T00:00:00.000Z', seen: { a: 1 }, filed: {}, last: null }));
      assert.equal((await c.data()).ai.provider, 'cli');
      await c.post('/api/settings', { ai: { provider: 'off' } });
      assert.equal((await c.data()).ai.provider, 'off', 'and off is off');
    }
  });

  console.log('\n' + passed + ' checks passed.');
}

main().then(() => 0, e => { console.error('\nFAILED: ' + (e.stack || e.message)); return 1; }).then(code => {
  kids.forEach(k => k.kill());
  FLAGS.forEach(f => fs.rmSync(flagFile(f), { force: true }));
  [dataDir, dataDir2, dataDir3].forEach(d => fs.rmSync(d, { recursive: true, force: true }));
  process.exit(code);
});
