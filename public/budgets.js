(() => {
  'use strict';

  // The Budgets page (a monthly cap per spending category, with AI suggestions) and the "AI filing"
  // menu above the transactions. Both read the same data as the chart, through window.brooklet.

  const app = window.brooklet;
  if (!app) return;
  const $ = id => document.getElementById(id);
  const esc = app.esc, money = app.money, tidy = app.tidy;
  const MON = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  const monthName = k => MON[+k.slice(5, 7) - 1];
  const sum = (list, f) => list.reduce((a, x) => a + f(x), 0);

  let ideas = null;   // what the AI suggested: { map: { code: { amount, why } }, advice, meta }
  let asking = null;  // set while the AI is thinking, so it can be stopped
  const added = {};   // categories given a row by hand this visit

  // ---------- budgets page ----------

  function rows() {
    const d = app.data(), stats = {};
    d.spending.cats.forEach(c => { stats[c.code] = c; });
    return d.categories.filter(c => c.kind === 'expense').map(c => {
      const s = stats[c.code] || { months: {}, avg: 0, high: 0, now: 0 };
      return {
        code: c.code, label: c.label, emoji: c.emoji, group: c.group, months: s.months, avg: s.avg, high: s.high, now: s.now,
        cap: d.budgets[c.code] > 0 ? d.budgets[c.code] : null, idea: (ideas && ideas.map[c.code]) || null
      };
    });
  }
  const active = r => r.cap !== null || r.idea || added[r.code] || r.avg > 0.004 || r.now > 0.004 || Object.keys(r.months).some(m => r.months[m] > 0.004);

  // Spent against a cap: the filled part is what is used, and the marker sits where the spending has got to.
  // Over the cap, the red end is the overspend and the marker is at the far end.
  function meter(used, cap, color) {
    const over = used - cap, isOver = over > 0.004, pct = isOver ? cap / used * 100 : (cap > 0 ? Math.min(100, Math.max(0, used) / cap * 100) : 0);
    return '<span class="bmeter"><i style="width:' + pct.toFixed(1) + '%;background:' + color + '"></i>' + (isOver ? '<u style="width:' + (100 - pct).toFixed(1) + '%"></u>' : '') +
      '<b style="left:clamp(2px,' + (isOver ? 100 : pct).toFixed(1) + '%,calc(100% - 2px))"></b></span>' +
      '<span class="bstate' + (isOver ? ' over' : '') + '">' + (isOver ? '▲ ' + tidy(over) + ' over' : tidy(-over) + ' left') + '</span>';
  }

  function paint() {
    const d = app.data();
    if (!d || $('budgetPage').hidden) return;
    const sp = d.spending, G = d.groups, all = rows(), shown = all.filter(active);
    const today = d.today, day = +today.slice(8, 10), dim = new Date(+today.slice(0, 4), +today.slice(5, 7), 0).getDate();
    const capped = all.filter(r => r.cap !== null), capTotal = sum(capped, r => r.cap), usedNow = sum(capped, r => Math.max(0, r.now));
    const loose = shown.filter(r => r.cap === null && r.avg > 0.004), looseTotal = sum(loose, r => r.avg);
    const basis = sp.basis.map(monthName);
    const basisText = sp.exact
      ? 'The average is of ' + (basis.length > 1 ? basis.slice(0, -1).join(', ') + ' and ' + basis[basis.length - 1] : basis[0]) + ', the whole months you have transactions for.'
      : 'There is not a whole month of transactions yet, so the average is what there is so far.';
    // Three figures per category: the average of those months, the month before this one, and this month so far.
    const at = sp.months.findIndex(m => m.key === sp.current), last = at > 0 ? sp.months[at - 1] : null;
    const lastOf = r => (last ? r.months[last.key] || 0 : 0);
    const head = (text, note) => text + (note ? ' <span class="th-note">' + esc(note) + '</span>' : '');
    $('bBasis').textContent = basisText;

    const keep = sp.income.avg - capTotal;
    $('bTiles').innerHTML =
      '<div class="tile"><span class="tile-value">' + (capped.length ? tidy(capTotal) : '–') + '</span><span class="tile-label">Budgeted a month</span><span class="tile-sub">' +
        (capped.length ? capped.length + (capped.length === 1 ? ' category' : ' categories') + ' capped' : 'No budgets yet') + '</span></div>' +
      '<div class="tile"><span class="tile-value in">' + money(sp.income.avg) + '</span><span class="tile-label">Average income</span><span class="tile-sub">a month</span></div>' +
      '<div class="tile"><span class="tile-value">' + (capped.length ? (keep < 0 ? '−' : '') + tidy(keep) : '–') + '</span><span class="tile-label">Left after the budgets</span><span class="tile-sub">' +
        (capped.length && sp.income.avg > 0 ? Math.round(keep / sp.income.avg * 100) + '% of average income' : '') +
        (looseTotal > 0.004 ? (capped.length ? ' · ' : '') + money(looseTotal) + ' a month has no budget' : '') + '</span></div>' +
      '<div class="tile"><span class="tile-value">' + (capped.length ? money(usedNow) : '–') + '</span><span class="tile-label">Spent this month against them</span><span class="tile-sub tile-meter">' +
        (capped.length ? meter(usedNow, capTotal, 'var(--ink-2)') + '<span class="tile-day">day ' + day + ' of ' + dim + '</span>' : '') + '</span></div>';

    // The list, group by group, biggest average spending first.
    const groups = {};
    shown.forEach(r => { (groups[r.group] || (groups[r.group] = [])).push(r); });
    const order = Object.keys(groups).sort((a, b) => sum(groups[b], r => Math.max(r.avg, r.cap || 0)) - sum(groups[a], r => Math.max(r.avg, r.cap || 0)));
    const typed = document.activeElement && document.activeElement.getAttribute && document.activeElement.getAttribute('data-cap')
      ? { code: document.activeElement.getAttribute('data-cap'), value: document.activeElement.value } : null;
    let html = '';
    if (!shown.length) {
      html = '<p class="empty-list">No spending to budget yet. Once transactions arrive, each category you spend in shows up here.</p>';
    } else {
      html = '<table class="btable"><thead><tr><th scope="col">Category</th><th scope="col" class="num">' + head('Average', basis.length > 1 ? basis[0] + '–' + basis[basis.length - 1] : basis[0]) + '</th>' +
        '<th scope="col" class="num"' + (last && last.partial ? ' title="The bank did not send the whole of this month"' : '') + '>' + head('Last month', last ? monthName(last.key) : '') + '</th><th scope="col" class="num">' + head('This month', monthName(sp.current)) + '</th><th scope="col">Monthly cap</th><th scope="col">This month against the cap</th></tr></thead><tbody>';
      order.forEach(g => {
        const list = groups[g].sort((a, b) => Math.max(b.avg, b.cap || 0) - Math.max(a.avg, a.cap || 0));
        const color = (G[g] || {}).color || '#8d8d8d', gc = list.filter(r => r.cap !== null);
        html += '<tr class="bg"><td><i style="background:' + color + '"></i>' + esc((G[g] || {}).label || g) + '</td><td class="num">' + money(sum(list, r => r.avg)) + '</td><td class="num">' + (last ? money(sum(list, lastOf)) : '–') + '</td><td class="num">' + money(sum(list, r => r.now)) + '</td><td>' +
          (gc.length ? tidy(sum(gc, r => r.cap)) + (gc.length < list.length ? ' <span class="sub-inline">for ' + gc.length + ' of ' + list.length + '</span>' : '') : '') + '</td><td></td></tr>';
        list.forEach(r => {
          html += '<tr data-code="' + esc(r.code) + '"><td class="bc">' + esc(r.emoji + ' ' + r.label) + '</td>' +
            '<td class="num"' + (r.high > r.avg + 0.5 ? ' title="Highest of those months: ' + esc(money(r.high)) + '"' : '') + '>' + money(r.avg) + '</td>' +
            '<td class="num">' + (last ? money(lastOf(r)) : '–') + '</td>' +
            '<td class="num">' + money(r.now) + '</td>' +
            '<td class="bi"><label class="cap"><span aria-hidden="true">$</span><input type="number" inputmode="decimal" min="0" step="10" placeholder="no cap" value="' + (r.cap === null ? '' : r.cap) + '" data-cap="' + esc(r.code) + '" aria-label="Monthly budget for ' + esc(r.label) + '"></label>' +
            (r.idea && r.idea.amount !== r.cap ? '<button type="button" class="sug" data-use="' + esc(r.code) + '" title="Use this suggestion">AI: ' + tidy(r.idea.amount) + '</button>' + (r.idea.why ? '<span class="why">' + esc(r.idea.why) + '</span>' : '') : '') + '</td>' +
            '<td class="bm">' + (r.cap !== null ? meter(r.now, r.cap, color) : '<span class="bstate none">no cap</span>') + '</td></tr>';
        });
      });
      html += '</tbody></table>';
    }
    $('bList').innerHTML = html;
    if (typed) {
      const again = $('bList').querySelector('[data-cap="' + typed.code + '"]');
      if (again) { again.value = typed.value; again.focus(); }
    }

    const rest = all.filter(r => !active(r)).sort((a, b) => a.label.localeCompare(b.label));
    $('bAdd').innerHTML = '<option value="">Add a category…</option>' + rest.map(r => '<option value="' + esc(r.code) + '">' + esc(r.emoji + ' ' + r.label) + '</option>').join('');
    $('bAdd').hidden = !rest.length;
    $('bClear').hidden = !capped.length;
    $('bSee').disabled = !capped.length;
    $('bFill').disabled = !shown.some(r => r.cap === null && r.avg > 0.004);
    const ai = d.auto && d.auto.available;
    $('bSuggest').disabled = !asking && (!ai || d.mode !== 'live');
    $('bSuggest').textContent = asking ? 'Stop' : 'Suggest with AI';
    $('bSuggest').title = d.mode !== 'live' ? 'Add an account first' : ai ? '' : 'Choose an AI provider in Settings first';

    const idea = $('bIdea');
    if (asking) {
      idea.hidden = false;
      idea.innerHTML = '<p>Thinking about your spending…</p>';
    } else if (ideas) {
      const open = Object.keys(ideas.map).filter(code => d.budgets[code] !== ideas.map[code].amount);
      idea.hidden = false;
      idea.innerHTML = '<p>' + esc(ideas.advice || 'Here are the caps I would set.') + '<span class="bidea-meta">' + esc(ideas.meta) + '</span></p>' +
        (open.length ? '<button type="button" class="btn tall primary" data-all="1">Use ' + (open.length === 1 ? 'it' : 'all ' + open.length) + '</button>' : '') +
        '<button type="button" class="btn tall" data-dismiss="1">' + (open.length ? 'Dismiss' : 'Done') + '</button>';
    } else { idea.hidden = true; idea.innerHTML = ''; }
  }

  async function save(caps, message, replace) {
    try {
      const r = await app.api('/api/budgets', replace ? { caps: caps, replace: true } : { caps: caps });
      app.data().budgets = r.budgets;
      app.refresh(); // redraws the chart and, through its event, this page
      if (message) app.notice(message);
    } catch (e) { app.notice(esc(e.message), true); paint(); }
  }

  // A tidy cap just above an average: the next 5 under $100, the next 10 under $1,000, the next 50 above.
  const roundUp = v => { const step = v < 100 ? 5 : v < 1000 ? 10 : 50; return Math.ceil((v - 0.004) / step) * step; };

  async function suggest() {
    if (asking) { asking.abort(); return; }
    asking = new AbortController();
    paint();
    try {
      const res = await fetch('/api/ai/budgets', {
        method: 'POST', signal: asking.signal,
        headers: { 'Content-Type': 'application/json', 'X-Requested-With': 'local-app' },
        body: JSON.stringify({})
      });
      const j = await res.json().catch(() => ({}));
      if (!res.ok) throw new Error(j.error || 'The suggestion failed (' + res.status + ').');
      ideas = { map: {}, advice: j.advice, meta: [j.model || 'default model', j.seconds ? Math.round(j.seconds) + ' s' : ''].filter(Boolean).join(' · ') };
      j.suggestions.forEach(x => { ideas.map[x.code] = { amount: x.amount, why: x.why }; });
    } catch (e) {
      if (e.name !== 'AbortError') app.notice(esc(e.message), true);
    }
    asking = null;
    paint();
  }

  $('bList').addEventListener('change', e => {
    const input = e.target.closest('[data-cap]');
    if (!input) return;
    const code = input.getAttribute('data-cap'), raw = input.value.trim(), v = raw === '' ? null : Number(raw);
    if (v !== null && (!isFinite(v) || v < 0)) { app.notice('A budget is an amount of dollars a month.', true); return paint(); }
    const caps = {}; caps[code] = v || null;
    if ((app.data().budgets[code] || null) === (v || null)) return;
    save(caps);
  });
  $('bList').addEventListener('keydown', e => { if (e.key === 'Enter' && e.target.matches('[data-cap]')) e.target.blur(); });
  $('bList').addEventListener('click', e => {
    const use = e.target.closest('[data-use]');
    if (!use || !ideas) return;
    const code = use.getAttribute('data-use'), caps = {};
    caps[code] = ideas.map[code].amount;
    save(caps);
  });
  $('bIdea').addEventListener('click', e => {
    if (e.target.closest('[data-dismiss]')) { ideas = null; return paint(); }
    if (!e.target.closest('[data-all]') || !ideas) return;
    const caps = {};
    Object.keys(ideas.map).forEach(code => { caps[code] = ideas.map[code].amount; });
    const n = Object.keys(caps).length;
    save(caps, 'Set ' + n + (n === 1 ? ' budget' : ' budgets') + ' from the AI\'s suggestions. Change any of them in the list.');
  });
  $('bSuggest').addEventListener('click', suggest);
  $('bFill').addEventListener('click', () => {
    const caps = {};
    rows().filter(r => active(r) && r.cap === null && r.avg > 0.004).forEach(r => { caps[r.code] = roundUp(r.avg); });
    const n = Object.keys(caps).length;
    if (n) save(caps, 'Set ' + n + (n === 1 ? ' budget' : ' budgets') + ' just above your average month. Change any of them in the list.');
  });
  $('bClear').addEventListener('click', () => {
    const b = $('bClear');
    if (b.getAttribute('data-armed') !== 'yes') {
      b.setAttribute('data-armed', 'yes'); b.textContent = 'Confirm: remove all budgets';
      setTimeout(() => { b.removeAttribute('data-armed'); b.textContent = 'Remove all budgets'; }, 5000);
      return;
    }
    b.removeAttribute('data-armed'); b.textContent = 'Remove all budgets';
    save({}, 'All budgets removed.', true);
  });
  $('bAdd').addEventListener('change', () => {
    const code = $('bAdd').value;
    if (!code) return;
    added[code] = true;
    paint();
    const input = $('bList').querySelector('[data-cap="' + code + '"]');
    if (input) { input.scrollIntoView({ block: 'center' }); input.focus(); }
  });
  $('bSee').addEventListener('click', () => app.showBudgets());

  // ---------- AI filing menu ----------

  let drawn = '';

  function when(isoTime) {
    const mins = Math.max(0, Math.round((Date.now() - new Date(isoTime).getTime()) / 60000));
    return mins < 1 ? 'just now' : mins < 60 ? mins + ' min ago' : mins < 1440 ? Math.round(mins / 60) + ' h ago' : Math.round(mins / 1440) + ' d ago';
  }

  function paintFiling() {
    const d = app.data(), menu = $('autoMenu');
    if (!d) return;
    menu.hidden = d.mode !== 'live';
    if (menu.hidden) return;
    const a = d.auto, key = JSON.stringify([a, d.ai]);
    if (key === drawn) return;
    drawn = key;
    const last = a.last;
    const status = !a.available ? 'No AI provider is set up, so nothing is filed.'
      : a.running ? 'Filing merchants now…'
      : !last ? 'Nothing has needed filing yet. Merchants that already have a category are left as they are.'
      : last.error ? 'The last try (' + when(last.at) + ') did not finish: ' + last.error + ' The same merchants are tried again next time.'
      : 'Last run ' + when(last.at) + ': filed ' + last.filed + ' of ' + last.asked + (last.asked - last.filed ? ' (it was not sure about the rest, which stay as they were)' : '') + (last.left ? ', ' + last.left + ' still waiting' : '') + '.';
    $('autoBody').innerHTML =
      '<label class="menu-item"><input type="checkbox" id="autoOn"' + (a.on ? ' checked' : '') + '> File new merchants with AI</label>' +
      '<p class="menu-note">' + (a.available
        ? 'When a merchant arrives that the app has not seen, its description and amount go to ' + esc(d.ai.label) + (d.ai.local ? ', on this computer,' : '') + ' with examples of how your other merchants are filed. A category you pick yourself always wins.'
        : 'An AI model can put merchants the app has not seen into the right category for you.') +
        ' <button type="button" class="link" data-auto-settings>' + (a.available ? 'Change the model' : 'Choose a provider') + '</button></p>' +
      '<p class="menu-note" id="autoLast">' + esc(status) + '</p>' +
      (a.recent.length ? '<ul class="auto-list">' + a.recent.map(r => '<li><span>' + esc(r.name) + ' <span class="to">as</span> ' + esc(r.emoji + ' ' + r.label) + (r.overruled ? ' <span class="to">(you chose another)</span>' : '') + '</span><button type="button" class="link" data-forget="' + esc(r.key) + '">Undo</button></li>').join('') + '</ul>' : '') +
      '<div class="manage-row"><span class="menu-count">' + (a.count ? a.count + (a.count === 1 ? ' merchant' : ' merchants') + ' filed by AI' : '') + '</span><button type="button" class="btn" id="autoRun"' + (a.available && !a.running ? '' : ' disabled') + '>Check now</button></div>';
  }

  async function setting(body) {
    try { await app.api('/api/settings', body); await app.reload(); }
    catch (e) { app.notice(esc(e.message), true); drawn = ''; paintFiling(); }
  }
  $('autoBody').addEventListener('change', e => {
    if (e.target.id === 'autoOn') return setting({ autoCat: e.target.checked });
  });
  $('autoBody').addEventListener('click', async e => {
    const forget = e.target.closest('[data-forget]');
    if (e.target.closest('[data-auto-settings]')) { $('autoMenu').open = false; return app.goto('settings', 'ai'); }
    try {
      if (forget) {
        await app.api('/api/auto/forget', { key: forget.getAttribute('data-forget') });
        await app.reload();
        app.notice('Done: that merchant is back to its automatic category.');
      } else if (e.target.id === 'autoRun') {
        e.target.disabled = true; e.target.textContent = 'Checking…';
        const r = await app.api('/api/auto/run', {});
        await app.reload();
        drawn = ''; paintFiling();
        app.notice(r.running ? 'A check is already running.' : !r.asked ? 'No merchants are waiting to be filed.' : 'Asked about ' + r.asked + (r.asked === 1 ? ' merchant' : ' merchants') + ' and filed ' + r.filed + '.');
      }
    } catch (err) { app.notice(esc(err.message), true); drawn = ''; paintFiling(); }
  });
  window.addEventListener('brooklet-data', () => { paint(); paintFiling(); });
  window.addEventListener('brooklet-page', paint);
  app.ready.then(() => { paint(); paintFiling(); });
})();
