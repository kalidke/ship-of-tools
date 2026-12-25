// The projects page (../projects/), in headless Chrome, served from its folder as it lies,
// with an invented hub (page-hub.cjs) standing in for Ship of Tools' page channel: the page's POSTs to
// its own address are answered in the shapes link.js documents (shared.read, shared.change, shared.dismiss)
// and the Queue's (states, goto). The invented Tarn lab has one project with two goals and tasks under them (one taken by
// another member, one not taken, one done, one the person's own) and one project with nothing.
//   1. a card for each project: goals in order, tasks with their names, the empty project saying nothing of emptiness
//   2. Take it sends one shared.change with the right set, and the card shows the person on the task, marked as not yet kept
//      until a read holds it
//   3. a task added on the project's own page sends one shared.change, and the task shows
//      a folder added as a place goes out as data when its role is left as the form shows it
//   4. a read that holds a task another member added shows it within one poll, with no reload and the keys where they were
//   5. with the hub answering not joined, or no right to shared records, or no channel at all, the page says so in the
//      view's words and draws no project; an address that ends after records were read says that, in the view's words
//   6. a session row of the channel whose repository name is a project's name shows on that project's card with its state, its
//      line and its widget; a row whose repository names no project shows on no card; a row that names its project (project:
//      { workspace, node }) shows on that project's card, and one that names a project the person does not see here shows by
//      its repository's name; a progress widget's words are the numbers as they were set, past its whole or of a whole of 0
//   7. no script error, and no request but GETs of the page's own files and POSTs to its own address
// And, from the record of a hub older than links (no link kind in its settable, and no link): what the line of cards holds, what the
// view says of it, that nothing offers an act the record cannot take, and that the person's top level is kept in this
// browser (and, in a sandbox with no storage, that the page says it lasts until reload).
// And, from a hub whose settable lists top_level for a node (a server that keeps each person's top level): that a choice
// is one shared.change of the person's own node with the whole list, that the browser keeps none, that a reload shows
// what the record holds, and that the way back sets none.
// And, in the window of Ship of Tools, which tells the page what to show through the fragment of its address (part F, each one
// line, with no reload between the steps): #project=cobble shows the line with that card outlined in the keys' blue, the
// keys not taken; #project=cobble&open shows that project's screen with no column of projects; #projects shows
// the line with the project last selected outlined, else the leftmost (F13); #sandbox a page of the sessions placed on no project; #others the line scrolled to the other
// projects; the page's location.hash is what the check set, at every step; with the keys in the cards, moving to the other
// project's card posts one `select` (node, open false), opening it one with open true, and a show a fragment caused none; with
// no fragment the project screen has its column and no `select` is posted; on `blur` an open list of keys closes (and a form with
// nothing typed in it) while the task list and a form with typed text stay. The window says where the keys are with the flag
// &keys (F10), and the person's moves of F7 are made with it there: added, the cursor shows on the marked card (on the first of
// the other projects for #others, on the title in an open project, on the card outlined for #projects) with no key pressed and no
// focus event; taken away, the cursor goes, the focused element lets go and the list of keys closes while typed text stays; a
// flag the page does not know is ignored; and none of it posts a `select` or loads the page again. The Sandbox page has a
// cursor of its own (F11): with &keys it is on the first row, Down moves it, a draw keeps it on its row, Enter asks Ship of Tools
// to go to that session, and with &keys gone no row holds the keys. A project below the line is marked there and takes the cursor,
// and a part shown by its path, or opened by the person, has its way back through the project it is in (F12).
// And, over a hub that answers the verb shared.projects (part G): the line of cards is in the order the hub gives, which the check
// sets to differ from the order the view works out; at each new revision of the record the verb is asked again with `after`, an
// `unchanged` answer keeps the order, a busy hub's 503 keeps it and is asked again at the next read, an answer of not joined puts the view's own order back and the next revision asks again; over
// a hub without the verb (HTTP 400) the line is in the view's own order, the verb is asked exactly once, and no error is shown.
// An address flag the page does not know (F14), and members of the shared.projects answer it does not know (G), change nothing.
// And, in the Queue (part Q), with real keys: Ctrl+Right, or the card's button, shows the current card's decision page in a frame
// that fills the window beside the Queue (below it at 760 px), Ctrl+Left shuts it with the keys on the same card, Ctrl+Down and
// Ctrl+Up take the page along the cards and shut it at a card with none; the frame has a close button, and a click into
// it gives the keys back to the card; the page's title says at each step which arrows the page takes; it shuts with the Queue, with its card and when the keys go to the cards; a refusal is said on the card.
// And, the Queue alone (part K, at 1366x768 and at 760x800), with real keys and a framed page that keeps the messages it gets:
//   K1 the heads #queue and #queue=<session>, by an entry's row or its handle   K2 what stands where, with a page shown and without
//   K3 another head brings back what was there   K4 Q and Escape do not close it   K5 a page shown stays from one session to all
//   K6 words typed, a tick and an answer on its way stay through every change of what is shown, the drawer's in a project included
//   K7 its words when nothing waits, and how many wait in other sessions   K8 it waits for no record, claims nothing before the
//   first answer, and asks at once   K9 who has the keys, and Ctrl+q left to the window   K10 the keys that scroll the page shown
//   K11 keys that were not meant for the Queue answer nothing: after it opened, by itself went to another card, or was held down
// And, in a narrow window (part N, 710 px, on a project's own screen and on the line): every button of the bar stands whole inside
// the page with its words on one line, and the Queue's drawer starts where the bar ends; in Ready to check a space stands between a
// task's title and its person; a long address wraps in the task list, which has nothing to scroll sideways; and the count on the
// Tasks button, the open tasks with the person's name on them in every project, stays as it is while the list is opened, closed and
// asked other questions, and follows a change of a task. A click on a task in Ready to check leaves the page where it stands, the bar whole
// in sight; and the Sandbox page stands alone, at this width and at 1366 px, the line of cards away until the address is another.
// O: every button that opens a form or a list in place can be read while it is open: the drawn color of its words against the drawn
// ground under them is at least 4.5 to 1, on the dark bar, on the dark page and on a card, with the mouse on it and with it elsewhere.
// One that opens a form looks different open and closed.
// (Part F runs at 1280x560, where the other projects lie below the first screen.)
// A check waits on the page's own marks (data-drawn, data-screen, the mark on the project the keys are on), never on a fixed
// time. The computer may be under heavy load: each wait is long, and ends the moment its mark is there.
//   node page-check.mjs     prints one line per check; exit 0 when all pass
// Run by hand: it needs node 22 and chrome-headless-shell (browser.mjs says where it looks).
import fs from 'node:fs'; import path from 'node:path'; import { createRequire } from 'node:module'; import { fileURLToPath } from 'node:url'; import { open } from './browser.mjs';
const HERE = path.dirname(fileURLToPath(import.meta.url)), build = path.join(HERE, '..', 'projects');
const { hub, WS } = createRequire(import.meta.url)('./page-hub.cjs');
const PAGE = 'index.html', KEY = 'projects-top';
const FILES = fs.readdirSync(build).map((f) => '/' + f);
const VERBS = ['shared.read', 'shared.change', 'shared.dismiss', 'shared.projects', 'states', 'goto', 'select'];
const NONE = 'This page shows no shared records, so it cannot say which projects there are in the shared workspace.';
let pass = 0, fail = 0;
const ok = (cond, what, detail = '') => { if (cond) { pass++; console.log('ok   ' + what); } else { fail++; console.log('FAIL ' + what + (detail ? '\n     ' + detail : '')); } };
const info = (what) => console.log('     ' + what);
const flat = (s) => String(s).replace(/\s+/g, ' ').trim();

const PROJECT_CARDS = `(() => {
  const s = document.querySelector('.cd-surface'), own = s.querySelector('.cd-ph'), cards = [...s.querySelectorAll('.cd-panel, .cd-goal')].filter((e) => !e.parentElement.closest('.cd-panel'));
  const box = (e) => { const r = e.getBoundingClientRect(); return { name: e.matches('.cd-ph') ? 'own' : e.matches('.cd-goal') ? 'goal' : (e.querySelector('h3') || e).textContent, w: Math.round(r.width), left: Math.round(r.left), top: Math.round(r.top) }; };
  const wide = [...s.querySelectorAll('*')].filter((e) => !e.matches('.cd-ptop, .cd-pnotes, .cd-pcards, .cd-pbody') && e.getClientRects().length && e.getBoundingClientRect().width > 385).map((e) => e.className || e.tagName);
  return { cards: cards.map(box), goals: [...s.querySelectorAll('.cd-goal h3')].map((e) => e.lastChild.textContent), wide, sideways: s.scrollWidth > s.clientWidth,
    rest: !!(own && own.querySelector('.cd-rest [data-line]')), restAt: own && own.querySelector('.cd-rest') ? Math.round(own.querySelector('.cd-rest').getBoundingClientRect().top - own.getBoundingClientRect().top) : -1,
    sessions: own ? [...own.querySelectorAll('[data-session]')].map((e) => e.dataset.session) : [], elsewhere: [...s.querySelectorAll('[data-session]')].filter((e) => !own || !own.contains(e)).length, rail: document.querySelectorAll('.cd-rail').length };
})()`;
// whether they are as the layout says: one width, the project's own card first and leftmost, then the goals, then what is
// ready to check, the links and the places
function projectCardsOk(m) {
  const names = m.cards.map((c) => c.name), tail = names.filter((n) => n !== 'own' && n !== 'goal'), at = ['Ready to check', 'Links', 'Places'];
  return m.cards.length > 2 && m.cards.every((c) => c.w === 384) && !m.wide.length && !m.sideways && names[0] === 'own' && m.cards.every((c, i) => !i || c.left > m.cards[0].left || c.top > m.cards[0].top)
    && names.lastIndexOf('goal') < names.length - tail.length && JSON.stringify(tail) === JSON.stringify(at.filter((n) => tail.includes(n))) && tail.includes('Places') && m.rest && m.restAt > 0 && m.restAt < 170;
}
const until = async (P, expr, ms = 15000) => { for (let t = 0; t < ms; t += 50) { if (await P.evaluate(expr).catch(() => false)) return true; await P.pause(50); } return false; };
const drawn = (P) => P.evaluate(`+(document.querySelector('.cd') || { dataset: {} }).dataset.drawn || 0`);
const started = (P) => until(P, '!!window.ProjectsPage && !!document.querySelector(".cd[data-drawn]")');
const text = (P, sel) => P.evaluate(`[...document.querySelectorAll(${JSON.stringify(sel)})].map((e) => e.innerText).join('\\n')`);
const cards = (P) => P.evaluate(`[...document.querySelectorAll('.cd-line .cd-card')].map((c) => c.dataset.pid)`);
const names = (P) => P.evaluate(`[...document.querySelectorAll('.cd-line .cd-name')].map((e) => e.textContent)`);
const sent = (H) => H.posts.filter((x) => x && x.verb === 'shared.change');
// what a page asked for: every request is a GET of one of its own files or a POST to its own address with one of the verbs
function asked(P, H) {
  const own = P.requests.filter((r) => !r.url.startsWith('data:')), page = P.origin + '/' + PAGE;
  const bad = own.filter((r) => !(r.url.startsWith(P.origin + '/') && (r.method === 'GET' ? FILES.includes(new URL(r.url).pathname) : r.method === 'POST' && r.url === page)));
  const verbs = H.posts.filter((x) => !x || !VERBS.includes(x.verb));
  // each file of the folder is asked for, and nothing asked for is missing
  const loaded = FILES.every((f) => P.served.includes('GET ' + f));
  return { ok: !bad.length && !verbs.length && loaded && !P.missing.length && !P.opened.length && P.served.filter((x) => !x.startsWith('GET')).every((x) => x === 'POST /' + PAGE), bad: bad.map((r) => r.method + ' ' + r.url), missing: P.missing, loaded, verbs };
}
const quiet = (P) => !P.log.some((l) => l.startsWith('exception'));

try {
  // ------------------------------------------------------------------------------------------------ the record, joined
  {
    const H = hub({ hold: true }), P = await open({ dir: build, file: PAGE, size: [1280, 720], channel: H.channel }), how = ' at 1280x720';
    try {
      ok(await started(P), 'the page starts and draws from the hub\u2019s answer' + how, P.log.join(' | '));
      await P.evaluate('window.__same = 1');
      // 1: a card for each project, goals in order, tasks with their names, the empty project saying nothing of emptiness
      ok(JSON.stringify(await cards(P)) === '["cobble","plot"]' && JSON.stringify(await names(P)) === '["Cobble survey","Empty plot"]', '1: a card for each of the two projects the record holds for the person' + how, JSON.stringify(await names(P)));
      const cobble = flat(await text(P, '.cd-card[data-pid="cobble"]')), at = (w) => cobble.indexOf(w);
      const order = ['Map the cobble beds', 'Walk the north bed', 'Sort the samples', 'Label the trays', 'Write up the survey', 'Draft the report'].map(at);
      ok(order.every((x, i) => x >= 0 && (i === 0 || x > order[i - 1])), '1: the card holds its goals in order and the tasks under each', cobble);
      ok(/Walk the north bed Helper/.test(cobble) && /Sort the samples Take it/.test(cobble) && /Label the trays you , done/.test(cobble) && /Draft the report you/.test(cobble), '1: each task carries its name: Helper on the one Helper took, Take it on the one nobody has taken, you on the person\u2019s own, and the done one marked done', cobble);
      const plot = await P.evaluate(`(() => { const c = document.querySelector('.cd-card[data-pid="plot"]'); return { text: c.innerText, cls: c.className, parts: c.querySelectorAll('.cd-cg, .cd-prog, .cd-ct, .cd-sess').length }; })()`);
      ok(plot.parts === 0 && !/\b(none|no goals?|no tasks?|empty|nothing|yet)\b/i.test(plot.text.replace(/Empty plot/, '')), '1: the project with nothing is a card with its name and the layout\u2019s own acts, and says nothing of emptiness', JSON.stringify(plot));
      ok(!/No goal or task is recorded yet/.test(await P.evaluate('document.body.innerText')), '1: the layout\u2019s sentence on projects with nothing recorded is not said when some project holds goals');

      // 2: Take it
      const before = sent(H).length;
      await P.click('.cd-card[data-pid="cobble"] [data-act="task.take:t2"]');
      ok(await until(P, `!!document.querySelector('[data-key="t2"] .cd-pill.wait')`), '2: after Take it the card shows the task marked as not yet kept', await P.evaluate(`document.querySelector('[data-key="t2"]').outerHTML`));
      const sets = sent(H).slice(before);
      ok(sets.length === 1 && JSON.stringify(sets[0].sets) === JSON.stringify([{ kind: 'task', id: 't2', field: 'assignee', expected: null, value: 'm-gardener' }]), '2: Take it sends one shared.change, one set: the task\u2019s assignee, to the person, expecting nobody', JSON.stringify(sets));
      const row = flat(await text(P, '[data-key="t2"]'));
      ok(/Sort the samples.*not yet kept.*you$/.test(row), '2: the task shows the person on it, with the mark beside it', row);
      H.release();
      ok(await until(P, `!document.querySelector('[data-key="t2"] .cd-pill') && /you/.test(document.querySelector('[data-key="t2"] .cd-who').textContent)`), '2: when a read holds the change, the mark is gone and the person stays on the task', flat(await text(P, '[data-key="t2"]')));
      ok(sent(H).length === before + 1, '2: the change was sent once, and not again by the reads after it', String(sent(H).length - before));

      // 3: a task added on the project's own page
      await P.click('.cd-name[data-pid="cobble"]');
      ok(await until(P, `document.querySelector('.cd').dataset.screen === 'project' && !!document.querySelector('[data-form="task.add:cobble"][data-line] [data-in]')`), '3: the project\u2019s own page opens, with its line that adds a task', await P.evaluate(`document.querySelector('.cd').dataset.screen`));
      const n3 = sent(H).length;
      await P.click('[data-form="task.add:cobble"][data-line] [data-in="task.add:cobble:title"]');
      await P.type('Photograph the south bed');
      await P.key('Enter');
      ok(await until(P, `document.querySelector('.cd-surface, .cd').innerText.includes('Photograph the south bed')`), '3: the task added on the project\u2019s own page shows', await text(P, '.cd'));
      const add = sent(H).slice(n3);
      ok(add.length === 1 && add[0].sets.some((s) => s.kind === 'task' && s.field === 'title' && s.value === 'Photograph the south bed') && add[0].sets.every((s) => s.kind === 'task' && s.id === add[0].sets[0].id) && add[0].sets.some((s) => s.field === 'node' && s.value === 'cobble'),
        '3: one shared.change makes the task, on the project, with its words', JSON.stringify(add));
      // 3b: a folder added as a place, its role left as the form shows it, and one filed under a role chosen
      const roles3 = [];
      for (const [address, role] of [['/srv/shared/cobble-photos', ''], ['/srv/shared/cobble-maps', 'results']]) {
        await P.click('[data-act="place.add:cobble"]'); await until(P, `!!document.querySelector('[data-in="place.add:cobble:type"]')`);
        await P.evaluate(`(() => { const set = (k, v) => { const e = document.querySelector('[data-in="place.add:cobble:' + k + '"]'); e.value = v; e.dispatchEvent(new Event('change', { bubbles: true })); }; set('type', 'folder'); if (${JSON.stringify(role)}) set('role', ${JSON.stringify(role)}); return true; })()`);
        const at3 = sent(H).length; await P.click('[data-in="place.add:cobble:address"]'); await P.type(address); await P.key('Enter');
        await until(P, `document.querySelector('.cd-places').innerText.includes(${JSON.stringify(address)})`);
        roles3.push(sent(H).slice(at3).map((x) => x.sets.filter((s) => s.field === 'role').map((s) => s.value).join()).join('|'));
      }
      ok(JSON.stringify(roles3) === '["data","results"]', '3b: a folder added as a place with the role left as the form shows it is sent as data, and one with a role chosen as that role', JSON.stringify(roles3));
      await P.click('.cd-crumb');
      ok(await until(P, `document.querySelector('.cd').dataset.screen === 'line'`), 'back on the line of cards');

      // 4: another member's task, within one poll, no reload, keys where they were
      await P.key('ArrowRight', { shift: true }); await P.key('ArrowRight', { shift: true });   // the first press puts the keys on the first card, after the click on the crumb
      const kb = () => P.evaluate(`(document.querySelector('.cd-kb') || { dataset: {} }).dataset.pid || ''`);
      ok(await until(P, `(document.querySelector('.cd-kb') || { dataset: {} }).dataset.pid === 'plot'`), '4: the keys are on the second card (Shift+\u2192 twice)', await kb());
      const reads = H.reads, doc = P.served.filter((x) => x === 'GET /' + PAGE).length;
      H.other([{ kind: 'task', id: 't9', field: 'node', expected: null, value: 'cobble' }, { kind: 'task', id: 't9', field: 'title', expected: null, value: 'Pick up the mud cores' }, { kind: 'task', id: 't9', field: 'goal', expected: null, value: 'g1' }, { kind: 'task', id: 't9', field: 'state', expected: null, value: 'open' }]);
      const seen = await until(P, `document.body.innerText.includes('Pick up the mud cores')`, 5000);
      ok(seen, '4: a read that holds a task another member added shows it within one poll (5 s)', String(H.reads - reads) + ' reads since');
      ok((await kb()) === 'plot' && (await P.evaluate('window.__same')) === 1 && P.served.filter((x) => x === 'GET /' + PAGE).length === doc, '4: with no reload, and the keys still on the card they were on', await kb());
      const later = H.reads, d0 = await drawn(P); await P.pause(2500);
      ok(H.reads > later && (await drawn(P)) === d0, '4: reads go on once a second, and a read that holds nothing new draws nothing', String(H.reads - later));

      // 6: sessions
      const t0 = Math.floor(Date.now() / 1000);
      H.rows = [
        { handle: 'bed-walker', state: 'working', summary: 'walking the north bed, sheet 3 of 8', status: '', status_at: '2030-03-04T08:00:00-07:00', last_seen: '2030-03-04T08:59:00-07:00', host: 'invented-host', row: 'bed walker', repo: 'Cobble survey',
          widget: { form: 'progress', value: 3, of: 8, label: 'sheets walked', at: t0 } },
        { handle: 'elsewhere-row', state: 'idle', summary: 'a session on nothing of these', status: '', status_at: '2030-03-04T08:00:00-07:00', last_seen: '2030-03-04T08:59:00-07:00', host: 'invented-host', row: 'elsewhere', repo: 'Unlisted thing' },
      ];
      ok(await until(P, `!!document.querySelector('.cd-card[data-pid="cobble"] [data-session="bed-walker"] .cd-wg')`), '6: a session whose repository is a project\u2019s name shows on that project\u2019s card, with its widget', await text(P, '.cd-card[data-pid="cobble"]'));
      const sess = flat(await text(P, '.cd-card[data-pid="cobble"] [data-session="bed-walker"]'));
      ok(/bed-walker/.test(sess) && /working/.test(sess) && /walking the north bed, sheet 3 of 8/.test(sess) && /sheets walked/.test(sess), '6: the session shows its name, its state, its line and its widget', sess);
      ok(await P.evaluate(`document.querySelectorAll('[data-session="elsewhere-row"]').length === 0 && document.querySelectorAll('.cd-card[data-pid="plot"] [data-session]').length === 0`), '6: a row whose repository names no project shows on no card, and no other card has the session');
      // 6b: a row that names its project shows there, whatever its repository; one that names a project the person does not
      // see here (a node not in the record, or another workspace's) shows by its repository's name, as a row that names none
      const rows6 = H.rows, base = { status: '', status_at: '2030-03-04T08:00:00-07:00', last_seen: '2030-03-04T08:59:00-07:00', host: 'invented-host' };
      H.rows = [...rows6,
        { ...base, handle: 'plot-named', state: 'working', summary: 'a session that names the empty plot', row: 'plot named', repo: 'Unlisted thing', project: { workspace: WS, node: 'plot' } },
        { ...base, handle: 'cobble-unknown', state: 'idle', summary: 'names a node not in the record', row: 'cobble unknown', repo: 'Cobble survey', project: { workspace: WS, node: 'no-such-node' } },
        { ...base, handle: 'other-ws', state: 'idle', summary: 'names cobble in another workspace', row: 'other ws', repo: 'Empty plot', project: { workspace: 'ws-elsewhere', node: 'cobble' } }];
      ok(await until(P, `!!document.querySelector('.cd-card[data-pid="plot"] [data-session="plot-named"]') && !!document.querySelector('.cd-card[data-pid="plot"] [data-session="other-ws"]')`), '6b: a row that names a project the person sees shows on that project\u2019s card, though its repository names none', await text(P, '.cd-card[data-pid="plot"]'));
      const where6 = await P.evaluate(`Object.fromEntries(['plot-named', 'cobble-unknown', 'other-ws'].map((h) => [h, [...document.querySelectorAll('.cd-card[data-session="' + h + '"], .cd-card [data-session="' + h + '"]')].map((e) => e.closest('.cd-card').dataset.pid)]))`);
      ok(JSON.stringify(where6) === JSON.stringify({ 'plot-named': ['plot'], 'cobble-unknown': ['cobble'], 'other-ws': ['plot'] }), '6b: each row stands on one card: the named project; by its repository\u2019s name for a node not in the record and for another workspace\u2019s project', JSON.stringify(where6));
      // 6c: the words of a progress widget are the numbers as they were set, whatever the bar can show of them
      const words6 = async (value, of) => { H.rows = [{ ...rows6[0], widget: { form: 'progress', value, of, label: 'sheets', at: t0 } }]; const w = `${value} of ${of}`;
        return (await until(P, `/${w}$/.test((document.querySelector('[data-session="bed-walker"] .cd-wg-l') || { textContent: '' }).textContent)`, 8000)) || (await text(P, '[data-session="bed-walker"]')); };
      const w6 = [await words6(12, 10), await words6(123456, 500000), await words6(5, 0)];
      ok(w6.every((x) => x === true), '6c: a progress past its whole, one of large counts and one whose whole is 0 are each drawn, with their numbers as set', JSON.stringify(w6));
      H.rows = rows6;
      ok(await until(P, `document.querySelectorAll('.cd-card[data-pid="plot"] [data-session]').length === 0 && !document.querySelector('[data-session="cobble-unknown"]')`), '6b: rows taken away leave the cards as they were');
      await P.key('q');
      ok(await until(P, `!!document.querySelector('#queue-drawer:not([hidden])') && /What waits on you/.test(document.getElementById('queue-source').textContent) && !/Snapshot from/.test(document.getElementById('queue-source').textContent)`), 'the Queue opens on the left and is live: its rows are the channel\u2019s', await P.evaluate(`document.getElementById('queue-source').textContent`));
      await P.key('q');

      // 7
      const a = asked(P, H);
      ok(a.ok, '7: the page asks only for its own files and POSTs to its own address, with these verbs: ' + [...new Set(H.posts.map((x) => x && x.verb))].sort().join(', ') + how, JSON.stringify(a));
      ok(quiet(P) && !(await P.cookies()).length && P.storage.every((k) => k === KEY), '7: no script error, no cookie, and nothing kept but its own entry of local storage' + how, P.log.join(' | ') + ' ' + P.storage.join(' '));
    } finally { await P.close(); }
  }

  // ------------------------------------------------------------------------------------------------ no workspace, no right, no channel, an address that ended
  for (const [mode, what] of [['not_joined', 'the hub answers that no workspace is joined'], ['scope', 'the hub answers that the page holds no right to shared records'], ['gone', 'there is no page channel']]) {
    const H = hub(); H.mode = mode;
    const P = await open({ dir: build, file: PAGE, size: [1280, 720], channel: mode === 'gone' ? null : H.channel });
    try {
      ok(await started(P), `5: when ${what}, the page starts` + '', P.log.join(' | '));
      const t = flat(await P.evaluate('document.body.innerText')), a = await P.evaluate(`({ cards: document.querySelectorAll('.cd-card').length, names: document.querySelectorAll('.cd-name, .cd-chip-b, .cd-ct').length, view: ProjectsView.projects({ answer: null, page: {}, link: { state: 'none' }, time: { now: Date.now() }, map: null }).empty })`);
      ok(t.includes(NONE) && a.view === NONE && !a.cards && !a.names && !/Cobble|Empty plot|Sievekit|Map the cobble/.test(t), `5: when ${what}, the page says so in the view\u2019s words and draws no project`, t);
      const q = await P.evaluate(`ProjectsPage.state()`);
      ok(!q.shown && q.connection === 'none' && !q.gone, `5: it is the page\u2019s own state too: nothing shown, not an address that ended (${mode})`, JSON.stringify(q));
      if (mode !== 'gone') { const x = asked(P, H); ok(x.ok && quiet(P), `5: when ${what}, it asks only what it should, and no script fails`, JSON.stringify(x) + P.log.join(' | ')); }
      else ok(quiet(P) && P.served.filter((x) => !x.startsWith('GET')).every((x) => x === 'POST /' + PAGE) && !P.opened.length, '5: with no channel, nothing but its own files and its own address is asked, and no script fails', P.log.join(' | '));
    } finally { await P.close(); }
  }
  {
    // records read, then the address ends: the view says the page's address has ended, and no project is drawn
    const H = hub(), P = await open({ dir: build, file: PAGE, size: [1280, 720], channel: H.channel });
    try {
      ok(await started(P) && (await cards(P)).length === 2, '5: records read, so two cards');
      H.mode = 'gone';
      const end = await until(P, `ProjectsPage.state().gone && document.querySelectorAll('.cd-card').length === 0`, 8000);
      const t = flat(await P.evaluate('document.body.innerText')), gone = await P.evaluate('ProjectsView.GONE');
      ok(end && t.includes(flat(gone)) && !/Cobble|Map the cobble/.test(t), '5: when the address ends after records were read, the page says so in the view\u2019s words and draws no project', t);
    } finally { await P.close(); }
  }

  // ------------------------------------------------------------------------------------------------ a record with no link kind
  {
    const H = hub({ links: false }), P = await open({ dir: build, file: PAGE, size: [1280, 720], channel: H.channel });
    const reload = async () => { await P.evaluate('window.__old = 1; setTimeout(() => location.reload(), 0); true'); await until(P, '!window.__old && !!window.ProjectsPage && !!document.querySelector(".cd[data-drawn]")'); };
    try {
      ok(await started(P), 'P3: a record with no link kind in its settable and no link: the page starts', P.log.join(' | '));
      const v = await P.evaluate(`(() => { const p = ProjectsPage.view().projects; return { main: p.main, rule: p.rule, top: p.top, others: p.others.map((id) => p.projects[id].name), links: p.links.length, makeLink: Object.values(p.projects).map((x) => x.makeLink), mainLink: Object.values(p.projects).map((x) => x.mainLink) }; })()`);
      info('the view says of it: top-level rule "' + v.rule + '"; top "' + (v.top && v.top.words) + '"');
      const line = await P.evaluate(`document.querySelector('.cd-line').innerText`);
      ok((await names(P)).join() === 'Cobble survey,Empty plot' && v.main.length === 2 && v.others.join() === 'Sievekit' && v.top.chosen === false
        && v.top.words.startsWith('These are all the projects you can see, until you choose your own.') && /every project you can see/.test(v.rule),
        'P3: nothing says one project is part of the workspace, so the line starts with every project the person sees, by name, and the view says so; the body of code is listed below it with the + that puts it there', line + JSON.stringify(v));
      ok(v.links === 0 && v.makeLink.every((x) => x === null) && v.mainLink.every((x) => x === null), 'P3: the view offers no act on a link, since the hub takes none', JSON.stringify(v));
      const acts = () => P.evaluate(`[...document.querySelectorAll('[data-act]')].map((e) => e.dataset.act.split(':')[0])`);
      ok((await acts()).every((x) => x !== 'link.make' && x !== 'link.end') && (await acts()).includes('top.put'), 'P3: nothing on the line offers a link act, and the + (top.put) is there for each', JSON.stringify([...new Set(await acts())]));
      const offs = await P.evaluate(`[...document.querySelectorAll('[data-act^="top.off:"]')].map((e) => e.dataset.act)`);
      await P.click('[data-act="top.off:plot"]');
      ok(await until(P, `!document.querySelector('.cd-line .cd-card[data-pid="plot"]')`) && (await names(P)).join() === 'Cobble survey', 'P3: taking a project off the top level makes the choice the person\u2019s: the line holds the other, with its goals and tasks', offs.join(' '));
      ok(sent(H).length === 0, 'P3: a choice of top level sends nothing to the hub: it has no place for it', JSON.stringify(sent(H)));
      await P.click('.cd-name[data-pid="cobble"]');
      await until(P, `document.querySelector('.cd').dataset.screen === 'project'`);
      ok((await acts()).every((x) => x !== 'link.make' && x !== 'link.end') && !/is part of|depends on/.test(await text(P, '.cd-ph-links')), 'P3: on the project\u2019s own page, no link act is offered', JSON.stringify([...new Set(await acts())]));
      await P.click('.cd-crumb'); await until(P, `document.querySelector('.cd').dataset.screen === 'line'`);
      ok(JSON.parse(await P.evaluate(`localStorage.getItem(${JSON.stringify(KEY)})`)).hasOwnProperty('m-gardener') && P.storage.every((k) => k === KEY), 'P3: the top level is kept in this browser, under the page\u2019s own key, for the person', await P.evaluate(`localStorage.getItem(${JSON.stringify(KEY)})`));
      ok(flat(await text(P, '.cards-kept')) === 'Your top level is kept in this browser.', 'P3: the page says so', flat(await text(P, '.cards-kept')));
      await reload();
      ok((await names(P)).join() === 'Cobble survey', 'P3: after a reload the person\u2019s top level is as it was', (await names(P)).join());
      await P.click('#cards-start'); ok(await until(P, `document.querySelectorAll('.cd-line .cd-card').length === 2`) && (await names(P)).join() === 'Cobble survey,Empty plot', 'P3: the control that goes back to the starting top level shows every project again', (await names(P)).join());
      ok(quiet(P) && asked(P, H).ok, 'P3: no script error, and only its own files and address asked', P.log.join(' | ') + JSON.stringify(asked(P, H)));
    } finally { await P.close(); }
    // a sandbox: no storage
    const S = await open({ dir: build, file: PAGE, size: [1280, 720], channel: H.channel, sandbox: true });
    try {
      ok(await until(S, '!!window.ProjectsPage'), 'P3: the page starts in a sandbox', S.log.join(' | '));
      ok(flat(await text(S, '.cards-kept')) === 'Your top level lasts until you reload.' && !S.storage.length, 'P3: with no storage, the page says in one sentence that the choice lasts until reload, and keeps nothing', flat(await text(S, '.cards-kept')) + S.storage.join(' '));
    } finally { await S.close(); }
  }

  // ------------------------------------------------------------------------------------------------ a server that keeps the person's top level
  {
    const H = hub({ top: true }), P = await open({ dir: build, file: PAGE, size: [1280, 720], channel: H.channel });
    const reload = async () => { await P.evaluate('window.__old = 1; setTimeout(() => location.reload(), 0); true'); await until(P, '!window.__old && !!window.ProjectsPage && !!document.querySelector(".cd[data-drawn]")'); };
    const KEPT = 'Your top level is kept in the shared record, and only you see it.';
    const stored = async () => { const v = await P.evaluate(`localStorage.getItem(${JSON.stringify(KEY)})`); return v ? JSON.parse(v) : {}; };
    try {
      ok(await started(P) && (await names(P)).join() === 'Cobble survey,Empty plot', 'T: where the hub lists top_level for a node, the page starts with the starting set', (await names(P)).join());
      ok(flat(await text(P, '.cards-kept')) === KEPT && await P.evaluate(`document.querySelector('#cards-start').hidden`), 'T: the page says the shared record keeps the top level, and offers no way back before a choice', flat(await text(P, '.cards-kept')));
      await P.click('[data-act="top.off:plot"]');
      ok(await until(P, `!document.querySelector('.cd-line .cd-card[data-pid="plot"]')`) && (await names(P)).join() === 'Cobble survey', 'T: taking a project off the top level leaves the other on the line', (await names(P)).join());
      const first = sent(H).map((x) => x.sets);
      ok(first.length === 1 && JSON.stringify(first[0]) === JSON.stringify([{ kind: 'node', id: 'own-gardener', field: 'top_level', expected: null, value: ['cobble'] }]),
        'T: the choice is one shared.change that sets the whole list on the person\u2019s own node, expecting none', JSON.stringify(first));
      ok(!Object.prototype.hasOwnProperty.call(await stored(), 'm-gardener'), 'T: the browser keeps no list for the person', JSON.stringify(await stored()));
      await reload();
      ok((await names(P)).join() === 'Cobble survey' && flat(await text(P, '.cards-kept')) === KEPT, 'T: after a reload the top level is as the record holds it', (await names(P)).join());
      ok(await until(P, `!document.querySelector('#cards-start').hidden`), 'T: once the person has chosen, the way back to the starting top level is offered');
      await P.click('#cards-start');
      ok(await until(P, `document.querySelectorAll('.cd-line .cd-card').length === 2`) && (await names(P)).join() === 'Cobble survey,Empty plot', 'T: going back shows the starting set again', (await names(P)).join());
      const second = sent(H).map((x) => x.sets);
      ok(second.length === 2 && JSON.stringify(second[1]) === JSON.stringify([{ kind: 'node', id: 'own-gardener', field: 'top_level', expected: ['cobble'], value: null }]),
        'T: going back is one shared.change that sets none, expecting the list as kept', JSON.stringify(second));
      ok(await until(P, `document.querySelector('#cards-start').hidden`), 'T: and then no way back is offered');
      ok(quiet(P) && asked(P, H).ok, 'T: no script error, and only its own files and address asked', P.log.join(' | ') + JSON.stringify(asked(P, H)));
    } finally { await P.close(); }
  }

  // ------------------------------------------------------------------------------------------------ in the window: the fragment
  {
    const H = hub(), t0 = Math.floor(Date.now() / 1000);
    H.rows = [
      { handle: 'bed-walker', state: 'working', summary: 'walking the north bed, sheet 3 of 8', status: '', status_at: '2030-03-04T08:00:00-07:00', last_seen: '2030-03-04T08:59:00-07:00', host: 'invented-host', row: 'bed walker', repo: 'Cobble survey', widget: { form: 'progress', value: 3, of: 8, label: 'sheets walked', at: t0 } },
      { handle: 'elsewhere-row', state: 'idle', summary: 'a session on nothing of these', status: '', status_at: '2030-03-04T08:00:00-07:00', last_seen: '2030-03-04T08:59:00-07:00', host: 'invented-host', row: 'elsewhere', repo: 'Unlisted thing' },
    ];
    const P = await open({ dir: build, file: PAGE, size: [1280, 560], channel: H.channel }), how = ' at 1280x560';
    const facts = () => P.evaluate(`(() => {
      const cd = document.querySelector('#cards-stage'), sb = document.getElementById('cards-sandbox'), marked = [...document.querySelectorAll('.cd-card.cd-marked')];
      const st = marked[0] ? getComputedStyle(marked[0]) : null, q = document.querySelector('.cd-quiet'), sc = document.querySelector('.cd-scroll'), a = document.activeElement;
      return { screen: cd.dataset.screen, stage: !document.getElementById('cards-stage').hidden, sandbox: !!sb && !sb.hidden, cards: document.querySelectorAll('.cd-line .cd-card').length, marked: marked.map((c) => c.dataset.pid),
        outline: st ? st.outlineColor + ' ' + st.outlineWidth + ' ' + st.outlineStyle : '', kb: document.querySelectorAll('.cd-kb').length, onSkin: !!(a && a.closest && a.closest('#cards-stage')), rail: document.querySelectorAll('.cd-rail').length,
        h1: (document.querySelector('.cd-surface h1') || {}).textContent || '', hash: location.hash, quiet: q && q.getClientRects().length ? [Math.round(q.getBoundingClientRect().top), Math.round(sc.getBoundingClientRect().top), Math.round(sc.getBoundingClientRect().bottom)] : null,
        keysList: !!document.querySelector('.cd-keys'), drawer: !!document.querySelector('.cd-drawer.open'), forms: document.querySelectorAll('.cd [data-form]:not([data-line])').length, sbText: sb ? sb.innerText : '', sbRows: sb ? [...sb.querySelectorAll('[data-session]')].map((e) => e.dataset.session) : [] };
    })()`);
    const setHash = async (h) => { await P.evaluate(`location.hash = ${JSON.stringify(h)}; true`); };
    const wait = async (test, ms = 15000) => { let f = null; for (let t = 0; t < ms; t += 50) { f = await facts().catch(() => null); if (f && test(f)) return f; await P.pause(50); } return null; };
    const reloadAt = async (h) => { await P.evaluate(`window.__old = 1; history.replaceState(null, '', ${JSON.stringify(h)}); setTimeout(() => location.reload(), 0); true`); await until(P, '!window.__old && !!window.ProjectsPage && !!document.querySelector(".cd[data-drawn]")'); };
    const BLUE = 'rgb(59, 111, 232)', hashes = [];
    try {
      ok(await started(P), 'F: the page starts' + how, P.log.join(' | '));
      await until(P, `document.querySelectorAll('[data-session]').length > 0`);
      // 1: opened with #project=cobble
      await reloadAt('#project=cobble'); hashes.push(['#project=cobble', await P.evaluate('location.hash')]);
      let f = await wait((x) => x.marked.length === 1 && x.cards === 2);
      ok(!!f && f.screen === 'line' && f.marked[0] === 'cobble' && f.outline === BLUE + ' 3px solid' && f.kb === 0 && !f.onSkin && !H.selects.length,
        'F1: opened with #project=cobble: the line of cards, Cobble survey\u2019s card outlined in the keys\u2019 blue, the keys not taken, nothing posted' + how, JSON.stringify(f) + JSON.stringify(H.selects));
      // 2: the fragment changed to #project=cobble&open, no reload
      await P.evaluate('window.__same = 1'); await setHash('#project=cobble&open'); hashes.push(['#project=cobble&open', await P.evaluate('location.hash')]);
      f = await wait((x) => x.screen === 'project');
      ok(!!f && f.h1 === 'Cobble survey' && f.rail === 0 && !/All projects/.test(await P.evaluate('document.body.innerText')) && f.marked.length === 0 && await P.evaluate('window.__same') === 1,
        'F2: changed to #project=cobble&open with no reload: Cobble survey\u2019s project screen, with no column of projects' + how, JSON.stringify(f));
      const c2 = await P.evaluate(PROJECT_CARDS);
      ok(projectCardsOk(c2) && c2.goals.join() === 'Map the cobble beds,Write up the survey' && c2.sessions.join() === 'bed-walker' && !c2.elsewhere && c2.rail === 0, 'F2: its cards are of the line\u2019s width and nothing is wider: its own first, with its tasks under no goal and its session, then its goals, its links and its places' + how, JSON.stringify(c2));
      // 3: #projects
      await setHash('#projects'); hashes.push(['#projects', await P.evaluate('location.hash')]);
      f = await wait((x) => x.screen === 'line' && x.cards === 2);
      ok(!!f && f.marked.join() === 'cobble' && f.outline === BLUE + ' 3px solid' && f.kb === 0 && !f.onSkin, 'F3: changed to #projects: the line of cards, the project last in front outlined, the keys not taken' + how, JSON.stringify(f));
      const lower = f && f.quiet;
      // 4: #sandbox
      await setHash('#sandbox'); hashes.push(['#sandbox', await P.evaluate('location.hash')]);
      f = await wait((x) => x.sandbox && x.sbRows.length > 0);
      ok(!!f && !f.stage && /Sandbox/.test(f.sbText) && /Sessions that belong to no project\./.test(f.sbText) && JSON.stringify(f.sbRows) === '["elsewhere-row"]' && /idle/.test(f.sbText) && /a session on nothing of these/.test(f.sbText),
        'F4: changed to #sandbox: the Sandbox page, listing the session row that matches no project, with its state and its line, and not the one on Cobble survey' + how, JSON.stringify(f));
      // 5: #others
      await setHash('#others'); hashes.push(['#others', await P.evaluate('location.hash')]);
      f = await wait((x) => x.stage && !x.sandbox && x.screen === 'line' && x.quiet && x.quiet[0] >= x.quiet[1] - 2 && x.quiet[0] < x.quiet[2]);
      ok(!!f && f.marked.length === 0 && !!lower && lower[0] >= lower[2], 'F5: changed to #others: the line with the other projects in view' + (lower ? ` (at #projects their heading was at ${lower[0]} px, below the scrolling part\u2019s bottom at ${lower[2]})` : ''), JSON.stringify(f) + JSON.stringify(lower));
      // 6: the page never set its own fragment
      ok(hashes.every(([want, got]) => want === got) && (await P.evaluate('location.hash')) === '#others', 'F6: the page\u2019s location.hash was what the check set at every step: ' + hashes.map((x) => x[1]).join(' '), JSON.stringify(hashes));
      ok(!H.selects.length, 'F6: no step above posted a select: a fragment is never an act', JSON.stringify(H.selects));
      // 7: the person's own moves
      await setHash('#project=cobble&keys'); await wait((x) => x.marked.length === 1);
      ok(await until(P, `(document.querySelector('.cd-kb') || { dataset: {} }).dataset.pid === 'cobble'`) && !H.selects.length, 'F7: with the keys given to the page (&keys) its cursor is on the marked card, and the page posts nothing: the window already has it', JSON.stringify(H.selects));
      await P.key('ArrowRight', { shift: true });
      ok(await until(P, `(document.querySelector('.cd-kb') || { dataset: {} }).dataset.pid === 'plot'`) && JSON.stringify(H.selects) === '[{"node":"plot","open":false}]', 'F7: moving the keys to the other project\u2019s card posts one select with that node and open false', JSON.stringify(H.selects));
      await P.key('Enter');
      ok(await until(P, `document.querySelector('#cards-stage').dataset.screen === 'project'`) && JSON.stringify(H.selects) === '[{"node":"plot","open":false},{"node":"plot","open":true}]', 'F7: opening it posts one select with open true', JSON.stringify(H.selects));
      const n7 = H.selects.length;
      await setHash('#projects&keys'); f = await wait((x) => x.screen === 'line' && x.cards === 2);
      await P.key('ArrowRight', { shift: true });
      ok(await until(P, `(document.querySelector('.cd-kb') || { dataset: {} }).dataset.pid === 'cobble'`) && H.selects.length === n7 + 1 && H.selects.at(-1).node === 'cobble' && H.selects.at(-1).open === false, 'F7: the keys back on a card after #projects: one more select, for that card', JSON.stringify(H.selects));
      await setHash('#project=plot&keys'); f = await wait((x) => x.marked.join() === 'plot'); await P.pause(300); f = await facts();
      ok(!!f && f.kb === 1 && !f.outline.endsWith('solid') && (await P.evaluate(`document.querySelector('.cd-kb').dataset.pid`)) === 'cobble' && H.selects.length === n7 + 1, 'F7: a show a fragment caused posts none and, the keys staying in the page, leaves its cursor where the person put it (blue there, and no outline on the marked one: one project is outlined at a time)', JSON.stringify(f) + JSON.stringify(H.selects));
      // 7b: back to the line by the person's own key: the card the keys rest on, closed; by the pointer, the line itself
      await P.key('Enter');
      ok(await until(P, `document.querySelector('#cards-stage').dataset.screen === 'project'`) && JSON.stringify(H.selects.at(-1)) === '{"node":"cobble","open":true}', 'F7: Enter on the keys\u2019 card opens it and posts open true', JSON.stringify(H.selects));
      const n7b = H.selects.length;
      await P.key('Escape');
      ok(await until(P, `document.querySelector('#cards-stage').dataset.screen === 'line' && (document.querySelector('.cd-kb') || { dataset: {} }).dataset.pid === 'cobble'`) && H.selects.length === n7b + 1 && JSON.stringify(H.selects.at(-1)) === '{"node":"cobble","open":false}', 'F7: Escape back to the line posts one select for the card the keys rest on, open false', JSON.stringify(H.selects));
      await P.key('Enter'); await until(P, `document.querySelector('#cards-stage').dataset.screen === 'project'`);
      const n7c = H.selects.length;
      await P.click('.cd-crumb[data-ui="line"]');
      ok(await until(P, `document.querySelector('#cards-stage').dataset.screen === 'line'`) && H.selects.length === n7c + 1 && JSON.stringify(H.selects.at(-1)) === '{"node":"","open":false}', 'F7: back to the line by the pointer posts one select with an empty node, the line itself', JSON.stringify(H.selects));
      // 9: blur
      await setHash('#projects'); await wait((x) => x.screen === 'line' && x.marked.length === 1);
      await P.key('?'); await P.key('t');
      f = await wait((x) => x.keysList && x.drawer);
      ok(!!f, 'F9: with the list of keys and the task list open, in the window' + how, JSON.stringify(f));
      await P.evaluate(`window.dispatchEvent(new Event('blur')); true`);
      f = await wait((x) => !x.keysList);
      ok(!!f && f.drawer, 'F9: on blur the list of keys closes and the task list stays' + how, JSON.stringify(f));
      await setHash('#project=cobble&open'); await wait((x) => x.screen === 'project');
      await P.click('[data-act^="goal.add"]');
      ok(await until(P, `!!document.querySelector('.cd [data-form^="goal.add"]:not([data-line])')`), 'F9: a form that adds a goal opens');
      await P.evaluate(`window.dispatchEvent(new Event('blur')); true`);
      ok(await until(P, `!document.querySelector('.cd [data-form^="goal.add"]:not([data-line])')`), 'F9: on blur a form with nothing typed in it closes');
      await P.click('[data-act^="goal.add"]'); await P.click('[data-in^="goal.add"][data-in$=":title"]'); await P.type('Chart the ridge');
      await P.evaluate(`window.dispatchEvent(new Event('blur')); true`); await P.pause(200);
      ok(await P.evaluate(`(document.querySelector('.cd [data-in^="goal.add"][data-in$=":title"]') || {}).value === 'Chart the ridge'`), 'F9: on blur a form with typed text stays, with its text');
      // 10: the window says where the keys are with &keys; the document hears no focus and no blur in these steps
      const n10 = H.selects.length, at10 = () => P.evaluate(`(() => { const a = document.activeElement, k = document.querySelector('.cd-kb'); return { kb: k ? (k.dataset.pid || (k.querySelector('[data-pid]') || { dataset: {} }).dataset.pid || '') : '', on: !!(a && a !== document.body && a.closest('#cards-stage')), h1: !!(a && a.matches('.cd-surface h1')), other: !!(a && a.closest('.cd-quiet')), same: window.__same }; })()`);
      await P.evaluate('window.__same = 10'); await setHash('#project=plot'); f = await wait((x) => x.screen === 'line' && x.marked.join() === 'plot' && x.kb === 0 && !x.onSkin);
      ok(!!f, 'F10: #project=plot with no &keys: the line, Empty plot outlined, no cursor and nothing of the page holding the keys' + how, JSON.stringify(await facts()));
      await setHash('#project=plot&keys'); let a10 = null;
      ok(await wait(() => true) && await until(P, `(document.querySelector('.cd-kb') || { dataset: {} }).dataset.pid === 'plot'`) && (a10 = await at10()).on && (await P.evaluate('location.hash')) === '#project=plot&keys', 'F10: &keys added: the cursor shows on the marked card, with no key pressed and no focus event', JSON.stringify(a10));
      await P.key('?'); f = await wait((x) => x.keysList);
      const list10 = flat(await text(P, '.cd-keys'));
      ok(/Backspace back, or close/.test(list10) && /Esc to the tree of projects/.test(list10), 'F10: in the window the list of keys names Backspace for the way back, and Esc for the tree, since the window takes Esc', list10);
      await setHash('#project=plot'); f = await wait((x) => !x.keysList && x.kb === 0 && !x.onSkin);
      ok(!!f && f.marked.join() === 'plot' && f.screen === 'line', 'F10: &keys taken away: the cursor goes, the focused element lets go, the list of keys closes, and the outline of the marked card stays', JSON.stringify(await facts()));
      await setHash('#others&keys');
      ok(await until(P, `!!document.activeElement && !!document.activeElement.closest('.cd-quiet .cd-chip-r') && !!document.querySelector('.cd-quiet .cd-kb')`), 'F10: #others&keys: the cursor is on the first of the other projects', JSON.stringify(await at10()));
      await setHash('#project=cobble&open&keys'); f = await wait((x) => x.screen === 'project' && x.h1 === 'Cobble survey');
      ok(!!f && await until(P, `!!document.activeElement && document.activeElement.matches('.cd-surface h1')`), 'F10: #project=cobble&open&keys: the project\u2019s screen with the keys on its title', JSON.stringify(await at10()));
      const typed10 = `(document.querySelector('.cd [data-in^="goal.add"][data-in$=":title"]') || {}).value`;
      if (!(await P.evaluate(typed10))) { await P.click('[data-act^="goal.add"]'); await P.click('[data-in^="goal.add"][data-in$=":title"]'); await P.type('Count the cobbles'); }
      else await P.click('[data-in^="goal.add"][data-in$=":title"]');
      const text10 = await P.evaluate(typed10);
      await setHash('#project=cobble&open'); await until(P, `!(document.activeElement && document.activeElement.closest('#cards-stage'))`);
      a10 = await at10();
      ok(!a10.on && !!text10 && (await P.evaluate(typed10)) === text10, 'F10: &keys taken away in a project: nothing of the page holds the keys, and a form with typed text stays with its text', JSON.stringify(a10));
      await setHash('#projects&later&keys'); f = await wait((x) => x.screen === 'line' && x.marked.join() === 'cobble');
      ok(!!f && await until(P, `(document.querySelector('.cd-kb') || { dataset: {} }).dataset.pid === 'cobble'`), 'F10: #projects&later&keys: a flag the page does not know is ignored, and with no project named the cursor is on the one last in front', JSON.stringify(await at10()));
      a10 = await at10();
      ok(H.selects.length === n10 && a10.same === 10, 'F10: none of these steps posted a select or loaded the page again', JSON.stringify(H.selects.slice(n10)) + JSON.stringify(a10));
      // 11: the Sandbox page's own cursor, with a second session placed on no project
      const rows11 = H.rows, g11 = H.goto.length;
      H.rows = [...rows11, { handle: 'zebra-row', state: 'idle', summary: 'another session on nothing of these', status: '', status_at: '2030-03-04T08:00:00-07:00', last_seen: '2030-03-04T08:59:00-07:00', host: 'invented-host', row: 'zebra', repo: 'Unlisted too' }];
      await setHash('#sandbox'); f = await wait((x) => x.sandbox && x.sbRows.join() === 'elsewhere-row,zebra-row');
      const on11 = () => P.evaluate(`((document.activeElement && document.activeElement.closest('#cards-sandbox [data-session]')) || { dataset: {} }).dataset.session || ''`);
      ok(!!f && (await on11()) === '', 'F11: #sandbox with no &keys: the two sessions on no project, and no row holds the keys', JSON.stringify(f && f.sbRows) + (await on11()));
      await setHash('#sandbox&keys');
      ok(await until(P, `!!document.activeElement && (document.activeElement.dataset || {}).session === 'elsewhere-row'`), 'F11: #sandbox&keys: the cursor is on the first row', await on11());
      await P.key('ArrowDown');
      ok(await until(P, `!!document.activeElement && (document.activeElement.dataset || {}).session === 'zebra-row'`), 'F11: Down moves the cursor to the next row', await on11());
      H.rows = [...H.rows.slice(0, -1), { ...H.rows.at(-1), summary: 'a new line of its own' }];
      ok(await until(P, `/a new line of its own/.test(document.getElementById('cards-sandbox').innerText)`) && await until(P, `!!document.activeElement && (document.activeElement.dataset || {}).session === 'zebra-row'`), 'F11: a draw of the page keeps the cursor on its row', await on11());
      await P.key('Enter');
      ok(await until(P, `true`) && await (async () => { for (let t = 0; t < 8000; t += 50) { if (H.goto.length > g11) return true; await P.pause(50); } return false; })() && H.goto.at(-1) === 'zebra-row' && H.goto.length === g11 + 1, 'F11: Enter on a row asks Ship of Tools to go to that session, once', JSON.stringify(H.goto.slice(g11)));
      await setHash('#sandbox');
      ok(await until(P, `!(document.activeElement && document.activeElement.closest('#cards-sandbox'))`), 'F11: &keys taken away: no row holds the keys', await on11());
      H.rows = rows11; await setHash('#projects'); await wait((x) => x.stage && !x.sandbox);
      // 12: a project that is not on the line, and a part by its path
      const row12 = () => P.evaluate(`(() => { const c = document.querySelector('.cd-quiet .cd-marked'), sc = document.querySelector('.cd-scroll'); if (!c) return null; const r = c.getBoundingClientRect(), v = sc.getBoundingClientRect(); return { pid: c.querySelector('.cd-chip-b').dataset.pid, seen: r.top >= v.top && r.bottom <= v.bottom, kb: c.classList.contains('cd-kb') }; })()`);
      await setHash('#project=sieve'); f = await wait((x) => x.marked.length === 0 && x.screen === 'line'); await until(P, `!!document.querySelector('.cd-quiet .cd-marked')`, 3000);
      const m12 = await row12();
      ok(!!m12 && m12.pid === 'sieve' && m12.seen && !m12.kb, 'F12: #project=sieve, one of the other projects: its row below the line is marked and in view', JSON.stringify(m12));
      const out12 = await P.evaluate(`(() => { const c = document.querySelector('.cd-quiet .cd-chip-b[data-pid="sieve"]').closest('.cd-chip-r'), s = getComputedStyle(c); return s.outlineColor + ' ' + s.outlineWidth + ' ' + s.outlineStyle; })()`);
      ok(out12 === BLUE + ' 3px solid', 'F12: with the keys elsewhere that row is outlined in the keys\u2019 blue', out12);
      await setHash('#project=sieve&keys'); await until(P, `!!document.querySelector('.cd-quiet .cd-kb')`, 3000);
      ok(((await row12()) || {}).kb === true, 'F12: with &keys added the cursor is on that row', JSON.stringify(await row12()));
      H.other([{ kind: 'link', id: 'l-in', field: 'node', expected: null, value: 'plot' }, { kind: 'link', id: 'l-in', field: 'to', expected: null, value: 'cobble' }, { kind: 'link', id: 'l-in', field: 'type', expected: null, value: 'part_of' }]);
      const crumbs = () => P.evaluate(`[...document.querySelectorAll('.cd-crumb')].map((e) => e.textContent.trim()).join(' > ')`), WAY = 'Projects > Cobble survey > Empty plot';
      await setHash('#project=cobble&open&keys'); await wait((x) => x.screen === 'project' && x.h1 === 'Cobble survey');
      await until(P, `[...document.querySelectorAll('.cd-surface [data-ui="open"]')].some((e) => e.textContent.includes('Empty plot'))`);
      for (let i = 0; i < 4 && ((f = await facts()).forms || f.drawer); i++) { await P.key('Escape'); await P.pause(200); }   // what F9 and F10 left open (the task list, a form with typed text) takes Escape first
      await setHash('#project=cobble/plot&open&keys'); await wait((x) => x.h1 === 'Empty plot');
      ok((await crumbs()) === WAY, 'F12: #project=cobble/plot&open: the part\u2019s screen, its way back through the project it is in', await crumbs());
      let n12 = H.selects.length; await P.key('Escape'); await wait((x) => x.screen === 'line' || x.h1 === 'Cobble survey');
      ok((await crumbs()) === 'Projects > Cobble survey' && JSON.stringify(H.selects.slice(n12)) === '[{"node":"cobble","open":true}]', 'F12: going back from it leads to that project, with one select', (await crumbs()) + JSON.stringify(H.selects.slice(n12)));
      await P.evaluate(`[...document.querySelectorAll('.cd-surface [data-ui="open"]')].find((e) => e.textContent.includes('Empty plot'))?.click(); true`); await wait((x) => x.h1 === 'Empty plot');
      await setHash('#project=plot&open&keys'); await P.pause(300); await setHash('#project=plot&open'); await P.pause(300);
      ok((await crumbs()) === WAY, 'F12: a part the person opened keeps their own way back when the window answers with another path to it, and when the keys leave', await crumbs());
      await setHash('#projects'); await wait((x) => x.screen === 'line');
      // 13: #projects names no project: the one last selected is outlined, else the leftmost; #others names none and outlines none
      await setHash('#project=plot'); await wait((x) => x.marked.join() === 'plot'); await setHash('#projects'); await P.pause(300); f = await facts();
      ok(f.marked.join() === 'plot' && f.outline === BLUE + ' 3px solid' && f.kb === 0, 'F13: #projects after #project=plot: the project last selected stays outlined', JSON.stringify(f));
      await setHash('#others'); f = await wait((x) => x.marked.length === 0);
      ok(!!f, 'F13: #others: no card is outlined', JSON.stringify(await facts()));
      const n13 = H.selects.length; await reloadAt('#projects'); f = await wait((x) => x.cards === 2 && x.marked.length === 1);
      ok(!!f && f.marked.join() === 'cobble' && f.outline === BLUE + ' 3px solid' && f.kb === 0 && !f.onSkin && H.selects.length === n13, 'F13: opened with #projects: the leftmost card is outlined, the keys are not taken and nothing is posted', JSON.stringify(f));
      // 14: a flag of the address the page does not know, between those it knows: the same as without it
      // The page opened anew shows its stored sessions until the hub answers, so the two are compared once it has.
      await setHash('#sandbox'); await wait((x) => x.sandbox && x.sbRows.join() === 'elsewhere-row');
      // what an address shows, read until it is what the test asks for, or 15 s have gone
      const see14 = async (h, test) => { await setHash('#sandbox'); await wait((x) => x.sandbox); await setHash(h); let is = ''; for (let t = 0; t < 15000; t += 50) { const x = { ...(await facts()), hash: '', at: await at10() }; is = JSON.stringify(x); if (test(x, is)) break; await P.pause(50); } return is; };
      const same14 = async (plain, odd, test) => { const a = await see14(plain, test), b = await see14(odd, (x, is) => is === a); return a === b ? '' : a + ' ' + b; };
      const n14 = H.selects.length, d14 = [await same14('#project=cobble&keys', '#project=cobble&goal=g1&keys', (x) => x.marked.join() === 'cobble' && x.at.kb === 'cobble' && x.at.on), await same14('#project=cobble&open', '#project=cobble&task=t2&open', (x) => x.screen === 'project' && x.h1 === 'Cobble survey' && !x.kb && !x.at.on), await same14('#projects', '#projects&task=t2', (x) => x.screen === 'line' && x.marked.length === 1 && !x.kb && !x.at.on)].join('');
      ok(!d14 && H.selects.length === n14, 'F14: #project=cobble&goal=g1&keys, #project=cobble&task=t2&open and #projects&task=t2 show what they show without the flag the page does not know, and post nothing', d14 + JSON.stringify(H.selects.slice(n14)));
      // 15: the first press into the page from the window's tree brings &keys between the press and the release
      await setHash('#project=cobble&open'); await wait((x) => x.h1 === 'Cobble survey');
      await P.evaluate(`document.addEventListener('mousedown', () => { history.replaceState(null, '', '#project=cobble&open&keys'); window.dispatchEvent(new Event('hashchange')); }, { once: true, capture: true }); true`);
      const tab15 = '.cd-surface [role="tab"][aria-selected="false"]', words15 = await P.evaluate(`document.querySelector('${tab15}').textContent`);
      await P.click(tab15);
      ok(await until(P, `(document.querySelector('.cd-surface [role="tab"][aria-selected="true"]') || {}).textContent === ${JSON.stringify(words15)}`, 3000), 'F15: a click into the page while the window\u2019s tree has the keys does what was clicked', words15);
      // 16: a press whose release never reaches the page holds the page back for a second at most
      await P.evaluate(`document.querySelector('.cd-surface h1').dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })); true`);
      await setHash('#project=plot'); f = await wait((x) => x.screen === 'line' && x.marked.join() === 'plot', 5000);
      ok(!!f, 'F16: after a press with no release the page still follows the address', JSON.stringify(await facts()));
      ok(quiet(P) && asked(P, H).ok && !H.changes.length, 'F: no script error, only its own files and address asked (verbs: ' + [...new Set(H.posts.map((x) => x && x.verb))].sort().join(', ') + '), and no record changed' + how, P.log.join(' | ') + JSON.stringify(asked(P, H)));
    } finally { await P.close(); }
    // 8: with no fragment, as before
    const H2 = hub(), Q = await open({ dir: build, file: PAGE, size: [1280, 720], channel: H2.channel });
    try {
      ok(await started(Q), 'F8: with no fragment the page starts' + how, Q.log.join(' | '));
      await Q.click('.cd-name[data-pid="cobble"]');
      await until(Q, `document.querySelector('.cd').dataset.screen === 'project'`);
      const x = await Q.evaluate(`({ rail: document.querySelectorAll('.cd-rail').length, all: /All projects/.test(document.body.innerText), win: ProjectsPage.state().inWindow, h1: document.querySelector('.cd-surface h1').textContent })`);
      ok(x.rail === 1 && x.all && !x.win && x.h1 === 'Cobble survey' && !H2.selects.length, 'F8: with no fragment the project screen has its column of projects, and no select is posted on opening it', JSON.stringify(x) + JSON.stringify(H2.selects));
      const c8 = await Q.evaluate(PROJECT_CARDS);
      ok(projectCardsOk(c8) && c8.rail === 1, 'F8: with no fragment too the project\u2019s cards are of the line\u2019s width, its own first, beside the column', JSON.stringify(c8));
      await Q.click('.cd-crumb'); await until(Q, `document.querySelector('.cd').dataset.screen === 'line'`);
      await Q.key('Escape'); await Q.pause(200);
      ok(await Q.evaluate(`!document.querySelector('.cd-marked, .cd-kb') && [...document.querySelectorAll('.cd-line .cd-card')].every((c) => getComputedStyle(c).outlineStyle === 'none')`), 'F8: with no fragment and the keys on no project, no card is outlined');
      await Q.key('ArrowRight', { shift: true }); await Q.key('ArrowRight', { shift: true });
      await Q.key('?'); await Q.evaluate(`window.dispatchEvent(new Event('blur')); true`); await Q.pause(200);
      ok(!H2.selects.length && await Q.evaluate(`!!document.querySelector('.cd-keys') && !!document.querySelector('.cd-kb')`), 'F8: with no fragment, moving the keys between cards posts no select, and a blur closes nothing', JSON.stringify(H2.selects));
      ok(quiet(Q) && asked(Q, H2).ok, 'F8: no script error, only its own files and address asked', Q.log.join(' | '));
    } finally { await Q.close(); }
  }

  // ------------------------------------------------------------------------------------------------ a card's decision page, beside the Queue
  // The channel answers the verb open as Ship of Tools does: with embed, an address of the page's own origin, the only one that
  // answers from then on (one page at a time), served in a sandbox. The framed page tells the frame it is in that it runs.
  for (const [size, beside] of [[[1280, 720], true], [[1366, 768], true], [[760, 700], false]]) {
    const how = ` at ${size.join('x')}`, H = hub(), asks = [], all = size[0] === 1280, row = (handle, more) => ({ handle, state: 'blocked', question: 'Which bed first?', summary: 'Which bed first?', status: '', status_at: '2030-03-04T08:00:00-07:00', last_seen: '2030-03-04T08:59:00-07:00', host: 'invented-host', row: handle, repo: 'Cobble survey', ...more });
    const page = (name) => ({ page: `/survey/${name}.html`, question: `Is ${name} right? Options: (a) yes; (b) no. Recommend (a).` });
    H.rows = [row('a-page', page('beds')), row('b-page', page('trays')), row('c-none'), row('d-page', page('sheets'))];
    let at = '', refuse = null, lost = '';
    const channel = (q) => {
      if (q && q.verb === 'open') { asks.push(q); if (refuse) return refuse; if (!q.embed) return [202, { ok: true }]; at = `/embed-${asks.length}/${H.rows.find((x) => x.handle === q.handle).page.split('/').pop()}`; return [200, { ok: true, url: at }]; }
      if (q && q.verb === 'reply') { H.replies = [...(H.replies || []), q]; H.rows = H.rows.filter((x) => x.handle !== q.handle); return [200, { ok: true, receipt: { request_id: q.request_id, handle: q.handle, outcome: 'sent' } }]; }
      return H.channel(q);
    };
    const pages = (u) => (u === at && u !== lost ? `<!DOCTYPE html><title>x</title><style>body{height:3000px}</style><h1>${u}</h1><script>addEventListener('keydown', (e) => parent.postMessage('key ' + e.key, '*')); let own = 'no'; try { own = parent.document ? 'reads the page around it' : 'no'; } catch (_) {} addEventListener('scroll', () => parent.postMessage('scrolled ' + (scrollY > 0), '*')); document.addEventListener('selectionchange', () => parent.postMessage('selected ' + getSelection(), '*')); parent.postMessage('shown ' + ${JSON.stringify(u.split('/').pop())} + ' ' + own, '*');</script>` : null);
    const P = await open({ dir: build, file: PAGE, size, channel, pages });
    const S = () => P.evaluate(`(() => { const TITLE = window.__title, box = (e) => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom].map(Math.round); }, pane = document.getElementById('queue-page'), d = document.getElementById('queue-drawer'), f = pane && pane.querySelector('iframe'), c = d.querySelector('.q.current'), a = document.activeElement;
      return { open: !!pane && !pane.hidden, src: f ? f.getAttribute('src') : '', frames: document.querySelectorAll('iframe').length, pane: pane ? box(pane) : null, drawer: box(d), queue: !d.hidden, current: c ? c.dataset.handle : '', keysIn: a === f && f ? 'frame' : c && c.contains(a) ? 'card' : d.contains(a) ? 'queue' : a === document.body ? 'nowhere' : 'page', said: c ? c.querySelector('.feedback').textContent : '', heard: window.__heard || [], opt: c && c.querySelector('.opt') ? document.elementFromPoint(...(([l, t, r, b]) => [(l + r) / 2, (t + b) / 2])(box(c.querySelector('.opt')))) === c.querySelector('.opt') : null, size: [innerWidth, innerHeight], title: document.title.replace(TITLE, '') }; })()`);
    const ends = (words) => until(P, `document.title === window.__title + ${JSON.stringify(words)}`, 2000), QUEUE = ' (arrows: up down right)', SHOWN = ' (arrows: up down left right)';
    const shown = (name) => until(P, `(window.__heard || []).filter((x) => x.startsWith('shown ')).at(-1) === 'shown ${name}.html no' && !document.getElementById('queue-page').hidden && document.querySelector('#queue-page iframe').getAttribute('src').endsWith('/${name}.html')`, 6000), shut = () => until(P, `document.getElementById('queue-page').hidden && !document.querySelector('iframe')`, 6000);
    const ctrl = (k) => P.key(k, { ctrl: true }), at4 = async (h) => until(P, `(document.querySelector('#queue-drawer .q.current') || { dataset: {} }).dataset.handle === '${h}'`, 4000);
    try {
      await started(P); await P.evaluate(`window.__title = document.title; window.__heard = []; addEventListener('message', (e) => __heard.push(String(e.data))); true`);
      await until(P, `document.querySelectorAll('#queue-drawer .q').length === 4`); const shutTitle = (await S()).title; await P.key('q'); await at4('a-page');
      ok(shutTitle === '' && await ends(QUEUE), 'Q: the title ends with nothing while the Queue is shut, and with (arrows: up down right) once it has the keys' + how, JSON.stringify([shutTitle, (await S()).title]));
      if (all) {
        const title = (h) => P.evaluate(`document.querySelector('#queue-drawer .q[data-handle="${h}"] .acts button:nth-child(2)').title`);
        ok((await title('a-page')) === 'Open decision page (Ctrl+\u2192)' && (await title('c-none')) === 'Make decision page', 'Q: the button of a card with a decision page names Ctrl+\u2192, and that of a card with none names no key', (await title('a-page')) + ' | ' + (await title('c-none')));
        await ctrl('ArrowLeft'); await P.pause(200); let s = await S();
        ok(!s.open && s.queue && s.current === 'a-page' && s.keysIn === 'card' && !asks.length, 'Q: with no page shown, Ctrl+\u2190 changes nothing and asks nothing', JSON.stringify(s));
      }
      await ctrl('ArrowRight'); const one = await shown('beds'); let s = await S();
      const [pl, pt, pr, pb] = s.pane || [], [dl, dt, dr, db] = s.drawer;
      ok(one && JSON.stringify(asks) === '[{"verb":"open","handle":"a-page","embed":true}]' && !P.opened.length, 'Q: Ctrl+\u2192 shows the card\u2019s decision page inside the page, by one ask, and it runs and cannot read the page around it' + how, JSON.stringify([asks, s, P.log]));
      ok(pr === size[0] && pb === size[1] && (beside ? pl === dr && pt === dt && pr - pl > 480 : pl === 0 && dl === 0 && dr === size[0] && pt === db && pb - pt > 300 && db - dt > 200), `Q: the page fills the window ${beside ? 'beside' : 'below'} the Queue, and neither covers the other` + how, JSON.stringify(s));
      ok(s.keysIn === 'card' && s.current === 'a-page' && s.opt === true, 'Q: the keys stay on the Queue\u2019s card, and its answer is in reach beside the page' + how, JSON.stringify(s));
      ok(await ends(SHOWN), 'Q: while a page is shown the title ends with (arrows: up down left right)' + how, (await S()).title);
      await ctrl('ArrowLeft'); const off = await shut(); s = await S(); ok(await ends(QUEUE), 'Q: once it is shut, with (arrows: up down right) again' + how, (await S()).title);
      ok(off && s.queue && s.current === 'a-page' && s.keysIn === 'card' && s.frames === 0, 'Q: Ctrl+\u2190 shuts it, and the keys are on the same card' + how, JSON.stringify(s));
      if (!all) continue;

      // moving along the cards while a page is shown
      await P.click('#queue-drawer .q[data-handle="a-page"] .acts button:nth-child(2)');
      ok(await shown('beds') && asks.length === 2 && asks[1].embed === true, 'Q: the card\u2019s button does the same as Ctrl+\u2192', JSON.stringify(asks));
      await ctrl('ArrowRight'); await P.pause(3300); ok(asks.length === 2 && (await S()).open, 'Q: Ctrl+\u2192 on the page already shown, and the Queue\u2019s own reads, load nothing again', JSON.stringify(asks));
      await ctrl('ArrowDown'); ok(await shown('trays') && (s = await S()).current === 'b-page' && s.keysIn === 'card' && s.frames === 1, 'Q: Ctrl+\u2193 while a page is shown moves to the next card and shows that card\u2019s page', JSON.stringify(s));
      await ctrl('ArrowUp'); ok(await shown('beds') && (await S()).current === 'a-page', 'Q: Ctrl+\u2191 shows the page of the card before', JSON.stringify(await S()));
      await ctrl('ArrowDown'); await ctrl('ArrowDown'); ok(await shut() && (s = await S()).current === 'c-none' && s.keysIn === 'card' && s.queue, 'Q: a card with no page shuts the page shown, one still on its way included', JSON.stringify(s));
      const n = asks.length; await ctrl('ArrowRight'); await ctrl('ArrowDown'); await P.pause(400); s = await S();
      ok(asks.length === n && !s.open && s.current === 'd-page', 'Q: Ctrl+\u2192 on a card with no page asks nothing, and once shut, moving on shows no page by itself', JSON.stringify(s));

      // a click into the framed page: the keys come back to the card, and the mouse still scrolls and selects there
      await ctrl('ArrowRight'); await shown('sheets'); await P.click('#queue-drawer .q[data-handle="d-page"] .reply input'); await P.type('a dr'); await P.click('#queue-page iframe'); await until(P, `document.activeElement.matches('.reply input')`, 3000); await P.type('aft'); s = await S();
      ok(s.open && s.keysIn === 'card' && await ends(SHOWN) && await P.evaluate(`document.activeElement.value`) === 'a draft', 'Q: after a click into the framed page the keys are back where they were on the card, a reply half typed included', JSON.stringify(s));
      await P.evaluate(`document.activeElement.value = ''; true`); await P.key('Escape');
      const [fl, ft] = await P.evaluate(`(({ left, top }) => [left, top])(document.querySelector('#queue-page iframe').getBoundingClientRect())`), mouse = (type, x, y, more = {}) => P.mouse({ type, x: fl + x, y: ft + y, ...more }), held = { button: 'left', buttons: 1, clickCount: 1 };
      await mouse('mousePressed', 12, 40, held); await P.pause(300); for (const x of [60, 120, 200]) { await mouse('mouseMoved', x, 40, held); await P.pause(60); } await mouse('mouseReleased', 200, 40, held);
      await mouse('mouseWheel', 100, 200, { deltaX: 0, deltaY: 300 }); await until(P, `__heard.includes('scrolled true')`, 3000); s = await S();
      const picked = s.heard.filter((x) => x.startsWith('selected ')).at(-1) || '';
      ok(picked.length > 'selected '.length + 3 && s.heard.includes('scrolled true') && s.keysIn === 'card' && s.open, 'Q: text in the framed page is selected by a drag and the page scrolls by the wheel, with the keys on the card', JSON.stringify(s));
      await ctrl('ArrowUp'); ok(await shut() && (await S()).current === 'c-none', 'Q: Ctrl+\u2191 after a click into the framed page moves along the Queue', JSON.stringify(await S()));
      await ctrl('ArrowDown'); await ctrl('ArrowRight'); await shown('sheets');
      await P.click('#queue-page-close'); const back = await shut(); s = await S(); await ctrl('ArrowUp');
      ok(back && s.keysIn === 'card' && s.current === 'd-page' && (await S()).current === 'c-none', 'Q: the close button shuts it, and the keys are back on the card and act there', JSON.stringify(s));
      await ctrl('ArrowDown'); await P.click('#queue-drawer .q[data-handle="d-page"] .reply input'); await P.type('two words'); const m = asks.length; await ctrl('ArrowRight'); await P.pause(300);
      ok(asks.length === m && !(await S()).open, 'Q: in the reply box Ctrl+\u2192 is the text\u2019s own');
      await P.key('Escape'); await ctrl('ArrowRight'); await shown('sheets'); await P.click('#queue-drawer .q[data-handle="d-page"] .reply input'); await P.key('Enter'); const gone = await shut(); s = await S();
      ok(gone && H.replies.length === 1 && H.replies[0].text === 'two words' && s.queue && s.current === 'c-none' && s.keysIn === 'card', 'Q: a reply typed beside the page is sent, and the answered card\u2019s page shuts', JSON.stringify([H.replies, s]));

      // a card that vanishes, the ways the Queue shuts, the keys going to the cards
      await ctrl('ArrowUp'); await ctrl('ArrowRight'); await shown('trays'); await P.click('#queue-page iframe'); const kept = H.rows; H.rows = H.rows.filter((x) => x.handle !== 'b-page'); const went = await shut(); s = await S();
      ok(went && s.queue && s.current === 'c-none' && s.keysIn === 'card', 'Q: a card that vanishes shuts its page, and the keys are on the next card', JSON.stringify(s));
      H.rows = kept; await until(P, `document.querySelectorAll('#queue-drawer .q').length === 3`); await ctrl('ArrowUp'); await ctrl('ArrowUp');
      for (const [what, act] of [['Q', () => P.key('q')], ['Escape', () => P.key('Escape')], ['its close button', () => P.click('#queue-close')]]) {
        await until(P, `document.getElementById('queue-drawer').hidden`, 300).then((h) => h && P.key('q')); await at4('a-page'); await ctrl('ArrowRight'); const was = await shown('beds'); await act(); s = await S();
        ok(was && !s.open && !s.queue && s.frames === 0 && s.keysIn !== 'frame' && await ends(''), `Q: shutting the Queue with ${what} shuts the page too`, JSON.stringify(s));
      }
      await P.key('q'); await at4('a-page'); await ctrl('ArrowRight'); await shown('beds'); await P.key('t'); ok(await shut() && (s = await S()).keysIn === 'page' && await P.evaluate(`!!document.querySelector('.cd-drawer.open')`), 'Q: T from the Queue opens the task list, and the page that would cover it shuts', JSON.stringify(s)); ok(await ends(''), 'Q: with the Queue open and the keys in the task list, the title ends with nothing', (await S()).title);
      await P.key('t'); await P.evaluate(`document.getElementById('queue-heading').focus(); true`); ok(await ends(QUEUE), 'Q: when the keys return to the Queue the title says so', (await S()).title);
      const hash = (h) => P.evaluate(`location.hash = '${h}'; true`);
      await hash('#projects&keys'); await P.evaluate(`document.getElementById('queue-heading').focus(); true`); await ctrl('ArrowRight'); await shown('beds'); const given = await ends(SHOWN); await hash('#projects'); const taken = await ends(''), stays = (await S()).open; await hash('#projects&keys');
      ok(given && taken && stays && await ends(SHOWN), 'Q: in the window, the title ends with nothing while the flag keys is gone, the page shown stays, and with the flag back it says the keys again', JSON.stringify([given, taken, stays, (await S()).title]));
      await hash('#projects'); await ends(''); await P.click('#queue-page iframe'); await hash('#projects&keys'); await P.pause(300); s = await S();
      ok(s.open && s.keysIn === 'card' && s.title === SHOWN, 'Q: a first click from the window\u2019s tree into the framed page leaves it shown, with the keys on the card', JSON.stringify(s));
      await ctrl('ArrowLeft'); await shut(); await P.key('Escape'); const line = await until(P, `document.querySelector('.cd').contains(document.activeElement) && !!document.querySelector('.cd-kb')`, 3000);
      ok(line && await ends(''), 'Q: when the Queue then shuts, the keys go to the cards and their cursor shows', JSON.stringify(await S()));
      await P.key('q'); await at4('a-page'); await ctrl('ArrowRight'); await shown('beds'); await hash('#projects'); await ends(''); await hash('#project=plot'); ok(await shut(), 'Q: when the window asks for another project, with the keys not in the page, the page that would cover it shuts', JSON.stringify(await S()));
      await hash('#project=plot&open&keys'); ok(await until(P, `!!document.activeElement.closest('.cd') && document.querySelector('.cd').dataset.screen === 'project'`, 4000) && await ends(''), 'Q: and the keys the window gives with that project go to the project', JSON.stringify(await S()));
      await hash('#projects'); await until(P, `document.querySelectorAll('#queue-drawer .q').length === 3`, 4000); await hash('');

      // refusals, said on the card, with nothing opened elsewhere
      await P.evaluate(`document.getElementById('queue-heading').focus(); true`);
      for (const [what, set, words] of [['the window refuses the embed', () => { refuse = [409, { ok: false, code: 'embed_unsupported', error: 'only a page served under a prefix can embed' }]; }, /^The page is not shown: this window cannot show one page inside another\.$/],
        ['the page is outside its project', () => { refuse = [403, { ok: false, code: 'page_outside', error: 'the page is outside' }]; }, /^The page is not shown: the page is outside$/],
        ['the page\u2019s file is gone', () => { refuse = null; lost = `/embed-${asks.length + 1}/beds.html`; }, /^The page is not shown: its file could not be read \(404\)\.$/]]) {
        set(); const k = asks.length; await ctrl('ArrowRight'); await until(P, `/not shown/.test((document.querySelector('#queue-drawer .q.current .feedback') || {}).textContent)`, 5000); s = await S();
        ok(words.test(s.said) && !s.open && s.keysIn !== 'page' && asks.length === k + 1 && asks[k].embed === true && !P.opened.length, `Q: where ${what}, the card says so and nothing opens elsewhere`, JSON.stringify([s, asks.slice(k)]));
      }
      lost = ''; await ctrl('ArrowRight'); ok(await shown('beds') && (await S()).said === '', 'Q: the next try shows it, and the words go', JSON.stringify(await S()));
      // in the window, the keys given back to the Queue from its tree, and then an answer: the control that had them is disabled as it is sent
      await ctrl('ArrowLeft'); await shut(); await hash('#projects'); await until(P, `document.querySelectorAll('#queue-drawer .q').length === 3`, 4000); await P.evaluate(`document.getElementById('queue-heading').focus(); true`); await hash('#projects&keys'); await ctrl('ArrowDown'); await ctrl('ArrowUp'); await ends(QUEUE);
      const first = (await S()).current; await P.key('Enter'); await until(P, `!document.querySelector('#queue-drawer .q[data-handle="${first}"]')`, 5000); await P.pause(300); s = await S(); const next = s.current; await ctrl('ArrowDown'); const moved = (await S()).current;
      ok(H.replies.length === 2 && s.keysIn === 'card' && s.title === QUEUE && next !== first && moved !== next, 'Q: in the window, after an answer the keys are on the next card and move along the Queue', JSON.stringify([H.replies, first, s, moved]));
      ok(quiet(P), 'Q: no script error', P.log.join(' | '));
    } finally { await P.close(); }
  }

  // ------------------------------------------------------------------------------------------------ the Queue alone
  // The rows: `row` and `handle` differ, one row is of another computer (its `row` is empty), two have a decision page, one is
  // gated by a tick, and one session asks nothing. `stop` holds the answers to a verb back until it is let go. The framed page
  // keeps the messages it gets and says each to the page around it.
  for (const size of [[1366, 768], [760, 800]]) {
    const how = ` at ${size.join('x')}`, [W, T] = size, narrow = W <= 920, QUEUE = ' (arrows: up down right)', SHOWN = ' (arrows: up down left right)', far = 'plot/two&co';
    const row = (handle, place, repo, question, more = {}) => ({ handle, row: place, repo, state: 'blocked', question, summary: question, status: '', status_at: '2030-03-04T08:00:00-07:00', last_seen: '2030-03-04T08:59:00-07:00', host: 'invented-host', ...more });
    const ALL = [row('beds', 'ws-1', 'Cobble survey', 'Is the map of the beds right? Options: (a) yes; (b) no. Recommend (a).', { page: '/survey/beds.html' }), row('trays', 'ws-2', 'Cobble survey', 'Which tray is first?'),
      row(far, '', 'Empty plot', 'Is the plan of the plot right? Options: (a) yes; (b) no. Recommend (a).', { page: '/survey/plan.html' }), row('gate', 'ws-4', 'Empty plot', 'Merge the sheets? Irreversible: the old sheets go. Options: (a) merge; (b) wait. Recommend (b).'),
      row('walker', 'ws-5', 'Cobble survey', '', { state: 'working', summary: 'walking the north bed' })];
    const EVERY = `beds,gate,${far},trays`;
    const start = async (mode = 'shared', hash = '', held = [], rows = ALL) => {
      const H = hub(), stops = {}, asks = [], replies = []; let at = ''; H.rows = rows; H.mode = mode;
      const stop = (verb) => { let go; const p = new Promise((ok) => { go = ok; }); stops[verb] = p; return () => { delete stops[verb]; go(); }; }, go = Object.fromEntries(held.map((v) => [v, stop(v)]));
      const channel = async (q) => {
        const v = q && q.verb; if (stops[v]) { if (v === 'reply') replies.push(q); await stops[v]; if (v === 'reply') replies.pop(); }
        if (v === 'open') { asks.push(q); at = `/embed-${asks.length}/${H.rows.find((x) => x.handle === q.handle).page.split('/').pop()}`; return [200, { ok: true, url: at }]; }
        if (v === 'reply') { replies.push(q); return [200, { ok: true, receipt: { request_id: q.request_id, handle: q.handle, outcome: 'sent' } }]; }
        return H.channel(q);
      };
      const pages = (u) => (u === at ? `<!DOCTYPE html><title>x</title><style>body{height:3000px}</style><h1>An invented page</h1><script>const got = [], say = (x) => parent.postMessage(x, '*'); addEventListener('message', (e) => { got.push(e.data); say('got ' + JSON.stringify(e.data)); }); say('shown ' + ${JSON.stringify(u.split('/').pop())});</script>` : null);
      const P = await open({ dir: build, file: PAGE + (hash ? '?a=1' + hash : ''), size, channel, pages });
      const S = () => P.evaluate(`(() => { const $ = (s) => document.querySelector(s), seen = (e) => !!e && e.getClientRects().length > 0, box = (e) => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom].map(Math.round); };
        const d = $('#queue-drawer'), pane = $('#queue-page'), room = $('#queue-room'), a = document.activeElement, q = [...d.querySelectorAll('.q')], c = d.querySelector('.q.current'), f = pane.querySelector('iframe');
        return { queue: seen(d), drawer: box(d), cards: q.filter(seen).map((x) => x.dataset.handle).join(), current: c ? c.dataset.handle : '', x: seen($('#queue-close')), bar: seen($('.cd-bar')), projects: [...document.querySelectorAll('.cd-card')].filter(seen).length, note: seen($('#cards-note')),
          sandbox: seen($('#cards-sandbox')), pane: seen(pane) ? box(pane) : null, frames: document.querySelectorAll('iframe').length, same: !!f && f.same === true, line: seen(room) ? room.textContent : '', lineAt: seen(room) ? box(room) : null, top: seen($('#queue-source')) ? $('#queue-source').textContent : '', none: seen($('#queue-empty')) ? $('#queue-empty').textContent : '',
          keys: c && c.contains(a) ? 'card' : d.contains(a) ? 'queue' : a === document.body ? 'nowhere' : a.closest('#cards-stage') ? 'layout' : a.closest('#cards-sandbox') ? 'sandbox' : 'page', kb: document.querySelectorAll('.cd-kb').length, screen: $('#cards-stage').dataset.screen || '', h1: ($('.cd-surface h1') || {}).textContent || '', tasks: !!$('.cd-drawer.open'), list: !!$('.cd-keys'),
          typed: Object.fromEntries(q.map((x) => [x.dataset.handle, x.querySelector('.reply input').value]).filter((x) => x[1])), ticked: q.filter((x) => x.querySelector('.ack input').checked).map((x) => x.dataset.handle).join(), says: Object.fromEntries(q.map((x) => [x.dataset.handle, x.querySelector('.feedback').textContent]).filter((x) => x[1])), results: Object.fromEntries(q.map((x) => [x.dataset.handle, x.querySelector('.result').textContent]).filter((x) => x[1])),
          title: document.title.replace(/ \\(arrows:.*$/, '') === document.title ? '' : document.title.slice(document.title.indexOf(' (arrows:')), heard: window.__heard || [], hash: location.hash, count: ($('.lq-n') || {}).textContent }; })()`);
      // the page once the test holds of it, or as it is when the time has gone: true, or what it is
      const met = async (test, ms = 8000) => { let f = null; for (let t = 0; t < ms; t += 50) { f = await S().catch(() => null); if (f && test(f)) return true; await P.pause(50); } return f; };
      const go2 = async (h) => { await P.evaluate(`location.hash = ${JSON.stringify(h)}; true`); };
      await until(P, `!!window.ProjectsPage && !!document.getElementById('queue-drawer')`); await P.evaluate(`window.__heard = []; window.__stopped = []; addEventListener('message', (e) => __heard.push(String(e.data))); addEventListener('keydown', (e) => __stopped.push(e.defaultPrevented)); true`);
      return { P, H, S, met, asks, replies, stop, go, hash: go2, reply: (h) => `#queue-drawer .q[data-handle="${h}"] .reply input` };
    };
    // a check that throws, as one on a page without the Queue alone may, fails and lets the next one run
    const K = async (what, run) => { let r; try { r = await run(); } catch (err) { r = String(err && err.message || err); } ok(r === true, what + how, JSON.stringify(r)); };
    const alone = (f, cards) => f.queue && !f.bar && !f.projects && !f.note && !f.sandbox && !f.x && f.drawer[0] === 0 && f.drawer[1] === 0 && f.cards === cards;
    const ctrl = (P, k) => P.key(k, { ctrl: true });
    {
      const { P, H, S, met, asks, replies, stop, hash, reply } = await start(); let width = 0, count = 0;
      try {
        await started(P); await met((f) => f.cards === '' && f.count === '4'); await P.key('q'); width = (await S()).drawer[2]; await P.key('q');
        // 1: the two heads
        await K('K1: #queue&keys shows the Queue alone, with every question', async () => { await hash('#queue&keys'); return met((f) => alone(f, EVERY)); });
        for (const [h, what, cards] of [['ws-1', 'the row of an entry', 'beds'], ['trays', 'the handle of an entry', 'trays'], [encodeURIComponent(far), 'a handle that is percent-encoded, of a session of another computer', far], ['', 'nothing, which is #queue and never the entry whose row is empty', EVERY]])
          await K(`K1: #queue=${h}&keys, ${what}: its question alone`.replace(h ? '' : ': its question alone', h ? '' : ''), async () => { await hash(`#queue=${h}&keys`); return met((f) => alone(f, cards)); });
        await K('K1: a flag the page does not know is ignored after #queue=ws-1', async () => { await hash('#queue=ws-1&later&keys'); return met((f) => alone(f, 'beds') && f.keys === 'card'); });
        await K('K1: a session that cannot be decoded is a fragment the page does not know: the page as it is with none', async () => { const was = await met((f) => alone(f, 'beds'), 500); await hash('#queue=%E0%A4%A&keys'); const is = await met((f) => f.bar && f.note && f.projects > 0 && !f.queue); return was === true && is === true && !(await P.evaluate(`ProjectsPage.state().inWindow`)) || [was, is]; });
        // 2: what is on the page
        await K('K2: the cards stand in a column at the left, as wide as the drawer and as high as the page, with no bar, no project card and no note', async () => { await hash('#queue=ws-1&keys'); return met((f) => alone(f, 'beds') && f.drawer[2] === width && width < W && f.drawer[3] === T); });
        await K('K2: beside them one line names Ctrl+\u2192 while the current card has a page and none is shown, and none where it has no page', async () => { const a = await met((f) => /Ctrl\+\u2192/.test(f.line) && f.lineAt[0] === width && f.lineAt[2] === W); await hash('#queue=ws-2&keys'); const b = await met((f) => alone(f, 'trays') && f.line === ''); return a === true && b === true || [a, b]; });
        await K(`K2: with a page shown it fills the room ${narrow ? 'below the cards' : 'beside the cards'}, and the line is gone`, async () => { await hash('#queue=ws-1&keys'); await met((f) => alone(f, 'beds')); await ctrl(P, 'ArrowRight'); return met((f) => f.queue && !f.bar && f.frames === 1 && f.line === '' && !!f.pane && f.pane[2] === W && f.pane[3] === T && (narrow ? f.pane[0] === 0 && f.drawer[2] === W && f.pane[1] === f.drawer[3] && f.drawer[3] > 200 : f.pane[0] === width && f.pane[1] === 0)); });
        // 5: from one session to every one, with a page shown
        await K('K5: from #queue=ws-1 to #queue the card stays current, and its page stays, not loaded again', async () => { await met((f) => f.heard.includes('shown beds.html')); await P.evaluate(`document.querySelector('#queue-page iframe').same = true`); const n = asks.length; await hash('#queue&keys'); const a = await met((f) => f.cards === EVERY && f.current === 'beds' && f.keys === 'card' && f.same && f.title === SHOWN); await P.pause(3300); const f = await S(); return a === true && f.same && asks.length === n && f.heard.filter((x) => x.startsWith('shown ')).length === 1 || [a, asks, f]; });
        await K('K5: any other head shuts it, and #queue again shows none', async () => { const was = (await S()).frames; await hash('#projects&keys'); const a = await met((f) => f.bar && !f.pane && !f.frames && !f.queue); await hash('#queue&keys'); const b = await met((f) => alone(f, EVERY) && !f.pane && !f.frames); return was === 1 && a === true && b === true || [was, a, b]; });
        // 4: what does not close it
        await K('K4: Q and Escape leave it as it is, and no close button is drawn', async () => { const a = await met((f) => alone(f, EVERY) && f.keys === 'card'), was = JSON.stringify(await S()); await P.key('q'); await P.key('Escape'); await P.pause(200); const is = JSON.stringify(await S()); return a === true && is === was || [a, was, is]; });
        await K('K4: T, N and ? do nothing in the layout under it', async () => { for (const k of ['t', 'n', '?']) await P.key(k); await P.pause(200); const f = await S(); return alone(f, EVERY) && f.keys === 'card' && !f.tasks && !f.list || f; });
        await K('K4: Escape shuts a page shown, from the card and from the reply box, whose words stay, and nothing else', async () => { await ctrl(P, 'ArrowRight'); const a = await met((f) => f.frames === 1); await P.key('Escape'); const b = await met((f) => !f.pane && !f.frames && alone(f, EVERY) && f.keys === 'card'); await ctrl(P, 'ArrowRight'); const c = await met((f) => f.frames === 1); await P.click(reply('beds')); await P.type('not yet'); await P.key('Escape'); const d = await met((f) => !f.pane && alone(f, EVERY) && f.typed.beds === 'not yet' && f.keys === 'card'); return [a, b, c, d].every((x) => x === true) || [a, b, c, d]; });
        // 9: the keys
        await K('K9: with keys the first card has them and is current, and the layout under it takes none', async () => { await hash('#projects&keys'); const a = await met((f) => f.kb === 1 && f.keys === 'layout'); await hash('#queue&keys'); const b = await met((f) => alone(f, EVERY) && f.current === 'beds' && f.keys === 'card' && f.kb === 0 && f.title === QUEUE); return a === true && b === true || [a, b]; });
        await K('K9: without keys the Queue lets them go, and with them again the card that was current has them', async () => { await ctrl(P, 'ArrowDown'); const a = await met((f) => f.current === 'gate' && f.keys === 'card'); await hash('#queue'); const b = await met((f) => alone(f, EVERY) && f.keys === 'nowhere' && f.title === '' && f.current === 'gate'); await P.pause(3300); const c = await met((f) => f.keys === 'nowhere' && f.kb === 0, 500); await hash('#queue&keys'); const d = await met((f) => f.current === 'gate' && f.keys === 'card' && f.title === QUEUE); return [a, b, c, d].every((x) => x === true) || [a, b, c, d]; });
        await K('K9: Ctrl+q pressed in the page is left to the window: nothing takes it and nothing changes', async () => { const was = JSON.stringify(await S()); await P.evaluate(`__stopped.length = 0`); await ctrl(P, 'q'); await P.pause(200); const is = JSON.stringify(await S()), s = await P.evaluate('__stopped'); return alone(JSON.parse(was), EVERY) && was === is && s.join() === 'false' || [was, is, s]; });
        // 6: what is typed, ticked and on its way stays
        await K('K6: words typed in a reply stay when the drawer\u2019s scope changes: a project is opened and left', async () => { await hash('#projects'); await met((f) => f.bar); if (!(await S()).queue) await P.key('q'); await P.click(reply('trays')); await P.type('the red one'); await hash('#project=plot&open'); const a = await met((f) => f.screen === 'project' && f.cards === `gate,${far}` && f.count === '2'); await hash('#projects'); const b = await met((f) => f.cards === EVERY && f.typed.trays === 'the red one'); return a === true && b === true || [a, b]; });
        await K('K6: and through every change of head, in both directions, with a tick', async () => { await hash('#queue=ws-4&keys'); const a = await met((f) => alone(f, 'gate')); await P.click('#queue-drawer .q[data-handle="gate"] .ack input'); for (const h of ['#queue=ws-2&keys', '#queue&keys', '#projects&keys', '#sandbox', '#queue=ws-1', '#project=cobble&open', '#queue=ws-5&keys']) { await hash(h); await P.pause(250); } await hash('#queue=ws-2&keys'); const b = await met((f) => alone(f, 'trays') && f.typed.trays === 'the red one'); await hash('#queue&keys'); const c = await met((f) => alone(f, EVERY) && f.typed.trays === 'the red one' && f.typed.beds === 'not yet' && f.ticked === 'gate'); return [a, b, c].every((x) => x === true) || [a, b, c]; });
        await K('K6: words being typed go on where they were from #queue=ws-2 to #queue', async () => { await hash('#queue=ws-2&keys'); await met((f) => alone(f, 'trays')); await P.click(reply('trays')); await P.key('ArrowLeft'); const at = () => P.evaluate(`[document.activeElement.value, document.activeElement.selectionStart].join()`), was = await at(); await hash('#queue&keys'); const a = await met((f) => alone(f, EVERY) && f.current === 'trays' && f.keys === 'card'), is = await at(); return a === true && was === is && /^the red one,/.test(is) || [a, was, is]; });
        await K('K6: an answer on its way stays so through the heads, is sent once, and its card goes when it is taken', async () => { const free = stop('reply'); await hash('#queue=ws-4&keys'); const z = await met((f) => alone(f, 'gate')); if (z !== true) { free(); return z; } await P.click(reply('gate')); await P.type('after lunch'); await P.key('Enter'); const a = await met((f) => /^Sending/.test(f.says.gate || '')); await hash('#queue=ws-1&keys'); const b = await met((f) => alone(f, 'beds')); await hash('#queue&keys'); const c = await met((f) => alone(f, EVERY) && /^Sending/.test(f.says.gate || '') && f.typed.gate === 'after lunch'), off = await P.evaluate(`document.querySelector(${JSON.stringify(reply('gate'))}).disabled`); await hash('#queue=ws-1&keys'); free(); await P.pause(300); await hash('#queue&keys'); const d = await met((f) => alone(f, `beds,${far},trays`)); H.rows = ALL.filter((x) => x.handle !== 'gate'); return [a, b, c, d].every((x) => x === true) && off && replies.length === 1 && replies[0].text === 'after lunch' || [a, b, c, d, off, replies]; });
        // 7: the words, with 3 waiting, 1 and none
        H.rows = ALL.filter((x) => x.handle !== 'gate');
        const words = async (h, test) => { await hash(h); return met((f) => f.queue && !f.bar && test(f)); };
        await K('K7: one session\u2019s head with nothing there says so, and how many questions wait in other sessions, as many as the count of the Queue', async () => { await hash('#projects'); await met((f) => f.bar && f.count === '3'); count = +(await S()).count; return await words('#queue=ws-5', (f) => f.none === `Nothing waits on you in this session. ${count} questions wait in other sessions: Ctrl+q shows them.` && f.top === '' && f.cards === ''); });
        await K('K7: with a question there, the line at the top says how many wait in other sessions', () => words('#queue=ws-1', (f) => f.cards === 'beds' && / 2 questions wait in other sessions: Ctrl\+q shows them\.$/.test(f.top) && f.none === ''));
        await K('K7: with every session\u2019s questions shown it says nothing of other sessions', () => words('#queue', (f) => f.cards === `beds,${far},trays` && !/other session/.test(f.top + f.none) && f.top !== ''));
        await K('K7: with one question elsewhere the words are those for one', async () => { H.rows = [ALL[0], ALL[4]]; const a = await words('#queue=walker', (f) => f.none === 'Nothing waits on you in this session. 1 question waits in another session: Ctrl+q shows it.'); H.rows = [ALL[0], ALL[1], ALL[4]]; const b = await words('#queue=ws-1', (f) => / 1 question waits in another session: Ctrl\+q shows it\.$/.test(f.top)); return a === true && b === true || [a, b]; });
        await K('K7: with none anywhere: Nothing waits on you, and with keys the Queue still has them, and gives them to the next question', async () => { H.rows = [ALL[4]]; const a = await words('#queue=ws-5&keys', (f) => f.none === 'Nothing waits on you.' && f.top === '' && f.keys === 'queue'), b = await words('#queue&keys', (f) => f.none === 'Nothing waits on you.' && f.top === ''); H.rows = ALL; const c = await met((f) => f.cards.startsWith('beds') && f.current === 'beds' && f.keys === 'card' && f.none === ''); return [a, b, c].every((x) => x === true) || [a, b, c]; });
        // 8: it asks at once
        await K('K8: coming to one of the heads asks for the questions at once, not at the next of the reads every 3 s', async () => { const n = () => H.posts.filter((x) => x && x.verb === 'states').length, late = []; for (const h of ['#projects', '#queue=ws-1', '#queue']) { const a = n(); for (let t = 0; t < 5000 && n() === a; t += 20) await P.pause(20); await P.pause(300); const b = n();   // that ask is answered by now, and the next is 2.7 s away
          await hash(h); let t = 0; for (; t < 1500 && n() === b; t += 20) await P.pause(20); late.push(n() > b); } return late.join() === 'false,true,true' || late; });
        // 3: another head brings back what was there
        await K('K3: back to a project\u2019s own screen: as it was, the words of an open form too, the drawer shut', async () => { await hash('#project=cobble&open&keys'); await met((f) => f.h1 === 'Cobble survey'); if ((await S()).queue) { await P.evaluate(`document.getElementById('queue-close').click()`); } await P.click('[data-act^="goal.add"]'); await P.click('[data-in^="goal.add"][data-in$=":title"]'); await P.type('Chart the ridge'); await hash('#queue=ws-2&keys'); const a = await met((f) => alone(f, 'trays') && f.keys === 'card'); await hash('#project=cobble&open&keys'); const b = await met((f) => f.bar && f.note && !f.queue && f.screen === 'project' && f.h1 === 'Cobble survey' && f.keys === 'layout'), t = await P.evaluate(`(document.querySelector('.cd [data-in^="goal.add"][data-in$=":title"]') || {}).value`); return a === true && b === true && t === 'Chart the ridge' || [a, b, t]; });
        await K('K3: back to the line: where it was scrolled to, though the record changed meanwhile, with the drawer open and the keys in it as before', async () => { await hash('#project=plot&keys'); await met((f) => f.screen === 'line'); await P.key('q'); const sc = `document.querySelector('.cd-scroll')`; await P.evaluate(`${sc}.scrollTop = 60; true`); await P.pause(200); const was = await P.evaluate(`${sc}.scrollTop`), mark = `(document.querySelector('.cd-marked') || { dataset: {} }).dataset.pid`; const z = await met((f) => f.queue && f.keys === 'card' && f.x); await hash('#queue=ws-1&keys'); const a = await met((f) => alone(f, 'beds')); H.other([{ kind: 'task', id: 'k3', field: 'node', expected: null, value: 'cobble' }, { kind: 'task', id: 'k3', field: 'title', expected: null, value: 'Rinse the sieve' }, { kind: 'task', id: 'k3', field: 'state', expected: null, value: 'open' }]); await P.pause(1500); await hash('#project=plot&keys'); const b = await met((f) => f.bar && f.queue && f.x && f.cards === EVERY && f.keys === 'card' && f.drawer[1] > 0 && f.projects === 2), is = await P.evaluate(`[${sc}.scrollTop, ${mark}, document.querySelector('.cd-line').innerText.includes('Rinse the sieve')].join()`); await P.key('q'); return [z, a, b].every((x) => x === true) && is === `${was},plot,true` && was > 0 || [z, a, b, was, is]; });
        await K('K3: back to #others, where the person had scrolled up: the line stays where they left it', async () => { const sc = `document.querySelector('.cd-scroll')`; await hash('#others'); const z = await until(P, `${sc}.scrollTop > 0`, 5000); await P.evaluate(`${sc}.scrollTop = 0; true`); await hash('#queue'); const a = await met((f) => alone(f, EVERY)); await hash('#others'); const b = await met((f) => f.bar && f.screen === 'line'); await P.pause(300); const at = await P.evaluate(`${sc}.scrollTop`); return z && a === true && b === true && at === 0 || [z, a, b, at]; });
        await K('K3: back to the Sandbox page, with the keys on its row', async () => { await hash('#sandbox&keys'); const z = await met((f) => f.sandbox); await hash('#queue&keys'); const a = await met((f) => alone(f, EVERY)); await hash('#sandbox&keys'); const b = await met((f) => f.sandbox && f.note && !f.queue && !f.bar && f.projects === 1); await hash('#projects&keys'); const c = await met((f) => f.bar && f.projects === 2 && f.keys === 'layout'); return [z, a, b, c].every((x) => x === true) || [z, a, b, c]; });
        // 10: the keys that scroll the page shown
        const LINES = [['ArrowDown', 'line', 1], ['ArrowUp', 'line', -1], ['PageDown', 'page', 1], ['PageUp', 'page', -1]];
        for (const [where, h] of [['with the Queue alone', '#queue&keys'], ['in the drawer of the Projects view', '#projects&keys']]) {
          await K(`K10: ${where}, Up, Down, PageUp and PageDown scroll the page shown: its frame gets one message a press, repeats included, and the key does nothing else`, async () => {
            await hash(h); await met((f) => (h.startsWith('#queue') ? !f.bar : f.bar)); if (!(await S()).queue) await P.key('q'); await ctrl(P, 'ArrowUp'); await ctrl(P, 'ArrowUp'); await ctrl(P, 'ArrowUp'); await ctrl(P, 'ArrowRight'); const a = await met((f) => f.frames === 1 && f.current === 'beds' && f.heard.at(-1) === 'shown beds.html');
            const body = () => P.evaluate(`document.getElementById('queue-body').scrollTop`), s0 = await body(); await P.evaluate(`__heard.length = 0; __stopped.length = 0; true`);
            for (const [k] of LINES) await P.key(k); for (let i = 0; i < 2; i++) await P.key('ArrowDown', { repeat: true });
            const want = [...LINES, LINES[0], LINES[0]].map(([, by, dir]) => 'got ' + JSON.stringify({ type: 'sot-scroll', by, dir })), b = await met((f) => JSON.stringify(f.heard) === JSON.stringify(want), 3000), s = await P.evaluate('__stopped');
            return a === true && b === true && s.length === 6 && s.every(Boolean) && (await body()) === s0 || [a, b, s, s0, await body()]; });
          await K(`K10: ${where}, the same from the reply box, whose caret stays; with a modifier held, and with no page shown, they are not sent and are left alone`, async () => {
            await P.click(reply('beds')); await P.key('ArrowLeft'); const at = () => P.evaluate(`document.activeElement.selectionStart`), c0 = await at(); await P.evaluate(`__heard.length = 0; __stopped.length = 0; true`);
            for (const k of ['ArrowUp', 'PageDown']) await P.key(k); const a = await met((f) => f.heard.join() === ['got {"type":"sot-scroll","by":"line","dir":-1}', 'got {"type":"sot-scroll","by":"page","dir":1}'].join(), 3000), c1 = await at();
            await P.evaluate(`__heard.length = 0; true`); for (const m of ['shift', 'alt', 'ctrl', 'meta']) await P.key('PageDown', { [m]: true }); await P.key('Escape'); await ctrl(P, 'ArrowLeft'); const b = await met((f) => !f.frames); await P.evaluate(`document.querySelector('#queue-drawer .q.current button').focus(); __stopped.length = 0; true`);
            await P.key('ArrowDown'); await P.pause(200); const s = await P.evaluate('__stopped'), f = await S(); return a === true && b === true && c0 === c1 && !f.heard.length && s.join() === 'false' && !f.frames || [a, b, c0, c1, s, f]; });
          if (!h.startsWith('#queue')) await P.key('q');
        }
        // 1: the address is the window's, and none of this is an act
        await K('K1: through all of it the page never changed its address, and posted no select and no change', async () => { const bad = []; for (const h of ['#queue=ws-1&keys', '#queue&keys', '#queue=%E0%A4%A']) { await hash(h); await P.pause(300); if ((await S()).hash !== h) bad.push(h); } await hash('#queue'); const a = await met((f) => alone(f, EVERY)); return a === true && !bad.length && !H.changes.length && !H.selects.length && quiet(P) || [a, bad, H.changes, H.selects, P.log]; });
      } finally { await P.close(); }
    }
    // 8: with no workspace joined, and before anything has answered
    {
      const { P, H, met, S } = await start('not_joined', '#queue&keys');
      try { await K('K8: with no workspace joined, opened with #queue&keys: every question, with the keys, and a page is shown', async () => { const a = await met((f) => alone(f, EVERY) && f.keys === 'card'); await ctrl(P, 'ArrowRight'); const b = await met((f) => f.heard.at(-1) === 'shown beds.html' && f.frames === 1); return a === true && b === true && H.reads > 0 && quiet(P) || [a, b, H.reads, await S(), P.log]; }); } finally { await P.close(); }
    }
    {
      const { P, met, go, hash } = await start('shared', '#queue=ws-1&keys', ['states', 'shared.read']);
      try {
        const asking = (f) => alone(f, '') && /^Asking Ship of Tools/.test(f.none) && !/othing waits/.test(f.top + f.none);
        await K('K8: before the first answer it says that it is asking Ship of Tools, and not that nothing waits, for one session and for all', async () => { const a = await met(asking); await hash('#queue&keys'); const b = await met(asking); return a === true && b === true || [a, b]; });
        await K('K8: the questions are there before the first read of the record has answered', async () => { go.states(); const a = await met((f) => alone(f, EVERY) && f.current === 'beds' && f.keys === 'card'); return a === true && !(await P.evaluate(`ProjectsPage.state().drawn`)) || a; });
        await K('K8: and once it has, the Queue stays as it is, and another head shows the projects', async () => { go['shared.read'](); const z = await until(P, `ProjectsPage.state().drawn`), a = await met((f) => alone(f, EVERY) && f.keys === 'card'); await hash('#projects&keys'); const b = await met((f) => f.bar && f.projects === 2 && !f.queue && f.keys === 'layout'); return z && a === true && b === true && quiet(P) || [z, a, b, P.log]; });
      } finally { go.states(); go['shared.read'](); await P.close(); }
    }
    // 11: keys that were not meant for the Queue. Three questions, each with (a) yes and (b) no; each check has a page of its own
    {
      const THREE = ['ash', 'birch', 'cedar'].map((h, i) => row(h, 'ws-' + (i + 1), 'Cobble survey', `Is the ${h} bed right? Options: (a) yes; (b) no. Recommend (a).`)), NAMES = 'ash,birch,cedar', GONE = 'The question you were answering is gone: press Ctrl+\u2191 or Ctrl+\u2193 to go on.';
      const stray = (what, hash, run) => K('K11: ' + what, async () => { const X = await start('shared', hash, [], THREE); try {
        const keys = async (...ks) => { for (const k of ks) { await X.P.key(k); await X.P.pause(20); } }, sent = async () => { await X.P.pause(500); return X.replies.map((q) => q.handle + ' ' + q.text).join(); };
        // the caret in the reply of the first card, words typed there, the card gone meanwhile, and the keys on the next
        const goes = async () => { await X.P.click(X.reply('ash')); await keys(...'use the'); X.H.rows = THREE.slice(1); return X.met((f) => f.cards === 'birch,cedar' && f.current === 'birch' && f.keys === 'card'); };
        return await run({ ...X, keys, sent, goes, card: (h) => X.met((f) => f.current === h && f.keys === 'card') }); } finally { await X.P.close(); } });
      await stray('Enter, Tab and Enter, Space, and d right after #queue=<session> opened send nothing, and nothing after #queue opened over it', '#projects&keys', async ({ hash, card, keys, sent, met }) => { const out = [];
        for (const ks of [['Enter'], ['Tab', 'Enter'], [' '], ['d']]) { await hash('#queue=ws-1&keys'); const a = await card('ash'); await keys(...ks); const n = await sent(); await hash('#queue&keys'); await met((f) => f.cards === NAMES); await keys(...ks); out.push([ks.join(), a === true && !n && !(await sent())]); await hash('#projects&keys'); await met((f) => f.bar); }
        return out.every((x) => x[1]) || out; });
      await stray('the same in the drawer of the Projects view, after Q, and in a page that was opened on #queue&keys', '#queue&keys', async ({ hash, card, keys, sent, met, P }) => { const a = await card('ash'); await keys('Enter', 'd', 'Tab', 'Enter'); const n = await sent(); await hash('#projects&keys'); await met((f) => f.bar && f.keys === 'layout'); await P.key('q'); const b = await card('ash'); await keys('Enter', 'd', 'Tab', 'Enter'); const m = await sent(); return a === true && b === true && !n && !m || [a, b, n, m]; });
      await stray('Enter after 1.1 s with no key answers, once; a key pressed before that starts the second again', '#queue&keys', async ({ card, keys, sent, P }) => { await card('ash'); for (let i = 0; i < 3; i++) { await keys('Enter'); await P.pause(600); } await keys('x', 'Enter'); const n = await sent(); await P.pause(700); await keys('Enter'); const m = await sent(); return !n && m === 'ash (a) yes' || [n, m]; });
      await stray('Ctrl+Down moves to the next card, where Enter answers at once', '#queue&keys', async ({ card, keys, sent, P }) => { await card('ash'); await keys('Enter'); await P.key('ArrowDown', { ctrl: true }); await keys('Enter'); const n = await sent(); return n === 'birch (a) yes' || n; });
      await stray('Ctrl+V does not end the second, and a click answers at once', '#queue&keys', async ({ card, keys, sent, P }) => { await card('ash'); await P.key('v', { ctrl: true }); await keys('Enter', 'd'); const n = await sent(); await P.key('v', { ctrl: true }); await keys('Enter'); await P.click('#queue-drawer .q[data-handle="ash"] .opt:nth-child(2)'); const m = await sent(); return !n && m === 'ash (b) no' || [n, m]; });
      await stray('a half typed reply is not sent by Enter after the Queue is opened again; letters go in, and Enter sends it a second after the last', '#queue=ws-1&keys', async ({ hash, card, keys, sent, met, reply, P }) => { await card('ash'); await P.click(reply('ash')); await P.type('do not merge unl'); await hash('#projects&keys'); await met((f) => f.bar); await hash('#queue=ws-1&keys'); const a = await card('ash'); await keys('Enter', 'e', 's', 's', ' ', 'd', 'r', 'y', 'Enter'); const n = await sent(), f = await met((x) => x.typed.ash === 'do not merge unless dry', 1000); await P.pause(700); await keys('Enter'); const m = await sent(); return a === true && !n && f === true && m === 'ash do not merge unless dry' || [a, n, f, m]; });
      await stray('the page loaded again while a reply is typed: the rest of the typing sends nothing', '#queue&keys', async ({ card, keys, sent, reply, P }) => { await card('ash'); await P.click(reply('ash')); await keys(...'add the '); await P.evaluate('window.__old = 1; setTimeout(() => location.reload(), 0); true'); await until(P, `!window.__old && !!document.querySelector('#queue-drawer .q.current') && document.querySelector('#queue-drawer .q.current').contains(document.activeElement)`); await keys(...'dead reeds and a pad'); await keys('Enter'); const n = await sent(), f = await card('ash'); return !n && f === true || [n, f]; });
      for (const wait of [0, 1500]) await stray(`the card goes while its reply is typed: what is typed on${wait ? ', 1.5 s later,' : ''} answers and dismisses nothing, and the next card says why`, '#queue&keys', async ({ goes, keys, sent, S, P }) => { const a = await goes(); await P.pause(wait); await keys(...'dry bed and a 2'); await keys('Tab', 'Enter'); await P.pause(wait); await keys('d', 'Enter'); const n = await sent(), f = await S(); return a === true && !n && f.cards === 'birch,cedar' && f.keys === 'card' && JSON.stringify(f.results) === JSON.stringify({ birch: GONE }) || [a, n, f]; });
      await stray('the same in the drawer: Q, T, N and ? of what is typed on neither close the Queue nor reach the layout', '#projects&keys', async ({ goes, card, keys, sent, S, P }) => { await P.key('q'); await card('ash'); const a = await goes(); await P.pause(1500); await keys(...'quit t n?d', 'Enter'); const n = await sent(), f = await S(); return a === true && !n && f.queue && f.cards === 'birch,cedar' && f.keys === 'card' && !f.tasks && !f.list && f.results.birch === GONE || [a, n, f]; });
      await stray('after a card went under its reply, Ctrl+V changes nothing, and a click answers at once', '#queue&keys', async ({ goes, keys, sent, S, P }) => { const a = await goes(); await P.key('v', { ctrl: true }); await P.pause(1200); await keys('d', 'Enter'); const n = await sent(); await P.click('#queue-drawer .q[data-handle="birch"] .opt:nth-child(2)'); const m = await sent(), f = await S(); return a === true && !n && m === 'birch (b) no' && !Object.values(f.results).includes(GONE) || [a, n, m, f]; });
      for (const [what, press, text] of [['Ctrl+Down', (P) => P.key('ArrowDown', { ctrl: true }), 'cedar (a) yes'], ['Escape', (P) => P.key('Escape'), 'birch (a) yes']]) await stray(`after a card went under its reply, ${what} takes the words off the card and Enter answers at once`, '#queue&keys', async ({ goes, keys, sent, S, P }) => { const a = await goes(); await P.pause(1200); await keys('Enter'); const n = await sent(), f = await S(); await press(P); await keys('Enter'); const g = await S(), m = await sent(); return a === true && !n && f.results.birch === GONE && !Object.values(g.results).includes(GONE) && m === text || [a, n, f.results, g.results, m]; });
      await stray('a held Enter answers one question and no more, and a held Space, Enter or d none', '#queue&keys', async ({ card, sent, P }) => { await card('ash'); await P.pause(1100); await P.key('Enter'); for (let i = 0; i < 25; i++) await P.key('Enter', { repeat: true }); const n = await sent(); await P.pause(1100); await P.key('ArrowDown', { ctrl: true }); for (const k of ['Enter', ' ', 'd']) for (let i = 0; i < 3; i++) await P.key(k, { repeat: true }); const m = await sent(); return n === 'ash (a) yes' && m === n || [n, m]; });
      await stray('after a typed reply is sent, the keys that follow answer nothing on the next card, which says nothing of a question gone', '#queue&keys', async ({ card, keys, sent, S, reply, P }) => { await card('ash'); await P.click(reply('ash')); await P.type('yes'); await P.key('Enter'); const a = await card('birch'); await keys('Enter', 'd', 'Tab', 'Enter'); const n = await sent(), f = await S(); return a === true && n === 'ash yes' && f.current === 'birch' && !Object.values(f.results).includes(GONE) || [a, n, f]; });
    }
  }

  // ------------------------------------------------------------------------------------------------ the hub's own order of the projects
  {
    const H = hub({ tree: true }); H.top = ['plot', 'cobble']; H.others = ['sieve']; H.treeRevision = 5;
    const told = (q) => { const r = H.channel(q); return H.more && q && q.verb === 'shared.projects' && r[1].nodes ? [r[0], H.more(r[1])] : r; };
    const P = await open({ dir: build, file: PAGE, size: [1280, 720], channel: told }), how = ' at 1280x720';
    const order = async () => (await names(P)).join();
    const bump = (n) => H.other([{ kind: 'task', id: 'g' + n, field: 'node', expected: null, value: 'cobble' }, { kind: 'task', id: 'g' + n, field: 'title', expected: null, value: 'Check bed ' + n }, { kind: 'task', id: 'g' + n, field: 'state', expected: null, value: 'open' }]);
    const asks = () => H.projectsAsked.length, wait = async (test, ms = 8000) => { for (let t = 0; t < ms; t += 50) { if (await test()) return true; await P.pause(50); } return false; };
    try {
      ok(await started(P) && await wait(async () => (await order()) === 'Empty plot,Cobble survey'), 'G: over a hub with the verb, the line of cards is in the hub\u2019s order, which differs from the view\u2019s own (Cobble survey, Empty plot)' + how, await order());
      ok(asks() === 1 && H.projectsAsked[0] === undefined, 'G: the verb was asked once, with no `after` the first time', JSON.stringify(H.projectsAsked.map((x) => x ?? 'none')));
      const view = await P.evaluate(`ProjectsPage.view().projects.main.join()`);
      ok(view === 'plot,cobble', 'G: the view\u2019s main projects are the hub\u2019s, in its order', view);
      // a change of the record: asked again with the revision held; the hub says unchanged and the order is kept
      H.top = ['cobble', 'plot']; bump(1);
      ok(await wait(async () => asks() === 2 && (await P.evaluate(`document.body.innerText.includes('Check bed 1')`))) && H.projectsAsked[1] === 5, 'G: after a change of the record the verb is asked again, with `after` the revision of the answer held', JSON.stringify(H.projectsAsked));
      ok((await order()) === 'Empty plot,Cobble survey', 'G: an `unchanged` answer keeps the order held', await order());
      // a new revision at the hub: a full answer replaces it
      H.treeRevision = 6; bump(2);
      ok(await wait(async () => (await order()) === 'Cobble survey,Empty plot') && asks() === 3 && H.projectsAsked[2] === 5, 'G: a full answer replaces the order held', JSON.stringify(H.projectsAsked) + await order());
      // not joined: nothing is kept, the view works its own order out (the same here), and the next revision asks again with no `after`
      H.top = ['plot', 'cobble']; H.treeRevision = 7; H.treeFail = true; bump(3);
      ok(await wait(async () => asks() === 4 && (await order()) === 'Cobble survey,Empty plot'), 'G: an answer of not joined keeps nothing: the line is in the view\u2019s own order', JSON.stringify(H.projectsAsked) + await order());
      H.treeFail = false; bump(4);
      ok(await wait(async () => asks() === 5 && (await order()) === 'Empty plot,Cobble survey') && H.projectsAsked[4] === undefined, 'G: the next revision asks again with no `after`, and the hub\u2019s order is back', JSON.stringify(H.projectsAsked) + await order());
      // busy: the order held stays, and the next read asks again with no new revision
      H.treeRevision = 8; H.top = ['cobble', 'plot']; H.treeBusy = 2; bump(5);
      ok(await wait(async () => asks() === 6) && (await order()) === 'Empty plot,Cobble survey', 'G: a busy answer (503) leaves the order held as it was', JSON.stringify(H.projectsAsked) + await order());
      ok(await wait(async () => asks() >= 8 && (await order()) === 'Cobble survey,Empty plot') && H.projectsAsked[7] === 7, 'G: and the verb is asked again at the next reads, with no new revision of the record, until it is answered', JSON.stringify(H.projectsAsked) + await order());
      // members of the answer the page does not know: a goals list on each node, and one beside top
      const words = () => P.evaluate(`document.querySelector('.cd-line').innerText`), before = await words(), nAsks = asks(); let given = 0;
      H.more = (a) => { given++; return { ...a, focus: { node: 'plot' }, nodes: Object.fromEntries(Object.entries(a.nodes).map(([id, x]) => [id, { ...x, goals: [{ id: 'g1', title: 'UNKNOWN GOAL' }] }])) }; };
      H.treeRevision = 9; bump(1);
      ok(await wait(async () => asks() > nAsks && given === 1) && (await wait(async () => (await words()) === before)) && (await order()) === 'Cobble survey,Empty plot' && !/UNKNOWN/.test(await P.evaluate('document.body.innerText')), 'G: a goals list on each node and a new member beside top, which the page does not know, change nothing it shows', JSON.stringify([given, await words(), before]));
      ok(quiet(P) && asked(P, H).ok && !(await P.evaluate(`!document.getElementById('cards-said').hidden || !!document.querySelector('.cd-refusal')`)), 'G: no script error, only its own files and address asked, and the person was shown no error' + how, P.log.join(' | ') + JSON.stringify(asked(P, H)));
    } finally { await P.close(); }
    // a hub that does not have the verb
    const H2 = hub(), Q = await open({ dir: build, file: PAGE, size: [1280, 720], channel: H2.channel });
    try {
      ok(await started(Q) && (await names(Q)).join() === 'Cobble survey,Empty plot', 'G: over a hub without the verb the line is in the view\u2019s own order' + how, (await names(Q)).join());
      H2.other([{ kind: 'task', id: 'g1', field: 'node', expected: null, value: 'cobble' }, { kind: 'task', id: 'g1', field: 'title', expected: null, value: 'Check bed 1' }, { kind: 'task', id: 'g1', field: 'state', expected: null, value: 'open' }]);
      ok(await until(Q, `document.body.innerText.includes('Check bed 1')`, 8000), 'G: the record goes on being read and drawn');
      await Q.pause(1500);
      const noError = await Q.evaluate(`document.getElementById('cards-said').hidden && !document.querySelector('.cd-refusal') && !/unknown|bad_request|shared\\.projects/.test(document.body.innerText)`);
      ok(H2.projectsAsked.length === 1 && noError, 'G: the verb was asked exactly once, even after a new revision, and the person was shown no error', JSON.stringify(H2.projectsAsked));
      ok(quiet(Q) && asked(Q, H2).ok, 'G: no script error, only its own files and address asked', Q.log.join(' | ') + JSON.stringify(asked(Q, H2)));
    } finally { await Q.close(); }
  }

  // ------------------------------------------------------------------------------------------------ a narrow window
  {
    const H = hub(), add = (kind, id, fields) => H.other(Object.entries(fields).map(([field, value]) => ({ kind, id, field, expected: null, value })));
    const LONG = '/home/u/storage/survey/2030/north_bank/imaging/second_season/sheets_as_scanned/uncorrected';
    add('task', 'n1', { node: 'cobble', title: 'Check the outside page', state: 'ready', assignee: 'm-gardener', result: LONG + '/page' });
    add('task', 'n2', { node: 'plot', title: 'Fence the plot', state: 'open', assignee: 'm-gardener' });
    for (const n of ['n3', 'n4']) add('task', n, { node: 'cobble', title: 'Sweep the bed ' + n, state: 'open' });
    add('pointer', 'np', { node: 'cobble', type: 'folder', address: LONG, role: 'data' });
    const P = await open({ dir: build, file: PAGE, size: [710, 700], channel: H.channel }), how = ' at 710x700';
    // each button of the bar: whether it is inside the page, holds its words uncut on one line, and is not squeezed
    const bar = () => P.evaluate(`(() => { const b = document.querySelector('.cd-bar'), W = document.documentElement.clientWidth, seen = [...b.querySelectorAll('button')].filter((e) => e.getClientRects().length);
      const odd = seen.filter((e) => { const r = e.getBoundingClientRect(), g = document.createRange(); g.selectNodeContents(e); const t = [...g.getClientRects()].filter((x) => x.width > 0);
        return r.left < 0 || r.right > W || r.width < 28 || t.some((x) => x.left < r.left - .5 || x.right > r.right + .5) || Math.max(...t.map((x) => x.top)) - Math.min(...t.map((x) => x.top)) > 12; }).map((e) => { const r = e.getBoundingClientRect(); return e.innerText.trim() + ' ' + Math.round(r.left) + ' to ' + Math.round(r.right); });
      const n = b.querySelector('.cd-mine-b .cd-n'), nr = n && n.getBoundingClientRect(), q = document.getElementById('queue-drawer');
      return { names: seen.map((e) => e.innerText.trim()), odd, count: n && nr.right <= W && nr.width >= 22 ? n.textContent : '', over: b.scrollWidth > b.clientWidth, queueGap: q && !q.hidden ? Math.round(q.getBoundingClientRect().top - b.getBoundingClientRect().bottom) : null }; })()`);
    const whole = (b) => !b.odd.length && !b.over && ['New project', '?'].every((w) => b.names.includes(w)) && b.names.some((w) => w.startsWith('Tasks')) && b.names.some((w) => w.startsWith('Queue')) && b.count !== '';
    const count = () => P.evaluate(`(document.querySelector('.cd-mine-b .cd-n') || {}).textContent || ''`), after = async (act) => { const n = await drawn(P); await act(); await until(P, `+document.querySelector('.cd').dataset.drawn > ${n}`, 5000); return count(); };
    try {
      ok(await started(P) && await until(P, `!!document.querySelector('.lq-b') && document.body.innerText.includes('Fence the plot')`), 'N: the page starts' + how, P.log.join(' | '));
      await P.evaluate(`location.hash = '#projects'; true`); await until(P, `!document.querySelector('.cd-rail') && !!document.querySelector('.cd-marked')`);
      let b = await bar();
      ok(whole(b), 'N: on the line of cards every button of the bar is whole, on one line and inside the page, with the count of tasks' + how, JSON.stringify(b));
      await P.key('q'); b = await bar();
      ok(b.queueGap === 0, 'N: the Queue\u2019s drawer starts where the bar ends on the line', JSON.stringify(b)); await P.key('q');
      const on = [await count()];
      await P.evaluate(`location.hash = '#project=cobble&open'; true`); await until(P, `document.querySelector('#cards-stage').dataset.screen === 'project'`); await until(P, `!document.querySelector('.lq-s').hidden`);
      b = await bar();
      ok(whole(b) && b.names.includes('Cobble survey'), 'N: on a project\u2019s own screen every button of the bar is whole, on one line and inside the page, with the count of tasks' + how, JSON.stringify(b));
      await P.key('q'); b = await bar();
      ok(b.queueGap === 0, 'N: the Queue\u2019s drawer starts where the bar ends in a project', JSON.stringify(b)); await P.key('q');
      const ready = await P.evaluate(`(() => { const li = document.querySelector('.cd-readyb li'), [t, w] = [li.querySelector('.cd-jumpb'), li.querySelector('.cd-who-n')], g = document.createRange(); g.selectNodeContents(t); const a = [...g.getClientRects()].at(-1), c = w.getBoundingClientRect();
        return { text: li.textContent, shown: li.innerText, gap: c.top < a.bottom - 4 ? c.left - a.right : 99 }; })()`);
      ok(ready.text === 'Check the outside page Gardener' && ready.shown === ready.text && ready.gap >= 3, 'N: in Ready to check a space stands between the task\u2019s title and its person, in the words and as drawn', JSON.stringify(ready));
      const still = () => P.evaluate(`(() => { const c = document.querySelector('.cd'), b = document.querySelector('.cd-bar').getBoundingClientRect(), s = document.querySelector('.cd-surface'); return { bar: Math.round(b.top), foot: Math.round(b.bottom), cd: c.scrollTop, more: c.scrollHeight - c.clientHeight, page: document.scrollingElement.scrollTop, surface: s.scrollTop > 0 }; })()`), was = await still();
      await P.click('.cd-readyb .cd-jumpb'); await until(P, `!!document.querySelector('.cd-task.flash')`); const is = await still();
      const seen = await P.evaluate(`(() => { const r = document.querySelector('.cd-task.flash').getBoundingClientRect(); return r.top >= document.querySelector('.cd-bar').getBoundingClientRect().bottom && r.bottom <= innerHeight; })()`);
      ok(seen && is.bar === was.bar && is.foot === was.foot && !is.cd && !is.page && !was.more && was.bar >= 0, 'N: a click on a task in Ready to check brings the task in sight and leaves the bar whole where it was; only the project\u2019s own part scrolls', JSON.stringify([was, is, seen]));
      on.push(await count(), await after(() => P.key('t')));
      const list = await P.evaluate(`(() => { const d = document.querySelector('.cd-drawer.open'), r = d.getBoundingClientRect(), ps = [...d.querySelectorAll('.cd-path')].filter((e) => e.textContent.includes('/home/u/')); return { text: ps.map((e) => e.innerText), out: ps.filter((e) => [...e.getClientRects()].some((x) => x.right > r.right)).length, sideways: d.scrollWidth - d.clientWidth }; })()`);
      ok(list.text.length === 2 && list.text.includes(LONG) && !list.out && list.sideways <= 0, 'N: in the task list a long address, of a place and of a result, stays inside the list, the place\u2019s whole, and nothing scrolls sideways', JSON.stringify(list));
      on.push(await after(() => P.click('.cd-drawer [data-ui="here"][data-here="0"]')), await after(() => P.click('.cd-drawer [data-ui="mine"][data-mine="0"]')), await after(() => P.key('Escape')));
      ok(on.join() === '3,3,3,3,3,3', 'N: the count on the Tasks button is the person\u2019s open tasks in every project, and opening the list, asking it for every project and for everyone\u2019s, and closing it leave it as it is', on.join());
      add('task', 'n2', { state: 'done' });
      ok(await until(P, `(document.querySelector('.cd-mine-b .cd-n') || {}).textContent === '2'`, 6000), 'N: a task of the person\u2019s marked done in another project is taken off the count', await count());
      ok(quiet(P) && asked(P, H).ok, 'N: no script error, only its own files and address asked', P.log.join(' | ') + JSON.stringify(asked(P, H)));
    } finally { await P.close(); }
  }
  for (const size of [[1366, 768], [710, 700]]) {
    const H = hub(), P = await open({ dir: build, file: PAGE, size, channel: H.channel }), how = ` at ${size.join('x')}`;
    H.rows = [{ handle: 'elsewhere-row', state: 'idle', summary: 'a session on nothing of these', status: '', status_at: '2030-03-04T08:00:00-07:00', last_seen: '2030-03-04T08:59:00-07:00', host: 'invented-host', row: 'elsewhere', repo: 'Unlisted thing' }];
    const shown = () => P.evaluate(`(() => { const box = (id) => { const e = document.getElementById(id), r = e.getBoundingClientRect(); return e.getClientRects().length ? [Math.round(r.top), Math.round(r.bottom)] : null; }, out = [...document.querySelectorAll('.cd-card')].filter((e) => e.getClientRects().length);
      return { stage: box('cards-stage'), sandbox: box('cards-sandbox'), note: Math.round(document.getElementById('cards-note').getBoundingClientRect().bottom), foot: innerHeight, cards: out.map((e) => e.dataset.pid || 'sandbox'), outlined: out.filter((e) => getComputedStyle(e).outlineStyle !== 'none').length }; })()`);
    try {
      await started(P); await P.evaluate(`location.hash = '#project=plot'; true`); await until(P, `(document.querySelector('.cd-marked') || { dataset: {} }).dataset.pid === 'plot'`);
      await P.evaluate(`location.hash = '#sandbox'; true`); await until(P, `!document.getElementById('cards-sandbox').hidden && !!document.querySelector('#cards-sandbox [data-session]')`);
      const a = await shown();
      ok(!a.stage && !!a.sandbox && a.sandbox[0] === a.note && a.sandbox[1] === a.foot && a.cards.join() === 'sandbox' && !a.outlined, 'N: the Sandbox page stands alone, from the note to the foot of the page, and no project\u2019s card is in sight or outlined' + how, JSON.stringify(a));
      const q = () => P.evaluate(`Math.round(document.getElementById('queue-drawer').getBoundingClientRect().top)`), qAt = [];
      await until(P, `!!document.getElementById('queue-drawer')`); await P.key('q'); await until(P, `!document.getElementById('queue-drawer').hidden`); qAt.push(await q());
      await P.evaluate(`location.hash = '#project=plot'; true`); await until(P, `document.getElementById('cards-sandbox').hidden`); qAt.push(await q(), await P.evaluate(`Math.round(document.querySelector('.cd-bar').getBoundingClientRect().bottom)`));
      await P.evaluate(`location.hash = '#sandbox'; true`); await until(P, `!document.getElementById('cards-sandbox').hidden`); qAt.push(await q()); await P.key('q'); await until(P, `document.getElementById('queue-drawer').hidden`);
      ok(qAt[0] === a.note && qAt[3] === a.note && Math.abs(qAt[1] - qAt[2]) <= 1, 'N: the Queue on the Sandbox page opens under the note, and under the bar once the line is back' + how, JSON.stringify([a.note, qAt]));
      await P.evaluate(`location.hash = '#project=plot'; true`); await until(P, `document.getElementById('cards-sandbox').hidden`); const b = await shown();
      ok(!!b.stage && !b.sandbox && b.stage[1] === b.foot && b.cards.includes('plot') && b.outlined === 1, 'N: another address brings the line of cards back whole, with its card outlined' + how, JSON.stringify(b));
      ok(quiet(P) && asked(P, H).ok, 'N: no script error, only its own files and address asked' + how, P.log.join(' | ') + JSON.stringify(asked(P, H)));
    } finally { await P.close(); }
  }
  // ------------------------------------------------------------------------------------------------ a button while what it opens is open
  for (const [where, hash, list] of [['on the line', '#projects', false], ['in a project', '#project=cobble&open', false], ['in the task list', '#projects', true]]) {
    const H = hub(), P = await open({ dir: build, file: PAGE, size: [1366, 768], channel: H.channel });
    // the least contrast of a button's words with the ground they are drawn on, each color laid over what is under it, and its look
    const read = (sel) => P.evaluate(`(() => {
      const e = document.querySelector(${JSON.stringify(sel)}); if (!e) return null;
      const g = document.createElement('canvas').getContext('2d', { willReadFrequently: true }), rgba = (c) => { g.clearRect(0, 0, 1, 1); g.fillStyle = c; g.fillRect(0, 0, 1, 1); const d = g.getImageData(0, 0, 1, 1).data; return [d[0], d[1], d[2], d[3] / 255]; };
      const over = (a, b) => [0, 1, 2].map((i) => a[i] * a[3] + b[i] * (1 - a[3]));
      const ground = (x) => { const up = []; for (let y = x; y; y = y.parentElement) up.push(rgba(getComputedStyle(y).backgroundColor)); return up.reverse().reduce((b, a) => over(a, b), [255, 255, 255]); };
      const light = (c) => { const [r, k, b] = c.map((v) => (v /= 255) <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * k + .0722 * b; };
      const w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT), all = [];
      while (w.nextNode()) { const t = w.currentNode, p = t.parentElement; if (!t.data.trim() || p.closest('.cd-sr') || !p.getClientRects().length) continue; const b = ground(p), a = light(over(rgba(getComputedStyle(p).color), b)), c = light(b); all.push((Math.max(a, c) + .05) / (Math.min(a, c) + .05)); }
      const s = getComputedStyle(e);
      return { open: e.getAttribute('aria-expanded') === 'true', hover: e.matches(':hover'), least: all.length ? Math.round(Math.min(...all) * 100) / 100 : 0, look: [s.color, s.backgroundColor, s.borderColor, s.boxShadow].join(), words: e.innerText.trim().split('\\n')[0] };
    })()`);
    const buttons = () => P.evaluate(`[...document.querySelectorAll('${list ? '.cd-drawer ' : ''}button[aria-expanded]')].filter((e) => e.getClientRects().length).map((e) => (${JSON.stringify(list ? '.cd-drawer ' : '')} + 'button' + (e.id ? '#' + e.id : ['act', 'fold', 'ui'].filter((k) => e.dataset[k]).map((k) => '[data-' + k + '="' + CSS.escape(e.dataset[k]) + '"]').join('') || '.' + e.classList[0]) + '[aria-expanded]'))`);
    try {
      await started(P); await until(P, `!!document.querySelector('.lq-b')`); await P.evaluate(`location.hash = ${JSON.stringify(hash)}; true`); await until(P, `document.querySelector('#cards-stage').dataset.screen === ${JSON.stringify(hash === '#projects' ? 'line' : 'project')}`);
      if (list) { await P.key('t'); await until(P, `!!document.querySelector('.cd-drawer.open .cd-task')`); }
      const done = new Set(), unread = [], same = [], forms = []; let queue = await buttons();
      // a list opened in place stays open, since the forms of its buttons are in it; everything else is closed again
      while (queue.length) {
        const sel = queue.shift(); if (done.has(sel)) continue; done.add(sel);
        const shut = await read(sel), form = sel.includes('[data-act='), press = () => P.evaluate(`document.querySelector(${JSON.stringify(sel)}).click(); true`), state = (v) => until(P, `(document.querySelector(${JSON.stringify(sel)}) || document.body).getAttribute('aria-expanded') === '${v}'`, 3000);
        await press(); const a = await state(true), is = await read(sel);
        if (!a || !(is.least >= 4.5)) unread.push([sel, is]);
        if (form) { forms.push(shut.words); if (is.look === shut.look) same.push(sel); }
        await P.click(sel); await state(false); await P.click(sel); const b = await state(true); await P.over(sel); const on = await read(sel);
        if (!b || !on.hover || !(on.least >= 4.5)) unread.push([sel, 'the mouse on it', on]);
        if (sel.includes('[data-fold=')) queue.push(...(await buttons()).filter((x) => !done.has(x))); else { await press(); await state(false); }
      }
      ok(done.size >= 3 && (list || forms.includes('New project')) && (!hash.includes('cobble') || ['Add a goal', 'Add a place'].every((w) => forms.includes(w))) && !unread.length, `O: ${where} each of the ${done.size} buttons that open a form or a list in place can be read while it is open`, JSON.stringify(unread));
      ok(!same.length, `O: ${where} each of the ${forms.length} buttons that open a form looks different while it is open`, JSON.stringify(same));
      ok(quiet(P) && asked(P, H).ok, `O: ${where} no script error, only its own files and address asked`, P.log.join(' | ') + JSON.stringify(asked(P, H)));
    } finally { await P.close(); }
  }
} catch (err) { fail++; console.log('FAIL it threw: ' + (err.stack || err)); }
console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
