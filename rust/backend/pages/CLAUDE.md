# The Projects page

The overview shown beside the window's tree of projects: the projects of the shared workspace as cards, with their goals,
tasks and sessions, and the Queue of questions that wait on the person. It is a plain web page, with no build step and no
library. `projects/` is served; `tests/` is not. The other page here, `widgets/`, has its own part at the end.

| file in `projects/` | what it holds |
|---|---|
| `index.html` | the content policy, the styles and the scripts, in the order they need |
| `view.js` | every rule: what a person is shown, what they may do, and the change to send for an act. It draws nothing |
| `link.js` | the record's verbs, and what the page remembers between two reads |
| `cards.js`, `cards.css` | the drawing and the keys. They hold no rule |
| `queue-common.js`, `queue.js`, `queue.css` | the Queue's cards, its drawer, and the drawer's place on this page |
| `page.js`, `page.css` | what joins them: the reading, the address, the sessions |
| `base.css` | the page's ground and the Queue's look; loaded last |

## What it asks of its host

Every request is a GET of a file beside it, a POST of one JSON object to the page's own address, or a GET of the address
that `open` answered. The verbs:

| verb | fields | when |
|---|---|---|
| `shared.read` | `after` | every second while shown; every 3 s before the first answer, every 15 s with no workspace |
| `shared.projects` | `after` | at each new revision of the record, for the order of the projects |
| `shared.change` | `sets` | a person's act on a project, goal, task, note, place, link or their top level |
| `shared.dismiss` | `change_id` | a person puts away a refused change |
| `select` | `node`, `open` | the person moved to a project, or back to the line (`node` empty), in the page |
| `states` | none | every 3 s, for the sessions and their questions; every 30 s before the first answer; and at once when the address comes to `#queue` or `#queue=<session>` |
| `goto` | `handle` | a person goes to a session |
| `open` | `handle`, `embed` (true), `shown` | a person shows a card's decision page, or moves to the next card while one is shown; or the question of the page shown is asked again, and only then with `shown`, the address of the page shown |
| `reply` | `handle`, `text`, `request_id` | a person answers a session's question, or asks it for a decision page |

A hidden page asks nothing. Members of an answer that the page does not know are ignored.

The window says what to show in the address's fragment: a head, then flags joined by `&` in any order. The heads are
`#projects` (the line of cards), `#others` (the same, at the projects below the line), `#sandbox` (sessions of no
project), `#project=<id>/<id>` (node ids, percent-encoded, from a top-level project down), and `#queue` and
`#queue=<session>` (the Queue alone, below). The flags are `open` (that project's own screen; read only after `project=`),
`goal=<id>` and `task=<id>` (one goal or task on that screen, below; read only with `open`)
and `keys` (the keys are in the page, so its cursor shows). A flag the page does not know is ignored. The page reads the
fragment at load and at each change, never sets it, and never takes it as an act. With no fragment the page stands alone,
with its own column of projects.

**A goal or a task of a project.** `#project=<path>&open&goal=<id>` and `#project=<path>&open&task=<id>` show the project's own
screen with that goal's card or that task's row marked: it carries the outline that the marked project's card has on the line.
`<id>` is the record's id, percent-encoded. A task is marked where it stands, under its goal or under none, finished or not. The
page scrolls only as far as it takes to have the marked one whole in sight, and a card taller than the room comes in from its
top; a goal also brings its tab to the front. With `keys` the keys go to it, except while the person is writing in a field of
the page, which then keeps the keys and its place. When the person moves on, the outline goes with the keys, and it is back on
the marked one when `keys` goes. From one goal or task to another of the same project, open forms, typed words and what was
unfolded stay; from there to the project's own address the outline goes and the page stays where it is. A flag whose id is empty
or cannot be decoded is ignored by itself, and with both flags the task counts. An id that the project does not hold, and a goal
or a task that was dropped, mark nothing: the page shows the project. When a later read brings that goal or task while the
address still names it, it is marked then. One that changes its state or its goal stays marked, and the page follows it only if
the person has not scrolled or moved since the address came. The page posts nothing on account of these flags, and its `select`
names a project alone.

**The Queue alone.** `#queue` shows every question over the whole page: the cards in a column at the left, the decision page
beside them (below them in a window too narrow for both), no bar and no project. `#queue=<session>` shows the questions of one
session. `<session>` is percent-encoded and equals the `row` or the `handle` of that session's entry in the answer to
`states`; `row` is empty for a session of another computer, so an empty `<session>` means `#queue` and never such an entry.
A `<session>` that cannot be decoded makes a fragment the page does not know. These heads need no shared record: they work
with no workspace joined and before the first `shared.read` has answered. Before the first `states` answer the page says that it
is asking. For one session it says how many questions wait in other sessions, and names Ctrl+q, the key with which the window
goes from that head to `#queue`; the page leaves that key to the window. With `keys` the current card has the keys; without it
nothing of the Queue has them. The key q and Escape do not close the Queue here; Escape shuts a decision page that is shown. From
`#queue=<session>` to `#queue` the current card stays, and its decision page with it. Any other head shuts the decision page and
brings back what was there, the Queue's drawer open or shut as it was. An open drawer comes back with its current card where it
stood; where the person moved to another card meanwhile, that one is current, if the drawer shows it. Words typed in a reply
stay through all of it.

**The keys.** Each key below can be changed by the person who uses it. The window tells the page the keys in the address's query:
`bindings=<percent-encoded JSON>`, one object with an action's name and the list of its keys. The page reads it once, at load. An
action that is missing, or whose value is not a list of texts, has its default; an empty list means that the action has no key; a
name the page does not know is ignored. With no `bindings`, or one that cannot be read, every action has its default. This page
names the defaults wherever it names a key.

| where | actions and defaults |
|---|---|
| `overview` | `overview.queue` q, `overview.tasks` t, `overview.new_task` n, `overview.keys` ?, `overview.task_done` Space and x |
| `queue` | `queue.next` Ctrl+ArrowDown, `queue.previous` Ctrl+ArrowUp, `queue.page.open` Ctrl+ArrowRight, `queue.dismiss` d |
| `queue.page` | `queue.page.close` Ctrl+ArrowLeft, `queue.page.line_down` ArrowDown, `queue.page.line_up` ArrowUp, `queue.page.page_down` PageDown and Space, `queue.page.page_up` PageUp and Shift+Space |
| the window's own | `workspace.cycle_next` Shift+ArrowRight and `workspace.cycle_prev` Shift+ArrowLeft, along the projects of the line; `projects.chat` Ctrl+Enter, into the session; `queue.toggle` Ctrl+q, which the page names and leaves to the window |

A key is spelled by the modifiers held, in the order Ctrl, Alt, Shift, Super, and then the key, joined by `+`. A letter is in
lower case, with Shift named (`Shift+q`). Any other character is the one typed, and Shift is not named (`?`, `Ctrl++`). Named
keys, with Shift named: `Space`, `ArrowUp` and the other arrows, `PageUp`, `PageDown`, `Home`, `End`, `Insert`, `Delete`, `F1` to
`F12`, `Enter`. A character typed with AltGr is itself, also where the system says that Ctrl and Alt are held for it.

The host sends a key for one action only among those that hold at the same time, and none of these, which are the page's for
good: Enter, Escape, Tab, Shift+Tab, Backspace, and outside a decision page the plain arrows, Home and End. Enter, Escape and Tab
held with another modifier can be sent. The overview and the Queue may share a key: it is that of the one the keys are in, the key
into a session included, and does nothing else there.

A key that writes a character does nothing of the page's in a field. Of the others, only those for the next and the previous
question, for scrolling a decision page and for going into a session act there.

In the Queue only Enter with nothing held answers or sends a reply. Space with nothing held presses the button the keys are on,
but not while a decision page is shown, nor where it belongs to one of these: any of the Queue's actions, any of the overview's but
`overview.task_done`, `projects.chat`, and `queue.toggle`, which the page leaves to the window. So it is in the Queue alone too,
where the overview's actions are not done and such a Space does nothing. On "I understand" Enter and Space tick, whatever Space
belongs to. Enter or Space held with a modifier does its action or nothing: it presses, ticks and sends nothing. This holds with no
`bindings` too. In the overview, with `bindings`, the same is so of Enter and Space held with a modifier, and a Space that belongs
to an action done where the keys are does that action on a button as well.

A default key that the person took away does nothing where the browser would scroll by it: Space and Shift with an arrow in the
overview, and the keys that scroll a decision page while one is shown.

Every title, mark and sentence that names a key names the first of its action, with its letter small (`q`, `Shift+q`), and an
action with no key is not mentioned. The cross of the Queue's drawer names the first key of `overview.queue` that is not one of
the Queue's too, since such a key does not close the drawer from inside it. While the address has a fragment, no title of a cross
names Escape, which is the window's but while the Queue alone shows a decision page.

The page says in its title where its keys hold at the moment, for the window to leave them to it. The ending is ` (keys: `, names
from `overview`, `queue`, `queue.page` in that order with one space between, and `)`.

| title | when |
|---|---|
| `Projects` | the keys are not in the page |
| `Projects (keys: overview)` | they are, and not in the Queue |
| `Projects (keys: overview queue)` | they are in the Queue's drawer |
| `Projects (keys: overview queue queue.page)` | the same, and a decision page is shown |
| `Projects (keys: queue)` | they are in the Queue alone |
| `Projects (keys: queue queue.page)` | the same, and a decision page is shown |

With no `bindings`, or one that cannot be read, the title says instead which arrows held with Ctrl the page takes, as it did
before the keys were told: ` (arrows: up down right)` while the Queue has the keys, ` (arrows: up down left right)` while it also
shows a decision page, and nothing otherwise. While the address has a fragment, the keys are in the page only while the flag
`keys` is there. What the page posts goes to its address without `bindings`, with every other member of the query.

**Scrolling a decision page.** While a decision page is shown, Up, Down, PageUp and PageDown pressed in the Queue, its reply box
included, scroll it. The keys stay in the page, and the frame is told once per key event, repeats included, with
`frame.contentWindow.postMessage({ type: 'sot-scroll', by: 'line' or 'page', dir: 1 or -1 }, '*')`; `dir` 1 is down. The page
does no scrolling itself, since it cannot reach into the frame: what the host puts in a web page it serves at the address
`open` answered takes the message, from `window.parent` alone, and scrolls. A decision page that is a picture or plain text
holds nothing that takes it, so these keys do not scroll it; the mouse wheel does.

Space is one of these keys: while a decision page is shown it scrolls it down by a page, and Shift with Space up by a page,
wherever the keys are in the Queue, and it presses no button. In a reply box it types, and on "I understand" it ticks. Enter
presses the button the keys are on, with a page shown or not.

**Where the keys start.** Where the Queue puts the keys on a card, they stand on the answer the card recommends, or on its first
answer where it recommends none; on a card with "I understand" they stand there until it is ticked. An answer that is refused or
fails leaves the keys on the button it was sent from, or in the reply, unless the person has moved them meanwhile.

**Stray keys.** A person may still be typing for somewhere else when the Queue itself puts the keys on a card: it opened, alone or
as the drawer, the page loaded, or the card that had the keys went. Enter, Space, d and Tab then do nothing until a second has
gone by with no key pressed. Words typed in a reply go in, and Enter there waits in the same way. Where the caret was in the
reply of the card that went, no pause is enough: no plain key does anything until the person presses Ctrl with the up or down
arrow, or Escape, or clicks, and the next card says so, naming Ctrl with the up and down arrows. Ctrl with the up or down arrow
is a move to a card, and a click is a choice: both end either wait, and what follows acts at once. Ctrl with the left or right
arrow ends neither, since in a reply box these move the caret by words and a person still typing presses them; they open and
shut the decision page as always. Any other chord ends neither, and neither does an Escape that shuts a decision page. Enter,
Space and d held down answer, tick, send and dismiss nothing. The rule is in `queue-common.js`, for every way the Queue is shown.

With other keys the rule is the same. The key that dismisses does nothing in either wait, whatever it is. A key that writes a
character is typing: in either wait it moves to no card and opens or shuts no decision page. The next card names the first key of
each move that writes nothing. Where neither move has such a key, the second with no key pressed is the wait after a reply's card
went as well, since Escape is the window's and reaches the page only while the Queue alone shows a decision page, which it shuts: the
next card says only that the question is gone, until that second has gone by.

A session may ask something new while the person is answering it. When the question on the current card changes while the keys are
on that card, the same second starts, words typed and the caret in them stay, and the card says "The question changed; read it
again." until the person does something on the card other than open its decision page. Where the new question cannot be undone the
words typed go, since a reply is sent without the tick on "I understand".

The same question may be asked again, with a later `status_at`. On the card only the tick on "I understand" clears then, as at every
asking; words typed, the caret and the keys stay, and nothing waits. The session may have written the decision page again meanwhile, so
`open` is sent once more with `shown`, the address of the page shown. Where neither that page nor any file served for it has changed since,
the answer is `{ "ok": true, "same": true }`: the address goes on answering and the page stays as it is. Any other answer is a new address,
as to an `open` without `shown`, and the address before it may have ended: a new frame takes the place of the old one. A host that
does not know `shown` answers as it always did. Until the answer is in, the card answers nothing. The page compares no file itself.
An `open` with `shown` that is refused or fails, or whose new address gives no page, takes no page away: the page shown stays, the card
still answers nothing, and `open` is sent again after the next `states`, for as long as the question waits. The keys stay where they
were; where the page itself had them, they go to the card, and the second starts.

**The reader's place.** Each time a decision page has stopped scrolling, the script that the host puts in it tells the page around it where
its reader is, with `{ type: 'sot-place', near, by, top }`: the text of the heading above (at most 200 characters), the pixels below it, and
those from the top. The page keeps the last one that came from the window of the frame shown and has this shape. When the same question's
page is loaded again at a new address, the new frame is told it once, after its `load`, and the host's script puts the reader there; but not where
they have moved in it already. The page of another question or of another card, and one shut and opened again, start at their top, and
so does one whose frame told nothing: a picture, plain text, or a page of a host without that script. A script of the decision page can send the
like, so nothing else rests on it.

**A question stands through a turn of its session.** Its row then has the state `working` and keeps `question`, `options`, `recommend` and
`page`, and each heartbeat changes its `status_at`. A row has a card only while its state is `blocked`, `prompt` or `dialog`, so the
card leaves the list as the turn begins and is back as it ends, asked again. A page that a row names while it asks nothing is not shown.

**A decision page stays until the person shuts it.** Its question may stop waiting while the page is read: the session works again, asks
something else, asks nothing more, or is gone. The page then stays as it is, its card stays beside it in the list, and a line at the
foot of the page says which of these it is; nothing on the card or in the page moves. Until the question is asked again the card
answers nothing: its answers, "I understand" and the key that dismisses do nothing, words typed in the reply stay and are not sent, and
the count leaves the card out. Once the same question is asked again the line goes and the card answers. Once the page is shut, by the
person or by a move to another card, the card goes, or shows what its session asks now. A question that the person answered or dismissed
shuts its page as always.

**Words typed belong to their question.** Where a card goes with words in its reply that were not sent, its page shown or not, they are in the
box again when the same question is asked again. Another question that comes after it, or that is there once the page of the one before
is shut, has an empty box.

**A press answers what it was on.** Between a press of the pointer and its release nothing is shown, shut or taken away beside the card
pressed. So the first press on an answer gives it, whatever page is shown.

After any number of clicks in a decision page shown, and after a drag that selects words in it, the keys go back to where they were on
the card, and the second starts. What is selected in the page stays selected, and a button of the page does its work; a field of the
page cannot be typed in.

## Its two rights

- **The shared right** answers the `shared.*` verbs and `select`. Without it the page says that it shows no shared records.
- **The reply right, for all sessions,** answers `reply`. Without it the Queue shows its questions, and says that this page
  cannot answer them.

Both belong to `index.html` alone. The page needs an origin of its own: served in a sandbox without one, its requests are
refused.

## What it may never do

- Load or ask for anything at another address, or name a file that is not tracked beside it.
- Show a decision page other than in the Queue's one frame, at the address `open` answered. It is served in a sandbox and
  framed in one, so it cannot read this page or answer for the person.
- Loosen the content policy in `index.html`. The policy also stops a script that somebody wrote into a name or an address
  from running in a page that can type into every session. A name, a title or a line is escaped before it is drawn.
- Send a reply, a change or a `goto` that no person's act asked for, or send a change again whose answer it did not get.
- Decide what a person may see or change outside `view.js`.
- Show a count, a time or a rank of any person's activity.
- Hold the name of a person, a lab or a computer. The person's own name comes from the record.

## What it keeps in the browser

`projects-top`, the person's top-level projects, only where the server keeps none, in local storage. Without storage the page
works: it says that the top level lasts until a reload. It sets no cookie.

In session storage it keeps `waiting-queue-kept`, for the window that loads the page again at a new address when its hub is back.
A card that still asks the same is then as it would have been without that:

- An answer that has no outcome yet goes on being checked, or held, and the receipt in `states` says its outcome; with none by 30 s
  after the press the card says that it may not have arrived.
- An answer that was sent keeps its card away for what is left of its 30 s, by the clock. If the session still asks after that, the
  card is back and says that the answer was not picked up. The same question at a later `status_at`, or another one, shows at once.
- A decision page asked for is still being made, and is not asked for twice.
- Words typed in a reply and not sent are in its box, at once or when its question is asked again.

The page never sends any of it by itself. It is kept as an answer is sent, as the page goes, and as the page's own address is
answered as ended (404 or 405), which a hub started again does before the window has loaded the new address; what is kept then
stays until rows are live again, on a new page or on this one.

The limit: what is kept belongs to the page's origin, the port included, and to the view. Where a hub started again takes another
port, or the view is made anew, both are lost, and nothing is said.

## Its tests

- `node tests/run.mjs` runs the worked cases of `view.js` and `link.js` in node alone. `tests/cases/README.md` says how a case
  is written, and `tests/VIEW.md` what the view answers.
- `node tests/frame-check.mjs` checks, in headless Chrome, the script the host puts in a decision page: the scrolling, and the reader's place told and given back.
- `node tests/page-check.mjs` opens the folder in headless Chrome over an invented hub (`tests/page-hub.cjs`) and checks the
  cards, the acts, the Queue's drawer, the fragment and every request. It is run by hand: it needs node 22 and
  `chrome-headless-shell`, which `tests/browser.mjs` looks for under `~/.cache/puppeteer`, or at `CHROME`. Its parts run side by
  side, as many as the computer has room for (`--jobs 4` sets the number), each in a process of its own with its own browser. After
  a change of one thing run the parts of that, by a code or by their words: `--only K14`, `--only 'clicks in the page'`. `--list` names
  the parts, and `--times` says how long each took. `tests/side-by-side.mjs` does this for any check that names its parts.

A change of a rule comes with its case in `tests/cases/`. A change of what the page draws or asks is run through
`page-check.mjs`. The worked cases run in the local gate, which runs no test that needs a display, so a landing that changes the
page also runs by hand the window's own test of it in its web view,
`the_shipped_page_runs_in_the_overview_through_the_helper_under_x11`.

# The Widgets page

What the window's Widgets drawer shows (fe-ui's contract, the Widgets drawer): the widgets of one session, or of every session on a wall. Rows owns
what a widget is and what the hub says of it, wire its form (guarantee 20), and pages the grant, the verbs and the closed rooms (`rust/backend/src/pages/CLAUDE.md`).

| file in `widgets/` | what it holds |
|---|---|
| `index.html`, `widgets.css` | the content policy (its own origin alone), and the look |
| `widgets.js` | what is shown, the tiles and their places, the frames, the keys, the answer bar |
| `forms.js` | the four small forms drawn: a text, a ring with the part done, a line, a picture; and the words for the time left |
| `fonts/` | the letters, for this page and the ready-made ones |
| `ready/<name>.html` | the pages a widget may name with no file of its own, with `kit.js` and `kit.css`, which they share, and `<name>.json`, an example of each one's data. The comment at a page's top says what it takes |

- **The fragment is the window's word** and the page never sets it: `#session=<id>`, `#all&order=<ids>`, `#closed`, `&keys` and `&back=<n>`; the comment at the top of `widgets.js` has the grammar. It asks `widgets` every 2 s while its document is not hidden: covered by what is drawn over the drawer it asks nothing and
  its frames stay with what was typed in them; at `#closed` it takes every frame away and asks nothing, and the window ends a page that does not get there in 1.5 s.
- **A frame costs only while it is seen.** A widget is asked for whole (`widget`) while its tile is in view and when its stamp moved (`made`, else `at`), at most three at a time. At most 12 pages live, those nearest the middle of what is in view, and one that is
  out of view ends. A page of another address (written again) is loaded anew, but while the person is in the one that runs (the view has the keys, and they are in that page): then it waits until they leave it, the foot says so, and what they typed stays. Else the new data goes to the page that runs. One that has not loaded after 5 s, one that is missing, and a form the page does not know say so in the tile, and are tried again. **An ask that fails takes nothing away**: a page that lives stays, whatever the answer was, and the tile's foot says why it stands still (`fails`); only another address of its page loads it anew. Each failed ask is followed by a wait, 1 s where the file was
  being written or the hub busy and 10 s else, so no folder that does not answer has the page ask without a pause.
- **The line over every widget is the page's own** (`Tile.says`), whatever the widget draws below it: what runs, how far it is and what is left, with a strip that is as long as the part done; or `done` or `failed` with the time and what it was;
  or `no update since` with what it last said and no time left; or `does not say what runs`. What runs has the room first: the time left goes, then what it last said, then the numbers, and it is cut last (`fit`). The foot says what its
  session does, in the strip's words and colors, and how old the widget is: `updated` by its `read`, `written` by its file, both by the hub's clock, which its answer carries (`now`; an older hub gives none, and then the window's computer's counts). A time of another day has its day, and past a week it is the date (`clock`). So no page can leave a fact out or style it away, and a session that gives none is seen to.
- **What a widget's page may do.** Its frame has the sandbox `allow-scripts` alone. It is given `{widget: data}`, `{status}`, which is what the line says and whether it is old, `{large}` and `{sent, answer}`, and two things are heard from it: `{open: true}`, while it has the keys, and `{answer: text}`. What a person does in it (a press, a double click, that the keys came and how they went) the daemon's script in it says through a port of its own (pages' contract), which the first word of a document alone brings (`hears`), so no page can say it for itself or for another. It hears no other widget's page.
- **What is sent is what was read.** An answer is shown in the page's own words around it, with the session's name, at most 400 characters, without the characters that are drawn as nothing (`readable`, the same ones the daemon refuses), and is sent (`reply`) only by a person's trusted press on a button that is not in
  the frame. The bar stands as it came until they say No or Send, also where the page is loaded again: what the page answers meanwhile is told as not sent then. Send takes a press only 0.7 s after the bar came, after the last press on the wall or in that page and after its tile last changed its place, and once the words have been seen to their end; until then it reads `Read on` and scrolls them, and their end stays in view from then on. The tile's place is the guard that needs nothing of the page: the daemon's script is not in every document a page can go on to.
  `{sent}` then says whether they went, and the page says what to do about words that lie typed in the agent's prompt.
- **The tiles.** The wall has the parts failed, stopped updating, asking (counted by sessions), running and done, by the wire's rules (`partOf`), and in each the window's order, on one grid where a page takes the cells its size names (`s` 1 by 1, `m` 2 by 1, `l` 2 by 2);
  a part that fits beside those before it, in no more rows than theirs, stands there. What is of earlier is its foot alone, last, with when it ended; it costs no frame and no picture until it is shown large. The drawer has its session's in the order of the list, in rows chosen so that the tiles
  fill the most and are bent the least; small ones that follow one another are stacked. A page's tile is never lower than 264 pixels, of which the line takes 34. A tile is never moved in the document, which would load its frame again.
- **The keys** are told in the address (input's contract). The title says `Widgets (keys: back)` while a widget is large or its page has the keys; Escape then comes as another `&back=<n>`, which no widget's page can keep, and brings back the tiles and the keys at once. A person's press or Tab alone
  gives a widget's page the keys: the engine does it, and the wall has no hand in it, since one that gives them too takes them away for a moment, and the letters typed in it are lost. The wall keeps which page that is (`holder`), by that page's word, and whether the person is at the wall itself (`atWall`), where a word that comes late means nothing. No page
  takes them from another by a script of its own (pages' contract). One that gives them up by itself (`parent.focus()`), in the middle of a sentence maybe, whose rest and its Enter would be the wall's, says that they are gone, and the wall, once it has them, gives them back to it, and the page to the box in it that had them (`keysBack`); so it does where the page's document is left for another, as at a reload: the one case in
  which it moves them, but for the way back. A letter typed in that moment is lost.
  And what a person types in a page never acts on the wall: it takes no key while a page has the person, and where that page goes (written again, its widget taken away), or has none of the daemon's script and lets go of the keys, none until a second has passed without one (`hush`), but for a person's own Tab, Escape or press. The title goes by the page the person is in as well, since the wall may hear only later which page is active.
- A ready-made page says nothing that the line above it says. It holds nothing of its example, draws only what its data holds, and stands still when nothing changes; it takes data that is missing, empty or of the wrong kind without a failure.

Tests: `node tests/widgets-check.mjs [folder for pictures]`, by hand, in headless Chrome over an invented hub, each widget's page in a process of its own as in WebView2, where what two pages say of the keys comes in no fixed order: what lives and when, what a page is given, the answer and each way a press could send what was not read, an ask that fails, a folder that is out, what one page can do to another, the words where nothing can be shown, what the line and the foot say of each kind of job and what is left out first, the parts by the wire's own numbers, the order, the keys, and the ready-made pages with their examples. The daemon's script, its list of refused characters and the wire's numbers are read from their sources. The rule of the folder's files runs in
the daemon's unit tests (`example_pages_tests.rs`), and the drawer's side in the window's State fixture. Limits: a page and a picture of a session of another computer than the hub are words; a change shows after the daemon's look and this page's next ask, about 5 s at most; every widget's page runs in one process with this one on Linux, so one whose script does not end stops all until the drawer is closed (fe-ui's contract says how the person learns it); Tab goes on from the page the person was in last, so after the last one the first Tab leaves the wall's end and the next goes into the first page; and a page with no script of the daemon's (one saved in UTF-16) keeps the keys it takes.
