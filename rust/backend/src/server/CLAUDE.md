# rust/backend/src/server: server (contract, drafted)

The daemon's one listener, and the op table behind it. A connection is admitted twice, each in one place: by the OS
peer read at accept (`admit_peer`) and by its first frame, which must be a hello the daemon accepts (`admit_hello`).
Until then nothing is served. The hello's role then says what the connection becomes: a `handoff` role leaves for a byte
pipe or a lease after its reply (`hand_off`), every other role is a control session at once and its loop its one
writer (`serve_control`). The server stays inside the `sotd` binary: it is the binary's one table of ops and the only
caller of every service's handlers. The services do not name its modules: a handler takes what it may use as arguments the
server selects from the connection's `Services` (`context.rs`, carried in `Shared` of `dispatch.rs`), and the frame helpers they need (`HandlerOutput`, the
frame writes, the refusal frame, the byte pipe) are the wire's (`sot_protocol::reply`, `sot_protocol::pipe`).
Part of the server's subsystem, beside this folder: `main.rs` (sotd's entry), `clients*.rs` (the roster), `session.rs`
(the revision ring), `daemon_log/` and `paths.rs`.

## Guarantees
Each states what the rest may rely on, the mechanism it rests on and the limit it has. The Tests section holds the test
of each.

1. **One daemon per state root, while `run` is running.** `take_daemon_lock` takes `<state>/daemon.lock`
   (`sot_platform::host::try_lock_daemon`) at the top of `run` and holds it until `run` returns or the process ends (a
   kill included), so a successor never reads the registry while a predecessor still serves. A busy lock with a daemon
   answering on the socket refuses the start at once; with nobody answering it waits up to `daemon_lock_wait` for the
   predecessor, then refuses (`lock_daemon`); each refusal, `refuse_live_socket`'s included, exits `EXIT_SEAT_HELD`
   (lifecycle guarantee 6), and the daemon's relay-unit refresh starts only after the lock is held. On Unix "answering" means the listener returns a whole frame to a probe
   frame before one absolute deadline, `REPLY_BOUND` (`socket_answers`, `replies`): a listener that only completes the
   connect, as a copy of the old one held by a child between its fork and its exec does, is waited on, not read as a
   live daemon (docs/defects.md item SUCCESSOR-START-PROBE). Limits: the lock wait is checked between probes, so a turn can overrun it by the
   probe's own bounds (`CONNECT_BOUND` plus `REPLY_BOUND`); on Windows "answering" is a successful open of the pipe
   name, which proves no reply and can fail on a busy pipe; a daemon too slow to reply is waited on and the lock, not
   the probe, then ends the wait; a machine with no state root runs unfenced, with a warning; when `run` returns an
   error the lock drops before the terminal runs (`complete_main`, `lifecycle::shutdown::exit`), so a successor can
   take it while the terminal's cleanup still runs (a close that finishes exits without returning from `run`).
2. **A socket a live daemon answers on is not unlinked by a start.** `main.rs` calls `refuse_live_socket` before any
   start side effect, and `run_local` calls it before it removes a file at the socket path. The probe is `connect_own`
   within `CONNECT_BOUND`, then one frame and a reply (`replies`): a listener that replies refuses the start, another
   account's listener and a listener whose backlog is full (the connect gives up at the bound) refuse it too, and only a
   missing file, `ConnectionRefused`, or a listener that completes the connect and never replies (a dead predecessor's
   leftover, item 21) lets it start. A live daemon that is only slow to reply is fenced by its state lock, which a start
   takes before `run_local`. Limits: the fence is per state root, so two starts on different state roots and one socket
   path can both finish their probe before either unlinks, and one then unlinks the other's new socket; a start with no
   state root has no lock, and a live daemon too slow to reply loses its socket to it; macOS refuses a full backlog with
   `ConnectionRefused`, so there it reads as stale; on Windows a pipe leaves no file and the open of the name is the
   check.
3. **At accept, a connection of another account is dropped before a byte is read.** On Unix `admit_peer` (called from
   `run_local` through `dispatch_admitted`) drops a connection whose recorded effective uid is not this process's, or
   cannot be read (`same_account`). The uid is the account recorded at the connect, not the holder's current euid:
   credential transitions and descriptor transfers leave it unchanged. On Windows the pipe's owner-only descriptor
   decides (`bind_session`: protected, no inheritance on the descriptor's ACEs; the listener's handles are not
   inheritable either, interprocess's default). The account is the one fact the OS authenticates: the hello's `host`,
   `os_user` and `client_id` are the client's own declarations, checked for presence and for conflict (guarantee 4),
   never against the OS. The peer's process (pid and creation time) is read apart from
   the account and only a lease uses it: a peer of this account whose process the daemon cannot read (an
   administrator's ssh session on Windows; one that has ended on Linux) is served and cannot hold a lease. A
   window's link reaches the daemon as one connection per channel from the far router (`sotd stdio-bridge`, topology's
   guarantee 15), so a remote window's control, pages and rows are each admitted here as any connection; the daemon
   does not know they share a login.
4. **A connection is served only after a hello the daemon accepted.** A first frame that is not a hello request that
   parses and declares no blob, or that fails `admit_hello` (the protocol integer, the declared host and OS account
   present, the host's account record), gets one reply (`unauthenticated`, `protocol_mismatch`, `identity_missing` or
   `os_user_conflict`) and the close; nothing else is sent. A first frame that declares a blob is refused before a byte
   of the blob is read (`read_envelope`, `parse_first_frame`). Only `admit_hello` makes an `Admitted`, and
   `serve_control`, `hand_off` and `register_hello` take one, so no path from accept serves a hello that was not
   admitted. The first OS account a host says hello as holds it: a hello for that host as any other account is
   refused until the daemon restarts, the first account is still served, and a refusal changes no record, so one
   stray hello never locks a computer out (`Clients::admit_account`); connections already open are left alone. The accepted hello's reply (`handle_hello`)
   carries the session id and revision, `snapshot_pending`, `posts_plain_text: true` (chat's door escapes a post's text), `posts_as_person: true` (a person's chat post goes out under their own user token; `tests/selection.rs` asserts it), `keeps_page_slots: true` (it keeps a window's page place, `docs.open`'s `slot`; `tests/active_frontend.rs` asserts it), `takes_drawing: true` (this daemon reads a drawing in `selection.set`; `tests/selection.rs`, which asserts the flag where it connects as a window and shows a drawing read), `draws_pages: true` (it draws one over a page of a PDF; asserted in the same place), `serves_page_words: true` (`preview.get` answers `words` with a page's words, files' contract, preview; `conn_update_tests.rs`: `a_served_hello_says_the_daemon_serves_a_pages_words`, and `tests/selection.rs` asserts it beside the others), `takes_page_words: true` (`selection.set` reads a PDF page's selected words, agents' contract; `conn_update_tests.rs`: `a_served_hello_says_the_daemon_takes_a_pages_selected_words`, and `tests/selection.rs` beside the others), `takes_shown: true` (`fe.shown` is read and `fe.shown.read` answered, guarantee 17; `tests/active_frontend.rs`: `what_the_window_in_use_shows_is_read_by_any_client` asserts it) and any replay: a client with no session id gets no replay;
   one whose session id matches gets every ring entry newer than its `last_seen_revision`; a mismatched session id (a
   daemon restart) or a revision older than the ring's low watermark gets `snapshot_pending`, and refetches. Limits:
   the declared host and account are not authenticated (guarantee 3); after a restart the first hello holds its host,
   so a stray hello that comes before the computer's own still locks it out until the next restart; a connection that
   sends no first frame within
   10 s, or a `handoff` connection no next frame within 10 s, is closed with nothing sent (`ADMISSION_READ_BOUND`);
   the ring is bounded, so a replay is a best effort that `snapshot_pending` backs.
5. **A connection has one writer.** A control session's loop owns its stream; an off-loop job has no reference to it and
   hands its reply to the loop over `OutTx`, which the loop writes with `write_reply`. An event is written by the same
   loop from its bus. Holds by construction (the stream is a `&mut` the loop alone holds; `spawn_job` takes only
   `OutTx`), so it has no test of its own.
6. **A control session's second hello closes it unanswered; a `handoff` connection serves one frame.** A `handoff`
   connection's next frame is `proxy.connect`, `lane.connect` or `fe.lease`, else `bad_request` and the close
   (`hand_off`); it is never in the roster and never serves a control op. Limit: only a request frame is read as a
   second hello (`serve_control` ignores other kinds).
7. **A handler's failure is one frame, and the connection stays, for the ops that reach `finish_dispatch`.** A handler
   `Err` is one `handler_error` frame (`finish_dispatch`); a job whose handler panics is answered `handler_error`
   naming the panic (`spawn_job`); an over-cap reply degrades to an `envelope_too_large` error frame for that request
   (`write_reply`). Only a failed write ends the connection, or a download's read error after its chunks are on the
   wire (`stream_file_download`). Exceptions: `file.download`, `pty.open` and `workspace.reauth` return before
   `finish_dispatch` (`dispatch.rs`): a reauth handler's error propagates and ends the connection, and a
   `file.download` error reply that outgrows the envelope (its message echoes the path) is written by `write_frame_to`
   directly (`files/transfer.rs:59`), so the typed size error ends the connection instead of becoming
   `envelope_too_large`.
8. **A peer that cannot drain a frame is dropped.** A write that makes no progress for 10 s plus 1 s per MiB of blob
   (`sot_protocol::reply::write_frame_to`, used by the loop's replies, events and the downloads' chunks) ends the
   connection. No end of a control session owes its peer bytes, nor does a lease whose reply could not be written, nor a
   `handoff` connection whose next frame failed or did not come: each closes without waiting for its peer to read
   (`Abandon`), so on Windows no such peer holds the closes behind it in interprocess's one linger thread. A refusal, a
   `bad_request`, a lease's last answer and a byte pipe's tail still wait until the peer has read them (Windows holds
   the pipe open until then). Limits: the deadline is per frame, not per reply: a download of many chunks to a slow
   peer that drains each one runs to its end; `sot_protocol::reply::reject` has no deadline, and the lease's
   malformed-line refusals use it (`lifecycle/lease.rs:592`, `:604`), so a lease peer that never reads can fill its
   buffer and block there.
9. **A ping is answered whatever the connection's role, and a silent pinger is reaped.** `handle_ping` answers every
   control connection's `ping` from the loop. The first `ping` arms a read deadline of 90 s that any later frame
   resets (a `link` connection's is armed at its hello: a link the hub holds is one it hears from, and a computer that
   slept before its link's first ping would otherwise stay attached and named in every silent verdict), and an armed connection silent for it is closed: `select_once` checks the deadline at the top of every turn,
   so a peer that sends nothing while events stream to it is reaped too (`ping_read_deadline`). Limits: a peer that
   never pings (too old to) is never reaped by this path, except a link, which every release since 0.6.6 pings every 30 s (an earlier pre-release link that does not is dropped at each bound); the check runs in the loop, so neither it nor the ping runs
   while an inline op holds the loop (guarantee 10); a `handoff` connection has no loop and no ping.
10. **An op runs off the connection's loop unless `INLINE` names it.** `place` puts every op in `INLINE` (each with its
    reason), in `POOLED`, in `ORDERED` or, by default, a job with no permit. An inline op waits only on memory, the local disk, a
    capsule, registry, REPL or kernel step with its own bound (5 s, 1 s, 5 s, 10 s), `workspace.reauth` (its caller is a row's own client by convention: dispatch gives the handler no caller identity) on the row's start lock, or on its own writes (`file.download`'s chunks, each within guarantee
    8); the loop answers other requests after it. Limit: a local disk that stalls (a
    network filesystem) or a download to a slow peer holds the loop for that long, and with it the ping and the reaper.
    `fe.shown` and `fe.widgets` are inline (memory only: a window's reports apply in the order sent and a later one replaces an earlier one); `fe.shown.read` is a job with no permit (it resolves a node through files, which may touch the disk).
    Three ops are `ORDERED`: `tree.root` and `tree.children`, since the window applies tree replies newest-wins while the folder
    may be on a network drive that has stopped answering (files bounds a listing at 10 s), and `selection.set`. An ordered op
    waits for the one before it in its queue (`dispatch.rs` `queue`): a row's tree reads have one queue, whichever way the row is
    named, and `selection.set` has one for the connection, so a folder that does not answer holds the later tree reads of its own
    row and nothing else (`selection_order_tests.rs`: `a_folder_that_does_not_answer_holds_its_own_rows_tree_alone`). A later selection replaces an earlier one, so they apply in the order sent,
    and a share waits on its row's kernel (a drawing on a page while the kernel draws the page, a PDF page's selected
    words while it reads the page's text, each within the kernel's 10 s bound, the words answered `not_file_text` past
    it; the kernel serves one request at a time, so a share waits behind a preview in flight in the same row), and on
    up to 2 MiB of the project file or one image's decode of at most 40 megapixels on the blocking pool (about half a
    second at that bound for a PNG, measured; composites of different connections run at once).
    `Jobs::spawn_ordered` fixes an ordered job's turn as the loop reads it: the job, with no permit, starts once the
    job read before it in its queue on the same connection has ended (a oneshot that job holds, dropped however it ends, a
    panic included), so one connection's shares take effect one at a time in the order sent, and the loop, the ping and
    the reaper wait on none of them (`selection_order_tests.rs`: `a_ping_is_answered_while_a_shares_kernel_step_is_held`,
    `a_later_clear_never_loses_to_an_earlier_share_that_finishes_later`). The wait for a turn is bounded as a pooled
    job's wait for a permit is: an ordered job that waits 10 s (`OFFLOOP_QUEUE_TIMEOUT`) is answered with one
    `handler_error` frame saying it timed out and never runs, so the row keeps what the shares before it left, and it
    hands its turn on only once the job before it has ended, so no later share overtakes that one
    (`reply_tests.rs`: `an_ordered_job_that_waits_ten_seconds_is_answered_and_never_runs_and_the_order_holds`); the
    window holds one share in flight, so it does not meet the bound. A share that finishes after its connection's
    end publishes nothing (guarantee 13). Limits: a share waits behind every earlier share of its connection, for any
    row, each within its own bounds, and a project folder that stalls holds that connection's later shares, but not the
    loop; a share's kernel step occupies its row's kernel, so that row's previews wait behind it, `preview.set_scale`
    among them, which is inline and so holds the loop for as long (10 to 70 ms a page measured, up to the kernel's 10 s
    bound); no test has a kernel that a share occupies. The two `POOLED` ops hold one
    of 4 permits per connection (`Shared::costly`); a job that waits 10 s for one is answered with a timeout and never runs
    (`spawn_job`); a pooled job's workspace hint is resolved to the canonical id before it queues, or answered
    `unknown_workspace` with no job run (`canonicalize_workspace_id`). Job replies come back in the order the jobs
    finish, each under its own request id. `preview.get` is a job that takes one of the 4 itself, for its kernel call and its decode alone: it also waits for the
    session's folder, which may be on a network drive that has stopped answering, and holds no permit then (files' contract, previews). Rows' `page.reply` is a job with no permit: its prompt hold and blocking
    capsule reads never hold the connection loop or a preview slot. Rows' `workspace.restart` is a job with no permit too: its checks, the supervisor's stop and the spawn's settle (up to 30 s and a few seconds) run on the blocking pool, and run to their end after its connection closes, only the reply being lost. A job runs to its end after its connection closes (`Jobs` detaches, never
    aborts), and only its reply is lost. `chat.connect`, `chat.channels` and `chat.pair` are served by `chat/setup.rs` as jobs too (a window's connection only, any other `bad_request`; `chat.connect` waits on three Slack checks, the files' writes and a reload, `chat.pair` on a file's write and a reload; chat's contract, guarantees 30 and 31), and so are `chat.row_pair`, a session's pairing or unpairing of a project's folder (any connection's, attributed by its `by`, which the daemon checks as a row's post is; it waits on a file's write and a reload, chat's contract, guarantee 30) and `chat.workspaces`, a read of memory any connection may make (`dispatch_place_tests.rs` places the five as jobs). `chat.resolve`, `chat.history`, `chat.post`, `chat.post_file`, `chat.delete_post`, `chat.read`, `chat.file` and `chat.seen` are served by `chat/ops.rs` as jobs off the loop (`chat.seen` is a window's record of the newest post it showed in a channel: admitted as every chat action, it moves that channel's mark in the hub's counts, or for a seen from a thread's view that thread's, and changes nothing for a stale row or another folder's channel; chat's contract, guarantee 38) (`chat.delete_post` is a row's connection only, a window's `bad_request`, and `dispatch_place_tests.rs` places it as a job; `chat.delete_post` waits on up to 18 Slack calls under one 120 s deadline, asking the whole admission again before each call after the first, chat's contract, guarantee 36) (`chat.read` is a session's read of its channel, admitted as a delete is but under no role, one `Api::scan`; chat's contract, guarantee 37; `dispatch_place_tests.rs` places it as a job too) (`chat.file` reads one picture of the target's channel through `Api::fetch_file` once and answers its bytes as the reply's blob, `blob.len` their count: `a_file_reply_carries_its_bytes_as_its_blob`; Slack having no thumbnail yet is `failed`, which a window may ask again, where `too_large` and `not_an_image` are final) (a file post's read of the file runs on the blocking pool too; `dispatch_place_tests.rs` places `chat.post_file` as a job) (a resolve's `name` is the service's name cache alone, so a resolve makes no Slack call and answers at once whether or not the name is known; chat's contract says how the cache is filled) (not in `INLINE`), each op through the one admission (`Chat::admit`, or `Chat::resolve` for `chat.resolve`), run on the blocking pool (rests on review: no test can make a folder lookup slow); a held Slack answer delays no other op on the connection (M4: `held_chat_request_does_not_delay_ping_or_other_ops`), a request whose connection closes ends when its Slack call does, its reply having nowhere to go, and a post (a file's share too) is made once and an unknown outcome is the reply's. Limits: a call in flight runs to the API's own deadline (the daemon's end drops it), and a full page fits the frame (wire's bound). Posts on one connection are unordered (each is its own job, and either may reach Slack first): a client sends the next post only after the reply to the last (the window's chat owner holds one post in flight: fe-net sends whatever it is given). A post answered `handler_error` (a panic in the job after the send began) is an `error` reply whose `code` is not a `ChatCode` refusal, so it does not mean "not posted" (the wire page reads it as unknown, and fe-net does: `IncomingEvt::Chat` carries it as an unknown outcome). `chat.watch` and `chat.unwatch` run in the loop (`INLINE`: the reply is written before the loop reads another chat event, so no `chat.changed` for the channel precedes it, and the snapshot is the owner's, off the loop). Each is a function of `chat/ops.rs`, called by name from `serve`, so a chat name with no function falls to the unknown-op frame. `chat.watch` is admitted like any action that reaches Slack and, on a refusal, releases the connection's slot for that channel (a resync that finds its row gone frees what it held); the slots (each a connection's watch of one channel of one workspace, keyed by the pair), the owner task of each workspace that holds that workspace's service's one `Watches` and tells only its own workspace's connections and channels, and the events are `chat/watch.rs`'s: a connection holds at most `MAX_WATCHED` channels (the daemon's bound in all, every workspace's counted together, which the connection's is within: one connection may hold every channel the daemon watches, and another is then refused a new channel with `too_many_watches` and may still join a held one), `chat.unwatch` ends this connection's watch alone, and every slot a connection holds is released when it ends by any path (the `Watcher`'s drop, with no request). A `chat.changed` is written to a connection only while it watches the event's workspace's channel when the event reaches the loop; a `chat.status` to the connections it names; a connection that lags the chat events is told by `bus.lost` for `chat.changed` (guarantee 16); the window's chat owner (`drawer/chat/`) watches again after it, as it does for a `chat.status` that lists a channel. The owner's own `chat.status` tells each connection which of its channels need a snapshot (a gap, or a snapshot that failed; its watch kept) and, at a stop, all of them (the service `stopping` or `stopped`), after which every watch has ended. A snapshot refused `busy` is retried on a pace (8 attempts), each attempt admits every watch of the channel, runs under the oldest whose row is current, and releases and tells to resync every watch whose row went away, so its refusal is the answer to its next `chat.watch`. A read Slack refuses because the app is not in the channel (`not_in_channel`, or `channel_not_found`, its answer for a private channel the app is not in) is `not_in_channel`, for a snapshot, a page and a thread alike (`ops::read_code`), never `failed`; the owner keeps that refusal per channel until a snapshot succeeds or no watch holds the channel, and a `chat.watch` of the channel answers it, its slot kept and its snapshot begun again, so the window says to invite the app and finds the channel readable once it is (`chat_setup_tests::a_new_slack_app_outside_a_mapped_channel_is_told_not_in_channel_until_it_is_invited`, against a fake Slack with two apps in one workspace). Limits: the owner calls Slack for a snapshot only, and makes no name lookup: each put of a `chat.changed` is given the names the service's API cache already holds (`Api::cached_names`: the author's when the event gave none, and `names` for the people its text mentions), so a name no history read has looked up stays an empty author name or no entry (`chat_watch_tests::a_change_event_carries_the_names_the_cache_holds`); a `chat.changed` keeps flowing to a watch whose row is removed until its next `chat.watch` or snapshot, and the daemon's chat does not restart a stopped service. The event names are unknown ops as requests.
11. **An accept error is survived by one policy.** `survive_accept_error` follows `sot_platform::transport::accept_policy`, the
    policy the row socket's acceptors use too: a transient error accepts again, a resource error (EMFILE and kin)
    waits `ACCEPT_SLEEP` first, and only a dead listener ends the daemon with an error. Accepting stops at the
    deciding lease departure, before any row is touched (`run_local`'s loop breaks on `Leases::gone` and drops the
    listener before `shutdown::run`): that is lifecycle's guarantee 5, held there. Limit: the accept `select!` is not
    biased toward the departure, so a connection ready at the same moment can be accepted just after the decision.
    A service that runs in the daemon and listens itself (the project chat) registers with lifecycle's
    `retire::participants()` and is retired by the terminal (lifecycle's guarantee 6); the server's accept loop is not
    one of them and its behavior here is unchanged. `run` builds the chat once (`chat::Chat::boot`, after the rows
    exist and before the listener) and puts it in `Services` as `chat`. Hello comes first for every kind (`tests/admission.rs` `every_connection_kind_needs_an_accepted_hello` covers the
    chat names in `op::ALL`). The chat's admission and construction are `rust/chat/CLAUDE.md` guarantee 21's.
12. **A control session's hello reply names its window's REPL runs still running.** `HelloRes::repl_running`, read from
    the window's `CallerNumbers` (`named`) after the connection's bus subscriptions, so the `done` of each run it names is written to
    the connection, then the runs no window numbered that a REPL's host carried over a daemon restart, by the daemon's
    numbers, until their `done` (`numbers::hello_running`). A window's own run that a host carried over a restart is
    named by the window's number as any of its runs: the start gives it back to the window's record, made as away when
    the window has not connected yet (`Clients::window_numbers`, installed with `numbers::install_windows` before the
    listener binds; sidecars' REPL host section; test
    `tests/daemon_lifetime/updates.rs::a_window_reconnected_after_an_update_restart_reopens_and_interrupts_its_run`);
    until a hello of that window names it, every other window of its declared host is named it by the daemon's number
    (test `a_window_started_again_after_an_update_restart_is_named_the_run_and_interrupts_it`).
    With them, read in the same step, comes each carried run's row and what it printed since the attach
    (`HelloRes::repl_text`, by the number it names the run by; sidecars' REPL host section has the bounds and the once
    per window; test `tests/daemon_lifetime/updates.rs::a_reconnected_window_is_given_what_its_run_printed_while_the_daemon_was_away`). Limits: the bus is lossy: a `done` that lag drops leaves the run open until the window's next drop;
    a `handoff` connection's reply names none and carries no text; a window's runs are kept to 256 (`REMEMBERED`, `numbers.rs:71`), the
    oldest ended one forgotten first and then any other, so a run still running can be evicted and its `done` is then
    written under the daemon's number, not the window's; a window that numbers a run with a number it used before
    forgets the earlier run.
13. **A command with no window named goes to the window in use, with exceptions.** A preview-pane command goes to
    every window; `relaunch` goes to the active frontend alone, which needs a person's input within `ACTIVE_WINDOW`, else
    it goes nowhere; any other `fe.command`, a browser open included, goes by serial to the window in use
    (`ClientsSnapshot::window_for`, `in_use`); a `browser` REPL frame with `open` true goes as it came to the window in
    use and with `open: false` and no `fe` to every other connection, chosen once per frame by the first connection that
    writes it (`repl_frame_for`, `ReplFrameMsg::opener`). The same function takes every escape sequence out of the text of a `stdout`, `stderr`, `value` or `error` frame for a connection whose hello did not say `reads_terminal_color` (sidecars R7). "In use" ranks live windows and the windows away
    (`Inner::latest_away`, a window's stamp kept past its last connection) by their latest `fe.presence` stamp: when
    the winner is away and no live window shares its computer, a command that is not a preview-pane command goes to no
    window, publishes nothing, and its ack's `away` names that computer (`Route::Nowhere`; the maintainer, 2026-10-31,
    after pages piled up on a computer he had left while his laptop's window was away); a live window on that computer,
    a relaunched one, takes it (`same-computer`). Limit: only `fe`-role connections with a name are windows; a
    connection whose hello names no instance is no window and is not remembered away; with no window stamped, the one
    connected last; with no named frontend attached a browser open goes nowhere; the away memory is the roster's, so
    a daemon restart forgets it, and a window forgotten past `AWAY` windows away no longer ranks; a `wglshow` page that
    opens nowhere for this reason tells its REPL run nothing (docs/defects.md: REPL-AWAY-NOT-TOLD); a tie between a live window and the window away
    goes to the one away; a window's use lands on every connection of it, and only a named `fe` connection's use is
    remembered (`Inner::report`).
    An untargeted `docs` open with a reply scope or the shared right (`shared: true`) additionally needs person input in the chosen window within
    `SCOPED_OPEN_WINDOW` (30 minutes, `clients_show.rs`). Otherwise it publishes nothing and refuses with
    `no_recent_frontend`, naming `--fe`; the away window still prevents fallback to another computer. An ordinary
    open and an explicit `--fe` keep their routing. A `docs.open` that carries `shared` from a connection that is not a
    window's is refused `not_a_window` (`handle_docs_open`, `shared.window`, as `selection.set` is), and so is every
    `projects.page` and `widgets.page` from one (`handle_release_page`, which is handed the window's key and that word and never the request's payload). Test: `clients_tests.rs::
    a_scoped_open_requires_recent_person_input_unless_a_window_is_named` through `handle_fe_command_send`.
    A page's command instead goes to the window that opened its site: `Clients::window_connection(owner)` selects
    that owner's newest live named `fe` connection, and `PageVerbs` publishes with its name and serial. The bus writer
    writes only to that serial, so another window and an older redial receive nothing. No live connection answers
    503 `window_gone` at the page server. A disconnect after selection remains the bus's best-effort delivery limit.
    A connection's end also ends its selection setter (`agents::selection::Setter::end`) from `ClientGuard::drop`,
    beside the page reaping, which removes the selection files that serial set, and no share of that connection
    publishes after it, a job's still running included, neither a row's file nor a drawing's picture, nor asks a row's
    kernel (agents' contract; tests `selection_tests.rs`: `a_share_after_its_connections_end_changes_nothing`,
    `an_ended_setters_share_asks_its_rows_kernel_nothing`; `selection_order_tests.rs`:
    `a_share_that_finishes_after_its_connections_end_publishes_nothing`, a drawing held after its composite while its
    window's connection ends, beside another window's drawing on the same row).
    `fe.command.send` refuses `cmd: "page_reply"` with code `reserved` before publishing anything, with an explicit
    target or without one. Only the page server publishes that offer (`tests/page_channel.rs::a_session_cannot_open_a_reply_bar`).
14. **A handler is given what it may use as arguments; the compiler enforces part of that.** The daemon's services are
    one value, `Services` (`context.rs`), built once in `run`: a connection is given it, and `serve` selects each
    handler's arguments from it. The server's
    implementation modules (`conn`, `context`, `dispatch`, `events`, `hello`, `listen`, `reply`) are private to it, so no other
    module can name them. What remains reachable crate-wide is the entry's (`server::run`, `server::refuse_live_socket`)
    and the server-owned modules at the crate root (`clients*`, `session`, `daemon_log`, `paths`): the services take
    `Session` (the revision ring's handle) as an argument, and no longer take the roster: pages is given the window's key
    and the away windows as a closure, and `PageVerbs` with the states, handle and window lookups, the fe-command bus and the
    four operations of the shared page verbs (`SharedService::ops`, given in every daemon; they answer `not_joined` while
    nothing is joined);
    the updater the count of attached windows and the owner of the update's state (`update::Status`, distribution's,
    made in `run` and kept in `Services`; `version.query` and `update.check` are handed the same one, and each
    control connection takes a reader of it, guarantee 16),
    `selection.set`'s handler `Shared.window` (the hello's role `fe` with a
    non-empty name, `clients::window_name`; test `context_tests.rs`: `only_a_named_frontends_connection_may_share_a_selection`),
    the connection's `Shared.selection` (its roster guard's `Setter`) and `Services.state_root` (the state folder,
    read once in `run`; a test's `Services` puts it under the test's own folder).
    That no service reaches the roster or
    the entry's items through the crate is a convention until the crates are cut, held by review, not by the compiler.
15. **The log is one file, bounded, and normally not copied to a regular-file stdout.** `sotd.log` follows
    `XDG_STATE_HOME` and rolls after a daemon write leaves it over 64 MiB: its last 64 MiB go to `sotd.log.1`,
    replacing an older one, and the log is truncated in place (`daemon_log`); stdout gets a copy unless it is a regular
    file, and always when the private log cannot be opened (`copies_to_stdout`). Limit: a failed roll is printed once
    and not retried until the log has grown by the cap again. No `RUST_LOG` setting lets a network library's
    diagnostics (`h2`, `hyper`, `reqwest`, `rustls`, `tungstenite` and their kin) into the log (`NETWORK_LIBRARIES`).
    **Nothing that a person types into a session is in it**, at any level, by three means. A text that a
    person typed, or that stood in a session's input box, is a `daemon_log::Typed`, which prints as its length and has no
    `Display`. A screen is said as a `Shape` (`comm/wake/screen.rs`, `shape_of`): the cursor's column, the prompt's mark, how
    many characters stand there and how many are dim, and how far the box's borders are. A handler's error goes through
    `daemon_log::error_for_log`, which leaves out the value that serde quotes of a request that does not decode; its asker is
    told all of it. So a line says the gate's reason, the box's shape, the request's id and a length, and who needs the words looks at the
    session. A page is told in its answer what its box holds, and `sotd status` the reason. The capsule's supervisors append to the
    same file and name no input either: a frame that does not parse is told by kind and place (`codec::unparsed`). Limits: a
    row of the screen kept as a plain `String` and logged by a new line is caught by no type, only by the tests below for the
    places that have one; a path, a label or a file's name that a person gives is in the log; so are a document's formulas
    (`math.render`); and so is what a program prints, which is not typed but may repeat what was: at the default level the last
    lines a Julia child of the daemon's wrote to its standard error, when it dies, and what Pluto says before it is ready, and at debug every line that such a child
    and the MathJax one write there and Pluto writes to its standard output, a REPL's background task included.
16. **An event reaches a connection as one frame, or the connection is told it lost some.** Each bus item is one `evt`
    frame written by the connection's loop (`events.rs`); a connection that falls behind a bus loses what the bus
    dropped, and its receiver's lag is logged and written as one `bus.lost` evt, `{bus, skipped}`, through the same
    writer (`write_bus_lost`), so a status that cannot be written ends the connection as any failed write does. A
    closed bus writes nothing. Limit: the signal is all there is. Nothing resends a dropped event and only the window's chat
    recovers from `bus.lost`, no other pane: a window refetches on its next change or reconnect (guarantee
    4's replay covers only the revision ring's events). A monitor lag while unsubscribed is consumed unreported.
    One event is not a bus item and cannot be lost: `update.state`, the state of this daemon's update (wire guarantee
    16, owned by distribution's `update::Status`). A control connection asks that owner once, on the
    line that builds its hello's reply, for the state it holds and a reader of every change after it
    (`Status::reader`, one step, so there is no moment between the two for a change to fall into): the reply carries
    that state (`HelloRes.update`; a handoff's hello carries none, since it is sent no event), and each change of what
    a reader is told after it is one `update.state` frame carrying the latest state (`write_update_state`), so several
    changes between two passes of the loop are one frame, nothing is told twice and the event needs no `bus.lost`.
    Both read memory alone: no hello and no event reads the disk or waits on a reading, and neither says anything of
    the disk (the wire's `unread` mark is `version.query`'s alone, of the reading that answer waited for; a reading's
    end is told only when it changes the state). A window's hello (`Shared.window`) begins one reading of the armed
    update in a task of its own after its reply is written, and no other client's hello does; the readings run one at
    a time (distribution's rule). Limits: the state goes to every control connection, a shell client's included, and
    costs its hello 26 to 190 bytes in the states a daemon tells (measured as the field with its comma: 31 not checked,
    44 up to date after a check, 172 ready under a unit and 190 with a check's age) and 530 at the wire's bounds; the
    age of the last check (`checked_s`) is counted when a frame is written and no event follows its growing; an event
    written to a peer that has just closed ends that connection's handler with an error, as for every event (a
    reading's end that changes the state while a client closes; `docs/defects.md` item EVENT-TO-A-CLOSED-PEER-IS-AN-ERROR-END).
    A second event is a latest state of the same kind: `chat.counts`, the counts of new posts in the project chat (wire guarantee
    12, chat's guarantee 38). A control connection whose hello says `reads_chat_counts` takes the state the hub holds and a
    reader of every change after it in one step (`Watcher::read_counts`, a `watch` value of the hub's), is written the state in
    one `chat.counts` frame right after its hello's reply (`serve_control`), and then one frame for each change; no other
    connection is written one. A daemon whose chat is off writes the one empty state.
    A third event cannot be lost either: `shared.changed` (wire guarantee 19), which says that what `shared.projects` answers may
    have changed and carries nothing. A window's connection (`Shared.window`) takes the shared service's reader before its
    hello's reply (`SharedService::reader`, its guarantee 22) and is written one frame for each wake (`write_shared_changed`); no other
    connection takes one.
17. **A window's report of what it shows lives on its connection and ends with it; the read answers for the window in use.**
    `clients_shown.rs`: `fe.shown` (wire guarantee 18) stores the request on the connection's roster entry
    (`ClientInfo.shown`, set by `Clients::declare_shown` under the roster's lock, with its arrival instant), replacing the
    connection's earlier report, and the entry's removal at the connection's end (`ClientGuard::drop`) takes it, as it takes
    `fe.sessions`'s declaration, so a closed window never answers from memory. Only a window's connection may report
    (`Shared.window`, `clients::window_name`): any other is answered `not_a_window` and stores nothing, before its payload is
    read. `fe.widgets` (wire guarantee 20) is kept the same way (`ClientInfo.widgets`, `Clients::declare_widgets`): the other computers' sessions with widgets that this window tells, in place of its last. They are given to
    the pages of that window alone (`declared_widgets`, by the page's owner), and a window that comes back tells them again. `fe.shown.read` takes one `snapshot_with_active()` and answers for the window `in_use()` names (guarantee 13's
    rule) from memory, with the window's hello name, why it was chosen, the report's age and the window's last input
    (`used_s`, none when none was seen). With no report to answer from it answers `no_window` (no named window is
    connected), `away` (the window used last is on another computer and is not connected; the words name the computer) or
    `no_report` (the window in use has sent none, though another window has), each with the daemon's own words. What the window told of a web
    page (`web_page`, and `draws_web_pages`) is passed on as it came. A report's
    row is resolved by rows (`Workspaces::resolve`, so an id or a slug; unresolved, the id as reported and no slug), and a file
    node by files' read resolver (`node_id_to_path`): `path` and `in_project` (the node id less `files:`) are given only
    for a node it accepts. The role is the client's own declaration, so this is attribution among one account's
    programs, not a security boundary. Limits: a half-open connection stays in the roster until the 90 s reaper (guarantee
    9), so its report stands with a growing age; `fe.presence` is sent at most once per 5 s by the window, so `used_s` has
    that resolution; the report is what the window last sent, and a window withheld frames by its operating system sends
    nothing newer; a report the daemon refuses (a payload the decoder refuses, such as a view kind this daemon does not
    know) leaves the connection's earlier report standing, so the read answers from it, and the window, which ignores the
    reply, counts the refused one as delivered; no test reads again after a refusal to show the earlier report stands (the
    unit test refuses a payload against an empty slot). Tests `src/clients_shown_tests.rs`: `a_report_is_a_windows_own_and_ends_with_its_connection`,
    `the_read_answers_for_the_window_in_use_or_says_why_not`, `the_read_names_the_row_the_file_and_the_ages`;
    `tests/active_frontend.rs`: `what_the_window_in_use_shows_is_read_by_any_client`.

## Owns
- `Services` (`context.rs`), the one value of the daemon's buses and handles that `run` builds and every connection is given.
- `<state>/daemon.lock` (`take_daemon_lock`, `lock_daemon`); the session socket or pipe (`run_local`: its private
  folder, `refuse_live_socket`, `bind_session` with the Windows owner-only descriptor and an inbound buffer of two
  envelopes, accept, the unlink at the end). On Windows the inbound buffer is a hint of two envelopes (`PIPE_INBOUND_BYTES`; the
  OS may adjust or clip it, so it is no strict ceiling): it lets a client that writes its hello and its request before it
  reads finish writing while a refusal waits for it, at the price of nonpaged pool charged while data waits in it.
- The seven buses `run` creates: repl frames, preview changes, workspace events, topology writes, agent messages (UI
  notifications), frontend commands and the monitor tick; their payloads belong to their owners. `run` also creates the
  hub's `Links` (messaging's), which a `link`-role connection attaches to.
- Each control session's task and state (`serve_control`): its roster guard, declared host, link end, active
  workspace and its hold on that workspace's file watcher (files' contract), monitor flag, read deadline and its off-loop jobs (`Jobs`, with the end of its last ordered job) and semaphore.
- The op table: `place` (the `INLINE`, `POOLED` and `ORDERED` lists), `dispatch` (the ops that use the loop's state or writer),
  `serve` (every other op, to its owner) and the unknown-op reply. `serve` routes `page.reply` to rows' `ops::page_reply::handle_page_reply`.
- sotd's entry (`main.rs`: argv, umask 077, boot refusals), the log tee (`daemon_log`), the client roster (`clients*.rs`)
  and the revision ring (`session.rs`).

## Calls in
`sot_protocol` (`Frame`, `codec`, `reply::{HandlerOutput, write_frame_to, write_frame_within, reject}`,
`pipe::pipe_bidirectional`, the op names and payloads, `PROTOCOL_VERSION`), `sot_platform` (`try_lock_daemon`,
`sot_state_dir`, `host_name`, `owner_protected_pipe_descriptor`, the peer challenge), `sot_platform::transport`
(`connect_own`, `accept_policy`), lifecycle (`startup::begin`, `lease::ticker`, `Leases::gone`, `lease::hold`,
`shutdown::run`), and every service's handler named in `serve` and `dispatch` of `dispatch.rs`, with
`handle_proxy_connect` and `handle_lane_connect` for the handoffs.

## Calls out
`run`, and `refuse_live_socket` for the early check in `main.rs`. Services reach nothing here; the roster (`Clients`,
`ClientGuard`) is handed to a handler that needs a window fact as a value or a closure (`handle_docs_open` takes the
window's key and `away_sites`, `spawn_periodic` the count of attached windows and the update's `Status`, which `handle_version_query` and `handle_update_check` are handed too, `handle_selection_set` `Shared.window`, whether the
hello is a window's: role `fe` with a non-empty name, `clients::window_name`, which the roster's window-connection, report and in-use queries share; the active-frontend resolution still accepts an empty name).
`run` builds one `PageVerbs` after the fe-command bus and roster exist, then calls `start_page_servers` before accepting
control connections. All page listeners share its separate body-reader, polling and action budgets. Its blocking closures use the checked fresh
comm registry read and call rows' `work_state::states` and
`handle::row_of_handle`; its window closure is `Clients::window_connection`.

## Does not
Implement an op beyond `hello`, `ping`, the handoffs and the roster's own (`fe.presence`, `fe.sessions`, `fe.command.send`, `fe.shown`, `fe.widgets`
and `fe.shown.read`, in `clients.rs`, `clients_show.rs` and `clients_shown.rs`, which the server owns); every other op is its owner's handler. Decide when anything
ends (lifecycle). Serve a page, a file or a preview (pages, files, sidecars). Hold a service's state. Start a child
(containment).

## Platforms
Same on all three except: the accept-time check (Unix: the recorded peer uid; Windows: the pipe's owner-only
descriptor, the process read apart), the pipe's inbound buffer and the drop-wait (`Abandon`) on Windows, the live
probe's reply (Unix only), and macOS's full backlog reading as stale (guarantee 2).

## Tests
One per guarantee. Paths are under `rust/backend/` (`src/server/` unless they start `src/` or `tests/`). Integration
tests need the built `sotd` and run in test containers.

| # | guarantee | test |
|---|---|---|
| 1 | one daemon per state root | `listen_tests.rs`: `the_lock_probe_reads_a_listener_that_never_replies_as_not_answering`, `the_start_refusal_reads_a_listener_that_never_replies_as_no_daemon`, `the_lock_probe_reads_a_replying_listener_as_answering`; `tests/window_lease/lock.rs`: `second_daemon_refuses_live`, `second_daemon_waits_for_lock`, `daemon_lock_timeout_exits_seat_held`; `tests/daemon_lifetime/guard.rs`: `a_start_that_never_takes_the_lock_refreshes_no_relay_unit`; `tests/unit_pin.rs`: `the_unit_rests_on_a_seat_held_and_restarts_on_any_other_failure` |
| 2 | a live socket is not unlinked by a start | `tests/live_socket.rs`: `a_start_against_a_listener_that_never_replies_binds_the_socket_and_answers`; `listen_tests.rs`: `the_start_probes_tell_missing_and_stale_from_live` (a replying listener refuses), `a_start_probe_of_a_full_backlog_returns_within_the_bound_and_refuses`; `tests/live_socket.rs`: `a_second_daemon_on_a_live_socket_refuses_and_the_first_still_answers` |
| 3 | accept-time admission | `listen_tests.rs`: `same_account_table`, `admit_peer_admits_this_process_with_its_pid_and_creation_time`, `a_connection_of_this_account_whose_process_has_ended_is_admitted_without_it`, `a_process_of_this_account_this_daemon_may_not_open_is_admitted_without_it`, `a_refused_os_peer_reaches_no_connection_handler`; Windows: `session_pipe_descriptor_is_protected_owner_only_with_no_container_inherit_flags`, `session_pipe_denies_a_token_without_the_owner_grant` |
| 4 | served only after an accepted hello | `hello_protocol_gate_tests.rs`: `accepts_matching_protocol`, `rejects_mismatched_protocol`; `tests/admission.rs`: `every_op_as_a_first_frame_is_refused`, `an_unknown_or_malformed_first_frame_is_refused_and_closed`, `every_connection_kind_needs_an_accepted_hello`, `a_second_os_account_on_one_host_is_refused_loudly`, `alternating_accounts_on_one_computer_are_caught`, `a_hello_without_host_or_os_user_is_refused`, `a_refusal_names_no_account`, `a_refused_hello_closes_the_connection`, `a_first_frame_that_declares_a_blob_is_refused_before_its_blob_is_read`, `a_connection_that_says_nothing_is_closed`; Windows: `scripts/tests/test-local-daemon-pipe.ps1` |
| 5 | one writer | by construction |
| 6 | second hello, handoff | `tests/admission.rs`: `every_connection_kind_needs_an_accepted_hello` (its cases c and d) |
| 7 | a failure is one frame | `reply_job_panic_tests.rs`: `a_panicking_job_is_answered`; `tests/control_session.rs`: `control_session_replies_are_pinned`; `rust/protocol/src/reply_tests.rs`: `oversize_envelope_stays_downcastable_through_write_frame_within` |
| 8 | a peer that cannot drain | `rust/protocol/src/reply_tests.rs`: `write_frame_within_times_out_on_stuck_peer`, `write_timeout_is_not_confused_with_an_oversize_envelope`, `write_frame_within_succeeds_on_healthy_peer`, `write_deadline_scales_with_blob_size`; `tests/active_frontend.rs`: `a_stalled_download_is_closed_by_the_write_deadline` |
| 9 | ping and the reaper | `conn_select_once_wire_tests.rs`: `an_expired_read_deadline_reaps_a_connection_whose_event_arms_are_always_ready`; `tests/ping_reaper.rs`: `never_pinged_fe_connection_stays_connected_past_the_deadline`, `fe_connection_that_pings_once_then_goes_silent_is_reaped_within_the_deadline`, `pinging_fe_connection_stays_in_the_roster`, `a_cli_connection_that_pings_is_answered_and_reaped_when_silent`, `a_link_connection_that_pings_once_then_goes_silent_is_reaped`, `a_link_connection_that_never_pings_is_reaped_at_the_bound`, `clean_exit_still_reaps_immediately` |
| 10 | off the loop | `dispatch_place_tests.rs`: `the_lists_are_disjoint_and_reasoned` (it places `selection.set` and the tree reads ordered); `selection_order_tests.rs`: `a_folder_that_does_not_answer_holds_its_own_rows_tree_alone`, `a_folder_that_does_not_answer_holds_two_threads_and_no_other_sessions_preview`, and (Unix, a stand-in kernel) `a_ping_is_answered_while_a_shares_kernel_step_is_held`, `a_later_clear_never_loses_to_an_earlier_share_that_finishes_later`; `reply_tests.rs`: `an_ordered_job_that_waits_ten_seconds_is_answered_and_never_runs_and_the_order_holds`; `chat_counts_tests.rs`: `a_seen_for_a_stale_row_changes_nothing`; `chat_ops_tests.rs`: `held_chat_request_does_not_delay_ping_or_other_ops`, `a_request_in_flight_when_its_connection_closes_ends_when_its_stall_is_released`, `a_post_whose_outcome_is_unknown_is_made_once_and_answered_unknown`, `a_removed_replaced_remapped_or_anchor_row_makes_no_call_through_any_request_op`, `a_chat_request_is_unavailable_with_no_running_service`, `a_current_row_reaches_slack_through_each_request_op`, `every_chat_op_name_has_a_handler_or_a_stated_answer`, `each_api_error_has_its_stated_code`, `a_file_reply_carries_its_bytes_as_its_blob`; `chat_watch_tests.rs`: `held_chat_watch_does_not_delay_ping`, `the_watch_reply_precedes_its_first_event`, `a_watch_is_admitted_and_bounded_per_connection`, `a_watch_whose_row_went_away_is_refused_at_its_next_snapshot`, `a_snapshot_is_admitted_against_the_oldest_watch_whose_row_is_current`, `chat_events_reach_only_the_connections_that_watch`, `unwatch_ends_only_this_connections_watch`, `a_closed_connection_releases_its_watches`, `a_service_stop_reaches_watchers_as_status`, `a_failed_snapshot_keeps_the_watch_and_asks_for_a_resync`, `a_row_removed_after_admission_is_refused_at_the_owners_snapshot`, `a_snapshot_releases_a_stale_watch_ahead_of_a_current_one`, `a_snapshot_releases_a_stale_watch_behind_a_current_one`, `a_second_watch_of_a_complete_channel_replies_complete`, `a_stop_tells_each_connection_its_own_channels_and_an_idle_one_nothing`, `a_burst_of_changes_arrives_in_bounded_pages`, `a_needed_channel_is_told_once`, `a_closed_connections_channels_leave_the_model`, `a_hello_after_a_complete_snapshot_owes_the_watch_a_resync`, `a_hello_during_a_snapshot_refuses_it_and_tells_the_watch` (a watch begun before the socket's hello is told by `chat.status` with the gap, and a repeat `chat.watch` completes it); `src/chat/watch_tests.rs`: `a_busy_snapshot_is_retried_not_dropped`, `a_watch_is_bounded_per_connection_and_in_all`, `a_diff_names_what_was_put_and_what_is_gone`, `a_full_model_dropping_its_oldest_is_not_a_delete`; `reply_tests.rs`: `a_pooled_job_that_waits_ten_seconds_for_a_permit_is_answered_and_never_runs`; `tests/switch_latency/main.rs`: `slow_concept_read_does_not_delay_a_later_cheap_reply_on_the_same_connection`, `an_instant_op_is_answered_while_kernel_previews_hold_the_pool`, `a_ping_is_answered_while_a_quarto_render_is_held`, `a_held_render_runs_to_its_end_after_its_connection_closes`; `src/rows/unknown_workspace_tests.rs` (the pooled hint) |
| 11 | accept errors | `listen_tests.rs`: `the_session_loop_survives_every_transient_and_resource_accept_error`; the stop at departure is lifecycle's (`tests/window_lease/lease.rs`: `last_one_out_two_windows`) |
| 12 | the hello names running REPL runs | `tests/repl_windows.rs` (Linux) |
| 13 | a command with no window named; a page's own window | `events_tests.rs`: `a_page_for_every_frontend_opens_in_the_window_in_use`; `src/clients_show_tests.rs`: `a_preview_goes_to_every_window_and_every_other_command_to_one`, `the_window_in_use_is_the_one_with_the_latest_input_the_one_marked_active`, `a_window_used_last_that_is_away_sends_nothing_to_another_window`, `ties_a_windows_other_connection_and_non_windows_rank_as_the_rule_says`; `src/clients_tests.rs`: `a_browser_open_while_the_window_used_last_is_away_publishes_nothing`; `tests/active_frontend.rs`: `a_preview_reaches_every_window`, `a_browser_open_reaches_only_the_window_in_use`, `an_announced_page_opens_in_one_window_the_one_in_use`; `tests/page_channel.rs`: `a_go_to_reaches_only_the_window_that_opened_the_page`, `a_page_whose_window_is_away_is_answered_503`; `src/clients_window_tests.rs`: `a_page_owner_resolves_only_to_its_newest_named_frontend` |
| 14 | a handler is given its arguments | the private submodules (compiler); `context_tests.rs`: `each_accepted_connection_is_served_the_services_it_was_given`; the rest by convention |
| 16 | an event is one frame, or a loss is told | `conn_select_once_wire_tests.rs`: `one_item_is_one_evt_frame`, `a_lagged_bus_writes_one_bus_lost_frame`, `a_closed_bus_writes_nothing` (per bus), `a_bus_lost_frame_that_cannot_be_written_ends_the_connection`; `chat_watch_tests.rs`: `a_lagging_connection_is_told_it_lost_chat_events`; the counts' state: `chat_counts_tests.rs`: `a_window_that_reads_counts_is_told_each_change_and_a_shell_client_nothing`, `a_seen_from_one_window_clears_the_count_in_every_window`; the shared workspace's: `conn_shared_tests.rs`: `one_change_is_told_once_to_each_window_and_to_nothing_else`; the update's state: `conn_select_once_wire_tests.rs`: `one_update_change_is_one_evt_frame_with_the_latest_state`; `conn_update_tests.rs` (a served connection over a disk whose readings hang): `a_hello_and_an_event_tell_the_state_in_memory_while_the_disk_hangs`, `a_windows_hello_begins_a_reading_and_no_other_hello_does`; `tests/daemon_lifetime/updates.rs` (a real daemon through the real stage, prepare and arm, under `daemon-lifetime-faults`): `a_window_attached_before_the_check_is_told_each_state_and_a_later_one_reads_ready_in_its_hello` |
| 15 | the log | `src/daemon_log/log_tests.rs`: `daemon_log_masks_slack_and_page_secrets`, `no_log_level_lets_a_network_library_into_the_log`, `a_log_over_the_cap_rolls_after_the_first_write_and_a_held_writer_keeps_the_base`, `a_log_over_the_cap_rolls_within_a_run_and_every_writer_keeps_the_base`, `a_failing_roll_prints_once_and_is_not_retried_before_the_log_grows_by_the_cap`; `tests/daemon_stdout.rs`: `a_daemon_whose_stdout_is_a_file_writes_its_log_once`; what a person types, `tests/comm_wake.rs`: `a_refused_reply_tells_its_page_what_the_box_holds_and_the_log_no_word_of_it`, `the_log_of_a_wake_has_no_word_that_stood_in_the_box`, `the_log_of_a_line_that_waits_holds_nothing_a_person_typed`, and the last lines of `a_session_at_rest_with_unread_mail_and_no_wake_typed_is_marked_whatever_refused_the_wake`, `what_widgets_send_a_busy_session_is_typed_in_its_order_behind_the_answer` and `a_held_answer_ends_its_question_when_typed_and_never_a_replaced_one`; `src/pages/site/verbs_tests.rs`: `a_scoped_reply_is_delivered_directly_and_a_row_scope_answers_only_its_row`; `src/rows/work_state/dialog_tests.rs`: `the_open_then_close_writes_one_dialog_and_one_resumed`; `src/comm/wake/screen_tests.rs`: `the_shape_of_a_box_tells_its_kind_and_no_word_of_it` |
| 17 | a window's report of what it shows | `src/clients_shown_tests.rs` (the three tests under guarantee 17, and `a_windows_page_is_given_what_that_window_told_of_other_computers_widgets`); `tests/active_frontend.rs`: `what_the_window_in_use_shows_is_read_by_any_client`; `dispatch_place_tests.rs`: `the_lists_are_disjoint_and_reasoned` (it places `fe.shown` inline) |
