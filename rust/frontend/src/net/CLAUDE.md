# rust/frontend/src/net: the window's connections to daemons (fe-net charter)

## Idea
One long-lived connection per dialled host, retried forever; a remote host's is one login, its link, carrying the
control connection, the host's pages and its rows as channels. The UI sends typed requests on a host's channel and gets
typed events back from one fan-in; it never touches bytes. Part of the frontend; the crate's other subsystems call in
through the channel types below.

## Owns
- `on_workspace_list` carries `codex_terminal_only` from each daemon into `WorkspaceInfo`.
  See `workspace_tests.rs::a_listing_carries_each_rows_last_activity` for an older daemon's false default.
- The connection set, from `--dial <host>=<endpoint>` and `--socket` only (`dial::parse_dial_arg`,
  `dial::resolve_connections`).
- One task per host on the one-worker `sot-transport` runtime that `main.rs` builds (`transport::spawn`, then
  `connect_and_run`, `run_protocol`, `run_session`, and `steady_loop` in transport/steady.rs): connect, hello, a 30 s ping, reconnect on
  platform's `Redial` (`redial_for`: from 200 ms, cap 5 s on a pipe, 30 s on ssh or a relay), and a remote host's link
  (`sot_topology::link::Link`, started in `connect_and_run`, dropped when its session ends).
- Request ids and reply matching (`PendingKind`); the typed edges `OutgoingReq` (UI to daemon) and `IncomingEvt`
  (daemon to UI).
- A drawing sent only to a daemon that reads one: each connection keeps its own hello's `HelloRes::takes_drawing`
  (`SessionState`), and a `selection.set` that carries a drawing, on a connection whose hello did not say it, is answered
  `SelectionReply::Unsupported` and never written (an older daemon would read it as a clear); a clear and a text selection
  still go. A drawing on a page (`InkBase::Figure` with a `page`) goes only on a connection whose hello also said
  `HelloRes::draws_pages`, and is answered the same way on any other (a daemon that reads drawings and draws no pages
  would read the page's file as the figure, refuse it and withdraw the row's selection); a picture's drawing still goes
  to that daemon. Nothing is written for a drawing answered here, so the daemon holds what it held: fe-ui clears what
  the row held, once. Tests: `a_drawing_is_written_only_on_a_connection_whose_hello_took_one`,
  `a_page_drawing_is_written_only_on_a_connection_whose_hello_draws_pages`,
  `the_accepted_hello_sets_whether_the_connection_takes_a_drawing_and_posts_plain_text`.
- A page's words asked of a daemon that serves them: each connection keeps its own hello's `HelloRes::serves_page_words`
  (`SessionState`), and `OutgoingReq::PageWords { node_id, workspace_id, page }` (a `preview.get` for the page with `words`
  true, wire's guarantee 17), on a connection whose hello did not say it, is answered `PageWordsReply::Unsupported` and never
  written (an older daemon would answer with the page's picture). The reply is one `IncomingEvt::PageWords { node_id,
  workspace_id, page, reply }` naming the file, row and page asked, `Words` (the blob read by wire's one decoder, when the reply and its
  blob's descriptor both say `PAGE_WORDS_MIME`, for the page asked), `Unsupported`, `Refused { code, error }` (the daemon's error with its code, or an
  answer that is another mime, another page, a document the decoder refuses or a reply that does not parse) or `Ended`. It is
  not replayable: a request waiting, or written and unanswered, when its connection ends yields one `Ended` and is never
  written on a later connection; the window asks again for the page it shows then. The request carries the asker's `serial`
  and the event returns it, so the window's owner of the page's selection (`ui/events.rs` hands it the event) takes a reply
  only for the request it sent. Tests: `a_words_request_is_written_only_on_a_connection_whose_hello_said_the_daemon_serves_them`,
  `the_accepted_hello_sets_whether_the_connection_serves_page_words`, `a_words_reply_becomes_one_typed_event`,
  `a_words_request_ends_once_when_its_connection_ends_and_is_never_replayed` (which also pins the row the frame names).
- A page's selected words shared only with a daemon that takes them: each connection keeps its own hello's
  `HelloRes::takes_page_words` (`SessionState`), and a `selection.set` that carries `words` (wire's guarantee 13), on a
  connection whose hello did not say it, is answered `SelectionReply::Unsupported` and never written, as a drawing is (an
  older daemon would read it as a clear and answer `shared`); a daemon that serves a page's words need not take them, so
  the two flags are read apart. Tests: `a_words_selection_is_sent_only_where_the_hello_said` (a daemon that says every
  other flag and not this one is answered here, and the clear behind the words still goes),
  `the_accepted_hello_sets_whether_the_connection_takes_page_words`.
- What the window shows is written only to a daemon that reads it, and never replayed: `OutgoingReq::FeShown` (`fe.shown`,
  wire's guarantee 18) is written only on a connection whose hello said `HelloRes::takes_shown` (`SessionState`); on any other
  it is dropped with nothing written and no event, since an older daemon would log an unknown op for each report. A report
  waiting when its connection ends is retired with no outcome and written to no later connection, since the window's owner
  tells each daemon again at its next `Connected`. Tests: `a_shown_report_reaches_only_a_daemon_that_takes_it`,
  `the_accepted_hello_sets_whether_the_connection_takes_a_shown_report`, `a_shown_report_is_not_replayed` (`outbox_tests.rs`), and the golden's `fe.shown` row in
  `every_request_kind_and_its_error_reply_match_the_golden`.
- The hub's counts of new chat posts are read only by a daemon told so, and a seen is written only to one that sends them: the
  window's hello says `reads_chat_counts`, and each `chat.counts` evt is one `IncomingEvt::ChatCounts` (wire's `ChatCounts`),
  tagged with its host; the evt is the latest state, never a change, and one that does not parse is a warning and no event.
  `OutgoingReq::ChatSeen` (`chat.seen`) is written only on a connection that has been sent a `chat.counts`
  (`SessionState::counted`, set by `SessionState::note`, which every frame read after the hello's reply passes, so counts told during
  the preamble count too); on any other it is dropped with nothing written and no event, since an older
  daemon would answer it as an unknown op. It is fire-and-forget and replayable: a seen is idempotent and rechecked by the
  daemon. Tests: `the_windows_hello_says_it_reads_chat_counts`, `a_chat_counts_evt_decodes_into_its_typed_event`,
  `a_seen_goes_only_to_a_daemon_that_counts` (which also pins the line written; the golden's fake daemon sends no counts, so it
  holds no `chat.seen` row), `counts_told_before_a_preamble_reply_let_a_seen_out`.
- A post sent only to a daemon whose door posts plain text: each connection keeps its own hello's
  `HelloRes::posts_plain_text` (`SessionState`), and a `chat.post`, on a connection whose hello did not say it, is answered
  `ChatEvt::PostNotSent` and never written (that daemon sends the text as given, so `<!channel>` would ping). Tests:
  `a_post_is_written_only_on_a_connection_whose_hello_posts_plain_text`, `the_accepted_hello_sets_whether_the_connection_takes_a_drawing_and_posts_plain_text`.
- The hello's word on `HelloRes::posts_as_person` travels in `IncomingEvt::Connected`'s `posts_as_person` and nowhere else: the window
  never refuses a post for it (an older daemon posts it as the app), the Chat drawer's hint says which a post will be. Test:
  `a_hello_says_whether_the_daemon_posts_as_the_person_and_an_old_daemon_does_not`.
- The hello's `keeps_page_slots`, which no daemon built before the window's page places says (`takes_shown` is not it: the
  candidate before the places answers that), travels in
  `IncomingEvt::Connected`'s `keeps_page_slots` and nowhere else: the window asks the home page's grant only of a daemon
  that keeps a place for it (an older one drops the slot and spends one of the window's eight grants at each hello). Test:
  `a_hello_says_whether_the_daemon_keeps_page_places_and_an_old_daemon_does_not`.
- The hello's `keeps_projects` travels in `IncomingEvt::Connected`'s `keeps_projects` and nowhere else, and is the window's
  word that it may send a session's project: `OutgoingReq::WorkspaceCreate`'s `project` and `OutgoingReq::WorkspacePlace
  { workspace_id, project }` (`workspace.place`, wire guarantee 22) are sent only to a daemon whose hello says it keeps
  one, since an older daemon drops the field without a word and answers the op as unknown. `WorkspacePlace` is
  replayable, setting a value being no worse for a second write, and its reply is the typed `IncomingEvt::WorkspacePlaced`
  (the row and its project, or the daemon's words, an older daemon's unknown-op error among them); the window's keys and
  views that send these are fe-ui's. `WorkspaceCreate` also carries `project_chat` and `project_name` (a project's chat,
  made by the daemon when no folder is given), `WorkspaceCreatedInfo.existed` says the daemon answered the project's
  chat that was already there, and `WorkspaceInfo.project_chat` the session's mark; a daemon that predates them leaves
  them false. Tests: `a_create_reply_says_whether_the_projects_chat_existed`, `a_hello_says_whether_the_daemon_keeps_projects_and_an_old_daemon_does_not`,
  `a_place_reply_is_the_row_and_its_project_or_the_daemons_words`, and the golden's `workspace.create` and
  `workspace.place` lines (`golden_tests.rs`).
- A project's kept chats (the same guarantee): `WorkspaceCreate`'s `another` asks for one more chat;
  `OutgoingReq::ReopenChat { chat }` starts an ended one again, by a `workspace.create` that names it and nothing else, and
  is answered as any create, `WorkspaceCreatedInfo.reopened` saying whether its conversation came back and why not;
  `WorkspaceDestroyedInfo.chat_kept` says that the ended session's chat stays; and `OutgoingReq::DeleteChat { chat }`
  (`workspace.delete_chat`) is answered `IncomingEvt::ChatDeleted { chat, result }`, the `Ok` being the folder's place in its
  own trash or none for the system's, the `Err` the daemon's words, an older daemon's unknown-op error among them. Both
  requests are replayable, as the create and the destroy are, and a connection that ends first gives no event: the next
  one's list says what holds. Each `workspace.list` reply is two events in one order: `IncomingEvt::EndedChats { chats }`
  first, an empty one included, then `Workspaces`, so a view makes its rows once, at the second; a chat that does not read
  is left out and its neighbors are read. The Projects mode sends and reads them (fe-ui's contract). Tests:
  `a_lists_ended_chats_come_before_its_sessions_and_a_bad_one_is_skipped`,
  `a_chats_reopening_end_and_delete_are_told_as_the_daemon_says`, and the golden's `reopen` and `workspace.delete_chat` lines.
- The hub's project tree is read with `OutgoingReq::SharedProjects { after }` (`shared.projects`, wire's guarantee 19; the
  raw JSON answer is read only in `ops/shared.rs`, which says each member is optional and ignores a member it does not
  know). `after` is the copy's revision the window holds, left out when it holds none. The reply is one
  `IncomingEvt::SharedProjects { reply }`: `Tree(ProjectsRead)` (`revision`, `server_revision`, `connected`, `workspace`, `workspace_name`,
  `chosen`, `top`, `others`, `nodes` by id with `name`, `type`, `parts`, `places`, `goals` and `tasks`, `goals_listed`, and `suggested`, the `{workspace_id, node}`
  pairs the daemon offers for its sessions with no project, each defaulted; a member that is no suggestion is left out, and
  the daemon sends `suggested` with the `unchanged` answer too, since it follows the sessions and not the revision), `Unchanged { revision, suggested }`,
  `Unsupported` (a daemon built before the op, by its generic unknown-op answer), `NotJoined(words)` (the daemon's words,
  which name `sotd shared join`, for code `not_joined`), or `Refused(words)` for any other error and for an answer that does
  not parse. A node's `places` are `ProjectPlace {pointer, group, kind, address, path, opens}` (`kind` from the JSON's `type`),
  read one member of the list at a time: one with a member missing or of the wrong type is no place, and its neighbors, its
  node and the tree read as before; an older daemon's node has none. A node's `goals` are `ProjectGoal {id, title, state, tasks}`, and its `tasks`,
  those of no goal, and a goal's are `ProjectTask {id, title, state}`, each list read in the same way by the same function
  (`lenient_list`): one with no `id`, or with a member of the wrong type, is skipped, and a title or a state that is missing is empty.
  Each list is kept in the order it came in, which is the daemon's (goals by their order, tasks as they were made and the finished last).
  `goals_listed` is the daemon's word for which of them the answer holds (`all`, `unfinished` or `none`), kept as sent, and empty
  when the answer has none, which is an older daemon that says nothing of goals and not a project without any. A connection that ends first gives no event: the owner asks again at
  `Connected`, so the request is not replayable, or two reads would be out on the next connection. The daemon's telling that the answer may have changed
  (`shared.changed`, the same guarantee) is `IncomingEvt::SharedChanged`, whatever its payload holds
  (`reply_tests::a_shared_changed_evt_is_its_own_event_whatever_it_carries`); a daemon that predates it sends none. The Projects mode reads the event (fe-ui's contract, "Projects mode"). Tests (`ops/shared_tests.rs`):
  `the_request_carries_the_revision_held_and_waits_for_its_reply`,
  `a_tree_answer_is_read_whole_and_a_short_answer_reads_with_defaults`,
  `an_unchanged_answer_names_the_revision_and_holds_no_tree`,
  `the_suggestions_are_read_from_both_answers_and_an_older_daemon_has_none`,
  `an_older_daemons_answer_and_the_daemons_refusals_read_as_the_words_the_window_shows`, `a_reply_becomes_one_typed_event`,
  `a_place_that_does_not_read_is_skipped_and_its_neighbors_are_read`,
  `a_goal_or_a_task_that_does_not_read_is_skipped_and_its_neighbors_are_read`,
  and the golden's `shared.projects` row in `every_request_kind_and_its_error_reply_match_the_golden`.
- One place of a project is opened with `OutgoingReq::SharedOpenPlace { pointer, address, path, chat }` (`shared.open_place`, the same
  guarantee): the pointer's id with the address and path its row showed, sent as the request's `place`, and the running chat's
  session to open it in, sent as its `chat` and left out when none. The reply is one `IncomingEvt::SharedOpenPlace { pointer, reply }` naming the pointer
  asked: `Opened { workspace_id, node_id, folder }`, `Shut { why, words }` (`why` as the daemon sent it, so a later daemon's
  reason reads as itself; `words` empty when the answer has none), `Changed { address, path }` (nothing opened, since the record's
  are no longer the ones named: the ones it has now), `Unsupported` (a daemon without the op, and one that answers `bad_request`,
  since it read an earlier form of the request, in which no address was named: it opened nothing), `NotJoined(words)` or `Refused(words)`, the last
  also for an answer that does not parse. Opening again opens the same place, so it is replayable, and a connection that ends
  first gives no event. The Projects mode asks (fe-ui's contract, "Projects mode"). Tests: `an_open_place_reply_reads_as_opened_shut_older_or_refused` and the
  golden's `shared.open_place` row.
- A folder of an opened place is listed with `OutgoingReq::PlaceChildren { workspace_id, node_id }`: on the wire the ordinary
  `tree.children` of the chat's row, under a pending kind of its own, as a result's reveal has one. The reply is one
  `IncomingEvt::PlaceChildren { workspace_id, node_id, reply }` naming the row and the node asked, `reply` the entries or the
  daemon's words (or words saying the reply does not parse), and never the Files tree's `TreeChildren` or its failure, so no
  listing of a place reaches the Files tree. A read, so it is replayable, and a connection that ends first gives no event. The
  Projects mode asks. Tests: `a_place_listing_is_its_own_request_and_its_reply_its_own_event` and the golden's last
  `tree.children` row.
- The reconnect memory, `session-<host>.json` (`state::state_path`, `load`, `save`), and the throttle that writes it
  (`StateSaveGate`, `SessionState`).
- The only writes of each remote host's `sot_topology::link::LinkHandle`: up at an accepted hello (`run_session`), down
  when the session ends (`run_protocol`).
- The window's identity (`identity::FrontendIdentity`, `identity::frontend_identity`) and the per-host helpers
  (`hosts::resolve_default_host`, `hosts::lane_dial`) live here; the per-host table is `hosts::HostTable`, held by the
  window's `State` as `hosts` and written from `ui/`.

## Promises
- Events carry the dial `HostKey`; the daemon's declared host is display only (`IncomingEvt` tagging in `transport`).
- One link per dialled remote host, owned by that host's task: the task starts the link (`Link::start` from the host's
  recipe or relay path), runs the control session over channel 0, puts the host's `LinkHandle` up at the accepted hello
  and down when the session ends; a refused hello leaves it down, and the link drops with the session. A far end that
  refuses the link itself (a bridge from before the link, another link number) is shown as a hello refusal is.
- Pages and rows open channels, never logins: the page proxy's `pipe_one` opens a channel on the host's handle and runs
  `pipe_one_over` over it; the attach endpoint's `LaneDial::Link` opens one per dial. A link that is down closes a
  browser connection at once and makes a lane dial fail `LinkDown`; one that ends mid-handshake or mid-page ends it
  the same way, whatever the page's copies wait on. A page's open waits at most `LINK_REPLY_BOUND`.
  Tests `a_remote_host_costs_one_login_for_control_pages_and_rows` (transport/tests.rs, one relay connection for
  control, two pages and three lane dials) and `pages::tests::a_down_link_closes_a_browser_connection_at_once`.
- The link's start waits `SSH_LOGIN_BOUND` (30 s) for its `link.hello` answer, and each reply on the connect path (the
  hello, then the preamble's tree.root and preview.get) arrives within the same 30 s, or the attempt ends with a
  disconnect that names the step (`read_connect_reply` in transport/hello.rs).
- No frame is half-read across a `select!`: reads go through one held future (`read_owned`).
- Every `figure.get` ends in exactly one result (`send_figure_get` records its `PendingKind` before it writes), which the
  Widgets drawer's pictures rest on too: its asks are told from a markdown figure's by their url.
- A `page.reply` answer is about the handle the confirmed reply was sent for, never whatever the window shows by the
  time it lands: `send_page_reply` records `PendingKind::PageReply { handle }` before it writes, and `IncomingEvt::PageReplied`
  carries that handle with the daemon's `outcome` and `detail` (an error reply is outcome `error` with its words; an
  answer that does not parse is never `sent`). A connection that ends before the answer yields outcome `unknown` for that handle (`PendingGuard`), once. The
  An older daemon's generic unknown-op answer to an op (exactly `{"error": "unknown op: <op>"}`, no code, no other field;
  `ops::is_unsupported`, which names no op) ends that one request as outcome `unsupported` with the daemon's words, shown
  to the person as before, and the connection goes on serving; the same words for another op, extra fields or a success
  that does not parse stay outcome `error`. A future op declares itself the same way. The
  request is made only from the window's reply bar (fe-ui); the transport adds nothing to it and never retries it. Tests `ops::pages::tests::a_page_reply_answer_carries_its_handle_outcome_and_reason`,
  `ops::pages::tests::only_the_real_unknown_op_answer_is_unsupported`, `tests::an_unknown_op_reply_ends_only_that_request_as_unsupported`,
  `reply_wait_end_tests::a_page_reply_without_its_answer_is_unknown_when_the_connection_ends` and the golden
  `every_request_kind_and_its_error_reply_match_the_golden`.
- A `docs.open` reply is about the slot its request named, whatever the window shows by the time it lands (the reply
  frame does not echo it): `send_docs_open` records `PendingKind::DocsOpen { slot }` before it writes. A request with slot
  `none` encodes as it always has, so the golden frames do not change, and its reply is `IncomingEvt::DocsOpened`, which
  the browser's open consumes; a request with a slot has its reply, a URL or the daemon's refusal, as
  `IncomingEvt::DocsSlotOpened { slot, result }`, an event the browser's open never sees, so no slot's reply opens a
  browser. A slot has at most one open in flight on a computer, and its owner keeps to it (the reply names no page, and the daemon runs
  opens unordered, so two for one slot can land in either order); a link that drops during an open tells the owner
  nothing of it, so the owner learns of the drop from `Disconnected` and asks again at the next `Connected`. The preview
  slot's open is not replayable, so an ask never outlives its connection and answers a file the pane has left. Tests
  `reply::tests::docs_open_reply_carries_its_slot` and `outbox_tests::the_preview_pages_ask_is_not_replayed_and_an_ordinary_open_is`.
- The daemon's own Projects page is asked for with `OutgoingReq::ProjectsPage` (`projects.page`, its payload `{}`), and its Widgets page with `WidgetsPage` (`widgets.page`), answered by `IncomingEvt::WidgetsPage` in the same way
  (`release_page_reply`). The reply
  is one `IncomingEvt::ProjectsPage { reply }`: `Granted(url)`, `Unsupported` (a daemon built before the op, by its generic
  unknown-op answer) or `Refused(words)`, the daemon's words without the code, or words of the window's own for an answer
  that does not parse. Asking again answers the same address, so it is replayable, and a connection that ends first gives no
  event: the owner asks again at `Connected`. Tests: `ops::pages::tests::a_release_page_reply_reads_as_granted_older_or_refused`
  and the golden's `projects.page` and `widgets.page` rows.
- `OutgoingReq::FeWidgets` (`fe.widgets`, wire's guarantee 20) is written once and never replayed, its ack ignored: its owner, the Widgets drawer, tells the hub's next connection again (the same test, and the golden's row).
- A request that must not run twice is written on one connection at most. Each `OutgoingReq` kind says whether it is
  replayable (`OutgoingReq::replayable`, one arm per kind); the requests wait in an `Outbox`, and `Outbox::retire` ends
  every waiting one that is not replayable when a connection ends (`run_protocol`) and when the next is about to send its
  hello (`run_session`), with the one outcome its kind already gives a connection that ended (`PendingGuard`: `page.reply`
  is `unknown`, an eval its error frame), so a request is never written on a later connection and never reports twice.
  Marked: `page.reply`, `repl.eval`, `repl.run_file`, `chat.post` (`unknown`), `selection.set` (`Ended`), a words request (`Ended`), `chat.watch` and `chat.history` (no event: the chat owner watches again on every `Connected`, and a replayed read could be taken as the new watch's snapshot; the drawer's own page or thread read (B5) is dropped the same way and must ask again on `Connected`), `chat.file` and `shared.projects` (no event: the owner of each asks again on `Connected`). Limit: the other writes (`ConceptWrite`, `FileWrite`,
  `FileDelete`, `DirCreate`, `FileUpload`, `WorkspaceCreate`, `WorkspacePlace`, `WorkspaceDestroy`, `ToggleHidden`, `AgentSend`,
  `ReplInterrupt`) stay replayable, because a connection's end gives their callers no outcome yet; a request sent during
  the few milliseconds of the next connection's hello and preamble is that connection's. Tests in transport/outbox_tests.rs:
  `a_reply_queued_between_connections_is_not_written_on_the_next`, `a_reply_cut_during_its_write_and_one_behind_it_are_not_written_again`,
  `an_accepted_reply_with_no_answer_is_unknown_once_and_not_written_again` (the real reconnect loop against a fixture
  daemon that counts the requests it receives) and `a_retirement_ends_the_unreplayable_and_keeps_the_rest_in_order`.
- The window's parked-file return check uses the ordinary `preview.get` wire request. Its queue entry expires with
  its connection. The transport publishes its preamble and its ready state through the same watch whose read guard
  the window holds at enqueue. The transport sets it down before retiring the outbox.
  `the_preamble_and_retirement_bound_a_return_to_one_connection` covers the handshake, loss and queued page turn.
- A daemon `bus.lost` evt is decoded into the typed `IncomingEvt::BusLost { bus, skipped }` (a missing count reads as
  0), never the generic `Event`; the window's one arm logs it and gives a lost `chat.changed` to the chat owner, which watches again; no other pane recovers from loss yet. Tests
  `reply_tests::bus_lost_evt_decodes_into_its_typed_event`.
- `on_workspace_list` carries both mail warnings into `WorkspaceInfo`. An older daemon's missing
  `mail_waits_for_prompt` reads false. The warning is independent of `not_woken_by_mail`. It is one field for two causes, an
  interrupted Codex conversation and a Claude session whose wake the daemon has withheld for two minutes; the window reads
  no reason (`mail_withheld_reason` is the daemon's and `sotd status`'s).
  See `ops/workspace_tests.rs::a_listing_carries_each_rows_last_activity`.
- `on_workspace_list` also copies each row's `project` and `widgets` (wire guarantee 20) into `WorkspaceInfo`; an older
  daemon's entry has neither and reads as none, and a widget this build cannot read is left out. The
  window's declaration carries both, and the Projects mode lists a session by its project (fe-ui's contract). Test
  `ops/workspace_tests.rs::a_listing_carries_each_rows_project_and_widgets`.
- The state of a daemon's own link to the hub (`DaemonVersion.hub_link`, wire guarantee 3) is asked for with the typed
  request `OutgoingReq::VersionQuery` (replayable, a read) and told as one typed event per answer, `IncomingEvt::HubLink
  { down }`, tagged with its dial host: `Some(LinkDown)` when the daemon says its own link is down, `None` for an
  answer that says nothing, an older daemon's, and one that does not parse, so a mark is cleared and never
  invented. The hub's list of other computers is not read (`ops/workspace_tests.rs::a_version_answer_tells_the_down_link_or_nothing`).
  Nothing pushes a change, so the window's owner asks again at its own pace, once a minute per connection; the window asks `version.query` for nothing else, so that is a new request, and each answer makes the daemon re-read its `hosts.toml` and its update record and can broadcast `topology.changed`.
- The state of a daemon's update (wire guarantee 16) reaches the window as one typed event, `IncomingEvt::Update
  { state }`, tagged with its dial host like every event: once right after that connection's `Connected` when the
  hello's reply carried a state (`accept_hello`), and once for each `update.state` evt (`handle_response_frame`),
  never the generic `Event`. It is its own event and no field of `Connected`. A daemon that predates the state sends
  neither, so the window is told nothing for it; a hello whose `update` is no state still connects and gives no
  event (the wire's lenient read); an evt whose payload is no state is a warning and no event; a phase this window
  does not know is the event with `UpdatePhase::Other`. An older window reads past the hello's field and takes the
  evt on the generic path, which logs it at debug (`an_unknown_evt_op_reaches_the_generic_event_path`). fe-net keeps
  no copy of the state: `ui/events.rs` routes the event to fe-ui's `UpdateMark`, which keeps the local daemon's.
  Tests `transport::tests::a_hello_with_an_update_state_emits_it_after_connected_and_an_old_daemons_emits_none`,
  `reply_tests::an_update_state_evt_decodes_into_its_typed_event`.
- The project chat is typed edges on the host's one control connection, so a remote host's chat costs no login and no
  channel (M7; `a_remote_host_costs_one_login_for_control_pages_and_rows` sends a resolve, a watch and a post, and the
  others share their path): `OutgoingReq::{ChatResolve, ChatWatch, ChatUnwatch, ChatSeen, ChatHistory, ChatPost, ChatPostFile, ChatFile, ChatConnect, ChatWorkspaces, ChatChannels, ChatPair}`
  and `IncomingEvt::Chat(ChatEvt)` (transport/ops/chat.rs). A reply carries the request it answers (the row, target,
  history query or post), and is `Done`, `Unsupported` (an older daemon's exact unknown-op answer, which ends only that
  request: `old_daemon_chat_refusal_preserves_other_requests`) or `Refused(code)` (`Other` for a code the window does not
  know). `chat.unwatch` is fire-and-forget. `chat.changed` and `chat.status` are decoded into `ChatEvt::Changed` and
  `ChatEvt::Status`; one that does not parse is a warning and a `ChatEvt::Unreadable`, a loss the owner resyncs from. A post is written on one connection at most
  (`ChatPost` and `ChatPostFile`, whose reply is `ChatEvt::FilePosted`, are not replayable) and its outcome is `Done(Unknown)` unless the reply proves it was not made: an error
  reply whose code is not a refusal `ChatCode` (`handler_error`), an answer that does not parse and a connection that
  ends first are unknown, never refused, so the window never offers to resend (tests
  `a_post_answered_by_a_handler_error_is_unknown_never_refused`, `a_posted_reply_with_unlinked_or_mentioned_entries_it_cannot_read_is_still_posted` (a `posted` reply's cosmetic `unlinked` never makes it unknown: wire reads it leniently), `a_chat_post_without_its_answer_is_unknown_and_never_written_again` (which also pins the dropped watch and read),
  `a_chat_reply_carries_its_request_and_its_refusal`, `chat_events_decode_into_their_typed_events`, which pins `Unreadable`,
  `a_file_post_without_its_answer_is_unknown_and_never_written_again`). A file post passes no `posts_plain_text` gate:
  every daemon that knows `chat.post_file` escapes its comment, and one that does not answers `Unsupported`.
  The setup requests are the same edge (`ChatEvt::{Connect, Workspaces, Channels, Paired}`, each reply `Done`, `Unsupported` or `Refused(code)`).
  `ChatChannels { workspace }` and `ChatPair { row, workspace, channel }` send `workspace` only when it is `Some` (none:
  `chat.toml`'s, all an older daemon has), and `ChatEvt::Channels` carries the workspace it asked, so a refused list, which
  holds no entry, still says which list it was; `ChatWorkspaces` (`chat.workspaces`) answers `Unsupported` from an older
  daemon, which serves one workspace (`the_setup_replies_carry_their_request_and_refusal`; the golden file pins both
  requests' lines).
  `ChatConnect` (three tokens: `bot_token`, `user_token`, `app_token`; its `Debug`, pending kind, event and log line print no byte of any, `a_connect_formats_and_logs_no_token_byte`) and `ChatPair` are written on one connection at most (not replayable), since either may have been saved: a
  connection that ends first, a `handler_error` and an answer that does not parse give `ChatEvt::ConnectUnknown` or
  `PairUnknown { row, channel }` once, never a refusal, and the owner resolves again and never sends it again (tests
  `a_connect_or_pair_without_its_reply_is_unknown_once_and_never_written_again`, `the_setup_replies_carry_their_request_and_refusal`).
  `ChatConnect`'s `replace_app` is sent only when true (the person's word to replace the Slack app the workspace runs with
  now), and a connect refused `other_app` is `ChatEvt::OtherApp(ChatOtherApp)`, the refusal's body (all of it none when it
  does not parse), never `ConnectUnknown`, since nothing was saved (`a_connect_refused_for_another_slack_app_carries_what_to_ask_with`).
  `ChatFile` asks for one picture of the target's channel (`chat.file`) and is the one chat reply that takes the frame's
  blob: `ChatEvt::File { req, reply }`, `reply` `Done(ChatPicture { mime, bytes })` only when the blob is the length the
  reply declares and within the request's own variant's bound (`MAX_THUMB` for a thumbnail, `MAX_CHAT_FILE` for an
  original), else `Refused(Failed)`, since the codec read the blob before the decode (a declared length past `MAX_CHAT_FILE`
  does not decode and is `Refused(Other)`, as any answer that does not parse); a refusal is its code and an older
  daemon's unknown-op answer `Unsupported`; `ChatPicture`'s `Debug` prints the byte count. It is not replayable and gets
  no event when its connection ends, waiting or in flight: its owner asks again at `Connected` (tests
  `a_file_reply_carries_its_request_and_its_bytes`, `a_file_read_without_its_answer_ends_with_no_event_and_is_never_written_again`).
  The window's pictures owner sends it for thumbnails (fe-ui contract); nothing draws or opens one yet.
  `ChatWorkspaces` and `ChatChannels` are reads: replayable while waiting, like a resolve, and given no event when its connection ends with it in flight. A token
  the window sends is a wire `ChatToken` (`Debug` is `<redacted>`); the connect's pending entry and its events name nothing
  of it and fe-net logs the op name alone, so a token reaches the daemon and nothing else (test
  `a_connect_formats_and_logs_no_token_byte`); a token held elsewhere in the window is the owner's to keep out of its own
  `Debug` and status line. Limits: fe-net does
  not order posts, does not resync after `bus.lost`, a `chat.status` or an `Unreadable`, and does not pace resyncs; a
  watch, history, picture or resolve in flight when a connection ends gets no event. Those are the chat owner's (`ui/drawer/chat/`,
  fe-ui's contract), which `ui/events.rs` routes `IncomingEvt::Chat`, `BusLost` and each link's coming and going to.
- The row's selection is one typed edge, `OutgoingReq::SelectionSet { req }` (a text selection, a drawing or a clear) and
  `IncomingEvt::Selection { req, reply }` (transport/ops/selection.rs). A reply carries the request it answers, so a clear's
  reply differs from a set's, and is `Done(state)`, `Unsupported` (an older daemon's exact unknown-op answer), `Refused { code,
  error }` (also an answer that does not parse) or `Ended`. It is not replayable: a request waiting, or written and unanswered,
  when its connection ends yields one `Ended` and is never written on a later connection, because the one owner that knows the
  current selection, the window's selection share, sets it again after a reconnect (the drawing plan's orderings), and a stale
  replay could publish a selection the person withdrew. Tests `a_selection_reply_is_one_typed_event`,
  `a_selection_set_ends_once_when_its_connection_ends_and_is_never_replayed`; `ui/events.rs` drops the event until that owner exists.
- A result-tree completion carries the canonical workspace id and result/attempt serials saved at issuance through the request-id pending entry; the existing fan-in envelope supplies its dial HostKey. These identities are local and change no daemon payload.
- A down ssh host costs at most two logins a minute, and a daemon that answers the hello and then drops costs no more:
  the wait starts over only after a session that lasted `STABLE`, or at F5 (`redial_for`, `Redial`). That is every
  login the window makes to the host.
- A burst of replies costs one reconnect-memory write per 2 s, and the last revision is flushed when the session ends
  (`StateSaveGate`, `SessionState`'s drop).
- A pipe host is leased before its data connection (`connect_and_run` calls `Leases::before_data_connection`); a
  sent lease request is never dropped, and one unanswered for `LEASE_REPLY_WAIT` (5 s) is named on the status line as a
  disconnect (`before_data_connection`'s `unanswered`).
- A blocked steady-state request or ping write never suspends the held reader; reply/event progress and pending cleanup remain on the connection task.
- A connection that has brought no byte from the daemon for three ping intervals (90 s) ends with the disconnect
  `nothing from the daemon in 90s`: the window's half of the daemon's own 90 s rule, which holds because the daemon
  runs no op inline that can outlast it (server charter). Bytes, not frames, keep it: a large reply still arriving is
  the daemon talking (`SILENT_PINGS`, `Heard` in transport/steady.rs); the reads after the outgoing side closed end at
  the same bound. The loop polls its sends before its read and the deadline last, so a flood of events cannot starve a
  request, and a frame already readable when the deadline passes is read, not cut.
- Unix parsing classifies generated hub-relay paths once; Relay remains distinct from Pipe through control, lease, page and lane selection: a relay host has a link, no lease.

## Connections
Each connection is one row of docs/integration.md, owned by its provider. Provides: `OutgoingReq`, `IncomingEvt`,
`HostTable`, `lane_dial`, `ResolvedDial`, Dial::Relay, ResolvedDial::Relay. Uses: sot_topology::relay_host_for_path, `Frame`, `codec::read_frame`, `codec::write_frame`, `hello`,
`PROTOCOL_VERSION`, `rust/protocol/src/ops/mod.rs`, `rust/protocol/src/ops/`, `version_line`, `--version`,
`SshRecipe::new`, `is_plain_host_name`, `Link`, `LinkHandle`, `LinkRoute`, `connect_local`, `Redial`, `STABLE`, `Leases::before_data_connection`, `sot_state_dir`,
`sot_config_dir`, `host_name`, `tree.root`, `tree.children`, `directory.list`, `nav.toggle_hidden`,
`preview.get`, `preview.set_scale`, `image.crop`, `concept.read`, `concept.write`, `concept.list`, `file.read`,
`file.write`, `file.delete`, `file.download`, `file.upload`, `dir.create`, `repl.eval`, `repl.run_file`,
`repl.interrupt`, `repl.execute`, `kernel.request`, `math.render`, `pluto.open`, `monitor.subscribe`,
`monitor.unsubscribe`, `monitor.history`, `repl.frame`, `monitor.tick`, `video.open`, `docs.open`, `projects.page`, `widgets.page`, `fe.widgets`, `quarto.open`,
`page.reply`, `selection.set`, `chat.resolve`, `chat.watch`, `chat.unwatch`, `chat.seen`, `chat.history`, `chat.post`, `chat.file`, `chat.connect`, `chat.workspaces`, `chat.channels`, `chat.pair`, `chat.changed`, `chat.status`, `chat.counts`, `proxy.connect`, `ensure_proxy_for_url`, `pipe_one`.

## Folders
- `transport/`: the per-host connection task: connect, hello, the steady loop, reply matching.
- `transport/ops/`: one file per op family under it: each op's request write and the event its reply becomes.

## Files
- `dial.rs`: the connection set from `--dial` and `--socket`.
- `hosts.rs`: per-host helpers (`resolve_default_host`, `lane_dial`), `HostTable`, and `spawn_transports`, which starts one
  transport task per host from `resumed`.
- `identity.rs`: this frontend's one declared identity and its `fe@<host>` address.
- `mod.rs`: declares the five parts, and in tests the in-process link fixture (`link_fixture_tests.rs`).
- `state.rs`: the persisted reconnect memory, one `session-<host>.json` per host, and the throttle that saves it.
- `transport/`: the control transport, one task per host, a remote host's over its link.

## Start here
`transport::spawn` for the life of one host's connection (then `connect_and_run`, `run_session`, `steady.rs` `steady_loop`);
`dial::resolve_connections` for which hosts are dialled.
