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
// And, a goal or a task of a project named by the address (part M, at 1366x768 and at 760x800, on a project with more cards than fit):
//   M1 the flags goal=<id> and task=<id>, read with open alone   M2 the card or the row is outlined and brought into sight, no further
//   than it needs   M3 finished tasks, and those of no goal   M4 with &keys it has the keys, and the outline goes with them
//   M5 from one to another, and to the project, what is open, typed and unfolded stays   M6 an id the page does not hold; one that a read
//   brings, takes away or puts elsewhere, before the person has scrolled or moved and after   M7 none of it posts anything   M8 &keys alone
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
//   K12 Space with a page shown, the drawer come back to, the words after Go to, a question that changes, an answer sent or refused, and where the keys start
//   K13 the page loaded again at another address, as a window that finds its hub again does: an answer on its way or held, and words typed, are still there,
//   also where the old address was first answered as ended; and a list whose rows stop being live and come back on the same page
//   K14 a page shown whose session asks the same question again: it is shown as its file is now, by itself, and the keys, words and an answer stay;
//   where it cannot be undone its tick clears, and nothing but a reply is sent until it is set again; and clicks in the page shown leave the keys on the card
//   K15 a page shown whose question goes away by itself, its session at work, asking something else or gone: the page stays until the person shuts it
// And, the keys told in the address as bindings= (part T, at 1366x768): with every action on another key each does its work and its key of
// today does nothing; with nothing told, or nothing that can be read, all is as today; an action with no key, with two, or missing;
// letters where a chord was and the other way, in a field, within the second after the Queue placed the keys, held down, and after the card of a reply went; every word
// that names a key; the title in each state; what the page posts, which goes to its address without them; Space where the person took it off
// the keys that scroll or gave it to an action of the Queue; the Sandbox page beside the open Queue; and what lies under a decision page.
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
//   node page-check.mjs     the parts side by side; exit 0 when all pass. --only K14 for a part (side-by-side.mjs says the rest)
// Run by hand: it needs node 22 and chrome-headless-shell (browser.mjs says where it looks).
import fs from 'node:fs'; import path from 'node:path'; import { createRequire } from 'node:module'; import { fileURLToPath } from 'node:url'; import { open } from './browser.mjs'; import { info, ok, part, run } from './side-by-side.mjs';
const HERE = path.dirname(fileURLToPath(import.meta.url)), build = path.join(HERE, '..', 'projects');
const { hub, WS } = createRequire(import.meta.url)('./page-hub.cjs');
const PAGE = 'index.html', KEY = 'projects-top';
const FILES = fs.readdirSync(build).map((f) => '/' + f);
const VERBS = ['shared.read', 'shared.change', 'shared.dismiss', 'shared.projects', 'states', 'goto', 'select'];
const NONE = 'This page shows no shared records, so it cannot say which projects there are in the shared workspace.';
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
// The Queue asks what waits every 3 s. Where that time is not what a check is about it asks every 0.3 s instead (SOON, run before the page's own
// scripts): the same rounds, sooner after one another. K1 to K10, and one case of K14, keep the page's own time
const SOON = 'const later = window.setTimeout; window.setTimeout = (what, ms, ...more) => later(what, ms === 3000 && what.name === "ask" ? 300 : ms, ...more);';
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

// The parts. Each opens a page of its own, or more than one, and takes nothing from another
{
  // ------------------------------------------------------------------------------------------------ the record, joined
  part('1 2 3 3b 4 6 6b 6c 7', 'the record, joined', async () => {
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
  }, true);

  // ------------------------------------------------------------------------------------------------ no workspace, no right, no channel, an address that ended
  for (const [mode, what] of [['not_joined', 'the hub answers that no workspace is joined'], ['scope', 'the hub answers that the page holds no right to shared records'], ['gone', 'there is no page channel']]) part('5', what, async () => {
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
  });
  part('5', 'an address that ends', async () => {
    // records read, then the address ends: the view says the page's address has ended, and no project is drawn
    const H = hub(), P = await open({ dir: build, file: PAGE, size: [1280, 720], channel: H.channel });
    try {
      ok(await started(P) && (await cards(P)).length === 2, '5: records read, so two cards');
      H.mode = 'gone';
      const end = await until(P, `ProjectsPage.state().gone && document.querySelectorAll('.cd-card').length === 0`, 8000);
      const t = flat(await P.evaluate('document.body.innerText')), gone = await P.evaluate('ProjectsView.GONE');
      ok(end && t.includes(flat(gone)) && !/Cobble|Map the cobble/.test(t), '5: when the address ends after records were read, the page says so in the view\u2019s words and draws no project', t);
    } finally { await P.close(); }
  });

  // ------------------------------------------------------------------------------------------------ a record with no link kind
  part('P3', 'a record with no link kind', async () => {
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
  });

  // ------------------------------------------------------------------------------------------------ a server that keeps the person's top level
  part('T', 'a server that keeps the top level', async () => {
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
  });

  // ------------------------------------------------------------------------------------------------ in the window: the fragment
  part('F F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12 F13 F14 F15 F16', 'the address of the window', async () => {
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
      await until(P, `!!document.querySelector('.cd-surface [data-session]')`);   // the sessions come with the first answer to states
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
      await setHash('#projects&keys'); f = await wait((x) => x.screen === 'line' && x.kb === 1);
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
      // 14: a flag of the address the page does not know, or does not read there, between those it does: the same as without it
      // The page opened anew shows its stored sessions until the hub answers, so the two are compared once it has.
      await setHash('#sandbox'); await wait((x) => x.sandbox && x.sbRows.join() === 'elsewhere-row');
      // what an address shows, read until it is what the test asks for, or 15 s have gone
      const see14 = async (h, test) => { await setHash('#sandbox'); await wait((x) => x.sandbox); await setHash(h); let is = ''; for (let t = 0; t < 15000; t += 50) { const x = { ...(await facts()), hash: '', at: await at10() }; is = JSON.stringify(x); if (test(x, is)) break; await P.pause(50); } return is; };
      const same14 = async (plain, odd, test) => { const a = await see14(plain, test), b = await see14(odd, (x, is) => is === a); return a === b ? '' : a + ' ' + b; };
      const n14 = H.selects.length, d14 = [await same14('#project=cobble&keys', '#project=cobble&goal=g1&keys', (x) => x.marked.join() === 'cobble' && x.at.kb === 'cobble' && x.at.on), await same14('#project=cobble&open', '#project=cobble&later=t2&open', (x) => x.screen === 'project' && x.h1 === 'Cobble survey' && !x.kb && !x.at.on), await same14('#projects', '#projects&task=t2', (x) => x.screen === 'line' && x.marked.length === 1 && !x.kb && !x.at.on)].join('');
      ok(!d14 && H.selects.length === n14, 'F14: #project=cobble&later=t2&open, with a flag the page does not know, and #project=cobble&goal=g1&keys and #projects&task=t2, with one it does not read there, show what they show without it, and post nothing', d14 + JSON.stringify(H.selects.slice(n14)));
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
  }, true);

  // ------------------------------------------------------------------------------------------------ in the window: a goal or a task of a project
  // The project has more goals than fit, one of them taller than the window, one with an id that must be encoded and one dropped, and
  // tasks of no goal. One page for each size, kept through the steps, so that a reload would show; and one opened at such an address.
  for (const size of [[1366, 768], [760, 800]]) part('M1 M2 M3 M4 M5 M6 M7 M8', `a goal or a task, at ${size.join('x')}`, async () => {
    const how = ` at ${size.join('x')}`, ODD = 'g/8&=%\u00e9', BLUE = 'rgb(59, 111, 232) solid 3px', PRO = '#project=cobble&open';
    const set = (kind, id, fields) => Object.entries(fields).map(([field, value]) => ({ kind, id, field, expected: null, value }));
    const goal = (id, order, title, tasks, state = 'open') => [...set('goal', id, { node: 'cobble', title, order, state }), ...tasks.flatMap(([t, words, s]) => set('task', t, { node: 'cobble', title: words, goal: id, state: s || 'open' }))];
    const MORE = [...goal('g3', 3, 'Chart the shore', [['s1', 'Measure the slope'], ['s2', 'Mark the tide line'], ['s3', 'Find the old post', 'done']]),
      ...goal('g4', 4, 'Count the shells', Array.from({ length: 28 }, (_, i) => [`c${i + 1}`, `Count square ${String(i + 1).padStart(2, '0')}`, i > 22 ? 'done' : 'open'])),
      ...goal('g5', 5, 'Press the plants', [['p1', 'Dry the reeds'], ['p2', 'Name the grasses'], ['p3', 'Buy the paper', 'done'], ['p4', 'Clean the press', 'done']]),
      ...goal('g6', 6, 'Store the cores', [['k1', 'Label the boxes'], ['k2', 'Clear a shelf']]), ...goal(ODD, 7, 'Sort the maps', [['m1', 'Fold the large ones']]), ...goal('g7', 8, 'Dig the ditch', [], 'dropped'),
      ...set('task', 'r1', { node: 'cobble', title: 'Order the tags', state: 'open' }), ...set('task', 'r2', { node: 'cobble', title: 'Clean the boots', state: 'done' })];
    const start = async (at = '') => { const H = hub(); H.other(MORE); H.rows = [{ handle: 'bed-walker', state: 'working', summary: 'walking the north bed', status: '', status_at: '2030-03-04T08:00:00-07:00', last_seen: '2030-03-04T08:59:00-07:00', host: 'invented-host', row: 'bed walker', repo: 'Cobble survey' }]; return { H, P: await open({ dir: build, file: PAGE + at, size, channel: H.channel }) }; };
    let { H, P } = await start();
    // named: what carries the outline of a marked project's card (3 px, blue); top, bottom: where the thing asked for stands in the page's scrolling part
    const S = (id = '') => P.evaluate(`(() => { const $ = (s) => document.querySelector(s), sc = $('.cd-surface'), V = sc.getBoundingClientRect(), a = document.activeElement, stop = a && a.closest('[data-stop]'), call = (e) => e.dataset.goal || e.dataset.task || e.dataset.pid || e.className;
      const thing = [...sc.querySelectorAll('.cd-goal, .cd-task')].find((e) => call(e) === ${JSON.stringify(id)}), r = thing && thing.getBoundingClientRect();
      return { screen: $('#cards-stage').dataset.screen, stage: !$('#cards-stage').hidden, sessions: sc.querySelectorAll('[data-session]').length, sandbox: !$('#cards-sandbox').hidden, h1: (sc.querySelector('h1') || {}).textContent, named: [...document.querySelectorAll('#cards-stage *')].filter((e) => { const c = getComputedStyle(e); return e.getClientRects().length && c.outlineColor + ' ' + c.outlineStyle + ' ' + c.outlineWidth === ${JSON.stringify(BLUE)}; }).map(call).join(),
        at: Math.round(sc.scrollTop), room: Math.round(V.height), top: r ? Math.round(r.top - V.top) : null, bottom: r ? Math.round(r.bottom - V.top) : null, whole: !!r && r.top >= V.top && r.bottom <= V.bottom, line: r && thing.querySelector('.cd-ttext') ? getComputedStyle(thing.querySelector('.cd-ttext')).textDecorationLine : '',
        keys: !a || a === document.body ? '' : (a.matches('[data-stop]') ? '' : a.tagName + ' in ') + (stop ? stop.dataset.stop : ''), on: a ? a.dataset.in || '' : '', typed: [...sc.querySelectorAll('input[type=text]')].map((e) => e.value).filter(Boolean).join('|'),
        forms: [...sc.querySelectorAll('[data-form]:not([data-line])')].map((e) => e.dataset.form).join(), open: [...sc.querySelectorAll('.cd-fold-btn[aria-expanded="true"]')].map((e) => e.dataset.fold).join(), tab: (sc.querySelector('[role=tab][aria-selected=true]') || { dataset: {} }).dataset.tab, same: window.__same === 1, hash: location.hash }; })()`);
    const met = async (test, id, ms = 6000) => { let f = null; for (let t = 0; t < ms; t += 50) { f = await S(id).catch(() => null); if (f && test(f)) return true; await P.pause(50); } return f; };
    const hash = async (h) => { await P.evaluate(`location.hash = ${JSON.stringify(h)}; true`); };
    const to = async (h, id, test) => { await hash(h); return met(test, id); };
    // the page's scrolling part, scrolled by the wheel as a person does, to about a place of its own
    const wheel = async (top) => { const was = (await S()).at; await P.mouse({ type: 'mouseWheel', x: size[0] - 40, y: size[1] - 60, deltaX: 0, deltaY: top - was }); return met((f) => Math.abs(f.at - top) < 3); };
    const steady = async (id) => { let a = '', f = null; for (let i = 0; i < 40; i++) { f = await S(id); const b = JSON.stringify(f); if (b === a) break; a = b; await P.pause(80); } return f; };
    const M = async (what, run) => { let r; try { r = await run(); } catch (err) { r = String((err && err.message) || err); } ok(r === true, what + how, JSON.stringify(r)); };
    const marked = (id) => (f) => f.screen === 'project' && f.h1 === 'Cobble survey' && f.named === id && f.whole;
    const plain = (f) => f.screen === 'project' && f.h1 === 'Cobble survey' && f.named === '' && f.at === 0;
    try {
      await until(P, `!!window.ProjectsPage && ProjectsPage.state().drawn && document.querySelectorAll('[data-session]').length > 0`); await P.evaluate('window.__same = 1');
      // 1: the flags
      await M('M1: #project=cobble&open&goal=g3: the project\u2019s page, with that goal\u2019s card outlined and in sight, the keys not taken', async () => { const a = await to(PRO + '&goal=g3', 'g3', marked('g3')); return a === true && (await S()).keys === '' || a; });
      await M('M1: &task=p2 names that task, whose row is outlined and in sight', () => to(PRO + '&task=p2', 'p2', marked('p2')));
      await M('M1: the flags in another order, with keys between them, show the same', async () => { const a = await to('#project=cobble&goal=g6&keys&open', 'g6', (f) => marked('g6')(f) && f.keys === 'g:g6'), b = await to('#project=cobble&task=t4&open', 't4', marked('t4')); return a === true && b === true || [a, b]; });
      await M('M1: an id that needs it is read percent-encoded', () => to(`${PRO}&goal=${encodeURIComponent(ODD)}`, ODD, marked(ODD)));
      await M('M1: with both flags the task counts, in either order', async () => { const a = await to(PRO + '&goal=g3&task=k2', 'k2', marked('k2')), b = await to(PRO + '&task=s2&goal=g6', 's2', marked('s2')); return a === true && b === true || [a, b]; });
      await M('M1: a flag that is empty or cannot be decoded is ignored by itself: the other one counts, and with none the project shows as without it', async () => { const a = await to(PRO + '&task=%E0%A4%A&goal=g5', 'g5', marked('g5')), b = await to(PRO + '&task=&goal=g3', 'g3', marked('g3')), out = [];
        for (const x of ['&goal=', '&goal=%E0%A4%A', '&task=', '&task=%E0%A4%A']) { await hash('#projects'); await met((f) => f.screen === 'line'); out.push(await to(PRO + x, '', plain)); } return a === true && b === true && out.every((x) => x === true) || [a, b, out]; });
      await M('M1: without open, and after another head, both are ignored', async () => { const a = await to('#project=cobble&goal=g3', '', (f) => f.screen === 'line' && f.named === 'cobble'), b = await to('#project=plot&task=p2&keys', '', (f) => f.screen === 'line' && f.named === 'plot'), c = await to('#projects&goal=g3', '', (f) => f.screen === 'line' && f.named === 'plot'), d = await to('#others&task=p2', '', (f) => f.screen === 'line' && f.named === ''), e = await to('#sandbox&goal=g3', '', (f) => f.sandbox && f.named === ''); return [a, b, c, d, e].every((x) => x === true) || [a, b, c, d, e]; });
      // 2: in sight
      await M('M2: nothing moves when the card, or the row, is wholly in sight already', async () => { await hash('#projects'); await met((f) => f.screen === 'line'); const a = await to(PRO, 'g3', plain), w = (await steady('g3')).top - 5; await wheel(w); const z = await steady('g3'); await hash(PRO + '&goal=g3'); const b = await met(marked('g3'), 'g3'), c = await steady('g3'), d = await to(PRO + '&task=s1', 's1', marked('s1')), e = await steady(); return a === true && z.top === 5 && b === true && c.at === z.at && d === true && e.at === z.at || [a, z, b, c, d, e]; });
      await M('M2: a card below the window is brought in whole, and no further than it needs', async () => { await hash('#projects'); await met((f) => f.screen === 'line'); const a = await to(PRO, 'g5', plain), z = await steady('g5'), b = await to(PRO + '&goal=g5', 'g5', marked('g5')), f = await steady('g5'); return a === true && z.top > z.room && b === true && f.at > 0 && f.room - f.bottom <= 20 || [a, z, b, f]; });
      await M('M2: one above it is brought in from its top', async () => { const z = await steady('g1'), b = await to(PRO + '&goal=g1', 'g1', marked('g1')), f = await steady('g1'); return z.top < 0 && b === true && f.top >= 0 && f.top <= 20 || [z, b, f]; });
      await M('M2: a card taller than the room is brought in from its top, from above it and from within it', async () => { const top = (f) => f.named === 'g4' && f.top >= 0 && f.top <= 20 && f.bottom > f.room, a = await to(PRO + '&goal=g4', 'g4', top); const w = (await S()).at + 500; await wheel(w); await hash(PRO); await met((f) => f.named === ''); const z = await steady('g4'), b = await to(PRO + '&goal=g4', 'g4', top); return a === true && z.top < -400 && b === true || [a, z, b]; });
      // 3: which tasks
      await M('M3: a finished task of a goal, the last of a long list, is outlined and in sight, its line through it', async () => { const a = await to(PRO + '&task=c28', 'c28', (f) => marked('c28')(f) && f.line === 'line-through'), b = await to(PRO + '&task=p4', 'p4', (f) => marked('p4')(f) && f.line === 'line-through'); return a === true && b === true || [a, b]; });
      await M('M3: a task of no goal, open or finished, is outlined and in sight in the project\u2019s own card', async () => { const own = `!!document.querySelector('.cd-ph .cd-marked')`, a = await to(PRO + '&task=r1', 'r1', marked('r1')), x = await P.evaluate(own), b = await to(PRO + '&task=r2', 'r2', marked('r2')), y = await P.evaluate(own); return a === true && b === true && x && y || [a, b, x, y]; });
      // 4: the keys
      await M('M4: with keys the goal has them, and the outline is around its card alone', () => to(PRO + '&goal=g5&keys', 'g5', (f) => marked('g5')(f) && f.keys === 'g:g5'));
      await M('M4: Down goes on from it to its first task and to the next, and the outline goes with the keys, on one thing at a time', async () => { const seen = []; for (const id of ['p1', 'p2']) { await P.key('ArrowDown'); seen.push(await met((f) => f.named === id && f.keys === 't:' + id, id)); } return seen.every((x) => x === true) || seen; });
      await M('M4: on the project\u2019s title, which has a ring of its own, the outline is on nothing', async () => { const a = await to(PRO + '&task=r1&keys', 'r1', (f) => marked('r1')(f) && f.keys === 't:r1'); await P.key('ArrowUp'); const b = await met((f) => f.keys === 'h' && f.named === ''); await P.key('ArrowDown'); const c = await met((f) => f.keys === 't:r1' && f.named === 'r1'); return a === true && b === true && c === true || [a, b, c]; });
      await M('M4: and is the named goal\u2019s again when the keys go back to the tree', () => to(PRO + '&goal=g5', 'g5', (f) => f.named === 'g5' && f.keys === ''));
      await M('M4: with keys on a task, Enter unfolds what is behind it, and folds it again', async () => { const a = await to(PRO + '&task=k1&keys', 'k1', (f) => marked('k1')(f) && f.keys === 't:k1'); await P.key('Enter'); const b = await met((f) => f.open.includes('t:k1') && f.named === 'k1'); await P.key('Enter'); const c = await met((f) => !f.open.includes('t:k1') && f.named === 'k1'); return a === true && b === true && c === true || [a, b, c]; });
      await M('M4: keys added alone go to the marked one, and where they are on nothing, as after a click beside the cards, the first arrow puts them there', async () => { await to(PRO + '&goal=g3', 'g3', marked('g3')); const a = await to(PRO + '&goal=g3&keys', 'g3', (f) => f.keys === 'g:g3' && f.named === 'g3'); await P.evaluate('document.activeElement.blur(); true'); await met((f) => f.keys === ''); await P.key('ArrowDown'); const b = await met((f) => f.keys === 'g:g3' && f.named === 'g3'); return a === true && b === true || [a, b]; });
      await M('M4: Space marks the task done as it would by hand, with one change, and the page follows it to where it now stands', async () => { const a = await to(PRO + '&task=s1&keys', 's1', (f) => marked('s1')(f) && f.keys === 't:s1'), n = H.changes.length; await P.key(' '); const b = await met((f) => marked('s1')(f) && f.keys === 't:s1' && f.line === 'line-through', 's1'); await P.pause(300); const c = H.changes.slice(n); return a === true && b === true && c.length === 1 && c[0].length === 1 && c[0][0].id === 's1' && c[0][0].value === 'done' || [a, b, c]; });
      await M('M4: after Take it on another task, whose button goes, the keys and the outline are on that task', async () => { await to(PRO + '&goal=g5&keys', 'g5', (f) => f.keys === 'g:g5'); const n = H.changes.length; await P.click('.cd-surface [data-task="s2"] .cd-take'); const a = await met((f) => f.keys === 't:s2' && f.named === 's2', 's2'); await P.pause(1300); const f = await S('s2'), c = H.changes.slice(n); return a === true && f.keys === 't:s2' && f.named === 's2' && f.whole && c.length === 1 && c[0][0].id === 's2' && c[0][0].field === 'assignee' || [a, f, c]; });
      await M('M4: an address that comes while the person writes in a field leaves them the keys, their words and their place', async () => { await to(PRO + '&goal=g1&keys', 'g1', (f) => f.keys === 'g:g1'); await P.click('.cd-surface [data-in="task.add:cobble:g5:title"]'); await P.type('Weigh the '); const z = await steady(); await hash(PRO + '&goal=g1&keys&later'); await P.pause(300); await hash(PRO + '&goal=g6&keys'); await P.pause(500); await P.type('press'); const f = await steady(); await P.evaluate(`document.activeElement.value = ''; document.activeElement.blur(); true`); return z.on === 'task.add:cobble:g5:title' && f.on === z.on && f.typed === 'Weigh the press' && f.at === z.at && f.named === 'g5' || [z, f]; });
      // 5: from one to another
      await M('M5: from one goal or task to another, an open form, words typed and what was unfolded stay, and nothing is loaded again', async () => {
        await to(PRO + '&goal=g1', 'g1', marked('g1')); await P.click('.cd-surface .cd-fold-btn[data-fold="t:t2"]'); await met((f) => f.open.includes('t:t2')); await P.click('.cd-surface [data-act="note.add:t2"]'); await met((f) => f.forms === 'note.add:t2'); await P.click('.cd-surface [data-in="note.add:t2:text"]'); await P.type('Ask for sieves');
        await P.click('.cd-surface [data-in="task.add:cobble:g2:title"]'); await P.type('Check the names'); const kept = (f) => f.forms === 'note.add:t2' && f.open.includes('t:t2') && f.typed.split('|').sort().join() === 'Ask for sieves,Check the names' && f.same, out = [];
        for (const [x, id] of [['&goal=g5', 'g5'], ['&task=t4', 't4'], ['&task=r1', 'r1'], ['&goal=g6', 'g6']]) out.push(await to(PRO + x, id, (f) => marked(id)(f) && kept(f)));
        out.push(await to(PRO, '', (f) => f.named === '' && kept(f))); await P.evaluate(`for (const e of document.querySelectorAll('.cd-surface input[type=text]')) e.value = ''; true`); await P.click('.cd-surface [data-ui="cancel"]'); return out.every((x) => x === true) || out; });
      await M('M5: from a goal to the project itself the outline goes and the page stays where it is, with keys and without', async () => { const out = []; for (const k of ['', '&keys']) { const a = await to(`${PRO}&goal=g5${k}`, 'g5', marked('g5')), z = await steady(), b = await to(PRO + k, '', (f) => f.named === ''), f = await steady(); out.push(a === true && b === true && z.at > 0 && f.at === z.at || [a, z, b, f]); } return out.every((x) => x === true) || out; });
      await M('M5: another project then starts at its top', async () => { await to(PRO + '&goal=g5', 'g5', marked('g5')); return to('#project=plot&open', '', (f) => f.h1 === 'Empty plot' && f.at === 0); });
      await M('M5: a goal brings the tab its card is on; a task is marked on the tab of everyone\u2019s tasks too', async () => { await to(PRO, '', (f) => f.h1 === 'Cobble survey'); await P.click('.cd-surface [data-tab="everyone"]'); const z = await met((f) => f.tab === 'everyone'), a = await to(PRO + '&task=p1', 'p1', (f) => marked('p1')(f) && f.tab === 'everyone'), b = await to(PRO + '&goal=g6', 'g6', (f) => marked('g6')(f) && f.tab === 'goals'); return z === true && a === true && b === true || [z, a, b]; });
      // 6: the record and the address
      await M('M6: an id the page does not hold, and a goal that was dropped, mark nothing, and the page shows the project', async () => { const out = []; for (const x of ['&goal=none', '&task=none', '&goal=g7', '&goal=s1', '&task=g3']) { await hash('#projects'); await met((f) => f.screen === 'line'); out.push(await to(PRO + x, '', plain)); } const k = await to(PRO + '&task=later1&keys', '', (f) => plain(f) && f.keys === 'h'); return out.every((x) => x === true) && k === true || [out, k]; });
      await M('M6: when a later read brings it, it is marked, in sight, and has the keys', async () => { H.other(set('task', 'later1', { node: 'cobble', title: 'Press the last reeds', goal: 'g6', state: 'open' })); return met((f) => marked('later1')(f) && f.keys === 't:later1', 'later1'); });
      await M('M6: when it leaves the record the outline goes, and nothing scrolls', async () => { const z = await steady('later1'); H.other([{ kind: 'task', id: 'later1', field: 'state', expected: 'open', value: 'dropped' }]); const a = await met((f) => f.top === null && f.named === '', 'later1'), f = await steady(); return a === true && z.at > 0 && Math.abs(f.at - z.at) <= 2 || [z, a, f]; });
      await M('M6: a goal that is dropped while it is marked: the same, and opened again it is marked again', async () => { const a = await to(PRO + '&goal=g6', 'g6', marked('g6')), z = await steady('g6'); H.other([{ kind: 'goal', id: 'g6', field: 'state', expected: 'open', value: 'dropped' }]); const b = await met((f) => f.named === ''), f = await steady('g6'); H.other([{ kind: 'goal', id: 'g6', field: 'state', expected: 'dropped', value: 'open' }]); const c = await met(marked('g6'), 'g6'); return a === true && b === true && f.at === z.at && c === true || [a, z, b, f, c]; });
      await M('M6: a task that another member finishes, or puts under another goal, stays marked and the page follows it', async () => { const a = await to(PRO + '&task=c2', 'c2', marked('c2')), y = await steady('c2'); H.other([{ kind: 'task', id: 'c2', field: 'state', expected: 'open', value: 'done' }]); const b = await met((f) => marked('c2')(f) && f.line === 'line-through', 'c2'), z = await steady('c2'); H.other([{ kind: 'task', id: 'c2', field: 'goal', expected: 'g4', value: 'g1' }]); const c = await met((f) => marked('c2')(f) && f.at !== z.at, 'c2'); return a === true && b === true && z.at > y.at && c === true || [a, y, b, z, c]; });
      await M('M6: but not once the person has scrolled since: it is marked where it stands, and the page stays', async () => { const a = await to(PRO + '&task=c3', 'c3', marked('c3')), y = await steady(); await wheel(y.at + 120); const z = await steady('c3'); H.other([{ kind: 'task', id: 'c3', field: 'state', expected: 'open', value: 'done' }]); const b = await met((f) => f.named === 'c3' && f.line === 'line-through', 'c3'), f = await steady('c3'); return a === true && b === true && f.at === z.at && !f.whole || [a, y, z, b, f]; });
      await M('M6: nor once they have moved on with the keys', async () => { const a = await to(PRO + '&task=c4&keys', 'c4', (f) => marked('c4')(f) && f.keys === 't:c4'); await P.key('ArrowDown'); const b = await met((f) => f.keys === 't:c5' && f.named === 'c5'), z = await steady(); H.other([{ kind: 'task', id: 'c4', field: 'state', expected: 'open', value: 'done' }]); const c = await met((f) => f.line === 'line-through' && f.named === 'c5' && f.keys === 't:c5', 'c4'), f = await steady('c4'); return a === true && b === true && c === true && f.at === z.at && !f.whole || [a, b, z, c, f]; });
      await M('M6: nor once the browser itself has moved the keys on, out of the marked row; within the row it is still followed', async () => { const on = (id) => ({ kind: 'task', id, field: 'state', expected: 'open', value: 'done' }), out = []; for (const [id, away] of [['c7', false], ['c8', true]]) { const a = await to(`${PRO}&task=${id}&keys`, id, (f) => marked(id)(f) && f.keys === 't:' + id); await P.key('Tab'); const b = await met((f) => f.keys === 'INPUT in t:' + id); for (let i = 0; away && i < 8 && (await S()).keys.endsWith('t:' + id); i++) await P.key('Tab'); const z = await steady(id); H.other([on(id)]); const c = await met((f) => f.line === 'line-through' && (away || marked(id)(f)), id), f = await steady(id); out.push(a === true && b === true && c === true && (away ? !z.keys.endsWith('t:' + id) && f.at === z.at && !f.whole : f.at > z.at) || [a, b, z, c, f]); } return out.every((x) => x === true) || out; });
      await M('M6: a task finished while the Queue alone is shown is marked where it stands, and in sight, when the project is back', async () => { const a = await to(PRO + '&task=c6', 'c6', marked('c6')); await hash('#queue&keys'); const b = await met((f) => !f.stage), n = H.reads; H.other([{ kind: 'task', id: 'c6', field: 'state', expected: 'open', value: 'done' }]); for (let i = 0; i < 100 && H.reads < n + 2; i++) await P.pause(50); const c = await to(PRO + '&task=c6&keys', 'c6', (f) => marked('c6')(f) && f.stage && f.line === 'line-through' && f.keys === 't:c6'); return a === true && b === true && c === true || [a, b, c]; });
      // 8: a change of keys alone
      await M('M8: keys added or taken away alone move nothing, though the person has scrolled the marked card out of sight', async () => { const a = await to(PRO + '&goal=g5', 'g5', marked('g5')); await wheel(0); const y = await steady('g5'), b = await to(PRO + '&goal=g5&keys', 'g5', (f) => f.keys === 'g:g5'), z = await steady('g5'), c = await to(PRO + '&goal=g5', 'g5', (f) => f.keys === '' && f.named === 'g5'), f = await steady('g5'); return a === true && !y.whole && b === true && c === true && z.at === y.at && f.at === y.at || [a, y, b, z, c, f]; });
      // 7: what was sent
      await M('M7: through all of it no select was posted, no change but the two asked for by hand, the page never changed its address or loaded again, and there was no script error', async () => { await hash(PRO + '&goal=g3&keys'); await P.pause(400); const f = await S(), a = asked(P, H); return !H.selects.length && H.changes.length === 2 && f.same && f.hash === PRO + '&goal=g3&keys' && a.ok && quiet(P) || [H.selects, H.changes, f, a, P.log]; });
      await M('M7: a move of the person\u2019s out of the project posts its select as before, naming a project alone', async () => { const n = H.selects.length; await P.key('Escape'); const a = await met((f) => f.screen === 'line'); await P.pause(300); return a === true && JSON.stringify(H.selects.slice(n)) === '[{"node":"cobble","open":false}]' || [a, H.selects.slice(n)]; });
      // the page opened at such an address: the sessions come after the record, and make the project's own card longer
      await P.close(); ({ H, P } = await start('?a=1' + PRO + '&goal=g6&keys'));
      await M('M1: a page opened at #project=cobble&open&goal=g6&keys shows it marked, in sight and with the keys, also once the sessions have come', async () => { const a = await met((f) => marked('g6')(f) && f.keys === 'g:g6' && f.sessions === 1, 'g6'), f = await steady('g6'); return a === true && marked('g6')(f) && !H.selects.length && quiet(P) || [a, f, H.selects, P.log]; });
    } finally { await P.close(); }
  }, true);

  // ------------------------------------------------------------------------------------------------ a card's decision page, beside the Queue
  // The channel answers the verb open as Ship of Tools does: with embed, an address of the page's own origin, the only one that
  // answers from then on (one page at a time), served in a sandbox. The framed page tells the frame it is in that it runs.
  for (const [size, beside] of [[[1280, 720], true], [[1366, 768], true], [[760, 700], false]]) part('Q', `a decision page beside the Queue, at ${size.join('x')}`, async () => {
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
      if (!all) return;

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
      await ctrl('ArrowUp'); await ctrl('ArrowRight'); await shown('trays'); await P.click('#queue-page iframe'); const kept = H.rows; H.rows = H.rows.filter((x) => x.handle !== 'b-page'); const says = await until(P, `document.getElementById('queue-page-line').textContent === 'This question has ended: its session is gone.' && !document.getElementById('queue-page-line').hidden`, 6000); s = await S(); const stood = s.open && s.frames === 1 && s.current === 'b-page'; await P.click('#queue-page-close'); const went = await shut(); s = await S();
      ok(says && stood && went && s.queue && s.current === 'c-none' && s.keysIn === 'card', 'Q: the page of a card that vanishes stays and says that its question has ended; once it is shut the card goes, and the keys are on the next card', JSON.stringify([says, stood, s]));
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
  }, true);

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
    const start = async (mode = 'shared', hash = '', held = [], rows = ALL, first = '') => {
      const H = hub(), stops = {}, asks = [], replies = []; let at = ''; H.rows = rows; H.mode = mode;
      const stop = (verb) => { let go; const p = new Promise((ok) => { go = ok; }); stops[verb] = p; return () => { delete stops[verb]; go(); }; }, go = Object.fromEntries(held.map((v) => [v, stop(v)]));
      const channel = async (q) => {
        const v = q && q.verb; if (stops[v]) { if (v === 'reply') replies.push(q); await stops[v]; if (v === 'reply') replies.pop(); }
        if (v === 'open') { asks.push(q); at = `/embed-${asks.length}/${H.rows.find((x) => x.handle === q.handle).page.split('/').pop()}`; return [200, { ok: true, url: at }]; }
        if (v === 'reply') { replies.push(q); if (H.wait) await H.wait; const r = H.receipt ? H.receipt() : { outcome: 'sent' }; return r === 'late' ? [503, { ok: false, code: 'handler_timeout', error: 'Ship of Tools is slow.' }] : r === 'scope' ? [403, { ok: false, code: 'no_reply_scope', error: 'This address may not answer.' }] : !r ? [500, { ok: false, error: 'It did not work.' }] : [200, { ok: true, receipt: { request_id: q.request_id, handle: q.handle, ...r } }]; }
        const a = H.channel(q); if (v === 'states' && H.late && a[1]) a[1].replies = H.late; return a;
      };
      // its file: H.sheet, words it says of itself; H.print, a change in it; H.figure, a file of its own that it shows; H.ended, an address that answers no more
      const pages = (u) => (u === H.ended ? null : H.figure && u.endsWith('/figure.svg') ? H.figure : u === at ? `<!DOCTYPE html><title>x</title><style>body{height:3000px}</style><h1>An invented page</h1><!-- ${H.print || ''} -->${H.figure ? '<img src="figure.svg" alt="">' : ''}<script>const got = [], say = (x) => parent.postMessage(x, '*'); addEventListener('message', (e) => { got.push(e.data); say('got ' + JSON.stringify(e.data)); }); say('shown ' + ${JSON.stringify(u.split('/').pop() + (H.sheet || ''))});</script>` : null);
      const P = await open({ dir: build, file: PAGE + (hash ? '?a=1' + hash : ''), size, channel, pages, first });
      const S = () => P.evaluate(`(() => { const $ = (s) => document.querySelector(s), seen = (e) => !!e && e.getClientRects().length > 0, box = (e) => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.right, r.bottom].map(Math.round); };
        const d = $('#queue-drawer'), pane = $('#queue-page'), room = $('#queue-room'), a = document.activeElement, q = [...d.querySelectorAll('.q')], c = d.querySelector('.q.current'), f = pane.querySelector('iframe');
        return { queue: seen(d), drawer: box(d), cards: q.filter(seen).map((x) => x.dataset.handle).join(), current: c ? c.dataset.handle : '', x: seen($('#queue-close')), bar: seen($('.cd-bar')), projects: [...document.querySelectorAll('.cd-card')].filter(seen).length, note: seen($('#cards-note')),
          sandbox: seen($('#cards-sandbox')), pane: seen(pane) ? box(pane) : null, frames: document.querySelectorAll('iframe').length, same: !!f && f.same === true, line: seen(room) ? room.textContent : '', lineAt: seen(room) ? box(room) : null, top: seen($('#queue-source')) ? $('#queue-source').textContent : '', none: seen($('#queue-empty')) ? $('#queue-empty').textContent : '',
          keys: c && c.contains(a) ? 'card' : d.contains(a) ? 'queue' : a === document.body ? 'nowhere' : a.closest('#cards-stage') ? 'layout' : a.closest('#cards-sandbox') ? 'sandbox' : 'page', kb: document.querySelectorAll('.cd-kb').length, screen: $('#cards-stage').dataset.screen || '', h1: ($('.cd-surface h1') || {}).textContent || '', tasks: !!$('.cd-drawer.open'), list: !!$('.cd-keys'),
          typed: Object.fromEntries(q.map((x) => [x.dataset.handle, x.querySelector('.reply input').value]).filter((x) => x[1])), ticked: q.filter((x) => x.querySelector('.ack input').checked).map((x) => x.dataset.handle).join(), says: Object.fromEntries(q.map((x) => [x.dataset.handle, x.querySelector('.feedback').textContent]).filter((x) => x[1])), results: Object.fromEntries(q.map((x) => [x.dataset.handle, x.querySelector('.result').textContent]).filter((x) => x[1])),
          told: Object.fromEntries(q.map((x) => [x.dataset.handle, seen(x.querySelector('.told')) ? x.querySelector('.told').textContent : '']).filter((x) => x[1])), notice: Object.fromEntries(q.map((x) => [x.dataset.handle, seen(x.querySelector('.notice:not(.told)')) ? x.querySelector('.notice:not(.told)').textContent : '']).filter((x) => x[1])), asked: Object.fromEntries(q.map((x) => [x.dataset.handle, x.querySelector('p').textContent])), stamps: Object.fromEntries(q.map((x) => [x.dataset.handle, x.querySelector('.who .s').textContent])),
          on: a.matches('.reply input') ? 'reply' : a.matches('.ack input') ? 'I understand' : a.tagName === 'BUTTON' ? a.textContent : a.tagName, scroll: $('#queue-body').scrollTop,
          title: document.title.replace(/ \\(arrows:.*$/, '') === document.title ? '' : document.title.slice(document.title.indexOf(' (arrows:')), heard: window.__heard || [], hash: location.hash, count: ($('.lq-n') || {}).textContent, waits: q.filter((x) => /waiting since/.test(x.querySelector('.who .s').innerText)).map((x) => x.dataset.handle).join(), takes: q.filter((x) => { const i = x.querySelector('.reply input'); return !i.disabled && i.getAttribute('aria-disabled') === 'false' && getComputedStyle(i).opacity === '1'; }).map((x) => x.dataset.handle).join(), foot: seen($('#queue-page-line')) ? $('#queue-page-line').textContent : '', answers: q.filter((x) => { const o = x.querySelector('.opt'); return seen(o) && o.getAttribute('aria-disabled') === 'false' && getComputedStyle(o).opacity === '1'; }).map((x) => x.dataset.handle).join() }; })()`);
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
    part('K1 K2 K3 K4 K5 K6 K7 K8 K9 K10', 'one page through all of it' + how, async () => {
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
            await hash(h); await met((f) => (h.startsWith('#queue') ? !f.bar : f.bar)); if (!(await S()).queue) await P.key('q'); await ctrl(P, 'ArrowUp'); await ctrl(P, 'ArrowUp'); await ctrl(P, 'ArrowUp'); if (!(await S()).frames) await P.evaluate(`__heard.length = 0; true`); await ctrl(P, 'ArrowRight'); const a = await met((f) => f.frames === 1 && f.current === 'beds' && f.heard.at(-1) === 'shown beds.html');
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
    }, true);
    // 8: with no workspace joined, and before anything has answered
    part('K8', 'no workspace joined' + how, async () => {
      const { P, H, met, S } = await start('not_joined', '#queue&keys');
      try { await K('K8: with no workspace joined, opened with #queue&keys: every question, with the keys, and a page is shown', async () => { const a = await met((f) => alone(f, EVERY) && f.keys === 'card'); await ctrl(P, 'ArrowRight'); const b = await met((f) => f.heard.at(-1) === 'shown beds.html' && f.frames === 1); return a === true && b === true && H.reads > 0 && quiet(P) || [a, b, H.reads, await S(), P.log]; }); } finally { await P.close(); }
    });
    part('K8', 'before anything has answered' + how, async () => {
      const { P, met, go, hash } = await start('shared', '#queue=ws-1&keys', ['states', 'shared.read']);
      try {
        const asking = (f) => alone(f, '') && /^Asking Ship of Tools/.test(f.none) && !/othing waits/.test(f.top + f.none);
        await K('K8: before the first answer it says that it is asking Ship of Tools, and not that nothing waits, for one session and for all', async () => { const a = await met(asking); await hash('#queue&keys'); const b = await met(asking); return a === true && b === true || [a, b]; });
        await K('K8: the questions are there before the first read of the record has answered', async () => { go.states(); const a = await met((f) => alone(f, EVERY) && f.current === 'beds' && f.keys === 'card'); return a === true && !(await P.evaluate(`ProjectsPage.state().drawn`)) || a; });
        await K('K8: and once it has, the Queue stays as it is, and another head shows the projects', async () => { go['shared.read'](); const z = await until(P, `ProjectsPage.state().drawn`), a = await met((f) => alone(f, EVERY) && f.keys === 'card'); await hash('#projects&keys'); const b = await met((f) => f.bar && f.projects === 2 && !f.queue && f.keys === 'layout'); return z && a === true && b === true && quiet(P) || [z, a, b, P.log]; });
      } finally { go.states(); go['shared.read'](); await P.close(); }
    });
    // 11: keys that were not meant for the Queue. Three questions, each with (a) yes and (b) no and a decision page; each check has a page of its own
    {
      const THREE = ['ash', 'birch', 'cedar'].map((h, i) => row(h, 'ws-' + (i + 1), 'Cobble survey', `Is the ${h} bed right? Options: (a) yes; (b) no. Recommend (a).`, { page: `/survey/${h}.html` })), NAMES = 'ash,birch,cedar', GONE = 'The question you were answering is gone: press Ctrl+\u2191 or Ctrl+\u2193 to go on.';
      const stray = (what, hash, run) => part('K11', what + how, () => K('K11: ' + what, async () => { const X = await start('shared', hash, [], THREE, SOON); try {
        const keys = async (...ks) => { for (const k of ks) { await X.P.key(k); await X.P.pause(20); } }, sent = async () => { await X.P.pause(500); return X.replies.map((q) => q.handle + ' ' + q.text).join(); };
        // the caret in the reply of the first card, words typed there, the card gone meanwhile, and the keys on the next
        const goes = async () => { await X.P.click(X.reply('ash')); await keys(...'use the'); X.H.rows = THREE.slice(1); return X.met((f) => f.cards === 'birch,cedar' && f.current === 'birch' && f.keys === 'card'); };
        return await run({ ...X, keys, sent, goes, card: (h) => X.met((f) => f.current === h && f.keys === 'card') }); } finally { await X.P.close(); } }));
      stray('Enter, Tab and Enter, Space, and d right after #queue=<session> opened send nothing, and nothing after #queue opened over it', '#projects&keys', async ({ hash, card, keys, sent, met }) => { const out = [];
        for (const ks of [['Enter'], ['Tab', 'Enter'], [' '], ['d']]) { await hash('#queue=ws-1&keys'); const a = await card('ash'); await keys(...ks); const n = await sent(); await hash('#queue&keys'); await met((f) => f.cards === NAMES); await keys(...ks); out.push([ks.join(), a === true && !n && !(await sent())]); await hash('#projects&keys'); await met((f) => f.bar); }
        return out.every((x) => x[1]) || out; });
      stray('the same in the drawer of the Projects view, after Q, and in a page that was opened on #queue&keys', '#queue&keys', async ({ hash, card, keys, sent, met, P }) => { const a = await card('ash'); await keys('Enter', 'd', 'Tab', 'Enter'); const n = await sent(); await hash('#projects&keys'); await met((f) => f.bar && f.keys === 'layout'); await P.key('q'); const b = await card('ash'); await keys('Enter', 'd', 'Tab', 'Enter'); const m = await sent(); return a === true && b === true && !n && !m || [a, b, n, m]; });
      stray('Enter after 1.1 s with no key answers, once; a key pressed before that starts the second again', '#queue&keys', async ({ card, keys, sent, P }) => { await card('ash'); for (let i = 0; i < 3; i++) { await keys('Enter'); await P.pause(600); } await keys('x', 'Enter'); const n = await sent(); await P.pause(700); await keys('Enter'); const m = await sent(); return !n && m === 'ash (a) yes' || [n, m]; });
      stray('Ctrl+Down moves to the next card, where Enter answers at once', '#queue&keys', async ({ card, keys, sent, P }) => { await card('ash'); await keys('Enter'); await P.key('ArrowDown', { ctrl: true }); await keys('Enter'); const n = await sent(); return n === 'birch (a) yes' || n; });
      stray('Ctrl+V does not end the second, and a click answers at once', '#queue&keys', async ({ card, keys, sent, P }) => { await card('ash'); await P.key('v', { ctrl: true }); await keys('Enter', 'd'); const n = await sent(); await P.key('v', { ctrl: true }); await keys('Enter'); await P.click('#queue-drawer .q[data-handle="ash"] .opt:nth-child(2)'); const m = await sent(); return !n && m === 'ash (b) no' || [n, m]; });
      stray('Ctrl+\u2192 and Ctrl+\u2190 open and shut the decision page as ever and do not end the second', '#queue&keys', async ({ card, keys, sent, asks, met, P }) => { await card('ash'); await P.key('ArrowRight', { ctrl: true }); await keys('Enter', 'd'); await P.key('ArrowLeft', { ctrl: true }); await keys('Enter', 'd'); const n = await sent(), a = await met((f) => !f.pane && !f.frames && f.current === 'ash'); return !n && asks.length === 1 && a === true || [n, asks, a]; });
      stray('a half typed reply is not sent by Enter after the Queue is opened again; letters go in, and Enter sends it a second after the last', '#queue=ws-1&keys', async ({ hash, card, keys, sent, met, reply, P }) => { await card('ash'); await P.click(reply('ash')); await P.type('do not merge unl'); await hash('#projects&keys'); await met((f) => f.bar); await hash('#queue=ws-1&keys'); const a = await card('ash'); await keys('Enter', 'e', 's', 's', ' ', 'd', 'r', 'y', 'Enter'); const n = await sent(), f = await met((x) => x.typed.ash === 'do not merge unless dry', 1000); await P.pause(700); await keys('Enter'); const m = await sent(); return a === true && !n && f === true && m === 'ash do not merge unless dry' || [a, n, f, m]; });
      stray('the page loaded again while a reply is typed: the rest of the typing sends nothing', '#queue&keys', async ({ card, keys, sent, reply, P }) => { await card('ash'); await P.click(reply('ash')); await keys(...'add the '); await P.evaluate('window.__old = 1; setTimeout(() => location.reload(), 0); true'); await until(P, `!window.__old && !!document.querySelector('#queue-drawer .q.current') && document.querySelector('#queue-drawer .q.current').contains(document.activeElement)`); await keys(...'dead reeds and a pad'); await keys('Enter'); const n = await sent(), f = await card('ash'); return !n && f === true || [n, f]; });
      for (const wait of [0, 1500]) stray(`the card goes while its reply is typed: what is typed on${wait ? ', 1.5 s later,' : ''} answers and dismisses nothing, and the next card says why`, '#queue&keys', async ({ goes, keys, sent, S, P }) => { const a = await goes(); await P.pause(wait); await keys(...'dry bed and a 2'); await keys('Tab', 'Enter'); await P.pause(wait); await keys('d', 'Enter'); const n = await sent(), f = await S(); return a === true && !n && f.cards === 'birch,cedar' && f.keys === 'card' && JSON.stringify(f.told) === JSON.stringify({ birch: GONE }) || [a, n, f]; });
      stray('the same in the drawer: Q, T, N and ? of what is typed on neither close the Queue nor reach the layout', '#projects&keys', async ({ goes, card, keys, sent, S, P }) => { await P.key('q'); await card('ash'); const a = await goes(); await P.pause(1500); await keys(...'quit t n?d', 'Enter'); const n = await sent(), f = await S(); return a === true && !n && f.queue && f.cards === 'birch,cedar' && f.keys === 'card' && !f.tasks && !f.list && f.told.birch === GONE || [a, n, f]; });
      stray('after a card went under its reply, Ctrl+V changes nothing, and a click answers at once', '#queue&keys', async ({ goes, keys, sent, S, P }) => { const a = await goes(); await P.key('v', { ctrl: true }); await P.pause(1200); await keys('d', 'Enter'); const n = await sent(); await P.click('#queue-drawer .q[data-handle="birch"] .opt:nth-child(2)'); const m = await sent(), f = await S(); return a === true && !n && m === 'birch (b) no' && !Object.values(f.told).includes(GONE) || [a, n, m, f]; });
      stray('nor do they after a card went under its reply: the words stay on the card, and a pause changes nothing', '#queue&keys', async ({ goes, keys, sent, S, met, P }) => { const a = await goes(); await P.key('ArrowRight', { ctrl: true }); const b = await met((f) => f.frames === 1); await P.pause(1200); await keys('d', 'Enter'); const n = await sent(); await P.key('ArrowLeft', { ctrl: true }); const c = await met((f) => !f.frames); await P.pause(1200); await keys('d', 'Enter'); const m = await sent(), f = await S(); await P.key('ArrowDown', { ctrl: true }); await keys('Enter'); const l = await sent(); return [a, b, c].every((x) => x === true) && !n && !m && f.told.birch === GONE && l === 'cedar (a) yes' || [a, b, c, n, m, f.told, l]; });
      for (const [what, press, text] of [['Ctrl+Down', (P) => P.key('ArrowDown', { ctrl: true }), 'cedar (a) yes'], ['Escape', (P) => P.key('Escape'), 'birch (a) yes']]) stray(`after a card went under its reply, ${what} takes the words off the card and Enter answers at once`, '#queue&keys', async ({ goes, keys, sent, S, P }) => { const a = await goes(); await P.pause(1200); await keys('Enter'); const n = await sent(), f = await S(); await press(P); await keys('Enter'); const g = await S(), m = await sent(); return a === true && !n && f.told.birch === GONE && !Object.values(g.told).includes(GONE) && m === text || [a, n, f.told, g.told, m]; });
      stray('a held Enter answers one question and no more, and a held Space, Enter or d none', '#queue&keys', async ({ card, sent, P }) => { await card('ash'); await P.pause(1100); await P.key('Enter'); for (let i = 0; i < 25; i++) await P.key('Enter', { repeat: true }); const n = await sent(); await P.pause(1100); await P.key('ArrowDown', { ctrl: true }); for (const k of ['Enter', ' ', 'd']) for (let i = 0; i < 3; i++) await P.key(k, { repeat: true }); const m = await sent(); return n === 'ash (a) yes' && m === n || [n, m]; });
      stray('after a typed reply is sent, the keys that follow answer nothing on the next card, which says nothing of a question gone', '#queue&keys', async ({ card, keys, sent, S, reply, P }) => { await card('ash'); await P.click(reply('ash')); await P.type('yes'); await P.key('Enter'); const a = await card('birch'); await keys('Enter', 'd', 'Tab', 'Enter'); const n = await sent(), f = await S(); return a === true && n === 'ash yes' && f.current === 'birch' && !Object.values(f.told).includes(GONE) || [a, n, f]; });
    }
    // 12: the Queue's smaller points. Eight questions, more than the column holds; each check has a page of its own
    {
      const opts = (h, more = {}, ask = `Is the ${h} bed right? Options: (a) yes; (b) no. Recommend (a).`) => row(h, 'ws-' + NAMES.indexOf(h), 'Cobble survey', ask, { page: `/survey/${h}.html`, recommend: (/Recommend \((\w)\)/.exec(more.question || ask) || [])[1], ...more }), NAMES = ['alder', 'beech', 'cherry', 'dogwood', 'elder', 'fir', 'gorse', 'hazel'], ROWS = NAMES.map((h) => opts(h));
      const CHANGED = 'The question changed; read it again.', GONE = 'The question you were answering is gone: press Ctrl+\u2191 or Ctrl+\u2193 to go on.', scroll = (by, dir) => 'got ' + JSON.stringify({ type: 'sot-scroll', by, dir }), all = (...xs) => xs.every((x) => x === true) || xs;
      const small = (what, hash, rows, run, n = 12, long = false) => part('K' + n, what + how, () => K('K' + n + ': ' + what, async () => { const X = await start('shared', hash, [], rows, long ? '' : SOON); try {
        const keys = async (...ks) => { for (const k of ks) { await X.P.key(k); await X.P.pause(20); } }, sent = async () => { await X.P.pause(500); return X.replies.map((q) => q.handle + ' ' + q.text).join(); };
        // the card is current and the keys are on that control of it (on: the start of its words); quiet: and the first second is over
        const at = (h, on = '') => X.met((f) => f.current === h && f.keys === 'card' && f.on.startsWith(on)), rest = async (h, on) => { const a = await at(h, on); await X.P.pause(1100); return a; };
        const near = (h) => X.P.evaluate(`(() => { const r = document.querySelector('#queue-drawer .q[data-handle="${h}"]').getBoundingClientRect(), b = document.getElementById('queue-body').getBoundingClientRect(); return r.bottom > b.top + 40 && r.top < b.bottom - 40; })()`);
        return await run({ ...X, keys, sent, at, rest, near, says: (h, words) => X.met((f) => (f.told[h] || '') === words) }); } finally { await X.P.close(); } }), long);
      // Space, with a page shown
      for (const [where, h] of [['with the Queue alone', '#queue&keys'], ['in the drawer of the Projects view', '#projects&keys']]) small(`${where}, Space with a page shown scrolls it by a page and Shift+Space back, from an answer, from another button and after a click into the page, and presses none; Enter presses the one it is on`, h, ROWS, async ({ P, met, at, sent, S }) => {
        if (h !== '#queue&keys') await P.key('q'); const a = await at('alder', 'a yes'); await ctrl(P, 'ArrowRight'); const b = await met((f) => f.heard.at(-1) === 'shown alder.html'); await P.pause(1100); await P.evaluate(`__heard.length = 0; true`);
        await P.key(' '); await P.key(' ', { shift: true }); await P.evaluate(`[...document.querySelectorAll('.q.current .acts button')].at(-1).focus(); true`); const on = (await S()).on; await P.key(' '); await P.click('#queue-page iframe'); await P.pause(1500); await P.key(' ');
        const c = await met((f) => JSON.stringify(f.heard) === JSON.stringify([scroll('page', 1), scroll('page', -1), scroll('page', 1), scroll('page', 1)]), 2000), n = await sent(); await P.evaluate(`document.querySelector('.q.current .opt').focus(); true`); await P.key('Enter'); const m = await sent(); return all(a, b, c, on.startsWith('Dismiss') || on, !n || n, m === 'alder (a) yes' || m); });
      small('and in a reply it types, on \u201cI understand\u201d it ticks, and with no page shown it presses the button it is on', '#queue&keys', [opts('alder', { question: 'Merge the sheets? Irreversible: the old sheets go. Options: (a) merge; (b) wait. Recommend (b).' }), ...ROWS.slice(1)], async ({ P, met, at, sent, reply, rest }) => {
        const a = await rest('alder', 'I understand'); await ctrl(P, 'ArrowRight'); const b = await met((f) => f.heard.at(-1) === 'shown alder.html'); await P.evaluate(`__heard.length = 0; true`); await P.key(' '); const c = await met((f) => f.ticked === 'alder'); await P.click(reply('alder')); await P.type('not'); await P.key(' '); await P.type('yet'); const d = await met((f) => f.typed.alder === 'not yet' && !f.heard.length);
        await P.evaluate(`document.querySelector('.q.current .opt').focus(); true`); await P.key(' '); const e = await met((f) => f.heard.join() === scroll('page', 1), 2000), n = await sent(); await ctrl(P, 'ArrowLeft'); await met((f) => !f.frames); await P.pause(1100); await P.evaluate(`document.querySelector('.q.current .opt').focus(); true`); await P.key(' '); const m = await sent(); return all(a, b, c, d, e, !n || n, m === 'alder (a) merge' || m); });
      // the drawer, left for the Queue alone and come back to
      small('the drawer left at its last card and come back to from the Queue alone: that card is current, the drawer is scrolled as it was, and the keys are where they were', '#projects&keys', ROWS, async ({ P, S, at, hash, met, near }) => { await P.key('q'); await at('alder'); for (let i = 0; i < 8; i++) await ctrl(P, 'ArrowDown'); await P.key('Tab'); const a = await at('hazel', 'b no'); await P.pause(200); const was = await S(); await hash('#queue&keys'); const b = await met((f) => alone(f, NAMES.join())); await hash('#queue=ws-2&keys'); const c = await met((f) => alone(f, 'cherry')); await hash('#projects&keys'); const d = await met((f) => f.bar && f.queue && f.current === 'hazel' && f.keys === 'card'); await P.pause(300); const is = await S(); return all(a, b, c, d, was.scroll > 200 || was.scroll, Math.abs(is.scroll - was.scroll) < 2 || [was.scroll, is.scroll], is.on === 'b no' || is.on, await near('hazel')); });
      small('and left with words typed on its second card: that card is current, with its words and the keys in them', '#projects&keys', ROWS, async ({ P, S, at, hash, met, near, reply }) => { await P.key('q'); await at('alder'); await P.click(reply('beech')); await P.type('the red one'); const was = await S(); await hash('#queue&keys'); const a = await met((f) => alone(f, NAMES.join())); await hash('#queue=ws-5&keys'); const b = await met((f) => alone(f, 'fir')); await hash('#projects&keys'); const c = await met((f) => f.bar && f.queue && f.current === 'beech' && f.keys === 'card' && f.on === 'reply' && f.typed.beech === 'the red one'); const is = await S(); return all(a, b, c, Math.abs(is.scroll - was.scroll) < 2 || [was.scroll, is.scroll], await near('beech')); });
      small('a card moved to in the Queue alone is the current one in the drawer, in sight; where the drawer does not show it, the one that was is', '#projects&keys', [...ROWS.slice(0, 7), opts('hazel', { repo: 'Empty plot' })], async ({ P, at, hash, met, near }) => { await P.key('q'); await at('alder'); await ctrl(P, 'ArrowDown'); await at('beech'); await hash('#queue&keys'); await met((f) => alone(f, NAMES.join())); for (let i = 0; i < 4; i++) await ctrl(P, 'ArrowDown'); const a = await at('fir'); await hash('#projects&keys'); const b = await met((f) => f.bar && f.queue && f.current === 'fir' && f.keys === 'card'), c = await near('fir');
        await hash('#project=cobble&open&keys'); const d = await met((f) => f.screen === 'project' && f.queue && f.cards === NAMES.slice(0, 7).join() && f.current === 'fir'); await hash('#queue&keys'); await met((f) => alone(f, NAMES.join())); await ctrl(P, 'ArrowDown'); await ctrl(P, 'ArrowDown'); const e = await at('hazel'); await hash('#project=cobble&open&keys'); const g = await met((f) => f.screen === 'project' && f.cards === NAMES.slice(0, 7).join() && f.current === 'fir'); return all(a, b, c, d, e, g, await near('fir')); });
      // the words after Go to
      const goTo = `[...document.querySelectorAll('.q.current .acts button')].find((x) => x.textContent === 'Go to').click(); true`, opened = 'Opening alder in Ship of Tools';
      small('the words after Go to name the session as the head of its card does, and are gone when the Queue is shown again: at another head, with the keys back, and in the drawer', '#queue&keys', ROWS, async ({ P, H, at, hash, met }) => { const out = [], none = (f) => f.queue && !Object.keys(f.says).length; await at('alder');
        for (const [away, back] of [['#projects&keys', '#queue&keys'], ['#queue', '#queue&keys'], ['#queue=ws-0&keys', '#queue&keys']]) { await P.evaluate(goTo); const a = await met((f) => f.says.alder === opened, 2000); await hash(away); await P.pause(300); await hash(back); out.push(a, await met((f) => none(f) && f.cards === NAMES.join(), 1500)); }
        await hash('#projects&keys'); await met((f) => f.bar); await P.key('q'); await at('alder'); await P.evaluate(goTo); const c = await met((f) => f.says.alder === opened, 2000); await P.key('q'); await P.key('q'); const d = await met((f) => none(f) && f.keys === 'card', 1500); return all(...out, c, d, H.goto.length === 4 || H.goto); });
      small('an answer on its way and a refusal keep their words when the Queue is shown again', '#queue&keys', ROWS, async ({ P, H, stop, hash, met, rest }) => { const free = stop('reply'); await rest('alder', 'a yes'); H.receipt = () => ({ outcome: 'refused', detail: 'draft' }); await P.key('Enter'); const a = await met((f) => /^Sending/.test(f.says.alder || '')); await hash('#projects&keys'); await met((f) => f.bar); await hash('#queue&keys'); const b = await met((f) => f.queue && /^Sending/.test(f.says.alder || ''), 1500); free(); const c = await met((f) => /^Not sent:/.test(f.notice.alder || '')); await hash('#projects&keys'); await met((f) => f.bar); await hash('#queue&keys'); await P.pause(300); const d = await met((f) => f.queue && /^Not sent:/.test(f.notice.alder || ''), 1500); return all(a, b, c, d); });
      // a question that changes under the person's keys
      const other = (h, stamp) => opts(h, { status_at: stamp }, `May the ${h} bed be cleared? Options: (a) clear it; (b) leave it. Recommend (b).`), LATER = '2030-03-04T08:30:00-07:00';
      small('the question of the current card changes while a reply to it is typed: Enter answers nothing, the card says so, the words and the caret stay, and a second later Enter sends', '#queue&keys', ROWS, async ({ P, H, at, keys, sent, says, reply, met }) => { await at('alder'); await P.click(reply('alder')); await keys(...'use'); H.rows = [other('alder', LATER), ...ROWS.slice(1)]; const a = await met((f) => /cleared/.test(f.asked.alder)); await keys(' ', 'i', 't', 'Enter'); const n = await sent(), b = await says('alder', CHANGED), c = await met((f) => f.typed.alder === 'use it' && f.on === 'reply', 1000); await P.pause(800); await keys('Enter'); const m = await sent(); return all(a, !n || n, b, c, m === 'alder use it' || m); });
      small('and while the keys are on an answer of it: Enter, Space and D answer nothing, and a second later Enter answers what is asked now', '#queue&keys', ROWS, async ({ P, H, rest, keys, sent, says, met }) => { const z = await rest('alder', 'a yes'); H.rows = [other('alder', LATER), ...ROWS.slice(1)]; const a = await met((f) => /cleared/.test(f.asked.alder)); await keys('Enter', ' ', 'd'); const n = await sent(), b = await says('alder', CHANGED); await P.pause(1100); await keys('Enter'); const m = await sent(); return all(z, a, !n || n, b, m === 'alder (b) leave it' || m); });
      small('the same question stamped again is no change, and the question of a card without the keys changes with no word: Enter answers at once', '#queue&keys', ROWS, async ({ P, H, rest, keys, sent, S, met }) => { const z = await rest('alder', 'a yes'), n0 = H.posts.filter((x) => x && x.verb === 'states').length; H.rows = [opts('alder', { status_at: LATER }), other('beech', LATER), ...ROWS.slice(2)]; const a = await met((f) => /cleared/.test(f.asked.beech)), f = await S(); await keys('Enter'); const m = await sent(); return all(z, a, !Object.keys(f.told).length || f.told, f.on.startsWith('a yes') || f.on, m === 'alder (a) yes' || m, H.posts.filter((x) => x && x.verb === 'states').length > n0); });
      // an answer that was sent
      small('a question asked again after its answer was sent says nothing of that answer, whether it is stamped again as it was or asked while the answer was on its way', '#queue&keys', ROWS, async ({ P, H, rest, keys, met, stop, sent, S }) => { const z = await rest('alder', 'a yes'); await keys('Enter'); const a = await met((f) => f.cards === NAMES.slice(1).join()); H.rows = [opts('alder', { status_at: LATER }), ...ROWS.slice(1)]; const b = await met((f) => f.cards === NAMES.join()), r1 = (await S()).results;
        await ctrl(P, 'ArrowUp'); await ctrl(P, 'ArrowDown'); const y = await met((f) => f.current === 'beech'), free = stop('reply'); await keys('Enter'); const c = await met((f) => /^Sending/.test(f.says.beech || '')); H.rows = [H.rows[0], other('beech', LATER), ...ROWS.slice(2)]; const d = await met((f) => /cleared/.test(f.asked.beech)); free(); const m = await sent(), f = await S(); return all(z, a, b, !Object.keys(r1).length || r1, y, c, d, m === 'alder (a) yes,beech (a) yes' || m, !Object.keys(f.results).length && !f.says.beech || [f.results, f.says], f.told.beech === CHANGED || f.told); });
      small('an answer sent with no new question since still says so: a decision page asked for, and an answer the session has not picked up after 30 s', '#queue&keys', [opts('alder', { page: undefined }), ...ROWS.slice(1)], async ({ P, H, rest, keys, met }) => { const z = await rest('alder', 'a yes'); await P.evaluate(`[...document.querySelectorAll('.q.current .acts button')].find((x) => x.textContent === 'Make decision page').click(); true`); const a = await met((f) => f.results.alder === 'Sent to alder.'), n = H.posts.filter((x) => x && x.verb === 'states').length; await met(() => H.posts.filter((x) => x && x.verb === 'states').length > n + 1); const b = await met((f) => f.results.alder === 'Sent to alder.', 500);
        await ctrl(P, 'ArrowDown'); await keys('Enter'); const c = await met((f) => !f.cards.includes('beech')); await P.evaluate(`{ const now = Date.now; Date.now = () => now() + 31000; } true`); const d = await met((f) => f.cards.includes('beech') && f.results.beech === 'Sent to beech.'); return all(z, a, b, c, d); });
      // the look of what a card says
      small('the words that the question is gone, or changed, have the look of the card\u2019s other notices and not that of an answer sent', '#queue&keys', ROWS, async ({ P, H, at, rest, keys, met, says, reply }) => { const look = (h, s) => P.evaluate(`(() => { const e = document.querySelector('#queue-drawer .q[data-handle="${h}"] ${s}'), c = getComputedStyle(e); return [e.getClientRects().length > 0, c.color, c.backgroundColor, c.borderTopColor, c.borderTopWidth, c.fontSize].join('|'); })()`);
        await rest('alder', 'a yes'); H.receipt = () => ({ outcome: 'refused', detail: 'draft' }); await keys('Enter'); await met((f) => !!f.notice.alder); const want = await look('alder', '.notice:not(.told)'); H.rows = [other('alder', LATER), ...ROWS.slice(1)]; const a = await says('alder', CHANGED), one = await look('alder', '.told'); await P.click(reply('alder')); await keys('n', 'o'); H.rows = ROWS.slice(1); const b = await met((f) => f.current === 'beech' && f.keys === 'card'), c = await says('beech', GONE), two = await look('beech', '.told'); return all(a, b, c, /^true/.test(want) || want, one === want || [one, want], two === want || [two, want]); });
      small('while a card says that the question is gone, a click on an answer of the card below it answers', '#queue&keys', ROWS, async ({ P, H, at, keys, met, says, reply, sent }) => { await at('alder'); await P.click(reply('alder')); await keys('n', 'o'); H.rows = ROWS.slice(1); await met((f) => f.current === 'beech' && f.keys === 'card'); const a = await says('beech', GONE); await P.click('#queue-drawer .q[data-handle="cherry"] .opt:nth-child(2)'); const m = await sent(), b = await met((f) => !Object.keys(f.told).length, 1000); return all(a, m === 'cherry (b) no' || m, b); });
      // an answer that is not taken
      const NOT = [['refused, for text at the session\u2019s prompt', () => ({ outcome: 'refused', detail: 'draft' })], ['refused by an error of Ship of Tools', () => ({ outcome: 'error', error: 'The pane is closed.' })], ['answered with no word on whether it arrived', () => ({ outcome: 'unknown' })], ['failed, with no receipt', () => null]];
      small('an answer that is refused or fails leaves the keys on the button pressed: held down it sends nothing again, and pressed again it sends at once', '#queue&keys', ROWS, async ({ P, H, rest, keys, at, met, sent, replies }) => { const out = [await rest('alder', 'a yes')]; await keys('Tab'); out.push(await at('alder', 'b no')); let n = 0;
        for (const [what, receipt] of NOT) { H.receipt = receipt; await keys('Enter'); for (let i = 0; i < 6; i++) await P.key('Enter', { repeat: true }); const a = await met((f) => /^Not s(ent|ure)/.test(f.notice.alder || '') && f.on === 'b no', 2000); for (let i = 0; i < 6; i++) await P.key('Enter', { repeat: true }); await sent(); out.push(a === true && replies.length === ++n || [what, a, replies.length]); } return all(...out); });
      small('the same from the reply, whose words stay, and from Dismiss; where the answer is no longer possible the card has the keys', '#queue&keys', ROWS, async ({ P, H, rest, at, met, reply, replies }) => { const z = await rest('alder'); H.receipt = NOT[0][1]; await P.click(reply('alder')); await P.type('use it'); await P.key('Enter'); const a = await met((f) => /^Not sent/.test(f.notice.alder || '') && f.on === 'reply' && f.typed.alder === 'use it', 2000); await P.key('Enter'); await P.pause(400); const n = replies.length; await P.evaluate(`[...document.querySelectorAll('.q.current .acts button')].at(-1).focus(); true`); await P.key('Enter'); const b = await met((f) => /^Not sent/.test(f.notice.alder || '') && f.on.startsWith('Dismiss'), 2000); await P.pause(300);
        H.receipt = () => 'scope'; await P.key('Enter'); const c = await met((f) => f.current === 'alder' && f.keys === 'card' && f.on.startsWith('Go to'), 2000); return all(z, a, n === 2 || n, b, c, replies.length === 4 || replies.length); });
      small('and leaves them where the person has gone meanwhile', '#queue&keys', ROWS, async ({ P, H, rest, at, met, stop }) => { const z = await rest('alder', 'a yes'); H.receipt = NOT[0][1]; const free = stop('reply'); await P.key('Enter'); await met((f) => /^Sending/.test(f.says.alder || '')); await ctrl(P, 'ArrowDown'); const a = await at('beech', 'a yes'); free(); const b = await met((f) => /^Not sent/.test(f.notice.alder || '')); await P.pause(300); const c = await met((f) => f.current === 'beech' && f.keys === 'card' && f.on.startsWith('a yes'), 500); return all(z, a, b, c); });
      small('an answer refused only later, after “Checking…”, gives the button its keys back, and leaves them on another button of the card the person went to meanwhile', '#queue&keys', ROWS, async ({ P, H, rest, at, met, keys, replies }) => { const out = [await rest('alder', 'a yes')], late = () => { const q = replies.at(-1); H.late = [{ request_id: q.request_id, handle: q.handle, outcome: 'refused', detail: 'draft' }]; }; H.receipt = () => 'late';
        for (const [go, on] of [[[], 'a yes'], [['Tab'], 'Go to']]) { await keys('Enter'); out.push(await met((f) => /^Checking/.test(f.says.alder || ''))); await keys(...go); late(); out.push(await met((f) => /^Not sent/.test(f.notice.alder || '') && f.keys === 'card'), await at('alder', on)); await P.pause(200); out.push((await at('alder', on)) === true && replies.length === (go.length ? 2 : 1)); } return all(...out); });
      // which answer the keys start on
      const PICK = [opts('alder', {}, 'Which map? Options: (a) the old; (b) the new. Recommend (b).'), opts('beech', {}, 'Which tray? Options: (a) the left; (b) the right.'), opts('cherry', {}, 'Merge the sheets? Irreversible: the old sheets go. Options: (a) merge; (b) wait. Recommend (b).'), opts('dogwood', {}, 'Which bed? Options: (a) north; (b) south; (c) east. Recommend (c).')];
      small('the keys start on the answer a card recommends, on the first where none is, and on \u201cI understand\u201d while that is not ticked: as it opens, and by Ctrl+Down and Ctrl+Up; Tab goes on in the order of the card', '#queue&keys', PICK, async ({ P, at, rest }) => { const out = [await rest('alder', 'b the new')]; await P.key('Tab'); out.push(await at('alder', 'Go to')); for (const [k, h, on] of [['ArrowDown', 'beech', 'a the left'], ['ArrowDown', 'cherry', 'I understand'], ['ArrowDown', 'dogwood', 'c east'], ['ArrowUp', 'cherry', 'I understand']]) { await ctrl(P, k); out.push(await at(h, on)); } await P.key(' '); await ctrl(P, 'ArrowDown'); await ctrl(P, 'ArrowUp'); out.push(await at('cherry', 'b wait')); await ctrl(P, 'ArrowUp'); await ctrl(P, 'ArrowUp'); out.push(await at('alder', 'b the new')); return all(...out); });
      small('and so after a card went: Enter a second later sends the answer the next card recommends', '#queue&keys', [ROWS[7], PICK[0], PICK[3]], async ({ P, H, at, rest, keys, sent }) => { const a = await at('alder', 'b the new'); await ctrl(P, 'ArrowDown'); const b = await at('dogwood', 'c east'); H.rows = [ROWS[7], PICK[0]]; const c = await rest('hazel', 'a yes'); await ctrl(P, 'ArrowUp'); await keys('Enter'); const m = await sent(); return all(a, b, c, m === 'alder (b) the new' || m); });
      // 14: a page shown, whose session writes its file again and asks the same question again. again: that; stays: three rounds with nothing asked again
      // on that card, though on another, load nothing
      const asked = (what, hash, run, first = ROWS[0], long = false, n = 14) => small(what, hash, [first, ...ROWS.slice(1)], async (X) => { const { P, H, met, at, asks } = X, rounds = () => H.posts.filter((x) => x && x.verb === 'states').length, news = (f) => f.heard.at(-1) === 'shown alder.html, written again' && f.frames === 1 && !f.same;
        const shows = async () => { if (!hash.startsWith('#queue')) await P.key('q'); const a = await at('alder'); await ctrl(P, 'ArrowRight'); const b = await met((f) => f.heard.at(-1) === 'shown alder.html'); await P.pause(1100); await P.evaluate(`document.querySelector('#queue-page iframe').same = true`); return a === true ? b : a; };
        const again = () => { H.sheet = ', written again'; H.rows = [{ ...first, status_at: LATER }, ...H.rows.slice(1)]; };
        const stays = async (n) => { const from = rounds(); H.rows = [H.rows[0], opts('beech', { status_at: '2030-03-04T08:' + (10 + from % 40) + ':00-07:00' }), ...ROWS.slice(2)]; await met(() => rounds() > from + 3, 14000); return asks.length === n || asks; };
        return run({ ...X, shows, again, stays, news }); }, n, long);
      for (const [where, h, long] of [['with the Queue alone', '#queue&keys', true], ['in the drawer', '#projects&keys']]) asked(`${where}, a page shown is loaded again once its session asks the same question again, with no key or click, and only then: the keys stay on the answer, which Enter gives`, h, async ({ P, S, shows, again, stays, news, met, asks, sent }) => {
        const a = await shows(), b = await stays(1), same = (await S()).same; again(); const c = await met(news), f = await S(), d = await stays(2), n = await sent(); await P.key('Enter', { repeat: true }); const e = await sent(); await P.key('Enter'); const m = await sent();
        return all(a, b, same || 'another frame', c, f.current === 'alder' && f.on.startsWith('a yes') && !Object.keys(f.told).length || f, d, !n && !e || [n, e], m === 'alder (a) yes' || m, asks.length > 1 && asks[1].handle === 'alder' && asks[1].embed === true || asks); }, undefined, long);
      // its file as it was, or changed in one way or another
      for (const [where, h] of [['with the Queue alone', '#queue&keys'], ['in the drawer', '#projects&keys']]) asked(`${where}, the same question asked again with the page's file as it was: the page is not loaded again and nothing is asked for, the card has the new time, and Enter answers`, h, async ({ P, H, shows, met, asks, keys, sent, stays }) => { H.figure = '<svg/>'; const a = await shows(); H.rows = [{ ...ROWS[0], status_at: LATER }, ...H.rows.slice(1)];
        const b = await met((f) => f.stamps.alder.includes('8:30')), c = await stays(1), d = await met((f) => f.same && f.frames === 1 && f.on.startsWith('a yes') && f.heard.length === 1, 300); await keys('Enter'); const m = await sent(); return all(a, b, c, d, m === 'alder (a) yes' || m); });
      for (const [what, change] of [['only a figure of the page drawn again', (H) => { H.figure = '<svg id="new"/>'; }], ['a change in its text alone', (H) => { H.print = 2; }], ['the address it was shown at ended', (H, asks) => { H.ended = `/embed-${asks.length}/alder.html`; }]]) asked(`${what}: the page is loaded again`, '#queue&keys', async ({ H, shows, met, asks }) => { H.figure = '<svg/>'; const a = await shows(); change(H, asks); H.rows = [{ ...ROWS[0], status_at: LATER }, ...H.rows.slice(1)]; return all(a, await met((f) => !f.same && f.frames === 1 && f.heard.length === 2), asks.length === 2 || asks); });
      asked('while a reply is typed: the words, the caret and the keys stay in it, and what is typed on goes there', '#queue&keys', async ({ P, H, shows, again, news, met, reply, keys, sent }) => { const a = await shows(); await P.click(reply('alder')); await P.type('use it'); await P.key('ArrowLeft', { shift: true }); again(); const b = await met(news); await keys('n'); const c = await met((f) => f.typed.alder === 'use in' && f.on === 'reply', 1000), n = await sent(); await keys('Enter'); const m = await sent(); return all(a, b, c, !n || n, m === 'alder use in' || m); });
      asked('with the keys on the button that shuts it they stay there; and in the page itself they go to the card, where nothing typed or held in the next second answers', '#queue&keys', async ({ P, H, shows, again, news, met, S, keys, sent }) => { const a = await shows(); await P.evaluate(`document.getElementById('queue-page-close').focus(); true`); again(); const b = await met(news), on = await P.evaluate('document.activeElement.id');
        // the page itself has them, as where a click into it comes with the answer that brings the news: the frame takes them just before
        await P.evaluate(`{ document.querySelector('#queue-page iframe').same = true; window.__in = ''; const json = Response.prototype.json; Response.prototype.json = async function () { const x = await json.call(this), r = (x.rows || []).find((y) => y.handle === 'alder'); if (r && /08:45/.test(r.status_at) && !__in) { document.querySelector('#queue-page iframe').focus(); __in = document.activeElement.tagName; } return x; }; } true`); H.print = 2; H.rows = [{ ...ROWS[0], status_at: '2030-03-04T08:45:00-07:00' }, ...H.rows.slice(1)];
        const c = await met((f) => news(f) && f.keys === 'card' && f.current === 'alder'); await keys('Enter', ' ', 'd'); await P.key('Enter', { repeat: true }); const n = await sent(), in0 = await P.evaluate('__in'); await P.pause(700); await keys('Enter'); const m = await sent(); return all(a, b, on === 'queue-page-close' || on, in0 === 'IFRAME' || in0, c, !n || n, m === 'alder (a) yes' || m); });
      asked('while an answer is on its way: it is sent once, the page is loaded again once, and the card, which waits again, has the keys back and says nothing of that answer', '#queue&keys', async ({ P, shows, again, stays, news, met, stop, keys, sent, S, replies }) => { const a = await shows(), free = stop('reply'); await keys('Enter'); const b = await met((f) => /^Sending/.test(f.says.alder || '')); again(); const c = await met(news); free(); const m = await sent(), d = await met((f) => f.current === 'alder' && f.keys === 'card' && f.on.startsWith('a yes') && !Object.keys(f.says).length && !Object.keys(f.results).length && !Object.keys(f.notice).length, 2000), e = await stays(2); return all(a, b, c, m === 'alder (a) yes' || m, d, e, news(await S()) || 'not shown'); });
      asked('while an answer is held for the session: the page stays as it is until that is over, and is then loaded again', '#queue&keys', async ({ P, H, shows, again, stays, news, met, keys, replies, S }) => { H.receipt = () => ({ outcome: 'held' }); const held = (f) => /^Held:/.test(f.results.alder || ''), a = await shows(); const reply0 = () => replies.at(-1); await keys('Enter'); const b = await met(held); H.late = [{ request_id: reply0().request_id, handle: 'alder', outcome: 'held' }]; again(); const c = await stays(1), d = held(await S()); H.late = [{ request_id: reply0().request_id, handle: 'alder', outcome: 'sent' }]; const e = await met(news); return all(a, b, c, d || 'not held', e, replies.length === 1 || replies); });
      asked('a page only offered, offered again: it is shown as it is now, and dismissed it stays away until it is offered once more', '#queue&keys', async ({ P, H, shows, again, news, met, sent }) => { const a = await shows(); again(); const b = await met(news); await P.key('d'); const c = await met((f) => !f.cards.includes('alder')); await P.pause(3500); const d = await met((f) => !f.cards.includes('alder'), 100), n = await sent(); H.rows = [{ ...H.rows[0], status_at: '2030-03-04T08:50:00-07:00' }, ...H.rows.slice(1)]; const e = await met((f) => f.cards.includes('alder')); return all(a, b, c, d, !n || n, e); },
        opts('alder', { state: 'done', question: '', page: '/survey/alder.html', summary: 'The sheets are walked. Page: /survey/alder.html' }));
      // a question that cannot be undone, by either clause: the tick clears each time it is asked, and nothing else does
      const ELSE = 'This question has ended: its session asks something else now. Close this page to see it.', HINT = 'Tick \u201cI understand\u201d first (Space).', tick = (P) => P.evaluate(`{ const x = document.querySelector('.q[data-handle="alder"] .ack input'); if (!x.checked) x.click(); x.focus(); } true`), sheets = (clause) => opts('alder', {}, `Merge the sheets? ${clause}: the old sheets go. Options: (a) merge; (b) wait. Recommend (b).`);
      for (const clause of ['Irreversible', 'Pane only']) {
        const gated = (what, run) => asked(`${clause}: ${what}`, '#queue&keys', run, sheets(clause));
        gated('while a reply is typed, the words, the caret and the keys stay in it, what is typed on goes there, and the tick clears', async ({ P, shows, again, news, met, reply, keys, sent }) => { const a = await shows(); await tick(P); await P.click(reply('alder')); await P.type('abcdef'); await P.key('ArrowLeft', { shift: true }); const b = await met((f) => f.ticked === 'alder', 1000); again(); const c = await met(news); await keys('g'); const d = await met((f) => f.typed.alder === 'abcdeg' && f.on === 'reply' && !f.ticked, 1000), n = await sent(); await keys('Enter'); const m = await sent(); return all(a, b, c, d, !n || n, m === 'alder abcdeg' || m); });
        gated('with the keys on the tick they stay there, on it cleared, and Enter answers nothing; with them on an answer they stay there too, and Enter gives it only once the tick is set again', async ({ P, H, shows, again, news, met, keys, sent }) => { const a = await shows(); await tick(P); again(); const b = await met((f) => news(f) && f.on === 'I understand' && !f.ticked); await keys('Enter'); const c = await met((f) => f.ticked === 'alder' && f.on === 'I understand', 1000), n = await sent();
          await P.evaluate(`document.querySelectorAll('.q[data-handle="alder"] .opt')[1].focus(); document.querySelector('#queue-page iframe').same = true`); H.print = 2; H.rows = [{ ...H.rows[0], status_at: '2030-03-04T08:45:00-07:00' }, ...H.rows.slice(1)]; const d = await met((f) => news(f) && f.on.startsWith('b wait') && !f.ticked); await keys('Enter'); const e = await met((f) => f.says.alder === HINT && f.on === 'I understand' && !f.ticked, 1000), o = await sent(); await keys('Enter'); const g = await met((f) => f.ticked === 'alder', 1000), p = await sent(); await P.evaluate(`document.querySelectorAll('.q[data-handle="alder"] .opt')[1].focus(); true`); await keys('Enter'); const m = await sent(); return all(a, b, c, !n || n, d, e, !o || o, g, !p || p, m === 'alder (b) wait' || m); });
        gated('another one in its place, once the page is shut, empties the reply with the tick, since a reply is sent without it', async ({ P, H, shows, met, reply, keys, sent }) => { const a = await shows(); await tick(P); await P.click(reply('alder')); await P.type('abc'); H.rows = [opts('alder', { status_at: LATER }, `Clear the trays? ${clause}: the seeds go. Options: (a) clear; (b) wait. Recommend (b).`), ...H.rows.slice(1)]; const z = await met((f) => f.foot === ELSE && f.typed.alder === 'abc'); await P.key('Escape'); const b = await met((f) => /trays/.test(f.asked.alder) && !f.typed.alder && !f.ticked && !f.frames && f.on === 'reply'); if (z !== true) return z; await P.pause(1100); await keys('Enter'); const n = await sent(); return all(a, b, !n || n); });
      }
      // 15: a page that is read, whose question goes away by itself: the page stays as it is until the person shuts it. set: what alder's row is now;
      // stood: it does, and its card says no more that it waits, while its reply looks as it does, taking words; tried: what the keys, and a click on each thing that answers, send meanwhile
      {
        const WORKS = 'The session is working now. Its question may come back.', GONE1 = 'This question has ended: its session is gone.', IDLE = 'This question has ended: its session does not ask it any more.', ON = 'Its session has gone on. This page stays until you close it.', REST = NAMES.slice(1).join(), counts = (f, n) => f.count === undefined || f.count === String(n);   // the Queue alone shows no count
        const works = (more = {}) => ({ ...opts('alder'), state: 'working', question: '', page: undefined, recommend: undefined, summary: 'reading its mail', ...more });
        const read = (what, hash, run, first) => asked(what, hash, async (X) => { const { P, H, sent, keys } = X, answer = (n) => P.evaluate(`document.querySelectorAll('.q[data-handle="alder"] .opt')[${n}].focus(); true`);
          const set = (...now) => { H.rows = [...now, ...H.rows.filter((x) => x.handle !== 'alder')]; }, stood = (foot, count) => (f) => f.same && f.frames === 1 && f.current === 'alder' && f.foot === foot && f.cards === NAMES.join() && counts(f, count) && f.answers === REST && f.waits === REST && f.takes === NAMES.join();
          const tried = async () => { await answer(0); await keys('Enter', ' ', 'd'); for (const c of ['.opt:nth-child(1)', '.opt:nth-child(2)', '.dismiss', '.reply .ctx']) await P.click('#queue-drawer .q[data-handle="alder"] ' + c); const n = await sent(); return !n || n; };
          return run({ ...X, set, stood, tried, answer }); }, first, false, 15);
        for (const [where, hash, file] of [['with the Queue alone', '#queue&keys', false], ['in the drawer', '#projects&keys', false], ['with the Queue alone', '#queue&keys', true]]) read(`${where}, its session goes to work: the page and all beside it stay where they are, the pane says so at its foot, nothing answers or looks as if it did, and the question is not counted; asked again ${file ? 'with its file changed it is loaded again' : 'with its file as it was nothing moves and it is not loaded again'}, and Enter answers once a second is over`, hash, async ({ P, S, set, shows, stood, tried, answer, again, news, met, keys, sent }) => {
          const place = () => P.evaluate(`JSON.stringify([...document.querySelectorAll('#queue-page iframe, .q[data-handle="alder"] .opt, .q[data-handle="alder"] .reply input, .q[data-handle="beech"]')].map((e) => { const r = e.getBoundingClientRect(); return [r.left, r.top, r.width]; }))`), a = await shows(), p = await place(); set(works()); const b = await met(stood(WORKS, 7)), q = await place(), c = await tried(), d = stood(WORKS, 7)(await S());
          await answer(0); const p2 = await place(); if (file) again(); else set({ ...ROWS[0], status_at: LATER }); const e = await met((f) => (file ? news(f) : f.same && f.frames === 1 && f.stamps.alder.includes('8:30')) && !f.foot && counts(f, 8) && f.answers === NAMES.join() && f.waits === NAMES.join() && f.on === 'a yes \u00b7 recommended'), r = await place(); if (!file && r !== p2) return [p2, r]; await keys('Enter'); const n = await sent(); await P.pause(1100); await keys('Enter'); const m = await sent(); return all(a, b, p === q || [p, q], c, d || 'it did not stand', e, !n || n, m === 'alder (a) yes' || m); });
        read('while a reply is typed: the words, the caret and the keys stay, what is typed on goes there, Enter sends nothing, and it is all there when the question is back', '#queue&keys', async ({ P, set, shows, stood, again, news, met, reply, keys, sent }) => { const a = await shows(); await P.click(reply('alder')); await P.type('use it'); await P.key('ArrowLeft', { shift: true }); set(works()); const b = await met((f) => stood(WORKS, 7)(f) && f.on === 'reply'); await keys('n', 'Enter'); const c = await met((f) => f.typed.alder === 'use in' && f.on === 'reply', 1000), n = await sent();
          again(); const d = await met((f) => news(f) && !f.foot && f.typed.alder === 'use in' && f.on === 'reply'); await P.pause(1100); await keys('Enter'); const m = await sent(); return all(a, b, c, !n || n, d, m === 'alder use in' || m); });
        for (const [how2, first, hash] of [['after some work', true, '#queue&keys'], ['at once', false, '#projects&keys']]) read(`its session asks something else, ${how2}: the page stays and says that its question has ended, nothing answers, and the new one is counted; once the page is shut the card asks it, and Enter answers it once a second is over`, hash, async ({ P, set, shows, stood, tried, answer, met, keys, sent }) => { const a = await shows(); if (first) { set(works()); const w = await met(stood(WORKS, 7)); if (w !== true) return w; } set(other('alder', LATER));
          const b = await met((f) => stood(ELSE, 8)(f) && /^Is the alder/.test(f.asked.alder)), c = await tried(); await answer(0); await ctrl(P, 'ArrowLeft'); const d = await met((f) => !f.frames && !f.foot && f.current === 'alder' && f.keys === 'card' && /cleared/.test(f.asked.alder) && f.cards === NAMES.join() && f.answers === NAMES.join(), 1000); await keys('Enter', 'd'); const n = await sent(); await P.pause(1100); await keys('Enter'); const m = await sent(); return all(a, b, c, d, !n || n, m === 'alder (b) leave it' || m); });
        for (const [way, shut] of [['Escape', (P) => P.key('Escape')], ['Ctrl+Left', (P) => ctrl(P, 'ArrowLeft')], ['its button', (P) => P.click('#queue-page-close')]]) read(`its session is gone: the page stays and says so; shut by ${way}, its card goes and the keys are on the next one, where Enter answers once a second is over`, '#queue&keys', async ({ P, set, shows, stood, tried, met, keys, sent }) => { const a = await shows(); set(); const b = await met(stood(GONE1, 7)), c = await tried(); await shut(P); const d = await met((f) => !f.frames && !f.foot && f.cards === REST && f.current === 'beech' && f.keys === 'card' && counts(f, 7), 1000); await keys('Enter', 'd'); const n = await sent(); await P.pause(1100); await keys('Enter'); const m = await sent(); return all(a, b, c, d, !n || n, m === 'beech (a) yes' || m); });
        read('its session stops with no question: the page stays and says that it is not asked any more', '#queue&keys', async ({ set, shows, stood, met }) => { const a = await shows(); set(works({ state: 'idle' })); return all(a, await met(stood(IDLE, 7))); });
        for (const [what, press, text] of [['answered', (X) => X.keys('Enter'), 'alder (a) yes'], ['dismissed', (X) => X.keys('d'), 'alder Dismissed: drop this question, take no action on it, and stamp idle.'], ['answered in words', async (X) => { await X.P.click(X.reply('alder')); await X.P.type('later'); await X.keys('Enter'); }, 'alder later']]) read(`one the person ${what} goes with its page, though its session is at work before the receipt is there`, '#queue&keys', async (X) => { const { set, shows, stop, met, sent } = X, a = await shows(), free = stop('reply'); await press(X); const b = await met((f) => /^Sending/.test(f.says.alder || '')); set(works()); const c = await met((f) => !f.frames && !f.foot && f.cards === REST && f.current === 'beech'); free(); const m = await sent(); return all(a, b, c, m === text || m, await met((f) => f.cards === REST && !f.frames)); });
        read('the person moves on to the next card: its page is shown, and the card that was left goes', '#queue&keys', async ({ P, set, shows, stood, met }) => { const a = await shows(); set(works()); const b = await met(stood(WORKS, 7)); await ctrl(P, 'ArrowDown'); return all(a, b, await met((f) => f.cards === REST && f.current === 'beech' && !f.foot && f.heard.at(-1) === 'shown beech.html', 2000)); });
        // (in a narrow window the first click on another card, with a page shown, only brings its page: the cards move under the pointer, and did before)
        if (!narrow) read('a click on an answer of the card below it gives that answer', '#queue&keys', async ({ P, set, shows, stood, met, sent }) => { const a = await shows(); set(works()); const b = await met(stood(WORKS, 7)); await P.evaluate(`document.querySelector('.q[data-handle="beech"]').scrollIntoView({ block: 'nearest' }); true`); await P.click('#queue-drawer .q[data-handle="beech"] .opt:nth-child(2)'); const m = await sent(); return all(a, b, m === 'beech (b) no' || m, await met((f) => !f.cards.includes('alder') && !f.cards.includes('beech') && !f.foot)); });
        read('in the drawer, when the keys go to the cards the page shuts, as before, and the card goes', '#projects&keys', async ({ P, set, shows, stood, met }) => { const a = await shows(); set(works()); const b = await met(stood(WORKS, 7)); await P.key('t'); return all(a, b, await met((f) => f.tasks && !f.frames && f.cards === REST && f.count === '7')); });
        read('a page only offered, whose session goes on: it stays and says so, and Dismiss puts it away and sends nothing', '#queue&keys', async ({ P, set, shows, met, keys, sent }) => { const a = await shows(); set(works()); const b = await met((f) => f.same && f.frames === 1 && f.foot === ON && f.cards === NAMES.join() && counts(f, 7)); await P.pause(1000); const c = await met((f) => f.same && f.foot === ON, 100); await keys('d'); const d = await met((f) => !f.frames && f.cards === REST), n = await sent(); return all(a, b, c, d, !n || n); }, opts('alder', { state: 'done', question: '', page: '/survey/alder.html', summary: 'The sheets are walked. Page: /survey/alder.html' }));
      }
      // clicks in the page shown, and a drag along its words. A browser of WebKitGTK says nothing of the window at the second press of a double click, which
      // leaves the control that had the keys with none; Chrome does. lost: the same, made here, with the pointer over the page
      const hands = (X) => { const { P } = X, at = () => P.evaluate(`(() => { const r = document.querySelector('#queue-page iframe').getBoundingClientRect(); return [r.left + 60, r.top + 45]; })()`), press = (type, x, y, clickCount) => P.mouse({ type, x, y, button: type === 'mouseMoved' ? 'none' : 'left', clickCount });
        return { over: async () => { const [x, y] = await at(); await press('mouseMoved', x, y, 0); }, clicks: async (n, gap, one = false) => { const [x, y] = await at(); for (let i = 1; i <= n; i++) { if (i > 1) await P.pause(gap); await press('mousePressed', x, y, one ? 1 : i); await P.pause(20); await press('mouseReleased', x, y, one ? 1 : i); } },
          drag: async () => { const [x, y] = await at(); await press('mousePressed', x, y, 1); for (let i = 1; i < 8; i++) { await P.mouse({ type: 'mouseMoved', x: x + 20 * i, y, button: 'left', buttons: 1 }); await P.pause(15); } await press('mouseReleased', x + 140, y, 1); }, lost: () => P.evaluate('document.activeElement.blur(); true') }; };
      for (const [where, h] of [['with the Queue alone', '#queue&keys'], ['in the drawer', '#projects&keys']]) asked(`${where}, after any number of clicks in the page, quick or slow, and after a drag along its words, the keys are where they were on the card, and nothing typed in the next second answers`, h, async (X) => { const { P, shows, met, keys, sent, reply } = X, H = hands(X), out = [await shows()], on = (w) => met((f) => f.current === 'alder' && f.keys === 'card' && f.on.startsWith(w), 400);
        for (const [n, gap, one] of [[1, 0], [2, 60], [3, 60], [5, 60], [2, 700, true]]) { await H.clicks(n, gap, one); out.push(await on('a yes')); } await H.drag(); out.push(await on('a yes')); await keys('Enter', ' ', 'd'); const n = await sent(); await P.click(reply('alder')); await P.type('use it'); await P.key('ArrowLeft'); await H.clicks(2, 60); out.push(await on('reply')); await P.type('n'); out.push(await met((f) => f.typed.alder === 'use int', 1000)); return all(...out, !n || n); });
      asked('where a press in the page leaves the control that had the keys with none, they go back to it, in a reply and on an answer, and nothing typed in the next second answers', '#queue&keys', async (X) => { const { P, shows, met, keys, sent, reply } = X, H = hands(X), a = await shows(), on = (w) => met((f) => f.current === 'alder' && f.keys === 'card' && f.on.startsWith(w), 400); await P.click(reply('alder')); await P.type('use it'); await P.key('ArrowLeft'); await H.over(); await H.lost(); const b = await on('reply'); await P.type('n'); const c = await met((f) => f.typed.alder === 'use int', 1000);
        await P.evaluate(`document.querySelector('.q.current .opt').focus(); true`); await H.lost(); const d = await on('a yes'); await keys('Enter', ' ', 'd'); const n = await sent(); await P.pause(900); await keys('Enter'); const m = await sent(); return all(a, b, c, d, !n || n, m === 'alder (a) yes' || m); });
      asked('the keys go back only after a press in the page: not when the window takes them or an answer is on its way, with the pointer over the page, nor after a click on the words above the cards', '#queue&keys', async (X) => { const { P, H: hubs, S, shows, met, keys, stop, hash } = X, H = hands(X), a = await shows(); await H.over(); const free = stop('reply'); hubs.receipt = () => ({ outcome: 'refused', detail: 'draft' }); await keys('Enter'); const b = await met((f) => /^Sending/.test(f.says.alder || '')); await P.pause(200); const c = (await S()).keys; free(); const d = await met((f) => /^Not sent/.test(f.notice.alder || '') && f.keys === 'card' && f.on.startsWith('a yes'), 3000); await hash('#queue'); await P.pause(400); const e = (await S()).keys; await hash('#queue&keys'); const g = await met((f) => f.keys === 'card'); await P.click('#queue-source'); await P.pause(300); const i = (await S()).keys; return all(a, b, c === 'nowhere' || c, d, e === 'nowhere' || e, g, i === 'nowhere' || i); });
      small('Make decision page asks the session for a page in one sentence', '#queue&keys', [opts('alder', { page: undefined }), ...ROWS.slice(1)], async ({ P, rest, sent }) => { const a = await rest('alder', 'a yes'); await P.evaluate(`[...document.querySelectorAll('.q.current .acts button')].find((x) => x.textContent === 'Make decision page').click(); true`); const m = await sent(); return all(a, m === 'alder Make a decision page for your question with /decision-page, then stamp blocked again with the same question and Page: <its absolute path>.' || m); }, 14);
      // 13: what outlives the page being loaded again at another address of its origin, as a window that finds its hub again loads it.
      // early: how long before it is loaded the answer is pressed, by the page's own clock
      const twice = (what, run, rows = ROWS) => small(what, '#queue&keys', rows, async (X) => { const { P, H, met, rest, keys, replies } = X; let n = 1;
        // told: a receipt that waits for the page loaded, which the one before does not hear
        const load = async (...told) => { const free = told.length ? X.stop('states') : null; if (told.length) outcome(...told); await P.evaluate(`window.__old = 1; location.href = location.pathname + '?a=${++n}' + location.hash; true`).catch(() => null); await until(P, `!window.__old && !!window.ProjectsPage && !!document.getElementById('queue-drawer')`); if (free) free(); };
        const press = async (early = 0) => { const z = await rest('alder', 'a yes'); await P.evaluate(`{ const now = Date.now; Date.now = () => now() - ${early}; window.__clock = () => { Date.now = now; }; } true`); await keys('Enter'); await P.evaluate('__clock(); true'); return z; };
        const outcome = (kind, more = {}) => { const q = replies.at(-1); H.late = [{ request_id: q.request_id, handle: q.handle, outcome: kind, ...more }]; }, checking = (f) => /^Checking/.test(f.says.alder || '') && !Object.keys(f.notice).length;
        return run({ ...X, load, press, outcome, checking, shown: (test = () => true, ms) => met((f) => f.cards.includes('beech') && test(f), ms) }); }, 13);
      const silent = (f) => f.cards.includes('alder') && !f.says.alder && !f.notice.alder && !f.results.alder && !f.told.alder, UNSURE = 'Not sure it arrived: look at the session\'s pane.';
      twice('an answer with no word from Ship of Tools is still being checked after the page is loaded again, is not sent again, and 30 s after the press the card says that it may not have arrived', async ({ P, H, press, load, checking, met, shown, keys, replies }) => { H.receipt = () => 'late'; const a = await press(22000), b = await met(checking), t0 = Date.now(); await load(); const c = await shown(checking), early = Date.now() - t0; await P.pause(1100); await keys('Enter', 'd'); const d = await met((f) => f.notice.alder === UNSURE && !f.says.alder, 12000), took = Date.now() - t0; await P.evaluate(`document.querySelector('.q[data-handle="alder"] .opt').focus(); true`); const e = await met((f) => f.on.startsWith('a yes'), 1000); return all(a, b, c, d, e, early < 6000 || early, took > 6500 && took < 12000 || took, replies.length === 1 || replies.length); });
      twice('one already said to be in doubt is so still after the page is loaded again, until the person answers again; and where Ship of Tools had it after all, its receipt counts', async ({ P, H, press, load, checking, met, shown, replies }) => { H.receipt = () => 'late'; const doubt = (f) => f.notice.alder === UNSURE && !f.says.alder, a = await press(24000), b = await met(checking), c = await met(doubt, 9000); await load(); const d = await shown(doubt); await P.click('#queue-drawer .q[data-handle="alder"] .opt'); const e = await met((f) => checking(f) && !f.notice.alder), n = replies.length; await load('sent'); const g = await shown((f) => !f.cards.includes('alder')); return all(a, b, c, d, e, n === 2 || n, g); });
      twice('the same for one whose request was still on its way as the page went', async ({ H, press, load, checking, met, shown, stop, replies }) => { const free = stop('reply'), a = await press(20000), b = await met((f) => /^Sending/.test(f.says.alder || '')); await load(); const c = await shown(checking), d = await met((f) => f.notice.alder === UNSURE, 14000); free(); return all(a, b, c, d); });
      twice('one that Ship of Tools had sent: the card goes, and says nothing of a doubt', async ({ H, press, load, checking, met, shown }) => { H.receipt = () => 'late'; const a = await press(), b = await met(checking); await load('sent'); const c = await shown((f) => !f.cards.includes('alder')), d = await met((f) => f.cards.includes('alder') || Object.keys(f.notice).length, 4000); return all(a, b, c, d !== true || 'it came back'); });
      twice('one that was refused: the card says so and can be answered again', async ({ H, press, load, checking, met, shown, P, replies, at }) => { H.receipt = () => 'late'; const a = await press(), b = await met(checking); await load('refused', { detail: 'draft' }); const c = await shown((f) => /^Not sent: there is unsent text/.test(f.notice.alder || '') && !f.says.alder); H.receipt = null; await P.click('#queue-drawer .q[data-handle="alder"] .opt'); const d = await met((f) => !f.cards.includes('alder')); return all(a, b, c, d, replies.length === 2 || replies.length); });
      twice('and where the page hears of the receipt only after the 30 s: it counts, not the time', async ({ P, H, press, load, outcome, checking, met, shown, stop }) => { H.receipt = () => 'late'; const a = await press(25000), b = await met(checking), free = stop('states'); outcome('refused', { detail: 'dialog' }); await load(); await P.pause(6000); free(); const c = await shown((f) => /^Not sent: the session has a dialog/.test(f.notice.alder || '')); return all(a, b, c); });
      twice('where the card asks something else by then, or is gone, nothing is said of the answer', async ({ H, press, load, checking, met, shown, S, P }) => { H.receipt = () => 'late'; const a = await press(25000), b = await met(checking); H.rows = [other('alder', LATER), ...ROWS.slice(1)]; await load(); const c = await shown((f) => silent(f) && /cleared/.test(f.asked.alder)); await P.pause(6500); const d = silent(await S()); H.rows = ROWS.slice(1); await load(); const e = await shown((f) => !f.cards.includes('alder') && !Object.keys(f.notice).length && !Object.keys(f.says).length); return all(a, b, c, d, e); });
      twice('an answer held for the session is held still, through two loadings, and the receipt that it was sent takes the card away', async ({ H, press, load, outcome, met, shown, stop }) => { H.receipt = () => ({ outcome: 'held' }); const held = (f) => /^Held: it goes in when the session is free/.test(f.results.alder || f.says.alder || ''), a = await press(), b = await met(held); outcome('held'); const free = stop('states'); await load(); await load(); free(); const c = await shown(held), d = await met((f) => !held(f), 7000); outcome('sent'); const e = await met((f) => !f.cards.includes('alder')); return all(a, b, c, d !== true || 'it was held no longer', e); });
      twice('one held with no receipt any more, as after Ship of Tools itself was started again: the card says that it may not have arrived', async ({ H, press, load, met, shown }) => { H.receipt = () => ({ outcome: 'held' }); const held = (f) => /^Held:/.test(f.results.alder || ''), a = await press(), b = await met(held); H.late = null; await load(); const c = await shown(held), d = await met((f) => f.notice.alder === UNSURE, 9000); return all(a, b, c, d); });
      twice('an answer whose outcome was known before is not taken up', async ({ H, press, load, met, shown }) => { H.receipt = () => ({ outcome: 'refused', detail: 'draft' }); const a = await press(), b = await met((f) => /^Not sent/.test(f.notice.alder || '')); await load(); const c = await shown(silent), d = await met((f) => !silent(f), 3500); return all(a, b, c, d !== true || 'it says something'); });
      twice('the words typed in a reply are in the box again after two loadings, unsent and without the keys, and Enter in the box sends them', async ({ P, H, rest, reply, load, shown, met, stop, sent, S, replies }) => { const z = await rest('alder', 'a yes'); await P.click(reply('beech')); await P.type('the red one'); const free = stop('states'); await load(); await load(); free(); const a = await shown((f) => f.typed.beech === 'the red one' && f.current === 'alder' && f.on.startsWith('a yes')), n = await sent(); await P.click(reply('beech')); await P.key('Enter'); const m = await sent(), b = await met((f) => !f.cards.includes('beech')); await load(); const c = await met((f) => f.cards.includes('cherry') && !f.cards.includes('beech') && !Object.keys(f.typed).length); return all(z, a, !n || n, m === 'beech the red one' || m, b, c); });
      for (const clause of ['Irreversible', 'Pane only']) { const RED = (more) => opts('beech', more, `Which is red? ${clause}: the rest go. Options: (a) one; (b) two.`); twice(`words typed under a question that cannot be undone (${clause}), asked again before the page is loaded again, while it is loaded, and after: they are in the box each time, and the tick is off`, async ({ P, H, rest, reply, load, shown, met, sent }) => {
        const z = await rest('alder', 'a yes'), at = (stamp) => { H.rows = [ROWS[0], RED({ status_at: stamp }), ...ROWS.slice(2)]; }, there = (time) => (f) => f.typed.beech === 'the red one' && !f.ticked && f.stamps.beech.includes(time); await P.click(reply('beech')); await P.type('the red one'); await P.evaluate(`document.querySelector('.q[data-handle="beech"] .ack input').click(); true`); const a = await met((f) => f.ticked === 'beech', 1000);
        at('2030-03-04T08:10:00-07:00'); const b = await met(there('8:10')); H.rows = [ROWS[0], RED({ status_at: LATER }), ...ROWS.slice(2)]; await load(); const c = await shown(there('8:30')); at('2030-03-04T08:40:00-07:00'); const d = await met(there('8:40')), n = await sent(); return all(z, a, b, c, d, !n || n); }, [ROWS[0], RED(), ...ROWS.slice(2)]); }
      twice('but not under another question, nor where the reply box was emptied', async ({ P, H, rest, reply, load, shown, met }) => { const z = await rest('alder', 'a yes'); await P.click(reply('beech')); await P.type('the red one'); await P.click(reply('cherry')); await P.type('x'); await P.evaluate(`{ const i = document.querySelector(${JSON.stringify(reply('cherry'))}); i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true })); } true`); H.rows = [ROWS[0], other('beech', LATER), ...ROWS.slice(2)]; await load(); const a = await shown((f) => /cleared/.test(f.asked.beech) && !Object.keys(f.typed).length); await P.pause(500); const b = await met((f) => !Object.keys(f.typed).length, 300); H.rows = ROWS; await load(); const c = await shown((f) => !Object.keys(f.typed).length); return all(z, a, b, c); });
      // the hub is started again: it answers the old address as ended a moment before the window loads the new one, and the Queue has no card by then
      const ended = async ({ H, met, load, P }) => { H.mode = 'gone'; const a = await met((f) => f.cards === '' && f.none === 'Ship of Tools does not answer at this address.'); await P.pause(300); H.mode = 'shared'; await load(); return a; };
      twice('an answer with no word from Ship of Tools is still being checked where the old address was answered as ended before the page went, and is not sent again', async (X) => { const { H, press, checking, met, shown, replies } = X; H.receipt = () => 'late'; const a = await press(20000), b = await met(checking), c = await ended(X), d = await shown(checking), e = await met((f) => f.notice.alder === UNSURE && !f.says.alder, 14000); return all(a, b, c, d, e, replies.length === 1 || replies.length); });
      twice('and there the receipt that it was sent takes the card away', async (X) => { const { H, press, outcome, checking, met, shown } = X; H.receipt = () => 'late'; const a = await press(), b = await met(checking); const c = await ended(X), d = await shown(checking); outcome('sent'); const e = await met((f) => !f.cards.includes('alder')); return all(a, b, c, d, e); });
      twice('and there words typed in a reply are in the box again, unsent', async (X) => { const { P, rest, reply, shown, sent } = X, z = await rest('alder', 'a yes'); await P.click(reply('beech')); await P.type('the red one'); const a = await ended(X), b = await shown((f) => f.typed.beech === 'the red one'), n = await sent(); return all(z, a, b, !n || n); });
      // an answer that was sent, the page loaded again while its session still asks the same: the card is as it would have been without that, away for what is left of its 30 s,
      // and then back. later: the page's clock runs ahead by so many ms, so that the 30 s need not be waited for
      const RETRY = 'Not picked up yet: answer again or use Go to.', line = (P, h, sel) => P.evaluate(`(() => { const e = document.querySelector('.q[data-handle="${h}"] ${sel}'); return e && e.getClientRects().length ? e.textContent : ''; })()`), later = (P, ms) => P.evaluate(`{ const now = Date.now; Date.now = () => now() + ${ms}; } true`);
      const back30 = async ({ P, met }, h, ms = 4000) => { const a = await met((f) => f.cards.includes(h) && f.results[h] === `Sent to ${h}.` && !f.says[h] && !f.notice[h], ms), b = await line(P, h, '.retry'); return a === true ? b === RETRY || b : a; };
      twice('an answer that was sent: its card stays away after two loadings for what is left of its 30 s, and is then back, saying that the answer was not picked up, and can be answered again', async (X) => { const { P, load, rest, keys, met, shown, stop, replies } = X; const z = await rest('alder', 'a yes'); await later(P, -21000); await keys('Enter'); const t0 = Date.now(), a = await met((f) => !f.cards.includes('alder')), free = stop('states'); await load(); await load(); free();
        const b = await shown((f) => !f.cards.includes('alder') && f.current === 'beech'), c = await met((f) => f.cards.includes('alder'), 3000), d = await back30(X, 'alder', 12000), took = Date.now() - t0, n = replies.length; await P.click('#queue-drawer .q[data-handle="alder"] .opt'); const e = await met((f) => !f.cards.includes('alder')); return all(z, a, b, c !== true || 'it was back at once', d, took > 7000 && took < 12000 || took, n === 1 || n, e, replies.length === 2 || replies.length); });
      for (const [what, act, text] of [['a reply that was typed', async ({ P, reply }) => { await P.click(reply('alder')); await P.type('the red one'); await P.key('Enter'); }, 'the red one'], ['a question that was dismissed', async ({ P }) => { await P.key('d'); }, 'Dismissed:']]) twice(`${what}, in the same way: away, then back with an empty reply box`, async (X) => { const { P, load, rest, met, shown, replies } = X;
        const z = await rest('alder', 'a yes'); await act(X); const a = await met((f) => !f.cards.includes('alder')); await load(); const b = await shown((f) => !f.cards.includes('alder')), c = await met((f) => f.cards.includes('alder'), 1500), sent = replies.map((q) => q.text).join(); await later(P, 31000); const d = await back30(X, 'alder'), e = await met((f) => !Object.keys(f.typed).length, 100); return all(z, a, b, c !== true || 'it was back at once', replies.length === 1 && sent.startsWith(text) || sent, d, e); });
      twice('a decision page asked for: the button goes on saying that the page is being made, and cannot ask twice, until the page comes', async ({ P, H, load, rest, met, shown, replies }) => { const open = () => line(P, 'alder', '.acts button:nth-child(2)'), off = () => P.evaluate(`document.querySelector('.q[data-handle="alder"] .acts button:nth-child(2)').disabled`), z = await rest('alder', 'a yes'); await P.click('#queue-drawer .q[data-handle="alder"] .acts button:nth-child(2)'); const a = await met((f) => f.results.alder === 'Sent to alder.'), w0 = await open();
        await load(); const b = await shown((f) => f.results.alder === 'Sent to alder.'), w1 = await open(), o1 = await off(), n = replies.length; H.rows = [opts('alder', { status_at: LATER }), ...ROWS.slice(1)]; const c = await met((f) => f.stamps.alder.includes('8:30') && !f.results.alder), w2 = await open(), o2 = await off(); return all(z, a, w0 === 'Making the page\u2026' || w0, b, w1 === w0 || w1, o1, n === 1 || n, c, w2 === 'Open decision page' || w2, !o2); }, [opts('alder', { page: undefined }), ...ROWS.slice(1)]);
      twice('an answer that was sent holds nothing back of the same question asked again since, nor of another one: each shows at once and says nothing', async ({ P, H, load, press, met, shown }) => { const none = async (f) => f === true && await line(P, 'alder', '.retry') === '' || f, a = await press(), b = await met((f) => !f.cards.includes('alder')); H.rows = [opts('alder', { status_at: LATER }), ...ROWS.slice(1)]; await load(); const c = await none(await shown(silent)); await P.click('#queue-drawer .q[data-handle="alder"] .opt'); const d = await met((f) => !f.cards.includes('alder')); H.rows = [other('alder', '2030-03-04T08:40:00-07:00'), ...ROWS.slice(1)]; await load(); const e = await none(await shown((f) => silent(f) && /cleared/.test(f.asked.alder))); return all(a, b, c, d, e); });
      twice('the decision page of a question that was answered is not offered as a page of its own once its session has gone on, and an offered page that was dismissed stays away', async ({ P, H, load, press, met, shown }) => { const on = (h) => opts(h, { state: 'working', question: '', summary: 'The sheets are walked.' }), a = await press(), b = await met((f) => !f.cards.includes('alder')); H.rows = [on('alder'), ...ROWS.slice(1)]; await P.pause(700); await load(); const c = await shown((f) => !f.cards.includes('alder')), d = await met((f) => f.cards.includes('alder'), 1500);
        H.rows = [{ ...on('alder'), status_at: LATER }, ...ROWS.slice(1)]; const e = await met((f) => f.cards.includes('alder') && f.stamps.alder.includes('page sent')); await P.click('#queue-drawer .q[data-handle="alder"] .dismiss'); const g = await met((f) => !f.cards.includes('alder')); await load(); const h = await shown((f) => !f.cards.includes('alder')), i = await met((f) => f.cards.includes('alder'), 1500); return all(a, b, c, d !== true || 'it was offered', e, g, h, i !== true || 'it came back'); });
      twice('and where the old address was answered as ended before the page went, the card of an answer that was sent stays away, and is then back', async (X) => { const { P, press, met, shown } = X, a = await press(), b = await met((f) => !f.cards.includes('alder')), c = await ended(X), d = await shown((f) => !f.cards.includes('alder')), e = await met((f) => f.cards.includes('alder'), 1500); await later(P, 31000); const g = await back30(X, 'alder'); return all(a, b, c, d, e !== true || 'it was back at once', g); });
      // A list whose rows stop being live and come back live on the same page, as on the standalone Queue page, which asks on: driven by itself, with rows
      // given to it. rows: the live ones, snap: those shown meanwhile (none, the same, or an older question)
      const RED = 'Which is red? Irreversible: the rest go.', back = (what, snap, run) => small(what, '#queue&keys', [], async ({ P, H, replies }) => {
        await P.evaluate(`{ const make = () => document.body.appendChild(document.createElement('div')), rows = ${JSON.stringify([ROWS[0], row('beech', 'ws-b', 'Cobble survey', RED)])}, at = [make(), make(), make(), make()];
          at.forEach((e, i) => { e.className = 'zz' + i; }); const L = window.WaitingQueue.createList({ decisionPanel: null, blocked: at[0], prompts: at[1], promptCards: at[2], empty: at[3], reply: true, isActive: () => false });
          const now = Date.now; window.__press = (ms) => { Date.now = () => now() - ms; document.querySelector('.zz0 [data-handle="alder"] .opt').click(); Date.now = now; }; window.__live = () => L.render(rows, true, { reply_scope: { scope: 'all' }, replies: [] }); window.__ended = () => L.render(${JSON.stringify(snap)}, false);
          window.__zz = (h) => { const q = document.querySelector('.zz0 [data-handle="' + h + '"]'); return q ? { says: q.querySelector('.feedback').textContent, notice: q.querySelector('.notice:not(.told)').textContent, typed: q.querySelector('.reply input').value, off: q.querySelector('.reply input').disabled } : null; };
          __live(); } true`);
        const zz = (h) => P.evaluate(`__zz('${h}')`), until1 = async (h, test, ms = 4000) => { let s; for (let t = 0; t < ms; t += 50) { s = await zz(h); if (test(s)) return true; await P.pause(50); } return s; };
        return run({ P, H, zz, until1, replies, live: () => P.evaluate('__live(); true'), end: () => P.evaluate('__ended(); true'), type: (h, words) => P.evaluate(`{ const i = document.querySelector('.zz0 [data-handle="${h}"] .reply input'); i.focus(); i.value = ${JSON.stringify(words)}; } true`),
          press: async (early = 0) => { H.receipt = () => 'late'; await P.evaluate(`__press(${early}); true`); return until1('alder', (s) => /^Checking/.test(s.says)); } }); }, 13);
      const OLD = [opts('alder', { status_at: LATER }, 'Which was first? Options: (a) one; (b) two.'), opts('beech', { status_at: LATER }, 'Which was second? Irreversible: it goes. Options: (a) one; (b) two.')];
      for (const [what, snap] of [['with no card meanwhile', []], ['with the same cards meanwhile', [ROWS[0], row('beech', 'ws-b', 'Cobble survey', RED)]], ['with an older question on its cards meanwhile', OLD], ['with the same questions of an older stamp meanwhile', [{ ...ROWS[0], status_at: '2030-03-04T07:00:00-07:00' }, row('beech', 'ws-b', 'Cobble survey', RED, { status_at: '2030-03-04T07:00:00-07:00' })]]]) back(`rows that stop being live and come back on the same page, ${what}: words typed are there, nothing can be typed meanwhile, and an answer is being checked still, said in doubt once, 30 s after the press`, snap, async ({ P, zz, until1, live, end, type, press, replies }) => {
        const a = await press(24000), t0 = Date.now(); await type('beech', 'the red one'); await end(); const m = await zz('beech'), b = !m || m.off || m; await end(); await live(); const c = await zz('beech'), d = await zz('alder'), e = await until1('alder', (s) => /^Not sure it arrived/.test(s.notice) && !s.says, 9000), took = Date.now() - t0;
        const g = await press(); await P.pause(1500); const h = await until1('alder', (s) => /^Checking/.test(s.says) && !s.notice, 100);
        return all(a, b, c && c.typed === 'the red one' && !c.off || c, d && /^Checking/.test(d.says) || d, e, took > 4000 || took, g, h, replies.length === 2 || replies.length); });
      for (const [what, snap] of [['with no card meanwhile', []], ['with the same cards meanwhile', [ROWS[0], row('beech', 'ws-b', 'Cobble survey', RED)]], ['with an older question on its cards meanwhile', OLD]]) back(`and there an answer that was sent keeps its card away, ${what}, until its 30 s are over`, snap, async ({ P, zz, until1, live, end, replies }) => {
        await P.evaluate('__press(0); true'); const a = await until1('alder', (s) => !s); await end(); const m = await zz('alder'); await live(); const b = await zz('alder'), c = await until1('alder', (s) => !!s, 3000), retry = () => P.evaluate(`(() => { const e = document.querySelector('.zz0 [data-handle="alder"] .retry'); return !!e && !e.hidden; })()`);
        await later(P, 31000); await live(); const d = await until1('alder', (s) => !!s), r = await retry(); return all(a, snap === OLD ? !!m : m === null || m, b === null || b, c === null || c, d, r, replies.length === 1 || replies.length); });
      back('and an answer whose outcome came meanwhile is not taken up again', [ROWS[0], row('beech', 'ws-b', 'Cobble survey', RED)], async ({ P, H, zz, until1, live, end, type, replies }) => {
        let go; const held = new Promise((ok) => { go = ok; }); H.wait = held; H.receipt = () => ({ outcome: 'refused', detail: 'draft' }); await type('beech', 'the red one'); await P.evaluate('__press(0); true'); const a = await until1('alder', (s) => /^Sending/.test(s.says)); await end(); go(); H.wait = null;
        const b = await until1('alder', (s) => /^Not sent/.test(s.notice)); await live(); const c = await until1('alder', (s) => /^Not sent/.test(s.notice) && !s.says, 200), d = await zz('beech'); return all(a, b, c, d.typed === 'the red one' || d, replies.length === 1 || replies.length); });
    }
  }

  // ------------------------------------------------------------------------------------------------ the keys, told in the address
  // OTHER has every action on another key: letters where a chord was and a chord where a letter was, a function key, a character that
  // needs Shift, one that is + itself, the command key, two keys for one action. The query has members of its own on both sides.
  {
    const OTHER = { 'overview.queue': ['F6'], 'overview.tasks': ['Alt+t', 'F7'], 'overview.new_task': ['!'], 'overview.keys': ['Ctrl++'], 'overview.task_done': ['Super+m'],
      'queue.next': ['j', 'Alt+j'], 'queue.previous': ['Ctrl+k'], 'queue.page.open': ['o'], 'queue.dismiss': ['Delete'], 'queue.page.close': ['Shift+h'], 'queue.page.line_down': ['Ctrl+e'], 'queue.page.line_up': ['u'],
      'queue.page.page_down': ['F8'], 'queue.page.page_up': ['Shift+F8'], 'workspace.cycle_next': ['l'], 'workspace.cycle_prev': ['Alt+ArrowLeft'], 'projects.chat': ['F4'], 'queue.toggle': ['Ctrl+Shift+q'] };
    const NONE1 = Object.fromEntries(Object.keys(OTHER).map((a) => [a, []]));
    const row = (handle, question, more = {}) => ({ handle, row: 'ws-' + handle, repo: 'Cobble survey', state: 'blocked', question, summary: question, status: '', status_at: '2030-03-04T08:00:00-07:00', last_seen: '2030-03-04T08:59:00-07:00', host: 'invented-host', ...more });
    const ASK = (what) => `Is the ${what} right? Options: (a) yes; (b) no. Recommend (a).`;
    const ROWS = () => [row('beds', ASK('map'), { page: '/survey/beds.html' }), row('gate', ASK('gate')), row('trays', ASK('tray'), { page: '/survey/trays.html' }), row('walker', '', { state: 'working', summary: 'walking the north bed' })];
    // bindings: the table, or a text as it stands in the address, or null for none
    const start = async (bindings, hash, rows = ROWS()) => {
      const H = hub(), replies = []; let at = ''; H.rows = rows;
      const channel = (q) => {
        if (q && q.verb === 'open') { at = '/embed/' + q.handle + '.html'; H.posts.push(q); return [200, { ok: true, url: at }]; }
        if (q && q.verb === 'reply') { H.posts.push(q); replies.push([q.handle, q.text]); H.rows = H.rows.filter((x) => x.handle !== q.handle); return [200, { ok: true, receipt: { request_id: q.request_id, handle: q.handle, outcome: 'sent' } }]; }
        return H.channel(q);
      };
      const pages = (u) => (u === at ? `<!DOCTYPE html><title>x</title><style>body{height:3000px}</style><h1>x</h1><script>addEventListener('message', (e) => parent.postMessage('got ' + JSON.stringify(e.data), '*')); parent.postMessage('shown', '*');</script>` : null);
      const told = bindings === null ? '' : '&bindings=' + (typeof bindings === 'string' ? bindings : encodeURIComponent(JSON.stringify(bindings)));
      const P = await open({ dir: build, file: `${PAGE}?from=window${told}&k=2#projects`, size: [1366, 768], channel, pages, first: SOON });
      await started(P);
      await until(P, `document.querySelectorAll('#queue-drawer .q').length === ${rows.filter((x) => x.state === 'blocked').length} && !!document.querySelector('.lq-b') && !!document.querySelector('[data-session]')`, 5000);
      await P.evaluate(`window.__heard = []; addEventListener('message', (e) => __heard.push(String(e.data))); true`);
      const S = () => P.evaluate(`(() => { const $ = (s) => document.querySelector(s), a = document.activeElement, d = $('#queue-drawer'), c = d.querySelector('.q.current'), k = $('.cd-line .cd-card.cd-kb, .cd-line .cd-kb');
        return { title: (/ \\([a-z]+: .*\\)$/.exec(document.title) || [''])[0], on: (a && a.closest && a.closest('.cd-line .cd-card') || { dataset: {} }).dataset.pid || '', tasks: !!$('.cd-drawer.open'), list: !!$('.cd-keys'), adds: !!a.closest('.cd-drawer .cd-add'), queue: !d.hidden, card: c ? c.dataset.handle : '',
          page: !$('#queue-page').hidden, got: window.__heard.filter((x) => x.startsWith('got ')).map((x) => { const m = JSON.parse(x.slice(4)); return m.by + ' ' + m.dir; }), reply: c && c.querySelector('.reply input') ? c.querySelector('.reply input').value : '', said: c ? [...c.querySelectorAll('.told:not([hidden])')].map((e) => e.textContent).join() : '', left: d.querySelectorAll('.q').length }; })()`);
      const to = async (h) => { await P.evaluate(`location.hash = ${JSON.stringify(h)}; true`); await P.pause(120); }, rest = () => P.pause(1100), inReply = (h) => P.click(`#queue-drawer .q[data-handle="${h}"] .reply input`);
      const page = () => until(P, `__heard.includes('shown') && !!document.querySelector('#queue-page iframe')`, 4000);
      if (hash !== '#projects') await to(hash);
      return { P, H, S, to, rest, inReply, page, replies };
    };
    const T = (what, bindings, hash, run, rows) => part('T', what, async () => { let r, X = null; try { X = await start(bindings, hash, rows); r = await run(X); if (r === true && !quiet(X.P)) r = X.P.log; } catch (err) { r = String(err && err.stack || err); } finally { if (X) await X.P.close(); } ok(r === true, 'T: ' + what, JSON.stringify(r)); });
    // presses keys one after another and compares, after each, the members of the page's state that the step names
    const steps = async (X, list) => { for (const [name, mods, want] of list) { if (name) await X.P.key(name, mods || {}); await X.P.pause(80); const s = await X.S(); for (const k of Object.keys(want)) if (JSON.stringify(s[k]) !== JSON.stringify(want[k])) return [name, mods, k, want[k], s]; } return true; };
    const C = { ctrl: true }, A = { alt: true }, M = { meta: true }, U = { shift: true };

    T('on the line of cards each action answers to its other key, and its key of today does nothing', OTHER, '#projects&keys', async (X) => {
      const r = await steps(X, [['', 0, { on: 'cobble', queue: false }], ['ArrowRight', U, { on: 'cobble' }], ['l', 0, { on: 'plot' }], ['ArrowLeft', U, { on: 'plot' }], ['ArrowLeft', A, { on: 'cobble' }],
        ['t', 0, { tasks: false }], ['t', A, { tasks: true }], ['t', A, { tasks: false }], ['F7', 0, { tasks: true }], ['F7', 0, { tasks: false }],
        ['?', U, { list: false }], ['+', { ctrl: true, shift: true }, { list: true }], ['+', C, { list: false }],
        ['n', 0, { tasks: false }], ['!', U, { tasks: true, adds: true }], ['Escape', 0, {}], ['Escape', 0, { tasks: false }],
        ['q', 0, { queue: false }], ['F6', 0, { queue: true, card: 'beds' }], ['F6', 0, { queue: false }]]);
      if (r !== true) return r;
      await X.to('#project=cobble&keys'); await X.P.key('Enter', C); if (X.H.goto.length) return ['Ctrl+Enter', X.H.goto];
      await X.P.key('F4'); return JSON.stringify(X.H.goto) === '["beds"]' || ['F4', X.H.goto];
    });
    T('a task is marked done by the other key, and by neither x nor Space', OTHER, '#project=cobble&open&task=t4&keys', async ({ P, H }) => {
      if (!await until(P, `(document.activeElement.closest('.cd-task') || { dataset: {} }).dataset.task === 't4'`)) return 'the task has not the keys';
      await P.key('x'); await P.key(' '); if (H.changes.length) return H.changes;
      await P.key('m', M); await until(P, `!!document.querySelector('[data-task="t4"].done')`, 3000); return H.changes.length === 1 && H.changes[0][0].id === 't4' && H.changes[0][0].value === 'done' || H.changes;
    });
    T('in the Queue each action answers to its other key, and its key of today does nothing', OTHER, '#queue&keys', async (X) => {
      await X.rest(); let r = await steps(X, [['ArrowDown', C, { card: 'beds' }], ['j', 0, { card: 'gate' }], ['ArrowUp', C, { card: 'gate' }], ['k', C, { card: 'beds' }], ['ArrowRight', C, { page: false }], ['o', 0, { page: true }]]);
      if (r !== true) return r; if (!await X.page()) return 'no page';
      r = await steps(X, [['ArrowDown', 0, { got: [] }], ['ArrowUp', 0, { got: [] }], ['PageDown', 0, { got: [] }], ['PageUp', 0, { got: [] }], ['e', C, { got: ['line 1'] }], ['u', 0, { got: ['line 1', 'line -1'] }],
        ['F8', 0, { got: ['line 1', 'line -1', 'page 1'] }], ['F8', U, { got: ['line 1', 'line -1', 'page 1', 'page -1'] }], ['ArrowLeft', C, { page: true }], ['h', 0, { page: true }], ['h', U, { page: false, card: 'beds' }], ['d', 0, { left: 3 }]]);
      if (r !== true) return r; if (X.replies.length) return X.replies;
      await X.rest(); await X.P.key('Delete'); await X.P.pause(200); return X.replies.length === 1 && X.replies[0][0] === 'beds' && /^Dismissed/.test(X.replies[0][1]) || X.replies;
    });
    // a key of the Queue that is also the one into a session: the Queue's alone while the keys are in it
    for (const [action, key, name, did] of [['queue.next', 'Ctrl+Enter', 'Enter', (s) => s.card === 'gate'], ['queue.previous', 'Ctrl+Enter', 'Enter', (s) => s.card === 'beds'], ['queue.page.open', 'Ctrl+Enter', 'Enter', (s) => s.page], ['queue.dismiss', 'Ctrl+Enter', 'Enter', (s, X) => X.replies.length === 1 && /^Dismissed/.test(X.replies[0][1])], ['projects.chat', 'Ctrl+ArrowDown', 'ArrowDown', (s) => s.card === 'gate']])
      T(`${key} for ${action}, which another action has as well, does the one in the Queue and goes into no session`, { [action]: [key] }, '#project=cobble&open&keys', async (X) => { await X.P.key('q'); await X.rest(); await X.P.key(name, C); await X.P.pause(200); const s = await X.S(); return did(s, X) && !X.H.goto.length && X.replies.length === (action === 'queue.dismiss' ? 1 : 0) || [s, X.H.goto, X.replies]; });
    // held down: the browser presses the button at the release, unless every press of it was the page's
    for (const [action, did] of [['overview.keys', 'list'], ['overview.tasks', 'tasks'], ['overview.queue', 'queue']]) T(`a held Space for ${action} on a project's name does that once and opens no project`, { [action]: ['Space'], 'overview.task_done': ['x'] }, '#projects&keys', async (X) => {
      await X.P.evaluate(`document.querySelector('.cd-name[data-pid="cobble"]').focus(); true`); await X.P.key(' ', { held: 3 }); await X.P.pause(150);
      const s = await X.S(); return s[did] && !X.replies.length && await X.P.evaluate(`document.querySelector('#cards-stage').dataset.screen === 'line'`) || [s, X.replies]; });
    T('in the second after the Queue opened Ctrl+Enter goes into no session', null, '#project=cobble&open&keys', async (X) => {
      await X.P.key('q'); await X.P.key('Enter', C); await X.P.pause(100); return !X.H.goto.length && !X.replies.length || [X.H.goto, X.replies]; });
    T('and as the key of the decision page, in the same second, it opens that and nothing else', { 'queue.page.open': ['Ctrl+Enter'] }, '#project=cobble&open&keys', async (X) => {
      await X.P.key('q'); await X.P.key('Enter', C); await X.P.pause(100); const s = await X.S(); return s.page && !X.H.goto.length && !X.replies.length || [s, X.H.goto, X.replies]; });
    // Space, where the person took it off the keys that scroll or gave it to another action: the keys rest on the answer a card recommends
    const GATE = [row('beds', ASK('map'), { page: '/survey/beds.html' }), row('gate', 'Merge the sheets? Irreversible: the old sheets go. Options: (a) merge; (b) wait. Recommend (b).', { page: '/survey/gate.html' }), row('trays', ASK('tray'))];
    const on = (X, h, what) => X.P.evaluate(`{ const q = document.querySelector('.q[data-handle="${h}"]'); (${JSON.stringify(what)} ? [...q.querySelectorAll('button, input')].find((b) => (b.type === 'checkbox' ? 'tick' : b.textContent).startsWith(${JSON.stringify(what)})) : q).focus(); } true`);
    const ticked = (X, h) => X.P.evaluate(`document.querySelector('.q[data-handle="${h}"] .ack input').checked`), nothing = async (X) => (!X.replies.length && !X.H.goto.length) || [X.replies, X.H.goto];
    T('Space, no longer a key that scrolls, presses no button of a card beside a page and does nothing else there; it types in a reply and ticks \u201cI understand\u201d, Enter answers, and with no page shown it presses as ever', { 'queue.page.page_down': ['F8'], 'queue.page.page_up': ['F9'] }, '#queue&keys', async (X) => {
      const { P, S, rest, inReply, replies } = X; await rest(); await P.key('ArrowRight', C); if (!await X.page()) return 'no page';
      for (const what of ['a yes', 'b no', 'Go to', 'Open', 'Dismiss', 'Send', '']) for (const m of [0, U, C, { repeat: true }]) { await on(X, 'beds', what); await P.key(' ', m || {}); await P.pause(60); const s = await S(); if (await nothing(X) !== true || s.got.length || !s.page || s.card !== 'beds') return [what, m, await nothing(X), s]; }
      await inReply('beds'); await P.key('x'); await P.key(' '); await P.key('y'); let s = await S(); if (s.reply !== 'x y') return s; await P.evaluate(`document.querySelector('.q.current .reply input').value = ''; true`);
      await on(X, 'beds', 'a yes'); await rest(); await P.key('Enter'); await P.pause(1400); if (replies.length !== 1 || (await S()).card !== 'gate') return [replies, await S()];
      await on(X, 'gate', 'tick'); await P.key(' '); if (!await ticked(X, 'gate')) return 'not ticked'; await P.key('ArrowLeft', C); await on(X, 'gate', 'b wait'); await rest(); await P.key(' '); await P.pause(200); return JSON.stringify(replies.map((x) => x[1])) === '["(a) yes","(b) wait"]' || replies;
    }, GATE);
    const FREE = { 'queue.page.page_down': ['PageDown'], 'queue.page.page_up': ['PageUp'] }, space = (action, what, run, rows) => T(`Space given to ${what} does that on the buttons of a card too, with a page shown and with none, and answers nothing`, { ...FREE, [action]: ['Space'] }, '#queue&keys', async (X) => { await X.rest(); return run(X); }, rows);
    await space('queue.next', 'the next question', async (X) => { const { P, S, rest, replies, H, inReply } = X;
      for (const what of ['a yes', 'Go to', 'Dismiss']) { await on(X, 'beds', what); await rest(); await P.key(' '); if ((await S()).card !== 'gate' || await nothing(X) !== true) return [what, await S(), replies]; await P.key('ArrowUp', C); }
      await rest(); await P.key('ArrowRight', C); if (!await X.page()) return 'no page'; await P.key(' '); let s = await S(); if (s.card !== 'gate' || !s.page || s.got.length) return s;
      await rest(); await P.key(' '); if (!await ticked(X, 'gate') || (await S()).card !== 'gate') return 'not ticked'; await P.key('ArrowUp', C); await inReply('beds'); await P.key('x'); await P.key(' '); s = await S(); if (s.reply !== 'x ' || s.card !== 'beds') return s;
      await P.evaluate(`document.querySelector('.q.current .reply input').value = ''; true`); await X.to('#projects&keys'); await X.to('#queue&keys'); await on(X, 'beds', 'a yes'); await P.key(' '); if ((await S()).card !== 'beds') return 'it moved in the first second'; await rest(); await P.key(' ', { repeat: true }); if (await nothing(X) !== true) return replies;
      await P.key('ArrowUp', C); await P.key('ArrowUp', C); await inReply('beds'); await P.key('x'); H.rows = H.rows.filter((x) => x.handle !== 'beds'); if (!await until(P, `!!document.querySelector('.told:not([hidden])')`, 8000)) return 'nothing is said'; const w = (await S()).card; await on(X, w, 'Go to'); await rest(); await P.key(' '); s = await S(); return s.card === w && s.said === 'The question you were answering is gone: press Ctrl+\u2191 to go on.' && await nothing(X) === true || [s, replies]; }, GATE);
    await space('queue.previous', 'the previous question', async (X) => { await X.P.key('ArrowDown', C); await X.rest(); await X.P.key(' '); return (await X.S()).card === 'beds' && await nothing(X) === true || [await X.S(), X.replies]; });
    await space('queue.page.open', 'the decision page', async (X) => { await X.P.key(' '); if (!await X.page()) return ['no page', X.replies]; await X.P.key(' '); await X.P.key('ArrowDown', C); await X.rest(); await X.P.key(' '); const s = await X.S(); return s.card === 'gate' && !s.page && await nothing(X) === true || [s, X.replies]; });
    await space('queue.page.close', 'shutting it', async (X) => { await X.P.key('ArrowRight', C); if (!await X.page()) return 'no page'; await X.P.key(' '); const s = await X.S(); return !s.page && s.card === 'beds' && await nothing(X) === true || [s, X.replies]; });
    await space('queue.dismiss', 'dismissing', async (X) => { await on(X, 'beds', 'a yes'); await X.P.key(' ', { repeat: true }); if (await nothing(X) !== true) return X.replies; await X.P.key(' '); await X.P.pause(200); return X.replies.length === 1 && /^Dismissed/.test(X.replies[0][1]) || X.replies; });
    T('in a reply a key that writes types and does nothing else; one that writes none moves on, scrolls and goes into the session, and opens, shuts or dismisses nothing', { ...OTHER, 'queue.page.open': ['F9'], 'queue.page.close': ['F10'], 'overview.keys': ['F2'] }, '#projects&keys', async (X) => {
      await X.P.key('F6'); await X.rest(); await X.P.key('F9'); if (!await X.page()) return 'no page'; await X.inReply('beds');
      let r = await steps(X, [['j', 0, { reply: 'j', card: 'beds' }], ['u', 0, { reply: 'ju', got: [] }], ['l', 0, { reply: 'jul' }], ['F10', 0, { page: true }], ['F6', 0, { queue: true }], ['F7', 0, { tasks: false }], ['F2', 0, { list: false }], ['Delete', 0, { left: 3, reply: 'jul' }], ['e', C, { got: ['line 1'], reply: 'jul' }], ['F8', 0, { got: ['line 1', 'page 1'] }]]);
      if (r !== true || X.replies.length) return [r, X.replies];
      await X.P.key('j', A); r = await X.S(); return r.card === 'gate' && !X.replies.length || r;
    });
    T('within the second after the Queue placed the keys a letter that moves, opens or shuts does nothing and no key dismisses, while a chord moves on; and a key held down dismisses nothing', OTHER, '#queue&keys', async (X) => {
      await X.rest(); await X.P.key('j', A); await X.P.key('k', C); let s = await X.S(); if (s.card !== 'beds') return s;   // moves end the wait
      await X.to('#projects&keys'); await X.to('#queue&keys');
      let r = await steps(X, [['Delete', 0, { left: 3 }], ['j', 0, { card: 'beds' }], ['o', 0, { page: false }], ['j', A, { card: 'gate' }]]); if (r !== true || X.replies.length) return [r, X.replies];
      await X.rest(); r = await steps(X, [['Delete', { repeat: true }, { left: 3 }], ['k', C, { card: 'beds' }], ['j', 0, { card: 'gate' }]]); return r === true && !X.replies.length || [r, X.replies];
    });
    const gone = async (X, words, go) => {
      await X.rest(); await X.inReply('beds'); await X.P.key('j'); X.H.rows = X.H.rows.filter((x) => x.handle !== 'beds');
      if (!await until(X.P, `!document.querySelector('.q[data-handle="beds"]') && !!document.querySelector('.told:not([hidden])')`, 8000)) return 'the card stays';
      let s = await X.S(); if (s.said !== words) return s; await X.rest();
      for (const [k, m] of [['j'], ['o'], ['Delete'], [' '], ['Enter']]) await X.P.key(k, m);
      s = await X.S(); if (s.card !== 'gate' || s.page || X.replies.length || s.said !== words) return [s, X.replies];
      if (go) { await X.P.key(...go); s = await X.S(); return s.said === '' && s.card === (go[0] === 'j' ? 'trays' : 'gate') || s; }
      await X.P.key('Escape'); await X.P.key('j'); s = await X.S(); return s.said === '' && s.card === 'trays' || s;
    };
    T('after the card of a reply went only the keys the sentence names go on, none that writes', OTHER, '#queue&keys', (X) => gone(X, 'The question you were answering is gone: press Ctrl+k or Alt+j to go on.', ['j', A]));
    // as in the window of Ship of Tools, whose own key Escape is: it never reaches the page, and the window takes the keys away and gives them back by the address
    for (const [where, hash, off] of [['the Queue alone', '#queue&keys', '#queue'], ['the drawer', '#projects&keys', '#projects']]) T(`and where both move by letters a second with no key pressed does, in ${where}: the card names no key, and none is dead after it, nor after the keys were in the window's tree`, { 'queue.next': ['j'], 'queue.previous': ['k'], 'queue.dismiss': ['F9'] }, hash, async (X) => {
      const { P, H, S, rest, inReply, replies } = X, words = 'The question you were answering is gone.'; if (hash.startsWith('#projects')) await P.key('q'); await rest(); await inReply('beds'); await P.key('x'); H.rows = H.rows.filter((x) => x.handle !== 'beds');
      if (!await until(P, `!document.querySelector('.q[data-handle="beds"]') && !!document.querySelector('.told:not([hidden])')`, 8000)) return 'the card stays'; if ((await S()).said !== words) return await S();
      for (const k of ['a', 'j', 'q', 't', 'Enter', ' ', 'F9', 'Tab', 'k']) await P.key(k); let s = await S(); if (s.card !== 'gate' || s.said !== words || s.tasks || !s.queue || replies.length) return ['typed on', s, replies];
      await X.to(off); await P.pause(100); await X.to(hash); s = await S(); if (s.said !== words) return ['back', s]; await P.key('j'); if ((await S()).card !== 'gate') return 'it moved at once';
      await rest(); if ((await S()).said) return 'the words stay after the wait'; await P.key('j'); s = await S(); if (s.card !== 'trays' || s.said) return ['j', s]; await P.key('k'); await rest(); await P.key('Enter'); await P.pause(200); return replies.length === 1 && replies[0][0] === 'gate' || replies;
    });

    // Every action on every key made of Enter, Space, Tab or Escape with a modifier, and on plain Space, in each place of the Queue the keys can be: it does its
    // action or nothing, never two things, and nothing but plain Enter, or a Space that belongs to nothing there, answers. Each table gives every one of the
    // keys to another action. what: what the press changes, of { sent, goto, tick, card, page, queue, tasks, list, scroll, words }
    {
      const KEYS8 = [['Shift+Enter', 'Enter', U], ['Ctrl+Enter', 'Enter', C], ['Alt+Enter', 'Enter', A], ['Space', ' ', 0], ['Shift+Space', ' ', U], ['Ctrl+Space', ' ', C], ['Ctrl+Tab', 'Tab', C], ['Shift+Escape', 'Escape', U]];
      const ACTS = ['queue.next', 'queue.previous', 'queue.page.open', 'queue.page.close', 'queue.dismiss', 'queue.toggle', 'overview.queue', 'overview.tasks', 'overview.keys', 'overview.task_done', 'projects.chat', 'queue.page.line_down'];
      const QS = () => [row('alder', ASK('alder'), { page: '/s/a.html' }), row('beds', ASK('bed'), { page: '/s/b.html' }), row('gate', 'Merge? Irreversible: the old go. Options: (a) merge; (b) wait. Recommend (a).', { page: '/s/g.html' }), row('trays', ASK('tray'), { page: '/s/t.html' }), row('walker', '', { state: 'working', summary: 'walking' })];
      const want = (action, key, place, paged, alone) => {
        const space = key === 'Space', types = space || key === 'Shift+Space', free = ['overview.task_done', 'queue.page.line_down', ''].includes(action);
        if (place === 'tick' && space) return 'tick';
        if (place === 'reply') return types ? 'words' : { 'queue.next': 'card', 'queue.previous': 'card', 'queue.page.line_down': paged ? 'scroll' : '', 'projects.chat': alone ? '' : 'goto' }[action] || '';
        if (action === 'queue.next' || action === 'queue.previous') return place === 'none' ? '' : 'card';
        if (action === 'queue.dismiss') return place === 'none' ? '' : 'sent Dismissed';
        if (action === 'queue.page.open') return paged || place === 'none' ? '' : 'page'; if (action === 'queue.page.close') return paged ? 'page' : ''; if (action === 'queue.page.line_down' && paged) return 'scroll';
        if (action === 'projects.chat') return alone ? '' : 'goto'; if (action === 'overview.queue') return alone || place === 'tick' ? '' : 'queue'; if (action === 'overview.tasks' || action === 'overview.keys') return alone || place === 'tick' || place === 'header' ? '' : action.slice(9).replace('keys', 'list');
        return space && free && place === 'answer' && !paged ? 'sent (a) yes' : '';
      };
      // told: [[name of the key, its action]]; rows: none for the drawer where nothing waits
      const table = (what, bindings, keys, places) => part('T', what, async () => {
        let X = null; const wrong = []; let n = 0;
        const fresh = async (hash, rows) => { if (X) await X.P.close(); X = null; X = await start(bindings, '#projects', rows); await X.to(hash); if (hash.startsWith('#project=')) await X.P.evaluate(`document.querySelector('.lq-b').click(); true`); };
        const look = () => X.P.evaluate(`(() => { const $ = (s) => document.querySelector(s), d = $('#queue-drawer'), c = d.querySelector('.q.current'); return { tick: [...d.querySelectorAll('.ack input')].some((x) => x.checked), card: c ? c.dataset.handle : '', page: !$('#queue-page').hidden, queue: !d.hidden, tasks: !!$('.cd-drawer.open'), list: !!$('.cd-keys'), scroll: __heard.filter((x) => x.startsWith('got ')).length, words: [...d.querySelectorAll('.reply input')].map((x) => x.value).join('|') }; })()`);
        try {
          for (const [place, paged, hash] of places) { const alone = hash === '#queue&keys', card = place === 'tick' ? 'gate' : 'beds'; if (!X || X.replies.length || X.at !== hash + (place === 'none')) await fresh(hash, place === 'none' ? QS().slice(4) : QS()); X.at = hash + (place === 'none');
            for (const [action, name, key, mods] of keys) {
              if (X.replies.length) { await fresh(hash, QS()); X.at = hash + false; }
              await X.P.evaluate(`(() => { const $ = (s) => document.querySelector(s), d = $('#queue-drawer'), alone = ${alone}, card = d.querySelector('.q[data-handle="${card}"]'), page = () => !$('#queue-page').hidden;
                if (!alone) { if ($('.cd-drawer.open')) $('.cd-mine-b').click(); if ($('.cd-keys')) $('.cd-keys-b').click(); if (d.hidden) $('.lq-b').click(); } for (const x of d.querySelectorAll('.ack input')) if (x.checked) x.click(); for (const x of d.querySelectorAll('.reply input')) x.value = '';
                if (card) { card.querySelector('.reply input').focus(); if (page() !== ${paged}) (page() ? $('#queue-page-close') : card.querySelectorAll('.acts button')[1]).click(); } return true; })()`);
              if (paged && action === 'queue.page.line_down') { await until(X.P, `!!document.querySelector('#queue-page iframe')`, 3000); await X.P.pause(150); }
              await X.P.evaluate(`(() => { const $ = (s) => document.querySelector(s), c = $('.q[data-handle="${card}"]'), at = { answer: () => c.querySelector('.opt'), tick: () => c.querySelector('.ack input'), reply: () => c.querySelector('.reply input'), header: () => $('#queue-page-close'), none: () => $('#queue-heading') }['${place}'](); if ('${place}' === 'reply') at.value = 'half'; at.focus(); window.dispatchEvent(new Event('pointerdown')); window.dispatchEvent(new Event('pointerup')); return true; })()`);
              X.H.goto.length = 0; const a = await look(); await X.P.key(key, mods || {}); await X.P.pause(paged && action === 'queue.page.line_down' ? 60 : 15); const b = await look(), w = want(action, name, place, paged, alone), sent = X.replies.map((x) => 'sent ' + x[1].slice(0, 9).trim());
              const did = [...sent, ...X.H.goto.map(() => 'goto'), ...Object.keys(a).filter((k) => a[k] !== b[k] && !(['card', 'words'].includes(k) && sent.length) && !(k === 'page' && (sent.length || a.tasks !== b.tasks || a.queue !== b.queue)))].join(' and '); n++;
              if (did !== w) wrong.push(`${name} for ${action || 'nothing'} on ${place}${paged ? ', a page shown' : ''}${alone ? ', alone' : ''}: ${did || 'nothing'}, not ${w || 'nothing'}`);
            } }
        } catch (err) { wrong.push(String(err && err.message || err)); } finally { if (X) await X.P.close(); }
        ok(!wrong.length && n === keys.length * places.length, `T: ${what}: each does its action or nothing, in ${places.length} places`, n + ' presses; ' + wrong.join('; '));
      });
      const DRAWER = [['answer', false], ['tick', false], ['reply', false], ['none', false], ['answer', true], ['header', true]].map((x) => [...x, '#project=cobble&open&keys']), ALONE = [['answer', false, '#queue&keys']];
      for (let i = 0; i < ACTS.length; i++) { const keys = KEYS8.map(([name, key, mods], j) => [ACTS[(i + j) % ACTS.length], name, key, mods]); table(`keys made of Enter, Space, Tab and Escape, table ${i + 1} of ${ACTS.length}`, { ...NONE1, ...Object.fromEntries(keys.map(([a, name]) => [a, [name]])) }, keys, [...DRAWER, ...ALONE]); }
      // and on the cards: on a project's name, on a task, on a button that takes a task, and in the field of a new task half written
      const over = (what, bindings, keys) => part('T', what + ', on the cards', async () => {
        let X = null; const wrong = []; let n = 0;
        const look = () => X.P.evaluate(`(() => { const $ = (s) => document.querySelector(s), a = document.activeElement; return { queue: !$('#queue-drawer').hidden, tasks: !!$('.cd-drawer.open'), list: !!$('.cd-keys'), project: $('#cards-stage').dataset.screen === 'project', along: (a.closest('.cd-line .cd-card') || { dataset: {} }).dataset.pid || '', words: ($('.cd-surface .cd-add input[type=text]') || {}).value || '' }; })()`);
        const wants = (action, key, place) => { const space = key === 'Space', done = { 'overview.queue': 'queue', 'overview.tasks': 'tasks', 'overview.keys': 'list', 'projects.chat': 'goto' };
          if (place === 'field') return space || key === 'Shift+Space' ? 'words' : action === 'projects.chat' ? 'goto' : ''; if (done[action]) return done[action]; if (action.startsWith('workspace.') && place === 'name') return 'along';
          if (action === 'overview.task_done' && place === 'task') return 'changed'; return space && action !== 'queue.toggle' ? { name: 'project', take: 'changed' }[place] || '' : ''; };
        try {
          for (const place of ['name', 'task', 'take', 'field']) { const hash = place === 'name' ? '#projects&keys' : '#project=cobble&open&keys';
            for (const [action, name, key, mods] of keys) {
              if (!X || X.place !== place || X.used) { if (X) await X.P.close(); X = await start(bindings, '#projects', QS()); X.place = place; await X.to(hash); await until(X.P, place === 'name' ? `!!document.querySelector('.cd-kb')` : `!!document.querySelector('.cd-surface .cd-task[data-task="t2"]')`, 4000); }
              await X.P.evaluate(`(() => { const $ = (s) => document.querySelector(s); if ($('.cd-drawer.open')) $('.cd-mine-b').click(); if ($('.cd-keys')) $('.cd-keys-b').click(); if (!$('#queue-drawer').hidden) $('.lq-b').click();
                const at = $({ name: '.cd-name[data-pid="cobble"]', task: '.cd-surface .cd-task[data-task="t4"]', take: '.cd-surface [data-act="task.take:t2"]', field: '.cd-surface .cd-add input[type=text]' }['${place}']); if ('${place}' === 'field') at.value = 'half'; at.focus(); return true; })()`);
              X.H.goto.length = 0; const c = X.H.changes.length, a = await look(); await X.P.key(key, mods || {}); await X.P.pause(40); const b = await look(), w = wants(action, name, place), changed = X.H.changes.length - c; X.used = changed > 0 || b.project !== a.project;
              const did = [...X.H.goto.map(() => 'goto'), ...Array(changed).fill('changed'), ...Object.keys(a).filter((k) => a[k] !== b[k] && !(k === 'along' && (a.tasks !== b.tasks || a.queue !== b.queue || a.project !== b.project)))].join(' and '); n++; if (did !== w) wrong.push(`${name} for ${action || 'nothing'} on ${place}: ${did || 'nothing'}, not ${w || 'nothing'}`);
            } }
        } catch (err) { wrong.push(String(err && err.message || err)); } finally { if (X) await X.P.close(); }
        ok(!wrong.length && n === keys.length * 4, `T: ${what}: on the cards each does its action or nothing, in 4 places`, n + ' presses; ' + wrong.join('; '));
      });
      const OVER = [...ACTS, 'workspace.cycle_next'].filter((a) => !/^queue\.(previous|page\.open|page\.close|page\.line_down)$/.test(a));
      for (let i = 0; i < OVER.length; i++) { const keys = KEYS8.map(([name, key, mods], j) => [OVER[(i + j) % OVER.length], name, key, mods]); over(`the same keys, table ${i + 1} of ${OVER.length}`, { ...NONE1, ...Object.fromEntries(keys.map(([a, name]) => [a, [name]])) }, keys); }
      over('the same keys given to nothing', NONE1, KEYS8.map(([...x]) => ['', ...x]));
      table('the same keys given to nothing', NONE1, KEYS8.map(([...x]) => ['', ...x]), [...DRAWER, ...ALONE]);
    }

    // the words: every title, mark and sentence that names a key
    const words = (P) => P.evaluate(`(() => { const t = (s) => { const e = document.querySelector(s); return e ? e.innerText.replace(/\\s+/g, ' ').trim() : null; }, h = (s) => (document.querySelector(s) || {}).title;
      return { line: t('.cd-klist'), list: ['b', ...document.querySelectorAll('.cd-keys > span')].map((e) => (e === 'b' ? t('.cd-keys b') : e.innerText)).join(' ').replace(/\\s+/g, ' '), tasks: [h('.cd-mine-b'), t('.cd-mine-b').replace(/ /g, '')], keys: h('.cd-keys-b'), queue: [h('.lq-b'), t('.lq-b').replace(/ /g, '')], shut: h('#queue-close'), page: h('#queue-page-close'), open: h('#queue-drawer .acts button:nth-child(2)') }; })()`);
    const alone = async (X) => { await X.to('#queue=beds&keys'); await X.P.pause(200); return X.P.evaluate(`[document.getElementById('queue-source').innerText, document.getElementById('queue-room').innerText]`); };
    const said = (want, room) => async (X) => { await X.P.evaluate(`document.querySelector('.cd-keys-b').click(); true`); const w = await words(X.P); for (const k of Object.keys(want)) if (JSON.stringify(w[k]) !== JSON.stringify(want[k])) return [k, w[k], want[k]]; const a = await alone(X); return JSON.stringify(a) === JSON.stringify(room) || a; };
    const TODAY = { line: 'q Queue t tasks Shift+\u2190\u2192 move between projects Enter open the one outlined ? all keys', list: 'Keys q Queue t the task list Shift+\u2190\u2192 the previous or next project \u2190\u2191\u2192\u2193 move Enter go in Backspace back, or close Esc to the tree of projects n new task Space done ? these keys',
      tasks: ['The task list (t)', 'Tasks1t'], keys: 'Keys (?)', queue: ['The Queue: what waits on you (q)', 'Queue3q'], shut: 'Close (q)', page: 'Close the page (Ctrl+\u2190)', open: 'Open decision page (Ctrl+\u2192)' };
    const ROOM = ['What waits on you in this session. 2 questions wait in other sessions: Ctrl+q shows them.', 'Ctrl+\u2192 shows this question\u2019s decision page here.'];
    for (const [what, b] of [['nothing told', null], ['an empty table', {}], ['a table that cannot be read', '%7B%22overview.tasks'], ['one that is no text of an address', '%E0%A4%A'], ['one that is a list', '%5B%22t%22%5D'],
      ['members that are no lists of texts, and names the page does not know', { 'overview.tasks': 't', 'overview.queue': null, 'overview.keys': [1], 'queue.next': {}, 'other.act': ['t'], toString: ['q'] }]]) {
      const table = b !== null && typeof b !== 'string';
      T(`with ${what} every key is today\u2019s, in what it does and in the words, and the title ${table ? 'names the places' : 'the arrows'}`, b, '#projects&keys', async (X) => {
        const r = await steps(X, [['', 0, { title: table ? ' (keys: overview)' : '' }], ['ArrowRight', U, { on: 'plot' }], ['t', 0, { tasks: true }], ['t', 0, { tasks: false }], ['q', 0, { queue: true, title: table ? ' (keys: overview queue)' : ' (arrows: up down right)' }], ['ArrowDown', C, { card: 'gate' }], ['q', 0, { queue: false }]]);
        return r === true ? said(TODAY, ROOM)(X) : r;
      });
    }
    T('the words name the keys as they are set, the first of each action', OTHER, '#projects&keys', said({ line: 'F6 Queue Alt+t tasks Alt+\u2190 l move between projects Enter open the one outlined Ctrl++ all keys',
      list: 'Keys F6 Queue Alt+t the task list Alt+\u2190 l the previous or next project \u2190\u2191\u2192\u2193 move Enter go in Backspace back, or close Esc to the tree of projects ! new task Super+m done Ctrl++ these keys', tasks: ['The task list (Alt+t)', 'Tasks1Alt+t'], keys: 'Keys (Ctrl++)',
      queue: ['The Queue: what waits on you (F6)', 'Queue3F6'], shut: 'Close (F6)', page: 'Close the page (Shift+h)', open: 'Open decision page (o)' },
      ['What waits on you in this session. 2 questions wait in other sessions: Ctrl+Shift+q shows them.', 'o shows this question\u2019s decision page here.']));
    T('an action with no key loses its mention, what is left still reads, and its button works by the pointer', NONE1, '#projects&keys', async (X) => {
      const { P } = X; for (const [k, m] of [['q'], ['t'], ['n'], ['?', U], ['ArrowRight', U]]) await P.key(k, m);
      let s = await X.S(); if (s.queue || s.tasks || s.list || s.on !== 'cobble') return s;
      const r = await said({ line: 'Enter open the one outlined', list: 'Keys \u2190\u2191\u2192\u2193 move Enter go in Backspace back, or close Esc to the tree of projects', tasks: ['The task list', 'Tasks1'], keys: 'Keys', queue: ['The Queue: what waits on you', 'Queue3'],
        shut: 'Close', page: 'Close the page', open: 'Open decision page' }, ['What waits on you in this session. 2 questions wait in other sessions.', 'The button on the card shows this question\u2019s decision page here.'])(X); if (r !== true) return r;
      await P.click('.q[data-handle="beds"] .acts button:nth-child(2)'); if (!await X.page()) return 'no page'; await P.click('#queue-page-close'); if ((await X.S()).page) return 'the page stays';
      await X.to('#projects&keys'); await P.click('.lq-b'); s = await X.S(); if (!s.queue) return s; await P.click('.lq-b'); await P.click('.cd-mine-b'); s = await X.S(); return !s.queue && s.tasks || s;
    });
    // the two crosses, of the Queue's drawer and of the task list: a key only where it closes from inside, and Esc only outside the window, whose own it is
    const crosses = async (X) => { await X.P.evaluate(`document.querySelector('.cd-mine-b').click(); true`); return X.P.evaluate(`[document.querySelector('#queue-close').title, document.querySelector('.cd-drawer .cd-x').title].join()`); };
    for (const [what, b, inside, outside] of [['with nothing told', null, 'Close (q),Close (t)', 'Close (q or Esc),Close (t or Esc)'], ['with other keys', OTHER, 'Close (F6),Close (Alt+t)', 'Close (F6 or Esc),Close (Alt+t or Esc)'], ['where the key is one of the Queue\u2019s too', { 'overview.queue': ['d'] }, 'Close,Close (t)', 'Close (Esc),Close (t or Esc)'], ['where the second key is not', { 'overview.queue': ['d', 'F6'], 'overview.tasks': [] }, 'Close (F6),Close', 'Close (F6 or Esc),Close (Esc)']])
      T(`${what} the crosses of the drawer and of the task list name a key only where it closes them, and Esc only outside the window of Ship of Tools`, b, '#projects&keys', async (X) => { const a = await crosses(X); await X.P.evaluate(`document.querySelector('.cd-mine-b').click(); true`); await X.to(''); const c = await crosses(X); return a === inside && c === outside || [a, c]; });
    T('one of the two along the projects without a key is left out alone', { 'workspace.cycle_prev': [] }, '#projects&keys', async ({ P }) => { const w = (await words(P)).line; return w === 'q Queue t tasks Shift+\u2192 the next project Enter open the one outlined ? all keys' || w; });

    T('Shift+Enter as the next question moves on from a reply and from an answer, and sends neither', { 'queue.next': ['Shift+Enter'] }, '#queue&keys', async (X) => {
      await X.rest(); await X.inReply('beds'); await X.P.type('not yet'); const r = await steps(X, [['Enter', U, { card: 'gate' }], ['', 0, {}]]); if (r !== true) return r; await X.rest(); await X.P.key('Enter', U); return (await X.S()).card === 'trays' && !X.replies.length || [await X.S(), X.replies];
    });
    T('on the Sandbox page the other key goes into the session, and Ctrl+Enter does not', OTHER, '#sandbox&keys', async ({ P, H }) => {
      if (!await until(P, `!!document.activeElement.closest('#cards-sandbox [data-session]')`, 3000)) return 'no row has the keys'; await P.key('Enter', C); if (H.goto.length) return H.goto; await P.key('F4'); await P.key('Enter'); return JSON.stringify(H.goto) === '["stray","stray"]' || H.goto;
    }, [...ROWS(), row('stray', '', { repo: 'Unlisted thing', state: 'idle', summary: 'on nothing of these' })]);
    T('on the Sandbox page the open Queue stands beside the session rows, not over them, and the keys are on a row that is in sight', {}, '#sandbox&keys', async ({ P }) => {
      const at = () => P.evaluate(`(() => { const d = document.getElementById('queue-drawer'), r = [...document.querySelectorAll('#cards-sandbox [data-session]')].map((e) => e.getBoundingClientRect()), a = document.activeElement.closest('[data-session]'), b = a && a.getBoundingClientRect(); return { drawer: d.hidden ? 0 : d.getBoundingClientRect().right, rows: r.length, left: Math.min(...r.map((x) => x.left)), seen: b ? document.elementFromPoint(b.left + b.width / 2, b.top + b.height / 2).closest('[data-session]') === a : null }; })()`);
      if (!await until(P, `!!document.activeElement.closest('#cards-sandbox [data-session]')`, 3000)) return 'no row has the keys'; const a = await at(); await P.evaluate(`window.__row = document.activeElement; true`); await P.key('q'); await P.evaluate(`document.querySelector('#cards-sandbox [data-session]').focus(); true`); const b = await at(); await P.key('ArrowDown'); const c = await at(); await P.click('#queue-close'); const d = await at();
      return a.drawer === 0 && a.seen && b.drawer > 400 && b.left >= b.drawer && b.seen && c.seen && d.drawer === 0 && d.left === a.left || [a, b, c, d];
    }, [...ROWS(), row('stray', '', { repo: 'Unlisted thing', state: 'idle', summary: 'on nothing of these' }), row('other', '', { repo: 'Unlisted thing', state: 'idle', summary: 'nor this' })]);
    // a project whose page is longer than the window, scrolled to a place of the person's own
    const TALL = [1, 2, 3, 4, 5, 6, 7, 8].flatMap((n) => [['node', 'cobble'], ['title', 'Bed number ' + n], ['met_when', 'it is walked'], ['order', 10 + n], ['state', 'open']].map(([field, value]) => ({ kind: 'goal', id: 'tall' + n, field, value })));
    const tall = async ({ P, H }) => { H.other(TALL); if (!await until(P, `!!document.querySelector('.cd-surface') && document.querySelector('.cd-surface').scrollHeight > document.querySelector('.cd-surface').clientHeight + 300`, 6000)) return false; await P.evaluate(`document.querySelector('.cd-surface').scrollTop = 120; true`); return true; };
    const surface = (P) => P.evaluate(`(() => { const s = document.querySelector('.cd-surface'), c = getComputedStyle(s); return [c.overflowY, s.scrollTop, s.clientWidth]; })()`);
    T('what a decision page lies over shows no scrollbar, and keeps its place and its width', {}, '#project=cobble&open&keys', async (X) => {
      const { P, rest } = X; if (!await tall(X)) return 'too short'; await P.key('q'); await P.evaluate(`document.querySelector('.cd-surface').scrollTop = 120; true`); await rest(); const a = await surface(P); await P.key('ArrowRight', C); if (!await X.page()) return 'no page'; const b = await surface(P); await P.key('ArrowLeft', C); await P.pause(200); const c = await surface(P);
      return a[0] === 'auto' && a[1] === 120 && JSON.stringify(b) === JSON.stringify(['hidden', 120, a[2]]) && JSON.stringify(c) === JSON.stringify(a) || [a, b, c];
    });
    // what the browser itself does by a key the page left alone
    const stopped = (P) => P.evaluate(`window.__stopped = null; addEventListener('keydown', (e) => { __stopped = e.defaultPrevented; }); true`), was = (P) => P.evaluate('__stopped');
    T('today\u2019s key of an action on another key scrolls nothing by the browser: Space on a task and beside it, and Shift with an arrow along the projects; Space still presses the button it is on', { 'overview.task_done': ['z'], 'workspace.cycle_next': ['Alt+l'], 'workspace.cycle_prev': ['Alt+h'] }, '#project=cobble&open&task=t4&keys', async (X) => {
      const { P, H } = X; if (!await tall(X)) return 'too short'; await stopped(P); for (const sel of ['.cd-task[data-task="t4"]', '.cd-gh']) { await P.evaluate(`document.querySelector('${sel}').focus({ preventScroll: true }); document.querySelector('.cd-surface').scrollTop = 120; true`); for (const m of [{}, U, { repeat: true }]) { await P.key(' ', m); await P.pause(500); const s = await surface(P); if (s[1] !== 120 || !await was(P) || H.changes.length) return [sel, m, s, H.changes]; } }
      await P.evaluate(`document.querySelector('.cd-keys-b').focus({ preventScroll: true }); true`); await P.key(' '); const l = (await X.S()).list; await P.key(' '); await X.to('#projects'); await X.to('#projects&keys'); for (const k of ['ArrowRight', 'ArrowLeft']) { await P.key(k, U); if ((await X.S()).on !== 'cobble' || !await was(P)) return [k, await X.S(), await was(P)]; } await P.key('l', A); return l && (await X.S()).on === 'plot' || [l, await X.S()];
    });
    T('with nothing changed Space beside a task scrolls the page by the browser, as ever', {}, '#project=cobble&open&keys', async (X) => { const { P } = X; if (!await tall(X)) return 'too short'; await P.evaluate(`document.querySelector('.cd-gh').focus({ preventScroll: true }); true`); await P.key(' '); let s = null; for (let k = 0; k < 100 && !(s && s[1] > 200); k++) { await P.pause(50); s = await surface(P); } return s[1] > 200 || s; });
    T('the title names the places whose keys the page takes, in each of five states, and nothing with the keys elsewhere', OTHER, '#projects', async (X) => {
      const r = [], say = async () => { await X.P.pause(150); r.push((await X.S()).title); };
      await say(); await X.to('#projects&keys'); await say(); await X.P.key('F6'); await say(); await X.rest(); await X.P.key('o'); await X.page(); await say(); await X.to('#projects'); await say();
      await X.to('#queue&keys'); await say(); await X.rest(); await X.P.key('o'); await say(); await X.to('#queue'); await say(); await X.to('#projects&keys'); await X.P.key('F6'); await X.to('#sandbox&keys'); await say();
      const want = ['', ' (keys: overview)', ' (keys: overview queue)', ' (keys: overview queue queue.page)', '', ' (keys: queue)', ' (keys: queue queue.page)', '', ' (keys: overview)'];
      return JSON.stringify(r) === JSON.stringify(want) || r;
    });
    T('what the page asks goes to its own address with every other member of its query, and without the keys', OTHER, '#projects&keys', async ({ P, H }) => {
      await P.key('l'); await P.key('F6'); await P.pause(200); const u = [...new Set(P.requests.filter((r) => r.method === 'POST').map((r) => r.url))];
      return u.length === 1 && u[0] === `${P.origin}/${PAGE}?from=window&k=2` && ['shared.read', 'states', 'select'].every((v) => H.posts.some((q) => q.verb === v)) || u;
    });
    // a key that an action of the overview and one of the Queue both have is told to both; the page goes by where the keys are
    T('F7 for the task list and for the next question: on the cards the list alone, in the drawer the question alone', { 'overview.tasks': ['F7'], 'queue.next': ['F7'] }, '#projects&keys', (X) => steps(X, [['F7', 0, { tasks: true, card: 'beds' }], ['F7', 0, { tasks: false }], ['q', 0, { queue: true, card: 'beds' }], ['F7', 0, { card: 'gate', tasks: false }]]));
    T('d for the task list and to dismiss: on the cards, the drawer shut or open beside them, the list alone; in the drawer the question alone, and nothing in its first second, nor held down, nor where nothing waits', { 'overview.tasks': ['d'], 'queue.dismiss': ['d'] }, '#projects&keys', async (X) => {
      const { P, H, S, rest, replies } = X, tasks = (on) => steps(X, [['d', 0, { tasks: on, left: 3 }]]); let r = [await tasks(true), await tasks(false)]; await P.key('q'); r.push(await steps(X, [['d', 0, { tasks: false, left: 3 }]]));
      await rest(); r.push(await steps(X, [['d', { repeat: true }, { tasks: false, left: 3 }]])); if (replies.length) return replies;
      await P.evaluate(`document.querySelector('.cd-line .cd-name').focus(); true`); r.push(await steps(X, [['', 0, { queue: true, on: 'cobble' }], ['d', 0, { tasks: true, left: 3 }], ['d', 0, { tasks: false, left: 3 }]])); if (replies.length) return replies;
      await P.evaluate(`document.querySelector('.q[data-handle="beds"] .opt').focus(); true`); await rest(); await P.key('d'); await P.pause(300); r.push(replies.length === 1 && replies[0][0] === 'beds' && !(await S()).tasks || replies);
      H.rows = []; if (!await until(P, `!document.querySelector('#queue-drawer .q')`, 8000)) return 'the cards stay'; await rest(); r.push(await steps(X, [['d', 0, { tasks: false, queue: true }]])); return r.every((x) => x === true) && replies.length === 1 || r;
    });
    // Space is a key of both without any change: it marks a task done, and scrolls a decision page
    T('Space, with nothing changed, marks a task done and scrolls no page while the keys are on it, and scrolls a page and marks nothing while they are in the Queue', {}, '#project=cobble&open&task=t4&keys', async (X) => {
      const { P, H, S, rest } = X; if (!await until(P, `(document.activeElement.closest('.cd-task') || { dataset: {} }).dataset.task === 't4'`)) return 'the task has not the keys';
      await P.key('q'); await rest(); await P.key('ArrowRight', C); if (!await X.page()) return 'no page'; await P.key(' '); let s = await S(); if (H.changes.length || s.got.join() !== 'page 1') return [H.changes, s.got];
      await P.key('q'); await P.pause(200); await P.evaluate(`document.querySelector('.cd-task[data-task="t4"]').focus(); true`); await P.key(' '); await until(P, `!!document.querySelector('[data-task="t4"].done')`, 3000); return H.changes.length === 1 && (await S()).got.length === 1 || [H.changes, (await S()).got];
    });
    // what a test cannot press: a letter with Caps Lock on, and a character typed with AltGr, for which some systems say Ctrl and Alt
    const press = (o) => `document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...${JSON.stringify(o)} })); true`;
    T('a letter counts with Caps Lock on, and with Shift only where Shift is named; a character typed with AltGr is itself', { 'overview.keys': ['@'] }, '#projects&keys', async (X) => {
      const r = [], say = async (o) => { await X.P.evaluate(press(o)); const s = await X.S(); r.push(s.tasks || s.list); };
      await say({ key: 'T', shiftKey: true }); await say({ key: 'T' }); await say({ key: 'T' }); await say({ key: '@', ctrlKey: true, altKey: true }); await say({ key: '@', ctrlKey: true, altKey: true, modifierAltGraph: true });
      return JSON.stringify(r) === '[false,true,false,false,true]' || r;
    });
    T('a press made with AltGr writes a character: it moves along the cards, but not in a reply, nor in the first second, nor after the card of a reply went', { 'queue.next': ['@'], 'queue.dismiss': ['#'] }, '#queue&keys', async (X) => {
      const { P, H, S, rest, replies } = X, alt = (key) => P.evaluate(press({ key, ctrlKey: true, altKey: true, modifierAltGraph: true })), at = async () => (await S()).card, r = [];
      await X.to('#projects&keys'); await X.to('#queue&keys'); await alt('@'); await alt('#'); r.push(await at()); await rest(); await alt('@'); r.push(await at()); await rest(); await P.click('#queue-drawer .q[data-handle="gate"] .reply input'); await alt('@'); await alt('#'); r.push(await at());
      await P.key('x'); H.rows = H.rows.filter((x) => x.handle !== 'gate'); if (!await until(P, `!!document.querySelector('.told:not([hidden])')`, 8000)) return 'nothing is said'; const w = await at(); await rest(); await alt('@'); await alt('#'); r.push(await at() === w, (await S()).said); return JSON.stringify(r) === JSON.stringify(['beds', 'gate', 'gate', true, 'The question you were answering is gone: press Ctrl+\u2191 to go on.']) && !replies.length || [r, replies];
    });
  }
  // ------------------------------------------------------------------------------------------------ the hub's own order of the projects
  part('G', 'the order the hub gives', async () => {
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
  });

  // ------------------------------------------------------------------------------------------------ a narrow window
  part('N', 'the bar and the task list', async () => {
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
  });
  for (const size of [[1366, 768], [710, 700]]) part('N', `the Sandbox page alone, at ${size.join('x')}`, async () => {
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
  });
  // ------------------------------------------------------------------------------------------------ a button while what it opens is open
  for (const [where, hash, list] of [['on the line', '#projects', false], ['in a project', '#project=cobble&open', false], ['in the task list', '#projects', true]]) part('O', `the buttons that open something, ${where}`, async () => {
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
  });
}
await run();
