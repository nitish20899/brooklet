'use strict';
// Brooklet's site: the live chart at the top, the picture viewer, light and dark, and the download links.
// Plain browser JavaScript with nothing to install. The page reads fine without it.

const REPO = 'nitish20899/brooklet';
const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;

/* ---------- light and dark ---------- */
(() => {
  const root = document.documentElement, button = document.getElementById('theme');
  if (!button) return;
  const isDark = () => root.dataset.theme ? root.dataset.theme === 'dark' : window.matchMedia('(prefers-color-scheme: dark)').matches;
  const label = () => button.setAttribute('aria-label', isDark() ? 'Switch to light mode' : 'Switch to dark mode');
  button.addEventListener('click', () => {
    root.dataset.theme = isDark() ? 'light' : 'dark';
    try { localStorage.setItem('brooklet-site-theme', root.dataset.theme); } catch (e) { /* private browsing: the choice lasts for this visit */ }
    label();
  });
  label();
})();

/* ---------- the stream: where a made-up month's income went ---------- */
(() => {
  const figure = document.getElementById('stream'), plot = document.getElementById('stream-plot');
  if (!figure || !plot || !window.ResizeObserver) return;

  // key (its colour is --c-key in site.css), name, short name for narrow screens
  const PARTS = [
    ['kept', 'Left over', 'Left over'], ['housing', 'Housing', 'Housing'], ['food', 'Food & Dining', 'Food'],
    ['bills', 'Bills & Utilities', 'Bills'], ['auto', 'Auto & Transport', 'Transport'], ['shopping', 'Shopping', 'Shopping'],
    ['other', 'Other', 'Other'], ['travel', 'Travel & Lifestyle', 'Travel'], ['health', 'Health & Wellness', 'Health'],
  ];
  const MONTHS = {
    dec: { name: 'December', values: [2800.26, 1850, 296.59, 189.72, 136.71, 127.2, 95, 57.92, 39] },
    nov: { name: 'November', values: [2793.19, 1850, 361.45, 204.18, 152.3, 189.64, 62, 118.24, 29] },
  };
  const NS = 'http://www.w3.org/2000/svg';
  const make = (name, attrs, parent) => { const n = document.createElementNS(NS, name); for (const k in attrs) n.setAttribute(k, attrs[k]); if (parent) parent.appendChild(n); return n; };
  const money = v => '$' + v.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  const share = (v, total) => (v / total * 100).toFixed(1) + '%';
  const sum = list => list.reduce((a, b) => a + b, 0);
  const r = v => Math.round(v * 100) / 100;

  const totalEl = document.getElementById('stream-total'), note = document.getElementById('stream-note'), table = document.getElementById('stream-table');
  // Nobody can point with a finger, so a touch screen is asked to tap.
  if (window.matchMedia('(hover: none)').matches) note.textContent = note.textContent.replace('Point at', 'Tap');
  const restNote = note.textContent;
  let month = 'dec', shown = MONTHS.dec.values.slice(), picked = -1, width = 0, svg = null, parts = [], frame = { }, morph = 0, first = true;

  // Where everything sits for a given width and set of amounts. All sizes are in CSS pixels: the drawing is never scaled.
  function geometry(values) {
    const { W, H, labelW, gap } = frame, bar = 8, total = sum(values);
    const scale = (H - gap * (values.length - 1)) / total;
    const xs = bar + 2, xb = W - labelW - bar, xt = xb - 2, xm = (xs + xt) / 2;
    const srcH = total * scale, srcTop = (H - srcH) / 2;
    let sy = srcTop, ty = 0;
    const rows = values.map(v => {
      const h = v * scale, row = { sy, ty, h, mid: ty + h / 2 };
      sy += h; ty += h + gap;
      return row;
    });
    return { total, xs, xb, xt, xm, bar, srcH, srcTop, rows };
  }

  function place(values) {
    const g = geometry(values);
    frame.source.setAttribute('y', r(g.srcTop)); frame.source.setAttribute('height', r(g.srcH));
    g.rows.forEach((row, i) => {
      const p = parts[i], top = r(row.ty), bottom = r(row.ty + row.h), s1 = r(row.sy), s2 = r(row.sy + row.h);
      p.ribbon.setAttribute('d', `M${g.xs} ${s1}C${g.xm} ${s1} ${g.xm} ${top} ${g.xt} ${top}L${g.xt} ${bottom}C${g.xm} ${bottom} ${g.xm} ${s2} ${g.xs} ${s2}Z`);
      p.lanes.forEach((lane, j) => {
        const f = (j + 0.5) / p.lanes.length, a = r(row.sy + row.h * f), b = r(row.ty + row.h * f);
        lane.setAttribute('d', `M${g.xs} ${a}C${g.xm} ${a} ${g.xm} ${b} ${g.xt} ${b}`);
      });
      const a = r(row.sy + row.h / 2), b = r(row.mid);
      p.hit.setAttribute('d', `M${g.xs} ${a}C${g.xm} ${a} ${g.xm} ${b} ${g.xt} ${b}`);
      p.hit.setAttribute('stroke-width', Math.max(16, r(row.h)));
      const h = Math.max(row.h, 1.5);
      p.bar.setAttribute('y', r(row.mid - h / 2)); p.bar.setAttribute('height', r(h)); p.bar.setAttribute('rx', Math.min(4, r(h / 2)));
      p.text.setAttribute('y', r(row.mid));
      p.amount.textContent = money(values[i]);
      p.group.setAttribute('aria-label', `${PARTS[i][1]}: ${money(values[i])}, ${share(values[i], g.total)} of what came in`);
    });
    totalEl.textContent = money(g.total);
  }

  function build() {
    const W = Math.floor(plot.clientWidth);
    if (!W || W === width) return;
    width = W;
    const narrow = W < 520;
    if (svg) svg.remove();
    frame = { W, H: narrow ? 380 : Math.round(Math.min(480, Math.max(400, W * 0.66))), gap: narrow ? 13 : 15, labelW: 0 };
    svg = make('svg', { viewBox: `0 0 ${W} ${frame.H}`, width: W, height: frame.H, role: 'group', 'aria-label': 'Chart: where the month\'s income went. The same figures are in the table that follows.' });
    plot.insertBefore(svg, plot.firstChild);
    figure.classList.add('is-live');

    const defs = make('defs', {}, svg);
    const clip = make('clipPath', { id: 'stream-pour' }, defs);
    const pour = make('rect', { x: 0, y: -20, width: W, height: frame.H + 40 }, clip);
    const water = make('g', { 'clip-path': 'url(#stream-pour)' }, svg);
    frame.source = make('rect', { class: 'source', x: 0, width: 8, rx: 4 }, svg);

    // Labels first, so the room they need can be measured before anything is placed.
    const biggest = MONTHS.dec.values.map((v, i) => Math.max(v, MONTHS.nov.values[i]));
    let lanesFor;
    parts = PARTS.map(([key, name, short], i) => {
      const colour = `var(--c-${key})`;
      const group = make('g', { class: 'flow' + (i === 0 ? ' first' : ''), tabindex: 0, role: 'img', style: `--i:${i}` }, svg);
      const text = make('text', { dy: '.35em' }, group);
      make('tspan', { class: 'name' }, text).textContent = narrow ? short : name;
      const amount = make('tspan', { class: 'amt', dx: 8 }, text);
      amount.textContent = money(biggest[i]);
      return { key, colour, group, text, amount };
    });
    frame.labelW = Math.ceil(Math.max(...parts.map(p => p.text.getComputedTextLength()))) + 8 + 12 + 2;
    const g = geometry(MONTHS.dec.values);
    lanesFor = h => Math.max(1, Math.min(9, Math.round(h / 16)));

    parts.forEach((p, i) => {
      const grad = make('linearGradient', { id: 'stream-' + p.key, gradientUnits: 'userSpaceOnUse', x1: g.xs, x2: g.xt, y1: 0, y2: 0 }, defs);
      make('stop', { offset: 0, style: 'stop-color:var(--c-kept)' }, grad);
      make('stop', { offset: 0.72, style: `stop-color:${p.colour}` }, grad);
      const band = make('g', { class: 'flow' }, water);
      p.ribbon = make('path', { class: 'ribbon', fill: `url(#stream-${p.key})` }, band);
      p.lanes = [];
      for (let j = 0, n = lanesFor(g.rows[i].h); j < n; j++) {
        // Each lane drifts at its own pace and starts somewhere else along the way, so the water never marches in step.
        const pace = (2.2 + ((i * 7 + j * 3) % 9) * 0.16).toFixed(2), start = (-((i * 5 + j * 11) % 23) / 10).toFixed(1);
        p.lanes.push(make('path', { class: 'lane', style: `stroke:${p.colour};animation-duration:${pace}s;animation-delay:${start}s` }, band));
      }
      p.band = band;
      p.hit = make('path', { fill: 'none', stroke: 'transparent', 'pointer-events': 'stroke' }, p.group);
      p.bar = make('rect', { class: 'bar', x: g.xb, width: g.bar, style: `fill:${p.colour}` }, p.group);
      p.group.appendChild(p.text);
      p.text.setAttribute('x', g.xb + g.bar + 12);
      // A finger has no "leave": a tap keeps its stream picked until another tap, or a tap elsewhere, moves the focus.
      const on = () => pick(i), off = e => { if (!e || e.pointerType !== 'touch') pick(-1); };
      p.group.addEventListener('pointerenter', on);
      band.addEventListener('pointerenter', on);
      band.addEventListener('pointerleave', off);
      p.group.addEventListener('pointerleave', off);
      p.group.addEventListener('focus', on);
      p.group.addEventListener('blur', () => pick(-1));
    });
    place(shown);
    paintPick();

    // The first time, the water pours in from the left. After that (a resize) it is simply there.
    if (first && !reduceMotion) {
      first = false;
      figure.classList.add('is-new');
      const began = performance.now(), length = 1100;
      const whole = () => pour.setAttribute('width', W);
      pour.setAttribute('width', 0);
      const step = now => {
        const t = Math.max(0, Math.min(1, (now - began) / length));
        pour.setAttribute('width', r(W * (1 - Math.pow(1 - t, 3))));
        if (t < 1 && svg && svg.contains(pour)) requestAnimationFrame(step);
      };
      requestAnimationFrame(step);
      setTimeout(() => { whole(); figure.classList.remove('is-new'); }, 1900);
    }
    first = false;
  }

  function paintPick() {
    if (!svg) return;
    svg.classList.toggle('has-pick', picked >= 0);
    parts.forEach((p, i) => { p.group.classList.toggle('is-pick', i === picked); p.band.classList.toggle('is-pick', i === picked); });
    if (picked < 0) { note.textContent = restNote; return; }
    const v = MONTHS[month].values[picked], total = sum(MONTHS[month].values), name = PARTS[picked][1];
    note.innerHTML = picked === 0
      ? `<b>${money(v)}</b> was left over, ${share(v, total)} of what came in.`
      : `<b>${name}</b> took <b>${money(v)}</b>, ${share(v, total)} of what came in.`;
  }
  function pick(i) { if (i === picked) return; picked = i; paintPick(); }

  function show(next) {
    if (next === month || !MONTHS[next]) return;
    month = next;
    figure.querySelectorAll('[data-month]').forEach(b => b.setAttribute('aria-pressed', String(b.dataset.month === month)));
    const from = shown.slice(), to = MONTHS[month].values, began = performance.now(), length = reduceMotion ? 0 : 520, run = ++morph;
    const step = now => {
      if (run !== morph) return;
      const t = length ? Math.max(0, Math.min(1, (now - began) / length)) : 1, e = t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2;
      shown = from.map((v, i) => v + (to[i] - v) * e);
      if (svg) place(shown);
      if (t < 1) requestAnimationFrame(step); else { shown = to.slice(); if (svg) place(shown); paintPick(); }
    };
    requestAnimationFrame(step);
    // A tab in the background gets no animation frames. The chart must still end up on the right month.
    setTimeout(() => { if (run === morph) step(Infinity); }, length + 300);
    // The table is the chart for anyone who cannot see it, so it follows the month too.
    const total = sum(to);
    table.caption.textContent = `Where a made-up ${MONTHS[month].name}'s income of ${money(total)} went`;
    [...table.tBodies[0].rows].forEach((row, i) => { row.cells[1].textContent = money(to[i]); row.cells[2].textContent = share(to[i], total); });
  }

  figure.querySelectorAll('[data-month]').forEach(b => b.addEventListener('click', () => show(b.dataset.month)));
  let queued = 0;
  new ResizeObserver(() => { cancelAnimationFrame(queued); queued = requestAnimationFrame(build); }).observe(plot);
  build();
})();

/* ---------- a look around: one window, seven pictures ---------- */
(() => {
  const tour = document.getElementById('tour-viewer');
  if (!tour) return;
  const list = tour.querySelector('.tour-list'), stage = tour.querySelector('.tour-stage');
  const tabs = [...tour.querySelectorAll('.tour-tab')], img = document.getElementById('tour-img'), note = document.getElementById('tour-note');
  const file = tab => `images/${tab.dataset.shot}.webp`;
  let current = -1, swap = 0;

  list.setAttribute('role', 'tablist');
  list.setAttribute('aria-label', 'Parts of the app');
  stage.id = 'tour-panel';
  stage.setAttribute('role', 'tabpanel');
  tabs.forEach((tab, i) => {
    tab.parentElement.setAttribute('role', 'presentation');
    tab.setAttribute('role', 'tab');
    tab.id = 'tour-tab-' + i;
    tab.setAttribute('aria-controls', 'tour-panel');
    tab.addEventListener('click', () => select(i, false));
    tab.addEventListener('pointerenter', () => { new Image().src = file(tab); }, { once: true });
    tab.addEventListener('keydown', e => {
      const move = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key];
      const to = e.key === 'Home' ? 0 : e.key === 'End' ? tabs.length - 1 : move ? (i + move + tabs.length) % tabs.length : -1;
      if (to < 0) return;
      e.preventDefault();
      select(to, true);
    });
  });

  function select(i, focus) {
    if (i === current) return;
    const tab = tabs[i], opening = current < 0;
    current = i;
    tabs.forEach((t, j) => { t.setAttribute('aria-selected', String(j === i)); t.tabIndex = j === i ? 0 : -1; });
    stage.setAttribute('aria-labelledby', tab.id);
    note.textContent = tab.querySelector('span').textContent;
    note.hidden = false;
    if (focus) tab.focus();
    if (opening) return;
    if (list.scrollWidth > list.clientWidth) tab.scrollIntoView({ block: 'nearest', inline: 'center', behavior: reduceMotion ? 'auto' : 'smooth' });
    // Fade the old picture out, and bring the new one in only once it has arrived.
    const run = ++swap, next = new Image();
    img.classList.add('is-swapping');
    const land = () => { if (run !== swap) return; img.src = next.src; img.alt = tab.dataset.alt; img.classList.remove('is-swapping'); };
    next.onload = () => setTimeout(land, 120);
    next.onerror = land;
    next.src = file(tab);
  }

  tour.classList.add('is-live');
  select(0, false);
})();

/* ---------- downloads: the right file for this computer, from the newest release ---------- */
(() => {
  const hero = document.getElementById('hero-download'), heroText = document.getElementById('hero-download-text'), fine = document.getElementById('hero-fine');
  const line = document.getElementById('release-line'), links = [...document.querySelectorAll('a[data-asset]')];
  const ua = navigator.userAgent;
  const windows = /Windows/i.test(ua);
  const mac = /Macintosh|Mac OS X/i.test(ua) && !/iPhone|iPad|iPod/i.test(ua) && (navigator.maxTouchPoints || 0) < 2;
  let wanted = windows ? '_x64-setup.exe' : mac ? '_aarch64.dmg' : '', assets = null;
  const megabytes = bytes => (bytes / 1048576).toFixed(1) + ' MB';
  const find = ending => assets && assets.find(a => a.name.endsWith(ending));

  function paint() {
    if (hero && wanted) {
      const asset = find(wanted);
      heroText.textContent = windows ? 'Download for Windows' : 'Download for Mac';
      if (asset) hero.href = asset.browser_download_url;
      const kind = windows ? 'Windows 10 and 11' : wanted === '_x64.dmg' ? 'Intel Mac, macOS 13 or newer' : 'Apple silicon, macOS 13 or newer';
      const other = windows ? 'On a Mac?' : wanted === '_x64.dmg' ? 'Apple silicon Mac or Windows?' : 'Intel Mac or Windows?';
      fine.textContent = `Free and open source. ${kind}${asset ? ', ' + megabytes(asset.size) : ''}.`;
      const more = document.createElement('a');
      more.href = '#download';
      more.textContent = other;
      fine.appendChild(more);
    }
    if (!assets) return;
    links.forEach(link => {
      const asset = find(link.dataset.asset);
      if (!asset) return;
      link.href = asset.browser_download_url;
      const about = link.parentElement.querySelector('div span');
      if (about && !about.dataset.sized) { about.dataset.sized = '1'; about.textContent += ' ' + megabytes(asset.size) + '.'; }
    });
  }

  // Chrome and Edge can say whether a Mac has an Intel chip. Safari cannot, and most Macs sold since 2020 are Apple silicon.
  if (mac && navigator.userAgentData && navigator.userAgentData.getHighEntropyValues) {
    navigator.userAgentData.getHighEntropyValues(['architecture']).then(v => { if (v.architecture === 'x86') { wanted = '_x64.dmg'; paint(); } }).catch(() => {});
  }
  paint();

  // Until this answers (or if it never does), every button leads to the releases page, which always works.
  fetch(`https://api.github.com/repos/${REPO}/releases/latest`, { headers: { Accept: 'application/vnd.github+json' } })
    .then(res => res.ok ? res.json() : Promise.reject(new Error('no release')))
    .then(release => {
      if (!release || !Array.isArray(release.assets)) return;
      assets = release.assets;
      const version = String(release.tag_name || '').replace(/^v/, '');
      // Versions before 1.0 are betas, and say so.
      if (line && version) line.textContent = `Version ${version}${/^0\./.test(version) ? ', a beta' : ''}. Pick the file for your computer. Installing takes about a minute.`;
      paint();
    })
    .catch(() => {});
})();
