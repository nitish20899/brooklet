// The Settings page: the AI provider and what it is told, your own categories and rules, general choices and your data.
(() => {
  'use strict';

  const app = window.brooklet;
  if (!app) return;
  const $ = id => document.getElementById(id);
  const esc = app.esc;
  const TABS = [['ai', 'AI'], ['categories', 'Categories'], ['rules', 'Rules'], ['general', 'General'], ['data', 'Your data'], ['about', 'About']];

  let tab = 'ai', view = null, aiStatus = null, aiBusy = false, flash = null;
  let draft = null;        // the AI form's unsaved choices: { provider }
  let advOpen = false;     // the advanced box stays open across a repaint
  let rule = { text: '', when: 'any', category: '', preview: null }; // the rule being typed
  const typed = {};        // notes and instructions being written, kept until saved (notes, chat, filing, budgets)

  const say = (text, isError) => { flash = text ? { text: text, error: Boolean(isError) } : null; };
  const link = (href, text) => '<a href="' + esc(href) + '" target="_blank" rel="noopener">' + esc(text) + '</a>';

  async function load() { view = await app.api('/api/settings'); }
  async function save(body) { view = await app.api('/api/settings', body); return view; }

  // ---------- AI ----------

  function ai() {
    const a = view.ai, id = (draft && draft.provider) || a.provider, p = a.providers.find(x => x.id === id) || a.providers[0];
    const mine = a.models[id] || {}, st = aiStatus && aiStatus.provider.id === id ? aiStatus : null;
    let html = '<div class="card scard"><h2>AI provider</h2><p class="muted">The assistant answers questions about your money, suggests budgets, and files new merchants into categories. It is optional, and you choose who runs it.</p>' +
      '<div class="providers" role="radiogroup" aria-label="AI provider">' + a.providers.map(x =>
        '<label class="provider' + (x.id === id ? ' on' : '') + '"><input type="radio" name="provider" value="' + x.id + '"' + (x.id === id ? ' checked' : '') + '><span><strong>' + esc(x.label) + '</strong>' +
        (x.local ? '<em class="tag good">On this computer</em>' : '') + '<span>' + esc(x.blurb) + '</span></span></label>').join('') + '</div></div>';
    if (p.id === 'off') return html + actions(false);

    html += '<div class="card scard"><h2>' + esc(p.label) + '</h2><form class="sform" id="aiForm" autocomplete="off">';
    if (p.getAt) html += '<p class="muted">Needs ' + esc(p.label) + ' installed and running on this computer. ' + link(p.getAt, 'Get ' + p.label) + '.</p>';
    if (p.url) html += '<label>Server address <input type="url" id="setUrl" spellcheck="false" placeholder="' + esc(p.baseUrl || 'https://example.com/v1') + '" value="' + esc(a.urls[id] || '') + '"></label>';
    if (p.key) html += '<label>API key' + (p.key === 'optional' ? ' (if the server needs one)' : '') + ' <input type="password" id="setKey" autocomplete="off" spellcheck="false" placeholder="' + (a.hasKey[id] ? 'Saved. Paste a new one to replace it' : 'Paste your key') + '"></label>' +
      '<p class="muted small">' + (p.keyAt ? link(p.keyAt, 'Get a key from ' + p.label) + '. ' : '') + (view.app.encrypted ? 'Stored encrypted with this computer\'s key store.' : 'Stored on this computer, in a file only your user account can read.') +
      (a.hasKey[id] ? ' <button type="button" class="link" data-act="ai-forget">Remove the saved key</button>' : '') + '</p>';
    if (p.path) html += '<label>Where the tool is (leave empty to find it automatically) <input type="text" id="setPath" spellcheck="false" value="' + esc(a.cliPath || '') + '"></label>';
    const options = (chosen, suggested) => {
      const list = st ? st.models : [];
      const known = list.some(m => m.id === chosen);
      return '<option value="">' + (suggested ? 'Suggested: ' + esc(suggested) : list.length ? 'Choose a model…' : 'Check the connection to list models') + '</option>' +
        (chosen && !known ? '<option value="' + esc(chosen) + '" selected>' + esc(chosen) + '</option>' : '') +
        list.map(m => '<option value="' + esc(m.id) + '"' + (m.id === chosen ? ' selected' : '') + '>' + esc(m.label) + '</option>').join('');
    };
    html += '<label>Model for your questions <select id="setModel">' + options(mine.model || '', st && st.suggested.model) + '</select></label>' +
      '<label>Model for filing new merchants (a small, quick one is enough) <select id="setSmall">' + options(mine.small || '', st && (st.suggested.small || st.suggested.model)) + '</select></label>' +
      '<label>Or type a model name <input type="text" id="setTyped" spellcheck="false" placeholder="Only if it is not in the lists above"></label>';
    html += '<div class="srow-actions left"><button type="submit" class="btn tall primary"' + (aiBusy ? ' disabled' : '') + '>' + (aiBusy ? 'Checking…' : 'Save and check') + '</button>';
    if (st) html += st.ready ? '<span class="good-text">Connected' + (st.models.length ? ' · ' + st.models.length + (st.models.length === 1 ? ' model' : ' models') : '') + '</span>' : st.note ? '<span class="bad">' + esc(st.note) + '</span>' : '';
    html += '</div></form></div>';

    html += '<div class="card scard"><h2>What leaves this computer</h2>' + (p.local
      ? '<p class="muted"><strong>Nothing.</strong> ' + esc(p.label) + ' runs the model on this computer, so your questions and transactions stay here. Small local models read less at once, so the assistant gives them your newest 300 transactions plus the monthly totals for everything.</p>'
      : '<p class="muted">Only when you use the assistant, and only to ' + esc(p.label) + ':</p><ul class="plain"><li><strong>A question in Ask AI</strong> sends the question and your transactions (date, amount, category, account name, description).</li><li><strong>Suggest budgets</strong> sends category totals for each month. No merchants, no single transactions.</li><li><strong>Filing new merchants</strong> sends each new merchant\'s description and amount, with some of your existing merchant names as examples.</li></ul><p class="muted">Nothing is sent in the background otherwise, and the model can never change anything by itself.</p>') + '</div>';

    html += '<div class="card scard"><h2>What the AI should know</h2><p class="muted">Tell it about yourself in your own words, the way you would brief a new bookkeeper. It is added to every question, every budget suggestion and every filing of a new merchant.</p>' +
      '<form class="sform wide" id="notesForm"><textarea id="aiNotes" rows="5" maxlength="2000" data-typed="notes" placeholder="For example:&#10;I am paid on the 15th and on the last day of the month.&#10;Anything from the corner shop is groceries, not shopping.&#10;My rent goes out as an e-transfer on the 1st.">' + esc(typed.notes !== undefined ? typed.notes : a.notes || '') + '</textarea>' +
      '<div class="srow-actions left"><button type="submit" class="btn tall primary">Save</button><span class="muted">' + (p.local ? 'Stays on this computer, like everything else with ' + esc(p.label) + '.' : 'Goes to ' + esc(p.label) + ' with each request, along with the rest.') + '</span></div></form></div>';

    const mineP = a.prompts || {}, def = a.defaults || {}, changed = Boolean(mineP.chat || mineP.filing || mineP.budgets);
    const box = (key, title, hint) => '<label>' + title + (mineP[key] ? ' <em class="tag accent">Yours</em>' : '') + '<textarea rows="6" maxlength="8000" id="prompt-' + key + '" data-prompt="' + key + '" data-typed="' + key + '" spellcheck="false">' + esc(typed[key] !== undefined ? typed[key] : mineP[key] || def[key] || '') + '</textarea>' +
      '<span class="muted small">' + hint + (mineP[key] ? ' <button type="button" class="link" data-prompt-reset="' + key + '">Go back to the app\'s wording</button>' : '') + '</span></label>';
    html += '<details class="card scard adv"' + (changed || advOpen ? ' open' : '') + ' id="advBox"><summary><h2>Advanced: the AI\'s instructions</h2><span class="muted">' + (changed ? 'You have reworded some of these.' : 'Reword how the AI behaves in each of its three jobs.') + '</span></summary>' +
      '<p class="muted">These are the instructions the app gives the AI. Change the tone, the judgement or the detail. The app always adds its own part after yours: the rule that the AI may not use tools, your figures, and the exact shape of the reply it reads. So you can reword these freely without breaking anything, and an empty box goes back to the app\'s wording.</p>' +
      '<form class="sform wide" id="promptsForm">' +
      box('chat', 'Answering your questions (Ask AI)', 'How it should answer: tone, length, what to focus on.') +
      box('filing', 'Filing new merchants', 'How it should decide a category for a merchant it has not seen.') +
      box('budgets', 'Suggesting budgets', 'How it should work out a monthly cap for each category.') +
      '<div class="srow-actions left"><button type="submit" class="btn tall primary">Save instructions</button>' + (changed ? '<button type="button" class="link" data-act="prompts-reset">Go back to the app\'s wording for all three</button>' : '') + '</div></form></details>';

    html += '<div class="card scard"><h2>Filing new merchants</h2><label class="pick"><input type="checkbox" id="autoCat"' + (a.auto.on ? ' checked' : '') + '> When new transactions arrive, let the AI file merchants it has not seen before</label>' +
      '<p class="muted small">Merchants you already have keep their categories. Anything the AI files is marked "AI" in the list, can be undone, and a category you pick yourself always wins.</p></div>';
    return html;
  }
  const actions = () => '<div class="card scard"><div class="srow-actions left"><button type="button" class="btn tall primary" data-act="ai-off">Save</button><span class="muted">The assistant stays out of the way until you choose a provider.</span></div></div>';

  async function aiSave(form) {
    const id = (draft && draft.provider) || view.ai.provider;
    const body = { provider: id };
    const get = x => (form && form.querySelector('#' + x)) || null;
    if (get('setKey') && get('setKey').value.trim()) body.key = get('setKey').value.trim();
    if (get('setUrl')) body.baseUrl = get('setUrl').value.trim();
    if (get('setPath')) body.cliPath = get('setPath').value.trim();
    const typed = get('setTyped') ? get('setTyped').value.trim() : '';
    if (get('setModel')) body.model = typed || get('setModel').value;
    if (get('setSmall')) body.smallModel = get('setSmall').value;
    aiBusy = true; paint();
    try {
      await save({ ai: body });
      draft = null;
      aiStatus = id === 'off' ? null : await app.api('/api/ai/status?fresh=1');
      // The provider's own suggestion is saved when nothing was chosen, so the app has a model to use.
      if (aiStatus && aiStatus.ready && (!body.model || !body.smallModel)) {
        const fill = {};
        if (!body.model && aiStatus.suggested.model) fill.model = aiStatus.suggested.model;
        if (!body.smallModel && (aiStatus.suggested.small || aiStatus.suggested.model)) fill.smallModel = aiStatus.suggested.small || aiStatus.suggested.model;
        if (Object.keys(fill).length) await save({ ai: Object.assign({ provider: id }, fill) });
      }
      const chosen = view.ai.models[id] || {};
      say(id === 'off' ? 'AI is off.' : !aiStatus || !aiStatus.ready ? null : chosen.model || aiStatus.suggested.model ? 'Saved. ' + view.ai.providers.find(x => x.id === id).label + ' is ready: open Ask AI to try it.' : 'Connected. Now pick a model for your questions below, and save again.');
      await app.reload();
    } catch (e) { say(e.message, true); }
    aiBusy = false; paint();
    window.dispatchEvent(new Event('brooklet-ai'));
  }

  // ---------- categories ----------

  function categories() {
    const d = app.data(), groups = Object.keys(d.groups).filter(g => g !== 'transfer');
    const groupSelect = (value, attr) => '<select ' + attr + '>' + groups.map(g => '<option value="' + g + '"' + (g === value ? ' selected' : '') + '>' + esc(d.groups[g].label) + '</option>').join('') + '</select>';
    let html = '<div class="card scard"><h2>Add a category</h2><form class="cat-add" id="catAdd" autocomplete="off">' +
      '<input type="text" id="catEmoji" class="emoji" maxlength="8" value="🏷" aria-label="Icon">' +
      '<input type="text" id="catName" maxlength="40" placeholder="Name, for example Hobbies" aria-label="Name" required>' + groupSelect('other', 'id="catGroup" aria-label="Group"') +
      '<button type="submit" class="btn tall primary">Add</button></form></div>';
    html += '<div class="card scard"><h2>Your categories</h2><p class="muted">Rename any category, change its icon, or move it to another group. Changes apply everywhere straight away.</p>';
    groups.forEach(g => {
      const list = d.categories.filter(c => c.group === g && !c.fixed);
      if (!list.length) return;
      html += '<h3 class="cat-group"><i style="background:' + esc(d.groups[g].color) + '"></i>' + esc(d.groups[g].label) + '</h3><div class="cat-list">' + list.map(c =>
        '<div class="cat-row" data-code="' + esc(c.code) + '"><input type="text" class="emoji" maxlength="8" value="' + esc(c.emoji) + '" data-cat="emoji" aria-label="Icon for ' + esc(c.label) + '">' +
        '<input type="text" maxlength="40" value="' + esc(c.label) + '" data-cat="label" aria-label="Name">' + groupSelect(c.group, 'data-cat="group" aria-label="Group for ' + esc(c.label) + '"') +
        (c.added ? '<button type="button" class="link danger" data-cat-remove="' + esc(c.code) + '">Remove</button>' : c.edited ? '<button type="button" class="link" data-cat-reset="' + esc(c.code) + '">Reset</button>' : '<span></span>') + '</div>').join('') + '</div>';
    });
    return html + '</div>';
  }

  // ---------- rules ----------

  const WHEN = { any: 'money in or out', out: 'money out', 'in': 'money in' };
  // What the rule being typed would catch, as the line under the form.
  function previewText() {
    const pv = rule.preview;
    return pv ? (pv.count ? 'Matches ' + app.comma(pv.count) + (pv.count === 1 ? ' transaction' : ' transactions') + ' you have now: ' + esc(pv.examples.join(', ')) + (pv.count > pv.examples.length ? '…' : '') : 'Matches nothing you have now. It will still apply to new transactions.') : 'Upper and lower case do not matter. Type a few letters to see what a rule would catch.';
  }
  function rules() {
    const d = app.data(), list = d.rules || [];
    let html = '<div class="card scard"><h2>Add a rule</h2><p class="muted">A rule files transactions by what their description says, now and whenever new ones arrive. Use one when the bank, or the AI, keeps getting something wrong.</p>' +
      '<form class="rule-form" id="ruleForm" autocomplete="off">' +
      '<label>When the description contains <input type="text" id="ruleText" maxlength="80" placeholder="for example: corner shop" value="' + esc(rule.text) + '" required></label>' +
      '<label>and it is <select id="ruleWhen">' + Object.keys(WHEN).map(k => '<option value="' + k + '"' + (rule.when === k ? ' selected' : '') + '>' + WHEN[k] + '</option>').join('') + '</select></label>' +
      '<label>file it under <select id="ruleCat" class="cat-pick" required><option value="">Choose a category…</option>' + app.categoryOptions(c => c.code === rule.category) + '</select></label>' +
      '<button type="submit" class="btn tall primary">Add rule</button></form>' +
      '<p class="muted small" id="rulePreview" aria-live="polite">' + previewText() + '</p></div>';
    html += '<div class="card scard"><h2>Your rules</h2>';
    if (!list.length) html += '<p class="muted">None yet. You can also ask the assistant: “always file the corner shop under groceries”.</p>';
    else html += '<div class="srows">' + list.map(r => '<div class="srow"><div class="srow-main"><strong>“' + esc(r.text) + '” <span class="arrow" aria-hidden="true">→</span> ' + esc(r.emoji + ' ' + r.label) + '</strong>' +
      '<span>' + esc(WHEN[r.when] || WHEN.any) + ' · ' + (r.count ? 'files ' + app.comma(r.count) + (r.count === 1 ? ' transaction' : ' transactions') : 'nothing to file right now') + '</span></div>' +
      '<div class="srow-actions"><button type="button" class="btn danger" data-rule-remove="' + esc(r.id) + '">Remove</button></div></div>').join('') + '</div>';
    html += '</div>';
    html += '<div class="card scard"><h2>How a category is decided</h2><ol class="plain ladder">' +
      '<li><strong>Your own pick.</strong> A category you chose for a transaction, or for a merchant, always wins.</li>' +
      '<li><strong>Your rules.</strong> When two match, the one with the longer text wins.</li>' +
      '<li><strong>The AI,</strong> if you turned on filing of new merchants. Anything it files is marked AI.</li>' +
      '<li><strong>Your bank.</strong> The category that came with the transaction.</li>' +
      '<li><strong>Built-in keywords,</strong> for files and banks that send no category at all.</li></ol></div>';
    return html;
  }

  let previewTimer = null;
  function rulePreview() {
    clearTimeout(previewTimer);
    previewTimer = setTimeout(async () => {
      const text = rule.text.trim();
      try { rule.preview = text.length < 2 ? null : await app.api('/api/rules', { preview: { text: text, when: rule.when } }); } catch (e) { rule.preview = null; }
      const line = $('rulePreview');
      if (tab === 'rules' && line) line.innerHTML = previewText();
    }, 250);
  }

  async function catChange(body, done) {
    try { await app.api('/api/categories', body); await app.reload(); say(done); }
    catch (e) { say(e.message, true); }
    paint();
  }

  // ---------- general, data, about ----------

  function general() {
    const g = view.general;
    return '<div class="card scard"><h2>Currency</h2><label>Show amounts in <select id="currency">' + g.currencies.map(c => '<option value="' + c + '"' + (c === g.currency ? ' selected' : '') + '>' + c + '</option>').join('') + '</select></label>' +
      '<p class="muted small">This only changes the symbol. Amounts are shown as your bank sent them; nothing is converted.</p></div>' +
      '<div class="card scard"><h2>Merchant logos</h2><label class="pick"><input type="checkbox" id="logos"' + (g.logos ? ' checked' : '') + '> Show a logo beside well-known merchants</label>' +
      '<p class="muted small">Off by default. When on, your browser loads each known merchant\'s icon from that merchant\'s own website, so those sites see a request from you.</p></div>';
  }

  function data() {
    const a = view.app, d = app.data();
    return '<div class="card scard"><h2>Where your data is</h2><p class="muted">Everything is kept in one folder on this computer:</p><p><code class="path">' + esc(a.dataDir) + '</code></p>' +
      '<p class="muted small">' + d.transactions.length + ' transactions from ' + d.items.length + (d.items.length === 1 ? ' account' : ' accounts') + '. There is no account to sign in to and no server of ours: the app talks only to Plaid for your bank data and to the AI provider you chose, if any.</p></div>' +
      '<div class="card scard"><h2>Back up and restore</h2><p class="muted">A backup is one file holding your transactions, categories, budgets and settings. It does not hold your API keys. It does hold the tokens of your bank connections, so keep it somewhere private.</p>' +
      '<div class="srow-actions left"><button type="button" class="btn tall" data-act="backup">Save a backup…</button><button type="button" class="btn tall" data-act="restore-pick">Restore from a backup…</button></div></div>' +
      '<div class="card scard"><h2>Erase everything</h2><p class="muted">Disconnects your banks at Plaid and deletes every transaction, category, budget, setting and saved key from this computer. This cannot be undone.</p>' +
      '<div class="srow-actions left"><input type="text" id="eraseWord" placeholder="Type erase to confirm" autocomplete="off" aria-label="Type erase to confirm"><button type="button" class="btn tall danger" data-act="erase">Erase everything</button></div></div>';
  }

  function about() {
    const a = view.app;
    // Versions before 1.0 are betas, and say so.
    const beta = /^0\./.test(String(a.version));
    return '<div class="card scard"><h2>' + esc(a.name) + (beta ? ' <span class="tag accent">Beta</span>' : '') + '</h2><p class="muted">Version ' + esc(a.version) + (a.desktop ? ' · desktop app' : ' · running from a terminal') + '</p>' +
      (beta ? '<p><strong>Brooklet is in beta.</strong> It works, but it is young: expect rough edges, and save a backup now and then, under <strong>Your data</strong>. A stable 1.0 is being worked on, and reports of what breaks are welcome.</p>' : '') +
      '<p>A simple, private way to see where your money goes. Free and open source, under the MIT licence.</p>' +
      '<ul class="plain"><li><strong>Local.</strong> Your data lives in a folder on this computer and nowhere else.</li><li><strong>Yours.</strong> Bank connections use your own Plaid keys; the AI is whichever provider you pick, or none.</li><li><strong>Open.</strong> Read the code, change it, or report a problem on GitHub.</li></ul>' +
      '<p>' + link('https://github.com/nitish20899/' + a.repo, 'Project page on GitHub') + '</p></div>';
  }

  // ---------- painting ----------

  // `quiet` is a repaint nobody asked for (new data arriving): half-typed text stays as it is.
  function paint(quiet) {
    if ($('settingsPage').hidden || !view || !app.data()) return;
    $('sTabs').innerHTML = TABS.map(t => '<button type="button" role="tab" class="stab" data-tab="' + t[0] + '" aria-selected="' + (t[0] === tab) + '">' + t[1] + '</button>').join('');
    const body = { ai: ai, categories: categories, rules: rules, general: general, data: data, about: about }[tab]();
    const back = app.typing($('sBody'), quiet === true);
    $('sBody').innerHTML = (flash ? '<div class="notice' + (flash.error ? ' error' : '') + '" role="status">' + esc(flash.text) + '</div>' : '') + body;
    back();
    flash = null;
  }

  async function open(part) {
    if (part && TABS.some(t => t[0] === part)) tab = part;
    try { await load(); if (tab === 'ai' && !aiStatus && view.ai.provider !== 'off') app.api('/api/ai/status').then(s => { aiStatus = s; paint(true); }, () => {}); }
    catch (e) { say(e.message, true); }
    paint();
  }

  const readFile = file => new Promise((resolve, reject) => { const r = new FileReader(); r.onload = () => resolve(String(r.result)); r.onerror = () => reject(new Error('That file could not be read.')); r.readAsText(file); });

  // ---------- events ----------

  $('sTabs').addEventListener('click', e => {
    const b = e.target.closest('[data-tab]');
    if (!b) return;
    tab = b.getAttribute('data-tab'); draft = null;
    try { history.replaceState(null, '', location.pathname + location.search + '#settings/' + tab); } catch (err) { /* the address just stays as it was */ }
    open(tab);
  });

  $('sBody').addEventListener('click', async e => {
    const el = e.target.closest('[data-act], [data-cat-remove], [data-cat-reset], [data-rule-remove], [data-prompt-reset]');
    if (!el) return;
    if (el.hasAttribute('data-rule-remove')) {
      try { await app.api('/api/rules', { remove: el.getAttribute('data-rule-remove') }); await app.reload(); say('Rule removed. What it filed went back to automatic.'); }
      catch (err) { say(err.message, true); }
      return paint();
    }
    if (el.hasAttribute('data-prompt-reset')) {
      const body = {}; body[el.getAttribute('data-prompt-reset')] = '';
      advOpen = true; delete typed[el.getAttribute('data-prompt-reset')];
      try { await save({ aiPrompts: body }); say('Back to the app\'s wording.'); } catch (err) { say(err.message, true); }
      return paint();
    }
    if (el.hasAttribute('data-cat-remove')) return catChange({ remove: el.getAttribute('data-cat-remove') }, 'Category removed. Its transactions went back to automatic.');
    if (el.hasAttribute('data-cat-reset')) return catChange({ reset: el.getAttribute('data-cat-reset') }, 'Back to the built-in name, icon and group.');
    const act = el.getAttribute('data-act');
    try {
      if (act === 'prompts-reset') { advOpen = true; ['chat', 'filing', 'budgets'].forEach(k => { delete typed[k]; }); await save({ aiPrompts: { chat: '', filing: '', budgets: '' } }); say('Back to the app\'s wording for all three.'); return paint(); }
      if (act === 'ai-off') return aiSave(null);
      if (act === 'ai-forget') { await save({ ai: { provider: (draft && draft.provider) || view.ai.provider, key: '' } }); aiStatus = null; say('The saved key was removed.'); return paint(); }
      if (act === 'backup') {
        const b = await app.api('/api/backup', {});
        const saved = await app.saveFile(view.app.name.toLowerCase().replace(/[^a-z0-9]+/g, '-') + '-backup-' + app.data().today + '.json', JSON.stringify(b), 'application/json');
        if (saved && app.desktop()) { say('Backup saved. Keep it somewhere private.'); paint(); }
        return;
      }
      if (act === 'restore-pick') return $('restoreFile').click();
      if (act === 'erase') {
        if (($('eraseWord').value || '').trim().toLowerCase() !== 'erase') { say('Type the word erase in the box first.', true); return paint(); }
        await app.api('/api/erase', { confirm: 'erase' });
        try { sessionStorage.clear(); } catch (err) { /* nothing saved */ }
        location.hash = ''; location.reload();
      }
    } catch (err) { say(err.message, true); paint(); }
  });

  $('sBody').addEventListener('submit', async e => {
    e.preventDefault();
    try {
      if (e.target.id === 'notesForm') {
        await save({ aiNotes: $('aiNotes').value });
        delete typed.notes;
        say(view.ai.notes ? 'Saved. The AI is told this from now on.' : 'Cleared. The AI is told nothing extra.');
      } else if (e.target.id === 'promptsForm') {
        const body = {};
        Array.prototype.forEach.call(e.target.querySelectorAll('[data-prompt]'), t => { body[t.getAttribute('data-prompt')] = t.value; });
        advOpen = true;
        await save({ aiPrompts: body });
        ['chat', 'filing', 'budgets'].forEach(k => { delete typed[k]; });
        say('Saved. The AI follows your wording from the next request.');
      } else if (e.target.id === 'ruleForm') {
        const r = await app.api('/api/rules', { add: { text: $('ruleText').value, when: $('ruleWhen').value, category: $('ruleCat').value } });
        rule = { text: '', when: 'any', category: '', preview: null };
        await app.reload();
        say(r.replaced ? 'That rule was already there, so it now points at the new category.' : 'Rule added. Transactions it matches are filed straight away.');
      } else if (e.target.id === 'aiForm') return aiSave(e.target);
      else if (e.target.id === 'catAdd') return catChange({ add: { label: $('catName').value, emoji: $('catEmoji').value, group: $('catGroup').value } }, 'Category added. Pick it for a transaction from the list on the Cash flow page.');
    } catch (err) { say(err.message, true); }
    paint();
  });

  $('sBody').addEventListener('change', async e => {
    const t = e.target;
    try {
      if (t.name === 'provider') { draft = { provider: t.value }; aiStatus = null; return paint(); }
      if (t.id === 'autoCat') { await save({ autoCat: t.checked }); return app.reload(); }
      if (t.id === 'currency') { await save({ currency: t.value }); await app.reload(); say('Amounts are now shown in ' + t.value + '.'); return paint(); }
      if (t.id === 'logos') { await save({ logos: t.checked }); return app.reload(); }
      if (t.id === 'ruleWhen') { rule.when = t.value; return rulePreview(); }
      if (t.id === 'ruleCat') { rule.category = t.value; return; }
      if (t.hasAttribute('data-cat')) {
        const row = t.closest('[data-code]'), edit = { code: row.getAttribute('data-code') };
        edit[t.getAttribute('data-cat')] = t.value;
        return catChange({ edit: edit }, 'Saved.');
      }
    } catch (err) { say(err.message, true); paint(); }
  });

  $('sBody').addEventListener('input', e => {
    const t = e.target, key = t.getAttribute && t.getAttribute('data-typed');
    if (t.id === 'ruleText') { rule.text = t.value; rulePreview(); }
    else if (key) typed[key] = t.value; // kept until it is saved, so no repaint can lose it
  });
  $('sBody').addEventListener('toggle', e => { if (e.target.id === 'advBox') advOpen = e.target.open; }, true);

  $('restoreFile').addEventListener('change', async () => {
    const file = $('restoreFile').files[0];
    $('restoreFile').value = '';
    if (!file) return;
    try {
      const backup = JSON.parse(await readFile(file));
      if (!(await app.ask('Replace everything in the app with this backup from ' + String(backup.exported || 'an unknown date').slice(0, 10) + '? What is here now will be gone.', 'Replace everything'))) return;
      const r = await app.api('/api/restore', { backup: backup });
      await app.reload();
      say('Restored ' + r.transactions + ' transactions. API keys are not part of a backup: add them again on the Accounts page and in Settings > AI if you use them.');
    } catch (e) { say(e instanceof SyntaxError ? 'That file is not a backup made by this app.' : e.message, true); }
    await load(); paint();
  });

  window.addEventListener('brooklet-page', e => { if (e.detail && e.detail.page === 'settings') open(e.detail.part); });
  window.addEventListener('brooklet-data', () => paint(true));
  app.ready.then(() => { if (!$('settingsPage').hidden) open(); });
})();
