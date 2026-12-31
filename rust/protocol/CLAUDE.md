# rust/protocol: wire (contract)

The wire is what the window, the daemon, the shell clients and the daemon's other-computer links speak: the frame, its
codec and size cap, every op's payload, the protocol integer and the product version. It does not own the capsule's
row frames (`rust/capsule/src/row/`: capsule's) or the sidecars' own protocols (the kernel's and the
REPL's JSON lines: sidecars'). The crate (`sot-protocol`) is shared by the window and the
daemon and owns no runtime state. It depends on platform only, for the host name and the OS account a hello
declares. Topology (hosts.toml, endpoints, the ssh recipe and the lane client) is the crate `sot-topology`, which
depends on this one; the payload of op `topology.set` is topology's (`sot_topology::TopologySetReq`), and only the op's
name is in this crate's one op table.

## Guarantees
1. **An envelope is at most 1 MiB in every reader and writer.** `MAX_ENVELOPE_BYTES`, its newline not counted;
   `write_frame` and `write_frame_blocking` fail with `EnvelopeTooLarge` before writing a byte; `read_frame` refuses an
   envelope one byte past the cap, never reading a line with no newline to its end; `read_frame_blocking` caps while
   it reads. Rests on: one constant and one codec; the blocking envelope writer is the blob writer with no blob, and the
   hand-decoded hello of the capsule's row socket (`sot-capsule`'s `RowHelloExchange`) keeps the same cap on its whole line.
2. **A blob is exactly its declared length.** A frame whose payload has `blob.len` is followed by exactly that many
   bytes; `write_frame` refuses a blob whose length differs from the declared one (or a blob the payload does not
   declare) before writing a byte; `read_frame` reads them and grows its buffer only with bytes that arrived, reserving
   at most 64 KiB up front (`BLOB_RESERVE_BOUND`), never the length the envelope declares; `read_envelope` reads the envelope alone, for a reader that must not read a blob it has not
   admitted; the envelope-only `read_frame_blocking` never reads a blob tail (an admission reads it first), and the pair
   `write_frame_blocking_blob` and `read_frame_blocking_blob` holds this guarantee for a blocking connection: the
   writer refuses a mismatch before a byte, the reader reads exactly the declared length and names a shortfall. A row
   reader judges a row by its hello's row number (the capsule's `ROW_PROTOCOL`), never by a frame's `v`.
3. **A payload grows only by defaulted fields; any other change raises `PROTOCOL_VERSION`, and hello refuses the
   mismatch.** Payload types are plain serde structs, so a client in another language needs only the op name and the
   JSON shape. The integer (4 since pass 6c-1a2, which changed what `lane.connect` pipes: its request is `{target, token}` and
   `DaemonVersion` lost its lane protocol integer, keeping an always-empty `lane_build` so an older reader still parses the
   answer, `an_older_readers_daemon_version_parses_a_new_answer`) is declared by every hello (`HelloReq::this_process`), by the shell client's literal
   (held to it by a test that runs it), and refused on mismatch by the daemon's hello, the server's check of this
   integer (`rust/backend/src/server/hello_protocol_gate_tests.rs`, where `hello_refuses_protocol_3` pins the last release's integer as refused, and `rust/backend/tests/admission.rs`). serde does not
   enforce the defaulted-field rule: it is a maintenance obligation, held by review and by previous-shape tests only for
   the hello and version query (`ops/session_tests.rs`, where the last release's `DaemonVersion` is frozen and the last release's whole `HelloRes` parses with `takes_drawing` and `posts_plain_text` absent), the lease
   (`ops/lease_wire_tests.rs`) and docs opens (`ops/pages_tests.rs`). `DocsOpenReq.direct` is an additive field defaulting
   to `ReplyScope::None`; an older frontend's payload without it grants no direct scope. `DocsOpenReq.shared` is the same:
   a bool defaulting to false and left out of the frame when false, so an older payload grants no shared right
   (`docs_open_grows_by_a_defaulted_shared_right_and_old_payloads_grant_none`). `DocsOpenReq.slot` is the same: `PageSlot`
   (`none`, `home_base`, `preview`) defaulting to `none` and left out of the frame when `none`, both named variants from the
   first release that has the field so a later step adds none an older daemon cannot decode
   (`docs_open_slot_defaults_and_none_is_left_out`). `DocsOpenReq.keeps`, the grants of that slot the window still uses, and
   `DocsOpenRes.stands`, how the page's file stands, are the same: left out where there are none, so an older window holds one page
   of the slot as before, and an answer without `stands` tells a newer one that its daemon does
   (`docs_open_names_the_pages_kept_and_its_answer_how_the_file_stands`). `projects.page`, a window's ask for the address of the Projects page
   that came with the daemon's release, is an op of its own and no field of `docs.open`: its request is `{}` with every member
   ignored, its reply `docs.open`'s (`DocsOpenRes`) or `{error, code}`, and a daemon older than it answers
   `{"error": "unknown op: projects.page"}`, so it adds no protocol number and no hello flag. `widgets.page` is the same for the release's
   Widgets page. Adding authority must never
   change that default; `CommFileReq.expected_row` is an additive optional field, left out of the frame when unset, so an
   ordinary filing is the one an older daemon reads (`the_expected_row_is_an_optional_wire_field`). An older daemon would
   drop the field and file as an ordinary request, so a request that names a row is never sent to another daemon: the daemon
   that receives it is the only one that admits it, and the contract of messaging says so; incompatible scope vocabulary changes follow this same protocol-number rule.
   `WorkspaceListEntry.active_at` (the row's last activity, rows' rule) is an additive string defaulting to empty, and
   empty is a daemon before the field, which the window reads as the signal to sort by `agent_status_at`; the list entry's
   previous shape is pinned in `ops/workspace_tests.rs` (`a_list_entry_grows_by_its_last_activity_and_stays_additive`).
   `HelloRes.repl_running` keeps its shape while it names more: since the REPL hosts it also names, by the daemon's
   numbers, the runs no window numbered that a host carried over a daemon restart, and a window's own carried run by
   the window's number, and, to a window, a carried run another window of its declared host numbered, by the daemon's
   number; a window before it reopens each as it reopens its own, and no protocol number moves.
   `HelloRes.repl_text` (`ReplText {eval_id, text, workspace_id?}`: what a carried run printed since its daemon
   attached it, and its row) is additive, left out when empty, and so is its row, left out when none: the last
   release's reply reads as carrying none, a record without its row reads as none, whose run a window opens no entry
   for, and a window before either ignores it (`ops/session_tests.rs::repl_text_is_additive`).
   `DaemonVersion.hub_link` (`HubLink {down?: LinkDown {since, tries}, unlinked: [Unlinked {host, since, daemon_start}]}`,
   `ops/hub_link.rs`) is the state of the daemon's link to the hub, as `update` is the state of its update: left out when
   nothing is down, so the last release's answer reads as telling none and a reader before it ignores it; a value that
   is not that shape reads as none and never refuses the answer, and `unlinked` is cut at 64 entries on decode
   (`ops/hub_link_tests.rs::the_version_answer_carries_the_hub_link_and_stays_additive`,
   `a_list_of_unlinked_computers_is_cut_at_its_bound`). `LinkDown.tries` 0 says the link could not be started. It carries no error words; the times are unix seconds and
   the one function `utc_words` words them. No protocol number moves.
   `WorkspaceListEntry.codex_terminal_only` identifies [Codex on Windows](../../docs/src/guide/codex-windows.md) for the host-specific mail mark.
   The separate `agent_handle` tells the window when to clear `[No handle]`. Older senders read as false and false is omitted. See the window's workspace list test
   `a_listing_carries_each_rows_last_activity` and `tests/codex_windows.rs` in the backend.
   `HelloReq.reads_chat_counts` is an additive bool defaulting to false and left out when false: the last release's request reads false, and a daemon sends `chat.counts` only to a connection whose request says true (`ops/session_tests.rs::a_hello_request_says_it_reads_chat_counts_and_stays_additive`).
   `WorkspaceListEntry.mail_waits_for_prompt` reports a session whose mail waits for a person: a bound Codex conversation at rest
   after an interruption, or a Claude session at rest whose unread mail has had no wake typed for two minutes, whatever refused
   it (`mail_withheld_reason`, the wake's reason, defaulted and absent when empty, tells the second). It defaults to false and is absent when false. Older readers ignore it. The separate `not_woken_by_mail`
   field permits restart only on Unix. On Windows it reports a missing current binding. See `ops/workspace_tests.rs::only_an_interrupted_session_sends_a_prompt_warning`.
   The families with none are agent, browse, lane, monitor, pty, repl, update's check and apply payloads (the two
   `update` fields have guarantee 16's), the rest of workspace (`workspace.restart`'s `WorkspaceRestartReq {session, by?}` (`by` the asker's own row id, absent when empty, an older sender's none) and `WorkspaceRestartRes {outcome, workspace_id, slug, detail}`, and `WorkspaceListEntry.not_woken_by_mail`, absent when false, so an older reader reads false; a daemon that predates the op answers its unknown-op error with no `code`; `ops/workspace_tests.rs` pins the field; `WorkspaceListEntry.repl_survives`, the row's REPL host said it outlives the daemon, absent when false, so an older daemon's entry reads as a REPL a restart ends, which is true of it, pinned beside it) and the preview payloads (`ir.rs`), and the other page
   payloads have no previous-shape fixtures.
4. **A child's output is read by lines, lossily, so no byte ends a reader.** A line is the bytes up to `\n`, less a
   `\r` before it, decoded lossily, through `ChildLines` or `blocking_child_lines` only; `rust/clippy.toml`'s
   child-output group refuses tokio's and std's strict line readers. Each user keeps its own proof (the sidecars'
   children, the window's ssh stderr, the hub link, the dial, the lane client).
5. **The version string is for people; policy asks `is_release_build`.** (The stamp is a snapshot: `build.rs` reads git
   when the build script last ran, so a commit made after it and before the next build script run is not in it.) The string is bare `X.Y.Z` only for a CI
   build on its clean release tag; every other build carries `+src`, `+<sha>` or `+<sha>-dirty`; the predicate and
   the string never disagree. Rests on: `build.rs` stamping the inputs, one definition of each.
6. **The shared grammars have one parser.** The annotation header (two complete trimmed `---` fence lines, CRLF and
   indentation tolerated, an unclosed header has no hash, the body bytes kept); the physical scale (a string unit and
   a nonempty axes array of string names with finite positive `nm_per_px`); the loopback page URL; the video suffix
   classification (the Julia twin is exercised against the same corpus); page reply text (`page_reply::line` and
   `check_line`). Reply text trims ASCII spaces, is nonempty and at most `MAX_TEXT` (512) UTF-8 bytes, and refuses
   controls and every character that is drawn as nothing (`unsafe_char`: Unicode's default ignorable ones, the tag characters among them, and the empty braille cell), naming the first code point, so a person who confirms a text
   has seen all of it; the marks U+FE00 to U+FE0F, which only choose the look of the character before them, are left out of a reply and not refused. Every canonical line begins
   with the one `MARK`, `[sot-page] `. `check_line` accepts exactly a canonical marked line, without rewriting it. The chat text grammar (`chat::{text_segments, escape_text, post_text_fits}`): a bare `<` opens a token (`Markup`) closed by the next `>` or the end of the text, so a token a byte cut split is still markup; everything else is `Text`; then, per segment and in one pass, exactly `&lt;`, `&gt;` and `&amp;` are decoded and no segment is empty. `escape_text` is its inverse, so an escaped string parses to `Text` only and its segments join back to the original plain text, and `post_text_fits` holds a post's escaped form to `MAX_TEXT` (8 KiB).

7. **A frame write to a connection ends in an error rather than parking.** `reply::write_frame_to` fails after 10 s plus 1 s
   per MiB of blob (`write_frame_within` takes the bound), so a peer that stops draining cannot hold its writer; an
   over-cap envelope still fails as `EnvelopeTooLarge`, never as a timeout, so a caller can tell a refused frame from a
   dead peer. Limits: the bound is per frame, and a frame cut by the timeout is moot (the caller drops the connection);
   `reply::reject` writes one error frame with no deadline, as do the lease's malformed-line refusals that call it, so a
   peer that never reads can fill its buffer; the bounded writer is the daemon's control loop and its handlers'.
8. **The byte pipe ends with either side.** `pipe::pipe_bidirectional` copies both ways between a connection's halves
   and an upstream, half-closes the other side as each copy ends, and returns when either direction closes; it decodes
   no byte and owns no state past its call (it takes the halves by value and drops them at its return). It is here, not
   in the server, so the services that hand a connection off (pages' `proxy.connect`, rows' `lane.connect`) and the
   server take it from the wire without naming each other. Limit: it has no bound of its own (an idle pipe stays open
   until a side closes).
9. **A link names its channel in the payload of its own ops, so no reader misroutes it.** The window's link family
   (`ops/link.rs`; topology's `link` runs it): `link.hello {link}` -> `{link, build}` or `{error, code, link}`
   (`link_mismatch`, `unreachable`); `link.open {ch}` -> `{ch, ok}` or `{ch, error, code}` (`unreachable`,
   `too_many_channels`); `link.data {ch}` with a blob of at most `CHUNK` (64 KiB); `link.credit {ch, bytes}`;
   `link.close {ch, reason}` (`eof`, `refused`, `reset`). `LINK` (1) is the link's own number, raised only when the
   family changes; `WINDOW` (256 KiB) is the credit a channel's direction is granted at open and `MAX_CHANNELS` (128)
   the channels a link holds, both read by both ends. Mechanism: new op names with their own payloads; the envelope and
   every existing payload are unchanged, so guarantee 3 needs no raise. What an old reader does: the only reader that
   can be sent a link frame without knowing the family is a `sotd stdio-bridge` built before the link, which hands
   `link.hello` to its daemon; the daemon refuses a first frame that is not a hello (`unauthenticated`, the server's
   guarantee 4) and closes, and the window opens no channel before `link.hello` is answered, so no channel byte reaches
   an old reader. Limits: the family's previous-shape test is its own (`ops/link_tests.rs`); `v` on a link frame is the
   protocol integer as on every frame, and no link reader checks it (the link number does).
10. **A lost bus is told by one status evt, `bus.lost`.** `BusLostEvt { bus, skipped }` (`ops/bus.rs`): `bus` is the
    op the lost events travel as, `skipped` the count the daemon's receiver reports (defaulted 0). Mechanism: one new
    op in `op_table!` and a payload that grows only by defaulted fields; the envelope and every existing payload are
    unchanged, so guarantee 3 needs no raise. What an older window does: it reads an evt of an op it does not know as
    the generic `IncomingEvt::Event`, whose handler logs the op at debug and does nothing, so it keeps working against a
    newer daemon (`reply_tests::an_unknown_evt_op_reaches_the_generic_event_path`). Limit: a status only, no replay.
    Test `ops/bus_tests.rs`: `bus_lost_keeps_its_shape_and_a_missing_count_reads_as_zero`.

11. **One shared chat record, with a validated timestamp.** `chat::ChatRecord` (`chat.rs`): `workspace` and `channel`
    (part of a message's identity), `ts` and `thread_ts`, `author {id, name}`, `origin` (`member`, `drawer`, `row`,
    `bot`), `text` (Slack's markup as sent, read through the chat text grammar of guarantee 6), `reply_count`, `files` (`{id, name, mime, bytes, thumbnail}`, no URL), and the defaulted
    `truncated`, `latest_reply`, `limited`, `omitted`, `files_omitted`, `edited` (Slack marked the message edited) and `names`, left out of the JSON when false, zero, absent or
    empty (`chat_tests::an_edited_flag_is_additive`: an older peer's record reads as not edited, and a record with a key this
    reader does not know is read, so an older window reads a newer daemon). `names` is the people and the channels the text mentions whose names the daemon looked up
    (`ChatName {id, name}`, the id of a `<@U…>` or `<@W…>` token or of a label-less `<#C…>` or `<#G…>` one; the two kinds of id never collide, so the one list holds both): at most `MAX_MENTIONS` (16), each id `is_id`, each name at most 160 bytes, all refused past
    their bounds on decode (`chat_tests::a_records_names_are_bounded_at_decode`); a mention with no entry shows its label or id (a channel `#` and its label or id). `Ts` is the decimal string `<seconds>.<exactly six digits>`, never a float: `Ts::parse` and deserializing
    refuse any other number of fraction digits, because Slack answers such a bound with an empty page and no error.
    Mechanism: a new type and no new op, so every existing payload and `PROTOCOL_VERSION` (4) are unchanged. Bounds, enforced on decode since the chat family (guarantee 12): ids 64 bytes, text 8 KiB, author name 160, file name 256,
    MIME 128, eight files. `sot-chat` uses these constants. Limit: the 32 KiB total (`MAX_RECORD_BYTES`) is not checked on decode (the per-field
    bounds alone allow about 72 KiB, `names` not counted); `sot-chat`'s normalization holds it, and a test pins that a page of 21 records of
    32 KiB and a cursor fit the envelope. What a cut field means (`truncated`) is `sot-chat`'s normalization; a record's unknown field is ignored (growth).
    Tests `chat_tests.rs`: `a_timestamp_has_exactly_six_fraction_digits`,
    `a_bad_timestamp_in_json_is_refused`, `the_record_wire_shape_is_stable`,
    `a_record_round_trips_and_an_older_shape_without_the_optional_fields_parses`, `a_record_is_bounded_at_decode`, `a_records_names_are_bounded_at_decode`.
    `ChatRecord::fixture` (under `cfg(test)` or the dev-only `test-support` feature, held out of shipped binaries by
    `scripts/tests/release-features-check.sh`) is the one record every crate's tests start from, so a field is added to a
    test record once; the production literals (the window's tombstone, `identity_only`) stay literal, so a new field is a
    compile error there.

12. **Every chat payload is typed and bounded at decode, and every chat op is in the one table.** `ops/chat.rs`: requests
    `chat.resolve {row}`, `chat.watch {target}`, `chat.unwatch {target}`, `chat.history {target, thread?, after?, upper?, limit,
    cursor?}`, `chat.post {target, thread?, kind, name, text}` (`text` is plain text, what the person typed; chat's door escapes it, built, and makes each `@` name it can resolve a mention (chat guarantee 35); a `posted` reply may carry `unlinked`, the `@` names left as text, each `ChatUnlinked {name, why}` (`why` a `ChatUnlinkedWhy`: `no_member`, `several_members`, `members_unread`, `too_many_members`, `channel_wide`, `too_long`, `more` (the last entry when more were left than a reply names; its `name` empty), and `other` for a reason added later, each with its one text, `ChatUnlinkedWhy::text`), and, on a `several_members` entry, `candidates`, the names Slack shows for the members it could be, at most `MAX_CANDIDATES` (4) and an empty last name for more; and `mentioned`, the members the post mentions (each entry `"display" ("real") @handle`, the real name only when it differs, at most 159 bytes; a `ChatUnlinked` name is `"@name"`: chat guarantee 35, where a double quote is always structure; `told_words`, beside the types, is the report's one form, `; mentioned <n>: <entries>; not linked: ...`, which the window prints and `sot-fe` copies: tests `the_report_counts_the_people_before_each_list` and `sot_fe_and_the_wire_print_the_same_report`, the latter over `ops/told_words_cases.tsv`, the reply and line pairs `agents/tests/test-sot-fe-chat.sh` asserts `sot-fe`'s output on too), in the text's order, at most `MAX_MENTIONS` with an empty last name for more; all read leniently because they are cosmetic: an entry that is no object or does not decode, a name that is no string or is past 160 bytes, an entry past its bound and a field that is no list are dropped and the reply is still `posted` (`lenient_unlinked`, `lenient_names`; a made post is never read as not made; test `a_posted_reply_names_whom_it_mentioned_and_whom_a_name_could_be`), each absent when empty, so an older window skips it and a newer window reads an older daemon's reply as none; the same field on `chat.post_file`'s `posted`; no protocol number changes (test `a_posted_reply_names_the_names_left_as_text_and_stays_additive`); empty text is refused there, unsent, with any other input the post cannot carry. A window must post only to a hub whose hello says `HelloRes.posts_plain_text` (the window's check is built: fe-net writes no post on a connection whose hello did not say it and answers `ChatEvt::PostNotSent`, `net/CLAUDE.md`; a window posts through `chat.send`, `ui/CLAUDE.md`), the same kind of flag as guarantee 13's `takes_drawing`: true from a daemon whose door escapes, defaulted and left out when false, so an older hub, which sends the text as given, reads as false; test `a_hello_reply_says_whether_the_daemon_posts_plain_text_and_stays_additive`). `HelloRes.posts_as_person` says the daemon posts a person's `chat.post` under the person's own Slack user token (chat guarantee 12), defaulted and left out when false, so an older hub, which posts it as the app, reads as false and the window's hint says which, and the window asks for a chat name only of such a daemon, which posts under it; test `a_hello_reply_says_whether_the_daemon_posts_as_the_person_and_stays_additive`), each with a reply, and the events `chat.changed` (puts and deletes in
    a watched channel) and `chat.status` (`service`, `gap`, and the channels that need a new snapshot), and the setup family a window sends to
    set the chat up (below). `target` is
    `{row, workspace, channel}`: the canonical row and the expected pair, rechecked by the daemon (resolve alone names the row
    only). A `mapped` resolve reply may carry `name`, the channel's name (public or private, as the channel is mapped; from the daemon's cache, whose names are already cleaned and at most 160 bytes), absent when the daemon does not know it and from a daemon before it (a reader then shows the id); a reader before it ignores the field, and this reader takes a `name` that is empty, over 160 bytes or not a string as no name with the reply still `mapped`, since a cosmetic field is never a reason to refuse the mapping; a `mapped` reply also carries `workspace_tag`, the workspace's short name (the first label of an `auth.test` address whose host is directly under `slack.com`, the label letters, digits and hyphen only and within the name's bound; else the workspace's name; sent whenever the daemon has kept one, which it keeps beside the name past its service's end, so also while the service stops or starts; the name is still sent only while the hub serves several, for older windows, read as `name` is, absent from an older daemon, whose window then shows the older title; no protocol number moves, the field being optional and ignored by an older reader), and `workspace_name`, the mapping's workspace's name, only while the daemon admits more than one workspace (from its cache of the names Slack gave; read as `name` is, and absent from a daemon before it; a reader before it ignores it; on the struct variant `Mapped` and never on `Unmapped`; the daemon's side is pinned by `rust/backend/src/server/chat_setup_tests.rs`: `a_resolve_says_the_short_name_always_and_the_name_only_while_the_hub_serves_two`, each row's own workspace's name and none for a workspace admitted without one) (tests `chat_tests.rs`: `every_request_reply_and_event_keeps_its_shape`, `an_older_reader_decodes_the_named_reply_and_this_one_the_unnamed`, `the_setup_family_carries_its_workspace_and_an_older_shape_still_decodes`, `a_name_that_is_too_long_or_not_a_string_reads_as_no_name`). A refusal is the standard error payload whose `code` is a `ChatCode` (`unavailable`, `unmapped`, `stale_row`,
    `stale_mapping`, `bad_request`, `too_many_watches`, `limited`, `busy`, `failed`, and the setup family's `bot_token_refused`, `app_token_refused`, `other_workspace` (an older daemon's, which serves one workspace),
    `too_many_workspaces`, `no_such_channel`, `not_in_channel`, `channel_taken`, `not_saved`, `other_app`, `mixed_apps`, and the file pair's `not_a_file`, `too_large`, `not_an_image`, and the row pair's `already_paired` and `several_channels`; a later code reads as `other`; `ChatCode::text` is the one fixed text of a code, the refusal's `error` and what a window shows for it, except `unavailable`, which a window words itself: not the hub, or the hub's service not running), never
    Slack's or a library's text; a post's reply is `posted`, `refused`, `limited` or `unknown`. Bounds a decoder enforces:
    a channel id is 1 to 64 of letters, digits, `_`, `-`; a row 256 bytes, a workspace 64; a post's text 8 KiB and name 160; a
    cursor 1 KiB; `limit` 1 to 20; a page or a `chat.changed` list at most 21 and a status 32 channels (a list stops at its
    first excess item); `upper` is `before` or `until`, never both; every timestamp is a `Ts`. Every payload, a request
    included, ignores an unknown field, so guarantee 3's growth by defaulted fields holds both ways. Every enum a window reads
    reads a member added later safely: a `ChatCode` as `other`, a `service` as `other` (not running; resync every watch), a
    watch `state` as `other` (a snapshot is owed), a resolve `state` as `invalid`, a record's `origin` as `other` (never the
    app's own post, and one record never spoils its page), a post `outcome` as `unknown` (the post may exist; never resent).
    **The setup family** (so a person sets the chat up from the window): `chat.connect {bot_token, user_token?, app_token, replace_app?}` (the user token `xoxp-` is what a person's post goes out under; it is defaulted and left out when `None`, so an older window's two-token connect decodes, and the daemon refuses it `bad_request`; `replace_app` is the person's word to replace the Slack app the tokens' workspace runs with now, defaulted and left out when false, so an older window's connect is asked about and an older daemon, which ignores the field, replaces as it always did) answers
    `{workspace, name?}` (`name`: the workspace's as Slack gave it, read as the resolve's `name` is, so a bad one is none and
    an older daemon's reply has none; an unknown field is ignored), or is refused `mixed_apps` (the app-level token is another Slack app's than the
    bot token's, whatever `replace_app` says, and nothing was saved; chat guarantee 34; no body; its text is what a window
    shows: which code is the odd one, and that all three codes must come from one Slack app), or is refused `other_app` (CHAT-CONNECT-MAKES-A-NEW-APP:
    the tokens are another Slack app's than the one their workspace runs or starts with now, or Slack did not tell whose
    they are or which app runs, and nothing was saved; chat guarantee 31), a refusal whose body beside `error` and `code` is `ChatOtherApp {workspace?,
    name?, app_id?, app_name?, new_app_known?, new_app_name?}`: the workspace and its name, the app connected now (its id
    and the name Slack gives its bot, both absent while the daemon does not know that app), whether the daemon told the
    tokens' app to be another than the one that runs (`new_app_known`, left out when false: one of the two was not told),
    and the name Slack gives that app's bot, each read as `chat.workspaces`' fields are (the flag true only
    for `true`), a bad one none and a bare refusal the weaker claim, nothing told. `other_app`'s text is the plain fact; no
    window shows it. Limit: an older window reads either code as `other`, which its connect takes for the unknown outcome: it
    closes the step and shows its own words, that Slack may be connected because the computer did not answer before the
    connection ended, which are not true here (the computer answered, and nothing was connected); it then resolves the row
    again, which still finds the app connected now. It cannot replace the app, nor connect that app's own new tokens while
    Slack does not tell their app; its person keeps the app connected now by pasting that app's tokens, which are asked
    about only then, and needs a newer window to replace it (tests
    `a_connect_that_would_replace_the_connected_app_asks_first_and_older_shapes_still_decode`,
    `every_request_reply_and_event_keeps_its_shape`, `every_code_has_its_one_text`). `chat.channels {workspace?, by?}` answers `{channels: [{id, name, private, member, taken?}], more, workspace?}` (`by` is `{row, name}`, a session's asker as `chat.row_pair`'s; `workspace` and `taken` are a session's reply alone, each absent otherwise and when false), `chat.pair {row,
    workspace?, channel?}` answers `{}` (an absent or null `channel` unpairs the row's folder), and `chat.workspaces {}` (a
    read, any connection's) answers `{default, workspaces: [{id, name?, running, app_name?, app_id?, unread?}]}`, the
    last three only while the workspace runs, of the Slack app it is connected to, each absent while not known and from an
    older daemon, and ignored by a reader before them: `app_name`, the name Slack gives that app's bot (read as `name` is),
    `app_id`, the app's id (read as an id, one that is not being none), so a window names the app to keep and opens its
    page, and `unread`, the workspace's mapped channels that app cannot read once the daemon knows (each `{id, name?}`,
    `name` read as the resolve's is; a list is known, `[]` saying the app reads them all; absent, null or not a list is not
    known; a reader keeps the first `MAX_WATCHED` entries it can read and never refuses the entry for the rest:
    `every_request_reply_and_event_keeps_its_shape`). A request's `workspace` is an id
    within 64 bytes when present, defaulted and left out when `None` (absent: `chat.toml`'s workspace, so an older window's
    request means what it always did, and an older daemon ignores the field); `workspaces` holds at most `MAX_WORKSPACES`
    entries, and a reader keeps the first `MAX_WORKSPACES` it can read and skips the rest and any entry it cannot read, never
    refusing the reply, and reads a `name` and an `app_name` as the resolve's `name` is read (tests `chat_tests.rs`:
    `the_setup_family_carries_its_workspace_and_an_older_shape_still_decodes`,
    `a_workspace_list_past_its_bound_or_with_a_bad_entry_still_decodes`, and `every_request_reply_and_event_keeps_its_shape` for
    `app_name`, `app_id` and `unread`). No hello flag: a newer window learns a daemon
    serves several workspaces from `chat.workspaces` answering, and an older daemon answers it as an unknown op. A token field is a `ChatToken`: serialized as its
    string, at most `MAX_TOKEN` (512) bytes, its `Debug` the text `<redacted>`, no `Display` (its bytes are read by `expose`, in
    the one place that sends or checks them), so a derived `Debug` of a request that holds one prints no byte of it; a decode
    refusal names no byte either. A channel list holds at most `MAX_LISTED` (1,000) entries, a name 160 bytes, a channel an id
    (`is_id`); `more` says the list was cut there. `MAX_WORKSPACES` (8) is the most Slack workspaces a hub serves, wire's
    one copy, which `sot-chat` holds its secrets load and a connect to and `chat.workspaces`' reader holds its list to. The decoder bounds the entries and the name, not the escaped size: a full
    list fits one frame because the daemon's names carry no control character (a quote or backslash doubles, a control
    character would be six bytes). `ChatResolveRes::Unconfigured {reason, workspace?}` is the hub's chat off for a reason a connect fixes (`workspace`: a
    mapped row's, the one whose connection failed; absent for a row with no mapping and from an older daemon, and one that is
    no id reads as none rather than refusing the reply)
    (`not_connected`, `tokens_refused` (also a token Slack refused while the chat ran), `start_failed`, `wrong_app` (the app-level token is another Slack app's than the bot's, so the chat ended; pinned by `the_wrong_app_reason_is_pinned_on_the_wire`); a later reason reads as `other`, as `wrong_app` does to a window that predates it (rc.11's `ChatUnconfigured` has the same `other` arm); a hub that holds no user token says nothing here: `chat.resolve` answers a row as it always did, since a row's reply needs only the bot token, and a person's post refused `no_user_token` is what brings the window's Connect step); an older window reads the state as
    `invalid`, which it shows as its no-configuration words. `chat::slack_app_manifest(name)` is the Slack app's manifest as
    JSON (the app and bot named `name`, which `chat::slack_app_name(login)` makes `Ship of Tools (<login>)`, the login cut
    so the whole is at most `MAX_APP_NAME` (35) characters, Slack's limit, or `Ship of Tools` for a blank login: each
    person makes their own app, since people sharing one app's tokens each miss messages; the bot scopes `channels:history`, `channels:read`, `channels:join`,
    `groups:history`, `groups:read`, `users:read`, `chat:write`, `chat:write.customize`, `files:read` and `files:write`, and the user scopes `chat:write`, `files:write`, `channels:read`, `groups:read`, `channels:history` and `groups:history` (the installer's own token posts and shares files as them; the two read scopes let the hub ask for the person's read marker of a channel, which clears its count of new posts, and the two history scopes for that of a thread, which clears its new replies, and a login without them goes on posting; an administrator who approves apps sees them; `chat_tests::the_manuals_manifest_is_the_apps` holds the manual's copy of the manifest to this one);
    the events `message.channels` and `message.groups`; Socket Mode on, token rotation and org deploy off), and
    `chat::slack_app_url(name)` is `https://api.slack.com/apps?new_app=1&manifest_json=` followed by that manifest with every
    byte outside the unreserved set percent-encoded; it holds no secret. Mechanism: three new ops, one new resolve state
    and eleven new codes (six, then `user_token_refused`, the connect's refusal of the user token; `no_user_token`, a person's post refused because the hub holds no token that posts as them; and `not_a_member`, the person is not in the channel; then `other_app`, with the defaulted `replace_app` and the refusal's defaulted body, and `mixed_apps`), each text is fixed (`every_code_has_its_one_text`), all read safely by an older reader, so `PROTOCOL_VERSION` stays 4; an older daemon answers the three
    ops as unknown ops (fe-net reads that as `Unsupported`). Limits: the daemon serves all three (chat's guarantees 30 and 31);
    the window's Connect step sends `chat.connect` (fe-ui's Chat owner). Tests `ops/chat_tests.rs`: `a_connect_request_formats_no_token_byte`, `a_pair_with_no_channel_key_unpairs`,
    `an_older_reader_reads_unconfigured_as_invalid`, `a_connect_carries_a_user_token_an_older_payload_lacks`, `a_full_channel_list_fits_the_envelope`,
    `the_setup_payloads_stop_at_their_bounds`, and the extended `every_request_reply_and_event_keeps_its_shape`,
    `the_chat_ops_are_declared_in_the_one_table`, `every_code_has_its_one_text`; `chat_tests.rs`:
    `the_manifest_has_socket_mode_on_rotation_off_and_its_url_decodes_to_it`, `the_apps_name_carries_the_login_cut_to_slacks_limit`.
    A request's `kind` is the other direction: an older daemon refuses a kind it does not know, with a `bad_request` code.
    A `limited` wait is clamped to an hour (`MAX_RETRY_SECS`). A `chat.post` reply with no `error` field that does not decode
    as `ChatPostRes` is read as `unknown`, never resent (an `error` reply is a refusal only with a refusal `ChatCode`, or as an older daemon's exact unknown-op answer, which fe-net reads as `Unsupported`; any other `error` reply, with another code or none, such as `handler_error` from a panic after the send began, is `unknown`, never refused and never resent):
    wire cannot hold that rule (a decode failure is the reader's), so it is fe-net's (`ops::chat::on_chat_post`, test `a_post_answered_by_a_handler_error_is_unknown_never_refused`). `ChatRefusal.code` is absent in an older daemon's unknown-op refusal (`{error}` alone). Every chat op name (the setup family's, the file pair's, the delete's and the row pair's included) is in `op_table!`, so `op::ALL` and the
    admission fixture (refused `unauthenticated` and closed before hello) cover them. `bus.lost` stays the event bus's loss;
    `chat.status` is the service's and a watch's, not a second one. Mechanism: new ops and payloads only, so `PROTOCOL_VERSION`
    stays 4; an older daemon answers a chat op as any unknown op. Limits: the daemon serves all five requests (`chat/ops.rs`) and both events (`chat/watch.rs`); a `chat.watch` reply says `complete` when the owner already holds the channel's snapshot and `pending` otherwise, never `needed`, and is the refusal `not_in_channel` while the channel's last snapshot was refused because the app is not in it (a channel that owes a snapshot is told by a `chat.status` entry, to which the window answers with `chat.watch`), and a window never resyncs on a reply; a duplicate JSON key in a frame's payload is not refused (the codec reads a
    `Value`, where the last wins); `chat.status` names the channels that need a snapshot, and nothing says a watch became
    complete: a window reads content by `chat.history` and `chat.changed`, so `complete` matters only to a second watch's reply; the watch count `MAX_WATCHED` is also `sot-chat`'s `watch::MAX_CHANNELS`, held equal by a test;
    a cursor is bounded here and bound to its query by `sot-chat`.
    **The file pair** (figures in the chat; the plan is `docs/history/chat-figures-plan.md`): `chat.post_file {target, thread?, kind, name, node_id, comment?}` shares one file of the row's project into the channel and answers `ChatPostFileRes`: `posted {file, ts?}` (`file` an id, `ts` when Slack's answer carried the share's), `refused {code}`, `limited {retry_after_secs, assumed}` (clamped to an hour as a post's), or `unknown`, which is also any outcome added later: the share may exist, so it is never resent. `node_id` is the file's `files:<rel>` id, at most `MAX_NODE_ID` (4096) bytes, composed by the daemon beneath the row's root; a request carries no file bytes. `comment` is at most `MAX_TEXT` (8 KiB), `name` 160 bytes, `kind` and `thread` as a post's. `chat.file {target, file, variant}` asks for one picture shared in the target's channel (`file` an `is_id`; `variant` `thumb` or `original`, a variant of a later reader refused at decode) and answers `ChatFileRes {mime, blob}`: the bytes are the frame's trailing blob, `blob.len` at most `MAX_CHAT_FILE` (16 MiB) and `mime` at most 128 bytes. `MAX_CHAT_FILE` and `MAX_THUMB` (256 KiB, the most a `thumb` reply carries) are defined once, in `ops/chat.rs` (`sot-chat` re-exports `MAX_CHAT_FILE`). Both are new ops with new payloads, so `PROTOCOL_VERSION` stays 4, and neither is a field on `chat.post`, because an older daemon ignores a field it does not know and would post the comment alone; it refuses an unknown op whole, which fe-net reads as `Unsupported`. Limits: the decoder bounds the declared blob length, but the codec has read the blob before the typed decode (guarantee 2), so a reader checks `len` against its own request's variant (`MAX_THUMB` for a thumbnail) before it trusts the bytes, and the decode refusal does not save the read; the daemon serves `chat.post_file` (chat contract, guarantee 21) and a row's `sot-fe chat post --file` sends it; the daemon serves `chat.file` (`rust/backend/src/chat/ops.rs`, its bytes the reply's blob) and fe-net sends it and checks the blob against the variant (`OutgoingReq::ChatFile`); the window's pictures owner sends `chat.file` for thumbnails, and nothing draws or opens one yet; the window sends `chat.post_file` of kind `person` for the file its preview shows (`OutgoingReq::ChatPostFile`, not replayable). `PICTURE_MIMES` (`chat.rs`, beside `ChatFile`, with `ChatFile::is_picture`) is the one list of the four picture types: what `chat.file` reads (`sot-chat`'s check of `files.info` and of the answer's `Content-Type`) and what the window places and decodes (test `a_picture_is_one_of_the_four_types_exactly`). Tests `ops/chat_tests.rs`: `the_file_pair_keeps_its_shape_and_its_bounds`, `a_file_outcome_or_code_added_later_reads_as_the_safe_one`, and the extended `the_chat_ops_are_declared_in_the_one_table`, `every_code_has_its_one_text`.
    **The delete** (a session removes a post its project's Slack app made, with the files the app posted with it): `chat.delete_post {target, name, ts, thread?}` (`name` the row's bound handle as a row's post's, at most 160 bytes; `ts` and `thread` wire's `Ts`, so a form that is not `<seconds>.<six digits>` does not decode; `thread` the time of the thread's first message, which a reply is read in, defaulted and left out when none; no `kind`, no file and no channel but the target's, which the daemon rechecks against the row's mapping) answers `ChatDeleteRes`: `deleted {files?}` (the message is gone), `gone {files?}` (Slack lists no such message; a reply asked for with no `thread` is not looked for and reads `gone`), `refused {code, files?}` (`not_own_message`, whose words say the message is not the app's or Slack would not let the app delete it; `unclear_file`, a file of the post could not be checked as the app's own and shared in that post alone, so nothing was deleted; the rest as a post's), `limited {retry_after_secs, assumed, files?}` (clamped to an hour as a post's), or `unknown`, which is also any outcome added later: an answer was lost and the post may be partly deleted, so a reader asks again, which finishes it or says it is gone. `files` is `ChatPostFiles {deleted, kept}` (the post's files deleted now, whichever ask deleted them, and `kept` as `{file, why}` with `why` `not_the_apps` or `shared_elsewhere`, one added later reading `other`; at most `MAX_FILES` (8) of each, ids that are `is_id`, refused past either at decode; left out when both are empty, so `{"outcome":"deleted"}` is a deleted post with no files). A file the delete had not reached is in neither list. Every field is added to a type or is new, so `PROTOCOL_VERSION` stays 4. There is no op that deletes a message alone: `chat.delete {target, name, ts}`, which did, was in release candidates only and is no longer declared or served, so a published release has no reader of it. A verb newer than its daemon sends `chat.delete_post`, and an older daemon answers it as an unknown op, a refusal with no code, which `sot-fe chat delete` says in words and deletes nothing (the op kept with a new field would have been answered by those daemons, which ignore the field, with a delete of the message alone, orphaning the file); an older verb sent to this daemon is told `chat.delete` is an unknown op and deletes nothing. Whether the message is the app's is the daemon's read of it (chat guarantee 36). The window sends neither: the daemon refuses a window's connection `bad_request`. Tests `ops/chat_tests.rs`: `the_delete_post_pair_keeps_its_shape_and_its_bounds`, and the extended `the_chat_ops_are_declared_in_the_one_table`, `every_code_has_its_one_text`.
    **The row pair** (a session pairs the folder of a row with a channel, or unpairs it): `chat.row_pair {by: {row, name}, row, workspace?, channel}` (`by` the asking session's row, at most 256 bytes, and its handle, 1 to 160 bytes, checked by the daemon as a row's post's name is; `row` the folder's row, an id or a slug, at most 256 bytes; `workspace` an id when given; `channel` a required key, `null` to unpair and otherwise a channel's id or name of 1 to 160 bytes with no control character, so a request that lost the key is refused at decode and never read as an unpairing, which an older daemon that drops a field it does not know would otherwise do) answers `ChatRowPairRes {outcome, folder, pairing?}`: `outcome` `paired`, `unpaired`, `unchanged`, or `other` for one added later; `folder` the hub's canonical spelling of the project's folder (at most `MAX_NODE_ID`; for the asking session alone, never for a log); `pairing` the folder's `ChatPairing {workspace, workspace_tag?, channel, name?, delivers}` now (`paired`, `unchanged`) or the one removed (`unpaired`), absent for an `unchanged` unpairing of a folder with no channel and read as none when absent (the names read as a resolve's are, `delivers` omitted when false). A new op with new payloads, so `PROTOCOL_VERSION` stays 4: an older daemon answers `unknown op: chat.row_pair`, a refusal with no code, which `sot-fe chat pair` and `sot-fe chat unpair` say as `refused unsupported ...`; an older `sot-fe` has no such verb; an older window never sends it, and the daemon does not read the connection's role. The daemon serves a non-null `channel` given as a Slack id (`C` or `G` then capitals and digits) or as a name, which it looks up in the workspace's channel list. Two refusals have a body, each a new code (`other` to a reader before it): `already_paired` carries the folder's `ChatPairing` beside `error` and `code` (the project already has a channel; a session unpairs it first; from a hand edit not yet loaded it may carry only the workspace and channel), and `several_channels` the channels with the name, `ChatSeveralChannels {channels}`, at most `MAX_SEVERAL` (4) ids (the decoder refuses a fifth). The other codes are the existing ones. Any refusal of a pairing that comes after the Slack app is in the channel also carries `joined: true`, a field a reader may ignore. Tests `ops/chat_tests.rs`: `a_row_pairing_names_who_asks_and_never_reads_a_lost_channel_as_an_unpairing`, `a_row_pairings_refusal_bodies_keep_their_shape_and_an_older_reader_reads_the_codes_as_other`, and the extended `every_code_has_its_one_text`, `the_chat_ops_are_declared_in_the_one_table`.
    **The read** (a session reads its channel back): `chat.read`, in the one table. `ChatReadReq {target, name, thread?, before?}` (`name` the row's bound handle, 1 to 160 bytes, so an empty one never decodes; `thread` and `before` wire's `Ts`, defaulted and left out when none) and `ChatReadRes {lines, more?, limited}` (`lines` at most `MAX_CHAT_READ` + 1 (51) entries, one for each message and the thread's first message above them, each at most `MAX_READ_LINE` (4096) bytes, refused past either bound at decode; `more` the oldest message the read held, when older ones exist; `limited` left out when false). `MAX_CHAT_READ` (50) is the messages one read asks Slack for. A new op with new payloads and no new code, so `PROTOCOL_VERSION` stays 4: an older daemon answers it as an unknown op, a refusal with no code, which `sot-fe chat read` says in words, and no window sends or reads it, so an older window is unaffected. An unknown field is ignored, and the worst reply fits the envelope. The daemon admits it as a delete (chat guarantee 37). Test `ops/chat_tests.rs`: `the_read_pair_keeps_its_shape_and_its_bounds`.
    **The counts** (a window learns of new posts in the chat's channels): `chat.counts` is a server push, in the one table, and `chat.seen {target, thread?, ts}` (the window's record that a drawer showed the person the channel's newest post, or a thread's; reply `ChatSeenRes {}`) its one request. `ChatCounts {channels}` holds at most `MAX_COUNTED` (64) `ChatCount {workspace, channel, posts, mentions, replies?, reply_mentions?, first?, threads?, more?, rows, marks}`, each the latest state of one channel with new posts: `posts` at most `MAX_COUNT_POSTS` (100), `mentions` at most `posts`, both of the channel's top level; `replies` and `reply_mentions`, bounded alike and left out when 0, of the threads the person posted or was mentioned in, told apart because showing the channel's newest post reads no thread, and so that a window of the last release, which has no way to clear a reply, ignores them; `first`, left out when none, the time of the oldest of `posts`, and `threads`, left out when empty, at most `MAX_COUNT_THREADS` (64, as many as the hub keeps for a channel) `ChatThreadCount {thread, first, replies, mentions?}`, the threads the new replies are in by their first message's time, each with its oldest new reply's time and its counts, bounded as the channel's are (additive: an older window ignores both, and from an older daemon they read as none, so a window marks nothing); `more` left out when false, `rows` the hub's sessions whose project is the channel, at most `MAX_COUNT_ROWS` (16) of at most 256 bytes, and `marks` where the hub's read mark comes from (`unknown`, `slack`, `no_scope`, `no_thread_scope`, `no_marker`; `no_thread_scope` says that Slack refused the marker of a thread and not the channel's; a word added later reads as `other`, no better than the window's own record, and a missing one as `unknown`). A count past any bound, and an event past 64, is refused at decode; the worst event is 990,030 of the 1,048,576 bytes an envelope holds, so a field added to a thread's entry needs a smaller bound on the threads. A daemon writes the event only to a connection whose hello request says `HelloReq::reads_chat_counts` (additive, defaulted false and left out when false, as `reads_terminal_color` is), and a window sends `chat.seen` only on a connection that has been sent one, so the last release's window is sent nothing and an older daemon, which ignores the flag, sends nothing. The daemon sends the event and serves the request (chat's guarantee 38); the window reads the event and sends the request (fe-net's contract). New ops and a defaulted field, so `PROTOCOL_VERSION` stays 4. Tests `ops/chat_tests.rs`: `the_counts_stop_at_their_bounds`, `a_marks_state_added_later_reads_as_other`, and the two shape tests below with the counts' payloads in them; `ops/session_tests.rs`: `a_hello_request_says_it_reads_chat_counts_and_stays_additive`.
    Tests `ops/chat_tests.rs`: `every_code_has_its_one_text`, `the_chat_ops_are_declared_in_the_one_table`, `every_request_reply_and_event_keeps_its_shape`,
    `a_page_carries_records_that_round_trip`, `a_code_added_later_reads_as_other`,
    `an_older_daemons_unknown_op_refusal_reads_as_a_refusal_with_no_code`, `a_phase_or_outcome_added_later_reads_as_the_safe_one`,
    `a_wait_is_clamped_to_an_hour`, `a_state_added_later_reads_as_a_safe_one`, `a_record_with_an_origin_added_later_does_not_spoil_its_page`, `a_legal_page_fits_the_envelope`,
    `a_number_where_a_string_belongs_is_refused`, `a_timestamp_with_the_wrong_digits_is_refused_in_a_request`,
    `both_upper_bounds_cannot_be_asked_for`, `a_limit_is_one_to_twenty`, `a_cursor_a_text_and_a_name_stop_at_their_bounds`,
    `a_target_names_a_real_channel_and_bounded_ids`, `a_list_of_records_stops_at_a_page_and_an_event_at_its_bounds`, `the_read_pair_keeps_its_shape_and_its_bounds`.

13. **`selection.set` is one op in the table, its request bounded at decode, its digest defined once.** `ops/selection.rs`:
    `SelectionSetReq { workspace_id, selection, drawing, words }` -> `SelectionSetRes { state }` (`shared`, `held`; a later state reads as
    `other`, not shared), with `selection` a `SelectedText { node_id, start, end, len, digest }` or `null` to clear; the field
    is required, so a request that lost it is refused, never read as a clear. `TextPos { line, byte }` is a position in the shown file's text: a
    line and a UTF-8 byte offset, `end` exclusive. `whole_lines` is the one definition of a whole-line range, the form a
    rendered markdown preview shares (the window's source-line map calls it); in a file holding a lone CR, a range
    `whole_lines` can name answers `Some` and the daemon refuses it as `not_file_text`, while one the window's map
    numbers past the file's lines answers `None` and the share is cleared with no status line. `Some` is not an acceptance: the daemon still
    refuses a CR not before an LF, U+0085, U+2028 and U+2029 before the end, and reports a range ending on an empty line as
    `last - 1`. The text never travels. `selection_digest` (`sot_protocol::selection_digest`) is
    FNV-1a 64 over the UTF-8 bytes, lines joined by LF, the one definition the window and the daemon both call. The six
    refusal codes are the `selection_code` constants (`unknown_workspace`, `bad_node_id`, `not_file_text`, `no_agent`,
    `not_a_window`, `publish_failed`). Bounds a decoder enforces, `SelectedText` through `try_from` so no call shape skips
    them: `workspace_id` 256 bytes, `node_id` 4096, `start` before `end` by (line, byte), `len` 1 to 2 MiB
    (`MAX_SELECTION_LEN`), numbers typed (a string, a negative or a fractional number is refused). An unknown field is ignored
    (growth, as the chat family). Mechanism: one new op and new payloads, so `PROTOCOL_VERSION` stays 4; an older daemon
    answers it as any unknown op. Limits: a daemon built before the `drawing` field (one that has `selection.set`) ignores
    `drawing`, so it reads a drawing with `selection: null` as a clear and answers `shared`; the window must not send a
    drawing to a daemon that cannot take one. A daemon says it can in its hello reply: `HelloRes.takes_drawing`, defaulted and
    left out when false, so an older daemon reads as false (not the version string, guarantee 5; test
    `a_hello_reply_says_whether_the_daemon_takes_a_drawing_and_stays_additive`). The daemon's handler (`agents/selection.rs`) serves the op; a duplicate JSON
    key is not refused (the codec reads a `Value`, the last wins). The `drawing` field is defaulted (absent reads as none and
    is not written when none; a request without it decodes as before): a `Drawing { base, strokes }`, `base` `"canvas"` or
    `{"figure": {"node_id"}}` (4096 bytes), with `page`, a 1-based `u32`, beside the node id when the drawing is on a page of
    a paged node (a PDF); `page` is defaulted and not written when none, so an image's base and its digest are as before the
    field (the test pins the bytes), and a daemon built before it ignores it, reads the node alone and refuses it as no image, which withdraws the
    row's selection (the test reads the new JSON with a copy of that daemon's type; test
    `a_figure_base_may_name_a_page_and_stays_additive`). `takes_drawing` does not say a daemon draws pages, so the hello
    has a word of its own: `HelloRes.draws_pages`, defaulted and left out when false as `takes_drawing` is, and the window
    sends a page's base only to a daemon that said it (fe-net's contract; test
    `a_hello_reply_says_whether_the_daemon_draws_pages_and_stays_additive`, where the last release's whole reply reads as
    drawing none). Page 0 decodes; the daemon refuses it (files' contract). Each point `[x, y]` as `u16` fractions of the base's width and height
    (`/ 65535`). Decode refuses a request that sets more than one of a selection, a drawing and words, a drawing with no
    stroke, an empty stroke, or more than
    `MAX_INK_POINTS` (16384) points in all; each stroke has a point, so that one bound also bounds the strokes, and the
    largest drawing is far under the envelope. Two more refusal codes, `not_an_image` and `too_large`, are fixed for the daemon's use.
    The `words` field, defaulted and not written when none as `drawing` is, shares a PDF page's selected words:
    `SelectedWords { node_id, page, first, last, len, digest }`, the words `first..=last` by their place in the page's
    document (guarantee 17), `len` and `digest` of their text as `PageWords::text` gives it; the text never travels.
    Decode refuses a page 0, a `first` after `last`, a `len` outside 1 to 2 MiB (the one bound a text selection's `len`
    keeps, `bounded_len`) and a `node_id` over 4096 bytes. A daemon built before the field reads such a request as a
    clear and answers `shared`, so the hello has `HelloRes.takes_page_words`, defaulted and left out when false, and the
    window sends words only to a daemon that said it (fe-net's contract; test
    `ops/session_tests.rs::a_hello_says_it_takes_page_words_and_stays_additive`, where the last release's whole reply
    reads as taking none). Tests `ops/selection_tests.rs`:
    `selection_set_round_trips_and_the_digest_is_fnv1a_64`, `a_missing_selection_is_refused_not_read_as_a_clear`,
    `a_drawing_rides_selection_set_within_its_bounds`, `ids_are_bounded_at_decode`, `a_range_starts_before_it_ends`, `len_is_one_to_two_mib`,
    `whole_lines_names_a_files_lines_as_the_daemon_reads_them`,
    `a_wrong_type_is_refused_and_an_added_field_is_ignored`, `the_refusal_codes_are_fixed`, `a_request_shares_one_thing`,
    `a_words_selection_is_bounded_at_decode_and_stays_additive`.

14. **A drawing has one raster.** `ink.rs`: `raster_dims` keeps the base's aspect with the long side at most 2000
    (`INK_RASTER_MAX`); `ink_radius` is `max(3, long side / 300) / 2` raster pixels; `paint_segment` gives each pixel the
    larger of what it holds and `r + 0.5` minus its center's distance to the segment, clamped to 0..1, as 0..255, visiting
    per row only the pixels within reach of the segment, so its cost follows the segment's own area (pinned by pixels
    visited, not time); `segments` yields every consecutive pair of every stroke, a one-point stroke as a dot, and `mask`
    paints them. Taking the maximum makes painting
    order-free, so the window painting segment by segment and the daemon painting the whole drawing get the same bytes within one release (a window and a daemon of different releases may draw the ink at different widths; the wire carries points only).
    `CANVAS_DIMS` (1600 x 1000) and `INK_RGB` are the canvas raster and the one ink color. Test `ink_tests.rs`:
    `one_raster_for_a_drawing_whatever_order_its_segments_are_painted`, `the_mask_is_the_distance_rule_on_every_pixel` (a brute-force reference), `a_segment_costs_its_own_area_not_its_bounding_box`. Measured on a 32-thread Linux workstation (release build, a 2000 x 2000 raster): a drawing at the wire's point bound takes about 5 s in `mask` as 16 random 1024-point strokes and about 13 s at worst, one 16,384-point stroke of full-diagonal segments, so the daemon paints it off the connection's loop. These were measured at the earlier 1/200 ink width; the 1/300 width visits about a quarter fewer pixels, so they are upper bounds.

15. **Terminal escapes have one grammar, and every scan of it is linear.** `escapes::pieces` splits text into its text and its
    whole sequences, `escapes::strip_escapes` takes them out. The grammar is ECMA-48's: CSI (ESC `[`, parameter bytes
    0x30-0x3F, intermediate bytes 0x20-0x2F, one final byte 0x40-0x7E; `Piece::Csi` gives a color's numbers), the strings
    OSC, DCS, SOS, PM and APC (ESC `]`, `P`, `X`, `^`, `_` up to ST, ESC `\`; an OSC also up to BEL), ESC with intermediate
    bytes and a final byte 0x30-0x7E (`ESC ( B`) and ESC with one final byte (`ESC 7`, `ESC c`, a stray ST). A sequence is at
    most `MAX_SEQUENCE` (4096) bytes, ESC through its last; a longer one, a CSI or string the text ends in the middle of, and
    an ESC before a control or non-ASCII character are data (a string opener's introducer with its ESC), and the scan goes on
    after that ESC: nothing is read twice, so a megabyte of unfinished openers is read in one pass (a terminator is searched
    forward once and reused, and "none after here" is kept). `open_tail` gives where a stream cut into chunks must hold
    back what a chunk ends in the middle of: the first ESC, at a sequence boundary of the one forward pass, that starts a CSI
    without its final byte, a string without its end or an ESC alone, with fewer than `MAX_SEQUENCE` bytes from it to the
    end of the text (at the bound a terminator cannot fit and it is data); an opener inside a whole string is the string's
    and is no tail, and cutting at the tail never changes what the whole text strips to. `julia/repl/test/escape_cases.tsv`
    (written by hand: a column for the strip, a column for the tail) and `escape_random.tsv` (3,000 cases a fixed seed makes;
    `SOT_ESCAPE_REGEN=1` rewrites it) are the cases, and the REPL child's hold of an unfinished tail (`escape_prefix`, sidecars R7) reads the same bound and
    both tables in its own tests, so the two sides cannot drift. `HelloReq::reads_terminal_color` (additive, defaulted false) is how a window says it reads these sequences in a REPL run's text; the daemon sends every other connection the text with them taken out. Tests `escapes_tests.rs`:
    Tests `escapes_tests.rs`:
    `the_shared_cases_strip_and_split_as_the_table_says`, `colors_cursor_moves_titles_and_esc_forms_are_removed_whole`,
    `pieces_name_the_text_and_each_whole_sequence_in_order`, `a_sequence_longer_than_the_bound_is_data_from_its_esc_on`,
    `the_random_cases_are_what_the_grammar_gives_and_cutting_at_the_held_tail_never_splits_a_sequence`,
    `what_a_chunk_ends_in_the_middle_of_is_held_only_while_it_could_still_be_finished`,
    `a_megabyte_of_openers_is_read_in_bounded_time` (seven shapes, wall time under 3 s; the quadratic scan it replaced took
    minutes on the first).

16. **The state of a computer's update is one type with one set of words, and a bad one never costs a connection.**
    `ops/update.rs`: `UpdateState { phase, version, detail, armed, checked_s, unread }`. `phase` is an `UpdatePhase`
    (`unchecked`, `none`, `found`, `preparing`, `ready`, `not_applied`, `blocked`, `off`, `check_failed`; a phase a later
    release adds reads as `other`); `version` the release the phase is about, bare, with no leading `v`; `detail` one
    sentence a person can act on; `armed` the version a start would apply now, sent only when it is another than
    `version`; `checked_s` the seconds since the last check that ran, counted by the teller at each send; `unread` true
    when the teller could not read the armed update from disk within its bound for this answer, so the state is what it
    last read. Every field but `phase` is defaulted and left out when empty, none or false. The strings are free text
    from files and from a child's output, printed on a terminal that may be another computer's, so each is bounded and
    cleaned in one place (`bounded`) when written, when read and when worded, never refused: every control character
    (the ESC of an escape sequence, a newline, a carriage return, the C1 controls) becomes a space, so a reason forges no
    row of a table and moves no cursor; `version` and `armed` are at most `MAX_UPDATE_VERSION` (64) bytes and `detail`
    `MAX_UPDATE_DETAIL` (300); and a string past its bound keeps its beginning and its end with ` … ` where it was cut,
    because a sentence names the command to run at its end and a cause chain names its fault there. The words are in one
    place: `UpdateState::line` is the line that says a state whole (the `UPDATE` cell of `sotd status`; an `unread` state
    ends `; as last read, the disk did not answer in time`), and `UpdateState::mark` the standing mark a window draws, or none: a
    `Mark` of its long words, its short ones for a narrow window and its kind (`MarkKind`: `Coming` for a release found
    or being prepared, `Ready`, `Warning`), so a window gives each kind one style and decides nothing. Only a release
    found, preparing, ready or not applied, and a blocked install record, have a mark. Its words: `update <v> found`,
    `update <v> preparing`, `update <v> ready: quit keeping sessions, then start again`, `update <v> not applied`,
    `updates off: install record unreadable`; short `<v> found`, `<v> preparing`, `<v> ready`, `<v> not applied`,
    `updates off`. The words of ready say the way to apply it that keeps the sessions and not that a start applies it:
    read as only a next start they lead a person to close the last window, and a plain close of the last window ends
    every session on that computer (lifecycle's contract); they hold where the sessions run elsewhere, since any quit
    keeps them there, and on Linux and Windows through the quit key's question (`Ctrl+Shift+q`); on a Mac that runs its own sessions the
    same key is expected to ask it and has not been tried there, the system's own Quit being a plain close (`docs/defects.md`,
    MAC-NO-QUIT-KEEPING-SESSIONS) (`the_ready_mark_says_to_quit_keeping_sessions_and_never_only_a_next_start`). They name no
    computer and no command: a window draws the mark of its own computer's update alone, and the command that says why
    a release was not applied differs by computer (`sotd status` prints nothing of updates where there is no
    `hosts.toml`; a window-only computer's is `sot --update-status`), so the mark sends a person to none; the manual
    says where each is read. A release not applied beside one a start applies now (`armed` names another release: a
    newer release kept over the one this daemon was chasing, or an older one still armed) has the mark of the one
    that is ready, kind `Ready`, and warns of nothing, because nothing is wrong with what the next start does; `line`
    still says both. The state rides two carriers, `HelloRes.update` and `DaemonVersion.update`, each defaulted,
    left out when none, and read leniently (`lenient_update`): a value that is not an update state reads as none and
    never refuses its carrier, because a hello reply that does not parse is a window that cannot connect.
    `DaemonVersion.update_line` is the daemon's own `line` of that state, for a reader that cannot call `line` (the shell
    tools), so no second set of words is written in shell; it is left out when empty, and this type never reads it, so
    no value of it refuses the answer. `update.state` is the evt that carries the latest state, not a history.
    Mechanism: three defaulted fields and one new op name in `op_table!`, so `PROTOCOL_VERSION` stays 4. What an older
    reader does: it reads past the new keys of a hello reply or a version answer (plain serde structs; the last
    release's frozen shapes parse the grown ones) and reads `update.state` as any evt it does not know (guarantee 10).
    What a newer reader does with an older daemon: the fields are absent and read as none. Limits: the daemon
    fills `DaemonVersion.update` and `update_line` in every `version.query` answer (distribution's owner,
    `scripts/CLAUDE.md` under Update): `sotd status` prints the state through `UpdateState::line`, and `sot-fe version`
    prints `update_line` as the daemon sent it, with control bytes turned to spaces; the daemon fills a control
    connection's hello with the state it holds in memory and emits the evt at each change (the server's contract,
    guarantee 16), and the window's network side gives both to the window as one typed event (fe-net's contract), which
    the window's owner of the mark reads for its own computer's daemon alone (fe-ui's contract, `UpdateMark`); the
    words carry no
    age but the last check's, in whole minutes, hours or days; a cause in `detail` can hold a local path, and it goes
    only to the person's own window, `sotd status` and `sot-fe version`; a reader in another language that prints
    `update_line` cleans it itself, since only this crate's readers clean what they read; cleaning removes control
    characters only, not text that merely looks like another row. Tests `ops/update_tests.rs`:
    `an_update_state_that_does_not_decode_never_refuses_its_hello`,
    `a_string_past_its_bound_keeps_both_ends_and_shows_the_cut`, `no_control_character_of_a_state_reaches_a_reader`,
    `every_phase_has_its_words_and_five_have_a_mark`, `the_update_state_evt_is_declared_in_the_one_table`;
    `ops/session_tests.rs`: `a_hello_and_a_version_answer_carry_the_update_state_and_stay_additive`.
17. **A page's words are one document with one decoder, asked for by one defaulted field and offered by one hello flag.**
    `ops/page_words.rs`: `PageWords { page, cut, lines }`, the document a `preview.get` with `words` true is answered
    with, under the mime `PAGE_WORDS_MIME` (`application/vnd.sot.page-words+json`): `{"page":P,"cut":false,"lines":
    [[[x0,y0,x1,y1,"text"],...],...]}`, each `PageWord { left, top, right, bottom, text }` written as the one array of
    five. A box is four integers 0 to 65535, the fractions of the page as drawn (the convention of a drawing's points,
    guarantee 13), ordered (`left <= right`, `top <= bottom`); a word's place in the document is its index over all
    lines in order, and a line is in the reading order the PDF tool guessed. The decoder reads the one object and nothing
    else: a positional array, a value that is no object, a field named twice (a second `cut` must not read a cut page as whole)
    and a document with no `page`, `cut` or `lines` are refused (a
    missing `cut` read as false would show a cut page as whole), and a field it does not know is ignored. It refuses a page
    0, an empty line (the plugin leaves one out, so lines are at most words), more than `MAX_PAGE_WORDS` (16,384) words in
    all, a word of more than `MAX_PAGE_WORD_BYTES` (1,024) bytes, an empty word, a word holding a control character,
    U+2028 or U+2029 (so a reader of `PageWord.text` takes a clean string from the type, not from the plugin's word), an
    unordered box and a number that is no `u16`. The PDF plugin honors the same two bounds, so a page it ships is never
    refused whole: it stops before the 16,385th word with `cut` true and leaves out a word of more than 1,024 bytes
    (sidecars' guarantee 19); each side's test states the two numbers as literals. `cut` is required and carried. The
    window's network side reads it (fe-net's contract); the daemon forwards it unread to a window, and reads it with the
    same decoder for a share of selected words (guarantee 13, agents' contract). `PageWords::text(first, last)` is the one definition of the text of a range of words, numbered over all
    lines in order: the words of a line joined by one space, or by nothing where two touch (the gap between their boxes,
    either way, under a tenth of the smaller of the two words' lengths per character, both taken along the axis the
    boxes are apart on, across the page, or down it for a line set at 90 or 270 degrees: a subscript or a superscript
    the PDF tool made a word of its own), and the lines by LF, but for a line that is only a section's number (`2`,
    `2.1`, `3.`) and the next line when it starts beside that number on its right, within four of the number's heights
    (counted in the document's fractions of the page, so about three real heights on a portrait page), on its band (the
    two boxes share half the shorter one's height), which go on as one line with one space between them: the tool gives
    a heading's number and its title as two lines, a column gap apart. `None` when `first` is after `last` or
    `last` is no word (`word_count` counts them); the window copies it and a share's digest is of it, so neither writes
    its own. `PreviewGetReq.words` is defaulted and left out when false, so an ordinary request is the one an older daemon
    reads; `HelloRes.serves_page_words` is defaulted and left out when false, and says the daemon answers `words` with
    the words or with an error, never the page's picture. A daemon built before it answers a words request with the
    picture, so a window sends one only where the hello said it (fe-net's contract). Mechanism: two defaulted fields
    (`PreviewGetReq.words` and `HelloRes.serves_page_words`) and one new type, no new op, so `PROTOCOL_VERSION` stays 4.
    Limit: the decoder does not check that the words lie inside the page beyond the `u16` range, or that they are in a
    reading order; the plugin's test pins the same literal document (`julia/plugins/pdf-file/test/words.jl`). The text's
    two rules read the boxes alone, so: the half point TeX sets after a subscript is a space, as in the tool's own plain
    text (`ϕ1 , ϕ2`); the parts of a stacked fraction, one above the other, are a space apart (`x 2`); a heading the tool
    gives in another order (the tool gave some headings' numbers lines away from their titles on a two-column page), or
    numbered otherwise than in digits, or whose title starts further than four of its number's heights, or that is set at
    90 or 270 degrees, stays two lines; and a lone number in a table's cell, or a lone number any line starts within four
    of its heights beside, goes on with that line (a number at the right end of a column's line can join the next
    column's), while the other cells stay lines of their own. Tests
    `ops/page_words_tests.rs`: `the_plugins_document_is_the_wires`, `page_words_are_bounded_at_decode`,
    `a_words_text_is_clean_at_decode`, `the_document_is_one_object_with_all_three_fields`,
    `a_range_of_words_is_their_text_by_line_and_space`,
    `a_word_that_touches_the_one_before_it_is_joined_to_it_with_no_space`,
    `a_line_of_words_stacked_down_the_page_keeps_its_spaces`, `the_touch_bound_is_per_character`,
    `the_touch_bound_is_the_smaller_of_the_two_words`,
    `a_rotated_words_length_per_character_is_measured_along_the_line`, `a_headings_number_and_its_title_are_one_line`,
    `a_lone_number_goes_on_only_with_a_line_within_four_heights`, `a_heading_join_is_one_space_whatever_the_boxes_say`,
    `a_words_request_is_the_ordinary_one_with_one_more_field`; `ops/session_tests.rs`:
    `a_hello_says_it_serves_page_words_and_stays_additive`.
18. **What a window shows is one report, `fe.shown`, sent only to a daemon whose hello says `takes_shown`, and read by any client
    through `fe.shown.read`; every bound is the decoder's.** `ops/shown.rs`: `FeShownReq { row, draws_web_pages }` -> `FeShownRes { ok }`, `row` a
    `ShownRow { workspace_id, covered, preview }` or none (a session of another computer, or none), `preview` a
    `ShownPreview` (`empty`, `canvas`, `chat_picture`, `other`, or `file { node_id, pinned, view, web_page }`), `view` a `FileView`
    (`image { zoom, region }`, `page { page, pages, zoom, region }`, `picture`, `lines { first, last }`, `text`, `editing`);
    a `Region { width, height, x, y, w, h }` is the visible rectangle in the pixels of a raster `width` by `height`, and an image's or a
    page's `region` is optional, left out while nothing of it is drawn (a covered preview keeps its kind and its zoom). `web_page`, for a
    file that is a web page (`.html`, `.htm`), is a `ShownWebPage { drawn, why }`: drawn live in the pane, or not, with why its text shows instead, or no `why` while it is
    on its way. `draws_web_pages` says whether the window can draw one at all. Both are left out when none and absent from a window that predates them, which tells a drawn page by the view `text` alone;
    a daemon that predates them drops them unread. The read,
    `FeShownReadReq {}` -> `FeShownReadRes { window, why, used_s, report_s, row, draws_web_pages }`, carries the window's hello name, why it was
    chosen, the ages in seconds of its last input and of its report, and a `ShownRowRead` (the row and file as the daemon
    resolved them: `slug`, the absolute `path`, `in_project`); its refusals are the `shown_code` constants `no_window`, `away` and
    `no_report` (`not_a_window` is `fe.shown`'s alone, for a connection that is no window). Decode refuses a `workspace_id` of more than `MAX_SHOWN_WORKSPACE` (256) bytes, a
    `node_id` of more than `MAX_SHOWN_NODE` (4,096), a `why` of more than `MAX_SHOWN_WHY` (1,024), a zoom that is not finite and positive, `first` after `last`, a page 0 or
    after its count, and a region that leaves its size (the sums are taken in 64 bits); a field it does not know is ignored.
    `HelloRes.takes_shown` is defaulted and left out when false, so a window sends a report only where the hello said it; a daemon
    built before it answers the op as unknown. Mechanism: two ops and a defaulted field, so `PROTOCOL_VERSION` stays 4. Tests
    `ops/shown_tests.rs`: `the_shown_payloads_round_trip_and_refuse_what_is_out_of_bounds`, `the_refusal_codes_are_fixed`;
    `ops/session_tests.rs`: `a_hello_reply_without_takes_shown_reads_false`. A window's page place (`docs.open`'s `slot`, pages'
    contract) has a word of its own: `HelloRes.keeps_page_slots`, defaulted and left out when false, since the candidate before
    the places answers `takes_shown` and drops the slot (`a_hello_reply_without_keeps_page_slots_reads_false`).

19. **The shared workspace's eight ops and its one event are in the one table, their payloads raw JSON.** `shared.join` (`{"invitation"}`, an
    invitation's text; the reply `{ok, workspace, member}` or `{error}` with words that never hold the invitation),
    `shared.status` (`{}`; the reply `{line}`), `shared.node` (`{type, name}`; the reply `{ok, node}` or `{error}`) and
    `shared.invite` (`{node, level, name, days?}`; the reply `{ok, invitation}`, which holds the invitation's one-time
    code and is never logged, or `{error}`), and a session's two, `shared.row_read` (`{by: {row}, project?, here?}`; the reply
    `{ok, workspace, me, connected, settable, server_revision, records, names, waiting, conflicts, refused}` or `{error}`) and `shared.row_change`
    (`{by: {row}, sets}`; the reply `{ok, change_id, sets, applied, conflicts}`, or `{error}` with `queued: true` for
    a change sent and not yet answered), and a window's two, `shared.projects` (`{after?}`, the revision the asker holds;
    the reply `{ok, revision, server_revision, connected, workspace, workspace_name?, chosen, top, others, nodes, goals_listed, suggested}`, `{ok, revision,
    unchanged: true, connected, suggested}` when `after` is the copy's revision, or `{error, code?}`; `suggested` is a list of
    `{workspace_id, node}`, a daemon's own sessions with no project paired with the project that holds their folder, and is
    missing from an older daemon's answer; a node of `nodes` is `{name, type, parts, places?, goals?, tasks?}`, each of the
    last three left out when it has none. Each place is `{pointer, group, type, address, path?, opens}`: the pointer's id, the group `code`, `data`, `results` or
    `references`, the pointer's type, address and path as shown text, and whether a pointer of that type can open as a folder at
    all. Each goal is `{id, title, state, tasks?}` and each task `{id, title, state}`, a goal's `tasks` left out when it has none and a
    node's `tasks` being its tasks of no goal; each list is in the order to show (goals by their `order` and then as they were made, tasks the unfinished as they were made and then the finished, the last
    changed first; the shared contract's guarantee 22 has the rule), so neither a goal's own `order` nor a position travels, the title
    and the state are shown text, and the state is the record's own word, `open` or `met` for a goal and `open`, `ready` or `done` for a task, a reader keeping one it
    does not know as it is; a dropped one is never sent. `goals_listed` says which of them the answer holds: `all`; `unfinished`, the finished were left out of an answer
    that would else be too long; or `none`, every goal and task was. An older daemon's answer has none of the three members, and one
    without `goals_listed` says nothing of goals, which is not that there are none) and `shared.open_place` (`{place: {pointer, address, path?}, chat?}`, a listed place's pointer id with the address and path
    its row showed, as the tree gave them, and in `chat` the row id of the running chat to open it in; without it, from a daemon that
    predates it, or where it names no running chat of the place's project, the place opens in the project's first running chat; the reply `{ok, opened: true, workspace_id, node_id, folder}`, the session of the chat it opened in, the node its files
    list with an ordinary `tree.children`, and the folder of the daemon's computer it leads to; `{ok, opened: false, why,
    words?}` for a place that does not open there, `why` one of `not_listed`, `changed` (the record's address or path is no longer the
    one the request names; the answer carries `address` and `path?` as they are now), `no_chat`, `not_a_folder`, `no_folder`,
    `no_checkout`, `slow` and `in_the_way` (the one with `words`), a reader keeping one it does not know as it is; or
    `{error, code}` with the page verbs' `not_joined`, `bad_request` or `handler_error`), declared in `ops/mod.rs` with no typed struct, as `agent.join` is;
    every member of `shared.projects`'s answer is optional to its reader and a member it does not know is ignored, so
    the op adds no protocol number, and a daemon built before it answers `{"error": "unknown op: shared.projects"}`, as one
    built before `shared.open_place` answers `{"error": "unknown op: shared.open_place"}`. The pointer is a member of `place` and
    not of the request, so neither side opens a place whose row's address it does not know: a daemon that read a request's own
    `pointer`, and opened whatever its record named, finds none in this request, and this daemon finds no `place` in that
    window's; each answers `bad_request` and opens nothing.
    The handlers of all eight are the daemon's shared service's (`rust/shared/CLAUDE.md`, guarantees 16, 19, 20, 21, 22 and 23);
    The event is `shared.changed`, a server push to a window's connection, its payload `{}`: what `shared.projects` answers may
    have changed, and the window that holds a tree reads it again. It carries nothing of the workspace, so there is no second form of the
    answer to keep true, and it adds no protocol number: a window built before it takes it as any unknown evt, logged at debug, and reads
    the tree when it did before, and a window whose daemon predates it is told nothing and does the same (`the_change_of_the_shared_workspace_is_an_event_of_the_table`;
    who sends it and when is the shared service's, guarantee 22).
    `shared.projects` answers `{error, code}` with the page verbs' `not_joined` while nothing is joined or running, and the table's
    first-frame test covers all eight with every other op (`ops/op_table_tests.rs`: `the_projects_read_is_a_shared_op_of_the_table`, `the_open_place_op_is_a_shared_op_of_the_table`). Limit: no decoder here bounds the invitation; the CLI reads at most
    8 KiB and the service decodes it with the crate's grammar.
20. **A session's project and the widgets of its folder are defaulted fields of a declared session, each type with its one bound function.**
    `ops/project_widget.rs`. `ProjectRef {workspace, node}` names a project of a shared workspace by the workspace's id
    and the node's id, both text, so a project of a workspace a hub no longer holds reads as unknown and never as another
    workspace's project. `Widget {name, label, at, state?, now?, read?, every?, page?, form, value?, of?}` is one widget: the file `.sot-widgets/<name>.json` of the
    session's folder (rows' contract, Widgets), `at` the Unix second of its last write, `state` `done` or `failed` once its job
    has ended, `asks` while it waits for its person, `idle` for what is there and in order and does not run, and none for a job that runs, with the form's own members, the graphic of its small card, beside them on the wire: `{"form":"value","text":..,"unit"?:..}`,
    `{"form":"progress","value":..,"of":..}`, `{"form":"series","points":[..],"unit"?:..}`, `{"form":"image","file":..}`, the path
    of a picture from the folder, and `{"form":"page"}`, which is no graphic: such a widget has a page alone. A widget of any form may have a `page`, its full card, a web page drawn live: the path of an HTML file from
    the folder, or a name with no `.html` for one that comes with the release (`is_ready_page`), with `made` beside it. A `size`, which a page once had, is read by nobody. What such a page draws, the file's `data`, is no member of the type, so no list, no declaration and no `states` carries it (rows gives it for one widget at a time).
    Whatever its form, a widget says of its job `now`, what runs, `value` and `of`, how far it is (a progress has them as its own, once: `Widget::far`), `read`, the Unix second at which the
    job's state was read, by the reader's clock, and `every`, the seconds between two readings; one that is none or of another type is none, and never makes the widget none. Two
    rules follow from them, the wire's so that the window and the daemon count alike, and the Widgets page has the same (its check reads the numbers from here): its age is by `read`, else by `at`
    (`read_at`); and one that runs or is `idle` has stopped being updated after three times `every` and never before a minute, or after `WIDGET_RUNS_SECS` (15 minutes) without one, and one that `asks` or has ended never (`stopped`).
    Two members are the daemon's alone, never read from the file: `ends`, the Unix second at which a running bar will be full, and a page's `made`,
    the last write of the page or of its data in Unix milliseconds. This is the one definition of a widget. It is one object that holds all of itself, of one shape in its
    file and on the wire; the file leaves out `name` and `at`, which the reader takes from the file itself. Nothing in it but an image's `file` needs the
    project's folder to be understood. Widgets come in two phases (the maintainer's plan of 2026-12-26): in the first, the one
    that is built, they are shown in the program on a person's own computers; in the second, not built, the same object would also be written
    to the shared workspace for every member of the project, an image as its small copy (fe-ui's contract, the Widgets
    drawer) and never as its path. `Widget::bounded` is the one function of its bounds, which the reader of the file and every
    reader of a peer's widget apply: a label is cut to `MAX_WIDGET_LABEL` (60) characters, a
    text to `MAX_WIDGET_TEXT` (40), a `now` to `MAX_WIDGET_NOW` (60, with a mark, on one line, without the characters `page_reply::unsafe_char` lists, blanks alone as none), a `read` to `at`, since nothing was read after the file that says so was written, a unit to `MAX_WIDGET_UNIT` (16, an empty one is none), a series keeps its last
    `MAX_WIDGET_POINTS` (500) points; a cut is on a character boundary and never a refusal. A number JSON cannot carry (not
    finite) never reaches the wire: a series drops that point, before it keeps its last ones. What cannot be cut is no widget: a
    progress with such a number, an image whose path is empty or past `MAX_WIDGET_FILE` (512), the form `page` without a page, and a name past `MAX_WIDGET_NAME`
    (255): the name is the file's, whole, and a reader keys a widget by it, so a cut one would be another widget's. A page whose path is so, or whose name has anything but letters, digits, `-` and `_`, is no page. A `text` that is a
    number is read as its text, and a `label` or a `now` that is no text as none.
    `DeclaredSession` (the entry of `fe.sessions` and of a client's declared list) has `project`, `widgets`, at most
    `MAX_WIDGETS` (8) by name, and `widget`, for a page that draws one (`one_widget`): of those that are no image and no page and were written within `WIDGET_RUNS_SECS` (15 minutes) of
    the last written, the first by name, so a job that writes several in turn does not change it, nor does its end;
    each is defaulted and left out when none, so a peer that predates them reads as none and one that does not know them ignores
    them, and `PROTOCOL_VERSION` stays 4 (guarantee 3). The project is read leniently, by one
    function (`lenient_project`, `deserialize_with` on a declared session's and a list entry's field): a project this build
    cannot read (a text, a member missing or of the wrong type, `null`) is no project and never fails the record or the
    list that holds it. A widget is read the same way (`lenient_widget`, `lenient_widgets`): a form this
    build does not know, a member missing or of the wrong type, or `null` is no widget and is left out of the list,
    and never fails the record that holds it, so the other sessions of the same answer are read as before; a `state` it does not
    know is none, and a point that is no number is left out. A
    `workspace.list` entry (`WorkspaceListEntry`) carries the same fields, defaulted, left out when none and read the
    same way, so an older daemon's entry reads as none: the window declares its daemon's sessions from its list entries
    (fe-ui's contract), so the fields travel from a daemon's entry through the window's declaration to the hub's
    `states`. `fit_widgets` cuts the widgets of one list's entries together to `MAX_WIDGETS_BYTES` (a quarter of an envelope, as
    JSON), by halving the points every series keeps and then by keeping fewer widgets of every entry, so no folder's files can
    make a list too long to be sent; the daemon calls it before it writes a list and before it answers `states`, and a window declares what it was listed. The
    project is set by `workspace.create` and `workspace.place` (guarantee 22), and the daemon's list entry and
    `states` give it from the session's row; every other place that builds a declared session gives none. A widget is set by its
    file alone: no op sets one. `fe.widgets` (`FeWidgetsReq {sessions}`, the ack `FePresenceRes`) is how the hub's Widgets page has the sessions of the other
    computers a window is connected to: a `SessionWidgets {host, row, handle, name, state, widgets, project?, group?}` for each, named by its computer and its row's id there, with the session's own work state by the registry's word, its project read as a list entry's is, its widgets read
    leniently and cut together by the window as a list's are; the session the window shows is among them also with no widget. `group` (`WidgetGroup {node, name, suggested}`), the node a session stands under on that page, whatever its kind, is the hub's daemon's alone to say (shared's guarantee 22) and is in no window's list. The window sends the whole again at each change while that page draws its drawer, and to no
    other daemon; an older daemon answers it as an unknown op, and has no such page. Tests `ops/project_widget_tests.rs`:
    `a_declared_session_with_neither_field_reads_as_none_and_one_with_both_round_trips`,
    `a_widget_past_each_bound_is_cut_and_not_refused`, `a_number_json_cannot_carry_never_reaches_the_wire`,
    `a_list_of_widgets_leaves_out_what_it_cannot_read_and_keeps_eight`, `a_number_is_read_as_its_text_and_a_null_label_as_none`, `the_one_widget_stays_the_same_while_a_job_writes_several`,
    `the_widgets_of_an_answer_are_cut_to_their_bound_together`,
    `a_widget_form_this_build_does_not_know_reads_as_no_widget_and_its_neighbors_are_read`,
    `every_form_says_what_runs_how_far_it_is_and_when_that_was_read`, `a_reading_that_stopped_is_told_by_the_time`,
    `any_widget_may_have_a_page_and_its_data_travels_in_no_list`, `a_window_tells_other_computers_sessions_and_an_unknown_widget_among_them_is_left_out`,
    `a_list_entry_with_neither_field_reads_as_none_and_one_with_both_round_trips` and
    `a_project_this_build_cannot_read_reads_as_none_and_its_neighbors_are_read` (a declared list, a client's record and a
    `workspace.list`).
22. **A session's project is the person's word: set by one defaulted field of `workspace.create` and one op,
    `workspace.place`, bounded by one function, and offered by one hello flag.** `ops/workspace.rs`, `ops/project_widget.rs`.
    `WorkspaceCreateReq.project` is a `ProjectRef`, defaulted and left out when none. `workspace.place`
    (`WorkspacePlaceReq {workspace_id, project?}`, `project` absent or `null` clearing it) answers `WorkspacePlaceRes
    {workspace_id, slug, project?}`, or the ordinary `{error, code}` payload with `unknown_workspace`, `bad_project`,
    `chat_stays` (the session is a project's chat, which no place moves) or `persist_failed`. `ProjectRef::refusal` is the one function of the bound every setter calls: each id is non-empty and
    at most `MAX_PROJECT_ID` (128) characters, and a project past it is refused in words, never cut (an id cut would name
    another project). Nothing here checks a project against the shared workspace; a project of a workspace the hub no
    longer holds is the person's word still. `HelloRes.keeps_projects` says the daemon keeps the project and answers the
    op; it is defaulted and left out when false, and a window sends a project only on a connection whose hello says it,
    since an older daemon drops the field and answers the op as unknown with no `code`. A project's chat is asked for by
    `workspace.create` with a `project`, an empty `project_root` and `project_chat` (defaulted true, written only when
    false); `project_name` (defaulted empty) names the chat's folder and nothing else; the answer is `WorkspaceCreateRes`
    with `existed: true` (defaulted, left out when false) when this computer already had the project's chat, and
    `WorkspaceListEntry.project_chat` (the same) marks the session. A refusal of the folder is `chat_folder_refused`, of a
    second create of the same chat in flight `chat_being_created`. A project's chats are several and kept. `another: true` on
    that create makes one more chat whatever runs; without it the project's first running chat answers. `workspace.list`'s
    answer has `ended_chats` beside `workspaces`, the last used first: `EndedChat {chat, project_root, agent, project,
    used_at}` for each chat of this computer that no session runs in, `chat` being its folder's name and its name in the two
    requests that follow, and `project_root` spelled as a running session's entry spells it; one that a reader cannot read
    is left out and never fails the list. `workspace.create` with `reopen: "<chat>"`, an empty `label` and an empty
    `project_root` starts that chat again and reads no other field: the answer has `reopened`, `{resumed: true}` or
    `{resumed: false, why}` with words, and one whose chat was found running `existed: true` instead; a name no ended chat
    has is `no_such_chat`. `workspace.destroy`'s answer says `chat_kept: true` when the session was a project's chat and the
    chat stays, ended. `workspace.delete_chat` (`{chat}`) moves an ended chat's folder to the trash and answers `{chat,
    trash_path?}`, the path only when the folder went to its own trash and not to the system's, or `{error, code}` with
    `no_such_chat`, `chat_running` or `chat_delete_failed`; the push that follows is `workspace.changed` with `action`
    `chat_deleted` and the chat as `slug`. It is an op and not a field of `workspace.destroy`, which takes a slug: a chat's
    slug is its folder's name, so an older daemon that dropped the field would end a running session. With an older daemon:
    it lists no `ended_chats`, ignores `another` and answers the chat it has with `existed: true`, refuses `reopen` as a
    create with no folder, and answers `workspace.delete_chat` as an unknown op. An older window ignores all of it. Every
    field is defaulted and left out when it says nothing, so `PROTOCOL_VERSION` stays 4
    (guarantee 3). Tests: `ops/project_widget_tests.rs`:
    `a_project_with_an_empty_or_overlong_id_is_refused_in_words`,
    `place_and_create_requests_carry_the_project_defaulted`, `the_chat_fields_default_and_are_written_only_when_they_differ`,
    `the_kept_chat_fields_default_and_are_written_only_when_they_say_something`;
    `ops/session_tests.rs`:
    `a_hello_reply_without_keeps_projects_reads_false`; `ops/op_table_tests.rs`:
    `the_place_of_a_session_in_a_project_is_an_op_of_the_table`, `the_delete_of_a_chat_is_an_op_of_the_table`.

## Owns
The frame, `Kind` and `PROTOCOL_VERSION` (`lib.rs`); the codec (`codec.rs`); child lines (`child_lines.rs`); the op
names, declared once in `op_table!` (`ops/mod.rs`), which also gives `op::ALL`, so a declared op joins the server's first-frame test with no list to keep; and every op's payload type (`ops/`, its page lists the families; the link family's constants `LINK`, `CHUNK`,
`WINDOW` and `MAX_CHANNELS` are in `ops/link.rs`); the chat record (`chat.rs`, with `TextSegment`, the Slack app manifest and its address) and the chat family (`ops/chat.rs`); the selection op, its payloads (the drawing and a page's selected words too), `selection_digest` and `whole_lines` (`ops/selection.rs`); a PDF page's words and their one decoder (`ops/page_words.rs`); what a window shows (`ops/shown.rs`); the update's state and its words (`ops/update.rs`: `UpdateState`, `UpdatePhase`); the drawing's raster (`ink.rs`); the tree and preview payloads and the binary
preview cap `PREVIEW_BINARY_CAP` (`ir.rs`); the version string and `is_release_build` (`version.rs`, `build.rs`); the
annotation, physical-scale, page-URL, video-suffix, page-reply, terminal-escape and chat text grammars; the daemon's frame writes and byte pipe (`reply.rs`:
`HandlerOutput`, `write_frame_to`, `write_frame_within`, `reject`; `pipe.rs`: `pipe_bidirectional`), which services take from
here and never from the server. Owns no runtime state.

## Calls in
serde, serde_json, tokio (the async codec), tracing (the pipe's close log), and platform: `host_name` and `own_account_id` for a hello's identity.

## Calls out
`Frame`, `read_frame`, `read_envelope`, `write_frame` and their blocking forms, `ChildLines`, `blocking_child_lines`,
`PROTOCOL_VERSION`, `op::ALL`, `HelloReq`/`HelloRes` and every op payload (the link family's to topology's `link`),
`is_release_build`, `version_line`,
`annotation::{split_frontmatter, synced_against}`, `escapes::{pieces, strip_escapes, MAX_SEQUENCE}`, `physical_scale::{PhysicalScale, parse_physical_scale}`,
`video_path::video_mime`, `loopback_port_from_url`, `with_loopback_port`, `page_reply::{MARK, MAX_TEXT, line, check_line}`, `chat::{TextSegment, text_segments, escape_text, post_text_fits, slack_app_name, slack_app_manifest, slack_app_url}`; the shell twin `sot_hello_frame`
(`comm/lib/comm-lib-client.sh`) and `scripts/sot-lease.ps1` follow the lease and hello shapes and are owned by them.

## Does not
Decide policy from the version string (only `is_release_build`). Admit a connection (server's hello gate). Own a
connection's life (the pipe takes the halves it is given for the length of one call), a child or a socket. Interpret a payload's meaning beyond the grammars it owns (the op's handler does).

## Platforms
Same on all three; the blocking codec is the one the ssh bridge and shell wrappers use.

## Tests
| # | guarantee | test |
|---|---|---|
| 1 | envelope cap | `codec_tests.rs`: `an_envelope_at_the_cap_is_written_and_read_by_both_pairs`, `oversize_envelope_is_typed_and_writes_nothing`, `an_envelope_with_no_newline_is_refused_at_the_cap` |
| 2 | blob exact | `codec_tests.rs`: `file_chunk_blob_is_consumed_no_desync`, `a_blob_of_another_length_than_the_payload_declares_is_refused_before_any_byte_is_written`, `a_declared_blob_length_reserves_at_most_a_small_bound`, `a_truncated_frame_error_carries_no_frame_bytes` |
| 3 | defaulted growth, protocol integer | `ops/session_tests.rs`: `legacy_hello_req_defaults_to_preversioning`, `legacy_hello_res_defaults_to_preversioning`, `this_process_declares_the_protocol_the_version_and_the_os_account`; `lib_client_wire_tests.rs`: `the_shell_hello_is_this_protocols_hello`; `ops/lease_wire_tests.rs`: `fe_lease_res_defaults`; `ops/pages_tests.rs`: `docs_open_grows_by_a_defaulted_scope_and_old_payloads_grant_none`, `docs_open_slot_defaults_and_none_is_left_out`; `ops/workspace_tests.rs`: `a_list_entry_grows_by_its_last_activity_and_stays_additive`; the integer's refusal at hello is `rust/backend/src/server/hello_protocol_gate_tests.rs` and `rust/backend/tests/admission.rs` (server's) |
| 4 | lossy lines | `child_lines_tests.rs`: `every_byte_a_child_writes_reads_as_a_line` |
| 5 | release predicate | `version_app_version_tests.rs`: `the_bare_version_and_the_release_predicate_never_disagree`, `clean_on_tag_is_the_bare_version_only_from_ci` |
| 6 | grammars | `annotation_tests.rs`, `physical_scale_tests.rs`, `page_url_tests.rs`, `video_path_tests.rs`, `page_reply_tests.rs::hostile_text_is_refused_and_plain_text_is_marked`, `chat_tests.rs::slack_text_decodes_entities_once_delimited_and_escape_inverts_it` |
| 7 | a bounded frame write | `reply_tests.rs`: `write_frame_within_times_out_on_stuck_peer`, `write_timeout_is_not_confused_with_an_oversize_envelope`, `oversize_envelope_stays_downcastable_through_write_frame_within`, `write_frame_within_succeeds_on_healthy_peer`, `write_deadline_scales_with_blob_size` |
| 8 | the byte pipe | `pipe_tests.rs`: `bytes_cross_both_ways_and_the_pipe_ends_when_the_client_closes`, `the_pipe_ends_when_the_upstream_closes_though_the_client_stays_open` |
| 9 | the link family | `ops/link_tests.rs`: `link_payloads_keep_their_shape`; the window's reading of an old bridge's daemon refusal: topology's `link/tests.rs` `an_old_bridge_and_another_link_number_are_refusals_a_person_reads` |
| 11 | the chat record | `chat_tests.rs`: `a_timestamp_has_exactly_six_fraction_digits`, `a_bad_timestamp_in_json_is_refused`, `the_record_wire_shape_is_stable`, `a_record_round_trips_and_an_older_shape_without_the_optional_fields_parses`, `a_record_is_bounded_at_decode` |
| 12 | the chat family | `ops/chat_tests.rs` (the list under guarantee 12); `chat_tests.rs::the_manifest_has_socket_mode_on_rotation_off_and_its_url_decodes_to_it`, `the_manifest_asks_to_post_and_share_files_as_the_installer`, `the_apps_name_carries_the_login_cut_to_slacks_limit` |
| 13 | the selection op | `ops/selection_tests.rs` (the list under guarantee 13); `ops/session_tests.rs`: `a_hello_says_it_takes_page_words_and_stays_additive` |
| 14 | the drawing's raster | `ink_tests.rs` (the three tests under guarantee 14) |
| 15 | terminal escapes | `escapes_tests.rs` (the five tests under guarantee 15) |
| 16 | the update's state | `ops/update_tests.rs` (the five tests under guarantee 16); `ops/session_tests.rs`: `a_hello_and_a_version_answer_carry_the_update_state_and_stay_additive` |
| 17 | a page's words | `ops/page_words_tests.rs` (the fourteen tests under guarantee 17); `ops/session_tests.rs`: `a_hello_says_it_serves_page_words_and_stays_additive` |
| 18 | what a window shows | `ops/shown_tests.rs` (the two tests under guarantee 18); `ops/session_tests.rs`: `a_hello_reply_without_takes_shown_reads_false` |

## Files
- `Cargo.toml`: the crate manifest (feature `test-support`, dev only); depends on platform alone of ours
- `build.rs`: stamps the git-derived build inputs of the product version
- `src/annotation.rs`: split_frontmatter and synced_against, the shared annotation header grammar and its fixtures.
- `src/chat.rs`: `ChatRecord`, `ChatAuthor`, `ChatFile`, `Origin` and `Ts`, the one normalized chat record and its validated timestamp.
- `src/escapes.rs`: `pieces`, `strip_escapes` and `MAX_SEQUENCE`, the one grammar for reading and removing terminal escape sequences (guarantee 15).
- `src/child_lines.rs`: `ChildLines` and `blocking_child_lines`, a child's output line by line, decoded lossily.
- `src/codec.rs`: the async and blocking frame readers and writers, and the envelope cap
- `src/ink.rs`: the drawing's one raster (guarantee 14): `raster_dims`, `ink_radius`, `paint_segment`, `segments`, `mask`.
- `src/ir.rs`: the wire's tree and preview payload types
- `src/lib.rs`: `Frame`, `Kind`, `PROTOCOL_VERSION` and the crate's re-exports
- `src/ops/`: the op names and payload types, one file per family; `ops/chat.rs` is the chat family (guarantee 12), `ops/selection.rs` the selection op (guarantee 13), `ops/update.rs` the update ops and the update's state (guarantee 16), `ops/page_words.rs` a PDF page's words (guarantee 17), `ops/shown.rs` what a window shows (guarantee 18), `ops/project_widget.rs` a session's project and widget (guarantee 20)
- `src/pipe.rs`: `pipe_bidirectional`, the raw byte pipe after a connect frame (the daemon's `proxy.connect` and `lane.connect`)
- `src/reply.rs`: `HandlerOutput`, the bounded frame write and the error frame for a refused connect
- `src/physical_scale.rs`: PhysicalScale, ScaleAxis and parse_physical_scale, shared by preview reads, writes and display.
- `src/page_reply.rs`: the page-reply mark, byte cap and one text grammar, shared by HTTP offers and confirmed
  delivery. `ops/pages.rs` holds `PageReplyReq { workspace_id, handle, line }` and `PageReplyRes { outcome, detail }`
  for the new `page.reply` op. Older daemons refuse the unknown op; older windows drop `page_reply` commands, so no
  protocol integer change is needed.
- `src/ops/pages.rs` also holds `ReplyScope`, tagged by `scope`: `none`, `row` with `workspace_id`, or `all`.
  `DocsOpenReq { path, direct, shared, slot, keeps }` defaults its scope to `none`, `shared` to false, `slot` to `none` and `keeps` to none; pages canonicalizes the requested row id or slug and
  attaches authority to one entry. HTTP `states.reply_scope` uses this same representation. The opener's field
  survives the frontend encoder; a missing field means no authority, including with an older frontend that drops it.
  `PageReplyReq.hold` is an additive field defaulting to false (the bar's request): with it, a busy row holds the
  line and the outcome is `sent`, `held`, `refused` or `unknown`.
- `src/page_url.rs`: the loopback page-URL grammar, one parser for the daemon's proxy allowlist and the window's page proxy, and the port rewrite the window's page proxy opens
- `src/video_path.rs`: video_mime, the five ASCII-insensitive dotted suffixes, and Rust consumer fixtures matching the executed Julia matches corpus.
- `src/version.rs`: the product version string and `is_release_build`

## Start here
`src/codec.rs` for how bytes become frames; `src/ops/mod.rs` for an op's name; `src/version.rs` before any
self-update decision.
