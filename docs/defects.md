# Known defects and open items

The one list of known defects and open items, grouped by the subsystems `package.md` names. A pass reads its own
subsystem's part; no session loads this file at start, and no `@` include may name it. A session files an item
here, and a landing that fixes one changes it in the same commit: the item moves to Closed as one line.

## Form of an item

`- **ID** [mark] text`. The id is UPPER-KEBAB and never reused. The text says what was seen, where (file and function;
line numbers go stale), and the fix when one was decided; it holds no investigation log. A person's report is told in
reported form, with its date and the person's role, and never as quoted words (the root `CLAUDE.md`). The mark says how the item is known, as the root
`CLAUDE.md` defines a known defect:

- `[person]`: seen in use by a person.
- `[session]`: seen by a session operating the product as a user.
- `[note]`: not seen in use; a note from reading code, or a red in a gate or a hosted run with no use behind it.
- `[feature]`: a wish, not a defect; it needs an explicit go-ahead before anyone builds it.

## The check

The local gate runs `scripts/tests/test-defects-check.sh` in every run, scoped or not. It fails with the id when a
landing record names an item that is not in this file. Landing records are the section "Landing records since
2026-11-06" of `docs/history/passes.md` to the end of that file. An id is a token of capitals and digits joined by
hyphens, with at least two parts that each hold two or more capitals, bounded by anything but a letter, digit,
underscore or a hyphen that joins more: `ROW-ID-MINT` and `WIN-IDLE-STATUS-50MS` are ids; `P1`, `P1-P4`, `B1-B5`,
`ALLDONE`, `RCG_SCOPE`, `SHA-256` and `UTF-8` are not. An id is known when an item line starts with it, in an open
section or in Closed. The check also fails on an id that starts two items, on an open item with no mark, and on a
tracked `CLAUDE.md` that cites this file in the form `docs/defects.md: ID` or `docs/defects.md item ID` after an opening parenthesis with no
known id, or with none. It does not prove that a fix moved its item to Closed; that is the landing's duty. The rule is
owned by `docs/CLAUDE.md`.

## platform

- **ENSURE-CONTAINER-TEST-ONLY** [note] `host::durable::ensure_container` (`rust/platform/src/host/durable.rs`) has only
  test callers now that the voyage folder is gone; delete it with its tests.
- **TEST-ISOLATED-TESTS-PORT** [note] The socket suite deleted with the lane servers held tests of
  `sot_platform::test_isolated` itself that have no counterpart in `rust/platform/src/test_isolated_tests.rs`:
  `privileged::{native_role, startup_failure_reports_status_and_capture, entry_failure_never_counts_as_native_proof,
  native_failure_retains_status_and_output}`, `read::{setup_and_read_failures_have_distinct_captured_phases,
  real_reads_preserve_eof_data_and_original_deadline}` and the diagnostics harness cases. Port them from
  `5e5197bcf:rust/log/tests/socket_unix/`.
- **TOML-READERS-FOUR** [note] Four hand-written TOML readers disagree (hosts, rows, settings, resume).
  `docs/ownership.md` already makes platform the owner and the `toml` crate the one parser; each owner converts its
  reader in its own pass.
- **PLATFORM-WINDOWS-GAPS** [note] The Windows `preflight_volume` has no test; `resource_dir` and the native launcher are
  owned APIs with no guarantee test; Windows durable removal has no parent sync.
- **NOREPLACE-NFS-EINVAL** [note] `publish_noreplace_refuses_an_existing_target_and_leaves_both_files` fails with `EINVAL`
  when `TMPDIR` is on an NFS (nfs4) home, seen 2026-11-08: `renameat2` with `RENAME_NOREPLACE` is refused there, with no
  existing target. The callers of `publish_noreplace` are agents `trust_declaration.rs` (`settings.toml` in the config
  folder) and `install/state.rs` (the `sotd.service` drop-in `state.conf`, published only when the default state root
  is refused); both write under the user's home and neither falls back on `EINVAL`; neither has been run on an NFS
  home.
- **DURABLE-WRITERS-LEFT** [note] Writers that still do not use platform's durable publish, left to their owners' passes:
  topology `store.rs` and `relay_units.rs`, agents `folder_trust.rs` and
  `account_links.rs` (which also needs a Windows no-clobber move), messaging `registry.rs` and `identity/self_file.rs`.
- **HOST-NAME-SECOND-READERS** [note] Second readers of the raw host name remain for their formats:
  `comm/identity/context.rs` (handles), `updater/src/lock.rs` (lock owner) and the window's resume file name. The
  window's two config-folder rules need a migration (fe-ui persistence).
- **PER-POINT-ARM-SERIALIZES** [note] The hold tool's in-process arms are exclusive per point even when their keys differ
  (`hold.rs`), so a test that fails while armed makes the next test arming that point fail with "another arm of it did not
  end within 30s", naming the wrong cause. Exclusive per point and key would fix the class; only in-process users meet it.
- **CHILD-RENAMES-NO-RETRY** [note] Three test children rename a file into place with `std::fs::rename`, which does not
  retry on Windows while a scanner holds the new file, as platform's renames do: `test_barrier.rs`, the capsule's
  `tests/supervisor/main.rs` and `contained_job.rs`. Route each through `publish_noreplace`.
- **BENEATH-TWO-WRITERS-WINDOWS-RECURS** [session] `two_writers_of_one_name_each_publish_a_whole_file` fails on about one
  hosted Windows run in 55. Six reds since the test was added (2026-11-08): a writer's `write_beneath` refused in four
  (main cf15468f1, run 42735292739, code 5; 90002ae5f, run 42799371530, code 5; 1a9f96c17, run 43306919232, code 5;
  5e2351570, run 43970451453, 2026-11-16, code 32, the rename now reporting the POSIX one's code) and the reader's open
  in two (5c2da1bac, run 43172516955; 7f364e24f, run 43888855282, both code 5; the second is
  WINDOWS-REPLACE-DELETE-PENDING). One writer failed each time and the other finished. Writer-side rate: 2 in 69 main
  runs before the handle closed at the rename (5f3e51af4), 2 in 111 since, so that fix changed nothing measurable.
  Hosted proof (2026-11-16, windows-latest, the platform test binary 300 times per branch, runs 43981545180 and
  43981549176, branches `platform/writers-proof-p0` and `-p1`): the turn closes one span. `a_writer_stopped_between_its_rename_and_its_close_does_not_fail_another`
  was red 300 times in 300 without the turn, each with `Err(Some(32))` for the second writer, and green 300 in 300 with it, so a writer's handle held on the final name
  does refuse another writer's rename for the whole retry window, and writers of one name in one process now take
  turns over it (platform guarantee 17; a writer in another process is not covered). The natural writer-side red did
  not occur: 0 in 300 without the turn (expected about 5 at the old rate), 0 in 300 with it, so what caused the hosted
  writer-side reds stays inferred (the other writer's handle on the name after its rename, for 250 ms or more) and the
  turn's effect on them is not shown. What the runs measured, each writer thread's longest over its 200 writes, across the
  300 runs: the span from a rename's return to its handle's close had a median of 3.6 ms (0.25 ms with the turn) and a
  longest of 193 ms without it (42 ms with it), below the 250 ms window; the longest rename call had a median of 20 ms
  without the turn and 27 ms with it, a 99th percentile of 128 and 333 ms, and a longest of 213 and 527 ms, so a single call can itself outlast
  the window. Defender ran in normal mode on the image. The reader side recurred: run 40 of 300 without the turn
  (and with the POSIX-first rename) failed a reader's read with code 5 (access denied), so
  WINDOWS-REPLACE-DELETE-PENDING's fix did not close it; none in 300 with the turn, which shows little (zero in
  300 happens 3 % of the time at the old rate). Reader side, from the logs and std's source (nothing ran on Windows
  for this): the red is one `std::fs::read` answering code 5, and no log says which of its calls (the open, or a read) or
  which NT status (delete pending, deleted and denied all read as 5); the test folded them into one error and the job kept
  three lines per panic (the test now names the call). Both writers finished their 200 writes in run 40, no writer was
  refused in any of the 600 proof runs, run 40 took 13.8 s (median 13.9) with its longest rename calls and
  rename-to-close spans at or below the medians, real-time protection off with `C:\` excluded (`WdFilter` and other
  filters still loaded). Reader-side rate per run of the test: 2 in 170 main runs with the classic replace first; with
  POSIX first, 1 in 300 on the branch without the turn and 1 in 600 on both; 3 in 770 all told (0.39 %, interval 0.08 %
  to 1.1 %); the two orders cannot be told apart (p = 0.30 and 0.12). Reader-side probe (2026-11-16, windows-latest,
  runs on `platform/reader-probe-p0`, nothing but counters and printing added): 300 natural runs, no refused read; by
  name, with four writers of 1,000 writes and four readers, 21.8 million reads, 9 refused in 400,000 replaces, and with
  two readers each in a process of its own, 31.7 million reads, 2 refused, so another process meets it as well. Every
  one of the 11: code 5 at the open (never at a read), NT status file deleted (`0xc0000123`), a rename in flight or just
  done, no fallback taken, and the open asked again at once answered in 40 microseconds to 2.5 ms. The writer's own
  handle on the final name does not refuse a reader (a test at the rename's hold point is green). The classic replace
  alone under a reader: 0 refused reads in 13.7 million reads and 20,000 replaces, too few to say. The reader side is
  fixed for platform's own reads by asking the open again within `RETRY_DEADLINE_MS` only on a status file deleted or
  delete pending (guarantee 15, `open_regular`); the two-writers reader reads through it; another program's read
  (the hook's `cat`, std's `fs::read` in other subsystems) gets the refusal (READERS-OF-REPLACED-NAMES-WINDOWS).
  Hosted proof with the rule in place (2026-11-16, `platform/reader-probe-p1`): 300 natural runs green, the rule's three
  tests green in all 300; by name, 11.7 million reads under four readers with 400,000 replaces, and 14.4 million under
  readers in other processes, no code-5 refusal got through, and the rule asked 10 and 7 opens again. A second state
  was seen, once in 100 stress runs, with the rule in place and not covered by it: 3 reads in one run, at the same
  moment, refused at the open with code 2 (not found), NT status `0xc0000034` (object name not found), a rename in
  flight (renames done 35 to 36), asked again about 7,800 to 8,000 times by the probe and answered after about 123 ms.
  A missing name is answered at once (guarantee 15), so the rule does not wait for it; the cause is unknown (the name
  is missing for as long as one rename call plus the probe's tight asking, which is far longer than the 40 microseconds
  to 2.5 ms of the first state). This item stays open for that reader-side state and for the writer side's unproven
  cause.
- **READERS-OF-REPLACED-NAMES-WINDOWS** [note] From reading code, never seen in use: on Windows a reader's open of a name
  at the instant it is replaced can be answered access denied (BENEATH-TWO-WRITERS-WINDOWS-RECURS measured it, in the
  reader's process and in another); platform's `open_regular` and `read_regular` ask again, a reader that calls std does
  not. Readers that can overlap a replace: the agent's `sot-selection-hook.sh` (`cat`; a refusal prints nothing, so a
  prompt goes without the shared selection, silently); `files/io.rs`, `files/preview/mod.rs` (one failed read, the next is
  right); the Julia kernel's and the agent's own reads of a saved file. Replaces that go through std's rename, with no
  retry and the classic replace first, and readers resting on "old file or new one": `comm/registry/registry.rs`,
  `comm/identity/self_file.rs`, `comm/mail/cursor.rs`, `comm/mail/inbox.rs`, `topology/store.rs`,
  `topology/relay_units.rs`, `agents/folder_trust.rs`, `install/record.rs` (its comment says "a reader sees the old file
  or the new one"), `files/preview/scale.rs`, `daemon_log/mod.rs` (all under `rust/backend/src`),
  `frontend/src/net/state.rs`, `frontend/src/ui/control/file_channel.rs`, `frontend/src/ui/persist/resume.rs`,
  `updater/src/manifest.rs`, `updater/src/pending.rs`, `updater/src/prepare.rs`. Two reactions are harsh: `rows/store/mod.rs`
  reads any read error as an empty file and the write that follows drops the sections it means to keep, and
  `frontend/src/net/state.rs` reads any error as no session file. Handled at each owner's pass: read through
  `read_regular`, or say the limit.
- **WRITE-DURABLE-TWO-WRITERS-UNIX** [note] From reading code, never run: two concurrent `write_durable` calls on one
  record use the same `<name>.tmp`. On Unix the second unlinks the first's temporary file and creates its own, and the
  first's `renameat` by name in `beneath_unix.rs` `publish` then publishes the second's unfinished file and answers
  `Ok`; on Windows the second fails at once on the first's share-read-alone handle. Guarantee 2 promises nothing for two
  writers of one record, so each caller rests on one writer per record at a time.
- **CHALLENGE-WIN-RAW-HANDLE-FUNCTIONS-NOT-UNSAFE** [note] clippy with its default lints, for the target
  `x86_64-pc-windows-gnu`, refuses four public functions of `identity/challenge_win.rs` that take a raw handle and are
  not `unsafe` (`wait_handle`, `terminate_handle`, `creation_filetime_bits`, `authenticate_steps_1_to_3`). No lint line
  of the hosted runs or of the local gate shows it, since each runs clippy with `-A clippy::all`. Seen in a session's
  own clippy run in December 2026; no fix is decided.
- **PEER-OWNER-LINUX-LOOKUP-READS-THE-TABLE-ONCE** [note] The Linux owner lookup (`identity/peer_owner/mod.rs`,
  `imp::lookup`) reads `/proc/net/tcp` once and answers unknown when the peer's row is not in what it read. The kernel
  resumes each page of that file by position, so a row removed before the position while the table is being read could
  make the read skip the peer's row, and a real connection would be refused. Not seen: a probe on 2026-12-17 saw no
  skip of 8 held rows in 7,000 reads under churn, which does not rule it out. A way that reads no table: one
  `sock_diag` query for the connection's own two addresses and two ports.

## wire

- **WIRE-PREVIOUS-SHAPE-TESTS** [note] Ten op families have no previous-shape test (agent, browse, lane, monitor, pages,
  pty, repl, update, workspace, the preview payloads); the defaulted-field rule is a maintenance obligation serde does
  not enforce.
- **WIRE-BLOB-BLOCKING-TWIN** [note] `write_frame_blocking` has no blob path and so no twin of the async writer's blob
  check.
- **LANE-BUILD-DELETE** [note] Delete `DaemonVersion.lane_build` and `sot-fe version`'s build words in the release after
  0.7.0; no protocol-3 reader passes hello any more.
- **PAGE-REPLY-UNSAFE-CHAR-PARTIAL** [note] `page_reply::unsafe_char` (`rust/protocol/src/page_reply.rs`), which the
  chat drawer also uses to clean names, does not list the deprecated format characters U+206A to U+206F, the soft
  hyphen, the tag characters (U+E0001, U+E0020 to U+E007F, which can carry hidden text) or U+180E, while
  `docs/integration.md`'s page reply row says it refuses "invisible formatting characters". None breaks a line. Found by
  B5f's reviews, reading code; never seen. Chat's mail body (`sot-chat` `mail::body`, B3b) passes them on to the agent
  that reads it, so mail can carry text a person reading it does not see; B3b's review's probe built such a body (tag
  characters, U+00AD and U+180E all present). The fix is wire's: one rule for every reader of the text grammar, its own
  landing.

## topology

- **STATUS-NO-DAEMON-READS-AS-EOF** [session] Seen by a session on 2026-12-18: for a Windows computer where no daemon
  had run since 2026-12-04 (it had restarted and nothing started one), the hub's `sotd status` said only `hello reply: eof
  after 0 byte(s)`, which a reader takes for a fault of the connection. The eof itself is by design (the bridge's reason
  line goes to the hub's journal; RELAY-SOCKET-HANG). Fix at topology's pass: the status line says in words that no
  daemon answers on that computer, with the reason the bridge gave.
- **RELAY-SOCKET-HANG** [person] On one user's hub the relay to a daemon-less host showed eof,
  `systemctl --user is-active sot-host-relay-<host>.socket` hung twice for over two minutes, and the user's session
  restarted its `sotd.service` 36 times and killed a "duplicate" daemon while debugging. Open: the hang is not
  reproduced and its cause is not established. The hypothesis that a non-interactive ssh without the user bus
  environment waits out D-Bus timeouts is refuted (systemd 255 and 259): with the environment, without it, or with no
  manager a call returns in 0.01 s, and a manager that accepts and never answers fails it at 90 s. Two minutes equals
  the session tool's default timeout, which fits a command cut by that tool but is a guess. The 36 restarts are
  explained (SOTD-UNIT-RESTART-LOOP), and their daemon-reloads could have overlapped the hang, but nothing shows that. The
  eof for a computer with no daemon is by design (the bridge's reason line goes to the hub's journal). What would
  settle it, from the hub for that hour: `journalctl --user -u sotd.service -o short-precise` (restarts 2 s or 152 s
  apart), the user manager's journal around the hang, `systemctl --user show sotd.service -p NRestarts`, the
  `daemon.lock` holder's command line and socket, and the exact command the session ran with its own timing.
- **HOSTS-SYNC-TIMEOUT** [session] An ssh install on a Windows box ended with `topology sync --hub <hub>
  failed (exit 2): ssh <hub> did not exit within 30s`, while the box's window link to the hub was up. Likely the install
  login has no key or agent for the hub. Read at topology's pass; the fix is a clear reason in the failure, not a longer
  bound.
- **ONE-LOGIN-CONSTANT** [note] Two constants hold one fact, "the window waits 30 s for one ssh login": the lane
  dial's bound and the control connection's `SSH_LOGIN_BOUND`. Make it one constant.
- **UNITS-WITHOUT-LINKS** [note] Units `sotd` writes should carry no `[Install]` section: boot start comes from a
  `default.target.d` drop-in plus the host condition, so `systemctl --user enable` and `disable` change no file and
  `hosts.toml` alone decides where each unit runs. This closes a hand-typed `disable` on one host of a shared home
  disabling the unit for every host. `sotd.service` is done; the relay socket units
  (`rust/protocol/src/topology/relay_units.rs`, `rust/backend/src/topology/relay_units.rs`) still carry `[Install]`, and
  the generated tunnel template and boot drop-ins are not written. A partial rule leaves the hazard on the tunnel links.
- **PARKED-SPARE-CLOSE** [note] Closing a gate does not end a parked spare login until it is used or its endpoint drops
  (`rust/topology/src/lane_client.rs`, `start_spare`, `take_spare`). Test: keep the endpoint, never take the spare, see
  the child end after close.
- **HANDSHAKE-PIPE-HOLDER** [note] The lane handshake reads stdout blocking and cancels the leader alone (`lane_child.rs`;
  `platform/src/identity/deadline.rs` waits for the body): the class containment's `Signal::output` bounded.
- **REFRESH-DEADLINE** [note] `SYSTEMCTL_BOUND` is per call and a refresh makes `2 + 3N` calls, so a stuck user manager
  can cost minutes.
- **RELAY-OPTION-SETS-TWICE** [note] `RELAY_COMMAND_LINE` and `SSH_OPTS` are two spellings of one option set, the relay
  unit has no login bound, and the shell bridge turns connection sharing on (`comm/lib/comm-lib-client.sh`).
- **STORE-NO-FSYNC** [note] Topology `store.rs` `write_atomic` does not fsync; platform's durable publish would.
- **SYNC-HOSTS-PATH-LITERAL** [note] Sync fetches the literal `~/.config/sot/hosts.toml`; the no-argument stdio bridge
  ignores the endpoint overrides, and its failure report can print twice.
- **TOPOLOGY-SOURCE-TEXT-TESTS** [note] `endpoint_tests.rs::the_windows_launcher_uses_the_label_this_module_derives` and
  the launcher test's "a call in Update-SotRemoteDial" case read source text; replace them with behavior.
- **TOPOLOGY-EDIT-RACE-RENDEZVOUS** [note] The concurrent-edit test lacks a rendezvous; the two-process sync race rests on
  platform's lock.
- **TOPOLOGY-DAEMON-HALF-REACH** [note] The daemon half of topology still reaches server, rows and the lease record; it
  moves behind handlers with the op table.
- **CLIENT-SELF-ENROLL** [feature] A laptop adding itself to the hub's `hosts.toml` during install has a trust
  question (a client writing the hub's host list). Today the docs say the hub-side command and the install fails loudly
  with it.
- **TOPOLOGY-APPLY-LISTS-ENABLED-TUNNELS** [session] On a hub whose three reverse tunnels were enabled and running,
  the dry run of `sotd topology apply` said it would enable all three (seen by a session enrolling a computer on
  2026-12-01, and again by the maintaining session). `enabled_hosts` (`rust/backend/src/topology/relay_units.rs`)
  reads `systemctl --user list-unit-files` for the family's pattern, and systemd 249 lists there only the tunnel
  template, as `indirect`, never an enabled instance, so the tunnel family always reads as none enabled; the
  per-host relay sockets are not instances of a template and read right. An apply would enable the same units
  again, which changes nothing, so the harm is a dry run that names changes it would not make and a second run
  that is not empty.
- **TUNNEL-BINDS-UNDER-THE-HUB-UID** [note] The reverse tunnel's command names the far socket
  `/run/user/<uid>/sot-relay.sock` with the uid of the hub's account, evaluated on the hub, while the far computer's
  programs look under their own runtime folder (`relay_endpoint`, `rust/topology/src/lib.rs`). The two agree only
  where the account has the same uid on both computers, as on computers that share a home; a far account with
  another uid gets no usable tunnel. From reading the unit, 2026-12-01; not run.
- **DAEMON-ONLY-COMPUTER-WITH-OWN-HOME-GETS-NO-MAIL** [note] The hub delivers mail to a computer that does not
  share its comm folder only over a link that computer's daemon holds, and `link_target`
  (`rust/backend/src/comm/mail/hub_link.rs`) gives a link only to a computer whose relay endpoint is `ssh:`, which is
  one declared `frontend`. A computer declared `daemon` alone, with a home of its own, has no link, so mail to its
  rows has no route; declaring it `frontend` as well, with no window on it, gives it the link (a session enrolled
  one so on 2026-12-01 and saw the link attached; mail across it was not yet tried). Neither the enrolling page
  nor the install runbook says so. From reading, 2026-12-01.

## containment

- **ESCAPED-HOLDER-MACOS** [note] A hosted run on main (2026-11-14, Rust run 43633631706, macOS, shard
  sotd-c+plat+inst) failed `signal::output_bound_tests::output_does_not_wait_for_an_escaped_pipe_holder`
  (`rust/containment/src/signal_output_bound_tests.rs`): `Signal::output` with a 2 s bound returned the command's
  status 0 instead of `TimedOut`, so the escaped holder (a `perl` fork after `setsid`, holding the pipe while `keep`
  exists) did not keep the pipe open past the bound. The test passed on every earlier run that day and nothing in
  containment had changed. Not diagnosed: whether the escapee died early, never inherited the pipe, or the leader's
  wait ran past the escapee's loop.
- **B15-REVIEW-NOTES** [note] `end_group` with a leader-exited group (`jobs -p` would miss it): the case has a test
  row (`leaderexit`), and the Git Bash stale-group hazard goes with the shell client's removal. `in-job.ps1`'s
  handle-based wait (C#) needs a Windows test computer. The gate's tool probes sit above its container check (add a
  probe-refusal test), and seven background steps started outside `set -m` should use the stub rule.
- **CONTAINMENT-UNTESTED** [note] No test covers: a failed request in `Held`'s Drop; the async `wait` keeping only the
  probe error; the fallback descriptor sweep above a lowered limit (`rust/platform/src/host/fd.rs`); the guard's
  deadline and an undeliverable kill (`rust/containment/src/guard.rs`); Windows console-group isolation of `interrupt`;
  macOS signal delivery to a real daemon; real folder removal off Linux. The Windows `Watched` is duplicated
  (`contain_tests.rs`).
- **GATE-LEFTOVER-PER-JOB** [note] The gate's leftover census runs once, after every job, so a test that leaves a
  process fails a whole gate only when its job ends within the process's life of the census: the escaped holder ran
  green for nineteen days (GATE-LEFTOVER-ESCAPED-HOLDER). Running each test binary under a child subreaper that lists
  what it leaves would fail that job every time. Also unchecked: the REPL respawn test's grandchild `sleep 30` stays in
  its launcher's group and is ended with it, but no assertion says it is. Found by that fix's diagnosis and review.

## lifecycle

- **SHUTDOWN-BOUND-TAIL** [note] The backstop starts the terminal at `SHUTDOWN_BOUND`, the terminal's fire and folder
  waits add up to 4 s, and the backstop is armed after the listener's teardown (`lifecycle/shutdown.rs`,
  `server/listen.rs`). Charge the tail inside the bound, with a test of the process's exit
  (`rust/backend/tests/daemon_lifetime/outcomes.rs`).
- **RETIRE-TESTS-ASSUME-THREAD-RUNS** [note] `lifecycle/retire_tests.rs`'s 400 ms bound and its `RETIRE_WAIT` bound (through
  `terminal_retiring`) assume the retirement's step thread is scheduled within them; `retire` returns at its deadline whether or not that thread has run, so a loaded
  host can break them (the same assumption the chat stop test made, CHAT-STOP-STATUS-UNDER-LOAD). Not seen red.
- **MAC-NO-QUIT-KEEPING-SESSIONS** [note] On a Mac the quit action is bound to `Cmd+q` (Primary is Command there;
  `keybindings_tests.rs` pins the label), and macOS's default Quit menu item has the same key, so the menu is expected
  to take it first: the window never turns that menu off and defines no key-equivalent override. The native Quit is a
  plain close (`App::exiting` calls `native_close`), so the question that keeps the daemon and sessions running is
  expected never to show on a Mac with the default keys, and a Mac that runs its own sessions has no known way to quit
  and keep them; the update mark's ready words cannot be followed there. Found by a review reading the code and the
  windowing library; not tried on a Mac. One press of `Cmd+q` in the navigation pane on a Mac decides it.
- **WINDOW-KILLED-WITH-DAEMON-ENDS-ROWS** [note] A window on the daemon's own computer holds a lease, recorded in
  `held.json`. When that window and the daemon are killed together (a logout, a stop of the user's service manager, a
  reboot with the window open), the record stays, and the next start reads it (`lifecycle/lease.rs`, `startup_plan`):
  a record of another boot plans Cleanup, and holders recorded in the same boot plan a wait of the handover bound that
  ends in a shutdown when no window answers. Either ends every row through rows' end API (`lifecycle/startup.rs`),
  which removes the rows, not only their processes, and nothing tells the person before or after. That is the lease's
  rule applied to a window that never chose to close. From reading the code before a planned stop of a hub on
  2026-11-22, where no window ran on that computer and the start resumed every row; not seen. Decide at lifecycle's
  pass whether a start that finds a record its window never closed keeps the rows.
- **CLAIM-EXIT-OWNER** [note] `Signal::claim_exit` belongs to lifecycle's terminal, not containment.
- **LEASE-REJECT-NO-DEADLINE** [note] The lease's malformed-line refusals use the undeadlined `reject` in a loop that
  continues (`lifecycle/lease.rs`), so a lease peer that never reads can fill its buffer; wire's `reject`
  (`sot_protocol::reply::reject`) is unbounded, as are `hand_off`'s `bad_request` and every other `reject` (`conn.rs`),
  though one small frame fits the buffer and none was seen to park.
- **CONVERGE-ENDS-ROWS-WINDOWS** [session] Under a 0.6.6 supervisor, a converge's stop-before-apply on a Windows box ended
  the box's sessions (the daemon logged `ended=2`), twice. A later update by the 0.7 launcher kept a row, so the case
  read as only the 0.6.6 launcher's; not proven. Needs a real Windows 0.7-to-0.7 converge that records job membership,
  since supervisor spawning keeps a no-breakaway fallback (`rust/backend/src/rows/spawn/detach.rs`).

## server

- **START-PROBE-MISSED-A-LIVE-LISTENER** [note] A red in a hosted run, 2026-12-14, once in 40 runs and gone on its
  rerun: on macOS 27, `server::listen::tests::the_start_probes_tell_missing_and_stale_from_live` saw
  `refuse_live_socket` (`server/listen.rs`) return no refusal for a socket the test's own thread was listening on and
  would have answered. The log shows the test ended within 91 ms, so the probe's 2 s reply bound did not run out, and
  the listener thread printed nothing, so it most likely never got a connection: the probe's connect was refused or
  found no socket while the listener was bound. Not reproduced in 1000 runs of the test alone, nor in the macOS job's
  test set at its three threads, both on Linux; the cause is not found. A real start is still fenced by the daemon
  lock (`lock_daemon`), so a probe that misses a live daemon does not by itself start a second one where the
  computer has a state root. The test now reports, when the probe sees none, whether the socket file exists and what
  a second connect finds, so the next red says which. Also from reading: `replies` reads an interrupted read as no
  reply.
- **DAEMON-LISTENER-OWN-COPY** [note] The daemon's server keeps an owner check of its own (`rust/backend/src/server/listen.rs`
  `same_account` and its peer read) beside platform's `transport::listen_own`; moving it is the server's pass.
- **EVENT-TO-A-CLOSED-PEER-IS-AN-ERROR-END** [note] Met as a race in a test, 2026-11-22, never seen in use: an event written to a peer that has just closed fails its write, and the connection's handler then ends with an error where a peer's close alone ends it cleanly (`rust/backend/src/server/conn.rs`, `select_once`; in the product one warning line from `server/listen.rs`). It is true of every event. It was met when the end of a disk reading was always told as an `update.state` event: a window's hello begins a reading, the reading's end wrote an event to a client the test had just dropped, and `server::context::tests::only_a_named_frontends_connection_may_share_a_selection`, which requires a clean end, failed about one looped run in twelve. A reading's end is now told only when it changes the state, which happens only in a fixture that waits for the event, so no test meets it; the product still can, whenever a reading changes the state while a client closes. Not fixed.
- **ADMISSION-OP-SCAN** [note] `rust/backend/tests/admission.rs` `op_names` lists the ops by scanning `ops/mod.rs`'s
  source, against the rule that no test proves code by scanning its text; read the op table through code (an exported
  list of op names).
- **FINISH-DISPATCH-BYPASS** [note] `file.download`'s pre-stream failure (`files/transfer.rs`) and reauth's errors
  (`rows/reauth/mod.rs`) bypass `finish_dispatch`, so an oversize error closes the connection instead of answering
  `envelope_too_large`.
- **RUN-ERROR-DROPS-STATE-LOCK** [note] An error return from `run` drops the state lock before the terminal runs
  (`server/mod.rs`, `main.rs`).
- **TWO-STARTERS-ONE-SOCKET** [note] Two starters on different state roots can race on one socket path
  (`server/listen.rs`).
- **ACCEPT-SELECT-DEPARTURE** [note] The accept select can take a ready connection while the departure is also ready
  (`server/listen.rs`).
- **PROBE-TRICKLE-UNTESTED** [note] No test trickles a probe reply one byte at a time.
- **WIN-PIPE-OPEN-NOT-REPLY** [note] On Windows a pipe open proves no reply (`server/listen.rs`), and the inbound buffer
  size is only a hint.
- **SERVER-ROOT-REACHABLE** [note] The G14 rule beyond the private submodules is a convention: root-level server items stay
  reachable inside the one crate until the services are crates.
- **SUCCESSOR-START-PROBE** [note] Code comments cite this as "queue item 21". A successor `sotd` started while a child of its killed predecessor is
  mid-exec (still holding a copy of the old listener) could read the old socket as live and refuse to start. Unobserved;
  the window ends at the child's exec and a supervised start retries. Candidate fix: the start probe counts a listener
  live only when it replies, not on a bare connect.

- **REPL-AWAY-NOT-TOLD** [note] While the window used last is away, a `wglshow(fig)` browser frame opens on no window
  (`repl_frame_for` takes `in_use().ok()`), and the REPL run that served it is not told: the collected output carries no
  browser frames, so `sot-fe repl run` returns ok and the session cannot say why no figure showed. Rule to build if seen:
  the run's collected output names the away computer. Sidecars takes part.
- **ROSTER-NO-REAP** [note] A lease or lane connection that has left the loop is not in the roster, so nothing reaps one that
  never pings; the lease has its own ticker and the lane its pipe's end (`conn.rs`).
- **ACCEPT-STOP-UNTESTED** [note] The accept loop's stop before any row is touched (lifecycle's guarantee 5) has no test that
  connects after the departure; only the order of `run_local`'s tail holds it (`listen.rs`, the break, then
  `drop(listener)`).
- **INLINE-DISK-OPS** [note] `INLINE` still holds ops that wait on a local disk (`file.write`, `file.delete`, `dir.create`,
  `concept.write`): on a network filesystem they hold the loop, and with it the ping (guarantee 10's limit).

## rows

- **CODEX-TURN-OWNERSHIP-LIMITS** [note] A Codex row takes work-state ownership at a root prompt with complete
  conversation and turn ids. No state hook reads the binding file or writes on rebind. A switched conversation
  inherits the previous floor until its first prompt, and a join can restore the earlier floor from the ordinary
  pre-join mark. The join and mark verbs, mail tick and feedback file keep their existing keys and behavior. A
  compaction that sends no prompt owns nothing. Scratch-home trials on Codex 0.171.0 recorded the Interrupt
  and Stop sequences and child ids. A real row's interrupt and an older event arriving during its next turn
  remain to be observed.
  A new prompt between the Stop's single ownership check and its mail tick lets the earlier Stop write the tick and raise a hold.
  An owner left by a turn with neither Stop nor Interrupt survives a lost prompt write, so the newer turn runs unowned
  and the stale owner's own late events still pass until another root prompt.
  The 24 distinct turn ids measured on Codex 0.171.0 were UUIDv7s in time order, and other forms pass the age check.
  The Codex prompt and permission hooks each copy their input once before parsing, as the heartbeat and Stop hooks already do.

- **MAIL-ALONE-MOVES-NO-SESSION** [person] The maintainer asked on 2026-11-22 that a session another session writes
  into is moved in the session strip's recent order. That is served where something is typed into the session: a
  line typed through the agent control surface, a new child's first line, and the wake's line when mail reaches an
  idle Claude session (rows' contract, Activity). A Ready Codex session is asked through Codex's own queue and
  nothing is typed into its terminal, so the typed-input rule does not move it; by the code the turn that follows
  moves it, since a Codex session's hooks stamp its work state at a turn's start, and that is not seen in a live
  session (CODEX-WAKE-QUEUE-LIVE). It is not served for mail by itself where nothing follows the mail: mail filed to
  a busy session (its own heartbeat restamps it within a minute, the mail does not), to a Codex session that is not
  Ready or has named no conversation, or to a session whose wake is refused (a dialog on its screen, a person's
  draft in its box) leaves that session where it was. Not built: whether a filed message should count as activity
  in the session it is filed to waits on the maintainer's word; counting it would give a row's last activity a
  second writer, messaging, on whichever computer files the line.
- **JQ-16-FLOOR-CHECKED-BY-NAMES-ONLY** [note] Review probes found jq programs that newer versions accept and 1.6 refuses. The gate uses newer jq and checks variable names in source. Hooks suppress jq errors, so a rejected effort filter reports unknown on a 1.6 host while the gate passes. This has not been seen in use. Run the hook suites under a pinned jq 1.6 as the gate does for Bash 3.2.
- **CODEX-STOP-LOSES-EARLIER-MARKER** [note] From reading `comm-status-idle.sh`: a Codex Stop reads the closing marker in its final-message payload. If unread mail holds that reply and the continuation omits the marker, the hook cannot recover it from the earlier Codex reply because the transcript slice for markers runs only on the Claude path. This has not been observed in a live row.
- **BOOT-STARTS-EVERY-ROW-AT-ONCE** [session] After a computer's boot the daemon started all of its 29 rows at once
  (2026-11-17, three boots of one hub, 33 to 37 supervisor launches within 4 to 7 s each time). On a computer with 32
  threads the load average was reported near 340 for about five minutes (reported, not measured); `workspace.list` replies took up to 49 s; 85 of the
  96 tool servers the agents launch through npm missed their 30 s connect bound (1.5 to 3.2 s on a quiet start); the
  sessions joined about 4 minutes after their launch (6 to 7 s on a quiet start); and 25 of 29 session starts failed
  on the registry lock (SESSION-START-FAILS-ON-A-HELD-REGISTRY-LOCK, under messaging). Cause: the boot resume
  (`run/resume.rs`) held its bound of four spawns only until each supervisor first answered, tens of milliseconds, so
  nothing bounded the agents' starts. Built: the boot resume begins a row whose supervisor does not answer at least
  3 s after the last, in the window strip's default order, and lists a row waiting its turn as `queued` (rows'
  contract). Open until a boot of a hub is seen to start its rows spaced while the daemon answers.
- **ROWS-ROLLBACK-TEST-RACE** [note] `rows::ops::create::tests::rollback_tests::a_destroy_during_a_failing_create_stays_destroyed`
  panicked `no row with task new task` (`create_tests.rs`, its registry lookup) once in a whole local gate run on
  2026-11-10 whose change touched only the window, and passed in the day's other whole runs: a state the test does not
  own, not yet found.
- **STATE-ROOT-CHECK-NEW-FOLDER** [note] `state_root_inside_project` (`rows/spawn/state_root.rs`), the refusal of a row
  whose state folder lies inside its project root, canonicalizes both paths and keeps the raw spelling of one that does
  not exist. A row's state folder does not exist at its first launch, so where the canonical spelling differs from the raw
  one (Windows, whose canonical paths carry `\\?\`; a project root reached through a link) the check can answer "not
  inside" for a folder that is. Read from the code after a hosted Windows run of the trust restart's leg test, whose
  failed spawn on a missing state folder inside the root was not refused there; the test now creates the folder.
  Fix at rows' pass: compare the folder's nearest existing ancestor, canonicalized, with the rest appended.
- **DEGRADE-TEST-ROW-SCOPE** [note] `platform::capsule_launch_degrades_when_no_user_scope_is_available`
  (`rust/backend/tests/capsule_workspaces/`) fails when the test itself runs inside a Ship of Tools row: its witness, "not
  in a `sot-row-*.scope`", reads the row the test runs in as the daemon's. Seen on a build computer, on main and with the
  activation change; green on the hosted runners. Fix: a witness the test's own place cannot fool (not in the scope the
  daemon would make for this row, or in the test process's own cgroup).
- **WORK-STATE-HOOKS-READ-FILES** [note] The work-state shell side reads and writes daemon-owned files by hand:
  `comm/work_state/hooks/comm-status-heartbeat.sh` gates on the registry file existing, `comm-status-idle.sh` gates its
  mail check on the inbox being readable, `comm-status.sh` writes turn, question and dialog markers, and
  `comm-turn-auditor.sh` reads and writes its signature under `comm/state/`, which messaging's contract claims. With those
  paths unreadable the hooks skip work their subcommands could answer. Route them through `sotd work-state` and
  `sotd comm`, and split the Stop script's mail check from its work-state half.
- **WIN-FENCE-PRECLAIM** [note] On Windows the daemon spawns the supervisor directly (`rows/spawn/detach.rs`) and the
  supervisor takes its fence after it starts (`supervisor/mod.rs`), unlike Unix, which claims it before the fork. A
  supervisor that exits in that window leaves no fence file, so the watchdog's first-start recheck and boot resume read
  the row `stopped`. Windows retirement also releases the proof fence before its rename (`rows/state_folder.rs`). Claim
  the fence before the spawn and hand it over, as Unix does.
- **DIALOG-ROW-STAYS-GREEN** [session] A row sat on a Claude Code permission dialog for about 31 minutes in its first turn
  and stayed green; the contract says it reads red within one dialog tick (5 s). The reader (`screen::dialog_of`)
  recognizes a capture of that dialog, and a scratch row with a real permission dialog read red within 6 s, so the fault
  is in that row's reads (phase not Ready, an attach refused, a screen past its 3 s wait) or an unreadable registry, all
  of which skipped silently. A diagnostic now logs each dialog write at info and the first unread tick of a run with its
  reason. Next: when a row stays green on a dialog again, read the `comm dialog:` lines in `sotd.log`. A feature was
  asked beside it: after a dialog stands about a minute, the daemon files one line to a configured handle, once per
  dialog.
- **REAUTH-TRUST-LOST** [session] After 23 rows were moved to another account with `sot-fe reauth` within 20 s,
  7 of the 23 roots had no accepted entry in the new account's `.claude.json` and 3 sat at Claude Code's folder-trust
  dialog. Seen again on 0.7.0 (2026-11-06 and 11-07, three roots, two accounts), with every trust outcome logged. Cause,
  measured there: a lost update. The daemon logged `Recorded` for each root before its leg started; Claude Code's backups
  minutes later held no entry; Claude Code 2.1.319 saves the file under its own lock by reading it again and renaming its
  copy over it, and the daemon's write (`agents/folder_trust.rs`) is outside that lock, so a neighbor leg's start-up save
  replaced it. All three losses came 0.58 to 0.81 s after another leg on the same account started (3 of 6 records written
  within 1 s of a start were lost, none of 15 written 1.44 s or more after one). Built (rows, `run/trust_restart.rs`): the
  dialog tick reads every Ready Claude row whose started leg has not shown its main box, and at the folder-trust dialog with
  the root under the declared prefix stops the leg and spawns it again with the same argv (a reauth's `--resume <id>`
  kept), under the row's guard, once per row until a main box shows; the new spawn records trust again. A second sight, a
  root outside the prefix and the already-trusted variant (option `No, continue without these permissions`) are left to
  their person. The restart waits, tried again at the next tick, while this daemon started a Claude leg on the same trust file
  less than 2 s ago, since its own record is the same unlocked write; the check is made before the stop, and starts by
  another computer's daemon or outside any row are not seen. A stop or spawn that fails leaves the row resting or at its
  dialog. Never keys. Tests: `capsule_workspaces::work_state`
  (a reauthed leg and a watchdog-restarted leg, each with a stub that loses the record) and the unit tests of
  `rows/run/trust_restart_tests.rs`. Open, not closed: those tests use a stub, never Claude Code, so they do not show the
  recovery against the real lost update, the wait against a live neighbor start, or macOS (its dialog is uncaptured; a
  wrong reading fails closed); it closes when a person has seen a lost record recovered in use.
- **REAUTH-STOPS-AT-ANOTHER-ACCOUNT-DIALOG** [session] After about sixteen sessions were moved to another account with
  `sot-fe reauth` on 2026-12-01 (0.7.5, Claude Code 2.1.334), one stopped at a dialog of Claude Code that says the session
  belongs to another account and offers three choices, the mark on the one that exits; the others came up at their main
  box. Seen by a session reading that row's screen. Nothing in the launch recipe, the reauth or the dialog tick knows this
  dialog, so the row waits for a person, and an Enter typed into it (an answer from a page, the wake's line) would take
  the exit. The cause of the difference is not known. What is known of the one row: it was started that day by another
  session, its folder is a git worktree outside its project's main clone, and it ran the reauth inside its own turn, as
  the others did. Next: read the screen of the next worktree session that is moved; a fix (the dialog tick answering it,
  or the resume avoiding it) waits on what triggers it.
- **WRAPPED-DRAFT-READS-DIALOG** [note] A person's draft that wraps (or holds a newline) puts the cursor's row out of the
  box's one line, so `input_refused` returns "not in an input box" and `page_reply::refusal_name` names it `dialog`; the
  person is told a dialog is open when it is their unsent text. Rule if seen: a box identified by its two rules with text
  rows between reads as a draft, the quote reads the cursor's row, and a multi-row box is named "input not empty".
- **WAKE-TESTS-FAIL-UNDER-THE-PARALLEL-GATE** [note] In one local gate run at load 21 to 25, four `comm_wake` tests failed
  (one because `workspace.create` answered "capsule supervisor spawn failed: the durable parent is gone; restart the
  daemon", three past their 30 s bound) and passed one at a time minutes later. The durable parent is marked gone only
  when its channel ends (`rows/spawn/durable/proxy.rs`, `route`), and the test keeps no daemon log, so why it ended is
  unread. In use a daemon whose durable parent dies would start no capsule row until restarted. Log the channel's end
  (the error, the parent's exit status) and keep a failing wake test's daemon log in the gate's folder.
- **ROW-RESTART** [feature] One restart action for a row in phase `terminal` or `ended_no_respawn`: daemon op
  `workspace.restart` owned by rows, `sot-fe restart <ws> [--resume <id>]`, Shift+r in Sessions; same workspace id and
  handle, a fresh leg, resume by id on request. Recorded as unbuilt in the rows contract.
  `workspace.restart` is built for a Ready Codex session (its agent stopped and started again with the row's recipe,
  in a new conversation; refused during a turn, for the asker's own session and for a session that is not marked); the
  rest stays unbuilt: a row in `terminal` or `ended_no_respawn`,
  Claude rows, `--resume <id>` and Shift+r.
- **PTY-INPUT-MARK** [note] A row's prompt carries no record of how its bytes arrived. `pty.input`, and so
  `sot-fe type`, types any bytes into any row for any process of this OS account, unmarked, Enter and editing keys
  included, and `ccx --queue` passes any line to a Codex row's conversation, so a prompt with no mark is not evidence
  that the person typed it; and a prompt that begins `[sot-page] ` is not evidence of a page's reply, since `pty.input`
  can type that text too and any process of the account can reach the page-reply door itself. Reported by the lab's
  coordinating session on 2026-11-22, from another tool's review; not seen misused. A plan exists (into an agent row,
  the product's doors type only their own marked lines, and a program's keys are only Escape and Ctrl-C); the
  maintainer set it aside on 2026-11-23 until 0.7.5 or later. Within one OS account nothing will tell the person's
  keys from a program that speaks the row socket's protocol or drives the window.
- **TEST-REAPER-LIMITS** [note] The test reaper (`rust/backend/tests/support/reaper.rs`, closing TEST-CAPSULE-OUTLIVES-TEST)
  is Linux only: a killed test leaves any macOS capsule (`Env`'s `Drop` never swept one there) and a Windows capsule that
  broke away from the test's job. It runs inside the test's control group, so a kill of the whole group takes it too;
  that is how `user-manager-tests.sh` runs its tests (`in-container.sh --user-manager`, whose unit ends the group with
  SIGKILL while its rows are scoped outside it), so a test killed there still leaks its row's scope (read from the
  scripts, not observed). It does not end a daemon a suite starts outside `Env` and never tells it (the daemons of
  `live_socket`, `ping_reaper`, `hub_link`, `topology_set`, `active_frontend` and `window_lease`'s lock tests, each the
  test's own child), a birth in flight past the sweep's 2 s, or a process a row's agent started outside its process
  group. A forked child of a test that has not yet exec'd holds the pipe's writer and delays the cue. A daemon is told
  at its launch and known by its command line, which reads empty until its exec is over
  (REAPER-CHECK-READ-BEFORE-EXEC), so a test killed within that time of a launch leaves that daemon running. The fix
  would be a second ender in each place, or one ender run by every test (`Drop` closing the pipe and waiting for the
  reaper).
- **TYPED-SIDE-QUESTION-WITHDRAWS-A-STANDING-CARD** [session] Seen by a session on 2026-12-03: a prompt a person types clears the row's open question (`Event::Prompt` with `Origin::User`, `rust/backend/src/rows/work_state/mod.rs`), answered or not, so a side question typed into the pane while a card stands takes the card out of the Queue, and the session had to stamp its question again. The session's words say to end that turn with the same question line again, once; nothing checks that it does. Not fixed here: a question that stands through a typed prompt needs its own landing.
- **STOP-HOOK-READS-A-QUESTION-LINE-IN-A-FENCE** [note] From a review reading `comm-status-idle.sh` on 2026-12-03, older than the card words: the closing-marker scan takes the last line in the whole turn that opens with `SITREP-QUESTION:`, `SITREP:` or `SITREP-WAITING:`, wherever it stands, so a well-formed question line inside a fenced example in a reply, with ordinary prose after the fence, stamps the row blocked. Not seen in use.
- **QUESTION-DIALOG-REPLACES-A-STANDING-CARD** [note] From a review reading the dialog hooks on 2026-12-03, older than the card words: the row holds one question, so a question dialog Claude Code opens while the session's own card stands replaces that card (`comm-status-blocked.sh` stamps the dialog's text), and the dialog's answer then clears the one question left. The earlier card is lost with no word. Not seen in use.
- **UNMEASURED-PERSON-TURN-READ-AS-SHORT** [note] From a review reading `comm-status-idle.sh` on 2026-12-03: a turn a person started reads as under the effort line, so it gets no effort nudge and, since the card words, no `?` reminder and no auditor question check, when the hook cannot measure it: no transcript path, a tail shorter than the 3000-line limit with no prompt record, a tail with no Claude records, a Codex rollout whose start is outside a full tail, or a duration it cannot read with under eight tool calls. A full tail with no prompt record is measured as lower bounds, so the effort nudge can still fire on the tool count. It fails toward silence. Not seen in use.

## capsule

- **ROW-SOCKET-FOLDER-NOT-MADE** [session] Seen on 2026-12-03 by a session running the manual's media script: a daemon
  started with `--socket` on a path of its own, under a runtime folder that held no `sot` folder, started no session.
  Each session's supervisor ended with `could not bind the row socket: io: No such file or directory`, the daemon
  logged that the lane did not settle, and the window showed the session as ended. A session's socket is bound in the
  runtime folder's `sot` folder, and in that run nothing made the folder; the media script now makes it before it
  starts its daemon. An installed daemon on its default socket was not seen to fail this way. Not fixed, cause not
  read further.
- **PARKED-CLIENT-CUT-COUNT** [note] `fe_attach`'s parked-client test asserts "a parked client was cut" from the
  statuses its worker saw since the worker started, but the supervisor's first dial in its start tick can be Unproven
  (guarantee 4's limit), so on a runner with four CPUs the assertion fails about 5 runs in 100, at the base of the fix
  that closed PARKED-RESYNC-COUNTED and after it. A red with no use behind it. Fix: count the statuses from the parking.
- **MACOS-SOCKOPT-RECORDS** [note] Two records of when macOS refuses a socket option disagree. The foreign-peer row test
  (`rust/capsule/tests/row.rs`) rests on xnu's `sosetoptlock`, which refuses an option on a socket shut in both directions;
  `rust/capsule/tests/macos_kernel_facts/peertoken.rs` and `rust/backend/tests/shell_dial.rs` say Darwin refuses
  `SO_RCVTIMEO` on an accepted AF_UNIX socket and honors it on a connected one, while the row server sets it on accepted
  sockets and passes on macOS. Settle the peertoken observation with a macOS run and make the records one rule.
- **CAPSULE-ATTACH-DURING-SPAWN** [note] A driver's attach resizes the terminal through the run's loop
  (`RowRun::resize_terminal`, bounded at `INPUT_BOUND`, 2 s), and the loop answers only once it runs, after
  `spawn_producer`; the supervisor sets the run on the row before the spawn. A window that attaches as driver while the
  agent's terminal is still spawning waits up to 2 s and is refused ("the terminal did not take the resize in time"),
  then redials. Seen once on a hosted Windows runner, where a ConPTY spawn took over 2 s. Cost in use: a refused attach
  and a redial during a slow start, never a lost row. Options: let the attach's resize wait for the spawn under its own
  bound, or record the size for the spawn to apply.
- **WIN-IDLE-STATUS-50MS** [note] A hosted Windows run failed
  `supervisor::lifecycle::a_status_probe_against_an_idle_supervisor_is_not_poll_bound` with one probe of 20 at 50.08 ms
  against its 50 ms bound (the others about 1.2 ms); not seen in the next run on the same code. The shape to look for is
  a wait of one 50 ms tick: a probe that finds no free pipe instance waits in `WaitNamedPipeW` until the server makes
  the next one, or a server path tied to `LOOP_TICK`. Read the row server's Windows accept (is the next instance created
  before the accepted one is served?) and measure 100 probes on a Windows box. Since 2026-11-22 the test allows two
  late probes of twenty (IDLE-STATUS-PROBE-UNDER-LOAD, Closed, a Linux cause), which this sighting would pass; whether
  the Windows path has a wait of its own is still not read.
- **CAPSULE-SWEEP-TEST-UNDER-LOAD** [note] `headless::a_sweep_of_watcher_reads_writes_nothing_and_stays_bounded`
  (`rust/capsule/tests/fe_client/main.rs`) read outcome "ending" where "ended" was expected, after 75 s, at a local gate
  with peak load 51.72; it passed at peak loads 20.55 and 11.64. Nothing in those commits touches the capsule. Likely a
  wall-clock bound under another user's load, unproven. A hosted runner at a quarter speed could meet the same bound.
- **CAPSULE-RESUME-TEST-UNDER-LOAD** [note] `resume::capsule_headless_input_resumes_a_row_whose_supervisor_died`
  (`rust/backend/tests/capsule_workspaces/resume.rs`) failed at a local gate at load 73, peak 78: `pty.input` still answered
  `capsule_not_ready`, phase `unreachable`, at its 60 s bound. The same commit passed it in 16 s at peak load 15.7. Nothing in
  that commit touches the capsule. Likely the same kind of wall-clock bound as CAPSULE-SWEEP-TEST-UNDER-LOAD, unproven: a green
  rerun does not exclude a recovery that can stick, and a gate on a shared host hits this when another user's load peaks.
- **ROW-SWITCH-PASTE-TEST-TIMED-OUT-ONCE** [session] `a_paste_the_agent_has_not_read_does_not_stop_its_output`
  (`rust/capsule/tests/row_switch`) failed once at its 40 s deadline in a whole local gate on a computer on Ubuntu
  26.04 (2026-11-28). It passed in the gate run before that one and in
  the two after it on the same computer, and alone six times in 3.3 s each, with its state on tmpfs and on a disk.
  Seen once under the gate's load and not explained; whether 26.04 has a part in it is not known, since the test
  is not known to have failed on 24.04.
- **CAPSULE-CREATE-TEST-TIMED-OUT-HOSTED** [session] `ended_row::a_row_that_is_ended_then_selected_stays_live_through_two_observer_rounds`
  (`rust/backend/tests/capsule_workspaces/ended_row.rs`) failed once in a hosted run on Ubuntu 24.04 (2026-11-29): its
  first `workspace.create` had no reply at the 30 s bound of the test support's `call`. The commit under test changed a
  shell hook and a record and no Rust. Measured from the logs of that run and of the green run two hours before it,
  on the same runner image: the binary's sixteen tests took 214 s where they had taken 115 s; the tests of its first
  two minutes each ran several times longer than in the green run (the first to end took 32 s where it had taken 6 s)
  and those after them at the same pace, and the next test binary of the shard took 41 s in both. Ruled out as the
  cause alone: the build cache, which that run did not find, since the eleven other Linux shards of the run built
  without it too and ran within four seconds of their times in the green run. Not found: what held the daemon's
  session creation on that runner for those two minutes. The run's log holds nothing of the daemon's own log, so it
  could not say; a test that printed the end of its daemon's log when a call times out would let the next
  occurrence be read. The job passed when run again on the same commit, in 115 s, which does not exclude a
  creation that can stick.
- **MACOS-AGENT-WATCH** [note] macOS has no parent-death signal, so an agent that ignores SIGHUP can outlive a SIGKILLed
  supervisor. Fix: a kqueue watcher. The ordinary case is proved on macOS; the SIGHUP-ignoring case on Linux and Windows
  only.
- **SCREEN-WRITER-SPAN** [note] The screen file's writer is waited for at most 2 s at a run's end, and a writer that timed
  out can still publish a stale snapshot over a later run's file.
- **VT-AUTOWRAP-OFF-IGNORED** [note] From reading code, never seen in use: the vt100 fork has no arm for autowrap off (`CSI ? 7 l` in `decset`/`decrst`, `rust/vt100/src/screen.rs`), which Claude Code sets around a character that may not fit at the right edge. A program that relies on it can show a wrapped character where a terminal would overwrite the last cell.
- **WIN-VIEWER-TRAILS-ANOTHER** [note] From one hosted Windows run, not seen in use and not measured: one viewer of a row had not received the run's last bytes a second or more after another viewer had them (WIN-ATTACH-TEST-LINES-VIEWERS-UP-FROM-THEIR-ENDS). The leading guess is delivery lag on the Windows row socket, where each frame waits on a flush until its client has read it; a late resync or a loss are ranked behind it and no code path loses output without a resync. If it is lag, a window attached to a row on a Windows computer can show its output a second or more behind another window on the same row, then catch up with the same bytes. The mid-stream attach test now prints each viewer's delay to an end marker, which a hosted job shows only when the test fails or runs uncaptured (it passed on hosted Windows at its landing, so no delay was read): measure it with an uncaptured run before deciding whether this is worth a fix.

## messaging

- **HUB-LINK-FAILURE-TOLD-NOWHERE** [session] Seen by a session on 2026-12-18: a Windows computer's daemon had failed to
  open its link to the hub every 30 s for ten days (its ssh refused the account's own configuration file, whose access
  list another account had come to hold), and each failure was only a line in that computer's daemon log. The hub's
  `sotd status` showed that computer's daemon up, since the window reaches it by its own connection; the sessions there
  were told nothing and received no mail from the hub for those ten days; and each send to them from the hub answered
  `FAILED ... no linked box knows that handle ...; not linked: <computer>`, which says that the computer has no link but
  not since when or why, and the sending session learned no more. Fix at messaging's pass: the
  computer whose link fails says so where its sessions and its person look (`sotd status` there and the window's
  status for that computer), and the hub's status and a send's failure say since when a computer that should hold a
  link has held none.
- **WAKE-WITHHELD-BY-TEXT-IN-THE-BOX-UNSHOWN** [session] Seen by a session on 2026-12-13 on the hub: an idle Claude
  session's input box held one unsent character, so no wake was typed for eleven minutes, while a post of the
  maintainer's in its paired Slack channel waited as mail; once the character was deleted (by another session's
  `sot-fe type`, on his word), the waiting wake typed within seconds. The refusal is by design, since a wake must not
  add to a person's draft (Waking, what a wake types into), but nothing shows it: the window draws the session as idle,
  `sotd status` says nothing of it, and the sender's `filed` is all it learns, so a stray key left in a box makes the
  session deaf to mail with no sign anywhere. Fix at messaging's pass: a session whose unread mail a wake has withheld
  for a draft for some minutes is marked, in the window's Sessions list and strip and in `sotd status`, with what holds
  it.
- **EDITOR-MODE-TYPED-AS-COMMANDS** [note] The free-prompt test (`comm/wake/screen.rs`) does not read Claude Code's
  editor mode. In its vim editor mode left in NORMAL mode, the wake's line and a page reply are read as commands: the
  typed-line gate withholds Enter, but the box can keep an altered remnant, without its mark, that the person's next
  Enter sends. From reading the code on 2026-11-23, in a review of the plan for PTY-INPUT-MARK; not seen, and what the
  screen shows in that mode is not measured. Fix when measured: the free test refuses a box in that mode.
- **SESSION-START-FAILS-ON-A-HELD-REGISTRY-LOCK** [session] Session starts (`comm-session-start.sh`) failed with
  `registry lock ... is held by ... (21s old ...): it is running` and `identity=FAIL`, in 25 of 29 rows, some twice
  before a later try joined (2026-11-17, in the minutes after a boot, while every row started at once:
  BOOT-STARTS-EVERY-ROW-AT-ONCE, under rows). Each holder was one live process that kept the lock 18 to 28 s (the lock
  file's age when a waiter gave up), longer by itself than a join's `SOT_LOCK_WAIT_SECS`, 10 s (`comm/PROTOCOL.md`,
  Bounds), and holders followed one another (seven between 1 and 3 minutes after the daemon's start; a waiter that
  outlasted one could lose the next take, ages of 0 and 1 s). A session whose start fails has no handle and reads no
  mail until someone runs the start again. Built: a full session start waits up to 40 s for each take (messaging's
  contract). Open until a boot of a hub is seen with every session start joined.
- **REGISTRY-LOCK-TESTS-UNDER-LOAD** [session] Two registry lock tests failed together in one local gate run on a shared
  Linux server (2026-11-16), at a commit that touched no messaging code, and passed when the gate ran again on the same
  commit: `a_marker_this_process_abandoned_is_adopted_by_its_next_writer` (`comm/registry/lock_tests.rs:181`, the
  reclaim marker not found, so the dead holder's lock was not reclaimed) and then
  `a_zero_wait_whose_retake_fails_makes_one_step` (`:431`, the error said the record changed during the reclaim). The
  cause of the first failure is not known. The line in that job's error output saying the daemon's terminal child had
  no thread to run on (os error 11) is no sign of one: `a_terminal_with_no_thread_to_fire_on_exits_without_the_fire`
  (`lifecycle/shutdown_tests.rs`) lowers an isolated child's own thread limit to print it, in every Linux run of the
  daemon's unit tests (corrected 2026-12-18; this entry had read the line as a shortage of threads or process ids).
  The second failed only because the first panicked with its `FAIL_REREAD` seam still set (a seam a panic leaves set
  reaches the next test that takes the turn; that part is read from the code).
- **WAKE-MISSED-FULLSCREEN-ROWS** [session] Three Claude rows still on Claude Code's alternate screen, their panes blank
  after the person switched his renderer setting, took no turn on mail filed to them (2026-11-15): their transcripts
  showed no `comm-poll` for over 40 minutes, while a line typed into each pane by a session (`[sot-comm] you have mail:
  run comm-poll.sh`, the wake's own words) started a turn at once. Whether the daemon typed no wake for them (each row's
  work state was blocked) or typed one the blank program dropped is not known; read the wake's log for those rows first.
- **HUB-LINK-CROSS-LINE-MAIL** [session] A hub and a linked computer on 0.6.6 and on 0.7 carry no mail between them:
  the link's hello passes the one protocol gate (`server/hello.rs` `protocol_gate`), 0.6.6 is 3 and 0.7 is 4, and
  0.6.6's scripts send protocol 3. Seen with the published 0.6.6 and 0.7.0 daemons through `comm/tests/interop-066.sh`
  part 2, in both pairings: the link drops every 30 s and a send answers `FAILED`, never `filed`; part 1 (one shared
  folder) passes. The contract said they carried mail both ways; it now says what holds, and the manual's updating
  page and `docs/UPDATE-AGENT.md` say that linked computers move in one sitting, daemons before windows. Fix still owed: delete
  part 2 of the test (the gate that refuses is right and stays).
- **WAKE-WINDOWS-READ** [note] On a Windows box a typed wake line failed to read alone within the op budget
  (later reads matched it), and a tick refused "cursor not at the prompt" with the line in the box. Needs a captured
  Windows screen of a Claude box holding typed text; the assumption that typed-text and NBSP attributes survive ConPTY
  is in `rust/backend/src/comm/wake/screen.rs`. A named limit in `comm/wake/mod.rs`.
- **REPLY-WRAP-WINDOWS-UNPROVEN** [note] The wrapped-line gate rests on Claude Code's layout captured on Linux (2.1.312). On
  Windows a different layout may type the line and then withhold Enter (`typed_not_sent`, the line left in the box).
  Capture a wrapped box on a Windows box and add it as a fixture.
- **HUB-OFFER-SILENT-LINK** [session] A send through the hub reads `FAILED -> @h: the daemon on <box> did not answer within
  3s; @h may still be filed` whenever a linked box leaves the offer unanswered, though no daemon that could hold the
  handle was silent (the hub offers a handle its folder does not list to every linked daemon at once,
  `rust/backend/src/mail/links.rs`). Fixed for the case seen: one link per computer, and a silent verdict lists the
  unlinked boxes. Open: the hub cannot say which box holds a handle. A rule that judged by the handle's suffix was
  withdrawn, since a row can be created with any `agent_name` and a link's declared host can differ from the raw host.
  An honest fix needs authoritative ownership (the linked box tells the hub which handles it holds) or a silent link
  found dead and dropped before the offer; a design exists for a read-only query before one filing, a new wire
  operation for after 0.7.1. The cause of the silent link (a stale link from a box that slept is likeliest) is unread.
- **M3B-SENDER-NOTICE** [note] A row that keeps refusing the wake should tell each sender of its unread mail, once
  per streak. The review's blockers are the design input: it fires for every busy row, and there is no route to a sender
  the folder does not list.
- **SUBAGENT-NOMAIL** [note] Decision 0031's "a subagent uses no mail" cannot be a gate today: on Claude Code
  2.1.303 an in-process subagent's Bash shell and its session's own shell carry the same `CLAUDE_*` names and values and
  the same process ancestry. The rule is an instruction; a gate needs a harness signal (an agent id in the subagent's
  environment) to exist first.
- **COMM-HOME-TWICE** [note] The comm folder is computed twice: Rust `comm/home.rs` and the Julia installer's
  `src/homes.jl`. One owner; the installer asks `sotd comm`. The other pair named by the messaging pass is `fmt_age`: its shell copy in
  `comm/lib/comm-lib-base.sh` is still called by `agents/sot-fe/sot-fe-version.sh`.
- **COMM-SHELL-LEFTOVERS** [note] Left from the shell client's removal: `registry_replace --text` has no caller; the shell
  `with_lock` trap test needs a holder or goes with the shell client; `comm/inbox.rs` calls rows' macOS mount check
  (platform's fact); `comm-status.sh`'s identity, agent gate and markers and the hooks move to `sotd comm`.
- **GUARD-PROFILE-LOUD** [note] `comm/tests/lib-home-guard.sh` reads the account's profile silently on Windows: when
  `whoami.exe` fails, the registry is unreadable or `ProfileImagePath` is an unexpanded `REG_EXPAND_SZ`, a suite runs under
  a swapped HOME with neither the profile nor the account recorded. Where `cygpath` marks Windows, make the guard fatal on
  an empty or non-absolute profile, naming the source. Written against the shell client; not re-read against main.
- **WIN-SID-ONE-OWNER** [note] The Windows SID is read twice, by `_sot_windows_sid` (`comm/lib/comm-lib-client.sh`) and
  the home guard, spelling `whoami`'s path and parsing it two ways; one owner.
- **NATIVE-PATH-SAYS-WHY** [note] `sot_native_path` (`comm/lib/comm-lib-client.sh`) fails silently, so a `cygpath`
  failure reaches `sot-fe`, `comm-context` and the routable check as the wrong reason; one stderr line there names it for
  every caller.
- **FE-ENDPOINT-ONCE** [note] `sot-fe` resolves the endpoint twice for `docs` and `repl run` (in the dispatcher and
  again in `sot-fe-request.sh` and `sot-fe-repl.sh`); resolve once in the dispatcher.
- **SHELL-HIDDEN-OUTPUT** [note] `agents/tests/test-sot-fe-paths.sh`'s `lib()`, `sent()` and `probe_root_sent()` discard
  the child's stdout and stderr, so a FAIL reads `got ''`.
- **SEND-BODY-ON-STDIN** [note] The send command should take its body on stdin (`@h -`) so a message never passes
  through a shell's quoting; today single quotes are only documented.
- **COMPACTION-SUPPORT** [feature] A handoff command and template, a `/handoff` skill, read-back in the reset
  hooks, a usage tap in the statuslines and an installer default for `autoCompactWindow`; a port of the unmerged
  handoff branch, not a merge.
- **BASH32-RANGE-LOCALE** [note] Under bash 3.2.57 with a glibc collation locale (`en_US.UTF-8`), a `[a-z]` range in a
  pattern also matches `A` to `Y`, so the endpoint check in `comm/lib/comm-lib-client.sh` (the `ssh:` value's host)
  accepts `ssh:Hub`. Seen 2026-11-07 when the endpoint gate suite ran with that bash first on PATH and that locale; the
  gates run with no locale and pass. Whether macOS's `/bin/bash` behaves so is not known. The same range appears in
  `agents/sot-fe/sot-fe-row.sh` and `agents/worktree/comm-worktree-new.sh`. Fix: name the characters or use a class, in
  each owner's pass.
- **COMM-SUITES-BASH-CLAIM** [note] `comm/CLAUDE.md` says `under-bash.sh` runs every hermetic suite under bash 3.2.57;
  `under-bash.sh` runs only `scripts/tests/` suites with that bash and the others with the bash that started it (the
  gate's and CI's are newer), the scripts under test reaching 3.2 only through PATH. The page should say which.
- **WAKE-REATTACH-BOUND** [note] The wake's run-fence test (`an_attempt_never_types_into_a_run_it_did_not_check`) waits
  the attach client's redial cap plus 1 s after the new run shows, so that the attempt's own client is on the new run
  before the test releases its hold: one order kept by a bound from a product constant, not a hold. A hold point where the
  capsule's attach worker completes an attach would force it.
- **MATRIX-PREFLIGHT-SIGPIPE** [session] The comm matrix (`comm/tests/comm-matrix.sh`, `matrix_preflight`) stopped at
  its preflight with "no frontend attached" for a box whose window line its own output printed: it finds the line with
  `printf | grep -m1` under `set -o pipefail`, and when grep exits at its first match the writer can take SIGPIPE (141),
  so the substitution fails and the line reads empty. Replayed on the same output it failed once in five; a second run
  passed. Fix: a match that reads the whole input (`awk` printing the first match, or no `-m1`).
- **COMM-LIST-WINDOW-NO-SESSIONS** [session] On a Windows window computer, `comm-list.sh`'s last line said the window's
  own handle "declares no sessions" while the same listing showed that computer's rows, so one of the two reads the
  wrong registry. Seen by a session operating the product there under 0.7.1-rc.2.
- **COMM-GUARD-RACES-ENV** [note] The comm-home guard (`rust/backend/src/comm/mod.rs`) catches a test that resolves
  the comm folder from the process environment only when no concurrent guarded test holds `SOT_COMM_HOME` at that
  moment: guarded tests set it under the environment lock and remove it on drop (`agents/support_tests.rs`), so an
  unguarded reader passes while one does and aborts through `HOME` when none does. On 2026-11-10 such a test passed
  the scoped local gate on an idle server and aborted the unscoped gate and the hosted runs under load (the same job,
  filters and home; reproduced: alone it aborts 3 of 3, its shard at 64 threads passes 4 of 4 and at 2 threads aborts
  3 of 3). Safety does not depend on the interleaving: such a test reads another test's temporary folder or aborts
  through `HOME`, and never reaches a folder outside the temporary folder. Only catching it does. Decided 2026-11-10:
  kept as a limit. A deterministic check (abort unless the thread holds the environment lock) was built and not landed,
  since it took about 78 product lines of heuristics (a lock wrapper, an environment judged process-derived by
  comparing values, helper threads exempted by name) and still let a helper thread's read pass; a loaded run, such as
  the hosted ones, catches such a test.
- **HEARTBEAT-CTX-WAIT-CLEANUP-UNDER-LOAD** [note] A red in one local gate run, 2026-11-24, with no use behind it:
  `comm/tests/test-heartbeat-ctx-wait.py` stopped in `cleanup_case` with its fixture's cleanup not confirmed, on a
  shared computer at a load of about 13 while the gate ran 20 jobs; the same commit passed the next run, and the
  commit changed nothing the suite runs. `cleanup_case` waits a fixed time (`CLEANUP`) for the fixture's processes to
  end. Not reproduced on purpose, so the cause is a deduction: the deadline is shorter than a loaded computer needs.
  When it is seen again: find which case it was (the failing case prints nothing) and whether its child was still
  running at the deadline.

## agents

- **CHAT-PAIR-STOPPED-BY-CLASSIFIER** [session] Seen on 2026-11-25, at a session's first pairing in use: its person asked a
  Claude session to pair its project with a channel, and Claude Code's automatic permission mode refused the session's
  `sot-fe chat pair` as a destructive or unwanted action until the person approved it in that session. So a verb the skill
  `sot-chat-pair` tells a session to run is stopped before the product runs, where the session runs in that mode. What an
  install or the skill may do about it is undecided: a person's permission settings are theirs, and the committed settings of
  this repo cover only its own commands.
- **CLEAR-REMOVES-ANOTHER-WINDOWS-SHARE** [note] From reading code, 2026-11-23; never seen. The daemon's clear
  (`agents/selection.rs`, `apply` under `publish`) removes the row's selection whoever set it, and a window's share
  (`rust/frontend/src/ui/preview/share.rs`) sends a clear by its own record of what the row holds from it. That record
  goes stale when another window has since shared on the same session, and the first window then removes the other
  window's share: when it deselects or hides its drawing, as before; and, since drawings on PDF pages, when its
  drawing is answered for by its own network side (a daemon that takes none, an older one) and stays shown, where no
  clear was sent before. Fix, decided and not built: a clear leaves a row whose selection another live connection
  set, which only a daemon of that version does. The opposite miss, in the same record: an answer the window cannot
  read (an unreadable reply, a done state it does not know) leaves the record as it was, so a share the daemon in
  fact took, on a row the window held nothing for, is not cleared when it is hidden.
- **CODEX-QUESTION-NOT-SHOWN** [note] A Codex session's question to its person is not shown as a Claude session's is
  (the row red, the question on the person's waiting page). Measured on Codex 0.171.0 on 2026-11-22, with no product
  change: its hooks cannot carry that state. A question that holds the turn is a request of Codex's app server,
  answered inside the same turn; the hook before it tells only an attempt, the hook after it comes with the answer,
  and the pending request is in no record a hook reads. A question the turn does not wait for has a tool-return hook
  with its text, but the turn runs on, and skipping the question fires no hook, so a row stamped at delivery could
  stay red for a question nobody owes an answer. Two ways, neither built: watch the app server's request and its
  resolution, as its own integration; or show the delivered question as a notice that is not the blocked state.
- **CODEX-PAGE-REPLY-NOT-TIED-TO-A-QUESTION** [note] A person's reply from a page does not reach a Codex row. A page's
  grant is for an entry and a row, or all rows, not for a question, and the reply carries a handle, a text and an
  optional request id; nothing ties it to the question it answers or to the person's click. Sent through Codex's
  queue, a reply that waits could start a turn after its question is gone. A Claude row's typed reply has the same
  gap in a milder form: a reply typed after the question is gone still lands as input. From reading the code on
  2026-11-22; tying a grant to a question is a change across pages and rows, not built.
- **CODEX-ROOT-THREAD-HOOKS** [note] The row binding uses the root `session_id` from Codex hook inputs.
  After release, check the live events and the bound id on a fresh start, resume, new conversation, clear,
  compaction, fork and child agent. Record which switches emit a start hook, whether the first prompt corrects
  the id after each switch and whether a child hook retains the parent's id. After clear, compaction and resume,
  verify that the session names its handle and handoff once, the open question stays stamped, and no second join occurs.

- **CODEX-WAKE-QUEUE-LIVE** [note] Messaging's wake of a Codex row (a request through Codex's own queue, to the
  conversation the binding names) is proved against a stand-in `codex`, and was seen once in a live session, on the
  second 0.7.4 candidate on 2026-11-26: a Codex session restarted that minute with `sot-fe restart` sat idle, another
  session filed mail to it, the daemon's log said two seconds later that it asked the conversation to poll, and
  within a few seconds more the session's screen showed the queued request as a new turn, its poll and the mail;
  its answer was filed nine seconds after the mail, and nothing was typed into its terminal. The window was open,
  the composer was empty and no turn was running, so what follows is still owed. After
  release, in a real Codex row with a separate sender: a directed mail reaches the exact conversation with the window
  closed; a draft in the composer survives with its text and cursor; a running turn finishes before the request is
  taken; no second request goes while one is pending or while that mail is unread. Also unmeasured: a request while an
  approval question is open, and one to a conversation that is then resumed by its id. Codex's own refusals of a
  queue request have not been seen, so the wake reads every one as unclear and asks no more for that mail. Also to
  see live: the extra turn a request costs a row that was at work when its mail came, and, after the first wake, what
  processes the daemon has under it (whether Codex's queue command leaves anything running). The installed-hook
  fixture covers a busy turn that receives mail, polls after a Stop hold and then finishes, including recovery after
  a writer releases the inbox lock. In that fixture a zero read wait reported a free local inbox busy while the
  lock helper was starting. The reader now tries the lock directly at zero. Confirm the sequence with a live Codex session.
  One thing no test pins, from the wake's review: a changed wake that reads the row's binding again at every look
  turns no test red.
  After a `sot-fe restart` of a Codex session marked not woken by mail: the mark goes, the new conversation's first turn
  polls the waiting mail, and the next mail is asked through the queue.

- **CODEX-SELECTION-WINDOW** [note] A Linux stub verifies the selection hook, marked PNG and withdrawal across Codex launches.
  To close, select plain text and rendered Markdown in fresh and resumed Codex rows in a real window. At the next
  prompt verify the notice, file, inclusive source lines and the full 2,000 UTF-16 units. Switch rows, then clear
  the selection and check subsequent prompts in each row and an ordinary session for delivery to the intended row only.
  Draw a distinctive mark over a figure and a different mark on the blank canvas. At the next prompt for each,
  check that Codex opens the named PNG and describes the mark. Replace the drawing with text, clear it, and check
  that the old picture is absent from the next prompt.
  After release, start a row with `--no-daemon` while a shared server is running. Check that the row resumes an
  earlier conversation, that `/resume` lists the project's conversations, and that the session otherwise behaves as before.

- **CODEX-ROW-SKILL-DISCOVERY** [note] The prompt renderer and launcher argv cover fresh processes. After release,
  compare the skill inventory of a resumed row running with `--no-daemon` with that of a plain Codex session.
  In the live row, ask in ordinary words to create a project log and check that Codex selects the
  plugin skill and reads its bundled resources.

- **CODEX-ROW-NO-SCROLLBACK** [note] `ccx` passes `--no-alt-screen` on fresh and resumed Codex launches, as verified
  with a stub. Keep open until a person uses a Codex row with this change and checks its scrollback, the view after
  reattachment and resizing, and the composer and menus.
- **SPAWN-REMOTE-FOLDER** [session] No verb starts a row on another computer from the hub for a folder only the far
  computer has: `comm-spawn.sh` checks the folder locally (`[ -d ]`). Running the spawn on the far box over ssh works around it.
- **PLACED-COPY-SKILL-RERUN** [note] Every edit of a placed-copy skill (sitrep, show-result) makes the gate's
  `julia-root` fail until `scripts/legacy-skill-hashes.sh` is rerun, because removal needs the shipped copy's hash in
  `comm/legacy-skills.txt`. A test that names the rule would say so at the edit.
- **SOT-FE-WINDOWS-UNBOUNDED-READS** [note] By reading, on the no-endpoint path of `sot-fe` in Git Bash on Windows:
  `sotd.exe session-socket-path local`, the pipe probe's `sot_dial` (in `_sot_windows_local_pipe`) and
  `_sot_windows_sid`'s `whoami.exe` and `powershell.exe` in the hello run without a bound of their own. The seen hang
  was a different cause (fixed); bound these with generous bounds, each failure naming its step.
- **WIN-LAUNCHER-HELD-JSON** [note] The Windows launcher's freshness step (`scripts/sot-freshness.ps1`) calls the stop
  helper, which derives and reads the daemon's `held.json` itself (`scripts/sot-local-daemon.ps1`) instead of asking the
  daemon; agents' guarantee 9 names it as outside its scope.
- **REMOTE-TOOL** [feature] Run a registered tool (first: a CAD package's STEP export over COM) on a named Windows
  window box from the hub, in the logged-in desktop session, with no Claude session there; return exit code and log.
  Candidates: a daemon-brokered allowlisted window verb, or the window's own `sotd` running it as a child. The sizing
  covers the allowlist, decision 0031's isolation guarantee and the tool's limits (desktop session only, one at a
  time, COM start hangs). Interim: send mail to a Claude row on that box.
- **CLAUDE-MD-STUB** [note] On a Windows box without symlink privilege a named account's `CLAUDE.md` is a seed copy,
  because the import stub (`@<default CLAUDE.md>`, so the global instructions stay one file across accounts) could not
  be proven without a logged-in account. Once an account is logged in there, a one-minute check (a marker line in the
  default `CLAUDE.md` that `claude -p` in a stubbed account echoes) decides whether the stub replaces the copy.
- **WIN-SKILL-HASH-CRLF** [note] The Windows skill-folder hash: a CRLF checkout's copies differ from the list and are kept.
- **MEMORY-FLAG-UNGUARANTEED** [note] The auto-memory flag (`memory.rs`, `--settings` key `autoMemoryDirectory`) has no
  guarantee of its own in the agents page; it is owned policy of the recipe, proved by `memory::tests::*`.
- **CODEX-GLOBAL-SKILLS** [note] The six shared row skills now live in a cache-only plugin enabled by `ccx`.
  The three messaging skills and the work-state plugin remain global. Their scope is still open.
- **CODEX-INSTALL-REENABLES-HOOKS** [note] An installer review in November 2026 found that
  `codex plugin add sot-comm@sot-local` re-enables a work-state plugin disabled in personal settings.
  The same temporary-home probe reproduced this on the release before the row skills plugin.
- **TRUST-WRITE-DROPS-SAVE** [note] The reverse of REAUTH-TRUST-LOST, by reading: `ensure_folder_trusted`
  (`agents/folder_trust.rs`) reads the account's `.claude.json`, inserts the entry and renames its copy over the file
  outside Claude Code's lock, so a Claude Code save that lands between that read and that rename is dropped (a counter, a
  project field, or an account field). Not seen; the window is a few milliseconds. The spawn now makes a second write (the layer's, agents guarantee 6), a second such window.
- **TRUST-RESTART-MISSES-ADDED-FOLDER** [note] By reading, with the dialog's text measured (LAYER-ADD-DIR-TRUST-STOP): the
  trust restart (`rows/run/trust_restart.rs`, through messaging's `startup_of` in `comm/wake/screen.rs`) recognizes only
  the row's own folder-trust dialog (`Quick safety check:` with `Yes, I trust this folder`), so a layer record lost to
  Claude Code's own save (REAUTH-TRUST-LOST) leaves the "Adding a new directory:" dialog (`Yes, add it`, footer `Enter to
  confirm · Esc to cancel`) to a person. Rule if seen: `startup_of` also reads that dialog as `TrustDialog` (the restart's
  scope test is still the row's root), with a real capture as its fixture; a messaging change.
- **CODEX-FRESH-START-NOT-TOLD-ITS-KEPT-QUESTION** [note] From a review reading `agents/codex/bin/ccx` and `agents/sot-codex-session-start-hook.sh` on 2026-12-03, older than the card words: a Codex session started fresh in a row whose registry entry holds an open question is not told it, and its bootstrap prompt is classified as a person's, so the prompt hook clears the kept question before anyone types. `ccx` joins and supplies the handoff line, and only a clear, a compaction and a resume run the recovery hook that prints the `OPEN QUESTION` line; a question the session then stamps takes the row's one question field. The card is lost, not doubled. Not seen in use.

## files

- **WIN-SLOW-RUNNER-TESTS** [note] On a hosted Windows run the shard's unit run took 201 s against 35 s on the last green
  run, and four tests failed: three `io_trash_tests` waiting 30 s for a PowerShell child to write its ready file, and
  `no_argument_or_variable_chooses_a_handle` with a blank stdout; the rerun passed all 1,000. A slow runner, with 90 s of
  the 166 explained. Unread: why the join test came back blank when slow. A test that needs a bound should fail naming
  it, so print what `join` said on stderr in the assertion.
- **FILES-CONCEPT-NAME-RULES** [note] The concept store's target rule and platform's name rule differ. A link at the note's
  name that resolves inside the root is replaced by the note, while `file.write` refuses every link at its name; the
  string rule (`target_to_path`) accepts `.` segments and, on Windows, `:`, which the write refuses. Decided: one rule for
  both, at the concept pass.
- **FILES-SIZE-GATE-PDF-BY-EXTENSION** [note] The preview's size gate tells a PDF by `Path::extension` (`is_bounded_output_plugin`,
  `files/preview/mod.rs`), which is none for a file named exactly `.pdf`, so such a file past 2 MiB is answered without
  the kernel (its picture and its words both), where the PDF plugin claims it by the end of its path. A found-by-reading
  note from the review of a PDF page's words (2026-11-23); no such file was seen. `is_pdf_path` is the daemon's one rule
  for a PDF and the one to use when this is fixed; a file named `.pdf` under the cap with a kernel that cannot be asked
  is answered `no_words` for a words request, not `kernel_unavailable`, for the same reason.
- **FILES-BYTES-READER-PDF-AS-TEXT** [note] The bytes-level reader answers a `.pdf` with the file's own bytes as
  `text/plain; charset=utf-8` (`mime_for_path` has no arm for it), which the window only summarizes as "binary file".
  After PDF-ZOOM-PAGE-PAST-TEXT-CAP no path seen in use sends a PDF there, but a kernel reply that is unmatched or
  malformed, or a live kernel's wire error, or a bounded plugin's non-picture, non-text output past 2 MiB, still does (a
  bounded picture past 64 MiB is refused with `preview_too_large`, not sent there). A bounded-output type should answer a note there, as video does.
- **WATCHER-DIRECTORY-ARRIVAL-GAPS** [note] Found in review. A child created before the manager installs its directory's nonrecursive watch may send no change. Walking the directory registers its subdirectories without replaying existing files. A directory arriving solely by rename may receive no registration hint. Both gaps predate burst coalescing.

## sidecars

- **PDF-PAGE-FIT-AXIS-FROM-FIRST-PAGE** [note] The PDF plugin (`julia/plugins/pdf-file`, `_preview_page`) chooses
  which axis a fit bounds from the page size `pdfinfo` reports, which is the first page's, not the page asked for. A
  page of another shape is then drawn past the fit on its other axis, in the preview at the pane's size and in a
  drawing's picture at 2000 px. Measured with the plugin's own flags on generated two-page files behind a portrait
  first page: a second page of 792 x 300 pt came out 5280 x 2000 px, and one of 7200 x 200 pt came out 72000 x 2000 px
  in 3.7 s with 574 MB resident in the tool, which the daemon then refuses as over 40 megapixels. The cost is the
  kernel's child's; the daemon's own bounds hold. Fix: choose the axis from the size of the page asked for
  (`pdfinfo -f N -l N`). Found by the review of the landing that built drawing on a PDF page; not seen in use.
- **TEST-CHILD-OUTLIVES-TEST** [session] Julia children that `sotd` unit tests start (a kernel's `start.jl` and two REPL
  shims in a project named with spaces) outlived their tests by five hours, two of them at full CPU, reparented and
  still in the row's cgroup, after a run that started each unit test in its own process with a scratch home
  (2026-11-10, ended by hand). Fix: a test that starts a child ends it on every path, including its own process ending.
- **JULIA-RELATIVE-PATH** [note] `julia.rs`: an empty or relative PATH entry can give a relative answer, and a broken
  juliaup default falls through to PATH. Fix: refuse a non-absolute candidate; decide the default's fallthrough.
- **KERNEL-QUEUED-DEAD** [note] `kernel.rs`: submissions still queued when a kernel generation dies get the generic
  channel error (`kernel_request_failed`, not `kernel_unavailable`). Fix: drain the queue with `Dead` as `pending` is.
- **KERNEL-IDLE-EXIT** [note] `kernel.rs`: the service loop has no `wait_until_exited`, so a descendant that holds the
  stdout of a dead idle kernel keeps it from being replaced. Fix: a select arm on the leader's exit.
- **PLUTO-START-EXIT** [note] `pluto.rs`: nothing observes the leader's exit before `READY`, so a dead leader whose
  descendant holds stdout reads as starting until the readiness bound; the start's construction is outside the
  supervisor's deadline; the cleanup's reap is unbounded. Fix: observe exit in `await_ready` as the serving loop does;
  bound the reap.
- **DEADLINES-IN-CALLER** [note] `pluto.rs`, `mathjax.rs`: the deadlines live in the caller's future, so a caller
  canceled after its request was accepted leaves none on the supervisor; MathJax's blocked write and its death detection
  (stdout EOF) ignore the `Signal` and the leader's exit. Fix: supervisor-owned deadlines; select the `Signal` and
  `wait_until_exited` around writes.
- **MONITOR-SCRIPT-DELIVERY** [note] `monitor.rs`: the sampler script's delivery to the child has no deadline, is not
  polled for the `Signal`, and precedes the silence clock, so a stalled ssh start that fills the stdin pipe is never
  replaced. Fix: race it against the `Signal` and a bound, keeping the child for checked cleanup.
- **MATHJAX-READY-LOSSY** [note] `mathjax.rs`: a lossily decoded first line fails MathJax's ready check. Fix: compare
  the parsed ready object.
- **STARTUP-TAIL-IN-ANSWER** [note] `kernel.rs`, `mathjax.rs`: startup errors omit the captured stderr tail from the
  answer.
- **PLUTO-OPEN-VALIDATION** [note] `ops.rs`: no regular-file check or deadline before the header read, so a FIFO inside
  a row's root parks `pluto.open`; the header check is a substring. Fix: `metadata().is_file()` first and an exact-line
  compare; pin the file by descriptor.
- **CLEANUP-PROOF** [note] `update.rs`, `child/tmp.rs`, containment's `signal.rs`: canceled updater calls drop the
  folder without a reap, removal's result is not awaited, and `kill` has no wall-clock ceiling. Fix: containment's.
- **NO-HEREDOC-PROOF** [note] `monitor.rs`: no test proves the sampler script avoids here-documents; a behavioral proof
  needs a leak check under bash 5.2.
- **TIMEOUT-DOUBLE-DONE** [note] `repl/execute.rs` closes a timed-out run's drawer entry with a synthetic `done`, and
  the shim's own `done` follows (`ShipToolsRepl.jl`, forwarded by `supervisor.rs` `route_line`), so such a run can show
  two. Fix: one completion owner per run, the supervisor, with the caller's timeout only ending its wait.
- **RETIREMENT-ERROR-DROPPED** [note] `repl/mod.rs` `Slot::settle` drops a finished retirement's error, after which a
  restart starts a child although `child/tmp.rs` kept the folder because termination failed. Fix: keep the failed tree
  owned until it is confirmed gone (containment's), or refuse the replacement.
- **COLLECTOR-LIFETIME** [note] `repl/supervisor.rs` keeps a `repl.execute` collector until `done` or the response, so
  it goes on collecting after its caller timed out. Fix: drop the collector with its caller.
- **COLLECTION-BOUND** [note] `ExecAccum::push` bounds only text frames. Fix: bound the frame count and bytes of every
  kind.
- **READY-ANNOUNCEMENT** [note] `supervisor.rs` flips `starting` to `ready` on the child's first stdout line, parsed or
  not. Fix: flip on the parsed `repl.ready` (or the first parsed envelope).
- **END-NOT-RETRIED** [note] `ports.rs` `PortSink::end`: a failed `End` is logged and not retried, so a receiver that
  refuses it leaves the grant. Fix: the receiver's failure contract, when a receiver can fail.
- **CI-PRE-REPL-INTERRUPT** [note] The testset "signals after a forced stop meet a child held still" in
  `julia/repl/test/interrupt_child.jl` (`run_shim`) sends exactly five signals 50 ms apart and expects Julia to force the
  stop, with its held-still window placed from the fifth. On Linux Julia counts a signal only when the eval's thread runs
  between two; on Julia 1.12.7 with two cores shared with six busy loops 20 of the testset's 32 checks failed and the
  child stayed silent until the test's 240 s timer (it passes on an idle computer on 1.12.7 and 1.13.0), which fits
  signals that merge and a loop never forced; merging is likely, not proven. The daemon's `Escalation` is a different
  sequence (it signals every 50 ms for `FORCE_SPAN`, then answers the failure). The pre-release Julia's first-testset
  failure was not reproduced. The three `run_shim` signal testsets run only with `SOT_REPL_SIGNAL_TESTS=1` (the local
  gate and `release-gate.yml`'s `repl-signals-linux`), not in `CI.yml`. Seen again in the local gate on 2026-11-14 on
  Julia 1.13.0, at a peak load of 13.8 on a lab server: one check failed (the stopped eval's error frames were not
  exactly one "eval interrupted"), the rest of the run green; the same commit's rerun at a peak of 12.0 passed. Fix:
  drive the test's signals as `Escalation` does, place the held-still window from the child's first line, then return
  the testsets to `CI.yml`.
- **DISPLAY-INTO-CHILD** [note] `sidecars/display/` (one 235-line file and a page) moves to
  `rust/sidecar-child/src/child/display/`, the concept "what each child the daemon starts carries"; it deletes a folder, a page and
  the "display/ sibling" cross-reference.
- **PKG-DOWNLOAD-TARBALL** [note] A Pkg download tarball was left in `TMPDIR`; the root cause was not proven, so
  newer child-folder cleanup cannot be said to fix it. Needs a Linux Julia/Pkg interrupted-download setup.
- **REPL-SURVIVES-DAEMON** [feature] A row's REPL (and kernel) outlive a daemon restart, so a row keeps its loaded
  packages and hardware state across an update; today a daemon stop ends its Julia children (three restarts each ended
  the REPL on one instrument box). Built for the REPL on Linux and macOS on 2026-12-09 (an update's restart, a
  launcher's replace, a crash, a stop of the daemon's unit where the user manager gives the durable parent a scope): its
  host is born by the durable parent and the daemon's end detaches it. The update's question, the installer's refusal
  and the launch notice name only the REPLs a restart ends, and a rollback or an older installer's restart ends the
  REPLs before an older release can start a second Julia. A run begun before a restart reopens in its window, or
  opens in a window started again on the same computer, with what it printed while the daemon was away (its last
  64 KiB of text) and can be interrupted; after a reboot or a logout the next eval says the REPL ended when the
  computer or its session ended. Built for the REPL on Windows on 2026-12-09, where the daemon's job and every job
  above it allow breakaway; elsewhere the hello says the REPL does not survive and the update names it. Known on
  Windows from tests on hosted runners: the host outlives its daemon's job with its variables, interrupts its Julia,
  says it does not survive in a job that forbids breakaway, and `sotd repl-host end-all` ends it; a row's removal ends
  its Julia before its folder goes; a hosted runner cannot show a survival the hello reports. Not yet: the kernel; a
  run that ended while no daemon ran shows neither its text nor its end in the window; seen by no person.
- **REPL-HOST-EXIT-NOT-AWAITED** [note] A REPL host frees its fence after it has ended and reaped its Julia, and the
  daemon's end of the REPL waits for that fence, not for the host process's own exit a moment later; on Windows a
  row's removal whose folder rename falls in that moment leaves the folder to the next start's sweep (`sidecars`).
- **REPL-PAGES-LOST-AT-RESTART** [note] A page a REPL run served (a `wglshow` figure) is not reachable after a daemon
  restart until it is shown again: the grants are the daemon's memory (`pages`).
- **REPL-EXTENSION-FROM-NEWER-INSTALL** [note] A REPL that outlived an update and loads WGLMakie first after it loads
  the REPL's WGLMakie glue of the newly installed version.
- **SIDECAR-TEST-APPARATUS** [note] `spawn_sotd_as_user_service`
  (`rust/backend/tests/support/env.rs`, systemd-run) does not go through `sotd_command`, so a daemon that path starts gets
  no `SOT_JULIA_BIN` from `julia_binary()` and its kernel can run a juliaup launcher under the test's `HOME`. Reds
  nothing today.
- **HOLDER-CONFIRMATION** [note] `child/display/holders.rs`: signals are not confirmed deaths, and unreadable environments
  and failed pidfd opens are only logged. Fix: report the count that failed and wait for the pidfds with a bound.
- **DISPLAY-HOLDERS-W2-W3** [note] W2: end every process that holds a user-code child's display at that child's every
  end (restart, death, row end), not only at a display's end; W3: a cgroup per child (ADR 0050's containment, which is
  containment's and unbuilt). W2 changes accepted behavior (a detached process the REPL started would no longer outlive
  it; ADR 0050 residual 7 records orphaned Pluto workers), so both go together. For the REPL, W2 is met on Linux since
  2026-12-09: the REPL's host ends with its child, and its guard ends every process the REPL started, however detached,
  at each end of the REPL (a restart, a stop, its Julia's exit); W2 for Pluto and W3 are unchanged.
- **MATHJAX-KEEP** [note] D3's MathJax question: keep the node child only if markdown with math is previewed in use. The
  MathJax code is unchanged until the question is answered.
- **REPL-FIGURE-SILENT** [note] The reply of `repl.execute` says nothing when a figure is not written; only the daemon log
  does (`rust/backend/src/sidecars/repl/execute.rs` `spill_exec_figures`), and the julia-repl skill tells the agent it gets
  the paths.
- **REPL-STACK-TEST-FAILS-ON-JULIA-PRE** [note] The hosted `Julia packages pre` job, the leg on Julia's pre-release that
  warns and never gates a cut, has failed on every commit of `main` read on 2026-11-22 (at least since 2026-11-21), in
  one test of `julia/repl/test/runtests.jl`: the test that the stack an agent's code prints has the shim's frames and
  signatures it had before color finds none of the expected signatures in the printed stack (its `findfirst` answers
  nothing, and the next line then fails on it). The release leg passes. Not read: which pre-release it is, and whether
  that Julia prints a stack's frames in another form or the shim's frames are gone from it. To do before that Julia is
  released: run the test on it, and either follow the new form in the test or fix the shim.
- **REPL-CHILD-TEST-WATCHDOG-COLD-CACHES** [note] The REPL suite's child test (`julia/repl/test/shim_child.jl`) ends
  its child after 180 s. In one whole local gate on 2026-11-23 its first test took 3 min 21 s, the watchdog ended the
  child, and the test's next write failed with a broken pipe; alone on the same computer the suite passed, and so did
  the next whole gates. What the test did not own, as read and not measured: the compile caches of a Julia version
  first used in that run (the computer's release channel had moved to 1.13.0 the day before; the child starts with a
  fresh folder first on its depot path) under a load of about 22. If it is seen again with warm caches, bound the
  watchdog from the child's first answer, not from its start.
- **KERNEL-THIRD-SPAWN-WINDOWS** [session] On a Windows window computer under 0.7.1-rc.1, three `julia.exe` kernels ran
  under `sotd` with no REPL rows, spawned hours apart and then twice within five seconds, the third right after a
  `markdown.tokenize` for the workspace `<default>`: a kernel kept past its row, or a second spawn for one request. Seen by
  a session operating the product there; not yet reproduced; not seen under rc.2's first run.
- **EXAMPLE-NOTEBOOK-REWRITTEN-AT-OPEN** [session] Pluto saves a notebook it opens, so an open of an example notebook
  in a source checkout can change a tracked file: the maintaining checkout's `examples/preview/pluto_demo.jl`, committed
  as Pluto 0.20.27 had saved it, was found modified, saved by the pinned 0.20.28 with its version line changed and
  Pluto's two package cells added. Since 2026-12-18 that notebook is committed as the pinned Pluto saved it under
  Julia 1.13.0. `pluto_demo2.jl` is still as 0.20.27 saved it and is rewritten at its next open, and both are
  rewritten when the pin in `julia/pluto/Project.toml` moves. The fix at each move of the pin: open both and commit
  what Pluto saved.

## pages

- **QUARTO-RENDER-FOLDER** [note] Quarto's per-render folder outlives a killed render; its detached engine is
  reused for 300 s, so a sweep must hold the engine's life, not the render's. `run_quarto` (`pages/ops.rs`) owns
  process termination but no engine-lifetime scratch cleanup. Needs real Quarto and an interrupted render.
- **REDIAL-POOL-STEAL-RACE** [note] A redial racing a pool steal can lose its port (harmless; the page reopens).
- **LINK-WATCH-SHAPE** [note] `admit` should return the child together with its watch, both taken under the
  admission lock; that deletes the microsecond gap before admission and two of the three `gate.watch()` calls, and
  `pages.rs`'s `pipe_child`/`pipe_one_over` lose their `Option<LinkWatch>` (a default gate's watch, which never closes,
  serves the three tests that pass `None`).
- **QUARTO-START-BOUND-STARVED** [note] `quarto_never_holds_a_freed_group_number` (`pages/ops_quarto_shutdown_tests.rs`)
  failed 4 of 30 runs at its five-second start bound ("the stub render never started") under extreme CPU starvation in a
  review's 50-run loops, 2026-11-07; the bound was unchanged by the fix to the test's sleeper.
- **FAR-WINDOW-PAGE-EQUATIONS-HANG** [person] A page shown in the browser of a window on another computer than
  the daemon's did not finish: its equations, typeset by a script that takes its fonts from the page's own folder,
  stayed untypeset. The maintainer saw it on 2026-12-01 at a window on 0.7.4, and had reported the same page
  hanging at another window on 0.7.4 on 2026-11-28; the session that builds the page says its equations last
  typeset at such a window on 2026-11-11, and that the page has taken those fonts from its folder since before
  then. The cause is not found, and which of the page's requests stall is not known. 0.7.5 does not differ from
  0.7.4 in pages, topology, wire or server, and the daemon's log showed that window's loads arriving as piped
  browser connections with no warning. By reading, both halves of the pipe end on either direction's close
  (`pipe_one_over` in the window's `pages.rs`, `handle_proxy_connect` in `pages/proxy.rs`), so two suspects stay
  unproven: a later request on a kept connection the site server closed after `IDLE_BOUND` (30 s,
  `pages/http.rs`), and the link's cap on channels. It needs a reproduction with a stand-in for the far window
  (`tests/page_channel.rs` drives the proxy pipe), not more reading.
- **ENTRY-MARKUP-RUNS-WITH-THE-ENTRYS-RIGHTS** [note] The rights follow the entry document whatever markup it takes in:
  an entry that fetches another document and inserts its HTML runs that markup's scripts with both rights. The project
  log's template (`agents/claude/project-log/resources/assets/site.js`) does this for its pages. The contract and the
  manual say an entry must not; nothing enforces it, since the page's own script is the entry's.

## fe-net

- **MISMATCH-ADVICE-IS-A-DEVELOPERS** [note] The protocol-mismatch overlay ends "dev: git pull + rebuild + relaunch"
  (`net/transport/hello.rs`, `protocol_mismatch_message`). On an installed release the remedy is the installer on the
  computer that is behind, and this is what every 0.6 window shows the day its hub moves to 0.7. Fix: one sentence that
  names the side to update and how.
- **REDIAL-LATE-ACCEPT** [note] A run accepted after a redial's hello, during a REPL start (up to about 15 s), is not
  named by that hello; the limit is recorded.
- **SSH-MUX** [feature] One ssh connection per computer carrying every pane: a window on another box opens two
  fresh ssh logins per pane attach, and Win32-OpenSSH offers no multiplexing, so the per-host connection would be our
  own stream multiplexer between the window and `sotd stdio-bridge` (frames with stream ids and per-stream credit,
  version skew detection, a new ADR; 8 to 10 files, about 1,500 to 2,500 lines with tests). The login cap per host
  waits on a count of sshd's dropped logins.
- **BUS-LOST-NO-RECOVERY** [note] A connection that falls behind a bus gets one typed `bus.lost` frame naming the bus and the
  count; an older window or linked daemon ignores it, and only the project chat recovers from it (its owner watches again after `bus.lost` for `chat.changed`); no other
  pane does.
- **HUB-TELLS-OLDER-WINDOW** [feature] At the 0.6.6-to-0.7 crossing a 0.7 hub cannot make an older window install: an
  older window answers a refused hello only with its overlay, and its bits come only from its own updater or a manual
  stage. Unfixable for 0.6.6 boxes. Build it so the next crossing works: the hub's hello refusal names its exact release
  (it already carries `backend_version`), and a window or its launcher, on a refusal from a newer hub it is declared to
  follow, stages that exact tag through the installer's verified path and converges with no paste. Open: the source of the bits when the release is a draft or the box cannot reach GitHub (the hub serving its own
  verified pack over the window's link, admitted to the same OS account only), a pinned install, and an instrument
  computer (never mid-acquisition: the converge waits for the person or asks). Server and distribution take part.

## fe-ui

- **SELECTION-SHARE-ASSUMES-THE-TEXT-IS-THE-FILES** [note] A text selection is shared with the agent as lines or text of the
  file whenever the buffer's origin says so (`ShapedPreview::released_selection`), whether or not the text shown is the
  file's own: a selection in an HDF5 file's summary, a PDF's or video's note, a folder's page or the window's own note for
  a binary is shared as if it were the file's text. The report of what the preview shows (`fe.shown`) does not make the
  mistake, since the daemon marks such a reply `generated` and the window's notes are known; the share has not been given the
  same knowledge. Handled at fe-ui's pass.
- **FE-STATE-JSON-SECOND-OWNER** [note] `fe-state.json` (ADR 0019 and 0022, `ui/control/file_channel.rs`) writes the
  shown image's region to a file on the window's computer, which nothing in the repository reads, while `fe.shown`
  reports the same view to the daemon. A deletion candidate at fe-ui's pass; the maintainer's word is needed because
  it is part of the published control surface (fe-ui contract, Owns) and a person's own script may read it.
- **CHAT-TITLE-COVERED-WHILE-THE-PANEL-HAS-THE-KEYS** [session] Seen on 2026-12-03 by a session taking the manual's
  pictures of the Chat panel, in a 0.7.5 window under a virtual display: while the panel has the keys, its top border
  reads `Chat ·` and the focus hint's keys (`help::border`, painted over the border by `ChromeView::paint_focus_hint`)
  and the panel's own title is not drawn, so through the whole Slack setup, where the panel has the keys, no screen
  shows `set up Slack · step 1 of 3: make your Slack app` or the other steps' titles, and no step screen's text names
  its step. With the keys in another pane the same border read the title, seen in the same take. The manual's two Chat
  pages told the panel's states apart by that top line; since that day both say when the title shows, and the setup
  page names each setup screen by the words it begins with and shows the first screen and the three steps in
  pictures. By the code the same holds for every title the panel has (a channel's name,
  `reading…`, `not up to date`, a refusal's words), which that take did not look at. Not fixed: whether the title is
  drawn beside the hint, or each setup screen names its step in its text, is the maintainer's to choose.
- **STRIP-END-KEYS-NOT-SEEN** [note] `workspace.first` and `workspace.last` (`Ctrl+Alt+ArrowLeft` and `Ctrl+Alt+ArrowRight`,
  built 2026-11-26 at the maintainer's ask: switch to the first and to the last session of the shown session's computer
  block) are proved by unit tests. The maintainer reported on 2026-11-27 that the keys work, on the fourth 0.7.4
  candidate, whose one window then ran on Windows, so that desktop left both chords to the window; what he tried beyond
  that is not recorded, and no other desktop has been seen. Known from the desktop's shipped defaults and not tried: GNOME
  binds both chords to switching its own workspaces (its window-manager keybindings schema), so on a default Ubuntu desktop
  the desktop is expected to take them and they never reach the window; the manual's keybindings page says how to rebind or
  free them. Other desktops were not checked, nor macOS (VoiceOver takes Control+Option+arrow while it is on) and Windows
  (graphics drivers' hotkeys can rotate the screen on these chords) in use. The windowing library drops Ctrl and Alt from the
  modifiers it reports while AltGr is held (read in its source, not tried on Windows), so AltGr with an arrow is a plain
  arrow and, on a layout that has AltGr, the keys need left Ctrl and left Alt. Limits: no test drives the key handler
  (`navigation_chords`), for these keys or for the cycle keys, so a swapped key, a lost person flag or a removed
  repeat or edit gate passes the suite; no fixture drives the switch itself through a `State`; holding the chord sends each
  repeat to the focused pane as a plain arrow, so a session just switched to receives arrows as with Shift+Arrow (from
  reading the code); an end row that cannot be attached is refused at every press, as a cycle key's neighbor is.
- **WINDOW-TAKES-NO-OS-TEXT-INPUT** [person] The maintainer, 2026-11-25, at a window on Windows running the first 0.7.4
  candidate, pressed the system's voice typing key with a session in focus, and Windows answered that no text box was
  selected. The window never tells the operating system that it takes text (no input-method events are enabled or handled
  under `rust/frontend/src`), so the system's dictation cannot type into a session, and by the same cause a system input
  method (composed text, the emoji picker) probably cannot either, which no one has tried. Not built and not planned: it
  waits on the maintainer's word.
- **CHAT-PICKER-TREE-NOT-SEEN** [note] The Chat drawer's channel list as a tree of workspaces (built 2026-11-25 at the
  maintainer's ask, fe-ui's contract, the channel picker) is proved by unit tests, and the maintainer used it at a window on
  the second 0.7.4 candidate on 2026-11-26 and reported that the tree works. He reported nothing of the particulars below,
  which stay to look at: the plain rows are dim on the drawer's ground, 4.5 to 1 by arithmetic;
  the words above the list name the workspace the cursor is in, so they change length as the cursor crosses workspaces and
  the list can move by a row; a held list is not read again while the list stays open; the sentence for a list cut at its
  bound is the last row under its workspace, after up to 1,000 channels; a pasted channel id with the cursor on `No channel
  for this project` or on the Connect row goes to a workspace nothing on screen names; every row is built and formatted
  again at each key. From the readings, not faults: the contract cites none of the tests for the keys that do nothing and for
  an older computer's list asked again, and three simplifications were left (`pick_of` repeats `workspace_of`, the open set
  could fold into the lists, a loop exists only to undo `set_flat`'s collapse).
- **SHARE-CLEAR-FAILURE-NOT-TOLD** [note] From reading code, 2026-11-23; never seen. A withdrawal the daemon fails is
  not told and not tried again: `SelectionShare::on_reply` (`rust/frontend/src/ui/preview/share.rs`) gives a clear's
  reply no status line whatever it says, and by then the share holds that nothing is wanted and nothing is held, so
  no later frame sends the clear again. The daemon answers a clear `publish_failed` when it cannot remove the row's
  selection file, and keeps the file and its setter, so the text or drawing withdrawn on screen can still reach the
  agent's later prompts until that window's connection ends or another share replaces it. The clear that follows a
  drawing the window's network side answered for itself is such a clear and shares this. Fix: a refused clear says
  so on the status line and is sent again at the next change of what is wanted.
- **STAMP-BE-HALF-KEEPS-THE-HOST-LEFT** [note] From reading code while planning the update's mark, 2026-11-22; never seen: the version stamp's `be` half is set only by the selected computer's own `Connected` (`chrome/replies.rs`, `set_status_line_fields`), and a switch to a row of a computer that is already connected only relabels (`host_view.rs`, `ActiveLink::relabel`), so after such a switch `be` still reads the version of the daemon of the computer left, and the skew color with it, until that computer reconnects. The update's mark does not share the fault: it is always this computer's own daemon's.
- **SELECTION-BAND-HIDES-ITS-TEXT** [note] Measured by a review, 2026-11-19, not seen in use by a person: the
  selection band the preview and the agent pane share (`Solid::SelectionBg`, (252, 240, 130) at alpha 140 of 255 over
  the surface) is nearly as light as the text over it, so selected text is hard to read: the preview's selected text
  reads 1.49 : 1 against the band and the agent pane's 1.27 : 1, blended in linear light as an sRGB surface blends it
  (the edit view's own selected text would read 1.43 : 1 on it, so the edit view has its own dimmer band). Remedies: a
  dimmer band, as the edit view's (`EDIT_SELECTION_BG_RGB`); or selected glyphs drawn in the surface's color. Not
  decided.
- **EDIT-KEY-RESHAPES-A-LONG-LINE** [note] Measured by a review, 2026-11-19, not seen in use by a person: in the
  preview's edit mode a key re-shapes the whole line it lands in (`Editor::reshape_lines`, `buffer::line_change`), so in
  a file of one long line (a minified JSON, a long log line) a key costs what the whole file's shaping does: 853 ms a
  typed letter on a 446 KiB line in a release build, as before EDIT-KEY-RESHAPES-WHOLE-FILE's fix. A fix would shape a
  part of a line, which cosmic-text's `BufferLine` (one shaping per line) does not offer; not decided.
- **REPL-DRAWER-NO-SELECTION-OR-COPY** [note] A person cannot select or copy text out of the REPL drawer: its mouse only
  focuses and scrolls, its keys type, submit and recall history, and no path reads its rows back. Found while building the
  drawer's wrap (REPL-DRAWER-CLIPS-LONG-LINES); never reported by a person. A copy would have to give a wrapped line whole,
  without the breaks the wrap added, as the agent pane's does since 0.7.1.
- **WIDTH-CRATE-TWO-VERSIONS** [note] The frontend measures text with `unicode-width` 0.1 (eleven files outside the REPL
  drawer: `agent_pane/screen.rs`, `app/dialog.rs`, `chrome/{nav_body,spill,status,view}.rs`, `drawer/chat/row_channel.rs`,
  `input/{help,layout_help}.rs`, `preview/notice.rs`, `render/cells.rs`), while ratatui's buffer draws with 0.2, and the
  lockfile holds both. They disagree for an emoji-presentation sequence (a heart with U+FE0F, a keycap): a person could see
  a cell lost or gained per such sequence where those panes size text to the pane, as the REPL drawer's wrap did until it
  measured through ratatui. Found by the review of REPL-DRAWER-CLIPS-LONG-LINES; never seen in those panes. Fix: one shared
  width function over ratatui's own, used by all of them, and the 0.1 dependency dropped.
- **REPL-DRAWER-NO-SYNTAX-COLORS** [feature] Julia 1.12 and later color typed code in the REPL by its syntax; the REPL
  drawer shows typed code in one color. Put to the maintainer on 2026-11-19 as a choice; no go-ahead yet.
- **PAGE-RERASTER-PAST-PLUGIN-CAP** [note] `maybe_reraster_page` (`view.rs`) records the zoom that was asked for, not the
  size that was served, so each zoom step past the PDF plugin's 4096 px cap on its bounded axis asks for and ships the
  same capped bitmap again (from the kernel's cache): transfer wasted, nothing broken. Its comment says the plugin caps
  the long side; it caps the bounded axis.
- **FRAME-BUDGET-FROM-END** [note] The frame pacer waits `FRAME_BUDGET` (8.333 ms) from the end of the last frame, not
  from its start (`app/frame.rs` records the time after present; `app/pacing.rs` waits from it), so a frame that takes
  10 ms is followed by the next about 18 ms after it began, and the window tops out near 77 frames a second. Read by two
  diagnoses of the agent pane's page (2026-11-15); no use has shown it on its own.
- **RELEASE-BUILD-SCROLL-FIXTURES** [note] Two native State fixtures, `a_preview_scroll_moves_over_frames_and_comes_to_rest`
  and `a_repl_wheel_tick_rolls_a_row_at_a_time`, failed 4 runs of 4 in a release build on a Linux host at the unchanged
  v0.7.1-rc.9 tree, and pass in the debug builds the gates run. Not chased; their timing may assume a debug build's pace.
- **DRAW-ON-PDF-PAGES** [feature] The person's drawing, shared with the agent, on a PDF page as on a picture. The
  maintainer, 2026-11-11, after using the drawing on a picture, a blank canvas and a markdown file, wanted it on PDFs
  as well, but not if it delays 0.7.1 significantly. He asked for it for 0.7.3 (2026-11-19, to draw on a PDF in the
  preview pane), which is the go-ahead. Built 2026-11-23, with one drawing per session as for pictures: the window
  takes a shown page as a base, keyed by its file and page, and the daemon has the row's kernel draw that page and
  puts the ink over it (fe-ui's, files' and agents' contracts). The maintainer drew on a page on 2026-11-25, through a
  window on Windows whose hub runs on Linux, and the Claude session was told the file and the page and saw his ink over
  that page where he had drawn it; a Codex session, and a kernel on macOS or Windows, are unmeasured. Open for what is not built: a
  drawing kept for each page of a file (a stroke on another page replaces the session's drawing). A limit, from
  reading: a PDF rebuilt in place while one of its pages holds a drawing is shown again with the ink over the new
  page at the same place, and nothing is shared again, so the agent holds the picture of the old page until the next
  stroke, undo or erase (the same holds for an image file replaced in place); hiding the drawing when a page's bytes
  change is not built.
- **SELECT-MARKDOWN-PINS** [note] Rules of the rendered markdown selection that no test pins, found by its review by
  mutants that pass the whole suite: that the lines between a selection's two ends count (a drag from the blank line
  above a paragraph to the one below shares the paragraph), the preview pane's `maps_source` true in
  `preview/pane.rs` (the one line that turns the map on), the arm in `markdown/buffer.rs` that leaves a map that does
  not line up unshared, that an inline equation's placeholder holds its paragraph's lines (`source_lines.rs`), and that
  `build` skips a mark out of order silently. Deletable: the backend test's copy of the frontend fixture (one
  `include_str!`), the public re-export of `SourceLines`, and a second borrow of the node in `walk.rs`.
- **SELECT-MARKDOWN-FIXTURE-CRLF** [note] The rendered markdown selection's tests read their fixture with
  `include_str!` and depend on `.gitattributes` keeping it LF; a Windows checkout made before that rule keeps a CRLF
  copy (git does not rewrite it on pull) and fails four tests there until
  `rust/frontend/src/ui/preview/markdown/testdata/selection_probe.md` is checked out again. Making the tests strip CR
  where they read the fixture would end the dependence. Found by the line-ending fix's review.
- **INK-REACH-ONE-SIZE** [note] The eraser's reach tests (`rust/frontend/src/ui/preview/image/ink_tests.rs`) run at
  one raster size, so a reach computed from a fixed raster at every size survives them, and
  `the_reach_is_the_ink_and_one_pixel_on_both_sides` repeats the first reach test's positive side. Fix: derive the
  offsets from `ink_radius`, test two raster sizes, and delete the repeat. Found by the thinner pen's review.
- **SELECTION-WITHDRAWN-ON-REFRESH** [note] A change to the shown file, or to the text size, refreshes its preview and
  clears the flowed selection, so the window's share (`rust/frontend/src/ui/preview/share.rs`) withdraws the text
  selection with no status line: an agent that edits the file the person selected loses the selection at its next
  prompt, and the person learns it only by asking. The manual says so. Whether a refresh should keep the selection where
  its lines still hold, or say on the status line that it was withdrawn, is open. Found reading code for the manual;
  never seen. A math, figure or `markdown.tokenize` reply also reflows a markdown preview (`reflow_markdown_preview`,
  `rust/frontend/src/ui/app/frame.rs`) and clears its selection a frame after the share was sent, with no status line,
  which since the markdown selection can withdraw a rendered selection on a document's first view.
- **INK-RASTER-SERVED-SIZE** [note] The window keeps a drawing's raster at the wire's `raster_dims` of the figure's
  served size (`rust/frontend/src/ui/preview/image/ink.rs`); a figure over 20 MB and 6000 pixels is served downsampled,
  and the preview reply carries the factor only into the physical scale (`rust/backend/src/files/preview/mod.rs`), so
  for some sizes the window's raster is a row or a column off the daemon's, which composites at the source's size. The
  ink rides as fractions, so the agent's picture is right; only the window's display differs by a pixel. Fix: the
  preview reply carries the source size and the window takes it. Found reading code; never seen.
- **FE-CONCEPT-SAVE-SILENT** [note] The window shows nothing when `concept.write` is refused: the reply is only logged
  (`rust/frontend/src/ui/preview/replies.rs`) and the editor stays dirty.
- **KEYS-DROPPED-WHILE-A-ROW-ATTACHES** [person] Keys typed while a row's attach is pending were discarded (reported as
  intermittent freezes and discarded keys) during a load average of 110 on 32 cores. The key loss is fixed: keys typed while a row
  connects are held in a visible line on the pane, held per row with an 8 KiB bound, and sent only by a fresh Enter one
  second after the row's screen was presented, into the run it showed. A warm client the window had parked for a row
  it switched away from stopped reading once 4 MiB of the row's output waited unread, and the row cut it at its 5 s
  write bound; shown again, it replayed the stale output as attached, and a key typed then was lost as delivery
  unknown. Reproduced in a test against a real supervisor and fixed: a client off screen keeps reading and drops the
  output, and asks for the screen when shown. Not reproduced: the pane's "episode failure ... status=redialing"
  warning (a debug build drains the stale output before the warning shows); that this cut is its cause, and the timing of about
  100 ms after the switch, are inferred from release-build drain rates, and no person's window log was read, so
  the entry stays open for the warning: whether a first attach also closes for another cause is unproven; read the end
  records at the next occurrence.
- **REPLY-BAR-DELETE** [note] The window's reply bar and `page.reply` over the window's connection serve only a daemon from
  before v0.7.0-rc.2: the page server refuses an unscoped reply (403 `no_reply_scope`) and `fe.command.send` refuses
  the reserved `page_reply`, so nothing a current daemon sends reaches the bar. While it stands, a reply confirmed just
  as the link drops can wait in the window's outgoing queue and be written on the next connection. Delete the bar,
  `OutgoingReq::PageReply`, `send_page_reply`, `IncomingEvt::PageReplied` and their tests, with a red test against the
  real transport.
- **EXIT-PROCESS-WINDOWS** [note] `ui::app::exit_process_tests::unarmed_return_arms_the_fallback` failed once on a hosted
  Windows run ("the owned process survived past its 4.5s bound in scenario fallback-err"), green on the rerun, with no
  frontend change. Cause not found; the three-second exit backstop is in `rust/frontend/src/ui/app/exit.rs`. Needs
  Windows under comparable load.
- **CONCEPT-BODY-UNDRAWN** [note] The concept slot's shaped body is built and resized but never drawn; it looks deletable,
  with its build and resize calls. Not re-read against main.
- **RESUME-FILE-BACKSLASH** [note] The resume file's writer escapes backslashes and its reader does not unescape, so a
  backslash doubles at every save. Found by reading at an earlier head; not re-read against main.
- **FOCUS-SETTER-TEXT-SCAN** [note] A text scan guards the focus setter; the window keeps six maps keyed by row. `State`'s
  fields are D4's revision on the package page.
- **LAYOUT-ONE-POSITION** [note] The width pre-pass and the layout loop in `rust/frontend/src/ui/chrome/layout.rs`
  each keep their own running position with the same skip rule; storing each column's x position in the list would
  remove the loop copy.
- **P7-RESULT-LEDGER-HELPER** [note] Retiring many rows clones every pending result id through `session/badge.rs`'s helper,
  whose only caller is `workspace_list.rs`. Move the reconciliation beside the pending-result owner, test identity
  membership, delete the helper, and keep the pending-only guard.
- **TERMINAL-DIM-BOX-ARMS** [note] DIM never dims a box-drawing cell's arms: border quads take the glyph color undimmed.
- **QUAD-SRGB-DARKER** [note] Every solid quad (borders, selection, code panels) samples an sRGB texture and shows darker on
  a surface that does not encode sRGB on write.
- **PANE-CONNECT** [feature] Warm the pane path at window start: a new window's first pane spends 0.5 to 0.65 s in
  text preparation (the first glyph-atlas fill) and its first dial has no parked spare; hosted macOS first panes were
  1.26 to 1.45 s against 0.13 to 0.93 s later. An improvement, not a defect.
- **CLOSED-DRAWER-KEEPS-FOCUS** [note] After a Terminal spawn failure the drawer is closed but focus stays in the drawer
  slot (`terminal_spawn_failed`, pinned by `terminal_spawn_failure_closes_only_the_drawer`), and `DrawerInput::of(Closed)`
  is the REPL's, so letters go into the REPL's draft and Enter evaluates it. Fix: `terminal_spawn_failed` returns the
  toggle's focus effect (the nav when focus was in the drawer). Found reading code; never seen. The function is in
  `rust/frontend/src/ui/input/layout_help.rs`.
- **B5A-ARMS-UNDRIVEN** [note] The drawer's input decision (`help::DrawerInput::of`) is tested for every tenant, but no
  test drives the handlers that match it: in `rust/frontend/src/ui/drawer/keys.rs` the REPL's handling runs after the
  match, so an `Inert` arm that loses its `return` falls through to the REPL and still compiles, and the wheel's
  `Inert` arm (`input/mouse.rs`) or a call site handed a constant could send a non-REPL tenant's input to the REPL with
  every test passing. Fix: make each arm an expression of type `ControlFlow<()>` (inert, terminal, REPL), so a lost
  `return` is a compile error, and delete the dead tenant check in `terminal_key`; the module doc there still gives the
  old order, and `line_scroll_target`'s doc should say "never another tenant's". Found by B5a's second review.
- **HELP-SEARCH-DROPS-ALTGR** [note] Help's search drops AltGr characters on Windows: its query admits a key only with
  neither Ctrl nor Super (`input/layout_help.rs`, the `Key::Character` arm), and AltGr is Ctrl with Alt there, so the
  window's `chord_types_text` (`input/mod.rs`), which admits it, is not used. Found reading code; never seen.
- **REPL-CTRL-CHORD-TYPES** [note] The REPL's draft types the letter of a Ctrl chord that resolved to no action: its arm
  (`drawer/keys.rs`, `repl_input_key`) blocks only macOS Command chords and does not call the window's
  `chord_types_text` (`input/mod.rs`), which the editor calls. Found reading code; never seen.
- **CHAT-FLIGHT-HOST-UNPINNED** [note] The chat drawer's set of reads in flight matches a reply, and cancels a held
  read, on its own host only (`rust/frontend/src/ui/drawer/chat/drawer.rs`), but no test puts the same read on two hosts,
  so matching on any host passes every test; if it regressed, host b's reply would remove host a's abandoned read and be
  dropped, and b's next equal read would wait until b's link changes. The comment on `Flight::clear` there says "no reply
  will come", which the contract's limit (fe-net's exception for a request sent before a link change is drained)
  contradicts. Found by B5c3's review, reading code; never seen.
- **SETTINGS-PARSERS-DISAGREE** [note] The window's `settings.toml` reader (`rust/frontend/src/ui/persist/settings.rs`)
  accepts what the daemon's TOML reader refuses: `name = Ada` without quotes, and an escaped quote kept with its
  backslash. The daemon reads the same file each time it starts a row, and a file it cannot read leaves folder trust
  unrecorded, so every Claude row on that computer stops at the trust dialog. The chat's `[chat] name` makes a
  hand-edited setting likelier; the manual shows it quoted. One reader for both, or the window refusing what the daemon
  refuses, closes it. Found by B5m's review, probing; never seen.
- **PATH-FOLD-LEXICAL** [note] The window's fold of an agent's path (`nav::files::node_path`) is text only. It does not
  follow a symlink, so `a/link/../x` names `a/x` where the kernel and shell resolve `..` after the link (a result folder
  that is a link into other storage); and it splits on `/` only, so a Windows daemon's `a\b.pdf` is accepted but never
  equals the tree's `a/b.pdf` and never refreshes, and `a\..\b.pdf` is refused and marked. Found by the review of the
  landing that closed PREVIEW-PDF-STALE, probing the first and reading the second; the second never seen.
- **FIGURE-CACHE-KEYED-BY-LINK** [note] The markdown figure cache (`preview/image/figure_store.rs`) is keyed by the
  figure's link text alone, and a figure reply carries no host or row, so two markdown files, in two rows or two
  folders of one row, that name the same relative image share one picture. Known by reading only.
- **SVG-DRAW** [feature] Drawing over an SVG file would need the daemon to render the SVG in a bounded child (as the
  window's drawing child does) before it composes the picture for the agent; not built, so the drawing key over an
  picture the window shows (an SVG, a video poster) says it cannot be drawn on yet (`SVG-DRAW-SILENT`).
  Over an SVG's text (before its picture is drawn, or after a refusal) `d` says nothing, since the `Image` scope needs
  a shown picture; a narrower route of about 10 lines exists (a `Context` flag and a scope for `PreviewDraw` alone),
  left because the state is transient or the refusal's own status line already says why. Drawing on a PDF page is
  `DRAW-ON-PDF-PAGES`.
- **CHAT-NAME-UNSHOWN-FOR-PERSON** [note] The drawer asks once for `[chat] name` and sends it with every person's post, but a hub that posts with the person's own token shows the person's Slack name and sends the name nowhere. The prompt serves only an older hub. Fix when no hub is older: drop the prompt and send an empty name (the daemon checks a name only for a row's post). From reading code.
- **CHAT-LINKS-THRICE** [note] The Chat drawer's three owners each keep their own set of connected hosts
  (`ChatOwner`, `RowChannel` and `ChatPictures` in `drawer/chat/`), all fed by `ChatDrawer::on_connection`: one link fact
  held three times, and a later owner (opening an original, a person's file post) would add a fourth. The fix decided by
  the pictures owner's review: the drawer holds one set of up hosts and hands it to each owner's asks; each owner keeps
  its own `unsupported` set, which is per op. Left because the change runs through the owner's and the row channel's
  tests, past the 30 lines it was allowed.
- **CHAT-ARRIVAL-OPENS-THE-PICKER-BY-ITSELF** [note] From reading code, never seen in use: a full-height drawer that
  arrives with a person's step, while the focus is on a pane it covers and no pane is maximized, takes the focus
  (`enter_row_drawer`, `person_driven`, `full_leaves_drawn`), and the chat's frame opens an
  unmapped row's channel picker by itself while the drawer has the focus (`ChatDrawer::tick`, once per row), which asks
  the hub for its workspaces and then for one workspace's channels, a Slack `conversations.list`. So stepping into an
  unmapped row with a full chat drawer costs that listing without a key pressed in the chat. Fix not decided: open the
  picker by itself only when the focus reached the drawer by a key in it.
- **CHAT-DRAFT-HAS-NO-DISCARD** [note] From reading code and a reviewer's probe, never seen in use: a message typed in a
  session's drawer keeps the channel it was begun in whatever happens to the project's channel. A row shown again begins
  or extends its draft at its first frame, before the hub's answer, and if the answer names another channel, none or a
  refusal, Enter sends the draft to the old channel, where the hub refuses it (the status line says `not posted: ` and the
  code's words, for example `the session's project now has another channel`) and the draft stays. Selecting another
  session and this one again keeps it, and the chat has no key that discards a draft, so only Backspace over the whole text
  clears it. The window sends a post it already knows is stale: `ChatDrawer::send` could compare the draft's destination
  with the confirmed target and refuse with true words. Fix not decided; a discard key and that comparison are the two
  candidates.
- **PREVIEW-ONE-PIXEL-LAYOUT-UNDER-A-FULL-DRAWER** [note] From reading code, never seen in use: a full-height drawer
  covers the preview, so the preview's rect is empty, and `layout_markdown` lays the markdown buffer out at
  `(width - padding).max(1.0)`, 1 px wide (`preview/layout.rs`). Each change between a covered and an uncovered preview
  (a switch to or from a row whose drawer is full) therefore resizes the buffer, which shapes the file again at 1 px and
  again at the pane's width. Measured since (2026-11-21, a release build, a 62 KB markdown file): 6.4 ms to build the
  file at 1 px against 5.9 ms at the pane's width, and 0.23 ms for the resize after it, so it costs a person nothing
  they would see. Fix not decided: keep the last non-empty width while the pane is covered.
- **AGENT-PANE-CURSOR-AHEAD-OF-TEXT** [person] Seen in use by a person on a Linux window, 2026-11-19 (the maintainer reported that after a switch to a session, typing moved the cursor faster to the right than the text, a gap that grew, and that backspacing it all away and typing again worked; the sessions were also open in a window on another computer). Not reproduced. The window draws the pane's text and the row's terminal cursor from one grid at one cell width (`paint_terminal`, `render/cells.rs`), and a test of that path found every glyph on its cell and the cursor after the text at three scales, after a switch's checkpoint, restore and resize. Two windows on one row can disagree on the terminal's size until this window's first key takes the pen (capsule `attach.rs`; the contract does not say that a redial takes the pen), but by test that moves rows and clips the right edge, not a gap that grows a cell per key. Open guesses, in order: Claude Code's own cursor running ahead when typing begins over the dim suggested prompt an idle row shows (then it is not the window's to fix); the size disagreement; fonts on that computer. What would tell them apart: whether the cursor is whole cells past the text on the same row, less than that, or on another row. Seen again on 2026-12-10 by the maintainer, on a Linux window running 0.7.5: typing in the agent pane moved the cursor further than the letters, which looked slightly compressed, and backspacing and typing again cured it; he had just been typing in a window on Windows on the same sessions, which stayed connected, and a few minutes later, with both windows connected, the Linux window drew correctly. He suggested it may come with another window open on the same sessions, and asked that it wait until he sees it again. Compressed letters point at less than a cell per letter. A lead from reading the code since, not checked: the cell layer shapes a run of same-style ASCII cells as one line placed at its first cell (`render/cells.rs`), so the run's letters advance by the font's own width while the cursor and the backgrounds sit at whole multiples of the cell width, and the cell width is measured once from the font (`render/text.rs`, `monospace_advance`).
- **PREVIEW-TABLES-FIRST-VIEW-SHAPES-ALL** [person] Left by the landing that closed PREVIEW-TABLES-REBUILT-AT-EVERY-ARRIVAL, from the same report. Since 2026-11-22 a frame shapes only the table rows the preview shows (`TableBufferEntry::rows_in` and `show`), on each of the four paths that once shaped every table of the page in one frame (a reply's own frame, the frame after a return to a row with no set kept, the frame after an uncover when the page or the text scale changed under the cover, a text-scale step), and the frames after shape the rest of the shown set, nearest the view first, rows for 3 ms a frame and at least one (`MarkdownMedia::shape_beyond`, `BACKGROUND_SHAPING`), until it is whole; once it is whole a wheel step, a page step and a jump to the end cost what they cost before any of this, about 3 ms. What is left: a first view is one frame on the UI thread that shapes a pane of rows, and every pane waits for it; so does a page step or a jump onto rows not shaped yet in the time before the set is whole, and a text-scale step, which makes a new set. A first view costs the shaping of the rows in view, which no count of their text gives: 24 to 83 ms on the pages below, 166 ms for rows of 300 words, 550 ms for rows padded to a 3,000-character cell and 722 ms for rows of 2,000 one-letter words. And the set is whole only after a time that grows with the shaping time of the page's tables, so with its rows times what a row costs: a fill frame shapes for 3 ms and a part of one row more, and was 3 to 4.5 ms longer than the same page's frame with nothing to shape (medians); the next frame comes 8.3 ms after its end (the pacer's cap is a gap after a frame, not a period), so the frames to whole are at most the rows left and about the shaping time left over 3.5 ms, and the UI thread is about half busy until then. A row that alone takes longer than 3 ms is a frame of its own, and the frames to whole are then the rows left. Measured on release builds on the second host in a window of 1536 by 960 logical pixels (the preview's text 462 by 864 px), the frames paced by the window's own pacer: the native fixture's page (ten tables of repeated words, 227,640 bytes of table text, 150 rows) 39 to 61 ms for the 30 to 33 rows of a first view over the runs, where all 150 rows took 175 to 210 ms, then whole in 44 to 48 frames and 0.71 to 0.78 s, and a page step or a jump in that time 44 to 49 ms; a page of ordinary words (seven tables of ten columns and 44 rows, about 230,000 bytes, 329 rows) 67 to 83 ms for the 38 to 42 rows of a first view, where all 329 rows took 527 to 600 ms, then whole in 135 to 136 frames and 2.1 to 2.2 s, and a page step or a jump in that time 67 to 83 ms; the largest files of three kinds inside the 512 KiB text cap, whole in 647 frames and 12.2 s (ordinary words, 500 KB, 1,351 rows), 589 frames and 10.3 s (three short cells a row, 374 KB, 3,309 rows) and 887 frames and 15.4 s (two short cells a row, 506 KB, 6,606 rows); three tables whose rows cost far more than their words say, whole in 364 frames and 6.6 s (1,000 rows of six short numbers and a note, every twentieth note a sentence of 50 words, a 63 KB file; a fill frame 9.9 ms against 5.7 with nothing to shape), 87 frames and 1.5 s (300 rows of eight cells of twelve CJK characters; 8.8 against 5.5) and 710 frames and 13.1 s (one cell of 300 characters over 2,000 short rows, every row padded to it; 10.0 against 5.9). A person's wheel step eased over 150 ms during the fill drew 19 to 20 frames in 350 ms on the table of notes, the padded one and the two pages, at most one of them over 16.7 ms. The UI thread was 0.47 to 0.55 busy over each fill on these eight pages, 0.59 to 0.60 where a row takes about the budget and 0.75 to 0.78 where each row takes 14 to 18 ms. A file rewritten while it is shown starts the fill again at each change, so its frames go on while it changes: twelve changes a second apart took 0.55 of the UI thread on the fixture's page and 0.59 on the page of words, where main took 0.21 and 0.60 (measured in a review the same day), with a longest frame of 68 and 116 ms against main's 211 and 636 ms; every 300 ms, 0.61 and 0.66 against main's 0.68 and 0.99 (a later review the same day measured the fixture's page lower, 0.44 to 0.45 a second apart with a longest frame of 46 to 52 ms and 0.53 to 0.55 every 300 ms; the first figures match a 320,040-byte page of the same kind). The page fixture needs rows still left after about seven fill frames, so a computer about seven times faster than the one it was written on would fail it in a release build (a note from review, not seen). The fix named, not built: the cheap shaping mode (24 ms measured against 216, no font fallback, so box-drawing characters and cell text the monospace face lacks need a check on Windows and macOS first). Its test: `a_page_of_tables_shapes_only_the_rows_in_view` with a time bound on the first view of a pane of wide rows.
- **PREVIEW-TABLE-PADDING-AMPLIFIES** [note] From a probe, never seen in use: `build_table_block` pads every row to the widest cell, so the text a table renders to is not bounded by the markdown file's size, and `PREVIEW_TEXT_CAP` bounds only the file. A 28 KB file with one 3,000-character cell and 2,000 short rows renders 6 MB of table text (217 times the file), which shaped is about 3 GB (a byte of padding holds 520 resident bytes). Shaped whole in one frame, as before PREVIEW-TABLES-FIRST-VIEW-SHAPES-ALL's landings, a page of that shape (37 KB, 6.07 MB of table text) took 30.7 s on the UI thread (measured in a review, 2026-11-22). Now its first view shapes the 42 rows in view in one frame of 550 ms, and the frames after shape one row each, about 14 ms a row, so a fill frame is 25 ms at the median and 43 ms at the longest, with the UI thread 0.75 busy until the set is whole after 1,962 frames and 67 s; the fill shapes every row, so the shown set still reaches the size above. The kept sets are bounded (a set over `PARKED_TABLE_BYTES` is not kept), the shown set is not, and it was not before the kept sets. Fix not decided: a cap on a table's rendered size, past which the table is shown as its source text.
- **PREVIEW-DOCUMENT-RESHAPED-AT-EVERY-ARRIVAL** [note] Measured on release builds on the second host, never seen in use at this size: every return to a row renders its parked document again inside `switch_to_workspace` (`restore_workspace_ui`, `render_preview_source`), before the first frame, so every pane waits. For a document of the text cap's size, two measurements agreeing: about 250 to 330 ms for 500 KB of markdown prose, about 700 ms for 455 KB of plain text, about 980 ms for one 500 KB code fence; and for a PNG's decode and upload, 194 to 204 ms for 6000 x 4000. The parked row keeps the bytes, not the shaped document. Fix not decided: keep the shaped document with the parked row within a budget, as the tables' sets are now.

- **PREVIEW-PRESS-REACHES-UNDER-THE-REPLY-DIALOG** [note] From reading code, never seen in use: the reply dialog is drawn
  over the middle of the window, and a left press where it overlaps the preview reaches the preview under it. The mouse
  handler (`input/mouse.rs`, `mouse_input`) intercepts a quit question and a stayed notice but names no interception for the
  reply dialog, and the frame hands the preview's pointer owners only the help peek's or notice's box (`set_cover`), not
  the dialog's rectangle. A PDF page's selection (`PdfSelect::press`), a text preview's selection (`ShapedPreview::hit`)
  and the drawing (`InkLayer::left_press`) each begin on that press; none checks the dialog, so it is one entry for the
  dialog, older than the PDF selection. Fix not decided: the handler takes a left press while the dialog is shown, as it
  takes the quit question's.
- **PDF-WORDS-REQUEST-WITHOUT-REPLY-WAITS** [note] From reading code, never seen in use: a request for a PDF page's words
  whose reply never comes while its connection stays alive leaves the page waiting (`Words::Asked`): the transport's watchdog
  counts silence across the connection, so other traffic keeps it alive, and a press on that page asks nothing again until
  the page is shown again (a page turn, another file or session, a read of the file) or the connection ends. A request
  queued while its computer is down waits the same way until a hello. `rust/frontend/src/ui/CLAUDE.md` states it as a limit.
  Fix not decided: a bound on the wait in `PdfSelect`, which would end it as `Ended` and ask at the next press.
- **HOSTED-RENDERER-CHECK-SILENT-ONCE** [note] A red in one hosted run, 2026-11-24, with no use behind it: on the
  Ubuntu job that runs the window's fixtures under a virtual display, the step that installs the software renderer
  ended with its check (`xvfb-run -a vulkaninfo --summary` piped to a search for the device lines, in
  `.github/workflows/rust.yml`) printing nothing, so the step failed before any test ran. A run that morning had
  installed the same package versions and printed the device; a second run of the job passed. Cause not found. When
  it is seen again: have the step print the checker's own output and exit code before the search.
- **PANE-PAGE-FRAGMENT-MAY-NOT-RELOAD-ON-WINDOWS** [note] After a page in the preview moved its own fragment, a change of
  the file navigates the Windows view to the same address with that fragment (`navigate` keeps the current one), which
  Chromium may treat as a same-document navigation with no reload; the Linux view reloaded (measured). Read from
  `rust/webview/src/windows.rs`, not run.
- **PANE-PAGE-SHOWS-THE-LAST-PAGE-FOR-A-FRAME** [session] A review run on 2026-12-17 with the real helper under a virtual display: when the preview's standing page view is navigated to the next page and shown, it first draws the page the pane left for 12 to 17 ms (two rounds of three) or white for 9 ms (the third), about one frame, before the next page. The view had been sent to `about:blank` at the drop and kept hidden until the show; why it draws the old page is not found. Not measured on Windows.
- **PANE-PAGE-BUILT-AT-START-UP-SIZE** [note] The preview's page view is built with the window's start-up rectangle and
  then moved to the pane's (`PaneView::place`), on Linux as on Windows (the helper builds at the rectangle it is given),
  so a page that sizes itself once at load lays out at the wrong size until it is loaded again. Read from
  `preview/web_drive.rs`, not run; the fix is to build at the pane's rectangle.
- **HELD-WINDOW-CHORD-REPEATS-REACH-THE-TERMINAL** [session] A window chord held past the key repeat delay sends its repeats to the agent pane or the Terminal drawer as the program's own key where no view takes the keys: the branches of the window's chords that act sit under `!event.repeat` (`input/global_keys.rs`), so only the first press is the window's and the repeats fall through to the pane. A person who holds `Ctrl+h` with no home page set, on a Mac or under Wayland (no view is made there), or with the helper missing, sees the agent pane or the Terminal receive a Backspace byte (0x08) once the repeat starts, and any other window chord held there reaches the program as its own key the same way. Seen by a reviewer operating the window, not by a person at a window; not fixed.
- **PREVIEW-EXAMPLE-PAGE-MATH-BLANK** [person] The maintainer reported on 2026-12-17, using 0.7.7-rc.2, that the math
  of the example page `examples/preview/sample.html` is not rendered when the page is shown live in the preview pane,
  where its figures and its video work. The page loads MathJax from an internet address, and a page in a web view
  reaches this computer's own address only (`rust/webview/CLAUDE.md`, guarantees 5 and 14), so the script never
  loads. No fix is decided. Two were named to the maintainer that day: the example carries its math library beside
  it, or a page in the preview pane may reach the internet while the home page stays local, which he asked a session
  to look into.

## distribution

- **MAC-ICON-LOG-TEST-OPEN-WAIT-RACE** [note] A red once in a hosted run on 2026-12-18, on a macOS 27 runner, with no
  use behind it and no change to the code it tests:
  `install::unix::tests::an_icon_started_by_macos_leaves_the_windows_output_in_the_log_file` failed because `open -n
  -W` exited 1 with `Unable to block on applications (initial call to kevent() failed: No such process)`. Read as a
  race in the test, not in the launch wrapper: the test's app ends at once, and `open -W` can register its wait on a
  process that has already ended. Fix at distribution's pass: the test waits on the log file's line, not on `open -W`'s
  exit.
- **RELEASE-STAMPS-NO-MOD** [note] `scripts/release.sh` stamps the product version into the Julia projects its
  `JULIA_TOMLS` lists, and `julia/mods/*/Project.toml` is not among them (the agents view's has no version). Nothing
  ships a mod yet; the landing that ships the mod host adds the mods' projects to the list and gives each the version.
- **CI-JULIA-CACHES-FILL-THE-LIMIT** [session] The repository's Actions caches passed GitHub's 10 GB limit on
  2026-11-30, after five pushes to `main` in a day: 53 caches of the Julia workflow's jobs stood in it, 7.8 GB, each
  named for one run, those of four earlier runs among them, and GitHub removed the Rust workflow's build caches to
  make room, the Linux checks' among them (HOSTED-CHECKS-BOUND-MET-ONLY-WITH-A-CACHE, Closed, has what followed). The
  maintaining session deleted the earlier runs' 39 by hand. Why they were left was found on 2026-12-09:
  `julia-actions/cache` deletes a job's older caches only on a branch other than the repository's default (its post
  step tests the branch before it deletes), whatever the job's permissions, so each run of `main` adds one cache for
  each Julia job, 2 to 3 GB a run, until GitHub evicts the least recently used; and the caches of the two jobs that
  test the root package grew in the week to 2026-12-09 (from 490 to 735 MB on Julia 1.12, from 697 to 863 MB on the
  pre-release), one more set of package images each time a runner of another CPU model built them again
  (CI-JULIA-IMAGES-BUILT-FOR-ONE-CPU, Closed). The limit is reached without them too: on 2026-12-09 the caches of one
  branch's Rust and release gate runs filled the 10 GB, and no cache of the Julia workflow was left, so its next run
  builds every Julia package with none. Which caches the 10 GB keeps is not decided; until it is, a day of several
  pushes can evict the Rust caches, and the Julia caches with them.
- **GATE-NEEDS-A-DISK-TMP** [session] The local gate (`scripts/tests/rc-gate.sh`) gives its jobs `TMPDIR=/tmp`, and the
  product refuses to keep a row's records on a memory-backed file system. On a computer whose `/tmp` is memory-backed
  the install smoke stops at its state folder and nearly every test that starts a row fails (seen by the maintaining
  session on 2026-11-23, when the gate's usual computer was unusable for a night and a second one was tried). So the
  gate runs only on a computer with a disk `/tmp`. Fix when forced: the gate takes its temporary root from a variable.
- **INSTALL-JULIA-SOURCE-CHECK-LIMITS** [note] The installer's Julia skips personal startup files. If a download requires
  package server or proxy settings that exist only in that file, instantiation fails and the installer reports it. Set those
  values and any custom depot in the environment of both the installer and the daemon service.
  The Rust installer checks every manifest entry. An unreachable entry with missing source can fail a working
  kernel. A missing pinned tree can pass when Julia finds a bundled standard library with the same name and UUID.
  The PowerShell first-launch and post-update layout still skips all three instantiations when the kernel manifest
  exists. Only the Rust installer checks package sources. Its preparation steps use the Julia on PATH (possibly a
  selected channel), and its check uses the Julia the daemon resolves. If they select different manifests, retrying
  may keep filling the wrong one. Only a repair preserves untracked manifests. Other install runs drop them and
  resolve again, which also fills the store.

- **INSTALL-JULIA-EXIT-CRASH-FAILS-AN-INSTALL** [note] Seen once, in a hosted run on 2026-11-28 (the release workflow of
  0.7.4, the macOS install smoke that installs the release before and then updates it): during the 0.7.3 installer's
  instantiation of the kernel's environment, Julia 1.12.7 on macOS (arm64) ended with a segmentation fault as it exited, in
  its bundled libcurl (`curl_multi_cleanup`, called from an exit hook), after the packages had been installed and
  precompiled. The installer reads the step's exit status, so it ended `FAIL: julia: instantiating julia/kernel failed; run
  it again`, with nothing wrong in the install it had made. The job passed when run again, the run of the day before had
  used the same Julia with no crash, and the three other macOS install smokes of the same run passed, two of them through
  the same installer. So a person's install on a Mac can fail this way, and the installer's words say what to do. Not
  tried: whether the installer could tell a crash at exit from a failed instantiation (the step could be run once more
  by the installer itself, or judged by the manifest and the package sources it left, as the final check already reads
  them).

- **INSTALL-SHELL-DEPOT-DIFFERS-FROM-SERVICE** [note] Measured in an isolated Linux user service on 2026-11-22.
  An installer inherits `JULIA_DEPOT_PATH` exported in its shell. The managed daemon's launch command received an
  override exported by its shell startup file, but an export made only in the installer's shell was absent. The source
  check therefore proves what the installer's environment can see. The proposed fix is to compare any explicit installer
  override with the managed service's effective setting and name the setting to change if they differ.

- **UPDATES-FOLDER-KEEPS-EVERY-STAGE** [note] From reading code while planning the update's mark, and seen in one computer's folder by a session reading it, 2026-11-22; not seen to cause a fault: only an apply removes old staged release folders (`scripts/sot-apply.sh`, its last loop, and only this target's), so a computer that is moved by installer runs and never by an apply keeps every stage it ever made. The one folder looked at held 15 stage folders, the oldest of v0.2.2, 415 MB in all. No fix is decided.
- **COMM-REFUSAL-ENDS-INSTALL-MIDWAY** [note] A review probe on 2026-11-21 found that a personal file at a shared command path, or any file the comm install cannot update, ends `sotd install` after the installed version has switched and the old one has been pruned, before the daemon restarts and the install record is written. The installer reports the failure and a second run completes after the cause is removed. This has not been seen in use. Have the installer ask whether the comm install can complete before switching versions.
- **WIN-COMM-HOOK-HOME-SPACE** [note] From reading code, never seen in use: the two hooks the comm installer writes into
  a person's own Claude settings (`comm-status-idle.sh` on Stop, `comm-subagent-guard.sh` on PreToolUse) run the command
  `$HOME/.sot-comm/bin/<script>` (`_hook_command`, `src/claude_hooks.jl`), with `$HOME` unquoted, so a shell that runs
  it splits a home that holds a space (`/c/Users/First Last` in Git Bash) into two words and the hook fails. The Unix
  installer refuses such a home; Windows refuses none. Unmeasured: which shell Claude Code on Windows runs a hook
  command with. The layer's hooks are written by quoted absolute path and are not affected. Fix not decided: a quoted
  home, `"$HOME"/.sot-comm/bin/<script>`; the unquoted spelling is already in `_EARLIER_HOOK_COMMANDS`, which an install
  retires, and `_comm_keep_json` and `_add_comm_hook!`'s manual line put the command into JSON text unescaped.
- **WIN-SSH-JUNCTION-UNTRUSTED** [session] On a Windows computer, a sign-in over ssh by key cannot follow the
  install's junctions (`repo\current`, `julia\current`): a listing through either answers "The path cannot be
  traversed because it contains an untrusted mount point", and so does a process created through WMI from that
  sign-in. The installer itself works over ssh (it stages, and the next start at the desk applies), but nothing started
  from ssh can run the launcher's paths, so a daemon a remote person needs on a computer with nobody signed in at its
  desk has no supported start. Seen 2026-11-14; the daemon was started by hand with `SOT_RESOURCE_ROOT` set to the
  version folder and that version's `scripts/sot-local-daemon.ps1`, created through WMI so it outlives the ssh session.
  Fix not decided: a start for a daemon with no desk session that resolves the version folder without the junction.
- **INSTALLER-NEWEST-TAKES-A-DRAFT** [session] On a pre-release install the prelude of `scripts/install.sh` and
  `scripts/install.ps1` (and the preludes of 0.6.6-rc9.14 on) lists the releases through GitHub's API: `newest_release`
  takes the first entry, and from 0.6.6-rc9.15 on sends `GITHUB_TOKEN` or `GH_TOKEN` when set. Seen in test runs, three
  ways: with a token GitHub refuses, a 0.6.6-rc9.15 install's entry ends `FAIL: target: could not list the releases of
  kalidke/ship-of-tools` (401), where the same run without the token moves the computer to 0.7.0; on a hosted macOS
  runner, main's entry from 0.6.6-rc9.15 ended `FAIL: target: could not list the releases ... GitHub refused the
  anonymous request (HTTP 403, its rate limit for this network address)`, twice, as a computer behind a shared address
  would; and with a token that has push access the list holds drafts and its first entry is one (seen: the draft
  `v0.7.1-rc.3`, where an anonymous call gave `v0.7.0`), whose files answer 404 by tag (that run was not made). It is
  also a second rule for one concept: the updater takes the highest published version, the prelude the first listed, and
  GitHub lists by creation. Fix: one owner; at the least the prelude skips drafts, lists anonymously after a refused
  token, and falls back to the latest release when the listing is refused. Until then `docs/UPDATE-AGENT.md` reads the
  newest release from the latest-release redirect (no API call) and runs that release's own installer with
  `SOT_INSTALL_TAG`, which skips the prelude, the one reader of either token.
- **UPDATE-FROM-06-UNTESTED** [note] The release run's update legs start from `v0.6.6` and from the release before. Run
  by hand on 2026-11-11 with `docs/UPDATE-AGENT.md`'s command (Linux test containers, hosted macOS and Windows runners):
  from 0.6.6-rc1, rc9.13 (Linux and macOS), rc9.14 (Windows), rc9.15, 0.6.6, a pinned 0.6.6 and 0.7.0, each ended `PASS`
  at 0.7.0 and a second run changed nothing. Also run, in Linux test containers with a stand-in for the service manager
  and a stand-in agent in a real 0.6.6 row (so no row scope): the agent ran the command inside the row and was ended
  mid-run, the row started again with a new conversation, its repeat ended `PASS`, and a send to the row from a session
  outside any row said `filed`; with a live REPL in the row, the run without `SOT_INSTALL_TTY` hung
  (INSTALLER-ASKS-A-ROWS-TERMINAL), and with it the run stopped at the question, the yes ran the update, and the repeat
  ended `PASS`. Still in no gate, and not run: a row under a real systemd unit, a row on Windows or macOS, a window's
  lease, a Windows install older than rc9.14, a glibc 2.31 host, and `comm/tests/interop-066.sh`. Fix: a leg from the
  last 0.6.6 candidate, and part 1 of the interop script in the local gate while a 0.6 computer exists.
- **UPDATE-ORDER-UNRUN** [note] `docs/UPDATE-AGENT.md` step 2 ("Daemons before windows") and the check in step 5 were run
  in Linux test containers with a stand-in `ssh` and a stand-in service manager (several computers, each a scratch home
  with its own host name; a home shared by two computers, with a state folder of its own per computer), and their
  commands on hosted macOS and Windows runners against a 0.6.6 daemon on the same computer, read by 0.6.6's and by
  0.7.0's `sotd`. Not run: reading a far daemon through a real ssh login from any system (a slow login reads as unknown
  in step 2 and as not answering in step 5, which the runbook says to read twice), a real systemd unit, a home shared by
  computers that also share one daemon state folder (the daemon takes one lock per state folder, so the stand-in gave
  each computer its own), Windows or macOS updating by the runbook with older daemons, and a 0.6.6 install older than
  rc9.13, whose plan names `tcp:` addresses nothing listens on, so every daemon reads as unknown and the runbook asks
  the person (run on Linux with 0.6.6-rc1), and a Windows computer (the page counts every one as a window; the Linux
  rule that a computer's declaration and its install agree is read from the installer, not run). The stand-in `ssh`
  and `hostname` print each computer's test name, so the host-name check of a `--backend` pair ran against them, not a
  real login. A hub that
  is not the alias the sync named (a group member's copy naming a third computer) has an ssh check in the page that no case
  ran, and a failing `ssh ALIAS hostname` is shown, not tried. The runbook never updates another computer: it stops and names the order.
- **BACKEND-PAIR-NEEDS-HUB-HOSTS-TOML** [session] A `--backend <alias>` laptop installed before 0.6.6-rc9.13 (the window
  dials `SOT_HOST` through a tunnel) has no `hosts.toml`, and neither has its server. 0.7's installer on the laptop ends
  `FAIL: enroll: could not read the hosts.toml on '<alias>'`, and the 0.7 window dials only the plan's hosts, so even with
  both computers on 0.7 the window opens with no host until the server declares a group (nothing writes a first
  `hosts.toml`: `sotd topology set` edits one, `sync` fetches one). Seen in test containers (a 0.6.6-rc1 pair, both
  orders). The update runbook therefore stops on both computers of such a pair with nothing changed, and tells the person
  to write the three-block file on the server and run `sotd topology sync --hub <server>` on the laptop; with that file
  the same message moved the pair in a test. A server that holds a group file not listing the laptop is the hub owner's
  `sotd topology set add <laptop> <flags>`, the flag taken from the record (`--frontend` for a window computer, `--daemon` for a daemon-only member), and the
  runbook says so (tested for a `--backend` laptop, a daemon-only member and a `--local --hub` member). The group file's names are
  each computer's own host name and the window reaches the hub by that name in ssh, so a pair whose server prints another
  name than the alias the laptop uses (`lab` against `srv`) has no way through that the runs could show: the runbook
  leaves it as it is and says so. Fix: the installer on the server, or `sotd
  topology set add` on a hub with no file, writes the one-hub file, and the group file names a host apart from its ssh
  alias; a design for review.
- **AUTO-UPDATE-SPLITS-A-PAIR** [session] A release daemon checks for the newest release daily, stages it, and applies it
  at its next start; a window-only install updates itself at its next launch (`rust/frontend/src/selfupdate.rs`; this half is known by
  reading, only the daemon's staging was seen). Neither
  asks the other computers, so a restart of one computer's daemon or window can move it to a release its pair does not
  speak, with no agent involved. Seen in test containers: a 0.6.6 hub that had run for a few minutes had staged 0.7.0,
  and its next start applied it, with no agent having updated it. The runbook's stop tells the
  person not to restart the window or the daemon until the named computers are updated. Fix: the daemon applies a staged
  update only when no daemon it serves would be left on another protocol, or the staging stays off until the group is
  updated; a design for review.
- **UPDATE-OTHER-COMPUTERS-BY-SSH** [feature] When step 2 of the update runbook finds older daemons on other computers it
  stops and names them, and an agent on each computer runs the same runbook. Updating them from the one run, over ssh
  with each person's yes, is not built: it needs a proof per system (a Windows daemon over ssh has none) and ends the
  agents running on those computers.
- **INSTALLER-WINDOWS-ASK-UNWITNESSED** [note] Windows' `read_answer` (`rust/backend/src/install/daemon.rs`) asks on
  standard input only when it is a console, so an agent's run on a console-hosted Windows shell with its standard input
  at a pipe or empty should not ask; read, not run. Owed: a witness that such a run ends at the restart question with
  its `daemon:` line and changes nothing. `docs/UPDATE-AGENT.md` gives the installer an empty standard input there.
- **ROLLBACK-ACROSS-A-LINE** [note] The installer's rollback (`sot-apply.sh --rollback`) restores binaries, links, unit,
  wrapper and record, not comm and not rows. From 0.7 back to 0.6.6 the comm wrappers call `sotd comm`, which 0.6.6
  refuses, until the next launch; rows 0.7 retired stay ended, and 0.7 supervisors run on unseen by the 0.6.6 daemon,
  so a start there could run a second agent in the folder. Fix: refuse a rollback across a protocol change, or say in
  the manual that the move to 0.7 is one-way.
- **UPDATER-LISTS-TWENTY** [note] The updater reads one page of 20 releases (`rust/updater/src/fetch/mod.rs`). A stable
  install is offered nothing once 20 pre-releases are published after the newest stable; it holds today because
  candidates stay drafts. Fix: read GitHub's latest release for the stable channel if candidates are ever published.
- **INSTALL-OBSERVE-071** [note] For 0.7.1. The branch `pass/install-observe` holds the observation rebuild (`Fact<T>`, the
  Machine seam and fake-machine phase tables, the decision table, a verdict that drops no reason, every question bounded)
  and our four subcommands answering the installer as one JSON value of a shared serde type. Three blockers remain: the
  bash unit form's flattened `argv[]` cannot fix Bash's argument boundaries (`role.rs`; read the unit some way that keeps
  argv boundaries, or refuse the bash form's ownership as unknown); `--json` argument errors print no JSON
  (`same_version.rs`, `update/cli.rs`); a multiline reason reaches the verdict unchanged (`verdict.rs`; render one
  line). Also: tests that drive `decide`, the update and the final checks with a cut listing, and the remaining text
  readers of our own output (session-socket-path, update direction, `--version`). Rebase onto main first; the 0.7.0
  minimum changed `procs.rs`.
- **INSTALL-STATE-EMPTY-EXPORT** [note] With `~/.bashrc` exporting an empty `XDG_STATE_HOME`, a home on NFS and the
  installer's own `state.conf` in place, `state::setup` (`get_nonempty`) treats the empty export as no choice and approves
  the scratch folder, while the daemon, which sources `~/.bashrc`, resolves the empty export to the NFS default. Treat a
  present-but-empty export as an explicit choice of the default in `setup`, or name it in the verdict.
- **OLD-SUPERVISOR-DESK-STEP** [session] A window whose launcher predates the code id gets the update armed and a desk step
  (quit with Keep, start from the shortcut), so a box whose account is signed out cannot be updated remotely
  (`rust/backend/src/install/supervisor.rs`, `windows.rs`). Applies to 0.6.6 and earlier launchers; the 0.7 installer
  asks the daemon for its children, which answered correctly on a Windows box. Open only for those older windows.
- **INSTALL-1B-LEFT** [note] Left by the installer pass: the Unix end check's callers have no test (`unix::daemon_after`
  takes the whole `Plan`, which has no test constructor, and runs systemctl from PATH); several guarantees still carry
  first-round tests (the record, the Julia floor, the option names, folder trust with no guarantee); the Windows
  launcher's log words that `sotd install` reads are a seam no test holds (`docs/integration.md`, the
  supervisor-record row); the launcher code id's file list is tested only through the id's behavior
  (`test-install-layout.ps1`).
- **RETIRE-06-DELETE** [note] In the release after 0.7.0, delete `rows/spawn/retire_06.rs` with the 0.6 journal reader, its
  tests, its fixtures and the `.retired-voyages` sweep step; distribution then refuses an install that jumps a 0.6 box
  straight past 0.7.0, or keeps the retire. Rows takes part.
- **OPS-DELETE-GUARD-POWERSHELL** [note] The PowerShell half of the delete guard is unbuilt (`scripts/sot-apply.ps1`, near
  its removal steps). Found by reading an earlier head; not re-read against main.
- **LOCK-PID-PROBE** [note] The updater stage lock (`rust/updater/src/lock.rs`) and `sot_log_protected`
  (`scripts/lib/sot-daemon.sh`) trust a pid probe, so a reused pid reads as a live holder. The stage lock is bounded (a
  12 h takeover by age; a refused acquire names the lock and its owner); a reused pid keeps one old log from pruning. A
  held-lock form needs a design for macOS (no `flock` command) and PowerShell (.NET `FileStream.Lock`).
- **JQ-PROVIDE** [feature] Bundle or download `jq` with the install, so a box without it needs no manual step. Every
  installer already checks for jq and names the install command, and a send or poll without jq prints FAILED naming jq.
- **CONVERGE-HOLDS-LEASE** [feature] A converge started over ssh holds its own window lease across the window's
  exit and sends Keep once the window is gone, so a box whose supervisor predates the lease can be updated remotely with
  its sessions kept. Premise to test first: an rc9.12 daemon grants a lease to a same-user ssh process.
- **WIN-SHELL-TEST-HARNESS** [note] One Windows shell-test harness (a scratch user, the machine variables, native and Git
  Bash paths, permissions) for every Windows shell and installer witness, in place of per-test fixture fixes: the
  publish-guard passes each lost one to two hours to per-test Windows fixture rounds.
- **SETUP-GUARD-WINDOWS-SPEED** [note] On hosted Windows each real Git Bash enrollment by `scripts/setup-publish-guard.sh`
  takes tens of seconds to minutes (four in parallel: each guard unit test 9 to 11 minutes), part of it the script's
  PowerShell calls. An install enrolls two clones. Measure one enrollment on a real Windows desk, count the PowerShell
  starts per run, and fold them into one or into the installer's Rust.
- **GUARD-ADVERTISEMENT-NOTES** [note] All minor. (A) `scripts/hooks/pre-push`'s comment says the walk refuses a first
  field that is not an object id, but it tests the excluded-id file before `oid_ok`, so an empty, `.` or `..` field is
  skipped, not refused (harmless); swap the two checks so the comment is exact. (B) On Windows a POSIX-form destination
  path handed to the hook is converted on its way to git.exe, so the `--get-url` equality can refuse falsely (fails
  closed). (C) Optional deletions: `tracking-unrelated` overlaps `tracking-overlap` and `tracking-pushurl`;
  `ls-remote --refs` would drop HEAD and peeled lines; the old-id queue is covered by the advertisement.
- **SHARDS-REST-EXCLUDE** [note] `shards.py`'s rest-0 builds `--lib` with an `--exclude` for every package whose library
  the table names (`selection_of`), and in the same cargo call selects the unnamed test targets by name; a test target
  of an excluded package then fails as "no test target named ... in default-run packages" on every hosted system, while
  the local gate and `shards.py check` stay green. The three moved platform tests were named in the `plat` shard
  (9453f035b). Open: make `check` refuse an unnamed test target whose package rest-0 excludes, or split rest-0's library
  selection into its own cargo call.
- **WIN-JOB-RECORD-HANG** [note] Twice a hosted Windows job's log ended with its tests ok and "Cleaning up orphan processes"
  yet its record stayed `in_progress` for tens of minutes while the run read completed success. A watcher that waits on
  every job's record hangs. Find whether the runner's orphan step waits on a process our tests leave; until then a run
  whose every job log ended green is read as green. Needs a hosted Windows runner.
- **MAC-RUNNER-SPEED** [note] Hosted macOS runners ran at a half to a quarter of their usual speed on 2026-11-03 (build
  4m12 against 1m05 with a full cache hit), and three jobs failed on time with no test failed; the same was seen on
  hosted Windows (`window_startup_hardens_handles_before_starting_children` past its child's absolute deadline). Every
  step of the build+test job now has its own bound and the job ceiling is their sum. Open: headroom that names the
  runner (a ceiling that excludes the build, or a slow-runner note in the verdict), not a raised bound; the release
  gate's native pane timing bound is the same class.
- **TEST-SCRATCH-ON-DISK-LIMITS** [note] What the tests' durable scratch (`sot_platform::test_scratch`) leaves, from a
  review's reading of it (2026-11-28). The gate's install smoke on a computer whose `/tmp` is tmpfs puts its tree under
  `/var/tmp`, outside the folder the gate's job removes, so a gate killed during the smoke leaves it there (the smoke's
  own exit trap removes it on any end but a kill). `rust/frontend/src/ui/app/native_pane_daemon_tests.rs` and
  `scripts/tests/installer-publish-guard.py` still put a state root under the temp folder (the first runs on hosted
  Windows and macOS only; the second's assertions accept the extra step an install then reports). Only a sentence in
  platform's contract stops the next test from doing the same, where the tests' environment pin could refuse it. A
  computer whose `/var/tmp` is itself tmpfs is not handled. tmpfs and ramfs are recognized in three places (the
  daemon's state-root check, the helper, the smoke's shell line) where platform's volume recognition could hold one.
- **RUST-YML-PUSH-FILTER** [note] `rust.yml`'s push filter omits `core/**` and `julia/**`, which its Rust tests exercise; a
  271-line catalog proves a 24-line runner (a source-spelling test).
- **SECRET-SCAN-AFTER-PUSH** [note] The secret scan (`.github/workflows/gitleaks.yml`) runs only after a push and reads every
  pushed branch, and the pre-push publish guard does not scan for secrets, so a real token committed on a branch is public
  before anyone sees it. Seen when a made-up Slack app token in a test reached four pushed branches and turned main's scan red.
- **GATE-OWN-SUITES-HOSTED-ONLY** [note] The local gate (`scripts/tests/rc-gate.sh`) never runs the gate's own suites
  (`scripts/tests/test-rc-gate-*.sh`); they run only in the hosted `rust.yml` and `release-gate.yml` after a push, so a change
  to the gate lands on whole runs that cannot see its own cases fail. Seen 2026-11-07: a commit whose scope case failed
  passed two whole runs. Fix: run them in any run whose scope holds a gate script.
- **GATE-NO-RELEASE-PROFILE** [note] No local gate job and no hosted run before a tag compiles the release profile, so a
  release-only compile error is first seen at the tag build (`release.yml`). Seen 2026-11-07 in review: a hold point's
  release expansion did not compile; the hold tool now expands one form in both profiles.
- **GATE-KEEPS-NO-FAILED-LOGS** [note] The local gate deletes its log folder at each run's start, so a failed job's log is
  gone once the next run starts. Seen 2026-11-07: a run failed the sotd unit tests' first part (`sotd__sotd-c-1`, exit
  101) once, the runs before and after it were clean, and the next run had deleted its log, so the failing test is
  unknown. Fix: keep each run's summary and every failed job's log under a folder named by the commit.
- **SCRATCH-GUARD-RMDIR-STOP** [note] The scratch guard's run removal (`scripts/tests/scratch-guard.ps1`) is
  `cmd /c rmdir ... 2>&1 | Out-Null`; under a suite's `$ErrorActionPreference = 'Stop'`, Windows PowerShell 5.1 turns a native
  command's stderr into a terminating error (`scripts/tests/test-native-stderr.ps1`), so if rmdir printed anything the
  parent would end with exit 1. Found reading code in the scratch guard diagnosis; never seen.
- **HOSTED-RENDERER-APT-STALL** [note] The per-landing hosted run's step that installs the software renderer and the
  virtual display (`.github/workflows/rust.yml`, Linux shard `rest-0`) downloads its packages from Ubuntu's mirror under
  a 120 second bound; on 2026-11-10 the mirror served one 17.5 MB package too slowly, the step timed out (exit 124)
  before any build or test, and a re-run of the job passed; the same stall ended a second run that morning. A cached
  package set, or the bound widened only for the download, would keep a mirror stall from reading as a red run.
- **WIN-INSTALL-LISTS-WHOLE-PROCESS-TABLE** [note] From reading code, never seen in use: the installer's process listing on Windows (`rust/backend/src/install/procs.rs`) asks for the whole process table through CIM, the query that ran past 30 s twice in a hosted test (WIN-CIM-LISTING-30S, closed for the test alone). An install on a loaded Windows computer could wait as long.
- **GATE-SCOPE-SHELL-READER-OF-RUST-FILE** [note] From reading code: `agents/tests/test-sot-fe-chat.sh` reads `rust/protocol/src/ops/told_words_cases.tsv`, and a scoped gate run of a change to that file alone selects the protocol crate and not the agents shell suite, so `sot-fe`'s words could drift from the file unseen until a whole run. The gate's stated limit (a shell test that reads another folder is added by hand); the fix is a row for it.
- **HOSTED-ONLY-GATE-SUITES** [note] From a review, the class LOCAL-GATE-OMITS-ITS-SCOPE-SUITE was one case of: eleven suites for the gate's own scripts run only in the hosted checks job (`test-rc-gate-basename.sh`, `test-rc-gate-logs.sh`, `test-rc-gate-installer.sh`, `test-rc-gate-target.sh`, `test-gate-target-lock.py` among them), so a change to `rc-gate.sh` can pass the local gate and turn the hosted run red. Not seen red. The fix for the class is one check in the scope suite: every hosted `scripts/tests/test-*` step is either run by the local gate or exempted with its reason.
- **SCRIPT-TESTS-LIST-PROCESSES-THROUGH-CIM** [note] From a review on 2026-12-17, not seen in use: the Rust tests' capsule listing left PowerShell and CIM (WIN-CAPSULE-LISTING-CIM-BOUND), and five script suites still list processes through `Get-CimInstance Win32_Process`: `scripts/tests/test-local-daemon-support.ps1`, `scripts/tests/in-job.ps1`, `scripts/tests/test-sot-within.ps1` (the whole table) and `scripts/tests/test-local-daemon-own.ps1` with no bound of their own, and `scripts/tests/installer_process.py` (the whole table, bounded to 5 s). A cold WMI service, the cause of WIN-CIM-LISTING-30S and WIN-CAPSULE-LISTING-CIM-BOUND, can hold any of them past its job's bound. The product's own PowerShell listings are WIN-INSTALL-LISTS-WHOLE-PROCESS-TABLE's.
- **HOSTED-WEBKITGTK-INSTALL-MET-ITS-BOUND** [note] The hosted Linux job that tests the web view helper installs the
  WebKitGTK development files with `apt-get` under a 150 s bound (`rust.yml`, the step named for that install). On
  2026-12-17 one run's first attempt ended red at that step, read then as the bound met, and its second attempt passed
  with nothing changed, so the bound rests on the runner's package mirror being fast. No fix is decided.

## chat

- **CHAT-POST-REFUSED-OUTSIDE-THE-ROWS-ROOT** [note] From reading code, by the analogy of a fault a review ran on 2026-12-17 in the shared workspace's session commands (fixed there): `sot-fe chat post`, `delete`, `read`, `pair` and `unpair` take the session's handle from `comm-context.sh` (`_chat_handle`, `agents/sot-fe/sot-fe-chat.sh`), which names one only when the working folder's git top, or the folder itself outside git, is the row's own root; a session working in a worktree of its project or in a folder outside the project is refused as having no comm handle. Fix decided by the shared commands' fix: the command sends the row alone and the daemon takes the handle from the row it already resolves.
- **CHAT-COUNT-MISSES-WHAT-THE-HUB-DID-NOT-HEAR** [note] The strip's count of new chat posts (built 2026-12-16, used by no
  person yet) counts the posts the hub's Slack listener receives while the daemon runs, and every count starts at zero at
  the daemon's start, since Slack's own read markers are not read. Since the catch-up read, a post made while the
  listener's socket was being made again is counted once the socket is back, for a channel that does not deliver mail (a
  delivering channel's pass recovers its own). What stays uncounted: a post made while the daemon was down, for a channel
  that delivers no mail (the daemon-down half waits for the read marker); a post made between a service's start and its
  first hello; a post pushed past the 20-post page by 20 newer ones while the socket was down; a post whose catch-up
  read failed or was refused by a rate limit (the next gap reads again, and none is tried before it); a delete lost in a
  gap for a delivering channel (no page is read for it, and a pass hands over no deletes) or for a post older than the
  page, which stays counted; and a start after a pairing, which begins every count again at zero. Handled at the chat's
  pass.
- **CHAT-COUNT-IGNORES-SLACK-READS-AND-REPLIES** [note] The count clears only when a Chat drawer shows the channel at its
  newest post, or the person posts in it: reading the channel in Slack's own app, or opening a thread, clears nothing, and a
  reply in a thread is never counted, so a channel whose only news is replies shows none. Handled at the chat's pass.
- **SLACK-NEW-APP-PAGE-ERRORS-ON-FIRST-OPEN** [person] Seen on 2026-12-07 by the maintainer, taking the manual's
  pictures: the address `chat::slack_app_url` makes (here for the name `Ship of Tools (demo)`, opened by a session in
  his browser) brought up Slack's page that makes an app with errors at the first opening, and the same address opened
  again a few minutes later showed the app filled in with no error, and the app was made from it. The error's words
  were not read, so whether Slack refused the description, the address, or a page loaded before the sign-in is not
  known. The manual's setup page says to open the page again. Not fixed, cause not found.
- **CHAT-LIST-LIMITS** [note] From the three readings of a session's listing, none seen in use: a `chat.toml` that is valid TOML
  but that the load refuses is marked from its raw text, while every pairing then answers `not_saved`; a channel held only by
  a mapping whose folder is gone is told as held by a project; a listing does not tell a session its own project's channel
  from another project's (both are `taken`); no test pins the line logged for a file that cannot be read; and where two
  connected workspaces list one channel id, a pairing the contracts call `unchanged` or `channel_taken` can be answered
  `already_paired` (refused either way). A change of the default workspace by hand between a listing and its pairing is
  closed only by the skill's rule to pass the listed workspace's id.
- **CHAT-LIST-UNMEASURED** [note] A session's listing of the Slack workspaces and channels it could pair a project with (`sot-fe chat
  workspaces` and `sot-fe chat channels`, the daemon's `chat.channels` with `by`, chat guarantee 30), asked by the maintainer on 2026-11-25
  after a first pairing in use was refused for a channel name the hub's Slack app could not see, is proved against the fake Slack, and
  a session ran both on a live hub on the second 0.7.4 candidate on 2026-11-26: the workspaces listing named five connected
  workspaces with the default marked, and the channels listing of the default one printed nine channels with their kind, whether
  the app is in each and whether a mapping holds it, the asking project's own private channel among them as `taken`, and no
  private channel the app is not in. No one has compared a listing with Slack's own list, which is the check still owed: a listing
  shows the public channels, the private ones the app is in, and no private one it is not in, and marks the channel a project is
  paired with `taken`; a workspace of over 1,000 channels is cut and says so.
- **CHAT-READ-UNMEASURED** [note] A session's read of its channel (`sot-fe chat read`, `chat.read`, chat guarantee 37) is proved
  against the fake Slack only. The checks are made on the first release candidate that carries it, on a live hub and in a throwaway
  channel, before a release is published (nothing in the build or the release gate enforces it). In order: (1) a post, then the
  read: the post's line, with its time and `session "<handle>"`; (2) four file posts, at the top level and into a thread, each with a comment and without one: for each, whether it printed
  `posted <ts>` from the share's own answer, from the daemon's one `files.info` read, or neither (this settles which of the
  two decided the posts seen on 2026-11-25, which printed a time with a comment and none without), and that no printed time is a
  thread parent's; then `read --thread` of the thread ones: each line names the id `posted file <id>` printed, as `session`
  (`app` if Slack's share carries no mark of the app's own); and `sot-fe chat delete` of one's time (check C1 of CHAT-DELETE-UNMEASURED: the post and its file go); (3) delete a thread's parent that has replies, then read the channel: one `not-shown` line, and whether `read --thread` of
  it lists the replies or nothing (the probe CHAT-DELETED-PARENT-THREAD-UNSERVED owed), after which the person deletes those
  replies in Slack; (4) a channel of more than 50 messages: `more` and `--before` read on with none twice and none missing; (5)
  after an exit 3 of a post, the daemon's log names the step and the code. Also unmeasured: when Slack puts a share into the
  channel's history, and which failures real posts meet. Seen so far, on the second 0.7.4 candidate on 2026-11-26, by a
  session against real Slack: a thread read printed a reply's line (time, `reply thread=<parent>`, `session`, the handle,
  `files=none`, first words); every channel read was refused (CHAT-READ-REFUSED-AT-ZERO-OLDEST, Closed); two file posts, one
  at the top level with a comment and one into its thread with none, each printed `posted <ts>` (which of the share's own
  answer and the one `files.info` read decided is not known); and the thread read listed both by file id, as `app` where they
  should read as `session` (CHAT-OWN-SHARE-READS-AS-APP, Closed; the read of them after that fix is not seen). Owed,
  besides the five checks above: a channel read and a thread read on a candidate that carries the fix (the read now asks
  from `1.000000`), and a refused read's log line seen on a live hub. Close this item when the five checks have been seen.
- **CHAT-DRAWER-HIDES-DELETED-PARENT-THREADS** [note] From reading the code, not seen in a window: the Chat drawer shows no thread
  whose first message was deleted and has replies, because Slack lists such a parent as a tombstone, which the chat normalizes as
  `Unsupported` and never as a record, and the drawer's history pages keep only records. A session's read lists such a parent as a
  `not-shown` line and reads its thread. Not built for the drawer.
- **CHAT-LIST-READS-ARE-UNBOUNDED** [note] From reading the code, not seen in use: each session's listing reads up to five pages of
  Slack's channel list (`Api::channels`), a rate-limit answer to any read pauses every read of that workspace until it passes (the
  windows' history reads and the delivery's passes too), and nothing bounds how often a session lists. The skill tells a session to list
  once before a pairing; no limit is built. A session's read of its channel is one scan each and is bounded only by its skill, the
  same way (CHAT-READ-UNMEASURED).
- **CHAT-LIST-SHOWS-PRIVATE-CHANNELS-TO-SESSIONS** [note] A session's `chat.channels` lists the private channels the Slack app is in,
  by name, to any session of its computer, as the window's channel list shows them to a person. A session is told
  by its skill not to repeat them to anyone but the person, and the daemon cannot check that; the handle check is attribution among
  one account's programs, not a security boundary (chat guarantee 30). No limit is built.
- **CHAT-SESSION-PAIRING-CHURN** [note] From reading the code of a session's pairing, not seen in use: each changed pairing, a
  window's or a session's (`chat.row_pair`, `rust/backend/src/chat/setup.rs`), restarts its Slack workspace, so every window
  watching a channel of it resyncs and each of its delivering channels owes a pass, and nothing bounds how often a session
  may ask. An agent that pairs and unpairs in a loop churns the workspace. The session skill `sot-chat-pair` tells an agent not to; no
  limit is built.
- **CHAT-WINDOW-UNPAIR-WAITS-ON-ITS-REQUEST** [note] From reading the code of a session's pairing, not seen in use: a window's `chat.pair`
  waits for the reload of the workspace its request names (`chat.toml`'s when it names none), not for the workspace whose
  plan changed, so a window's unpairing of a folder mapped in another workspace replies before that workspace's restart ends.
  A session's `chat.row_pair` waits on the workspace the removed mapping named. Left as it is: the window's own behavior
  does not change.
- **CHAT-DELETE-UNMEASURED** [note] A session's delete of a post its project's Slack app made, with the files the app posted
  with it (`sot-fe chat delete <ts> [--thread <ts>]`, `chat.delete_post`, `Api::delete_post`, chat guarantee 36), asked by the
  maintainer on 2026-11-24 for the message and on 2026-11-26 for its files too, is proved against the fake Slack only: the
  fake plays what Slack was measured to do on 2026-11-26 (a throwaway channel, the hub app's bot token, four shares made the way
  the daemon makes them), and that measurement covered a top-level share's message and its `files.info`, a thread share's entry (the reply's own `ts` with
  `thread_ts` and `latest_reply`), an image, JSON bodies for `files.delete` and `chat.delete`, the read's one-second window, a message deleted
  alone (the file survives, shared nowhere), a file deleted alone (the message stays with a tombstone entry) and the repeat
  answers. The checks are made on the first release candidate that carries the command, on a live hub and in a throwaway
  channel, before a release is published (nothing in the build or the release gate enforces it). In order: C1, a top-level file
  post of one text file and one PNG (the measured files were small snippets, and a 1x1 PNG, listed alike): `deleted <ts>` and `file <id> deleted`; Slack shows
  neither, and the file's `files.info` is `file_deleted`. C2, a reply file post: with no `--thread` it is `gone` (a reply was
  not looked for) and nothing is deleted, then with it it is deleted whole (that a reply's share is listed in `files.info` at the
  reply's own time was measured on 2026-11-26, so this checks the whole delete of it). C3, a file post in a private channel the app is in (its `shares.private` and `groups`).
  C4, the one whose failure is unsafe: a person shares a session's posted file into a second channel the app is in, and into a
  direct message the app is not in, and the session then deletes its post; the file must be kept (`shared_elsewhere`) and stay
  in the second channel, and whether `files.info` under the bot token lists the direct message's share is recorded: if it does
  not, that file was deleted from that conversation too, which no design can see (the options: accept it and say so in the skill
  and the manual, or do not ship the file delete). C5, a message a person typed in Slack, and a post a person made with a file
  from the Chat drawer under their own user token: `refused not_own_message`, and the daemon's log names
  `step=conversations.history` with no `files.info` and no `chat.delete` sent; this rests on a person's post carrying no `bot_id`
  of the app (CHAT-PERSON-POST-NOT-ANSWERED), and no longer on Slack's own refusal of the bot token. C6, a text post with no
  file: `deleted <ts>` and no file line. C7, a thread parent with replies, deleted, then deleted again: the second answer is
  `gone` (the placeholder Slack keeps for such a parent is read as gone by its `subtype`, whose shape is unmeasured; if it
  differs, the second delete is refused `not_own_message` or `unclear_file`, safely); the replies stay, as a delete removes one
  message. Also unmeasured: a private channel's `files.info` shape (C3: any other shape than the assumed one is `unclear_file`, so
  nothing is deleted), `files.delete`'s rate limits, several files in one message, and what Slack answers
  `files.delete` for a file the bot does not own (never sent). The words of `not_own_message` claim no more than that the
  message is not the app's, or Slack would not let the app delete it; a workspace whose administrators restrict who may delete
  gives Slack's code. Seen so far, by a session on a live hub on 2026-11-24, in its own channel and not a throwaway one, with
  the older delete of a message alone: of a custom-`username` own post, 19 of the app's own text posts in threads deleted; 11
  posts a person had already deleted in Slack answered `gone`. Seen on 2026-11-25, by another session on the same hub in a
  throwaway channel, on its person's word naming each message, with the older delete: a message the maintainer had typed in Slack
  was refused; the session's own post with a reply under it was deleted and the reply stayed; the session's own post that shared a
  file was deleted, and its file stayed in Slack shared nowhere (CHAT-DELETED-POSTS-LEFT-FILES). Seen on 2026-11-27 on the
  fourth 0.7.4 candidate, the first with the delete of files, by a session on a live hub in its own channel and not a
  throwaway one, on the maintainer's word naming its two test posts: a reply that shared one small text file, asked for with
  `--thread`, answered `deleted <ts>` and `file <id> deleted` in two seconds, and the read of the thread no longer listed it;
  the thread's first message, a file post with a comment, then answered the same, and the read said the thread holds no
  message; each asked once more answered `gone`. That is the second half of C2 and, for a text file, the command's side of
  C1: the file's `files.info` was not read after it, no image was posted, and the reply was not first asked for without
  `--thread`. Those two deletes were also C3's case: the session's channel is a private one the app is in, as a listing of
  the workspace's channels showed the next day, so a private channel's share was read in the shape the delete assumes (the
  file's `files.info` was not read by hand). Seen on 2026-11-28 on the same candidate, the direct-message half of C4, by the
  maintainer and that session: the session posted one small text file in its channel on the maintainer's word, he shared the
  file into a direct message the app is not in and asked the session to delete its post, and the command answered
  `deleted <ts>` and `file <id> deleted` in three seconds, with no file kept as shared elsewhere; he then reported the file
  gone from the direct message too. So the app is not told of a share into a conversation it is not in, and such a file goes
  with the post, as the manual and the session skill already said from reading; the maintainer decided that day to accept
  that limit as stated and to keep the delete of files. Seen the same day by that session in its channel, on the
  maintainer's word for the checks: C5's first half (a message the maintainer had typed in Slack, which he asked the session
  to try to delete, answered `refused not_own_message` in one second and stayed); the first half of C2 (a reply that shared a
  file, asked for without `--thread`, answered `gone` with the words that a reply was not looked for, and the thread's read
  still listed it with its file; asked for with `--thread` it answered `deleted <ts>` and `file <id> deleted`); C6 and C7 (a
  text post with one reply left under it answered `deleted <ts>` with no file line, asked again it answered `gone`, the reply
  stayed, and the channel's read showed one `not-shown` line for the thread until the reply was deleted too); and C1's
  image (a post of one PNG of 20 KB answered `deleted <ts>` and `file <id> deleted`, and `gone` when asked again). Not seen:
  C4's other half (a file also shared into a second channel the app is in is kept), C5's second half (a post a person made
  with a file from the Chat drawer) and its line in the daemon's log, a file's `files.info` read by hand after a delete, and
  several files in one message. Limits of the delete as built,
  from its review: (a) finishing a half-done delete rests on Slack still answering `file_deleted` for a file it deleted (measured
  the same day only); an answer of `file_not_found` there makes the post `unclear_file`, with the message left standing, and
  counting the `{id, mode: "tombstone"}` entry the daemon's own read already shows as deleted, with no call, would remove that
  dependence; (b) a person's or another app's file inside the app's own message is kept and the message is deleted, so that
  file is left shared nowhere (the product makes no such message today); (c) a reply asked for by its time alone, with no
  `--thread`, is not looked for and answers `gone` with exit 0, where the older command deleted a reply by its time, so an
  older habit can report a standing reply as already gone (the words and the skill say to add `--thread`). Close this item
  when C1 to C7 have been seen.
- **CHAT-DELETED-POSTS-LEFT-FILES** [session] Earlier deletes of a session's posts, made with the command that deleted the message
  alone (on a live hub on 2026-11-25 and 2026-11-26), left the files those posts shared in Slack, alive and shared nowhere: a
  message deleted alone leaves its file unshared and nothing then names it, as the 2026-11-26 measurement showed. The new delete
  cannot find them: no message names them, and `files.info` of one shows no channel and no share, so it cannot be told which
  project's post it was. Nothing in the product records them. Slack's `files.list` filtered by the bot's user might list them, but
  that is unmeasured (only a per-channel list was seen, and it no longer finds such a file), and the app is one person's app across
  all their projects, so a sweep would cross projects and exceed one session's authority. Left as they are for now (the maintainer has been told and may decide otherwise); the other option
  is a one-off removal, from a session's untracked dev folder, of the ids that session still has in its own transcript, each read
  by `files.info` first as the app's and shared nowhere. Posts still standing, such as a session's earlier picture and page posts,
  are not affected: the new command deletes them with their files.
- **CHAT-MENTION-NO-AUTOCOMPLETE** [feature] Seen in use by a person on the 0.7.3 candidate, 2026-11-20 (the maintainer reported of a mention in a chat post that it works and is good enough for now, but that the user has to remember the exact spelling and name used, with no autocomplete): the Chat drawer's draft offers no names while a person types after `@`, so a mention needs the member's name as Slack has it, and a misspelled one goes out as plain text and is told back as unlinked only after the post. Wanted: the workspace's members offered as the name is typed, from the names the daemon already resolves a post against. Unbuilt, and not in 0.7.3 on his word that the mention is good enough for now; it needs his go-ahead.
- **CHAT-MAY-EXIST-NAMES-NO-MENTIONS** [note] A post whose answer was lost (`chat.post` or `chat.post_file` answered `unknown`, "may exist") tells the poster no `mentioned` or `unlinked` names, though the daemon knows what it sent: the reply is wire's unit variant `Unknown` (`#[serde(other)]`, which carries no field). From the mentions landing's review, reading code; never seen. A person is sent to the channel, where the drawer shows the posted message with its mentions by name. The fix named: a new reply variant (for example `unknown_told`) carrying the optional, lenient `mentioned` and `unlinked`, which older readers already take as `unknown` through `#[serde(other)]` (an older `sot-fe` exits 3 on it); the daemon sends it for an `Unknown` outcome with names to tell, and fe-net's reply mapping, the owner's `PostReply` and `PostShown`, the status words and `sot-fe`'s case print the may-exist words and then the report, for a text and a file post: measured at about 35 product lines with its pairing test, over the 30 its landing allowed, so it is its own change.
- **CHAT-MEMBER-WALK-NEVER-COMPLETES** [note] A post's member list walk (`Api::roster`, `rust/chat/src/api.rs`) runs inside the post's 10 s names deadline and is dropped with it, so in a workspace whose ten `users.list` pages take more than 10 s no walk ever completes: every post that names someone waits 10 s, goes out with its names as text (`the member list could not be read` on the status line and in `sot-fe chat post`'s output), and spends up to ten tier-2 reads, a rate limit among which pauses every read of the workspace. From the review of the mentions landing, reading code; never seen. The fix decided: the walk runs to its end as its own task and fills the cache while the post waits for it at most the names deadline; it needs `Api` held in an `Arc` by the task and a rule that the task ends with its workspace's service, so it is its own change.
- **CHAT-STATUS-NAMES-NO-WORKSPACE** [note] `chat.status` names channels and no workspace, so a connection watching in
  two workspaces is told only by its own workspace's owner, and when one workspace stops it resyncs the channels of that
  workspace alone; a window watches one channel at a time, so it is never misled. From the multi-workspace plan's
  review, reading code; never seen.
- **CHAT-ROLLBACK-SEVERAL-WORKSPACES** [note] A daemon from before several workspaces reads `chat-secrets.toml` alone and
  refuses a `chat.toml` whose mapping names another workspace (`SecondWorkspace`), so a hub rolled back with several
  workspaces mapped has its chat off, with that line in its log, until the newer daemon returns; nothing is lost, and
  while one workspace is connected every file the daemon writes is one an older daemon loads. From the plan's review,
  reading code; never seen.
- **CHAT-OLDER-WINDOW-ONE-WORKSPACE** [note] A window that does not name a workspace (a window older than the one that
  lists them, `chat.workspaces`) lists channels and pairs in the workspace `chat.toml` names alone; after connecting a
  second workspace, its connected screen's Enter opens the first workspace's list. From the plan's review, reading code;
  never seen.
- **CHAT-CONNECT-ANSWERS-CONNECTED-WHATEVER-THE-RELOAD-DID** [note] `chat.connect` replies `{workspace}` once the tokens are
  saved and the reload's wait ended, and logs and discards the reload's status (`rust/backend/src/chat/setup.rs`), so a
  person who pastes another Slack app's token (or one Slack then refuses) sees the Connected screen, and the chat ends
  `wrong_app` or `tokens_refused` within moments after it. Since chat guarantee 34 a set of tokens Slack tells to be two
  apps' is refused at the connect and never reaches the reload; what stays is a set whose apps Slack did not tell and a
  token Slack refuses only after the connect. The reply is blind by design (`a_connect_whose_start_fails_is_saved_and_resolve_says_start_failed`);
  the window resolves the row again after a reply and again on a stopped status, which brings the Connect step, but the
  Connected screen has been shown first. From a review, reading code; never seen.
- **CHAT-START-REFUSAL-IS-START-FAILED** [note] A bot token Slack refuses at the daemon's start is `ServiceError::Api(Slack(_))`,
  whose code is `slack`, so the chat is `Failed("slack")` and `chat.resolve` says `start_failed` (the generic first
  screen), while the same refusal while running ends the service `bot_token_refused` and says `tokens_refused` (the
  refused screen); the wire's comment on `tokens_refused` ("by the load or by Slack") is true only of the second. From a
  review, reading code; never seen.
- **CHAT-DELIVERY-STALL-UNTOLD** [note] A stalled delivery shows only in the daemon log while `chat.resolve` says
  `delivers: true`: a channel whose state file cannot be read (it stays off), a start read of the inboxes that fails on
  every try (an inbox that is a directory), an `ambiguous_row` or `no_row` that refuses every filing, a chat held by
  another computer's daemon (status `Starting`) (`rust/backend/src/chat/watch.rs`, `chat.rs`). Fix: say it in the reply
  or the status. Found by reading code; never seen.
- **CHAT-PUBLISH-SKIPS-A-RESTART** [note] The daemon's chat owner task (`Own::sync`, `rust/backend/src/chat/watch.rs`)
  can take a new socket gap inside one channel's begin and then begin a later channel that has just left complete, in
  the same pass; `publish` then sees that channel pending, not needed, and sends no `chat.status`, so a window holding it
  complete is never told, and the daemon's new snapshot absorbs the gap's changes as its base. It needs two watched
  channels and a kick at the gap. Fix: `publish` also tells every channel that left complete since the last publish.
  Found reading code; never seen.
- **CHAT-TWO-READS-DISAGREE** [note] After a `complete` watch reply the window reads its own snapshot from Slack
  (`chat.history`), apart from the daemon's snapshot, so deletions between the two reads leave records in the window's
  page below the daemon's own set, held and never updated (the window owner's Limits, `rust/frontend/src/ui/CLAUDE.md`),
  and a read queued during the next connection's hello can answer an equal read on it. The shape that removes the class:
  the `complete` reply carries the daemon's latest page from its model, which deletes the window's overlay, stale flag,
  read and its matching, and the second Slack read per recovery. A wire and daemon change, for the maintainer's word.
  Found reading code; never seen.
- **CHAT-AFTER-HELLO-WAITS-CONNECTED** [note] The test rigs' `after_hello` waits for the socket's `connected`, which
  `rust/chat/src/socket.rs` sets one lock before it latches the hello's gap, so a test that watches right after it can
  begin before the gap and be left needing a snapshot. Every caller of `after_hello` shares the window. Fix: wait for
  the gap itself. Found by a review reading code; never seen in a run.
- **CHAT-FLOOD-CAP-UNDER-LOAD** [note] `socket_tests.rs`'s
  `a_write_that_cannot_finish_retires_the_socket_within_the_write_bound` fails on a Linux host under CPU load, in two ways.
  Under 64 busy loops its flood reached its frame and byte caps without one write stalling ("the flood never stalled a write
  within its caps"), and later runs passed. Pinned to one core beside eight busy loops it fails every run, at the base and the
  head, with "a stalled write held the socket ... never dropped". Both are plain panics, so the pause check does not cover
  them; whether the second is the fixture's or the product's write bound is unknown.
- **CHAT-SECOND-ASK-UNPINNED** [note] `chat_tests.rs`'s `a_stop_that_does_not_finish_is_reported_incomplete_and_final` claims
  "a second ask neither stops again nor reads as retired", but it reads the listener's stop count before a stop spawned by
  the second ask would be polled, so a product that stops again passes. Pin it by an order (the hold tool), not a sleep.
- **CHAT-TRANSIENT-WAITS** [note] Five chat tests wait with `eventually` for a state another task holds only for a bound
  and then leaves, so a test not polled for that long misses it and fails: `service_tests.rs`'
  `stop_is_bounded_final_and_repeatable_and_the_lock_waits_for_the_listener` and
  `a_second_concurrent_stop_returns_at_once_and_the_status_reaches_stopped` (`Stopping`, about 2 s and 1 s), and
  `socket_tests.rs`' `a_gap_opened_by_an_outage_survives_a_reconciliation_made_during_it`,
  `a_reconciliation_begun_before_a_hello_is_refused_by_it` (the refused reopen, until the connect after a 400 ms pause) and
  `stop_during_the_reconnect_pause_does_not_wait_for_it` (no socket open, for a 5 s pause). Not seen failing. Pin each by
  an order (the hold tool), not a window.
- **CHAT-GAP-CLOSING-UNTOLD** [note] The daemon tells a window of a socket gap only in a `chat.status` that lists channels
  owing a snapshot (`publish`, `rust/backend/src/chat/watch.rs`, which sends nothing when that set is unchanged or
  empty), and sends nothing when the gap closes, so no window can show the Slack link's state. Found reading code; never
  seen.
- **CHAT-DELETED-NOT-ALWAYS-DELETED** [note] The daemon's `chat.changed` `deleted` list is a before-and-after comparison
  of its model, not Slack's delete events (`rust/backend/src/chat/watch.rs`): when a snapshot is not installed it names
  every snapshot record its model lacks, and a trim handled with a delete can name the trimmed record. Since the window
  keeps a delete as `(message deleted)`, such a message, which still exists, shows as deleted until the next snapshot.
  Needs a rare race. Found by B5j's reviews, reading code; never seen.
- **CHAT-EMPTY-PAGE-NO-CURSOR** [note] The daemon drops joins, topic changes and other non-messages from a history
  page, so a run of 20 of them reads as an empty page that still says older history exists. The window then has no
  timestamp to page below and stops paging with `older messages could not be read`
  (`rust/frontend/src/ui/drawer/chat/owner.rs`). Paging past it needs the daemon to report the oldest timestamp it
  read (a field in wire's `ChatHistoryRes`). Found by B5n's review, reading code; never seen.
- **CHAT-MARK-SCROLL-SAME-FRAME** [note] Keys pressed before one frame apply the scroll first and the mark keys
  after, so PageUp then ArrowUp within one frame shows the mark where it was, one message older, and the view returns
  to it rather than staying where the page left it (`rust/frontend/src/ui/drawer/chat/view.rs`, `ChatView::layout`).
  Folding scroll and mark keys from one ordered list would fix it. Found by B5o's second review, reading code and a
  probe; never seen.
- **CHAT-MARK-ZERO-BODY** [note] With a body of zero height a mark key sets a mark while no record is placed, so
  "always in view" does not hold there (`ChatView::layout`). The compose rows likely leave at least one body row, so
  this is probably unreachable. Found by B5o's first review, by a probe; never seen.
- **CHAT-RERESOLVE-KEEPS-ANCHOR** [note] `ChatView::reset` runs only on a row change, so a row that resolves again
  to another channel keeps its position and mark by time against the other channel's records, which then pass on by
  the rule for a record no longer held (`rust/frontend/src/ui/drawer/chat/drawer.rs`, `ChatDrawer::tick`). It predates
  B5o for the position. Found by B5o's first review, reading code; never seen.
- **CHAT-WITNESS-KEYS-COPIED** [note] The native witness's keys go through `witness_key`, which copies the Chat branch
  of `drawer_pane_key`, `chat_key` and the Alt+Up branch of `scroll_line_chords`, because a winit `KeyEvent` cannot be
  built outside the event loop; breaking any of the three leaves the witness green
  (`rust/frontend/src/ui/drawer/chat/native_fixture_tests.rs`). A key press that carries its data instead of a
  `KeyEvent`, as the reply bar's key does, would let the witness call them. Found by B5r's review; never seen.
- **CHAT-THREAD-REREAD-CLEARS** [note] A thread read again (after the link returns, and after the person's own post
  in the open thread) clears its replies and shows the parent alone until the first page returns, so a
  reader inside the thread loses their place (`rust/frontend/src/ui/drawer/chat/thread.rs`). Merging the new walk into
  the held replies by time, and dropping the ones it did not return at its end, would keep them. A limit taken in
  B5p; never seen.
- **CHAT-THREAD-RETRY-WHILE-DOWN** [note] A refused thread read is asked again at its pace even while its link is
  down, so one read goes to a closed connection before the walk restarts at `Connected`; and a refusal for good
  (`stale_row`, `unmapped`) is asked again every 5 seconds where the channel's owner waits for a row or link change.
  Both are the hub's own refusals and cost no Slack read (`rust/frontend/src/ui/drawer/chat/thread.rs`). Found by B5p's
  stack review, reading code and a probe; never seen.
- **CHAT-START-FAILURE-FINAL** [note] A workspace's chat start that fails for a passing cause (no network at the daemon's
  start, Slack down) stays failed until a reload (any `chat.connect` or `chat.pair` that changes the file starts
  again every workspace that is not running) or a daemon restart: only a start refused `held` is tried again (`Chat::launch`, `rust/backend/src/chat.rs`).
  Each workspace fails alone; the others run. `chat.resolve` answers `unconfigured` (`start_failed`) for it, so a
  window can offer Connect Slack, which reloads. The fix if it is seen: a daemon retry of such a start on a pace. From
  reading code; never seen.
- **CHAT-PERSON-POST-NOT-ANSWERED** [person] A post from the Chat drawer reached Slack as the app's own message: a
  `chat.postMessage` made with the bot token under the custom author `<name> (person via Ship of Tools)` (`Api::post`,
  `rust/chat/src/api.rs`). Another responder in the channel, which skips every message with a `bot_id`, never answered it
  (seen by the maintainer, 2026-11-16, who had meant a post from the drawer as himself to be answered by the bot). Fixed in the
  tree, not yet checked in use: a person's post now goes out with the person's own Slack user token, carrying only the
  channel, the text and the thread; a hub with no such token, or whose token Slack refused, posts nothing for the person and
  the window's Connect step asks for a connect; a row's post stays the app's. What remains unmeasured is the premise the goal
  rests on: that Slack's message for a post made with a user token has no `bot_id` and no `subtype` (`rust/chat/CLAUDE.md`
  guarantee 2; every test reads the post back in the shape that premise assumes). Check at a person's first post on a release
  candidate, with a control (a message typed in Slack's own app is answered); close this item then, and if the responder
  still does not answer, keep it open with that evidence.
- **CHAT-DRAWER-ORIGIN-LEGACY** [note] Nothing makes a `Drawer` post since a person's post went out with their own
  token. `normalize`'s reading of an own post's `person` metadata, username suffix and file-share label, `mail`'s `the
  chat drawer` role and the window's `DRAWER` badge serve only posts made before. Deleting them changes the wire
  (`Origin::Drawer`, which an older reader takes as `other`), and older drawer posts would then read as the app's `Bot`
  and not as mail. From reading code.
- **CHAT-CONNECT-MAKES-A-NEW-APP** [person] For a workspace already connected whose secrets held no user token, the
  Connect step's post-as-you screen (`connect.rs`) said to click `Ship of Tools (<login>)` in the person's list of Slack
  apps and, if it was not there, to make the app again; it never named the app connected now, so a person whose connected
  app had another name made a new one, which was in no private channel (seen in use by the maintainer on v0.7.1-rc.13,
  2026-11-17: the project's private channel went unread and he chose another), though adding the user scopes to the
  connected app and installing it again keeps every channel it is in. Built, not yet checked in use: the service keeps the
  bot's app from `bots.info` at the start (`Service::app`), `chat.workspaces` carries its id and its bot's name
  (`app_id`, `app_name`), and the post-as-you screen says first to keep that app, with the name Slack calls it, and
  Enter opens its own page (`https://api.slack.com/apps/<app_id>/oauth`); before the hub's answer, and from a hub that
  gives none, Enter opens the list of apps and the screen says to look there for the Slack app connected before,
  whatever its name, and to make a new one only if there is none, since a new app is in none of the private channels. Also
  built, not yet checked in use (the design's second form): a connect that does not say `replace_app` writes only when
  no chat of its workspace runs or starts, or the running app is told and is the tokens' app; any other writes nothing,
  restarts nothing and is refused `other_app`, decided under the setup lock with a start waited for first and a running
  chat whose start could not tell its app asked for it once there, the answer kept (`rust/chat/CLAUDE.md` guarantee 31;
  before that ask, such a chat left every connect asked about for its whole life, with a screen that said to ask Slack
  again: from a review's probe, never seen by a person). The tokens' app is told by two answers on every connect, `bots.info` under the
  bot token and the first frame of one probe socket opened with the App-Level Token, closed again before anything is
  written; told to be two apps, the set is refused `mixed_apps`, with `replace_app` too and on a first connect
  (guarantee 34), so the daemon writes no set that would stop the chat `wrong_app` for every project of the workspace,
  by whatever keys it was pasted (from reviews' probes, never seen by a person: the new app's App-Level Token, still
  on the clipboard, pasted beside the connected app's two codes). The window's Connect step asks on one screen,
  `a different Slack app`: told to be another app's, Enter keeps the app connected now (its page opens, the pasted codes
  are dropped) and Right connects the pasted codes anyway (`replace_app`); not told, Enter asks Slack again with the
  same codes and Right connects them anyway. A mixed set returns to step 3 with the wire's words, the App-Level Token
  dropped and the other two kept. Not asked about: a chat that is not running or ended on its own. Written though Slack
  did not tell their apps: tokens on the person's Right, and tokens of a first connect (the listener's `wrong_app` is
  then the backstop); the user token's app is told by nothing. An older window cannot replace a running app
  at all (it reads the refusal as an unknown outcome and says Slack may be connected, which is not so). Open: five premises are unmeasured:
  that Slack's `hello` names the socket's app (`connection_info.app_id`), that an envelope a probe socket left
  unacknowledged is sent again to the app's other connection,
  that `bots.info`'s `bot.name` is the name Slack calls the app, that the `/oauth` address opens the app's page, and that
  `bots.info` under a new app's bot token names that app. Check them at a person's first use of either screen; close this
  item when a person keeps the connected app through one.
- **CHAT-STATUS-READS-STOPPING-AFTER-AN-END** [note] From a review, not seen in use: after a service ends on its own, `Chat::status()` reads `Stopping` until the stop it began returns, so two readers depend on timing: the owner waits a bounded time for `Off(Failed(code))` before it tells its watchers (CHAT-WATCHERS-TOLD-BEFORE-THE-CHAT-IS-OFF), and a watch refused by `Hub::ensure_owner` can make a window resolve the row while the chat still reads `Stopping`. Letting the status read `Failed(code)` from `service_ended` on, whatever the stop still does, would close both and delete the owner's wait.
- **CHAT-MAIL-AFTER-ZERO-REFUSED** [note] From reading the code after CHAT-READ-REFUSED-AT-ZERO-OLDEST, not seen in use: a
  delivering channel's floor is the later of its mapping's own `mail_after` and the hub's (a delivering file refuses a mapping
  with none of its own), so only a channel whose floor comes out `0.000000` has delivery's passes scan history from that bound,
  which `ScanQuery::new` now refuses unsent (and Slack refused before as `invalid_ts_oldest`): such a channel gets no pass,
  before and after that change. A hub value of zero changes nothing while the mappings carry real times. A live post is still
  filed. Not changed: the configuration accepts the value; a floor of `1.000000` or later reads.
- **CHAT-READ-LOG-WHY-DIFFERS-FROM-REFUSAL** [note] From a review, not seen in use: the refused read's log line
  (`log_read_refused`, `rust/backend/src/chat/ops.rs`) maps an error to its `why` a second time, and less precisely than the
  crate's own refusal words (`refusal` in `rust/chat/src/api.rs`): an HTTP status refusal is logged as `status` where the
  crate says `http_<code>` (a 500 reads `http_500`), and a network failure as `http` where the crate says `timeout`,
  `connect` or `tls`. The line still tells a refusal by Slack, a rate limit and a network failure apart. The fix: one public
  `ApiError::why()` in `sot-chat`, used by both, and the match in `ops.rs` deleted.
- **CHAT-OWNER-MARK-NOT-SEEN-LIVE** [note] Built on 2026-11-24 at the maintainer's ask that a session can tell a channel post
  by the owner of its sessions from any other member's: channel mail whose author's Slack id is the id the start's
  `auth.test` named under the held user token reads `[chat] From your user's Slack account ...` (`rust/chat/CLAUDE.md`,
  guarantees 12 and 24). Not seen live: no hub has filed marked mail, so that Slack's `auth.test` under a real user token
  names the account's `user_id` and that the same id is a post's `user` is measured only against the fake. Check at a
  person's first post from Slack on a delivering hub; close this item when the mail reads marked there and a member's
  post beside it does not. The limits are the contract's, guarantee 24. Seen on 2026-11-24 on a hub running the first
  candidate that carries it: a post in a thread by the account whose user token the hub holds was filed with the marked
  first line. Not seen yet: another member's post on that candidate, filed without the mark.
- **CHAT-RETIREMENT-TEST-BOUND-UNDER-LOAD** [note] A red in a whole local gate, 2026-12-17, on a shared Linux server
  whose load peaked at 78 from other jobs: `retirement_stops_every_workspace_within_its_bound` (`chat_tests.rs`)
  failed alone among 108 jobs, the retirement reported incomplete after its 1 s bound. The test lets each of two stops
  go 0.6 of the bound after that stop began, so both stops must begin within 0.4 s of the retirement's start, which a
  loaded computer does not promise. The gate's second run on the same commit passed at a peak load of 44, and the
  hosted run of that commit passed. No product fault is shown by it. No fix is decided; one with no share of a
  wall-clock bound holds both stops on a gate the test opens and asserts that both began before either was let go.

## shared

- **SHARED-ANSWERED-CHANGE-ABSENT-UNTIL-THE-NEXT-READ** [session] Between the server's answer to a person's change and
  the next read's answer, the hub's copy holds that change nowhere: `Store::answered` (`rust/shared/src/store.rs`)
  removes the change from the queue and moves the revision, and the values it set reach the records only when
  `apply_read` applies a later answer. A read in between shows the old value at a newer revision: the page can show
  the old value once, a second edit of the same field made then conflicts with the person's own value, and a
  session's `sot-fe shared read` straight after its `change` can miss the change. Reported on 2026-12-17 by a session
  that uses the shared workspace, which saw it in 1 of 600 rounds of a change and a read on a loaded computer; it is
  in 0.7.7-rc.2. The rule a fix keeps: every answer at or past the revision at which a change was answered holds that
  change, in the records or still waiting. No fix is built.

## records

- **MANUAL-WINDOWS-WHO-STAGES** [note] From reading code while planning the update's mark, 2026-11-22; not checked on a Windows computer: the manual's updating page (`docs/src/guide/updating.md`) says that on Windows the frontend stages the update and `launch-sot.ps1` applies it, while the window's own check (`rust/frontend/src/selfupdate.rs`, `guard`) leaves updates to the backend wherever the install records a daemon. Which of the two is true of a Windows install today decides the sentence, and whose mark such a computer's window shows (its daemon's, or its own check's).
- **FOUR-NUMBERS-TWICE-NAMES** [note] `scripts/four-numbers.jl` should list the twice pairs a pass adds, by name, at each
  landing, as it lists removed tests (23 of one pass's 25 added twice names were door wrappers and generic names).
- **FOUR-NUMBERS-REMOVED-TESTS** [note] `scripts/four-numbers.jl` lists the tests a pass removed, by name, and the report
  pairs each with the guarantee test covering it or the code deleted with it (about an hour; a short agent at a boundary,
  never beside another agent).
- **DOCS-VERSION-PICKER** [note] The `gh-pages` branch's `versions.js` still lists every old version folder (v0.3.0 to
  v0.6.2, the v0.6.0 rc folders included) and sets `DOCUMENTER_NEWEST` to 0.6.2, so the picker offers old manuals beside
  stable and dev. Main now delegates version generation to DocumenterVitepress; the deployed site must be inspected.
- **DOCS-ENV-REFERENCE** [feature] An environment-variable and command reference page.
- **DOCS-ROADMAP** [feature] A real roadmap page (the old one is retitled as the historical Phase 1 plan with a
  status table).
- **DOCS-GENERATED-TABLES** [feature] Generated reference tables (keybindings, config, ops) so they cannot drift.
- **DOCS-STALE-CHECK** [feature] A lane check that flags manual pages a merge makes stale.
- **PLATFORM-FACTS** [note] Four facts are in no folder page (an MSYS exec's dead Windows parent, the prompt glyph on
  Windows, antivirus holding a fresh file, the background service); each goes into its owner folder's `CLAUDE.md`.
- **PROCESS-NAMES-IN-REPO** [note] About 160 lines of the tree's comments and docs name the lab's working roles and
  sessions; the public-repo rule wants no process or people in repo text. A records-only sweep stating each rule plainly.
- **DANGLING-POINTERS** [note] Nineteen code comments cite an `isolation-plan.md` and one a "supervisor-epoch design
  section 7", neither in the repo; also bare dated citations of a decision and "this sprint" with no referent, "round-2 item N"
  markers in `topology/status.rs` and `dial.rs`, `output_end.rs` citations of a decision, ADR history naming a source by
  a session name, and a tool name in `.gitignore`. Also code comments that cite "queue item 21" (`rust/backend/src/server/listen.rs`, `listen_tests.rs` twice,
  `rust/backend/tests/live_socket.rs`) and "queue item 58" (`rust/backend/tests/capsule_workspaces/work_state.rs`), a
  list that is not in the tree; cite `docs/defects.md` ids or state the rule. Each cites a document in the repo or states its rule plainly.
- **CORE-UNWIRED-TYPES** [note] `core/` has five unwired types and three unused imports.

- **UNMERGED-BRANCH-IDEAS** [note] Work on branches that never merged, kept as ideas by owning subsystem; none is a
  lane. Messaging: an unreadable registry reads nothing; a retired process named by pid and start; every shell client
  names a refused hello; protocol wording for the single writer; a Rust `comm_send` test from an old patch. Server and
  fe-net: a second account refused without the kick; a Windows owner lookup and page-port scope text; downloads written
  through `write_frame_to`; one error frame per failed `repl.eval`; a lane handshake seam in test builds only.
  Lifecycle: children ended at shutdown with a suite that was red at the stop; a quit bounded on the OS clock (check
  against the window's three-second teardown). Rows and agents: a row restarting in place on its own account;
  `SOTD_BIN` trial edits. Sidecars: signal a kernel's group once and close queued submissions. Distribution: a done-test
  probe; installer hooks (superseded, check); stop commands that match only what they stop.

## Closed

- **INBOX-READ-SKIPPED-A-VANISHED-INBOX** (messaging) [note] Closed on 2026-12-18 by the landing that fixes it, a red in a hosted run (a Windows runner) with no use behind it: `an_unreadable_inbox_at_start_files_nothing_until_it_reads` found post 1 filed again, the second such red after CHAT-MAIL-TEST-INBOX-SWAP-GAP, whose fix changed the test only. `mail::inbox::lines_from` listed `inbox/` and then skipped a listed file that was not found at its read, so a listing taken while the inbox holding a post's filing was absent, followed by the read of another listed inbox that had been removed since, succeeded without that record and the first pass filed the post again. Now any read error of a listed inbox, absence included, fails the whole read, as the contract's own reason (a skipped inbox could let a line be filed twice) required; only an absent `inbox/` folder reads as empty, and the chat's start read, its one caller, tries again on its backoff (one warning a try, the wait doubling to its maximum). Test: `an_inbox_listed_and_gone_at_its_read_fails_the_whole_read` holds the read at a marked line (`comm.inbox.lines_from.read`) while the listed inbox is removed.
- **RESOURCE-LOOKUP-FOLLOWED-THE-RELEASE-JUNCTION** (platform) [session] Closed on 2026-12-18 by the landing that fixes it. A session operating the product on a Windows 11 computer whose daemon was started over ssh saw a session's Julia REPL never start: `repl_died ... repl project missing at` the release builder's source folder. `resource_dir` tested `repo\current\<rel>` through the junction, which a process under sshd may not traverse (error 448, redirection trust), found nothing, and fell back to the compile-time path of the build machine. An installed binary (a `repo/current` link or `repo/versions` beside its `bin`) now answers `repo/current/<rel>` when that exists and otherwise the path under the link's target, read with `paths::current_release`; it never answers with the compile-time path, and the callers' missing-resource errors (REPL, kernel, Pluto, MathJax, the manual folder's log line) name the install path with the OS's reason; the legacy `julia/current` is no longer read; the installer's check of the link and the updater's read of the live checkout use the same reader. Limits: the test that enforces redirection trust in a child process is ignored and has not run anywhere (a hosted runner's account is an administrator, so its junctions are trusted; run it by hand under a non-administrator account); the native check over ssh on a Windows computer found that session did not enforce redirection trust, and no Windows test binary could be built there. Not changed: the scripts that start the daemon and the launcher (`launch-sot.ps1`, `sot-install-layout.ps1`, `sot-daemon.sh`, `install-shortcut.ps1`) and the installer's shortcut step (`install/windows.rs`, which reads `repo\current\scripts\install-shortcut.ps1` through the junction on purpose) address files through `repo\current` and `repo/current`.
- **PANE-PAGE-ESCAPE-DID-NOT-UNDO-THE-PANE** (fe-ui) [person] Closed on 2026-12-17 by the landing that fixes it. The maintainer reported on 2026-12-17, using 0.7.7-rc.2, that with the example page `examples/preview/sample.html` shown in the preview pane and the pane filling the window, Escape did not undo it: Escape typed in a page was the page's, and `pane.restore` (Restore scope) and `view.return_nav` (Reading scope) were not among the keys a page's view takes. The view of the preview pane's page now takes bare Escape (`sot_webview::ChordKey::Escape`, read by `from_virtual_key` as virtual key 0x1B, which WebView2 treats as an accelerator key, and by `from_gdk_key` as GDK's Escape), `Context::allows` admits Restore and Reading scope under a page, and the window runs it as typed in the preview pane: it undoes the maximized pane, then the wide preview, one layer at a time, and with nothing to undo moves the focus to the navigation tree. The home page's view is built with the chords of `home.toggle` alone and keeps Escape. Tests: `a_web_page_pane_allows_only_the_window_keys`, `the_preview_pages_view_takes_escape_and_the_home_pages_does_not`, `every_default_window_chord_maps_to_a_view_chord`, `the_home_chord_converts_on_every_os`, `virtual_keys_convert_to_chords`, `gdk_keys_convert_to_chords`, the State fixture `an_escape_from_the_page_undoes_the_maximized_pane_then_the_wide_preview`, and under a virtual display `helper_passes_every_window_chord` (Escape in its table); on Windows `windows_view_passes_every_window_chord`, which has not run. Limits: a page never sees Escape while it is in the preview pane (a page that uses it to leave a full-screen video loses that); Escape from a page is held to its first press like the other chords. Used by no person.
- **PANE-PAGE-WINDOW-KEYS-NOT-PASSED-ON** (fe-ui) [session] Closed on 2026-12-17 by the landing that fixes it. A page shown in the preview took only the chord of `home.toggle` from its view, so the drawers, the focus moves, F1, F5, F11, the text size and quit did nothing from inside it, and a click into the page on Linux left the X focus with the window, so a field in the page could not be typed in. The view now takes every key the key table lets run in a page's pane (the actions `Context::allows` admits there, which are the Global and Quit scopes), each told to the window, which runs it as if typed in the preview pane; the helper gives the page the keyboard at a press in it, and the window gives the keys to the page while the preview pane is focused and takes them back at a press on the window. A chord names a symbol by its unshifted key with Shift held (`Ctrl+?` is `/` with Shift), on both engines. Tests: `every_default_window_chord_maps_to_a_view_chord`, `a_page_chord_resolves_to_the_action_it_came_from`, `a_web_page_pane_allows_only_the_window_keys`, `a_symbol_is_its_unshifted_key_with_shift_on_both_engines`, the State fixtures `a_window_chord_from_the_page_runs_its_action`, `focus_onto_a_page_pane_gives_the_page_the_keys` and `a_click_on_the_window_takes_the_keys_back`, and under a virtual display `helper_passes_every_window_chord` and `a_click_into_the_page_gives_it_the_keys`; on Windows `windows_view_passes_every_window_chord`, which has not run. Limits: Escape inside a page was the page's, which PANE-PAGE-ESCAPE-DID-NOT-UNDO-THE-PANE closes; the symbol keys are those of the US layout on Windows (`from_virtual_key`), so another layout tells other chords; a click into the page on Windows is not measured; a page that holds the keys by a click is not known to the window until a press on the window or until a key of the page's own that moves the focus; the workspace-scope keys and `o` do not pass from a page; symbols are the US layout's on both systems. Used by no person.
- **PEER-OWNER-FLOOD-TEST-COUNTED-A-ROW-TWICE** (platform) [session] Closed on 2026-12-17 by the landing that fixes it, a red in a local gate (the `sot_platform` unit tests among 20 jobs at once) seen by a session, no use behind it: `identity::peer_owner::tests::a_flood_waits_in_the_backlog_not_in_open_streams` failed with 9 accepted streams for 64 clients and 8 lookups. The server is not at fault: it takes a lookup's turn before each accept, so it holds at most 8. The test counted the rows of `/proc/net/tcp` on its port, ESTABLISHED with an inode, and the kernel serves that table in pages and resumes each by position, so a read made while other sockets come and go can list a row twice. Measured on Linux with a probe that holds 8 accepted streams and 56 more in the backlog while four threads open and close other loopback connections: in two runs, 110 reads of 3,000 and 15 of 4,000 listed a row twice (one read counted 651 rows), no read listed more than 8 distinct inodes, and none missed one of the 8. Under the same churn the test as it was failed 7 times in 700 runs, each with 9 accepted streams; it is not reproduced on demand (a later 300 runs had none). The test now counts distinct inodes. The product's own owner lookup reads the same table for one row and is not misled by a row listed twice; a read that misses a row would refuse the connection, which no read in the probe did, and which is not ruled out.
- **UPDATE-STATE-TEST-REOPENED-ITS-RELEASED-FIFO** (distribution) [session] Closed on 2026-12-17 by the landing that fixes it, a red in a hosted run (Ubuntu, run 50151917380, the `sotd-c+inst` shard) seen by a session reading it, no use behind it: `clients::tests::update_state_bound_tests::a_version_answer_never_waits_on_a_disk_that_hangs` panicked 13 s into the shard (the disk answers again and the state stays unread), and the shard then ran to its step's 5-minute bound with no further output, which read at first as a slow shard. The test stands for a disk that does not answer with a FIFO at the install record's path, and its `Release` ended the hung read by opening the FIFO for writing, closing it, and then removing it. The first reading ends at that close, and the reading owed behind it (a call whose caller stopped waiting leaves one owed, `Status::read_disk`, by design) opens the record again: when that open came between the close and the removal, it waited on a FIFO no process could open for writing any more, every answer after it stayed marked unread, and the runtime's drop after the panic waited for that blocking thread without end. `Release` now removes the FIFO's name while its writer is held and closes the writer last, so the owed reading, which begins only after that close, finds no file; nothing is added. Reproduced on Linux with a 200 ms pause between the close and the removal (temporary, not kept): 5 runs of 8 hung with the hosted message; with the change and a 200 ms pause at each of its steps, 10 runs of 10 passed. The product is as designed. No other test ends a hung FIFO read with a writer: the others check that a FIFO is refused.
- **COUNT-FIXTURE-READ-THE-STRIP-MID-EASE** (fe-ui) [session] Closed on 2026-12-17 by the landing that fixes it, a red in a hosted run (Ubuntu, run 50139796548, the State fixtures under a virtual display) seen by a session reading it, no use behind it, and green in other runs of the same code: `a_count_shows_on_the_strip_the_list_and_the_border_and_the_drawer_clears_it` said that a mention's badge is not filled, with the strip's pixels in the badge's cream going from 70 to 213, a rise of 143 where the check asks for more than one cell's area. The session strip's scroll eases toward its target on the wall clock (`StripMotion::step`, each frame by the time since the last), and a label that grows (a count appears) moves the target; the fixture read its baseline frame while the strip was still easing. The active session's name is drawn in that same cream, so the count of cream pixels in the strip depends on where the name's glyph edges fall: on the development computer the same state read 47 pixels mid-ease and 37 at rest. The fixture's read-back (`ink_in`, which every count fixture uses) now draws frames until two in a row leave the scroll where it was, then reads. That was not the hosted cause: with it, two hosted runs of the same code failed the same way, `(64, 0, 1) then (213, 217, 261)` (50155798612) and `(71, 0, 2) then (220, 193, 256)` (50159328601), a rise of 149 in the strip each time. The badge for one mention, ` @1`, fills two cells, and its two glyphs are drawn over the fill in dark ink, so the cream it adds is two cells less what the glyphs cover, which depends on the font: the hosted runner's covers about one cell (its active name also reads 64 to 71 cream pixels where the development computer's reads 37, and the list's and border's rises put its cell between 149 and 193 pixels). The check asked for a rise of more than one cell, which assumed the glyphs cover less than half the fill; it now asks for more than half a cell in each place, which a count with no fill does not reach (the name's glyph edges move the cream by about 10 pixels). Checked on the development computer: the fixture passes with the fill and fails with the strip's fill removed. Not reproduced red: the hosted runner's font is not on the development computer. The fixture `the_update_mark_is_drawn_for_this_computers_own_daemon` failed on the development computer beside it because a dirty working tree lengthens the version stamp; it is not this item's (UPDATE-MARK-FIXTURE-ASSUMED-THE-STAMP-LENGTH).
- **UPDATE-MARK-FIXTURE-ASSUMED-THE-STAMP-LENGTH** (fe-ui) [note] Closed on 2026-12-17 by the landing that fixes it, seen by a session running the State fixtures on a checkout with local edits (the review of the hosted-test fixes found it failing in all 8 of its runs), not seen in a hosted run, no use behind it: `the_update_mark_is_drawn_for_this_computers_own_daemon` failed with "a border without room drew ... fe 0.7.7-rc.2-dev+06d518d2f-dirty|·| be test" because the version stamp grows by `-dirty` on a tree with tracked edits, and the fixture's larger text (1.2 times) left the bottom border no room for even the short words, which the fixture had measured only for the clean stamp's length. Reproduced on Linux under a virtual display by changing one tracked file (an untracked file leaves the stamp alone). The fixture now takes as its larger text the first size, growing from the small one in steps of 0.05, at which the short words are drawn and the long ones are not, and checks that the long words are absent (its old check, no `applies`, held for the long words too). Passes on a clean tree and on one with local edits.
- **CHAT-TEST-ENDED-A-SERVICE-BEFORE-ITS-OWNER-TOOK-IT** (chat) [session] Closed on 2026-12-17 by the landing that fixes it, a red in a hosted run (macOS 27, run 50129305864, first attempt) seen by a session reading it, no use behind it: `chat_setup_tests::a_connect_is_asked_about_while_a_chat_runs_untold_and_never_once_it_has_ended` waited 30 s for the hold point `chat.owner.end` and saw no arrival, the second case the hold tool's message names (a sync wait on a current-thread runtime's thread) being no case here, since the test waits with `reached_async` on a multi-thread runtime. A reload (`Chat::reload_for`) answers when the new service runs and starts its owner on a task of its own (`start_owner`, `Chat::own`); the test made Slack refuse the bot token and so ended the service right after the reload, and when that came before the owner had taken the service's `Watches`, `Hub::ensure_owner` found the service ended, turned its workspace off and started no owner, so the hold point had nothing to reach. The product is as designed (an ended service gives no `Watches`, and the unit is turned off there); the test did not own the state it relied on. It now waits for the new service's owner (`Hub::running_in`) before ending the service. Reproduced on Linux by delaying the owner's start by 1.5 s (a temporary line, not kept): the test failed with the logged message after 30 s before the change and passed after it. The other tests that end a service (`chat_mail_tests`, `chat_watch_tests`) wait for the owner through `after_hello` or `hub.running()`.
- **ROW-CLOSE-LEFT-THE-STREAM-OPEN-AFTER-EOF** (capsule) [session] Closed on 2026-12-17 by the landing that fixes it, a red in a hosted run (macOS 27, run 50126899916) seen by a session reading it, no use behind it: `socket_unix::client::a_terminal_write_failure_latches_the_connection_closed` read end of stream after the row refused a first line that is no frame, then wrote 256 chunks of 64 KiB and every write returned Ok where the test expects one to fail. The row ends a refused connection by shutting the stream down (`shutdown(Both)`), which the client reads as end of stream, and closes its descriptors only when the connection thread returns, a moment later. On macOS a stream that is shut down but still open takes a peer's writes with no error until its last descriptor closes (Linux answers such a write at once, measured; the log's 16 MiB of writes that all returned Ok fit the rule), and a write fails once the last descriptor has closed; `tests/macos_kernel_facts/shutdown.rs` checks both, and both held on the hosted macOS 26 and 27 runners in its first run (50169451829, 2026-12-17), so a client that writes in that moment sees every write succeed. Two changes: the row's reader half is now dropped before the connection's slot is released, so a slot back means the stream is closed on every side, and dropping the slot is the connection's one ending (it removes the run's clone of the stream, gives the slot back and tells the management), so every return of the connection ends it the same way, the failure ones included (a writer half that cannot be cloned, a writer thread that cannot start, the acceptor's reader thread that cannot start); no test reaches those returns, which need descriptors or threads to run out and have no seam, but they end by the drop the tests pin (`serve_io`, `src/row/server_tests.rs::a_connections_reader_is_closed_before_its_slot_returns`, red before on Linux: the reader was dropped after the count had gone to 0), and `a_connections_registry_clone_is_closed_before_its_slot_returns` pins the same for the run's own clone of the stream (the slot's drop removes the connection's entry outside the lock, so the test can read the count there), and the test waits for the row to release the connection (`open_connections()` at 0) between the end of stream and its writes. Not reproduced here: the macOS behavior is checked by a fact test that is written and has not yet run on macOS; the new unit test pins the order on every system.
- **WIN-CAPSULE-LISTING-CIM-BOUND** (platform) [session] Closed on 2026-12-17 by the landing that fixes it, a red in a hosted run (Windows) seen by a session reading it, no use behind it: `capsule_workspaces::platform::env_drop_leaves_no_capsule_of_its_own` failed in run 50139583780 because the integration tests' capsule listing (`rust/backend/tests/support/procs.rs`, `try_own_capsule_procs`) was a PowerShell child asking CIM for `Win32_Process`, and the child did not end within the isolated test's work deadline (a cold WMI service, the cause of WIN-CIM-LISTING-30S for another test). That fix moved one test's readers off PowerShell and WMI but left this listing, which `Env`'s `Drop` also calls to sweep a test's capsules. The listing is now read in the test's own process, through `sot_platform::host::process_table` (a Toolhelp snapshot, and each `sot-capsule.exe` candidate's executable path and command line from two opens (`image` and `details`)), which `sotd ancestors` and the agent-layer walk use for the same reads (`comm/registry/ancestors.rs` keeps only the command line's one-line encoding). No other Rust test or support file lists processes through PowerShell or WMI (the remaining PowerShell uses in Rust start a program as a test's payload, or read one account's SID); five script suites still do, so the class is not closed for them (SCRIPT-TESTS-LIST-PROCESSES-THROUGH-CIM); the installer's product listing is WIN-INSTALL-LISTS-WHOLE-PROCESS-TABLE. Not reproduced here: the failure needs a hosted Windows runner whose first CIM query is slow; the new reader's test (`process_table_tests.rs::the_table_reads_this_process_whole`) runs on Windows only and passed no run yet, the platform and backend crates were checked to compile for `x86_64-pc-windows-gnu` with all targets and clippy.
- **GRANT-RIGHTS-SHARE-THE-PREFIX-ORIGIN** (pages) [session] Closed on 2026-12-17 by the landing that fixes it. A review of the landing that gave the reply scope and the shared right to a grant's entry document alone measured that a plain page, which a sandboxed document can navigate or open and whose `location` and `referrer` the document reads, shared the prefix listener's one origin with the entry, so a post to the entry's path with a matching `Origin` answered scope `all` and shared `true`. The prefix server now holds a second listener: a grant with a reply scope or the shared right is found on it and on no other, a grant with neither on the plain listener alone, and an embed on either (`Grant::serves_on`); a grant asked for on the other listener is a 404 at the nonce lookup. Two ports are two origins, and every URL stays a literal `127.0.0.1` address, so nothing is resolved and another account cannot answer a page's address, which a name such as `localhost` (the daemon binds `127.0.0.1` alone) would let it do by binding `[::1]`. A review of that landing found that the verb check admitted a post whose `Origin` was `http://` plus its `Host` whatever name the Host gave, so a page at `http://localhost:<port>` (a browser falls back to `127.0.0.1` when `[::1]` is closed) or at a name its author rebinds posted with the entry's rights; every page listener (the video listener, both prefix listeners and each pool port) now answers a request only when its `Host` is literally `127.0.0.1:<port>` and refuses any other Host, a missing one included, with 421 before the nonce, secret or token is looked up. Tests, each red before the change on the one listener: `tests/page_channel.rs::docs_open_answers_a_grant_with_a_right_on_a_port_of_its_own`, `a_grant_is_found_only_on_its_own_listener` and the done test `a_plain_page_that_reads_the_entrys_address_cannot_post_with_its_rights`, with `the_page_proxy_reaches_the_rights_listener` for a remote window's proxy, and `a_page_listener_answers_only_a_host_that_is_a_literal_loopback_address` for the Host rule, red before it. Limits: entries that hold a right still share one origin with each other (the home page's limits narrow to them); every page at `127.0.0.1` shares cookies, which a browser keys without the port; a page opened with a right is at a new port, so its saved browser data at the plain port is not seen there; a daemon that cannot bind the rights listener refuses a page with a right with words (`rights_server_down`, from `docs.open` and from the `open` verb before it mints a grant), a path no test reaches; a held rights port delays the daemon's start by 2.7 s; a browser's origin outlives its listener, so after an OS-assigned fallback or a window's restart a port that served plain pages can serve entries and a plain tab still open at it is then same-origin with them; an entry has no `frame-ancestors`, so a plain page holding its nonce can frame it; ENTRY-MARKUP-RUNS-WITH-THE-ENTRYS-RIGHTS stays open. Used by no person.
- **HOSTED-TESTS-RED-AFTER-THE-WEB-VIEWS** (distribution) [note] Closed on 2026-12-17 by the landing that fixes it. From the hosted Rust run of `main` on 2026-12-17 (50100974858), not seen in use: three jobs were red, each by its own test or grouping. (1) 16 of the 18 tests of the web view helper's `helper_x11` suite ended at their start with no such file: they looked for their stand-in window's program in `examples` two folders above the test's own program, where Cargo 1.100 no longer puts it. They now take it beside the crate's own program, whose path Cargo tells the test. The window's fixture of the home page through the real helper looked for the helper the same way and would have been red next; it now takes the nearest folder above its own program that holds one. Once the suite ran on the hosted runner, `view_has_no_host_channel` found the GL driver's shader cache (Mesa's, in software) under the helper's cache folder: the contract had said no file is written there, which no driver setting the helper could make true for every driver. Its rule now says that WebKit writes none and states the driver's cache as a limit, and the test's environment, which already picks the driver, turns that cache off. (2) On macOS `a_host_interrupt_reaches_the_child` sent its interrupt once the REPL host's endpoint answered, which may be before the stand-in shell has set its trap, and an interrupt then ends the shell; the stand-in now says when its trap is set, and with a second's delay before the trap the old test failed on Linux with the same words. The product interrupts a REPL only while a run is in it. (3) On Windows the job of `sotd-c` and `rest-2` passed its five minutes twice: the same 1,494 tests took 97, 149 and 221 s on three runners. `sotd-c` now runs alone there, and the four `comm_wake` shards, which hold tests on Linux alone, run inside another job on Windows and on macOS instead of in jobs of their own.
- **HOME-SITE-FOLDER-DOCUMENTS-HELD-THE-RIGHTS** (pages) [session] Closed on 2026-12-17 by the landing that fixes it. A trial session reported that the home page's site folder held 453 HTML pages copied from other repositories' project logs, and that each one, opened from the home page, had a reply scope of all rows and the shared right, because both belonged to the whole grant. Both belong to the entry document alone now and every other document under the grant is served sandboxed with `Origin: null` posts refused, so those pages have neither. Limits: GRANT-RIGHTS-SHARE-THE-PREFIX-ORIGIN and ENTRY-MARKUP-RUNS-WITH-THE-ENTRYS-RIGHTS stay open; a sandboxed document loses `localStorage`, `sessionStorage`, cookies and workers; a reply scope or the shared right is refused for a page with root-relative links.
- **CI-MAC-SHARD-CHECK-BOUND** (distribution) [note] Closed on 2026-12-16 by the landing that fixes it, a red in a hosted run with no use behind it: in rust.yml's macOS `rest-0` jobs the step that checks every test runs in exactly one shard (`scripts/tests/shards.py check`) ran past its 3-minute bound in two of four runs on main (Rust run 49646209685 on macOS 26, where its build had not finished, and 49975903789 on macOS 27, where the check had printed its pass line 0.1 s before the bound), with every test of both jobs passing. Its time is `built_tests`, a `cargo test --workspace --no-run` that compiles and links the 70 of the 107 test executables the `rest-0` job had not built, to list 15 of them (69 to 193 s on macOS, 67 to 121 s on Linux and Windows; the listings take under a second). On macOS four of the five targets the table cuts by filters (`comm_wake`, `lane_bridge`, `capsule_workspaces`, `fe_client`) compile no test, and the fifth, the `sotd` unit binary, ran two tests in run 49975903789 that Linux does not have, both in `sotd-c`, the row that runs every test the other `sotd` rows leave; macOS 27 ran the same 1,855 of that binary's tests as macOS 26. The check now runs in the Linux and Windows `rest-0` jobs only (Windows has 46 tests of that binary that Linux does not, and its step took 92 to 121 s). Limit: a row that cuts the `sotd` unit binary by a filter only its macOS tests match is checked by no run.
- **TYPED-TURN-SENT-BACK** (rows) [person] Closed on 2026-12-15 by the landing that fixes it. A survey of one session's morning on 2026-12-15 found the end-of-turn check had sent that session back four times in 39 minutes of a discussion the maintainer was holding, each time toward a closing report or a decision card where a plain reply was what the conversation needed. The maintainer approved that day that a turn a person typed, whose last reply has visible text, is sent back for nothing but unread mail. `comm/work_state/hooks/comm-status-idle.sh` now ends such a turn after its mail checks (the unread-mail block and an inbox lock fault's once-block, both unchanged) with no other send-back: not the long-turn nudge, the parked-row nudge, the turn auditor's findings (the result-not-shown reminder among them) or the question-mark reminder, and on a turn that closed with a marker line not the question-shape, decision-page and wait nudges or the marker turn's artifact audit. A marker line on such a turn still stamps its row, as written where the stamp would have been refused for a page owed or for a wait that addresses the person (`COMM_STATUS_PAGE_NUDGED=1`, as a stop-hook continuation does) and as the stamp command takes an incomplete question; then the turn is floored as before. The visible reply is the Stop payload's `last_assistant_message` whenever the payload carries it as a string (an empty or whitespace-only one is no reply, even with text earlier in the turn), and otherwise the last assistant text of the turn's slice. A machine-started turn and a typed turn that ended with no visible reply keep every nudge. Side effect: a long piece of work a person started can now end without a closing report, its reply still there, and a session is told so in its work-state reference. The session skills, the start line and the contracts say what a typed turn is sent back for. Hermetic tests only, four of them red before the change: the status-floor cases `case_a_typed_turn_over_the_effort_line_with_a_visible_reply_is_not_sent_back`, `case_a_typed_turn_with_a_visible_reply_gets_no_reminder_or_audit_finding`, `case_a_typed_marker_turn_stamps_its_line_as_written_and_is_not_held` and `case_the_visible_reply_is_the_payloads_message_else_the_transcripts_last_text`, and the pins that unread mail still holds such a turn and that a typed turn ending with an empty reply keeps the long-turn and parked-row nudges (`case_a_typed_turn_with_a_visible_reply_and_unread_mail_is_held_for_the_mail`, `case_a_typed_turn_ending_with_an_empty_reply_over_the_effort_line_is_nudged`), which pass before and after; every other nudge case now runs on a machine turn or on a typed turn with an empty reply. No person has used it.
- **TYPED-TURN-READ-AS-MACHINE** (rows) [person] Closed on 2026-12-15 by the landing that fixes it. Seen on 0.7.7-rc.1 on 2026-12-15 in the maintainer's own use: a question was typed, and during that turn the session stopped two of its background agents, which Claude Code reported as two task notifications queued into the running turn. At the turn's end the Stop hook sent the question-mark reminder, which it never sends on a turn a person started. The transcript's last prompt record was the person's, so the hook's own origin correction found nothing machine-shaped, which leaves the stored floor as the one place the turn could have read as a machine's. The floor is written by the `prompt` event, which the prompt hook sends for every prompt Claude Code submits and which classifies a task notification as machine; a probe the same day was consistent with Claude Code running that hook for a notification queued into a running turn (the row's time changed when the notification arrived with no tool running). Claude Code itself was not run to confirm it, so the rule rests on that inference, and if Claude Code ever writes a queued notification as a person's transcript record the correction would read the turn as a machine's whatever the floor says. The floor now names who started the running turn: a `prompt` with a machine origin while the floor is `user` still ends a dialog and changes nothing else (`work_state::apply_event`), a machine prompt with no floor sets `machine` as before, and a person's prompt takes any floor. The two writers that must take a person's floor back send a new event, `MachineTurn` (`sotd work-state prompt --machine-turn`, `COMM_STATUS_MACHINE_TURN=1` through `comm-status.sh`): the join and the Stop hook's origin correction. The correction runs on a Claude Stop as soon as the hook has decided the turn's origin, after its mail block and inbox-lock-fault block and before every exit that follows (a marker turn, a stop-hook continuation), so the turn ends gray; a "Stop hook feedback:" record the hook did not record is corrected only at the parked-row check, and a Codex Stop is never corrected, since the hook reads no prompt record there. A review of the first version of this landing found that its write sat after the continuation's exit, so a person's turn that ended with no Stop, a typed wake and a second mail ended blue; the write moved to where the origin is decided, and the status-floor case `case_a_machine_turn_after_an_interrupted_persons_turn_ends_gray_through_a_mail_block` pins it (red before). Limit: a person's turn that ended with no Stop (an interrupt) leaves `user`, and a machine turn after it reads as a person's until the correction on its first Stop that passes the mail blocks, which sets `machine` (a Stop the mail block holds corrects nothing; a Codex Interrupt drops the floor, so a Codex row has no stale `user` to correct); the correction covers the typed mail line, a task notification, a relay, a teammate, agent or cross-session message, the Stop hook's own feedback and the launcher's bootstrap, and not a wake of another shape or a turn whose prompt record is outside the hook's 3000-line tail. Where Claude Code runs the prompt hook for the Stop hook's own send-back, a person's turn the hook sent back now keeps its floor through the continuation, so it ends blue where it ended gray. Hermetic tests only: `work_state::tests::a_machine_prompt_leaves_a_persons_turn_a_persons` (red before the change) and `a_machine_turn_takes_the_floor_from_a_persons`, `work_state::cli::tests::the_machine_turn_flag_goes_with_a_machine_prompt`, and the status-floor cases `case_a_machine_prompt_in_a_persons_turn_leaves_it_the_persons`, `case_a_stale_persons_floor_is_corrected_by_the_stop_hook` and the one named above (all red before the change).
- **PREVIEW-CTRL-C-PASTED-OLD-CLIPBOARD** (fe-ui) [person] Closed on 2026-12-14 by the landing that fixes it. On 2026-12-11 the maintainer reported that he zoomed into a picture in the preview, pressed Ctrl+c and pasted into the agent pane, and the paste also brought in what a session had copied to the clipboard earlier. `Primary+c` was bound to the region capture (`preview.capture`) as well as `c`, and the capture's reply typed a line naming the cropped PNG into the agent pane as a bracketed paste and moved focus there; nothing wrote the clipboard, so the paste that followed was whatever had been copied last. `c` keeps that behavior; `Primary+c` is now its own action, `preview.capture_copy`, which asks for the same crop and puts the same line on the clipboard through the window's one writer, types nothing into the agent pane and leaves focus on the picture. What a crop is for (`CropFor`) stays in the window's table of requests in flight and is given to that request's reply (the frame to the daemon is unchanged), so a second capture before the first reply cannot lend its purpose to the first one's crop; a failed crop says so for both keys, its event carrying no purpose, and a text file or words selected on a PDF page still take the chord as the selection's copy. The line reaches the clipboard when the crop's reply lands, which the status line says (`copied ROI`); a paste before that pastes what was on the clipboard before, and how long the crop takes on a large image or through a far hub is unmeasured. The line names a file on the computer that runs the session. Hermetic tests only (the line's delivery with a stand-in clipboard, the catalog's resolution of both keys, each key's purpose, the purposes of two crops answered in reverse order, the wire's golden); the reply's path through a native `State` and the real clipboard are not exercised, and no person has used it.
- **END-OF-TURN-REMINDERS-FILL-THE-PANE** (rows) [person] Closed on 2026-12-14 by the landing that shortens them. The maintainer reported on 2026-12-14 that a session's end-of-turn reminder shows in his pane as a large block of text that breaks up the conversation; he likes what the reminders do and asked that only the block of text go. Claude Code shows the `reason` of every Stop hook block in the pane, and its hooks reference documents no way to continue a turn without showing it, so the fix is in the words. Each `reason` that `comm/work_state/hooks/comm-status-idle.sh` sends is now one short line, at most 320 characters with a measure or a finding in it, that says what is owed (the new mail, a question line whose options are not on its own line, a decision page, a wait that names the person, a parked row's closing block, a long turn's closing line, the turn-end check and the question-mark reminder), and where nothing is owed the line says to end with an empty reply, so the session adds no line of its own about why no block is owed. The turn-end check, on an unmarked turn and on a marker turn, relays the judge's finding whole and says to do what it says or end with an empty reply, so a finding that asks a session to read a figure it badged is not answered with silence. The rules the long texts repeated are in the session's work-state rules (`comm/adapters/claude/sot-comm/references/work-state.md`, which gained the few that were only in the texts) and, for a Codex session, in its own copy of those words (`comm/adapters/codex/skills/sot-comm/SKILL.md`, which gained the same few). When each reminder fires, what it checks and what it stamps are unchanged, and so are the lock and tool warnings that prefix a reason and the record of each reason. The tests that checked a rule through a reason's words check it through the hook's new words: `case_a_wait_on_the_person_is_nudged_then_stamped`, `case_incomplete_question_marker_is_refused`, `case_a_question_owing_a_page_is_nudged_then_stamped`, `case_parked_row_with_genuine_last_prompt_is_still_nudged`, `case_effort_user_turn_without_marker_gets_one_soft_nudge`, `case_marker_artifact_audit_blocks_unsurfaced_result`, `case_marker_audit_block_with_read_mail_is_byte_identical`, the effort-count cases through `effort_message`, and the Codex effort cases of `comm/tests/test-status-floor.sh`, and the installed Codex Stop's two mail cases in `rust/backend/tests/comm_cli.rs`. New: `case_marker_audit_blind_badge_finding_is_not_told_to_stay_silent` and `case_every_reminder_is_one_short_line_and_a_quiet_end_says_to_reply_empty`. In `case_no_turn_is_told_to_stamp_blocked_from_a_question_mark` the turn-end check's words about the question line are the judge's, so that case checks that the finding is relayed whole and no stamp words are in the hook's own; the judge's wording is pinned in the words it is sent (`case_the_auditor_sends_its_judge_no_stamp_blocked_words_and_forwards_no_question_finding`), and what the judge writes is not. Not seen: how the shorter lines read in a pane, and whether a session told to end with an empty reply writes nothing; in a reading of recent session transcripts before this change, no continuation after a reminder had ended without text, and what Claude Code draws for a turn with no text is not known. The hook itself handles an empty reply, as it handled a reply of any kind.
- **SHOWN-TESTS-ASSUMED-SLASH-PATHS** (server) [session] Closed on 2026-12-14 by the landing that fixes it. Seen by a session in the hosted Rust run on `main` after the landing of PREVIEW-SHOWN-NOT-READABLE: two of its tests failed on Windows, every other platform green. `clients::shown::tests::the_read_names_the_row_the_file_and_the_ages` expected the read's absolute path as the project root joined with `a/b.png`, and `active_frontend::what_the_window_in_use_shows_is_read_by_any_client` expected it to end with the text `figs/a.png`; the daemon answers the computer's own spelling, with `\` between the parts on Windows, which is right for a session that opens the file there. Only the tests were wrong: the first now joins the parts one at a time, the second compares the path's last parts. A scan of the landing's other tests found no other path written with `/`.
- **PREVIEW-SHOWN-NOT-READABLE** (fe-ui) [person] Closed on 2026-12-11 by the landing that makes the window report what it shows. On 2026-12-11 the maintainer asked a session to look at his preview and the session found no way to; he called the lack a bug in a core feature. No window told a daemon which file, page, region or lines it showed, and no op asked. The window now tells each daemon it is connected to what it shows once the view has been still for half a second (`fe.shown`, sent only to a daemon whose hello says `takes_shown`), the daemon keeps the last report on that window's connection, and a session reads the one of the window in use with `sot-fe shown`. Hermetic tests only: no person has used it, and a window's frames withheld on macOS and on Windows while it is not focused are unmeasured (the fe-ui contract, "What the window tells each daemon it shows", has the limits).
- **UPDATE-TEST-MERGED-A-STEP** (distribution) [note] Closed on 2026-12-10 by the landing that fixes it. From a local gate run on 2026-12-10, not seen in use: `update::tests::each_step_of_the_pipeline_is_the_state_a_reader_sees` failed with `Found` where `Preparing` was due, at the pipeline's third run. The test read the states through `Status::told_at_each_change`, which forwarded them from a task holding a connection's `Reader`, and a reader that lags behind a change is told only the latest state, as its contract says; when the pipeline wrote preparing and then found before that task ran, the test saw only found. Which task ran first followed the runtime's scheduling, so the test passed or failed by load. Only the test was wrong: the daemon tells each connection the latest state at each wake by design. The helper now takes each state in the write that makes it, through a test-only tap in `Status`, so no step is merged (`update/status_tests.rs`: `two_changes_with_no_wait_between_them_are_two_states_told`, red with the old helper, and all 71 update tests green with the new one). The other tests that wait on a watched state, the kernel supervisor's, wait on states each held across a real process start, not written back to back, and are left as they are.
- **CHAT-END-MAIL-WAITED-ON-A-CLOSED-OWNER** (chat) [note] Closed on 2026-12-10 by the landing that fixes it. From a local gate run on 2026-12-10, not seen in use: `chat_mail_tests::a_filing_waiting_behind_another_workspaces_ends_at_once_with_its_delivery` failed with beta's end at 15.0 s, `MAIL_END`, where it passes in milliseconds. A service that ends on its own begins the chat's stop from its owner's tail (`Chat::service_ended`), and the stop's `Hub::end_mail` sends its request while the owner drops its receiver; tokio's receiver drops only the requests already pushed, so a send counted in before the close and pushed after the drain left the request in the channel, alive while the desk's sender lived, and the desk's sender is cleared only at the owner's end, which waits for that stop. The stop then waited all of `MAIL_END` before the chat read `Off`, in the product as in the test: chat requests answered `unavailable` and the watchers were told 15 s late. Reproduced in a scratch build that widened the window between tokio's count and push (15.06 s, the same failure); unforced, 16,000 runs on a second computer never met it. `Hub::end_mail` now also ends its wait when the owner's receiver is gone, which the owner drops only after its delivery's end (`chat/watch_tests.rs`: `ending_a_delivery_whose_owner_is_gone_returns_at_once`, red without the fix). No other request channel with a reply makes the same assumption: the REPL's supervisor drains after its close, and the others' waits are bounded with no earlier end promised.
- **REPL-TESTS-REMOVE-A-FOLDER-A-FENCE-LOOK-HOLDS** (sidecars) [note] Closed on 2026-12-09 by the landing that fixes it. From the hosted Rust tests on Windows on 2026-12-09, not seen in use: `a_killed_child_leaves_no_temp_files` and `the_shim_answers_a_request_that_carries_an_owner` were red on some runs, with the REPL's folder left behind or refused with os error 32. A look at a REPL's fence (`client::fence_free`) holds the fence file open, without `FILE_SHARE_DELETE` as a holder does, for up to one retry step after the host frees the fence, and both tests removed the REPL's folder at the host's release, before that look had ended; std's removal retries a sharing violation only briefly, so it failed or not by what else ran on that core. The product removes a REPL's folder only after `Repl::end_for_row`, which awaits every look first (a row's removal and its Windows rename both run after the row's REPL ends), so only the tests were out of order. Both tests now end the REPL before its folder goes, as a row's end does, and the in-process host's doc states the order a test follows. Checked on Linux with each lock's return delayed under strace: before, a fence file was used after its removal in every run; after, in none. Windows refuses such a removal where Linux allows it, so the red itself shows only on Windows.
- **ROW-END-REPL** (sidecars) [note] Closed on 2026-12-09 by the landing that fixes it. Reading the code showed that `workspace.destroy` removed a row and left its REPL's child, display and grants alive while a handler held the workspace. A row's end now ends its REPL under the row's guard after the run's end, in `end_row` (a Close and a cleanup) and in the destroy of a row that is not the default, and a REPL not proven ended keeps the row (`a_rows_end_ends_its_repl_while_another_handle_holds_it`, `a_repl_that_will_not_end_keeps_its_row`, `a_rows_removal_ends_a_repl_its_daemon_never_attached`, `a_close_ends_the_default_rows_repl`); the end of the default row's run keeps it (`ending_the_default_rows_run_keeps_its_repl`), and the state folder sweep keeps a folder whose REPL lives (`the_state_folder_sweep_keeps_a_folder_whose_repl_lives`). Limit: a request that reaches a removed row after its end can start a new host.
- **CI-JULIA-IMAGES-BUILT-FOR-ONE-CPU** (distribution) [note] Closed on 2026-12-09 by the landing that sets the target. From the hosted runs of CI.yml, not seen in use: a job whose depot cache was restored often built every Julia package again, as with no cache (one run of 2026-12-09: 266 packages in 502 s in the 1.12 test job, 271 in 505 s in the agents view's, 286 in 409 s in the docs job), because Julia builds a package image for the CPU model of the runner that builds it and rejects it on a runner that lacks one of that model's features, and the hosted Linux and Windows runners' models change from run to run (over the runs of 2026-12-02 to 12-09, the restored caches of the Pluto, wglshow and preview-tools jobs were built again in full 20 times of 39 on Linux, 12 of 39 on Windows and none of 33 on macOS). Every CI.yml job now builds its images for the `generic` CPU (`JULIA_CPU_TARGET` in the workflow's `env`), and so do the two release-gate.yml jobs that restore a depot cache (in each job's `env`), which every runner loads, in about the time a native image takes (measured on a scratch package). The proof is hosted and follows the landing: the second of two runs in a row on one branch builds no package the first built. The same cause made the partial rebuilds: twice that week the 1.12 test job restored the cache of the run before it, resolved the same package versions and still built 18 and 30 packages again, Makie among them (230 and 281 s), those the run before had built on a runner of another model. Limits: the manifests are not tracked, so a new version of any package in a job's tree still builds that package and its dependents again, and a run whose cache GitHub evicted builds everything (CI-JULIA-CACHES-FILL-THE-LIMIT).
- **MONITOR-LAST-WORDS-MISSED-ON-A-LOADED-MAC** (sidecars) [note] Closed on 2026-12-09 by the landing that reads to the end. From the hosted Rust tests of `main` on 2026-12-09, not seen in use: on both macOS runners of one run, `a_sampler_that_ends_is_logged_with_its_last_words` found the stand-in sampler's death logged as `its stdout closed`, without the words it wrote to stderr 0.1 s after closing its stdout, because the daemon read a sampler's stderr for only 250 ms after its stdout ended. A wider fixed bound only moves the race, so the daemon now reads stderr to its end once stdout ends, and a time bound (`STDERR_END_GUARD`, 5 s) remains only for a stderr that never ends, a hung sampler or a descendant holding the pipe: it stops the read, the reason logged says the stderr did not end, and the sampler's tree is ended. The respawn's 5 s backoff is counted from the stdout's end, so the guard adds no wait. Tests (red before, green after): `last_words_that_come_late_are_logged` (words 2 s after stdout closed) and `a_stderr_that_never_ends_is_guarded_and_the_sampler_ended`. Limit: the guard fires for a descendant that outlives its sampler's words by over 5 s, and the reason then says so; a sampler killed by a signal leaves its `nvidia-smi` holding stderr until its next write, within an interval, not measured on a real GPU host.
- **SELECTION-RELEASE-HOLDS-THE-CONNECTION** (server) [note] Closed on 2026-12-08 by the landing that fixes it. From a review reading code on 2026-12-08, not seen in use: `selection.set` ran in `INLINE`, so a drawing on a PDF page or a PDF page's selected words held the window's control connection while the row's kernel drew or read the page, up to the kernel's 10 s bound behind a busy or starting kernel: its tree reads, previews, REPL evals and Chat requests waited, and so did every event the daemon writes on it (`preview.changed`, `repl.frame`, `chat.changed`, `workspace.changed`). The keys typed into a session were never held: the agent pane sends them over the row's own lane connection. Fixed: `selection.set` is the one `ORDERED` op, a job off the loop whose turn the loop fixes as it reads the request, each starting once the one read before it on the same connection has ended, and answered with a timeout, never run, when it waits 10 s for that turn, so one connection's shares apply in the order sent and a ping is answered while a share waits on its kernel (server's guarantee 10). A connection's end clears its setter's live flag before it forgets its shares; every publish reads the flag under the setter lock, and a share reads it before it asks its row's kernel; a drawing's picture is written beside the row's and renamed over it under the setter lock after that read, with the file's publish. So a share that finishes after its connection's end changes neither the row's file nor the picture another window's file names (server's guarantee 13, agents' contract, the selection handler). What remains: a share waits behind every earlier share of its connection, for any row, each within its own bounds, so a slow kernel in one row delays that window's next share of another row (the window holds one share in flight, so it queues none of its own); a share's kernel step occupies its row's kernel, which serves one request at a time, so that row's previews wait behind it, `preview.set_scale` among them, which runs on the loop and so holds the window's connection for as long (10 to 70 ms a page measured, up to the kernel's 10 s bound), and no test has a kernel a share occupies; a project folder that stalls holds that connection's later shares, but not the loop; composites of different connections run at once, each within the 40-megapixel bound; a write of the file that fails after its picture's rename leaves that picture named by no file; the tests of the held kernel step and of the order run on Unix only, with a stand-in kernel.
- **PDF-TEXT-SELECTION** (fe-ui) [feature] Closed on 2026-12-08 by the landing that shares a released selection. Text the person selects on a PDF page in the preview is shared with the session's agent, as a text preview's selection is (`requirements.md`, "The agent sees what the user selects"). The maintainer asked for it for 0.7.3 (2026-11-19, to select text in a PDF in the preview pane) and, on 2026-12-08, for it to be finished. Built: the PDF plugin answers a page's words and their boxes (sidecars' guarantee 19); the daemon's `preview.get` takes `words` and answers the plugin's document or an error, never the page's picture or the file (files' contract, preview), with wire's one decoder (wire's guarantee 17) and the hello's `serves_page_words`; the window asks only a daemon that serves them, and a person drags over a page, sees the words marked and copies them (fe-net's and fe-ui's contracts); and since 2026-12-08 a released selection is shared as its page and words (`selection.set`'s `words`, wire's guarantee 13), sent only to a daemon whose hello says `takes_page_words` and otherwise answered in the window with a status line that says the daemon needs an update. The daemon has the row's kernel read the page's words again, joins the range as the window did, refuses any difference of page, length or digest as `not_file_text`, and gives the agent the file, the page and the text with a text selection's cut, the text cleaned only as a word is by the plugin and wire's decoder (no control character, U+2028 or U+2029) (agents' contract); the share is withdrawn as a text selection's is, and a words share that is refused or that an older daemon cannot take leaves a drawing on the same page shared (fe-ui's contract, Selection share). Measured on 2026-11-23 on Linux: poppler 22.02, 26.01 and Julia's copy (25.10) give the same word boxes, 10 to 70 ms a page; on macOS and Windows the copy's wrappers declare `pdftotext` and nothing has run it there. The maintainer selected and copied on 2026-11-25 at a window on Windows (what the copy held is PDF-COPY-SPLITS-HEADINGS-AND-SUBSCRIPTS). Limits: word granularity, no selection across pages, and the order and line breaks are `pdftotext`'s guess; the agent is given every word of the range in that order, including words the marks do not show (lines of a zoomed page outside the view, a word whose box the plugin clamped to the page's edge and so has no band, text drawn invisibly inside a band, and on a page of two columns the rest of a column between a drag's ends); format characters (bidirectional overrides, zero-width characters, tag characters) are not cleaned, as in a text selection, and a PDF's text is more often someone else's; a page past 512 KiB of words is cut; every release asks the kernel to read the page again (no cache) and holds that window's later shares while it does, never its connection's loop since SELECTION-RELEASE-HOLDS-THE-CONNECTION, up to the kernel's 10 s bound behind a busy or starting kernel (server's guarantee 10); a file rewritten between the window's read and the daemon's, a kernel that does not answer in time and a missing `pdftotext` are all refused `not_file_text`, which the window does not ask again while the same words stay selected, so the person selects again whatever the cause (the daemon's line that tells them apart is at debug); the agent is given at most 2,000 UTF-16 units of the text with the range's size; while words stay selected an erase or an undo of a drawing on that page is not shared; the window rebuilds the selected text and its digest each frame while words are selected (not measured for a whole page); a second window on the same session can clear the words one window shared, as for text (CLEAR-REMOVES-ANOTHER-WINDOWS-SHARE); a Codex row on Windows, where Codex has no launch, would have its share published and answered held, as for text, and the window's advice to restart it cannot help there; no person has used the share, and no test runs it with the real PDF plugin, a real window and a real agent together.
- **MONITOR-POLL-STARTS-THE-GPU** (sidecars) [session] Closed on 2026-12-07 by the landing that fixes it. A session administering the lab's computers measured on 2026-12-07, at the maintainer's request, that the monitor's sampler started a new `nvidia-smi` for each sample, about every 2.5 s, and that on a computer whose GPU nothing else held open (persistence mode off, Ubuntu's default) each one started the GPU and stopped it again: 1.33 s of kernel time a call on one card and driver, the driver's thread busy about half of all the time, the GPU at its highest power state at each call, where another card took 0.04 s. The sampler (`SAMPLER_SH`, `monitor.rs`) now starts one `nvidia-smi` for its life, which writes every GPU each interval, after one query that lists the GPUs; the stream paces the loop, which takes the newest whole sample when it falls behind, and a computer with no GPU sleeps the interval as before (`the_sampler_reads_every_gpu_from_one_nvidia_smi`). Limits are in sidecars' contract, guarantee 13.
- **MONITOR-STDERR-TEST-RACES-ITSELF** (sidecars) [note] Closed on 2026-12-16 by the landing that fixes it. The test
  `a_stderr_that_never_ends_is_guarded_and_the_sampler_ended` (`monitor_tests.rs`) failed on a loaded server at "the
  sampler holding stderr was ended". The stderr guard and the wait before a new start are both 5 s and both count from
  the end of stdout, so the stand-in is started again as the guard passes; its script wrote the pid file at each start,
  and the second start emptied the file before it wrote, so a check in that moment found no pid and read it as not
  gone. Reproduced with 60 copies of the test at once and a 0.3 s pause between the stand-in's emptying and writing
  the file (24 of 60 red; none red without the pause on that load). The product was right: the guard's drop ends the
  first start's tree before the host shows stale. The stand-in now writes the file whole, once, by rename, and the
  test looks at the first start's process at the stale tick, before the daemon's signal, which ends every tree and
  had hidden a sampler left alive (a build that leaks the tree passed the old test and fails this one).
- **QUESTION-IN-CONVERSATION-MADE-A-CARD** (rows) [person] Closed on 2026-12-03 by the landing that fixes it. The maintainer reported on 2026-12-03 that a session he was talking with in its pane stamped a question that was part of the conversation as blocked, and stamped it again after each restart, three red cards in his Queue for no decision, and that the turn-end hook twice told another session, in a live exchange in its own pane, to stamp blocked and restate. Causes in this repo: the rule every session loads said a turn with any item needing the person ends blocked; the Stop hook reminded a session whose reply held a `?` to stamp blocked, and the turn auditor's question check told it the like (`comm/work_state/hooks/comm-status-idle.sh`, `comm/work_state/comm-turn-auditor.sh`); and the start line for a kept question said what withdraws it and not that it was already stamped (`open_question_line`, `rust/backend/src/comm/cli/start.rs`). Now no hook infers a card from prose: a short turn a person started in the pane gets neither the `?` reminder nor the auditor's question check, in every other turn the reminder and the finding say only what makes a card, the auditor sends its judge only the enabled checks and drops a finding of any other kind, and a refused `SITREP-WAITING:` line says what a wait names instead of saying to stamp blocked. The rule every session reads has its full text in three places (the start line, the work-state reference and `AGENTS.md`, whose kinds sentence a status-floor case compares) and one sentence and a pointer elsewhere: a card is for a decision that parks the work (a merge, a tag, a release, money, public text, a choice only the person's preference settles, bounded by a test for parking), whenever it arises, raised by ending the turn with a closing block that opens with the question line, never a plain `SITREP:`, with one card and one reply as examples; a question that clarifies or offers a next step that is none of those kinds is the reply; a prompt the person types clears the open question, answered or not, and the session is told, each time, to end that turn with the same question line again; the effort nudge sends a decision to the question line, with the clauses a merge, a tag or a release owes. The start line for a kept question says that at that start it is already stamped and not stamped again, that a stamp of working, idle or done withdraws it, and what a later prompt does. Limits: no hook makes a card from prose, but a session that writes the question line or the stamp for a question that was only conversation still makes one, and Claude Code's question dialog stamps a card for any question it carries; the main cost is that a real decision a session asks only in prose, in a short turn a person started, gets no reminder at all and the row reads as any ended turn (blue); the skip trusts the recorded origin, which a wake of a shape the origin check does not list can leave as a person's; sessions load their skills and hooks from their computer's install, so the new words reach them with a release; a marker turn still runs the artifact check alone over a caller's `SOT_AUDITOR_CHECKS`, as before; a continuation with no marker still stamps a refused `SITREP-WAITING:` line as written, as before; the auditor forwards the free text of a finding of an enabled kind as its judge wrote it; seen fixed by no person.
- **REPL-EXPORTS-SERVE-INTO-MAIN** (sidecars) [session] Closed on 2026-12-02 by the landing that fixes it. The row REPL's module exported `serve`, its own protocol loop (`julia/repl/src/ShipToolsRepl.jl`), and the daemon starts every row's REPL with `using ShipToolsRepl`, so the name was in every row's `Main`. A package that exports a `serve` of its own then made the bare name ambiguous there, and Julia refused it as a name two modules export. A session reported on 2026-12-02 that people working in rows met this on 0.7.5 with a package whose own verb is `serve`. Nothing called the loop by its bare name (the daemon's start calls `ShipToolsRepl.run_shim` and the tests qualify it). The module now exports only `browserview`, `BrowserView` and `wglshow`, the names a person's code calls, and a test holds both the list and a stand-in package's bare `serve` beside the shim (`julia/repl/test/runtests.jl`, `the shim puts only a person's verbs in Main`; sidecars' R1 has the rule). Limits: the fix reaches a computer's rows with the release that carries it; through 0.7.5, `using <Package>: serve` typed in the row's REPL gives the bare name to the package (checked with two stand-in modules on Julia 1.13) and a qualified call always works; the three names still exported can clash with a package that exports one of them; seen fixed by no person.
- **HOSTED-CHECKS-BOUND-MET-ONLY-WITH-A-CACHE** (distribution) [session] Closed on 2026-11-30 by the landing that raises the bound. The hosted Rust run's Linux checks job had a bound of ten minutes. With its build cache it took six and a half; on 2026-11-30 GitHub had removed that cache (CI-JULIA-CACHES-FILL-THE-LIMIT), the job's steps all passed in ten minutes, and the bound cut the step that saves the cache, so the run read as cancelled with every test passed, and no later run could have found a cache: each would have been cut the same way. The bound is now sixteen minutes, which holds a run with no cache and the save after it. Not measured: how long the save takes. The run on the commit that was cut (the first of the two landings of 2026-11-30 that keep typed keys out of the window's log and off its screen) had its other 55 jobs green and was not run again.
- **AGENT-PANE-DREW-HELD-KEYS** (fe-ui) [note] Closed on 2026-11-30 by the landing that fixes it. A review reading the code found it on 2026-11-30, after the landing that stopped the window logging or showing a typed key elsewhere (WINDOW-LOG-HELD-TYPED-KEYS). While a session's screen is not live (after a slow switch, a lost link or a session's restart), the agent pane holds what is typed and drew it as typed in its notice, `held, not sent (N keys): <the typed text>`, and once one key is held every later key is held too, so a password typed then, at a prompt that would not echo it, was drawn on screen. Every release from v0.7.0 (the notice came in with the held keys on 2026-11-02, in v0.7.0-rc.8) through 0.7.4 did so. The notice itself wrote nothing to a file; in those releases a typed key also reached the window's key log (WINDOW-LOG-HELD-TYPED-KEYS), and a pasted one did not. Now the notice says the count and then one `•` for each held input (a key, an escape sequence such as an arrow, or a whole paste) and `⏎` for a held input that holds a carriage return (an Enter, or a paste with a line break), and nothing of the held bytes; the hint line and every rule of holding, arming, sending and dropping are as before. Pinned by `agent_pane::owner_tests::held_keys_draw_marks_never_the_typed_text`. Limit: a person can no longer read back what Enter will send, only how many inputs are held and whether an Enter is among them; Esc drops them.
- **WINDOW-LOG-HELD-TYPED-KEYS** (fe-ui) [person] Closed on 2026-11-30 by the landing that fixes it. The maintainer reported on 2026-11-30 that the window's key log could expose a password typed in a session that shows no echo. Every release through 0.7.4 wrote one `key pressed` line at info level for each key but a modifier pressed alone, with its character, and drew the same character in the nav pane's last-key cell, so a password typed at a prompt was in the log file wherever the log is kept on disk (Windows, a Mac started from its icon from 0.7.2, and, on a Linux desktop that keeps a program's output in the system journal or in `~/.xsession-errors`, where such output would have gone; no window started from an icon on Linux was observed writing there); only the Chat's Connect step said `<typed>`. Now one rule holds in every pane and session: a key that types text (a letter, a shifted letter, a digit, Space, the Compose key, a character typed with AltGr or Option, a dead key, an unidentified key; a character in a chord that does not type is not one, by `chord_types_text`) is never the subject of a log line at any level and the last-key cell says `<typed>`; a chord that does not type and a named key other than Space and Compose (Ctrl+k, Enter, the arrows) are said as they are, at debug. `keypress::key_texts` is the one place that decides, once per key (the label, and the logged form as `None` for a typed key), the Help drawer's key line goes through it, and `State::keys_take_secrets` is gone, since the rule covers the Connect step. The `key pressed` line is written at debug (`RUST_LOG=debug` in the environment that starts the window), so at the default level the window writes no line that names a key; the quit prompt logs no key; Shift, Ctrl, Alt, Super, Meta, AltGraph, Fn, Hyper, ModeChange and the lock keys pressed alone leave no line and do not change the cell. Pinned by `keypress::tests::typed_keys_are_never_logged_or_shown`, `a_lock_key_leaves_no_line_and_no_cell`, `no_log_line_names_a_key_but_through_key_texts`, `layout_help_tests::typed_keys_in_the_help_search_write_no_help_line` and `exit_tests::quit_transitions_log_only_finite_fields`. Limits: a key the window takes as one of its own commands runs that command, and a command may write its own line at the default level; with the keys on the navigation pane, a letter that switches the pane's mode writes `enter_mode` and, in Files mode, the letter that runs the selected file writes `→ repl.run_file`, so such a letter reaches a default log by name, with its time; a window started with debug logging keeps a line, with its time, for each key said as itself (Enter, Escape, Tab, Backspace, the arrows, with or without Alt or Super), so the times give away roughly how long a password took between Enter presses and where a Backspace fell in it, and at debug each key's frame and the presence line time every key; a character pressed with Ctrl and no Alt (on a Mac as well), or with Command on a Mac, is logged at debug and drawn as itself whatever the pane then does with it, and panes type such a key (the REPL's draft, REPL-CTRL-CHORD-TYPES; the session panes' encoder for Ctrl with a digit or a symbol, or a non-ASCII letter; Ctrl+Space, logged as Space, which types a space in the session panes, the Terminal drawer and the Help search); a character with Alt (Option) or, on Linux and Windows, Super leaves no line, which a binding on it shares; since the landing that made the label a type, only `key_texts` can make what a log line says of a key, and what the last-key cell shows comes only from `key_texts` for a pressed key or from a keymap and an action for a binding (the source scan stays as a tripwire for a new log line that names a raw key, and catches only the four literal names); log files written by an earlier release keep what they hold until they are deleted or replaced (the file of the latest start and the one before it are kept) and nothing deletes them, which also holds for what a terminal kept of a window started from it (scrollback, a multiplexer's history, a redirected file); on a Linux desktop that keeps a program's output in the system journal the journal is on disk, the person cannot delete its files, an administrator can remove them sooner by a rotation and then a vacuum (a vacuum removes only archived files), and otherwise they stay until the journal drops them by its own limits, so a password typed into a window of 0.7.4 or earlier is to be changed where its lines cannot be removed (the journal's place and permissions were read on one Ubuntu computer; no window started from an icon on Linux was observed writing there); whether Windows lets a person delete the running window's log was not checked, and quitting the window first always works.
- **CI-UBUNTU-2604** (distribution) [note] Closed on 2026-11-29 by the landing that moves the pin: the hosted Rust tests (`.github/workflows/rust.yml`, with the Linux name in `scripts/tests/shards.py`) and the release gate's hosted run (`.github/workflows/release-gate.yml`) run their Linux jobs on `ubuntu-26.04`, where they had been pinned to `ubuntu-24.04` since GitHub moved `ubuntu-latest` to 26.04 and jobs failed there. Three causes were fixed first. The publish guard's bash 3.2.57 build failed (`shell_version_string` implicitly declared is an error under the newer compiler); `scripts/tests/bash32.sh` gives the programs the build compiles for its own use the older C dialect too. Four unit-file tests (`rust/backend/tests/unit_pin.rs`) failed because systemd 259 heads a unit's section in its dump with a Unicode arrow where systemd 255 prints `->`; the tests read both. And where `/tmp` is tmpfs, as on 26.04, a plain `cargo test` of the backend and the gate's install smoke failed because the tests and the smoke put each session state root under the temp folder, which the daemon refuses on tmpfs (the rows create rollback tests the hosted sotd shard had failed are among them); the tests that need a state root place it with `sot_platform::test_scratch::durable_temp_dir()` (the temp folder, or `/var/tmp` where that is tmpfs or ramfs), the smoke does the same for its scratch home, and the daemon's refusal is unchanged (what that leaves is TEST-SCRATCH-ON-DISK-LIMITS). Measured before the move: the whole local gate passes on a computer on 26.04 and on one on 24.04, and on a branch that was never merged the same two workflows on hosted `ubuntu-26.04` passed every Linux job (2026-11-28), the Rust tests every job; the two macOS jobs that failed in that run of the release gate failed for a cause of their own (HEARTBEAT-STRAY-HEAD-LINE-ON-A-MAC). The hosted sotd shard's other earlier failures (the registry lock, sidecar folder removal, trust-config restore and site verbs) recurred neither there nor on that computer; their cause was not looked for separately. Not moved, and not tried on hosted 26.04: the release workflow, whose build stays on `ubuntu-22.04` for the glibc floor and whose other jobs stay on `ubuntu-24.04`; `CI.yml`, which holds the Julia packages' tests, the Pluto workers, the WGL pages, the preview tools' fetch and the manual's build; and the secret scan. Of those, the Julia packages' suites ran on 26.04 in the local gate. The test shards' build cache is named for the runner image on every system since this landing (`test-ubuntu-26.04` on Linux, the name the trial's shards built under), so no test shard restores a cache another image built; the other Linux jobs keep their cache names across the move, and the trial's checks job restored a cache 24.04 had built and passed. One test failed once in a whole local gate on the computer on 26.04 and is not explained (ROW-SWITCH-PASTE-TEST-TIMED-OUT-ONCE). The trial ran before the heartbeat hook's fix, which was proven hosted on 24.04 and on macOS, so the first hosted runs after the move are the first to hold both.
- **HEARTBEAT-STRAY-HEAD-LINE-ON-A-MAC** (rows) [note] Closed on 2026-11-29 by the landing that fixes it, a red in a hosted run with no use behind it: on hosted macOS 26 and 27 the release gate's run of `comm/tests/test-status-floor.sh` failed one case, that all five Codex hooks fall back quietly when the helper is missing. The heartbeat hook (`comm/work_state/hooks/comm-status-heartbeat.sh`) wrote `head: illegal byte count` on its stderr each time its context command had written nothing there: BSD `head` refuses a count of 0, where GNU `head` prints nothing. The hook's lines are from 2026-10-06 and the case from 2026-11-23, and the release gate's hosted run had last run on 2026-11-21, so the 0.7.4 release has the lines; what an agent on a Mac does with that line on a hook's stderr was not looked at, and no person reported it. The hook now reads the count as a number and runs `head` only for a count above 0, and the case passes on hosted macOS 26 and 27.
- **CHAT-DELETE-FILES-STAY** (chat) [note] Closed on 2026-11-26 by the landing that fixes it. The command that deleted a session's post deleted the message and no file, and Slack left the file alive and shared nowhere with nothing to name it (measured that day), so a session could not delete the whole of a post that shared a file; the maintainer asked that day that sessions can. `sot-fe chat delete` now sends `chat.delete_post`, and the daemon reads the message once, judges every file it names by one `files.info`, deletes the app's own files that are shared in that post alone and nowhere else, and only then the message, each step once, with a fresh admission before each call and one deadline (chat guarantee 36; `delete_tests.rs`, `chat_ops_tests.rs`, `chat_mail_tests::a_sessions_post_is_deleted_with_its_own_files_and_a_second_ask_finishes_a_half_done_one`). Its five points are answered: a file shared elsewhere is kept and said so (the limit that remains is a share Slack does not list to the app); the message is read first, a reply in its thread, and a message the read does not return is never deleted; a file `files.info` cannot match to the post stops the delete before any mutation; a remap between the calls stops it as `stale_mapping` or `stale_row`; and a delete whose answer was lost is finished by the same ask. Proved against the fake Slack only; the checks on a live hub are CHAT-DELETE-UNMEASURED's C1 to C7.
- **CHAT-OWN-SHARE-READS-AS-APP** (chat) [session] Closed on 2026-11-26 by the landing that fixes it. Seen by a session operating the product on the second 0.7.4 candidate on that day, against real Slack: it posted two files to its own project's channel with `sot-fe chat post --file`, one with a comment at the top level and one with none into that post's thread, and `sot-fe chat read --thread` then listed both as `app "bot"` with the session's label (`<handle> (row via Ship of Tools)`) at the start of the words, where a session's own post is listed as `session` under its handle with the label left out. The cause, measured the same day by reads of both posts: Slack lists a share made under the bot token with no `subtype` (`type` is `message`), with `bot_id`, `user`, `app_id`, `upload: true`, one `files` entry and no `username` or `metadata`, and the chat read the label only for a `file_share`. An own message that carries a file now has its origin read from its label whatever its `subtype` (chat guarantee 2; `normalize_tests::an_own_share_as_slack_lists_it_with_no_subtype_reads_as_the_rows`, `chat_mail_tests::a_session_reads_its_own_file_posts_back_as_its_own`; the fake Slack lists shares as measured, `fake_slack::listed_share`). On that candidate the Chat drawer shows a session's file post as the app's (the name `bot`, the label in the text) and the daemon's reads, `chat.history` and `chat.read`, give the same origin; the drawer by the code only, seen by no person. A share is still never mail: only a member's or the drawer's post is. Proved against the fake Slack and the live shape read on 2026-11-26; unmeasured: the `subtype` of the Socket Mode event of a share (the fake's events carry `file_share`, and the tests send one with and one without), and a share under a person's user token (it reads as theirs, as before). Limits, from review and reading the code, none seen: whether the live event of a share carries `files` is unmeasured as well as its subtype, and an own event with neither reads as the app's, which the watch model keeps in a watched channel's top level until the next snapshot (thread replies do not go through it); if Slack gave a person's user-token post the app's `bot_id` (CHAT-PERSON-POST-NOT-ANSWERED's premise), a person's file share whose comment starts with a session's label would read as that session, never mail either way; a window that held older pages before its daemon was replaced shows those older file posts as the app's, and the newer ones as the session's, until it drops those pages. No person has used the fix.
- **CHAT-PAIR-TESTS-RACE-THE-NAME-LOOKUP** (chat) [note] closed by the landing that fixes it, 2026-11-25, a red in one hosted run with no use behind it: on the Ubuntu shard that runs the daemon's chat setup tests, on a commit that changed no chat code, `chat_setup_tests::a_session_pairs_another_project_by_name_and_never_moves_or_takes_a_channel` read an `already_paired` refusal that named the project's channel by its id alone. A session's refusal and its unpairing's reply name the channel from the running service's name cache (`setup::pairing_of`); a pairing restarts the workspace's service with an empty cache, and the start's lookup of the mapped channels' names (`Chat::own`) fills it on a detached task that nothing orders before the next request. That test, and `a_session_unpairs_another_projects_folder_by_slug_and_again_changes_nothing`, which reads the same cache after a restart and took a channel list for what fills it, assumed the lookup had ended: with a pause placed before the lookup each failed 20 of 20 runs, and with no pause the second failed 5 of 30 runs of its module on two CPUs. Each test now fills the cache itself, through the running service's `Api::channel_names`, before the request that reads it. The product is unchanged: the chat's contract gives the cached name, absent until the start's lookup ends, and the `sot-fe chat pair` verb then names the channel by its id.

- **PDF-COPY-SPLITS-HEADINGS-AND-SUBSCRIPTS** (wire) [person] Closed on 2026-11-25 by the landing that fixes it. The maintainer, that day, on a window running the first 0.7.4 candidate on Windows, selected a section heading and the sentence under it on a PDF page and copied them, the first copy of a PDF selection through a real clipboard: the text came whole, but the heading's number and its title, one line on the page, were two lines, and each subscript was a word of its own with a space before it. The copy's text (`PageWords::text`, wire's guarantee 17) joined every two words of a line by a space and every two lines by a line break, while the PDF text tool makes a word of its own of a subscript or a superscript, and gives a heading's number and its title as two lines when the space between them is as wide as a gap between columns. Two words of a line now touch, with no space between them, when the gap between their boxes is under a tenth of the smaller of the two words' lengths per character, both taken along the axis the boxes are apart on (across the page, or down it for a line set at 90 or 270 degrees, whose words are stacked); and a line that is only a section's number in digits goes on, after one space, with the next line when that line starts beside it on its right, within four of the number's heights, on its band (the heights are counted in the document's fractions of the page, so about three real heights on a portrait page). No other pair of lines is joined, because the boxes alone cannot tell a heading from two columns, and the tool gives some two-column pages a line of each column in turn; the bound of four heights keeps a lone number at a column's left from joining another column's line (a heading's title is under two of these heights from its number, the measured pages' other-column lines over fifteen), while a lone number at the right end of a column's line, a right-aligned cell or an equation number without brackets, can sit within four heights of the next column and join it. What stays different from the page: the half point TeX sets after a subscript is a space (`ϕ1 , ϕ2`, `H2 O`, as in the tool's own plain text); a superscript a tenth of a character or more after its letter has a space before it; a subscript or a superscript the tool gives as a line of its own stays one, in the tool's order (a footnote's mark before the words it follows, on a generated two-column page), except that a lone number of it joins a line that starts within four heights beside it (a lettered one never joins); a heading whose number the tool gives far from its title (on a generated two-column page it gave three of four headings' numbers lines away), or whose number is not in digits, or whose title starts further than four heights from its number, or that is set at 90 or 270 degrees, stays two lines; a lone number in a table's cell goes on with the cell beside it while the other cells stay lines of their own; the parts of a stacked fraction are one above the other and copy with a space (`x 2` for x over 2, where the tool's plain text has `x2`); two display equations side by side stay two lines; and the marks drawn over a selection are still one band for each line of the tool, so a heading's number and its title have two. Checked by running the rules over the plugin's documents of the preview sample's three pages and of two generated two-column pages, and by tests on boxes of two columns and of a rotated line's subscripts as the tool wrote them, and on invented boxes of a sideways line; no person has used this change.

- **CHAT-DELETE-CANNOT-REACH-A-FILE-POST** (chat) [session] Closed on 2026-11-25 by the landing that fixes it. Seen by a session on 2026-11-24, on the first candidate that carries the delete: `sot-fe chat post --file` prints the file's id and no message time, and `sot-fe chat delete` takes a message's time, so a post that shared a file could not be named to the delete, and the session's 91 posts of pictures and pages stayed. A session now reads its channel or a thread back with `sot-fe chat read`, which names each message's time beside its files' ids, so a file post is found by the id `posted file <id>` printed and deleted by its time (`chat_mail_tests::a_file_post_that_names_no_time_is_found_by_a_read_and_deleted`). A file post prints its time when Slack's share answer, or one `files.info` read after it, names it (CHAT-READ-UNMEASURED), and otherwise a second line that sends the session to the read. Proved against the fake Slack only (CHAT-READ-UNMEASURED); what Slack does with the file is CHAT-DELETE-FILES-STAY.

- **CHAT-POST-UNKNOWN-NOT-READ-BACK** (chat) [session] Closed on 2026-11-25 by the landing that fixes it. Seen by a session on 2026-11-25: a post into a thread ended `unknown` (exit 3) after five seconds, and nothing said why or whether it existed. The daemon now logs one line for each post or file post that ends unknown, with the Slack step and a fixed code for why (`chat_ops_tests::a_post_that_may_exist_is_logged_once_with_why_and_never_its_text`), and the exit-3 words name `sot-fe chat read`, which shows whether the post went out (`chat_mail_tests::a_session_reads_a_thread_and_one_slack_does_not_find_is_empty`). Proved against the fake Slack only (CHAT-READ-UNMEASURED).

- **CODEX-ROWS-BEFORE-AN-UPDATE-NOT-WOKEN** (messaging) [session] Closed on 2026-11-25 by the landing that fixes it. A session saw on 2026-11-25, the morning after a hub moved to the first candidate with the Codex wake, that mail filed to a Codex row that had sat idle since before the update started no turn: its agent was started before the update, so it never named its conversation and the wake asked nothing, and only a log line said so. A Ready Codex session whose agent was started without the Codex hooks and names no conversation is now marked `[not woken by mail]` in Sessions mode, from `workspace.list`'s `not_woken_by_mail`, and listed by `sotd status` with the command that starts its agent again. `sot-fe restart <session>` (rows' `workspace.restart`) stops that session's agent and starts it again in a new conversation; it is refused for a session not so marked, for the asker's own session and during a turn. A restart starts the agent again and does not make mail wake it: the new leg has the hooks only if this computer's install starts Codex with them (the plugin cache with one version, the selection script, a Codex that accepts `--no-daemon`), and where it does not, the session is marked again, each run ends another conversation, and the help, the skills, the manual and the command's own line say to run the installer instead. Limits, from review probes and from reading the code, none seen by a person: a hooked leg still starting is marked, and `sotd status` lists it, until its launcher stamps its marker (the row reads Ready 2 s into the leg's life; the daemon keeps when each agent started, as the run's UUIDv7 in the row's phase cell, but does not compare it with the clock, and no age bound is built), and a restart is then admitted; it ends the leg before Codex has started, so no conversation is lost, at the cost of one more start, and the success line's look at the mark again can read the mark in the same window; the busy check rests on the work-state hook writing the session's own registry entry, which is unmeasured for an agent started before the update (such a leg ran without `--no-daemon` and may keep its session in Codex's shared background server), so a running turn there may not refuse a restart, and a 0.7.3 leg whose turn an Escape ended keeps its turn fact until another turn ends, so an idle session reads as in a turn until then; the help says to run the restart when the session is at rest. Not done: a sender is told nothing beyond `filed` (decision 0031), and the daemon restarts nothing by itself; no restart of a live row has been run (CODEX-WAKE-QUEUE-LIVE).

- **CHAT-UNMAPPED-ROW-MISSES-A-PAIRING** (fe-ui) [note] Closed on 2026-11-24 by the landing that fixes it. Reading the code showed that a window showing a project with no channel has no watch, so nothing told it when a session paired that project, and its Chat drawer title stayed `no channel` until the person switched sessions or reopened the drawer. An `unmapped` answer of the shown row is now asked again each `GAP_PACE`, the title standing meanwhile (`row_channel_tests::an_unmapped_row_is_asked_again_each_minute_and_its_title_holds`).

- **FILES-BYTES-READER-READS-WHOLE** (files) [note] Closed on 2026-11-23 by the landing that fixes it. Found by a review reading the code; not seen in use. The bytes-level reader (`read_bytes_preview`, `files/preview/mod.rs`) read the whole file into memory before it cut text at 2 MiB or refused a binary past its cap, and it opened whatever the path named, so a very large file was held whole in the daemon's memory at each read, and a FIFO at the path was opened and read: the read waited for a writer and took bytes meant for another reader. Every `preview.get` that no plugin answers goes there: a selection, the re-fetch after a told change, and the window's check at a return to a session. The reader now looks the path up first, following links as the read resolver does, and answers a short note, unopened, for a folder, a FIFO, a socket or a device; it refuses a binary past its cap by the lookup's size, unopened, in the words it had; and it reads a regular file to its cap and one byte more, never whole. Answers for regular files within the caps are unchanged. What remains is in the preview folder's contract: a FIFO planted between the lookup and the open is opened without a wait and refused, a binary that grows past its cap after the lookup is read to the cap and one byte, and on Windows a reserved device name or a named pipe's name is not promised refused. Not run: any test on macOS or Windows (the Windows test code was only type-checked from Linux), the backend's integration tests, a live daemon and a window. No person has used this change.

- **PARKED-ROW-PREVIEW-STALE** (fe-ui) [note] Closed on 2026-11-22. Reading the code showed that returning to a parked row could leave an edited file stale. On 2026-11-22 a person saw a related miss on the shown file. The daemon's journal showed returns to the session without a new read of that file. The window now shows the parked file immediately and checks it once the return settles and the preview is idle. Equal MIME and bytes keep the render unless the reply supplies a calibration. Changed content takes the ordinary install path. A passing visit, a busy preview, a view without a file node, a folder page, a canvas, the editor or an undrawn pane skips the check. The active session, a PDF page, a picture with a scale, a pending or failed scale save and a pane covered by a dialog also skip it. A failed save waits for an ordinary read of that file. A reconnect preamble suppresses checks across hosts. A queued ordinary read survives a disconnect, and an outstanding check keeps its slot after leaving the row. A return check never replays. Uncovering does not trigger a read, and a skipped file can stay stale until a later eligible return or cursor move. A lost preview event still has no recovery. Each eligible return transfers a large picture again. Cost over a real link is unmeasured. No person has used this change.

- **PREVIEW-REPLACED-FILE-TOLD-REMOVED** (files) [person] Seen in use on 2026-11-22 on v0.7.3. A person reported that edited Markdown stayed old. The daemon's journal showed the shown file replaced by git while its session was on screen, a listing of its folder and no read of the file after it; that the window was told a lone removal was reproduced separately. Each path's first dequeued event schedules a close 200 ms later. Directory hints go to the watch manager on dequeue, even during an earlier lookup. The lookup samples presence when it runs. A missing path or a child whose parent became a regular file is reported removed. An existing replacement is reported created if the burst included an unlink or a create. Later bursts publish in order. Each watcher holds up to 64 closed bursts, including the active lookup. A close at capacity performs no lookup for the arriving burst; it and the displaced oldest burst, whose lookup may already be running and is then discarded, each report a possible change that the window can fetch. Queueing and lookup share 200 ms from scheduled close. At end of input all remaining bursts are told with at most 200 ms of lookup waiting after EOF is observed. OS delivery, processing queued events and scheduling add latency. The window's part, a check of the shown file on a return to its session, is PARKED-ROW-PREVIEW-STALE's. Not built: a window told that it lost preview events does nothing for the preview (BUS-LOST-NO-RECOVERY). No person has used the fix.
- **INSTALL-JULIA-STARTUP-MOVES-PACKAGE-STORE** (distribution) [person] Closed by the landing that fixes it.
  A person reported on 2026-11-22 that on Linux, with 0.7.3 and previously 0.7.1, the installer reported the
  environments ready and the kernel failed to find package source. A Julia startup file redirected installation to
  another store. The kernel skipped that file and the checklist accepted the manifest alone. Install and repair now
  skip Julia startup files, and the final check looks up every manifest package's entry file for all three environments.
  A scratch repair with existing manifests filled the kernel-visible store on the next ordinary installer run.

- **IDLE-STATUS-PROBE-UNDER-LOAD** (capsule) [session] closed by the landing that fixes it, 2026-11-22, seen in one local gate run by the session that lands changes: `supervisor::lifecycle::a_status_probe_against_an_idle_supervisor_is_not_poll_bound` failed with one of its 20 probes at 57.9 ms against 50 and several at 10 to 19 ms, on a test server whose load was 35, on a change that touches the supervisor's loop; it passed on the same change at a load of 3.6. A review measured the change and its parent in turn on a second computer, pinned to 16 CPUs beside niced busy loops: no difference between them (a status exchange on a held connection 150.0 and 149.4 microseconds at the median), and both fail the rule under eight busy loops a CPU, the parent in 4 of 17 runs. What the test did not own: the row acceptor looks every 10 ms and the test idles 150 ms, a multiple of it, before each probe, so a dial lands on the acceptor's wake edge and any delay costs it one look, and a probe needs six or more thread wake-ups, all twenty of which had to pass. The test now allows two late probes of twenty; a status bound by the 100 ms poll passes that with a chance of about 2 in 10,000, so it still proves the wake. By that rule the review's runs were red in 0 of 170 at one to four busy loops a CPU and 2 of 34 at eight. No product code changes. Not done: the acceptor's 10 ms look itself, which costs a dial up to 10 ms (no entry asks for it).
- **UPDATE-MARK-WINDOW-ONLY-COMPUTER** (fe-ui) [feature] closed by the landing that builds it, 2026-11-22, the last part of the go-ahead UPDATE-STATE-NOT-SHOWN records: the update's mark was the word of the daemon on the window's own computer, so a window on a computer that runs no daemon of its own drew none. That window's own startup check (`rust/frontend/src/selfupdate.rs`) now tells each of its steps that has a mark as a state of the wire's one type, and the mark shows it where no daemon of this computer has spoken (distribution's contract, under Update; fe-ui's contract, `UpdateMark`). Limits that remain: the check runs once, at the window's start, so the mark is that run's last step for the window's life and nothing reads the disk again (a refused update stays yellow until the window closes, and an update a second window's start applied stays green in the first); ready there is not judged against the install as a daemon's is, since that judgment lives in the daemon's program, so a prepared update an installer run has outdated still reads ready and costs one extra start (from reading, not run); which step is told at which point of the check rests on reading, since no test runs the check against a release source. Not used by a person yet.
- **UPDATE-STATE-NOT-SHOWN** (distribution) [feature] closed by the landing that builds the window's mark, 2026-11-22. The maintainer asked that day whether a person can tell that a newer release was found and is being prepared in the background, and gave the go-ahead, for 0.7.4, for a standing mark in the window near the version and the same in `sotd status`; until then the only sign was one status-line notice held 10 s. Built in five landings: the state's one type and words (wire guarantee 16); the daemon's owner of it, agreeing with the pending pointer on disk (distribution's contract, under Update); the `UPDATE` column of `sotd status` and the `update` line of `sot-fe version`; the hello's field and the `update.state` evt (the server's guarantee 16, fe-net's contract); and the mark on the window's bottom border after the version stamp, this computer's own daemon's word (`update 0.7.4 found`, `preparing`, `ready: quit keeping sessions, then start again`, `not applied`, `updates off: install record unreadable`, shorter where the border is narrow; fe-ui's contract, `UpdateMark`), so it serves the window of every computer that runs a daemon, a hub's included. Left by that landing and built by the next: the mark on a computer that runs no daemon of its own (UPDATE-MARK-WINDOW-ONLY-COMPUTER). The 10 s notice stays through 0.7. Not used by a person yet.
- **REAPER-CHECK-READ-BEFORE-EXEC** (rows) [note] closed by the landing that fixes it, 2026-11-22, a red in a hosted run with no use behind it: the Linux `rest-0` shard of the Rust tests on main hit its 5-minute step bound with `support_checks::the_reaper_ends_only_a_process_that_names_this_envs_project_root` running, on a commit that changed no Rust. `Command::spawn` returns once the child's exec has released its parent, before the kernel has set up the child's arguments, so until the exec is over `/proc/<pid>/cmdline` reads as the parent's own or empty. The test spawned its stand-in daemons and at once had `end_daemon_of` read their command lines; on such a read the matching stand-in named no `--project-root`, so it was left alone with `Ok`, and the test's unbounded wait on it, a shell that loops for good, never returned. Reproduced in 44 of 300 runs on a 64-thread Linux computer, each hung run leaving the matching stand-in running, never signaled. Each stand-in, and the folder test's holder, now writes a line once its exec is over and the test reads it before any command line is read, and the wait on the matching stand-in is bounded (`support::BOUND`), so a reaper that leaves it alive fails with its answers; 2,000 of 2,000 runs pass after. The reaper's own read of a daemon told at its launch keeps the window (TEST-REAPER-LIMITS).
- **CODEX-IDLE-ROW-NOT-WOKEN** (messaging) [session] closed by the landing that fixes it, 2026-11-22. Sessions operating Codex rows saw it on 2026-11-21 and 2026-11-22: mail to an idle Codex row was filed and no wake followed, so the row read it only at its next turn. The wake skipped the kind before it read anything (`wake/mod.rs`, `run`), because a Codex row is never typed into. A Ready Codex row with unread directed mail is now asked once per unread episode through Codex's own queue, for the conversation its session named (`wake/codex.rs`; `ccx --queue`), with nothing typed into its terminal. Pinned by `comm_wake`'s five `codex` tests against a stand-in `codex` and by `comm::wake::codex`'s unit tests; what a live row still has to show is CODEX-WAKE-QUEUE-LIVE.
- **CHAT-PACE-TEST-READS-ARRIVAL-GAPS** (chat) [note] closed by the landing that fixes it, 2026-11-22. A hosted macOS run of the Rust tests failed once in `traverse_tests::a_pass_paces_its_reads`, on a commit that changed nothing in the chat: 46 ms between the third and fourth reads at a pace of 400 ms. The pace is between sends (`traverse.rs`, `Run::read`), and the test held each gap between arrivals at the fake to three quarters of the pace; an arrival late by the runner's scheduling shortens the gap to the next one, which the test does not own. The test now holds each arrival to its distance from the first (read `i` at least `i` paces less three quarters of one), which a late arrival can only lengthen, and prints every arrival when it fails. With the pace's wait removed from the product the test is red. Not shown: that the run's third arrival was late (the log has that one gap only); if the test fails again, its message has every arrival.
- **PREVIEW-WIDE-TABLE-ROW-WRAPS** (fe-ui) [note] closed by the landing that fixes it, 2026-11-22, found by its test, never seen in use: a markdown table's buffer is 10,000 px wide and wrapped a row wider than that into two or more drawn rows, while the walk reserves the table's place from its line count, so the rows past the first ran over the text below the place and the scroll clamp measured the wrapped width (9,998 px for a row of about 2,000 characters). The monospace advance on the second host makes that a row of about 1,200 characters at the default size and about 600 on a display of twice the pixels; the native fixture's rows of 985 characters reach it at a text scale of 1.25. A table's buffer now wraps no line (`Wrap::None`, set in `table_entry`). Pinned by `a_table_row_is_one_drawn_row_however_wide`.
- **RECENT-ORDER-LEAVES-SESSIONS-WITHOUT-AN-AGENT** (rows) [person] closed by the landing that fixes it, 2026-11-22, seen in use by a person (the maintainer reported that in the session strip's recent order a session with no agent never moved and sorted last, and that a new session started last). The order sorted by the work-state stamp alone, which a row whose session never joins does not have. Rows now says each row's last activity in the listing (`Workspace::active_at`, `workspace.list`'s `active_at`): the newest of its creation, the time its terminal last took typed input, and its work-state stamp; the window's recent order sorts by it. The input time is the capsule's (`row.status`'s `input_at`, recorded at most once in 10 s and kept in memory), taken into the row by its observer and told to the windows by the work-state poll. So a new session sorts first (behind any session stamped or typed into in its creation second or later; and a session someone else starts, another window or an agent, behind the session selected in the window when that one holds the first slot as the new session is listed, which it keeps: a session the window itself starts is sorted once with no pin at its create reply, so the selection does not hold it back), a session with no agent is placed by its creation, and typing into any session, by a person or by another session, moves it, at most 10 s of the computer's awake time behind (the pace's clock does not count sleep, so the first input within the pace after a wake can go unrecorded, and the next one after it is recorded). The default row keeps its creation across daemon starts, so one with an agent does not read as new after each. What a program prints does not count, and neither does mail filed to a session that nothing types into (MAIL-ALONE-MOVES-NO-SESSION, open). A row left running across the update that brings this is placed by its creation and stamp until its supervisor next starts, and a reboot or the last window's `Close` loses the input times; a second recorded while the wall clock was ahead holds its row first until that row's next recorded input or until real time passes it (rows' contract, Activity). No person has used it yet.
- **CODEX-STOP-HOLDS-SHORT-TURNS** (rows) [session] closed by the landing that fixes it, 2026-11-21. A session operating a Codex row saw the Stop hook hold two turns shorter than five minutes and report 9,999 tool calls over 166 minutes for each. The hook now measures the matching turn from its rollout with a jq 1.6-compatible filter. Either eight observed calls or five measured minutes qualifies. Unreadable call records and a full tail without a start yield labeled lower bounds. A full tail with only the other agent's record kinds or a conflicting Codex turn ID supplies no such bound. Pinned by the short-turn, threshold, partial-measurement, full-tail and jq keyword cases in `comm/tests/test-status-floor.sh`.
- **STUB-STEP-RUNS-SUITE-CLEANUP** (agents) [session] closed by the landing that fixes it, 2026-11-21, seen in one local gate run by the session that lands changes: the `sot-fe` chat suite passed its first two cases, then lost its whole work folder and failed every later case on a missing staged script; the same suite under bash 3.2 passed in that run, and a rerun passed. Six suites fork their stand-in daemon's steps (`nc`, then a watcher) under `set -m` while the suite's EXIT trap is set. A stop that reaches a just-forked step before bash resets the traps it copied runs that trap in the step, and the trap's cleanup removes the suite's work folder; measured on one computer, about half of subshells signaled at once ran the parent's EXIT trap, and none did when signaled 1 ms later. Now each of the six suites clears its EXIT trap on the `set -m` line and sets it again on the `set +m` line, and `comm/tests/test-rm-guard.sh` scans every suite that sets an EXIT trap for the pair (`trap_across_m`; red on the six before, with a synthetic offender and a clean case). The same harness closed its descriptor with `exec 3>&- 2>/dev/null`, which sends the suite's own stderr to /dev/null for the rest of the run (an `exec` of redirections alone is permanent), so the failed run showed no message from its later commands; the 12 such lines in the six suites are now `{ exec 3>&-; } 2>/dev/null`, and the scan's second rule (`exec_silences_suite`) refuses the form. Limit: the timing is reproduced only with a preloaded stall of the fork on one computer and is not a tracked test; `comm/tests/test-endpoint-gate.sh` is exempt from the scan because it stops its stubs only after they have shown they run their own code.
- **PREVIEW-TABLES-REBUILT-AT-EVERY-ARRIVAL** (fe-ui) [person] closed by the landing that fixes it, 2026-11-21, seen in use by a person on the 0.7.3 candidate: of one session among many, the window was slow to show it on every switch, and fast once another file had been put in that session's preview. A session had put a 62 KB markdown report of seven wide tables in the row's preview. The window kept one set of markdown table buffers and cleared it whenever markdown was not on screen, so every arrival at a session whose preview held large tables shaped every table of the file on the UI thread, in the one frame that draws every pane (216 to 223 ms for that report, a first frame of 263 to 265 ms against 1.1 to 1.6 ms for the frames after it), even while a full-height drawer covered the preview. Now sets are kept: a set the frame no longer shows is parked, newest first, within 200,000 bytes of rendered table text (the text the tables render to, box-drawing characters and padding included, not the markdown file's bytes). One file of the report's size (140,198 bytes of table text) stays warm beside the shown set, or any others totaling at most 59,802 bytes, and three such sessions stepped in turn are all cold; a document with more table text than the budget is never kept. A set is taken back only for the same table texts at the same font size and line height. A byte of rendered table text held 76 to 520 resident bytes in the measurements (the worst is padding), so the kept sets hold up to about 104 MB beside the shown set, which nothing bounds (PREVIEW-TABLE-PADDING-AMPLIFIES). A frame that shows no markdown drops the shown set (kept when within the budget); a covered preview (a full-height drawer, a maximized pane) builds nothing and keeps the set it holds and the tables' horizontal scroll, whatever its size. The first frame of an arriving row, and the first frame that shows tables again after a frame that showed none or covered them, shapes nothing when no set is kept: it draws every pane with the tables' places empty (the walk reserves each table's height from its line count, so nothing moves) and asks for the next frame, which shapes them. The font size is part of the key, so the tables now follow a text-scale step; before this landing the key ignored the metrics, so after a zoom the held buffers kept their old size and a step cost 2 to 5 ms, and now a step is one whole build (costs in PREVIEW-TABLES-FIRST-VIEW-SHAPES-ALL). Measured on release builds on the second host: on the report, the table stage of a return took 5 to 12 microseconds and its first frame 3.6 to 4.1 ms (the document's own text work, which the next frame does not pay), where the parent's first frame took 222.5 ms; on a synthetic page of seven tables (103,530 characters of table text) in the native fixture, a return 1.3 ms, an arrival or an uncover with none kept under 1.1 ms with no table drawn and the next frame 143 to 154 ms with all seven, and an uncover with the set kept 1.4 ms; on a synthetic page over the budget (227,640 bytes of table text), uncovering a full-height drawer 1.3 ms with all ten tables drawn, scrolled as they were. Left: shaping every table of a page that has no kept set is still one frame, and what a person sees depends on how the page came. What a person sees then, by path (a page restored with no kept set, a reply, an uncover after a change under the cover, a text-scale step), and the costs, are in PREVIEW-TABLES-FIRST-VIEW-SHAPES-ALL. Pinned by `a_set_left_is_taken_back_for_the_same_sources_and_metrics_only`, `the_sets_kept_stay_within_the_budget_oldest_first`, `a_set_is_charged_its_rendered_bytes_whatever_it_holds`, `the_real_budget_keeps_a_set_at_it_and_drops_one_past_it` and the native fixture `a_row_of_wide_tables_arrives_without_shaping_them_in_its_first_frame`.

- **CHAT-SWITCH-RELOAD-TAKES-A-SECOND** (fe-ui) [person] closed by the landing that fixes it, 2026-11-21, seen in use by a person on the 0.7.3 candidate (the maintainer reported that the Slack pane took a second longer to reload when switching session). Not a regression. For an arrival no other window holds, the window's first `chat.watch` is answered `pending` while the hub reads the channel's page from Slack (read from the daemon's code; the hub's log does not show that read, only the window's own `chat.history` reads, 238 to 306 ms in eight of ten (437 ms once on the first day, 1,507 ms once on the second, the first read after the hub's chat restarted), and, on the day he saw it, that the first of them started about 1.4 s after the switch). The window asked again at 250 ms and then only at 1 s, so when Slack took longer than about 250 ms the second ask lost the race and the window waited 750 ms more for a snapshot the hub had held since about 0.3 s after the first watch (inferred from the window's own read: the hub's snapshot read is never logged): the channel's messages were current about 1.7 s after the switch (1.4 s to the window's own read, 0.3 s for it). On the earlier day, with reads of 238 to 250 ms, two of four arrivals fit a read at the second ask (or a channel another window held) and two the third, as the timings read; the drawer was empty meanwhile except for the last two channels shown. Two landings. The first replaces the two paces by one that grows: an ask after a quarter of the recovery's age at the last one, at least 100 ms and at most 5 s, and no ask while the last one's reply is awaited (`ChatOwner`, `Watch::pace`), so a snapshot the hub holds N after the first watch is read within the largest of 100 ms, a quarter of N and one round trip of the link, to the 20 s the window gives it (a prediction of about 1.05 s from the switch instead of 1.7 s for a 300 ms read, not yet measured in use); it costs at most 12 asks in the first 2 s and 23 in all, the last at about 22 s (fewer on a slow link), where it was 3 in the first second and 7, and the instant the title first says `not up to date`, 26 s when the first admitting answer came before the old 6 s ask, is now 25 to 30 s by how the replies come. This one draws the row's last messages at the first frame: `RowChannel` remembers each recent row's last mapped answer (host and row id, at most `PARKED` rows), and until the row's resolve is answered the drawer draws the owner's parked records of that channel under `reading…`, sending nothing for it (the owner has no watch for it, and a post, a file's post and a picture's open are refused meanwhile, while typing is not held: a key begins the draft in the channel drawn); the owner parks eight channels, each its newest 100 records (at most 25 MiB, from chat's 32 KiB record bound), where it parked two of up to 256. Pinned by `a_row_switched_back_to_draws_its_last_records_on_the_first_frame`, `an_answer_that_is_not_the_remembered_channel_removes_the_drawn_records`, `the_remembered_answers_are_bounded_and_keyed_by_host_and_row`, `a_row_drawn_before_its_resolve_is_answered_sends_nothing_for_its_channel`, `a_post_key_for_a_row_the_frame_has_not_followed_posts_nothing`, `typing_at_the_first_frame_begins_the_draft_in_the_channel_drawn`, `the_title_names_the_channel_a_draft_is_typed_into_before_the_answer`, `a_draft_typed_at_the_first_frame_posts_to_the_rows_target_once_the_same_channel_answers`, `a_key_for_another_row_never_begins_a_draft_in_the_drawn_channel` and `the_parked_store_holds_eight_channels_of_their_newest_hundred`. Unproven and left: no person has used either landing, and the first frame is unmeasured on the hub; the hub drops a channel's model when nobody watches it, so each return still costs one Slack read; the window reads the same page a second time after the hub's snapshot (`chat.history` repeats the hub's read); messages edited, deleted or written while the row was away show as last seen until the snapshot is read again, and a row paired again while away shows its old channel for the debounce and one resolve round trip; a reader who had paged back loses the older pages on return, and a parked channel trimmed to 100 loses the records the Slack plan has hidden since they were held (it moves with time), which the next page then says (`your Slack plan hides older messages`); the window has no deadline for the unconfirmed state (it ends at the answer or a link change); a seeded channel name outlives a rename in Slack under a hub that never names the channel; a row the listing closed inside its first frame is still named by the title, the foot and a typed key until the next frame (`Wanted.unconfirmed` is a second copy of the remembered answer); after an answer for another channel the foot names a kept draft's old channel by its id; the daemon tells a connection nothing when a pending snapshot completes, which is why the window asks on a clock.

- **LOCAL-GATE-OMITS-ITS-SCOPE-SUITE** (distribution) [note] closed by the landing that fixes it, 2026-11-20, from two hosted reds the local gate had passed (2026-11-19 and 20; the second after a release candidate was cut from that commit): `scripts/tests/test-rc-gate-scope.sh`, the suite that proves the scoped gate's own lists, ran only in the hosted checks job. The local gate now runs it as one of its parallel shell jobs (`rc-gate.sh`): in every whole run and every widened one, and in a scoped run whose paths yield the piece `gate scope-suite` (`gate_suite_pieces` in `lib-gate-scope.sh`: any `rust/<crate>/**/*.rs` or crate `Cargo.toml`, and any file under `scripts/tests/`); not for a docs or Julia change alone. The job is a shell job under the gate's `env -i` environment, so none of the run's `RCG_` variables or its scope reach the suite's own runs of `rc-gate.sh` (the job's `PATH` still leads with the gate's tool folders, which is where the suite's git comes from); the suite in a fixture meets a stand-in for itself, so it never starts itself again; the job's 1200 s bound is the gate's ordinary one, and its failure is the run's (`ALLDONE FAILED`, the suite's key in the summary). Pinned by rows of the suite's path table and by the fixture cases `sg1` to `sg3`. Limits: the suite run alone from a shell inherits the shell's `RCG_` variables (the gate's `env -i` job does not); the inner runs of `rc-gate.sh` meet a stand-in for the suite rather than the suite; the suite takes about 50 s alone, and a whole run of the gate with it took the same 7 minutes as the run before it; a Rust change of any size now pays that job, in parallel with the others. The hosted step stays.
- **WIN-ESCAPE-CASE-FILE-CRLF** (wire) [note] closed by the landing that fixes it, 2026-11-20, a red in the hosted Windows run on the commit that added the test, no use behind it (`escapes::tests::the_random_cases_are_what_the_grammar_gives_and_cutting_at_the_held_tail_never_splits_a_sequence`: "escape_random.tsv is stale"): the test compares the generated case file byte for byte with what it makes with `\n`, and a Windows checkout wrote the file with CRLF. `.gitattributes` now keeps both terminal-escape case files at LF on every system, as it does the golden files. Not run on Windows before this landing: the hosted Windows job is its proof.
- **GATE-SCOPE-LIST-MISSES-ESCAPES-TEST** (distribution) [note] closed by the landing that fixes it, 2026-11-20, a red in the hosted checks job on the commit that added the test (`test-rc-gate-scope.sh`: the tree-reading list did not hold `rust/protocol/src/escapes_tests.rs`, which reads the REPL child's case files from outside its crate): a scoped run for a change to those case files would not have run the wire's tests that read them. The list has the row now, under the piece `julia/repl` paths yield.

- **WIN-ATTACH-TEST-LINES-VIEWERS-UP-FROM-THEIR-ENDS** (capsule) [note] closed by the landing that fixes it, 2026-11-19, a red once in a hosted Windows run, no use behind it (`windows_only::attach_mid_stream_snapshot_reproduces_reference_screen`: the late viewer's bytes were not the tail of the reference's): the test stopped reading the reference viewer a second after the late viewer went quiet and compared the two streams from their ends, and that time the reference had not yet received the run's last bytes (the pseudoconsole's closing sequences, which the late viewer had), so the ends did not line up. Both viewers are sent the same frames by one call, and a watcher's attach makes no call into the pseudoconsole. The test now publishes an end-marker frame through the same fan-out after the run returns, reads each viewer to it, compares frame for frame and prints each viewer's delay to the marker; a lost, gained or reordered frame still fails it. It compiles for Windows on Linux and passed once on hosted Windows before it landed.

- **CHAT-FILE-POST-TEST-SHORT-DEADLINES** (chat) [note] closed by the landing that fixes it, 2026-11-19, a red once in a hosted run, on a macOS runner, no use behind it (`only_the_share_can_be_unknown` got `Refused("timeout")` for the `noid` case, which hangs nowhere): the test gave every step of a file post a 300 ms deadline so that its `hang` cases would end quickly, which assumed that the ask (a read), the upload (a transfer) and the share (a post) each answer inside 300 ms; a slow computer's round trip over that was a timeout before the share was sent. Forced by delaying the `noid` ask 400 ms in the fake (red 20 of 20 on the old test). The test now builds an `Api` per case with the short deadline on the step that case hangs at alone and 10 s on every other, and each case is held to an elapsed bound, so a slow step is slow and never a timeout, and a deadline wired to the wrong step is red. The same assumption was found in four more places, two by a review that forced a stalled answer: `chat_secrets_stay_inside_daemon_boundaries` (the 400 ms bound on the answered `malformed` and `redirect` requests; now only `hang` has it) and the channel reads' shared wait in `the_reads_of_the_channels_an_app_cannot_read_end_at_their_bound` (400 ms, now 1 s); the names deadline of two name tests (400 ms, now 1 s) and the read deadline of `an_oversize_page_halves_and_is_read_again` (400 ms, now 1 s in its "too slow" runs, an ordinary one in its flood runs). Those last three, and the channel reads' wait, are widened and not freed of the clock: one deadline covers the hung step and the answered ones by design, so the answered steps must still finish inside 1 s (a lookup takes about 44 ms here, 20 times under it; unmeasured on a slow runner).
- **CHAT-MAIL-TEST-INBOX-SWAP-GAP** (chat) [note] closed by the landing that fixes it, 2026-11-19, a red once in a hosted run, on a Windows runner, no use behind it (`an_unreadable_inbox_at_start_files_nothing_until_it_reads` found post 1 filed again): the test made an inbox unreadable by a directory in its place and made it readable by `remove_dir` then `write`, which assumed no reader looks between the two calls; between them the inbox is absent, an absent inbox reads as empty (`lines_from` skips a file that is not found), and the first pass, finding no record of post 1, filed it again; the skip of an inbox listed and then gone was itself a fault of the product, found on 2026-12-18 and closed as INBOX-READ-SKIPPED-A-VANISHED-INBOX. Forced by a 500 ms pause between the two calls (red 20 of 20 on the old test). The start's read is all or nothing (it fails at an inbox it cannot read and keeps nothing across tries), so the test now makes two inboxes unreadable, the one holding post 1's filing and a second, restores the first in the same two calls while the second is still unreadable (a read in the gap still fails whole), and one `remove_dir` of the second makes every inbox readable at once. It keeps every pin of the old test, among them that an inbox that failed and then reads has its content counted (a mutant that drops it is red 20 of 20), and is green with a 500 ms pause in the gap, 20 of 20.
- **EDIT-KEY-RESHAPES-WHOLE-FILE** (fe-ui) [note] closed by the landing that fixes it, 2026-11-19, measured by a review, not seen in use by a person: in the preview's edit mode a key that changed the text, the selection's range or the footer's words shaped the whole file again (about 500 ms per key on a 5,000-line, 465 KB file in a release build). The selection is now drawn as bands under the rows from the index, not as colored text, so a selection step shapes nothing (the visible change: a dim gold band of the edit view's own, (61, 59, 37), where the selection was amber text, the edit text reading 7.98 : 1 over it and the band 1.75 : 1 against the ground, and the cursor's bar opaque in the text's color). An edit brings the shaped buffer to the text in place: one record of what the text's changes were (`EditBuffer`'s `Change`, folded from every splice, an undo or a redo told by the two texts' common start and end), turned into lines by the one line-end rule (`buffer::line_change`), replaces only those lines and the footer's when its words differ (`replace_buffer_lines`, a third door into the shaper in `render/text.rs` under the same rule and the same clippy group), and cosmic-text shapes only lines with no cached shaping; the index is built again from the cached layout (0.44 ms). Measured on a 5,000-line file of about 90 characters a line, release build, on a second computer: a typed letter, Backspace, Delete, Enter, a paste of one line, an undo and a redo each under 1 ms from the key to a buffer ready to draw (845 to 870 ms before), a selection step under 0.001 ms (about 870 ms before). What remains: a key shapes the whole line it lands in, so a file of one long line is as slow as before (853 ms a key on a 446 KiB line, measured by the review; EDIT-KEY-RESHAPES-A-LONG-LINE), and a key's cost still grows with the number of lines, about 0.1 µs a line (5.5 ms at 50,000 lines), from the index's rebuild and the shaper's walk of every line. A walk of 1,000 random keys, with reloads, width and scale changes and restored edits among them, holds the in-place buffer equal to a fresh whole-text shaping and the bands to the selected glyphs, and per-thread counts pin the lines each key shapes. The whole-text shaping stays for opening an edit, a reload, a zoom and a row's restored edit. Unproven: no person has used it, and the paint of the bands rests on reading.
- **CHAT-WATCHERS-TOLD-BEFORE-THE-CHAT-IS-OFF** (chat) [note] closed by the landing that fixes it, 2026-11-19, a red once in a hosted run, on a macOS runner, no use behind it (`the_chat_is_off_with_its_code_before_a_watcher_is_told_the_service_ended` failed its last round of 60: `Stopping` where `Failed("wrong_app")` was required): when a service ended on its own, the owner waited 1 s (`2 * STOP_WITHIN`) for the chat to read off with the code before telling its watchers, and the stop it had begun runs on a task of its own whose join of the listener alone may take half of that; a stop that took longer than the rest of that second (by how much in the red run was not measured) told the watchers while the chat still read `Stopping`, and a window's Chat drawer then showed `reading…` where the Connect step belongs, until a later watch was refused (within about 5 s of the stop's end). The wait is now the stop's own bounds and `STOP_WITHIN` more (`MAIL_END + 2 * STOP_WITHIN`), and the test holds the stop at a hold point (`chat.unit.off`) past the old bound instead of running 60 rounds: red every time without the longer wait. In use since 2026-11-17 (the rule's landing); not seen by a person. A stop that outlasts the new wait (about 16 s) still tells its watchers early, with the same recovery and a log line; while a stop hangs, the watchers now hear nothing for that long.

- **CHAT-MENTION-NOT-A-MENTION** (chat) [person] closed by the landing that fixes it, 2026-11-19, seen in use by a person (the maintainer reported that an `@person` mention in Slack did not work) and by a session asked to post "@name" and a message, which posted the literal text: the daemon escaped every post's text and sent no mention. The daemon now links each `@name` of a post, a thread reply or a file comment, from a person or a row, to a member of the post's own workspace by the rule of chat guarantee 35 (a whole name, display or real, beats a first name; a longer whole name wins only when it is a shorter one plus further words; one member with that first name links; anything else is several members, with the members named), from a `users.list` walk under the bot's `users:read` scope (no new scope), kept 10 minutes, at most ten pages, read within the 10 s names deadline; every mention made is told in the reply's optional `mentioned`, each member's names cleaned of quotes, marks drawn like them and invisible characters and put in double quotes, every entry ending with the account's handle and each list with its count, so no name a member chooses can forge the report, and a name with no member or several, or a list unread or too large, stays text and is named in its optional `unlinked` (the window's status line and `sot-fe chat post` print both, and the skill tells the agent to read the mentioned names back); a person's `@here`, `@channel` and `@everyone` notify and a row's never do; nothing typed reaches Slack unescaped (chat guarantee 35, `rust/chat/src/mention_tests.rs`). What the rule cannot prevent, each shown by `mentioned`, is stated in the contract and the manual (a first name typed for someone outside the workspace or for a member whose first name is only in their display name, a name that is another's plus further words, a following word that completes a longer name, a whole name equal to another member's first name, a rename within 10 minutes); a post whose answer was lost reports no mentions (CHAT-MAY-EXIST-NAMES-NO-MENTIONS). Used: the maintainer posted a mention from the Chat drawer of the 0.7.3 candidate on 2026-11-20 and reported that it works, and that a poster has to remember the name's exact spelling (CHAT-MENTION-NO-AUTOCOMPLETE). In the tests the fake Slack stands in for `users.list` and for how Slack renders `<@U...>` and `<!here>` in a post made with a user token or the bot's token.
- **EDITOR-TESTS-OUTRUN-THE-MAC-SHARD** (fe-ui) [session] closed by the landing that fixes it, 2026-11-19, seen by a session reading the hosted run of the editor's landing (the macOS 26 and macOS 27 jobs of one test shard ended at the step's 5 minutes with every test passed; three editor tests each ran past 60 s there): the editor's test harness made a font system for every text of its exhaustive tests (about 1,800 of them) and re-shaped the text at every read of the cursor's place, which the window itself no longer does for a motion. The exhaustive tests now give one harness each text in turn, and the harness re-shapes only when the window would. The editor's tests take 4 s where they took 23 s on one Linux computer (16 s against 55 s on one thread); the time on a hosted Mac is not measured before the landing's own run.

- **EDIT-DISCARD-SHOWS-FILE-BEFORE-LAST-SAVE** (fe-ui) [note] closed by the landing that fixes it, 2026-11-19, found by a review's probe of the edit's key path, not seen in use by a person: discarding an edit with the prompt's confirm key closed it through `DiscardAnswered`, whose window arm fetches nothing, where `Closed` (Escape on a clean buffer) fetches the preview again "so it reflects content saved during this edit session". So after a save, more edits and a discard the preview showed the render from before the session until something else fetched it, stale by every save. It was so in v0.7.2 (`git show v0.7.2:rust/frontend/src/ui/preview/editor/state.rs`, the confirm key returns `DiscardAnswered`) and in the code before the refactor 856c1262d, which cleared the edit and fetched nothing. The confirm key now returns `Closed`; a fetch asks for the file as it is, and cannot show text older than the save, which an installed copy of the saved bytes could not promise to render as the preview does. Pinned by `discarding_with_the_confirm_key_closes_the_edit_as_a_clean_escape_does`; the window's `Closed` arm is as it was.

- **EDIT-FIRST-FRAME-READ-ONLY-AFTER-DRAWER** (fe-ui) [note] closed by the landing that fixes it, 2026-11-19, found by a review's probe, introduced by the same branch's guard against shaping an edit for a pane with no width: switching to a row with an edit open, from a row with none, under a full-height drawer left the edit with no shaped text, and the first frame after the drawer went decided what the pane shows before it fitted the edit buffer, so it drew the read-only file while the editor had the keys (a key typed there went into the buffer unseen) and asked for no other frame. The frame now lays the pane out and fits the edit buffer before it decides (`State::frame_shows`); pinned by the native fixture `an_edit_footer_says_what_the_edit_is`, red with the old order. Never in a release.

- **EDIT-DISCARD-PROMPT-NOT-DRAWN** (fe-ui) [note] closed by the landing that fixes it, 2026-11-19, found by a review's probe of the edit's key path (a test harness over `Editor`, comparing the drawn footer with a fresh shaping), not seen in use by a person: Escape on an edit with unsaved edits raised the discard prompt (`confirm_discard`) but `editor_key`'s arm for `ConfirmDiscard` and `DiscardAnswered` re-shaped nothing, so the footer kept "modified · save · discard" and never showed "DISCARD UNSAVED EDITS?", and the next key answered a question nobody saw (any key but the confirm key keeps editing; the confirm key discards); the dismissal drew nothing either. It was so in v0.7.2 (the arm is empty there, `git show v0.7.2:rust/frontend/src/ui/preview/editor/keys.rs`) and in the code before the refactor 856c1262d of 2026-10-26, where the Escape arm raised the flag and returned after a redraw request with no re-shape; the version that last drew it, if any, was not looked for. Fixed by one rule for every outcome (`apply_editor_outcome` re-shapes if owed, `Editor::needs_reshape` knowing the prompt, the stale banner and the unsaved edits), a landed save's reply doing the same (its footer said modified until the next key), and the frame's own check; pinned by `an_edit_footer_says_what_the_edit_is` (a native fixture, red with the old behavior) and `escape_on_an_edited_buffer_draws_the_discard_prompt_and_any_other_key_takes_it_down`.

- **EDITOR-UP-DOWN-BY-PARAGRAPH** (fe-ui) [person] closed by the landing that fixes it, 2026-11-19, seen by the maintainer, who asked that Up and Down in the editor move by the editor's lines, not to the beginning or end of the paragraph: in the preview's edit mode Up and Down moved by the file's lines, so in a wrapped paragraph they left it. Up, Down, PageUp and PageDown now move to the row above or below on screen at the nearest place to the column, kept across shorter rows (`preview/editor/rows.rs`, read from the rows the window draws, with no shaping of its own), and the view follows the cursor (`ShapedPreview::follow`). The cursor is a bar the render pass draws over the text, no longer a `█` in it, so it cannot move a wrap. A CRLF file is walked by rows and a CRLF is one cursor position, so a selection never cuts a line end; the lines of the body are the lines the shaper makes (a CR-only file, or a final lone CR, included), by one function for the buffer and the row index; the bar is drawn on every row, right-to-left text included; a step onto or off a row of right-to-left text, or in a buffer that is not the body's text, goes by the file's lines for that step only. The bar is whole at the first column and clipped as its text is vertically, the view never flips in a short pane, the rows a key reads are built once per shaping and named by the text's revision, and the frame lays the edit buffer out again for a new pane width (shapes it again for a zoom); a motion with no selection shapes nothing (EDIT-KEY-RESHAPES-WHOLE-FILE keeps the rest). Built and tested with simulated text only (a walk over fifteen kinds of text); no person has used it.

- **SCOPED-GATE-SKIPS-TREE-READING-TESTS** (distribution) [session] closed by the landing that fixes it, 2026-11-19, seen by a session operating the gate (a frontend landing passed its scoped local gate and reached `main` red on a platform test that reads every crate's sources, REPL-COLOR-SCAN-CUTS-AT-A-TEST-ATTRIBUTE): a scoped run selected only the changed crate's tests, and a path a Rust test reads from another folder (a docs page, the comm library, a launcher script) selected only its own shell or Julia piece. A path now also yields `tree <name>` pieces (`gate_tree_pieces` in `lib-gate-scope.sh`), and `rc-gate.sh` runs the tests of `gate_tree_tests` for them (platform's `test_scan`, capsule's guards, and the readers of docs, `comm/`, `agents/`, `julia/repl`, `scripts/` and the logo) whatever crates were selected; a filter that matches no listed test fails. `test-rc-gate-scope.sh` fails on a Rust file that walks the workspace or reads outside `rust/` and is not listed. Limit: the search knows its forms of reader (`scripts/CLAUDE.md` lists them and the manual step for the rest); a reader only a Windows run executes is covered by the hosted Windows run alone.

- **REPL-DRAWER-PROGRAM-COLORS-DROPPED** (fe-ui, sidecars, wire) [note] closed by the landing that fixes it, 2026-11-19, part of what the maintainer asked for (that the REPL's color scheme match Julia's canonical colors), not built by REPL-DRAWER-COLORS-NOT-JULIAS: the labels of `@info`, `@warn`, `@error` and `@debug`, and any color a program prints, showed uncolored in the REPL drawer, because the row's Julia ran with its streams on pipes and no color and the window stripped terminal escapes. Color now follows who asked for the eval, by a flag on the request: the window's own `repl.eval` and `repl.run_file` carry `color: true`, and the REPL child prints that eval's stdout and stderr through `IOContext`s that say `:color => true`, makes its error message and its shown value with color, and never ends a frame inside an escape sequence (a tail an unfinished sequence leaves waits for the rest for at most 4096 bytes or a tenth of a second of the program's quiet). An eval another program sends (`repl.execute`, `sot-fe repl eval|run`, `run --fresh` included) carries no flag and runs as before, the stack its code prints included (every frame and signature, which the choice appears in none of), so what an agent reads is unchanged. A window says in its hello that it reads terminal escapes (`reads_terminal_color`); the daemon sends every other connection, an older window included, the same frames with every whole escape sequence taken out and any other ESC as a space, so it is sent no ESC byte (pinned against v0.7.2's own cell rule). The drawer reads SGR into cell styles through the Terminal drawer's color map (`drawer/repl/sgr.rs`), carrying a color across the frames of a stream and never across streams or evals, honors erase in line (erased cells are spaces in the base style, never a selected background) and cursor to column 1, drops every other sequence (a string a stray opener leaves unfinished is text, every line in it kept), and wraps by styled run; the grammar for escapes is one linear function in `sot_protocol::escapes`, bounded at 4096 bytes a sequence, shared by the window, the daemon and the child's tests, and a line a `\r` sent back costs what is written to it. Limits (the manual's list, `docs/src/guide/repl.md`): a tab is one space and every other control character a space; a cursor move other than to column 1 does nothing, so a program that moves up shows its redraw as new lines; a wide glyph and an accent written as its own mark are one cell each in a row a `\r` has sent back; erased cells are plain; underline, italic and conceal are not drawn; no selection or copy; also: the stack under an error's message is drawn without module or argument colors; user code in a person's eval sees its `stdout` as an `IOContext`, not a `PipeEndpoint`, and `get(stdout, :color, false)` is true; a value whose `show` prints other text when given color reads that way in the drawer; a sequence a program splits across two writes more than a tenth of a second apart reaches an older window as two halves, each cleaned; built and measured on simulated text and a Julia 1.13 child, not seen by a person.

- **REPL-DRAWER-ONE-ROW-PER-WRITE** (fe-ui) [session] closed by the landing that fixes it, 2026-11-19, found by the review of the drawer's colors by probes with the real child, no person: the drawer drew each frame of output on a row of its own, so `print("a"); print("b")`, a `Pkg` status line written in pieces and a progress meter's repaints each showed one row per write where a terminal shows one line. The drawer now continues the line a stdout or stderr write left open with the next write of the same stream (one run, read write by write by a reader the window keeps for it, and cut again only in the line it is in), so those are one row each and a `\r` repaint, erased by `ESC [ K` as a meter sends it, overwrites the row it repaints (a meter that redraws several lines by moving the cursor up, as ProgressMeter's `showvalues` does, draws each redraw as a block of new lines, since the drawer does not move the cursor); any other frame between ends the line, so output of the two streams interleaved shows each write on its own row as before. Limits: a line the program holds open past 64 KiB characters goes on in a row of its own, which nothing marks; a write that ends a line ends its run, so the start of a title or a link written with a line break, whose end comes more than the child's hold (0.1 s, 4096 bytes) later, shows the start as text, where a terminal would swallow the string through its end (the other order, the wait before the line break, is one line with the title taken out; an agent's eval cut where its pipe was shows the same text; an older window shows the same text); built and measured on simulated frames and the child's pieces, not seen by a person.

- **REPL-DRAWER-STACK-ROW-CLIPS** (fe-ui) [note] closed by the landing that fixes it, 2026-11-19, found by the review of REPL-DRAWER-CLIPS-LONG-LINES, never reported by a person: a stack frame's `at fn (file:line)` row was cut at the pane's edge. The error's message lines and its stack frames are now logical lines of one cached set of rows, a stack frame's runs keep their styles across the cut and its continuation rows sit four cells in, under the `at`, and a reader inside a stack trace stays on the same frame through a resize.

- **REPL-DRAWER-CLIPS-LONG-LINES** (fe-ui) [note] closed by the landing that fixes it, 2026-11-19, found by the review of REPL-DRAWER-COLORS-NOT-JULIAS, never reported by a person: the REPL drawer cut a line longer than the pane at its edge, so the end of a long error, a value, a line of output or the line being typed could not be read in the drawer. A line now continues on the next row at the pane's width in whole cells (`drawer/repl/wrap.rs`), cut by cell and by grapheme cluster as ratatui's buffer draws them, never in the middle of a flag or a family emoji; typed code's continuation rows, in the log and in the live input, sit under the code, the cursor on the last row (on a row of its own when that row is full), the input's height counting its wrapped rows up to the drawer's cap, and the scrollback gives up what the input takes. A scrolled-up reader stays on the same text through a resize, anchored by the source of the view's bottom row. The drawer also rebuilt every row of the whole log on every redraw (12.7 to 14.7 ms for 10,000 lines of 200 characters in a release build); the wrapped rows of each text frame are now cached (a second copy of the text, about three times its size), so a redraw that changes nothing takes 1.7 to 3.5 ms and a new width re-wraps the log once (17 to 26 ms for ASCII text, on loaded machines; 54 to 61 ms when each line holds a non-ASCII character; later cut to 7 to 9 ms and 23 to 27 ms by the run-based wrap, see REPL-DRAWER-PROGRAM-COLORS-DROPPED). Every row the drawer builds goes through the one cut (the origin marker of another session's run, the browser link, the image caption and the notes among them), and, since REPL-DRAWER-STACK-ROW-CLIPS closed, a stack frame's row. Limits: the drawer has no selection or copy (REPL-DRAWER-NO-SELECTION-OR-COPY); a pane no wider than its prompt does not wrap that prompt's line; built and measured on simulated logs, not seen by a person.

- **SOT-FE-CHAT-WORDS** (agents) [note] closed by the landing that fixes it, 2026-11-19, by reading and confirmed on the stub daemon of `agents/tests/test-sot-fe-chat.sh`: `_chat_resolve` in `agents/sot-fe/sot-fe-chat.sh` had no arm for the daemon's `unconfigured` state, so a hub where no Slack workspace was ever connected printed `refused invalid the chat's configuration does not map this session's project`. It now prints `refused unconfigured <words>` by the daemon's reason (`not_connected`, `tokens_refused`, `wrong_app`, `start_failed`, any other); the exit code (2) and every other word are unchanged (test: `case_a_resolve_that_maps_nothing_posts_nothing`). The exit-3 words, which ended "read the thread first" (no verb reads a channel), now end "ask the person to look in the channel", in the script, its suite, `agents/CLAUDE.md` and both `sot-comm` skills.

- **CHAT-POST-HARD-TO-FIND** (agents) [session] closed by the landing that fixes it, 2026-11-19, seen by a session operating the product: asked by the maintainer to put a name and a message in its Slack channel, a session needed about eight tool calls to find `sot-fe chat post --stdin`, which then worked. No skill's description had a trigger for such an ask; the only mention of the verb was a table row in `sot-comm`. A skill of its own, `sot-chat-post` (`agents/claude/sot-chat-post/` for Claude rows, `comm/adapters/codex/skills/sot-chat-post/` for Codex rows, byte-identical and pinned so by `agents/tests/test-skill-copies.sh`; the installer's directory walk installs both, so no installer list names it, though the manual's install page lists the installed skills and the uninstall line by hand, now updated), carries the asks' words in its description ("post this in your Slack channel", "send this to the channel", "slack this to the channel") and in its body the one route (text on standard input), a thread, a file, the exit codes, what each no-channel refusal prints, that the verb posts only to the row's own channel and publicly (another channel or a direct message is refused by the skill, not posted to the project's channel), and what an `@name` does (CHAT-MENTION-NOT-A-MENTION). Built and not seen: no session has yet been asked in plain words with the new layer installed; that Claude Code and Codex show the description to the model unasked is theirs, not proven here.

- **FULL-DRAWER-HIDES-ITS-ANSWERS** (fe-ui) [note] closed by the landing that fixes it, 2026-11-19, found by the review of the cycle's landing by probes, never seen in use: a full-height or maximized drawer shows the status line on its own top border (`ChromeView::border_status`: the words from the end of the title to the next pane, cut with `…` and lost after their 10-second hold), and only an answer that is the preview ends what covers it, full height and maximize alike, decided by what was drawn (`State::reveal_preview`): a chat picture's original asked for and its arrival, and `Primary+u`, which shows the covered preview and posts nothing on that press (and with no preview pane in the layout says so and posts nothing). A first fix that ended full height at any word a key wrote was not landed. Built and pinned by view tests and the native fixture `a_full_height_drawer_shrinks_only_for_an_answer_that_is_the_preview`; no person has used it; in a layout with no preview column nothing is uncovered and the post key posts as before, and the border's words take the room from the title beside the agent pane (a first round-4 version refused the post and lost the words there); a preview column too narrow to lay out still gets "it shows now"; the manual says a layout with the column left of the agent under 2 cells wide has no full height.

- **WIN-CIM-LISTING-30S** (sidecars) [note] closed by the landing that fixes it, 2026-11-19, a red twice in hosted Windows runs, no use: `the_command_line_observer_rejects_a_deliberate_leak` ran past its 30 s bound on the whole-table `Get-CimInstance Win32_Process` listing; the test's Windows tree reader and command-line reader (`repl/tree_argv_tests.rs`) now use the daemon's in-process Toolhelp snapshot and per-process handle read (`comm::registry::ancestors`), with no PowerShell or WMI; on a hosted Windows run of the change the test passed (once in each of the two binaries that hold it); that one run does not prove the timeout gone, which showed in two runs of many.

- **REPL-COLOR-SCAN-CUTS-AT-A-TEST-ATTRIBUTE** (fe-ui) [session] closed by the landing that fixes it, 2026-11-19, seen by a session reading a hosted run (the platform crate's `no_scan_cuts_a_file_at_its_first_cfg_test` failed on Linux, macOS and Windows on a branch that held the REPL drawer's colors): the colors' source scan (`a_color_at_a_use_site_is_not_in_the_drawers_table`) cut each scanned file at its first test attribute, which the platform's scan check refuses because code below a mid-file test module is then never read. It now uses `sot_platform::test_scan::without_test_modules`, as the other source scans do. The colors' landing reached `main` red on this check: its scoped local gate ran the frontend's tests and not the platform's, whose scan check reads every crate's sources.

- **REPL-DRAWER-COLORS-NOT-JULIAS** (fe-ui) [person] closed by the landing that fixes it, 2026-11-19, seen in use by a person on Linux (the maintainer asked that the REPL's color scheme match Julia's canonical colors): the REPL drawer drew `julia> ` light cyan and not bold, a value light green, stderr red, an error's message light red with no `ERROR:` and a stack frame dim gray, none of them Julia's. Every color the drawer chooses is now in one table (`drawer/repl/colors.rs`), from Julia 1.13's own source: `julia>` bold green and `pkg>` bold blue (the live prompt, its cursor and the scrollback), typed code, stdout and a value in the terminal's own color, an error as bold light-red `ERROR: ` and its message in the terminal's color, and a stack frame's function bold (except `top-level scope`) with the rest light black, not dim; the named colors map to RGB as the Terminal drawer's do (ui/CLAUDE.md, `presentation::tests`, `colors::tests`). One departure on purpose, not the maintainer's word: Julia's REPL prints stderr in the terminal's own color, so a log read back later cannot tell it from stdout, and the drawer keeps stderr gray (ANSI 7), a color Julia's REPL uses for nothing; the window's own "connection is back" note is light magenta. Built, and used by the maintainer on the 0.7.3 candidate on 2026-11-20, who reported it working. The manual's still of the drawer (`docs/src/assets/media/repl-figure.png`, shown in `guide/interface.md`, `guide/figures.md` and `start/tour.md`, and cropped for the readme by `docs/src/assets/readme/make-crops.sh`) shows the old palette until its media is redone. Julia's coloring the drawer still lacks: the logging macros' labels (`@info` cyan, `@warn` yellow, `@error` light red, `@debug` blue) and every color a program prints itself, because the REPL child's streams are pipes that Julia does not color and the window drops the escapes it is sent (keeping them takes the child coloring its streams, `julia/repl/src/frames.jl`, and a window-side reader of SGR sequences; not sized); a stack frame's module and argument colors and its underlined location (the child sends only function, file and line, and no cell run underlines), and a frame Julia prints as `top-level scope` from its code info under another name (the child sends the name alone); the syntax coloring of typed code; `help?>` and `shell>`, which the drawer has no modes for; the `JULIA_*_COLOR` variables; and wrapping: the drawer clipped a long line when this landed, so a long error's first line lost 7 more cells to the `ERROR: ` label, which stays inline as Julia prints it (REPL-DRAWER-CLIPS-LONG-LINES wraps it since).

- **DRAWER-HEIGHT-NOT-KEPT-PER-ROW** (fe-ui) [person] closed by the landing that fixes it, 2026-11-20, seen in use by a person on the 0.7.3 candidate (the maintainer reported that the drawer's height state was not saved when moving between sessions): the cycle's full height was one flag in `LayoutHelp` beside the shown drawer, parked with no row, so a row left at full height came back at its own height, and a row open at its own height met the full height of the row left; the flag moved into the row's own record (`RowDrawer`: tenant and height, parked by `snapshot_current_workspace_ui` after it settles the flag against the focus, as the drawer's key does, and entered by `enter_row_drawer`), so a row comes back to its drawer as it left it whichever row it was left for, a first visit is closed and a closed drawer is never full. Every way of changing the shown row reaches that save and restore: `SelectedRow::select` is visible to the session module alone and `retarget_workspace` is its one caller. A full drawer entered with the focus on a pane it covers takes the focus, since the frame would end the full height at once, but only for a switch a person made (the row-step keys, Enter in the Sessions list) and with no pane maximized; this is a building session's choice, not asked of the maintainer. The limit, plainly: a session's full height is forgotten when a request other than the person's own step shows it (`sot-fe goto`, a control cycle, an urgent result, a row that closes) while the keys are on a pane full height covers, and the same when a pane is maximized at a person's step. Nothing of a row's drawer is written to disk, so a restart keeps none of it, as before. Built and pinned by unit tests (the tenants with and without Help on the laptop preset; every preset and focus for the Terminal only; an arrival nobody asked for or over a maximized pane; a step under Help; the park after a stale flag) and the native fixture `a_rows_drawer_height_stays_with_its_row` (each way of changing the row, the person's with a person-driven call and the others without, and an edit open on the arriving row shaped by the first frame), red before the change; the maintainer used it on the second 0.7.3 candidate on 2026-11-21 and reported that it works, and the fixture drives the handlers the keys call (`cycle_workspace`, `session_enter_key`), while the row-step key handler's hand-off of the person flag to `cycle_workspace` rests on reading (a winit key event cannot be built); no pointer press reaches the nav tree, so a click is no way of changing the row. Not changed: maximize, the wide preview and a preset's configured height stay window-wide.

- **DRAWER-KEY-CYCLES** (fe-ui) [feature] closed by the landing that fixes it, 2026-11-19, asked for by the maintainer for 0.7.3 (the go-ahead); the three open questions (full height beside the agent pane rather than the whole window, all four drawers, another drawer's key keeps the height) were put to him as defaults and are unanswered, so they are the building session's: a drawer's key (`Primary+k`, `t`, `j`, `m`) opens it at its own height, a second press makes it the full height of the columns it spans (`layout::compute`'s `drawer_full`; the agent pane and the columns right of it do not move; a preset with the agent column first has no full height and its key goes from open to closed), a third closes it; another drawer's key swaps and keeps the height; Help stays at the drawer's height, and full height is drawn only while the focus is on a pane it leaves drawn. Built and pinned by unit tests; the maintainer used the cycle on the 0.7.3 candidate on 2026-11-20 and found the height lost between sessions (DRAWER-HEIGHT-NOT-KEPT-PER-ROW), and the Monitor chart's and the Terminal's resize at full height rest on reading (`every_tenant_fills_the_rect_a_full_height_drawer_stands_in` pins the rect each tenant is given).

- **WIN-LAUNCHER-SPACE-ARGV** (distribution) [person] closed by the landing that fixes it, 2026-11-19, seen in use by a person (the Windows launcher did not work for a user name with a space; what was seen and on which release was not recorded): Windows PowerShell 5.1's `Start-Process` joins an `-ArgumentList` array with spaces and quotes nothing, so `launch-sot.ps1` started the window with the pipe name of `--socket \\.\pipe\sot-First Last-local` as two arguments (`\\.\pipe\sot-First` and `Last-local`) and the window dialed `\\.\pipe\sot-First`, which nothing serves (this computer's daemon never reached; by reading, a relaunch's or a converge's handed-over lease never taken up, so the daemon ends its sessions at the handover bound), and started the splash with `-File C:\Users\First`, so no splash showed. Both now go through `Join-SotCommandLine` (`sot-hosts.ps1`, the quoting `Invoke-SotWithin` already used); test `scripts/tests/test-launcher-leases.ps1` case 18.

- **CHAT-MAIL-TESTS-SHARE-THE-REGISTRY-TURN** (chat) [note] closed by the landing that fixes it, 2026-11-19, a red in a hosted run (Windows), no use: `chat_mail_tests::a_restart_after_live_filings_files_nothing_again` timed out waiting for its second filing. A chat filing is the guarded one, which takes the registry lock within what is left of the 2 s inbox wait, and the lock's turn is process-wide; the chat's mail test fixtures held `TURN_TESTS` shared (`TestHome::new`), so other tests' holds of the turn, the other chat tests' filings among them, could spend that bound and refuse the filing `file_failed`, and the fake Slack's empty history left the next pass nothing to file the post from. The hosted log does not say why the filing failed; on Linux another test's holds of the turn across the filing make the same red every run, and so do the chat tests' own filings when each hold of the turn is slowed to 0.6 s. The fixtures that file (`server/chat_mail_tests.rs`'s `world_with` and `mail_two`, `chat/mail_tests.rs`'s `World::new`) now hold the turn alone (`TestHome::exclusive`), as comm's guarded-filing tests do (REGISTRY-TEMPFAIL-LOCK-TURN); the product files a refused live post from the next pass, which reads Slack's history.

- **CONNECTION-LINE-WHILE-DOWN** (fe-ui) [note] closed by the landing that fixes it, 2026-11-17, found while building the hold of STATUS-WORDS-REPLACED-BY-RELIST, not seen by a person: rebuild_connection_status wrote `connected · <host>:<row> · rev N` from ActiveLink, which no disconnect clears, at any computer's re-list, a row switch and a hold's end, so with the selected computer's link down the status line could say connected; with every word held, each word's hold end made it show more often. The connection line (connection_line) now reads the selected computer's link from HostTable::host_connected and, while it is down, says what its last disconnect wrote (HostTable::last_disconnect), as a state line; only that computer's own reconnect brings `connected` back (session::workspace_list::tests, native fixture the_connection_line_never_says_connected_for_a_computer_whose_link_is_down).

- **CHAT-POST-FILE-SILENT** (fe-ui) [person] closed by the landing that fixes it, 2026-11-17, seen in use by a person on v0.7.1-rc.13 on Windows: with a picture opened from the chat in the preview and the Chat drawer focused, Primary+u (chat.post_file) showed nothing. The preview showed the picture with no node, so ChatDrawer::send_file sent nothing and said `not posted: the preview shows no file`, words a person looking at a picture cannot place, and the status line lost them to the next re-list (STATUS-WORDS-REPLACED-BY-RELIST, which holds them now). State::send_chat_file now tells send_file the preview shows a picture with no node (Previewed::ChatPicture), and the refusal says that the preview shows a picture opened from the chat, which is not a file of this project, and to show a file in the preview, then press the key, by its binding's label (compose_tests::a_picture_opened_from_the_chat_posts_nothing_and_says_what_to_do, native fixture primary_u_over_a_chat_picture_keeps_its_words_through_a_relist_until_the_hold_ends).

- **STATUS-WORDS-REPLACED-BY-RELIST** (fe-ui) [person] closed by the landing that fixes it, 2026-11-17, seen in use by a person on v0.7.1-rc.13 through its first case: in the Chat drawer, Primary+u over a picture opened from the chat showed nothing, because its refusal was written on the status line unheld and the next re-list put the connection line over it. Only 13 writes held the line (set, then hold); the connection line every workspace list's reply rebuilds replaced the rest within seconds, and the agent pane's pump wrote its client's status over any word, held or not, at every frame its row printed. Every word is now held for NOTIFY_STICKY (10 s), a newer word replaces it at once, and the same words written again keep their first hold; the connection line, a disconnect with nothing to carry, the agent pane's attach lines and its pump's client line, the Terminal drawer's diagnostic, a refused hello's mirror and a transfer's progress lines are state lines, written only while nothing is held (StatusLine::show_state); a clear ends the hold, and so do the shown computer's reconnect and a switch to another computer's row for a carried disconnect line. The row's answer to the last input (not sent, delivery unknown, run ended) shows in the agent pane's overlay while it stands, not on the status line, and what a re-render or a re-fetch the person did not ask for raises (a failed equation, a preview's failure after a watcher's change or a reconnect, when no request of the person's waits for its answer) shows in the preview's box alone, the pane's title saying `REFUSED, view not updated` after the box has faded (chrome::status_line::tests, session::replies::tests, agent_pane::owner_tests, preview::markdown::replies::tests, preview::replies::routing_tests, native fixtures primary_u_over_a_chat_picture_keeps_its_words_through_a_relist_until_the_hold_ends and a_reconnect_ends_a_disconnect_line_that_carried_a_word).

- **CHAT-RELOAD-RESTARTS-EVERY-WORKSPACE** (chat) [note] closed by the landing that fixes it, 2026-11-17, from the multi-workspace plan's re-cut, reading code, never seen: a reload (every `chat.connect` and every `chat.pair` that changes the file) stopped and started every workspace's chat, so each watching window of every workspace resynced, each delivering channel owed a pass, the reply waited for every workspace's start, and one workspace's stuck stop made the reload start nothing. A reload now restarts only the workspaces whose plan (credentials and mappings) changed, whose file is gone or whose chat is not running; each stopped workspace is waited for on a task of its own and started when its stop ends, so no workspace's stop holds another's reload, start or reply, and the reply waits only for its own workspace's stop and start (chat guarantee 21).

- **CHAT-ONE-WORKSPACE** (chat, fe-ui) [person] closed by the landing that fixes it, 2026-11-17, seen in use by a person on 2026-11-17 (the maintainer, with five Slack workspaces, one per group of repositories): the chat connected one Slack workspace, refused a second's tokens (`other_workspace`) and gave no way to map projects to channels in more than one. One hub now serves up to 8 workspaces, each with its own secrets file, listener, owner and mail, a failure in one stopping no other (chat guarantees 21, 30 and 31); from the Chat drawer a person connects another workspace (`Connect a Slack workspace`), the channel list shows one workspace at a time with Left and Right between them and pairs a project in the one shown, a row whose workspace failed is told which and can move to another's channel (`Ctrl+Shift+K` in the Connect step), the connected screen names the workspace, and the Chat drawer's title names it while the hub serves more than one (fe-ui, the picker, the Connect step and the title). No person has used it yet.

An item closes by moving here as one line: id, subsystem, the fixing commit or landing.

- **MAC-WINDOW-LOG-NOWHERE** (distribution) [note] closed by the landing that fixes it, 2026-11-19, found reading code while landing PAGE-REDIRECT-UNREACHABLE-ON-A-MAC and never seen as a missing file, though a refusal only the window's log named cost an hour on 2026-11-18: the app bundle's program (`app_bundle` in `rust/backend/src/install/unix.rs`, `exec "<the sot-launch wrapper>"`) starts the window through the rendered wrapper with no redirect, and the window logs to its standard output, which macOS gives a bundle's program as a pipe (measured; which process holds the read end was not), so an icon launch left no file to read. Built: `sot_window_log` (`scripts/lib/sot-daemon.sh`), called once by the all-in-one wrapper and, for the wrapper that dials the plan, once by the checkout's `scripts/launch-sot.sh` (an update re-renders only the all-in-one wrapper, so the call has to travel with the checkout), sends the standard output and error to `frontend.log` in the folder of the daemon's own log (`sotd log-path`) and keeps the launch before as `frontend.prev.log`, nothing older, when macOS started the wrapper as the Ship of Tools app: `__CFBundleIdentifier` equal to `sot_bundle_id` (the one owner of the identifier the installer writes into the plist), parent process 1, and standard output neither a terminal nor a regular file, so a detached `sot-launch > file &` from inside the app is left alone. A folder it makes is 0700 as the daemon makes it; every other start is left as it is, and it fails open. Measured on hosted macOS 26.7.2 and 27.0.1 on 2026-11-19 (run 44543383860): a bundle's program started by `open -W` has the variable, parent launchd and pipes for both streams; a child has the variable and another parent; a shell start has no variable. Tests: `scripts/tests/installer-wrapper.sh` (`window_log_trigger`, `_the_file`, `_is_bounded`, `_fails_open`, `_leaves_every_other_start_alone`, `_a_file_or_terminal_is_left_alone_even_when_the_trigger_holds`, `_once_per_launch`, `_reaches_the_old_icon_launcher`, `_remote_launcher`, `_the_folder_is_private_as_the_daemons_is`, and `_the_real_trigger`, which runs the real trigger inside `unshare -Urpf` and prints SKIP where the kernel refuses that namespace) and, on the hosted macOS jobs, `unix_tests::an_icon_started_by_macos_leaves_the_windows_output_in_the_log_file` (passed on macOS 26.7 and 27.0, run 44550010161, in its earlier form). Unproven: no person's Mac has run the icon with this change; whether a click on the running app starts a second wrapper (each start rotates the file, so it then names the two most recent starts); a detached start from inside the app whose output is a pipe or /dev/null is still taken for an icon start; a later macOS that stopped setting `__CFBundleIdentifier` would lose the file, which that test would show. Linux and Windows are unchanged: a Linux desktop entry's output stays in the desktop session's log, and Windows keeps its own files.

- **PAGE-REDIRECT-UNREACHABLE-ON-A-MAC** (platform) [person] closed by the landing that fixes it, 2026-11-18, seen in use by a person on a Mac on macOS 27 with release 0.7.1: every address the window opened showed in Safari as the redirect's 127.0.0.1 address with "the server unexpectedly dropped the connection". Measured on hosted macOS 27.0.1 before the change: a program reading the kernel's TCP table (net.inet.tcp.pcblist_n) got the two xinpgen headers and no record of another process's connection; tests::a_connection_from_another_process_of_this_account_is_mine failed (peer_owner's lookup did not name the child's connection, and serve_own closes a connection whose owner is not named); tests/other_account.rs failed; and Safari did not reach a page through the window's redirect within 30 s. On macOS 26.7.2 the same commit passed all three. The macOS lookup now walks this account's processes with libproc and admits the connection when a process of this account holds the peer's own end; the table reader is deleted. After the change on 27.0.1 the 17 peer_owner tests pass (peer_owner::libproc tests among them), tests/other_account.rs passes with a real other account, and Safari reached a page through the redirect in 2.3 s.

- **CHAT-UNREAD-CHANNEL-SAID-NOTHING** (chat, fe-ui) [person] closed by the landing that fixes it, 2026-11-18, seen in use by the maintainer on v0.7.1-rc.13 (2026-11-17): after Slack was connected again with a new Slack app, which was not in the project's private channel, the drawer said `not up to date: no messages read yet` over the old messages, gave the channel's ID for its name, and its picker lacked the channel and said nothing of it (a pasted link of it said it was not in the workspace), so he chose another channel; the hub's snapshot and reads called Slack's refusal `failed`. Now a read Slack refuses because the app is not in the channel is `not_in_channel`, a watch of it says so, the drawer says to type `/invite @` and the app's name in that channel, the picker says the project's channel is missing and why, and, a few seconds after a connect, the connected screen leads with the channels the new app cannot read and the invite that keeps each, which a task of the hub finds after the connect's reply and `chat.workspaces` carries (`unread`), so the reply waits on no Slack read; until then the screen says it is checking and offers no choice of channel, and if the check cannot be made it says so and what to type. Unmeasured, to check at a person's first use: that typing `/invite @` and a Slack app's name with spaces in a channel, without choosing it from Slack's list, invites the app.

- **PDF-ZOOM-PAGE-PAST-TEXT-CAP** (files) [person] closed by the landing that fixes it, 2026-11-17, seen in use by a person on v0.7.1-rc.12 (a window on Windows, the daemon on Linux; the maintainer reported that zooming in on a PDF with a complex figure crashed the PDF viewer in the preview pane): zooming into a PDF page of complex figures replaced the page with `binary file — N bytes / Not previewed as text (mime: text/plain; charset=utf-8)` and retired its page keys, with nothing in the window's log (the daemon's WARN named the cause; the window's process did not crash); the page rasterized for the zoomed pane was a PNG past 2 MiB, and `try_plugin_preview` held every non-text plugin output to `PREVIEW_BYTE_CAP`, a cap for output that grows with its input, and sent it to the bytes-level reader, which served the PDF's own bytes as `text/plain`. A bounded-output plugin's picture (a PDF page, a video's poster) now ships whole up to 64 MiB, and past it is refused as `preview_too_large` and shown on the status line (`fit_plugin_output`, `preview_gate_tests::a_bounded_plugins_picture_past_the_text_cap_ships_whole`).

- **CHAT-DRAWER-WORDS** (fe-ui) [person] closed by the landing that fixes it, 2026-11-17, seen in use by a person on v0.7.1-rc.12: opening the Chat drawer, the maintainer reported no information about how to set up another workspace and found "new tokens for the hub" meaningless, and found the Connect step's "your app" to be jargon. The picker's last entry read `Connect Slack again   new tokens for the hub`, an unjoined channel's mark read `your app joins it when you pick it`, and the drawer's title, status line and Connect screens carried the project's own words (hub, token, daemon, row, app) with no pointer to where a file, log or guide was. Every string of the drawer now reads plainly to a reader who has never seen the code (the rules are in `rust/frontend/src/ui/CLAUDE.md`, "The drawer's words"): the hub is the computer's name, a token is a "Slack code" except Slack's own field names in quotes, "your Slack app" is defined at its first use on a screen, a pointer names its place (the manual page, the file `sotd.log` on the named computer, `settings.toml` under `[chat]`), the picker's head says the chat connects one Slack workspace for now and another cannot be added yet, and `Connect Slack again` says it gives the same Slack app fresh codes. Wire's `ChatCode::text` words changed where the drawer shows them (a row's agent reads them through `sot-fe chat` too). The picker's head names the workspace since CHAT-ONE-WORKSPACE closed.

- **CHAT-APP-TOKEN-OF-ANOTHER-APP** (chat) [note] closed by the landing that fixes it, 2026-11-17, from a plan's review, reading code, never seen: an app-level token of another Slack app than the bot token's passed `chat.connect` (Slack names a socket's app only in its `hello`), and the listener acknowledged every envelope unread, so the hub's own channels went silent while it took about half of the other app's events (unmeasured). The listener now learns its bot's app from `bots.info` and ends for good, `wrong_app`, on a `hello` or an envelope naming another app, that envelope not acknowledged (chat guarantee 17); the daemon turns the chat off with the code and `chat.resolve` answers `unconfigured` with `wrong_app`; the window resolves the shown row again when its watch learns the service stopped, and the Connect step's first screen says the App-Level Token is another app's and opens the person's Slack apps to copy the three tokens from one app (fe-ui, the Connect step). Unmeasured: that Slack names the app in the `hello` and each envelope and `bots.info` names the bot's app (premise PS8 of the multi-workspace plan); each check fails open where Slack names no app or `bots.info` fails, so a wrong premise costs the protection, never a working chat.
- **CHAT-REFUSED-TOKEN-RETRIED-FOREVER** (chat) [note] closed by the landing that fixes it, 2026-11-17, from a plan's review, reading code, never seen: an `apps.connections.open` Slack refused as a bad token was retried forever with the service `Running`, and a bot-token read refused `token_revoked` read only as `failed`, so a revoked app never led to the Connect step. An open answered with Slack's token code ends the service `app_token_refused`, a bot-token call answered with a code of `TOKEN_REFUSALS` ends it `bot_token_refused` (chat guarantees 20 and 22), a bare 401 or 403 with no code is retried as before; the daemon turns the chat off and `chat.resolve` answers `tokens_refused`; the window resolves the shown row again when its watch learns the service stopped and shows the refused tokens' screen. Unmeasured: that Slack's token codes are definitive (premise PS11 of the multi-workspace plan); if one stray coded answer is not, the chat stays off until the next connect or daemon restart, and the Connect step says so to the person.
- **LAYER-ADD-DIR-TRUST-STOP** (agents) [session] closed by the landing that fixes it, 2026-11-17, seen by the lab's coordinating session on Claude Code 2.1.326: every new Claude leg stopped at startup at "Adding a new directory: <comm home>/claude-layer ... Yes, add it / No, exit", because the recipe adds the layer with `--add-dir` (guarantee 7) and the spawn's trust preparation recorded only the row's folder, under the declared prefix. Measured under a throwaway configuration and a scratch layer, driven in a pseudo-terminal and never answered: no record for the layer, the dialog; a record for the layer (by its path, or by a link to it), or for a folder above it, no dialog. The spawn now also records the ready layer, wherever it lies, when a declaration is read (`folder_trust::ensure_layer_trusted`, agents guarantee 6). Open beside it: TRUST-RESTART-MISSES-ADDED-FOLDER. The run of a real row on the installed daemon is the maintainer's done test.

- **CHAT-FIGURES** (chat) [feature] closed by the records commit that follows its last landing, 2026-11-17. The maintainer asked (2026-11-15) whether figures work in the project chat and whether a session can post a figure to its project's channel; neither did, and he approved the work (2026-11-16). The plan, `docs/history/chat-figures-plan.md`, is built in its ten landings: L1 the chat's share of a file (`Api::post_file`, `rust/chat/CLAUDE.md` guarantee 32; a40ca229d), L2 its read-back as its poster's (905bdcaf2), L3 wire's two ops (3b026a1e8), L4 a row's post of a file (the daemon's `chat.post_file` and `sot-fe chat post --file`; 0c1f09728, bdd4dbeee), L5 the fetch of a picture of the channel (`Api::fetch_file`, guarantee 33; d6f461d98, 5e2351570), L6 a picture's bytes across the wire (the daemon's `chat.file`, fe-net's `OutgoingReq::ChatFile`; fdd00817b), L7 the window's pictures owner (4e5538df2, d795b8210, with the follow-ups 9881723ad and fc7ed5346), L8 the band of tiles in the Chat drawer (2cbb4d18e, 36bcf5060), L9 a picture opened full size in the preview, its original decoded only in the window's bounded drawing child (214e3a7dc, f9b044f2b, ff89a0821, 1b6c26e72, fa6638d0b), and L10 a person's post of the previewed file (`Primary+u`, under the person's own user token; 6999914e1, d786127dc, d6c40ecc1). rc.11 carries L1 to L8 and L10; L9 is on main after it. No person has used the figures yet, so the in-use result of each stays unrecorded.

- **CHAT-TEST-VERBATIM-FOLDER** (chat) [note] closed by the landing that fixes it, 2026-11-16, a red in a hosted run (Windows), no use: the setup tests' end-to-end test loaded `chat.toml` through `std::fs::canonicalize`, which on Windows gives the verbatim spelling (`\\?\C:\...`), and compared it with the daemon's spelling, which `canonical` de-verbatims. The test now loads through the daemon's own canonicalizer (`chat::canon_of`); no other chat or setup test used `std::fs::canonicalize` in its place.
- **CHAT-SETUP-NEEDS-FILES** (chat) [person] closed by the landing that fixes it, 2026-11-16, seen by a person reading the guide: setting the chat up took making and editing `chat-secrets.toml` and `chat.toml` on the hub, with a daemon restart for each change, and the guide did not say which steps were once per workspace and which per project. The Chat drawer now connects a workspace (the Connect step, `drawer/chat/connect.rs`: the person makes their own app and pastes its tokens, three since a person's post goes out under their own user token) and picks each project's channel (the picker), the daemon writing both files and applying them with no restart; the guide leads with both.
- **CHAT-GUIDE-ONE-COMPUTER-HUB** (records) [note] closed by the landing that fixes it, 2026-11-16, a note from reading code, never seen: `guide/chat-setup.md` said a person on one computer runs the chat there, but the daemon's hub fact needed `hosts.toml` to parse and name this computer, so a computer with no `hosts.toml` ran no chat. A computer with no `hosts.toml` and a name is now its own hub for the chat (`is_hub`, `a_computer_with_no_hosts_toml_runs_its_own_chat_and_a_broken_one_does_not`); one whose file does not parse is still not.
- **WINDOWS-REPLACE-DELETE-PENDING** (platform) [note] closed by the landing that fixes it, 2026-11-16, a red in a hosted run with no use behind it (Rust run 43888855282, windows-latest, `two_writers_of_one_name_each_publish_a_whole_file`, a reader's `read` answered `Os { code: 5 }`): the Windows publish renamed with `FileRenameInformation` first, which leaves the replaced file delete-pending under the name, and a concurrent open of the name fails as access denied; the rename with POSIX semantics was only the fallback after a denial. `rename_into` now tries POSIX semantics first and falls back to the classic replace only on a status that says the file system or Windows has none (`no_posix_rename`). That change did not close the reader side, and its premise was never tested: that the classic replace leaves the replaced file delete-pending under the name and that this is what the reader met. The probe of 2026-11-16 (BENEATH-TWO-WRITERS-WINDOWS-RECURS) found the refused open with the POSIX rename, status file deleted, at the instant of a rename, and the classic replace under a reader refused none in 20,000 replaces (too few to say); no support for the premise. The reader-side rate did not move measurably (2 in 170 main runs before, 1 in 600 after, Fisher exact p = 0.12), the same red has an earlier sighting (run 43172516955, 2026-11-12), and no test was red before the change. The reader side is handled by platform's read asking the open again (guarantee 15). What the change does give, and a test pins, is the replace of a name another program holds open with delete sharing (`a_final_name_a_reader_holds_open_is_replaced`).
- **CHAT-MAPPING-NEEDS-ROW-AT-START** (chat) [note] closed by the landing that fixes it, 2026-11-15, a note from reading code, never seen: `Config::load` admitted a mapping against the rows the daemon had at its start, so a mapped folder with no row then, or a removed one after a restart, refused `chat.toml` and turned the chat off for every project. A mapping is now admitted against the disk: a folder that does not exist is ignored and logged by its ordinal, and a row made later in a mapped folder is admitted at its first action.
- **TEST-CAPSULE-OUTLIVES-TEST** (rows) closed by the landing that fixes it, 2026-11-15, seen by a session on the hub computer: a row capsule a `comm_wake` test started (`sot-capsule supervise` in a user scope, its parent the user manager, two stub `claude` legs under it) ran for eight days after its test process ended without `Env`'s `Drop`, the only thing that ended a test's capsules; its legs carried the runner's `CLAUDE_CONFIG_DIR`, a real account's. Each `Env` now starts a reaper (`rust/backend/tests/support/reaper.rs`), this test binary rerun outside the test's process tree, session and group, which at its pipe's end ends the env's units, daemons (each one whose command line names the env's `--project-root`, in `Env`'s one tracking setter or told by a suite that launches its own) and capsules, and removes its folders unless a process still names one; its limits are the item TEST-REAPER-LIMITS; `capsule_workspaces::platform::a_test_killed_outright_leaves_no_capsule_daemon_or_folder` kills a test with SIGKILL and finds none left. The support's daemon command removes `CLAUDE_CONFIG_DIR`, as a production daemon has none (`support_checks::a_daemon_is_handed_no_claude_config_dir_of_the_runner`).
- **CHAT-SETUP-UNDOCUMENTED** (records) closed by the landing that fixes it, 2026-11-15, seen in use by a person: the manual said how to write `chat.toml` and `chat-secrets.toml` but not how to make the Slack app they need, which permissions it takes, where its two tokens and the workspace and channel IDs come from, or that the app must be added to each channel, so no one could set the chat up from the manual alone. A first-time setup page, `guide/chat-setup.md`, now does, with the app's manifest from the Slack calls and events the chat makes, linked from the chat guide and the configuration reference.
- **AGENT-PANE-ROLL-RESHAPES** (fe-ui) closed by the landing that fixes it, 2026-11-15, seen in use by a person on v0.7.1-rc.8 and rc.9: a page in a 75-row agent pane drew about two frames, because every frame the ring moved shaped nearly every run in the window again (523 of 579 runs, about 125 ms a frame at 203 x 73 columns on Linux, against about 4.5 ms for a preview frame). `TextLayer::prepare` reused a buffer only for the run in the same slot, and the blank cells of a terminal row were shaped as text. Runs are now reused by content, wherever the frame puts them (`render::text::ShapedRuns`), and spaces make no run (`project_lines`); on a synthetic styled 203 x 73 pane the one-row roll's projection and shaping measure about 0.7 ms (median, Linux, release build).
- **ROW-PACE-SLOW** (fe-ui) closed by the landing that fixes it, 2026-11-15, seen in use by a person: on v0.7.1-rc.8, a page in a 75-row agent pane was too slow and jerky, while the same person found the page on a v0.7.1-rc.6 window working great. The row pace that SMOOTH-PAGE-JUMPS added (a whole-row roll starting no faster than a row a frame, up to 600 ms) answered a cause that was not the one seen: on rc.6 the agent pane's page did not ease because Claude Code drew fullscreen and took Page Up itself (CLAUDE-FULLSCREEN-SCROLL). The pace is removed, and the agent pane, the Terminal and the REPL drawers page again as rc.6 did, in whole rows on the cubic ease-out over `smooth_scroll_ms`.
- **PARKED-RESYNC-COUNTED** (capsule) [note] closed by the landing that fixes it, 2026-11-15, a red in a hosted run with no use behind it (runs 43731071071 and 43737009742, `a_parked_client_shown_again_asks_for_the_screen_at_once_on_a_quiet_row`, `left: 2` and `left: 3` where 1 was asserted): the parked-client tests of `fe_attach` took a reader that keeps pace with the agent's flood for granted, but the row resyncs any viewer whose reader falls 256 frames behind (guarantee 5), parked or shown, which sends it a screen it did not ask for and less output than the agent wrote; on four CPUs a parked worker was sent extra screens, and on two its sink never filled. The tests now wait for the sinks to fill, the quiet-row test's agent writes until told to stop, the screen a shown worker asked for is the first after it was shown, that a parked worker asks only once it is shown, and once, is pinned on the quiet row, where nothing is resynced, and a full client on screen is held to no screen after it stopped reading.
- **CONTAIN-PING-PID-INTERLEAVE** (containment) [note] closed by the landing that fixes it, 2026-11-15, a red in a hosted run with no use behind it (run 43733562113, `a_dropped_async_child_takes_its_windows_tree`, `descendant readiness exceeded 30 s`): the Windows tree fixtures started `ping` with `Start-Process -NoNewWindow`, so it wrote its replies to the stdout `ready` parses, and the leader's PID line could land between two of them; no line was a number on its own. `ping_tree()` now starts a `cmd` that runs `ping` with its output sent to `NUL`, so the leader is the only writer there.
- **RESTART-KEEPS-MOUSE-MODE** (capsule) [note] closed by the landing that fixes it, 2026-11-15, a note from reading code made red by its test: a new run's parser kept the old program's mouse reporting mode and encoding, bracketed paste, application cursor keys and keypad and a hidden cursor from the screen file, so a window that reads the attach checkpoint would have sent the wheel as mouse reports into a program that never asked for them (a row that ran Claude Code fullscreen, restarted under its classic renderer); `restore` now resets every input mode with the alternate screen, pinned by `a_new_run_starts_with_the_input_modes_reset`.
- **CLAUDE-FULLSCREEN-SCROLL** (agents) closed by the landing that fixes it, 2026-11-15, seen in use by a person, 2026-11-14: on v0.7.1-rc.7 a page in the agent pane did not ease because Claude Code drew fullscreen and took Page Up itself; rows now start it classic. `capsule_supervisor_env` gives a Claude leg alone `CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN=1`, which wins over the person's `tui` setting, and every row launch builds its leg there (`env::tests::capsule_supervisor_env_starts_claude_in_its_classic_renderer`, red before the change).
- **DRAWING-REFUSAL-WORDS** (fe-ui) closed by the landing that fixes it, 2026-11-15, seen in use by a person: `d` over a picture that is not an image file said `drawing: only image files can be drawn on; ...`, which did not say what drawing does or why this picture refuses it, in a status line the person had to look for. The refusal now says what drawing marks up and names the picture (an SVG, a PDF page, a video frame, else a picture) and the two ways to draw (`drawing_over_a_picture_that_is_not_an_image_file_names_the_two_ways_to_draw`), has its own words under the refused-hello overlay, and the preview's own messages show in a box over the preview pane in the help peek's look, held and faded as it is (`PreviewNotice`, `State::preview_says`, `preview::notice::tests`).
- **NAV-STATUS-SCROLLS-OFF** (fe-ui) closed by the landing that fixes it, 2026-11-15, seen in use by a person: with the cursor far down a long nav tree the status lines at the top of the pane were out of view, because they were the head of the scrolled body (`ChromeView::nav_body`). The status and the spacer under it are now pinned at the top of the nav list, the tree scrolling in the rows beneath, and the cursor's scroll and the nav spill count in the tree's own rows. The cursor's row is now the one the tree marks selected, which also corrects the workspace picker's scroll: a fixed offset had counted one or two fewer rows than the picker's path, legend and account rows, so in a short list its cursor could be off the pane.
- **CI-LINUX-SOTD-SHARD-BOUND** (distribution) closed by the landing that fixes it, 2026-11-14, a red in a hosted run with no use behind it: the Linux job that runs the shards `sotd-a`, `sotd-b`, `sotd-c` and `inst` in turn took 270 s and 274 s of its 300 s step bound on two runs of main, then 309 s on a third (Rust run 43675797928), and was cut at the bound with every test it had run passing. The Linux fold in `.github/test-shards.txt` now runs `sotd-a+sotd-b` and `sotd-c+inst` as two jobs.
- **CHAT-RESOLVE-BEFORE-NAME** (fe-ui) [note] closed by the landing that fixes it, 2026-11-14, a note from reading code, never seen: a window that resolved its row before the daemon's start lookup of the mapped channels' names had finished got a `mapped` answer with no `name`, and `RowChannel` kept it, so the title showed the id until a connection change, a changed row or the drawer hidden and shown again; a name the lookup found a moment later never reached it. `RowChannel` now asks again 1, 3, 10 and 30 s after each `mapped` answer with no name (four tries at most; a row or link change starts them afresh, an answer with the name ends them), the answer standing meanwhile, so only the title waits, and `ChatDrawer::next_ask` joins the next try with the owner's so the window is woken for it. No new request and no daemon change.
- **CHAT-PRIVATE-CHANNEL-NAME** (chat) closed by the landing that fixes it, 2026-11-14, seen in use by a person: on v0.7.1-rc.6, the Slack channel still showed as a number, not a name: the Chat title showed the channel's id for a mapped channel that is private. The start's lookup of the mapped channels' names (`Api::channel_names`) went through the mention lookup, whose rule names only a channel Slack says is not private (`channel_name`, `/channel/is_private == false`), so a private channel answered `malformed`, the daemon logged `a channel's name was not found`, the cache held no name and `chat.resolve` carried none. The public-only rule is for mentions, where a message can name a private channel the reader may not be in; a mapped channel is one the hub's owner mapped to a row and the drawer already shows. `channel_name` now takes whether the channel is mapped and is the one place the rule lives: `channel_names` names a mapped channel public or private, and a mention of an unmapped private channel keeps its label or id (a mention of a mapped private one shows its cached name). Tests: `api_tests::a_mapped_private_channel_is_named_and_an_unmapped_one_is_not`, `the_configured_channels_names_are_looked_up_once`, and `chat_ops_tests::a_resolve_carries_a_mapped_private_channels_name`, red before the change.
- **SMOOTH-PAGE-JUMPS** (fe-ui) closed by the landing that fixes it, 2026-11-14, seen in use by a person: on v0.7.1-rc.6 (a Windows window), the page up and down in the agent pane still seemed instant, not a smooth scroll. A page in the agent pane (a third of the pane, about 15 rows) eased over the 150 ms of `smooth_scroll_ms` on the cubic ease-out in whole rows, so at 60 frames a second it showed 5, 3, 3, 2, 1, 1 rows, a third of the page in the first frame, and the Terminal and REPL drawers paged the same way. `ScrollMotion`'s whole-row ask now paces the roll: it starts no faster than a row per frame at 60 frames a second and only slows (its length is the setting or 25 ms a row capped at 600 ms, the longer; its curve the cubic from that start speed to rest), so the page shows one row in its first frame and about a row a frame after, never two, resting in about 300 ms, and a held page key or a burst of wheel ticks rests within 600 ms of its last ask; a wheel tick and a one-row step are unchanged, a zero length still moves at once, and the pixel panes keep their curve (`motion_tests::a_page_rolls_about_a_row_a_frame_from_one_row_to_rest`). `RingRoll` also stops a roll that reaches the live tail with more owed toward it, so no frame is drawn after it.
- **CHAT-RESOLVE-NAME-TEST-RACE** (chat) [note] closed by the landing that fixes it, 2026-11-14, seen in a hosted run (Rust run 43633631706, ubuntu): `a_resolve_carries_the_name_the_start_found_and_none_before_it` failed its count of `conversations.info` calls (2 against 1). The test waited only for the first configured channel's name, while the start's lookup goes on to the second (the rig maps two) and its call can land between the count's two readings. The test now waits until both names are cached, asserts the lookup's two calls, and counts after that.
- **SCRATCH-GUARD-TOKEN-LIFETIME** (distribution) closed by the landing that fixes it, 2026-11-14, seen in a hosted run: on main 82d8f1b97 the Windows job's "Test scratch guard" step passed every check until one threw `could not read the account's profile folder from its token`, and the same step passed on the three commits before. The cause is inferred, not reproduced: `Get-SotRealProfile` read `.Token` from a `WindowsIdentity` temporary with no later reference, so a garbage collection between the read and `GetUserProfileDirectoryW` could finalize the identity and close the handle. The identity is now held in a variable and disposed after the lookup, and the thrown line carries the Win32 error. No red was made.
- **START-TEST-ENV-RACE** (rows) closed by the landing that fixes it, 2026-11-14, a red in the local gate, no use behind it: `only_a_started_claude_spawn_opens_a_leg_and_the_next_spawn_closes_it` failed once with its expected refusal replaced by a preflight error naming another test's removed `sot-createref-env-*` state folder. `spawn_and_watch` resolves the state root from the process environment, and the test neither held `paths::ENV_TEST_LOCK` nor pinned the variables, so it could resolve inside the folder a create-refusal test had pinned and was removing. Reproduced 1 in 400 runs of the two tests together, 0 in 1,200 after. The test now holds `paths::EnvPinned` (moved from the create tests; `fresh()` makes its own folder), and so do 27 other tests that reached `Env::process()` with no lock, found by a temporary probe that logged each such call under one test thread. Left: the background resume a start test's `begin` spawns can still read the config folder after its test ends.
- **SVG-DRAW-SILENT** (fe-ui) closed by the landing that fixes it, 2026-11-14, seen in use by a person: `d` over a shown picture the daemon cannot compose (an SVG, a PDF page, a video poster) said `drawing: no image to draw on`, though a picture was shown. Drawing over such a picture is not built (`SVG-DRAW`); `d` over it now says `drawing: only image files can be drawn on; open a PNG of it, or press <canvas key> for a blank canvas` (`drawing_over_a_picture_that_is_not_an_image_file_names_the_two_ways_to_draw`); `no image to draw on` stays under the refused-hello overlay. Over an SVG's text `d` still says nothing (the `Image` scope is not live there; a route of about 10 lines exists and is left, see `SVG-DRAW`).
- **PANE-COPY-KEEPS-WRAPS** (fe-ui) closed by the landing that fixes it, 2026-11-13, seen in use by a person: a line Claude Code word-wrapped itself copied with its break and indent, so a pasted command arrived as two lines; the new Copy as one line (`agent.copy_line`, `Primary+Shift+l`) joins every break into one space, a word the program cut at the width whole, and the vt100 fork flags the row of a wide character that wraps; the default copy keeps a program's own line breaks, since the window cannot tell a word wrap from a real newline.
- **WAKE-EATS-UNSENT-PROMPT** (messaging) closed by the landing that fixes it, 2026-11-13, seen in use by a person: a wake typed into a row whose prompt held a person's unsent line, so the instruction never reached the session. The person's loss was never reproduced in its plain form (a line already in the box is refused); what a test found, and this landing closes, is a race: keys a person typed after the wake's last screen read and before its typing reached the row first, and the wake line was appended to them, because the wake took the row's pen only when it typed. That race fits the report better than any other path, but it is not shown to be the person's loss, and the 0.6.6 report (a typed answer to a permission question gone) is explained by it only if an empty answer field reads free, which is unproven. The wake now takes the pen with an empty write once its first frame reads free, before its hold, so a key typed after that takes the pen back and refuses the typing, and one typed before shows inside the hold (`comm_wake::keys_typed_between_the_wakes_last_read_and_its_typing_get_nothing_appended`). A window's key frame refused because a wake took the pen, before the window had read its demotion, is no longer dropped: the attach client takes the pen back and sends those bytes once (`fe_attach::a_window_key_refused_because_a_wake_took_the_pen_is_sent_once_after_taking_it_back`), and one refused again is said on the status line as not sent (`keys_the_row_refused_are_said_not_sent`). What stays owed: a key typed, or an input the window held while its row connected, between the wake's text and its Enter lands after the wake line and is sent with it (messaging contract, Waking, the stated limit); the one loss that was Claude Code's own input redraw with no mail in flight is attributed to Claude Code only by the old entry's own sentence, never shown; a next loss needs the Claude Code version, a screen capture and the daemon's `comm wake: typed into the row` lines for that minute together. A 0.6.6 daemon has the race and takes this only by an update.
- **CHAT-SECRETS-TWO-FORMS** (chat) closed by the landing that fixes it, 2026-11-12, seen by a session operating the product as a user: a live-test tool's template wrote `chat-secrets.toml` as `[[workspace]]` tables keyed `id` while the daemon reads three top-level keys (`workspace`, `bot_token`, `app_token`), and the daemon refused that form twice at the first start of the chat on the hub (2026-11-10). The daemon's form is now the one documented form, with a sample parsed by `the_reference_samples_are_accepted_by_the_parsers` (`docs/src/ref/config.md`), and a refusal names its file. The tool is outside this tree; the fallback to its own form at the daemon's path lives in another repository's test tool, which that repository owns.
- **CHAT-REFUSAL-NAMES-NO-FILE** (chat) closed by the landing that fixes it, 2026-11-12, seen by a session operating the product as a user: the `project chat` log line gave the same words for a refused `chat.toml` and a refused `chat-secrets.toml`, and for a key the file must not hold only "a chat file is not valid", so a person could not tell which file to fix; the line (`Status`'s display, `rust/backend/src/chat.rs`) now starts with the file's name, and `ConfigError::UnknownKey` names a key the file does not take when another table of the chat's files accepts it (the accepted-key lists `only` checks, `rust/chat/src/config.rs`) and never otherwise, so no value and no key of the person's own is quoted (guarantee 21; tests `a_refusal_names_the_file_it_came_from`, `a_secrets_refusal_names_the_key_the_file_must_not_hold_and_never_a_value`). A mapping's stray key is named without its ordinal.
- **PDF-PREVIEW-NEEDS-POPPLER** (sidecars) closed by the landing that fixes it, 2026-11-12, seen in use by a person: a PDF showed no page on a lab computer running rows, which had no poppler (Windows computers almost never do, and a person without sudo on Linux cannot install it), because the PDF plugin ran `pdftoppm` and `pdfinfo`, and the video plugin `ffmpeg`, from the kernel's search path. The plugins now run the computer's own poppler and ffmpeg when its search path has them, and otherwise Julia's copy (`Poppler_jll`, `FFMPEG_jll`), which the first preview that finds no tool fetches in a child process into the user's own depot, once per tool per computer, answering at once with a note (nothing is downloaded at install or at the kernel's instantiate, and no JLL is loaded into the kernel); a request's tools together end inside the daemon's 10 s wait with the plugin's own note, and a failed fetch's fixed words reach the next note and are tried again after ten minutes (`ConceptExplorerCore.find_tools`, `core/src/fetch_tool.jl`, guarantee 19).
- **INSTALL-PARTS-TESTED-TWICE** (agents) closed by the landing that fixes it, 2026-11-12, known by reading code: `test/install_tests.jl` held two count-free tests of the rule that an installed tool runs the parts it sources; the later testset ("an installed tool runs every part it sources, whatever their number", a five-part stand-in tool) is deleted. The older testset ("comm-lib.sh and sot-fe install as one file each...") proves the rule on the real loader and `sot-fe`, whatever parts they source (guarantee 13), and the agents testset keeps each part out of the installed files.
- **CHAT-DELETED-PARENT-THREAD-UNSERVED** (chat) closed by the landing that fixes it, 2026-11-12, known by reading code and never seen: the recovery pass read the thread of every parent with a `latest_reply` after the boundary, a deleted parent's tombstone included, and a thread Slack did not serve would have ended every pass on the channel `ReadFailed`; on a thread read, Slack's `thread_not_found` now reads as an empty thread, the walk goes on and `Passed.skipped` counts it (`rust/chat/src/traverse.rs`, guarantee 26; tests `a_thread_slack_says_is_not_found_reads_as_empty_and_is_counted`, `any_other_slack_error_on_a_thread_read_still_ends_the_pass`). What stays owed: the read-only probe of `conversations.replies` on a deleted parent, which says whether Slack serves such a thread, so whether the rule ever fires.
- **LEGACY-SKILL-LIST-BEHIND** (agents) closed by the landing that fixes it, 2026-11-12, known by reading: `comm/legacy-skills.txt` lacked the latest versions of `sot-install`, `sot-setup` and `sot-statusline-setup`; the list is regenerated by `scripts/legacy-skill-hashes.sh`. No install acted differently: all three are onboarding skills (`CLAUDE_GLOBAL_SKILLS`), which the retire step never reads, and `test/protect_tests.jl` holds the list current for every skill it does read.

- **CHAT-LIVE-RECORD-NO-NAME** (chat) closed by the landing that fixes it, 2026-11-12, known by reading code and never seen in use: the daemon filled a member's name only on the `chat.history` op, so a record on the watch's own `chat.changed` (an edit or a new message) had the event's profile name or none, and the window, which replaces a held record on a put, could blank a name a history read had filled; a put now takes the names the API's cache holds (`Api::cached_names`, the author's and the mentioned people's), with no request, and a name never looked up stays empty (an author) or has no entry (a mention).
- **SOT-INSTALL-SKILL-OWN-UPDATE** (agents) closed by the landing that fixes it, 2026-11-12, known by reading: the `sot-install` skill, installed into every computer's global skills folder, kept an update procedure of its own (the installed entry, no questions) beside `docs/UPDATE-AGENT.md`, so an agent that took the skill's route updated one computer and skipped the runbook's step 2; the skill's update sections are now one pointer to the runbook at its raw address on main, with the fresh install pointer, the comm-only refresh and the after-update notes kept; test `global skills: sot-install points an update at docs/UPDATE-AGENT.md and holds no installer command of its own` (`test/global_skills_tests.jl`). `comm/legacy-skills.txt` is unchanged on purpose: `_retire_placed_skills!` skips the four onboarding skills, so it never reads their versions. Copies placed before this landing keep the old text until the next install, and the runbook's first lines tell an agent not to use them.
- **INSTALLER-ASKS-A-ROWS-TERMINAL** (distribution) closed on Unix by the landing that fixes it, 2026-11-12, seen by a session operating the product as a user: `sotd install` asked "Restart the daemon? ... [y/N]" and the role question on `/dev/tty`, which inside a row is the row's terminal, so an agent's shell tool waited on a question no person saw; `SOT_INSTALL_TTY` names the file when set, and otherwise `console` (`rust/backend/src/install/daemon.rs`) gives `/dev/tty` only where standard output or error is a terminal, so a captured run has no console and ends at the restart question with its `daemon:` line or the role question's refusal; tests `the_questions_go_to_the_named_file_or_to_the_tty_a_person_watches` and `sot_install_tty_names_the_file_the_answer_is_read_from`. What stays owed: INSTALLER-WINDOWS-ASK-UNWITNESSED.
- **PREVIEW-NOT-FOLLOWING-ROW** (fe-ui) closed by the landing that fixes it, 2026-11-11, seen in use by a person: a row left before its preview came back kept its request as the target it showed, so no return asked again, and its pane kept another row's text; a restore keeps a target only when its bytes answered it or the daemon refused it, and a row with no bytes shows no text. The other reading of the report is PARKED-ROW-PREVIEW-STALE.
- **UPDATE-WINDOW-BEFORE-ITS-DAEMONS** (distribution) closed by this records commit, 2026-11-11, seen by a person using
  the runbook: it updated only the computer its agent ran on, so a window moved to 0.7.0 while the daemons it dials
  still ran 0.6.6, and the window refused them ("the backend there predates the link; update it") with none of their
  rows. Reproduced in Linux test containers (a window computer unable to use a 0.6 hub and server, in a group and in a
  pair). Step 2 now reads the newest release and every daemon of the group (`sotd topology plan`, `sotd status`) before
  step 3, stops with nothing changed and names the computers to update first when one is on another line or cannot be
  read, and step 5 reads them again before it asks for a window to start; a rerun of the message from each state the old
  text left, in a group, ends in a stop that changes nothing, a repair, or a usable pair. Not closed by it: a `--backend` pair
  with no `hosts.toml` (BACKEND-PAIR-NEEDS-HUB-HOSTS-TOML: the runbook stops on both computers), what was not run
  (UPDATE-ORDER-UNRUN) and the daemon's own staging of updates (AUTO-UPDATE-SPLITS-A-PAIR).
- **SVG-IMAGE-HREF-READS-LOCAL-FILES** (fe-ui) closed by the landing that fixes it, 2026-11-11, known by a review's probes of the SVG draw: an `<image href>` in an SVG went to usvg's default resolver, which read any path that exists on the window's computer, so a FIFO hung the window's thread and a local PNG was drawn into the picture of a file served by a daemon; reachable through a markdown figure (known by reading). `svg_tree`'s resolver (`embedded_images_only`) now draws an image only from embedded `data:` data; a path or URL reads nothing.
- **RETIRE-06-DELETION-STRANDS-ROWS** (rows) closed by this records commit, 2026-11-10, known by reading: the rows
  contract planned `spawn/retire_06.rs` "deleted in the release after 0.7.0", but a 0.6 computer updates straight to the
  newest release and never passes through 0.7.0, so the deletion would leave a 0.6 terminal and its agent alive beside
  a second agent; the contract now keeps it until the installer refuses an install over 0.6 below 0.7.0.
- **CHAT-START-NOT-LOGGED** (chat) closed by the landing that fixes it, 2026-11-10: a chat start that succeeded logged only `the chat service is starting`; the daemon's boot now starts the chat's owner when the service runs and logs `the chat service is running` once.
- **SLACK-REPLIES-CURSOR-DROPS** (chat) closed by the landing that fixes it, 2026-11-10, known from a live measurement: Slack's `conversations.replies` cursor under a lower bound (`oldest`) alone drops one reply at every page boundary and never returns it, and its last page can hold the parent only with `has_more: false`, so a walk by that cursor looks complete and is not; `Api::history` (`rust/chat/src/api.rs`) now refuses such a continuation as `bad_request`, unsent, so no caller can reach it (the form's first page, and a continuation under an upper bound or no bound, are sent as before), and delivery's reads use `Api::scan`, which never sends a cursor (rule in `rust/chat/CLAUDE.md`, guarantee 11).
- **CHAT-NAME-ASKED-ONCE** (fe-ui) closed by the landing that fixes it, 2026-11-10: Enter in the Chat drawer with a draft and no `[chat] name` refused to post and sent the person to a hand edit of `settings.toml` and a restart; the drawer's foot now asks for the name once (`Name for your chat posts:`), checks it (`check_chat_name`), writes it durably into the settings file the window loaded, or the per-user one, and uses it at once, with the draft kept.
- **WINDOWS-SETTINGS-NO-DURABLE-HOME** (fe-ui) closed by the landing that fixes it, 2026-11-10: a Windows window read no settings file (the launcher's `SOT_SETTINGS` default named a file inside the release checkout, which an update deletes, and `$HOME` is unset there), so Enter in the Chat drawer never posted; the window's per-user place is now platform's config folder (`sot_config_dir_in`) for `settings.toml` and `keybindings.toml`, the launcher sets no `SOT_SETTINGS`, and the window ignores the daemon's `[trust]` section.
- **PREVIEW-PDF-STALE** (fe-ui) closed by the landing that fixes it, 2026-11-10: a PDF an agent rebuilt and badged as
  `show-result "$PWD/../<file>"` from its build folder kept showing the old version; the window took the path as sent,
  the daemon refused its `..` id, and the failure left the pane on what it showed, so each return to the row (the
  result never acknowledged) showed the old PDF again; the window now takes an agent's path in the tree's spelling, and a refused preview marks the pane's title (and the mark parks with the row's older bytes), and a reply for a badged file's newer re-fetch acknowledges its result.
- **TESTS-REACH-LIVE-COMM-HOME** (messaging) closed by the landing that fixes it, 2026-11-10: four destroy tests set no `SOT_COMM_HOME`, so a test run started from a session pruned, and took the registry lock of, that session's live comm folder; under test the one resolver now refuses a comm folder not beneath the temporary folder, so a test that forgets aborts the run with its name; every fixture that inherited the process environment's folder (the destroy, reauth, create-rollback and agent-environment fixtures) is isolated, and three argv tests now read no environment; a second landing isolated the four tests that resolved the folder through `HOME` or `USERPROFILE` with `SOT_COMM_HOME` unset (the gate's and the hosted runners' setting), one on every platform and three Windows argv tests.
- **GATE-SCOPED-MISSES-SHARED-CALLEE** (distribution) closed as not a gate defect, 2026-11-10: the scoped gate ran the
  same daemon test job, filters and home as the unscoped one; the test it passed was a race (COMM-GUARD-RACES-ENV).
- **BENEATH-TWO-WRITERS-WINDOWS** (platform) closed by the landing that fixes it, 2026-11-10: on Windows a write beneath a root kept its renamed file's handle, which shares no deletion, open through the folder's sync, so a second writer's rename over the same name was refused (access denied) for as long as that sync ran and failed once it outlasted the retry window, as `two_writers_of_one_name_each_publish_a_whole_file` did on a hosted run; the handle now closes at the rename, before the folder's sync. The red did not go with it: BENEATH-TWO-WRITERS-WINDOWS-RECURS holds the later reds (2 writer-side in 69 main runs before, 2 in 111 after), so this hold was not the cause of the hosted red, or not the whole of it.
- **CHAT-ROW-SWITCH-LAGS** (fe-ui) closed by the landing that fixes it, 2026-11-10: the Chat drawer lagged a row switch because a stopped watch's records were dropped and a first watch answered `pending` was asked again only after 1 s and at the next idle frame; the chat owner now parks the last two stopped watches that hold records and draws them at a switch back while the channel is read again, and asks a pending watch again at 250 ms and at 1 s, the idle loop sleeping to each ask (superseded by CHAT-SWITCH-RELOAD-TAKES-A-SECOND). Left: a first show still waits for the hub's snapshot and the window's own read, and held records older than the snapshot's oldest are as read, so an edit, a delete or a reply count of one made while its channel was parked does not reach the window (rules and tests in `rust/frontend/src/ui/CLAUDE.md`, "Chat owner").
- **CHAT-GAP-ASKS-DEAD-TARGET** (fe-ui) closed by the landing that fixes it, 2026-11-09: the chat owner keeps the daemon's refusal in its gap (`Gap(Some(code))`), asks `stale_row`, `stale_mapping` and `unmapped` no more until a row or link change, and shows a gap, for refused snapshot reads too with the read's code, only after the daemon's slowest snapshot; `too_many_watches` and `unavailable` keep the once-a-minute ask on purpose, since each can clear.
- **MONITOR-TENANT-REACHES-REPL** (fe-ui) closed by the landing that fixes it, 2026-11-09: `help::Pane::of_drawer` is the one exhaustive map from tenant to pane, and in a tenant other than the REPL (Terminal, Monitor, Help, Chat) typing, paste, the line-scroll chords and the wheel no longer reach the REPL; `help::DrawerInput::of` is the one decision their handlers match.
- **GATE-LEFTOVER-ESCAPED-HOLDER** (containment) closed by the landing that fixes it, 2026-11-09: `output_does_not_wait_for_an_escaped_pipe_holder` (`rust/containment/src/signal_output_bound_tests.rs`) passed and left its escaped `sleep 30` running, so a whole local gate whose `sot_containment` job started within 30 s of the end failed its census (`leftover <pid> sleep 30`); the escapee now holds the pipe only while the test's `keep` file exists, and the test removes the file and sees the escapee gone.
- **REGISTRY-TEMPFAIL-LOCK-TURN** (messaging) closed by the landing that fixes it, 2026-11-10: the registry lock's turn is process-wide, so other tests' holds of it counted inside a test's 1 s bound (on a hosted Windows runner a write holds it about 0.3 s, and a panicking test holds it through its backtrace); every test that takes the lock, rows' included, now holds `registry::lock::TURN_TESTS`, alone when what it asserts rests on a bound under 10 s, and `TestHome`'s commands wait the default 10 s.
- **SELECT-MARKDOWN** (fe-ui) closed by the landing that fixes it, 2026-11-09, before its window test: a selection in a rendered markdown preview is shared as the whole file lines its text was rendered from, with the file's text there; a rendered buffer with no map shares nothing.
- **SELECTION-CODEX-HELD** (agents) closed by the landing that fixes it, 2026-11-09: `TAKES_SELECTION` leaves `codex` out, so a Codex row answers a selection `no_agent`, not `held`, until the Codex wiring is built.
- **SCRATCH-PAD** (fe-ui) closed by the landing that fixes it, 2026-11-09: a drawable preview pane whose drawing the row's agent sees; the window draws and shares it, the daemon writes its picture.
- **STATE-FIXTURES-RUN-ONLY-AT-RELEASE** (fe-ui) closed by the landing that fixes it, 2026-11-08: the window's 13 State fixtures were compiled by the local gate and the per-landing run but run by neither; the per-landing run now executes them alone on Linux (`child fixtures` of the `window_minimized` target, under `xvfb-run` and Mesa's software Vulkan driver), and the redraw mutation leg's comment in `rust/frontend/Cargo.toml` names `release-gate.yml`.
- **SCRATCH-GUARD-PROBE-SHARE** (distribution) closed by 366a34551, 2026-11-08: in a hosted Windows run on main the scratch guard test's concurrent run ended with exit 1 before its sleep; the run kept no stderr, and the cause is inferred: with the file held open as a poll read holds it, the old probe's `Add-Content` fails ("being used by another process"), which the old test shows under a forced overlap. Each probe now writes its file whole under another name and renames it into place; the daemon probe's later line is appended with `File.AppendAllText`; a failure of the concurrent run now prints that run's stderr.
- **WIN-SAVE-HELD-OPEN** (platform) closed by 2658a328d and 4ec7bced6, 2026-11-08: on Windows the write beneath a root renamed with the classic replace alone, so a save of a file another program held open with delete sharing failed where `std::fs::rename` saved it; the rename now falls back to a POSIX-semantics replace by the same handle when the classic one answers access denied, and a link at the final name, to a file or a folder, is replaced on every system.
- **CHAT-WATCH-STALE-SLOT** (chat) closed by 585800d2f, 2026-11-07: a chat watch dispatch test failed on macOS in 2 of 6 hosted runs ("timed out waiting for the stale slot released by the owner") because the owner's snapshot could check the row before the test removed it; the snapshot marks `chat.watch.snapshot` and the test removes the row while it is held.
- **BENEATH-SUPERSEDED-WRITER-ERRS** (platform) closed by d79396550, 2026-11-07: the write beneath a root no longer checks the final name after its rename, so two writers of one name each answer Ok; Ok means the entry at the temporary name was renamed into place.
- **GATE-LEFTOVER-ENDPOINT-STUBS** (messaging) closed by 4ed49a71d and 61874b765, 2026-11-07: the endpoint gate suite's stubs left their `sleep 30` children running, and a gate whose last jobs included that suite failed its census; each stub now starts in its own group and is ended with it.
- **HOLD-CHILD-PASS-TORN** (platform) closed by bf04197f6 and fe6291036, 2026-11-07: the hold tool's child and the exit-process fixture's child wrote a file a test polls for by create and then write, so a test could read it empty (seen on macOS in a hosted run); both now rename a whole file into place.

- **CHAT-STOP-STATUS-UNDER-LOAD** (chat) closed by the landing that fixes it, 2026-11-07: a test race; `retire` reports at its bound before its thread reaches a late `request_stop`, and the test now reads what the stop sets only after the stop began, forcing that order once per run.
- **ROW-CLEAR-NO-SESSION-START** (agents) closed by the session-start hook landing: a Claude row leg's `--settings` (for legs started after the update) carries SessionStart on `clear` and `compact`, running the read-only comm session start, whose output names the handle and the handoff. Not covered: `/resume` typed in a live row, Codex rows.
- **DESTROY-SESSION-LIMBO** (fe-ui) closed by the landing that fixes it, 2026-11-07: destroying the session in view left the window on the default row, or, when another window or the command line destroyed it, on a session that no longer exists, and a session destroyed elsewhere kept its parked view, REPL state and tree slots; the view now moves to the next session in the Sessions list (below, else above, across computers), the pane is empty when none remains, destroying any other session changes nothing, and a row a listing no longer has loses its parked view, REPL state and tree slots.
- **ROW-ID-MINT** (rows) closed by f7905b1a5: a row id is unique within a process by count, not by the second.
- **GATE-TARGET-SHARED** (distribution) closed by d74ddbe77: the gate holds a lock on its target folder, and a second gate on the same target fails naming it.
- **LANE-BRIDGE-RELAY-HALF-CLOSE** (capsule) closed by 0f7cdf875: the throttled relay half-closes each destination as its copy returns.
- **INSTALL-WIN-UNBOUNDED-STEPS** (distribution) closed by 7cd579500, merged at 3678eaf20: the Windows process listing and end-state version asks are bounded at 60 s, and a listing with no answer is never "none runs".
- **SOTD-UNIT-RESTART-LOOP** (topology) closed by the landing that fixes it, 2026-11-13, seen by reading the code and a test, not in use: a `sotd.service` start refused by a daemon that answers on the socket or holds the daemon lock was restarted without limit (`Restart=on-failure`, `StartLimitIntervalSec=0`), every 2 s or every 152 s, and each 152 s try ran the relay refresh (reset-failed, a daemon-reload of the user manager, a restart of every relay socket) before it took the lock. Now the refresh starts only once the lock is held, and such a refusal exits `EXIT_SEAT_HELD` (69), which the unit lists in `RestartPreventExitStatus=`, so it rests until the next launch starts it.

- **CHAT-READ-REFUSED-AT-ZERO-OLDEST** (chat) [session] Closed on 2026-11-26 by the landing that fixes it. Seen by a session operating the product on the second 0.7.4 candidate, on 2026-11-26, on a hub connected to real Slack: every read of its paired channel with `sot-fe chat read` ended `refused failed`, exit 2, with no bound and with `--before` a known time and a time years before the workspace, while a read of one thread worked. The read asked Slack's `conversations.history` from `oldest=0.000000`, which Slack answers `ok: false`, `invalid_ts_oldest` (measured the same day, reads only: `0`, `1.000000` and no `oldest` are accepted, and `conversations.replies` accepts `0.000000`); the fake Slack accepted it, so no test failed. The read now asks from `1.000000`, `ScanQuery::new` refuses a zero lower bound unsent, and `fake_slack::History` answers a history read from `0.000000` as Slack does (the fake's `Teams` script and the backend tests' default page answer any `oldest`; `chat_mail_tests::a_channel_read_never_sends_slack_a_zero_lower_bound`, `api_tests::a_scan_rechecks_its_bounds_and_refuses_a_limit_over_999`, `traverse_tests::the_fake_history_refuses_a_zero_oldest_on_a_channel_and_not_on_a_thread`). The daemon's log said nothing of why the read failed; it now logs one line for a refused read, with Slack's code (`chat_mail_tests::a_refused_read_is_logged_once_with_slacks_code_and_never_a_message`). Not seen after the fix on real Slack (CHAT-READ-UNMEASURED).
