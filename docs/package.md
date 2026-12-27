# Ship of Tools, the package

What it is: an agentic development environment for Julia. Agent programs (Claude Code, Codex) run in rows, one
project folder each, on any of the lab's computers; one native window steers, watches and reviews them, browses the
project, previews files and runs a Julia REPL. A daemon per computer and OS account owns that computer's rows and the
processes that serve them, and the window holds one connection to each daemon it dials.

## How it runs
- `sot`, the window (Rust, winit + wgpu). ratatui computes the chrome's cells only; one wgpu pass draws every pixel.
  It is not a terminal program: a web view's rectangle, which holds the home page, a page in the preview pane or the
  overview of Projects mode where the platform has a view, is the system's and nothing native is drawn over it while it
  shows. It holds one connection to each daemon it dials.
- `sotd`, the daemon, one per OS account per computer. It owns that computer's rows, serves files, previews and pages,
  supervises the Julia children, and answers on one private socket (a named pipe on Windows).
- `sot-capsule`, one supervisor per row, running the agent on its own terminal (a pty, ConPTY on Windows), keeping a
  bounded screen file and serving the row's one socket. Rows outlive the window and the daemon by design; the last window's lease decides whether a
  computer's rows end when it closes.
- Julia children of the daemon: a kernel per row (Julia-aware previews and project scans; it never runs user code and
  never loads the user's environment), a REPL per row (runs user code in the row's environment; its Julia is the child
  of the REPL's own host, `sotd repl-host`, which on Linux and macOS the durable parent starts and on Windows the daemon
  creates outside its own job, with a console of its own and no window, so the REPL outlives the daemon as a row does),
  one Pluto server.
- Other computers: `hosts.toml` declares them and names the hub (a window and its one server need none); the window
  reaches a far daemon over ssh into `sotd stdio-bridge`. Sessions message each other through the comm folder `~/.sot-comm`.

## Subsystems

What each guarantees to the rest. Sizes are `scripts/four-numbers.jl` (version 2) at a25f3c39f: product and test tokens
(characters / 4, comments included; integration tests assigned by file), names implemented twice, and cross-subsystem
module references (the baseline for the fourth number until each subsystem is its own crate). A pass loads the package
page's paragraphs it touches, the contracts of the subsystems it edits and of those that cite them, and its own code
and tests whole; Order of passes says how a load is counted.

| subsystem | guarantees to the rest | product k | test k | twice | cross | fits |
|---|---|---:|---:|---:|---:|---|
| platform | one answer per machine fact; durable publish, kernel locks, close-on-exec births, the peer challenge | 82 | 69 | 43 | 8 | yes |
| wire | every byte between our programs: one frame codec, one op table, one protocol integer | 47 | 20 | 7 | 1 | yes |
| topology | hosts.toml read one way; one ssh recipe; one login per computer for the window, its end ending every channel | 50 | 54 | 31 | 23 | yes |
| containment | every child in a kill domain its owner ends; every wait bounded | 26 | 18 | 27 | 3 | yes |
| lifecycle | the last window's lease decides whether rows end; every daemon end is bounded and fires the child signal | 22 | 44 | 21 | 14 | yes |
| server | one listener; nothing served before the OS peer check and an admitted hello; one writer per connection | 52 | 121 | 14 | 42 | yes |
| rows | a row's id survives restarts; one guard per row; no second supervisor over a live one; a session's project is set by the person alone and survives restarts; a project has as many chats as the person starts, and one that ends stays listed, with its folder, until the person deletes it | 128 | 145 | 38 | 41 | no |
| capsule | a row's terminal outlives the window and the daemon; every viewer attaches through one client | 414 | 469 | 140 | 2 | no (4x) |
| messaging | `filed` only when the line is appended; a wake for an idle row; one writer per registry | 139 | 308 | 22 | 22 | no (2x) |
| agents | rows get one argv and environment per agent kind and account, with folder trust prepared first | 137 | 79 | 10 | 12 | borderline |
| files | a workspace's files confined to its root; versioned writes; delete is a trash; a folder's listing bounded in size and time; no write for a client reaches a project's place through its link | 37 | 19 | 6 | 48 | yes |
| sidecars | per row a kernel and a REPL, the REPL outliving its daemon on Linux and macOS; per daemon Pluto and MathJax; callers submit and wait a stated bound, never spawn | 106 | 119 | 42 | 34 | borderline |
| pages | nothing served that an op did not grant; loopback only; a remote window reaches pages over its one link | 50 | 74 | 24 | 34 | yes |
| projects-page | the page the overview shows loads nothing but the tracked files beside it, keeps its content policy, and sends a reply, a change or a go-to only for a person's act | 72 | 26 | 0 | 0 | yes |
| fe-net | one connection per dialled host, retried on a pace; typed requests and events, never bytes | 62 | 33 | 22 | 79 | yes |
| fe-ui | one UI thread owns all view state; one wgpu pass draws every pixel; Projects mode's overview never comes up over a pane that has the keys, and a project's place opens only by a key pressed after its whole address was drawn | 391 | 194 | 66 | 29 | no (3x) |
| distribution | a box runs exactly one tagged release; install verifies before it writes; launch fails open | 211 | 308 | 30 | 18 | no (2.5x) |
| chat | Slack's message JSON becomes one bounded wire record: identity, origin and bounds kept, edits and deletes told from new messages, no forged own post; the Slack calls (history paged and bound to its query, one post submitted once, reads paced by the retry header, names through a bounded cache) all leave through one HTTPS door that verifies the server, sends the bot authorization only to Slack hosts, and bounds time, admission and size; the Socket Mode listener acknowledges each envelope of its own app before any work and ends on another app's, keeps one socket at a time, and latches a gap for anything it loses | 24 | 27 | 45 | 1 | yes |
| shared | a person's hub holds one key per joined workspace, owner-only, trusts only the server certificate its invitation pins, signs each request as the protocol says, reads every answer leniently, and keeps the copy of what the person may see and the queue of their unanswered changes and the changes the server refused on disk, owner-only, a change the server answered staying in its answers until a read has brought it into the copy, and keeps that copy in step with the server through one held read and the queue sent in order, retrying as the protocol says and saying in words why it waits or stopped; in the daemon, one workspace joined from an invitation given on standard input, its link started with no restart and kept across restarts, the page's four shared verbs answered from it, one function giving a window and a page the same tree of projects with their places, goals and tasks in one order, each window told when that tree may have changed, a project's place opened only in a chat of that project and only at the address its row showed, a session's read and change of it recorded as made through that session, and one status line | 54 | 102 | n/m | n/m | yes |
| records | the manual says what is true now | 20 | 1 | 10 | 0 | yes |
| total | | 1,959 | 2,087 | 305 | 404 | |

The shared row is `wc -c / 4` of the crate's product files (`lib.rs`, `key.rs`, `pin.rs`, `text.rs`, `sign.rs`, `messages.rs`, `invitation.rs`, `store.rs`, `link.rs`, `address.rs`, `projects.rs`, `examples/done_test_client.rs`, which the script counts as product though it is a test tool) and the daemon's half (`shared_service.rs`, `shared_cli.rs`, `shared_suggest.rs`, `shared_place.rs`), and of the test files (`tests.rs`, `protocol_tests.rs`, `store_tests.rs`, `link_tests.rs`, `invite_tests.rs`, `address_tests.rs`, `projects_tests.rs`, the seven fixtures, the specification's examples among them, and the daemon's `shared_service_tests.rs`, `shared_cli_tests.rs`, `shared_suggest_tests.rs` and `shared_place_tests.rs`), measured that way at c15e429ae (rounded to the nearest thousand tokens), since `scripts/four-numbers.jl` does not know the crate yet (twice and cross are not measured, and the total is as before). The wire and chat rows are measured by the script at this change (the fake Slack's server code counts as product); the pages and projects-page rows are measured by the script at ba2ca4f86, the last of the five commits that added the page (at c15e429ae the page's files were 10 thousand tokens larger and its tests 38, by `wc -c / 4`, and the rows were not measured again); the other rows and the total are as measured at a25f3c39f. Outside the table: the vt100 fork (47 + 39, vendored, never loaded in a pass) and the shared test support (26).
The design records (51 ADRs and their index) and the old folder pages live in `docs/history/` and load nowhere.

## Contracts

Each subsystem's contract is the CLAUDE.md named here; it states the guarantees with their limits and tests, and wins
over this page. The table above says what each guarantees to the rest.

- **platform:** `rust/platform/CLAUDE.md`, crate `sot-platform`, depends on nothing of ours; every crate depends on it.
  Rests on: the OS. Owns no runtime state. Does not: start processes for anyone but the native launcher it hands out.
- **wire:** `rust/protocol/CLAUDE.md`, the frames and payloads between our programs (the lanes' frames are the capsule's,
  the sidecars' protocols the sidecars'). Rests on: serde, the compiler, platform. Owns nothing at run time.
- **chat:** `rust/chat/CLAUDE.md`, crate `sot-chat`, on wire, platform and `toml`. `sotd` builds its service on the configured hub alone (`rust/backend/src/chat.rs`), and admits each chat action through one recheck of its row and channel; its request ops, `chat.post_file`, `chat.delete_post`, `chat.read`, `chat.file` and `chat.seen` among them, are dispatched to it (`rust/backend/src/chat/ops.rs`; the setup's five in `chat/setup.rs`), and the watches and the `chat.changed`, `chat.status` and `chat.counts` events are served (`rust/backend/src/chat/watch.rs`, `chat/counts.rs`). Owns:
  normalization of Slack's message JSON into the wire's record (representation: wire's), `http`, the one door to the
  network, the Slack calls, the Socket Mode listener, and the configuration and channel mapping read through platform's
  config folder. Does not: hold a credential at rest, resolve a row, lock a workspace or file mail.
- **shared:** `rust/shared/CLAUDE.md`, crate `sot-shared`, on platform alone of ours. The client of the workspace protocol, with its own server in a
  separate repository, through which the people of a lab share a workspace. Owns: the key file per joined workspace and the
  copy and the queue of changes (`cache.json`, `outbox.json`) in the folder its caller names (the daemon passes `<state>/shared/<workspace id>/`); the protocol's text forms, the signature on a request, the join, read, change and log messages and the invitation, including one a member makes; the link, which holds one read open against the server, applies what it sends, sends the person's changes in order, retries by the protocol's table and says in words why it stopped. Sends a signed request only through the pinned connection, once as signed. Its test tool, an example, passes the protocol's done test by hand. Does not: build presence, start a link (the crate starts none; the daemon's half of this subsystem, `shared_service.rs` and `shared_cli.rs` in `sotd`, with `shared_suggest.rs` and `shared_place.rs`, starts one for one workspace at a time, with `sotd shared join`, `node` and `invite`, the page verbs' capability, a session's `sot-fe shared read` and `change`, and a window's `shared.projects`, the tree of projects with their places, goals and tasks, `shared.open_place` and the event `shared.changed`, which tells a window to read the tree again; its contract's guarantees 15 to 23), run in the window, which asks the hub's daemon.
- **topology:** `rust/topology/CLAUDE.md`, crate `sot-topology`; the daemon's half is in `sotd`. Owns: the hub's
  hosts.toml and the generated relay units. Does not: hold the window's or the daemon's connections.
- **containment:** `rust/containment/CLAUDE.md`, crate `sot-containment`, on platform alone. Owns: the registry of
  contained trees and the guard. Does not: decide when to end anything.
- **lifecycle:** `rust/backend/src/lifecycle/CLAUDE.md`. Rests on: containment, rows' end API, server's accept loop.
  Owns: `held.json`, the leases, the terminal. Does not: end rows itself, contain a child.
- **server:** `rust/backend/src/server/CLAUDE.md`. Services reach it only through their handler arguments. Owns: the
  listener, the roster, the op table. Does not: implement any op beyond hello, ping and the handoffs.
- **rows:** `rust/backend/src/rows/CLAUDE.md`. Rests on: capsule, agents, containment, platform. Owns: the registry, row
  tomls, state folders, work-state, a session's project, the reading of the widgets in its folder (`.sot-widgets/`, small files
  by which a job shows how it is going), and the folders of the projects' chats (`~/sot-projects`), running and ended, with what is in each: the links
  to places and the record (`.sot/chat/record.toml`) by which an ended chat is listed, started again and deleted. Does not: run the agent's terminal, decide when rows end, read a screen for mail.
- **capsule:** `rust/capsule/CLAUDE.md`, crate `sot-capsule`, on platform and wire alone. Does not: know about rows,
  mail or windows.
- **messaging:** `rust/backend/src/comm/CLAUDE.md`, written from decision 0031, which wins where they differ. Comm is
  one implementation, in `sotd`; the commands sessions type are thin wrappers. Rests on: platform, rows, topology.
  Owns: `~/.sot-comm`, `sotd comm`, the wake. Does not: work-state (rows').
- **agents:** `agents/CLAUDE.md`: the launch recipe in `rust/backend/src/agents/`, the agent layer the installer writes
  and the shell tools. Rests on: rows, messaging, distribution. Does not: run the agent's terminal, decide when a row
  starts or ends, read or write mail, drive the window.
- **files:** `rust/backend/src/files/CLAUDE.md`. Rests on: containment (gio trash), sidecars (the kernel's previews).
  Owns: `.concept/`, `.sot-trash/`, the watches. Does not: interpret file content.
- **sidecars:** `rust/backend/src/sidecars/CLAUDE.md`. The REPL announces its browser ports through a capability pages
  owns, so sidecars names nothing in pages. Rests on: containment, platform, the julia resolver, capsule (the REPL
  folder's fence, the birth claim, the endpoint), rows' durable parent (through `HostBirth`). Does not: serve pages.
  Its child primitives (a child's folder, its display, its stderr tail) and the Julia resolver are the crate
  `sot-sidecar-child` (`rust/sidecar-child/`), which calls nothing of the daemon's. The crate `sot-repl-host`
  (`rust/repl-host/`) holds the REPL child's recipe and the REPL host (`sotd repl-host`), its relay and its lane; no
  daemon starts a host yet.
- **pages:** `rust/backend/src/pages/CLAUDE.md`. Rests on: topology, sidecars (Pluto's grant), containment. Owns: the
  grant tables (memory only). Does not: render documents itself.
- **projects-page:** `rust/backend/pages/CLAUDE.md`, the page the overview shows: a plain web page with no build step and
  no library, `rust/backend/pages/projects/`, which pages serves to a window through `projects.page` with two rights, the
  shared right and the reply right for all sessions. Rests on: the page verbs, and the address's fragment, in which the
  window says what to show. Owns: what a person is shown and may do there, every rule in `view.js`. Does not: load or ask
  for anything at another address, or act without a person's act. Its worked cases run in node with the daemon's unit
  tests; its check in a browser is run by hand.
- **fe-net, fe-ui:** `rust/frontend/src/net/CLAUDE.md` and `rust/frontend/src/ui/CLAUDE.md`. fe-net rests on wire, topology, platform, lifecycle's window lease; owns
  the connection set and `session-<host>.json`; does not touch view state. fe-ui rests on fe-net, the capsule's attach
  client, winit and wgpu; owns all view state and UI persistence (D4). The crate `sot-webview` (`rust/webview/CLAUDE.md`)
  is fe-ui's too, a leaf on platform: the surface the window drives a system web view through and the rules every view keeps.
  It builds a view on Windows, and on Linux under X11 through a helper process (`sot-webview`, a binary behind the crate's
  `helper` feature, built by `scripts/build-webview-helper.sh`) that the window starts beside its own program; the window
  depends on the crate (the glue of the home page, the preview's page and the overview, with its own recorder in its
  tests) and links no GTK or WebKit. Projects mode is fe-ui's (its contract's section of that name); which
  projects are at the top level and which are part of which is the hub's daemon's answer, never the window's.
- **distribution:** `scripts/CLAUDE.md`: the release path, the installers, the publish guard. Rests on: the release
  tag, `sotd` subcommands, GitHub releases. Owns: `$PREFIX`, the units, the comm install. Proven only at the release
  gate: the Windows converge and an old prelude's handoff on a glibc 2.31 host.
- **records:** the manual says what is true now; a design not built is marked unbuilt; no private names. The package
  page and the contracts are the only descriptive records a session loads.

## Depends on

Today (crates): platform <- {containment, protocol, capsule, updater}; protocol <- capsule (the row socket's frames,
since 6c-1a1); protocol <- chat; platform <- chat; chat <- backend; platform <- shared <- backend; {protocol, capsule} <- topology;
{platform, protocol, containment} <- sidecar-child <- backend; {sidecar-child, capsule, containment, platform,
protocol} <- repl-host <- backend; the backend depends on protocol, topology, updater, containment, capsule, chat, shared,
sidecar-child, repl-host and platform, the frontend on all of those but containment, chat, sidecar-child and
repl-host, and on webview (a leaf: it depends on no crate of ours). Wire
(protocol) depends on platform alone; topology on wire, platform and capsule (the capsule's `Endpoint`); containment
on platform alone. Inside `sot-backend`
(one binary, no library target) the modules form one cycle: {agents chat clients comm files lifecycle pages rows server
sidecars topology update}; inside the frontend, {lease net pages ui}; inside sot-capsule, {capsule endpoint
row supervisor} (since 6d-1; the local transport went to platform).

Target (one crate per subsystem, acyclic; a call the contract does not name does not build):
- platform -> (none)
- wire -> platform
- chat -> wire, platform
- shared -> platform
- containment -> platform
- capsule -> platform (and its own store, leg, supervisor, lanes, attach client inside, or the D2 replacement)
- topology -> wire, platform, containment, capsule (the lane client's endpoint)
- sidecar-child -> wire, platform, containment
- repl-host -> wire, platform, containment, capsule, sidecar-child
- files, agents -> wire, platform, containment
- sidecars -> wire, platform, containment, sidecar-child, repl-host
- pages -> wire, topology, containment, sidecars (Pluto's grant read through a narrow trait)
- messaging -> wire, topology, platform, containment
- rows -> capsule, agents, sidecars, files, messaging (handle binding), containment, platform
- sotd (binary): server, lifecycle, the op table, the wake (needs rows and messaging), update ops -> all of the above
- fe-net -> wire, topology, platform; fe-ui crates -> fe-net, capsule (attach client), webview; sot (binary) -> fe-*
- webview -> (none)
- distribution: scripts, the updater (-> platform), and `sotd` subcommands

The cuts this needs, each a named change in a pass: the op table moves into the binary and every service exports
handlers that take an explicit context (today services call `dispatch` and the server calls services); lifecycle asks
rows through an end API instead of reaching into them; rows owns the declared handle and messaging reads it; sidecars
announces browser ports through a channel pages owns, instead of calling pages; pages takes a window key instead of
the roster's `ClientGuard`.

## Platforms

Same on all three except: containment (Linux: guard subreaper; macOS: only controlled ends end children, the birth
lock; Windows: jobs and console groups); server (Unix: peer uid at accept; Windows: the pipe's owner-only descriptor
and inbound buffer); rows (a project's chat, and with it a project's place, is refused on a Windows hub); capsule (pty on
Unix, ConPTY on Windows); sidecars (Linux only: the per-child X display, the REPL
host's guard and the local monitor sampler; a REPL outlives its daemon on all three, on Windows only where every job
above the daemon allows its host to break away); web views (the system's own: WebView2 on Windows, built in
`sot-webview` and checked in the gate only by compiling; its sixteen desktop tests are in no gate; eleven of them were run
once, by hand, on a hosted Windows runner on 2026-12-21: eight passed, the two chord tests saw
no key, and one failed, WINDOWS-VIEW-ASKS-THE-OTHER-ORIGIN, open. Of the five written since, the one for a new fragment
passed on such a runner; the one for a page's `focus` and `blur` ran there once and has not run since its check was
corrected; the one for a load that a later one overtakes passed on a person's Windows computer on 2026-12-26, as did the
one for a load that fails, one of the eleven; and the two for the click into a page and for the arrows a page's title names
have never run; on Linux under X11 a WebKitGTK helper
process of its own that the window starts, tested under a virtual display and not yet used by a person at a window; none on
macOS or Wayland);
distribution (sh and systemd on Linux, sh on macOS, PowerShell 5.1 and a launch supervisor on
Windows).

## Decisions in force (settled 2026-10-20)

- **D1 comm is one implementation, in the daemon.** The daemon is the one writer of inbox and registry and the one
  answer to "who am I"; hooks and scripts call one `sotd comm` command. Shipped as 0.7.0.
- **D2 the capsule is a per-row supervisor** that survives the daemon; scrollback is a bounded file (attach carries
  200 rows), so a reboot still shows the old screen; recovery is resume by id. Done test: `/resume` in a row lists and
  resumes that project's earlier conversations; a row survives a window close and a daemon restart; attach shows the
  screen at once. Command-line resumes (`--resume <id>`, `ccb --continue`, `ccx --continue`) are argv to the agent.
  The row socket speaks wire's frames and its hello carries its own row-protocol number, so a daemon update never
  strands a live row.
- **D3 sidecars.** The kernel, the REPL, Pluto and the monitor sampler stay; the Linux per-child X display stays (a
  security boundary).
- **D4 the frontend splits into five crates** along the event router (`drain_events`): app and render; chrome, input,
  help and persistence; navigation and session; agent pane and drawer; preview with the control surface. Held to the
  cross-crate call count (the fourth number). No cut is possible while the window's `State` stands (Rust allows an
  inherent impl only in its defining crate), so short passes first move each cluster of `State` fields into a type
  with private fields and no open mutation, and replace any scan over it; each is judged by whether the next change
  needs less surrounding knowledge. The five crate cuts follow as moves.
- **D5 the installer's logic is in Rust** (`sotd install`); `install.sh` and `install.ps1` fetch, verify and exec it.
- The repo's committed permission settings (`.claude/settings.json`) allow its own build, check, test, lint, gate,
  pack, workflow-run and install commands and reading its releases; nothing in them tags or releases.

## Order of passes (the standard for a landing)

A plan states the change: its rules, the files it touches, and its product and test lines. It never states a duration
or an estimate. The load (every file the change reads or writes, whole and once, `wc -c` / 4, with the contracts it
edits and those that cite them) decides the context that holds the change whole; it never decides the number of
landings, and a change is split only when the change itself is large. A planner prompt asks for the change and its
traps, never a load split or a time. A landing's record gives its minutes and where they went, and no code change takes an
hour (the maintainer, 2026-11-07). Each new rule gets one test, red before the
change, and the proof is the build, the existing suite and those tests. A landing's record, with its measured times,
goes to `docs/history/passes.md`, which no pass loads, not to this page; the same file holds the pass table, the
earlier text of the sections above and the integration-test assignment by pass.

## State

### The 0.8 line: the branch `line/0.8`, version 0.8.0-dev, in no release

What this part tells is on that branch and not on `main`; the branch holds all of `main` up to a87430463. The rules and
their limits are in the contracts (fe-ui's section Projects mode, and those of rows, files, shared, chat and the page), the
manual's `guide/modes.md` describes the mode and the Queue, and the end of `docs/history/passes.md` has each landing's
record, with what was run and what was not.

Who has used it. A build of the line has run on the hub since 2026-12-22 and later ones after it, each installed on the
maintainer's word, and every session was there after each. The build of c15e429ae has run there since the morning of
2026-12-26, and on one Windows window computer since the evening of 2026-12-25. The maintainer used Projects mode at a
window on Windows on 2026-12-22; what the maintainer asked for or reported from that day to 2026-12-25 is told below with
the thing it concerns, and no person's use is recorded of anything else here. Sessions operated the built window under a
virtual display on Linux, with stand-ins for the agents, for the workspace's server and for Slack. No window of the line
has run on macOS.

Projects mode, which the maintainer asked for, is a fifth mode of the navigation pane: the shared workspace's projects as
a tree with the person's sessions in them. `p` in the navigation pane enters it, so the key that pins a file in Files mode
is `Shift+p`, and `Primary+p` goes in and out of it from any pane. The session strip is not drawn while the mode shows.
The maintainer asked on 2026-12-22, after using the mode, for that key and for the strip to be left out. The tree's first
row names the workspace or says why there is no tree. Beneath it are the top-level projects, then `Others`, every other node the person sees, of any
type, then the `Sandbox`, every session of the connected computers that no project of the tree lists. The top level is the
person's own list where the server holds one, which the window reads and cannot change yet; otherwise it is the projects
that are part of the workspace itself, or, where the server is not known to keep links, every project that is part of no
other. A project opens onto seven rows, each with its count: its goals and tasks, its subprojects, its chats, and its
places, the folders and repositories its members point at, in four groups, code, data, results and references. While the
mode shows, the hub's daemon tells each window that the tree may have changed, and the window reads it again with no key
pressed; a computer whose connection is down keeps the rows it last listed.

The overview: beside the tree one pane shows the Projects page that comes with the hub's own release, in a web view of
its own, and tells it which row the cursor is on. It needs no setting, and the person's home page has no part in it. The
page draws the projects as cards, with their goals, tasks, places and sessions, marks the goal or the task the tree's
cursor is on, and holds the Queue. It may read and change the shared workspace and answer any session's question, as a home
page may, and it moves the tree's cursor. The maintainer decided on 2026-12-21 that its source is in this public
repository, with plain names. The overview takes the place of the preview and the agent pane on every row but the shown
session's own and those of a place opened in that session; while an open drawer leaves the two panes uneven it takes the
place of the preview alone. It never comes up over a pane that has the keys, and the agent's terminal beneath it is not
resized. What is typed in the page and not sent is still there when the mode is left and entered again. Where no web view
can be made (macOS, Wayland), where the hub's daemon is older than the page or gives none, or after its view has ended, the
two panes show on every row and the status line says why.

The Queue is the page's list of the questions that wait on the person. `Ctrl+q` shows it from any pane, in every mode,
which the maintainer asked for on 2026-12-25: the first press shows the questions of the session the window shows, the
second those of every session, and the third closes it and gives the keys back to the pane that had them. Closing the
window is `Ctrl+Shift+q`, where it was `Ctrl+q` through 0.7; a keys file that still gives `quit` the chord `Primary+q` keeps
it on Windows and Linux and leaves the Queue without a key. `Ctrl` with the up or down arrow goes along the cards, and with
the right or left arrow opens or shuts a card's decision page beside it, the keys the maintainer asked for on 2026-12-23;
the arrow and page keys and Space scroll the open page. The keys start on the answer the session recommends, and each time
the Queue has moved them by itself Enter, Space, `D` and Tab answer nothing until a second has passed with no key pressed.
A session of another computer has at most the text of its question there, with no answer to give.
On Windows the key did not work at first. The maintainer reported on 2026-12-25, at the Windows computer that has
c15e429ae now and had an earlier build then, that it made something flash and nothing stayed. The cause was found the same evening from the window's
status line: WebView2 ends a load that a second address overtakes, and the window took that for the page's end
(QUEUE-KEY-CLOSED-ITSELF-ON-WINDOWS, Closed). In c15e429ae a failed load ends a view only when no other load is still to
come, and the Queue's page loads once. The maintainer reported that evening that the way around in the earlier build, the
page loaded in Projects mode first, seems to work. Two of the web view's desktop tests, for an overtaken load and for one
that truly fails, passed on that computer on 2026-12-26. The first use of the repair by a person is not reported yet.

Goals and tasks are in the tree since 2026-12-25, when the maintainer approved it. Under an open project they come first:
the tasks of no goal, then the goals, each onto its tasks, the unfinished tasks in the order they were made and then the
finished, with a line through a finished title. The tree shows them and changes none; a person changes them in the page or
asks a session to. Where a workspace holds more of them than one message carries, the finished are left out first, then
all, and the row says so. Sessions saw them in the built window over a made-up workspace; no person has seen them yet.

A project's chats. A project has as many chats as the person starts, where it had one before 2026-12-25. Each is a session
on the hub in a folder of its own, which the hub's daemon makes under `~/sot-projects` and which only the person can open.
`Primary+Enter` on a project goes to the chat the window shows, else to the first that runs, else it opens the last ended one
again, and where the project has none it asks whether to start one with Claude or with Codex; `Primary+n` asks for one more.
A chat is kept when its session ends, which the maintainer approved on 2026-12-25: it stays under its project, marked with
the day it was last used. Enter opens it again, a Claude chat in the conversation it had, where Claude Code still holds that,
and a Codex chat in a new one. `Primary+Shift+x` pressed twice ends a chat, and on an ended one it asks and then moves the
chat's folder to the trash. A Windows hub makes no chat, since the folder cannot yet be made the person's alone there.
Sessions saw all of this in the built window with stand-ins for the agent and for the system's trash; no person has used
the kept chats yet, and no real Claude chat is recorded as ended and opened again.

Placing: `Primary+Shift+p` holds the session under the cursor, and the same key on a project places it there, or on the
Sandbox takes it out. The session's own computer keeps its project across restarts. No session is placed by itself: the
hub only suggests a project for a session whose folder is in a git checkout that a project points at.
Places: `Primary+Enter` on a place opens it as files of a chat of the project, through a link the hub makes in the chat's
folder, with the chat's agent beside them. A member who may edit a place can point it at any folder of the hub's
computer, and no list says which are allowed, so a place opens only after the window has drawn its whole address, on its
row or, where the row is too narrow, in a question that `y` answers, and only while the hub's record still has that
address. No write the daemon makes for a client reaches a place through its link: a save, a new folder, a delete, an
upload, an image's pixel size, a Quarto render and a Pluto notebook are each refused with words that say where the file
is. The chat's agent can edit it, as any program run in that folder can.

Typing is kept from an agent that is out of sight, by two rules of 2026-12-25, each made after sessions operating the
built window saw a sentence and its Enter reach the wrong agent. When the shown session ends and the window goes on to
another by itself, the rest of the sentence reaches no session, no draft and no key of the tree until the person's next
act: a click, a chord, a key that types no text, or going to a session
(TYPING-GOES-TO-THE-NEXT-SESSIONS-AGENT-AFTER-AN-END, Closed). And in Projects mode a sentence typed while the overview
covers the agent pane goes nowhere and the status line says so, where four fast letters had sent it to the covered agent;
the words for a chat just asked for still reach it.

New posts in Slack. The maintainer reported on 2026-12-23 never having seen the count of new posts work, decided on
2026-12-24 that every unread post counts, and reported on 2026-12-25 that the counts do not go down when messages are read
elsewhere. The number after a session's name now counts every post but the person's own, a session's included, and the
replies in the threads they started, replied in or were named in. Reading a channel or a thread in Slack's own app clears
it, since the hub asks Slack how far the person has read; that needs four user permissions which a Slack app connected
before lacks, and the Chat panel's foot says which to add. The panel draws a `New` line above the first new message and
ends a thread's line with `2 new`, which the maintainer asked for on 2026-12-25, and the end of a marked message stays above the
prompt, where the maintainer had reported on 2026-12-24 that it was cut off (CHAT-COUNT-IGNORES-SLACK-READS-AND-REPLIES,
CHAT-COUNT-KEPT-A-THREAD-READ-IN-SLACK, CHAT-PANEL-SHOWED-NOT-WHAT-WAS-NEW and CHAT-MESSAGE-END-CUT-AT-THE-PROMPT, Closed,
which have the limits). Sessions saw these with a stand-in for Slack.

The shared workspace's client has new parts for the mode. In the crate, `projects.rs` is the one function that says which
nodes are projects, which are at the top level and which are part of which, with each one's places, goals and tasks, so the
window and the page draw one tree; and a node's `top_level`, the person's own list and a field of the protocol's revision
11, is among what a page or a session may change where the server has that revision. In the daemon, `shared_suggest.rs`
suggests a project for a session and `shared_place.rs` opens a place; a window asks with `shared.projects` and
`shared.open_place` and is told of a change by the event `shared.changed`, and a page reads the same tree by a fourth
shared verb.

Also on the branch: widgets, small JSON files in a project's folder (`.sot-widgets/<name>.json`) by which a job of any
language, on any computer that has the folder, shows how it is going as a text, a bar, a line or an image; `sot-fe widget`
writes one, the daemon reads the folders of its running sessions while a window is connected, the window's Widgets drawer
(`Ctrl+w`) shows those of the shown session, and pressed again those of every session on every connected computer over the whole window, and a page reads them from the sessions' states. `Ctrl+w`
no longer reaches the program in a pane, where a shell and Claude Code delete a word with it. They were one value a session in the daemon's memory until 2026-12-26. In every mode a
folder's listing holds about 5,000 entries of ordinary names and says how many it leaves out, and a folder that does not
answer in 10 s is said not to have answered. The daemon watches the files of the sessions a window shows and of no others,
where on a computer with 70 sessions 10 had been left with no refresh (SESSIONS-WITHOUT-FILE-WATCHERS-PAST-THE-SYSTEMS-LIMIT,
Closed). A Claude agent that was killed comes back in the conversation it had, seen with a real Claude Code on a Windows
computer on 2026-12-24 (KILLED-AGENT-LOST-ITS-CONVERSATION, Closed). A narrower terminal wraps its history again
(TERMINAL-FEWER-COLUMNS-CUT-LINES, Closed), and a view scrolled back keeps its line through a change of size
(AGENT-PANE-RESIZE-LOST-THE-PLACE, Closed). The keys from one session to another act while a file is open in edit mode
(SESSION-KEYS-DEAD-WHILE-A-FILE-IS-EDITED, Closed), and a chord held from a page acts once
(CHORD-HELD-FROM-A-PAGE-ACTED-TWICE, Closed). And a session in a row is told at its start, as an order, that every Julia run goes
through its REPL.

Faults seen and open: on Windows, at times, the window takes no keys after a click in the agent pane
(AGENT-PANE-CLICK-THEN-NO-KEYS-ON-WINDOWS); the Julia kernel that a session's first preview starts runs until the daemon or
the session ends, so a window that goes through many sessions leaves one for each (KERNEL-NEVER-ENDS-IN-A-VISITED-SESSION);
a place that is no repository and whose role is none of data, results and references has no row in the tree, with nothing
to say so (PLACE-OF-ANOTHER-ROLE-HAS-NO-ROW-IN-THE-TREE); in the page, the open Queue covers the Sandbox's card
(PAGE-QUEUE-COVERS-THE-SANDBOX-CARD); and a long row drawn whole over the preview shows its number of new posts in the
row's gray (COUNT-GRAY-WHILE-ITS-ROW-SPILLS).

### The releases, and what `main` holds

v0.7.6 is published (2026-12-08), and a plain install moves a computer to it; `docs/UPDATE-AGENT.md` is the one update
procedure an agent follows, from any 0.6 or 0.7 install. It is a fixes release, cut from `main` that morning as a final
with no candidate, as 0.7.5 was, on the maintainer's word in a session's pane, after the whole local gate had passed at
the commit before the release's; its release workflow's builds, smokes and install smokes passed. It was installed by
archive on the hub before noon (the daemon restarted on the maintainer's word, ending seven open REPLs, and every
session was there after it), and published within the hour on his word in a session's pane. The hub, installed by
archive, stays pinned at the release until a plain install. That evening the session of the window computer the
maintainer uses moved it to the release by a plain install, on his word in its own pane (its daemon restarted, ending
one open REPL), and the comm matrix then passed between it and the hub, six lines of six. It is 0.7.5 with what this
page names past 0.7.5 below.
On `main` since 2026-12-09, used by no person, after the maintainer asked on 2026-12-08 that a session's Julia REPL
outlive a daemon restart: a session's REPL keeps its process and variables across a daemon restart on Linux and macOS
(an update's restart, a launcher's replace, a crash, and a stop of the daemon's unit where the user manager gives the
durable parent a scope of its own) and on Windows (an update's restart, a launcher's replace and a crash, where every
job above the daemon allows the REPL's host to break away from it; elsewhere the host tells the daemon at its start
that it will not outlive it, and the update and the launcher's notice name that REPL); a Close and a session's removal still end
it. The update's question, the installer's refusal and the launch notice name only the REPLs a restart ends (a
REPL that outlives the restart is not named, and Pluto alone is named as Pluto), and a move back to an older release,
by a rollback or by an older installer followed by the daemon's restart, ends the REPLs first, so no session gets a
second Julia. A start after such a restart reaches every live REPL before it answers a window, so the REPL reads live
at once; a run begun before the restart reopens in its window, or opens, marked carried, in a window started again on
the same computer, shows what it printed while the daemon was away (its last 64 KiB of text), goes on with what it
prints from the reconnect, and can be interrupted; and a REPL of another version than the daemon's, or one that ended
while no daemon ran, says so at the next run, one that a reboot or a logout ended as ended with the computer or its
session (REPL-SURVIVES-DAEMON).
v0.7.7-rc.1 (2026-12-14) is an unpublished draft, cut from `main` that evening; its release workflow's run passed. It
was installed by archive that evening on the hub and by its own session on one window computer, and the comm matrix
passed between the two the next evening, six lines of six. No person's use of it is recorded. v0.7.7-rc.2 (2026-12-17)
is an unpublished draft, cut from `main` that evening on the maintainer's word in a session's pane, after the whole
local gate had passed at the commit before the release's on its second run (the first run failed one test of the chat's
retirement while other jobs loaded the gate's computer; `docs/defects.md`, CHAT-RETIREMENT-TEST-BOUND-UNDER-LOAD); its
release workflow's builds, smokes and install smokes passed. It carries everything this page says is on `main` up to
that day, the daemon's half of the shared workspace, a session's read and change of it, the Slack counts, the window's
home page and a live page in the preview pane among them. It was installed by archive within the hour by the
maintaining session on the hub (the daemon restarted on the maintainer's word, every session was there after it, and
that session's own REPL kept its process and a variable set before the restart, the first REPL seen to outlive a daemon
restart on the hub) and by their own sessions on two window computers, and the comm matrix then passed between the hub
and each, six lines of six. The maintainer used it that evening at a window, with the example page
`examples/preview/sample.html` shown live in the preview pane, and reported that its figures and its video work, that
its math is not rendered (PREVIEW-EXAMPLE-PAGE-MATH-BLANK, Closed), that Escape did not undo the preview pane's fill of
the window (PANE-PAGE-ESCAPE-DID-NOT-UNDO-THE-PANE, Closed), and that the home page's key, three keys at once, is too
hard to press for something meant to be opened often. On `main` since 2026-12-18, used by no person yet: the home
page's key is `Ctrl+h` on every system, and Escape from a page in the preview pane is the window's, undoing the pane's
fill of the window and then the wide preview (a page's own dialog or menu no longer gets Escape, and a program in a
terminal no longer gets `Ctrl+h`). Also on `main` since 2026-12-18, asked by the maintainer that day and used by no
person yet: the preview pane's edit mode is entered with `Primary+e`, and `Primary+e` or Escape leaves it; every key
whose effect leaves the window's own view (a run, a download, an upload, opening a file or its docs, an execute, a
capture, a copy of a path or of code, ending a session) is a `Primary` chord where it was a bare key; and four keys
typed within a second in a pane that takes no text, not all alike and at least one of them bound to nothing there, go
to the shown session's agent pane, which takes the focus, with the navigation pane's mode put back (input's contract
has the limits). Also on `main` since that day: a daemon started over ssh on a Windows computer, where Windows refuses
to follow the release junction a non-administrator made, finds the release's files by the junction's target, where it
had fallen back to the build machine's path and its sessions' REPLs never started, as a session operating the product
there saw (RESOURCE-LOOKUP-FOLLOWED-THE-RELEASE-JUNCTION, Closed; its Windows test of that refusal is run by hand and
has not run). On `main` since 2026-12-20, seen by no person in a window yet: the example page draws its math with a
copy of KaTeX kept in a folder beside it, written as the project log's pages write theirs, where it had loaded
MathJax from an internet address, which a page in the preview pane never reaches; a test fails when an example page
loads anything from an internet address or names a file that is not tracked. A page of a person's own that loads
from the internet still gets nothing from it in the pane.
Also on `main` since that day, used by no person yet: a window chord held past the key repeat delay no longer sends
its repeats to the program in a pane, where a held `Ctrl+h` with no home page set had sent Backspace to the agent
pane, as a reviewer operating the window saw. A repeat belongs to whoever took its press, so a chord that acts once
does nothing on its repeats whatever the first press changed (Escape held after it restored a maximized pane no
longer reaches the agent), while moves, scrolls, page turns and the REPL's interrupt repeat as before; and the Linux
web view helper no longer tells a chord again when a held key moves the keyboard onto a page
(HELD-WINDOW-CHORD-REPEATS-REACH-THE-TERMINAL and HELD-CHORD-TOLD-AGAIN-BY-THE-LINUX-HELPER, Closed; input's
contract has the limits).
Also on `main` since that day, used by no person yet, two things a session operating the product had seen on
2026-12-18. The hub's `sotd status` says in words that no daemon answered on a computer whose connection closed
before any reply, and where the reason is written, where it had said only that the hello ended after 0 bytes
(STATUS-NO-DAEMON-READS-AS-EOF, Closed). And a computer whose daemon holds no link to the hub says so, where only
its daemon's log had: its own `sotd status` says the link is down, since when and after how many tries, also when
the link could not be started; the hub's status and the reason of a failed send say since when the hub has held no
link from it; and the window puts `[no hub link]` on that computer's row of its Sessions list
(HUB-LINK-FAILURE-TOLD-NOWHERE, Closed). The state is held in memory and told as one added field of the daemon's
`version.query` answer, which an older window or daemon ignores, so "since" starts again with the daemon that tells
it, and the window, which asks each daemon it is connected to once a minute, marks only a computer it is connected
to.
Also on `main` since that day, used by no person yet, after a session operating the product saw on 2026-12-20 that
mail filed to a Codex session at rest after an interrupted turn started no turn: such a session says that its mail
waits. Codex (0.177.3, measured in an isolated program on Linux) accepts the daemon's queued request, holds it
while the conversation's last turn was interrupted, and runs it when the next turn ends, and nothing a second
process does starts it. So after an interrupt of the session's current turn the window's Sessions list marks the
session `[mail waits]` and `sotd status` names it and says to type a prompt in it, until the conversation's next
prompt; a send still says `filed`, nothing is typed into the session, and `sot-fe restart` still refuses it, since
a restart would end the conversation (CODEX-MAIL-WAITS-AFTER-AN-INTERRUPT, Closed, which has the limits: the mark
follows the last interrupt the session's hooks told, so a missed hook or an older install hides it).
Also on `main` since 2026-12-20, used by no person yet. The maintainer asked that day whether the next candidate
was ready to become the release; it was not, so the maintaining session read the whole defects list for open
faults a person or a session had met, and had the built window operated under a virtual display with real key
presses, which no change of 2026-12-18 to 2026-12-20 had been. What that found and what is fixed of it:
a pane's title stays on its top border while the pane has the keys, where the Chat panel's setup step, channel
and state words, the preview's file name and pin and the Monitor's computer had not been drawn while the pane was
in use; one function fits that row for every pane, in the order of the pane's name, a status word that answers a
key, the title, the idle status words and the key hint, each cut with a mark where it does not fit and the hint
whole or absent (CHAT-TITLE-COVERED-WHILE-THE-PANEL-HAS-THE-KEYS, Closed; a reviewer saw it in the built window
on Linux). A page in the
preview pane is laid out at the pane's size from its first view, where the operated window had drawn the
example page as wide as the window and clipped it until the pane was resized once
(PANE-PAGE-BUILT-AT-START-UP-SIZE, Closed; seen in the built window on Linux; the Windows view is built by
other code, unchanged and not run with it). At a question the window asks in one line, the letters the line
names answer it, where in a pane that takes text they had been read as typed text since 2026-09-06, so `y` did
not discard an edit at the editor's question (QUESTION-LETTER-KEYS-WERE-TEXT, Closed; seen wrong in the
operated window before the fix). A Claude session at rest whose unread mail has had no wake typed
for two minutes is marked `[mail waits]` in the Sessions list, whatever kept the daemon from typing the wake
(text waiting unsent in its input box, a dialog, a screen it cannot read), and `sotd status` names it with the
reason and what to do (WAKE-WITHHELD-BY-TEXT-IN-THE-BOX-UNSHOWN, Closed, which has the limits; not seen on a
live session). On a hub whose reverse tunnels are enabled, the dry run of `sotd topology apply` names no change,
where on systemd 249 it had named every tunnel (TOPOLOGY-APPLY-LISTS-ENABLED-TUNNELS, Closed), and a
`topology sync` that cannot reach the hub says why or what to check, where it had said only that a bound passed
(HOSTS-SYNC-TIMEOUT, Closed; why ssh waited on the Windows computer where it was met is not established). A
daemon started on a socket path of its own starts sessions, since a session's supervisor makes the folder its
socket is bound in (ROW-SOCKET-FOLDER-NOT-MADE, Closed), and the comm matrix's first check reads its whole
input, with the scan for that mistake now covering the test scripts (MATRIX-PREFLIGHT-SIGPIPE, Closed).
A session then operated the window built with all seven, under a virtual display on Linux with real key
presses, that evening: each was seen working there (the mark for waiting mail with a stand-in for the agent's
input box, the sync's words with stand-ins for ssh), and so was everything the first run had seen working. The
maintaining session ran the dry run of `sotd topology apply` from that build on the hub, and it named no
change, where the installed candidate's named the three enabled tunnels. No person has used any of the seven.
That run saw two more things wrong, both fixed on `main` the same evening and used by no person: where a pane's
title was cut on its top border, the cut's mark touched the frame with no blank cell between, which had come
with the new border row, and the row now keeps a blank cell wherever its text meets the frame or the clock
(BORDER-TEXT-TOUCHED-THE-FRAME, Closed); and after a file was deleted in the navigation pane the selection went
to the tree's root, which was older, where it now goes to the row that takes the deleted row's place, else to
the row before it, else to the folder, also when another program removes the file
(DELETE-MOVED-THE-SELECTION-TO-THE-ROOT, Closed). Each was seen in the built window under a virtual display on
Linux by the session that built it. Also on `main` since that evening, used by no person: an install that
follows pre-releases never takes an unpublished draft as the newest release, asks GitHub's listing again without
its token when the token is refused, and takes the latest stable release, saying so on one line, when the listing
is refused without one too, where each of the three had failed the run or fetched files that do not exist
(INSTALLER-NEWEST-TAKES-A-DRAFT, Closed, which has the limit; its shell cases run in the local gate, its
PowerShell cases on the hosted Windows runner, and the release workflow's real installs passed with it).
On `main` since 2026-12-21, used by no person: a prompt a person types into a session leaves its standing question,
and the card in the person's list of questions, as they are, where any typed prompt had withdrawn the card and the
question was lost unless the session stamped it again. A question ends by the card's own answer, which the daemon
ends once it has typed the answer and the typing is confirmed, or by the session's own closing marker line or
stamp; and the answer to one of Claude Code's own question dialogs ends that dialog's question alone, a dismissed
dialog's at the person's next prompt (TYPED-SIDE-QUESTION-WITHDRAWS-A-STANDING-CARD, Closed, which has the limits:
an answer typed into the pane leaves the card until the session closes a turn with a marker line; and after an
interrupt a Claude session's card is hidden until a later turn ends). Run with the built daemon and the
installed hook scripts in a scratch home by its builder and by a reviewer; sessions load their hooks and skills from
their computer's install, so it reaches them with a release. Also since that day, used by no person: a question
dialog the agent opens while a session's card stands leaves the card exactly as it is, and the dialog's answer or
dismissal ends nothing, where the dialog's text had replaced the card and its answer had then ended the one
question left (QUESTION-DIALOG-REPLACES-A-STANDING-CARD, Closed, which has the limits: the second of two dialogs
open at once with no card standing keeps the first's question; the stamp reads the row's entry and writes in two
steps). Run by its builder with the built daemon and the staged hook scripts in a scratch home.
Also on `main` since 2026-12-21, on Linux only and used by no person: when the preview pane goes from one page to
the next, or returns to a session, the pane holds the window's own frame until the next page has drawn, where the
view had shown the page it left for 8 to 24 ms and for as long as a slow page took to answer. WebKitGTK draws
nothing while its view is unmapped and paints the last frame it received when the view is mapped again, so the
helper keeps a view between pages mapped where no part of it is on the window and moves it in at the next page's
first draw, or 2 s after the address was given (PANE-PAGE-SHOWS-THE-LAST-PAGE-FOR-A-FRAME, Closed; the web view
contract has the rule and the premise it rests on). A reviewer ran it under a virtual display with software
drawing and found two orders it missed, both closed the same day: a file that changed while its pane was covered
shows as it changed at the uncover, and a page's draw moves the view in only for the address it was drawn for
(PANE-PAGE-PARK-MISSES-TWO-ORDERS, Closed). The Windows view, which is other code, is unchanged and not measured
(PANE-PAGE-SHOWS-THE-LAST-PAGE-ON-WINDOWS, a note).
A session then operated the window built from `main` that morning, under a virtual display on Linux with real key
presses, with stand-ins for an agent, for Codex and for ssh: of 53 things looked at, 47 were seen working (the
page changes in the preview pane, the border's blank cell, the selection after a delete, a question that stands
through a typed prompt and through a dialog with the hooks run by hand, a send beside a silent link, and what the
two runs of 2026-12-20 had seen), two were not seen (the Queue page, which is not this repository's, and the text
a copy from a PDF page puts on a clipboard), and four were reported wrong, all four closed on `main` since the
same day and used by no person. A return to a session that shows a page, and the home page turned off over one, drew
the page's file as text for a frame, then the window's background, then the page; now the pane draws neither the
text nor the page while the page is on its way, so the window's background shows for about 0.3 s until the page's
first draw, and where the daemon does not answer the ask in 2 s the pane draws the file's text as it did before
(PANE-PAGE-RETURN-FLASHES-THE-SOURCE-TEXT, Closed). The help chord, with the keys on a page, seemed to do nothing;
now the actions box it opens stays over the page for its five seconds, Escape closes it and a second press opens the
Help drawer, and the Windows view's telling of the chord is read from code and not run (HELP-CHORD-DEAD-ON-A-PAGE,
Closed). The other two: an inline formula that does not fit what is left of its line goes to the next line whole,
where it had been cut at the pane's edge (INLINE-MATH-CUT-AT-THE-PANE-EDGE, Closed); and a long file name's row drawn
past the navigation pane was that pane's spill, a feature the run did not know, and the same row at rest now ends at
the pane's edge with the window's mark for cut text, where it had been clipped with nothing to say so; a double-width
name's row was seen above the bottom border, at rest and while spilled (NAV-ROW-LONG-NAME-DRAWN-PAST-THE-PANE,
Closed). Each was seen in the built window under a virtual display on Linux by the session that built it.
A second session then operated the window built from `main` at the landing of the two page fixes, under a virtual
display on Linux with real key presses, and saw each of the four fixed there: a return to a session that shows a page,
and the home page turned off over one, drew no frame of the file's text, and the window's background stood for 0.31 to
0.34 s before the page; the help chord's box stayed over the page and Escape closed it; the inline formula was whole;
and a long name's row ended at the navigation pane's edge with the mark, at rest and while spilled, above the bottom
border. Beside them it saw working a page that cannot come shown as its text with the daemon's words, a refused page
that changes keeping its text, a page staying shown through a switch to another session and back, edit mode on a page
shown as text, and the Chat and Monitor drawers and the text size from a page. It saw a page's text box take typed text
with no caret drawn, a fault closed on `main` since the same day (LINUX-VIEW-PAGE-HEARS-NO-FOCUS, Closed). It saw two
faults of the window, both closed on `main` since 2026-12-21 and used by no person: the backing under a spilled row let
the row at rest and the divider show through it, so the letters of a long double-width name overlapped
(NAV-SPILL-BACKING-SHOWED-WHAT-IS-BENEATH, Closed; the backing is opaque now, as is the close dialog's panel, which
shares it), and the last-key cell read `=` after `Ctrl+=`, where it now says the chord with its modifiers first,
`Ctrl+=` (LAST-KEY-CELL-DROPPED-THE-MODIFIERS, Closed).
Each of the two was seen fixed in the built window under a virtual display on Linux by the session that built it.
Escape leaving the Monitor drawer open is as the input contract says: an inert tenant takes only the return to
navigation, which that drawer does not resolve.
Also on `main` since 2026-12-21, on Linux only and used by no person: a page in the preview pane, or the home page,
hears of the keys. A session operating the web view helper under a virtual display saw that a page given the keys drew a
text box with no caret and no `:focus` style while the text typed arrived, that `document.hasFocus()` stayed false and
that the page heard no `focus` or `blur`; now a text box clicked into draws its caret and its `:focus` style, the page
hears `focus` when the window gives it the keys and `blur` when they are taken back, and a view hidden with the keys
gives them up, so a view shown again takes no key, a pointer resting over it included, until it is given the keys or
clicked (LINUX-VIEW-PAGE-HEARS-NO-FOCUS and LINUX-VIEW-SHOWN-AGAIN-TAKES-KEYS-UNDER-THE-POINTER, Closed; the web view
contract's guarantee 12 has the rule). That landing left a page not told when another program takes the keys while it
holds them, which a later landing, told below, closes. The first was seen in the
built window under a virtual display on Linux by the session that built it, a text box with its caret and style while the
page had the keys and neither after the keys were given back; the second was run only in the helper's test. The
Windows view is other code. The same landing changes it in one thing: it tells the window that it took the keys, from
WebView2's own focus callback, for the click into a page told next. That is compiled and has never run on Windows. Its
limit there: a callback that arrives after the window has taken the keys back moves the window's focus and its border to
the preview pane, so the keys typed next go there until the next press or focus move; and whether giving that view the
keys takes the keyboard from another program is not measured.
Also on `main` since 2026-12-21, used by no person: a click into a page in the preview pane moves the window's focus to
that pane at once, so its border lights, where the page had taken the keys while the borders still showed another pane
as the one that has them; and a press on the window outside the page returns the focus to the pane the click took it
from, where that pane is still drawn and the focus has not moved since (a press in the agent pane or the chat focuses
that pane, as any press there does). After a click into a page and a return from another program the page has the keys
again, where the typed keys had gone to the window's focused pane. On Linux the window never takes the keyboard from
another program when it gives a page the keys or takes them back, where a page that had the keys, hidden and shown
again while the person typed in another program, had taken the rest of the typing. And the wheel over the pane the click
left goes on scrolling that pane until the focus moves (CLICK-INTO-A-PAGE-LEFT-THE-BORDERS-ON-ANOTHER-PANE, Closed,
which covers all four; the manual's page of keys has the rule). The click, the return and the other program's keys were
seen in the built window under a virtual display on Linux by the session that built them, with a second program's window.
A session then operated the window built from the landing's last commit, with real key presses, clicks and wheel steps,
under a virtual display on Linux, first with no window manager and then under mutter as one, and saw the three fixes of
that landing working together, a page's focus, the two faults of the second session's run and the click: of 21 things
looked at 19 were seen working. The letters typed into a second program's window through three page changes all arrived
there and none in a page, the wheel scrolled the agent pane after a click into the page, and a page shown again with the
pointer over it took no key. While the other program had the keys the page still drew its caret, as the landing had left
it. Two things were seen wrong, neither from the three fixes: after the home page was shown again by its key the first key
pressed was lost, the same in a window built from the commit before the landing, and a formula inside a markdown table's
cell was not drawn. The next landing, told in the paragraphs that follow, closes both and the caret.
Also on `main` since the night of 2026-12-21, used by no person: a session can be started in a folder that only another
computer has. The command that starts a session (`comm-spawn.sh <folder> --endpoint ssh:<that computer>`) had looked for
the folder on its own computer and refused it; now it first asks the daemon it reaches which computer that daemon is on,
sends the folder as it was typed, and that computer alone judges it. Refused in words, with nothing started: a relative
folder or a quoted `~`, a folder that ends in `.` or `..`, and any start whose daemon is not reached, does not answer in
time or refuses the connection. A Windows computer as the far one is not supported (SPAWN-REMOTE-FOLDER, Closed, which
has the limits). It was run with stand-in daemons, and by a reviewer with a real daemon in a scratch home that declared
another computer; it has started no session on a real second computer.
Also since that night, on Linux only and used by no person, four faults of the helper program that shows a web page in
the window. It no longer ends with a crash as a page loads when a second session of the same account on that computer has
started an accessibility bus, which then answers at the path the first session's had: the helper starts GTK without its
accessibility bridge, where the crash was (LINUX-VIEW-HELPER-ENDS-AT-ANOTHER-SESSIONS-ACCESSIBILITY-BUS, Closed; met in
the window's display tests on a shared computer, reported by no person). The cost is that a page in the Linux view is not
exposed to a screen reader, where one could read a page's title, heading and button before; the rest of the window
exposes nothing to a screen reader on any system. The first key pressed after the home page is hidden and shown again
reaches the page (HOME-PAGE-FIRST-KEY-LOST-AT-A-SHOW-AGAIN, Closed). A page hears `blur` when another program takes the
keys, so its caret and its focus style go, and `focus` when they come back, both told from X's own focus events whoever
moves the keys (LINUX-VIEW-PAGE-NOT-TOLD-ANOTHER-PROGRAM-HAS-THE-KEYS, Closed). And a window chord pressed in a page that
was given the keys a moment before is no longer swallowed once in a while, a fault on `main` since 2026-12-20 and in no
candidate (CHORD-FROM-A-PAGE-LOST-AFTER-A-QUICK-RETURN, Closed: in the built window 4 of 750 presses were lost before the
fix and none of 880 after it). The last three were seen fixed in the built window under a virtual display on Linux by the
session that built each, the one about another program also under mutter. That landing left every key going to a list or a
menu a page has open; the landing of 2026-12-22, told below, closes it.
Also since that night, used by no person, in the preview of a markdown file: a formula in a table's cell or header is
drawn, and its row and its column grow to hold it, where the cell was empty, in v0.7.6 too (TABLE-CELL-FORMULA-NOT-DRAWN,
Closed). A formula written more than once on a page is drawn at each place, where only the last in view was drawn
(FORMULA-IN-SEVERAL-PLACES-DRAWN-IN-THE-LAST-ONLY, Closed). One wider than the pane starts at the left of its line, scaled
to the pane, and the words after it start the next line (WIDE-INLINE-FORMULA-DRAWN-OFF-ITS-LINES-START and
WORDS-AFTER-A-WIDE-FORMULA-STARTED-INDENTED, Closed). A formula with a mistake in its LaTeX shows its source, where a white
bar stood, and so does one whose picture will not come, where its place was empty (FORMULA-WITH-A-MISTAKE-DRAWN-AS-A-BAR,
Closed); the mistake's fix is in the daemon's renderer, so a window on a daemon of an older release still shows the bar.
Those were seen in the built window under a virtual display on Linux by the session that built them. A formula's reply no
longer sends the reader to the top of the page, clears a text selection or returns a table's sideways scroll to the left
(REPLY-SENT-THE-READER-TO-THE-TOP, Closed), a formula that arrives while a drawer covers the preview is drawn at the
pane's size (FORMULA-UNDER-A-COVER-DRAWN-ONE-PIXEL-WIDE, Closed), and the built tables the window keeps for other sessions
are no longer pushed out by each version a page's tables pass through as its formulas arrive; a review found these three
by running the window's test fixtures, and tests hold them. From reading code alone, a long image label cut inside a
letter past ASCII can no longer end the window (IMAGE-LABEL-CUT-INSIDE-A-CHARACTER, Closed).
Also since that night, used by no person: a window and its one server need no `hosts.toml`, the file that names a group's
computers. The manual's two install commands, `--be-only` on the server and `--backend <alias>` on the window's computer,
had ended the second install with `FAIL: enroll` and opened a window with no computer in it; now the window dials the
server by the ssh name it was installed with, in either order of install, and every install of the window's computer asks
the server's daemon once and ends `PASS` when it answers, else `ONE STEP LEFT` with the reason and what to do on the
server (BACKEND-PAIR-NEEDS-HUB-HOSTS-TOML, Closed, which has the limits). One rule says what a server may be named in
every installer and in each script that hands the name to ssh, a plain host name in lower case letters, digits, `.`, `_`
and `-`, and an installer given any other name writes nothing, where a name that held a shell command had run it at every
launch. And a login that ended without an answer now waits for ssh's own reason and says it, where it was at times lost
(SSH-REASON-LOST-WHERE-STDOUT-ENDED-FIRST, Closed). The session that built it and two reviews ran it between scratch homes
on one Linux computer with a stand-in for ssh, and the local gate's install smoke now installs such a pair, both computers,
in that way. Not run: every PowerShell change and all behavior on Windows, where the scripts are read against their shell
twins and the rest is compiled; a Mac; and a real pair, with a real ssh login and a real service on the server. Two faults of a
pair that landing left are closed by the landing of 2026-12-22, told below.
Also since that night, used by no person: opening the Terminal drawer writes nothing on the status line, where it had
written the terminal's size and three of the program's own flags (TERMINAL-DRAWER-DEBUG-WORDS, Closed). When the drawer's
shell has ended, the line says so in plain words with the key to press, the shell's last screen stays to be read, and the
drawer's next opening by its key starts a new shell, where only a new window had (TERMINAL-DRAWER-STARTS-NO-SECOND-SHELL,
Closed). The words at a session's attach and at its end have lost such insides too (SESSION-END-SAID-TMUX-ALREADY-GONE,
Closed), and the others found are listed and left (STATUS-LINE-WORDS-OF-THE-PROGRAM, a note). Seen in the built window
under a virtual display on Linux by the session that built it.
Also since that night, used by no person: when a wait on the file system for a file the daemon serves to a page took
longer than 30 s, the daemon's log gets one warning line once the wait has ended, with the file and the time it took.
Nothing about what is served changed, and a wait that never ends leaves no line. It was built for a page whose equations
hung at a window on another computer than the daemon's, as the maintainer saw on 2026-11-28 and 2026-12-01. That fault
stays open and its cause is not established (FAR-WINDOW-PAGE-EQUATIONS-HANG, open): a diagnosis got the same look only by
holding the daemon's opens of the page's fonts, and nothing recorded says the file system had stalled on those days. The
daemon's other waits on a file system have no bound and are not told (FILE-SYSTEM-WAITS-UNBOUNDED, a note). Held by tests
with a stand-in for the slow file system.
Two kinds of test that had failed with no fault in the product are mended. The test of the
deadline that two steps of a Codex queue request share moves its own clock, where it slept; for it the daemon's code takes
its clock and its wait as arguments, and is given the same ones as before
(CODEX-QUEUE-DEADLINE-TEST-BOUND-UNDER-LOAD, Closed). And each shell suite of `comm/tests` and `agents/tests` runs its own
copy of the daemon's program, where a `cargo test` beside it could take the program away in the middle of a run; one that
starts in the moment the program is gone still fails (SHELL-SUITES-MET-A-REPLACED-SOTD, Closed).
A session operated, on 2026-12-21, a window built from the landing's first three changes as they then stood (the web view
helper's, the formulas' and the far folder's, the last with nothing to show in a window), under a virtual display on Linux
with real key presses and clicks, first with no window manager and then under mutter: 41 things were seen working, 6 were
seen wrong and 2 were not seen. What held: the first key after the home page is shown again arrived in 30 of 30 tries in
each of the two runs; a page heard one `blur` when another program took the keys, and its caret went; 300 clicks into a
page that had the keys told it neither `blur` nor `focus`; 20 page changes ran in one and the same helper, also with the
order of the accessibility crash forced; formulas in cells, in a header and at several places were drawn; and the line at
the pane's top and a table's sideways scroll stayed while formulas came. Not seen: the close question over the home page,
and a click on another program's window with no window manager. Of the six seen wrong, four are fixed in the same landing,
each seen fixed in the built window by the session that fixed it: the white bar of a formula with a mistake, the indented
words after a wide formula, the one `Ctrl+h` from a page that did nothing, and the last-key cell, which did not follow the
keys that move a wide table sideways (LAST-KEY-CELL-SKIPPED-THE-SCROLL-KEYS, Closed). The fifth is the home page's key
while a page's list is open. The sixth, older than the landing and in v0.7.6 too, is that making the text larger over a
full shell in the agent pane removed its newest lines for good. The next landing, told below, closes both.
A session operated the window with the whole of that landing in it on 2026-12-22, built from its last product commit, under
a virtual display on Linux with no window manager and then under mutter: 55 things were seen working, 1 was seen wrong and
4 were not seen. Working were the four fixes of the run before, all it had seen working once more, the Terminal drawer
through its shell's end, a key typed after it, a reopening and a switch of session, and a page with fonts and pictures from
a local disk and from a network file system. The one seen wrong is the sixth fault above, the terminal's. Not seen: the
close question over the home page, a click on another program's window with no window manager, a paste into the Terminal
drawer after its shell had ended, and the log's line about a slow file, since no wait there was long. The pair, its
installs and the start of a session on another computer show nothing in that window and were not run in it.
It noted two things more: the Terminal drawer's shell, in a window started without the launcher, starts in the home folder
and not in the project's, as the manual had said (TERMINAL-DRAWER-STARTS-OUTSIDE-THE-PROJECT, Closed), and the status line
goes on calling a file an agent showed pending once it is drawn (SHOWN-FILE-LINE-READS-PENDING-AFTER-IT-SHOWS, Closed).
On `main` since 2026-12-22, in a landing of three changes used by no person, the first: a terminal that gets fewer rows
keeps its newest lines, in the agent pane, in the Terminal drawer and in the session's own screen, where a larger text
size, a shorter window, a switch from a larger pane, the Terminal drawer leaving full height and a session's restart had
each cut them for good
(TERMINAL-FEWER-ROWS-CUT-THE-NEWEST-LINES, Closed). The rows below the cursor go first, then the top rows move to the
scrollback; when the terminal gets more rows again they are blank ones below, and the oldest lines stay one scroll up. A
full-screen program's screen is still cut at the bottom, and it draws itself again. A narrower terminal still cuts the
right end of every line for good (TERMINAL-FEWER-COLUMNS-CUT-LINES, Closed on the 0.8 line). A selection in the agent pane is dropped when
the pane gets fewer rows, where a copy would have given other text. The copy key with nothing selected (`Ctrl+Shift+c`)
sends the program nothing and the status line says that no text is selected, in the agent pane and in the Terminal and
Julia drawers, where it had been a `Ctrl+c` to the program, which interrupts it, or a letter in the Julia drawer's input;
and a chord of the window's held after its Shift is let go sends the program nothing either, where each repeat of the copy
key had interrupted it (COPY-CHORD-AFTER-A-DROPPED-SELECTION-INTERRUPTS, Closed; both seen in the built window over a
shell, not in an agent's pane). The session that built it saw each of those ways to
fewer rows keep the lines in the built window under a virtual display on Linux with real key presses, with a window and a
session of this change and of the commit before it in each pairing, since a running session keeps its old program through
an update: no pairing loses more than before, and a session started before the update cuts its own screen until it is
started again. A reviewer, with a stand-in for a program that keeps a box at the foot of the screen and draws it at rows
it names by number, saw old rows of that box stay in the conversation for good after a loss of rows. tmux 3.6 and VTE
0.84, given the same bytes and the same sizes, leave the same rows, so that is how terminals behave, and the capsule's
contract states it. What they do not do: in a window that does not set the terminal's size, as every window was after a
wake typed for mail until its next key, such a program draws on other rows while the pane is smaller than the terminal.
A later change of the same day, used by no person, leaves the size with the window a person last
typed in while the daemon types and after it, so a wake no longer does this; a second window open on the session still
does until a key is typed in it (WATCHING-WINDOW-RESIZED-DRAWS-ON-OTHER-ROWS, Closed, which has the limits). A session saw
it work in the built window under a virtual display on Linux, with a stand-in for the agent, and saw a page's answer left
typed and unsent when the pane was made larger within 0.1 s of its typing; now a new size of the terminal sends the
daemon's copy the screen again, and in the same steps every answer typed was sent. An answer whose pane changes size in
the 1.5 s before the typing is refused with nothing typed. No one has run a real Codex session or a session on a Windows
computer made shorter by ten rows or more and taller again, by the window that sets the size and after a mail wake: the
candidate's first use is that run.
The second change of that landing: a computer takes a first copy of its server's `hosts.toml` only under the name the file
gives its hub. A window paired with the server under another alias goes on as it was, and the launcher and the installer say
what a person does once, which is to give ssh the hub's name and run one `sotd topology sync` by it; before, it took the file
also when ssh had another computer under that name, and then dialed that one
(PAIR-TAKES-A-FILE-WHOSE-HUB-NAME-IS-ANOTHER-COMPUTER, Closed, which has the limits). So no computer takes the file by itself
any more where its alias is not the hub's name, where one whose ssh knew both names did. The far computer's words in these
messages are one bounded line with control characters spelled out. A start of the window asks for the file once, after any
build in a checkout, where every start had asked twice, so a hub's name that times out in ssh holds the window back 10 s and
not 20 on Linux and macOS; the Windows launcher, which then makes a login of its own to see that the server's daemon runs, is
held 20 s and not 30, from reading (LAUNCHER-SYNCS-TWICE-AT-EVERY-START, Closed). It was run by the session that built it,
between scratch homes on one Linux computer with a stand-in for ssh. Not run: a real ssh login, a Mac, and all of it on
Windows, where the Rust is compiled and the PowerShell is read and has been neither parsed nor run.
The third, on Linux only: with a list a page opened (a select box's), a right click's menu or a date box's calendar
showing, the home page's key and the window's chords with Control, Alt or Super close it and act, where every key had gone
to it until Escape closed it; the arrows, Enter, letters and Escape stay its own
(HOME-KEY-DEAD-WHILE-A-PAGES-LIST-IS-OPEN, Closed). A click into a page's date box shows its calendar, where one that was
not drawn had taken the keys, so what was typed was lost until Escape (DATE-BOX-CALENDAR-NOT-DRAWN-TAKES-THE-KEYS, Closed;
after Escape a date is typed with Right Arrow between its parts, as in the system's own browser),
and the words over a box a form needs filled in are drawn. A page's text box opens no emoji chooser there, since it would
stay on the screen after it closed. A review saw older faults beside them, fixed in the same landing:
Escape held over a list closed it and then acted on the window too, a chord let go inside a list was dead there until the
list closed (HELD-KEY-CROSSES-A-PAGES-LIST, Closed), and a list that a busy page opened after the window had hidden it stood
over the window with every key (LIST-OPENED-LATE-KEEPS-THE-KEYBOARD, Closed). A list refused so opens again at the next click
on its box, where the refusal's first form had left the box dead until a click elsewhere on the page. All were seen fixed in
the built window under a virtual display, with no window manager and under mutter, by the session that built them, but for
the words over a form's box and the chord let go inside a list, seen in the helper alone, and the emoji chooser and the
refused list's box, which the helper's tests hold. The suggestions under a page's text box are drawn off
their place (LINUX-VIEW-SUGGESTIONS-DRAWN-OFF-THEIR-BOX, open). The Windows view is other code, and nobody has looked at
what it does with a list open.
A session operated a window with an earlier form of that landing's terminal and page view changes in it on 2026-12-22, under
a virtual display on Linux with real key presses, with no window manager and then under mutter: 41 things were seen working,
2 were seen wrong and 2 were not seen. Working were every way it tried to make a terminal shorter over a full shell, with
the wheel reading back every line; the copy chord with nothing selected; a page's list, menu and calendar under the home
page's key and the window's chords; a list a busy page opened late; and a pair in scratch homes with a stand-in for ssh. The
first of the two seen wrong was the manual's sentence on typing a date, which lacked the Right Arrow between the parts and
now has it. The second is closed by the later change told above: after a line the daemon types into a session, as it does to
wake one for mail, a pane made shorter tore a box that the program draws at fixed rows, until the next key, and the torn
pieces stayed (WATCHING-WINDOW-RESIZED-DRAWS-ON-OTHER-ROWS, Closed). Not seen: the chord to the next session with new posts moving once when
held, since no session had new posts, and the installer's last line for a pair, since the installer was not run.
No session has operated a window with the whole of this landing in it: that one ran before the pair's change took its
present form, and before the Terminal drawer's folder, the status line's words on a shown file, the session list's last
line, the rule that filed mail moves a session, the emoji chooser and the refused list's box.
v0.7.7-rc.3 (2026-12-22) is an unpublished draft, cut from `main` that morning on the maintainer's word in a session's
pane, after the whole local gate had passed at the commit before the release's; its release workflow's builds, smokes and
install smokes passed. It carries everything this page says is on `main` up to that landing, and not the later change told
above, which leaves a terminal's size with the window through a wake. That afternoon the hub moved, on his word, to a
development build of the next line, 0.8, which holds the same code and more; its sessions kept their processes. One window
computer moved to that build by its own session, and he used it there that day and reported that it seemed to work.
Another window computer, on Windows, ran the candidate that evening by its own session's install; he used it there and
reported that all seemed to work, without saying which things he had tried, and it then moved to 0.8 too.
On `main` since 2026-12-23, used by no person: a save's answer marks as saved the text that was sent, and the edit that asked,
where it had marked whatever the editor on screen then held. Words typed between the save key and the answer had counted as
saved, and Escape dropped them with no question (EDIT-SAVE-ANSWERED-AFTER-A-SWITCH, Closed). It was found by reading, and a
session operating a window built from `main` then saw it, with the daemon's answer held back by a stand-in; by their code
the releases from 0.6.6 to 0.7.6 have it too.
A session that uses the shared workspace reported on 2026-12-17 a fault of it that the second candidate
carries: between the server's answer to a person's change and the next read, the hub's answers held the change
nowhere (SHARED-ANSWERED-CHANGE-ABSENT-UNTIL-THE-NEXT-READ, Closed). On `main` since 2026-12-20, used by no person
yet: what the server applied of a change stays listed as waiting, marked `answered`, until a read has brought it into
the copy, across a restart too, and is never sent again; it is released when the copy's records show it, and at the
latest by the first complete read sent after the server's answer, which rests on a server answering a read from its
state when it receives it (a rule of the protocol, stated in its specification at revision 10 since a clarification
of 2026-12-20).
v0.7.5 was published 2026-12-01. Its cut, its publish and what it carries are told below,
where this page speaks of v0.7.5. v0.7.4 was published 2026-11-28; its cut, its installs and what it carries are
told below, where this page speaks of the 0.7.4 candidates and of what `main` holds past 0.7.3. v0.7.3 was published
2026-11-21. It is the third 0.7.3 candidate's code under the final
stamp (only the version stamps differ), cut from `main` on the maintainer's word the morning he had used that
candidate, after the whole local gate had passed at the commit that was cut, and published on his word once the
release workflow's builds, smokes and install smokes and the release gate's hosted run on that commit had passed,
every job green. What it carries is listed below, where this page speaks of the 0.7.3 candidates. One fault a
person saw on the third candidate is in it, measured to be older than the candidate and not fixed in it: a session whose
preview holds a markdown file with large tables arrives late at every switch to it (`docs/defects.md`,
PREVIEW-TABLES-REBUILT-AT-EVERY-ARRIVAL, Closed). It was installed by plain installs the same day on the hub (the
daemon restarted, on the maintainer's word, ending two open REPLs) and by their own sessions on two window computers,
the second the next morning on the maintainer's word; one more computer's session was asked and had not answered, and
four computers had no session to ask. v0.7.4-rc.1 (2026-11-24) is an unpublished draft, cut from `main` on the
maintainer's word after the whole local gate had passed at the commit before the release's; its release workflow's
builds, smokes and install smokes passed. It carries everything this page says is on `main` past 0.7.3 up to and
including a session's pairing, and nothing of the two changes of 2026-11-25 named below. It was installed by archive
that evening by the maintaining session on the hub (the daemon restarted, every row there after it), and the next
morning, on the maintainer's ask, by its own session on one window computer; the other window computers stay on
0.7.3. The maintainer used it on 2026-11-25 at that window, and sessions used it on the hub; where this page says
below that something was used on the candidate, it is that use, and what the use found wrong is in
`docs/defects.md` (CHAT-DELETE-CANNOT-REACH-A-FILE-POST, CHAT-POST-UNKNOWN-NOT-READ-BACK,
CODEX-ROWS-BEFORE-AN-UPDATE-NOT-WOKEN, CHAT-PAIR-STOPPED-BY-CLASSIFIER, PDF-COPY-SPLITS-HEADINGS-AND-SUBSCRIPTS).
Four of the five are closed on `main` since that day by changes this page names below, none used by a person yet
(a session's read of its channel, the mark and the restart for a Codex session mail does not wake, and the copy
of a PDF selection); the other, a session's pairing stopped by its agent's permission mode, is open, since a
person's permission settings are theirs. The maintainer said that day to make the second candidate, or the
release, when it was ready; the second candidate was chosen, since the release would carry changes no person
has used. v0.7.4-rc.2 (2026-11-25) is an unpublished draft, cut from `main` that evening on that word after the
whole local gate had passed at the commit before the release's; its release workflow's builds, smokes and install
smokes passed. It carries everything this page says is on `main` past 0.7.3 except what is marked as since
2026-11-26. It was installed by archive the next morning, on the maintainer's word in a session's pane, by the
maintaining session on the hub (the daemon restarted, every session there after it) and by its own session on the
window computer the maintainer uses, and the comm matrix then passed between the two, six lines of six; the other
window computers stay on 0.7.3. The maintainer used it at that window on 2026-11-26 and a session used it on the
hub; where this page says below that something was used on the second candidate, it is that use. Two things in
it were wrong, both seen by the session reading its own channel, and both are closed on `main` since that day by
changes no person has used: every read of a channel was refused, because Slack's history refuses the zero lower
bound the read sent, where a read of one thread worked (CHAT-READ-REFUSED-AT-ZERO-OLDEST, Closed; the read now
asks from a bound Slack was measured to accept, no scan sends a zero one, and a refused read is logged once with
a fixed code for why), and a session's own file posts read back as an app's, because Slack lists the app's share
with no subtype where the chat looked for one (CHAT-OWN-SHARE-READS-AS-APP, Closed; an own message that carries a
file has its origin read from its label whatever its subtype, in a session's read and in the Chat drawer). The
maintainer asked that day for a third candidate with the fix, installed when it is ready. v0.7.4-rc.3 (2026-11-26)
is an unpublished draft, cut from `main` that morning on that word after the whole local gate had passed at the
commit before the release's; its release workflow's builds, smokes and install smokes passed. It is the second
candidate with those two changes. It was installed by archive within the hour by the maintaining session on the
hub (the daemon restarted, every session there after it) and, on the maintainer's word, by its own session on the
window computer he uses, and the comm matrix passed between the two, six lines of six. On the hub a session then
read its own channel (its messages one line each, then the line saying Slack's plan hides the older ones) and saw
its two file posts of that morning listed as its own, in the channel and in their thread: both changes seen
against real Slack. v0.7.4-rc.4 (2026-11-27) is an unpublished draft, cut from `main` that morning on the
maintainer's answer, in a session's pane, to a question that had stood since the day before, after the whole
local gate had passed at the commit before the release's (the day before; `main` had not moved since); its
release workflow's builds, smokes and install smokes passed. It is the third candidate with the two keys and the
delete of a post's files that this page names below. It was installed by archive within the half hour by the
maintaining session on the hub (the daemon restarted, every session there after it), where a session's read of
its own channel then worked. The window computer the maintainer uses was installed by archive that afternoon by
its own session, once that computer was up (asked at the hub's install and again three hours later, it installed
within the half hour of the second ask), and the comm matrix then passed between the two, six lines of six; the
other window computers stay on 0.7.3. The maintainer used it that afternoon and the next day at that window and
a session used it on the hub; where this page says below that something was used on the fourth candidate, it is
that use. On the second day the maintainer and that session went through what no one had yet seen on it: a
file shared where the Slack app cannot see, a post of his in the session's channel and the session's refused
delete of it, the window's mark on a Codex session that mail does not wake, and the session's delete of a text
post, of a thread's first message with a reply under it, of a reply asked for without its thread's time and of
a picture post; each came out as this page says, and the maintainer then asked for the release to be cut.
v0.7.4 (2026-11-28) is the fourth candidate's code under the final stamp (only the version
stamps and the records differ), cut from `main` that afternoon on that word, after the whole local gate had
passed at the commit before the release's. Its release workflow's builds, smokes and install smokes passed, one
macOS install smoke on its second run: in the first, Julia ended with a crash at its exit inside the installer
of the release before, on the hosted runner, and the installer counted its Julia step as failed
(`docs/defects.md`, INSTALL-JULIA-EXIT-CRASH-FAILS-AN-INSTALL). It was installed by archive within the half hour
of the cut, on the maintainer's word in a session's pane, by the maintaining session on the hub (the daemon
restarted, every session there after it) and by its own session on the window computer he uses, and the comm
matrix then passed between the two, six lines of six. It was published an hour after those installs, on the
maintainer's word in a session's pane, once the manual's page of what the release adds, which he had read and
approved, was on `main`; the `stable` branch, which the site's `/stable/` manual is built from, was brought to
that commit's tree by a merge, since it had held the 0.7.3 manual as a commit of its own. The two computers
installed by archive stay pinned at the release until a plain install; the other window computers, on 0.7.3,
find it by their own update check.
v0.7.5 (2026-12-01) is a fixes release, cut from `main` that afternoon as a final with no
candidate, as 0.7.2 was, on the maintainer's answer in a session's pane. Before the cut the whole local gate had
passed at the commit that was cut, and on the last commit that changes product code the hosted Rust tests, the
release gate's hosted run and the release workflow's builds and install smokes without a tag had passed, every
job green. Its release workflow's builds, smokes and install smokes passed. It was installed by archive within
the half hour of the cut, on that answer, by the maintaining session on the hub (the daemon restarted, ending one
open REPL, and every session was there after it but one that a session's own request closed in that minute). It
was published that evening, on the maintainer's word in a session's pane, once the manual's page of what the
release adds was on `main`, and the `stable` branch was brought to that commit's tree by a merge. No window
computer ran it at the publish: the one the maintainer uses was not reachable that afternoon, and the session of
another, asked on his word to install the draft, had its install waiting on his answer in its own pane. So the
release was published on its tests, as 0.7.2 was: no person had used a window with it, and the comm matrix, which
needs a second computer on the release, had not been run. Within the hour after the publish the session of a
window computer that its archive install had pinned at 0.7.4 moved it to the release by a plain install, on the
maintainer's word in its own pane, which removed the pin, and the comm matrix then passed between it and the hub,
six lines of six. The hub, installed by archive, stays pinned at the release until a plain install; the other
window computers find the release by their own update check. It is 0.7.4 with what this paragraph names; no
person's report of a window with it is recorded yet. The maintainer reported on 2026-11-30 that the window's log could
hold a password typed in a session: through 0.7.4 the window wrote, at its default log level, a line naming each key
pressed, so a window's log held everything typed in that start. Since that day a key that types text is the subject
of no log line at any level and shows as `<typed>` in the last-key cell, the line for the other keys is written only
at debug, a modifier or lock key and the quit prompt leave none, and only one function can make what the cell shows
or a log line says of a key, which the compiler holds (`docs/defects.md`, WINDOW-LOG-HELD-TYPED-KEYS, Closed, with
the limits; input's contract has the rule); and the agent pane's notice of keys held while a session attaches draws
one mark for each held input where it drew the typed text (AGENT-PANE-DREW-HELD-KEYS, Closed). A log written by
0.7.4 or an earlier release keeps what it holds until its files are removed: no update removes them, and the
manual's troubleshooting page says where they are on each system. Since 2026-12-01, on the maintainer's rule of
that day that the Queue is for decisions and the project log for results and reports, the daemon offers a page to
the Queue only as a question's decision page, where by a rule of 2026-10-31 it had offered any page named on a
session's closing line, and the session skills send a result or a report to the repo's project log; a session loads
its skills from its computer's install, so the new words reach sessions with the release. On a Mac the heartbeat
hook no longer writes a stray line when its context command printed nothing (HEARTBEAT-STRAY-HEAD-LINE-ON-A-MAC,
Closed). The manual's page of what each release adds names no release in its title, and the `stable` manual took
that correction on 2026-11-30. The hosted Linux tests run on Ubuntu 26.04, with the test changes that needed
(CI-UBUNTU-2604, Closed), and the hosted checks job's bound holds a run with no build cache
(HOSTED-CHECKS-BOUND-MET-ONLY-WITH-A-CACHE, Closed; why the Julia workflow's caches pile up past the repository's
limit is not found, CI-JULIA-CACHES-FILL-THE-LIMIT, open). Past 0.7.5, 0.7.6 carries two fixes, used by no person: a
session's Julia REPL no longer gets the REPL program's own `serve` in its `Main`, where through 0.7.5 it made a bare
`serve` ambiguous for a package that exports one, as people working in sessions met on 2026-12-02
(REPL-EXPORTS-SERVE-INTO-MAIN, Closed). The second: no hook infers a red card from a question mark, and the rule a
session reads says a card is for a decision that parks the work, with the start line for a kept question saying it is
already stamped; sessions load their skills and hooks from their computer's install, so the new words reach them with
a release (QUESTION-IN-CONVERSATION-MADE-A-CARD, Closed; in 0.7.6 a typed side question still withdraws a standing
card, TYPED-SIDE-QUESTION-WITHDRAWS-A-STANDING-CARD, Closed on `main` since 2026-12-21, as this page says above). Also in 0.7.6, on `main` since 2026-12-07, on the maintainer's word that
day after a session measured the cost for him: the monitor's sampler reads a computer's GPUs from one `nvidia-smi` it
keeps running, where it had started one for each sample, which on a computer whose GPU nothing else holds open started
and stopped the GPU each time (MONITOR-POLL-STARTS-THE-GPU, Closed); it takes effect when a hub's daemon runs it. The
hub's has since its install of 0.7.6, and minutes later each of three watched computers held one `nvidia-smi` of it,
started with the daemon and still running; no person has used the monitor drawer with it yet. Also in 0.7.6, on `main` since 2026-12-07, after the maintainer reported on
2026-12-03 that setting up Slack is confusing and asked for a manual section that shows it in pictures, and asked on
2026-12-07 for real pictures of Slack's pages: the manual's Slack setup page shows the Chat panel's first screen and
its three steps in pictures taken from a window with the demo project, and Slack's own pages in the maintainer's
screenshots of one setup, with the workspace, the login, every code and the app's identifiers covered (a private
channel's invite stays a drawing); the screens after the codes are sent stay in words. On the maintainer's ask of
2026-12-07 the page opens with what the chat is for, how it works, why each person makes their own Slack app, and
that for now it serves only sessions on the hub, which the chat page also says. Taking the pictures showed
that the panel's top line, by which the manual tells its screens apart, was not drawn while the panel had the keys
(CHAT-TITLE-COVERED-WHILE-THE-PANEL-HAS-THE-KEYS, Closed on `main` since 2026-12-20, as this page says above).
`main` carries 0.7.7-rc.3-dev, and past 0.7.3 it holds, as the release does, the fix for the preview fault named above, which the maintainer used on the candidate
and reported as passing (a page of twelve large tables, a switch away and back): built table sets are
kept within a budget so a return to such a session draws them at once, no table is built in the frame that first
draws an arriving session or uncovers the preview, and a covered preview builds nothing and keeps what it holds;
and, since 2026-11-22, a frame shapes only the table rows in view and the rows beyond it in the frames that follow,
3 ms of shaping a frame, so the first view of such a page no longer shapes every table in one frame (on synthetic
pages a first view of 39 to 83 ms where it took 175 to 563 ms);
the one longer frame of a first view stays, as the maintaining session decided on 2026-12-22, the maintainer having left
the decision to it, against a layout that would move over several frames (PREVIEW-TABLES-FIRST-VIEW-SHAPES-ALL, Closed);
what is left is open (a table padded to one very wide cell, PREVIEW-TABLE-PADDING-AMPLIFIES; a
return renders the session's whole parked document again before its
first frame, PREVIEW-DOCUMENT-RESHAPED-AT-EVERY-ARRIVAL). Also on `main` past the release, asked by the maintainer on
2026-11-22 and used by him on the candidate (a new session started first, and typing into a later one moved it up): a new session starts first in the session strip's recent order, and a session
with no agent is placed by its creation where it sorted last; typing into any session's terminal, by a person or by
another session, moves it, at most 10 s behind, where what a program prints does not
(RECENT-ORDER-LEAVES-SESSIONS-WITHOUT-AN-AGENT, Closed); on `main` since 2026-12-22, used by no person, mail filed to
a session by another session or by the chat moves it too, whatever it is doing, where mail had moved it only through a
line typed or a turn begun for it (MAIL-ALONE-MOVES-NO-SESSION, Closed; not seen in a window's strip); and, on `main` since 2026-11-26 and used by the maintainer on the fourth
candidate, at a window on Windows, where he reported that they work, two
keys, `Ctrl+Alt+ArrowLeft` and `Ctrl+Alt+ArrowRight`, switch the window to the first and to the last session of the
shown session's computer in the session strip, in the order the strip shows (the maintainer asked that day for
keys to the leftmost and the rightmost session of a computer's group; they never cross to another computer's
sessions and do nothing on the session that is already there; a default GNOME desktop takes both chords for its
own workspaces, which the manual's key page says with what to do; STRIP-END-KEYS-NOT-SEEN); and `sotd status` ends each row with the
state of that computer's update (up to date and when it was checked, a release found, preparing, ready and what
applies it, not applied or off with the reason), with one line of the same in `sot-fe version`, where the one sign
had been a notice held 10 s; and the window draws a mark after its version stamp on the bottom border while there
is something to tell of the update of the computer it runs on (a release found, being prepared, ready with how to
apply it without ending the sessions, not applied, or updates off for an unreadable install record), from that
computer's daemon, or from the window's own start-up check on a computer that runs no daemon, where ready is not
judged against the install (UPDATE-STATE-NOT-SHOWN and UPDATE-MARK-WINDOW-ONLY-COMPUTER, Closed; drawn on Linux
under a virtual display only, used by no person; on a Mac that runs its own sessions no way is known to follow the
ready words, MAC-NO-QUIT-KEEPING-SESSIONS, a note from reading code); and the fix for a fault the maintainer reported
on 2026-11-22, that markdown files in the preview did not update when new versions appeared, in two halves, the first
both used by the maintainer on the candidate (a previewed file replaced while shown drew its new version, and one
replaced while its session was off screen was current on his return): the daemon tells a file's burst of changes once, when the burst closes, by whether the file then
exists, so a file replaced by a removal and a create is fetched again where the window had been told only the removal
(PREVIEW-REPLACED-FILE-TOLD-REMOVED, Closed; it takes effect when a computer's daemon runs it, the wire unchanged),
and a return to a session sends one read of the file its preview shows and draws the reply only when it differs, so
a file changed while its session was off screen is no longer left as it was parked (PARKED-ROW-PREVIEW-STALE, Closed;
it takes effect when a window runs it; what a return does not check is listed in fe-ui's contract; the daemon's
reader that such a read reaches now opens only a regular file and reads to its cap, where it had read a whole file
first, FILES-BYTES-READER-READS-WHOLE, Closed); and,
since 2026-11-23, the fix for a person's report of 2026-11-22 that a kernel never started after an install whose
checklist read ok: every Julia the daemon starts and every Julia step of an install or update runs without the
person's startup file (the Pluto server too), and the checklist looks up each package's source under the kernel's
flags where it had only looked for a manifest (INSTALL-JULIA-STARTUP-MOVES-PACKAGE-STORE, Closed; its limits are
INSTALL-JULIA-SOURCE-CHECK-LIMITS and INSTALL-SHELL-DEPOT-DIFFERS-FROM-SERVICE; green on the hosted Windows and macOS
runs, used by no person); and the Chat drawer's title says the workspace and the channel together, as
`workspace:channel`, on a hub of one workspace too, the workspace by the short name of its Slack address (asked by the
maintainer on 2026-11-23; seen by no person in a window). Since
2026-11-21 the repo quotes no person (the
maintainer's rule, in the root `CLAUDE.md`): every quotation in a tracked file was rewritten in reported form, and
the defects check carries a net for the common forms. v0.7.2 was published 2026-11-19. It is 0.7.1 with two faults on a Mac fixed, cut from `main`
on the maintainer's word with no candidate once the tests had passed: the whole local gate at the commit that was cut,
and, on the last commit that changes product code, the hosted Rust tests and the release gate's hosted run, both with
their macOS jobs on macOS 26 and on macOS 27, and the release workflow's builds and install smokes without a tag,
every job green (the Rust run after a second run of two jobs). The
first fault: on macOS 27 the kernel's TCP table shows a process no other process's connection, so 0.7.1 refuses
every browser there and opens no page (seen by a person on a Mac); the owner lookup now walks the account's processes
(platform's guarantee 6 has the rule and its limits). The second: a window started from the app's icon on a Mac left
its log nowhere; the launch wrapper now keeps it in `frontend.log` beside the daemon's log, with the launch before it,
when macOS started it as the app (distribution's contract, under "Installers", has the rule, its measurement and its
limits),
and an update brings that to an existing install. The hosted Rust tests and the release gate's run now run their
macOS jobs on macOS 27 as well as macOS 26. Proven on hosted macOS 26.7 and 27.0 only: no person's Mac has run
either fix. v0.7.1 was published 2026-11-18. It is rc.14's code under a new version stamp, cut from `main`
the same morning on the maintainer's word after the whole local gate, and published on his word with hand-written
notes once the release workflow's builds, smokes and install smokes had passed and the release gate's hosted run had
ended with 22 of 25 jobs green; its three red jobs were faults in tests, corrected on `main` after the tag and green
there (the pane-timing test looked for the daemon and the capsule two folders above its own binary, which a newer
Cargo no longer puts there; three chat fixtures pressed Ctrl for keys bound to Primary, which is Cmd on a Mac). The
hub moved to it by a plain install the same hour. The manual's `/stable/` on the site is the published release's,
deployed from the branch `stable`, which moves after a publish (it had held the 0.6.6 manual until that day), and
`/dev/` is `main`'s. v0.7.0 was published 2026-11-05. v0.7.1-rc.14 (2026-11-18) is an unpublished draft, cut on
the maintainer's word in a session's pane once everything his use of rc.13 found was on `main`, and installed by archive
by their own sessions on two window computers and by the maintaining session on the hub, where the daemon restarted and
the rows' open REPLs ended, on his word; a third window computer was not reachable. What it carries past rc.13 is listed
below, where this page says what `main` holds of that use. No person's use of it is recorded yet. v0.7.1-rc.13
(2026-11-17) is an unpublished draft, cut on
the maintainer's word in a session's pane once everything built was on `main` (his rule that day: a candidate carries
everything built, and is the release if it works), and installed by archive by their own sessions on two window computers
and by the maintaining session on the hub, where the daemon restarted and the rows' open REPLs ended, on his word. It
carries several Slack workspaces on one hub, one per project, up to 8: a person connects each from the Chat drawer and
picks a project's channel in any of them, no request crosses workspaces, a reload restarts only the workspaces it
changes and no workspace's stop holds another's, and the drawer's title names the workspace when the hub serves more
than one; the Chat drawer's words in plain language; a Socket Mode listener that serves only its own app (an envelope
of another app ends it unacknowledged, `wrong_app`) and a token Slack refuses by its own code ending the chat's service
instead of a retry forever (`app_token_refused`, `bot_token_refused`), with the Connect step saying whose token it was;
a PDF page or a video's poster past the text cap shown whole, up to 64 MiB (a person had seen a zoomed page read
"binary file" on rc.12); and, after a boot whose rows all started within seconds (seen by a session on the hub), the
boot's starts begun 3 s apart in the strip's order with a waiting row listed `queued`, and a session start that waits
up to 40 s for the registry lock. The maintainer used it that evening on the hub (a second workspace connected,
channels picked in both, posts from the drawer, the previewed file posted, a figure posted by a row's agent, all of
which worked), and what that use found is on `main`. v0.7.1-rc.12 (2026-11-17) is an unpublished draft, cut
early on the maintainer's word in a session's pane, because Claude Code 2.1.326 stopped every new Claude leg on a
question about the folder `--add-dir` adds (the comm folder's agent layer) and a leg cannot answer it: the spawn now
records that folder's trust beside the row's, under the same declared prefix (agents guarantee 6;
LAYER-ADD-DIR-TRUST-STOP). It also carries a chat picture opened full size in the preview, its original decoded only in
the window's bounded drawing child, which completes the figures plan. It was installed by archive by its own session on
one window computer and by the maintaining session on the hub, where the daemon restarted and the rows' open REPLs
ended, on his word, and a new Claude row on the hub then started to work with no question. v0.7.1-rc.11 (2026-11-17)
is an unpublished draft, cut on the maintainer's word from his decision card and installed by archive by their own
sessions on two window computers and by the maintaining session on the hub, where the daemon moved off rc.7 and the
rows' open REPLs ended, on his word; a third window computer was not reachable. It carries the chat set up from the window (the Connect step and
the channel picker), a person's post under their own Slack user token (CHAT-PERSON-POST-NOT-ANSWERED stays open: its
premise is unmeasured until a person's first post), a row's post of a file, pictures as tiles in the Chat drawer, a
person's post of the previewed file, and, on Windows, the writers' turn and the reader's retry when a name is replaced;
no person's use of it is recorded yet. rc.10 (2026-11-15) was installed by archive by their own sessions on both window
computers, where the maintainer used it: a frame of a scroll lays out only the text that is new and no blank space, so a
page in a large agent pane eases as the preview's does (he reported that the agent pane's scroll is even better). rc.9 (2026-11-15) put the cell panes' page back to rc.6's ease:
the row pace rc.7 added answered a cause that was not the one seen. rc.8 (2026-11-15) carried what his use of rc.7 asked
for: Claude rows start in Claude Code's classic renderer (his rule that day: Claude is not to run fullscreen), so the window's
eased scroll reaches their conversation; a row's new run starts with the terminal's input modes reset; the preview's
own messages in a box over the preview pane, held 5 s and fading, with plainer words for a refused drawing; and the
nav pane's status pinned above its tree. rc.7 (2026-11-14) carried the Chat title's name for a mapped private
channel. rc.6 (2026-11-14, the maintainer's word that it
was expected to become the release) carried what he asked for that day: an SVG example, the Chat drawer on Ctrl+K, a
line when drawing over a picture that is no image file, the drawer kept per row, the channel's name in the Chat title,
and every text pane's eased scroll. rc.5 (2026-11-14) carried the fixes for the four defects a person had
seen open on rc.4: a copy as one line, the wake holding a row's input before it waits, a parked
attach client that keeps reading with input around an attach never sent blind or dropped uncounted, and the daemon's
unit no longer restarting forever against another daemon; two parts no test reproduced stay open
(RELAY-SOCKET-HANG's long wait, KEYS-DROPPED-WHILE-A-ROW-ATTACHES's window warning). rc.4 (2026-11-11) carried the
preview that follows its row, the pane's copy and the chat drawer's look (rc.3 the drawer; rc.1 and rc.2 selection and
drawing). v0.7.3-rc.1 (2026-11-19) is an unpublished draft, cut from `main` on the maintainer's word (his choice that
day: 0.7.3 is a fixes release, cut as one candidate once its fixes were on `main`) after the whole local gate had passed
at the commit that was cut; its release workflow's builds, smokes and install smokes passed. The hosted Rust run on that
commit had two red jobs, both in tests the candidate's last landing added and neither in the product (a case file read
with CRLF on Windows, a row missing from the scoped gate's list), corrected on `main` after the tag. It was installed
by archive on 2026-11-20, on the maintainer's word in a session's pane, by the maintaining session on the hub (the
daemon restarted and every row was there after it) and by its own session on one window computer, whose window runs
it. The maintainer used it that day on the hub's sessions: a mention in a chat post, the drawer's cycle, edit mode's
Up and Down, typing and selection, the REPL drawer's colors and a line a program repaints, and a session asked to post
to its channel all worked, and one thing did not: a drawer's full height was lost when he moved between sessions.
v0.7.3-rc.2 (2026-11-20) is an unpublished draft, cut from `main` the same day on his word after the whole local gate
had passed at the commit that was cut; it is rc.1 with that one fault fixed (a row keeps its drawer's height), and its
release workflow's builds, smokes and install smokes passed. It was installed by archive, on his word in a session's
pane, by the maintaining session on the hub (the daemon restarted, ending the one open REPL, and every row was there
after it) and by its own session on one window computer. The maintainer used it the next day on the hub's sessions:
a drawer's full height stayed with its session, and one thing was slow: the Chat drawer took over a second to show a
session's channel after a switch, which the candidate did not make slower but made visible, since the drawer now
comes back at full height. v0.7.3-rc.3 (2026-11-21) is an unpublished draft, cut from `main` the same day on his
word after the whole local gate had passed at the commit that was cut; its release workflow's builds, smokes and
install smokes passed, and it was installed by archive, on his word in a session's pane, by their own sessions on
two window computers, whose windows run it; the hub stays on the second candidate, since the third changes only
the window. The maintainer used the third candidate that morning and called for the release; his one report on it,
a session slow to arrive, was measured to be the preview's older fault named above and none of the candidate's
changes. The third candidate is the second with the Chat drawer's fix: after a switch the window asks the hub for the channel at a pace that starts at 100 ms
(it had asked at 250 ms and then only at 1 s, and usually waited out the second for a snapshot the hub already
held), and a session shown before draws its channel's last messages on the first frame, for up to eight channels,
under a title that says they are being read again, with typing taken at once and only the send waiting until the
hub has confirmed the session's channel (`docs/defects.md`, CHAT-SWITCH-RELOAD-TAKES-A-SECOND, Closed). Of the four things the maintainer asked of 0.7.3,
two are built and in the candidate: a drawer's own key cycles it open,
full height and closed, with the status line on a full-height drawer's border, and Up and Down in edit mode move by
the row on screen under a cursor drawn over the text; drawing on a PDF page and selecting its text are not in it
and wait for 0.7.4, on his word (`docs/defects.md`, fe-ui). Also in the candidate: a name after `@` in a chat post is a Slack mention, resolved by the daemon
among the workspace's members and told back to the poster by name (the maintainer reported that an `@person` mention in Slack did not work; he posted one from the candidate and reported that it works, and that the name's exact spelling has to be remembered: nothing offers names as one is typed, `docs/defects.md`, chat); a skill that tells a session how to
post to its project's channel; the REPL drawer in Julia's own colors, its long lines wrapped at the pane's width, and the escape sequences in text a
program printed read by one linear grammar of at most 4096 bytes a sequence (the window's cell rule took minutes on a
megabyte of unfinished openers), and a person's eval in the drawer printing with color where an agent's runs as it did
(color follows a flag the window's request carries, so `sot-fe repl run --fresh` has none; an older window is sent text
with no escape byte), the drawer drawing those colors by styled run (a stack frame's row wrapping too, erase in line honored, and a
line a `\r` repaints costing what is written to it), and a program's writes of one line sharing one row as a terminal's do;
the
Windows launcher starting for a user name with a space in it (the maintainer's report); Escape on an edited buffer
drawing its discard question, and a discard showing the file as last saved; typing and selecting in edit mode shaping
only the lines a key changes (under 1 ms a key on a 5,000-line file, release build, where each took most of a
second; a file of one long line is as slow as before), with the selection drawn as a band under the text; and the scoped local gate running the tests that read
files outside their own crate. The second candidate keeps a drawer's height with its row, which the first one's full height did not (the maintainer, using the first: the
height was lost moving between sessions); he used the second and reported that it works. rc.14 holds what a person's use of rc.13
found (2026-11-17 and 18), each seen by him unless marked: the Chat drawer's foot explains how a post appears only until
this computer's first post; a key's letter is written lowercase everywhere in the window; the refusal to draw shows in
the preview's box only; words that follow a person's action stay on the status line 10 s against background writes (the
post key over a picture opened from the chat says why nothing is posted), a link going down shows at once, the
connection line never says connected for a computer whose link is down (a note from building it), a key the row's
program did not
take shows in the agent pane itself, and a preview's own words after a re-render or re-fetch nobody asked for go to the
preview's box (the limit that remains, another program whose words change at each saying, is in fe-ui's contract); a
project's private channel that a newly connected Slack app cannot read says so, with the line to type in Slack, in the
drawer, the channel list and the connected screen, whose list of such channels the daemon reads after the connect and
carries on `chat.workspaces`, and the post-as-you screen names the connected Slack app as the one to keep
and a connect whose codes are not known to be the connected Slack app's writes nothing and asks first, on one screen
where Enter keeps the connected app (CHAT-CONNECT-MAKES-A-NEW-APP: built, its premises about Slack unmeasured, and a
window older than this cannot show the question); the daemon writes no set of codes told to be of two Slack apps, which
it learns by opening the App-Level Token's socket once at the connect (a mixed set had ended a workspace's chat as
`wrong_app`, found in review, never seen by a person); the chat's messages say session and the computer that runs your
sessions, where some said row and the computer that runs your agents; the drawer asks for a chat name only when the post
goes out under one; and the manual's two Chat pages are rewritten for a first-time reader. rc.11 carries what the
maintainer asked of the Chat drawer on rc.10 (2026-11-15): Up and Down ease the view to a marked message out of view,
and Left over an empty draft leaves an open thread, as the nav pane's Left does. The `release/0.6.6` branch is closed to
all but fixes found in use. A
new release candidate waits until a person has used the last one and carries everything that use found, and
everything else known to be wrong (his rule of 2026-11-13: nothing is held back for the next candidate). In
progress is the project chat (the daemon speaks Slack itself,
in Rust, up to 8 Slack workspaces on one hub, each project's channel in its own, a person's post under a custom author): its plan of record is `docs/history/slack-client-plan.md`.
Its first stage's preparations (P2, P4, P10, P11, P5, P6, P9, P1), B1a (the record and normalization), B1b (the HTTP core) and B1c (the Slack calls) and B1d (the Socket Mode listener)
have landed, which closes B1; the stage continues with B2, then B5, each landing alone within the half hour. Of B2, the
configuration, the service, the watch model, the wire family, the hub composition, the per-action recheck, the request ops' dispatch and the watch ops with their
events have landed, and so have the window's network side of the family (fe-net's typed chat requests, replies and
events) and the window's first chat owner (one watched channel kept matched to the daemon, each loss recovered by a watch
and one read), which closes B2. Of B5, the drawer, these have landed: the Chat tenant, the owner in a leaf module, the
watch following the shown row, the set of reads in flight, a gap only after the daemon's slowest snapshot, wire's text
grammar, chat's door escaping every message text (with the hub's hello saying so), the literal projection, and the
view of the held records, newest at the bottom, and the title's words for every outcome (a code's words owned by wire);
a reader scrolled up staying put through arrivals, edits and deletes, and a deleted message kept in place as
`(message deleted)`, and the draft (one per row, within what its post can read back whole, drawn at the drawer's
foot), and the post (Enter posts the draft once under `[chat] name`, only on a connection whose hub's hello says it
posts plain text, and only a reply that proves the post clears the draft), and older pages (up to 256 messages read
back below the snapshot, a hard ceiling of 276 while a reader stays on the oldest), and the message mark (Up and
Down mark one held message whose header is in view), and one thread view (ArrowRight opens the marked message's
thread, read whole up to 156 messages, the channel's older ones giving way to it, never its newest 100; Escape closes
it), and posting into a thread (a draft goes where it was begun, the thread read again after the person's own
post), and selection and copy (a drag selects text inside one message, Primary+c copies it or the marked message's
shown text, never shared with the agent), and the native witness (the real window's chat through its State under a
virtual display), which closes B5's plan; a person's first use of the drawer, on rc.11, waits on the hub's chat configuration. A person's post from the drawer goes out under their own Slack user token, with nothing of the app, so a responder in the channel answers it as it answers anyone (built; that Slack's message for such a post has no `bot_id` is checked at a person's first post). Setting the chat up from the window is built: the daemon's `chat.connect` (three tokens
checked with Slack, the secrets written owner-only, the chat restarted from its files with no daemon restart),
`chat.resolve`'s `unconfigured`, `chat.channels` and `chat.pair` have landed, and the window sends all three: the channel picker the last two (an unmapped row opens it, and so does `chat.setup`, `Primary+Shift+K`), and the Connect step `chat.connect` (a row whose hub answers `unconfigured`, or `Connect a Slack workspace` at the end of the picker's list (`Connect Slack again` for an older daemon's), leads the person through making their own Slack app, named for their login, and pasting its three tokens), and so a computer with no `hosts.toml` is its own hub for the chat. The drawer's Slack look is in progress, in landings: Slack's dark colors, the header (the
bold name, a smaller muted 12-hour time), the badge drawn from the origin alone, the mark's band and the selection,
an author's messages grouped under one header with a tile in a gutter, and day dividers with the time alone in the
header and Slack's thread summary, and Slack's inline styles (bold, italic, strike and code, by the drawer's reading of
Slack's rules, not yet compared with the desktop app), and links, mentions on their slug and Slack's special tokens
shown as Slack shows them, fenced code blocks on one panel and quotes with their bar, and `(edited)` on a message Slack
marks edited (left out of every copy), and people mentioned by name (the daemon looks the names up, and a live
change takes them from its cache), and channels by name (a mapped channel, public or private; any other only when public, else its label or
id), have landed. An `.svg` file now previews as its picture fitted to the pane, and every
SVG that comes from a file (an `.svg` file, a markdown figure, a page's math, the last in one batch per frame) is drawn
in a bounded child of the window's own binary (it bounds its memory, CPU, crashes and inherited descriptors before it
reads, and answers on a private stdout) through one worker thread (one draw at a time, each job tagged with the shown
source's generation, a stale draw stopped at once, waiting input bounded, two strikes per generation) and a runner that
holds it to a 10 s wall; the window's own process draws only the Monitor's chart, its text clamped. A crash of it on a
Windows computer was seen to show no dialog and leave no dump or report (2026-11-12). Every text pane's scroll (the
preview, the Chat drawer, the agent pane, the Terminal and REPL drawers) eases over `[display] smooth_scroll_ms`, 150 ms
by default, the terminals and the REPL a whole row at a time (2026-11-14, on the maintainer's word), each frame of it
shaping only the text that came into view (2026-11-15). A PDF page and a video's poster
are drawn by the computer's own poppler and ffmpeg where the kernel's search path has them, and otherwise by Julia's
copy, which the first preview that needs it fetches once per user per computer in a child process (nothing is
downloaded at install, and no copy is loaded into the kernel). Also in progress,
built alongside the chat: the agent sees the person's selection (`requirements.md`, "The agent
sees what the user selects"); its wire op, the daemon's pure check and the handler, with its replies (`shared`, `held`, `no_agent`, `not_a_window`; the file published or removed per row) and the withdrawal (the file removed at its setting connection's end and by the start-up walk) have landed; the variable naming the row's selection file in each leg's environment is built, and so are the prompt hook that prints it, the marker that says which legs carry the hook and the test of the path from a connection standing in for the window to the hook, the window's network side of the request, and the window's share of a released text selection (in rendered markdown the source lines it was rendered from; sent when it changes,
cleared when it goes, sent again after a reconnect, each reply on the status line), and the manual says how a selection
or a drawing reaches the agent. Text selection is built for Claude Code and for Codex on Unix. The done test through a
window is not run for either agent, and delivery in a real
Codex window still needs checking (CODEX-SELECTION-WINDOW). Drawings reach Claude Code, and since 2026-11-22 Codex on Unix. Figures, on the maintainer's word
(2026-11-16), are built by the plan `docs/history/chat-figures-plan.md` in place of B4: a row's agent posts a file, the drawer
shows a message's pictures and opens one in the preview, and a person posts the previewed file, all in memory, nothing
on disk; all of it has landed: the chat's share of a file (Slack's three upload steps, only the share a mutation), and the share's read-back (an own file share takes its origin and name from its label), wire's two ops, and a row's post of a file of its folder (`sot-fe chat post --file`, through the daemon's `chat.post_file`), which closes the first goal, and a picture's bytes from the channel to the window's network side (the daemon's `chat.file`, its bytes the reply's blob, and fe-net's request for it, bounded by its variant), and the window's pictures owner, which asks for the thumbnails of the pictures the drawer places, one at a time per hub, and holds them decoded within bounds and draws them in tiles, and a person's post of the previewed file (`Primary+u`, under their own user token), and the opening of a picture in the preview (a click on a tile, or `Primary+o` on the marked message; its original decoded only in the window's bounded drawing child, never in the window's own process), which completes the plan. Mail (B3) has landed: the filing that names its expected row
(P14), one poll's bounded batch and the one reader of a sender's lines in every inbox have landed, and so have the chat's
owner running from the service's start (delivery can run with no window open), one bounded, marked mail body per
channel post with its one reader, the scan read (both bounds, never a cursor; a thread continuation under a lower bound
alone refused), each delivering channel's boundary file and its filed set in memory, a delivering configuration of at
most 32 channels each with its own floor, one chat listener per comm folder, the watch model handing every new record
of a delivering channel over once, in order, and the recovery traversal, the channel walk with its horizon and the
walk of every thread with a reply after the boundary (a thread Slack answers `thread_not_found` reads as empty, so a
caller may commit to the horizon from a complete pass), and delivery's
decisions, pure (one queue for live and recovered mail, nothing filed before the start's read, a post counted filed
only when its filing returns so; passes owed and paced, each channel's own backoff, and the boundary's commit, which
never reaches a post still pending), and the mail jobs (the recipient, the guarded filing behind the hub check, the
boundary's write and the start's read of every inbox), and the daemon's live delivery (each new post of a delivering
channel filed to its row after the start's read, one filing at a time) and its passes (posts refused or missed found
and filed once, the boundary written after), and the delivery's end before a step-down or a retirement (its filing in
flight returned, its pass and read stopped), which completes the daemon's delivery, and the row replies (a row's agent
answers in its channel, in the mail's thread, through `sot-fe chat post`, one post per call, exit 3 when the post may
exist; the daemon refuses a person's post from anything but a named window and a row's under any name but its own
handle), so a channel post becomes mail and the row's answer reaches its thread with no window open; it is off
until a hub's `chat.toml` is made delivering, as the manual's configuration page says how (seen once on a live
hub, 2026-11-24: a person's post filed as mail within a second, an idle Claude session woken by it, and the
session's answer in the post's thread; a post missed while the hub was down and a Codex session's mail are not
seen live); and, on `main` since 2026-11-24 and seen on the candidate that evening (a post by the owner in a thread
was filed with its mark; another member's post beside it is not seen yet), a post by the Slack account whose user token the
hub's chat holds is filed as mail whose first line says it is the user's own (the maintainer asked that day that
a session can tell a post by the owner of its sessions from any other member's, with no Slack id or name in a
session's rules; the session skills say what such a post may direct and the four things that still take the
person's word in the session's pane; CHAT-OWNER-MARK-NOT-SEEN-LIVE, open), which rests on two rules for all mail
that landed with it: a client files only under a valid name, so only the daemon's chat files as `#chat`, and a
poll prints every line of a message after its first behind `> `, so no message's text can pose as the start of
another (messaging's contract has the rules and their limits); and, the same day, a session
deletes a message its project's Slack app posted in its own project's channel, with `sot-fe chat delete <ts>`
(the maintainer asked that day that a session may delete messages in its channel when its owner has explicitly
asked it to; the daemon admits a delete only for the asking session's own channel, Slack lets the app remove
only its own posts, and the owner's permission is a rule of the session's skill, which the daemon cannot check;
the candidates through the third delete the message and leave the files it shared in Slack, shared nowhere; a
session used it on the candidate at its
person's ask, 19 of its own posts deleted and 11 already gone, and the next day another, on the maintainer's word,
deleted its own post that had a reply under it (the reply stayed, as a delete removes one message) and its own
post that shared a file, and was refused a message he had typed); and, on `main` since 2026-11-26 and used by a
session on the fourth candidate (on the maintainer's word it deleted its own two file posts, a reply and then its
thread's first message, and each was gone with its file in two seconds), a session's delete of a post takes the post's own files with it: the daemon reads the
message itself, checks that it is the app's own, deletes each file the app posted that it sees shared in that one
message and nowhere else, and deletes the message last, so the same command run again finishes a delete that
stopped halfway (the maintainer asked that day that a session can delete the files and images it posted, since
otherwise it cannot delete the whole post or reply; a reply is asked for with its thread's time, a session can
name no file, a file a person uploaded or one the app sees shared anywhere else stays and is named with why, and
a share the app cannot see is not known to it, so such a file goes with the post, which the maintainer saw on
the fourth candidate on 2026-11-28, when a file he had shared into a direct message was gone from it after the
session's delete, and accepted that day as the stated limit; what Slack does at each step
was measured against it on 2026-11-26, a private channel's share and a share hidden from the app excepted, and
both of those have since been seen on the fourth candidate;
CHAT-DELETE-FILES-STAY, Closed; the checks a candidate owes are in CHAT-DELETE-UNMEASURED, and the files earlier
deletes left behind stay, CHAT-DELETED-POSTS-LEFT-FILES); and, on 2026-11-24, a
session pairs a project with a Slack channel and unpairs it, with `sot-fe chat pair <session> <channel>`
(the channel by its name or its id) and `sot-fe chat unpair <session>`, and the daemon's log says who made each
pairing, a window or a session by its handle (the maintainer asked that day that a session can pair a project
folder with a Slack channel itself, and unpair it, without a person at a window; the three landings of a written
plan: a session may change the folder of any session of its own daemon, but only by pairing a folder that has no
channel with a channel no mapping holds, or by unpairing, so moving a paired folder and taking a missing
folder's channel stay a person's in the window; a window showing a project with no channel asks again each
minute, so a session's pairing shows there within a minute; the window's own pairing runs through the same core
as a session's and behaves as it did; on the candidate a session, asked by the maintainer, was refused for a name
the Slack app could not see and then paired its project with a channel he named, and later unpaired it and paired
it again, after which a post he made in that channel reached the session as mail marked as its user's own and
woke it; the window's showing of a session's pairing is not seen); and, since 2026-11-25, a session lists the
Slack workspaces this computer connects and the channels
the Slack app can see in one of them, with `sot-fe chat workspaces` and `sot-fe chat channels` (the maintainer
asked that day, after that refused pairing, that a session can compare what a person asked for with what exists;
a listing writes and joins nothing, marks the channels a mapping holds, and with no workspace named is of the
default, as a pairing is; a session ran both on the second candidate against real Slack, and no one has compared
a listing with Slack's own, CHAT-LIST-UNMEASURED, CHAT-LIST-LIMITS); and the Chat drawer's list for choosing a
project's channel is a tree, every running workspace a row that opens in place with Right and closes with Left,
its channels beneath it, drawn as the nav pane draws its rows (the maintainer asked that day that choosing a Slack
workspace and channel look and work like the window's file and session navigation; the three landings of a
written plan; the paging between workspaces with Left and Right is gone; the maintainer used it on the second
candidate and reported that the tree works; the particulars not yet looked at one by one are in
CHAT-PICKER-TREE-NOT-SEEN); and, since 2026-11-25, a session reads its project's
channel, or one thread of it, back with `sot-fe chat read` (the newest 50 messages as one line each: time, who, files and
first words, with a deleted parent whose thread has replies listed as one line), the exit-3 words of a post name the read that
shows whether it went out, a file post whose share answer names no message time asks Slack once more for the file and, when that
names none either, says on a second line how to find the time with the read, and the daemon's log carries one line for each post or file post that ends unknown, with the Slack
step and a fixed code for why (a session had seen a post end unknown with nothing to say why or whether it existed, and
another could not name its file posts to the delete; CHAT-POST-UNKNOWN-NOT-READ-BACK and
CHAT-DELETE-CANNOT-REACH-A-FILE-POST, Closed; on the second candidate a session's read of a thread worked and its
read of a channel was refused, as told above, and its two file posts, one with a comment at the top level and one
with none into that post's thread, each printed their time; the checks still owed are in CHAT-READ-UNMEASURED);
and, the same day, three chat words a session found
unclear (a pairing that delivers says new posts reach this project's session when it is the session's own, an unpairing says a
delivering channel's posts no longer reach it, and a chat mail's first line names the channel as `#<name> (<id>)` when the
daemon's name cache holds it; the last was seen on the fourth candidate, in the mail of a post the maintainer made
in a session's channel, and the first two are seen by no person);
SlackClaw's pause switch (its PR 18) merges on his word when the
first channel moves. Also in progress: the agent sees what the user draws (`requirements.md`); the wire's drawing has
landed, and so has the daemon's picture (the figure with the person's ink, inside the project), written through
platform's write beneath a root (its guarantee 17, on Linux, macOS and Windows); the daemon makes a drawing the row's selection (one at a time, withdrawn as text is; Claude rows, and Codex rows on Unix), and the window's drawing has its pure owner (points mapped onto the base,
strokes, undo, clear and the right-button erase), its raster, drawn over the figure it belongs to and no other, and its
mouse, keys and status lines, each row keeps its own drawing across a row switch, and a blank canvas (Shift+D) takes the
pane over the preview without touching it; the daemon's hello says it takes a drawing, and the window's network side
sends one only on a connection whose hello did; and the window shares the drawing with the row's agent and withdraws it,
each reply on the status line, which builds the drawing for Claude rows; a person has used it through a window (on a
picture, a blank canvas and a markdown file, 2026-11-11, on a release candidate); a Codex row on Unix takes a drawing
since 2026-11-22, used by no person yet; and a drawing on a PDF page is on `main` since 2026-11-23, used by the
maintainer on the candidate (a Claude session was told the file and the page and saw his ink where he drew it): the window takes the shown page as the base, the daemon has the row's kernel draw that page and puts the ink
over it, and the agent is told the file and the page (one drawing per session, so a stroke on another page replaces
it; `docs/defects.md`, DRAW-ON-PDF-PAGES, open); and, the same day, a person selects text on a PDF page: a drag over
the shown page marks whole words and the pane's copy chord copies them, from the page's words and their boxes, which
the kernel's PDF plugin reads with the text tool beside its page tool and the daemon serves only as words (five of
the seven landings of a written plan; the hosted run fetched Julia's copy of the tools and read a page's words on
Ubuntu, macOS and Windows; the maintainer selected and copied on the candidate, on Windows, the first copy through a
real clipboard, and the text came whole with two differences from the page, a heading's number and its title on
two lines and each subscript apart from its letter; since that day a copy keeps a
section's number on the line of the title beside it and a subscript or superscript on its letter, which the
maintainer saw on the fourth candidate, on Windows, copying a numbered heading and the paragraph under it from
the repo's sample page (the heading came as one line and each subscript on its letter),
PDF-COPY-SPLITS-HEADINGS-AND-SUBSCRIPTS, Closed, which has the limits); and, on `main` since 2026-12-08, when the
maintainer asked that day for it to be finished, the session's agent sees that selection: a released selection is
shared with its file and page, the daemon has the row's kernel read the page's words again and refuses any that
differ, and a refused share leaves a drawing on the same page shared (the last two landings of the plan;
PDF-TEXT-SELECTION, Closed, which has the limits; used by no person yet). On `main` since 2026-12-09 the release of a selection
or of a drawing on a PDF page waits on the row's kernel off the window's connection, its shares still applied in the
order sent and none after the connection's end (SELECTION-RELEASE-HOLDS-THE-CONNECTION, Closed, which has the
limits). On `main` since 2026-12-11, after the maintainer asked that day that a session can look at what he has open in
the preview, a session asks with `sot-fe shown` and is told the file and the part in view (an image's region, a PDF's
page and region, the lines of a text or markdown file) of the window he used last, which tells each daemon it is
connected to what it shows once the view has been still for half a second (PREVIEW-SHOWN-NOT-READABLE, Closed, which
has the limits; used by no person yet). Also in
progress: the daemon test run toward the maintainer's four minutes, and one shared test tool.
The gate runs bash 3.2 per changed suite and its longest jobs first (a whole run about 4 minutes at 20 jobs), and
platform's hold tool (its guarantee 16) works in one process and across processes; the chat watch's, the wake's and the
rows' activation test seams and the wake's absence waits are on it; the spawn suite's fixed wait is gone (about 225
seconds to 29). A Claude row stopped at Claude Code's folder-trust dialog under the declared prefix is restarted once
(REAUTH-TRUST-LOST, which stays open until a real loss is seen recovered). Also in progress, since the maintainer
asked on 2026-11-21 that every function work with Codex: Codex parity, built item by item by a Codex session in a row
of its own from written briefs, each item reviewed by a Claude reviewer before it lands. On `main` past 0.7.3, none of
it used by a person yet: a Codex row starts in Codex's inline renderer, so its conversation reaches the window's
scrollback (CODEX-ROW-NO-SCROLLBACK, open until a person checks it in a row); a spawned child given no name takes the
handle of its own agent kind; an install that selects only Codex puts the shared commands (`sot-fe`, `show-result`,
`sot-gh-auth`) on the path, and no install replaces a file of the person's at one of those names (it stops before it
writes anything and names the file); the end-of-turn hook measures a Codex turn from that turn's own records, and a
turn it cannot read is unknown, never large (CODEX-STOP-HOLDS-SHORT-TURNS, Closed); seven row skills (`julia-repl`,
`project-log`, `show-result`, `sitrep`, `sot-shared`, `sot-status`, `worktree`) reach a Codex session from the sources the Claude
install uses, through a plugin published only in Codex's own cache on Unix and enabled only by a launch through `ccx`,
with nothing written into the person's Codex configuration (CODEX-ROW-SKILL-DISCOVERY, open); and a person's text
selection reaches a Codex session on Unix, `ccx` passing `--no-daemon` where the installed Codex knows the flag so a
row's session and its hooks run in the row's own process (CODEX-SELECTION-WINDOW, open); a person's drawing reaches a
Codex session on Unix by the same hook, as text that names the picture file (that a live session opens the file by
itself is not seen, the same entry); a Codex session is told its handle, its handoff and its open question again after
a clear, a compaction or a resume; and a Codex session records which conversation it is in, in a file of the row's
state folder (CODEX-ROOT-THREAD-HOOKS, open), and mail filed to a Ready Codex row asks that conversation to poll
through Codex's own queue, once for each batch of unread mail, with nothing typed into its terminal (sessions operating
Codex rows had seen them never woken by mail, CODEX-IDLE-ROW-NOT-WOKEN, Closed; seen once in a live session, on the
second candidate: mail filed to an idle Codex session began a turn there within seconds, by the queued request and
with nothing typed into its terminal, and the session answered; the other checks of CODEX-WAKE-QUEUE-LIVE are owed,
open); and, since 2026-11-25, a Codex
session that mail does not wake, because its agent was started without the session's Codex hooks and has named
no conversation, is marked `[not woken by mail]` in the window's Sessions list and listed by `sotd status`, and
`sot-fe restart <session>` starts such a session's agent again under the current daemon, in a new conversation
(sessions on a hub had seen every Codex session that was running through the update to the first 0.7.4 candidate
stay unwoken, with nothing to say so and nothing to start it again, CODEX-ROWS-BEFORE-AN-UPDATE-NOT-WOKEN, Closed;
the restart is refused during a turn, for the asking session's own and for a session that is not marked, the
daemon restarts nothing by itself, and a send still says only that it was filed; mail wakes the session afterward
only where that computer's install starts Codex with the hooks, which the command's words say; a session used
both on the second candidate: `sotd status` listed the two Codex sessions that had run through the updates, a
restart of one, asked by another session, started a new conversation, took the session off that list and was
followed by the wake told above, and a restart of the asker's own session and of an unknown name were refused;
the maintainer saw the window's mark on the fourth candidate, on a Codex session that had run through the
updates; no person has used the restart); and, since 2026-11-23, a Codex row's work state belongs to
the root turn that set it: an interrupted turn releases the row's working state where the row had stayed working, and
a late event of an older turn no longer clears or completes the newer one, by rules built on what Codex 0.171.0 was
measured to send to its hooks in a scratch home (CODEX-TURN-OWNERSHIP-LIMITS has the limits; no live row's interrupt
has been seen). On `main` since 2026-12-20, asked by the maintainer that day (Codex sessions on Windows the same
way as Claude Code's), built by the Codex session in six landings, each read by a Claude reviewer, and run by no
real Codex on a Windows computer yet: the candidate that carries it is that first run. A Codex session starts in a
row on Windows, started by the daemon itself with no launcher process of its own (`codex.exe`, or the npm package
through its own Node launcher), and the daemon refuses to create the row where it finds no Codex, no Git Bash or no
Windows PowerShell 5.1; the session's first turn joins the mail network, reads its handoff and checks its mail; its
hooks, run through Windows PowerShell and Git Bash, tell its work state and check mail at a turn's end; mail filed
to it at rest asks its conversation to poll through Codex's own queue, with the Sessions list's marks for a session
mail does not wake and for mail that waits after an interrupt; six row skills reach it through a plugin the
installer publishes and an update replaces whole (`julia-repl`, `project-log`, `show-result`, `sitrep`,
`sot-shared`, `sot-status`; `worktree` is left out on Windows); and a person's selection or drawing reaches it at
each prompt. The manual's page `guide/codex-windows.md` says what the computer needs and what is not yet checked
live. Proven on Linux and on hosted Windows runners with a stand-in for Codex (its Windows-only cases run in the
hosted Rust run's Windows jobs); the folder-trust and sandbox screens Codex may show on Windows outside the declared trusted
prefix are described in that page from one measurement and are a person's to answer. Not built for Codex: a
structured question to the person shown red (Codex's hooks cannot carry it, CODEX-QUESTION-NOT-SHOWN), a person's
reply from a page (CODEX-PAGE-REPLY-NOT-TIED-TO-A-QUESTION), the move of a row to another account, and the three
messaging skills and the work-state hooks kept to a row's session (CODEX-GLOBAL-SKILLS); on Windows also the
`worktree` skill, a direct copy to the clipboard, and `sot-fe restart` for a session mail does not wake. Also in
progress, since the maintainer asked on 2026-12-08 for the mods of ADR 0051 (accepted
for 0.7.Z): `core/` declares the mod surface (`Mod`, `Event`, `react`, `tree_children`, `changed` and a mod's
three-argument `preview`), and the first mod, the agents view (`julia/mods/AgentsView`: each row's work-state and
current tool, its subagents, and a timeline of its last two hours drawn with CairoMakie), is built and tested by
feeding it record lines in its tests; the mod host that would load it, the agent record it reads (a file per row that
`sotd agent-record`, started by each hook event, appends to) and the window's Mods mode are unbuilt, so no person can
see it in a window yet. Also in progress, since the maintainer decided on 2026-12-16 that the people of a lab share a
workspace through a protocol of its own: the shared workspace's client (`rust/shared/`), built from the
specification of the workspace protocol and used by no one yet: the daemon can join one shared workspace from an invitation given on standard input (`sotd shared join`), makes a node and an invitation to it from a terminal (`sotd shared node`, `sotd shared invite`), keeps its link across restarts, answers the page's three shared verbs from it and shows one status line, used by no person yet; on `main` since 2026-12-17 a session reads the workspace and changes it with `sot-fe shared read` and `sot-fe shared change`, each change recorded as made by the person through that session, and `sot-fe shared read .` finds the project whose pointers hold the session's folder, which the skill `sot-shared` tells every session (guarantee 21 of the crate's contract; a pointer's address is made from a git remote or is an absolute folder, checked when a change is queued), used by no person yet; on 2026-12-16 sessions ran it against the real server, built from the protocol's own repository on a lab computer, with two daemons: a join, a node, an invitation and the page's three verbs. On `main` since 2026-12-18, asked by the maintainer that day and used by no person yet, the hub takes the draft of the protocol's revision 9: its change check takes a link from one node to another, with a type such as `part_of` or `depends_on`, a session's read of a project lists the links that start or end at it, and a change a server refuses as a bad request, when it names what revision 8 or 9 added, is told as possibly made against an older server; that revision's done test passed by hand against a server built from the draft. On `main` since 2026-12-19, asked by the maintainer that day and used by no person yet, the hub takes the draft of revision 10, in which a server says in each read's answer which revision it follows: the hub keeps the last one it was told in memory, its list of what a person may change and its change check leave out what that revision lacks (nothing yet, since a server that says its revision says 10 or later), the possibly-older words are used only while no read has told it, and the page's read and a session's carry it as `server_revision`; that revision's done test passed by hand against a server built from the draft, and no server people use was known to take revision 9 or 10 when it landed.

On `main` since 2026-12-17, used by no person yet, a session's name in the window's strip and in its Sessions list ends with `#n`, the number of posts other members made in its project's Slack channel since the person last looked at it (`#99+` past 99), drawn on the hub's own sessions, with one total over all channels on the bottom border after the version (a channel two computers tell counts once there), `@m` in place of the number where posts name the person, a key (`Primary+Shift+n`) to the next session with a count that shows its Chat drawer, a read of each counted channel's newest 20 posts after the Slack socket was made again (a channel that delivers mail is read by the mail's own pass), and the Chat drawer clears it in every window when it shows the channel at its newest post (`docs/defects.md`, CHAT-COUNT-MISSES-WHAT-THE-HUB-DID-NOT-HEAR and CHAT-COUNT-IGNORES-SLACK-READS-AND-REPLIES have the limits). Queued, not started: the installer-observation
pass (`pass/install-observe`), and each subsystem's findings in `docs/defects.md`, handled at its pass.
