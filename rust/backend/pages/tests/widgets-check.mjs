// The Widgets page (../widgets) in headless Chrome over an invented hub. By hand: node tests/widgets-check.mjs [folder for pictures]
// It needs what page-check.mjs needs. Each check is one rule of the page; a failed one is named, and the exit is 1.
import fs from 'node:fs'; import path from 'node:path'; import http from 'node:http'; import { fileURLToPath } from 'node:url'; import { open } from './browser.mjs';
const dir = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'widgets'), pics = process.argv[2];
const pause = (ms) => new Promise((ok) => setTimeout(ok, ms)), now = () => Math.floor(Date.now() / 1000), same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
let bad = 0; const check = (what, holds, got) => { console.log(`${holds ? 'ok  ' : 'BAD '} ${what}${holds ? '' : `: ${JSON.stringify(got)}`}`); if (!holds) bad++; };
const until = async (test, ms = 8000) => { for (const end = Date.now() + ms; Date.now() < end; await pause(50)) if (await test()) return true; return false; };

// ---- The hub ----
const bar = (name, more = {}) => ({ name, label: name, at: now(), form: 'progress', value: 3, of: 10, ...more });
const page = (name, more = {}) => ({ name, label: name, at: now(), form: 'page', page: `${name}.html`, size: 'm', made: 1, ...more });
const session = (host, name, widgets) => ({ host, row: `ws-${name}`, handle: `${name}@${host}`, name, widgets });
let sessions = [], data = {}, outcome = 'sent', written = 1;
const channel = (q) => {
  if (q.verb === 'widgets') return [200, { ok: true, host: 'hub', sessions }];
  if (q.verb === 'goto') return [202, { ok: true }];
  if (q.verb === 'reply') return [200, { ok: true, receipt: { outcome, detail: 'its prompt is not open' } }];
  const widget = sessions.find((s) => s.host === 'hub' && s.row === q.row)?.widgets.find((w) => w.name === q.name); if (!widget) return [409, { error: 'the session shows no widget of this name' }];
  if (widget.name === 'missing') return [200, { ok: true, widget, data: {}, refused: 'no such file' }];
  if (!widget.page.endsWith('.html')) return [200, { ok: true, widget, data: JSON.parse(fs.readFileSync(path.join(dir, 'ready', `${widget.page}.json`), 'utf8')), url: `/ready/${widget.page}.html` }];
  return [200, { ok: true, widget, data: data[widget.name] || {}, url: `/room/${widget.name}.html?written=${written}` }];
};
// One picture that never comes, so its page never finishes loading.
const never = http.createServer(() => {}); await new Promise((ok) => never.listen(0, '127.0.0.1', ok));
// A widget's page that says back what it was given, and how many times since it was loaded.
const room = (at) => !at.startsWith('/room/') ? null : at === '/room/slow.html' ? `<img src="http://127.0.0.1:${never.address().port}/">` : `<!DOCTYPE html><body style="color:#fff"><script>
let n = 0; addEventListener('message', (e) => { const m = e.data; if (m.widget) { n++; if (m.widget.say) parent.postMessage({ answer: m.widget.say + ', given ' + n }, '*'); } if ('sent' in m) parent.postMessage({ answer: 'heard sent ' + m.sent }, '*'); });
</script>`;

const P = await open({ dir, file: 'index.html?bindings=%7B%7D#closed', channel, pages: room, size: [1400, 900],
  first: `addEventListener('error', (e) => { if (parent !== self && !e.message.startsWith('ResizeObserver loop')) parent.postMessage({ answer: 'a script failed: ' + e.message }, '*'); })` });
const to = (fragment) => P.evaluate(`location.hash = ${JSON.stringify(fragment)}`), state = () => P.evaluate('WidgetsPage.state()');
const frames = () => P.evaluate('document.querySelectorAll("iframe").length'), asked = (verb) => P.posted.filter((q) => q.verb === verb);
const words = (name) => P.evaluate(`[...document.querySelectorAll('.tile')].find((t) => t.querySelector('.foot b').textContent === ${JSON.stringify(name)})?.querySelector('.view').textContent`);
const ask = () => P.evaluate(`document.querySelector('.ask span')?.textContent || ''`), names = async () => (await state()).tiles.map((t) => t.key.split('\n')[1]);
const shot = async (name) => { if (pics) await P.shot(path.join(pics, `${name}.png`)); };

// ---- What lives ----
sessions = [session('hub', 'many', Array.from({ length: 40 }, (_, i) => page(`p${String(i).padStart(2, '0')}`, { size: 's' })))];
await pause(2500); check('closed, nothing is asked and nothing lives', P.posted.length === 0 && await frames() === 0, [P.posted.length, await frames()]);
const live = async () => (await state()).tiles.flatMap((t, i) => t.frame ? [i] : []);
await to('all'); await until(async () => (await live()).length === 12); await pause(500); let at = await live(); await shot('many');
check('of 40 pages at most 12 live, those in view first', await frames() === 12 && at.length === 12 && at[11] < 16, [await frames(), at]);
await P.evaluate(`document.getElementById('room').scrollTo(0, 1e6)`); await until(async () => (await live()).includes(39)); await pause(500); at = await live();
check('scrolled away, others live and the first have ended', await frames() <= 12 && at.includes(39) && !at.includes(0), at);
await to('closed'); await pause(300); const then = P.posted.length; await pause(2600);
check('closed again, every page ends and nothing more is asked', await frames() === 0 && P.posted.length === then, [await frames(), P.posted.length - then]);

// ---- What a page is given ----
data = { talk: { say: 'one' } }; const talk = page('talk'); sessions = [session('hub', 'a', [talk])]; await to(`session=${encodeURIComponent('hub/ws-a')}`);
await until(async () => await ask() !== ''); check('a page is given its data once it is there', (await ask()).endsWith('one, given 1'), await ask());
check('nothing goes to the session by itself', asked('reply').length === 0, asked('reply'));
data.talk = { say: 'two' }; talk.made++; await until(async () => (await ask()).includes('two')); check('new data goes to the page that runs', (await ask()).endsWith('two, given 2'), await ask());
data.talk = { say: 'three' }; talk.made++; written++; await until(async () => (await ask()).includes('three')); check('a page written again is loaded again', (await ask()).endsWith('three, given 1'), await ask());
const press = async (button) => { await until(() => P.evaluate(`!document.querySelector('.ask .send').disabled`)); await P.click(button); };
await press('.ask button:not(.send)'); await until(async () => (await ask()).includes('heard')); check('No sends nothing, and the page hears it', (await ask()).endsWith('heard sent false') && asked('reply').length === 0, [await ask(), asked('reply')]);
await press('.ask .send'); await until(async () => (await ask()).includes('sent true')); const reply = asked('reply')[0];
check('the press sends the words to the session once, and the page hears it', (await ask()).endsWith('heard sent true') && asked('reply').length === 1 && reply.handle === 'a@hub' && reply.text === 'heard sent false', asked('reply'));
const said = () => P.evaluate(`document.getElementById('said').textContent`), wants = { refused: 'Not sent: its prompt is not open', typed_not_sent: 'Typed into a and not entered: go there and press Enter', unknown: 'It is not known whether it was sent: look in a' }, told = {};
for (outcome of Object.keys(wants)) { data.talk = { say: outcome }; talk.made++; await until(async () => (await ask()).includes(outcome)); await press('.ask .send'); await until(async () => (await ask()).includes('sent false')); told[outcome] = await said(); }
check('an answer the session did not take whole is told as not sent, and what to do is said', (await ask()).endsWith('heard sent false') && same(told, wants), told);

// ---- What cannot be shown says so ----
sessions = [session('hub', 'a', [page('missing'), page('slow')]), session('far', 'b', [page('there'), { name: 'fit', label: 'fit', at: now(), form: 'image', file: 'fit.png' }, bar('trial'), { name: 'new', label: 'new', at: now(), form: 'hologram' }])];
await to('all'); await until(async () => (await words('missing'))?.includes('no such file')); check('a missing page is named with why', await words('missing') === 'missing.html: no such file', await words('missing'));
const began = Date.now(); await until(async () => (await words('slow'))?.includes('did not load')); check('a page that does not load says so after 5 s', await words('slow') === 'slow.html did not load in 5 s' && Date.now() - began < 7000, [await words('slow'), Date.now() - began]);
check('another computer\'s page and picture are words, its bar is drawn', (await words('there')).startsWith('a web page on far') && (await words('fit')).startsWith('a picture on far') && (await words('trial')).includes('3 of 10') && asked('widget').every((q) => q.row !== 'ws-b'), [await words('there'), await words('fit'), await words('trial')]);
check('a form the page does not know says so', await words('new') === 'a form this page does not know', await words('new')); await shot('words');

// ---- The order, and the keys ----
sessions = [session('hub', 'a', [bar('a1'), page('a2'), bar('a3', { state: 'done' })]), session('far', 'a', [bar('b1', { state: 'failed' }), bar('b2')]), session('hub', 'c', [bar('c1', { at: now() - 3600 }), bar('c2')])];
await to(`all&order=${['hub/ws-c', 'far/ws-a', 'hub/ws-a'].map(encodeURIComponent).join(',')}&keys`); await until(async () => (await names()).length === 7);
check('the wall: failed, running, done, quiet, and in each the order of the sessions', same(await names(), ['b1', 'c2', 'b2', 'a1', 'a2', 'a3', 'c1']), await names());
await P.key('ArrowDown'); const marked = (await state()).mark; await P.key('Enter'); await until(() => asked('goto').length === 1); const went = asked('goto')[0];
check('the arrows move the mark, and Enter goes to its session by its computer and row', marked !== 'far/ws-a\nb1' && marked === `${went?.host}/${went?.row}\n${went?.name}`, [marked, went]);
await P.key(' '); const big = await state(), title = () => P.evaluate('document.title'); check('Space shows the marked one large, and the way back is the page\'s', big.large === marked && await title() === 'Widgets (keys: back)', [big.large, await title()]);
await P.key('Escape'); check('Escape comes back to the tiles', (await state()).large === '' && await title() === 'Widgets', [(await state()).large, await title()]);
await to(`session=${encodeURIComponent('hub/ws-a')}`); await until(async () => (await names()).length === 3); await pause(300);
const read = await P.evaluate(`[...document.querySelectorAll('.tile')].map((t) => [t.querySelector('.foot b').textContent, t.getBoundingClientRect()]).sort(([, a], [, b]) => a.top - b.top || a.left - b.left).map(([name]) => name)`);
check('the drawer: that session alone, by its computer too, in the wall\'s order', same(await names(), ['a1', 'a2', 'a3']) && same(read, ['a1', 'a2', 'a3']), [await names(), read]); await shot('drawer');
const left = await P.evaluate('[20, 570, 1500, 5000, 5400, 100000, 200000].map(Forms.left)');
check('the time left is said as the window says it', same(left, ['about 1 min left', 'about 10 min left', 'about 25 min left', 'about 85 min left', 'about 2 h left', 'about 28 h left', 'about 2 days left']), left);
// ---- The ready-made pages, each with its own example ----
sessions = [session('hub', 'a', [page('training', { page: 'training', size: 'l' }), page('computers', { page: 'computers' }), page('control', { page: 'control', size: 's' })])]; outcome = 'sent';
await to('all&keys'); await until(async () => (await live()).length === 3); await pause(2500); check('the three ready-made pages run with their examples, and none fails', (await live()).length === 3 && await ask() === '', [await live(), await ask()]); await shot('ready');
const { x, y, w, h } = await P.evaluate(`(() => { const b = document.querySelector('iframe[src*="control"]').getBoundingClientRect(); return { x: b.x, y: b.y, w: b.width, h: b.height }; })()`), before = asked('reply').length;
for (const type of ['mousePressed', 'mouseReleased']) await P.mouse({ type, x: x + w - 50, y: y + h - 24, button: 'left', buttons: 1, clickCount: 1 });
await until(async () => await ask() !== ''); const words2 = await ask(), example = JSON.parse(fs.readFileSync(path.join(dir, 'ready/control.json'), 'utf8')); await shot('question');
if (words2) await press('.ask .send'); await until(() => asked('reply').length > before); const answers = asked('reply').slice(before);
check('the question\'s own Send asks the person, and only their press sends the answer', words2.includes(example.question) && words2.includes(String(example.suggest)) && answers.length === 1 && words2.endsWith(answers[0].text), [words2, answers]);
const errors = P.log.filter((line) => line.startsWith('exception')); check('no script of the page failed', errors.length === 0, errors);
await P.close(); never.closeAllConnections(); never.close(); console.log(bad ? `${bad} failed` : 'all hold'); process.exit(bad ? 1 : 0);
