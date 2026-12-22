// The Accounts page: every bank, file and hand-kept account in one place. Each can be refreshed, renamed,
// reconnected or removed here, and this is also where a file is imported and the Plaid keys are kept.
(() => {
  'use strict';

  const app = window.brooklet;
  if (!app) return;
  const $ = id => document.getElementById(id);
  const esc = app.esc;
  const SOURCE = { plaid: 'Connected through Plaid', cli: 'Linked by the Plaid command-line tool', csv: 'Imported from a file', sample: 'Made-up sample data', manual: 'Transactions you typed in' };
  const COUNTRY = { US: 'United States', CA: 'Canada', GB: 'United Kingdom', IE: 'Ireland', FR: 'France', ES: 'Spain', NL: 'Netherlands', DE: 'Germany', IT: 'Italy', PL: 'Poland', DK: 'Denmark', NO: 'Norway', SE: 'Sweden', EE: 'Estonia', LT: 'Lithuania', LV: 'Latvia', PT: 'Portugal', BE: 'Belgium' };

  let view = null, flash = null;
  let csv = null;          // { file, name, text, report, busy } while a file is being imported
  let plaidForm = false;   // the Plaid keys form is open
  let renaming = null;     // the id of the account whose name is being typed
  let working = null;      // the id of the account being refreshed

  const say = (text, isError) => { flash = text ? { text: text, error: Boolean(isError) } : null; };
  const plural = (n, word) => app.comma(n) + ' ' + word + (n === 1 ? '' : 's');

  // ---------- the accounts ----------

  function bank(i) {
    const live = i.source === 'plaid' || i.source === 'cli', subs = i.accountList || [], count = i.transactions || 0, busy = working === i.id;
    const facts = [SOURCE[i.source] || '', plural(count, 'transaction'), live && i.lastSync ? 'refreshed ' + app.ago(i.lastSync) : '', i.addedAt ? 'added ' + app.day(app.localDay(i.addedAt)) : ''].filter(Boolean);
    const title = renaming === i.id
      ? '<form class="bank-rename" data-rename-form="' + esc(i.id) + '"><input type="text" id="renameBox" maxlength="60" value="' + esc(i.institution) + '" aria-label="Name for this account">' +
        '<button type="submit" class="btn tall primary">Save</button><button type="button" class="btn tall" data-rename-cancel>Cancel</button></form>'
      : '<strong>' + esc(i.institution) + '</strong>' + (i.bank && i.bank !== i.institution ? '<span class="bank-was">' + esc(i.bank) + '</span>' : '');
    const actions = [
      live ? '<button type="button" class="btn tall" data-refresh="' + esc(i.id) + '"' + (app.busy() ? ' disabled' : '') + '>' + (busy ? 'Refreshing…' : 'Refresh') + '</button>' : '',
      i.source === 'plaid' ? '<button type="button" class="btn tall' + (i.error ? ' primary' : '') + '" data-repair="' + esc(i.id) + '" title="Opens Plaid\'s page to sign in again, or to change which accounts you share">' + (i.error ? 'Reconnect' : 'Update') + '</button>' : '',
      i.source === 'csv' ? '<button type="button" class="btn tall" data-newer="' + esc(i.id) + '">Import a newer file</button>' : '',
      i.source !== 'sample' && i.source !== 'manual' && renaming !== i.id ? '<button type="button" class="btn tall" data-rename="' + esc(i.id) + '">Rename</button>' : '',
      '<button type="button" class="btn tall danger" data-remove="' + esc(i.id) + '" data-label="' + (i.source === 'plaid' ? 'Disconnect' : 'Remove') + '">' + (i.source === 'plaid' ? 'Disconnect' : 'Remove') + '</button>'
    ].join('');
    return '<div class="card bank' + (i.error ? ' bad' : '') + '">' +
      '<div class="bank-head"><i class="bank-dot' + (i.error ? ' bad' : live ? ' live' : '') + '" aria-hidden="true"></i><div class="bank-title">' + title +
        '<span class="bank-facts">' + esc(facts.join(' · ')) + '</span></div><div class="bank-actions">' + actions + '</div></div>' +
      (i.error ? '<p class="swarn" role="alert"><strong>Needs attention.</strong> ' + esc(i.error.message || 'Sign in again.') + (i.source === 'plaid' ? ' Press Reconnect to sign in on Plaid\'s page; your transactions and categories stay as they are.' : '') + '</p>' : '') +
      (subs.length ? '<ul class="bank-accts">' + subs.map(a => '<li><span>' + esc(a.name) + '</span>' + (a.mask ? '<em>··' + esc(a.mask) + '</em>' : '') + (a.type ? '<small>' + esc(a.type) + '</small>' : '') +
        '<button type="button" class="link" data-show="' + esc(subs.length > 1 ? 'a:' + a.id : 'i:' + i.id) + '">Show its transactions</button></li>').join('') + '</ul>' : '') +
      '</div>';
  }

  function page() {
    const d = app.data(), items = d.items, live = items.filter(i => i.source === 'plaid' || i.source === 'cli');
    let html = '<div class="apage-head"><p class="muted">' + (items.length
      ? plural(items.length, 'account') + ' · ' + plural(d.transactions.length, 'transaction') + '. Press an account in the sidebar to see only its money.'
      : 'Nothing here yet. Connect a bank, import a file, or open the sample to look around.') + '</p><div class="apage-actions">' +
      (live.length ? '<button type="button" class="btn tall" data-act="refresh-all"' + (app.busy() ? ' disabled' : '') + '>Refresh all</button>' : '') +
      '<button type="button" class="btn tall primary" data-act="add">Add an account</button></div></div>';
    html += items.map(bank).join('');

    // Plaid
    const p = view.plaid;
    html += '<div class="card scard"><h2>Plaid keys</h2><p class="muted">Banks are connected through <strong>Plaid</strong>, using Plaid keys of your own, so your bank data comes straight to this computer and to nobody else. ' +
      'Plaid\'s free Trial plan covers up to 10 bank connections in the US and Canada. <button type="button" class="link" data-act="guide">The setup guide</button> walks you through getting the keys.</p>';
    if (p.configured && !plaidForm) {
      html += '<div class="srow-actions left"><span class="good-text">Keys ' + (p.source === 'env' ? 'come from this computer\'s environment' : 'saved') + '</span><span class="muted">' + (p.env === 'sandbox' ? 'Test banks' : 'Real banks') + ' · ' + esc(p.countries.join(', ')) + '</span>' +
        '<button type="button" class="link" data-act="plaid-edit">Change</button>' + (p.source === 'settings' ? '<button type="button" class="link" data-act="plaid-forget">Forget keys</button>' : '') + '</div>';
    } else if (!p.configured && !plaidForm) {
      html += '<div class="srow-actions left"><button type="button" class="btn tall primary" data-act="guide">Set up with the guide</button><button type="button" class="link" data-act="plaid-edit">I already have my keys</button></div>';
    } else {
      html += '<form class="sform" id="plaidForm" autocomplete="off">' +
        '<label>Client ID <input type="password" id="plaidId" autocomplete="off" spellcheck="false" placeholder="' + (p.configured ? 'Saved. Paste a new one to replace it' : 'From your Plaid dashboard') + '"></label>' +
        '<label>Secret <input type="password" id="plaidSecret" autocomplete="off" spellcheck="false" placeholder="' + (p.configured ? 'Saved. Paste a new one to replace it' : 'The Production secret') + '"></label>' +
        '<label>Which banks <select id="plaidEnv"><option value="production"' + (p.env === 'production' ? ' selected' : '') + '>Real banks (Production)</option><option value="sandbox"' + (p.env === 'sandbox' ? ' selected' : '') + '>Test banks (Sandbox)</option></select></label>' +
        '<fieldset class="chips"><legend>Countries your banks are in</legend>' + p.allCountries.map(c => '<label class="pick"><input type="checkbox" name="country" value="' + c + '"' + (p.countries.indexOf(c) >= 0 ? ' checked' : '') + '> ' + esc(COUNTRY[c] || c) + '</label>').join('') + '</fieldset>' +
        '<div class="srow-actions left"><button type="submit" class="btn tall primary">Save keys</button>' + (plaidForm ? '<button type="button" class="link" data-act="plaid-cancel">Cancel</button>' : '') +
        '<span class="muted">Stored on this computer, in a file only your user account can read.</span></div></form>';
    }
    html += '</div>';

    // a file from the bank
    html += '<div class="card scard" id="csvCard"><h2>Import a file</h2><p class="muted">Most banks let you download your transactions as a CSV file from their website. Import one here, and import a newer one later to add to it: rows already here are skipped.</p>';
    html += csv ? csvPanel() : '<div class="srow-actions left"><button type="button" class="btn tall" data-act="csv-pick">Choose a CSV file…</button></div>';
    html += '</div>';

    if (!d.sample) html += '<div class="card scard"><h2>Sample data</h2><p class="muted">A made-up household with four months of transactions, for trying the app out. It is added like any other account and removed the same way.</p><div class="srow-actions left"><button type="button" class="btn tall" data-act="sample-on">Add the sample data</button></div></div>';
    return html;
  }

  function csvPanel() {
    const r = csv.report;
    if (!r) return '<p class="muted">Reading ' + esc(csv.file) + '…</p>';
    const o = r.options, col = (key, label, optional) =>
      '<label>' + label + ' <select data-csv-col="' + key + '">' + (optional ? '<option value="-1">None</option>' : '') +
      r.headers.map((h, i) => '<option value="' + i + '"' + (o.columns[key] === i ? ' selected' : '') + '>' + esc(h || 'Column ' + (i + 1)) + '</option>').join('') + '</select></label>';
    const twoCols = o.columns.amount < 0;
    return '<div class="csv">' +
      '<label class="wide">Name this account <input type="text" id="csvName" maxlength="60" value="' + esc(csv.name) + '"></label>' +
      '<div class="csv-grid">' + col('date', 'Date') + col('description', 'Description') +
        (twoCols ? col('debit', 'Money out', true) + col('credit', 'Money in', true) : col('amount', 'Amount')) + '</div>' +
      '<div class="csv-opts">' +
        '<label class="pick"><input type="checkbox" data-csv-opt="twoCols"' + (twoCols ? ' checked' : '') + '> Money in and out are in separate columns</label>' +
        (twoCols ? '' : '<label class="pick"><input type="checkbox" data-csv-opt="flip"' + (o.flip ? ' checked' : '') + '> Spending is shown as positive numbers in this file</label>') +
        '<label class="pick"><input type="checkbox" data-csv-opt="dayFirst"' + (o.dayFirst ? ' checked' : '') + '> Dates are written day first (31/12/2026)</label>' +
        '<label class="pick"><input type="checkbox" data-csv-opt="header"' + (o.header ? ' checked' : '') + '> The first row is a heading</label>' +
      '</div>' +
      (r.unsure ? '<p class="swarn">Every date in this file could be read day-first or month-first. Check the dates below are right.</p>' : '') +
      (r.preview.length
        ? '<table class="csv-table"><thead><tr><th>Date</th><th>Description</th><th class="num">Amount</th></tr></thead><tbody>' +
          r.preview.map(t => '<tr><td>' + esc(t.date) + '</td><td>' + esc(t.name) + '</td><td class="num ' + (t.amount > 0 ? 'in' : '') + '">' + (t.amount > 0 ? '+' : '−') + app.money(t.amount) + '</td></tr>').join('') + '</tbody></table>'
        : '<p class="swarn">No transactions could be read with these columns. Pick the columns that hold the date, the description and the amount.</p>') +
      '<p class="muted">' + r.read + ' transactions read' + (r.duplicates ? ', ' + r.duplicates + ' already here' : '') + (r.skipped ? ', ' + r.skipped + (r.skipped === 1 ? ' row' : ' rows') + ' skipped (no date or amount)' : '') + '. Money out is shown with a minus sign.</p>' +
      '<div class="srow-actions left"><button type="button" class="btn tall primary" data-act="csv-import"' + (r.fresh && !csv.busy ? '' : ' disabled') + '>' + (csv.busy ? 'Importing…' : 'Import ' + r.fresh + (r.fresh === 1 ? ' transaction' : ' transactions')) + '</button>' +
      '<button type="button" class="link" data-act="csv-cancel">Cancel</button></div></div>';
  }

  async function csvPreview(options) {
    try {
      csv.report = await app.api('/api/import/csv', { text: csv.text, account: csv.name, options: options });
      if (!csv.name) csv.name = csv.report.account;
    } catch (e) { say(e.message, true); csv = null; }
    paint();
  }

  // ---------- painting ----------

  // `quiet` is a repaint nobody asked for (new data, a refresh ending): half-typed text stays as it is.
  function paint(quiet) {
    if ($('accountsPage').hidden || !view || !app.data()) return;
    const back = app.typing($('aBody'), quiet === true);
    $('aBody').innerHTML = (flash ? '<div class="notice' + (flash.error ? ' error' : '') + '" role="status"><div class="notice-body">' + esc(flash.text) + '</div></div>' : '') + page();
    back();
    flash = null;
  }
  const repaint = () => paint(true);

  async function open() {
    try { view = await app.api('/api/settings'); } catch (e) { say(e.message, true); }
    paint();
  }

  const readFile = file => new Promise((resolve, reject) => { const r = new FileReader(); r.onload = () => resolve(String(r.result)); r.onerror = () => reject(new Error('That file could not be read.')); r.readAsText(file); });
  let csvFor = null; // the name a newer file should be imported under, when one was asked for from an account's own row

  // ---------- events ----------

  $('aBody').addEventListener('click', async e => {
    const el = e.target.closest('[data-act], [data-remove], [data-repair], [data-refresh], [data-rename], [data-rename-cancel], [data-newer], [data-show]');
    if (!el || el.disabled) return;
    if (el.hasAttribute('data-show')) return app.pickAccount(el.getAttribute('data-show'));
    if (el.hasAttribute('data-repair')) return app.connect(el.getAttribute('data-repair'));
    if (el.hasAttribute('data-rename')) { renaming = el.getAttribute('data-rename'); paint(); const box = $('renameBox'); if (box) { box.focus(); box.select(); } return; }
    if (el.hasAttribute('data-rename-cancel')) { renaming = null; return paint(); }
    if (el.hasAttribute('data-newer')) {
      const item = app.data().items.find(i => i.id === el.getAttribute('data-newer'));
      csvFor = item ? item.bank || item.institution : null;
      return $('csvFile').click();
    }
    if (el.hasAttribute('data-refresh')) {
      working = el.getAttribute('data-refresh'); paint();
      await app.sync(false, working);
      working = null;
      return paint();
    }
    if (el.hasAttribute('data-remove')) {
      // Two presses, so one slip does not remove an account.
      if (el.getAttribute('data-armed') !== 'yes') {
        el.setAttribute('data-armed', 'yes'); el.textContent = 'Really ' + el.getAttribute('data-label').toLowerCase() + '?';
        setTimeout(() => { if (el.isConnected) { el.removeAttribute('data-armed'); el.textContent = el.getAttribute('data-label'); } }, 5000);
        return;
      }
      try {
        const r = await app.api('/api/disconnect', { item: el.getAttribute('data-remove') });
        await app.reload();
        say(r.warning || (r.kept ? 'Removed from the app. The bank link itself is still kept by the Plaid command-line tool, and is offered again under Add an account.' : 'Removed, along with its transactions.'), Boolean(r.warning));
      } catch (err) { say(err.message, true); }
      return paint();
    }
    const act = el.getAttribute('data-act');
    try {
      if (act === 'add') return app.goto('setup');
      if (act === 'guide') return app.goto('setup', 'bank');
      if (act === 'refresh-all') { paint(); await app.sync(false); return paint(); }
      if (act === 'plaid-edit') { plaidForm = true; return paint(); }
      if (act === 'plaid-cancel') { plaidForm = false; return paint(); }
      if (act === 'plaid-forget') {
        if (!(await app.ask('Forget your Plaid keys on this computer? Banks already connected stop refreshing until you add keys again.', 'Forget keys'))) return;
        view = await app.api('/api/settings', { plaid: { forget: true } });
        await app.reload();
        say('Plaid keys removed from this computer.');
        return paint();
      }
      if (act === 'csv-pick') { csvFor = null; return $('csvFile').click(); }
      if (act === 'csv-cancel') { csv = null; return paint(); }
      if (act === 'csv-import') {
        csv.busy = true; paint();
        const r = await app.api('/api/import/csv', { text: csv.text, account: csv.name, options: csv.report.options, commit: true });
        csv = null;
        await app.reload();
        const next = app.nextQuestion(); // what the setup guide has not asked yet: AI, then budgets, each once
        if (next) return app.goto('setup', next);
        app.goto('flow');
        return app.notice('Imported ' + r.imported + (r.imported === 1 ? ' transaction' : ' transactions') + ' into ' + esc(r.account) + '.' + (app.data().ai.available ? ' The AI is filing the ones without a category.' : ' Click any category in the list to change it; your choice is remembered for that merchant.'));
      }
      if (act === 'sample-on') { app.goto('flow'); return app.useSample(true); }
    } catch (err) { if (csv) csv.busy = false; say(err.message, true); paint(); }
  });

  $('aBody').addEventListener('submit', async e => {
    e.preventDefault();
    try {
      if (e.target.hasAttribute('data-rename-form')) {
        const r = await app.api('/api/item/rename', { item: e.target.getAttribute('data-rename-form'), name: $('renameBox').value });
        renaming = null;
        await app.reload();
        say('Now called ' + r.name + '.');
      } else if (e.target.id === 'plaidForm') {
        const body = { env: $('plaidEnv').value, countries: Array.prototype.map.call(e.target.querySelectorAll('[name=country]:checked'), b => b.value) };
        const id = $('plaidId').value.trim(), secret = $('plaidSecret').value.trim();
        if (id || secret || !view.plaid.configured) { body.clientId = id; body.secret = secret; }
        view = await app.api('/api/settings', { plaid: body });
        // Ask Plaid straight away, so a wrong key is found now and not at the bank's sign-in page.
        let note = 'Saved, and Plaid accepted the keys.', bad = false;
        try { await app.api('/api/plaid/check', {}); } catch (err) { note = 'Saved, but ' + err.message.charAt(0).toLowerCase() + err.message.slice(1); bad = true; }
        plaidForm = bad;
        await app.reload();
        say(note, bad);
      }
    } catch (err) { say(err.message, true); }
    paint();
  });

  $('aBody').addEventListener('change', async e => {
    const t = e.target;
    try {
      if (t.id === 'csvName') { csv.name = t.value.trim(); return; }
      if (csv && csv.report && (t.hasAttribute('data-csv-col') || t.hasAttribute('data-csv-opt'))) {
        const o = JSON.parse(JSON.stringify(csv.report.options));
        if (t.hasAttribute('data-csv-col')) o.columns[t.getAttribute('data-csv-col')] = Number(t.value);
        else if (t.getAttribute('data-csv-opt') === 'twoCols') {
          if (t.checked) { o.columns.amount = -1; } else { o.columns.debit = -1; o.columns.credit = -1; o.columns.amount = Math.max(0, csv.report.options.columns.debit); }
        } else o[t.getAttribute('data-csv-opt')] = t.checked;
        return csvPreview(o);
      }
    } catch (err) { say(err.message, true); paint(); }
  });
  $('aBody').addEventListener('keydown', e => { if (e.key === 'Escape' && renaming) { renaming = null; paint(); } });

  $('csvFile').addEventListener('change', async () => {
    const file = $('csvFile').files[0];
    $('csvFile').value = '';
    if (!file) return;
    if (app.page() !== 'accounts') app.goto('accounts');
    if (file.size > 30 * 1024 * 1024) { say('That file is larger than 30 MB. Export a shorter period and import it in parts.', true); return paint(); }
    csv = { file: file.name, name: csvFor || file.name.replace(/\.[A-Za-z0-9]+$/, '').replace(/[_-]+/g, ' ').trim().slice(0, 60), text: '', report: null, busy: false };
    csvFor = null;
    paint();
    try { csv.text = await readFile(file); await csvPreview(undefined); }
    catch (e) { csv = null; say(e.message, true); paint(); }
    const card = $('csvCard');
    if (card) card.scrollIntoView({ block: 'nearest' });
  });

  window.addEventListener('brooklet-page', e => { if (e.detail && e.detail.page === 'accounts') open(); });
  // "Import a file" from the setup guide: straight to the file chooser.
  window.addEventListener('brooklet-import', () => { csvFor = null; setTimeout(() => $('csvFile').click(), 50); });
  window.addEventListener('brooklet-data', repaint);
  window.addEventListener('brooklet-busy', repaint); // the Refresh buttons are off while a refresh runs
  app.ready.then(() => { if (!$('accountsPage').hidden) open(); });
})();
