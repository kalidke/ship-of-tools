// Cards: a skin of the view (view.js) in which every card is a light surface on the dark page. The first screen is the
// person's top-level projects as cards of one width in one horizontal line, tops aligned, in the person's order; the
// line scrolls sideways when it is wider than the window, and the page scrolls down when a card is longer than the window. A card is as long as what it holds: its goals in
// order, under each its tasks left (a name on each one taken, a mark on each ready to check) and its tasks done at the
// bottom with a line through them, then its subprojects held inside it, and at its foot, apart and dashed, what it depends
// on. Every other project the person sees stands below in a quieter place, each with the act that puts it at the top level.
// A project in focus (the pointer resting on its name, or the keys) marks what it depends on wherever it is drawn and gives
// a readout in the view's own sentences, with its link acts. The readout of the project the keys are on stands beside its
// card, in the line, so that it covers no card (the cards after it move aside); the pointer's floats beside the name it
// rests on, so that nothing moves under the pointer; in the quieter place either stands under its name. Inside a project, the task list and everyone's list
// for a project are drawn as light cards on the dark page.
// Inside a project nothing is wider than a card of the line: its page is cards of that one width, which wrap. The project's own
// card is first, with its name and counts, its tasks under no goal and its sessions; then a card for each goal with its tasks;
// then what is ready to check, its links and its places.
// Blue on this skin means one thing: the project the person is on. The project the keys are on has a blue outline (its card,
// when it is a card's own project), whichever key moved there; while the keys are in a page's own tree beside the line, the
// project selected there has the same outline. One project has it at a time, and nothing else on the skin is blue. Inside a
// project it is the same for a goal or a task that page names (show's item): the goal's card or the task's row has the outline
// until the keys are on something else there, which then has it.
//
// It draws what the view answers and nothing else: it never sees records, rights or what a hub takes, and holds no rule.
// A control is drawn for each action the view names, where the item it acts on is drawn, and for no other. What a view
// holds, and each action's name and inputs, are in ../tests/VIEW.md.
//   const skin = window.ProjectsSkins.cards.create(element, host)
//     host.send(action, entered) -> Promise of { ok, why, input, words, error }   the page applies the action
//     host.ask({ mine, here })  the list's question: the person's own tasks or everyone's; the project in front alone, or all
//     host.open(at)             bring the project at to the front (its `at` in the projects' answer)
//     host.toast(words)         a sentence the page shows
//     host.select(id, open)     optional: the person moved the keys to another top-level project's card on the line, or to
//                               another project named below it (id is its node id, open is false; opening a project is
//                               host.open); or came back to the line: the card the keys rest on, or '' where they rest on
//                               none. Never called for what skin.show did.
//     host.bar                  optional: elements of the page's own (a button of its own drawer), kept at the bar's start
//     host.keys                 optional: the page's own keys, [[press, words]], a press as it is spelled, said with the skin's in its line of keys
//   skin.draw({ projects, project, list, everyone, tops, yours })   the view's answers, any of them may be null; tops, where the
//                             page gives it, holds the project's answer for each project at the top level, by node id; yours,
//                             where the page gives it, how many open tasks in every project have the person's name
//   skin.show({ screen, drawer, tab, at, path, focus, mark, others, item, column, takeKeys, keys })   put the skin on a screen ('line' or 'project'),
//                             a project in focus; path, the projects gone through to at, at last, is the way back from it, kept as
//                             it is where the person went into at themselves. With the keys elsewhere (a page that shows the line beside a tree of its own):
//                               mark      a project's node id, or '' for none: its card on the line, or its row among the other
//                                         projects below, gets the outline of the project the keys are on and comes into view. It takes no keys and moves no focus, is
//                                         kept across a draw, and is let go by '' or by a show of the project screen. While the
//                                         keys are on a project here, that one alone is outlined. Said as '' by a page beside a
//                                         tree (takeKeys false, and no `others`): no project is chosen there, and the one last
//                                         selected on the line is marked, else the leftmost. A page that never says it has none marked.
//                               others    true: the line scrolls to the part headed "Other projects you can see"
//                               item      { goal: its id } or { task: its id }, of the project at, or null for none: on that project's
//                                         page the goal's card or the task's row gets the same outline and comes into view, a card
//                                         taller than the room from its top. While keys is true it takes the keys too, unless the
//                                         person is writing in a field, whose place then stays, or the keys are outside the skin. It is
//                                         kept across a draw. An id the project's answer does not hold, and a goal that was dropped,
//                                         mark nothing, until an answer holds it. Where a new answer puts it elsewhere on the page it is
//                                         followed. Neither moves the page once the person has scrolled or moved since the show.
//                               column    false: a project's screen leaves out its column of projects ("All projects", "Your top
//                                         level"); true again brings it back. The way back to the line is the bar's "Projects".
//                               takeKeys  false: the line does not put the keys on its first project by itself
//                               keys      said by a page that is told where the keys are (a window that holds the page beside a
//                                         tree of its own). true: the keys are in the skin, and its cursor shows: on the line the
//                                         blue outline, put on the marked project's card when the keys were elsewhere before (with
//                                         none marked on the first card, with `others` on the first of the other projects); in a
//                                         project the focus on its item, else on its title. While it stays true the cursor is the person's and a
//                                         new mark does not move it. false: the keys are elsewhere: no blue outline, the focused
//                                         element lets go, no project is the keys', and what blurred() closes is closed. null:
//                                         the page is told nothing again. Giving the cursor posts no host.select.
//                                         Told true or false, the list of keys says that Esc leaves for the window's tree, since
//                                         the window takes that key, and names Backspace for the way back.
//                             A show on a skin that was never given a view only sets these.
//   skin.blurred()            the document lost focus: the list of keys closes, and so does the open form when nothing is typed in
//                             it; a form with typed text and the task list stay
//   skin.room({ left })       the width the page's own drawer takes on the left; the line and a project use the rest
//   skin.key(event)           a key the page passes on from an element of its own: only those of the task list, a new task and the list of keys count
//   skin.layered              whether something of the skin's own is open (the task list, a form, the keys), which
//                             Escape closes before anything of the page's
//   skin.top                  where the skin's screens start, below its bar, in px from its top
//   skin.focusKeys()          the keys back where they were in the skin; false when there is no such place
// Keys, the same at every scale: arrows move, Enter goes in, Escape goes back; and one key each (ProjectsKeys, below) opens and closes
// the task list on the right, adds a task, marks the task in focus done, lists them all, and on the line moves to the previous or
// next top-level project, and cycles. Tab from the project in focus goes into its readout, and Escape there comes back to the
// project. None of the page's own keys but the one into a session does anything in a field, and but for the move along the line none
// acts again while it is held down; a key the page took first (its event's default prevented) is not the skin's.
// Every control carries data-act with the action's id (or data-in for a field of one), or data-ui for the skin's own.

// The keys of the projects page, its Queue's among them. Each can be changed by the person who uses it: a window that knows them tells
// them in the address, bindings=<percent-encoded JSON>, one object with an action's name and the list of its presses. An action it
// does not name has the presses given here, and an empty list is no key. With nothing told, or nothing that can be read, all are as here.
// A press is spelled by the modifiers held, in the order Ctrl, Alt, Shift, Super, and then the key, joined by +. A letter is in lower
// case, with Shift named. Any other character is the one typed, and Shift is not named (?, Ctrl++). Space, ArrowUp, PageDown, F1, Enter
// and the like go by their names, with Shift named. A character typed with AltGr is itself: some systems say Ctrl and Alt for it.
// Enter, Escape, Tab, Backspace, the plain arrows, Home and End are no one's to change, and are tested where they are used.
//   told                  whether a table came
//   is(action, event)     whether the press is one of the action's
//   writes(event)         whether the press writes a character: such a key does nothing of the page's in a field
//   spelled(action, quiet, free), parts(spelling), name(action, quiet, free)   its first press (quiet: that writes nothing; free: that no
//                         action of the Queue has too), or '': as spelled; the parts a person reads (Ctrl and an arrow; a letter small, as it is
//                         spelled); and those joined by +
//   hint(action)          ' (its name)' for the end of a title, or ''
//   address()             where the page posts: its own address without the table
window.ProjectsKeys = (() => {
  const KEYS = {
    'overview.queue': ['q'], 'overview.tasks': ['t'], 'overview.new_task': ['n'], 'overview.keys': ['?'], 'overview.task_done': ['Space', 'x'],
    'queue.next': ['Ctrl+ArrowDown'], 'queue.previous': ['Ctrl+ArrowUp'], 'queue.page.open': ['Ctrl+ArrowRight'], 'queue.dismiss': ['d'],
    'queue.page.close': ['Ctrl+ArrowLeft'], 'queue.page.line_down': ['ArrowDown'], 'queue.page.line_up': ['ArrowUp'], 'queue.page.page_down': ['PageDown', 'Space'], 'queue.page.page_up': ['PageUp', 'Shift+Space'],
    // the window's own, which it tells the page
    'workspace.cycle_next': ['Shift+ArrowRight'], 'workspace.cycle_prev': ['Shift+ArrowLeft'], 'projects.chat': ['Ctrl+Enter'], 'queue.toggle': ['Ctrl+q'],
  };
  // where nothing is told, a letter counts with Shift held too, and the command key for Ctrl with Enter
  const TOO = { 'overview.queue': ['Shift+q'], 'overview.tasks': ['Shift+t'], 'overview.new_task': ['Shift+n'], 'overview.task_done': ['Shift+Space', 'Shift+x'], 'queue.dismiss': ['Shift+d'], 'projects.chat': ['Super+Enter', 'Ctrl+Super+Enter'] };
  const table = (() => {
    const m = /[?&]bindings=([^&]*)/.exec(location.search); if (!m) return null;
    try { const x = JSON.parse(decodeURIComponent(m[1])); return x && typeof x === 'object' && !Array.isArray(x) ? x : null; } catch (_) { return null; }
  })();
  const listed = (x) => Array.isArray(x) && x.every((k) => typeof k === 'string');
  const held = new Map(Object.entries(KEYS).map(([a, own]) => [a, !table ? [...own, ...(TOO[a] || [])] : Object.prototype.hasOwnProperty.call(table, a) && listed(table[a]) ? table[a].filter(Boolean) : own]));
  const one = (k) => [...k].length === 1, letter = (k) => one(k) && k.toLowerCase() !== k.toUpperCase();
  const typed = (e) => one(e.key || '') && !!e.getModifierState && e.getModifierState('AltGraph');
  const spell = (e) => {
    const k = e.key === ' ' ? 'Space' : e.key || '', by = typed(e);
    return (e.ctrlKey && !by ? 'Ctrl+' : '') + (e.altKey && !by ? 'Alt+' : '') + (e.shiftKey && (letter(k) || !one(k)) ? 'Shift+' : '') + (e.metaKey ? 'Super+' : '') + (letter(k) ? k.toLowerCase() : k);
  };
  const split = (s) => { const m = /^((?:(?:Ctrl|Alt|Shift|Super)\+)*)([^]+)$/.exec(s); return m ? [m[1].split('+').filter(Boolean), m[2]] : [[], '']; };
  const chord = (mods) => mods.some((m) => m !== 'Shift');
  const quietOne = (s) => { const [mods, k] = split(s); return chord(mods) || !(one(k) || k === 'Space'); };
  const ARROWS = { ArrowLeft: '\u2190', ArrowUp: '\u2191', ArrowRight: '\u2192', ArrowDown: '\u2193' };
  const parts = (s) => { const [mods, k] = split(s); return k ? [...mods, ARROWS[k] || k] : []; };
  const queues = [...held].filter(([a]) => a.startsWith('queue.') && a !== 'queue.toggle').flatMap(([, own]) => own);
  const spelled = (action, quiet = false, free = false) => (held.get(action) || []).find((s) => (!quiet || quietOne(s)) && !(free && queues.includes(s))) || '';
  const name = (action, quiet, free) => parts(spelled(action, quiet, free)).join('+');
  return {
    told: !!table, spelled, parts, name,
    is: (action, e) => (held.get(action) || []).includes(spell(e)),
    writes: (e) => one(e.key || '') && (typed(e) || !(e.ctrlKey || e.altKey || e.metaKey)),
    hint: (action) => { const n = name(action); return n ? ` (${n})` : ''; },
    address: () => location.pathname + (/[?&]bindings=/.test(location.search) ? location.search.slice(1).split('&').filter((p) => !p.startsWith('bindings=')).join('&').replace(/^(?=.)/, '?') : location.search),
  };
})();
(() => {
'use strict';
const K = window.ProjectsKeys;
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const LABEL = { 'task.add': 'Add', 'task.done': 'Mark done', 'task.reopen': 'Open again', 'task.take': 'Take it', 'task.assign': 'Who does it', 'task.date': 'Target date',
  'task.give': 'Give it to a project', 'task.goal': 'Its goal', 'task.keep': 'Kept for a person', 'task.doneWhen': 'What done means', 'task.ready': 'Ready to check',
  'task.unready': 'Not ready yet', 'note.add': 'Write a note', 'note.change': 'Change', 'note.takeBack': 'Take it back', 'goal.add': 'Add a goal', 'goal.change': 'Change its words',
  'goal.up': 'Move up', 'goal.down': 'Move down', 'goal.met': 'Mark met', 'goal.drop': 'Drop', 'goal.reopen': 'Open again', 'conflict.theirs': 'Keep theirs', 'conflict.mine': 'Use mine',
  'refusal.dismiss': 'I have seen it', 'project.make': 'New project', 'place.add': 'Add a place', 'place.change': 'Change', 'place.end': 'No longer used',
  'place.back': 'Use it again', 'link.make': 'Link', 'link.end': 'End the link', 'top.put': 'Put at top level', 'top.off': 'Take off', 'top.earlier': 'Earlier', 'top.later': 'Later' };
const FIELD = { title: 'What', assignee: 'Who', goal: 'Goal', date: 'By', by_person: 'Kept for a person', done_when: 'Done means', text: 'Words', result: 'Where its result is',
  to: 'Give it to', on: 'Kept for a person', met_when: 'Met when', name: 'Name', type: 'Kind', address: 'Address', role: 'Role', link: 'Link' };
const keysOf = (a) => Object.keys((a && a.inputs) || {});
const CHOOSE = (a) => /^link\./.test(a.name);   // a link is made or ended only after a person chose, in a form
const SEND_AT_ONCE = (a) => !keysOf(a).length && !CHOOSE(a);
const FLAG_ONLY = (a) => { const k = keysOf(a); return k.length === 1 && a.inputs[k[0]].kind === 'flag'; };
const WRITES = 'input[type=text], input[type=date], input:not([type]), select, textarea, [contenteditable]:not([contenteditable="false"])';   // where a person writes or chooses
const REDUCED = () => !!(window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);
// a small drawn mark for each kind of node; shape only, never a color
const ICON = {
  project: '<circle cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="3"/>',
  instrument: '<circle cx="12" cy="12" r="8.5"/><path d="M12 3.5v4M12 16.5v4M3.5 12h4M16.5 12h4"/>',
  package: '<path d="M9 6l-5 6 5 6M15 6l5 6-5 6"/>',
  data: '<circle cx="7" cy="7" r="1.6"/><circle cx="12" cy="7" r="1.6"/><circle cx="17" cy="7" r="1.6"/><circle cx="7" cy="12" r="1.6"/><circle cx="12" cy="12" r="1.6"/><circle cx="17" cy="12" r="1.6"/><circle cx="7" cy="17" r="1.6"/><circle cx="12" cy="17" r="1.6"/><circle cx="17" cy="17" r="1.6"/>',
  paper: '<path d="M6 3.5h8l4 4v13H6z"/><path d="M14 3.5v4h4M9 12h6M9 15.5h6"/>',
};
ICON.code = ICON.package; ICON['data set'] = ICON.data;
const icon = (type) => `<svg class="cd-icon" viewBox="0 0 24 24" aria-hidden="true">${ICON[type] || ICON.project}</svg>`;

// the points of a plot widget, numbers in their order, as an SVG polyline's points in a box 200 wide and 48 high
const plotPoints = (ps) => { const lo = Math.min(...ps), hi = Math.max(...ps), k = hi > lo ? 40 / (hi - lo) : 0; return ps.map((v, i) => `${(i * 200 / (ps.length - 1)).toFixed(1)},${(44 - (v - lo) * k).toFixed(1)}`).join(' '); };
// A session's widget, where its owner set one: a small picture that follows the work, in the shape Ship of Tools gives
// on the session's row. Four forms, each with label (may be empty) and at (seconds since 1970 of its last set):
//   { form: 'value', text, unit }   { form: 'progress', value, of }   { form: 'series', points, unit }
//   { form: 'picture', src, width, height }   src is an address to put in an image, and nothing else is done with it
// A widget not set for a quarter of an hour is drawn dim, and no time is shown. A shape not known here draws nothing.
// widgetHtml(session) gives the whole element, so a page can replace one in place ([data-wg="<session's name>"]).
const WIDGET_OLD = 900;
const wgNum = (v) => { const n = Number(v); return Number.isFinite(n) ? String(Number.isInteger(n) ? n : +n.toPrecision(4)) : ''; };   // a whole number is a count, said in full
function widgetHtml(x) {
  const w = x && x.widget; if (!w || typeof w !== 'object') return '';
  const unit = w.unit ? ' ' + esc(w.unit) : '', lab = (extra = '') => (w.label || extra ? `<span class="cd-wg-l">${esc(w.label || '')}${w.label && extra ? ' <span aria-hidden="true">&#183;</span> ' : ''}${extra}</span>` : '');
  const old = +w.at > 0 && Date.now() / 1000 - +w.at > WIDGET_OLD ? ' old' : '';
  const wrap = (inner) => `<span class="cd-wg${old}" data-wg="${esc(x.name)}">${inner}</span>`;
  if (w.form === 'value' && String(w.text ?? '') !== '') return wrap(`<span class="cd-wg-v">${esc(w.text)}${unit}</span>${lab()}`);
  // the bar stays between empty and full (empty where the whole is not yet known, 0); the words are the numbers as they were set
  if (w.form === 'progress' && Number.isFinite(+w.of)) { const of = +w.of > 0 ? +w.of : 1, v = +w.of > 0 ? Math.min(Math.max(+w.value || 0, 0), of) : 0;
    return wrap(`<progress class="cd-wg-bar" value="${v}" max="${of}" aria-label="${esc(w.label || 'Progress')}"></progress>${lab(`${wgNum(+w.value || 0)} of ${wgNum(w.of)}`)}`); }
  if (w.form === 'series' && Array.isArray(w.points)) { const ps = w.points.map(Number).filter(Number.isFinite); if (!ps.length) return '';
    return wrap(`<svg class="cd-wg-plot" viewBox="0 0 200 48" preserveAspectRatio="none" role="img" aria-label="${esc(w.label || 'A series of numbers')}">`
      + `<polyline fill="none" stroke="#1f6f5c" stroke-width="1.6" vector-effect="non-scaling-stroke" points="${plotPoints(ps.length > 1 ? ps : [ps[0], ps[0]])}"></polyline></svg>${lab(`${wgNum(ps.at(-1))}${unit}`)}`); }
  if (w.form === 'picture' && w.src) return wrap(`<img class="cd-wg-img" src="${esc(w.src)}"${+w.width > 0 && +w.height > 0 ? ` width="${+w.width}" height="${+w.height}"` : ''} alt="${esc(w.label || 'A picture')}">${lab()}`);
  return '';
}
// A list of sessions (each { name, state, line, owner, widget }): its state in words, its one line, its owner's name where it is
// not the person's own, and its widget. stopOf(x) gives each row's data-stop, or '' for a row the keys do not stop on.
const STATE_WORD = { blocked: 'waits on you', working: 'working', waiting: 'waiting', idle: 'idle', done: 'done' };
const sessState = (x) => (x.state === 'blocked' && x.owner ? 'waiting' : x.state || 'idle');
function sessionsHtml(ss, stopOf = () => '') {
  if (!ss.length) return '';
  return `<ul class="cd-ses" aria-label="Sessions">${ss.map((x) => `<li class="cd-se st-${esc(sessState(x))}" data-ui="session" data-session="${esc(x.name)}"${stopOf(x) ? ` data-stop="${esc(stopOf(x))}"` : ''} tabindex="-1"${x.line ? ` title="${esc(x.line)}"` : ''}>`
    + `<span class="cd-se-dot" aria-hidden="true"></span><span class="cd-se-n">${esc(x.name)}</span><span class="cd-se-s">${esc(STATE_WORD[sessState(x)] || sessState(x))}</span>`
    + (x.line || x.owner ? `<span class="cd-se-l">${x.owner ? `<span class="cd-se-o">${esc(x.owner)}</span> ` : ''}${esc(x.line || '')}</span>` : '') + widgetHtml(x) + '</li>').join('')}</ul>`;
}
function create(root, host) {
  // the skin's own state: the screen, the way walked, the tab, the drawer, which form and folds are open, the projects in
  // focus on the line ({ id, stop }: the keys' and the pointer's), what it said last, where the keys were on the line when
  // a project was opened from it (to come back to), the room the page's own drawer takes, and the view's answers as last
  // given, the project the page marked on the line (mark) and the project the page was last told of (sel), what the page's
  // show asked the line to scroll to once it is drawn (seek), whether a project's screen has its column and whether the line
  // takes the keys by itself, and whether a key of the person's is being handled (act); then the goal or the task the page named
  // inside a project (item, with its project's at), whether the last draw had it (found), whether the person has scrolled or moved
  // since it was named (moved), the scroll place the skin left (itemTop), and whether items have set that place (placed)
  const S = { screen: 'line', path: [], tab: 'goals', drawer: false, keys: false, form: '', target: '', folds: new Set(), clear: '', said: '', saidAt: '', saidBad: false,
    busy: false, keyed: false, back: '', key: null, point: null, jump: '', lineAt: '', left: 0, mark: '', any: false, last: '', sel: '', seek: '', column: true, take: true, held: null, heldAt: '', act: false, item: null, found: false, moved: false, itemTop: 0, placed: false, view: { projects: null, project: null, list: null, everyone: null, tops: null, yours: null }, actions: new Map() };
  root.classList.add('cd');
  const timers = { dwell: 0, leave: 0 };
  const DRAWER_W = 400, ROOM = 300;   // the task list's width, and the least room the line keeps beside the drawers
  // the page's own keys, said with the skin's: [[key, words]]
  const pageKeys = () => (Array.isArray(host.keys) ? host.keys : []).filter((k) => Array.isArray(k) && k.length === 2);

  // ------------------------------------------------------------------------------------------------ controls and forms
  function control(a, label = LABEL[a.name] || a.name, cls = '', attrs = '') {
    S.actions.set(a.id, a);
    if (FLAG_ONLY(a)) { const k = keysOf(a)[0]; return `<label class="cd-flag ${cls}"><input type="checkbox" data-act="${esc(a.id)}" data-flag="${esc(k)}"${a.inputs[k].value ? ' checked' : ''}>${esc(label)}</label>`; }
    return `<button type="button" class="cd-btn ${cls}${S.form === a.id ? ' on' : ''}" data-act="${esc(a.id)}"${SEND_AT_ONCE(a) ? '' : ` aria-expanded="${S.form === a.id}"`}${attrs}>${esc(label)}</button>`;
  }
  function field(a, k, placeholder = '') {
    const spec = a.inputs[k], name = `${esc(a.id)}:${esc(k)}`, lab = FIELD[k] || k;
    if (spec.kind === 'choice') return `<label class="cd-f cd-f-${esc(k)}"><span>${esc(lab)}</span><select data-in="${name}">${spec.choices.map((c) => `<option value="${esc(c.value)}"${String(c.value) === String(spec.value ?? '') ? ' selected' : ''}>${esc(c.words)}</option>`).join('')}</select></label>`;
    if (spec.kind === 'flag') return `<label class="cd-f cd-flag cd-f-${esc(k)}"><input type="checkbox" data-in="${name}"${spec.value ? ' checked' : ''}>${esc(lab)}</label>`;
    if (spec.kind === 'date') return `<label class="cd-f cd-f-${esc(k)}"><span>${esc(lab)}</span><input type="date" value="${esc(spec.value)}" data-in="${name}"></label>`;
    return `<label class="cd-f cd-wide cd-f-${esc(k)}"><span>${esc(lab)}</span><input type="text" value="${esc(spec.value)}" data-in="${name}"${placeholder ? ` placeholder="${esc(placeholder)}"` : ''} autocomplete="off"></label>`;
  }
  const said = (a) => `<span class="cd-said${S.saidBad ? ' bad' : ''}" role="status">${esc(S.saidAt === a.id ? S.said : '')}</span>`;
  const buttons = (a, go, stay) => `<div class="cd-row"><button type="button" class="cd-btn cd-go${a.name === 'link.end' ? ' cd-warn' : ''}" data-act="${esc(a.id)}" data-submit>${esc(go)}</button>`
    + `<button type="button" class="cd-btn" data-ui="cancel">${esc(stay)}</button>${said(a)}</div>`;
  // the form an action opened, under its control (no <form>: Ship of Tools' window shows a page in a sandbox that blocks a
  // form's submission). Making a link starts with nothing chosen, and ending one asks in the view's own words: in both a
  // person chooses before anything is sent.
  function form(a) {
    if (S.form !== a.id || SEND_AT_ONCE(a) || FLAG_ONLY(a)) return '';
    if (a.name === 'link.make') {
      const spec = a.inputs.link, who = entry(a.item);
      return `<div class="cd-form cd-lform" role="group" data-form="${esc(a.id)}"><p class="cd-lsent"><b>${esc(who ? who.name : a.item)}</b>`
        + `<select data-in="${esc(a.id)}:link" aria-label="${esc(a.words || 'Link')}"><option value="">choose one</option>`
        + `${spec.choices.map((c) => `<option value="${esc(c.value)}">${esc(c.words)}</option>`).join('')}</select></p>${buttons(a, 'Link', 'Cancel')}</div>`;
    }
    if (a.name === 'link.end') return `<div class="cd-form cd-eform" role="group" data-form="${esc(a.id)}"><p>${esc(a.words)}</p>${buttons(a, 'End the link', 'Keep it')}</div>`;
    const give = a.name === 'task.give' ? `<p class="cd-small">${a.inputs.to.choices.map((c) => `${esc(c.words)}: seen by ${esc(c.seers)}`).join('; ')}.</p>` : '';
    return `<div class="cd-form" role="group" data-form="${esc(a.id)}">${keysOf(a).map((k) => field(a, k)).join('')}${give}${buttons(a, LABEL[a.name] || a.name, 'Cancel')}</div>`;
  }
  const controls = (list, skip = []) => (list || []).filter((a) => !skip.includes(a.name)).map((a) => control(a) + form(a)).join('');
  // adding a task is one line, always there: its words, then Enter; who, when and what done means show while it is in use
  function addLine(a, placeholder) {
    if (!a) return '';
    S.actions.set(a.id, a);
    const rest = keysOf(a).filter((k) => k !== 'title');
    return `<div class="cd-add" role="group" data-form="${esc(a.id)}" data-line>${a.inputs.title ? field(a, 'title', placeholder) : ''}`
      + `<button type="button" class="cd-btn cd-go" data-act="${esc(a.id)}" data-submit>${esc(LABEL[a.name])}</button>`
      + (rest.length ? `<div class="cd-add-more">${rest.map((k) => field(a, k)).join('')}</div>` : '') + said(a) + '</div>';
  }
  const wait = (x) => (x.waiting ? `<span class="cd-pill wait">${x.fresh ? 'new, ' : ''}not yet kept</span>` : '');
  const conflicts = (list) => (list || []).map((c) => `<div class="cd-conflict"><p>${esc(c.words)} Theirs: <b>${esc(c.theirs)}</b>. Yours: <b>${esc(c.mine)}</b>.</p><div class="cd-ctl">${controls(c.actions)}</div></div>`).join('');
  // a note says who wrote it, and not when: the skin shows no time of anyone's activity
  const notes = (list) => (list && list.length ? `<ul class="cd-notes">${list.map((n) => `<li><span class="cd-who-n">${esc(n.writerName || '')}</span> ${esc(n.text)} ${wait(n)}${n.actions.length ? `<span class="cd-ctl">${controls(n.actions)}</span>` : ''}${conflicts(n.conflicts)}</li>`).join('')}</ul>` : '');
  const result = (r, words) => (r.url ? `<a class="cd-link" href="${esc(r.url)}" target="_blank" rel="noopener noreferrer">${esc(words || r.short)}</a>` : `<span class="cd-path">${esc(words ? words + ', at ' + r.short : r.short)}</span>`);
  function status(list) {
    return (list || []).map((s) => (s.kind === 'note' ? `<p class="cd-note">${esc(s.words)}</p>` : `<div class="cd-refusal"><p><b>${esc(s.label)}.</b> ${esc(s.words)}</p><div class="cd-ctl">${controls(s.actions)}</div></div>`)).join('');
  }
  // a fold of the skin's own (a button that shows or hides what is behind it), kept open across draws
  function fold(key, label, inner) {
    if (!inner) return '';
    const open = S.folds.has(key) || inner.includes(`data-form="${esc(S.form)}"`);
    return `<button type="button" class="cd-fold-btn" data-ui="fold" data-fold="${esc(key)}" aria-expanded="${open}" title="${esc(label)}"><span aria-hidden="true">&#8943;</span><span class="cd-sr">${esc(label)}</span></button>`
      + `<div class="cd-fold"${open ? '' : ' hidden'}>${inner}</div>`;
  }

  function foldParts(key, label, inner) {
    if (!inner) return ['', ''];
    const open = S.folds.has(key) || inner.includes(`data-form="${esc(S.form)}"`);
    return [`<button type="button" class="cd-fold-btn" data-ui="fold" data-fold="${esc(key)}" aria-expanded="${open}" title="${esc(label)}"><span aria-hidden="true">&#8943;</span><span class="cd-sr">${esc(label)}</span></button>`,
      `<div class="cd-fold"${open ? '' : ' hidden'}>${inner}</div>`];
  }

  // ------------------------------------------------------------------------------------------------ a task, to work on
  // one task inside a project or a list: a round box that marks it done where the view offers that, its words, who has it
  // (or Take it), its date, ready to check and its result, what done means, its notes and conflicts, and its other actions
  // behind one fold
  function task(t, { where = false, goal = false, own = false } = {}) {
    const box = t.actions.find((a) => a.name === 'task.done' || a.name === 'task.reopen');
    if (box) S.actions.set(box.id, box);
    const take = t.actions.find((a) => a.name === 'task.take');
    const mark = box ? `<input type="checkbox" class="cd-box" data-act="${esc(box.id)}"${t.done ? ' checked' : ''} aria-label="${esc((t.done ? 'Open again: ' : 'Mark done: ') + t.text)}" title="${esc(t.done ? 'Open again' : 'Mark done')}">`
      : `<span class="cd-box cd-box-ro${t.done ? ' done' : ''}" aria-hidden="true"></span>`;
    const who = t.ownerName ? (t.mine && own ? '' : `<span class="cd-person${t.mine ? ' me' : ''}">${esc(t.mine ? 'you' : t.ownerName)}</span>`)
      : take ? control(take, take.words || LABEL[take.name], 'cd-take') : !t.done && !t.private ? '<span class="cd-pill free">not taken</span>' : '';
    const pills = [who,
      t.due ? `<span class="cd-pill${t.due.over ? ' over' : ''}">${t.due.over ? 'was due ' : 'by '}${esc(t.due.words)}</span>` : '',
      t.state === 'ready' && !t.done ? `<span class="cd-pill ready">${esc(t.stateWords || t.state)}</span>` : t.known === false ? `<span class="cd-pill">${esc(t.stateWords || t.state)}</span>` : '',
      t.kept && !t.done ? '<span class="cd-pill">kept for a person</span>' : '',
      where && t.where ? `<span class="cd-where">${esc(t.where.name)}</span>` : '',
      goal && t.goal ? `<span class="cd-where">goal: ${esc(t.goal.title)}</span>` : '', wait(t)].filter(Boolean).join('');
    const rest = t.actions.filter((a) => a !== box && (a !== take || t.ownerName));   // taking a task someone holds is in its fold
    const [more, moreBody] = rest.length ? foldParts('t:' + t.key, 'More for this task', `<div class="cd-ctl">${controls(rest)}</div>`) : ['', ''];
    return `<li class="cd-task${t.done ? ' done' : ''}${t.state === 'ready' && !t.done ? ' ready' : ''}${t.mine ? ' mine' : ''}" data-task="${esc(t.key)}" data-stop="t:${esc(t.key)}" tabindex="-1">${mark}`
      + `<div class="cd-tbody"><div class="cd-tline"><span class="cd-ttext">${esc(t.text)}</span><span class="cd-tmeta">${pills}${more}</span></div>`
      + (t.doneWhen ? `<div class="cd-dw"><span class="cd-lab">Done means</span> ${esc(t.doneWhen)}</div>` : '')
      + (t.result ? `<div class="cd-res"><span class="cd-lab">Result</span> ${result(t.result)}</div>` : '')
      + (t.check && !t.done ? `<div class="cd-check${t.check.mine ? ' mine' : ''}">${esc(t.check.words)}</div>` : '')
      + notes(t.notes) + conflicts(t.conflicts)
      + moreBody
      + '</div></li>';
  }
  const tasks = (list, o) => (list.length ? `<ul class="cd-tasks">${list.map((t) => task(t, o)).join('')}</ul>` : '');

  // ------------------------------------------------------------------------------------------------ the line of cards
  const P = () => S.view.projects;
  const entry = (id) => (P() && P().projects[id]) || null;
  const entryAt = (at) => (P() ? Object.values(P().projects).find((p) => p.at === at) || null : null);
  // the project's own answer for a card: the page gives one for each project at the top level, and the one in front is
  // always known
  const answerOf = (p) => (S.view.tops && S.view.tops[p.id]) || (S.view.project && S.view.project.shared && S.view.project.project === p.id ? S.view.project : null);
  const cap = (w) => String(w).charAt(0).toUpperCase() + String(w).slice(1);
const kind = (p) => `<span class="cd-kind">${icon(p.type)}${esc(p.typeWords)}</span>`;
  // a project with no goal and no task has nothing to count; its card says nothing of emptiness (the line says it once)
  const bare = (st) => !(st.goals.open + st.goals.met + st.goals.dropped) && !(st.tasks.left + st.tasks.done);
  const counts = (st) => (bare(st) ? '' : `<span class="cd-cnt"><b>${st.tasks.left}</b> left <span aria-hidden="true">&#183;</span> <b>${st.tasks.done}</b> done${st.tasks.ready ? `<span class="cd-rdy"><i aria-hidden="true"></i>${st.tasks.ready} ready to check</span>` : ''}</span>`);
  // a task on a card, to read: its mark (open, ready to check, done), its words, and whose it is; it leads into its project
  function ctask(p, t) {
    const ready = t.state === 'ready' && !t.done;
    const take = !t.ownerName && !t.done ? (t.actions || []).find((a) => a.name === 'task.take') : null;
    const who = t.ownerName ? `<span class="cd-who${t.mine ? ' me' : ''}">${esc(t.mine ? 'you' : t.ownerName)}</span>` : t.done || t.private ? ''
      : take ? control(take, 'Take it', 'cd-who cd-ct-take', ` title="Not taken yet. Take it: your name goes on it." aria-label="${esc('Take it: ' + t.text)}"`) : '<span class="cd-who free">not taken</span>';
    // a result of the person's own that waits says whose check it waits on: theirs
    const extra = [ready ? `<span class="cd-ct-rdy">${esc(t.mine ? 'ready for you to check' : t.stateWords || 'ready to check')}</span>` : '', !t.done && t.due ? `<span class="cd-ct-due${t.due.over ? ' over' : ''}">${t.due.over ? 'was due ' : 'by '}${esc(t.due.words)}</span>` : '', wait(t)].filter(Boolean).join('');
    return `<li class="cd-ct${t.done ? ' done' : ''}${ready ? ' ready' : ''}" data-ui="task" data-at="${esc(p.at)}" data-key="${esc(t.key)}" data-stop="k:${esc(p.id)}:${esc(t.key)}" tabindex="-1">`
      + `<span class="cd-mark" aria-hidden="true"></span><span class="cd-ct-t">${esc(t.text)}${extra ? `<span class="cd-ct-x">${extra}</span>` : ''}</span>${who}`
      + `<span class="cd-sr">${t.done ? ', done' : ready ? '' : ''}</span></li>`;
  }
  // a card's goals in their order, each with its tasks left and, at the bottom, its tasks done; then the tasks under no goal
  function cardBody(p) {
    const A = answerOf(p), st = p.state;
    if (!A) {   // no answer of its own was given: what the projects' answer says, its aim and its counts
      return bare(st) ? '' : `<div class="cd-sum">${st.aim ? `<p class="cd-aim"><span class="cd-ord">${esc(st.aim.ord)}</span>${esc(st.aim.title)}</p>` : `<p class="cd-small">${esc(st.goalWords)}</p>`}<p>${counts(st)}</p></div>`;
    }
    const list = (ts) => (ts.length ? `<ul class="cd-cts">${ts.map((t) => ctask(p, t)).join('')}</ul>` : '');
    // a goal on a card: its place in the project's order (1st, 2nd; a project's only goal says goal), its line, how it is
    // judged met, and its tasks
    const live = (A.goals || []).filter((g) => g.state !== 'dropped');
    const goals = live.map((g) => `<section class="cd-cg${g.state === 'met' ? ' met' : ''}">`
      + `<h4 class="cd-cg-t"><span class="cd-ord">${esc(g.state === 'met' ? 'met' : live.length > 1 ? g.ord : 'goal')}</span><span>${esc(g.title)}</span></h4>`
      + (g.metWhen && g.state !== 'met' ? `<p class="cd-cg-m">met when ${esc(g.metWhen)}</p>` : '') + `${list([...g.open, ...g.done])}</section>`).join('');
    const rest = A.rest ? [...A.rest.open, ...A.rest.done] : [];
    return goals + (rest.length ? `<section class="cd-cg rest">${goals ? '<h4 class="cd-cg-k">Under no goal</h4>' : ''}${list(rest)}</section>` : '');
  }
  // subprojects, held inside their project's card: each a small inset card with its name and what is left and done, its
  // own subprojects inside it
  function subs(under, rows, depth) {
    return rows.filter((r) => r.under === under && r.depth === depth).map((r) => {
      const p = entry(r.id); if (!p) return '';
      const deeper = r.again ? '' : subs(r.id, rows, depth + 1);
      return `<li class="cd-sub${r.again ? ' again' : ''}"><button type="button" class="cd-sub-b cd-node" data-ui="open" data-at="${esc(p.at)}" data-pid="${esc(p.id)}" data-stop="s:${esc(r.under)}:${esc(p.id)}"${r.words ? ` title="${esc(r.words)}"` : ''}>`
        + `<span class="cd-sub-n">${p.type === 'project' ? '' : icon(p.type)}${esc(p.name)}</span>${r.again ? '<span class="cd-sub-c">listed in full apart</span>' : counts(p.state)}</button>`
        + sessions(p.id) + (deeper ? `<ul class="cd-subs">${deeper}</ul>` : '') + '</li>';
    }).join('');
  }
  // what a project depends on, at its card's foot: apart from its subprojects, dashed, and in words
  const deps = (p) => (p.dependsOn.length ? `<div class="cd-deps"><span class="cd-deps-k">Depends on</span>${p.dependsOn.map((x) => `<button type="button" class="cd-dep-b" data-ui="open" data-at="${esc((entry(x.id) || {}).at || '')}" data-stop="d:${esc(p.id)}:${esc(x.id)}">${icon(x.type)}${esc(x.name)}</button>`).join('')}</div>` : '');
  // the acts on the person's top level, on the card they move: earlier, later, and off
  function topActs(p) {
    const t = p.top; if (!t) return '';
    const b = (a, label, cls) => (a ? control(a, label, 'cd-ta ' + cls, ` aria-label="${esc(a.words)}" title="${esc(a.words)}" data-stop="a:${esc(p.id)}:${esc(a.name)}"`) : `<span class="cd-ta ${cls} none" aria-hidden="true"></span>`);
    return `<span class="cd-tas">${b(t.earlier, '\u2039', 'mv')}${b(t.later, '\u203a', 'mv')}${b(t.off, 'Take off', 'off')}</span>`;
  }
  // no panel of a project's details opens beside its card or over the page: what it said of progress is on the card
  const PANEL = false;
  // a project's sessions, where the page knows them (host.sessions(id) -> [{ name, state, line, owner }]): each with its
  // state and its one line; a click, or the key into a session with the keys on it, goes to it in Ship of Tools (host.enter(name)).
  // owner is the name of the person whose session it is, and is absent on the person's own. Only the person's own session
  // says that it waits on them: another person's session that waits on its owner reads as waiting, since whether its
  // owner has answered it is that person's own matter.
  const sessOf = (id) => (host.sessions && host.sessions(id)) || [];
  const sessions = (id) => sessionsHtml(sessOf(id), (x) => `z:${id}:${x.name}`);
  // what is left and done, as a bar and in words, the goals met, and who is on its tasks, on the card itself
  function progress(p) {
    const st = p.state; if (bare(st)) return '';
    const all = st.tasks.left + st.tasks.done, goals = st.goals.open + st.goals.met;
    return '<div class="cd-prog">' + (all ? `<progress class="cd-pbar" value="${st.tasks.done}" max="${all}" aria-label="${st.tasks.done} of ${all} tasks done"></progress>` : '')
      + `<p class="cd-prog-c">${counts(st)}${goals ? `<span class="cd-prog-g"><b>${st.goals.met}</b> of <b>${goals}</b> goals met</span>` : ''}</p>`
      + (st.taken.length ? `<p class="cd-prog-who"><span class="cd-k">On its tasks</span> ${st.taken.map((x) => esc(x.name)).join(', ')}</p>` : '') + '</div>';
  }
  function card(g) {
    const p = entry(g.id); if (!p) return '';
    const kids = subs(g.id, g.sub, 1), body = cardBody(p);
    return `<article class="cd-card${p.here ? ' here' : ''}${body ? '' : ' bare'}" data-pid="${esc(p.id)}">`
      + `<header class="cd-ch"><div class="cd-ch-top">${p.type === 'project' ? '' : kind(p)}${topActs(p)}</div>`
      + `<button type="button" class="cd-name cd-node" data-ui="open" data-at="${esc(p.at)}" data-pid="${esc(p.id)}" data-stop="c:${esc(p.id)}">${esc(p.name)}</button>${progress(p)}</header>`
      + body
      + (sessOf(p.id).length ? `<section class="cd-cs cd-cses"><h4 class="cd-cg-k">Sessions</h4>${sessions(p.id)}</section>` : '')
      + (kids ? `<section class="cd-cs"><h4 class="cd-cg-k">Subprojects</h4><ul class="cd-subs">${kids}</ul></section>` : '')
      + deps(p) + '</article>';
  }
  // every other project the person sees, by kind, smaller and quieter, each with the act that puts it at the top level
  function chip(g) {
    const p = entry(g.id); if (!p) return '';
    const kids = g.sub.map((r) => { const q = entry(r.id); return q ? `<li class="cd-chip-s" style="--d:${r.depth}"><button type="button" class="cd-chip-sb cd-node" data-ui="open" data-at="${esc(q.at)}" data-pid="${esc(q.id)}" data-stop="q:${esc(r.under)}:${esc(q.id)}"${r.words ? ` title="${esc(r.words)}"` : ''}>${icon(q.type)}${esc(q.name)}</button></li>` : ''; }).join('');
    const put = p.top && p.top.put ? control(p.top.put, '+', 'cd-put', ` aria-label="${esc(p.top.put.words)}" title="${esc(p.top.put.words)}" data-stop="u:${esc(p.id)}"`) : '';
    return `<li class="cd-chip"><div class="cd-chip-r"><button type="button" class="cd-chip-b cd-node" data-ui="open" data-at="${esc(p.at)}" data-pid="${esc(p.id)}" data-stop="o:${esc(p.id)}">${icon(p.type)}<span>${esc(p.name)}</span></button>${put}</div>`
      + (kids ? `<ul class="cd-chip-subs">${kids}</ul>` : '') + '</li>';
  }
  function lineHtml() {
    const A = P();
    if (!A) return '<div class="cd-pad"><p class="cd-none">No answer yet on which projects there are.</p></div>';
    if (A.empty) return `<div class="cd-pad">${status(A.status)}<p class="cd-none">${esc(A.empty)}</p></div>`;
    const groups = []; let cur = null;
    for (const r of A.rows) { if (r.depth === 0) { cur = { id: r.id, sub: [] }; groups.push(cur); } else if (cur) cur.sub.push(r); }
    const main = new Set(A.main), line = A.main.map((id) => groups.find((g) => g.id === id)).filter(Boolean), rest = groups.filter((g) => !main.has(g.id));
    const empty = line.filter((g) => entry(g.id) && !cardBody(entry(g.id)));
    const emptyWords = !line.length ? '' : empty.length === line.length ? 'No goal or task is recorded yet for these projects.' : '';
    const head = A.top ? 'Your top-level projects' : 'Main projects', words = A.top ? A.top.words : A.rule;
    const quiet = A.types.map((t) => {
      const here = rest.filter((g) => entry(g.id) && entry(g.id).type === t.type);
      return here.length ? `<section class="cd-qg"><h3 class="cd-qk">${esc(t.type === 'project' ? 'Projects' : cap(t.many))}</h3><ul class="cd-chips">${here.map(chip).join('')}</ul></section>` : '';
    }).join('');
    // the head: what the line is, then the sentence about it on one line, then the keys in one quiet line
    return `<div class="cd-pad cd-lhead">${status(A.status)}<div class="cd-lh"><h2>${esc(head)}${line.length > 1 ? ` <span class="cd-lh-n">${line.length}</span>` : ''}</h2>${rest.length ? '<button type="button" class="cd-jump-q" data-ui="quiet">Other projects you can see <span aria-hidden="true">&#8595;</span></button>' : ''}`
      + `${emptyWords ? `<span class="cd-lh-w">${esc(emptyWords)}</span>` : ''}</div>`
      + `<p class="cd-lw">${esc(words)}</p>${line.length ? keyLine() : ''}</div>`
      + `<div class="cd-line" role="list" aria-label="${esc(head)}">${line.map((g) => `<div role="listitem" class="cd-slot" data-slot="${esc(g.id)}">${card(g)}</div>`).join('') || `<p class="cd-none">${esc(A.top ? (rest.length ? 'Nothing is at your top level yet. The + beside a name below puts it here.' : 'Nothing is at your top level yet.') : '')}</p>`}</div>`
      + (rest.length ? `<section class="cd-pad cd-quiet" aria-label="${esc(A.othersWords)}"><h2 class="cd-qh">${esc(A.othersWords)}</h2>`
        + `${A.top && rest.some((g) => entry(g.id) && entry(g.id).top && entry(g.id).top.put) ? '<p class="cd-qw">The + beside a name puts it at your top level.</p>' : ''}<div class="cd-qgs">${quiet}</div></section>` : '')
      + '<div class="cd-ro-slot"></div>';
  }

  // ------------------------------------------------------------------------------------------------ links, in words
  // a project's links as the view reads them from its side, grouped by those words: its link to the workspace itself, what
  // it is part of, its parts, what it depends on and what depends on it. Each other project leads into it; each link the
  // person may end carries a small button that opens the view's question first.
  function linksHtml(p, where) {
    const one = (x, cls) => `<span class="cd-li ${cls}"><button type="button" class="cd-ln" data-ui="open" data-at="${esc((entry(x.id) || {}).at || '')}" data-stop="${where}:${esc(p.id)}:${esc(x.link)}">`
      + `${icon(x.type)}${esc(x.name)}${x.mutual ? '<span class="cd-both" aria-hidden="true"> &#8644;</span>' : ''}</button>`
      + (x.end ? control(x.end, '\u00d7', 'cd-end', ` aria-label="${esc(x.end.words)}" title="End this link" data-stop="${where}:${esc(p.id)}:${esc(x.link)}:end"`) : '') + '</span>';
    const forms = (xs) => xs.filter((x) => x.end).map((x) => form(x.end)).join('');
    const by = (list, cls) => {
      const groups = new Map();
      for (const x of list) { if (!groups.has(x.words)) groups.set(x.words, []); groups.get(x.words).push(x); }
      return [...groups].map(([words, xs]) => `<div class="cd-lk ${cls}"><span class="cd-lk-w">${esc(words)}</span><span class="cd-lk-v">${xs.map((x) => one(x, cls)).join('')}</span>${forms(xs)}</div>`).join('');
    };
    const m = p.mainLink;
    const main = m ? `<div class="cd-lk solid"><span class="cd-lk-w">${esc(m.words)}${m.end ? ' ' + control(m.end, 'End this link', 'cd-end cd-end-main', ` aria-label="${esc(m.end.words)}" data-stop="${where}:${esc(p.id)}:main:end"`) : ''}</span>${m.end ? form(m.end) : ''}</div>` : '';
    return main + by(p.partOf, 'solid') + by(p.parts, 'solid') + by(p.dependsOn, 'dashed') + by(p.neededBy, 'dashed')
      + (p.eachOther || []).map((x) => `<p class="cd-each">${esc(x.words)}</p>`).join('');
  }
  const linkAct = (p, where) => (p.makeLink ? `<div class="cd-mk">${control(p.makeLink, p.makeLink.words || LABEL['link.make'], 'cd-ghost cd-mk-b', ` data-stop="${where}:${esc(p.id)}:mk"`)}${form(p.makeLink)}</div>` : '');
  // where a project stands at the person's top level, in words, with the act that puts it there when it is not
  function topLine(p, where) {
    const t = p.top; if (!t) return '';
    return `<div class="cd-topl">${t.on ? `<span>At your top level, ${t.index + 1} of ${t.of}.</span>${t.off ? control(t.off, 'Take off', 'cd-ghost', ` aria-label="${esc(t.off.words)}" data-stop="${where}:${esc(p.id)}:off"`) : ''}`
      : `<span>Not at your top level.</span>${t.put ? control(t.put, 'Put at top level', 'cd-ghost', ` aria-label="${esc(t.put.words)}" data-stop="${where}:${esc(p.id)}:put"`) : ''}`}</div>`;
  }
  // the view's count sentences, with the numbers set in bold and the parts that name a state in its color
  const tint = (words) => esc(words)
    .replace(/(\d+) (ready to check)/g, '<span class="cd-c ready"><b>$1</b> $2</span>')
    .replace(/(\d+) (done|met)\b/g, '<span class="cd-c done"><b>$1</b> $2</span>')
    .replace(/(^|[^>\d#])(\d+)(?![\d<;])/g, '$1<b>$2</b>');

  // ------------------------------------------------------------------------------------------------ the readout
  // a project in focus, in the view's own sentences as written: its right, its aim and how it is measured, what is left and
  // done, who is on its tasks, its place at the top level, its links and the act that makes one, and a way in
  function readoutHtml(p) {
    const st = p.state;
    return `<div class="cd-ro" role="region" aria-label="${esc(p.name)}" data-for="${esc(p.id)}">`
      + `<div class="cd-ro-h">${kind(p)}<h2>${esc(p.name)}</h2><p class="cd-may">${esc(p.mayWords)}</p></div>`
      + (st.aimWords ? `<p class="cd-ro-aim">${esc(st.aimWords)}</p>` : '')
      + (bare(st) ? `<p class="cd-ro-c">${esc(st.words)}</p>` : `<p class="cd-ro-c">${tint(st.taskWords)}</p><p class="cd-ro-c">${tint(st.goalWords)}</p>`)
      + (st.taken.length ? `<p class="cd-ro-who"><span class="cd-k">On its tasks</span> ${st.taken.map((x) => esc(x.name)).join(', ')}</p>` : '')
      + topLine(p, 'o')
      + `<div class="cd-links">${linksHtml(p, 'o')}</div>${linkAct(p, 'o')}`
      + `<div class="cd-ro-go"><button type="button" class="cd-btn cd-go" data-ui="open" data-at="${esc(p.at)}" data-stop="o:${esc(p.id)}:in">Go in <span aria-hidden="true">&#8250;</span></button></div></div>`;
  }

  // ------------------------------------------------------------------------------------------------ the rail
  // the projects kept in view inside a project: the top level and its parts as a tree, then every other kind, the one in
  // front lit
  function railHtml(front) {
    const A = P(); if (!A) return '';
    const groups = []; let cur = null;
    A.rows.forEach((r, i) => { if (r.depth === 0) { cur = { id: r.id, rows: [] }; groups.push(cur); } if (cur) cur.rows.push([r, i]); });
    const main = new Set(A.main);
    const li = ([r, i]) => {
      const p = entry(r.id); if (!p) return '';
      return `<li class="cd-rail-i d${Math.min(r.depth, 3)}${r.depth === 0 && p.main ? ' main' : ''}${front && front.id === p.id ? ' here' : ''}"><button type="button" data-ui="open" data-at="${esc(p.at)}" data-stop="r:${i}"${front && front.id === p.id ? ' aria-current="page"' : ''}>`
        + `${icon(p.type)}<span>${esc(p.name)}</span></button></li>`;
    };
    const part = (label, gs) => (gs.length ? `<li class="cd-rail-h">${esc(label)}</li>${gs.flatMap((g) => g.rows).map(li).join('')}` : '');
    const top = A.main.map((id) => groups.find((g) => g.id === id)).filter(Boolean), rest = groups.filter((g) => !main.has(g.id));
    const kinds = A.types.map((t) => part(t.type === 'project' ? 'Other projects' : t.many, rest.filter((g) => entry(g.id) && entry(g.id).type === t.type))).join('');
    return `<nav class="cd-rail" aria-label="Projects"><button type="button" class="cd-rail-top" data-ui="line" data-stop="r:top">All projects</button><ul>${part(A.top ? 'Your top level' : 'Main projects', top)}${kinds}</ul></nav>`;
  }

  // ------------------------------------------------------------------------------------------------ inside a project
  function goalHtml(g) {
    const tasksOf = [...g.open, ...g.done];
    return `<section class="cd-goal ${esc(g.state)}" data-goal="${esc(g.id)}">`
      + `<div class="cd-gnum" aria-hidden="true">${g.index + 1}</div>`
      + `<div class="cd-gbody"><header class="cd-gh" data-stop="g:${esc(g.id)}" tabindex="-1"><h3><span class="cd-sr">${esc(g.ord)} goal: </span>${esc(g.title)}</h3>${g.stateWords ? `<span class="cd-pill ${g.state === 'met' ? 'done' : ''}">${esc(g.stateWords)}</span>` : ''}${wait(g)}`
      + `<span class="cd-gfold">${fold('g:' + g.id, 'More for this goal', `<div class="cd-ctl">${controls(g.actions)}</div>`)}</span></header>`
      + (g.metWhen ? `<p class="cd-met"><span class="cd-k">Met when</span> ${esc(g.metWhen)}</p>` : '')
      + conflicts(g.conflicts) + notes(g.notes)
      + (g.results.length ? `<div class="cd-results"><span class="cd-k">Results</span><ul>${g.results.map((t) => `<li>${result(t.result, t.text)} <span class="cd-who-n">${esc(t.ownerName || '')}</span></li>`).join('')}</ul></div>` : '')
      + (tasksOf.length ? tasks(tasksOf) : '<p class="cd-small">No task under this goal yet.</p>')
      + addLine(g.addTask, `Add a task to "${g.title}"`) + '</div></section>';
  }
  function placesHtml(p) {
    if (!p) return '';
    const line = (x) => `<li class="${x.ended ? 'ended' : ''}"><span class="cd-k">${esc(x.kindWords)}${esc(x.roleWords)}</span><span class="cd-path">${esc(x.shown)}</span> ${wait(x)}<span class="cd-ctl">${controls(x.actions)}</span>${conflicts(x.conflicts)}</li>`;
    return `<section class="cd-panel cd-places"><h3 class="cd-sec">Places</h3><p class="cd-small">${esc(p.lead)}</p>` + (p.live.length ? `<ul>${p.live.map(line).join('')}</ul>` : '<p class="cd-small">Nothing yet.</p>')
      + (p.ended.length ? `<p class="cd-small">No longer used:</p><ul>${p.ended.map(line).join('')}</ul>` : '') + (p.add ? `<div class="cd-ctl">${control(p.add)}</div>${form(p.add)}` : '') + '</section>';
  }
  // what waits on a check, gathered from the goals and the tasks under none, each leading to its row
  function readyHtml(p) {
    const all = [...p.goals.flatMap((g) => g.open), ...p.rest.open].filter((t) => t.state === 'ready');
    if (!all.length) return '';
    return `<section class="cd-panel cd-readyb"><h3 class="cd-sec">Ready to check</h3><ul>${all.map((t) => `<li><button type="button" class="cd-jumpb" data-ui="jump" data-key="${esc(t.key)}">${esc(t.text)}</button> `
      + `<span class="cd-who-n">${esc(t.ownerName)}</span></li>`).join('')}</ul></section>`;
  }
  // The page of the project in front, as cards of the line's width (.cd-pcards): the project's own card, then in the room to its
  // right (.cd-pbody, whose two parts only group them) the goals, what is ready to check, the links and the places. Above the
  // cards (.cd-ptop): what waits or was refused, the tabs, and the act that adds a goal.
  function projectHtml() {
    const p = S.view.project, e = (P() && (entryAt(S.path.at(-1)) || Object.values(P().projects).find((x) => x.here))) || null;
    if (!p) return '<p class="cd-none">No project in front.</p>';
    const st = e && e.state;
    const above = status(p.status) + (p.elsewhere ? `<p class="cd-note">${esc(p.elsewhere)}</p>` : '') + (p.gone ? `<p class="cd-note">${esc(p.goneWords)}</p>` : '');
    // the project's own card: its name and counts, what is given of its tasks, its sessions, and at its foot what else it says
    const own = (tasksOf) => `<section class="cd-panel cd-ph"><h1 tabindex="-1" data-stop="h">${esc(p.name)}</h1>`
      + (e ? `<div class="cd-ph-read"><p class="cd-ro-c">${tint(st.taskWords)}</p><p class="cd-ro-c">${tint(st.goalWords)}</p></div>` : '') + tasksOf
      + (e && !p.gone && sessOf(e.id).length ? `<section class="cd-pses"><h3 class="cd-sec">Sessions</h3>${sessions(e.id)}</section>` : '')
      + `<footer class="cd-pfoot">${e ? `<div class="cd-ph-k">${kind(e)}<span class="cd-may">${esc(e.mayWords)}</span></div>${topLine(e, 'n')}` : ''}`
      + `${p.from ? `<p class="cd-src">${esc(p.from)}</p>` : ''}${(p.also || []).map((w) => `<p class="cd-src">${esc(w)}</p>`).join('')}</footer></section>`;
    const page = (top, tasksOf, cards) => `<div class="cd-ptop">${above ? `<div class="cd-pnotes">${above}</div>` : ''}${top}</div><div class="cd-pcards">${own(tasksOf)}${cards ? `<div class="cd-pbody">${cards}</div>` : ''}</div>`;
    if (p.gone) return page('', '', '');
    const linked = e ? `<section class="cd-panel cd-ph-links"><h3 class="cd-sec">Links</h3><div class="cd-links">${linksHtml(e, 'n')}</div>${linkAct(e, 'n')}</section>` : '';
    if (!p.shared) return page('', '', linked);
    // the tab of everyone's tasks is there when the view gives that list for the project in front
    const ev = S.view.everyone && (!e || S.view.everyone.at === e.at) ? S.view.everyone : null;
    if (!ev && S.tab === 'everyone') S.tab = 'goals';
    const tab = (k, words) => `<button type="button" role="tab" data-ui="tab" data-tab="${k}" aria-selected="${S.tab === k}">${words}</button>`;
    let top = `<div class="cd-tabs" role="tablist" aria-label="How to read this project">${tab('goals', esc(p.title))}${ev ? tab('everyone', 'Everyone&#8217;s tasks') : ''}</div>`;
    let main, rest = '';
    if (S.tab === 'everyone') {
      // everyone's tasks of this project, as the view gives them: its sentence, the line that adds a task, the tasks left
      // with a name on each one taken and the goal it serves, and the tasks done; no count of anyone's
      const g = ev.groups[0];
      main = `<section class="cd-panel cd-every"><p class="cd-src">${esc(ev.source)}</p>` + status(ev.status)
        + (g ? (g.add ? addLine(g.add, 'Add a task to this project') : '') + (g.words ? `<p class="cd-small">${esc(g.words)}</p>` : '')
          + (tasks(g.shown, { goal: true }) || `<p class="cd-small">${esc(g.note)}</p>`) + (g.free.length ? tasks(g.free, { goal: true }) : '') : `<p class="cd-small">${esc(ev.empty)}</p>`)
        + (ev.done.length ? `<h3 class="cd-sec">Done</h3>${tasks(ev.done, { goal: true })}` : '') + '</section>';
    } else {
      top += (p.goals.length ? '' : '<p class="cd-small cd-onpage">No goal yet.</p>') + (p.addGoal ? `<div class="cd-addgoal">${control(p.addGoal, 'Add a goal', 'cd-ghost cd-onpage-b')}${form(p.addGoal)}</div>` : '');
      main = `<section class="cd-goals">${p.goals.map(goalHtml).join('')}</section>`;
      rest = `<section class="cd-rest"><h3 class="cd-sec">${p.goals.length ? 'Under no goal' : 'Tasks'}</h3>${tasks([...p.rest.open, ...p.rest.done]) || '<p class="cd-small">No task here.</p>'}${addLine(p.addTask, p.goals.length ? 'Add a task under no goal' : 'Add a task')}</section>`;
    }
    return page(top, rest, `<div class="cd-pmain">${main}</div><aside class="cd-pside">${readyHtml(p)}${linked}${placesHtml(p.places)}</aside>`);
  }

  // ------------------------------------------------------------------------------------------------ the task list
  // the person's own tasks or everyone's; from the home page every project's, from inside a project that project's, with
  // the switch to every project's
  function drawerHtml() {
    const l = S.view.list;
    const shuts = [K.name('overview.tasks'), S.held == null && 'Esc'].filter(Boolean).join(' or ');   // in the window Esc is the window's
    let h = `<header class="cd-dh"><h2>Tasks</h2><button type="button" class="cd-x" data-ui="drawer" aria-label="Close the task list" title="Close${shuts && esc(` (${shuts})`)}">&#215;</button>`;
    if (!l) return h + '</header><p class="cd-small">No list yet.</p>';
    h += `<div class="cd-switch" role="group" aria-label="Whose tasks"><button type="button" data-ui="mine" data-mine="1" aria-pressed="${l.mine}">Mine</button><button type="button" data-ui="mine" data-mine="0" aria-pressed="${!l.mine}">Everyone&#8217;s</button></div>`
      + (S.screen === 'project' && l.at ? `<div class="cd-switch" role="group" aria-label="Which projects"><button type="button" data-ui="here" data-here="1" aria-pressed="${!!l.here}">This project</button><button type="button" data-ui="here" data-here="0" aria-pressed="${!l.here}">Every project</button></div>` : '')
      + `<p class="cd-src">${esc(l.source)}</p></header>` + status(l.status);
    if (l.add) {
      for (const t of l.add.targets) if (t.action) S.actions.set(t.action.id, t.action);
      const cur = l.add.targets.find((t) => t.action && t.action.id === S.target) || l.add.targets.find((t) => t.value === l.add.value) || l.add.targets[0];
      h += `<div class="cd-dadd"><label class="cd-f"><span>Add a task to</span><select data-target>${l.add.targets.map((t) => `<option value="${esc(t.action ? t.action.id : '')}"${t === cur ? ' selected' : ''}>${esc(t.words)}</option>`).join('')}</select></label>`
        + (cur && cur.action ? addLine(cur.action, cur.action.private ? 'Something only you will see' : 'What needs doing') : '') + '</div>';
    }
    const groups = l.groups.filter((g) => !g.quiet);
    h += groups.length ? groups.map((g) => {
      const e = entryAt(g.key);
      const name = e ? `<button type="button" class="cd-glink" data-ui="open" data-at="${esc(e.at)}" data-stop="l:${esc(g.key)}">${icon(e.type)}${esc(g.name)}<span class="cd-arrow" aria-hidden="true">&#8250;</span></button>` : `<span>${esc(g.name)}</span>`;
      const pl = g.places ? `<p class="cd-gplaces">${[...g.places.live, ...g.places.ended].map((x) => `<span class="cd-path${x.ended ? ' ended' : ''}">${esc(x.shown)}</span>`).join(' ')}</p>` : '';
      return `<section class="cd-lgroup${g.private ? ' private' : ''}${g.current ? ' current' : ''}"><h3>${name}${g.also.length ? ` <small>also on ${esc(g.also.join(', '))}</small>` : ''}</h3>`
        + (g.words ? `<p class="cd-small">${esc(g.words)}</p>` : '') + pl + (g.add ? addLine(g.add, 'Add a task here') : '')
        + (g.shown.length ? tasks(g.shown, { own: l.mine }) : `<p class="cd-small">${esc(g.note)}</p>`) + (g.free.length ? `<h4 class="cd-k">Nobody has taken these</h4>${tasks(g.free)}` : '') + '</section>';
    }).join('') : l.quiet && l.quiet.words ? '' : `<p class="cd-small">${esc(l.empty)}</p>`;
    // the view's one sentence for the projects with nothing open; past six names it is folded under their count
    h += !(l.quiet && l.quiet.words) ? '' : l.quiet.names.length > 6
      ? `<details class="cd-quietl"><summary>${l.mine ? 'Nothing of yours is open in' : 'No task is open in'} ${l.quiet.names.length} projects</summary><p>${esc(l.quiet.words)}</p></details>`
      : `<p class="cd-quietl">${esc(l.quiet.words)}</p>`;
    return h + (l.done.length ? `<section class="cd-lgroup done"><h3>Done</h3>${tasks(l.done, { where: true })}</section>` : '');
  }

  // ------------------------------------------------------------------------------------------------ the whole
  // the keys, in one quiet line on the home page: the page's own first (its Queue), then the task list, moving between
  // projects, opening one, and the key that lists the rest
  const kb = (k) => `<kbd>${k}</kbd>`;
  // a press as marks; an action's marks with what it does, or nothing where it has no key; and the two that move along the projects
  const marks = (press) => K.parts(press).map((p) => kb(esc(p))).join('+');
  const inButton = (action) => { const m = marks(K.spelled(action)); return K.parts(K.spelled(action)).length > 1 ? `<span>${m}</span>` : m; };   // a button spaces what it holds
  const sayKey = (action, words) => { const m = marks(K.spelled(action)); return m ? `<span>${m} ${words}</span>` : ''; };
  const alongKeys = (both) => {
    const a = K.parts(K.spelled('workspace.cycle_prev')), b = K.parts(K.spelled('workspace.cycle_next'));
    if (!a.length || !b.length) return sayKey('workspace.cycle_prev', 'the previous project') + sayKey('workspace.cycle_next', 'the next project');
    const with1 = a.slice(0, -1).map((p) => kb(p) + '+').join('');
    return `<span>${a.slice(0, -1).join() === b.slice(0, -1).join() ? with1 + kb(esc(a.at(-1))) + kb(esc(b.at(-1))) : marks(K.spelled('workspace.cycle_prev')) + ' ' + marks(K.spelled('workspace.cycle_next'))} ${both}</span>`;
  };
  const ownKeys = () => pageKeys().map(([k, w]) => `<span>${marks(k)} ${esc(w)}</span>`);
  function keyLine() {
    return `<p class="cd-klist">${[...ownKeys(), sayKey('overview.tasks', 'tasks'), alongKeys('move between projects'),
      `<span>${kb('Enter')} open the one outlined</span>`, sayKey('overview.keys', 'all keys')].join('')}</p>`;
  }
  function barHtml() {
    const A = P(), L = S.view.list, make = (A && A.make) || (L && L.make);
    const crumbs = [`<button type="button" data-ui="line" class="cd-crumb${S.screen === 'line' ? ' on' : ''}">Projects</button>`,
      ...(S.screen === 'project' ? S.path.map((at, i) => { const e = entryAt(at); return `<span class="cd-sep" aria-hidden="true">&#8250;</span><button type="button" data-ui="crumb" data-i="${i}" class="cd-crumb${i === S.path.length - 1 ? ' on' : ''}">${esc(e ? e.name : S.view.project && S.view.project.name)}</button>`; }) : [])];
    // the person's open tasks in every project, whatever the task list was last asked: the page's own count of them (view.yours), or
    // the list's while it is the whole list of the person's
    const V = S.view, n = V.yours != null ? V.yours : L && L.mine && !L.here ? L.open : null;
    return `<div class="cd-bar"><div class="cd-brand"><span class="cd-star" aria-hidden="true"></span>${esc(((A && A.ws) || (L && L.ws) || 'Projects').replace(/^./, (c) => c.toUpperCase()))}</div>`
      + '<div class="cd-bar-page"></div>'
      + `<nav class="cd-crumbs" aria-label="The way you came">${crumbs.join('')}</nav>`
      + `<span class="cd-bar-said" role="status">${S.saidAt === '' ? esc(S.said) : ''}</span>`
      + '<div class="cd-bar-acts">' + (make ? `<div class="cd-make">${control(make, 'New project', 'cd-ghost')}${S.form === make.id ? `<div class="cd-pop">${form(make)}</div>` : ''}</div>` : '')
      + `<button type="button" class="cd-keys-b" data-ui="keys" aria-expanded="${S.keys}" title="Keys${esc(K.hint('overview.keys'))}">?</button>`
      + `<button type="button" class="cd-mine-b${S.drawer ? ' on' : ''}" data-ui="drawer" aria-expanded="${S.drawer}" title="The task list${esc(K.hint('overview.tasks'))}">Tasks${n != null ? `<span class="cd-n">${n}</span>` : ''}${inButton('overview.tasks')}</button></div></div>`
      + (S.keys ? `<div class="cd-keys" role="note"><b>Keys</b> ${ownKeys().join('')}${sayKey('overview.tasks', 'the task list')}${alongKeys('the previous or next project')}`
        + `<span>${kb('&#8592;')}${kb('&#8593;')}${kb('&#8594;')}${kb('&#8595;')} move</span><span>${kb('Enter')} go in</span>${S.held == null ? `<span>${kb('Esc')} back, or close</span>` : `<span>${kb('Backspace')} back, or close</span><span>${kb('Esc')} to the tree of projects</span>`}${sayKey('overview.new_task', 'new task')}${sayKey('overview.task_done', 'done')}${sayKey('overview.keys', 'these keys')}`
        + `${A && A.rule ? `<p>${esc(A.rule)}</p>` : ''}${Object.entries((A && A.terms) || {}).filter(([k]) => k !== 'main').map(([, w]) => `<p>${esc(w)}</p>`).join('')}</div>` : '');
  }
  function draw(view) {
    const itemAt = itemPlace(!!view);
    if (view) S.view = { projects: view.projects || null, project: view.project || null, list: view.list || null, everyone: view.everyone || null, tops: view.tops || null, yours: view.yours ?? null };
    S.actions = new Map();
    // what a person typed, and where they were, survive a draw
    const keep = new Map([...root.querySelectorAll('[data-in]')].filter((e) => !(S.clear && e.dataset.in.startsWith(S.clear + ':'))).map((e) => [e.dataset.in, e.type === 'checkbox' ? e.checked : e.value]));
    const fe = document.activeElement && root.contains(document.activeElement) ? document.activeElement : null;
    const focusSel = fe ? (fe.dataset.in ? `[data-in="${CSS.escape(fe.dataset.in)}"]` : fe.dataset.stop ? `[data-stop="${CSS.escape(fe.dataset.stop)}"]` : fe.dataset.act ? `[data-act="${CSS.escape(fe.dataset.act)}"]` : fe.dataset.ui ? `[data-ui="${CSS.escape(fe.dataset.ui)}"]${fe.dataset.at ? `[data-at="${CSS.escape(fe.dataset.at)}"]` : ''}` : '') : '';
    // where the page named a goal or a task, a control that goes with the act it did (Take it) leaves the keys on its task
    const rowOf = S.item && fe ? (stopOf(fe) || { dataset: {} }).dataset.stop : '';
    const scrolls = [...root.querySelectorAll('[data-scroll]')].map((e) => [e.dataset.scroll, e.scrollTop, e.scrollLeft]);
    const was = { key: (root.querySelector('.cd-ro-in .cd-ro') || { dataset: {} }).dataset.for || '', point: (root.querySelector('.cd-ro-slot .cd-ro') || { dataset: {} }).dataset.for || '' };
    if (S.screen === 'project' && P() && S.path.length && !entryAt(S.path.at(-1))) { S.screen = 'line'; S.path = []; }
    // a project the page brought to the front by itself joins the way walked
    const hereE = P() && Object.values(P().projects).find((x) => x.here);
    if (S.screen === 'project' && hereE && S.path.at(-1) !== hereE.at) S.path.push(hereE.at);
    if (S.key && !entry(S.key.id)) S.key = null;
    if (S.point && !entry(S.point.id)) S.point = null;
    const front = S.screen === 'project' ? entryAt(S.path.at(-1)) || hereE : null;
    // the project last selected on the line: the one marked there, or the one the way into the project in front starts from
    const chosen = S.mark || (S.screen === 'project' && P() && (entryAt(S.path[0]) || {}).id); if (chosen && P() && P().main.includes(chosen)) S.last = chosen;
    root.dataset.screen = S.screen;
    if (S.tab === 'everyone' && !S.found && !S.moved && itemGoal()) S.tab = 'goals';   // the page named a goal, whose card is on that tab
    const own = barEls(), ownFocus = own.includes(fe) ? fe : null;
    root.innerHTML = barHtml()
      + `<div class="cd-stage"><div class="cd-scroll" data-scroll="line"><div class="cd-lscreen">${lineHtml()}</div></div>`
      + `<div class="cd-proj">${S.column ? railHtml(front) : ''}<div class="cd-surface" data-scroll="project">${projectHtml()}</div></div>`
      + `<aside class="cd-drawer${S.drawer ? ' open' : ''}" aria-label="Tasks" data-scroll="drawer" tabindex="-1"${S.drawer ? '' : ' hidden'}>${drawerHtml()}</aside></div>`;
    // the page's own elements keep their place at the bar's start, and the keys if they were on one of them
    const slot = root.querySelector('.cd-bar-page'); if (slot) slot.append(...own);
    if (ownFocus) ownFocus.focus({ preventScroll: true });
    layout();
    for (const e of root.querySelectorAll('[data-in]')) if (keep.has(e.dataset.in)) { if (e.type === 'checkbox') e.checked = keep.get(e.dataset.in); else e.value = keep.get(e.dataset.in); }
    S.clear = '';
    for (const [k, top, left] of scrolls) { const e = root.querySelector(`[data-scroll="${k}"]`); if (e && !S.back) { e.scrollTop = top; e.scrollLeft = left; } }
    showFocus(was);
    if (S.form && !S.actions.has(S.form)) S.form = '';
    const target = S.back ? root.querySelector(S.back) : focusSel ? root.querySelector(focusSel) || (rowOf && root.querySelector(`[data-stop="${CSS.escape(rowOf)}"]`)) : null;
    S.back = '';
    if (target && visible(target)) target.focus({ preventScroll: !!focusSel && !S.back });
    // the home page opens with the keys on the leftmost project: when nothing has the keys and no project is remembered
    // as theirs (a drawer that closes gives them back to that one), its card is outlined
    const held = document.activeElement;
    if (S.take && S.screen === 'line' && !S.drawer && !S.key && (!held || held === document.body || held === document.documentElement)) {
      const first = root.querySelector('.cd-line .cd-card .cd-name');
      if (first) { S.keyed = true; first.focus({ preventScroll: true }); }
    }
    // the page said the keys are here, the person works with them, and a draw left them on nothing (the element they were on
    // is gone, or this is the first draw since the page said so): the cursor again, once whatever drew has placed its own focus
    if (S.held === true && S.keyed) queueMicrotask(() => { const h = document.activeElement; if (S.held === true && S.keyed && (!h || h === document.body || h === document.documentElement)) takeKeys(true); });
    markCard(); seek(); seekItem(itemAt);
    markKeys();
    root.dataset.drawn = String((+root.dataset.drawn || 0) + 1);   // the page's own mark that a draw has ended, for a check to wait on
  }
  const barEls = () => (Array.isArray(host.bar) ? host.bar : []).filter((e) => e && e.nodeType === 1);
  // the line and a project use the room the drawers leave: the page's own on the left, the task list on the right; where
  // that would leave the line less than ROOM, a drawer lies over it instead
  function layout() {
    const W = root.clientWidth || window.innerWidth;
    let l = S.left || 0, r = S.drawer ? Math.min(DRAWER_W, W) : 0;
    if (W - l - r < ROOM) { if (W - l >= ROOM) r = 0; else if (W - r >= ROOM) l = 0; else l = r = 0; }
    root.style.setProperty('--cd-l', `${l}px`); root.style.setProperty('--cd-r', `${r}px`);
  }


  // ------------------------------------------------------------------------------------------------ focus on the line
  // Two projects can be in focus on the line: the one the keys are on (S.key) and the one the pointer rests on (S.point).
  // The project in focus (the pointer's, else the keys') marks each project it depends on, dashed, wherever it is drawn,
  // with the words "needed by" and its name. The keys' project has its readout in the line itself, beside its card (or
  // after its name below), so that it covers no card: the cards after it move aside. The pointer's has its readout over
  // the page beside it, and nothing moves under the pointer, so that a click begun on one thing ends on the same thing.
  const lscreen = () => root.querySelector('.cd-lscreen');
  const nodeAt = (stop) => { const l = lscreen(); return l && stop ? l.querySelector(`.cd-node[data-stop="${CSS.escape(stop)}"]`) : null; };
  const firstNode = (id) => { const l = lscreen(); return l && (l.querySelector(`.cd-name[data-pid="${CSS.escape(id)}"]`) || l.querySelector(`.cd-sub:not(.again) > .cd-sub-b[data-pid="${CSS.escape(id)}"], .cd-chip-b[data-pid="${CSS.escape(id)}"], .cd-node[data-pid="${CSS.escape(id)}"]`)); };
  const keyEl = () => (S.key ? nodeAt(S.key.stop) || firstNode(S.key.id) : null);
  // the project an element on the line belongs to: a project's own name, or the card or the row below it is on; the
  // controls of the keys' readout belong to the readout's project
  function keyNode(e) {
    const l = lscreen(); if (!e || !e.closest || !l || !l.contains(e)) return null;
    if (e.closest('.cd-ro')) return e.closest('.cd-ro-in') ? keyEl() : null;
    const n = e.closest('.cd-node'); if (n) return n;
    const c = e.closest('.cd-card'); if (c) return c.querySelector('.cd-name');
    const r = e.closest('.cd-chip-r'); return r ? r.querySelector('.cd-chip-b') : null;
  }
  // what the blue outline goes around: a project's card, or the row or button that stands for it
  const outlined = (n) => (n.matches('.cd-name') ? n.closest('.cd-card') : n.matches('.cd-chip-b') ? n.closest('.cd-chip-r') : n);
  function setFocus(id, by, el) {
    const at = id && el ? { id, stop: el.dataset.stop } : null;
    if (by === 'key') { if (S.key && at && S.key.stop === at.stop) return; S.key = at; }
    else {
      if (S.form && root.querySelector('.cd-ro-slot [data-form]') && id !== (S.point && S.point.id)) return;   // a link form is open in the readout: it keeps the focus
      if (S.point && at && S.point.stop === at.stop) return;
      S.point = at;
    }
    if (S.form && !root.querySelector(`.cd-bar [data-form="${CSS.escape(S.form)}"], .cd-drawer [data-form="${CSS.escape(S.form)}"]`)) S.form = '';
    showFocus();
  }
  function showFocus(was = {}) {
    const l = lscreen(); if (!l) return;
    for (const x of l.querySelectorAll('.cd-on, .cd-dep, .cd-up')) { x.classList.remove('cd-on', 'cd-dep', 'cd-up'); delete x.dataset.by; }
    for (const x of l.querySelectorAll('.cd-ro-in')) x.remove();
    const slot = l.querySelector('.cd-ro-slot'); if (slot) slot.innerHTML = '';
    const line = S.screen === 'line';
    const kp = line && S.key ? entry(S.key.id) : null, kel = kp && keyEl();
    const pp = line && S.point ? entry(S.point.id) : null, pel = pp && (nodeAt(S.point.stop) || firstNode(pp.id));
    const restore = (box) => { for (const e of box.querySelectorAll('[data-in]')) { const k = keepIn.get(e.dataset.in); if (k !== undefined) e.value = k; } };
    // the keys' readout, in the line after the card (or the name below) it belongs to: not drawn (PANEL), the card says it
    if (PANEL && kp && kel) {
      const after = kel.closest('.cd-slot') || kel.closest('.cd-chip');
      const wrap = document.createElement(after.tagName === 'LI' ? 'li' : 'div');
      wrap.className = 'cd-ro-in'; wrap.setAttribute('role', 'none'); wrap.innerHTML = readoutHtml(kp);
      after.after(wrap);
      if (was.key === kp.id) wrap.firstElementChild.classList.add('cd-still');
      restore(wrap);
    }
    // the pointer's readout, over the page, unless the keys' readout already says it
    if (PANEL && pp && pel && slot && !(kp && kel && kp.id === pp.id)) {
      slot.innerHTML = readoutHtml(pp);
      const ro = slot.firstElementChild;
      if (was.point === pp.id) ro.classList.add('cd-still');
      restore(slot);
      place(pel, ro);
    }
    // the marks, of the pointer's project, else the keys'
    const [p, el] = pp && pel ? [pp, pel] : kp && kel ? [kp, kel] : [null, null];
    l.classList.toggle('cd-focusing', !!el);
    if (!p) return;
    if (el === pel) { el.classList.add('cd-on'); const c = el.closest('.cd-card, .cd-chip'); if (c) c.classList.add('cd-up'); }
    // the words "needed by" are drawn over the thing, from its data-by, so that nothing under the pointer moves
    for (const x of p.dependsOn) for (const n of l.querySelectorAll(`.cd-node[data-pid="${CSS.escape(x.id)}"]`)) { n.classList.add('cd-dep'); n.dataset.by = p.name; }
  }
  const keepIn = new Map();   // a choice made in a readout's form, kept while the readout is drawn again
  // the pointer's readout stands beside the element it rests on, on the side of its card with room in the window, its top
  // at the element's, kept inside what the window shows
  function place(el, ro) {
    const sc = root.querySelector('.cd-scroll'), l = lscreen(); if (!sc || !l || !ro || !el) return;
    const L = l.getBoundingClientRect(), V = sc.getBoundingClientRect(), box = (el.closest('.cd-card') || el.closest('.cd-chip') || el).getBoundingClientRect(), at = el.getBoundingClientRect();
    const w = ro.offsetWidth, pad = 10, maxH = V.height - 2 * pad;
    if (ro.offsetHeight > maxH) { ro.style.maxHeight = `${maxH}px`; ro.classList.add('scrolls'); }
    const h = ro.offsetHeight, room = { right: V.right - box.right, left: box.left - V.left };
    let x = room.right >= w + 2 * pad || room.right >= room.left ? box.right + pad : box.left - w - pad;
    x = Math.max(V.left + pad, Math.min(x, V.right - w - pad));
    const y = Math.max(V.top + pad, Math.min(at.top - 6, V.bottom - h - pad));
    ro.style.left = `${(x - L.left).toFixed(0)}px`; ro.style.top = `${(y - L.top).toFixed(0)}px`;
  }
  // what stands on the line for the project the page marked: its card, or its row among the other projects below; its name takes the keys
  // where the page beside a tree says that none is chosen (S.any), the card of the project last selected, else the leftmost
  const cardOf = (id) => id && root.querySelector(`.cd-line .cd-card[data-pid="${CSS.escape(id)}"]`);
  // inside a project, the goal's card or the task's row the page named there (S.item)
  const markedCard = () => (S.screen !== 'line' ? itemEl() : S.mark ? cardOf(S.mark) || ((b) => b && b.closest('.cd-chip-r'))(root.querySelector(`.cd-quiet .cd-chip-b[data-pid="${CSS.escape(S.mark)}"]`))
    : S.any && !S.take ? cardOf(S.last) || root.querySelector('.cd-line .cd-card') : null);
  const markedStop = () => { const c = markedCard(); return c && (c.matches('.cd-task') ? c : c.querySelector('.cd-name, .cd-chip-b, .cd-gh')); };   // what takes the keys for it
  // the goal the page named, where the project in front is its own and holds it, not dropped; and the element of the goal or the task named
  const itemHere = () => !!S.item && S.screen === 'project' && S.path.at(-1) === S.item.at;
  const itemGoal = () => (itemHere() && S.item.goal && ((S.view.project && S.view.project.goals) || []).find((g) => g.id === S.item.goal && g.state !== 'dropped')) || null;
  const itemEl = () => (!itemHere() ? null : S.item.task ? root.querySelector(`.cd-surface .cd-task[data-task="${CSS.escape(S.item.task)}"]`)
    : itemGoal() && root.querySelector(`.cd-surface .cd-goal[data-goal="${CSS.escape(S.item.goal)}"]`));
  // the project the page marked: its card or its row carries the blue outline while the keys are on no project here
  function markCard() {
    for (const x of root.querySelectorAll('.cd-marked')) { x.classList.remove('cd-marked'); x.removeAttribute('aria-current'); }
    const c = markedCard();
    if (c) { c.classList.add('cd-marked'); c.setAttribute('aria-current', 'true'); }
  }
  // what a show asked the line to scroll to (the marked card, or the part headed "Other projects you can see"), done once it
  // is drawn; a show made before any project was read waits for the first draw that holds them
  function seek() {
    if (!S.seek || S.screen !== 'line') return;
    const sc = root.querySelector('.cd-scroll');
    let to = null;
    if (S.seek === 'mark') to = markedStop();
    else to = root.querySelector('.cd-quiet');
    if (to && sc) {
      if (S.seek === 'mark') bringIntoView(to);
      else sc.scrollTop += to.getBoundingClientRect().top - sc.getBoundingClientRect().top;
    }
    if (to || P()) S.seek = '';
  }
  // Before a draw: notes whether the person has scrolled since the skin last set the page's place (S.moved), and answers where the named goal
  // or task stands in what the window shows; null where there is none, or the draw is of no new answer of the view (fresh)
  const scrolled = (s) => { if (s && itemHere() && s.getClientRects().length && Math.abs(s.scrollTop - S.itemTop) > 1) S.moved = true; };
  function itemPlace(fresh) {
    const s = S.item && root.querySelector('.cd-surface'), e = s && itemEl(); scrolled(s);
    return fresh && e ? e.getBoundingClientRect().top - s.getBoundingClientRect().top : null;
  }
  // After it: a goal or a task just named, or just come into the record, is brought into sight and takes the keys where they are here;
  // one that a new answer put elsewhere is followed (was: where it stood); and neither once the person has scrolled or moved
  function seekItem(was) {
    const s = S.item && root.querySelector('.cd-surface'), e = s && itemEl();
    if (e && !S.found) {
      const ae = document.activeElement, free = !ae || ae === document.body || ae === document.documentElement, writes = !free && ae.matches(WRITES);
      if (writes && S.held && s.contains(ae)) S.moved = true;   // the person writes on this page: the field keeps the keys and its place
      if (!S.moved) { bringIntoView(e); if (S.held && !writes && (free || root.contains(ae))) { S.keyed = true; markedStop().focus({ preventScroll: true }); } }
    } else if (e && was !== null && !S.moved && Math.abs(e.getBoundingClientRect().top - s.getBoundingClientRect().top - was) > 1) bringIntoView(e);
    S.found = !!e;
    if (s) S.itemTop = s.scrollTop;
  }
  // the blue outline: around the project the keys are on, while they are on the line; at most one. Inside a project where the page named a
  // goal or a task: around the task's row or the goal's card the keys are in, and around the named one only while they are in nothing here
  function markKeys() {
    for (const x of root.querySelectorAll('.cd-kb')) x.classList.remove('cd-kb');
    root.classList.remove('cd-keyed');
    if (S.screen !== 'line') {
      const ae = document.activeElement;
      if (!(S.keyed || S.held) || !ae || !root.contains(ae) || !itemEl()) return;
      const on = ae.closest('.cd-surface .cd-task') || ae.closest('.cd-surface .cd-goal');
      if (on) on.classList.add('cd-kb');
      root.classList.add('cd-keyed');
      return;
    }
    if (!S.keyed) return;
    const ae = document.activeElement, l = lscreen();
    if (!ae || !l || !l.contains(ae)) return;
    const dep = ae.closest('.cd-dep-b'), n = dep || keyNode(ae), t = n && (dep || outlined(n));
    if (t) { t.classList.add('cd-kb'); root.classList.add('cd-keyed'); }
  }
  // the line scrolls so that an element on it is in view: a card from its top, with the keys' readout beside it when
  // both fit, and anything else whole where it can be; and a project's page, where the element is not whole in view already
  function bringIntoView(el) {
    const sc = el && el.closest('.cd-scroll, .cd-surface'); if (!sc || !root.contains(sc)) return;
    const V = sc.getBoundingClientRect(), pad = 16, card = el.closest('.cd-card, .cd-chip') || el;
    const holder = el.closest('.cd-slot, .cd-chip'), next = holder && holder.nextElementSibling, ro = next && next.classList.contains('cd-ro-in') ? next : null;
    const a = card.getBoundingClientRect(), right = ro ? Math.max(a.right, ro.getBoundingClientRect().right) : a.right, e = el.getBoundingClientRect();
    if (sc.matches('.cd-surface') && e.top >= V.top && e.bottom <= V.bottom) return;
    const across = right - a.left + 2 * pad <= V.width ? (a.left < V.left + pad ? a.left - V.left - pad : right > V.right - pad ? right - V.right + pad : 0)
      : a.left - V.left - pad;
    const top = el.matches('.cd-name') ? a.top : e.top, bottom = el.matches('.cd-name') ? Math.min(a.bottom, a.top + 120) : e.bottom;
    const down = top < V.top + pad ? top - V.top - pad : bottom > V.bottom - pad ? Math.min(top - V.top - pad, bottom - V.bottom + pad) : 0;
    if (across || down) sc.scrollBy({ left: across, top: down });
    const ro2 = root.querySelector('.cd-ro-slot .cd-ro'), pel = S.point && (nodeAt(S.point.stop) || firstNode(S.point.id));
    if (ro2 && pel) place(pel, ro2);
  }

  // ------------------------------------------------------------------------------------------------ moving
  const visible = (e) => !!e && !e.closest('[hidden]') && e.getClientRects().length > 0;
  // from one project to another inside: the surface steps aside and the next comes forward
  function step() {
    const s = root.querySelector('.cd-surface');
    if (s && s.animate && !REDUCED()) s.animate([{ opacity: 0, transform: 'translateX(1.2em)' }, { opacity: 1, transform: 'none' }], { duration: 220, easing: 'ease-out' });
  }
  // where the keys were on the line when a project was opened from it, to come back to
  function lineStop() {
    const ae = document.activeElement, l = lscreen();
    if (!ae || !l || !l.contains(ae)) return '';
    if (ae.closest('.cd-ro-in')) return S.key ? S.key.stop : '';
    const n = ae.closest('.cd-dep-b') || keyNode(ae);
    return n ? n.dataset.stop : '';
  }
  function open(at, jump = '') {
    if (!at) return;
    if (S.screen === 'project' && S.path.at(-1) === at) { if (jump) jumpTo(jump); return; }
    const fromLine = S.screen === 'line';
    if (fromLine) { S.lineAt = lineStop(); S.path = []; }
    S.path.push(at); S.screen = 'project'; S.tab = 'goals'; S.form = ''; S.point = null;
    S.back = jump ? '' : '.cd-surface h1';
    S.own = true; if (host.open) host.open(at);
    draw();
    toTop(); step();
    if (jump) jumpTo(jump);
  }
  function jumpTo(key) {
    const row = root.querySelector(`.cd-goals [data-task="${CSS.escape(key)}"], .cd-rest [data-task="${CSS.escape(key)}"]`);
    if (row) { row.scrollIntoView({ block: 'center' }); row.focus({ preventScroll: true }); row.classList.add('flash'); }
  }
  const toTop = () => { const s = root.querySelector('.cd-surface'); if (s) s.scrollTop = 0; };
  // back on the line, the project come from is in view; with the keys, they are on it again, outlined, with its readout
  function toLine(fromAt) {
    S.screen = 'line'; S.path = []; S.form = ''; S.back = ''; S.point = null; S.key = null; S.sel = '';
    const e = fromAt && entryAt(fromAt), at = S.lineAt; S.lineAt = '';
    if (S.view.list && S.view.list.here && host.ask) host.ask({ here: false });   // the task list is every project's again
    draw();
    const l = lscreen(), el = (at && l && l.querySelector(`[data-stop="${CSS.escape(at)}"]`)) || (e && firstNode(e.id));
    if (el && S.keyed) el.focus({ preventScroll: true });
    if (el) bringIntoView(el);
    // the page is told where the keys rest after the return: the card they are on, closed, or, on no card, the line itself
    // (the move of the focus above has told it already when the person's own key brought them back onto a card)
    if (S.sel || !host.select) return;
    const c = el && S.keyed ? el.closest('.cd-line .cd-card') : null;
    if (c) { S.sel = c.dataset.pid; host.select(S.sel, false); } else host.select('', false);
  }
  function back() {
    if (S.screen !== 'project') return;
    const from = S.path.pop();
    if (!S.path.length) return toLine(from);
    S.form = ''; S.back = '.cd-surface h1';
    S.own = true; if (host.open) host.open(S.path.at(-1));
    draw(); toTop(); step();
  }
  // the stops a person moves among with the arrows: in the drawer when they are in it, else on the screen in front
  function stops() {
    const inDrawer = S.drawer && root.querySelector('.cd-drawer').contains(document.activeElement);
    const inRo = !inDrawer && document.activeElement && document.activeElement.closest && document.activeElement.closest('.cd-ro');
    const scope = inDrawer ? root.querySelector('.cd-drawer') : inRo || root.querySelector(S.screen === 'line' ? '.cd-lscreen' : '.cd-proj');
    return [...scope.querySelectorAll('[data-stop]')].filter((e) => visible(e) && (inRo || S.screen !== 'line' || !e.closest('.cd-ro')));
  }
  function move(dir) {
    const all = stops(); if (!all.length) return;
    const ae = document.activeElement, cur = (ae && ae.closest && ae.closest('[data-stop]')) || (ae && root.contains(ae) && visible(ae) ? ae : null);
    const show = (e) => { e.focus({ preventScroll: true }); if (S.screen === 'line' && !e.closest('.cd-drawer')) bringIntoView(e); else e.scrollIntoView({ block: 'nearest', inline: 'nearest' }); };
    if (!cur) { show((S.screen !== 'line' && markedStop()) || all[0]); return; }
    const a = cur.getBoundingClientRect(), ax = a.left + a.width / 2, ay = a.top + a.height / 2;
    // the nearest stop that way, preferring one in the same row (left, right) or column (up, down) as the one in focus
    let best = null, bestD = Infinity;
    const vert = dir === 'down' || dir === 'up';
    for (const el of all) {
      if (el === cur || el.contains(cur) || cur.contains(el)) continue;
      const b = el.getBoundingClientRect(), dx = b.left + b.width / 2 - ax, dy = b.top + b.height / 2 - ay;
      const ok = dir === 'down' ? dy > 4 : dir === 'up' ? dy < -4 : dir === 'right' ? dx > 4 : dx < -4;
      if (!ok) continue;
      const gap = Math.max(0, dir === 'down' ? b.top - a.bottom : dir === 'up' ? a.top - b.bottom : dir === 'right' ? b.left - a.right : a.left - b.right);
      const inLine = vert ? b.left < a.right && b.right > a.left : b.top < a.bottom && b.bottom > a.top;
      const across = vert ? Math.abs(dx) : Math.abs(dy);
      const d = (inLine ? 0 : 1e5) + gap + across * (inLine ? 0.2 : 2);
      if (d < bestD) { bestD = d; best = el; }
    }
    if (best) show(best);
  }
  // the previous or next top-level project, its card outlined and in view; from the
  // first, back to the last, and from the last to the first; with none outlined, the first (or the last)
  function moveTop(dir) {
    const names = [...root.querySelectorAll('.cd-line .cd-card .cd-name')]; if (!names.length) return;
    const n = keyNode(document.activeElement), card = n && n.closest('.cd-line .cd-card'), i = card ? names.indexOf(card.querySelector('.cd-name')) : -1, k = names.length;
    const to = names[i < 0 ? (dir > 0 ? 0 : k - 1) : (i + dir + k) % k];
    S.keyed = true;
    to.focus({ preventScroll: true });
    bringIntoView(to);
  }
  function newTask() {
    if (S.screen === 'project' && S.tab === 'goals') {
      const g = document.activeElement && document.activeElement.closest('.cd-goal, .cd-rest');
      const f = (g || root.querySelector('.cd-surface')).querySelector('.cd-add input[type=text]');
      if (f) { f.focus(); f.scrollIntoView({ block: 'nearest' }); return; }
    }
    if (S.screen === 'project') { const f = root.querySelector('.cd-surface .cd-add input[type=text]'); if (f) { f.focus(); return; } }
    setDrawer(true); const f = root.querySelector('.cd-drawer .cd-add input[type=text]'); if (f) f.focus();
  }
  // close the open form, and give the keys back to the control that opened it
  function closeForm() {
    const was = S.form; S.form = ''; keepIn.clear(); draw();
    const c = was && root.querySelector(`[data-act="${CSS.escape(was)}"]:not([data-submit])`); if (c) c.focus();
  }
  let before = '', beforeEl = null;   // where the keys were when the list opened (a stop of the skin's, or an element of the page's own), to come back to
  // the task list, on the right: from the line, every project's; from inside a project, that project's, with the switch to
  // every project's. It opens on the person's own tasks.
  function setDrawer(on) {
    if (on && !S.drawer) {
      const ae = document.activeElement, b = ae && ae.closest && ae.closest('[data-stop]');
      before = b && root.contains(b) && !b.closest('.cd-drawer') ? b.dataset.stop : '';
      beforeEl = ae && ae !== document.body && !root.contains(ae) ? ae : null;
    }
    S.drawer = on;
    const l = S.view.list, here = S.screen === 'project';
    if (on && host.ask && l && (!l.mine || !!l.here !== here)) host.ask({ mine: true, here });
    draw();
    if (on) { const f = root.querySelector('.cd-drawer [data-stop]') || root.querySelector('.cd-drawer'); if (f) f.focus({ preventScroll: true }); }   // a field would take the letter keys
    else {
      const b = (before && root.querySelector(`[data-stop="${CSS.escape(before)}"]`)) || (beforeEl && beforeEl.isConnected && visible(beforeEl) ? beforeEl : null) || root.querySelector('.cd-mine-b');
      if (b) b.focus({ preventScroll: !!beforeEl }); before = ''; beforeEl = null;
    }
    if (S.screen === 'line') bringIntoView(keyEl());   // the line has a new width: the keys' project stays in view
  }

  // ------------------------------------------------------------------------------------------------ sending
  function entered(a, formEl) {
    const out = {};
    for (const k of keysOf(a)) { const e = formEl && formEl.querySelector(`[data-in="${CSS.escape(a.id + ':' + k)}"]`); if (e) out[k] = e.type === 'checkbox' ? e.checked : e.value; }
    return out;
  }
  async function go(a, values, line = false) {
    if (S.busy) return;
    if (a.name === 'link.make' && !values.link) {   // nothing chosen yet: nothing is sent
      S.said = 'Choose what it is part of or depends on, then Link.'; S.saidAt = a.id; S.saidBad = true;
      const at = root.querySelector(`[data-form="${CSS.escape(a.id)}"] .cd-said`); if (at) { at.textContent = S.said; at.classList.add('bad'); }
      const sel = root.querySelector(`[data-in="${CSS.escape(a.id + ':link')}"]`); if (sel) sel.focus();
      return;
    }
    S.busy = true; S.said = ''; S.saidAt = a.id; S.saidBad = false;
    // where the keys were, so that they stay near if the control that sent goes away (a task taken, a card moved)
    const near = document.activeElement && root.contains(document.activeElement) && document.activeElement.closest('[data-stop]');
    const anchor = near ? near.dataset.stop : '';
    const isTop = a.name.startsWith('top.'), byKeys = S.keyed;
    // where taking a card off leaves the keys: the card that now stands where it stood, so that a person working with keys
    // can go on
    const lineAt = isTop && document.activeElement ? [...root.querySelectorAll('.cd-line .cd-name')].indexOf((document.activeElement.closest('.cd-card') || {}).querySelector?.('.cd-name')) : -1;
    let r;
    try { r = await host.send({ name: a.name, item: a.item, ...(a.under ? { under: a.under } : {}) }, values); } finally { S.busy = false; }
    if (r && r.ok) { if (S.form === a.id) S.form = ''; if (line) S.clear = a.id; S.said = r.words || ''; keepIn.clear(); if (!line) S.saidAt = ''; }   // a closed form's outcome is said in the bar
    else { S.said = (r && (r.why || r.error)) || ''; S.saidBad = true; }
    if (isTop && r && r.ok) { S.point = null; S.key = null; }   // the line changed: the readouts are put away
    draw();
    const at = S.said && root.querySelector(`[data-form="${CSS.escape(a.id)}"] .cd-said`);
    if (at) at.textContent = S.said; else if (S.said && host.toast) host.toast(S.said);
    if (line && r && r.ok) { const f = root.querySelector(`[data-in="${CSS.escape(a.id + ':title')}"]`); if (f) f.focus(); return; }
    // a project put at the top level: its card is brought into view, with the keys on it, outlined
    if (a.name === 'top.put' && r && r.ok) {
      const card = root.querySelector(`.cd-line .cd-name[data-pid="${CSS.escape(a.item)}"]`);
      if (card) { S.keyed = true; card.focus({ preventScroll: true }); bringIntoView(card); markKeys(); }
      return;
    }
    // after a move on the line, the keys stay on the same act of the card that moved, and the card is in view
    const moved = isTop && r && r.ok && a.name !== 'top.off' && root.querySelector(`[data-act="${CSS.escape(a.id)}"]`);
    if (moved) { moved.focus({ preventScroll: true }); bringIntoView(moved.closest('.cd-card') ? moved.closest('.cd-card').querySelector('.cd-name') : moved); markKeys(); return; }
    if (isTop && r && r.ok) {
      if (!byKeys || lineAt < 0) return;   // taken off with the pointer: the page stays as it is, and the bar says what changed
      const all = [...root.querySelectorAll('.cd-line .cd-name')], to = all[Math.min(lineAt, all.length - 1)];
      if (to) { to.focus({ preventScroll: true }); bringIntoView(to); }
      return;
    }
    if (anchor !== null && !root.contains(document.activeElement)) {
      const to = (anchor && root.querySelector(`[data-stop="${CSS.escape(anchor)}"]`)) || root.querySelector(`[data-act="${CSS.escape(a.id)}"]:not([data-submit])`)
        || (S.screen === 'project' ? root.querySelector('.cd-surface h1') : keyEl());
      if (to && visible(to)) to.focus({ preventScroll: true });
    }
  }

  // ------------------------------------------------------------------------------------------------ the person's hands
  root.addEventListener('click', (e) => {
    const t = e.target;
    // an act offered inside a card's task (Take it) is that act, not the way into the task's project
    const inner = t.closest('[data-act]');
    const ui = inner && inner.closest('[data-ui="task"]') ? null : t.closest('[data-ui]');
    if (ui) {
      const k = ui.dataset.ui;
      if (k === 'open') { e.stopPropagation(); if (S.drawer && root.querySelector('.cd-drawer').contains(ui)) S.drawer = false; open(ui.dataset.at); return; }
      if (k === 'task') { if (t.closest('a, button, input')) return; open(ui.dataset.at, ui.dataset.key); return; }
      if (k === 'line') return toLine(S.path.at(-1));
      if (k === 'crumb') { const i = +ui.dataset.i; if (i < S.path.length - 1) { S.path = S.path.slice(0, i + 1); S.own = true; if (host.open) host.open(S.path.at(-1)); draw(); toTop(); } return; }
      if (k === 'tab') { S.tab = ui.dataset.tab; S.form = ''; draw(); return; }
      if (k === 'session') { if (host.enter) host.enter(ui.dataset.session); return; }
      if (k === 'drawer') return setDrawer(!S.drawer);
      if (k === 'mine') { if (host.ask) host.ask({ mine: ui.dataset.mine === '1' }); return; }
      if (k === 'here') { if (host.ask) host.ask({ here: ui.dataset.here === '1' }); return; }
      if (k === 'keys') { S.keys = !S.keys; draw(); return; }
      if (k === 'cancel') return closeForm();
      if (k === 'quiet') { const q = root.querySelector('.cd-quiet'); if (q) { q.scrollIntoView({ block: 'start', behavior: REDUCED() ? 'auto' : 'smooth' }); const f = q.querySelector('[data-stop]'); if (f) f.focus({ preventScroll: true }); } return; }
      if (k === 'fold') { const f = ui.dataset.fold; if (S.folds.has(f)) S.folds.delete(f); else S.folds.add(f); draw(); return; }
      if (k === 'jump') { jumpTo(ui.dataset.key); return; }
      return;
    }
    const sub = t.closest('[data-submit]');
    if (sub) { const f = sub.closest('[data-form]'), a = f && S.actions.get(f.dataset.form); if (a) go(a, entered(a, f), f.hasAttribute('data-line')); return; }
    const c = t.closest('[data-act]');
    if (c) {
      const a = S.actions.get(c.dataset.act); if (!a) return;
      if (c.type === 'checkbox' && c.dataset.flag) { e.preventDefault(); go(a, { [c.dataset.flag]: !a.inputs[c.dataset.flag].value }); return; }
      if (c.type === 'checkbox') { e.preventDefault(); go(a, {}); return; }
      if (SEND_AT_ONCE(a)) { go(a, {}); return; }
      S.form = S.form === a.id ? '' : a.id; S.said = ''; keepIn.clear(); draw();
      const f = root.querySelector(`[data-form="${CSS.escape(a.id)}"] select, [data-form="${CSS.escape(a.id)}"] input, [data-form="${CSS.escape(a.id)}"] [data-submit]`); if (f) f.focus();
      return;
    }
    // a click on the open page lets the projects in focus go
    if (S.screen === 'line' && !t.closest('.cd-ro, .cd-node') && t.closest('.cd-scroll')) { S.form = ''; S.point = null; S.key = null; showFocus(); markKeys(); }
  });
  root.addEventListener('change', (e) => {
    if (e.target.matches('[data-target]')) { S.target = e.target.value; draw(); const f = root.querySelector('.cd-dadd input[type=text]'); if (f) f.focus(); return; }
    if (e.target.closest('.cd-ro') && e.target.dataset.in) keepIn.set(e.target.dataset.in, e.target.value);
  });
  root.addEventListener('input', (e) => { if (e.target.closest('.cd-ro') && e.target.dataset.in) keepIn.set(e.target.dataset.in, e.target.value); });
  // the pointer: resting on a project's name for a moment puts it in focus; leaving it and its readout lets it go
  function letGo() {
    clearTimeout(timers.leave);
    timers.leave = setTimeout(() => { if (S.point && !(S.form && root.querySelector('.cd-ro-slot [data-form]'))) { S.point = null; showFocus(); } }, 420);
  }
  root.addEventListener('pointerover', (e) => {
    if (S.screen !== 'line') return;
    if (e.target.closest('.cd-ro')) { clearTimeout(timers.leave); clearTimeout(timers.dwell); return; }
    const n = e.target.closest('.cd-lscreen .cd-node');
    clearTimeout(timers.dwell);
    if (n) { clearTimeout(timers.leave); const id = n.dataset.pid; if (!S.point || n.dataset.stop !== S.point.stop) timers.dwell = setTimeout(() => setFocus(id, 'pointer', n), S.point ? 160 : 120); }
    else letGo();
  });
  root.addEventListener('pointerleave', () => { clearTimeout(timers.dwell); letGo(); });
  // the keys on the line: the project they are on is the keys' project, with its readout and the outline; a focus the
  // pointer gave (a click, or the page's own) is the pointer's
  root.addEventListener('focusin', (e) => {
    if (S.screen === 'line' && !e.target.closest('.cd-ro')) {
      const n = keyNode(e.target);
      if (n && S.keyed) setFocus(n.dataset.pid, 'key', n);
      else if (n && e.target.closest('.cd-node')) setFocus(n.dataset.pid, 'pointer', n);
      // the person's key moved the keys to another top-level project's card, or to another project among those below the
      // line: the page is told, once for each move (a part named under one of those stands for the project it is under)
      const c = n && S.keyed && S.act ? n.closest('.cd-line .cd-card') || n.closest('.cd-chip') : null;
      const cid = c ? (c.classList.contains('cd-chip') ? (c.querySelector('.cd-chip-b') || {}).dataset || {} : c.dataset).pid : '';
      if (c && c.matches('.cd-card')) S.last = cid;
      if (cid && cid !== S.sel) { S.sel = cid; if (host.select) host.select(cid, false); }
    }
    markKeys();
  });
  root.addEventListener('focusout', (e) => { if (!e.relatedTarget || !root.contains(e.relatedTarget)) setTimeout(markKeys, 0); });
  // a change of the window's size, or a scroll of the line, puts the pointer's readout beside its project again
  let size = '';
  window.addEventListener('resize', () => {
    const s = S.item && !S.moved && root.querySelector('.cd-surface'); if (s) S.itemTop = s.scrollTop;   // a window of another size may shift the page: that is no scroll of the person's
    const now = `${root.clientWidth}x${root.clientHeight}`;
    if (!root.isConnected || now === size) return;
    size = now; layout();
    if (S.screen === 'line') showFocus(S.key || S.point ? { key: S.key && S.key.id, point: S.point && S.point.id } : {});
  });
  root.addEventListener('scroll', (e) => { if (e.target.matches && e.target.matches('.cd-surface')) scrolled(e.target); }, true);
  root.addEventListener('scroll', (e) => { if (e.target.classList && e.target.classList.contains('cd-scroll') && S.point && S.screen === 'line') { const ro = root.querySelector('.cd-ro-slot .cd-ro'); const el = nodeAt(S.point.stop) || firstNode(S.point.id); if (ro && el) place(el, ro); } }, true);
  // whether the person is working with keys: set by a key, cleared by the pointer
  root.addEventListener('pointerdown', (e) => { S.keyed = false; if (S.item && !atItem(e.target)) S.moved = true; markKeys(); }, true);
  // whether an element is the goal's head or the task's row the page named, or in it
  const stopOf = (e) => (e && e.closest && e.closest('[data-stop]')) || null;
  const atItem = (e) => { const s = markedStop(); return !!s && stopOf(e) === s; };
  // the skin's own actions, and those of them a key passed on by the page can do
  const ACTS = ['workspace.cycle_prev', 'workspace.cycle_next', 'overview.tasks', 'overview.new_task', 'overview.keys', 'overview.task_done'], PASSED = ACTS.slice(2, 5);
  // Space ticks the box it is on, whatever it belongs to; on a button it does its action where that is one done there, since the keys rest on a
  // project's name, which is a button
  const ticks = (e) => e.key === ' ' && !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey && !!e.target.matches && e.target.matches('input, select, summary');
  // a key: from the skin's own page (or the page's body), or passed on by the page from an element of its own
  function onKey(e, passed = false) {
    const on = () => (stopOf(document.activeElement) || { dataset: {} }).dataset.stop, was = on();
    S.act = true;
    try { keyed(e, passed); } finally { S.act = false; }
    // whichever key it was: one the browser acts on moves the keys only after this
    const note = () => { if (S.item && on() !== was && !atItem(document.activeElement)) S.moved = true; };
    note(); if (S.item) setTimeout(note, 0);
  }
  function keyed(e, passed) {
    if (e.defaultPrevented) return;   // the page took it first (its own key)
    const act = !ticks(e) && ACTS.find((a) => K.is(a, e)) || '', chord = e.ctrlKey || e.metaKey || e.altKey;
    if (!chord || act) S.keyed = true;
    if (!root.isConnected || root.closest('[hidden]') || chord && !act) return;
    const t = e.target, inside = root.contains(t);
    if (!passed && !inside && t !== document.body && t !== document.documentElement) return;
    const typing = t.matches && t.matches(WRITES);
    const f = t.closest && t.closest('[data-form]');
    if (typing) {
      if (passed || !inside || chord) return;
      // Escape closes an open form, or leaves the field for the goal, list or project around it; a second Escape goes back
      if (e.key === 'Escape') {
        e.preventDefault();
        if (S.form) return closeForm();
        const near = t.closest('.cd-goal, .cd-drawer, .cd-surface'), to = near && (near.querySelector('.cd-gh, [data-stop]') || near);
        if (to && to.focus) to.focus(); else t.blur();
        return;
      }
      if (e.key === 'Enter' && !(K.told && e.shiftKey) && f && t.matches('input, select') && !(t.matches('select') && f.querySelector('[data-submit]') == null)) { e.preventDefault(); const a = S.actions.get(f.dataset.form); if (a) go(a, entered(a, f), f.hasAttribute('data-line')); }
      return;
    }
    const k = e.key, along = act.startsWith('workspace.');
    if (passed && !PASSED.includes(act)) return;
    // told its keys: a Space that the person gave to nothing here, and an arrow with Shift, do not scroll the page by the browser either
    if (K.told && (k === ' ' && !act && !(t.matches && t.matches('button, input, select, summary')) || e.shiftKey && k.startsWith('Arrow'))) e.preventDefault();
    if (e.repeat && !along && (k.length === 1 || act)) { if (K.told && act && act !== 'overview.task_done') e.preventDefault(); return; }   // held down, a key acts once, but for a move along the projects
    const stop = inside && t.closest && t.closest('[data-stop]');
    const row = inside && t.closest && t.closest('.cd-task');
    const ro = S.screen === 'line' && root.querySelector('.cd-ro-in .cd-ro');
    if (k === 'Tab' && !e.shiftKey && ro && t.matches && t === keyEl()) { const f2 = ro.querySelector('[data-stop]'); if (f2) { e.preventDefault(); f2.focus(); return; } }
    if (k === 'Escape' && !act && ro && ro.contains(t) && !S.form) { e.preventDefault(); const n = keyEl(); if (n) n.focus(); return; }
    const inList = S.drawer && root.querySelector('.cd-drawer').contains(t);
    if (along && S.screen === 'line' && !inList) { e.preventDefault(); moveTop(act === 'workspace.cycle_next' ? 1 : -1); return; }
    if (act === 'overview.tasks') { e.preventDefault(); return setDrawer(!S.drawer); }
    if (act === 'overview.new_task') { e.preventDefault(); return newTask(); }
    if (act === 'overview.keys') { e.preventDefault(); S.keys = !S.keys; draw(); return; }
    if (act === 'overview.task_done') { if (row && !t.matches('input, button')) { e.preventDefault(); const b = row.querySelector('.cd-box[data-act]'); if (b) b.click(); } return; }
    if (chord || K.told && e.shiftKey) return;   // told its keys, the page has none of its own with Shift but those
    if (k === 'ArrowDown' || k === 'ArrowUp' || k === 'ArrowLeft' || k === 'ArrowRight') {
      if (t.matches && t.matches('[role=tab]') && (k === 'ArrowLeft' || k === 'ArrowRight')) { S.tab = S.tab === 'goals' ? 'everyone' : 'goals'; S.back = `[data-tab="${S.tab}"]`; draw(); e.preventDefault(); return; }
      e.preventDefault(); move(k.slice(5).toLowerCase()); return;
    }
    if (k === 'Escape' || k === 'Backspace') {
      if (S.keys) { e.preventDefault(); S.keys = false; draw(); return; }
      if (S.form) { e.preventDefault(); return closeForm(); }
      if (S.drawer) { e.preventDefault(); return setDrawer(false); }
      if (S.screen === 'line') {   // with nothing else open, Escape lets the project the keys are on go, outline and readout
        if (S.key || S.point) { e.preventDefault(); const n = keyEl(); S.key = null; S.point = null; showFocus(); if (n && n === document.activeElement) n.blur(); markKeys(); }
        return;
      }
      e.preventDefault(); return back();
    }
    if (k === 'Enter' && stop && !t.matches('button, a, input, select, summary')) {
      e.preventDefault();
      if (stop.dataset.ui === 'task') return open(stop.dataset.at, stop.dataset.key);
      const b = stop.querySelector('[data-ui="open"]'); if (b) return b.click();
      if (row) { const fb = row.querySelector('.cd-fold-btn'); if (fb) fb.click(); }
      return;
    }
  }
  // the key into a session: into Ship of Tools, on the session the keys are on, else the first session of the project the keys are
  // on (the line) or the project in front; the page says so when the project has none
  function intoSession(e) {
    if (e.defaultPrevented || !K.is('projects.chat', e) || ticks(e) || K.writes(e) && e.target.matches && e.target.matches(WRITES) || !root.isConnected || root.closest('[hidden]') || !host.enter) return false;
    e.preventDefault(); e.stopPropagation(); if (e.repeat) return true;
    const on = document.activeElement && document.activeElement.closest && document.activeElement.closest('[data-session]');
    const front = S.screen === 'line' ? null : entryAt(S.path.at(-1));
    const pid = S.screen === 'line' ? (S.key ? S.key.id : '') : (front ? front.id : '');
    const first = on ? null : sessOf(pid)[0];
    host.enter(on ? on.dataset.session : first ? first.name : '', pid);
    return true;
  }
  document.addEventListener('keydown', (e) => { if (!intoSession(e)) onKey(e); });
  // told its keys, Enter or Space with a modifier, which no action took, presses and ticks nothing by the browser; nor does a Space that is the
  // window's key, where the window cannot take it from the page
  window.addEventListener('keydown', (e) => {
    const plain = !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey;
    if (K.told && !e.defaultPrevented && root.contains(e.target) && e.target.matches('button, summary, input[type=checkbox]') && (e.key === 'Enter' && !plain || e.key === ' ' && (!plain || K.is('queue.toggle', e) && !ticks(e)))) e.preventDefault();
  });

  function show(o = {}) {
    const was = S.screen;
    if (o.screen) S.screen = o.screen === 'map' ? 'line' : o.screen;
    if ('drawer' in o) S.drawer = !!o.drawer;
    if (o.tab) S.tab = o.tab;
    if ('takeKeys' in o) S.take = o.takeKeys !== false;
    if ('mark' in o) { S.mark = o.mark ? String(o.mark) : ''; S.any = !S.mark && !o.others; S.sel = S.mark; S.seek = S.mark || (S.any && !S.take) ? 'mark' : S.seek === 'mark' ? '' : S.seek; }
    if (o.screen === 'project') { S.mark = ''; S.any = false; if (S.seek === 'mark') S.seek = ''; }
    if (o.others) S.seek = 'others';
    if ('column' in o) S.column = o.column !== false;
    const had = S.held === true;
    if ('keys' in o) { S.held = o.keys == null ? null : !!o.keys; S.heldAt = S.held && o.others ? 'others' : ''; if (S.held && !had) S.keyed = true; }
    if (o.at !== undefined) {
      const path = o.at ? (Array.isArray(o.path) && o.path.at(-1) === o.at ? [...o.path] : [o.at]) : [], key = JSON.stringify(path);
      // the project in front already, come to by the person or shown by this same path: the way they came to it stays
      if (!(o.at && was === 'project' && S.path.at(-1) === o.at && (S.own || S.shown === key))) {
        S.path = path;
        // another project's page does not start where a goal or a task of the one before left it
        if (S.shownAt !== o.at && (S.placed || o.item)) { toTop(); S.placed = false; }
      }
      S.own = false; S.shown = key; S.shownAt = o.at;
    }
    if ('item' in o) {
      const i = o.at && o.item ? o.item : {};
      S.item = i.task ? { at: o.at, task: String(i.task) } : i.goal ? { at: o.at, goal: String(i.goal) } : null;
      S.found = S.moved = false; if (S.item) S.placed = true;
      S.itemTop = (root.querySelector('.cd-surface') || { scrollTop: 0 }).scrollTop;
    }
    if ('focus' in o) { S.point = null; S.key = o.focus ? { id: o.focus, stop: '' } : null; }
    if ('form' in o) S.form = o.form || '';
    if (S.view.projects || S.view.project || S.view.list) draw();
    if (S.key && !S.key.stop) { const n = firstNode(S.key.id); if (n) S.key.stop = n.dataset.stop; }
    if ('keys' in o && S.held !== null) { if (!S.held) dropKeys(); else if (!had) takeKeys(); else markKeys(); }
  }
  // The page said the keys are in the skin, where they were elsewhere before (or a draw left them on nothing): the cursor shows.
  // On the line it goes to the marked project's card, unless the keys are on that card already; with `others`, to the first of
  // the other projects, unless they are among those already; with none marked nor chosen for the page, it stays where it is on the line, else goes to the
  // project that was the keys', else to the first card. In a project it goes to the goal or the task the page named, else to the title, unless
  // something there has the keys.
  // again: the keys were here already and a draw left them on nothing; then the project that was the keys' comes first.
  function takeKeys(again = false) {
    S.keyed = true;
    const ae = document.activeElement, on = !!ae && ae !== document.body && ae !== document.documentElement && root.contains(ae) && visible(ae);
    let to = null;
    if (S.screen === 'line') {
      const l = lscreen(); if (!l) return;
      const inLine = on && l.contains(ae), marked = markedStop();
      if (again && !inLine && keyEl()) to = keyEl();
      else if (S.heldAt === 'others') to = inLine && ae.closest('.cd-quiet') ? null : l.querySelector('.cd-quiet .cd-chip-b');
      else if (marked) to = markedCard().contains(ae) ? null : marked;
      else to = inLine ? null : keyEl() || l.querySelector('.cd-line .cd-card .cd-name');
    } else to = on ? null : markedStop() || root.querySelector('.cd-surface h1');
    if (to && visible(to)) { to.focus({ preventScroll: true }); if (S.screen === 'line') bringIntoView(to); }
    markKeys();
  }
  // The page said the keys are elsewhere: what the document's loss of focus closes is closed, the element that had the keys
  // lets go, no project is the keys' (its readout and the marks of what it depends on go), and no blue outline shows.
  function dropKeys() {
    blurred();
    S.keyed = false;
    const ae = document.activeElement;
    if (ae && ae !== document.body && root.contains(ae)) ae.blur();
    if (S.key) { S.key = null; showFocus(); }
    markKeys();
  }
  // the document lost focus: the list of keys and an open form with nothing typed in it close; typed text and the task list stay
  function blurred() {
    let changed = false;
    if (S.keys) { S.keys = false; changed = true; }
    if (S.form) {
      const typed = [...root.querySelectorAll(`[data-form="${CSS.escape(S.form)}"] [data-in]`)].some((e) => (e.type === 'checkbox' || e.matches('select') ? false : e.value !== e.defaultValue));
      if (!typed) { S.form = ''; keepIn.clear(); changed = true; }
    }
    if (changed) draw();
  }
  // the room the page's own drawer takes on the left
  function room(o = {}) {
    S.left = Math.max(0, +o.left || 0); layout();
    if (S.screen === 'line') bringIntoView(keyEl());
  }
  // the keys back where they were in the skin: on the line, on the project they were on; inside a project, the goal or the task the page
  // named, else its title
  function focusKeys() {
    const to = S.screen === 'line' ? keyEl() : markedStop() || root.querySelector('.cd-surface h1');
    if (!to || !visible(to)) return false;
    to.focus({ preventScroll: true });
    if (S.screen === 'line') { bringIntoView(to); markKeys(); }
    return true;
  }
  return { draw, show, room, focusKeys, blurred, key: (e) => onKey(e, true),
    get form() { return S.form; }, get screen() { return S.screen; }, get focus() { return (S.point || S.key || {}).id || ''; },
    get layered() { return S.keys || !!S.form || S.drawer; },   // something of the skin's own is open, which Escape closes first
    get top() { const s = root.querySelector('.cd-stage'); return s ? s.offsetTop : 0; } };
}
// tops: the skin asks its page for each top-level project's own answer (view.tops), to draw a card's goals and tasks
(window.ProjectsSkins = window.ProjectsSkins || {}).cards = { words: 'Cards', create, tops: true, plotPoints, widgetHtml, sessionsHtml };
})();
