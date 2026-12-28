// The Widgets page: every widget of the sessions the hub knows of, for the window's Widgets drawer. The window says in the address's
// fragment what to show, and never sets it for the page to act on:
//   #session=<id>   the widgets of one session, by its row's id or its handle, as large as fit side by side
//   #all            every session's, in the parts failed, running, done and quiet
//   #closed         nothing: no frame lives and nothing is asked
//   &keys           the keys are here, so the mark shows
// The hub answers a POST to the page's own address: widgets (every session's, without the data of a page), widget {row, name} (one
// whole: { widget, data, url } or { refused }), goto {row} and reply {handle, text, request_id}.
//
// A widget of the form `page` is a page of its session's own making, shown in a frame that is a closed room: the hub serves it with an
// origin of its own and a policy that lets it load its project's files and nothing else. It is given { widget: data } and { large }, and is
// heard on three things only: { open: true }, { close: true } and { answer: text }, the last shown here in words and sent to the session by
// a press on a button of this page.
(() => {
'use strict';
const { el, svg, clamp } = Forms, $ = (id) => document.getElementById(id), room = $('room'), field = $('field'), none = $('none'), said = $('said');
const EVERY = 2000, RUNS = 15 * 60, FRAMES = 12, LOADS = 5000, ASKS = 3, AGAIN = 10000, ANSWER = 400, PAD = 14, GAP = 12;
const PARTS = [['failed', 'failed'], ['running', 'running'], ['done', 'done'], ['quiet', 'not written for 15 minutes']];
const view = { kind: 'closed', id: '', keys: false }, tiles = new Map(), headings = new Map();
let sessions = null, lost = '', mark = '', markAt = 0, large = '', order = [], timer = 0, asking = 0;

// ---- The hub ----
async function post(body, ms) {
  const r = await fetch(location.pathname, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body), signal: AbortSignal.timeout(ms) });
  const a = await r.json().catch(() => ({})); return { status: r.status, ok: r.ok && a.ok === true, a };
}
async function poll() {
  clearTimeout(timer); timer = 0; if (view.kind === 'closed') return;
  try { const r = await post({ verb: 'widgets' }, 8000); if (r.ok) { sessions = r.a.sessions; lost = ''; } else if (r.status !== 503) lost = r.a.error || 'Ship of Tools does not answer this page.'; }
  catch (_) { lost = 'Ship of Tools does not answer.'; }
  if (view.kind === 'closed') return;
  draw(); clearTimeout(timer); timer = setTimeout(poll, EVERY);
}

// ---- What is shown ----
const now = () => Date.now() / 1000;
const ago = (s) => s < 60 ? 'now' : s < 3600 ? `${Math.floor(s / 60)} min ago` : `${Math.floor(s / 3600)} h ago`;
const partOf = (w) => w.state === 'failed' ? 'failed' : w.state === 'done' ? 'done' : now() - w.at < RUNS ? 'running' : 'quiet';
const hub = () => sessions?.find((s) => s.row)?.host;
function wanted() {
  const all = view.kind === 'all', mine = (sessions || []).filter((s) => all || (s.row || s.handle) === view.id || s.handle === view.id);
  const list = mine.flatMap((s) => s.widgets.map((w) => ({ key: `${s.host}\n${s.row || s.handle}\n${w.name}`, session: s, widget: w, part: partOf(w) })));
  return all ? PARTS.flatMap(([part]) => list.filter((t) => t.part === part)) : list;
}

class Tile {
  constructor(key) {
    this.key = key; this.el = el('section'); this.view = el('div', 'view'); this.foot = el('div', 'foot');
    this.name = el('b'); this.who = el('span', 'who'); this.state = el('span', 'state'); this.age = el('span'); this.big = el('button');
    this.big.type = 'button'; this.big.tabIndex = -1; this.foot.append(this.name, this.who, this.state, this.age, this.big); this.el.append(this.view, this.foot);
    this.shown = null; this.frame = null; this.asked = null; this.data = null; this.size = '';
    this.el.addEventListener('pointerdown', () => setMark(key)); this.el.addEventListener('dblclick', (e) => { if (!e.target.closest('button, .ask')) setLarge(large === key ? '' : key); });
    this.big.addEventListener('click', () => setLarge(large === key ? '' : key));
    field.append(this.el);
  }
  put({ session, widget, part }) {
    this.changed ||= JSON.stringify(widget) !== JSON.stringify(this.widget); Object.assign(this, { session, widget, part });
    const other = session.host !== hub() && !session.row, label = widget.label || widget.name;
    this.name.textContent = label; this.who.textContent = other ? `${session.name} on ${session.host}` : session.name;
    this.state.textContent = part === 'done' ? '✓ done' : part === 'failed' ? 'failed' : ''; this.age.textContent = ago(now() - widget.at);
    this.el.setAttribute('aria-label', `${label}, ${this.who.textContent}`);
  }
  at(box) {
    const isLarge = large === this.key, c = `tile ${this.part}${mark === this.key ? ' mark' : ''}${isLarge ? ' large' : ''}`; if (this.el.className !== c) this.el.className = c;
    if (isLarge !== this.wasLarge) { this.wasLarge = isLarge; this.big.replaceChildren(arrows(isLarge)); this.big.title = isLarge ? 'Back' : 'Large'; this.tell({ large: isLarge }); }
    this.box = box; const b = isLarge ? { x: 10, y: 10, w: innerWidth - 20, h: innerHeight - 20 } : box;
    for (const [k, v] of [['left', b.x], ['top', b.y], ['width', b.w], ['height', b.h]]) { const px = `${Math.round(v)}px`; if (this.el.style[k] !== px) this.el.style[k] = px; }
  }
  words(text) { this.unframe(); if (this.shown?.className !== 'words') this.view.replaceChildren(this.shown = el('div', 'words')); this.shown.textContent = text; }
  // The four small forms are drawn from the list; a picture and a page are first asked for whole, for their address and data.
  fill(inView) {
    const { widget: w, view: v } = this, size = `${v.clientWidth} ${v.clientHeight}`, drawn = Forms[w.form];
    if (w.form === 'page' || w.form === 'image') return this.whole(inView);
    if (!drawn) return this.words('a form this page does not know');
    if (!this.changed && size === this.size) return;
    if (this.form !== w.form) { this.unframe(); this.view.replaceChildren(this.shown = el('div')); this.form = w.form; }
    this.changed = false; this.size = size; drawn(this.shown, w, { width: v.clientWidth, height: v.clientHeight });
  }
  whole(inView) {
    const { widget: w, session: s } = this, what = w.form === 'page' ? 'web page' : 'picture';
    if (!s.row) return this.words(`a ${what} on ${s.host}: only those of ${hub() || 'the hub'}'s own sessions can be shown here`);
    if (this.form !== w.form) { this.unframe(); this.view.replaceChildren(); this.shown = null; this.form = w.form; this.asked = null; }
    if (!inView) { if (this.frame) { this.unframe(); this.view.replaceChildren(); this.shown = null; this.asked = null; } return; }
    if (this.asked === w.at && !(this.again && Date.now() > this.again) || this.out || asking >= ASKS) return;
    this.out = true; this.again = 0; asking++; const at = w.at;
    post({ verb: 'widget', row: s.row, name: w.name }, 8000).then((r) => { if (r.status === 503) { this.again = Date.now() + 1000; return; } this.asked = at; if (!tiles.has(this.key)) return;
      if (r.ok && r.a.url) this.come(r.a); else { this.again = Date.now() + AGAIN; this.words(`${w.page || w.file}: ${r.a.refused || r.a.error || 'it cannot be shown'}`); } })
      .catch(() => { this.asked = at; this.again = Date.now() + AGAIN; if (!this.frame) this.words('the session\'s folder does not answer'); })
      .finally(() => { this.out = false; asking--; frames(); });
  }
  come({ widget, data, url }) {
    if (widget.form !== this.form) return;
    if (this.form === 'image') {
      const at = this.shown?.className === 'image' ? this.shown : el('div', 'image');
      Forms.image(at, `${url}?at=${widget.at}`, () => { this.again = Date.now() + AGAIN; this.words(`${widget.file} is no picture that can be drawn`); });
      if (this.shown !== at) this.view.replaceChildren(this.shown = at); return;
    }
    this.data = data; if (this.frame?.url === url) return this.tell({ widget: data });
    this.unframe(); const f = el('iframe'); f.setAttribute('sandbox', 'allow-scripts'); f.title = this.el.getAttribute('aria-label');
    const frame = this.frame = { el: f, url, come: false, late: setTimeout(() => { this.again = Date.now() + 3 * AGAIN; this.words(`${widget.page} did not load in ${LOADS / 1000} s`); }, LOADS) };
    f.onload = () => { if (this.frame !== frame || frame.come) return; frame.come = true; clearTimeout(frame.late); f.className = 'come'; this.tell({ large: large === this.key }); this.tell({ widget: this.data }); };
    f.src = url; this.view.replaceChildren(this.shown = f);
  }
  tell(what) { if (this.frame?.come) this.frame.el.contentWindow.postMessage(what, '*'); }
  unframe() { if (this.frame) { clearTimeout(this.frame.late); this.frame.el.remove(); this.frame = null; this.shown = null; this.ask?.remove(); this.ask = null; } }
  // What the widget's page would say to its session: the words whole, whose they are, and a button that is not the page's. Words that change
  // under a person's hand are not sent: the button takes a press only once they have stood for a moment.
  answer(text) {
    const words = [...text.replace(/\s+/g, ' ').trim()].slice(0, ANSWER).join(''); if (!words || this.ask?.words === words) return;
    this.ask?.remove(); const { session: s } = this, send = el('button', 'send', `Send to ${s.name}`), no = el('button', '', 'No'), span = el('span'); send.type = no.type = 'button';
    span.append(el('em', '', s.handle ? 'This widget would tell the session: ' : 'This session has no agent to tell: '), words); this.ask = el('div', 'ask'); this.ask.words = words; this.ask.append(span, no);
    if (s.handle) { this.ask.append(send); send.disabled = true; setTimeout(() => { send.disabled = false; }, 700); }
    const bar = this.ask, done = () => { bar.remove(); if (this.ask === bar) this.ask = null; }; no.onclick = done;
    send.onclick = async (e) => { if (!e.isTrusted) return; send.disabled = no.disabled = true;
      const r = await post({ verb: 'reply', handle: s.handle, text: words, request_id: crypto.randomUUID?.() || `w-${Date.now()}-${Math.floor(Math.random() * 1e9)}` }, 16000).catch(() => null), got = r?.a.receipt?.outcome;
      done(); say(got === 'sent' ? `Sent to ${s.name}` : got === 'held' ? `${s.name} gets it when its prompt is free` : r ? `Not sent: ${r.a.receipt?.detail || r.a.error || 'the session did not take it'}` : 'It is not known whether it was sent'); };
    this.el.insertBefore(bar, this.foot);
  }
  gone() { this.unframe(); this.el.remove(); }
}
const arrows = (back) => svg('svg', { viewBox: '0 0 14 14' }, svg('path', { d: back ? 'M6 1v5H1M8 13V8h5' : 'M8.5 1H13v4.5M5.5 13H1V8.5M13 1 8 6M1 13l5-5', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.6, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }));

// ---- Where the tiles stand ----
// A tile is never moved in the document, since a frame that is moved loads again: each is given its place in pixels.
const spanOf = (w) => w.form === 'page' || w.form === 'image' && view.kind !== 'all' ? 2 : 1;
function pack(list, cols) {   // each into the first place it fits, by rows; the rows it took
  const taken = new Set(), at = []; let rows = 0;
  for (const t of list) { const n = Math.min(cols, spanOf(t.widget)), cells = (r, c) => Array.from({ length: n * n }, (_, i) => `${r + Math.floor(i / n)} ${c + i % n}`);
    for (let r = 0, found = false; !found; r++) for (let c = 0; c + n <= cols; c++) if (cells(r, c).every((k) => !taken.has(k))) { cells(r, c).forEach((k) => taken.add(k)); at.push({ t, r, c, n }); rows = Math.max(rows, r + n); found = true; break; } }
  return { at, rows, full: taken.size / (cols * rows || 1) };
}
function layout(list) {
  const W = room.clientWidth - 2 * PAD, H = room.clientHeight - 2 * PAD, boxes = new Map(); let top = PAD;
  const place = (packed, w, h) => { for (const { t, r, c, n } of packed.at) boxes.set(t.key, { x: PAD + c * (w + GAP), y: top + r * (h + GAP), w: n * w + (n - 1) * GAP, h: n * h + (n - 1) * GAP }); top += packed.rows * (h + GAP); };
  if (view.kind === 'all') {
    const cols = clamp(Math.round(W / 390), 1, 10), w = (W + GAP) / cols - GAP, h = clamp(w * .6, 180, 270);
    for (const [part, words] of PARTS) { const mine = list.filter((t) => t.part === part), had = headings.get(part); if (!mine.length) { had?.remove(); headings.delete(part); continue; }
      const head = had || el('h2', `part ${part}`); if (!had) { headings.set(part, head); field.append(head); } head.textContent = `${mine.length} ${words}`; head.style.top = `${top}px`; top += 32; place(pack(mine, cols), w, h); top += 8; }
  } else {
    headings.forEach((h) => h.remove()); headings.clear();
    // the number of columns with which the tiles are largest and leave the least of the drawer empty
    // the large ones first, so that the small ones stand together beside them
    list = [...list].sort((a, b) => spanOf(b.widget) - spanOf(a.widget));
    let best = null; const small = !list.some((t) => spanOf(t.widget) > 1);
    for (let cols = small ? 1 : 2; cols <= 12; cols++) { const p = pack(list, cols), w = Math.min((W + GAP) / cols - GAP, small ? 520 : 760), h = Math.min((H + GAP) / p.rows - GAP, w), size = Math.min(w, h * 1.7) * (.55 + .45 * p.full); if (!best || size > best.size) best = { p, w, h, size }; }
    if (best && (best.h < 104 || best.w < 170)) { const cols = Math.max(1, Math.floor((W + GAP) / 290)); best = { p: pack(list, cols), w: (W + GAP) / cols - GAP, h: 160 }; }
    if (best) place(best.p, best.w, best.h);
  }
  field.style.height = `${Math.max(0, top - GAP + PAD)}px`; return boxes;
}

function draw() {
  const list = view.kind === 'closed' ? [] : wanted(), keys = new Set(list.map((t) => t.key));
  for (const [key, t] of tiles) if (!keys.has(key)) { t.gone(); tiles.delete(key); }
  for (const t of list) { if (!tiles.has(t.key)) tiles.set(t.key, new Tile(t.key)); tiles.get(t.key).put(t); }
  order = list.map((t) => t.key); if (!keys.has(large)) large = '';
  // the mark stays on its widget; where that is gone, on the one now in its place
  const i = order.indexOf(mark); if (i >= 0) markAt = i; else { markAt = clamp(markAt, 0, Math.max(0, order.length - 1)); mark = order[markAt] || ''; }
  const boxes = layout(list); for (const [key, t] of tiles) t.at(boxes.get(key));
  frames(); empty(list.length); document.documentElement.classList.toggle('keys', view.keys);
  const title = large ? 'Widgets (keys: large)' : 'Widgets'; if (document.title !== title) document.title = title;
}
// At most FRAMES pages live, of those in view, the nearest to its middle first.
function frames() {
  const top = room.scrollTop, bottom = top + room.clientHeight, far = (t) => Math.abs(t.box.y + t.box.h / 2 - (top + bottom) / 2);
  const seen = [...tiles.values()].filter((t) => t.key === large || t.box && t.box.y < bottom + 60 && t.box.y + t.box.h > top - 60);
  const pages = new Set(seen.filter((t) => t.widget.form === 'page').sort((a, b) => (b.key === large) - (a.key === large) || far(a) - far(b)).slice(0, FRAMES));
  for (const t of tiles.values()) t.fill(t.widget.form === 'page' ? pages.has(t) : seen.includes(t));
}
function empty(n) {
  const words = n || view.kind === 'closed' ? '' : lost || (!sessions ? '' : view.kind === 'all' ? 'No session has a widget. A job sets one in its project\'s folder with a line such as' : 'This session has no widget. A job sets one in its project\'s folder with a line such as');
  none.hidden = !words; if (none.dataset.words === words) return; none.dataset.words = words; none.replaceChildren(words); if (words && !lost) none.append(el('code', '', 'sot-fe widget progress 3 10 --label epoch'));
}
let quiet = 0; function say(words) { said.textContent = words; said.hidden = false; clearTimeout(quiet); quiet = setTimeout(() => { said.hidden = true; }, 5000); }

// ---- The person ----
function setMark(key) { if (mark === key) return; mark = key; markAt = order.indexOf(key); draw(); }
function setLarge(key) { if (large === key) return; if (key) mark = key; large = key; draw(); if (!key) { document.activeElement?.blur(); window.focus(); } }
// The nearest tile that way: along the way first, and off it as far as it is beside the marked one.
function step(dx, dy) {
  const from = tiles.get(mark)?.box; if (!from) return; const mid = (b) => [b.x + b.w / 2, b.y + b.h / 2], [x, y] = mid(from); let best = null;
  for (const [key, t] of tiles) { if (key === mark) continue; const b = t.box, [bx, by] = mid(b), along = dx ? dx * (bx - x) : dy * (by - y); if (along <= 4 || (dx ? dx * (dx > 0 ? b.x - from.x - from.w : from.x - b.x - b.w) : dy * (dy > 0 ? b.y - from.y - from.h : from.y - b.y - b.h)) * (dx || dy) < -4) continue;
    const off = dx ? Math.max(0, b.y - from.y - from.h, from.y - b.y - b.h) : Math.max(0, b.x - from.x - from.w, from.x - b.x - b.w), far = along + 4 * off + .2 * Math.abs(dx ? by - y : bx - x); if (!best || far < best.far) best = { key, far }; }
  if (!best) return; setMark(best.key); const b = tiles.get(best.key).box, h = room.clientHeight, top = room.scrollTop;
  room.scrollTo({ top: b.y - 44 < top ? Math.max(0, b.y - 44) : b.y + b.h + PAD > top + h ? Math.min(b.y - 8, b.y + b.h + PAD - h) : top, behavior: 'smooth' });
}
async function go() {
  const s = tiles.get(mark)?.session; if (!s) return; if (!s.row) return say(`${s.name} runs on ${s.host}: go to it in the strip of sessions`);
  const r = await post({ verb: 'goto', row: s.row }, 8000).catch(() => null); if (!r?.ok) say(r?.a.error || 'Ship of Tools does not answer');
}
const DO = { 'widgets.next': () => step(1, 0), 'widgets.prev': () => step(-1, 0), 'widgets.down': () => step(0, 1), 'widgets.up': () => step(0, -1), 'widgets.open': go, 'widgets.large': () => setLarge(large ? '' : mark),
  'view.page_down': () => room.scrollBy({ top: room.clientHeight / 2, behavior: 'smooth' }), 'view.page_up': () => room.scrollBy({ top: -room.clientHeight / 2, behavior: 'smooth' }) };
const KEYS = { 'widgets.next': ['ArrowRight'], 'widgets.prev': ['ArrowLeft'], 'widgets.down': ['ArrowDown'], 'widgets.up': ['ArrowUp'], 'widgets.open': ['Enter'], 'widgets.large': ['Space'], 'view.page_down': ['PageDown'], 'view.page_up': ['PageUp'] };
try { const told = JSON.parse(new URLSearchParams(location.search).get('bindings') || '{}'); for (const name of Object.keys(KEYS)) if (Array.isArray(told[name])) KEYS[name] = told[name]; } catch (_) { /* the keys as they come */ }
const spelled = (e) => { const letter = e.key.toLowerCase() !== e.key.toUpperCase() && [...e.key].length === 1, named = [...e.key].length > 1 || e.key === ' '; return (e.ctrlKey ? 'Ctrl+' : '') + (e.altKey ? 'Alt+' : '') + (e.shiftKey && (letter || named) ? 'Shift+' : '') + (e.metaKey ? 'Super+' : '') + (e.key === ' ' ? 'Space' : letter ? e.key.toLowerCase() : e.key); };
addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && large) { e.preventDefault(); return setLarge(''); }
  if (e.target.closest?.('.ask') && ['Enter', 'Space'].includes(spelled(e))) return;
  const name = Object.keys(KEYS).find((n) => KEYS[n].includes(spelled(e))); if (!name || e.repeat && ['widgets.open', 'widgets.large'].includes(name)) return; e.preventDefault(); DO[name]();
});
addEventListener('message', (e) => { const t = e.source && [...tiles.values()].find((t) => t.frame?.el.contentWindow === e.source), m = e.data; if (!t || !m || typeof m !== 'object') return;
  if (m.open === true) setLarge(t.key); if (m.close === true && large === t.key) setLarge(''); if (typeof m.answer === 'string') t.answer(m.answer.slice(0, 4 * ANSWER)); });
// a press in a frame is not heard here, but the keys going to it are
addEventListener('blur', () => { const t = [...tiles.values()].find((t) => t.frame?.el === document.activeElement); if (t) setMark(t.key); });
room.addEventListener('scroll', () => frames(), { passive: true });
new ResizeObserver(() => { if (view.kind !== 'closed') draw(); }).observe(room);

function told() {
  const [what, ...flags] = location.hash.slice(1).split('&'), [kind, id = ''] = what.split('='), had = `${view.kind} ${view.id}`, keys = view.keys;
  view.kind = kind === 'session' || kind === 'all' ? kind : 'closed'; try { view.id = decodeURIComponent(id); } catch (_) { view.id = ''; } view.keys = flags.includes('keys');
  if (view.keys && !keys) { document.activeElement?.blur(); window.focus(); }
  if (had !== `${view.kind} ${view.id}`) { mark = ''; markAt = 0; large = ''; room.scrollTop = 0; draw(); poll(); } else draw();
}
addEventListener('hashchange', told); told();
window.WidgetsPage = { state: () => ({ view: { ...view }, tiles: order.map((k) => ({ key: k, form: tiles.get(k)?.widget.form, frame: !!tiles.get(k)?.frame?.come })), mark, large, lost }) };
})();
