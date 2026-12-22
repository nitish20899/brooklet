'use strict';

// A stand-in for Plaid's API, used only by the tests. It speaks just enough of the real endpoints to
// exercise connecting through Plaid's hosted page, paging, changes, removals and errors without real keys.

const http = require('node:http');

const KEYS = { client_id: 'test-client-id', secret: 'test-secret' };
const tx = (id, amount, date, name, primary, detailed, extra) => Object.assign({
  transaction_id: id, account_id: 'acc-chq', amount: amount, date: date, authorized_date: null,
  name: name, merchant_name: null, logo_url: null, pending: false, iso_currency_code: 'CAD',
  personal_finance_category: { primary: primary, detailed: detailed, confidence_level: 'HIGH' }
}, extra || {});

const PAGES = {
  '': { added: [
    tx('t1', -2840, '2026-12-04', 'PAYROLL DEPOSIT', 'INCOME', 'INCOME_WAGES'),
    tx('t2', 2150, '2026-12-01', 'RENT', 'RENT_AND_UTILITIES', 'RENT_AND_UTILITIES_RENT')
  ], modified: [], removed: [], has_more: true, next_cursor: 'c1' },
  c1: { added: [
    tx('t3', 80.5, '2026-12-03', 'LOBLAWS #1021', 'FOOD_AND_DRINK', 'FOOD_AND_DRINK_GROCERIES', { merchant_name: 'Loblaws', logo_url: 'https://plaid-merchant-logos.plaid.com/loblaws.png', authorized_date: '2026-12-02' }),
    tx('t4', 900, '2026-12-05', 'CARD  PAYMENT', 'LOAN_PAYMENTS', 'LOAN_PAYMENTS_CREDIT_CARD_PAYMENT'),
    tx('t5', 4.5, '2026-12-06', 'STARBUCKS', 'FOOD_AND_DRINK', 'FOOD_AND_DRINK_COFFEE', { pending: true })
  ], modified: [], removed: [], has_more: false, next_cursor: 'c2' },
  c2: { added: [
    tx('t6', 4.5, '2026-12-06', 'STARBUCKS', 'FOOD_AND_DRINK', 'FOOD_AND_DRINK_COFFEE', { pending_transaction_id: 't5' })
  ], modified: [
    tx('t3', 82.5, '2026-12-03', 'LOBLAWS #1021', 'FOOD_AND_DRINK', 'FOOD_AND_DRINK_GROCERIES', { merchant_name: 'Loblaws', authorized_date: '2026-12-02' })
  ], removed: [{ transaction_id: 't5' }], has_more: false, next_cursor: 'c3' },
  c3: { added: [], modified: [], removed: [], has_more: false, next_cursor: 'c3' }
};

let mutatedOnce = false;
const asked = {}; // link token -> how many times the app has asked how it went
const seen = [];

function reply(res, status, body) {
  res.writeHead(status, { 'Content-Type': 'application/json' });
  res.end(JSON.stringify(body));
}
const fail = (res, code, message) => reply(res, 400, { error_type: 'INVALID_INPUT', error_code: code, error_message: message });

http.createServer((req, res) => {
  if (req.method === 'GET' && req.url === '/_seen') return reply(res, 200, seen);
  let raw = '';
  req.on('data', c => { raw += c; });
  req.on('end', () => {
    let body;
    try { body = JSON.parse(raw || '{}'); } catch (e) { return fail(res, 'INVALID_BODY', 'body is not JSON'); }
    seen.push({ path: req.url, body: body });
    if (body.client_id !== KEYS.client_id || body.secret !== KEYS.secret) return fail(res, 'INVALID_API_KEYS', 'invalid client_id or secret provided');

    if (req.url === '/institutions/get') {
      if (!Array.isArray(body.country_codes) || !body.country_codes.length || !(body.count >= 1)) return fail(res, 'INVALID_FIELD', 'country_codes and count are required');
      return reply(res, 200, { institutions: [{ institution_id: 'ins_test', name: 'First Test Bank' }], total: 1, request_id: 'r0' });
    }
    if (req.url === '/link/token/create') {
      if (!body.user || !body.user.client_user_id || !Array.isArray(body.country_codes) || !body.client_name || !body.language) return fail(res, 'INVALID_FIELD', 'missing link fields');
      if (!body.access_token && !(Array.isArray(body.products) && body.products.length)) return fail(res, 'INVALID_FIELD', 'products required');
      const back = body.hosted_link && body.hosted_link.completion_redirect_uri;
      if (back && require('node:fs').existsSync(require('node:path').join(__dirname, '.fake-plaid-no-return'))) return fail(res, 'INVALID_FIELD', 'completion_redirect_uri is not allowed');
      const token = body.access_token ? 'link-update-token' : 'link-test-token';
      asked[token] = 0;
      return reply(res, 200, Object.assign({ link_token: token, expiration: '2099-01-01T00:00:00Z', request_id: 'r1' }, body.hosted_link ? { hosted_link_url: 'https://secure.plaid.test/hl/' + token } : {}));
    }
    if (req.url === '/link/token/get') {
      if (asked[body.link_token] === undefined) return fail(res, 'INVALID_LINK_TOKEN', 'could not find matching link token');
      // The person is still on Plaid's page the first time the app asks, and has finished by the second.
      const done = ++asked[body.link_token] > 1, cancel = require('node:fs').existsSync(require('node:path').join(__dirname, '.fake-plaid-cancel'));
      const session = { link_session_id: 's1', started_at: '2026-12-20T10:00:00Z', finished_at: '2026-12-20T10:01:00Z' };
      if (body.link_token === 'link-test-token' && !cancel) session.results = { item_add_results: [{ public_token: 'public-test-token', institution: { name: 'First Test Bank', institution_id: 'ins_test' }, accounts: [{ id: 'acc-chq', name: 'Chequing', mask: '0418' }] }] };
      else session.exit = { error: null };
      return reply(res, 200, { link_token: body.link_token, link_sessions: done ? [session] : [], request_id: 'r6' });
    }
    if (req.url === '/item/public_token/exchange') {
      if (body.public_token !== 'public-test-token') return fail(res, 'INVALID_PUBLIC_TOKEN', 'could not find matching public token');
      return reply(res, 200, { access_token: 'access-test-token', item_id: 'item-test-1', request_id: 'r2' });
    }
    if (req.url === '/institutions/get_by_id') {
      if (body.institution_id !== 'ins_test' || !Array.isArray(body.country_codes)) return fail(res, 'INVALID_INSTITUTION', 'institution not found');
      return reply(res, 200, { institution: { institution_id: 'ins_test', name: 'Maple Test Bank' }, request_id: 'r5' });
    }
    if (body.access_token !== 'access-test-token') return fail(res, 'INVALID_ACCESS_TOKEN', 'could not find matching access token');
    if (req.url === '/transactions/sync') {
      const cursor = body.cursor || '';
      if (cursor === 'c1' && !mutatedOnce) {
        mutatedOnce = true;
        return fail(res, 'TRANSACTIONS_SYNC_MUTATION_DURING_PAGINATION', 'Underlying transaction data changed since last page was fetched.');
      }
      if (!PAGES[cursor]) return fail(res, 'INVALID_FIELD', 'cursor not associated with access_token');
      return reply(res, 200, Object.assign({ request_id: 'r3' }, PAGES[cursor]));
    }
    if (req.url === '/accounts/get') {
      return reply(res, 200, { accounts: [{ account_id: 'acc-chq', name: 'Chequing', official_name: null, mask: '0418', type: 'depository', subtype: 'checking' }], item: { item_id: 'item-test-1' } });
    }
    if (req.url === '/item/remove') return reply(res, 200, { request_id: 'r4' });
    reply(res, 404, { error_code: 'NOT_FOUND', error_message: 'unknown endpoint' });
  });
}).listen(Number(process.env.FAKE_PORT) || 4391, '127.0.0.1', () => console.log('fake plaid ready'));
