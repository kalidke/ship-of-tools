// The Widgets page: every widget of the sessions the hub knows of, for the window's Widgets drawer. The window says in the address's
// fragment what to show, and never sets it for the page to act on:
//   #session=<id>   the widgets of one session, by its computer and its row's id there (host/row)
//   #all            every session's, in groups by project; &shown=<id> is the session the window shows, whose project stands first
//   #closed         nothing: the drawer is closed, no page of a widget lives and nothing is asked. The window ends a page that does not get there
//   &keys           the keys are here, so the mark shows
//   &card           beside one session's: the window gives the room it has for the full card that shows. It takes the room back by leaving this out
//   &back=<n>       a count of the window's: for each one more one level out, from a widget's own page to its card, else from that to the small cards. The
//                   window takes the key for it before any page and tells it so while the title says (keys: back)
// Its title begins with `Widgets: ` always, and with `Widgets: one card` while a full card shows, by which the window gives it the room. Which room that is the window says
// alone, today its own whole: this page and a widget's draw themselves to the one they get.
// Covered by what the window draws over the drawer, it is told nothing and asks nothing, and a widget's page stays.
// The hub answers a POST to the page's own address: widgets {shown} (its own name and every session's widgets, without the data of a page), widget
// {row, name, page} (one of its own whole: { widget, data, url } or { refused }, the url its picture's or, at `page`, its page's), goto {host,
// row, name} and reply {handle, text, request_id}.
//
// Every widget is a small card, all of one size. Its frame is drawn here, the same on each: the title, a dot in the color of its state, what
// happens now, its session, how old the reading is and how far the job is; in the middle stands the one graphic its session chose. Enter opens
// its full card: the same facts, and below them the web page its session made, or without one the graphic, large.
//
// One such page lives at a time, in a frame that is a closed room: the hub serves it with an origin of its own and a policy that lets it load
// its project's files and nothing else. It is given { widget: data }, { status }, the facts above it, { large: true }, { shown }, and { sent,
// answer }: whether what it answered went to the session. { shown: false } comes as it is put away, its card closed or covered: what it holds
// for the person who saw it is to be given up then. One that ends, as another card's page comes or the drawer closes, is told nothing more. It is heard on { answer: text }, shown here in words and sent to the session by a press on a
// button of this page; and the hub's own script in it (ROOM_SCRIPT in rust/backend/src/pages/site/mod.rs) says { press: true } at each press of a
// person's. Closed, the full card and its page stay, unseen, until another is opened, so nothing a person typed there is lost.
(() => {
'use strict';
const { el, svg, clamp, left, number } = Forms, $ = (id) => document.getElementById(id), room = $('room'), field = $('field'), none = $('none'), said = $('said');
const EVERY = 2000, RUNS = 15 * 60, LOADS = 5000, ASKS = 3, AGAIN = 10000, ANSWER = 400, BYTES = 470, REST = 700, SHORT = 40;
const STATES = { working: 'working', waiting: 'waiting', blocked: 'waits for you', done: 'at rest', idle: 'at rest' };   // the session strip's
const view = { kind: '', id: '', shown: '', keys: false, card: false, back: '' }, cards = new Map(), groups = new Map();
let sessions = null, hub = '', lost = '', mark = '', markAt = 0, order = [], timer = 0, asking = 0, off = 0, grouped = false;

// ---- The hub ----
async function post(body, ms) {
  const r = await fetch(location.pathname, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body), signal: AbortSignal.timeout(ms) });
  const a = await r.json().catch(() => ({})); return { status: r.status, ok: r.ok && a.ok === true, a };
}
async function poll() {
  clearTimeout(timer); timer = 0; if (document.hidden || view.kind === 'closed') return;
  // the groups are said for every session's alone; the drawer's list has none, and every session's wait for one that has
  const all = view.kind === 'all';
  try { const r = await post({ verb: 'widgets', shown: all ? view.shown : undefined }, 8000); if (r.ok && !all && view.kind === 'all') return; if (r.ok) { grouped = all; sessions = r.a.sessions; hub = r.a.host; lost = ''; off = r.a.now > 0 ? r.a.now - Date.now() / 1000 : 0; } else if (r.status !== 503) lost = r.a.error || 'Ship of Tools does not answer this page.'; }
  catch (_) { lost = 'Ship of Tools does not answer.'; }
  draw(); clearTimeout(timer); timer = setTimeout(poll, EVERY);
}
document.addEventListener('visibilitychange', () => { full.see(); if (!document.hidden) poll(); });
// The picture or the page of a widget, asked of the hub once for each write (`at`), a few at a time; where it failed, again after a while.
// `got` hears { url, data }, or the words of why there is none.
class Ask {
  constructor(got) { this.got = got; this.had = null; this.again = 0; this.out = false; }
  for(at, body) {
    if (this.out || asking >= ASKS || this.had === at && !(this.again && Date.now() > this.again)) return;
    this.out = true; this.again = 0; asking++;
    post({ verb: 'widget', ...body }, 8000).then((r) => { this.had = at;
      if (r.status === 503 && r.a.code !== 'folder_out') this.again = Date.now() + 1000;   // its file is being written, or the hub is busy
      else if (r.ok && r.a.url) this.got(r.a); else this.fails(r.a.refused || r.a.error || 'it cannot be shown', r.a.data); })
      .catch(() => { this.had = at; this.fails('the session\'s folder does not answer'); })
      .finally(() => { this.out = false; asking--; pictures(); });
  }
  fails(words, data) { this.again = Date.now() + AGAIN; this.got({ words, data }); }
}

// ---- What a widget says ----
// By the hub's clock, which its answer carries: that of the window's computer may be off. An older hub gives none.
const now = () => Date.now() / 1000 + off, day = (s) => new Date(s * 1000).setHours(0, 0, 0, 0);
const ago = (s) => s < 60 ? 'just now' : s < 3600 ? `${Math.floor(s / 60)} min ago` : `${Math.floor(s / 3600)} h ago`;
// The time of day, with its day where that is not today, and past a week the date alone.
const clock = (s) => { const at = new Date(s * 1000), time = at.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }), days = Math.round((day(now()) - day(s)) / 864e5);
  return days < 1 ? time : days === 1 ? `yesterday ${time}` : days < 7 ? `${at.toLocaleDateString([], { weekday: 'short' })} ${time}` : at.toLocaleDateString([], { month: 'short', day: 'numeric' }); };
// The second of a person's press, by the same clock, with this computer's offset, so that it is the same moment on another computer.
const pressedAt = (s) => { const z = -new Date(s * 1000).getTimezoneOffset(), utc = (ms, from, to) => new Date(ms).toISOString().slice(from, to); return `${utc(s * 1000 + z * 6e4, 0, 19).replace('T', ' ')} ${z < 0 ? '-' : '+'}${utc(Math.abs(z) * 6e4, 11, 16)}`; };
// When its job was last read, and whether that has stopped, so that what it says is old. Its state: `Part::of` in the window says the same. One
// that was done on another day has none, and shows no more. One that waits for its person may say nothing meanwhile. What its session asks is of a job
// that goes on, and not of one that ended.
const readAt = (w) => w.read ?? w.at, stopped = (w) => !['done', 'failed', 'asks'].includes(w.state) && now() - readAt(w) > (w.every ? Math.max(60, 3 * w.every) : RUNS);
const stateOf = (w, s) => w.state === 'failed' ? 'failed' : w.state === 'done' ? day(w.at) === day(now()) ? 'done' : '' : stopped(w) ? 'stopped' : s.state === 'blocked' ? 'asks' : w.state || 'running';
const age = ({ widget: w, state }) => state === 'failed' || state === 'done' ? `${state} ${clock(w.at)}` : state === 'stopped' ? `no update since ${clock(readAt(w))}` : `${{ asks: 'waits for you, ', idle: 'idle, ' }[state] || ''}${ago(now() - readAt(w))}`;
const farOf = (w) => w.value == null ? '' : w.of == null ? number(w.value) : `${number(w.value)} of ${number(w.of)}`, partOf = (w) => w.of > 0 && w.value != null ? clamp(w.value / w.of, 0, 1) : null;
// What happens now, at most `most` characters of it; of one that is read no more it is the last thing said, and is never told as how things are.
const nowOf = ({ widget: w, state }, most) => state !== 'stopped' ? brief(w.now || '', most) : w.now ? `last said: ${brief(w.now, most - 6)}` : 'the last reading';
const silent = (w) => w.state === 'idle' ? 'idle' : 'does not say what runs';
// The graphic of its small card and, without a page, of its full one. A widget that names none shows how far its job is, else what runs.
const graphicOf = (w) => w.form !== 'page' ? w : w.of > 0 && w.value != null ? { ...w, form: 'progress' } : w.now || w.value != null ? { form: 'value', text: w.now || number(w.value), instead: !!w.now } : { form: 'value', text: silent(w), mute: true };
// At most `most` characters of a line, cut after a word.
const brief = (text, most = SHORT) => { const all = [...text]; if (all.length <= most) return text; const head = all.slice(0, most - 1).join(''), at = all[most - 1] === ' ' ? head.length : head.lastIndexOf(' '); return `${(at > most / 2 ? head.slice(0, at) : head).trimEnd()}\u2026`; };
const idOf = (s) => `${s.host}/${s.row}`, nameOf = (w) => w.label || w.name, whose = (s) => s.host === hub ? s.name : `${s.name} on ${s.host}`;
// The cards in the order they stand: by the session's name and then the widget's, whatever their states and wherever the window's strip has
// the session. Among every session's they are in groups, each a node of the shared workspace: that of the session the window shows first,
// then the others by name, and last those of none.
const byName = (a, b) => a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' });
const waits = () => view.kind === 'all' && !grouped;
function wanted() {
  if (waits()) return []; const all = view.kind === 'all', mine = (sessions || []).filter((s) => all || idOf(s) === view.id).sort((a, b) => byName(a.name, b.name) || byName(idOf(a), idOf(b)));
  const first = (sessions || []).find((s) => idOf(s) === view.shown)?.group?.node, found = new Map(), rank = (g) => !g.node ? 2 : g.node === first ? 0 : 1;
  for (const s of mine) for (const item of itemsOf(s)) { const { node = '', name = '' } = all && s.group || {}; if (!found.has(node)) found.set(node, { node, name, items: [] }); found.get(node).items.push(item); }
  const list = [...found.values()].sort((a, b) => rank(a) - rank(b) || byName(a.name, b.name) || byName(a.node, b.node)), guessed = (t) => !!t.session.group?.suggested;
  // the word stands beside the group where all of it is a guess, else at each card that is one
  for (const g of list) { g.guess = !!g.node && g.items.every(guessed); if (g.node && !g.guess) for (const t of g.items) t.guess = guessed(t); }
  return list;
}
const itemsOf = (s) => s.widgets.map(({ ends, ...w }) => ({ key: `${idOf(s)}\n${w.name}`, session: s, widget: ends > now() && !w.state && !stopped(w) ? { ...w, left: left(ends - now()) } : w, state: stateOf(w, s) })).filter((t) => t.state);
// A graphic drawn into `at`, again only where the widget or the size is another. `url` is that of a picture; `failed` hears that it cannot be drawn.
function paint(at, w, url, failed) {
  const size = { width: at.clientWidth, height: at.clientHeight }, drawn = JSON.stringify([w, size, url]); if (at.dataset.drawn === drawn || !size.width) return; at.dataset.drawn = drawn;
  let it = at.firstChild; if (at.dataset.form !== w.form || !it) { at.dataset.form = w.form; at.replaceChildren(it = el('div')); }
  if (w.form === 'image') Forms.image(it, `${url}&at=${w.at}`, failed); else Forms[w.form](it, w, size); it.classList.toggle('mute', !!w.mute);
}
function words(at, text) { if (at.dataset.drawn === text) return; at.dataset.drawn = text; at.dataset.form = ''; at.replaceChildren(el('div', 'words', text)); }
const shownFrom = (s) => `a picture on ${s.host}: ${KEYS['widgets.open'][0] || 'a go to its session'} opens it in the preview`;

// ---- The small cards ----
class Card {
  constructor(key) {
    this.key = key; this.el = el('section'); this.view = el('div', 'view'); this.bar = el('i', 'bar'); this.name = el('b'); this.now = el('p'); this.who = el('span', 'who'); this.age = el('span', 'age');
    const head = el('header'), foot = el('footer'); head.append(el('i', 'dot'), this.name); foot.append(this.who, this.age); this.el.append(head, this.now, this.view, foot, this.bar);
    this.ask = new Ask((got) => { if (got.url) this.url = got.url; this.trouble = got.words || ''; this.draw(); });
    this.el.addEventListener('pointerdown', () => setMark(key)); this.el.addEventListener('dblclick', () => open(key));
  }
  put(item) {
    Object.assign(this, item); const { widget: w, session: s, state } = item, graphic = this.graphic = graphicOf(w), part = graphic.form === 'progress' ? null : partOf(w);
    this.name.textContent = brief(nameOf(w)); this.now.textContent = !graphic.instead ? nowOf(item, SHORT) : state === 'stopped' ? 'last said:' : ''; this.age.textContent = age(item);
    this.who.textContent = view.kind === 'all' ? `${whose(s)}${item.guess ? ', suggested' : ''}` : ''; this.bar.hidden = part == null; if (part != null) this.bar.style.setProperty('--done', `${part * 100}%`);
    const c = `card ${state}${mark === this.key ? ' mark' : ''}`; if (this.el.className !== c) this.el.className = c; this.el.setAttribute('aria-label', `${nameOf(w)}, ${whose(s)}, ${this.age.textContent}`);
  }
  draw() {
    const { graphic: w, session: s } = this;
    if (!Forms[w.form]) return words(this.view, 'a form this page does not know');
    if (w.form !== 'image') return paint(this.view, w);
    if (s.host !== hub) return words(this.view, shownFrom(s));
    if (this.url) paint(this.view, w, this.url, () => { this.url = ''; this.ask.fails(`${w.file} is no picture that can be drawn`); }); else if (this.trouble) words(this.view, this.trouble);
  }
}
// The pictures of the cards in view are asked for.
function pictures() {
  const seen = (e) => { const b = e.getBoundingClientRect(); return b.bottom > -60 && b.top < innerHeight + 60; };
  for (const c of cards.values()) if (c.graphic.form === 'image' && c.session.host === hub && !full.shown && seen(c.el)) c.ask.for(c.widget.at, { row: c.session.row, name: c.widget.name });
  full.fill();
}

// ---- The full card ----
// A text as it can be read, on one line: without the characters that are drawn as nothing, or turn others round. They are those the hub
// refuses in an answer (`unsafe_char` in rust/protocol/src/page_reply.rs), so what is shown is what is sent.
const UNREAD = /[\p{Cc}\p{Cs}\p{Default_Ignorable_Code_Point}\u2028\u2029\u2800\ufff9-\ufffb\ufffe\uffff]/gu, readable = (text) => text.replace(/\s+/g, ' ').replace(UNREAD, '').replace(/ +/g, ' ').trim();
const full = new class {
  constructor() {
    this.el = $('full'); this.key = ''; this.is = false; this.shown = false; this.frame = null; this.bar = null; this.trouble = ''; this.seen = false; this.quit = false;
    this.name = el('b'); this.who = el('span', 'who'); this.now = el('span', 'now'); this.far = el('span', 'far'); this.left = el('span', 'left'); this.age = el('span', 'age'); this.line = el('i', 'bar'); this.view = el('div', 'view'); this.hint = el('span'); this.late = el('span', 'late');
    const head = el('header'), facts = el('p'), foot = this.foot = el('footer'), back = el('button'); back.type = 'button'; back.tabIndex = -1; back.title = 'Back to the cards'; back.append(svg('svg', { viewBox: '0 0 14 14' }, svg('path', { d: 'M2 2l10 10M12 2L2 12', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round' })));
    head.append(el('i', 'dot'), this.name, this.who, this.age, back); facts.append(this.now, this.far, this.left); foot.append(this.hint, this.late); this.el.append(head, facts, this.line, this.view, foot);
    back.addEventListener('click', () => close()); this.el.addEventListener('dblclick', (e) => { if (!e.target.closest('button, .ask')) go(); });
  }
  // The widget of `key` in full. Another than the last one ends that one's page. It may take the keys by itself until its person has left it by
  // Escape once (`quit`): the next Escape closes the card, whatever the page did.
  open(key) {
    if (key !== this.key) { this.end(); this.key = key; this.view.replaceChildren(); this.view.dataset.drawn = ''; this.url = ''; this.trouble = ''; this.ask = new Ask((got) => { if (this.key === key) this.got(got); }); }
    this.is = true; this.leave(false); this.bar?.rest();
  }
  put(item) {
    Object.assign(this, item); const { widget: w, session: s, state } = item, part = partOf(w), does = STATES[s.state];
    const texts = [[this.name, nameOf(w)], [this.who, `${whose(s)}${does ? `, ${does}` : ''}`], [this.age, age(item)], [this.now, nowOf(item, 100) || (farOf(w) ? '' : silent(w))], [this.far, farOf(w)], [this.left, state === 'running' || state === 'asks' ? w.left || '' : '']];
    for (const [at, text] of texts) if (at.textContent !== text) at.textContent = text;
    this.now.classList.toggle('mute', !w.now || state === 'stopped'); this.line.hidden = part == null; if (part != null) this.line.style.setProperty('--done', `${part * 100}%`);
    const status = { now: w.now || '', value: w.value ?? null, of: w.of ?? null, left: this.left.textContent, read: readAt(w), every: w.every ?? null, state: w.state || '', old: stopped(w) }, told = JSON.stringify(status); if (told !== this.told) { this.told = told; this.status = status; this.tell({ status }); }
    this.has = !!w.page && s.host === hub; this.fill();
  }
  leave(quit) { this.quit = quit; this.tell({ keys: !quit }); }
  // Its own page, where it has one that this hub can show, else its graphic.
  fill() {
    if (!this.shown || !this.widget) return;
    const { widget: w, session: s } = this, mine = inside(), key = KEYS['widgets.open'][0];
    this.hint.textContent = mine ? `The page has the keys; Escape ${this.quit ? 'leads back to the cards' : 'gives them back'}` : typing ? 'The page let go of the keys: a press in it gives them back, Escape gives them to the card' : [key && `${key}: to ${s.name}`, order.length > 1 && 'Left and Right: the next card', 'Escape: back to the cards'].filter(Boolean).join('   ');
    if (this.next && !(view.keys && (mine || typing))) { this.trouble = ''; this.come(this.next); }
    if (this.has) this.ask.for(w.made ?? w.at, { row: s.row, name: w.name, page: true });
    else { this.end(); const g = graphicOf(w), far = s.host !== hub; this.trouble = w.page && far ? `its web page is on ${s.host}: only those of ${hub}'s own sessions can be shown here` : '';
      if (w.form === 'page' && far) words(this.view, this.trouble), this.trouble = ''; else if (!Forms[g.form]) words(this.view, 'a form this page does not know');
      else if (g.form !== 'image') paint(this.view, g); else if (far) words(this.view, shownFrom(s));
      else { this.ask.for(w.at, { row: s.row, name: w.name }); if (this.url) paint(this.view, g, this.url, () => { this.url = ''; this.ask.fails(`${g.file} is no picture that can be drawn`); }); } }
    this.late.textContent = this.late.title = this.view.dataset.drawn === this.trouble ? '' : this.trouble;
  }
  got({ url, data, words: why }) {
    const w = this.widget; if (!url) { if (this.frame && data) this.tell({ widget: this.data = data }); return this.fails(this.has ? why.startsWith('the session') ? why : `${w.page}: ${why}` : why); }
    this.trouble = ''; if (this.has) this.come({ url, data }); else this.url = url; this.fill();
  }
  // An ask that failed takes nothing away: what shows stays, with all that a person typed in it, and the foot says why it stands still.
  fails(why) { this.trouble = why; if (!this.frame && !this.url) words(this.view, why); this.fill(); }
  // A page written anew waits while the person is in the one that runs, which keeps what they typed.
  come({ url, data }) {
    this.next = null; if (this.frame && this.frame.url !== url && view.keys && (inside() || typing)) { this.next = { url, data }; this.trouble = 'a new version waits until you leave this page'; return; }
    this.data = data; if (this.frame?.url === url) return this.tell({ widget: data });
    this.unframe(); const f = el('iframe'); f.setAttribute('sandbox', 'allow-scripts'); f.referrerPolicy = 'no-referrer'; f.title = nameOf(this.widget);
    const frame = this.frame = { el: f, url, come: false, late: setTimeout(() => { this.unframe(); this.ask.fails(`did not load in ${LOADS / 1000} s`); }, LOADS) };
    // a page that loads itself again is given all of it again
    f.onload = () => { if (this.frame !== frame) return; frame.come = true; clearTimeout(frame.late); f.className = 'come'; for (const what of [{ keys: this.is && !this.quit }, { large: true }, { shown: this.seen }, { status: this.status }, { widget: this.data }]) this.tell(what); };
    f.src = url; this.view.dataset.drawn = ''; this.view.replaceChildren(f);
  }
  // Whether a person sees its page now, told at each change.
  see() { const seen = this.is && !document.hidden; if (seen !== this.seen) { this.seen = seen; this.tell({ shown: seen }); } }
  tell(what) { if (this.frame?.come) this.frame.el.contentWindow.postMessage(what, '*'); }
  unframe() { const { frame } = this; if (!frame) return; const had = inside(); this.frame = null; clearTimeout(frame.late); if (had) { frame.el.blur(); window.focus(); } frame.el.remove(); }
  end() { this.unframe(); this.next = null; this.bar?.remove(); this.bar = null; }
  // What the widget's page would say to its session: the words whole, as they are sent, whose they are, and a button that is not the page's.
  // The bar stands as it came until the person says No or Send; what the page answers meanwhile is told to be not sent then, and so is what it
  // answers unseen. Its Send takes a press once the words have been seen to their end, and nothing was pressed for a moment here or in the page:
  // a hand that is on its way, or at a game of quick clicks, does not send. The end stays in view as the button or the card changes. The words
  // can arrive late, so the time of the press goes with them, last in the line, where nothing of the page's can stand behind it.
  answer(text) {
    const head = [...readable(text)].slice(0, ANSWER); while (new TextEncoder().encode(head.join('')).length > BYTES) head.pop(); const words = head.join(''); if (!words || this.bar?.words === words) return; if (this.bar) { this.bar.missed = words; return; } if (!this.is) return this.tell({ sent: false, answer: words });
    const { session: s } = this, bar = this.bar = el('div', 'ask'), send = el('button', 'send'), no = el('button', '', 'No'), span = el('span'); let rests = 0, seen = false; bar.words = words; send.type = no.type = 'button';
    span.append(el('em', '', s.handle ? 'This widget would tell the session, with the time of your press: ' : 'This session has no agent to tell: '), words); bar.append(span, no); if (s.handle) bar.append(send); this.el.insertBefore(bar, this.foot);
    const end = () => { if (seen) span.scrollTop = span.scrollHeight; }, ready = () => { seen ||= span.scrollTop + span.clientHeight >= span.scrollHeight - 2; bar.open = seen && !rests ? send : null;
      const does = seen ? `Send to ${s.name}` : 'Read on'; if (send.textContent !== does) { send.textContent = does; end(); } send.classList.toggle('wait', seen && !bar.open); };
    bar.rest = () => { clearTimeout(rests); rests = setTimeout(() => { rests = 0; ready(); }, REST); end(); ready(); }; bar.rest(); span.addEventListener('scroll', ready);
    const done = (sent) => { bar.remove(); clearTimeout(rests); if (this.bar !== bar) return; this.bar = null; if (bar.missed) this.tell({ sent: false, answer: bar.missed }); this.tell({ sent, answer: words }); }; no.onclick = () => done(false);
    send.onclick = async (e) => { if (!e.isTrusted) return; if (!seen) return span.scrollBy({ top: span.clientHeight - 20, behavior: 'smooth' }); if (!bar.open) return; const line = `${words} (pressed ${pressedAt(now())})`;
      bar.rest = () => {}; bar.open = null; send.classList.add('wait'); send.blur(); no.disabled = true;
      const r = await post({ verb: 'reply', handle: s.handle, text: line, request_id: crypto.randomUUID?.() || `w-${Date.now()}-${Math.floor(Math.random() * 1e9)}` }, 16000).catch(() => null), told = r?.a.receipt;
      // words that were typed and not entered come as a refusal whose reason begins so: they lie in the prompt, and the next Enter there sends them
      const got = told?.outcome === 'refused' && told.detail?.startsWith('typed_not_sent') ? 'typed_not_sent' : told?.outcome;
      done(got === 'sent' || got === 'held'); say(got === 'sent' ? `Sent to ${s.name}` : got === 'held' ? `${s.name} gets it when its prompt is free` : got === 'typed_not_sent' ? `Typed into ${s.name} and not entered: go there and press Enter`
        : r && got !== 'unknown' ? `Not sent: ${told?.detail || r.a.error || 'the session did not take it'}` : `It is not known whether it was sent: look in ${s.name}`); };
  }
}();

// ---- All of it ----
// Each group is a heading, where any session has a project, over its cards, as wide as they are, and stands beside the one before where it fits.
function place(list) {
  const cols = Math.max(1, Math.floor((room.clientWidth - 14) / 354)), headed = list.some((g) => g.node); field.style.setProperty('--cols', cols);
  for (const [node, g] of groups) if (!list.some((of) => of.node === node)) { g.el.remove(); groups.delete(node); }
  list.forEach(({ node, name, guess, items }, i) => {
    let g = groups.get(node); if (!g) { g = { el: el('section', 'group'), head: el('h2'), name: el('span'), guess: el('small', '', 'suggested') }; g.head.append(g.name, ' ', g.guess); g.el.append(g.head); groups.set(node, g); }
    g.head.hidden = !headed; g.guess.hidden = !guess; if (g.name.textContent !== (name || 'No project')) g.name.textContent = name || 'No project'; g.el.style.setProperty('--wide', Math.min(cols, items.length));
    if (field.children[i] !== g.el) field.insertBefore(g.el, field.children[i] || null);
    items.forEach((item, k) => { let c = cards.get(item.key); if (!c) cards.set(item.key, c = new Card(item.key)); if (g.el.children[k + 1] !== c.el) g.el.insertBefore(c.el, g.el.children[k + 1] || null); c.put(item); c.draw(); });
  });
}
function draw() {
  look(); const list = wanted(); order = list.flatMap((g) => g.items.map((t) => t.key)); const keys = new Set(order);
  for (const [key, c] of cards) if (!keys.has(key)) { c.el.remove(); cards.delete(key); }
  // the mark stays on its widget; where that is gone, on the one now in its place
  const i = order.indexOf(mark); if (i >= 0) markAt = i; else if (!waits()) { markAt = clamp(markAt, 0, Math.max(0, order.length - 1)); mark = order[markAt] || ''; }
  place(list);
  // the full card's widget also where this view has it not; one that is no more ends with its page
  const item = full.key && (sessions || []).flatMap(itemsOf).find((t) => t.key === full.key); if (full.key && (!item || view.kind === 'closed')) { full.is = false; full.end(); full.key = ''; } if (full.is && !keys.has(full.key)) full.is = false;
  // closed in the drawer, it stands until the window has taken its room back, so the small cards are not laid out in that first
  const shown = full.is || !!full.key && view.kind === 'session' && view.card, was = full.shown; full.shown = shown; const c = `full ${item ? item.state : ''}${shown ? '' : ' away'}`; if (full.el.className !== c) full.el.className = c; room.classList.toggle('away', shown); full.see();
  if (shown) full.put(item); if (was && !shown) reveal('instant');
  pictures(); empty(order.length); document.documentElement.classList.toggle('keys', view.keys); say(typing && !full.is ? 'The widget that had the keys is gone: Escape gives the keys to the cards' : '', true);
  const title = `Widgets: ${full.is ? 'one card' : 'small cards'}${full.is || typing ? ' (keys: back)' : ''}`; if (document.title !== title) document.title = title;
}
function empty(n) {
  const words = n ? '' : lost || (!sessions || waits() ? '' : view.kind === 'all' ? 'No session has a widget. A job sets one in its project\'s folder with a line such as' : 'This session has no widget. A job sets one in its project\'s folder with a line such as');
  none.hidden = !words; if (none.dataset.words === words) return; none.dataset.words = words; none.replaceChildren(words); if (words && !lost) none.append(el('code', '', 'sot-fe widget progress 3 10 --label epoch'));
}
// For 5 s, or `stays` until it is said no more.
let quiet = 0, stood = false; function say(words, stays = false) { if (stays && !words && !stood) return; stood = stays && !!words; said.textContent = words; said.hidden = !words; clearTimeout(quiet); if (!stays) quiet = setTimeout(() => { said.hidden = true; }, 5000); }

// ---- The person ----
function setMark(key) { if (mark === key) return; mark = key; draw(); }
function open(key) { if (!cards.has(key)) return; mark = key; full.open(key); draw(); }
function close() { if (!full.is) return; full.is = false; full.leave(true); take(); draw(); }
const inside = () => !!full.frame && document.activeElement === full.frame.el;
// The keys come back to this page's own.
function take() { if (inside()) { document.activeElement.blur(); window.focus(); full.fill(); } }
// The person is in the widget's own page: from its having the keys, however it got them, until an act of theirs leads out, which is Escape, a press
// here or a key of the window's. Where the page lets go of the keys by itself, is loaded again or ends, they type on, not knowing: so these keys
// are nobody's, and not the cards', whose Enter leads into an agent's prompt.
let typing = false; function look() { if (full.is && inside() && document.hasFocus()) typing = true; }
function goBack() {
  const was = typing || inside(); typing = false; if (!full.is) return draw();
  if (was && !full.quit) { full.leave(true); take(); draw(); } else close();
}
// The next card, in the order they stand; up and down the nearest in the row that way.
function step(dx, dy) {
  if (full.is) { const to = order[order.indexOf(full.key) + dx]; if (dx && to) open(to); return; }
  if (dx) { const to = order[markAt + dx]; if (to) { setMark(to); reveal(); } return; }
  const from = cards.get(mark)?.el; if (!from) return; let best = null;
  for (const [key, { el: e }] of cards) { const down = dy * (e.offsetTop - from.offsetTop), far = down * 4 + Math.abs(e.offsetLeft - from.offsetLeft); if (down > 0 && (!best || far < best.far)) best = { key, far }; }
  if (best) { setMark(best.key); reveal(); }
}
function reveal(behavior = 'smooth') { const e = cards.get(mark)?.el; if (!e) return; const top = room.scrollTop, h = room.clientHeight, at = e.offsetTop - (e.parentNode.firstChild.hidden ? 14 : 50), to = at < top ? at : e.offsetTop + e.offsetHeight + 14 > top + h ? Math.min(at, e.offsetTop + e.offsetHeight + 14 - h) : top; if (to !== top) room.scrollTo({ top: to, behavior }); }
async function go() {
  const t = full.is ? full : cards.get(mark), s = t?.session; if (!s) return;
  const r = await post({ verb: 'goto', host: s.host, row: s.row, name: t.widget.name }, 8000).catch(() => null); if (!r?.ok) say(r?.a.error || 'Ship of Tools does not answer');
}
const page = (way) => room.scrollBy({ top: way * room.clientHeight / 2, behavior: 'smooth' });
const DO = { 'widgets.next': () => step(1, 0), 'widgets.prev': () => step(-1, 0), 'widgets.down': () => step(0, 1), 'widgets.up': () => step(0, -1), 'widgets.open': () => { if (full.is) go(); else open(mark); }, 'view.page_down': () => page(1), 'view.page_up': () => page(-1) };
const KEYS = { 'widgets.next': ['ArrowRight'], 'widgets.prev': ['ArrowLeft'], 'widgets.down': ['ArrowDown'], 'widgets.up': ['ArrowUp'], 'widgets.open': ['Enter'], 'view.page_down': ['PageDown'], 'view.page_up': ['PageUp'] };
try { const told = JSON.parse(new URLSearchParams(location.search).get('bindings') || '{}'); for (const name of Object.keys(KEYS)) if (Array.isArray(told[name])) KEYS[name] = told[name]; } catch (_) { /* the keys as they come */ }
const spelled = (e) => { const letter = e.key.toLowerCase() !== e.key.toUpperCase() && [...e.key].length === 1, named = [...e.key].length > 1 || e.key === ' '; return (e.ctrlKey ? 'Ctrl+' : '') + (e.altKey ? 'Alt+' : '') + (e.shiftKey && (letter || named) ? 'Shift+' : '') + (e.metaKey ? 'Super+' : '') + (e.key === ' ' ? 'Space' : letter ? e.key.toLowerCase() : e.key); };
addEventListener('keydown', (e) => {
  if (e.target.closest?.('.ask') && ['Enter', 'Space'].includes(spelled(e))) { typing = false; full.fill(); return; }
  if (typing) { if (e.key !== 'Tab') e.preventDefault(); return; }
  const name = Object.keys(KEYS).find((n) => KEYS[n].includes(spelled(e))); if (!name) return; e.preventDefault(); if (!e.repeat || name !== 'widgets.open') DO[name]();
});
addEventListener('message', (e) => { const m = e.data; if (!full.frame || e.source !== full.frame.el.contentWindow || !m || typeof m !== 'object') return; if (m.press === true) full.bar?.rest(); if (typeof m.answer === 'string') full.answer(m.answer.slice(0, 4 * ANSWER)); });
// Every press here has the bar's Send wait anew, but the one on a Send that waits no more.
const pressed = (e) => { if (full.bar && !full.bar.open?.contains(e.target)) full.bar.rest(); }; addEventListener('pointerdown', (e) => { typing = false; pressed(e); take(); draw(); }, true); addEventListener('keydown', pressed, true);
// A page that takes the keys while its card is closed gives them back; not from within the event: Chrome ends its own change of the focus after it.
addEventListener('blur', () => setTimeout(() => { look(); if (full.is) full.fill(); else take(); })); addEventListener('focus', () => setTimeout(() => full.fill()));
room.addEventListener('scroll', () => pictures(), { passive: true });
new ResizeObserver(() => { draw(); reveal('instant'); full.bar?.rest(); }).observe(document.documentElement);

function told() {
  const [what, ...flags] = location.hash.slice(1).split('&'), [kind, id = ''] = what.split('='), had = `${view.kind} ${view.id}`, card = view.card, keys = view.keys;
  if (!['session', 'all', 'closed'].includes(kind)) return; view.kind = kind; try { view.id = decodeURIComponent(id); } catch (_) { view.id = ''; } view.keys = flags.includes('keys'); view.card = flags.includes('card');
  const shown = (flags.find((f) => f.startsWith('shown=')) || '').slice(6); try { view.shown = decodeURIComponent(shown); } catch (_) { view.shown = ''; }
  const back = flags.find((f) => f.startsWith('back=')) || '', another = had !== `${view.kind} ${view.id}`; if (another || keys && !view.keys) typing = false; if (another || card && !view.card) close();
  // two quick ones can come as one change of the address; a count that begins anew is one more
  if (back !== view.back) { const levels = back.slice(5) - view.back.slice(5) > 1 && view.back ? 2 : 1; view.back = back; if (!another) for (let i = 0; i < levels; i++) goBack(); }
  if (another) { markAt = 0; room.scrollTop = 0; draw(); reveal('instant'); poll(); } else draw();
}
addEventListener('hashchange', told); told();
window.WidgetsPage = { state: () => ({ view: { ...view }, groups: wanted().map((g) => [g.node ? g.name : 'No project', g.items.length]), cards: order.map((k) => ({ key: k, state: cards.get(k).state, form: cards.get(k).widget.form })), mark, open: full.is ? full.key : '', shown: full.shown, kept: full.key, frame: !!full.frame?.come, lost }), readable, stateOf, stopped, brief };
})();
