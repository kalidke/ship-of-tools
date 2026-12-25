// The made-up world of the worked cases (cases/world.json) and the view and link files, loaded as the runner needs them:
// each file in a context that holds only the language and TextEncoder.
import fs from 'node:fs'; import path from 'node:path'; import vm from 'node:vm'; import { fileURLToPath } from 'node:url';
const HERE = path.dirname(fileURLToPath(import.meta.url)), PAGE = path.join(HERE, '..', 'projects'), CASES = path.join(HERE, 'cases');

// Each file runs in a context of its own that holds the language and TextEncoder, and nothing of a page or of node: a
// view or a link that reached for a document, a window, an address, the network or storage would fail its cases here.
function load(file, name, dir = PAGE) {
  const ctx = vm.createContext({ TextEncoder });
  vm.runInContext(fs.readFileSync(path.join(dir, file), 'utf8'), ctx, { filename: file });
  const left = Object.keys(ctx).filter((k) => k !== 'TextEncoder' && k !== name);
  if (left.length) throw new Error(`${file} left names in the global scope: ${left.join(', ')}`);
  return ctx[name];
}
const V = load('view.js', 'ProjectsView'), L = load('link.js', 'ProjectsLink'), Lab = load('lab.js', 'MadeUpLab', HERE);
const world = JSON.parse(fs.readFileSync(path.join(CASES, 'world.json'), 'utf8'));
const clone = (x) => JSON.parse(JSON.stringify(x));
// the made-up lab (lab.js), at the worked cases' time: a case or a file of cases with
// "world": "lab" is asked in it
const lab = (() => { const m = Lab.make(Math.floor(world.time.now / 1000)); return { ...m, time: world.time, revision: 50 }; })();
const worldOf = (c) => (c.world === 'lab' ? lab : world);

// ------------------------------------------------------------------------------------------------ a person's answer
// The answer to shared.read a person gets: the records of every node they hold a right on, and of everything on those
// nodes; made.position from the record's place in the list (unless the record gives one), made.at a fixed time; changed.position its
// time (unless the record gives one), which is past every made.position and in the order of the changes.
function answerFor(c) {
  const world = worldOf(c), who = world.people[c.as || (c.world === 'lab' ? Lab.first : 'analyst')], recs = clone(world.records);
  for (const r of c.add || []) recs.push(clone(r));
  for (const [k, fields] of Object.entries(c.set || {})) {
    const [kind, id] = k.split(':'), r = recs.find((x) => x.kind === kind && x.id === id);
    if (!r) throw new Error('no record ' + k);
    for (const [f, v] of Object.entries(fields)) if (v === null) delete r.fields[f]; else r.fields[f] = v;
  }
  const kept = recs.filter((r) => !(c.drop || []).includes(r.id));
  const nodes = new Set(kept.filter((r) => r.kind === 'right' && r.fields.holder === who.member && r.fields.level).map((r) => r.fields.node));
  const records = kept.map((r, i) => ({ ...r, made: { position: 10 * (i + 1), at: 1797000000, ...(r.made || {}), by: (r.made || {}).for || who.member }, changed: r.changed ? { position: r.changed.at, ...r.changed } : {} }))
    .filter((r) => (r.kind === 'node' && nodes.has(r.id)) || (r.kind === 'link' ? nodes.has(r.fields.node) || nodes.has(r.fields.to) : r.kind !== 'node' && nodes.has(r.fields.node)));
  return { ok: true, revision: world.revision, connected: true, connection_changed_at: 0, workspace: world.workspace, me: { member: who.member, name: who.name },
    records, names: Object.fromEntries(Object.values(world.people).map((p) => [p.member, p.name])), waiting: c.waiting || [], conflicts: c.conflicts || [], refused: c.refused || [],
    ...(c.settable === null ? {} : { settable: c.settable || world.settable }), ...(c.answer || {}) };
}
// A link is given when the person holds a right on either of its ends, more than a server should give, so the cases see
// that the view itself leaves out a link whose other end the person may not see.
function inputFor(c) {
  const world = worldOf(c), map = { ...world.map, ...(c.map || {}) };
  if (c.entries) map.entries = [...world.map.entries.filter((n) => !c.entries.some((m) => m.id === n.id)), ...c.entries];
  return { answer: c.shown === false ? null : answerFor(c), page: c.page || {}, link: c.link || {}, time: { ...world.time, ...(c.time || {}) }, map };
}

export { V, L, Lab, world, lab, clone, answerFor, inputFor };
