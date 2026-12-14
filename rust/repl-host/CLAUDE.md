# rust/repl-host: the REPL host (part of sidecars)

Crate `sot-repl-host`, part of the sidecars subsystem (`../backend/src/sidecars/CLAUDE.md`, the section "The REPL", is
the REPL's contract; this page states what this crate guarantees). It holds the REPL child's one spawn recipe, the REPL
host (`sotd repl-host`, `host::run`: one process that owns one REPL child from its spawn to its reap and serves one lane
to a daemon, which starts one per live REPL), the relay that holds the child's lines for a daemon, the lane's wire, and the
daemon's end of the lane (`client`). It depends on `sot-sidecar-child` (the load path's separator, the child's folder
and display), `sot-containment` (the child's kill domain, the Linux guard), `sot-capsule` (a REPL folder's fence, the
platform's endpoint and challenge), `sot-protocol` (`ChildLines`), `sot-platform` (the identity exchange, the runtime
folder and the folder hash, the durable write, the owner-checked listener and connect) and on nothing else of ours, and it
names nothing of the daemon's: no row, no op, no server. Only `sotd` (the backend) depends on it.

## Guarantees
1. **The REPL child has one recipe.** `recipe::load_path` and `recipe::command` are the only place the child's program,
   arguments, environment and working folder are spelled: `julia --project=<project> --startup-file=no -e <the shim's
   serve loop>`, in the project's folder, with `JULIA_LOAD_PATH` the project first, the shim project second and the
   default path last (the platform's separator), `SOT_WORKSPACE_ROOT` the project, `SOT_PREVIOUS_END` the notice when
   there is one, and its three streams piped. The host starts its child from it; the caller names the child's own
   folder and display (`ChildTmp::apply`) and starts it. Limit: the caller resolves the julia binary and
   the shim project, and checks the shim exists, before it asks.
2. **The hello is the one reply of the host exchange.** `wire::HostExchange` is the lane's identity exchange for
   platform's challenge (`IdentityExchange`): its request is one `host.attach` line naming the lane's integer
   (`wire::HOST`, 1), and exactly one complete `host.hello` line naming `pid` and `created` is the identity, kept for the
   caller (`HostExchange::hello`); trailing bytes, a second line, another op, bad JSON, a hello without `pid` or
   `created` and a line over `MAX_HELLO` (64 KiB) are `Foreign`, and a partial line is `Incomplete`. A hello's other
   fields default when absent, so a later field never makes an earlier hello foreign. Limit: the exchange judges the
   line, not the integer: whether the daemon speaks the host's `host` is the caller's question.
3. **The host records its child's end.** `host::serve` starts the child from the recipe under the caller's `Signal`, with
   its own folder and, on Linux, display (`ChildTmp::for_user_code`), and runs until its child exits (`died`), its
   display ends (`display`) or the caller's stop resolves (`signal`); a child that cannot start is `spawn_failed`, its
tail naming the julia it tried. It
   then retires the child (`ChildTmp::retire`: its tree, its display, its folder) and writes `<dir>/ended` through
   `write_durable`: `{at_ms, cause, status, stderr_tail}`, the status the child's exit status as text and the tail its
   last 30 stderr lines, read as they come. Limits: a failed `ended` write is logged and the host still ends; the tail
   waits at most 1 s after the reap for stderr a detached process still holds open; a killed host writes nothing.
4. **The lane ends and interrupts the child, and carries every other line to it as it is.** After its child starts, the
   host binds the lane's endpoint (`wire::endpoint`) through platform's `listen_own::bind_tokio`, making the runtime
   folder private first when no daemon made it, and accepts only a peer of its own account (Unix: `admit` before a byte
   is read; Windows: the owner-only pipe). One connection at a time: a new one closes the one before. On a connection
   `host.end` ends the host (cause `asked`, guarantee 3's end), `host.interrupt` interrupts the child once
   (`Contained::interrupt`), another `host.` line is ignored, and every other line goes to the child's stdin as it is,
   in order, through a writer task of its own, so reading the lane never waits behind a child that does not read.
   Limits: any process of the account can connect and take the lane; the writer's queue is unbounded (the daemon keeps
   at most 16 requests unanswered); a line the child has not read when it ends is lost; an accept that fails is retried
   after `ACCEPT_SLEEP`.
5. **One host per REPL folder, and what its child starts ends with it.** `sotd repl-host --dir <REPL folder> --workspace
   <id> --julia <julia> --shim <shim project> --project <user project> --survives <0|1> [--previous-end <text>]`
   (`host::run`) refuses arguments that do not name each flag once, with its value (exit 2), then takes the folder's
   fence (the capsule's `supervisor::fence::lock_supervisor`, `<dir>/supervisor.lock`): a fence another process holds
   exits 70 (`EXIT_CONTENDED`) with nothing started. Born with `--claim-fd <n> --takeover-fd <n>` just after its mode
   (the durable parent's birth, Unix), it adopts the fence it was born holding instead (the capsule's
   `BirthClaim::adopt`, close-on-exec, so its child does not hold it) and writes its takeover record on the second
   descriptor (`acknowledge_takeover`: its pid and start identity) before the guard forks, so the pid it tells is the one
   its parent forked, which stays the guard's, whose exit is the host's; a record its parent cannot read is noted, and
   the claim stays the host's. On Linux it then refuses a second thread and installs
   containment's guard (its guarantee 8), so the pid its starter holds is the guard's, which forwards signals, and every
   process the child starts, however it detaches, is ended when the host ends. It serves on a current-thread runtime
   until guarantee 3's end, with TERM or INT (Ctrl+C on Windows) as its stop, and exits 0 once `ended` is written; the
   exit frees the fence. Limits: a claim the host cannot adopt exits 1, and its parent's copy frees the fence when the
   host has ended; on Linux the fence frees when the serving process exits, before the guard has ended what the child detached (at most
   containment's `DRAIN_BOUND`); on macOS only the child's group ends with the host, and a killed host leaves its
   child running; on Windows the child's job ends with the host; arguments are read as text, so a path that is not
   valid Unicode is mangled.
6. **The relay keeps every run's end, and at most `QUEUE_BOUND` of anything else.** `relay::Relay` holds the child's
   lines for a daemon in one queue, oldest first. A `res` line, `repl.ready` and a `repl.frame` whose frame is `done`
   are never dropped, whatever their size (they are bounded in number by the requests a daemon keeps unanswered); every
   other line (the child's other frames, and its stderr as `host.stderr {line}`) may be: past `QUEUE_BOUND` (8 MiB) of
   droppable lines the oldest go, a droppable line larger than the bound goes whole, and each is counted once, in the
   next attach's `dropped`. A line leaves the queue when it is written to a daemon (`written`). The relay also keeps
   what an attach adopts: the child's `repl.ready` payload, `next_id` (one past every request id given to the child)
   and `in_flight` (the requests given to the child whose `res` no daemon has had, in the order given, with their
   `eval_id` and the `owner` a request names beside its envelope, the window that numbered its run, which the child
   never reads). Limits: a line dropped while it was being written counts as dropped though the daemon had it; a `res`
   written into the lane is out of flight though its daemon may end before reading it.
7. **An attach is told what to adopt, then gets every queued line in order, and the child never waits on a daemon.**
   The host reads both of its child's streams whether or not a daemon is attached, into the relay. On a connection,
   `host.attach` is answered with one `host.hello` line and nothing follows it until that connection's `host.go`. The
   hello names the serving process's `pid` and `created` (platform's `self_identity`, so platform's challenge proves
   it), `host` (1), `version` (this crate's, which is `sotd`'s), `survives` and `project` from the launch (on Windows
   `survives` is false for a host in any job, which platform's `winjob::in_no_job` says at its start, since a job above
   its daemon's that forbids breakaway keeps it), and the relay's `ready`, `next_id`, `in_flight` and `dropped` (guarantee 6). From `host.go` on, every queued line is written
   to that connection, oldest first, and leaves the queue once written, until `host.detach` (the daemon's end): then one
   `host.detached` line follows the lines written before it, the connection closes, and what is still queued waits for
   the next attach. Limits: a line written before the marker that an ending daemon does not read within its wait is
   lost; a hello over `MAX_HELLO` (a very large
   `repl.ready` payload) is refused by the daemon's exchange; at the host's end (guarantee 3) what the child wrote
   reaches the attached connection before it is closed only within 1 s for both streams to end and 1 s more for the
   queue to be written; after `host.go` a second `host.attach` on the same
   connection is not answered; a host that cannot read its own identity names `created` 0, and no attach to it is
   proven.

8. **The daemon's end of the lane attaches only to a proven host, and ends one that does not end when asked.**
   `client::attach(dir, wait)` connects to the folder's endpoint through platform's `connect_own`: nothing there (no
   name, or a socket with no listener, `is_endpoint_absent`) is `None`; then platform's challenge
   (`PlatformEndpoint`) with `HostExchange` within `wait`: no answer within it (`Undetermined`: an end of file or the
   wait passed, as from a host that is ending) is `None` too, and nothing of it is used; a wrong answer (`Foreign`) or
   a hello whose `host` is not 1 is an error; then `host.go`, and a `Lane`: the proven process, the hello, the host's
   lines, and `Lane::send`, whose writer task writes the daemon's lines in order. `Lane::end(dir, wait)` sends `host.end` and waits for the folder's
   fence to be free (`fence_free`: each look takes the fence and drops it at once); past `wait` it checks the proven
   process again (`reverify`), terminates it, and waits `wait` more, an error while the fence is still held; it never
   terminates the caller's own process (an in-process test's host). `client::lane_end(dir, wait)` reads why a lane
   ended: a fence still held within `wait` is `Taken` (the host lives and another connection took its lane); a free
   one is the host's record (`take_ended`: `ended`, read once and removed) or `NoRecord` (a killed host). Limits: a
   look at the fence holds it for an instant, so a host starting then waits on platform's retry (250 ms) before it
   exits 70; the challenge holds one blocking thread for at most `wait`; a host terminated on macOS leaves its child
   running (guarantee 5).

9. **A program says which lane it speaks, and ends every host of its account.** `sotd repl-host
   --protocol` prints `wire::HOST` and exits 0 (`end_all::protocol`), so a program that is to replace another can be
   asked whether it reaches the hosts the other started: a `sotd` older than the REPL hosts fails the question.
   `sotd repl-host end-all` (`end_all::run`) ends each host of `end_all::lanes` (on Unix each `repl-*.sock` in
   `runtime_dir()`; on Windows the pipe of each REPL folder in the state folder, `workspaces/<row>/repl`), all at once, within `end_all::WITHIN` (11 s, a second over the waits below): `client::attach_at` within 2 s, then `Lane::end_proven`, which sends
   `host.end`, reads and drops the host's lines, and waits 4 s for the proven process's death; past it the process,
   re-verified, is terminated and waited 4 s more (never the caller's own process). It prints one line for each lane
   (`ended the REPL host <pid> of <lane>`, `no REPL host answers on <lane>`, or why it did not end) and exits 0 when no
   host that answered is left, 1 otherwise or when the folder cannot be read; a folder that does not exist has no
   host. `end_all::end_all()` is the same end for a caller in process, on a thread and runtime of its own.
   Limits: a host that does not answer the challenge within 2 s (a host that is ending, or a wedged one) is counted as
   none and not ended; it ends only the hosts of the folder its process resolves (on Unix `SOT_RUNTIME_DIR` or the
   discovery, on Windows `LOCALAPPDATA`), so a host bound under another folder, or on Windows a host whose REPL folder
   is gone, is not reached; on Unix it reaches every host of the account in that folder, not only those of one daemon's
   state root, so a second daemon of the account run by hand (another state root, the same runtime folder) ends the
   installed daemon's hosts when its own end ends them (sidecars' `host::end_all_hosts`); on Windows it reaches the
   hosts of its own state folder's rows only.

The wire also names the lane's endpoint for a REPL folder (`wire::endpoint`): `<runtime_dir>/repl-<hash>.sock` on Unix
and `\\.\pipe\sot-repl-<hash>` on Windows, the hash platform's `state_dir_hash` of the folder, which canonicalizes it, so
both sides name one endpoint for one folder.

## Calls in
`sot_sidecar_child::{julia::load_path, child::ChildTmp}`; `sot_containment::{Signal, Contained, process}`,
`sot_containment::guard::{require_one_thread, install}` (Linux); `sot_capsule::supervisor::fence::lock_supervisor`,
`sot_capsule::supervisor::birth_claim::{BirthClaim, InheritedBirth, Takeover, acknowledge_takeover}` (Unix),
`sot_capsule::endpoint::{Endpoint, PlatformEndpoint}`; `sot_platform::transport::connect_own`,
`sot_platform::identity::{challenge::ChallengeOutcome, peer::{PeerIdentity, PeerProcess}}`;
`sot_protocol::child_lines::ChildLines`; `sot_platform::host::{write_durable, paths::secure_socket_dir}`,
`sot_platform::transport::{listen_own::{bind_tokio, admit}, accept_policy::ACCEPT_SLEEP}`; `sot_platform::identity::exchange::{IdentityExchange, ExchangeDecode}`,
`sot_platform::host::state_dir::{runtime_dir, state_dir_hash}`, `sot_platform::identity::challenge::self_identity`,
`sot_platform::host::winhandle::harden_own_stdio`, `sot_platform::host::winjob::in_no_job`
(Windows); serde, serde_json and tokio (its `process::Command` and its signals).

## Calls out
`recipe::{load_path, command}` (the host); `host::run` (`sotd repl-host`, `rust/backend/src/main.rs`);
`end_all::{protocol, run}` (`sotd repl-host --protocol` and `end-all`, `main.rs`); `end_all::{end_all, lanes}` (the daemon's
end, `sidecars::repl::host::end_all_hosts`); `host::{Launch, Launch::args, Ended, EXIT_CONTENDED}`,
`client::{attach, Lane, lane_end, LaneEnd}` and
`wire::{line, INTERRUPT, STDERR}` (sidecars' REPL, `rust/backend/src/sidecars/repl/`; `Launch::args` rows' birth,
`rust/backend/src/rows/workspace.rs`); `host::serve` (the host, and the REPL's tests' in-process birth);
`wire::{HostExchange, Hello, InFlight, endpoint}` and the other op names, `client::{fence_free, take_ended, attach_at,
Lane::end_proven}` (this crate); `relay::{Relay, QUEUE_BOUND}` (the host).

## Does not
Resolve which julia runs (`sot-sidecar-child`), decide when a REPL ends, or know a row.

## Tests
| # | guarantee | test |
|---|---|---|
| 1 | one recipe | `rust/backend/src/sidecars/repl/project_tests.rs`: `repl_child_arguments_and_environment_match_selected_project` (a real Julia: the active project, the working folder, the load path's order, the workspace root and the parsed `--project` on every spawn route) |
| 2 | the hello is the one reply | `src/wire_tests.rs`: `the_hello_is_the_one_reply_of_the_host_exchange` |
| 3 | the host records its child's end | `src/host_tests.rs`: `a_host_records_its_childs_end_and_exits` (a stand-in child that writes 40 stderr lines and exits 3), `a_stop_ends_the_host_and_its_child`, `a_julia_that_cannot_start_is_named_in_the_record` |
| 4 | the lane | `src/host_tests.rs`: `a_host_end_on_the_lane_ends_the_host_and_its_child`, `a_host_interrupt_reaches_the_child` (a stand-in that traps SIGINT), `a_lane_line_reaches_the_child_as_it_is`, `a_new_connection_closes_the_old`; the account check is platform's (`the_tokio_listener_admits_only_its_own_account`) |
| 5 | one host per folder; what the child starts ends with it | `src/host_tests.rs`: `the_arguments_name_every_flag_once`, `a_launchs_arguments_parse_back_as_the_launch`; `rust/backend/tests/repl_host.rs` (the real `sotd`, Unix): `a_second_host_for_a_live_repl_folder_exits_70_and_an_end_frees_the_folder`, `a_repl_hosts_end_ends_what_its_child_detached` (Linux: a process detached into a session of its own, holding no display cookie, so only the guard reaches it), `a_claimed_host_tells_its_parent_the_pid_it_forked` (the durable parent's two descriptors, given by the test) |
| 6 | the relay's queue | `src/relay_tests.rs::the_queue_drops_the_oldest_droppable_lines_and_keeps_every_runs_end` |
| 7 | the attach; the child never waits | `src/host_tests.rs`: `a_host_names_the_requests_its_child_has_not_answered` (the platform's challenge and the hello's fields), `a_host_keeps_reading_its_child_with_no_daemon_and_keeps_every_runs_end` (20 MiB of frames and a 9 MiB line with no daemon; the `done` and the `res` after `host.go`), `a_detach_follows_the_lines_written_and_keeps_the_rest_for_the_next_attach`; `src/client_tests.rs::a_childs_last_answers_reach_the_daemon_before_its_lane_closes` (20000 answers, then the child's exit); a Windows host in a job says it does not survive, `rust/backend/tests/repl_host_windows.rs::a_windows_repl_host_left_in_a_job_does_not_say_it_survives` |
| 8 | the daemon's end | `src/client_tests.rs`: `an_attach_proves_the_host_and_relays_its_childs_lines`, `a_lanes_end_is_read_from_its_folder`; `rust/backend/tests/repl_host.rs::a_stopped_host_is_terminated_after_the_restart_wait` (Linux: the real `sotd`, stopped); a challenge with no answer is no host, the backend's `sidecars/repl/respawn_after_death_tests.rs`: `submit_after_instant_child_death_respawns` (a host that ends as it is dialed) |
| 9 | the lane a program speaks; every host ended | `rust/backend/tests/repl_host.rs` (the real `sotd`, Unix): `the_protocol_query_prints_the_lane_integer`, `end_all_ends_every_live_host` (two stand-in hosts in a runtime folder of the test's own, each with its child; a second `end-all` ends nothing and exits 0); `rust/backend/tests/repl_host_windows.rs::end_all_ends_every_live_host` (Windows: two hosts with a real Julia in REPL folders of a state folder of the test's own) |
