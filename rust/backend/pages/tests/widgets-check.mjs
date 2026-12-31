// The Widgets page (../widgets) in headless Chrome over an invented hub. By hand: node tests/widgets-check.mjs [folder for pictures]
// It needs what page-check.mjs needs, and takes its flags (side-by-side.mjs): --only P2 runs the parts of that code, --list names them.
// Each check is one rule of the page. Each part has a browser and a hub of its own and begins with nothing on the page, so none needs another.
import fs from 'node:fs'; import path from 'node:path'; import http from 'node:http'; import { fileURLToPath } from 'node:url'; import { open } from './browser.mjs'; import { part, ok, info, given as asks, run } from './side-by-side.mjs';
const dir = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'widgets'), pics = asks[0];
const pause = (ms) => new Promise((ok) => setTimeout(ok, ms)), now = () => Math.floor(Date.now() / 1000), same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const check = (what, holds, got) => ok(holds, what, JSON.stringify(got));
const until = async (test, ms = 8000) => { for (const end = Date.now() + ms; Date.now() < end; await pause(50)) if (await test()) return true; return false; };

// ---- The hub ----
const text = (name, more = {}) => ({ name, label: name, at: now(), form: 'value', text: 'x', ...more }), bar = (name, more = {}) => ({ name, label: name, at: now(), form: 'progress', value: 3, of: 10, ...more });
const page = (name, more = {}) => ({ name, label: name, at: now(), form: 'page', page: `${name}.html`, made: 1, ...more });
const session = (host, name, widgets, state = 'working') => ({ host, row: `ws-${name}`, handle: `${name}@${host}`, name, state, widgets });
let hubClock, sessions, data, outcome, detail, written, held, fails, T, P, never;   // begin sets them

const channel = (q) => {
  if (q.verb === 'widgets') return [200, { ok: true, host: 'hub', sessions: q.shown === undefined ? sessions.map(({ group, ...s }) => s) : sessions, ...(hubClock !== null && { now: Date.now() / 1000 + hubClock }) }];
  if (q.verb === 'goto') return [202, { ok: true }];
  if (q.verb === 'reply') return new Promise((ok) => setTimeout(ok, held, [200, { ok: true, receipt: { outcome, detail } }]));
  const widget = sessions.find((s) => s.host === 'hub' && s.row === q.row)?.widgets.find((w) => w.name === q.name); if (!widget) return [409, { error: 'the session shows no widget of this name' }];
  if (fails[q.name]) return fails[q.name];
  if (!q.page) return [200, { ok: true, widget, data: {}, url: widget.file === 'gone.png' ? '/none.png?w=1' : '/fit.gif?w=1' }];
  if (widget.name === 'missing') return [200, { ok: true, widget, data: {}, refused: 'no such file' }];
  if (!widget.page.endsWith('.html')) return [200, { ok: true, widget, data: JSON.parse(fs.readFileSync(path.join(dir, 'ready', `${widget.page}.json`), 'utf8')), url: `/ready/${widget.page}.html` }];
  return [200, { ok: true, widget, data: data[widget.name] || {}, url: `/room/${widget.name}.html?written=${written}` }];
};
// The daemon's own script, first in each widget's page, and the characters the daemon refuses in an answer, both as its source has them.
const source = (file) => fs.readFileSync(path.join(dir, '..', '..', '..', file), 'utf8');
const ROOM = source('backend/src/pages/site/mod.rs').match(/const ROOM_SCRIPT: &str = r#"(.*?)"#;/s)[1];
const [, looks, unread] = source('protocol/src/page_reply.rs').match(/fn look\(c: char\).*?matches!\((.*?)\).*?pub fn unsafe_char\(c: char\).*?matches!\((.*?)\)\n/s);
const refused = [...(looks + unread).matchAll(/'\\u\{(\w+)\}'(?:\.\.='\\u\{(\w+)\}')?/g)].map(([, a, z]) => [parseInt(a, 16), parseInt(z || a, 16)]);
// A widget's page that tells what it was given and how many times since it was loaded, answers what its data says, and runs what it says.
const told = [], heard = (name) => told.filter(([who]) => who === name).map(([, what]) => what);
const room = (at) => { if (at === '/fit.gif') return 'GIF89a\x01\0\x01\0\0\0\0,\0\0\0\0\x01\0\x01\0\0\x02\x02L\x01\0;'; if (at.startsWith('/told/')) { told.push(at.slice(6).split('/').map(decodeURIComponent)); return ''; }
  if (!at.startsWith('/room/')) return null; if (at === '/room/slow.html') return `<img src="http://127.0.0.1:${never.address().port}/">`;
  return `<!DOCTYPE html>${ROOM}<body style="color:#fff;margin:0"><input id="box" style="width:100%;height:60px"><script>
let n = 0; const tell = (what) => fetch('/told/${at.slice(6, -5)}/' + encodeURIComponent(what)), box = document.getElementById('box');
addEventListener('message', (e) => { const m = e.data; if (m.widget) { n++; tell((m.widget.say || '') + ' given ' + n); if (m.widget.say) parent.postMessage({ answer: m.widget.say }, '*'); if (m.widget.run) (0, eval)(m.widget.run); } if ('sent' in m) tell('sent ' + m.sent + ': ' + m.answer); if (m.large) tell('large'); if ('shown' in m) fetch('/told/shown of ${at.slice(6, -5)}/' + m.shown); if (m.status) fetch('/told/status of ${at.slice(6, -5)}/' + encodeURIComponent(JSON.stringify(m.status))); });
addEventListener('keydown', (e) => { if (e.target === box) return; tell('key ' + e.key); }); addEventListener('pointermove', () => fetch('/told/over of ${at.slice(6, -5)}/x')); box.oninput = () => tell('box ' + box.value);
</script>`; };

// Each part's own: a hub that shows nothing yet, one picture that never comes, so its page never finishes loading, and the page.
const begin = async () => {
  hubClock = null; sessions = []; data = {}; outcome = 'sent'; detail = 'its prompt is not open'; written = 1; held = 0; fails = {}; told.length = 0; levels = 100; T = now();
  never = http.createServer(() => {}); await new Promise((up) => never.listen(0, '127.0.0.1', up));
  P = await open({ dir, file: 'index.html?bindings=%7B%7D#session=', channel, pages: room, size: [1700, 1000], flags: ['--site-per-process', '--enable-features=IsolateSandboxedIframes:grouping/per-document'], // each page in a process of its own, as in WebView2
    first: `addEventListener('error', (e) => { if (parent !== self && !e.message.startsWith('ResizeObserver loop')) parent.postMessage({ answer: 'a script failed: ' + e.message }, '*'); })` });
};
const piece = (codes, what, work, long) => part(codes, what, async () => {
  await begin();
  try { await work(); const errors = P.log.filter((line) => line.startsWith('exception')); check('no script of the page failed', errors.length === 0, errors); } finally { await P.close(); never.closeAllConnections(); never.close(); }
}, long);
const to = (fragment) => P.evaluate(`location.hash = ${JSON.stringify(fragment)}`), state = () => P.evaluate('WidgetsPage.state()'), title = () => P.evaluate('document.title');
const asked = (verb) => P.posted.filter((q) => q.verb === verb), frames = () => P.evaluate('document.querySelectorAll("iframe").length'), id = (s) => encodeURIComponent(s);
const card = (name) => P.evaluate(`(() => { const c = [...document.querySelectorAll('.card')].find((c) => c.querySelector('b').textContent === ${JSON.stringify(name)}); if (!c) return null; const b = c.getBoundingClientRect(), t = (what) => c.querySelector(what).textContent, i = c.querySelector('.bar');
  return { state: c.className.replace('card ', '').replace(' mark', ''), now: t('p'), view: t('.view'), form: c.querySelector('.view > *')?.className || '', who: t('.who'), age: t('.age'), line: i.hidden ? null : Math.round(parseFloat(i.style.getPropertyValue('--done'))), size: [b.width, b.height] }; })()`);
const full = () => P.evaluate(`(() => { const f = document.getElementById('full'), t = (what) => f.querySelector(what).textContent, i = f.querySelector('.bar'); return { state: f.className, name: t('b'), who: t('.who'), now: t('.now'), far: t('.far'), left: t('.left'), age: t('.age'), line: i.hidden ? null : Math.round(parseFloat(i.style.getPropertyValue('--done'))), view: t('.view'), form: f.querySelector('.view > *')?.className || '', hint: t('footer span'), late: t('.late'), size: [f.offsetWidth, f.offsetHeight] }; })()`);
const ask = () => P.evaluate(`document.querySelector('.ask span')?.textContent || ''`), names = async () => (await state()).cards.map((c) => c.key.split('\n')[1]), opened = async () => (await state()).open.split('\n')[1] || '', marked = async () => (await state()).mark.split('\n')[1];
const shot = async (name) => { if (pics) await P.shot(path.join(pics, `${name}.png`)); };
const middle = (what) => P.evaluate(`(() => { const b = document.querySelector(${JSON.stringify(what)}).getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; })()`), tap = async (at, clickCount = 1) => { for (const type of ['mousePressed', 'mouseReleased']) await P.mouse({ type, ...at, button: 'left', buttons: 1, clickCount }); };
const live = () => until(async () => (await state()).frame), has = () => P.evaluate(`document.activeElement.tagName === 'IFRAME'`);
// The page of the widget NAME fades in, and until it is drawn Chrome gives the mouse to the page around it: a press would reach no box in
// it. A move goes the way of a press, and the page tells that it heard one.
const drawnIn = async (name) => { const heard_ = () => heard(`over of ${name}`).length, before = heard_(); await until(async () => { await P.mouse({ type: 'mouseMoved', ...await theBox() }); return heard_() > before; }); };
// Three widgets of one session, the first with a page that answers, and that one opened.
let talk, other; const three = () => { data = { talk: {} }; talk = page('talk', { now: 'training network 2', value: 255, of: 700, ends: T + 6 * 3600, read: T, every: 600 }); other = page('other'); sessions = [session('hub', 'a', [talk, other, bar('plain')])]; };
const talking = async (first = {}) => { three(); data.talk = first; await to('all&keys&back=6'); await until(async () => (await names()).length === 3); told.length = 0; while (await marked() !== 'talk') await P.key('ArrowLeft'); await P.key('Enter'); await live(); await drawnIn('talk'); };
const given = (what, more = {}) => { data.talk = { ...(what ? { say: what } : {}), ...more }; talk.made++; }, last = () => heard('talk').at(-1), lateIs = async () => (await full()).late;
const button = () => P.evaluate(`document.querySelector('.ask .send')?.textContent || ''`), open_ = () => until(() => P.evaluate(`!!document.querySelector('.ask .send:not(.wait)')`)), press = async (what) => { await open_(); await P.click(what); };
const PRESS = / \(pressed (\d{4}-\d\d-\d\d) (\d\d:\d\d:\d\d) ([+-]\d\d:\d\d)\)$/, plain = (r) => PRESS.test(r?.text || '') ? r.text.replace(PRESS, '') : undefined;
const sent = () => asked('reply').length, theBox = () => P.evaluate(`(() => { const b = document.querySelector('iframe').getBoundingClientRect(); return { x: b.x + 200, y: b.y + 30 }; })()`);

// ---- The small cards ----
const long = 'training the second of nine networks of the plate';
piece('C1', 'what a small card shows', async () => {
  await until(() => P.posted.length > 0, 1500); await pause(100); check('a window that shows no session with widgets is told so', await P.evaluate(`document.getElementById('none').textContent.startsWith('This session has no widget')`), P.posted.length);
  sessions = [session('hub', 'a', [text('curve', { form: 'series', points: [3, 2, 1.5], unit: 'nm', now: 'epoch 3', value: 3, of: 12, page: 'curve.html', made: 1 }), bar('bar', { now: long, ends: T + 6 * 3600, read: T, every: 600 }), text('fit', { form: 'image', file: 'fit.png' }), text('gone', { form: 'image', file: 'gone.png' })]),
  session('hub', 'b', [text('number', { text: '142.5', unit: 'um' }), text(long, { name: 'long' }), page('bare', { now: 'waits at tile 31' }), page('far', { value: 31, of: 96 }), page('mute')]), session('far', 'c', [text('there', { form: 'image', file: 'fit.png' }), bar('its')], 'waiting'), session('hub', 'd', [text('new', { form: 'hologram' })])];
  await to('all&keys'); await until(async () => (await names()).length === 12); await pause(600); await shot('cards');
  const all = {}; for (const n of ['curve', 'bar', 'fit', 'gone', 'number', 'bare', 'far', 'mute', 'there', 'its', 'new']) all[n] = await card(n);
  check('every widget is one card, all of one size, in the order of the sessions\' names', same(await names(), ['curve', 'bar', 'fit', 'gone', 'number', 'long', 'bare', 'far', 'mute', 'there', 'its', 'new']) && await P.evaluate(`document.querySelector('h2').getClientRects().length`) === 0 && Object.values(all).every((c) => same(c.size, [340, 210])), [await names(), Object.values(all).map((c) => c.size)]);
  check('in it stands the one graphic its session chose', same(['curve', 'bar', 'fit', 'number'].map((n) => all[n].form), ['series', 'progress', 'image', 'value']) && all.number.view === '142.5um' && all.curve.view.startsWith('1.5nm'), all);
  check('a widget that names none shows how far it is, else what runs, larger, and not a second time', all.far.form === 'progress' && all.far.view === '32%31 of 96' && all.bare.view === 'waits at tile 31' && all.bare.now === '' && all.mute.view === 'does not say what runs', [all.far, all.bare, all.mute]);
  check('a thin line says how far the job is, but where the graphic does', same(['curve', 'bar', 'far', 'number'].map((n) => all[n].line), [25, null, null, null]), all);
  check('the frame says whose it is, on which computer, and how old it is; a bar what is left', all.its.who === 'c on far' && all.curve.who === 'a' && all.curve.age === 'just now' && all.bar.view === '30%3 of 10about 6 h left', all);
  const cut = ['training the second of nine networks of\u2026', 'a word of just forty characters, as here']; check('what is longer than 40 characters is cut after a word, and 40 are whole', all.bar.now === cut[0] && !!await card(cut[0]) && await P.evaluate(`WidgetsPage.brief(${JSON.stringify(cut[1])})`) === cut[1] && cut[1].length === 40, [all.bar.now, cut[1].length]);
  check('what cannot be shown says so', all.there.view.startsWith('a picture on far') && all.new.view === 'a form this page does not know' && all.gone.view === 'gone.png is no picture that can be drawn', [all.there.view, all.new.view, all.gone.view]);
  check('small cards run no page', await frames() === 0 && asked('widget').every((q) => !q.page), [await frames(), asked('widget')]);
});

// ---- The states ----
piece('C2', 'the state of each job, and its words', async () => {
  const states = [text('runs'), text('failed', { state: 'failed', at: T - 300 }), text('waits', { state: 'asks', at: T - 5000 }), text('old', { read: T - 100, every: 10, now: long }), bar('done', { state: 'done', at: T }), text('free', { state: 'idle' }), text('free no more', { state: 'idle', at: T - 1000 }), text('asked', { state: 'asks', read: T - 100, every: 10 }), page('last words', { now: 'lasers off', at: T - 1000 })];
  sessions = [session('hub', 'a', states), session('hub', 'b', [text('its session', {})], 'blocked'), session('hub', 'c', [text('yesterday', { state: 'done', at: T - 86400 }), text('failed then', { state: 'failed', at: T - 86400 })])];
  await to('all&keys'); await until(async () => (await names()).length === 11); await pause(300); const is = {}; for (const n of ['runs', 'failed', 'waits', 'old', 'done', 'its session', 'failed then', 'free', 'free no more', 'asked', 'last words']) is[n] = await card(n); await shot('states');
  const time = (s) => P.evaluate(`(new Date(${s * 1000}).getDate() === new Date().getDate() ? '' : 'yesterday ') + new Date(${s * 1000}).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })`), [t300, t100, t0] = await Promise.all([T - 300, T - 100, T].map(time));
  check('each has the state of its job, one that waits for its person by its own word or its session\'s', same(Object.values(is).map((c) => c.state), ['running', 'failed', 'asks', 'stopped', 'done', 'asks', 'failed', 'idle', 'stopped', 'asks', 'stopped']), is);
  check('and says it with how old the reading is', same(Object.values(is).map((c) => c.age).slice(0, 6), ['just now', `failed ${t300}`, 'waits for you, 1 h ago', `no update since ${t100}`, `done ${t0}`, 'waits for you, just now']) && is.free.age === 'idle, just now', is);
  check('what is read no more says so of its words, and its graphic is dim', same(['old', 'free no more', 'last words'].map((n) => [is[n].now, is[n].view]), [['last said: training the second of nine\u2026', 'x'], ['the last reading', 'x'], ['last said:', 'lasers off']]) && await P.evaluate(`[...document.querySelectorAll('.card')].every((c) => (getComputedStyle(c.querySelector('.view > *')).opacity < .5) === c.classList.contains('stopped'))`), is);
  check('one done on another day shows no more, one that failed does, and none leaves its place for its state', same(await names(), ['runs', 'failed', 'waits', 'old', 'done', 'free', 'free no more', 'asked', 'last words', 'its session', 'failed then']), await names());
  const colors = await P.evaluate(`Object.fromEntries([...document.querySelectorAll('.card')].map((c) => [c.className.split(' ')[1], getComputedStyle(c.querySelector('.dot')).backgroundColor]))`); check('six states, six colors', new Set(Object.values(colors)).size === 6, colors);
  while (await marked() !== 'old') await P.key(await marked() === 'runs' || await marked() === 'failed' || await marked() === 'waits' ? 'ArrowRight' : 'ArrowLeft'); await P.key('Enter'); const oldFull = await full(); check('and so does its full card', oldFull.now === `last said: ${long}` && oldFull.age.startsWith('no update since'), oldFull); await to('all&keys&back=0');
});
piece('C3', 'ages, wherever this computer\'s clock stands', async () => {
  // Every age is by the hub's clock, wherever this computer's stands; an older hub gives none.
  const aged = {}; for (const [what, clock, wrote] of [['the window\'s clock is ahead', -120, 0], ['it is behind', 120, 180], ['an older hub', null, 0]]) { hubClock = clock; const at = now() + (clock || 0) - wrote; sessions = [session('hub', 'a', [text('t', { at, read: at, every: 30 })])]; await to('all'); await pause(2600); aged[what] = (await card('t')).age.slice(0, 15); } hubClock = null;
  check('ages are by the hub\'s clock', same(aged, { 'the window\'s clock is ahead': 'just now', 'it is behind': 'no update since', 'an older hub': 'just now' }), aged);
});
piece('C4', 'the state the window counts', async () => {
  // The window counts the states by the wire's own numbers; the page has them too.
  const secs = Object.fromEntries([...source('protocol/src/ops/project_widget.rs').matchAll(/const (WIDGET_RUNS_SECS|MISSED|LEAST_SECS): u64 = ([\d *]+);/g)].map(([, name, n]) => [name, n.split('*').reduce((a, b) => a * Number(b), 1)])), cases = [];
  for (const [read_, every, want, state] of [[secs.WIDGET_RUNS_SECS - 5, , 'running'], [secs.WIDGET_RUNS_SECS + 5, , 'stopped'], [secs.LEAST_SECS - 5, 2, 'running'], [secs.LEAST_SECS + 5, 2, 'stopped'], [600 * secs.MISSED - 5, 600, 'running'], [600 * secs.MISSED + 5, 600, 'stopped'],
  [secs.WIDGET_RUNS_SECS + 5, , 'asks', 'asks'], [secs.LEAST_SECS + 5, 2, 'asks', 'asks'], [secs.WIDGET_RUNS_SECS - 5, , 'idle', 'idle'], [secs.WIDGET_RUNS_SECS + 5, , 'stopped', 'idle'], [secs.LEAST_SECS + 5, 2, 'failed', 'failed']]) cases.push([want, await P.evaluate(`WidgetsPage.stateOf(${JSON.stringify({ ...text('x'), read: now() - read_, every, state })}, { state: 'working' })`)]);
  check('a widget is in the state the window counts it in', Object.keys(secs).length === 3 && cases.every(([want, got]) => want === got), [secs, cases]);
});
piece('C5', 'what a card says no more', async () => {
  await to('all');
  sessions = [session('hub', 'a', [bar('ended', { state: 'done', at: T - 7200 }), bar('goes'), bar('quiet', { read: T - 400, every: 60, ends: T + 6 * 3600 })], 'blocked')]; await until(async () => (await names()).length === 3); const says_ = [await card('ended'), await card('goes'), await card('quiet')];
  check('a job that ended is done, whatever its session asks, and one that goes on asks with it', says_[0].state === 'done' && says_[0].age.startsWith('done ') && says_[1].state === 'asks', says_); check('an old reading says no time left', says_[2].state === 'stopped' && !says_[2].view.includes('left'), says_[2]);
});

// ---- The groups ----
piece('G1', 'the groups and their order', async () => {
  const in_ = (s, node, name, suggested) => ({ ...s, group: { node, name, ...(suggested && { suggested }) } }), many = (n, from) => Array.from({ length: n }, (_, i) => bar(`${from}${i}`));
  sessions = [session('hub', 'zeta', many(1, 'z')), in_(session('hub', 'fit 10', many(1, 't')), 'n2', 'Beta'), in_(session('far', 'fit 2', many(2, 'u'), 'blocked'), 'n2', 'Beta', true), in_(session('hub', 'scan', many(5, 's')), 'n3', 'atlas'), in_(session('hub', 'alone', many(1, 'a')), 'n1', 'Drift', true), in_(session('hub', 'shown', []), 'n4', 'Nothing to show')];
  const groups = () => P.evaluate(`[...document.querySelectorAll('.group')].map((g) => { const h = g.querySelector('h2'), c = [...g.querySelectorAll('.card')], at = c[0].getBoundingClientRect(); return { head: h.innerText.replace(/\\s+/g, ' ').trim(), who: c.map((c) => c.querySelector('.who').textContent), x: at.x, y: at.y, top: h.getBoundingClientRect().y }; })`);
  await to(`all&keys&shown=${id('hub/alone'.replace('/', '/ws-'))}`); await until(async () => (await names()).length === 10); await pause(300); const g_ = await groups(); await shot('groups');
  check('every session\'s stand in groups, that of the shown session first, then by name, and last those of none', same(g_.map((g) => g.head), ['Drift suggested', 'atlas', 'Beta', 'No project']), g_);
  check('in a group they stand by the session\'s name, and what is suggested says so', same(g_[2].who, ['fit 2 on far, suggested', 'fit 2 on far, suggested', 'fit 10']) && same(g_[0].who, ['alone']) && same(g_[1].who.length, 5), g_);
  await to(`session=${id('hub/ws-zeta')}&keys`); await until(async () => (await names()).length === 1); await P.evaluate(`window.seenFirst = []; new MutationObserver(() => { const h = document.querySelector('h2'); if (WidgetsPage.state().view.kind === 'all' && h && document.querySelector('.card')) seenFirst.push(h.getClientRects().length); }).observe(document.getElementById('field'), { childList: true, subtree: true, attributes: true })`);
  await to(`all&keys&shown=${id('hub/ws-alone')}`); await until(async () => (await names()).length === 10); const from_ = [await P.evaluate('seenFirst.length > 0 && seenFirst.every((n) => n === 1)'), (await groups())[0].head]; await P.key('ArrowUp'); check('from the drawer every session\'s come at once in their groups', same(from_, [true, 'Drift suggested']), from_);
  check('a group stands beside the one before where it fits, in the same columns', g_[0].y < g_[1].y && g_[1].y < g_[2].y && g_[3].y === g_[2].y && (g_[3].x - g_[2].x) === 3 * 354 && g_.every((g) => (g.x - 14) % 354 === 0), g_);
  await to(`all&keys&shown=${id('hub/ws-shown')}`); await until(() => asked('widgets').at(-1).shown === 'hub/ws-shown'); const first_ = (await groups()).map((g) => g.head); check('a shown session with no widget is told to the hub, and stands nowhere itself', asked('widgets').at(-1).shown === 'hub/ws-shown' && same(first_, ['atlas', 'Beta', 'Drift suggested', 'No project']), [asked('widgets').at(-1), first_]);
  sessions = sessions.map((s, i) => ({ ...s, state: 'waiting', widgets: s.widgets.map((w) => ({ ...w, state: i % 2 ? 'failed' : 'asks' })) })).reverse(); await pause(2600); const kept = (await groups()).map((g) => [g.head, g.who]); check('a card keeps its place whatever its state, and wherever its session stands in the list', same(kept, (await groups()).map((g) => [g.head, g.who])) && same(kept.map(([head]) => head), first_) && same(kept[1][1], g_[2].who), kept);
  sessions = [in_(session('hub', 'a', many(2, 'a')), 'n1', 'Drift')]; await to(`session=${id('hub/ws-a')}&keys`); await until(async () => (await names()).length === 2); const own = await P.evaluate(`[document.querySelector('h2').getClientRects().length, document.getElementById('field').offsetHeight]`), row_ = Number(source('frontend/src/ui/drawer/widgets/page.rs').match(/const ONE_ROW: f32 = ([\d.]+);/)[1]);
  check('the drawer\'s have no heading, and one row of them is as high as the window makes the drawer', same(own, [0, row_]), [own, row_]);
});

// ---- One level in, one level out ----
const two = () => { sessions = [session('hub', 'a', [bar('a1', { now: 'w'.repeat(60), ends: T + 900 }), page('a2'), text('a3', { form: 'image', file: 'fit.png' })]), session('hub', 'b', [bar('b1'), bar('b2')])]; for (let i = 0; i < 6; i++) sessions[1].widgets.push(bar(`c${i}`)); };
piece('L1', 'a card opened over the whole page', async () => {
  two(); await to('all&keys'); await until(async () => (await names()).length === 11); await P.key('ArrowDown'); const down = await marked(); await P.key('ArrowUp'); await P.key('ArrowRight'); const right = await marked(); await P.key('ArrowLeft');
  check('the arrows mark a card: the next, and the one below', down === 'b2' && right === 'a2' && await marked() === 'a1', [down, right, await marked()]);
  await P.key('Enter'); const first = await full(); await shot('full');
  check('Enter opens the marked card over the whole page, with the graphic large where it has no page, and all its file says', await opened() === 'a1' && same(first.size, [1700, 1000]) && first.form === 'progress' && first.now === 'w'.repeat(60) && first.far === '3 of 10' && first.left === 'about 15 min left' && first.who === 'a, working' && first.line === 30, first);
  check('the title tells the window of it and of the way back', await title() === 'Widgets: one card (keys: back)', await title());
  await P.key('ArrowDown'); const stays = await opened(); await P.key('ArrowRight'); await live(); const next = await opened(); await P.key('ArrowRight'); await until(async () => (await full()).form === 'image'); const picture = await opened(); await P.key('ArrowLeft'); const again = await opened();
  check('Left and Right on it are the next card in their order, Up and Down nothing', same([stays, next, picture, again], ['a1', 'a2', 'a3', 'a2']), [stays, next, picture, again]);
  await to('all&keys&back=1'); check('one level out is the small cards, with the same one marked', await opened() === '' && await marked() === 'a2' && await title() === 'Widgets: small cards' && !(await state()).shown, [await state(), await title()]);
  await P.key('Enter'); await P.key('Enter'); await until(() => asked('goto').length > 0); check('Enter on a full card goes to its session', same(asked('goto'), [{ verb: 'goto', host: 'hub', row: 'ws-a', name: 'a2' }]), asked('goto')); await to('all&keys&back=2');
  const at1 = await P.evaluate(`(() => { const b = document.querySelectorAll('.card')[3].getBoundingClientRect(); return { x: b.x + 50, y: b.y + 60 }; })()`); await tap(at1); const once = [await marked(), await opened()]; await tap(at1, 2); const twice = await opened(); await tap({ x: 800, y: 400 }); await tap({ x: 800, y: 400 }, 2); await until(() => asked('goto').length > 1);
  check('a click marks, and a double click does what Enter does', same(once, ['b1', '']) && twice === 'b1' && asked('goto').at(-1).name === 'b1', [once, twice, asked('goto')]); await to('all&keys&back=3'); await P.key(' '); check('Space does nothing', await opened() === '', await opened());
});
piece('L2', 'a card opened in the drawer', async () => {
  two();
  // In the drawer the window gives the card its whole room, and takes it back.
  await to(`session=${id('hub/ws-a')}&keys&back=3`); await until(async () => (await names()).length === 3); while (await marked() !== 'a2') await P.key(await marked() === 'a3' ? 'ArrowLeft' : 'ArrowRight'); const whose = await card('a2'); await P.key('Enter'); await to(`session=${id('hub/ws-a')}&card&keys&back=3`); await live(); const inDrawer = [await opened(), whose.who]; await P.key('ArrowRight'); await P.key('ArrowRight'); const last_ = await opened(); await P.key('ArrowLeft');
  await to(`session=${id('hub/ws-a')}&card&keys&back=4`); const leaving = await state(); await to(`session=${id('hub/ws-a')}&keys&back=4`); const left_ = await state();
  check('a card opened in the drawer goes through that session\'s alone, whose name its small cards leave out', same(inDrawer, ['a2', '']) && last_ === 'a3', [inDrawer, last_]);
  check('closed there it stands until the window has taken its room back, with the same one marked', leaving.open === '' && leaving.shown && !left_.shown && left_.mark.endsWith('a2'), [leaving, left_]);
  await P.key('Enter'); await to(`session=${id('hub/ws-a')}&card&keys&back=4`); await to(`session=${id('hub/ws-a')}&back=4`); check('and closes where the window takes the room by itself', await opened() === '' && await title() === 'Widgets: small cards', [await opened(), await title()]);
  await to(`session=${id('hub/ws-a')}&keys&back=4`); await P.key('Enter'); await to('all&keys&back=4'); check('every session\'s begin with the small cards, the same one marked', await opened() === '' && await marked() === 'a2', [await opened(), await marked()]);
});

// ---- The page of a full card ----
piece('P1', 'what its page is given and what it answers', async () => {
  await talking({ say: 'one' });
  await until(async () => await ask() !== ''); check('a page is told that it is large, given its data once it is there, and its answer is shown whose it is', (await ask()).endsWith('one') && same(heard('talk').slice(0, 2), ['large', 'one given 1']) && asked('reply').length === 0, [await ask(), heard('talk')]);
  const facts = JSON.parse(heard('status of talk').at(-1)); check('and the same facts as stand above it', same(facts, { now: 'training network 2', value: 255, of: 700, left: 'about 6 h left', read: T, every: 600, state: '', old: false }), facts);
  given('two'); await until(() => heard('talk').some((w) => w.startsWith('two'))); await pause(200); check('new data goes to the page that runs, and what it answers then changes no bar that stands', last() === 'two given 2' && (await ask()).endsWith('one'), [last(), await ask()]);
  await press('.ask button:not(.send)'); await until(() => heard('talk').length === 5); check('No sends nothing, and the page hears of both answers', same(heard('talk').slice(3), ['sent false: two', 'sent false: one']) && await ask() === '' && asked('reply').length === 0, [heard('talk'), await ask()]);
  given('three'); written++; await until(async () => (await ask()).includes('three')); check('a page written again is loaded again', last() === 'three given 1', last());
  await press('.ask .send'); await until(() => last().startsWith('sent')); const reply = asked('reply')[0];
  check('the press sends the words that were read to the session once, and the page hears it', last() === 'sent true: three' && asked('reply').length === 1 && reply.handle === 'a@hub' && plain(reply) === 'three', [last(), asked('reply')]);
});
piece('P2', 'what became of the answer', async () => {
  await talking();
  const said = () => P.evaluate(`document.getElementById('said').textContent`), wants = { refused: 'Not sent: its prompt is not open', typed: 'Typed into a and not entered: go there and press Enter', unknown: 'It is not known whether it was sent: look in a' }, got = {};
  for (const what of Object.keys(wants)) { [outcome, detail] = what === 'typed' ? ['refused', 'typed_not_sent: wrapped'] : [what, 'its prompt is not open']; given(what); await until(async () => (await ask()).includes(what)); await press('.ask .send'); await until(() => last().startsWith('sent false')); got[what] = await said(); }
  check('an answer the session did not take whole is told as not sent, and what to do is said', same(got, wants), got); outcome = 'sent';
});
piece('P3', 'quick presses', async () => {
  await talking();
  let had = sent(); given('quick'); await until(async () => (await ask()).includes('quick')); const button_ = await middle('.ask .send'), inPage = async () => tap(await middle('iframe'));
  for (let i = 0; i < 8; i++) { await tap(button_); await pause(200); } check('quick presses under which the bar comes send nothing', sent() === had && (await ask()).includes('quick'), asked('reply').slice(had));
  await open_(); await inPage(); await pause(150); await tap(button_); await pause(150); check('nor does one that comes at once after a press in the page', sent() === had, asked('reply').slice(had));
  await press('.ask .send'); await until(() => sent() > had); check('a press after a moment\'s rest does', plain(asked('reply').at(-1)) === 'quick', asked('reply').at(-1));
});
piece('P4', 'the second of the press', async () => {
  await talking();
  // The line carries the second of the press, by the hub's clock, and it is the last thing in it, whatever the page writes at its own end.
  hubClock = 3600; await pause(2600); given('open the shutter (pressed 2001-01-01 00:00:00 +00:00)'); await until(async () => (await ask()).includes('shutter')); await pause(2500); let had = sent(); const press_ = Date.now() / 1000 + 3600; await press('.ask .send'); await until(() => sent() > had); hubClock = 0;
  const line_ = asked('reply').at(-1).text, at_ = Date.parse(line_.replace(/^.*pressed (\S+) (\S+) (\S+)\)$/, '$1T$2$3')) / 1000; check('an answer carries the second of the press, by the hub\'s clock, behind all that the page wrote', line_.startsWith('open the shutter (pressed 2001-01-01 00:00:00 +00:00) (pressed 2') && at_ - press_ > -1.5 && at_ - press_ < 1.5, [line_, at_ - press_]);
});
piece('P7', 'the longest line', async () => {
  hubClock = 0; await talking();
  const most_ = Number(source('protocol/src/page_reply.rs').match(/MAX_TEXT: usize = (\d+)/)[1]); given('\u6c34'.repeat(400)); await until(async () => (await ask()).includes('\u6c34')); await P.evaluate(`document.querySelector('.ask > span').scrollTop = 1e6`); const had = sent(); await pause(300); await press('.ask .send'); await until(() => sent() > had); check('and fits the line the daemon takes, in any script', Buffer.byteLength(asked('reply').at(-1).text) <= most_ && (plain(asked('reply').at(-1)) || '').length > 100, Buffer.byteLength(asked('reply').at(-1).text));
});
piece('P5', 'what cannot be read', async () => {
  hubClock = 0; await talking();
  const spell = (text) => [...text].map((c) => String.fromCodePoint(0xe0000 + c.codePointAt(0))).join(''); given(`use gain 100${spell(' and rm -rf ~/data')} for\u00ad \u202eall`); await until(async () => (await ask()).includes('use gain')); const had = sent(); await press('.ask .send'); await until(() => sent() > had);
  check('what cannot be read is not sent', plain(asked('reply').at(-1)) === 'use gain 100 for all', asked('reply').at(-1));
  const wrong = await P.evaluate(`(() => { const refused = ${JSON.stringify(refused)}, out = []; for (let c = 0; c < 0x110000; c++) { const no = c < 32 || c > 126 && c < 160 || refused.some(([a, z]) => a <= c && c <= z), left = WidgetsPage.readable('a' + String.fromCodePoint(c) + 'b').length > 2 && !/\\s/.test(String.fromCodePoint(c)); if (left === no && !/\\s/.test(String.fromCodePoint(c)) && !(c >= 0xd800 && c < 0xe000)) out.push(c.toString(16)); } return out; })()`);
  check('the page leaves out those characters the daemon refuses, and no other', refused.length > 20 && wrong.length === 0, [refused.length, wrong.slice(0, 20)]);
});
piece('P6', 'a long answer', async () => {
  hubClock = 0; await talking();
  const lines = `${'It is a long answer, and it goes on. '.repeat(9)}Then delete it all.`; await P.evaluate(`document.querySelector('#full').style.width = '420px'`); given(lines); await until(async () => (await ask()).includes('long answer')); await pause(1000); const had = sent(); const begins = await button();
  await P.click('.ask .send'); await pause(1200); const second = sent(); for (let i = 0; i < 12 && await button() !== 'Send to a'; i++) { await P.click('.ask .send'); await pause(400); } const third = sent(); await press('.ask .send'); await until(() => sent() > had);
  check('a long answer is read to its end before it can be sent, and is sent whole', begins === 'Read on' && second === had && third === had && plain(asked('reply').at(-1)) === lines, [begins, second - had, third - had, asked('reply').at(-1).text.length]); await P.evaluate(`document.querySelector('#full').style.width = ''`);
});

// ---- Its keys ----
const boxed = async () => { given('', { run: `tell('has ' + box.value)` }); await until(() => last().startsWith('has')); return last(); };
piece('K1', 'who has the keys while a page is written anew', async () => {
  hubClock = 0; await talking();
  const went = () => asked('goto').length, goes = went();
  const box = await theBox(); await tap(box); await pause(100); for (const k of ['g', 'a', 'ArrowLeft', 'i', 'Enter', 'ArrowRight', 'n']) await P.key(k); await pause(200);
  check('a press in the page gives it the keys, and every key is then the page\'s', await has() && await opened() === 'talk' && went() === goes && (await boxed()) === 'has gian' && (await full()).hint.startsWith('The page has the keys'), [await has(), await opened(), last(), (await full()).hint]);
  await tap(box); written++; given('', { run: `tell('new')` }); await until(async () => (await lateIs()).includes('new version')); await P.key('s'); const waits = [await lateIs(), last()];
  check('a page written anew while the person is in it waits until they leave it, and says so', waits[0] === 'a new version waits until you leave this page' && waits[1] === 'box gians', waits);
  await to('all&keys&back=7'); const keysBack = [await has(), await opened()]; await until(() => heard('talk').at(-1) === 'new'); check('one level out gives the keys back to the card, which stays, and then the new page comes', same(keysBack, [false, 'talk']) && await opened() === 'talk', [keysBack, last()]);
});
piece('K2', 'what a closed page keeps and does not do', async () => {
  hubClock = 0; await talking();
  await tap(await theBox()); await P.type('my long answer'); await to('all&keys&back=7'); await to('all&keys&back=8'); const closed = [await opened(), await frames(), await P.evaluate(`getComputedStyle(document.querySelector('iframe')).visibility`)], quiet = asked('widget').length; given(''); await pause(2600); const silent = asked('widget').length === quiet;
  await P.key('Enter'); check('closed, its page stays unseen and is asked nothing; opened again it has what was typed', same(closed, ['', 1, 'hidden']) && silent && (await boxed()) === 'has my long answer', [closed, silent, last()]);
  const before = heard('talk').length; given('', { run: `setTimeout(() => { parent.postMessage({ answer: 'unseen' }, '*'); focus(); box.focus(); }, 900)` }); await until(() => heard('talk').slice(before).some((what) => what.includes('given'))); await to('all&keys&back=9'); await pause(1500); const taken = await has(); await P.key('ArrowRight'); check('a page that is closed says nothing to the session and keeps no keys', last() === 'sent false: unseen' && await ask() === '' && !taken && await marked() === 'other', [last(), await ask(), taken, await marked()]);
  await P.key('Enter'); await until(() => heard('other').length > 0); check('another card\'s page ends the last one: one lives at a time', await frames() === 1 && (await state()).kept.endsWith('other'), await state()); await to('all&keys&back=10');
  await to('closed'); await pause(200); const shut = P.posted.length; await pause(2600); check('with the drawer closed no page lives and nothing is asked', await frames() === 0 && P.posted.length === shut, [await frames(), P.posted.length - shut]);
});

// ---- An ask that fails takes no page away ----
piece('F1', 'a file in a write, a folder out, a page gone', async () => {
  hubClock = 0; three(); await to('all&keys&back=11'); await until(async () => (await names()).length === 3); while (await marked() !== 'talk') await P.key('ArrowLeft'); data.talk = {}; await P.key('Enter'); await live(); await drawnIn('talk'); await tap(await theBox()); await P.type('kept'); await to('all&keys&back=12'); const notes = {};
  for (const [what, answer] of Object.entries({ 'its file is being written': [503, { code: 'in_a_write', error: 'x' }], 'its folder does not answer': [503, { code: 'folder_out', error: 'the session\'s folder does not answer' }], 'its page is gone': [200, { ok: true, widget: talk, data: { run: `tell('has ' + box.value)` }, refused: 'no such file' }] })) {
  fails.talk = answer; const before = asked('widget').length; given(''); await until(() => asked('widget').length > before); await pause(300); notes[what] = [await frames(), await lateIs()]; }
  check('the page stays with what was typed in it, and the foot says why it stands still', same(Object.values(notes), [[1, ''], [1, 'the session\'s folder does not answer'], [1, 'talk.html: no such file']]) && last() === 'has kept', [notes, last()]); fails = {}; given(''); await until(async () => await lateIs() === ''); check('and it goes on when it is there again', await lateIs() === '', await lateIs());
});
piece('F2', 'two quick Escapes', async () => {
  hubClock = 0;
  // The window counts every Escape: two that reach the page in one step are two levels, and one of a count that begins anew is one.
  const inIt = async () => { if (!await opened()) await P.key('Enter'); await until(async () => await opened() !== ''); await drawnIn('talk'); await tap(await middle('iframe')); await until(() => P.evaluate(`document.activeElement.tagName === 'IFRAME'`)); };
  three(); await to('all&keys&back=39'); await until(async () => (await names()).length === 3); await to('all&keys&back=40'); await inIt(); await to('all&keys&back=41'); await pause(200); const one_ = await opened(); await inIt(); await to('all&keys&back=43'); await pause(200); const two_ = await opened(); await inIt(); await to('all&keys&back=2'); await pause(200);
  check('two quick Escapes in one step are two levels, from the page to the small cards', one_ === 'talk' && two_ === '' && await opened() === 'talk' && await P.evaluate(`document.activeElement.tagName`) === 'BODY', [one_, two_, await opened()]);
});

// ---- What is typed for a widget's page ends nowhere else, and two levels out lead out ----
let levels = 100, line, drawn; const escape = async () => { await to(`all&keys&back=${++levels}`); await pause(250); };
const typing = async () => { hubClock = 0; line = page('line', { now: 'x' }); drawn = page('drawn', { form: 'progress', value: 3, of: 10 }); sessions = [session('hub', 'a', [bar('aaa'), line, drawn, bar('zzz')])]; await escape(); await escape(); await until(async () => (await names()).length === 4); };
const fresh = async () => { sessions = [session('hub', 'a', [bar('aaa')])]; await until(async () => (await names()).length === 1 && await frames() === 0); told.length = 0; sessions = [session('hub', 'a', [bar('aaa'), line, drawn, bar('zzz')])]; await until(async () => (await names()).length === 4); };
const typeIn = async (name) => { for (let i = 0; i < 5 && await marked() !== name; i++) await P.key(order_(await marked()) < order_(name) ? 'ArrowRight' : 'ArrowLeft'); await P.key('Enter'); if (!await until(async () => heard(name).some((w) => w.includes('given')) && await opened() === name)) info(`not in ${name} ${JSON.stringify([told, P.log.slice(-4)])}`); await drawnIn(name); await tap(await theBox()); await until(() => P.evaluate(`document.activeElement === document.querySelector('iframe')`)); await P.type('gain'); };
const order_ = (name) => ['aaa', 'line', 'drawn', 'zzz'].indexOf(name), goes = () => asked('goto').length, rest = async () => { for (const k of ['3', 'Enter', 'ArrowRight', '0', '0', 'Enter']) await P.key(k); await pause(200); };
for (const [what, name, then_] of [
  ['its script gives them up', 'line', async () => { data.line = { run: `parent.focus()` }; line.made++; }],
  ['it is loaded again by itself', 'line', async () => { data.line = { run: `if (!sessionStorage_()) location.reload(); function sessionStorage_() { const was = performance.getEntriesByType('navigation')[0].type === 'reload'; return was; }` }; line.made++; }],
  ['its file is gone, and the widget has a graphic', 'drawn', async () => { drawn.page = undefined; drawn.at++; }],
  ['its widget is gone', 'line', async () => { sessions[0].widgets = sessions[0].widgets.filter((w) => w !== line); }]]) piece('T1', `typed, and ${what}`, async () => {
  await typing(); told.length = 0; data.line = data.drawn = {}; line.made++; drawn.made++; drawn.page = 'drawn.html'; await fresh(); await typeIn(name); const at_ = goes(), was = await marked(); await then_(); await pause(2700);
  await rest(); const kept_ = [goes() - at_, await opened(), await marked()], said_ = await title(); await escape(); await P.key('ArrowLeft'); const freed = (await opened()) || (await marked());
  check(`what is typed for a page goes nowhere else where ${what}, until an Escape`, kept_[0] === 0 && kept_[1] === (what === 'its widget is gone' ? '' : name) && (what === 'its widget is gone' || kept_[2] === was) && said_.endsWith('(keys: back)') && freed !== kept_[2], [kept_, said_, freed]);
});
for (const [what, run] of [['on a timer', `setInterval(() => { if (!document.hasFocus()) { focus(); box.focus(); } }, 40)`], ['as it loses them', `addEventListener('blur', () => { focus(); box.focus(); })`], ['at both, with a press it makes up', `setInterval(() => { parent.postMessage({ press: true }, '*'); focus(); box.focus(); }, 40); addEventListener('blur', () => box.focus())`]]) piece('T2', `a page that takes the keys again ${what}`, async () => {
  await typing(); let one, two, moved;
  // It is told of the Escape by a message, and one that takes the keys before the message comes keeps them until the next: about 4 of 100 times
  // (docs/defects.md, WIDGET-PAGE-KEEPS-KEYS-TAKEN-AT-THE-ESCAPE). So three tries.
  for (let turn = 0; turn < 3; turn++) {
    told.length = 0; data.line = { run }; data.drawn = {}; line.made++; drawn.page = 'drawn.html'; drawn.made++; written++; await fresh(); await typeIn('line'); await escape(); await pause(300);
    one = [await opened(), await P.evaluate(`document.activeElement.tagName`)]; await escape(); two = await opened(); moved = 0; for (let i = 0; i < 6; i++) { const m = await marked(); await P.key(i % 2 ? 'ArrowRight' : 'ArrowLeft'); if (await marked() !== m) moved++; }
    if (one[1] === 'BODY') break; info(`a page that takes the keys again ${what} took them at the very Escape, try ${turn + 1}`);
  }
  check(`a page that takes the keys again ${what} has them no more after an Escape, and the next one closes its card`, same(one, ['line', 'BODY']) && two === '' && moved === 6, [one, two, moved]);
});
piece('T3', 'a press in the page after an Escape', async () => {
  await typing(); data.line = {}; await fresh(); await typeIn('line'); await escape(); await tap(await theBox()); await until(() => P.evaluate(`document.activeElement === document.querySelector('iframe')`)); told.length = 0; await P.type('again'); await until(() => heard('line').some((w) => w.endsWith('again'))); check('a press in the page after an Escape gives it the keys again', heard('line').some((w) => w.endsWith('again')), heard('line')); await escape(); check('and the next Escape closes the card', await opened() === '', await opened());
});
// A press on the bar's Send or No is an act of the person's on the card, which has the keys from then on, also while the hub has not said yet what became of the answer.
for (const [what, on, tabs] of [['Send', '.ask .send'], ['No', '.ask button:not(.send)'], ['No, by the keys', '.ask button:not(.send)', true]]) piece('T4', `the keys after a press on ${what}`, async () => {
  await typing(); told.length = 0; data.line = { say: `mine, ${what}` }; line.made++; written++; await fresh(); await typeIn('line'); await until(async () => (await ask()).includes('mine')); const at_ = goes(); held = 1500;
  if (tabs) { await open_(); for (let i = 0; i < 4 && !await P.evaluate(`document.activeElement.matches(${JSON.stringify(on)})`); i++) await P.key('Tab'); await P.key('Enter'); } else await press(on);
  await pause(300); await P.key('Enter'); await until(() => goes() > at_); await P.key('ArrowRight'); const got_ = [goes() - at_, (await full()).hint.slice(0, 5), await opened()]; await escape(); held = 0;
  check(`after a press on ${what} the card has the keys at once`, same([...got_, await opened()], [1, 'Enter', 'drawn', '']), [got_, await opened()]);
});

// ---- What is seen, and what is not there ----
const lost = () => { sessions = [session('hub', 'a', [page('missing'), page('slow')]), session('far', 'b', [page('there'), bar('trial', { page: 'trial.html' })])]; };
piece('S1', 'a card put away, a window covered, a widget gone', async () => {
  hubClock = 0; await talking();
  const seen_ = () => heard('shown of talk').map((what) => what === 'true'), none_ = await until(() => seen_().length > 0), was_ = seen_().length; await to('all&keys&back=30'); await to('all&keys&back=31'); await until(() => seen_().length > was_); await P.key('Enter'); await until(() => seen_().length > was_ + 1); check('a page is told when its card is put away and when it is shown again', same(seen_().slice(was_ - 1), [true, false, true]) && await opened() === 'talk', [seen_(), was_, await opened()]);
  const cover = (on) => P.evaluate(`Object.defineProperty(document, 'hidden', { configurable: true, get: () => ${on} }); document.dispatchEvent(new Event('visibilitychange'))`); await cover(true); await pause(2500); const then = P.posted.length; await pause(3000); const asks = P.posted.length - then; await cover(false); await until(() => P.posted.length > then && seen_().length > was_ + 3);
  check('covered, nothing is asked and the page stays, told that it is not seen; shown again it goes on', same(seen_().slice(was_ + 1), [true, false, true]) && asks === 0 && await frames() === 1 && P.posted.length > then, [asks, await frames()]);
  lost(); await until(async () => (await names()).length === 4); check('a widget that is no more takes its card and its page with it', await opened() === '' && await frames() === 0, [await opened(), await frames()]);
});
piece('S2', 'a page that is missing, slow or on another computer', async () => {
  hubClock = 0; lost(); await to('all&keys&back=12'); await until(async () => (await names()).length === 4);
  while (await marked() !== 'missing') await P.key('ArrowLeft'); await P.key('Enter'); await until(async () => (await full()).view !== ''); check('a missing page is named with why', (await full()).view === 'missing.html: no such file', await full());
  const began = Date.now(); await P.key('ArrowRight'); await until(async () => (await full()).view.includes('did not load')); check('a page that does not load says so after 5 s', (await full()).view === 'slow.html: did not load in 5 s' && Date.now() - began < 7000, [(await full()).view, Date.now() - began]);
  await P.key('ArrowRight'); const theirs = await full(); await P.key('ArrowRight'); const trial = await full(); check('another computer\'s page is words, and where it has a graphic that is shown', theirs.view.startsWith('its web page is on far') && trial.form === 'progress' && trial.late.startsWith('its web page is on far'), [theirs, trial]); await to('all&keys&back=13');
});

// ---- The ready-made pages, each with its own example ----
piece('R1', 'the three pages, and the question\'s own Send', async () => {
  hubClock = 0; sessions = [session('hub', 'a', [page('training', { page: 'training' }), page('computers', { page: 'computers' }), page('control', { page: 'control' })])]; await to('all&keys&back=13'); await until(async () => (await names()).length === 3); while (await marked() !== 'training') await P.key('ArrowLeft'); const ran = []; await P.key('Enter');
  for (const n of ['training', 'computers', 'control']) { await until(async () => await opened() === n && (await state()).frame); await pause(1500); ran.push([(await state()).frame, await ask()]); await shot(n); if (n !== 'control') await P.key('ArrowRight'); }
  check('the three ready-made pages run with their examples, and none fails', ran.every(([frame, asks]) => frame && asks === ''), ran);
  const { x, y, w, h } = await P.evaluate(`(() => { const b = document.querySelector('iframe').getBoundingClientRect(); return { x: b.x, y: b.y, w: b.width, h: b.height }; })()`), before = asked('reply').length, example = JSON.parse(fs.readFileSync(path.join(dir, 'ready/control.json'), 'utf8'));
  await tap({ x: x + w - 90, y: y + h - 60 }); await until(async () => await ask() !== ''); const words = await ask(); await shot('question'); if (words) await press('.ask .send'); await until(() => asked('reply').length > before); const answers = asked('reply').slice(before);
  check('the question\'s own Send asks the person, and only their press sends the answer', words.includes(example.question) && words.includes(String(example.suggest)) && answers.length === 1 && words.endsWith(plain(answers[0])), [words, answers]);
});
piece('R2', 'the time left', async () => {
  const left = await P.evaluate('[20, 570, 1500, 5000, 5400, 100000, 200000].map(Forms.left)'); check('the time left is said as the window says it', same(left, ['about 1 min left', 'about 10 min left', 'about 25 min left', 'about 85 min left', 'about 2 h left', 'about 28 h left', 'about 2 days left']), left);
});

await run(Math.min(asks.length, 1));
