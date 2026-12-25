// An invented hub for the check of the projects page (page-check.mjs): the Tarn lab, a workspace of
// a few made-up nodes with two people, and a stand-in for Ship of Tools' page channel that answers the page's POSTs in the
// shapes link.js documents (shared.read, shared.change, shared.dismiss), the Queue's (states, goto) and the window's
// (select, which it keeps). Every name in it is invented. It runs under node: a check imports { world, hub }.
//   world({ links: true })  the records and the settable fields; with links: false the record has no link kind, as an
//                           older hub's has none, and no link record; with top: true the settable lists top_level
//                           for a node, as a server that keeps each person's top level on their own node does
//   hub(options)            { channel, ... } and the state a check changes and reads: see the head of hub(); with tree: true the hub
//                           also answers the verb shared.projects, as a hub that has it does, and without it answers that verb as an
//                           older hub answers any verb it does not know (status 400)
const ME = { member: 'm-gardener', name: 'Gardener' }, OTHER = { member: 'm-helper', name: 'Helper' };
const WS = 'ws-tarn';
const SETTABLE = { node: ['type', 'name', 'state'], pointer: ['node', 'type', 'address', 'path', 'role', 'state'], right: ['node', 'holder', 'level'], member: ['name'],
  goal: ['node', 'title', 'met_when', 'order', 'state'], task: ['node', 'title', 'done_when', 'goal', 'state', 'assignee', 'by_person', 'result', 'date'], note: ['node', 'on', 'text'] };
const r = (kind, id, fields, made = {}) => ({ kind, id, fields, made, changed: {} });
function world({ links = true, top = false } = {}) {
  let n = 0; const mk = (kind, id, fields, who = OTHER) => r(kind, id, fields, { position: 10 * ++n, at: 1900000000 + n, for: who.member });
  const right = (node, who, level) => mk('right', `r-${node}-${who.member}`, { node, holder: who.member, level });
  const records = [
    mk('node', WS, { type: 'workspace', name: 'Tarn lab' }), right(WS, ME, 'manage'),
    mk('node', 'own-gardener', { type: 'person', name: 'Gardener', member: ME.member }), right('own-gardener', ME, 'manage'),
    mk('node', 'cobble', { type: 'project', name: 'Cobble survey' }), right('cobble', ME, 'manage'), right('cobble', OTHER, 'change'),
    mk('node', 'plot', { type: 'project', name: 'Empty plot' }), right('plot', ME, 'manage'),
    mk('node', 'sieve', { type: 'package', name: 'Sievekit' }), right('sieve', ME, 'manage'),
    mk('goal', 'g1', { node: 'cobble', title: 'Map the cobble beds', met_when: 'every bed has a sheet', order: 1, state: 'open' }),
    mk('goal', 'g2', { node: 'cobble', title: 'Write up the survey', met_when: 'the report is read by both', order: 2, state: 'open' }),
    mk('task', 't1', { node: 'cobble', title: 'Walk the north bed', state: 'open', goal: 'g1', assignee: OTHER.member }),
    mk('task', 't2', { node: 'cobble', title: 'Sort the samples', state: 'open', goal: 'g1' }),
    mk('task', 't3', { node: 'cobble', title: 'Label the trays', state: 'done', goal: 'g1', assignee: ME.member }, ME),
    mk('task', 't4', { node: 'cobble', title: 'Draft the report', state: 'open', goal: 'g2', assignee: ME.member }, ME),
  ];
  if (links) records.push(mk('link', 'l-cobble', { node: 'cobble', to: WS, type: 'part_of' }), mk('link', 'l-plot', { node: 'plot', to: WS, type: 'part_of' }));
  const settable = links ? { ...SETTABLE, link: ['node', 'to', 'type', 'state'] } : SETTABLE;
  return { records, settable: top ? { ...settable, node: [...settable.node, 'top_level'] } : settable };
}
// The hub. Its state, for a check to read and change:
//   mode      'shared' (answers), 'not_joined' (409 on a read), 'scope' (403 no_shared_scope), 'gone' (404, no page channel)
//   revision  the records' revision; records: the records
//   posts     every request the page sent, in order; changes: each shared.change's sets
//   hold      true: a change is answered but not applied until release() (so the page's copy is laid over, marked, until a read holds it)
//   rows      the rows of the page's `states` answer; goto: the handles asked for
//   selects   each `select` the page sent (the window's verb: { node, open }), in order
//   projectsAsked   the `after` of each shared.projects the page sent (undefined for the first), whether or not the hub has the verb
//   top, others    (tree hubs) the answer's top-level ids and other ids, each a list or a function of the hub (default: the projects in the
//                  records' order, and every other node); treeRevision, a number to answer as the hub's own revision (default: the records')
//   treeFail       (tree hubs) true: the verb is answered not joined; treeBusy: a number of answers still to give as a busy hub does (503)
//   other(sets)  applies sets as another member's change at once, bumping the revision
//   release()    applies the changes held
function hub({ links = true, hold = false, top = false, tree = false } = {}) {
  const W = world({ links, top }), H = { mode: 'shared', revision: 1, records: W.records, posts: [], changes: [], held: [], hold, rows: [], goto: [], selects: [], projectsAsked: [], top: null, others: null, treeRevision: null, treeFail: false, treeBusy: 0, reads: 0 };
  let n = 100;
  const apply = (sets, who) => {
    const position = 10 * ++n;   // one change, one position
    for (const s of sets) {
      let x = H.records.find((y) => y.kind === s.kind && y.id === s.id);
      if (!x) { x = r(s.kind, s.id, {}, { position, at: 1900000000 + n, for: who.member }); H.records.push(x); }
      if (s.value === null) delete x.fields[s.field]; else x.fields[s.field] = s.value;
      x.changed = { position, at: 1900000000 + n };
    }
    H.revision++;
  };
  H.other = (sets) => apply(sets, OTHER);
  H.release = () => { for (const sets of H.held.splice(0)) apply(sets, ME); };
  const whole = () => ({ ok: true, revision: H.revision, connected: true, connection_changed_at: 1900000000, workspace: WS, me: ME, records: H.records, names: { [ME.member]: ME.name, [OTHER.member]: OTHER.name },
    waiting: [], conflicts: [], refused: [], settable: W.settable });
  H.channel = (q) => {
    H.posts.push(q);
    if (H.mode === 'gone') return [404, null];
    if (!q) return [400, { ok: false, code: 'bad_request' }];
    if (q.verb === 'states') return [200, { ok: true, rows: H.rows, reply_scope: { scope: 'all' }, replies: [] }];
    if (q.verb === 'select') { H.selects.push({ node: q.node, open: q.open }); return [200, { ok: true }]; }
    if (q.verb === 'shared.projects') {
      H.projectsAsked.push(q.after);
      if (!tree) return [400, { ok: false, code: 'bad_request' }];
      if (H.treeBusy > 0) { H.treeBusy--; return [503, { error: 'all four handlers for this verb class are busy; try again', code: 'server_busy' }]; }
      if (H.mode !== 'shared' || H.treeFail) return [409, { error: 'This computer has not joined a workspace.', code: 'not_joined' }];
      const rev = H.treeRevision === null ? H.revision : H.treeRevision;
      if (q.after === rev) return [200, { ok: true, revision: rev, unchanged: true }];
      const nodes = H.records.filter((x) => x.kind === 'node' && x.fields.type !== 'workspace' && x.fields.type !== 'person'), pick = (v, d) => (typeof v === 'function' ? v() : v || d());
      const projects = nodes.filter((x) => x.fields.type === 'project').map((x) => x.id), rest = nodes.filter((x) => x.fields.type !== 'project').map((x) => x.id);
      return [200, { ok: true, revision: rev, server_revision: rev, connected: true, workspace: WS, chosen: false, top: pick(H.top, () => projects), others: pick(H.others, () => rest),
        nodes: Object.fromEntries(nodes.map((x) => [x.id, { name: x.fields.name, type: x.fields.type, parts: H.records.filter((l) => l.kind === 'link' && l.fields.type === 'part_of' && l.fields.to === x.id).map((l) => l.fields.node) }])) }];
    }
    if (q.verb === 'goto') { H.goto.push(q.handle); return [202, { ok: true }]; }
    if (q.verb === 'shared.read') {
      H.reads++;
      if (H.mode === 'not_joined') return [409, { ok: false, code: 'not_joined' }];
      if (H.mode === 'scope') return [403, { ok: false, code: 'no_shared_scope' }];
      return q.after === H.revision ? [200, { ok: true, revision: H.revision, unchanged: true, connected: true }] : [200, whole()];
    }
    if (q.verb === 'shared.change') {
      if (H.mode !== 'shared') return [409, { ok: false, code: 'not_joined' }];
      H.changes.push(q.sets);
      if (H.hold) { H.held.push(q.sets); return [200, { ok: true, change_id: 'c' + H.changes.length, revision: H.revision + 1 }]; }
      apply(q.sets, ME); return [200, { ok: true, change_id: 'c' + H.changes.length, revision: H.revision }];
    }
    if (q.verb === 'shared.dismiss') return [200, { ok: true, revision: H.revision }];
    return [400, { ok: false, code: 'bad_request' }];
  };
  return H;
}
module.exports = { world, hub, ME, OTHER, WS };
