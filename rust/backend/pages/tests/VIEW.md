# The view, and what a skin draws from it

The shared record (projects, the places they point at, the links between projects, rights, goals, tasks and notes) reaches
the page through the person's Ship of Tools; its protocol is at revision 9. What one person is shown of it, and what they
may do, is decided in one file, `../projects/view.js`, the view. The view draws nothing. A skin draws what the view
answers and sends back the action a person chose, with what they entered. This page is the one place that says what an
answer holds and each action's name and inputs. The skin that ships is the cards skin
(`../projects/cards.js`), and the page that joins the two is `../projects/page.js`.

The view can also take a map: a list of folders and repositories a page has of its own, whose entries projects are tied to
by the places they point at. The page that ships has none and gives `null`, so each project is asked for as `shared:<its
id>`. The worked cases give a small one, so that a case can name a project. Where this page says "map entry", it is that.

## Asking the view

The view runs in a page or under node with only its own file. Every answer is plain data: it holds no markup, and it
survives `JSON.parse(JSON.stringify(answer))` unchanged.

- `ProjectsView.project(input, at)` answers for one map entry, `at` being its id, or for a workspace project on no map
  entry, `at` being `shared:<its id>` (as the projects' answer gives it).
- `ProjectsView.projects(input, { at })` answers which projects there are (below, "The projects' answer").
- `ProjectsView.list(input, { at, here, mine })` answers for the whole list. `at` is the map entry in front (or `''`),
  `here` asks for that entry's tasks alone, and `mine` asks for the person's own open tasks (and, with `here`, those
  nobody has taken). With `here` and without `mine` it is everyone's tasks in that one project, with a sentence of its
  own (`Everyone's tasks in Labeling efficiency, shared in ...`).
- `ProjectsView.privateList(input, { mine })` answers for the person's private list alone.
- `ProjectsView.change(input, action, entered, ids)` answers what to send for an action, or why not (below).
- `ProjectsView.said(input, action, entered, outcome)` gives the sentence a page says after an action was sent.

Every answer from `project`, `list` and `projects` also holds `person`, the person looking (`{ member, name }`; with
no shared records, the person the map names), and `terms`, the view's terms in plain words for a skin's key or
legend, the same object in every answer (below, "Words").

A skin is given these answers, never the input. The page builds the input and asks.

### The input

| part | what it holds |
|---|---|
| `answer` | the hub's last answer to `shared.read`: records, names, the person (`me`), `settable`, changes waiting, conflicts, refusals; or `null` when the page has no shared records. A waiting change with `answered: true` (Ship of Tools 0.7.7 on) is one the server has answered and the hub's copy of the records does not hold yet: the view lays its values over the records with no mark of waiting, a record it makes is not `fresh`, and it is not counted among the changes waiting |
| `page` | what the page remembers: changes it sent that no answer holds yet (`local`), those not kept (`lost`), dismissals (`dismissed`), fields a server refused as unknown (`notTaken`), and, on a page that keeps them, each person's own top level (`top`, below, "A person's top level"), and the order the hub gave of the projects (`tree`, below, "Where the hub gives its own order") |
| `link` | the state of the connection: `state` (`shared`, `none` or `error`), `gone` (the page's address ended), `slow`, `away`, `readAt` |
| `time` | `now` in ms, the time zone and the locale, for days and clock times |
| `map` | the map's word for an entry (`repo` or `folder`), its entries (`id`, `name`, `pointers`, `tasks`), a person and people; `null` on the page that ships |

## A project's answer

| field | what it holds |
|---|---|
| `at`, `name`, `onMap` | the map entry, its name, whether it is on the map |
| `system`, `ws`, `word` | the system's name (`the shared workspace`), the system with the workspace's name, the map's word for an entry |
| `shared`, `project` | whether a workspace project shows on this entry, and its id |
| `gone`, `goneWords` | the page's address has ended, and the words that say so |
| `from`, `may` | where the tasks come from, and whether the person may change them; `may`, the same as a flag |
| `also`, `noList` | an empty list and `''` |
| `title` | `Tasks`, or `Goals and tasks` when the project has goals |
| `addTask`, `addGoal` | the actions that add a task or a goal, or `null` |
| `goals` | each goal in order (below) |
| `rest` | the tasks under no goal: `open` and `done`, each in order (below) |
| `places` | what the project points at (below), or `null` |
| `status` | the workspace's state when not plain, and each change of the person's that was not answered, refused or not kept |
| `elsewhere` | a sentence when a change of the person's on another project met a conflict, or `''` |
| `folder` | whether the map entry has a folder on this computer |

A goal: `id`, `ord` (`1st`, `2nd`, ...), `index`, `of`, `title`, `metWhen`, `state` (`open`, `met`, `dropped`),
`stateWords`, `waiting`, `fresh`, `notes`, `conflicts`, `actions`, `open` (its open tasks), `done` (its finished ones),
`results` (its finished tasks that say where their result is), and `addTask`.

**The order of tasks and goals** is one rule for every list, and the same as in the tree of Ship of Tools' window. Tasks left,
open and ready to check together, stand by the change that made them, the earliest first; finished ones by their last change,
the newest first. Goals stand by their order, those without one last, and those of one order, or of none, by the change that made
them. What one change made stands by title, as the hub orders it (as the hub shows the title, cut at 100 characters, without
regard to case, then as written), then by id. A change not on the workspace yet counts as later than every other: a task it made
stands last among those left, and one it finished first among the finished, so nothing moves when the server has it. A tasks file
has no changes: its tasks keep the order of the file, the finished ones by day, newest first.

A task: `key` (its id, or its index in a map entry's own list), `list` (the list it is drawn in), `src` (`shared` or `toml`),
`text`, `done`, `doneDay` and `doneWords` (the day it was marked done), `owner`, `ownerName`, `ownerInitial`, `mine`, `private`, `due` (`{ day, words, over }` or
`null`), `where` (`{ key, entry, name }`, the list it belongs to), `id`, `project`, `state`, `known` (a state this page
knows), `waiting`, `fresh` (made here and not yet kept), `result` (`{ text, url, short }`: `url` only for a web address),
`kept` (kept for a person), `doneWhen`, `goal` (`{ id, title }`), `notes`, `conflicts`, `actions`, `stateWords` (`ready to
check`, `done`, a state this page does not know as its own word, or `''` for an open task), and `check`: for a task
ready to check, who checks its result and marks it done, `{ by, byName, mine, words }`, else `null`. `words` is the
sentence (`Trainee checks the result and marks the task done; done says Trainee checked it and stands behind it.`, `You
check the result ...` to the person it is given to, and for a task nobody holds, that whoever takes it checks it).
A task's `task.take` action holds `over` and `words`: `Take it` for a task nobody holds, `Take it over from <name>` for
one another person holds.

A note: `id`, `on`, `text`, `writer`, `writerName`, `day`, `waiting`, `fresh`, `conflicts`, `actions`.

The places: `project`, `lead` (the sentence above them), `live`, `ended`, `add`. A place: `id`, `kind`, `kindWords`,
`address`, `path`, `shown` (the address with its folder), `role`, `roleWords`, `ended`, `named`, `waiting`, `fresh`,
`conflicts`, `actions`.

A conflict: `key`, `field`, `words` (whose change met whose), `theirs`, `mine` (both in words), and its two actions.

A status line: `{ kind: 'note', words }`, or `{ kind: 'refusal', key, code, said, label, words, actions }`.

### How a refusal is read

A server older than the page refuses what it does not know, and the view learns from that which kinds, fields and values
the server does not keep (`notTaken`, which the page remembers while it is open). It learns only from a `bad_request`
whose words say that the server does not know a thing, and it learns exactly what the words name. There are three
sentences:

| the server says | the view learns |
|---|---|
| `This server knows no kind of record called "goal".` (or `"note"`, `"link"`) | that kind, when the change sets one of that kind |
| `A task has no field "done_when".` (or `by_person`, `result`, `goal`; `A pointer has no field "state".`, or `"path"`) | that field, when it is one that revisions 8 and 9 added and the change sets it |
| `This is not a value for state of a task.` | tasks ready to check, when the change sets the task state `ready` |

The change may hold more than that thing (a goal and a note, a task with its goal, what done means and whether it is kept
for a person, a task's state and its result); the others are not learned. Then the status line says, in the view's
words, that the server does not keep the thing yet and that the change did not happen (`said` is true, and what was
learned is no longer offered while the page is open). Every other refusal, a `bad_request` with any other words included,
is said in the server's words, in the page's (a node is a project, a pointer a place), `said` is false, and nothing is
turned off. A revision 9 server refuses a link as `bad_request` for other reasons, in words such as `A link's to is a node
that its maker may see.` and `node of a link is set only when it is made.`; that does not turn links off. A field name is
never taken from any other sentence: the second of these names `node` also when `to` or `type` was changed.

The reading is of the sentences of servers of revisions 7 to 9, which will not change. It is one function in the view
(`unknownNamed`), so that a newer server that gives a certain signal in place of words is read in that place and no other.
A task is offered to be marked ready to check only while the server keeps its result too, since marking it sets both.

## The list's answer

`at`, `atName`, `here`, `mine`, `shared`, `system`, `ws`, `word`, `source` (where the tasks come from), `status`, `open`
(how many are open), `projects`, `privAny`, `add` (where a new task may go: `{ value, targets: [{ value, words, action }] }`,
private first), `make` (the action that makes a project), `empty` (the sentence when nothing is listed), `done` (finished
tasks, newest first), `quiet`, and `groups`. A group: `key`, `name`, `entry` (a map entry, which a skin may lead into),
`current`, `private`, `project`, `also` (other entries it shows on), `places`, `words`, `add`, `note` (the sentence when
nothing of it is shown), `shown` (its open tasks), `free` (those nobody has taken, with `here` and `mine`), and `quiet`.

In the whole list (without `here`), a project with nothing open in it (with `mine`, nothing of the person's) is quiet:
its group has `quiet: true`, and the answer's `quiet` names all of them in one sentence, `{ keys, names, words }`
(`Nothing of yours is open in Bead images, 2026; Dye survey; and Live tracking.`), or is `null`. A skin may draw that
one line in place of a line for each; a quiet project's places are on its own project answer.

## The projects' answer

`ProjectsView.projects(input, { at })` answers which projects there are for this person: every node of the workspace
they hold a right on (a project, an instrument, a body of code, a data set, a paper), which of them are main, and for
each its subprojects, what it depends on and what depends on it, and enough of its state to read at a glance what it
is trying to reach, what is left and what is done. `at` is the project in front, or `''`. A node the person holds no
right on is absent from the whole answer: not listed, not named at the far end of a link, and not counted.

A link between two nodes is a record of its own with a kind (below, "The link record"). `part of` makes a subproject;
every other kind is read as a dependency, shown apart from the subprojects. Which projects are main is decided by one
rule in one place in the view (`isMain`); the rule today, which is not yet settled, is that a project is
main when it is linked as part of the workspace itself, and a project linked as part of another project is that
project's subproject. The answer states the rule in `rule`. A person is shown a link only while they may see both its
ends, so a link to the workspace itself, which makes a project main, is shown to a person who holds a right on the
workspace's own node and to no one else: with no right there, no project is main for them. On a page that keeps each
person's own top level, main means the person's top level instead (below, "A person's top level"), decided in the same
one place.

| field | what it holds |
|---|---|
| `system`, `ws`, `word`, `shared` | as in the other answers |
| `at` | the project in front, as its node id, or `''` |
| `rule` | the sentence that says what makes a project main, or, on a page that keeps a top level, what makes the person's top level |
| `person`, `terms` | as in the other answers |
| `main` | the main projects' ids, by name; on a page that keeps a top level, the person's top-level ids in the person's order |
| `top` | on a page that keeps a top level, or where the server keeps it: `{ chosen, kept, start, words }`, whether the person has chosen theirs, where the list is kept (`'record'` or `'page'`), the action that takes the choice back or `null`, and a sentence that says what it is and that only they see it |
| `others` | the ids of projects the person sees that are neither main nor part of a project they see, by name; `othersWords`, the sentence above them (`''` when there are none) |
| `rows` | the reading order, for a skin that lists or nests: `{ id, depth, under, again, words }` for each main project followed by its subprojects (depth 1, their own at depth 2, ...), then each of `others` with its subprojects. `under` is the project a row sits under (`''` at depth 0). A project that is part of two shown projects has a row under each; its second row has `again: true` and its subprojects are not repeated there, and `words` says why the row is there and where the project is listed in full (`Labeling efficiency is also part of Membrane clusters; it is listed in full under Live tracking.`, or for a main project met under another, `... is a main project and also part of ...; it is listed in full with the main projects.`); `words` is `''` on every other row. Every project the person sees has at least one row, and a cycle of `part of` links ends |
| `projects` | each project the person sees, keyed by node id (below) |
| `links` | every link between two projects the person sees (below), in the order they were made; a link to the workspace itself is not among them (`main` says it); one that has ended is not among them |
| `types` | the kinds of node among the projects, for a skin that groups or orders them by kind: `[{ type, words, many, ids, main }]`, the view's kinds in the order it offers them when a project is made (`project`, `paper`, `package`, `instrument`, `data set`), then any other by name; `words` and `many` name one and several (`body of code`, `bodies of code`), `ids` are its projects by name, and `main` its main ones. The view decides no grouping: what makes a project main is unchanged, and an instrument may be main |
| `empty` | the sentence when the person sees no project, else `''` |
| `make` | the action that makes a project (as in the list's answer), or `null` |
| `status` | as in the other answers |

The actions on links are in the answer's projects: `makeLink` and `mainLink` on each project, and `end` on each of a
project's links (below). A skin that draws the projects' answer draws them where it shows the project or the link.

A project:

| field | what it holds |
|---|---|
| `id`, `name` | its node id and name |
| `at` | what to give `project(input, at)` and `list(input, { at, ... })` for it: its map entry, or `shared:<id>` when it is on no map entry |
| `type`, `typeWords` | its node type (`project`, `paper`, `package`, `instrument`, `data set`, or another word), and the same in words (`body of code` for a package) |
| `main`, `here` | it is main; it is the project in front |
| `may`, `mayWords` | the person's right on it (`see`, `change`, `manage`), and in words that say what each allows (`You can see it, not change it`; `You can change its goals, tasks, notes and places`; `You manage it: you can change it and decide who may see or change it`) |
| `partOf` | the projects it is part of that the person sees, by name |
| `parts` | its subprojects, by name |
| `dependsOn` | what it depends on: every link from it of a kind other than `part of`, by name |
| `neededBy` | what depends on it: every link to it of a kind other than `part of`, by name |
| `makeLink` | the action that says what the project is part of or depends on (`link.make`, below), or `null` when the person may not change the project, may see nothing it could be linked to, or the hub does not take a link |
| `mainLink` | for a main project, its link to the workspace itself: `{ link, words, sentence, end }`, `words` being `is part of the workspace itself (Larkspur lab)`, `sentence` the link as a sentence and `end` the action that ends it (`link.end`) or `null`; for any other project `null` |
| `eachOther` | the projects it is linked with both ways by links other than `part of`, by name: `{ id, name, type, links, words }`, the two links' ids and a sentence that says they are meant (`Labeling efficiency and Cluster statistics depend on each other: each needs something from the other.`) |
| `state` | what it is trying to reach and how far it is (below) |
| `top` | only on a page that keeps a top level: `{ on, index, of, put, off, earlier, later }`, whether it is at the person's top level, its place there (from 0) of how many, and the actions `top.put` (when it is not there), `top.off` (when it is), `top.earlier` and `top.later` (when it can move that way), each `null` when not offered |

### A person's top level

Which projects stand at a person's top level is that person's own choice, a list in their order: each person sets up
their own top-level projects, and the choice changes nothing for anyone else. A page that keeps it gives the view `page.top`, an object that
holds each person's list by member id (`{ "m-fellow": ["kestrel", "membrane", "dyes"] }`); the view reads the list of the
person looking and no one else's. A page that gives no `page.top` is answered exactly as before: `main` is the rule
above, and no answer holds `top` or a top-level action.

Until the person has a list of their own, their top level is the starting set: the nodes of the kind `project` that the
rule above makes main, by name; every other node they see, of any kind, is apart with the act that puts it there. Where the server keeps no link (its `settable` names no `link`, or it gives no
`settable`), nothing can say that a project is part of the workspace itself and that set would be empty for everyone;
the starting set is then every node of the kind `project` the person sees that is part of no other, `top.words` and
`rule` say so, and the answer's `top` is otherwise as above. With no project to
start from, `top.words` says only how a project is put there. A node the person may not see is never at their top level, whatever the list holds: it
is left out of `main` and offered no act, and it stays in the list, so it is there again if the person is given a right
on it. Seeing a node is right enough for each act, and a node of any kind may be put there.

The acts are `top.put`, `top.off`, `top.earlier` and `top.later` (below, "Actions"). `change` answers one of them with no
change to send and what the page is to remember, `{ changes: [], page: { top } }`, `top` being the whole of `page.top`
with this person's list in its new form; the first act makes the starting set the person's own list. A page keeps that
and gives it back as `page.top` from then on. The page that ships keeps it in the browser's local storage, where the server
has no place for it.

**Where the server keeps the list.** A server with the top level revision keeps the list on the person's own node, in
the field `top_level`: node ids in the person's order, at most 32, none twice; `null` until the person chooses and `[]`
for "chosen, none"; seen and set by that person alone. Wherever the hub's `settable` lists `top_level` for a `node` (and
the hub has not refused it), the view reads that list and no `page.top`, and answers `top` even to a page that gives
none. `top` then holds `kept: 'record'` (`'page'` otherwise) and `start`, the action `top.start` once the person has
chosen, else `null`. `change` answers `top.put`, `top.off`, `top.earlier` and `top.later` with one change to send and
nothing to remember: `{ changes: [[{ kind: 'node', id: <own node>, field: 'top_level', expected, value }]] }`, `value`
the whole list in its new form and `expected` the list as kept, `null` for a person who has not chosen. `top.start`
sets `null`, which brings the starting set back. A list of 32 offers no `top.put`. A page that keeps a list itself
forgets it with its own control, and the view offers it no `top.start`.

**Where the hub gives its own order.** A hub that answers the verb `shared.projects` says which projects are at the person's
top level, in what order, and which others the person sees. A page that holds a good answer gives it as `page.tree`
(`{ top: [node ids], others: [node ids] }`; every other member of the answer is ignored). Two rules, and nothing else of the
answer is read. Where a top level exists (the page keeps one, or the server does), its shown ids, and so `main`, are
`tree.top` (as strings, none twice) kept to the nodes the person sees, in that order; `chosen`, `stored`, `all` and the node
are worked out as before, so an act on the list answers the same change and expects the list as kept. Where
`tree.others` is a list, `others` holds the same projects as without it, in the order of that list; a project it does not
hold comes after those, in the order it had, and one it names that the view puts at the top or under another project stays
where the view puts it. A `tree` whose `top` is not a list is ignored whole, and with no `tree` every answer is as before.

A project the person makes with `project.make`, on a page that keeps a
top level, is put last at their top level in the same answer: `{ changes, page: { top } }`;
where the server keeps the list, by a second change in `changes` and no `page`.
`said` says so (`Made: Dye survey 2. It is last at your top level, and Add a task can now put tasks in it.`), and for the
four acts `Put at your top level: Kestrel microscope.`, `Taken off your top level: ...`, `Moved earlier in your top
level: ...`, `Moved later in your top level: ...`.

A subproject put at the top level is listed there in full; its row under the project it is part of has `again: true`,
with `words` such as `Labeling efficiency is at your top level and also part of Membrane clusters; it is listed in full
with your top-level projects.` The worked cases are in `cases/top.json`.

Each entry of `partOf`, `parts`, `dependsOn` and `neededBy` is `{ id, name, type, link, kind, words, mutual, end }`: the
other project, the link's id and kind, `end` (the action that ends the link, `link.end` below, or `null` when the person
may not), and `words`, the link read from this project's side, so a skin may write
"`words` `name`" (`is part of`, `has as a part`, `depends on`, `is needed by`, `is calibrated by`, `calibrates`,
`feeds`, `is fed by`; a kind the view does not know is read as its own word, and from the far side as `is linked by
"word" from`). `mutual` is true when a link the other way joins the same two projects, so the project is both in
`dependsOn` and in `neededBy`; `eachOther` says it once.

A project's `state`:

| field | what it holds |
|---|---|
| `aim` | its first open goal in the order, `{ id, ord, title, metWhen }`, or `null` |
| `aimWords` | the same as a sentence (`First open goal: ..., met when ...`), or `''` |
| `goals` | `{ open, met, dropped }`, how many goals are in each state |
| `tasks` | `{ open, ready, done, free, left, held }`: open (not yet ready), ready to check (results waiting for a check), done, open with nobody's name on them, left (all not yet done: `open` and `ready`), and held (open with a name on them). `left` is `ready` + `held` + `free` |
| `taken` | the people named on its tasks left (those ready to check among them), `[{ member, name }]` by name; how many each holds or finished is not given |
| `mine` | how many of its tasks left are the person's own |
| `goalWords`, `taskWords` | the counts in words, each split into parts that add up: `Goals: 1 open, 1 met.` (or `Goals: none yet.`); `Tasks: 3 left (1 ready to check, 1 taken with no result yet, 1 not yet taken), 1 done.` (or `Tasks: none yet.`) |
| `words` | the two together, or `No goals or tasks yet.` |

A link: `{ id, from, to, kind, words, backWords, sentence, pair, pairWords }`. `from` and `to` are node ids; `words` reads from `from`
to `to` and `backWords` from `to` to `from`; `sentence` is the link as a sentence (`Labeling efficiency depends on
Kestrel microscope.`); `pair` is the id of the link the other way between the same two (other than `part of`), with
`pairWords` its sentence, or both `''`. `from` is the link record's `node`, the project the link starts at.

### The link record

A link is a record of the shared record from revision 9 on. Its kind is `link`, and the view reads these fields:

| field | holds |
|---|---|
| `node` | where the link starts: the part, or the node that depends |
| `to` | where it ends: the project the part belongs to, the node depended on, or the workspace's own node, for a project that is part of the workspace itself |
| `type` | `part_of`, `depends_on`, or a word of the lab's own as one lowercase word with underscores (`calibrated_by`, `tested_on`, `feeds`) |
| `state` | `active` (also when absent), or `ended` for a link that no longer holds or was a mistake; an ended link is not shown |

`node`, `to` and `type` are set together in the change that makes a link, each expecting nothing; the server refuses a
later change to any of them. A record without all three, or one whose `node` and `to` are one node, is not read as a
link: a record that carries `from` in place of `node` is not a link. The record gives no right on either end. A
link is a record of the node it starts at, so whoever may change that node may make it or end it; a member sees a link
only while they may see both its ends, and a member with no right on the workspace's node sees no link to it. Links may
form cycles, and a node may be part of two others; the view's answer is finite for every cycle. The view does not offer a
link that already holds. It does not show an ended link and offers no way to bring one back, so a link wanted again is
made again.

Hubs that carry the record name `link` in `settable` with the four fields. The view offers making a link where the hub
takes `node`, `to` and `type`, and ending one where it takes `state`; with no `settable` (a hub before revision 8), or
after a server refused the kind in the words above, it offers neither.

### The made-up lab

`lab.js` holds the made-up Larkspur lab that several files of worked cases ask in (`cases/projects.json`,
`cases/readers.json`, `cases/links.json`, `cases/top.json`): ten nodes, six people, and goals and tasks in every project.
Every name in it is invented. The file's head lists the nodes, the links and each person's rights.

## Actions

An action is `{ id, name, item, inputs }`, with `under` on a task added under a goal and `private` on a task added to the
person's private list. `id` is `name:item`, or `name:item:under`. Each input is one of:

| kind | holds |
|---|---|
| `text` | `value`, the words now held (empty for a new record) |
| `choice` | `value`, the one now chosen, and `choices`: `[{ value, words }]` in the order to show them |
| `date` | `value`, a day as `YYYY-MM-DD`, or empty |
| `flag` | `value`, true or false |

A skin sends back `{ name, item, under }` and what was entered, by input name. A control for an action is drawn only
where the view names it; a skin offers no other.

| name | item | inputs | what it does |
|---|---|---|---|
| `task.add` | the project | `title`, `assignee` (not on a private list), `goal` (where the hub takes it and the project has goals), `date`, `by_person`, `done_when` (where the hub takes them) | adds a task |
| `task.done`, `task.reopen` | the task | none | marks it done, or opens it again |
| `task.date` | the task | `date` | sets or removes its target date |
| `task.assign` | the task | `assignee` | gives it to a person who may change the project, or to nobody yet |
| `task.take` | the task | none | gives it to the person |
| `task.give` | a private task | `to` (each choice also holds `name`, `list`, `people` and `seers`, to say who will see it) | moves it to a project, closing the private one |
| `task.goal` | the task | `goal` | puts it under a goal, or under none |
| `task.keep` | the task | `on` | keeps it for a person, or no longer |
| `task.doneWhen` | the task | `text` | says what done means |
| `task.ready`, `task.unready` | the task | `result` (for ready) | marks it ready to check with where its result is, or not yet |
| `note.add` | a goal or a task | `text` | writes a note on it |
| `note.change`, `note.takeBack` | the note | `text` (for change) | changes its words, or takes it back; offered only to its writer |
| `goal.add` | the project | `title`, `met_when` (where the hub takes it) | adds a goal, last in the order |
| `goal.change` | the goal | `title`, `met_when` | changes its words |
| `goal.up`, `goal.down` | the goal | none | moves it one place in the order |
| `goal.met`, `goal.drop`, `goal.reopen` | the goal | none | marks it met, drops it, or opens it again |
| `conflict.theirs`, `conflict.mine` | the conflict's key | none | keeps the other change, or puts the person's in its place |
| `refusal.dismiss` | the refusal's key | none | hides a refusal or a change not kept, once read |
| `project.make` | the workspace | `name`, `type` | makes a project that points at nothing yet; on a page that keeps a top level, also puts it last there |
| `top.put` | the node | none | puts it last at the person's own top level (only on a page that keeps one) |
| `top.off` | the node | none | takes it off the person's own top level |
| `top.earlier`, `top.later` | the node | none | moves it one place in the person's own top level, past the nearest node they see |
| `top.start` | the person's own node | none | where the server keeps the list and the person has chosen: sets it to none, so the starting set is back |
| `link.make` | the project | `link` | says what the project is part of or depends on (below) |
| `link.end` | the link | none | ends a link; it is not shown after, and the record keeps it, marked ended |
| `place.add` | the project | `type`, `role`, `address` | adds a place the project points at. `role` starts on `usual`, which stands for the usual role of the `type` sent with it: `data` for a folder, `development` for any other |
| `place.change` | the place | `type`, `role`, `address` | changes it |
| `place.end`, `place.back` | the place | none | ends a place the project no longer uses, or brings it back |

### The actions on links

`link.make` has one input, `link`, a choice whose each choice also holds `type` and `to`: where the project stands to
what. Its choices, in order, are the workspace itself (`is part of the workspace itself (Larkspur lab)`, when the person
may see the workspace's own node and the project is not yet part of it), then each project the person may see and may
be part of (`is part of Membrane clusters`), then each they may depend on (`depends on Larkfit`), by name. A project
never offered: one the person holds no right on, the project itself, or one whose link of that kind already holds. The
action's `words` are `Say what <the project> is part of or depends on`. A skin shows the project's name, the choices
and a button; the choice's `words` complete the sentence, `<project> <words>`. It sends `{ name: 'link.make', item: the
project }` with `link` set to the value chosen, and `change` answers one change of three sets on a new record, `node`,
`to` and `type`, each expecting nothing.

`link.end` is on a link where it is read, and on `mainLink` for the link to the workspace. Its `words` are `End the link
"<the link as a sentence>". It is no longer shown; the record keeps it, marked ended.` `change` answers one set, the
link's `state` to `ended`, expecting the state shown (nothing, for a record that never set one).

Each is offered to the people whom the server lets make that change and no others: a person who may change the node
the link starts at and may see the node it ends at (with the workspace's own node, any right on it). A person who may
only see the project, or who may change only the node a link ends at, is offered neither. A page says what came of the
action with `said`: `Linked: Labeling efficiency is part of the workspace itself (Larkspur lab).` or `Ended: Labeling
efficiency depends on Kestrel microscope. It is no longer shown.`

### What comes back

`change` answers `{ changes: [[set, ...], ...] }`, the changes to send in order; or `{ why, input }`, a sentence for the
person and the input it is about (nothing is sent); or `{ changes: [], dismiss }` for a dismissal; or, on a page that
keeps a top level, `{ changes, page }`, `page` being what the page is to remember from then on (above, "A person's top
level"). A page sends the changes, keeps `page`, and, after, says `said(...)`. A skin is told `{ ok, why, input, error, words, made }`: `why` when the view said
no, `error` when the hub or the server refused, `words` to say after it went, and `made`, the id of a record it made.

## Words

Every sentence in an answer is plain text. No sentence names a key of any skin: keys are a skin's own.

Three terms a newcomer meets are said once each, in `terms`, and the sentences that use them follow them:

| term | its words |
|---|---|
| `ready` | A task is ready to check when its work is done and the place of its result is named. The person the task is given to checks the result and marks the task done; done means they checked it and stand behind it. |
| `left` | Tasks left are all those not yet done, the tasks ready to check among them: each is ready to check, taken with no result yet, or not yet taken. |
| `eachOther` | Two projects may depend on each other, when each needs something from the other; both links are meant. |
| `main` | the rule that makes a project main (`rule` in the projects' answer) |

The sentence on ready to check is kept in one place in the view (`READY_WORDS`, with `checkOf` for each task) so that it changes once.

## The cards skin

It registers itself as `window.ProjectsSkins.cards` with `create(el, host)`, which returns the skin; what the skin and its host
hold is said at the head of its file. It is given `{ projects, project, list, everyone, tops }`: the answers for the person
and the project in front, `everyone` being everyone's tasks in that project (`list(input, { at, here: true, mine: false })`)
and `tops` each top-level project's own answer, keyed by node id. A skin keeps its own state (what is open, chosen or
selected) and nothing else.

### The keys, and the Queue

Shift with the left or right arrow moves between the top-level projects, outlining the card in blue, and Enter opens the
one outlined; t opens the task list on the right (from the line every project's, inside a project that project's, with a
switch to every project's); q opens the Queue, as a drawer on the left. The Queue is the page's and not the skin's:
`queue.js` builds the drawer from `queue-common.js` and gives the skin, through its host, a button for the bar
(`host.bar`) and the key to name in its line of keys (`host.keys`, `[[press, words]]`). The keys named here are the defaults: a
person's own come in the page's address (`ProjectsKeys`, at the head of `cards.js`, which spells a press and writes
a key for a person). The skin gives the page
`room({ left })` (the room the Queue takes, so that the line and a project use the room beside it), `key(event)` (the keys of
the task list, a new task and the list of keys, pressed while the keys are in the Queue), `layered` (whether the skin has something of its own open,
which Escape closes before the Queue), `top` (where its screens start below its bar) and `focusKeys()` (the keys back
where they were in the skin). The Queue's rows are the answer of the page's own channel (the verb `states`), asked every
3 s. A card's decision page is shown in a frame beside the drawer (the verb `open` with `embed`). On the line the Queue holds every waiting
question; inside a project it holds the questions of that project and of its parts, says so in its first sentence, and
its count follows. A question belongs to a project when its row's repository name is the project's name.

### What a card says, and a project's sessions

A card says its project at rest: a bar and counts of its tasks, its goals met, who is on its tasks, its goals and
tasks, then its sessions, and last its parts as quiet rows. Under a goal's line the card says how the goal is judged
met; a project's only goal is marked goal, and several are marked 1st, 2nd and so on. A task nobody has taken carries
the act that takes it (Take it) where the view offers it; a click on it takes the task and leaves the line in place. No panel opens on the line for the project the keys or the
pointer are on; the things a project depends on are still marked where they are drawn. A project's links, and its place
at the top level when the line draws it only inside another card, are changed on its own page. The line opens with the
keys on the leftmost card, and a drawer that closes gives the keys back to the card they were on. Cards are 384 px
wide.

A project's own page is cards of that same width, side by side as many as fit, and nothing on it is wider. The first is the
project's own: its name and counts, its tasks under no goal with the line that adds one, its sessions, and at its foot what
the person may do with it, its place at the top level and where its records come from. Then one card for each goal, in order,
with its tasks; then what is ready to check, when something is; then its links and its places. The tabs and the act that adds
a goal stand above the cards. The column of projects stands beside them, except where the page says it has a tree of its own
(`skin.show({ column: false })`).

One project on the line has the blue outline: the one the keys are on. A page beside a tree that has the keys names the
project selected there (`mark`), and that one has the same outline; naming none, with `takeKeys: false`, outlines the project
last selected, else the leftmost.

A page may give the skin two more things through its host. `host.sessions(id)` returns the sessions of the project
with that id, each `{ name, state, line, owner, widget }`: `state` is one of blocked, working, waiting, idle and done,
`line` is one line of words, `owner` is the name of the person whose session it is, absent on a session of the person
looking, and `widget`, when there is one, is in the shape Ship of Tools gives on a session's row: `{ form: 'value', text, unit }`,
`{ form: 'progress', value, of }`, `{ form: 'series', points, unit }` or `{ form: 'picture', src, width, height }`, each
with `label` and `at` (seconds since 1970 of its last set). A widget not set for a quarter of an hour is drawn dim, and
no time is shown. The skin draws them on the project's card, under a part's name and on
the project's own page, each with its owner's name before its line, and exports `widgetHtml(session)`, the whole element of
a session's widget, so that a page can draw one again in place (`[data-wg]` holds the session's name). Only a session of the person looking says that it waits on them; another person's session in the
state blocked is drawn as waiting. `host.enter(name, id)` is called for a click on a
session and for Ctrl+Enter, with the session the keys are on, else the first session of the project the keys are on or
the one in front, else an empty name. The page builds the sessions from the Queue's rows, each on the project its row
names, else on the one whose name is its repository's, and for `enter` asks Ship of Tools to show the session (the verb
`goto`), saying in one line what came of it; it cannot start a session.

## The page

`../projects/index.html` draws the projects the shared record holds for the person, as cards, read and changed
through the hub. The page's own address is the page channel (a POST to it is the hub link's `post`); `link.js`
keeps what the page remembers between reads, the view decides what is shown and what to send for an act, and the skin draws
it. The page script joins the three and holds no rule. It reads once a second while shown (every 3 s until a read has
answered, every 15 s while no workspace is there), draws again only when what the view is given changed, and sends the
change the view answers to an act, drawn at once as the view lays it over the records, marked as not yet kept until a read
holds it. With no workspace joined, no right to shared records, or no page channel, the view's own sentence is all the page
draws (`projects(...).empty`), and an address that ended after records were read says so in the view's `GONE` words. With a
record that has no link kind, nothing can say that a project is part of the workspace itself, so the starting top level is
every project the person sees that is part of no other, the view says so (`top.words`, `rule`), and no link act is offered
anywhere. Its check is `page-check.mjs`, over an invented hub (`page-hub.cjs`).
