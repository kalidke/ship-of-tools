# Modes

A **mode** is a switchable root for the navigation tree. Every mode has the same
shape — a parent → current → children hierarchy shown as a collapsible outline —
and a hotkey swaps which tree fills it. **Cursor position is preserved per mode**
across switches, so jumping from Files to Modules and back lands you exactly where
you left each one.

```@raw html
<DemoLoop name="modules" caption="Modules mode: the cursor moves through a module's definitions, with docstring and source in the preview." />
```

The five navigation modes are native Rust views in the frontend: Files, Modules,
Sessions, Hosts and Projects. Files, Sessions, Hosts and Projects are built in Rust; the Modules tree
comes from the Julia kernel. The former `Mode` extension type has been removed
from core. [ADR 0051](https://github.com/kalidke/ship-of-tools/blob/main/docs/history/adr/0051-mods.md#the-mod)
specifies future view extensions as `Mod` subtypes with `tree_children` and the
three-argument `preview`, shown in a generic Mods navigation mode. The mod system
is planned for a 0.7.Z after the 0.7.0 tag and is not built. The planned Agents and
Outputs views become mods under that decision. See [The Dispatch ABI](../extend/abi.md)
for the current extension surface.

## The same shape everywhere

The window's navigation pane is a single collapsible tree: a parent context, the
current level, and its children, shown through nesting. What changes between modes
is *what* the tree enumerates and what the preview pane shows for the cursored node.

## The nav modes bound today

The frontend binds five navigation modes. Each is a single-character chord that is
active **only in navigation focus** — in the pty panes, the editor, or a prompt,
those characters stay literal text.

| Key | Mode | What it roots the tree at |
|-----|------|---------------------------|
| `f` | Files | the project filesystem |
| `m` | Modules | modules and their definitions (types, functions, macros and submodules), read-only, from `JuliaSyntax.jl` |
| `s` | Sessions | workspaces — the projects this backend is hosting |
| `h` | Hosts | the remote hosts you can target |
| `p` | Projects | the projects of the shared workspace with your sessions in them, and a Sandbox holding every other session |

Files and Modules navigate the project. Sessions and Hosts navigate the deployment
surface: which project and which machine. Projects lists the projects of the
[shared workspace](shared-workspace.md).

In Files mode the key that pins a file in the preview is `Shift+p`, since the bare `p`
enters Projects mode. `Ctrl+p` (`Cmd+p` on a Mac) goes into Projects mode from any pane and out of it again
([below](@ref projects-mode)).

A folder with more entries than one listing holds, about 5,000 with ordinary names, is listed in part: its last row says how
many entries are not listed and after which name. A folder that does not answer within 10 seconds, on a network drive that has
stopped for example, is said not to have answered.

### Sessions mode (`s`)

Sessions mode lists the workspaces the backend knows about and lets you commit a
new one. The session picker uses three chords on the cursored directory:

| Chord | Action |
|-------|--------|
| `Enter` | Create a workspace with a Claude Code agent. |
| `Ctrl+Enter` | Start Codex. See [Codex on Windows](codex-windows.md) for host requirements and the mail mark. |
| `Shift+Enter` | Create a workspace with a plain shell and no agent. |

One backend daemon hosts one Julia kernel per workspace, routed by `workspace_id`,
so switching workspaces is fast and does not tear down the kernel — switching is
like tmux windows in the same session. You can also cycle the active workspace
directly with `Shift+ArrowRight` / `Shift+ArrowLeft`.

`Ctrl+Shift+x` (`Cmd+Shift+x` on macOS), pressed twice, ends the session the cursor is on, here and in Projects mode. Ending the
session in view moves the view to the next session in the Sessions list, which runs across computers: the one below it, else the
one above, or the empty default view when no session remains. The status line names the session shown now, and what you were still typing
does not go to it ([Keybindings](../ref/keybindings.md)).

#### Accounts

A session normally runs under the agent's default login. To spend a *different*
subscription — a team account, say, kept separate from your personal one — add
an account outside Ship of Tools first:

```sh
mkdir -p ~/.claude-auth/team
CLAUDE_CONFIG_DIR=~/.claude-auth/team claude
# then, inside that claude session: /login
```

Once that subdirectory exists it appears as a choice in the session picker
(`Tab` cycles it) — Ship of Tools discovers accounts, it never declares or
creates them, and it never stores a credential of any kind. A subdirectory
you haven't logged into yet still shows up and is still selectable — the
row's own pane runs the login on its first start. Sessions running under a
non-default account show a short `· <name>` suffix in the Sessions list so
you can tell at a glance which subscription each one spends.

An account folder holds only its own login and Claude's own per-account
runtime state (sessions, caches, and the like). Everything else — `CLAUDE.md`,
`settings.json` (hooks, permissions, model, status line), `agents`, `commands`,
`skills`, `plugins`, `output-styles`, per-project memory (`projects`), and
prompt history (`history.jsonl`) — is **shared with the default folder**: on
the first session in a new account, the daemon links each of those entries in
from `~/.claude`, so the account starts with the same instructions, hooks,
and history as the default login. An entry already present in the account
folder — created by you, or from an earlier session — is kept as is and
overrides the shared one; to use the shared one instead, remove the
account's own copy. The Ship of Tools skills and work-state hooks are not in
any of these folders: a session Ship of Tools starts carries them itself (the
skills from `~/.sot-comm/claude-layer`, the hooks in its own launch settings),
whichever account it runs as. The two mail hooks are the exception: every install
and update merges them into an account's own `settings.json`. User-scope MCP servers live with the per-account
state, so add them separately for each account you want to use them from.

On Windows, a symlink needs Developer Mode or the symlink privilege, and a standard desktop user has
neither. Where the daemon cannot make a symlink, it shares each folder through a **junction**, which
needs no privilege, and checks that it can read through it; if it cannot, it removes the junction and
the session does not start, naming the reason. `CLAUDE.md`, `settings.json` and `history.jsonl` become
**copies**, made once at the account's first session and its own after: later changes to the default's
file do not reach the account, and the account's do not reach the default (a file the default lacks is
not created). Two limits follow. A junction made by a non-administrator cannot be crossed by a process
that enforces redirection trust, such as an ssh session on a host that sets it for `sshd.exe` or a
process a system service starts; the desktop does not enforce it. And a junction works on a local NTFS
or ReFS volume only. To share the three files by symlink instead, an administrator turns on Developer
Mode (Settings, System, For developers; a standard user cannot), and then, with no session running in
that account and after saving anything you want from its copies:

```powershell
$acct = "$env:USERPROFILE\.claude-auth\team"
foreach ($n in 'CLAUDE.md', 'settings.json', 'history.jsonl') { Remove-Item -LiteralPath "$acct\$n" -ErrorAction SilentlyContinue }
```

The next session in that account links each file the default folder has. The folders keep the junctions
already made, with the same redirection-trust limit. Without an administrator, the copies stay the
account's own.

An account name is lowercase letters, digits, `-`, and `_` only, and must
start with a letter or digit — `team`, `team-2`, and `a_b` all work,
`Team` and `../etc` do not.

Claude only, this release — Codex accounts are deferred, so a codex row
always runs the default login.

### [Hosts mode (`h`)](@id hosts-mode)

Hosts mode lists every daemon host the frontend is connected to. The frontend
dials every daemon host declared in `hosts.toml` at once (with no such file, the
one server it was installed with), so each row shows
whether that host is connected or unreachable, or, when its daemon answered and
refused this window, why (`daemon out of date` for a daemon still running an
older version than the window speaks), tagged `[current]` for the host
you are working on and `[default]` for the first connection. `Enter` on a host
moves the Sessions view to that host's group; there is nothing to relaunch.

The launcher's primary host is the hub unless `SOT_HOST_NAME` (or `SOT_HOST`)
names another.

### [Projects mode (`p`)](@id projects-mode)

`p` in the navigation pane enters Projects mode, and `Ctrl+p` (`Cmd+p` on a Mac) enters it from any pane, the agent pane, a
drawer, the editor and a page in the preview included, with the keys then in the tree. Pressed again, `Ctrl+p` leaves: the session shown
is back in the mode it was in, and the keys are back in the pane that had them when you went in, or in the navigation pane where that
pane is not shown any more. A drawer that was at full height comes back at its own height. Programs in a terminal no longer
get `Ctrl+p`, the agent and the Terminal drawer's shell among them, on Linux and Windows; most of them read it as the previous line, and the Up arrow does the
same there. In the Help drawer the key prints the cheat sheet, and while the window asks a question or a folder is being chosen
it does nothing of its own. To give it another key, set `projects.toggle` in your [keys file](../ref/keybindings.md).

While the mode shows, the session strip along the window's bottom edge does not: the tree lists the sessions, and the panes
take the strip's rows. The strip is back, as it was, when you leave the mode, and the keys that go from one session to the
next follow its order meanwhile. The tree colors a session's row as the strip colors its name, on the rows that are open; the overview's
Queue lists the questions that wait on you.

Projects mode shows the shared workspace your hub's daemon has joined as a tree. The first
row, `Projects`, carries the workspace's name, or why there is no tree; a workspace whose name
your copy does not hold leaves the row as `Projects`. Beneath it come your top-level projects,
then `Others` (left out when there are none) and last the `Sandbox`.

Which projects are at the top level depends on whether you have a list of your own. Until you
have one, the top level is the starting set, in alphabetical order of name: the projects (nodes
of type `project`) that are part of the workspace itself, or, where the server keeps no links at
all, every project that is part of no other project. A list of your own, when one exists, is
shown in its order; this window only reads it and cannot change it yet. `Others` holds every
other node you can see, of any type (a paper or an instrument as well as a project), that is not
under a top-level project, which is why it is not called projects.

A project opens onto seven rows, each with a count of what is in it; one with nothing in it says 0 and does not
open. The first, `Goals and tasks`, holds the project's [goals and tasks](@ref projects-goals), below. The last four, `Code`, `Data`, `Results` and `References`, hold its [places](@ref projects-places), below. `Subprojects` opens onto the projects that are part of it; a project that is part of two is
listed under each. `Chats` opens onto your sessions that are placed in the project, of every computer
this window connects to: first the project's own chats (marked `chat`), then the others, and last
the project's chats that have ended, the last used first, each with the day it was last used. It says
`only you` because only you see them: which project a session works for is kept by the computer that runs
the session, and nothing of it goes to the shared workspace. Where the sessions are of more than one
computer, each row names its computer. A node that is not a project by type, a paper for example, carries its
type after its name. Everything you open is kept as you leave it when you switch modes.

Where the pane is too narrow for the row the cursor is on, whatever the row is, all of it is written at the foot of the pane, in the
yellow of the cursor's row: the command that joins a workspace on the `Projects` row, for example, or why a place does not open. Three
rows are kept free there for it, so the tree stands still as you move; a longer one takes a few more from the end of the tree, and a
question the window asks takes its place until you answer.

The Sandbox holds every other session of every computer this window connects to, drawn as the
Sessions list draws them, with the same marks; when the
window lists sessions of more than one computer, the Sandbox opens onto one row for each
computer, as the Sessions list draws it, and a computer's sessions are under it, so two sessions
with the same name on two computers are told apart. A session there can say, after its name,
`suggested` and a project's name: a project points at the session's folder, by the same rule a
session uses to [find its own project](shared-workspace.md), and it is only a suggestion. It needs one thing that rule does not:
the session's folder must be in a `git` checkout, so a data folder outside any checkout gets no suggestion, even where a project
points at it. The hub gives
these for its own sessions, when the window reads the projects, and looks at each session's folder once: a repository or a remote
you add there later counts only after the hub's daemon has started again. `project not seen` means the session is
placed in a project that is not in the list the hub gave, one you can no longer see for example.

`Enter` on a session shows it, wherever it is listed, and the window stays in Projects mode; `f` shows
the session's files. A key of another mode leaves Projects mode for every session: one you went to in it comes back in the mode it
was in before.

#### Place a session in a project

Which project a session works for is yours to say; nothing places a session by itself. Put the cursor on the session
and press `Ctrl+Shift+p` (`Cmd+Shift+p` on macOS). The border of the pane says `placing` and the session's name, and the cursor goes to the project
the hub suggests for it, or to the project it is in. Move to the project you want and press the same key again: the session
is then listed under that project's `Chats`. On the `Sandbox` row the key takes the session out of its project. `Escape` lets the
session go and changes nothing, and so does leaving the mode; every other key works as usual meanwhile. The
session's own computer keeps its project, so it is the same after that computer's daemon restarts and in
every window.

A session of a computer whose daemon is older than this stays in the Sandbox, since that daemon cannot keep a project for it, and the
key says so. A project's [chat](@ref projects-chats) stays in its project.

#### [A project's chats](@id projects-chats)

A project's chat is a session of its own on your hub, an agent to talk to about the project, and only you see it. It needs no
repository and no worktree: the hub's daemon makes each chat a plain folder of its own in your home folder, under
`sot-projects`, that only you can open. A project can have as many chats as you start. They are not the project's Slack channel,
which the [Chat drawer](chat.md) shows. Where your hub is a Windows computer, no project's chat is made yet, because its
folder cannot yet be made yours alone there; the status line says so.

`Ctrl+Enter` (`Cmd+Enter` on macOS) on a project, or on any row inside one, goes to a chat of the project, and its agent has the
keys. On a chat's row it is that chat. On any other row it is the chat the window shows, when it is one of this project's on the hub, else the first
that runs there. Where none runs, the last one you used is opened again, and where the project has none, the window asks on one line whether to
start one: `Enter` starts it with Claude, `Ctrl+Enter` with Codex, and any other key cancels.

`Ctrl+n` (`Cmd+n` on macOS) on a project or any row inside one asks the same question for one more chat, whatever runs already. The new chat is named
as the project's first one, with `-2`, `-3` and so on after it.

The chat shows, with its agent holding the keys, once the hub has made it. What you type before
that goes nowhere, so nothing meant for the chat reaches the session you were in, and a second chat can be started only
after it; if you move the keys to another pane meanwhile, they
stay there.

`Ctrl+Shift+x` (`Cmd+Shift+x` on macOS), pressed twice on a chat's row, ends the chat, as it ends a session of any kind on its row in this mode. The first press
puts a line in the status that asks for the second; any other key cancels and takes that line away. A chat that has
ended stays under its project, marked `ended` with the day it was last used, with the cursor on it, and its folder stays as it is. Closing the last window
ends chats the same way, when it ends the hub's sessions. `Enter` on an ended chat opens it again. A Claude chat comes back in the conversation it had. A
Codex chat starts a new conversation, and `/resume` in it lists the earlier ones. The status line says which it was, and why where the
conversation is a new one. Claude Code deletes a conversation 30 days after its last use, unless `cleanupPeriodDays` in its settings says
longer; after that the chat opens in a new conversation. Opening a chat again has its agent run its session start, as every start does, and
Claude Code may first ask in the pane whether to resume a long conversation.

On an ended chat, `Ctrl+Shift+x` asks whether to delete it, and only `y` does. The chat's folder goes, with the files in it. What its
links to the project's places lead to stays, and so do the agent's own record of the conversation and every other chat. The folder goes to the system's
trash, or, on a computer that has none, to `sot-projects/.sot-trash` in your home folder, which nothing empties; the status line says
which. To bring a chat back, restore its folder from the trash, or move it from `.sot-trash` back into `sot-projects` under its own
name, without the number in front. It is then listed as ended again. A new chat can take a deleted one's name, and while it has it the
deleted one cannot be put back under that name.

The keys are the tree's own: `ArrowUp` and `ArrowDown` move by row, `ArrowRight` opens a row and,
on an open one, goes in, `ArrowLeft` closes an open row and otherwise goes to its parent, and
`Enter` on a row that is not a session does what `ArrowRight` does. `Shift+ArrowLeft` and
`Shift+ArrowRight` move the cursor to the previous and next project in the order the tree shows
them (your top-level projects, then, while `Others` is open, the rows under it) when it is on a
project or on a row inside one, from there to the project before or after that one; at
either end the cursor stays. The row of a session is the exception, a project's running chat under `Chats` among them: on it, and on the
`Projects` row, `Others` and the `Sandbox`, they switch session as everywhere. On an ended chat they go to the project before or after.

The keys that work on a file, `Ctrl+r` for example, belong to Files mode: pressed here,
the status line says so and which key goes there. On a [place](@ref projects-places) and the files under it, `Ctrl+d` and
`Ctrl+u` are refused, since a place is read-only here.

When no shared workspace is joined on the hub, the `Projects` row says so in the words of the
daemon, which name the command that joins one, and the tree holds only the Sandbox. The same
holds while the hub has not yet answered (the row says it is reading the hub), when the hub's
daemon is older than this mode, when the server refused the read, when `hosts.toml` names a
hub this window does not connect to (the row names it), and while the window's connection to the
hub is down (the row says the hub is not connected). If the window had read the tree before the
connection went down, the tree stays as it was last read and the row adds that it may be out of
date; the window reads the tree again as soon as the connection is back. The sessions and chats of a computer whose
connection is down, the hub or another, stay listed as that computer last told them, and what is open and the cursor stay as
they were; where the Sandbox has a row for the computer, the row says `[unreachable]`. Until it is back, an ended chat of it cannot be opened
again or deleted and no session of it can be placed: the status line says that the computer is not connected.

While the mode shows, the tree follows the hub by itself: when the hub's link to the workspace's server
goes down or comes back, when a change to the workspace reaches the hub, and when the hub joins a workspace, the
hub tells the window and the window reads the tree again, with no key pressed. While that link is down the
`Projects` row says that the tree may be out of date. If the server was already out of reach when the hub's
daemon started, projects that belong under `Others` can be listed at the top level until the link is up. The
window also reads the tree when you enter the mode, when the connection to the hub returns, when the keys leave the
overview (below), after a selection the page makes, and when a place you open turns out to be no longer listed or to have
another address by then. With a hub's daemon older than this, those are the only times. The mode only
reads the workspace; a session reads and changes it with the commands described in
[Shared workspace](shared-workspace.md).

#### [A project's goals and tasks](@id projects-goals)

`Goals and tasks`, first under an open project, opens onto the project's goals in the order the shared workspace keeps for them (those
without a place in it come last, and those of one place are as they were made), and each goal onto its tasks. The number it shows is that of the goals and of the tasks that belong to no goal, which are together under `No goal`, the first
row of the group. Of the tasks beneath one row the hub lists the unfinished first, in the order they were made, and then the
finished, the last changed first. Tasks made in one change are in order of title. The overview's page lists them in the same order.

A line through the title says that a goal is met or a task done. A task that was handed over and waits for someone's check says `ready` before its title. An open
goal or task has its title alone, and a dropped one is not listed. A title longer than 100 characters is cut; the overview's page has it whole.

The tree shows goals and tasks and changes none. You change them in the page beside it, or ask a session to
([Shared workspace](shared-workspace.md)). The page is told which goal or task the cursor is on, in its [address](#The-overview).

When a workspace holds more goals and tasks than the hub can send at once, it leaves out the finished ones, and the row says `finished ones left out`; when
that is not enough it sends none, and the row says `too many to list`. With a hub's daemon older than this there is no `Goals and tasks` row at all.

#### [A project's places](@id projects-places)

An open project lists the folders and repositories its members point at, in four groups, each with its count: `Code`, `Data`,
`Results` and `References`. A place is in the first group it fits: a repository in `Code`, anything else by the role it was given. Each
is shown by its address, and a repository of which a folder was named by that folder too.

`Ctrl+Enter` (`Cmd+Enter` on a Mac) on a place opens it in the project's chat, at the address you were shown (below): in the chat you are in, when it is one of the project's, else in the first that runs. Where none runs, the key opens the last ended one again or asks to start one, as on any row of the project. The hub makes a link in the
chat's folder: to the folder, or, for a repository, to a checkout of it that a session on the hub works in. The window then shows the chat, its
agent in the agent pane, and lists the place's files under its row, where the cursor and the keys stay. Walk the files with the
tree's keys; the preview shows the one the cursor is on. The chat's agent finds the same files in its own folder. `ArrowRight` on an
opened place lists it again, and on one not opened yet it says which key opens it. If you press another key or move the cursor before the hub has answered,
the window stays as it is, and the row says that the place is opened.

Any member of the workspace who may edit a place can point it at any folder of the hub's computer, and no list says which folders
are allowed. So only this key opens a place, and only after the window has shown you its whole address: check it. Where the
row shows the address whole, the key opens the place at once. Where the row is too narrow for it, the key shows the whole
address in a question at the foot of the pane, and `y` opens the place; any other key leaves it unopened, and the status line says so until
you open a place. If the address
was changed after your window read it, nothing is opened: the row shows the new address and says so, and the key opens that
one if you want it.

A place that does not open says why on its row:

| The row says | Meaning |
|--------------|---------|
| `does not open as files` | It is a web address, or another kind of pointer that is no folder or repository. |
| `opens on the hub <hub>, which is not connected` | The window has no connection to the hub's daemon now. |
| `opening` | The hub has been asked and has not answered. |
| `its address changed, so it was not opened; Ctrl+Enter opens the one shown now` | Someone changed the place's address after your window read it. A place that was open closes the same way. |
| `no chat yet; Ctrl+Enter starts one`, `no chat on the hub <hub> yet; ...` | The project has no chat for the place to open in. Where the hub runs Windows none can be started, so no place opens there. |
| `no chat runs; Ctrl+Enter opens the last one again` | The project's chats have all ended. Open one again, and then the place. |
| `no folder at this address on the hub <hub>; it may be gone or on another computer` | The hub's computer has no folder there that your account can reach: nothing, or a file. |
| `not a folder the hub <hub> can open` | The address names another computer, or is not written as the whole path of a folder: one that does not start at `/`, or ends with `/`, or holds a character that cannot be shown. |
| `no session on the hub <hub> works in a checkout of it` | A repository opens at the folder of a session that works in it; start one there. |
| `its folder did not answer on the hub <hub>; Ctrl+Enter tries again` | A folder on a network drive did not answer in time. |
| `something in the chat's folder is in the way: ...` | A file or folder of that name is where the link would go; it is kept. |
| `the hub's daemon is older than this window and opens no place` | Update the hub. Nothing was opened. |
| `no longer listed on the hub; reading it again` | The place was taken out of the project; the tree is read again. |
| `opened in a chat this window has not listed yet; Ctrl+Enter again` | The chat was just made; press the key again. |
| `could not be read: ...` | The place opened and its files could not be listed, in the daemon's words: `Permission denied`, for example, for a folder your account may not read. |
| `does not open here: ...` | A newer daemon's reason, as it sent it. |

An opened repository says `opened at` and the folder it opened, and an opened folder whose files are not listed says which key
lists them. An answer of the hub that it has joined no workspace, or that it refused,
is shown in its own words.

Limits: a place is read-only in the window. A file of it can be read and previewed, and a save, a new folder, a delete, an upload, an
image's pixel size, a Quarto render and a Pluto notebook are refused there, each saying that a place is read-only here and where the
file really is. The project's chat can edit it, as any program run in that folder can. A place opens only on the hub's computer and only in a chat of its project; when that chat ends, the place is closed. Its files
are listed when you open a row and not as they change. When the connection to the hub ends the places are closed, and opening one again
finds the link already made.

#### The overview

Beside the tree, the preview and the agent pane are replaced by one pane, titled `overview`, which shows
the Projects page that comes with Ship of Tools, in a web view of its own, and tells it where the
cursor is. It needs no setting: the window asks the hub for the page of the hub's own release, and your home page (`[home] page`,
[Configuration](../ref/config.md)) has no part in it. The page shows your projects as cards; a project opens to its goals, its tasks and
its sessions; and a drawer, the Queue, holds the questions of sessions that wait on you. In it you can change what the shared workspace lets you
change, go to a session, which the window then shows, and answer a session's question. When you go to a project in the page, the cursor of the
tree follows.

In the Queue, `q` in the page opens and shuts it, and the keys are on one question's card at a time. `Ctrl+ArrowDown` and `Ctrl+ArrowUp` go to
the next card and the one before. `Ctrl+ArrowRight` shows the card's decision page beside the Queue (below it in a narrow window), and
while one is shown the first two keys show the next card's instead; a card with none shuts it. `Ctrl+ArrowLeft` shuts the page, and with none
shown it gives the keys back to the tree. The answer is given on the card, not in the page: `Enter` on an option, or a reply typed in its box.
The mouse wheel scrolls the page. The keys stay on the card, after a click into the page too, so text you select in it is not copied.
`Escape` gives the keys back to the tree and leaves the Queue and the page as they are. [`Ctrl+q`](#the-queue) shows the same Queue by itself, over the
whole window and from any mode, and there `Escape` closes an open decision page first.

The page has the right to read and change the shared workspace the hub has joined and to answer any session's
question, as your home page has. The terminal of the agent pane is not resized and goes on running under it. On the row of the session you are in,
under its project's `Chats` or in the Sandbox, and on a place opened in that session and the files under it, the preview and the
agent pane show as usual; on every other row the overview
shows. The cursor goes to the session's row when you switch to the session or start typing into it, and stays where it is inside such a place.
The overview never comes up over a pane you are typing in: while the keys are in the agent pane, or in the preview when it was showing, those
panes stay, and the overview shows once the keys are back in the tree.

The page is told the row in the address's fragment, once the cursor has stopped, and moves inside itself without loading
again. The fragment is `#projects` on the `Projects` row, `#others` on `Others`, `#sandbox` on the `Sandbox`, a
computer's row and a session's row there, and `#project=<path>` on a project's row, on any of its seven rows and on a
goal, a task, a session, a place or a part under them, where
the path is the project's identifiers from the top level joined by `/`, each escaped as in a web address; `&open` follows
it when the project's row is open. On a goal's row `&goal=<id>` comes next and on a task's `&task=<id>`, with the goal's or the task's
own identifier, escaped in the same way; the page marks that goal or task and brings it into view. `&keys` follows last while the overview has the keys, and only then: when they go, the
page is told the same address without it at once, even where the page is hidden. `Ctrl+ArrowRight` from the tree, or a click into the page, gives the overview the keys, and
`Ctrl+ArrowLeft`, `Escape` or a click on the window gives them back; the window's own keys still act from inside the page, as they do for a page in the preview.
The page can keep the window's keys it has a use for: its title ends with the parts of it that have the keys, as in ` (keys: overview queue queue.page)`,
and while it does, the keys of those parts' actions are the page's and not the window's. The page of an older hub names the plain `Ctrl+Arrow` keys it
takes instead, as in ` (arrows: up down left right)`. In the overview `Escape` stays the window's. All keys of the page but a few can be [changed](../ref/keybindings.md#page-keys). A link in the page to another address opens in your
browser.

Where the window cannot show a web view (macOS, and Linux under Wayland), where the hub's daemon is older than the page or gives none, or after the view has ended, the preview and the agent pane show on every row, and the status line says why, once each time you enter
the mode. After the view has ended, as it does when you enter the mode while the hub is down, the overview is back when the hub's
daemon answers again or when you next enter the mode.

What you have typed in the page and not sent is still there when you leave the mode and come back. It is lost when the page has to be
loaded again: when the hub's daemon was started again, when the view has ended, and when you close the window. A reply typed in the
Queue is kept when the daemon was started again (below).

## [The Queue, from any pane](@id the-queue)

`Ctrl+q` (Ctrl on a Mac too) shows the questions that wait on you, wherever the keys are: in the navigation pane, the agent pane, the preview, the
editor, a drawer or a web page in the preview, in every mode. The first press shows those of the session you are in and says how many
wait in other sessions, a second press shows those of every session, and a third closes it; held down, the key acts once. With no session shown the first press shows every session's.

It is the Queue of [the overview](#The-overview), by itself, over the whole window: only the strip of sessions and the bottom line stay. The
status line, whose place is the navigation pane, is on the Queue's top border meanwhile. The agent's terminal and the Terminal drawer's shell are not
resized and go on running under it, and so does a run in the Julia drawer.

The cards stand side by side, as many as fit, row after row, the newest question first as you open it. A decision page puts them in one column at the left and has the rest of the window
(in a window too narrow for both it is below them); once it is shut they are in their rows again, with the card you were on in sight.

While the Queue is open the cards keep their order, and a question asked meanwhile comes last, so no card moves from under your hand. Where it is out of sight the head says
`1 new, at the end` until you have seen it; click those words to go there. Opened again, the Queue is newest first (in a window that shows no session it keeps the order it had). Cards still move up when one before them goes. After they have
moved by themselves, a press that answers, sends, dismisses or asks for a page does nothing for 0.7 seconds, and the card says `The cards just moved; press again.`

The keys go to the Queue, on one question's card at a time, along the rows:

| Key | What it does |
|-----|--------------|
| `Ctrl+ArrowDown` / `Ctrl+ArrowUp` | go to the next card / the one before |
| `Ctrl+ArrowRight` / `Ctrl+ArrowLeft` | open / shut the card's decision page |
| `ArrowUp` / `ArrowDown` / `PageUp` / `PageDown`, `Space` / `Shift+Space` | scroll the open decision page |
| `Enter`, or a reply typed on the card | send the answer the keys are on, or the reply |
| `Escape` | close the open decision page; with none open, close the Queue |
| `Ctrl+q` | the next view, then closed, also with a decision page open |

These are the default keys; all but `Enter` and `Escape` can be [changed](../ref/keybindings.md#page-keys). In a reply with words in it `Ctrl+ArrowRight` and
`Ctrl+ArrowLeft` move the caret by a word and do nothing to the page; in an empty one they open and shut it.

Closing it puts back what was there: the panes, the pane that had the keys, which has them again, an open drawer at the height it had, with what you
were doing in it; and in Projects mode the overview shows the cursor's row. What you typed in a reply and did not send is still there the next time you open it, also after the hub's daemon was started again. An answer
sent while the daemon was away says `Checking...` until it is known whether it arrived; 30 seconds after you sent it the card says `Not sure it arrived` if nothing is known, and you look in the
session's pane. Neither is ever sent again by itself. Where the daemon comes back on another port, as it can on a computer that several people share, both are lost and the card says nothing. Going to a session from its card closes the
Queue and shows that session, with the drawer you left it with. A key that opens a drawer or goes into Projects mode closes it too, and the keys go where that key puts
them: a drawer's key shows that drawer, one that was open at the height it had. A click on the strip or on the window's border does nothing. The Help drawer closes it as well, and `Escape` there gives the keys back to the pane that had them before the Queue.

The keys start on the answer the session recommends, or on the first one where it recommends none; a question whose answer cannot be undone starts
on its `I understand` box. `Tab` goes on to the next one. While a decision page is open `Space` scrolls it and answers nothing.
Only `Enter` with nothing held answers or sends a reply. `Space` presses the button the keys are on while no decision page is open, unless you gave `Space` to an action.
Held with `Shift`, `Ctrl` or another, `Enter` and `Space` do what you bound them to, or nothing.

When the Queue has just opened, when the card you were on has gone and the next one has the keys, or when its question has changed, `Enter`, `Space`, `d` and `Tab` do nothing
until you have pressed no key for one second, so a key you meant for something else answers no question; letters still go into a reply box, and a key held down never answers twice.
If the card you were typing a reply to goes, the next card says so, and those keys wait there until you press `Ctrl` with the up or down arrow or click; the `Escape` that closes a page does not end the wait;
where you gave both of those moves a letter, they wait for one second with no key pressed.

A decision page you are reading stays until you close it, also when its question stops waiting. A line at the foot of the page then says what became of the question: the
session is working and may ask it again, it asks something else now, it does not ask it any more, or the session is gone. The card beside it stays where it was and looks switched off:
its answers, its `I understand` box and the key that dismisses do nothing, what you type in its reply stays and is not sent, and the count leaves it out. When the same question is asked again, or a turn of
its session has ended with the question still standing, the line goes and the card answers. The page is loaded again only where the session has changed it or a file it shows, and it is then at the
heading you were reading, or at the same height where that heading is gone; a picture or a plain text file starts at its top. Once you close the page or go to another card, the card goes, or shows what its session
asks now. A question that you answer or dismiss closes its page at once.

An answer is for the question its card shows. Where the session has put another in its place in the seconds before you press, or asks none any more, nothing is sent: the card says so,
and shows the new question, or goes after six seconds. What a card says of an answer that was not sent stays until you do something on it. The same question asked again, also with another
recommendation or another decision page, is the same one: your answer goes in.

Where the daemon does not say within eight seconds whether a page was changed, the line at the foot says so: the card answers nothing until it does, or until you close the page.

What you type in a reply belongs to its question. Where the card goes before you sent it, the words are in the box again when the same question is back; another question that comes
after it has an empty box. Where the question on a card changes while no page of it is open, the words stay and the card says that it changed; they go too where the new one cannot be undone.

A picture or a plain text file shown as a decision page is not scrolled by the keys, nor is a page that forbids scripts in its own content policy, one that
scrolls a part of itself and not the whole page, or one saved in UTF-16; the mouse wheel scrolls them.

Limit: the hub reads the questions of the sessions on its own computer. A session of another computer has its question in the Queue only as that
computer's list tells it to a window connected to both, with no answer to give and no decision page: go to the session to answer. Where the window has no
messaging name for such a session, the first press shows every session's questions and the status line says that it runs on another computer.

Where the page cannot be shown (macOS, Linux under Wayland, a hub that is not connected or whose daemon is older than the page), `Ctrl+q`
opens nothing and the status line says why. While a question on the status line, a name being typed or the folder picker has the keys, it does nothing.

To close the window, press `Ctrl+Shift+q` ([What keeps running](../start/running.md)). Through 0.7 that was `Ctrl+q`: a
[keys file](../ref/keybindings.md) that still says `quit = "Primary+q"` closes the window with `Ctrl+q` as before on Windows and Linux, and leaves the
Queue without a key until you delete that line or give `queue.toggle` another chord.

## Switching, focus, and layout keys

Mode switches share the keymap with pane focus and layout. The relevant chords:

| Chord | Action |
|-------|--------|
| `f` / `m` / `s` / `h` / `p` | switch nav mode (nav focus only) |
| `Shift+ArrowLeft` / `Shift+ArrowRight` | cycle the active workspace; in Projects mode, on a project or a row inside one that is not a session's, go to the project before / after |
| `Ctrl+Alt+ArrowLeft` / `Ctrl+Alt+ArrowRight` | go to the first / last session of the shown session's computer |
| `Ctrl+ArrowLeft/Right/Up/Down` | move pane focus (4-way, spatial) |
| `Alt+=` | maximize the focused pane; `Escape` restores |
| `Ctrl+j` / `Ctrl+t` / `Ctrl+m` | show the REPL / Terminal / Monitor drawer, again for full height, again to hide it |
| `Ctrl+w` | show the [widgets](widgets.md#The-Widgets-drawer) of the shown session, again for every session's over the whole window, again to close them |
| `Ctrl+q` | show [the Queue](#the-queue): this session's questions, then every session's, then closed |
| `Ctrl+?` | show pane actions briefly; press again for the Help drawer |
| `F1` | open or close the Help drawer |

Because the mode keys are plain single characters, they are deliberately scoped to
navigation focus — the keymap matches them only when a nav pane is focused, so
typing `f` into the REPL or the editor inserts an `f`. The authoritative chord list
lives in [Keybindings](../ref/keybindings.md).
