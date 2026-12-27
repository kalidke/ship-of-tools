// Runs the parts of a check side by side, in processes of their own. The check's file names its parts and then runs them:
//   part('K14', 'a page shown is loaded again', async () => { ...; ok(cond, what, detail); });
//   await run();
// part(codes, what, work, long): codes, the names a person can ask for, one or more with a space between; what, the words that
// tell it from others of the same code; work opens what it needs (a browser, by browser.mjs, which takes a port and a profile of its
// own) and closes it; long: it is started before the others, since the last to end decides how long all of it takes.
// Nothing else may do work in that file: every process reads it whole, and then does the parts it is given.
// ok(cond, what, detail) says one check, and info(words) a line that is none. A check that takes words of its own has them before the first
// flag: they are in given, and run(2) says that there are two.
//
// The person's command, for a check in page-check.mjs:
//   node page-check.mjs                 every part, as many side by side as the computer has room for now
//   node page-check.mjs --jobs 1        one after another (--jobs 8: eight side by side)
//   node page-check.mjs --only K14      the parts of that code, and several with --only K14,T; else those whose words hold the text
//   node page-check.mjs --list          names the parts and runs none
//   node page-check.mjs --times         says at the end how long each part took, the longest first
// It prints a line for each check that holds, in the order of the file, then the failures together, then the total. It ends with 1
// where a check failed or a part died; a part that died, or that said nothing at all, counts as one failure.
import { fork } from 'node:child_process'; import os from 'node:os';

const words = process.argv.slice(2), WORKER = words[0] === '--part-of-a-check', args = words.slice(WORKER ? 1 : 0), flags = args.findIndex((x) => x.startsWith('--'));
export const given = flags < 0 ? args : args.slice(0, flags);
const parts = [], QUIET = 600000;   // no word from a part for so long: it hangs
let now = null;
const say = (m) => { if (now === null) throw new Error('a check outside a part'); process.send({ part: now, ...m }); };
export const part = (codes, what, work, long = false) => { parts.push({ codes: codes.split(' '), what, work, long }); };
export const ok = (cond, what, detail = '') => say({ check: [!!cond, String(what), cond ? '' : String(detail)] });
export const info = (words) => say({ info: String(words) });

// How many side by side: a part waits for most of its time and keeps about a quarter of a core busy, so two for each core that is
// idle now, half as many as there are cores where few are, 32 at most, and no more than memory holds.
const room = (cores, idle, memory) => Math.max(2, Math.min(32, Math.floor(memory / 2 ** 31), Math.max(Math.ceil(cores / 2), Math.floor(idle * 2))));
// how many cores are idle, over half a second
async function idleCores() {
  const read = () => os.cpus().reduce(([idle, all], { times }) => [idle + times.idle, all + Object.values(times).reduce((a, b) => a + b, 0)], [0, 0]);
  const [i0, a0] = read(); await new Promise((done) => setTimeout(done, 500)); const [i1, a1] = read();
  return a1 > a0 ? os.availableParallelism() * (i1 - i0) / (a1 - a0) : 0;
}

const name = (p) => p.codes.join(' ') + ': ' + p.what;
function asked(count) {
  const o = { jobs: 0, only: [], list: false, times: false }, a = args.slice(given.length), stop = (why) => { console.error(why); process.exit(2); };
  if (given.length !== count) stop(count ? `It takes ${count} words before its flags; the head of ${process.argv[1]} names them.` : `${given[0]} is not known. For a part: --only ${given[0]}`);
  while (a.length) {
    const [flag, told] = a.shift().split(/=(.*)/s), value = () => told ?? a.shift() ?? stop(`${flag} needs a value.`);
    if (flag === '--jobs') { o.jobs = Number(value()); if (!Number.isInteger(o.jobs) || o.jobs < 1) stop('--jobs takes a number from 1.'); }
    else if (flag === '--only') o.only.push(...value().split(',').map((x) => x.trim()).filter(Boolean));
    else if (flag === '--list') o.list = true; else if (flag === '--times') o.times = true;
    else stop(`${flag} is not known: --jobs <n>, --only <part>, --list, --times.`);
  }
  return o;
}
// the parts asked for: K14 is those of K14, and K those of K1, K2 and on; what is no code is looked for in the words
function chosenOf(all, only) {
  const digit = (c) => /\d/.test(c || ''), code = (c, x) => c === x || c.startsWith(x) && digit(c[x.length]) !== digit(x.at(-1));
  const has = (p, x) => (all.some((q) => q.codes.some((c) => code(c, x))) ? p.codes.some((c) => code(c, x)) : name(p).toLowerCase().includes(x.toLowerCase()));
  for (const x of only) if (!all.some((p) => has(p, x))) { console.error(`No part is ${x}. The codes: ${[...new Set(all.flatMap((p) => p.codes))].join(' ')}`); process.exit(2); }
  return only.length ? all.filter((p) => only.some((x) => has(p, x))) : all;
}

// one process of those side by side: it does the parts it is given, one after another
function work() {
  process.on('disconnect', () => process.exit(1));
  process.on('message', async ({ part: i }) => {
    now = i; let died = '';
    try { await parts[i].work(); } catch (err) { died = String(err && err.stack || err); }
    process.send({ part: i, done: true, died }); now = null;
  });
  process.send({ ready: true });
}

export async function run(count = 0) {
  if (WORKER) return work();
  const o = asked(count), t0 = performance.now(), all = parts.map((p, i) => ({ ...p, i, lines: [], failed: [], passed: 0, said: false, over: false, took: 0 }));
  const chosen = chosenOf(all, o.only);
  if (o.list) { for (const p of chosen) console.log(name(p)); return; }
  const jobs = Math.min(o.jobs || room(os.availableParallelism(), await idleCores(), os.totalmem()), chosen.length); let shown = 0;
  // what holds is printed in the order of the file, as soon as every part before it is over
  const print = () => { for (; shown < chosen.length; shown++) { const p = chosen[shown]; for (const l of p.lines.splice(0)) console.log(l); if (!p.over) return; } };
  const fail = (p, what, detail) => p.failed.push('FAIL ' + what + (detail ? '\n     ' + detail : ''));
  const waiting = [...chosen].sort((a, b) => b.long - a.long), live = new Set();
  // a process that is let go of ends, and its browser with it
  const letGo = (w) => { if (w.connected) w.disconnect(); setTimeout(() => w.kill('SIGKILL'), 10000).unref(); };
  for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.once(signal, () => { for (const w of live) letGo(w); setTimeout(() => process.exit(1), 500); });
  await new Promise((done) => {
    const start = () => {
      const w = fork(process.argv[1], ['--part-of-a-check', ...given], { stdio: ['ignore', 'ignore', 'pipe', 'ipc'] }); let p = null, quiet = 0, words = '';
      live.add(w);
      const heard = () => { clearTimeout(quiet); if (p) quiet = setTimeout(() => { words = `no word from it for ${QUIET / 60000} minutes`; letGo(w); }, QUIET); };
      const over = (why) => {
        if (why) fail(p, `${name(p)}: the part died`, why); else if (!p.said) fail(p, `${name(p)}: the part said nothing`);
        p.over = true; p.took = performance.now() - p.from; p = null; heard(); print();
      };
      const next = () => { p = waiting.shift() || null; if (!p) return letGo(w); p.from = performance.now(); words = ''; heard(); w.send({ part: p.i }); };
      w.on('error', () => {});   // a word to one that has just ended; its end is heard below
      w.stderr.on('data', (d) => { words = (words + d).slice(-2000); });
      w.on('message', (m) => {
        if (m.ready) return next();
        heard(); if (m.info || m.check) p.said = true;
        if (m.info) p.lines.push('     ' + m.info);
        if (m.check) { const [held, what, detail] = m.check; if (held) { p.passed++; p.lines.push('ok   ' + what); } else fail(p, what, detail); }
        if (m.done) { over(m.died); next(); } else print();
      });
      // its last words may come a moment after its end
      w.on('exit', (code, signal) => setTimeout(() => { live.delete(w); if (p) { over(`${words.trim() || 'it ended'} (${signal || 'exit ' + code})`); if (waiting.length) start(); } if (!live.size) done(); }, p ? 100 : 0));
    };
    for (let i = 0; i < jobs; i++) start();
  });
  const seconds = (ms) => (ms / 1000).toFixed(1) + ' s', failures = chosen.flatMap((p) => p.failed);
  if (o.times) { console.log('\nhow long each part took:'); for (const p of [...chosen].sort((a, b) => b.took - a.took)) console.log(seconds(p.took).padStart(9) + '  ' + name(p)); }
  if (failures.length) console.log('\n' + failures.join('\n'));
  const some = chosen.length < all.length ? `, a part of the check: ${chosen.length} of its ${all.length} parts (--only ${o.only.join(',')})` : '';
  console.log(`\n${chosen.reduce((n, p) => n + p.passed, 0)} passed, ${failures.length} failed${some}; ${jobs} side by side, ${seconds(performance.now() - t0)}`);
  process.exitCode = failures.length ? 1 : 0;
}
