(() => {
  'use strict';

  const $ = id => document.getElementById(id);
  const ESC = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };
  const esc = s => String(s == null ? '' : s).replace(/[&<>"']/g, c => ESC[c]);
  const MON = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  const LONG = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
  const cents = v => Math.round(v * 100) / 100;
  // Amounts are shown in the currency chosen in Settings, always without a sign: the wording says which way it went.
  let cash = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD', currencyDisplay: 'narrowSymbol' });
  const money = v => cash.format(Math.abs(v));
  function setCurrency(code) {
    try { cash = new Intl.NumberFormat('en-US', { style: 'currency', currency: code || 'USD', currencyDisplay: 'narrowSymbol' }); } catch (e) { /* keep the last one */ }
  }
  const signed = v => (cents(v) > 0 ? '+' : '') + money(v);
  const share = (v, base) => (base ? v / base * 100 : 0).toFixed(1).replace(/\.0$/, '') + '%';
  const iso = d => d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0');
  const shortDay = s => MON[+s.slice(5, 7) - 1] + ' ' + (+s.slice(8, 10));
  const fullDay = s => shortDay(s) + ', ' + s.slice(0, 4);
  const WEEK = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
  const longDay = s => WEEK[new Date(s + 'T00:00:00').getDay()] + ', ' + LONG[+s.slice(5, 7) - 1] + ' ' + (+s.slice(8, 10)) + (s.slice(0, 4) === String(new Date().getFullYear()) ? '' : ', ' + s.slice(0, 4));
  const r1 = v => Math.round(v * 10) / 10;
  const comma = n => String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ',');
  const tidy = v => money(v).replace(/\.00$/, ''); // budget amounts: whole amounts are shown without cents

  // Chart geometry: bar width, gap between bars, height of the full income bar, column positions (%).
  const BW = 12, PAD = 40, FULL = 520, PX = [0, 25, 50, 75, 100];
  const BGAP = 46, ROOM = 240; // with budgets shown: gap between bars (the labels gain a meter), and the tallest "room left" box
  const GRAY = '#8b93a1';
  // The chart's colours come with the data, chosen for a light page. On a dark page each gives way to its
  // own dark-mode step, picked to read against the dark card, not just the same colour again.
  const TONES = { '#00b894': '#00a888', '#257de0': '#338ced', '#f47230': '#e76624', '#f2a600': '#d28e05', '#ee7fac': '#e24d8b', '#008a17': '#0aac23', '#6a4ce2': '#9887ef', '#ec4647': '#eb6263', '#55c2d8': '#3fa9c0', '#c58be0': '#b27ad0', '#8c6239': '#b0834f', '#8b93a1': '#7d8594' };
  const isDark = () => document.documentElement.getAttribute('data-theme') === 'dark';
  const tone = c => (isDark() && TONES[c]) || c;
  // Each kind of income keeps one of these colours for good, by its place in the list of income categories.
  const INCOME_TONES = ['#00b894', '#257de0', '#6a4ce2', '#008a17', '#f2a600', '#f47230', '#ee7fac', '#ec4647'];
  const MINT = INCOME_TONES[0];
  const PAGE = 300;
  const PRESETS = [['this', 'This month'], ['last', 'Last month'], ['both', 'Both months'], ['all', 'All time']];
  const SORTS = [['date', 'Newest'], ['amt', 'Largest']];

  // acct: which account is shown ('' for all, 'i:<bank>' for one bank, 'a:<account>' for one account in it). q: the search box.
  const state = { data: null, from: '', to: '', preset: 'this', sel: null, hover: null, sort: 'date', shown: PAGE, busy: false, edit: false, picked: {}, open: null, budgets: false, page: 'flow', acct: '', q: '' };
  let model = null, nodeEls = [], bandEls = [], overEls = [];
  try { state.budgets = localStorage.getItem('brooklet-budget-view') === 'on'; } catch (e) {}
  const cols = { c: true, a: true };
  try { Object.assign(cols, JSON.parse(localStorage.getItem('brooklet-columns') || '{}')); } catch (e) {}

  // ---------- server ----------

  async function api(path, body) {
    const opts = body === undefined ? {} : {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'X-Requested-With': 'local-app' },
      body: JSON.stringify(body)
    };
    let res;
    try { res = await fetch(path, opts); } catch (e) { throw new Error('The local app is not responding. Is it still running?'); }
    const json = await res.json().catch(() => ({}));
    if (!res.ok) { const err = new Error(json.error || 'Request failed (' + res.status + ').'); err.code = json.code; throw err; }
    return json;
  }

  const X_ICON = '<svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12"><path d="M3 3l6 6M9 3l-6 6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" fill="none"/></svg>';
  // One line at the top of the page, which stays in view while you scroll and can be dismissed.
  // A line at the top of the page. It follows you down the page, since what it reports is usually about
  // something you just did further down; `calm` is for one that only informs, which stays where it is.
  function notice(html, isError, calm) {
    const el = $('notice');
    el.hidden = !html;
    el.className = 'notice' + (isError ? ' error' : '') + (calm ? ' calm' : '');
    el.innerHTML = html ? '<div class="notice-body">' + html + '</div><button type="button" class="notice-x" data-dismiss aria-label="Dismiss">' + X_ICON + '</button>' : '';
  }

  // A yes-or-no question asked in the page itself. Resolves true only for the yes button.
  function ask(text, yes) {
    const box = $('ask');
    if (!box || typeof box.showModal !== 'function') return Promise.resolve(window.confirm(text));
    $('askText').textContent = text;
    $('askYes').textContent = yes || 'OK';
    return new Promise(resolve => {
      box.returnValue = 'no';
      box.addEventListener('close', () => resolve(box.returnValue === 'yes'), { once: true });
      box.showModal();
    });
  }

  function setBusy(on) {
    state.busy = Boolean(on);
    $('syncBtn').disabled = state.busy;
    document.body.classList.toggle('is-busy', state.busy);
    window.dispatchEvent(new Event('brooklet-busy'));
  }

  // What someone is in the middle of typing, and where their cursor is, survives a repaint of `root`:
  // call this before the repaint and call what it returns after. The cursor is always put back. With
  // `all`, so is every box they have changed and not yet saved; that is for repaints nobody asked for
  // (a refresh in the background), which must never eat half-typed text.
  function typing(root, all) {
    const active = document.activeElement, held = active && active.id && root.contains(active) ? active : null;
    const at = !held ? null : typeof held.selectionStart === 'number'
      ? { id: held.id, start: held.selectionStart, end: held.selectionEnd, top: held.scrollTop } : { id: held.id };
    const boxes = !all ? [] : Array.prototype.filter.call(root.querySelectorAll('input[id], textarea[id]'),
      el => /^(text|search|password|number|)$/.test(el.getAttribute('type') || '') && el.value !== el.defaultValue)
      .map(el => ({ id: el.id, value: el.value }));
    return () => {
      boxes.forEach(b => { const el = document.getElementById(b.id); if (el && 'value' in el) el.value = b.value; });
      const el = at && document.getElementById(at.id);
      if (!el) return;
      el.focus();
      if (at.start !== undefined) { try { el.setSelectionRange(at.start, at.end); } catch (e) { /* not a box with a cursor */ } el.scrollTop = at.top; }
    };
  }

  // ---------- dates ----------

  function presetRange(key) {
    const today = state.data.today, t = new Date(today + 'T00:00:00');
    const y = t.getFullYear(), m = t.getMonth();
    if (key === 'last') return [iso(new Date(y, m - 1, 1)), iso(new Date(y, m, 0))];
    if (key === 'both') return [iso(new Date(y, m - 1, 1)), today];
    if (key === 'all') {
      const dates = state.data.transactions.map(x => x.date).sort();
      return [dates.length && dates[0] < today ? dates[0] : iso(new Date(y, m, 1)), today];
    }
    return [iso(new Date(y, m, 1)), today];
  }

  // The stretch of time the tiles compare with: for a month shown from its first day, the same days of the
  // month before (the whole month before, for a whole month); for any other dates, the same number of days
  // just before them. All time has nothing before it.
  function prevRange() {
    if (state.preset === 'all' || !state.from || !state.to || state.from > state.to) return null;
    const f = new Date(state.from + 'T00:00:00'), t = new Date(state.to + 'T00:00:00');
    if (f.getDate() === 1 && f.getFullYear() === t.getFullYear() && f.getMonth() === t.getMonth()) {
      const lastBefore = new Date(f.getFullYear(), f.getMonth(), 0).getDate(), lastNow = new Date(t.getFullYear(), t.getMonth() + 1, 0).getDate();
      const day = t.getDate() === lastNow ? lastBefore : Math.min(t.getDate(), lastBefore);
      return [iso(new Date(f.getFullYear(), f.getMonth() - 1, 1)), iso(new Date(f.getFullYear(), f.getMonth() - 1, day))];
    }
    const days = Math.round((t - f) / 86400000) + 1;
    return [iso(new Date(f.getFullYear(), f.getMonth(), f.getDate() - days)), iso(new Date(f.getFullYear(), f.getMonth(), f.getDate() - 1))];
  }
  const spanLabel = (a, b) => (a === b ? shortDay(a) : a.slice(0, 7) === b.slice(0, 7) ? shortDay(a) + '–' + (+b.slice(8, 10)) : shortDay(a) + ' – ' + shortDay(b));

  // Is this transaction from the account being shown?
  const inAccount = t => !state.acct || (state.acct.charAt(0) === 'i' ? 'i:' + t.item === state.acct : 'a:' + t.accountId === state.acct);
  function accountName() {
    if (!state.acct) return '';
    for (const i of state.data.items) {
      if ('i:' + i.id === state.acct) return i.institution;
      const a = (i.accountList || []).find(x => 'a:' + x.id === state.acct);
      if (a) return a.name + (a.mask ? ' (…' + a.mask + ')' : '');
    }
    return '';
  }

  function rangeLabel() {
    if (state.preset === 'all') return 'All time';
    if (!state.from || !state.to) return '';
    return state.from.slice(0, 4) === state.to.slice(0, 4)
      ? shortDay(state.from) + ' – ' + shortDay(state.to) + ', ' + state.to.slice(0, 4)
      : fullDay(state.from) + ' – ' + fullDay(state.to);
  }

  // How many monthly caps the dates shown stand for. Each calendar month counts by the share of its days
  // inside the range, except the month in progress: shown up to today, it counts whole, because its cap
  // covers the days still to come. pace is how much of that budget time has already passed.
  function budgetSpan() {
    const today = state.data.today;
    let months = 0, elapsed = 0, left = 0;
    if (!state.from || !state.to || state.from > state.to) return { months: 0, pace: 1, daysLeft: 0 };
    let y = +state.from.slice(0, 4), m = +state.from.slice(5, 7);
    for (let i = 0; i < 600; i++) {
      const first = iso(new Date(y, m - 1, 1)), last = iso(new Date(y, m, 0)), days = +last.slice(8, 10);
      if (first > state.to) break;
      const a = state.from > first ? state.from : first, b = state.to < last ? state.to : last;
      const open = today >= first && today < last && b >= today;
      months += (open ? days - +a.slice(8, 10) + 1 : +b.slice(8, 10) - +a.slice(8, 10) + 1) / days;
      elapsed += (+b.slice(8, 10) - +a.slice(8, 10) + 1) / days;
      if (open && state.from >= first) left = days - +today.slice(8, 10);
      if (++m > 12) { m = 1; y++; }
    }
    return { months: months, pace: months > 0 ? Math.min(1, elapsed / months) : 1, daysLeft: left };
  }

  // ---------- chart model ----------
  // Five columns: income categories, income groups, the total, spending groups (net income first), categories.

  function compute() {
    const G = state.data.groups;
    const inRange = state.data.transactions.filter(t => t.date >= state.from && t.date <= state.to && inAccount(t));
    // The same totals for the stretch of time before, when there is anything in it to compare with.
    const pr = prevRange();
    let before = null;
    if (pr) {
      let e = 0, p = 0, n = 0;
      state.data.transactions.forEach(t => {
        if (t.date < pr[0] || t.date > pr[1] || t.kind === 'transfer' || !inAccount(t)) return;
        n++;
        if (t.kind === 'income') e += t.amount; else p -= t.amount;
      });
      if (n) before = { earned: e, paid: p, label: spanLabel(pr[0], pr[1]) };
    }
    const byCat = {};
    let earned = 0, paid = 0; // the tiles: income categories and expense categories, each net of refunds
    inRange.forEach(t => {
      if (t.kind === 'transfer') return;
      if (t.kind === 'income') earned += t.amount; else paid -= t.amount;
      const c = byCat[t.cat] || (byCat[t.cat] = { cat: t.cat, kind: t.kind, group: t.group, name: t.label, emoji: t.emoji, v: 0 });
      c.v += t.kind === 'income' ? t.amount : -t.amount; // refunds net against the category they came from
    });
    // A category that ends the period with more refunded than spent is drawn on the money-in side, under
    // its own group (and the reverse), so the chart always agrees with the transactions listed below.
    Object.keys(byCat).forEach(k => {
      const c = byCat[k];
      if (c.v >= -0.004) return;
      c.v = -c.v; c.flipped = true;
      if (c.kind === 'expense') c.kind = 'income';
      else { c.kind = 'expense'; c.group = 'other'; }
    });
    const live = Object.keys(byCat).map(k => byCat[k]).filter(c => c.v > 0.004);
    const total2 = list => list.reduce((a, c) => a + c.v, 0);
    const income = total2(live.filter(c => c.kind === 'income')), spent = total2(live.filter(c => c.kind === 'expense'));
    const net = income - spent, total = Math.max(income, spent);

    // Budgets for the dates shown: each cap times the months those dates stand for.
    const caps = state.data.budgets || {}, span = budgetSpan();
    const bud = { on: false, months: span.months, pace: span.pace, daysLeft: span.daysLeft, total: 0, spent: 0, cells: [], loose: 0, looseCount: 0 };
    Object.keys(caps).forEach(code => {
      const meta = state.data.categories.find(c => c.code === code);
      if (!meta || !(caps[code] > 0)) return;
      const c = byCat[code], used = c && c.kind === 'expense' && !c.flipped ? c.v : 0, cap = caps[code] * span.months;
      bud.total += cap; bud.spent += used;
      bud.cells.push({ code: code, key: 'c:' + code, label: meta.label, emoji: meta.emoji, group: meta.group, cap: cap, used: used });
    });
    live.forEach(c => { if (c.kind === 'expense' && !(caps[c.cat] > 0)) { bud.loose += c.v; bud.looseCount++; } });
    bud.on = bud.cells.length > 0;
    // A cap is for all your accounts together, so it is not held against one account's share of it.
    const showB = state.budgets && bud.on && span.months > 0 && !state.acct;
    const capOf = c => (showB && c.kind === 'expense' && !c.flipped && caps[c.cat] > 0 ? caps[c.cat] * span.months : null);

    const bundle = (kind, prefix) => {
      const groups = {};
      live.filter(c => c.kind === kind).forEach(c => {
        const g = groups[c.group] || (groups[c.group] = { key: prefix + c.group, group: c.group, label: (G[c.group] || {}).label || c.group, color: (G[c.group] || {}).color || GRAY, v: 0, kids: [] });
        g.v += c.v;
        g.kids.push({ key: 'c:' + c.cat, cat: c.cat, group: c.group, flipped: Boolean(c.flipped), label: c.emoji + ' ' + c.name, name: c.name, v: c.v, color: g.color, cap: capOf(c) });
      });
      const out = Object.keys(groups).map(k => groups[k]);
      out.forEach(g => g.kids.sort((a, b) => b.v - a.v));
      return out.sort((a, b) => b.v - a.v);
    };
    const igroups = bundle('income', 'ig:'), groups = bundle('expense', 'g:');
    // A group shows a budget when every category in it that has spending has one: its cap is then the sum
    // of the group's caps, including categories with nothing spent in these dates.
    groups.forEach(g => {
      g.cap = showB && g.kids.every(k => k.cap !== null) ? bud.cells.filter(c => c.group === g.group).reduce((a, c) => a + c.cap, 0) : null;
      if (!(g.cap > 0)) g.cap = null;
    });
    const src = igroups.reduce((a, g) => a.concat(g.kids), []).sort((a, b) => b.v - a.v);

    // Colours follow what a thing is, never where it happens to sit: a spending group is always its own
    // colour (and its categories with it), and each kind of income always has the same one. So nothing
    // changes colour when the dates change or a category is filtered out.
    const incomeCodes = state.data.categories.filter(c => c.kind === 'income').map(c => c.code);
    const toneOf = g => (state.data.groups[g] || {}).color || GRAY;
    igroups.forEach(g => { g.color = toneOf(g.group); });
    src.forEach(n => {
      const at = incomeCodes.indexOf(n.cat);
      n.color = n.flipped || at < 0 ? toneOf(n.group) : tone(INCOME_TONES[at % INCOME_TONES.length]);
    });
    const tones = {};
    groups.forEach(g => {
      g.color = tones[g.group] = toneOf(g.group);
      g.kids.forEach(n => { n.color = g.color; });
    });

    if (net < -0.004) {
      igroups.push({ key: '_balg', label: 'From balance', color: GRAY, v: -net, inert: true, kids: [{ key: '_bal', label: 'From balance', v: -net, color: GRAY, inert: true }] });
      src.push(igroups[igroups.length - 1].kids[0]);
    }
    const col3 = (net > 0.004 ? [{ key: '_saved', label: 'Left over', v: net, color: tone(MINT), kids: [], inert: true }] : []).concat(groups);
    const cats = groups.reduce((a, g) => a.concat(g.kids), []);
    const hub = { key: '_income', label: '', name: 'All income', v: total, color: tone(MINT) };
    const cols = total > 0 ? [src, igroups, [hub], col3, cats] : [];

    const s = total > 0 ? FULL / total : 0, byKey = {};
    const place = (c, i, y, gap) => {
      gap = gap || PAD;
      c.forEach(n => {
        n.col = i; n.h = Math.max(n.v * s, 1); n.y0 = y; n.y1 = y + n.h;
        // Under its cap, a category gets a dashed box below its bar as tall as the money still unspent.
        n.room = i === 4 && n.cap > n.v ? Math.min((n.cap - n.v) * s, ROOM) : 0;
        if (n.room < 3) n.room = 0;
        y += n.h + n.room + gap; byKey[n.key] = n;
      });
      return y - gap;
    };
    let H = 0;
    if (cols.length) {
      H = Math.max(place(src, 0, 0), place(igroups, 1, 0), place([hub], 2, 0), place(col3, 3, 0, showB ? BGAP : PAD));
      H = Math.ceil(Math.max(H, place(cats, 4, net > 0.004 ? col3[0].y1 : 0, showB ? BGAP : PAD)) + 24);
    }

    const links = [], overs = [];
    const ribbon = (a, a0, a1, b, b0, b1) => {
      const x0 = PX[a.col] * 10, x1 = PX[b.col] * 10, xm = (x0 + x1) / 2;
      return 'M' + r1(x0) + ',' + r1(a0) + 'C' + r1(xm) + ',' + r1(a0) + ' ' + r1(xm) + ',' + r1(b0) + ' ' + r1(x1) + ',' + r1(b0) +
        'L' + r1(x1) + ',' + r1(b1) + 'C' + r1(xm) + ',' + r1(b1) + ' ' + r1(xm) + ',' + r1(a1) + ' ' + r1(x0) + ',' + r1(a1) + 'Z';
    };
    const add = (a, a0, a1, b, b0, b1, keys, key) => { links.push({ c0: a.color, c1: b.color, keys: keys, key: key, d: ribbon(a, a0, a1, b, b0, b1) }); };
    if (cols.length) {
      let hy = hub.y0;
      igroups.forEach(g => {
        let gy = g.y0;
        g.kids.forEach(k => { const t = k.v * s; add(k, k.y0, k.y1, g, gy, gy + Math.max(t, 1), [k.key, g.key, '_income'], k.inert ? null : k.key); gy += t; });
        const t = g.v * s;
        add(g, g.y0, g.y1, hub, hy, hy + Math.max(t, 1), [g.key, '_income'].concat(g.kids.map(k => k.key)), g.inert ? null : g.key);
        hy += t;
      });
      let y = hub.y0;
      col3.forEach(g => {
        const t = g.v * s;
        add(hub, y, y + Math.max(t, 1), g, g.y0, g.y1, [g.key].concat(g.kids.map(k => k.key)), g.inert ? null : g.key);
        y += t;
        let gy = g.y0;
        g.kids.forEach(k => {
          const kt = k.v * s;
          add(g, gy, gy + Math.max(kt, 1), k, k.y0, k.y1, [k.key, g.key], k.key);
          // Over its cap: the lower slice of the flow, as thick as the overspend, is drawn striped.
          if (k.cap !== null && k.v > k.cap + 0.004) {
            const f = (k.v - k.cap) / k.v, t = Math.max(kt, 1);
            overs.push({ keys: [k.key, g.key], key: k.key, d: ribbon(g, gy + t * (1 - f), gy + t, k, k.y1 - k.h * f, k.y1) });
          }
          gy += kt;
        });
      });
    }
    igroups.forEach(g => { g.fam = [g.key, '_income'].concat(g.kids.map(k => k.key)); g.kids.forEach(k => { k.fam = [k.key, g.key, '_income']; }); });
    hub.fam = ['_income'].concat(src.map(k => k.key), igroups.map(g => g.key));
    col3.forEach(g => { g.fam = [g.key].concat(g.kids.map(k => k.key)); g.kids.forEach(k => { k.fam = [k.key, g.key]; }); });

    const nodes = cols.reduce((a, c) => a.concat(c), []);
    return { inRange: inRange, before: before, income: income, spent: spent, earned: earned, paid: paid, net: net, total: total, H: H, links: links, overs: overs, nodes: nodes, byKey: byKey, tones: tones, bud: bud, showB: showB };
  }

  // ---------- rendering ----------

  const SOURCE_NOTE = { plaid: 'Plaid', cli: 'Plaid command-line tool', csv: 'imported file', sample: 'sample data', manual: 'added by hand' };
  function renderHeader() {
    const d = state.data, live = d.mode === 'live';
    const synced = d.items.filter(i => i.source === 'plaid' || i.source === 'cli');
    document.body.setAttribute('data-empty', live ? 'no' : 'yes');
    $('badge').hidden = !d.sample;
    $('syncBtn').hidden = !synced.length;
    $('editBtn').hidden = !live;
    $('logosBox').checked = Boolean(d.settings && d.settings.logos);
    Array.prototype.forEach.call(document.querySelectorAll('[data-app-name]'), el => { el.textContent = d.app.name; });
    document.title = d.app.name;
    renderAccounts();
    showPage();
    if (!live) { state.edit = false; $('sourceText').textContent = 'No accounts yet'; return; }
    const times = synced.map(i => i.lastSync).filter(Boolean).sort();
    const broken = synced.filter(i => i.error).length;
    $('sourceText').textContent = (times.length ? 'Refreshed ' + ago(times[0]) : d.items.every(i => i.source === 'sample') ? 'A made-up household' : 'Kept on this computer') +
      (broken ? ' · ' + broken + ' need' + (broken === 1 ? 's' : '') + ' attention' : '');
  }

  // The accounts in the sidebar. Each one is a filter: press a bank to see only its money, press it again
  // for everything. A bank with several accounts lists them under it while it is picked.
  function renderAccounts() {
    const items = state.data.items;
    $('sideAccts').hidden = !items.length;
    $('acctList').innerHTML = items.map(i => {
      const key = 'i:' + i.id, subs = i.accountList || [];
      const kind = i.error ? ' bad' : i.source === 'plaid' || i.source === 'cli' ? ' live' : '';
      const note = i.error ? 'Needs attention: open Accounts to reconnect it' : (SOURCE_NOTE[i.source] || '') + ' · ' + comma(i.transactions || 0) + ' transactions';
      return '<button type="button" class="acct' + kind + '" data-acct="' + esc(key) + '" aria-pressed="' + (state.acct === key) + '" title="' + esc(note) + '"><i aria-hidden="true"></i><span>' + esc(i.institution) + '</span>' +
        (i.error ? '<b aria-hidden="true">!</b>' : '<em>' + comma(i.transactions || 0) + '</em>') + '</button>' +
        (subs.length > 1 ? subs.map(a => '<button type="button" class="acct sub" data-acct="a:' + esc(a.id) + '" aria-pressed="' + (state.acct === 'a:' + a.id) + '"><span>' + esc(a.name) + '</span>' + (a.mask ? '<em>··' + esc(a.mask) + '</em>' : '') + '</button>').join('') : '');
    }).join('');
    const pick = $('acctPick'), many = items.length > 1 || items.some(i => (i.accountList || []).length > 1);
    pick.hidden = !many;
    pick.innerHTML = !many ? '' : '<option value="">All accounts</option>' + items.map(i => {
      const subs = i.accountList || [];
      return subs.length > 1
        ? '<optgroup label="' + esc(i.institution) + '"><option value="i:' + esc(i.id) + '">All of ' + esc(i.institution) + '</option>' + subs.map(a => '<option value="a:' + esc(a.id) + '">' + esc(a.name + (a.mask ? ' (…' + a.mask + ')' : '')) + '</option>').join('') + '</optgroup>'
        : '<option value="i:' + esc(i.id) + '">' + esc(i.institution) + '</option>';
    }).join('');
    pick.value = state.acct;
  }
  function pickAccount(key) {
    state.acct = key || '';
    state.sel = null; state.shown = PAGE; state.picked = {};
    if (state.page !== 'flow') goto('flow');
    renderAll();
  }

  function ago(isoTime) {
    const mins = Math.max(0, Math.round((Date.now() - new Date(isoTime).getTime()) / 60000));
    if (mins < 1) return 'just now';
    if (mins < 60) return mins + ' min ago';
    if (mins < 60 * 24) return Math.round(mins / 60) + ' h ago';
    return fullDay(iso(new Date(isoTime)));
  }

  function renderFilters() {
    $('presets').innerHTML = PRESETS.map(p => '<button type="button" data-preset="' + p[0] + '" aria-pressed="' + (state.preset === p[0]) + '">' + p[1] + '</button>').join('');
    $('sorts').innerHTML = SORTS.map(s => '<button type="button" data-sort="' + s[0] + '" aria-pressed="' + (state.sort === s[0]) + '">' + s[1] + '</button>').join('');
    $('from').value = state.from; $('to').value = state.to;
    $('from').max = state.data.today; $('to').max = state.data.today;
    const only = accountName();
    $('rangeLabel').textContent = rangeLabel() + (only ? ' · ' + only : '');
  }

  function renderTiles() {
    const m = model;
    const rate = (earned, paid) => (earned > 0 ? Math.round((earned - paid) / earned * 1000) / 10 : null);
    $('tIncome').textContent = money(m.earned);
    $('tSpent').textContent = money(m.paid);
    // "Overspent" is for when more went out than came in. An account that only ever spends (a credit
    // card looked at by itself) has nothing coming in to overspend, so it is shown plainly.
    const over = m.net < -0.004 && m.earned > 0.004, onlyOut = m.net < -0.004 && !over;
    $('tNet').textContent = (m.net < -0.004 ? '−' : '') + money(m.net);
    $('tNet').className = 'ov-big' + (over ? ' out' : '');
    $('tNetLabel').textContent = over ? 'Overspent' : onlyOut ? 'Net' : 'Left over';
    // One bar for the whole period: how much of what came in went out again.
    const used = m.earned > 0 ? Math.max(0, Math.min(100, m.paid / m.earned * 100)) : m.paid > 0 ? 100 : 0;
    const told = m.earned > 0
      ? (over ? 'You spent ' + money(m.net) + ' more than came in' : Math.round(used) + '% of what came in went out again')
      : m.paid > 0 ? 'Nothing came in ' + (state.acct ? 'to this account ' : '') + 'during these dates' : 'Nothing in or out during these dates';
    $('ovBar').innerHTML = '<i style="width:' + r1(used) + '%"></i>';
    $('ovBar').className = 'ov-bar' + (over ? ' over' : '') + (!m.earned && !m.paid ? ' empty' : '');
    $('ovBar').setAttribute('aria-label', told);
    $('ovNote').textContent = told;
    $('tRate').textContent = rate(m.earned, m.paid) === null ? '–' : rate(m.earned, m.paid) + '%';
    // Under each figure: how it compares with the stretch of time before. More income and more left over
    // are good news; more spending is not, and the words say which way it went, not just the colour.
    const b = m.before;
    const line = (id, now, was, upIsGood, show) => {
      const el = $(id), diff = was === null || now === null ? null : cents(now - was);
      el.className = 'tile-delta' + (diff === null || !diff ? '' : (diff > 0) === upIsGood ? ' good' : ' bad');
      el.textContent = diff === null ? '' : !diff ? 'Same as ' + b.label : (diff > 0 ? '▲ ' : '▼ ') + show(Math.abs(diff)) + (diff > 0 ? ' more than ' : ' less than ') + b.label;
    };
    line('dIncome', m.earned, b ? b.earned : null, true, money);
    line('dSpent', m.paid, b ? b.paid : null, false, money);
    line('dNet', m.earned - m.paid, b ? b.earned - b.paid : null, true, money);
    line('dRate', rate(m.earned, m.paid), b ? rate(b.earned, b.paid) : null, true, v => (Math.round(v * 10) / 10) + ' points');
  }

  function renderChart() {
    const m = model, plot = $('plot'), has = m.total > 0;
    $('noData').hidden = has;
    $('chartScroll').hidden = !has;
    plot.classList.toggle('budgets', m.showB);
    if (!has) { plot.innerHTML = ''; nodeEls = []; bandEls = []; overEls = []; return; }
    let html = '<svg class="bands" viewBox="0 0 1000 ' + m.H + '" preserveAspectRatio="none" aria-hidden="true" focusable="false"><defs>';
    m.links.forEach((l, i) => {
      html += '<linearGradient id="band' + i + '" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="' + l.c0 + '"/><stop offset="1" stop-color="' + l.c1 + '"/></linearGradient>';
    });
    if (m.overs.length) html += '<pattern id="overHatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="2" height="6" fill="currentColor"/></pattern>';
    html += '</defs>';
    m.links.forEach((l, i) => {
      html += '<path class="rb"' + (l.key ? ' data-key="' + esc(l.key) + '"' : '') + ' d="' + l.d + '" fill="url(#band' + i + ')" fill-opacity="0.25"/>';
    });
    m.overs.forEach(o => { html += '<path class="ro" data-key="' + esc(o.key) + '" d="' + o.d + '" fill="url(#overHatch)" fill-opacity="0.34"/>'; });
    html += '</svg>';
    m.nodes.forEach(n => {
      const right = n.col >= 3, P = PX[n.col], slot = Math.max(n.h, 40);
      const pos = right ? 'right:calc(' + (100 - P) + '% + ' + r1(P * BW / 100 - BW) + 'px)' : 'left:calc(' + P + '% - ' + r1(P * BW / 100) + 'px)';
      let sub = n.col === 2 ? '' : money(n.v) + ' <span class="pct">' + share(n.v, n.col === 4 ? m.spent : m.total) + '</span>';
      let name = esc(n.label), meter = '', inBar = '', say = (n.name || n.label) + ', ' + money(n.v);
      // With budgets shown, a category that has a cap says how much of it is used, and by how much it is over or under.
      const capped = m.showB && n.cap > 0;
      if (capped) {
        const over = n.v - n.cap, isOver = over > 0.004, used = isOver ? n.cap / n.v * 100 : n.v / n.cap * 100;
        sub = money(n.v) + ' <span class="of">of ' + tidy(n.cap) + '</span>';
        name = '<span class="lab-state' + (isOver ? ' over' : '') + '">' + (isOver ? '▲ ' + tidy(over) + ' over' : tidy(-over) + ' left') + '</span>' + name;
        // Under the cap the track is the cap; over it, the track is what was spent and the red end is the overspend.
        // The marker sits where the spending has got to: part-way along the cap, or at the far end once over it.
        meter = '<span class="lab-meter"><i style="width:' + r1(used) + '%;background:' + n.color + '"></i>' + (isOver ? '<u style="width:' + r1(100 - used) + '%"></u>' : '') +
          '<b style="left:clamp(2px,' + r1(isOver ? 100 : used) + '%,calc(100% - 2px))"></b></span>';
        if (isOver && n.col === 4) inBar += '<i class="bar-over" style="height:' + r1(over / n.v * 100) + '%"></i>';
        if (n.room) inBar += '<i class="bar-room" style="height:' + r1(n.room) + 'px;color:' + n.color + '"></i>';
        say += ' of a ' + tidy(n.cap) + ' budget, ' + (isOver ? tidy(over) + ' over' : tidy(-over) + ' left');
      } else if (m.showB && n.col === 4) {
        name = '<span class="lab-state none">no budget</span>' + name;
      }
      html += '<button type="button" class="node' + (right ? ' right' : '') + (capped ? ' capped' : '') + '"' +
        (n.inert ? ' tabindex="-1"' : ' data-key="' + esc(n.key) + '" aria-pressed="false"') +
        ' aria-label="' + esc(say) + '"' +
        ' style="top:' + r1((n.y0 + n.y1) / 2 - slot / 2) + 'px;' + pos + ';height:' + r1(slot) + 'px">' +
        '<span class="bar" style="height:' + r1(n.h) + 'px"><span style="background:' + n.color + '"></span>' + inBar + '</span>' +
        '<span class="lab"><span class="lab-name">' + name + '</span><span class="lab-sub">' + sub + '</span>' + meter + '</span></button>';
    });
    plot.style.height = m.H + 'px';
    plot.innerHTML = html;
    nodeEls = Array.prototype.slice.call(plot.querySelectorAll('button.node'));
    bandEls = Array.prototype.slice.call(plot.querySelectorAll('path.rb'));
    overEls = Array.prototype.slice.call(plot.querySelectorAll('path.ro'));
    paintChart();
  }

  // Applies the selection and hover states without rebuilding the chart.
  function paintChart() {
    const sel = state.sel, hover = state.hover;
    model.nodes.forEach((n, i) => {
      const el = nodeEls[i];
      if (!el) return;
      el.classList.toggle('dim', Boolean(sel) && n.fam.indexOf(sel) < 0);
      if (!n.inert) el.setAttribute('aria-pressed', String(n.key === sel));
    });
    model.links.forEach((l, i) => {
      const el = bandEls[i];
      if (!el) return;
      const base = sel ? (l.keys.indexOf(sel) >= 0 ? 0.45 : 0.06) : 0.25;
      el.setAttribute('fill-opacity', hover && l.keys.indexOf(hover) >= 0 ? Math.max(base, 0.38) : base);
    });
    model.overs.forEach((o, i) => { if (overEls[i]) overEls[i].setAttribute('fill-opacity', sel && o.keys.indexOf(sel) < 0 ? 0.08 : 0.34); });
    paintStrip();
  }

  // The strip of budgets follows the selection too: the chosen category's box stays lit with a ring round it
  // (for a chosen group, every box of that group stays lit) and the rest fade. A selection with no box of its
  // own, such as an income source or a category with no budget, leaves the strip as it is.
  function paintStrip() {
    const strip = $('budgetStrip'), sel = state.sel;
    const els = Array.prototype.slice.call(strip.querySelectorAll('.bcell, .chip.over'));
    const lit = el => Boolean(sel) && (el.getAttribute('data-key') === sel || 'g:' + el.getAttribute('data-group') === sel);
    const any = els.some(lit);
    strip.classList.toggle('picked', any);
    els.forEach(el => {
      const exact = Boolean(sel) && el.getAttribute('data-key') === sel;
      el.classList.toggle('on', any && lit(el));
      el.classList.toggle('sel', exact);
      if (el.hasAttribute('data-key')) el.setAttribute('aria-pressed', String(exact));
    });
  }

  // The strip above the chart when budgets are shown: the whole budget for these dates as one row of
  // envelopes, one per capped category and as wide as its cap, each filled by what was spent from it.
  function renderBudgets() {
    const m = model, b = m.bud, btn = $('budgetToggle'), strip = $('budgetStrip');
    btn.hidden = false;
    btn.setAttribute('aria-checked', String(m.showB));
    btn.lastChild.textContent = b.on ? 'Budgets' : 'Set budgets';
    btn.title = !b.on ? 'You have no budgets yet: open the Budgets tab to set them'
      : state.acct ? 'Budgets cover all your accounts together: show all accounts to see them' : 'Show what you budgeted next to what you spent';
    strip.hidden = !m.showB;
    if (!m.showB) { strip.innerHTML = ''; return; }
    const G = state.data.groups;
    const left = b.total - b.spent, isOver = left < -0.004;
    const span = Math.abs(b.months - 1) < 0.005 ? 'one month of budget' : (Math.round(b.months * 10) / 10) + ' months of budget';
    const cells = b.cells.slice().sort((x, y) => y.cap - x.cap).map(c => {
      const node = m.byKey[c.key], color = (node && node.color) || m.tones[c.group] || (G[c.group] || {}).color || GRAY;
      const over = c.used - c.cap, cOver = over > 0.004, pct = c.cap > 0 ? Math.min(100, c.used / c.cap * 100) : 100;
      const text = c.label + ': ' + money(c.used) + ' of ' + tidy(c.cap) + ', ' + (cOver ? tidy(over) + ' over' : tidy(-over) + ' left');
      return '<button type="button" class="bcell' + (cOver ? ' over' : '') + '"' + (node ? ' data-key="' + esc(c.key) + '"' : ' disabled') + ' data-group="' + esc(c.group) + '" style="flex-grow:' + Math.max(c.cap, 0.01).toFixed(2) + '" title="' + esc(text) + '" aria-label="' + esc(text) + '">' +
        '<i style="width:' + r1(pct) + '%;background:' + color + '"></i><span>' + esc(c.emoji) + '</span></button>';
    }).join('');
    const overList = b.cells.filter(c => c.used - c.cap > 0.004).sort((x, y) => (y.used - y.cap) - (x.used - x.cap));
    const stats = [
      '<span class="bstat' + (isOver ? ' over' : '') + '"><b>' + (isOver ? '▲ ' + tidy(-left) : tidy(left)) + '</b> ' + (isOver ? 'over budget' : 'left') + '</span>',
      !isOver && b.daysLeft > 0 ? '<span class="bstat"><b>' + money(left / b.daysLeft) + '</b> a day for ' + b.daysLeft + (b.daysLeft === 1 ? ' day' : ' days') + '</span>' : '',
      b.loose > 0.004 ? '<span class="bstat"><b>' + money(b.loose) + '</b> in ' + b.looseCount + (b.looseCount === 1 ? ' category' : ' categories') + ' with no budget</span>' : ''
    ].join('');
    const pace = b.pace < 0.995 && b.total > 0
      ? Math.round(b.pace * 100) + '% of the time gone, ' + Math.round(b.spent / b.total * 100) + '% of the budget used'
      : '';
    strip.innerHTML =
      '<div class="bstrip-top"><div class="bstrip-title"><strong>' + money(b.spent) + '</strong> spent of <strong>' + tidy(b.total) + '</strong> budgeted <span>· ' + span + '</span></div><div class="bstats">' + stats + '</div></div>' +
      '<div class="bcells" role="group" aria-label="Budgets, one box per category">' + cells + '</div>' +
      '<div class="bstrip-foot"><span class="bkey"><i class="k-used"></i>spent<i class="k-room"></i>room left<i class="k-over"></i>over the cap</span>' +
      (pace ? '<span class="bpace">' + pace + '</span>' : '') +
      (overList.length ? '<span class="bover">' + overList.slice(0, 6).map(c => '<button type="button" class="chip over"' + (m.byKey[c.key] ? ' data-key="' + esc(c.key) + '"' : ' disabled') + ' data-group="' + esc(c.group) + '">▲ ' + esc(c.emoji + ' ' + c.label) + ' ' + tidy(c.used - c.cap) + ' over</button>').join('') + '</span>' : '') +
      '</div>';
    paintStrip();
  }

  function listRows() {
    const sel = state.sel;
    let rows = model.inRange;
    const node = sel ? model.byKey[sel] : null;
    if (sel === '_income') { const keys = node ? node.fam : []; rows = rows.filter(t => t.kind !== 'transfer' && keys.indexOf('c:' + t.cat) >= 0); }
    else if (node && node.kids) { const keys = node.kids.map(k => k.key); rows = rows.filter(t => t.kind !== 'transfer' && keys.indexOf('c:' + t.cat) >= 0); }
    else if (sel) rows = rows.filter(t => t.kind !== 'transfer' && 'c:' + t.cat === sel);
    // The search box looks in everything a row shows: every word typed has to be somewhere in it.
    const words = state.q.toLowerCase().split(/\s+/).filter(Boolean);
    if (words.length) rows = rows.filter(t => {
      const text = (t.name + ' ' + ((t.bank && t.bank.name) || '') + ' ' + (t.foreign ? plain(t.foreign.amount) + ' ' + t.foreign.currency : '') + ' ' + t.label + ' ' + t.account + ' ' + t.date + ' ' + longDay(t.date) + ' ' + Math.abs(t.amount).toFixed(2)).toLowerCase();
      return words.every(w => text.indexOf(w) >= 0);
    });
    return rows.slice().sort(state.sort === 'amt'
      ? (a, b) => Math.abs(b.amount) - Math.abs(a.amount)
      : (a, b) => (a.date < b.date ? 1 : a.date > b.date ? -1 : a.id < b.id ? -1 : 1));
  }

  // The merchant's initial sits on a light tint of its category group's colour.
  function tint(t) {
    const g = state.data.groups[t.group];
    const color = (g && g.color) || GRAY;
    return t.kind === 'transfer' || !color ? 'var(--chip)' : 'color-mix(in srgb, ' + color + ' 22%, var(--card))';
  }

  function categoryOptions(selected) {
    const groups = state.data.groups;
    return Object.keys(groups).map(g => {
      const list = state.data.categories.filter(c => c.group === g).sort((a, b) => a.label.localeCompare(b.label));
      return list.length ? '<optgroup label="' + esc(groups[g].label) + '">' + list.map(c =>
        '<option value="' + esc(c.code) + '"' + (selected && selected(c) ? ' selected' : '') + '>' + esc(c.emoji + ' ' + c.label) + '</option>').join('') + '</optgroup>' : '';
    }).join('');
  }

  function renderBulk() {
    const rows = listRows(), ids = rows.map(t => String(t.id));
    Object.keys(state.picked).forEach(id => { if (ids.indexOf(id) < 0) delete state.picked[id]; });
    const n = Object.keys(state.picked).length;
    $('editBtn').setAttribute('aria-pressed', state.edit ? 'true' : 'false');
    $('bulkBar').hidden = !state.edit;
    $('bulkCount').textContent = n + ' selected';
    $('bulkAll').textContent = n && n === rows.length ? 'Select none' : 'Select all ' + comma(rows.length);
    $('bulkAll').disabled = !rows.length;
    $('bulkApply').disabled = !n || $('bulkCat').value === '-';
    const del = $('bulkDelete');
    del.disabled = !n; del.removeAttribute('data-armed'); del.textContent = n ? 'Delete ' + n : 'Delete';
  }

  function rowHtml(t, withDate) {
    const initial = (String(t.name).trim().charAt(0) || '?').toUpperCase();
    const avatar = t.logo && /^https:\/\//.test(t.logo)
      ? '<img class="avatar" src="' + esc(t.logo) + '" alt="" width="20" height="20" loading="lazy" referrerpolicy="no-referrer" data-initial="' + esc(initial) + '">'
      : '<span class="avatar" aria-hidden="true" style="background:' + tint(t) + '">' + esc(initial) + '</span>';
    const on = state.edit && state.picked[t.id];
    const box = state.edit ? '<input type="checkbox" class="pick" data-pick="' + esc(t.id) + '"' + (on ? ' checked' : '') + ' aria-label="Select ' + esc(t.name) + '">' : '';
    const live = state.data.mode === 'live';
    const note = [withDate ? fullDay(t.date) : '', t.pending ? 'Pending' : '', t.foreign ? plain(t.foreign.amount) + ' ' + t.foreign.currency : '', t.bank ? 'Edited' : ''].filter(Boolean).join(' · ');
    const isOpen = live && !state.edit && state.open === String(t.id);
    const more = !live ? '' : '<td class="x">' + (state.edit ? '' :
      '<button type="button" class="row-btn" data-more="' + esc(t.id) + '" aria-expanded="' + (isOpen ? 'true' : 'false') + '" aria-label="Edit ' + esc(t.name) + '" title="Edit">' +
      '<svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><path d="M3 13l0.700-2.900 6.800-6.800a1.400 1.400 0 0 1 2 0l0.200 0.200a1.400 1.400 0 0 1 0 2L5.900 12.300z"/><path d="M9.300 4.500l2.200 2.200"/></svg></button>') + '</td>';
    const editor = isOpen ? '<tr class="editor"><td colspan="5">' + editorHtml(t) + '</td></tr>' : '';
    const cls = [t.kind === 'transfer' ? 'transfer' : '', on ? 'picked' : ''].filter(Boolean).join(' ');
    return '<tr' + (cls ? ' class="' + cls + '"' : '') + (state.edit ? ' data-row="' + esc(t.id) + '"' : live ? ' data-tx="' + esc(t.id) + '"' : '') + '><td class="m"><div class="merchant">' + box + avatar +
      '<span class="name">' + esc(t.name) + '</span>' + (note ? '<span class="note">' + esc(note) + '</span>' : '') + '</div></td>' +
      '<td class="c">' + (state.data.mode === 'live' && !state.edit
        ? '<button type="button" class="cat" data-recat="' + esc(t.id) + '" title="Change category">' + esc(t.emoji + ' ' + t.label) + '</button>' + (t.by === 'ai' ? '<span class="ai-tag" title="Filed by AI. Click the category to correct it: your choice always wins.">AI</span>' : t.by === 'rule' ? '<span class="ai-tag rule" title="Filed by one of your rules (Settings, Rules). A category you pick here still wins.">Rule</span>' : '')
        : esc(t.emoji + ' ' + t.label)) + '</td><td class="a">' + esc(t.account) + '</td>' +
      '<td class="v' + (t.amount > 0 ? ' in' : '') + (live ? ' has-x' : '') + '">' + signed(t.amount) + '</td>' + more + '</tr>' + editor;
  }

  // ---------- editing one transaction ----------

  // The editor under a row. What is in its boxes lives in state.draft, as typed, so a redraw of the list (a
  // sync, the AI filing merchants) never loses it. Nothing is sent until Save, and then all in one go.
  const plain = v => Math.abs(v).toFixed(2);
  const txById = id => state.data.transactions.find(x => String(x.id) === String(id));
  const codeOf = t => { const c = state.data.categories.find(x => x.code === t.cat) || state.data.categories.find(x => x.label === t.label && x.group === t.group); return c ? c.code : ''; };
  // An amount as people type it: "1,234.50", "$25" or "12,50".
  function typed(text) {
    let s = String(text).replace(/[^0-9.,-]/g, '');
    s = /^\d+,\d{1,2}$/.test(s) ? s.replace(',', '.') : s.replace(/,/g, '');
    return s === '' ? NaN : Math.abs(Number(s));
  }
  // What one unit of a currency came to the last time you said so.
  function lastRate(currency) {
    const t = state.data.transactions.filter(x => x.foreign && x.foreign.currency === currency).sort((a, b) => (a.date < b.date ? 1 : -1))[0];
    return t ? Math.abs(t.amount) / t.foreign.amount : 0;
  }
  function draftOf(t) {
    const f = t.foreign && t.foreign.currency !== state.data.currency ? t.foreign : null;
    return { id: String(t.id), name: t.name, dir: t.amount > 0 ? 'in' : 'out', paid: plain(f ? f.amount : t.amount), currency: f ? f.currency : state.data.currency, main: f ? plain(t.amount) : '', guessed: false, date: t.date, cat: codeOf(t), all: false };
  }
  // The draft for this row. When the row changed underneath (a sync, the AI filing it, an undo), the boxes you
  // have not touched follow it, so Save never sends an old value back as if you had chosen it.
  function draftFor(t) {
    const now = draftOf(t);
    let d = state.draft;
    if (!d || d.id !== now.id) d = Object.assign({}, now);
    else [['name'], ['date'], ['cat'], ['dir', 'paid', 'currency', 'main']].forEach(part => {
      if (part.every(k => d[k] === d.was[k])) part.forEach(k => { d[k] = now[k]; });
    });
    d.was = now;
    return (state.draft = d);
  }
  function openEditor(id) {
    const t = txById(id);
    state.open = t ? String(t.id) : null;
    state.draft = null; // editorHtml makes a new one
    renderList();
    const el = $('eName');
    if (!el) return;
    el.focus({ preventScroll: true });
    el.setSelectionRange(el.value.length, el.value.length);
    el.closest('.editor').scrollIntoView({ block: 'nearest' });
  }
  function closeEditor() { state.open = null; state.draft = null; renderList(); }

  // Only what differs from the row is sent. { body } to save, { error } when a box makes no sense, neither when nothing changed.
  function edited(t) {
    const d = state.draft, was = d.was, body = { id: t.id }, abroad = d.currency !== state.data.currency;
    if (!d.name.trim()) return { error: 'Give the transaction a name.' };
    if (!d.date) return { error: 'Pick a date.' };
    const paid = typed(d.paid), main = abroad ? typed(d.main) : paid;
    if (!(paid > 0)) return { error: 'Give an amount, such as 25.00.' };
    if (!(main > 0)) return { error: 'Say what it came to in ' + state.data.currency + ', so your totals stay right.' };
    if (d.name.trim() !== was.name || d.all) body.name = d.name.trim();
    if (d.dir !== was.dir || d.currency !== was.currency || paid !== typed(was.paid) || (abroad && main !== typed(was.main))) {
      body.amount = d.dir === 'in' ? main : -main;
      body.foreign = abroad ? { amount: paid, currency: d.currency } : null;
    }
    if (d.date !== was.date) body.date = d.date;
    // For the whole merchant too, unless it has no category yet: that would only stop it from getting one.
    if (d.cat !== was.cat || (d.all && t.cat !== 'UNCATEGORIZED')) body.category = d.cat;
    if (d.all) body.all = true;
    return Object.keys(body).length > 1 ? { body: body } : {};
  }

  function rateText() {
    const d = state.draft, paid = typed(d.paid), main = typed(d.main);
    return paid > 0 && main > 0 ? '1 ' + d.currency + ' = ' + (main / paid).toFixed(4).replace(/0{1,2}$/, '') + ' ' + state.data.currency + (d.guessed ? ', as last time. Correct it if your statement says otherwise.' : '')
      : 'Your totals are in ' + state.data.currency + ', so say what it came to. It is on your bank statement.';
  }

  function editorHtml(t) {
    const d = draftFor(t), main = state.data.currency, abroad = d.currency !== main, bank = t.bank || {};
    // Under a box you changed: what the bank sent, and a way back to it.
    const was = (field, text) => (bank[field] === undefined ? '' : '<small>Originally ' + esc(text) + ' · <button type="button" class="link" data-put-back="' + field + '">Put back</button></small>');
    const same = t.merchant ? state.data.transactions.filter(x => x.merchant === t.merchant).length : 0, bankName = bank.name || t.name;
    return '<form class="tx-form" id="txForm" autocomplete="off"><div class="tx-fields">' +
      '<label class="f-name">Name <input type="text" id="eName" maxlength="140" value="' + esc(d.name) + '">' + was('name', bank.name) + '</label>' +
      '<label class="f-cat">Category <select id="eCat">' + (t.chosen ? '<option value=""' + (d.cat === '' ? ' selected' : '') + '>↺ Automatic</option>' : '') + categoryOptions(c => c.code === d.cat) + '</select></label>' +
      '<label class="f-date">Date <input type="date" id="eDate" value="' + esc(d.date) + '" max="2100-12-31">' + was('date', bank.date && fullDay(bank.date)) + '</label></div>' +
      '<div class="tx-fields"><div class="f-dir"><span>Kind</span><div class="seg small" role="group" aria-label="Which way the money went"><button type="button" data-dir="out" aria-pressed="' + (d.dir === 'out') + '">Money out</button><button type="button" data-dir="in" aria-pressed="' + (d.dir === 'in') + '">Money in</button></div></div>' +
      '<label class="f-amt">Amount <input type="text" inputmode="decimal" id="ePaid" value="' + esc(d.paid) + '">' + was('amount', bank.amount && signed(bank.amount)) + '</label>' +
      '<label class="f-cur">Currency <select id="eCurrency">' + state.data.currencies.map(c => '<option' + (c === d.currency ? ' selected' : '') + '>' + c + '</option>').join('') + '</select></label>' +
      (abroad ? '<label class="f-main">What it came to in ' + main + ' <input type="text" inputmode="decimal" id="eMain" value="' + esc(d.main) + '" placeholder="0.00"><small id="eRate">' + esc(rateText()) + '</small></label>' : '') + '</div>' +
      (t.merchant ? '<label class="f-all"><input type="checkbox" id="eAll"' + (d.all ? ' checked' : '') + '> ' + (same > 1 ? 'Use this name and category for all ' + same + ' from ' + esc(bankName) + ', and for new ones' : 'Use this name and category for new ones from ' + esc(bankName) + ' too') + '</label>' : '') +
      '<p class="bad" id="eError" role="alert"' + (d.error ? '' : ' hidden') + '>' + esc(d.error || '') + '</p>' +
      '<div class="tx-actions"><button type="button" class="btn tall danger" data-delete="' + esc(t.id) + '">Delete transaction</button><span class="gap"></span>' +
      '<button type="button" class="btn tall" data-close="1">Cancel</button><button type="submit" class="btn tall primary" id="eSave"' + (savable(t) ? '' : ' disabled') + '>Save changes</button></div></form>';
  }
  const savable = t => { const r = edited(t); return Boolean(r.body || r.error); };

  // Redraws the open editor by itself, keeping the cursor where it was.
  function redrawEditor(focusId) {
    const t = txById(state.open), form = $('txForm');
    if (!t || !form) return;
    const id = focusId || (document.activeElement && form.contains(document.activeElement) ? document.activeElement.id : '');
    form.outerHTML = editorHtml(t);
    if (id && $(id)) $(id).focus();
  }

  $('txList').addEventListener('input', e => {
    const d = state.draft, t = d && txById(d.id);
    if (!t || !e.target.closest('#txForm')) return;
    const field = { eName: 'name', eDate: 'date', ePaid: 'paid', eMain: 'main', eCat: 'cat' }[e.target.id];
    if (field) d[field] = e.target.value;
    if (e.target.id === 'eAll') d.all = e.target.checked;
    if (e.target.id === 'eMain') d.guessed = false;
    if (e.target.id === 'ePaid' && d.guessed && typed(d.paid) > 0) { d.main = plain(typed(d.paid) * lastRate(d.currency)); if ($('eMain')) $('eMain').value = d.main; }
    if ($('eRate')) $('eRate').textContent = rateText();
    d.error = ''; $('eError').hidden = true;
    $('eSave').disabled = !savable(t);
  });
  $('txList').addEventListener('change', e => {
    const d = state.draft;
    if (!d || e.target.id !== 'eCurrency') return;
    const main = state.data.currency, next = e.target.value;
    // Back to your own currency: the amount is what it came to. To another one: the amount stays as typed, and
    // what it came to is worked out from the last time, or asked.
    if (next === main) { if (typed(d.main) > 0) d.paid = d.main; d.main = ''; d.guessed = false; }
    else if (!d.main || d.guessed) { const rate = lastRate(next); d.guessed = rate > 0; d.main = rate && typed(d.paid) > 0 ? plain(typed(d.paid) * rate) : ''; }
    d.currency = next; d.error = '';
    redrawEditor(next !== main && !d.main ? 'eMain' : 'eCurrency');
  });
  $('txList').addEventListener('keydown', e => { if (e.key === 'Escape' && e.target.closest('#txForm')) { const id = state.open; closeEditor(); const b = $('txList').querySelector('[data-more="' + CSS.escape(id) + '"]'); if (b) b.focus(); } });
  $('txList').addEventListener('submit', async e => {
    e.preventDefault();
    const t = txById(state.open);
    if (!t || !state.draft) return;
    const r = edited(t), d = state.draft;
    if (r.error) { d.error = r.error; return redrawEditor(); }
    if (!r.body) return;
    // The same change backwards, for Undo. One made for the whole merchant is taken back in the editor.
    const back = { id: t.id };
    if (r.body.name !== undefined) back.name = t.name;
    if (r.body.amount !== undefined) { back.amount = t.amount; back.foreign = t.foreign || null; }
    if (r.body.date !== undefined) back.date = t.date;
    if (r.body.category !== undefined) back.category = t.chosen ? codeOf(t) : '';
    $('eSave').disabled = true;
    try {
      const got = await api('/api/edit', r.body);
      state.open = null; state.draft = null; undoEdit = r.body.all ? null : back;
      await reload();
      const outside = got.date < state.from || got.date > state.to;
      notice('Saved your changes to ' + esc(got.name) + (r.body.all && got.count > 1 ? ', and its name and category for all ' + got.count : '') + '.' + (outside ? ' It is now dated ' + esc(fullDay(got.date)) + ', which is outside the dates shown.' : '') +
        (undoEdit ? ' <button type="button" class="link" data-undo-edit>Undo</button>' : ''));
    } catch (err) { if (state.draft) { d.error = err.message; redrawEditor(); } else notice(esc(err.message), true); }
  });
  let undoEdit = null;

  // Clicking a category in the list swaps it for a picker. The choice is remembered for that merchant.
  function openPicker(button) {
    const t = state.data.transactions.find(x => String(x.id) === button.getAttribute('data-recat'));
    if (!t) return;
    const html = '<select class="cat-pick" aria-label="Category for ' + esc(t.name) + '">' +
      (t.chosen ? '<option value="">↺ Back to automatic</option>' : '') +
      categoryOptions(c => c.code === t.cat || (c.label === t.label && c.group === t.group));
    const cell = button.parentNode;
    cell.innerHTML = html + '</select>';
    const pick = cell.firstChild;
    let done = false;
    const close = () => { if (!done) { done = true; renderList(); } };
    pick.addEventListener('change', async () => {
      done = true;
      try {
        const r = await api('/api/categorize', { id: t.id, code: pick.value });
        const label = pick.value ? pick.options[pick.selectedIndex].textContent : 'automatic';
        await reload();
        notice(esc(r.merchant) + ' is now ' + esc(label) + (r.count > 1 ? ', for all ' + r.count + ' of its transactions.' : '.'));
      } catch (err) { notice(esc(err.message), true); renderList(); }
    });
    pick.addEventListener('blur', close);
    pick.addEventListener('keydown', e => { if (e.key === 'Escape') close(); });
    pick.focus();
  }

  function renderList() {
    const rows = listRows(), shown = rows.slice(0, state.shown), node = state.sel ? model.byKey[state.sel] : null;
    $('chipSlot').innerHTML = node
      ? '<button type="button" class="chip" id="chip" aria-label="Clear filter: ' + esc(node.name || node.label) + '">' + (String(node.key).indexOf('c:') === 0 ? '' : '<i style="background:' + node.color + '"></i>') + '<span>' + esc(String(node.key).indexOf('c:') === 0 ? node.label : node.name || node.label) + '</span>' +
        '<svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12"><path d="M3 3l6 6M9 3l-6 6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" fill="none"/></svg></button>'
      : '<span class="chip-all">All categories</span>';

    let html = '';
    if (!rows.length) {
      html = '<p class="empty-list">' + (state.q.trim() ? 'Nothing matches “' + esc(state.q.trim()) + '” in these dates.' : 'No transactions here for these dates.') + '</p>';
    } else if (state.sort === 'amt') {
      html = '<table class="tx" aria-label="Transactions, largest first"><tbody>' + shown.map(t => rowHtml(t, true)).join('') + '</tbody></table>';
    } else {
      const totals = {};
      rows.forEach(t => { if (t.kind !== 'transfer') totals[t.date] = (totals[t.date] || 0) + t.amount; });
      let day = null;
      shown.forEach(t => {
        if (t.date !== day) {
          if (day !== null) html += '</tbody></table>';
          day = t.date;
          html += '<div class="day-head"><span>' + longDay(day) + '</span><span>' + signed(totals[day] || 0) + '</span></div>' +
            '<table class="tx" aria-label="Transactions on ' + longDay(day) + '"><tbody>';
        }
        html += rowHtml(t, false);
      });
      html += '</tbody></table>';
    }
    if (rows.length > shown.length) {
      html += '<div class="more"><button type="button" class="btn" id="moreBtn">Show ' + Math.min(PAGE, rows.length - shown.length) + ' more of ' + comma(rows.length) + '</button></div>';
    }
    const held = document.activeElement && document.activeElement.closest && document.activeElement.closest('#txForm') ? document.activeElement : null;
    const caret = held && held.type === 'text' ? [held.selectionStart, held.selectionEnd] : null;
    $('txList').innerHTML = html;
    if (held && $(held.id)) { $(held.id).focus({ preventScroll: true }); if (caret) $(held.id).setSelectionRange(caret[0], caret[1]); }
    $('txList').classList.toggle('editing', state.edit);
    renderBulk();
    $('txList').classList.toggle('hide-c', !cols.c);
    $('txList').classList.toggle('hide-a', !cols.a);
    $('csvBtn').disabled = !rows.length;
    const gone = state.data.deleted || 0;
    $('restoreBtn').hidden = !gone;
    $('restoreBtn').textContent = 'Restore ' + gone + ' deleted';

    // The strip above the list. The count takes every listed row, transfers included. Income and spending
    // are the category totals net of refunds, the same figures as the overview. The biggest and the
    // average are of the purchases: rows filed under a spending category with money going out.
    const counted = rows.filter(t => t.kind !== 'transfer');
    const earned = counted.reduce((a, t) => a + (t.kind === 'income' ? t.amount : 0), 0);
    const paid = counted.reduce((a, t) => a + (t.kind === 'expense' ? -t.amount : 0), 0);
    const bought = counted.filter(t => t.kind === 'expense' && t.amount < 0);
    const big = bought.reduce((a, t) => (!a || t.amount < a.amount ? t : a), null);
    const mean = bought.length ? bought.reduce((a, t) => a - t.amount, 0) / bought.length : 0;
    const set = (id, text, positive) => { const el = $(id); el.textContent = text; el.className = positive ? 'in' : ''; };
    set('sCount', comma(rows.length));
    $('sMax').innerHTML = big ? money(big.amount) + ' <small>' + esc(big.name) + '</small>' : '–';
    set('sAvg', bought.length ? money(mean) : '–');
    set('sIn', signed(earned), earned > 0.004);
    set('sOut', money(paid));
    $('sIn').parentNode.hidden = !counted.some(t => t.kind === 'income');
    $('sOut').parentNode.hidden = !counted.some(t => t.kind === 'expense');
  }

  // The listed transactions as a CSV file: money in is positive, money out negative.
  function csvText(rows) {
    const G = state.data.groups;
    const cell = v => { const s = String(v == null ? '' : v); return /[",\r\n]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s; };
    // Text from the bank that starts like a formula is prefixed so a spreadsheet shows it instead of running it.
    const text = v => { const s = String(v == null ? '' : v); return /^[=+\-@\t\r]/.test(s) ? "'" + s : s; };
    const abroad = rows.some(t => t.foreign); // two more columns, only where something was paid in another currency
    const lines = [['Date', 'Merchant', 'Category', 'Group', 'Account', 'Amount', 'Pending'].concat(abroad ? ['Paid', 'Paid in'] : []).join(',')];
    rows.forEach(t => {
      const f = t.foreign;
      lines.push([t.date, text(t.name), text(t.label), (G[t.group] || {}).label || t.group, text(t.account), t.amount.toFixed(2), t.pending ? 'yes' : 'no'].concat(!abroad ? [] : f ? [(t.amount < 0 ? -f.amount : f.amount).toFixed(2), f.currency] : ['', '']).map(cell).join(','));
    });
    return lines.join('\r\n') + '\r\n';
  }

  function downloadCsv() {
    const rows = listRows();
    if (!rows.length) return;
    const node = state.sel ? model.byKey[state.sel] : null;
    const slug = node ? '-' + String(node.name || node.label).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') : '';
    saveFile('transactions-' + state.from + '-to-' + state.to + slug + '.csv', csvText(rows), 'text/csv;charset=utf-8').catch(e => notice(esc(e.message), true));
  }

  // The account being shown may be gone: disconnected, or no longer shared after an update. This runs
  // before anything is worked out from the filter, or the page would show an empty month for it.
  function checkAccount() {
    const key = state.acct;
    if (key && !state.data.items.some(i => 'i:' + i.id === key || (i.accountList || []).some(a => 'a:' + a.id === key))) state.acct = '';
  }

  function renderAll() {
    checkAccount();
    model = compute();
    if (state.sel && !model.byKey[state.sel]) state.sel = null;
    renderHeader(); renderFilters(); renderTiles(); renderBudgets(); renderChart(); renderList();
    window.dispatchEvent(new Event('brooklet-data'));
  }

  function reveal() {
    setTimeout(() => {
      const calm = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      $('txMarker').scrollIntoView({ block: 'nearest', behavior: calm ? 'auto' : 'smooth' });
    }, 60);
  }

  function choose(key) {
    if (!key || !model.byKey[key] || model.byKey[key].inert) return;
    state.sel = state.sel === key ? null : key;
    state.shown = PAGE;
    paintChart(); renderList();
    if (state.sel) reveal();
  }

  // ---------- accounts ----------

  // The desktop app says so itself; in a browser tab the page does everything the browser's own way.
  const desktop = () => Boolean(state.data && state.data.app && state.data.app.desktop);

  // A web address opens in the person's own browser: the desktop app is asked to do it, a browser opens a tab.
  function openOutside(url) {
    if (desktop()) return api('/api/desktop/open', { url: url }).then(() => true);
    return Promise.resolve(Boolean(window.open(url, '_blank', 'noopener')));
  }
  document.addEventListener('click', e => {
    const a = e.target.closest ? e.target.closest('a[target="_blank"]') : null;
    if (!a || !desktop()) return;
    e.preventDefault();
    openOutside(a.href).catch(err => notice(esc(err.message), true));
  });

  // Saving a file: through the system's own "save" window in the desktop app, as a download in a browser.
  // Resolves false when the person closes that window without saving.
  async function saveFile(name, text, type) {
    if (desktop()) return (await api('/api/desktop/save', { name: name, text: text })).saved;
    const url = URL.createObjectURL(new Blob([text], { type: type }));
    const a = document.createElement('a');
    a.href = url; a.download = name;
    document.body.appendChild(a); a.click(); a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 5000);
    return true;
  }

  let linkRun = 0; // goes up when a connection attempt is abandoned, so its polling stops
  // The wait between two looks at how it is going. It is cut short when the person comes back, because a
  // page in the background has its timers slowed down, to as little as once a minute.
  let lookNow = () => {};
  const pause = ms => new Promise(done => { const t = setTimeout(done, ms); lookNow = () => { clearTimeout(t); done(); }; });
  window.addEventListener('focus', () => lookNow());
  document.addEventListener('visibilitychange', () => { if (!document.hidden) lookNow(); });
  // linked.html says "back" when Plaid has sent the person there; a tab that connected a bank says "changed".
  const linkChannel = window.BroadcastChannel ? new BroadcastChannel('brooklet-link') : null;
  if (linkChannel) linkChannel.onmessage = e => {
    if (e.data === 'back') lookNow();
    else if (e.data === 'changed' && state.data && state.data.mode !== 'live') reload().catch(() => {});
  };
  function cancelLink() { linkRun++; setBusy(false); }

  // What the person is told while a bank is being connected, when no other part of the page is doing the
  // telling (the setup guide does its own): the line at the top of the page.
  function linkNotice(stage, info) {
    const link = info.url ? '<a href="' + esc(info.url) + '" target="_blank" rel="noopener">Open Plaid\'s page</a>' : '';
    if (stage === 'nokeys') notice('To connect a bank you first need your own Plaid keys, which are free. <button type="button" class="link" data-go="setup:bank">The setup guide walks you through it</button>.');
    else if (stage === 'found') notice('Found a bank link already set up on this computer. Fetching your transactions…');
    else if (stage === 'waiting') notice((info.opened ? 'Finish connecting on the Plaid page that opened in your browser. ' + link + ' again if you closed it.' : link + ' to choose your bank and sign in.') +
      ' This page carries on by itself when you are done. <button type="button" class="link" data-cancel-link>Cancel</button>');
    else if (stage === 'back') notice('Back from Plaid. Getting your accounts…');
    else if (stage === 'cancelled') notice('Nothing was connected.');
    else if (stage === 'connected') notice(info.repaired ? 'Done. The connection is up to date, and shares the accounts you chose on Plaid\'s page.' : 'Connected ' + esc(info.banks.join(', ') || 'your bank') + '. Fetching your transactions…');
    else if (stage === 'settling') notice('Waiting for your bank to send transactions…');
    else if (stage === 'loaded') notice(info.count
      ? 'Loaded ' + comma(info.count) + ' transactions. Older history can keep arriving for a few minutes: press Refresh to pick it up.'
      : 'Connected, but no transactions have arrived yet. Press Refresh in a minute.');
    else if (stage === 'timeout') notice('That took too long, so the connection attempt was dropped. Start again when you are ready.');
    else if (stage === 'error') notice(esc(info.message), true);
  }

  // Connecting a bank happens on Plaid's own page, in the person's browser. This starts it, then asks
  // every few seconds whether they have finished there. `on(stage, info)` hears how it is going.
  async function connect(itemId, on) {
    on = on || linkNotice;
    if (!state.data.plaid.configured) return on('nokeys', {});
    // A browser only lets a page open a tab while it is handling a click, so the tab is opened now and
    // pointed at Plaid once the address is known. The desktop app opens the address in your browser itself.
    const inApp = desktop(), tab = inApp ? null : window.open('about:blank', '_blank');
    const run = ++linkRun;
    setBusy(true);
    try {
      const start = await api('/api/link/start', itemId ? { item: itemId } : {});
      let opened = Boolean(tab);
      if (tab) tab.location.href = start.url;
      else if (inApp) opened = await openOutside(start.url).catch(() => false);
      on('waiting', { url: start.url, opened: opened });
      setBusy(false);
      for (let i = 0; i < 600 && run === linkRun; i++) {
        await pause(3000);
        if (run !== linkRun) return;
        let got;
        try {
          got = await api('/api/link/check', { id: start.id });
          if (got.finished) {
            // Done on Plaid's page. Its tab normally closes itself; if it is still there, it is closed from here.
            if (tab && !tab.closed) tab.close();
            window.focus();
            on('back', {});
            got = await api('/api/link/check', { id: start.id });
          }
        } catch (e) { if (e.code === 'LINK_EXPIRED') throw e; continue; } // a dropped request is simply asked again
        if (!got.done) continue;
        if (got.cancelled) return on('cancelled', {});
        on('connected', { repaired: Boolean(got.repaired), banks: got.banks || [] });
        await reload();
        if (linkChannel) linkChannel.postMessage('changed');
        if (!got.repaired) await settle(on);
        return;
      }
      if (run === linkRun) on('timeout', {});
    } catch (e) { if (tab && !tab.closed && tab.location.href === 'about:blank') tab.close(); on('error', { message: e.message, code: e.code }); }
    setBusy(false);
  }

  // A bank already linked through the Plaid command-line tool on this computer, taken up because the
  // person said so (the page offers it when the server has found one). Nothing new is set up: the app
  // reads the transactions through the tool.
  async function useTool(on) {
    on = on || linkNotice;
    setBusy(true);
    try {
      const found = await api('/api/import-cli', {});
      if (!found.imported) { await reload(); on('error', { message: 'The Plaid command-line tool has no bank link to use any more.' }); }
      else {
        on('found', {});
        await api('/api/sync', {});
        await reload();
        await settle(on);
      }
    } catch (e) { on('error', { message: e.message, code: e.code }); }
    setBusy(false);
  }

  // No budgets yet, and the setup guide has not asked about them.
  const needsBudgets = () => Boolean(state.data) && state.data.settings.budgetsAsked === false && !Object.keys(state.data.budgets).length;
  // What the setup guide has still to ask, one at a time: 'ai', then 'budgets', then nothing.
  const nextQuestion = () => (needsAi() ? 'ai' : needsBudgets() ? 'budgets' : '');

  // A tidy cap just above an average: the next 5 under $100, the next 10 under $1,000, the next 50 above.
  const roundUp = v => { const step = v < 100 ? 5 : v < 1000 ? 10 : 50; return Math.ceil((v - 0.004) / step) * step; };

  // Asks the AI for monthly caps. `body.months` is how many of the latest months to go by; without it, all.
  async function suggestBudgets(body, signal) {
    const res = await fetch('/api/ai/budgets', {
      method: 'POST', signal: signal,
      headers: { 'Content-Type': 'application/json', 'X-Requested-With': 'local-app' },
      body: JSON.stringify(body || {})
    });
    const j = await res.json().catch(() => ({}));
    if (!res.ok) throw new Error(j.error || 'The suggestion failed (' + res.status + ').');
    return j;
  }

  // Whether to use AI has not been asked yet, and none is in use.
  const needsAi = () => Boolean(state.data) && state.data.settings.aiAsked === false && state.data.ai.provider === 'off';

  // Saves a choice of AI provider and checks that it answers. The provider's own suggestion is saved when no
  // model was chosen, so the app has one to use. `more` is anything else to save along with it.
  async function saveAi(ai, more) {
    let view = await api('/api/settings', Object.assign({ ai: ai }, more));
    const status = ai.provider === 'off' ? null : await api('/api/ai/status?fresh=1');
    if (status && status.ready && (!ai.model || !ai.smallModel)) {
      const fill = {}, small = status.suggested.small || status.suggested.model;
      if (!ai.model && status.suggested.model) fill.model = status.suggested.model;
      if (!ai.smallModel && small) fill.smallModel = small;
      if (Object.keys(fill).length) view = await api('/api/settings', { ai: Object.assign({ provider: ai.provider }, fill) });
    }
    return { view: view, status: status };
  }

  async function useSample(on) {
    setBusy(true);
    try {
      await api('/api/sample', { on: on });
      await reload();
      notice(on ? 'These are made-up accounts for trying things out. When you are ready for your own, press <button type="button" class="link" data-go="setup">Add an account</button>; the sample is removed on the <button type="button" class="link" data-go="accounts">Accounts</button> page.' : 'The sample data was removed.', false, on);
    } catch (e) { notice(esc(e.message), true); }
    setBusy(false);
  }

  // A bank can take a little while to hand over the first batch, so ask a few more times.
  async function settle(on) {
    const mine = () => state.data.transactions.some(t => String(t.id).indexOf('sample-') !== 0);
    for (let i = 0; i < 6 && state.data.mode === 'live' && !mine(); i++) {
      on('settling', {});
      await new Promise(r => setTimeout(r, 4000));
      await api('/api/sync', {});
      await reload();
    }
    on('loaded', { count: mine() ? state.data.transactions.length : 0 });
  }

  // Asks the banks for anything new: all of them, or just the one with this id.
  async function sync(quiet, item) {
    setBusy(true);
    try {
      if (!quiet) notice(item ? 'Refreshing…' : 'Refreshing every bank…');
      const r = await api('/api/sync', item ? { item: item } : {});
      await reload();
      if (r.errors && r.errors.length) {
        notice(r.errors.map(e => esc(e.institution + ': ' + e.message) + (e.code === 'ITEM_LOGIN_REQUIRED' ? ' Open Accounts and press Reconnect.' : '')).join('<br>'), true);
      } else if (!quiet) {
        notice('Up to date: ' + r.added + ' new, ' + r.modified + ' changed, ' + r.removed + ' removed.');
      }
    } catch (e) { if (!quiet) notice(esc(e.message), true); }
    setBusy(false);
  }

  // Group colours as the theme wants them; `base` keeps what the data said, for when the theme changes.
  function themeColours() {
    const g = state.data.groups;
    Object.keys(g).forEach(k => { if (!g[k].base) g[k].base = g[k].color; g[k].color = tone(g[k].base); });
  }

  async function reload() {
    state.data = await api('/api/data');
    themeColours();
    setCurrency(state.data.currency);
    if (state.preset !== 'custom' || !state.from || !state.to) {
      const r = presetRange(state.preset === 'custom' ? 'this' : state.preset);
      state.from = r[0]; state.to = r[1];
      if (state.preset === 'custom') state.preset = 'this';
    }
    const keep = $('bulkCat').value;
    $('bulkCat').innerHTML = '<option value="-">Set category…</option><option value="">↺ Automatic</option>' + categoryOptions();
    if (keep) $('bulkCat').value = keep;
    const was = $('addCat').value;
    $('addCat').innerHTML = '<option value="">Work it out for me</option>' + categoryOptions();
    $('addCat').value = was;
    renderAll();
    watchFiling();
    loaded();
  }

  // Filing new merchants with AI carries on after a sync has answered. While it runs the page asks
  // again every two seconds, and says what was filed when it finishes.
  let filingTimer = null, filingSeen = null, filingLooked = Date.now();
  function watchFiling() {
    const a = state.data.auto;
    if (!a) return;
    const at = (a.last && a.last.at) || '';
    if (filingSeen === null) filingSeen = at;
    // Only a run that finished since the page last looked is news. An older one turning up means the
    // data was swapped underneath (a backup was restored), and that is not the AI filing anything.
    const fresh = Date.parse(at) >= filingLooked - 2000;
    filingLooked = Date.now();
    if (a.running) {
      if (!filingTimer) filingTimer = setTimeout(() => { filingTimer = null; reload().catch(() => {}); }, 2000);
      return;
    }
    if (at && at !== filingSeen && fresh && a.last.filed) {
      const done = (a.recent || []).filter(r => r.at === at);
      notice('AI filed ' + a.last.filed + (a.last.filed === 1 ? ' new merchant: ' : ' new merchants: ') +
        done.slice(0, 5).map(r => esc(r.name) + ' as ' + esc(r.emoji + ' ' + r.label)).join(', ') + (done.length > 5 ? ' and ' + (done.length - 5) + ' more' : '') +
        '. They are marked AI in the list; click a category to correct one.');
    }
    filingSeen = at;
  }
  let loaded;
  const firstLoad = new Promise(resolve => { loaded = resolve; });

  // ---------- events ----------

  $('plot').addEventListener('click', e => {
    const el = e.target.closest('[data-key]');
    if (el) choose(el.getAttribute('data-key'));
  });
  $('plot').addEventListener('mouseover', e => {
    const el = e.target.closest('[data-key]'), key = el ? el.getAttribute('data-key') : null;
    if (key !== state.hover) { state.hover = key; paintChart(); }
  });
  $('plot').addEventListener('mouseleave', () => { if (state.hover) { state.hover = null; paintChart(); } });

  $('budgetToggle').addEventListener('click', () => {
    if (!model.bud.on) return goto('budgets');
    if (state.acct) return notice('Budgets cover all your accounts together. Show all accounts to see them next to what you spent.', false, true);
    state.budgets = !state.budgets;
    try { localStorage.setItem('brooklet-budget-view', state.budgets ? 'on' : 'off'); } catch (e) {}
    renderAll();
  });
  $('budgetStrip').addEventListener('click', e => {
    const el = e.target.closest('[data-key]');
    if (el) choose(el.getAttribute('data-key'));
  });

  $('presets').addEventListener('click', e => {
    const b = e.target.closest('[data-preset]');
    if (!b) return;
    state.preset = b.getAttribute('data-preset');
    const r = presetRange(state.preset);
    state.from = r[0]; state.to = r[1]; state.shown = PAGE;
    renderAll();
  });
  $('sorts').addEventListener('click', e => {
    const b = e.target.closest('[data-sort]');
    if (!b) return;
    state.sort = b.getAttribute('data-sort'); state.shown = PAGE;
    renderFilters(); renderList();
  });
  ['from', 'to'].forEach(id => $(id).addEventListener('change', e => {
    if (!e.target.value) return;
    state[id] = e.target.value; state.preset = 'custom'; state.shown = PAGE;
    renderAll();
  }));
  $('chipSlot').addEventListener('click', e => {
    if (!e.target.closest('#chip')) return;
    state.sel = null; state.shown = PAGE;
    paintChart(); renderList();
  });
  $('txList').addEventListener('click', e => {
    const cat = e.target.closest('[data-recat]');
    if (cat) return openPicker(cat);
    const act = e.target.closest('[data-more], [data-delete], [data-close], [data-dir], [data-put-back]');
    if (act) return rowAction(act);
    if (e.target.closest('.editor')) return;
    const row = state.edit ? e.target.closest('[data-row]') : null;
    if (row) {
      const id = row.getAttribute('data-row');
      if (state.picked[id]) delete state.picked[id]; else state.picked[id] = true;
      const box = row.querySelector('.pick');
      if (box) box.checked = Boolean(state.picked[id]);
      row.classList.toggle('picked', Boolean(state.picked[id]));
      return renderBulk();
    }
    if (e.target.closest('#moreBtn')) { state.shown += PAGE; return renderList(); }
    // Anywhere else on a row opens it for editing, unless the click ended a text selection.
    const line = e.target.closest('[data-tx]');
    if (line && !e.target.closest('button, a, select') && !String(window.getSelection())) { const id = line.getAttribute('data-tx'); if (state.open === id) closeEditor(); else openEditor(id); }
  });
  // A merchant logo that fails to load falls back to the merchant's initial.
  $('txList').addEventListener('error', e => {
    const img = e.target;
    if (!img || img.tagName !== 'IMG') return;
    const span = document.createElement('span');
    span.className = 'avatar'; span.setAttribute('aria-hidden', 'true'); span.textContent = img.getAttribute('data-initial') || '?';
    img.replaceWith(span);
  }, true);

  $('csvBtn').addEventListener('click', downloadCsv);

  // The editor's own buttons. Deleting stays on this computer and can be undone, like every other change.
  async function rowAction(el) {
    const d = state.draft;
    if (el.hasAttribute('data-more')) { const id = el.getAttribute('data-more'); return state.open === id ? closeEditor() : openEditor(id); }
    if (el.hasAttribute('data-close')) return closeEditor();
    if (el.hasAttribute('data-dir')) { d.dir = el.getAttribute('data-dir'); redrawEditor(); return $('txForm').querySelector('[data-dir="' + d.dir + '"]').focus(); }
    if (el.hasAttribute('data-put-back')) {
      const field = el.getAttribute('data-put-back'), bank = txById(state.open).bank;
      if (field === 'name') d.name = bank.name;
      else if (field === 'date') d.date = bank.date;
      else { d.paid = plain(bank.amount); d.dir = bank.amount > 0 ? 'in' : 'out'; d.currency = state.data.currency; d.main = ''; d.guessed = false; }
      return redrawEditor({ name: 'eName', date: 'eDate', amount: 'ePaid' }[field]);
    }
    const id = el.getAttribute('data-delete'), t = txById(id);
    try {
      await api('/api/delete', { ids: [id] });
      state.open = null; state.draft = null;
      await reload();
      notice('Deleted ' + esc(t ? t.name : 'the transaction') + ' from the app.' + undoButton([id]));
    } catch (err) { notice(esc(err.message), true); }
  }

  const undoButton = ids => ' <button type="button" class="link" data-undo="' + esc(ids.join(',')) + '">Undo</button>';
  $('notice').addEventListener('click', async e => {
    if (e.target.closest('[data-undo-edit]') && undoEdit) {
      const back = undoEdit; undoEdit = null;
      try { const r = await api('/api/edit', back); await reload(); notice(esc(r.name) + ' is back to how it was.'); } catch (err) { notice(esc(err.message), true); }
      return;
    }
    const undo = e.target.closest('[data-undo]');
    if (!undo) return;
    try {
      const r = await api('/api/restore-deleted', { ids: undo.getAttribute('data-undo').split(',') });
      await reload();
      notice('Restored ' + r.count + (r.count === 1 ? ' transaction.' : ' transactions.'));
    } catch (err) { notice(esc(err.message), true); }
  });
  $('restoreBtn').addEventListener('click', async () => {
    try {
      const r = await api('/api/restore-deleted', {});
      await reload();
      notice('Restored ' + r.count + (r.count === 1 ? ' transaction.' : ' transactions.'));
    } catch (err) { notice(esc(err.message), true); }
  });
  $('bulkDelete').addEventListener('click', async () => {
    const b = $('bulkDelete'), ids = Object.keys(state.picked);
    if (!ids.length) return;
    if (b.getAttribute('data-armed') !== 'yes') {
      b.setAttribute('data-armed', 'yes'); b.textContent = 'Confirm delete ' + ids.length;
      setTimeout(() => { if (b.getAttribute('data-armed') === 'yes') renderBulk(); }, 5000);
      return;
    }
    try {
      const r = await api('/api/delete', { ids: ids });
      state.picked = {};
      await reload();
      notice('Deleted ' + r.count + (r.count === 1 ? ' transaction' : ' transactions') + ' from the app.' + undoButton(ids));
    } catch (err) { notice(esc(err.message), true); }
  });

  // Light and dark.
  const applyTheme = theme => {
    document.documentElement.setAttribute('data-theme', theme);
    $('themeBtn').setAttribute('aria-checked', theme === 'dark' ? 'true' : 'false');
  };
  applyTheme(document.documentElement.getAttribute('data-theme') === 'dark' ? 'dark' : 'light');
  $('themeBtn').addEventListener('click', () => {
    const next = document.documentElement.getAttribute('data-theme') === 'dark' ? 'light' : 'dark';
    try { localStorage.setItem('brooklet-theme', next); } catch (e) {}
    applyTheme(next);
    if (state.data) { themeColours(); renderAll(); }
  });

  // Edit multiple: tick rows, choose a category, apply it to just those transactions.
  $('editBtn').addEventListener('click', () => { state.edit = !state.edit; state.picked = {}; state.open = null; state.draft = null; renderList(); });
  $('bulkDone').addEventListener('click', () => { state.edit = false; state.picked = {}; renderList(); });
  $('bulkAll').addEventListener('click', () => {
    const rows = listRows(), all = Object.keys(state.picked).length === rows.length;
    state.picked = {};
    if (!all) rows.forEach(t => { state.picked[t.id] = true; });
    renderList();
  });
  $('bulkCat').addEventListener('change', renderBulk);
  $('bulkApply').addEventListener('click', async () => {
    const ids = Object.keys(state.picked), pick = $('bulkCat'), code = pick.value;
    if (!ids.length || code === '-') return;
    const label = code ? pick.options[pick.selectedIndex].textContent : 'automatic';
    try {
      const r = await api('/api/categorize', { ids: ids, code: code });
      state.picked = {};
      await reload();
      notice(comma(r.count) + (r.count === 1 ? ' transaction is now ' : ' transactions are now ') + esc(label) + '.');
    } catch (err) { notice(esc(err.message), true); }
  });

  // Sidebar.
  const applySide = hidden => {
    $('shell').classList.toggle('collapsed', hidden);
    $('sideToggle').setAttribute('aria-expanded', hidden ? 'false' : 'true');
    $('sideToggle').setAttribute('aria-label', hidden ? 'Show sidebar' : 'Hide sidebar');
  };
  let sideHidden = false;
  try { sideHidden = localStorage.getItem('brooklet-sidebar') === 'hidden'; } catch (e) {}
  applySide(sideHidden);
  $('sideToggle').addEventListener('click', () => {
    sideHidden = !sideHidden;
    applySide(sideHidden);
    try { localStorage.setItem('brooklet-sidebar', sideHidden ? 'hidden' : 'shown'); } catch (e) {}
    renderChart();
  });
  const navLinks = Array.prototype.slice.call(document.querySelectorAll('.side-link[data-nav]'));
  const markNav = which => navLinks.forEach(b => { if (b.getAttribute('data-nav') === which) b.setAttribute('aria-current', 'true'); else b.removeAttribute('aria-current'); });
  // Two pages share the window: the cash flow (chart and transactions) and the budgets.
  const PAGES = { flow: 'Cash flow', budgets: 'Budgets', accounts: 'Accounts', settings: 'Settings', setup: 'Add an account' };
  // With no accounts yet, the cash flow page has nothing to draw, so the setup guide stands in for it.
  // Then the welcome takes the whole window: no sidebar and no title bar until there is something to show.
  function showPage() {
    const empty = !state.data || state.data.mode !== 'live';
    // The setup guide keeps the window to itself until it is finished, though accounts have arrived by then.
    const guiding = state.page === 'setup' && document.body.getAttribute('data-guiding') === 'yes';
    const welcome = guiding || (Boolean(state.data) && empty && (state.page === 'flow' || state.page === 'setup'));
    $('setup').hidden = !(state.page === 'setup' || (state.page === 'flow' && empty));
    $('pageTitle').textContent = empty && (state.page === 'flow' || state.page === 'setup') ? 'Welcome' : PAGES[state.page];
    document.body.setAttribute('data-welcome', welcome ? 'yes' : 'no');
  }
  // `part` picks a section of the Settings page, as in goto('settings', 'ai').
  function goto(page, part) {
    if ((PAGES[page] ? page : 'flow') !== state.page) notice(''); // a message about one page does not follow you to another
    state.page = PAGES[page] ? page : 'flow';
    document.body.setAttribute('data-page', state.page);
    $('budgetPage').hidden = state.page !== 'budgets';
    $('accountsPage').hidden = state.page !== 'accounts';
    $('settingsPage').hidden = state.page !== 'settings';
    showPage();
    try { history.replaceState(null, '', location.pathname + location.search + (state.page === 'flow' ? '' : '#' + state.page + (part ? '/' + part : ''))); } catch (e) {}
    markNav(state.page === 'flow' ? 'top' : state.page);
    window.scrollTo(0, 0);
    window.dispatchEvent(new CustomEvent('brooklet-page', { detail: { page: state.page, part: part || null } }));
  }
  const fromHash = () => { const m = location.hash.match(/^#(budgets|accounts|settings|setup)(?:\/([a-z]+))?$/); return m ? [m[1], m[2] || null] : ['flow', null]; };
  // The address can change without a click here: the back button, a bookmark, a link from another part of the page.
  window.addEventListener('hashchange', () => { const want = fromHash(); if (want[0] !== state.page || (want[0] === 'settings' && want[1])) goto(want[0], want[1]); });
  navLinks.forEach(b => b.addEventListener('click', () => {
    const which = b.getAttribute('data-nav');
    if (which === 'budgets' || which === 'settings' || which === 'accounts') return goto(which);
    if (state.acct && which === 'top') return pickAccount('');
    if (state.page !== 'flow') goto('flow');
    const calm = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    const top = which === 'tx' ? $('txMarker').parentNode.getBoundingClientRect().top + window.scrollY - 16 : 0;
    window.scrollTo({ top: top, behavior: calm ? 'auto' : 'smooth' });
  }));
  window.addEventListener('scroll', () => { if (state.page === 'flow') markNav($('txMarker').getBoundingClientRect().top < window.innerHeight * 0.5 ? 'tx' : 'top'); }, { passive: true });

  $('logosBox').addEventListener('change', async () => {
    try { await api('/api/settings', { logos: $('logosBox').checked }); await reload(); }
    catch (err) { notice(esc(err.message), true); }
  });
  Array.prototype.forEach.call($('colsBody').querySelectorAll('[data-col]'), box => { box.checked = cols[box.getAttribute('data-col')] !== false; });
  $('colsBody').addEventListener('change', e => {
    const box = e.target.closest('[data-col]');
    if (!box) return;
    cols[box.getAttribute('data-col')] = box.checked;
    try { localStorage.setItem('brooklet-columns', JSON.stringify(cols)); } catch (err) {}
    renderList();
  });

  $('syncBtn').addEventListener('click', () => sync(false));

  // Accounts: the sidebar list and the picker in the header choose which one is shown.
  $('acctList').addEventListener('click', e => {
    const b = e.target.closest('[data-acct]');
    if (b) pickAccount(state.acct === b.getAttribute('data-acct') ? '' : b.getAttribute('data-acct'));
  });
  $('acctPick').addEventListener('change', () => pickAccount($('acctPick').value));
  $('addAcct').addEventListener('click', () => goto('setup'));
  $('txSearch').addEventListener('input', () => { state.q = $('txSearch').value; state.shown = PAGE; renderList(); });

  // Links inside a notice: "open Settings", and "cancel" for a connection in progress.
  $('notice').addEventListener('click', e => {
    const go = e.target.closest('[data-go]');
    if (go) { const to = go.getAttribute('data-go').split(':'); notice(''); return goto(to[0], to[1]); }
    if (e.target.closest('[data-cancel-link]')) { cancelLink(); return notice('Cancelled. Nothing was connected.'); }
    if (e.target.closest('[data-dismiss]')) notice('');
  });

  // A transaction typed in by hand.
  $('addMenu').addEventListener('toggle', () => { if ($('addMenu').open && !$('addDate').value) $('addDate').value = state.data.today; });
  $('addForm').addEventListener('submit', async e => {
    e.preventDefault();
    const amount = Math.abs(Number($('addAmount').value));
    try {
      await api('/api/tx/add', { date: $('addDate').value, name: $('addName').value, amount: $('addKind').value === 'in' ? amount : -amount, category: $('addCat').value });
      $('addName').value = ''; $('addAmount').value = '';
      $('addMenu').open = false;
      await reload();
      notice('Added. It is in the list under its date; delete it there like any other transaction.');
    } catch (err) { notice(esc(err.message), true); }
  });

  // What the chat panel (chat.js) needs from this page.
  window.brooklet = {
    api: api, esc: esc, reload: reload, ready: firstLoad, redraw: () => { if (state.data) renderChart(); },
    connect: connect, useTool: useTool, needsAi: needsAi, needsBudgets: needsBudgets, nextQuestion: nextQuestion, suggestBudgets: suggestBudgets, roundUp: roundUp, saveAi: saveAi, showPage: showPage, cancelLink: cancelLink, useSample: useSample, sync: sync, ago: ago, categoryOptions: categoryOptions, desktop: desktop,
    open: openOutside, saveFile: saveFile, ask: ask, comma: comma, busy: () => state.busy, pickAccount: pickAccount, day: fullDay, typing: typing, localDay: stamp => iso(new Date(stamp)),
    money: money, tidy: tidy, notice: notice, goto: goto, data: () => state.data, page: () => state.page,
    refresh: () => { if (state.data) renderAll(); },
    showBudgets: () => { state.budgets = true; try { localStorage.setItem('brooklet-budget-view', 'on'); } catch (e) {} goto('flow'); renderAll(); },
    mode: () => (state.data ? state.data.mode : null),
    view: () => ({ from: state.from, to: state.to, filter: state.sel && model && model.byKey[state.sel] ? model.byKey[state.sel].label || null : null })
  };

  // ---------- start ----------

  (async () => {
    try {
      await reload();
      const want = fromHash();
      if (want[0] !== 'flow') goto(want[0], want[1]);
      syncIfStale();
    } catch (e) { notice(esc(e.message), true); }
  })();

  // Banks are asked for anything new when the app opens and, for as long as it stays open and in view,
  // about once an hour after that.
  let lastAsked = 0;
  function syncIfStale() {
    if (!state.data || state.busy || document.visibilityState === 'hidden') return;
    const banks = state.data.items.filter(i => i.source === 'plaid' || i.source === 'cli');
    if (!banks.length || Date.now() - lastAsked < 3600000) return;
    const times = banks.map(i => i.lastSync).filter(Boolean).sort();
    if (times.length === banks.length && Date.now() - new Date(times[0]).getTime() <= 3600000) return;
    lastAsked = Date.now();
    sync(true);
  }
  setInterval(syncIfStale, 10 * 60 * 1000);
  document.addEventListener('visibilitychange', syncIfStale);
})();
