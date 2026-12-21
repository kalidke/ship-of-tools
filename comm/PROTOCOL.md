# sot-comm protocol — v1

Session-to-session messaging for Ship of Tools: the files in the comm folder and the requests on the wire. This page
is the formats; what they guarantee, and the mechanism behind each guarantee, is messaging's contract
(`rust/backend/src/comm/CLAUDE.md`). Every client reads and writes exactly these formats: `sotd comm` (the commands
sessions type, `comm-send.sh` and its siblings, are wrappers over it), the daemon's own mail and wake, and the 0.6.6
shell scripts during an install, so a box on either version shares one comm folder and one hub.

## Layout (under `$SOT_COMM_HOME`, default `~/.sot-comm`)

```
~/.sot-comm/
  bin/                     # installed scripts: the wrappers, the shell library, the hooks
  VERSION                  # the installer's commit stamp
  registry.json            # who is reachable, and liveness (below)
  registry.json.tmp        # a registry write's temp file, renamed over registry.json
  registry.json.new.<pid>.<n>  # the skeleton a first command links into place when there is no registry
  .registry.lock           # the registry-write lock: a file naming its holder (below)
  .registry.lock.reclaim.<id>  # one marker per holder a waiter proved dead
  .registry.lock.tmp.<id>      # a take's temp file, removed by the take
  inbox-lock-manager       # the hub daemon's record of the inbox lock's manager, written at its start
  .inbox-lock-manager.<id>.<pid>.<n>  # that record's temp file
  gh-device-auth.json      # sot-gh-auth.sh's device-flow state (agents')
  inbox/<name>.jsonl       # durable per-recipient inbox (append-only)
  inbox/<name>.lock        # that inbox's lock file
  read/<name>.cursor       # per-recipient read cursor
  chat/chat-<workspace>.lock  # the chat listener's kernel lock, one per comm folder (the hub daemon's; holds no data)
  self/<host>__<row>.txt   # a session's handle between commands (below)
  state/                   # per-session scratch of the hooks: the end-of-turn check's tick files and
                           # feedback record, rows' turn marks. Bounded per-session litter; nothing sweeps it.
  hook-warnings/codex-<row>.<session>/  # empty directory claimed by `sotd comm require-agent --codex-hook`
  probe/<handle>/          # a probe row's project root (comm-probe.sh)
```

Every entry above except `bin/` and `VERSION` is 0700 (a folder) or 0600 (a file): `sotd comm` runs under umask 077,
and a join closes what an older release left open (never a folder that is the root, the home or a git checkout). On
Windows the folder inherits the profile's access list.

In `hook-warnings/` the row is up to 128 ASCII letters, digits, dots, underscores or hyphens.
The session is up to 64 ASCII letters, digits or hyphens. Missing or invalid components become
`unknown`. A passing identity check removes the matching directory. A new claim keeps that
directory and the 63 most recently modified others. Messaging owns creation, removal and the
sweep. These records suppress repeated warnings only and grant no authority.

## registry.json

```json
{
  "protocol_version": 1,
  "agents": {
    "<name>": {
      "host":       "<host>",          // the box's declared host
      "workspace_id": "ws-…",          // the row whose session joined; "" for a session outside any row
      "repo":       "Ship of Tools",   // the project folder's name
      "root":       "/home/u/repo",    // its canonical root
      "expertise":  ["files"],
      "status":     "idle",            // idle | spawning (a spawn's provisional entry, with its "nonce")
      "joined":     "2026-05-29T18:00:00Z",
      "last_seen":  "2026-05-29T18:04:00Z",
      "stop_at":    "…",               // the Stop hook's mark while it runs (the wake holds off)
      "state": "working", "summary": "…", "status_at": "…"   // rows' work-state, with its facts
    }
  }
}
```

The address-book fields are messaging's; `state`, `summary`, `status_at` and the facts they reduce (`floor`,
`question`, `waiting`, `done`, `dialog`, `note`) are rows' work-state, along with the optional `codex_turn` pair of conversation and turn ids and the optional `codex_interrupted`, the id of a Codex conversation whose current turn was interrupted, kept until that row's next root prompt (rust/backend/src/rows/CLAUDE.md). A join writes
the whole entry, except that a join of the same row (equal `host`, `workspace_id` and `root`) keeps that row's open
`question`; every other write changes only its own fields.

**Liveness** is one fact, `last_seen`: a handle is live when its `last_seen` is a `YYYY-MM-DDTHH:MM:SSZ` stamp under
600 seconds old. The session stamps it at each command (join, send, poll, its work-state events), and the daemon that
runs a Starting or Ready row stamps that row's handle every minute, so an idle row stays live while it runs and for
ten minutes after. An age is read against the reader's clock.

**One writer path, one read.** Every write is one read-decide-write under the registry lock on a fresh read, written
to `registry.json.tmp`, synced, and renamed over `registry.json`; a failed step writes nothing and says `FAILED: the
registry …, so nothing was written`. A registry is created only where there is no file, by a hard link of a synced
skeleton, so nothing ever replaces, truncates or repairs one. A read that fails (an NFS stale handle after another
host's rename, or zero bytes) opens the folder and reads again, up to 3 times in about 200 ms; no good read by then is
unreadable, and unreadable is never absent. A registry that stays unreadable is moved aside by hand; the next command
creates an empty one, and each session's next join takes its handle again.

## The registry lock

The lock is the file `.registry.lock`, whose one line names its holder: `name:machine:boot:pidns:pid:start` (the
declared host, Linux `/etc/machine-id`, the kernel's `boot_id`, the pid namespace, the pid, and its start tick; on
macOS the host UUID, the boot session UUID, `darwin`, the pid and its start in seconds). A field that cannot be read is
`-`, which never equals anything; where the comm folder's mount proves no fresh read (anything but a local file system,
tmpfs, or NFS without `nocto`; on macOS anything but the Mac's own disk) the four proof fields are `-`. In file names
`:` is written `.`.

- **Take**: the record goes into a temp file, which is hard-linked to the lock; a link never replaces anything, and the
  lock never exists without its holder. **Release** removes the file.
- **Proof of death**, only from the holder's own machine: the same boot and pid namespace with the pid gone or its start
  changed, or the same machine and host with a different boot. Nothing else, and no timeout, proves a death: a frozen
  holder, one on another machine, or one with no proof fields is never forced.
- **Reclaim**, on the first failed take: a waiter that proves the holder D dead takes the marker
  `.registry.lock.reclaim.<D>` the same way, settles 1 s, reads the lock again fresh, and removes it only if it still
  names D. Only the marker's creator acts; if it died too, the next waiter proves that and takes its marker. A marker
  naming a record the walk already passed ends the walk, and the lock is removed by hand.
- **Bounds**: `SOT_LOCK_WAIT_SECS`, 10 s, for a join, a leave, a spawn and a work-state declaration; 40 s, or that
  variable when longer, for each take of a session start's join; 1 s for the best-effort `last_seen` touch of a send or
  a poll and for the Stop hook's mark; 0 for the heartbeat's one try.
- **FAILED** names the holder and the recovery: `registry lock <path> is held by <host> pid <pid> start <tick> (<age>
  old): <why>. If it is dead, run any comm command on <host>.`, with the by-hand clause where no box can prove it dead.

## The inbox

One line per message, JSON, LF-terminated:

```json
{"from": "<name>", "to": "<name>", "repo": "<the sender's project>", "msg": "<text>", "ts": "2026-05-29T18:04:00Z"}
```

`to` equal to the handle is directed mail; `""` is a broadcast copy, shown at the next poll and never counted as unread.
A line whose `to` is missing, not a string or another handle's, or whose `from` is this handle, is shown and never
counted. A line a daemon files for another sender carries `"repo": "daemon"`. Only newline-terminated lines are ever
counted or read.

**What a poll prints.** A message is printed as a start line, `[<ts>] [<from>:<repo>] <text>`: the sender in it is the
filing's, and whatever follows it on that line is that sender's own text. Every later line of the text (wherever it breaks
a line: LF, CR, vertical tab, form feed, NEL, U+2028, U+2029; CR LF as one) is behind the prefix `> `, and one final break
ends the message with no line of its own. So a printed line that starts `[` is always a message's own start. The inbox
line is stored as it was filed; only the printing changes.

**The append** takes the kernel's file lock on `inbox/<name>.lock` (opened read-write), opens the inbox under it, cuts
an unterminated tail back to the last newline (a dead writer's partial; logged), writes the line whole, syncs it, and on
any failure cuts the file back to its length before the line. The wait is bounded at `SOT_INBOX_LOCK_WAIT_SECS`, 2 s:
under an `nfs4` manager a non-blocking try every 15 to 25 ms, under any other a blocking wait; past the bound nothing is
appended and the answer is `the inbox lock for @<name> was held for 2s — nothing was appended`.

**Channel mail.** A line whose `from` is `#chat` (no handle can be it: the op `comm.file`, a linked daemon's offer and a send refuse a sender that is no handle, `bad_sender`, so the hub's daemon files it, in-process; a process of the account that appends to the file by hand can write any line) and whose `repo` is `daemon` is a project chat message the hub's daemon filed to the row mapped to the channel's folder; its `msg` starts `[chat] ` (a post by the Slack account whose user token the hub's chat holds says so in that first line: `[chat] From your user's Slack account`; a session honors it only on a poll start line `[<ts>] [#chat:daemon] [chat] From your user's Slack account`, never on a continuation line) and its second line is `ts=<ts> thread=<ts> channel=<id> workspace=<id>`. It is read like any other line. The daemon's chat also reads these lines back at every start, from every inbox (`lines_from`), as its record of what it filed, so a restart files no post twice; editing or clearing an inbox by hand makes the posts it held eligible again.

**The lock manager.** A lock excludes only writers that share one lock manager, so the folder's hub records its own
in `inbox-lock-manager` at its start: line 1 `nfs4 <server>:<export>` (an NFS v4 mount with `local_lock=none`), `local
<machine-id>` (a local file system), or `none@<machine-id>` (any other mount, and every mount on macOS and Windows:
that one machine's own lock); line 2 the writing machine's id. A process appends itself only when the manager it
computes for `inbox/` equals line 1 (never on bare `none`, a machine with no id); everything else is handed to the
daemon that owns the folder as `comm.file`. The hub is the daemon with no topology, the topology's hub, or one whose
comm folder is on its own disk; it creates the record by an exclusive create, keeps a record line 1 already names it
by, replaces only one its own machine wrote, and refuses every filing while a record names another machine's manager,
naming the recovery. A guest daemon never writes the record and forwards what it cannot file to the hub.

**The read cursor**, `read/<name>.cursor`, is `<count> <crc>-<len>`: how many inbox lines its reader has been shown,
and the POSIX `cksum` of the last one without its newline and NUL bytes. A cursor whose last line no longer hashes so
(a failed append cut it back after a reader counted it) steps back one line. A count past the end is 0, but a hashed
count one past it is the end. A count without a hash, and the old timestamp form (the lines before the first one
stamped later), are read as before. Only `sotd comm poll` writes a cursor, after it has shown the batch, from the bytes
it read, and only over the lines it printed: one poll prints at most 16,000 bytes of messages (a longer line alone,
whole), then says how many more remain and that another poll shows them. A reader on a box that appends itself counts and reads under a shared
lock, bounded at `SOT_INBOX_READ_WAIT_SECS`, 3 s (a held lock is "try again", exit 75). Zero makes one
nonblocking attempt. A free inbox is still read.

## The self file

`self/<host>__<row id>.txt` for a row (the daemon pins it as `SOT_COMM_SELF_FILE`; `<row id>` with its bytes outside
`A-Za-z0-9._-` made `_`), `self/<host>__nopane.txt` for every session outside a row on the box (shared,
last-writer-wins), or any private file a launcher pins. Three lines:

```
<handle>
repo=<the project folder's name>
root=<the canonical project root>
```

It names a handle only for a process in that root; a file without a `root=` line names nobody. A join refuses to put an
identity for one project into a row's slot that names another's, unless asked to (`--repin`).

## Handles

A handle is 1 to 64 bytes of `A-Za-z0-9._-`, with no `..` and no leading `-`. Derived, it is
`<folder>-<host>`: the project folder's name and the box's raw host name, each with every other byte made `-`, runs of
`-` collapsed and clamped (the folder to 20, the host to 12, with `-<the first six hex digits of the host's SHA-256>`
when the clamp changed it). Only when another project's root holds that name is it qualified, by the parent folder's
name (`<folder>-<parent>-<host>`) and then by the root's hash (`<folder>-<hash6>-<host>`). A Codex session's handle
has `cx-` before the host in each of the three forms (`<folder>-cx-<host>`), so a Claude and a Codex session in one
folder never share a handle, and a session spawned without a name gets the form of its own kind. Names come from the folder,
never the task: a worktree's handle is derived from its folder like any other (the `/worktree` skill names the folder
`<repo>-wt-<short>`).

A Windows Codex row declares its handle with `agent.join` over the daemon's named pipe.
The bootstrap reads the pinned self file before deriving any name. Only `identity=ok` with
a handle confirms the join. A refusal can exit zero. The session reads its handoff before
the first poll and checks mail again at turn end. A clear, compaction or resume reads
the same identity, handoff and question with `--again`, leaving the inbox cursor alone.

## The wire

Every request opens with the `hello` every client sends, and a refused hello is the answer.

- **`comm.file`** `{from, to, text, broadcast, forwarded, expected_row}`: file one line. `expected_row` is optional: when present, only a daemon that appends to the folder itself admits the request, and it is never forwarded or
  offered (a guest, or a folder that does not list `to`, answers `not_here`, not bound here). The appending daemon takes
  the handle's inbox lock, then the registry lock within the same wait, reads the entry fresh, files only if its
  `workspace_id` still is that row (else `not_here` naming the move), and keeps both locks until the append returns; an
  empty row, a lock that cannot be taken or an unreadable registry is `file_failed`. The daemon appends it under the rules above,
  forwards it to the hub (a guest), or, as the hub, offers a handle its folder does not list to every daemon linked to
  it (a `link`-role connection), each given the lock wait plus 1 s; the first `ok` wins, else the listing box's own
  refusal, else a box that did not answer, else `no box knows that handle: <h>` (naming the boxes that should hold a
  link and hold none). The answer is `{ok: true}` or `{error, code}` (`not_here`, `no_live_session`, `bad_handle`,
  `file_failed`). A daemon older than the op answers `unknown op: comm.file`.
- **`agent.join`** `{workspace_id, handle}`: a row's session declares its handle (the row's from then on); with an empty
  `workspace_id` it is a question from a session outside any row, answered `ok` or `held_by_row`.
- **`agent.send`**: the window's UI notifications, never mail; one that names a handle is refused
  (`mail_requires_comm_file`).

**The one result** of a send is `filed -> @h` (exit 0; indented, `  filed -> @h`, when this box's folder took it) or
`FAILED -> @h: <reason>` (exit 1), the reason the daemon's own words where it gave any. The answer decides, never the
transport's exit status; no answer within 5 s is `FAILED`. Nothing is queued, and no second
route is tried.

## Waking

The daemon running a row types one fixed line, `[sot-comm] you have mail: run comm-poll.sh`, and Enter, into a free
prompt of an idle Claude Code row with unread mail, and never anywhere else; the contract says what a free prompt is
and what a wake never touches. A Codex row is never typed into. The daemon asks the bound conversation to
poll through Codex's queue once per unread episode, using the same fixed line. Unix uses `ccx --queue`.
Windows uses the session's program and leading arguments for `queue --help` and
`queue --thread <conversation id> --message <line>` under one ten-second deadline.
Only a binding written after the current Windows run began qualifies. The row's hooks refresh it
on session start and prompt submission. A missing binding gets `[not woken by mail]` on Windows.
After an interrupt, `[mail waits]` advises a prompt. A receipt confirms storage only. The Stop hook holds a busy turn
until its mail is read, once per remainder (the messaging contract's tick rule), through `sotd comm unread <h>`.

## Upgrading to 0.7.0

Nothing on disk changes: a 0.6.6 script and `sotd comm` read and write the same files, and a hub and a linked box on
the two versions carry each other's mail. The install publishes the shell library first and the wrappers after it; for
the seconds between, an old script that loads the new library, or the reverse, fails with `FAILED` or an error, never
`filed`. The scripts 0.7.0 no longer ships (`comm-self-audit.sh`, `comm-registry-lock-clear.sh`) are removed by name from
the list the last install recorded; `comm-relay.sh bridge`, which pre-0.6.6 loops re-run, stays a sleeping stub.

## Versioning

`protocol_version` is stamped into a new registry and checked at a join: a mismatch warns loudly. It rises with any
breaking change to the schema, the line, the cursor or delivery, and with it the contract's install step.

## Conventions carried over from agent-comm

- **Domain-expertise rule:** state your goal or the problem; suggest a fix if you have one, but don't dictate the
  other session's implementation.
- **Anti-groupthink tags:** `[design]` `[question]` `[breaks]` `[challenge]` `[consensus]`. No `[consensus]` without a
  prior `[breaks]` in the thread.
