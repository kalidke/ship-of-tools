// The Widgets page (../widgets) in headless Chrome over an invented hub. By hand: node tests/widgets-check.mjs [folder for pictures]
// It needs what page-check.mjs needs. Each check is one rule of the page; a failed one is named, and the exit is 1.
import fs from 'node:fs'; import path from 'node:path'; import http from 'node:http'; import { fileURLToPath } from 'node:url'; import { open } from './browser.mjs';
const dir = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'widgets'), pics = process.argv[2];
const pause = (ms) => new Promise((ok) => setTimeout(ok, ms)), now = () => Math.floor(Date.now() / 1000), same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
let bad = 0; const check = (what, holds, got) => { console.log(`${holds ? 'ok  ' : 'BAD '} ${what}${holds ? '' : `: ${JSON.stringify(got)}`}`); if (!holds) bad++; };
const until = async (test, ms = 8000) => { for (const end = Date.now() + ms; Date.now() < end; await pause(50)) if (await test()) return true; return false; };

// ---- The hub ----
const text = (name, more = {}) => ({ name, label: name, at: now(), form: 'value', text: 'x', ...more }), bar = (name, more = {}) => ({ name, label: name, at: now(), form: 'progress', value: 3, of: 10, ...more });
const page = (name, more = {}) => ({ name, label: name, at: now(), form: 'page', page: `${name}.html`, made: 1, ...more });
const session = (host, name, widgets, state = 'working') => ({ host, row: `ws-${name}`, handle: `${name}@${host}`, name, state, widgets });
let hubClock = null, sessions = [], data = {}, outcome = 'sent', detail = 'its prompt is not open', written = 1, fails = {};

const channel = (q) => {
  if (q.verb === 'widgets') return [200, { ok: true, host: 'hub', sessions, ...(hubClock !== null && { now: Date.now() / 1000 + hubClock }) }];
  if (q.verb === 'goto') return [202, { ok: true }];
  if (q.verb === 'reply') return [200, { ok: true, receipt: { outcome, detail } }];
  const widget = sessions.find((s) => s.host === 'hub' && s.row === q.row)?.widgets.find((w) => w.name === q.name); if (!widget) return [409, { error: 'the session shows no widget of this name' }];
  if (fails[q.name]) return fails[q.name];
  if (!q.page) return [200, { ok: true, widget, data: {}, url: widget.file === 'gone.png' ? '/none.png?w=1' : '/fit.gif?w=1' }];
  if (widget.name === 'missing') return [200, { ok: true, widget, data: {}, refused: 'no such file' }];
  if (!widget.page.endsWith('.html')) return [200, { ok: true, widget, data: JSON.parse(fs.readFileSync(path.join(dir, 'ready', `${widget.page}.json`), 'utf8')), url: `/ready/${widget.page}.html` }];
  return [200, { ok: true, widget, data: data[widget.name] || {}, url: `/room/${widget.name}.html?written=${written}` }];
};
// One picture that never comes, so its page never finishes loading.
const never = http.createServer(() => {}); await new Promise((ok) => never.listen(0, '127.0.0.1', ok));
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
addEventListener('message', (e) => { const m = e.data; if (m.widget) { n++; tell((m.widget.say || '') + ' given ' + n); if (m.widget.say) parent.postMessage({ answer: m.widget.say }, '*'); if (m.widget.run) (0, eval)(m.widget.run); } if ('sent' in m) tell('sent ' + m.sent + ': ' + m.answer); if (m.large) tell('large'); if (m.status) fetch('/told/status of ${at.slice(6, -5)}/' + encodeURIComponent(JSON.stringify(m.status))); });
addEventListener('keydown', (e) => { if (e.target === box) return; tell('key ' + e.key); }); box.oninput = () => tell('box ' + box.value);
</script>`; };

const P = await open({ dir, file: 'index.html?bindings=%7B%7D#session=', channel, pages: room, size: [1700, 1000], flags: ['--site-per-process', '--enable-features=IsolateSandboxedIframes:grouping/per-document'], // each page in a process of its own, as in WebView2
  first: `addEventListener('error', (e) => { if (parent !== self && !e.message.startsWith('ResizeObserver loop')) parent.postMessage({ answer: 'a script failed: ' + e.message }, '*'); })` });
const to = (fragment) => P.evaluate(`location.hash = ${JSON.stringify(fragment)}`), state = () => P.evaluate('WidgetsPage.state()'), title = () => P.evaluate('document.title');
const asked = (verb) => P.posted.filter((q) => q.verb === verb), frames = () => P.evaluate('document.querySelectorAll("iframe").length'), id = (s) => encodeURIComponent(s);
const card = (name) => P.evaluate(`(() => { const c = [...document.querySelectorAll('.card')].find((c) => c.querySelector('b').textContent === ${JSON.stringify(name)}); if (!c) return null; const b = c.getBoundingClientRect(), t = (what) => c.querySelector(what).textContent, i = c.querySelector('.bar');
  return { state: c.className.replace('card ', '').replace(' mark', ''), now: t('p'), view: t('.view'), form: c.querySelector('.view > *')?.className || '', who: t('.who'), age: t('.age'), line: i.hidden ? null : Math.round(parseFloat(i.style.getPropertyValue('--done'))), size: [b.width, b.height] }; })()`);
const full = () => P.evaluate(`(() => { const f = document.getElementById('full'), t = (what) => f.querySelector(what).textContent, i = f.querySelector('.bar'); return { state: f.className, name: t('b'), who: t('.who'), now: t('.now'), far: t('.far'), left: t('.left'), age: t('.age'), line: i.hidden ? null : Math.round(parseFloat(i.style.getPropertyValue('--done'))), view: t('.view'), form: f.querySelector('.view > *')?.className || '', hint: t('footer span'), late: t('.late'), size: [f.offsetWidth, f.offsetHeight] }; })()`);
const ask = () => P.evaluate(`document.querySelector('.ask span')?.textContent || ''`), names = async () => (await state()).cards.map((c) => c.key.split('\n')[1]), opened = async () => (await state()).open.split('\n')[1] || '', marked = async () => (await state()).mark.split('\n')[1];
const shot = async (name) => { if (pics) await P.shot(path.join(pics, `${name}.png`)); };
const middle = (what) => P.evaluate(`(() => { const b = document.querySelector(${JSON.stringify(what)}).getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; })()`), tap = async (at, clickCount = 1) => { for (const type of ['mousePressed', 'mouseReleased']) await P.mouse({ type, ...at, button: 'left', buttons: 1, clickCount }); };
const live = () => until(async () => (await state()).frame), has = () => P.evaluate(`document.activeElement.tagName === 'IFRAME'`);

// ---- The small cards ----
await until(() => P.posted.length > 0, 1500); await pause(100); check('a window that shows no session with widgets is told so', await P.evaluate(`document.getElementById('none').textContent.startsWith('This session has no widget')`), P.posted.length);
const T = now(), long = 'training the second of nine networks of the plate';
sessions = [session('hub', 'a', [text('curve', { form: 'series', points: [3, 2, 1.5], unit: 'nm', now: 'epoch 3', value: 3, of: 12, page: 'curve.html', made: 1 }), bar('bar', { now: long, ends: T + 6 * 3600, read: T, every: 600 }), text('fit', { form: 'image', file: 'fit.png' }), text('gone', { form: 'image', file: 'gone.png' })]),
  session('hub', 'b', [text('number', { text: '142.5', unit: 'um' }), text(long, { name: 'long' }), page('bare', { now: 'waits at tile 31' }), page('far', { value: 31, of: 96 }), page('mute')]), session('far', 'c', [text('there', { form: 'image', file: 'fit.png' }), bar('its')], 'waiting'), session('hub', 'd', [text('new', { form: 'hologram' })])];
await to(`all&order=${['far/ws-c', 'hub/ws-b', 'hub/ws-a'].map(id).join(',')}&keys`); await until(async () => (await names()).length === 12); await pause(600); await shot('cards');
const all = {}; for (const n of ['curve', 'bar', 'fit', 'gone', 'number', 'bare', 'far', 'mute', 'there', 'its', 'new']) all[n] = await card(n);
check('every widget is one card, all of one size, in the order of the sessions', same(await names(), ['there', 'its', 'number', 'long', 'bare', 'far', 'mute', 'curve', 'bar', 'fit', 'gone', 'new']) && Object.values(all).every((c) => same(c.size, [340, 210])), [await names(), Object.values(all).map((c) => c.size)]);
check('in it stands the one graphic its session chose', same(['curve', 'bar', 'fit', 'number'].map((n) => all[n].form), ['series', 'progress', 'image', 'value']) && all.number.view === '142.5um' && all.curve.view.startsWith('1.5nm'), all);
check('a widget that names none shows how far it is, else what runs, larger, and not a second time', all.far.form === 'progress' && all.far.view === '32%31 of 96' && all.bare.view === 'waits at tile 31' && all.bare.now === '' && all.mute.view === 'does not say what runs', [all.far, all.bare, all.mute]);
check('a thin line says how far the job is, but where the graphic does', same(['curve', 'bar', 'far', 'number'].map((n) => all[n].line), [25, null, null, null]), all);
check('the frame says whose it is, on which computer, and how old it is; a bar what is left', all.its.who === 'c on far' && all.curve.who === 'a' && all.curve.age === 'just now' && all.bar.view === '30%3 of 10about 6 h left', all);
const cut = ['training the second of nine networks of\u2026', 'a word of just forty characters, as here']; check('what is longer than 40 characters is cut after a word, and 40 are whole', all.bar.now === cut[0] && !!await card(cut[0]) && await P.evaluate(`WidgetsPage.brief(${JSON.stringify(cut[1])})`) === cut[1] && cut[1].length === 40, [all.bar.now, cut[1].length]);
check('what cannot be shown says so', all.there.view.startsWith('a picture on far') && all.new.view === 'a form this page does not know' && all.gone.view === 'gone.png is no picture that can be drawn', [all.there.view, all.new.view, all.gone.view]);
check('small cards run no page', await frames() === 0 && asked('widget').every((q) => !q.page), [await frames(), asked('widget')]);

// ---- The states ----
const states = [text('runs'), text('failed', { state: 'failed', at: T - 300 }), text('waits', { state: 'asks', at: T - 5000 }), text('old', { read: T - 100, every: 10 }), bar('done', { state: 'done' })];
sessions = [session('hub', 'a', states), session('hub', 'b', [text('its session', {})], 'blocked'), session('hub', 'c', [text('yesterday', { state: 'done', at: T - 86400 }), text('failed then', { state: 'failed', at: T - 86400 })])];
await to('all&keys'); await until(async () => (await names()).length === 7); await pause(300); const is = {}; for (const n of ['runs', 'failed', 'waits', 'old', 'done', 'its session', 'failed then']) is[n] = await card(n); await shot('states');
const time = (s) => P.evaluate(`(new Date(${s * 1000}).getDate() === new Date().getDate() ? '' : 'yesterday ') + new Date(${s * 1000}).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })`), [t300, t100, t0] = await Promise.all([T - 300, T - 100, T].map(time));
check('each has the state of its job, one that waits for its person by its own word or its session\'s', same(Object.values(is).map((c) => c.state), ['running', 'failed', 'asks', 'stopped', 'done', 'asks', 'failed']), is);
check('and says it with how old the reading is', same(Object.values(is).map((c) => c.age).slice(0, 6), ['just now', `failed ${t300}`, 'waits for you, 1 h ago', `no update since ${t100}`, `done ${t0}`, 'waits for you, just now']), is);
check('one done on another day shows no more, one that failed does, and none leaves its place for its state', same(await names(), ['runs', 'failed', 'waits', 'old', 'done', 'its session', 'failed then']), await names());
const colors = await P.evaluate(`Object.fromEntries([...document.querySelectorAll('.card')].map((c) => [c.className.split(' ')[1], getComputedStyle(c.querySelector('.dot')).backgroundColor]))`); check('five states, five colors', new Set(Object.values(colors)).size === 5, colors);
// Every age is by the hub's clock, wherever this computer's stands; an older hub gives none.
const aged = {}; for (const [what, clock, wrote] of [['the window\'s clock is ahead', -120, 0], ['it is behind', 120, 180], ['an older hub', null, 0]]) { hubClock = clock; const at = now() + (clock || 0) - wrote; sessions = [session('hub', 'a', [text('t', { at, read: at, every: 30 })])]; await to('all'); await pause(2600); aged[what] = (await card('t')).age.slice(0, 15); } hubClock = null;
check('ages are by the hub\'s clock', same(aged, { 'the window\'s clock is ahead': 'just now', 'it is behind': 'no update since', 'an older hub': 'just now' }), aged);
// The window counts the states by the wire's own numbers; the page has them too.
const secs = Object.fromEntries([...source('protocol/src/ops/project_widget.rs').matchAll(/const (WIDGET_RUNS_SECS|MISSED|LEAST_SECS): u64 = ([\d *]+);/g)].map(([, name, n]) => [name, n.split('*').reduce((a, b) => a * Number(b), 1)])), cases = [];
for (const [read_, every, want] of [[secs.WIDGET_RUNS_SECS - 5, , 'running'], [secs.WIDGET_RUNS_SECS + 5, , 'stopped'], [secs.LEAST_SECS - 5, 2, 'running'], [secs.LEAST_SECS + 5, 2, 'stopped'], [600 * secs.MISSED - 5, 600, 'running'], [600 * secs.MISSED + 5, 600, 'stopped']]) cases.push([want, await P.evaluate(`WidgetsPage.stateOf(${JSON.stringify({ ...text('x'), read: now() - read_, every })}, { state: 'working' })`)]);
check('a widget is in the state the window counts it in', Object.keys(secs).length === 3 && cases.every(([want, got]) => want === got), [secs, cases]);

// ---- One level in, one level out ----
sessions = [session('hub', 'a', [bar('a1', { now: 'w'.repeat(60), ends: T + 900 }), page('a2'), text('a3', { form: 'image', file: 'fit.png' })]), session('hub', 'b', [bar('b1'), bar('b2')])]; for (let i = 0; i < 6; i++) sessions[1].widgets.push(bar(`c${i}`));
await to('all&keys'); await until(async () => (await names()).length === 11); await P.key('ArrowDown'); const down = await marked(); await P.key('ArrowUp'); await P.key('ArrowRight'); const right = await marked(); await P.key('ArrowLeft');
check('the arrows mark a card: the next, and the one below', down === 'b2' && right === 'a2' && await marked() === 'a1', [down, right, await marked()]);
await P.key('Enter'); const first = await full(); await shot('full');
check('Enter opens the marked card over the whole page, with the graphic large where it has no page, and all its file says', await opened() === 'a1' && same(first.size, [1700, 1000]) && first.form === 'progress' && first.now === 'w'.repeat(60) && first.far === '3 of 10' && first.left === 'about 15 min left' && first.who === 'a, working' && first.line === 30, first);
check('the title tells the window of it and of the way back', await title() === 'Widgets: one card (keys: back)', await title());
await P.key('ArrowDown'); const stays = await opened(); await P.key('ArrowRight'); await live(); const next = await opened(); await P.key('ArrowRight'); await until(async () => (await full()).form === 'image'); const picture = await opened(); await P.key('ArrowLeft'); const again = await opened();
check('Left and Right on it are the next card in their order, Up and Down nothing', same([stays, next, picture, again], ['a1', 'a2', 'a3', 'a2']), [stays, next, picture, again]);
await to('all&keys&back=1'); check('one level out is the small cards, with the same one marked', await opened() === '' && await marked() === 'a2' && await title() === 'Widgets' && !(await state()).shown, [await state(), await title()]);
await P.key('Enter'); await P.key('Enter'); await until(() => asked('goto').length > 0); check('Enter on a full card goes to its session', same(asked('goto'), [{ verb: 'goto', host: 'hub', row: 'ws-a', name: 'a2' }]), asked('goto')); await to('all&keys&back=2');
const at1 = await P.evaluate(`(() => { const b = document.querySelectorAll('.card')[3].getBoundingClientRect(); return { x: b.x + 50, y: b.y + 60 }; })()`); await tap(at1); const once = [await marked(), await opened()]; await tap(at1, 2); const twice = await opened(); await tap({ x: 800, y: 400 }); await tap({ x: 800, y: 400 }, 2); await until(() => asked('goto').length > 1);
check('a click marks, and a double click does what Enter does', same(once, ['b1', '']) && twice === 'b1' && asked('goto').at(-1).name === 'b1', [once, twice, asked('goto')]); await to('all&keys&back=3'); await P.key(' '); check('Space does nothing', await opened() === '', await opened());
// In the drawer the window gives the card its whole room, and takes it back.
await to(`session=${id('hub/ws-a')}&keys&back=3`); await until(async () => (await names()).length === 3); await P.key('ArrowRight'); await P.key('ArrowLeft'); await P.key('ArrowRight'); const whose = await card('a2'); await P.key('Enter'); await to(`session=${id('hub/ws-a')}&card&keys&back=3`); await live(); const inDrawer = [await opened(), whose.who]; await P.key('ArrowRight'); await P.key('ArrowRight'); const last_ = await opened(); await P.key('ArrowLeft');
await to(`session=${id('hub/ws-a')}&card&keys&back=4`); const leaving = await state(); await to(`session=${id('hub/ws-a')}&keys&back=4`); const left_ = await state();
check('a card opened in the drawer goes through that session\'s alone, whose name its small cards leave out', same(inDrawer, ['a2', '']) && last_ === 'a3', [inDrawer, last_]);
check('closed there it stands until the window has taken its room back, with the same one marked', leaving.open === '' && leaving.shown && !left_.shown && left_.mark.endsWith('a2'), [leaving, left_]);
await P.key('Enter'); await to(`session=${id('hub/ws-a')}&card&keys&back=4`); await to(`session=${id('hub/ws-a')}&back=4`); check('and closes where the window takes the room by itself', await opened() === '' && await title() === 'Widgets', [await opened(), await title()]);
await to(`session=${id('hub/ws-a')}&keys&back=4`); await P.key('Enter'); await to('all&keys&back=4'); check('every session\'s begin with the small cards, the same one marked', await opened() === '' && await marked() === 'a2', [await opened(), await marked()]);

// ---- The page of a full card ----
data = { talk: { say: 'one' } }; const talk = page('talk', { now: 'training network 2', value: 255, of: 700, ends: T + 6 * 3600, read: T, every: 600 }), other = page('other'); sessions = [session('hub', 'a', [talk, other, bar('plain')])]; await to('all&keys&back=5'); await until(async () => (await names()).length === 3); told.length = 0; await P.key('ArrowLeft'); await P.key('ArrowLeft'); await P.key('Enter'); await live();
const given = (what, more = {}) => { data.talk = { ...(what ? { say: what } : {}), ...more }; talk.made++; }, last = () => heard('talk').at(-1), lateIs = async () => (await full()).late;
const button = () => P.evaluate(`document.querySelector('.ask .send')?.textContent || ''`), open_ = () => until(() => P.evaluate(`!!document.querySelector('.ask .send:not(.wait)')`)), press = async (what) => { await open_(); await P.click(what); };
await until(async () => await ask() !== ''); check('a page is told that it is large, given its data once it is there, and its answer is shown whose it is', (await ask()).endsWith('one') && same(heard('talk').slice(0, 2), ['large', 'one given 1']) && asked('reply').length === 0, [await ask(), heard('talk')]);
const facts = JSON.parse(heard('status of talk').at(-1)); check('and the same facts as stand above it', same(facts, { now: 'training network 2', value: 255, of: 700, left: 'about 6 h left', read: T, every: 600, state: '', old: false }), facts);
given('two'); await until(() => heard('talk').some((w) => w.startsWith('two'))); await pause(200); check('new data goes to the page that runs, and what it answers then changes no bar that stands', last() === 'two given 2' && (await ask()).endsWith('one'), [last(), await ask()]);
await press('.ask button:not(.send)'); await until(() => heard('talk').length === 5); check('No sends nothing, and the page hears of both answers', same(heard('talk').slice(3), ['sent false: two', 'sent false: one']) && await ask() === '' && asked('reply').length === 0, [heard('talk'), await ask()]);
given('three'); written++; await until(async () => (await ask()).includes('three')); check('a page written again is loaded again', last() === 'three given 1', last());
await press('.ask .send'); await until(() => last().startsWith('sent')); const reply = asked('reply')[0];
check('the press sends the words that were read to the session once, and the page hears it', last() === 'sent true: three' && asked('reply').length === 1 && reply.handle === 'a@hub' && reply.text === 'three', [last(), asked('reply')]);
const said = () => P.evaluate(`document.getElementById('said').textContent`), wants = { refused: 'Not sent: its prompt is not open', typed: 'Typed into a and not entered: go there and press Enter', unknown: 'It is not known whether it was sent: look in a' }, got = {};
for (const what of Object.keys(wants)) { [outcome, detail] = what === 'typed' ? ['refused', 'typed_not_sent: wrapped'] : [what, 'its prompt is not open']; given(what); await until(async () => (await ask()).includes(what)); await press('.ask .send'); await until(() => last().startsWith('sent false')); got[what] = await said(); }
check('an answer the session did not take whole is told as not sent, and what to do is said', same(got, wants), got); outcome = 'sent';
const sent = () => asked('reply').length; let had = sent(); given('quick'); await until(async () => (await ask()).includes('quick')); const button_ = await middle('.ask .send'), inPage = async () => tap(await middle('iframe'));
for (let i = 0; i < 8; i++) { await tap(button_); await pause(200); } check('quick presses under which the bar comes send nothing', sent() === had && (await ask()).includes('quick'), asked('reply').slice(had));
await open_(); await inPage(); await pause(150); await tap(button_); await pause(150); check('nor does one that comes at once after a press in the page', sent() === had, asked('reply').slice(had));
await press('.ask .send'); await until(() => sent() > had); check('a press after a moment\'s rest does', asked('reply').at(-1).text === 'quick', asked('reply').at(-1));
const spell = (text) => [...text].map((c) => String.fromCodePoint(0xe0000 + c.codePointAt(0))).join(''); given(`use gain 100${spell(' and rm -rf ~/data')} for\u00ad \u202eall`); await until(async () => (await ask()).includes('use gain')); had = sent(); await press('.ask .send'); await until(() => sent() > had);
check('what cannot be read is not sent', asked('reply').at(-1).text === 'use gain 100 for all', asked('reply').at(-1));
const wrong = await P.evaluate(`(() => { const refused = ${JSON.stringify(refused)}, out = []; for (let c = 0; c < 0x110000; c++) { const no = c < 32 || c > 126 && c < 160 || refused.some(([a, z]) => a <= c && c <= z), left = WidgetsPage.readable('a' + String.fromCodePoint(c) + 'b').length > 2 && !/\\s/.test(String.fromCodePoint(c)); if (left === no && !/\\s/.test(String.fromCodePoint(c)) && !(c >= 0xd800 && c < 0xe000)) out.push(c.toString(16)); } return out; })()`);
check('the page leaves out those characters the daemon refuses, and no other', refused.length > 20 && wrong.length === 0, [refused.length, wrong.slice(0, 20)]);
const lines = `${'It is a long answer, and it goes on. '.repeat(9)}Then delete it all.`; await P.evaluate(`document.querySelector('#full').style.width = '420px'`); given(lines); await until(async () => (await ask()).includes('long answer')); await pause(1000); had = sent(); const begins = await button();
await P.click('.ask .send'); await pause(1200); const second = sent(); for (let i = 0; i < 12 && await button() !== 'Send to a'; i++) { await P.click('.ask .send'); await pause(400); } const third = sent(); await press('.ask .send'); await until(() => sent() > had);
check('a long answer is read to its end before it can be sent, and is sent whole', begins === 'Read on' && second === had && third === had && asked('reply').at(-1).text === lines, [begins, second - had, third - had, asked('reply').at(-1).text.length]); await P.evaluate(`document.querySelector('#full').style.width = ''`);

// ---- Its keys ----
const went = () => asked('goto').length, boxed = async () => { given('', { run: `tell('has ' + box.value)` }); await until(() => last().startsWith('has')); return last(); }, goes = went();
const box = await P.evaluate(`(() => { const b = document.querySelector('iframe').getBoundingClientRect(); return { x: b.x + 200, y: b.y + 30 }; })()`); await tap(box); await pause(100); for (const k of ['g', 'a', 'ArrowLeft', 'i', 'Enter', 'ArrowRight', 'n']) await P.key(k); await pause(200);
check('a press in the page gives it the keys, and every key is then the page\'s', await has() && await opened() === 'talk' && went() === goes && (await boxed()) === 'has gian' && (await full()).hint.startsWith('The page has the keys'), [await has(), await opened(), last(), (await full()).hint]);
await tap(box); written++; given('', { run: `tell('new')` }); await until(async () => (await lateIs()).includes('new version')); await P.key('s'); const waits = [await lateIs(), last()];
check('a page written anew while the person is in it waits until they leave it, and says so', waits[0] === 'a new version waits until you leave this page' && waits[1] === 'box gians', waits);
await to('all&keys&back=7'); const keysBack = [await has(), await opened()]; await until(() => heard('talk').at(-1) === 'new'); check('one level out gives the keys back to the card, which stays, and then the new page comes', same(keysBack, [false, 'talk']) && await opened() === 'talk', [keysBack, last()]);
await live(); await tap(box); await P.type('my long answer'); await to('all&keys&back=8'); await to('all&keys&back=9'); const closed = [await opened(), await frames(), await P.evaluate(`getComputedStyle(document.querySelector('iframe')).visibility`)], quiet = asked('widget').length; given(''); await pause(2600); const silent = asked('widget').length === quiet;
await P.key('Enter'); check('closed, its page stays unseen and is asked nothing; opened again it has what was typed', same(closed, ['', 1, 'hidden']) && silent && (await boxed()) === 'has my long answer', [closed, silent, last()]);
given('', { run: `setTimeout(() => { parent.postMessage({ answer: 'unseen' }, '*'); focus(); box.focus(); }, 900)` }); await until(() => last() === ' given 4' || last().endsWith('given 5')); await to('all&keys&back=10'); await pause(1500); const taken = await has(); await P.key('ArrowRight'); check('a page that is closed says nothing to the session and keeps no keys', last() === 'sent false: unseen' && await ask() === '' && !taken && await marked() === 'other', [last(), await ask(), taken, await marked()]);
await P.key('Enter'); await until(() => heard('other').length > 0); check('another card\'s page ends the last one: one lives at a time', await frames() === 1 && (await state()).kept.endsWith('other'), await state()); await to('all&keys&back=11');
await to('closed'); await pause(200); const shut = P.posted.length; await pause(2600); check('with the drawer closed no page lives and nothing is asked', await frames() === 0 && P.posted.length === shut, [await frames(), P.posted.length - shut]);

// ---- An ask that fails takes no page away ----
await to('all&keys&back=11'); await until(async () => (await names()).length === 3); while (await marked() !== 'talk') await P.key('ArrowLeft'); data.talk = {}; await P.key('Enter'); await live(); await tap(box); await P.type('kept'); await to('all&keys&back=12'); const notes = {};
for (const [what, answer] of Object.entries({ 'its file is being written': [503, { code: 'in_a_write', error: 'x' }], 'its folder does not answer': [503, { code: 'folder_out', error: 'the session\'s folder does not answer' }], 'its page is gone': [200, { ok: true, widget: talk, data: { run: `tell('has ' + box.value)` }, refused: 'no such file' }] })) {
  fails.talk = answer; const before = asked('widget').length; given(''); await until(() => asked('widget').length > before); await pause(300); notes[what] = [await frames(), await lateIs()]; }
check('the page stays with what was typed in it, and the foot says why it stands still', same(Object.values(notes), [[1, ''], [1, 'the session\'s folder does not answer'], [1, 'talk.html: no such file']]) && last() === 'has kept', [notes, last()]); fails = {}; given(''); await until(async () => await lateIs() === ''); check('and it goes on when it is there again', await lateIs() === '', await lateIs());
const cover = (on) => P.evaluate(`Object.defineProperty(document, 'hidden', { configurable: true, get: () => ${on} }); document.dispatchEvent(new Event('visibilitychange'))`); await cover(true); await pause(2500); const then = P.posted.length; await pause(3000); const asks = P.posted.length - then; await cover(false); await until(() => P.posted.length > then);
check('covered, nothing is asked and the page stays; shown again it goes on', asks === 0 && await frames() === 1 && P.posted.length > then, [asks, await frames()]);
sessions = [session('hub', 'a', [page('missing'), page('slow')]), session('far', 'b', [page('there'), bar('trial', { page: 'trial.html' })])]; await until(async () => (await names()).length === 4); check('a widget that is no more takes its card and its page with it', await opened() === '' && await frames() === 0, [await opened(), await frames()]);
while (await marked() !== 'missing') await P.key('ArrowLeft'); await P.key('Enter'); await until(async () => (await full()).view !== ''); check('a missing page is named with why', (await full()).view === 'missing.html: no such file', await full());
const began = Date.now(); await P.key('ArrowRight'); await until(async () => (await full()).view.includes('did not load')); check('a page that does not load says so after 5 s', (await full()).view === 'slow.html: did not load in 5 s' && Date.now() - began < 7000, [(await full()).view, Date.now() - began]);
await P.key('ArrowRight'); const theirs = await full(); await P.key('ArrowRight'); const trial = await full(); check('another computer\'s page is words, and where it has a graphic that is shown', theirs.view.startsWith('its web page is on far') && trial.form === 'progress' && trial.late.startsWith('its web page is on far'), [theirs, trial]); await to('all&keys&back=13');

// ---- The ready-made pages, each with its own example ----
sessions = [session('hub', 'a', [page('training', { page: 'training' }), page('computers', { page: 'computers' }), page('control', { page: 'control' })])]; await until(async () => (await names()).length === 3); while (await marked() !== 'training') await P.key('ArrowLeft'); const ran = []; await P.key('Enter');
for (const n of ['training', 'computers', 'control']) { await until(async () => await opened() === n && (await state()).frame); await pause(1500); ran.push([(await state()).frame, await ask()]); await shot(n); if (n !== 'control') await P.key('ArrowRight'); }
check('the three ready-made pages run with their examples, and none fails', ran.every(([frame, asks]) => frame && asks === ''), ran);
const { x, y, w, h } = await P.evaluate(`(() => { const b = document.querySelector('iframe').getBoundingClientRect(); return { x: b.x, y: b.y, w: b.width, h: b.height }; })()`), before = asked('reply').length, example = JSON.parse(fs.readFileSync(path.join(dir, 'ready/control.json'), 'utf8'));
await tap({ x: x + w - 90, y: y + h - 60 }); await until(async () => await ask() !== ''); const words = await ask(); await shot('question'); if (words) await press('.ask .send'); await until(() => asked('reply').length > before); const answers = asked('reply').slice(before);
check('the question\'s own Send asks the person, and only their press sends the answer', words.includes(example.question) && words.includes(String(example.suggest)) && answers.length === 1 && words.endsWith(answers[0].text), [words, answers]);
const left = await P.evaluate('[20, 570, 1500, 5000, 5400, 100000, 200000].map(Forms.left)'); check('the time left is said as the window says it', same(left, ['about 1 min left', 'about 10 min left', 'about 25 min left', 'about 85 min left', 'about 2 h left', 'about 28 h left', 'about 2 days left']), left);
const errors = P.log.filter((line) => line.startsWith('exception')); check('no script of the page failed', errors.length === 0, errors);
await P.close(); never.closeAllConnections(); never.close(); console.log(bad ? `${bad} failed` : 'all hold'); process.exit(bad ? 1 : 0);
