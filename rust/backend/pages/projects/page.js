// The projects page (index.html): the projects the shared record holds for the person, as cards, read and changed
// through the hub. The page's own
// address is the page channel (a POST to it reaches Ship of Tools, which holds the person's workspace); the hub link
// (link.js) keeps what the page remembers between reads, the view (view.js) decides what the person is
// shown and may do and what to send for an act, and the cards skin (cards.js) draws what the view answers.
// This file joins the three and holds no rule: every sentence about the state of the connection is the view's or the
// link's, and nothing here decides what a person may see or change. With no workspace joined, or no page channel, the view
// answers that it has no shared records, and nothing is drawn but that sentence.
// Read once a second while the page is shown (every 3 s until a read has answered, every 15 s while no workspace is
// there), not at all while it is hidden, giving the last revision read, so that an answer is short when nothing moved.
// The skin draws again only when what the view is given changed, so a read that holds nothing new moves nothing.
// The order of the projects comes from the hub where it answers (askTree): the verb `shared.projects` says which projects are at
// the person's top level, in what order, and which others the person sees, and the page gives what it holds to the view as
// page.tree, so that the cards and the window's tree show the same projects in the same order. A hub that does not answer it
// leaves the view to work the order out from the records; the person is never shown an error of this verb.
// The person's own top level (../tests/VIEW.md, "A person's top level") is kept in the shared record where the server keeps
// one; else in this browser's local storage, under one key. Where the browser gives the page no storage, the page says that
// the choice lasts until reload.
// In the window of Ship of Tools, beside its tree of projects, the page reads what to show from the FRAGMENT of its address, at
// load and at every change of it: #projects (the line of cards), #others (the line, scrolled to the projects below it),
// #sandbox (a page of the sessions placed on no project, with a cursor of its own on a session's row), #project=<id>/<id>/... (node ids, percent-encoded, from a top-level
// project down: one id and no &open marks that card on the line; &open shows that last node's own screen; more than one id
// and no &open shows the screen of the one before the last), #queue and #queue=<session> (the Queue alone, below). After the head come flags joined by &, in any order: open (read
// after project= only), goal=<id> and task=<id> (read with open only) and keys (after any head); a flag the page does not know is ignored. The page never sets its own
// fragment, and a fragment changes no record and sends nothing.
// goal=<id> and task=<id>, percent-encoded, name the goal or the task of that project the window's cursor is on: its card or its row is
// outlined and in sight (the layout's show({ item })). One that is empty or cannot be decoded is ignored by itself, and with both the
// task counts. While one is present the page leaves out the project screen's
// column of projects, does not take the keys by itself, and tells the window when its person moves (tellWindow).
// #queue shows the Queue alone over the whole page, with every question, and #queue=<session> with that session's: <session>,
// percent-encoded, is the row or the handle of its entry in the answer to `states`; an empty one means #queue. Everything else of the
// page is away and stays as it was, neither drawn nor moved, until the address has another head (WIN.under is the one before).
// The Queue alone waits for no record: it is there with no workspace joined, and before the first read has answered.
// The window says where the keys are with the flag keys, since a web view does not always tell a page that it was given the
// keys or lost them: while &keys is there the page shows its cursor (the layout's show({ keys: true })), and when it goes the
// cursor goes and what holds no typed text closes (show({ keys: false })). A change of &keys alone moves no screen and posts
// nothing. A key that reaches the page while &keys is absent is still taken, so that a person who clicks into a text box can
// type. Where the document does hear that it lost focus, the same things close then. Any other fragment, or none: the page
// is not beside the window's tree, and keeps its own column and keys.
// The window may tell its person's keys in the address, as bindings= (ProjectsKeys, in the cards skin's file). The page asks at its own
// address without them, and says in its title which places' keys it takes (sayScopes).
// The Queue (queue.js) and the sessions of each project come from the rows of the page's own channel, live
// every 3 s. No name is written in this file.
(() => {
'use strict';
const V = window.ProjectsView, L = window.ProjectsLink, K = window.ProjectsKeys;
const $ = (id) => document.getElementById(id);
const clone = (x) => JSON.parse(JSON.stringify(x));
const stage = $('cards-stage'), note = $('cards-note');
const KEY = 'projects-top';
const KEPT_RECORD = 'Your top level is kept in the shared record, and only you see it.';
// the browser's local storage, where it gives the page one; a sandboxed page has none, and asking throws
const store = (() => { try { const s = window.localStorage; s.getItem(KEY); return s; } catch (_) { return null; } })();
const KEPT_PAGE = store ? 'Your top level is kept in this browser.' : 'Your top level lasts until you reload.';

// ------------------------------------------------------------------------------------------------ the hub
async function post(body, ms) {
  const controller = new AbortController(), timer = setTimeout(() => controller.abort(), ms);
  try {
    const r = await fetch(K.address(), { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body), signal: controller.signal });
    let answer = null; try { answer = await r.json(); } catch (_) {}
    return { status: r.status, answer };
  } finally { clearTimeout(timer); }
}
const newId = () => [...crypto.getRandomValues(new Uint8Array(16))].map((b) => b.toString(16).padStart(2, '0')).join('');
const link = L.create({ post, newId });
const kept = (() => { try { const x = store && JSON.parse(store.getItem(KEY) || 'null'); return x && typeof x === 'object' && !Array.isArray(x) ? x : {}; } catch (_) { return {}; } })();
// T: what the page remembers of its own (the project in front, the list's question, the person's top level, the kinds and
// fields a server refused as unknown); SH: where the reading stands
const T = { at: '', mine: true, here: false, top: kept, notTaken: [] };
// TREE: the good answer of shared.projects the page holds (or null), the revision of the record it was last asked at, whether
// a request is out, and whether the hub said it does not know the verb (then it is not asked again until a reload)
const TREE = { held: null, at: undefined, busy: false, off: false };
const SH = { state: 'none', why: '', shown: false, gone: false, slow: false, first: false, busy: false, again: false, timer: 0, sig: '' };
const keep = () => { if (!store) return; try { if (Object.keys(T.top).length) store.setItem(KEY, JSON.stringify(T.top)); else store.removeItem(KEY); } catch (_) {} };

// the view's input: the hub's last answer (none while the page shows no shared records), what the link remembers, the state
// of the connection, the person's top level, the time; there is no map on this page
function input() {
  const o = Intl.DateTimeFormat().resolvedOptions();
  return { answer: SH.shown ? link.raw() : null, page: { ...link.page(), notTaken: T.notTaken, top: clone(T.top), ...(TREE.held ? { tree: TREE.held } : {}) },
    link: { readAt: link.readAt(), away: link.away(), state: SH.state, gone: SH.gone, slow: SH.slow }, time: { now: Date.now(), zone: o.timeZone, locale: o.locale }, map: null };
}
// the project in front: the one chosen, while the person may see it; else the first the projects' answer lists
function front(i) {
  const P = V.projects(i, { at: T.at }), ids = P.rows.map((r) => P.projects[r.id].at);
  if (!ids.includes(T.at)) T.at = ids[0] || '';
  return T.at;
}
// tops: each top-level project's own answer, for the cards; yours: the count of the person's open tasks in every project, which does
// not follow what the task list was last asked
function view() {
  const i = input(), at = front(i), P = V.projects(i, { at });
  return { projects: P, project: V.project(i, at), list: V.list(i, { at, here: T.here, mine: T.mine }), yours: V.list(i, { at }).open, everyone: at ? V.list(i, { at, here: true, mine: false }) : null,
    tops: Object.fromEntries(P.main.map((id) => [id, V.project(i, P.projects[id].at)])) };
}
const learn = () => { const D = V.digest(input()); if (D) T.notTaken = D.notTaken; };

// ------------------------------------------------------------------------------------------------ the layout
let skin = null, queue = null, START = null;   // queue: the Queue's drawer, once it is there
const back = () => $('cards-start');
const me = () => String(((SH.shown && link.raw()) || { me: {} }).me.member || '');
// A press of the pointer on something of the page is a click only if that element is still there at the release, and the first
// press into the page changes the address (&keys) between the two: a draw asked for meanwhile waits for the click. It waits
// PRESS_MS at most, since the release may never reach the page (the button let go outside it, the page hidden meanwhile).
const PRESS_MS = 1000, PRESS = { down: false, draw: false, frag: false, timer: 0 };
document.addEventListener('pointerdown', () => { clearTimeout(PRESS.timer); PRESS.down = true; PRESS.timer = setTimeout(released, PRESS_MS); }, true);
function released() {
  if (!PRESS.down) return;
  clearTimeout(PRESS.timer); PRESS.down = false;
  // after the click, which the browser makes in the same turn as the release
  setTimeout(() => { const { draw, frag } = PRESS; PRESS.draw = PRESS.frag = false; if (frag) fragmentChanged(); else if (draw) redraw(); }, 0);
}
for (const e of ['pointerup', 'pointercancel']) document.addEventListener(e, released, true);
function redraw() {
  if (PRESS.down) { PRESS.draw = true; return; }
  if (!SH.first || !skin || WIN.alone) return;   // under the Queue alone the layout stays as it was, and is drawn when it is back
  SESS = byProject(ROWS);
  // a fragment asks for what to show once the projects it names are read, and again when what it resolves to changes
  const want = WIN.on ? resolveWindow(WIN.frag) : null, fresh = !!want && JSON.stringify(want) !== WIN.sig;
  if (fresh) { WIN.sig = JSON.stringify(want); if (want.screen === 'project') T.at = want.at; else T.here = false; }
  const v = view(), top = v.projects.top || {};
  skin.draw(v);
  // what the fragment asks to show, and where the window says the keys are: each told to the layout when it changed
  // the Queue keeps the keys the window gives back while the focus is in it; the layout is given them when they leave it
  const keys = WIN.on ? !!WIN.frag.keys && (WIN.keys === true || !(queue && queue.holds)) : null, turned = keys !== WIN.keys;
  WIN.keys = keys;
  if (fresh || turned) skin.show({ ...(fresh ? { screen: want.screen, at: want.at, path: want.path, mark: want.mark, others: !!want.others, item: want.item || null } : keys && want && want.others ? { others: true } : {}), ...(turned || (fresh && keys !== null) ? { keys } : {}) });
  renderSandbox();
  // where the server keeps the person's top level the view offers the way back; else the page forgets its own list
  START = top.kept === 'record' ? top.start || null : null;
  back().hidden = top.kept === 'record' ? !START : !Array.isArray(T.top[me()]);
  const kept = note.querySelector('.cards-kept'); if (kept) kept.textContent = top.kept === 'record' ? KEPT_RECORD : KEPT_PAGE;
}
// draws when what the view is given changed since the last draw
function refresh() {
  learn();
  const i = input(), sig = JSON.stringify([SH.state, SH.slow, SH.gone, SH.first, i.answer, i.page, i.link.away]);
  if (sig !== SH.sig) { SH.sig = sig; redraw(); }
}
async function poll() {
  if (SH.busy) { SH.again = true; return; }
  clearTimeout(SH.timer); SH.timer = 0;
  if (document.hidden) return;
  SH.busy = true;
  // one read at a time (the link holds to it for the whole page); one slow to answer is said, and waited for
  const slow = setTimeout(() => { if (SH.shown) { SH.slow = true; refresh(); } }, 6000);
  let v; try { v = await link.read(); } catch (err) { v = { state: 'error', why: String((err && err.message) || err) }; }
  clearTimeout(slow); SH.slow = false; SH.busy = false;
  if (v.state === 'shared') { SH.state = 'shared'; SH.gone = false; SH.shown = true; }
  else {
    SH.why = v.why;
    if (v.state === 'none') { SH.gone = v.why === 'channel' && (SH.gone || SH.shown); SH.state = 'none'; SH.shown = false; } else SH.state = SH.shown ? 'error' : 'none';
  }
  SH.first = true; refresh(); askTree();
  if (SH.again) { SH.again = false; poll(); return; }
  if (!document.hidden) SH.timer = setTimeout(poll, SH.shown ? 1000 : v.state === 'none' ? 15000 : 3000);
}
// Asks the hub for its order of the projects once the first read of the record has answered, and again at each new revision of the
// record, with `after` the revision of the answer held. A full answer replaces what is held; `unchanged` keeps it; not joined, and
// any other refusal, keeps nothing and the next new revision asks again; a hub that is busy or slow (HTTP 5xx, no answer) says
// nothing of the order, so what is held stays and the next read of the record asks again; a hub that does not know the verb
// (HTTP 400, or an error that says so) is not asked again. Nothing of it is shown to the person.
async function askTree() {
  const raw = SH.shown ? link.raw() : null, rev = raw && raw.revision;
  if (TREE.off || TREE.busy || rev === undefined || rev === null || rev === TREE.at) return;
  TREE.busy = true; TREE.at = rev;
  let r = null; try { r = await post({ verb: 'shared.projects', ...(TREE.held ? { after: TREE.held.revision } : {}) }, 5000); } catch (_) {}
  TREE.busy = false;
  const a = r && r.answer && typeof r.answer === 'object' ? r.answer : null, before = JSON.stringify(TREE.held);
  if (a && a.ok === true && a.unchanged === true && TREE.held) { /* what is held is still the hub's order */ }
  else if (a && a.ok === true && Array.isArray(a.top)) TREE.held = a;
  else if (!r || r.status >= 500) { TREE.at = undefined; return; }
  else {
    TREE.held = null;
    if ((r && r.status === 400) || (a && /unknown/i.test(String(a.error || '')))) TREE.off = true;
  }
  if (JSON.stringify(TREE.held) !== before) refresh();
  askTree();   // a newer revision may have come while this one was out
}
document.addEventListener('visibilitychange', () => { clearTimeout(SH.timer); SH.timer = 0; if (!document.hidden) poll(); });

// ------------------------------------------------------------------------------------------------ an act
// Sends the changes in order. Answers whether each change was answered; a change that cannot be sent as it is throws before it
// goes, with the view's words.
async function sendAll(changes) {
  let known = true;
  for (const sets of changes) { const w = V.unsendable(input(), sets); if (w) throw new Error(w); known = !!(await link.send(sets)) && known; }
  return { known };
}
const host = {
  // the view answers the change to send, or why not; the link sends it; the view says what came of it
  async send(action, entered = {}) {
    const ids = Array.from({ length: 40 }, newId), c = V.change(input(), action, entered, ids);
    if (c.why !== undefined) return { ok: false, why: c.why, input: c.input };
    if (c.dismiss) { try { await link.dismiss(c.dismiss); refresh(); return { ok: true, known: true, sent: true }; } catch (err) { return { ok: false, error: err.message }; } }
    let r;
    try { r = c.changes.length ? await sendAll(c.changes) : { known: true }; }
    catch (err) { refresh(); return { ok: false, error: err.message, words: V.said(input(), action, entered, { error: err.message }) }; }
    if (c.page && c.page.top) { T.top = clone(c.page.top); keep(); }   // what the view's answer says the page is to remember
    const words = V.said(input(), action, entered, { known: r.known });
    refresh(); poll();   // the change is drawn at once, laid over the records, and read again
    return { ok: true, known: r.known, sent: c.changes.length > 0, made: ids[0], words };
  },
  ask(q) { if ('mine' in q) T.mine = q.mine; if ('here' in q) T.here = !!q.here; redraw(); },
  open(at) { T.at = String(at || ''); redraw(); const id = nodeOf(T.at); if (id) tellWindow(id, true); },
  toast(words) { say(words); },
};
const said = document.createElement('p'); said.id = 'cards-said'; said.className = 'lq-said'; said.setAttribute('role', 'status'); said.hidden = true; document.body.appendChild(said);
let saidT = 0;
function say(words) { said.textContent = words || ''; said.hidden = !words; clearTimeout(saidT); if (words) saidT = setTimeout(() => { said.hidden = true; }, 6000); }

// ------------------------------------------------------------------------------------------------ sessions, from the Queue's rows
// A session shows on the project it names, where its row names one (project: { workspace, node }, which Ship of Tools gives a
// session that belongs to a project) and that project is one the person sees in the workspace this page reads. A row that
// names none, or names a project the person does not see here (another workspace's, or a node not in the record), shows on
// each project whose name is its repository's name. Both are worked out at each draw, so that a project read in after the
// rows takes its sessions. A session's widget comes on its row; a change of a widget alone draws that widget again in place,
// so a series that grows every few seconds moves nothing else.
const ORDER = { blocked: 0, working: 1, waiting: 2, idle: 3, done: 4 };
let ROWS = [], SESS = new Map(), sessSig = '', widgetSig = '';
const namedOf = (x) => (x.project && typeof x.project === 'object' ? `${x.project.workspace || ''}/${x.project.node || ''}` : '');
const rowSig = (rows) => rows.map((x) => `${x.handle}:${x.state}:${x.repo}:${namedOf(x)}:${String(x.summary || '').split('\n')[0]}`).sort().join('|');
function byProject(rows) {
  const seen = V.projects(input(), { at: T.at }).projects, ws = String(((SH.shown && link.raw()) || {}).workspace || ''), names = new Map();
  for (const p of Object.values(seen)) { const k = String(p.name).toLowerCase(); if (!names.has(k)) names.set(k, []); names.get(k).push(p.id); }
  const named = (x) => {
    const p = x.project && typeof x.project === 'object' ? x.project : null, node = p ? String(p.node || '') : '';
    return p && ws && String(p.workspace || '') === ws && node && Object.prototype.hasOwnProperty.call(seen, node) ? [node] : null;
  };
  const out = new Map();
  for (const x of rows) {
    if (!x.handle) continue;
    for (const id of named(x) || names.get(String(x.repo || '').toLowerCase()) || []) {
      if (!out.has(id)) out.set(id, []);
      out.get(id).push({ name: x.handle, state: x.state || 'idle', line: String(x.summary || '').split('\n')[0], ...(x.widget && typeof x.widget === 'object' ? { widget: x.widget } : {}) });
    }
  }
  for (const list of out.values()) list.sort((a, b) => (ORDER[a.state] ?? 5) - (ORDER[b.state] ?? 5) || a.name.localeCompare(b.name));
  return out;
}
function widgetsFrom(rows) {
  const sig = JSON.stringify(rows.map((x) => [x.handle, x.widget || null]).sort());
  if (sig === widgetSig) return; widgetSig = sig;
  const html = (window.ProjectsSkins.cards || {}).widgetHtml; if (!html) return;
  for (const x of rows) {
    const w = x.widget && typeof x.widget === 'object' ? x.widget : null;
    for (const list of SESS.values()) for (const s of list) if (s.name === x.handle) { if (w) s.widget = w; else delete s.widget; }
    for (const li of document.querySelectorAll('[data-session]')) {
      if (li.dataset.session !== x.handle) continue;
      const old = li.querySelector('.cd-wg'), now = w ? html({ name: x.handle, widget: w }) : '';
      if (old) old.outerHTML = now; else if (now) li.insertAdjacentHTML('beforeend', now);
    }
  }
}
function sessionsFrom(rows) {
  ROWS = rows;
  const sig = rowSig(rows);
  if (sig === sessSig) { widgetsFrom(rows); return; }
  widgetSig = JSON.stringify(rows.map((x) => [x.handle, x.widget || null]).sort());
  sessSig = sig;
  redraw();
}
host.sessions = (id) => SESS.get(id) || [];
// ------------------------------------------------------------------------------------------------ the window of Ship of Tools
const WIN = { frag: null, on: false, sig: '', mode: false, keys: null, alone: false, under: null };   // alone: the Queue alone; under: the last head that was not its
const LINE = { screen: 'line', at: '', mark: '' };
function parseFragment() {
  const [head, ...flags] = location.hash.replace(/^#/, '').split('&'), keys = flags.includes('keys');
  if (head === 'projects' || head === 'others' || head === 'sandbox') return { kind: head, keys };
  if (head === 'queue') return { kind: 'queue', session: '', keys };
  if (head.startsWith('queue=')) { try { return { kind: 'queue', session: decodeURIComponent(head.slice('queue='.length)), keys }; } catch (_) { return null; } }
  if (!head.startsWith('project=')) return null;
  let ids; try { ids = head.slice('project='.length).split('/').map(decodeURIComponent); } catch (_) { return null; }
  const open = flags.includes('open');
  const id = (name) => flags.filter((x) => x.startsWith(name)).map((x) => { try { return decodeURIComponent(x.slice(name.length)); } catch (_) { return ''; } }).find(Boolean);
  const task = open && id('task='), goal = open && id('goal=');
  return ids.length && ids.every(Boolean) ? { kind: 'project', ids, open, item: task ? { task } : goal ? { goal } : null, keys } : null;
}
// what the skin is to show for a fragment, from the projects the person may see: an id they cannot see shows the line, nothing marked
function resolveWindow(f) {
  if (f.kind === 'others') return { ...LINE, others: true };
  if (f.kind !== 'project') return LINE;
  const seen = V.projects(input(), { at: T.at }).projects, one = (id) => (Object.prototype.hasOwnProperty.call(seen, id) ? seen[id] : null);
  const shown = f.open ? f.ids.at(-1) : f.ids.length > 1 ? f.ids.at(-2) : '';
  if (shown) { const p = one(shown); return p ? { screen: 'project', at: p.at, mark: '', path: f.ids.slice(0, f.open ? undefined : -1).map(one).filter(Boolean).map((x) => x.at), item: f.item } : LINE; }
  return { ...LINE, mark: one(f.ids[0]) ? f.ids[0] : '' };
}
// The one message to the window: its person moved (the keys to another project's card or name on the line, into a project, or
// back to the line, where an empty node is the line itself). The body is kept here, in one place. An answer, a refusal or a
// failure of it is of no matter to the page.
function tellWindow(node, open) {
  if (!WIN.on) return;
  post({ verb: 'select', node, open: !!open }, 5000).catch(() => {});
}
host.select = (id, open) => tellWindow(id, open);
const nodeOf = (at) => (Object.values(V.projects(input(), { at: T.at }).projects).find((p) => p.at === at) || {}).id || '';
// the sessions the page placed on no project, on a page of their own in place of the layout
const sandbox = (() => { const e = document.createElement('div'); e.id = 'cards-sandbox'; e.className = 'cd cd-sbx'; e.dataset.screen = 'sandbox'; e.hidden = true; document.body.appendChild(e); return e; })();
function renderSandbox() {
  if (sandbox.hidden) return;
  const html = window.ProjectsSkins.cards.sessionsHtml, placed = new Set([...SESS.values()].flat().map((s) => s.name));
  const list = ROWS.filter((x) => x.handle && !placed.has(x.handle)).map((x) => ({ name: x.handle, state: x.state || 'idle', line: String(x.summary || '').split('\n')[0], ...(x.widget && typeof x.widget === 'object' ? { widget: x.widget } : {}) }))
    .sort((a, b) => (ORDER[a.state] ?? 5) - (ORDER[b.state] ?? 5) || a.name.localeCompare(b.name));
  sandbox.innerHTML = '<div class="cd-stage"><div class="cd-scroll"><div class="cd-pad cd-lhead"><div class="cd-lh"><h2>Sandbox</h2></div><p class="cd-lw">Sessions that belong to no project.</p></div>'
    + `<div class="cd-line"><div class="cd-slot"><article class="cd-card">${list.length ? html(list) : '<p class="cd-small">None at the moment.</p>'}</article></div></div></div></div>`;
  sandboxKeys();
}
sandbox.addEventListener('click', (e) => { const li = e.target.closest('[data-session]'); if (li) host.enter(li.dataset.session); });
// The Sandbox page's cursor is the session row the keys are on, kept by its session's name across a draw. While the window says
// the keys are in the page (&keys) it is on a row: the one it was on, else the first; when the keys go, the row lets go. Up, Down,
// Home and End move it, and Enter, or the key into a session as on a card, goes into that session.
const SB = { at: '' };
const sandboxRows = () => [...sandbox.querySelectorAll('[data-session]')];
function sandboxKeys() {
  if (sandbox.hidden) return;
  const rows = sandboxRows(), held = rows.find((r) => r === document.activeElement) || null;
  if (WIN.keys) { const to = rows.find((r) => r.dataset.session === SB.at) || rows[0] || null; if (to) { SB.at = to.dataset.session; if (to !== held) to.focus(); } }
  else if (held) held.blur();
}
document.addEventListener('keydown', (e) => {
  const t = e.target;
  if (sandbox.hidden || e.defaultPrevented || (t !== document.body && t !== document.documentElement && !sandbox.contains(t))) return;
  const rows = sandboxRows(), i = rows.indexOf(document.activeElement), k = e.key;
  if (!rows.length) return;
  const chord = e.ctrlKey || e.metaKey || e.altKey || e.shiftKey;
  if (k === 'Enter' && !chord || K.is('projects.chat', e)) { if (i >= 0) { e.preventDefault(); if (!e.repeat) host.enter(rows[i].dataset.session); } return; }
  if (chord) return;
  const to = k === 'ArrowDown' ? Math.min(rows.length - 1, i + 1) : k === 'ArrowUp' ? Math.max(0, i - 1) : k === 'Home' ? 0 : k === 'End' ? rows.length - 1 : -1;
  if (to < 0) return;
  e.preventDefault(); SB.at = rows[to].dataset.session; rows[to].focus();
});
function fragmentChanged() {
  if (PRESS.down) { PRESS.frag = true; return; }
  // told where the keys are and nothing else: what the page shows stays, a move of the person's not yet answered included
  const row = (f) => JSON.stringify({ ...f, keys: false }), had = !!WIN.frag && WIN.frag.keys;
  WIN.frag = parseFragment(); WIN.on = !!WIN.frag; WIN.alone = WIN.on && WIN.frag.kind === 'queue';
  if (WIN.alone) { if (WIN.keys) { WIN.keys = false; skin.show({ keys: false }); } }   // the layout under the Queue has no keys
  else {
    if (!WIN.frag || !WIN.under || row(WIN.under) !== row(WIN.frag)) {
      WIN.sig = '';
      // a decision page would lie over what the window asks for, and the keys that come with it or after it are for that
      if (queue) { queue.shutPage(); if (WIN.on && !had) queue.letGo(); }
    }
    WIN.under = WIN.frag;
    if (WIN.mode !== WIN.on) { WIN.mode = WIN.on; skin.show({ column: !WIN.on, takeKeys: !WIN.on, ...(WIN.on ? {} : { mark: '', item: null }) }); }
  }
  const sb = !!WIN.frag && WIN.frag.kind === 'sandbox';
  if (!sb && sandbox.contains(document.activeElement)) document.activeElement.blur();   // a row of a page no longer shown holds no keys
  stage.hidden = sb || WIN.alone; sandbox.hidden = !sb; note.hidden = WIN.alone;
  tellQueue();
  if (queue) queue.sayKeys(); else sayScopes();
  renderSandbox();
  if (SH.first) redraw();
}
// Where the window told its keys, the title names the places whose keys the page takes at the moment, for the window to leave to it:
// ' (keys: ' with overview, unless the Queue is alone, then the Queue's own (queue, queue.page) while the keys are in it, and ')'; with the
// keys elsewhere, nothing. Without a table the Queue says in it which arrows it takes, as ever.
const TITLE = document.title;
let inQueue = [];
function sayScopes(of = inQueue) {
  inQueue = of; if (!K.told) return;
  const on = !WIN.on || WIN.frag.keys ? [...(WIN.alone ? [] : ['overview']), ...of] : [], t = TITLE + (on.length ? ` (keys: ${on.join(' ')})` : '');
  if (document.title !== t) document.title = t;
}
const tellQueue = () => { if (queue) queue.alone(WIN.alone ? WIN.frag.session : null, WIN.on && WIN.frag.keys); };
window.addEventListener('hashchange', fragmentChanged);
window.addEventListener('blur', () => { if (WIN.on && !WIN.alone) skin.blurred(); });
host.enter = (name) => {
  if (!name) { say('No session of this project is in Ship of Tools.'); return; }
  const WQ = window.WaitingQueue; if (!WQ) { say('Ship of Tools is not connected to this page.'); return; }
  say('Opening ' + name + ' in Ship of Tools');
  WQ.channel('goto', name).catch((err) => say('Ship of Tools did not open ' + name + ': ' + ((err && err.message) || 'no answer')));
};
// ------------------------------------------------------------------------------------------------ start
note.innerHTML = '<p>The projects the shared record holds for you.</p>'
  + `<p class="cards-kept">${KEPT_PAGE}</p>`
  + '<button type="button" id="cards-start" hidden>Back to the starting top level</button>';
note.hidden = false;
back().addEventListener('click', () => { if (START) host.send(START).then((r) => { if (r && r.words) say(r.words); }); else if (me()) { delete T.top[me()]; keep(); redraw(); } });
skin = window.ProjectsSkins.cards.create(stage, host);
fragmentChanged();
window.ProjectsPage = { state: () => ({ at: T.at, mine: T.mine, here: T.here, top: clone(T.top), shown: SH.shown, connection: SH.state, why: SH.why, gone: SH.gone, drawn: SH.first, stored: !!store, screen: skin.screen, inWindow: WIN.on }), view, host, skin, poll };
const LQ = window.ProjectsQueue;
window.ProjectsPage.queue = !LQ ? Promise.resolve(null) : LQ.mount({ frame: document.body, root: stage, shown: () => (stage.hidden ? sandbox : stage), skin, host, redraw, onRows: (rows) => sessionsFrom(rows), projects: () => view().projects, keys: () => !WIN.on || !!WIN.frag.keys, scopes: K.told ? sayScopes : null, inWindow: () => WIN.on, onLeft: () => { if (WIN.on && WIN.frag.keys && !WIN.keys) redraw(); },
  // the person's name as the record has it, for a question that begins with it; '' until the record is read
  person: () => String(((SH.shown && link.raw()) || { me: {} }).me.name || ''),
  title: 'Ship of Tools has not answered yet',
  source: (live, missed, gone) => (gone ? 'Ship of Tools does not answer at this address.' : !live ? 'Ship of Tools has not answered yet.' : missed > 1 ? 'Ship of Tools is slow to answer; retrying.' : '') });
window.ProjectsPage.queue.then((q) => { queue = q; tellQueue(); });
poll();
})();
