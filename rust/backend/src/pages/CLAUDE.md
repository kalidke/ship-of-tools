# rust/backend/src/pages: pages (charter)

## Idea

The daemon serves a few pages to the OS browser from loopback listeners (a video player page, a static site or
doc), and a window on another machine reaches them through the one control tunnel it already holds, by
`proxy.connect`. Nothing is served that an op did not grant, and every address a page or the proxy uses is the port
actually bound, not the preferred one. Part of the daemon (rust/backend).

## Owns

- The video listener and its token grants (`video.rs`).
- The site prefix and pool listeners and their tables (`site/`), the
  `git` child of a site open, and the bounds of a tracked link (`site/links.rs` `Bounds`).
- `proxy.connect` and its loopback allowlist (`proxy.rs`).

## Promises

- Every listener binds 127.0.0.1 and falls back to an ephemeral port when the preferred one is taken. URLs and the
  allowlist read the bound port (`bound_video_port`, `bound_prefix_port`, `pool_assigned_ports`, `bound_pluto_port`),
  never the preferred one.
- Pluto contributes only its current supervisor's READY grant to `allowed_proxy_ports`; after that owner releases the grant, a new proxy request cannot use it. Existing pipes and the lookup-to-connect race are not listener-identity proofs.
- Nothing is served that an op did not grant: video by token (`register_video`), a prefix site by nonce (`set_root`),
  a pool site by its per-open secret and then an HttpOnly cookie (`assign_pool_port`).
- The video, site and pool listeners are bound non-inheritable (`bind_page_listener`), so no child process holds one,
  and accept through `serve_own`: only this OS account's connections are served.
- Minting fails closed: `random_token` returns `None` rather than a weak token.
- `proxy.connect` dials only 127.0.0.1 ports in `allowed_proxy_ports`, with a 5 s connect bound, and logs a refused
  port once per streak.
- The video, site and pool servers keep a connection for the next request (HTTP/1.1), so a remote window's page costs
  one channel of its host's link per browser connection, not one per file, and no login of its own; a connection closes when its request says so, when a reply
  cannot be sent whole, or after 30 s with no whole request head or POST body, or with a 64 KiB reply write the client takes more than 30 s over (`read_request`, `read_body`, `IDLE_BOUND`, `WRITE_BOUND`).
- A slow file system is told, not bounded. Each wait of a request on the file system of a file the video, site and pool
  servers serve (the open, with the path's resolution, the length, the seek and each read of up to 64 KiB) goes on for as
  long as the file system takes, and the reply is then the one a prompt file system gives. All go through one function
  (`http.rs` `file_wait`): a wait that took longer than 30 s (`FILE_SLOW`) leaves one WARN line in the daemon's log once it
  has ended, with the file's full path, which wait it was and how long it took. Nothing is written while the wait is held,
  and the line is written on a blocking thread, so a log on the share that stalled holds no thread of the runtime for it. A
  held request keeps its connection, one blocking thread and its descriptors until the file system answers, also after its
  client has gone, so each reload of a page on a stalled share adds a browser's few. Limits: a wait that has not ended
  leaves no line, so a stall still going on is not told, and one that lasts until the daemon ends never is; each wait is
  timed alone, so four of 29 s leave no line; the close of a served file, which runs on a thread of the runtime, is not
  told, nor is a new connection that waits for its owner's check; and a line can name a file on a prompt file system when
  waits on another held every blocking thread the daemon has. Tests:
  `site/tests.rs` `a_slow_file_system_is_told_once_it_answers_and_the_reply_is_whole` and
  `held_requests_take_no_more_threads_or_descriptors_as_the_stall_goes_on` (Linux), and
  `http_keep_tests.rs::a_client_that_stops_reading_is_cut_at_the_write_bound` (a slow client is no such wait).
- A window's page channel ends when its host's link ends before the daemon's replies: the browser connection closes
  as on a down link (`pipe_one`, `Answer::LinkDown`), and while the link is down nothing is opened. A page already
  piped ends with the link too, even one whose browser stopped reading: its copies select on the link's end. The
  channel's open waits at most `LINK_REPLY_BOUND` (10 s), then fails `OpenError::TimedOut`, and the channel a late
  answer opens is closed.
- `proxy.connect` dials with tokio's `TcpSocket`, whose socket is not inheritable, so no child holds the connection
  (`dial_upstream`, `a_proxy_dial_is_not_inheritable`).
- A window's sites outlive its connections: `docs.open` keys them to the window, its hello's host and `instance`
  (`ClientGuard::site_owner`), so a redial keeps them, and they go when the roster forgets the window; a connection
  whose hello names no window has its sites go when it disconnects (`remove_root`; ADR 0029, 0.6.6 amendment). When
  every pool port is held, a new open takes the port of the window away longest, never a live window's
  (`assign_pool_port`, `Clients::away_sites`). A daemon restart ends every grant: the tables are memory only.
- A window keeps its last eight prefix sites (`SITES_PER_WINDOW`): opening a question's page leaves the queue page
  live. The ninth open evicts the oldest nonce; `remove_root` removes every nonce of the owner. The pool still keeps
  one site per owner, so opening a second pool site replaces the first.
- A window may hold more grants in the places a page fills in it, `DocsOpenReq.slot`: `home_base` (the page that
  fills the window) and `preview` (the pages in the preview pane, of which a window keeps more than one); `none`, the default, is an ordinary open. The slot is
  the grant's own (`Grant::place`, a type of pages' own with the wire's two slots and the Projects page's place), outside the eight (ordinary opens never evict it), and lasts as long as its window
  (`remove_root`). A slot open made for the same page, reply scope, shared right and site roots answers the grant held
  (a page with no reply scope has no entry to compare, so another page of the same site answers it too); any other
  mints a new one. Each open ends every other grant of its slot, whose URL then answers 404, with the page it framed (its embed
  grant), but for those it names in `DocsOpenReq.keeps` (`site::set_place_root`): the window says which of its pages it still uses, and
  the daemon counts none, so the two cannot disagree. A window that names none, as every one before 0.8 does, holds one. A page the
  window has let go of is served until its next open in that slot, or the window's end.
  The answer to an open of the preview's slot says how the page stands (`DocsOpenRes.stands`), so a window that keeps a page can ask again whether
  it is as it was loaded: the same URL and the same word. The word is a number of the grant's (`Grant::stands`), another once a file that was served there
  stands otherwise: the grant keeps the files served as a question's page does (`Grant::open`, below), the page's own among them, and the open looks at them again
  without reading one, the page's own first (`Grant::look`). The whole look has 1 s (`LOOK_BOUND`), on a thread of its own, since the window asks a computer for one page at a time and its next ask waits for the answer: past it the word is the one
  told before, so the page is kept, and what the look finds after that is told at the next ask. One look at the files beside the page runs at a time for a grant, and an ask that comes meanwhile answers at once, so a file system that does not
  answer holds one thread and no ask; while it does, a change of another file beside the page is not told, a change of the page's own is. What a script of the page reads by itself is not kept, by the browser's word `Sec-Fetch-Dest: empty` (`fetch`, `XMLHttpRequest`, an event source,
  also in a worker), since a page that reads live data would else be loaded anew at each return; WebKitGTK 2.52 and Chromium 134 send that header to `http://127.0.0.1`, as measured, and a request without
  it is kept. Where it cannot be told the page counts as changed, so it loads anew: past 256 files, where one was served in two states (a picture a page keeps asking
  for while it is written). Two pages of one site in two sessions share the grant, so a change of what one was loaded with
  loads the other anew too; a page the window has left is forgotten at the next one's open, where no other page of that grant is named. Limits: two writes of one length in one step of the file system's clock pass for one, and
  on Windows a file put in the place of one with its length and its last write passes for it. A slot's open takes its scope and
  right from `direct` and `shared` and is refused as any open is (`not_a_window`); the window asks `all` and `shared`
  for the home base and neither for the preview, which is also what lets an older daemon's home page answer. A slot
  rides the prefix server only (`root_relative_links` refuses a root-relative page: the pool mints its secret anew
  at each open), is confined as an ordinary open (`outside_workspace`) and is refused with a `sot-page:` path
  (`page_grant_in_slot`). An older daemon ignores the field and opens an ordinary grant, which eight later opens evict.
  An ordinary open of a path reached through a symbolic link is confined by the link's target, which is canonicalized
  before the check: a target under no registered workspace is `outside_workspace` whatever workspace holds the link,
  and one under another registered workspace is opened
  (`tests/page_channel.rs::a_page_through_a_link_is_confined_by_its_target`).
  Limits: only the window's own slot opens are kept by later opens. An ordinary open, which is what the home page's
  browser path makes today on every platform, is one of the eight and ends with the ninth later open; so does a page
  the home page asks the window to open with the `open` verb. A page inside the slot's site folder is the same grant,
  not another. Tests: `site/tests.rs::slot_tests` (`an_open_ends_the_slots_pages_the_window_does_not_name`, `a_replaced_slot_ends_the_page_it_framed`, and a change of reply scope alone ends the URL);
  `tests/site_root.rs` (`a_slot_open_after_the_sites_root_moves_serves_what_an_ordinary_open_serves`,
  `a_slot_open_keeps_the_url_of_the_same_page_and_ends_it_for_another_site`,
  `a_window_keeps_the_previews_pages_it_names_and_hears_when_a_file_has_changed`, also over the window's next connection,
  `a_page_stands_otherwise_once_a_picture_it_was_loaded_with_is_another`, `a_picture_whose_file_system_does_not_answer_holds_back_no_ask`); `tests/page_channel.rs`
  (`a_slot_open_asks_for_its_authority_as_any_open_does`, `a_page_grant_is_not_opened_in_a_slot`,
  `a_slot_open_of_a_root_relative_site_is_refused`, `a_slot_open_outside_every_session_folder_is_refused`).
- **The release's own Projects page** is granted by an op of its own, `projects.page` (`handle_release_page`), and by no
  `docs.open`. Its folder is `rust/backend/pages/projects` of the release, found by `resource_dir` (`SOT_RESOURCE_ROOT`,
  then the install's `repo/current`, then the checkout a daemon was built in), and nothing of a request is read, so no
  request names a path, a scope or a right. The page is the release's own code, as the daemon is, so every window that asks
  is given `index.html` on the rights listener with both rights, the reply scope `all` and the shared right, at that entry
  alone; its scripts and styles are served sandboxed as any other document of a grant with a right is. The grant is a plain
  site of that folder (`Site::plain`): a path above it, a file beside it and a link out of it are refused. It is confined
  to no workspace, since the caller names no file. A connection that is no window's is refused `not_a_window`; any daemon answers a window, and
  which one is asked is the window's to say. A window holds one such grant, in a place of its own (`Place::Projects`):
  asking again answers the URL held, also on the window's next connection; it is outside the eight; neither it nor the home
  base's grant ends the other, also where `[home] page` names a copy of the same page; and it ends with its window
  (`remove_root`) and with the daemon, or at an ask made after an install moved the release's folder, which mints a new one
  as a slot's open does. With no `index.html` to read the answer is `page_missing`, its words naming the file and saying to run the
  installer again; nothing is granted, and a grant already held stands. The other refusals are `docs.open`'s
  `rights_server_down` and `rng_unavailable`. An older window never asks, and the daemon does nothing for it. The page has a contract of its own,
  `rust/backend/pages/CLAUDE.md`: what it asks of its host, what each right is for and what it may never do. It comes with an install as
  one more tracked folder of the release's checkout. A change of it is tried with a daemon started with `SOT_RESOURCE_ROOT` naming
  a folder that holds only `rust/backend/pages/projects`, everything else coming from the install. The page's rule: the tracked files of its folder are exactly
  `index.html` and what it loads, each by a plain name; none holds an internet address or names a file that is not there; and `index.html`
  carries its content policy before its first load, letter for letter, which keeps a script written into a name from running in a page that
  can type into every session. Tests: `example_pages_tests.rs`
  (`the_shipped_page_loads_only_the_tracked_files_beside_it_and_nothing_from_an_internet_address`,
  `the_rule_of_the_shipped_page_names_each_kind_of_breach`, and `the_pages_worked_cases_pass`, which runs the page's own cases in node, found as
  the MathJax child finds it, and fails where there is none or one older than 14.8), `tests/page_channel.rs` (`the_release_page_is_granted_with_both_rights_and_no_path`,
  `the_release_page_is_refused_to_a_connection_of_no_window`) and `site/tests.rs::slot_tests`
  (`the_projects_page_keeps_its_url_beside_the_home_base_and_eight_opens`,
  `a_missing_release_page_is_refused_by_its_path_and_grants_nothing`).
- **The release's own Widgets page** (`rust/backend/pages/widgets`, `rust/backend/pages/CLAUDE.md`), which draws the window's Widgets drawer, is granted by
  `widgets.page` in the same way and by the same code (`RELEASE_PAGES`), in a place of its own (`Place::Widgets`), with the reply scope `all` at its entry and no shared right. Its three
  verbs are answered to an entry with that scope alone, else 403 `no_widgets_scope`, since an answer opens a session's files to its caller (`site/verbs.rs`, `widget_verb`):
  - `widgets {shown}` answers `{ok, host, now, sessions}`: this daemon's computer, its Unix second, by which the page reckons every age, and every session with widgets (`SessionWidgets`, wire guarantee 20), this daemon's and those of the
    other computers that the page's own window told (`Clients::declared_widgets` of the grant's owner), and, where the call says `shown`, as every session's does, also the one of that id, and each with the node it stands under (shared's `group_widgets`). It takes a polling slot.
  - `widget {row, name, page}` answers one of this daemon's rows' widgets whole, `{ok, widget, data, url | refused}` (rows' `whole`): `url` is the path on the caller's own origin of its picture, or at `page` of its page, and `refused` says why that cannot be shown, for a name that is no ready-made page which there are; 409 `no_widget` for none, and 503 for a widget that is there and cannot be read now: `in_a_write` where its file was caught in one, `folder_out` where its folder has not answered the last look. A read may wait on a drive that does not
    answer, so it has a slot class of its own (`widgets_in_flight`, 4): four that stall hold up no other verb. The slot is the ask's and not the read's, so it is free again after the verb's 5 s; the read then holds a thread alone, and few do, since a folder that is out is refused unread.
  - `goto {host, row, name}` for a widget of the list sends the window that opened the page, and no other, `goto_widget {host, workspace, name}`; 409 `no_widget` for one not listed.
- **A widget's page is a closed room.** `site::widget_room_path` gives the file of a session's folder an ordinary framed grant of that folder (`Framed::Widgets`, no right), confined as a question's page is
  (`Site::decision`), a ready-made page one of the release's `pages/widgets`. One room serves a folder for one calling page (`ROOMS_OF`), at most 32, the one asked for longest ago ending for the next; rooms are outside the window's
  eight, and end with the calling page's grant. Every response of a room carries `room_headers`: `sandbox allow-scripts`, so the document has an opaque origin, reads neither its parent nor any storage, and what it posts is refused as
  `Origin: null`; and a policy that lets it load that grant's own address, `data:` and `blob:`, inline scripts and styles, and nothing else: no other address, no form, no frame, no window. The address
  carries the file's last write (`?written=`), so a page written again is another address and a frame of it loads again. A room's HTML documents have `ROOM_SCRIPT` before any script of their own, right after their doctype (`after_doctype`), so that none can keep it from its work: at each press of a person's it
  tells the page around the document `{press: true}`, and the document takes the keys, whatever its page does with the press. Told `{keys: false}` by the page around it, it has every `focus()` of its page do nothing while the document has not got the keys, until a press or `{keys: true}`. Limits: a page may take the keys by its own `focus()` until then, and by a call that is none, such as a dialog's, also after; a page saved in UTF-16 has no such script, nor has one that leaves its room's HTML for a
  picture with a script in it; `.git` alone is refused below the folder, so a widget's page can read any other file of its own session's project, and send none of it anywhere but in the words of an `answer`, which
  a person reads before they send it; and a room's address, which its page can read, serves that folder's files to whoever on this computer's account asks for it while the drawer's window lives, as any grant does.
  Tests: `site/tests.rs`: `a_widgets_page_is_served_in_a_closed_room_of_its_folder`; `site/verbs_tests.rs`: `the_widgets_verbs_are_the_widgets_pages_alone_and_name_the_calling_page`, `stalled_reads_of_widgets_hold_up_one_another_alone`;
  `example_pages_tests.rs`: `the_widgets_page_and_the_pages_a_widget_may_name_load_only_what_ships_with_them`. A page that tries every way out was run by hand in WebKitGTK (2026-12-27): each was refused or heard by no one.
- An authenticated opener sets one entry's reply scope with `DocsOpenReq.direct`: `none` (the default), `row` with a
  workspace id, or `all`. A row request resolves an id or slug to the canonical workspace id and refuses a page outside
  that row's canonical project folder, or a row root holding the home folder, with a reason and no URL. The folder's
  index must also stay inside that row. An all-row grant retains ordinary docs confinement to a known workspace.
  Scope belongs to the entry's URL path (a folder URL and its index are the same entry), never the site tree, except in a
  grant that also has the shared right (below). A document
  or POST body cannot set or upgrade it. `states.reply_scope` reports `{scope: "none"}`, `{scope: "row", workspace_id}`
  or `{scope: "all"}` from the requesting capability and entry, even when an older frontend discarded the opener's field.
- Both rights, the reply scope and the shared right (below), belong to the entry document alone: the path the open
  named (a folder URL and its index are one entry). Every other document served under a grant that has either, inside the
  site folder or outside it, is served sandboxed, as an embed is, and has neither: every one of its responses carries
  `Content-Security-Policy: sandbox allow-scripts allow-downloads allow-popups allow-forms allow-modals` and
  `Access-Control-Allow-Origin: *` (`SANDBOX_HEADERS`; never `allow-same-origin`, `allow-top-navigation` or
  `allow-popups-to-escape-sandbox`), and the entry carries neither header. A grant with neither right has no entry and
  serves each of its documents plainly.
  The sandbox gives the document an opaque origin, so what it posts carries `Origin: null`, which the channel refuses
  before it reads a body (403 `forbidden`; also a no-cors `text/plain` post, from a frame or a popup of it too). Nothing
  exchanges: a link from the entry is served in place on the grant's own address, and a link back to the entry is the
  entry again with both rights. A POST elsewhere than the entry has scope `none`. The header gives back a download, a new
  tab, a form and a dialog, and the other header lets the document read what the page server answers it (`fetch`,
  module scripts, fonts), which it could read as a plain page. What stays lost to a sandboxed document: `localStorage`,
  `sessionStorage`, cookies and workers. Limits: the rights follow the entry document, whatever markup it takes in, so
  an entry must not insert another document's HTML into itself (a `fetch` of one, then `innerHTML`): that markup runs
  with the entry's rights. The entry also receives whatever a sandboxed page sends it (`window.name` across a
  navigation, a query or fragment, a `postMessage` from a frame or popup with origin `null`) and must not act on it.
  The prefix server holds two listeners, so a grant with a right is an origin of its own (`Grant::serves_on` picks the
  listener, `Grant::serve_at` the one decision of a document's sandbox and rights): a grant with a reply scope or the shared
  right is found on the rights listener, one with neither on the plain listener, and an embed on either, since it is
  asked for at its caller's address. A grant asked for on the other listener does not exist there: 404 at the nonce
  lookup, for every method. Every listener pages owns (the video listener, both prefix listeners, each pool port) answers
  a request only when its `Host` is literally `127.0.0.1:<port>`, at any
  port (a window's proxy listens on a port the system assigns, and the Host a browser sends through it names that one),
  and refuses any other Host, a missing or a repeated one included, with 421 and words of their own, for every method and
  before the nonce, secret or token is looked up (`http.rs` `is_loopback_host` and `refuse_other_host`, the one rule;
  `tests/page_channel.rs::a_page_listener_answers_only_a_host_that_is_a_literal_loopback_address`,
  `site/pool_auth_tests.rs::a_pool_port_answers_only_a_host_that_is_a_literal_loopback_address` and
  `video_serve_own_tests.rs::the_video_listener_answers_only_a_host_that_is_a_literal_loopback_address`).
  The verb check then compares `Origin` with `http://` plus that Host, so a name that reaches the port (`localhost`,
  `[::1]`, another spelling of the address, a name a page's author rebinds to `127.0.0.1`) is no origin that posts with an
  entry's rights. `docs.open` and a page grant's redemption answer the URL with the
  owning listener's bound port (`bound_prefix_port`; the rights listener prefers the port after the pool's, then an
  OS-assigned one, `rights_port`), asked before the grant is minted, and so does the `open` verb for a page grant.
  Every URL stays a literal `127.0.0.1` address and
  nothing is resolved, so another account cannot answer a page's address: it cannot bind `127.0.0.1` at a port this
  daemon holds, and no URL names `localhost` or `[::1]`. Both listeners are bound non-inheritable and accept through
  `serve_own`, and `allowed_proxy_ports` holds both, so a remote window arms its own listener for either port with no
  window change (`tests/page_channel.rs::the_page_proxy_reaches_the_rights_listener`; the window keys its listeners by
  host and daemon port, and a window of v0.7.5 or v0.7.6 runs the same `proxy_arms.rs` and `page_proxy.rs`). A daemon
  that cannot bind the rights listener says so in its log and serves plain pages; `docs.open` of a page with a reply
  scope or the shared right, and the `open` verb, then answer `rights_server_down` with words and mint no grant, and
  none is ever served on the plain port (a page grant's redemption fails with words should the listener be gone after
  the grant was minted; no test reaches either path). A browser gives two ports two origins, so a plain page that
  learns an entry's address (a sandboxed document sees its own `location.href` and `document.referrer`) posts with the
  plain port's `Origin` against the rights listener's `Host`, which the channel's origin check refuses before it reads a
  body, and on the plain port the entry's path is no grant. Tests, each red on the single listener before the change:
  `tests/page_channel.rs::docs_open_answers_a_grant_with_a_right_on_a_port_of_its_own`,
  `a_grant_is_found_only_on_its_own_listener` and the done test
  `a_plain_page_that_reads_the_entrys_address_cannot_post_with_its_rights`, and the Host rule's, red before it, named
  above. Limits: entries that hold a right still
  share one origin with each other, and a plain page that holds an entry's nonce can do nothing at the plain port. A page
  opened with a right is at a new port, so a page's saved browser data for the plain port is not seen there. A held
  rights port delays the daemon's start by 2.7 s (ten binds 300 ms apart) before the OS-assigned fallback. A browser's
  origin outlives its listener: after an OS-assigned fallback or a window's restart (its proxy ports are assigned by
  the system), a port that served plain pages can serve entries, and a plain tab still open at it is then same-origin
  with them. An entry carries no `frame-ancestors`, so a plain page that holds its nonce can frame it and draw over its
  buttons.
  `/<nonce>/<entry>/` serves the entry's file sandboxed with no rights, and `/<nonce>` is the entry with both rights while
  its relative assets miss. A page on a pool port is given neither right: `docs.open` refuses a reply scope or the shared right for a page
  with root-relative links, code `rights_need_relative_urls`, in words that say to use relative paths such as
  `assets/app.js`, because a pool port's cookie is held by every page the port served before.
  A reply from an entry with no scope is refused, 403 `no_reply_scope`, with words naming how to open the page with a
  scope; no reply is offered to the window's bar, where answers waited unseen and were lost (the maintainer,
  2026-10-27). A reply from a scoped entry needs no window: a `row` scope naming any other row's handle is refused `403 out_of_scope`; otherwise rows' direct delivery
  (`PageVerbs::with_direct`) types it at once or holds it, and the POST answers `200 {ok, receipt}`, the receipt being
  `{request_id, workspace_id, handle, outcome, detail}` with `outcome` `sent`, `held`, `refused` or `unknown`. Rows is told
  whether the reply answers the row's question: one from the Widgets page does not, which its grant's place says
  (`Capability::is_widgets_page`), whatever its request says, and one from any other page does. Such a page may say which
  question, as the Queue's does, in the member `question`: the start of its text and its options as `states` gave them, put together by the page's contract ("The same question"), 300 characters (code points) or all of
  a shorter one, and empty for a card that shows no question. Rows refuses the answer as `question_changed` where the session asks another, or none, and an empty one where it asks any; without the member, or with a null, it is for the
  question that stands as it comes, and one that is no text is 400 `bad_request`. No line of the log has it. The page
  may name its `request_id` (1 to 64 of `A-Za-z0-9-_`); a repeated id answers its receipt again and types nothing.
  A scoped reply's deadline is 15 s (every other verb's is 5 s); a page that misses it reads the outcome from `states.replies`, rows' newest
  receipts (memory only: after a daemon restart a held reply has none, and its page shows unknown). Every `reply` POST
  logs one INFO line (target `page_reply`, "page reply answered": the handle, the entry's scope, the status, the request's id (the page's
  own, also of a reply refused before its delivery or past its deadline, else the one that delivery gave) and what became of it, the receipt's outcome or the refusal's code), so an answer that never landed can be found. The answer's words are
  not in it, since they may quote what stands in the session's box (server's guarantee 15)
  (`site/verbs_tests.rs::a_scoped_reply_is_delivered_directly_and_a_row_scope_answers_only_its_row`).
  A selection in the window's preview follows agents' `selection.set` contract separately from page replies.
  For Windows Codex a `held` selection is already in the prompt hook's file. A `shared` answer for text
  or a drawing requires a binding from the current Ready run. Neither answer creates a page receipt.
- A window may also set `DocsOpenReq.shared`, the right to the shared-workspace page verbs (false when absent, so an
  older window grants none; independent of `direct`). It names a page the person chose, not the person's presence (the one page that has the right without the
  person's choice is the release's own Projects page, by the daemon's word, above): the
  window asks it only for the page `[home] page` names in its `settings.toml` (a `docs` command for any other page is
  refused in the window with words naming the setting, and nothing is sent), and `docs.open` refuses it from a connection
  that is not a window's (`not_a_window`; the role is the connection's own declaration, so this is attribution among one
  account's programs, and anything that can write the account's files can change the setting: the account boundary
  stated below). Only the prefix server serves it: a page with root-relative links is refused (see the reply scope
  above). Like the reply scope, the right belongs to the entry document alone, so the home page's map, the entry, has
  both and its other documents (the project page, a page of its site folder, a share it links to) have neither and are
  sandboxed as above; the window's own later opens, which replace only the slot, never end the grant.
  A document of any other grant, an embedded or an opened question page included,
  never has it, and nothing a page sends (a body, a query) sets or raises it. `states.shared` reports it for the
  requesting document, and the page channel hands it to the verbs beside the reply scope as a plain bool (`site/mod.rs`
  to `PageVerbs::serve` and `dispatch`). Confinement is `docs.open`'s, unchanged: a page outside every known workspace is
  refused whether or not it asks for the right. The shared verbs below, and `select`, check it. Limits the home page keeps: every entry that holds a right shares one origin (the rights listener's) with
  every other, so a page holding the right opens other pages only through the `open` verb, never `window.open` (an
  opened page would hold `opener`), and keeps its own URL, which holds its nonce, out of storage that other entries
  with a right read. A page the person opens plainly is at the plain port, another origin, and shares none of its storage
  or its scripts' reach, but cookies ignore ports: every page at `127.0.0.1` reads and sets a cookie any other can, so
  an entry keeps neither its URL nor its nonce in a cookie and acts on no cookie it reads.
- Four verbs read and change the person's shared workspace records: `shared.read` (with an optional `after`, a
  revision), `shared.projects` (an optional `after` too: the project tree, answered as the window's op of the same name
  answers it, the suggestions included), `shared.change` (`sets`, a list) and `shared.dismiss` (`change_id`). Pages does not hold the work: the
  server gives `PageVerbs`, by `with_shared`, one optional capability, `SharedOps`, of four operations, each taking the
  request's decoded fields and returning the answer's JSON (`ok` included) or a `SharedRefusal`: a `SharedCode`, the
  closed set `bad_change` and `bad_request` (400), `not_joined` and `outbox_full` (409) and `handler_error` (500, `Fault`:
  the store could not be written or did not answer), with words. A page set without the capability (a test's) answers each
  verb from a document with the right 409 `not_joined` with words saying so; the daemon always gives it, and its
  operations answer `not_joined` themselves while nothing is joined, with words naming `sotd shared join`
  (`rust/shared/CLAUDE.md`, guarantees 15 to 19, and `tests/page_channel.rs`
  `a_daemon_that_has_joined_nothing_answers_the_shared_verbs_not_joined_naming_the_command`). After the
  checks every verb passes (the site's capability, Origin, a live grant), a shared verb from a document without the right
  answers 403 `no_shared_scope`, its words (`NO_SHARED_SCOPE`, `select`'s too) naming the two pages the verbs answer, the
  release's Projects page and the page the home page setting (`[home] page`) names, and calls nothing. A request pages can see is wrong calls nothing: `shared.dismiss` without a non-empty
  `change_id` and a non-numeric `after` (of `shared.read` or `shared.projects`) answer 400 `bad_request`, and a `shared.change` whose `sets` is not a list 400
  `bad_change`; the sets' count and contents are the operation's to judge. An operation's refusal keeps its words.
  Each operation may block, so it runs on a blocking thread that keeps the verb's slot until it ends, as `states` does,
  and must bound its own waits: a stalled operation holds its slot until it returns. `shared.read` and `shared.projects` take a polling
  slot, shared with `states`, so four stalled reads also refuse `states` to every page of the daemon; `shared.change`
  and `shared.dismiss` take action slots, so four stalled changes leave reads answering and four stalled reads leave
  changes answering. As `reply` does, a change or a dismissal checks the grant before its operation and answers what the
  operation made, even if the grant ended meanwhile, so a change made is never answered as refused; a read (`shared.read` or `shared.projects`) is checked
  again before its answer, and a grant that ended is answered 403 `forbidden`. Every verb but `reply` has the 5 s
  `HANDLER_BOUND`: a shared change or dismissal past it answers 503 `handler_timeout` with words saying it may still
  be made, so the page must not send it again but read and look in `waiting` and `refused`; a read's words say to read
  again. Tests (`site/verbs_tests.rs`): `the_shared_projects_verb_passes_after_and_takes_a_polling_slot`, and `tests/page_channel.rs::the_shared_projects_verb_needs_the_shared_right_and_says_not_joined`. A JSON answer, a shared read's whole view included, is written in `READ_CHUNK` pieces, each under the 30 s write bound, as a file is.
- The verb `select`, `{node?, open?}`, moves the project tree of the window that opened the page and is a power of the shared
  right: a document without it is refused 403 `no_shared_scope` first, as a shared verb is, and calls nothing. Then the
  fields: `node`, when present and not null, must be text and `open`, when present and not null, true or false, else 400
  `bad_request` with words naming the field; an absent `node` is sent as `""` and an absent `open` as `false`. It takes an
  action slot and goes by `goto`'s route: the window command `projects_select {node, open}` to the owner's newest live named
  connection (`PageVerbs.window`), by its serial alone, so no other window hears it; 202, or 503 `window_gone` when none is
  live. It needs no shared operation, so a daemon without them still sends it. A home page and the
  release's Projects page are the entries of two grants of one window: both poll the hub within the same four polling slots, and
  a `select` from either goes to that window, which applies it while its overview shows. Tests: `site/verbs_tests.rs::a_select_needs_the_shared_right_and_well_formed_fields`,
  `a_select_with_no_window_is_window_gone` and `tests/page_channel.rs::a_select_reaches_only_the_window_that_opened_the_page`.
- A site's POST channel admits a live site capability first (prefix nonce or explicit pool secret), then requires
  `Origin` to equal `http://` plus the request's own `Host`. Missing, null, repeated or foreign origins are refused
  with 403 `forbidden`; a missing nonce is a file 404. No command runs before these checks. GET and HEAD remain files;
  all other methods, OPTIONS included, answer 405 (after the Host rule above). Remote proxies preserve the browser's Host and Origin, so a window's
  local proxy port needs no daemon-side mapping.
- Pool POSTs require the per-open `?secret=` explicitly; cookies authorize only file GET/HEAD. A page posts to
  `location.pathname + location.search`, retaining the secret of its own open. Reassignment replaces the secret,
  so a surviving old tab cannot act for the new owner even when the browser sends the new tab's cookie. The captured
  owner and nonce/secret are checked again after blocking work, before returning states or sending a command.
  POSTs never set a file cookie, so an earlier grant's slow verb cannot overwrite a newer document's cookie.
- A POST body requires one valid `Content-Length`, at most 4 KiB (64 KiB when the document holds the shared right and
  `PageVerbs` has the shared operations: the verb is not known until the body is read, so the cap follows the right and
  the capability, and the four body readers hold at most 256 KiB of raw bytes; a parsed body is larger, a JSON value
  taking 32 bytes, so about 1 MiB for a 64 KiB body of numbers, held by each of the eight handler slots, `sets` moved
  to the operation and kept until it returns), read within 30 s (`IDLE_BOUND`). Missing or invalid
  lengths and transfer encoding answer 411; oversize answers 413; an incomplete body answers 400, a timed-out body
  408. These refusals close the connection. A consumed body leaves the connection open unless requested closed,
  including after a bad JSON object or verb. Verb answers are JSON with `Cache-Control: no-store`: success has
  `ok: true`, refusal has `error` and `code`.
- One `PageVerbs` supplies three bounded budgets shared by all prefix and pool listeners: four POST body readers,
  four polling handlers (`states`, `shared.read`, `shared.projects`) and four action handlers (`goto`, `open`, `reply`, `select`, `shared.change`, `shared.dismiss`), each `MAX_IN_FLIGHT`. The body
  reader releases its slot once it has consumed the bounded body, before the decoded verb takes its own handler
  slot. Excess work answers 503 `server_busy`: a body admission refusal closes without reading, while a handler
  admission refusal has consumed its body and keeps the connection unless requested closed. A handler waits at most
  5 s (`HANDLER_BOUND`), then answers 503 `handler_timeout`. Blocking work retains its own class's slot until it
  actually ends, including after that answer; no late command is sent. Four stalled actions never spend a polling
  slot, and four stalled polls never spend an action slot. A stalled registry can occupy all four polling slots
  indefinitely; new polls are then refused, while action capacity and file requests remain independent.
- `states` returns this daemon's registry sessions, including sessions outside rows, then each session a connected
  window's computer declared that the registry does not hold, sorted by handle. Foreign and unknown-host registry
  entries are omitted. A declared session carries its computer as `host` and no row, options or page, so its card is
  read only and its answer is given on that computer; a computer whose window is not connected declares nothing, and
  such a session has no card. Each entry carries `project` (`{workspace, node}`), `widgets` and `widget` (wire guarantee 20) when its
  session has them and no key when it has none: a declared session's are copied from its declaration, and a session
  of this daemon's gets the project its row keeps (set by `workspace.place`, rows' contract) and, while it runs, the widgets of its folder (rows' contract, Widgets),
  `widget` being one of them that is no image and no page (`one_widget`), for a page that draws one. A session of another computer has its widgets here only while a window is
  connected to both computers, which copies that daemon's list entry into its declaration (fe-ui's contract), and as late
  as that list and declaration: at most about 3 s of the daemon's looks and the two round trips after the write. The tests
  are `a_declared_sessions_project_and_widgets_are_on_its_states_entry_and_the_keys_are_absent_when_none`,
  `a_session_of_this_daemon_has_the_project_its_row_keeps` and rows' `the_sessions_of_a_folder_show_its_widgets_while_they_run`. Rows owns the question parsing and the binding to a local row. States needs no live
  window. An unreadable, missing or malformed registry (including a missing/non-object `agents`) answers JSON
  500 `handler_error`, never a successful empty queue. `goto` resolves a handle fresh and sends
  `goto_workspace {workspace}`. `open` takes only the handle and reads the question's `Page:` fresh. Its absolute
  page must canonicalize under that row's canonical project root, which must not hold the home folder. It grants a
  prefix site with that canonical row's reply scope, rooted at that row (no git link authority or widened URL root), then sends `docs {workspace,
  path: "sot-page:<nonce>/<relative>"}`. `docs.open` redeems only the requesting owner's live grant, returning its
  existing URL through the usual remote proxy route, without interpreting the path under any other workspace.
  The open verb grants only the target row, whatever the opener's scope or POST fields; redemption preserves that
  existing grant even if its request asks for a wider scope. `open` with `embed: true` (since 2026-10-27, for a page
  that shows a row's question page in a frame) takes the same checks (`not_a_row`, `no_page`, `page_outside`), sends
  the window nothing and answers `200 {ok, url}`: `url` is the path `/<nonce>/<relative>` of an ordinary grant (no
  reply scope, no shared right) on the prefix server, which the calling page's own origin resolves,
  locally and through a remote window's proxy. Every response of an embed grant carries
  `Content-Security-Policy: sandbox allow-scripts` (no `allow-same-origin`), so the framed document has an opaque origin:
  it cannot read `parent`, and its own POSTs carry `Origin: null`, which the channel refuses, so a framed page calls no
  verb, neither with its own grant nor with its parent's. Each calling page holds one embed, outside its window's eight
  (`site::embed_grant_path`, `EMBED_OF`). The next one it is given ends it, and so does the end of the calling page's own grant (`end_grant`), and nothing else
  does: its URL goes on answering, with the page and the files beside it as they are at each request, once the question is over, while the session
  asks about another page, however many pages are opened since, and once the session is closed (`site/tests.rs::a_framed_page_outlives_eight_later_opens_and_ends_with_the_page_that_shows_it`,
  `tests/page_channel.rs::a_decision_page_being_read_goes_on_answering_until_the_queue_opens_another`). An `open` that is refused leaves it. The Queue asks for no end when the
  person closes the page, so the last one is held until then. A pool page (its own origin) is answered `409 embed_unsupported`.
  Such an `open` may carry `shown`, the address the calling page shows, as `open` answered it. Where that is the embed it holds, the question's page is that same file of that same folder, and every file asked for
  there stands as it did, the answer is `200 {ok, same: true}`: nothing is granted and that address goes on answering. Else it is a new address with no word of why, and so it is for an older page, which sends no `shown`.
  The grant keeps each path asked for, whatever asked for it, with the length, the last write, the last change and the identity of its file (`site/links.rs` `Stamp`) as it was opened, before a byte of it was sent (`Grant::open`), so a file replaced or
  written while it is sent stands otherwise later. A path with no file to serve is kept as one, and a file there now is a change. No file is read for it. A new address too: where a file was changed in the 2 s before it was served, since a file system may keep its times in steps that long and a second
  write in one step leaves them as they are; where a path was found in two states; past 256 paths (`SERVED_FILES`); and where the files cannot all be looked at in 2 s. Limits: what a page loads from another address is not looked at; Windows tells of no change but the write, so a file put there in the place of
  one with its length and last write passes for it; and on a drive that keeps its times in steps and whose clock is behind this computer's, so does a second write in one step
  (`tests/page_channel.rs::an_open_that_names_the_address_shown_is_told_whether_what_was_served_there_changed`, `site/tests.rs::a_file_replaced_while_it_is_sent_is_not_as_it_was_served`). Nothing forbids framing; the header isolates the frame
  (`tests/page_channel.rs::an_embedded_question_page_is_on_the_callers_origin_and_one_per_caller`, which posts with `Origin: null` at
  the frame's address and at its caller's). An embed's HTML documents, and nothing else that is served, end with one script (`site::SCROLL_SCRIPT`), since
  the page that frames one cannot scroll a document of another origin and keeps the keys for the answer: on the message `{type: "sot-scroll", by: "line" | "page",
  dir: 1 | -1}` from the frame's parent alone it scrolls the document smoothly by a line of its text or half of what shows, messages less than 400 ms apart adding up. It posts one message of its own, 150 ms after a scroll's last step, to a parent at the document's own address and to no other: `{type: "sot-place", near, by, top}`, where the reader is: the text of the last heading
  whose top is at or above the frame's (at most 200 characters, `""` for none), the pixels from that heading's top to the frame's, and the pixels from the document's top. No other text of the page goes out by it. The same message from the frame's parent puts the reader there at once, in a page written anew too: at that heading plus `by`, where several headings
  have its text at the one nearest to `top`, and at `top` where none has. A message of another shape is passed over. The document's own scripts can post the like, so the page around it takes a place for the frame's word about itself and for nothing else. A widget's room has none of this (its own script is `ROOM_SCRIPT`). The headers are
  those of every embed. The bytes follow the document's own, so its doctype, text and scripts stand; the length counts them and a range is
  answered with the whole document. Not scrolled so: a picture, plain text, a document whose own policy refuses an inline script, one that scrolls an element of its own, and one saved
  in UTF-16, which is served as it is (`site/tests.rs::only_an_embeds_html_document_ends_with_the_scroll_script`; the scroll itself was seen in WebKitGTK, and in
  WebView2 by no one; the place is checked by hand in headless Chrome, `rust/backend/pages/tests/frame-check.mjs`, and was seen in WebKitGTK). The release's own Projects page shows a card's decision page so, in one frame that is
  sandboxed too, and its content policy frames its own origin alone (`frame-src 'self'`, `example_pages_tests.rs`). On Unix a decision site holds the row's `PinnedDir` from preparation through the grant's lifetime, after checking
  that its identity matches the row's original folder. Every file request refuses a changed base identity and opens
  each component with `openat` from the borrowed pin descriptor (`AsFd`), never by reopening the base pathname.
  This works on Linux and macOS, even if the row or an ancestor is replaced between the check and the final open;
  links below the pin are not followed. `.git` and `..` remain refused. An extra caller-supplied path grants nothing.
- Windows keeps the existing canonicalize-then-`File::open` path. A file or intermediate folder replaced between
  those steps can escape confinement; this landing does not close that race. Platform's stated directory-pin gap
  ([guarantee 10](../../../platform/CLAUDE.md#guarantees)) accepts an ordinary file on Windows, and the pin supplies
  no Windows handle-relative descendant open. The Unix descriptor walk above makes no Windows guarantee.
- Decision pages must use relative asset and navigation paths, such as `assets/app.js`. Root-relative paths such as
  `/assets/app.js` escape the prefix nonce and normally answer 404: decision grants do not support them. This limit
  applies to decision grants; ordinary `docs.open` retains its existing pool routing.
- A page command goes by target serial to the owner's newest live named frontend (`PageVerbs.window`), never the
  window in use. Go-to and open answer 202; no live window answers 503 `window_gone` and sends nothing. No local row
  answers 409 `not_a_row` (a known foreign entry names its daemon); no question page answers 409 `no_page`; an outside,
  relative or unresolvable page answers 403 `page_outside`. Unknown or malformed verbs answer 400 `bad_request`. A blocking handler failure is logged and answers JSON 500 `handler_error`, keeping the
  consumed connection available for the next request. `reply {handle, text, question}` resolves the handle with the same local/foreign rule, then calls wire's `page_reply::line`.
  Invalid text answers 400 `bad_text`, naming the refusal; valid text from a scoped entry goes to rows' direct delivery
  (above), and from an unscoped one answers 403 `no_reply_scope`. No page command offers a reply any more: the window's
  reply bar (fe-ui) is reached by nothing this daemon sends, and `fe.command.send` still refuses the reserved command.
- A quarto render starts through `Signal::spawn` and is always given the daemon's julia as `QUARTO_JULIA`, an
  inherited one overridden, and a refusal by the resolver fails the render (`run_quarto`), `--no-execute` or not,
  since quarto runs `QUARTO_JULIA` for an `engine: julia` document even then; so a host without julia renders no
  document through quarto. A document in a place of a project is not rendered (`place_read_only`, files' contract), since a render writes beside it. The site's `git` child runs through `Signal::spawn_std` (`run_git`).
- A `quarto render`, `--no-execute` or not, ends within 30 min (`QUARTO_RUN_BOUND`: Quarto 1.9 starts its Julia engine either way, and installs it on a first use), its tree killed and the error (and the warn in the log) naming the bound and the last five lines it wrote to stderr; one render of a document runs at a time; each render writes its own output file.
- A window's relay page proxy opens the same generated relay endpoint as its control connection, with a handoff hello and proxy.connect before the existing byte splice.
- A remote window serves a page a daemon op returned (`docs.open`, `video.open`, `pluto.open`) on a loopback port the
  OS assigns it, one per host and daemon port, and opens the URL with only the port replaced; `proxy.connect` names the
  daemon's port (`bind_proxy_listener`, `with_loopback_port`, `PageListener`, `armed_url`). A URL user code announced
  or `open_url` named keeps the daemon's number and is refused when that number is taken (`PageSource`; ADR 0035,
  PAGE-PORT update).
- A loopback port a REPL child's `browser` frame announces is dialable through `proxy.connect` only after the REPL's
  grant is applied and answered, for that child's life: the table holds, per row, the newest child generation that has
  announced and its ports, refuses an event of an older generation (`PortRefused::Stale`) and drops an older child's
  ports when a newer one's first event arrives; it keeps at most 16 ports a row and one empty entry per row until the
  daemon ends (`PagesGrants`, which the server installs through `sidecars::ports::install`; sidecars' R6).
- `.git` and `..` are never served, and a link is followed only when git tracks it, its target is written as an
  absolute real path under a mount folder (outside the repository; the home folder and the repository by folded names), and the file, reached by its written names with no symlink below the link, lies under `/mnt`, `/media` or `/Volumes`, outside the
  home folder, with no hidden part below that folder (`site/` `resolve_and_open`, `Bounds`).
- `docs.open` serves a file, or a folder's `index.html`, from the outermost folder holding an `index.html` between it
  and the top of its repository or the workspace root, else from its own folder. No site root holds the home folder:
  a page whose own folder does is refused (`find_site_root`).
- Rust video opens, preview bounds and HTTP MIME decisions use sot_protocol::video_path::video_mime; leading-dot filenames follow the existing Julia suffix contract.

## Connections

Each connection is one row of docs/integration.md, owned by its provider. Provides: `video.open`, `docs.open`, `projects.page`, `widgets.page`,
`quarto.open`, `quarto_render_error`, `proxy.connect`, `ensure_proxy_for_url`, `pipe_one`, `PagesGrants`,
`is_servable_video`, `start_page_servers`, `PageVerbs`, `PageRow`, `PageOption`, `RowRef`, `remove_root`, `loopback_port_from_url`, `with_loopback_port`,
`rust/protocol/src/page_url.rs`. Uses wire's `page_reply::line` for reply offers.
Uses: `LinkHandle` (topology's link), `proxy.connect`, `handle_connection`, `handle_proxy_connect`, `sot_protocol::pipe::pipe_bidirectional`, `sot_protocol::reply::reject`,
`site_owner` and `away_sites` (the window's key and the windows away, given to `handle_docs_open` as arguments),
the server-built `PageVerbs` closures (states, handle lookup, window lookup and the fe-command bus), Unix
`sot_platform::host::{PinnedDir, dir_identity}` (`AsFd` for the pin's borrowed descriptor), `Signal::spawn`, `Signal::spawn_std`, `Contained`, `ContainedStd`, `Signal`, `sot_containment::process`, `resolve_bin`,
`sot_state_dir`, `host_name`, `state_dir_hash`, `bound_pluto_port`, `allowed_proxy_ports`, `lane_dial`, `ResolvedDial`, `sot_protocol::video_path::video_mime`.

## Folders

- `site/`: the static-site server: grant tables, listeners, the request and the link rule.

Elsewhere: rust/frontend/src/pages.rs (the window's page proxy).

## Files

- `http.rs`: the request and response code both loopback servers share: request heads and persistent connections,
  the bounded POST body, content types, single ranges, file bodies and the one wait on their file system, plain and
  JSON replies.
- `mod.rs`: declares the folder's modules, `start_page_servers`, which binds the listeners at boot, and `bind_page_listener`, the one bind of a page listener.
  It also holds `random_token`, the one minter of video tokens, site nonces and pool secrets.
- `ops.rs`: video.open, docs.open (and its site-root walk), projects.page and widgets.page, quarto.open and its render-failure text.
- `ops_error_tests.rs`: direct cross-platform tables for Quarto failure selection, bounded ERROR retention and transport guidance; one Unix real-handler flood stand-in through the shared `test_isolated::run_isolated` owner checks reply code, no blob, one render, partial-HTML removal and the real writer/decoder boundary.
- `proxy.rs`: `proxy.connect`, the loopback allowlist, the browser-port table and its receiver (`PagesGrants`).
- `site/`: the static-site server (own page).
- `site/verbs.rs`: the page channel and its server-supplied capabilities (four, and the optional shared operations); it reads no row registry or roster.
- `site/grant.rs`: a grant's entry, its place in its window, its reply scope and shared right at that entry alone, and which documents are sandboxed.

Page channel tests: `tests/page_channel.rs` drives a real daemon, `docs.open`, separate windows and their redials,
HTTP capability/Origin checks, states, go-to, page containment, site retention and persistent bodies. The bounded
body deadline is `http_keep_tests.rs::a_body_dripped_past_the_bound_is_refused_at_the_bound`; complete owner cleanup
is `site/tests.rs::an_owner_keeps_eight_prefix_sites_and_removes_them_together`. The browser-origin done test remains
a by-hand check on local and remote windows. A page cannot act on another daemon's rows; a session outside any row
has states but no go-to, open or reply. The page channel's trust boundary is **this OS account**, the same as every other
daemon operation (the maintainer's decision, 2026-10-25). A same-account process holding a site capability can call its verbs; possession and matching Host/Origin do
not authenticate that process as the originating document. Other accounts are refused by `serve_own`.
`site/verbs_tests.rs` observes capability calls and commands on denied requests and JSON failure recovery on one
connection. `tests/page_channel.rs::page_verbs_work_through_the_page_proxy_with_the_windows_local_origin` drives the
real `proxy.connect` pipe with browser-facing Host and Origin values different from the daemon's port.
The round-two regressions are `a_reassigned_pool_port_refuses_the_old_document_with_the_new_cookie`,
`a_decision_page_replaced_after_the_verb_cannot_escape_its_row`, and
`a_registry_failure_is_visible_and_recovers_on_the_next_read` in `tests/page_channel.rs`, and
`page_work_is_limited_and_a_timeout_keeps_its_slot_until_the_worker_ends` in `site/verbs_tests.rs`.
`site/verbs_tests.rs::an_expired_grant_cannot_finish_a_verb_that_was_already_reading` expires a grant while its
registry read is held, then observes refusal when that read ends.
`tests/site_windows.rs::a_window_that_redials_keeps_its_pages` checks redial retention through the ninth prefix open.
`tests/page_channel.rs::a_decision_grant_refuses_a_row_folder_replaced_after_the_grant` replaces the granted row
with a link and then another directory at the same pathname (Unix).
`site/links_case_tests.rs::a_decision_file_open_uses_the_pin_after_a_row_or_ancestor_swap` swaps the base or its
ancestor after the identity check and observes the real final-open walker still reading the original row's bytes.
`site/verbs_tests.rs::polling_has_its_own_bounded_budget_and_does_not_block_actions` covers the polling budget;
the existing worker-deadline case now holds four actions and observes successful polls before and after timeout.
`site/verbs_tests.rs::incomplete_bodies_have_a_bounded_budget_that_releases_on_eof` covers the shared body readers.
- `video.rs`: the video listener, its token grants and the request handler.

## Start here

`proxy.rs` `allowed_proxy_ports` for what a remote window may reach; `video.rs` `serve_request` for a served request.

Reply behavior: `tests/page_channel.rs::a_reply_with_hostile_text_is_refused_and_opens_no_bar` observes `bad_text`,
then `no_reply_scope` for valid lines from an unscoped page, and no command to any window;
`a_handle_that_binds_no_row_here_is_refused` includes replies and named foreign-daemon refusals.
`tests/comm_wake.rs::a_page_reply_post_types_nothing` observes the refusal, no offer and no pane input for three seconds
on a free stub-agent row.
Landing A's scope proofs in `tests/page_channel.rs`: `states_reports_the_entry_scope_with_a_canonical_row_id`,
`a_direct_row_open_refuses_a_page_in_another_known_workspace`, `the_open_verb_always_grants_the_targets_row_and_never_all`,
`a_document_other_than_the_entry_of_a_scoped_grant_is_sandboxed_with_no_scope`, and
`a_post_cannot_change_scope_and_an_unscoped_reply_is_refused`. The shared right's proofs in the same file:
`states_reports_the_shared_right_of_the_grant_and_an_ordinary_open_has_none`,
`a_document_other_than_the_entry_of_a_shared_grant_has_neither_right_and_the_entry_keeps_both`,
`the_home_pages_entry_keeps_its_address_and_both_rights_while_its_other_documents_have_neither`,
`the_shared_right_is_refused_to_a_connection_of_no_window_and_to_a_pool_page`, `a_root_relative_page_is_refused_a_reply_scope_with_words_that_say_what_to_do` and
`a_post_cannot_set_the_shared_right_and_a_page_it_opens_or_embeds_has_none`, and in `site/links_case_tests.rs`
`only_the_entry_of_a_shared_grant_has_its_rights_and_every_other_document_is_sandboxed` (which also holds the refused
`Origin: null` post and the sandbox headers); the window's side is
`persist/settings_tests.rs::the_shared_right_goes_only_to_the_home_page_the_settings_name` and the native fixture
`result_target_uses_host_and_listed_identity`. The shared verbs' proofs in
`site/verbs_tests.rs`: `the_shared_verbs_need_the_right_and_the_operations_and_pass_their_fields`,
`a_refusal_from_a_shared_operation_keeps_its_code_and_words_and_takes_its_status`,
`a_shared_document_may_post_64_kib_and_any_other_only_4_kib`,
`stalled_shared_changes_do_not_stop_reads_and_stalled_reads_do_not_stop_changes`,
`a_grant_that_ends_during_a_shared_operation_hears_a_change_but_not_a_read`,
`a_shared_change_past_its_deadline_says_it_may_still_be_made` and
`only_a_reply_gets_the_longer_deadline_on_a_grant_with_a_reply_scope`, and in `http_keep_tests.rs`
`a_large_json_answer_is_written_in_pieces_under_the_write_bound`. Direct delivery: `site/verbs_tests.rs::
a_scoped_reply_is_delivered_directly_and_a_row_scope_answers_only_its_row`.
