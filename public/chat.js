(function () {
  'use strict';

  // The "Ask AI" panel. It talks to /api/ai/* on this computer, and the app passes each question to the
  // AI provider chosen in Settings. Changes the model proposes are listed for you to apply.

  const app = window.brooklet;
  if (!app) return;
  const $ = id => document.getElementById(id);
  const esc = app.esc;
  const KEY = 'brooklet-ai-chat';
  const TRY = ['Where did my money go this period?', 'How does this month compare with last month?', 'Which subscriptions am I paying for?', 'Does anything look miscategorised?', 'Suggest a monthly budget for each category.'];

  const st = { open: false, status: null, messages: [], waiting: null };
  try { const saved = JSON.parse(sessionStorage.getItem(KEY) || '[]'); if (Array.isArray(saved)) st.messages = saved; } catch (e) { /* start empty */ }
  const keep = () => { try { sessionStorage.setItem(KEY, JSON.stringify(st.messages.slice(-60))); } catch (e) { /* storage is optional */ } };
  const pref = (name, value) => {
    try { if (value === undefined) return localStorage.getItem('brooklet-ai-' + name) || ''; localStorage.setItem('brooklet-ai-' + name, value); } catch (e) { /* optional */ }
    return '';
  };

  // ---------- text ----------

  // A small, safe subset of Markdown: paragraphs, lists, tables as fixed-width text, **bold**, `code`.
  function rich(text) {
    const inline = s => esc(s).replace(/\*\*([^*\n]+)\*\*/g, '<strong>$1</strong>').replace(/`([^`\n]+)`/g, '<code>$1</code>');
    const out = [];
    let list = null, para = [], pre = [];
    const flush = () => {
      if (para.length) { out.push('<p>' + para.map(inline).join('<br>') + '</p>'); para = []; }
      if (list) { out.push('<' + list.tag + '>' + list.items.map(i => '<li>' + inline(i) + '</li>').join('') + '</' + list.tag + '>'); list = null; }
      if (pre.length) { out.push('<pre>' + esc(pre.join('\n')) + '</pre>'); pre = []; }
    };
    let fenced = false;
    String(text || '').split('\n').forEach(raw => {
      const line = raw.replace(/\s+$/, '');
      if (/^\s*```/.test(line)) { if (fenced) { fenced = false; flush(); } else { flush(); fenced = true; } return; }
      if (fenced) { pre.push(line); return; }
      const bullet = line.match(/^\s*[-*•]\s+(.*)$/), number = line.match(/^\s*\d+[.)]\s+(.*)$/);
      if (bullet || number) {
        const tag = bullet ? 'ul' : 'ol';
        if (para.length || pre.length || (list && list.tag !== tag)) flush();
        if (!list) list = { tag: tag, items: [] };
        list.items.push((bullet || number)[1]);
      } else if (/^\s*\|.*\|\s*$/.test(line)) {
        if (para.length || list) flush();
        if (!/^\s*\|[\s:|-]+\|\s*$/.test(line)) pre.push(line.trim());
      } else if (!line.trim()) flush();
      else {
        if (list || pre.length) flush();
        const head = line.match(/^\s*#{1,6}\s+(.*)$/);
        if (head) { flush(); out.push('<p><strong>' + inline(head[1].replace(/\*\*/g, '')) + '</strong></p>'); } else para.push(line);
      }
    });
    flush();
    return out.join('');
  }

  const plural = (n, word) => n + ' ' + word + (n === 1 ? '' : 's');

  // ---------- drawing ----------

  function actionsHtml(m, i) {
    if (!m.actions || !m.actions.length) return '';
    if (m.state === 'applied') return '<div class="ai-actions"><div class="done">' + esc(m.result || 'Applied.') + '</div></div>';
    if (m.state === 'dismissed') return '<div class="ai-actions"><div class="done">Dismissed. Nothing was changed.</div></div>';
    const on = m.actions.filter(a => a.on !== false).length;
    return '<div class="ai-actions" data-msg="' + i + '"><div class="ai-actions-title">Proposed changes</div>' +
      m.actions.map((a, j) => '<label class="ai-action"><input type="checkbox" data-pick="' + j + '"' + (a.on !== false ? ' checked' : '') + (m.state === 'busy' ? ' disabled' : '') + '><span>' + esc(a.summary) + '</span></label>').join('') +
      (m.skipped ? '<div class="done">' + plural(m.skipped, 'suggested change') + ' could not be matched to your data and ' + (m.skipped === 1 ? 'was' : 'were') + ' left out.</div>' : '') +
      (m.problem ? '<div class="done">' + esc(m.problem) + '</div>' : '') +
      '<div class="ai-actions-foot"><button type="button" class="btn tall primary" data-apply' + (on && m.state !== 'busy' ? '' : ' disabled') + '>' + (m.state === 'busy' ? 'Applying…' : 'Apply ' + plural(on, 'change')) + '</button>' +
      '<button type="button" class="btn tall" data-dismiss' + (m.state === 'busy' ? ' disabled' : '') + '>Dismiss</button></div></div>';
  }

  function draw(stick) {
    const log = $('chatLog');
    const nearEnd = stick || log.scrollHeight - log.scrollTop - log.clientHeight < 80;
    let html = '';
    if (!st.messages.length && !st.waiting) {
      html = '<div class="chat-empty"><p>Ask anything about your transactions, or ask for a change, such as a new name or category, a different date or amount, or removing a transaction.</p>' +
        TRY.map(t => '<button type="button" class="chat-try" data-try="' + esc(t) + '">' + esc(t) + '</button>').join('') + '</div>';
    }
    st.messages.forEach((m, i) => {
      if (m.role === 'user') html += '<div class="msg user">' + esc(m.text) + '</div>';
      else if (m.error) html += '<div class="msg ai error">' + esc(m.text) + '</div>';
      else html += '<div class="msg ai">' + rich(m.text) + actionsHtml(m, i) + (m.meta ? '<div class="meta">' + esc(m.meta) + '</div>' : '') + '</div>';
    });
    if (st.waiting) html += '<div class="msg wait"><span id="chatWait">Thinking…</span><button type="button" class="link" id="chatStop">Stop</button></div>';
    log.innerHTML = html;
    if (nearEnd) log.scrollTop = log.scrollHeight;
    $('chatNew').disabled = Boolean(st.waiting) || !st.messages.length;
    lock();
  }

  // Ready to take a question: a provider is chosen, it answered when last checked, and there is data.
  const usable = () => Boolean(st.status && st.status.available && st.status.ready !== false);
  function lock() {
    const blocked = !usable() || app.mode() !== 'live';
    $('chatInput').disabled = blocked;
    $('chatSend').disabled = blocked || Boolean(st.waiting) || !$('chatInput').value.trim();
  }

  function warn() {
    const el = $('chatWarn'), s = st.status;
    let text = '', buttons = '';
    const toSettings = ' <button type="button" class="link" data-chat-go="settings:ai">Open Settings</button>';
    if (!s) text = '';
    else if (app.mode() !== 'live') text = 'Add an account first: the assistant answers from your own transactions.';
    else if (s.provider && s.provider.id === 'off') { text = 'The assistant is off. Choose an AI provider to use it: one in the cloud with your own key, or a free one that runs on this computer.'; buttons = toSettings; }
    else if (!usable()) { text = s.note || 'The AI provider is not ready.'; buttons = ' <button type="button" class="link" id="chatRecheck">Check again</button>' + toSettings; }
    el.hidden = !text;
    el.innerHTML = text ? esc(text) + buttons : '';
    const p = s && s.provider;
    $('chatNote').textContent = !p || p.id === 'off' ? 'Nothing is changed until you approve it.'
      : p.local ? p.label + ' runs on this computer, so your question and transactions stay here. Nothing is changed until you approve it.'
      : 'Your question and your transactions go to ' + p.label + '. Nothing is changed until you approve it.';
  }

  function fill(select, list, saved, usual) {
    select.innerHTML = '<option value="">Default' + (usual ? ' (' + esc(usual) + ')' : '') + '</option>' + list.map(o => '<option value="' + esc(o.id) + '">' + esc(o.label) + '</option>').join('');
    if (saved && list.some(o => o.id === saved)) select.value = saved;
  }

  // What was last picked here is remembered for each provider apart.
  const mine = name => name + ':' + ((st.status && st.status.provider && st.status.provider.id) || '');

  async function check(fresh) {
    try { st.status = await app.api('/api/ai/status' + (fresh ? '?fresh=1' : '')); }
    catch (e) { st.status = { available: false, ready: false, provider: null, models: [], efforts: [], note: e.message }; }
    const usual = st.status.model || (st.status.suggested && st.status.suggested.model) || '';
    const known = (st.status.models || []).filter(m => m.id === usual)[0];
    fill($('aiModel'), st.status.models || [], pref(mine('model')), known ? known.label : usual);
    $('aiModel').disabled = !(st.status.models || []).length;
    efforts();
    warn(); lock();
  }

  // The Thinking menu lists what the chosen model offers; with the Default model, the general levels.
  function efforts() {
    const menu = $('aiEffort');
    const chosen = $('aiModel').value || (st.status && (st.status.model || (st.status.suggested && st.status.suggested.model))) || '';
    const m = ((st.status && st.status.models) || []).filter(x => x.id === chosen)[0];
    const list = m ? m.efforts : ((st.status && st.status.efforts) || []);
    fill(menu, list, pref(mine('effort')));
    menu.disabled = Boolean(m) && !list.length;
    const usual = m && m.first ? list.filter(e => e.id === m.first)[0] : null;
    if (usual) menu.options[0].textContent = 'Default (' + usual.label + ')';
  }

  // ---------- opening and closing ----------

  function show(on) {
    st.open = on;
    $('chat').hidden = !on;
    ['aiBtn', 'aiTop'].forEach(id => $(id).setAttribute('aria-expanded', on ? 'true' : 'false'));
    try { sessionStorage.setItem(KEY + '-open', on ? '1' : ''); } catch (e) { /* optional */ }
    app.redraw();
    if (on) { draw(true); (st.status ? Promise.resolve() : check(false)).then(() => app.ready).then(() => { warn(); lock(); if (st.open && !$('chatInput').disabled) $('chatInput').focus(); }); }
  }
  ['aiBtn', 'aiTop'].forEach(id => $(id).addEventListener('click', () => { show(!st.open); if (!st.open) $(id).focus(); }));
  $('chatClose').addEventListener('click', () => { show(false); $('aiBtn').focus(); });
  $('chat').addEventListener('keydown', e => { if (e.key === 'Escape' && !st.waiting) { show(false); $('aiBtn').focus(); } });
  $('chatNew').addEventListener('click', () => { st.messages = []; keep(); draw(true); $('chatInput').focus(); });
  $('aiModel').addEventListener('change', () => { pref(mine('model'), $('aiModel').value); efforts(); });
  $('aiEffort').addEventListener('change', () => pref(mine('effort'), $('aiEffort').value));
  $('chatWarn').addEventListener('click', async e => {
    if (!e.target.closest('#chatRecheck')) return;
    e.target.disabled = true; e.target.textContent = 'Checking…';
    await check(true);
    if (!$('chatInput').disabled) $('chatInput').focus();
  });

  // ---------- asking ----------

  // What the model is told about earlier turns, including what became of the changes it proposed.
  function history() {
    return st.messages.filter(m => !m.error).map(m => {
      let text = m.text;
      if (m.role === 'assistant' && m.actions && m.actions.length) {
        text += '\n(Proposed changes: ' + m.actions.map(a => a.summary).join('; ') + '. ' +
          (m.state === 'applied' ? 'The user applied: ' + (m.result || 'them') : m.state === 'dismissed' ? 'The user dismissed them.' : 'Not applied yet.') + ')';
      }
      return { role: m.role, text: text };
    });
  }

  async function ask(text) {
    if (st.waiting || !text.trim()) return;
    st.messages.push({ role: 'user', text: text.trim() });
    const stop = new AbortController(), began = Date.now();
    const model = $('aiModel'), effort = $('aiEffort');
    st.waiting = { stop: stop, timer: setInterval(() => { const el = $('chatWait'); if (el) el.textContent = 'Thinking… ' + Math.round((Date.now() - began) / 1000) + 's'; }, 1000) };
    $('chatInput').value = ''; size();
    keep(); draw(true);
    let message;
    try {
      const res = await fetch('/api/ai/chat', {
        method: 'POST', signal: stop.signal,
        headers: { 'Content-Type': 'application/json', 'X-Requested-With': 'local-app' },
        body: JSON.stringify({ messages: history(), model: model.value, effort: effort.value, view: app.view() })
      });
      const json = await res.json().catch(() => ({}));
      if (!res.ok) {
        if (['AI_SIGN_IN', 'AI_MISSING', 'AI_KEY', 'AI_UNREACHABLE', 'AI_OFF', 'AI_NO_MODEL'].indexOf(json.code) >= 0) check(true);
        throw new Error(json.error || 'The assistant could not answer (' + res.status + ').');
      }
      const level = { none: 'No', low: 'Low', medium: 'Medium', high: 'High', xhigh: 'Extra high', max: 'Max' }[json.effort];
      const bits = [model.value ? model.options[model.selectedIndex].text : json.model || '', level ? level + ' thinking' : '', Math.max(1, Math.round((Date.now() - began) / 1000)) + 's'];
      message = { role: 'assistant', text: json.reply || '', actions: (json.actions || []).map(a => Object.assign({ on: true }, a)), skipped: json.skipped || 0, state: 'open', meta: bits.filter(Boolean).join(' · ') };
      if (json.left) message.meta += ' · oldest ' + plural(json.left, 'transaction') + ' not included';
    } catch (e) {
      message = e.name === 'AbortError' ? { role: 'assistant', error: true, text: 'Stopped.' }
        : { role: 'assistant', error: true, text: e instanceof TypeError ? 'The local app is not responding. Is it still running?' : e.message };
    }
    clearInterval(st.waiting.timer);
    st.waiting = null;
    st.messages.push(message);
    keep(); draw(true);
    if (st.open && !$('chatInput').disabled) $('chatInput').focus();
  }

  function size() { const t = $('chatInput'); t.style.height = 'auto'; t.style.height = Math.min(160, Math.max(44, t.scrollHeight + 2)) + 'px'; }
  $('chatInput').addEventListener('input', () => { size(); lock(); });
  $('chatInput').addEventListener('keydown', e => {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); if (!$('chatSend').disabled) ask($('chatInput').value); }
  });
  $('chatForm').addEventListener('submit', e => { e.preventDefault(); if (!$('chatSend').disabled) ask($('chatInput').value); });

  // ---------- the log: suggestions, Stop, applying changes ----------

  $('chatLog').addEventListener('change', e => {
    const box = e.target.closest('[data-pick]');
    if (!box) return;
    const m = st.messages[Number(box.closest('[data-msg]').getAttribute('data-msg'))];
    m.actions[Number(box.getAttribute('data-pick'))].on = box.checked;
    keep(); draw();
  });

  $('chatLog').addEventListener('click', async e => {
    const tryIt = e.target.closest('[data-try]');
    if (tryIt) { if (!$('chatInput').disabled) ask(tryIt.getAttribute('data-try')); return; }
    if (e.target.closest('#chatStop')) { if (st.waiting) st.waiting.stop.abort(); return; }
    const card = e.target.closest('[data-msg]');
    if (!card) return;
    const m = st.messages[Number(card.getAttribute('data-msg'))];
    if (e.target.closest('[data-dismiss]')) { m.state = 'dismissed'; keep(); draw(); return; }
    if (!e.target.closest('[data-apply]')) return;
    const chosen = m.actions.filter(a => a.on !== false);
    if (!chosen.length) return;
    m.state = 'busy'; m.problem = ''; draw();
    try {
      const r = await app.api('/api/ai/apply', { actions: chosen });
      m.state = 'applied';
      // Budget changes are counted apart from changes to transactions, so the sentence says what happened.
      const caps = chosen.filter(a => a.type === 'set_budget' || a.type === 'remove_budget').length, made = r.created || 0, made2 = r.rules || 0, rows = Math.max(0, r.changed - caps);
      m.result = 'Applied ' + plural(r.applied, 'change') + ': ' + [made ? made + (made === 1 ? ' category' : ' categories') + ' created' : '', made2 ? plural(made2, 'rule') + ' added' : '', rows || (!caps && !made && !made2) ? plural(rows, 'transaction') + ' updated' : '', caps ? plural(caps, 'budget') + ' updated' : ''].filter(Boolean).join(', ') + '.' +
        (r.skipped ? ' ' + plural(r.skipped, 'change') + ' no longer matched and ' + (r.skipped === 1 ? 'was' : 'were') + ' skipped.' : '') +
        (r.deleted && r.deleted.length ? ' Deleted ones can be brought back with "Restore deleted" under the summary.' : '');
      await app.reload();
    } catch (err) { m.state = 'open'; m.problem = err.message; }
    keep(); draw();
  });

  // A link in the warning that opens Settings; and a fresh look after the provider is changed there.
  $('chatWarn').addEventListener('click', e => {
    const go = e.target.closest('[data-chat-go]');
    if (!go) return;
    const to = go.getAttribute('data-chat-go').split(':');
    if (window.matchMedia && window.matchMedia('(max-width: 1100px)').matches) show(false);
    app.goto(to[0], to[1]);
  });
  window.addEventListener('brooklet-ai', () => check(true));
  window.addEventListener('brooklet-data', () => { if (st.status) { warn(); lock(); } });

  draw(true);
  let wasOpen = '';
  try { wasOpen = sessionStorage.getItem(KEY + '-open'); } catch (e) { /* optional */ }
  if (wasOpen) app.ready.then(() => show(true));
})();
