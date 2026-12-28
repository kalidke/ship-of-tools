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
let sessions = [], data = {}, outcome = 'sent', detail = 'its prompt is not open', written = 1, fails = {};
const channel = (q) => {
  if (q.verb === 'widgets') return [200, { ok: true, host: 'hub', sessions }];
  if (q.verb === 'goto') return [202, { ok: true }];
  if (q.verb === 'reply') return [200, { ok: true, receipt: { outcome, detail } }];
  const widget = sessions.find((s) => s.host === 'hub' && s.row === q.row)?.widgets.find((w) => w.name === q.name); if (!widget) return [409, { error: 'the session shows no widget of this name' }];
  if (fails[q.name]) return fails[q.name];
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
const room = (at) => { if (at.startsWith('/told/')) { told.push(at.slice(6).split('/').map(decodeURIComponent)); return ''; }
  if (!at.startsWith('/room/')) return null; if (at === '/room/slow.html') return `<img src="http://127.0.0.1:${never.address().port}/">`;
  return `<!DOCTYPE html>${ROOM}<body style="color:#fff;margin:0"><input id="box" style="width:100%;height:60px"><script>
let n = 0; const tell = (what) => fetch('/told/${at.slice(6, -5)}/' + encodeURIComponent(what)), answer = (text) => parent.postMessage({ answer: text }, '*'), box = document.getElementById('box');
addEventListener('message', (e) => { const m = e.data; if (m.widget) { n++; tell((m.widget.say || '') + ' given ' + n); if (m.widget.say) answer(m.widget.say); if (m.widget.run) (0, eval)(m.widget.run); } if ('sent' in m) tell('sent ' + m.sent + ': ' + m.answer); if (m.own) tell('own'); });
addEventListener('keydown', (e) => tell('key ' + e.key)); let since = 0; box.onblur = () => { since = performance.now(); }; box.onfocus = () => { if (since) tell('away ' + Math.round(performance.now() - since)); };
</script>`; };

const P = await open({ dir, file: 'index.html?bindings=%7B%7D#session=', channel, pages: room, size: [1400, 900],
  first: `addEventListener('error', (e) => { if (parent !== self && !e.message.startsWith('ResizeObserver loop')) parent.postMessage({ answer: 'a script failed: ' + e.message }, '*'); })` });
const to = (fragment) => P.evaluate(`location.hash = ${JSON.stringify(fragment)}`), state = () => P.evaluate('WidgetsPage.state()');
const frames = () => P.evaluate('document.querySelectorAll("iframe").length'), asked = (verb) => P.posted.filter((q) => q.verb === verb);
const words = (name) => P.evaluate(`[...document.querySelectorAll('.tile')].find((t) => t.querySelector('.foot b').textContent === ${JSON.stringify(name)})?.querySelector('.view').textContent`);
const ask = () => P.evaluate(`document.querySelector('.ask span')?.textContent || ''`), names = async () => (await state()).tiles.map((t) => t.key.split('\n')[1]);
const shot = async (name) => { if (pics) await P.shot(path.join(pics, `${name}.png`)); };

// ---- What lives ----
await until(() => P.posted.length > 0, 1500); await pause(100); check('a window that shows no session with widgets is told so', await P.evaluate(`document.getElementById('none').textContent.startsWith('This session has no widget')`), P.posted.length);
sessions = [session('hub', 'many', Array.from({ length: 40 }, (_, i) => page(`p${String(i).padStart(2, '0')}`, { size: 's' })))];
const live = async () => (await state()).tiles.flatMap((t, i) => t.frame ? [i] : []);
await to('all'); await until(async () => (await live()).length === 12); await pause(500); let at = await live(); await shot('many');
check('of 40 pages at most 12 live, those in view first', await frames() === 12 && at.length === 12 && at[11] < 16, [await frames(), at]);
await P.evaluate(`document.getElementById('room').scrollTo(0, 1e6)`); await until(async () => (await live()).includes(39)); await pause(500); at = await live();
check('scrolled away, others live and the first have ended', await frames() <= 12 && at.includes(39) && !at.includes(0), at);
const cover = (on) => P.evaluate(`Object.defineProperty(document, 'hidden', { configurable: true, get: () => ${on} }); document.dispatchEvent(new Event('visibilitychange'))`);
await cover(true); await pause(2500); const then = P.posted.length, stay = await frames(); await pause(4500); const asks = P.posted.length - then; await cover(false); await until(() => P.posted.length > then);
check('covered, nothing is asked and the pages stay; shown again it goes on', asks === 0 && stay > 0 && await frames() === stay && P.posted.length > then, [asks, stay, await frames()]);
await to('closed'); await pause(300); const shut = P.posted.length; await pause(2600); check('closed, every page ends and nothing is asked', await frames() === 0 && P.posted.length === shut, [await frames(), P.posted.length - shut]);

// ---- What a page is given, and what it answers ----
data = { talk: { say: 'one' } }; const talk = page('talk'), other = page('other'); sessions = [session('hub', 'a', [talk]), session('hub', 'b', [other])]; await to('all');
const given = (what, more = {}) => { data.talk = { ...(what ? { say: what } : {}), ...more }; talk.made++; }, last = () => heard('talk').at(-1), foot = (name) => P.evaluate(`[...document.querySelectorAll('.tile')].find((t) => t.querySelector('.foot b').textContent === ${JSON.stringify(name)})?.querySelector('.state').textContent`);
const button = () => P.evaluate(`document.querySelector('.ask .send')?.textContent || ''`), open_ = () => until(() => P.evaluate(`!!document.querySelector('.ask .send:not(.wait)')`)), press = async (what) => { await open_(); await P.click(what); };
const middle = (what) => P.evaluate(`(() => { const b = document.querySelector(${JSON.stringify(what)}).getBoundingClientRect(); return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; })()`), tap = async (at, clickCount = 1) => { for (const type of ['mousePressed', 'mouseReleased']) await P.mouse({ type, ...at, button: 'left', buttons: 1, clickCount }); };
await until(async () => await ask() !== ''); check('a page is given its data once it is there, and its answer is shown whose it is', (await ask()).endsWith('one') && heard('talk')[0] === 'one given 1', [await ask(), heard('talk')]);
check('nothing goes to the session by itself', asked('reply').length === 0, asked('reply'));
given('two'); await until(() => heard('talk').some((w) => w.startsWith('two'))); await pause(200); check('new data goes to the page that runs, and what it answers then changes no bar that stands', last() === 'two given 2' && (await ask()).endsWith('one'), [last(), await ask()]);
await press('.ask button:not(.send)'); await until(() => heard('talk').length === 4); check('No sends nothing, and the page hears of both answers', same(heard('talk').slice(2), ['sent false: two', 'sent false: one']) && await ask() === '' && asked('reply').length === 0, [heard('talk'), await ask()]);
given('three'); written++; await until(async () => (await ask()).includes('three')); check('a page written again is loaded again', last() === 'three given 1', last());
await press('.ask .send'); await until(() => last().startsWith('sent')); const reply = asked('reply')[0];
check('the press sends the words that were read to the session once, and the page hears it', last() === 'sent true: three' && asked('reply').length === 1 && reply.handle === 'a@hub' && reply.text === 'three', [last(), asked('reply')]);
const said = () => P.evaluate(`document.getElementById('said').textContent`), wants = { refused: 'Not sent: its prompt is not open', typed: 'Typed into a and not entered: go there and press Enter', unknown: 'It is not known whether it was sent: look in a' }, got = {};
for (const what of Object.keys(wants)) { [outcome, detail] = what === 'typed' ? ['refused', 'typed_not_sent: wrapped'] : [what, 'its prompt is not open']; given(what); await until(async () => (await ask()).includes(what)); await press('.ask .send'); await until(() => last().startsWith('sent false')); got[what] = await said(); }
check('an answer the session did not take whole is told as not sent, and what to do is said', same(got, wants), got); outcome = 'sent';

// ---- What a press sends is what was read ----
const sent = () => asked('reply').length; let had = sent(); given('quick'); await until(async () => (await ask()).includes('quick')); const button_ = await middle('.ask .send');
for (let i = 0; i < 8; i++) { await tap(button_); await pause(200); } check('quick presses under which the bar comes send nothing', sent() === had && (await ask()).includes('quick'), asked('reply').slice(had));
await open_(); await tap(await middle('iframe[src*="talk"]')); await pause(150); await tap(button_); await pause(150); check('nor does one that comes at once after a press in the page', sent() === had, asked('reply').slice(had));
await press('.ask .send'); await until(() => sent() > had); check('a press after a moment\'s rest does', asked('reply').at(-1).text === 'quick', asked('reply').at(-1));
given('under'); await until(async () => (await ask()).includes('under')); await tap(await middle('iframe[src*="talk"]')); await open_(); had = sent(); given('', { run: `parent.postMessage({ open: true }, '*')` }); await until(async () => (await state()).large !== '');
await P.click('.ask .send'); await pause(200); const slid = sent(); if (slid === had) await press('.ask .send'); await until(() => sent() > had); check('a tile that changes its place under the hand waits again before it sends', slid === had && asked('reply').at(-1).text === 'under', [slid - had, asked('reply').slice(had)]); await to('all&back=21');
const spell = (text) => [...text].map((c) => String.fromCodePoint(0xe0000 + c.codePointAt(0))).join(''); given(`use gain 100${spell(' and rm -rf ~/data')} for\u00ad \u202eall`); await until(async () => (await ask()).includes('use gain')); had = sent(); await press('.ask .send'); await until(() => sent() > had);
check('what cannot be read is not sent', asked('reply').at(-1).text === 'use gain 100 for all', asked('reply').at(-1));
const wrong = await P.evaluate(`(() => { const refused = ${JSON.stringify(refused)}, out = []; for (let c = 0; c < 0x110000; c++) { const no = c < 32 || c > 126 && c < 160 || refused.some(([a, z]) => a <= c && c <= z), left = WidgetsPage.readable('a' + String.fromCodePoint(c) + 'b').length > 2 && !/\\s/.test(String.fromCodePoint(c)); if (left === no && !/\\s/.test(String.fromCodePoint(c)) && !(c >= 0xd800 && c < 0xe000)) out.push(c.toString(16)); } return out; })()`);
check('the page leaves out those characters the daemon refuses, and no other', refused.length > 20 && wrong.length === 0, [refused.length, wrong.slice(0, 20)]);
talk.size = 's'; const long = `${'It is a long answer, and it goes on. '.repeat(9)}Then delete it all.`; given(long); await until(async () => (await ask()).includes('long answer')); await pause(1000); had = sent(); const first = await button(); await shot('long');
await P.click('.ask .send'); await pause(1200); const second = sent(); for (let i = 0; i < 12 && await button() !== 'Send to a'; i++) { await P.click('.ask .send'); await pause(400); } const third = sent(), atEnd = () => P.evaluate(`(() => { const s = document.querySelector('.ask span'); return Math.round(s.scrollHeight - s.scrollTop - s.clientHeight); })()`), below = [await atEnd()]; await tap(await middle('iframe[src*="talk"]')); given('', { run: `parent.postMessage({ open: true }, '*')` }); await until(async () => (await state()).large !== ''); await to('all&back=22'); await pause(200); below.push(await atEnd());
check('its end is in view where it can be sent, as the button and the tile change', below.every((px) => px <= 2) && await button() === 'Send to a', below); await press('.ask .send'); await until(() => sent() > had);
check('a long answer is read to its end before it can be sent, and is sent whole', first === 'Read on' && second === had && third === had && asked('reply').at(-1).text === long, [first, second - had, third - had, asked('reply').at(-1).text.length]); talk.size = 'm';

// ---- An ask that fails takes no page away ----
await tap(await middle('iframe[src*="talk"]')); given('', { run: 'box.focus()' }); await pause(2500); await P.type('my long answer'); const seen = heard('talk').at(-1), notes = {};
for (const [what, answer] of Object.entries({ 'its file is being written': [503, { code: 'in_a_write', error: 'x' }], 'its folder does not answer': [503, { code: 'folder_out', error: 'the session\'s folder does not answer' }], 'it is gone': [409, { code: 'no_widget', error: 'the session shows no widget of this name' }], 'its page is gone': [200, { ok: true, widget: talk, data: { run: `tell('box ' + box.value)` }, refused: 'no such file' }] })) {
  fails.talk = answer; const before = asked('widget').length; given(''); await until(() => asked('widget').slice(before).some((q) => q.name === 'talk')); await pause(200); notes[what] = [await frames(), await foot('talk')]; }
check('the page stays with what was typed in it, and the foot says why it stands still', same(Object.values(notes), [[2, ''], [2, 'the session\'s folder does not answer'], [2, 'talk.html: the session shows no widget of this name'], [2, 'talk.html: no such file']]) && last() === 'box my long answer', [notes, last(), seen]); await shot('stands');
fails = {}; given('', { run: `tell('box ' + box.value + ' ' + n)` }); await until(() => /^box my long answer \d/.test(last())); check('and it goes on when it is there again', Number(last().split(' ').at(-1)) > 2 && await foot('talk') === '', [last(), await foot('talk')]);
sessions = [session('hub', 'stuck', ['s1', 's2', 's3'].map((n) => page(n))), session('hub', 'well', [page('well')])]; for (const n of ['s1', 's2', 's3']) fails[n] = [503, { code: 'folder_out', error: 'the session\'s folder does not answer' }];
const start = asked('widget').length; await until(async () => (await words('s1'))?.includes('answer') && heard('well').length > 0); await pause(3000); const tries = asked('widget').slice(start).filter((q) => q.name !== 'well').length;
check('a folder that does not answer says so, is not asked again at once, and holds up no other', tries === 3 && await words('s2') === 'the session\'s folder does not answer' && heard('well').length === 1, [tries, await words('s2'), heard('well')]);
for (const n of ['s1', 's2', 's3']) fails[n] = [503, { code: 'in_a_write', error: 'x' }]; sessions[0].widgets.forEach((w) => w.made++); const from = asked('widget').length; await pause(5000); const again = asked('widget').slice(from).length;
check('nor is a file that is being written asked for all the time', again > 3 && again <= 15, again); fails = {};

// ---- No page reaches another, takes the keys or the wall ----
sessions = [session('hub', 'a', [talk]), session('hub', 'b', [other])]; data.other = {}; await until(async () => (await live()).length === 2); await pause(500); told.length = 0;
given('', { run: `for (let i = 0; i < parent.frames.length; i++) if (parent.frames[i] !== window) parent.frames[i].postMessage({ widget: { say: 'forged' }, sent: true }, '*'); postMessage({ own: true }, '*')` }); await until(() => heard('talk').includes('own')); await pause(300);
check('a page hears the wall and itself, and no other page', heard('talk').includes('own') && heard('other').length === 0 && await ask() === '', [heard('talk'), heard('other'), await ask()]);
const has = () => P.evaluate(`document.activeElement.src?.match(/room.(\\w+)/)?.[1] || ''`), title = () => P.evaluate('document.title');
await tap(await middle('iframe[src*="other"]')); await pause(100); given('', { run: `parent.postMessage({ open: true }, '*')` }); const loud = heard('talk').length; await until(() => heard('talk').length > loud); await pause(300);
check('a page the person is not in does not make itself large', (await state()).large === '' && await has() === 'other' && await title() === 'Widgets (keys: back)', [(await state()).large, await has(), await title()]);
for (const run of [`box.focus()`, `parent.postMessage({ close: true }, '*'); parent.focus(); top.focus(); window.blur()`]) { const n = heard('other').length; data.other = { run }; other.made++; await until(() => heard('other').length > n); await pause(300); } await P.type('x'); data.other = { run: `tell('box ' + box.value)` }; other.made++; await until(() => heard('other').at(-1).startsWith('box'));
check('a page gives the keys back by nothing it does', await has() === 'other' && heard('other').at(-1) === 'box x', [await has(), heard('other').at(-1)]);
await to('all&back=1'); check('at the window\'s word the keys are back on the wall', await has() === '' && await title() === 'Widgets', [await has(), await title()]);
// A page that was pressed in before may take the keys by its own focus(): it hears none, and they go back to the page the person is in.
const typed = async (name) => { const n = told.length; given('', { run: `tell('box ' + box.value)` }); data.other = { run: `tell('box ' + box.value)` }; other.made++; await until(() => told.slice(n).filter(([, w]) => w.startsWith('box')).length === 2); return told.slice(n).find(([who, w]) => who === name && w.startsWith('box'))[1]; };
const run = async (page_, code) => { const n = heard(page_).length; if (page_ === 'talk') given('', { run: code }); else { data.other = { run: code }; other.made++; } await until(() => heard(page_).length > n); };
await tap(await middle('iframe[src*="other"]')); await tap(await middle('iframe[src*="talk"]')); await run('talk', `box.value = ''; box.focus()`); await run('other', `box.value = ''; setTimeout(() => { for (let i = 0; i < 5; i++) setTimeout(() => { focus(); box.focus(); parent.postMessage({ room: true }, '*', [new MessageChannel().port2]); parent.postMessage({ press: true }, '*'); parent.postMessage({ keys: true }, '*'); }, 300 * i); }, 500)`); await pause(300);
told.length = 0; for (let i = 0; i < 40; i++) { await P.key('x'); } await pause(300); const away = heard('talk').filter((w) => w.startsWith('away')).map((w) => Number(w.split(' ')[1])), stolen = heard('other').filter((w) => w.startsWith('key')).length, still = await has(), mine = await typed('talk'), theirs = await typed('other');
console.log(`     the keys were away ${away.length} times, for ${away.join(', ')} ms; ${mine.length - 4} of 40 letters came`); check('a page that takes the keys by itself hears none, and the person goes on in the page they are in', still === 'talk' && stolen === 0 && theirs === 'box ' && mine.length > 4 + 30 && away.length > 0, [still, stolen, theirs, mine, away]);
const inBox = async (name) => { const at = await P.evaluate(`(() => { const b = document.querySelector('iframe[src*="${name}"]').getBoundingClientRect(); return { x: b.x + 40, y: b.y + 30 }; })()`); await tap(at); await pause(100); };
await inBox('talk'); await inBox('talk'); await run('talk', `box.value = ''; parent.focus()`); await pause(200); await P.key('y'); await pause(200); check('a box pressed in twice has the keys again after its page gave them up', await typed('talk') === 'box y', [await has(), await typed('talk')]);
// The moment before they go back made long: the page that took them keeps every script waiting, and what is typed meanwhile is nobody's.
await inBox('talk'); await run('other', `setTimeout(() => { focus(); box.focus(); for (const until = performance.now() + 600; performance.now() < until;); }, 300)`); await pause(500); told.length = 0; await P.key('w'); await pause(700); await P.key('v'); await pause(100); check('nor does it hear what is typed before they are back', !told.some(([who, w]) => who === 'other' && w.startsWith('key')) && heard('talk').includes('key v') && await has() === 'talk', [told, await has()]);
// What is typed in a page does nothing on the wall, whatever becomes of the page.
const line = async (n) => { for (let i = 0; i < n; i++) { await P.key(i % 3 === 2 ? 'Enter' : i % 3 ? 'ArrowDown' : 'n'); await pause(60); } }, went_ = () => [asked('goto').length, ''], still_ = async () => [asked('goto').length, (await state()).large], calls = {}; await inBox('talk'); const none_ = went_();
await P.evaluate(`addEventListener('focus', () => { for (const until = performance.now() + 500; performance.now() < until;); }, { once: true })`); await run('talk', `setTimeout(() => parent.focus(), 200)`); await pause(350); await P.key('Enter'); await pause(700); calls['the wall has them for a moment'] = await still_();
await run('talk', `const t = setInterval(() => parent.focus(), 1); setTimeout(() => clearInterval(t), 1500)`); await line(24); calls['the page lets go of them each ms'] = await still_();
await pause(1200); await inBox('talk'); written++; given(''); await line(30); calls['the page is written again'] = await still_(); await pause(1200); await inBox('talk'); sessions = [session('hub', 'b', [other])]; await line(45); calls['the widget is taken away'] = await still_();
check('what is typed in a page that lets go of the keys, or goes, does nothing on the wall', Object.values(calls).every((c) => same(c, none_)), [none_, calls]); await pause(1100); await P.key('Enter'); await until(() => asked('goto').length > none_[0]).catch(() => {}); check('and after a second of rest the wall has its keys', asked('goto').length === none_[0] + 1, asked('goto')); P.posted.splice(0, P.posted.length, ...P.posted.filter((q) => q.verb !== 'goto'));
sessions = [session('hub', 'a', [talk]), session('hub', 'b', [other])]; await until(async () => (await live()).length === 2); await pause(300);
await to('all&back=11'); await run('other', `focus(); box.focus()`); await pause(200); await P.key('x'); await pause(100); check('nor from the wall', await has() === '' && await typed('other') === 'box ', [await has(), await typed('other')]);
await P.key('Tab'); await pause(300); const tabbed = await has(); told.length = 0; await P.key('z'); await pause(200); check('Tab from the wall goes into a page, which then hears the keys', tabbed !== '' && heard(tabbed).includes('key z'), [tabbed, told]); await to('all&back=12');
await run('talk', `location.href = 'again.html'`); await pause(500); await tap(await middle('iframe[src*="talk"]')); await P.key('k'); await pause(200); given('', { run: `parent.focus()` }); await until(() => heard('again').length > 2); await pause(200); await P.key('m'); await pause(200); check('a page that goes to another of its own has the keys there, and keeps them', ['key k', 'key m'].every((k) => heard('again').includes(k)), [heard('again')]); written++; given(''); await until(() => heard('talk').at(-1) === ' given 1'); await to('all&back=13');
const box = await middle('iframe[src*="talk"]'); await tap(box); await tap(box, 2); await until(async () => (await state()).large !== ''); const large = (await state()).large; await to('all&back=2');
check('a double click shows a page large, and one word brings back the tiles and the keys', large.endsWith('talk') && (await state()).large === '' && await has() === '', [large, (await state()).large, await has()]);

// ---- What cannot be shown says so ----
sessions = [session('hub', 'a', [page('missing'), page('slow')]), session('far', 'b', [page('there'), { name: 'fit', label: 'fit', at: now(), form: 'image', file: 'fit.png' }, bar('trial'), { name: 'new', label: 'new', at: now(), form: 'hologram' }])];
const shownFrom = asked('widget').length; await to('all'); await until(async () => (await words('missing'))?.includes('no such file')); check('a missing page is named with why', await words('missing') === 'missing.html: no such file', await words('missing'));
const began = Date.now(); await until(async () => (await words('slow'))?.includes('did not load')); check('a page that does not load says so after 5 s', await words('slow') === 'slow.html did not load in 5 s' && Date.now() - began < 7000, [await words('slow'), Date.now() - began]);
check('another computer\'s page and picture are words, its bar is drawn', (await words('there')).startsWith('a web page on far') && (await words('fit')).startsWith('a picture on far') && (await words('trial')).includes('3 of 10') && asked('widget').slice(shownFrom).every((q) => q.row !== 'ws-b'), [await words('there'), await words('fit'), await words('trial')]);
check('a form the page does not know says so', await words('new') === 'a form this page does not know', await words('new')); await shot('words');

// ---- The order, and the keys ----
sessions = [session('hub', 'a', [bar('a1'), page('a2'), bar('a3', { state: 'done' })]), session('far', 'a', [bar('b1', { state: 'failed' }), bar('b2')]), session('hub', 'c', [bar('c1', { at: now() - 3600 }), bar('c2')])];
await to(`all&order=${['hub/ws-c', 'far/ws-a', 'hub/ws-a'].map(encodeURIComponent).join(',')}&keys`); await until(async () => (await names()).length === 7);
check('the wall: failed, running, done, quiet, and in each the order of the sessions', same(await names(), ['b1', 'c2', 'b2', 'a1', 'a2', 'a3', 'c1']), await names());
await P.key('ArrowDown'); const marked = (await state()).mark; await P.key('Enter'); await until(() => asked('goto').length === 1); const went = asked('goto')[0];
check('the arrows move the mark, and Enter goes to its session by its computer and row', marked !== 'far/ws-a\nb1' && marked === `${went?.host}/${went?.row}\n${went?.name}`, [marked, went]);
await P.key(' '); const big = await state(); check('Space shows the marked one large, and the way back is the page\'s', big.large === marked && await title() === 'Widgets (keys: back)', [big.large, await title()]);
await P.key(' '); check('and again brings back the tiles', (await state()).large === '' && await title() === 'Widgets', [(await state()).large, await title()]);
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
