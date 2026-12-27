# rust/backend/src/files: files (charter)

## Idea
The daemon reads and writes a workspace's files for its clients, confined to that workspace's root: the Files tree, the
editor's file reads and saves, the `.concept/` annotation store and the watcher that tells clients a file changed. It
shuttles bytes and versions; what a file means (previews, frontmatter, ASTs) is the kernel's and the client's.

## Owns
Per workspace row (built in `rows/workspace.rs`):
- a `FilesMode` (tree.rs): the root and the `show_hidden` flag;
- a `ConceptStore` (concept.rs) over `<root>/.concept`;
- a `Watcher` (watcher.rs), only while a connection shows the row, which holds it: non-recursive watches, up to a budget;
- `<root>/.sot-trash/` (io.rs), the fallback trash;
- `<root>/.sot/captures/` (preview/ink.rs `compose`, preview/crop.rs `crop_to_captures`): those two write only through `FilesMode::write` and its twin `FilesMode::write_then`.

## Promises
- Node ids are `files:<rel>` with `/` on every OS; an id holding `..` or an absolute path is refused
  (`FilesMode::path_to_node_id`, `compose_node_path`).
- A folder's listing (`tree.root`, `tree.children`) is bounded in size and in time. Its rows, folders first and by name, take
  at most three quarters of a frame's envelope (`LISTING_BYTES`; about 5,000 entries of ordinary names), and where there are
  more a last row says how many are left out and after which name, its id no node's, so a window of any age draws it and
  nothing opens it (`tree_tests.rs`: `a_folder_larger_than_a_frame_is_listed_in_part_and_says_what_is_left_out`). The folder is
  read on a blocking thread and waited for 10 s, then answered in words (`tree_ops_tests.rs`:
  `a_folder_that_does_not_answer_is_given_up_at_the_bound`), off the connection's loop (server's guarantee 10). Limits: nothing
  lists what was left out; a folder that never answers keeps a thread for each time it was asked.
- Reads follow links (`node_id_to_path`). `file.write` writes through `FilesMode::write`, beneath the root and
  following no link: a save at a name that is a link, or through a link at a folder of its path, wherever the link
  leads, is refused `bad_node_id` and writes nothing. Its version check runs first, through the read resolver, so a
  stale version at a folder link answers `conflict`; a link at the name itself is refused before any version check, and
  a save is refused when the caller's version differs from the FNV-1a 64 of the bytes on disk (`content_version`). On
  Windows a save replaces a file another program holds open with delete sharing (an open handle; the open keeps the
  old file) and fails after `write_beneath`'s retry window when it does not (platform guarantee 17's tests). `dir.create` creates its folder through `FilesMode::create_dir` (platform's `create_dir_beneath`), following no link:
  its parent must exist, an entry of any kind at the name, a link included, answers `already_exists`, and a link or a file at a
  folder of its path answers `bad_node_id` and creates nothing. A delete resolves through `node_id_to_path_confined`, which
  canonicalizes and refuses a path outside the root. Tests: `io_tests.rs`: `a_save_through_a_folder_link_takes_no_write`,
  `a_save_at_a_name_that_is_a_link_takes_no_write`, `an_entry_planted_beside_the_file_never_receives_the_save`;
  `io_ops_tests.rs`: `a_save_through_a_folder_link_answers_bad_node_id`, `a_new_folder_through_a_folder_link_answers_bad_node_id`.
- A place of a project (shared's guarantee 23) is read-only through its link, by one rule, `confine::place_read_only`: no op
  writes at, or beside, a path whose folder is reached through a link that stands in a project's chat's folder, whatever names
  the path and in whatever session, a path that comes to that link by another one included. The refusal is `place_read_only`, with words that say where the file really
  is. A project's chat's folders are those of the rows that are one, and the person's `sot-projects` whole, whose links outlive the rows. The rule is asked by a save, a new folder and a delete (`resolve_file_node`), an
  image's pixel size, an upload, a Quarto render (it writes beside the document) and a Pluto open (Pluto saves its notebook),
  each with the path it resolved, before anything else is judged. A note and a crop of a place's file are written in the chat's own folder. In
  any other session a pixel size and an upload still follow a link, since results on network storage are linked into a project's folder and are sized and filled
  through it. Limit: a link a program put in a chat's folder itself is read-only the same way. Test:
  `no_write_reaches_a_place_through_its_link` (`confine_tests.rs`, every one of these ops, three ways to the place).
- The crop's PNG and a drawing's picture are written under `.sot/captures/` through `FilesMode::write`, which
  follows no link (platform's `write_beneath`, guarantee 17): the folder is created beneath the root and a `.sot` or
  `captures` link, wherever it leads, takes no write. Tested (a symlink, a junction on Windows) by
  `ink_tests::a_captures_folder_that_is_a_link_takes_no_write` and `a_crop_folder_that_is_a_link_takes_no_write`; a
  name the write refuses answers as a node id (`a_name_the_write_refuses_answers_as_a_node_id`).
- A drawing's picture (`preview/ink.rs` `compose`, on the blocking pool) is the figure scaled to `raster_dims` with the
  ink over it, or a page of a paged file with the ink over it, or a white canvas with the ink, written whole (`FilesMode::write_then`) beside `.sot/captures/ink-<row id>.png` and renamed over it only once its caller's step before the rename answers `Ok` (agents' selection handler takes the setter lock there and checks its connection is live); an error from that step leaves the row's picture as it was and nothing beside it (platform's guarantee 17, `write_beneath_then`). A
  source over 40 megapixels is `too_large` by the header of the one decoder that then decodes, before it allocates; bytes that do not decode are
  `not_an_image`. A figure is a node `mime_for_path` calls `image/*` (png, jpg, jpeg, gif, webp, bmp; an svg passes the
  name and fails the decode); TIFF is not one, so a `.tif` is `not_an_image`. Test: `ink_tests::the_picture_is_the_base_with_its_ink`. The daemon never reads a page from the file: `page_png` asks the row's kernel for it as `preview.get` does
  (`try_plugin_preview`, with the page and a fit of `INK_RASTER_MAX` each way; within the kernel's 10 s request bound),
  and `compose` decodes those bytes under the figure's limits. The kernel is asked only for a page from 1 of a regular
  file the PDF plugin claims, by the plugin's own rule (`preview::is_pdf_path`, the daemon's one: the path handed to the
  kernel, lowercased, ends in `.pdf`; a file whose whole name is `.pdf` is one) and a lookup that opens nothing (as the bytes-level reader looks a path up): a base with a page
  whose node is a text file (its own plugin would read it), a FIFO, a folder or a missing file, and page 0, are
  `not_an_image` with the kernel never asked. What the kernel reads is the PDF itself, through the plugin's two tools,
  at the path a read resolves (a link out of the root is followed, as `preview.get` follows it); a file replaced by a
  FIFO between the lookup and the tool's open holds the tool to its own bound.
  It is also `not_an_image` when the plugin answers a note or no page number, the kernel does not
  answer, or the page drawn is not the page asked (the PDF plugin clamps a page past the file's end and says which it
  drew, so ink is never put over another page); a base with a page handed to `compose` with no page bytes is refused by
  that rule, whatever its node's name (an image file named as a page's base is not read as the picture). Tests:
  `ink_tests::a_page_is_drawn_by_the_kernel_and_a_page_it_did_not_draw_is_refused`,
  `a_base_that_is_no_page_of_a_pdf_file_never_reaches_the_kernel` (both Unix, a stand-in
  kernel), `a_pages_picture_is_the_page_with_its_ink`. Limits: the picture is the page at 2000 px on its long side, not
  at the window's zoom, and the two sizes round the short side apart by under a pixel. The plugin chooses the axis it
  bounds from the first page's shape, so a page of another shape is drawn larger than the wire's raster before
  `compose` scales it (a landscape page behind a portrait first page is drawn 2000 px high and as wide as its shape
  makes it), and a very wide or very tall page behind a first page of the other shape is refused as `too_large`,
  though the page is nothing of the kind (docs/defects.md: PDF-PAGE-FIT-AXIS-FROM-FIRST-PAGE). The file is read at
  each share, so a PDF rewritten since the window drew it is shared as it is now, while the window still shows its
  ink over the page it drew; a rewrite that keeps the file's modification time is answered from the plugin's page
  cache as it was. The figure's and the crop's source are opened through
  platform's `open_regular` (guarantee 15: no blocking, regular files only), so a FIFO named like an image answers at once
  (Unix; `ink_tests::a_fifo_named_like_an_image_answers_at_once`); the crop picks its decoder from the file's bytes, not its name (a file of
  an unsupported format answers `decode_failed`), and is a PNG of the clamped rect
  (`a_crop_is_a_png_of_the_rect_beneath_the_captures_folder`).
- A picture's preview (a name `mime_for_path` calls `image/`) starts no kernel: no plugin claims one, so `preview.get` reads it
  without asking (`preview_gate_tests.rs`: `a_picture_is_read_and_its_sessions_kernel_is_not_asked`). A plugin for a kind of picture would first take
  it out of that rule. The Widgets drawer rests on it: it shows pictures of many sessions at once, and a kernel started for each would stay.
- `preview.get`'s bytes-level reader, which answers what no plugin answered, opens only a regular file and reads it to
  its cap and one byte more; anything else at the path is answered a note, unopened. The rule, its limits and its
  tests are in `preview/CLAUDE.md`.
- Delete is a trash, never an unlink (`trash_file`: `gio trash`, else `<root>/.sot-trash/`). Rows moves a deleted project's
  chat's folder with the same call, its root the folder that holds the chats (rows' contract, Identity). `gio` runs through
  `Signal::spawn_std` with null standard handles (`trash_command`) and a `ContainedStd::wait_within(TRASH_WAIT)` wait
  budget of 5 s. Only a confirmed zero exit counts as system trash; an unconfirmed one after which the file is already
  gone (the trash may have moved it, or another process removed it) is an error that says so; any other timeout, error
  or nonzero exit takes the recoverable workspace fallback and logs the reason, including a failed termination or reap,
  and a failed fallback remains an error. A timeout's `Ok(None)` means the termination requests succeeded and the direct
  child was reaped; descendant death before the fallback is not promised, and the budget is no ceiling on an OS
  termination or reap.
- A concept target never holds `..`, an absolute path or an empty segment, and `.md` is appended, never substituted
  (`ConceptStore::target_to_path`).
- A concept note is written durably beneath the project root, creating `.concept/` and the folders below it, following no
  link (`ConceptStore::write` through platform's `write_beneath`, guarantee 17). A refused write answers
  `concept_write_failed`. Tests: `concept_tests.rs`: `write_takes_no_part_in_a_folder_that_is_a_link`,
  `write_never_goes_through_a_symlink_at_the_old_temporary_name`,
  `write_never_goes_through_a_hard_link_at_the_old_temporary_name`, `write_creates_the_note_and_replies_its_path`.
- A row's folder is watched while at least one connection has the row as its active workspace (`workspace.activate`), by one
  watcher however many do, and not otherwise: an event reaches only a connection whose active row can use it, and the system
  allows one account few watchers (Linux: 128 inotify instances by default, shared with every other program of the account).
  The connections hold the watcher and the row knows it weakly (`Workspace::watch`); each lets go when it activates another
  row, when its row is removed and at its end, and takes the new folder's watcher when its row is made again with another
  folder; the last drop closes the system's instance. The walk holds the watcher while it looks at one folder or adds one
  batch of watches, so it stops there. A start that fails leaves the row without live refresh, is logged, and is tried again
  at the next activation, which a window sends once more when a person who switched there has stayed ten seconds. Tests:
  `server/conn_watch_tests.rs`: `a_session_is_watched_while_a_connection_shows_it_and_by_one_watcher`,
  `stepping_through_sixty_sessions_and_back_leaves_no_watcher`,
  `a_watcher_that_could_not_start_is_tried_again_at_the_next_activation`, `a_session_removed_while_shown_is_watched_no_longer`,
  `a_session_made_again_with_another_folder_while_shown_is_watched_there`;
  `watcher_tests.rs`: `a_walk_whose_watcher_is_let_go_stops_at_the_next_directory`. Limits: a window's connection keeps the last
  row it showed on that computer watched while the window shows another computer's; a connection that activated nothing starts
  no watcher and is written the events of the rows others show, so a change to the default row between the tree a window reads
  at its hello and its first activation is not told; a row whose folder holds other rows' folders hears only its own watcher
  and those of rows shown elsewhere, so a nested row's files past its own budget or on another filesystem refresh there only
  while someone shows the nested row; a row rooted at the home folder can spend its whole budget before the walk comes to the
  other rows' folders opened in its tree, which then do not refresh there; a switch starts the new watcher before it lets the
  old one go, so where the system allows no more than the one held the row switched to has none until it is activated again; a
  row whose folder did not resolve when it was registered is resolved again on the connection's loop at each activation, and a
  drive that does not answer then holds the connection; a walk held in a call to such a drive ends with that call.
- A folder is watched before it is read for a window: `tree.root`, `tree.children` and `preview.get` first watch the folder
  they are about to list, or the one that holds the node (`Watcher::watch_ahead`), when the row has a watcher. A window asks for
  the tree and the file it shows as it switches, and the walk, which starts at the same moment, takes a while (about 3,000 folders:
  0.15 s on a local disk, 0.7 to 2 s on a network drive), so a change after such a read is told wherever the walk is, but for
  the limits below. The filters and the budget hold, and a folder behind a link is not watched, as the walk passes it over. Tests:
  `conn_watch_tests.rs`: `a_change_after_a_read_is_told_while_the_walk_has_not_come_there`; `watcher_tests.rs`:
  `a_directory_watched_ahead_of_the_walk_is_still_walked_into`. Limits: three folders are not watched at a read, so a change
  in them after it is not told: one at the path of a watched folder that was renamed away (`docs/defects.md`,
  FOLDER-AT-A-RENAMED-FOLDERS-PATH-NOT-WATCHED), one removed and made again while the walk runs, which the watcher takes for
  the old one until the walk has ended, and one past the budget. On macOS a change that falls in a restart of the event stream
  is lost too (the next guarantee).
- The walk adds its folders to the system's watcher in batches, at most `WALK_BATCH` (512) at a time and at most as many as it
  knows by then, each watched before it is read, so a subfolder made meanwhile is not missed. macOS has one event stream for all
  folders, and each addition stops it and starts another from that moment, so a change between the two is lost anywhere under the
  root; a walk does this once a batch (14 times for a project of 3,316 folders) and not once a folder. One folder's failure lets
  the others go on, and a batch the budget or the system cuts short is still put in force. Test: `watcher_tests.rs`:
  `a_walk_restarts_the_systems_one_stream_a_few_times_and_not_once_a_folder`, with a stand-in for that stream. Limits: a read of
  a folder not yet watched, and a folder made later, restart the stream once each; not run on a Mac.
- The watcher never watches the daemon's own state, install or updates trees (`self_owned_roots`, `should_skip`), nor a folder
  whose files change all the time and are not read in the preview (`.git`, a build's, `.sot-widgets`, which rows looks at by itself), never
  crosses a filesystem (`device_of`) and never exceeds its budget (`watch_budget`, `SOT_WATCH_BUDGET`).
- `preview.changed` is live-only and carries no revision.
- A path's first dequeued event schedules its close 200 ms later. Further events before that deadline join the same
  burst. An event dequeued at or after it starts another burst. The dispatcher forwards directory hints on dequeue
  and keeps accepting raw events while metadata is pending. A FIFO holds bursts in deadline order. A map locates
  the latest burst of each path. Each intake and each handoff from the FIFO takes constant expected work. The raw
  queue and the number of bursts awaiting handoff have no fixed numerical cap.
- Each watcher holds at most 64 closed bursts for publication, including one active lookup. If a close finds all
  64 slots occupied, the oldest is published as a possible change and the new close takes its place at the back
  without a lookup. Earlier bursts of a path are always published first. The dispatcher yields after each send.
  Queueing and lookup share 200 ms from the scheduled close. On raw EOF the dispatcher closes all remaining bursts
  for subscribers that may still view an overlapping root. All lookup waits end within 200 ms of observing EOF.
  Processing and sending queued events and runtime scheduling add latency. Daemon shutdown has no delivery barrier.
- Presence is sampled when the metadata lookup runs. A missing path or a parent that has become a regular file
  gives `removed`. A present path gives `created` if the burst held a create or removal, otherwise `modified`.
  An unlink followed by a rename therefore refreshes the file. A create followed by deletion leaves the folder
  eligible for a re-list. An in-place truncate and a write in a later burst can show the empty or partial file first.
  At most eight metadata calls occupy the blocking pool across all watchers, including calls still running after
  timeout. Saturation, timeout and other lookup errors are logged and yield the kind for a possibly present path
  so the window can fetch it.
- The shared preview bus holds 256 events. A lagging connection receives `bus.lost` with the skipped count. The
  signal carries no list of the missed paths, and no window acts on it for the preview yet, so a change lost
  that way reaches a shown file only at its next change, a cursor move or a reconnect (`docs/defects.md`, BUS-LOST-NO-RECOVERY).
  The controlled-clock tests in `watcher_tests.rs` drive the dispatcher's raw channel. Its native smoke checks OS
  delivery separately, with repeated writes and a 20-second bound for registration and delivery.
- Annotation headers are parsed only by sot_protocol::annotation; the on-disk stale-write guard and window drift hash use the same grammar.

## Connections
Each connection is one row of docs/integration.md, owned by its provider. Provides: `tree.root`, `tree.children`,
`directory.list`, `nav.toggle_hidden`, `preview.get`, `preview.set_scale`, `image.crop`, `concept.read`,
`concept.write`, `concept.list`, `file.read`, `file.write`, `file.delete`, `file.download`, `file.upload`,
`dir.create`, `preview.changed`, `FilesMode`, `ConceptStore`, `rust/backend/src/rows/workspace.rs`, `Watcher`,
`Watcher::watch_ahead`. Uses: `sot_platform::host::write_beneath` (also for the concept note), `sot_platform::host::create_dir_beneath`, `sot_platform::host::open_regular`, `dispatch`, `write_frame_to`, `Workspaces::resolve`, `row_or_reply`, `capsule_guard`,
`sot_state_dir`, `sot_config_dir`, `host_name`, `state_dir_hash`, `Kernel::request`, `file.preview`,
`is_servable_video`, `Signal::spawn_std`, `ContainedStd`, `ContainedStd::wait_within`, `sot_containment::process`, sot_protocol::annotation::split_frontmatter, sot_protocol::annotation::synced_against, sot_protocol::physical_scale::PhysicalScale, sot_protocol::physical_scale::parse_physical_scale.

## Folders
- `examples/preview/` (repo root): sample files that previews are tried on. An `.html` page there loads nothing from
  an internet address, since a page in the preview pane reaches none, and every file it loads is tracked
  (`pages/example_pages_tests.rs`, the gate's piece `tree examples`); `katex/` is the math library `sample.html`
  loads, a copy of the project log's (`agents/claude/project-log/resources/assets/katex/`; each copy's `VERSION`
  says which release it is, and no check holds the two the same).

## Files
- `mod.rs`: the folder's module list.
- `tree.rs`: the Files tree: node ids, listing, confined resolution, mime types, the write and the new folder beneath the root.
- `io.rs`: editor file IO: read, version-checked write and contained trash with a wait budget.
- `io_trash_tests.rs`: absolute trash fixtures, checked cleanup before fallback, error diagnostics and the command's null streams.
- `io_ops_tests.rs`: the handler-level reply code of a refused save or folder (`io_ops.rs`).
- `preview/`: preview.get, preview.set_scale, image.crop, `ink.rs` (a drawing's picture).
- `concept.rs`: the `.concept/` annotation store.
- `confine.rs`: workspace confinement: whether a path lies under a root, the canonical form of a path that may not exist yet, and whether a write would reach a place of a project.
- `watcher.rs`: the notify-backed watcher that feeds `preview.changed`.
- `concept_ops.rs`: concept.read, concept.write, concept.list
- `io_ops.rs`: file.read, file.write, file.delete, dir.create
- `transfer.rs`: file.download and file.upload
- `tree_ops.rs`: tree.root, tree.children (both bounded), nav.toggle_hidden, directory.list (any directory on this host)

## Start here
`tree.rs` `FilesMode::write` before any change that writes a file, `FilesMode::node_id_to_path_confined` before one that deletes; `watcher.rs` `Watcher::spawn` for change
events, and `Workspace::watch` for who keeps one alive.
