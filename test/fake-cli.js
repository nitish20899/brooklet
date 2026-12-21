#!/usr/bin/env node
'use strict';

// A stand-in for the `plaid` command-line tool, used only by the tests. Like the real tool it prints
// the access token masked, hands out transactions two at a time here to exercise paging, and reports
// errors as JSON on stderr.

const argv = process.argv.slice(2);
const flag = name => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : undefined; };
const tx = (id, amount, date, name, category, extra) => Object.assign({
  transaction_id: id, account_id: 'acc-card', amount: amount, date: date, name: name, merchant_name: null,
  category: category, pending: false, iso_currency_code: 'CAD', payment_channel: 'other'
}, extra || {});
const BROAD = ['Service', 'Financial', 'Financial Planning and Investments'];
const ROWS = [
  tx('c1', 61.2, '2026-12-03', 'Super C 1234 - Purchase', BROAD),
  tx('c2', -2500, '2026-12-04', 'PAIE/PAYROLL - Direct deposit', ['Transfer', 'Payroll'], { account_id: 'acc-chq' }),
  tx('c3', 400, '2026-12-05', 'Transfer out', BROAD, { account_id: 'acc-chq' }),
  tx('c4', 12.5, '2026-12-06', 'Corner Shop 77 - Purchase', BROAD),
  tx('c5', 9, '2026-12-07', 'Tim Hortons', ['Food and Drink', 'Restaurants', 'Coffee Shop'], { merchant_name: 'Tim Hortons' }),
  tx('c6', 4, '2026-12-08', 'Dollarama 0044 - Purchase', BROAD)
];

// With this file present the bank has four more transactions: two merchants nobody has seen, one more
// purchase at a merchant already here, and one business the app's own rules know by name.
if (require('node:fs').existsSync(require('node:path').join(__dirname, '.fake-cli-extra'))) {
  ROWS.push(
    tx('c7', 23.4, '2026-12-09', 'Zesty Noodle Bar 22 - Purchase', BROAD),
    tx('c8', 80, '2026-12-10', 'Mystery 9981', BROAD),
    tx('c9', 18.75, '2026-12-11', 'Super C 5555 - Purchase', BROAD),
    tx('c10', 16.99, '2026-12-12', 'Netflix.com', BROAD)
  );
}

if (argv.join(' ') === 'item list --json') {
  process.stdout.write(JSON.stringify({
    items: [{ item_id: 'item-cli-1', access_token: '****************************', institution_id: 'ins_test', has_cursor: true }],
    trial_plan_item_adds: { item_adds_used: 1, item_add_limit: 10 }
  }));
} else if (argv[0] === 'transactions' && argv[1] === 'list' && argv.indexOf('--json') >= 0) {
  if (flag('--item') !== 'item-cli-1') {
    process.stderr.write(JSON.stringify({ error: { code: 'ITEM_NOT_FOUND', message: 'no item matching "' + flag('--item') + '" found', type: 'INVALID_INPUT' } }) + '\n');
    process.exit(1);
  }
  if (!/^\d{4}-\d\d-\d\d$/.test(flag('--start-date') || '') || !/^\d{4}-\d\d-\d\d$/.test(flag('--end-date') || '')) process.exit(3);
  const offset = Number(flag('--offset') || 0);
  process.stderr.write(JSON.stringify({ diagnostic: { level: 'info', message: 'Fetching transactions...' } }) + '\n');
  process.stdout.write(JSON.stringify({
    accounts: [
      { account_id: 'acc-chq', name: 'Chequing', official_name: null, type: 'depository', subtype: 'checking', mask: '0418', balances: {} },
      { account_id: 'acc-card', name: 'Credit card', official_name: null, type: 'credit', subtype: 'credit card', mask: '7911', balances: {} }
    ],
    item: { item_id: 'item-cli-1', institution_id: 'ins_test' },
    total_transactions: ROWS.length,
    transactions: ROWS.slice(offset, offset + 2)
  }));
} else {
  process.stderr.write('unexpected arguments: ' + argv.join(' ') + '\n');
  process.exit(2);
}
