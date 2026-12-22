// Talking to the hub: the page channel's verbs shared.read, shared.change and shared.dismiss, as Ship of Tools answers
// them (listed below). It draws nothing and holds no rule of what a person is shown; it
// keeps what the page remembers between reads (the last whole answer, the changes it sent that no answer holds yet, the
// person's dismissals, changes found not kept, whether the last read reached anything), and gives it to the view
// (view.js) as its input. The one call that reaches the hub is post(body, ms) -> { status, answer }, given by
// the page (a fetch to its own address) or by a test (scripted answers), with now() and newId() beside it. It runs in a
// page (window.ProjectsLink) and under node (module.exports) alike.
//
//   shared.read { after? }  -> { ok, revision, unchanged: true, connected }  when nothing moved since `after`, else the
//                              whole answer: { ok, revision, connected, connection_changed_at, workspace, me: { member, name },
//                              records, names, waiting, conflicts, refused, settable (revision 8) }
//                              refused: 403 no_shared_scope, 409 not_joined, 503 server_busy; 503 handler_timeout
//                              (no answer in 5 s). One read is in flight at a time, for the whole page.
//   shared.change { sets: [{ kind, id, field, expected, value }] } -> { ok, change_id, revision }
//                              refused: 400 bad_change, 403, 409 not_joined or outbox_full, 413, 503 server_busy.
//                              Not known: 503 handler_timeout or 500 handler_error, after which the change may have
//                              been queued. It is never sent again; reads look for it by its sets.
//   shared.dismiss { change_id } -> { ok, revision }   the person has seen a refused change: it leaves `refused`
(function (root) {
'use strict';
const LOOK_MS = 10000;   // twice the hub's 5 s: a change it timed out on is in its answers by then, or was not kept
const same = (x, y) => JSON.stringify(x ?? null) === JSON.stringify(y ?? null);
const sameSets = (a, b) => Array.isArray(a) && a.length === b.length && a.every((x, i) => ['kind', 'id', 'field', 'expected', 'value'].every((k) => same(x[k], b[i][k])));
// whether an answer holds a change the hub did not answer: waiting, refused, or each set applied (in the records, or
// in a change the server answered that the hub still lists as waiting with answered: true, which holds only the sets
// the server applied) or a conflict of it
function holds(a, sets) {
  if ((a.waiting || []).some((c) => sameSets(c.sets, sets)) || (a.refused || []).some((c) => sameSets(c.sets, sets))) return true;
  const applied = (a.waiting || []).filter((c) => c.answered === true).flatMap((c) => c.sets || []);
  return sets.every((x) => {
    const r = (a.records || []).find((y) => y.kind === x.kind && y.id === x.id);
    return (r && same((r.fields || {})[x.field], x.value)) || applied.some((y) => y.kind === x.kind && y.id === x.id && y.field === x.field && same(y.value, x.value))
      || (a.conflicts || []).some((c) => c.kind === x.kind && c.id === x.id && c.field === x.field && same(c.mine, x.value));
  });
}

function create({ post, now = () => Date.now(), newId }) {
  // raw: the last whole answer; local: changes this page sent that no whole answer yet holds (an answer whose revision is
  // at least the change's holds it), so a second edit expects what the first set; dismissed: refused changes this page
  // has dismissed, hidden until an answer no longer holds them (again: those whose dismissal got no answer, sent once
  // more while an answer still holds them); lost: changes the hub did not answer and reads made well after do not hold;
  // away: the last read reached nothing at all (Ship of Tools ended or was started again).
  const S = { raw: null, local: [], readAt: 0, dismissed: new Set(), again: new Set(), lost: [], reading: null, away: false };
  // Answers { state: 'shared', answer, fresh } with a workspace joined (fresh: false when nothing moved); { state:
  // 'none', why } when this page has none (no page channel, no shared right, a Ship of Tools without the verbs, or none
  // joined); { state: 'error', why } when the question failed this time, so the page keeps what it showed.
  function read() { return S.reading || (S.reading = readOnce().finally(() => { S.reading = null; })); }
  async function readOnce() {
    let r; const startedAt = now();
    try { r = await post(S.raw ? { verb: 'shared.read', after: S.raw.revision } : { verb: 'shared.read' }, 30000); }
    catch (err) { S.away = err.name !== 'AbortError'; return { state: 'error', why: err.name === 'AbortError' ? 'Ship of Tools did not answer in time.' : 'This page cannot reach Ship of Tools.' }; }
    S.away = false;
    const a = r.answer || {};
    if (r.status === 404 || r.status === 405) return forget('channel');
    if (r.status === 403 && a.code === 'no_shared_scope') return forget('scope');
    if (r.status === 409 && a.code === 'not_joined') return forget('joined');
    if (r.status === 503 || r.status >= 500) return { state: 'error', why: a.error || 'Ship of Tools is busy.' };
    if (r.status !== 200) return forget('verb');
    if (a.ok !== true) return { state: 'error', why: a.error || 'Ship of Tools refused the question.' };
    if (a.unchanged === true && S.raw && a.revision === S.raw.revision) {
      S.readAt = now();
      const looking = S.local.filter((l) => l.unknown).length;
      lookFor(S.raw, startedAt);
      if (a.connected === S.raw.connected && looking === S.local.filter((l) => l.unknown).length) return { state: 'shared', answer: S.raw, fresh: false };
      S.raw.connected = a.connected;
    } else {
      if (!Array.isArray(a.records) || !Number.isInteger(a.revision)) return forget('verb');   // not these verbs
      S.raw = a; S.readAt = now();
      S.local = S.local.filter((l) => !(l.revision <= a.revision));
      for (const id of S.dismissed) if (!(a.refused || []).some((x) => x.change_id === id)) { S.dismissed.delete(id); S.again.delete(id); }
      for (const id of S.again) { S.again.delete(id); Promise.resolve().then(() => post({ verb: 'shared.dismiss', change_id: id }, 8000)).catch(() => {}); }   // a second dismissal is harmless
    }
    lookFor(S.raw, startedAt);
    return { state: 'shared', answer: S.raw, fresh: true };
  }
  // A change the hub did not answer is looked for in each answer by its sets (the page never learned its id). Found, it is
  // the answer's; not found in an answer to a read sent LOOK_MS after, it was not kept.
  function lookFor(a, startedAt) {
    S.local = S.local.filter((l) => {
      if (!l.unknown || holds(a, l.sets)) return !l.unknown;
      if (startedAt < l.unknown + LOOK_MS) return true;
      S.lost.push({ key: 'lost:' + newId(), code: 'not_kept', words: '', sets: l.sets }); return false;
    });
  }
  function forget(why) { S.raw = null; S.local = []; return { state: 'none', why }; }
  // Sends one change. Answers its id, or '' when the hub's answer said nothing of it (a timeout, a fault of the hub, or no
  // answer at all): then the change may be queued, so it is never sent again; it stays laid over, marked, until a read
  // finds it. A refusal throws, with the change dropped.
  async function send(sets) {
    const mine = { sets, revision: Infinity };
    S.local.push(mine);
    let r;
    try { r = await post({ verb: 'shared.change', sets }, 8000); } catch (_) { r = { status: 0, answer: null }; }
    const a = r.answer || {};
    if (r.status === 200 && a.ok === true) { mine.revision = Number.isInteger(a.revision) ? a.revision : Infinity; return String(a.change_id || ''); }
    if (r.status === 0 || (r.status === 503 && a.code === 'handler_timeout') || (r.status === 500 && a.code === 'handler_error')) { mine.unknown = now(); return ''; }
    S.local = S.local.filter((l) => l !== mine);
    throw new Error(r.status === 413 ? 'The change is too long to send.' : a.error || 'Ship of Tools did not keep the change.');
  }
  // the person has seen a refused change; it goes from the page at once. A dismissal the hub did not answer is sent once
  // more if the next answer still holds the change (a second is harmless); one of a change not kept is this page's own.
  async function dismiss(changeId) {
    if (changeId.startsWith('lost:')) { S.lost = S.lost.filter((x) => x.key !== changeId); return; }
    S.dismissed.add(changeId);
    const r = await post({ verb: 'shared.dismiss', change_id: changeId }, 8000).catch(() => ({ status: 0, answer: null })), a = r.answer || {};
    if (r.status === 200 && a.ok) return;
    if (r.status === 0 || (r.status === 503 && a.code === 'handler_timeout') || (r.status === 500 && a.code === 'handler_error')) { S.again.add(changeId); return; }
    S.dismissed.delete(changeId); throw new Error(a.error || 'Ship of Tools did not take the dismissal; try again.');
  }
  return {
    read, send, dismiss,
    // the hub's last whole answer, and what the page remembers, as the view takes them (page.notTaken is the page's own)
    raw: () => S.raw,
    page: () => ({ local: S.local.map((l) => ({ sets: l.sets, revision: l.revision === Infinity ? null : l.revision, unknown: l.unknown || 0 })), lost: S.lost.slice(), dismissed: [...S.dismissed] }),
    readAt: () => S.readAt, away: () => S.away,
  };
}
const API = { create, holds, LOOK_MS };
if (typeof module === 'object' && module.exports) module.exports = API;
else root.ProjectsLink = API;
})(typeof globalThis !== 'undefined' ? globalThis : this);
