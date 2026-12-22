// The worked cases of the view (../projects/view.js) and the scripted-answer cases of its hub link
// (../projects/link.js), run under node with nothing else: no browser, no hub, no server, nothing started. Each file in
// cases/ but world.json is one rule with its cases: made-up records (world.json, with what the case adds), a person, a
// question, and the answer expected. How a case is written is in cases/README.md.
//   node run.mjs            every case; prints one line per case, the totals and the time of the whole run
//   node run.mjs goals      the cases of the files whose name holds "goals"
// Exit 0 when every case passes.
import fs from 'node:fs'; import path from 'node:path'; import { fileURLToPath } from 'node:url';
const HERE = path.dirname(fileURLToPath(import.meta.url)), CASES = path.join(HERE, 'cases');
const started = process.hrtime.bigint();
const { V, L, world, clone, inputFor } = await import('./world.mjs');

function ask(c) {
  const q = c.ask, input = inputFor(c);
  if ('project' in q) return V.project(input, q.project);
  if ('list' in q) return V.list(input, q.list);
  if ('private' in q) return V.privateList(input, q.private);
  if ('projects' in q) return V.projects(input, q.projects);
  if ('change' in q) return V.change(input, q.change, q.entered || {}, q.ids || ['new-1', 'new-2', 'new-3', 'new-4', 'new-5']);
  if ('said' in q) return V.said(input, q.said, q.entered || {}, q.outcome || {});
  if ('learned' in q) return V.learned(input);
  if ('address' in q) return V.addressOf(q.address[0], q.address[1]);
  if ('mapPlaces' in q) return V.mapPlaces(q.mapPlaces);
  if ('placeHolds' in q) return V.placeHolds(q.placeHolds[0], V.mapPlaces(q.placeHolds[1]));
  if ('tooLong' in q) return V.tooLong((q.tooLong[2] || 'x').repeat(q.tooLong[0]), q.tooLong[1]);
  throw new Error('a question this runner does not know: ' + JSON.stringify(q));
}

// ------------------------------------------------------------------------------------------------ what is checked
// at: { path: value }, each found and equal; like: { path: value }, each found and holding at least what is given;
// keys: { path: [names] }, the names an object holds, in order; actions: { item: [names] }, the names of every action on that item anywhere in the answer, exactly ("*": all of them);
// words / not words: text that some string of the answer holds, or none does; value: the whole answer.
const TOKEN = /([^.[\]]+)|\[([^=\]]+)=([^\]]*)\]/g;
function at(x, p) {
  let cur = x;
  for (const m of String(p).matchAll(TOKEN)) {
    if (cur == null) return undefined;
    if (m[1] !== undefined) cur = cur[/^\d+$/.test(m[1]) && Array.isArray(cur) ? +m[1] : m[1]];
    else cur = Array.isArray(cur) ? cur.find((e) => e != null && String(e[m[2]]) === m[3]) : undefined;
  }
  return cur;
}
const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b);
function like(a, b) {
  if (b === null || typeof b !== 'object') return a === b;
  if (Array.isArray(b)) return Array.isArray(a) && a.length === b.length && b.every((x, i) => like(a[i], x));
  return a != null && typeof a === 'object' && Object.entries(b).every(([k, v]) => like(a[k], v));
}
function walk(x, f) { if (x && typeof x === 'object') { f(x); for (const v of Object.values(x)) walk(v, f); } }
function actionsOf(x) {
  const by = new Map(), all = new Set();
  walk(x, (o) => { if (typeof o.name === 'string' && 'item' in o && o.inputs && typeof o.id === 'string') { (by.get(o.item) || by.set(o.item, new Set()).get(o.item)).add(o.name); all.add(o.name); } });
  by.set('*', all); return by;
}
function strings(x, out = []) { if (typeof x === 'string') out.push(x); else if (x && typeof x === 'object') for (const v of Object.values(x)) strings(v, out); return out; }
// every answer is plain data: what JSON writes, it reads back the same, with nothing left out (no Map, no function, no
// undefined) and no markup in any string
function plain(x) {
  const bad = [];
  (function go(v, p) {
    if (v === undefined || typeof v === 'function' || typeof v === 'symbol' || typeof v === 'bigint') bad.push(p + ' is ' + typeof v);
    else if (typeof v === 'number' && !Number.isFinite(v)) bad.push(p + ' is ' + v);
    else if (v && typeof v === 'object') {
      if (!Array.isArray(v) && Object.getPrototypeOf(v) !== Object.prototype && Object.getPrototypeOf(v) !== null && Object.getPrototypeOf(v).constructor.name !== 'Object') bad.push(p + ' is a ' + Object.getPrototypeOf(v).constructor.name);
      for (const [k, w] of Object.entries(v)) go(w, p + '.' + k);
    } else if (typeof v === 'string' && /<[a-z/!]/i.test(v)) bad.push(p + ' holds markup');
  })(x, 'answer');
  if (!bad.length && !equal(JSON.parse(JSON.stringify(x ?? null)), x ?? null)) bad.push('answer does not read back the same');
  return bad;
}
function check(c, got) {
  const why = [...plain(got)], e = c.expect || {};
  if ('value' in e && !equal(got, e.value)) why.push(`the answer is ${JSON.stringify(got)}, not ${JSON.stringify(e.value)}`);
  for (const [p, v] of Object.entries(e.at || {})) { const a = at(got, p); if (!equal(a, v)) why.push(`${p} is ${JSON.stringify(a)}, not ${JSON.stringify(v)}`); }
  for (const [p, v] of Object.entries(e.like || {})) { const a = at(got, p); if (!like(a, v)) why.push(`${p} is ${JSON.stringify(a)}, which does not hold ${JSON.stringify(v)}`); }
  for (const [p, v] of Object.entries(e.keys || {})) { const a = at(got, p), k = a && typeof a === 'object' ? Object.keys(a) : null; if (!equal(k, v)) why.push(`${p} holds ${JSON.stringify(k)}, not ${JSON.stringify(v)}`); }
  if (e.actions) {
    const by = actionsOf(got);
    for (const [item, names] of Object.entries(e.actions)) {
      const have = [...(by.get(item) || [])].sort(), want = [...names].sort();
      if (!equal(have, want)) why.push(`the actions on ${item} are [${have.join(', ')}], not [${want.join(', ')}]`);
    }
  }
  const all = strings(got);
  for (const w of e.words || []) if (!all.some((s) => s.includes(w))) why.push(`no words hold "${w}"`);
  for (const w of e['not words'] || []) if (all.some((s) => s.includes(w))) why.push(`some words hold "${w}"`);
  return why;
}

// ------------------------------------------------------------------------------------------------ the link's cases
// A case is steps, each one call of the link (read, send, dismiss, or two reads at once) with the hub's scripted answers to
// the posts it makes, in order ({ status, answer }, or { throws: 'TypeError' | 'AbortError' }), the time it runs at, and
// what is expected: the call's result (like), the posts it made (like), and what the page then remembers (like).
async function runLink(c) {
  let now = 0, n = 0; const posts = [], queue = [];
  const post = (body) => { posts.push(clone(body)); const h = queue.shift(); if (!h) return Promise.resolve({ status: 0, answer: null }).then(() => { throw Object.assign(new Error('no answer scripted'), { name: 'TypeError' }); });
    return h.throws ? Promise.reject(Object.assign(new Error(h.throws), { name: h.throws })) : Promise.resolve(clone(h)); };
  const link = L.create({ post, now: () => now, newId: () => 'id-' + ++n });
  const why = [];
  for (const [i, s] of c.steps.entries()) {
    if ('at' in s) now = s.at;
    queue.push(...(s.hub || []));
    const before = posts.length;
    let result;
    try {
      if ('read' in s) result = await link.read();
      else if ('send' in s) result = await link.send(clone(s.send));
      else if ('dismiss' in s) result = await link.dismiss(s.dismiss).then(() => 'dismissed');
      else if ('reads at once' in s) result = await Promise.all(Array.from({ length: s['reads at once'] }, () => link.read()));
      await new Promise((r) => setImmediate(r));
    } catch (err) { result = { throws: err.message }; }
    const e = s.expect || {}, made = posts.slice(before), mem = { ...link.page(), away: link.away(), raw: link.raw() };
    if ('result' in e && !like(result, e.result)) why.push(`step ${i + 1}: the result is ${JSON.stringify(result)}, which does not hold ${JSON.stringify(e.result)}`);
    if ('posts' in e && !like(made, e.posts)) why.push(`step ${i + 1}: the posts were ${JSON.stringify(made)}, not ${JSON.stringify(e.posts)}`);
    for (const [p, v] of Object.entries(e.page || {})) { const a = at(mem, p); if (!like(a, v)) why.push(`step ${i + 1}: ${p} is ${JSON.stringify(a)}, which does not hold ${JSON.stringify(v)}`); }
    if (queue.length) { why.push(`step ${i + 1}: ${queue.length} scripted answer(s) were not asked for`); queue.length = 0; }
  }
  return why;
}

// ------------------------------------------------------------------------------------------------ run
const only = process.argv[2] || '';
const files = fs.readdirSync(CASES).filter((f) => f.endsWith('.json') && f !== 'world.json' && f.includes(only)).sort();
let pass = 0, fail = 0;
for (const f of files) {
  const doc = JSON.parse(fs.readFileSync(path.join(CASES, f), 'utf8'));
  for (const c of doc.cases) {
    if (doc.world && !c.world) c.world = doc.world;
    let why;
    try { why = doc.link ? await runLink(c) : check(c, ask(c)); } catch (err) { why = ['it threw: ' + (err.stack || err.message)]; }
    if (why.length) { fail++; console.log(`FAIL ${f}: ${c.name}\n     ` + why.join('\n     ')); } else { pass++; console.log(`ok   ${f}: ${c.name}`); }
  }
}
const ms = Number(process.hrtime.bigint() - started) / 1e6;
console.log(`\n${pass} passed, ${fail} failed, in ${files.length} files; the whole run took ${ms.toFixed(0)} ms`);
process.exit(fail ? 1 : 0);
