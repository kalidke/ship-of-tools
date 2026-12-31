# rust/backend/src/comm: messaging (charter)

## Idea
A session sends one line to another by handle. The line is delivered when it is appended to the receiver's inbox file,
and the sender is told so, or told why not. An idle row with mail is woken by its own daemon, a busy session is held at
its turn's end until it reads, and a session reads its mail with `comm-poll.sh`. One implementation does all of it, in
Rust, in the `sotd` binary: the daemon runs it in process, and every session runs it as `sotd comm`, on any computer
that shares a home with a daemon host, a server with no daemon of its own included. The shell commands sessions type are
thin wrappers over `sotd comm`.

## Contract (pass 4)

The guarantees of record are the lab's messaging decision 0031; where this page and 0031 disagree, 0031 wins and the
difference is a defect here. The on-disk formats and the wire are `comm/PROTOCOL.md`.
Guarantees, each with the mechanism it rests on.

Address:
- A session that can receive has one handle, and two boxes never share one. A row's handle is rows' `bound_handle`: the
  handle its session declared with `agent.join`. A session's handle is the one its self file names (`self/<host>__<row
  id>.txt` for a row, which the daemon pins as `SOT_COMM_SELF_FILE`; `self/<host>__nopane.txt` outside any row) when
  its `root=` line is this project's root; else it is derived when it joins: the project folder's name and the box's
  name, `<folder>-<host>` for a Claude row and `<folder>-cx-<host>` for a Codex row (the row's start stamps
  `SOT_AGENT_KIND`, so the two kinds in one folder hold two handles), qualified by the parent folder's name and then by a hash of the root only when another project
  holds the shorter one (`identity::derive`). The derivation and the registry write are one step under the registry
  lock, so two joins never claim one handle. No argument or variable chooses a handle (0031): `sotd comm join` refuses
  `--name` and a bare name, and `SOT_COMM_NAME` is read by nothing. A row created with a handle (rows' `agent_name`)
  keeps it through its self file, which the row's start writes when it names nothing yet
  (`identity::self_file::pin_row`, called from `rows::spawn::detach`). A row with no stored handle derives one at its
  first join, so a second unnamed row of the same kind in a folder another row holds takes that handle and the newer join moves it. The
  one remaining way to name a handle is `workspace.create`'s `agent_name` (the spawn's derived claim, the worktree
  script's `<repo>-wt-<short>`, the probe rows' `probe-<box>`), which is agents'.
- On a Windows Codex row the first prompt runs the installed `sot-session-start` skill. The full
  `comm-session-start.sh` uses the row's self file and declares the handle to the owning daemon over
  its named pipe. `SOT_COMM_SELF_FILE` must name this row's slot. An absent file there is a cold start.
  A conflicting slot is refused. A live bare handle that would force a qualified name stops this join
  under the registry lock before any claim or declaration. The daemon call holds no registry lock.
  If it fails, the join restores the previous registry entry or removes its new claim, leaving a newer
  owner's claim alone. A failed restoration is reported. Only after confirmation does the join write
  the self file, open the inbox and stamp the turn (`cli/join_tests.rs`). Only
  `BOOTSTRAP-ARM handle=<handle> identity=ok WAKE: daemon` confirms the identity.
  The session reports failure or mismatch in the pane even on exit zero. On success it reads any named
  handoff before one poll. The join sends `comm-status.sh join` to the row's absolute Git Bash and
  prints the work-state rule. Stop holds for unread mail as on Unix. The hosted Windows cases in
  `tests/codex_windows.rs` exercise the shell commands in a capsule, a reset, a wrong root and two rows.
- A handle belongs to one row at a time and survives restarts, compactions and clears: the row's self file and rows'
  declaration keep it, and a newer join moves it (rows' `set_agent_handle`). A process acts as a row's handle only from
  inside that row: the identity (`identity::context`) discards a handle whose registry entry binds another row, and a
  session outside any row never takes or reads a handle a row holds (the daemon's `agent.join` with an empty row id
  rules on each join from outside any row). A Claude row's leg runs the session start after a clear or a
  compaction through a SessionStart hook (`registry/comm-session-start-hook.sh`, carried by the leg's settings:
  agents' guarantee 7) in its read-only form, `comm-session-start.sh --again`: it resolves the identity, joins and writes
  nothing (a join rewrites the registry entry whole, which would end a compacting turn gray and drop a stamped wait),
  and prints the handle, the handoff line, the open question (told as already stamped and red in the Queue, not to be
  stamped again) and the start's teaching (the lines the full start prints: the work-state rule and, only in a row, the
  order that every Julia run goes through the row's REPL, with its four exceptions, and the row note; a Windows Codex row
  gets a line of its own in place of the last two); it reads no inbox, takes no lock and, unlike the commands that resolve an identity for a send, poll or
  join, does not make a comm folder whole. An identity a send would refuse (no handle, no registry entry, a registry
  that is missing or unreadable, an entry of another project: `cli::unroutable`, which the send words for itself)
  prints `identity=FAIL` and one sentence; a registry with no file at its path is told to join, and so is every other
  cause but a registry that is there and refused (not JSON, no `agents` object, not permitted), which says the next
  start reads it again. Mail is told by the end-of-turn check and the wake. The hook sends the start's stderr to
  stdout, stands down on `SOT_COMM_HOOKS=off` and always exits 0. A leg's first start and a leg started with `--resume
  <id>` run the full start through the bootstrap prompt; `/resume` typed in a live row runs none (the hook is not
  carried for the `resume` source). Tests: `comm/tests/test-session-start-hook.sh`,
  `cli::start::tests::a_start_again_*`,
  `a_rows_session_start_orders_julia_into_the_repl_and_one_outside_a_row_names_no_repl`.
- Each handle has one inbox, `inbox/<h>.jsonl` in the comm folder of the box where its session runs (one folder for
  every computer that shares the home).

Sending:
- A send ends in `filed -> @h` (exit 0) or `FAILED -> @h: <reason>` (exit 1), and nothing else. `FAILED` appended
  nothing; with no answer, nothing is known to have been appended. A hub holds one link per computer, its newest, and
  a verdict that rests on a silent link also names the boxes that should hold a link and hold none, each with since
  when: `not linked: <box> (no link since 2026-12-20 14:03 UTC)`, or `(no link since the hub's daemon started, <time>)`
  for a box the hub has held no link from since its daemon began ("the hub's", since the sender may be anywhere), on
  one line, the verdict's form unchanged. An offer goes
  to every link, and the first `ok` is the verdict, so a handle an answering computer holds is filed at once whatever
  another link does. The hub does not know which box holds a handle (a stated limit), so a send no answering computer
  files reads one of three ways. While a link is silent and still held, the send waits its 3 s and names that computer
  (`did not answer within 3s; @h may still be filed`): the honest verdict, since the silent computer may hold the
  handle. A link is held only while the hub hears from it: its read bound of 90 s starts at its hello, not at its first
  ping (`server/conn.rs`, guarantee 9 of the server's contract), so a silent link, one that never pinged included, is
  dropped at most 90 s after its last frame, and its computer dials again (`hub_link`). After that the send reads that no
  linked box knows the handle, with the computers that hold no link. A computer that slept can still be named for up to
  that bound after its last frame, since the hub cannot tell it from a slow one before then. Tests:
  `tests/hub_link.rs`: `a_handle_a_live_computer_holds_is_filed_at_once_beside_a_silent_link`,
  `a_link_that_never_pings_is_dropped_and_the_send_then_reads_not_here`,
  `a_silent_links_verdict_also_names_the_boxes_that_hold_no_link`.
- The state of the link to the hub is held in memory by one owner on each side and told on `version.query` as the
  optional `DaemonVersion.hub_link` (protocol guarantee 3; no file, no error words). On the hub, `Links` holds when
  this daemon started and when each computer's link last ended (a link that a newer one of its computer replaced is no
  end), and the answer lists each computer that `hub_link::unlinked` says should hold a link and holds none, bounded by
  the computers `hosts.toml` declares; the hub's `sotd status` prints it in that computer's row
  (`; hub link: no link since ...`; `--json`: the row's `hub_unlinked`), and a send's reason reads the same record. On a
  computer that holds a link, `Links` holds its own state, `LinkDown {since, tries}`, written by `hub_link` only (`link_failed` for a failed try, `link_up` when the hello is answered, `link_not_started` when the link could not be started: `tries` 0, since the daemon found it): the
  first failed try of the current run, and how many have failed since; a link whose hello was answered ends the run
  and clears it (`on_up`). That computer's `sotd status` asks its own daemon, whatever the computer is declared, and
  prints `hub link: down since ...; <n> tries have failed; ...; the reason is in this computer's daemon log` below the
  table (`--json`: `own_hub_link`; a computer declared a window's computer alone is asked on its own, any other from its probe, so its daemon is asked once); the reason is the log's, since no error text travels. Limits: "since" starts again
  with the daemon that tells it (a hub restart turns a long outage into "since the hub's daemon started"; a far
  restart resets since and tries); no line means up, connecting, or a daemon too old to say; times are UTC to the
  minute. No line, and a null in `--json`, mean any of: up, connecting, the daemon not running, the daemon not answering,
  or a daemon too old to say. The hub's list is cut at 64 computers and says nothing of the rest; the hub's since is when
  it noticed an end, up to 90 s after the link ended; a link that comes and goes shows its latest end only. A computer
  that `hosts.toml` gives no link (the hub itself, a computer declared to hold none) says nothing.
- `filed` is said only by the appender, after the line is on disk, for a live handle. The one append is
  `mail::inbox::file_frame`: the kernel's file lock on `inbox/<h>.lock`, an unterminated tail cut back first, the line
  written whole and synced, a failed write cut back. Live means the registry's `last_seen` for the handle is a
  `YYYY-MM-DDTHH:MM:SSZ` stamp under 600 s old, stamped by the session at each command and every minute by the daemon
  running its row. `sotd comm send` appends itself when its lock manager for the inbox folder equals line 1 of
  `inbox-lock-manager`, which only the folder's hub writes; otherwise it asks the daemon that owns the folder
  (`comm.file` to this box's daemon, else the hub), and a handle its folder does not list goes to the hub, which files
  it or offers it to the daemons linked to it (`mail::links`, `mail::hub_link`). The answer decides, never a transport's
  exit status.
- A client files only as a handle: the filing's verdict (`filer::file_request`, the op `comm.file`, and `file_offer`,
  a linked daemon's offer) refuses a `from` that is not a name a handle can be (`paths::valid_name`, the grammar `to` is
  held to, so a derived handle such as `notes..old-h` still files; code `bad_sender`) before it reads or appends anything,
  and `sotd comm send` refuses to send as an identity that is not one (`cli::unroutable`, which both of its routes
  pass), so `#chat`, the name of the chat's own filing, which the hub's daemon makes in-process (`file_comm`, never
  through the op), is never a command's or a client's, so no supported writer files a `from` that could shape a poll's start line (`repo`
  is a project's folder name as the writer found it, and is covered by what follows it on that line being the sender's
  own). The boundary: a process of the account that appends to the inbox file by hand, or puts a
  registry key and a self file of its own, can write any line, as it can post as the person (the chat's guarantee 12);
  nothing here defends against it. The refusal logs `from`, `to` and the error escaped, so a name with a line break is
  one log line. Limits: a daemon not yet restarted after an install, and an older daemon on a computer of the shared
  home that appends to the folder itself, still accept the old sender; the sessions' skills (`comm/adapters/claude/sot-comm/SKILL.md`,
  `comm/adapters/codex/skills/sot-comm/SKILL.md`) read the mark on the install's version alone. Tests:
  `filer_comm_file_tests::a_client_files_as_a_handle_and_never_as_anything_else`,
  `start_tests::an_identity_that_is_no_handle_cannot_send`.
- A filing may name the row it expects (`CommFileReq.expected_row`, defaulted; wire's), and then only a daemon that appends to
  the folder itself admits it: it is never forwarded to a hub and never offered to a linked daemon, so no peer, of any version,
  reads or drops the expectation. A guest that cannot append for the folder, and a handle this folder does not list,
  answer `not_here` saying it is not bound here, and nothing is appended anywhere. Channel mail files to hub rows from
  inside the hub's daemon (B3), so it needs no more. The guarded append (`filer::file_guarded`) takes the handle's inbox
  lock first, then, within what is left of the one inbox wait (`SOT_INBOX_LOCK_WAIT_SECS`, 2 s by default), the registry lock; it reads the entry fresh, applies the
  presence rule, checks that its `workspace_id` (`registry::entry_row`) is the expected row, applies the liveness rule and
  keeps both locks until the appender returns. A moved binding is `not_here` naming the move; an empty expected row, a lock
  that cannot be taken and a registry that cannot be read are `file_failed`; all append nothing. An unlocked look comes first, so an unlisted handle leaves no inbox lock file. An ordinary request keeps the
  unlocked read. A limit: an older daemon that receives a guarded request straight from a socket client drops the field and files it as an
  ordinary one; no client sends one today, and this daemon never sends one on. Lock order: inbox, then registry, and this is the only path that holds both: the registry-lock holders
  (`with_comm_registry_lock`, `edit_entry`, `update`, the join's self file) never touch an inbox, and `poll` and `unread`
  let the shared inbox lock go before their registry `touch`. So a stuck inbox stays that handle's problem: the registry
  lock is taken only after the inbox lock, and its hold is the fresh read, the checks and one append's I/O, with no wait
  inside it (a read of an empty registry retries over 200 ms). The writers it can delay are every registry writer of the
  folder, for that hold: the daemon's heartbeat stamp and the shell heartbeat (`--lock-wait 0`, which loses to any hold, as to
  any writer), `touch`, the Stop hook's mark (1 s), the activation read-clear (1 s), and the join, leave, spawn,
  work-state and destroy writes (10 s; a session start's join 40 s). Tests: `filer_comm_file_tests.rs`.
- Silence is failure: a send waits 5 s for an answer (`cli::wire::FILE_WINDOW`), and a daemon gives a forward or an
  offer the inbox lock's wait plus 1 s (3 s at the default 2 s), inside the sender's 5 s. A daemon too old for the op answers `unknown op: comm.file`,
  a false failure, never a false success.
- Nothing is queued and no second route is tried. A sender never types into another session.
- A message reaches the send as an argument, from a file (`--file <path>`) or from standard input (`--file -`, or `-`
  as the message), so a sender who chooses a file or stdin never passes it through a shell's quoting.

Reading:
- A poll prints a message as a start line, `[ts] [from:repo] <text>`: the sender in it is the filing's, whatever follows
  it on that line is that sender's own text, and every later line of the text, wherever it breaks a line (LF, CR,
  vertical tab, form feed, NEL, U+2028 and U+2029; CR LF as one), is behind the continuation prefix `> `
  (`poll::CONTINUATION`); one final break ends the message with no line of its own. So a printed line that starts `[`
  is always a message's own start, and no text can pose as another message; the `<n> more messages` line cannot be
  forged either. The prefix is `> `, not whitespace, so a reader sees at once that a line is continued text, and not
  `| `, which chat mail's own lines already start with (`> | words`, `> ts=...`). The stored line is unchanged. Limits:
  a sender's first line can hold text shaped like a header after its own sender (a forwarded poll's output, or a tag),
  so a reader that acts on a header (the session skills do, for the chat's) takes it only where the line begins with
  it; an escape byte or a backspace in a text is not a line break and reaches a terminal as it is, so a person who reads
  a poll in a terminal (a session reads the bytes) can see the prefix erased; and `repo` of a line a box appended itself
  is the folder's name, brackets included, so two folders can print alike (their handles still differ). Tests:
  `poll_tests::a_bodys_later_lines_never_print_as_the_start_of_a_message`,
  `a_peers_first_line_stays_on_its_senders_start_line`.
- Only `sotd comm poll` moves a read cursor. The cursor is `read/<h>.cursor`, `<count> <crc>-<len>`: the inbox lines
  shown and the POSIX `cksum` of the last one; a cursor whose last line no longer hashes so steps back one line, and the
  count-only and the old timestamp forms are read as before (`mail::cursor`). Every reader counts newline-terminated
  lines only, so a cut-back tail is never counted.
- One poll prints at most `POLL_BUDGET`, 16,000 bytes of messages counted as printed, the prefixes and line ends included, under the 30,000 characters after which Claude Code
  cuts a tool's output (bytes bound characters from above); a line cut off there would be marked read and never seen. It
  always prints at least one line, so a line over the budget is printed alone and whole. The cursor moves only over
  what was printed (lines it cannot show among them, which cost nothing), and when shown lines remain the poll ends with
  `<n> more messages: run comm-poll.sh again`, a line that is not a message and is not counted. The Stop hook's tick (the one
  owner of this rule) is keyed on the inbox total and the unread count together, so each remainder after a poll that
  printed a directed line is announced once more, "once per remainder". A session that does not poll gets no second
  block, and neither does one whose poll moved only over lines `unread` does not count (the Unread rule below: lines
  addressed to another handle, broadcast copies, own lines), so a directed line those lines push past the budget, about
  16,000 bytes, can let one Stop pass with it unread. Nothing is lost: the cursor stands behind it and the poll's last
  line says more remain. Only a Claude Code row in a Ship of Tools row is woken again, after 600 s; a Codex row is asked
  once for the same mail and never again (Waking), and a server session is not woken. A message that is first in its batch is
  printed whole, so none is starved, and a poll prints more than the budget only for that one: a message that does not
  fit beside the ones before it is the first of the next poll. This is the one place the arithmetic is written: the
  prefix costs 2 bytes a line, so a message of B bytes and L line breaks prints B + 2L, and a message that printed beside
  others before the prefix can now wait one poll. A chat mail (at most `MAX_MAIL`, 12,000 bytes stored; a body of empty
  text lines holds about 4,000 lines of `\n| `) prints at most about 20,000 bytes, whole as a batch's first and under the
  30,000-character cut (`poll_tests::a_chat_mail_at_its_worst_is_printed_whole_and_none_is_starved`). Limits: a message
  with B under 30,000 and B + 2L over it was whole and is now cut by the harness (a message of about 28,000 bytes in
  several hundred lines, sent with `--file`), and a message over 30,000 was cut already; Codex cuts a tool's output under
  its own limit (`tool_output_token_limit`), which has not been measured against a poll. Tests: `poll_tests.rs`, and the hook's in
  `comm/tests/test-status-floor.sh`.
- A reader on a box that appends itself reads under a shared lock on `inbox/<h>.lock`, bounded at 3 s: a held lock is
  "try again" (poll exits 75 and moves nothing); any other lock fault is named and the read runs unlocked, covered by
  the cursor's hash.
- One more reader, `mail::inbox::lines_from(comm_home, from, env)`, returns the `msg` of every complete line from one
  sender across every `inbox/*.jsonl`, in each file's order, the inboxes in file-name order, one inbox read at a time
  under the same shared lock. It moves no cursor, writes no registry entry, creates no inbox and names no handle (it
  creates each inbox's lock sidecar, as a poll does). It reads the inboxes the folder's listing names: one not there
  at the listing is not read, and an absent `inbox/` folder reads as empty. A held lock or any read error of a listed
  inbox (a stray directory named `x.jsonl` included, and an inbox listed and gone by its read, since a skipped inbox
  could let a line be filed twice) fails the whole read
  (`an_inbox_listed_and_gone_at_its_read_fails_the_whole_read`); any other lock fault is logged and that inbox is read
  unlocked. It is a blocking read (up to 3 s on a held lock), so an async caller runs it on a blocking thread.
- Unread mail is a line past the cursor that is a JSON object whose `to` is the handle and whose `from` is not; a
  broadcast copy (`to` empty) is shown at the next poll and never counted. One rule counts (`mail::cursor::counts`), for
  the wake, the end-of-turn check and `sotd comm unread`.
- The message is read only through `comm-poll.sh`, never pasted, so it is marked read once and never reads as the
  owner's own words.

Waking:
- An idle row with unread mail is woken within seconds by its own box's daemon, which types one fixed line,
  `[sot-comm] you have mail: run comm-poll.sh`, and Enter, at a free prompt (`wake`): every 2 s it looks, and it types
  one line per new batch and one more if the mail is still unread ten minutes later. The daemon does this, not the
  window, so a closed window leaves no row deaf and several windows do not type twice. A Windows box's daemon holds its
  own link to the hub, so its rows receive with the window closed.
- Mail filed to a session is activity in it, whatever the wake then does: each look tells the row when its newest
  counted line was filed (`Scan::filed`, `Workspace::note_mail`), first thing and for every capsule row with a declared
  handle, one the wake cannot type into included. Rows owns what it means for the window's recent order (its
  Activity, with the limits and tests); the filing itself tells rows nothing, since the process that files is often not
  the daemon that holds the row.
- What a wake types into: only a Ready capsule row running Claude Code whose screen is a free prompt and holds still:
  the cursor at the start of the main input line, the prompt glyph and its no-break space with nothing but blanks
  after it (a dim cell reads blank: Claude Code draws its suggestion dim), that line alone between the input box's two
  rules, the agents panel (if any) on main, and every row through the box's lower rule unchanged for 1.5 s; and no
  `stop_at` mark under a minute old on its entry (its Stop hook is running). The pane's width is not asked: a line
  wider than the box wraps, as Claude Code draws it (measured on 2.1.312: inline up to 512 bytes, each further row
  indented two columns, a break dropping its run of spaces or falling inside a word longer than a row), and the gate
  before Enter reads it across its rows (`screen::holds_wrapped`).
- How a wake attaches: as a watcher over the row's socket that takes the pen once, with an empty write as soon as the
  first frame reads free and before its hold, and types only while it still holds it (the capsule contract's
  guarantees 6 and 7: one driver, and a headless client takes the pen once per run). A window that was driving is demoted by it and takes the pen back on its next key
  (`fe_attach::a_demoted_window_types_again_after_a_wake`), which refuses the wake's typing: a key typed after the take
  never has the wake line after it, and one typed before the take reaches the screen inside the hold
  (`comm_wake::keys_typed_between_the_wakes_last_read_and_its_typing_get_nothing_appended`). A window key frame that
  reaches the row after the take and before the window has read its demotion is refused with nothing written, and the
  window takes the pen back and sends those bytes once (the capsule's guarantee 7,
  `fe_attach::a_window_key_refused_because_a_wake_took_the_pen_is_sent_once_after_taking_it_back`); that retake
  makes the wake's own typing, if it has not yet gone, refuse. Limit: a key a person types between the wake's text
  and its Enter, or the input a window held while its row connected (the frontend contract's held input; the row's box
  reads empty meanwhile, so the wake can type) and sends on a later Enter, lands after the wake line. The Enter the
  wake owes is refused (the pen is the person's, `EnterRefused`) or withheld (the box is more than the line); it stays
  owed (`enter_owed`) and is never sent while the box is more than the line, and it ends as any owed Enter does, below.
  The person sees `[sot-comm] you have mail: run comm-poll.sh` at the head of their line, and their next Enter sends
  both as one message; held bytes that end in a CR (an Enter pressed before the screen was live) send both at once.
  Nothing a person typed is lost or sent apart from the wake line. The window is the gate's echo wait, tens of
  milliseconds, up to `OP_BUDGET` for a slow echo. The wake cannot see a person's keys that have not reached the row,
  so this stays open. The size of the terminal stays the window's through a wake (the capsule's guarantee 6), so a
  person can change it while the wake reads and types. The row then sends the wake's copy the screen at the new size, so
  the gate before Enter reads the box where the program drew it, and a wake or a page's reply typed before the size came
  gets its Enter (`comm_wake::an_answer_is_sent_when_a_window_sizes_the_terminal_right_after_it_is_typed`). Limit: a size
  that changes during the hold, the 1.5 s before typing, is a screen that moved, so nothing is typed. A wake, and a
  page's reply that is held, are tried again at a later tick; a reply confirmed on the window's bar is not held: it is
  refused with `moved during the hold`, and the person sends it again.
- What the log says of a wake: that it typed, and with how the box stood (`screen::shape_of`: counts, no word of it); a typed line that did
  not show alone; and, once per run of refusals and after a minute of them (`refused_for`), the reason with the box's shape. Nothing that a person
  typed into the session is in it (server's guarantee 15, which has the rule and its tests).
- What a wake never touches: a dialog, a menu, a working session, and a person's unsent text. Text a person typed is not
  dim and is not free wherever the cursor sits, on one row or on several (a draft that wraps or holds a newline puts
  the cursor's row out of the box's one line), so the wake types nothing into it, appends nothing to it and sends no
  Enter for it. Enter goes only after a fresh read shows the wake line alone in main's input box; a box that holds
  anything else gets nothing. On Windows, typed text directly after the glyph also passes when it is exactly the
  supplied line: the console host sometimes repaints it in the no-break space's column. The same exact-content check
  serves the typed gate, the owed Enter and the restarted daemon's boot look, and the typed gate for page replies
  through `wake::type_if_free` (`screen::tests::a_windows_10_repaint_without_the_separator_holds_the_typed_line`).
- A Claude session whose mail no wake was typed for is told. The refusals above stand, and a stray character left in a box
  (or a dialog, or a screen the free test cannot read) leaves the session deaf to mail with nothing to show it, so a Ready
  session at rest (the registry entry carries no `floor`: no turn runs) with unread mail for which the daemon has typed
  no wake for `WITHHELD_AFTER`, two minutes, without a break is marked, whatever refused the wake. The mark does not
  ask why. The tick keeps one time per handle, `Streak::unwoken_since`: the first tick that finds the session at rest
  with unread mail and the wake refused sets it, and it is cleared by a typed wake, by the mail being read (the
  streak ends, and so does a refusal that finds it read), by a turn starting (a refusal with a turn running does
  not count, since the end-of-turn check reads the mail), by the row not being Ready (its session ended or its agent
  restarts: `row_ended`), and by nothing else; a tick that reads nothing (the row not typeable that tick) changes neither the time
  nor the mark. So a draft cleared while a turn ran and a new one typed later count from the later refusal. The
  tick sets `Workspace::mail_withheld` to the reason of the wake's latest refusal, in the daemon's memory only, so
  a restart starts the count again and the mark returns two minutes after it. Two minutes, because a prompt being
  written is not a stray key. Rows' listing carries it on the one `mail_waits_for_prompt` field the Codex mark uses
  (the window's `[mail waits]`, the same tag, since to a person it means the same: this session has mail it will not read
  by itself, go to it) and the reason as `mail_withheld_reason`. `sotd status` names the session with the reason in
  words (`wake::reasons::REASONS`, the one table from each reason the wake can return to what is the matter and what to
  do: text unsent in the box, send or clear it; a dialog or a menu or a draft of more than one row, answer it or send
  or clear the text; a screen the daemon cannot read as a prompt, look at the session; and so on), and lists it in its
  JSON as `mail_withheld`. `reasons_tests.rs` reads the wake's own sources for every reason it returns, so a new or
  renamed reason cannot pass unsaid. A send still says only `filed` and nothing is typed. Limits: a refusal for a
  dialog and one for a draft of more than one row are the same reason to the wake (`not in an input box`), so
  the words name both; on Windows every dim suggestion reads as a draft (a standing limit above), so a session
  showing one is marked with the draft's words for text no one typed; a session whose end-of-turn check cannot read the mail is not
  covered, since a turn running never counts; a hub older than this build, reading a newer computer's list, tells
  the mark as the Codex one (no released version reads the field yet). Test seams read by the daemon:
  `SOT_TEST_WITHHELD_AFTER_MS` for the bound and `SOT_TEST_WAKE_TICK_MS` for the tick, read once per process, inert unless named.
  Tests: `wake::tests::{unread_mail_at_rest_with_no_wake_typed_marks_the_row_with_the_latest_reason,
  a_turn_running_or_the_mail_read_ends_the_count, a_tick_that_reads_nothing_leaves_the_count,
  a_row_that_ends_loses_its_mark_and_its_count, a_turn_runs_when_the_entry_carries_a_floor}`,
  `wake::reasons::tests::every_reason_the_wake_returns_has_words_and_every_entry_is_a_reason`, the list's
  `a_ready_session_the_wake_has_withheld_its_mail_from_is_marked_with_the_reason`, the poll's
  `the_wakes_withheld_mark_alone_refreshes_the_list`, status's
  `a_session_whose_wake_was_withheld_is_named_with_the_wakes_reason`, and through the daemon's real tick and a real
  `sotd status` process `comm_wake::a_session_at_rest_with_unread_mail_and_no_wake_typed_is_marked_whatever_refused_the_wake`
  (one daemon, six rows together: a one-character draft, a wrapped draft, a draft with a line break, a dialog and a running turn; not before the bound, not while a
  turn runs, gone after a turn starts, after the mail is read and after the wake is typed, and counted again from the
  next refusal). Not seen: a live session or a window (docs/defects.md: WAKE-WITHHELD-BY-TEXT-IN-THE-BOX-UNSHOWN).
- Rows' dialog tick reads the screen through `wake::screen::dialog_of`: with no main input box, a dialog's own footer
  identifies it in the last 30 rows after trailing empty or space-only rows are dropped. Its summary search uses those
  same rows, so a first-run dialog drawn at the top of a tall pane is still read.
  A main input box normally means no dialog; the exception is a line containing `Not logged in · Run /login` under
  its lower rule, which returns `claude: not logged in; run /login in this row`. Output above the box never supplies
  that notice. This stays in `dialog_of` so one reader identifies the main box and what waits on the person; the
  wake's free-prompt test does not change.
- Beside `dialog_of`, `wake::screen::startup_of` reads a Claude row's start for rows' trust restart
  (`rows/run/trust_restart.rs`, called from the dialog tick): `MainBox`
  when the main input box shows; `TrustDialog` when a dialog's rows hold a `Quick safety check:` line and an option
  `Yes, I trust this folder` (after a cursor mark and `N.` if any; the numbered form is synthetic, no capture shows
  it) followed by nothing
  but the dialog's footer, and no option `No, continue without these
  permissions`, the trusted-folder form a restart cannot clear (read from bundle strings, never seen drawn); else
  `Neither`. Fixtures: the Windows 11 and two Linux captures.
- The same attempt serves rows' `page.reply` through `wake::type_if_free`: the given line passes the same free-prompt,
  1.5 s stillness, fresh Stop-mark and run-fenced text/Enter gates. `screen::prompt_of` takes that line for its
  exact-content check; the wake supplies `WAKE_LINE`. A page reply requires an empty box and never completes an
  existing line, even the exact offered line. Unlike a wake, it keeps no owed Enter. A direct reply a busy row holds
  (rows' `page_reply::release`) gets one more attempt on each tick, one a row, after the mail checks, under the same gate and
  per-row exclusion; mail sends stay unqueued.
- One typing per row in this daemon: `attempt.rs` holds the state folder in a process-wide set from before attach
  through client shutdown, for both callers and for Enter-only wakes too. Contention returns `not_free` with
  "another typing on this row", without attaching. Other rows remain independent, and RAII releases the entry on
  every exit. A boot look refused by contention stays pending until it can read the box. `attempt_tests.rs::a_typing_attempt_owns_the_row_until_it_ends` and
  `tests/comm_wake.rs::a_page_reply_and_a_wake_never_type_at_once` prove the guard; the latter suite also observes two
  concurrent replies and an unsent reply left untouched by later wakes. Unreadable Stop-mark bytes refuse a reply.
- Windows Codex polls at startup, at Stop and on a queued request. A clear, compaction or resume
  uses the pinned, read-only `--again` bootstrap. SessionStart and UserPromptSubmit bind the root
  conversation. Windows has no marker. A Ready row without a current binding gets `not_woken_by_mail`.
  The listing advises a prompt and a check of `/hooks`. Restart cannot provide a binding.
  The list uses the observer's run and the queue takes the run from the live Ready probe. The UUIDv7
  is minted just before each agent starts. The same open handle must supply both the binding and a
  write time strictly after that start millisecond (`read_regular_after`). No run, an older file, a
  sharing refusal or an unreadable time leaves the row unbound. Neither a reset nor a contending spawn
  stamps a file. Clock steps, coarse timestamps or a writer that sets its own time can defeat this
  comparison. The probe and queue are separate, so a stop or switch after the probe can race a request.
  Windows `windows_queue` uses the launch resolver's absolute program and leading arguments in the
  project folder. It keeps the daemon's Codex home and removes `SOT_*`, `SOTD_BIN`, Codex thread and
  session IDs and the nesting list without regard to case. It passes no session flags. The help
  check (`queue --help`, success with `--thread` and `--message` on stdout) and the queue command
  below use `Signal::output` under one ten-second deadline. Failure before the request is a definite
  refusal. After it starts, even status 69 is unclear unless the acceptance rule below holds.
  Linux tests `windows_queue_help_and_request_share_one_deadline` and
  `only_the_ccx_launcher_can_prove_no_request_with_status_69` exercise both rules with a stand-in
  held at each step while the test moves the clock (`windows_queue_with`), and a launcher-shaped error. The hosted `tests/codex_windows.rs` exercises the installed hooks, refusal, receipts, a second row and
  process tree cleanup at timeout and daemon exit with a stand-in. Whether the real Windows CLI leaves
  another process behind, and when a stored request runs there, remain unmeasured.
- A Codex row is never typed into for mail (`wake/codex.rs`): a composer that reads empty on the served screen can
  hold a person's paste (measured on Codex 0.171.0), so no screen test is safe there. A Ready capsule row running Codex,
  with unread mail by the same rule as any row, is asked through Codex's own queue instead, even with no window open. On Unix the
  daemon runs `ccx --queue <id> '[sot-comm] you have mail: run comm-poll.sh'` once. `ccx` is the launcher the row's
  leg runs, found by agents' one rule (`agents::argv::agent_argv`), and the mode is agents' guarantee 10: the launcher
  resolves the binary and its home as it does for the leg and execs `codex queue --thread <id> --message <line>`. The
  folder is the row's. The environment is the daemon's without the nesting variables, which is what a leg inherits
  before its row's pairs: the same login (a Codex row has no named account) and no mail identity or selection of the
  row's. `<id>` is the conversation the row's session last named in its binding file (`<state>/codex-thread`, agents'
  guarantee 7). On Unix that file is removed as each leg starts and a row reads Ready only once its leg has lived 2 s, so an
  id read from a Ready row's file is that run's own. The wake reads the file only for unread mail (to see whether mail
  already asked for now has another conversation, and once after the Ready check before a request); rows' listing reads
  it too, through the same bounded read, for Ready Codex rows without a `selection-hook` marker
  and to check the interrupted session ID on a row at rest. The file is read only as a regular
  file of at most 64 bytes and never waiting (platform's `read_regular` after a check that the name is no link): a
  fifo, a device, a directory, a link or a longer file at that name is no binding and costs the look nothing. The
  link check and the open are two steps, so a name replaced by a link between them is read through it (about one
  read in a hundred while the name flips, measured in review); what is read is still a regular file of at most 64
  bytes, and the row's own session can write any id there itself, so nothing is gained by it. A file
  that is absent, is one of those, or holds anything but one conversation id runs nothing: the mail stays unread for
  the row's next poll, and the daemon says so in its log once per unread episode, never per look; for a Unix leg with no marker the line's reason says its agent started without Ship of Tools' Codex hooks, that `sot-fe restart` starts it again, and that it then has them only if this computer's install starts Codex with them (`wake/codex.rs`, `UNHOOKED`; the line's own words, "no conversation to ask", are the same, and a test counts them). A row that is not
  Ready is asked nothing and nothing is logged.
  One request per unread episode. What was asked is in the tick task's memory (the handle, the conversation, the
  inbox's line count then). After a request Codex acknowledged, and after one whose outcome is unclear, nothing more is
  queued until every unread line is newer than that count (the mail it announced was read and more came) or the binding
  names another conversation. There is no reminder: two requests to one conversation were two turns in the
  measurement. Accepted is Codex's own line `Queued message <id> for thread <id>.` on stdout with status 0, naming the
  conversation asked for. A definite refusal is one that happened before Codex's queue command ran, so it stored
  nothing. Unix examples include no launcher, an installed launcher whose text lacks the mode (never run: it would read the flag as nothing
  and start a session; the test is of the file's text, `--queue)`, so a `ccx` of a person's own that wraps the
  installed one is refused at every interval with only the daemon's warning, and any file at that name holding the
  text anywhere, a comment included, is run with the three arguments), or the launcher's own status 69 with its `ccx: no queue:` line (no binary, or one whose help
  names no queue command with both options). It is tried again no sooner than 600 s, whatever mail comes. Everything
  else is unclear: the bound, a signal, a start that failed, any other status, a status 0 without that
  acknowledgment. The CLI's own errors remain unclear, including its refusal of a conversation that has had no prompt yet (measured on Codex 0.177.3 in an isolated program: `no rollout found for thread id`).
  The command is a contained child (containment's `Signal::output`) with a bound of 10 s for the launcher and the
  command together; at the bound its whole tree is asked to end and the outcome is unclear. Each row's look runs on a
  blocking thread the tick never waits for, so a command that hangs holds no other row's wake; once the daemon's child
  signal has fired none starts and one in flight is ended.
  Limits: an acknowledgment says the request is stored, not that it ran (measured: an open session took one 3 to 10 s
  later, left a visible draft unsent, and took one queued during a turn after that turn). The memory dies with the
  daemon, so a restarted daemon asks once more for mail still unread, and a request that runs after its mail was read
  by hand costs one poll that finds nothing. A working row is asked too: the look reads no screen, no work-state and
  no Stop mark, so mail that arrives during a turn is asked for at once, the end-of-turn check then makes the session
  read it, and Codex then hands over the queued request as one more turn, a poll that finds nothing, with the whole
  conversation as its input; that is one extra turn for each unread episode that begins during a turn, and it does
  not repeat (the extra turn files no mail, and a further request needs further mail). A request to a conversation the person has left waits there: between a
  switch of conversation and the session's next hook the binding names the one just left. A row whose plugin hooks did
  not run names no conversation and is not woken.
  After a matching root Interrupt, Codex 0.177.3 accepts a request but holds it until a subsequent turn
  completes. The listing checks the interrupted session ID against `wake::codex_binding` and reports
  `mail_waits_for_prompt` for the matching Ready session at rest. This changes neither the queue request nor
  the sender's `filed`. A second request could cost another turn. See docs/defects.md, CODEX-MAIL-WAITS-AFTER-AN-INTERRUPT.
  The separate Unix restart condition is `wake::codex::not_woken_by_mail(state_dir)`, true when the state folder has no `selection-hook` marker
  (agents' `selection::leg_hooked`: `ccx` writes the marker only for a leg launched with the row's hooks, and the
  producer removes it before each leg) and the binding names no conversation. The marker is read first, one `stat`. Every
  Codex leg that was running before its computer moved to a daemon that sets the binding variable is such a leg for its
  whole life. Rows' listing sets `WorkspaceListEntry.not_woken_by_mail` for a Ready Codex capsule row for which it holds,
  and the window's Sessions mode shows `[not woken by mail]` after the row's phase tag; a send's result is not changed
  (decision 0031). A Codex leg whose hooks never run but whose marker exists is not marked; the wake's log is its one
  sign. A leg launched with the hooks is marked until `ccx` stamps its marker, which it does only just before it execs Codex (after the join, the context, the handoff line and a probe of Codex's help), while the row reads Ready 2 s into the leg's life: a slow start is listed marked, and by `sotd status`, for that time. The daemon keeps when the agent started (each start is a run whose id is a UUIDv7, minted just before the agent is forked, which the observer hands to the row's phase cell and the cell keeps) but does not compare it with the clock, and no age bound is built, so this is a limit, not a rule. A restart of a hooked session marked in that window ends the leg before Codex has started (the producer removed the old marker and binding, and the marker is stamped immediately before Codex is exec'd), so no conversation is lost, at the cost of one more start; and the success line's look at the mark again can read the mark in the same window. A request while an approval question is open, and one to a
  conversation later resumed by its id, remain unmeasured. Mail has woken a live row after a completed turn
  (docs/defects.md: CODEX-WAKE-QUEUE-LIVE). Unix tests: `wake/codex_tests.rs` (the
  command's arguments, folder and home; the definite refusals; the unclear outcomes; the bound and the tree; the fired
  signal; the decision, and that it reads the binding only for mail already asked for; the binding, with a fifo, a
  link, a directory and a long file each answered at once) and `tests/comm_wake.rs`:
  `mail_asks_a_ready_codex_rows_conversation_once_and_types_nothing` (the stand-in session records every byte it is
  sent and draws a free prompt, so a wake that typed would fail it),
  `a_codex_row_that_names_no_conversation_is_asked_nothing_until_it_does`,
  `mail_to_a_codex_row_that_is_not_ready_asks_nothing` (a row never started whose folder holds an id),
  `a_codex_queue_refused_before_it_ran_is_not_tried_again_for_newer_mail` and
  `a_codex_queue_that_hangs_holds_no_other_row_and_ends_with_its_tree_at_the_bound` (over the hold point
  `comm.wake.codex.queue`); the mark's fact is pinned by `wake/codex_tests.rs`'s
  `a_leg_without_the_hooks_or_a_conversation_is_not_woken_by_mail` and its listing by `comm_wake`'s
  `a_codex_session_that_names_no_conversation_is_listed_not_woken_by_mail_until_it_does` and `rows/ops/list_not_woken_tests.rs`'s `only_a_ready_codex_session_with_neither_marker_nor_binding_is_marked`.
- A busy session needs no typing: its end-of-turn check (the Stop hook, through `sotd comm unread`) does not let a turn
  end while unread mail waits, once per remainder (Reading's tick rule). A busy Codex row is still asked through its
  queue (the limit above). The Linux `comm_cli` fixture runs the shipped Codex prompt and Stop commands around a
  directed send and one poll. A writer holding the inbox lock lets the turn finish, and the next turn sees the unread mail.
- A session outside any row, every server session included, has a handle and an inbox and is never woken; it sees mail
  at its next turn, and after ten idle minutes a send to it fails as "no live session". No per-session watcher,
  listener, bridge or Monitor exists.

Isolation:
- Users on one computer never see each other. Everything messaging writes is its user's alone: the comm folder's
  entries are 0700 and 0600 (`sotd comm` runs under umask 077, and a join closes what an older release left open,
  refusing a folder that is the root, the home or a git checkout), and on Windows the profile's access list. Every
  connection `sotd comm` makes reaches only a daemon of its own OS account (`connect_own` for a socket or pipe, ssh for
  the hub) and says hello first; a refused hello is `FAILED` with the daemon's words.

Nested agents:
- A subagent uses no mail: on Claude Code a `PreToolUse` hook on Bash (`comm-subagent-guard.sh`, `sotd comm
  subagent-guard`) denies a command that runs an installed comm script when the hook input carries `agent_id`, which
  only a subagent's does. Codex has no such hook: there the rule is an instruction.
- Another agent started inside a session (`codex exec`, `claude -p`), and anything it starts, has no mail identity:
  every command that reads, sends, joins or stamps first walks the process's ancestors (`identity::layers`) and refuses
  when more than one agent lies between it and its row's capsule, or the top of its tree outside a row, or when the
  ancestry cannot be read in full. On Linux the walk reads `/proc`, on macOS `ps`, on Windows the native process
  snapshot joined to the Git Bash process table its wrapper passes (`SOT_COMM_MSYS`), since an MSYS program that execs
  another leaves no live Windows parent.
  The installed hook test records calls in place under a
  ConPTY supervisor. It checks a foreign row is refused before the owning row stamps its turn.
  A row id from the environment alone cannot establish ownership.
- On every platform a refused Codex hook exits zero. `sot_codex_hook_gate` can print only a
  `systemMessage` warning. The warning grants no identity, model context or decision. No refusal
  writes a stamp, binding, heartbeat tick or mail cursor. Disabled or malformed events can skip the check.
  `sotd comm require-agent --codex-hook <session>` runs the ordinary ancestry check. On refusal,
  `cli::door::codex_warning` claims the row and conversation with one atomic directory creation.
  The winner keeps the refusal code (1 nested, 2 unknown ancestry or wrong row). Another refusal
  returns 3 so its hook stays silent. A passing check removes that mark and keeps status 0.
  A restart alone keeps the mark. Each new claim sweeps older marks to keep 64 across the comm home,
  including the new one. Eviction lets a later refusal warn again. If storage fails, hooks still
  refuse and can warn repeatedly. An older binary ignores the option and can also repeat the warning.
  Missing or unusable ids use `unknown`. The format is in `comm/PROTOCOL.md`.
  `agents/tests/test-hook-commands.sh` covers all seven scripts, a nested agent, a different capsule,
  recovery, simultaneous SessionStart commands and failed storage. `cli/door_tests.rs` checks the sweep.

The registry:
- Every registry write is one read-decide-write under the registry lock on a fresh read (`registry::lock::acquire`: a
  file naming its holder, made by a hard link; a holder proved dead on its own machine is reclaimed through one marker;
  any other is never forced, and the bounded wait fails naming the holder and the recovery), written to a synced temp
  file and renamed. A read retries an NFS stale handle three times; a writer never reads an unreadable registry as
  absent and never repairs it. Daemon readers share those fresh bytes: `try_read_comm_agents` returns an agents
  object or an error (missing/unreadable file, malformed JSON or absent/non-object agents), which the page queue
  reports as a failure. The window's existing `read_comm_agents` wrapper deliberately turns a failure into `None`.
- A join writes the whole entry, except that a join of the same row (equal host, row id and root) keeps that row's
  open question, read as rows' reduction reads a question alone (`state` blocked, `summary` the text, `status_at` as it
  was); nothing else of the old entry is kept (`join::tests::
  a_join_of_the_same_row_keeps_its_open_question_and_nothing_else`).
- A full session start (`comm-session-start.sh`, a leg's bootstrap) waits for each lock take of its join up to
  `cli::start::START_LOCK_WAIT`, 40 s, or `SOT_LOCK_WAIT_SECS` when that is longer, not a join's 10 s: in a computer's
  boot, holders slowed by every row starting at once kept the lock 18 to 28 s each, and the starts that gave up left
  their sessions with no handle. For a row's session the waits of the start total 105 s, two takes of 40 s, the status
  join's 15 s and `agent.join`'s 10 s, inside the two minutes an agent's shell call gets; a holder that keeps the lock
  past the bound still fails the start, named. Limits: the total is of the waits only, so the joiner's own slow holds
  of each take add to it; a session outside any row clears its handle with up to three `agent.join` calls of 10 s first
  (30 s more, 125 s in all), and can exceed the two minutes; a raised `SOT_LOCK_WAIT_SECS` raises it too. Tests:
  `cli::start::tests::a_session_start_waits_for_a_live_holder_past_a_joins_bound`,
  `a_session_starts_wait_is_forty_seconds_or_the_variable_when_longer`; the second take's wait (`join::joined`) is not
  pinned by a test.

The install (0.7.0):
- The formats do not change: the inbox line, the cursor, the registry and its fields, the registry lock's record, the
  inbox lock and `inbox-lock-manager`, the self file and `comm.file` on the wire are what 0.6.6 reads and writes. So a
  session on the 0.6.6 scripts and one on `sotd comm` share one comm folder and send to each other. A hub and a linked
  box on the two versions carry no mail between them: the link's hello is refused for its protocol (0.6.6 is 3, 0.7 is
  4), and a send across it answers `FAILED`, never `filed` (docs/defects.md: HUB-LINK-CROSS-LINE-MAIL), so linked
  computers move to 0.7 in one sitting. While the install publishes the new files (seconds), an old
  script that loads the new library, or the reverse, can fail; it prints `FAILED` or an error, never `filed`.

Owns: the comm folder (`~/.sot-comm`, or `$SOT_COMM_HOME`): `inbox/`, `read/`, `self/`, `hook-warnings/`, `chat/` (the chat listener's lock folder, 0700, made by `home::chat_dir`; one lock per comm folder), `registry.json` with its lock
and markers, `inbox-lock-manager`, and in `state/` the end-of-turn check's tick files; the address-book fields of a
registry entry (`host`, `workspace_id`, `repo`, `root`, `expertise`, `status`, `joined`, `last_seen`, `stop_at`); the
op `comm.file`; `agent.send` until the frontend pass (the window's notification op, kept beside `comm.file` only
so a frame that names a handle is refused as mail, `mail_requires_comm_file`; it is the window's concept, and that pass
takes it); the wake; `sotd comm` and the wrappers in `comm/mail/`
and `comm/registry/`, the shell door `comm/lib/comm-lib-sotd.sh`, and `comm-subagent-guard.sh`; the messaging skills
in `comm/adapters/`.

Calls in: every session through the wrappers (`comm-send.sh`, `comm-poll.sh`, `comm-context.sh`, `comm-join.sh`,
`comm-leave.sh`, `comm-list.sh`, `comm-relay.sh`, `comm-session-start.sh`), whose names, arguments, output words and
exit codes are kept; rows' work-state scripts and hooks and the agents' CLIs through the shell door
(`comm/lib/comm-lib-sotd.sh`): `sot_comm VERB`, which runs `sotd comm VERB` (the spawn: `registry put|del-provisional|touch`,
`derive [--agent claude|codex] [--claim]` (the child's kind, so an unnamed Codex child is given the Codex handle;
Claude when omitted, and a Claude child's spawn passes no `--agent`, so an older sotd serves it as before; pinned in
`door_tests.rs` and `agents/tests/test-spawn-remote-no-local-row.sh`), `slug`; the despawn: `registry del`, `self-slot`;
the spawn, despawn, probe and three comm test suites:
`ensure-home`; ccx: `handoff-line`; the Stop hook: `unread`, `stop-mark`, whose locked write returns 3 when rows proves the Codex event predates the owning turn), and three functions kept because many
scripts call them and tests stand in for them: `sot_require_agent` (the spawn, despawn, probe and worktree scripts,
`comm-status.sh` and its two hooks; the heartbeat test stubs it), `sot_registry_read` (the spawn, despawn, probe,
worktree status and sync scripts, `comm-status.sh`, the turn auditor and both hooks; the probe test stubs it) and
`sot_require_routable_identity` (`sot-nav.sh`, the bootstrap, the comm matrix). `sot_canonical_path`, which runs no
sotd, stays beside them for the spawn; rows (`edit_entry`, `read_comm_agents`,
`remove_comm_agents_for_workspace`, `stamp_last_seen`, `last_joiner`, `dialog_of`); the server (`handle_comm_file`,
`handle_agent_send`, `Links`, `record_at_boot`, the wake's `run`, the hub link's `run`), the chat's filing (`chat/mail.rs`: `file_comm` with the expected row, and `admit_entry` for the recipient's liveness), the chat's start read of which channel posts were filed (`lines_from`, called from `chat/mail.rs`), the registry lock's `POLL` (a const assertion holds the chat's `FILE_GAP` at four of them or more); the chat's owner calls them for live posts, and the chat's lock folder (`home::chat_dir`, which makes the comm folder whole and then `chat/` private, so chat never creates the comm folder itself).

Calls out: rows, from the wake and the shared typing attempt (`bound_handle` and the headless attach client); agents, from the wake of a Codex row (`argv::agent_argv` for the launcher, the nesting scrub list and the binding file's name); the package page's target puts the
wake in the `sotd` binary beside the op table, so messaging's own crate calls no rows code, and until the crates exist
the wake lives in `wake/` here. From the rest: rows over the wire and through its script (`agent.join`, and
`comm-status.sh join` after a join); topology (the relay endpoint, `dial_and_call`, the ssh recipe);
platform (the declared host, the machine id, the kernel locks, `connect_own`); containment (`Signal` for every child).

Does not: decide a row's work-state (rows'); type anything of its own but the wake line and its Enter (rows supplies a confirmed page line to the shared attempt), and nothing at all into a Codex row; resolve the Codex binary or its home (the launcher's); carry anything but mail on
`comm.file` (the window's notifications ride `agent.send`); queue or retry a send; read a subagent's mail.

Platforms: one implementation on all three. Linux reads the mount table for the lock manager (`nfs4 <export>` with
`local_lock=none`, `local <machine-id>` on a local disk) and `/proc` for the walk; macOS and Windows are always
`none@<machine id>`, one machine's own lock, and macOS walks with `ps`; Windows' wrappers run under Git Bash and pass the
MSYS table, and paths compare with `/c/...`, `C:/...` and `C:\...` as one spelling and without case. The wake's
no-break-space requirement remains off on Windows (`NBSP_ON_WINDOWS`). Screens from a Windows 10 computer (build
19045) and a Windows 11 computer show that at rest the no-break space survives the console host on both. After typing,
Windows 10 sometimes drops it and paints the typed text directly after the glyph; the typed and exact-line completion
checks accept that row on Windows only when it holds exactly the supplied text. Windows 11 woke a row 13 times out of
13; the Windows 10 failure was seen twice. The empty-box, free-prompt and dialog tests are unchanged. Without the
no-break-space requirement, what keeps a person's unsent text untouched on Windows is the rest of the free test:
anything but blanks after the glyph, after a plain space
or after the ASCII `>` reads not free (`screen::tests::a_draft_reads_not_free_wherever_its_cursor_sits`, which runs the
Windows reading on every system). What it costs there is the dialog side: a dialog input drawn as a glyph and a space
can read as the main box, so on Windows "never a dialog" rests on the dialog reader and the box's rules alone, unproven
for Windows dialogs (docs/defects.md item WAKE-WINDOWS-READ: at-rest screens confirmed on Windows 10 and 11, the Windows 10 typed repaint
accepted; the dialog gap remains).

The environment: comm's identity and commands read variables only from an `Env` value they are given (`sot_platform::host::env`),
one snapshot taken at `sotd comm`'s entry and at each daemon-side entry (`handle_comm_file`, the hub link, the boot
record); nothing in comm writes the process environment. The daemon-side wrappers that rows and the server call
(`read_comm_agents`, `try_read_comm_agents`, `remove_comm_agents_for_workspace`, `edit_entry`, `stamp_last_seen`) snapshot the process at their
call and pass it to their `_in` form. The wake's test points (`comm.wake.tick`, before a tick looks at any row, `hold`, `final_ok`, `typed`, where the wait for the typed line's echo begins, `done`, `codex.queue`, where a Codex row's look is about to run its command, and `looked`, which counts a tick's decision for a row so a test proves an absence over two of them) go through platform's hold tool, and so do mail's: `comm.inbox.wait`, where a filing's lock wait has begun, `comm.registry.wait`, where a try of a held registry lock is over, and `comm.link.up`, where a link's hello was answered.

How long a process stands still decides none of these tests but a few: `comm_wake` and two `hub_link` tests hold the daemon's clock (platform's
guarantee 16), so a budget passes only when the test moves it, a stand-in draws or goes on when the test releases it, and
a test whose lock nothing holds tries it once (a wait of 0, `TestHome`'s default). The few left are in `docs/defects.md`,
WAKE-AND-MAIL-TESTS-RACE-A-FIXED-TIME.

Tests: every comm unit test builds its own `Env` (`test_home::TestHome::env`) and passes it, so none writes the
process environment and none needs a lock for one; a test that starts a child sets the child's environment on its
`Command`. The one lock left, `registry::lock::TURN_TESTS`, guards no variable: the registry lock's turn is
process-wide, so another test's hold of it counts inside a test's bound, and every test that takes the lock, rows'
included, holds it for its life: for write when what it asserts rests on a take or a refusal within a bound under
10 s (`TestHome::exclusive`), for read otherwise (`TestHome::new`, whose commands wait the default 10 s). Under test `sot_comm_home_in` refuses a comm folder not beneath the temporary folder: it names the path and the test on stderr and aborts the run, which no caller can swallow, so a test that forgets its `SOT_COMM_HOME` stops the run with its name (the unit tests were run one by one under both settings: `SOT_COMM_HOME` set outside the temporary folder, and unset with `HOME` outside it) (`sot_comm_home_tests::a_test_resolving_a_comm_folder_it_did_not_make_aborts_by_name`, in a child process). The guard covers the `sotd` unit tests, not the integration suites. Limit: a test that reads the process environment without `paths::ENV_TEST_LOCK` is stopped only when no guarded test holds `SOT_COMM_HOME` at that moment; otherwise it reads that test's temporary folder, so it never reaches a folder outside the temporary folder either way (`docs/defects.md`, COMM-GUARD-RACES-ENV). One unit test per guarantee, `cargo test -p sot-backend comm::` (each named in the pass's result); the
integration suites `comm_wake` (a real daemon and capsule row: a free prompt is woken, a draft, a dialog and a working
row are not, and a Codex row is asked through its queue and never typed into), `comm_file`, `comm_send`, `hub_link` and `comm_cli` (the wrappers and `sotd comm` on a scratch home);
`comm/tests/interop-066.sh`, run by hand on a build host, for the 0.6.6 scripts beside this build in one comm folder,
and on two hosts at once for concurrent sends into one network folder; `comm/tests/shapes.sh`, run by hand on two build
hosts sharing a folder, for the three shapes in use (a row, a worktree session, a server session with no daemon), each
mailing an echo row and reading its reply.

Unbuilt: a sender's notice when a row keeps refusing the wake (docs/defects.md item M3B-SENDER-NOTICE); compaction support (docs/defects.md item COMPACTION-SUPPORT, a feature).

## Folders
- `mail/`: delivery: the append and the lock manager (`inbox.rs`), the cursor and the unread rule (`cursor.rs`),
  `comm.file` (`filer.rs`), the hub's linked daemons (`links.rs`) and a box's link to the hub (`hub_link.rs`),
  `agent.send` (`relay.rs`, `bus.rs`).
- `registry/`: the registry's reads and writes (`registry.rs`), its lock (`lock.rs`), and the Windows ancestor walk
  (`ancestors.rs`, also `sotd ancestors`).
- `identity/`: who the calling process is: the context (`context.rs`), the self file, the derivation, the paths in one
  spelling, and the agent-layer walk (`layers.rs`).
- `cli/`: `sotd comm <verb>`: send, poll, join, leave, list, session start and the shell door's verbs. `list` shows
  this computer's registry and, on a computer that reaches the hub over ssh (a window's), the hub's rows by declared
  handle, from one `workspace.list` through the relay sends use (bounded at 15 s; a hub that does not answer is one line
  saying so; sessions on the hub outside any row are not listed), so a session finds a hub handle instead of guessing
  one (seen in use 2026-11-01: a guessed handle mailed the wrong session). Tests: `cli::book::tests::{
  only_a_computer_that_reaches_the_hub_over_ssh_lists_the_hubs_rows, the_hubs_rows_list_each_declared_handle_and_say_why_when_none}`.
- `wake/`: the wake tick, the screen reading and the one attach.

## Start here
A send: `cli/send.rs`, then `mail/inbox.rs` `file_frame`. A read: `cli/poll.rs` and `mail/cursor.rs`. Who am I:
`identity/context.rs`. The wake: `wake/mod.rs` `check_row`.
