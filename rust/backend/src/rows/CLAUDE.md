# rust/backend/src/rows: rows (charter)

## Idea
A row is one project folder on this computer running one agent program (Claude Code, Codex) or none, in a terminal its
supervisor keeps (the capsule). The daemon registers the row under an id that survives restarts, starts and ends its
supervisor through one guard, keeps its phase, binds the comm handle its session declares, and shows its work-state:
what the row is doing, and whether it waits on its person.

## Contract (pass 3)

Guarantees, each with the mechanism it rests on.

Identity:
- A row's id survives every daemon restart and every refresh of its label. The id is minted once, at the first
  `workspace.create` of a slug (`Workspace::from_label`), written in the row's toml (`store::save`), loaded at boot
  (`store::scan_disk`), and `Workspaces::insert` keeps the id of a slug already registered. The toml is a projection of
  the registry: only `store::save` writes it, and a row changes through an op, never through its file.
- Fresh ids keep `ws-<slug>-<hex>`: a counter added to a seed from the process id and its start time makes each mint
  unique within the process. Across restarts a repeat is unlikely, not impossible. Test:
  `workspace::tests::repeated_and_concurrent_mints_of_one_slug_have_distinct_ids`.
- A row's comm handle has one answer, and no two rows hold one handle. The answer is `bound_handle`: the
  handle the row's session declared (`agent.join`), else the name the row was created with, unless another row declares
  that name. A join moves a handle: `set_agent_handle` clears it from every other row under the registry's write lock;
  at boot `store::scan_disk` keeps a handle several tomls declare only on the row the comm registry names as its last
  joiner (`clear_shared_handles`). This holds by construction: the declared cell (`handle::Declared`) is private to
  `handle.rs`, so the binding is read only through `bound_handle` (the list, the work-state, the liveness stamp, a
  join from outside any row) and the declared value only through `declared_handle` (the row's toml, the list's
  `agent_handle` field, and the wake, since a session that never joined has no mail to wake for); it changes only
  through `set_agent_handle`, `clear_shared_handles` and `clear_declared`. The stored name (`agent_name`) is the handle a
  row was created with, written into its pinned self file at its start when that file names nothing yet
  (`comm::identity::self_file::pin_row`; no `SOT_COMM_NAME` pin, decision 0031), and the prune's key; it binds a handle only through `bound_handle`.
- The default row is an inert anchor when its agent is `none`, on every runtime (`anchor::is_inert_default_anchor`, the
  one predicate). Every daemon start registers the default row again (`seed_default_row`), and one already on disk is
  seeded from itself: `Workspace::facts` copies every fact of a row and names every field, so a field added to the row does
  not build until it is said there whether it goes along, and the start changes only the label's spelling, the project root
  it was given and the runtime, which is `capsule`. So a default row that has an agent, a session like any other, keeps its project, its account,
  its declared handle and its creation. `Workspaces::insert` keeps the row it is given whole and changes its id alone, so a
  same-slug insert leaves no field behind either. Tests: `store/tests.rs`:
  `boot_changes_only_the_label_the_folder_and_the_runtime_of_the_default_row`,
  `boot_keeps_the_default_rows_declared_handle`, `boot_keeps_the_default_rows_creation`; `anchor_tests.rs`:
  `a_first_launch_seeds_an_inert_default_row`; `registry_tests.rs`:
  `a_same_slug_reinsert_takes_the_new_rows_project_account_and_chat_mark`.
- A row does not keep its file watcher: the connections that show the row do, and the row holds it weakly
  (`Workspace::watch`, called at a connection's `workspace.activate`; files' contract has the rule, its tests and limits).
  `Workspaces::insert` starts no watcher; it resolves the row's folder, so the list's `canonical_root`, the spelling of the
  paths a watcher reports, is known before anyone shows the row.
- A row's project is the person's word, kept on the row, and checked against nothing (wire guarantee 22). It is two
  toml keys (`project_workspace`, `project_node`), written only when the row has one and read only as a pair of ids
  within the bound (`ProjectRef::refusal`), so a toml written before the keys, or a hand-edited one, reads as no project.
  It is set at `workspace.create` (the request's `project`, refused with `bad_project` before any state changes) and
  changed only by `workspace.place`, through `Workspaces::set_project_on`, which writes the cell only while the row it
  was given is still the registered one. `workspace.place` takes the row's `capsule_guard` as `agent.join` does,
  saves with `store::save` (the one writer, whose strip list `TOP_KEYS` holds both keys, or each save would append a
  second copy), and on a failed save puts the cell back and answers `persist_failed`, so memory never holds a project
  the disk does not. A same-slug `workspace.create` that replaces a row takes its project from the new request, as it
  takes the rest of its metadata, and a daemon start keeps the default row's (above). No daemon checks a project against the shared workspace, and none reads it to place a
  session. `work_state::project_of` answers from the row, and `states` and `workspace.list` call it for each entry.
  Tests: `ops/place_tests.rs` (`place_sets_replaces_and_clears_the_project_in_memory_and_in_the_toml`,
  `place_refuses_a_bad_project_and_an_unknown_row_in_words`,
  `a_place_whose_save_fails_leaves_the_project_as_it_was`,
  `place_refuses_a_projects_chat_and_it_stays_its_projects_chat`,
  `place_after_a_destroy_that_held_the_guard_does_not_bring_the_row_back`);
  `store/tests.rs::save_load_round_trips_the_project_and_an_older_toml_has_none`;
  `work_state/tests.rs::a_session_of_this_daemon_has_the_project_its_row_keeps`; and, through a real daemon started
  again on the same state, `tests/capsule_workspaces/project.rs::a_session_placed_in_a_project_keeps_it_after_a_daemon_restart`.
- A project's chat is the session `workspace.create` makes for a project when no folder is given (the request has a
  `project`, an empty `project_root` and `project_chat` not false; wire guarantee 22). `ops/project_chat.rs` owns it.
  A project has several chats. A running one is a row marked `project_chat` (a toml key, written only
  when set, and `workspace.list`'s `project_chat`) whose project is that project's, and a plain create of the project's chat answers the first
  running one, in the registry's order, with `existed: true` and makes nothing, whatever name it carries; it makes one when none runs, and one with `another` makes
  one more whatever runs. A claim keyed by the project (`claim_create`,
  with a `:` no slug holds) makes the creates of one project's chats take turns, a second in flight refused with `chat_being_created`, and `workspace.place` refuses a chat's
  row with `chat_stays`, whatever project it names. The first chat's folder is `<home>/sot-projects/<name>-<node>` under the
  account's home (`agents::accounts::account_home`): `<name>` is the request's `project_name` (the only use the daemon
  makes of it) reduced to ASCII letters, digits and hyphens, lowercased, at most 40 characters, `project` when nothing
  is left, and `<node>` the first 8 characters of the node's id through the same filter (`x` when none passes), so no
  other character a name or an id holds reaches the path. A chat is made at the first of that name, `-2`, `-3` and so on
  after it that is not there or is an empty real directory, and is named by its folder; another chat's folder, a file or a
  link at a name is passed over and left as it is (`next_chat_folder`). It is made, with `sot-projects`, by platform's one owner-only
  directory call (`secure_private_dir`): on Unix a folder that is already there must be a real directory, the account's
  own, with no group or other bits, and one that is open to the group or others is refused with
  its words (`chat_folder_refused`) before any row is made and with nothing created by the refusal; a folder that is
  there, private and empty is used again. On Windows, where that call creates the folder and checks nothing (platform's
  guarantee 11), no project's chat is made: the create is refused with `chat_folder_refused` and words saying that a
  project's chat is not made on Windows until its folder can be made owner-only, before any folder or row is made
  (`not_made_here`; the Windows-only test `a_projects_chat_is_refused_on_windows_before_anything_is_made`). Elsewhere the row
  is created in that folder by the ordinary create path, so the ordinary gates apply (the root's one-session rule, the
  label's slug, the agent's folder trust). Not shared, and what that rests on: the folder is in the person's home and,
  on Unix, owner-only; the session runs under the person's own OS account; nothing in the daemon writes a project's
  chat, its folder or its transcript to the shared workspace (the create reads and writes the registry, the row's toml,
  the folder and the chat's record in it, and nothing else), and no code of the daemon passes a row's folder to the shared link (a folder
  reaches the shared workspace only if a person or a session runs a `sot-fe shared` command that names it); and the
  transcript is in the agent's own config folder, where this daemon reads the start of one conversation's file at a reopening
  (below) and copies nothing. A create that ends without a row, refused at a gate (no Codex, a label in use, the daemon ending) or failed at the
  start, takes the folder it made with it (`MadeFolder`, whose drop removes it before the create's claims end), so no empty folder that no list shows holds a chat's
  name. The folder is made before the gates, not after them, since the launch recipe among them resolves it. What the call that makes it says it made is what goes: a
  folder that was there before, a reopened chat's among them, stays, and so does one that something else was put in meanwhile, since
  the removal is of an empty folder alone. `sot-projects` stays too, empty or not: it is every chat's, and another project's create may
  just have verified it. Limit: a daemon that ends in the middle of a create leaves the folder, and the next create of the project uses it again while it is empty. The chat's folder also holds the links the hub makes when a person opens
  a place of the project (`link_place`, called by the shared service; `rust/shared/CLAUDE.md`, guarantee 23): each at
  `code/`, `data/`, `results/` or `references/` with a name from the same filter (`place` when nothing is left of the address), beneath the chat's
  root as its files resolve it and following no link (platform's `link_beneath`), and nothing removes one. What "not shared"
  rests on still holds: a link names a folder of this computer, and neither it nor the folder it is made in is written
  to the shared workspace. Tests: `ops/project_chat_tests.rs` (the turns:
  `a_second_create_of_a_projects_chat_waits_for_the_first_to_end`, held at the point `rows.create.chat`), `store/tests.rs::
  save_load_round_trips_the_project_chat_mark` and, through a real daemon started again on the same state (not on Windows),
  `tests/capsule_workspaces/project.rs::a_project_chat_is_made_owner_only_once_and_a_second_start_goes_to_it`; and
  `ops/project_chat_tests.rs::another_chat_gets_the_next_free_folder_and_a_plain_create_goes_to_the_first_running_one`,
  `a_create_that_ends_without_a_row_leaves_no_folder_it_made` (each refusal, with no folder there and with an empty one) and
  `a_folder_that_is_not_kept_goes_only_while_it_is_empty`.
- A project's chat is kept when its session ends: its folder stays, and `.sot/chat/record.toml` in it says what it was. The
  record is written by `store::save` with the row's own file, and holds that file's keys and `host`, this daemon's declared
  host, since computers that share a home share `sot-projects` (`store/chat_record.rs`). It is written beneath the root the
  chat's files resolve, following no link (platform's `write_beneath`); one that cannot be written is logged and does not
  fail the save. Every end of a row comes through `run::end::remove_row_files` with its run ended (a destroy, a window's
  close, a start's cleanup, the row a past end could not remove), and there `note` adds what goes with the row's state
  folder: `conversation`, the id agents' `conversation::named` answers, and `used_at`, the newest of the row's own activity
  the last prompt that named the conversation and the time noted before. A later save, and an end whose session named no conversation, keep the
  conversation noted before. A create whose start fails makes the record what it was: gone, with the folders made for it, also where
  its file could not be written, so the chat's folder is empty again and goes with the create that made it. A daemon's start notes every chat's row the same way before any agent starts (`scan_disk`), since after the
  computer's restart each agent starts in a new conversation, whose leg first removes the file that names the old one: a chat ended then with
  nothing typed comes back in the conversation it had, and a row with no record gets one. The start is no use of the chat, and a record that
  would say the same is not written again.
  What an ended chat is: one function lists them (`ops/kept_chats.rs`, `ended`), and nothing marks an end. It takes each
  entry of `<home>/sot-projects` that is a real directory of the account's own, whose record is a regular file of at most
  64 KiB in real folders that reads as a row marked `project_chat` with a project and this daemon's `host`, and whose folder
  is no registered row's root, as the row holds it in memory (`Workspace::canonical_root`): the list is answered in the connection's loop, and asks
  the file system nothing of a row's own folder, which can be on a drive that has stopped answering. The folder a record is found in is the chat's, and a path in the record is never used.
  `workspace.list` answers them as `ended_chats` (wire guarantee 22), the last used first, read in the blocking task that
  reads the registry; `workspace.destroy` says `chat_kept` when the record is there after the end. An ended chat is no
  row, so no daemon start starts one.
  Reopening: `workspace.create` with `reopen` takes the claim of the chat's slug, finds the name among the ended chats by
  comparing it with theirs, never as a path (`kept_chats::find`), and answers a chat whose folder a registered row has as its
  root with that row and `existed: true`; a name that is neither is `no_such_chat`. It then goes on as an ordinary create of
  a project's chat in the folder found, with the folder's name as its label and the project, the agent and the account of its
  record, so every gate of a create applies and the session gets an id of its own; nothing else of the ended session comes
  back but its conversation. A Claude chat's first leg resumes the recorded conversation when `transcript_refusal`, the
  check an account move makes, refuses nothing for the chat's account and folder (`Ended::leg`, on the blocking pool); the
  `--resume <id>` is that first run's only. Otherwise the leg is the ordinary one and the answer's `reopened` says why: none was
  recorded, Claude Code no longer has it (it deletes a conversation's file 30 days after its last use unless its settings
  say longer), it was not started in this folder, the chat runs Codex, whose conversation is recorded and not brought back
  yet, or it runs no agent. A reopening that fails leaves the chat ended, with its record as it was.
  Deleting: `workspace.delete_chat` (`kept_chats::delete`, a job) takes the same claim, held until the folder is moved (one
  held by a create, an end or another delete is `chat_running`), finds the chat the same way, and moves its folder whole to the trash with files'
  `trash_file`, `sot-projects` being the root its fallback is made in: the system's trash, else
  `<home>/sot-projects/.sot-trash/<time>-<name>`. The links in it to the project's places go with it, and the chat's own
  name is never followed, so a link put in the folder's place meanwhile is moved itself and what it leads to stays. A chat that a
  registered row runs in, or beneath whose folder one has its root, is `chat_running` with the session named; a name no ended
  chat has, a path among them, is `no_such_chat`; a trash that fails is `chat_delete_failed` and the chat is still listed.
  Every window is told by `workspace.changed`, `action` `chat_deleted` and the chat as `slug`. Never touched: a running chat's
  folder, another chat's or another computer's, what a link in the folder leads to, the shared workspace, and the agent's own
  file of the conversation. A folder put back by hand at `<home>/sot-projects/<name>`, from either trash, is an ended chat
  again at the next list and reopens in its conversation, since its record lies in it. Nothing empties
  `sot-projects/.sot-trash`. On Windows, where no project's chat is made, no ended one is listed. Limits: an ended chat is listed only
  by the daemon of the computer it ran on, told by its declared host, so one made under another name of that computer is
  not listed; a chat that ended before the record was built has none and is not listed; a chat taken out of its project by
  a hand edit is not listed once it ends; an end whose session's hooks named no conversation (an agent that had no prompt
  since the update that brought the hook, or none at all) records none, and a session reopened, cleared and ended with nothing
  typed after it comes back in the conversation before; a chat whose agent the daemon starts again after its computer's
  restart, or after a crash that the watchdog does not resume, goes on in a new conversation, which is the one recorded once a prompt names it;
  a session outside this daemon (a terminal, another computer that shares the home) working in a chat's folder is not seen
  by the delete, and the claim is on the chat's name, so a session a command line makes in the folder under another label while a slow trash runs
  is accepted and its folder then moves away under it; a new chat can take a deleted one's name and folder path, with what is kept elsewhere by that path; and Claude Code can ask in the pane whether to resume a long conversation after a long break, which the person answers
  there (its documentation; not seen here). Tests: `store/chat_record_tests.rs` (`a_chats_record_follows_its_row`,
  `a_sessions_end_notes_its_conversation_in_the_record`,
  `a_start_notes_the_conversation_a_restarted_computers_agents_would_lose`),
  `ops/kept_chats_tests.rs` (`an_ended_chat_is_a_record_in_its_folder_that_no_session_holds`,
  `a_reopened_chat_resumes_its_recorded_conversation_or_says_why_not`,
  `a_reopening_finds_its_chat_by_name_and_a_failed_one_leaves_it_ended`,
  `a_row_is_told_from_an_ended_chat_with_nothing_asked_of_its_folder`,
  `a_delete_moves_only_an_ended_chats_own_folder_to_the_trash`, `a_link_put_in_a_deleted_chats_place_is_not_followed`),
  `tests/daemon_lifetime/gated_end.rs::a_chat_the_last_windows_close_ended_is_listed_ended_and_a_start_starts_none` and, the whole
  life of a chat over a real daemon with a stand-in agent, the installed prompt hook and a stand-in `gio` that fails,
  `tests/capsule_workspaces/project.rs::an_ended_chat_is_reopened_in_its_conversation_and_a_deleted_one_goes_to_the_trash`, and there
  `a_chat_ended_after_its_computers_restart_comes_back_in_its_conversation`.

Supervisor:
- Windows Codex runs directly in ConPTY. At `workspace.create`, `ops/create.rs::check_create_host`
  gets the executable and parameters from agents before it writes a row. Missing Codex, missing Node
  and an unknown shim layout return `unsupported_agent_on_this_host`. A new supervisor resolves again.
  A reset replays its command. The daemon starts the supervisor in the project folder. The ConPTY
  producer inherits that directory. No Ship of Tools script or launcher stays between them. For npm,
  Node runs Codex's own launcher and stays as the native program's parent. Only the entry file and
  manifest are checked, so a missing optional platform package fails in the pane.
  The first turn joins under the pinned identity, deriving a handle for an unnamed row. The list
  sends the declared handle and `codex_terminal_only`. See [Codex on Windows](../../../../docs/src/guide/codex-windows.md)
  for the marks and limits. `work_state::shown_of` reads the same bound state and reason as on Unix.
  Stop checks mail on a busy row. The daemon queues a wake to a bound conversation even at rest.
  See `tests/codex_windows.rs` and the agents contract, guarantees 3, 6, 7 and 10.
- One guard per row. Every change to a row's supervisor (create, start on attach, the boot resume, the watchdog's
  restart, reauth, destroy) and a join's save holds the row's one lifecycle guard for its whole duration and rechecks
  the row once it holds it (`Workspaces::capsule_guard`, minted only for a registered row, under the registry's write
  lock, and dropped with the row by `remove_by_id`).
- No second supervisor over a live one. Every start path reaches one launch (`spawn::detach::spawn_detached_supervisor`),
  which claims the row's authority fence (`supervisor.lock`) before it forks; a claimed fence forks nothing, and the
  start is told the authority is pending (`run::admission`), never success. On Unix the durable parent holds the claim
  (`spawn/durable/`), so neither the daemon's death nor a second birth takes an accepted birth's fence.
- The watchdog's restart budget is the one restart budget for a row's agent: the supervisor never starts the agent a
  second time on its own. An agent that cannot start is a count, not a rate: after five consecutive restarts of
  supervisors that never reached `ready` (the supervisor's own word: its watch told `ready`, which it does once the agent
  has lived 2 s, before it ended; one that died before any watch named it, or whose agent ended sooner, never did) the
  next exit marks the row `terminal`, however long the starts and settles take, and the count resets when one reaches
  `ready`; restarts of supervisors that did reach `ready` keep five within 60 s (`RESTART_BACKOFFS` 1, 3, 7, 15, 30 s
  either way). The watchdog reads the supervisor's exit: 0 ends it, 69 marks the row `terminal`, 70 leaves the row to
  the next attach, and every other end restarts it in the supervisor's `--resume` mode within the budget: 75 (the agent
  could not be spawned), 76 (it started and ended with no end asked for) and a killed supervisor (no code). The agent dies
  with a killed supervisor within capsule guarantee 2's limits: on macOS an agent that ignores SIGHUP can outlive it. The
  restart spawns the row's own recipe, never a reauth's `--resume`, and a trust restart (below) reruns its leg's own argv.
  A run that was cut short comes back in its conversation (`cut_short`, `last_run`, read under the guard once nothing
  answers): the run's `ended` record (capsule) holds a signal or a code other than 0 with no end asked for, or there is no
  record because the supervisor was killed and its agent with it, and the session's hook had named a conversation (agents'
  guarantees 2 and 7). Code 0 is the agent's own end (its exit command, an end of input), so it starts a new conversation,
  as a run that was asked to end and a record that cannot be read do. A resume is not repeated: the supervisor that ended
  must have been told `ready`, and no other that had may have been restarted within the 60 s (`Budget::may_resume`), so a
  conversation whose record is missing, or whose resume crashes the agent, is followed by a new one. The restart's log line
  names the exit code, the signal and the conversation. Limits: a second kill within 60 s of a restart starts a new
  conversation; an agent that ends with another code at a person's own exit comes back in it, and the same exit within 60 s
  then starts a new one; the turn that was running is not run again, and what the agent had started is gone; an
  agent that has had no prompt since the update that brought its hook names no conversation, and one killed between a
  `/clear` and the next prompt comes back in the conversation before the clear; a resume whose launch fails is not tried
  again; a conversation whose agent is cut short again and again, each time more than 60 s after its restart, is resumed each
  time; and only the watchdog's restart resumes: the boot resume, an attach to a row whose agent died while no daemon ran, and
  a dial that reaches an adopted row between its agent's end and its watchdog start a new conversation
  (docs/defects.md: BOOT-RESUME-STARTS-NEW-CONVERSATIONS). Tests: `run::watchdog::tests`
  (`only_a_run_cut_short_brings_its_conversation_back`, `a_conversation_is_never_resumed_twice_in_a_row`) and
  `capsule_workspaces::resume` (`a_killed_agent_comes_back_in_its_conversation_and_a_resume_that_fails_is_not_repeated`,
  `an_agent_that_exits_starts_a_new_conversation`). The watch record (`Workspace::watched`:
  the supervisor the row's watch last named and whether it told
  `ready`) is written by the observer, kept when a watch reconnects to the same supervisor, and read by the watchdog at
  an exit. Every outcome is bound to the spawn it came from: the row counts the spawns this daemon makes
  (`Workspace::begin_spawn`, under the row's guard just before each spawn, which also clears the record), and an
  observer's round and a watchdog each carry the generation they began under. A watch's first reply from a round that
  began before a spawn is refused (it may be the supervisor the spawn replaces); an exit is acted on, under the guard,
  only while the row is still at its generation, so an old supervisor's 69 never latches its replacement and an exit a
  spawn's watchdog already handled is never handed to a second one. A 69 marks the supervisor the record names
  `terminal` on its own word; a 69 with no record (the supervisor exited before it answered, as every bootstrap failure
  does) and the give-up mark the row `terminal` under the row's guard, rechecked once (`may_mark_terminal`: registered,
  not already `terminal`, and nothing answers: `unreachable`, or `stopped`, which only Windows can read of a first
  start whose supervisor has not taken its fence). Limit: a spawn refused as contended also begins a generation, so the
  live supervisor it found loses its record and its exit is left to the redial.
  Beside the watch record, under the same lock, the row keeps in memory only the leg record a folder-trust restart
  reads: the argv of the Claude supervisor spawned at the current generation whose agent has not yet shown its main box
  (a resume over an ended run starts no agent and leaves it open until the next spawn), and whether such a restart ran
  with no main box since; an episode ends when a main box shows. `open_trust_leg` is called after `Spawn::Started` by
  the start path and by the watchdog's restart, never for a Codex row or a failed spawn; a leg's own `--resume <id>` is
  in it. The next `begin_spawn` closes the leg. `take_trust_leg` answers `NotOpen` (no leg at that generation), `Spent`
  (a leg was open after a restart already ran: at most one per row per episode, whatever the agent does) or `Outside`
  (the root is not under the trust scope), closing the leg for the last two, or hands the leg out and spends the
  episode; `trust_passed` clears both.
  The trust restart (`run/trust_restart.rs`, `restart_at_trust_dialog`) is called by the dialog tick when a Ready Claude
  row's open leg shows Claude Code's folder-trust dialog (messaging's `startup_of`). Under the row's guard, tried and
  never waited on (busy: tried again at the next tick), at the leg's generation, it first checks that a leg is open
  (none: nothing more is done or looked up), asks `agents::folder_trust::under_declared_prefix` for the row's root
  (outside: the leg is closed at once), declines while a Claude leg on the same trust file
  (`agents::env::effective_claude_trust_file`'s answer for the row's account, the key each preparation marks) was
  prepared by this daemon less than 2 s ago (tried again at the next tick: Claude Code's own start-up save and the
  restart's record are the same unlocked write), takes a run permit (a closing gate refuses) and the `sot-capsule` path,
  then takes the leg, which spends the episode, stops the supervisor (returning after its process ended) and spawns it
  again through `spawn_and_watch` with `StartMode::Resume` and the leg's own argv, `--resume <id>` of a reauth kept. A
  stop records no end (capsule guarantee 10), so the replacement starts the agent at once, and its spawn prepares trust
  again, which records the entry. The steps with no side effect come before the take, so a refusal spends nothing. Never
  keys. Fences: the old supervisor's watchdog acts only at its own generation and never restarts a stop (exit 0); a boot
  resume and a reauth hold the same guard; a destroyed row no longer resolves; the permit across the stop and the spawn
  makes a close wait. The restart logs itself: the restart at info (with the argv), a second dialog before a main box
  and a root outside the prefix once each at info, a failed stop or spawn at warn with the argv. Limits: the record is
  memory only, so a daemon restart forgets it (a leg this daemon adopted is never restarted, and a daemon start allows
  one restart per episode); the 2 s check is of this daemon's own starts (another computer's, or a session outside any
  row, is not seen) and is made before the stop, not before the spawn's write, which can follow the stop by up to 30 s;
  a sweep that restarts waits on the stop (30 s) and the settle, delaying the other rows' stamps; a stop or spawn that
  fails leaves the row resting (until it is opened, whose start is the recipe, losing a reauth's resume) or at its
  dialog; on Windows a contended spawn reports `Started` and exits 70, so the record can hold the argv of a supervisor
  that never ran while an earlier one runs, and a restart of that one would rerun the recorded argv; macOS's reading of
  the dialog is uncaptured (a wrong reading fails closed: no restart); an accepted entry under a key Claude Code spells
  otherwise spends the one restart and the row reads red. Tests: the unit tests of `run/trust_restart_tests.rs` and the
  four of `work_state/dialog_tests.rs` (a leg's dialog goes to the restart and is not stamped, a leg is read with no
  handle or red by its question, the main box closes the leg, and a dialog the restart leaves is still stamped red);
  `capsule_workspaces::work_state` runs a reauth's restart and a watchdog's, each with a stub that loses
  the record, and the `Started` arms themselves are covered only by those two cases.
- On Windows `workspace.restart` returns `not_needed` after decoding the request. A new launch cannot
  repair a missing binding. On Unix `workspace.restart` (`ops/restart.rs`) stops a Ready Codex session's agent and starts it again, in a new conversation,
  so the new leg can carry the row's hooks. It is the remedy for the mark (`not_woken_by_mail`) and for nothing else. The stop
  and the spawn are the trust restart's, moved into one owner (`run/respawn.rs`, `Respawn`, implemented once by
  `LiveRespawn`; the trust restart's `TrustEffects` keep only the scope and the recent start). It resolves the session as
  typed (a slug or an id, never the default row) and refuses, each before any effect and in this order:
  `unknown_workspace`; `own_session` (the request's `by` is a claim of the asker's own row id, as a `pty.input` origin is,
  and the row it names, resolved like the session, is refused whatever name the session was given; a client
  that leaves `by` out is not refused, so this is a convention, not a check of who asks; the CLI, `sot-fe restart` of agents'
  contract, sends `$SOT_WORKSPACE_ID`); `not_codex`
  (any other kind, `none` included); `not_ready` (a shown phase other than `ready`: a row that was never started, ended,
  queued or unreachable is opened from the window, which starts it); `not_needed` (messaging's `not_woken_by_mail` does not
  hold for the row's folder, so a restart is not needed and would end its conversation); `busy` (this
  host's registry entry bound to the row carries the `floor` fact, read by `work_state::turn_runs` beside `shown_of`
  through the one entry lookup, so a Codex approval during a turn refuses too); `registry_unreadable` (the registry is read
  fresh through `try_read_comm_agents`, and one that is missing, unreadable or malformed leaves no way to tell a turn, so the
  restart fails closed); `in_progress` (the row's guard, tried, never waited on); `closing` (the run gate). The row's recipe
  and `sot-capsule`'s path are then resolved (a failure is `launcher_unresolved` or `capsule_unlocated`, still before any
  effect), the guard and a start permit are held across both effects, the supervisor is stopped, and a new one is spawned
  with the row's recipe in `StartMode::Resume`: a stop records no end, so the new leg starts the agent at once, in a new
  conversation that reads the handoff and polls its mail. The answer is `restarted`, `stop_failed` (no spawn; the agent may
  still be the one it was) or `not_started` (the agent ended and was not started again; opening the session starts it),
  each with the failing step's error as `detail`. The op reads no screen and types nothing. It logs at info, and the
  failures at warn, with the slug and the asking connection's client id.
  Limits. `restarted` says the agent was started again, not that mail now wakes it: the new leg is hooked only where this
  computer's install lets its launcher stamp the marker (the plugin cache with one version, the selection script, a Codex
  that accepts `--no-daemon`), so on a computer where it cannot the session is marked again, and each run ends another
  conversation; the CLI's success line says so. The busy check rests on the `floor` fact reaching the row's own registry entry, which
  the global work-state hooks write; for an agent started before the update that is unmeasured (a leg that ran without
  `--no-daemon` may keep its session in Codex's shared background server, where its hooks may run in another environment and
  write another handle's entry or none, and then `busy` never refuses), and a leg of 0.7.3 whose turn an Escape ended keeps
  the fact until another turn ends, so an idle session reads `busy` until then. A turn that begins between the check and the
  stop, a window of one registry read and one socket round trip, is ended with the program; text typed in the session's
  input and not sent is lost. A hooked leg still starting is marked and so admitted (the list's limit above). A 0.7.3
  supervisor's stop is read from its contract (row protocol 1 in both), no test runs one; no live row has been restarted.
  Tests: `ops/restart_tests.rs`'s `a_restart_checks_everything_before_it_stops_and_stops_before_it_spawns` (a recording
  `Respawn`: each refusal makes no call, a stop that fails spawns nothing, a success is stop then spawn with the recipe's
  argv) and `a_restart_leaves_a_woken_session_the_askers_own_and_one_with_an_unreadable_registry_alone`,
  `work_state/tests.rs`'s `a_floor_fact_on_the_rows_own_entry_is_a_running_turn`, and `tests/comm_wake.rs`'s
  `a_codex_session_started_without_its_hooks_is_restarted_and_then_woken_by_mail` (the stand-in `codex` and the real `ccx`:
  refused as its own, with an unreadable registry and while a turn runs, restarted once the plugin cache is staged, the
  marker and the queue after it, then refused as not needed).
- A supervisor this daemon did not launch (found alive at boot) is watched all the same, and its exit is restarted
  within the same budget with no selection. At a watch's end the observer waits for the supervisor's process to end
  (`Watch::end`, at most 5 s), so a decision is not taken while the exiting supervisor still answers or holds its fence;
  if the process ended, the cell reads `unreachable` (a rest does not outlive its supervisor; `terminal` does), and if
  nothing owns the row, no spawn has begun since, and the watch did not carry exit 0 (a stop, which nothing restarts),
  it takes the row's guard, checks again, and installs a watchdog whose first outcome is the exit the watch carried
  (none for a kill), exactly as a child's. The watchdog announces its ownership before the install returns, under that
  guard. Limits: a supervisor whose death is not confirmed within `Watch::end`'s 5 s (a slow teardown, a listener lost
  for good) is left to the redial, whose failed dials establish no exit, so it reads `unreachable` or keeps its rest
  until it is selected; a row whose recipe cannot be built is logged and left as such.
- A row a 0.6 release left is retired before it is started or ended (`spawn/retire_06.rs`, kept until the installer
  refuses an install over 0.6 below 0.7.0, since a 0.6 computer updates straight to the newest release and never passes
  through 0.7.0). A 0.6 `stop` ends only the supervisor: its terminal (`sot-capsule run`) and the agent under it live on, so a
  start over such a folder would run a second agent beside the old one. The folder is known by its layout (an entry
  named `voyages`, `drawer.voyage`, `supervisor-journal` or `rollout-evidence.json`, or `drawer.voyage.` and more; a
  0.7 folder costs one directory read), and one function, called by the launch (`spawn_detached_supervisor`, before
  anything starts) and by `end_run` (before it judges a row; a Cleanup boot ends rows without resuming them), does
  the rest under the row's guard. It dials the old supervisor's frozen lane (`supervisor-<h>.sock`, the pipe on Windows;
  the frames are restated in the file, with the two 0.6 fixtures beside it as test data) through the challenge,
  sending nothing to a peer that does not prove. A `ready` run is asked to end (`end_run` on the voyage its status
  names; a starting or ending supervisor is waited out, 90 s for the whole wait). A supervisor resting after an end is
  decided before it is stopped: it is the retire's own end when the 0.6 journal holds a closed or verified `end_run` on
  that voyage with the retire's operation id (`sot-retire-`) and no other, and otherwise a person's, which is written
  as the row's `ended` (`mark_end_requested`) before `stop`, since the live supervisor is the only witness of an end
  that no journal holds. Then `stop` (5 s for its reply), the connection dropped, and 20 s for the process to exit,
  else it is re-verified and terminated and given 10 s more. On Linux the row's scopes are then ended, whether or not a
  supervisor answered: the supervisor's own, captured before it is stopped, and every one the durable `row-scopes`
  record remembers, so a retry after a daemon's death still ends a descendant that left the process group; a scope that
  will not empty is an error. Last, with the row socket silent, every 0.6 terminal's `writer.lock` is tried and dropped
  at once (a held one is an error naming it, since a terminal that outlives its supervisor is 0.6's design and only
  the person can end it), a requested end the journal holds is made durable before anything moves, and the layout moves
  into `.retired-voyages/`. The fence is taken for that step only when `supervisor.lock` exists: a folder that holds
  the layout and no fence file never started, and the retire never creates the start marker (it moves the layout
  without the creating fence). An end the retire asked for is not a person's, so such a row starts again: its
  supervisor in resume mode, its agent by the ordinary recipe, which carries no `--resume` (agents' guarantee 2), so
  the agent begins a new conversation and the earlier one comes back only by `/resume` in the row. An end a person
  asked for under 0.6 is kept, so the row rests until selected: it is read from the live supervisor's rest (decided
  before the stop, above) or, when none lives, from the 0.6 journal (a closed or verified `end_run` on the pointer's voyage whose id is not the retire's; a completion entry that is present and not a
  regular file, or anything else that cannot be read, rests the row, since a wrong rest is undone by one selection and
  a wrong start cannot be undone). A retire that fails leaves the row `unreachable`, retried at every start, never
  latched `terminal`. The boot resume retires every such row at once, each in its own task, before the semaphore that
  bounds spawns: a retire spawns nothing, so twenty 0.6 rows cost the slowest one (about 135 s worst case, a few
  seconds usually), plus the resume. Limits: ends are in waves of `LANE_CONCURRENCY` (a close or a Cleanup boot that
  meets 0.6 rows ends them four at a time inside `SHUTDOWN_BOUND`; a row not ended by the bound is counted not ended,
  stays registered and is retired at the next start); a descendant of a 0.6 agent that left its process group is ended
  only on Linux by the scope, on Windows by the old ConPTY job and on macOS by the process-group hangup (0.6's own
  limit); on macOS the retire inherits platform's residual that a kill by number may meet a reused number
  (`challenge_macos.rs`: about 10^5 process creations between two adjacent syscalls), and nowhere promises an
  unconditional proven-process kill there; an unregistered 0.6 folder is never retired and the whole-folder sweep keeps
  its rules; between the install and its row's retire a 0.6 session's `send` and `poll` fail (`FAILED`, exit 1) and never file mail or
  move a cursor, and `start` prints its refusal, while an identity lookup may still answer the row's own old name from its
  self file; rows of main builds
  from 6a to 6c-1c1 are not read; a 0.6 window's attach-only drawer (an opt-in the product never wrote, Windows only)
  ran a capsule on the state root itself, which no 0.7 code ends: it ends at the next reboot or by hand.
- No start begins once the close has begun: `Workspaces::begin_start` refuses after `close_gate_and_settle`, which waits
  for the starts already admitted (`gate.rs`).
- A computer's boot starts its rows a few seconds apart. The boot resume (`run::resume::resume_all`) begins a row whose
  supervisor does not answer (every row after a boot) at least `BOOT_START_SPACING` (3 s) after the last such row, in
  the order a window's strip shows rows by default (a row waiting on its person, then done, working, waiting and the
  rest, the newest stamp first; one read of the registry, bounded at 3 s, after which the order given stands), and still
  holds at most `LANE_CONCURRENCY` spawns at once; a row whose supervisor answers (a daemon restart's) takes no turn of
  its own (`pace_starts`). Until its turn such a row lists its phase as `queued`, not `unreachable`
  (`Workspace::shown_phase`), and none reads `queued` once the resume has returned. Limits: the pace is a fixed
  time, not a reading of the computer's load, so a slower computer or a heavier agent still overlaps several starts;
  mail to a queued row is filed and waits for the row's turn (the wake types only into a `ready` row);
  only the boot resume is paced, so an op that resumes an absent row (a person's attach, `lane.connect`, `pty.input`,
  `pty.screen`) starts it at once, outside the pace, and its turn then spawns nothing, and the watchdog's and a reauth's
  restarts are not paced; the order repeats the window's strip rank (`activity_rank`) without its result badge. Tests:
  `run::resume::pace_tests` (the spacing, the order, the whole resume's queue and clear, the bounded read),
  `workspace::tests::a_row_waiting_its_boot_turn_lists_as_queued_until_it_starts`.
- A row's phase follows its current supervisor, run by run. The phase cell is written by the observer through
  `Workspace::apply_phase_observation` (and `begin_supervisor_epoch` when a watch names a new supervisor), and by the
  watchdog's terminal marks (`apply_phase_observation` for the supervisor the watch record names, `latch_terminal`
  under the guard). `apply_phase_observation` rejects an observation from a supervisor other than the cell's epoch and
  latches `terminal` (for its supervisor) and `ended_no_respawn` (for its run: a supervisor's runs order by their ids, a
  resting supervisor reports the run it rests on, a lower or unnamed run is a stale observation and a strictly newer run
  releases the latch; a supervisor restarted onto a requested end names no run, and the latch on no run is released by
  its first run: the capsule's `ended` record carries no run, by decision, so the cell never compares runs across
  supervisors). Each row's one observer task holds the row's id and one watch on its supervisor
  (`supervisor_client::watch`: the status at the first reply, then recorded changes of phase or run, and the exit
  code before a controlled exit, within capsule guarantee 11's limits, including a derived `ready` skipped when
  an end is admitted first), and is the writer of every report: each is fed to the row registered under the id,
  so a refreshed row's phase follows its new supervisor, and a hello that names a supervisor other than the cell's
  begins its epoch. A start's settle writes nothing and wakes the observer; a settle returns at the supervisor's first
  answer, so a start reads `starting` until the agent has lived 2 s. Redials follow platform's `Redial` (250 ms doubling
  to 4 s, cut short by a wake), after an absent fence file, a failed dial or a watch's end alike, so a fence that appears
  with no wake is found. Between a start's return and the observer's first report (milliseconds) the cell keeps its
  earlier phase.
- A state folder had a supervisor iff it holds the fence file `supervisor.lock`: on Unix the daemon claims it before it
  forks and a supervisor takes it before anything else, so such a folder whose row socket does not answer reads
  `unreachable`, not `stopped`, including a start whose fork failed after the claim, and the boot resume and the
  watchdog's recheck act on it. A folder without the file reads `stopped` (never started). Nothing that only observes a
  row creates the file: `end_run` under the row's guard (every caller holds it, and no start begins without it) reads a
  missing file as never started and takes nothing; only the state-folder sweep and retirement, which work on folders no
  registered row names (the boot resume reads registered rows only), and the 0.6 retire, which works on a folder that
  holds the file, take the fence with the creating API; the retire of a folder with the 0.6 layout and no fence file
  takes no fence, so it never creates the marker. Limit
  (Windows): the supervisor is spawned before it takes its fence (`spawn/detach.rs`), so one that exits in that window
  leaves no marker for the recheck or the boot resume.

The daemon's calls on a row's supervisor are ops of the row socket, through `sot_capsule::attach_client::supervisor_client`
(`query_status`, `end_run`, `reset`, `stop`, each bounded, and the observer's `watch`); a row of another row number
is `foreign` and one that answers no such op, or none, is `unreachable`. An outcome the call could not settle is
settled by reading the same supervisor's status, never by asking again, within capsule guarantee 10's component
budgets: a lost end is `Ended` when a nonterminal status names another run or none, or the supervisor is resting
even on the same run; terminal means failed. A lost reset is `Ok` only when status names a new run, different from
the one read before the request; an absent run is not success. Resting or terminal without a new run is an error,
and what stays unsettled is `NotEnded` (an `end_run`) or an error (a `reset`), so the row is kept and lifecycle's or
the caller's retry reads the true state. Management shares
the row's 8 connections with the viewers; a dial that gets no slot is one failed observation, never an end.

Ends:
- A row is reported ended only after a confirmed end or the destroy proof: the supervisor fence can be taken (or no
  fence file exists, which proves never started) and nothing answers on the row's socket (`run::end_run`); an already
  resting supervisor is stopped and its scopes ended without the proof, and a stop that fails is logged, not an error.
  Then, under the row's guard the end returned, its REPL is ended (`Workspace::end_repl`: the handle's
  `Repl::end_for_row`, or with none built the host of the row's `repl` folder, which an earlier daemon may have
  started; sidecars' R3), for a non-default row's `workspace.destroy` and for every row the end API ends, the default
  row's included, since a Close ends the daemon; a REPL not proven ended keeps the row (`workspace.destroy` answers
  `capsule_end_not_reached` with the reason, the end API counts it not ended; test
  `ops/destroy_tests.rs` `a_repl_that_will_not_end_keeps_its_row`). The default row's own run end (`workspace.destroy`
  of the default row) and a reauth do not end its REPL. Then its comm entries are pruned, its toml removed durably, the
  row unregistered and `workspace.changed` sent. `workspace.destroy` renames a non-default row's state folder to
  `.closed-<id>` and removes it on a thread; a row the end API ends keeps its folder for a later start's sweep; the
  default row ends its run and stays registered.
- Lifecycle ends rows only through the end API (`end.rs`): `end_every` ends the rows it is given
  concurrently, at most `LANE_CONCURRENCY` at a time, tries a refused end again once a second until the deadline it is
  given, and reports each row ended, not ended, or to forget; `forget` drops the rows a past end could not remove. With
  `run::resume::resume_all` and `Workspaces::close_gate_and_settle` that is all lifecycle calls.
- The resume walk (`run::resume::resume_all`) first calls `agents::selection::clear_unowned` for every registered row,
  whatever its runtime, which removes a selection file no connection of this process set (agents' contract; test
  `run::resume::selection_tests`).
- A resumed start attaches each registered row's live REPL before the listener binds (`run::repls::attach_live_repls`,
  lifecycle's guarantee 4): every row whose `repl` folder exists builds its `Repl` and calls `attach_live` (sidecars'
  REPL host section), 4 at a time, the start waiting at most `BOOT_ATTACH_BOUND` (3 s) and the rest going on behind
  it; a row with no folder builds nothing. Test `tests/repl_host.rs::a_repl_outlives_its_daemon_and_the_next_daemon_reaches_it`.
- The start sweep removes every tombstone, and removes a state folder no registry names only on a whole load of every
  registry, when nothing runs in it, it holds no `row-scopes` record and nothing in it was written for 24 hours; a link
  at or inside the `workspaces` folder is never followed (`state_folder.rs`). Nothing runs in it means the row's fence
  free and its socket silent, and its `repl` folder, a real directory or none, with its fence free too, held by the
  sweep through the rename on Unix, so a live REPL host keeps its folder (test `state_folder_tests.rs`
  `the_state_folder_sweep_keeps_a_folder_whose_repl_lives`); a close's removal of the folder takes the same checks.
  It also removes, in every row folder, registered or not, the `.retired-voyages/` a 0.6 retire made once its own time
  is 24 hours old (creating it and each move into it set the time, so the age counts from the last move; the sweep never
  looks inside a registered row's folder otherwise). A registered row's is removed only under the row's guard (a retire
  holds it while it fills the folder; busy is skipped until the next start) and only when no 0.6 layout name is left in
  the row's folder; a failure is tried again at the next start, and a link of that name is kept.

Page replies:
- Rows owns `page.reply`, beside `pty.input` (`ops/page_reply.rs`). It rechecks the canonical marked line, resolves
  only the canonical workspace id and requires the row's current bound handle to equal the handle the bar or page named.
  Invalid text is `refused`; a missing id is `unknown_workspace`; a moved handle is `refused: handle_changed`.
  Only a capsule row running Claude is typeable (`refused: not_typeable` otherwise). A blocking phase probe must
  read Ready (`not_ready` otherwise); nothing on this path starts or resumes a row. It delegates typing to messaging's
  shared attempt, rechecking binding, agent and phase at each prompt check. The op runs off the connection loop and
  takes no preview-pool permit.
- Outcomes are `sent` (the marked line and Enter recorded), `not_free` (nothing typed; detail names the gate's reason),
  `typed_not_sent` (text typed, Enter withheld) or `unknown` (delivery may have occurred). A reply is never owed Enter
  by a wake, and one without `hold` is never retried; a line left unsent is for the person to inspect. The pane's
  width is not asked: a line wider than the box wraps, and Enter goes once the box's rows hold it (messaging's
  `screen::holds_wrapped`). The wake's screen and read-to-input race limits apply. The first attempt logs the request's id, the
  handle, the workspace, the line's length and the outcome with the gate's reason, an early refusal (a gone row, a moved handle, not typeable,
  not Ready) included, and how the box stood whenever it read the screen (`screen::shape_of`), and no word of the reply or of the box
  (server's guarantee 15). A held reply logs a retry
  when its outcome or detail changes from its last attempt, and always logs its final outcome. Every receipt is one line more as a reply begins to wait and one as it ends, with why and
  no quote of the box (`record`), so a reply that ends with no try of its own (superseded, its question changed, no place left to wait) says so too. A refusal at a draft quotes what the cursor's row holds
  after the prompt (`screen::draft_of`: dim cells blank, cut at 40 characters, a control or direction character shown
  as U+FFFD), so the person sees the stray text and not the dim suggestion beside it. Limit: a draft that wraps or
  holds a newline puts the cursor's row out of the box's one line, so the gate reads no input box and the reply is
  refused as `dialog`, unquoted.
- An outcome `sent` ends the row's question the reply answered, through `work_state`'s `Answered` event and only if the
  row's question still is the one declared when the answer was asked; every other outcome, `unknown` included, leaves it
  (work-state, "A question stands through a typed prompt", below). What a person sends from a widget answers no question
  and ends none (`Asked::Nothing`, which pages says of the release's Widgets page alone); the session's own
  closing line still can, so the skills `sot-comm` and `widget` tell a session how such a line looks and to close with its
  question again.
- An answer is typed only while the question it was given for stands: that is read with the row's binding at each prompt check, the last just
  before the typing, and another, or none, is `refused: question_changed`, with nothing typed and nothing ended. One rule says what is the same question, here, in the page
  and where an answer ends one (`work_state::question::same`): its text and its options with their letters, and not the recommendation or the page, so one stamped again with
  another of these takes the answer and is ended by it. The question is the one its page names
  (`Asked::Named`, by the start of that, `question::named`; an empty name is for a row that asks nothing), else the one that stood as the request came. One that names another is refused before
  it supersedes an answer that waits. Limits: two questions alike in their first 300 characters are one to a page; one replaced in the moment
  between the last check and the Enter gets the answer typed, and is not ended by it; and where the registry cannot be read as an answer comes, the answer is
  refused as if the question had changed. Proofs: `tests/comm_wake.rs::an_answer_that_names_another_question_than_the_one_asked_is_refused`,
  `question::tests::{a_question_is_named_by_its_first_300_characters, another_text_or_option_is_another_question_and_no_other_recommendation_or_page_is}`.
- Behavior proofs: `tests/page_channel.rs::page_reply_rechecks_the_mark_the_handle_and_the_target_without_resuming_it`,
  and the `page_reply` tests in `tests/comm_wake.rs` (real stub-agent input, refused panes, concurrent typings and a
  changed handle). These tests use scratch homes only.
- A direct reply (`hold`, or a scoped page through `submit`) is typed at once at a free prompt; a row that is only
  busy (working, its Stop hook running, a moving screen, another typing, not yet Ready) keeps it in memory (`HELD`, in the
  order they came), and the wake's tick offers the prompt again (`release`) to one of a row's: the answer to its question,
  else the line that came first (`firsts`). A draft (text in the box, or the cursor past the prompt) or a screen with no input box (a dialog) refuses it (`refused: draft`, `refused: dialog`), as
  do a gone row and a moved handle.
  - An answer waits with the question the row declared when the page answered, one a row. A changed question, a
    draft and a dialog refuse it at each tick, and a newer answer supersedes it: its card says what became of it.
  - A widget's page is told `held` and asks no more, so a widget's line told so ends only as it is typed or as its session
    or handle goes (`Held::stays`): a draft or a dialog, an agent's box that still shows the line before it included, is
    looked at again. One sent while anything waits for the row goes behind it with no try of its own, and past eight
    (`WIDGET_LINES`) it is refused at once in words the page shows. Limits: a line that was typed with its Enter withheld, or whose delivery is not known, has ended,
    and its page is not told; and one that waits outlives the agent's run, so it is typed to the next conversation of the
    row, however late, which the time of the press in it tells.

  Of a reply that waits on, an answer too, the receipt has the gate's words and no quote of a draft.
  Receipts by request id (the newest 64) are what pages report; nothing survives a daemon restart. Proofs: `tests/comm_wake.rs::
  a_direct_reply_to_a_busy_row_is_held_and_typed_when_its_prompt_frees`,
  `a_direct_reply_is_refused_at_a_draft_and_types_nothing`, `an_answer_from_a_widget_leaves_the_question_standing` and
  `what_widgets_send_a_busy_session_is_typed_in_its_order_behind_the_answer`; `ops/page_reply_tests.rs::
  a_widgets_line_that_waits_ends_only_as_it_is_typed_or_its_session_goes` and
  `widgets_lines_wait_beside_one_another_and_one_past_the_bound_is_refused_at_once`.

Work-state. A row with a bound handle and a registry entry has one work-state, which the window shows as the color of
its name:

| state | color | means | summary |
|---|---|---|---|
| blocked | red | the row waits on its person: a question it asked, or a dialog on its screen | the question or the dialog |
| working | green | a turn is running | the last declaration line |
| waiting | purple | the row waits on a machine (a job, a peer) and needs nothing from its person | the wait |
| done | blue | a turn its person started ended, and they have not looked at the row since | the last line |
| idle | gray | at rest | the last line |

- The state is a reduction of facts, recomputed at every write in one place (`work_state::reduce`). The facts are on the
  row's entry in the comm registry (`.agents[<handle>]`): `floor` (a turn runs, started by `user` or `machine`),
  `question`, `waiting`, `done`, `dialog` and `note`. Precedence: a dialog, then a question while no turn runs, then a
  floor, a wait, done, idle. `blocked` keeps a wait; `waiting` clears a question; `working`, `idle` and `done` clear
  both; a prompt, a person's or a machine's, clears no question (below); a question or a wait without text of its own is refused (exit 2), so no red or purple row is ever textless.
  A `blocked` declaration whose question owes a decision page and names none is refused too (exit 2, with the reason
  and the fix on stderr; `question::page_owed`): one with an `Irreversible:` or `Pane only:` clause. Any other question
  carries a page by default and skips it only when the question and a sentence or two of background are everything
  the person needs (the maintainer, 2026-10-27: the measure is the decision's context, not the question's length), a
  judgment the sessions are taught and no check makes. A `waiting` declaration whose line addresses the session's
  person is refused the same way (`question::addresses_person`: "you" or "your" and their forms as whole words, or
  "the user", "its person", "the maintainer"): waiting on the person is no wait, and a decision is a card, not purple (the
  maintainer, 2026-11-01: a wait on the person is red, not purple, after rows stamped waits such as "your go" for hours
  with no card); the fix is a wait that names the session or job it is on, or, for a decision that parks work, ending the turn with a closing block that opens with the question line (the refusal's words say so, and never to stamp blocked). A name is not read.
  `--page-nudged`, which the Stop hook passes once it has nudged the session for either and on a turn a person typed that
  ends with a visible reply (which it may not nudge), lets it through, so no
  closing line goes unstamped (`work_state::cli::tests::{a_blocked_stamp_that_owes_a_page_is_refused_until_nudged,
  a_wait_that_addresses_the_person_is_refused_until_nudged}`, `question::tests::
  a_line_addresses_the_person_by_you_or_by_naming_them`, `comm/tests/test-status-floor.sh`).
- A row's question outlives its session. The leg's bootstrap prompt (`/sot-session-start`) is a machine turn, the same
  row's join keeps the question (messaging's join), and the session start prints it on an `OPEN QUESTION` line; it reads
  red until the person answers through the card or the session stamps working, idle or done. Seen 2026-11-05, when a host restart cleared
  every red card (`join::tests::a_join_of_the_same_row_keeps_its_open_question_and_nothing_else`, `join::tests::
  a_join_over_another_computers_entry_keeps_nothing`, `start::tests::a_session_start_names_the_question_its_row_kept`,
  and the status-floor case `case_a_restarted_legs_session_keeps_its_rows_question`). The start line says it is already
  stamped and red in the Queue, not to be stamped again, and that the person's answer through the card ends it while a
  prompt they type leaves it standing (`work_state::tests::a_prompt_sets_the_floor_and_a_persons_reads`).
- A question stands through a typed prompt (2026-12-20). A person's prompt drops `done` and sets the floor, and leaves
  `question` as it is: the row shows working while the turn runs, and when the turn ends with neither a stamp nor a
  closing marker (`SITREP:`, `SITREP-WAITING:` or `SITREP-QUESTION:`, each a stamp the Stop hook runs) the question
  stands as it was, with its options, recommendation, page and clauses, and its card is in the Queue. So does it after
  two typed prompts in a row, a plain reply and a daemon restart (the question lives in the registry file, of which the
  daemon holds no copy; `work_state::tests::a_question_stands_through_a_typed_prompt_and_its_turn`,
  and the status-floor cases `case_a_typed_prompt_leaves_a_standing_question`,
  `case_a_typed_prompt_then_the_sessions_own_act_ends_the_question` and
  `case_a_real_prompt_after_a_marker_turn_starts_a_new_turn`). A machine prompt leaves it as it always did.
  This bullet is the one statement of what ends `question`; the manual's state table, the work-state reference, "Who may
  set it" and the Closed defects entry say it in a clause and point here. A question ends by the session's own act (a
  closing marker line, or a stamp of working, idle, done or waiting; a `blocked` stamp replaces its text) or by one of two
  answers that prove themselves, and no door reads what a person typed. Each answer names the question it answers, as
  `Event::Answered(q)`, and ends it only if the row's question still is `q` (`question::same`), so a question the session replaced meanwhile
  stands, and an answer with no text ends nothing. The card's door: the daemon writes it when its `page.reply` has typed
  the card's or a decision page's answer with outcome `sent`, on an entry of its own computer (`ops/page_reply.rs`,
  `answered`; `q` is the row's question as the daemon read it at the request, and a held reply carries it). The
  dialog's door: Claude Code's question dialog opens through the PreToolUse hook's `blocked` stamp, which writes the
  row's name and the dialog's question into `state/askq-<tool_use_id>.marker` once the stamp is written (a refused
  stamp leaves none, and a stamp that kept the standing question's text leaves one with no text); the heartbeat
  hook, on the dialog's completion, consumes the marker of that id and sends `answered` with the text it holds, and the
  prompt hook's `prompt` for a person (`COMM_STATUS_SWEEP_DIALOGS=1`) consumes the row's other markers, a dismissed
  dialog's, the same way, reading the marker and never the typed words. The Queue's request for a decision page types a
  marked line through the card's op, which cannot tell it from an answer by its fields, so it ends the question as a
  prompt did before; the session stamps it again with its page (the sot-comm skill says so). Limits: an outcome of
  `unknown` (typed, delivery unconfirmed) leaves the card, since a card that stays is the lesser fault; a held reply
  that a daemon restart dropped ends nothing; the write that ends a sent answer waits 2 s for the registry lock and
  leaves the card when it is held, and the heartbeat removes the dialog's marker before it writes, so neither retries;
  an answer sent from a card of an older question inside the page's refresh interval ends the newer one where the page
  does not name the question, as one of an earlier build does not; when the
  person types the answer into the pane instead of using the card, nothing checks that the session closes the card, so it
  stays until the session closes a turn with a marker or stamps a state (the session is told so in its start line, its
  skill and `AGENTS.md`, and told that a typed side question closed with a marker line other than the question line
  ends the question, since a marker line is its own act); a card carried by a conversation that no longer exists (a new
  conversation after a restart, a `/clear`) stands until the person's answer through the card or the new session's own
  act; after a Codex turn is interrupted the card is back at once, and after one on a Claude row, which has no hook for
  an interrupt, the row shows working until a later turn ends, with the question kept; the Stop hook sends a typed
  turn that ends with no visible reply back once to close with the question line, since it reads a standing question as
  that turn's own; on a computer whose `sotd` is older than the hooks and skills in the shared comm home a typed prompt
  still clears the card, and a newer `sotd` with older hook scripts leaves a dialog's question standing after its
  answer; what Claude Code sends for a dialog that was dismissed has not been observed, and the prompt's consumption of
  the marker does not depend on it. A dialog never replaces a standing question: when the row's entry holds one,
  `comm-status.sh` sends the dialog's `blocked` with no text (the entry is the one it read for its row check), the
  stamp keeps the standing text, options, recommendation, page and clauses as they are, and the marker holds no
  text, so the dialog's answer or its dismissal ends nothing; with none standing the dialog's question is stamped and
  ends as above. The read and the write are two steps, so a card ended between them (a card answer typed in those
  milliseconds) leaves the dialog with no question stamped; two dialogs open at once with no card standing are one
  case: the second finds the first's question standing and keeps it, the first's answer ends it, and the second shows
  no red until it is answered; a Codex permission request raises the `dialog` fact and never reaches this stamp.
  Tests: `work_state::tests::{an_answered_question_goes_only_if_it_still_stands, the_daemons_answered_write_touches_only_an_entry_of_its_host}`,
  `ops::page_reply::tests::only_a_sent_answer_ends_its_question`, `tests/comm_wake.rs::{a_sent_card_answer_ends_the_question_it_answered,
  an_answer_that_was_not_sent_leaves_the_question_standing, a_held_answer_ends_its_question_when_typed_and_never_a_replaced_one,
  a_sent_card_answer_never_ends_another_computers_entry}` and the status-floor cases `case_ask_user_question_within_throttle_window`,
  `case_a_dialogs_answer_ends_only_its_own_question`, `case_a_refused_or_textless_dialog_ends_nothing`,
  `case_a_dismissed_dialog_ends_at_the_next_typed_prompt`, `case_a_dialog_leaves_a_standing_card_through_its_answer`,
  `case_a_dismissed_dialog_leaves_a_standing_card` and `case_two_dialogs_leave_a_standing_card`; the typed-prompt
  sentence is compared across its three full statements by `case_the_typed_prompt_sentence_is_the_same_in_the_three_full_statements`
  (`docs/defects.md`, TYPED-SIDE-QUESTION-WITHDRAWS-A-STANDING-CARD, Closed).
- What makes a card (2026-12-03). A card is for a decision that parks the work (the kinds and the test for parking are
  the start line's, `start::tests::the_work_state_rule_says_what_makes_a_card_and_what_a_typed_prompt_does`, and the
  work-state reference's and `AGENTS.md`'s, compared by the status-floor case `case_the_kinds_sentence_is_the_same_in_
  the_three_full_statements`). A card comes from the question line that opens a closing block, from a `blocked` stamp the session runs
  itself, or from Claude Code's question dialog, which stamps the same fact for any question it carries; no hook infers
  one from prose. A question that clarifies what the person meant, or offers a next step that is none of those kinds, is the reply. The Stop hook's
  side (a turn a person typed that ends with a visible reply is sent back for nothing but unread mail, 2026-12-15; no
  `?` reminder or auditor question check on a short person-started turn that ends empty, no words anywhere that say to
  stamp blocked from prose, a refused wait that says what a wait names) is in `comm/work_state/hooks/CLAUDE.md`, with its
  tests. Limits: a session that writes the question line or the stamp for a question that was only conversation still
  makes a card; a typed side question leaves a standing card alone (above).
- The floor names who started the running turn (2026-12-15). Claude Code is inferred to run the prompt hook for a
  notification it queues into a person's running turn (from one probe on that day, not confirmed), and that is no new
  turn, so a `prompt` with a machine origin while `floor` is `user` leaves `user`: it still ends a dialog and restamps
  the row, and changes nothing else; as before a machine prompt clears no question or done. A machine prompt with no floor sets `machine`, and a person's prompt takes any floor. Only the `MachineTurn`
  event (`sotd work-state prompt --machine-turn`, which `comm-status.sh` sends for `COMM_STATUS_MACHINE_TURN=1`) sets
  `machine` over `user`, and two writers send it: the join, whose turn is a machine's whatever the floor read, and
  the Stop hook's origin correction, which reads the turn's own last prompt record. The correction runs on a Claude
  Stop as soon as the hook has decided the turn's origin, after its mail block and inbox-lock-fault block and before
  every exit that follows (a marker turn, a stop-hook continuation), so the `stop` that ends the
  turn floors it gray; the one reading it leaves to the parked-row check, on a first Stop with no marker, is a "Stop
  hook feedback:" record the hook did not record, which says nothing of who started the turn. It never runs for a
  Codex Stop, whose prompt record the hook does not read. The limit: a person's turn that ended with no Stop (an
  interrupt) leaves `user`, and a machine turn after it reads as a person's until the correction on its first Stop
  that passes the mail blocks, which takes it back to `machine`; a Stop the mail block holds corrects nothing, and
  a Codex row, whose Interrupt drops the floor, has no stale `user` to correct. The correction covers every wake
  whose prompt record has the shape the hook lists: the typed mail line (`[sot-comm] `), a task notification, a relay, a teammate, agent or
  cross-session message, the Stop hook's own feedback and the launcher's bootstrap. It does not cover a wake of any
  other shape, or a turn longer than the hook's 3000-line tail, whose prompt record the tail does not hold
  (`work_state::tests::{a_machine_prompt_leaves_a_persons_turn_a_persons, a_machine_turn_takes_the_floor_from_a_persons}`,
  `work_state::cli::tests::the_machine_turn_flag_goes_with_a_machine_prompt`, and the status-floor cases
  `case_a_machine_prompt_in_a_persons_turn_leaves_it_the_persons`,
  `case_a_stale_persons_floor_is_corrected_by_the_stop_hook` and
  `case_a_machine_turn_after_an_interrupted_persons_turn_ends_gray_through_a_mail_block`; `docs/defects.md`, TYPED-TURN-READ-AS-MACHINE).
- One writer path. Every work-state stamp runs through `write_hook_event` and applies its facts with `work_state::apply_event`, one read-decide-write under the registry lock
  on a fresh read (messaging's `edit_entry`). A session reaches it through `sotd work-state`, which `comm-status.sh`
  runs; the daemon calls it in its own process.
- In a Codex row a root prompt writes `codex_turn` as the JSON pair `[session_id, turn_id]` with its floor.
  A root prompt missing either id clears the owner in that same write. A child prompt carrying `agent_id` keeps it.
  Each root permission, tool return, tick and Stop checks its pair against the complete stored pair under the
  lock for its write. It refuses the write only when both turn ids are canonical UUIDv7s and the event's millisecond
  precedes the owner's. The existing stop-mark write checks before mail, within its usual lock budget.
  A matching final Stop clears the owner. A Stop held for mail keeps it. A matching root Interrupt clears the
  owner, floor, dialog and stop mark together and preserves declarations. Its lock budget is at most three seconds.
  The same write keeps the session ID alone as `codex_interrupted`. The next root prompt clears it, even with
  incomplete IDs. A join replaces the entry and drops the interruption.
  The next prompt removes the shell dialog marker. Other Interrupts have no effect. Child events, an absent or
  incomplete owner, an inconclusive Stop-mark check or an older binary follow the ordinary rules.
- The hooks use the event ids alone. A conversation switch keeps the preceding floor up to the first prompt, and
  a join can restore it from the existing pre-join mark. On Windows the bootstrap prompt precedes
  registration. Its mark carries the JSON pair and join restores the machine floor and owner together
  so even this first turn can be interrupted. The mail tick and feedback file retain their session keys.
  A compaction with no prompt takes no ownership. A real row interrupt and a late event remain to be observed
  (docs/defects.md: CODEX-TURN-OWNERSHIP-LIMITS).
  The Stop mark checks ownership once, so a new prompt between that mark and the mail tick lets the earlier Stop
  write the tick and raise a hold.
  If neither Stop nor Interrupt closed the owner and the next prompt write is lost, the newer turn runs unowned
  and the recorded owner's own late events still go through until another root prompt.
  All 24 distinct turn ids measured on Codex 0.171.0 were UUIDv7s in time order, and other forms pass the age check.
  The Codex prompt and permission hooks each copy their input once before parsing, as the heartbeat and Stop hooks do.
- Who may set it. The row's own session: its hooks' events (`prompt` with its origin, `stop`, `join`, a Codex `dialog`,
  `resumed`, the heartbeat's `tick`, and `answered` for a question dialog's answer) and its declarations
  (`comm-status.sh working|idle|blocked|waiting|done ["text"]`, and the Stop hook's closing markers on its behalf). A
  second agent inside the session stamps nothing (`sot_require_agent`), and a process outside the row resolves no
  handle of the row's.
  A refused Codex hook leaves the turn alone. [Messaging](../comm/CLAUDE.md) owns the refusal
  warning. A prompt before registration still saves its mark when the gate admits it.
  The daemon sets three facts only: the dialog it reads on a Claude row's screen, a person's read
  (`workspace.activate` with `read: true`, which the window sends after ten seconds on the row), which clears `done`
  without restamping the row's time, and the end of the question a card's answer answered (what ends `question` is
  stated once, in "A question stands through a typed prompt", above).
- The Stop hook checks directed mail first. On an unmarked human turn, eight calls or five minutes qualify for
  an effort reminder. For Codex the hook matches the payload's `turn_id` to the rollout's `task_started`, counts
  tool-call response items once, and measures elapsed time from the turn's start to its last recorded activity.
  For Claude, the hook keeps the timestamp fractions and rounds the elapsed interval down to whole seconds.
  In a review of real Claude turns, every hold decision stayed the same and a small share of reminders printed
  one minute less. Either measurement can trigger a reminder on its own. When a call record is unreadable,
  the hook counts the calls it can identify and labels both available measurements as lower bounds. It omits
  an unknown duration.
  Limits: the hook reads the last 3,000 transcript lines. Without a turn start it uses a tail only when full,
  with a record kind from the expected agent, and, for Codex, when every visible turn ID agrees with the Stop.
  It reports the visible calls and the interval between the first and last usable timestamps as lower bounds.
  A full Codex rollout therefore supplies neither measure to a Stop without a usable string `turn_id`, which
  follows the Claude path.
  The Codex Stop fields come from the installed schema and the rollout shapes from session files. No live Stop
  payload has been captured to confirm that Stop runs at turn end. A delayed read after the next prompt's settings
  arrive but before its turn-start record can count the idle gap toward the previous turn. Codex can declare
  a closing marker in `last_assistant_message`. The turn auditor reads Claude assistant records and returns
  unavailable for a Codex rollout, so a final question mark on an otherwise
  unmarked turn that a person did not start can trigger the legacy reminder once, which says only what makes a card. The hooks target jq 1.6. Gate hosts use newer jq versions,
  so `comm/tests/test-status-floor.sh` checks variable names against 1.6 keywords in source. That scan leaves
  other syntax, built-in functions and their behavior, and indirectly supplied programs unchecked
  (docs/defects.md: JQ-16-FLOOR-CHECKED-BY-NAMES-ONLY).
- `workspace.list` marks a Ready Unix Codex capsule row `not_woken_by_mail` when messaging's
  `wake::codex::not_woken_by_mail` holds for its state folder (no `selection-hook` marker, so its agent was launched
  without the row's hooks, and a binding that names no conversation). On Windows a Ready Codex capsule row
  receives the mark whenever it lacks a readable binding newer than the observer's run. `Workspace::observed_ready_run`
  reads phase and run together without a supervisor trip. A missing run or a resting row's last run
  cannot qualify a binding (`a_resting_rows_last_run_cannot_qualify_its_binding`). Agents use the same
  check for `selection.set` on Windows Codex. Text, PDF words and drawings stay published as `held`
  until a share finds a fresh binding and answers `shared`. A reset preserves the window's selection. A reset can show
  the preceding state until the observer catches up. The field is absent from every other entry, so an
  older reader reads false and an older daemon marks nothing. The marker and bounded binding reads share the
  blocking task that reads the registry once for the list. The window shows the
  mark in Sessions mode. On Unix a leg launched with the hooks is marked until its launcher stamps the marker (messaging's
  contract, Waking, says how long, and that the daemon keeps the leg's start time and does not compare it with the clock). Tests: `tests/comm_wake.rs`,
  `a_codex_session_that_names_no_conversation_is_listed_not_woken_by_mail_until_it_does`, and `ops/list_not_woken_tests.rs`'s
  `only_a_ready_codex_session_with_neither_marker_nor_binding_is_marked` (the Ready and Codex conditions).
- For a Ready Codex capsule row with no running floor, `ops/list.rs::listed_work` sets `mail_waits_for_prompt`
  only if this host's bound registry entry names an interrupted session and the current conversation binding
  matches it. The window shows `[mail waits]`. Only the Unix unhooked mark permits a restart. The work-state poll
  compares the interrupted session ID too, so a prompt and Escape within one second can refresh the list even
  when the color, summary and time stay the same. The poll reads no binding. See the poll test
  `a_prompt_warning_alone_refreshes_the_list_within_the_same_stamp_second` and the full sequence in
  `tests/comm_wake.rs::an_interrupted_codex_session_waits_for_a_prompt_and_cannot_be_restarted`.
- The same field and tag also mark a Ready capsule row whose unread mail the comm wake has typed no line for, at rest,
  for two minutes (messaging's contract, Waking), with the wake's reason as `mail_withheld_reason` (a defaulted string
  absent when empty). The fact is the row's `Workspace::mail_withheld`, set only by the wake tick and held in memory, so
  `listed_work` reads it with no registry entry or state folder, and `Shown` carries it (`shown_of` reads it from the
  row, not from the registry), so the work-state poll publishes `workspace.changed` when it appears, changes its reason
  or goes. A row that is not Ready is not marked. Tests: `ops/list_not_woken_tests.rs`'s
  `a_ready_session_the_wake_has_withheld_its_mail_from_is_marked_with_the_reason`, the poll's
  `the_wakes_withheld_mark_alone_refreshes_the_list`, and the daemon's real tick in `tests/comm_wake.rs`.
- Two reader paths. `workspace.list` carries each row's `agent_state`, `agent_summary` and `agent_status_at`, read fresh
  from the registry through the row's bound handle and only from an entry of this host (`work_state::shown_of`); the
  work-state poll compares the same answer every 1.5 s and publishes `workspace.changed` (action `agent_state`) when what
  any row shows changed (`work_state::poll`), or a row's input time did (Activity, below).
  `work_state::states` supplies pages with this host's registry sessions, sorted by handle, including sessions
  outside any row. It exposes `handle`, `host`, `repo`, `row`, `state`, `summary`, `question`, `options`, `recommend`,
  `page`, `waiting`, `status_at`, `last_seen`, and `project`, `widget` and `widgets` where the session has them (no key when it has none); absent strings are empty. `page` is the page the row's question offered (`question::parts`): its `Page:` and no other. A
  `Page:` clause on a done or waiting line's summary (a `SITREP:` or `SITREP-WAITING:` line, a wait, a note) offers
  nothing and is left out of `summary`, so no path shows as if it opened (the maintainer, 2026-12-01: the Queue is for
  decisions; a result or a report goes into the repo's project log, or its path is named when there is none). `row_of_handle` serves the same page.
  Foreign and unknown-host entries are omitted. `row` is this daemon's row bound by `bound_handle`, else empty, never a registry-supplied row id alone.
  `handle::row_of_handle` applies the same binding and host rule for page actions; a known foreign entry refuses
  naming its daemon. The server reads the registry fresh on a blocking thread for each call. Pages' states reader
  takes a successfully read agents object, so a registry failure cannot become an empty queue; the server propagates
  the checked read's error instead. The window's optional read retains its defensive behavior.
- Question grammar is rows': `work_state::question::parts` removes `Page:` plus whitespace and a non-space path first
  (one trailing period dropped), splits at the first `Options:`, then extracts `(letter) text` options, trimming
  whitespace, semicolons and periods. A sentence that opens with `Recommend` or `Recommended` in any case, an optional colon, and a letter in
  parentheses, or a bare one that ends there or stands behind the colon, ends the options and supplies the recommendation; an "I" or "We" before it is not the last
  option's, and the word among an option's own ends nothing (`recommended`; with a capital it needs no mark before it). An option starts only at a mark whose letter follows the one before it (the first any letter), so a letter
  an option's text repeats stays text, and an option with no text is left out: no card shows a blank or repeated
  button. No `Options:` means no options or recommendation. The Queue's page reads a line of an entry with no `options` by the same rule, and one table of cases
  holds both (`rust/backend/pages/tests/questions.json`; `question::tests::the_question_line_parses_like_the_queue` and the page's check K20).
  `sotd work-state question` writes nothing and prints as JSON what `parts` makes of the line on its standard input, and as
  `irreversible` what the card asks the person to tick before an answer (`question::caution`, as the Queue's
  `parseQuestion` finds it: words after `Irreversible:` or `Pane only:` in the part before `Options:`), so a program that
  needs the parts has no reading of its own; the `decision-page` skill's check asks it. Tests:
  `cli::tests::the_question_verb_prints_what_the_card_makes_of_a_line`,
  `question::tests::a_card_asks_for_the_tick_only_for_words_before_the_options`.
  The page server requires an absolute page under the row's canonical project root and grants a plain site there;
  Unix file requests walk beneath a pin of that row's original directory object when serving bytes. Windows keeps
  its path-based open and its check/open replacement gap (pages' contract).
- How the window shows it: the row's name in the Sessions tree and the strip takes the state's color (Julia red, green,
  purple and blue, and gray), flashes at a change, and wilts when it is `working` and its time is ten minutes old; a busy
  turn's heartbeat restamps the time at most once a minute. The summary follows the name.
- A row waiting on its person reads red. A Ready Claude row whose screen shows a dialog that waits on a person (a
  permission prompt, a select menu) reads red with the dialog's question as its summary within one dialog tick
  (`DIALOG_EVERY`, 5 s, plus the sweep), whatever its turn state and on every OS, and within one tick of the dialog
  closing reads what its other facts say. The screen reader drops trailing empty or space-only rows before reading the
  last 30 rows for a dialog's footer and summary, so a first-run dialog at the top of a tall pane still reads red.
  The same `dialog_of` reader also recognizes a main input box with `Not logged in · Run /login` on a line under its
  lower rule, never above it. The tick writes the same `dialog` fact with `claude: not logged in; run /login in this row`,
  so even a session that has not joined yet reads red in the window and appears in the person's Queue when its row
  has a bound handle and registry entry. Removing the notice clears the fact within one tick.
  The tick reads every Ready Claude row with a bound handle but one already red
  by its question, and every Ready Claude row whose started leg has not yet shown its main input box (whatever its
  handle, entry or question; the trust restart above), one watcher attach each, which takes no pen, resizes nothing
  and writes no record
  (`work_state::dialog`). Each write it makes is logged at info, and so is the first of each run of reads that found
  nothing on a row (its phase, the attach's refusal or the screen's wait), and an unreadable registry is warned once
  per run, so a row that sat on a dialog and never read red names the reason in the daemon's log. A Codex row's dialog is its own `PermissionRequest` hook's, cleared by the call's return, the
  turn's end or the next prompt.
- Limits: a dialog that closes between the tick's read and its write reads red for one more tick; a turn that ends with
  no Stop (Esc, a bare No, a reauth, an API error) leaves the row `working` until its next turn, but for a Codex turn
  whose matching Interrupt arrives.

Activity. A row's last activity is the newest of four facts: its creation (`created`, kept in its toml, so it survives
restarts; the default row's too, whose re-seed at each daemon start carries it over,
`store::tests::boot_keeps_the_default_rows_creation`; a create over the same slug takes the new row's); the time its
terminal last took typed input; the time mail was last filed to its handle; and its work-state stamp, the `status_at` that `shown_of` reads, so only through the
row's bound handle and from an entry of this host. The stamp is when the row's work state was last stamped, by its
session or by the daemon, which is more often than its state changes: every prompt, stop and declaration restamps it,
a busy turn's heartbeat at most once a minute, and a dialog that waits on a person as it shows and as it goes (the
`dialog` and `resumed` events: a Codex row's hook, and the daemon's own dialog tick on a Claude row, so a row at rest
whose background agent raises a permission prompt takes the time the prompt was seen). The stamp counts only when it
reads as one (`epoch_of`, messaging's parser of the
registry's `YYYY-MM-DDTHH:MM:SSZ`: it checks the length, the final `Z` and the six numbers, not the separators or a
number's range). Rows owns the rule and states it once, in `Workspace::active_at`. `workspace.list` computes it at
each listing and carries it as `active_at`, in the stamp's form and never empty, and the window's recent order sorts
by it (fe-ui's contract). A new session has the newest time at its first listing, so it sorts first, with two limits:
a session stamped, typed into or sent mail in the new session's creation second, or after it and before that listing, is as
recent or more and sorts ahead of it (the window gives a tie to the row that had a place before); and, for a session
someone else starts (another window, an agent), the session selected in a window keeps its slot there, so when it
holds the first slot as the listing with the new session arrives, the new session is behind it. A session the window
itself starts is not held behind its selection: a listing can show it there while the create still runs (the row is
inserted before its supervisor has started, and the poll's event makes the window list), and the window sorts once
with no pin at its create reply, before it selects the new session (fe-ui's `place_created`). Each session ahead by
either limit moves the new one a place back: behind two stamped in or after its creation second it is third. A
session with no agent, which never has a stamp, is placed by its creation until something types into it or files mail to it, and typing into any session gives it the newest time
(the maintainer asked on 2026-11-22 that the recent order place a session with no agent as fairly as one with an
agent, and a new session first). `agent_status_at` keeps its meaning, the time the work state was last stamped: the
wilt and the window's state order read it, never the new time.
- The input time is the capsule's measurement (its guarantee 10): the second its run's loop last took input with bytes
  from any driver, a person's window, `pty.input` (so `sot-fe type` and a new child's first line), the wake's typed
  line or a page reply, recorded at most once in 10 s, so it can be 10 s behind the last input, counted in the
  computer's awake time (the capsule's limit on a sleep). What a program prints,
  an attach, a resize, a screen read, the terminal's own reply to a program's query and a client's empty write that
  takes the pen are not input.
- The mail time is the filing time of the newest line in the handle's inbox that messaging's unread rule counts, read or
  not (the line's `ts`): mail from another session or from the chat, to this handle. So mail moves its session whatever
  the session is doing: at work, at a dialog, with a person's draft in its box, a Codex row that is not Ready or has
  named no conversation, an agent the wake knows no prompt of (the maintainer left it to the maintaining session on
  2026-12-22 whether filed mail counts, and it decided that it does). A line the session filed to itself, a broadcast's
  copy, and a send that failed, which leaves no line, move nothing. The row's own daemon reads the time in the look the wake
  takes at each inbox every 2 s (messaging, Waking) and tells the row (`Workspace::note_mail`), so it holds whichever
  process filed the line (a send's own, this daemon, the hub's for a computer that shares its home), the filing does
  nothing for it and cannot fail or wait on it, and one line has one time, so the row moves once for it however often it is
  looked at, and a poll adds nothing. It is kept in memory alone, and a restarted daemon has it again from its first look. When a look
  fails the row keeps the time it had, and the next look tells it. An idle Claude row is then moved again by the wake's typed
  line, seconds later, as input; a Codex row by its next turn's stamp.
- One writer of the input time: the row's observer takes the time from each report of its watch, the first reply and every `row.phase`
  (`observer::note_input_of`, `Workspace::note_input`), into the row's memory, which holds what its supervisor last
  reported: one watch's reports arrive in order, and a report with no input time (a replacement supervisor that has
  taken none yet, one older than the field) changes nothing. Nothing is written to disk for it. A restarted
  daemon learns it again from each watch's first reply, since the capsule outlives the daemon; a list before the
  observer has dialed shows creation and stamp only.
- The work-state poll compares the newer of every row's input time and mail time (`Workspace::given_at`) each tick, from memory, beside what each row shows
  (`work_state::poll::changed`), and publishes the same `workspace.changed` (action `agent_state`) when either changed:
  at most one event every 1.5 s from all causes, from typing at most one a row every 10 s, and from mail at most one a look. Those times are compared on a tick whose registry cannot be read too, so a computer with no registry still tells its windows.
- **Widgets** (wire guarantee 20; `widgets.rs`). A widget is a small JSON file in a project's folder,
  `.sot-widgets/<name>.json`, and whoever writes the file sets it: a job of any language, on any computer that has the folder, or
  `sot-fe widget` (agents' contract). No op sets one; the daemon writes nothing there and keeps nothing but what it last read,
  so a restart loses none. A widget belongs to its folder, and the folder's session shows it (`Workspace::widgets`,
  answered while the row is Ready); a folder has one session (`duplicate_root`). `at` is the file's modification
  time, whatever the file says of it, and the name is the file's without `.json`, whole, since the window keys a widget by it; a
  name that is not UTF-8 is no widget.
  - Bounds: 8 files that are widgets, of the first 4,096 entries the system lists: those that wait for their person (`asks`), then those written in the last 15 minutes, then the
    others, and each part by name, so the same 8 show while their jobs run, whichever wrote last. One written a day ago or longer is not shown, unless it `asks`, and its file
    stays; for those that ask, the 64 files last written are read besides the shown ones; the rest is cut by the wire type's one function (`Widget::bounded`). A file past 1 MiB is no widget. The words
    programs print for a number that is not finite (`NaN`, `Inf`) are read as `null`, which JSON has for them, so the rest of
    the widget still shows.
  - A file that does not read, or is no JSON, is taken for one caught in the middle of a write, so a job may write in place:
    the widget stands as it last read, with the time it had. One that is JSON and no widget shows nothing.
  - The folder, a widget's file, an image's file and a page's are resolved by files' confined resolver
    (`FilesMode::node_id_to_path_confined`): a link that leads out of the project's folder, `..` and an absolute path show
    nothing. Only a regular file is opened (platform's `open_regular`). An image's or a page's file need not be there yet.
  - A page's `made` is the last change of its file or of the widget's own, in milliseconds, from their metadata at each look, so a page written again
    is another one to who shows it, and so is the last of two writes of its data in one second. A change is a write, or on Linux and macOS the move of another file into its place, however old that one is (`Stamp`).
  - A look opens each file, which has a network drive say how it stands now, and reads it only where its length or its times are not those it was last read with. One changed less than 10 s before it was read has no such stamp and is read again: two writes may share a time.
  - The file's `data` is in no list. `widgets::whole` gives one widget of a running row that a look has seen, read from its file at the ask, with its `data` (an
    object, else an empty one) and the path in the folder, every link followed, of the picture it names or, where that is asked for, of its page; it may block, and pages asks it under slots of their own. It says why it gives none (`NoWidget`): none is shown, its file is caught in a write,
    or the look at its folder has been out for more than 1 s, in which case the folder is not asked again.
    `widgets::sessions` gives pages every session with widgets, each with its own work state (`work_state::shown_of`): this daemon's running rows, then those of other computers as the page's own window told them (`fe.widgets`), and the one the window shows also with no widget, since its project stands first there; cut together
    as a list is (`fit_widgets`).
  - What a widget says of its job (wire guarantee 20) is the file's own. One thing is taken from the `data`: the ready-made page `training` with no `value` of its own has the `epoch` and `epochs` of its data for `value` and `of`.
  - The time a job that runs has left, of whatever form that says how far it is, is the daemon's to say (`widgets/ends.rs`, `Ends`, held with the row's widgets): `ends`, the Unix second it will be full, from its moves as the looks
    saw them. A move is a value above the last one, at the time its file was written. The value a bar is first seen at is no move, since it may have stood there for long. The pace is that
    of the last ten minutes, or of the last five moves where those take longer, and the time since the last move is taken off. There is none before two moves 60 s apart, where the bar
    stands still for three times its longest wait in them (60 s at least), and once its time is over; a bar that goes back or has another whole starts anew, and one that ended or is
    gone is forgotten. It is in memory alone, so a restart of the daemon starts anew, and so does a time with no window connected, in which nothing is looked at. Limit: it takes the pace to stay as it is.
  - Looks (`widgets::run`), not a watch, which would not hear a write on another computer: every 2 s while a window is
    connected (`Clients::has_window`; a page answers only with its window's grant), 3 s after a change told, and none
    otherwise. A change is told as the work-state poll tells one (`workspace.changed`, action `agent_state`), so a job that
    writes all the time makes a window list this computer once in 3 s. That list is how a widget of another computer reaches the hub's `states`,
    through the window's declaration (fe-ui's contract), so it is on the hub only while a window is connected to both.
  - A look that finds no `.sot-widgets` opens the project's folder and looks again: on a network drive the system keeps a
    folder's absence, so the first widget of a job on another computer was seen after 21 s and is seen after 1 s with it (measured by hand on NFS 4.2; no test has
    such a drive).
  - One look reads its folders on one blocking thread and is waited for 1 s. A folder that has not answered by then keeps that
    thread and its widgets as they were, is passed over by the looks after it, and holds up nothing else but the folders of
    that one look that came after it, which the next look reads.
  Tests (`widgets_tests.rs`): `each_form_is_read_with_its_files_name_and_time`, `the_same_eight_show_while_their_jobs_run`, `a_widget_past_the_bounds_is_cut`,
  `a_number_that_is_not_finite_is_left_out`, `a_half_written_file_leaves_the_widget_as_it_last_read`,
  `a_widgets_name_is_its_files_whole`, `a_widget_not_written_for_a_day_is_not_shown`, `a_widget_that_waits_for_its_person_stays_and_comes_first`,
  `an_images_file_is_a_picture_in_the_projects_folder`, `a_link_out_of_the_project_is_not_read`,
  `the_sessions_of_a_folder_show_its_widgets_while_they_run` (its `states` entry and a second daemon's start too),
  `the_states_answer_is_cut_as_the_list_is`, `a_folder_that_does_not_answer_holds_up_its_own_widgets_alone`,
  `a_change_is_told_within_a_look_and_at_most_once_in_three_seconds`; and the `workspace.list` entry by `ops/list.rs`'s
  `agent_str_host_filter_tests::the_list_entry_carries_the_widgets_of_a_running_sessions_folder`; `a_pages_file_is_in_the_project_and_its_last_write_is_told`,
  `a_page_replaced_by_an_older_file_is_another`, `a_file_that_has_not_changed_is_not_read_again`, `one_widget_is_given_whole_with_its_data`, `the_page_is_given_every_computers_sessions_with_widgets`, `a_learning_networks_line_says_the_epochs_of_its_data`, and `widgets/ends_tests.rs`. Limits: a file that is no widget says so nowhere; a file
  that never becomes JSON shows its last widget until that is a day old; two writes of an image's widget within one second, with a look between them, are one; on Windows a page replaced by an older file shows at the next write of its data; a row that passes
  through a phase other than Ready (the supervisor unreachable for a moment) shows none for that time; the time is the file
  server's clock, so one ahead of the reader's makes a widget younger than it is, and one behind it by more than the time a reading may be old says of a job that runs that it stopped updating, as does the clock of a job's computer in its `read`.
- Limits: a row whose supervisor was started by an install older than the capsule's field reports no input time and is
  placed by its creation and stamp until its supervisor next starts (a reset of its agent keeps the supervisor, so
  it does not count); a reboot, and the last window's `Close` (lifecycle's guarantee 3), end the capsules, so every
  input time is lost and the rows fall back to creation, mail and stamp; two rows typed into within 10 s of each other can
  show in either order, until one is typed into again a pace later; a second recorded while the wall clock was wrong
  stands, and if it was ahead holds that row first, until the row's next recorded input, 10 s or more after it, or
  until real time passes it (the pace is monotonic, so typing goes on counting); after the computer sleeps, the first
  input typed within what was left of the pace when it slept is not recorded, so the row keeps the time from before
  the sleep until the next input after that; a row toml with no `created` key, which only a hand-written one lacks, takes the load's time at
  every daemon start, so that row reads as new after each; a creation before the epoch counts as the epoch.
  Mail is 2 s behind and the poll's 1.5 s, and more while a look runs long: an attempt to type into any row (a few seconds), or, in a Codex row,
  a queue command that hangs (10 s). The mail time is the clock of the computer that filed the line, so one that is ahead
  holds the row first until real time passes it; a line whose append failed at the sync and was cut back can count for
  the one look that read it; and a row whose session never joined has no handle to be sent mail at.
- Tests: `rows::ops::list::agent_str_host_filter_tests::the_list_says_each_rows_last_activity`,
  `rows::store::tests::boot_keeps_the_default_rows_creation`,
  `rows::run::observer::observer_tests::a_row_holds_the_input_time_its_supervisor_last_reported`,
  `rows::work_state::poll::tests::a_rows_input_time_alone_publishes_a_change_even_with_no_registry`,
  `rows::work_state::poll::tests::mail_filed_to_a_row_publishes_one_change_and_moves_it_once`,
  `comm::wake::unread::tests::the_newest_counted_line_tells_when_mail_was_filed`, and through a real
  daemon and capsule on Linux `capsule_workspaces::pty::typed_input_moves_a_terminal_rows_last_activity_in_the_list`,
  `comm_wake::filed_mail_moves_a_session_the_wake_does_not_type_into`,
  `comm_wake::a_codex_row_that_names_no_conversation_is_asked_nothing_until_it_does`,
  `comm_wake::mail_to_a_codex_row_that_is_not_ready_asks_nothing` and
  `comm_send::a_filed_send_moves_its_session_and_a_failed_one_does_not`.

Owns: the registry (`Workspaces`) and the row (`Workspace`) with its phase cell, guards, run gate and the default row's
rule; on disk `<config>/workspaces-<host>/<slug>.toml`, `<state>/workspaces/<id>/` with its tombstones, and
`workspaces/.registries-of`; the ops `workspace.create`, `workspace.destroy`, `workspace.list`, `workspace.activate`,
`workspace.reauth`, `workspace.restart`, `agent.join`, `pty.open`, `pty.input`, `pty.screen`, `page.reply` and `lane.connect` (which pipes the row's one socket, `row-<h>`, after resuming an absent one), and the `workspace.changed`
event; the supervisor's launch (state root, detached spawn per OS, durable parent, the Linux row scope), its start,
watchdog, observer, end and boot resume (`spawn/`, `run/`); the daemon's headless attach adapter (`run/headless.rs`,
using the capsule client under its guarantees 6 and 7), which the wake and page replies use too; the liveness stamp's choice of
handles (the rows that run); work-state: the reduction and
`sotd work-state`, the dialog tick and the poll (`work_state/`), and the scripts in `comm/work_state/`
(`comm-status.sh`, `comm-turn-auditor.sh`, the status hooks), with the reference page
`comm/adapters/claude/sot-comm/references/work-state.md`. Housed there and messaging's: the Stop hook's mail gate and
`comm-subagent-guard.sh`, until pass 4 moves the hooks to `sotd comm`.

Calls in: distribution's Unix installer (`spawn::state_root::qualify_state_root`, the privacy, local durability and
volume checks `qualified_state_root` also calls on the resolved state root); the window and the row CLIs
(`agents/spawn/`, `sot-fe`) through the ops above; lifecycle (`end_every`,
`forget`, `resume_all`, `close_gate_and_settle`, `claim_create`, `list`); the server (`row_or_reply`, `resolve`,
`capsule_guard`, `seed_default_row`, the bus setters, and page-channel `work_state::states` and `handle::row_of_handle`);
files and sidecars (a row's lazy handles); the chat's recipient (`chat/mail.rs`: `Workspaces::list`, `bound_handle`, `agent()`, `project_root` and the row id, to choose the folder's one Claude row else its one Codex row; not yet called by the running daemon); messaging's wake
(the declared handle, the headless client, `state_dir_for`, the probe, and for a Codex row `agent()` and `project_root`, with no client); every session's hooks and declarations
(`comm-status.sh`, which runs `sotd work-state`). The interfaces kept: every op's payload, `comm-status.sh`'s verbs and
exit codes, and the registry entry's fields. Gone: `SOT_COMM_ROW_HANDLE`, the daemon's own entry into `comm-status.sh`,
which a newer script refuses (exit 2): the daemon writes in its own process, and an older daemon running beside newer
scripts during an install logs one refused dialog stamp a row until it restarts.

Calls out: capsule (`sot-capsule supervise`, the supervisor client, the attach client); agents (argv, environment,
folder trust: `under_declared_prefix`, `claude_prepared_within`, `effective_claude_trust_file`); sidecars (`Kernel`,
`Repl`: `Workspace::repl` gives a row's REPL its folder, `repl` in the row's state folder, none with no state root, and
its host's birth, `HostBirth`: `sotd repl-host` from the daemon's own path, its standard error the daemon's log; on
Unix through the durable parent as a capsule's supervisor is born (`durable::launch`, the REPL folder the claimed state
folder, the daemon's environment, no scope of its own), so the host outlives the daemon, `--survives 1` where the
parent's control group is not the daemon's (Linux) and on macOS; on Windows created directly
(`spawn::detach::spawn_repl_host`) as a supervisor is, breaking away from the daemon's job where the job allows it
(`--survives 1`, which the host keeps only in no job at all) and else inside it (`--survives 0`), with a process group
and a console of its own and no window, its input and output closed, its working folder the REPL folder and its
environment the daemon's); files (`FilesMode`, `ConceptStore`, `Watcher`, `io::trash_file` for a deleted chat's folder); messaging (`edit_entry`,
`read_comm_agents`, `remove_comm_agents_for_workspace`, `stamp_last_seen`, `last_joiner`, the stamp's parser and
formatter `epoch_of` and `iso8601_utc_from_secs`, the wake's `dialog_of`,
`startup_of`, `type_if_free`, the list's `wake::not_woken_by_mail` and `wake::codex_binding`);
platform (dirs, the declared host, durable writes, locks); containment (`Signal`); pages (the `PageRow`, `PageOption`
and `RowRef` data shapes its server-built closures return).

Does not: run the agent's terminal or keep its screen (capsule); decide when rows end (lifecycle asks); read a screen for
mail or perform prompt typing (messaging's shared attempt, called by the wake and `page.reply`); build an agent's argv (agents); write the registry's address-book fields
or deliver mail (messaging); judge a turn's text (the turn auditor's Haiku call nudges the session; only the session's
own stamp changes a fact).

Crate: not drawn in this pass. Rows' target dependencies are capsule, agents, sidecars, files, messaging, containment
and platform; capsule (`sot-capsule`), containment and platform are crates, and agents, sidecars, files and messaging are
not. A `sot-rows` crate needs those four as crates first (the server's reply type, `HandlerOutput`, is wire's already).

Platforms: Linux runs the durable parent and tries a systemd scope per row (`spawn/row_scope.rs`), the one way a
destroy ends a child that left the agent's process group. When a transient scope is unavailable, a supervisor can
start without one and the durable parent can remain in the daemon's cgroup, so those processes can end with the
daemon's cgroup (capsule guarantee 3). macOS runs the durable parent and no scope; an agent that ignores SIGHUP can
outlive a killed supervisor (capsule guarantee 2). Windows creates the supervisor and the REPL host directly, trying
breakaway from the daemon's job; when that job forbids breakaway it retries inside the job, so the process cannot
outlive it, and a breakaway leaves the process in any job above the daemon's that forbids it.
A held fence is the supervisor's own exit 70. `sotd work-state` and the dialog tick run on all three. The scripts run under bash 3.2 and
Git Bash (messaging's rule, comm/CLAUDE.md).

Tests: one unit test per guarantee, `cargo test -p sot-backend rows::` (each named in the pass's result); the row half
of the integration suite `capsule_workspaces` on real daemons and capsules; `comm/tests/test-status-floor.sh` for the
hooks' events reaching the reduction.

Open (docs/defects.md: PTY-INPUT-MARK): a prompt carries no record of how its bytes reached the row. `pty.input`
types any bytes, unmarked, for any process of this OS account, and can type a line that begins `[sot-page] `, so
neither a prompt without a mark nor one with the page mark tells the person's keys from a program's.

Unbuilt: the rest of ROW-RESTART (docs/defects.md item ROW-RESTART, a feature): a restart action for a row in phase `terminal` or `ended_no_respawn`, for a Claude row, a resume by id (`--resume <id>`) and Shift+R in Sessions. `workspace.restart` is built for a Ready Codex session only (above). No guarantee here needs the rest: an attach resets an ended row, and a reauth restarts a live one in place.

The project chat reads the registry for the current entry of a canonical row id (`chat::current_row`: `Workspaces::resolve`, then the id compared exactly, since `resolve` also takes a slug) once per admitted action and holds no rows lock past the read; a row removed or replaced under a new id is then refused by the chat as `stale_row`. Rows owns the registry and the inert-anchor fact (`is_inert_default_anchor`); the chat's `admit` and `resolve` run on the blocking pool, so a slow folder lookup never holds a worker of the runtime.

## Folders
- `ops/`: the row ops clients call.
- `reauth/`: `workspace.reauth`, the accept half and the restart runner.
- `run/`: a row's run as the daemon sees it: phase words, observer, headless client, start, end, activation, watchdog,
  trust restart, boot resume.
- `spawn/`: launching a row's `sot-capsule supervise`: state-root checks, the detached spawn per OS, the durable parent,
  the Linux row scope.
- `store/`: the row toml store, its codec and the boot migrations.
- `work_state/`: the reduction, `sotd work-state`, the dialog tick and the poll, and the read of a session's project for `states` (`session_project.rs`, which answers the project the row keeps; `workspace.list`'s entry carries it too, so a window can declare it to another daemon).

## Files
- `mod.rs`: the `Workspace`, `Workspaces` and `Inner` structs, `row_or_reply`, the `WorkspaceChanged` event and the
  session name rule.
- `workspace.rs`: the row's methods, `Phase`, `Observation`, `SupervisorIdentity`, the phase cell, `now_unix`, and the
  REPL's folder and host birth (`repl_folder`, `repl_host_birth`).
- `registry.rs`: `Workspaces` insert, lookup, removal, observers, buses, the account and project cells and the per-row guard.
- `handle.rs`: the declared cell (`Declared`), `bound_handle`, `declared_handle`, the two moves of a handle
  (`set_agent_handle`, `clear_shared_handles`), the page channel's `row_of_handle` and the liveness stamp's choice of handles.
- `widgets.rs`: the widgets of the rows' folders: the read of a folder, the looks, what a running row answers, and one widget whole; `widgets/ends.rs`: when a running bar will be full.
- `end.rs`: the end API lifecycle calls: `end_every`, `forget`, `EndReport`.
- `gate.rs`: `RunGate`, `StartPermit`, `begin_start`, `close_gate_and_settle`.
- `anchor.rs`: the inert default anchor rule, `reset_agent_to_none`, `end_default_row_run`,
  `seed_default_row`.
- `state_folder.rs`: `close_row_folder`, the start sweep (`sweep_with`, `sweep_state_folders`), `retire`, `finish_retired_voyages`,
  `is_row_folder_name`, `AGE_FLOOR`.
- `work_state/question.rs`: the question-line convention, with table cases in `question_tests.rs`. The shared
  handle/host rule is exercised by `work_state/tests.rs::page_states_and_lookup_share_the_windows_handle_and_host_rule`
  and by the real-daemon page channel tests.

## Start here
`mod.rs` for the structs, then `registry.rs::insert` for how a row enters. A phase change:
`workspace.rs::apply_phase_observation`. A row's handle: `handle.rs`. A work-state write: `work_state/mod.rs::apply_event`.
