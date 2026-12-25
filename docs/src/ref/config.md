# Configuration Files

Five TOML files, each with one reader but `settings.toml`, which has
two: `settings.toml` (layout + terminal, read by the frontend, first
file found wins; the daemon reads its `[trust]` table too, see
[Install](../start/install.md)), `hosts.toml` (the declared topology —
hub, daemon and frontend hosts, monitor targets — read ONLY by
`sot_topology`/`sotd topology`; the frontend reads no config
file for hosts at all, see below), `keybindings.toml` (chords, read by
the frontend, same discovery), and the project chat's `chat.toml` and
`chat-secrets.toml` (read by the hub's daemon). Keybindings have their own
page — [Keybindings](keybindings.md) — so this page covers the other four.

`settings.toml` and `keybindings.toml` share one discovery pattern: the
frontend reads the first file it finds among an env-var path, a `.sot/` file
found by walking up from the frontend's working directory, and a per-user
file, and never reads the others; built-in defaults fill anything the file
leaves out. Missing or
out-of-range values fall back to the default rather than crashing the
chrome. `hosts.toml` has its own, simpler search order — see below.

## `settings.toml`

Frontend settings.

### [Discovery order](@id settings-discovery-order)

1. `$SOT_SETTINGS` — explicit path override.
2. `.sot/settings.toml`, found by walking upward from the frontend's working
   directory (not the session's project).
3. `settings.toml` in the per-user config folder: `$XDG_CONFIG_HOME/sot`, else `$HOME/.config/sot` on Linux and
   macOS, `%LOCALAPPDATA%\sot\config` on Windows (the folder the daemon reads too; the window ignores its
   `[trust]` table). This is the place for a person's own settings.
4. Built-in defaults.

`keybindings.toml` is found the same way, by its own variable `$SOT_KEYBINDINGS`.

A file kept in an old place is no longer read, with no message: one under `$HOME/.config/sot` while
`XDG_CONFIG_HOME` is set, one in a clone's `.sot/` on a Windows computer that starts the window outside that clone,
and one under `~/.config/sot` on a Windows window that had `HOME` set. Move it to the config folder, or set
`$SOT_SETTINGS` (`$SOT_KEYBINDINGS`) to its path.

The daemon reads the same file with a strict TOML parser, which refuses a value the window accepts, such as an
unquoted `[chat] name`; the daemon then records no folder trust (open item `SETTINGS-PARSERS-DISAGREE` in
`docs/defects.md`). Write every value as valid TOML.

Any value that is missing or out of range silently falls back to its default —
the chrome never crashes on a malformed settings file.

### [`[layout]`](@id layout)

Layout is **preset-based**, keyed by the primary monitor's aspect ratio — there
is no in-session reflow. The top-level `[layout]` table selects the active
preset; three sub-tables define the presets.

| Key | Type | Values | Default | Meaning |
|-----|------|--------|---------|---------|
| `preset` | string | `auto` · `ultrawide` · `laptop` · `portrait` | `auto` | Which preset to use. `auto` resolves by the primary monitor's aspect ratio at startup (`> 1.9` → ultrawide, `1.5–1.9` → laptop, `< 1.5` → portrait); the other three lock to that preset regardless of aspect. |

#### `[layout.ultrawide]` / `[layout.laptop]` / `[layout.portrait]`

One sub-table per aspect bucket, each defining its columns, their widths, and the
shared bottom drawer.

| Key | Type | Default (ultrawide) | Meaning |
|-----|------|---------------------|---------|
| `columns` | comma-list of slot names (`nav` · `preview` · `llm` · `repl`) | `nav,preview,llm` | Named column slots, left to right. |
| `widths` | comma-list of fractions | `0.167,0.333,0.5` | Fractional column widths, one per column; renormalized to sum to 1.0 on parse. A count that differs from `columns` warns and gives the columns an equal split. |
| `drawer` | slot name or `none` | `repl` | Slot rendered in the shared bottom drawer when toggled open. |
| `drawer_height` | fraction `[0.10, 0.80]` | `0.35` | Drawer height as a fraction of window height when open; clamped to range. |

Laptop defaults to `0.18,0.32,0.50` widths with a `0.40` drawer; portrait drops
the `llm` column (`nav,preview` at `0.30,0.70`, `0.40` drawer). Unknown keys and
out-of-range values warn and fall back to the default.

### Other sections

| Section / key | Type | Default | Meaning |
|---------------|------|---------|---------|
| `[terminal] shell` | string | *(auto)* | Shell the Terminal drawer spawns. Unset resolves per platform: `$SHELL`, then `/bin/bash`, `/bin/sh` on Unix; `pwsh.exe`, `powershell.exe`, `cmd.exe` on Windows. |
| `[downloads] dir` | path | *(OS download dir)* | Local directory `Ctrl+Shift+d` (download) writes to. Empty means the OS download directory. |
| `[chat] name` | string | *(unset)* | The author a chat post carries beside the app's name, only when the computer that runs your sessions runs an older Ship of Tools, which posts as your Slack app. A newer one posts as your own Slack account: nothing asks for this name and nothing uses it. Unset or blank, with an older one, the first `Enter` in the Chat drawer asks for it and saves it to the settings file the window loaded (the per-user file when it loaded none, made if missing), and the window uses it at once; a hand edit of the file is read at the next window start. The prompt refuses a name that is longer than 160 bytes, holds a control character, a double quote or a backslash. |
| `[home] page` | path | *(unset)* | The absolute path, on the computer that runs your sessions, of your home page: the page `home.toggle` shows, and the one page `sot-fe docs <session> <page> --shared` may open with the right to the shared-workspace verbs, spelled as that command sends it. Any other page given `--shared` is not opened, and the window says to set this. A relative path is ignored with a warning in the window's log. The verbs read and change the shared workspace this computer's daemon has joined with `sotd shared join`, and answer `not_joined` before that. |
| `[sessions] new_session_root` | path | *(fallback chain)* | Backend-host directory the new-session picker starts browsing from. Unset falls back to `$SOT_PROJECTS_ROOT`, `$SOT_REMOTE_HOME`, the daemon's default root, then `$HOME`. |

### `[gpu]`

| Key | Type | Values | Default | Meaning |
|-----|------|--------|---------|---------|
| `power_preference` | string | `low` · `high` | `low` | Which adapter to request from wgpu. `low` prefers the integrated GPU; `high` prefers the discrete one. wgpu's own spellings (`low_power`, `high_performance`) and `integrated`/`discrete` are accepted; case is ignored. |

The frontend renders glyph quads and image blits — a 2D workload an integrated
GPU handles comfortably — so it asks for the **low-power adapter by default**. On
a hybrid-graphics laptop, requesting the discrete GPU keeps it awake for the
entire session (measured ~11 W on an otherwise idle RTX 4070): an active surface
prevents the dGPU from power-gating. Set `high` if you are on a desktop with a
real GPU, or if the integrated adapter renders incorrectly.

On single-adapter machines the key is a **no-op** — with only an integrated GPU
present, `high` already resolves to it.

> **Takes effect on the next frontend start.** The preference binds once, when
> the adapter and surface are created at startup, so editing this key mid-session
> changes nothing until the frontend restarts.

### `[display]`

| Key | Type | Default | Meaning |
|-----|------|---------|---------|
| `fullscreen_vsync_pin` | bool | `false` | While fullscreen, keep requesting a redraw every vsync instead of falling back to the on-demand idle tick. |
| `smooth_scroll_ms` | integer, 0 to 1000 | `150` | How long a person's scroll in the preview, the Chat drawer, the agent pane, the Terminal drawer and the REPL drawer takes to arrive, easing out; the two terminals and the REPL move a row at a time. `0` moves at once. A value outside the range is ignored with a warning. |

In borderless fullscreen, DWM composition disengages and the panel's refresh
follows the frontend's present cadence directly. The efficient on-demand idle
path presents ~1 frame/sec, which drives a VRR/adaptive-sync OLED panel into
the 1–10 Hz band where low-framerate compensation makes brightness pump
visibly. With the pin on, fullscreen instead requests a redraw every vsync so
the panel stays pinned at its native refresh; this costs continuous GPU while
fullscreen.

There is no VRR/adaptive-sync detection API worth trusting, so this is a
setting rather than a heuristic, and it defaults to `false`: most panels are
fixed-refresh and the pin only burns power for no visible benefit — measured
25.5 points of one core and 8.5 points of iGPU 3D continuously at idle in
fullscreen (measured on one laptop). Set `true` on a VRR/adaptive-sync OLED
panel that pumps brightness in borderless fullscreen.

### Example

```toml
[layout]
preset = "auto"   # auto | ultrawide | laptop | portrait

[layout.ultrawide]              # primary monitor aspect > 1.9
columns       = "nav,preview,llm"
widths        = "0.167,0.333,0.5"
drawer        = "repl"
drawer_height = "0.35"

[gpu]
power_preference = "low"        # low (integrated, default) | high (discrete)

[display]
fullscreen_vsync_pin = false    # default false | true on a VRR/OLED panel
smooth_scroll_ms = 150          # how long a scroll takes to arrive; 0 moves at once

[chat]
name = "Ada"                    # the author a chat post carries from an older Ship of Tools; quote it

[home]
page = "/home/ada/home/index.html"   # the one page that may be opened with --shared (absolute)
```

## `hosts.toml`

The declared topology: which host is the relay hub, which hosts run a
daemon, which run a frontend, and which hosts a `Ctrl+m` monitor drawer
samples. `sot_topology` (Rust) is the **one parser** for this
file — the daemon's `sotd topology plan|status|sync|relay-endpoint` CLI is
the one way anything reads it. Neither the frontend nor the PowerShell
launcher parses `hosts.toml` itself any more: the launcher runs
`sotd topology plan --self <host>` and renders its plain-line output into
`--dial <host>=<endpoint>` flags for the frontend (each a link the
frontend starts itself over one ssh login, or a local socket/pipe);
the frontend reads no config file for hosts at all
(see `--dial` under [CLI flags](../start/setup.md), and
`rust/topology/src/lib.rs`'s `plan` doc comment for the exact
line-oriented contract).

The format is deliberately simple — a section per host, scalar
`key = value` lines — so it needs no TOML library. Values pass through
**verbatim**: there is no TOML escape processing, so Windows pipe paths
use single backslashes.

A window and one server need no file: with none, the window's computer dials
the ssh alias it was installed with (`--backend <alias>`, or `-Hub <alias>` on
Windows), which the launcher passes as `sotd topology plan --hub <alias>`. A
file on that computer always wins over the alias.

### Discovery order

The one search order, used everywhere this file is read:

1. `$SOT_HOSTS` — explicit path override (tests, scratch daemons).
2. `<config dir>/hosts.toml` — `~/.config/sot/hosts.toml` on Linux/macOS,
   `%LOCALAPPDATA%\sot\config\hosts.toml` on Windows.

There is no repo-local `.sot/hosts.toml` layer any more: the hub's own copy
is canonical, and every other box's copy is a `sotd topology sync --hub <hub>`
fetch of it (see below), where `<hub>` is the name the file gives its hub: a
first copy is taken under no other.

### Top-level

| Key | Type | Default | Meaning |
|-----|------|---------|---------|
| `hub` | string | *(required)* | The one host running the relay daemon every other box's comm handles register on and dial through. Exactly one `hub` key, naming a listed host. |

### `[host.<name>]`

One section per host. `<name>` is the plain host name (`[a-z0-9][a-z0-9._-]*`)
that box's own `host_name()` resolves to — it doubles as its SSH alias.
Every other box reaches a daemon host through one ssh login into the hub, so only
the hub needs an `~/.ssh/config` entry for each daemon host, and every other
box needs one for the hub.

| Key | Type | Default | Meaning |
|-----|------|---------|---------|
| `daemon` | bool | `false` | This host runs `sotd` and can be dialled. `sotd topology plan` emits a `dial` line for every daemon host: this box's own socket for itself, the hub's own relay socket for a remote host (on the hub only), and `ssh:<hub>` / `ssh:<hub>/<host>` everywhere else. |
| `frontend` | bool | `false` | This host runs a frontend and its launcher. |

A host can be `daemon = true`, `frontend = true`, neither (the section is
otherwise pointless), or both (a workstation running its own daemon *and*
driving a local frontend). The hub itself needs `daemon = true` too — it
is still a listed host, just the one every other daemon host's relay
handles register on.

### File-watcher budget

`sotd` watches the tree of each workspace a window is showing, and of no other,
to refresh the file tree and the preview on disk changes. That takes one of the
inotify instances Linux allows an account (`fs.inotify.max_user_instances`, 128
by default) for each workspace shown. When the system allows no more, the
workspace shows without live refresh, and `sotd` tries again the next time it is
shown. It registers one (non-recursive) inotify watch per kept directory. It skips
build/VCS directories and never crosses a filesystem boundary (so a project root
over a mounted data share doesn't pull the share in), and it caps the watches
per workspace at `min(8192, ¼ of fs.inotify.max_user_watches)` so it can't
exhaust the OS watch table. Override the cap with `SOT_WATCH_BUDGET=<n>` in the
backend environment. Past the cap, deeper subtrees stop auto-refreshing;
navigation still refreshes previews reactively.

### `[monitor]`

The hosts sampled for the `Ctrl+m` server-monitor drawer. **Hub-scoped:**
declared once, but only the declared `hub` executes it — every non-hub daemon
samples just the host it runs on, regardless of what this table says, so the
roster's ssh aliases need only resolve **on the hub**. The drawer itself
subscribes to the hub, not to whichever host the frontend happens to be
navigating. Each line is `<display-name> = "<ssh-alias>"`.

| Form | Meaning |
|------|---------|
| `<name> = "<ssh-alias>"` | Sample this host in the monitor drawer. The host whose name (or alias) matches the hub's hostname is sampled **locally** (no SSH); the rest are sampled over `ssh <alias>` from the hub. |

`nvidia-smi` and `/proc` are world-readable, so no `sudo` or special privileges
are needed on any monitored host. Remove a line to stop monitoring that host.
The sampler reads `/proc`, so a daemon samples its own host only on Linux; on
macOS and Windows the local host is left out of the drawer.

### Example

```toml
hub = "myserver"

[host.myserver]
daemon = true

# A frontend box.
[host.laptop]
frontend = true

# A second daemon host; its SSH alias on the hub is `otherbox`.
[host.otherbox]
daemon = true

[monitor]
myserver = "myserver"
otherbox = "otherbox"
host-c = "host-c"
```

`sotd topology plan --self laptop` on the laptop above renders as (see
`rust/topology/src/lib.rs`'s `plan` doc comment for the exact grammar):

```text
self laptop
hub myserver
relay-endpoint ssh:myserver
dial myserver ssh:myserver
dial otherbox ssh:myserver/otherbox
```

— which the launcher turns into
`--dial myserver=ssh:myserver --dial otherbox=ssh:myserver/otherbox` for
the frontend: one ssh login into the hub per host, no argument for the hub's own
daemon and `--host otherbox` to reach the hub's relay socket for the
other one. No port, no forward — read the actual endpoints from
`sotd topology plan`, never hardcode one.

## `chat.toml` and `chat-secrets.toml`

The project chat's configuration, `chat.toml` and one secrets file per workspace, TOML files in the config folder (`~/.config/sot` on Linux and macOS,
`%LOCALAPPDATA%\sot\config` on Windows). How to make the Slack app, its tokens and the IDs these files hold is in
[Setting up Slack](../guide/chat-setup.md).

*Status: the daemon reads the files and connects to Slack with the tokens. The Chat drawer shows the channel's held messages (see
[The project chat](../guide/chat.md)), and a person's post goes out as that person, with your own Slack user token. A channel's new posts become mail to its project's session only when `chat.toml` is made delivering (`mail_after`, below).*

Only the hub's daemon reads them: the chat runs on the computer that `hosts.toml` (above) parses and names, by
`SOT_SELF_HOST` or its host name, as its `hub`, and on a computer with no `hosts.toml` at all, which is its own hub. A
computer whose `hosts.toml` names another computer as `hub`, or does not parse, runs no chat and opens none of them. The files are read when the daemon starts, and again after a connect or a pairing a window asks for. Connecting Slack
from a window checks all three tokens with Slack first and writes nothing if any is refused; then the daemon writes that
workspace's one secrets file whole, private to your account from the moment it is made: `chat-secrets.toml` for the
workspace `chat.toml` names, `chat-secrets-<id>.toml` for any other, so connecting another workspace adds it and
connecting one again replaces only its own tokens. It writes a `chat.toml` of the workspace and no channel when there is
none (that workspace then is the file's), and restarts the chat from the files, with no daemon restart. The Chat drawer's
Connect step sends this request ([Setting up Slack](../guide/chat-setup.md)). A connect leaves an existing `chat.toml`
byte for byte as it is, and is refused when that file is itself refused, or, for a workspace with no file yet, when the
folder already holds the files of 8 workspaces. Only Slack's
answer that a token is bad refuses it; a Slack outage or rate limit, or no network, fails the connect with nothing
written, and it can be tried again. After editing any of them by hand, restart the daemon (on
Linux `systemctl --user restart sotd`; rows keep running). A mapped folder needs no row at the start: a row made later
in it gets the channel at its first use. A mapping whose folder does not exist is ignored, and the daemon's log says so
by the mapping's number; the rest of the file works. A missing or refused `chat.toml` leaves the chat off; each workspace
runs on its own secrets file, so a missing or refused one leaves that workspace off and no other. One refused mapping,
such as two mappings of one folder, turns the chat off for every project. The reason is in the
daemon's log, on the "project chat" line, as a fixed explanation that starts with the name of the file that was refused
(`chat.toml:` or `chat-secrets.toml:`) and gives the mapping's number or the line, or the name of a key that the other
file takes (`channels` in the secrets file, say), never a value; `sotd log-path` prints the log's path. A workspace's
start that Slack refuses or cannot reach (a rejected token, no network) is logged as "a workspace's chat did not start"
with the workspace's ID, and stays failed until the daemon restarts or a window's next connect, or next pairing that
changes `chat.toml`, starts it again: each of those starts again every workspace whose chat is not running.

A window can pair a project's folder with a channel, or unpair it, and the daemon then rewrites `chat.toml` whole and
starts the chat again from the two files, with no restart; the Chat drawer's channel list sends this request. The daemon keeps every key
the file takes and every mapping it ignores, and drops comments and the order of keys. A new mapping in a delivering file
gets a `mail_after` of the daemon's clock at that moment, so a channel's backlog is never turned into mail. A channel
already mapped to another folder that exists is refused, one mapped to a folder that no longer exists is taken over, and
a `chat.toml` the daemon refuses is never rewritten. A pairing that changes nothing writes nothing. A pairing names the
workspace of its channel (none means the one `chat.toml` names), and a channel that workspace does not hold is refused.
A pairing or a connect restarts only the workspaces whose secrets or mappings it changed (a workspace whose chat is not
running starts again too); each restart costs the open Chat drawers of that workspace one resync, and every other
workspace's drawers and mail go on untouched. One pairing or connect at a time writes the files and restarts the chat,
and its answer waits only for the chat of the workspace it names: up to 30 seconds for that chat to stop, then up to 30
more for it to start. One sent while another is doing so waits for that one to finish first, so its answer can take up
to a minute longer.

Each file is a regular file of at most 64 KiB, and only the keys below are accepted.

`chat.toml`:

| Key | Form | Required | Meaning |
|-----|------|----------|---------|
| `workspace` | Slack id (a capital letter, then capitals and digits, 32 at most), not a name | yes | The file's workspace: the one a mapping without its own `workspace` is in, and the one whose secrets are `chat-secrets.toml`. One id; a list or a table is refused. |
| `channels` | list of Slack ids | yes | The channels the chat may use, of every workspace. A repeated channel is refused. |
| `[[mapping]]` | table | one per project | `folder`, an absolute path of a project's folder (a folder with no row maps nothing until a row is made in it, and the window's default row, which runs no agent, never takes a channel), and `channel`, one of `channels`. On Windows write the path in single quotes (`'C:\work\proj'`). A table may name its channel's `workspace` (a Slack id), when it is another than the file's, and may carry its own `mail_after` (below), for example `mail_after = "1731283200.000000"`. Two entries for one folder, or one channel id for two folders, whatever their workspaces, are refused. |
| `mail_after` | Slack timestamp (`<seconds>.<six digits>`), a quoted string | no | Setting it makes the file delivering: at most 32 mappings are allowed (an ignored one counts), and each mapping needs its own `mail_after`, set to the time you add the mapping, so a channel added later never has its backlog turned into mail. A channel's floor is the later of its mapping's value and this one. Write the current Unix time (`date +%s`, then `.000000`) and never copy another mapping's value. A value that is not a timestamp is refused even when the hub's `mail_after` is unset. A delivering file files a member's new post in a mapped channel as one line of mail to the row, once, also after a restart of the daemon (every start reads the inboxes). A post made while the daemon was down or the connection was lost, and a post whose filing was refused (the row had no live session, say), are found by a recovery pass, which reads the channel back to its floor; a post another connection on the chat app's token took waits for the next hello or the 6-hour sweep. A pass reads in proportion to the channel's posts since the floor (about 52 reads, 80 seconds, for 50,000 posts), so a floor moved forward by hand shortens it. |

`chat-secrets.toml` holds `workspace`, `bot_token` (it starts `xoxb-`), `app_token` (it starts `xapp-`) and `user_token`
(it starts `xoxp-`), each token letters, digits and hyphens up to 512 bytes. The user token is the one a person's post goes
out under, so Slack shows the post as yours; it is optional in the file, and a file without it still runs the chat (rows
post and mail is filed) while a person's post waits until Slack is connected again from the Chat drawer. A daemon from before
the user token refuses a file that holds the key, and leaves the chat off, until the line is removed or the daemon is updated. Keep the file private to your account; the
daemon never prints a token and masks one in its log, but it does not check the permissions of a file written by hand
(the one a window's connect writes is owner-only).

`chat-secrets.toml` has one form: those four top-level keys, never a `[[workspace]]` table, and one workspace, the one
`chat.toml` names. The secrets are one file per workspace: any other workspace's are `chat-secrets-<id>.toml`, `<id>`
its Slack id, in the same form and holding that workspace, at the top of the config folder (never in a subfolder). The
daemon reads `chat-secrets.toml` and the files named that way (not a backup such as `chat-secrets.toml~`, nor a
lower-case id), at most 8 files, and takes or refuses each on its own, so a refused file never stops another
workspace; a refused file, and a named file past the eighth or named for `chat.toml`'s own workspace, is named in the
daemon's log with its reason. Each workspace whose file is taken runs its own chat, with its own app's tokens, and a
project's actions reach Slack only through its own workspace's. A daemon from before several workspaces reads
`chat-secrets.toml` alone and refuses a `chat.toml` whose mapping names another workspace, so going back to it with
several workspaces mapped leaves its chat off until the newer one returns.

A `chat.toml` of one mapping:

```toml
workspace = "T0EXAMPLE"
channels = ["C0EXAMPLE"]

[[mapping]]
folder = "/path/to/project"
channel = "C0EXAMPLE"
```

A `chat-secrets.toml`, with placeholder tokens:

```toml
workspace = "T0EXAMPLE"
bot_token = "xoxb-replace-with-the-bot-token"
user_token = "xoxp-replace-with-the-user-token"
app_token = "xapp-replace-with-the-app-token"
```

## See also

- [Keybindings](keybindings.md) — chords and grammar (still repo-local, under `.sot/`).
