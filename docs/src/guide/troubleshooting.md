# Troubleshooting

First move for any "how do I" or "why is it doing that" question: ask the agent
in your session. Every workspace exports `$SOT_MANUAL`, pointing at the release
checkout — this manual, the ADRs and the requirements — so the agent answers
from the same docs you are reading, matched to the version you installed.

## [The window does not open](@id window-does-not-open)

Run `sot-launch` in a terminal on the frontend machine: the window runs in the
foreground there, so its error is printed. On Linux the window needs a desktop
session (X11 or Wayland) and a working Vulkan driver.

- **`no compatible wgpu adapter found`**: no usable Vulkan driver. Install the
  driver for your GPU (Mesa for Intel and AMD, the NVIDIA driver for NVIDIA);
  `vulkaninfo --summary`, from the `vulkan-tools` package, should then list
  the GPU.
- **An error about opening a display**: the shell has no graphical desktop,
  for example an SSH login. Run the window on the machine in front of you and
  keep the backend on the server; see [Going remote](../start/remote.md).

## Where the window's log is

The window writes what it refuses or fails at to its log. On Linux and macOS,
started from a terminal with `sot-launch`, it prints that log in that terminal.
Started from an icon, there is no terminal, so where it goes depends on the
system:

- **macOS**: the file `frontend.log` in the folder that holds the daemon's
  log, `~/.local/state/sot` unless you moved your state folder (`sotd log-path`
  prints the daemon's log, `sotd.log`, in that folder). It holds the output of
  the latest start from the icon; `frontend.prev.log` beside it holds the start
  before that, and nothing older is kept. A start that printed nothing does not
  replace the older file. An icon made by an earlier release gets this file
  after the next update, with no new install.
- **Windows**: the files in `%LOCALAPPDATA%\sot\logs` named under
  [The Windows taskbar launch looks dead](#The-Windows-taskbar-launch-looks-dead).
- **Linux**: your desktop session's log, which is where a desktop entry's
  output goes. On most desktops `journalctl --user` shows it; some older ones
  write `~/.xsession-errors`. For a window that fails to start, run
  `sot-launch` in a terminal instead.

What the log holds of the keyboard: at the default level the window writes no
line that names a key. Started with debug logging (`RUST_LOG=debug` in the
environment that starts the window), it writes a line, with its time, for keys
such as Enter, Escape, Tab, Backspace and the arrows, with or without Alt or the
Windows/Super key, and for a character pressed with Ctrl held, or with Command on
a Mac; never for a key you type. A character pressed with Alt (Option on a Mac),
or with the Windows/Super key on Linux and Windows, leaves no line. Shift, Ctrl,
Alt, Super and the lock keys pressed alone leave none either. At debug, those
times show how long you took between Enter presses, so roughly how long a password
was, and each key's redraw is timed too. Ctrl+Space is logged as Space, and Ctrl
with a digit or a symbol is logged as that character; both type in a session pane.
A key the window takes as one of its own commands runs that command, and a command
may write its own line at the default level: on the navigation pane, a letter that
switches its mode, or runs the selected file, does. Names you give, such as a
session's label or a new file's name, are written to the log when used.

A log written by 0.7.4 or an earlier release holds every key you typed in that
start, passwords included. After updating, on each computer where you ran a
window, remove those files:

- **macOS**: `frontend.log` and `frontend.prev.log` (0.7.2 and later write them).
- **Windows**: `frontend.stdout.log`, `frontend.stderr.log` and the `.prev`
  files in `%LOCALAPPDATA%\sot\logs`. We did not check whether Windows lets you
  delete the running window's log; quitting the window first always works.
- **Linux**: where your desktop writes `~/.xsession-errors`, empty it
  (`: > ~/.xsession-errors`; deleting an open file keeps its lines on disk until
  you log out) and delete `~/.xsession-errors.old`. On a desktop that keeps a
  program's output in the system journal, a window started from an icon would
  have written its lines there; we did not observe that. The journal is on disk,
  a logout does not clear it, and you cannot delete its files; an administrator
  can remove them sooner, by a rotation and then a vacuum of the computer's
  journal (a vacuum removes only archived files), and otherwise they stay until
  the journal drops them by its own limits. We read the journal's place and
  permissions on one Ubuntu computer.
- **A terminal**: a window started from a terminal printed its lines there, so
  the terminal's scrollback, a terminal multiplexer's history, and a file the
  output was redirected to hold them too.

Where the lines cannot be removed, such as a journal, change any password you
typed into a window of 0.7.4 or earlier.

## What the daemon's log holds

Each computer's daemon writes a log of its own, `sotd.log`, with the part before it in `sotd.log.1`; `sotd log-path`
prints where. Where the daemon runs as a service on Linux, the system journal has a copy
(`journalctl --user -u sotd`). It says when a message or a page's answer could not be typed into a session, why, and how
the input box stood: how long the text in it was, never the text. Names and paths you give are in it.

A log written by a release from 0.6.6 to 0.7.7 can hold words you typed into a session, in these cases:

- text you had typed at a session's prompt and not sent, when a message for that session waited more than a minute, or
  when an answer from a page was refused because of that text (its first 40 characters, and the row the cursor was on);
- text you typed at a session's prompt in the seconds when the daemon was typing its own line there to wake the session
  for a message, at once;
- each answer sent from the Queue or another page, whole.

The daemon did not log what you typed and sent in the session itself, but in the first two cases it logged whatever row
of the screen the cursor was on. To remove such lines on Linux or macOS, empty the log with
`: > "$(sotd log-path)"`, which needs no stop of the daemon, and delete `sotd.log.1` beside it; we did not check this on
Windows. The journal's copy goes as described above for the window's. Where the lines cannot be removed, change a password
that was in such a text.

## The connection dropped

Press **`F5`** to reconnect. The daemon replays what you missed or sends a
fresh snapshot; agent sessions and the REPL keep running on the backend while
you are away. See [Going remote](../start/remote.md#Reconnecting).

Keys typed into a session pane before it shows attached (while it connects,
reconnects, or its host is down) are never sent later; so are keys refused
because 64 KiB of input is already waiting to be sent. The pane's top line says
how many were discarded. Wait for the pane to show it is attached before
typing. An agent pane only one row tall shows the reason it is not live but not
the discarded count.

## The agent pane says `frontend out of date`

The daemon speaks a newer protocol than this frontend, so the two cannot talk.
Update the frontend (see [Updating](updating.md)). `daemon out of date` is the
reverse skew: the daemon is the side that is behind. The preview pane shows both
versions.

When a launch finds the daemon on an older version while a window is open, it leaves that daemon running and the new
window's startup notice says `daemon out of date, restart when ready`. Restart the daemon after closing your other
windows, or launch again once none is open. A launch that replaces a daemon says what the replace ends, as the daemon
listed it: its rows keep running, and either the REPLs that restart (`these REPLs restart:` and their sessions' names)
or that their REPLs keep running too, since a REPL whose host outlives the daemon is not named (see
[Sessions](../concepts/sessions.md)); `the Pluto server and its notebooks end` when the Pluto server was running. When
the daemon cannot say, the notice says `their REPLs may restart`.

## The bottom of the preview

The preview stops each block of text and each table at its last whole line, so no line is drawn
cut in half; figure captions and the scale-bar label are not covered. While you edit an annotation
you can scroll (mouse wheel) to the end of what you are editing.
Known limits: a pane shorter than one line of text still shows that one partial line, and a
table's last whole row can sit in the narrow bottom margin where body text stops.

## A pane stays at `connecting…`

The status line under the pane names the reason the capsule gave. `capsule busy
grounding a checkpoint` clears itself within seconds. `capsule watcher slots all
taken` does not: a capsule accepts a bounded number of watchers, and connections
left behind by a frontend that went away without closing them keep their slots.
Restart the backend daemon (`systemctl --user restart sotd`) — that closes the
connections it was holding and frees the slots, and the sessions themselves keep
running, because each capsule supervisor lives in its own transient systemd
scope rather than the daemon's. The exception is a supervisor the daemon log
marked `no transient user scope available`: that one does share the daemon's
kill domain.

## A browser page says `127.0.0.1 refused to connect`

`Ctrl+Shift+w` (built docs), `Ctrl+o` (video playback, Pluto) and `wglshow` pages are
relayed through the frontend↔daemon connection, over the same `ssh` child that
connection already dialled for that host — not a separate port forward. A
failed dial shows up the same way any dial failure does: that child's last
stderr line, in the host row's status text. See
[Transport](../concepts/transport.md). Reconnect with `F5`, then reopen the
page.

## The Windows taskbar launch looks dead

The Windows shortcut runs the launcher hidden, so an early failure can look like
"the taskbar click did nothing." Check these first:

- `%LOCALAPPDATA%\sot\logs\launch-status.txt` — last launcher phase or fatal
  status.
- `%LOCALAPPDATA%\sot\logs\supervisor.log` — detailed launcher, rebuild,
  and frontend respawn log. An abnormal window exit names its two output files here.
- `%LOCALAPPDATA%\sot\logs\frontend.stdout.log` and `frontend.stderr.log` in the same folder — the current window's output, including panic messages on stderr.
- `frontend.stdout.prev.log` and `frontend.stderr.prev.log` in that folder — the last nonempty output of each stream, kept before every window start, including a relaunch. An empty log does not replace its backup; a later nonempty run does.
- `%APPDATA%\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar` —
  the pinned `.lnk`; stale pins can still point at an old binary or an old
  checkout.

After changing the topology on the hub (a new `[host.<name>]`, a flag flip),
`sotd topology sync` on every other box picks it up on its next launch — no
shortcut re-run needed for that. Re-run the shortcut installer only after
moving the repo or the launcher script:

```powershell
pwsh -File scripts\install-shortcut.ps1
```

That refreshes the desktop shortcut and repoints any existing Ship of Tools
taskbar pin to `scripts\launch-sot.ps1`.

## The daemon does not start on this host

If `journalctl --user -u sotd.service` says the start was skipped because a
condition check failed, the unit's host pin, `sotd.service.d/topology.conf`,
does not name this host: the installer pins the unit to the hosts
`~/.config/sot/hosts.toml` declares `daemon` or `frontend`, matched by kernel
hostname. Declare the host there (on the hub), then run
`sotd topology pin --dir ~/.config/systemd/user` and
`systemctl --user daemon-reload && systemctl --user start sotd` on it. With no
`hosts.toml` the pin names the one host whose install wrote it; run the
installer on the host that should run the daemon, or declare the hosts.

## A session will not start on a shared home

The daemon keeps capsule session records under
`${XDG_STATE_HOME:-~/.local/state}/sot` and refuses to start a capsule row on a
remote filesystem (NFS, SMB/CIFS, 9p, an unqualified FUSE mount) or a volatile
one (tmpfs, ramfs), answering `state_root_unqualified` and naming the
filesystem. On a server whose homes are on NFS, the Linux installer checks
the same root that session creation uses. With a managed daemon
unit and no nonempty `XDG_STATE_HOME`, it creates
`/scratch/<user>/sot-state/sot` on this computer's local disk when it can,
writes a state drop-in and restarts the daemon. Its final checklist names
the state folder as `ok`, `made` or `todo` above the verdict.

If it says **ONE STEP LEFT**, follow the state-folder step: an explicit
`XDG_STATE_HOME` or a personal drop-in is left alone. Change that export
where it is set; the unit sources `~/.bashrc`, so an export there wins over
the drop-in. Without a usable scratch folder, make a durable local folder
(not `/tmp` or a tmpfs mount):

```sh
mkdir -p /path/on/local/disk/state
chmod 700 /path/on/local/disk/state
mkdir -p ~/.config/systemd/user/sotd.service.d
```

Write `~/.config/systemd/user/sotd.service.d/state.conf` (preserving any
personal settings already there) with:

```ini
[Service]
Environment=XDG_STATE_HOME=/path/on/local/disk/state
```

Then run `systemctl --user daemon-reload && systemctl --user restart sotd.service`.
Without systemd, export `XDG_STATE_HOME` pointing at that folder in the
environment that starts the daemon, and restart it yourself.
Relocating the root does not migrate existing rows — end that host's capsule
runs first. See [Sessions and persistence](../concepts/sessions.md).

## Windows: never launch the daemon from an agent's shell

Never start the frontend or the daemon from a shell running under an agent (a
Claude pane, a capsule row's shell). The agent process sits in a Windows job
object that forbids breakaway, and a daemon started there can never free the
supervisors and REPL hosts it spawns: its sessions and their REPLs die with it.
Launch from the launcher or a plain shell. The daemon log says `this daemon's
own job forbids breakaway` when this has happened, after `capsule supervisor:`
or `REPL host:`.

## Enrolment failures

A host that should be reachable from every frontend but is not: see
[Reading a failure](enrolling.md#Reading-a-failure) in the enrolment checklist.
