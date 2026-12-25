// The view: what one person is shown of the shared records and which actions they may take, as plain data, and
// for a named action and what the person entered, the change to send or the plain sentence why not. It holds every rule
// of what a person sees and may do, and nothing that draws: no document, no element, no HTML, no
// style name, no window, no network. It runs in a page (window.ProjectsView) and under node (module.exports) alike, and
// what it answers can be written to a JSON file and read back unchanged. What a view holds, and each action's name and
// inputs, are said in plain words in ../tests/VIEW.md; the worked cases that hold it to its rules are in ../tests/cases/.
//
// Its input, the same for every question:
//   answer   the hub's last whole answer to shared.read (records, names, me, settable, waiting, conflicts, refused,
//            workspace, connected, connection_changed_at, revision), or null while the page shows no shared records
//   page     what the page remembers: local (changes it sent that no answer holds yet: { sets, revision, unknown }),
//            lost (changes found not kept: { key, sets }), dismissed (refused changes the person dismissed: ids),
//            notTaken (kinds and fields a server refused as unknown: 'goal', 'pointer.state', 'task.ready', ...)
//   link     how talking to the hub stands: state ('shared', 'none' or 'error'), gone (the page's address ended), slow (a
//            read has gone unanswered for 6 s), away (the last read reached nothing), readAt (ms)
//   time     now (ms), zone (an IANA time zone, such as Europe/Paris), locale (such as en-US)
//   map      a list of folders and repositories a page may have of its own, which projects are tied to by their places:
//            word (what an entry is called), entries ([{ id, name, pointers, tasks }]), person ({ login, name }), people
//            ([{ login, name }]). The page beside this file has none and gives null; the worked cases give one, so that a
//            project can be asked for by a name
// The records' shape is the shared record's protocol's, revision 9.
(function (root) {
'use strict';
const SYSTEM = 'the shared workspace';
const LEVEL = { see: 1, change: 2, manage: 3 };
const KNOWN_STATE = { open: 1, ready: 1, done: 1 };
const PRIVATE_WORDS = `Only you see these in ${SYSTEM}; whoever administers the server's computer could read them, as with files in your home folder.`;
const GONE = "This page's address has ended, because Ship of Tools was started again, so the page no longer reads or changes the shared tasks. It comes back by itself when the window is connected to Ship of Tools again.";
const NO_NAME = 'A project with no name';
// What ready to check means and who checks, said here and nowhere else: a task whose work exists is ready to check, with
// the place of its result; the person it is given to checks the result and says done, which means they checked it and
// stand behind it.
const READY_WORDS = 'A task is ready to check when its work is done and the place of its result is named. The person the task is given to checks the result and marks the task done; done means they checked it and stand behind it.';
const LEFT_WORDS = 'Tasks left are all those not yet done, the tasks ready to check among them: each is ready to check, taken with no result yet, or not yet taken.';
const EACH_OTHER_WORDS = 'Two projects may depend on each other, when each needs something from the other; both links are meant.';
const EXACT = 1e6;
const same = (x, y) => JSON.stringify(x ?? null) === JSON.stringify(y ?? null);
const blank = (v) => (v === '' || v == null ? null : v);
const byWords = (a, b) => (a.toLowerCase() < b.toLowerCase() ? -1 : 1);
// What was made by one change is in order by title, as the hub orders it: the title as it shows it (a control character as a space, past
// 100 characters cut to 99 and a mark), without regard to case, then as written, character by character in Unicode's own order; then by id.
const byPosition = (x, y) => (x < y ? -1 : x > y ? 1 : 0);
const byText = (x, y) => { const a = [...x], b = [...y], i = a.findIndex((c, k) => c !== b[k]); return i < 0 ? a.length - b.length : i < b.length ? a[i].codePointAt(0) - b[i].codePointAt(0) : 1; };
const shortTitle = (x) => { const c = [...x.title.replace(/\p{Cc}/gu, ' ')]; return c.length > 100 ? c.slice(0, 99).join('') + '\u2026' : c.join(''); };
const byTitle = (x, y) => { const a = shortTitle(x), b = shortTitle(y); return byText(a.toLowerCase(), b.toLowerCase()) || byText(a, b) || byText(x.id, y.id); };

// ------------------------------------------------------------------------------------------------ time, in words
// Days and clock times in the person's own zone and locale, as the page has always shown them.
const pad = (n, k = 2) => String(n).padStart(k, '0');
// a YYYY-MM-DD day as [y, m, d], or null
const dayParts = (iso) => { const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso || ''); return m ? [+m[1], +m[2], +m[3]] : null; };
// the day a moment falls on in the zone, as YYYY-MM-DD
function dayIn(ms, zone) {
  const p = new Intl.DateTimeFormat('en-US', { timeZone: zone || undefined, year: 'numeric', month: '2-digit', day: '2-digit' }).formatToParts(new Date(ms));
  const g = (t) => (p.find((x) => x.type === t) || {}).value;
  return `${g('year')}-${g('month')}-${g('day')}`;
}
// "Dec 17", or "Dec 17, 2025" in another year than now's
function dayWords(parts, time) {
  const [y, m, d] = parts, thisYear = +dayIn(time.now, time.zone).slice(0, 4), at = new Date(Date.UTC(y, m - 1, d, 12));
  return at.toLocaleDateString('en-US', y === thisYear ? { month: 'short', day: 'numeric', timeZone: 'UTC' } : { month: 'short', day: 'numeric', year: 'numeric', timeZone: 'UTC' });
}
const clock = (ms, time) => { const d = new Date(ms); return isNaN(d) ? '?' : d.toLocaleTimeString(time.locale || undefined, { hour: 'numeric', minute: '2-digit', timeZone: time.zone || undefined }); };
const secondsOk = (t) => Number.isFinite(t) && t > 0;

// ------------------------------------------------------------------------------------------------ the records, digested
// The hub's answer with the changes waiting in Ship of Tools (those the server has answered, which its copy of the
// records does not hold yet, among them) and the page's own not yet in an answer laid over it: each
// project (node) with the places it points at, rights, names, tasks, goals in their order, notes, conflicts, and the
// refused changes the person has not dismissed. This is what the page's SharedRecords.current() gives; it holds Maps and
// is not itself an answer of the view.
// What revisions 8 and 9 added to those before: whole kinds (goal and note, revision 8; link, revision 9), fields of older
// kinds, and the task state ready.
const NEW_KINDS = ['goal', 'note', 'link'], NEW_FIELDS = { pointer: ['state', 'path'], task: ['goal', 'done_when', 'by_person', 'result'], node: ['top_level'] };
const isNew = (kind, field) => NEW_KINDS.includes(kind) || (NEW_FIELDS[kind] || []).includes(field);
const setIsNew = (s) => isNew(s.kind, s.field) || (s.kind === 'task' && s.field === 'state' && s.value === 'ready');
const newKey = (s) => (NEW_KINDS.includes(s.kind) ? s.kind : s.kind === 'task' && s.field === 'state' ? 'task.ready' : s.kind + '.' + s.field);
// A refusal because the server does not know a kind, a field or a value. A server older than revision 9, behind a hub whose
// answer says it takes the field, refuses a change that set something newer than the server knows as bad_request, and says
// in words which thing it does not know. Only those words teach: any other bad_request (a revision 9 server refusing a link,
// say) is a refusal like any other, said in the server's words, and turns nothing off. What is learned is what the words
// name and nothing else in the change. This reads the sentences of servers of revisions 7 to 9, which will not change; a
// server that one day gives a signal in place of words is read here and nowhere else. A hub is not learned from: its answer
// says what it takes (settable).
function unknownNamed(words) {
  const w = String(words || '').trim();
  let m = /^This server knows no kind of record called "([^"]+)"\.$/.exec(w);
  if (m) return { kind: m[1] };
  m = /^An? (\w+) has no field "([^"]+)"\.$/.exec(w);
  if (m) return { kind: m[1].toLowerCase(), field: m[2] };
  m = /^This is not a value for (\w+) of an? (\w+)\.$/.exec(w);
  if (m) return { kind: m[2].toLowerCase(), field: m[1], value: true };
  return null;
}
// the sets of the change that the words name, when they name something newer than revision 7
function namedSets(x) {
  const n = unknownNamed(x.words);
  if (!n || String(x.code || '') !== 'bad_request') return [];
  return (x.sets || []).filter((s) => s.kind === n.kind && (n.value ? s.field === n.field && s.kind === 'task' && s.field === 'state' && s.value === 'ready'
    : n.field === undefined ? NEW_KINDS.includes(s.kind) : s.field === n.field && (NEW_FIELDS[s.kind] || []).includes(s.field)));
}
function notTakenBy(x, learned) {
  const named = namedSets(x);
  for (const s of named) learned.add(newKey(s));
  return named.length ? newKey(named[0]) : '';
}
function digest(input) {
  const a = input && input.answer; if (!a) return null;
  const P = input.page || {}, local = P.local || [], dismissed = new Set(P.dismissed || []), notTaken = new Set(P.notTaken || []);
  const me = String((a.me && a.me.member) || ''), recs = new Map(), key = (k, id) => k + ':' + id;
  for (const x of a.records || []) recs.set(key(x.kind, x.id), { kind: x.kind, id: x.id, fields: { ...(x.fields || {}) }, made: x.made || {}, changed: x.changed || {}, waiting: new Set() });
  // kept: the set is of a change the server has answered (answered: true in the hub's waiting list, Ship of Tools 0.7.7
  // on), which the hub's copy of the records does not hold yet. Its value is laid over the records like any other; it is
  // in the shared workspace, so it carries no mark of waiting and a record it makes is not new. unread: the record is
  // in no read yet, whoever holds it
  // laid: which of these changes was the last to set something of the record, counted from 1, the oldest first; 0 for none
  let nth = 0;
  const touched = new Set(), lay = (s, kept) => {
    let r = recs.get(key(s.kind, s.id));
    if (!r) { r = { kind: s.kind, id: s.id, fields: {}, made: { by: me, for: me }, changed: {}, waiting: new Set(), fresh: !kept, unread: true }; recs.set(key(s.kind, s.id), r); }
    if (s.value === null || s.value === undefined) delete r.fields[s.field]; else r.fields[s.field] = s.value;
    if (!kept) r.waiting.add(s.field);
    r.laid = nth;
    touched.add([s.kind, s.id, s.field].join('|'));
  };
  for (const c of a.waiting || []) { nth++; for (const s of c.sets || []) lay(s, c.answered === true); }
  for (const l of local) { nth++; for (const s of l.sets) lay(s, false); }
  const of = (k) => [...recs.values()].filter((r) => r.kind === k);
  const names = new Map(Object.entries(a.names || {}).map(([id, n]) => [id, String(n)]));
  for (const m of of('member')) if (!names.has(m.id) && m.fields.name) names.set(m.id, String(m.fields.name));
  if (me && a.me.name) names.set(me, String(a.me.name));
  // a conflict whose field has a newer change waiting has been answered by its maker
  const conflicts = (a.conflicts || []).filter((c) => !touched.has([c.kind, c.id, c.field].join('|')))
    .map((c) => ({ key: [c.change_id, c.kind, c.id, c.field].join('|'), kind: c.kind, id: c.id, field: c.field, mine: c.mine ?? null, theirs: c.stored ?? null }));
  // made: the position of the change that made it (one not yet on the workspace, after every other)
  const madeAt = (r) => (Number.isFinite(r.made.position) && r.made.position > 0 ? r.made.position : Infinity);
  const nodes = new Map(of('node').filter((n) => n.fields.state !== 'retired').map((n) => [n.id, { id: n.id, type: String(n.fields.type || ''), name: String(n.fields.name || ''), member: String(n.fields.member || ''),
    topLevel: Array.isArray(n.fields.top_level) ? n.fields.top_level.map(String) : null, made: madeAt(n), waiting: [...n.waiting], fresh: !!n.fresh, unread: !!n.unread, pointers: [] }]));
  for (const p of of('pointer')) {
    const n = nodes.get(p.fields.node);
    if (n) n.pointers.push({ id: p.id, kind: String(p.fields.type || ''), address: String(p.fields.address || ''), role: String(p.fields.role || ''),
      path: String(p.fields.path || ''), state: String(p.fields.state || 'active'), stateField: p.fields.state == null ? null : String(p.fields.state),
      made: madeAt(p), waiting: [...p.waiting], fresh: !!p.fresh, conflicts: conflicts.filter((c) => c.kind === 'pointer' && c.id === p.id) });
  }
  for (const n of nodes.values()) n.pointers.sort((x, y) => x.made - y.made || (x.id < y.id ? -1 : 1));
  const rights = new Map();   // node -> member -> level
  for (const r of of('right')) { const m = rights.get(r.fields.node) || new Map(); m.set(String(r.fields.holder || ''), String(r.fields.level || '')); rights.set(r.fields.node, m); }
  // a project this person made that no read holds yet: theirs to manage, as the server makes it
  for (const n of nodes.values()) if (n.unread && me && !(rights.get(n.id) || new Map()).has(me)) rights.set(n.id, new Map([...(rights.get(n.id) || []), [me, 'manage']]));
  const at = (t) => (secondsOk(t) ? t : 0);
  const tasks = of('task').filter((t) => nodes.has(t.fields.node)).map((t) => ({
    id: t.id, node: String(t.fields.node), title: String(t.fields.title || ''),
    state: String(t.fields.state || 'open'), assignee: String(t.fields.assignee || ''), date: String(t.fields.date || ''),
    goal: String(t.fields.goal || ''), doneWhen: String(t.fields.done_when || ''), byPerson: t.fields.by_person === true, result: String(t.fields.result || ''),
    // changed: the position of its last change on the workspace; laid: that of one not there yet among those (above)
    made: madeAt(t), changed: t.changed.position || 0, laid: t.laid || 0, maker: String((t.made && (t.made.for || t.made.by)) || ''),
    // the record's last change: when a done task was marked done, unless it changed again since
    doneAt: at(t.changed && t.changed.at) ? new Date(t.changed.at * 1000).toISOString() : '',
    waiting: [...t.waiting], fresh: !!t.fresh, conflicts: conflicts.filter((c) => c.kind === 'task' && c.id === t.id),
  }));
  // a node's goals, listed by order, smallest first, then those with none by when they were made (the protocol), then by title
  const goals = of('goal').filter((g) => nodes.has(g.fields.node)).map((g) => ({
    id: g.id, node: String(g.fields.node), title: String(g.fields.title || ''), metWhen: String(g.fields.met_when || ''),
    order: Number.isFinite(g.fields.order) ? g.fields.order : null, state: String(g.fields.state || 'open'), made: madeAt(g),
    waiting: [...g.waiting], fresh: !!g.fresh, conflicts: conflicts.filter((c) => c.kind === 'goal' && c.id === g.id),
  })).sort((x, y) => (x.order !== null && y.order !== null ? x.order - y.order : x.order !== null ? -1 : y.order !== null ? 1 : 0) || byPosition(x.made, y.made) || byTitle(x, y));
  // a note: its writer (whoever made it) and when; one whose text was taken back (null) is not listed
  const notes = of('note').filter((x) => nodes.has(x.fields.node) && typeof x.fields.text === 'string' && x.fields.text !== '').map((x) => ({
    id: x.id, node: String(x.fields.node), on: String(x.fields.on || ''), text: x.fields.text, writer: String((x.made && (x.made.for || x.made.by)) || me),
    at: at(x.made && (x.made.at || x.made.made_at)) * 1000 || 0, made: madeAt(x), waiting: [...x.waiting], fresh: !!x.fresh, conflicts: conflicts.filter((c) => c.kind === 'note' && c.id === x.id),
  })).sort((x, y) => x.made - y.made || (x.id < y.id ? -1 : 1));
  // a link between two nodes (revision 9, section 6): the node it starts at (node: the part, or the node that depends), the
  // node it ends at (to: a node, or the workspace's own), its kind (type), and whether it has ended. A record that lacks
  // any of the three, or starts and ends at one node, is not read as a link. linksAll holds every link, an ended one
  // too, for words and for the value a change expects; links holds those that have not ended. A link with an end the
  // person may not see is kept here and dropped where it is shown.
  const linksAll = of('link').filter((l) => l.fields.node && l.fields.to && l.fields.type && l.fields.node !== l.fields.to)
    .map((l) => ({ id: l.id, from: String(l.fields.node), to: String(l.fields.to), kind: String(l.fields.type), stateField: l.fields.state == null ? null : String(l.fields.state),
      ended: String(l.fields.state || 'active') === 'ended', made: madeAt(l) }))
    .sort((x, y) => x.made - y.made || (x.id < y.id ? -1 : 1));
  const links = linksAll.filter((l) => !l.ended);
  const ws = String(a.workspace || ''), wsNode = recs.get(key('node', ws)), link = input.link || {};
  const refused = [...(a.refused || []).filter((x) => !dismissed.has(x.change_id)).map((x) => ({ key: String(x.change_id), code: String(x.code || ''), words: String(x.words || ''), sets: x.sets || [],
    notTaken: notTakenBy(x, notTaken) })), ...(P.lost || []).map((x) => ({ key: x.key, code: 'not_kept', words: '', sets: x.sets, notTaken: '' }))];
  return { state: 'shared', me, myName: names.get(me) || '', workspace: { id: ws, name: String((wsNode && wsNode.fields.name) || '') },
    settable: a.settable && typeof a.settable === 'object' && !Array.isArray(a.settable) ? a.settable : null, goals, notes, links, linksAll,
    connected: a.connected !== false, connectionAt: secondsOk(a.connection_changed_at) ? a.connection_changed_at * 1000 : 0, readAt: link.readAt || 0,
    revision: a.revision, nodes, names, rights, tasks, conflicts, waiting: (a.waiting || []).filter((c) => c.answered !== true).length + local.length,
    unknown: local.filter((l) => l.unknown).map((l) => ({ sets: l.sets })), refused, notTaken: [...notTaken].sort() };
}

// ------------------------------------------------------------------------------------------------ rights, and what a hub takes
const levelOn = (D, node) => { const m = D && D.rights.get(node); return m ? LEVEL[m.get(D.me)] || 0 : 0; };
const canChange = (D, node) => levelOn(D, node) >= LEVEL.change;
// who may make a project: a member who holds change on the workspace's own node
const canMake = (D) => !!D && !!D.workspace.id && canChange(D, D.workspace.id);
// who may hold a task of this node: the members who may change it
const assignable = (D, node) => [...((D && D.rights.get(node)) || new Map())].filter(([, l]) => (LEVEL[l] || 0) >= LEVEL.change).map(([id]) => id);
const nameIn = (D, id) => (D && D.names.get(id)) || '';
const takes = (D, kind, field) => !D.notTaken.includes(kind) && !D.notTaken.includes(kind + '.' + field);
// Whether the page offers a control that sets this field: where the hub's settable names it (and no server refused it as
// unknown); with no settable (a hub before revision 8), only what is older than revision 8, so no links. The task state ready is asked
// for as offers(D, 'task', 'ready'); it sets the task's result too, so a server that does not keep a result is not offered it.
function offers(D, kind, field) {
  if (!D) return false;
  const ready = kind === 'task' && field === 'ready', f = ready ? 'state' : field;
  if (!D.settable) return !(ready || isNew(kind, f));
  return (D.settable[kind] || []).includes(f) && takes(D, kind, ready ? 'ready' : f) && (!ready || ((D.settable.task || []).includes('result') && takes(D, 'task', 'result')));
}

// ------------------------------------------------------------------------------------------------ addresses
// Where a project's content is. Each type of place has one form of address,
// so that programs written apart find the same place for the same content. An address that cannot be put in its form is ''.
//   repository: made from a git remote: no scheme, user, password or port; user@host:path is host/path; the host in
//     lowercase; no / and then no .git at the end; compared ignoring case. A file:// remote or a path keeps its path.
//   folder: an absolute path on a file system members share: from /, no ".", ".." or empty parts, no / at the end
//   slack: the Slack workspace's id and the channel's id, joined by /; page: a whole http(s) URL; any other: as written
const repositoryAddress = (remote) => {
  let r = String(remote || '').trim(), m;
  if ((m = /^file:\/\/(\/.*)$/i.exec(r))) r = m[1];
  else if ((m = /^[a-z][a-z0-9+.-]*:\/\/([^/]*)(.*)$/i.exec(r))) r = m[1].replace(/^.*@/, '').replace(/:\d*$/, '').toLowerCase() + m[2];
  else if ((m = /^(?:[^@/:\s]+@)?([^/:\s]+):(.*)$/.exec(r))) r = m[1].toLowerCase() + '/' + m[2].replace(/^\/+/, '');
  else if (!r.startsWith('/')) r = r.replace(/^[^/]+/, (host) => host.toLowerCase());
  r = r.replace(/\/+$/, '').replace(/\.git$/, '');
  return /\S\/\S/.test(r) && !/\s/.test(r) ? r : '';
};
const folderAddress = (path) => {
  const p = String(path || '').trim().replace(/\/{2,}/g, '/').replace(/\/+$/, '');
  return p.startsWith('/') && !p.split('/').slice(1).some((x) => x === '.' || x === '..') ? p : '';
};
function addressOf(type, raw) {
  const a = String(raw || '').trim();
  if (type === 'repository') return repositoryAddress(a);
  if (type === 'folder') return folderAddress(a);
  if (type === 'slack') return /^[A-Z0-9]+\/[A-Z0-9]+$/.test(a) ? a : '';
  if (type === 'page') return /^https?:\/\/\S+$/i.test(a) ? a : '';
  return a;
}
const sameAddress = (type, x, y) => { const a = addressOf(type, x), b = addressOf(type, y); return !!a && (type === 'repository' ? a.toLowerCase() === b.toLowerCase() : a === b); };
// a map entry's places in the forms above: a GitHub address is a repository on github.com; a clone, a folder and a data
// folder are folders (clone: the entry's checkout, whose place in the workspace is its remote when it has one)
function mapPlaces(pointers) {
  const out = [];
  for (const p of pointers || []) {
    const a = String(p.address || '').trim(), role = String(p.role || '');
    const place = p.kind === 'github' ? { type: 'repository', address: repositoryAddress(/^[^/:@\s]+\/[^/:@\s]+$/.test(a) ? 'github.com/' + a : a), role }
      : p.kind === 'repository' ? { type: 'folder', address: folderAddress(a), role, clone: true }
      : p.kind === 'folder' ? { type: 'folder', address: folderAddress(a), role }
      : p.kind === 'data' ? { type: 'folder', address: folderAddress(a), role: 'data' }
      : null;
    if (place && place.address && !out.some((q) => q.type === place.type && sameAddress(q.type, q.address, place.address))) out.push(place);
  }
  return out;
}
// How closely a workspace place holds a map entry, of the entry's places: a folder that is the entry's folder or a parent
// of it (the nearer, the closer), a repository that is the entry's remote, whole (no path), or the same address of
// another type; -1 when it does not, or when it has ended.
function placeHolds(p, places) {
  if (p.state === 'ended') return -1;
  let best = -1;
  for (const q of places) {
    if (p.kind !== q.type) continue;
    if (p.kind === 'folder') { const a = folderAddress(p.address); if (a && q.address === a) best = EXACT; else if (a && q.address.startsWith(a + '/')) best = Math.max(best, a.split('/').length - 1); }
    else if (p.kind === 'repository' ? !p.path && sameAddress('repository', p.address, q.address) : sameAddress(p.kind, p.address, q.address)) best = EXACT;
  }
  return best;
}
// a result's address the page opens: a whole http(s) URL; anything else is shown as written
const resultLink = (r) => (/^https?:\/\/[^\s"'<>]+$/i.test(String(r || '').trim()) ? String(r).trim() : '');
const shortAddress = (r) => { const s = String(r).trim().replace(/^https?:\/\//i, ''); return s.length > 56 ? s.slice(0, 26) + '…' + s.slice(-26) : s; };

// ------------------------------------------------------------------------------------------------ sizes
const bytes = (v) => new TextEncoder().encode(String(v)).length;
const VALUE_MAX = 4096, CHANGE_MAX = 64 * 1024, HUB_ADDS = 2048;   // what the hub adds: the change's id, time, via, for, key and signature
// the words for a text too long to be one value, or '' when it fits
function tooLong(text, what = "a task's words") {
  const n = bytes(text); if (n <= VALUE_MAX) return '';
  return `Too long to send: ${what} may be at most ${VALUE_MAX.toLocaleString('en-US')} bytes, about as many plain letters (fewer for accented letters or other scripts), and these are ${n.toLocaleString('en-US')}. Shorten them first.`;
}
const AWAY = 'Not sent: this page cannot reach Ship of Tools now. If that lasts, make the change again when it does.';
// why a change cannot be sent as it is, or '': the page reaches nothing, a value is too long, or the whole is
function unsendable(input, sets) {
  if (input.link && input.link.away) return AWAY;
  for (const x of sets) { const w = typeof x.value === 'string' && tooLong(x.value); if (w) return w; }
  if (bytes(JSON.stringify({ sets })) + HUB_ADDS > CHANGE_MAX) return 'Too long to send: one change may be at most 64 KiB as Ship of Tools sends it, about 15 values of 4 KiB. Send it in parts.';
  return '';
}

// ------------------------------------------------------------------------------------------------ the map and the records
// A workspace project is tied to each map entry one of its places holds (the entry's remote, its folder, or a folder above
// it), and, when its places hold none, to the entry of its own name. A person's own node and the workspace's are never on
// the map. An entry shows the tasks of one project: the one whose place holds it most closely, and of those the one whose
// place was made first. The others tied to it are said on its page (also) and are listed where they show, or in the whole
// list. A project may show on several entries (toMap, in the order its places were made).
const norm = (x) => String(x == null ? '' : x).toLowerCase().replace(/\.jl$/, '');
const isFolder = (p) => p.kind === 'repository' || p.kind === 'folder';
function context(input) {
  const map = input.map || {}, entries = map.entries || [], D = digest(input), link = input.link || {}, time = input.time || { now: 0, zone: 'UTC', locale: 'en-US' };
  const byId = new Map(entries.map((n) => [n.id, n]));
  // an entry by its id, its name, or the name of a folder or GitHub repository it points at 
  const byName = new Map();
  for (const r of entries) if (!byName.has(norm(r.name))) byName.set(norm(r.name), r);
  for (const r of entries) for (const p of r.pointers || []) { const k = norm(String(p.address || '').split('/').pop()); if ((isFolder(p) || p.kind === 'github') && !byName.has(k)) byName.set(k, r); }
  const entryAt = (x) => byId.get(x) || byName.get(norm(x)) || null;
  const C = { input, map, entries, byId, entryAt, D, link, time, word: map.word || 'repo', toMap: new Map(), fromMap: new Map(), also: new Map(), rank: new Map() };
  if (D) {
    const placesOf = new Map(entries.map((n) => [n.id, mapPlaces(n.pointers)]));
    const byEntry = new Map(), order = new Map();
    for (const sn of D.nodes.values()) {
      if (sn.member || sn.id === D.workspace.id) continue;
      const ties = new Map();
      for (const p of sn.pointers) for (const n of entries) {
        const close = placeHolds(p, placesOf.get(n.id)), t = ties.get(n.id);
        if (close >= 0 && (!t || close > t.close || (close === t.close && p.made < t.made))) ties.set(n.id, { close, made: p.made });
      }
      if (!ties.size && entryAt(sn.name)) ties.set(entryAt(sn.name).id, { close: 0, made: sn.made });
      order.set(sn.id, [...ties].sort((a, b) => a[1].made - b[1].made).map(([id]) => id));
      for (const [id, t] of ties) (byEntry.get(id) || byEntry.set(id, []).get(id)).push({ sid: sn.id, ...t });
    }
    for (const [id, list] of byEntry) {
      const sids = list.sort((a, b) => b.close - a.close || a.made - b.made || (a.sid < b.sid ? -1 : 1)).map((x) => x.sid);
      C.rank.set(id, list); C.fromMap.set(id, sids[0]); if (sids.length > 1) C.also.set(id, sids.slice(1));
    }
    for (const [sid, ids] of order) { const held = ids.filter((id) => C.fromMap.get(id) === sid); if (held.length) C.toMap.set(sid, held); }
  }
  return C;
}
const entryName = (C, id) => (C.byId.get(id) || {}).name || id;
// a map entry by its id, or a workspace project by 'shared:<id>' (as the whole list and the projects' answer name it):
// its map entry when it shows on one, else the group the whole list gives it
function nodeAt(C, at) {
  if (C.byId.has(at)) return C.byId.get(at);
  const sid = String(at || '').startsWith('shared:') ? String(at).slice(7) : '';
  if (!sid || !C.D || !C.D.nodes.has(sid)) return null;
  return C.toMap.has(sid) ? C.byId.get(keyOfShared(C, sid)) : sharedGroups(C).find((g) => g.id === at) || null;
}
// the system and the workspace in it, in words (the workspace's name is not known to a person who may not see its node)
const inSystem = (C) => (C.D && C.D.workspace.name ? `${SYSTEM} (${C.D.workspace.name})` : SYSTEM);
const sharedOf = (C, id) => (C.D ? C.fromMap.get(id) || (String(id).startsWith('shared:') && C.D.nodes.has(id.slice(7)) ? id.slice(7) : '') : '');
const keyOfShared = (C, sid) => (C.toMap.get(sid) || [])[0] || 'shared:' + sid;
// a node only the person sees: their own, while no one else holds a right on it
function isPrivateNode(C, sid) {
  const D = C.D, sn = D && D.nodes.get(sid); if (!sn || !sn.member || sn.member !== D.me) return false;
  return [...(D.rights.get(sid) || new Map())].every(([id, level]) => id === D.me || !level);
}
const canAdd = (C, sid) => !!sid && !!C.D && canChange(C.D, sid);
// a group of the whole list that is a workspace node not on the map: the person's private tasks, first, or a project this
// map lacks (project: one that is not the workspace's own node, listed with what it points at even with no task)
const sharedGroups = (C) => (C.D ? [...C.D.nodes.values()].filter((sn) => !C.toMap.has(sn.id))
  .map((sn) => { const priv = isPrivateNode(C, sn.id); return { id: 'shared:' + sn.id, name: priv ? 'Private' : sn.name || NO_NAME, own: priv, private: priv, project: !priv && !sn.member && sn.id !== C.D.workspace.id }; })
  .sort((a, b) => (a.own !== b.own ? (a.own ? -1 : 1) : a.name.toLowerCase() < b.name.toLowerCase() ? -1 : 1)) : []);
const privateSid = (C) => { const g = sharedGroups(C).find((x) => x.private); return g ? g.id.slice(7) : ''; };
const groupName = (C, id) => (String(id).startsWith('shared:') ? (sharedGroups(C).find((g) => g.id === id) || { name: id }).name : entryName(C, id));
// where a project's shared tasks are listed by name: its first map entry's name, else its own
const sharedName = (C, sid) => (C.toMap.has(sid) ? entryName(C, keyOfShared(C, sid)) : isPrivateNode(C, sid) ? 'Private' : (C.D.nodes.get(sid) || {}).name || NO_NAME);
// the places a new task may go from the whole list: private first, then every project the person may change
function addTargets(C) {
  if (!C.D) return [];
  const priv = privateSid(C), out = [...C.D.nodes.values()].filter((sn) => sn.id !== priv && !sn.member && canAdd(C, sn.id)).map((sn) => [sn.id, sharedName(C, sn.id)])
    .sort((a, b) => (a[1].toLowerCase() < b[1].toLowerCase() ? -1 : 1));
  return priv && canAdd(C, priv) ? [[priv, 'Private: only you'], ...out] : out;
}
// ------------------------------------------------------------------------------------------------ people
const personOf = (C, login) => (C.map.people || []).find((p) => String(p.login || '').toLowerCase() === String(login).toLowerCase());
const loginName = (C, login) => { const p = personOf(C, login); return (p && p.name) || login; };
const ME = (C) => String((C.map.person || {}).login || '');
const whoName = (C, x, id = x.owner) => (x.src === 'shared' ? (id === C.D.me ? C.D.myName || 'you' : nameIn(C.D, id) || 'a person not named here') : loginName(C, id));
const memberName = (C, id) => (id === C.D.me ? C.D.myName || 'you' : nameIn(C.D, id) || 'a person not named here');
const initialOf = (name) => (String(name).trim()[0] || '?').toUpperCase();
const isMine = (C, x) => (x.src === 'shared' ? !!C.D && (x.owner === C.D.me || (x.private && !x.owner)) : !!ME(C) && x.owner.toLowerCase() === ME(C).toLowerCase());
// the members a task of this node may be given to, but the person, by name
const othersFor = (C, node) => assignable(C.D, node).filter((id) => id !== C.D.me).sort((a, b) => byWords(nameIn(C.D, a), nameIn(C.D, b)));

// ------------------------------------------------------------------------------------------------ an item of a list
// An item: { i (its key: the file's index, or the task's id), text, owner, due, done, node (where it is listed), src, and
// for a shared task sid (its workspace node), private and task }.
const sharedItem = (C, t, node = keyOfShared(C, t.node)) => ({ i: t.id, text: t.title, owner: t.assignee, due: t.date, done: t.state === 'done' ? t.doneAt || 'true' : '', node, sid: t.node, src: 'shared', private: isPrivateNode(C, t.node), task: t });
// the items of a map entry or a project, in the order of its tasks
function itemsOf(C, n) {
  const sid = n && sharedOf(C, n.id), file = n && n.tasks && !n.tasks.error && Array.isArray(n.tasks.items) ? n.tasks.items : [];
  const items = sid ? C.D.tasks.filter((t) => t.node === sid && t.state !== 'dropped').map((t) => sharedItem(C, t, n.id))
    : file.map((x, i) => ({ text: String(x.text || ''), owner: String(x.owner || ''), due: String(x.due || ''), done: String(x.done || ''), i, node: n.id, src: 'toml' }));
  return items.sort(taskOrder);
}
const hasList = (C, n) => !!(n && (sharedOf(C, n.id) || n.tasks));
const canEdit = (C, x) => !!x && x.src === 'shared' && canChange(C.D, x.sid) && x.task.state in KNOWN_STATE;
// The order of a project's tasks, the same in every list, and in the tree of Ship of Tools' window: those left by when they were made,
// then the finished ones by their last change, the last first, and before them those whose last change is not on the workspace yet, so
// that nothing moves when it is. A tasks file has no positions: its tasks stay in the order of the file, the finished ones by day, in
// the list of every project's among the others too.
const doneDay = (x) => { const d = dayParts(x.done), t = x.task; return t && t.laid ? Infinity : d && !(t && !t.changed) ? d[0] * 10000 + d[1] * 100 + d[2] : 0; };
const taskOrder = (a, b) => {
  if (!a.done !== !b.done) return a.done ? 1 : -1;
  if (a.task && b.task) return (a.done ? byPosition(b.task.laid, a.task.laid) || byPosition(b.task.changed, a.task.changed) : byPosition(a.task.made, b.task.made)) || byTitle(a.task, b.task);
  return a.done ? byPosition(doneDay(b), doneDay(a)) || (a.task ? -1 : b.task ? 1 : 0) : 0;
};
// overdue is marked only for the task's owner and its maker (and on a list of a page's own, for everyone)
const overdueFor = (C, x) => x.src !== 'shared' || x.owner === C.D.me || x.task.maker === C.D.me;
function dueOf(C, x) {
  const d = dayParts(x.due); if (!d || x.done) return null;
  const day = `${pad(d[0], 4)}-${pad(d[1])}-${pad(d[2])}`;
  return { day, words: dayWords(d, C.time), over: day < dayIn(C.time.now, C.time.zone) && overdueFor(C, x) };
}
const resultOf = (r) => (r ? { text: r, url: resultLink(r), short: shortAddress(r) } : null);

// ------------------------------------------------------------------------------------------------ conflicts, in words
const dayOfIso = (C, v) => { const d = dayParts(v); return d ? dayWords(d, C.time) : 'no date'; };
function taskValueWords(C, field, v, x) {
  if (field === 'date') return dayParts(v) ? dayOfIso(C, v) : 'no date';
  if (field === 'assignee') return v ? whoName(C, x, v) : 'nobody';
  if (field === 'state') return v === 'done' ? 'done' : v === 'open' ? 'open' : v === 'ready' ? 'ready to check' : String(v || 'none');
  if (field === 'goal') { const g = v && C.D.goals.find((y) => y.id === v); return g ? 'the goal "' + g.title + '"' : 'no goal'; }
  if (field === 'by_person') return v ? 'kept for a person' : 'not kept for a person';
  return '"' + String(v || '') + '"';
}
const TASK_FIELD_WORDS = { date: 'the target date', assignee: 'who is to do it', state: 'whether it is done', title: 'the words', goal: 'its goal', done_when: 'what done means',
  by_person: 'whether it is kept for a person', result: 'where its result is' };
const ORD = (i) => { const n = i + 1, t = n % 100; return n + (t >= 11 && t <= 13 ? 'th' : ['th', 'st', 'nd', 'rd'][n % 10] || 'th'); };
const GOAL_FIELD_WORDS = { goal: { title: 'its words', met_when: 'what it is measured by', order: 'its place in the order', state: 'whether it is met' }, note: { text: 'its words' } };
const goalValueWords = (field, val) => (field === 'state' ? String(val || 'open') : field === 'order' ? (Number.isFinite(val) ? ORD(val - 1) : 'none') : '"' + String(val ?? '') + '"');
const PLACE_WORD = { repository: 'Repository', folder: 'Folder', slack: 'Slack channel', page: 'Web page', github: 'GitHub', data: 'Data folder' };
const placeWord = (kind) => PLACE_WORD[kind] || kind || 'Place';
const PLACE_FIELD_WORDS = { type: 'its kind', address: 'its address', role: 'its role' };
// A change of the person's that met another's first: the field in words, theirs and theirs kept, or theirs replaced
function conflictOf(C, c, x) {
  let what, theirs, mine;
  if (c.kind === 'task') { what = TASK_FIELD_WORDS[c.field] || c.field; theirs = taskValueWords(C, c.field, c.theirs, x); mine = taskValueWords(C, c.field, c.mine, x); }
  else if (c.kind === 'pointer') { const w = (v) => (c.field === 'type' ? placeWord(v) : String(v || 'none')); what = PLACE_FIELD_WORDS[c.field] || c.field; theirs = w(c.theirs); mine = w(c.mine); }
  else { what = (GOAL_FIELD_WORDS[c.kind] || {})[c.field] || c.field; theirs = goalValueWords(c.field, c.theirs); mine = goalValueWords(c.field, c.mine); }
  return { key: c.key, field: c.field, words: `Someone changed ${what} first, so yours was not applied.`, theirs, mine, actions: conflictActions(c) };
}
const conflictActions = (c) => [{ id: 'conflict.theirs:' + c.key, name: 'conflict.theirs', item: c.key, inputs: {} }, { id: 'conflict.mine:' + c.key, name: 'conflict.mine', item: c.key, inputs: {} }];

// ------------------------------------------------------------------------------------------------ refusals, in words
const NOT_KEPT = { 'pointer.state': 'the end of a place', 'pointer.path': "a place's folder", goal: 'goals', note: 'notes', 'task.goal': "a task's goal",
  'link': 'links between projects', 'task.done_when': 'what done means for a task', 'task.by_person': 'tasks kept for a person', 'task.result': "a task's result", 'task.ready': 'tasks ready to check' };
// the server's words, in the page's: a node is a project, a pointer one of the places a project points at
const plainWords = (w) => String(w).replace(/\bnode(s?)\b/g, 'project$1').replace(/\bpointer(s?)\b/g, 'place$1');
function projectWhat(C, sets) {
  const node = sets.find((x) => x.kind === 'node'), val = (kind, id, field) => (sets.find((x) => x.kind === kind && x.id === id && x.field === field) || {}).value;
  if (node) return `your new project "${val('node', node.id, 'name') || 'with no name'}"`;
  const made = sets.find((x) => x.kind === 'pointer' && x.field === 'node');
  if (made) return `your new place for ${sharedName(C, made.value)}, ${val('pointer', made.id, 'address') || 'with no address'}`;
  const set = sets.find((x) => x.kind === 'pointer'); if (!set) return '';
  const sn = [...C.D.nodes.values()].find((n) => n.pointers.some((p) => p.id === set.id)), p = sn && sn.pointers.find((x) => x.id === set.id);
  const of = `${p ? p.address + ', ' : ''}a place of ${sn ? sharedName(C, sn.id) : 'a project'}`;
  if (set.field === 'state') return set.value === 'ended' ? `your end of ${of}` : `bringing back ${of}`;
  return `your change to a place of ${sn ? sharedName(C, sn.id) : 'a project'}, ${PLACE_FIELD_WORDS[set.field] || 'it'} to "${set.value == null ? 'none' : set.value}"`;
}
function goalWhat(C, sets) {
  const g = sets.filter((s) => s.kind === 'goal'), n = sets.filter((s) => s.kind === 'note');
  if (g.length) {
    const id = g[0].id, cur = C.D.goals.find((x) => x.id === id), title = (g.find((s) => s.id === id && s.field === 'title') || {}).value || (cur && cur.title) || 'a goal';
    if (g.some((s) => s.field === 'node')) return `your new goal "${title}"`;
    if (g.every((s) => s.field === 'order')) return 'your change to the order of the goals';
    const s = g[0], how = s.field === 'state' ? (s.value === 'met' ? 'marking it met' : s.value === 'dropped' ? 'dropping it' : 'opening it again') : 'changing its words';
    return `your change to the goal "${title}", ${how}`;
  }
  if (n.length) return n.some((s) => s.field === 'node') ? 'your new note' : n[0].value == null ? 'your taking back of a note' : 'your change to a note';
  return '';
}
// a link's change in words: a new link, or the end of one
function linkWhat(C, sets) {
  const s = sets.filter((x) => x.kind === 'link'); if (!s.length) return '';
  const val = (f) => (s.find((x) => x.field === f) || {}).value;
  if (s.some((x) => x.field === 'node')) return `your new link, ${linkSentence(C, { from: val('node'), to: val('to'), kind: val('type') })}`;
  const l = C.D.linksAll.find((x) => x.id === s[0].id);
  return `your ending of ${l ? 'the link ' + linkSentence(C, l) : 'a link'}`;
}
// what a refused change did, in words
function refusedWhat(C, r) {
  const project = projectWhat(C, r.sets); if (project) return project;
  const goal = goalWhat(C, r.sets); if (goal) return goal;
  const link = linkWhat(C, r.sets); if (link) return link;
  const sets = r.sets.filter((x) => x.kind === 'task'), made = sets.find((x) => x.field === 'node');
  if (made) { const title = (sets.find((x) => x.id === made.id && x.field === 'title') || {}).value || 'a task'; return `your new task "${title}" in ${sharedName(C, made.value)}`; }
  const id = sets.length ? sets[0].id : '', t = C.D.tasks.find((x) => x.id === id), title = (t && t.title) || 'a task';
  const x = sets[0]; if (!x) return 'a change of yours';
  const item = t ? sharedItem(C, t) : { src: 'shared', task: { maker: '' } };
  const what = x.field === 'state' ? (x.value === 'done' ? 'marking it done' : x.value === 'open' ? 'opening it again' : x.value === 'dropped' ? 'closing it' : x.value === 'ready' ? 'marking it ready to check' : 'setting it ' + x.value)
    : x.field === 'assignee' ? (x.value ? 'giving it to ' + whoName(C, item, x.value) : 'leaving it to nobody') : x.field === 'date' ? (x.value ? 'setting its date to ' + taskValueWords(C, 'date', x.value) : 'removing its date')
    : x.field === 'goal' ? (x.value ? 'putting it under ' + taskValueWords(C, 'goal', x.value) : 'taking it from its goal') : x.field === 'done_when' ? 'saying what done means'
    : x.field === 'by_person' ? (x.value ? 'keeping it for a person' : 'no longer keeping it for a person') : x.field === 'result' ? 'saying where its result is' : 'changing it';
  return `your change to "${title}", ${what}`;
}
// The workspace's state, when it is not plain, and every change of the person's that was not answered, refused, or not
// kept: each { kind: 'note', words } or { kind: 'refusal', key, label, said, words, actions }.
function statusOf(C) {
  const D = C.D; if (!D) return [];
  const out = [], at = D.readAt ? ', at ' + clock(D.readAt, C.time) : '';
  if (C.link.state === 'error') out.push({ kind: 'note', words: `This page cannot reach Ship of Tools now; the tasks are as it last answered${at}.` });
  else if (C.link.slow) out.push({ kind: 'note', words: `Ship of Tools has not yet answered this page's last question; the tasks are as it last answered${at}. The page waits for that answer before it asks again.` });
  else if (!D.connected) out.push({ kind: 'note', words: `Your Ship of Tools is not connected to ${SYSTEM}. Your changes wait on this computer and go when it reconnects${D.connectionAt ? '; the tasks are as of ' + clock(D.connectionAt, C.time) : ''}.` });
  for (const u of D.unknown) out.push({ kind: 'note', words: `Ship of Tools did not say whether it kept ${refusedWhat(C, u)}. This page looks for it at each read and does not send it again.` });
  for (const r of D.refused) {
    const words = r.code === 'not_kept' ? `Ship of Tools did not keep ${refusedWhat(C, r)}, so nothing of it was applied. Make it again if it is still wanted.`
      : r.notTaken ? `The server of ${SYSTEM} does not keep ${NOT_KEPT[r.notTaken] || 'this'} yet, so ${refusedWhat(C, r)} did not happen and ${r.notTaken.startsWith('pointer') ? 'the place is' : 'all is'} as it was.`
      : `The shared workspace refused ${refusedWhat(C, r)}, so nothing of it was applied${r.code === 'not_allowed' ? '' : ' (a fault of this page or of Ship of Tools)'}: ${plainWords(r.words || r.code)}`;
    out.push({ kind: 'refusal', key: r.key, code: r.code, said: !!r.notTaken, label: `A change of yours was ${r.code === 'not_kept' ? 'not kept' : r.notTaken ? 'not kept by the server' : 'refused'}`, words,
      actions: [{ id: 'refusal.dismiss:' + r.key, name: 'refusal.dismiss', item: r.key, inputs: {} }] });
  }
  return out;
}
// a conflict of the person's own on a task a project's column does not show
function elsewhereOf(C, sid) {
  if (!C.D) return '';
  const n = C.D.tasks.filter((t) => t.conflicts.length && t.node !== sid).length;
  return n ? `${n === 1 ? 'A change of yours elsewhere was' : 'Changes of yours elsewhere were'} not applied; the whole list shows ${n === 1 ? 'it' : 'them'} to choose.` : '';
}

// ------------------------------------------------------------------------------------------------ actions
const act = (name, item, inputs = {}, extra = {}) => ({ id: name + ':' + item + (extra.under ? ':' + extra.under : ''), name, item, inputs, ...extra });
const choice = (value, choices) => ({ kind: 'choice', value, choices: choices.map(([v, words]) => ({ value: v, words })) });
const text = (value = '') => ({ kind: 'text', value });
const KINDS = ['project', 'paper', 'package', 'instrument', 'data set'];
const OFFERED = ['repository', 'folder', 'slack', 'page'];   // the types a person picks from (a data folder is a folder, role data)
// The roles a person picks from. Ship of Tools' tree lists a repository under Code whatever its role, and any other place by
// its role, under Data, Results or References. A place added starts on USUAL, which is no role itself: change() sends the
// usual role of the kind chosen with it, so a folder whose role nobody touched has its row in that tree.
const ROLES = ['development', 'data', 'results', 'references', 'archived'];
const USUAL = 'usual', USUAL_WORDS = 'usual (folder: data; else development)', usualRole = (type) => (type === 'folder' ? 'data' : 'development');
const withCurrent = (list, cur) => (cur && !list.includes(cur) ? [...list, cur] : list);
const goalOK = (C, sid) => canChange(C.D, sid) && ['node', 'title', 'state', 'order'].every((f) => offers(C.D, 'goal', f));
const noteOK = (C, sid) => canChange(C.D, sid) && ['node', 'on', 'text'].every((f) => offers(C.D, 'note', f));
const goalsOf = (C, sid) => C.D.goals.filter((g) => g.node === sid);
// the box that adds a task to a project: who may hold it, its date, and with revision 8 its goal, what done means and
// whether it is kept for a person; under: a goal the box is drawn under, chosen at first
function addTaskAction(C, sid, under = '') {
  if (!canAdd(C, sid)) return null;
  const D = C.D, priv = isPrivateNode(C, sid), inputs = { title: text() };
  if (!priv) inputs.assignee = choice(D.me, [[D.me, 'me'], ['', 'nobody yet'], ...othersFor(C, sid).map((id) => [id, nameIn(D, id) || 'a person not named here'])]);
  const goals = offers(D, 'task', 'goal') ? goalsOf(C, sid).filter((g) => g.state === 'open' || g.id === under) : [];
  if (goals.length) inputs.goal = choice(under, [['', 'none'], ...goals.map((g) => [g.id, g.title])]);
  inputs.date = { kind: 'date', value: '' };
  if (offers(D, 'task', 'by_person')) inputs.by_person = { kind: 'flag', value: false };
  if (offers(D, 'task', 'done_when')) inputs.done_when = text();
  return act('task.add', sid, inputs, { private: priv, ...(under ? { under } : {}) });
}
function placeActions(C, sid, p) {
  const may = canChange(C.D, sid), ends = may && offers(C.D, 'pointer', 'state'), ended = p.state === 'ended', out = [];
  if (may && !ended) out.push(act('place.change', p.id, { type: choice(p.kind, withCurrent(OFFERED, p.kind).map((k) => [k, placeWord(k)])),
    role: choice(p.role, [['', 'none'], ...withCurrent(ROLES, p.role).map((r) => [r, r])]), address: text(p.address) }));
  if (ends && !ended) out.push(act('place.end', p.id));
  if (ends && ended) out.push(act('place.back', p.id));
  return out;
}
const addPlaceAction = (C, sid) => (canChange(C.D, sid) ? act('place.add', sid, { type: choice('repository', OFFERED.map((k) => [k, placeWord(k)])),
  role: choice(USUAL, [[USUAL, USUAL_WORDS], ['', 'none'], ...ROLES.map((r) => [r, r])]), address: text() }) : null);
const roleWords = (role) => (role && role !== 'development' ? ` (${role})` : '');
// what a workspace project points at: those it points at now, those it ended, and the action that adds one
function placesOf(C, sid, lead) {
  const sn = C.D && C.D.nodes.get(sid); if (!sn) return null;
  const place = (p) => ({ id: p.id, kind: p.kind, kindWords: placeWord(p.kind), address: p.address, path: p.path, shown: String(p.address) + (p.path ? ', in its folder ' + p.path : ''),
    role: p.role, roleWords: roleWords(p.role), ended: p.state === 'ended', named: placeWord(p.kind) + ' ' + p.address, waiting: p.waiting.length > 0, fresh: p.fresh,
    conflicts: p.conflicts.map((c) => conflictOf(C, c, null)), actions: placeActions(C, sid, p) });
  return { project: sid, lead, live: sn.pointers.filter((p) => p.state !== 'ended').map(place), ended: sn.pointers.filter((p) => p.state === 'ended').map(place), add: addPlaceAction(C, sid) };
}
// a note: its writer and day, its words; its writer is offered to change it or take it back
function noteOf(C, n, sid) {
  const mine = n.writer === C.D.me && canChange(C.D, sid) && offers(C.D, 'note', 'text');
  const d = n.at ? dayIn(n.at, C.time.zone) : '';
  return { id: n.id, on: n.on, text: n.text, writer: n.writer, writerName: memberName(C, n.writer), day: d ? dayWords(dayParts(d), C.time) : '',
    waiting: n.waiting.length > 0, fresh: n.fresh, conflicts: n.conflicts.map((c) => conflictOf(C, c, null)),
    actions: mine ? [act('note.change', n.id, { text: text(n.text) }), act('note.takeBack', n.id)] : [] };
}
const notesOn = (C, on, sid) => C.D.notes.filter((n) => n.on === on).map((n) => noteOf(C, n, sid));
// One task, as every list shows it: its words, who is to do it, its date, its state, its result, its notes, its
// conflicts, and the actions the person may take on it.
function taskOf(C, x) {
  const shared = x.src === 'shared', t = x.task || null, D = C.D, ed = canEdit(C, x), done = !!x.done, owner = x.owner || '';
  const dd = done && dayParts(x.done);
  const out = { key: x.i, list: x.node, src: x.src, text: x.text, done, doneDay: dd ? x.done.slice(0, 10) : '', doneWords: dd ? dayWords(dd, C.time) : '', owner, ownerName: owner ? whoName(C, x) : '',
    ownerInitial: owner ? initialOf(whoName(C, x)) : '', mine: isMine(C, x), private: !!x.private, due: dueOf(C, x),
    where: { key: x.node, entry: C.byId.has(x.node), name: C.byId.has(x.node) ? entryName(C, x.node) : groupName(C, x.node) }, stateWords: done ? 'done' : '', check: null };
  if (!shared) return Object.assign(out, { id: '', state: done ? 'done' : 'open', known: true, waiting: false, fresh: false, result: null, kept: false, doneWhen: '', goal: null, notes: [], conflicts: [], actions: [] });
  const g = t.goal && D.goals.find((y) => y.id === t.goal);
  Object.assign(out, { id: t.id, project: t.node, state: t.state, known: t.state in KNOWN_STATE, waiting: t.waiting.length > 0, fresh: t.fresh, result: resultOf(t.result),
    kept: t.byPerson, doneWhen: t.doneWhen, goal: g && g.node === t.node ? { id: g.id, title: g.title } : null, notes: notesOn(C, t.id, t.node),
    conflicts: t.conflicts.map((c) => conflictOf(C, c, x)), actions: [], stateWords: done ? 'done' : t.state === 'ready' ? 'ready to check' : t.state === 'open' ? '' : t.state, check: checkOf(C, x, t) });
  if (!ed) return out;
  const A = out.actions, gs = goalsOf(C, t.node);
  A.push(act(done ? 'task.reopen' : 'task.done', t.id));
  if (!done) {
    A.push(act('task.date', t.id, { date: { kind: 'date', value: x.due } }));
    if (x.private) {
      const to = addTargets(C).filter(([id]) => id !== x.sid);
      if (to.length) A.push(act('task.give', t.id, { to: { kind: 'choice', value: to[0][0], choices: to.map(([id, words]) => ({ value: id, words, ...giveFacts(C, id) })) } }));
    } else {
      const people = othersFor(C, x.sid); if (owner && owner !== D.me && !people.includes(owner)) people.push(owner);
      A.push(act('task.assign', t.id, { assignee: choice(owner, [['', 'nobody yet'], ...(canChange(D, x.sid) ? [[D.me, 'me']] : []), ...people.map((id) => [id, nameIn(D, id) || 'a person not named here'])]) }));
      if (owner !== D.me) A.push(act('task.take', t.id, {}, owner ? { over: true, words: 'Take it over from ' + whoName(C, x) } : { over: false, words: 'Take it' }));
    }
  }
  if (offers(D, 'task', 'goal') && (gs.length || t.goal)) A.push(act('task.goal', t.id, { goal: choice(t.goal, [['', 'none'], ...gs.filter((y) => y.state === 'open' || y.id === t.goal).map((y) => [y.id, y.title])]) }));
  if (!done && offers(D, 'task', 'by_person')) A.push(act('task.keep', t.id, { on: { kind: 'flag', value: t.byPerson } }));
  if (!done && offers(D, 'task', 'done_when')) A.push(act('task.doneWhen', t.id, { text: text(t.doneWhen) }));
  if (t.state === 'open' && offers(D, 'task', 'ready')) A.push(act('task.ready', t.id, { result: text(t.result) }));
  if (t.state === 'ready' && offers(D, 'task', 'state')) A.push(act('task.unready', t.id));
  if (noteOK(C, t.node)) A.push(act('note.add', t.id, { text: text() }));
  return out;
}
// a task ready to check: who checks its result and marks it done, in words (READY_WORDS says the rule once)
function checkOf(C, x, t) {
  if (!t || t.state !== 'ready' || x.done || x.private) return null;
  const by = x.owner || '';
  if (!by) return { by: '', byName: '', mine: false, words: 'Nobody holds this task yet; whoever takes it checks the result and marks it done.' };
  if (by === C.D.me) return { by, byName: whoName(C, x), mine: true, words: 'You check the result and mark the task done; done says you checked it and stand behind it.' };
  const n = whoName(C, x);
  return { by, byName: n, mine: false, words: `${n} checks the result and marks the task done; done says ${n} checked it and stands behind it.` };
}
// who will see a private task given to a project: every member with a right on it, by name, the person as "you"
function giveFacts(C, to) {
  const D = C.D, ids = [...(D.rights.get(to) || new Map())].filter(([, l]) => l).map(([id]) => id);
  const names = ids.filter((id) => id !== D.me).map((id) => nameIn(D, id) || 'a person not named here').sort(byWords);
  const all = [...(ids.includes(D.me) ? ['you'] : []), ...names], shown = all.length > 8 ? [...all.slice(0, 7), `${all.length - 7} others`] : all;
  return { name: sharedName(C, to), list: keyOfShared(C, to), people: ids.length, seers: shown.length < 2 ? shown.join('') : shown.slice(0, -1).join(', ') + ' and ' + shown.at(-1) };
}

// a goal's actions: its words, its place in the order, met or dropped or open again, and a note on it
function goalActions(C, g) {
  const D = C.D, sid = g.node, m = canChange(D, sid), gs = goalsOf(C, sid), i = gs.indexOf(gs.find((x) => x.id === g.id)), A = [];
  if (m && offers(D, 'goal', 'title')) A.push(act('goal.change', g.id, { title: text(g.title), ...(offers(D, 'goal', 'met_when') ? { met_when: text(g.metWhen) } : {}) }));
  if (m && offers(D, 'goal', 'order')) { if (i > 0) A.push(act('goal.up', g.id)); if (i < gs.length - 1) A.push(act('goal.down', g.id)); }
  if (m && offers(D, 'goal', 'state')) { if (g.state === 'open') A.push(act('goal.met', g.id), act('goal.drop', g.id)); else A.push(act('goal.reopen', g.id)); }
  if (noteOK(C, sid)) A.push(act('note.add', g.id, { text: text() }));
  return A;
}
const addGoalAction = (C, sid) => (goalOK(C, sid) ? act('goal.add', sid, { title: text(), ...(offers(C.D, 'goal', 'met_when') ? { met_when: text() } : {}) }) : null);
const makeAction = (C) => (canMake(C.D) ? act('project.make', C.D.workspace.id, { name: text(), type: choice('project', KINDS.map((k) => [k, k])) }) : null);

// ------------------------------------------------------------------------------------------------ links
// Which links the person is shown (revision 9, section 7): a link whose two ends they may see. An end is a node the person
// holds a right on that the view lists (seen), or the workspace's own node when they hold any right on it. A server gives
// nothing else; the view does not rely on it.
function linkEnds(D) {
  const seen = new Map(seenNodes(D).map((n) => [n.id, n])), sees = (id) => seen.has(id) || (!!D.workspace.id && id === D.workspace.id && levelOn(D, id) > 0);
  return { seen, sees, links: D.links.filter((l) => seen.has(l.from) && sees(l.to)) };
}
const nodeWords = (C, id) => (id === C.D.workspace.id ? `the workspace itself${C.D.workspace.name ? ' (' + C.D.workspace.name + ')' : ''}` : (C.D.nodes.get(id) || {}).name || NO_NAME);
// a link as a sentence: Pair detector depends on Larkfit.
const linkSentence = (C, l) => `${nodeWords(C, l.from)} ${linkWords(l.kind)[0]} ${nodeWords(C, l.to)}`;
// The action that makes a link from a project: one choice of how it stands to another node, each in words (is part of the
// workspace itself; is part of Membrane clusters; depends on Larkfit), so that a kind and its far end go together. Offered to
// a person who may change the project (a link is a record of the node it starts from), toward a node
// they may see and no other, and where the hub takes a link's three fields. The workspace's own node is offered when
// they may see it. A link already active with the same ends and kind is not offered again: it is used
// in place of making another.
function makeLinkAction(C, id) {
  const D = C.D, E = linkEnds(D), n = E.seen.get(id);
  if (!n || !canChange(D, id) || !['node', 'to', 'type'].every((f) => offers(D, 'link', f))) return null;
  const held = (type, to) => D.links.some((l) => l.from === id && l.to === to && l.kind === type), choices = [];
  const add = (type, to) => { if (!held(type, to)) choices.push({ value: `${type}:${to}`, words: `${linkWords(type)[0]} ${nodeWords(C, to)}`, type, to }); };
  if (D.workspace.id && E.sees(D.workspace.id)) add('part_of', D.workspace.id);
  const others = [...E.seen.values()].filter((x) => x.id !== id).sort((a, b) => byWords(a.name || NO_NAME, b.name || NO_NAME) || (a.id < b.id ? -1 : 1));
  for (const type of ['part_of', 'depends_on']) for (const x of others) add(type, x.id);
  return choices.length ? act('link.make', id, { link: { kind: 'choice', value: choices[0].value, choices } }, { words: `Say what ${n.name || NO_NAME} is part of or depends on` }) : null;
}
// The action that ends a link, offered to a person who may change the node it starts from (and so sees both ends, as
// the links the person is shown are). An ended link is not shown and stays in the records.
const endLinkAction = (C, l) => (canChange(C.D, l.from) && offers(C.D, 'link', 'state')
  ? act('link.end', l.id, {}, { words: `End the link "${linkSentence(C, l)}". It is no longer shown; the record keeps it, marked ended.` }) : null);

// ------------------------------------------------------------------------------------------------ one project
// The column of a map entry: the workspace project shown on it, with its goals in their order, each goal's notes,
// results, open tasks and finished ones (in the order of taskOrder), the tasks under no goal, the
// places it points at, and what waits, conflicts or was refused. at: the map entry's id, or 'shared:<id>'.
const project = (input, at) => projectC(context(input), at);
function projectC(C, asked) {
  const D = C.D, n = nodeAt(C, asked), at = n ? n.id : asked, sid = n ? sharedOf(C, n.id) : '';
  const out = { at, name: n ? n.name : at, word: C.word, system: SYSTEM, person: personAnswer(C), terms: termsOf(C), onMap: !!n && C.byId.has(n.id), ws: inSystem(C), gone: !!C.link.gone && !sid, goneWords: C.link.gone && !sid ? GONE : '', noList: '', shared: !!sid, project: sid,
    folder: !!n && (n.pointers || []).some(isFolder), title: 'Tasks', from: '', also: [], may: false,
    addTask: null, addGoal: null, goals: [], rest: { open: [], done: [] }, places: null, status: D ? statusOf(C) : [], elsewhere: elsewhereOf(C, sid) };
  if (!n) return out;
  const items = itemsOf(C, n), task = (x) => taskOf(C, x), split = (list) => ({ open: list.filter((x) => !x.done).map(task), done: list.filter((x) => x.done).map(task) });
  if (!sid) { out.rest = split(items); return out; }
  const sn = D.nodes.get(sid);
  out.may = canAdd(C, sid); out.addTask = addTaskAction(C, sid); out.addGoal = addGoalAction(C, sid);
  out.from = `Shared in ${inSystem(C)}: a change here reaches everyone who may see this project within seconds.${out.may ? '' : ' You may see these tasks, not change them.'}`;
  out.places = placesOf(C, sid, `In ${inSystem(C)}, ${sn.name || 'this project'} points at:`);
  const gs = goalsOf(C, sid); if (gs.length) out.title = 'Goals and tasks';
  // a task is under its goal when that goal is one of this project's; the rest are under no goal
  const under = new Map(gs.map((g) => [g.id, []])), rest = [];
  for (const x of items) (under.get(x.task.goal) || rest).push(x);
  out.goals = gs.map((g, i) => {
    const { open, done } = split(under.get(g.id));
    return { id: g.id, ord: ORD(i), index: i, of: gs.length, title: g.title, metWhen: g.metWhen, state: g.state, stateWords: g.state === 'open' ? '' : g.state,
      waiting: g.waiting.length > 0, fresh: g.fresh, notes: notesOn(C, g.id, sid), conflicts: g.conflicts.map((c) => conflictOf(C, c, null)), actions: goalActions(C, g),
      open, done, results: done.filter((x) => x.result), addTask: offers(D, 'task', 'goal') ? addTaskAction(C, sid, g.id) : null };
  });
  out.rest = split(rest);
  return out;
}
// ------------------------------------------------------------------------------------------------ the whole list
// The task list: over the map, every project's tasks and the person's private ones first; with a project in front, that
// project's (here) or every one's. mine: only the person's own open tasks (and those nobody has taken here). q: { at
// (the map entry in front, or ''), here, mine }.
const list = (input, q) => listC(context(input), q || {});
function listC(C, q) {
  const D = C.D, at = q.at || '', mine = q.mine !== false, here = !!q.here && !!at;
  const cur = here ? nodeAt(C, at) : null, shared = here ? [] : sharedGroups(C);
  const nodes = here ? (cur ? [cur] : []) : [...shared.filter((g) => g.private), ...(C.byId.has(at) ? [C.byId.get(at)] : []), ...C.entries.filter((n) => n.id !== at).sort((a, b) => byWords(a.name, b.name)), ...shared.filter((g) => !g.private)];
  const groups = [], done = [];
  for (const n of nodes) {
    const sid = sharedOf(C, n.id); if (sid && !here && keyOfShared(C, sid) !== n.id) continue;   // a project shown on several entries is listed once, at its first
    const items = itemsOf(C, n), open = items.filter((x) => !x.done);
    const shown = mine ? open.filter((x) => isMine(C, x)) : open, free = mine && here ? open.filter((x) => !x.owner) : [];
    done.push(...items.filter((x) => x.done && (!mine || isMine(C, x))));
    if (!(here || shown.length || (n.private && canAdd(C, sid)) || n.project)) continue;
    const entry = C.byId.has(n.id);
    groups.push({ key: n.id, name: n.name, entry, current: n.id === at, private: !!n.private, project: !!n.project, quiet: false,
      also: sid && entry ? (C.toMap.get(sid) || []).filter((id) => id !== n.id).map((id) => entryName(C, id)) : [],
      places: n.project ? placesOf(C, sid, `In ${inSystem(C)}, it points at:`) : null, words: n.private ? PRIVATE_WORDS : '',
      add: sid && here ? addTaskAction(C, sid) : null,
      note: n.private ? 'Nothing private is open. A task you add is private unless you choose a project.' : !hasList(C, n) ? (C.link.gone ? 'Its shared tasks are not read here.' : 'This project has no task list.')
        : mine ? 'Nothing of yours is open here.' : 'No task is open here.',
      shown: shown.map((x) => taskOf(C, x)), free: free.map((x) => taskOf(C, x)) });
  }
  done.sort(taskOrder);
  // in the whole list, the projects with nothing open (of the person's, with mine) are named together in one sentence;
  // their groups stay, marked quiet, and their places are on each project's own answer
  const quietOnes = here ? [] : groups.filter((g) => !g.private && !g.shown.length && !g.free.length);
  for (const g of quietOnes) g.quiet = true;
  // the names joined by commas, or by semicolons when a name holds a comma of its own
  const names = quietOnes.map((g) => g.name), sep = names.some((x) => x.includes(',')) ? '; ' : ', ';
  const joined = names.length < 2 ? names.join('') : names.length === 2 ? names.join(' and ') : names.slice(0, -1).join(sep) + sep + 'and ' + names.at(-1);
  const quiet = quietOnes.length ? { keys: quietOnes.map((g) => g.key), names, words: `${mine ? 'Nothing of yours is open in' : 'No task is open in'} ${joined}.` } : null;
  const open = groups.reduce((s, g) => s + g.shown.length + g.free.length, 0);
  const projects = new Set([...groups.filter((g) => g.shown.length && !g.private).map((g) => g.key), ...done.filter((x) => !x.private).map((x) => x.node)]).size;
  const privAny = groups.some((g) => g.private && g.shown.length) || done.some((x) => x.private);
  const sidHere = here ? sharedOf(C, at) : '';
  let source;
  if (D && (here ? sidHere : true)) {
    const ws = inSystem(C), who = mine ? ' Mine means the tasks with your name on them.' : '';
    source = (here ? (mine ? `The tasks of ${groupName(C, at)}, shared in ${ws}.` : `Everyone's tasks in ${groupName(C, at)}, shared in ${ws}.`)
      : `Your private tasks, and the tasks of every project you may see in ${ws}.`) + who
      + (here && !canAdd(C, sidHere) ? ' You may see these tasks, not change them.' : '');
  } else if (C.link.gone) source = GONE;
  else source = 'This page shows no shared records, so it has no task to list.';
  const targets = addTargets(C);
  const add = !here && D && targets.length ? { value: targets[0][0], targets: targets.map(([id, words]) => ({ value: id, words, action: addTaskAction(C, id) })) } : null;
  const make = !here ? makeAction(C) : null;
  const empty = groups.length ? '' : here ? 'No project of this name is here.' : !C.entries.some((n) => hasList(C, n)) && !sharedGroups(C).length ? 'No project has a task list yet.' : mine ? 'No project has an open task of yours.' : 'No project has an open task.';
  return { at, atName: at ? groupName(C, at) : '', word: C.word, system: SYSTEM, person: personAnswer(C), terms: termsOf(C), here, mine, shared: !!D, ws: inSystem(C), source, status: D ? statusOf(C) : [], open, projects, privAny, quiet,
    add, make, empty, groups, done: done.map((x) => taskOf(C, x)) };
}
// ------------------------------------------------------------------------------------------------ which projects there are
// Every node the person holds a right on (a project, an instrument, a body of code, a data set, a paper; not the
// workspace, not a person's own), which are main, each one's subprojects, what it depends on and what depends on it, and
// its state in counts. A link is a record of its own (digest: links); part_of makes a subproject, every other kind is a
// dependency. A node the person holds no right on is absent: not listed, not at the far end of a link, not counted.
// Which projects are main is decided here and nowhere else (isMain). q: { at (the project in front, a node id or its at) }.
const MAIN_RULE = 'A project is main when it is part of the workspace itself; a project that is part of another project is its subproject.';
// A project linked as part of the workspace itself: one fact for everybody, and the rule a page gets when it keeps no
// person's own top level. A person who holds no right on the workspace's own node sees no link to it.
const inWorkspace = (D, id) => !!D.workspace.id && levelOn(D, D.workspace.id) > 0 && D.links.some((l) => l.kind === 'part_of' && l.from === id && l.to === D.workspace.id);
// A person's own top level: each person sets up their own top-level projects. A page that keeps one
// says so with input.page.top, an object from a person's member id to the node ids of their top level in their order;
// the view reads the person's own. Then the projects at the person's top level are main, in that order, and nothing
// else is: the choice is the person's and changes nothing for anyone else. Until the person has chosen (no list of
// theirs in page.top), their top level is the starting set: the nodes of the kind project that the workspace rule makes
// main, by name. Their first act on it makes the list
// theirs. A project they may not see is never at their top level, whatever the list says. A page that keeps no top level
// (no page.top) gets the workspace rule, and every answer is as it was before the top level.
// Where the list is kept: on the person's own node, in its field top_level, wherever the hub's settable lists that
// field for a node (the shared record's top level revision: a list of node ids in the person's order, at most 32, none
// twice, null until they choose, [] for "chosen, none", seen and set by that person alone). There the view reads the
// node's list and no page's, an act answers one change that sets the whole list and expects the list as kept (null for
// a person who has not chosen), a project the person makes is put last by a second change of the same answer, and
// top.start, offered once they have chosen, sets null and so brings the starting set back. Where the hub does not list
// the field, or has refused it, the page keeps the list as before and an act's answer says what the page is to
// remember (change: page). The answer says which with top.kept, 'record' or 'page'.
// Where the server keeps no link (a server before links: offers(D, 'link', 'type') is false), nothing can say that a
// project is part of the workspace itself, and the starting set would be empty for everyone. There the starting set is
// every node of the kind project the person sees that is part of no other, by name, so that a person's first screen
// holds their projects; all says so.
// Where the hub answers which projects are at the person's top level, the page passes its answer as input.page.tree, and
// only while it holds a good one: { top: [node ids], others: [node ids] } (every other member is ignored). Where a top level
// exists, its ids are tree.top (as strings, none twice) filtered to the nodes the person sees, in that order; chosen, all and
// node are worked out as before, and so is stored for a person who has chosen, so that an act on the list answers the same
// change and expects the list as kept. For a person who has not chosen, stored is those ids too: their first act starts from
// the starting set they are shown.
// The other projects follow tree.others in its order; one that list does not hold comes after them, in the order it had; and
// one the list names that the view puts at the top or under another project stays where the view puts it. A tree whose
// top is not an array is ignored whole, and with no tree every answer is as it was.
// Returns { chosen, ids, stored, all } (ids: the shown top level; stored: the person's list as kept, ids not seen
// included; all: the starting set is every project, for want of links), or null when the page keeps none.
const TOP_RULE = 'Your top-level projects are those you chose, in your order; until you choose, they are the projects that are part of the workspace itself, and no instrument, body of code, data set or paper. A project that is part of another project is its subproject.';
const TOP_RULE_ALL = 'Your top-level projects are those you chose, in your order; until you choose, they are every project you can see, and no instrument, body of code, data set or paper.';
const pageTop = (C) => { const t = C.input && C.input.page && C.input.page.top; return t && typeof t === 'object' && !Array.isArray(t) ? t : null; };
const pageTree = (C) => { const t = C.input && C.input.page && C.input.page.tree; return t && typeof t === 'object' && Array.isArray(t.top) ? t : null; };
const byNodeName = (a, b) => byWords(a.name || NO_NAME, b.name || NO_NAME) || (a.id < b.id ? -1 : 1);
const TOP_MAX = 32;
const ownNode = (D) => (D && D.me && offers(D, 'node', 'top_level') ? [...D.nodes.values()].find((n) => n.member === D.me) || null : null);
function topOf(C) {
  if (C.top !== undefined) return C.top;
  const D = C.D, mine = ownNode(D), t = mine ? null : pageTop(C);
  if (!D || (!mine && !t)) return (C.top = null);
  const seen = new Map(seenNodes(D).map((n) => [n.id, n])), own = mine ? mine.topLevel : t[D.me], node = mine ? mine.id : '';
  const tree = pageTree(C), listed = (x) => { if (tree) { x.ids = [...new Set(tree.top.map(String))].filter((id) => seen.has(id)); if (!x.chosen) x.stored = x.ids; } return (C.top = x); };
  if (Array.isArray(own)) { const stored = [...new Set(own.map(String))]; return listed({ chosen: true, ids: stored.filter((id) => seen.has(id)), stored, all: false, node }); }
  const all = !offers(D, 'link', 'type'), inAnother = (id) => D.links.some((l) => l.kind === 'part_of' && l.from === id && l.to !== D.workspace.id && seen.has(l.to));
  const ids = [...seen.values()].filter((n) => (n.type || 'project') === 'project' && (all ? !inAnother(n.id) : inWorkspace(D, n.id))).sort(byNodeName).map((n) => n.id);
  return listed({ chosen: false, ids, stored: ids, all, node });
}
const isMain = (C, id) => { const top = topOf(C); return top ? top.ids.includes(id) : inWorkspace(C.D, id); };
// the act that takes the person's choice back, where the server keeps the list and they have chosen; a page that
// keeps the list forgets it itself
const topStart = (top) => (top.node && top.chosen ? act('top.start', top.node, {}, { words: 'Back to the starting top level' }) : null);
// a project's place at the person's top level, with the acts that change it; any right on the project is enough for
// each: { on, index, of, put, off, earlier, later }, the acts null where they do not apply
function topField(C, top, id, name) {
  const i = top.ids.indexOf(id), n = top.ids.length;
  return { on: i >= 0, index: i, of: n,
    put: i < 0 && !(top.node && top.chosen && top.stored.length >= TOP_MAX) ? act('top.put', id, {}, { words: `Put ${name} at your top level` }) : null,
    off: i >= 0 ? act('top.off', id, {}, { words: `Take ${name} off your top level` }) : null,
    earlier: i > 0 ? act('top.earlier', id, {}, { words: `Move ${name} earlier in your top level` }) : null,
    later: i >= 0 && i < n - 1 ? act('top.later', id, {}, { words: `Move ${name} later in your top level` }) : null };
}
// the person's top level after an act, as the page is to remember it: the act applied to the list as kept (a project
// moved earlier or later trades places with the nearest one the person sees)
function topAfter(C, name, item) {
  const top = topOf(C), list = [...top.stored], i = list.indexOf(item);
  if (name === 'top.put') { if (i < 0) list.push(item); }
  else if (name === 'top.off') { if (i >= 0) list.splice(i, 1); }
  else if (i >= 0) {
    const by = name === 'top.earlier' ? -1 : 1;
    let j = i + by; while (j >= 0 && j < list.length && !top.ids.includes(list[j])) j += by;
    if (j >= 0 && j < list.length) [list[i], list[j]] = [list[j], list[i]];
  }
  if (top.node) return { changes: list.length > TOP_MAX ? [] : [[{ kind: 'node', id: top.node, field: 'top_level', expected: top.chosen ? top.stored : null, value: list }]] };
  return { changes: [], page: { top: { ...pageTop(C), [C.D.me]: list } } };
}
// the view's terms in plain words, for a skin's key or legend: the same object in every answer
const TERMS = { ready: READY_WORDS, left: LEFT_WORDS, eachOther: EACH_OTHER_WORDS, main: MAIN_RULE };
const TERMS_TOP = { ...TERMS, main: TOP_RULE };
const topRule = (C) => (topOf(C).all ? TOP_RULE_ALL : TOP_RULE);
const termsOf = (C) => (topOf(C) ? { ...TERMS_TOP, main: topRule(C) } : TERMS);
// the person looking: their member id and name (or, with no shared records, the person a page's own map names)
const personAnswer = (C) => (C.D ? { member: C.D.me, name: C.D.myName || '' } : { member: '', name: loginName(C, ME(C)) || '' });
// a link read from each end: [from its from, from its to]; a kind the view does not know is read as its own word
const LINK_WORDS = { part_of: ['is part of', 'has as a part'], depends_on: ['depends on', 'is needed by'], feeds: ['feeds', 'is fed by'],
  calibrated_by: ['is calibrated by', 'calibrates'], tested_on: ['is tested on', 'tests'] };
const linkWords = (kind) => { const w = String(kind).replace(/_/g, ' '); return LINK_WORDS[kind] || [w, `is linked by "${w}" from`]; };
const TYPE_WORDS = { package: 'body of code' };
const MAY_WORDS = { see: 'You can see it, not change it', change: 'You can change its goals, tasks, notes and places', manage: 'You manage it: you can change it and decide who may see or change it' };
// the kinds of node, in the order the view offers them when a project is made, with a word for many of each
const TYPE_MANY = { project: 'projects', paper: 'papers', package: 'bodies of code', instrument: 'instruments', 'data set': 'data sets' };
// two projects linked both ways (other than as parts), in words
function eachOtherWords(a, b, ab, ba) {
  if (ab === 'depends_on' && ba === 'depends_on') return `${a} and ${b} depend on each other: each needs something from the other.`;
  return `${a} ${linkWords(ab)[0]} ${b}, and ${b} ${linkWords(ba)[0]} ${a}.`;
}
const plural = (n, one, many = one + 's') => `${n} ${n === 1 ? one : many}`;
const seenNodes = (D) => [...D.nodes.values()].filter((n) => !n.member && n.id !== D.workspace.id && n.type !== 'workspace' && n.type !== 'person' && levelOn(D, n.id) > 0);
// what a project is trying to reach and how far it is, in counts of goals and tasks; the names on tasks taken, never how
// many each person holds or finished
function projectState(C, sid) {
  const D = C.D, gs = goalsOf(C, sid), ts = D.tasks.filter((t) => t.node === sid && t.state !== 'dropped');
  const goals = { open: 0, met: 0, dropped: 0 };
  for (const g of gs) goals[g.state in goals ? g.state : 'open']++;
  const i = gs.findIndex((g) => g.state === 'open'), g = i >= 0 ? gs[i] : null;
  const aim = g ? { id: g.id, ord: ORD(i), title: g.title, metWhen: g.metWhen } : null;
  const live = ts.filter((t) => t.state !== 'done'), tasks = { open: live.filter((t) => t.state !== 'ready').length, ready: live.filter((t) => t.state === 'ready').length,
    done: ts.length - live.length, free: live.filter((t) => t.state !== 'ready' && !t.assignee).length, left: live.length,
    held: live.filter((t) => t.state !== 'ready' && t.assignee).length };
  const taken = [...new Set(live.map((t) => t.assignee).filter(Boolean))].map((m) => ({ member: m, name: memberName(C, m) })).sort((x, y) => byWords(x.name, y.name));
  // the counts as words, the tasks left split into parts that add up to them: Tasks: 3 left (1 ready to check, 1 taken
  // and not yet ready, 1 not yet taken), 1 done. A task ready to check is taken too, so taken names its person as well.
  const parts = (pairs) => pairs.filter(([n]) => n).map(([n, w]) => `${n} ${w}`).join(', ');
  const goalWords = gs.length ? `Goals: ${parts([[goals.open, 'open'], [goals.met, 'met'], [goals.dropped, 'dropped']])}.` : 'Goals: none yet.';
  const taskWords = !ts.length ? 'Tasks: none yet.' : `Tasks: ${tasks.left ? tasks.left + ' left (' + parts([[tasks.ready, 'ready to check'], [tasks.held, 'taken with no result yet'], [tasks.free, 'not yet taken']]) + ')' : 'none left'}, ${tasks.done || 'none'} done.`;
  const words = !gs.length && !ts.length ? 'No goals or tasks yet.' : goalWords + ' ' + taskWords;
  return { aim, aimWords: aim ? `First open goal: ${aim.title}${aim.metWhen ? ', met when ' + aim.metWhen : ''}.` : '', goals, tasks, taken,
    mine: live.filter((t) => t.assignee === D.me).length, words, goalWords, taskWords };
}
// a project's link to the workspace itself, with the action that ends it: { link, words, sentence, end }, or null. With
// the workspace rule these are the main projects; where a page keeps the person's own top level, the link is still a
// fact of the records for everybody, and says nothing of that person's top level.
function mainLinkOf(C, id) {
  const D = C.D, l = inWorkspace(D, id) ? D.links.find((x) => x.kind === 'part_of' && x.from === id && x.to === D.workspace.id) : null;
  return l ? { link: l.id, words: `is part of ${nodeWords(C, D.workspace.id)}`, sentence: linkSentence(C, l), end: endLinkAction(C, l) } : null;
}
const projects = (input, q) => projectsC(context(input), q || {});
function projectsC(C, q) {
  const D = C.D, out = { system: SYSTEM, ws: inSystem(C), word: C.word, shared: !!D, person: personAnswer(C), at: '', rule: topOf(C) ? topRule(C) : MAIN_RULE, main: [], others: [], othersWords: '', rows: [], projects: {},
    links: [], types: [], empty: '', make: D ? makeAction(C) : null, status: D ? statusOf(C) : [], terms: termsOf(C) };
  if (!D) { out.empty = C.link.gone ? GONE : `This page shows no shared records, so it cannot say which projects there are in ${SYSTEM}.`; return out; }
  const seen = new Map(seenNodes(D).map((n) => [n.id, n])), name = (id) => seen.get(id).name || NO_NAME;
  const asked = String(q.at || ''), here = seen.has(asked) ? asked : seen.has(asked.replace(/^shared:/, '')) ? asked.replace(/^shared:/, '') : sharedOf(C, asked);
  out.at = seen.has(here) ? here : '';
  // the links the person sees: both ends seen; a link to the workspace itself says main and is not listed
  const links = linkEnds(D).links.filter((l) => seen.has(l.to));
  // a link the other way between the same two, other than as parts: the two depend on each other (or are linked so)
  const pairOf = (l) => (l.kind === 'part_of' ? null : links.find((m) => m.kind !== 'part_of' && m.from === l.to && m.to === l.from) || null);
  const ref = (l, other, back) => ({ id: other, name: name(other), type: seen.get(other).type, link: l.id, kind: l.kind, words: linkWords(l.kind)[back ? 1 : 0], mutual: !!pairOf(l), end: endLinkAction(C, l) });
  const byName = (a, b) => byWords(a.name, b.name) || (a.id < b.id ? -1 : 1);
  for (const n of [...seen.values()].sort((a, b) => byWords(a.name || NO_NAME, b.name || NO_NAME) || (a.id < b.id ? -1 : 1))) {
    const may = String(D.rights.get(n.id).get(D.me)), from = links.filter((l) => l.from === n.id), to = links.filter((l) => l.to === n.id);
    out.projects[n.id] = { id: n.id, name: name(n.id), at: keyOfShared(C, n.id), type: n.type, typeWords: TYPE_WORDS[n.type] || n.type || 'project', main: isMain(C, n.id), here: n.id === out.at,
      may, mayWords: MAY_WORDS[may] || '', partOf: from.filter((l) => l.kind === 'part_of').map((l) => ref(l, l.to, false)).sort(byName),
      parts: to.filter((l) => l.kind === 'part_of').map((l) => ref(l, l.from, true)).sort(byName),
      dependsOn: from.filter((l) => l.kind !== 'part_of').map((l) => ref(l, l.to, false)).sort(byName),
      neededBy: to.filter((l) => l.kind !== 'part_of').map((l) => ref(l, l.from, true)).sort(byName), eachOther: [], makeLink: makeLinkAction(C, n.id), mainLink: mainLinkOf(C, n.id), state: projectState(C, n.id) };
    // the projects it is linked with both ways, once each, with the two links and a sentence that says so
    const each = new Map();
    for (const l of from) { const m = pairOf(l); if (m && !each.has(l.to)) each.set(l.to, { id: l.to, name: name(l.to), type: seen.get(l.to).type, links: [l.id, m.id], words: eachOtherWords(name(n.id), name(l.to), l.kind, m.kind) }); }
    out.projects[n.id].eachOther = [...each.values()].sort(byName);
  }
  const P = out.projects, ids = Object.keys(P), top = topOf(C);
  // the person's own top level, where the page keeps one: in their order, and each project's place in it with its acts
  out.main = top ? [...top.ids] : ids.filter((id) => P[id].main);
  if (top) for (const id of ids) P[id].top = topField(C, top, id, P[id].name);
  out.others = ids.filter((id) => !P[id].main && !P[id].partOf.length);
  const tree = pageTree(C);
  if (tree && Array.isArray(tree.others)) {   // the hub's order of the others; what it does not hold keeps its place after them
    const rank = new Map(); tree.others.map(String).forEach((id, i) => { if (!rank.has(id)) rank.set(id, i); });
    out.others = [...out.others.filter((id) => rank.has(id)).sort((a, b) => rank.get(a) - rank.get(b)), ...out.others.filter((id) => !rank.has(id))];
  }
  // the reading order: each main project with its subprojects under it, then the others. A project already placed, or a
  // main one met under another, is placed again with again (its subprojects not repeated there), and a project on a path
  // is not placed under itself, so every cycle of part_of ends
  // A row placed again says why, and where the project is listed in full.
  const placed = new Set(), firstUnder = new Map();
  const againWords = (id, under) => (P[id].main ? (top ? `${P[id].name} is at your top level and also part of ${P[under].name}; it is listed in full with your top-level projects.`
    : `${P[id].name} is a main project and also part of ${P[under].name}; it is listed in full with the main projects.`)
    : `${P[id].name} is also part of ${P[under].name}; it is listed in full ${firstUnder.get(id) ? 'under ' + P[firstUnder.get(id)].name : 'among the other projects'}.`);
  const lay = (id, depth, under, path) => {
    const again = placed.has(id) || (depth > 0 && P[id].main); if (!again) { placed.add(id); firstUnder.set(id, under); }
    out.rows.push({ id, depth, under, again, words: again ? againWords(id, under) : '' });
    if (!again) for (const r of P[id].parts) if (!path.has(r.id)) lay(r.id, depth + 1, id, new Set([...path, r.id]));
  };
  for (const id of out.main) lay(id, 0, '', new Set([id]));
  for (const id of out.others) lay(id, 0, '', new Set([id]));
  // a project under none of these (a cycle of part_of that reaches no main project) is among the others
  for (const id of ids) if (!placed.has(id)) { out.others.push(id); lay(id, 0, '', new Set([id])); }
  out.othersWords = out.others.length ? (out.main.length ? (top ? 'Other projects you can see, not at your top level:' : 'Other projects you can see, not part of any project above:') : 'The projects you can see:') : '';
  // what the person's top level is, in words: theirs, or the starting set until they choose
  if (top) out.top = { chosen: top.chosen, kept: top.node ? 'record' : 'page', start: topStart(top), words: !top.chosen ? (!top.ids.length ? 'Put a project at your top level and the choice is yours; only you see it.'
      : (top.all ? 'These are all the projects you can see, until you choose your own.' : 'These are the main projects until you choose your own.') + ' Put a project here, take one off or move one, and the choice is yours; only you see it.')
    : top.ids.length ? 'Your top-level projects, in the order you chose. Only you see this choice.' : 'No project is at your top level. Any project you can see may be put there.' };
  out.links = links.map((l) => { const [w, b] = linkWords(l.kind), m = pairOf(l); return { id: l.id, from: l.from, to: l.to, kind: l.kind, words: w, backWords: b, sentence: `${name(l.from)} ${w} ${name(l.to)}.`,
    pair: m ? m.id : '', pairWords: m ? eachOtherWords(name(l.from), name(l.to), l.kind, m.kind) : '' }; });
  // the kinds of node among them, for a skin that groups or orders by kind: the view's kinds in the order it offers them,
  // then any other by name; the view decides no grouping
  const kinds = [...new Set(ids.map((id) => P[id].type))].sort((a, b) => ((KINDS.indexOf(a) + 1 || 99) - (KINDS.indexOf(b) + 1 || 99)) || byWords(a, b));
  out.types = kinds.map((type) => ({ type, words: TYPE_WORDS[type] || type || 'project', many: TYPE_MANY[type] || (type || 'project') + 's', ids: ids.filter((id) => P[id].type === type),
    main: out.main.filter((id) => P[id].type === type) }));
  if (!ids.length) out.empty = `You can see no project in ${inSystem(C)} yet.`;
  return out;
}

// the private list alone: the person's own node, with what they may do there
function privateList(input, q = {}) {
  const C = context(input), sid = privateSid(C); if (!sid) return null;
  const items = itemsOf(C, { id: 'shared:' + sid, private: true });
  const mine = q.mine !== false;
  return { project: sid, name: 'Private', words: PRIVATE_WORDS, add: addTaskAction(C, sid), open: items.filter((x) => !x.done && (!mine || isMine(C, x))).map((x) => taskOf(C, x)),
    done: items.filter((x) => x.done).map((x) => taskOf(C, x)) };
}

// ------------------------------------------------------------------------------------------------ changes
// Each set expects the value the page shows (records, waiting changes and the page's own), so two people changing one
// field from the same value give one applied and one conflict. ids: new records' ids, taken in order.
function shownValue(D, kind, id, field) {
  if (kind === 'pointer') { for (const n of D.nodes.values()) { const p = n.pointers.find((x) => x.id === id); if (p) return { type: p.kind, address: p.address, role: p.role, state: p.stateField }[field] || null; } return null; }
  if (kind === 'goal') { const g = D.goals.find((x) => x.id === id); return g ? ({ node: g.node, title: g.title, met_when: g.metWhen, order: g.order, state: g.state }[field] ?? null) : null; }
  if (kind === 'note') { const n = D.notes.find((x) => x.id === id); return n ? ({ node: n.node, on: n.on, text: n.text }[field] ?? null) : null; }
  if (kind === 'link') { const l = D.linksAll.find((x) => x.id === id); return l ? ({ node: l.from, to: l.to, type: l.kind, state: l.stateField }[field] ?? null) : null; }
  const t = D.tasks.find((x) => x.id === id);
  return t ? ({ node: t.node, title: t.title, state: t.state, assignee: t.assignee, date: t.date, goal: t.goal, done_when: t.doneWhen, by_person: t.byPerson || null, result: t.result }[field] ?? null) : null;
}
const TASK_FIELDS = ['state', 'assignee', 'date', 'goal', 'done_when', 'by_person', 'result'];
// The sets of each change, from the digest: the page's own functions (SharedRecords) and the actions below use them.
const make = {
  // a new task: its words, who is to do it, a target date, its goal, what done means, kept for a person
  addTask(D, { node, title, assignee, date, goal, doneWhen, byPerson }, ids) {
    const id = ids[0], set = (field, value) => ({ kind: 'task', id, field, expected: null, value });
    const sets = [set('node', node), set('title', String(title)), set('state', 'open')];
    if (blank(assignee)) sets.push(set('assignee', assignee));
    if (blank(date)) sets.push(set('date', date));
    if (blank(goal)) sets.push(set('goal', goal));
    if (blank(doneWhen)) sets.push(set('done_when', String(doneWhen)));
    if (byPerson) sets.push(set('by_person', true));
    return [sets];
  },
  // a private task given to a project: one change makes it there, a new record, and closes the private one
  giveTask(D, t, node, ids) {
    const id = ids[0], set = (field, value) => ({ kind: 'task', id, field, expected: null, value });
    const sets = [set('node', node), set('title', t.title), set('state', 'open')];
    if (blank(t.assignee)) sets.push(set('assignee', t.assignee));
    if (blank(t.date)) sets.push(set('date', t.date));
    if (blank(t.doneWhen)) sets.push(set('done_when', t.doneWhen));
    if (t.byPerson) sets.push(set('by_person', true));
    sets.push({ kind: 'task', id: t.id, field: 'state', expected: blank(shownValue(D, 'task', t.id, 'state')), value: 'dropped' });
    return [sets];
  },
  setTask(D, id, field, value) {
    if (!TASK_FIELDS.includes(field)) throw new Error('not a field this page changes: ' + field);
    return [[{ kind: 'task', id, field, expected: blank(shownValue(D, 'task', id, field)), value: blank(value) }]];
  },
  // several fields of one record in one change, each whose value differs from the one shown; none when nothing differs
  setFields(D, kind, id, values) {
    const sets = Object.entries(values).map(([field, value]) => ({ kind, id, field, expected: blank(shownValue(D, kind, id, field)), value: blank(value) })).filter((s) => !same(s.expected, s.value));
    return sets.length ? [sets] : [];
  },
  // a new goal of a node, after its others (order one past the largest)
  addGoal(D, { node, title, metWhen }, ids) {
    const id = ids[0], set = (field, value) => ({ kind: 'goal', id, field, expected: null, value });
    const orders = D.goals.filter((g) => g.node === node).map((g, i) => (g.order !== null ? g.order : i + 1));
    const sets = [set('node', node), set('title', String(title)), set('state', 'open'), set('order', orders.length ? Math.max(...orders) + 1 : 1)];
    if (blank(metWhen)) sets.splice(2, 0, set('met_when', String(metWhen)));
    return [sets];
  },
  // a goal moved up (-1) or down (+1): every goal of the node numbered 1, 2, ... in the new order, each set only where
  // its number changes
  moveGoal(D, id, by) {
    const g = D.goals.find((x) => x.id === id); if (!g) return [];
    const order = D.goals.filter((x) => x.node === g.node), i = order.indexOf(g), j = i + by;
    if (j < 0 || j >= order.length) return [];
    [order[i], order[j]] = [order[j], order[i]];
    const sets = order.map((x, k) => ({ kind: 'goal', id: x.id, field: 'order', expected: blank(shownValue(D, 'goal', x.id, 'order')), value: k + 1 })).filter((s) => !same(s.expected, s.value));
    return sets.length ? [sets] : [];
  },
  addNote(D, { node, on, text: words }, ids) { const id = ids[0], set = (field, value) => ({ kind: 'note', id, field, expected: null, value }); return [[set('node', node), set('on', on), set('text', String(words))]]; },
  setNote(D, id, words) { return [[{ kind: 'note', id, field: 'text', expected: blank(shownValue(D, 'note', id, 'text')), value: blank(words) }]]; },
  // a new project: its type and name, and the places it points at, in one change while the sets fit (32), the node's first
  makeProject(D, { type, name, places = [] }, ids) {
    const id = ids[0], set = (field, value) => ({ kind: 'node', id, field, expected: null, value }), changes = [[set('type', String(type)), set('name', String(name))]];
    places.forEach((p, k) => { const sets = placeSets(id, p, ids[k + 1]); if (changes.at(-1).length + sets.length > 32) changes.push([]); changes.at(-1).push(...sets); });
    return changes;
  },
  // a new link: the node it starts at, the node it ends at and its kind, together in one change (the server refuses them apart)
  makeLink(D, { node, to, type }, ids) { const id = ids[0], set = (field, value) => ({ kind: 'link', id, field, expected: null, value }); return [[set('node', node), set('to', to), set('type', type)]]; },
  // a link ended: it no longer holds, or was a mistake; it stays in the records
  endLink(D, id) { return [[{ kind: 'link', id, field: 'state', expected: blank(shownValue(D, 'link', id, 'state')), value: 'ended' }]]; },
  addPlace(D, node, place, ids) { return [placeSets(node, place, ids[0])]; },
  // a place changed: each of its type, address or role given whose value differs from the one shown
  setPlace(D, id, values) {
    const sets = ['type', 'address', 'role'].filter((f) => f in values).map((f) => ({ kind: 'pointer', id, field: f, expected: blank(shownValue(D, 'pointer', id, f)), value: blank(values[f]) }))
      .filter((s) => !same(s.expected, s.value));
    return sets.length ? [sets] : [];
  },
  // a place ended (the project no longer uses what is there) or brought back; it stays in the records
  endPlace(D, id, ended) { return [[{ kind: 'pointer', id, field: 'state', expected: blank(shownValue(D, 'pointer', id, 'state')), value: ended ? 'ended' : 'active' }]]; },
  // the maker of a conflict chooses: either way a new change of the field, expecting the stored value, ends it
  choose(D, c, mine) { return [[{ kind: c.kind, id: c.id, field: c.field, expected: c.theirs, value: mine ? c.mine : c.theirs }]]; },
};
function placeSets(node, { kind, address, role }, id) {
  const set = (field, value) => ({ kind: 'pointer', id, field, expected: null, value });
  return [set('node', node), set('type', String(kind)), set('address', String(address)), ...(blank(role) ? [set('role', String(role))] : [])];
}
// what an address of each type is, for a person typing one
const FORM_WORDS = { repository: 'its git remote, or host/owner/name, such as github.com/owner/tool',
  folder: 'its whole path from /, on a file system the members share, such as /srv/shared/beads (not from ~, since homes differ between people)',
  slack: "its Slack workspace's id and the channel's id, joined by /, such as T0123ABCD/C0456EFGH", page: 'its whole address, from https:// or http://' };
const NOUN = { repository: 'a repository', folder: 'a folder', slack: 'a Slack channel', page: 'a web page' };
// The change an action makes, from what the person entered: { changes: [[set, ...], ...] } (none when nothing differs),
// or { why, input } with the plain sentence why not and the input it is about. The action is checked against the view:
// one the person may not take is answered why not, never sent.
function change(input, action, entered = {}, ids = []) {
  const C = context(input), D = C.D, name = action && action.name, item = action && action.item;
  if (!D) return { why: 'This page shows no shared records now, so it changes none.', input: '' };
  const why = (w, field = '') => ({ why: w, input: field });
  const offered = findAction(C, action);
  if (!offered) return why('This is not an action you may take here now.');
  const e = (k) => (entered[k] === undefined ? (offered.inputs[k] || {}).value : entered[k]);
  const str = (k) => String(e(k) ?? '').trim();
  let changes;
  if (name === 'task.add') {
    const title = str('title'); if (!title) return why('Write what is to be done first.', 'title');
    const long = tooLong(title); if (long) return why(long, 'title');
    const doneWhen = 'done_when' in offered.inputs ? str('done_when') : '', long2 = doneWhen && tooLong(doneWhen, 'what done means'); if (long2) return why(long2, 'done_when');
    const assignee = 'assignee' in offered.inputs ? (choiceOk(offered.inputs.assignee, e('assignee')) ? e('assignee') : null) : D.me;
    if (assignee === null) return why('This person may not be given a task here.', 'assignee');
    const goal = 'goal' in offered.inputs ? e('goal') : ''; if (goal && !choiceOk(offered.inputs.goal, goal)) return why('This goal is not one a task here may be put under.', 'goal');
    const date = str('date'); if (date && !dayParts(date)) return why('This is not a date.', 'date');
    changes = make.addTask(D, { node: item, title, assignee, date, goal, doneWhen, byPerson: 'by_person' in offered.inputs && !!e('by_person') }, ids);
  } else if (name === 'task.done' || name === 'task.reopen') changes = make.setTask(D, item, 'state', name === 'task.done' ? 'done' : 'open');
  else if (name === 'task.take') changes = make.setTask(D, item, 'assignee', D.me);
  else if (name === 'task.assign') { const v = e('assignee') || ''; if (!choiceOk(offered.inputs.assignee, v)) return why('This person may not be given this task.', 'assignee'); changes = make.setTask(D, item, 'assignee', v); }
  else if (name === 'task.date') { const v = str('date'); if (v && !dayParts(v)) return why('This is not a date.', 'date'); changes = make.setTask(D, item, 'date', v); }
  else if (name === 'task.give') {
    const to = e('to'); if (!choiceOk(offered.inputs.to, to)) return why('This task cannot go there.', 'to');
    const t = D.tasks.find((x) => x.id === item); changes = make.giveTask(D, { id: t.id, title: t.title, assignee: t.assignee, date: t.date, doneWhen: t.doneWhen, byPerson: t.byPerson }, to, ids);
  } else if (name === 'task.goal') { const v = e('goal') || ''; if (!choiceOk(offered.inputs.goal, v)) return why('This goal is not one this task may be put under.', 'goal'); changes = make.setTask(D, item, 'goal', v); }
  else if (name === 'task.keep') changes = make.setTask(D, item, 'by_person', e('on') ? true : null);
  else if (name === 'task.doneWhen') { const v = str('text'), long = tooLong(v, 'what done means'); if (long) return why(long, 'text'); changes = make.setTask(D, item, 'done_when', v); }
  else if (name === 'task.ready') {
    const r = str('result'); if (!r) return why("Say where its result is first: its address, or its folder's path.", 'result');
    const long = tooLong(r, "a result's address"); if (long) return why(long, 'result');
    changes = make.setFields(D, 'task', item, { state: 'ready', result: r });
  } else if (name === 'task.unready') changes = make.setTask(D, item, 'state', 'open');
  else if (name === 'goal.add' || name === 'goal.change') {
    const title = str('title'), met = 'met_when' in offered.inputs ? str('met_when') : null;
    if (!title) return why('Write what the project is to achieve first.', 'title');
    const long = tooLong(title, "a goal's words") || (met && tooLong(met, 'what a goal is measured by')); if (long) return why(long, tooLong(title, "a goal's words") ? 'title' : 'met_when');
    changes = name === 'goal.add' ? make.addGoal(D, { node: item, title, metWhen: met }, ids) : make.setFields(D, 'goal', item, met !== null ? { title, met_when: met } : { title });
  } else if (name === 'goal.up' || name === 'goal.down') changes = make.moveGoal(D, item, name === 'goal.up' ? -1 : 1);
  else if (name === 'goal.met' || name === 'goal.drop' || name === 'goal.reopen') changes = make.setFields(D, 'goal', item, { state: { 'goal.met': 'met', 'goal.drop': 'dropped', 'goal.reopen': 'open' }[name] });
  else if (name === 'note.add' || name === 'note.change') {
    const words = str('text'); if (!words) return why('Write the words first.', 'text');
    const long = tooLong(words, "a note's words"); if (long) return why(long, 'text');
    const on = item, node = name === 'note.add' ? (D.goals.find((g) => g.id === on) || D.tasks.find((t) => t.id === on) || {}).node : '';
    changes = name === 'note.add' ? make.addNote(D, { node, on, text: words }, ids) : make.setNote(D, item, words);
  } else if (name === 'note.takeBack') changes = make.setNote(D, item, null);
  else if (name === 'conflict.theirs' || name === 'conflict.mine') { const c = D.conflicts.find((y) => y.key === item); changes = make.choose(D, c, name === 'conflict.mine'); }
  else if (name === 'project.make') {
    const type = e('type'); if (!choiceOk(offered.inputs.type, type)) return why('This is not a kind of project.', 'type');
    const nm = str('name'), long = tooLong(nm, "a project's name");
    if (!nm) return why('Write its name first.', 'name');
    if (long) return why(long, 'name');
    changes = make.makeProject(D, { type, name: nm }, ids);
  } else if (name === 'link.make') {
    const v = e('link'), pick = offered.inputs.link.choices.find((c) => c.value === v);
    if (!pick) return why('This is not something this project may be linked to.', 'link');
    changes = make.makeLink(D, { node: item, to: pick.to, type: pick.type }, ids);
  } else if (name === 'link.end') changes = make.endLink(D, item);
  else if (name === 'top.start') { const top = topOf(C); changes = [[{ kind: 'node', id: top.node, field: 'top_level', expected: top.stored, value: null }]]; }
  else if (name.startsWith('top.')) { const after = topAfter(C, name, item); if (after.page) return after; changes = after.changes; }
  else if (name === 'place.add' || name === 'place.change') {
    const type = e('type'), typed = str('address'), long = tooLong(typed, "a place's address");
    if (!typed) return why(`Write its address first: ${FORM_WORDS[type] || 'any words that say where it is'}.`, 'address');
    if (long) return why(long, 'address');
    const address = addressOf(type, typed);
    if (!address) return why(`This is not an address of ${NOUN[type] || 'this kind'}. Write ${FORM_WORDS[type]}.`, 'address');
    const role = name === 'place.add' && e('role') === USUAL ? usualRole(type) : e('role') || '';
    changes = name === 'place.add' ? make.addPlace(D, item, { kind: type, address, role }, ids) : make.setPlace(D, item, { type, address, role });
  } else if (name === 'place.end' || name === 'place.back') changes = make.endPlace(D, item, name === 'place.end');
  else if (name === 'refusal.dismiss') return { changes: [], dismiss: item };
  else return why('This is not an action you may take here now.');
  for (const sets of changes) { const w = unsendable(input, sets); if (w) return why(w, ''); }
  // a project the person makes starts at their own top level, last, where the page keeps one: it is made as part of
  // nothing, since a link is made apart
  if (name === 'project.make' && topOf(C)) { const after = topAfter(C, 'top.put', ids[0]); return after.page ? { changes, page: after.page } : { changes: [...changes, ...after.changes] }; }
  return { changes };
}
const choiceOk = (spec, v) => !!spec && spec.choices.some((c) => c.value === (v ?? ''));
// the action as the view offers it now to this person, or null: an action not offered is never sent
function findAction(C, a) {
  if (!a || !a.name) return null;
  const D = C.D, name = a.name, item = a.item, pick = (list) => (list || []).find((x) => x && x.name === name && x.item === item && (x.under || '') === (a.under || '')) || null;
  const task = D.tasks.find((t) => t.id === item && t.state !== 'dropped'), goal = D.goals.find((g) => g.id === item);
  const note = D.notes.find((n) => n.id === item), pointer = [...D.nodes.values()].flatMap((n) => n.pointers.map((p) => [n.id, p])).find(([, p]) => p.id === item);
  if (name === 'task.add') return pick([addTaskAction(C, item, a.under && D.goals.some((g) => g.id === a.under && g.node === item) && offers(D, 'task', 'goal') ? a.under : '')]);
  if (name === 'goal.add') return pick([addGoalAction(C, item)]);
  if (name === 'project.make') return pick([makeAction(C)]);
  if (name === 'link.make') return pick([makeLinkAction(C, item)]);
  if (name === 'top.start') { const top = topOf(C); return top && item === top.node ? topStart(top) : null; }
  if (name.startsWith('top.')) { const top = topOf(C), n = top && seenNodes(D).find((x) => x.id === item); return n ? pick(Object.values(topField(C, top, item, n.name || NO_NAME)).filter((x) => x && x.name)) : null; }
  if (name === 'link.end') { const l = linkEnds(D).links.find((x) => x.id === item); return l ? pick([endLinkAction(C, l)]) : null; }
  if (name === 'place.add') return D.nodes.has(item) ? pick([addPlaceAction(C, item)]) : null;
  if (name.startsWith('place.')) return pointer ? pick(placeActions(C, pointer[0], pointer[1])) : null;
  if (name === 'note.add') return task ? pick(taskOf(C, sharedItem(C, task)).actions) : goal ? pick(goalActions(C, goal)) : null;
  if (name === 'note.change' || name === 'note.takeBack') return note ? pick(noteOf(C, note, note.node).actions) : null;
  if (name.startsWith('task.')) return task ? pick(taskOf(C, sharedItem(C, task)).actions) : null;
  if (name.startsWith('goal.')) return goal ? pick(goalActions(C, goal)) : null;
  if (name.startsWith('conflict.')) { const c = D.conflicts.find((y) => y.key === item); return c ? pick(conflictActions(c)) : null; }
  if (name === 'refusal.dismiss') return pick(statusOf(C).flatMap((x) => x.actions || []));
  return null;
}
// What came of an action, in words, for the person: outcome { known } when the hub took it (known: it said so), or
// { error } with the words of its refusal. '' when nothing is to be said beyond what the page then shows.
function said(input, action, entered = {}, outcome = {}) {
  const C = context(input), name = action && action.name, e = (k) => String(entered[k] ?? '').trim();
  const unsure = 'Ship of Tools did not say whether it kept it; this page looks for it and does not send it again.';
  if (outcome.error) return outcome.error;
  if (name === 'task.add') { const title = e('title'); return outcome.known ? (C.D && isPrivateNode(C, action.item) ? 'Added, private: ' : 'Added: ') + title : `Sent: ${title}. ${unsure}`; }
  if (name === 'task.give') {
    const to = entered.to, t = C.D && C.D.tasks.find((x) => x.id === action.item), words = (outcome.text || (t && t.title) || '');
    return outcome.known ? 'Given to ' + sharedName(C, to) + ': ' + words : 'Sent to ' + sharedName(C, to) + ': ' + words + '. Ship of Tools did not say whether it kept it; this page looks for it.';
  }
  if (name === 'project.make') { const nm = e('name'); return outcome.known ? `Made: ${nm}. ${C.D && topOf(C) ? 'It is last at your top level' : 'It is listed below'}, and Add a task can now put tasks in it.` : `Sent: ${nm}. ${unsure}`; }
  if (name && name.startsWith('top.') && C.D) {
    const n = C.D.nodes.get(action.item), nm = (n && n.name) || NO_NAME;
    return { 'top.put': `Put at your top level: ${nm}.`, 'top.off': `Taken off your top level: ${nm}.`, 'top.earlier': `Moved earlier in your top level: ${nm}.`, 'top.later': `Moved later in your top level: ${nm}.`, 'top.start': 'Your top level is the starting set again.' }[name] || '';
  }
  if (name === 'link.make' && C.D) {
    const [kind, ...to] = String(entered.link ?? '').split(':'), words = linkSentence(C, { from: action.item, to: to.join(':'), kind });
    return outcome.known ? `Linked: ${words}.` : `Sent: ${words}. ${unsure}`;
  }
  if (name === 'link.end' && C.D) { const l = C.D.linksAll.find((x) => x.id === action.item), words = l ? linkSentence(C, l) : 'the link'; return outcome.known ? `Ended: ${words}. It is no longer shown.` : `Sent: the end of ${words}. ${unsure}`; }
  if (name === 'place.add' || name === 'place.change') { const address = addressOf(entered.type, e('address')); return outcome.known === false ? `Sent the place ${address}. ${unsure}` : ''; }
  if (name === 'place.end' || name === 'place.back') return outcome.known === false ? `Sent. ${unsure}` : '';
  return '';
}
// the kinds and fields a server refused as unknown, as the page then remembers them
const learned = (input) => { const D = digest(input); return D ? D.notTaken : (input.page && input.page.notTaken) || []; };

const API = { SYSTEM, PRIVATE_WORDS, GONE, KNOWN_STATE, MAIN_RULE, TOP_RULE, digest, project, list, projects, privateList, change, said, learned, make, offers, takes: (D, k, f) => !!D && takes(D, k, f),
  levelOn, canChange, canMake, assignable, nameOf: nameIn, isNew, addressOf, sameAddress, mapPlaces, placeHolds, tooLong, resultLink, unsendable,
  // which project a map entry shows
  ties: (input) => { const C = context(input); return { toMap: [...C.toMap], fromMap: [...C.fromMap], also: [...C.also] }; },
  sharedOf: (input, id) => sharedOf(context(input), id) };
if (typeof module === 'object' && module.exports) module.exports = API;
else root.ProjectsView = API;
})(typeof globalThis !== 'undefined' ? globalThis : this);
