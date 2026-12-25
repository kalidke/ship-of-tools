// The Queue on the projects page: the questions sessions wait on (queue-common.js, window.WaitingQueue), as a drawer on
// the left over the skin's screens, in its own look (base.css). The page owns it and the skin does not know
// it: the page gives the skin a button for the bar (the Queue and its count) and a key to say in its line of keys (Q), and
// tells the skin the room the drawer takes, so that the line of cards and a project use the room beside it.
// Q opens and closes it, and Escape closes it, unless the keys are in the skin while the skin has something of its own open
// (its task list, a form, its list of keys), which Escape closes first. The Queue's own keys act while the keys are in it:
// Tab among a card's controls, Ctrl+ArrowUp and Ctrl+ArrowDown between cards, Ctrl+ArrowRight to show the card's decision
// page as its button does and Ctrl+ArrowLeft to shut it, D to dismiss. The skin's letter keys
// pressed in the Queue (T, N, ?) are passed to the skin.
// Its rows are the answer of the page's own channel, asked every 3 s.
// A decision page is shown in a pane beside the drawer, over the rest of the window; where the window is too narrow for both,
// the drawer is above and the page below (queue.css). Ship of Tools gives its address (the verb open, with
// embed), one at a time, served in a sandbox: the framed page cannot read this page or answer for it. The keys stay in the
// Queue, and a click into the framed page, whose own document would have them, gives them back at once. The pane follows the
// current card, and shuts when that card goes or has no page, when the Queue shuts, and when the keys go to the skin.
// While it is shown, the keys that scroll a decision page (scrollKey in queue-common.js) scroll the framed page when pressed in the
// Queue, and do nothing else there: the frame is told, once a key event, with the message { type: 'sot-scroll', by: 'line' or 'page', dir: 1 or -1 }, and what Ship of Tools
// puts in a web page it serves for a frame does the scrolling. A picture or plain text has none of it, and is not scrolled.
// The page may ask for the Queue alone (alone), over the whole window with no bar: the same drawer, its cards at the same width,
// for one session or for every one, beside its page or beside a line that names Ctrl+ArrowRight. It is then the page's address that
// opens and closes it: Q and Escape do not, there is no close button, and Escape shuts the page shown. A card outside what is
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
  const WQ = window.WaitingQueue, { frame, root, skin, host } = o;
  // the drawer, with the ids its look is written for (base.css)
  const drawer = make('aside', { id: 'queue-drawer', 'aria-labelledby': 'queue-heading' });
  drawer.hidden = true;
  drawer.innerHTML = '<header><h2 id="queue-heading" tabindex="-1">Queue</h2><button type="button" id="queue-close" aria-label="Close the Queue" title="Close (Q or Esc)">&#215;</button></header>'
    + '<div id="queue-body"><p id="queue-source" role="status"></p><section id="queue-blocked" aria-label="Waiting on you"></section><p id="queue-empty" hidden>The Queue is empty.</p>'
    + '<section id="queue-prompts" hidden><h3 id="queue-prompt-heading">Stuck on a prompt</h3><div id="queue-prompt-cards"></div></section></div>';
  frame.classList.add('lq-frame');
  frame.appendChild(drawer);
  // the pane a card's decision page is shown in
  const pane = make('section', { id: 'queue-page', 'aria-labelledby': 'queue-page-name' });
  pane.hidden = true;
  pane.innerHTML = '<header><h2 id="queue-page-name"></h2><button type="button" id="queue-page-close" aria-label="Close the page" title="Close the page (Ctrl+\u2190)">&#215;</button></header><p role="status">Opening the page\u2026</p>';
  frame.appendChild(pane);
  // beside the Queue alone, while no page is shown: the key that shows the current card's page
  const room = make('p', { id: 'queue-room' });
  room.hidden = true;
  frame.appendChild(room);
  const $ = (id) => drawer.querySelector('#' + id);
  // its button, for the skin's bar: the Queue, how many wait, and its key
  const button = make('button', { type: 'button', class: 'lq-b', 'aria-controls': 'queue-drawer', 'aria-expanded': 'false', title: 'The Queue: what waits on you (Q)' });
  // inside a project the count is that project's, and the button says so beside it
  button.innerHTML = 'Queue<span class="lq-n">0</span><span class="lq-s" hidden>in this project</span><kbd>Q</kbd>';
  const count = button.querySelector('.lq-n');
  // the Queue's keys act while the keys are in it, its page's pane included (or nowhere); the skin's act while they are in the skin
  // (nowhere, for the Queue alone, only while the page has the keys)
  const active = () => !drawer.hidden && (drawer.contains(document.activeElement) || pane.contains(document.activeElement) || ((!document.activeElement || document.activeElement === document.body) && (!ALONE || !o.keys || o.keys())));
  // ALONE: the session the Queue is alone for ('' for every one), and the drawer as it was before, to bring it back: whether it was open
  // and had the keys, its current card (at), where the keys were last and how far from the top that card stood (y); to: a card the person
  // moved to since; or null
  // COUNT: how many wait of those shown, and in all;  now: the current card
  let ALONE = null, COUNT = { shown: 0, all: 0 }, now = null;
  // the keys of a page shown, before the Queue's own: those that scroll it are told to its frame, and with the Queue alone Escape shuts it
  window.addEventListener('keydown', (e) => {
    if (!PAGE.card || e.defaultPrevented || e.isComposing || !active()) return;
    const s = WQ.scrollKey(e), f = pane.querySelector('iframe');
    if (s) { e.preventDefault(); if (f) f.contentWindow.postMessage({ type: 'sot-scroll', by: s[0], dir: s[1] }, '*'); }
    else if (e.key === 'Escape' && ALONE && !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey) { e.preventDefault(); shutPage(true); }
  }, true);
  const list = WQ.createList({ blocked: $('queue-blocked'), prompts: $('queue-prompts'), promptCards: $('queue-prompt-cards'), empty: $('queue-empty'),
    scrollRoot: $('queue-body'), reply: true, isActive: active, snapshotTitle: o.title || '', person: o.person, openPage: showPage, onCurrent: followCard, onCount: (n, all) => { COUNT = { shown: n, all }; count.textContent = String(n); } });
  // card: the card whose page is shown or on its way, or null; key: which page; n: the last one asked for; turn: the asks, one
  // after another, since each answer ends the page of the one before; said: the card that was told why its page is not shown
  const PAGE = { card: null, key: '', n: 0, turn: Promise.resolve(), said: null };
  // the question is part of it, since a session may have written the page again for a new one
  const pageKey = (card) => JSON.stringify([card.handle, card.page, card.data.question || card.data.summary]);
  function showPage(card) {
    const key = pageKey(card), n = PAGE.n + 1;
    if (PAGE.card && PAGE.key === key) return;
    PAGE.n = n; PAGE.card = card; PAGE.key = key;
    if (PAGE.said) { list.say(PAGE.said, ''); PAGE.said = null; }
    const old = pane.querySelector('iframe'); if (old) old.remove();
    pane.querySelector('h2').textContent = card.handle; pane.querySelector('p').hidden = false;
    pane.hidden = false; frame.classList.add('lq-paged'); sayKeys();
    place(); card.node.scrollIntoView({ block: 'nearest' });
    PAGE.turn = PAGE.turn.then(async () => {
      if (n !== PAGE.n) return;
      try {
        const { url } = await WQ.channel('open', card.handle, undefined, undefined, true);
        if (n !== PAGE.n) return;
        if (!url) throw new Error('this Ship of Tools cannot show a page here, and opened it in the browser.');
        if (typeof url !== 'string' || !/^\/(?![/\\])/.test(url)) throw new Error('Ship of Tools gave an address outside this page\u2019s own.');
        // a frame does not say that its page is missing or is a file the browser would save, so the address is asked first
        const r = await fetch(url, { signal: AbortSignal.timeout(8000) }); if (r.body) r.body.cancel();
        if (n !== PAGE.n) return;
        if (!r.ok) throw new Error(`its file could not be read (${r.status}).`);
        if (!/^(text\/(html|plain)|application\/xhtml\+xml|image\/)/.test(r.headers.get('content-type') || '')) throw new Error('only a web page, a picture or plain text can be shown here. Go to the session to read it.');
        pane.querySelector('p').hidden = true;
        pane.appendChild(make('iframe', { title: 'The decision page of ' + card.handle, sandbox: 'allow-scripts allow-forms allow-popups', referrerpolicy: 'no-referrer', src: url }));
      } catch (err) {
        if (n !== PAGE.n) return;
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
    PAGE.card = null; PAGE.key = ''; PAGE.n++;
    if (keys && lost) list.focusCurrent();
    pane.hidden = true; frame.classList.remove('lq-paged');
    const f = pane.querySelector('iframe'); if (f) f.remove();
  }
  // told the Queue's current card each time it is set: the pane shows that card's page, or shuts
  function followCard(card, moved) {
    now = card; sayRoom(); if (ALONE && moved) ALONE.to = card;
    if (!PAGE.card) return;
    if (!card || !card.page || !PAGE.card.node.isConnected) shutPage(true); else showPage(card);
  }
  function sayRoom() {
    room.hidden = !ALONE || !now || !now.page;
    room.textContent = now && now.offered ? 'Ctrl+\u2192 shows the offered page here.' : 'Ctrl+\u2192 shows this question\u2019s decision page here.';
  }
  // the title, as the head of this file says it
  const TITLE = document.title;
  const holds = () => !drawer.hidden && (drawer.contains(document.activeElement) || pane.contains(document.activeElement));
  let held = false;
  function sayKeys() {
    // a control disabled as its answer is sent loses the focus to nothing, which is no leaving: the next card has it
    const was = held; held = holds(); if (was && !held && !active() && o.onLeft) o.onLeft();
    const t = TITLE + (!active() || (o.keys && !o.keys()) ? '' : PAGE.card ? ' (arrows: up down left right)' : ' (arrows: up down right)');
    if (document.title !== t) document.title = t;
  }
  let last = null;   // where the keys were last in the drawer
  document.addEventListener('focusin', (e) => {
    if (drawer.contains(e.target)) last = e.target; else if (!pane.contains(e.target)) shutPage();
    sayKeys();
  });
  document.addEventListener('focusout', () => setTimeout(sayKeys, 0));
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
    const body = $('queue-body'), anchor = body.querySelector('.q:not([hidden])'), top = anchor ? anchor.getBoundingClientRect().top : 0;
    const sc = scopeNow();
    scopeId = sc ? sc.id : '';
    button.querySelector('.lq-s').hidden = !sc;
    list.render(ALONE && !Q.rows ? [] : rowsNow(), !!Q.rows, Q.state, sc ? sc.has : null);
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
    const more = COUNT.all - COUNT.shown, others = !more ? '' : more === 1 ? ' 1 question waits in another session: Ctrl+q shows it.' : ` ${more} questions wait in other sessions: Ctrl+q shows them.`;
    $('queue-empty').textContent = Q.gone ? 'Ship of Tools does not answer at this address.' : !Q.rows ? 'Asking Ship of Tools what waits on you' + (Q.missed ? '; it has not answered yet.' : '.')
      : others ? 'Nothing waits on you in this session.' + others : 'Nothing waits on you.';
    if (!Q.rows || !COUNT.shown) return Q.rows ? base : '';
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
  window.addEventListener('resize', place);
  let before = null;   // where the keys were when the Queue opened, to give them back
  function open(on) {
    if (ALONE || on === !drawer.hidden) return;
    if (!on) shutPage(true);
    if (on) before = document.activeElement && document.activeElement !== document.body ? document.activeElement : null;
    drawer.hidden = !on;
    button.setAttribute('aria-expanded', String(on)); button.classList.toggle('on', on);
    place();
    skin.room({ left: on ? drawer.getBoundingClientRect().width : 0 });
    if (on) { render(); $('queue-heading').focus({ preventScroll: true }); list.activate(); sayKeys(); return; }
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
      ALONE = null; drawer.hidden = !was.open; $('queue-close').hidden = false; frame.classList.remove('lq-alone');
      render();
      if (was.open) bringBack(was);
      return;
    }
    const first = !ALONE, came = first || ALONE.session !== session;
    if (first) {
      shutPage(); ALONE = { session, open: !drawer.hidden, held: holds(), at: now, last, y: now ? below(now) : 0, to: null };
      if (!ALONE.held && document.activeElement && document.activeElement !== document.body) document.activeElement.blur();
      drawer.hidden = false; $('queue-close').hidden = true; frame.classList.add('lq-alone');
    }
    if (came || (keys && !holds())) list.shownAgain();
    if (came) {
      ALONE.session = session; render(); if (first && !ALONE.open) list.activate(false);
      if (now) now.node.scrollIntoView({ block: 'nearest' });
      ask();
    }
    if (!keys) letGo(); else if (came || !holds()) giveKeys();   // each opening gives them, so that a stray key after it answers nothing
    sayKeys();
  }
  button.addEventListener('click', () => open(drawer.hidden));
  $('queue-close').addEventListener('click', () => open(false));
  pane.querySelector('#queue-page-close').addEventListener('click', () => shutPage(true));
  // after the Queue's own keys (its listener came first), before the skin's
  window.addEventListener('keydown', (e) => {
    // Ctrl+ArrowRight, which the Queue has taken for itself (a card is current and no reply is typed): the button of the
    // current card that names the key, where the card has a page; Ctrl+ArrowLeft shuts the page
    if (e.defaultPrevented && e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey && !e.repeat && ['ArrowRight', 'ArrowLeft'].includes(e.key) && active()) {
      if (e.key === 'ArrowLeft') { shutPage(true); return; }
      const b = [...drawer.querySelectorAll('.q.current .acts button')].find((x) => x.title.endsWith('(Ctrl+\u2192)')); if (b) b.click(); return;
    }
    if (ALONE || e.defaultPrevented || e.isComposing || e.ctrlKey || e.altKey || e.metaKey) return;
    const t = e.target, typing = editable(t), inQueue = drawer.contains(t);
    if ((e.key === 'q' || e.key === 'Q') && !typing) { e.preventDefault(); if (!e.repeat) open(drawer.hidden); return; }
    if (e.key === 'Escape' && !drawer.hidden && (inQueue || (!typing && !skin.layered))) { e.preventDefault(); open(false); return; }
    if (inQueue && !typing && e.key.length === 1 && /[a-z?]/i.test(e.key) && e.key.toLowerCase() !== 'd') skin.key(e);
  }, true);
  host.bar = [button];
  host.keys = [['Q', 'Queue']];
  render();
  ask();
  o.redraw();
  place();
  return { open, alone, get isOpen() { return !drawer.hidden; }, get holds() { return holds(); }, letGo, shutPage, sayKeys, drawer, button, render, rows: rowsNow, get live() { return !!Q.rows; } };
}
window.ProjectsQueue = { mount };
})();
