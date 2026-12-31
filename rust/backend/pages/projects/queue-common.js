/* The Queue: how a session's question is read, the page channel, and the cards that show and answer it. */
(() => {
'use strict';
// The recommendation is a sentence that opens with the word: "Recommend (a)", "Recommended: b", with an "I" or a "We" before it. The same word among an option's own
// opens none. Before it stand the options, each at a mark (x) whose letter follows the one before. As Ship of Tools reads a line, by the same cases
// (tests/questions.json).
const RECOMMENDS = /recommend(?:ed)?\s*(?:\(([a-z])\)|([a-z])(?=$|[).,;])|:\s*(?:\(([a-z])\)|([a-z])(?!\w)))/gi;
const answersOf = (tail) => {
  let recommend = '';
  for (const m of tail.matchAll(RECOMMENDS)) {
    const before = tail.slice(0, m.index).trimEnd().replace(/(^|[\s.;])(?:I|i|We|we)$/, '$1').trimEnd();
    if (m[0][0] !== 'R' && before && !/[.;?!]$/.test(before)) continue;
    recommend = (m[1] || m[2] || m[3] || m[4]).toLowerCase(); tail = before; break;
  }
  const marks = [], place = (m) => m[1].toLowerCase().charCodeAt(0);
  for (const m of tail.matchAll(/\(([a-z])\)/gi)) if (!marks.length || place(m) === place(marks.at(-1)) + 1) marks.push(m);
  const options = marks.map((m, i) => ({ key: m[1], text: tail.slice(m.index + 3, marks[i + 1] ? marks[i + 1].index : tail.length).replace(/^[\s;.]+|[\s;.]+$/g, '') }));
  return { options: options.filter((o) => o.text), recommend };
};
// Optional Irreversible: and Pane only: clauses precede Options:. Page is removed first.
const parseQuestion = (value) => {
  let question = String(value || '');
  const page = question.match(/Page:\s+(\S+)/);
  if (page) question = question.slice(0, page.index) + question.slice(page.index + page[0].length);
  const split = question.indexOf('Options:'), { options, recommend } = answersOf(split < 0 ? '' : question.slice(split + 8));
  if (split >= 0) question = question.slice(0, split);
  const clauses = Array.from(question.matchAll(/\s*\b(Irreversible|Pane only):\s*/g));
  const detail = (name) => {
    const i = clauses.findIndex((clause) => clause[1] === name);
    return i < 0 ? '' : question.slice(clauses[i].index + clauses[i][0].length, i + 1 < clauses.length ? clauses[i + 1].index : question.length).trim();
  };
  const irreversible = detail('Irreversible'), paneOnly = detail('Pane only');
  return { question: (clauses.length ? question.slice(0, clauses[0].index) : question).trim(), irreversible, paneOnly,
    options, recommend, page: page ? page[1].replace(/\.$/, '') : '' };
};
const localTime = (value) => {
  const date = new Date(value);
  if (!Number.isFinite(date.getTime())) return 'unknown time';
  const day = date.toDateString() === new Date().toDateString() ? 'today' : date.toLocaleDateString([], { weekday: 'short', month: 'short', day: 'numeric' });
  return day + ', ' + date.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
};
const age = (value) => {
  const hours = Math.max(0, (Date.now() - Date.parse(value)) / 3600000);
  return !Number.isFinite(hours) ? 'age unknown' : hours < 1 ? Math.floor(hours * 60) + ' min' : hours < 48 ? Math.round(hours) + ' h' : Math.round(hours / 24) + ' days';
};
const requestId = () => 'q-' + Date.now().toString(36) + '-' + Math.random().toString(36).slice(2, 14);
const notTaken = 'Ship of Tools did not take the answer; reopen the page.';
const CHANGED = 'The question changed; read it again.';
// An answer that Ship of Tools refused since the question it names stands no more: said until the next look at the rows tells which, under the question the session
// asks now, where it asks the same again, and where it asks none
const STALE = 'the question on this card has changed or ended since.', AGAIN = 'the question had ended, and is asked again now: answer once more.', NEWER = 'Not sent: the question changed; this is the new one.', OVER = 'this question has ended.';
const stale = (detail) => /^question_changed\b/.test(String(detail || ''));
const refusal = (detail) => ({
  draft: "there is unsent text at this session's prompt. Go to the session, send or clear it, then press again.",
  dialog: 'the session has a dialog open. Go to it and answer the dialog, then press again.',
  superseded: 'A newer answer replaced this one.',
  question_changed: STALE,
  row_gone: 'The session is gone.',
  handle_changed: 'The session restarted; read it again.',
  not_typeable: 'Ship of Tools cannot type into this session. Go to it and answer there.',
  typed_not_sent: 'typed but not entered. Go to the session and press Enter there.'
}[String(detail || '').split(/[^a-z_]/)[0]] || String(detail || 'Ship of Tools refused this reply.'));
// The keys the cards are worked with, which the page tells it (use); cards.js says what they answer.
let KEYS = null;
const use = (keys) => { KEYS = keys; };
// What makes a question another one for the person, here and in Ship of Tools: its text and its options with their letters. The recommendation and the page
// do not. A reply names the question it is about by the first 300 characters of that; a row that asks without a question (a prompt, a dialog) has an empty name.
const asked = (row) => (row.question || '') + (row.options || []).map((o) => ` (${o.key}) ${o.text}`).join('');
const named = (row) => Array.from(asked(row)).slice(0, 300).join('');
const channel = async (verb, handle, text, id, embed = false, shown = '', question = '') => {
  const request = handle === undefined ? { verb } : { verb, handle };
  if (verb === 'open' && embed) request.embed = true;
  if (verb === 'open' && shown) request.shown = shown;
  if (text !== undefined) request.text = text;
  if (verb === 'reply') { request.request_id = id || requestId(); request.question = question; }
  const body = JSON.stringify(request);
  if (new TextEncoder().encode(body).length >= 4096) throw new Error('This page action is too large for Ship of Tools.');
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), verb === 'reply' ? 16000 : 8000);
  let received = false;
  try {
    const response = await fetch(KEYS.address(), {
      method: 'POST', headers: { 'Content-Type': 'application/json' }, body, signal: controller.signal
    });
    if (verb === 'reply' && response.status === 202) { received = true; throw new Error(notTaken); }
    // The address itself is gone or never had a page channel, unlike a slow or failed answer, which a page rides out.
    if (verb === 'states' && (response.status === 404 || response.status === 405)) {
      const error = new Error('This address has no page channel.'); error.gone = true; throw error;
    }
    const answer = await response.json();
    received = true;
    if (verb === 'reply' && response.ok && (!answer || answer.ok !== false) && !answer?.receipt) throw new Error(notTaken);
    if (verb === 'reply' && response.status === 400 && answer && answer.code === 'bad_request') throw new Error("This Ship of Tools has no reply yet; answer in the session's pane.");
    if (!response.ok || !answer || answer.ok !== true) {
      const error = new Error(answer && answer.error || (answer && answer.code === 'no_page' ? 'This session has no decision page.' :
        answer && answer.code === 'page_outside' ? "The decision page is outside this session's workspace." :
        answer && answer.code === 'not_a_row' ? 'The session is gone.' : 'Ship of Tools refused this page action.'));
      error.checkReply = response.status === 503 && answer && answer.code === 'handler_timeout';
      error.late = response.status === 503 && !!answer && answer.code === 'handler_timeout';
      error.noReplyScope = verb === 'reply' && response.status === 403 && answer && answer.code === 'no_reply_scope';
      error.embedUnsupported = verb === 'open' && embed && response.status === 409 && answer && answer.code === 'embed_unsupported';
      throw error;
    }
    if (verb === 'states' ? !Array.isArray(answer.rows) : verb === 'reply' ?
      !(response.status === 200 && answer.receipt) : verb === 'open' && embed ? ![200, 202].includes(response.status) : response.status !== 202) {
      const error = new Error('Ship of Tools returned an unexpected page response.');
      error.checkReply = verb === 'reply';
      throw error;
    }
    return answer;
  } catch (error) {
    if (verb === 'reply' && !received) error.checkReply = true;
    if (error.name === 'AbortError') {
      const timeout = new Error('Ship of Tools did not answer in time.');
      timeout.checkReply = error.checkReply; timeout.late = true;
      throw timeout;
    }
    throw error;
  } finally { clearTimeout(timer); }
};
const element = (tag, cls, text) => {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text !== undefined) node.textContent = text;
  return node;
};
const setText = (node, text) => { if (node.textContent !== text) node.textContent = text; };
const replyBytes = (text) => new TextEncoder().encode(text).length;
const optionReply = (option) => {
  const text = ('(' + option.key + ') ' + option.text).replace(/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/gu, ' ').replace(/ +/g, ' ').trim();
  if (replyBytes(text) <= 500) return text;
  let clipped = '', bytes = replyBytes('…');
  for (const char of text) {
    const size = replyBytes(char);
    if (bytes + size > 500) break;
    clipped += char; bytes += size;
  }
  return clipped + '…';
};
const DISMISS = 'Dismissed: drop this question, take no action on it, and stamp idle.';
const editable = (node) => !!node && (/^(INPUT|TEXTAREA|SELECT)$/.test(node.tagName) && node.type !== 'checkbox' || node.isContentEditable);
// Enter answers and sends, and Space presses the button and ticks the box it is on, only with nothing held; and Space presses no button of a card where it
// belongs to an action (given), one of the window's that it cannot take from the page included. ticks: a Space that ticks, whatever it belongs to.
const bare = (event) => !event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey;
const ticks = (event) => event.key === ' ' && bare(event) && event.target.type === 'checkbox';
const GIVEN = ['queue.next', 'queue.previous', 'queue.page.open', 'queue.page.close', 'queue.dismiss', 'queue.toggle', 'overview.queue', 'overview.tasks', 'overview.new_task', 'overview.keys', 'projects.chat'];
const given = (event) => GIVEN.some((action) => KEYS.is(action, event));
// What a key pressed in the Queue does to the decision page shown: [by, dir], by a line or a page, down (1) or up (-1); null, nothing.
// One that writes a character types in a field. Space scrolls as in any page, whatever button the keys are on, but where it ticks.
const SCROLLS = [['line_down', ['line', 1]], ['line_up', ['line', -1]], ['page_down', ['page', 1]], ['page_up', ['page', -1]]];
const scrollKey = (event) => {
  if (event.isComposing || ticks(event) || KEYS.writes(event) && editable(event.target)) return null;
  return (SCROLLS.find(([action]) => KEYS.is('queue.page.' + action, event)) || [])[1] || null;
};
// person: () => the name of the person the page belongs to, or ''. openPage(card): asked to show the page of a card that has
// one. onCurrent(card): told the current card (or null) each time it is set or drawn again. shownPage(): the card whose page is shown, or
// null; pageShut is called once it was shut. foot(card): the words under the page that is read. rereads(card, anew): it is asked whether that
// page changed (anew: the first time since the question was asked), and rereads(null) that it is known; noWord(late): that this failed (late: it ran
// out of time); due(card): whether to ask once more. activate: the person opened the list, which is then newest first; while it is shown its cards keep their
// places, and a new one comes last. anew(asks): the page is about to show other cards, or shows them anew, newest first (asks: it asks for the rows at once, and those
// count too). news: a button in the page's head, that says how many cards came at the end and were not in sight yet; a press goes to the first of them.
const createList = ({ around = [], openPage, shownPage = () => null, onCurrent = () => {}, blocked: blockedGroup, prompts, promptCards, empty, news = null, scrollRoot = null, reply = false, onCount = () => {}, isActive = () => true,
  person = () => '', snapshotTitle = 'Ship of Tools has not answered yet' }) => {
  const cards = new Map(), answered = new Map(), pendingCards = new Set();
  let live = false, latestRows = [], latestState = {}, direct = false, scopeRefused = false, freshStates = 0;
  let current = null, visible = [];
  let scope = null;   // which rows are shown (render's inScope), or null for all
  // order: the cards as they stand, by group and handle; loose: when they are put newest first once more, at the next draw ('draw') or until the next rows are
  // there ('rows'); fresh: the handles of those that came at the end and were not in sight yet; mine: the next draw is the person's own act; movedAt: when cards moved by themselves
  let order = [], loose = '', mine = false, movedAt = -Infinity;
  const fresh = new Set(), listShown = () => (scrollRoot || document.body).getClientRects().length > 0;
  const anew = (asks = false) => { loose = asks || loose === 'rows' ? 'rows' : 'draw'; mine = true; };
  // A press aimed at one card must not answer another. Where cards moved and the person did not move them (they answered, or opened or shut a page), a press or a
  // key that answers, sends or dismisses does nothing for SETTLE ms, and the card pressed says so in its last line, whose room is always there. watch() is called before what may move
  // them, and compares once the page has done all it does then: the draw, and what the page itself writes above the cards.
  const sight = () => scrollRoot ? scrollRoot.getBoundingClientRect() : { top: 0, bottom: window.innerHeight };   // where cards show
  const SETTLE = 700, MOVED = 'The cards just moved; press again.';
  const watch = () => {
    const it = { off: false };   // off: it was the person's own act after all
    const box = sight(), were = visible.map((card) => [card, card.node.getBoundingClientRect()]).filter(([, r]) => r.bottom > box.top && r.top < box.bottom);   // those in sight
    queueMicrotask(() => {
      const now = new Map(visible.map((card) => [card, card.node.getBoundingClientRect()])), far = (a, b) => Math.abs(a - b) > 2;
      const over = (r, x) => Math.min(r.right, x.right) - Math.max(r.left, x.left) > 2 && Math.min(r.bottom, x.bottom) - Math.max(r.top, x.top) > 2;
      if (!it.off && listShown() && were.some(([card, r]) => { const x = now.get(card); return x ? far(r.left, x.left) || far(r.top, x.top) || far(r.height, x.height) : [...now.values()].some((y) => over(r, y)); })) movedAt = performance.now();
    });
    return it;
  };
  const sayNew = () => {
    const box = sight();
    if (!listShown()) fresh.clear();
    for (const handle of fresh) {
      const card = cards.get(handle), r = card && visible.includes(card) && card.node.getBoundingClientRect();
      if (!card || r && !document.hidden && Math.min(r.bottom, box.bottom) - Math.max(r.top, box.top) >= Math.min(r.height, 120)) fresh.delete(handle);
    }
    const n = visible.filter((card) => fresh.has(card.handle)).length;
    if (news) { if (n) setText(news, `${n} new, at the end`); news.hidden = !n; }
  };
  for (const [on, name] of [[scrollRoot || window, 'scroll'], [window, 'resize'], [document, 'visibilitychange']]) on.addEventListener(name, sayNew, { passive: true });
  if (news) news.addEventListener('click', () => { const card = visible.find((item) => fresh.has(item.handle)); if (card) { move(visible.indexOf(card) - visible.indexOf(current)); sayNew(); } });
  const cardControls = (card) => Array.from(card.node.querySelectorAll('button, input, textarea, select, a[href], [tabindex]'))
    .filter((node) => node.tabIndex >= 0 && !node.matches(':disabled') && node.getClientRects().length &&
      getComputedStyle(node).visibility === 'visible');
  // Stray keys. A person may still be typing for somewhere else when the Queue itself puts the keys on a card: it opened, the page
  // loaded, the card that had them went, or it asks something else now. hold: null, or what the keys wait for before they can answer,
  // tick, send or dismiss:
  //   { at }           a second with no key pressed; at, when the last one was, or when the Queue put the keys there
  //   { typed: true }  the person's own word that they are done, since the caret was in the reply of the card that went: a key to the
  //                    next or the previous card that writes no character, or Escape. said: the card that says so
  //                    Where neither move has such a key, a second with no key pressed ends it too, since in Ship of Tools' window Escape is the window's
  // A press of the pointer, and a move along the cards by such a key, end either; opening the Queue again ends the second and starts the
  // first. The Queue gives the keys to the current card with focusCurrent, which holds them; focusCard, which does not, is for what the
  // person's own key does.
  let hold = null, said = null;
  const PAUSE = 1000, GOES = ['queue.previous', 'queue.next'].map((a) => KEYS.name(a, true)).filter(Boolean).join(' or '), GONE = 'The question you were answering is gone' + (GOES ? `: press ${GOES} to go on.` : '.');
  // what a card says to the person whose keys are on it, in the look of a notice ('' for nothing)
  const tell = (card, text) => { if (said === card) said = null; setText(card.told, text); card.told.hidden = !text; };
  const setHold = (next, over = true) => {
    if (said && over) tell(said, '');
    hold = next;
    if (hold && hold.typed && current) { tell(current, GONE); said = current; }
    if (hold && hold.typed && !GOES) { const mine = hold, ends = () => { const left = mine.at + PAUSE - performance.now(); if (hold === mine) { if (left > 0) setTimeout(ends, left); else { watch(); setHold(null); } } }; setTimeout(ends, PAUSE); }
  };
  const focusCurrent = (to = null, typed = false) => { focusCard(to); setHold({ at: performance.now(), typed: typed || !!hold && hold.typed }); };
  // the words go once the click is done: the buttons would move from under it
  // Between a press of the pointer and its release nothing goes from under it: what is shown beside the cards follows the card pressed, and a card
  // whose page is shut by that goes, once it is let go, or at the next key where that was not seen. pressed: null, or what waits for it
  let pressed = null;
  const beside = (moved) => onCurrent(current, moved);
  const release = () => { const p = pressed; pressed = null; if (p && p.due) beside(p.moved); };
  // only the first button is a press (with Ctrl it is the second one, on a Mac): the menu of the second takes the release, in WebKitGTK
  window.addEventListener('pointerdown', (event) => { if (event.button || event.ctrlKey) return; pressed = pressed || { due: false, moved: false }; setHold(null, false); }, true);
  for (const up of ['pointerup', 'pointercancel']) window.addEventListener(up, () => setTimeout(() => { release(); if (!hold) setHold(null); pageShut(); }, 0), true);
  window.addEventListener('keydown', (event) => {
    const key = event.key, writes = KEYS.writes(event), inField = editable(event.target), dismisses = KEYS.is('queue.dismiss', event); release();
    if (!isActive() || event.isComposing || ['Control', 'Shift', 'Alt', 'Meta'].includes(key)) return;
    const own = (...actions) => actions.some((a) => KEYS.is('queue.' + a, event)), moves = own('next', 'previous'), goes = moves && !writes, shows = own('page.open', 'page.close');
    const acts = !!current && !event.defaultPrevented && (!goes && !shows && (key === 'Enter' || !inField && key === ' ' && !moves) || !inField && dismisses);
    // a key held down never acts, whoever put the keys where they are
    let stop = event.repeat && acts && (dismisses || !!event.target.closest('.q'));
    if (hold && hold.typed && (GOES || performance.now() - hold.at < PAUSE)) {
      hold.at = performance.now();
      if (!goes) stop = stop || dismisses || writes || ['Enter', 'Tab', ' ', 'Backspace', 'Delete'].includes(key);
    } else if (hold && performance.now() - hold.at < PAUSE) { hold.at = performance.now(); stop = stop || acts || !!current && key === 'Tab' && !(event.ctrlKey || event.altKey || event.metaKey) || writes && !inField && (moves || shows); }
    else setHold(null);
    if (stop) { event.preventDefault(); event.stopImmediatePropagation(); }
  }, true);
  // where the keys start on a card: its "I understand" while that is not ticked, the answer it recommends, its first answer, its first control
  const startOf = (card) => {
    const items = cardControls(card);
    return items.includes(card.check) && !card.check.checked ? card.check : items.find((x) => x.matches('.opt.rec')) || items.find((x) => x.matches('.opt')) || items[0] || card.node;
  };
  // to: the control of the current card to put them on, where it can have them; else where they start
  const focusCard = (to = null) => {
    if (to && current && to !== current.node && current.node.contains(to) && !to.disabled && to.getClientRects().length) { to.focus({ preventScroll: true }); return; }
    const target = current ? startOf(current) : empty;
    target.focus({ preventScroll: true });
    (current ? current.node : empty).scrollIntoView({ block: 'nearest' });
  };
  let drawing = false;   // a draw sets the current card by itself; else the person moved to it
  const selectCurrent = (card, focus = true) => {
    const moved = !drawing && !!card && card !== current;
    current = card || null;
    for (const item of cards.values()) item.node.classList.toggle('current', item === current);
    if (pressed) pressed = { due: true, moved: moved || pressed.moved }; else beside(moved);
    if (focus && isActive()) focusCurrent();
  };
  // The Queue is shown again: words said in passing are over (an answer on its way, a refusal and a question that changed keep theirs)
  let shows = 0;
  const shownAgain = () => { shows++; for (const card of cards.values()) { if (card.passing) card.passing.textContent = ''; card.passing = null; } };
  document.addEventListener('visibilitychange', () => { if (!document.hidden) shownAgain(); });
  const activate = (focus = true) => { shownAgain(); setHold(null); selectCurrent(visible[0], focus); };
  // the person opened the list: newest first, with the keys on the first card (focus)
  const opened = (focus = true) => { anew(); render(latestRows, live); activate(focus); };
  const restoreCurrent = (handle, focus = true) => {
    const card = visible.find((item) => item.handle === handle);
    if (!card) return false;
    selectCurrent(card, focus); return true;
  };
  const move = (step) => {
    if (!current) return activate();
    selectCurrent(visible[Math.max(0, Math.min(visible.length - 1, visible.indexOf(current) + step))]);
    pageShut(); setHold(null);
  };
  const confineTab = (event) => {
    if (event.key !== 'Tab' || event.ctrlKey || event.altKey || event.metaKey || event.isComposing || !isActive()) return false;
    event.preventDefault(); event.stopPropagation();
    if (!current) { activate(); return true; }
    const items = cardControls(current), index = items.indexOf(event.target);
    if (items.length) items[index < 0 ? 0 : (index + (event.shiftKey ? items.length - 1 : 1)) % items.length].focus();
    else focusCard();
    return true;
  };
  empty.tabIndex = -1;
  window.addEventListener('keydown', (event) => {
    if (event.defaultPrevented || event.isComposing || !isActive()) return;
    if (confineTab(event)) return;
    const target = event.target, inReply = current && target === current.input;
    if (editable(target) && !inReply) return;
    if (event.key === 'Escape') setHold(null);   // one that shut a page ends no wait, and is not seen here
    if (ticks(event)) return;
    const next = KEYS.is('queue.next', event), typing = inReply && (!!target.value || KEYS.writes(event));   // over words Ctrl with an arrow moves the caret
    // the drawer (queue.js) shows a card's page, and has the key that shuts it
    if (current && !typing && KEYS.is('queue.page.open', event)) {
      event.preventDefault(); event.stopPropagation();
      if (!event.repeat && current.page) current.open.click();
      return;
    }
    if ((next || KEYS.is('queue.previous', event)) && !(inReply && KEYS.writes(event))) {
      event.preventDefault(); move(next ? 1 : -1); return;
    }
    if (current && KEYS.is('queue.dismiss', event) && !inReply) {
      if (!event.repeat) { event.preventDefault(); current.dismiss.click(); }
      return;
    }
    if (!current || event.ctrlKey || event.altKey || event.metaKey) return;
    if (event.key === 'Escape' && inReply && !given(event)) {
      event.preventDefault(); event.stopPropagation(); focusCard();
    } else if (event.key === 'Enter' && bare(event) && target === current.check && !current.check.disabled) {
      event.preventDefault(); current.check.click();
    }
  }, true);
  // what no action took: the browser would press or tick with it
  window.addEventListener('keydown', (event) => {
    const { target, key } = event, on = target.matches && target.matches('button, input[type=checkbox]') && (target.closest('.q') || around.some((e) => e.contains(target)));
    if (on && !event.defaultPrevented && isActive() && (key === 'Enter' || key === ' ') && (!bare(event) || key === ' ' && !ticks(event) && given(event))) event.preventDefault();
  });
  const noScopeNote = 'This page was opened with no right to answer: go to the session and answer there.';
  const snapshotNote = "Answer in the session's pane.";
  const decisionRequest = 'Make a decision page for your question with /decision-page, then stamp blocked again with the same question and Page: <its absolute path>.';
  // The words a yes or no question begins with, after the person's name where a session wrote it: the whole name of the
  // record, or its first word.
  const asksYes = (text) => {
    const whole = String(person() || '').trim(), names = [whole, whole.split(/\s+/)[0]].filter(Boolean).map((n) => n.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
    return new RegExp('^\\s*' + (names.length ? '(?:(?:' + names.join('|') + '),\\s*)?' : '') + '(?:May|Can|Could|Shall|Should|Do|Does|Did|Is|Are|Was|Will|Would|OK|Okay|Proceed|Ready)\\b', 'i').test(text) && !/ or /i.test(text);
  };
  const gateHint = 'Tick “I understand” first (Space).';
  // A card answers nothing while its question is away under the page that is read, nor while Ship of Tools is asked whether that page changed
  // since: when that was first asked; refused: whether it failed since; failed: how often, since the question was asked last; askAt: when to ask once more, or 0
  // while an ask is on its way. Each ask takes one of the few places Ship of Tools has for what pages ask, and where a folder does not answer it keeps that
  // place after it has said that the time ran out. So there is one at a time, 3, 6, 12 and then 30 s after the one before failed, and none after one that
  // ran out of time, until the question is asked anew
  let again = null, since = 0, refused = false, failed = 0, askAt = 0;
  const paused = (card) => !!card.left || again === card;
  const rereads = (card, anew = false) => {
    const was = again; again = card; askAt = 0;
    if (card !== was) since = 0; if (card !== was || anew) failed = 0;
    if (card && !since) { since = Date.now(); refused = false; }
    for (const c of [was, card]) if (c) controls(c);
  };
  const noWord = (late) => { refused = true; askAt = late ? Infinity : Date.now() + ([3, 6, 12][failed] || 30) * 1000 - 500; failed++; };   // half a second less, since a draw comes every 3 s
  const due = (card) => again === card && !!askAt && Date.now() >= askAt;
  // the line at the foot of the page that is read: what became of its question, or, once it has lasted, that nobody says whether the page changed
  const foot = (card) => !card ? '' : card.left || (again === card && refused && Date.now() - since > 8000 ? 'Ship of Tools does not say whether this page has changed, so its card does not answer. Close the page, and the card answers again.' : '');
  const answerReady = (card) => live && direct && !card.busy && !card.pending && !paused(card);
  const gated = (card) => answerReady(card) && !!card.caution && !card.check.checked;
  const canAnswer = (card) => answerReady(card) && !gated(card);
  const controls = (card) => {
    card.dismiss.disabled = !live || !direct || card.busy || !!card.pending;
    card.dismiss.setAttribute('aria-disabled', String(paused(card))); card.node.classList.toggle('paused', paused(card));
    card.goto.disabled = !live || card.busy;
    card.open.disabled = !live || card.busy || (!card.page && (!direct || card.making || !!card.pending));
    // The "I understand" tick guards the answer buttons, where one stray click would count. A typed reply takes no tick:
    // writing and sending it is deliberate already.
    // Where the card is paused they look off and do nothing, and are not disabled, since a control that is loses the keys. The
    // reply takes words all the while, and looks it; only Send is off.
    for (const control of [card.input, card.send]) {
      control.disabled = !answerReady(card) && !paused(card);
      control.setAttribute('aria-disabled', String(!answerReady(card) && !(paused(card) && control === card.input)));
    }
    for (const control of card.options.querySelectorAll('button')) {
      control.disabled = !answerReady(card) && !paused(card);
      control.setAttribute('aria-disabled', String(!canAnswer(card)));
    }
    if (!gated(card) && card.feedback.textContent === gateHint) card.feedback.textContent = '';
    card.check.disabled = !live || !direct || card.busy || !!card.pending;
  };
  // own: by an act of the person's on the card, which also ends what it told them (but not what the keys still wait for)
  const clearNotice = (card, own = true) => { card.unsure = null; card.notice.hidden = true; card.notice.textContent = ''; if (own && !(hold && said === card)) tell(card, ''); };
  const showNotice = (card, text, unknown = false) => {
    clearTimeout(card.resultTimer);
    card.result.textContent = card.feedback.textContent = '';
    card.notice.replaceChildren(element('strong', '', unknown ? 'Not sure it arrived:' : 'Not sent:'),
      document.createTextNode(' ' + text));
    card.notice.hidden = false;
  };
  const showResult = (card, text, error = false, persist = false) => {
    if (error) { showNotice(card, text); return; }
    clearTimeout(card.resultTimer);
    card.result.textContent = card.feedback.textContent = '';
    const target = text === MOVED || /^(Sent to |Held:)/.test(text) ? card.result : card.feedback;
    target.textContent = text;
    card.passing = persist ? null : target;
    if (!persist) card.resultTimer = setTimeout(() => { watch(); target.textContent = ''; }, 6000);
  };
  const blockGate = (card) => {
    if (!gated(card)) return false;
    clearNotice(card);
    showResult(card, gateHint, false, true);
    card.check.focus();
    return true;
  };
  const act = async (card, verb, text) => {
    if (!live || card.busy) return;
    clearNotice(card);
    card.busy = true;
    controls(card);
    showResult(card, 'Opening…');
    const at = shows;
    try {
      await channel(verb, card.handle, text);
      if (at === shows) showResult(card, verb === 'goto' ? 'Opening ' + card.handle + ' in Ship of Tools' : 'Opening full context in Ship of Tools');
    } catch (error) { showResult(card, error.message, true); }
    finally { card.busy = false; controls(card); }
  };
  // Where a card stays after its answer, the control the answer was sent from had to be disabled meanwhile, which takes the keys from it:
  // they go back to it, by the person's own key, unless they are elsewhere by now. Where it cannot have them, or the card asks something
  // else by now, the Queue gives them to the card.
  const keepKeys = (card) => {
    if (card.busy || card.pending) return;
    const { from, sentFor } = card, at = document.activeElement, other = sentFor !== card.asks;
    card.from = null;
    if (!from || current !== card || !isActive() || at && at !== document.body && at !== from) return;
    if (!other && from.isConnected && !from.disabled) { focusCard(from); return; }
    focusCurrent(from); if (other && card.notice.hidden && !hold.typed) tell(card, card.news || CHANGED);
  };
  // An answer waits for its outcome: held for the session, or being checked where Ship of Tools gave no word; none by 30 s after the
  // press is a doubt, which the card says.
  const awaitOutcome = (card, pending, outcome) => {
    pending.outcome = outcome; pending.heldAtState = freshStates; card.pending = pending; pendingCards.add(card);
    showResult(card, outcome === 'held' ? 'Held: it goes in when the session is free' : 'Checking…', false, true);
    if (outcome === 'checking') pending.timer = setTimeout(() => {
      if (card.pending === pending) accept(card, pending, null);
    }, Math.max(0, 30000 - (Date.now() - pending.started)));
  };
  // An answer that was sent takes its card away until then, by the clock; a card back after that says that the session did not pick the answer up
  const hideSent = (handle, statusAt, until) => {
    const previous = answered.get(handle), left = until - Date.now();
    if (previous) clearTimeout(previous.timer);
    answered.set(handle, { statusAt, until, timer: left > 0 ? setTimeout(() => render(latestRows, live), left) : 0 });
  };
  const sentFor = (row) => { const sent = answered.get(row.handle); return sent && sent.statusAt === row.status_at ? sent : null; };   // none for a question asked since
  // What was answered and what was typed outlive the page being loaded again, as a window that finds its hub again loads it at a new address: an
  // answer with no outcome (on its way, held, being checked, or in doubt), one that was sent, a decision page asked for, and words typed and not
  // sent. They are kept with their question in this tab's session storage, before an answer is sent and as the page goes. What was sent holds
  // from the start; the rest the first live rows take up where the card still asks the same. Until then what is kept stays as it is.
  // They are kept too as the rows stop being live: a hub started again says that the old address is ended before the window loads the
  // new one, and no card is there by then. A card that stands until the rows are live again, with the same question all along, has them itself (stood).
  const keptStore = 'waiting-queue-kept';
  const readKept = () => { try { const items = JSON.parse(sessionStorage.getItem(keptStore)); return Array.isArray(items) ? items : []; } catch (_) { return []; } };
  let tookUp = false;
  const keep = () => {
    if (!tookUp) return;
    const items = [];
    for (const card of cards.values()) {
      const p = card.sentFor === card.asks && (card.pending || card.sending || card.unsure), words = card.input.value, sent = answered.get(card.handle);
      if (p || words || sent || card.making) items.push({ handle: card.handle, asks: card.asks, statusAt: card.statusAt, words, making: card.making, said: card.result.textContent, until: sent ? sent.until : 0,
        answer: p ? { id: p.id, statusAt: p.statusAt, hide: p.hide, started: p.started, outcome: p.outcome } : null });
    }
    for (const [handle, kept] of unsent) items.push({ handle, ...kept });
    try { if (items.length) sessionStorage.setItem(keptStore, JSON.stringify(items)); else sessionStorage.removeItem(keptStore); } catch (_) {}
  };
  window.addEventListener('pagehide', keep);
  // An answer taken up under another question than its own is not the card's any more: only where Ship of Tools refused it for that is it told (card.late, its id).
  const takeUp = (rows) => {
    tookUp = true;
    for (const { handle, asks, statusAt, words, making, said, until, answer: sent } of readKept().filter((item) => item.asks)) {
      const row = rows.find((item) => item.handle === handle && waits(item));
      if (!row) { if (words && !sent && !until) unsent.set(handle, { asks, words }); continue; }
      if (!cards.has(handle)) cards.set(handle, makeCard(handle));
      const card = cards.get(handle); updateCard(card, row);
      if (sent && card.asks !== asks) card.late = sent.id;
      if (card.asks !== asks || card.stood) continue;
      card.input.value = words; unsent.delete(handle);
      if (row.status_at === statusAt) { card.making = making && !card.page; card.result.textContent = said; }   // not under a question asked since
      if (sent) { card.sentFor = asks; awaitOutcome(card, { ...sent, row: { ...row } }, sent.outcome === 'held' ? 'held' : 'checking'); }
    }
  };
  // Only a correlated receipt can accept an answer.
  const accept = (card, pending, receipt) => {
    clearTimeout(pending.timer);
    const outcome = receipt && receipt.request_id === pending.id && receipt.handle === card.handle ? receipt.outcome : 'unknown';
    card.pending = null;
    pendingCards.delete(card);
    clearNotice(card);
    if (outcome === 'held') {
      awaitOutcome(card, pending, 'held');
    } else if (outcome === 'refused') {
      if (!pending.hide) card.making = false;
      // the card may have gone while the answer was on its way, since its session went to work, or show another question by now
      const now = cards.get(card.handle), gone = stale(receipt.detail);
      if (gone && now && (now !== card || card.asks !== card.sentFor)) { now.news = NEWER; tell(now, NEWER); }
      else {
        showNotice(card, refusal(receipt.detail));
        if (gone) { cards.set(card.handle, card); card.missed = Date.now() + 6000; setTimeout(() => render(latestRows, live), 6000); }
      }
    } else if (outcome === 'error') {
      if (!pending.hide) card.making = false;
      showNotice(card, String(receipt.error || receipt.detail || 'Ship of Tools could not send this reply.'));
    } else if (outcome !== 'sent') {
      if (!pending.hide) card.making = false;
      showNotice(card, "look at the session's pane.", true);
      card.unsure = pending;
    } else {
      // not under a question asked since; the same one asked again while its answer was typed was ended by that
      const its = card.statusAt === pending.statusAt || !pending.outcome && card.asks === card.sentFor;
      showResult(card, its ? 'Sent to ' + card.handle + '.' : '', false, true);
      if (pending.hide && cards.get(card.handle) === card && its) hideSent(card.handle, card.statusAt, Date.now() + 30000);
    }
    const accepted = outcome === 'sent' || outcome === 'held';
    if (!pending.hide && accepted) card.making = !card.page;
    controls(card); if (!accepted) keepKeys(card);
    return accepted;
  };
  const answer = async (card, text, hide = true, ungated = false) => {
    if (!answerReady(card)) return;
    const lately = (at) => performance.now() - at < SETTLE;
    if (lately(card.changedAt)) { tell(card, card.news); return; }   // aimed at the question before
    if (lately(movedAt)) { showResult(card, MOVED); return; }
    if (hide && !ungated && blockGate(card)) return;
    clearNotice(card); card.missed = 0; card.late = '';
    const pending = { id: requestId(), statusAt: card.statusAt, row: { ...card.data }, hide, started: Date.now() };
    const wasDirect = direct;
    pendingCards.add(card);
    card.from = card.node.contains(document.activeElement) ? document.activeElement : null; card.sentFor = card.asks;
    card.busy = true; card.sending = pending; controls(card);
    showResult(card, 'Sending…', false, true);
    keep();
    try {
      const response = await channel('reply', card.handle, text, pending.id, false, '', named(pending.row));
      return accept(card, pending, response.receipt);
    } catch (error) {
      if (error.noReplyScope) {
        scopeRefused = true; direct = false;
        showNotice(card, error.message);
      } else if (wasDirect && error.checkReply) awaitOutcome(card, pending, 'checking');
      else showResult(card, error.message, true);
    } finally {
      card.busy = false; card.sending = null;
      if (!card.pending) pendingCards.delete(card);
      mine = true; render(latestRows, live);
      controls(card); keepKeys(card);
    }
  };
  const sendReply = async (card) => {
    if (!answerReady(card)) return;
    clearNotice(card);
    const draft = card.input.value, text = draft.replace(/^ +| +$/g, '');
    const error = !text ? 'Reply must not be empty.' : replyBytes(text) > 512 ? 'Reply must fit in 512 UTF-8 bytes.' :
      /[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/u.test(text) ? 'Reply must not contain controls, line separators or invisible formatting characters.' : '';
    if (error) { showResult(card, error, true); return; }
    if (!await answer(card, text, true, true)) return;
    if (card.input.value === draft) card.input.value = '';
    unsent.delete(card.handle);   // the card may have gone while its answer was on its way
  };
  for (const { handle, statusAt, until } of readKept()) if (until) hideSent(handle, statusAt, until);
  const waits = (row) => ['blocked', 'prompt', 'dialog'].includes(row.state);
  const asksOf = (row) => JSON.stringify(row.question ? asked(row) : row.summary || '');   // the question itself
  // A page that is read stays until the person shuts it. Where its question does not wait any more (its session works, asks something else
  // or is gone), the card stays beside it as it was, with the row it had, and card.left says what became of the question; it answers
  // nothing and is not counted. Asked again, it is an ordinary card again. One the person answered or dismissed goes as ever.
  let reading = null;   // { card, asks: whether its session asks something else }
  const gave = (card) => card.sending || card.pending || card.unsure || sentFor(card.data);   // the person answered or dismissed it
  const pageOf = shownPage;
  const readOn = (rows) => {
    const card = !live ? null : pressed && reading ? reading.card : pageOf(), row = card && rows.find((item) => item.handle === card.handle), asks = !!row && waits(row);
    if (reading) { reading.card.left = ''; reading.card.shut = true; } reading = null;
    if (!card || !cards.has(card.handle) || gave(card) || asks && asksOf(row) === card.asks) return rows;
    card.left = !row ? 'This question has ended: its session is gone.' :
      asks ? 'This question has ended: its session asks something else now. Close this page to see it.' :
      ['idle', 'done'].includes(row.state) ? 'This question has ended: its session does not ask it any more.' : 'The session is working now. Its question may come back.';
    reading = { card, asks }; since = failed = 0; if (askAt) askAt = 1;   // back, it is asked about at once
    return [...rows.filter((item) => item !== row), card.data];
  };
  // An answer refused since its question stands no more was not given, and its card does not go as an answered one does: it says so under the question its session
  // asks now (updateCard), or, where that asks none, that the question has ended, and stays as it was for 6 s to be read, answering nothing (card.over).
  const linger = (rows) => {
    for (const card of cards.values()) {
      const row = rows.find((item) => item.handle === card.handle);
      if (!live || !(card.missed > Date.now()) || reading && reading.card === card || row && waits(row)) continue;
      card.over = true; card.left = 'This question has ended.'; showNotice(card, OVER);
      rows = [...rows.filter((item) => item !== row), card.data];
    }
    return rows;
  };
  // its page is shut, or another is shown in its place: the card goes, or shows what its session asks now
  const pageShut = () => { if (!reading || drawing || pageOf() === reading.card) return false; mine = true; render(latestRows, live); return true; };
  // Words typed and not sent belong to their question: a card that goes leaves them here (its handle -> { asks, words }), and they are in its box
  // again when the same question is. Another one asked by that session has an empty box, and ends them.
  const unsent = new Map();
  const makeCard = (handle) => {
    const card = { handle, signature: '', busy: false, making: false };
    card.node = element('article', 'q');
    card.node.dataset.handle = handle;
    card.node.tabIndex = -1;
    card.node.addEventListener('focusin', () => selectCurrent(card, false));
    const who = element('div', 'who');
    who.append(element('span', 'h', handle));
    card.since = element('span', 's');
    card.place = element('span'); card.when = element('span', 'when'); card.since.append(card.place, card.when);
    who.append(card.since);
    card.question = element('p');
    card.notice = element('div', 'notice'); card.notice.hidden = true;
    card.notice.setAttribute('role', 'status');
    card.told = element('div', 'notice told'); card.told.hidden = true;
    card.told.setAttribute('role', 'status');
    card.feedback = element('div', 'feedback'); card.feedback.setAttribute('role', 'status');
    card.ack = element('label', 'ack');
    card.check = element('input'); card.check.type = 'checkbox';
    card.ackText = element('span');
    card.ack.append(card.check, card.ackText);
    card.check.addEventListener('click', (event) => { if (paused(card)) event.preventDefault(); });
    card.check.addEventListener('change', () => { clearNotice(card); controls(card); });
    card.retry = element('div', 'retry');
    card.options = element('div', 'opts');
    card.goto = element('button', 'ctx', 'Go to');
    card.open = element('button', 'ctx', 'Make decision page');
    card.goto.type = card.open.type = 'button';
    card.goto.addEventListener('click', () => act(card, 'goto'));
    card.open.addEventListener('click', () => card.page ? openPage(card) : !card.making && answer(card, decisionRequest, false));
    const actions = element('div', 'acts');
    card.dismiss = element('button', 'ctx dismiss', 'Dismiss'); card.dismiss.type = 'button';
    card.dismiss.addEventListener('click', () => answer(card, DISMISS, true, true));
    actions.append(card.goto, card.open, card.dismiss);
    const field = card.field = element('div', 'reply');
    card.input = element('input');
    card.input.type = 'text';
    card.input.placeholder = 'Your reply';
    card.input.setAttribute('aria-label', 'Reply to ' + handle);
    card.input.disabled = true;
    card.send = element('button', 'ctx', 'Send');
    card.send.type = 'button';
    card.send.addEventListener('click', () => sendReply(card));
    card.input.addEventListener('keydown', (event) => {
      if (event.key === 'Enter' && bare(event) && !event.isComposing && !event.defaultPrevented) { event.preventDefault(); sendReply(card); }
    });
    field.append(card.input, card.send);
    card.note = element('div', 'reply-note');
    card.waiting = element('div', 'bg');
    card.result = element('div', 'result');
    card.result.setAttribute('role', 'status');
    card.node.append(who, card.question, card.told, card.notice, card.feedback, card.ack, card.retry, card.options, actions);
    if (reply) card.node.append(field);
    card.node.append(card.note, card.waiting, card.result);
    return card;
  };
  const updateCard = (card, row) => {
    card.data = row;
    card.statusAt = row.status_at;
    const parsed = parseQuestion(row.question || row.summary);
    card.irreversible = row.irreversible || parsed.irreversible;
    card.paneOnly = row.paneOnly || parsed.paneOnly;
    card.caution = [card.irreversible, card.paneOnly].filter(Boolean).join(' ');
    card.page = row.page || parsed.page;
    if (card.page) card.making = false;
    const acknowledgement = JSON.stringify([card.statusAt, parsed.question, card.irreversible, card.paneOnly]);
    const asks = asksOf(row), questionKey = row.status_at + asks;
    const other = card.asks !== undefined && card.asks !== asks;   // another question, and not the same one asked again
    const kept = card.asks === undefined && unsent.get(row.handle); if (kept && kept.asks === asks) card.input.value = kept.words;
    if (kept && (live || kept.asks === asks)) unsent.delete(row.handle);
    card.changed = row.state === 'blocked' && other; card.asks = asks;
    // "Not sent" stays until the person does something on the card: under the same question asked again as it was, or as that the question is asked again
    // where it had ended; under another one as that this is the new one
    const lost = !card.notice.hidden && !card.unsure, before = card.told.textContent === NEWER;
    if (card.questionKey !== questionKey) { if (other || !lost) clearNotice(card, false); else if (card.missed) showNotice(card, AGAIN); card.feedback.textContent = card.result.textContent = ''; card.questionKey = questionKey; card.stood = false; if (!other) card.missed = 0; }
    if (other) { card.news = lost || before ? NEWER : CHANGED; if (lost) tell(card, NEWER); card.missed = 0; card.changedAt = performance.now(); }
    // The tick clears each time the question is asked, since its page may say something else now. Under another question words typed go where the page
    // of the one before was read on without it, and where the new one cannot be undone, since a reply is sent without the tick.
    if (card.acknowledgement !== acknowledgement) { card.check.checked = false; card.acknowledgement = acknowledgement; }
    if (other && (card.shut || card.caution)) card.input.value = '';
    card.shut = false;
    card.ack.hidden = !card.caution;
    setText(card.ackText, 'I understand: ' + card.caution);
    const sent = sentFor(row);
    card.retry.hidden = !sent || Date.now() < sent.until;
    setText(card.retry, 'Not picked up yet: answer again or use Go to.');
    card.node.classList.toggle('prompt', row.state !== 'blocked');
    card.node.classList.toggle('left', !!card.left);
    const stamp = row.status_at || row.last_seen;
    setText(card.place, row.host || 'unknown host');
    setText(card.when, ' · waiting since ' + localTime(stamp) + ' (' + age(stamp) + ')');   // not seen while the question is away (.q.left), which the line at the foot of the page says; its room stays, so that nothing moves
    setText(card.question, parsed.question || 'Waiting for your attention.');
    const options = (Array.isArray(row.options) ? row.options : parsed.options).slice().sort((a, b) => String(a.key).localeCompare(String(b.key)));
    const approve = asksYes(card.question.textContent);
    const answers = options.length ? options : approve ? [null] : [];
    const signature = JSON.stringify(answers);
    if (card.signature !== signature) {
      card.signature = signature;
      card.options.replaceChildren(...answers.map((option) => {
        const chip = element('button'); chip.type = 'button';
        chip.addEventListener('click', () => answer(card, option ? optionReply(option) : 'approve'));
        return chip;
      }));
    }
    // another recommendation is no other question: the keys stay on their answer
    for (const [i, option] of answers.entries()) {
      const chip = card.options.children[i], recommended = !!option && option.key === row.recommend;
      chip.className = 'opt' + (recommended ? ' rec' : ''); setText(chip, option ? option.key + ' ' + option.text + (recommended ? ' · recommended' : '') : 'Approve');
    }
    card.options.hidden = !answers.length;
    setText(card.open, card.page ? 'Open decision page' : card.making ? 'Making the page…' : 'Make decision page');
    controls(card);
    card.goto.title = card.dismiss.title = live ? '' : snapshotTitle;
    card.open.title = live ? card.open.textContent + (card.page ? KEYS.hint('queue.page.open') : '') : snapshotTitle;
    card.input.title = card.send.title = live ? '' : snapshotNote;
    card.check.title = live ? '' : snapshotNote;
    for (const chip of card.options.querySelectorAll('button')) chip.title = live ? '' : snapshotNote;
    setText(card.note, live ? direct ? 'Your click is the answer; it goes straight to the session.' : noScopeNote : snapshotNote);   // not seen while the card is paused (.q.paused)
    setText(card.waiting, row.waiting ? 'Meanwhile: ' + row.waiting : '');
    card.waiting.hidden = !row.waiting;
  };
  // inScope: optional, (row) => whether its card is shown, for a page that shows a part of the Queue; null for all, and the
  // one given last holds until another is given. A card out of scope is hidden and kept whole: the words typed in its reply,
  // its tick and an answer on its way are there when it is shown again.
  const render = (rows, isLive, state, inScope = scope) => {
    scope = inScope;
    const previous = current, was = reading, previousIndex = visible.indexOf(current), previousOrder = visible;
    const freshState = state && state !== latestState;
    const steady = listShown() && live === isLive && !loose;   // else newest first
    const own = mine, went = []; mine = false;
    if (loose === 'draw' || isLive && freshState) loose = '';
    const moves = own ? null : watch();
    if (live && !isLive) { keep(); tookUp = false; for (const card of cards.values()) card.stood = true; }
    live = isLive; latestRows = rows;
    if (state) latestState = state;
    direct = live && !scopeRefused && latestState.reply_scope && latestState.reply_scope.scope === 'all';
    if (live && freshState) freshStates++;
    if (live && freshState && !tookUp) takeUp(rows);
    if (live && freshState) for (const card of Array.from(pendingCards)) {
      const pending = card.pending;
      if (!pending) continue;
      const receipt = (state.replies || []).find((item) => item.request_id === pending.id && item.handle === card.handle);
      if (receipt) accept(card, pending, receipt);
      // Allow one in-flight poll before a missing receipt can prove a held answer vanished.
      else if ((pending.outcome === 'held' && freshStates - pending.heldAtState >= 2) ||
        (pending.outcome === 'checking' && Date.now() - pending.started >= 30000)) accept(card, pending, null);
    }
    if (live && freshState) for (const card of cards.values()) {
      const receipt = card.late && (state.replies || []).find((item) => item.request_id === card.late && item.handle === card.handle);
      if (receipt && receipt.outcome !== 'held') { card.late = ''; if (receipt.outcome === 'refused' && stale(receipt.detail)) tell(card, NEWER); }
    }
    // Keep each card and reply input alive. Restore the offset of the first card in sight that stays, if rows above it changed.
    const scroll = { x: window.scrollX, y: scrollRoot ? scrollRoot.scrollTop : window.scrollY };
    const edge = scrollRoot ? scrollRoot.getBoundingClientRect().top : 0;
    const tops = Array.from((scrollRoot || document).querySelectorAll('.q')).filter((node) => !node.hidden).map((node) => [node, node.getBoundingClientRect()]).filter(([, r]) => r.bottom > edge);
    const focused = document.activeElement, had = !!previous && previous.node.contains(focused);
    const selection = focused instanceof HTMLInputElement && focused.type === 'text' ? [focused.selectionStart, focused.selectionEnd, focused.selectionDirection] : null;
    const stamp = (row) => Date.parse(row.status_at || row.last_seen) || 0;
    for (const card of cards.values()) if (card.over) { card.over = false; card.left = ''; }
    const asking = linger(readOn(rows)), allWaiting = asking.filter((row) => waits(row) || cards.get(row.handle)?.pending)
      .map((row) => cards.get(row.handle)?.pending ? cards.get(row.handle).pending.row : row)
      .sort((a, b) => stamp(b) - stamp(a) || String(a.handle).localeCompare(String(b.handle)));   // newest first
    const present = new Set(allWaiting.map((row) => row.handle));
    for (const [handle, card] of cards) {
      if (present.has(handle)) continue;
      if (live && card.input.value && !sentFor(card.data)) unsent.set(handle, { asks: card.asks, words: card.input.value });
      clearTimeout(card.resultTimer); card.node.remove(); cards.delete(handle); went.push(card);
    }
    const left = went.filter((card) => previousOrder.includes(card)); if (moves && left.length && left.every((card) => card.sending)) moves.off = true;   // answered, and its session went to work before the answer's own word came
    for (const [handle, sent] of answered) {
      if (live && !allWaiting.some((row) => row.handle === handle && row.status_at === sent.statusAt)) {
        clearTimeout(sent.timer); answered.delete(handle);
      }
    }
    const waiting = allWaiting.filter((row) => !sentFor(row) || Date.now() >= sentFor(row).until);
    const spot = (row) => (row.state === 'blocked' ? 'a ' : 'b ') + row.handle, stood = new Map(steady ? order.map((name, i) => [name, i]) : []);   // one that goes from the one group to the other is new there
    if (stood.size) {
      waiting.reverse().sort((a, b) => (stood.get(spot(a)) ?? Infinity) - (stood.get(spot(b)) ?? Infinity) || 0);   // of several that come at once the newest is the last
      for (const row of waiting) if (!stood.has(spot(row)) && !cards.get(row.handle)?.over) fresh.add(row.handle);
    } else fresh.clear();
    waiting.sort((a, b) => (a.state !== 'blocked') - (b.state !== 'blocked')); order = waiting.map(spot);
    const shown = scope ? waiting.filter((row) => scope(row)) : waiting;
    for (const row of allWaiting) {
      if (!waiting.includes(row) && cards.has(row.handle)) cards.get(row.handle).node.remove();
    }
    for (const group of [blockedGroup, promptCards]) {
      let cursor = group.firstChild;
      for (const row of waiting.filter((row) => (row.state === 'blocked') === (group === blockedGroup))) {
        if (!cards.has(row.handle)) cards.set(row.handle, makeCard(row.handle));
        const card = cards.get(row.handle);
        updateCard(card, row);
        card.node.hidden = !shown.includes(row);
        if (card.node !== cursor) group.insertBefore(card.node, cursor);
        cursor = card.node.nextSibling;
      }
    }
    const blocked = shown.filter((row) => row.state === 'blocked').length;
    prompts.hidden = shown.length === blocked;
    empty.hidden = shown.length !== 0;
    const away = waiting.filter((row) => { const card = cards.get(row.handle); return card.over || !!reading && !reading.asks && reading.card === card; });   // the cards whose question does not wait
    onCount(shown.filter((row) => !away.includes(row)).length, waiting.length - away.length);
    if (focused && focused.isConnected && document.activeElement !== focused) {
      focused.focus({ preventScroll: true });
      if (selection) focused.setSelectionRange(...selection);
    }
    if (scroll.y) {
      const kept = tops.find(([node]) => node.isConnected && !node.hidden), shift = kept ? kept[0].getBoundingClientRect().top - kept[1].top : 0;
      if (scrollRoot) scrollRoot.scrollTop = kept ? scrollRoot.scrollTop + shift : scroll.y;
      else window.scrollTo(scroll.x, kept ? window.scrollY + shift : scroll.y);
    }
    visible = shown.map((row) => cards.get(row.handle));
    const lostCurrent = !visible.includes(previous);
    // the caret was in the reply of a card that is gone (not one hidden, nor one just answered): what is typed on was meant for it
    const typed = !!previous && !cards.has(previous.handle) && focused === previous.input && !focused.disabled;
    const successor = previousOrder.slice(previousIndex + 1).find((card) => visible.includes(card)) ||
      previousOrder.slice(0, previousIndex).reverse().find((card) => visible.includes(card)) || visible[0];
    drawing = true; selectCurrent(lostCurrent ? successor : previous, false); drawing = false;
    const asked = had && current === previous && current.changed, back = had && !!was && !reading && was.card === current;   // the person may be answering the question that was there
    if (isActive() && (lostCurrent || asked || back || (current && focused === current.node))) {
      focusCurrent(asked || back ? focused : null, typed);
      if (asked && !hold.typed) tell(current, current.news);
    }
    queueMicrotask(sayNew);
    return shown.length;
  };
  return { render, activate: opened, anew, pageShut, rereads, noWord, due, foot, shownAgain, say: showResult, focusCurrent, restoreCurrent };
};
window.WaitingQueue = { parseQuestion, localTime, age, channel, use, ticks, given, scrollKey, createList };
})();
