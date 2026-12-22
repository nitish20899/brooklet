'use strict';

// What the stand-in AI providers "think". Used only by the tests: every stand-in (the HTTP servers in
// fake-llm.js and the command-line tool in fake-ai.js) hands the instructions and the conversation here
// and sends back whatever this returns, so each provider is tested against the same behaviour.
//
// answer({ system, messages: [{ role, text }] }) -> { text } | { error } | { refuse: true }
// "{INFO}" in the text is replaced by each stand-in with what it saw of the request (model, effort, …).

const fs = require('node:fs');
const path = require('node:path');

const here = name => fs.existsSync(path.join(__dirname, name));

function answer(req) {
  const system = String(req.system || ''), turns = req.messages || [];
  const whole = system + '\n' + turns.map(m => m.text).join('\n');
  let last = turns.length ? String(turns[turns.length - 1].text) : '';
  const view = /^\[The app is showing 2026-12-01 to 2026-12-31\b/.test(last);
  last = last.replace(/^\[The app is showing [^\]]*\]\n/, '').trim();
  // The short id the app gave the transaction with this description.
  const row = name => { const m = system.match(new RegExp('^(t\\d+) \\| [^\\n]*\\| ' + name + '$', 'm')); return m ? m[1] : 'missing'; };

  if (/^You are helping someone set monthly budget caps/.test(system)) {
    // One good, one by its label, one unknown, one that is income, one twice, one silly amount.
    const totalsOnly = !/Super C|Corner Shop|Tim Hortons|Dollarama|…\d{4}|^t\d+ \|/m.test(whole);
    return { text: 'These caps use a small part of the income. totalsOnly=' + totalsOnly + ' partial=' + /2026-12\*/.test(whole) + ' {INFO}\n\n```budgets\n' + JSON.stringify([
      { category: 'FOOD_AND_DRINK_GROCERIES', amount: 100, why: 'Averages   61 a month' },
      { category: 'Coffee Shops', amount: 20.4, why: 'One coffee so far' },
      { category: 'NOT_A_CATEGORY', amount: 50 },
      { category: 'INCOME_WAGES', amount: 500 },
      { category: 'FOOD_AND_DRINK_GROCERIES', amount: 999 },
      { category: 'TRAVEL_FLIGHTS', amount: -5 }
    ]) + '\n```' };
  }

  if (/^You file bank transactions into categories/.test(system)) {
    if (here('.fake-ai-filing-broken')) return { text: 'Sorry, I cannot help with that.' };
    const table = whole.split('NEW MERCHANTS TO FILE')[1] || '';
    const rows = table.split('\n').map(l => l.match(/^(\d+) \| ([^|]*) \|/)).filter(Boolean);
    return { text: '```categories\n' + JSON.stringify(rows.map(m => (
      /Zesty/.test(m[2]) ? { n: Number(m[1]), category: 'FOOD_AND_DRINK_RESTAURANT', sure: true }
        : /Mystery/.test(m[2]) ? { n: Number(m[1]), category: 'GENERAL_MERCHANDISE_OTHER_GENERAL_MERCHANDISE', sure: false }
          : /Pottery/.test(m[2]) ? { n: Number(m[1]), category: 'ENTERTAINMENT_SPORTING_EVENTS_AMUSEMENT_PARKS_AND_MUSEUMS', sure: true }
            : { n: Number(m[1]), category: 'NOT_A_CATEGORY', sure: true }
    )).concat([{ n: 99, category: 'TRANSFER', sure: true }])) + '\n```' };
  }

  if (last === 'please break') return { error: 'model overloaded' };
  if (last === 'refuse this') return { refuse: true };
  if (last === 'take your time') return { wait: 8000, text: 'late' };
  if (last === 'think aloud') return { text: '<think>secret scratch work</think>The answer is 4.' };
  if (last === 'plan my budgets') {
    return { text: 'I would cap groceries and coffee, and drop the travel cap. budgetsListed=' + /MONTHLY BUDGETS the user has set/.test(system) + '\n\n```actions\n' + JSON.stringify([
      { type: 'set_budget', category: 'Groceries', amount: 250 },
      { type: 'set_budget', category: 'FOOD_AND_DRINK_COFFEE', amount: 30.5 },
      { type: 'remove_budget', category: 'TRAVEL_FLIGHTS' },
      { type: 'set_budget', category: 'INCOME_WAGES', amount: 100 },
      { type: 'set_budget', category: 'FOOD_AND_DRINK_GROCERIES', amount: -1 },
      { type: 'remove_budget', category: 'GENERAL_SERVICES_INSURANCE' }
    ]) + '\n```' };
  }
  if (last === 'fix it') {
    return { text: 'I would file the corner shop under groceries, move the coffee and drop the transfer.\n\n```actions\n' + JSON.stringify([
      { type: 'set_category', ids: [row('Corner Shop 77'), 't999'], category: 'Groceries' },
      { type: 'set_date', id: row('Tim Hortons'), date: '2026-12-01' },
      { type: 'delete', ids: [row('Transfer out')] },
      { type: 'set_category', ids: [row('Super C 1234')], category: 'NOT_A_CATEGORY' },
      { type: 'run_shell', command: 'rm -rf /' }
    ]) + '\n```' };
  }
  if (last === 'correct the coffee') {
    return { text: 'Renamed, and the amount put right.\n\n```actions\n' + JSON.stringify([
      { type: 'rename', id: row('Tim Hortons'), name: 'Coffee <i>run</i>' },
      { type: 'set_amount', id: row('Tim Hortons'), amount: 9.75 },
      { type: 'rename', id: row('Tim Hortons'), name: '  ' },
      { type: 'set_amount', id: row('Tim Hortons'), amount: 0 },
      { type: 'set_amount', id: 't999', amount: 5 }
    ]) + '\n```' };
  }
  if (last === 'always file the corner shop') {
    return { text: 'A rule for the corner shop.\n\n```actions\n' + JSON.stringify([
      { type: 'create_rule', text: ' corner   shop ', when: 'out', category: 'Groceries' },
      { type: 'create_rule', text: 'x', category: 'Groceries' },
      { type: 'create_rule', text: 'coffee', category: 'NOT_A_CATEGORY' }
    ]) + '\n```' };
  }
  if (last === 'make a hobbies category') {
    return { text: 'A category of your own for the craft shop.\n\n```actions\n' + JSON.stringify([
      { type: 'create_category', name: 'Hobbies', emoji: '🎨', group: 'Travel & Lifestyle' },
      { type: 'set_category', ids: [row('Dollarama 0044')], category: 'Hobbies' },
      { type: 'set_budget', category: 'Hobbies', amount: 40 },
      { type: 'create_category', name: 'Groceries', emoji: '🛒', group: 'food' },
      { type: 'create_category', name: 'Nowhere', group: 'not a group' }
    ]) + '\n```' };
  }
  return { text: 'ECHO {INFO} rows=' + (system.match(/^t\d+ \|/gm) || []).length +
    ' secret=' + /access-|test-secret|test-ai-key|…\d{4}/.test(whole) + ' view=' + view +
    ' history=' + (turns.length === 3 && turns[0].text === 'first question' && turns[1].role === 'assistant' && turns[1].text === 'first answer') };
}

module.exports = { answer };
