# The Projects page

The overview shown beside the window's tree of projects: the projects of the shared workspace as cards, with their goals,
tasks and sessions, and the Queue of questions that wait on the person. It is a plain web page, with no build step and no
library. `projects/` is served; `tests/` is not.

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
| `open` | `handle`, `embed` (true) | a person shows a card's decision page, or moves to the next card while one is shown |
| `reply` | `handle`, `text`, `request_id` | a person answers a session's question, or asks it for a decision page |

A hidden page asks nothing. Members of an answer that the page does not know are ignored.

The window says what to show in the address's fragment: a head, then flags joined by `&` in any order. The heads are
`#projects` (the line of cards), `#others` (the same, at the projects below the line), `#sandbox` (sessions of no
project), `#project=<id>/<id>` (node ids, percent-encoded, from a top-level project down), and `#queue` and
`#queue=<session>` (the Queue alone, below). The flags are `open` (that project's own screen; read only after `project=`)
and `keys` (the keys are in the page, so its cursor shows). A flag the page does not know is ignored. The page reads the
fragment at load and at each change, never sets it, and never takes it as an act. With no fragment the page stands alone,
with its own column of projects.

**The Queue alone.** `#queue` shows every question over the whole page: the cards in a column at the left, the decision page
beside them (below them in a window too narrow for both), no bar and no project. `#queue=<session>` shows the questions of one
session. `<session>` is percent-encoded and equals the `row` or the `handle` of that session's entry in the answer to
`states`; `row` is empty for a session of another computer, so an empty `<session>` means `#queue` and never such an entry.
A `<session>` that cannot be decoded makes a fragment the page does not know. These heads need no shared record: they work
with no workspace joined and before the first `shared.read` has answered. Before the first `states` answer the page says that it
is asking. For one session it says how many questions wait in other sessions, and names Ctrl+q, the key with which the window
goes from that head to `#queue`; the page leaves that key to the window. With `keys` the current card has the keys; without it
nothing of the Queue has them. Q and Escape do not close the Queue here; Escape shuts a decision page that is shown. From
`#queue=<session>` to `#queue` the current card stays, and its decision page with it. Any other head shuts the decision page and
brings back what was there, the Queue's drawer open or shut as it was. Words typed in a reply stay through all of it.

The page says in its title which arrows held with Ctrl it takes at the moment, for the window to leave to it; every other
Ctrl with an arrow is the window's.

| title | when |
|---|---|
| `Projects` | none: the Queue is shut, or does not have the keys |
| `Projects (arrows: up down right)` | the Queue has the keys and no decision page is shown |
| `Projects (arrows: up down left right)` | the Queue has the keys and a decision page is shown |

The ending is ` (arrows: `, names from up, down, left, right in that order with one space between, and `)`. Any other title
means none. While the address has a fragment, the Queue has the keys only while the flag `keys` is there.

**Scrolling a decision page.** While a decision page is shown, Up, Down, PageUp and PageDown pressed in the Queue, its reply box
included, scroll it. The keys stay in the page, and the frame is told once per key event, repeats included, with
`frame.contentWindow.postMessage({ type: 'sot-scroll', by: 'line' or 'page', dir: 1 or -1 }, '*')`; `dir` 1 is down. The page
does no scrolling itself, since it cannot reach into the frame: what the host puts in a web page it serves at the address
`open` answered takes the message, from `window.parent` alone, and scrolls. A decision page that is a picture or plain text
holds nothing that takes it, so these keys do not scroll it; the mouse wheel does.

**Stray keys.** A person may still be typing for somewhere else when the Queue itself puts the keys on a card: it opened, alone or
as the drawer, the page loaded, or the card that had the keys went. Enter, Space, D and Tab then do nothing until a second has
gone by with no key pressed. Words typed in a reply go in, and Enter there waits in the same way. Where the caret was in the
reply of the card that went, no plain key does anything until the person presses Ctrl with the up or down arrow, or Escape, and
the next card says so. A click always acts at once, and so do the keys after Ctrl with the up or down arrow. Enter, Space and D
held down answer, tick, send and dismiss nothing. The rule is in `queue-common.js`, for every way the Queue is shown.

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

`projects-top`, the person's top-level projects, only where the server keeps none; and `waiting-queue-seen-pages`, the
offered pages the person dismissed. Both are in local storage. Without storage the page works: it says that the top level
lasts until a reload, and a dismissed page may come back. It sets no cookie.

## Its tests

- `node tests/run.mjs` runs the worked cases of `view.js` and `link.js` in node alone. `tests/cases/README.md` says how a case
  is written, and `tests/VIEW.md` what the view answers.
- `node tests/page-check.mjs` opens the folder in headless Chrome over an invented hub (`tests/page-hub.cjs`) and checks the
  cards, the acts, the Queue's drawer, the fragment and every request. It is run by hand: it needs node 22 and
  `chrome-headless-shell`, which `tests/browser.mjs` looks for under `~/.cache/puppeteer`, or at `CHROME`.

A change of a rule comes with its case in `tests/cases/`. A change of what the page draws or asks is run through
`page-check.mjs`. The worked cases run in the local gate, which runs no test that needs a display, so a landing that changes the
page also runs by hand the window's own test of it in its web view,
`the_shipped_page_runs_in_the_overview_through_the_helper_under_x11`.
