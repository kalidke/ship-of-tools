# The Interface

Ship of Tools is three columns: navigation, preview and agent. The bottom
drawer, when open, sits under the navigation and preview columns; the agent
column always runs the full height. The columns are fixed in role; the drawer
swaps between four contents. Every pane is keyboard-driven and every chord is
rebindable; see [Keybindings](../ref/keybindings.md).

```@raw html
<DemoShot path="layout-labelled.png" caption="The default layout with the Julia drawer open." />
```

`Ctrl+j`, `Ctrl+t`, `Ctrl+m`, `Ctrl+k`, `Ctrl+w` and `F1` swap the REPL, Terminal,
Monitor, Chat, Widgets and Help into the drawer. Column order, widths and the drawer height come from the
[layout preset](../ref/config.md#layout); the portrait preset drops the agent
column.

A drawer's own key steps it through three states: pressed with the drawer closed, it opens at the preset's height;
pressed again, the drawer grows to the full height of the columns above it and hides them, and no other pane moves or
changes size: with the default layouts the navigation tree and the preview are hidden and the agent pane stays beside
the drawer, and with a layout that has no agent column everything is hidden. A layout that puts the agent column first
has no full height (it would cover the agent pane), and there the key goes from open to closed. Pressed a third time, the
drawer closes, and the next open is at the preset's height again. A layout whose column just left of the agent is
under 2 cells wide (a very narrow window, or a column set to about 1 percent) has no full height either: the second
press changes nothing, and the third closes the drawer. Another drawer's key swaps that drawer in and keeps
the height. [The Queue](modes.md#the-queue) covers the whole window, a drawer too, which is back as it was when the Queue closes. Help is always at the preset's height, over a full drawer too, and the full drawer is there when Help
closes. A full drawer is drawn only while the keys are in the drawer or in a pane it leaves visible: moving to a pane it
hides (Escape gives the navigation tree the keys) shows the drawer at the preset's height, and the next press of its
key makes it full again. A full drawer, and a maximized one, cover the navigation pane, so the status line, which lives there, is shown on the
drawer's top border instead, and on the Queue's while that covers the window, at the right of the title (a message answering a key you pressed is shown before the title, and the connection line gives way to the title); a message too long for the room is cut with `…`, and its end is lost once the
message's ten seconds are over (until then the drawer at its own height shows it whole). Only something that appears in
the preview brings the panes back, full height and maximize alike: opening a picture from the chat (at the press or
click, and again when the picture arrives), and `Ctrl+u`, whose first press in a covered Chat shows the preview it would
post and posts nothing. Copying, a refused post and other messages leave the drawer as it is. A layout with no preview
pane at all, which you chose, has nothing to uncover: the drawer keeps its height, `Ctrl+u` posts as it always did, and an
opened picture says `picture not shown: this layout has no preview pane`.

This page walks each pane in turn — what it is, what fills it, and the keys
that drive it — and links out to the guide behind it. For a first-session
walkthrough, see [Your first session](../start/tour.md).

```@raw html
<DemoLoop name="help" caption="The Help drawer (Ctrl+? twice): Tab widens the scope to all panes, typing zoom filters the actions, Down steps through them." />
```

## The panes

| Pane | Position | What it is | Deep dive |
|------|----------|------------|-----------|
| [Navigation](#The-Navigation-Pane) | left column | the mode tree — a collapsible outline whose root you switch with a hotkey | [Modes](modes.md) |
| [Preview](#The-Preview-Pane) | middle column | the selected entry, rendered | [Previews](previews.md) |
| [Agent](#The-Agent-Pane) | right column | the session's agent (Claude Code, Codex or a plain shell) | [Running several agents](agents.md) |
| [REPL](#The-REPL-Pane) | bottom drawer | the persistent Julia session, figures inline | [The REPL](repl.md) |

## The bottom drawer

The bottom drawer is shared by the REPL, the Terminal, the Monitor, Chat, the Widgets and Help, each with
its own global toggle. Pressing a second toggle swaps the content in place rather
than stacking:

| Drawer | Toggle | What it is |
|--------|--------|------------|
| [REPL](#The-REPL-Pane) | `Ctrl+j` | persistent Julia session; values, stdout, and figures stream back as structured frames |
| [Terminal](#The-Terminal-Drawer) | `Ctrl+t` | a local OS shell on the *frontend* machine — canonical use is SSHing out to backend hosts |
| [Monitor](#The-Monitor-Drawer) | `Ctrl+m` | CPU / GPU / RAM history across your configured hosts |
| [Help](#Help-drawer) | `F1`, or `Ctrl+?` twice | the focused pane's actions and their bindings, searchable |
| [Chat](chat.md) | `Ctrl+k` | the held messages of the selected row's Slack channel, newest at the bottom; no key typed there reaches the REPL |
| [Widgets](widgets.md#The-Widgets-drawer) | `Ctrl+w` | how the jobs of the session are going, each on a small card that opens over the whole window; again for every session's, in groups by project |

Each session keeps its own drawer: whether it is open, which content it shows and whether it stands at full height come back as you left them when you switch back to the session. Two things are the window's and no session's: Help, and what the Widgets show over the whole window (every session's cards, or one card in full), which a switch closes; a session left while the Widgets had the whole window comes back to its Widgets drawer. A session left at full height comes back at full height. If the keys were on a pane that full height covers (the navigation pane or the preview in the default layouts) and you stepped to the session yourself (the next and previous session keys, or Enter on it in the Sessions list) with no pane maximized, the keys go to the drawer; otherwise they stay where they are, and a drawer that arrives while the keys are on a covered pane shows at its own height, a session shown by a request other than your own step forgets its full height, and so does one you step to with a pane maximized. In a layout that has no full height the drawer comes back open. A session you have not visited yet starts with the drawer closed; the session the window opened on keeps the drawer the window opened with. The Terminal is one shell for the window, so two sessions that show it show the same shell. The drawer's configured height, maximize and the wide preview belong to the window, not to a session. The sessions' drawers are not kept across a window restart.

Drawer toggles are **global** — they fire even when another pane holds focus. The drawer keys take their chords from the panes: while one is held, `Ctrl+k` (like `Ctrl+j`, `Ctrl+t`, `Ctrl+m` and `Ctrl+w`) opens its drawer and does not reach the agent pane, the REPL or the Terminal. A shell and Claude Code delete the word before the cursor with `Ctrl+w`, which the window now takes; [Keybindings](../ref/keybindings.md#Configuration) says how to give the key back. `Ctrl+h`, the home page key, is taken from them the same way: a terminal reads it as a second Backspace, and the Backspace key still deletes. So is `Ctrl+p`, the key into [Projects mode](@ref projects-mode) and out of it: a shell reads it as the previous line, which the Up arrow gives too. So are `Ctrl+q`, the key of [the Queue](modes.md#the-queue), and `Ctrl+Shift+q`, which closes the window ([Keybindings](../ref/keybindings.md) says what a shell loses with them). A window chord acts once when pressed: holding it down does not repeat it and sends nothing to the program in the pane (the arrow, page and edit keys that move or scroll still repeat).

## Help drawer

**F1** opens the Help drawer for the pane you were using. Type to search, use
arrows to select an action, Tab to browse all panes, and Enter to open its manual.
Escape restores the previous drawer and focus. The Help view preserves its source
context while you read; switching away leaves Julia and terminal processes running.

## Focus and layout

| Action | Key |
|--------|-----|
| Move focus between the panes on screen (spatial; hidden panes are skipped) | `Ctrl+Arrow` |
| Navigate within the focused pane | plain `Arrow` |
| Maximize the focused pane | `Alt+=` |
| Wide-preview: hide the LLM column, hand its width to the preview | `Alt++` |
| Restore the layout, one layer per press (un-maximize, then exit wide-preview) | `Esc` (only while maximized or in wide-preview) |
| Switch to the next / previous session | `Shift+Arrow` |
| Switch to the first / last session of the shown session's computer, as the strip orders them | `Ctrl+Alt+ArrowLeft` / `Ctrl+Alt+ArrowRight` |
| Go into [Projects mode](@ref projects-mode) from any pane / out of it again | `Ctrl+p` |
| Show the questions that wait on you, [the Queue](modes.md#the-queue): this session's / every session's / closed | `Ctrl+q` / press again / press again |
| Close the decision page open in the Queue, or with none open the Queue | `Esc` |
| Close the window, asking whether to [keep the sessions running](../start/running.md) | `Ctrl+Shift+q` |
| Temporary pane actions / promote to Help drawer | `Ctrl+?` / press again |
| Open Help directly | `F1` |

`Alt+=` maximizes the focused pane, `Escape` restores.

Typing a sentence while the navigation or preview pane has the focus moves it to the agent pane: four typed characters
within one second, not all the same and not all bindings, are typed into the shown session, and the navigation pane is put back to the mode
it had before the first. In Projects mode, while the overview covers the agent pane, they go nowhere and the status line says so. The keys that act outside the window (run, download, upload, open, docs, execute, capture, copy) take
`Ctrl` chords, so the first keys of a burst only change what the window shows. Details are in [Keybindings](../ref/keybindings.md).

Plain arrows, `Ctrl+Arrow`, and `Shift+Arrow` are scoped so they do not
conflict: `Shift+Arrow` switches sessions, except in a text editor that has the keys,
where it extends the selection (from another pane it switches, and the open edit is there
when you come back), in Projects mode with the cursor on a project, where it goes to the
project before or after ([Modes](modes.md)), and in an image preview, where `Shift+Up` and
`Shift+Down` zoom. The authoritative, build-current chord list is in
[Keybindings](../ref/keybindings.md); when in doubt, `Ctrl+?` (or `F1`) is
the source of truth.

## The home base

The home base is a web page of your own that fills the whole window, with the native window one key away. You name it
with `[home] page` in `settings.toml` (the absolute path of the page on the computer that runs your sessions; see
[Configuration](../ref/config.md)). `Ctrl+h` (Control on a Mac too, since `Cmd+h` hides the application) shows the page; pressing
it again shows the native window as you left it, and the page comes back as it was left. Enter on one of your sessions in
the page shows that session in the native window. Closing the window while the page shows returns to the native window
first, then closes as it always does. Coming back to the window after another program had the keys (Alt+Tab) gives the
page the keys again, and a session you were looking at for less than ten seconds before you opened the page is not marked
read; the session shown when you come back is marked read after ten seconds, as after a switch. While the page shows, the
home key brings the native window back, even when the page has lost the keys, and on Linux also while a list the page
opened (a select box's) or a right click's menu is showing, which it closes. A session you ask what you are looking at is told that the preview is covered while the page shows.

Limits: while the page has the keys the window sees none of your keys, mouse or wheel, so a session's command that picks
the window you used last may pick another window. On Windows the window's last picture shows for a moment (30 to 50 ms, measured once with a Windows web view at scale 2)
before the native window is drawn again. A session on another computer than the one the window shows is refused when you
choose it in the page: the computer that holds it names its daemon in the refusal. On Linux the page is shown by the helper `sot-webview`, which stands beside `sot` and needs `libwebkit2gtk-4.1-0`, and only in an X11 window (under Wayland, or with the helper or its library missing, the key opens the page in the browser and the status line says why). Of the documents in your page's folder only the page you named has the shared-workspace and reply rights; any other that it links to is
shown sandboxed, so it has neither, and it loses `localStorage`, `sessionStorage`, cookies and workers (it can still
`fetch`, download, open a tab and submit a form; see [Previews](previews.md)). The rights follow the page you named
whatever markup it takes in, so that page must not insert another document's HTML into itself. A link in the page to another address opens in your
browser. A change to your key bindings reaches the page only when its view is built again, after the window restarts or
the page's view ends.

With no page set, `Ctrl+h` says how to set one, and while the computer that holds the page is not connected, it says so and opens nothing.

In Projects mode the home key does the same to the [overview](modes.md#The-overview) as to a page in the preview: it hides before the home base shows.

## The Navigation Pane

*Left column.* The navigation pane is the **mode tree** — a single collapsible
outline (a parent context, the current level, and its children, shown through
indentation and disclosure carets) that you walk with the arrow keys. It is the
pane you steer from; the [Preview pane](#The-Preview-Pane) reflects whatever node the
cursor is on.

```@raw html
<DemoShot name="nav-files" caption="Files mode with src/DemoProject.jl selected; its source in the preview." />
```

### What fills it

A **mode** is a switchable root for this tree. A hotkey swaps which tree fills the
columns, and **cursor position is preserved per mode**, so jumping between modes
and back lands you where you left each one. The modes bound today:

| Key | Mode | Roots the tree at |
|-----|------|-------------------|
| `f` | Files | the project filesystem |
| `m` | Modules | modules and their definitions (types, functions, macros and submodules), read-only, from `JuliaSyntax.jl` |
| `s` | Sessions | the workspaces this backend is hosting |
| `h` | Hosts | the remote hosts you can target |
| `p` | Projects | the shared workspace's projects as a tree, each with its [goals and tasks](@ref projects-goals), its [chats](@ref projects-chats) and your other sessions in it, and its [places](@ref projects-places), then a Sandbox of every other session |

The mode keys are plain single characters, so they are **scoped to navigation
focus**: typing `f` into the REPL or a prompt inserts an `f`, it does not switch
modes. Details of each built-in mode are on the [Modes](modes.md) page.

Above the tree is the status line, which starts with `status:` and says what a key did or how the window is connected. It has two
rows whatever it says, so the tree does not move for it. A longer message ends its second row with `…` and is written whole at the
foot of the pane for as long as it shows, over the last rows of the tree; no other row moves, unless the one your cursor is on would be
covered. (A very long one, such as a failed render's, takes at most half of the tree's rows and says how many lines it leaves out.) In
Projects mode the foot also shows the cursor's row whole where the pane cuts it ([Modes](@ref projects-mode)).

### Driving it

| Action | Key |
|--------|-----|
| Move up/down the tree | `↑` / `↓` |
| Descend into the cursored node | `→` |
| Back up a level | `←` |
| Switch nav mode | `f` / `m` / `s` / `h` / `p` |
| Focus this pane from elsewhere | `Ctrl+Arrow` (spatial) |
| Copy the cursored file's path to the clipboard | `Ctrl+c` |

### The lines around the tree

- **`status:`** above the tree usually reads `connected · <host>:<workspace> · rev N`:
  the connection, the active workspace, and the last revision of backend state
  the window has received. An action such as a pin replaces it with a short
  message (`pinned · <path>`). Such a message stays at least 10 seconds,
  whatever the connection line does meanwhile, unless a newer message replaces
  it; then the connection line comes back. A link that drops meanwhile shows as
  `disconnected · <reason> · <message>`. While the link to the computer of the
  shown row is down, the line reads `disconnected · <reason>`, never
  `connected`, until that computer connects again; a message written while the
  link is already down shows alone for its 10 seconds, and then the line reads
  `disconnected · <reason>` again. The line stays at the top of
  the pane while a long tree scrolls beneath it.
- **`annotation:`** below the tree is the [concept annotation](concept-layer.md)
  status of the cursored entry: `present`, `(none)` when no annotation file
  exists for it, `loading`, or `(no target for this row)` for rows such as
  sessions that cannot carry one.
- **`key:`** shows the last key the window received, which helps when a
  binding does not do what you expect. A key held with Ctrl, Alt, Shift or
  Super shows as the chord, as the key lists write it (`Ctrl+=`,
  `Shift+Left`). A key you type shows as `<typed>`.
- In Sessions mode, a tag in brackets after a session's name is the state of
  its supervised process: `[starting]`, `[ready]`, `[ending]`, `[stopped]` (no
  process has run for it yet), `[terminal]` (it ended and will not restart),
  `[unreachable]` (the backend could not query it), or `[queued]` (the backend
  has just started and the row waits its turn: the backend starts its sessions
  a few seconds apart). A Codex session can also show `[not woken by mail]`.
  On Windows this means the daemon lacks a current conversation ID. Send a prompt there.
  On Linux and macOS the session started without the hooks and has named no conversation.
  See [Messaging](messaging.md). A Codex session can show `[mail waits]` instead: its
  last turn was interrupted, and Codex holds a request to read mail until the
  session's next turn has ended, so type a prompt in that session. The tag goes
  when a prompt is sent there. A Claude Code session at rest shows the same `[mail waits]`
  when its unread mail has had no wake typed for two minutes, whatever refused it (text
  unsent in its input box, a dialog, a screen the daemon cannot read): `sotd status` says
  which and what to do, and the tag goes when the wake is typed, the mail is read or a turn starts. The row is colored by the
  agent's [work state](../concepts/work-state.md) and ends with the reason the
  agent last reported. A computer's own row in the Sessions list can show
  `[no hub link]`: that computer's daemon holds no link to the hub, so mail
  from the hub does not reach its sessions; run `sotd status` on that computer for
  since when. See [Messaging](messaging.md).
- The bottom border of the window shows the frontend (`fe`) and backend (`be`)
  versions.

The five navigation modes above are built into the frontend and backend.
[ADR 0051](https://github.com/kalidke/ship-of-tools/blob/main/docs/history/adr/0051-mods.md#the-mod)
specifies future view extensions as mods with `tree_children` and the
three-argument `preview`, shown in a generic Mods navigation mode. The mod system
is not built. See [The Dispatch ABI](../extend/abi.md) for the current extension
surface.


## The Preview Pane

*Middle column.* The preview pane renders whatever the [Navigation pane](#The-Navigation-Pane)
cursor is on, at the fidelity appropriate to its type — markdown rendered, PNGs
and SVGs shown, `.jl` syntax-highlighted, PDFs paged, video as a poster frame.

```@raw html
<DemoShot name="preview-math" caption="A markdown note with typeset math and a table of each leg's bearing." />
```

### What fills it

The backend first asks the Julia kernel: a `FileType` plugin claims the path
with `matches` and returns a `PreviewPayload` from `preview`. When no plugin
claims it, the backend reads the file itself; that is how raster images and
plain text are served. The payload's `mime` tells the frontend which renderer to
use; the bytes are opaque to Rust, so adding a format is a **Julia-only** change. A sampling of the built-ins:

| Kind | Rendered as |
|------|-------------|
| `.jl` | syntax-highlighted source (tokenized kernel-side, no client re-parsing) |
| `.md` | rendered markdown, with its formulas typeset, in table cells too; one that cannot be drawn shows its LaTeX |
| `.json` / `.toml` / `.txt` | plain text (JSON/TOML pretty-print / colour planned) |
| `.svg` | its picture, fitted to the pane; zoom and pan as on a PNG (zoom past fit enlarges the picture's pixels, it is not drawn again); its text (a summary line for a file over 512 KiB) shows until the picture is drawn, and a file that will not draw (too large, too slow, or not valid SVG) stays as text, with the reason on the status line and in a box over the pane; no crop, scale bar, caption or drawing |
| `.pdf` | one rasterized page; with the preview focused (`Ctrl+Right`) `n` / `p` turn pages |
| video (`.mp4`, `.webm`, …) | a poster frame; `Ctrl+o` opens playback in the browser |

The full table — every built-in type and its MIME — is on the
[Previews](previews.md) page.

### Beyond static rendering

- **Pin a file.** `Shift+p` keeps a file in the preview pane while you browse
  elsewhere in the tree; `Shift+p` again unpins it and the cursor returns to it. A
  pinned preview still updates as the file changes on disk.

```@raw html
<DemoLoop name="pin" caption="Pressing Shift+p pins the preview to src/DemoProject.jl while the cursor moves on; pressing Shift+p again unpins it; the cursor returns to the pinned file, and the preview then follows the cursor." />
```

- **HTML shows live, and `Ctrl+o` opens it in the browser.** An `.html` file shows as the
  live page where the window can show web pages (see [Previews](previews.md)). Pluto
  notebooks and Quarto documents pop out to the OS browser through the backend connection,
  local or remote, rather than rendering in-pane; the source still previews as text.
  Same policy as video.
- **Capture a region for the LLM.** On a raster image you can crop a zoomed region
  and hand it straight to the agent — "what's the artifact here?". The crop
  is taken from the source image on the backend, so the agent sees exactly what
  you do.
- **No silent blanks.** When a PDF page or a video poster cannot be made, the
  plugin returns a `text/markdown` note explaining why instead of an empty
  pane.

## The Agent Pane

*Right column.* The agent pane holds the session's agent: Claude Code, Codex or
a plain shell. Its title bar reads `llm`. You describe what you want; the agent
reads code, writes code, and runs code in the [REPL](#The-REPL-Pane) to get
there. See [Agent sessions](orchestrator.md).

### What fills it

Each session runs Claude Code, Codex or a plain shell. A session belongs to a
workspace on the **backend daemon**, so it sits alongside project state and
**survives a frontend restart**.

A Claude Code session in a row runs Claude Code's classic renderer on the main
screen (its row starts it with `CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN=1`), so the
window's own scroll and selection of the agent pane work; this wins over a
`tui` setting, so the fullscreen renderer cannot be chosen in a row.

Several sessions run concurrently — one per workspace/session, across machines — coordinated over the
[inter-agent communication system](messaging.md). You start and switch them
from [Sessions mode](#The-Navigation-Pane) (`s`); cycle the active workspace with
`Shift+Arrow`. What is still deferred is a dedicated in-UI **Agents mode** (a
tasks → timeline → step-detail view).

### How it acts

- **Its own tools, plus a few skills.** The agent brings its own tools and
  context management. The installer adds skills that let it run code in the
  workspace REPL (`sot-fe repl`), show a file in your preview pane
  (`show-result`) and message other sessions, and hooks that report its work
  state. See [How agents use the REPL](@ref agents-repl).
- **Permissions come from the agent CLI.** Sessions launch Claude Code with
  `--permission-mode auto` and Codex with
  `--dangerously-bypass-approvals-and-sandbox --dangerously-bypass-hook-trust`;
  Ship of Tools adds no
  permission layer of its own. See [Agent sessions](orchestrator.md#Permission-mode).
- **Its copies reach your clipboard.** `/copy` in Claude Code, or any program in the session that copies through
  the terminal (OSC 52), puts the text on the clipboard of the computer whose window shows the session, on every
  system, whichever computer the session runs on. The status line says how many characters were copied. Only the
  session on screen copies; what a session asked while you were viewing another is dropped. A copy of more than about
  768 KB of text is dropped whole, and a program cannot read your clipboard this way. A session you ask to copy
  something for you puts it there itself this way, when it runs on Linux or macOS.

### Hand it a file, or a crop of an image

In Files mode, `Ctrl+c` copies the selected file's path to the clipboard for
pasting into the agent's prompt.

```@raw html
<DemoLoop name="copy" caption="Pressing Ctrl+c in Files mode copies the selected file's path; Ctrl+v pastes it into the Claude Code session in the agent pane; asked what the script does, it answers in one sentence." />
```

With the preview focused (`Ctrl+Right`), `Ctrl+Shift+a` on a zoomed image crops the
visible region instead and drops a
ready-to-send line into the agent pane's input, naming the source file, the
region, and the crop saved under `.sot/captures/`.

```@raw html
<DemoLoop name="crop" caption="With the preview focused, pressing Ctrl+Shift+a on a zoomed figure sends the visible region to the Claude Code session in the agent pane; asked which leg in it is the shortest, the agent reads the answer off the crop." />
```

## The REPL Pane

*Bottom drawer — `Ctrl+j`.* The REPL pane is a **persistent Julia session**
available throughout a session: the same bindings, the same loaded packages — but
its output is structured, and the figures it produces render **inline in the
native window** rather than as terminal text. It shares the bottom drawer slot
with the [Terminal](#The-Terminal-Drawer) and [Monitor](#The-Monitor-Drawer).

This page covers the pane itself — what fills it, its keys, how to drive it.
For the frame schema, dispatch semantics, and figure-rendering mechanics in
depth, see [The REPL](repl.md).

```@raw html
<DemoShot name="repl-figure" caption="The Julia drawer after running scripts/route.jl: the printed output and the figure inline." />
```

### What fills it

A Julia process **supervised by the backend daemon**, distinct from the kernel
that does project introspection. They are separate on purpose: the kernel owns
the file-type dispatch table, previews, project scans, and the file content hash;
the REPL owns your
interactive state. Because they are different processes, **killing the REPL does
not kill the kernel** — you can restart your interactive session to clear state or
recover from a wedged computation without losing the project view.

### Driving it

Two ways to drive it, without retyping:

- **Run a `.jl` file** from Files mode — `Ctrl+Shift+r` `include`s it into the current
  session; `Ctrl+r` first restarts the REPL in the session's own project, then runs it.
- **Type at the prompt** — `Enter` submits, `Shift+Enter` inserts a newline.

Per-line and per-block dispatch (the line at the cursor, or the surrounding
top-level form) are **planned**, not yet built.

A long-running evaluation runs on its own task, so you can interrupt it mid-eval
whenever it yields (`sleep`, I/O that waits, `yield()`) — a real `InterruptException`,
the same as `Ctrl-C` in the stock REPL. One that never yields but allocates or calls (a `sin` loop)
is stopped by the one interrupt signal the daemon sends, as in the stock REPL; code with no
safepoint (an integer loop) ignores it, and a second `Ctrl+c` forces it, which can crash or hang the REPL inside C
code, compiling or garbage collection, and under heavy CPU load may not stop it (`Ctrl+r` on a `.jl` file restarts the REPL
and ends it).

### Structured output

Instead of one undifferentiated text stream, the display shim emits **typed
frames** — `stdout`, `stderr`, `value`, `image`, `error`, and a terminal `done` —
so the frontend renders each correctly: `stdout`/`stderr` stream as bytes arrive,
errors carry a structured stacktrace with `file:line` links, and a showable value
(a CairoMakie `Figure`, a `Plots.Plot`, anything with `show(io, MIME"image/png")`)
becomes an `image` frame **drawn inline through the preview layer** — never a
degraded terminal-graphics protocol.

## The Terminal Drawer

*Bottom drawer — `Ctrl+t`.* The Terminal is a **local OS shell on the frontend
machine**. Its canonical use is SSHing outward to backend hosts, and because it is
local — **not** proxied through the daemon — it works even when the backend is
unreachable. It shares the bottom drawer slot with the [REPL](#The-REPL-Pane) (`Ctrl+j`)
and the [Monitor](#The-Monitor-Drawer) (`Ctrl+m`): each key steps its own content from open to full
height to closed, and pressing another swaps it in place.

`Ctrl+t` opens the Terminal drawer, a shell on the computer the window runs on. The shell starts in the project folder of
the session the window shows at that moment. If that session runs on another computer, if its folder is not there, or if no
session is shown yet, as where the drawer opens with the window, the shell starts in your home folder. There is one shell for the whole window: it does not follow you to
another session, so after a switch the drawer shows the same shell in the same folder, and you `cd` to go elsewhere.

When the shell ends (`exit`, or `Ctrl+d` at its prompt), the drawer keeps its last screen and the status line says that
the shell has ended, so you can still read what the last command printed. What you type then goes nowhere, and the
status line says so again. For a new shell, close the drawer and open it again with `Ctrl+t` (the table below says what
each press does): the last screen goes and a new shell starts, in the folder of the session you are on then. One shell
serves every session in the window, so a switch to another session and back shows the same last screen, and opening the drawer in the other session
starts the new shell for both. A shell that is still running is the same one each time you open the drawer.

| Key | Drawer closed | Showing this content | Showing this content, full height | Showing other content |
|-----|---------------|----------------------|-----------------------------------|-----------------------|
| `Ctrl+t` | → Terminal | → full height | → closed | → Terminal, at the same height |
| `Ctrl+j` | → REPL | → full height | → closed | → REPL, at the same height |

### Scrollback

Plain `PgUp`/`PgDn` page the drawer's scrollback ring (a one-third-pane step,
the same convention as the LLM pane) — so a `claude` session running here
scrolls exactly like one in the LLM pane. Typing snaps back to the live tail; a change
of the pane's size or of the text size does not, so the line you are reading stays, in both.
The ring moves a row at a time over `[display] smooth_scroll_ms` (a one-row step
at once, `0` for every move at once). Two escape hatches keep full-screen apps working:

- Apps on the **alternate screen** (`vim`, `less`) page themselves — they
  receive the raw key automatically.
- `Shift+PgUp`/`Shift+PgDn` forwards a plain `PgUp`/`PgDn` to a
  primary-screen app that wants the key itself.

The mouse wheel scrolls the same ring, or is forwarded as SGR mouse events
when the running app has enabled mouse tracking (`vim`, `htop`). A program on the
alternate screen is moved at once, and the wheel never eases while an app tracks the mouse: it is forwarded to the app.
A scroll down that reaches the live tail ends on it, whatever the shell printed meanwhile.

## The Monitor Drawer

*Bottom drawer — `Ctrl+m`.* The Monitor shows **CPU / GPU / RAM history across all
your hosts at once** — small-multiples, one compact panel per host (a multi-GPU
box shows each GPU as its own trace). It shares the bottom drawer slot with the
[REPL](#The-REPL-Pane) (`Ctrl+j`) and the [Terminal](#The-Terminal-Drawer) (`Ctrl+t`); its key is
global, so it works even when another pane has focus.


### How it gets the data

The declared **hub** is the aggregator: it alone runs the `[monitor]` roster, and
the drawer subscribes to the hub regardless of which host you're navigating —
"see all servers at once" is solved at the data layer, on the one daemon that's
the monitoring authority. For each host in the roster the hub runs a small
sampler:

- **its own host** locally, on Linux only (a macOS or Windows daemon does not
  sample its own host); **remote hosts** as `ssh <alias> bash -s`, with the
  script fed over stdin — **zero footprint**, no daemon, nothing written to the
  remote's disk.
- CPU% from `/proc/stat`, RAM% from `/proc/meminfo`, GPU from `nvidia-smi`. All
  world-readable, so **no sudo and no privileges** are needed. The sampler starts
  one `nvidia-smi` and keeps it running, writing every GPU once a second, so a GPU
  that nothing else holds open is not started and stopped again at each sample.
  While the hub samples a host, that `nvidia-smi` holds the host's GPUs open, as
  persistence mode does, so a GPU reset or a driver unload there can find the GPU
  in use.

A daemon that is **not** the hub samples only the host it runs on (on Linux) — it never ssh's
anywhere, so a wrong or unreachable alias on some other box can't wedge it.
Dialling a non-hub daemon directly shows that daemon's own single panel, not the
fleet; to see the fleet, dial the hub.

Sampling is **always on** for the life of the daemon, so the drawer shows real
history the moment it opens rather than starting from a blank axis; what
`monitor.subscribe` gates is per-connection *delivery* of ticks, not collection.
(ADR 0020 originally specified reactive spawn-on-subscribe; the implementation
went the other way and the ADR carries a note.) The hub keeps an in-memory
tiered ring buffer per host, so the time axis can rescale to wider windows
without a round-trip. Restarting the hub restarts that history.

Which hosts appear comes from the `[monitor]` section of
`~/.config/sot/hosts.toml` (or the file `$SOT_HOSTS` names); see
[Configuration Files](../ref/config.md). With no `[monitor]` section, or on a
non-hub daemon, only that daemon's own host is sampled (on Linux); the `[host.*]` entries are
frontend connection targets and are not monitored implicitly.

**The list binds when the daemon starts.** Editing `hosts.toml` while the hub is
running changes nothing until it restarts — there is no reload and no file watch.
If the drawer is missing a host you just added, restart the hub.

### On-philosophy rendering

Traces are drawn as **real SVG**, rasterized by `resvg` into a wgpu quad (the one SVG
the window draws in its own process, since it composes it; typeset math is drawn by the
window's helper process, as any SVG it receives is) — not braille/cell plotting, which is the same
class of degraded hack the project rejects for images. A host whose SSH or sampler
dies renders an explicit **gap**, never a silent flatline or a quiet fallback to
"looks fine."
