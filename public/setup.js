// The setup guide: what a new person sees first, and where "Add an account" leads afterwards. It offers
// the three ways to get transactions in and, for a bank, walks through getting Plaid keys step by step:
// make a Plaid account, paste the two keys (checked with Plaid on the spot), connect a bank, add more.
(() => {
  'use strict';

  const app = window.brooklet;
  if (!app) return;
  const $ = id => document.getElementById(id);
  const esc = app.esc, root = $('setup');
  const SIGNUP = 'https://dashboard.plaid.com/signup', TRIAL = 'https://dashboard.plaid.com/trial-plan', KEYS = 'https://dashboard.plaid.com/developers/keys';
  const COUNTRY = { US: 'United States', CA: 'Canada', GB: 'United Kingdom', IE: 'Ireland', FR: 'France', ES: 'Spain', NL: 'Netherlands', DE: 'Germany', IT: 'Italy', PL: 'Poland', DK: 'Denmark', NO: 'Norway', SE: 'Sweden', EE: 'Estonia', LT: 'Lithuania', LV: 'Latvia', PT: 'Portugal', BE: 'Belgium' };
  const STEPS = ['Get a free Plaid account', 'Paste your two keys', 'Connect your bank', 'All set'];

  // view: 'choose' (the three ways) or 'bank' (the steps). check: how the last key check went.
  // link: how the connection in progress is going, as app.connect reports it.
  const st = { view: 'choose', step: 1, env: 'production', id: '', secret: '', show: false, countries: ['US'], all: Object.keys(COUNTRY), more: false, busy: false, check: null, link: null };

  const out = (href, text, cls) => '<a class="' + (cls || 'btn tall') + '" href="' + esc(href) + '" target="_blank" rel="noopener">' + esc(text) + ' <span aria-hidden="true">↗</span></a>';
  const ICON = {
    bank: '<svg aria-hidden="true" width="28" height="28" viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 11l10-6 10 6"/><path d="M6 11v9M11 11v9M17 11v9M22 11v9"/><path d="M4 23h20"/></svg>',
    file: '<svg aria-hidden="true" width="28" height="28" viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M8 4h8l5 5v15H8z"/><path d="M16 4v5h5"/><path d="M11 15h7M11 19h7"/></svg>',
    look: '<svg aria-hidden="true" width="28" height="28" viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 14s4-7 11-7 11 7 11 7-4 7-11 7S3 14 3 14z"/><circle cx="14" cy="14" r="3.2"/></svg>',
    tick: '<svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7.5l2.8 2.8L11 4.5"/></svg>'
  };
  const banks = () => app.data().items.filter(i => i.source === 'plaid' || i.source === 'cli');
  const plural = (n, word) => app.comma(n) + ' ' + word + (n === 1 ? '' : 's');

  // ---------- the three ways ----------

  function choose() {
    const d = app.data(), empty = d.mode !== 'live', ready = d.plaid.configured, mine = d.items.some(i => i.source !== 'sample');
    return '<div class="setup-hero">' +
      (empty
        ? '<h2>See where your money goes</h2><p>' + esc(d.app.name) + ' draws your income and spending as one picture, keeps budgets, and answers questions about it. Everything stays on this computer. Pick how you want to start: you can add the others later.</p>'
        : '<h2>Add an account</h2><p>Add another bank, another file, or try the sample. Each account shows up in the sidebar, and you can look at one at a time or all together.</p>') +
      '</div><div class="ways">' +
      '<button type="button" class="way lead" data-way="bank"><span class="way-icon">' + ICON.bank + '</span><em class="tag accent">' + (ready ? 'Keys saved' : 'Recommended') + '</em>' +
        '<strong>' + (banks().length ? 'Connect another bank' : 'Connect my bank') + '</strong>' +
        '<span>' + (ready ? 'Your Plaid keys are saved, so this takes about a minute: choose the bank and sign in on Plaid\'s page.' : 'New transactions arrive by themselves. It uses free Plaid keys of your own, and this guide walks you through getting them. About ten minutes, once.') + '</span>' +
        '<b class="way-go">' + (ready ? 'Connect' : 'Start the guide') + ' →</b></button>' +
      '<button type="button" class="way" data-way="csv"><span class="way-icon">' + ICON.file + '</span><strong>Import a file</strong>' +
        '<span>A CSV file downloaded from your bank\'s website. Nothing to sign up for; import a newer file whenever you want to catch up.</span><b class="way-go">Choose a file →</b></button>' +
      (mine ? '' : '<button type="button" class="way" data-way="sample"><span class="way-icon">' + ICON.look + '</span><strong>' + (d.sample ? 'Keep looking around' : 'Look around first') + '</strong>' +
        '<span>A made-up household with four months of transactions, so you can try everything before adding anything of your own.</span><b class="way-go">' + (d.sample ? 'Back to the sample' : 'Open the sample') + ' →</b></button>') +
      '</div><ul class="promises">' +
      '<li><strong>Yours alone.</strong> No account with us, no server of ours. Your data is a folder on this computer.</li>' +
      '<li><strong>Your own keys.</strong> Bank data travels from Plaid straight to this computer, to nobody in between.</li>' +
      '<li><strong>AI if you want it.</strong> Optional, with the provider you choose, including models that run on this computer.</li></ul>';
  }

  // ---------- connecting a bank, step by step ----------

  function rail() {
    return '<ol class="guide-steps" aria-label="Steps">' + STEPS.map((name, i) => {
      const n = i + 1, state = n < st.step ? 'done' : n === st.step ? 'now' : 'todo';
      const inner = '<i>' + (state === 'done' ? ICON.tick : n) + '</i><span>' + esc(name) + '</span>';
      // A step already passed can be gone back to; the ones ahead open by finishing the one before.
      return '<li class="' + state + '"' + (state === 'now' ? ' aria-current="step"' : '') + '>' + (state === 'done' && n < 4 ? '<button type="button" data-step="' + n + '">' + inner + '</button>' : '<div>' + inner + '</div>') + '</li>';
    }).join('') + '</ol>';
  }

  function step1() {
    return '<h2 tabindex="-1">Get a free Plaid account</h2>' +
      '<p class="lead">Plaid is the service most finance apps use to read bank accounts. The difference here is that you use <strong>your own</strong> Plaid account, so your transactions travel from Plaid straight to this computer. Nobody sits in between, not even us.</p>' +
      '<ol class="todo">' +
        '<li><div><strong>Create the account.</strong> Sign up with your email address and confirm it. The form is written for software developers; fill it in as yourself.</div>' + out(SIGNUP, 'Open Plaid\'s sign-up page') + '</li>' +
        '<li><div><strong>Start the free Trial plan.</strong> It gives you real bank data for up to 10 bank connections, at no cost. Plaid offers it to new accounts in the US and Canada.</div>' + out(TRIAL, 'Open the Trial plan page') + '</li>' +
      '</ol>' +
      '<details class="aside"><summary>Not in the US or Canada, or just want to try it?</summary><p>Skip the Trial plan and use Plaid\'s <strong>test banks</strong> instead: pretend banks with made-up transactions, free for every Plaid account. Choose “Test banks” on the next step. For real banks outside the US and Canada, Plaid needs a paid plan, so importing a file may suit you better.</p></details>' +
      '<details class="aside"><summary>Would rather not sign up for anything?</summary><p>That works too. Download your transactions from your bank\'s website as a CSV file and <button type="button" class="link" data-way="csv">import the file</button> instead.</p></details>' +
      '<div class="guide-actions"><button type="button" class="link" data-back>Back</button><button type="button" class="btn tall primary" data-next="2">I have a Plaid account →</button></div>';
  }

  function step2() {
    const d = app.data(), saved = d.plaid.configured, sandbox = st.env === 'sandbox';
    const shown = st.more ? st.all : ['US', 'CA'].concat(st.countries.filter(c => c !== 'US' && c !== 'CA'));
    return '<h2 tabindex="-1">Paste your two keys</h2>' +
      '<p class="lead">Plaid gives every account a <strong>client ID</strong> and a <strong>secret</strong>. Copy both from your Keys page and paste them here.</p>' +
      '<div class="keys-row">' + out(KEYS, 'Open my Keys page') +
        '<div class="sketch" aria-hidden="true"><div class="sketch-title">Roughly what the Keys page shows</div>' +
          '<div class="sketch-line pick1"><span>client_id</span><code>64f0••••••••••••c21a</code><em>1</em></div>' +
          '<div class="sketch-head">Secrets</div>' +
          '<div class="sketch-line' + (sandbox ? ' pick2' : '') + '"><span>Sandbox</span><code>••••••••••••••••</code>' + (sandbox ? '<em>2</em>' : '') + '</div>' +
          '<div class="sketch-line' + (sandbox ? '' : ' pick2') + '"><span>Production</span><code>••••••••••••••••</code>' + (sandbox ? '' : '<em>2</em>') + '</div></div></div>' +
      '<form class="sform guide-form" id="keysForm" autocomplete="off">' +
        '<div class="seg env" role="group" aria-label="Which banks">' +
          '<button type="button" data-env="production" aria-pressed="' + !sandbox + '">Real banks</button>' +
          '<button type="button" data-env="sandbox" aria-pressed="' + sandbox + '">Test banks</button></div>' +
        '<p class="muted small">' + (sandbox
          ? 'Plaid\'s Sandbox: pretend banks and made-up transactions. Paste the <strong>Sandbox</strong> secret.'
          : 'Your own banks, through the Trial plan or a paid one. Paste the <strong>Production</strong> secret.') + '</p>' +
        '<label><span><b class="step-num">1</b> Client ID</span><input type="text" id="keyId" autocomplete="off" spellcheck="false" autocapitalize="off" value="' + esc(st.id) + '" placeholder="' + (saved ? 'Saved. Paste a new one to replace it' : 'Paste the client_id') + '"></label>' +
        '<label><span><b class="step-num">2</b> ' + (sandbox ? 'Sandbox' : 'Production') + ' secret</span><span class="with-btn"><input type="' + (st.show ? 'text' : 'password') + '" id="keySecret" autocomplete="off" spellcheck="false" autocapitalize="off" value="' + esc(st.secret) + '" placeholder="' + (saved ? 'Saved. Paste a new one to replace it' : 'Paste the secret') + '">' +
          '<button type="button" class="btn tall" data-show aria-pressed="' + st.show + '">' + (st.show ? 'Hide' : 'Show') + '</button></span></label>' +
        '<fieldset class="chips"><legend>Where your banks are</legend>' + shown.map(c => '<label class="pick"><input type="checkbox" name="country" value="' + c + '"' + (st.countries.indexOf(c) >= 0 ? ' checked' : '') + '> ' + esc(COUNTRY[c] || c) + '</label>').join('') +
          (st.more ? '' : '<button type="button" class="link" data-more>More countries…</button>') + '</fieldset>' +
        (st.check && st.check.error ? '<p class="swarn" role="alert">' + esc(st.check.error) + '</p>' : '') +
        '<div class="guide-actions"><button type="button" class="link" data-step="1">Back</button>' +
          (saved && !st.id && !st.secret ? '<button type="button" class="link" data-next="3">Keep the saved keys →</button>' : '') +
          '<button type="submit" class="btn tall primary"' + (st.busy ? ' disabled' : '') + '>' + (st.busy ? 'Checking with Plaid…' : 'Check and save') + '</button></div>' +
        '<p class="muted small">The keys are kept on this computer, in a file only your user account can read. They are sent to Plaid and nowhere else, and are never shown again.</p>' +
      '</form>';
  }

  function linkStatus() {
    const l = st.link;
    if (!l) return '';
    const spin = '<i class="spin" aria-hidden="true"></i>';
    if (l.stage === 'starting') return '<p class="status">' + spin + 'Asking Plaid for a page to open…</p>';
    if (l.stage === 'found') return '<p class="status">' + spin + 'Found a bank link already set up on this computer. Fetching your transactions…</p>';
    if (l.stage === 'waiting') return '<div class="status wait">' + spin + '<div><strong>Waiting for you on Plaid\'s page.</strong><span>' +
      (l.opened ? 'It opened in your browser. ' : 'Your browser did not let it open by itself. ') + 'Choose your bank and sign in there; this page carries on by itself when you are done.</span>' +
      '<span class="status-links">' + out(l.url, l.opened ? 'Open the page again' : 'Open Plaid\'s page', 'link') + '<button type="button" class="link" data-cancel>Cancel</button></span></div></div>';
    if (l.stage === 'connected') return '<p class="status good">' + spin + 'Connected ' + esc(l.banks.join(', ') || 'your bank') + '. Fetching your transactions…</p>';
    if (l.stage === 'settling') return '<p class="status good">' + spin + 'Connected. Waiting for your bank to send transactions…</p>';
    if (l.stage === 'cancelled') return '<p class="status">Nothing was connected. Press the button to try again.</p>';
    if (l.stage === 'timeout') return '<p class="status">That took too long, so the attempt was dropped. Press the button to start again.</p>';
    if (l.stage === 'error') return '<p class="swarn" role="alert">' + esc(advice(l)) + '</p>';
    return '';
  }

  function step3() {
    const sandbox = app.data().plaid.env === 'sandbox', l = st.link, going = l && ['starting', 'found', 'waiting', 'connected', 'settling'].indexOf(l.stage) >= 0;
    return '<h2 tabindex="-1">Connect your bank</h2>' +
      '<p class="lead">Plaid\'s own page opens in your web browser. Choose your bank and sign in there: ' + esc(app.data().app.name) + ' never sees your bank password. Then come back here.</p>' +
      (sandbox ? '<p class="hint">You are using test banks. On Plaid\'s page pick any bank and sign in with the user name <code>user_good</code> and the password <code>pass_good</code>.</p>' : '') +
      '<div class="guide-actions start"><button type="button" class="btn tall primary big" data-connect' + (going ? ' disabled' : '') + '>' + (banks().length ? 'Connect another bank' : 'Connect a bank') + '</button></div>' +
      '<div aria-live="polite">' + linkStatus() + '</div>' +
      '<details class="aside"><summary>Plaid shows an error, or my bank is not there</summary><ul class="plain">' +
        '<li><strong>“Access” or “environment” errors.</strong> Real banks need the free Trial plan (or a paid plan) to be active on your Plaid account. Start it from step 1, then try again.</li>' +
        '<li><strong>Plaid asks for a use case.</strong> For banks in the US and Canada, Plaid wants newer accounts to pick a use case description once, in its dashboard under Customize &gt; Link.</li>' +
        '<li><strong>My bank is missing.</strong> Plaid decides which banks each plan can reach. Most large US and Canadian banks are there; if yours is not, importing a file always works.</li>' +
        '<li><strong>The page says it expired.</strong> Plaid\'s page stays open for about half an hour. Press the button above for a fresh one.</li></ul></details>' +
      '<div class="guide-actions"><button type="button" class="link" data-step="2">Back to the keys</button>' + (banks().length && !going ? '<button type="button" class="link" data-next="4">Skip →</button>' : '') + '</div>';
  }

  function step4() {
    const d = app.data(), list = banks(), trial = d.plaid.env !== 'sandbox';
    return '<h2 tabindex="-1">All set</h2>' +
      '<p class="lead">' + (list.length === 1 ? 'Your bank is connected.' : 'Your banks are connected.') + ' New transactions arrive by themselves whenever the app is open, and older history can keep arriving for a few minutes.</p>' +
      '<ul class="bank-list">' + list.map(i => '<li><i>' + ICON.tick + '</i><div><strong>' + esc(i.institution) + '</strong><span>' + plural(i.accounts, 'account') + ' · ' + plural(i.transactions || 0, 'transaction') + ' so far</span></div></li>').join('') + '</ul>' +
      '<div class="guide-actions start"><button type="button" class="btn tall primary big" data-finish>See my money →</button><button type="button" class="btn tall big" data-again>Add another bank</button></div>' +
      (trial ? '<p class="muted small">On Plaid\'s Trial plan each bank you connect uses one of your 10 connections, and removing a bank does not give it back. If a sign-in expires later, use Reconnect on the Accounts page instead of removing the bank.</p>' : '') +
      '<p class="muted small">Next, if you like: <button type="button" class="link" data-go-ai>set up the AI assistant</button>, or <button type="button" class="link" data-go-budgets>set a few budgets</button>.</p>';
  }

  // Plaid's own short codes, put in words a person can act on.
  function advice(e) {
    if (e.code === 'UNAUTHORIZED_ENVIRONMENT') return 'Plaid says this account cannot use real banks yet. Start the free Trial plan in Plaid\'s dashboard (step 1) and check again, or choose “Test banks” to try things out first.';
    if (e.code === 'NETWORK') return e.message + ' Check your internet connection and try again.';
    if (e.code === 'NO_HOSTED_LINK' || e.code === 'INVALID_FIELD') return e.message + ' In Plaid\'s dashboard, check that the Trial plan is active and that a use case is chosen under Customize > Link.';
    return e.message || 'Something went wrong. Try again.';
  }

  // ---------- painting ----------

  function paint(focus) {
    if (root.hidden || !app.data()) return;
    const keepId = !focus && document.activeElement && root.contains(document.activeElement) ? document.activeElement.id : '';
    root.innerHTML = st.view === 'choose' ? choose()
      : '<div class="guide">' + rail() + '<div class="card guide-card">' + [step1, step2, step3, step4][st.step - 1]() + '</div></div>';
    if (focus) { const h = root.querySelector('h2[tabindex]'); if (h) h.focus({ preventScroll: true }); }
    else if (keepId && $(keepId)) $(keepId).focus();
  }

  function go(step) {
    st.step = Math.max(1, Math.min(4, step));
    if (st.step !== 2) { st.check = null; }
    if (st.step !== 3) st.link = null;
    paint(true);
    window.scrollTo(0, 0);
  }

  // Opens the bank steps at the first one still to do.
  async function startBank() {
    st.view = 'bank'; st.check = null; st.link = null; st.id = ''; st.secret = ''; st.show = false; st.more = false;
    const d = app.data();
    st.env = d.plaid.env || 'production';
    st.step = d.plaid.configured ? 3 : 1;
    if (app.page() !== 'setup') return app.goto('setup', 'bank'); // stays on the guide once the first bank makes the app non-empty
    paint(true);
    try {
      const view = await app.api('/api/settings');
      st.countries = view.plaid.countries.slice(); st.all = view.plaid.allCountries.slice();
      st.more = st.countries.some(c => c !== 'US' && c !== 'CA');
      if (st.step === 2) paint();
    } catch (e) { /* the defaults will do */ }
  }

  async function saveKeys() {
    const id = st.id.trim(), secret = st.secret.trim();
    if (!st.countries.length) { st.check = { error: 'Pick at least one country.' }; return paint(); }
    const body = { env: st.env, countries: st.countries };
    if (id || secret || !app.data().plaid.configured) { body.clientId = id; body.secret = secret; }
    st.busy = true; st.check = null; paint();
    let ok = false;
    try {
      await app.api('/api/settings', { plaid: body });
      await app.api('/api/plaid/check', {});
      ok = true;
    } catch (e) { st.check = { error: advice(e) }; }
    st.busy = false;
    if (ok) { st.id = ''; st.secret = ''; st.show = false; }
    try { await app.reload(); } catch (e) { /* the page says so itself */ }
    if (ok) go(3); else paint();
  }

  function heard(stage, info) {
    st.link = Object.assign({ stage: stage }, info);
    if (stage === 'loaded' || (stage === 'connected' && info.repaired)) return go(4);
    if (st.view === 'bank' && st.step === 3) paint();
  }

  function leave() { app.cancelLink(); st.view = 'choose'; st.link = null; st.check = null; st.id = ''; st.secret = ''; }

  // ---------- events ----------

  root.addEventListener('click', async e => {
    const el = e.target.closest('[data-way], [data-step], [data-next], [data-back], [data-env], [data-show], [data-more], [data-connect], [data-cancel], [data-finish], [data-again], [data-go-ai], [data-go-budgets]');
    if (!el || el.disabled) return;
    if (el.hasAttribute('data-way')) {
      const way = el.getAttribute('data-way');
      if (way === 'bank') return startBank();
      leave();
      if (way === 'sample') { if (app.data().sample) return app.goto('flow'); if (app.page() !== 'flow') app.goto('flow'); return app.useSample(true); }
      app.goto('accounts');
      return window.dispatchEvent(new Event('brooklet-import'));
    }
    if (el.hasAttribute('data-back')) { leave(); return paint(true); }
    if (el.hasAttribute('data-step')) { app.cancelLink(); return go(Number(el.getAttribute('data-step'))); }
    if (el.hasAttribute('data-next')) return go(Number(el.getAttribute('data-next')));
    if (el.hasAttribute('data-env')) { st.env = el.getAttribute('data-env'); st.check = null; return paint(); }
    if (el.hasAttribute('data-show')) { st.show = !st.show; return paint(); }
    if (el.hasAttribute('data-more')) { st.more = true; return paint(); }
    if (el.hasAttribute('data-connect')) { st.link = { stage: 'starting' }; paint(); return app.connect(null, heard); }
    if (el.hasAttribute('data-cancel')) { app.cancelLink(); st.link = { stage: 'cancelled' }; return paint(); }
    if (el.hasAttribute('data-again')) return go(3);
    // Leaving the guide for good: the app remembers it has been through, and the dashboard takes over.
    leave();
    app.api('/api/settings', { welcomed: true }).catch(() => {});
    if (el.hasAttribute('data-go-ai')) return app.goto('settings', 'ai');
    app.goto(el.hasAttribute('data-go-budgets') ? 'budgets' : 'flow');
  });

  root.addEventListener('input', e => {
    if (e.target.id === 'keyId') st.id = e.target.value;
    else if (e.target.id === 'keySecret') st.secret = e.target.value;
  });
  root.addEventListener('change', e => {
    if (e.target.name !== 'country') return;
    st.countries = Array.prototype.map.call(root.querySelectorAll('[name=country]:checked'), b => b.value);
  });
  root.addEventListener('submit', e => { e.preventDefault(); if (e.target.id === 'keysForm' && !st.busy) saveKeys(); });

  window.addEventListener('brooklet-page', e => {
    const d = e.detail || {};
    if (d.page !== 'setup') { if (st.view === 'bank' && !st.link) leave(); return; }
    if (d.part === 'bank') return startBank();
    if (st.view !== 'bank') paint(true);
    else paint();
  });
  // Anything that changes the data (a sync, an import, the sample) may change what the guide should say.
  window.addEventListener('brooklet-data', () => paint());
  app.ready.then(() => paint());
})();
