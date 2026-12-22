// What a new person sees first, and where "Add an account" leads afterwards.
// While the app is empty this takes the whole window: a welcome (what the app does, with a picture of a
// made-up month), then the ways to get transactions in, then, for a bank, the guide to getting Plaid keys
// step by step: make a Plaid account, paste the two keys (checked with Plaid on the spot), connect a bank.
// Whichever way the first transactions came in, two questions follow, each asked once and each easy to
// skip: whether to use AI, and whose; then monthly budgets, filled in by the AI or by hand.
// Once there is an account, the same choices sit inside the app as "Add an account".
(() => {
  'use strict';

  const app = window.brooklet;
  if (!app) return;
  const $ = id => document.getElementById(id);
  const esc = app.esc, root = $('setup');
  const SIGNUP = 'https://dashboard.plaid.com/signup', TRIAL = 'https://dashboard.plaid.com/trial-plan', KEYS = 'https://dashboard.plaid.com/developers/keys';
  const COUNTRY = { US: 'United States', CA: 'Canada', GB: 'United Kingdom', IE: 'Ireland', FR: 'France', ES: 'Spain', NL: 'Netherlands', DE: 'Germany', IT: 'Italy', PL: 'Poland', DK: 'Denmark', NO: 'Norway', SE: 'Sweden', EE: 'Estonia', LT: 'Lithuania', LV: 'Latvia', PT: 'Portugal', BE: 'Belgium' };
  const STEPS = ['Get a free Plaid account', 'Paste your two keys', 'Connect your bank', 'Set up AI, if you like', 'Set budgets, if you like', 'All set'];
  const AI = 4, BUDGETS = 5, DONE = 6; // the last three steps, by number
  // The steps after connecting a bank are there only where they have not been asked before.
  const inRun = n => (n === AI ? st.withAi : n === BUDGETS ? st.withBudgets : true);
  const after = n => { do { n++; } while (!inRun(n)); return n; };
  const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];

  // view: 'hello' (the welcome), 'choose' (the ways in), 'bank' (the steps), or 'ai' and 'budgets' (one
  // question by itself, after a file or another way in). withAi, withBudgets: this run of the steps asks them.
  // before: there were accounts already when the page opened. check: how the last key check went. link: how the connection in progress is going, as app.connect reports it. tool: the same
  // for a bank link the Plaid command-line tool holds, as app.useTool reports it.
  const st = { view: 'hello', step: 1, env: 'production', id: '', secret: '', show: false, countries: ['US'], all: Object.keys(COUNTRY), more: false, busy: false, check: null, link: null, tool: null, withAi: false, withBudgets: false, ai: null, bud: null, filing: null, before: false };

  const out = (href, text, cls) => '<a class="' + (cls || 'btn tall') + '" href="' + esc(href) + '" target="_blank" rel="noopener">' + esc(text) + ' <span aria-hidden="true">↗</span></a>';
  const ICON = {
    bank: '<svg aria-hidden="true" width="28" height="28" viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 11l10-6 10 6"/><path d="M6 11v9M11 11v9M17 11v9M22 11v9"/><path d="M4 23h20"/></svg>',
    file: '<svg aria-hidden="true" width="28" height="28" viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M8 4h8l5 5v15H8z"/><path d="M16 4v5h5"/><path d="M11 15h7M11 19h7"/></svg>',
    look: '<svg aria-hidden="true" width="28" height="28" viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 14s4-7 11-7 11 7 11 7-4 7-11 7S3 14 3 14z"/><circle cx="14" cy="14" r="3.2"/></svg>',
    tick: '<svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7.5l2.8 2.8L11 4.5"/></svg>',
    safe: '<svg aria-hidden="true" width="22" height="22" viewBox="0 0 22 22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="4.5" y="9.5" width="13" height="9" rx="2.2"/><path d="M7.5 9.5V7a3.500 3.500 0 0 1 7 0v2.500"/><path d="M11 13.200v1.800"/></svg>',
    chip: '<svg aria-hidden="true" width="22" height="22" viewBox="0 0 22 22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><rect x="5.5" y="5.5" width="11" height="11" rx="2.2"/><rect x="9" y="9" width="4" height="4" rx="0.8"/><path d="M8.500 2.500v3M13.500 2.500v3M8.500 16.500v3M13.500 16.500v3M2.500 8.500h3M2.500 13.500h3M16.500 8.500h3M16.500 13.500h3"/></svg>',
    key: '<svg aria-hidden="true" width="22" height="22" viewBox="0 0 22 22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><circle cx="7.500" cy="14.500" r="3.700"/><path d="M10.200 11.800l8-8M15 7l2.500 2.500M12.600 9.400l1.800 1.800"/></svg>',
    bolt: '<svg aria-hidden="true" width="22" height="22" viewBox="0 0 22 22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M12.200 2.500L4.500 12.500h5.800l-0.500 7 7.700-10h-5.800z"/></svg>',
    moon: '<svg aria-hidden="true" width="18" height="18" viewBox="0 0 18 18"><path class="moon" d="M14.600 11.200A6.200 6.200 0 0 1 6.800 3.400a6.200 6.200 0 1 0 7.800 7.800Z" fill="currentColor"/><g class="sun" fill="none" stroke="currentColor" stroke-width="1.600" stroke-linecap="round"><circle cx="9" cy="9" r="3.200"/><path d="M9 1.800v1.700M9 14.500v1.700M1.800 9h1.700M14.500 9h1.700M3.900 3.900l1.200 1.200M12.900 12.900l1.200 1.200M3.900 14.100l1.200-1.200M12.900 5.100l1.200-1.200"/></g></svg>',
    chat: '<svg aria-hidden="true" width="22" height="22" viewBox="0 0 22 22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M4 5.500h14v9.500h-7.500L7 18v-3H4z"/><path d="M7.500 9h7M7.500 11.800h4.500"/></svg>',
    edit: '<svg aria-hidden="true" width="22" height="22" viewBox="0 0 22 22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M4.500 17.500l0.900-3.700 8.600-8.600 2.800 2.800-8.600 8.600z"/><path d="M12.200 7l2.800 2.800"/></svg>',
    rule: '<svg aria-hidden="true" width="22" height="22" viewBox="0 0 22 22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6h5M4 11h5M4 16h5"/><path d="M12 11h6M15.200 8.200L18 11l-2.800 2.800"/></svg>',
    dial: '<svg aria-hidden="true" width="22" height="22" viewBox="0 0 22 22" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M4 15.500a7.500 7.500 0 1 1 14 0"/><path d="M11 12.500l3.300-3.800"/><circle cx="11" cy="12.800" r="1.100"/></svg>',
    plug: '<svg aria-hidden="true" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.800" stroke-linecap="round" stroke-linejoin="round"><path d="M10 13.500a4 4 0 0 0 5.700 0l3-3a4 4 0 0 0-5.700-5.700l-1 1"/><path d="M14 10.500a4 4 0 0 0-5.700 0l-3 3a4 4 0 0 0 5.700 5.700l1-1"/></svg>'
  };
  const banks = () => app.data().items.filter(i => i.source === 'plaid' || i.source === 'cli');
  const plural = (n, word) => app.comma(n) + ' ' + word + (n === 1 ? '' : 's');

  const isEmpty = () => app.data().mode !== 'live';
  // The app's own mark, as the sidebar draws it.
  const mark = () => { const m = document.querySelector('.side-brand svg'); return m ? m.outerHTML : ''; };
  const dark = () => document.documentElement.getAttribute('data-theme') === 'dark';

  // The strip across the top of the welcome: the name, and the two things a newcomer may want before
  // anything else (the light or dark look, and Settings, where a backup is restored).
  function bar(back) {
    return '<div class="hello-bar">' +
      '<span class="hello-brand">' + mark() + '<span>' + esc(app.data().app.name) + '</span></span>' +
      (back ? '<button type="button" class="link hello-back" data-hello>← Back</button>' : '') +
      '<span class="hello-tools"><button type="button" class="link" data-settings>Settings</button>' +
      '<button type="button" class="hello-theme" data-theme-flip aria-pressed="' + dark() + '" aria-label="Dark mode" title="' + (dark() ? 'Switch to light' : 'Switch to dark') + '">' + ICON.moon + '</button></span></div>';
  }

  // ---------- the welcome ----------

  // A made-up month, drawn the way the cash flow page draws a real one: what came in on the left,
  // where it went on the right. The colours are the app's own, for the look that is on.
  const MONTH = [['kept', 'Left over', 2800.26], ['housing', 'Housing', 1850], ['food', 'Food & Dining', 296.59], ['bills', 'Bills & Utilities', 189.72],
    ['travel', 'Travel & Lifestyle', 152.92], ['transport', 'Auto & Transport', 136.71], ['shopping', 'Shopping', 127.2], ['health', 'Health & Wellness', 39]];
  const cash = v => '$' + v.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  function picture() {
    const G = app.data().groups || {}, H = 318, gap = 15, r = v => Math.round(v * 10) / 10;
    const total = MONTH.reduce((a, m) => a + m[2], 0), scale = (H - gap * (MONTH.length - 1)) / total;
    const srcH = total * scale, srcTop = (H - srcH) / 2;
    let sy = srcTop, ty = 0, defs = '', bands = '', rows = '';
    MONTH.forEach((m, i) => {
      const h = m[2] * scale, colour = m[0] === 'kept' ? 'var(--kept)' : (G[m[0]] || {}).color || 'var(--spent)', name = (G[m[0]] || {}).label || m[1];
      const s1 = r(sy), s2 = r(sy + h), t1 = r(ty), t2 = r(ty + h);
      defs += '<linearGradient id="hp' + i + '" x1="0" x2="1" y1="0" y2="0"><stop offset="0" style="stop-color:var(--kept)"/><stop offset=".72" style="stop-color:' + colour + '"/></linearGradient>';
      bands += '<path d="M0 ' + s1 + 'C50 ' + s1 + ' 50 ' + t1 + ' 100 ' + t1 + 'L100 ' + t2 + 'C50 ' + t2 + ' 50 ' + s2 + ' 0 ' + s2 + 'Z" fill="url(#hp' + i + ')"/>';
      rows += '<li style="top:' + r(ty + h / 2) + 'px;--i:' + i + '"><i style="height:' + r(Math.max(h, 2)) + 'px;background:' + colour + '"></i><span>' + esc(name) + '</span><b>' + cash(m[2]) + '</b></li>';
      sy += h; ty += h + gap;
    });
    return '<figure class="hello-pic card">' +
      '<figcaption><span class="hp-sum"><span>Came in</span><strong>' + cash(total) + '</strong></span><em class="tag">A made-up month</em></figcaption>' +
      '<div class="hp-plot" style="height:' + H + 'px" role="img" aria-label="An example of the chart: ' + cash(total) + ' came in, and ribbons show where it went. ' +
        MONTH.map(m => m[1] + ' ' + cash(m[2])).join(', ') + '.">' +
        '<i class="hp-src" style="top:' + r(srcTop) + 'px;height:' + r(srcH) + 'px"></i>' +
        '<svg aria-hidden="true" viewBox="0 0 100 ' + H + '" preserveAspectRatio="none"><defs>' + defs + '</defs>' + bands + '</svg>' +
        '<ol aria-hidden="true">' + rows + '</ol></div></figure>';
  }

  // The four things that set the app apart, said first and in plain words.
  const WHY = [
    ['safe', 'Your data stays on this computer', 'Transactions, budgets and notes are files in a folder here. There is no account with us and no server of ours to send them to.'],
    ['chip', 'AI that can run locally', 'The assistant is optional. Run a model here with Ollama or LM Studio and nothing you ask leaves this computer, or choose a cloud provider you trust.'],
    ['key', 'Your own Plaid account', 'Banks connect through free Plaid keys that belong to you, so bank data travels from Plaid straight to this computer, with nobody in between.'],
    ['bolt', 'Built in Rust, so it stays light', 'A 4 MB download that opens in a moment and uses about half the memory it would need with a browser bundled in. Free and open source.']
  ];
  const CAN = ['See the whole month in one chart', 'Keep budgets on the same chart', 'Have new transactions sorted for you', 'Ask an assistant that waits for your yes'];

  function hello() {
    const d = app.data(), found = d.plaid.toolLinks > 0;
    return bar(false) +
      '<div class="hello">' +
        '<div class="hello-text">' +
          '<p class="hello-eyebrow">Welcome to ' + esc(d.app.name) + '</p>' +
          '<h1 tabindex="-1">See where your money goes.</h1>' +
          '<p class="hello-lead">' + esc(d.app.name) + ' turns your bank transactions into one clear picture of the month, keeps your budgets next to it, and answers questions about it. All of it stays on this computer.</p>' +
          '<div class="hello-actions"><button type="button" class="btn primary big" data-start>Get started →</button>' +
            '<button type="button" class="btn big" data-way="sample">Look around first</button></div>' +
          '<p class="hello-note">' + (found
            ? 'Setting up takes about a minute: a bank is already linked on this computer.'
            : 'Setting up takes about ten minutes, once. Or try everything first with a sample household.') + '</p>' +
        '</div>' + picture() +
      '</div>' +
      '<ul class="does" aria-label="What sets it apart">' + WHY.map(x => '<li><span class="does-icon">' + ICON[x[0]] + '</span><strong>' + x[1] + '</strong><span>' + x[2] + '</span></li>').join('') + '</ul>' +
      '<ul class="can" aria-label="What you can do with it">' + CAN.map(x => '<li>' + ICON.tick + x + '</li>').join('') + '</ul>';
  }

  // ---------- the ways in ----------

  // A bank link the Plaid command-line tool on this computer already holds: offered, never taken by itself.
  function toolOffer() {
    const d = app.data(), n = d.plaid.toolLinks || 0, t = st.tool;
    if (!n) return t && t.stage === 'error' ? '<p class="swarn" role="alert">' + esc(advice(t)) + '</p>' : '';
    const going = t && ['found', 'settling', 'starting'].indexOf(t.stage) >= 0;
    const said = !t ? '' : t.stage === 'error' ? '<p class="swarn" role="alert">' + esc(advice(t)) + '</p>'
      : going ? '<p class="status"><i class="spin" aria-hidden="true"></i>' + (t.stage === 'settling' ? 'Waiting for your bank to send transactions…' : 'Fetching your transactions…') + '</p>' : '';
    return '<div class="found card"><span class="way-icon">' + ICON.plug + '</span>' +
      '<div class="found-text"><strong>' + (n > 1 ? plural(n, 'bank') + ' are already linked on this computer' : 'A bank is already linked on this computer') + '</strong>' +
        '<span>Plaid\'s command-line tool is installed here and holds ' + (n > 1 ? 'bank links' : 'a bank link') + '. ' + esc(d.app.name) + ' can read your transactions through it: no keys to paste and nothing new to sign up for. The link stays with the tool.</span>' +
        '<div aria-live="polite">' + said + '</div></div>' +
      '<button type="button" class="btn tall primary" data-tool' + (going ? ' disabled' : '') + '>' + (n > 1 ? 'Use these links' : 'Use this link') + '</button></div>';
  }

  function choose() {
    const d = app.data(), empty = isEmpty(), ready = d.plaid.configured, mine = d.items.some(i => i.source !== 'sample'), found = d.plaid.toolLinks > 0;
    return (empty ? bar(!d.settings.welcomed) : '') +
      '<div class="setup-hero' + (empty ? ' centre' : '') + '">' +
      (empty
        ? '<h1 tabindex="-1">How would you like to start?</h1><p>Pick one to begin with. You can add the others whenever you like.</p>'
        : '<h2>Add an account</h2><p>Add another bank, another file, or try the sample. Each account shows up in the sidebar, and you can look at one at a time or all together.</p>') +
      '</div>' + toolOffer() + '<div class="ways">' +
      '<button type="button" class="way' + (found ? '' : ' lead') + '" data-way="bank"><span class="way-icon">' + ICON.bank + '</span>' + (found && !ready ? '' : '<em class="tag accent">' + (ready ? 'Keys saved' : 'Recommended') + '</em>') +
        '<strong>' + (banks().length ? 'Connect another bank' : 'Connect my bank') + '</strong>' +
        '<span>' + (ready ? 'Your Plaid keys are saved, so this takes about a minute: choose the bank and sign in on Plaid\'s page.' : 'New transactions arrive by themselves. It uses free Plaid keys of your own, and a guide walks you through getting them, step by step. About ten minutes, once.') + '</span>' +
        '<b class="way-go">' + (ready ? 'Connect' : 'Start the guide') + ' →</b></button>' +
      '<button type="button" class="way" data-way="csv"><span class="way-icon">' + ICON.file + '</span><strong>Import a file</strong>' +
        '<span>A CSV file downloaded from your bank\'s website. Nothing to sign up for; import a newer file whenever you want to catch up.</span><b class="way-go">Choose a file →</b></button>' +
      (mine ? '' : '<button type="button" class="way" data-way="sample"><span class="way-icon">' + ICON.look + '</span><strong>' + (d.sample ? 'Keep looking around' : 'Look around first') + '</strong>' +
        '<span>A made-up household with four months of transactions, so you can try everything before adding anything of your own.</span><b class="way-go">' + (d.sample ? 'Back to the sample' : 'Open the sample') + ' →</b></button>') +
      '</div><ul class="promises">' +
      '<li><strong>Yours alone.</strong> No account with us, no server of ours. Your data is a folder on this computer.</li>' +
      '<li><strong>Your own keys.</strong> Bank data travels from Plaid straight to this computer, to nobody in between.</li>' +
      '<li><strong>AI if you want it.</strong> Optional, with the provider you choose, including models that run on this computer.</li></ul>' +
      (empty ? '<p class="hello-restore">Moving from another computer? <button type="button" class="link" data-restore>Restore a backup</button></p>' : '');
  }

  // ---------- connecting a bank, step by step ----------

  function rail() {
    let shown = 0;
    return '<ol class="guide-steps" aria-label="Steps">' + STEPS.map((name, i) => {
      const n = i + 1;
      if (!inRun(n)) return '';
      shown++;
      const state = n < st.step ? 'done' : n === st.step ? 'now' : 'ahead';
      const inner = '<i>' + (state === 'done' ? ICON.tick : shown) + '</i><span>' + esc(name) + '</span>';
      // A step already passed can be gone back to; the ones ahead open by finishing the one before.
      return '<li class="' + state + '"' + (state === 'now' ? ' aria-current="step"' : '') + '>' + (state === 'done' ? '<button type="button" data-step="' + n + '">' + inner + '</button>' : '<div>' + inner + '</div>') + '</li>';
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
    if (l.stage === 'back') return '<p class="status good">' + spin + 'Back from Plaid. Getting your accounts…</p>';
    if (l.stage === 'connected') return '<p class="status good">' + spin + 'Connected ' + esc(l.banks.join(', ') || 'your bank') + '. Fetching your transactions…</p>';
    if (l.stage === 'settling') return '<p class="status good">' + spin + 'Connected. Waiting for your bank to send transactions…</p>';
    if (l.stage === 'cancelled') return '<p class="status">Nothing was connected. Press the button to try again.</p>';
    if (l.stage === 'timeout') return '<p class="status">That took too long, so the attempt was dropped. Press the button to start again.</p>';
    if (l.stage === 'error') return '<p class="swarn" role="alert">' + esc(advice(l)) + '</p>';
    return '';
  }

  function step3() {
    const sandbox = app.data().plaid.env === 'sandbox', l = st.link, going = l && ['starting', 'found', 'waiting', 'back', 'connected', 'settling'].indexOf(l.stage) >= 0;
    return '<h2 tabindex="-1">Connect your bank</h2>' +
      '<p class="lead">Plaid\'s own page opens in your web browser. Choose your bank and sign in there: ' + esc(app.data().app.name) + ' never sees your bank password. When you are done, you are brought back here.</p>' +
      (sandbox ? '<p class="hint">You are using test banks. On Plaid\'s page pick any bank and sign in with the user name <code>user_good</code> and the password <code>pass_good</code>.</p>' : '') +
      '<div class="guide-actions start"><button type="button" class="btn tall primary big" data-connect' + (going ? ' disabled' : '') + '>' + (banks().length ? 'Connect another bank' : 'Connect a bank') + '</button></div>' +
      '<div aria-live="polite">' + linkStatus() + '</div>' +
      '<details class="aside"><summary>Plaid shows an error, or my bank is not there</summary><ul class="plain">' +
        '<li><strong>“Access” or “environment” errors.</strong> Real banks need the free Trial plan (or a paid plan) to be active on your Plaid account. Start it from step 1, then try again.</li>' +
        '<li><strong>Plaid asks for a use case.</strong> For banks in the US and Canada, Plaid wants newer accounts to pick a use case description once, in its dashboard under Customize &gt; Link.</li>' +
        '<li><strong>My bank is missing.</strong> Plaid decides which banks each plan can reach. Most large US and Canadian banks are there; if yours is not, importing a file always works.</li>' +
        '<li><strong>The page says it expired.</strong> Plaid\'s page stays open for about half an hour. Press the button above for a fresh one.</li></ul></details>' +
      '<div class="guide-actions"><button type="button" class="link" data-step="2">Back to the keys</button>' + (banks().length && !going ? '<button type="button" class="link" data-next="' + after(3) + '">Skip →</button>' : '') + '</div>';
  }

  // ---------- the AI question ----------

  // What the step knows: view (Settings as the server gives them), found (AI servers running here), pick, key,
  // auto (file merchants too), status (how the last check went), saved (the providers this step has written).
  const freshAi = () => ({ view: null, found: {}, pick: '', key: '', auto: true, busy: false, error: '', status: null, model: '', saved: [], hadKey: {} });
  const provider = id => st.ai.view.ai.providers.find(p => p.id === id);

  const AI_DOES = [
    ['chat', 'Answers your questions', '“How much went on eating out last month?”'],
    ['edit', 'Makes changes for you', '“Move the hardware shop to Home, fix its date, and delete the duplicate.”'],
    ['rule', 'Sets up rules', '“Anything from the corner shop is always groceries.”'],
    ['dial', 'Sets your budgets', 'Works out monthly caps from your last two months.']
  ];
  // Said once to someone who just arrived with a file: the transactions are in, and what is left to ask.
  function arrival() {
    const count = app.data().transactions.length, asks = (app.needsAi() ? 1 : 0) + (app.needsBudgets() ? 1 : 0);
    if (st.view === 'bank' || !count || st.before || !asks || st.told) return '';
    return '<p class="status good">' + ICON.tick + plural(count, 'transaction') + (count === 1 ? ' is' : ' are') + ' in. ' + (asks > 1 ? 'Two quick questions' : 'One quick question') + ' before you look around:</p>';
  }

  const HERE = ['ollama', 'lmstudio'], CLOUD = ['anthropic', 'openai', 'gemini', 'openrouter', 'cli'];
  function stepAi() {
    const a = st.ai;
    let html = arrival() + '<h2 tabindex="-1">Would you like to use AI?</h2>' +
      '<p class="lead">You talk to it in plain words, and it works with your own transactions:</p>' +
      '<ul class="ai-does">' + AI_DOES.map(x => '<li><i>' + ICON[x[0]] + '</i><div><strong>' + x[1] + '</strong><span>' + x[2] + '</span></div></li>').join('') + '</ul>' +
      '<p class="muted small">When you ask for a change, you see it first, and nothing happens until you press Apply. AI is optional: everything else works without it, and you can change your mind in Settings.</p>' +
      '<h3 class="ai-who">If you want it, choose who runs it</h3>';
    if (!a.view) return html + '<p class="status"><i class="spin" aria-hidden="true"></i>Looking at what this computer has…</p>' + aiActions();
    const option = p => '<label class="provider' + (a.pick === p.id ? ' on' : '') + '"><input type="radio" name="aipick" id="aipick-' + p.id + '" value="' + p.id + '"' + (a.pick === p.id ? ' checked' : '') + (a.busy ? ' disabled' : '') + '><span><strong>' + esc(p.label) + '</strong>' +
      (a.found[p.id] !== undefined ? '<em class="tag good">Running now</em>' : p.id === 'cli' ? '<em class="tag good">Found here</em>' : '') + '<span>' + esc(p.blurb) + '</span></span></label>';
    const group = (title, note, ids) => '<div class="ai-group"><h3>' + title + ' <span>' + note + '</span></h3><div class="providers">' + ids.map(provider).filter(Boolean).map(option).join('') + '</div></div>';
    return html + '<div role="radiogroup" aria-label="Who runs the AI" class="ai-groups">' +
      group('On this computer', 'Free, and nothing leaves it', HERE) +
      group('In the cloud', 'Quicker and stronger, with an account of your own', CLOUD) + '</div>' +
      (a.pick ? aiForm(provider(a.pick)) : '<p class="muted small">Another service, or a server of your own? <button type="button" class="link" data-go-ai>Settings has the full list</button></p>') + aiActions();
  }

  // What has to be done for the provider picked, what it will be sent, and how the check went.
  function aiForm(p) {
    const a = st.ai, s = a.status, ready = s && s.ready && s.models.length;
    let html = '<form class="sform wide ai-form" id="aiSetup" autocomplete="off">';
    const has = a.found[p.id];
    if (!ready) {
      if (has) html += '<p class="status good">' + ICON.tick + '<span><strong>' + esc(p.label) + ' is already running here</strong> with ' + plural(has, 'model') + '. Nothing to install.</span></p>';
      else if (p.id === 'ollama') html += '<ol class="todo tight"><li><div><strong>Install Ollama</strong> and open it. It is a free app.</div>' + out(p.getAt, 'Get Ollama') + '</li><li><div><strong>Download a model</strong> in it. Larger ones answer better; smaller ones are quicker.</div></li></ol>';
      else if (p.id === 'lmstudio') html += '<ol class="todo tight"><li><div><strong>Install LM Studio</strong> and download a model in it. It is a free app.</div>' + out(p.getAt, 'Get LM Studio') + '</li><li><div><strong>Start its local server,</strong> in LM Studio\'s Developer section.</div></li></ol>';
      else if (p.key) html += '<label for="aiKey">Your ' + esc(p.label) + ' API key</label><div class="keys-row ai-key"><input type="password" id="aiKey" autocomplete="off" spellcheck="false" value="' + esc(a.key) + '" placeholder="' + (a.view.ai.hasKey[p.id] ? 'Saved. Paste a new one to replace it' : 'Paste your key') + '">' + (p.keyAt ? out(p.keyAt, 'Get a key') : '') + '</div>';
      else html += '<p class="muted">The tool is already on this computer, with a sign-in of its own. Nothing to paste.</p>';
    } else {
      const chosen = a.model || (a.view.ai.models[p.id] || {}).model || '';
      html += '<p class="status good">' + ICON.tick + '<span><strong>' + esc(p.label) + ' is connected.</strong> ' + (chosen ? 'You can change the model later, in Settings.' : 'Pick the model that should answer your questions.') + '</span></p>' +
        '<label>Model <select id="aiModel">' + (chosen ? '' : '<option value="">Choose a model…</option>') + s.models.map(m => '<option value="' + esc(m.id) + '"' + (m.id === chosen ? ' selected' : '') + '>' + esc(m.label) + '</option>').join('') + '</select></label>';
    }
    html += '<label class="pick"><input type="checkbox" id="aiAuto"' + (a.auto ? ' checked' : '') + '> Let it sort merchants that have no category, now and as new ones arrive</label>' +
      '<p class="muted small">' + (p.local ? '<strong>Nothing leaves this computer.</strong> Your questions and transactions go to ' + esc(p.label) + ', which runs here.'
        : '<strong>What leaves this computer:</strong> a question sends your transactions to ' + esc(p.id === 'cli' ? 'Google, through this tool,' : p.label) + ' with it; sorting a merchant sends its description and amount; suggesting budgets sends your monthly totals by category. It goes straight there, never through us.' + (p.key ? ' The key is kept on this computer.' : '')) + '</p>';
    if (a.error) html += '<p class="swarn" role="alert">' + esc(a.error) + '</p>';
    return html + '</form>';
  }

  function aiActions() {
    const a = st.ai, ready = a.status && a.status.ready && a.status.models.length, chosen = ready && (a.model || (a.view.ai.models[a.pick] || {}).model);
    return '<div class="guide-actions"><button type="button" class="link" data-ai-skip' + (a.busy ? ' disabled' : '') + '>' + (a.pick ? 'Go on without AI' : 'No thanks, go on without AI') + '</button>' +
      (!a.pick ? '' : ready ? '<button type="button" class="btn tall primary" data-ai-done' + (chosen ? '' : ' disabled') + '>Continue →</button>'
        : '<button type="submit" form="aiSetup" class="btn tall primary"' + (a.busy ? ' disabled' : '') + '>' + (a.busy ? 'Checking…' : a.error ? 'Check again' : 'Check and save') + '</button>') + '</div>';
  }

  async function enterAi() {
    if (!st.ai) st.ai = freshAi();
    const a = st.ai;
    try {
      if (!a.view) { a.view = await app.api('/api/settings'); a.auto = a.view.ai.auto.on; a.hadKey = Object.assign({}, a.view.ai.hasKey); if (HERE.concat(CLOUD).indexOf(a.view.ai.provider) >= 0) a.pick = a.view.ai.provider; }
      if (st.ai === a) aiPaint();
    } catch (e) { return app.notice(esc(e.message), true); }
    const looked = await app.api('/api/ai/look', {}).catch(() => ({ found: [] })); // only to say what is here already
    looked.found.forEach(f => { a.found[f.id] = f.models; });
    if (st.ai === a && looked.found.length && !a.busy) aiPaint();
  }
  const asking = () => st.view === 'ai' || (st.view === 'bank' && st.step === AI);
  function aiPaint() { if (asking()) paint(); }

  // The question by itself: after a file, a link the Plaid tool holds, or from the line on the cash flow page.
  function startAi() {
    st.view = 'ai'; st.ai = freshAi();
    guiding(true);
    paint(true);
    window.scrollTo(0, 0);
    enterAi();
  }

  async function checkAi() {
    const a = st.ai, p = provider(a.pick), key = a.key.trim();
    if (p.key === true && !key && !a.view.ai.hasKey[p.id]) { a.error = 'Paste your ' + p.label + ' key first.'; return paint(); }
    a.busy = true; a.error = ''; a.status = null; a.model = ''; paint();
    try {
      const body = { provider: p.id };
      if (key) body.key = key;
      if (a.saved.indexOf(p.id) < 0) a.saved.push(p.id);
      const r = await app.saveAi(body, { autoCat: a.auto });
      a.view = r.view; a.status = r.status;
      if (!r.status.ready) a.error = (r.status.note || 'It did not answer. Try again.').replace(' Check it in Settings > AI.', ' Check that you copied all of it.').replace(' in Settings > AI', '');
      else if (!r.status.models.length) a.error = p.label + ' is running, but it has no model yet. Download one in it, then check again.';
      else a.key = '';
    } catch (e) { a.error = e.message; }
    a.busy = false;
    if (st.ai === a) aiPaint();
  }

  // The answer is remembered either way, so this is asked once. A yes puts the AI to work on what is already here.
  async function answerAi(yes) {
    const a = st.ai;
    a.busy = true; paint();
    try {
      if (yes) {
        if (a.model) await app.api('/api/settings', { ai: { provider: a.pick, model: a.model, smallModel: (a.view.ai.models[a.pick] || {}).small || a.model } });
        await app.api('/api/settings', { aiAsked: true, autoCat: a.auto });
      } else {
        // Whatever was tried on the way to a no is undone: the keys typed here go, and the AI is off.
        for (const id of a.saved) if (provider(id).key && !a.hadKey[id]) await app.api('/api/settings', { ai: { provider: id, key: '' } });
        await app.api('/api/settings', a.saved.length || app.data().ai.provider !== 'off' ? { aiAsked: true, ai: { provider: 'off' } } : { aiAsked: true });
      }
    } catch (e) { a.busy = false; a.error = e.message; return aiPaint(); }
    a.busy = false; a.status = null;
    // Budgets are worked out per category, so the next step waits for this before it asks for any.
    const filing = yes && a.auto ? app.api('/api/auto/run', {}).catch(() => {}).then(() => app.reload()).catch(() => {}) : null;
    st.filing = filing;
    if (filing) filing.then(() => { if (st.filing === filing) st.filing = null; });
    await app.reload().catch(() => {});
    window.dispatchEvent(new Event('brooklet-ai'));
    if (st.ai !== a) return;
    st.told = true;
    if (st.view === 'bank') return go(after(AI));
    if (app.needsBudgets()) return app.goto('setup', 'budgets');
    leave(); app.goto('flow');
  }

  // ---------- the budgets question ----------

  // What the step knows: caps (what is in the boxes, as typed), why (the AI's reason for each), by ('ai' or
  // 'averages', what filled them), advice, stage ('history', 'sorting' or 'thinking' while it is at work),
  // next (ends the wait of that stage), asker (stops the lot), all (every category is shown).
  const freshBudgets = () => ({ caps: {}, touched: {}, why: {}, by: '', advice: '', stage: '', next: null, asker: null, all: false, busy: false, error: '' });
  const recent = () => app.data().spending.recent || [];
  const twoWhole = () => recent().length === 2 && recent().every(m => !m.partial);
  const monthsText = () => { const l = recent().map(m => MONTHS[Number(m.key.slice(5, 7)) - 1]); return l.length > 1 ? l[0] + ' and ' + l[1] : l[0] || ''; };
  const amount = text => { const t = String(text || '').replace(/[$,\s]/g, ''); return t === '' ? 0 : Number(t); };

  // Each spending category with what it came to in an average one of those months, the most spent first. One
  // with a cap is always listed, also where nothing was spent on it: what is saved is what can be seen.
  function budgetRows() {
    const d = app.data(), keys = recent().map(m => m.key), spent = {};
    d.spending.cats.forEach(c => { spent[c.code] = c.months; });
    return d.categories.filter(c => c.kind === 'expense').map(c => ({
      code: c.code, name: c.emoji + ' ' + c.label, label: c.label,
      avg: keys.reduce((sum, k) => sum + ((spent[c.code] || {})[k] || 0), 0) / (keys.length || 1)
    })).filter(c => c.avg > 0.004 || st.bud.caps[c.code] !== undefined).sort((x, y) => y.avg - x.avg);
  }
  const drafted = () => { const caps = {}; Object.keys(st.bud.caps).forEach(k => { const v = amount(st.bud.caps[k]); if (v > 0) caps[k] = v; }); return caps; };

  function budgetTotal() {
    const caps = drafted(), n = Object.keys(caps).length, total = Object.keys(caps).reduce((s, k) => s + caps[k], 0), d = app.data(), keys = recent().map(m => m.key);
    const income = keys.reduce((s, k) => s + (d.spending.income.months[k] || 0), 0) / (keys.length || 1);
    if (!n) return 'Nothing set yet. Fill in only the ones that matter to you.';
    return '<strong>' + app.tidy(total) + '</strong> a month across ' + plural(n, 'category').replace('categorys', 'categories') + (income > 0.004 ? ', out of ' + app.money(income) + ' coming in' : '') + '.';
  }
  const saveLabel = () => { const n = Object.keys(drafted()).length; return st.bud.busy ? 'Saving…' : n ? 'Save ' + plural(n, 'budget') + ' →' : 'Save budgets'; };

  function stepBudgets() {
    const b = st.bud, d = app.data(), rows = budgetRows(), ai = d.ai.available, few = b.all || rows.length <= 9 ? rows : rows.slice(0, 7), months = monthsText();
    let html = arrival() + '<h2 tabindex="-1">Would you like to set budgets?</h2>' +
      '<p class="lead">A budget is a monthly cap for a category. Your chart then shows what is left of it, and what went over. Skip any of them, or all of them: the Budgets page is there whenever you want it.</p>';
    const wait = (text, note, button) => '<div class="status wait" role="status"><i class="spin" aria-hidden="true"></i><div><strong>' + text + '</strong><span>' + note + '</span><div class="status-links">' + button + '</div></div></div>';
    if (b.stage === 'history') html += wait('Your bank is still sending older transactions', ai ? 'The AI goes by your last two whole months, so it is worth a minute.' : 'The averages below fill in as they arrive.', ai ? '<button type="button" class="link" data-bud-next>Use what is here now</button>' : '');
    else if (b.stage === 'sorting') html += wait('Sorting your merchants first', 'So that each amount is counted in the right category.', '<button type="button" class="link" data-bud-next>Don\'t wait</button>');
    else if (b.stage === 'thinking') html += wait(esc(d.ai.label) + ' is working out your budgets', 'From what you spent in ' + months + '.' + (d.ai.local ? ' A model on your own computer can take a few minutes.' : ''), '<button type="button" class="link" data-bud-stop>Stop, I will set them myself</button>');
    else if (b.by === 'ai') html += '<div class="status wait good">' + ICON.tick + '<div><strong>Filled in by ' + esc(d.ai.label) + ', from ' + months + '</strong><span>' + esc(b.advice) + ' Change any of them: nothing is set until you save.</span></div></div>';
    if (b.error) html += '<p class="swarn" role="alert">' + esc(b.error) + '</p>';
    if (!rows.length) return html + '<p class="muted">There is no spending to base a budget on yet. Once it arrives, the Budgets page will have it.</p>' + budgetActions();
    html += '<div class="bud-head"><span>Category</span><span>' + (twoWhole() ? 'A month, on average' : 'A month, so far') + '</span><span>Your budget</span></div><ul class="buds">' + few.map(r =>
      '<li><div><strong>' + esc(r.name) + '</strong>' + (b.why[r.code] ? '<span>' + esc(b.why[r.code]) + '</span>' : '') + '</div><span class="num">' + app.money(r.avg) + '</span>' +
      '<label class="cap"><span aria-hidden="true">$</span><input type="text" inputmode="decimal" id="bud-' + esc(r.code) + '" data-bud="' + esc(r.code) + '" autocomplete="off" placeholder="no cap" value="' + esc(b.caps[r.code] === undefined ? '' : b.caps[r.code]) + '" aria-label="Monthly budget for ' + esc(r.label) + '"></label></li>').join('') + '</ul>' +
      '<div class="bud-foot">' + (few.length < rows.length ? '<button type="button" class="link" data-bud-all>Show ' + (rows.length - few.length) + ' more</button>' : '') +
        (ai && !b.stage && b.by !== 'ai' ? '<button type="button" class="link" data-bud-ask>' + (b.error ? 'Ask the AI again' : 'Let the AI fill them in') + '</button>' : '') +
        ((!b.stage || !ai) && !b.by ? '<button type="button" class="link" data-bud-avg>Fill in from my averages</button>' : '') + '</div>' +
      (twoWhole() ? '' : '<p class="muted small">There are not two whole months here yet, so these figures are from ' + months + ' so far.</p>');
    return html + '<p class="bud-total" id="budTotal">' + budgetTotal() + '</p>' + budgetActions();
  }

  const budgetActions = () => '<div class="guide-actions stick"><button type="button" class="link" data-bud-skip' + (st.bud.busy ? ' disabled' : '') + '>Skip, I will set them later</button>' +
    (budgetRows().length ? '<button type="button" class="btn tall primary" id="budSave" data-bud-save' + (st.bud.busy || !Object.keys(drafted()).length ? ' disabled' : '') + '>' + saveLabel() + '</button>' : '') + '</div>';

  const budgeting = () => st.view === 'budgets' || (st.view === 'bank' && st.step === BUDGETS);
  // Waits for `ms`, or until the person says not to, or until the step is left.
  const hold = (b, ms) => new Promise(done => { const t = setTimeout(done, ms); b.next = () => { b.skip = true; clearTimeout(t); done(); }; });
  function stage(b, name) { b.stage = name; b.skip = false; if (st.bud === b && budgeting()) paint(); }

  // A bank sends its last thirty days first and the older months a little later. While there are not two whole
  // months, the app asks for more every few seconds, for a minute and a half at most.
  async function olderMonths(b) {
    if (twoWhole() || !banks().length) return;
    stage(b, 'history');
    for (let i = 0; i < 18 && !b.skip && !twoWhole() && !b.asker.signal.aborted; i++) {
      await hold(b, 5000);
      if (b.skip || b.asker.signal.aborted) break;
      await app.api('/api/sync', {}).then(() => app.reload()).catch(() => {});
    }
  }

  async function enterBudgets() {
    const b = st.bud = freshBudgets(), ai = app.data().ai.available;
    b.asker = new AbortController();
    await olderMonths(b);
    if (b.asker.signal.aborted) return;
    if (ai) return askBudgets(b);
    stage(b, '');
  }

  async function askBudgets(b) {
    if (b.asker.signal.aborted) b.asker = new AbortController();
    const signal = b.asker.signal;
    b.error = '';
    if (st.filing || app.data().auto.running) {
      stage(b, 'sorting');
      while ((st.filing || app.data().auto.running) && !b.skip && !signal.aborted) await hold(b, 700);
    }
    if (signal.aborted) return;
    if (!app.data().spending.cats.length) return stage(b, '');
    stage(b, 'thinking');
    try {
      const r = await app.suggestBudgets({ months: 2 }, signal);
      // What was typed by hand while it was thinking stays.
      r.suggestions.forEach(x => { if (!b.touched[x.code]) { b.caps[x.code] = String(x.amount); b.why[x.code] = x.why; } });
      b.by = 'ai'; b.advice = r.advice; b.all = true;
    } catch (e) { if (e.name !== 'AbortError') b.error = e.message; }
    if (!signal.aborted) stage(b, '');
  }

  function startBudgets() {
    st.view = 'budgets';
    guiding(true);
    enterBudgets();
    paint(true);
    window.scrollTo(0, 0);
  }
  function dropBudgets() { if (st.bud) { st.bud.asker.abort(); if (st.bud.next) st.bud.next(); st.bud = null; } }

  async function answerBudgets(yes) {
    const b = st.bud, caps = drafted(), wrong = Object.keys(b.caps).find(k => !(amount(b.caps[k]) >= 0));
    if (yes && wrong) { b.error = '“' + b.caps[wrong] + '” is not an amount. Use a number, such as 250.'; return paint(); }
    b.busy = true; b.error = ''; paint();
    try {
      if (yes) await app.api('/api/budgets', { caps: caps });
      await app.api('/api/settings', { budgetsAsked: true });
      await app.reload();
    } catch (e) { b.busy = false; b.error = e.message; return paint(); }
    if (st.bud !== b) return;
    if (st.view === 'bank') return go(DONE);
    leave(); app.goto('flow');
    if (yes) app.notice('Your budgets are set. Turn on <strong>Budgets</strong> above the chart to see them there, or change them on the Budgets page.');
  }

  // ---------- the last step ----------

  function stepDone() {
    const d = app.data(), list = banks(), trial = d.plaid.env !== 'sandbox', ai = d.ai.provider !== 'off', caps = Object.keys(d.budgets);
    const later = [caps.length ? '' : '<button type="button" class="link" data-go-budgets>set a few budgets</button>', ai ? '' : '<button type="button" class="link" data-go-ai>set up the AI</button>'].filter(Boolean);
    return '<h2 tabindex="-1">All set</h2>' +
      '<p class="lead">' + (list.length === 1 ? 'Your bank is connected.' : 'Your banks are connected.') + ' New transactions arrive by themselves whenever the app is open, and older history can keep arriving for a few minutes.</p>' +
      '<ul class="bank-list">' + list.map(i => '<li><i>' + ICON.tick + '</i><div><strong>' + esc(i.institution) + '</strong><span>' + plural(i.accounts, 'account') + ' · ' + plural(i.transactions || 0, 'transaction') + ' so far</span></div></li>').join('') +
        (ai ? '<li><i>' + ICON.tick + '</i><div><strong>AI: ' + esc(d.ai.label) + '</strong><span>' + (d.ai.local ? 'Runs on this computer. Nothing leaves it.' : 'Press Ask AI in the sidebar to try it.') + '</span></div></li>' : '') +
        (caps.length ? '<li><i>' + ICON.tick + '</i><div><strong>' + plural(caps.length, 'budget') + '</strong><span>' + app.tidy(caps.reduce((s, c) => s + d.budgets[c], 0)) + ' a month in all. Change them any time on the Budgets page.</span></div></li>' : '') + '</ul>' +
      '<div class="guide-actions start"><button type="button" class="btn tall primary big" data-finish>See my money →</button><button type="button" class="btn tall big" data-again>Add another bank</button></div>' +
      (trial ? '<p class="muted small">On Plaid\'s Trial plan each bank you connect uses one of your 10 connections, and removing a bank does not give it back. If a sign-in expires later, use Reconnect on the Accounts page instead of removing the bank.</p>' : '') +
      (later.length ? '<p class="muted small">You can still ' + later.join(' or ') + ' whenever you like.</p>' : '');
  }

  // Plaid's own short codes, put in words a person can act on.
  function advice(e) {
    if (e.code === 'UNAUTHORIZED_ENVIRONMENT') return 'Plaid says this account cannot use real banks yet. Start the free Trial plan in Plaid\'s dashboard (step 1) and check again, or choose “Test banks” to try things out first.';
    if (e.code === 'NETWORK') return e.message + ' Check your internet connection and try again.';
    if (e.code === 'NO_HOSTED_LINK' || e.code === 'INVALID_FIELD') return e.message + ' In Plaid\'s dashboard, check that the Trial plan is active and that a use case is chosen under Customize > Link.';
    return e.message || 'Something went wrong. Try again.';
  }

  // ---------- painting ----------

  let noted = false; // the app has been told, this run, that the welcome is behind this person
  let arrived = false;
  function paint(focus) {
    if (!app.data()) return;
    const d = app.data(), empty = isEmpty();
    // Once anything is in, by any way, the welcome has done its job and is not shown again.
    if (!empty && !d.settings.welcomed && !noted) { noted = true; app.api('/api/settings', { welcomed: true }).catch(() => {}); }
    if (st.view === 'hello' && (!empty || d.settings.welcomed || noted)) st.view = 'choose';
    if (root.hidden) return;
    const held = !focus && document.activeElement && root.contains(document.activeElement) ? document.activeElement : null, keepId = held ? held.id : '';
    const caret = held && held.hasAttribute('data-bud') ? [held.selectionStart, held.selectionEnd] : null;
    root.setAttribute('data-view', st.view);
    // The picture draws itself in once, the first time the welcome is shown, and not on every repaint.
    if (st.view === 'hello' && !arrived) { arrived = true; root.classList.add('is-new'); setTimeout(() => root.classList.remove('is-new'), 1800); }
    root.innerHTML = st.view === 'hello' ? hello() : st.view === 'choose' ? choose()
      : (empty || st.first ? bar(false) : '') + (st.view !== 'bank' ? '<div class="guide solo">' : '<div class="guide">' + rail()) +
        '<div class="card guide-card">' + (st.view === 'ai' ? stepAi : st.view === 'budgets' ? stepBudgets : [step1, step2, step3, stepAi, stepBudgets, stepDone][st.step - 1])() + '</div></div>';
    if (focus) { const h = root.querySelector('h1[tabindex], h2[tabindex]'); if (h) h.focus({ preventScroll: true }); }
    else if (keepId && $(keepId)) { $(keepId).focus({ preventScroll: true }); if (caret) $(keepId).setSelectionRange(caret[0], caret[1]); }
  }

  function go(step) {
    st.step = Math.max(1, Math.min(DONE, step));
    if (st.step !== 2) { st.check = null; }
    if (st.step !== 3) st.link = null;
    dropBudgets();
    if (st.step === AI) { st.ai = freshAi(); enterAi(); }
    if (st.step === BUDGETS) enterBudgets();
    paint(true);
    window.scrollTo(0, 0);
  }

  // While the first run of the guide is going on it keeps the whole window, also once accounts are in.
  function guiding(on) {
    st.first = on;
    document.body.setAttribute('data-guiding', on ? 'yes' : 'no');
    app.showPage();
  }

  // Opens the bank steps at the first one still to do.
  async function startBank() {
    st.view = 'bank'; st.check = null; st.link = null; st.id = ''; st.secret = ''; st.show = false; st.more = false;
    const d = app.data();
    st.env = d.plaid.env || 'production';
    st.step = d.plaid.configured ? 3 : 1;
    st.withAi = app.needsAi(); st.withBudgets = app.needsBudgets();
    if (isEmpty()) guiding(true);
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
    if (stage === 'loaded' || (stage === 'connected' && info.repaired)) return go(info.repaired ? DONE : after(3));
    if (st.view === 'bank' && st.step === 3) paint();
  }

  function leave() { app.cancelLink(); st.view = 'choose'; st.link = null; st.check = null; st.id = ''; st.secret = ''; st.ai = null; dropBudgets(); guiding(false); }

  // What app.useTool says about a link the Plaid command-line tool holds. When the transactions are in,
  // the app is no longer empty and the cash flow page takes over by itself.
  function toolHeard(stage, info) {
    st.tool = stage === 'loaded' ? null : Object.assign({ stage: stage }, info);
    if (stage === 'loaded' && app.nextQuestion()) return app.goto('setup', app.nextQuestion());
    if (stage === 'loaded') { app.notice(info.count ? 'Loaded ' + app.comma(info.count) + ' transactions through the Plaid command-line tool. Older history can keep arriving for a few minutes: press Refresh to pick it up.' : 'Linked, but no transactions have arrived yet. Press Refresh in a minute.'); if (app.page() !== 'flow') app.goto('flow'); return; }
    paint();
  }

  // ---------- events ----------

  root.addEventListener('click', async e => {
    const el = e.target.closest('[data-way], [data-step], [data-next], [data-back], [data-env], [data-show], [data-more], [data-connect], [data-cancel], [data-finish], [data-again], [data-go-ai], [data-go-budgets], [data-start], [data-hello], [data-tool], [data-settings], [data-restore], [data-theme-flip], [data-ai-skip], [data-ai-done], [data-bud-skip], [data-bud-save], [data-bud-next], [data-bud-stop], [data-bud-ask], [data-bud-avg], [data-bud-all]');
    if (!el || el.disabled) return;
    if (el.hasAttribute('data-start')) { st.view = 'choose'; paint(true); return window.scrollTo(0, 0); }
    if (el.hasAttribute('data-hello')) { leave(); st.view = 'hello'; paint(true); return window.scrollTo(0, 0); }
    if (el.hasAttribute('data-theme-flip')) { $('themeBtn').click(); paint(); const b = root.querySelector('[data-theme-flip]'); if (b) b.focus(); return; }
    if (el.hasAttribute('data-ai-skip')) return answerAi(false);
    if (el.hasAttribute('data-ai-done')) return answerAi(true);
    if (el.hasAttribute('data-bud-skip')) return answerBudgets(false);
    if (el.hasAttribute('data-bud-save')) return answerBudgets(true);
    if (el.hasAttribute('data-bud-next')) return st.bud.next && st.bud.next();
    if (el.hasAttribute('data-bud-stop')) { st.bud.asker.abort(); return stage(st.bud, ''); }
    if (el.hasAttribute('data-bud-ask')) return askBudgets(st.bud);
    if (el.hasAttribute('data-bud-all')) { st.bud.all = true; return paint(); }
    if (el.hasAttribute('data-bud-avg')) {
      budgetRows().forEach(x => { if (!st.bud.touched[x.code] && x.avg > 0.004) st.bud.caps[x.code] = String(app.roundUp(x.avg)); });
      st.bud.by = 'averages'; st.bud.all = true;
      return paint();
    }
    if (el.hasAttribute('data-settings')) return app.goto('settings');
    if (el.hasAttribute('data-restore')) return app.goto('settings', 'data');
    if (el.hasAttribute('data-tool')) { st.tool = { stage: 'starting' }; paint(); return app.useTool(toolHeard); }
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
    else if (e.target.id === 'aiKey') st.ai.key = e.target.value;
    else if (e.target.hasAttribute('data-bud')) {
      const code = e.target.getAttribute('data-bud');
      st.bud.caps[code] = e.target.value; st.bud.touched[code] = true; delete st.bud.why[code];
      $('budTotal').innerHTML = budgetTotal();
      $('budSave').textContent = saveLabel(); $('budSave').disabled = !Object.keys(drafted()).length;
    }
  });
  root.addEventListener('change', e => {
    if (e.target.name === 'aipick') {
      Object.assign(st.ai, { pick: e.target.value, key: '', error: '', status: null, model: '' });
      paint();
      const form = $('aiSetup');
      if (form) form.scrollIntoView({ block: 'nearest' });
      return;
    }
    if (e.target.id === 'aiAuto') { st.ai.auto = e.target.checked; return; }
    if (e.target.id === 'aiModel') { st.ai.model = e.target.value; return paint(); }
    if (e.target.name !== 'country') return;
    st.countries = Array.prototype.map.call(root.querySelectorAll('[name=country]:checked'), b => b.value);
  });
  root.addEventListener('submit', e => { e.preventDefault(); if (e.target.id === 'keysForm' && !st.busy) saveKeys(); if (e.target.id === 'aiSetup' && !st.ai.busy) checkAi(); });

  window.addEventListener('brooklet-page', e => {
    const d = e.detail || {};
    if (d.page !== 'setup') { if (st.view === 'ai' || st.view === 'budgets' || (st.view === 'bank' && !st.link)) leave(); return; }
    if (d.part === 'bank') return startBank();
    if (d.part === 'ai') return startAi();
    if (d.part === 'budgets') return startBudgets();
    if (st.view !== 'bank') paint(true);
    else paint();
  });
  // Anything that changes the data (a sync, an import, the sample) may change what the guide should say.
  window.addEventListener('brooklet-data', () => paint());
  app.ready.then(() => {
    st.before = !isEmpty();
    if (app.page() === 'setup' && location.hash === '#setup/ai' && st.view !== 'ai') startAi();
    else if (app.page() === 'setup' && location.hash === '#setup/budgets' && st.view !== 'budgets') startBudgets();
    else paint();
    // Someone whose accounts were here before the app asked these questions is asked too: one line, one at a time.
    const next = app.nextQuestion();
    if (app.page() !== 'flow' || !next || !app.data().items.some(i => i.source !== 'sample')) return;
    app.notice((next === 'ai' ? 'Would you like to use AI to sort merchants, make edits and answer questions about your money? It is optional, and it can run on this computer.'
      : 'Would you like to set monthly budgets? ' + (app.data().ai.available ? 'The AI can work them out from your last two months.' : 'You can start from what you spend on average.')) +
      ' <button type="button" class="link" data-go="setup:' + next + '">' + (next === 'ai' ? 'Set it up' : 'Set them') + '</button> · <button type="button" class="link" data-never="' + next + '">No thanks</button>', false, true);
  });
  $('notice').addEventListener('click', e => {
    const never = e.target.closest('[data-never]');
    if (!never) return;
    app.notice('');
    app.api('/api/settings', never.getAttribute('data-never') === 'ai' ? { aiAsked: true } : { budgetsAsked: true }).then(() => app.reload()).catch(() => {});
  });
})();
