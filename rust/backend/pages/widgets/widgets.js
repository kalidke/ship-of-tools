// The Widgets page: every widget of the sessions the hub knows of, for the window's Widgets drawer. The window says in the address's
// fragment what to show, and never sets it for the page to act on:
//   #session=<id>   the widgets of one session, by its computer and its row's id there (host/row), as large as fit side by side
//   #all            every session's, in parts: what needs a person first, and last what goes on no more; &order=<ids> is the order of the sessions in each
//   #closed         nothing: the drawer is closed, no frame lives and nothing is asked. The window ends a page that does not get there
//   &keys           the keys are here, so the mark shows
//   &back=<n>       another number: come back to the tiles, from a large one and from a page that has the keys. The window takes the key for
//                   it before any page and tells it so while the title says (keys: back), so a page neither keeps it nor needs to know it
// Covered by what the window draws over the drawer, it is told nothing and asks nothing, and its pages stay.
// The hub answers a POST to the page's own address: widgets (its own name and every session's widgets, without the data of a page), widget
// {row, name} (one of its own whole: { widget, data, url } or { refused }), goto {host, row, name} and reply {handle, text, request_id}.
//
// A widget of the form `page` is a page of its session's own making, shown in a frame that is a closed room: the hub serves it with an
// origin of its own and a policy that lets it load its project's files and nothing else. What its job does, how far it is and how old that is
// stand above it, drawn here, so no page can leave them out. It is given { widget: data }, { status }, the same facts, { large }, and
// { sent, answer }: whether what it answered went to the session. It is heard on two things only: { open: true } while it has the keys, and
// { answer: text }, shown here in words and sent to the session by a press on a button of this page. What a person does in it the hub's own
// script in it says, through a port of its own (ROOM_SCRIPT in rust/backend/src/pages/site/mod.rs).
(() => {
'use strict';
const { el, svg, clamp, left, number } = Forms, $ = (id) => document.getElementById(id), room = $('room'), field = $('field'), none = $('none'), said = $('said');
const EVERY = 2000, RUNS = 15 * 60, FRAMES = 12, LOADS = 5000, ASKS = 3, AGAIN = 10000, ANSWER = 400, REST = 700, HUSH = 1000, PAD = 14, GAP = 12, LINE = 34, LOWEST = 230 + LINE, EARLIER = 3600;
const PARTS = { failed: 'failed', stopped: 'stopped updating', asks: 'ask you', running: 'running', done: 'done', earlier: '' };
const STATES = { working: 'working', waiting: 'waiting', blocked: 'asks you', done: 'at rest', idle: 'at rest' };   // the session strip's, in its colors
const HINT = 'Escape: back to the tiles', HINT_PAGE = `${HINT}. A click here: the keys back from the page`;
const view = { kind: '', id: '', keys: false, order: [], back: '' }, tiles = new Map(), headings = new Map();
let sessions = null, hub = '', lost = '', mark = '', markAt = 0, large = '', order = [], timer = 0, asking = 0, entered = 0, holder = null, atWall = true, gone = false, here = false, hushed = 0, off = 0;

// ---- The hub ----
async function post(body, ms) {
  const r = await fetch(location.pathname, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body), signal: AbortSignal.timeout(ms) });
  const a = await r.json().catch(() => ({})); return { status: r.status, ok: r.ok && a.ok === true, a };
}
async function poll() {
  clearTimeout(timer); timer = 0; if (document.hidden || view.kind === 'closed') return;
  try { const r = await post({ verb: 'widgets' }, 8000); if (r.ok) { sessions = r.a.sessions; hub = r.a.host; lost = ''; off = r.a.now > 0 ? r.a.now - Date.now() / 1000 : 0; } else if (r.status !== 503) lost = r.a.error || 'Ship of Tools does not answer this page.'; }
  catch (_) { lost = 'Ship of Tools does not answer.'; }
  draw(); clearTimeout(timer); timer = setTimeout(poll, EVERY);
}
document.addEventListener('visibilitychange', () => { if (!document.hidden) poll(); });

// ---- What is shown ----
// By the hub's clock, which its answer carries: that of the window's computer may be off. An older hub gives none.
const now = () => Date.now() / 1000 + off;
const ago = (s) => s < 60 ? 'now' : s < 3600 ? `${Math.floor(s / 60)} min ago` : `${Math.floor(s / 3600)} h ago`;
// The time of day, with its day where that is not today, and past a week the date alone.
const clock = (s) => { const at = new Date(s * 1000), time = at.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }), days = Math.round((new Date(now() * 1000).setHours(0, 0, 0, 0) - new Date(at).setHours(0, 0, 0, 0)) / 864e5);
  return days < 1 ? time : days === 1 ? `yesterday ${time}` : days < 7 ? `${at.toLocaleDateString([], { weekday: 'short' })} ${time}` : at.toLocaleDateString([], { month: 'short', day: 'numeric' }); };
// When its job was last read; whether that has stopped, so that what it says is old; and the part it stands in (`Part::of` and `Widget` in the
// window and on the wire say the same).
const readAt = (w) => w.read ?? w.at, stopped = (w) => !w.state && now() - readAt(w) > (w.every ? Math.max(60, 3 * w.every) : RUNS);
const partOf = (w, s) => w.state === 'failed' ? 'failed' : now() - w.at > Math.max(EARLIER, w.state ? 0 : 10 * (w.every || 0)) ? 'earlier' : stopped(w) ? 'stopped' : s.state === 'blocked' ? 'asks' : w.state || 'running';
const idOf = (s) => `${s.host}/${s.row}`;
function wanted() {
  const all = view.kind === 'all', mine = (sessions || []).filter((s) => all || idOf(s) === view.id);
  const place = (s) => { const i = view.order.indexOf(idOf(s)); return i < 0 ? view.order.length : i; }; if (all) mine.sort((a, b) => place(a) - place(b));
  const list = mine.flatMap((s) => s.widgets.map(({ ends, ...w }) => ({ key: `${idOf(s)}\n${w.name}`, session: s, widget: ends > now() ? { ...w, left: left(ends - now()) } : w, part: partOf(w, s) })));
  return (all ? Object.keys(PARTS) : [null, 'earlier']).flatMap((part) => list.filter((t) => part ? t.part === part : t.part !== 'earlier'));
}

// A text as it can be read, on one line: without the characters that are drawn as nothing, or turn others round. They are those the hub
// refuses in an answer (`unsafe_char` in rust/protocol/src/page_reply.rs), so what is shown is what is sent.
const UNREAD = /[\p{Cc}\p{Cs}\p{Default_Ignorable_Code_Point}\u2028\u2029\u2800\ufff9-\ufffb\ufffe\uffff]/gu, readable = (text) => text.replace(/\s+/g, ' ').replace(UNREAD, '').replace(/ +/g, ' ').trim();

class Tile {
  constructor(key) {
    this.key = key; this.el = el('section'); this.line = el('div'); this.view = el('div', 'view'); this.foot = el('div', 'foot');
    this.name = el('b'); this.who = el('span', 'who'); this.state = el('span', 'state'); this.does = el('span'); this.age = el('span'); this.big = el('button'); this.hint = el('span', 'hint');
    this.big.type = 'button'; this.big.tabIndex = -1; this.foot.append(this.name, this.who, this.hint, this.state, this.does, this.age, this.big); this.el.append(this.line, this.view, this.foot);
    this.shown = null; this.frame = null; this.asked = null; this.data = null; this.size = ''; this.trouble = '';
    this.el.addEventListener('pointerdown', (e) => { setMark(key); if (!e.target.closest('.ask')) out(); }); this.el.addEventListener('dblclick', (e) => { if (!e.target.closest('button, .ask')) setLarge(large === key ? '' : key); });
    this.big.addEventListener('click', () => setLarge(large === key ? '' : key));
    field.append(this.el);
  }
  put({ session, widget, part }) {
    this.changed ||= JSON.stringify(widget) !== JSON.stringify(this.widget); Object.assign(this, { session, widget, part });
    const other = session.host !== hub, label = widget.label || widget.name;
    this.name.textContent = label; this.who.textContent = other ? `${session.name} on ${session.host}` : session.name;
    this.state.textContent = this.state.title = this.shown?.className === 'words' ? '' : this.trouble; this.state.className = 'late';
    const does = STATES[session.state] || ''; this.does.className = `does ${does && session.state}`; this.does.textContent = does;
    this.says(widget);
    this.el.setAttribute('aria-label', `${label}, ${this.who.textContent}`);
  }
  // The line above every widget: what runs, how far it is and what is left, or that it ended, or since when nothing was heard of it, with what
  // it last said behind that; and in the foot how old that is. The page inside is told the same.
  says(w) {
    const old = stopped(w), when = w.state ? `${w.state} ${clock(w.at)}` : old ? `no update since ${clock(readAt(w))}` : '', far = w.value == null ? '' : w.of == null ? number(w.value) : `${number(w.value)} of ${number(w.of)}`;
    const age = ago(now() - readAt(w)); this.age.textContent = this.part === 'earlier' ? when : `${w.read ? 'updated' : 'written'} ${age === 'now' ? 'just now' : age}`;
    const said = [old && 'old', when && 'when', !when && !w.now && !far && 'mute'].filter(Boolean).join(' '), of = w.of > 0 && far ? clamp(w.value / w.of, 0, 1) : null;
    const words = [[when ? 'when' : 'now', when || w.now || (far ? '' : 'does not say what runs')], ['then', when ? w.now : ''], ['far', far], ['left', when ? '' : w.left]], shown = JSON.stringify([said, words, of]);
    if (this.line.dataset.shown !== shown) { this.line.dataset.shown = shown; this.line.className = `line ${said}`; this.line.replaceChildren(...words.filter(([, text]) => text).map(([name, text]) => el('span', name, text))); if (of != null) { const bar = el('i'); bar.style.setProperty('--done', `${of * 100}%`); this.line.append(bar); } this.fit(); }
    const status = { now: w.now || '', value: w.value ?? null, of: w.of ?? null, left: when ? '' : w.left || '', read: readAt(w), every: w.every ?? null, state: w.state || '', old }, told = JSON.stringify(status); if (told !== this.told) { this.told = told; this.status = status; this.tell({ status }); }
  }
  // What runs has the room first: where the line is too short the time left goes, then what it last said, then the numbers.
  fit() {
    const { line } = this; for (const words of line.children) words.hidden = false;
    for (const name of ['left', 'then', 'far']) { if (line.scrollWidth <= line.clientWidth) return; const words = line.querySelector(`.${name}`); if (words) words.hidden = true; }
  }
  at(box) {
    const isLarge = large === this.key, c = `tile ${this.part}${mark === this.key ? ' mark' : ''}${isLarge ? ' large' : ''}`; if (this.el.className !== c) this.el.className = c;
    if (isLarge !== this.wasLarge) { this.wasLarge = isLarge; this.big.replaceChildren(arrows(isLarge)); this.big.title = isLarge ? 'Back' : 'Large'; this.hint.textContent = !isLarge ? '' : this.widget.form === 'page' ? HINT_PAGE : HINT; this.tell({ large: isLarge }); }
    this.box = box; const b = isLarge ? { x: 10, y: 10, w: innerWidth - 20, h: innerHeight - 20 } : box;
    let moved = false; for (const [k, v] of [['left', b.x], ['top', b.y], ['width', b.w], ['height', b.h]]) { const px = `${Math.round(v)}px`; if (this.el.style[k] !== px) { this.el.style[k] = px; moved = true; } }
    if (moved) { this.fit(); this.ask?.moved(); }
  }
  words(text) { this.unframe(); if (this.shown?.className !== 'words') this.view.replaceChildren(this.shown = el('div', 'words')); this.shown.textContent = text; }
  // The four small forms are drawn from the list; a picture and a page are first asked for whole, for their address and data.
  fill(inView) {
    const { widget: w, view: v } = this, size = `${v.clientWidth} ${v.clientHeight}`, drawn = Forms[w.form];
    if (w.form === 'page' || w.form === 'image') return this.whole(inView);
    if (!drawn) return this.words('a form this page does not know');
    if (!this.changed && size === this.size) return;
    if (this.form !== w.form) { this.unframe(); this.view.replaceChildren(this.shown = el('div')); this.form = w.form; this.trouble = ''; }
    this.changed = false; this.size = size; drawn(this.shown, w, { width: v.clientWidth, height: v.clientHeight });
  }
  whole(inView) {
    const { widget: w, session: s } = this;
    if (s.host !== hub) return this.words(w.form === 'page' ? `a web page on ${s.host}: only those of ${hub}'s own sessions can be shown here` : `a picture on ${s.host}: ${KEYS['widgets.open'][0] || 'a go to it'} opens it in the preview`);
    if (this.form !== w.form) { this.unframe(); this.view.replaceChildren(); this.shown = null; this.form = w.form; this.asked = null; this.trouble = ''; }
    if (!inView) { if (this.frame) { this.unframe(); this.view.replaceChildren(); this.shown = null; this.asked = null; } return; }
    if (this.next && !(view.keys && this.held())) { this.trouble = ''; this.come(this.next); this.put(this); }
    const at = w.made ?? w.at; if (this.asked === at && !(this.again && Date.now() > this.again) || this.out || asking >= ASKS) return;
    this.out = true; this.again = 0; asking++;
    post({ verb: 'widget', row: s.row, name: w.name }, 8000).then((r) => { this.asked = at; if (!tiles.has(this.key)) return;
      if (r.ok && r.a.url) { this.trouble = ''; this.come(r.a); return this.put(this); }
      if (r.status === 503 && r.a.code !== 'folder_out') { this.again = Date.now() + 1000; return; } // its file is being written, or the hub is busy
      if (r.ok && this.frame) this.tell({ widget: this.data = r.a.data });
      this.fails(r.status === 503 ? r.a.error : `${w.page || w.file}: ${r.a.refused || r.a.error || 'it cannot be shown'}`); })
      .catch(() => { this.asked = at; if (tiles.has(this.key)) this.fails('the session\'s folder does not answer'); })
      .finally(() => { this.out = false; asking--; frames(); });
  }
  // An ask that failed takes nothing away: what shows stays, with all that a person typed in it, and the foot says why it stands still.
  fails(words) { this.again = Date.now() + AGAIN; this.trouble = words; if (!this.shown || this.shown.className === 'words') this.words(words); this.put(this); }
  come({ widget, data, url }) {
    this.next = null; if (widget.form !== this.form) return;
    if (this.form === 'image') {
      const at = this.shown?.className === 'image' ? this.shown : el('div', 'image');
      Forms.image(at, `${url}&at=${widget.at}`, () => { this.again = Date.now() + AGAIN; this.words(`${widget.file} is no picture that can be drawn`); });
      if (this.shown !== at) this.view.replaceChildren(this.shown = at); return;
    }
    // a page written anew waits while the person is in the one that runs, which keeps what they typed
    if (this.frame && this.frame.url !== url && view.keys && this.held()) { this.next = { widget, data, url }; this.trouble = 'a new version waits until you leave this page'; return; }
    this.data = data; if (this.frame?.url === url) return this.tell({ widget: data });
    this.unframe(); const f = el('iframe'); f.setAttribute('sandbox', 'allow-scripts'); f.referrerPolicy = 'no-referrer'; f.title = this.el.getAttribute('aria-label');
    const frame = this.frame = { el: f, url, come: false, late: setTimeout(() => { this.again = Date.now() + 3 * AGAIN; this.words(`${widget.page} did not load in ${LOADS / 1000} s`); }, LOADS) };
    f.onload = () => { if (this.frame !== frame || frame.come) return; frame.come = true; clearTimeout(frame.late); f.className = 'come'; this.tell({ large: large === this.key }); this.tell({ status: this.status }); this.tell({ widget: this.data }); };
    f.src = url; this.view.replaceChildren(this.shown = f);
  }
  // What a person does in the page, from the hub's script in it alone: it is first there, and so is its port, until the document is left.
  hears(port) {
    const frame = this.frame; if (!port || frame.room) return; frame.room = port;
    port.onmessage = ({ data: what }) => { if (this.frame !== frame || frame.room !== port) return;
      if (what === 'press') { this.ask?.rest(); entersPage(this); } else if (what === 'keys') { if (!atWall) entersPage(this); } else if (what === 'open') { if (inside() === this) setLarge(this.key); } else {
        if (what === 'left') frame.room = null; if (holder !== this) return; if (what === 'tab') { holder = null; sayKeys(); } else { gone = true; keysBack(); } } };
  }
  tell(what) { if (this.frame?.come) this.frame.el.contentWindow.postMessage(what, '*'); }
  // The person is in its page: they pressed in it last, or it has the keys.
  held() { return !!this.frame && (holder === this || inside() === this); }
  unframe() { this.next = null; if (this.frame) { if (this.held()) hush(); clearTimeout(this.frame.late); this.frame.el.remove(); this.frame = null; this.shown = null; if (holder === this) leaves(); } }
  // What the widget's page would say to its session: the words whole, as they are sent, whose they are, and a button that is not the page's.
  // The bar stands as it came until the person says No or Send; what the page answers meanwhile is told to be not sent then. Its Send takes a
  // press once the words have been seen to their end, and nothing was pressed for a moment on the wall or in the page, nor did the tile change
  // its place: a hand that is on its way, or at a game of quick clicks, does not send. The end stays in view as the button or the tile changes.
  answer(text) {
    const words = [...readable(text)].slice(0, ANSWER).join(''); if (!words || this.ask?.words === words) return; if (this.ask) { this.ask.missed = words; return; }
    const { session: s } = this, bar = this.ask = el('div', 'ask'), send = el('button', 'send'), no = el('button', '', 'No'), span = el('span'); let rests = 0, seen = false; bar.words = words; send.type = no.type = 'button';
    span.append(el('em', '', s.handle ? 'This widget would tell the session: ' : 'This session has no agent to tell: '), words); bar.append(span, no); if (s.handle) bar.append(send); this.el.insertBefore(bar, this.foot);
    const end = () => { if (seen) span.scrollTop = span.scrollHeight; }, ready = () => { seen ||= span.scrollTop + span.clientHeight >= span.scrollHeight - 2; bar.open = seen && !rests ? send : null;
      const does = seen ? `Send to ${s.name}` : 'Read on'; if (send.textContent !== does) { send.textContent = does; end(); } send.classList.toggle('wait', seen && !bar.open); };
    bar.rest = () => { clearTimeout(rests); rests = setTimeout(() => { rests = 0; ready(); }, REST); ready(); }; bar.moved = () => { end(); bar.rest(); }; bar.rest(); span.addEventListener('scroll', ready);
    const done = (sent) => { bar.remove(); clearTimeout(rests); this.ask = null; if (bar.missed) this.tell({ sent: false, answer: bar.missed }); this.tell({ sent, answer: words }); }; no.onclick = () => done(false);
    send.onclick = async (e) => { if (!e.isTrusted) return; if (!seen) return span.scrollBy({ top: span.clientHeight - 20, behavior: 'smooth' }); if (!bar.open) return;
      bar.rest = bar.moved = () => {}; bar.open = null; send.classList.add('wait'); no.disabled = true;
      const r = await post({ verb: 'reply', handle: s.handle, text: words, request_id: crypto.randomUUID?.() || `w-${Date.now()}-${Math.floor(Math.random() * 1e9)}` }, 16000).catch(() => null), told = r?.a.receipt;
      // words that were typed and not entered come as a refusal whose reason begins so: they lie in the prompt, and the next Enter there sends them
      const got = told?.outcome === 'refused' && told.detail?.startsWith('typed_not_sent') ? 'typed_not_sent' : told?.outcome;
      done(got === 'sent' || got === 'held'); say(got === 'sent' ? `Sent to ${s.name}` : got === 'held' ? `${s.name} gets it when its prompt is free` : got === 'typed_not_sent' ? `Typed into ${s.name} and not entered: go there and press Enter`
        : r && got !== 'unknown' ? `Not sent: ${told?.detail || r.a.error || 'the session did not take it'}` : `It is not known whether it was sent: look in ${s.name}`); };
  }
  gone() { this.unframe(); this.el.remove(); }
}
const arrows = (back) => svg('svg', { viewBox: '0 0 14 14' }, svg('path', { d: back ? 'M6 1v5H1M8 13V8h5' : 'M8.5 1H13v4.5M5.5 13H1V8.5M13 1 8 6M1 13l5-5', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.6, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }));

// ---- Where the tiles stand ----
// A tile is never moved in the document, since a frame that is moved loads again: each is given its place in pixels.
// On the wall, one grid: a page takes the cells its size names, anything else one, each the first place it fits, by rows.
const CELLS = { s: [1, 1], m: [2, 1], l: [2, 2] }, cellsOf = (w) => w.form === 'page' ? CELLS[w.size] || CELLS.m : [1, 1];
function pack(list, cols) {
  const taken = new Set(), at = []; let rows = 0;
  for (const t of list) { const [wide, n] = cellsOf(t.widget), m = Math.min(cols, wide), cells = (r, c) => Array.from({ length: n * m }, (_, i) => `${r + Math.floor(i / m)} ${c + i % m}`);
    for (let r = 0, found = false; !found; r++) for (let c = 0; c + m <= cols; c++) if (cells(r, c).every((k) => !taken.has(k))) { cells(r, c).forEach((k) => taken.add(k)); at.push({ t, r, c, n, m }); rows = Math.max(rows, r + n); found = true; break; } }
  return { at, rows };
}
// In the drawer, rows of tiles in the order they have: a page or a picture as high as its row and near its own shape, and small ones that
// follow one another stacked. Tried with each number of rows and of small ones in a stack; the best is the one whose tiles fill the most
// and are bent the least.
const SHAPES = { s: 1.25, m: 2.9, l: 1.45 }, shapeOf = (w) => w.form === 'page' ? SHAPES[w.size] || SHAPES.m : w.form === 'image' ? 1.6 : 0;
const split = (list, n) => n <= 1 ? [[list]] : Array.from({ length: Math.max(0, list.length - n + 1) }, (_, i) => split(list.slice(i + 1), n - 1).map((rest) => [list.slice(0, i + 1), ...rest])).flat();
function shelves(list, W, H) {
  const small = list.filter((t) => !shapeOf(t.widget)).length, least = list.some((t) => t.widget.form === 'page') ? LOWEST : 130 + LINE; let best = null;
  for (let rows = 1; rows <= list.length; rows++) for (const deep of small ? [1, 2, 3] : [1]) {
    const h = Math.max(least, (H + GAP) / rows - GAP), each = (h + GAP) / deep - GAP; if (deep > 1 && each < 100 + LINE) continue;
    const units = []; let stack = null; for (const t of list) { const shape = shapeOf(t.widget); if (shape) { stack = null; units.push({ w: shape * (h - LINE), tiles: [t] }); }
      else if (stack && stack.tiles.length < deep) stack.tiles.push(t); else units.push(stack = { w: clamp((each - LINE) * 1.65, 230, 440), tiles: [t] }); }
    if (rows > units.length) continue; const tall = rows * (h + GAP) - GAP;
    for (const cut of split(units, rows)) { let score = 0; const bend = cut.map((row) => { const w = row.reduce((s, u) => s + u.w, 0), f = Math.min(1.3, (W - (row.length - 1) * GAP) / w); score += w * f * h * (f < 1 ? f : 1 / Math.sqrt(f)); return f; });
      score *= (tall > H + 1 ? .6 : 1) / (W * tall); if (!best || score > best.score) best = { score, cut, bend, h }; }
  }
  return best;
}
function layout(list) {
  const all = view.kind === 'all', W = room.clientWidth - 2 * PAD, boxes = new Map(), cols = clamp(Math.round(W / 390), 1, 10), w = (W + GAP) / cols - GAP; let top = PAD;
  const heading = (part, words, x) => { const had = headings.get(part); if (!words) { had?.remove(); headings.delete(part); return; }
    const head = had || el('h2', `part ${part}`); if (!had) { headings.set(part, head); field.append(head); } head.textContent = words; head.style.top = `${top}px`; head.style.left = `${x}px`; };
  // What goes on no more is no tile but a line, until it is marked large.
  const past = list.filter((t) => t.part === 'earlier'), lines = Math.ceil(past.length / cols), H = room.clientHeight - 2 * PAD - (lines && 32 + lines * (LINE + 6)); list = list.filter((t) => t.part !== 'earlier');
  if (all) {
    // Each part under its words; one that fits beside those before it, in rows no more than theirs, stands there.
    const h = clamp(w * .66 + LINE, LOWEST, 290 + LINE); let from = 0, deep = 0; const under = () => { if (deep) top += 32 + deep * (h + GAP) + 8; from = deep = 0; };
    for (const [part, words] of Object.entries(PARTS)) { const mine = list.filter((t) => t.part === part); if (!mine.length) { if (part !== 'earlier') heading(part); continue; }
      const beside = from && from + Math.max(...mine.map((t) => cellsOf(t.widget)[0])) <= cols ? pack(mine, cols - from) : null; if (!beside || beside.rows > deep) under();
      const { at, rows } = from ? beside : pack(mine, cols), x = (c) => PAD + (from + c) * (w + GAP); const n = part === 'asks' ? new Set(mine.map((t) => idOf(t.session))).size : mine.length; heading(part, `${n} ${part === 'asks' && n === 1 ? 'asks you' : words}`, x(0));
      for (const { t, r, c, n, m } of at) boxes.set(t.key, { x: x(c), y: top + 32 + r * (h + GAP), w: m * (w + GAP) - GAP, h: n * (h + GAP) - GAP }); from += Math.max(...at.map(({ c, m }) => c + m)); deep = Math.max(deep, rows); }
    under();
  } else {
    for (const part of headings.keys()) if (part !== 'earlier') heading(part);
    const best = list.length && shelves(list, W, H); if (best) best.cut.forEach((row, i) => { let x = PAD;
      for (const u of row) { const w = u.w * best.bend[i], each = (best.h + GAP) / u.tiles.length - GAP; u.tiles.forEach((t, k) => boxes.set(t.key, { x, y: top + k * (each + GAP), w, h: each })); x += w + GAP; } top += best.h + GAP; });
  }
  heading('earlier', past.length && 'Earlier', PAD); if (lines) top += 32; past.forEach((t, i) => boxes.set(t.key, { x: PAD + i % cols * (w + GAP), y: top + Math.floor(i / cols) * (LINE + 6), w, h: LINE })); top += lines && lines * (LINE + 6) + GAP;
  field.style.height = `${Math.max(0, top - GAP + (all || top > H + 3 * PAD ? PAD : 0))}px`; return boxes;
}

function draw() {
  const list = wanted(), keys = new Set(list.map((t) => t.key));
  for (const [key, t] of tiles) if (!keys.has(key)) { t.gone(); tiles.delete(key); }
  for (const t of list) { if (!tiles.has(t.key)) tiles.set(t.key, new Tile(t.key)); tiles.get(t.key).put(t); }
  order = list.map((t) => t.key); if (!keys.has(large)) large = '';
  // the mark stays on its widget; where that is gone, on the one now in its place
  const i = order.indexOf(mark); if (i >= 0) markAt = i; else { markAt = clamp(markAt, 0, Math.max(0, order.length - 1)); mark = order[markAt] || ''; }
  const boxes = layout(list); for (const [key, t] of tiles) t.at(boxes.get(key));
  frames(); empty(list.length); document.documentElement.classList.toggle('keys', view.keys); sayKeys();
}
// The tile whose page has the keys. While one has, or one is large, the title has the window tell of the key that would leave the drawer, and the
// page comes back to its tiles with it (goBack).
const inside = () => [...tiles.values()].find((t) => t.frame && t.frame.el === document.activeElement);
function sayKeys() { const title = large || holder || inside() ? 'Widgets (keys: back)' : 'Widgets'; if (document.title !== title) document.title = title; }
function goBack() { setLarge(''); out(); }
function leaves() { holder = null; atWall = true; sayKeys(); }
function out() { leaves(); if (inside()) { document.activeElement.blur(); window.focus(); } sayKeys(); }
// At most FRAMES pages live, of those in view, the nearest to its middle first.
function frames() {
  const top = room.scrollTop, bottom = top + room.clientHeight, far = (t) => Math.abs(t.box.y + t.box.h / 2 - (top + bottom) / 2);
  const seen = [...tiles.values()].filter((t) => t.key === large || t.part !== 'earlier' && t.box && t.box.y < bottom + 60 && t.box.y + t.box.h > top - 60);
  const pages = new Set(seen.filter((t) => t.widget.form === 'page').sort((a, b) => (b.key === large) - (a.key === large) || far(a) - far(b)).slice(0, FRAMES));
  for (const t of tiles.values()) t.fill(t.widget.form === 'page' ? pages.has(t) : seen.includes(t));
}
function empty(n) {
  const words = n ? '' : lost || (!sessions ? '' : view.kind === 'all' ? 'No session has a widget. A job sets one in its project\'s folder with a line such as' : 'This session has no widget. A job sets one in its project\'s folder with a line such as');
  none.hidden = !words; if (none.dataset.words === words) return; none.dataset.words = words; none.replaceChildren(words); if (words && !lost) none.append(el('code', '', 'sot-fe widget progress 3 10 --label epoch'));
}
let quiet = 0; function say(words) { said.textContent = words; said.hidden = false; clearTimeout(quiet); quiet = setTimeout(() => { said.hidden = true; }, 5000); }

// ---- The person ----
function setMark(key) { if (mark === key) return; mark = key; markAt = order.indexOf(key); draw(); }
function setLarge(key) { if (large === key) return; if (key) mark = key; large = key; draw(); if (!key) out(); }
// The nearest tile that way: along the way first, and off it as far as it is beside the marked one.
function step(dx, dy) {
  const from = tiles.get(mark)?.box; if (!from) return; const mid = (b) => [b.x + b.w / 2, b.y + b.h / 2], [x, y] = mid(from); let best = null;
  for (const [key, t] of tiles) { if (key === mark) continue; const b = t.box, [bx, by] = mid(b), along = dx ? dx * (bx - x) : dy * (by - y); if (along <= 4 || (dx ? dx * (dx > 0 ? b.x - from.x - from.w : from.x - b.x - b.w) : dy * (dy > 0 ? b.y - from.y - from.h : from.y - b.y - b.h)) * (dx || dy) < -4) continue;
    const off = dx ? Math.max(0, b.y - from.y - from.h, from.y - b.y - b.h) : Math.max(0, b.x - from.x - from.w, from.x - b.x - b.w), far = along + 4 * off + .2 * Math.abs(dx ? by - y : bx - x); if (!best || far < best.far) best = { key, far }; }
  if (!best) return; setMark(best.key); const b = tiles.get(best.key).box, h = room.clientHeight, top = room.scrollTop;
  room.scrollTo({ top: b.y - 44 < top ? Math.max(0, b.y - 44) : b.y + b.h + PAD > top + h ? Math.min(b.y - 8, b.y + b.h + PAD - h) : top, behavior: 'smooth' });
}
async function go() {
  const t = tiles.get(mark), s = t?.session; if (!s) return;
  const r = await post({ verb: 'goto', host: s.host, row: s.row, name: t.widget.name }, 8000).catch(() => null); if (!r?.ok) say(r?.a.error || 'Ship of Tools does not answer');
}
const DO = { 'widgets.next': () => step(1, 0), 'widgets.prev': () => step(-1, 0), 'widgets.down': () => step(0, 1), 'widgets.up': () => step(0, -1), 'widgets.open': go, 'widgets.large': () => setLarge(large ? '' : mark),
  'view.page_down': () => room.scrollBy({ top: room.clientHeight / 2, behavior: 'smooth' }), 'view.page_up': () => room.scrollBy({ top: -room.clientHeight / 2, behavior: 'smooth' }) };
const KEYS = { 'widgets.next': ['ArrowRight'], 'widgets.prev': ['ArrowLeft'], 'widgets.down': ['ArrowDown'], 'widgets.up': ['ArrowUp'], 'widgets.open': ['Enter'], 'widgets.large': ['Space'], 'view.page_down': ['PageDown'], 'view.page_up': ['PageUp'] };
try { const told = JSON.parse(new URLSearchParams(location.search).get('bindings') || '{}'); for (const name of Object.keys(KEYS)) if (Array.isArray(told[name])) KEYS[name] = told[name]; } catch (_) { /* the keys as they come */ }
const spelled = (e) => { const letter = e.key.toLowerCase() !== e.key.toUpperCase() && [...e.key].length === 1, named = [...e.key].length > 1 || e.key === ' '; return (e.ctrlKey ? 'Ctrl+' : '') + (e.altKey ? 'Alt+' : '') + (e.shiftKey && (letter || named) ? 'Shift+' : '') + (e.metaKey ? 'Super+' : '') + (e.key === ' ' ? 'Space' : letter ? e.key.toLowerCase() : e.key); };
// What a person types in a page is not the wall's, also where the page lets go of the keys or goes: the wall takes no key while a page has the
// person, and once that page is gone none until for a second none has come.
function hush() { hushed = performance.now() + HUSH; }
addEventListener('keydown', (e) => {
  const tab = e.key === 'Tab', typing = holder || performance.now() < hushed; if (!typing || tab) atWall = !tab; // a Tab may lead into a page
  if (typing) { if (!holder) hush(); if (!tab) e.preventDefault(); return; }
  if (e.target.closest?.('.ask') && ['Enter', 'Space'].includes(spelled(e))) return;
  const name = Object.keys(KEYS).find((n) => KEYS[n].includes(spelled(e))); if (!name || e.repeat && ['widgets.open', 'widgets.large'].includes(name)) return; e.preventDefault(); DO[name]();
});
addEventListener('message', (e) => { const t = e.source && [...tiles.values()].find((t) => t.frame?.el.contentWindow === e.source), m = e.data; if (!t || !m || typeof m !== 'object') return;
  if (m.room === true) t.hears(e.ports[0]); if (m.open === true && inside() === t) setLarge(t.key); if (typeof m.answer === 'string') t.answer(m.answer.slice(0, 4 * ANSWER)); });
// Every press on the wall has each bar's Send wait anew, but the one on a Send that waits no more.
const pressed = (e) => { if (e.type === 'pointerdown') leaves(); for (const { ask } of tiles.values()) if (ask && !ask.open?.contains(e.target)) ask.rest(); }; addEventListener('pointerdown', pressed, true); addEventListener('keydown', pressed, true);
// The engine alone gives the keys to a page, at a person's press or Tab, and the wall moves none then: a second hand in it takes them away again
// for a moment, and what is typed in that moment is lost. It keeps the page the person is in (holder), by that page's word: at a press, and where
// the keys came once the person had left the wall. It gives the keys back in one case, once they are here and that page said that they went by
// nothing a person did there (parent.focus()), or that its document is left for another, as at a reload, where Chrome gives them to the wall: the
// rest of a sentence and its Enter would be the wall's. A page with none of the hub's script says nothing, and is left as the keys come here.
// The page's window is given them too: an engine may call a frame the active element still while another has the keys, and then its focus() does nothing.
function give(t) { t.frame.el.focus(); t.frame.el.contentWindow.focus(); }
function entersPage(t) { entered = performance.now(); holder = t; atWall = gone = false; setMark(t.key); sayKeys(); }
function keysBack() { if (here && gone && holder && (inside() || holder) === holder) { gone = false; give(holder); } }
addEventListener('blur', () => { here = false; const t = inside(); if (t && !t.frame.room) entersPage(t); sayKeys(); });
addEventListener('focus', () => { here = true; if (holder && !holder.frame.room && !gone) { leaves(); hush(); } setTimeout(keysBack); sayKeys(); }); // not from within the event: Chrome ends its own change of the focus after it
room.addEventListener('scroll', () => frames(), { passive: true });
new ResizeObserver(() => draw()).observe(room); document.fonts.ready.then(() => { for (const t of tiles.values()) t.fit(); });

function told() {
  const [what, ...flags] = location.hash.slice(1).split('&'), [kind, id = ''] = what.split('='), had = `${view.kind} ${view.id}`, keys = view.keys;
  if (!['session', 'all', 'closed'].includes(kind)) return; view.kind = kind; try { view.id = decodeURIComponent(id); } catch (_) { view.id = ''; } view.keys = flags.includes('keys');
  view.order = (flags.find((f) => f.startsWith('order=')) || '').slice(6).split(',').filter(Boolean).map((id) => { try { return decodeURIComponent(id); } catch (_) { return id; } });
  // the keys come to the tiles, but for a click in a widget's page that brought them: they stay in that page
  if (view.keys && !keys && !(inside() && performance.now() - entered < 2000)) out();
  const back = flags.find((f) => f.startsWith('back=')) || ''; if (back !== view.back) { view.back = back; goBack(); }
  if (had !== `${view.kind} ${view.id}`) { mark = ''; markAt = 0; large = ''; room.scrollTop = 0; draw(); poll(); } else draw();
}
addEventListener('hashchange', told); told();
window.WidgetsPage = { state: () => ({ view: { ...view }, tiles: order.map((k) => ({ key: k, form: tiles.get(k)?.widget.form, frame: !!tiles.get(k)?.frame?.come })), mark, large, lost }), readable, partOf, stopped };
})();
