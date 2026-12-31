// The Queue on the projects page: the questions sessions wait on (queue-common.js, window.WaitingQueue), as a drawer on
// the left over the skin's screens, in its own look (base.css). The page owns it and the skin does not know
// it: the page gives the skin a button for the bar (the Queue and its count) and a key to say in its line of keys, and
// tells the skin the room the drawer takes, so that the line of cards and a project use the room beside it.
// One key opens and closes it (ProjectsKeys, in the cards skin's file, has every key named here), and Escape closes it, unless the keys are in the skin while the skin has something of its own open
// (its task list, a form, its list of keys), which Escape closes first. The Queue's own keys act while the keys are in it:
// Tab among a card's controls, and a key each for the next and the previous card, to show the card's decision page as its button
// does, to shut it, and to dismiss. The skin's own keys pressed in the Queue (the task list, a new task, the list of keys) are
// passed to the skin.
// Its rows are the answer of the page's own channel, asked every 3 s.
// A decision page is shown in a pane beside the drawer, over the rest of the window; where the window is too narrow for both,
// the drawer is above and the page below (queue.css). Ship of Tools gives its address (the verb open, with
// embed), one at a time, served in a sandbox: the framed page cannot read this page or answer for it. The keys stay in the
// Queue, and a click into the framed page, whose own document would have them, gives them back at once. The pane follows the
// current card, and shuts when that card is answered or has no page, when the Queue shuts, and when the keys go to the skin. Where the question
// of the page shown goes away by itself, the page stays, and a line at the pane's foot says what became of it (card.left, queue-common.js).
// While it is shown, the keys that scroll a decision page (scrollKey in queue-common.js) scroll the framed page when pressed in the
// Queue, and do nothing else there: the frame is told, once a key event, with the message { type: 'sot-scroll', by: 'line' or 'page', dir: 1 or -1 }, and what Ship of Tools
// puts in a web page it serves for a frame does the scrolling. A picture or plain text has none of it, and is not scrolled. The same tells where the reader
// is, each time the page has stopped scrolling, and takes it back once a page written again is loaded: { type: 'sot-place', near, by, top }.
// The page may ask for the Queue alone (alone), over the whole window with no bar: the same drawer, its cards at the same width in as many columns
// as fit, for one session or for every one, or in one column beside the page shown. It is then the page's address that
// opens and closes it: its own key and Escape do not, there is no close button, and Escape shuts the page shown. A card outside what is
// asked for is hidden and kept, so that the words of a reply stay; and the drawer comes back with its current card where it stood.
//   window.ProjectsQueue.mount({ frame, root, skin, host, redraw, source, title, person, onRows, shown, projects })
//     frame     the element the skin's root stands in, positioned; the drawer is put in it, below the skin's bar
//     root      the skin's root;  skin  the skin (its room, key, layered, top and focusKeys);  host  the skin's host
//     redraw    the page's own redraw, after the button is given to the skin
//     source    (live, missed, gone) => the sentence at the Queue's top (gone: the page's address has no channel)
//     person    () => the person's name, for a question that begins with it
//     title     what a disabled answer says while the Queue is not live
//     onRows    (rows, live) => called each time the Queue has drawn its rows, for a page that shows the sessions too
//     shown     () => the element that stands in the layout's place, where the page shows another there (its own by default)
//     projects  () => the projects' answer the page drew, so that inside a project the Queue holds that project's rows
//     keys      () => whether the page has the keys, where the page is told so by its window (true by default)
//     onLeft    () => called when the keys leave the Queue
//     inWindow  () => whether the page is in the window of Ship of Tools, whose own key Escape is
//     scopes    told each time where the Queue's keys hold: [], ['queue'] or ['queue', 'queue.page'], in place of the title below; and ['queue', 'left'] while
//               no page is shown and the caret is over words in a reply, where Ctrl+Left, which the window would take, moves it
// The page's title says which arrows held with Ctrl the Queue takes at the moment, for the window to leave to the page: it ends
// with ' (arrows: up down right)' while the Queue has the keys, with ' (arrows: up down left right)' while a page is shown too,
// and with neither otherwise.
//   -> a Promise of the Queue ({ open(on), alone(session, keys) (the Queue alone, for the session of that row or handle, or '' for every one;
//      null: the drawer as it was), isOpen, holds (the focus is in it), letGo() (it lets that go), shutPage(), sayKeys(), drawer, button }), or null when queue-common.js is not there
(() => {
'use strict';
const make = (tag, attrs = {}) => { const e = document.createElement(tag); for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v); return e; };
const editable = (t) => !!(t && t.matches && t.matches('input, select, textarea, [contenteditable]:not([contenteditable="false"])'));

async function mount(o) {
  if (!window.WaitingQueue) return null;
  const WQ = window.WaitingQueue, K = window.ProjectsKeys, { frame, root, skin, host } = o;
  WQ.use(K);
  // the drawer, with the ids its look is written for (base.css)
  const drawer = make('aside', { id: 'queue-drawer', 'aria-labelledby': 'queue-heading' });
  drawer.hidden = true;
  drawer.innerHTML = '<header><h2 id="queue-heading" tabindex="-1">Queue</h2><button type="button" id="queue-new" aria-live="polite" hidden></button><button type="button" id="queue-close" aria-label="Close the Queue">&#215;</button></header>'
    + '<div id="queue-body"><p id="queue-source" role="status"></p><section id="queue-blocked" aria-label="Waiting on you"></section><p id="queue-empty" hidden>The Queue is empty.</p>'
    + '<section id="queue-prompts" hidden><h3 id="queue-prompt-heading">Stuck on a prompt</h3><div id="queue-prompt-cards"></div></section></div>';
  frame.classList.add('lq-frame');
  frame.appendChild(drawer);
  // the pane a card's decision page is shown in
  const pane = make('section', { id: 'queue-page', 'aria-labelledby': 'queue-page-name' });
  pane.hidden = true;
  pane.innerHTML = '<header><h2 id="queue-page-name"></h2><button type="button" id="queue-page-close" aria-label="Close the page" title="Close the page">&#215;</button></header><p role="status">Opening the page\u2026</p><p id="queue-page-line" role="status" hidden></p>';
  frame.appendChild(pane);
  const $ = (id) => drawer.querySelector('#' + id);
  // at the head of the Queue alone, while no page is shown: the key that shows the current card's page
  const room = make('p', { id: 'queue-room' });
  room.hidden = true;
  $('queue-new').after(room);   // after the button, which does not move as the hint comes and goes
  // its button, for the skin's bar: the Queue, how many wait, and its key
  const button = make('button', { type: 'button', class: 'lq-b', 'aria-controls': 'queue-drawer', 'aria-expanded': 'false', title: 'The Queue: what waits on you' + K.hint('overview.queue') });
  // inside a project the count is that project's, and the button says so beside it
  button.innerHTML = 'Queue<span class="lq-n">0</span><span class="lq-s" hidden>in this project</span>';
  // its key's marks, two or more together in one element, since the button spaces what it holds
  const marks = K.parts(K.spelled('overview.queue')).map((p) => { const k = document.createElement('kbd'); k.textContent = p; return k; }), marksIn = marks.length > 1 ? button.appendChild(make('span')) : button;
  marks.forEach((k, i) => marksIn.append(...(i ? ['+', k] : [k])));
  pane.querySelector('#queue-page-close').title += K.hint('queue.page.close');
  const count = button.querySelector('.lq-n');
  // the Queue's keys act while the keys are in it, its page's pane included (or nowhere); the skin's act while they are in the skin
  // (nowhere, for the Queue alone, only while the page has the keys)
  const active = () => !drawer.hidden && (drawer.contains(document.activeElement) || pane.contains(document.activeElement) || ((!document.activeElement || document.activeElement === document.body) && (!ALONE || !o.keys || o.keys())));
  // ALONE: the session the Queue is alone for ('' for every one), and the drawer as it was before, to bring it back: whether it was open
  // and had the keys, its current card (at), where the keys were last and how far from the top that card stood (y); to: a card the person
  // moved to since; or null
  // COUNT: how many wait of those shown, and in all;  now: the current card
  let ALONE = null, COUNT = { shown: 0, all: 0 }, now = null;
  // the keys of a page shown, before the Queue's own: those that scroll it are told to its frame, and with the Queue alone Escape shuts it. One of
  // today's scrolling keys that the person gave to nothing here does nothing: Space above all, which would press the answer the keys are on
  window.addEventListener('keydown', (e) => {
    if (!PAGE.card || e.defaultPrevented || e.isComposing || !active()) return;
    const s = WQ.scrollKey(e), f = pane.querySelector('iframe'), t = e.target;
    if (s) { e.preventDefault(); if (f) f.contentWindow.postMessage({ type: 'sot-scroll', by: s[0], dir: s[1] }, '*'); }
    else if (e.key === 'Escape' && ALONE && !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey) { e.preventDefault(); shutPage(true); }
    else if ([' ', 'ArrowUp', 'ArrowDown', 'PageUp', 'PageDown'].includes(e.key) && (t.type === 'checkbox' || !editable(t)) && !WQ.ticks(e) && !WQ.given(e)) e.preventDefault();
  }, true);
  const list = WQ.createList({ blocked: $('queue-blocked'), prompts: $('queue-prompts'), promptCards: $('queue-prompt-cards'), empty: $('queue-empty'), news: $('queue-new'), shownPage: () => PAGE.card,
    scrollRoot: $('queue-body'), reply: true, isActive: active, around: [drawer, pane], snapshotTitle: o.title || '', person: o.person, openPage: showPage, onCurrent: followCard, onCount: (n, all) => { COUNT = { shown: n, all }; count.textContent = String(n); } });
  // card: the card whose page is shown or on its way, or null; key: which page; n: the last one asked for; turn: the asks, one
  // after another, since each answer ends the page of the one before; said: the card that was told why its page is not shown
  // about: whose page, and of which question; at: its address, once it is shown; place: where its reader is, as the frame last told it, or null
  const PAGE = { card: null, key: '', n: 0, turn: Promise.resolve(), said: null, about: '', at: '', place: null };
  // only from the frame shown, and only its three members: a script of the framed page can say the like, so nothing else rests on it
  window.addEventListener('message', (e) => {
    const f = pane.querySelector('iframe'), m = e.data;
    if (!f || e.source !== f.contentWindow || !m || m.type !== 'sot-place' || typeof m.near !== 'string' || m.near.length > 200 || !Number.isFinite(m.by) || !Number.isFinite(m.top)) return;
    PAGE.place = { type: 'sot-place', near: m.near, by: m.by, top: m.top };
  });
  function sayFoot() { const line = pane.querySelector('#queue-page-line'), words = list.foot(PAGE.card); line.hidden = !words; if (line.textContent !== words) line.textContent = words; }
  // the pane for a page on its way
  function clearPane(card) {
    PAGE.at = ''; list.rereads(null); sayFoot();
    if (PAGE.said) { list.say(PAGE.said, ''); PAGE.said = null; }
    const old = pane.querySelector('iframe'), had = !!old && old === document.activeElement; if (old) old.remove();
    if (had) giveKeys();   // a click into it a moment ago: the keys would fall to nothing
    pane.querySelector('h2').textContent = card.handle; pane.querySelector('p').hidden = false;
    pane.hidden = false; frame.classList.add('lq-paged'); sayKeys();
    place(); card.node.scrollIntoView({ block: 'nearest' });
  }
  // the question and when it was asked are part of it, since a session may have written the page again for a new one, or for the same one asked again.
  // For the same one Ship of Tools is told the address shown, and says whether the page changed: the same, which stays as it is, or a new address,
  // where the frame is told where the reader was. Any other page starts at its top. Where it does not say, or the new address gives no page, the page
  // shown stays too, and it is asked once more when that is due (list.due), but not while the question is away
  function showPage(card) {
    const about = JSON.stringify([card.handle, card.page, card.data.question || card.data.summary]), key = about + card.statusAt;
    const anew = PAGE.key !== key; if (PAGE.card && (card.left && PAGE.at || !anew && !list.due(card))) return;
    const shown = PAGE.card && PAGE.about === about ? PAGE.at : '', n = ++PAGE.n;
    if (PAGE.about !== about) PAGE.place = null;
    PAGE.key = key; PAGE.card = card; PAGE.about = about;
    if (shown) list.rereads(card, anew); else clearPane(card);
    PAGE.turn = PAGE.turn.then(async () => {
      if (n !== PAGE.n) return;
      try {
        const { url, same } = await WQ.channel('open', card.handle, undefined, undefined, true, shown);
        if (n !== PAGE.n) return;
        if (shown && same) { list.rereads(null); sayFoot(); return; }
        if (!url) throw new Error('this Ship of Tools cannot show a page here, and opened it in the browser.');
        if (typeof url !== 'string' || !/^\/(?![/\\])/.test(url)) throw new Error('Ship of Tools gave an address outside this page\u2019s own.');
        // a frame does not say that its page is missing or is a file the browser would save, so the address is asked first
        const r = await fetch(url, { signal: AbortSignal.timeout(8000) }); if (r.body) r.body.cancel();
        if (n !== PAGE.n) return;
        if (!r.ok) throw new Error(`its file could not be read (${r.status}).`);
        if (!/^(text\/(html|plain)|application\/xhtml\+xml|image\/)/.test(r.headers.get('content-type') || '')) throw new Error('only a web page, a picture or plain text can be shown here. Go to the session to read it.');
        if (shown) clearPane(card);
        pane.querySelector('p').hidden = true; PAGE.at = url;
        const f = make('iframe', { title: 'The decision page of ' + card.handle, sandbox: 'allow-scripts allow-forms allow-popups', referrerpolicy: 'no-referrer', src: url });
        const was = PAGE.place;   // unless they moved in this one before it was all there
        f.addEventListener('load', () => { if (was && was === PAGE.place && f.isConnected) f.contentWindow.postMessage(was, '*'); }, { once: true });
        pane.appendChild(f);
      } catch (err) {
        if (n !== PAGE.n) return;
        if (shown && PAGE.at === shown) { list.noWord(err.late || err.name === 'TimeoutError'); return; }
        shutPage(true); PAGE.said = card;
        list.say(card, 'The page is not shown: ' + (err.embedUnsupported ? 'this window cannot show one page inside another.' : err.name === 'TimeoutError' ? 'its file did not come in time.' : err.message), false, true);
      }
    });
  }
  // shuts the pane; keys: the keys, where they were in the pane or nowhere, go back to the current card
  function shutPage(keys = false) {
    if (!PAGE.card) return;
    setTimeout(sayKeys, 0);
    const at = document.activeElement, lost = !at || at === document.body || pane.contains(at);
    PAGE.card = PAGE.place = null; PAGE.key = PAGE.at = ''; PAGE.n++; list.rereads(null);
    if (keys && lost) list.focusCurrent();
    pane.hidden = true; frame.classList.remove('lq-paged');
    const f = pane.querySelector('iframe'); if (f) f.remove();
    list.pageShut(); inSight();
  }
  // the Queue alone lays its cards out anew where a page is shut or the window has another size: the current one is brought into sight, and one of the
  // first row with the words above it
  const inSight = () => { if (!ALONE || !now) return; const b = $('queue-body'), was = b.scrollTop, first = b.querySelector('.q:not([hidden])'); now.node.scrollIntoView({ block: 'nearest' }); if (b.scrollTop !== was && first && below({ node: first }) === below(now)) b.scrollTop = 0; };
  // told the Queue's current card each time it is set: the pane shows that card's page, or shuts
  function followCard(card, moved) {
    now = card; sayRoom(); if (ALONE && moved) ALONE.to = card;
    if (!PAGE.card) return;
    if (!card || !card.page || !PAGE.card.node.isConnected) { shutPage(true); return; }
    sayFoot(); showPage(card);
  }
  const overWords = () => !!now && document.activeElement === now.input && !!now.input.value;   // the caret is over words typed in the current card's reply
  // not while that key moves the caret
  function sayRoom() {
    room.hidden = !ALONE || !now || !now.page || overWords();
    room.textContent = (K.name('queue.page.open') || 'The button on the card') + ' shows the decision page of the current question.';
  }
  // the title, as the head of this file says it
  const TITLE = document.title;
  const holds = () => !drawer.hidden && (drawer.contains(document.activeElement) || pane.contains(document.activeElement));
  let held = false;
  function sayKeys() {
    // a control disabled as its answer is sent loses the focus to nothing, which is no leaving: the next card has it
    // the key that closes the drawer from inside it, and Esc where that is not the window's
    const shuts = [K.name('overview.queue', false, true), !(o.inWindow && o.inWindow()) && 'Esc'].filter(Boolean).join(' or '); $('queue-close').title = 'Close' + (shuts && ` (${shuts})`);
    const was = held; held = holds(); if (was && !held && !active() && o.onLeft) o.onLeft();
    if (o.scopes) { o.scopes(!active() || (o.keys && !o.keys()) ? [] : PAGE.card ? ['queue', 'queue.page'] : overWords() ? ['queue', 'left'] : ['queue']); return; }
    const t = TITLE + (!active() || (o.keys && !o.keys()) ? '' : PAGE.card || overWords() ? ' (arrows: up down left right)' : ' (arrows: up down right)');
    if (document.title !== t) document.title = t;
  }
  let last = null;   // where the keys were last in the drawer
  document.addEventListener('focusin', (e) => {
    if (drawer.contains(e.target)) last = e.target; else if (!pane.contains(e.target)) shutPage();
    sayKeys(); sayRoom();
  });
  document.addEventListener('focusout', () => setTimeout(() => { sayKeys(); sayRoom(); }, 0));
  drawer.addEventListener('input', () => { sayKeys(); sayRoom(); });
  // the keys to where they were on the current card, else to the card
  const giveKeys = () => list.focusCurrent(last);
  const letGo = () => { if (holds()) document.activeElement.blur(); };
  // a click into the framed page takes the keys to its document, where none reaches this one: they go back to where they were
  // on the card. The mouse still scrolls the framed page and selects in it.
  window.addEventListener('blur', () => setTimeout(() => {
    const f = document.activeElement;
    if (!PAGE.card || !f || f.tagName !== 'IFRAME' || !pane.contains(f)) return;
    giveKeys();
  }, 0));
  // In WebKitGTK the second press of a double click on the page's words says nothing of the window, and the page does not get the keys: the control
  // that had them only loses them, to nothing. It is told from one disabled as its answer is sent, and from the window taking the keys away.
  document.addEventListener('focusout', (e) => {
    const t = e.target, f = PAGE.card && pane.querySelector('iframe');
    if (f && f.matches(':hover')) setTimeout(() => { if (PAGE.card && document.activeElement === document.body && t.isConnected && !t.disabled && (!o.keys || o.keys())) giveKeys(); }, 0);
  });
  const Q = { rows: null, state: {}, missed: 0, gone: false };
  // Inside a project the Queue holds that project's questions alone: those of the sessions of the project in front and of
  // its subprojects, a session being tied to a project by the repository's name. On the home page it holds everything. The Queue
  // alone holds those of the one session asked for, by its row or its handle, or everything.
  let scopeId = '';
  function scopeNow() {
    if (ALONE) { const s = ALONE.session; return s ? { id: 'session ' + s, has: (row) => row.row === s || row.handle === s } : null; }
    if (!o.projects || skin.screen !== 'project') return null;
    const all = (o.projects() || {}).projects || {}, here = Object.values(all).find((x) => x.here); if (!here) return null;
    const names = new Set(), seen = new Set();
    const add = (id) => { const p = all[id]; if (!p || seen.has(id)) return; seen.add(id); names.add(String(p.name).toLowerCase()); for (const q of p.parts || []) add(q.id); };
    add(here.id);
    return { id: here.id, name: here.name, has: (row) => names.has(String(row.repo || '').toLowerCase()) };
  }
  function render() {
    const sc = scopeNow(), id = sc ? sc.id : '';
    if (id !== scopeId) { scopeId = id; list.anew(); }
    button.querySelector('.lq-s').hidden = !sc;
    list.render(ALONE && !Q.rows ? [] : rowsNow(), !!Q.rows, Q.state, sc ? sc.has : null);
    const body = $('queue-body'), anchor = body.querySelector('.q:not([hidden])'), top = anchor ? anchor.getBoundingClientRect().top : 0;   // the list itself keeps its cards where they stood
    place();   // the button's words changed: the bar may have another line
    $('queue-empty').textContent = !Q.rows ? 'No question to show.' : sc ? 'Nothing waits on you in this project.' : 'The Queue is empty.';
    const base = o.source(!!Q.rows, Q.missed, Q.gone);
    const s = $('queue-source'); s.textContent = ALONE ? sayAlone(base) : sc ? `${sc.name}: what waits on you in this project. On the home page the Queue holds everything that waits on you.${base ? ' ' + base : ''}`
      : `What waits on you: the questions sessions have asked and cannot go on without.${base ? ' ' + base : ''}`; s.hidden = !s.textContent;
    if (body.scrollTop && anchor && anchor.isConnected && !anchor.hidden) body.scrollTop += anchor.getBoundingClientRect().top - top;
    sayKeys();
    if (o.onRows) o.onRows(rowsNow(), !!Q.rows);   // the page may show the same sessions elsewhere (on its cards)
  }
  // the words of the Queue alone: where it shows no card, what is so, with no claim on what waits before Ship of Tools has
  // answered; answers the line at its top
  function sayAlone(base) {
    const more = COUNT.all - COUNT.shown, key = K.name('queue.toggle'), others = !more ? '' : (more === 1 ? ' 1 question waits in another session' : ` ${more} questions wait in other sessions`) + (key ? `: ${key} shows ${more === 1 ? 'it' : 'them'}.` : '.');
    $('queue-empty').textContent = Q.gone ? 'Ship of Tools does not answer at this address.' : !Q.rows ? 'Asking Ship of Tools what waits on you' + (Q.missed ? '; it has not answered yet.' : '.')
      : others ? 'Nothing waits on you in this session.' + others : 'Nothing waits on you.';
    if (!Q.rows || !now) return Q.rows ? base : '';   // a card stands under the line while its page is read, whether or not it waits: nothing moves then
    return (ALONE.session ? 'What waits on you in this session.' + others : 'What waits on you: the questions sessions have asked and cannot go on without.') + (base ? ' ' + base : '');
  }
  const rowsNow = () => (Q.rows ? [...Q.rows.values()] : []);
  // the page's own channel: asked every 3 s once it answers, every 30 s until then; an address with no channel is not
  // asked again; a hidden page asks nothing, and asks at once when shown
  let timer = 0, asking = false;
  async function ask() {
    if (Q.gone || asking || document.hidden) return;
    asking = true; clearTimeout(timer);
    try { const a = await WQ.channel('states'); Q.state = a; Q.rows = new Map(a.rows.map((r) => [r.handle, r])); Q.missed = 0; }
    catch (err) { Q.missed++; if (err.gone) { Q.rows = null; Q.gone = true; } }
    asking = false;
    render();
    if (!Q.gone && !document.hidden) timer = setTimeout(ask, Q.rows ? 3000 : 30000);
  }
  document.addEventListener('visibilitychange', () => { clearTimeout(timer); timer = 0; if (!document.hidden) ask(); });
  // below the skin's bar, beside its screens; the Queue alone from the top of the page
  const place = () => { const r = (o.shown ? o.shown() : root).getBoundingClientRect(), f = frame.getBoundingClientRect(); drawer.style.top = pane.style.top = `${ALONE ? 0 : Math.max(0, r.top - f.top + skin.top)}px`; };
  // each time the skin has drawn: the drawer's place, and its rows again when the project in front changed
  new MutationObserver(() => { place(); const sc = scopeNow(); if ((sc ? sc.id : '') !== scopeId) render(); }).observe(root, { attributes: true, attributeFilter: ['data-drawn'] });
  window.addEventListener('resize', () => { place(); inSight(); });
  let before = null;   // where the keys were when the Queue opened, to give them back
  function open(on) {
    if (ALONE || on === !drawer.hidden) return;
    if (!on) shutPage(true);
    if (on) before = document.activeElement && document.activeElement !== document.body ? document.activeElement : null;
    drawer.hidden = !on;
    button.setAttribute('aria-expanded', String(on)); button.classList.toggle('on', on);
    place();
    skin.room({ left: on ? drawer.getBoundingClientRect().width : 0 });
    if (on) { list.anew(); render(); $('queue-heading').focus({ preventScroll: true }); list.activate(); sayKeys(); return; }
    sayKeys();
    const lost = !document.activeElement || document.activeElement === document.body || drawer.contains(document.activeElement);
    const back = before && before.isConnected && before.getClientRects().length ? before : null, was = before;
    before = null;
    if (!lost) return;
    // where the keys were; if the skin drew that place again meanwhile, the skin puts them back; else the Queue's button
    if (back) back.focus({ preventScroll: true });
    else if (!(was && skin.focusKeys && skin.focusKeys()) && button.isConnected) button.focus({ preventScroll: true });
  }
  const below = (card) => card.node.getBoundingClientRect().top - $('queue-body').getBoundingClientRect().top;
  // The drawer as it was: its current card where it stood, with the keys where they were on it; or the card the person moved to meanwhile
  function bringBack(was) {
    const moved = !!was.to && list.restoreCurrent(was.to.handle, false), keys = holds();
    list.shownAgain();
    if (!moved) { if (!was.at || !list.restoreCurrent(was.at.handle, false)) return; last = was.last; }
    if (keys) giveKeys();
    if (moved) now.node.scrollIntoView({ block: 'nearest' }); else $('queue-body').scrollTop += below(now) - was.y;
  }
  // The Queue alone, for the session of that row or handle or for every one (''); null brings the drawer back, open or shut as it was.
  // From one to the other the current card stays, with its page, where it is still among those shown. keys: whether the page has them.
  function alone(session, keys) {
    if (session === null) {
      if (!ALONE) return;
      const was = ALONE;
      shutPage(); if (!was.open || !was.held) letGo();
      ALONE = null; list.anew(); drawer.hidden = !was.open; $('queue-close').hidden = false; frame.classList.remove('lq-alone');
      render();
      if (was.open) bringBack(was);
      return;
    }
    const first = !ALONE, came = first || ALONE.session !== session || keys && !ALONE.keys;   // the window takes the keys away as it closes the Queue
    if (first) {
      shutPage(); ALONE = { session, open: !drawer.hidden, held: holds(), at: now, last, y: now ? below(now) : 0, to: null };
      if (!ALONE.held && document.activeElement && document.activeElement !== document.body) document.activeElement.blur();
      drawer.hidden = false; $('queue-close').hidden = true; frame.classList.add('lq-alone');
    }
    if (came || (keys && !holds())) list.shownAgain();
    if (came) {
      ALONE.session = session; list.anew(true); render(); if (first && !ALONE.open) list.activate(false);
      if (now) now.node.scrollIntoView({ block: 'nearest' });
      ask();
    }
    ALONE.keys = keys;
    if (!keys) letGo(); else if (came || !holds()) giveKeys();   // each opening gives them, so that a stray key after it answers nothing
    sayKeys();
  }
  button.addEventListener('click', () => open(drawer.hidden));
  $('queue-close').addEventListener('click', () => open(false));
  pane.querySelector('#queue-page-close').addEventListener('click', () => shutPage(true));
  // after the Queue's own keys (its listener came first), before the skin's
  window.addEventListener('keydown', (e) => {
    if (e.defaultPrevented || e.isComposing || WQ.ticks(e)) return;
    const t = e.target, typing = editable(t), inQueue = drawer.contains(t);
    const empty = !!now && t === now.input && !t.value && !K.writes(e);   // a reply with no words for the caret to move over
    if (PAGE.card && active() && K.is('queue.page.close', e) && (!typing || t.type === 'checkbox' || empty)) { e.preventDefault(); e.stopPropagation(); if (!e.repeat) shutPage(true); return; }
    // a key that is also one of the Queue's is the Queue's alone while the keys are in it, a card current or none
    if (active() && !typing && ['next', 'previous', 'page.open', 'dismiss'].some((a) => K.is('queue.' + a, e))) { e.preventDefault(); e.stopPropagation(); return; }
    if (ALONE) return;
    if (K.is('overview.queue', e) && !typing) { e.preventDefault(); if (!e.repeat) open(drawer.hidden); return; }
    if (e.key === 'Escape' && !e.ctrlKey && !e.altKey && !e.metaKey && !(K.told && e.shiftKey) && !drawer.hidden && (inQueue || (!typing && !skin.layered))) { e.preventDefault(); open(false); return; }
    if (inQueue && !typing && ['overview.tasks', 'overview.new_task', 'overview.keys'].some((a) => K.is(a, e))) skin.key(e);
  }, true);
  host.bar = [button];
  host.keys = K.spelled('overview.queue') ? [[K.spelled('overview.queue'), 'Queue']] : [];
  render();
  ask();
  o.redraw();
  place();
  return { open, alone, get isOpen() { return !drawer.hidden; }, get holds() { return holds(); }, letGo, shutPage, sayKeys, drawer, button, render, rows: rowsNow, get live() { return !!Q.rows; } };
}
window.ProjectsQueue = { mount };
})();
