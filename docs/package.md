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
The design records (52 ADRs and their index) and the old folder pages live in `docs/history/` and load nowhere.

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
  (`rust/repl-host/`) holds the REPL child's recipe and the REPL host (`sotd repl-host`), its relay and its lane; the
  daemon has one started for each session's REPL.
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
`sot-webview` and checked in the gate only by compiling; its eighteen desktop tests are in no gate; fourteen of them were run on a person's
Windows computer on 2026-12-27, by hand, and thirteen passed, the test for the arrows a page's title names among them; one failed there and on a hosted
runner, WINDOWS-VIEW-ASKS-THE-OTHER-ORIGIN, open; the one for a pinch, written later, has not run; and the three left need a person's click: the two for the window's own chords, which saw no key on that
runner, and the one for the click into a page, which has never run; on Linux under X11 a WebKitGTK helper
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

A landing's account goes in `docs/history/passes.md`, as its record already does, and this section changes only when one
of its lines stops being true. The account it held until 2026-12-27 is in `docs/history/state-to-2026-12-27.md`, which
nothing loads; faults are in `docs/defects.md`.

- v0.7.6 (2026-12-08) is published. `main` at a87430463 is proposed as 0.7.7 and not released. Past v0.7.6 it has a
  session REPL that outlives a daemon restart, a home page, web pages shown live in the preview, counts of new Slack
  posts, Codex sessions on Windows and a session's use of a shared workspace; `docs/src/whats-new.md` lists the rest.
- The branch `line/0.8` (0.8.0-dev, in no release) holds all of `main` up to that commit. On it a person can also:
  - see the shared workspace's projects, goals and tasks with their sessions as a tree (Projects mode, `Primary+p`);
  - start several chats in a project, open an ended one again, and open the project's places as files;
  - answer the questions that wait on them from any pane, the decision page beside each (the Queue, `Ctrl+q`);
  - see how far long jobs are, of the shown session or of all (widgets, `Ctrl+w`), each on a small card, in groups by project, that opens over the whole window with the web page its job has, three such pages ready made, and answer a question a job asks there;
  - clear the count of new posts by reading them in Slack, and see in the Chat panel which posts are new;
  - get a killed Claude agent back in its conversation, and narrow a terminal without losing the ends of its lines;
  - switch sessions by key while a file is open in edit mode or a web page in the preview has the keys.
- Half built:
  - mods: the host, the agent record and the Mods mode are unbuilt (ADR 0051, `julia/mods/AgentsView/CLAUDE.md`);
  - widgets: showing them to every member of a shared project is unbuilt (`rust/protocol/CLAUDE.md`, guarantee 20), and so are a live page and a picture of a session of another computer than the hub in the drawer's page;
  - Codex on Windows: its tests use a stand-in, and `docs/src/guide/codex-windows.md` names what needs a live check;
  - Codex: a question to the person is not shown as a Claude session's is (CODEX-QUESTION-NOT-SHOWN);
  - the installer's observation rebuild, on the branch `pass/install-observe` (INSTALL-OBSERVE-071).
- Release rules stated only here: a candidate carries everything built and is the release if it works; the branch
  `release/0.6.6` takes only fixes found in use.
