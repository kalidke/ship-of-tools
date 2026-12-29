// What Ship of Tools puts in a framed decision page (SCROLL_SCRIPT in ../../src/pages/site/mod.rs), in headless Chrome: where the reader is, told
// and given back. By hand: node tests/frame-check.mjs [another mod.rs]
// It needs what page-check.mjs needs. A page of its own frames the documents; each check is one rule, a failed one is named, and the exit is 1.
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path'; import { fileURLToPath } from 'node:url'; import { open } from './browser.mjs';
const mod = process.argv[2] || path.join(path.dirname(fileURLToPath(import.meta.url)), '..', '..', 'src', 'pages', 'site', 'mod.rs');
const SCRIPT = fs.readFileSync(mod, 'utf8').match(/const SCROLL_SCRIPT: &str = r#"(.*?)"#;/s)[1];
const pause = (ms) => new Promise((ok) => setTimeout(ok, ms)), same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
let bad = 0; const check = (what, holds, got) => { console.log(`${holds ? 'ok  ' : 'BAD '} ${what}${holds ? '' : `: ${JSON.stringify(got)}`}`); if (!holds) bad++; };

// a document of parts, each a heading and 400 pixels below it, a heading 40 pixels high; it says where it stands when it is asked
const LONG = 'A heading of many words '.repeat(30).trim();
const doc = (parts, more = '') => `<!doctype html><style>body{margin:0}h2{margin:0;height:40px;font-size:16px;overflow:hidden}p{margin:0;height:400px}</style>${more}${parts.map((h) => `${h ? `<h2>${h}</h2>` : ''}<p>words</p>`).join('')}
<script>addEventListener('message', (e) => { if (e.data?.where) parent.postMessage({ stands: Math.round(document.scrollingElement.scrollTop) }, '*'); if (e.data?.run) (0, eval)(e.data.run); });</script>${SCRIPT}`;
const docs = {
  '/f/one.html': doc(['', 'First', 'Second', 'Third', 'Fourth', 'Fifth']),
  '/f/anew.html': doc(['', 'Added', 'Added too', 'First', 'Second', 'Third', 'Fourth', 'Fifth']),
  '/f/gone.html': doc(['', 'First', 'Other', 'Third', 'Fourth', 'Fifth']),
  '/f/twice.html': doc(['', 'Second', 'First', 'Second', 'Third', 'Second', 'Fourth', 'Fifth']),
  '/f/smooth.html': doc(['', 'First', 'Second', 'Third', 'Fourth', 'Fifth'], '<style>html{scroll-behavior:smooth}</style>'),
  '/f/hidden.html': doc(['', 'First', 'Second</h2><h2 style="display:none">Not shown', 'Third', 'Fourth', 'Fifth']),
  '/f/long.html': doc(['', `${LONG} one`, `  Second\n  <b>part</b> `, 'Third', 'Fourth', 'Fifth']),
  '/f/alone.html': doc(['', 'First', 'Second', 'Third']) + `<script>window.heard = []; addEventListener('message', (e) => heard.push(e.data));</script>`,
};
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'frame-check-')); process.once('exit', () => fs.rmSync(dir, { recursive: true, force: true }));
fs.writeFileSync(path.join(dir, 'index.html'), `<!doctype html><body><script>
const heard = [];
addEventListener('message', (e) => heard.push([e.source === document.querySelector('iframe')?.contentWindow, e.data]));
const load = (src) => new Promise((ok) => { for (const f of document.querySelectorAll('iframe')) f.remove(); heard.length = 0; const f = document.createElement('iframe'); f.width = 600; f.height = 300; f.sandbox = 'allow-scripts allow-forms allow-popups'; f.onload = ok; f.src = src; document.body.append(f); });
const say = (m) => document.querySelector('iframe').contentWindow.postMessage(m, '*'), wait = (ms) => new Promise((ok) => setTimeout(ok, ms));
const stands = async () => { const at = heard.length; say({ where: true }); for (let i = 0; i < 100; i++) { const s = heard.slice(at).find(([, m]) => 'stands' in m); if (s) return s[1].stands; await wait(10); } return null; };
const places = () => heard.filter(([mine, m]) => mine && m.type === 'sot-place').map(([, m]) => m);
</script>`);

const P = await open({ dir, pages: (at) => docs[at] ?? null, size: [800, 600] }), run = (what) => P.evaluate(`(async () => { ${what} })()`);
const scrolled = (file, top) => run(`await load('/f/${file}.html'); say({ run: 'scrollTo(0, ${top})' }); await wait(500); return places();`);

// ---- What is told ----
check('a page nobody scrolled tells nothing', same(await run(`await load('/f/one.html'); await wait(400); return heard;`), []));
let told = await scrolled('one', 1000);   // 400, then First at 400, Second at 840, Third at 1280
check('the heading above, the pixels below it and those from the top, and nothing else', same(told, [{ type: 'sot-place', near: 'Second', by: 160, top: 1000 }]), told);
told = await run(`await load('/f/one.html'); for (let i = 1; i <= 8; i++) { say({ run: 'scrollTo(0, ' + i * 100 + ')' }); await wait(60); } const during = places().length; await wait(500); return [during, places()];`);
check('a scroll of many steps is told once, when it has ended', told[0] === 0 && told[1].length === 1 && told[1][0].top === 800, told);
told = await run(`await load('/f/one.html'); say({ type: 'sot-scroll', by: 'page', dir: 1 }); await wait(1500); return places();`);
check('so is one that the keys of the page around it made', told.length === 1 && told[0].top === 150, told);
told = await scrolled('one', 200); check('above the first heading there is none to name', same(told, [{ type: 'sot-place', near: '', by: 0, top: 200 }]), told);
told = await scrolled('one', 840); check('a heading at the very top is the one', told[0]?.near === 'Second' && told[0]?.by === 0, told);
told = await scrolled('hidden', 1000); check('a heading that is not shown is none', told[0]?.near === 'Second', told);
told = await scrolled('long', 500); check('of a long heading 200 characters are told', told[0]?.near === LONG.slice(0, 200), told);
told = await scrolled('long', 1000); check('the text of a heading is told in one line', told[0]?.near === 'Second part', told);

// ---- What is given back ----
const back = (file, m) => run(`await load('/f/${file}.html'); say(${JSON.stringify(m)}); return stands();`), PLACE = { type: 'sot-place', near: 'Second', by: 160, top: 1000 };
let at = await back('one', PLACE); check('a page as it was stands where it stood', at === 1000, at);
at = await back('anew', PLACE); check('in a page with more above it the reader is at the same words', at === 1880, at);
at = await back('gone', PLACE); check('where the heading is gone, by the pixels from the top', at === 1000, at);
at = await back('one', { ...PLACE, near: '', by: 0, top: 200 }); check('and where there was none', at === 200, at);
at = await back('twice', { ...PLACE, top: 1400 }); check('of three headings with one text, the nearest', at === 1440, at);
at = await back('smooth', PLACE); check('at once, whatever the page makes of a scroll', at === 1000, at);
at = await back('long', { ...PLACE, near: LONG.slice(0, 200), by: 100, top: 1 }); check('at a long heading too', at === 500, at);
at = await back('one', { ...PLACE, near: 'Fifth', by: 1e9 }); check('no further than the page goes', at === 2300, at);
told = await run(`await load('/f/one.html'); say(${JSON.stringify(PLACE)}); await wait(500); say({ type: 'sot-scroll', by: 'page', dir: -1 }); await wait(1500); return [places().map((m) => m.top), await stands()];`);
check('the keys scroll on from there', same(told, [[1000, 850], 850]), told);

// ---- What is passed over ----
const shapes = [{ near: 7 }, { near: null }, { near: ['Second'] }, { near: 'x'.repeat(201) }, { by: '160' }, { by: null }, { top: '1000' }, { top: null }, { type: 'place' }].map((wrong) => ({ ...PLACE, ...wrong }));
at = await run(`await load('/f/one.html'); const place = ${JSON.stringify(PLACE)}, moved = []; for (const m of [...${JSON.stringify(shapes)}, { ...place, by: NaN }, { ...place, top: Infinity }, { type: 'sot-place' }, null, 'sot-place']) { say(m); if (await stands() !== 0) { moved.push(m); say({ run: 'scrollTo(0, 0)' }); } } return moved;`);
check('a message of another shape moves nothing', same(at, []), at);
at = await run(`await load('/f/one.html'); const f = document.createElement('iframe'); f.sandbox = 'allow-scripts'; f.srcdoc = '<script>parent.frames[0].postMessage(' + JSON.stringify(${JSON.stringify(PLACE)}) + ', "*")<' + '/script>'; const there = new Promise((ok) => { f.onload = ok; }); document.body.append(f); await there; await wait(300); return stands();`);
check('nor does one of another frame', at === 0, at);
check('no script failed', !P.log.some((line) => line.startsWith('exception')), P.log); await P.close();

const A = await open({ dir, file: 'f/alone.html', pages: (at) => docs[at] ?? null, size: [800, 300] }); await A.evaluate('scrollTo(0, 500)'); await pause(500);
told = await A.evaluate('[scrollY, heard]'); check('a page opened by itself tells nobody', same(told, [500, []]), told); await A.close();
console.log(bad ? `${bad} failed` : 'all passed'); process.exit(bad ? 1 : 0);
