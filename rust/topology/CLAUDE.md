# rust/topology: topology (contract, drafted)

hosts.toml declares which computers exist, and everything a process needs to reach one is derived from it in one place:
the endpoints, the ssh login, the window's link that carries a computer's control, pages and rows over that one
login, the relay and pin units (the exceptions are the
limits below: two launcher and installer inputs, the shell clients' copies, a literal path in `sync`, and the
no-argument bridge's endpoint). The library half is the
crate `sot-topology`; the daemon's half (`sotd topology`, `topology.set`, `sotd status`, `sotd same-version`, `sotd
stdio-bridge`, the dial) stays in the `sotd` binary under `rust/backend/src/topology/`, because it needs the roster,
rows and the lease record, which are not crates yet (pass 5c moves the op table into the binary and gives each service
a handler with an explicit context). The crate depends on `sot-protocol` (wire), `sot-platform` (which holds the
local connectors and the `Client` trait) and `sot-capsule` (the capsule's `Endpoint`, which the lane client implements); `sot-protocol` depends on platform alone. The crate starts no child
the daemon owns: the daemon half of `sotd` depends on `sot-containment` and starts its ssh through it (guarantee 5), and
the one start the crate makes itself, the window's link (`Link::start`), is the named exception there. Nothing re-exports it.

## Guarantees
Each states what the rest may rely on, the mechanism it rests on and the limit it has. The Tests section holds the test
of each.

1. **hosts.toml has one grammar and one search order.** `locate` is `$SOT_HOSTS`, else `<config dir>/hosts.toml`
   (`sot_platform::host::state_dir::sot_config_dir`); `load` reads it (through `sot_platform::host::read_regular`, at most 1 MiB, regular files only: a planted FIFO, directory or oversize file is an `Err` naming the path and not a wait, though a regular file on a hung network mount still blocks in the OS; a missing file is `Ok(None)`) and `parse` is the only reader of its text
   (`lib.rs`; the daemon's store, the monitor's roster, the CLI and the window call these, or `read_hosts`, the same bounded read; only `sotd install`'s `heal_old_hosts` reads the file on its own).
   Exactly one `hub`, which names a listed host with `daemon = true`; a section name is a plain host name; an unknown
   top-level key or section, a duplicate key and a malformed line are errors naming the line; an unknown key inside
   `[host.<name>]` is a warning collected on the `Topology`, not an error. A duplicate key is refused within a section,
   and a `[monitor]` label is refused when any earlier `[monitor]` header gave it. A monitor target (an empty one is
   its label) must not begin with `-` (ssh would read it as an option). Limits: the reader is a subset of TOML
   (strings, booleans, integers, comments), not the `toml` crate; a `[monitor]` target is otherwise any string, since
   it may be `user@host` or an alias; `serialize`, which every edit writes through, is a canonical rewrite, so a
   `topology.set` drops the file's comments and any unknown host key a hand edit added.
1a. **The chat's hub admission reads the current parse.** `rust/backend/src/chat.rs` `is_hub` calls `sot_topology::load_in` and admits only an `Ok(Some)` whose `hub` is this computer; it takes nothing from `TopologyStore` (which keeps an earlier parse after the file is gone) or `comm_topology_hub` (which accepts a missing file). No grammar or routing change. Test: `chat_tests.rs` `only_hub_reads_chat_credentials_from_platform_config`.
2. **Writers of hosts.toml exclude one another, and `topology.set` and `sync` never replace a newer version.** The
   hub's daemon applies an edit (`topology.set`) only where its own loaded file names itself the hub (`not_hub`
   otherwise), and holds `TopologyStore::edit_lock` from its read to its confirming re-read: an in-process mutex and a
   lock file beside hosts.toml (`hosts.toml.lock`, the platform's kernel lock, which fails closed after its bounded
   retry with `io`), so two edits, in this process or another, neither lose an update nor share a temporary file (each
   write goes to a temporary name of its own and is renamed). It re-validates `serialize`d text through `parse` before
   it writes and fires `topology.changed` once through the re-read a hand edit takes, also when it refuses the edit.
   On a box that is not the hub, `sotd topology sync` fetches the hub's file, and replaces the local copy under the
   same lock only if the copy still equals the text `sync` read before it fetched (`publish_synced`); a copy that
   changed meanwhile is kept and sync says so. A hub that holds no file is nothing to sync, and no failure, on a box
   that holds none (a pair, guarantee 9); a box that keeps a copy says so and keeps it. The far command itself says that
   there is no file (its own exit status, not the words of `cat`). A first copy is taken only where it lists this box and,
   on a box the file gives a window (`frontend`), where ssh here logs in by the name the file gives the hub, asked with one
   more login when that name is not the one the file was fetched by: every dial of that window goes by that name, and the
   refusal names the `Host` entry that mends it. A box with no window dials nothing by that name and is not asked. Limits:
   that the computer ssh reaches by that name is the hub is not checked, so a pair whose ssh has another computer under it
   is moved onto that one (docs/defects.md: PAIR-TAKES-A-FILE-WHOSE-HUB-NAME-IS-ANOTHER-COMPUTER); a hand edit is a writer outside the lock the daemon only notices
   (at its next re-read, by size and modification time, never a watcher); the rename is not fsynced; whoever reaches
   the daemon's socket may send `topology.set` (the server's peer check and hello are the only gate); a file that is
   currently invalid is refused and the last good parse is kept; `sync` fetches the literal path
   `~/.config/sot/hosts.toml` on the hub, not the hub's own `locate` answer. A `sync` whose ssh fails says why: ssh's own
   words for a refusal (`BatchMode=yes` ends a missing key, a password prompt and an unknown host key at once), the
   command `ssh -o BatchMode=yes <hub> true` for an ssh that ends silent, and for a run that reaches `SSH_LOGIN_BOUND` that
   the login may not sign in to the hub without being asked, never only that a bound passed (`fetch_hosts`).
3. **A name that reaches ssh from the Rust tree is checked, and no shell runs on this end.** `SshRecipe::new` refuses a
   target or a host outside `[a-z0-9][a-z0-9._-]*` (so none begins with `-`); the argv is built, never a string a local
   shell parses, and the remote command is one argv element. `sotd topology sync --hub` takes a plain host name, a
   monitor target cannot begin with `-` (guarantee 1), `sotd stdio-bridge --host` takes a plain host name, and the
   Windows launcher checks `SOT_HOST_NAME` and `SOT_HOST` against the same grammar (`Test-SotPlainHostName`, run by
   the launcher suite `test-launcher-leases.ps1` in release-gate.yml). The grammar has one owner,
   `endpoint::is_plain_host_name`, and one twin in each place that takes a host name before a `sotd` can be asked:
   `install.sh`, `install.ps1`, `render_remote_launch` (`scripts/lib/sot-daemon.sh`), `Test-SotPlainHostName`
   (`scripts/sot-hosts.ps1`, which the launcher, the shutdown, the shortcut and the manifest scripts ask),
   `_sot_is_plain_host_name` (the comm library, whose `sot_ssh_bridge` asks it itself) and the tests' `on-host.sh`. Each
   twin's own suite gives it names to refuse, a list of its own, so that they agree beyond those names is not proved.
   `sotd install` refuses a `--backend`, `--hub` or `-Hub` outside it with the options, before it writes anything, and,
   before it writes the install, one typed at its question and a recorded one the window would dial by: the name in a Unix
   launcher, and on Windows the record's `hub` where there is no `hosts.toml`. Any other recorded `hub` is only an argument
   of `sotd`, which refuses it itself: `sotd install` writes it back as it was, `install-manifest.ps1` drops it. Limits: the far end's shell parses the one remote
   command string (the PATH prelude and `sotd stdio-bridge [--host <h>]`, with the host already checked); a
   `[monitor]` target may be `user@host`, is held only not to begin with `-` (guarantee 1), and reaches ssh as one
   argument and no shell.
4. **Every ssh the Rust tree starts turns connection sharing off.** `SSH_OPTS` carries `ControlMaster=no`,
   `ControlPath=none`, `ControlPersist=no` (a command-line option wins over `~/.ssh/config`), so no master forks away
   from the tree its owner ends; `SshRecipe`'s bridges, `sotd topology sync`, the monitor's sampler and the installer's
   probe start from that list, and the hub's relay command line (`relay_command_line`) spells the same three. Limits:
   the shell client's bridge (`comm/lib/comm-lib-client.sh:237`) deliberately asks for `ControlMaster=auto` and
   `ControlPersist=600`, so the shell clients are outside this guarantee; the relay command line omits
   `ConnectTimeout`, and the relay service has no login bound of its own (systemd's `ServerAlive` pair ends a wedged
   network, nothing ends a login that is merely slow).
5. **A window has one login per dialled computer, and nothing else it does starts one.** `Link::start` is the window's
   only start of an ssh login (`SshRecipe`'s argv, `kill_on_drop`) and of a connection to a hub's relay socket: its
   control connection is the link's channel 0, and every page connection and every lane dial is a channel opened on it
   (`LinkHandle::open`), never a login. Mechanism: `Link::start` is in clippy's process-spawns group, and its one caller
   in the window (fe-net's `connect_and_run`) carries the allow; the lane client and the page proxy have no start of
   their own. The daemon's own logins (the hub link, `sotd topology sync`,
   `dial_and_call`) build their command with `SshRecipe::command` and start it through containment; the monitor's
   sampler and the installer's probe build theirs from `SSH_OPTS`. Limits: a relay route also costs the hub one login to
   the far computer per window (the relay service's, systemd's); the daemon's logins are not the window's; a window that
   dials one computer under two dial keys has two links; a login that is merely slow waits `SSH_LOGIN_BOUND` for its
   `link.hello` answer.
6. **A link's end ends every channel, and a channel opens only on a link that is up.** The channel table lives under
   one lock with the link's state (`link/table.rs`): an open on a link that is down fails `LinkDown` at once and sends
   nothing; the link's end (its input's end, a broken rule, `SILENCE_BOUND` of silence, the end of channel 0 on either
   side, or the `Link`'s drop) marks it down and wakes every waiter under that lock, so every reader of a channel gets
   the bytes already queued and then `LinkDown`, every writer and every open in flight `LinkDown`. A host's
   `LinkHandle` is up only between its control session's accepted hello and that session's end (fe-net writes it), so
   a refused hello opens nothing. Limit: bytes handed to ssh but not yet delivered are lost with the link; nothing
   resends them (an `input` in flight is reported unknown by the capsule's client).
7. **A lane dial is bounded and typed.** A local dial goes through `connect_own` (only an endpoint this OS account
   serves) and its fixed `CONNECT_BOUND` retry budget, which an attempt in progress finishes; its handshake is bounded
   separately (2 s) and cancellable. A link dial opens a channel and runs the handoff hello and `lane.connect` on it, the
   open and the handshake within one `LINK_REPLY_BOUND` (10 s), which holds no login. `lane.connect` refusals stay
   typed (`Refused` ends; `Unreachable`, `Undetermined` and `LinkDown` retry in the caller, `LinkDown` after `link_up`;
   a channel the router refuses is `Unreachable`). A daemon's own answer, a refusal included, is returned as given. The
   lane identity is the daemon's own report (`lane.connect`'s `pid` and `created`, bound only by the hello the dial
   runs over the stream); nothing here re-verifies it, so the dial trusts the daemon it reached. Limits: the link
   bound covers the far daemon's start of a row and the link's round trips, so a link slower than that reads
   `Unreachable` and is retried on the caller's pace; the handshake's bound holds through the stream's own cancel.
8. **An attach is one dial, and so one channel and no login.** A row has one socket, so a remote attach makes one
   `lane.connect` on one channel of the host's link; none is parked for a later dial, and a channel the router refuses
   is the dial's error with no second try inside it.
9. **Endpoints are derived by one function each and never guessed.** `local_endpoint` is `$SOT_SOCKET`, else
   `$SOT_BACKEND_LABEL`'s session socket, else the local label's (`sot` on Unix, `local` on Windows, never a literal);
   `plan`, `dial_endpoints`, `relay_endpoint` and `relay_socket_path` give every other endpoint from a parse and the
   asking host, and `relay_host_for_path` accepts only exactly a generated relay path of a plain host name, so a
   window that reaches a relay socket locally still treats its daemon as remote. Which computers this one dials is
   answered in one place, `dial_topology`: this computer's own `hosts.toml` where there is one, an invalid one an error
   and one that leaves it out a plan that fails; with no file, the `pair` of the ssh alias its install was given (the
   server the hub and the one daemon, this computer a window), so one line, `dial <alias> ssh:<alias>`. `sotd topology
   plan --hub <alias>`, which both launchers read with the alias they give the sync, `sotd status --hub <alias>` and the
   installer's check of a pair (`install/pair.rs`, its endpoint from `dial_endpoints`) all ask it, and a file always wins over the alias. An alias that is no plain host name, or
   is this computer's own name, is refused. The alias need not be the server's host name: it names the dial, and the
   window shows what the daemon calls itself. A path a unit or an ssh login names
   is derived on the box that owns it. Limits: `relay_socket_path` trusts its caller's host name (`sotd stdio-bridge
   --host` refuses a name outside the grammar before it derives a path); `sotd stdio-bridge` with no argument takes the
   local label's socket and ignores `$SOT_SOCKET` and `$SOT_BACKEND_LABEL` (docs/defects.md: SYNC-HOSTS-PATH-LITERAL); the scripts spell the labels at
   several sites (`docs/ownership.md`), which the Rust side cannot enforce; `plan` and `sotd status` run by hand on a
   pair's window's computer with no `--hub` say there is no `hosts.toml` and name the option, since the alias is kept by
   the install (its `sot-launch`, or `install.json`'s `hub`), not by topology; a pair has no monitor list, its two
   daemons, where the window's computer runs one, carry no mail between them, and a third computer needs a `hosts.toml`;
   a server that gains a file leaves a pair as it was, dialing the alias, until the file lists the window's computer and
   ssh there knows the hub by the file's name for it (guarantee 2), and says so at each start and install; a computer
   that took the file dials by it alone, so an ssh entry removed later is not mended by the alias; a `sotd` older than
   0.7.7 ignores `--hub` on `plan` and says there is no file.
10. **A unit sotd writes starts only where hosts.toml gives it.** `sotd.service` carries a `ConditionHost` pin of the
    hosts that run sotd (`daemon` or `frontend`, `sotd_hosts`), the reverse tunnels' template and each relay socket one
    of the hub; with no hosts.toml `sotd.service` is pinned to the host whose install wrote it (`install_pin`). A pin
    matches the kernel hostname exactly or followed by a dot and a domain. `apply` writes the pins first and stops
    before any enable if one cannot be written. Limits: a box whose hosts.toml name differs from its kernel hostname
    is not matched (`SOT_SELF_HOST` is not seen by systemd); the pins' effect under real systemd condition evaluation
    is tested in `rust/backend/tests/unit_pin.rs`; the generated relay socket units still carry an
    `[Install]` section, so `systemctl --user enable` and `disable` change a link in the home that every host shares,
    which the pin does not stop (the boot-start rule of `sotd.service` has not been applied to them; docs/defects.md: UNITS-WITHOUT-LINKS).
    `sotd status` names a host declared only `frontend` as `own, not dialed` in its daemon column
    (`own_not_dialed` in JSON): its own daemon is part of the role, while the status probes still follow
    `dial_endpoints`. This describes the declaration, without claiming a liveness probe of that daemon.
    `sotd status` adds `; hub link: no link since ...` to the DAEMON cell of a computer that the hub's `version.query`
    lists as holding no link, and prints below the table this computer's own `hub link: down since ...` line from its
    own daemon, asked once (its probe's answer where it was probed, a dial of its own only for a computer no probe covers); `--json` carries them as `own_hub_link` (the report's) and `hub_unlinked` (the row's). Messaging's contract (`rust/backend/src/comm/CLAUDE.md`) has the words and the limits.
    A probe whose connection ended before the first byte of the daemon's hello reads `no daemon answered on that computer
    (the connection closed before any reply)`. Behind the hub's relay socket that is every way the far end can fail to
    answer: the bridge finding no daemon, which is by design and the usual cause, but also a changed host key, no
    route to the computer and a refused login; so the words say that a daemon is usually not running there, that the
    others close the same way (the ssh server answered in some of them, which is why the words claim only that no daemon did), and that the reason is in the relay's journal, `journalctl --user -u
    'sot-host-relay-<host>@*'`, whoever gave it. Where this process ran the ssh child itself, the child's last stderr
    line, the bridge's or ssh's, follows the codec's words and is shown as it came; the dial waits for the end of that
    stderr, for at most 2 s, which only a process the child left holding it uses up (`dial.rs`, `ended_hint`). A
    connection that ended partway through a hello and a timeout keep their own words. The words come from the one
    function `unreachable_words`, so the table and `--json` say the same. Limit: it reads the dial's error text,
    pinned by a test built from the codec's own error.
    `sotd status` ends each row with one more column, `UPDATE`: what that row's daemon says of its own update in its
    `version.query` answer (`DaemonVersion.update`, wire guarantee 16; the state is distribution's, `scripts/CLAUDE.md`
    under Update), printed in the wire's one text, `UpdateState::line`. A daemon that answered without the field, one
    built before it, reads `not reported`; a row whose daemon was not asked or did not answer reads `-`. It is the last
    column, so a long reason only lengthens the row's tail, and the five columns before it and the last line are where
    they were; `--json` carries the state as this sotd read it in `daemon_update` (parsed, bounded and written again,
    so a later daemon's phase reads `other` and keys this build does not know are gone), null for every other row. The
    words of a ready update name that row's computer, never the reader's. A reason comes from files and from a child's
    output on another computer: the wire's reader turns every control character of it into a space, so it adds no row
    and moves no cursor (the test below reads a newline and an escape sequence from the wire). Limits: the column says
    what each daemon answered at this probe and nothing of a host that runs no daemon of its own or is not dialed from
    here (a window-only computer's update is not in the table); a cause can hold a path of that computer; the columns
    are joined by single spaces and this one holds spaces, as CLIENTS does, so the seam before it is not marked.
    Below the table and before the last line, `sotd status` prints one line for each Codex session a daemon lists as not
    woken by mail (`WorkspaceListEntry.not_woken_by_mail`, rows' guarantee on the list; messaging's fact): `<host>: <slug>
    is not woken by mail: its Codex agent started without Ship of Tools' Codex hooks, so mail waits for its next turn;
    sot-fe restart <slug> on <host> starts it again in a new conversation` on Unix, in each daemon's own order.
    For `codex_terminal_only` on the reporting host, the line says no conversation is bound for this run
    and advises a prompt and `/hooks`. A slug comes from
    that computer's daemon, so each control character of it is a space and it adds no line. `--json` carries each host's
    slugs as `not_woken_by_mail`, an empty list where there are none and for a host with no daemon answer. Limits: a
    daemon older than the field lists none, so its sessions show no line (the window's mark needs the same daemon), and a
    computer with no `hosts.toml` prints no table without `--hub` (guarantee 9), only the shared line below and exit 2, where the Sessions mark is the only sign.
    Each host's interrupted Codex sessions with `mail_waits_for_prompt` get their own lines after its restart
    advice, in list order, with the same control character rule. Each line advises typing a prompt in the session.
    JSON carries those slugs in `mail_waits_for_prompt`, empty when none were reported. A list entry with `mail_waits_for_prompt`
    and a `mail_withheld_reason` is a session at rest whose unread mail has had no wake typed for two minutes (messaging's
    contract, Waking), not an interrupted Codex one: its line is `<host>: <slug> has unread mail and no wake was typed for
    it in two minutes: <what>. <what to do>`, from the one table of the wake's reasons (`wake::reasons`), after the Codex
    lines of that host, and the JSON lists it under `mail_withheld` as `{slug, reason, words}` instead
    (`mail_waits_for_prompt` then holds the others only). A reason this build does not know is said as it came, with
    `Look at the session.` See `status_tests.rs::a_session_whose_wake_was_withheld_is_named_with_the_wakes_reason`.
    See `status_tests.rs::interrupted_sessions_get_prompt_advice_without_a_restart`.
    One more line, after those and before the last, is this computer's daemon's `shared.status` line, and `--json` carries it as `shared`; shared's guarantee 19 owns the words and the limits.
    Test `rust/backend/src/topology/status_tests.rs`:
    `each_row_ends_with_its_update_state_and_an_older_daemon_reads_not_reported` and, for the lines of sessions mail
    does not wake, `a_daemon_that_lists_a_codex_session_not_woken_by_mail_gets_a_line_naming_the_restart`; against a real daemon,
    `rust/backend/tests/status_integration.rs` reads a phase in `daemon_update`.
11. **Every `systemctl` call topology makes is given a wait budget, and a stuck manager is a named failure.** Each call
    runs through `sot_containment::process().output` with `SYSTEMCTL_BOUND` (30 s) and fails `did not exit within`
    that bound; `apply` collects each unit's failure and runs the rest, `refresh` collects all but a failed reload and
    redoes every step at its next run, and the daemon's refresh at start runs on a thread nobody waits for, started only
    once the daemon holds its lock, so a start that loses the lock (it exits `EXIT_SEAT_HELD`, which the unit does not
    restart) runs no `systemctl`. Limits:
    the bound is containment's budget with its limits (the child is created before its wait starts, and the timeout
    cleanup reaps without a wall-clock ceiling: `rust/containment/CLAUDE.md` guarantee 4), not a strict 30 s return; it
    is per call, and a complete CLI refresh makes `2 + 3N` calls for N enabled relay hosts (inventory, reload, and
    reset, show and restart per host; the start adds the MainPID probe), so a manager that answers the first and
    stalls the rest can cost minutes (a manager that answers none fails at the first call); `apply` is a dry run unless
    `--yes`. A missing user bus environment fails a call at once, and a manager that accepts and never answers fails it
    at 90 s, systemd's own bound (measured on systemd 255 and 259); the reported relay-socket hang of over two minutes
    is not reproduced and its cause is not established (docs/defects.md: RELAY-SOCKET-HANG). The tunnel family's enabled instances are read from `list-dependencies default.target`, never `list-unit-files`, which on systemd 249 lists only the template, so a hub with every declared tunnel enabled has an empty `apply` plan (`enabled_tunnels_are_read_where_list_unit_files_shows_only_the_template`).
12. **`sotd stdio-bridge` adds nothing to the stream unless its first frame is `link.hello`.** It connects through
    `connect_own` to the local label's socket (no argument), to the hub's relay socket for a plain host name (`--host`)
    or to a local endpoint a caller on this box names (`--endpoint`), and puts nothing of its own on stdout. The forms
    whose endpoint is local (no argument and `--endpoint`) then read the caller's first line (at most
    `MAX_ENVELOPE_BYTES` and one byte more without a newline, or what came before the end of input, within 10 s, else
    exit 1): a `link.hello` makes the bridge the far end of a window's link (guarantees 14 and 15), the connection
    already made its channel 0; any other line is written to the endpoint unchanged, byte for byte, and the copy starts.
    `--host` never routes (its endpoint is a relay socket, where a connection is a login) and copies from the first
    byte. The copy carries bytes both ways unchanged until either side reaches EOF, and the bridge exits 0 on a clean
    end and 1 on a failure. Limits: it copies until EOF, not for a bound (its caller, ssh or a systemd unit, owns the
    lifetime); a failure usually prints one stderr line, but a host name that contains a newline prints several, and
    the two copy directions can each print a diagnosis; the no-argument form ignores `$SOT_SOCKET` and
    `$SOT_BACKEND_LABEL`; a caller of a local form that says nothing for 10 s is ended (the daemon's own bound on a
    first frame is the same); its integration suite is Unix-only.
13. **Flow control is per channel, so a stalled channel never stops the control channel or another channel.** The
    link (`link/`) keeps each channel's queues and credit under one lock with the link's state (`table.rs`). Each
    direction of each channel has a credit of `WINDOW` (256 KiB) granted at open; a sender writes a channel's data only
    against its credit, in blobs of at most `CHUNK`; the receiver queues a channel's bytes in a queue its credit bounds
    and returns credit, a chunk at a time, as its consumer reads. The link's one reader therefore never waits on a
    consumer, and its one writer (`io.rs`) serves the link ops first and then the channels with data and credit in
    turn, one chunk each. A consumer that stops reading holds at most `WINDOW` bytes of its channel at each end; its
    producer then waits. A peer that sends beyond its credit, a blob over `CHUNK` (refused on its declared length, before
    a byte of it is read), credit beyond the window, an open out of order (the window numbers its opens one after
    another, so every number up to the highest opened was opened) or a frame for a channel never opened ends the link
    (logged once); a frame for a channel already closed is dropped; the open past `MAX_CHANNELS` (channel 0 counted) is refused
    `too_many_channels`. Limits: the bound on another channel's wait is not one chunk but the bytes already in flight
    inside ssh and TCP, at most the sum of the open channels' credit (n x 256 KiB), so on a 1 MB/s link with two bulk
    channels a keystroke can wait about half a second; `MAX_CHANNELS` bounds the queues at 64 MiB per link in the worst
    case; a channel's throughput is at most `WINDOW` per round trip.
14. **A closed window ends its link and every channel within one bound.** Dropping a `Link` ends it, kills its ssh
    child (`kill_on_drop`) or closes its relay connection; the far router reads the end of its input, ends the link,
    every channel and every local connection it made, and exits 0, and the daemon sees each channel's connection end
    as it would any client's. A window killed outright leaves its ssh login with its input closed, which ends the same
    way. Either end also ends a link that brought it no byte for `SILENCE_BOUND` (90 s); channel 0's 30 s ping keeps a
    live link inside it. Whatever ends a link ends every copy over it, whatever the copy waits on: the router's
    channels are tasks its reader owns, dropped with it, and a page's copies select on the link's end, so a local
    connection or a browser that stopped reading is closed too. The router exits when its link ends even while its
    input stays open and silent (it lets its runtime go without waiting for stdin's read, which nothing can cancel). Limits: on a live network the end takes about one round trip; on a dead network it takes up
    to 90 s at the far end (the router's silence rule) and up to ssh's `ServerAlive` 45 s at the window's; sshd's own
    session cleanup is the far system's.
15. **Users stay separate by their own ssh identities; the router adds no path between accounts.** The far sshd
    authenticates the login with the user's own key; the router runs as that account; each channel's connect is
    `connect_own`, which connects only to an endpoint this account serves (platform's guarantee); the daemon admits
    each channel's connection by its OS peer and its hello, as any connection (the server's guarantees 3 and 4). What is
    checked per channel: the account at the daemon's accept, and the hello. What is not: which window or which key
    opened the channel (the hello's host and account are declarations, as today), and any process of the same account
    on that computer may still connect to its daemon directly, as today. The router reads no channel byte.

## Copy diagnostics
Each far-router channel pump writes one `sot::router_copy` record when it ends, including cancellation with its
link: channel id, the first copy direction to finish (`link_to_daemon` or `daemon_to_link`, or `cancelled` when
neither finished), bytes accepted by each opposite writer, both direction results and the overall result. Partial
writes in the direction cancelled by its peer are counted too; these counts are local writes, not proof of remote
receipt. `elapsed_since_copy_start_ms` starts when this router's pump begins, after its local connection and channel
are ready; it is independent of the window's attach-attempt clock. Copy and shutdown errors log at info; a clean
end or cancellation without an error logs at debug, since page connections use these channels too. No copied bytes,
frame payload, page secret or lane token is logged, and the stream, half-close and cancellation behavior is unchanged.

`sotd stdio-bridge` initializes a stderr-only subscriber for routing (it returns before daemon logging starts), using
`RUST_LOG` when set, otherwise only these records at info, and the page-secret redacting writer. On a direct SSH route
the window mirrors these stderr records into its own log while the link is live, preserving info/debug and naming the
route, and they never replace the last stderr line that names a dead login.
On a hub relay route stderr belongs to the hub's per-connection `sot-host-relay-<host>@*.service` journal
(`StandardError=journal`); read it with `journalctl --user -u 'sot-host-relay-<host>@*'`. A directly run bridge emits
the same records on its stderr. Clean records require debug enabled at the router and, for mirroring, the window.
The production pump's counts, clean/error levels and live stderr forwarding are exercised by
`link/tests.rs::a_router_copy_end_names_direction_counts_and_result`.

## Owns
hosts.toml's grammar, search rule, edits and status table; this box's own endpoint, the label, `slug` and the plain
host-name grammar; the ssh recipe, `SSH_OPTS`, `SSH_LOGIN_BOUND`; the link runtime (`link/`: the channel
table, the reader and writer, `Channel`, `Link`, `LinkHandle`, the router's `serve`, `connect_local` and `adopt`,
`LINK_REPLY_BOUND`, `SILENCE_BOUND`, and the window's link login); the lane dial
`DaemonLaneEndpoint`; the unit text sotd generates (the hub's relay socket, service and command
drop-in per relayed host, the pins), the tunnel and relay unit names, and `apply_plan`'s convergence; in `sotd`:
`TopologyStore`, `topology.set` and `topology.changed`, `sotd topology`'s verbs, `sotd status`, `sotd same-version`,
`sotd stdio-bridge`, and the one-shot `dial_and_call`.

## Calls in
`sot_protocol::{op, Frame, Kind, HelloReq, HANDOFF_ROLE, LaneConnectReq, LaneConnectRes, codec, child_lines}` (wire);
`sot_platform::host::{state_dir, env, inherit_none}` and `sot_platform::identity::{challenge, peer, exchange}`;
`sot_platform::transport::{Client, TransportError, connect_own, socket_unix, pipe_win}`, `sot_capsule::endpoint::Endpoint`;
`sot_protocol::ops::link` (the link's payloads and constants); serde, tokio (oneshot, process, time, io), interprocess
(the link's local streams), tracing (the link's end). In `sotd`: `sot_containment::{process, Signal, Contained, ContainedStd, guard_pid}` and the
server's roster and rows for `topology.set`.

## Calls out
The window (`rust/frontend`): `Link`, `LinkHandle`, `LinkRoute`, `Channel`, `connect_local`, `SshRecipe`,
`DaemonLaneEndpoint`, `relay_host_for_path`, `is_plain_host_name`, `local_endpoint`, `session_socket_path`, `slug`,
`SSH_LOGIN_BOUND`; the daemon: `load`, `parse`, `plan`, the unit text, `SshRecipe::command`, and in `sotd
stdio-bridge` the router (`link::router::serve`, `adopt`, `connect_local`); the monitor reads `Topology::monitor_targets` and `SSH_OPTS`; the installers
read `SSH_OPTS` and run `sotd topology pin|plan|sync` and `sotd same-version`.

## Does not
Hold a connection beyond one dial except the window's link (fe-net owns each `Link` and the daemon's hub link its
own; the lane client keeps its streams), decide when anything ends (lifecycle), start a daemon child
outside containment except through the named exceptions, run a shell on this end, decide who may send `topology.set`
(server's admission), or interpret a daemon's replies beyond the lane handshake.

## Platforms
Same on all three except: `endpoint.rs` (a Windows named pipe `\\.\pipe\sot-<user>-<slug>` and the label `local`; a
Unix socket under the runtime directory and the label `sot`), `connect_own` (Unix: the listener's account; Windows: the
pipe server's account at identification level), the unit text, pins and `sotd topology apply`, `refresh` and the
refresh at start (Linux with a user manager; elsewhere they report no manager or do nothing), and `keep_no_descriptor`
(Unix only; Windows children inherit what std leaves inheritable, which is nothing).

## Tests
One per guarantee. Library paths are under `rust/topology/src/`; daemon-half paths under `rust/backend/src/topology/`.

| # | guarantee | test |
|---|---|---|
| 1 | one grammar and search order | `tests.rs`: `v2_parses`, `two_hubs_fail`, `hub_must_be_listed`, `v2_hub_must_be_a_daemon_host`, `unknown_top_level_key_still_errors`, `unknown_host_key_is_a_collected_warning_not_an_error`, `duplicate_keys_and_labels_fail`, `locate_honours_sot_hosts`, `a_monitor_target_that_reads_as_an_ssh_option_is_refused`, `a_monitor_label_repeated_under_a_second_header_is_refused` |
| 2 | one writer, serialized | `rust/backend/tests/topology_plan.rs`: `a_sync_with_a_server_that_holds_no_file_is_no_failure_of_a_pair`, `a_pair_takes_its_servers_file_only_where_its_window_can_use_it`; `cli_tests.rs`: `a_sync_ssh_that_waits_forever_says_what_to_check`, `a_sync_ssh_that_refuses_at_once_carries_its_own_reason`; `set_tests.rs`: `add_flag_remove_each_land_atomically_and_broadcast`, `non_hub_daemon_refuses`, `hand_edit_on_disk_is_picked_up_by_the_next_op_and_broadcasts_once`, `concurrent_edits_each_land`, `a_refused_edit_still_announces_the_hand_edit_it_noticed`; `cli_tests.rs`: `sync_replaces_only_the_version_it_read`, `sync_refuses_a_fetched_file_that_does_not_list_self`, `resolve_hub_prefers_the_local_copy_over_a_disagreeing_flag` |
| 3 | names checked before ssh | `ssh_bridge_tests.rs`: `recipe_rejects_a_leading_dash_in_either_half`, `recipe_rejects_grammar_outside_a_plain_host_name`, `argv_has_no_shell_and_the_stated_option_set`; `cli_tests.rs`: `sync_refuses_a_hub_that_is_not_a_plain_host_name`; the installers: `a_server_is_named_by_a_plain_host_name_or_the_run_is_refused` (`install/options_tests.rs`), `scripts/tests/installer-entry.sh`, `installer-apply.sh`, `test-install-entry.ps1` (Windows); the shell: `comm/tests/test-endpoint-gate.sh`, `scripts/tests/test-on-host.sh`; the launcher: `scripts/tests/test-launcher-leases.ps1` (Windows PowerShell 5.1, release-gate.yml, not run by the landing job) |
| 4 | sharing off | `ssh_bridge_tests.rs`: `argv_has_no_shell_and_the_stated_option_set`; `relay_units_tests.rs`: `relay_ssh_turns_multiplexing_off_over_an_ssh_config_that_turns_it_on` |
| 5 | one login per computer | `link/tests.rs`: `one_link_carries_control_rows_and_pages_as_channels`; the window's `net/transport/tests.rs`: `a_remote_host_costs_one_login_for_control_pages_and_rows`; `link/tests.rs`: `a_login_that_ends_before_its_answer_names_its_stderr_line`; `dial_tests.rs`: `a_dropped_dial_takes_its_ssh_tree` (the daemon's start is contained); the exception's reason is the clippy allow's; the release gate's pane-timing route counts one relay hop per window run (`ui/app/native_pane_tests.rs`) |
| 6 | a link's end ends every channel | `link/tests.rs`: `an_open_on_a_down_link_fails_at_once_and_sends_nothing`, `a_link_end_fails_every_channel_with_link_down`, `the_end_of_channel_zero_ends_the_link`, `an_abandoned_open_closes_the_channel_its_answer_opens`; `lane_client_tests.rs`: `a_link_dial_in_flight_ends_when_its_link_ends`; the window's `the_link_is_up_after_an_accepted_hello_and_down_when_the_session_ends`, `a_refused_hello_leaves_the_link_down` |
| 7 | bounded, typed dial | `lane_client_tests.rs`: `refusal_codes_map_to_typed_errors`, `a_silent_daemon_is_unreachable_within_two_seconds`, `a_link_dial_on_a_down_link_is_link_down_at_once`, `a_link_dial_opens_a_channel_and_reaches_the_daemon`, `a_silent_daemon_over_a_link_is_unreachable_at_its_bound`, `a_socket_another_account_listens_on_is_refused_by_the_lane_dial`, `a_full_foreign_backlog_ends_the_lane_dial_within_its_bound` |
| 8 | one dial, one channel | `lane_client_ownership_tests.rs`: `a_remote_attach_opens_one_channel_and_starts_no_login`, `a_refused_channel_is_the_dials_error_with_no_second_try` |
| 9 | endpoints derived once | `tests.rs`: `a_pair_plans_one_dial_to_its_alias`, `plan_lines_are_stable`, `relay_socket_path_is_a_sibling_of_the_relay_socket`, `only_the_complete_generated_path_is_a_hub_relay`, `a_planned_relay_dial_is_recognized_and_the_hubs_own_is_not`; `endpoint_tests.rs`: `session_socket_path_honours_xdg_runtime_dir` (the launcher's label has no behavior test here); `rust/backend/tests/stdio_bridge.rs`: `stdio_bridge_refuses_a_host_outside_the_grammar`; `rust/backend/tests/topology_plan.rs`: `a_new_pairs_launcher_opens_the_window_on_its_server`, `plan_hub_answers_only_where_there_is_no_file`, `status_hub_asks_the_computers_the_plan_dials` |
| 10 | pins | `relay_units_tests.rs`: `a_pin_names_each_host_and_its_domain_forms_only`, `unit_names_and_pin_paths`, `relay_units_carry_the_host_and_the_declared_path`; backend `relay_units_tests.rs`: `refresh_pins_the_daemon_and_the_tunnels`; `rust/backend/tests/unit_pin.rs` (real systemd condition evaluation, pin-write refusal); the `[Install]` limit has no test |
| 11 | bounded `systemctl` | backend `relay_units_tests.rs`: `a_hung_systemctl_ends_at_its_bound_and_says_so`, `refresh_writes_and_reloads_in_order`, `refresh_after_a_failed_reload_reloads_and_restarts_again`, `the_relay_probe_takes_its_tree`, `enabled_tunnels_are_read_where_list_unit_files_shows_only_the_template`; `rust/backend/tests/daemon_lifetime/guard.rs`: `a_start_that_never_takes_the_lock_refreshes_no_relay_unit` |
| 12 | stdio-bridge | `rust/backend/tests/stdio_bridge.rs` (every test there; the first-line rule: `a_link_hello_makes_the_bridge_a_router`, `a_plain_first_frame_is_forwarded_byte_for_byte`, `dash_dash_host_carries_a_link_hello_unchanged`, `a_first_line_past_the_bound_unterminated_or_crlf_is_forwarded_unchanged`, `no_first_line_within_its_bound_ends_the_bridge`) |
| 13 | per-channel flow control | `link/tests.rs`: `a_stalled_channel_never_delays_another_channel`, `data_beyond_its_credit_ends_the_link`, `a_blob_over_the_chunk_ends_the_link`, `a_frame_for_a_closed_channel_is_dropped_and_one_never_opened_ends_the_link`, `a_skipped_channel_number_ends_the_link_at_the_router`, `credit_returned_beyond_the_window_ends_the_link`, `the_open_past_the_cap_is_refused` |
| 14 | a closed window ends its link | `rust/backend/tests/stdio_bridge.rs`: `a_dropped_link_ends_its_router_and_every_daemon_connection`, `a_silent_window_ends_its_router_with_its_input_still_open` (the bound injected by `SOT_TEST_LINK_SILENCE_MS`); `link/tests.rs`: `a_silent_link_ends_at_its_bound` (both ends, the bound injected), `the_links_end_closes_a_local_connection_that_stopped_reading`; the window's `pages_tests.rs`: `a_link_end_closes_a_page_whose_browser_stopped_reading` |
| 15 | no path between accounts | `rust/backend/tests/stdio_bridge.rs`: `each_channel_is_admitted_as_its_own_connection`, `a_channel_to_another_accounts_daemon_is_refused` (Linux, root: skipped where `sudo -n` fails, run by the hosted Linux job) |

Windows- and macOS-specific arms run on the hosted runner of their OS (`endpoint_windows_tests.rs`, the Windows arms of
`dial_tests.rs`).

## Start here
`lib.rs`'s module doc for the grammar; `ssh_bridge.rs` `SshRecipe::new` for any change to an ssh login;
`endpoint.rs` `local_endpoint` for how a process finds its own daemon; `link/mod.rs` for the window's link and its
router; `rust/backend/src/topology/relay_units.rs` for
what `apply` and `refresh` do to systemd.

## Rules
- Read hosts.toml only through `locate`, `load`, `read_hosts` and `parse`; build an ssh login only through `SshRecipe`.
- The local endpoint is never the literal `sot`: on Windows the daemon's label is `local`.
- `relay_units.rs` (the unit text) lives in the crate, not the binary, because the backend's `relay_refresh` test calls
  `relay_command_line()` and `sot-backend` has no library target.
- A test build can give an `SshRecipe` a fixture command (`with_test_command`, under `cfg(any(test, feature =
  "test-handshake-bound"))`): every start the recipe drives then runs that program in place of `ssh` (the link's start
  and the daemon's `SshRecipe::command` alike). An ordinary build has no fixture command; `sot-backend`'s dev-dependencies and the window's
  `test-pane-timing` feature turn `test-handshake-bound` on.
