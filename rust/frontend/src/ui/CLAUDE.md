# rust/frontend/src/ui: fe-ui, the window (charter)

## Idea
One UI thread owns all view state and every other thread reaches it only by waking the window; ratatui computes cells
and one wgpu pass draws every pixel the window draws: a web view's rectangle is the system web view's, and no native
draw is made over it while it shows. The window's `State` (mod.rs) is driven by one winit loop. `session/row_directory.rs`
owns authoritative rows and identity; `session/row_presentation.rs` owns their presentation;
`session/result_ledger.rs` owns owed results and their attempts; `agent_pane::AgentPane` owns the selected agent pane.
`home::HomeBase` (`home.rs`) owns the home page's grant and whether it shows; `preview::web::PaneWeb` (`preview/web.rs`) owns the grants of the preview pane's pages for `text/html` files, the last four of which it keeps. `drawer/repl::ReplModel` owns REPL row state, submissions, history, routing and lifecycle;
`drawer/repl/presentation::ReplPresentation` owns window-wide REPL images, layout and scroll anchoring.
`drawer/repl/colors` owns every color the REPL drawer chooses; where Julia's REPL has a counterpart it is Julia's (Julia 1.13,
read from `Base/client.jl`, `Base/stacktraces.jl`, `REPL/src/REPL.jl` and `REPL/src/LineEdit.jl`, the source of truth, never
memory): the prompt's text bold, `julia>` `:green` and `pkg>` `:blue`; stdout, a shown value and an error's message in the
terminal's own color; an error's `ERROR: ` bold `:light_red`; a stack frame's function bold, except `top-level scope` and an
unnamed frame, which Julia prints plain, and the frame's `at`, location and the drawer's own punctuation `:light_black`, none of
them dim. Each is a named variant of the 16 terminal colors, which `render::cells` maps to RGB as it does for the Terminal
drawer and the agent pane, so Julia's green is the one green. A use site (`presentation.rs`, `input_lines`, the live prompt
`chrome/view.rs` draws) names no color. The table's second part is what Julia's REPL has no counterpart for: the origin marker,
the image caption, the starting, running and `(N ms)` notes, the live prompt's unfocused gray and the cursor, the browser link
(the streamed frame becomes a request to open the page, so only a frame in a reply's collected frames, which an older daemon
could still send, or one placed in the log by hand reaches it), the window's own note (light magenta, told from output by the entry's
`own_frames`, which `reopen_runs` fills), and stderr, the one place the drawer departs from Julia's REPL on purpose: Julia
prints stderr in the terminal's own color, which leaves a log read back later with no way to tell it from stdout, so the drawer
keeps stderr gray, the base a program's own colors are drawn over (ANSI 7, contrast 8.5 on the pane's surface against 12.4 for the default text; Julia's REPL uses it for
nothing, so it reads as neither an error nor a warning). The `ERROR: ` label is always inline, as Julia prints it, and the
first row of its message wraps 7 cells sooner. A program's own colors (`drawer/repl/sgr.rs`): color follows who asked for the eval. The window's own `repl.eval` and
`repl.run_file` carry `color: true` (`net/transport/ops/repl.rs`), so the Julia child prints that eval's terminal escapes (the
logging macros' labels, `printstyled`, `Pkg`'s output in pkg mode and through `Pkg.status()`, the module and argument colors of
a stack trace the code itself prints), and the window says in its hello it reads them (`reads_terminal_color`, from
`net/transport/hello.rs`); an eval another program sends (`sot-fe repl eval|run`, `run --fresh` included, and `repl.execute`)
carries no flag and prints none. Sidecars R7 has the daemon's side: an older window is sent no ESC byte. The drawer reads the SGR sequences of `stdout`, `stderr`, a value and an error message into cell styles
(the 16 colors, the 256-color and RGB forms in `;` and `:` spellings, bold, dim, reverse and their resets, the default colors
returning to the stream's own style, so stderr's gray stays under a program's `ESC [ 39 m`), through the Terminal drawer's color
map (`vt100_color_to_ratatui`, so the green is the one green); erase in line (`CSI K`: 0 or no parameter from the cursor on, 1 the start through the cursor, 2 the whole row, the cursor kept;
the cleared cells are spaces in the base style, not in a background a program selected, because the window has no row width to
paint a background to and a painted one would stop where the text did, and the cells from the cursor on are removed) and cursor to
column 1 (`CSI G`, `CSI 0G`, `CSI 1G`, a `\r`) act on the row, an erase on a row nothing was written to makes no row, so a shorter repaint leaves no tail of the longer; every other sequence
(`sot_protocol::escapes`, linear and bounded at 4096 bytes) is dropped; a sequence the bound or the end of the text leaves
unfinished is data, and a string a stray opener leaves unfinished is text with every line in it (the reader returns the lines
the held text ends, `Reader::ended`: a drawn run equals the same text fed whole, in any pieces, a property test over seeded random
text); a control character, a lone ESC among them, is a space. A color carries from one frame of a stream to the next (`stdout` and `stderr` each), never across
streams or evals, and a color a program leaves open ends with its eval: the window's own note starts from no color and does not
carry the program's. A program's writes share a row as a terminal's do (`presentation::open_run`): a stdout or stderr frame whose text does not end a line is
continued by the next frame of the same stream, so `print("a"); print("b")` is one row, a line written in pieces is one row and a `\r`
repaint overwrites the row it repaints; any other frame between (the other stream, the window's note, a value) ends the line,
each stream has its own open line, and a frame that ends a line closes its run, so a closed line is never read or cut
again for a later write (a string a program leaves unfinished at the end of such a frame is text there, where a terminal would
swallow it through its end: the child keeps such a string with the next write for 0.1 s or 4096 bytes, so a person sees this only after
that wait, an agent's frames are cut where its pipe was, and an older window shows the same text). The reader (`sgr::Reader`) is kept for the run (`Wrap::run`): a write that arrives is fed to it, the
lines it ended are cut once for a width, and the line it is in is cut again, so a write costs reading what it adds and cutting
the open line, never the line so far, and a repaint of a progress bar costs its own length. A line the reader holds open is at
most 64 KiB (`LINE_CAP`, 64 KiB characters in every mode, so where a long line breaks does not depend on how it was written, as
`lines_the_size_of_the_cap_break_where_the_text_says_however_it_was_written` holds): past it the reader ends the line, as
if the program had, which bounds that cut and the cost of drawing a row (the reader's rows are cut again at each write to the run); the cap is not marked, so a line of 70,000 bytes has a short row in the middle of it. The
rows of the finished lines and of the tail (what the text would be if it ended here) are two parts that the frame's rows are
extended from, so no copy of the run's whole row set is made per write. The run is one cached set of rows and one set of anchors at its first frame, so a resize keeps a reader on the
line (`the_writes_of_one_line_share_one_row`, `an_open_line_ends_at_any_other_frame_and_runs_are_per_stream`,
`a_color_carries_through_the_writes_of_an_open_line_and_a_resize_keeps_the_reader`, `a_line_longer_than_the_cap_goes_on_in_a_row_of_its_own`,
`a_line_that_grows_a_write_at_a_time_costs_what_each_write_adds`, `a_run_no_write_was_added_to_is_not_read_or_cut_again`,
`a_closed_line_is_never_joined_to_what_follows_so_its_rows_stay_cached`, `a_reader_in_the_tail_of_a_run_stays_on_their_line_through_a_resize`, `a_shorter_repaint_leaves_no_tail_of_the_longer_one`, `text_after_a_stray_string_opener_and_the_text_before_it_are_drawn`, `a_run_fed_in_pieces_and_drawn_after_each_is_the_run_fed_whole`, `held_text_that_reaches_the_line_cap_loses_no_line`, `lines::tests::a_carriage_return_in_output_overwrites_its_line`).
Text with only SGR escapes and newlines is pushed run by run; only a `\r` (which overwrites from the start of
the line, as a terminal does) makes the open row a vector of cells, written in place and turned into runs once when the line
ends or is drawn (`sgr::Reader`), so a row costs the characters written to it and never the row so far. That is one invariant of `Row`, stated for every
operation: it costs what its write was, amortized (an erase spends only the cells between the start of what is not known to be blank
and the cursor, `blank_to`, and the cursor reaches a column only by writing the cells before it). The reader dispatches on
`Func`, the one table of what it honors, and a budget test drives each function, alone and with a write, on rows 1, 4 and 16
times as long with the cursor at the end of text, at the end of cells, at the start and after an erase: the work (cells written,
moved, blanked and scanned, counted by one test counter) is at most twice the bytes fed at every length, 1.0 at most measured; a
function added to `Func` does not compile in the test until it has a row
(`sgr::tests::every_function_costs_what_its_write_was_and_never_the_row_so_far`, and the reviewers' own inputs in
`a_row_costs_what_is_written_to_it_never_the_row_so_far`: 449 KiB of `ESC [ 2K` froze the window 4 seconds before). Drawing a row
costs the row, once for its frame (the rows of a frame are cached by width and text length). A write that ends in the middle of an escape sequence is
held with the next (`a_write_ending_in_the_middle_of_a_sequence_is_read_with_the_next`). Limits on what a program's output does, the manual's list (`docs/src/guide/repl.md`) item for item, each pinned by one row of `presentation::tests::the_limits_the_manual_lists_are_what_the_drawer_draws`: a tab is one space, not a jump to a tab stop, so a repaint over tabs lands in other columns than a terminal's; a backspace, a bell and every other control character is a space; a cursor move other than to column 1 does nothing (`two`, a line break, `ESC [ 1 A`, `\r`, `ONE` shows `ONE` on a row after `two`, so a program that redraws several lines by moving up, as `Pkg`'s own progress does, shows each redraw as new rows, and a move to another column writes where the cursor was: after what is there, or, after a `\r`, over the line's start, so `abcdef`, `\r`, `ESC [ 4 G`, `X` shows `Xbcdef` and a meter that updates one number by its column writes it at the wrong place); a wide glyph and an accent written as a mark of its own are one cell each in a row a `\r` has sent back, so a repaint over them lands a place off; erased cells are plain, never the selected background; underline, italic and conceal (SGR 4, 3, 8) are parsed and not drawn, so hidden text shows; a line over 64 KiB characters goes on in a row of its own, unmarked; the start of a title or a link with a line break, its end more than the child's hold later, shows the start as text (the break closed the run), where the other order, a wait before the break, is one line with the title taken out; the drawer has no selection or copy (REPL-DRAWER-NO-SELECTION-OR-COPY). Other limits: the child's own
process stderr, the startup lines and a stalled start's error tail are not colored; `help?>` and `shell>` (modes the drawer has
not) and the typed code's syntax coloring are not drawn; the stack under an error's message is drawn from the function, file and
line the child sends, so it has no module or argument colors (only a trace the program prints itself does); tests
`sgr::tests::*` (among them `text_a_stray_string_opener_holds_is_still_text_with_every_line_it_ends`, `what_is_drawn_is_the_same_whatever_the_pieces_the_text_arrived_in`, `erase_in_line_clears_what_a_shorter_repaint_would_leave`, `a_single_line_reads_as_the_terminal_emulator_reads_it_in_every_honored_function` (seeded single lines of text, `\r`, SGR, the three erases and column 1, compared as text with the vendored vt100, which pins every function's effect on the row beside every other's), `every_function_costs_what_its_write_was_and_never_the_row_so_far`) and `presentation::tests::{a_programs_colors_reach_the_cells_through_the_terminal_drawers_map,
a_color_carries_from_one_frame_of_a_stream_to_the_next_and_not_across_streams_or_evals,
the_windows_own_note_starts_from_no_color_and_leaves_none, a_cursor_move_or_a_link_in_a_programs_text_leaves_only_its_words}`,
`net::transport::hello::tests::the_windows_hello_says_it_reads_terminal_color`, `ops::repl::tests::the_windows_eval_and_file_run_carry_the_color_flag`; the old limits that remain: a frame Julia prints as `top-level scope` from its code info under another name is bold,
because the child sends the name alone; the window does not read the `JULIA_*_COLOR` variables. Tests:
`presentation::tests::{each_prompt_mode_has_julias_color_and_weight, an_errors_parts_have_julias_colors,
output_and_values_are_in_the_terminals_own_color, the_windows_link_back_note_is_told_from_program_output,
the_error_label_is_inline_at_every_pane_width, an_error_with_no_message_still_says_error,
the_live_prompt_has_julias_color_and_weight_focused_and_not, a_color_at_a_use_site_is_not_in_the_drawers_table}` (the last a
source scan of the two use sites for a color literal),
`colors::tests::{every_table_color_is_the_terminal_drawers_color_for_julias_name, the_prompt_is_bold_and_only_the_cursor_is_not}`,
`model_tests::the_windows_own_frames_stay_marked_as_frames_are_appended`,
and `chrome::view::tests::the_live_prompt_is_painted_in_julias_color_and_weight` (the live prompt and its cursor as the chrome
paints them, per mode, focused and not, so a wrong argument at the call in `chrome/view.rs` fails it).
`drawer/repl/wrap` owns how the REPL drawer's rows are cut (by styled run: a logical line is `wrap::Logical`, its runs, its head and its indent, and `wrap::rows` cuts them; a run keeps its style across a cut): a logical line longer than the scrollback continues on the next row, at
the width in whole cells (`ReplPresentation::commit_layout`'s `cols`, the drawer's cell rect, committed in `layout_drawer_px`,
so a new width needs one more frame, which it asks for). The cut is lossless and by cell width: no space is eaten, and every line
is cut at the edge, in the middle of a word (the drawer is a terminal's view, not the preview's text); a grapheme cluster (a flag,
a family emoji, a letter with its marks) is never cut, and a cluster that does not fit starts the next row, a cluster wider than
the pane still takes a row. Clusters and cells are measured as ratatui's buffer draws them (its segmentation and its
`unicode-width` 0.2, through `Span`, not the frontend's own `unicode-width` 0.1, which eleven other files outside the REPL drawer
still use: WIDTH-CRATE-TWO-VERSIONS), so a row fills the pane exactly as far as it is drawn; with the pane no wider than the prompt
(7 cells, 5 for `pkg> `), or an `ERROR: ` label, the width left is 0 and that line is not cut (nor are a stack frame's continuation rows in a pane of 4 cells or less), and the cursor, under the code, sits in
the pane's last cell. Every row the drawer builds goes through the one cut (`wrap::rows`, or `wrap::one` for a line of one style), a stack frame's among them:
typed code, stdout, stderr, a value, an error's message, the window's own note, the origin marker of a run another session
started, the browser link, the image caption, the starting, running and elapsed notes, and the live input; the figures' blank
rows are empty. A stack frame's runs are logical lines after the message's in the same cached set of rows, its continuation rows four cells in, under the `at`. Typed code's continuation rows sit under the code, an error's under its first column.
The line being typed wraps the same way (`presentation::input_lines`, drawn by `chrome/view.rs`): the prompt first, the rows under
the code, the cursor block on the last row, on a row of its own under the code when that row is full; the input's height is its
wrapped rows, up to the cap `drawer_layout` sets (the drawer's height less one row of scrollback), and past the cap its last rows
show, so the cursor stays in view; the scrollback gives up the rows the input takes. The draft is edited at its end only, so the
cursor is always at the end of the last row; Up and Down recall whole earlier entries (the draft, not its screen rows), so wrapping
changes neither. The log keeps its text whole; only the rows are cut. The rows of each text frame (stdout, stderr, a value, an error's message, the window's note) are cached by (row, eval, frame)
for the width and text length they were made for and dropped when the log no longer holds the frame: before this the drawer
rebuilt every row of the whole log on every redraw (15 ms for 10,000 lines of 200 characters, a release build); a redraw that changes
nothing now copies cached rows (1.7 ms; 3.2 to 3.5 ms for a log of many small frames), and a new width re-wraps the whole log once
(measured in a release build on 10,000 lines of about 200 characters, in one frame and in 1,000 frames: a redraw that changes nothing 1.2 to 1.8 ms plain, 1.5 to 2.2 ms with a color on each line; a new width 7 to 9 ms plain, 8 to 12 ms with a color on each line, 46 to 51 ms with twenty colored runs on each line, 23 to 27 ms with a non-ASCII character on each; only the piece cut at a row's edge is segmented, so the cost no longer grows with the line; nothing is cached across widths). A width of 0 (no drawer rect yet) keeps the last known width; before any, a
frame is drawn unwrapped, as before, and the width's arrival moves nothing. What anchors a scrolled-up view: the source of its bottom
row (eval, frame, logical line), kept at each build; a build for a new width finds that line's first row and scrolls to put it at the
bottom, and any other change keeps the tail-growth pin. Limits: typed code is wrapped on every redraw (not cached), and so is the
draft; the cache holds a second copy of each text frame's rows, about three times its text, for as long as the log holds the
frame; the REPL drawer has no selection and no copy at all (its mouse only focuses and scrolls, its keys type, submit and recall), so there is no copy of wrapped
text to test and a person cannot take text out of it (REPL-DRAWER-NO-SELECTION-OR-COPY). Tests:
`presentation::tests::{a_long_line_shows_whole_over_several_rows, a_resize_rewraps_and_a_scrolled_up_reader_stays_on_the_same_text,
the_width_arriving_does_not_move_a_scrolled_up_reader, a_rows_wrapped_frames_are_not_another_rows_with_the_same_ids,
a_resize_keeps_the_reader_in_the_frame_they_were_reading, the_layout_commit_carries_the_width_the_next_build_wraps_for,
a_row_switch_forgets_the_view_anchor_of_the_row_left}`, `wrap::tests::{a_cut_never_loops_on_a_trailing_newline_and_never_splits_a_mark_from_its_letter, cutting_a_long_line_reads_the_line_once}` (a cut reads only the part of the line that fits its row, offsets from the segmentation's own lengths), `presentation::tests::the_drawers_own_notes_keep_their_colors_after_the_cut`, `wrap::tests::{a_run_keeps_its_style_across_a_cut, a_logical_line_with_no_head_has_the_whole_width_and_its_continuation_rows_an_indent}`, `presentation::tests::{a_stack_frames_row_wraps_under_its_at_and_its_styles_survive_the_cut, a_resize_keeps_a_reader_in_a_stack_trace_on_the_frame_they_were_reading}`, `wrap::tests::{a_line_is_cut_at_the_width_and_nothing_is_lost,
a_wide_glyph_or_a_tab_at_the_edge_is_neither_split_nor_lost, width_zero_returns_the_text_whole,
the_prefix_takes_the_first_row_and_the_hang_the_rest, a_frame_changing_nothing_is_not_wrapped_again,
a_cluster_is_never_cut_and_no_row_overfills_the_pane_as_it_is_drawn}`, `chrome::view::tests::{the_live_input_wraps_at_the_drawers_width_and_keeps_its_cursor_in_view,
the_cursor_takes_its_own_row_when_the_last_row_is_full, the_inputs_rows_count_wrapped_rows_and_are_capped}`,
`presentation::tests::{every_kind_of_row_is_cut_by_the_one_wrap_and_loses_nothing, the_cursor_stays_in_a_pane_no_wider_than_the_prompt}`,
`wrap::tests::a_newline_in_a_line_with_wide_text_is_cut_not_a_panic`; the `commit_layout` call in `monitor_drive.rs`, in the one State
method that has the cell rect, rests on reading: no test reaches it (State needs a display, and the native fixture
`monitor_native_fixture_tests.rs` calls `layout_drawer_px` without asking what the presentation holds), so a deleted call or a
width of 0 there fails nothing, while `the_layout_commit_carries_the_width_the_next_build_wraps_for` pins the owner's side of it.
`input::FocusPrompts` owns window-wide focus, nav prompts, captured scale focus and stayed notice.
`input::LayoutHelp` owns drawer selection (the shown row's; each row's is parked in its view), maximize/wide flags, Help browsing, return origin and startup requests.
`preview::requests::PreviewRequests` owns both request clocks, the fired preview target and its page transport, concept
follow commitment, the driven-preview hold, and the crop, scale-save and `--roi` aim transactions.
`preview::source::InstalledPreviewSource` owns the installed preview bytes, their node, scale and markdown origin.
`session::ParkedViews` owns the rows' parked views (`WorkspaceUiSnapshot`, each with its row's drawer), keyed by row.
`session::SelectedRow` owns the selected `(host, workspace)`, its read-mark dwell, the destroy confirm and a create's
request time; `session::WorkspacePicker` owns the new-session picker's listing, cursor and account choice.
`nav::NavCursor` owns the nav cursor's settle debounce, startup/relaunch/reconnect placements, README default, pin and
project-scan clock; `nav::TreeView` owns a tree's rows, cursor and content generation (the Chat drawer's channel list keeps a `TreeView` of its own for its entries, never the nav's and never parked in the store); `nav::Navigation` owns the
active tree, its mode, scroll and scan root, and the store of parked trees; `nav::RevealWalk` owns the reveal walk's
target, awaited level, refresh memo and root-armed target; `nav::FileOps` owns the pending create and delete and the
upload batch. `preview::concept::DriftCheck` owns the drift badge's per-file parsed hashes, parse latch and backoff;
`preview::editor::state::Editor` owns the active edit, the file edit awaiting its `file.read` and the shaped edit buffer;
`preview::concept::ConceptSlot` owns the last annotation read, its shaped body and the concept pane's rect;
`flowed_selection::FlowedSelection` owns mouse selection over flowed text; `motion::ScrollMotion` owns the rule of a person's eased scroll (the owed distance, its deadline, the last frame's time and a cell pane's carry of rows; a pane keeps its own position and edges); `preview::shaped::ShapedPreview` owns the flowed preview buffer, its rect, scroll and definition-line
anchor, the refused-hello overlay and the highlighter; `preview::image::raster::RasterView` owns the shown raster, its
zoom, pan and dimensions, the visible ROI and the same-directory view carry; `preview::image::pages::PageView` owns
the shown preview's page, its raster zoom and a re-raster's keep-view; `preview::image::figure_overlays::FigureOverlays`
owns the scalebar toggle and label, the caption store and label, and the caption band the last frame reserved;
`preview::image::ink::InkLayer` (D4a, D4b, D4c1 and D4c2) privately owns the row's drawing, a `Drawing`
(base, committed strokes, the `cleared` copy, the undo history, drawing mode), the live stroke, drawing mode, a `revision` every committed change raises, the raster (`raster_dims` of the base's source size, which a press hands it, so a new base or size repaints it; painted with the wire's `paint_segment` and `mask`: a drag paints only its new segment, an undo, clear, erase, restore or new base paints all of it, and a hidden base's live stroke is painted out), the rectangle changed since the last upload and the overlay `Quad` (RGBA in the ink color, alpha from the raster; `upload` writes the dirty rectangle, or a new texture when the size changed); it
takes the canvas and image rectangles as arguments, keeps the last frame's for the pointer and never takes `State` (the window holds one, `State::ink`); a stroke begins only at a press inside the image and
canvas rectangles, and its drag points are clamped to the base and kept one raster pixel from the last; the drawing holds at most `MAX_INK_POINTS` points (a press
on a full drawing starts no stroke); a right-button erase drag is one undo step, recorded at its first hit, whose path from the drag's last point removes
each stroke within the painted ink's reach (`ink_radius` and one raster pixel), at points inside the image only (a point it ignores breaks the path, so the drag never joins the points either side of it, and the caller hands it every right motion of the drag); undo and clear act only while the drawing's base is the one shown; no event splits the strokes from the history;
the `cleared` copy goes at a stroke's commit and at a base change; a hidden base drops the live stroke; `sync` (run before each frame and pointer event) drops it when the shown base is not the drawing's, and repaints the raster, live stroke included, when the same base's source size changed
(`a_point_lands_on_the_base_where_it_was_drawn_at_any_zoom_and_pan`,
`a_stroke_ends_at_its_release_a_new_press_or_a_lost_focus_and_is_dropped_with_its_base`,
`undo_clear_and_restore_keep_their_order_and_a_new_stroke_drops_the_cleared_copy`,
`the_cleared_copy_goes_with_a_commit_or_a_base_change_not_a_press`,
`the_right_button_erases_in_one_undo_step_and_never_a_live_stroke`,
`no_event_between_an_erase_hit_and_the_drag_end_splits_the_strokes_from_the_history`,
`the_eraser_reaches_the_painted_ink_along_the_path_and_only_inside_the_image`, `a_drag_that_leaves_the_image_and_comes_back_joins_nothing_across_the_stretch_outside`,
`undo_and_clear_change_nothing_while_the_drawings_base_is_not_shown`, `the_drawing_is_bounded_in_points`, `the_overlay_is_the_drawings_raster_after_every_edit`);
D5, the canvas: the `Drawing` also holds whether the row's canvas is shown (`preview.canvas`, `Shift+d`, in the `Preview` scope, live while the preview is focused and not editing; it rides the parked view with the rest of the drawing), and `InkLayer::shown_base` returns `InkBase::Canvas` while it is shown, outside edit mode and the refused-hello overlay, so the press, keys, raster and overlay follow from the one decider; the canvas is a base like a figure (one drawing per row: a stroke on it replaces a figure's drawing, with the status line), its source size is `CANVAS_DIMS`, and drawing is always on over it (`Drawing` scope live; `Context::allows` refuses `Pages`, `Image`, `PreviewFile` and the text scroll keys while it is shown, so no key reaches the hidden preview, and the wheel, told by `preview_shows` through `WheelGeometry`, scrolls nothing under it); `shows` takes the canvas already decided by `shown_base`, the one decider of the precedence, and Shift+d does nothing under the refused-hello overlay; `preview::layout::shows`, behind `State::preview_shows`, gives the canvas the pane over the image and the text and under the refused-hello overlay and edit mode, so no text is prepared for it, while the installed preview stays installed and untouched under it; a preview of another node installed (`InkLayer::install_preview`, the call `install_preview_reply` makes in place of the source's own `install`, compares the installed node with the new one) hides the canvas, the same node's re-install does not; the pass paints a white `Solid::Canvas` rectangle letterboxed to `CANVAS_DIMS` in the image area and the overlay over it at the same rectangle (`the_canvas_takes_the_pane_and_leaves_the_preview_untouched` (the pane's decision, fed by `shown_base`, and the install call), `the_canvas_has_its_own_source_size` (`source_dims`), `the_wheel_scrolls_only_what_the_preview_pane_shows`, `the_canvas_is_a_base_like_a_figure_and_replaces_a_figures_drawing`, `the_canvas_flag_rides_the_parked_drawing`, `the_canvas_key_is_the_previews_and_the_canvas_takes_the_images_and_the_texts_keys`); the share of the drawing (D6b): `SelectionShare`'s `Want` is a `Share`, the released text or `Ink { base, revision }`, and `wanted_ink`, tried before the text in `desired_selection`, wants the row's drawing while `shown_base` equals the drawing's base and it has a committed stroke, identified by `InkLayer::revision` (`step` holds every request while a stroke or an erase drag is live, so nothing is sent during a drag); a drawing and a text selection both wanted send the drawing; the strokes are copied into the request only when it is sent; the request is `selection: None` with `drawing`, a clear is the same request with neither, and every ordering of the text share holds for it (a drawing replaces a text in place in the same row); the reply's status lines are `drawing shared: the agent sees it at its next prompt`, `drawing held: ...`, `drawing not shared: ...` by the code (`too_large`, `not_an_image`, `no_agent`, else the code or error; for a drawing on a page `not_an_image` reads `the daemon could not render this page`, with no word of an update: only a daemon that draws pages is sent one, so the code means its kernel did not draw the page or the file or the page is gone) and, for fe-net's unsupported reply, `drawing not shared: this daemon cannot take a drawing; update it`, or `drawing not shared: this daemon cannot draw on a PDF page; update it` for a drawing on a page; a clear earns none (`the_window_shares_its_drawing_and_withdraws_it`); fe-net writes nothing for a drawing it answers as unsupported, so the daemon still holds what the row shared before (a text selection the drawing replaced in place), and by the share's model (`SelectionShare`, below: `held` unchanged by a request never taken, `refused` the drawing) the row is sent one clear, none when the daemon holds nothing for it, after whose reply hiding the drawing or switching session sends that row no second clear, and the drawing is not asked again until it changes, is hidden and shown, or its link ends and returns (`a_drawing_answered_here_leaves_nothing_shared`; the native fixture of a real window and agent is unbuilt);
the preview pass draws the overlay quad right after the raster's, at the same canvas rectangle and under the same scissor, only while `InkLayer::shown_base`, the one decider of the base on show, returns the drawing's base: the figure the shown raster came from, an image node, or the page of a paged preview that raster is (a PDF's page, from 1: `InkBase::Figure` with its `page`, which `RasterView` records with the node when the raster installs, from the page the reply named, the native State fixture `a_shown_pdf_page_is_the_drawing_base_by_its_page` feeding a page's reply and reading `State::shown_ink_base`; a page 0 is no base and is never sent; an image node's base never has a page, and an SVG, a video's poster and a plugin's picture with no page are no base), with edit mode off and the refused-hello overlay off (`the_shown_base_is_the_raster_node_only_for_an_image_or_a_page_outside_edit_and_the_refused_overlay`); a page is a base like a figure, so one drawing per row holds for pages too: a page turn hides the drawing and drops a live stroke, the page shown again shows it at whatever size its bitmap now has (a zoom's sharper bitmap is the same base at another size), and a stroke on another page replaces it with `the drawing on <file> page <n> was replaced` (`a_page_is_its_own_base_and_a_stroke_on_another_page_replaces_the_drawing`); a failed upload is logged once and skips the overlay until an upload succeeds, and `Quad::write_region` refuses an empty rectangle, one that leaves the texture, or too few bytes (`a_region_write_refuses_what_leaves_the_texture`);
`preview::image::ink_input` wires it (D4c1): a left press inside the image rectangle with drawing on over the shown base (`State::shown_ink_base`, which calls `InkLayer::shown_base`; no second decider) focuses the preview first, begins a stroke and starts no text selection but still clears the agent pane's selection (`SelectionContext::draw_press`, first in `press_selections`; `a_press_the_drawing_takes_focuses_the_preview_and_starts_no_selection`); the layer owns that routing (`left_press`, `moved`, `right`, `focus_lost`; `the_window_routes_a_left_press_motion_and_the_right_button_through_the_layer`): motion extends a live stroke, else a right drag erases, release commits, the window losing focus commits a live stroke and ends a held erase; a right press goes through the quit question and the stayed notice as a left press does and a release of either button never does (`a_right_press_answers_a_question_or_a_notice_and_a_right_release_always_reaches_the_eraser`); `sync` keeps a live stroke over a size change (`a_size_change_keeps_the_live_stroke_and_paints_it`) and drops it with its base (`a_base_no_longer_shown_drops_the_live_stroke_and_the_same_base_stays`), and a size change repaints the raster (`the_same_node_at_another_size_rebuilds_the_raster_at_once`); `preview.draw` (`d`, Image scope), `preview.ink_undo` (`u`, `Primary+z`) and `preview.ink_clear` (`Delete`) in the `Drawing` scope, live in the focused, not editing preview while drawing is on over a shown base (`Context::drawing`), resolve only there (R-D15, `the_drawing_keys_resolve_only_where_drawing_is`); the status line, and the preview's box with it (`State::preview_says`, see `PreviewNotice`), says `drawing on: ...`, `drawing off`, `drawing cleared: u brings it back`, `Can't draw while the connection notice covers the preview.` (under the refused-hello overlay), `Can't draw on this SVG. Drawing (d) marks up an image file (PNG, JPEG, TIFF and the like) or a PDF page for this row's agent, which sees your marks with your next prompt. To draw anyway, open a PNG of it, or press <canvas label> for a blank canvas.` (over a shown picture that is neither an image file nor a page; "this SVG" is "this video frame" or "this picture" by the node's extension), `Can't draw here: there is no image file to draw on.` (no picture shown, or one with no node: the cases the other two leave), and the layer's own `the drawing on <name> was replaced` and `the drawing is full: undo or clear`;
limits: the draw order, the scissor and the texture upload are in the render pass and no pure test reaches them, and neither does the State routing, but for the page's path from a reply to the base (the fixture above): the node `RasterView` records at install (cleared with the quad at hide) is unpinned for a failed install, so a slow or failed reply or a failed decode keeping one figure's ink off another's rests on reading, and `write_region`'s transcription of origin, extent and row length into `write_texture`, and the overlay's resize and its dirty rectangle's clearing in `upload`, are unpinned; the window repaints the whole raster on the UI thread (the wire's `mask`, 36 to 243 ms at the point bound for a hand-drawn drawing on a 2000 x 2000 raster, 620 ms for 300 px steps, measured at the earlier 1/200 ink width; the 1/300 width visits about a quarter fewer pixels, so these are upper bounds), once per undo, clear, erase hit or new base and each return to a row whose drawing's base is shown; the canvas's white rectangle and its overlay (`paint_canvas`) are in the render pass and unpinned like the figure's; unpinned in D4c1: the State handlers (`press_ink`, `ink_moved`, `ink_released`, `ink_right`, the focus loss, the key handler) the render pass's `ink_sync` and `set_frame`, and the press handler's setting of focus, which rest on reading, as does `sync`'s call from each handler; D4c2: the row's drawing rides its parked view (`WorkspaceUiSnapshot::ink`, the layer's own `Drawing`; `park` and `restore`): leaving a row parks it, entering restores it (a first visit restores the default, so the layer starts clean), a destroyed row's view drops it with the rest; a restore keeps nothing else of the row left: no live stroke, held button, frame, raster or overlay (`sync` repaints the raster at the next frame), and raises `revision` (`a_parked_drawing_keeps_the_cleared_copy_and_the_undo_history`, `a_switch_drops_the_live_stroke_the_held_button_and_the_raster_and_raises_the_revision`, `a_restored_drawing_keeps_its_own_mode`, `a_rows_drawing_comes_back_with_its_view`); the State's three calls (the park, the first-visit restore, the return's restore) and the destroy's order are pinned by the native fixture `a_rows_drawing_stays_with_its_row`, which runs only under a display; a window's close, and a restart, lose every row's drawing (nothing persists it); the canvas's State wiring rests on reading: `preview_shows` taking `shown_base` as its canvas, `ink_src` handing `source_dims` the served size, the drawer's `canvas` and `drawing` fields, the Shift+d handler's refusal under the overlay, and the status lines `canvas: draw with the pointer; u undo, Delete clear, Shift+d back` and `canvas hidden`; not built: a source past 6000 px and over 20 MB (`PREVIEW_DOWNSAMPLE_TRIGGER`) is served downsampled and the preview reply carries no source size (`files/preview/mod.rs` folds the factor into `physical_scale` alone), so the raster is `raster_dims` of the served size and differs from the daemon's for such a source (the D4b review's N3)
`preview::image::figure_store::FigureStore` owns the markdown figures' bitmaps, requests in flight and failures;
`preview::image::svg_preview::SvgPreview` owns the SVG file preview's two kept outcomes and its one job in flight;
`preview::markdown::media_store::MarkdownMedia` owns the table buffers and their scroll, the math and token caches
with their requests in flight, and the pending reflow; `control::ControlChannel` owns the fe-commands queue and the
last `fe-state.json` signature; `control::ReplyBar` owns the one reply a page offered, held for its person's word, whether
it is in view and its wait before Enter; `drawer::terminal::drawer::TerminalDrawer` owns the Terminal drawer's shell, its last
pty size and its starting folder; `drawer::monitor::MonitorPane` owns the Monitor drawer; `drawer::widgets::WidgetsPane` owns the Widgets drawer; `chrome::StripMotion` owns the session strip's eased scroll and the brand wheels'
spin; `chrome::NavSpill` owns the nav spill's deadline, collected segments and trigger cursor; `chrome::StatusLine`
owns the status text, the hold every word keeps on it and the note a disconnect line carries; `preview::notice::PreviewNotice` owns the preview's boxed message, its text and the instant it was shown (no `impl State`); `chrome::BatteryGauge` owns the cached battery label; `chrome::UpdateMark` owns what this computer's own daemon last said of its update, for the mark after the version stamp;
`input::pointer::Pointer` owns the pointer's last position and the wheel's sub-row residue; `proxy_arms::ProxyArms`
owns the page proxy's proxied hosts, listener manager and armed listeners; `host_view::ActiveLink` owns the active
connection's hello facts and `host_view::HelloRefusals` each host's refused hello; `render::gpu::Gpu` owns the
surface, device, queue and surface configuration; `render::canvas::Canvas` owns the glyph text layer, the chrome's
cell grid and the cell metrics; `render::brushes::Brushes` owns the quad pipeline, the solid brushes, the cell
backgrounds' palette, the logos and the help peek's backing; `app::startup::StartupScript` owns the harness's command-line one-shots;
`render::capture_run::CaptureRun` owns the capture harness's run; `app::pacing::FramePacer` owns the frame-rate cap
and the first frame's focus.
Each of these owners lives in a module (or a module tree) that holds no `impl State`, so the compiler, not
convention, keeps the window's code out of its fields.
The remaining concepts below still reach shared fields through `impl State` blocks and free functions using `use super::*`.

## Owns
- When the daemon sets `codex_terminal_only`, `sessions_tree::build_session_row` shows `[No handle]`
  until a declaration. Windows uses the same two mail warnings as Unix. An unbound Windows
  session needs a prompt and a hook check. See
  [Codex on Windows](../../../../docs/src/guide/codex-windows.md) for the limits and
  `a_windows_codex_pane_shows_its_mail_mark_and_reason` for the label.
- The winit loop, frame pacing and the exit path: `app/`.
- The render stack (glyph text, the cell backend, textured quads, the surface and capture) and the frame's one render
  pass: `render/`, `render/pass/`.
- Chrome, key bindings, help and paste: `chrome/` (panes, status line, nav spill, strip), `input/`.
- The navigation trees: `nav/`. The session view and its switch: `session/`. The agent pane: `agent_pane/`.
- The REPL, Terminal, Monitor and Widgets drawers: `drawer/`. The project chat's owner: `drawer/chat/`, with its pictures (`drawer/chat/pictures.rs`). The preview pane, images, markdown and the editor: `preview/`.
- What each connected daemon was last told the window shows (`fe.shown`): `preview::shown::ShownReport` (`preview/shown.rs`, no
  `impl State`) holds the hosts that are up, per host the signature it was told, and the window's view signature with the
  instant it last changed, and per host the instant of the first change it was not told of. A host is told only when
  what it would be told differs from what it holds, after `SETTLE` (500 ms) of an unchanged view or when its first
  unreported change is `CEILING` (2 s) old, so at most once per `SETTLE` and, however often the view changes, at least
  once per `CEILING`; the selected computer is told the shown row and every other computer no row; a connection's end
  forgets what its host held. Test: `ui/preview/shown_tests.rs`.
- The agent control surface (`fe.command`, the command directory, `fe-state.json`, the `sot_ui` envelope): `control/`.
- UI persistence (settings.toml, keybindings.toml discovery, the per-host resume file, which also holds whether a chat post was ever proved made on this computer): `persist/`. Downloads to disk:
  `nav/files/`.
- Building the state at launch: `init/`.

## Promises
- Daemon events are applied only on the UI thread, at the top of each frame: `State::drain_events` (events.rs) is called
  from `State::frame_upkeep` (app/frame.rs). It only routes: one arm per `IncomingEvt` variant, each calling
  `on_<variant>` in its owner's `replies.rs`, and no wildcard arm, so a new variant does not compile until routed.
- Other threads reach the window only through `MainWake::wake` (app/mod.rs): the transports, the relaunch and
  fe-command watchers, the drawer terminal's reader and the `FeAttachClient` wake closures (agent_pane/attach.rs), and the SVG worker
  (preview/image/svg_draws.rs), which wakes after each outcome it queues, and the home page's view (`sot-webview`'s
  `Events`, whose every push wakes; `home_drive.rs` drains them in `frame_upkeep`). `State`'s window is a `MainWindow`, which is `!Send`, so no other thread holds it, and `create_window` returns it
  directly: no bare `Arc<Window>` exists outside it and wgpu's surface; on macOS a `Window` call from
  another thread waits for the frame being drawn.
- Four keys that type text, not all alike and not all bindings, within one second in a pane that takes none
  (`Context::consumes_text` false), the overview and its Queue apart, go to the shown session's agent pane, or nowhere where the overview covers that pane, the nav pane's mode put back, the first keys having changed only the window's view since every action that leaves it takes a `Primary` chord (`input/typing_burst.rs`; `input/CLAUDE.md`
  has the rule and its limits).
- An action resolves only if `help::Context::allows` it (input/keypress.rs passes it to the resolver), so help and
  dispatch cannot disagree.
- Preview and concept replies require the current generation, host and workspace. Result-owned tree replies also require the currently listed canonical row and issuing result/attempt before active or parked tree installation and reveal effects; ordinary nav replies retain their tree-key routing.
- Workspace view maps use WsKey = (host, normalized slug); strip keys use the listed (host, slug). `RowDirectory`
  privately owns authoritative host listings and canonical-id translation. Its strict resolver admits a command
  only for one listed row with a nonempty, unique canonical id on the specified dial host, and returns an owned
  `ResolvedWorkspace` carrying canonical identity, listed key, normalized view key and the stored attachment name.
  Default aliases and inert-anchor visibility retain their existing rules. Lifecycle hints use a separate tolerant
  lookup: the event host qualifies known ids, unknown hints pass through, and absent hints use the caller's existing
  default-slug fallback. No caller can mutate either directory map or its row slices.
- Pass 7a's one deliberate difference from `1bc65e054`: canonical-id translation covers every installed listing,
  including a synthetic host absent from `conns`, whereas the old translation was limited to `ordered_hosts`.
  Real listing events arrive only from the fixed connection set, so this difference is unreachable with real
  connections. Presentation projections still use `ordered_hosts`. Behavior test:
  `workspace_list::tests::canonical_translation_includes_a_host_outside_ordered_hosts`.
- The window's declaration of its daemon's sessions (`fe.sessions`, `declared_sessions_from`) is made from that daemon's
  list entries alone: the four registry facts, and the entry's `project` and `widgets` (wire guarantee 20) copied as they
  came, with the one widget for a page that draws one (`one_widget`) beside them, none from an older daemon. The project is the one the session's daemon keeps on its row, set by a person's
  `workspace.create` or `workspace.place` (rows' contract), and the window reads it itself to list the session in Projects mode; the widgets it also draws (the Widgets drawer). A widget
  of a session's folder (rows' contract, Widgets) reaches the hub's `states` from another computer through this
  declaration alone, so only while this window is connected to both computers, and only for the computer this window
  runs on (the declaration is made from the list of the daemon of the window's own computer and sent to every other
  connection). It is as late as the window's next list of that daemon and its declaration: the daemon looks at the
  folders every 2 s and publishes `workspace.changed` when a widget changed, at most once in 3 s, the window lists the computer again
  on that event (`control/replies.rs`, `on_event`) and sends the declaration when it differs from the last
  (`replies.rs`, `on_workspaces`), so a widget written on that computer is on the hub within about 3 s plus two round
  trips, and a series that grows each second changes the hub's copy once in 3 s. Test
  `workspace_list::tests::a_declaration_carries_the_list_entrys_project_and_widgets`.
- `RowDirectory::prepare_replace` reports canonical identities retired by one host's authoritative listing without
  changing the installed rows; same-slug canonical replacement retires the old identity, while unchanged rows and
  kept defaults survive. `on_workspaces` reconciles owed results before committing the replacement, then rebuilds
  presentation projections, prunes warm attachments, updates declarations and rebuilds or parks the Sessions tree
  (with the existing capture-cycle step before the tree). Disconnect leaves the directory intact. Behavior tests:
  `row_directory::tests::{union_replace_leaves_the_other_hosts_list_intact,
  lifecycle_key_uses_the_event_host_and_keeps_legacy_fallbacks,
  authoritative_replacement_reports_only_retired_canonical_identities}` and
  `row_directory::listed_tests::{listed_resolution_keeps_each_host_and_key_space,
  ambiguous_empty_and_unknown_targets_are_refused}`. The native `pending_result_dies_with_its_canonical_row`
  fixture covers reconciliation effects and disconnect retention; its `kept_default_preserves_its_result_and_view`
  control checks the default row's own pending result, cached tree selection, preview source and REPL input through
  workspace switches.
- `RowPresentation` privately owns labels, canonical-root fallbacks, state/stamp pairs, transition history,
  flashes, strip order and the active host's default. Projections use only `ordered_hosts` and listed host/slug keys;
  inert defaults retain metadata. None selections use hello metadata; unknown nondefaults get no root fallback.
  Stable host blocks, in `ordered_hosts` order, are sorted by a `StripOrder`, default `State`: rank blocked, badge,
  done, working, waiting, rest, then newest stamp, pinning the selection's previous slot. `Alphabetical` sorts a block
  by shown label without case, then slug, with no pin. `Recent` sorts by each row's newest last activity, the
  listing's `active_at` (rows' rule: the newest of the row's creation, its last typed input, the last mail filed to it and its work-state stamp; the window computes
  nothing), and a row whose daemon sent none, one older than the field, by its `agent_status_at`; an unreadable time
  sorts last, and it pins like `State`. So a session new to a listing, whose time is its creation, sorts first unless
  another row's time is in the same second or later (equal times keep their previous order, and a row new to the
  listing has no previous place, so it loses the tie) or the pinned selection holds the first slot, which it keeps. The
  pin does not hold a session this window starts behind the session the person was on: the daemon lists a row
  before its create is answered, so a listing during the create can place the new row behind the pinned selection,
  and at the window's own create reply `place_created` sorts once with no pin when a listing already holds the new
  row, before `on_workspace_created` switches to it and it becomes the pinned selection; with the reply first nothing
  is sorted, and the first listing places the new row unpinned. What remains of that limit is a session someone else
  starts (another window, an agent). The glue is one call in `on_workspace_created`, held by the native State fixture
  `a_session_started_from_this_window_is_first_after_its_reply` (the listing first, then the real handler with its
  switch: the new session is first at the reply and at the next listing; red with the call removed). No unit test can
  hold it, since the handler needs a real `State`: the fixture runs with the others of the `window_minimized` target,
  in the hosted run on Linux and in the release gate, and not in the local gate. The
  recent time is kept per row in a map of its own beside the state/stamp pairs, filled by `refresh` (and by
  `seed_capture` for the capture harness) and read by `refresh`, `resort` and `set_order`; the `State` order and the
  wilt keep the stamp. `set_order` re-sorts at once without the pin; the key action `strip.cycle_order`
  (`Primary+Shift+o`) cycles state, alphabetical, recent and the choice is kept as `strip_order` in the resume state,
  applied at startup before the first listing.
  The keys `workspace.first` and `workspace.last` (`Ctrl+Alt+ArrowLeft` and `Ctrl+Alt+ArrowRight`, in the cycle keys'
  Workspace scope and at the same place in `navigation_chords`, so the editor, while it has the keys, stops them as it stops
  the cycle, where they move its cursor or do nothing; with the keys in another pane an open edit stops neither, since the
  switch parks it with its row: `the_session_keys_switch_from_another_pane_and_keep_the_open_edit`) switch to the first and to the last session of the block of the computer that holds the shown session, in the
  strip's order as it is now: `RowPresentation::end_row` reads `workspace_slugs`, the one owner of that order, by the shown
  session's computer, so a shown row the strip leaves out (a base row with no agent) reaches its computer's ends too, and
  names nothing when the shown session is that row already (no switch, no wheel flick, no `last_key`), when no session is
  shown, and never a row of another computer, a block of one included. `State::go_to_strip_end`
  then takes the cycle's own step (`step_to_strip_row`: resolve the row, flick the wheels toward it, `switch_to_resolved_workspace`),
  so the preview, the drawers kept per session and the strip's scroll follow as they do after a cycle key. The chords are
  `Ctrl` and not `Primary`: on macOS they are Control+Option, where `Primary` would be Command+Option, and Control with
  an arrow alone is the system's own for its spaces. Every other Ctrl or Primary with Alt default is refused by
  `no_default_chord_is_ctrl_or_primary_with_alt_but_the_two_arrow_chords` (AltGr types on Windows); an arrow types nothing,
  and the windowing library drops Ctrl and Alt from the modifiers it reports while AltGr is held (read in its source, not
  tried on Windows), so the test names these two chords as its only exceptions. Whether the system leaves the chords to the window is not checked
  (`docs/defects.md`, STRIP-END-KEYS-NOT-SEEN).
  Known changes flash; missing rows retain history. Sessions/strip share the 600 ms fade. Destroy forgets only
  labels/roots; capture supports flashes without demo rows.
  The clock is sampled separately at each changed-row insertion after projection and at each explicit demo flash
  after capture seeding, preserving the timing of `1bc65e054`.
  Behavior tests: `workspace_list::tests` and `row_presentation::tests` (among them
  `alphabetical_order_sorts_each_host_block_by_label_and_ignores_state`,
  `recent_order_puts_the_newest_status_first_and_keeps_the_selection_in_its_slot` (the older daemon's rows),
  `recent_order_sorts_by_last_activity_and_an_older_daemons_rows_by_their_status_time` (both, an older daemon's rows
  where the state order and the status time disagree),
  `a_session_started_from_this_window_is_first_whether_its_listing_or_its_reply_comes_first`,
  `changing_the_order_resorts_at_once_and_does_not_pin`, `the_order_cycles_state_alphabetical_recent`,
  `next_row_follows_the_chosen_order`, and for the end keys
  `the_end_rows_are_the_first_and_last_of_the_selected_computers_block_in_the_strips_order`,
  `the_end_rows_name_nothing_without_a_shown_session_or_a_block`,
  `the_end_rows_read_the_selection_of_a_default_row_by_its_host`,
  `the_end_rows_are_read_by_the_shown_sessions_computer_from_a_row_the_strip_does_not_hold`, and in `keybindings_tests`
  `the_first_and_last_session_keys_are_ctrl_alt_arrows_in_the_workspace_scope`, and `preview_reference_rows_match_catalog`
  for the two rows of the manual's table), and the resume round trip in `persist::resume_tests`.
- `ResultLedger` privately owns canonical owed results, the listed badge index, both checked serials and the
  hostless issuing reveal token. Replacements reset attempts; retries advance independently, and neither beginning
  an attempt, releasing reveal ownership nor abandoning an unsent attempt consumes the owed result. Admission
  requires the event dial host, active host, current listing, reveal ownership and both current serials. Cursor
  landing releases the marker and certifies the node; preview installation certifies only the matching generation
  and node after State's reply admission and source installation. Only the post-present operation acknowledges,
  with both certificates and matching displayed cursor/source nodes on the resolved row. Kept outcomes do nothing;
  removed outcomes invalidate the exact canonical identity. Prepared retirements reconcile only pending canonical
  identities before directory commitment; State applies returned reveal cleanup and badge refresh effects.
  The owner never takes State or exposes mutable storage. State retains navigation, sends,
  presentation ordering and persistence. Behavior tests: `result_ledger::tests`; the retained badge status test is
  `badge::tests::pending_nav_status_names_workspace_and_path`. The ten-fixture native registry also runs
  `replaced_result_rejects_old_tree_attempt_before_effects`, alongside the badge, retirement/disconnect and
  kept-default controls. Registration alone is not hosted execution evidence.
- `PreviewRequests` privately owns preview/concept generations, the concept fired target and driven hold,
  including private prepared changes and consumed commit tokens. It never takes State or exposes mutable storage.
  Preview and concept slots advance independently with the existing arithmetic; concept reloads share the concept
  clock without retargeting follow. ResultLedger calls a narrow lazy preview allocator only after serial admission
  and owed-entry lookup; absent results and refused serials consume no generation or badge acknowledgment.
- Reply continuations admit exact generation, dial host and optional workspace before source/page/save/status or
  ledger effects. Generation zero and repeatable current replies keep their existing admission. Concept replies
  update a matching stale editor before independently updating the matching cursor concept. A changed nonempty
  follow allocates before send, commits the target and clears caches only on success, then considers lazy drift.
  Failure consumes its number, retains target/caches and skips drift; targetless transitions clear without sending
  or advancing the clock; unchanged targets still consider drift. Matching annotation invalidation and view resets
  rearm follow without resetting clocks. Moved diagnostics retain their original targets, fields and ordering.
- Driven holds store the exact old cursor-row spelling and suppress only that derived preview candidate, at the
  existing follow point after pin/capture admission and target derivation. A different candidate releases the hold;
  landing, abort and departure clear only the hold. The owner never moves the cursor. Clocks and hold stay outside
  snapshots; restore, first visit and active reconnect reset only concept firing at their existing transition points.
  Portable proofs: `preview::requests::tests` and
  `session::result_ledger::tests::result_attempt_allocates_exactly_once_only_after_admission`; retained admission
  characterizations are `preview::fetch::tests`. These describe existing behavior, not a newly corrected defect.
- It also privately owns the fired preview target (the node the latest request asked for, distinct from the installed
  source's node), the target page, the one in-flight page request (turn or zoom re-raster), the crop host pin, the
  scale-save marker and the one `--roi` aim. Every page press, repeats included, advances the target within the
  document's bounds; it never advances from an intermediate shown page. While a page request is in flight, presses
  only change the target. Its admitted reply may draw an intermediate page, then only the latest target is requested
  if it differs. A reply clamps the target to a changed page count but never moves it back to the shown page.
  A new preview generation for a file or a scale save, forgetting/restoring the fired target, and leaving the row
  clear page intent and flight state. A turn cancels a re-raster's keep-view but waits for its reply; other re-rasters
  wait for the occupied page slot. An admitted failure releases the slot and tries only a target newer than the failed
  one, preventing error retries from looping; a failed send also releases it. Portable behavior test in the existing
  frontend unit suite: `preview::requests::tests::page_presses_and_repeats_coalesce_until_the_latest_target_is_shown`.
  Crop still takes its host pin before comparing, so a wrong host consumes it and two
  same-host crops are indistinguishable: whichever reply lands first takes the pin and the other is dropped. What a
  crop is for stays in the window's table of requests in flight, keyed by request id, and is given to that request's
  reply; the frame sent to the daemon is unchanged (`CropFor`: `Primary+Shift+a`, `preview.capture`, sends the line to the
  agent pane and moves focus there; `Primary+c`, `preview.capture_copy`, puts the same line on the clipboard through
  the window's one writer and types nothing into the pane or moves focus), so a reply is applied as its own request
  asked and a second capture before the first reply cannot lend its purpose to the first one's crop; a failed crop
  says so for both, and its event carries no purpose. The clipboard is written when the crop's reply lands, so a paste
  before the status line says `copied ROI` pastes what was there before. Tests:
  `net::transport::ops::preview::tests::two_crops_answered_in_reverse_order_each_keep_their_own_purpose`,
  `preview::keys::tests::the_region_keys_ask_for_their_own_purposes`, `preview::image::roi::tests::a_crop_asked_for_the_clipboard_copies_its_line_and_pastes_nothing`,
  `a_crop_asked_for_the_agent_pastes_its_line_and_leaves_the_clipboard_alone` and
  `input::keybindings::tests::on_a_picture_c_sends_the_region_and_the_copy_chord_copies_it_and_a_text_file_keeps_its_copy`;
  the reply's own path through `State` is not exercised by a native fixture. Save success still requires current preview admission and target equality;
  ScaleSetFailed remains unfenced and clears its marker unconditionally. An aim is certified by an installed raster
  for its row and node, retired by a non-raster install, and consumed by the render pass only while it is still the
  fired target. No stronger transaction identity is claimed. The native result fixture reaches the fired target and
  the aim through the owner's operations; its ROI assertions stay intact.
- `InstalledPreviewSource` privately owns what the last admitted preview reply installed: its mime and bytes, the node
  it answered (what `Primary+o`, `Primary+Shift+w` and `Primary+Shift+g` act on, never the fired target), its physical scale and, for a markdown reply with a
  node, the document's node and workspace. It is one Clone value: a row's snapshot carries it whole and restores it
  before the repaint, and a first visit clears it whole, so the bytes, node and calibration are always the latest
  reply's. It also holds whether the last install was the chat's picture (`chat_picture`, set only after `install_chat_picture`'s own install,
  cleared by every other, since a nodeless install is also the hello's preamble page); a row's restore keeps it. The markdown origin is not: it is the last markdown reply with a node, so after markdown A with a node, a
  PNG or a node-less markdown B replaces the bytes, node and scale and keeps A's origin (figure fetches for the shown
  markdown still need it). The coordinator repaints from an owned copy of the
  bytes; `figure_failed` stays with the markdown media and travels beside it in the snapshot. A row's restore brings
  back its fired target only when the parked bytes answered it or the daemon refused it: a target whose reply came
  after the row was left (and was dropped) is forgotten, so the cursor's follow asks for it again. A return before the
  reply costs one more fetch of the same file, bounded, never a loop (the reply that was in flight may still be
  admitted, and the follow then asks once more). The switch empties the pane's flowed text (`clear_preview_text`) before
  every restore, so a row with no installed bytes, or bytes that fail to render, never shows the row left under its
  title. The native fixture `a_row_left_before_its_preview_came_back_shows_its_own` exercises that cursor follow on
  immediate restore. An unanswered selection over a chat picture follows the same rule.
- An idle return to a row shows the parked file immediately. After 150 ms on the row and the cursor's usual settle,
  one `preview.get` reads the shown unpaged file. Restoring the session already on screen arms nothing. A quicker switch cancels the check. An existing read
  or a scale save takes precedence. A disconnected host owes its read on reconnect. A selection, page turn, zoom, watcher read or reconnect read during the settle
  spends its own generation and cancels the check. A queued read stays busy across a disconnect until its reply, failure
  or a new generation. Leaving retires a check's generation. Its wire slot stays busy until its reply, failure or
  connection end. A lost answer on a live connection can suppress later checks. Ordinary reads still work.
  During any connection's handshake and root preview preamble the window skips the check. It checks the selected
  connection again at enqueue, and the return request expires with that connection.
  Equal MIME and bytes in the return reply keep the installed source and its render unless the reply supplies a calibration. Watcher and reconnect replies
  still run their ordinary install even for equal bytes, including its retry of failed figures. Changed content goes through the ordinary install
  and render, with the same positioning as a watcher reply. The return keeps no extra scroll position.
- The drawn pane rectangle covers both columns and a preview placed in the drawer. An undrawn pane drops the check,
  as do a modal dialog, a canvas, the editor, a preview without a file node and a folder's own page. A PDF page keeps
  its parked raster. A picture with a saved scale or a pending save also skips the check. A failed scale save keeps
  its file ineligible until a read of that file succeeds. A skipped file can stay stale until the next eligible return
  or cursor move. Uncovering does not retry it.
  A file under the canvas or editor can be checked on the next return. A file whose bytes exactly match
  its folder-page Markdown is indistinguishable from that page even if the tree now lists it as a file. A lost preview event still has no recovery.
  A large picture costs a fresh daemon read and transfer of the served preview at every eligible return, including
  when every byte compares equal. Only installation and rendering of the equal reply are saved. The link cost has
  not been measured on a real connection. The fourteen return fixtures run in the native window.
- `ParkedViews` privately owns the map of parked row views. Leaving a row parks its view (replacing an earlier one),
  coming back reads a clone, a kept default row's end forgets only the parked attachment, a destroyed row's view is
  dropped, and the default row's raw-slug key migrates to `<default>` with an existing `<default>` view winning. State
  composes and applies the view; the map is reached through nothing else. A view holds its row's drawer whole, one
  `RowDrawer` (closed, or the tenant shown, never Help, and whether it stands at full height, never true for a closed
  one): `snapshot_current_workspace_ui` parks `LayoutHelp::park_drawer` (the height that is shown: it settles first, as
  the drawer's key does, so a flag the focus has made stale is not parked), a return applies it through
  `LayoutHelp::enter_row_drawer`, and a first visit is closed. Beneath the open Queue both act on the pane that gets the keys back, and
  the Queue stays open. Every way of changing the shown row reaches that one
  save and restore, because `SelectedRow::select` is visible to the session module alone and `State::retarget_workspace` is
  its one caller (the capture harness's startup seed builds a new `SelectedRow`; tests point the window at a row with
  `select_for_test`): the cycle keys, the nav pane's Enter (no pointer press reaches the nav tree, so a click is no way of changing the row), `sot-fe goto` and the
  other control commands, the move to a neighbor when a row closes, a created row. The row shown at start has no switch behind it: its drawer
  is whatever the window started with (closed, the Terminal after a relaunch, the Monitor under `--start-monitor`) and
  is parked when the row is first left. The one rare case: a relaunch whose resumed row is gone at the first list moves
  to a neighbor as a first visit, so the Terminal closes there. A full-height drawer that the focus would leave
  covered (the focus on the nav pane or the preview, which it hides) takes the focus on the entry, the one case where an open
  drawer takes it, since the frame would otherwise end the full height at once, but only for a switch a person made
  (`person_driven`: the row-step keys and the nav pane's Enter; `goto` and the other control commands, a row that closes
  and a created row pass false) and with no pane maximized. Any other arrival moves no focus, and the frame ends the
  height as it does for a focus on a covered pane by any path: a row's full height is forgotten when a request other than
  the person's own step shows it while the keys are on a pane full height covers, and when a person's own step shows it
  with a pane maximized. In a layout with no full height the
  drawer is shown open and the focus stays. The drawer's configured height (`drawer_height` of a preset), maximize and the wide preview stay
  window-wide, and the parked drawers are runtime memory (nothing of a row's drawer, its height included, is written to
  disk): a window restart starts every row closed but the one shown. Pinned by the native fixtures
  `a_rows_drawer_stays_with_its_row` and `a_rows_drawer_height_stays_with_its_row` (full height left and found again
  from a row with no drawer and from one open at its own height, by each way of changing the row, the person's own step
  and the requests nobody made from the nav pane, through `cycle_workspace` and `session_enter_key`, the handlers the
  row-step keys and Enter call, and an edit open on the arriving row shaped by the first frame; that the key handler
  `navigation_chords` hands `cycle_workspace` the person flag rests on reading, a winit key event being unbuildable), and by these `layout_help_tests`: `a_row_comes_back_to_its_drawer_at_the_height_it_left_it` (every tenant, with and without Help, on the laptop
  preset), `the_rules_of_full_height_hold_on_the_arrival_at_a_full_row` (every preset and focus, the Terminal only),
  `an_arrival_nobody_asked_for_or_over_a_maximized_pane_moves_no_focus`, `a_persons_step_under_help_opened_from_a_covered_pane_gives_the_full_drawer_the_focus` and `a_row_left_with_the_focus_on_a_covered_pane_is_parked_at_its_own_height`.
- `SelectedRow` privately owns the selected host and workspace, the pending read mark, the two-press destroy arm and
  the time a `workspace.create` was sent. Readers see the host and workspace by reference; only a switch's retarget
  and the capture harness's startup seed select a row, both parts at once. Every switch replaces the read mark (armed
  `READ_DWELL` ahead only when a person switched); each redraw takes a due mark whose row is still selected, and drops
  one whose row was left, before State sends the read flag. Every key press but a held key's repeats takes the destroy arm before its action,
  and with it the status line that asked for the second press, so only a second destroy press on the same row destroys. The create's time is taken by the next attach that switches
  rows. The native fixtures select their rows through the same operation. `WorkspacePicker` privately owns its host,
  path, listing, cursor, hidden-folder flag, return reveal and accounts: State opens and closes it and sends what its
  operations return (drill in, ascend, toggle hidden), a listing lands only when it answers the picker's own host and
  path, accounts only from that host with the first selected, and Tab cycles in range, so the native account fixture
  reaches each choice through the reply and Tab; an out-of-range index is the portable test's. The presence clock
  (`PresenceClock`) stays its own private-field value on State.
- `NavCursor` privately owns where the nav cursor lands and when its follow fires. Each frame asks it whether the
  cursor has sat still for `NAV_FIRE_DEBOUNCE`; a move restarts the wait, and a settled cursor lets the concept and
  preview follow fire. It hands out the one-shot startup selection, relaunch cursor and reconnect restore once each,
  marks a row's first Files root once, shown or parked (the README default, the marker migrating with the default row's key), holds the
  C2 pin (pinned, taken by an unpin, restored with a row's view, cleared by a first visit) and issues and reports each
  row's `project.scan` generation, a stale scan reply being dropped at its own row's latest.
- `TreeView` privately owns a tree's flat rows, its cursor and its content generation. Readers see the rows and cursor
  by reference; the cursor moves only by `select`, `select_clamped`, the arrow moves and the merges that re-anchor it
  by node id; a row is marked expanded only at request time (`mark_selected_expanded`, `mark_expanded`), so
  `apply_children` keeps dropping a reply for a collapsed parent; the root label is patched only through
  `relabel_root`. Tests build trees through the same operations.
- `Navigation` privately owns the active tree, the mode, the nav scroll, the active Modules scan root and the
  `TreeStore` of every other (mode, scope)'s tree, whose slots are private too. The store never holds the active key:
  a mode or row change sets the mode, then swaps (the departing view parks as user state with its scroll and, for
  Modules, its scan root; the entering slot comes back or an empty view does; a Files root shows the active row's
  label). A reply for a key not on screen parks: a root or a Sessions rebuild only into an empty slot or over an
  earlier parked reply (the decision is asked first, so the park log still precedes the rebuild's), a children splice
  or a scan into its slot. Parked trees are read by reference; a destroyed row's slots are purged and the default
  row's raw-slug slots migrate with an existing `<default>` slot winning.
- `RevealWalk` privately owns what the reveal walk remembers between round trips: its target, the ancestor it awaits,
  the one force-refresh it spent and a target armed for a row's incoming root. Each transition is named and ends
  exactly the parts it ended before: `start` (fresh levels), `reset_levels`, `stop` (target and level, the refresh
  memo kept), `abort` (with the memo), `clear` (with the root target: a row change, a failed result tree),
  `level_answered`, `await_level`, `mark_refetched`, `arm_root`, `defer_to_root` (reporting a root already in flight),
  `cancel_root` and `take_root`. `drive_reveal_step` and the tree replies stay State's, reading it by reference.
- `FileOps` privately owns the Files tree's in-flight file transactions: the pending Ctrl+n create and Ctrl+d delete,
  each settled only by a reply naming its node, and the upload batch with its one file in flight. The batch is pinned
  to the host and row it started on; the owner pops its queue, reads each chunk (`UPLOAD_CHUNK`) and returns it as the
  request's fields, counts a file done on its final ack, adopts the backend's resolved name from the first ack, and
  reports the host a failure must come from (the file's, else the batch's between files). A failed send or read, a
  backend failure and a reconnect end the upload and its batch; a local open failure ends only the batch. State sends,
  refreshes the destination listing and writes the status.
  When the cursored row leaves a listing the window refreshes (a Ctrl+d delete, another program's removal, or a folder
  with its rows open), `TreeView::apply_children` and a same-root `set_root` give the cursor to its nearest surviving ancestor
  among the listing's children (a folder that stays while its rows are dropped), else to the row that now stands in its place (the
  next remaining sibling), else the previous sibling, else the parent folder, never the root by default.
  Pinned by `tree::tests::a_removed_row_in_the_middle_hands_the_cursor_to_the_row_that_takes_its_place`,
  `a_removed_last_row_hands_the_cursor_to_the_one_before_it`, `a_removed_only_row_hands_the_cursor_to_its_folder`,
  `a_removed_folder_with_open_rows_hands_the_cursor_to_its_sibling` and
  `a_removed_root_level_row_in_a_reseeded_root_hands_the_cursor_to_its_sibling`,
  `a_cursor_inside_a_folder_whose_rows_were_dropped_goes_to_that_folder_not_its_siblings` and
  `a_reseeded_root_that_drops_a_folders_rows_gives_the_cursor_to_that_folder`. Limits: `set_flat` (the project scan's tree)
  and a root re-seed to a different root still fall back to the first row.
- `DriftCheck` privately owns the active row's drift cache: each `.jl` file's `file.parse` hash, the one-shot parse
  latch and failed parses' backoff records. A view takes the latch (re-armed after a failure's backoff, never past
  `FILE_PARSE_MAX_RETRIES`); a reply installs only into a latched, unforgotten path; a failure counts an attempt and
  keeps the latch; a failed send drops the latch; a `preview.changed` for the file forgets it; a row change and a
  reconnect clear it. The concept line reads one `DriftStatus` per file.
- `Editor` privately owns the preview pane's editor: the active `EditState` (its fields private: target, expected hash,
  header, baseline, buffer, discard prompt, stale banner, file node and version), the file edit whose `file.read` it
  armed, and the shaped buffer with the index of its rows and what it was shaped from, rebuilt from the edit and absent
  without one. Editing starts with `preview.edit` (`Primary+e`, in the preview pane only; a bare `e` does nothing there) and ends with Escape or `edit.exit`, the same chord, which is bound in the editor's scope alone and which the editor treats as `input.cancel`, so no prompt takes it, and at the discard question it is `edit.confirm_discard`'s chord too; from a page in the preview it is the page's (a page's chords are the window's `Global`, `Quit`, `Restore` and `Reading` actions only). A key in edit mode returns one `EditorKey`; the discard prompt and the stale banner take only their
  answers, and a stale file reload arms its `file.read` before it is sent. A `file.read` opens an edit only for the
  armed node. A save's answer settles the edit that asked, on screen or parked with its row (`State::edit_that_asked`, by the
  session and the target the request named), and no other: landed, the text that was sent is the baseline, so words typed since
  stay unsaved, and a file's new version gates the next save; refused as stale, the banner goes up. A row parks the edit, never the
  shaped buffer or the armed read; a first visit closes it. State sends, re-shapes (`rebuild_edit_preview`) and
  repaints.
  - The bar. The cursor is not a character of the shaped text (`EditState::spans` is the header, the body and the
    footer alone): the render pass draws it as a bar at `Editor::cursor_place` (`State::edit_cursor_rect`, in
    `paint_text_selections`, over the selection's bands and under the glyphs), so it cannot move a wrap. The bar is
    opaque in the edit text's color (`EDIT_TEXT_RGB`, `Solid::EditBar`, painted after the bands: `rows::edit_paints`)
    and reads by its color alone, 13.95 : 1 on the ground and 7.98 : 1 on the edit view's band, so the selection's
    moving end is told from its anchor. `rows::bar` clips it vertically
    as the text it stands on is (the same origin, `pane.y + EXTRA_TOP_PAD_PX - scroll`, and the same cut at the pane's
    top edge and at the foot of the last whole line, `MarkdownPreview::clip_bottom`, which the text's own clip calls
    too) and keeps it whole horizontally, moved in as far as the pane's edges (the text has no gutter and a letter's
    ink is not cut there, so a bar at column 0 or at the end of a full row keeps its width); it is never over a
    neighbor or the border. None is drawn where it is a bar's width outside the pane, where nothing of it is inside
    the vertical clip, or where the layout is not the body's text; every other row has one, a right-to-left row
    included.
  - Lines. One function says where lines end, for the buffer's motions (Home, End, the file's-line fallback) and the
    row index: `buffer::lines` and `buffer::end_len`, where a CRLF is one end and a lone CR, LF, NEL, LS and PS are
    each one, which is the shaper's own rule (`normalize_newlines`, which sees each span of the drawn text alone, so a
    CR that ends the body is a lone CR and the footer's lines follow it). Body line `k` is shaped line `first + k`,
    `first` found by counting back from the footer's two lines (so the header's are never counted); there is no second
    splitting. A CRLF is one position: the buffer's motions (Left, Right, Home, End, Up, Down, the page keys, a
    landing from `rows::vertical`) and its removals (Backspace and Delete take both characters; a removal that brings
    a CR and an LF together leaves the cursor before the pair) never leave the cursor or a selection edge between the
    `\r` and the `\n`, and End stops before the `\r`; so no selection edge stands inside a line end. Undo and redo
    restore a cursor that was live in the restored body, so they need no such step.
  - The index and the place. The rows are read through one `rows::Index`, built when the buffer is shaped
    (`Editor::reshape`) or laid out again (`Editor::relayout`) and never by a key, a frame, the follow or the bar. It
    is of one body, named by its revision (`EditBuffer::rev`, a number no buffer has had, taken again at every change
    of the text and at birth, so an overtyping of the same length is told from the text it was shaped from); for any
    other `place` and `vertical` answer `None` (no bar, no follow, the step by the file's lines) until the re-shape.
    `rows::place` maps a body byte to its shaped line, then to the row that holds it: the row from its first glyph
    (the least byte any glyph of it starts at) to the next row's, so the space a wrap drops belongs to the row it
    ends, and a byte where one row ends and the next begins (a word broken between glyphs) belongs to the next. The
    bar stands at the leading edge of the glyph that holds the byte (its left edge, its right edge for a right-to-left
    glyph; a byte inside a glyph stands at that edge), and where no glyph holds it (the end of the row's text, the
    dropped space) at the trailing edge of the last glyph before it in the text (its right edge, its left edge for a
    right-to-left glyph); where a left-to-right and a right-to-left glyph meet, the byte stands at the leading edge of
    the glyph that starts there, so the two logical positions either side of a direction change can share a place.
  - The step. Up, Down, PageUp and PageDown move by the row on screen (`rows::vertical`, which reads the rows the
    window draws): the cursor lands on the place of the row above or below nearest the column's x, the places of a row
    being each glyph's left edge, the end of the line on its last row and, on a row a wrap dropped a space from, the
    end of its last word. The column (`goal`, in ems of the shaped text, so a zoom between two steps leaves it) is
    kept across shorter rows and cleared by every other key, an edit and a reload; Shift extends the selection; Up
    from the first row lands at byte 0 and Down from the last at the end; PageUp and PageDown take the same step by a
    third of the pane's cell rows. Where a row involved, the one the cursor stands on or the one it would land on,
    holds right-to-left text, or the shaped buffer is not the body's text, that one step is the file's line (a Hebrew
    word on a row sends the steps onto and off it to the file's next line; the rest of the file is unaffected; the bar
    is still drawn there). Home and End stay on the file's line.
  - The selection. It is not in the shaped text (`EditState::spans` is the header, the body and the footer, every line
    in the default color): the render pass draws it as bands under the glyphs in a brush of the edit view's own
    (`Solid::EditSelectionBg`, in `paint_text_selections`, before the bar), from the rows of
    the index (`rows::selection`, through `Editor::selection_bands` and `State::edit_selection_rects`, which read only
    the rows in view). On each row a band covers each run of selected glyphs side by side (a glyph is selected where
    any of its bytes is; a row that mixes directions can have two), and a line whose end is selected has a band half
    an em wide after its last glyph (before its first on a right-to-left line), so a selected empty line shows; a
    selection that ends at a line end has none for it; the space a wrap drops has no glyph and no band. Each band is
    clipped vertically as the bar is and cut at the pane's left and right edges (`rows::band`). The copied text and
    the selection's range rules are the buffer's (`EditBuffer::selection_range`). Legibility: the band is opaque,
    `EDIT_SELECTION_BG_RGB` (61, 59, 37), the hue of the shared selection tint (252, 240, 130) at alpha 12 of 255 over
    the surface (5, 9, 23), blended in linear light as an sRGB surface blends it, so that the edit text (235, 215, 160)
    over it reads 7.98 : 1 (the bound is 7 : 1: selected text is read before it is typed over) and the band against
    the ground 1.75 : 1 (the bound is 1.5 : 1: the selection is plainly seen). Being opaque, it is the same on a surface
    that blends in sRGB. The shared tint at its alpha 140 would leave the edit text at 1.43 : 1 (the old amber selected
    text read 14.3 : 1 against the ground); the other panes keep it (SELECTION-BAND-HIDES-ITS-TEXT). A
    selected line end whose band falls past the pane's edge (a right-to-left line whose last row starts at the left
    edge, a full left-to-right row) shows nothing, the band cut away by the clip.
  - What a key re-shapes. After a key the window re-shapes only when the shaped text is no longer what the edit draws
    (`Editor::needs_reshape`: the body's revision, whether there is a selection, the unsaved edits and the banners,
    which change the footer's words): a motion, and a selection that grows or shrinks, the keys held for scrolling a
    file or for selecting, change none of them, so the bar and the bands move over the same text and nothing is
    shaped. A selection that begins or ends changes the footer, and every edit changes the text: those bring the
    buffer to the edit in place (next). The decision is in one place: `apply_editor_outcome` (what
    the window does for an outcome) re-shapes if owed after every outcome alike, the landed save's reply does too
    (the footer then says clean), and the frame checks again before it draws, so the discard prompt's raising and
    dismissal, the stale banner and a save each reach the screen at the next frame. A pane with no width (a
    full-height drawer) is not shaped for, by any caller (`rebuild_edit_preview` returns for it, and
    `Editor::owes_shaping` is false at it): the frame shapes when the width returns. The frame fits the buffer to the pane before it decides what the pane shows
    (`State::frame_shows`: the pane laid out, `State::reshape_edit_to_pane`, from `Editor::fit`, then `preview_shows`),
    so an edit with no shaped text yet (a row switched to under a full-height drawer, a `file.read` that opened one
    there) is drawn as the editor in the first frame at the pane's width, not as the read-only file with no other
    frame asked for. The fit (`reshape_edit_to_pane`): a new width lays the same buffer out again
    (`Buffer::set_size`, as the preview's text does on a resize) and rebuilds the index, and only a new text scale
    (a zoom) or a text not yet shaped shapes it again; a pane with no width (a full-height drawer) is left alone. A
    key that arrives between a resize event and its frame reads the rows still on screen.
  - In place. `Editor::reshape` edits the shaped buffer where it can and shapes it whole where it cannot. One record
    says what the text's changes were: every change of the body goes through `EditBuffer::splice` or, for an undo and
    a redo, `replace_body` (the bytes between the two texts' common start and end), and `record` folds each into one
    `Change` since the revision of the last `take_change` (`since`, and bytes `start..old_end` of that text that are
    `start..new_end` now), so edits made while the pane had no width are one change when it returns. `buffer::line_change`
    turns it into lines by the one line-end rule: the old lines it touched (the line holding `start`, the line before
    it too when a CR stands just before `start`, since a CR is read with the character after it, through the line
    holding `old_end`, a line that starts there included) and the new lines that replace them (read by
    `buffer::lines` from the first one's start to the one holding `new_end`); the lines either side are as they were,
    those after moved by the change's length. `Editor::reshape_lines` replaces those body lines, shaped line
    `first + k` for body line `k`, and the footer's line when its words differ, through `replace_buffer_lines`
    (render/text.rs: `Buffer::lines.splice` of new `BufferLine`s, each with no shaping or layout, in the attributes the
    whole-text shaping gave every line, `AttrsList::new` of the first line's defaults and `Shaping::Advanced`), then
    `Buffer::shape_until_scroll`, which shapes and lays out only the lines with no cached shaping (cosmic-text's
    `BufferLine` caches both per line; `set_text` and `set_rich_text` reset every line); the header's lines are never
    touched. The index is then built again from the buffer's cached layout (0.44 ms on a 465 KB file, release build,
    so it is not patched; the cost is linear in the lines, about 0.1 µs a line). The whole text is shaped (`MarkdownPreview::new_plain_spans`) where the buffer is not of
    the text the change starts from, or of this text with no change (a new edit, a reload, a row's restored edit, the
    first shaping), and where it is not of the pane's width and text scale; that whole-text shaping is the reference
    the in-place buffer is held equal to. A typed letter shapes one line (the whole line it lands in, however long),
    Enter two, a paste of k lines k or k + 1, a
    Backspace or Delete that joins two lines one, an undo or a redo the lines its change spans after it, a motion or
    a selection step none, and the footer's line one more when its words change (a selection that begins or ends,
    the first edit after a clean state, a save, a banner).
  - Discarding. The prompt's confirm key closes the edit and its outcome is `Closed`, as a clean buffer's Escape is
    (it was `DiscardAnswered`, which fetches nothing, in every version up to v0.7.2): the window's arm for `Closed`
    asks for the file's preview again, so after a save, more edits and a discard the preview shows the file as it is
    now. A fetch was chosen over installing what the last save wrote because it asks the daemon for the file itself
    and cannot show text older than the save; an installed copy would be the editor's bytes, which the preview's
    render of them is not. A save still in flight when the key is pressed is not waited for.
  - The follow. A key that moved the cursor or changed the text (`EditorKey::Edited`) is followed by
    `State::follow_edit_cursor`: the view scrolls just far enough, in whole lines of the shown preview
    (`ShapedPreview::follow`, counting what a wheel's easing still owes, with the pane floored at one line as the
    scroll clamp floors it), to show the cursor's row. The scroll moves in whole preview lines, so the row's foot is
    shown from one line on (`lo`) and its top up to another (`hi`); where a line does both it takes `lo` (or `hi`
    going up), where none does (a pane shorter than two rows, a row off the preview's line grid) it shows the top and
    the same key again asks for the same place, so the view never flips. It lands at once whatever `smooth_scroll_ms`
    is (an eased follow leaves a held key's row below the pane for most of its frames), moves nothing for a row
    already in view, and its row is the editor's buffer's (`cursor_place`), so that height and the preview's line
    height, which differ (19 px against a prose preview's 22), meet only in pixels. The wheel moves the edit view as
    before and the next motion or edit brings it back (a zoom, a drawer or layout chord and a line-scroll chord are
    handled before the editor and do not); a reload, a save, a restored row, a resize and the mouse follow nothing.
  - Pinned by `state_tests`. The bar's place: `the_cursor_is_drawn_at_the_end_of_a_row_of_the_text_and_on_an_empty_line_and_a_wide_or_joined_character`,
    `the_cursor_at_a_wrap_stands_at_the_end_of_the_row_before_the_dropped_space_and_at_the_start_of_the_next`,
    `a_crlf_line_and_a_lone_cr_have_places_and_the_next_line_is_found_past_them`,
    `the_bar_is_drawn_on_a_right_to_left_row_at_the_glyphs_leading_edge`,
    `the_bar_on_a_right_to_left_glyph_stands_at_the_edge_it_is_read_from`,
    `the_bar_is_drawn_on_a_mixed_row_at_every_byte_and_at_both_ends`,
    `the_edit_text_holds_no_cursor_mark_so_its_rows_are_the_bodys_own`, `the_bar_is_clipped_as_the_text_it_stands_on_is`.
    The index: `the_cursors_row_is_found_under_a_header_and_not_in_a_stale_buffer`,
    `a_text_changed_to_one_of_the_same_length_since_the_shaping_has_no_place_and_no_step`,
    `the_row_list_is_built_once_per_shaping_and_not_by_a_key_a_frame_or_a_follow`,
    `a_new_pane_width_lays_the_buffer_out_again_and_the_rows_are_those_of_a_fresh_shaping`,
    `the_edit_buffer_fits_a_pane_by_width_by_scale_or_not_at_all`,
    `a_motion_with_no_selection_owes_no_reshape_and_a_selection_or_an_edit_does`. The selection:
    `the_selection_is_drawn_as_bands_under_its_text_on_every_row_it_spans` (the rest of a line and its end, an empty
    line, the rows of a wrapped paragraph whole and in part, a selection ending at a line end, a right-to-left word,
    only the rows asked for, no color in the shaped text, a selection that starts at a line end, an empty line selected
    from its start, and a mixed row whose bands part at unselected right-to-left letters) and
    `a_selection_band_is_clipped_as_the_text_is`. In
    place: `every_edit_in_place_equals_a_fresh_shaping_of_its_text` (a walk of 1,000 random keys from fixed seeds,
    700 under a concept's header at 30 cells and 300 in a file at 23, over paragraphs that wrap, Hebrew and Arabic,
    Japanese, an emoji family, tabs, CRLF, a lone CR, a line and a paragraph separator and a file separator: letters
    wide, right-to-left and joined, Enter, Backspace and Delete anywhere and at line ends, pastes of several lines with
    CRs and LFs, undo, redo, selections replaced, edits made while the pane has no width, a save, the discard prompt,
    the stale banner, and the guards' cases, each asserted shaped whole by the count of lines shaped: a reload (an
    annotation's with a header of another length), a change pending at a new width or a new scale, another row's
    edit restored; every 25 keys and at the end the buffer's lines, attributes and layout runs, the index and the
    cursor's place equal a fresh whole-text shaping's, positions within 0.01 px, and the selection's bands cover
    exactly the glyphs with a selected byte (`bands_cover_the_selected_glyphs`, an oracle over the glyphs); then eight
    undos and redos between texts whose bytes agree across a multi-byte line end, a PS replaced by `é` among them;
    red with `line_change`'s CR rule removed, its last line taken from `old_end - 1`, its new lines cut before
    `new_end`, `record`'s union of two changes dropped, the revision guard or the width-and-scale guard removed, and
    `replace_body`'s second char-boundary step removed), `an_edit_shapes_only_the_lines_it_changes` and
    `the_footers_words_change_with_one_line_shaped` (the counts above, from a per-thread count of the lines handed
    the shaper; red with the in-place path off). The marks' paints:
    `the_selection_and_the_cursor_are_painted_in_colors_that_read` (the brushes and rects `rows::edit_paints` hands
    the painter, in order; the band the shared tint at alpha 12; text on the band at 7 : 1 or better, the band on the
    ground at 1.5 : 1 or better, the bar at 3 : 1 or better on both). The re-shapes:
    `a_landed_save_changes_the_footer_and_owes_a_reshape`,
    `escape_on_an_edited_buffer_draws_the_discard_prompt_and_any_other_key_takes_it_down` (through `Editor::press`, the
    key's own path under a key event) and `a_pane_with_no_width_is_not_shaped_for_and_is_when_it_returns`. Lines and CRLF:
    `every_short_text_has_one_row_for_each_cursor_position` and
    `from_every_position_of_a_short_text_up_then_down_and_down_then_up_come_back_to_the_row` (every text of up to six, and
    five, characters from `a`, CR and LF, and of up to four from a wide and a right-to-left letter, CR and LF),
    `a_file_whose_last_line_ends_in_a_lone_cr_has_a_bar_and_a_step_at_every_byte`,
    `no_motion_in_a_crlf_file_rests_inside_a_line_end`,
    `deleting_a_crlf_takes_both_characters_and_never_leaves_the_cursor_inside_one`,
    `a_delete_before_a_crlf_that_leaves_one_leaves_the_cursor_before_it`,
    `a_selection_that_ends_at_a_crlf_line_end_adds_no_line_to_the_drawn_text`,
    `a_selection_drawn_across_crlf_lines_maps_every_row`. The step:
    `up_and_down_move_one_row_and_stay_in_a_wrapped_paragraph`, `right_to_the_end_of_a_wrapped_row_then_down_and_up_stay_in_the_paragraph`,
    `a_step_from_inside_a_joined_character_moves_one_row`, `the_column_is_kept_across_a_shorter_row_until_another_key`,
    `the_kept_column_survives_a_change_of_scale`, `a_reload_ends_the_kept_column`, `shift_extends_the_selection_by_rows`,
    `up_on_the_first_row_goes_to_the_start_and_down_on_the_last_to_the_end`, `page_keys_take_the_same_step_by_the_pane_rows`,
    `a_lone_cr_or_separator_ends_a_shaped_row_and_is_walked_by_rows`, `a_row_with_right_to_left_text_is_stepped_by_the_files_lines`,
    `a_word_without_spaces_wraps_by_glyph_and_down_keeps_its_column`, `a_wrapped_paragraph_under_a_header_is_walked_by_rows`,
    `a_body_ending_in_a_newline_is_walked_by_rows`, `the_drawn_cursor_moves_one_row_for_each_down_from_every_start_column`,
    `a_long_texts_shaped_rows_reach_its_last_line` and the walk `a_walk_down_and_up_moves_one_row_per_key_in_every_text`
    (Down from the first byte to the end and Up back, at 40 and 23 cells, every key one drawn row, never backward,
    never inside a character, over long paragraphs, a list, a fenced code block, a table, an unbroken long line, tabs,
    Japanese and Chinese, combining marks, emoji, an empty file, one character, only newlines, CRLF throughout, one
    CRLF among LF lines, a lone CR in the middle, a CR-only file, a final lone CR, and frontmatter as a concept header
    and in a file: no text is excepted). The follow: `the_view_scrolls_just_far_enough_to_show_the_cursor_row`,
    `a_motion_that_keeps_the_cursor_in_view_does_not_scroll`, `the_wheel_scrolls_away_and_the_next_key_brings_the_view_back`,
    `a_crlf_file_is_followed_row_by_row`, `a_pane_shorter_than_two_rows_does_not_flip_the_view_on_any_row` and
    `a_follow_counts_the_distance_a_wheel_scroll_still_owes`; and in the window's own layout the native fixture
    `an_edit_view_follows_its_cursor` (`preview/editor/keys_native_fixture_tests.rs`, in `run_state_fixtures`, so only
    under a display; it puts the cursor and runs the key path's re-shape (when owed) and `follow_edit_cursor` with the
    default easing on, draws a selection over four lines through the frame and finds its bands on its rows inside the
    pane, a selection that grows owing no shaping, resizes the canvas and back, and is red with `ShapedPreview::follow` made a no-op or eased, or
    the frame's fit removed), and `an_edit_footer_says_what_the_edit_is` (the same file: an outcome through
    `apply_editor_outcome` and a save reply through `on_file_write_done` draw the prompt, take it down and say clean,
    and a pane with no width is not shaped for; red with the outcome's re-shape and the frame's check both removed,
    which is `main`'s behavior, with the guard in `rebuild_edit_preview` removed, and with `frame_shows` deciding
    before it fits; the same fixture restores an edit with no shaped text under a pane with no width and checks the
    first frame at the width shows the editor), and
    `discarding_with_the_confirm_key_closes_the_edit_as_a_clean_escape_does` for the discard's outcome.
  - Limits. The tests press through `edit_buffer_key` because a winit `KeyEvent` cannot be built outside the event
    loop, so `Editor::key`'s hand-off, `editor_key`'s call of `apply_editor_outcome` and the paint of the bar (the render pass, no
    pure test reaches it) rest on reading. On a 5,000-line, 465 KB file (`edit_keys_on_a_big_file`, a timing run by
    hand in a release build, on a second computer), a typed letter, a Backspace, a Delete, Enter, a paste of a line,
    an undo and a redo each take under 1 ms from the key to a buffer ready to draw, where each took 845 to 870 ms
    shaped whole; a selection step and a motion shape nothing. Not so: a key shapes the whole line it lands in, so a
    file of one long line costs what the whole file did (853 ms a key on a 446 KiB line, release build, measured by
    the review; EDIT-KEY-RESHAPES-A-LONG-LINE); and a key's cost still grows with the file's lines, about 0.1 µs a
    line, from the index's rebuild and `shape_until_scroll`'s walk of every line (5.5 ms a key at 50,000 lines, 4.9
    ms of it the index). The whole-text shaping remains for opening an edit,
    a reload, a zoom and a row's restored edit (about 850 ms on that file there). The paint of the bands (the render
    pass) rests on reading, as the bar's does: the native fixture draws frames with them and reads no pixel. A pane under
    about 44 px tall hides a row that is off the preview's line grid, text and bar alike (the whole-line clip). No person has used it yet.
- `ConceptSlot` privately owns the concept slot: the last `concept.read` (`ConceptInfo`, its fields private), its
  shaped body and the rect it is shaped for. A reply installs the read and its shape together; a follow's commit and a
  first visit clear both; a row parks the read alone, and its restore drops the shape until the next read. The layout
  pass resizes the shape only when the rect moved by more than half a pixel. The shaped body is built and resized but
  no draw path reads it today.
- `flowed_selection::FlowedSelection` privately owns mouse selection over flowed text: the range as buffer line/byte
  positions and the drag. A pane lends its buffer, rect, text origin, clip bottom and an optional media placeholder
  character as a `FlowedText` per call and owns none of the selection; the owner's `hit`, `press`, `extend_drag`,
  `release`, `clear`, `text` and pure `rects` copy exact UTF-8 ranges (a soft wrap adds no newline, a placeholder adds no
  text) and clip the tint to the paint bounds. Tested by `flowed_selection_tests.rs`, where a fixture pane that is not
  the preview gets the preview's copied text and rectangles for the same wrapped Unicode text.
- `ShapedPreview` privately owns the pane's flowed text: one buffer shaped for the rect the last layout pass gave it
  (resized only when the rect moved by more than half a pixel), the scroll in body lines, the
  definition-line anchor, the `ScrollMotion` that spends a person's scroll over frames, the refused-hello overlay and a `FlowedSelection`. Its `hit`,
  `press`, `extend_drag`, `release`, `clear_selection`, `selected_text` and pure `selection_rects` operations lend the
  selection the text origin, top padding, scroll and media placeholder; the render pass tints the clipped rectangles before painting glyphs.
  Installing a buffer clears selection, scrolls to the top and raises its `generation`. The shown markdown walked again in
  place (`State::reflow_markdown_preview`, `ShapedPreview::reflow`: a formula's, a figure's or a fence's reply, good or failed, or a pane whose size changes a formula's) raises it too, so a
  reflow at the top in the same rect is a change the report's signature sees (`every_install_is_a_new_generation_at_the_same_scroll_and_rect`), and moves nothing a person looks at: the row at the
  pane's top stays where it is, found in the new buffer by its top-level block, its line and its wrapped row, and inside a table by the table's row (`MarkdownPreview::same_place`, `block_lines`,
  `MediaBlock::Table::rows`), so the scroll can rest past a whole line (`rest`, until a place is asked for by its line or an end is met); what a scroll still owes stays owed; and the selection keeps its text unless an end of it lies past a change in
  its own line (`FlowedSelection::carry`). Tests: `a_reflow_leaves_the_text_at_the_panes_top_where_it_is`, `markdown::tests::a_place_is_found_again_in_another_walk_of_the_page` and the
  State fixture `a_formulas_reply_moves_nothing_a_person_looks_at`. A file's new bytes, a text-size step and a row's return are installs and start at the top. A covered pane has no size, so `layout_markdown` leaves the text the
  rect it was last seen at: a page read, walked or resized for under a cover is laid out for the pane it will be uncovered in, and its
  formulas are asked for at that size (`prepare_media`); nothing of it is painted, hit or reported as lines meanwhile. Under the Projects overview, which
  covers a pane that keeps its size, the page is laid out and its formulas asked for as they stand, and nothing of it is painted (`until_the_page_draws_the_overviews_pane_is_blank`). A row switch, Escape in the preview
  and opening edit mode also clear selection. `released_selection` answers the file's text: a plain or token buffer's
  own range and text, rendered markdown's source lines whole (`TextOrigin::Rendered`), and nothing for a rendered buffer
  with no map (`TextOrigin::Unshared`). `lines_in_view` answers the file lines (1-based, inclusive) of the rows drawn whole between the pane's text top
  and the clip's foot, from the same origin and clip as the selection's rectangles: a plain or token buffer's lines, rendered markdown's source lines
  through `SourceLines::lines_of`, a wrapped line once, and nothing for a buffer with no map or no row drawn whole; it walks the layout, so it is asked only when a
  report is sent. Test: `the_lines_in_view_are_the_rows_the_pane_draws`. The text scope's `preview.copy_selection` copies rendered text on
  Primary+c or Primary+Shift+c; `Primary+y` still copies fenced code sources. Selection does not cover MarkdownMedia's wide
  table buffers, math images, image previews, the concept pane or double-click word selection. A
  sent `preview.get` arms its anchor; the reply consumes it and scrolls to the definition only for a code reply to the
  request that armed it; a cursor move within the shown file re-anchors only on a real change of line. Scrolling is
  named: by a signed step stopping at the top, top, end, each an ask at the event's time and a length (`[display]
  smooth_scroll_ms`, 0 to 1000, default 150; zero lands at once), never a move. The scroll is fractional body lines, whole at rest;
  `advance`, run by the layout's clamp each frame, resolves an End against that layout's end, spends the owed distance
  (a person's travel past one pane height at once), stops it at the top or the end, lands a rest on a whole line and
  answers whether frames must keep coming. A new file, a reply's anchor and a change of the drawn buffer (edit mode
  opening or closing) move at once and owe nothing; a cursor move's re-anchor and Home and End ease. The drawn offset
  (`scroll_px`, which the hit test, the selection and every paint read) is on a whole physical pixel between lines
  (`a_wheel_moves_the_preview_over_frames_and_its_hit_test_follows`, `home_and_end_ask_their_whole_distance_resolved_at_the_layouts_end`,
  `a_new_file_and_a_change_of_buffer_end_what_is_owed`, `a_zero_length_scroll_lands_at_once_and_an_edge_drops_what_is_owed`,
  `a_reanchor_inside_the_file_eases_and_a_reply_anchor_lands_at_once`, `an_edge_stops_the_motion_at_the_frame_that_meets_it`,
  `a_reanchor_after_a_wheel_step_lands_on_its_line_not_beside_it`, `the_last_ask_wins_over_an_end_not_yet_resolved`). Every
  call site asks with `State::scroll_ask` (the event's instant and the one length, `settings.smooth_scroll_ms`), so the length is read in one place; a harness instance
  (`ephemeral`, any `--capture`) has it set to 0 at start by `Settings::for_harness` (`a_harness_instance_asks_with_zero`), because its idle
  loop returns before the pacer can schedule the next frame, and the native fixture, whose window is such an instance, sets its own 150 ms.
  The State glue is pinned only for the wheel: the native fixture `a_preview_scroll_moves_over_frames_and_comes_to_rest`
  (which runs only under a display) drives the wheel's call site and `clamp_preview_scroll`'s `mark_dirty`. The keys'
  eight call sites in `preview/keys.rs`, Alt+Up and Alt+Down in `input/global_keys.rs` and the re-anchor in
  `preview/fetch.rs` rest on reading, like the other State handlers.
- `ScrollMotion` (`motion.rs`, a leaf module with no `impl State`) privately owns the owed distance, its deadline and the
  last spend's time. `ask` adds a distance and restarts the deadline from the ask's time (a zero length answers what to
  apply at once); `spend` keeps `owed * ((deadline - now) / (deadline - last))^3`, so the sum of every spend is the asked
  total and the last of it lands `length` after the last ask, spends all of it at the deadline, and spends at once
  whatever is owed past the pane height it is given; `finish` and `stop` end it. It knows no pane, edge or unit; the
  strip's motion stays `StripMotion`. Behavior tests: `motion_tests` (`an_ask_comes_to_rest_exactly_its_length_after_it_on_the_asked_total`,
  `the_first_frame_already_moves_and_the_steps_shrink`, `the_curve_is_a_cubic_ease_out`, `a_second_ask_continues_from_where_the_view_is_and_restarts_the_length`,
  `what_is_owed_past_a_pane_is_spent_at_once_at_the_next_frame`, `a_zero_length_applies_at_once_and_owes_nothing`,
  `finish_and_stop_end_the_motion_and_an_ask_that_cancels_owes_nothing`, `a_frame_at_or_before_the_ask_moves_nothing_and_a_late_one_rests`).
  Whole rows (`ask_rows`, `spend_rows`, `rows_owed`, `finish_rows`, for the cell panes) add the one field it keeps for
  them, the carry: the distance spent minus the rows shown. A frame shows the spent distance rounded up in the direction
  of travel, so the first row shows at the first frame and a one-row step is that row; the motion ends with the frame
  that shows its last row (no frame is drawn for a roll with nothing more to show), so the rows
  shown total the rows asked (`whole_rows_move_the_first_row_at_once_and_end_with_the_last`,
  `a_zero_length_in_rows_applies_at_once_and_stop_drops_the_carry`). The preview and the Chat view (in pixels) and `terminal::vt::RingRoll` (in whole rows) use it; a
  pane's ask, spend and edges are that pane's.
- `terminal::vt::RingRoll` owns the one rule of a person's scroll over a terminal's ring, for the agent pane, the
  Terminal drawer and the REPL drawer (whose offset from its tail moves as a ring's does): a `ScrollMotion` in whole rows and whether the ask reached the live tail. Every move goes through the
  owner's `ring` closure (rows to move by, none to read; the offset after), so the emulator's offset stays the one
  position. A move that comes up short (the ring's end, the live tail) stops the roll. An ask that reaches the live tail
  (the offset, what is still owed and the rows asked sum to zero or less, or a later ask toward the tail while one is
  pending) lands on it when the roll rests, however many lines arrived while it ran, and so does a switch's finish; an ask that stops short keeps the relative rule, the emulator holding the view steady as
  lines arrive (`a_scroll_that_reaches_the_tail_lands_on_it_whatever_arrived_and_one_that_stops_short_stays_steady`,
  `a_second_ask_toward_the_tail_keeps_the_landing_the_first_earned`, `a_switch_parks_a_tail_ask_on_the_tail_whatever_arrived`;
  the Terminal drawer inherits the rule through the same type, its own tests having no way to make a shell print between two frames).
  `met_end` stops a roll toward the far end that a pane learns of only when it draws (the REPL's top).
- `RasterView` privately owns the image pane's view of one raster: its texture, loaded and served dimensions, zoom,
  pan, the visible source-pixel ROI, the visible rectangle of any shown raster (`visible`: a PDF page's too, in served pixels with the zoom, recorded by the render pass
  from the same computation as the ROI and cleared with it, so a frame that draws no raster, a covered preview, leaves none; test
  `the_visible_rectangle_is_kept_for_any_raster_and_the_roi_for_an_image_only`), the per-directory, per-size view carry and the carry parked at install. A decoded
  raster installs; unless a page re-raster keeps the view, the view resets to fit and an image node's cached
  neighbor view is parked. Each frame clears the ROI and, with a raster shown, frames the canvas: a ready `--roi`
  aim wins over the parked carry, a degenerate solve is logged and dropped, then zoom and pan are clamped to the live
  geometry. State computes the ROI for an image node, which the owner records and writes through to the carry
  outside the quantization window; State echoes an applied aim and draws the quad. Keys reset, pan and step the
  zoom (1.25x below 1.5, whole steps above, pan scaled to keep the center).
  An SVG file (`image/svg+xml`, `preview_route`'s `Svg`) is drawn by the worker into the same `RasterView`, never on the
  window's thread: `show_svg_preview` asks `SvgPreview` (preview/image/svg_preview.rs) for a `Fit` job (the pane's size
  in physical pixels as of the last layout (`PaneRects::preview_px`, the cells times that frame's cell size, so a read
  between a text-scale change and the next layout is the pane's own), `NO_PANE` (1024 square) before a layout, and the
  GPU's texture limit), the child works the size out from the file's own (`svg_fit_dims`: the SVG's aspect, the pane's limiting side,
  no side past the limit and no more than `MAX_RASTER_PIXELS` in all), and the runner refuses a reply past either
  limit at its header (`Ask::accepts`). Until the picture is drawn the SVG's text is shown, as any text file's; then
  `apply_svg_step` uploads the picture (filtered Linear, view at fit, no carry) into the `RasterView`. `SvgPreview`
  keeps the last two outcomes, each with a digest of the file's bytes (SHA-256 and the length), never the bytes: a
  drawn picture with the ask it was drawn for, a refusal for the file alone. An equal preview (equal digest and ask,
  whatever the generation) is installed from a picture with no child, so a switch between two rows that each show an
  SVG draws neither again; a refused file costs one child, not one per return or per size. While a picture of the
  shown source is installed, a render of that source at another size (a text-scale change, a layout that moved the
  pane) leaves it up (`Step::Held`) until the new picture replaces it: the SVG's text never replaces a picture. One job is in flight,
  keyed `PREVIEW_KEY` (a key no figure URL holds), of the pane's generation; a second `show` of the same generation
  while it is in flight submits nothing, and an outcome of another generation (a departed source's `Stale` or a late
  outcome after a resubmit) is ignored. The frame's one step, `settle_frame`, tells the worker the pane's generation,
  drains it once and hands each outcome to its owner (the preview by `PREVIEW_KEY`, a math snippet by its key's prefix to `MarkdownMedia::settle_drawing`, else `FigureStore`); the window keeps the
  upload (`settle_svg_draws`, called by `frame_upkeep`, and `apply_svg_step`). A refusal says `svg not drawn: <the
  drawing's or the runner's first line>` on the status line and in the preview's box (`svg_not_drawn`, no control character) and the text
  stays, the old raster hidden. A refusal that arrives while a picture of the same source is up leaves the picture
  with the line until that source is next rendered; that render finds the refusal kept, and the picture goes for the
  file's text and the line. A refusal is the file's alone, so one bound's end (`Ended`, such as `took past 10 s`, which
  depends on the size asked) refuses the file at every size until it leaves the two kept slots. A file that is not UTF-8
  shows one line saying so, never an earlier file's text or picture: `render_preview_source` checks UTF-8 once, before
  markdown and plain text take their text, so every mime reaches it (a `tokens+json` that fails to decode installs
  nothing, as before). An SVG is not an image node
  (`is_image_node_id`): it has no ROI, crop (`Primary+Shift+a` says an SVG cannot be cropped), scale bar, caption or drawing, since
  the daemon can decode none of them (drawing over an SVG is not built: `d` over any shown picture that is not an image file says the words
  `preview::image::ink_input` names, on the status line and in the box, `drawing_over_a_picture_that_is_not_an_image_file_names_the_two_ways_to_draw`; over the SVG's text `d` resolves to
  no action, as over any text file, so it says nothing there: the route that would say it is about 10 lines, left because the state is
  transient or the refusal's own status line explains it; the key's reach and the label's action rest on reading, the test pins the line's choice and words).
  Limits: a zoom past fit enlarges the raster's pixels (no re-raster at zoom); a pane resized after the draw scales the
  picture until the preview is next rendered; a text-scale change shows the kept picture when the pane's pixel size is unchanged and otherwise draws
  again with the old picture up; a row switch back shows the kept picture (view at fit, no carry); the window's heap
  holds up to two kept pictures of at most 64 MiB each (RGBA, 16 Mpx), and no kept file bytes; each submit copies the
  file's bytes once for the job (up to `PREVIEW_BINARY_CAP`, 512 MiB, for a file the daemon serves as `image/svg+xml`),
  which the worker holds until its draw ends, and the digest reads every byte once per source on the window's thread
  (SHA-256, not timed); `.svgz` is not served as `image/svg+xml` by the daemon (`mime_for_path`) so it is
  not drawn; an SVG over `PREVIEW_TEXT_CAP` shows the large-file line, not its text, until its picture is drawn. Tests:
  `a_preview_is_routed_by_its_mime_an_svg_to_the_picture_not_the_raster_decoder_or_the_text`,
  `the_svg_raster_fits_the_pane_keeps_its_aspect_and_stays_under_the_texture_limit`,
  `the_svg_raster_is_bounded_by_area_and_a_huge_declared_size_draws_small`,
  `an_svg_that_will_not_parse_says_why_for_the_status_line`, `an_svg_is_not_an_image_node`,
  `a_capture_of_a_shown_svg_says_it_cannot_be_cropped`, and in svg_preview_tests.rs (a stand-in draw)
  `a_current_preview_installs_its_raster_and_a_stale_one_does_not`,
  `an_equal_preview_is_installed_from_the_cache_without_a_draw`, `two_outcomes_are_kept_and_the_oldest_goes`,
  `a_refused_preview_is_not_drawn_again_on_return`, `a_refused_file_is_not_drawn_again_at_another_size`,
  `a_picture_stays_up_while_its_redraw_is_with_the_worker_and_never_across_sources`,
  `a_second_request_of_one_generation_starts_no_second_job`, `files_of_one_length_are_not_taken_for_each_other`,
  `a_late_outcome_of_a_departed_generation_does_not_undo_the_job_in_flight`,
  `a_figure_and_the_preview_each_settle_through_the_one_drain` and
  `a_preview_the_worker_will_not_take_is_refused_at_once`; the child's fit ask in tests/svg_child.rs
  (`a_fit_ask_is_drawn_at_the_size_the_child_works_out`, `the_runner_returns_a_fit_ask_at_the_childs_size`,
  `a_fit_reply_past_its_cap_or_the_pixel_budget_is_refused_at_its_header`); and the native fixture
  `an_svg_preview_is_a_raster_and_a_broken_one_is_its_text` (through the real child, the frame's own `frame_upkeep`:
  after a layout, the text shows until the picture is installed at the pane's size, the same file again is installed at
  once, a text-size change leaves the picture up, a file that is not UTF-8 says so, one per route (`text/plain`, `text/markdown`, `image/svg+xml`), each right after a
  picture over an earlier file's words, a broken one says why).
- `PageView` privately owns pagination (ADR 0021): a reply's page extras set the page or clear it; a reply that
  re-rastered the page on screen records its zoom and arms a one-shot keep-view the raster install takes; any other
  resets the raster zoom to fit. A row's parked view keeps its page, and its restore applies it before the repaint
  (a first visit clears it), so a restored document keeps its sampler, its page keys and its title
  (`a_restored_row_keeps_its_pdf_page_and_a_row_without_pages_gets_none`). `FigureOverlays` privately owns what is drawn over a figure: the sticky scalebar
  toggle (disabled when a scale save fails), the caption store, the labels shaped each frame outside the render pass
  (cleared whenever their overlay is not drawn), and the caption band published before the image rect is derived, so
  the keyboard zoom ceiling uses the same reduced pane.
- `FigureStore` privately owns the markdown figures by literal URL: the decoded bitmaps (kept across navigation),
  the fetches in flight and the terminal failures. A fetch is sent only for a URL that is none of the three; a reply
  settles its URL, then installs or fails it; an unresolvable local URL fails at once. An SVG reply is the exception:
  `route_reply` never draws it on the window's thread but submits one job to the drawing worker, keyed by its URL under
  the pane's generation, and the URL stays pending until the outcome; the window decodes only what `route_reply` hands
  back (`Reply::Raster`). Each frame `svg_preview::settle_frame` tells the worker the pane's generation and hands every outcome it
  returned to its owner (a figure's to `settle_drawing`), and the window (`on_svg_settled`) uploads a picture or reflows. Drawn, it is installed onto 800 by 600
  pixels (`FIGURE_SVG_SIZE`); refused (the worker's words, a bound's end, a full queue or no worker thread), it fails
  like an undecodable figure, terminally until a fresh markdown reply; stale, it leaves `pending` and one reflow lets
  the walk fetch it again under the new generation. Only the outcome of the generation a URL's job was submitted under
  counts: a departed generation's `Stale` can arrive after the new one submitted the same URL, and is ignored. Tests
  (preview/image/figures_tests.rs, a stand-in draw): `a_figure_stays_pending_until_its_drawing_settles`,
  `a_raster_reply_settles_its_url_and_comes_back_to_decode`,
  `a_refused_figure_is_not_drawn_again_until_a_fresh_reply`, `no_figure_url_can_hold_the_previews_key`,
  `a_stale_figure_is_fetched_again_under_the_new_generation`,
  `a_late_stale_after_a_resubmit_does_not_undo_the_pending_job` and `a_figure_the_worker_will_not_take_fails_at_once`.
  Limit: the window's two calls to the store (`on_figure_loaded`, `frame_upkeep`) and the upload need a GPU and have no
  test.
  Failures report to the walk as zero-size metrics, are cleared only by a fresh markdown reply or a first visit, and a
  row parks and restores its own.
- `MarkdownMedia` privately owns the rest of the markdown media. Math and token requests go out only for keys
  neither cached nor in flight; a reply caches, settles its key and asks for one reflow; a formula whose picture will not
  come is settled as failed and asks for one too (its rule is below, with the math draws); a figure's landing or failure asks for one too, and the frame takes it once. A table
  set holds an entry for every table of the page, keyed by its rendered text and metrics, each holding every row of
  its table, none shaped at first; the set belongs to a page (`TablePage`: the row and the file), another page's returns the shared horizontal scroll to the left,
  and the same page keeps at the left edge the character of the column that stood there, whatever its tables became by a reply or a change of the file (`show_tables`, `TableBufferEntry::same_left`,
  `a_page_scrolled_sideways_keeps_the_text_at_its_left_edge`; the widest table's, since the scroll is shared; nearly so in a table with text wider than the face's advance); the scroll is
  clamped each frame to the widest table. When the page's tables change, each one that is the same keeps its buffer and
  its shaped rows, and only the others are made again. Every row is shaped at most once. A row in view is shaped by the first frame
  not deferred whose pane shows it (`TableBufferEntry::rows_in`: from the first row whose foot is below the pane's top
  to the last that ends at the bottom of the last whole row the pane holds, the draw's clip; no margin; `show`): a
  reply's frame, the frame after a return with no set kept, the frame after an uncover, a text-scale step and a scroll
  each shape the rows then in view that are not shaped yet, so a row that comes into view by scrolling is shaped and
  drawn in the frame it arrives, and a page step or a jump past many tables shapes only the rows where it lands. A
  frame not deferred that shapes no row in view shapes rows of the shown set beyond the view, those nearest the pane
  first (then by table and row, so a table with no place goes last; `MarkdownMedia::shape_beyond`), until
  `BACKGROUND_SHAPING`, 3 ms, has passed since that shaping began, so at least one row. The budget is the time itself, since no
  count of a row's text follows its cost: cosmic-text shapes a word for each break opportunity and one for each
  space, so padding and CJK text cost what their words do not say. A row that alone takes longer than the budget is
  still the unit, and one row can be any length (a row padded to a 3,000-character cell takes about 14 ms, one of
  2,000 one-letter words about 18): that floor bounds a fill frame and a first view alike. No test pins the budget's
  value (a frame given a budget of zero passes every test); the value is measured. Every frame that builds
  tables (not one under a cover or with no markdown shown) marks the pacer dirty while the set holds a row not shaped
  (`has_unshaped`), so the frames go on until the set is whole and stop there: each such frame shapes at least one
  row and each fill frame but the last shapes for at least the budget, and nothing makes a row unshaped again, so a set is whole
  within as many frames not deferred as it has rows left, and within one more than its rows' shaping time over the
  budget. A fill frame is 3 to 4.5 ms longer than the same page's frame with nothing to shape, or longer by its one
  row where a row takes more than the budget, and the next frame comes the pacer's 8.3 ms after its end, so the time
  to a whole set grows with the shaping time of the page's tables, and the UI thread is about half busy until then,
  more on a page whose rows each take longer than the budget (the frames and times measured are in
  `docs/defects.md`, PREVIEW-TABLES-FIRST-VIEW-SHAPES-ALL). Once it is whole a wheel step, a page step and a jump
  shape nothing. A frame that shapes rows in view, such as a person's key or scroll onto rows not shaped, shapes none
  beyond them. The bound per frame is the rows the pane shows, or the budget and one row more, so no frame waits for
  a whole table; a first
  view, or a page step or a jump onto rows not shaped yet, costs a pane of rows, which for a pane full of wide rows is
  the largest preview cost for a page of tables (its costs are in `docs/defects.md`,
  PREVIEW-TABLES-FIRST-VIEW-SHAPES-ALL). The rows beyond the view are shaped only in frames that build tables: never
  under a cover, with no markdown shown or in a deferred frame, and only in the shown set, so a set left for another
  page or size waits, kept or not, and a kept set taken back goes on where it stopped. A harness or capture instance's
  idle loop returns before the pacer can schedule a frame (`about_to_wait`), so there the rows beyond the view are
  shaped only in the frames it draws for other reasons; the native fixtures draw every frame by `redraw`, so the rows
  each frame shapes are the same at every run. A table's buffer starts at its first row in view (cosmic-text's scroll, set
  every frame), so the drawing yields that row and those after it up to the first not shaped, and the table is drawn
  from that row's place (`drawn_top`) when that row is shaped; otherwise its place stays empty this frame, at its
  final height. Only a deferred frame leaves a row in view unshaped, so only a deferred frame draws a table short of
  its rows in view or not at all, and the next frame draws them. Nothing a row's shaping changes is read
  elsewhere: the walk reserves each place from the rendered line count, and a row wraps no line (`Wrap::None`: a row
  wider than its 10,000 px buffer stays one drawn row), so its rows fill exactly its place and the page's layout is
  the same before and after; its natural width, which the clamp reads, is known before shaping, the widest line's
  characters at the monospace face's advance (`render::text::monospace_advance`). For text the face draws at that
  advance (ASCII, box and block characters) the clamp does not depend on what is shaped. A row with wider text (CJK, an
  emoji, a tab: a glyph from a fallback face or at another advance) raises the width when it is shaped, in view or
  beyond it, so the clamp can grow during the fill and never falls, and a row in view is shaped before the clamp is
  read, so no cell in view is out of reach (a review's example: a table of 30 plain rows and one CJK row at its foot
  is 214.20 px wide by the estimate and 295.80 px once that row is shaped, the width shaping it whole gives). The
  buffer's width, height
  and metrics never change after it is made, since any change of them lays out every shaped row again. The other
  readers of a page with tables read no table buffer: a selection, its copy and the source lines it shares with the
  agent, and the hit test, read the markdown buffer, where a table is one placeholder that adds no text; cells hold
  no link (`table::walk_cell` keeps their text). A set is not thrown away for a row's leaving: the set of another page, or of this page at another text size, is kept (`park`), newest first, one for a page at a
  text size, its last: the versions a page's tables go through as its formulas arrive are not kept (kept, they pushed other sessions'
  sets out of the budget; `a_page_has_one_set_at_a_text_size_whatever_its_tables_became`), within `PARKED_TABLE_BYTES`, 200,000 bytes of rendered table text (the
  text `build_table_block` makes, box-drawing characters and padding included, not the markdown file's bytes), charged
  for every table it holds, whatever rows are shaped. In a reader's terms: one file of the diagnosed size (140,198
  bytes of table text) stays warm beside the shown set, or any number of others that total at most 59,802 bytes;
  three such sessions stepped in turn are all cold at every step, each arriving as a first view. A document with more
  table text than the budget is never kept: its return from another row, and from markdown not shown, is a first
  view. A byte of rendered table text held 76 to 520 resident bytes shaped in the measurements (the worst is padding:
  a table with one long cell pads every row to it), and a row not shaped holds its text alone, so the kept sets hold
  up to about 104 MB beside the shown set. Nothing bounds the shown set: the text cap bounds the markdown file, not
  what its tables render to (a 28 KB file with one 3,000-character cell and 2,000 short rows renders 6 MB of table
  text, `docs/defects.md`, PREVIEW-TABLE-PADDING-AMPLIFIES). A kept set is taken back (by `show_tables`, before the set it replaces is kept, `a_kept_set_is_taken_back_though_the_two_do_not_fit_the_budget_together`) only for the same
  table texts, in the same order and count, at the same font size and line height (`built_from`), with the rows it
  had shaped: those are drawn at once and the others are shaped as they come into view; its width is fixed and its
  color is applied at the draw, so nothing else shapes it. Both sizes are in the key, so a set shaped at another size
  is never drawn and the tables follow a text-scale step, at the cost of the rows in view per step (the step back takes
  the earlier size's set when it is kept). A pane resized shapes the rows it newly shows and none again, since the
  buffers do not depend on the pane. A frame shapes no table when it shows no markdown text (the set it holds is kept
  if within the budget), and when a full-height drawer or a maximized pane (`preview_covered`) or the Projects overview covers the preview: a
  covered preview builds nothing and keeps the set it holds and the tables' horizontal scroll, whatever the set's
  size. Uncovering draws that set at once when the page and the text scale are unchanged: each table from its first
  row in view up to the first not shaped, which is all of them once the set is whole. Limit: an uncover that shows a
  table whose first row in view was never shaped draws that table empty in the uncover frame, and one that shows
  more rows than were shaped draws the rest a frame later; main shaped every table in the page's first frame and had
  neither. It needs the cover to come before the fill reached those rows, within about 0.2 s of the page's first
  view (the fill stops under a cover), so a page that arrives by itself while the person is at the drawer key. When
  the page or the text scale changed under the cover (a file rewritten, another file previewed, a text-scale step, a
  row arriving under the cover), the uncover frame draws no tables and the next frame shapes the rows in view. A frame
  shapes none, either, when `MarkdownMedia::defer_next` was called: `switch_to_workspace` calls it (a row's first
  frame), and so does every frame that shows no markdown or covers it, so the first frame that shows the tables again
  (a row switched to under a cover, a picture or the editor gone) defers too; `prepare_media` takes the deferral on
  every frame, so it never outlives the frame that spends it. A deferred frame takes back the page's kept set or
  builds the page's set with none shaped, so it holds no set of another page, draws every pane with the place of a
  table that has a row in view not shaped empty (nothing moves), marks the pacer dirty when such a row waits, and
  leaves the shaping to the next frame. So a return to a row whose set is kept, at the pane it left, shapes no row:
  on a page of about 130 KB of table text, its set whole or left mid-fill, the table stage of its first frame took 11
  to 37 microseconds and the frame 3.6 to 8.8 ms in three measurements (2026-11-22; the rest is the document's own
  text work, which the next frame does not pay, and the numbers move with the host's load). A page restored from parked bytes with no kept set (an evicted set, a text scale changed while away) draws
  its text first and its rows in view a frame later, in that frame. A page that arrives as a reply (a row's first
  visit, a `preview` command into the shown row, a file that changed while the row was away) shapes its rows in view
  in the reply's own frame: that frame is not deferred, because a document that changes every few hundred ms would
  blank its tables for a frame at each change. Each change of a table makes that table again and starts its fill again, so a file
  rewritten about once a second costs more of the UI thread than main did, which shaped it in one frame, where that
  frame was short (about 200 ms), and about as much where it was long, while its longest frame is a third of main's or
  less (measured in PREVIEW-TABLES-FIRST-VIEW-SHAPES-ALL). Not built: the cheap shaping mode. Tests, in
  media_store_tests.rs:
  `a_set_left_is_taken_back_for_the_same_sources_and_metrics_only` (each input of the key changed alone),
  `the_sets_kept_stay_within_the_budget_oldest_first`, `a_set_is_charged_its_rendered_bytes_whatever_it_holds` (a
  padding-only table: the charge is its bytes and each padding character is a shaped glyph),
  `the_real_budget_keeps_a_set_at_it_and_drops_one_past_it` (at `PARKED_TABLE_BYTES` itself, with its capacity and
  worst-case memory), `only_the_rows_in_view_are_shaped_and_a_kept_set_comes_back_as_it_was` (the rows of three
  tables a pane shows, a deferred frame's wait, the place each is drawn from, a row not shaped again, and a set kept in
  part charged whole and taken back with its rows),
  `the_rows_beyond_the_view_are_shaped_nearest_first_until_the_budget_has_passed` (rows padded from 1 to about 300
  characters and short ones: a budget of zero shapes one row a call whatever its text, nearest the view first and
  then by row, the table with no place last, none once the set is whole, and no limit shapes every row left in one
  call); in
  tests.rs `a_table_row_is_one_drawn_row_however_wide`,
  `a_tables_width_is_known_before_it_is_shaped_and_shaping_never_lowers_it`,
  `a_tables_place_is_paired_by_its_index_among_the_tables`,
  `a_table_shaped_row_by_row_draws_what_whole_shaping_draws` (a table of the fixture's kind and one of ordinary words,
  at 60 seeded pane positions and four sideways scrolls: exactly the rows shown are shaped, and the rows drawn, their
  places and every glyph's face, id and position are within 0.01 px of a table shaped whole, by the draw's clip) and
  `a_table_whose_first_row_in_view_is_shaped_draws_its_rows_up_to_the_first_not_shaped` (a deferred frame's pane of
  20 rows of which 8 are shaped draws those 8 as a table shaped whole does, and a pane whose first row is not shaped
  draws nothing); the
  native fixtures `a_row_of_wide_tables_arrives_without_shaping_them_in_its_first_frame` (seven tables, about 100,000
  characters of table text: the shaped rows each frame leaves are asserted, for a return, a cold arrival, a covered
  preview, an uncover with and without a kept set, a page changed under the cover, a deferred frame that holds no set
  of another page, a deferral outliving its frame and a deferred build's mark of the pacer, and a page over the budget
  through a cover with its rows and their scroll; the one time bound is relative to the same window's own shaping of
  the rows in view) and `a_page_of_tables_shapes_only_the_rows_in_view` (five tables of 60 rows, each taller than the
  pane: on each path each frame's shaped rows are asserted against the rows in view in its layout, every one of them
  shaped, none beyond them in a frame that shaped one, and at least one beyond them in any other frame not deferred
  while rows are left, how many being the time budget's, so printed and not asserted; a page step straight after a
  first view shapes the rows it lands on and none beyond, the frames after shape rows beyond the view, and once they
  have reached the rows a wheel step brings into view the step shapes none in view; a covered preview, the canvas and
  a deferred frame shape none and the set goes on after; a set left for another row and for the canvas comes back
  with its rows and their shapings; the set is whole within as many frames as it had rows left, and then the frame
  asks for no other and a wheel step, a page step and a jump shape none;
  a pane made shorter and taller again shapes no row twice; a text-scale step shapes the rows in view and the step back
  takes the kept set back; and the clamp, the places, the page's height, the hit test and a selection across a table
  with its source lines are the same before and after shaping; its one time bound is relative to the window's own
  shaping of every row of the page). Limit: the glyphon pass that draws the
  buffer from `drawn_top` rests on reading (the unit test reproduces its choice of rows with its own overlap test);
  the fixtures read no pixel. A math SVG is drawn by the worker, never on the window's
  thread: the paint pass (`prepare_media`) collects the shown snippets that want a raster (`MathSvg::wants_raster`: not
  drawn, and not asked under the pane's generation) with each one's pixel size, and `request_rasters` asks for them as
  one batch (`SvgDraws::submit_batch`: one child for the frame's snippets, and for every other batched job waiting),
  marking each asked under that generation and at that size. A snippet with no picture is asked once per generation: a refusal is terminal for it
  until the source is installed anew (a later generation asks again) or its entry is replaced by a fresh reply. One that has
  a picture is asked for again only when its place has become larger by more than a pixel (a wider pane, a larger text size), once for each such
  size, the picture it has standing meanwhile and for good if the new one is refused; a smaller place is painted from the picture there is, by one scale for both
  sides (`fitted`, `a_picture_keeps_its_shape_in_a_place_too_small_for_it`). A later frame asks nothing (`a_raster_is_asked_for_again_only_at_a_larger_size`). An outcome counts only if the snippet was asked under the generation it
  carries (`settle_drawing`): a departed generation's `Stale` can arrive after the new one asked again, and changes
  nothing; it needs no reset, since the next paint asks again under the new generation. A batch the worker refuses at
  submit (a full queue) leaves its snippets asked, so they are not sent again each frame. The window keeps only the
  upload (`on_math_settled`). A formula goes one way whatever holds it: `walk_media::walk_math` is the walk's one arm for
  it, a table's cells go through the walk as every other container does (`table::walk_cell`), and each formula is a
  `MediaBlock::Math`, so it is asked for, drawn by the worker and painted by the same code
  (`markdown::tests::a_formula_is_drawn_in_every_container`: a paragraph, a heading, list items, a task, quotes,
  emphasis, strong, strikethrough, a link's text, a footnote, a table's cell and header, strong and a link in a cell, and
  a display formula in one). Only its place differs: a cell's text is a line of a monospace grid in the table's own
  buffer, where no placeholder can stand, so the walk reserves whole characters of spaces there and records their line
  and column (`CellMath`), and the paint finds them in the shaped row (`media::cell_formula_places`). A cell's formula is
  of the table's text size, its raster the one its page's text would use scaled down, on the baseline of its row's text;
  its column is as wide as it is, and a row whose formula is taller than a line takes as many lines as it needs, an odd
  number, its text on the middle one, so a formula covers no text and no other row
  (`a_cells_formula_is_painted_inside_its_cell`). One wider or taller than the pane is scaled to fit it, and its column and
  row with it (`a_cells_formula_larger_than_the_pane_is_scaled_to_it`), and a pane made another size walks the page again when that changes
  the size of a cell's formula or what one in the text reserves (`MarkdownPreview::fits`, `a_pane_of_another_size_walks_a_page_again_only_when_a_formula_changes_size`; the State fixture
  `a_formula_is_sized_by_the_pane_it_is_seen_in` reads by pixels a page read again and a formula first drawn under a full-height drawer, and a wide formula in the text and in a cell through a pane made
  narrow and wide again); the table's sideways scroll takes it along. It is
  painted while a line of its row is drawn, from the frame in which the line of its text is, and not before that line is
  shaped (`a_cells_formula_is_painted_only_with_its_row`). A page whose table holds formulas builds that table's set
  again when their replies come, since their widths are part of its text. An image has no picture for a formula in its alt
  text, which shows the source. A formula whose picture will not come (the render failed, as one with a mistake in its LaTeX does, or could not be sent, the drawing
  was refused, the worker took no more, or the upload failed: `MarkdownMedia::fail_math`, `fail_drawing`) shows its source where it
  stands, as inline code between its dollar signs, and never an empty place: the walk is told `MathMetrics::NOT_DRAWN` and records no block, so no reflow asks for it again and it cannot loop
  (`a_formula_that_cannot_be_drawn_shows_its_source_in_every_container`). The retry: each fresh markdown reply for a page (its first view, a change of its file, a
  reconnect's re-fetch, the person's own selection of it) asks the daemon once again for each failed formula the page shows (`State::retry_failed_math`,
  `MarkdownPreview::undrawn_math`), or the worker, where the SVG is here and its drawing was refused; one already on its way is not asked twice. Its source stands until its picture is drawn, so a retry that
  fails too changes nothing on the page, and the page does not move. Nothing else retries: no timer, no reflow, no return to a session whose file did not change. What ends it is the
  picture. A failed formula is its latex, so it is one for every page and session of the window (a figure's failure is its session's, since its URL is):
  a page of another computer shows the source of a formula that failed on this one until its own daemon's answer is drawn. Tests:
  `media_store::tests::a_formula_whose_picture_will_not_come_is_told_to_the_walk_once_and_until_it_is_drawn` and the State fixture
  `a_formulas_reply_moves_nothing_a_person_looks_at` (the requests counted at each step). While its first reply is on the way a formula's place is empty. A picture the page shows in several places, a formula or a figure, is one
  texture and one draw of all its places (`render/pass/preview.rs`, `picture_places`), since a quad's vertex buffer holds
  one draw's rectangles (`a_picture_shown_in_several_places_is_one_draw_of_them_all`). The native fixture
  `a_table_cells_formula_is_drawn_and_one_that_will_not_draw_shows_its_source` runs a cell's formula through the frame and
  the real drawing child, and reads by pixels that each of its three places on the page is drawn. An inline math raster is sized to fit the preview pane's width and its reservation's
  height, never wider than the pane (`a_formula_wider_than_the_pane_rasterizes_at_the_pane_width`), and neither is the
  place it is painted in, so it starts where its line does. An inline formula's
  reservation, its placeholder and the em spaces that hold its width, is one word to the line breaker, joined by
  U+2060 word joiners (`walk_media::WORD_JOINER`): a line breaks before it and never inside it, so a formula that does not fit
  the rest of its line starts the next, and one wider than the pane starts a line at its left edge, where its raster is
  scaled to the pane's width as a display formula's is (`markdown::tests::an_inline_formula_that_does_not_fit_the_line_goes_to_the_next_whole`,
  every pane width from 120 to 897 px in steps of 3, a list item and a heading among the lines, about 0.3 s in a debug
  build). Without the joiners the breaker broke after the placeholder and after each em space, and cosmic-text lets one
  blank hang past a line's width, so the placeholder stayed at the line's end with its picture cut at the pane's edge and
  the spaces on the next line. A formula wider than the pane reserves the pane's width and no more, so the words after it
  start the next line, a comma too (`the_words_after_a_formula_wider_than_the_pane_start_the_next_line`). Limit: a copy of text over a formula
  carries its spaces and joiners (as it carried the spaces). Tests, in
  media_store_tests.rs (a stand-in draw): `a_math_snippet_is_submitted_once`,
  `a_refused_math_snippet_is_not_submitted_on_later_frames`, `the_snippets_of_a_frame_go_to_the_worker_together`,
  `a_departed_generations_outcome_does_not_undo_a_new_ask`,
  `a_stale_snippet_is_asked_again_under_the_current_generation`, `a_batch_refused_at_submit_is_not_asked_again`; the
  native fixture `a_page_of_math_is_drawn_by_the_worker_in_one_batch` draws 50 inline equations, all replied before
  its first frame, through the real child and asserts they went to one child (about 180 ms in a debug build on a
  loaded Linux host, against about 3 s with one child per snippet). Cost in use: the batch is of what is waiting when
  the worker pops, and each `math.render` reply arrives on its own, so a page costs one child per pop (a pop takes every
  snippet waiting then), not one per page; the 50-equation figure is the all-arrived case. Limit: a
  batch has the one wall (`SVG_WALL`) for all its snippets, so a page whose snippets together take longer is cut at
  it, the rest refused in its words; the old standalone math pane's draw is gone.
- `ControlChannel` privately owns the window half of the control channel (ADR 0019): the queue the command-file
  watcher fills through its producer end, drained whole under the lock alone so dispatch never holds it, and the
  signature of the last `fe-state.json` written, so the file is rewritten only when the state it reports changes.
- The `docs` command carries the opener's `direct` reply scope unchanged through parse, dispatch and the outgoing
  `docs.open` request on the sending daemon's connection. It defaults to `none`; row scopes carry their workspace,
  which the daemon resolves to a canonical id, and `all` is explicit. Ordinary UI opens pass `none`. An older
  frontend that discards the field grants no direct authority; the page reads `states.reply_scope` to learn what
  the daemon granted. The `shared` flag of the same command (false when absent) travels beside it to
  `DocsOpenReq.shared`; ordinary UI opens pass false. A `docs` command with `shared` is opened only when its path is the
  `[home] page` of the window's `settings.toml` (`Settings::grants_shared_to`, exact text); otherwise the window says so
  on the status line and sends nothing (`persist/settings_tests.rs::the_shared_right_goes_only_to_the_home_page_the_settings_name`,
  and the native fixture `result_target_uses_host_and_listed_identity`). Landing A carries scope only: every reply still reaches the confirmation bar below.
  Proofs: `control::command::tests::docs_scopes_reach_the_encoded_request_and_an_old_frontend_grants_none`, the
  transport's `every_request_kind_and_its_error_reply_match_the_golden`, and the native
  `result_target_uses_host_and_listed_identity` fixture's docs route (parse, dispatch, encoder and ordinary UI open).
- `ReplyBar` privately owns a reply a page offered (since 2026-10-27 a daemon of this tree offers none: an unscoped
  page's reply is refused, pages' contract; the bar serves only an older daemon and is a deletion candidate at this
  subsystem's next pass): the daemon it came from, the row's id and listed name, the handle
  and the exact line, how the bar is laid out (covered by a dialog, cut off, or whole at a panel rectangle) and when
  a presented frame last showed it whole. It never takes `State`. At most one offer is open: a second is dropped and the status line says so. `State`
  (`control/reply_dispatch.rs`) opens the bar only for a row `RowDirectory::resolve` finds listed on the offering daemon
  by its exact id (else the offer is dropped and said), requests the user's attention, tells the bar how it is laid out
  before each key and with each frame's overlays, tells it when a frame has been presented (`redraw`, right after
  `frame.present()`), and applies what it returns. A line that is not exactly
  `page_reply::check_line`'s opens no bar, so the panel shows what will be typed. The bar is the only sender of
  `page.reply`: Enter returns a `ReplySend`, a value only the bar can make, and `OutgoingReq::PageReply` is made from
  nothing else; `FeCommand::PageReply` is `skip_deserializing`, so the command file cannot open a bar, and
  `route_fe_command` makes it only from a directed `fe.command`, so a broadcast opens none. Enter sends only once a presented frame has shown the bar whole for one second and is not a repeat: layout is no
  evidence, so a frame that fails before it presents leaves the bar unshown and Enter sends nothing, and a slow frame
  does not shorten the second. The evidence is dropped whenever the layout changes (a dialog over the bar, a cut) and on every size event
  or text-scale change itself (`State::resize`, `apply_text_scale`), even when the layout comes back to the same
  rectangle before anything looks, and the second starts again from the next presented frame. Esc drops it; while the bar is not covered it
  takes every key, plain Enter and Esc by their logical keys and never a binding. Keys follow what is drawn on top:
  while the close dialog (the quit question, a leave's line, or a stayed relaunch's notice) is drawn it
  takes every key and the bar none, and nothing under a covered bar gets one (a stayed notice is dismissed,
  a leave's line swallows the key; `covered_key_continuation`), so no Enter given to a dialog or typed while the
  bar was hidden sends a reply or reaches a pane. A window too short, too narrow (under 20 text cells) or otherwise
  unable to draw every row of the target and the line whole can drop the bar but not send it. The panel is the close dialog's renderer (`CloseDialogText::Reply`), titled "Reply from a page", under the
  close dialog; the target (handle, listed name, host) and the line go through `cell_lines` and `wrap_status`, so a
  hostile name stays on rows of its own with no control character in a cell. The mouse takes no part. The answer comes
  back as `IncomingEvt::PageReplied` and `page_reply_status` puts it on the status line, held as every word is;
  the selected host's `Disconnected` lines that follow before a paint (a redial failing again) carry the held text,
  kept as a part of its own, instead of overwriting it (`session::replies::show_disconnect`, tests
  `the_disconnect_line_carries_the_text_held_on_it` and `a_reply_outcome_survives_any_number_of_disconnect_lines`): only `sent` says the line
  and its Enter were recorded. Behavior tests: `control::reply_bar::tests::{the_bar_sends_only_on_an_armed_enter,
  esc_drops_and_sends_nothing, the_bar_takes_every_key_while_open_and_in_view, a_second_offer_while_one_is_open_is_dropped,
  an_offer_whose_line_is_not_the_daemons_marked_text_opens_no_bar, the_bar_shows_the_target_and_the_exact_line,
  a_window_too_small_for_the_line_can_drop_the_bar_but_not_send, a_dialog_over_the_bar_takes_every_key_and_the_wait_starts_again,
  the_waits_deadline_is_only_while_the_bar_is_waiting,
  the_wait_starts_from_a_presented_frame_not_from_layout, a_resize_drops_the_evidence_that_the_bar_was_shown,
  a_size_event_drops_the_evidence_even_if_the_layout_comes_back}`, `control::command::tests::{a_directed_page_reply_opens_the_bar_and_a_broadcast_does_not,
  a_command_file_cannot_open_a_reply_bar}`, `input::keypress::tests::{the_quit_dialog_takes_a_key_before_the_reply_bar_and_the_bar_before_the_panes,
  nothing_reaches_a_pane_under_a_covered_bar}`
  and `control::replies::tests::the_status_line_says_what_became_of_a_confirmed_reply`; the native State fixture
  `the_bars_enter_sends_page_reply_to_the_pages_host` (a reply from host B's daemon opens the bar, every other command
  and a second offer send nothing, an Enter before any frame has presented the bar sends nothing, nor one straight
  after the first frame, a size event or a quit question closing over the bar, the teardown's `unknown` and the host's
  disconnect drained in one frame both show, and an Enter a second after a
  presented frame puts one `PageReply` with the line on B's connection and none on A's).
- `TerminalDrawer` privately owns the Terminal drawer's local shell (G2/G3) and its scroll motion: spawned when the drawer is
  shown and holds none, at 80x24, in the project folder of the session shown (`State::terminal_folder`: the row on
  this computer, `ResolvedDial::Local`, whose folder is there), else in the home folder (a far session, whose folder is
  never looked for here; a folder that is not there, which `CommandBuilder` passes over; no listed session, so also a
  drawer open at a relaunch's first frame, before any listing); a running shell never follows a switch
  (`a_new_shell_starts_in_the_folder_of_the_session_shown`, a native State fixture that does nothing on Windows); pumped
  before each draw; its pty
  resized only when the drawer's cell size changes (at least 2x2). Typed and pasted input returns the view to the
  live tail (and ends what a scroll still owes); a wheel the shell's app tracks is forwarded as is; a
  shell that has ended is sent neither. A person's wheel and
  PageUp/PageDown over the local ring ask its `RingRoll` (`State::scroll_ask`; a program on the alternate screen is moved
  at once, as before), and `spend_scroll`, run after the pump whether or not the drawer is shown, moves the ring the rows the
  curve has reached. Typing and a reshape (`fit`) stop it
  (`drawer::terminal::drawer::tests::a_page_scrolls_the_ring_a_row_at_a_time_and_typing_returns_at_once`,
  `a_reshape_stops_a_roll_and_a_program_on_the_alternate_screen_is_moved_at_once`, on a real shell, Unix only; a view
  scrolled back stays at its line, by the emulator's own rule, as the agent pane's does). The one thing the drawer writes on the status line of
  a shell it started is that the shell has ended, a word (`State::shell_ended`) that says to close and reopen the
  drawer, with its own key: `pump` asks for it once while the drawer shows, again after a key or a paste aimed at
  the ended shell, and again when a frame shows the drawer after one that did not (a return to its session, Help or the Queue closed).
  A shell that has printed nothing yet is not wrong and says nothing, and no size, count or flag of the terminal goes to
  the line or the log. An ended shell and its last screen stay until a person's opening: a press of the drawer's own key
  that brings it up where the shown row did not have it open (`global_keys::step_drawer`; the row's drawer under Help
  counts as open) lets the ended shell go (`TerminalDrawer::opened`), takes the words off the line if they are still there, and the
  next frame starts one, at the drawer's size.
  So full height, a switch of session and back, and Help over the drawer keep the screen; another drawer's key and then
  the Terminal's is an opening, as is the key in another session, whose new shell both sessions show (one shell per
  window); a shell that ended while the drawer was closed is replaced at the opening, its last screen unseen; and a shell
  that ends as soon as it starts is started once per opening, never by a frame. Tests:
  `drawer::terminal::drawer::tests::{a_silent_shell_tells_nothing_and_an_ended_one_is_told_once_until_a_key_or_a_return,
  an_opening_lets_go_of_an_ended_shell_and_keeps_a_live_one}` (Unix only) and
  `nothing_typed_into_an_ended_shell_is_sent_to_a_program_it_left_behind` (Linux only), and the native State fixtures
  `the_terminal_drawer_says_only_that_its_shell_has_ended`, `an_ended_shell_gives_way_to_a_new_one_at_the_next_opening`,
  `a_switch_of_session_keeps_an_ended_shells_last_screen` and `a_shell_that_ends_at_once_starts_once_per_opening`, which
  do nothing on Windows. Limits: that the key handler `drawer_chords` calls `step_drawer` rests on reading, a winit key
  event being unbuildable; a program an ended shell left running loses its terminal when the shell is let go; a shell's
  end that the pty's output does not tell of is found at the next frame drawn (`is_dead` polls the child).
- `MonitorPane` privately owns the Monitor drawer (ADR 0020): its chart model, the raster, the drawer rect, the
  readings' dirty mark, the subscription this window holds and the declared hub it asks. The chart is the one SVG the
  window still draws in its own process (`quad_from_own_svg`): the window's process draws only SVG it composes, and
  the chart's text is clamped before it is composed, to the first 16 processes and the first 64 characters of each
  host, process and user name (`MAX_PROCS`, `MAX_NAME_CHARS`; `a_monitor_chart_holds_at_most_its_clamp`), so the
  sampler does not bound it. Limit: the number of hosts in a roster is not clamped. Each reply marks the
  readings dirty; the layout pass plans a chart when they changed or it was drawn for another size, text scale or set
  of marks, State rasterizes it and installs the result (a failed raster still records what it was drawn for, so it
  is not retried every frame), and another tenant drops it. The subscription's lifecycle (toggle, `--start-monitor`,
  resubscribe on a hub connection) is State's in `drawer/monitor_drive.rs`; the native fixture there sets up a fresh
  pane through its constructor and reads the raster through `quad()`.
- The Widgets drawer (`drawer/widgets/`): how the shown session's jobs are going, and on its key's second press every session's over
  the whole window (the wall). Two things can draw it, and one of them does: the Widgets page of the hub's own release (`page.rs`), where the hub gives one and this
  window can show a web view, and the window itself, on a Mac, under Wayland, with an older hub, and where the page's view ended or could not be made, until the next press of the drawer's key (`ReleasePage::again`).
  - The page (`rust/backend/pages/widgets`; `rust/backend/pages/CLAUDE.md`) draws every widget, as small cards and as one full card, and asks the hub for them by itself, so the window's drawing and its keys (`widgets_key`) rest while it does (`WidgetsPane.paged`).
    It is asked for at the hub's hello (`ask_widgets_page`, `widgets.page`), its answer held by a `ReleasePage` (`release_page.rs`, the owner the overview has too), and its view is a third `PaneView`, the one of the pane `Repl`. It fills the drawer's rectangle, or the wall's, also while the preview shows a page.
  - The view is made at the drawer's first need of it (`sync_widgets_page`) and is kept while the drawer is closed, since one made anew costs a person 0.4 to 0.65 s at each opening on Windows. Closed, the page is told `closed` and asked every 0.1 s until it says that it holds no frame (`Answers::leave`); one that has not said so
    within 1.5 s has its view ended (`end_unanswered_widgets_page`), the home page over the window or not, and the drawer's next frame or its next opening makes another. So nothing any widget's page does goes on for longer behind a closed drawer, and `Ctrl+w` is the way out of one whose script does not end.
    On Linux the cards are drawn 0.12 s after the key where the view stands, and 0.34 to 0.47 s after it where it is made (2026-12-27, a virtual display, a debug build). The window waits while a view is made and then has the keys pressed meanwhile, `Ctrl+w` among them; one of the drawer's own, pressed before the page has the keys, does nothing.
  - Covered, by the Queue, Help, a dialog, the help's box or the home page, the drawer is not closed: the view is hidden and told nothing (`tell_widgets_page`), so what a person typed in a widget's page is there after.
  - Nor is it closed by a switch to a session that has another drawer or none (`widgets_page_of`): the page is told the same session with its card closed and without the keys, hidden, and asked nothing until that session is back, where `Enter` on the card shows the widget's page as it was left. It is told `closed` once that session has ended.
    One view and one widget's page live still: another card's page, opened in any session's drawer meanwhile, ends the one before, and so does the close of the drawer of the session shown. Limit: a widget's page whose script does not end goes on unseen while its session is away, as it does under the Queue; the drawer says so at the return, and closing it there ends the page.
  - The fragment says what it shows: `session=<id>`, or `all&shown=<id>` with the session the window shows, or `closed`; `&keys` while it has the keys; `&card` while it has the whole window for a full card; and `&back=<n>`, a count of the levels it was told to go out. An id is a session's computer
    and its row's id there (`page_id`). Its go to a widget comes as the command `goto_widget` and is Enter's own (`go_to_widget`).
  - A full card takes the whole window, also from the drawer. The page says by its title that one is open (`CARD_TITLE`; the view's guarantee 21, `Titled`), at each change of it the window sets `LayoutHelp::show_card`, and `&card` tells the page that the room is there. Which rectangle a full card has is said in one place, the layout (`wall`, by which `maximize_slot` gives it the whole area), and the page draws itself to it. The card is the layout's and not the row's: it ends with the drawer, a switch of row, or a focus on a pane it covers.
  - The drawer the page draws is as high as one row of its cards (`widgets_drawer_height`, from the page's sizes, the scale and the cell; at most 0.8 of the window), whatever the preset gives the other tenants, and the window's own drawing keeps the preset's.
  - The hub lists the page its own sessions, each with its work state. Those of the other computers this window is connected to the window tells it (`fe.widgets`, `tell_other_computers_widgets`), with the project each was placed in and the shown one also with no widget: all of them, once at each change, while the page draws, and again at the
    hub's next connection. So the page has every session the window's own drawing has, each about as late.
  - The keys: the page is told the drawer's actions and the scroll in its address, and has them all; the window's own chords pass from it as from any page. Those that leave the drawer, Escape among them, come told as named while its title says that a full card is open
    (input's contract; the view's guarantee 21), and then take the page one level out (`widgets_page_goes_back`). No widget's page sees them, so none can keep a person in it.
  - While it shows, the page is asked every 2 s for a sign of life (`Answers`, `PaneView::ask`), since every widget's page runs with it. Where the first ask since its last answer is 5 s old, the drawer's title says that a widget's page holds up the others and to close the
    drawer and open it again.
  Tests: the State fixture `the_widgets_drawer_is_the_hubs_page_where_it_gives_one`; the page's own check (`rust/backend/pages/tests/widgets-check.mjs`, by hand). Limits: a web page and a picture of a session of another computer than the hub are
  words there, since the hub serves the files of its own sessions alone; showing them would take a grant of a room by the session's own daemon and its address through that computer's proxy. Seen in WebKitGTK under a virtual display, and by a session in WebView2.
  What follows is the window's own drawing, from the `widgets` of the installed lists (rows' contract, Widgets; wire guarantee 20). It asks no
  daemon for them: the list a changed widget brings is its one source, so a write shows after the daemon's next look and one list.
  `WidgetsPane` owns the tiles as the last frame had them, the mark, the scroll and the pictures; nothing of it is kept per session.
  The wall is `LayoutHelp`'s (`wall`, below).
  - `Body` (`body.rs`, pure): one tile for each widget, of the shown session alone or of every session of the connected computers. One
    function places the tiles for the text, the figures, the mark and the scroll, in both views: as many across as fit at 28 cells,
    48 at the widest, those of a row as high as the highest needs. On the wall a tile has its session's name, its computer's where that
    is not the hub, and how old it is, and the tiles are in parts, an empty one left out: failed, those that ask or whose session does (`blocked`) while they go on, stopped updating (dim), running, idle, done,
    by the wire's own rules (`Part::of`; wire guarantee 20). The Widgets page has a state for each card by the same rules and stands them in groups, and the title counts the parts for both, by this computer's clock. One done on another day is not shown. A tile says when its job ended, or since when nothing was heard of it, with the day where that is not today (`clock`), and in a tile too narrow for both the day alone; what runs
    now, how far a job of another form than a bar is and what the session does, the page alone says. In a part they are in the strip's order
    (`RowPresentation::keys`), then by name, so a tile moves only when its part changes, or a widget before it comes or goes. The title says whose they are, and of the
    wall how many are in each part.
  - The mark is a session and a widget's name: it stays on its widget however the list changes, and goes to the one in its place when
    that is gone. It begins at the first when the drawer turns to another session or to the wall. The marked tile's edge is wider and blue.
  - A widget's words are 1.5 times as large where its tile has them whole (`large_words.rs`, buffers of the frame's text pass, each
    text shaped once): in the drawer, and on the wall those of a text, which has nothing else.
  - The time a running bar has left is its daemon's to say (`Widget.ends`, rows' contract); the drawing makes the words of it (`body::time_left`), no more exact than a pace is, and keeps its row free under the bar
    of every job that has not ended. The page says the same words (`Forms.left`).
  - It has no full card and no groups: Enter goes to the session, as the drawer's hint says there and with the page of an older hub (`widgets_have_cards`, by the title's beginning), and a widget that has a page and no graphic says that this window cannot show it.
  - Bars and lines are the pass's solid rectangles (`figures.rs`, pure), painted under the text with the tiles' grounds and
    cut to the drawer. A line has a rectangle for each step across, from the lowest to the highest it comes to there, so a
    peak between two steps shows.
  - Pictures (`pictures.rs`): the file of an image widget in view is asked of its computer by `figure.get`, under a url of its own
    (`WidgetsPane::asked`) that no markdown address can be, once for each write of its widget and one at a time, so nothing is asked while the drawer is closed.
    One is held while its widget is in its computer's list, whichever view shows it, so a step from one to the other asks for none again. The drawer shows its small copy alone, which one function makes (`SmallCopies::make`, `small_copy.rs`): pixels, at most 512 a side,
    with nothing of the file's path. The bounded child (`svg_child`) makes it, through a `SvgDraws` of the drawer's own with a generation for
    each picture, so a new preview ends none of them and none ends the preview's. The last picture shows until the next is
    there; one that cannot be read or shown says so and is asked for again after 10 s in view. An ask that has had no answer for
    10 s ends as one that cannot be read and its late answer is dropped, and a computer that goes
    takes its ask with it. The next asked is one not tried yet, else the one refused the longest ago, so the pictures of a folder that does not answer hold up another for 10 s at most. Past 32 held, those out of view go.
  - Enter is a person's switch (`switch_to_workspace`), then the agent pane has the keys; for an image, the file is opened as an agent's
    in-place preview is (`drive_same_ws_open`), what covers the preview ends and the preview has the keys. The wall is closed first. A session that
    cannot be shown is refused in words and nothing moves.
  Tests: `body_tests.rs`, `figures_tests.rs`, `pictures_tests.rs` and `small_copy_tests.rs` (a stand-in for the child), and the State fixture
  `the_widgets_key_shows_the_sessions_then_every_sessions`. Limits: a computer whose connection is down is left out, so
  the mark moves off its widgets and does not come back by itself; ages are by this computer's clock against the file server's; a
  picture whose widget was not written again is not read again, though its file was; and a picture's whole file is fetched at each write of its widget while it is in view.
- `StripMotion` privately owns the session strip's motion: the scroll snaps to the active session on the first
  paint and then eases toward it, and a workspace cycle flicks the wheels (clamped), which spin down; both step on
  one frame clock and report whether they still move, so the frame loop stays alive only until they settle.
- `NavSpill` privately owns the nav spill (`[nav] spill_ms`): each frame's cursor is observed, and only a user's
  move (same mode, workspace and tree generation, another cursor) arms the deadline; boot, loads, restores and
  switches move the baseline without arming. The draw publishes the overflowing rows it collected; the idle tick
  expires the deadline once, with a repaint. A spilled row's backing strip is opaque (`overlay_back_quad`, the one brush
  of the spill's strips and the close dialog's panel): the at-rest row, the divider and the preview beneath it do not
  show through, where a backing at a lower alpha had let a double-width name's at-rest letters show between the
  spilled ones. Pinned by the State fixture `a_spilled_rows_backing_hides_what_is_beneath_it`, which reads the pixels
  of the overlay pass over two surfaces and runs only under a display; the strip's width is counted in cells, and the
  overlay's text is not laid out on them, so a double-width letter's spilled and at-rest positions differ.
- The nav pane's list (`chrome::nav_body`). No row of the tree moves for what is said above or below it, in any mode. The
  status has two rows at the top whatever it says (`status_head`; an empty one is its label's), then a spacer, cut from their
  foot only in a pane too short for the tree's one row; one that is longer ends its second row with `…` and stands whole
  at the foot (`status_spans`: half the rows there at most and never fewer than three, its lines by priority), unless the
  open question there says the same, and not in a pane with fewer than four rows under the status. At the foot are, from
  above, that status, in Projects mode the cursor's cut row (`FOOT_ROWS`, below), and `nav_pinned_rows` (the lease notice,
  the not-ended or leaving line, the open prompt). The tree, then the annotation and key lines, scroll between, with the cursor (the row the tree
  hands over as selected, so the picker's header rows count) held in the middle third of the rows the tree has with nothing at
  the foot: what stands there covers the tree's last rows, and the scroll moves for it only where the cursor's own row would be
  covered. The cursor is drawn on every
  frame, the scroll a frame ends on standing on the next, and a pane that is not laid out, beneath a maximized pane, a full drawer, the wall or the
  Queue, keeps its own (`no_row_of_the_tree_moves_for_the_words_above_and_below_it`, `a_covered_navigation_pane_keeps_its_place_in_the_tree`,
  `a_status_longer_than_its_two_rows_is_whole_at_the_foot`, `the_status_at_the_top_is_two_rows`); the spill's segments are the tree rows drawn there, at the
  rows they are drawn on, from the rows whole; what the pane draws of a line wider than the pane is `nav_body::fit_line`'s,
  which keeps the line's marks (the cursor, the tree's signs, a badge, a session's count) and cuts its widest span, the
  name, at the pane's edge with the border row's `…` (`border_row::cut`), counting cells so a double-width letter is
  never drawn half, and ends the line at the edge with the mark where the name would keep fewer than four cells beyond
  its marks (`chrome::view::tests::a_row_longer_than_the_pane_ends_at_its_edge_with_the_mark`: Latin and Japanese names,
  a session's count and the annotation line, in panes of 5 to 36 cells; the status and the pinned lines wrap and are not
  cut) (`chrome::view::tests::a_long_tree_keeps_the_status_on_the_panes_first_rows_and_draws_the_cursor`,
  `the_cursor_is_drawn_every_frame_and_the_scroll_settles`, `the_pickers_cursor_is_drawn_under_its_own_header_rows`,
  `the_spill_names_the_tree_rows_drawn_where_they_are_drawn`, `a_short_tree_sits_under_the_statuss_two_rows`). No
  pointer event maps to a nav row: a press selects text only in the agent pane, the preview and the Chat, and a wheel
  over the focused nav does nothing (`route_wheel_rows`).
- `StatusLine` privately owns the status line. Words (`set`: every action's and reply's line, a pushed notify)
  replace the text at once and hold it for `NOTIFY_STICKY` (10 s) from their own write, so a newer word replaces an
  older one at once and its hold runs from its own write; the same words written again while they hold the line keep
  their first hold, and the same words after their hold ended hold it again (a person's second press). A state line
  (`show_state`: the connection line `rebuild_connection_status` writes, a disconnect with nothing to carry, the agent
  pane's attach lines and its pump's client line, the refused hello's mirror, and a
  transfer's progress lines, `upload · …` and `download · …` at each chunk, after the start's words) is written only
  while no hold is live and holds nothing. A line re-said by a timer, a frame, a redial, a re-list or a transfer's
  chunks is a state line. What a re-render or a re-fetch the person did not ask for raises goes to the preview's box
  alone (`route_preview_message`'s `box_only`), as the refusal of `d` does: a failed equation always
  (`markdown::replies::say_math_failure`, every reply for the page asks for its failed equations again), and a preview's fetch failure and
  an SVG it could not draw when the latest preview request was a re-fetch for a watcher's change, a reconnect or a row return and no
  request of the person's (a selection, a page turn, a zoom) waits for its answer: `PreviewRequests::issue_refetch`
  keeps `person_waiting` through the re-fetch, which outdates that request and so answers it, and a page turn sets it;
  `latest_is_unasked`, which `replies::say_preview_failure` and `say_svg_not_drawn` read from the owner themselves. A
  failure answering the person's own request is a word on the status line as well. After the box has faded nothing is
  said on the line, and the pane's title keeps saying the pane is old (`REFUSED, view not updated` while the failed node
  is the fired target, `PreviewRequests::refuse`). `clear` empties the line and ends the hold. A disconnect while words
  are held carries them (`disconnected · <reason> · <words>`, `session::replies::show_disconnect`, held again at each
  disconnect line); a held text with no note is a word whatever it says (another program's words may begin with
  `disconnected`), and a disconnect line is held only with its note, so a redial never carries the earlier disconnect
  line and the line does not grow; the selected computer's own reconnect
  (`resume_view_if_active`) and a switch to a row of another computer (`retarget_workspace`) end that hold
  (`StatusLine::end_carry`), so the connection line replaces the carried line at once (the carried word was on the
  line since it was written). Words that promise something go when it has gone: `State::unsay` takes them back, off a disconnect
  line that carries them too, and leaves what was said since (`StatusLine::take_back`; the line that asks for a second press of
  `session.destroy`, the words about a place, that typing goes nowhere, and why no overview can show). The idle tick runs `State::expire_status_hold`, which ends an elapsed hold once and
  rebuilds the connection line, at most about 1 s late; a row switch on the same computer does not end a hold, but for the
  words about the session shown (`set_for_session`: the two of a file its command showed), which every switch takes back
  (`StatusLine::end_session_words` in `retarget_workspace`), also where a disconnect line carries them. Those two are
  `nav ← agent (pending) · <path>`, from the switch to a session that owes a file until the file's reply is installed
  (`State::pending_file_shows`, for a reply with the bytes already shown too), and then `nav ← agent · <path>`, the word a
  file shown in the session on screen has from the start (`a_held_files_words_end_when_it_shows_and_stay_with_their_session`,
  a native State fixture). A held file that another session's command showed is named over any session, as something to
  switch to (`result ready · <session> · <path> — switch to view`, `session/badge.rs`). The
  clock is an argument wherever the owner reads it (`set_at`, `show_state_at`, `carried`, `set_carrying`,
  `expire_hold`, and `route_preview_message`'s `now`); `set` and `show_state` read it for their callers. Tests:
  `chrome::status_line::tests::{words_hold_the_line_against_a_state_line_until_their_hold_ends,
  newer_words_replace_held_words_at_once_and_hold_from_their_own_time, a_hold_ends_once_at_its_time,
  a_clear_empties_the_line_and_ends_its_hold, a_word_written_again_and_again_keeps_its_first_hold,
  the_same_words_after_their_hold_ended_hold_the_line_again, a_reconnect_ends_the_hold_of_a_disconnect_line_that_carries_a_word,
  a_switch_ends_the_words_about_the_session_left_and_no_others}`,
  `session::replies::tests::{a_disconnect_with_nothing_held_gives_way_to_the_connection_line,
  each_disconnect_line_that_carries_a_word_holds_the_line_again}`,
  `preview::markdown::replies::tests::two_broken_equations_saved_again_and_again_never_hold_the_status_line`,
  `preview::replies::routing_tests::{a_refetch_failure_whose_words_change_never_holds_the_status_line,
  a_failure_answering_the_persons_own_fetch_is_a_word_on_the_status_line}`,
  `preview::replies::routing_tests::an_svg_not_drawn_is_said_by_whose_request_it_answers`,
  `preview::requests::tests::{a_refetch_is_unasked_until_the_next_request,
  a_refetch_while_the_persons_request_waits_answers_the_person, a_page_turn_after_a_refetch_is_asked}`,
  `session::replies::tests::a_link_lost_behind_a_word_that_begins_with_disconnected_shows_at_once`,
  `nav::files::transfer::tests::an_upload_says_what_it_sends_when_it_starts`, and the native State fixtures
  `a_refetch_failure_is_said_by_whose_request_it_answers` (a reconnect's and a watcher's re-fetch, each with the person's
  selection unanswered, said on the line, and answered, in the box alone; the title marked once the box is gone; an
  upload's start words through `begin_uploads`, ahead of its first progress line),
  `primary_u_over_a_chat_picture_keeps_its_words_through_a_relist_until_the_hold_ends` (the key's words through a
  re-list, then the connection line at the hold's end) and `a_reconnect_ends_a_disconnect_line_that_carried_a_word`
  (the reconnect, then a switch to the other computer's row); the attach, pump, hello and download-progress
  sites, `on_math_render_failed`'s call of the equation route, `apply_svg_step`'s call of `say_svg_not_drawn` (a drawing
  runs in the worker's child, which no fixture starts) and `start_upload`'s call of `begin_uploads` (it waits on the
  system's file dialog) rest on reading; a fixture runs the calls from `install_preview_failure` and the two re-fetches.
  A chat picture's draw (`draw_chat_picture`) that fails is no answer, so it leaves `person_waiting` set: the next
  re-fetch's failure is said on the line once, and that answer ends it. Limits: a held word keeps the connection line and the pane's attach status off the
  line up to 10 s (the pane's overlay shows its attach reason); a writer saying the same words again takes the line
  back at its first saying after each hold ends; another program whose words change at each saying keeps the line:
  an agent's commands (a notify loop sending ever-different words, its nav, show-result, preview and `open_url`
  commands and their refusals), a row's copies to the clipboard (OSC 52), a REPL's announced browser figures and a
  failed refresh of an expanded folder that a watcher's change asked for each hold the line anew, so such a program can
  keep the connection line off the status line for as long as it goes on, while a link going down still shows at once
  (the carry); a transfer's progress waits behind a held word, after its start's words; a capture harness never runs
  the idle tick, so its line keeps a word past its hold until the next state line; the destroy's press-again line stays
  up to 10 s after another key dropped its arm.
- The connection line (`connection_line`, written by `rebuild_connection_status` at a hold's end, a re-list from any
  computer, a row switch and a reconnect) never says `connected` for a computer whose link is down: it reads the selected
  computer's link from `HostTable::host_connected` and says `connected · <host>:<row> · rev N` only while it is up; while
  it is down, it says what that computer's last disconnect wrote, `disconnected · <reason>`
  (`HostTable::last_disconnect`, written with `host_connected` by `State::note_connection`), as a state line; before the
  computer's first answer (its first dial neither up nor failed) it writes nothing and the line stays as it is. A local
  daemon and a remote one are the same; the drop itself is shown at once by `show_disconnect`, and only that computer's own
  `Connected` brings `connected` back, at once (it ends a carried disconnect line's hold, above). Tests:
  `session::workspace_list::tests::{a_word_written_while_the_selected_computer_is_down_ends_on_its_disconnect_words_until_it_reconnects,
  another_computers_relist_never_says_connected_for_the_selected_computer_while_it_is_down,
  a_switch_to_a_row_on_the_down_computer_shows_its_disconnect_words, a_computer_that_has_not_answered_yet_writes_nothing}`
  and the native State fixture
  `the_connection_line_never_says_connected_for_a_computer_whose_link_is_down` (the links' events through the window's
  queue).
- `PreviewNotice` privately owns the preview's message box: the text and the instant it was shown. `route_preview_message` is
  the one route of a boxed message: `State::preview_says` writes it to the status line and to the box together, so neither
  shows one the other lacks, and its `box_only` writes the box alone, for the refusal of `d` over a picture with no base to
  draw on (an SVG, a video frame, no picture, the connection notice over the preview: `State::refuse_draw`),
  since it answers a key pressed over the preview and the status line above the nav pane keeps what it held, and for what a
  re-render or a re-fetch the person did not ask for raises (a failed equation always; a preview that failed and
  `svg not drawn` when the latest request re-fetched for a watcher's change, a reconnect or a row return and none of the person's
  waits; see `StatusLine` above).
  Boxed: the drawing's lines and its share replies, the canvas, `svg not drawn`, a crop's refusal and progress, the scale
  bar's save and refusals, a preview that failed and a failed equation. Left on the status line alone, by choice: a text
  selection's share replies (they follow every release and each reconnect, and the box would cover the text being read), the
  browser opens (`pluto`, `docs`, `video`, `quarto`) with their failures and browser-launch failures, the editor's saves and
  refusals, pin and unpin, the copy line, the refused-hello line (the overlay already says it) and the nav and agent panes'
  lines. Nothing but this list says which is which: a new preview message is boxed only if its writer goes through
  `route_preview_message`.
  A newer message replaces the shown one at once. A row switch clears the notice and so does the install of another file's
  preview (`install_preview_reply`, before the new file's own render can raise one; the same file installed again keeps it),
  and edit mode shows none and drops one raised before it (`prepare_overlays`). The box is held `PEEK_HOLD` and fades over
  `PEEK_FADE` by the help peek's own rule (`hold_then_fade`). `floating_idle` (`app/handler.rs`) is the one place the idle
  loop reads both floating boxes: it drops each that has faded (one erasing repaint), says whether one is fading (16 ms
  frames) and gives the earliest hold end, which joins the idle deadlines (`earliest`); a dropped box asks for nothing, so the
  loop returns to its 1 s tick. `boxed` is the pure layout: the text through `cell_lines`, wrapped to the pane's width less
  4 cells, at most `MIN_ROWS` (6) text rows or half the pane's rows if more, the last ending in an ellipsis when the text is
  longer (the status line shows the text whole only where its own pane has the room), flush with the foot of the preview's
  content rectangle so the top of a picture stays clear, none in a pane too small for it. `prepare_overlays` draws it in the
  peek's backing and text color through the peek's one slot: a showing help peek takes the slot (the notice keeps its clock),
  a close dialog covers both, and a drawn notice clears the nav spill as the peek does. Tests: `preview::notice::tests` (the alpha
  over time, a newer message restarting the hold, a clear, the box inside the pane, wrapping, the ellipsis, the drawing refusal's
  remedy kept in narrow panes, a pane too small, cell-safe rows), `handler::idle_tests::a_faded_box_is_dropped_and_the_idle_loop_stops_redrawing`,
  `preview::image::ink_input::tests::the_refusal_is_in_the_preview_box_and_the_status_line_keeps_what_it_held` (each refusal's
  words in the box, the status line as it was),
  and the native fixtures `a_preview_message_is_on_the_status_line_and_boxed_and_a_row_switch_drops_it` (a real call site reaching
  both, the box in the pane at both text scales, the row switch), `a_notice_stays_with_its_file`,
  `a_text_selections_reply_stays_off_the_box`, `a_drawing_refusal_is_boxed_and_leaves_the_status_line` (`State::refuse_draw` with no picture shown;
  the one place a `State` reaches the box-alone route, so it needs a display and runs only where one is), and the SVG refusal's box in `an_svg_preview_is_a_raster_and_a_broken_one_is_its_text`.
  Limits: the choice of the peek over the notice, the nav spill's clearing, edit mode's guard, the pixel mapping of the box and its
  backing, and each call site's use of `preview_says` rather than `status.set` (all but the ones the fixtures reach) rest on reading and the one
  frame looked at under a display; the `about_to_wait` calls of `floating_idle` rest on reading.
- `BatteryGauge` privately owns the battery readout: the OS is asked at most every 30 s, the label is `None` with
  no battery or on an error (never a fake reading), and every frame between queries reuses it.
- `HomeBase` (`home.rs`, private fields, no `impl State`; its glue is `home_drive.rs`) owns what the window knows of the one web
  page that fills it: the URL the hub granted, why a grant was refused, whether a view stands and whether it shows. The
  window's `[home] page` setting is the page; at each hello of the hub (`State::hub_host`: the declared hub, and only it;
  with none declared, `monitor_host`'s default; a declared hub this window does not dial is asked nothing and named at the
  press; another computer's hello asks nothing, `home::page_to_ask`), and only where a view can be made at all
  (`sot_webview::available`, asked once: where none can be, the hub holds no grant for the window) and only of a daemon that
  keeps a window's page place (`IncomingEvt::Connected`'s `keeps_page_slots`, the hello's own word of that name, which no daemon built before the places
  says: such a daemon drops the slot, so a grant asked at each hello would spend one of the
  window's eight and the page would reload at each reconnect), the window sends `docs.open` with the
  `home_base` slot, the reply scope `all` and the shared right (the hello is the only ask, so a slot has one open in
  flight on a link; a link that drops during it tells the owner nothing, and the next hello asks again), and the hub's reply (`IncomingEvt::DocsSlotOpened`, through the page proxy
  for a remote hub) is the owner's `Granted`. The view is built at the grant, hidden, so on Linux under X11 each window with `[home] page` set holds the helper and WebKit's two processes from the hub's grant on, whether or not the key is ever pressed (measured on a one-line page: 171 MB resident for the helper, 172 MB for the web process and 58 MB for the network process, shared pages counted in each, so the sum overstates it). The same URL again changes nothing (a reconnect reloads nothing); a new one
  (a daemon restart ends every grant) is `Navigate` on the view that stands, which loads the new address (nothing on this branch keeps the page's place across it: a view that does has to bring that, and a person on a page of the site comes back to its top; unbuilt, with the views); a refusal is
  kept, with the hub's name, and is what the next press says. The owner returns effects for each event (`Toggle`,
  `GoTo`, `CloseRequest`, `FocusRegained`, `Gone`): build the view hidden, show it and give it the keys, cut in (the
  window has the keys and the view hides), give the page the keys, say words. `home_drive::ViewHolder` is the one holder of
  a view (each page the preview keeps has one of its own, in `preview/web_drive.rs`'s `PaneView`; `sot_webview::View`, made by `sot_webview::open` on the window, hidden (on Linux under X11 a helper process beside `sot`, which the window starts and ends with the view and which keeps GTK and WebKit out of the window's own build), with the chords the key table
  resolved for `home.toggle`, so an override reaches it; the table's `view_chords` is the one conversion from a
  resolved chord to the view's neutral one) and applies the effects in order. The key `home.toggle` (`Ctrl+h`, Ctrl on every system and not Primary, since Cmd+H hides the app on a Mac; the agent pane and the Terminal drawer lose it to the window on every system, where they lose the drawers' keys (Ctrl+J, Ctrl+T, Ctrl+M, Ctrl+K) and the other chords spelled Primary on Windows and Linux only, since on a Mac those are Cmd chords and the Ctrl forms reach the program; they lose the F keys, `Alt+=`, `Alt++`, the Shift and Ctrl+Alt arrows everywhere; a terminal's Backspace key still deletes; no default of another action is the same chord as a window key's, whatever its spelling and with Primary as Ctrl and as Cmd, `no_default_repeats_the_chord_of_a_window_key`)
  shows the view and then gives it the keys; pressed again, or the view's own chord from inside the page, it cuts in.
  A go-to command, a close request and the view's end cut in first; a go-to while the page shows switches as the
  person's switch, a refused one leaves the session shown before with the refusal on the status line, and a close
  request cuts in before the close's first frame, which draws natively (the order of the cut and the close's start is
  not observable, so no test holds it). The cut's order is the window's keys, the view hidden, and then a frame; a view
  that ended is dropped after the cut, which gives the window the keys through it, and each view built has an `Events`
  of its own, so a late event of a dropped view reaches no later one. While the page shows the frame is the upkeep alone: `redraw_at` returns after `frame_upkeep` (the
  daemon's events and the view's still drain) and before any draw, so nothing is presented, acknowledged or counted
  as shown, and the pacer is told a frame was made. The press that shows the page draws one more frame first, with words on the status line that the page has not come yet and the bound key that goes back: on Linux the view is
  over the window only once its page has drawn, and until then the window's last frame is what a person sees. The way back takes the words off again (where the page is there already
  it covers them within a few milliseconds; on Windows the view covers them at once, in the window's background). A resize or a scale change sets the view's bounds and zoom, shown
  or hidden. Where no view can be made (`sot_webview::available` says why) or the hub's daemon keeps no
  page place (said so in the status line) the press asks the hub for the home page as an ordinary grant with the same rights (`home_drive::home_request` builds both
  requests, and only the slot differs), which the reply opens in the browser, and says why; it needs no grant first. A press
  with no page set says how to set it; one with a page set and no grant yet says the hub has not granted it; one while the
  hub is down says it is not connected and queues nothing, so no browser opens at a reconnect; one with a declared hub
  that is not dialed names it and asks nothing. An address the page
  asks to leave for (`Outside`) opens in the person's browser through `browser_open::open_page`, which takes http and
  https only, and only while the page shows; from a hidden page it is dropped. Limit: any script in the page can cause
  that open, with an address of its own. A keybindings change does not reach a view that stands: its chords are the ones
  resolved when it was built, until the view is built again. The edges: the window gaining the focus (`Focused(true)`)
  and any key that reaches the window natively while the page shows (`home_native_key`, the first line of
  `keyboard_input`) give the page the keys again and go to no pane, except the home key (`is_home_key`, the binding of `home.toggle` whatever
  it is bound to), which passes the guard so that it always brings the window back, even when the page has lost the keys;
  the press that shows the page drops a read mark not yet fired (a session seen under ten seconds before it stays unread,
  and a go-to from the page arms a new one), and the press that brings the window back arms a new one, as a person's
  switch does (`the_home_key_drops_an_unfired_read_mark_and_arms_one_on_the_way_back`);
  `fe.shown` reports the preview covered while the page shows (`shown_covered`). Limits: while the page has the keys
  the window gets no key, mouse or wheel event, so presence is not reported and a command that picks the window used
  last may pick another; on Windows the window's last picture shows for a moment before the next frame (30 to 50 ms, measured once with a
  Windows web view at scale 2, which this build does not have yet); a go-to for a session of another computer than the
  one the window shows is refused by the hub (`not_a_row`, naming that computer's daemon). The browser path, which every
  platform takes today, returns before any read mark is touched, so a session left within ten seconds is marked read while
  the person is in the browser, as after Alt+Tab. The
  `Focused(true)` line in `app/handler.rs` and the `keyboard_input` guard need a winit event no test can build, so
  only the functions they call are tested. Tests: `home::tests::{a_hello_of_the_hub_asks_for_the_home_grant, the_same_url_again_changes_nothing,
  a_new_url_navigates_the_view_that_stands, a_refused_grant_is_told_at_the_press, home_base_transitions}`;
  `home_drive::tests::{home_toggle_shows_the_view_then_gives_it_the_keys, a_cut_in_gives_the_window_the_keys_before_it_hides_the_view,
  a_resize_sets_the_bounds_shown_or_hidden, a_press_with_no_view_to_make_says_why_and_the_next_press_tries_again,
  a_view_that_ended_is_built_again_at_the_next_press, the_view_is_built_with_the_resolved_chords_and_the_windows_area,
  a_dropped_views_late_event_acts_on_nothing, a_window_where_no_view_can_be_made_says_so_before_any_grant,
  an_address_outside_the_page_is_heard_only_while_the_page_shows, the_home_page_has_the_same_rights_in_the_window_and_in_the_browser,
  a_gone_view_cuts_in_and_is_built_again, a_views_end_is_logged_with_no_address_and_no_path}` (`ViewHolder::take_events` logs one warning at the end of any of the
  window's views, in its words, a word with a slash in it left out, since a page's address holds its grant);
  `input::keybindings::tests::{home_toggle_is_a_window_key, no_default_repeats_the_chord_of_a_window_key, the_home_chord_converts_on_every_os}`; the State fixtures of
  `window_minimized` (`home_native_fixture_tests.rs`: `home_base_round_trip` (the words of the last frame among them), `a_resize_sets_the_bounds_shown_or_hidden_in_the_window`,
  `an_unavailable_view_opens_the_home_page_in_the_browser`, `no_frame_is_presented_while_the_home_base_shows` (which also
  holds the page's own chord cutting in and a new grant navigating the view that stands), `the_home_key_drops_an_unfired_read_mark_and_arms_one_on_the_way_back`, `where_no_view_can_be_made_the_press_asks_the_browser_and_nothing_before`,
  `a_hub_that_keeps_no_page_place_is_asked_nothing_and_the_press_takes_the_browser`,
  `the_home_page_shows_through_the_helper_under_x11` (the real helper: where `sot-webview` is built beside the test's target
  folder it runs the press, the cut, the helper killed while the page shows and the press after it; it prints `SKIPPED` where none is, unless `WEBVIEW_HELPER_REQUIRED` is set, as the hosted job's fixture step sets it after that job builds the helper: then a missing helper fails it),
  `only_the_declared_hub_is_asked_for_the_home_page`, `an_address_outside_the_page_is_passed_on_only_while_the_page_shows`,
  `the_shown_report_is_covered_under_the_home_base`, `a_native_key_under_the_home_base_goes_back_to_the_page`, and
  `a_close_request_cuts_in_first` through the real event), on a recorder of the view; the one fixture that runs the real helper is named above. The
  setting is `persist/settings_tests.rs::the_shared_right_goes_only_to_the_home_page_the_settings_name`. Not covered by a
  test: the key's own dispatch in `input/global_keys.rs`, which needs a winit key event no test can build.
- `PaneWeb` (`preview/web.rs`, private fields, no `impl State`; its glue is `preview/web_drive.rs`) owns what the window
  knows of the web pages that can take the preview pane's text for a file typed `text/html` (the daemon's tree types an
  `.html` or `.htm` file so, and `preview_route` sends that mime to `Other`, the text, which stays the fallback): the file
  wanted (a computer and an absolute path, with the generation of the install that asks and the session that shows it), the pages kept, the grant in flight on each
  computer, the computers whose link is down and the page refused. Each frame's upkeep (`State::sync_pane_web`) tells it what the installed preview asks
  for: the shown `text/html` file of a project, on a computer whose daemon keeps a window's page place (the same hello
  word as the home page's, so an older daemon is asked nothing and spends none of the window's eight grants). A file not
  asked for before sends `docs.open` with the `preview` slot, no reply scope and no shared right, to the row's computer,
  confined and served as any open is; a slot's reply carries no file, so the owner keeps at most one open in flight on a
  computer (an unanswered ask of one computer holds back no other's), and a reply is taken only as the answer of the
  computer it comes from, to the ask that computer was sent: one from a computer asked nothing is dropped, and one for a file
  the pane has left is dropped and the file now wanted is asked. The preview slot's request is not replayable
  (`OutgoingReq::replayable`), and the owner is told when a link ends (`Lost`: what it was asked is lost, and nothing is asked
  of that computer until `Reconnected`), so no ask outlives its connection and no reply can answer another file than the one
  asked. The reply (`DocsSlotOpened` with the `preview` slot, through the page proxy for a remote computer) is the owner's
  `Granted`. The owner
  cannot tell a stale reply from a current one (a reply names no file); only the transport's rules above keep one from
  arriving, and a stall of the window's thread between its drain of events and its ask that outlasts the redial would
  reopen that path (the one such stall known is the drop of a view that reported its own end, up to 1 s).
  **Pages are kept.** The window keeps one page for each of the last four sessions that have one (`KEPT`), the shown one among them, each in a view of its own: a page the pane leaves, for another
  session, a file that is no page or the home base, is hidden with its view as it stands (webview's guarantee 23 has what a hidden page still does), and a return shows it
  again as it was left, angle, scroll and typed text, with nothing loaded. Another page file of the same session goes into that session's own view, whose page ends as the pane moves to
  it (`Blank`), so a walk through a tree's pages ends no other session's; two sessions that show one file have a view each.
  The first page of a session has a new view, and where four stand the page shown longest ago ends with its view, hidden first (`PaneWeb::keep`): a view never goes from one session to another, since an
  address overtakes the empty page sent before it, and the page that was there would be heard, and on Windows seen, under the other session's name until the new one came. A page goes, its view with it, when its
  session is closed (`Event::Closed`, from `forget_destroyed_row_views`, whoever closed it), when the daemon refuses it, when its view ends by itself, and with the window.
  A hidden page is given no other size (`PaneView::settle`): the pane is another size for a session with another drawer, and a page shown again at the size it was left at is not laid out
  anew. It is given the pane's as it shows, where webview's guarantee 12a keeps the old frame out of sight, and with the next address it is sent to. The overview's view and the Widgets page's, which are
  kept ready hidden, are given each new rectangle at once.
  A return asks the daemon once whether the page is as it was loaded (`answered` is 0 until it has): the ask is the page's own `docs.open`, and the answer the same URL and the same
  `stands` word where neither its file nor a picture, style or script it was loaded with has changed (pages' contract), which loads nothing. The page shows from the return's first frame, before that answer, as a session's text shows before its
  check; where the answer is another the view is emptied and hidden at once and loads the page anew (`Navigate`), so from the frame that knows of a change nothing of the old form
  is drawn on Linux, where the view waits out of sight; by reading, WebView2 goes on showing it until the new one has come. The same question is asked, and the page shown stays meanwhile, when the file is installed again while it shows (a change of the file, a reconnect's refetch), and when a link comes
  back (`Reconnected`): the daemon that kept the window's grants answers as before and the page stays; one that restarted answers another URL, and the page loads anew, a hidden one at its next return.
  A changed file whose page shows is sent to the view that shows it, and the page before stands until the new one has come, as before. An answer for a page the pane has left changes nothing. To load a page
  again by hand a person takes `Reload` in the web view's own right-click menu, which a page that uses the right button itself does not show, or goes to another page of the session and back. The reload is the
  engine's: the address, the grant and the view are the same, the daemon keeps how the files then served stand, and the window hears nothing of it, which it needs not (seen on Linux: the data a script of the page had
  read came back new, and the page was kept as before at the next returns). Where a file the page had been loaded with was another by then, the next return loads the page once more. On Windows the menu is WebView2's default
  one, which wry leaves on and Microsoft describes with a `Refresh`; not seen.
  Each ask names the grants of that computer's pages the window keeps for other sessions (`DocsOpenReq.keeps`), and the daemon ends the rest, so a kept page can go on fetching. A daemon that says nothing of how a page stands (before 0.8's
  pages were kept) ends a page's URL at the next grant: its page is emptied as the pane leaves it and loads at each return, as it did (`an_older_daemons_page_is_emptied_as_the_pane_leaves_it`).
  Limits: the old form of a changed page shows for the time of one answer at a return (24 and 19 ms with the daemon on the same computer; a far one's round trip more); a picture redrawn while its page is on the screen shows at the next return, not before;
  four views take memory as long as their pages are kept (measured on Linux with a 12 MB WebGL2 page: 361 MB with one, 584 MB with two, 1.0 GB with four, and up to 1.2 GB once views had taken other pages,
  since the engine keeps what it had); each session's first page waits for a view to start, 0.7 s from the ask where a page into a standing view takes 0.1 to 0.3 s; what a page stored in its
  session or local storage is its own view's, where every page of the preview shared one.
  Measured in the built window under a virtual display on Linux, two sessions with a WebGL2 page each, twenty switches: the page was on the screen 16 to 31 ms after the key, where it had been 132 to 363 ms, and each page had been loaded once.
  A refused page, and a view that ended, leave today's text with
  the words in the preview's box; they are asked again when the file is installed again (a change of the file), and the text
  stays on show while that ask is out, only a grant replacing it (the refusal is remembered with the generation it was made
  for, `refused`, and dropped by a grant or by the pane leaving the file). `PaneWeb::shows` is true when the window holds the page wanted;
  `PaneWeb::coming` is true from the frame that wants a page the window does not keep until it is granted, refused, cannot come (its view ended, no
  view can be made, or its computer's link is down) or has waited `PAGE_WAIT_BOUND` (2 s, the helper's bound for a page's first
  draw), and in that time the pane holds neither the page nor the file's text, which the page
  is about to replace: `layout::shows` then gives `coming` and neither `md` nor `web`, so the window's own frame for such a file
  holds none of its text from the first frame the pane holds the file, where it had drawn the text for the frames until the grant, and the readers of `md` (the text's
  selection, the wheel, a share of selected text) are off as they are under a page; the shown report names the page from
  `coming` on. The ask has no timer of its own on the wire and the
  daemon's reply is not bounded on the window's side: a daemon keeps answering pings while its `docs.open` waits on a file
  call that never returns (a stalled mount under a project folder), and one ask runs per computer, so a second page file
  would wait behind the first. Without an end of its own the wait would leave every page file of that computer blank with no
  words until the link ended, which is worse than the text the pane showed before the wait existed, so the owner counts the
  bound itself: `tick`, run in each frame's upkeep, starts the count at the first frame that sees the page wanted and not
  shown (another page restarts it, a shown page or none wanted clears it, so a page that is loaded anew has its whole
  bound), and past the bound `coming` is false and the file's text is drawn as it was before. `due` gives the instant of
  that frame to the idle loop (`app::owed_frame_due`, with the chat's next watch and the shown report's moment), so an idle
  window draws it with no other event; the page still takes the pane if its answer comes late, and an older ask's late
  reply for a file left asks the file now wanted. The ask otherwise ends by the daemon's reply (the page, or a refusal,
  whose words and text show), or by its connection's end (`Lost`: the text shows, and nothing is asked until the link is
  back), which the window's silence bound (three ping intervals, 90 s) brings about for a daemon that goes silent. What a
  person sees of a page the window does not keep is the pane's background for the ask's answer (measured on the example page in a release build
  under a virtual display: 30 ms from the key to the ask, 20 ms to the grant) and the page's load (260 ms, the engine's), then the page. The decision is the
  window's and is the same with the Windows view, whose load time was not measured;
  it reaches the pane only through `preview::layout::shows`' `web`, which `State::preview_shows` calls and nothing else
  decides: the page takes the text's place and loses to the refused-hello overlay, edit mode, the canvas and a shown
  raster, so everything that gates on `preview_shows().md` (selection, the text's shaping, the wheel) is off while it
  holds. `available` is `PaneView::available()`, true when the window can show a web view at all (`sot_webview::available`; the owner asks
  nothing and the pane stays the text otherwise: macOS, Wayland, no helper). Each view is a `ViewHolder` of its own, made hidden at the
  grant with the window's own keys (below); `PaneView` holds the one in front, which alone is placed, has the keys and is heard, and those behind it (`PaneView::bring`), of which only their end is heard. The frame places it
  (`State::place_pane_page`, after `prepare_overlays`) by `pane_page_bounds`: the preview's rectangle in physical pixels, rounded to
  lie inside it, when the page is decided and nothing covers it, else hidden: the close dialog, a help box overlapping the preview
  and a preview with no area (a full-height drawer, another pane maximized) hide it; only changes reach the view. While the Projects overview shows, the page is placed nowhere and kept (`State::place_views`, which hides it before the overview shows; the Projects mode's section). The view's rectangle is the pane's whether it shows or not (`pane_rect`, which `pane_page_bounds` filters by what decides and what covers): the view is built at the last rectangle a frame laid out (`PaneView::build`; the whole client area only before any frame has), and each new rectangle is given to the view in front, hidden or shown (`PaneView::pane_is`, run first in `place_pane_page`), so a page loaded into it is laid out at the pane's size; a view behind keeps the rectangle it had and is given the pane's as it comes to the front, before it shows, so a session whose drawer gives the pane another size has its page back with no new layout, and one whose pane did change is in the window from its first frame at the new size, about 30 ms later (webview's guarantee 12a); a script that measures its view once while it loads reads the pane's (webview's guarantee 12). The keys rule: the view is built with every chord the key table lets run in the page's pane, which
  is `Context::web_chords()` (`web_page` set: of its keys only Global, Quit and the Workspace scope's, which switch sessions, run, and the preview pane's Escape, Restore and Reading scope, with `restore` set so that `pane.restore`'s own chords, whatever they are bound to, are taken, `Context::allows` the one decider, and
  `view_chords_where` the one conversion, which keeps a chord two actions share once), so an override reaches it and an action added to those scopes does too. Escape is a bare named key like F1, F5 and F11 (`sot_webview::ChordKey::Escape`, converted by `from_virtual_key` and `from_gdk_key`) and the one a view takes from the preview pane's page alone: it reaches only the preview's view, since the home page's view is built with the chords of `home.toggle` alone and keeps Escape as its page's. Told from the page, it resolves as typed in the preview pane: `pane.restore` while a layer is there to undo (maximized pane, then wide preview), else `view.return_nav`, which moves the focus to the navigation tree. A chord the
  page tells waits in `PaneView::told` until the frame has been drawn (`drain_pane_view`), then `run_page_chords` focuses
  the preview pane and runs it through `keypress::page_chord`, which builds the key the table reads (`Pressed::of_chord`) and goes
  down the layers of a typed key from the top; the home key, the drawers, F5, F11, the text size, the focus moves and quit act as
  in the preview pane. A symbol is its unshifted key with Shift held on both engines and in the table's conversion (`Ctrl+?` is `/` with
  Shift). The keys follow the window's focus (`PaneView::follow_focus`, in `place_pane_page`): the page has them while the
  preview pane is focused and the page shown, the window otherwise, told only at a change; the helper also gives the page the keyboard at a
  press in it, so a click into the page is typing there, and the view tells the window (`sot_webview::Event::TookKeys`): `pane_page_took_keys` moves the focus to the preview pane through `State::set_focus`,
  as a focus key does, so the borders, the help context and every reader of the focus follow at once, and the page is not given the keys a second time; from a view that is not shown, or for keys the window already records there, it changes nothing. The home page's view tells it too, and it means nothing there: the home page has the keys while it shows. A press on the window outside the page (`mouse_input`, `State::take_keys_from_page`) gives
  the keyboard to the window, which keeps it until the focus has moved and returned, and gives the focus back to the pane such a click took it from (`PaneView::clicked_from`, kept while the page hides and shows again and forgotten in the one place that finds the focus on another pane, the frame's placing of the view, `PaneView::settle`), where that pane is still drawn, since a press in the navigation pane moves no focus of its own and the preview would otherwise keep the focus a click gave it; a press in the agent pane or the chat focuses it as at any press. The press hears the view's waiting events first (`drain_pane_view` in `mouse_input`), so a click into the page of the same frame is not taken for a later one. The wheel follows the focus, and after a click into the shown page it scrolls the pane the click took the focus from (`State::wheel_pane`), since a step over the page never reaches the window; with the page focused by a key it scrolls none; the window regaining the OS focus gives the
  page the keys again only where it had them by the window's record, given by the window or taken by a click (`focus_regained`), and a key that reaches the window natively is the window's
  and is not sent back to the page, as the home page's is. Limits: a page never sees Escape while it is in the preview pane (a page's own use of it, to leave a full-screen video, is lost); on Windows the symbol keys are the US layout's (`from_virtual_key`); a click into the
  page on Windows is not measured, nor is the view's word of it, which is built (webview's guarantee 9); a chord the page tells marks the page as holding the keys (`run_page_chords`), so the frame after it takes them back where the chord moved the focus; a page hidden loses the keys and is given them again where the
  pane stays focused; the workspace-scope keys and `Primary+o` do not pass from a page and do not run while the preview is focused with a page
  shown (`allows`, `web_page`, which follows what the pane decided, `preview_shows().web`, and never whether the view is in the window at that moment: the box a chord told from the page starts hides the view, and a context that followed the view changed under the box that was started for it and closed it in the next frame, so the help chord, pressed with the keys on a page, seemed to do nothing); symbols are the US layout's on both systems; a keybindings change does not reach a view that stands. A system web view is above every pixel the window draws, so over a shown page, the preview's or the Projects overview, `prepare_overlays` draws no
  nav spill and moves the preview's message to the status line, where it is not covered; `render/pass/panes.rs` says the same where
  it lists what draws above the text. A row switch hides the page with the source it goes with. Every press of the home key hides the preview's page and the Projects overview first
  (`State::home_event`; on Windows a pane-sized view made after the full one stays above it), whether or not the press shows
  the home base, so a press the owner refuses leaves the page hidden for one frame, which the next places again; the home
  base showing then has the pane want no page, and the cut back shows the page as it was. A view that ends (`Gone`) is
  dropped, and the owner leaves the text with the words. A page in the preview sends nothing to the browser: what the view says of an
  address off its origin, a new window or a download is not heard (`drain_pane_view`), and `Primary+o` opens the file in the browser.
  `sot-fe shown` while a page shows is told the file and no lines (`Seen::Page`: the page has no source lines in view).
  Limits: on Windows a page that moved its own fragment may not reload at a change of the file, since the new address then
  differs by a fragment alone and Chromium may treat it as a same-document navigation (on Linux WebKit reloaded: measured;
  PANE-PAGE-FRAGMENT-MAY-NOT-RELOAD-ON-WINDOWS);
  a page's layout follows the pane (PANE-PAGE-BUILT-AT-START-UP-SIZE, Closed), and a script that measures its view once while it
  loads reads the pane's size on Linux, except that a rectangle the pane takes after the script ran, or between the last frame and the
  build or the navigation (the frame in which the home page is left among them: no layout runs while it shows), is not in a
  measurement already taken. Whether a page in a Windows view is laid out at the pane's size while the view is hidden is not known:
  the Windows view is unchanged, builds, and has not been run with the pane's rectangle given while it is hidden.
  Tests: `layout::layout_tests::{an_html_file_shows_as_a_web_page_where_a_view_exists, fatal_edit_and_canvas_win_over_the_web_page}`;
  `web_drive::tests::{the_view_is_built_at_the_panes_rectangle, a_hidden_view_is_given_the_panes_rectangle_when_it_changes, a_hidden_page_is_not_given_another_size, a_kept_view_comes_to_the_front_at_the_panes_rectangle}`;
  `web::tests::{a_new_html_file_asks_the_preview_grant_on_its_rows_host, a_computer_has_at_most_one_open_in_flight,
  an_unanswered_ask_of_one_computer_does_not_hold_back_another_and_a_reply_is_of_its_own_computer,
  a_lost_link_loses_its_asks_and_nothing_is_asked_until_it_is_back,
  a_refused_page_falls_back_to_the_text_preview_with_its_words, a_change_of_the_file_reloads_the_page,
  a_return_shows_the_page_that_was_kept_and_loads_nothing, a_return_to_a_page_that_is_another_now_loads_it_again,
  the_window_keeps_the_pages_of_the_last_four_sessions_and_a_fifth_ends_the_one_shown_longest_ago,
  a_walk_through_one_sessions_pages_ends_no_other_sessions_page, a_closed_session_ends_its_page, an_older_daemons_page_is_emptied_as_the_pane_leaves_it,
  the_page_is_coming_from_the_frame_that_wants_it_until_it_is_granted_or_cannot_come,
  a_page_not_granted_within_the_bound_leaves_its_text_and_a_late_grant_still_shows_the_page,
  a_second_page_file_behind_an_unanswered_ask_has_its_own_bound,
  a_refused_page_that_changes_keeps_its_text_while_it_is_asked_again, no_view_keeps_todays_text_preview,
  a_view_that_ends_leaves_the_text_with_its_words_until_the_file_changes,
  a_view_that_ends_behind_the_shown_one_is_dropped_without_words,
  a_link_that_came_back_leaves_the_page_and_a_restarted_daemon_has_it_load_again}`; `pane::tests::a_preview_is_routed_by_its_mime_an_svg_to_the_picture_not_the_raster_decoder_or_the_text`
  (`text/html` is `Other`); the State fixtures of `window_minimized` (`web_native_fixture_tests.rs`:
  `a_new_html_file_asks_the_preview_grant_on_its_rows_host`, `a_refused_page_falls_back_to_the_text_preview_with_its_words`,
  `no_view_keeps_todays_text_preview_in_the_window`, `html_preview_shows_live` (the step's done test: the page in the pane's
  rectangle, the close dialog and a help box hiding it, a change reloading it, a cut back hiding it before the full view shows),
  `a_return_to_a_page_shows_it_as_it_was_left` (two sessions with a page each: the calls each view was given, the asks, a file that changed meanwhile, a session closed),
  `the_pane_page_hides_before_the_home_base_shows`, `the_pane_page_is_kept_under_the_home_base`, `a_reply_of_another_computer_is_dropped`,
  `a_link_that_ended_loses_its_ask_and_the_return_asks_the_file_now_wanted`,
  `the_pane_view_tells_the_window_its_key_and_its_end`, `a_window_chord_from_the_page_runs_its_action` and `the_help_chord_told_from_a_page_shows_the_actions_box_over_it` (in `native_children.rs`, which holds the loop's handle), `focus_onto_a_page_pane_gives_the_page_the_keys`, `a_click_on_the_window_takes_the_keys_back`, `a_click_into_the_page_moves_the_focus_to_its_pane_and_a_click_outside_moves_it_back` (in `native_children.rs`, which holds the loop's handle: the event through `drain_pane_view`, the presses through `mouse_input`), `a_click_outside_gives_the_focus_back_after_the_page_was_hidden`, `a_click_into_the_page_is_heard_before_the_press_that_follows_it` and `the_pane_a_click_left_is_forgotten_when_the_focus_moves_and_unused_when_not_drawn` (there too), `the_wheel_scrolls_the_pane_a_click_into_the_page_left`, `a_click_into_the_home_page_moves_no_focus`, `the_page_a_click_gave_the_keys_has_them_again_when_the_window_regains_the_focus` (there too, through the window's focus events), `a_page_hidden_and_shown_again_gets_the_keys_back`, `a_page_key_runs_through_the_windows_own_wiring` (in `native_children.rs`: a press through `mouse_input`, frames through `redraw_requested`, the focus event), `a_shown_page_reports_its_file_and_no_lines`,
  `preview_notices_go_to_the_status_line_over_a_page`, `the_nav_spill_is_not_drawn_over_a_shown_page`);
  `web_drive::tests::the_pane_page_shows_only_when_nothing_covers_it`; `keypress::tests::{every_default_window_chord_maps_to_a_view_chord, every_chord_a_page_tells_runs_an_action_that_names_it, a_page_chord_resolves_to_the_action_it_came_from, the_preview_pages_view_takes_escape_and_the_home_pages_does_not}`, `help::tests::a_web_page_pane_allows_only_the_window_keys`, and the State fixture `an_escape_from_the_page_undoes_the_maximized_pane_then_the_wide_preview` (in `native_children.rs`, which holds the loop's handle). Not covered by a test: the web view of either engine
  in the window (`sot-webview`'s own tests cover the offset rectangle under X11; the Windows view builds in the gate's cross-check and its
  desktop tests are in no gate: they ran once on a hosted Windows runner, which the web view's contract tells with what passed).
- In Sessions, `sessions_tree::build_session_row` shows `[mail waits]` after the phase for a Codex
  conversation with `mail_waits_for_prompt`, and for a Claude session at rest whose unread mail the daemon's wake has typed no line for in two minutes, whatever
  refused it (the same field; the window does not tell the causes apart, `sotd status` does). The longer wording, `[mail waits for a prompt]`, is 13 columns longer: the four-letter test
  row, which fills the pane's 36 columns with the pane's prefix, would be 49 wide. `[not woken by mail]` remains the separate warning for an unhooked session.
  See `sessions_tree_tests.rs::build_session_row_marks_a_codex_session_mail_does_not_wake`.
- `HubLinkMarks` (`session/hub_link_marks.rs`, a leaf module with no `impl State`) privately owns, per connected daemon,
  what that daemon last said of its own link to the hub (fe-net's `IncomingEvt::HubLink`) and when the window last
  asked. A `Connected` begins with nothing said, a `Disconnected` forgets the computer, and `State::drain_events`
  ends by asking each connected daemon `VersionQuery` at once and then every 60 s (`ASK_EVERY`). The Sessions list's
  computer row (`sessions_tree::host_tree_node`) carries the short tag `[no hub link]` (`LinkDown::mark`), the length of `[not woken by mail]`, since a row of the
  36-column navigation pane has the room for little more; since when and what it means are the manual's and `sotd status`'s on that computer, the window having no place to tell a row in full. It is in the bracketed style of `[unreachable]` and `[not woken by mail]`,
  and nothing when the link is up, the daemon says nothing or the computer is not connected. Cost: the window asks no daemon `version.query` for any other reason (the update's state comes in the hello and its own push), so this is one new request a minute per connection, and each answer re-reads the daemon's `hosts.toml`, reads its update record again and can broadcast `topology.changed`. Limits: a change shows
  within a minute, not at once; the mark is for the computer's own word, so a computer the hub lists as unlinked
  while its own daemon is not connected to this window shows none. Tests: `session/hub_link_marks_tests.rs`,
  `sessions_tree_tests.rs::a_host_node_carries_the_hub_link_mark_beside_its_other_tags` and the State fixture
  `a_hub_link_mark_is_drawn_for_a_computer_whose_link_is_down` of `window_minimized`.
- `UpdateMark` (`chrome/update_mark.rs`, a leaf module with no `impl State`) privately owns the standing mark of an
  update: the dial host whose connection is this computer's own daemon (`ResolvedDial::Local`) and the state that
  daemon has said on that connection (fe-net's `IncomingEvt::Update`). The mark is one computer's word, the local
  daemon's, which shares the window's install, so it is the update this window's next start applies; another
  computer's daemon is never shown (its state is in `sotd status`), so the words name no computer. The word lives
  with its connection: `connected` (from `on_connected`, before the state that follows the `Connected` event) begins
  with nothing said, `told` (the event's one arm in `ui/events.rs`) keeps only the local daemon's state, and
  `disconnected` (from `on_disconnected`) forgets it, so the mark is what a connected daemon last said, it goes when
  the launcher stops the daemon to apply, and the daemon that comes back says its state again. Where no daemon of
  this computer has spoken (no local connection, as on a computer whose window is its only updater, or a local daemon
  that predates the state and says nothing) the mark is the state of the window's own update check
  (`selfupdate::state`, distribution's contract, which `chrome_labels` hands to `UpdateMark::mark` each frame); once
  the local daemon speaks, its word is the mark, a state with no mark included, and where the daemon owns updates
  the window has no state of its own. A harness instance
  (`--ephemeral`, any `--capture`) draws none, so a screenshot never depends on what a release source answered.
  The window words nothing: the mark's long words, its short ones and its kind are the wire's (`UpdateState::mark`,
  wire guarantee 16). `chrome::status::update_mark_words` picks the long words where they fit the room, else the short
  ones, else none, by cell width and never cut; `ChromeView::paint_version_stamp` writes them on the bottom border one
  border cell after the stamp, a space either side, leaving the row's last two cells (one border cell and the corner
  glyph), in one style a kind (the
  stamp's own gray for a release found or being prepared, the border status's green for ready, the skew's yellow for a
  warning); `chrome_labels` snapshots the mark for the draw closure with the stamp. It is cells of that border and
  nothing else: no pane rectangle, status row or scroll moves for it, the stamp is never displaced, and it is not
  drawn where the stamp is not. Nothing is written to the status line, and the 10 s notice of a release found is as
  before. Limits: a long mark runs over the border's junction under a pane divider, as a long dev stamp does; the
  mark shows no age and no download progress; a state arrives only when the daemon tells it (a change, or the
  window's connect), and the window already draws about once a second, so no waker is added, and the window's own state, written on another thread, shows
  at most about a second late; the window's own check runs once, at its start, so its state is that run's last step
  for the window's life, a yellow `not applied` and a green that a second window's start has since applied included,
  and its ready is not judged against the install as a daemon's is (distribution's contract has both limits and what
  each costs: one extra start); the stamp's `be` half is the
  selected computer's daemon while the mark is always this computer's, so on a row of another computer the two
  sit side by side and speak of different computers. Tests: `chrome::update_mark::tests::{the_mark_is_the_local_daemons_word_and_goes_with_its_connection,
  a_harness_instance_draws_no_mark, the_windows_own_state_shows_only_where_no_local_daemon_spoke}`, `chrome::status::tests::the_mark_takes_its_long_words_its_short_words_or_nothing`,
  `chrome::view::tests::the_mark_is_on_the_bottom_border_after_the_stamp_and_moves_no_pane` (through
  `ChromeView::paint`: every row above the border, every rect and scroll the frame returns and the stamp equal with
  and without a mark, the words by the room at four widths, a color a kind), and the native fixture
  `the_update_mark_is_drawn_for_this_computers_own_daemon` (the window's own event queue to drawn frames, so only
  under a display: the three State calls, the snapshot in `chrome_labels`, both word forms at two text sizes, another
  computer's word drawn nowhere, the link's end and return, the window's own state drawn before a local daemon speaks
  and after its link ends, a harness instance). One real frame of each word form
  was looked at under a virtual display (2026-11-22). No person has used it yet.
- `Pointer` privately owns the pointer between events: the last position (winit reports it only on motion) and the
  wheel's fractional rows, stored by the wheel adapter and cleared when the agent pane consumes a gesture.
  Mouse routing focuses the agent or flowed-text preview before anchoring its selection; an outside left press
  clears each pane's selection, motion extends its active drag to the visible edge, and release ends both drags.
  The Chat drawer's records are the third selectable pane (B5q1): `ChatView` holds a `FlowedSelection` over one record's
  buffer (`reserved: None`) and that record, found again by its time and buffer key. A left press anywhere in the records
  area focuses the drawer; only a press on a body line (the record's buffer from its lead on, never its header line, the gutter or between records) starts
  a selection, and the drag is clamped to the record, its end never above the body's first position
  (`a_press_selects_in_the_record_under_it_and_a_drag_stays_in_it`). Any other press clears it; the chat's arm in
  `press_selections` follows the agent's and the preview's, and a drawing press clears it too
  (`preview_press_focuses_and_selects_and_agent_press_clears_it`,
  `a_press_the_drawing_takes_focuses_the_preview_and_starts_no_selection`). The frame ends the selection when its record's
  buffer changes: an edit, a delete, a record a snapshot dropped (a twin with the same words does not take its place), a
  new width or scale, a buffer the trim let go, and a row change (`a_change_to_the_selected_buffer_clears_the_selection`);
  the mark moving onto or off the record is no change to its buffer and keeps the selection (`the_mark_is_a_band_and_moving_it_keeps_the_selection`); a thread opening clears it before the channel's view is
  parked, so nothing selectable is parked and none returns at close (`a_selection_is_not_parked_with_the_channels_view_when_a_thread_opens`). The tint is the last of the chat's rectangles (`ChatView::backs`), over every fill and under the glyphs
  (`the_selection_lies_over_every_fill_and_is_the_last_rect`); it is not part of the `Solid::SelectionBg` paint of the preview's and the agent pane's
  (`paint_text_selections`). A chat selection is never shared with the
  agent. `chat.copy_selection` (`Primary+c`, `Primary+Shift+c`, the `Chat` scope: only in the Chat tenant, so the agent
  pane's, the Terminal's and the REPL's Ctrl+c are as before: `the_chat_copy_chords_resolve_in_the_chat_tenant_alone`)
  writes the selection's bytes through `input::write_clipboard_text`, else the marked message's shown text (its buffer
  after its lead, the header line if it has one), else the status line says `nothing to copy: select text or mark a message`
  (`the_copy_goes_to_the_clipboard_or_says_why_not`); the same buffer ranges copy what the preview copies, markup as shown
  (`chat_and_preview_copy_same_utf8_ranges`).
- `ProxyArms` privately owns the window half of the page proxy (ADR 0035): a host's pages are proxied exactly when
  its own `Connected` said so (no host's event touches another's); a page's listener is armed once per (host, daemon
  port), re-armed on reuse, and an `Announced` page whose port is held, by this window's listener for another host or
  by an unknown process, is never opened. State resolves the dial and reports each refusal on the status line.
- `ActiveLink` privately owns the active connection's hello as the status line and version stamp show it (label,
  project root and its basename, backend version, revision), set only by the active host's own `Connected` and
  relabelled by a switch to an already connected host. `HelloRefusals` privately owns each host's refused hello,
  lifted only by that host's own clean hello; the active host's is the blocking overlay.
- `Gpu` privately owns the window's GPU (the render resources' first stage): the surface, device, queue and the
  surface's configuration, dropped in their original order. The size changes only by `resize`; `acquire_frame`
  reconfigures a lost or outdated surface once and asks again. Device, queue and configuration are lent immutably to
  the drawing code.
- `Canvas` privately owns the render resources' text stage: the glyph text layer, the ratatui terminal over the cell
  backend, the startup scale, the text-scale multiplier (clamped to 0.5..=3) and the cell metrics derived from them
  (the cell width measured from the monospace advance). A text-scale change or a resize re-derives the chrome grid
  from the surface size in the same operation, so the cell count never disagrees with the cell size. Shaping
  (`shape`, which lends the font system to one buffer build or resize), the chrome draw (`draw_chrome`), text and
  overlay preparation and their paint, and the atlas trim are its operations; the cell backend is read through
  `chrome()`. The text layer keeps one frame of shaped runs (`render::text::ShapedRuns`, one for the chrome and one for
  the overlay): a run takes the buffer the last frame shaped for the same text, bold, italic and surface size, whatever slot it
  sat in, and only a run with no such buffer is shaped, into a buffer the last frame no longer needs, so a ring that
  moves a row or a row that gains a run shapes only what is new. The signature leaves the font size out: a metrics
  change re-shapes every held buffer in place (`set_metrics`), which is what makes a buffer matched by its text right
  (`render::text::tests::{a_run_shaped_last_frame_is_not_shaped_again_wherever_it_is_drawn` (which also pins that a
  resized surface shapes every run again), `a_metrics_change_reaches_the_reused_the_spare_and_the_fresh_buffer`},
  `drawer::terminal::vt::tests::a_screen_one_row_further_up_the_ring_shapes_only_the_row_that_came_into_view`). The native pane-mapping fixture checks rejection and clamping against the window's own metrics, with
  points outside any geometry.
- `Brushes` privately owns the render resources' quad stage: the pipeline (lent immutably to whoever builds a quad of
  its own), one solid brush per colour drawn in a pass (a paint rewrites its brush's vertex buffer), the border
  brushes built once per colour before the pass that paints them, the strip logo and nav wordmark (each drawn only
  when it decoded), the help peek's backing, rebuilt only when its alpha changes, and the cell backgrounds' palette,
  one texel per colour, rebuilt before the pass only when the frame's colours change and painted first in the pass
  in one draw (at most 2048 colours a frame have their own texel; a run in a colour past that paints in the nearest
  colour the palette holds). Its bytes are pre-encoded for a surface that does not encode sRGB on write, so a
  background shows its own colour on either surface (the other solid brushes still show darker there). Painting is
  its operation over the `Gpu`; `Gpu` also holds the surface format's clear colour.
  Every texture is made through `Quad::from_rgba8_with_sampler`, which refuses one past the GPU's
  `max_texture_dimension_2d` or of zero size with an error naming its size, so no caller's size can panic the window
  (`a_texture_past_the_gpu_limit_is_refused_not_panicked`).
- A terminal cell (the agent pane, the Terminal drawer) is drawn as a terminal draws it: `paint_terminal` carries its
  background and inverse, and the cell backend (`render/cells.rs`, `cell_colors`) exchanges an inverse cell's
  resolved colours, the default foreground and the surface standing in for the side it leaves unset, so its letter
  shows on a bar of its foreground; the block cursor is an inverse cell and keeps the letter under it. Backgrounds are
  rectangles under every figure, selection and glyph (`project_backs`). The cells a wide glyph covers, which ratatui's
  diff never sends, are blanked in its style, so its background spans its width. Spaces are not text: `project_lines`
  ends a run at its last cell that is not a space and makes no run of a run of only spaces, since a space draws nothing
  (a background, an inverse bar and the cursor are rectangles, and underline is not carried; the blank cells of a
  terminal row are never shaped; `render::cells::tests::spaces_are_not_text`). A box-drawing cell's arms are not
  dimmed by DIM, as its glyph would be (docs/defects.md: TERMINAL-DIM-BOX-ARMS). Tests: `render::cells::tests`, `render::brushes::tests` and
  `drawer::terminal::vt::tests::{an_inverse_bar_keeps_its_letters,
  a_cell_background_reaches_the_backend_and_the_cursor_keeps_its_letter}`.
- `StartupScript` privately owns the harness's one-shots: `--auto-expand`, `--auto-pin` and `--demo-repl-eval` each
  fire once when the startup selection has landed on a non-empty tree (taken whether or not their action queues),
  `--demo-function-methods` once its row appears, and the `--start-path` walk's target and frontier memo, ended on
  arrival or a dead end. The walk itself, which reads the tree and expands, is State's.
- `CaptureRun` privately owns the capture harness's run: the `--capture` PNG, a pending selfie, the
  `--capture-preview` one-shot (and that it was given, which keeps the cursor's own preview standing down), the
  `--capture-cycle` steps (taken once) and the frame count. Each frame asks it for its shot: the harness shot at its
  target frame (`--capture-delay-ms`, else four times `CAPTURE_FRAME` with a capture preview, else `CAPTURE_FRAME`)
  beats a selfie on the same frame; the readback and the exit are State's. The native fixtures read the frame count
  through a reader compiled only for them.
- `FramePacer` privately owns the frame-rate cap: a redraw inside `FRAME_BUDGET` of the last frame is deferred
  (dirty) and drawn at the boundary, so a burst collapses into one frame (the capture harness draws every redraw);
  animations and debounces mark it dirty; the first drawn frame takes the window's focus once.
- `ReplModel` privately owns live and parked row logs, drafts, prompt modes, scroll (and the live row's roll) and history walks, plus
  the window-wide saturating eval counter, interrupt memory, host-qualified eval routes, run-file display records
  and raw-slug lifecycle state. It lends immutable entries and returns owned send plans and effects; its operations
  never take State or expose mutable storage. ReplPresentation owns image caches, geometry and build anchors;
  State retains transport, status, browser/proxy work and persistence. REPL records remain runtime memory, with no new resume format.
- Eval submission consumes whitespace without advancing the counter or resetting history; real submissions register
  before send and trim to 255 before appending. Delayed demo submission replaces the draft without moving scroll,
  including whitespace that submits nothing. Failed sends close the visible entry with an error and retain the
  route. Registered replies use (event dial host, eval id) and the normalized sending-row key, even across switches;
  a recorded missing parked row drops output. Unknown owners keep the legacy live-log fallback. Acceptance leaves
  routing and flight state intact; terminal replies append to streamed output. Done consumes run-file display
  information and reports real elapsed time. Reconnect reopens only that host's named closed live/parked runs,
  appends what the hello carried each run printed while the window was not connected (`HelloRes::repl_text`, a run a
  REPL's host carried over a daemon restart; one `stdout` frame, the run's output, not the window's own), then the
  link-back line, and reinstalls routing (`model_tests::a_reopened_run_shows_the_text_its_hello_carried`). A run the
  hello names that the window holds no entry or route for, whose record names its row (`ReplText::workspace_id`, keyed
  through `reply_ws_key`), is opened in that row in flight, marked `carried ▸ a run that began before the daemon
  restarted`, with that text and no link-back line, and routed, so its frames, its `done` and a Ctrl+C reach it; a row
  not visited gets a parked record for it; a record with no row opens nothing
  (`model_tests::a_run_the_window_holds_no_entry_for_is_opened_marked_carried`).
- Lifecycle and Browser are control frames, handled before eval mutation. State translates lifecycle hints through
  RowDirectory and Started hints through reply_ws_key; Started admits only existing live/parked destinations and
  skips duplicate ownership. Lifecycle refreshes the event host's listing. Presentation supplies nonempty listing
  catch-up; insertion retains unmentioned values but may overwrite mentioned ones, without freshness arbitration.
  Default migration preserves an existing destination record and rewrites only matching host-qualified routes; when the
  destination is the row shown, the raw record's runs in flight (a carried run opened before the default was known)
  join the row shown instead;
  lifecycle retains raw slugs. A destroyed row's parked record is forgotten at State's existing cleanup point, under
  `(host, slug)` as given (a destroyed row is never a default row, so no default-slug collapse), by the window's own
  destroy reply and by the sweep of every row a listing drops.
- A selected row that is destroyed is left when the window learns of it: by the window's own destroy reply, or by a
  `workspace.list` that no longer has a row the host listed before (another window, the command line, a row's end).
  Both ask `RowDirectory::leave(hosts, selected, event_host, Gone)`, decided before `commit_replace` consumes the
  listing, which names the next session in the whole Sessions list (the computers in `ordered_hosts` order, each
  listing in the daemon's order, default first then by slug), below the selected one first, else the nearest above it,
  among visible rows that are still listed and not noted as destroyed. A destroy is noted when requested
  (`State::request_destroy`) and when answered; a note ends when a listing lacks its row, or when the destroy is known
  to have left the row alive or its outcome is unknown: the daemon's refusal, a `kept` answer for that row, and the
  loss of the computer's link (`destroy_answered`, `clear_destroyed`, `note_connection`). `apply_leave` first makes the
  pane paint as a new one (`AgentPane::show_no_attachment`), so the gone row's last screen is not held while a cold
  neighbor attaches, then switches as `switch_to_workspace` does (`show_workspace`; the Projects tree's cursor follows but where it is on the row of the chat that ended); with no such row anywhere it goes to the event host's
  default row, and a switch to a row with no attachment shows the empty pane too. After a listing, every row it
  dropped is forgotten (`dropped`). What the person goes on typing was for the session that is gone, so the keys leave the agent pane, and the
  preview unless an edit or the overview has them, for the navigation pane, and stay in a drawer or an edit; until the person acts no text reaches
  the session shown now, whichever pane has the keys (input's contract has the rule). What is not the session's goes on taking text: the
  Terminal drawer's one shell, the Chat's Connect step, and a question about a project, a chat or a place. A question about a file of the gone
  session's tree goes with it (`FocusPrompts::session_gone`), since its answer would be sent for the next session. The status line says
  `<name> has ended; <the next> is shown now`, or at the window's own destroy its words (`session ended · '<name>'`, a kept chat's below) with ` · <the next> is shown now`. A lost link is no end: the session stays shown and
  typing goes on as before, and a list that lacks it once its computer is back is its end. Test: `an_end_an_absence_and_a_second_press_meet`. A destroy of any other row, of another computer's row, or one the daemon refused
  leaves the view as it is. Limits: the dying row stays in view from the request to the reply or list that tells the
  window it is gone; a visible default row that is destroyed in view is kept by the daemon and stays selected with its
  pane ended (no move); a selection resumed before its host's first list is never "gone" (a row destroyed while the
  window was closed stays selected until the person moves); the neighbor may be a row of a computer that is down; and
  a neighbor or default row whose `resolve` refuses leaves the view where it was (the refusal is shown), with the keys where they were. Pins:
  `what_is_typed_after_an_end_reaches_no_other_session` and `a_question_or_an_edit_at_an_end_keeps_what_is_not_the_sessions`; the
  `leave`, `destroy_answered` and `clear_destroyed` tables and the pane tests in the unit suite; the calls into them
  (`request_destroy`, `note_connection`, the reply, the sweep, `apply_leave`'s clear and move and the key of the sweep) by
  `a_destroyed_session_moves_the_view_to_a_neighbor` and
  `a_destroy_in_flight_and_a_dropped_row_are_handled_by_the_window` in the native State fixtures (the
  `window_minimized` target: the per-landing hosted run executes them alone on Linux under a virtual display and
  Mesa's software Vulkan driver (`child fixtures`), and the hand-dispatched release gate runs the whole target on Windows
  and macOS; the local gate compiles these fixtures but does not run them).
- Edits reset scroll to the tail without resetting a history walk; first Up saves the original draft and Down
  beyond newest restores it. Only in-flight entries are excluded: completed session-originated runs participate.
  Entry prompts keep their submission mode. Interrupt prepares every ordered live in-flight id, forces only the
  same remembered set, and remembers only successful sends. Interrupt memory stays window-wide through restore,
  clear and fresh runs. With no run, Ctrl+c clears draft and exits pkg mode. Page/wheel integer conversion and
  saturating fine-line scroll retain their distinct arithmetic; rendering supplies the final clamp.
- A person's REPL scroll eases a row at a time: `scroll_rows` (the wheel, PageUp/PageDown, Ctrl+u/d) and
  `scroll_line` (Alt+Up/Down) ask the model's `RingRoll` with the event's instant and the length (`State::scroll_ask`),
  and at a zero length apply their own arithmetic at once, as before. `draw_chrome` reads the scroll for the build only
  through `frame_scroll`, which spends the roll by the page arithmetic first (the drawer's rows as the cap), so no read
  can precede the spend (`scroll()` is test-only); a read before it would be undone, since the commit writes the built
  value back. It marks the pacer dirty while the roll moves. The tail is the page arithmetic's floor and stops the
  roll; the top is the commit's clamp (`commit_rendered_scroll(built, shown)`, a shown scroll below the built one),
  which stops a roll toward it and not one away from it. Learned only when drawn, the top costs up to two frames that
  show nothing new: the frame that asks past it (clamped) and the one its spend had already asked for. An edit, a history step, a submit, an interrupt, Ctrl+l and a fresh run return to the tail and
  stop the roll (`scroll_to_tail`); a switch's capture finishes it, so the row parks where the person asked, and a
  restore stops it. A page that reaches the tail lands there however much output the anchor held the view steady
  through. Tests: `model_tests::a_page_is_spent_in_whole_rows_and_a_submit_moves_at_once`,
  `an_edit_a_history_step_ctrl_l_and_a_fresh_run_stop_a_roll_at_once`, `a_row_switch_finishes_a_roll_where_it_was_asked`,
  `the_top_and_the_tail_stop_a_roll`, `a_one_row_step_shows_at_the_first_frame_and_no_frame_follows_it`,
  `a_page_that_reaches_the_tail_lands_on_it_while_output_arrives`. The frame's glue (the spend before the build, its
  `mark_dirty` and the cap) is pinned by the native fixture `a_repl_wheel_tick_rolls_a_row_at_a_time` (a wheel tick
  through `mouse_wheel`, the pacer cleared before each `redraw`; in `run_state_fixtures`, so only under a display); the
  key call sites rest on reading, like the other State handlers.
- Ctrl+l clears log, scroll and ReplPresentation's image caches, retaining draft, prompt mode and history walk. A fresh file
  run clears log, scroll, mode and history, retaining draft and image caches until normal pruning. Every restore
  requests a build-anchor reset, including a first visit. Behavior proofs: `drawer::repl::model_tests`, including
  demo scroll preservation and Started-frame dispatch, and the moved `drawer::repl::log::tests` characterizations.
  The two existing native REPL fixtures still run through the event queue with allocated ids, alongside the
  kept-default draft control; hosted
  Windows/macOS execution remains required.
- `ReplPresentation<I = Quad>` privately owns decoded images, rebuilt image slots, the previous completed
  scrollback pixel rectangle, the half-open visible line window and the build anchor. Image and slot records are
  private too. State supplies the normalized row key, starting flag, immutable model entries and cell metrics;
  the owner never takes State or mutable model storage. Real base64/image decoding uses a narrow upload port;
  the same clipping and placement operation uses a narrow painter in production and portable recorder tests.
- Image identity is (normalized WsKey, eval id, frame index). P7f-image-alias names the old cross-row cache hit;
  its behavior witness is `images_follow_the_row_eval_and_frame_that_produced_them`, with the unqualified-identity
  mutation run first before accepting the correction. Cache refresh decodes missing images before pruning;
  successes are reused, failures retried and retention follows the active row's surviving eval ids, including
  every cached frame index of each survivor. There is no parked texture cache, LRU or new image budget.
- Chrome refreshes images and builds owned lines before ratatui, for every drawer tenant. Builds use the previous
  pixel width/height (zero initially, with caption fallback), preserving the one-frame resize lag. The owner fits
  figures to both dimensions without upscaling and replaces slots every build. Chrome computes capped multiline
  input and tail-relative clamped scroll through the owner even for other drawer tenants. State commits model
  scroll only after ratatui succeeds, preserves pane/terminal resize order, then commits the REPL pixel rectangle
  and window before Monitor layout. Image painting remains after Monitor and before media/text, clipped to the
  REPL scrollback with one-cell left inset and absolute slot/window offset; success restores the full-surface
  scissor and painter errors propagate. Presentation and result acknowledgments remain after frame presentation.
- Anchor geometry compares raw bits of width, height and both cell metrics, excluding rectangle position.
  Matching geometry compensates signed growth from the previous newest entry's start, searches numeric eval ids
  from the end and clamps to u16; tail zero follows output, vanished anchors leave scroll alone and reseed, and
  empty builds remove the anchor. Restore resets only the anchor on found and missing rows. Pixel geometry stays
  window-wide, outside row snapshots and persistence. Clear effects remove images/slots only; fresh file runs
  leave them until normal pruning. Portable behavior tests: `drawer::repl::presentation::tests` and
  `chrome::view::tests::repl_drawer_layout_uses_the_owner_window`; existing line and shaping controls remain.
  These tests establish owner decisions; native REPL/result/rendering and the pre-present pane fault still require
  the hosted Windows/macOS release gate before this rendering-owner pass lands.
- `State` applies REPL catch-up, migration on every applicable refresh, then status before attachments,
  declarations, capture cycling and tree rebuild. Switching snapshots before host/default changes and restores
  REPL independently of the general UI snapshot. Connected reopening still precedes session on_connected;
  destruction still reconciles the ledger before the move and cache cleanup. The exhaustive router is unchanged.
- Final window teardown has one shared three-second OS-clock process deadline, independent of the UI and transport runtime; it starts at the terminal decision, after any daemon acknowledgement and notice presentation.
- `FocusPrompts` privately owns focus, nav prompts, captured scale focus and stayed notice. It lends
  immutable observations and owned drafts, never takes State or exposes mutable storage. `State::set_focus` only
  delegates; moves preserve prompts/notices. State retains admission, validation, sends, pending markers and redraw.
  Create closes on send success; delete on either outcome. Scale success enables the bar, closes, arms save, then
  restores captured focus once; failures retain text/focus. Cancellation consumes saved focus even after leave
  removed its prompt. Quit alone refuses replacement. Begin leave clears only prompt/stayed; only successful lease
  stay reopens Yes for Keep or records Handover stayed. Text consumers keep a stayed dismissal key. Raw-key, picker,
  pointer presence/modal/focus/selection ordering and dialog precedence remain unchanged. Quit-open/refusal events
  retain the `sot::ui::app::exit` target and finite fields; the other moved events retain their original modules.
  Hints use bound labels, format text before sampling their clock, take no input and wake/expire at four seconds
  including equality. All fields are runtime only.
  Behavior tests replace both focus scans: `input::focus_prompts_tests`, `input::keypress::tests`,
  `nav::files::prompt::tests`, `app::{exit,dialog}::tests`, `app::handler::idle_tests`, `chrome::panes::tests`.
  They drive production continuations. Native window-close retains its scenarios and hosted gate requirement.
- `LayoutHelp` privately owns the shown drawer, maximize/wide flags, Help browsing, the first return origin and startup
  requests, including private nested storage. It returns owned effects, never takes State and lends only immutable
  observations. The drawer has five tenants (Repl, Terminal, Monitor, Chat, Widgets) besides Help; Chat shows the held records (`drawer/chat/`) and
  its keys reach no REPL handler (`input/CLAUDE.md`). Ordinary toggles and a row switch abandon the origin and request Monitor sync, after focus and before binding
  feedback/redraw. Automatic REPL opening keeps setting/base-preset gates; demo opening ignores them; Terminal
  failure closes only selection. These paths preserve other layout/Help state and keep held subscriptions. A row switch
  replaces the drawer with the entered row's (`enter_row_drawer`, applied after the REPL and view restores): Help is the
  window's, so it closes, its hidden maximize returns with the focus it took (focus still in Help goes back to where Help
  was opened from) and its origin goes; `row_drawer` parks what Help covered, with its height. The
  effect requests Monitor sync, so a drawer left or entered as Monitor takes or drops the subscription as a toggle does,
  and moves focus to the tree only when the focus was in the drawer and the entered row's drawer is closed; an open one
  takes none, except a full-height drawer that the focus would leave covered, for a person's own switch with no pane
  maximized (the row-drawer paragraph under `ParkedViews`). The Chat's watch follows `chat_shown`, so it follows the restored drawer. Pinned, for a drawer at its own height, by
  `entering_a_row_shows_its_drawer_and_moves_only_drawer_focus_off_a_closed_one` and
  `a_switch_while_help_shows_closes_help_and_keeps_the_layout_it_hid` and
  `a_switch_while_help_shows_returns_the_focus_help_took_and_never_moves_it_into_the_entered_drawer`.
- The Widgets drawer is its row's, as every other tenant's is: parked, entered and swapped by the same rules. What it shows over the whole window is the window's and no row's: every session's widgets
  (`every_session`) or a full card of the drawer's (`card`), the wall (`wall`), which this tenant has in place of a full height, on every
  preset: `maximize_slot` gives it the whole area as it does a maximized pane, so nothing beneath is laid out, no terminal is resized
  and a web view is hidden. It stands only while it has the keys: a focus on any pane it covers ends it (`focus_moved`, from
  `State::set_focus` and each frame), and so does a switch of row, which parks the drawer at its own height (`park_drawer`). Whatever ends it leaves the row's drawer
  open, but the Widgets' key, whose third step closes both. At that close and at `Escape`'s (`close_wall`), and at a switch from every session's, the keys go to the pane that had them (`widgets_from`), or to the tree where
  the layout has that pane no more. Help over it gives it back. The maximize key and the wide preview's do nothing on it. Another
  drawer's key opens that drawer at its own height, and another's full height never makes the wall. Pinned by
  `the_widgets_key_steps_the_drawer_the_whole_window_and_closed`, `the_wall_ends_as_the_focus_leaves_it_or_the_row`,
  `the_widgets_drawer_is_its_rows_own`, `a_full_card_has_the_whole_window_and_leaves_the_drawer` and `help_and_the_other_drawers_over_the_widgets`. The Queue opened over the wall has
  the same rectangle, and the wall is there as it was when the Queue closes; the Widgets' key over the Queue ends it, as any
  drawer's does, and the pane that had the keys before the Queue has them once the widgets close. Pinned by the Queue's two fixtures of the
  drawers beneath it.
- A drawer's own key cycles it (`LayoutHelp::cycle_drawer`, called by `drawer_chords` alone): closed opens it at the
  preset's height, an open one goes to full height, a full one closes; another tenant's key swaps and keeps the height. Over the open
  Queue, which has the drawer out of sight, a key shows its drawer and steps no further (`LayoutHelp::show_drawer`).
  `toggle_drawer` stays one step (open, swap or close) for every other caller (the Chat Connect step, the native
  fixtures), so a toggle closes a full drawer at once. Full height is a third state of `layout::compute`
  (`drawer_full`), not a rewritten preset: the drawer keeps the horizontal extent it has at the normal height and takes
  the whole inner height, the columns it spans (`LayoutPreset::full_span`: those left of the agent column, all when the
  preset has none) are not laid out, and every column right of them keeps its rect at every window size, so the agent
  pane and its terminal are neither moved nor resized by a press. A preset has no full height (`full_span` is `None`:
  the agent column first or alone, or no drawer) and the key goes from open to closed on it. `compute` also keeps the
  normal height (the layout state stays full, the geometry declines) where the column just left of the agent column is
  under 2 cells wide, so the drawer already spans the whole width, whatever the agent pane's own width, and where the
  window has under 7 rows, which has no drawer at any height; the middle press is then a dead step. A `repl` column in a preset is not
  special: the drawer's rect wins over it at every height. The invariant is that focus never rests on a pane that is
  not drawn: `LayoutHelp::full_shown(base, focus)` is true only while the flag is set, a tenant (not Help) is shown, the
  preset has a full height and the focus is the drawer or a column right of the covered ones, so a focus anywhere else,
  by any path, lays out the normal height with no call to make; `spatial_slots` and the frame read the same function.
  The flag itself is the second half of the shown row's drawer: parked with the tenant as one `RowDrawer` and entered with it
  (a row comes back to the height it was left at; a row never given a drawer shows none, and a row left at its own height is not
  made full by another's), and `settle` drops it when it is not shown (`frame_layout`, the frame's only way to its layout, and the start of the key), so a
  full drawer never comes back without its key; `set_drawer` drops it when the drawer closes, by any path, and Help
  keeps it for the drawer Help covers, which is drawn at the normal height meanwhile. Maximize over a full drawer shows
  the drawer alone and restores to the full height; the wide-preview key over one hides the agent column, so the
  covered columns are all of them and the drawer fills the window. A full drawer covers the nav pane, which carries the
  status line, so while the nav is not laid out (a full-height or a maximized drawer, and the open Queue; a maximized agent pane or preview
  still shows it nowhere) the status line is drawn on the drawer's or the Queue's own top border by the one function that fits a border row (below): the
  same words, in the one place that owns their holding and rewriting (`StatusLine`), without the nav's `status: `
  label, as one row (`cell_row`) at the right of the border, cut with `…` where the room is short, and nothing where
  fewer than 4 cells of it would show. A message longer than that is cut there for good once its 10-second
  hold ends and the connection line replaces it; before that, the drawer at its own height shows it whole in the nav.
  No word ends full height (a refused post's reason, a copy, the REPL's `Primary+l`, a notify). Only an answer that is
  the preview does, decided by what the last frame drew (`State::reveal_preview`: no preview pane drawn, while some
  other pane is, and the layout has a preview column), not by the layout state: it ends whatever covers the preview, full height and maximize together
  (`LayoutHelp::uncover_preview`; the next full height comes from the drawer's key). The callers: a chat picture's
  original asked for (`Primary+o`, a tile's release; `with_chat` sees the request go out) and its arrival
  (`install_chat_picture`, so a drawer made full or maximized again before it came is undone); and `Primary+u`, which
  with the preview covered, at full height or maximized or both, shows it, says so and posts nothing, and posts at once
  where the preview is drawn (a layout whose full height leaves it in view, a dead step). A layout with no preview
  column at all (`State::preview_possible`) is the person's choice and has nothing to uncover: the drawer keeps its
  height, `Primary+u` posts as it always did (the file the preview source holds, which follows the nav cursor), and an
  opened picture says `picture not shown: this layout has no preview pane` (`settle_chat_picture`). The border's words
  take the room from the drawer's title only while a word holds the line (`StatusLine::is_held`); the idle connection line
  is claimed after the title (below). While Help is over the
  drawer the Chat's keys are not live, so none of this is reached. A search of the key and click paths found no other
  that puts something in the preview while the nav, which would move its cursor, is covered; what the daemon or an
  agent sends (`show-result`, a preview command, a changed file) is nobody at this window asking and leaves the height.
  Limits: a preview column too narrow to lay out (about 1 percent) still gets "it shows now" and nothing shows, and
  two keys within one frame read the layout of the frame before; the nav's prompt line and the leave and lease lines
  are not drawn while the nav is covered; no person has used it; the Terminal's pty is
  told the rows once each way (its width is unchanged), the REPL and Chat lay out from the rect each frame and the
  Monitor chart is planned from it, which the view test pins for the rect and reading covers for the rest. Pinned by
  `a_drawers_own_key_cycles_closed_open_full_closed`,
  `full_height_covers_its_columns_and_moves_nothing_else_on_every_preset` (the three default presets and user presets
  with the agent column first, alone, in the middle, with a `repl` column on either side of it, and a single column,
  at widths 20 to 300), `another_drawers_key_swaps_and_keeps_the_height`,
  `every_close_ends_the_full_height_and_a_toggle_closes_in_one_step`, `full_height_is_shown_only_while_the_focus_is_drawn`,
  `the_drawers_key_meets_the_height_that_is_shown_not_a_stale_flag`, `full_height_waits_for_a_column_left_of_the_agent_wide_enough_to_lay_out`,
  `no_key_path_rests_the_focus_on_a_pane_that_is_not_drawn` (Help then a spatial move then a row switch or a run,
  a reveal of the agent, the wide-preview key), `help_and_maximize_over_a_full_drawer`,
  `an_uncovered_preview_ends_the_full_height_and_maximize_and_the_key_goes_full_again`,
  `chrome::view::tests::{every_tenant_fills_the_rect_a_full_height_drawer_stands_in,
  the_status_line_is_on_the_full_drawers_border_and_in_the_nav_otherwise, a_long_status_is_cut_on_the_border_and_whole_in_the_nav,
  the_borders_words_fill_their_room_and_keep_their_marker, a_held_word_outranks_the_drawers_title_and_the_idle_line_does_not}`
  (widths 46 to 200; 56 to 90 with the focus on the agent pane) and the native State fixture
  `a_full_height_drawer_shrinks_only_for_an_answer_that_is_the_preview` (a refused post, a copy, a notify and the REPL's
  `Primary+l` leave the height; `Primary+o`, the picture's arrival after the drawer went full again, and `Primary+u`
  end it, in a full and in a maximized drawer; a drawn preview is not said covered; in a layout with no preview pane a picture asked for leaves the full height and says it
  cannot be shown, and the post key goes on as before).
- Every pane's top border row is fitted once, by `chrome::border_row::fit`, from the pane's interior cells less the cells the clock
  and the battery take of the row (`ChromeView::clock_spans`, the one place that measures them), and written by
  `ChromeView::paint_border_row`; no other painter writes the row, so a cell no piece covers keeps the wireframe's glyph, a
  junction included. The order of claim: the pane's name (`help::Context::title` with the keys in the pane, its short name
  without), never cut; a status word that answers a person's action while it holds the line, on the drawer's border where the
  nav is not laid out; the pane's title (the Chat drawer's step, channel and state, the preview's file and its pin, the
  Monitor's host; the nav's `mode:` and the REPL's `julia` without the keys); the idle status words, the connection line; the key
  hint (`help::border`). A piece that does not fit whole is cut from its end with `…`, a file's name from its middle so its end
  and its pin stay, by one cut (`border_row::cut`) that counts display cells and puts the mark on a cut of any size; a piece is
  left out where fewer than `MIN_CUT` (4) cells of it would show, which is the least that tells a file's name from its folder;
  the hint alone is never cut, whole or absent; the status words keep one cell of the frame between them and the pieces at the left, and the left text always ends in a blank cell, so no text, whole or cut, touches a frame glyph or the clock. Pinned by `chrome::view::tests::every_panes_border_row_is_fitted_once_by_one_rule`
  (every pane and drawer, with and without the keys, a plain, a double-width, a pinned and no title, a window at its own
  height, at full height with the connection line and with a held word, and maximized against the clock, at every fourth width
  from 40 to 230 columns: the name whole, the order, the hint whole or absent, the mark, the file's end and its pin, no piece
  under the clock, every uncovered cell the frame's, a cell of it between the status words and the rest, every text run blank at both ends) and `border_row::tests`. Limits: below the name's width the name is
  clamped with no mark; a double-width glyph that does not fit leaves a cell of a cut empty, so a cut can show 3 cells at the
  floor; with a file shown the preview's own key hints are seldom visible, since the hint is claimed last (the help key shows
  them); the nav's `mode:` and the REPL's `julia` are not on the line while the pane has the keys, the name saying them; the
  help drawer's border and every layout that puts a pane at the clock are covered by the sweep, a layout with the preview or the
  drawer in the last column only through the maximized pane; no person has seen it in a window
  (CHAT-TITLE-COVERED-WHILE-THE-PANEL-HAS-THE-KEYS).
- Maximize follows focus, yields to a leave line without clearing, and leaves spatial navigation on the preset.
  Context-admitted restore peels maximize before gated wide restoration. Wide enable bounces only Llm; admitted
  agent reveal clears wide before focus/paste without dismissing prompts. Help resets browsing, saves only the first
  focus/drawer/maximize origin (never wide), and consumes it once on close. Startup starts peek then drawer before
  draining events. Peek keys retain captured context/repeat rules; focused browsing passes window action scopes.
  Browser status precedes redraw; logs retain global_keys targets/fields/order. Overlay preparation stays after chrome
  draw, suppresses dialog spill and clears stale/expired peeks or promotes for insufficient space, but not over the overview's page, where the list is cut. Idle retains the
  five-second hold, 240 ms fade, 16 ms fading cadence and hint deadline. State retains settings, geometry, resources,
  persistence and external effects. Behavior tests: `input::layout_help_tests`, the Help characterizations and
  `app::handler::idle_tests::peek_deadlines_wake_fade_and_expire_without_postponement`. Native Monitor fixtures use
  public selection operations with independent subscription setup; fresh Windows/macOS release gates cover 7g/7h.
- `AgentPane` privately owns the host/attachment target, size, selection/drag, selected client, host-bounded warm
  pool, held keys by row, presented live run and dwell, hold, dial reason, request/client clocks, warning count, feed,
  discarded-input count, its scroll motion and composed `PanePresentation`. Its operations never take State or expose mutable
  clients/screens/storage. The narrow
  `PaneClient` port uses `FeAttachClient` in production and a scripted client in `agent_pane/owner_tests.rs`.
  State applies owned effects for transport sends, asynchronous retirement, logging, redraw, clipboard and persistence;
  it keeps host/dial configuration, pointer geometry/residue, create origins and multi-owner event ordering.
- The pane's wheel (forwarded, never eased, when a program in it tracks the mouse; a program on the alternate screen is
  moved at once) and PageUp/PageDown (a key to a program on the alternate screen; a program that only tracks the mouse still
  has its ring paged) ask its `RingRoll` (`State::scroll_ask`),
  and `spend_scroll`, run after the pump in `pump_pane_attach_term`, moves the ring the rows the curve has reached and
  answers whether frames must keep coming. The client's own offset stays the one position; the edge and the tail's landing
  are `RingRoll`'s. Typing and pasting (`reset_scroll`, back to the live tail) and a reshape stop it, a client's install ends what
  an earlier client's roll owed, and a switch finishes it first, so the parked ring stands where the person asked. A reshape
  moves no view: the emulator keeps a view scrolled back at the line it starts in (the capsule contract's guarantee 6), here as
  in the Terminal drawer (`a_view_scrolled_back_stays_at_its_line_through_a_change_of_size`;
  `a_page_scrolls_the_ring_a_row_at_a_time_and_typing_returns_at_once`, `a_scroll_stops_at_the_tail_and_at_a_reshape_and_a_switch_finishes_it`,
  `a_client_installed_after_a_kept_rows_invalidation_owes_nothing_of_the_old_ones_roll`).
  The State glue (the three call sites and `mark_dirty`) rests on reading.
- Switch compares the whole host/attachment pair, captures/parks the departing client and sets Pending before sending;
  only a successful open send commits the target. Direct replies require that pair, the active host and an empty slot.
  Exact warm reuse precedes dial configuration; pruning uses committed host-local stored attachment names, including
  same-name canonical replacements. Unresolved dials stay retryable; missing/unusable configuration and matching
  open failures retain reasons. Warnings count changed failure-status edges and reset on each installed client.
  The coordinator logs a prepared attach before warm resume and before sampling the installed client's start clock;
  the request clock keeps its earlier origin. Direct-reply admission already guarantees an empty active slot.
- Typed keys and pastes for a selected row are held locally until its installed Capsule client is checkpointed,
  attached, alive and its screen has been presented. Held input has a visible count and one mark for each held input (the newest that fit), followed by
  the Enter/Esc hint. Once input is held, further typing stays behind it; only a fresh, plain Enter after a presented
  live screen and the one-second `HELD_SEND_DWELL` sends exactly the held bytes, as one input. Enter before the screen
  is live is held as CR; an early or repeated live Enter sends and adds nothing. Esc drops the held inputs and reports
  their count; Backspace removes the last key or whole paste. Keys are interpreted logically and without modifiers.
  Held keys belong to the host/attachment `WsKey`, survive switches, warm eviction and kept-row invalidation, and are
  removed by host-local row pruning. The total held bytes per row are bounded by capsule's `HELD_INPUT_CAP`; an input
  over that bound is refused whole and counted once, as is input with no selected target. The overlay says the count and then draws
  one `•` for each held input (a key, an escape sequence or a whole paste) and `⏎` for one that holds a carriage return
  (an Enter, or a paste with a line break), and nothing of the held bytes, so a password typed while the screen is not
  live is never drawn, and neither is a paste's length or which keys were arrows (the count still says how many keys
  were typed); pinned by
  `owner_tests::held_keys_draw_marks_never_the_typed_text`. A person cannot read back what Enter will send, only how many
  inputs are held and whether an Enter is among them, and Esc drops them.
  `live_since` starts only after present and is cleared on a nonlive observation, switch, installation or changed
  screen run. Every live key, paste and mouse sequence names the checkpoint's `screen_run` through
  `send_input_in_run`. Before sending held keys, a different worker `run()` keeps them and clears the dwell, reporting
  that the restarted row's screen must show again. Limit: a worker that moves after this check can still reject the
  send as counted `RunEnded`, with its existing notice; unknown delivery is never retried automatically, and a key the row refused as from a client that is not the driver, after the capsule's one retake, is shown as not sent (`agent_pane::attach_tests::keys_the_row_refused_are_said_not_sent`). The row's answer to the last input, when a person must see it (`input_outcome_notice`: delivery unknown, run ended, not sent), is a row of the pane's overlay, between the reason line and the discarded-keys count (`pane_overlay_lines`), read from the client's `last_input_outcome` at each view while it stands, so it shows until the next input and nothing on the status line replaces it (`owner_tests::{unknown_delivery_is_reported_in_the_pane, a_second_refusal_after_the_first_shows, a_refusal_stays_shown_while_other_words_come_and_go_on_the_status_line, a_refusal_clears_at_the_next_input_that_is_recorded}`); the status line carries nothing of it. The worker
  refuses any input before its first attach, so the pane never relies on a queue there. The notice that keys were
  discarded is the pane's count plus the client's own, drawn over the pane, and an attach, cold or warm, does not clear
  it. `DiscardNotice` owns the pane's count with the record of what a frame drew (the notice's row and the total shown),
  and its `dismiss` is the only clear: only a person's act dismisses it, and only a count a frame has drawn (a discard
  since then is unseen), so neither a row switch nor the daemon's kept-row reply does, and the notice, which names no
  row, goes on showing over the next row. The client's own count lives with its client: it leaves with a retired one and
  comes back with a parked one. The acts are a key held or sent, Esc, Backspace or the Enter that sends, or a click
  on the notice's row. A key that holds or sends nothing (a modifier alone) leaves it, a discarded key adds to it, and a
  dismissal clears both counts (`a_discard_notice_outlives_the_attach_until_a_key_or_a_click`,
  `typed_keys_past_the_hold_add_to_the_notice_and_a_key_that_does_nothing_leaves_it`,
  `a_discard_after_the_last_frame_is_not_dismissed_unseen`,
  `the_enter_that_sends_held_keys_dismisses_the_drawn_notice`, `the_clients_own_discard_count_is_dismissed_with_the_panes`,
  `a_row_switch_does_not_dismiss_the_notice`, `a_kept_row_reply_does_not_dismiss_the_notice`,
  `a_click_on_a_held_line_leaves_the_notice_and_a_click_on_its_row_dismisses_it`; a full hold says so, `an_enter_the_full_hold_refuses_says_so`).
  A client that leaves the pane (dropped by a switch, evicted from the warm pool, retired dead, retired with its row, or
  by the kept-row invalidation; a parked client keeps its queue and sends it) is retired through the capsule's `retire`,
  and the inputs its worker never took, and the held keys of a row pruned away, add to the count
  (`a_client_retired_with_input_waiting_is_counted_as_discarded`, `held_keys_dropped_by_pruning_are_counted`). A wheel while nonlive only
  scrolls locally or reports Pending and never holds mouse bytes. Behavior tests in `agent_pane::owner_tests`:
  `keys_typed_while_a_row_connects_are_held_and_sent_only_on_an_armed_enter`,
  `held_keys_stay_with_their_row_across_a_switch`, `held_keys_are_not_sent_into_a_run_the_screen_did_not_show`,
  `held_keys_past_the_bound_are_refused_and_counted`, `esc_drops_and_backspace_removes_the_last_held_key`,
  `a_repeated_enter_never_sends_held_keys`, `a_wheel_while_connecting_holds_nothing`,
  `held_keys_show_safe_text_and_the_tail_that_fits`, `a_redial_or_new_screen_run_requires_another_presented_frame`,
  `ordinary_input_and_wheel_name_the_shown_run`, `pruning_drops_only_the_removed_hosts_held_rows` and
  `kept_row_invalidation_preserves_the_existing_scope`.
  Held pixels never receive input. Copy uses client-or-blank and clears selection only after clipboard success.
  A copy (`agent.copy`, `Primary+Shift+c`) joins a row the terminal wrapped onto the next (no newline, trailing spaces
  kept; a wide character that found one column left wraps and flags its row in the vt100 fork, its empty cell no text)
  and ends every other row with a newline, a program's own line breaks kept, Claude Code's word wrap of its replies
  included (continuation rows indented two columns, the break's space dropped), since the window cannot tell them from
  a real newline (`copy_joins_a_wrapped_row_and_breaks_where_the_program_did`,
  `a_row_that_exactly_fills_the_width_and_ends_in_a_newline_is_not_joined`, `a_wrapped_row_keeps_the_spaces_at_its_wrap_point`,
  `a_wide_character_that_did_not_fit_the_last_column_copies_joined`,
  `the_default_copy_keeps_every_break_the_program_made`: a rule, a table border, a path or a URL starting the next row is
  not a wrap). `agent.copy_line` (Copy as one line, `Primary+Shift+l`, in the Agent pane's help beside Copy selection) is the
  explicit gesture for a command or paragraph the person knows is one line: the same `copy_text` with `one_line`, where
  terminal wraps join as above and every other break is one space with the next row's indent dropped; a blank row is
  skipped (a gap between paragraphs is one space too, no trailing space); where the row above reaches the last column
  the program may have cut a word wider than its row (Claude Code's wrap-ansi, `trim: false, hard: true`, read from the
  code's options), and the selection's own continuation indent (the smallest first-text column of the rows after the
  first) decides: a next row starting there continues the word (no space), one starting further in is the row wrap-ansi
  starts with a space after an exactly full one (one space) (`cut_word`, `continuation_indent`;
  `copy_as_one_line_joins_a_command_the_program_wrapped`, `copy_as_one_line_keeps_a_word_cut_at_the_last_column_whole`,
  `copy_as_one_line_adds_a_space_after_a_word_that_ended_exactly_at_the_edge`,
  `copy_as_one_line_keeps_the_space_before_a_long_word_after_a_row_that_ends_at_the_last_column`,
  `copy_as_one_line_skips_blank_rows_and_text_the_selection_does_not_reach`). Only the agent pane copies from a terminal
  screen. Limits: both copies rest on the terminal's per-row wrap flag, and a width change clears the flags until the
  program redraws; the one-line copy joins every row in the selection, so a list, a table or a path list selected into
  it becomes one line (the person chose it); the cut-word join assumes the program wraps at the pane's last column (the
  pane's width less its indent), since the selection's widest row cannot tell that width from its longest ordinary
  row, which would then read as a cut: a program wrapping narrower leaves a space inside a cut word
  (`copy_as_one_line_needs_the_program_to_wrap_at_the_panes_width`); with fewer than two continuation rows there is no
  indent to compare, and a row that reaches the last column joins with no space only when its last word and the next
  row's first would not fit one row together; a real newline after a row that fills the pane exactly, followed by a row
  at the indent, joins as a cut word; and a wide character's second cell adds no space
  (`a_wide_character_copies_without_a_space_for_its_second_cell`).
  A copy the selected row's output asks for (OSC 52, Claude Code's `/copy`) is taken from the selected client
  alone, once that client has drained the output that waited for it at its install (`copy_quiet`: a warm client's
  backlog is an earlier view of the row), and a copy whose sequence began in that backlog is dropped too
  (`copy_tail`, while the parser is mid-sequence); State decodes it (`copied_text`) and writes this window's
  clipboard, the status line saying the count or why not. Limit: output the row sent while off screen and the window
  had not read yet when it came back counts as new. Proof:
  `agent_pane::owner_tests::a_copy_is_taken_only_after_the_installed_clients_backlog`.
- Every copy to and paste from the OS clipboard goes through the window's one handle (`input::write_clipboard_text`,
  `read_clipboard_text`), made at first use and kept for the process's life, since on Linux (X11) a copy is served
  by the handle that set it; a handle whose write failed is made again at the next use.
  Pending resize tracks geometry without sending; page/wheel routing preserves local scrollback, alternate-screen
  fallthrough and mouse tracking. Selection survives release and switches, and a resize that moves no row; it is
  cells, so fewer rows, and another width of a view scrolled back (its history is wrapped again), drop it
  (`agent_pane::owner_tests::a_selection_never_copies_text_a_resize_moved_under_it`).
  With no selection the copy chord sends the program nothing and the status line says so (`input/CLAUDE.md`).
  A pane that gets fewer rows keeps its newest lines (the capsule contract's guarantee 6;
  `agent_pane::owner_tests::a_text_size_change_keeps_the_newest_lines_painted`, and for the Terminal drawer
  `drawer::terminal::drawer::tests::a_shorter_drawer_keeps_the_newest_lines`).
- Pane draw preserves presence/read-mark, pane pump, drawer pump, immutable screen borrow, draw, geometry/resize and
  painted-claim ordering. Only post-present completion can consume a live attached checkpoint's receipt; held pixels,
  empty area, stale requests and missing origins cannot report success. The existing `agent_pane/presentation_tests.rs`
  cases remain; `agent_pane/owner_tests.rs` characterizes the owner guarantees, including exact host-local eviction
  victims at an intermediate bound and ordering between attach logs and client clocks. The portable
  `input::mouse::tests::a_wheel_step_reports_presence_before_fractional_routing` drives the production wheel
  dispatcher through a narrow context port, including sub-row early returns. The native State fixture
  `a_wheel_step_reports_presence` replaces the wheel presence scan, including fractional steps and zero-area pointer
  mapping controls, alongside the previous nine fixtures. Native execution still requires hosted evidence.
- Text over 512 KiB, or binary, is summarized, never shaped: `PREVIEW_TEXT_CAP` in preview/pane.rs.
- The window draws text from outside it (a daemon's reply, a REPL's output, an agent's words, a file's name, a
  paste) in a cell run, a strip name or the Monitor's chart only through `cell_lines`, one row per line, or
  `cell_row`, its lines joined by ` ⏎ ` where only one row exists (chrome/status.rs), so none of them holds a colour
  code, a control character or a line or paragraph separator: ratatui drops a `\n` inside a span, the glyph layer
  draws a `\r` or a `\t` as a line break or a tab stop, cosmic-text panics on a second bidi paragraph in one line,
  and usvg rejects a whole chart for one (and for U+FFFE or U+FFFF, which the chart draws as U+FFFD). The preview's
  shaper gets the same line ends (`normalize_newlines`, preview/markdown/buffer.rs). Tests
  `untrusted_lines_stay_apart_in_the_chrome` (chrome/view.rs), `strip_names_keep_their_lines_apart` and
  `a_strip_name_is_one_bidi_paragraph` (chrome/strip/items_tests.rs),
  `a_paragraph_separator_starts_a_line_and_the_shaper_survives_it` (preview/markdown/tests.rs) and
  `a_control_character_in_a_name_leaves_the_chart_drawable` (drawer/monitor.rs).
- Text enters a cosmic-text buffer only through `set_buffer_text`, `set_buffer_rich_text` and `replace_buffer_lines`
  (render/text.rs), which make every bidi paragraph separator but `\n` and `\r` (U+001C, U+001D, U+001E, U+0085,
  U+2029) a space: cosmic-text ends a buffer line only at `\r` and `\n` and panics on a line holding two paragraphs of
  different directions. `replace_buffer_lines`, the edit buffer's in-place door, makes one line of each text it is
  given, so it makes a `\r` or `\n` a space too. `rust/clippy.toml`'s text-into-the-shaper group refuses every other
  way in. Tests `the_shaper_gets_one_bidi_paragraph_per_line`, `a_replaced_line_is_one_bidi_paragraph` (render/text.rs), `a_plain_preview_is_one_bidi_paragraph_per_line` and
  `a_table_cell_is_one_bidi_paragraph_per_line` (preview/markdown/tests.rs). An SVG's text reaches usvg under the same
  rule, each separator written as itself or as a character reference (`one_paragraph_svg`, preview/image/svg.rs), since
  usvg draws only a text chunk's first paragraph: `svg_tree` is usvg's one way in (an `.svgz` unpacked first), and the
  same clippy group refuses usvg's `Tree::from_data`, `from_str` and `from_xmltree` elsewhere; tests
  `svg_text_after_a_paragraph_separator_is_drawn`, `svgz_text_after_a_paragraph_separator_is_drawn`.
- An SVG's `<image>` is drawn only from embedded `data:` data (`embedded_images_only`, preview/image/svg.rs); a path or
  URL reads nothing. Limit: an SVG that links a raster by path now draws without it and says nothing. Tests
  `an_image_href_naming_a_local_file_draws_nothing`,
  `an_href_naming_a_fifo_draws_nothing_through_every_element_and_spelling`, `an_embedded_png_image_still_draws`.
- The drawing child, `sot --draw-svg <heap bytes> <cpu seconds> --version` (preview/image/svg_child.rs, whose numbers
  are preview/image/svg_wire.rs): the window's own binary, so that SVG whose bytes the window received can crash, exhaust
  or spin only a process the window can lose. Its callers are the markdown figure and the SVG file preview, through the worker (the bullets below). The first statement of `window_entry` (main.rs, which both `main`s call) dispatches on the first argument
  and never reads the last, so a binary without the mode prints its version and exits 0. The child bounds itself before
  it reads a byte (`bound_self`, in this order, platform's guarantee 18): no descriptor above stderr (Unix), stdout taken
  for the replies (`take_stdout`), crashes as exits, `end_with_parent` (Linux), `limit_cpu` (Unix), the heap armed (`HEAP`, main.rs's `#[global_allocator]`, a
  `HeapCap` that costs a load and a compare per allocation while disarmed, which is every other mode). Request on
  stdin: `SVG1`, a u32 job count, then per job an ask, a u64 length and that many bytes of SVG (the ask is `S` and `w` and
  `h` as u32, draw onto exactly that, or `F` and a pane's `w` and `h` and a texture limit `cap` as u32, draw to fill
  the pane, the size being the child's to work out from the file's own: aspect kept, no side past `cap`, at most
  `MAX_RASTER_PIXELS`, 16 Mpx, in all); the SVG bytes' sum is at most `PREVIEW_BINARY_CAP` (the headers are not counted) and each job's bytes are
  allocated at their declared length, so the cap sees an input before it is read. Reply on stdout: `SVG1`, then per job
  in order `R`, `w` and `h` as u32 and `4 * w * h` premultiplied RGBA bytes (a zero side is drawn as one), or `E`, a u16
  length and at most 1 KiB of the error's first line, cut at a character boundary; an SVG that does not parse is that
  job's `E` and the next job still draws. Each reply is written when whole, so a later job that ends the child costs
  only itself. The error text holds the file's own bytes (a parser message names an unknown entity) and is untrusted
  where it is shown. The replies are written only to the private copy of stdout that `take_stdout` returned, and
  descriptor 1 leads to the null device, so a library's print (usvg prints a fixed warning line for some color-font
  text, usvg-0.44.0 text/colr.rs:185 and :285) is lost and cannot arrive between two replies; stderr is the window's to
  close. Only a descriptor or handle copied before `take_stdout` could still reach the replies, and `bound_self` calls it second, before anything else runs (platform's guarantee 18). Jobs draw on one thread of 32 MiB
  (`SVG_STACK`, the same on every system; Windows gives a main thread 1 MiB); a panic there ends the child with 73 at
  once. The child exits 0, or: 71 at its heap cap, 72 at its CPU bound (Unix), 73 in a crash (on Unix an abort, Rust's
  stack-overflow report or a panic on the draw thread; on Windows only a panic on the draw thread), 74 when its
  arguments, its request or its bounds cannot be had (no reply is written), when the draw thread cannot start (none
  either), or when a reply cannot be written (the replies before it are whole). On Windows an abort or a stack overflow
  ends with the OS's own crash status, and there is no CPU bound: the parent's wall clock is the only time bound.
  Limits: a crash by `SIGSEGV` outside a stack overflow, `SIGBUS` or `SIGILL` ends by signal, and with a core limit
  above zero and a plain core pattern can leave a core holding the file's bytes in the window's working folder; the heap cap counts requested
  bytes, so memory the file can reach without the allocator (fonts and the stack are fixed mappings) is not counted;
  nothing is enforced on what the child may open beyond what the code does (an `<image>` reads nothing, the child
  starts no process).
  Tests (`rust/frontend/tests/svg_child.rs`, each spawning the built binary under a cleared environment, stderr
  null, a scratch folder as working folder and `HOME`, and on Unix a core limit): `a_plain_svg_comes_back_as_its_pixels`,
  `every_job_of_a_request_is_drawn_in_order_and_an_error_does_not_end_the_child`,
  `replies_before_a_crash_arrive_whole`, `an_error_text_is_cut_at_a_kilobyte`,
  `a_request_that_is_no_request_is_refused_with_its_code`, `an_input_past_the_heap_ends_with_its_code`,
  `a_draw_past_its_heap_ends_with_its_code`, `an_entity_expansion_past_its_heap_ends_with_its_code`,
  `a_reference_cycle_across_two_kinds_ends_the_child_and_not_the_caller`, `a_child_past_its_cpu_bound_ends_itself`
  (Unix), `a_library_print_never_reaches_the_reply_stream` (debug builds: a hook prints between replies, as usvg does), `a_panic_on_the_draw_thread_is_the_crash_code` (debug builds, where a file that panics in resvg's debug
  assertions exists), and in svg_child_tests.rs `an_error_is_its_first_line` and
  `an_error_is_cut_at_its_limit_and_never_inside_a_character`. Seen once on a Windows 11 computer (2026-11-12, this
  test binary on a debug build, each crash test alone and then the whole binary): the reference cycle's stack overflow
  ended the child with the OS's crash status in 0.15 to 1.3 s, and the three crash tests showed no error window
  (screenshots and the window list), started no error-reporting process (a 100 ms watch), and left no new crash dump,
  error report or Application-log event; that computer's error reporting was at its defaults (platform's guarantee 18).
- The runner (preview/image/svg_run.rs, a leaf on std and platform that the test target includes; its caller is the
  worker, through `draw_in_own_child`): `draw_in_child(command, jobs, bounds, stop)` starts the drawing child and
  returns one `Outcome` per job, in order: `Drawn` (w, h, RGBA); `Ended` with the words of a child that hit a bound or
  crashed (`took past`, `needed more than`, `the drawing ended`); `Refused` with any other words a person reads (the
  drawing's own first line of error, a bad reply, `not a drawing program`, `cannot start the drawing`); or `Stale`, the
  jobs a `Stop` cut short. A `Stop` (the worker's off switch for one draw) wakes the runner's wait at once, and a stop
  that comes before the wait begins is met when it does; the child is killed and reaped, and every job it had not
  answered is `Stale`.
  - Start (`start`): a cleared environment that holds only what the font code reads (`child_env`: `HOME`,
    `FONTCONFIG_FILE` and the `XDG_` config, data and cache folders on Unix; `SYSTEMROOT` and `USERPROFILE` on Windows,
    in any case), stderr null, stdin and stdout piped, around `fork_guard` (macOS's birth lock) and with no `pre_exec`,
    so std keeps `posix_spawn` and the start's cost does not grow with the window's memory. On Windows the child gets
    `CREATE_NO_WINDOW` (`sot.exe` is a console program) and is assigned to a kill-on-close `AnonymousJob` before `start`
    returns, so before any input byte; an assignment that fails is an error. `Started` kills and reaps its child when dropped,
    so no return or unwind (a panic, a thread the OS refuses) leaves one running. The program is the
    window's own binary (`own_program`: `/proc/self/exe` on Linux, so a computer with no `/proc` cannot start it and
    every draw is `cannot start the drawing`; elsewhere `current_exe`), its arguments `Bounds::args`. `SVG_BOUNDS`: a
    wall of 10 s (about twice the dearest lawful drawing measured, 4.7 s), a heap of 2 GiB (twice the allocator's
    high-water mark of the dearest of three drawings measured at 16 Mpx, 0.58 GB, rounded up to a power of two) and a CPU
    bound of 11 s, the bound of a child whose window died mid-draw on macOS.
  - Finish (`finish`): the request is written on one thread and the replies read on another (a binary without the mode
    never reads its input, and must still be read from), while the caller waits on a channel to the wall. Each reply is
    checked as it arrives: the first four bytes are `SVG1` (else `not a drawing program`, at once, whatever the input's
    size), a picture's size is what its ask allows (`Ask::accepts`: a stretch's own size, a zero side counting as one as the child draws it; a fit's within `cap` and the pixel budget) before its body is read,
    and the body is read as it comes, so a size the child only claims allocates nothing; an error text is at most 1 KiB
    of UTF-8; after the last reply the stream must end. A reply that breaks its form refuses every job with `the drawing's
    reply was not what was asked`. The child is always killed and reaped when `finish` returns, the reap being the one
    unbounded wait (an uninterruptible sleep), as in containment's guarantee 4. Jobs a child did not answer get the words
    of its end: `took past 10 s` at the wall, and also for a child that closed its stdout and lived, which the runner then
    kills (told by its status: SIGKILL, or code 1 on Windows, where the child's own codes are 71 to 74); `needed more than
    2048 MiB` at exit 71 (the exit status wins over a pipe error, so a child that ends at its heap while its input is
    being written says so), else `the drawing ended (<exit status>)`. Replies already read stay: a hostile job spoils only
    the jobs after it in its request. The two threads are not joined: each ends when its pipe reports the child's end,
    which is at once unless another process holds a pipe end (a start elsewhere in the window that inherits it); then
    the reader waits for that process, `finish` still returns at the wall, and the thread lingers until that process
    lets go.
  - Limits: the child starts no process, and the start's `#[allow(clippy::disallowed_methods)]` says why it stands
    (containment's guarantee 9); on Windows the child runs for a moment outside its job, before it is assigned and given
    any input; an error text a child sends holds the file's own bytes and is untrusted where shown.
  - Tests (`rust/frontend/tests/svg_child.rs`; stand-ins are `/bin/sh` with `/usr/bin/printf` and `/bin/sleep`, Unix):
    `the_runner_returns_each_job_as_its_pixels_or_its_error`, `a_program_that_cannot_be_started_is_refused_in_words`,
    `a_draw_past_its_wall_bound_is_killed_and_refused` (the pid is gone after), `a_heap_end_during_the_input_write_says_heap`,
    `the_childs_environment_is_the_font_list`, `a_binary_without_the_mode_is_refused_at_once` (a 1 MiB input),
    `bytes_after_the_last_reply_are_refused`, `a_reply_past_its_ask_is_refused`, `a_reply_that_breaks_its_form_is_refused`
    (an error text past 1 KiB, one not UTF-8, an unknown tag), `a_child_the_runner_has_to_kill_is_refused_in_the_walls_words`,
    `a_dropped_start_ends_its_child`, `the_runners_own_kill_is_known_by_its_status`, `a_child_reads_no_descriptor_of_the_window`
    (Linux: the real child, drawing, holds no descriptor the window left open, has the null device for stderr and only the
    font variables, plus the few its shell adds, in its environment) and
    `a_started_child_is_in_its_job_before_it_is_given_any_input` (Windows) and
    `a_stopped_draw_is_killed_at_once_and_stale` (a stop during the wait and one before it) and
    `a_child_that_ends_early_refuses_the_rest_of_its_batch_in_its_words`.
- The preview source's generation (`InstalledPreviewSource::generation`, preview/source.rs) says which source the pane
  shows, for the drawing worker: a process-wide counter, so a number is never reused. An install, a snapshot's restore
  (`renewed`) and an emptied source (`Default`) each take a fresh one; a repaint of the same source, a reflow or a
  text-scale change, keeps it. Tests, in source.rs: `a_new_source_is_a_new_generation_and_the_same_source_is_not`,
  `a_restored_or_emptied_source_never_reuses_a_generation`.
- The drawing worker (preview/image/svg_draws.rs): `SvgDraws`, owned by `State`, is the one owner of the preview's SVG
  draws; the markdown figures, the SVG file preview and the math snippets are its submitters, and the Widgets drawer has a second one for its pictures, so no SVG whose bytes the
  window received is drawn in its own process. One worker thread, started at the first submit, draws one batch at a
  time: a job from `submit` is a batch of one, and the jobs from `submit_batch` (math) join every other waiting one of
  their kind in one draw, so one child (a child's start costs about 74 ms on Windows). A batch is queued whole or
  refused whole (`too many pictures waiting`). The window's
  thread and the worker share one lock over the queue, the bytes waiting and the running draw's `Stop`, never held
  across a draw or the wake, so the window's thread never waits on the worker.
  Rules:
  - A job carries the generation of the preview pane's source (above). `frame_upkeep` tells the worker the current
    generation after `drain_events`, and `submit` first advances to its own job's (a submitter has just read the pane's,
    so a newer one than the frame's last is current), so a job is never stale for being early. A job of an older
    generation is `Stale` at once.
  - The queue holds the current generation alone: `advance` hands every waiting job of an older one back as `Stale` at
    once and stops the running draw (`Stop`), so a worker slow to return holds none of the old queue's memory, and a
    hostile file's pictures neither wait nor count against the next file's bound. A job is never given to the draw
    after its generation went stale. An outcome of a generation that is no longer current when `drain` reads it is
    `Stale`, whatever its draw said (`drain` holds the pane's generation). An outcome belongs to the generation it
    carries: the owner submits a stale key again under the new generation, and ignores an outcome that is not its
    key's pending generation, since a departed generation's `Stale` can arrive after the new generation submitted the
    same key.
  - One draw at a time (the worker's own thread draws); the queue holds at most `QUEUED_BYTES` (`PREVIEW_BINARY_CAP`)
    of the current generation's input from its submit to its start, and a submit past it is `too many pictures
    waiting`.
  - After `SVG_STRIKES` (2) draws of one generation end `Ended` (a bound or a crash; the drawing's own parse error
    is not a strike), its later jobs are `an earlier picture in this file was refused`, without a child; a new
    generation starts clean. A strike is one child's end, not one job's: a batch whose child ended early (the
    jobs it had not answered come back `Ended` in its end's words) is one strike.
  - Outcomes go on a channel that `State` drains at the top of each frame (`SvgDraws::drain`, read in `frame_upkeep`
    through `svg_preview::settle_frame`, which hands each outcome to its owner by key: the preview, a math snippet or a figure); each the worker sends is followed by one
    `MainWake::wake` (the stale ones `advance` and
    `submit` hand back are read by the window's own thread and wake nothing). A draw that panics gives no outcomes, and each
    of its jobs is refused in `cannot start the drawing` words; a worker thread the OS refuses makes `submit` itself
    answer `cannot start the drawing`, with nothing queued and no outcome to follow. Dropping
    `SvgDraws` stops the running draw and ends the worker without joining it. A child left running when the window
    exits ends with the worker thread that started it on Linux (`end_with_parent`), at its CPU bound on macOS and with
    the job's last handle on Windows. Limit: the reap after a kill is the runner's one unbounded wait, and while the
    worker waits in it no later job is drawn.
  - Tests (preview/image/svg_draws_tests.rs, a stand-in draw held until released or stopped, no child):
    `a_new_generation_starts_after_at_most_the_stale_run_is_killed`, `a_stale_job_is_skipped_before_it_starts`,
    `one_draw_runs_at_a_time`, `a_submit_past_the_queued_bytes_is_refused`,
    `a_stale_generations_queue_does_not_refuse_the_current_one`, `after_two_strikes_a_generation_draws_no_more`,
    `only_a_bounds_end_is_a_strike`, `an_outcome_reaches_the_drain_and_wakes_once`,
    `the_window_never_waits_behind_a_slow_wake`,
    `a_job_of_a_newer_generation_than_the_frames_is_drawn_and_an_older_one_is_stale`,
    `the_first_submit_before_any_advance_is_drawn`, `a_draw_that_outlives_its_generation_is_stale_whatever_it_says`,
    `dropping_the_draws_stops_the_draw_and_ends_the_worker`,
    `the_waiting_jobs_of_a_generation_that_batch_are_drawn_by_one_draw`,
    `a_batch_that_ends_early_refuses_the_rest_in_its_words_and_strikes_once`, `a_batch_past_the_queued_bytes_is_refused_whole`
    and `a_draw_that_panics_refuses_its_jobs_and_the_worker_goes_on`.
- Harness instances (`ephemeral`: `--ephemeral`, any `--capture`) write no shared file and arm no watcher:
  `persist_resume_state` (persist/mod.rs), `maybe_write_fe_state` and the command watcher (control/file_channel.rs),
  `resumed` (app/handler.rs); a relaunch command is refused for them (control/dispatch.rs).
- A presentation receipt requires the current live attached client's checkpoint, a nonempty painted pane and a known request origin, and is emitted once only after frame presentation.
- Showing a result never steals the view: `route_fe_command` (control/command.rs) honours force-show only for a
  command addressed to this frontend, and a broadcast `relaunch` is refused.
- A path an agent sends (a preview or a reveal from the daemon's relay or the command file, a `sot_ui` envelope) is
  taken in the spelling the Files tree lists and the watcher reports (`nav::files::node_path`): empty and `.` names
  dropped, each `..` folded into the name before it (text only, no symlink followed: docs/defects.md: PATH-FOLD-LEXICAL),
  and a rooted path or one that leaves the workspace is no command (the command file's and an envelope's is dropped with
  a log line; the relay's is named on the status line). The daemon
  refuses a node id holding `..`, and the fired target, the cursor and `preview.changed` compare ids as text, so a
  path in another spelling would be refused or never refreshed (docs/defects.md: PREVIEW-PDF-STALE). Test:
  `control::command::tests::an_agents_path_is_taken_in_the_trees_spelling`.
- A preview the daemon refuses leaves the pane on what it showed; while the refused node is the fired target the pane's
  title ends `REFUSED, view not updated` (`preview_requests.refuse`). The mark parks in the row's snapshot with the older
  bytes and returns with them; a reply that installs, a new request or a first visit clears it. A reply for a newer
  generation than a badged result's attempt satisfies the attempt (`preview_installed`). Tests:
  `preview::requests::tests::a_refused_preview_of_the_fired_node_is_marked_until_something_replaces_it`, the native
  fixtures `passing_a_result_row_keeps_its_badge` and `a_refetch_failure_is_said_by_whose_request_it_answers` (a watcher's
  or a reconnect's failed re-fetch marks the title, which stays after the box fades), `session::result_ledger::tests::a_newer_reply_for_the_attempts_node_satisfies_it`.
- Help is one chord: `help.toggle` = `Primary+?` and `drawer.help` = `F1` (input/keybindings.rs). There is no bare `?`
  binding and no "press ?" wording in hints; a bare-text chord never fires where the pane consumes typed text
  (`Chord::is_bare_text`). A `keybindings.toml` entry replaces that action's default chords. If Ctrl+? fails on a
  layout, fix the chord normalization, never add a bare-key fallback.
- A default binding that acts outside the window's own view (a run, an upload, a download, a browser, the clipboard, the
  agent's input, ending a session) is a `Primary` chord in the panes that take no text, so fast typing there runs none
  of them: `files.run_fresh` `Primary+r`, `files.run_current` `Primary+Shift+r`, `files.download` `Primary+Shift+d`
  (`Primary+d` deletes), `files.upload` `Primary+u`, `file.open` `Primary+o`, `file.execute` `Primary+Shift+g` (not `Primary+Shift+e`, one Shift from the edit key),
  `file.docs` `Primary+Shift+w`, `files.copy_path` `Primary+c` (its bare `c` is gone), `session.destroy`
  `Primary+Shift+x`, `preview.capture` `Primary+Shift+a` (`Primary+c` is the region copy, `Primary+Shift+c` the
  selection copy) and `preview.copy_code` `Primary+y`. Bindings that change only the window's view keep bare keys, and
  so do the confirmation prompts.
  `keybindings_tests.rs` pins the table.
  A test also pins that no two actions with one default chord are allowed in one context.
- `[display] fullscreen_vsync_pin` defaults false and is a per-box choice (persist/settings.rs; applied in
  `about_to_wait`, app/handler.rs, and announced in input/global_keys.rs). Never add an always-redraw path that ignores it.

## Connections
Each connection is one row of docs/integration.md, owned by its provider. Provides: `fe.command.send`, `fe.command`, `page_reply` (the reply bar),
`agents/sot-fe/sot-fe-request.sh`, `sot_ui`, `agent.message`, `agents/sot-fe/sot-nav.sh`, `sot_oneshot_request`.
Uses: `DaemonLaneEndpoint`, `fe.lease`, `fe.leaving`, `fe.notice_seen`, `rust/frontend/src/lease.rs`,
`workspace.create`, `workspace.destroy`, `workspace.list`, `workspace.reauth`, `pty.input`, `pty.screen`, `page.reply`,
`workspace.changed`, `FeAttachClient`, `rust/backend/src/rows/run/headless.rs`,
`rust/frontend/src/ui/agent_pane/attach.rs`, `sot_state_dir`, `sot_config_dir`, `host_name`,
`work_state::poll`, `tree.root`, `tree.children`, `directory.list`, `nav.toggle_hidden`, `preview.get`,
`preview.set_scale`, `image.crop`, `concept.read`, `concept.write`, `concept.list`, `file.read`, `file.write`,
`file.delete`, `file.download`, `file.upload`, `dir.create`, `preview.changed`, `repl.eval`, `repl.run_file`,
`repl.interrupt`, `repl.execute`, `kernel.request`, `math.render`, `pluto.open`, `monitor.subscribe`,
`monitor.unsubscribe`, `monitor.history`, `repl.frame`, `monitor.tick`, `video.open`, `docs.open`, `quarto.open`,
`proxy.connect`, `ensure_proxy_for_url`, `pipe_one`, `loopback_port_from_url`, `rust/protocol/src/page_url.rs`,
`OutgoingReq`, `IncomingEvt`, `HostTable`, `lane_dial`, `LinkHandle`, `ResolvedDial`, `--socket`, `--dial`, `--relaunched`,
`relaunch.request`, `spawn_watcher`, `rust/frontend/src/relaunch.rs`, sot_protocol::annotation::split_frontmatter, sot_protocol::annotation::synced_against, sot_protocol::physical_scale::PhysicalScale, sot_protocol::physical_scale::parse_physical_scale, sot_protocol::video_path::video_mime, lease_notice, handle_fe_command_send relay diagnostics.

## Projects mode
`Mode::Projects` (`nav/tree_store.rs`) is the navigation pane's fifth mode: the shared workspace's projects as a tree, then a
`Sandbox`. It is keyed `TreeScope::Global` as Sessions and Hosts are, so the tree store keeps its cursor and what is open
across a mode switch and a workspace switch; a window restart keeps the mode only (`initial_mode` takes `"projects"`, as
`--start-mode projects` and `fe.command mode projects` do), as it keeps no other mode's cursor, and the tree opens at its root. Its
owner is `nav/projects.rs` (`ProjectsView`, private fields, no `impl State`): it holds the hub's last answer
(`Awaiting`, a tree, `Unsupported`, `NotJoined(words)`, `Refused(words)`) and makes every row from it; `nav/projects_tree.rs` is
the glue (the ask, the install, expanding a row, the keys), and `nav/projects_keys.rs` the two keys that reach a daemon. Rules, each
with its test:
- Entering the mode (`p` or `fe.command mode projects`; one function, `start_projects`) asks every connected computer for its session list as
  entering Sessions does, makes the rows from what is held and sends the hub one `shared.projects` carrying the revision held
  (none while the held answer is not a tree). The read goes to `State::hub_host` (`connections.rs`), the one answer to which computer is
  the hub, which the home page's ask also uses: the declared hub, and only it; with none declared, the window's default computer;
  a declared hub this window does not dial is asked nothing and the root row says `the hub <name> is not connected from this
  window`. Only the hub's reply is read; a computer's connection coming up asks again when it is the hub, since a read a
  connection's end left unanswered gives no event. An `unchanged` reply keeps the tree and replaces the held suggestions
  (below). Tests:
  `the_root_row_says_why_the_hub_gave_no_tree_and_unchanged_keeps_the_rows` (native State fixture), and
  `an_unchanged_answer_keeps_the_rows_and_the_revision`.
- The rows, in order: the root `Projects` with its status word; the answer's `top` in the answer's order; `Others`
  holding the answer's `others` (absent when there are none); the `Sandbox`. The group is named `Others`, not for projects: it
  holds every node the person sees that is at no top level, of any type, and the overview page's own group of them is headed
  `Other projects you can see` for the same set, so the window does not use that word for rows that may be papers or
  instruments. A node's row opens onto its group rows, in this order: `Goals and tasks (n)` (below; none from a hub that says nothing
  of goals), `Subprojects (n)`, which opens onto the answer's `parts` in
  its order, and `Chats (n) · only you`, which opens onto the project's sessions (below), then the four groups of its places (below), `n` being the number of rows the group holds;
  a group with nothing in it is drawn with 0 and does not open. So every node's row opens, whatever it holds: its open state is the
  person's to set and the overview page is told it (the `&open` of the fragment below). A node of another type
  than project carries its type word. A node that is part of two is listed under each, each row with its own identity: a
  row's id is its path from the top (`projects:t/<id>/<id>`, `projects:o/...` under `Others`, each id escaped for `/`,
  `#` and `%`), so a node open in two places keeps two cursors apart, and rows are made only for what the person has opened, so a cycle
  in the answer is never followed beyond the keys that opened it. An id the answer does not hold has no row and is not counted;
  one listed twice has one. An answer with an empty `top` and nothing chosen, whose `others` holds the projects,
  is the root, `Others` and the Sandbox. Tests:
  `a_projects_mode_lists_the_persons_top_level_then_other_projects_then_every_session_in_the_sandbox` (the done test),
  `the_rows_follow_the_answers_order_and_a_paper_carries_its_type` (every node row has children),
  `an_open_node_shows_subprojects_then_chats_each_with_its_count_and_an_empty_one_does_not_open`,
  `a_node_with_no_parts_opens_onto_two_empty_groups_and_its_fragment_says_open`,
  `an_open_node_lists_its_parts_under_one_group_and_a_node_part_of_two_is_listed_under_each`,
  `a_cycle_has_rows_only_as_far_as_it_is_open`, `an_id_the_answer_does_not_hold_has_no_row_and_a_repeated_one_is_listed_once`,
  `an_ids_separators_are_escaped_in_its_rows_identity`, `an_answer_with_no_top_level_has_the_root_other_projects_and_the_sandbox`,
  and `a_cycle_is_opened_by_key_presses_and_no_further_by_itself` (the cycle opened three levels deep by Right, and left alone by a
  computer's list and by the hub's answer repeated).
- The tree a person looks at follows the hub without their doing anything. The hub's daemon tells the window that what it answers may
  have changed (`shared.changed`, wire's guarantee 19: the link to the workspace's server went down or came up, a read brought
  records, a workspace was joined or stopped), and while the mode shows the window reads the tree again (`read_projects_of`, which a
  hub's reconnect uses too); so the root row's words, the top level and every row are the hub's present answer, with the cursor and
  the open rows kept by their identity as at every rebuild. The tree is read then, on entry to the mode, on a hub reconnect while the mode shows, when the keys
  leave the overview, after a page's select the window applied (rule 8 below), and when the hub answers an open that the place is no longer listed or that
  its address changed (Places, below), and at no other time, so never at a pace.
  At most one read is out: what asks for the tree while one is out is answered by one more, sent at the reply
  (`ProjectsView::wants_read`, `read_over`), and none is sent while the hub's connection is down, since its return reads. Another
  computer's telling, and one while another mode shows, read nothing: an entry reads. The overview's page is not told: it reads
  through its own verbs. Tests (native State fixtures): `the_tree_follows_what_the_hub_tells_with_no_key_pressed`,
  `one_read_of_the_tree_is_out_at_a_time`. Limits: a daemon that predates the event tells nothing, so there the tree is as old
  as the last of the other reads; a row whose place in the tree changed with the answer has another identity, so a cursor on it is
  where a rebuild puts a cursor whose row is gone.
- The status word on the root row says, in plain words, what the hub said: `reading the hub` until the first answer (the Sandbox
  is already there); the workspace's name (the answer's `workspace_name`, never its id: with no name the root row says only
  `Projects`), with `the hub's link to the server is down; this may be out of date` when the answer says its link is down; `the hub's daemon is older than this mode` for the unsupported answer; the daemon's own words,
  on one line, when no workspace is joined or the server refused (the tree then holds only the Sandbox); the hub-not-dialed
  words above. The rows also take the state of the hub's own connection (`projects::Hub`, from `State::hub_host` and
  `hosts.host_connected`; every connection event rebuilds the rows): with a hub the window dials and its connection down,
  the root row says `the hub <name> is not connected` over any answer that is not a tree, and over a held tree says
  `the hub <name> is not connected; this tree may be out of date` after the workspace's name, keeping the tree as last read
  (the link-down words are then the connection's); the connection coming up asks again at once (the
  read above), so the note is gone once it is up, and the answer that follows replaces the tree or says it is unchanged. Tests: `the_root_row_says_what_the_hub_said_and_with_no_tree_only_the_sandbox_is_beneath_it`,
  `the_hubs_connection_down_keeps_a_held_tree_and_says_so_and_its_return_reads_again` (native State fixture, the connection
  events through the window's queue), the native fixture above (its fixtures carry a real-looking id beside a name, so a row that drew the id fails), and
  `a_long_projects_row_ends_at_the_panes_edge_with_the_mark` (`chrome/view_tests.rs`: the mode's own rows with a long workspace
  name, status sentence, project name and part name, painted at five pane widths, each ending at the pane's edge with the cut mark
  as every nav row does).
- No key of the navigation pane does nothing in silence here. One that Files mode has and this one has not (`help::is_a_files_key`)
  says so and which key goes there (`State::projects_key_of_another_mode`), the key that ends a session says what it takes on a row that is neither a session nor an ended chat, and one that writes a
  file (`files.delete`, `files.upload`) is refused on a place's row and beneath it in the words the hub refuses such a write with,
  `a place is read-only here; this is really <path>` (files' `place_read_only`), the path known once the place is open (`Places::really`:
  the folder the hub said it opened, the place's own path in it, the way beneath). Nothing is sent. Right and Enter say so where nothing
  opens under the row, where a folder's listing is awaited and where a place's open is out; Right on a session or an ended chat names Enter, and
  `mode.projects` says the mode shows. A move that has no further row to go to (an arrow at the tree's first or last row, Left on the closed
  root, Shift+Left and Shift+Right at the first or last project) leaves the cursor and says nothing. Test: `every_key_of_the_navigation_pane_answers_on_every_kind_of_row`
  (native State fixture: every such key on every kind of row).
- Where the pane is too narrow for the cursor's row, the row is read whole at the pane's foot, where it wraps, in the plain cursor row's
  yellow (`State::projects_cursor_row`, `ChromeView::cursor_row`). A row of this mode can say what a person must do, and the overview stands
  where another mode draws a long row out over the preview. One rule for every row, whatever it is of: the root row (the command that
  joins a workspace, the hub or the link that is down), a project, a group, a place and what is beneath it, the row that says what a
  long listing left out, a computer and a session. Its place is three rows (`FOOT_ROWS`; at most half of those under the status), kept
  in this mode whether it is used or not, so the tree has as many rows and scrolls alike at every row. Three rows of 36 cells hold a name or an address and most
  titles (the hub cuts a title at 100 characters); a longer text takes further rows from the tree's end, which move
  nothing. An open question has the place instead of the row. Tests: `a_cut_row_of_the_mode_is_read_whole_at_the_foot_and_the_frame_says_what_it_drew`
  (`chrome/view_tests.rs`) and `the_cursors_row_is_read_whole_whatever_it_is_of_and_a_cut_listings_last_row_previews_nothing` (native State fixture).
- A computer that does not answer takes nothing away. The mode lists each computer's sessions and ended chats as that computer last told
  them (`State::projects_computers`), as the Sessions list does, so through a restart of a daemon the rows, what is open and the cursor stay,
  and its next list replaces them; where the Sandbox has a row for it, that says `[unreachable]`. What is asked of a computer for a row in this mode alone, to open an ended chat again, to
  delete one and to take or place a session, is not sent while it is away, since it would do it whenever it came back: the line says
  `<computer> is not connected` (`is_away`; asked again at a delete's yes and at a place's drop). Limits: a row under `Chats` does not say that its computer is away, only
  the Sandbox and, for the hub, the root row do; a computer not heard from since the window started has no row; and the end of a running session is sent as from
  Sessions mode, so it is made when its computer is back. Test (native State fixture, `nav/chats_native_fixture_tests.rs`):
  `a_computer_that_does_not_answer_keeps_its_rows_and_the_cursor`.
- A project's sessions. One pure function decides where each session of each computer is listed (`projects::place_of`,
  from the project its daemon keeps, `WorkspaceInfo.project`, and the held tree): a session whose project names the answer's
  workspace (by its id) and a node the answer holds is under that node's `Chats`, at every row of the node; every other session
  is in the Sandbox, marked `project not seen` when it has a project and a tree is held. While no tree is held (the hub has not
  answered, joins nothing, is older, refused or is not dialed) no session is so marked, since the root row says why nothing is
  listed. `Chats` lists first the sessions marked as this project's chat (`WorkspaceInfo.project_chat`), the hub's before any other
  computer's, then the others in the computers' display order and each computer's own order, and last the project's ended chats
  (below). A row under `Chats` has an id of its
  own, the group's followed by its computer and, for a project's chat, its folder (`project_root`), for any other session its workspace id, each escaped as a node's id is, so a node listed in two places
  keeps two cursors apart; its payload is the Sessions tree's builder's, and Enter on it is Enter on a session. The words the mode
  adds to a session's row follow its name and come before the builder's glance, joined by ` · `, so a narrow pane shows them and
  the count of new posts still finds the name where the label starts (`session_name_end`), in this order: `chat` on a project's chat;
  under `Chats`, the computer's name (`host_label`) on every row of a group that holds sessions of more than one; in the Sandbox
  `suggested <name>`, or `project not seen`. A suggestion is one pair of the hub's answer (`suggested`), shown only on the hub's own
  session with no project and for a node the tree lists, by the node's name (its id when it has none). An `unchanged` answer
  brings its own suggestions, which replace those held, and the rows are made again when they changed. A suggestion places nothing.
  Limit: a suggestion is what the hub said at its last read, so a session made, or taken out of its project, since then shows none
  until the next one. Tests (`projects_tests.rs`):
  `a_session_is_listed_under_its_project_and_one_whose_project_is_not_seen_is_in_the_sandbox`,
  `a_projects_chats_lists_its_chat_first_then_its_placed_sessions_each_row_with_its_own_id`,
  `the_modes_words_follow_a_sessions_name_and_the_post_count_still_finds_it`,
  `a_suggestion_shows_on_its_sandbox_session_and_an_unchanged_answer_brings_new_ones` and
  `a_suggestion_for_a_placed_session_another_computers_session_or_an_unlisted_node_is_not_shown`.
- A project's ended chats. A chat that no session runs in stays, with its folder, on the computer it was made on, and each list
  reply tells a computer's (`IncomingEvt::EndedChats`, just before its `Workspaces`). The mode's owner holds them for each computer,
  replaced whole by each telling (`ProjectsView::told_ended`), which makes no rows: the `Workspaces` after it makes them once
  from both. They are drawn only under a node the held tree lists, and in no other list: not the
  strip, not Sessions mode, not the Sandbox, not a session key's round, not what the window declares to another daemon; a computer
  that has ended chats and no session has no row in the Sandbox and does not make it group by computer. Under `Chats` they come after the
  sessions, those of every computer together, the last used first, and count among the group's rows. A row (kind `chat_ended`) says its
  folder's name, `ended <day>`, the day it was last used in the person's own time (`Dec 21`, with the year when it is another one),
  `Codex` for a Codex chat, and its computer's name where the group's rows are of more than one computer, joined by ` · `. Its id is
  the running chat's (the group, the computer, the folder), so one chat keeps one row, and the cursor on it, when it ends and when it is
  opened again. The row is a row inside its project, as a place's is (`project_row`, `project_node`, `project_step`): the overview shows on
  it with its project open in the address, `Shift+Left` and `Shift+Right` go to the project before and after, and a session held for
  placing is placed in that project. Limits: an ended chat whose project the tree does not list has no row anywhere, and is there again
  when the project is; a chat that ended before its computer's daemon kept them is not listed; one chat's running and ended rows are
  one row only by the folder's spelling, which the daemon gives the same in both. Tests:
  `an_ended_chat_is_listed_under_its_project_and_in_no_other_list` (native State fixture, `nav/chats_native_fixture_tests.rs`),
  `a_projects_chats_lists_its_ended_chats_last_and_a_chat_keeps_its_row_when_it_ends` (`projects_tests.rs`), and the ended chat's rows
  of `the_fragment_names_the_rows_path_and_whether_it_is_open` and
  `shift_arrows_move_over_the_top_level_then_others_and_decline_on_the_rest`.
- The Sandbox holds every session of every computer that no project of the tree lists, in the computers' display order,
  each built by the Sessions tree's own row builder (`sessions_tree::session_rows`, shared with that tree), so every mark a session carries there
  (`[mail waits]`, `[not woken by mail]`, a count of new posts) is one implementation. A session's row does not name its
  computer, so where the window lists sessions of more than one computer the Sandbox opens onto one row for each that has a session
  in it, drawn by the Sessions tree's own computer row (`State::session_host_node`: its link status, the hub-link mark and `[current]`;
  id `projects:sandbox/<computer>`, kind `projects_computer`), and a computer's sessions are beneath it once it is open, so two
  sessions of one label on two computers are told apart; with one computer listing sessions they are beneath the Sandbox
  with no computer row, and a computer that lists none has no row. Enter on a session's row does what Enter does in
  Sessions mode (`session_enter_key`), and the window stays in this mode; Right on it shows nothing and names Enter. A cursor on any row but an opened place's and those beneath it sends no daemon a request: walking every row with Up, Down, Left and Right sends none. Tests:
  `the_sandbox_groups_sessions_by_computer_when_more_than_one_lists_them`, `enter_on_a_sandbox_session_shows_it` (which also holds
  that the mode stays, and that it keeps its cursor and what is open, also after another mode: red when the tree is keyed per
  workspace instead of `TreeScope::Global`), `a_cursor_on_a_projects_row_asks_the_daemon_for_nothing` and the done test, which has two computers each listing a session
  labelled `alpha` and compares the Sandbox's computer rows and session rows with the Sessions tree's.
- The key in and out (`projects.toggle`, `Primary+p`; `State::toggle_projects`, called by `window_chords`). It is a Global key, so
  every pane and page gives it up, with the exceptions `Context::allows` states: Help, whose cheat sheet has the chord, and a
  question, a prompt or the folder picker, which keep their own keys (one left standing with the focus elsewhere gets the keys
  back and the mode stays). In, it is `p` with the keys moved to the tree. Out, `enter_mode` takes the mode the shown session has
  beneath this one (`Navigation::session_mode`), and the focus goes to the pane that had it at the entry
  (`ProjectsView::entry`, set by `start_projects` at every entry, with the drawer's tenant then), where the layout still has that
  pane and the drawer still shows that tenant, else to the tree. Both are put back when letters typed in the tree, some of them its
  own mode keys, turn out to be a sentence for the agent (`Stood`, input's contract), so the sentence changes nothing of the way out
  (`a_sentence_typed_in_the_tree_leaves_the_way_out_of_the_mode_as_it_was`). It is last in the catalog, so an action a person binds to the
  chord wins it in its own pane. While the home page fills the window the key is the page's, as every key but the home key is
  (`home_native_key`). Limit: a drawer at full height comes back at its own height, since the focus in the tree ends the full
  height. Tests: `primary_p_is_the_key_into_the_projects_mode_and_out_of_it_but_in_help_and_at_a_question` and the State fixture
  `primary_p_goes_into_the_projects_mode_and_out_of_it_from_every_pane`.
- No session strip shows in the mode, since the tree lists the sessions: each frame tells the canvas whether the strip has its band
  (`Canvas::set_strip`), so the grid, and every pane with it, has the band's rows here and gives them back in the first frame after
  the mode is left by any way; `draw_session_strip` draws nothing meanwhile and `StripMotion` keeps the scroll. The keys that go
  between sessions read `RowPresentation`, not what is drawn, so they and the order are as elsewhere. A terminal that is not drawn
  is sent no size: an agent pane under the overview keeps the size it was last drawn at (`draw_chrome`), and one that is drawn in the mode takes the
  pane's. Test: the State fixture `the_projects_mode_gives_the_session_strips_rows_to_the_panes`.
- Keys. `mode.projects` is `p` in the Nav scope; `files.pin` is `Shift+p`. Up and Down move by row, Right opens a closed row and goes
  into an open one, Left closes an open row and else goes to the parent, and Enter on a row that is not a session is Right.
  `Shift+Left` and `Shift+Right` stay the one binding `workspace.cycle_prev` and `_next`; in the navigation pane in Projects mode
  (`State::projects_cycle_key`, called by `navigation_chords` before the cycle) its act is chosen by the cursor's row
  (`projects::project_step`): on a node's row, its group rows, a goal, a task, an ended chat, a place, a row beneath one or a node's row inside a node it moves the cursor over one
  sequence in the tree's order, the node rows at the top level and then, while `Others` is open, the node rows under it, of
  whatever type; a row inside a node counts as that node, so from there the keys go to the node before and the one after it,
  and at either end of the sequence the cursor stays; on a session's row, under a project as in the Sandbox, and on the root, `Others` and `Sandbox` rows it is the
  session cycle. The kinds of a node's own row and of the rows inside it are written once (`projects::is_of_project`), and `project_step`,
  `project_row` and the overview's `fragment` read them there, so a goal's and a task's row is inside its project for each key that acts
  for one, the project's chat and a held session's place among them (`a_goal_and_a_task_name_the_project_they_are_in`). Outside
  Projects mode, or with another pane holding the keys, nothing changes. Tests:
  `p_is_the_projects_mode_and_shift_p_is_the_pin`, `p_enters_the_projects_mode_and_shift_p_pins`,
  `shift_arrows_move_over_the_top_level_then_others_and_decline_on_the_rest`,
  `shift_arrows_choose_a_top_level_project_in_the_projects_tree` (the fixture keeps its name). A typed key is never logged (`enter_mode`'s one line names the mode).
- A project's goals and tasks, shown and never changed from the tree. The rows are made by one pure function (`nav/goals.rs`, which
  holds nothing) from the answer's `goals`, `tasks` and `goals_listed` (wire's guarantee 19).
  - An open node's row has first beneath it `Goals and tasks (n)` (kind `project_group`, id the node row's and `#goals`), `n` the number of
    its goals, met ones included, and of its tasks of no goal; with neither it says 0 and does not open. Open, it lists first `No goal (n)` where the
    node has tasks of no goal (kind `project_group`, id the group's and `#none`), which opens onto them, then a row for each goal (kind
    `project_goal`, id the group's, `/` and the goal's id escaped), which opens onto its tasks where it has some (kind `project_task`, id
    the goal row's or `No goal`'s, `/` and the task's id escaped); a task never opens. Every order is the answer's. Each row carries the payload of every row inside a
    node, `scope` and `path`, a goal's its id in `goal` and a task's in `task`, and none of the fields other rows are found by. A node listed in two places has
    its goals at both. Test: `an_open_project_lists_its_own_tasks_then_its_goals_in_order_with_theirs` (`goals_tests.rs`).
  - `goals_listed` decides the group's row: empty, an older hub's, no group, since a 0 would be false; `unfinished`, `Goals and tasks (n) ·
    finished ones left out`; `none`, `Goals and tasks · too many to list`, which does not open; any other word is `all`. Test:
    `the_goals_row_says_what_the_hub_left_out_and_an_older_hub_has_none`.
  - A row reads `<state> · <title>`, its record's id where the title is empty or spaces alone. An open one, or one with no state, says no state, and a goal `met` or a task
    `done` has a line through its title instead; any other word is shown as the record has it. The payload's `finished` says it (`is_finished`), the draw's row takes it as
    a flag (`NavRow`) and crosses out the title's cells and not the signs before it (`nav_tree_rows`), and `WgpuBackend::project_strikes` makes one rectangle of each run of
    crossed-out cells, at their middle, as thick as a pane's border, in the letters' ink, which `State::project_border_quads` draws with the
    borders, under the text. Tests: `a_goals_and_a_tasks_state_is_said_before_its_title_and_an_open_one_says_none`,
    `a_finished_rows_title_is_crossed_out_and_its_signs_are_not` and `a_long_projects_row_ends_at_the_panes_edge_with_the_mark` (`chrome/view_tests.rs`: the
    state whole before a cut title wherever the pane has 20 cells) and `a_crossed_out_run_is_one_line_at_its_middle_in_its_letters_color` (`render/cells_tests.rs`).
  - Their keys are the tree's: Right opens the group, `No goal` and a goal and goes in, Left closes, Enter is Right, and on a task and on a goal with no tasks
    Right and Enter say on the status line that nothing opens. No key on these rows sends a daemon anything that it would not send on the project's row. Test
    (native State fixture, `nav/goals_native_fixture_tests.rs`): `the_keys_open_a_goal_and_ask_no_daemon`.
  - The cursor stays on the goal or the task it was on when the hub's answer is read again, found by its row's id, also where the task has moved behind the unfinished because
    it is finished. Where the row is gone, dropped or of another goal now, the cursor never leaves the project it was in because an answer came, on these rows as on every
    row inside a project: it keeps its place in the innermost project it was in that the answer still lists, at the farthest that project's last row, since a goal goes with all its
    tasks and the page would else be told another project, also while the page has the keys (`install_projects`; the rows beneath a place and an ended chat's row have their own rules, below, and a row in no
    listed project keeps its place in the list). Tests: `a_cursor_whose_row_is_gone_stays_in_its_project` (`tree_store_tests.rs`: a project listed twice, one that is
    gone, a part taken out of its project, rows added above, a place) and the State fixture `a_goal_that_goes_leaves_the_cursor_and_the_page_in_its_project`. The page is told the goal or
    the task the cursor has settled on (the overview's rule 4 below), and a page's select names a project alone, so it takes the cursor from a goal to its project's row. The overview shows on these rows as on any that is not the shown session's or in an opened
    place, the preview does not follow the cursor onto them, and a session that asks what the window shows is told that the preview is covered and no goal. Tests (native State fixtures, the same
    file): `the_cursor_stays_on_a_task_a_read_finds_finished` and `a_goals_row_tells_the_overview_its_goal_and_a_tasks_row_its_task` (the done test: the rows opened by keys, the
    lines through the finished titles, each address once, the overview on each row, no request, `&keys` last, the select).
  - Limits. The tree is read at the moments named above and at no other, and a hub whose daemon tells no change leaves a task finished since then as it was. A title
    is cut at 100 characters by the hub, and the page has it whole. The record has no field for the order of tasks, so theirs is the hub's (the shared contract's guarantee 22), and the page lists them by the same rule. The
    floating copy of the long rows in view (`NavSpill`), drawn over the preview for a time after a move of the cursor wherever the panes stand, on every system, has no line
    through a finished title, so each reads as unfinished meanwhile; nor has the copy at the foot of a narrow pane. A page that has gone to another goal by itself is told the cursor's again when the keys
    come back to the tree. No person has used it.
- Placing a session (`projects.place`, `Primary+Shift+p`; `State::projects_place_key`). On a session's row, in the Sandbox or under
  a project, the key holds the session (`ProjectsView::held`): the cursor goes to the first row of the project it is suggested,
  as its row shows it, else of its own project, else stays; the navigation pane's title on its top border says `placing <name>`
  in place of the mode's words; and the status line names the keys that place it, take it out and let it go. With one held, the
  key on a node's row or any group row of a node asks the session's own computer, once, for `workspace.place` with that node and the
  answer's workspace, on the `Sandbox` row for one with no project, lets the session go and says what it asked of which computer
  (`asked <computer> to place <name> in <project>`, `asked <computer> to take <name> out of its project`), which stays true where the connection ends before the answer; on another session's row it holds
  that one instead; on the root, `Others` and a computer's row it says what it takes and keeps the hold. The answer
  (`on_workspace_placed`) says `placed <name> in <project>`, `took <name> out of its project` or the daemon's words; the row moves
  with the list the daemon's `workspace.changed` makes the window ask for. The key refuses, in words, a session whose computer's
  daemon keeps no project, a session marked as a project's chat (a chat is of the project it was started for; its daemon refuses the place too) and any while no tree
  is held; a refusal keeps a session held before it. Escape is `input.cancel` while a session is held (`Context::lets_go`) and lets
  it go before it would undo a maximized pane or the wide preview, and does nothing else: in the navigation pane and the preview,
  a page in the overview included, and in any other pane but Help where it would undo a layer; the agent pane and the Terminal with
  no layer to undo keep it for their program, and the drawers' own Escape is as it was. A mode switch, and the session leaving
  its computer's list, let it go too; a computer that is away still lists it, and a place then ends the hold with those words. Every end of a hold says so on the status line, `placing <name> · let go` (and that no
  computer lists it now), so the line never goes on telling how to place a session that is held no more: the owner gives the
  session it let go and the caller must use it (`#[must_use]`; `say_let_go`). Every other key keeps its meaning. Only a node of the held tree is offered, and no
  daemon checks it. Tests (native State fixtures, `nav/placing_native_fixture_tests.rs`):
  `a_session_is_placed_from_the_tree_and_listed_under_its_project` (the done test),
  `the_place_key_on_a_session_holds_it_and_puts_the_cursor_on_its_suggestion`,
  `escape_lets_a_held_session_go_before_it_undoes_a_layer`,
  `escape_with_a_session_held_leaves_the_previews_selection`, `the_status_line_says_how_a_hold_ended`, and `a_held_session_is_the_navigation_panes_title` (`chrome/view_tests.rs`).
- A project's chats, the keys to them (`nav/projects_keys.rs`). A project has as many as the person starts. `projects.chat`
  (`Primary+Enter`; `State::projects_chat_key`) goes to one. On a chat's own row that is the one, on the hub or another computer, an ended one
  opened again. On any other row of a node or inside one (`projects::project_node`, the node the overview is told) it is the first of
  these there is: the session the window shows, when it is a running chat of the node on the hub (`shown_chat`); the node's first
  running chat on the hub; the hub's last used ended chat of the node, opened again; and with none of them the window asks whether to
  start one. A place's row keeps its own act (Places, below). The window shows a running chat with the switch Enter makes, the cursor goes to its row and its
  agent pane takes the keys; a switch that is refused, the chat having nothing to attach, gives no pane the keys, and so for every create's (`switch_to_workspace`
  answers whether the window shows the session). On the root, `Others`, the Sandbox and what is beneath it the key says where to
  put the cursor. Tests (native State fixtures): `primary_enter_goes_to_the_chat_the_person_means` (a table, one line for each;
  `nav/chats_native_fixture_tests.rs`), and in `nav/placing_native_fixture_tests.rs`
  `primary_enter_goes_to_the_projects_chat_and_gives_its_agent_the_keys` and `a_chat_that_cannot_be_attached_gives_no_pane_the_keys`.
- An ended chat is opened again by Enter on its row, with no question, since Enter on a session at rest starts it too and an end leaves the chat as it
  was, or by `projects.chat` as above (`State::reopen_chat`): its computer is sent one `ReopenChat` and nothing else, and the line says
  `opening <chat> again`. A held Enter's repeats send nothing, nor does a second press while a chat's start is out, which says so; Right
  names Enter. The answer is every create's: the window shows the session, the cursor is on the chat's row, which is the one it had, and its agent pane has the keys.
  The line then says `<chat> is open again, in its conversation`, or `<chat> is open again, in a new conversation: <why>` in the daemon's
  words. A refusal of a project's chat, a new one's too, is the daemon's words alone, and the row stays. Test:
  `enter_opens_an_ended_chat_again_and_says_whether_its_conversation_came_back`.
- Ending a session from this mode. The scope `Session` holds here as in Sessions mode, on every session's row, in the Sandbox too, so `session.destroy`
  (`Primary+Shift+x`) is the same two presses there: the first says what the second does, any other key lets it go and takes the line away with
  it (`State::unsay`; a held key's repeats are no other key), and the second
  sends the session's own computer the destroy. An end keeps a project's chat, so for one the words are, in either mode, `press <chord> again to end
  <name>; it stays under its project · any other key cancels`, and at a reply with `chat_kept` `ended <name>; Enter on its row opens it
  again` where the tree that shows has its row under its project (`projects_lists_chat`), else `ended <name>; it stays under its project`; every other session keeps the words it had, and where the window went on, the session shown now follows. A chat that is not the
  shown one, ended in another window with the cursor on its row, is said in the same words, at the list that lacks its session (`say_chat_ended_under_the_cursor`). Where the session the window shows is the chat the cursor is on, the panes go to the next session as at every
  end and the cursor stays on the chat's row, now an ended one, with the overview beside it: at the reply, by its `chat_kept`, and at a
  list that lacks the session, another window's end, by the ended chats told just before it (`projects_cursor_on_chat`, `apply_leave`'s
  `cursor_stays`). It is the one change of the shown session that rule 12 below does not follow. Limit: a daemon that predates kept
  chats removes the session as before, and the first press's words are then wrong. Tests: `primary_shift_x_twice_ends_a_chat_and_its_row_stays_marked_ended`,
  `the_line_that_asks_for_a_second_press_goes_with_any_other_key`, `a_chat_ended_elsewhere_under_the_cursor_is_said` and
  `a_chat_that_ends_under_the_cursor_keeps_the_cursor` (both orders of the reply and the list; a chat not kept and a cursor on another row are followed).
- Deleting an ended chat. The same key on its row asks on one line, `delete <chat> and the files in its folder? y: to the trash · any other key
  cancels` (`NavPrompt::DeleteChat` under `Confirmation::Delete`), and the action that answers a file's delete answers it
  (`files.confirm_delete`): it sends the chat's computer one `DeleteChat`. Any other key, Escape and the chord again among them, and a held key's repeats send nothing. No
  hurried press deletes: a running chat's second press ends it, and the question needs another key. The reply says `deleted <chat>: its
  folder is in the trash`, or in the folder of its own trash that it names, or the daemon's words. The row goes with the list the daemon's `workspace.changed` asks for, and a cursor on an
  ended chat's row that is gone goes to the ended chat that takes its place, else to the row before it, which is the group's when none is
  left, and never to another project's (`install_projects`). Tests: `an_ended_chat_is_deleted_only_after_the_question_and_only_there` and the ended chats' cases of
  `a_cursor_whose_row_is_gone_stays_in_its_project` (`tree_store_tests.rs`). The whole way,
  a chat ended, opened again and another deleted, is the done test `a_projects_chat_is_ended_opened_again_and_deleted_from_its_row`.
- Starting a chat asks first, on one line with the keys for
  Claude and Codex (`State::ask_chat_start`, `NavPrompt::StartChat`, `Confirmation::ChatStart`): Enter and `Primary+Enter` answer, any other key cancels and
  sends nothing, and the held chord's repeats answer nothing, since they follow the press that asked. `projects.chat_new` (`Primary+n`) asks it on a node's row or any row inside one, whatever runs:
  `start another chat for <name> on <hub>?` where the node has a chat, running or ended, on any computer, and `start a chat for ...` where it has none; its answer sends the create
  with `another`. `projects.chat` asks `start a chat for ...` where the hub has none, and its answer goes without. It asks only while the hub is
  connected, its hello kept projects and a tree is held (`ProjectsView::no_chat`, asked again at the answer); otherwise it says why,
  in the root row's words, and on a row of no project `projects.chat_new` says where to put the cursor. The answer sends the hub `workspace.create` with an empty label and folder, the agent, the project,
  `project_chat` and the node's name, so the hub names the session by the folder it makes, which carries the node's id, where
  two projects of one name would else ask for one slug. The reply is every create's, with the wait of rule 12 below: the status line says `started the chat for <name>
  on <hub>: <chat>`, where any other create's says `session created · '<name>' @ <folder>` (limit: a session made on the hub from the picker while a
  chat's start is out, and answered first, is said as the chat); one that says
  the chat existed (an older daemon makes no second one) says so on the status line. While a start is out, of a new chat or an ended one (`ProjectsView::starting`, from the send to the computer's answer
  to a create or the end of its connection), a key that types text in a pane that takes none does nothing, so words meant for the
  chat go neither to the session shown before nor to the tree's own letters (input's contract, the burst paragraph); an arrow, a
  chord and Escape keep their meaning. Neither key asks for a second start while one is out, and each says so: the hub makes the chats of one project in
  turn, and its refusal of the second (`chat_being_created`) would end the wait for the first. That refusal is still what a start meets while another
  window's is out, and its words are shown as they are. The chat's agent takes the keys only from the pane that had them when the start was asked:
  elsewhere the person has moved them, and they stay. Tests: `primary_n_asks_and_starts_one_more_chat_whatever_runs`
  (`nav/chats_native_fixture_tests.rs`), and in `nav/placing_native_fixture_tests.rs` `primary_enter_asks_before_it_starts_a_projects_chat_on_the_hub_and_then_goes_to_it`,
  `a_chat_that_existed_is_shown_and_the_status_line_says_it_was_there`,
  `the_start_questions_answer_is_not_sent_to_a_hub_that_has_gone`,
  `words_typed_while_a_chat_is_started_reach_no_other_session`, `a_second_start_waits_for_the_one_that_is_out` and
  `a_started_chat_takes_no_keys_from_a_pane_the_person_moved_them_to`.
- Only a daemon that keeps projects is sent one: the window keeps, for each computer, whether its last hello said
  `keeps_projects` (`ProjectsView::note_keeps`), and no `workspace.place` and no `workspace.create` with a project goes to another. It is asked
  where each is sent, since a hello may have been told again since the first key; a place refused so ends the hold, with the words
  (`no_project_is_sent_to_a_daemon_whose_hello_does_not_keep_projects`,
  `a_held_session_is_not_placed_by_a_daemon_that_has_come_to_keep_no_projects`). The place key and the two keys to a chat are actions of the scope `Projects`, the
  navigation pane in this mode with no picker or prompt, a session held or not, and the question's two answers of a scope of
  their own (`ChatStart`); each acts once, and none passes from a page
  (`the_projects_keys_are_primary_chords_of_the_projects_tree_and_act_once`, `input/keybindings_tests.rs`).
- The overview (`overview.rs`, the owner, no `impl State`; `overview_drive.rs`, the glue). Beside the tree the panes show a page, the
  Projects page of the hub's own release, in a view of its own (a third view with the home base's and the preview
  page's; each kept to one `PaneView`). The page: at each hello of the hub (`State::hub_host`), where the home page's grant is asked, the window
  sends the hub `projects.page` (`ask_overview_page`), another computer nothing, and only where a view can be made (`PaneView::available`);
  it depends on no setting. The answer (`IncomingEvt::ProjectsPage`, `on_projects_page`) is read from the hub alone, goes through the page
  proxy as any served page does, and is held by `Overview` in a `ReleasePage` (`release_page.rs`, as the Widgets drawer holds its page; `release_page::Page`): `Awaited` (not asked, or not answered),
  `Granted` with the address, `Older`, `Refused` with words, or `Ended` with the address and the engine's words where the view on it ended or could not be made. An ask keeps a page already granted until the answer, so a reconnect touches
  nothing, and makes any other answer `Awaited` again. The same address again changes nothing; another one (the hub's daemon was started
  again, which ends every grant) sends the view that holds a page there at once, shown or hidden, with the fragment last given. Nothing of the
  home base has a part in it: with `[home] page` unset, naming another page, refused, or on a hub that keeps no place for it, the
  overview is the same, and the home key's page keeps its own setting, ask and rights. Rule 1, the decider: on every row of this mode but the shown session's own and those of a place opened in it, the panes
  the overview covers show the overview, and on the shown session's row and those they show the session's panes
  (`State::overview_wanted`: the mode is Projects, an overview can be shown, and the cursor is not on a session row whose host and
  slug, or host and listed identity, are the shown session's, since the window holds it by either, `is_shown_session`). It never comes
  up over a pane that has the keys, whatever moved the cursor's row or made an overview possible (another window
  placed the session, the page's grant arrived, a sentence typed in the tree moved the focus): with the focus on the agent pane it would
  cover the panes show on every row, and with the focus on the preview what was up when the focus came there stays
  (`Overview::is_up`; `looked` keeps what each frame and each move of the focus found). The focus back in the tree, or in the drawer,
  brings the overview up. Where no overview can be shown the panes show on every row and the status line says why once for each entry to the mode: no view can be made on this window (the
  platform's words), the hub's daemon is older than the page (`overview · none, the panes show on every row: the hub's daemon is older than this window and has no
  overview page`), it gave none (in its words), the page's proxy is not open, the view could not be made, or the view ended (`overview_lack`). Before the hub's
  hello, and between the ask and its answer, nothing is said of the page (`Lack::Unanswered`; the root row says that the hub is not connected); a second cause in one entry is
  said too, and the words leave the status line when an overview can show, after which the same cause is said again if it comes back.
  The shown session's row is its row under its project's `Chats` as in the Sandbox, at each place its project is listed.
  Rule 2, one view at a time: the home base's page, the preview's page and the overview never show together (the Widgets drawer's page stands beside the preview's, in a pane of its own), and each show hides
  the other two first (`State::place_views` is the one place any of them is placed; the home key hides the other two before the
  owner decides). Rule 3, the view's life: it is made at the first frame that needs it, at the page's granted address and the
  cursor row's fragment, never at the window's start; leaving the mode hides it and leaves its page as it is, as a hidden
  pane's is, since the page may hold words the person has typed and not sent, which no other program keeps; the next entry shows that page and tells it the
  cursor's row and the keys' place where they differ from the last told. The hidden page asks its hub for nothing (its own contract: it reads while it is seen). Its
  words are lost where the page is loaded anew: at a new grant's address, which the hub's daemon gives after it was started again (but for the words of a reply in the Queue and an
  answer there with no outcome yet, which the page keeps in the view's session storage where the address has the same port, `rust/backend/pages/CLAUDE.md`), after the view's end and with the window; after the view's end (`Gone`) the panes show, and
  the next entry or the hub's next answer, whichever is first, makes another: the end is one of the values of `Page`, so it cannot outlive what the hub says next
  (`the_overview_is_back_when_the_hub_answers_after_the_views_end`). Rule 4, the address: the page is told its keys in one more member of the address's query, `bindings`, as the bindings were when its view
  was made (`Overview::wanted`: a new grant's address has the same, and only a new view reads them again, as with the view's chords), and the cursor's row in the address's fragment, by the one
  function `overview::fragment`, in four forms: `#projects` on the root row or none, `#others` on `Others`, `#sandbox` on the
  Sandbox, a computer's row under it and a session's row there, and `#project=<path>` on a node's row, its group rows, a session's
  row beneath one, a goal, a task, an ended chat, a place, a row beneath a place (`projects::project_row`) or a part (the path, ids escaped as a row's identity is, from the top joined by `/`),
  with `&open` after it where the node's row is open (a group's row and what is beneath it always are). On a goal's row
  `&goal=<id>` and on a task's `&task=<id>` stands right after `&open`, the task alone, since the page knows its goal; the id is written by the function that
  writes the path's, so none ends its flag or starts another. The `Goals and tasks` and `No goal` rows give the project's address, as every group does. While the overview has the keys the fragment ends in `&keys`; the page may take it out. The
  address is given at the end of a frame's placing of the views (`tell_overview`), once the cursor has settled, as the preview's reads
  are, only while the overview shows and only when it differs from the last one given: no row is given while the cursor moves, twice, or
  while the overview is hidden. The keys' place waits for neither: `&keys` is in the address exactly while the page has the keys, so where they move
  with no row to give (the cursor settling; the overview hidden by a switch of session, a box or the home page) the row last given
  is said again without it, or with it (`Overview::keys_are`). A view made where the keys are the overview's (`overview_has_keys`: the Queue's key) is built on the address with `&keys`,
  so the page loads once: the frame that makes it, hidden, gives it the keys as it shows it, and where a box keeps it hidden says the keys away. The frame that moves the keys is the one that tells the page, and a press on the
  window and the home key, which take the keys between frames, tell it themselves. It
  is a new fragment of the same document, which moves the page inside itself and does not load it again (webview guarantee 12a).
  Rule 5, every node row opens (above). Rule 6, the rectangle: the overview fills the union of the preview's and the agent
  pane's content rectangles with the one-cell divider between them when they are adjacent and level, else the preview's alone
  (`overview::overview_rect`); no pane is resized by it (the agent's terminal gets no resize, also while the window changes size under it), nothing the two panes hold is drawn, so the
  overview's pane is blank until its page has drawn and while a box hides it (`redraw_at`, `paint_pane_terminals`; each pane keeps what it
  holds, its scroll included), the chrome draws one
  frame titled `overview` with no divider, and it is hidden wherever the preview's page would be (`pane_page_bounds`: a dialog,
  a help box over it, no area). A message of the preview it hides raises no box over it and goes to the status line, and no row of the
  tree is drawn out over it: the cursor's long row ends at the pane's edge with the cut mark (`prepare_overlays`). Rule 7, the keys: `Primary+ArrowRight` from the tree gives the overview the keys and
  `Primary+ArrowLeft` or Escape, as typed in the preview pane (a layer of the layout is undone first), gives them back; the panes
  the overview covers are one column of the focus (`overview_columns`), the preview's; the overview's view passes the preview page's chords but the session keys, which its page does itself (`Context::overview_chords`), and no other key, but for those its page's title leaves to the page while it stands (`KeyBindings::page_by_title`, given to this view alone by `PaneView::set_chords`; the web view contract's guarantee 21, and input's, "The keys of the Projects page"), and the help context says a page has
  the keys and that it is the overview, so the help box and the Help drawer over it are titled `Overview`, and the box has the overview's rectangle, not the narrower preview's, and stays a box in however few rows, since the drawer closes the Queue (input's contract, `help::cut_to_the_page`; over a web page in the preview,
  `Preview · web page`; `help_names_the_overview_and_a_web_page_as_what_they_are`). A click into the overview's page gives it the keys, as one into the
  preview's page does (`PaneView::clicked`, which both views share): the view tells the window (`TookKeys`), the focus goes to the preview's place, the
  overview is recorded as what is up there (rule 1's one memory of whose the preview's focus is) and the address says `&keys` at once, with
  no frame between; a press on the window gives the keys back and the focus to the pane the click took it from
  (`State::take_keys_from_page`, one for both views), and the wheel over the window scrolls that pane. A view that hides while it has the
  keys gives them to the window first (`PaneView::place`), so the mode left with the keys in the overview leaves none in it. A key that reaches the window while the overview has the focus (a press on the window took the keys from the page) acts on neither pane
  beneath it: Escape gives the focus back to the tree and every other key ends there (`route_key_layers`), an open edit is no edit to
  the help context and the layout's gates (`editing_shown`), the wheel scrolls nothing, and a press in the overview's own cells, where
  the page is not in the window, focuses the overview and presses nothing (`press_overview`); words typed there go to no agent, at any speed, since they were meant for the page (`burst_key_of`). A link that leaves the page: an address off the page's origin that its view refused
  (`Outside`, a link that opens a new tab among them) opens in the person's browser as one of the home page's does (`open_outside`, http and
  https alone), heard only while the overview shows (`PaneView::drain`, whose caller says whether its page is heard, and `drain_overview_view`, which hands the addresses to the frame
  and to the press that drains first); from a hidden overview, and from a page of the preview, none is. Limit: as for the home page, a script of the
  page can cause that open where the platform's view tells it. Rule 8, the hub is read (`shared.projects` with the revision held) when the keys leave the overview, in the frame
  that takes them, and after each select the window applies. Rule 11, a page's `select` (the daemon sends the window `projects_select
  {node, open}`; `FeCommand::ProjectsSelect`, which no command file can name) is applied only by the window it is directed at, in this mode,
  while the overview shows: an empty node puts the cursor on the root row; any other opens the way to the node's first path
  in the tree's order (`ProjectsView::select`), sets its row open or closed as asked and puts the cursor on it, without moving the focus;
  a node the held answer does not list moves nothing. Rule 12, in this mode every change of the shown session (Enter, the session
  cycle, a go-to, the move off an ended session but where that was the project's chat under the cursor, a create's switch) and the typing burst's move to the agent pane, where that is in sight, put the cursor
  on the shown session's first row in the tree's order (the top level in order with each node's rows depth first, then `Others`,
  then the Sandbox; a node that holds itself through a cycle is met once, at its outermost row), opening every row above it
  (`projects_follow_shown_session`, `ProjectsView::way_to`), but leave it inside a place opened in that session (below). The row is found by its payload's computer and workspace id or slug,
  never by its row id. A switch made in this mode stays in it, whatever mode the entered session was left in
  (`switch_to_workspace`; a switch made in another mode restores the entered session's own, as ever), since a switch that left it could
  show no row, except where the entered session has a result waiting to be shown: showing it reveals the file in the Files tree, as in
  every mode. The session's own Files or Modules tree comes at `f` or `m`. No cursor follows the shown session's files here, so where it
  has previewed nothing yet (its first show, or a window that starts in the mode) its Files tree is read beneath the mode
  (`read_unpreviewed_files`, at the switch, the entry and the computer's hello), and the settled frame previews the row that tree
  opens on, its README or else its folder, once (`Navigation::files_beneath_projects`, `maybe_fire_preview`); `f` then opens on that
  row (`a_session_first_shown_from_projects_mode_previews_its_folder`).
  Projects is the window's mode and no session's: a session left while it shows is parked with the mode it had beneath it
  (`Navigation::session_mode`), so once the mode is left, by a key or by a result shown in the Files tree, no session visited in it brings it back,
  and no switch of session enters it.
  Where no computer lists the session yet the cursor stays and goes to its row at the first rebuild that lists it, unless the
  person moves the cursor first, another session is shown or the mode is left (`ProjectsView::owes`); the agent pane's keys, asked
  with the show (a create's, the key to a project's chat, `give_shown_agent_the_keys`), wait the same way and follow the cursor, so the keys never go to an
  agent pane the overview covers; keys the person moves to another pane meanwhile stay there, and the cursor goes to the row all the same.
  In every mode, what gives a session's agent pane the keys by itself leaves them to a question that has them, since what is typed is its answer
  (`State::a_question_has_the_keys`: a prompt on the status line, the editor's question or banner, a screen of the Chat drawer that takes every key, the open
  Queue; the question before a quit is answered from every pane, so nothing waits for it). There are three such places: a create's answer, a list that holds
  a session the keys waited for, and a capture's answer, whose line is pasted at once. The keys, and in this mode the cursor's move with them, are held
  (`FocusPrompts::wait_for_the_question`) and given at the first frame after the question has gone (`after_a_question`), where the person has the keys in the pane that had them. The open Queue is the exception: what waited
  for it gives no keys, since its close leaves them in the pane that had them before it, as it does everywhere. An answer that
  shows another session over the editor's question, which is put away with its session, gives no keys. Tests (native State fixtures):
  `nothing_takes_the_keys_from_a_question_by_itself` (`nav/placing_native_fixture_tests.rs`; each place against each prompt, the editor's question and the Queue; the Chat
  drawer's screens are not in it) and `a_chat_that_opens_takes_no_keys_from_a_question` (`nav/chats_native_fixture_tests.rs`). Rule 13, `sot-fe shown` reports the preview covered while the overview shows (`shown_covered`). Tests (native State
  fixtures, in `nav/overview_native_fixture_tests.rs`, and the unit tests of `overview_tests.rs`, `projects_tests.rs` and
  `chrome/view_tests.rs`): `the_overview_follows_the_cursor_and_the_shown_sessions_row_shows_its_panes` (the done test),
  `the_fragment_names_the_rows_path_and_whether_it_is_open` (a table, with the `&keys` leg),
  `every_show_of_a_view_hides_the_other_two_first`,
  `the_overviews_page_is_asked_of_the_hub_alone_at_its_hello`, `the_overview_shows_the_releases_page_whatever_the_home_page_is`,
  `where_no_overview_can_be_shown_the_panes_show_on_every_row_and_the_status_says_why`,
  `a_window_that_starts_in_the_mode_says_nothing_until_the_hub_answers`,
  `the_overview_is_built_at_first_need_keeps_its_page_when_the_mode_is_left_and_is_built_again_after_its_end`,
  `a_return_to_the_mode_tells_the_page_the_address_that_is_true`,
  `the_overview_is_hidden_where_the_previews_page_would_be`, `the_owner_gives_each_address_once_and_says_each_cause_once_at_an_entry`,
  `over_the_overview_the_previews_message_goes_to_the_status_line_and_no_row_spills`,
  `until_the_page_draws_the_overviews_pane_is_blank` (the pixels of a frame),
  `the_overview_is_one_pane_titled_overview_and_resizes_no_terminal` (the chrome alone),
  `the_overview_fills_the_preview_and_the_agent_pane_as_one` (the window's own frame: the view's rectangle and the one pane drawn),
  `a_press_takes_the_overviews_keys_and_the_windows_focus_gives_them_back`,
  `primary_arrows_move_the_keys_between_the_tree_and_the_overview_and_escape_gives_them_back` (with the `&keys` leg),
  `the_overview_passes_the_preview_pages_chords_and_tab_stays_the_pages`,
  `the_overview_never_comes_up_over_a_pane_that_has_the_keys` (in `nav/overview_panes_native_fixture_tests.rs`, as the tests of the panes under
  the overview are, in a layout with an agent pane: the shown session's connection down and up, on the hub and on another computer, an edit in
  the preview, the grant arriving while the person types),
  `the_shown_sessions_row_moving_does_not_put_the_overview_over_its_agent_pane` (in `nav/placing_native_fixture_tests.rs`: another window places
  the session, its project leaves the hub's list and comes back, the hub's first answer comes late),
  `with_the_projects_row_closed_a_switch_reaches_the_shown_session_and_a_sentence_no_agent`,
  `under_the_overview_no_key_reaches_the_hidden_edit_or_the_hidden_agent`,
  `the_page_is_told_where_the_keys_are_in_the_frame_that_moves_them`, `the_address_says_keys_exactly_while_the_page_has_them`,
  `the_overview_shows_while_the_cursor_walks_the_tree`, `a_click_into_the_overview_gives_it_the_keys_and_the_address_says_so`,
  `the_mode_left_with_the_keys_in_the_overview_gives_them_back`,
  `an_address_outside_the_overview_is_passed_on_only_while_it_shows`,
  `the_hub_is_read_when_the_keys_leave_the_overview_and_after_a_select`,
  `a_select_from_the_page_moves_the_cursor_of_its_own_window_only`,
  `a_select_opens_the_first_path_in_the_trees_order_and_sets_the_row_open_or_closed` (`projects_tests.rs`),
  `a_switch_or_a_typing_burst_in_projects_mode_puts_the_cursor_on_the_shown_sessions_row` (with a session held by its listed identity: red when the row is matched by slug alone),
  `a_switch_of_session_in_the_mode_keeps_it` (Enter, the page's go-to, a session's own request, the strip's next, previous and end keys, the shown session's end),
  in `nav/placing_native_fixture_tests.rs`
  `under_a_project_the_overview_names_the_project_open_and_the_shown_sessions_row_shows_its_panes`,
  `a_switch_to_a_placed_session_puts_the_cursor_on_its_first_row_under_its_project`,
  `a_session_shown_before_it_is_listed_takes_the_cursor_and_the_keys_when_it_is_listed_and_not_after_a_move` and
  `leaving_the_mode_by_its_key_leaves_it_for_every_session_visited_in_it`,
  `the_shown_report_is_covered_under_the_overview`, and the walk through the real helper under X11,
  `the_overview_follows_the_cursor_through_the_helper_under_x11` (the page is loaded once across the moves, and each
  fragment, `&keys` among them, reaches it as a `hashchange`; skipped where no helper is built, a failure where
  `WEBVIEW_HELPER_REQUIRED` is set), and
  `the_shipped_page_runs_in_the_overview_through_the_helper_under_x11` (the release's own page through the same helper: every file of its folder asked for
  and found, no request at another address, and the record, the projects and the sessions read, before and after the cursor opens a project;
  skipped and required as the walk is), and `the_first_click_into_the_shipped_page_from_the_tree_acts` (the X server's pointer presses a link of
  that page while the keys are in the tree and lets go once the page has seen `&keys`: the link is told to the window). The page in the Windows view has been run by no one.
- The Queue, opened by its key (`queue.toggle`, `Ctrl+q`; `State::queue_key`). It is the overview's own view and page, told another
  fragment: `#queue=<session>` for the shown session's questions at the first press, a session of the hub by its listed workspace id
  (`RowDirectory::resolve`) and another computer's by its handle, which is all the page knows of it; where there is neither the first press is the
  second's, and says so for a session of another computer. `#queue` for every session's at the second,
  escaped and with `&keys` as a row's is, and the third press closes it. While it is open (`Overview::queue`, the one record: the session
  and the pane that had the keys) the decider `overview_wanted` says yes in every mode, so everything the overview has holds
  of it: no terminal sized, one view at a time, the page that stays loaded with the words typed in it, the keys that
  reach the window and act on nothing beneath. It has the whole window but for the strip and the bottom line, by the rule that gives it to a
  maximized pane and to the wall (`panes::maximize_slot`, with the preview's slot; a leave with a line to show has the panes back), whatever is open or maximized
  beneath it (`PaneRects::queue`); so it needs no preview pane in the layout, and the maximize key and the wide preview's do nothing on it. One rule for what is beneath: no drawer is drawn (`State::drawer_drawn`), and the
  layout beneath goes on as if the keys were still in the pane that gets them back (`State::focus_beneath`, which the frame's layout and a
  row's parking read), so the drawer's tenant and height are never touched, the preview and the agent pane keep their cells, the tree its scroll, and nothing is
  put back at the close. The Terminal's shell and a REPL run go on; the Chat drawer is covered and not hidden (`ChatDrawer::cover`): its
  screen, thread, draft, place, mark and selection stand, and no post counts as seen. Its pane and the help over it are titled `queue`. Its fragment, and the row's after it,
  wait for no cursor to settle, so the page never shows the one under the other's name (`Overview::queue_told`). Each press gives the page the keys, also
  where a press on the window had taken them from the overview (`PaneView::keys_again`). It has the keys while it is open: `State::set_focus` to any other pane ends it, with
  the keys where they went (a drawer's key); a press on what it leaves of the window, the strip and the borders, takes none (`State::take_keys_from_page`), and a letter that reaches the window
  before the page has the keys does nothing, in the tree, in the Queue or in the agent pane; Ctrl with an arrow that its page's title does not name moves nothing.
  Escape goes one level out: with a decision page open it is the page's, which shuts that page (its title then names `queue queue.page` and no `overview`; input's contract, `page_by_title`), and with none
  open the window's, which closes the Queue; one held down shuts the page alone, since its repeats reach no one (the web view contract's guarantee 21). Help's box over it says both
  (`help::Context::words`; no layer beneath is offered to Escape meanwhile, `Context::restore`), and Escape at the box leaves the Queue with the keys. Help's drawer
  takes the keys, so it ends the Queue, also where it was open beneath it, and it closes with the keys in the pane that had them before the
  Queue and the drawer as it was. `close_queue` gives the keys back to the pane that had them, where the layout still has it
  (`pane_laid_out`), and what the overview was in Projects mode stands (`Overview::looked` records nothing meanwhile). A switch of session beneath
  it, by another program or by the person's own step, brings the entered session's drawer there and leaves the Queue open; the focus it moves is
  the one the Queue gives back (`Overview::queue_gives_back_to`).
  It is called by the third press, by Escape before that undoes any layer (a session held for placing is let go first), by a go-to before it shows its session, which
  counts as a person's there as from the home page, by `projects.toggle` before it moves the mode, and where the page can no
  longer show. A page's `select` moves no cursor under it. Where the page cannot show, the key opens nothing and the status line says
  `queue · it cannot show: ` and the overview's cause, or that the hub is not dialed, not connected or has not answered, which the overview
  itself does not say; a view that ended is made again at the next press. It asks for no joined workspace. Limits: another
  computer's session has in it at most the text of its question, declared by a window connected to both (pages' contract, `states`); and a hub whose page is older than the `queue` fragment
  shows that page whole, as with no fragment; and with a hub older than the names of the page's keys Escape closes the Queue at once. Tests (State fixtures, `nav/queue_native_fixture_tests.rs`):
  `the_queues_key_shows_one_sessions_questions_then_every_sessions_then_closes` (from eleven places, in Files and in Projects mode),
  `the_queue_has_its_whole_place_over_any_drawer` (each drawer at both heights, the keys in it and in the agent pane, in three modes),
  `the_drawer_beneath_the_queue_is_back_as_it_was` (each way it ends, and the switches), `the_chat_drawer_beneath_the_queue_stays_as_it_was`
  (`drawer/chat/native_fixture_tests.rs`), the last part of `the_terminal_drawer_says_only_that_its_shell_has_ended`,
  `the_queue_over_the_overview_gives_it_back_its_row`, `what_closes_the_queue_and_what_leaves_it_open`, `words_typed_over_the_queue_reach_no_agent`,
  `help_over_the_queue_gives_the_keys_back_to_the_pane_beneath_it`,
  `where_the_queue_cannot_show_its_key_says_why`, and the unit tests `the_queue_steps_from_one_session_to_every_session_to_closed`,
  `the_queue_has_the_whole_window_and_the_panes_beneath_it_keep_their_cells` (`chrome/view_tests.rs`), `the_layout_keys_do_nothing_over_the_queue_and_the_wall`
  (`input/layout_help_tests.rs`) and `a_title_leaves_the_page_the_chords_its_scopes_win` (`input/page_keys_tests.rs`).
- Places: a project's repositories and folders, opened as files beside its chat. The owner is `nav/places.rs` (`Places`, a private
  field of `ProjectsView`, no `impl State`): what the hub said of each open, the listings of what is open, and every word and row
  made of them; `nav/places_tree.rs` is the glue. A place opens only by a key a person presses on its row, only once a frame has
  drawn its whole address, and only at that address; no list of allowed folders is kept. Rules, each with its test:
  - An open node's row has last beneath it `Code (n)`, `Data (n)`, `Results (n)` and `References (n)`, in this order (kind
    `project_group`, ids the node row's with `#code`, `#data`, `#results`, `#references`), `n` the node's places of that
    group; one with none is drawn with 0 and does not open. Beneath an open one is a row for each place in the answer's order (kind
    `place`, id the group's, `/` and the pointer's id escaped), its label the address, then its path in the repository
    where it names one. A node listed in two places has its places at both. A place of a group this window does not know is
    not drawn. Test: `an_open_project_lists_its_four_place_groups_after_chats_each_place_by_its_address` (`places_tests.rs`).
  - A place opens in the chat the person is in: the request's `chat` names the session the window shows where it is a running chat
    of the place's node on the hub (`shown_chat`), and nothing otherwise, when the hub takes the node's first running one. A place held as open in a session the hub
    listed and lists no more is held as not opened (`Places::see`), so its chat's end closes it. Test:
    `a_place_opens_in_the_shown_chat_and_says_when_its_chats_have_ended`.
  - A place's row says why it does not open, in the window's plain words after the address, the first that holds (`Places::words`): its
    type does not open (`opens` false in the answer); the hub is not connected; the open is out; what the hub answered (for an
    opened place its listing refused, with the daemon's words, else a repository the folder it opened at, and a folder nothing
    while it is listed and otherwise which key lists it); the
    hub lists no running chat for the project: `no chat yet; <chord> starts one`, or, where it lists an ended one, `no chat runs; <chord> opens
    the last one again`, as the key does. None is an error and none goes to the status line. A folder's row beneath a place says its
    refused listing the same way. A pane too narrow for the row reads it at its foot (the cut row's rule, above). What the hub answered is held at the address and path it was asked at, across reads of the tree while
    the place is listed there, and dropped when the hub's connection ends (`note_connection`); `not_listed` reads the tree again. Where a read
    lists the place at another address, one that was open or being opened closes and says that its address changed, and a
    listing asked of the old folder is not taken for the new one's, so a row and the files beneath it are of one address
    (`an_address_that_changed_closes_the_place_and_says_so`). Whether a place opens is
    found when it is opened, never by a look at every folder. Test: `a_places_row_says_in_plain_words_why_it_does_not_open` (a table,
    one line for each word), and `not_listed`'s read in the boundary's fixture below.
  - The person has seen what opens. Each frame says which places' whole address it drew (`State::note_drawn_places`: the text
    of the tree's rows in view, as drawn, and of the question; a cut address, or one a cell cannot show as it is, does not
    count). `projects.chat` on a place whose address the last frame drew whole on its row opens it at once. On any other it opens
    nothing and asks on one line, `open <address> in the project's chat on <hub>?`, which wraps and is never cut
    (`NavPrompt::OpenPlace`, `Confirmation::PlaceOpen`): `y` opens the place once a frame has drawn the question whole, and any
    other key leaves it unopened; where the pane cannot hold the whole address nothing opens it, and the status line says why.
    The row's spill over the preview does not count, since the overview's web view covers it. The request
    names the address the person was shown, and the hub opens the place only there: where its record has another by then
    (`changed`), nothing is opened, the row shows the new address and says so, the tree is read again and the key opens that
    one. A hub's daemon that reads no address in the request refuses it (fe-net's contract), so none opens a place unseen. Tests:
    `a_place_opens_only_once_its_whole_address_was_drawn` and `a_place_whose_address_changed_is_not_opened_and_its_row_says_so`.
  - `projects.chat` (`Primary+Enter`) on a place's row sends the hub one `shared.open_place`, none while one for that place is out,
    a held chord's repeats doing nothing (`State::open_place_key`, asked first by `projects_chat_key`). A type that does not open is said on
    the status line and nothing is sent; with the hub not connected, or no chat of the project running on it, the key does what it does on
    any row of the project: it says why, opens the last ended chat again, or asks to start one. On `Opened` the place's row opens, its listing is asked and the window shows the
    chat, by the switch Enter makes on a session's row and only when it is not shown already; the keys and the cursor stay in the tree. Where the hub's list holds no
    such session yet nothing is switched and the row says to press the chord again. The reply shows anything only while the
    person has pressed no key and no mouse button since the chord (`Places::person_acted`, at every press the window takes) and
    the cursor and the keys are still on the place; otherwise it changes the row's words and nothing else, since a switch would
    give what is typed next to another agent. Where the window cannot show the chat (`switch_to_resolved_workspace`'s answer) the
    status line says why, nothing is listed and the row stays closed. Tests: the done test
    `a_place_opens_as_its_files_with_the_projects_chat_in_the_agent_pane`, `a_late_reply_changes_the_rows_words_and_nothing_else`,
    `a_place_in_a_chat_that_cannot_be_shown_stays_closed_and_the_reason_is_said` and
    `a_chat_already_shown_is_not_switched_to_again`.
  - The status line's words about a place, an address question answered no or the key that Right names among them, are true at every
    moment: they go when the next place is asked for and when the hub answers (`State::say_of_place`, which is how every one of them is
    said, and `place_words_over`), and the row says the rest. Words another action said stand. Test:
    `the_status_lines_words_about_a_place_go_when_it_opens`.
  - On an opened place Right opens the row, asking its listing again, and goes in when it is open, Left closes it, and Enter is Right, as
    on a folder's row beneath it; Enter on a file's row opens nothing, as in the Files tree, and says so. On a place not opened Right and
    Enter send nothing and the status line names the chord, or says of a type that does not open that it does not. Test:
    `right_on_an_opened_place_lists_it_again_and_on_one_not_opened_says_how_to_open_it`.
  - A folder's listing is a request of its own (`OutgoingReq::PlaceChildren`), asked at each open of its row, held while a row
    of it is open and dropped at the close (a late reply too), so the chat's Files tree never sees it. A close makes the mode's rows
    again (`collapse_selected_row`), from the rows left open (`Places::keep_open`), so a closed place says at once which key lists it
    (`right_on_an_opened_place_lists_it_again_and_on_one_not_opened_says_how_to_open_it`). Each entry is a row
    (kind `place_entry`, id the parent row's, `/` and the hub's node id whole, escaped; payload `host`, `workspace_id`,
    `node_id`). The row with which the hub ends a listing it cut (files' contract) is drawn as the others and previews
    nothing (`the_cursors_row_is_read_whole_whatever_it_is_of_and_a_cut_listings_last_row_previews_nothing`). Test: `a_places_folders_open_by_their_own_listing_and_leave_the_files_tree_alone`.
  - The boundary, the window's side: a place is opened and listed on the hub's connection alone, by the pointer's id with the
    address its row showed, which the hub compares, and by
    node ids the hub gave, in the session its open answered; the window makes no node id of an address; another computer's reply is not read. What a node id may reach is the daemon's to refuse (files' and shared's
    contracts). Test: `a_place_is_opened_only_through_the_hub_and_read_only_by_the_node_ids_the_hub_gave`.
  - Beside an opened place's row and every row beneath it the panes show while the shown session is the chat it is open in
    (`cursor_in_shown_place`), and the preview follows the cursor there by the hub's node ids, as in the Files tree, with the same settle, pin and
    repeat guards (`maybe_fire_preview`); while another session is shown the overview shows and nothing is previewed. Rule 12's follow
    leaves a cursor there where it is, and where the rows beneath a place go with the cursor on one, as at the end of the hub's
    connection, the cursor goes to the nearest row above it, at last the place's (`install_projects`; held by the boundary's fixture). Tests:
    `inside_a_place_the_panes_show_while_its_chat_is_shown_and_the_overview_otherwise`,
    `the_preview_follows_the_cursor_onto_a_places_file_only_while_its_chat_is_shown` and
    `opening_a_place_shows_its_chat_and_leaves_the_cursor_on_the_place`.
  - Limits: a file of a place is read and previewed in the window and not changed from it: a save is refused after the edit is
    typed, with words that say a place is read-only here and where the file really is (files' contract), while the project's chat, an agent in that folder, edits through the link as any program does. A place
    opens only on the hub, only in a chat of its project, so not on a hub on Windows, which makes no project's chat. Its rows are read at each
    open of a row and not as its files change. An address with characters no cell shows, such as a zero-width one, looks like the
    address without them. What the window holds of an open lasts until the hub's
    connection ends; the next open finds the link the hub made and writes nothing. No person has opened a place in a window.
- Limits: `Primary+o` and widgets, and the
  fragment forms `&group`, `&session` and `&view` are later pieces. The tree sends the daemon
  the session lists, the read, a session's place, a project's chat's create and the open and listings of a project's places, and the page verbs are the page's (its contract,
  `rust/backend/pages/CLAUDE.md`, lists them); it makes no file in this mode, places one session at a time, asks nothing about a project
  when a session is started elsewhere, and starts a project's chats on the hub alone; a hub on Windows refuses them (rows' contract), and
  its words come to the status line as every create's do; the person's top level is read, never changed, here. A session with a result waiting for it (a
  preview another program asked for) still goes to Files mode to show it, so there the cursor of this tree does not follow. There is no overview on macOS or under Wayland, where no view can be made: the panes show on every row
  and the status line says so once for each entry. The page is told where the keys are by the `&keys` of its address, which is what a
  page's author is promised; under the Linux helper it hears `focus` and `blur` too as the window moves the keys, is clicked into or is
  hidden (webview's guarantee 12 and its limits), and nothing here rests on that. The mode lists the shared workspace only: with none joined it holds the status words and the
  Sandbox. The native fixtures run in the hosted run and the release gate, not in the local gate; no person has used
  the overview in a window.

## Chat owner
`ChatOwner` (`drawer/chat/`) holds one watched channel (its host, target, fill: `Needed`, `Reading`, `Complete` or `Gap`, and
its records), the one post in flight and the last post's outcome. It sends nothing itself and replays no mutation: each method
returns the requests for State to send. Rules, each with its test in `drawer/chat/owner_tests.rs`:
- One recovery serves every loss: the link returning, `bus.lost` for `chat.changed`, a `chat.status` that lists the channel or
  says the service is not running, and an `Unreadable` event. It forgets the registration and sends `chat.watch`
  (`a_lost_chat_bus_marks_the_state_incomplete_and_watches_again`, `a_status_is_answered_by_a_paced_watch`,
  `an_unreadable_chat_event_watches_again`). Only a watch reply that says `complete`, while the state needs one, starts the one
  `chat.history` read; a pending watch is sent again by `tick`.
  Watches go out at 0 and then after a quarter of the recovery's age at the last one, at least `SHORT_PACE` (100 ms) and at
  most `PACE` (5 s) (`Watch::pace`): at 0, 100, 200, 300, 400 and 500 ms, then 625, 781, 977 ms, and so on, at most 12 asks in the
  first 2 s and 23 in all, the last at about 22 s, fewer when replies are slow. So a snapshot the daemon holds N after the first
  watch is read within the largest of `SHORT_PACE`, a quarter of N and one round trip of the link, to the 20 s the window gives
  it
  (`a_snapshot_is_read_within_a_quarter_of_the_time_the_daemon_took_to_hold_it`, 100 ms to 15 s). No ask goes while the last
  one's reply is awaited, so a slow link sets the pace; a reply that never comes is asked past after `PACE`
  (`a_watch_is_not_asked_again_while_its_reply_is_awaited`). The limit: "never two asks in flight" holds within one watch and
  one answer cycle, for a reply says only its target (`ChatEvt::Watched`), so a late reply of an earlier watch of the same
  channel (a row left and come back within a slow link's round trip, or an ask asked past) frees the flag and costs one extra
  ask, which the daemon takes as a repeat (a late reply for another channel or link frees nothing,
  `a_late_reply_of_another_channel_or_link_leaves_the_ask_awaited`). The same schedule serves an `unavailable` answer while the
  service starts and a snapshot read the daemon refused, the same at most 12 and 23 asks
  (`unavailable_and_a_refused_read_are_asked_on_the_pending_schedule`); each `unavailable` answer is also followed by a
  `chat.resolve` of the row (the drawer's `check_again`), so the hub sees up to 12 and 23 watch and resolve pairs. The gap
  rules, `GAP_PACE` and the 20 s window are as before; the instant the gap first shows is the one the rule on
  `Gap(reason)` gives.
  What the schedule costs the hub in Slack calls: a watch of a channel whose snapshot is pending makes none; a snapshot that
  fails at once in the hub (a token or network error answered in milliseconds) is begun again by each ask, one call each, up to
  12 in the first 2 s and 23 in all, until a retry header's wait stops them (the door refuses unsent); a refused
  snapshot read is one `chat.history` per cycle, at most one per ask and none while a retry header holds or the HTTP core is
  full.
  While a watch waits on the short pace, `ChatOwner::next_ask` names the instant of its next ask (`None` when none
  waits, its reply is awaited, the daemon is unsupported, a read is in flight or the state is a gap).
  The idle loop's `about_to_wait` joins that instant to the other idle deadlines (a help peek's or a preview notice's fade, the reply
  bar's arm moment) through `earliest`, so the window sleeps to each ask, draws no frame in between, and the chat delays none
  of them; an ask whose instant passed before the loop went to sleep is a redraw at once (`has_passed`).
  Tests: `a_pending_watch_is_asked_again_soon_and_the_window_is_woken`, `the_drawer_names_the_instant_of_a_first_watchs_next_ask`,
  `no_frame_is_wanted_for_an_ask_that_will_not_go`, `no_ask_is_named_while_a_read_is_in_flight`,
  `handler_idle_tests::the_chats_next_ask_joins_the_idle_deadlines`, `handler_idle_tests::an_ask_that_has_passed_is_a_redraw_now`.
  The calls in `about_to_wait` are read, not run, as for the other three deadlines.
  A recovery keeps its start and pace through a loss other than the link (a link change starts over), and a `complete`
  snapshot ends it.
  A refused watch is a gap at once and forgets the registration (the daemon took it back, but for `not_in_channel`, whose slot it keeps, so the next watch only claims it again); for a watch the daemon admits or never answers, `Gap(reason)` is shown only after the daemon's slowest snapshot: 20 s from the first watch it admits (any answer but `unavailable`; with none, from the recovery's start, so a watch never answered still ends in a gap), the last watch getting its full pace to be answered
  (`a_slow_last_watch_still_ends_complete`). The last watch is the first one 20 s or more after the admitted one (after the recovery's start when none is admitted), so the title first says `not up to date` at 25 s after the recovery's start when no reply ever comes, about 27 to 28 s after the first watch when replies come at once and about 30 s after it at a 110 ms round trip, each plus up to one idle frame. A refusal of `unavailable` (the service may be starting) is asked on the same pace for 20 s before it is
  `Gap(Some(Unavailable))`; a snapshot that never completes is `Gap(None)`, and a watch `complete` whose reads are all refused is `Gap(Some(<the read's code>))`; a `pending` reply clears the read's refusal, in a gap or before it. A recovery is reset (`Watch::begin`) by either change of the link and a loss from `Complete`, and a new watch starts with the fields `begin` sets (`a_gap_comes_only_after_the_daemons_slowest_snapshot_and_says_why`).
  A stream of losses whose recoveries succeed is paced, not capped. A watch refused `stale_row`, `stale_mapping` or `unmapped` is
  `Gap(Some(code))` and is not asked again until a row or link change; any other refusal is `Gap(Some(code))`
  (`a_refused_watch_is_a_gap_and_a_duplicate_reply_starts_no_read`). `Gap` is shown and asked again: a watch goes out every
  minute with no cap, because the daemon answers a watch from its state at that moment and says nothing later, and each
  watch also starts its retry of a failed snapshot; a `complete` reply reads as from `Needed`, a refused one stays `Gap`
  (`a_gap_is_asked_again_every_minute_and_a_complete_reply_ends_it`); `too_many_watches` and `unavailable` keep this ask on purpose, since each can clear, and so does `not_in_channel`, the hub's word that the connected Slack app is not in the channel (a new app, or a private channel it was never invited to): its title says `your Slack app cannot read this channel` and its body, in place of the held records, says why and what to type in Slack (`/invite @` and the Slack app's name as every invite gives it, below), naming the channel as the title does and, with no name, by its ID and the address that opens it in a browser (`connect_tests::a_channel_the_connected_slack_app_is_not_in_says_so_and_what_to_type_in_slack`); once the app is invited, the minute's watch begins a snapshot that reads it and the next is answered `complete`, so the channel shows within two minutes. The state is not whole while the link is down.
- A `chat.changed` that came while the read was in flight is kept over its older snapshot (`a_change_during_the_read_is_kept_over_the_older_snapshot`);
  an event from before a refused read, a link loss or with no read in flight is not (`only_the_events_of_the_read_in_flight_cover_a_snapshot`).
  The read asks for the wire's page (`MAX_PAGE`).
- A snapshot replaces the held records, and its `next` cursor (older history, the drawer's to page) is not a gap
  (`a_snapshot_replaces_the_held_records_and_a_next_cursor_is_not_a_gap`). The snapshot keeps the channel's top-level messages, as the
  daemon's model does (it sends no edit or delete for a thread reply sent to the channel). The owner keeps up to 256 records above
  its floor (`KEPT`), dropping the oldest (`the_owner_keeps_at_most_the_daemons_newest_records`), but never the record the reader is
  anchored on or a newer one (the view's anchor, handed to the owner each frame: `the_readers_anchor_reaches_the_owner_each_frame`),
  so a reader on the oldest meets no move while the store passes `KEPT`, up to `CEILING` (`KEPT` and one page, 276; past it the
  oldest go anyway: `a_parked_reader_holds_the_store_to_the_ceiling`). One pass (`bound`) trims after every change to the records,
  a snapshot's merge included (`every_change_is_bounded_and_the_overlap_is_at_or_before`). `reserve(n)` (B5p) tells the owner how many of the `KEPT` records an open thread holds (at most 156, so the channel keeps at least its newest 100): the bound, a page's room and the asking for a page all use the channel's share, `KEPT - n`, and `reserve(0)` gives the room back (`a_reserve_takes_room_from_the_channels_oldest_and_gives_it_back`); `thread_outs` calls it with the thread's size and `close_thread` with 0. A snapshot with a `next` that reaches back to the oldest held record replaces the records from
  its own oldest up and keeps the older ones, tombstones included, lowering the floor if it reaches below it; one that does not reach clears them and its oldest is the floor;
  one without `next` replaces all (`older_pages_preserve_the_anchor_within_the_bound`). Older pages: when the view reports the
  oldest held record in the body (`ChatView::at_oldest`, handed over each frame), the floor is set and the store has room for a
  page (fewer than `KEPT` held; a page joins only what fits), the owner asks `chat.history {upper: before(floor), limit: 20}` in its own slot (`paging`, apart
  from the snapshot's `reading`, and in the drawer's reads-in-flight set, which orphans it when the watch is replaced or a
  snapshot clears the older records); the reply is taken only while it equals that slot and its upper bound is still `before(floor)`; as many of its newest top-level
  records as fit in `KEPT` join below the floor, which falls to the oldest joined, or to the page's oldest while it had a `next`
  (`older_pages_join_below_the_floor_without_a_hole`, `a_page_is_taken_only_below_the_floor_it_was_asked_for_and_within_the_bound`).
  Paging is a condition: a refused page is asked again after `PACE` (30 s for `limited`; never for `stale_row`, `stale_mapping`
  or `unmapped`, until a link or row change: `a_page_refused_for_good_is_asked_again_only_after_a_link_change`), a page cut at
  Slack's plan ends it, and an empty page or snapshot that says more history exists keeps the floor and stops the paging until a
  replacing snapshot (`an_empty_page_with_more_history_stops_the_paging_and_says_so`; the daemon's dropped events can make one,
  and the window cannot move past it without a cursor). The title says which, or that the full store (`KEPT` held) hides older
  messages (`a_full_store_a_refused_page_and_a_hidden_history_are_told`). A
  `floor` (set by a snapshot that is not the whole channel, from its oldest reply when it holds no top-level record: `a_snapshot_of_only_thread_replies_still_sets_the_floor`; raised by the trim) bounds what is added: a `put` of a record not held
  and older than it is not added, the daemon's own rule for an edit below its set (`the_owner_holds_only_what_the_daemon_tracks`,
  `a_put_below_the_floor_is_refused_after_deletes_too`); a whole channel has no floor, so its first message is held
  (`the_first_message_of_an_empty_channel_is_held`). A watch reply that is not `complete`, arriving during a read, outdates it
  (`a_pending_watch_reply_during_a_read_outdates_it`); a gap with no last try asks at once (`a_gap_with_no_last_try_asks_at_once`). A read's reply is applied only while a read equal to it is in flight
  (`a_second_reply_to_one_read_is_not_applied`), and the reply of a read a loss outdated replaces nothing
  (`the_late_reply_of_a_stale_read_leaves_the_state_needed`); fe-net drops a queued watch or read when its connection ends, so
  none is written on a later connection ahead of the owner's new watch, except one queued during the next connection's hello
  (`net/CLAUDE.md`). `watch` with the host and target already watched is
  nothing, and with the same host and channel it sends the watch alone (the daemon's watch replaces the connection's earlier
  one), an unwatch only for another channel or host (`watching_again_sends_only_what_changes`). `chat.changed` for the watched channel puts records and, for a record held, keeps that it was deleted
  (`changed_events_put_and_delete_the_watched_channels_records`): the owner holds each record with its deleted flag as one pair (`records()` returns the pairs), keeping only the deleted record's identity, author, time and origin, and the view passes the flag to the projection, which shows the header and `(message deleted)` alone (`a_deleted_message_is_its_header_and_the_notice_alone`, `a_deleted_record_shows_as_deleted_through_the_drawer`, `an_anchor_on_a_deleted_message_passes_on_when_a_snapshot_drops_it`). A deleted record counts against `KEPT`, a snapshot holds no deleted record from its oldest up, though the deleted ones below an overlapping snapshot stay, a put of the same time brings the message back (`a_put_after_a_delete_brings_the_message_back`), and a delete of a record not held adds nothing (`a_delete_leaves_a_tombstone_in_place`).
- `stop` keeps the watch it ends when it holds records (its reads are given up all the same), trimmed to its newest
  `PARKED_RECORDS` (100, the daemon's own bound), with no anchor and the floor at the oldest kept
  (`a_parked_watch_is_trimmed_to_the_kept_records`), so a reader who had paged back loses the older pages on return: the owner keeps the
  last eight (`PARKED`), newest first, and a channel that held nothing parks nothing (`a_watch_that_held_nothing_parks_nothing`).
  The store is at most `PARKED` x `PARKED_RECORDS` x 32 KiB (chat's record bound, guarantee 3, which the daemon holds; the
  window's own decode would allow about 72 KiB), 25 MiB, whatever the channels hold (`the_parked_store_holds_eight_channels_of_their_newest_hundred`); a record is usually a few hundred bytes, which no test
  measures. A trim that removes records clears the word that Slack's plan hides older messages, so the next page is asked from
  the new floor and ends at the plan's real limit: records the plan has hidden since they were held (it moves with time) are
  lost to a trimmed return, and the title then says `your Slack plan hides older messages` as it does for a live watch. `parked_records` reads a parked watch's records with no watch for them: what a row that has come back draws at its
  first frame (the drawer's rule below). A `watch` of the same host and
  channel, for whichever row, takes up the parked one's records, floor and reach, and its word that Slack's plan hides older messages (a link change keeps that word too, `hidden_history_survives_a_switch_back`, `hidden_history_survives_a_links_return`), and begins as a recovery, as after a link's return
  (`Needed`), so a switch back draws what was held at the hub's answer while the channel is read again, and another channel
  never shows them (`row_channel_tests::a_switch_back_draws_the_channels_records_while_it_is_read_again`). Whether the
  snapshot reaches back to the held records is judged against the newest record held when the state was last whole
  (`Watch::reach`, none if it never was), never against what a recovery's own `chat.changed` puts have since raised the newest
  held to: those are not history, and no hole or missing floor results.
  `reach` is set when a whole state ends (a link change, a loss from `Complete`, a park), kept through any recovery that begins
  again (a link flap, a park and take-up) and taken by the snapshot.
  Tests: `a_put_between_the_take_up_and_the_snapshot_leaves_no_hole`, `a_put_between_a_links_return_and_the_snapshot_leaves_no_hole`,
  `two_link_flaps_with_a_put_between_leave_no_hole`, `two_switches_away_and_back_with_a_put_between_leave_no_hole`,
  `a_first_snapshot_with_a_put_during_its_read_keeps_a_floor`, `a_put_in_the_first_read_then_away_and_back_keeps_a_floor`,
  `puts_around_a_loss_in_the_first_recovery_leave_no_break`, `the_same_puts_away_and_back_leave_no_break`,
  `a_snapshot_takes_the_reach_it_was_judged_against`, `a_snapshot_reaching_back_to_a_parked_whole_state_keeps_what_it_held`,
  and `a_walk_over_three_channels_leaves_no_hole_and_a_floor_wherever_one_is_owed` (12,000 fixed seeds of 40 steps over three
  channels: row switches, link losses and returns, change events, lost messages, snapshots as of the read's send or its
  reply, refused reads and older pages, some of them `limited`; after every step the held records are the watched channel's, within the bounds, and
  in `Complete` one run ending at the channel's newest with a floor, or the word that Slack's plan hides older messages, wherever older history is owed).
  Limit: held records older than the snapshot's oldest stay, as the drawer keeps any older than its newest 100, so an edit or
  delete of one, and a parent's reply count and latest reply, made while its channel was parked do not reach the window for as
  long as the channel stays among the last eight; the manual says so.
  The parked records stay in memory when the drawer is hidden.
- A post is sent only when none waits for its reply (`a_post_is_sent_only_after_the_last_ones_reply`). One waiting when its link
  ends is `Unknown` (it may exist); one to a host that is not connected is never written and is `Refused(Unavailable)`
  (`a_post_is_unknown_only_when_it_may_exist`); a reply from another host answers nothing (`a_post_reply_from_another_host_answers_nothing`); each reply reads as it proves (`a_posts_outcome_reads_as_the_reply_proves`); a post fe-net refused locally (`ChatEvt::PostNotSent`, the connection's hello did not say the daemon posts plain text) was never written, so it reads as `Outdated` and frees the slot, and a notice for another post or from another host changes nothing (`a_post_not_sent_reads_as_outdated_and_frees_the_slot`). The
  owner sets the post in flight before State sends it, and `post` returns `None` both for a second post and a refused one.
- A status entry for another channel, a bare gap flag, or any status with nothing watched starts nothing
  (`a_status_entry_for_an_unwatched_channel_is_ignored`).
- The unsupported state is per host and clears when its link comes back (`the_unsupported_state_clears_when_the_connection_comes_back`).
`ChatDrawer` (`drawer/chat/drawer.rs`, State's `chat` field) privately holds the owner, a `RowChannel` and the reads in flight; the owner's
methods are `pub(super)`, so no other ui code can drop the requests they return. Rules:
- The window watches exactly the channel of the row the drawer shows, on that row's computer, while the chat is shown and
  nothing otherwise. The chat is shown when the drawer is Chat, or Help whose saved origin is Chat
  (`LayoutHelp::chat_shown`, `chat_is_shown_in_chat_and_in_help_opened_from_chat_only`); once the REPL opens over that Help the
  chat is not shown and the watch ends, though Help's saved origin survives, so a Help opened again over that REPL is watched
  while it shows. Each frame `tick_chat` asks `wanted_row` for the selected row's host and canonical id, never the slug, and
  does not resolve the selected row while the chat is hidden (`the_chat_follows_the_canonical_id_of_the_selected_slug`).
  The rest is pinned by `drawer::chat::row_channel_tests::the_watch_follows_the_shown_rows_channel_and_ends_with_it`.
- A row switched back to draws its channel's last records at its first frame, before its resolve is answered. `RowChannel` keeps
  each recent row's last `mapped` answer (channel, workspace and the names), keyed by host and row id, newest first, at most
  `REMEMBERED` of them, which is the owner's `PARKED` (one constant: a remembered row's records can still be parked); an answer
  that is not `mapped` for the row, a closed row (`ChatDrawer::retire`) and any change of the host's link drop its entry. A new
  wanted row with an entry on a connected host is unconfirmed (`RowChannel::unconfirmed`) until its resolve is answered, whatever
  the answer: `held_records` then reads the owner's parked records of the remembered channel, and the title names the channel, as
  `draft_target` gives it (the one the foot and a typed key use), with `reading…`, the workspace's name too
  (`row_channel_tests::the_title_names_the_channel_a_draft_is_typed_into_before_the_answer`). Nothing is sent for an unconfirmed
  channel, held by the owner's missing watch (so no watch, snapshot, older page, thread, picture request or open takes a channel
  from it: each takes the watched channel, `watch_for` or the owner's `target`), and by `may_post` (both posts, judging the row
  the key acts on, so a row the last frame did not follow posts nothing either:
  `open_tests::a_post_key_for_a_row_the_frame_has_not_followed_posts_nothing`) and `open`, which refuse by name while the row is
  unconfirmed, a draft carrying its own destination. The hub rechecks the row's mapping for every op that reaches Slack, a
  third check the window does not rely on. Typing is not held: the first frame draws the input rows, and a key begins or extends
  the row's draft in the channel drawn (`draft_target`); only the send waits
  (`open_tests::typing_at_the_first_frame_begins_the_draft_in_the_channel_drawn`, and
  `a_draft_typed_at_the_first_frame_posts_to_the_rows_target_once_the_same_channel_answers` for the post that follows). A draft keeps the channel it was begun in
  whatever the answer says, as for any row paired again with a draft held: its foot says `to <channel>`, and Enter sends it,
  where the hub refuses a post to a channel that is no longer the row's (`stale_mapping`, `stale_row`, `unmapped`), so the status
  line says `not posted: ` and the code's words, and the draft stays. Selecting another session and this one again does not
  change its channel; nothing but Backspace over the whole text clears it, for the chat has no discard key
  (`CHAT-DRAFT-HAS-NO-DISCARD` in the defects list). The state has no deadline of its own: it ends at the
  resolve's answer or a link change, and with the link up and no answer the old records stay drawn and the sends refused. The answer ends it: `mapped` to the same channel starts the watch, which takes the parked records up, `mapped`
  to another channel, `unmapped`, a refusal or the link's loss removes the drawn records at once (they stay parked under their
  own channel). `row_channel_tests::a_row_switched_back_to_draws_its_last_records_on_the_first_frame`,
  `an_answer_that_is_not_the_remembered_channel_removes_the_drawn_records`,
  `the_remembered_answers_are_bounded_and_keyed_by_host_and_row`, `open_tests::a_row_drawn_before_its_resolve_is_answered_sends_nothing_for_its_channel`.
  A seeded name stays for the same channel id while later answers carry none, so a channel renamed in Slack under a hub that never
  names it (a private channel its Slack app cannot read) keeps the old `#name` until the hub names it or the link changes, and the
  name retries do not run on such an arrival. More than `PARKED` rows visited in rotation never find their records (the least
  recently shown go first). What may be untrue: an edit, a delete or a message made while the row was away is missing until the snapshot is read again
  (the hub forgets a channel nobody watches, so each return costs one Slack read), and a row paired again while away shows its old
  channel for the debounce and one resolve round trip; the title's `reading…` says so, and the manual says it.
- `RowChannel` resolves a wanted row once, with `chat.resolve`, after it has stayed the same for `NAV_FIRE_DEBOUNCE` on a connected
  host (until then the frame pacer is marked dirty); no `Stand` outlives the wanted row or a link change (a row's remembered answer does, see the first-frame rule above), so showing Chat again resolves again. `RowChannel` keeps the last answer as a `Stand` (with `Unlisted` and `Offline` read from the wanted row and the links); `ChatDrawer::title` is ` chat · <channel> ` (or the tag form below) (the channel is `draft_target`'s: the watched one, or before the answer the remembered one; when the last answer carried `workspace_tag` the title is ` chat · <tag>:<channel without #> ` (`row_channel_tests::the_title_joins_the_workspace_tag_and_the_channel_with_a_colon`; the tag is cut like the name; an older daemon sends none and the older form stands), else ahead of the channel, ` <workspace> · ` when it carried `workspace_name`, which the daemon sends only while the hub serves more than one workspace, kept by `RowChannel` and drawn through `cell_row`, cut to 24 cells with a final `…` so the channel keeps its room, and nothing for an answer without it: `row_channel_tests::the_title_names_the_workspace_when_the_hub_does`, and `a_long_workspace_name_never_costs_the_channel_or_overruns_the_interior`, which also holds that `write_title` clamps every pane's title by cells and writes nothing past its interior; `#name` when an answer for the wanted row carried the watched channel's name, kept by `RowChannel` with the id it was for through later answers for that channel that carry none (a Slack app outside a private channel cannot read its name, and the person must still find the channel), drawn through `cell_row`, and the id otherwise: `row_channel_tests::the_title_names_the_channel_when_the_answer_did_and_says_the_id_otherwise`) and the words of the `Stand`, or for a mapped row of the owner's fill (`view_tests::every_outcome_has_a_state_a_next_action_and_words`, with each "asked again"); the words of a refusal code are wire's `ChatCode::text`, never the window's copy, except `unavailable`, which has the window's own words (not the hub; the hub's service not running); a target refused for good (`stale_row`, `stale_mapping`, `unmapped`) shows that text and is asked again only at a row or link change; a refusal that is neither the hub's nor the row's is asked again after `GAP_PACE`, its answer cleared meanwhile; a `mapped` answer with no name (the daemon looks the names up after its start, so a window can resolve first) is asked again 1, 3, 10 and 30 s after each such answer, four tries at most for a wanted row and a link (a row or link change starts them afresh, an answer with the name ends them), the answer standing meanwhile, so the watch and the title's id hold and only the title waits; `RowChannel::next_ask` names the instant of the next try and `ChatDrawer::next_ask` joins it with the owner's, so the window is woken for it (tests `row_channel_tests::a_mapped_answer_with_no_name_is_asked_again_until_a_name_comes_or_the_tries_end`, `the_title_shows_the_name_once_a_later_answer_carries_it`); an `unmapped` answer of the shown row is asked again `GAP_PACE` (a minute) after it, on the same `retry_at` and `next_ask`, the answer standing so the title keeps `no channel`, because a session's pairing of a project with no channel sends the window no event (it watches nothing for that row) and the minute is the most a person waits to see it; the ask is a read of the daemon's memory and runs only while the chat is shown (the tick runs only then), and a row with a channel, an `unconfigured` hub and a refusal are not asked on it (`row_channel_tests::an_unmapped_row_is_asked_again_each_minute_and_its_title_holds`). The answer for the row
  still wanted decides its watch: `mapped` watches it (a second one is nothing, the owner takes the same target twice as
  nothing); anything else (`unmapped`, `invalid`, a refusal, an old daemon) ends the watch, so a channel the daemon no longer
  maps is not asked for again. An answer for a row no longer wanted is nothing. A row that changed or went ends the old watch at once, with the owner's `stop` (which parks it) and one `chat.unwatch`. A link coming
  up resolves the row again; a link going down resolves nothing (the row's state is reset then, which no test
  observes).
- Every `chat.history` goes through the set of reads in flight, per host. A read equal to one in flight waits, and goes when that
  one is answered (`a_read_from_before_a_rewatch_never_fills_the_new_watch`). A read whose reader gave it up stays as an
  orphan and its reply is dropped; a read still held when its reader gives it up is cancelled, never sent
  (`a_held_read_given_up_is_cancelled_and_never_sent`). The give-up is decided in one place, `owner_outs`, which compares the
  owner's read before and after each call it makes, so a watch stopped by hiding the chat (the first test), ended by a
  non-`mapped` answer or replaced by a `mapped` answer for another channel
  (`an_answer_that_ends_or_replaces_the_watch_orphans_its_read`) all give their read up the same way. A host's link change clears that host's set,
  since no reply comes for what its end dropped (`a_link_change_clears_the_reads_in_flight`; another host's reads
  stay, `another_hosts_link_change_keeps_this_hosts_reads_in_flight`), and, for the host whose channel is watched, is a
  give-up too: it cancels that host's held read, which never goes out later
  (`a_link_change_cancels_that_hosts_held_read`). A read the owner still holds
  is kept when a frame passes (`a_frame_during_the_read_keeps_it`). Limit: fe-net's
  exception (a request sent before the window has drained a link change can be written on the next connection) lets the
  clear admit an equal read beside it, and the earlier reply can then fill the new watch; the fix belongs to fe-net. A read held behind an orphan whose reply never comes waits until a link change; the daemon answers
  every history request but an admission hung on the shared home, which would hang a fresh read too.

- One modal slot (`ChatDrawer::modal`, a `Modal` holding the Connect step or the channel picker): whichever it holds, the
  drawer parks the channel's view behind it (`open_modal`, `close_modal`: the body holds no record, no compose foot shows,
  the owner holds no anchor), draws its title and `Body` through the chrome's one body path, with the `Body`'s pinned line
  (a screen's keys) held at the foot while the rest scrolls by the modal's own offset: over a modal, `ChatDrawer::scroll`
  (PageUp, PageDown, the wheel, Alt+Up and Alt+Down) moves the body, a third of its rows for a page and one for a line,
  over `smooth_scroll_ms` (`scroll_modal`, spent each frame in `layout`, bounded by what the chrome found the body to hold,
  `set_body_end`), and while rows remain below, `Body::rows` says `PageDown for more` in the row above the pinned line
  (or in the last row, with none); the picker also keeps its cursor in view. It ends it,
  dropping what it holds, at a row change, a hidden drawer (`hide`, which Help over Chat is too) and a link change of its
  host, by one rule (`connect_tests::a_modal_screen_ends_at_a_row_change_a_hidden_drawer_and_a_link_change`,
  `the_connect_step_parks_the_channels_records`, `the_keys_stay_in_view_and_the_screen_scrolls_in_a_small_drawer`). The
  hint bar goes quiet under either (`help::Context::chat_picking`), the screen naming its own keys.
- The drawer's words (CHAT-DRAWER-WORDS): every string a person reads in the Chat drawer is plain to a reader who has never seen the code. A project word does not reach the screen: the hub is the computer's name (`row_channel::computer`: `this computer` for the window's own, the host's name otherwise, `the computer that runs your sessions` where a line has no host, the manual's name for it), a token is a `Slack code` except where the person must find a field Slack names, which keeps Slack's name in quotes (`"User OAuth Token"`, `"Bot User OAuth Token"`, `"App-Level Token"`), and what the person makes in Slack is `your Slack app`, defined as `(the bot that reads the channel and posts for your agents)` at its first use on a screen (`connect::APP`, the picker's head) and named plainly after. A pointer names its place and is true: the manual page is quoted by its sidebar title, `Setting up Slack`, and the route is Help (F1), then Enter on `Choose channel` (`chat.setup`), which `help::manual_url` maps to that page (`help_tests::enter_on_the_chat_setup_action_opens_the_setup_page`); the log is the log of Ship of Tools' service on the named computer, found by running `sotd log-path` in a terminal there (the window cannot know another computer's folder); `settings.toml` under `[chat]`; the computer where the chat runs, `the \`hub =\` line of hosts.toml`, because the window does not know its name. The message badges say who wrote the message: `APP` (Slack's own word), `AGENT`; a message of the legacy `drawer` origin shows none, as a person's own post. Wire's `ChatCode::text` words are shown here and printed by `sot-fe chat post`, so they hold no project word either: a row is `the session`, its folder `the project's folder` (the label a row's post carries in Slack, `<handle> (row via Ship of Tools)`, keeps `row`, since the read-back takes a post's origin and name from it). The first screen glosses the codes once at their first mention, `three Slack codes (Slack calls them tokens)`, the one place the word appears, kept by the table below. One table test holds the rule: `connect_tests::no_project_word_reaches_a_screen` renders every code's text, every `Stand`, every Connect screen and refusal, the picker and its failures, each post outcome and the hints, a channel the connected app cannot read and its picker, and the connected screen's channels the app is not in, and fails on `hub`, `daemon`, `token`, `row`, `leg`, `capsule`, `sotd` or `drawer` outside a short list of Slack's own names and the file and command a person types, with no text spared, and on the phrase `runs your agents` anywhere (each of its words is true elsewhere: `your agents` post through your Slack app). The tests pin each string (`connect_tests`, `picker_tests`, `view_tests`, `compose_tests`, `open_tests`, `thread_tests`, `protocol::ops::chat_tests::every_code_has_its_one_text`); the older computer's picker line is `picker_tests::the_picker_says_the_one_connected_workspace_and_that_another_cannot_be_added_yet`, and the several-workspace screens are in the table test too (one, two and none running, the refused list and pair, each failed workspace's lead and the named connection). The words of a post refused `no_user_token` (`ChatCode::NoUserToken`) name the picker's last entry by both of its names, `Connect a Slack workspace` and, for an older computer's daemon, `Connect Slack again`, since wire's text cannot know which daemon the window faces (`picker_tests::the_refused_posts_words_name_the_last_entry_the_picker_shows`).
- The Connect step (`drawer/chat/connect.rs`): a shown row whose hub answers `unconfigured` gets the step in the modal slot
  (in place of a picker), and so does `Connect a Slack workspace` (`Connect Slack again` from an older computer's daemon), last in the picker over an empty filter (alone under a list
  that failed); one screen at a time, as the setup guide shows them: the start (`not_connected`, `start_failed`, a later
  reason), the refused tokens' screen (`tokens_refused`), the wrong app's screen (`wrong_app`: the chat stopped
  because its App-Level Token is another Slack app's, and would have received that app's messages; it names
  the person's app and says to copy its three Slack codes again) or the post-as-you screen (brought by a person's post the hub refused `no_user_token`, never by `chat.resolve`: the hub
  holds no token that posts as the person, or Slack stopped accepting it; titled `post as you`, a step a person leaves, never
  one another answer ends; it asks `chat.workspaces` once, and when the post's workspace runs and its entry carries
  `app_id`, the screen says first to keep that Slack app, with the name Slack calls it (`(Slack calls it <name>)`) when the entry has `app_name`, to
  open its page with Enter (`https://api.slack.com/apps/<app_id>/oauth`, an id of letters and digits only), add the
  permissions to post as you and install it again (step 2 shows how), and not to make a new Slack app, which would be in
  none of the private channels, Left making one only if that app is gone; without it (before the answer, from an older
  hub, or a start whose `bots.info` failed) Enter opens the list of Slack apps, the screen names `slack_app_name`, and says
  to look there for the Slack app the person connected this workspace with before, whatever its name, and to make a new one only if there is none, for the same
  reason; on both the why follows the action and the keys say Left makes a new Slack app; at 60 cells by 12 rows the
  action is the first row: `connect_tests::the_post_as_you_screen_names_the_connected_slack_app_to_keep`; the `/oauth`
  address is from Slack's documentation and unseen: check it at a person's first use), steps 1 to 3 with Left and Right between them (step 2
  takes the user token and the bot token from one page, step 3 the app-level token, whose words say to copy it from the
  same app as step 2's two), connecting, connected. The labels of
  Slack's OAuth page that step 2 and its hint name (a User OAuth Token beside the Bot User OAuth Token, User Token Scopes,
  Add an OAuth Scope, Reinstall to Workspace) are from Slack's documentation and unseen: check them at the first real connect. The app is named `slack_app_name(login)`, the login read once per process by exact name (`USER`, or
  `USERNAME` on Windows; `connect::login`, which `tick_chat` hands the drawer). Every line inviting a workspace's Slack app
  (the body of a channel it cannot read, the picker's head and its refusals, the connected screen) names it as the hub's
  last `chat.workspaces` answer does, Slack's name for that app's bot (`app_name`), and `slack_app_name(login)` only when
  the answer names none: the drawer keeps each host's last answer whatever asked it, dropped at a link change, and asks
  once per link for a channel its Slack app cannot read (`ChatDrawer::app_name`, `Picker::invite_app`;
  `connect_tests::the_unreadable_channels_invite_names_the_slack_app_the_hub_names`,
  `picker_tests::the_pickers_invites_name_the_slack_app_the_hub_names`). Enter on the start opens `slack_app_url` of that name through `browser_open::open_page`, and Primary+c on step 1
  copies its manifest; on the refused tokens' screen, the wrong app's screen and the post-as-you screen Enter opens Slack's list of apps (the post-as-you screen's app's own page when its id is known) and goes to step 2, and Left the manifest page (step 1). While
  the step shows, `connect_key` (through `connect_action`, which the native witness runs) takes every key in the drawer
  before the picker and the name prompt: PageUp and PageDown scroll, Left, Right and the copy chord are the step's, and
  Enter, Escape and paste are read by the prompts' one machine (`prompt_step`), so a paste is a token and nothing else:
  trimmed, `xoxb-` is the bot token, `xoxp-` the user token and `xapp-` the app-level token (in any order, at any screen before connecting; step 2 moves to step 3 once its two are held),
  anything else is dropped unshown with the status line's words; `ChatDrawer::edit` refuses a draft while the step shows.
  A token is held as a `ChatToken` and drawn as its prefix and its length alone. With all three held, one `chat.connect` goes to
  the row's host. One connect is in flight at a time, held by the drawer (`connect_sent`), so Escape while connecting
  (whose keys line says the check goes on) and a step begun since never send a second until its reply, and a reply only
  ever acts on the step that is connecting. A refused token (`bot_token_refused`, `user_token_refused`, `app_token_refused`) returns to its step
  with Slack's words and keeps the others. A set the hub refused `mixed_apps` (its App-Level Token is another Slack app's
  than its bot token's, and the hub wrote nothing: chat guarantee 34) returns to step 3 with the App-Level Token dropped
  and the other two kept (`Connect::mixed`, until an App-Level Token is pasted): the step leads with `Not connected:` and
  the wire's words (`ChatCode::MixedApps`'s text, which names the App-Level Token as the odd code and says that all
  three codes must come from one Slack app), then what to do (copy the App-Level Token again from the same Slack app
  as step 2's two, or, if step 2's two came from the wrong Slack app, press Left, paste the right two there, then paste
  this one again) and Slack's five steps; with the step closed while the hub checked, the status line says `Slack not
  connected:`, the wire's words, and where to paste the three codes of one Slack app (the channel list's `Connect a
  Slack workspace`; `drawer::mixed_words`). At 60 cells by 12
  rows the wire's words and what to do are the first rows and the keys are in view
  (`connect_tests::a_set_of_two_slack_apps_codes_goes_back_to_the_app_level_token_with_the_other_two_kept`). Any other
  reply but `other_app` drops all three (a refusal shows its words on the first screen);
  `ConnectUnknown` ends a connecting step with a status line; a connect fe-net could not queue reads as `unavailable`
  (`never_written`). Any reply but `other_app` resolves the row again at once. A connect refused `other_app`
  (CHAT-CONNECT-MAKES-A-NEW-APP; `ChatEvt::OtherApp`: the tokens are another Slack app's than the one their workspace is
  connected to now, or Slack did not tell whose they are, and nothing was saved) brings the connecting step the other
  Slack app's screen, the three tokens kept, titled `a different Slack app` (with the step closed while it connected,
  the status line says nothing changed and how to decide, `drawer::not_replaced_words`). The screen has two forms, by the
  hub's `new_app_known`. **Told to be another app's:** its first rows say that these Slack codes belong to a different
  Slack app than `<name>, the Slack app connected to <workspace> now` (the name Slack calls that app when the hub gave
  one, else `the Slack app connected to <workspace> now`); that
  to keep everything as it is the person presses Enter and pastes the connected app's codes instead; and that the new
  Slack app is in no channel yet, so each project's channel shows nothing until someone invites the new Slack app to it
  in Slack, and that the next screen names each channel and what to type (no app is named to invite here: this flow
  names every app it makes alike, so a name could be the connected app's); then what Enter opens (`the page of <name>`, or of `the Slack app connected now`, never `that Slack app's`, which after
  two sentences on the new app would read as the new one) and the key that connects the new app anyway. Enter, the key a hurried person presses, replaces nothing: it opens the connected app's
  page (`/oauth` by the hub's `app_id`, else the list of apps) and goes to step 2 with the three tokens dropped (`not
  pasted yet`), steps 2 and 3 naming the connected app as the one to click and to copy from (`<name>, the Slack app
  connected now`; `Copy it from <name>, the same Slack app as the two codes of step 2`) rather than `slack_app_name`,
  which is the new app's in this flow; a token pasted over the screen does the same, and is held. **Not told** (Slack
  did not say whose the tokens are, or which app runs, at that connect): the screen is one paragraph, that Ship of Tools
  could not tell whether these Slack codes belong to the Slack app connected to the workspace now (named when the hub
  gave a name) because Slack did not say; that Enter asks Slack again, which is true of each thing the hub could not
  tell, since the hub asks Slack again for the tokens' two apps and, when it never learned it, for the running app
  (chat guarantee 31); and that, if the screen comes back and the codes were copied from that Slack app's own page,
  the other key connects them, with what that costs if they are a new Slack app's. Enter there sends the same three tokens again with no `replace_app` (the
  hub's answer decides: connected, the question in either form, or a refused code), nothing dropped and nothing
  remembered, and no step then names the connected app; a token pasted over the screen takes its place among the three,
  which are sent again the same way. In both forms `chat.thread_open`'s key, named by its default binding's label with
  the flow's word for it (`→ (Right)` in the keys, `→ (the Right arrow key)` in the words), sends one `chat.connect` of
  the three held with `replace_app` (once: the step is connecting), after which the flow is any connect's (the connected
  screen, the channels the new app cannot read first); Left does nothing; Escape closes. The step remembers no token it
  was asked about and refuses no paste: the hub writes no set of two Slack apps' codes (chat guarantee 34), so every way
  to such a set (a paste of the new app's App-Level Token, still on the clipboard, over the question screen, after its
  Enter, or in a step opened again after Escape, a change of session or a lost link, beside the connected app's two)
  sends it once and shows the hub's `mixed_apps` on step 3. At 60 cells by 12 rows each form's whole first paragraph is
  above the pinned keys, each key whole on its own row
  (`connect_tests::the_other_slack_apps_screen_says_whose_codes_these_are_and_how_to_keep_everything`,
  `the_question_screens_name_no_slack_app_to_invite`,
  `the_screen_says_when_ship_of_tools_could_not_tell_whose_codes_these_are`,
  `the_other_slack_apps_keys_keep_the_codes_or_connect_anyway_once`,
  `every_way_to_a_mixed_set_sends_it_once_and_shows_the_hubs_refusal`,
  `the_drawer_gives_the_other_slack_app_to_its_connecting_step`; in the table test). Limits: the
  label is the default binding's, as the compose hint's chord is, whatever the key is rebound to, and the flow's other
  screens name the same key `Right` (and its pair `Left`) with no arrow; a token Slack refuses
  after the person chose to connect anyway sends them back to its step, and the next connect, which does not say
  `replace_app`, is asked about again when its tokens are the new app's, and refused `mixed_apps` when the connected
  app's bot token was pasted beside the new app's App-Level Token; while Slack tells the hub nothing of one of the apps at each ask (an outage, a `hello` that names no app, a chat
  still starting), Enter's ask brings the same screen, whose words then say to use the other key for codes copied
  from the connected app's own page; an earlier connect still unanswered makes a key say to wait for its answer,
  with no time named, since the hub's reply can take 105 s and its lock's wait (chat guarantee 31) and the window sets
  no timer on it (it waits until the reply or its link's end); at 60 cells step 3's keys wrap onto a second row where the
  paste chord is `Ctrl+v`. Another answer for the row ends a step begun from
  `unconfigured` while the person is still pasting, never one connecting or connected, nor one a person asked for. Enter on
  the connected screen opens the picker once the row has resolved again, on the workspace the connect made when it runs
  (`open_picker_at`), and while the row resolves says to wait; a row whose own workspace still failed after another was
  connected (in the step, or from the moved-to list's `Connect a Slack workspace`) gets the moved-to list on the one just
  connected, and any other stand gets the step back (`connecting_another_workspace_from_a_failed_row_opens_its_list`); that screen names the workspace by the reply's `name`, its ID when it
  has none. The reply says nothing of the channels the Slack app connected can read: the screen asks `chat.workspaces` at
  once and each second after (`UNREAD_PACE`), at most 12 times (`UNREAD_ASKS`, past the hub's 10 s), until the connected
  workspace's entry carries `unread`, waking the window for each (`Connect::next_ask`); a known list (empty or not) and an
  older hub's answer each end the asks at once (`the_connected_screens_asks_end_with_a_known_list_or_an_older_hub`).
  Until it is known the screen says it is checking which of the projects' channels the Slack app can read, and neither its
  words nor its keys (`Enter  open the channel list`) offer to choose this project's channel, since a person who did
  would lose the channel the connect exists to keep; asks that end with no list (a read cut off, a rate limit, an older
  hub) say that it could not check and, for a project whose panel shows nothing, to open its channel in Slack and type
  `/invite @<app>`, with the same keys. An `unread` of none adds that the other projects keep the channels they have, with
  its own keys (`Enter  choose this project's channel in <workspace>`); one that names channels leads the screen with them
  (`#name`, else `the channel with ID <ID>` with the address `app.slack.com/client/<workspace>/<ID>` that opens it, since
  Slack's search does not find a channel by its ID), that the projects that use them show nothing, the invite that keeps
  them, naming the Slack app as the entry does, and not to choose another channel here (`unread_words`), the connection's
  words after, and its keys say `Enter  open the channel list`; at 60 cells by 12 rows one channel's words and invite are
  whole in view (`connect_tests::the_connected_screen_names_the_channels_the_new_slack_app_is_not_in`, which holds the
  checking and could-not-check forms too). Limits, unpinned: that
  `next_ask` wakes an idle window for these asks (the window's wait reads it as it reads the owner's), that a link change
  ends the drawer's once-per-link ask, and how these screens draw in a real window (their rows are counted by
  `Body::lines`, not from a drawn panel). **A row whose workspace failed** (`unconfigured` naming the mapped row's `workspace`, kept by
  `RowChannel::workspace`): the step leads its first screen with which workspace and why (`This project's channel is in the
  Slack workspace <name>, whose connection failed.`, or `which Ship of Tools on <c> is not connected to`, or with the
  log pointer for a start that failed), asks `chat.workspaces` once to learn that workspace's name and whether another
  runs, and while another does, `chat.setup` (`Primary+Shift+k`, taken inside `connect_action` with the step's other keys,
  not held) opens the channel list of the running workspaces in the step's place (`Asks::away`); that picker stays over the
  row's `unconfigured` stand, a pick there pairs the project in the workspace of the picked row, and Escape gives the step back
  (`a_failed_workspaces_step_names_it_and_its_chord_opens_another_workspaces_list`,
  `a_failed_workspaces_lead_says_why_and_the_chord_needs_another_running`,
  `the_connected_screen_names_the_workspace_and_opens_its_list`, and the native fixture through the real bindings). A
  service that ends while the drawer watches (a token Slack refused, an app-level token of another app) brings the step:
  a `chat.status` whose service is not running, and a watch refused `unavailable`, make the shown row resolve again on the
  next frame, once per event, its answer standing meanwhile so the title and the watch hold (`RowChannel::check_again`,
  in `ChatDrawer::on_evt`; `row_channel_tests::a_service_that_stops_while_watched_resolves_the_row_again`), and its
  `unconfigured` answer begins the step. Tests
  in `drawer/chat/connect_tests.rs`: `the_connect_step_says_each_reason_and_its_next_action` (screen 8's first frame names
  the app with the login), `the_wrong_app_screen_names_the_app_and_opens_the_apps`, `left_and_right_move_between_steps_and_the_refused_screen_opens_its_pages`,
  `a_pasted_token_is_never_drawn` (the title, body and compose rows after each paste),
  `a_paste_in_the_connect_step_never_reaches_the_draft` (with a draft begun while the row was mapped),
  `all_three_tokens_go_in_one_request_and_none_is_kept_once_connected`,
  `step_two_takes_the_user_and_bot_tokens_in_either_order_and_one_connect_carries_all_three`,
  `a_refused_user_token_returns_to_step_two_and_keeps_the_others`,
  `a_hub_that_holds_no_user_token_shows_post_as_you_and_enter_opens_the_apps`,
  `a_post_refused_for_no_user_token_brings_the_post_as_you_screen_and_keeps_the_draft` (a post the hub refuses `no_user_token` opens the step for the row shown, and resolves nothing again;
  the draft is kept), `the_hint_says_whether_the_post_goes_out_as_the_person_or_as_the_app_by_the_hello` (`compose_tests.rs`: the hello's word comes in
  with the link, `ChatDrawer::on_connection(host, up, posts_as_person)`, and goes with it; the hint says the person's on a hub whose
  hello says `posts_as_person`, the app's on one whose hello does not, and nothing of the daemon with no hello read; the native
  fixture reads it back through the window's own event route), `the_foot_explains_until_the_first_proved_post` (the foot of an empty draft with no destination is always the one-row prompt; the explanation under it, how a post appears and the chord that changes the channel, shows only while `ChatDrawer::posted_before` is false, which `settle` sets with the proof that clears the draft, a file's share included, and a refusal or an unknown outcome leaves false), `the_too_old_warning_still_shows_after_a_post` (an older daemon's warning is not an explanation and shows always), `the_first_post_is_kept_and_a_new_window_reads_it` (the fact is the computer's, never a project's or a workspace's: `State::keep_chat_posted` writes `chat_posted = true` into the per-host state file `persist::resume` owns, beside the keys it holds, by the temp file and rename the file's every save uses (once per computer, never on a move or a resize, so no flush: a record lost to a crash shows the explanation once more), and `apply_startup_chat_posted` reads it at the next start; a full save keeps the key the file holds, so no window's move or font-scale key erases it, whichever window posted first (`a_full_save_keeps_the_first_posts_record`); a file that cannot be read or written is logged, never stops a post or loses a draft, and at worst the explanation shows again at the next start; harness runs neither read nor write it (`the_first_post_is_recorded_and_read_by_a_real_window_only`), and a value that is not `true` is no post (`a_chat_posted_value_that_is_not_true_is_no_post`); limit, unpinned: the one call in `State::with_chat` that hands the drawer's proof to `keep_chat_posted`, and the two one-line `State` methods over `resume`'s pure functions, since a `State` exists only in a native window), and the key names in the whole window write a letter key lowercase after its modifier (`Ctrl+Shift+k`, `Cmd+c`; named keys keep their form), which `Chord::label` does for every pane's hint border and the Help list and `no_key_name_in_the_window_has_a_capital_letter_key` holds over every default's label, every action's words and every string literal of the frontend's product source, with `the_capital_key_rule_finds_a_planted_capital` for the rule itself and `no_project_word_reaches_a_screen` over the Chat screens' words, which `no_project_word_reaches_a_screen` holds with `the_capital_key_rule_finds_a_planted_capital`,
  `a_late_refusal_never_opens_over_another_row_or_replaces_a_step_holding_a_token`,
  `every_end_of_a_connect_frees_the_slot_and_a_refusal_keeps_the_other_token_through_the_next_frames` (a reply of each
  kind, `ConnectUnknown`, `never_written` and a link drop, each then ticked, and a fresh step's two pastes sent),
  `a_clipped_screen_says_there_is_more_and_every_scroll_moves_it`, `a_paste_that_is_no_slack_token_is_dropped_unshown`,
  `enter_opens_the_page_until_both_tokens_are_held_then_connects_once`, `a_refused_token_goes_back_to_its_step_and_the_other_is_kept`,
  `an_older_connects_reply_never_acts_on_a_newer_step`, `a_connect_reply_resolves_the_row_again_and_enter_then_opens_the_picker`,
  and the native fixture `a_paste_in_the_connect_step_is_a_token_and_never_the_draft` (Ctrl+v through the window's
  clipboard and the real bindings, a draft kept, one connect). Limits: `drawer_pane_key`'s own first line is read, not run
  (a winit `KeyEvent` cannot be built outside the event loop; the witness routes as it does); an older daemon's connect
  reply has no name, and its connected screen names the workspace by its ID; a held token is not zeroed when dropped, and stays on the
  OS clipboard until something else is copied.
- The pictures owner (`ChatPictures`, `drawer/chat/pictures.rs`, fields private, held by the drawer): each frame's `layout`
  hands it the files of the records the view placed (`ChatView::placed_times`), under the watch of the row the frame follows
  (a modal screen or a hidden drawer places none). It keys a picture by host, workspace, channel and file id, and asks
  `chat.file {variant: thumb}` for the picture files (`ChatFile::is_picture`, wire's `PICTURE_MIMES`; the first `MAX_HELD`
  a frame places) of the last placement only (`only_the_last_placement_is_asked_so_a_hidden_drawer_asks_nothing`), from
  `tick` and after each reply, one in flight per host, none on a host that is down or whose daemon does not know the op,
  and never one held, refused or in flight (`pictures_tests::at_most_one_thumbnail_is_asked_per_host_and_none_twice`).
  One in flight per host keeps one of the daemon's two transfer permits (chat guarantee 32) free for a row's
  `sot-fe chat post --file` while one window loads pictures; two windows loading from one hub can still hold both.
  A reply is taken only for a request in flight (`a_reply_for_a_picture_not_in_flight_changes_nothing`) and decoded on the
  UI thread once, under `image::Limits` (sides at most 2048, checked before any pixel buffer, and 32 MiB for what the
  decoder allocates through them, an ICC profile's chunk included), as one of the formats of `PICTURE_MIMES` by its own bytes
  (`every_picture_type_is_a_format_the_decoder_reads`), held downscaled to 360 px on its long side; one that fails any of
  it is refused (`a_thumbnail_past_its_bounds_is_never_decoded_whole`, with an 8 x 8 PNG whose profile inflates to 400 MiB,
  which costs no more than one past the bound by a little). A header read under the image crate's default limits is a
  lint error (`rust/clippy.toml`'s image group: `ImageReader::into_dimensions`, `image::image_dimensions`), the
  deterministic pin of the one pass. Limit: a lossless WebP's prefix-code tables are built by the WebP decoder outside
  `Limits`, so its cost is set by the thumbnail's `MAX_THUMB` alone: about 100 MB and 70 ms on the UI thread for a hostile
  256 KiB file (measured in a release build, held as a 16 x 16 picture), one decode at a time per host, never kept. Lossless
  WebP stays among the four: refusing it would turn an ordinary format into an empty tile to remove a bounded spike. The decode runs under `catch_unwind`: a decoder's panic is a
  refusal of that file, never the window's end (`a_decoder_panic_is_a_final_refusal_and_never_the_windows_end`, through a
  seam). At most 64 are held or wanted apart from those in flight; past it the least recently placed leaves first, and
  placed again it is asked again (`the_least_recently_placed_leaves_past_64`). Refusals (the plan's D12):
  `not_an_image`, `too_large`, `bad_request` and a failed decode are final for the window session, a link change and
  any pressure on the 64 included: a refused file is kept as its key and one flag, in its own set of at most `MAX_FINAL` (1024),
  the oldest forgotten past it (`a_final_refusal_stays_final_past_64_and_the_refusals_have_their_own_bound`).
  `failed` (Slack may have made no thumbnail yet), and any code not named here, is asked again 5 s later at most three
  times; then it is refused, and when its record said Slack had no thumbnail, asked again once its record's edit reaches
  the view with one; no other change of the record asks again
  (`a_file_whose_retries_ran_out_is_asked_again_when_its_record_gets_a_thumbnail`).
  Limit: whether Slack sends an edit when a thumbnail appears is unmeasured (the plan's LP6), so a figure whose thumbnail
  takes longer than 15 s may stay an empty tile for the window session. `busy` and `unavailable` on the owner's `PACE`;
  `limited` after `LIMITED_PACE` (30 s: the refusal carries no wait); an unsupported answer stops that host until its link
  changes (`a_refusal_is_final_or_asked_again_by_its_code`). A link change makes that host's requests in flight wanted
  again, asked once the link is up, another host's left alone; a request State could not queue reads as `unavailable`
  (`never_written`) (`a_link_change_asks_again_what_was_in_flight`, through the drawer). `ChatDrawer::next_ask` joins the earliest ask owed
  (`ChatPictures::next_ask`: a wanted picture of the last placement on a connected host with room in flight, `None` otherwise,
  so a host with one in flight owes no wake) to the idle loop's deadlines, so a placement's asks and a retry's go without
  waiting for input. Limits: a request whose reply
  never comes on a link that stays up holds its host's slot until the link changes; the drawer's three owners each keep
  the connected hosts (`docs/defects.md`, CHAT-LINKS-THRICE).
  Each held picture also holds its texture (`Picture`, a `Quad`), made by the frame that first draws it
  (`ChatPictures::draw`, from `ChatDrawer::paint_thumbs`) and gone with its entry; a texture the GPU refuses is not tried
  again (`a_thumbnail_arriving_moves_nothing` counts the attempts); the decoded pixels are held only until that first draw, which
  takes them, so a drawn picture holds its size and its texture alone.
- Opening a picture (the plan's D10, `drawer/chat/pictures.rs` and `drawer.rs`): a left press on a tile is kept
  (`ChatDrawer::press_tile`, from `State::press_chat` after the press, which selected nothing: the band holds no text) and
  its release on that tile within `CLICK_SLOP_PX` opens it (`release_tile`, from `State::release_chat`), so a drag that
  starts on a tile opens nothing (`open_tests::a_drag_that_starts_on_a_tile_opens_nothing`); `chat.open_image` (`Primary+o`,
  Chat scope) opens the marked message's first picture, never a deleted one's
  (`a_press_on_a_tile_opens_that_file_and_selects_nothing`, `the_key_opens_the_marked_messages_first_image`). Only a file
  of the watched channel of the row the frame follows opens. The owner keeps the one file wanted, a newer open replacing it,
  and one `chat.file {variant: original}` in flight; it counts against its host's one transfer, so it waits for a thumbnail
  in flight and no thumbnail goes beside it, and a reply for a file no longer wanted is dropped
  (`one_open_is_in_flight_and_a_late_reply_is_dropped`). The status line says `opening the picture…` at the ask and
  `picture shown in the preview` at the install. An open on a host whose link is down or whose daemon answered `Unsupported`
  is refused with words and nothing is kept; a link change gives up the original in flight and the one wanted, with words,
  and neither is asked again by itself (`an_open_on_a_link_that_is_down_or_an_old_hub_says_so_and_is_never_sent_later`; at
  State, the native fixture below). A row change gives the wanted file up. The original (at most `MAX_CHAT_FILE`, 16 MiB)
  is never decoded in the window's process: `take_opened` hands its bytes as they came to `State::draw_chat_picture`, which
  advances the preview's request generation (so a preview reply in flight is stale while the child works) and submits one
  `Ask::Picture { cap }` job (`svg_wire`, the GPU's texture side as `cap`) to the drawing worker under
  `CHAT_PICTURE_KEY`, tagged with the pane's source generation. The worker's bounded child (`svg_child`: its heap cap, CPU
  bound, wall, one worker, kill-on-close; the SVG draws' `SVG_BOUNDS`) decodes it under the image crate's default
  `Limits`, as one of `PICTURE_MIMES` by its own bytes, fits it to its aspect with no side past `cap` and at most
  `MAX_RASTER_PIXELS` (16 Mpx), and answers PNG (`REPLY_PNG`: its size, then at most `MAX_PICTURE_PNG` bytes); the runner
  takes that reply only for a picture ask and within it (`Ask::accepts`), and a picture ask only that reply. The frame's
  upkeep routes the outcome (`settle_frame`) to `State::settle_chat_picture`: a PNG whose header is the size its reply
  named (`is_png_of`) is installed; a child that ended at a bound or crashed, a refusal, or a reply that is not what was
  asked is `picture not opened: ...` on the status line, the window and the shown preview unchanged; a job the pane moved
  on from (`Stale`) says so. Tests, the child made to fail on purpose and ordinary pictures only: in the `svg_child`
  target `an_ordinary_picture_comes_back_as_png_within_its_ask` (a PNG and JPEGs the image crate encodes, kept, fitted
  under a cap and past 16 Mpx, and text refused) and `a_picture_child_that_fails_on_purpose_is_refused_in_words` (stand-ins
  that exit, outlast the wall, or answer pixels, a size past the cap or a length past the bound); and the native fixture
  below, through the real child and through stand-ins. Cost of an ordinary 40-megapixel JPEG (measured 2026-11-17 in release
  on one Linux computer): about 520 ms in the child (its start, the decode, the fit to 5016 x 3344 and the PNG encode, 22 MB),
  off the UI thread; then the window decodes that PNG (about 80 ms) and uploads it, and its bytes stay in the installed
  source and the row's parked view, as any preview's do. A picture ask is neither counted as one of the pane's generation's two
  strikes nor refused by them (`svg_draws`, `a_picture_ask_neither_strikes_nor_is_refused_by_the_panes_strikes`). Each original
  handed on is the child's job of a number under `CHAT_PICTURE_KEY`, and only the newest number's outcome is settled, an
  older one's dropped unsaid, so a picture opened while another is with the child is the one shown (the native fixture,
  red when every outcome is settled). Limits: an open the
  child refuses leaves a preview reply it outdated dropped, so the pane keeps what it showed while the fired target is the
  cursored file. State installs the picture only while
  its row is the one the chat shows (`take_opened`, `with_chat`), through `State::install_chat_picture`: `issue_preview`
  advances the generation, so a preview reply in flight is stale, never `forget_fired`, so the fired target stays, and
  `install_preview_reply` installs the bytes with no node (`InkLayer::install_preview` hides the canvas). Every reader that
  acts on what is shown reads `State::shown_target`, the fired target unless the pane shows bytes with no node: the visible
  region (the crop and its paste to the agent, fe-state, the saved view's record and restore), the scale prompt, the title,
  the caption, the editor and the page re-raster; so over a chat picture they act on nothing, while the refetches (a
  reconnect, a `preview.changed`, a page turn) and a reply's own match read `PreviewRequests::refetch_target`, the name that
  says it is not what is shown. A cursor move, a switch to another row or a
  `preview.changed` for the fired node shows a file again. The native fixture
  `a_chats_pictures_show_and_one_opens_in_the_preview` runs it through the window: `Primary+o` on the marked message asks
  one original while a preview of the cursored file is in flight, whose late reply comes while the child works and is
  dropped; the child's PNG is then the preview's source and raster, with no node and the fired target as it was (it prints
  `chat-open child_ms=…`); no region, no title, no scale prompt, no caption of the fired file and no edit read of it follow; an open cut by a link change is said, not asked
  again after the link's return, and the next `Primary+o` asks one (red when the link change keeps the original in flight);
  and with the worker's draw replaced by a stand-in child that exits, outlasts a 1 s wall, or answers a PNG reply that is no
  PNG, each open is a status-line refusal while frames present and the shown picture stays (red when the header check is
  skipped). Limits: the
  press and release reach the drawer only through `mouse_input`, which no test runs (the drawer's `press_tile` and
  `release_tile` are tested).
- The band of tiles (the plan's D9, `drawer/chat/view.rs`): each placed record that is not deleted shows its picture files
  (`ChatFile::is_picture`) as square tiles in a band below its text and meta lines, `THUMB_PX` (180) a side at text scale 1
  with `THUMB_GAP_PX` between, as many to a row as the text's width holds (a text narrower than a tile makes the tile its
  width), `BAND_TOP_PX` above and `BAND_FOOT_PX` below. A record's height is its buffer's and the band's, and the band's
  follows from the picture count, the text's width and the scale alone (`geometry`), so no thumbnail's arrival moves a
  record or a tile (`a_records_band_follows_its_image_count_width_and_scale`, `a_thumbnail_arriving_moves_nothing`, the
  latter through the drawer with the owner answered a thumbnail at a time, anchored and following). `ChatView::tiles`
  gives each tile that reaches the body, whole and in placement order, with its file; `backs` draws every tile's box (a
  `LOW` border and a `BAND` fill, clipped to the body, held or not; the mark's band covers the record's whole height), so a
  thumbnail never changes a rectangle there (`every_tile_is_inside_the_body`). The window's pass draws each held thumbnail
  after the cell backgrounds and before the text (`State::paint_chat_thumbs`, between `paint_repl_figures` and the text
  selections): the picture fitted and centered in its tile, never enlarged past a picture pixel to a screen pixel
  (`a_thumbnail_is_fitted_centered_and_never_enlarged`), under a scissor of the drawer's body cut to the surface, one
  `render_many` for each picture (a quad's vertex buffer holds one draw's rectangles, so a file shown twice is one call),
  and the scissor restored after. The band holds no text: a press on a tile focuses the drawer and selects nothing, a drag
  into it ends at the record's last text line, and a copy is the text's alone (`the_band_is_never_selected_or_copied`); the
  header, lead and mark rules are as before. Pixels: the pass is read by the native fixture `a_chats_pictures_show_and_one_opens_in_the_preview`, which serves each file a
  solid color, reads a frame back through the selfie, and asserts that each tile whose center is in the body shows its
  picture's color there (so the draw is over the boxes: red with the stage moved before the cell backgrounds), that the
  newest message's two tiles of one file both show it (red with one call a tile), that no figure-colored pixel lies outside
  the body rounded as `scissor_px` rounds it (red with the scissor widened), and that frames present, tiles and records stay
  where they were as each thumbnail arrives, and a texture is made once per picture. Each pass stage that clips to a pane (the preview's, the REPL's and the chat's) takes its scissor from
  `render::scissor::{scissor_px, set_scissor}`: each edge rounded to the nearest pixel, cut to the surface, empty when
  nothing is left (`a_scissor_rounds_every_edge_and_is_cut_to_the_surface`). Limits: a tile cut by the body's edge shows the picture cut with it.
- The hub's counts of new posts (`drawer/chat/counts.rs`, `PostCounts`, fields private; State holds one). It keeps each host's latest
  `chat.counts` state, replaced whole by that host's next one and dropped when its link goes down
  (`counts_tests::a_hosts_counts_go_with_its_link`). It is read for a session's count by its host and workspace id (0: none, no
  channel, or a computer that sends no counts), for the total over every host's channels (`total`: each channel once however many
  sessions show it, `counts_tests::a_channel_shared_by_two_sessions_counts_once_in_the_total`) and for how many states have come. The channel is at the newest (`ChatOwner::at_newest`, the one
  test of both uses below) while the drawer lays out the channel's own records (`shown`: no thread, no modal screen, not hidden, and a
  body with height) at the newest (no anchor) of a whole watch (`Complete`; a link that is down leaves a watch not whole, so no test
  of the link is made). The drawer then tells the hub the person has seen the channel with `chat.seen` of its newest held record
  (`ChatOwner::seen`, asked by `State::tell_seen` after each frame's layout, where `ChatOwner::shown` was just told): once for each
  new newest, and again at each `chat.counts` state that still shows a count for the row, since a seen the hub dropped before a new
  connection's first `chat.counts` or one lost with its link is sent again (`owner_tests::the_drawer_tells_the_hub_once_when_the_newest_is_in_view`,
  `a_reader_scrolled_up_tells_nothing`, `a_channel_is_read_only_at_the_newest_of_a_whole_watch_with_its_records_shown`,
  `thread_tests::the_hub_is_told_the_newest_only_while_the_channels_records_are_the_body`,
  `a_drawer_with_no_room_for_its_body_has_seen_nothing`). An open thread, read whole and at its newest with a body that has
  height, tells the hub its own newest reply the same way, naming the thread (`Thread::shown`; `owner::tells` is the one rule of
  when for both). A `chat.counts` state that still counts a reply in the channel, come since the thread was last read, has the
  replies after the newest held read (`chat.history` with `after`), at most once in `PACE`, since the daemon's changes carry no reply: so a
  thread left open goes on clearing (`thread_tests::the_thread_view_tells_the_hub_its_newest_reply`). A seen names only the time of a post
  the window drew. The channel's replies are a number of their own on the wire: `PostCounts::drawn` adds them to the posts, and
  leaves them where the drawer reads the channel at its newest, since no thread is read there
  (`counts_tests::replies_are_drawn_with_the_posts_and_stay_where_only_the_channel_is_read`). The strip, the Sessions list and the border's total draw no count of posts for the channel being read (`PostCounts::drawn`, the one rule,
  given `at_newest` by `strip_labels`, `nav_tree_rows` and the border's frame; any session of that project on that computer, not only the
  shown one), since the hub counts a post before the drawer's seen of it comes
  back and a person looking at a post is not told it is new (`counts_tests::the_channel_a_drawer_reads_is_not_counted_in_the_strip`, `the_list_and_the_total_leave_out_the_channel_a_drawer_reads`).
  Where Slack's read marker cannot clear a count (`marks` `no_scope` or `no_marker`), or a thread's its replies
  (`no_thread_scope`), the foot of an empty draft says so and what
  to do (`PostCounts::why_kept`, read by `ChatDrawer::seen` each frame). A state names a channel only while it has a count, and
  the drawer clears it as it shows it, so what a host last said of each channel is kept until its link goes
  (`thread_tests::the_foot_says_why_reading_in_slack_does_not_clear_the_count`). Showing the channel clears no reply, so the threads'
  words are not kept: they show while the host's state says `no_thread_scope` of the channel and counts a reply in it
  (`the_foot_says_the_threads_missing_permissions_only_while_the_hub_does`). Limit: a channel's words stay after the permissions are
  added until a state counts a post of it again and says otherwise, or its host's link goes.
  The State's wiring of all this is held by the native fixture `a_count_is_drawn_apart_from_the_name_and_not_for_the_channel_a_drawer_reads`:
  the count's ink after the name in a frame read back (so a name drawn with the count in its work-state color fails it), no ink after
  a `Disconnected`, the drawer's one seen with the newest post's time, the `New` line above the post the state names, and no ink for the channel read before the hub answers.
  Limits: the strip draws a count only for the first 16 sessions of a channel (the wire's bound) and the first 64 channels; a count
  clears when the drawer lays out the channel at its newest post, whether or not the person read it, and a drawer left at the newest
  anywhere keeps its channel at zero as posts arrive; a reply in the open thread shows as a number for up to `PACE` before it is
  read; the number beside a session's name does not say which thread it is of (the thread's own summary does, below); and a
  thread past `HELD` is told only up to the newest reply shown, so a later one stays counted until the person replies there.
- What is new in the Chat drawer is the hub's to say, in the ink of the number beside a session's name (`STRIP_COUNT_RGB`); the window
  counts nothing. `ChatDrawer::mark_new`, called by State before each layout, gives the view its `News` from `PostCounts`. Two marks:
  - A thread's summary ends with its new replies while the host's state counts them, `2 new`, or `@1 new` where a reply names the person
    and `99+ new` past 99 (the `NewReplies` span, from `strip_count`, so it says what the strip would). An open thread's own summary
    says none, since its replies are on the screen. Nothing raises a held record's `reply_count` while the channel is watched, so the
    summary counts the larger of it and the new replies, and leaves out a last reply's time older than the oldest new one: a first
    reply has its line, and the new are never more than all (`project_tests::a_threads_new_replies_end_its_summary`,
    `thread_tests::a_first_reply_is_marked_while_the_channel_is_watched`).
  - The `New` line, a divider, is above the oldest post the host counted as new (`PostCounts::first_new`) when the person came to the
    channel, and in an open thread above the oldest such reply when they came to it. The place is taken at a frame of a whole watch or
    thread (`ChatOwner::new_from`, `Thread::new_from`), before the same frame's `chat.seen` clears the count, and kept: it stays through
    the count's clearing and moves for no later post. That nothing was new is kept only while the newest is before the person, so a
    post that comes while they look gets no line. It is forgotten while the channel is not `at_newest` (scrolled up, under a thread or a
    modal screen, beneath the open Queue, a body with no height, a watch not whole, as over a lost link; `ChatOwner::shown`), and in a thread alike and at each
    walk from its first page (`Thread::look_away`), so a post that comes then gets the line. It ends with the `Watch` (another row, the
    drawer hidden) or the `Thread` (`thread_tests::the_channels_new_line_stays_for_the_visit_and_goes_with_it`,
    `a_threads_new_line_stays_until_it_closes_and_its_words_follow_the_count`,
    `a_post_that_comes_while_the_channel_is_not_looked_at_gets_the_new_line`,
    `a_reply_that_comes_while_its_thread_is_not_looked_at_gets_the_new_line`). It is drawn above the first held record at or after that post whose older neighbor is before it, so a post deleted
    since passes it to the next, and none is drawn while the records it belongs between are not held
    (`view_tests::the_new_line_is_above_the_first_new_record_held`).
  Neither is selected or copied (`what_is_new_is_never_selected_or_copied`; both looks, `what_is_new_is_in_the_counts_ink`). A host whose
  daemon says no places (an older one) gets neither, and nothing says so. Limits: with more than 100 new posts the line is above the oldest of the
  newest hundred; after a return, or a scroll up, within the moment the hub takes to clear a count, the line shows above what was just
  read; a summary's count is low by the replies the record was not read with, and once a first reply is read its line goes, both until
  a read of the channel brings the record again; a thread whose first message is not held has its mark nowhere until the reader pages to it; and a count
  that comes or goes changes its record's buffer, so it ends a selection in that record.

Limits: for admitted or never-answered watches, a link that drops more often than the gap's first instant (the Chat owner's rule on `Gap(reason)`) never shows a gap (a refused watch is a gap at once); records of the window's page below the daemon's own set (deletions between the daemon's read and the window's) are held and never updated; the `State` routing in `ui/events.rs` (`on_chat`, `on_chat_bus_lost`, `on_chat_connection`, `tick_chat`) and `with_chat` are run by the native fixture `a_chat_of_200_messages_scrolls_posts_and_recovers` (`drawer/chat/native_fixture_tests.rs`, in `run_state_fixtures`, so only under a display: it lists a row, shows Chat, answers each request the window sends by kind and value through the window's own event queue, pages to 200 records, scrolls (the wheel through `mouse_wheel`, the window's own adapter), opens and closes a thread, takes 256 records of 8 KiB and a canvas resize, types, pastes, posts once, and sends a `Disconnected`, a `Connected` and a `bus.lost`; it asserts that every frame presents, the requests the connection carried by kind (the link's return brings one watch and one read, `bus.lost` one watch), that the REPL's draft and scroll are unchanged (this guards the events and the frames and the wheel, not the key routing) and that each frame's prepared areas hold the anchored record, and prints `chat-witness frames=… max_ms=… p95_ms=… resize_ms=…`, asserting no time; it is red with `tick_chat`'s wanted row removed and with `Pane::of_drawer(Chat)` mapped to the REPL); its keys are resolved by the real bindings under the real help context and routed by `witness_key`, a copy of the Chat branch of `drawer_pane_key`, of `chat_key` and of `scroll_line_chords`' Alt+Up branch, which skips the layers that run before them in `route_key_layers`: a winit `KeyEvent` cannot be built outside the event loop, so those three functions are not run and breaking any of them leaves the fixture green (a key press carrying its data, as the reply bar's key does, would delete the copy; not built), and neither is the window's own `Resized` event (the resize is the canvas's, the X window is not changed); `tick_chat`'s own
choice of the shown row is among them (swapping `chat_shown()` for "the drawer is Chat", or never watching, passes the
suite); `Limited`'s `assumed` flag is not kept; a Slack socket outage shows in the title only when it costs a snapshot (a gap), since the daemon never says that a gap closed.

## What the window tells each daemon it shows
`fe.shown` (wire's guarantee 18) tells a daemon what the window shows, so a session can read it with `sot-fe shown` (server's guarantee 17 keeps the report). `preview::shown::ShownReport` decides when
(see Owns); `State::report_shown` (`preview/shown_view.rs`, called from `frame_upkeep` after the selection share) observes the view each frame and builds each report.
One decider, `shown_seen`, says what the pane holds, and the signature the owner watches and the request sent are both made from it: the canvas, else the refused-hello notice (`Other`), else edit mode
(the file, `Editing`, no lines; `Other` for an edit with no project file), else no installed source (`Empty`), else the chat's picture (`InstalledPreviewSource::chat_picture`), else a node
that is no project file or a folder's page (`Other`), else a shown raster (an image file's zoom and served-pixel region; a PDF page's number, count, zoom and region; any other raster, `Picture`; `raster_view` is the one function that tells them, `a_covered_raster_keeps_its_kind_and_loses_its_region`),
else text (`Lines`, from `ShapedPreview::lines_in_view`, asked only when a report is sent, else `Text`). The node is the raster's own (`RasterView::node`), not the fired target, which can be a newer request in flight.
The signature is of exact values (the row, whether the preview is covered, the pin, the installed source's generation and the shaped buffer's, the raster's visible rectangle and zoom, a text's scroll and rect), so a change of any is a change; the shaped buffer's generation is raised by every shaping, so a figure or an equation arriving or a text-size change at the top of a file, which move the rows in view with the scroll and the rect as they were, is a change too (the native fixture asks for it).
A file that is a web page (`text/html`) is told with `web_page`: drawn (`PaneWeb::shows`), on its way (`coming`, no reason), or its text shown instead with the reason (`why_text_for_a_page`: the view's own words where this window can make none, the daemon too old
to serve a page, else `PaneWeb::why_text`, the daemon's refusal, the view's end, the link down or no answer yet), cut to the wire's bound; none under the home page, where the page stops, and in edit mode. The state is in the signature, so a page that gives way to its text is a change. Every report says `draws_web_pages` (`PaneView::available`), also one of no session, so `sot-fe docs` knows what a window can do before it shows the session. Drawn means that the page is granted and the view was sent to it, not what the page painted. Tests: `the_text_in_place_of_a_page_has_its_reason`, and the native fixture `a_shown_page_reports_its_file_and_no_lines`.
The selected computer is told the shown session and its preview, every other connected computer no session, so a switch tells the computer left; a session with no row id of its own (the daemon's default) is told as none. A window started with `--ephemeral` (or any `--capture`) reports nothing, as it sends no `fe.presence` and writes no `fe-state.json`, so a media script's window on a person's computer is never the one a session reads.
Tests: `shown_tests.rs` (when a host is told, and that a view that keeps changing is), `the_visible_rectangle_is_kept_for_any_raster_and_the_roi_for_an_image_only`, `the_lines_in_view_are_the_rows_the_pane_draws`, `only_a_chat_install_is_a_chat_picture`, and the native State fixture
`what_the_preview_shows_is_reported_to_the_daemon` (an ephemeral window's silence, a zoomed PNG, a PDF page, a scrolled markdown file, a chat picture, the canvas, edit mode, a covered pane, and a switch to another computer's session).
Limits: a report is at most one per `SETTLE` (500 ms) and describes the view as of the last frame drawn, so a change a person makes is observed by the next frame, at the latest the idle repaint (about 1 s); what bounds the report's age is the owner's two instants: a view that stops is told `SETTLE` after its last change, and a view that never stops (a file a job rewrites several times a second, which the daemon reports as changed every 200 ms or so) is told `CEILING` (2 s) after its first change not yet told, the deadline waking an idle window (`a_view_that_keeps_changing_is_told_at_least_every_ceiling`), so a report is about two seconds behind at most while frames come; a window whose frames the system
withholds (a visible window with no focus on macOS or Windows) reports late, and the report's age in the daemon's answer says so (not measured on either system); an image served downsampled (past 6000 px and 20 MB) is reported in the pixels the window was sent, never the source's;
a preview under a full-height drawer or a maximized pane has no region (nothing is drawn) and an image file or a PDF page there is reported with its kind, its page and the view's zoom, and no region, beside `covered` (any other raster is `Picture`); a row the window does not show is not reported (its parked view can be stale); no lines are told in edit mode; the cost of `lines_in_view`, which walks the layout from the first line on the UI thread at each report that is sent, is not measured on a file at the preview's text cap (2 MiB) scrolled to its end;
rendered markdown with no source map, a pane with no row drawn whole, a text the daemon marked `generated` in the reply's extras (a folder's page, a plugin's summary such as an HDF5 file's or a note of a PDF or a video that could not be read, the daemon's notes) and the window's own note for a binary, an oversized or a non-UTF-8 file tell `Text`, since their lines are no lines of the file (the native fixture `what_the_preview_shows_is_reported_to_the_daemon`'s three cases, `a_note_in_place_of_the_file_has_no_lines_in_view`; an older daemon marks nothing, so its summaries are told as lines); a window's hello carries no flag, so an older window and one that has not reported yet are the same to the daemon (`no_report`).

## Selection share
`SelectionShare` (`preview/share.rs`) keeps the daemon's published selection for a row equal to what the view shows selected: the preview's text selection, the words selected on a PDF page or the row's drawing.
It privately holds the hosts that are up, two `Want`s (host, row and a `Share`: the text's node, range, `len` and
`digest`, a PDF page's `SelectedWords`, or the drawing's base and `InkLayer::revision`) and the one `selection.set` in flight. The model is those two
facts, kept apart. `held` is what the daemon holds for the row from this window, decided at each reply by what the daemon did with the request: an accepted request leaves it holding that request, a refusal that withdraws the row's selection (the codes of `WITHDRAWN`, which `agents/selection.rs` answers after the row resolved) leaves it holding nothing, and a request never taken (one fe-net answered for and never wrote, or a refusal that left the row as it was) leaves it holding what it held, as does an answer that does not say what the row holds (`publish_failed` to a share, a done state this window does not know, a reply it cannot read: the request is refused and `held` stays, so what it names is cleared). `refused` is the wanted share that was refused, by the daemon or by fe-net, and so is not asked again while the view still wants it; it is dropped as soon as the view no longer wants it, also while a request is in flight. The view hands `reconcile` its candidates in order of precedence (`step`: a PDF page's words, the drawing, the text), and the desired share is the first that is not `refused`, so a refused candidate falls to the next one (`a_refused_words_share_falls_back_to_the_drawing_under_it`). `reconcile` is then one comparison of `held` with that desired share, with no case for the kind of refusal: with no candidate left, what the row still holds after a refusal is cleared once, as any share that stops being wanted, and a row the daemon holds nothing for is sent no clear, which would remove what another window shared there since (`every_walk_ends_with_the_daemon_holding_what_the_view_shows_and_no_clear_it_does_not_owe`, a table of walks that gives every request handed out and what a stand-in daemon holds at the end). Limits: a clear is taken as done whatever its answer (docs/defects.md: SHARE-CLEAR-FAILURE-NOT-TOLD); `held` is this window's record and not the daemon's, whose clear removes the row's selection whoever set it, so a window whose record is stale removes another window's share with a clear it believes it owes, and a share the daemon took under an answer this window could not read, on a row it held nothing for, is not cleared on hide (docs/defects.md: CLEAR-REMOVES-ANOTHER-WINDOWS-SHARE). It sends nothing itself: `reconcile` returns the request and State sends
it, from the frame's upkeep after `drain_events`, through the send `reconcile` is handed. The desired state is read from the
view each frame (`State::desired_text`, which gates on `preview_shows`, the predicate the paint and the press use, and
hands `wanted` its pieces; `step` adds the drawing): the selected row's released, non-empty `FlowedSelection` range over its installed preview, none
in edit mode or under the refused-hello overlay (`wanted_needs_every_piece`). The `Want` carries what the daemon checks:
start, end, `len` and the text's digest (`the_want_carries_what_the_daemon_checks`). The drawing is read from the owner itself (`wanted_ink` takes the `InkLayer` and the shown base, so base, strokes and revision are one drawing) and wins over the text; `step` holds every request while a stroke or an erase drag is live, so a drag sends once, at its end, and a clear or an undo to no strokes sends a clear, never an empty drawing (`the_drawing_is_wanted_from_the_owner_and_held_during_a_drag`). Rules, each with its test in `preview/share_tests.rs` unless named:
- A released range sends one request; an unchanged state, or a state while a request is in flight, sends nothing, and the
  latest desired state is sent at the reply, so changes in between are not sent (`the_window_shares_its_selection_and_withdraws_it`).
  There is no pending flag: the next frame's read of the view is the pending change.
- The range gone sends one clear to the row that held it, without a status line; a row switch is that clear, then the new
  row's share at its reply (same test).
- During a drag the view wants nothing, so a press that starts a drag clears a held share
  (`flowed_selection_tests.rs::the_released_range_is_ordered_and_absent_during_a_drag`).
- A reply earns one status line per kind (`shared`, `held`, `not_file_text`, `no_agent`, any other refusal, an old daemon).
  For Windows Codex the daemon answers `shared` for a selection only with a fresh binding in the current
  Ready run. Its `held` reply also means it published the file. The window never resends on a prompt or
  a reset. The prompt hook reads the standing share once each time, including after resume.
  A refused share is kept as `refused`, so it is not asked again until the view wants something else (`a_refusal_is_shown_and_not_retried`).
- fe-net does not replay the request. A failed send, an ended reply or a lost link marks the host down and forgets what it
  held (the daemon withdrew it at the connection's end); the state is sent again after `Connected`. A reply that does not
  answer the request in flight on that host is dropped (`a_lost_connection_is_answered_after_it_returns`). Hosts are kept
  apart: one's end or failed send leaves another's share and flight (`hosts_are_kept_apart`).
- A rendered markdown preview shares the whole file lines its selected text was rendered from, with the file's text
  there: the walk marks each paragraph's, heading's and code block's spans with their file lines (the front matter's
  lines added), `SourceLines` (`preview/markdown/source_lines.rs`) maps each buffer line's bytes to those lines, and
  `released_selection` names the least to the greatest line of every text run the selection covers a byte of, through
  `sot_protocol::ops::whole_lines`. A paragraph shares its block's lines (comrak's inline positions are not reliable), a
  code line its own, a bullet, gutter, rule, table, equation or figure none; a paragraph after link reference
  definitions shares theirs too. A map is built only for the preview pane's shape of a project file (`maps_source`) and
  kept only when it lines up with the buffer byte for byte; a rendered buffer without one shares nothing, and never its
  buffer positions. Tests `markdown/source_lines_tests.rs`: `a_block_of_prose_maps_to_its_file_lines`,
  `each_code_line_maps_to_its_own_file_line`, `decorations_and_media_hold_no_line_and_a_range_across_them_covers_them`,
  `the_map_is_kept_only_when_it_lines_up_with_the_buffer`; `shaped_tests.rs`:
  `a_rendered_markdown_selection_is_shared_as_the_files_own_lines`, `a_rendered_buffer_with_no_map_shares_nothing`. A math, figure or `markdown.tokenize` reply reflows a markdown preview, and the selection stays with its text (`ShapedPreview::reflow`), so its share stands; a
  changed file's new bytes and a text-size step clear it (SELECTION-WITHDRAWN-ON-REFRESH).
- Limits: a clear made while disconnected relies on the daemon's withdrawal at the connection's end (for a half-open peer
  that waits for its ping deadline); a reply is matched to the request in flight by content, not id, which is sound only
  because fe-net emits every `Ended` of a session before its `Disconnected` and the next `Connected`; the selected text
  and its digest are rebuilt each frame, and a release with no later event waits for the next frame; only the preview's flowed text, a PDF page's words and the row's drawing are shared (not the agent pane, chat or concept pane); a re-rendered figure on the same node does not raise the drawing's revision, so it reaches the agent's picture at the next share; a text selection replaced in place by a drawing stays shared on a daemon that takes no drawing (fe-net answers the drawing unsupported and writes nothing); a row with no
  workspace id (the daemon's default row) is never shared; the daemon's own check decides whether the text is the file's;
  the preview pane's call that turns the source-line map on for rendered markdown (`maps_source` true in
  `preview/pane.rs`) is pinned by no test, nor is the arm that leaves a map that does not line up unshared
  (docs/defects.md: SELECT-MARKDOWN-PINS).
- A PDF page's released selection is shared as its page and words (`Want::words`: the page, the first and last word's
  index, and the `len` and digest of `PdfSelect`'s text, which is wire's `PageWords::text`, the join the daemon's check
  reads). `wanted_words` reads it from the owner (`PdfSelect::settled`) while the page it holds is the one shown
  (`State::words_current`, asked in the upkeep, which runs before the paint drops a page no longer shown), and `step`
  holds every request while a drag over the page's words is selecting, so a drag sends once, at its release. It is
  withdrawn as a text selection is: a press that selects nothing, a clear (any left press elsewhere, Escape), a page
  turn, another file or session and a page no longer shown each send one clear. The words win over a drawing on the
  same page: every press that begins a stroke clears them, so they are newer than every stroke, and the drawing is
  shared again once they are gone, or while they are refused (an older daemon's `Unsupported` leaves the drawing the
  daemon holds, and after a refusal that withdrew it the drawing is shared again, once). A words reply earns the text selection's lines, but `not_file_text` (the page's text
  changed or could not be read) and fe-net's `Unsupported` (a daemon that did not say `takes_page_words`: update it)
  have their own. Test: `a_released_pdf_selection_is_shared_and_withdrawn_as_text_is` (a real `PdfSelect` and its
  words, each withdrawal, the precedence and the lines); the walk's table has words answered here, over a shared text,
  and replaced by a drawing. Limits: an erase or an undo of the drawing while words stay selected is not shared until
  they go; every release asks the daemon's kernel to read the page again, and the text sent is the page's words as the
  window read them, so a file rewritten in between is refused `not_file_text`, and so are a kernel that does not answer
  in time and a missing text tool, none asked again while the same words stay selected and marked, so the person
  selects again whatever the cause; the agent is given at most the text cut a text selection gets, and every word of
  the range, including words the marks do not show (agents' contract); the text and its digest are rebuilt each frame
  while words are selected, a join of the range and a pass of the digest (not measured for a whole page); a second
  window on the same session can clear words this window shared, with nothing shown in either
  (CLEAR-REMOVES-ANOTHER-WINDOWS-SHARE); no test drives `reconcile_selection_share` and `words_current` through a real
  `State`, so their order in the frame (the upkeep before the paint) is pinned by no test.

## A PDF page's words and its selection
`PageText` (`preview/image/words.rs`) holds wire's `PageWords` of one page and answers four questions, each a pure function
of its inputs, with private fields and no mutation; it never takes `State`. A point is a fraction of the page as drawn (the
canvas rectangle's), so a zoom or a pan changes nothing, and a word is named by its index over all lines in order.
`word_at` is the first word whose box holds the point (by that fact, not by a distance of zero, which a tiny `aspect` makes
of every gap), else the first nearest by the distance to the box in units of the page's height (`aspect`, the page's width
over its height, widens a sideways step), a point past the page's edge included, none for a page with no words. `select` is
every word from the one at a drag's start to the one at its end in the document's order, whichever way the drag runs
(`(first, last)`, inclusive). `text` is wire's `PageWords::text` (words of a line joined by one space, or by none where two
touch, as a subscript and its letter do; lines by LF, but for a heading's lone number and its title beside it, within four
of its heights, joined by one space; none for
a range outside the page), the one definition the daemon's check and a share's digest also read (wire's guarantee 17).
`bands` is one rectangle for each line a selection touches, from its least left to its greatest right (a line read right to
left has its band) and as high as the tallest, mapped onto the canvas rectangle and clipped to the image rectangle, a band
the clip leaves nothing of left out. Tests (`preview/image/words_tests.rs`): `the_word_at_a_point_is_the_one_under_it_else_the_nearest`,
`a_drag_selects_the_run_between_its_ends_in_the_documents_order_either_way`, `the_text_joins_a_line_by_spaces_and_lines_by_lf`,
`the_bands_are_one_a_line_clipped_to_the_image`.

The window's owner of a page's selection is `PdfSelect` (`preview/image/words_select.rs`, one field of `State`, private
fields, never takes `State`; `preview/image/words_input.rs` wires it). It is keyed by the page shown (host, row, file, page;
`State::pdf_page`: a raster of a `.pdf` node with its page, no edit, refusal or canvas over it). `words_sync` drops what was
held for another page (a page turn, another file, another session) before a press, a key and a reply; before a frame the
page shown (`pdf_shown`, borrowed) is compared with the key held in place (`PdfSelect::keeps`), and a key is built only when
the page has changed, so a page that answered (empty, unreadable, an older daemon) costs a frame nothing either; a fresh install of the page (not a zoom's
re-raster, `take_keep_view`) and a session's restore (`pdf_select.forget`, beside the drawing's `restore`) drop it and the
frame the pointer maps through too, so a press before the first paint of the page starts nothing; a zoom or a pan gives a new
frame (`set_frame`, from the preview pass beside the drawing's) and keeps the words and the selection, the marks following
the page. A left press is the page's when it is inside the page's rectangle and the image's (the drawing's own `inside`)
and under no box drawn over the preview (`set_cover`, the help peek or a notice); with drawing off (a press the drawing takes
is its alone and comes first in `press_selections`) it focuses the preview, clears the agent pane's, the chat's and the text
selection, begins a drag and, if the words are neither held nor asked for, sends ONE `OutgoingReq::PageWords` under a new
`serial`; a press while it is out, or once they are held, asks nothing, and a request that ended (`Ended`) is asked again at
the next press. A reply is taken only for the page shown and the request asked: the page is settled first (`on_page_words`
syncs, so a file installed between the press and the reply drops the request with its page, and neither its notice nor the
once-per-connection line is spent on that file), and the reply must carry the serial of the request asked; a reply to an
older request, or to the same page after it was dropped and asked again, is dropped. Motion with the button down selects `PageText::select`
between the press's point and the pointer's, kept as fractions of the page, so words that come after the press select too,
after the release as well when the drag had moved; a move to the press's own screen position is no motion, whatever the page's rectangle has become since (a zoom or a resize
with the button down), and a click selects nothing (a press clears the last selection). A drag ends at the release, at the window's loss of focus and at a new press;
its selection stays. The selection is cleared as a text preview's is: by every left press before it routes (`press_selections`,
so a press the drawing takes clears it too) and by Escape in the focused preview, and `clear` ends the drag whatever its
state, down or released and waiting for its words, so no later move, release or reply brings back what was cleared. The marks are `PageText::bands` on this frame's rectangles, pushed into
the same `Solid::SelectionBg` batch as the text selections' (`paint_text_selections`). With words selected,
`preview.copy_selection` is allowed in the image context (`Context::pdf_text`, scope `CopyText`), so the copy chords resolve to it on a PDF page. The
catalog (its order is the precedence) holds it after `preview.copy_code` and ahead of `preview.capture_copy`, which holds the copy chord on a picture: on a PDF page with words selected the selection copy wins the chord over the region copy, and
the code copy and the region copy (text and image contexts) share no context, so a person's own binding of the code copy
to the copy chord resolves in a markdown preview as it did; it copies the words' text to the clipboard and says
`copied PDF text`; with none selected the chords do what they did. A released selection is shared with the session's
agent (Selection share, above). A page with no words (`There is no text to select on this page.`), a refusal `no_words` (`The text on this page can't
be read on the computer that runs this session, so it can't be selected.`) and a daemon that does not serve them
(`The computer that runs your sessions has an older Ship of Tools that cannot select text in a PDF; update it.`, said once for the computer's connection, not once a page) are said
on the status line and in the preview's box and not asked again for that page; the box's notice goes at a page turn;
another refusal is said and asked again at the next press. Tests: `preview/image/words_select_tests.rs`
(`a_press_on_a_pdf_page_asks_once_for_its_words`, `a_reply_is_taken_only_for_the_request_asked`,
`a_drag_over_the_words_selects_marks_and_gives_their_text`, `a_selection_is_cleared_elsewhere_and_a_lost_release_ends_the_drag`,
`a_page_turn_drops_the_words_and_the_selection_and_a_zoom_keeps_them`, `a_page_with_no_words_says_so_once`,
`a_frame_compares_the_page_shown_with_the_key_held_in_every_state`), `input/mouse.rs`
(`a_press_on_a_pdf_page_goes_to_its_words_after_the_drawing`, which also holds a text and a chat selection before the press,
and `a_press_the_drawing_takes_focuses_the_preview_and_starts_no_selection`, both counting the clear), `input/keybindings_tests.rs`
(`a_pdf_page_with_words_selected_copies_them_with_the_copy_chords`,
`the_copy_chord_bound_to_the_code_copy_still_resolves_to_it_in_a_markdown_preview`) and the native fixture
`a_drag_over_a_pdf_page_selects_marks_and_copies_its_words` (`preview/replies_notice_tests.rs`: a real frame gives the page its
rectangles, the press's request is read from the connection's channel, the answer marks the drag's words and the pass hands
`Brushes` their bands (`last_selection`, a test-only seam), the copy chord is resolved through the catalog and the context to
`preview_action_key` and the words are copied, a press elsewhere clears them, the file read again drops them, and an
answer to the first request marks nothing on the page asked again), `a_pdf_pages_reply_and_notice_are_its_own` (a file
installed between the press and each kind of reply, the old daemon's line not spent on it, a retry's success taking the
refusal's notice away before a page turn, the canvas over the page dropping it at the frame, and a press under the box drawn
over the page beginning nothing while one beside it does), `a_departing_pdf_request_says_nothing_in_the_session_entered` (a
first visit and a return to a cached file, at the two restore sites: the page's rectangle goes and the refusal arriving before
a frame says nothing) and, through the real `App` event, `a_loss_of_focus_ends_a_drag_over_a_pdf_page` (run by the fixtures'
child after the State fixtures, `app/native_children.rs`). Not covered by a test: Escape's clear in `prepare_keyboard_input`,
which takes a winit `KeyEvent` a fixture cannot build. Limits: a request whose reply never comes while its connection stays
alive leaves the page waiting, and a press asks nothing again until the page is shown again
(docs/defects.md: PDF-WORDS-REQUEST-WITHOUT-REPLY-WAITS); a press where the reply dialog overlaps the page reaches the page
under it, as it reaches a text preview's selection and the drawing
(docs/defects.md: PREVIEW-PRESS-REACHES-UNDER-THE-REPLY-DIALOG).

## Folders
- `app/`: the winit application (`App`), event-loop callbacks, one frame (`frame.rs`) and the quit prompt and exit.
- `render/`: glyph text, the ratatui cell backend, textured quads, the surface and the capture readback.
- `render/pass/`: the frame's render pass, one `State` method per section, called in order by `State::redraw`.
- `chrome/`: pane geometry and focus delegation, the status line, nav spill, colours, the wireframe and the frame's chrome draw.
- `chrome/strip/`: the session strip band under the panes, in every mode but Projects. A session's name ends with its count of new chat posts, ` #n` (` #99+`
  past 99; nothing for none, never `#0`), inside `strip_label`'s one string, after the name is truncated and so never cut: every width
  (the hull, the cursor walk, the centring target) is measured from it. `session_strip_lines` draws the name without the count and the
  count as a line of its own in `STRIP_COUNT_RGB`, so no work-state or badge color ever reaches the count and the count never changes the
  name's (`items_tests::a_count_follows_the_name_inside_the_one_measured_string`, `band_tests::a_count_never_changes_the_names_color`, which holds `session_strip_lines` alone; that `strip_name_lines` passes it the counts is held by the native fixture named under the counts above).
  The Sessions list and the bottom border carry the same count: a session row's `NavRow` holds the byte offset where its name ends
  (`session_name_end`, the label the person gave or the slug, found in the row's text and refused when the text does not hold it
  there, so a wrong place draws no count) and the count's text, and `nav_tree_rows` draws the count as its own span there in
  `STRIP_COUNT_RGB`, before the glance, the account and the pin (`sessions_tree_tests::a_count_follows_the_session_name_and_nothing_after_it`,
  `view_tests::a_sessions_row_shows_its_count_after_its_name`); `paint_version_stamp` draws the total (`PostCounts::total`, which `at_newest` also narrows, and which counts each (workspace, channel) once across the hosts, at the
  larger of their counts, `counts_tests::a_channel_told_by_two_hosts_counts_once_in_the_total`, as `strip_count` writes it) one border cell after the version stamp, in the same ink, only where it fits before the row's last two cells,
  and the update mark follows it (`view_tests::the_total_follows_the_version_and_the_update_mark_follows_it`).
  Where any counted post of a channel mentions the person (`ChatCount.mentions`, `NewPosts`), all three draw `@m`, the mentions
  alone, in place of `#n`, filled (`strip_count` writes the one text; `is_mention_badge` is the one rule every place fills by,
  `items_tests::a_mention_draws_a_filled_badge_in_place_of_the_count`): the strip draws its line in `MENTION_INK_RGB` over a
  solid quad of `MENTION_FILL_RGB` (the active name's cream, never red; `mention_fill`, one cell row high over the badge's
  cells and not the space before them, through the same color-keyed quads as the hull's,
  `band_tests::a_mention_badge_has_a_fill_under_it_and_a_plain_count_has_none`), and the Sessions list and the border give the
  badge's span that ink and fill as a cell background (`count_style`, `view_tests::a_mention_fills_the_rows_and_the_totals_badge`).
  The key `chat.next_posts` (`Primary+Shift+n`, the cycle keys' Workspace scope and the same place in `navigation_chords`)
  goes to the first session after the shown one in the strip's order whose count is above 0, wrapping round to the shown session
  last (`counts::next_with_posts` over `State::strip_posts`, the strip's own counts, so the key and the strip never disagree;
  `counts_tests::the_next_session_with_posts_is_found_after_the_shown_one_wrapping_to_it_last`), by the cycle's own step
  (`step_to_strip_row`, which says whether it switched: a row that cannot be resolved or attached is refused with its reason on the
  status line and the key opens nothing), and then `LayoutHelp::show_drawer(Chat)` (both in `global_keys::next_posts_key`, which
  `navigation_chords` calls and the witness presses through the real bindings; a winit `KeyEvent` cannot be built outside the
  event loop, so `navigation_chords`' one line that calls it is not run by a test): a closed drawer opens, another tenant's is swapped for it and
  the Chat drawer's own stays, each at the height it has (`layout_help_tests::showing_the_chat_drawer_keeps_its_height`). With no
  count it switches nothing, shows no label and says so on the status line (`counts_tests::no_count_switches_nothing`; the
  witness below drives both). A second witness,
  `chat/native_fixture_tests::a_count_shows_on_the_strip_the_list_and_the_border_and_the_drawer_clears_it`, reads a frame back under a
  virtual display: the count's ink is in the strip's band, in the list and on the border and in none of them before a count, the drawer
  tells the hub once, none of the three draws the count of the channel the drawer reads before the hub answers, a post that names the person fills the badge in all three places (cream pixels read back), the hub's next state takes the count off, and the next-posts key, pressed through the bindings, goes to the one session still counted and shows the Chat drawer, with none stays, opens nothing and says so, and with a counted session whose row cannot be attached is refused and opens nothing.
- `input/`: FocusPrompts, LayoutHelp, the action catalog, key and mouse routing, help and clipboard paste.
- `nav/`: the navigation pane's trees: `Navigation` (active tree, mode, scroll, store), `TreeView`, `NavCursor`, the
  Modules, Sessions, Hosts and Projects trees (Projects mode: its own section above).
- `nav/files/`: Files mode's prompts, reveal walk, transfers and re-lists.
- `session/`: `RowDirectory` owns listings/identity, `RowPresentation` owns metadata/order/flashes, `ResultLedger`
  owns owed results/attempts, `ParkedViews` the parked row views and `SelectedRow` the selected row and its read
  mark; State coordinates effects, snapshot capture and restore, the switch, picker, presence and the badge floor.
- `agent_pane/`: `AgentPane` and its attach, input, screen and reply operations; thin State adapters apply effects.
- `drawer/`: the bottom drawer and its tenants.
- `drawer/repl/`: ReplModel owns row behavior; ReplPresentation owns image refresh, projection, layout, anchoring
  and painting; thin State adapters apply transport and presentation effects.
- `drawer/chat/`: `owner.rs` holds `ChatOwner`, the project chat's private owner (fields private, no open mutation; its tests are `owner_tests.rs`); `row_channel.rs` holds `RowChannel`, which
  resolves the wanted row; `picker.rs` holds the channel picker's model (`Picker`, `Body`, `Tone`); `connect.rs` the Connect step's (`Connect`) and its key path; `drawer.rs` holds `ChatDrawer`, which owns them and the set of reads in flight, and is what State holds; `mod.rs` holds State's side
  only. State forwards chat events, `bus.lost` and each link's change to `ChatDrawer`, whose methods return the requests to
  send. `project.rs` turns a record into kinded spans (`project`, pure; `project_tests::chat_markup_and_hostile_text_remain_literal`):
  the text goes through wire's `text_segments`, Slack's tokens are shown as Slack shows them by `mrkdwn::resolve` (`project_tests::links_mentions_and_specials_show_as_slack_shows_them`): a link its label, else its URL (a `Link` span in Sky Blue, not clickable, its URL never shown beside a label), `<@U..>` or `<@W..>` as `@` and the name the record's `names` holds for its id (the daemon looked it up; `mrkdwn::styled` gives each person's or channel's token its cleaned name, which `resolve` shows, so it is applied only where a token is resolved and a token inside inline code or a code block stays as typed; the name loses the characters a header's name loses and is trimmed, and a name with nothing visible left is no name), else the token's label, else the id (`project_tests::a_mention_shows_its_name_or_its_label_or_its_id`; the window never asks for a name), `<#C..>` or `<#G..>` as `#` and the name the record's `names` holds for its id (the daemon looks up a channel token with no label by `conversations.info` and adds the name only for a channel Slack says is not private, so a private channel shows its label or id; applied as a person's name is, where the token is resolved and never inside code), else the label, else the id (`project_tests::a_channel_mention_shows_its_name`), `<!here>`, `<!channel>` and `<!everyone>` by name and a group's label (`Mention` spans), and a date its fallback as body text; any other token, or one with nothing to show (a group or date without a label), is a `Markup` span shown decoded with its brackets, as before. Slack's inline styles (`*bold*`, `_italic_`, `~strike~`, `` `code` ``) are read by `mrkdwn.rs`, pure, over those segments (each token one non-space atom) and become the `style` bits of body spans, never a kind (so no markup makes a header: `project_tests::no_body_markup_makes_a_header`): a marker opens at the text's start or after whitespace or ASCII punctuation (never a non-ASCII one) and before a non-space that is not the same marker (so `**x**` shows `x` bold between two literal asterisks), closes at the nearest same marker on its line that follows a non-space and precedes the end, whitespace or punctuation, leaves the shown text, nests (`*_x_*`), and anywhere else (inside a word, unclosed, closed on another line, a run of backticks at an opener that no closing fence follows) is literal; code takes no inner style and shows a token as its decoded text (`mrkdwn_tests::slacks_inline_styles_follow_its_boundary_rules`). Blocks are found first, over the same atoms (`mrkdwn_tests::code_blocks_and_quotes_are_found_as_slack_writes_them`): a fence (three backticks) opens a code block and the next closes it, across lines, one line end after the opening and one before the closing dropped and the fences not shown; the block starts and ends its own line, its text is monospace at code's size in the body's color with no style, token or quote read (a token shows as its decoded text), and a fence with no closing one is as typed (the first failed closer scan ends all fence scanning, so a line of fences is one pass). A line outside a block starting with `>` (Slack's `&gt;`) and an optional space is a quote line shown without them, and `>>>` quotes its line and every later one outside the blocks, `>` then as typed; styles and tokens work inside a quote. Each block's pieces carry style bits beside the inline ones (`QUOTE`, `BLOCK`, `ALT`, `FILL`), which `styled_attrs` turns into glyph flags: `ALT` is on every other block, so two blocks that meet are two panels (there is no block id). An empty line in a block or a quote is shaped as one space that carries `FILL`, so it has a glyph and its flag; the space is in no copy (`FlowedText::shown`, which `FlowedSelection::text` calls for each line, is the view's `shown_line`, and `marked_text` uses it too: a line that is that one flagged space copies as empty, by the flag, so a space the poster typed on a line is kept). The panel and the bar find their lines by buffer line (`line_blocks`: the first span's flag of each layout line's buffer line, so the empty line holds its place with no glyph extent): a block is one `BAND` panel with a `LOW` border from 6 px left of the text (in the gutter) to the body's right edge across its lines, and consecutive quote lines are one `LOW` bar 4 px wide, 8 px left of the text (`view_tests::a_code_block_is_one_panel_and_a_quote_one_bar`, over widths and two scales, compared after the clip to the body; `a_copy_of_a_code_block_is_its_text`). Limits: neither indents its text, so a wrapped line of either starts at the text's left edge, and a list shows as Slack's text carries it (`• `, `1. `) with no hanging indent. These are the drawer's reading of Slack's rules, not yet compared with the desktop app side by side (the look plan's premise PB, unrun). The parse is linear in the text, which any member can make one long line of openers: each line's end is found once and a failed closer scan is remembered per marker and line, since a closer for a later opener is one for the earlier (`mrkdwn_tests::the_parse_is_linear_on_a_line_of_openers`, which counts the scans, fence scans included, over lines of openers, fences, quote markers and tokens), CR LF and CR become LF, tabs stay, any other C0 or C1
  control becomes U+FFFD, and a name or file name loses exactly the C0 and C1 controls and the characters `page_reply::unsafe_char` lists (line separators, direction marks and every character that is drawn as nothing), so no body line can read as a header (the header ends its own line). A token's label is one line with no control (a line end becomes a space, any other control U+FFFD; `project_tests::a_label_is_one_line_and_holds_no_control`), and a mention's, channel's or group's name also loses the `unsafe_char` list, an empty user or channel name showing the id (an empty group label shows no name and stays a `Markup` span). A record that starts a local day (its day is not the day of the record before it among those held, and the oldest record held always starts one) leads with a divider, one line of a `Day` span: `Today`, `Yesterday`, or the weekday, month and ordinal day (`Monday, November 9th`, with `, 2025` after it for another year), one function (`day_word`, with the thread summary's short form) deciding by the local dates; a stamp that is not a time is its own text, and the divider's words come from the stamp and the clock alone, so no body or name produces one (`project_tests::the_divider_says_today_yesterday_or_the_date`, `a_day_starts_with_its_divider_and_the_header_shows_the_time_alone`). A divider always comes with a header (a new day is not a continuation, nor is a record under the `New` line). The `New` line is a divider too, a `New` span, `New` alone or ` · New` after the day on the one line where both fall on a record (`project_tests::the_new_line_is_a_dividers_and_shares_the_days`). The header is the name, the badge if any, then the time alone, `h:mm AM` whatever the day (the day is the divider's): the badge (`APP` for a Slack app, `AGENT` for a row's agent, none for the legacy `drawer` origin) is a span of its own kind drawn from the record's `origin` alone (`the_badge_comes_from_the_origin_and_no_text_draws_one`), so no name or body can produce one. A thread's summary is the record's meta line of its reply count (or of its new replies where they are more, above), `2 replies` (`1 reply`, a `Replies` span), and with `latest_reply` the `Last` span `   Last reply today at 2:44 PM`, `yesterday at …` or `Nov 9 at …` (the year after the date for another year), by the same `day_word` (`project_tests::the_thread_summary_reads_as_slacks`). A record continues its author's group, and has no header, when `project` is given the record before it among the held records and both have one author id, name and origin, one local day and times under `GROUP_GAP` (300 s, in whole seconds) apart (`continues`; the oldest record held always starts a group; a tombstone groups like any record, and its notice follows the group alone; `project_tests::a_message_continues_its_authors_group_within_five_minutes_on_the_same_day`); a continuation is body and meta spans alone, so a body that imitates a header is still body text (`a_body_that_imitates_a_header_draws_no_tile_and_no_time`). `GROUP_GAP` is one constant resting on Slack's rule as remembered: no published source states it (look plan, premise PA), and only a person's test in the desktop app can confirm it. The time is added to the stamp as integers (`when`, which only the compose line's `reply in thread of` uses now, is `h:mm AM` for today's local date, `Nov 9 2:14 PM` for an earlier day of the year and with the year for another; `project_tests::a_time_is_twelve_hour_as_slack_shows_it`; a stamp out of chrono's range shows as its own text, never a panic).
  Limits: a record's spans depend on the record before it, so the buffer cache's key changes when a neighbor does, and a page that joins above the top record can take that record's header off, which moves that record's text and every record below it up by its header and its divider (a continuation of the page's last record carries neither), under a fixed anchor, and the reverse: the oldest held record always starts a group and a day, so when the oldest leave (at the 276 ceiling) the new oldest gains a header and a divider and the records below it move down by both (`view_tests::a_page_above_moves_every_record_below_it_by_its_header_and_divider`); one fixed offset serves every stamp, so a post from before a daylight saving change shows an hour off, and the day a group or a divider ends at is that offset's, which near a change can put `Today` or `Yesterday` an hour from where the person's clock puts it; a name made only of removed characters shows empty (a file name so made shows `[a file]`); what stays in a name includes the soft hyphen, tag characters, U+180E and U+206A to U+206F, none of which breaks the header line.
  An edited message (`ChatRecord::edited`) ends its body with an `Edited` span, `(edited)` at 12/15 in the muted color, after a space on the line of its last word, and on its own line after a block or a quote (inside the panel it would read as code), before the meta lines; a deleted message shows none, and no typed text becomes an `Edited` span (`project_tests::an_edited_message_ends_with_edited`). The copy leaves it out, because it is Slack's mark and not the poster's text: its span carries a glyph flag (`UNCOPIED_RUN`, which a thread's new replies carry too), `shown_line` cuts a line at the first span with it (the space before it goes too), and the marked message's copy drops the line it is alone on, so a drag over the line, and the marked copy of a one-line message, a block or a quote, give the poster's text (`view_tests::a_copy_leaves_out_edited`); a message with nothing else has nothing to copy. Its look is pinned in `view_tests::the_header_is_the_bold_name_and_a_smaller_muted_time`.
  `view.rs` is the view (`ChatView`, with `ChatDrawer::layout` and `areas`): `place` puts the records in the drawer's body, upward from the newest at the
  bottom while following (the anchor is `None`) and downward from the anchor otherwise, and asks a record's height only when that record reaches the body. A record is shaped by
  `set_buffer_rich_text` from `project`'s spans, each kind with its own style (`attrs`: the name's, the time's and the badge's differ from the body's, so a body line that imitates a header looks like a body). The time is 12/15 and the badge 10/15 of the body's size, and each keeps the body's line height in its metrics, so the header line is as tall as a body line (cosmic-text takes a line's height from the glyphs that set one; `view_tests::the_header_is_the_bold_name_and_a_smaller_muted_time`). A divider is a lead line on its own line height (`DAY_PX`, 30 px at text scale 1), its label 13/15 of the body's size and bold, centered in the text's width by the line's alignment (so the pill sits half the gutter right of the body's middle); its label's run, with its padding of three no-break spaces each side, carries the `DAY` glyph flag, and `backs` draws around it a pill a body line tall (a `LOW` border and the ground a pixel in) and a 1 px `LOW` rule from the tile's left distance to the pill and from the pill to the same distance from the right edge (both in the count's ink where the line says `New`), so none is text (`view_tests::a_divider_is_a_pill_with_a_rule_to_each_side`); the mark's band and bar and the group's tile start below the divider's lines (a drawer too narrow for the label wraps it into more than one line, each with its own pill, and `Shaped` takes the divider's height from the shaped lines, so nothing assumes one), and a group's first record is at least as tall as its divider and tile. A thread summary's spans are 13/15, the count bold in the accent and the rest muted, on a line of the body's height (`a_thread_summary_is_its_own_line_in_the_accent_and_the_muted_color`). A gutter (`GUTTER_PX`, 52 px at text scale 1) lies left of every record: the buffers are shaped at the width right of it, and the areas, the selection's lend, the press and a glyph's place all take the text's rectangle from the one function `text_rect`, so a press in the gutter selects nothing. A group's first record draws a 34 px square tile in the gutter, colored by an FNV-1a hash of its author's id and name over eight fixed colors, from the author fields alone and never from text; it carries no letter (a letter needs a second text area per header, which waits with avatars; `view_tests::a_tile_starts_each_group_and_no_text_draws_one`); a group's first record is at least as tall as its tile, so a header alone (an empty text) does not run the tile into the next record (`view_tests::a_header_alone_is_as_tall_as_its_tile`). A marked continuation shows its time, `h:mm`, at 11/15 of the body's size in the muted color, right-aligned in the gutter, as one small buffer the view keeps and shapes again only when its text or the scale changes (`the_marked_continuation_shows_its_time_in_the_gutter`). Each `Shaped` records its lead (the divider's line if any and the header's if any: 2, 1 or 0) and the divider's height; a press selects from line `lead` on, a drag's end never goes above it, and the marked message's copy skips `lead` lines (`a_continuations_first_line_selects_and_a_header_never_does`, `the_marked_text_skips_only_the_lead`, `a_divider_is_neither_selected_nor_copied`). The palette is one table of constants in `view.rs`, from Slack Kit's dark mode chart; the contract holds none of its values, and the view tests assert them. The view's rectangles (`ChatView::backs`) are `CellQuad`s of the cell backgrounds' palette, which paints first in the pass: the background of the drawer's inside (body and compose foot), then per placed record a rule above it, its mark band and bar (2 px at text scale 1, scaled with the text: `the_marks_bar_follows_the_text_scale`), the group's tile and its badges, and last the selection; all but the background are clipped to the body, and none is drawn while the chat is hidden (`view_tests::every_rect_is_inside_the_body_and_the_background_covers_the_drawer`). The rule is Slack's line between messages: one pixel tall at every text scale, in the top pixel of the record below it and across the body's whole width, gutter included (Slack's runs the message's width), in `RULE`, a step between the ground and `LOW` chosen here, not read from the chart; it is drawn above every placed record but the first and one that starts with a day divider (whose own rule separates the two), so a grouped continuation gets one too (the maintainer asked for a line between each message), and never inside a record. Records abut, so it takes no height: layout, scroll, the hit test, selection and copy are as without it (a press on it is a press on the record below), and the band, every fill and the selection's tint lie over it, so a marked record's band keeps its look and hides its rule (`view_tests::a_rule_lies_between_each_two_messages_but_above_the_first_and_at_a_divider` at scales 1 and 2, `the_rules_move_no_line_and_are_never_selected_or_copied`). A thread's view is the same view, so its parent and replies get the same rules (`thread_tests::a_threads_messages_have_the_channels_rules`). A badge's rectangle is its run of glyphs (`render::text::flagged_runs`, over the `BADGE` glyph flag, tested by `text_tests::flagged_runs_are_found_mid_line_at_a_lines_end_and_across_a_wrap`; a run is the extent of its flagged glyphs that are not a space, so a right-to-left stretch, whose glyphs descend in x, has its rectangle and the space that ends a wrapped line, which can hang past the width, has none: `text_tests::a_flagged_run_covers_its_glyphs_in_a_right_to_left_line_and_leaves_out_a_trailing_blank`), and its padding is two no-break spaces each side, glyphs of the run, so it scales with the text and its left padding is whole where a wrap starts a line with it (`a_badge_keeps_its_rectangle_and_its_padding_where_a_wrap_cuts_the_header`). `ChatDrawer::layout` returns the rectangles of the frame it laid out, and `layout_drawer_px` hands them to `redraw`, which adds them to the chrome's cell backgrounds and builds the palette then, so no rectangle can be the last frame's (`the_layout_returns_this_frames_rectangles`). Inline styles are `styled_attrs`: bold and italic are the face's weight and slant, strike carries the `STRIKE_RUN` glyph flag and code a 14/15 monospace face in orange (the one color not from the chart) with the `CODE_RUN` flag, both on the body's line height; a mention carries the `MENTION_RUN` flag and `backs` draws behind it a `SLUG` fill (the chart's Sky Blue at about 10% over the background), 1 px wider each side than its run and inset like code's, no border (`view_tests::a_mention_draws_its_slug`: user, channel, `@here` and a group wrapped at every half pixel of width from 100 to 140, marked and not, at two scales, the slug cut at the body's edge and under the selection; a link has no rectangle); `backs` draws behind a code run a `LOW` border and a `BAND` fill a pixel in, padded 3 px left and right and inset 2 px above and below, and through a strike run a 1 px rule in the text color at the line's middle, both from `flagged_runs` over the flags, so no text draws one without the styles (`view_tests::code_and_strike_draw_their_rects_from_glyph_flags`, a table over short, wrapped and marked runs, one border, fill and rule per layout line a run spans; `a_drag_across_styled_runs_copies_the_shown_text`; typed code that reads as a badge draws a code box and no badge, `the_badge_comes_from_the_origin_and_no_text_draws_one`); the buffer holds the shown text, so a selection and the marked message's copy give it without markers, a link's label or a mention's name, never a link's URL beside its label (`view_tests::a_copy_gives_the_shown_text`). Limits: a code run's fill is the mark's band's color, so on a marked record only its border shows; a style does not reach across a token's boundary rule (`<@U1>*b*` is literal); an outer style around code (a strike pair around a code run) is dropped, so the code shows alone; a token holding a line feed is one atom, so a style can span that break; a struck link draws the text color's rule, not the link's; the slug is not visible on a marked record (the band and the slug are nearly one color, 1.04 to 1); in a right-to-left paragraph a mention whose `@` and name the bidi order parts around other text draws two slugs; mentions that touch share one slug, since a slug is drawn around a run of flagged glyphs; a link is not underlined and nothing is clickable (a click that opens links would need the URL shown first); a badge is a rectangle with square corners; where a wrap ends a line right after the badge's word, the wrap drops the padding after it (the rectangle still covers the run); the selection's tint (the chart's Sky Blue at 30%) is chosen here, not read from the chart.
  and its buffer is cached by those spans, the width and the text scale; the buffers in view are kept plus up to 64 others, the farthest from the position first. The records
  that cross the body are prepared as clipped `ExtraArea`s appended to the frame's one `extras` vector, before its one `prepare_text`. `no messages` is drawn
  only when the owner's fill is `Complete` and it holds no record (`ChatDrawer::body`, `ChatOwner::no_messages`; not while reading, offline, in a gap or unsupported:
  `view_tests::no_messages_shows_only_for_a_channel_read_whole_and_empty`; the line is the body's words (`Body::words`, one channel for what the drawer says in its body, which the picker also uses), drawn only while Chat is shown, `chrome::view::tests::the_chat_drawer_draws_its_body_and_no_other_drawer_does` and `picker_tests::an_empty_channel_says_no_messages_in_the_body_and_the_picker_and_a_thread_say_otherwise`; `draw_chrome`'s passing the body from State is not asserted by the native fixture, which never shows an empty channel). The order is pinned by `view_tests::the_view_shows_records_oldest_to_newest_from_an_owner_whose_records_arrive_out_of_order`, the cache's farthest-first bound and the top clip by
  `the_view_shows_the_held_records_newest_at_the_bottom_and_shapes_only_what_it_shows`. A reader scrolled up stays put: the anchor is `None` (following the newest) or `(ts, dy)`, the top record's time and its top `dy` below the body's top, so an arrival, an edit that changes any record's height, or a delete elsewhere moves nothing (but see the limits). PageUp and PageDown (`ChatView::scroll`, `Step::Page`) move a third of the body, Alt+Up, Alt+Down and the wheel one line (`LineScroll::Chat`, `chat_wheel`), and `chat.latest` (End, `Scope::Chat`) sets `None`; they act only while the drawer is Chat (`chat_move`, `chat_wheel`), the REPL's Alt+Up and Alt+Down unchanged. Each frame finds the anchor by its time among the held records (an anchor no longer held passes to the nearest newer record at the same `dy`, so a snapshot that replaced every record does too, and with none newer the view follows), then `settle` takes up the records above the top while there is room, drops those wholly above it and makes a position whose newest record is wholly in view `None` (`view_tests::an_anchored_reader_stays_put_through_arrivals_edits_and_deletes`, `the_keys_and_the_wheel_reach_the_view_only_in_the_chat_tenant`). A row change returns the reader to following (`a_row_change_returns_the_reader_to_the_newest`). Keys and the wheel (`ChatDrawer::scroll`, each with `State::scroll_ask`'s instant and length) are kept as line and page counts, with the first one's instant, and the next frame turns them into pixels and asks the view's `ScrollMotion` for them at that instant, so the clock is the key's and the first frame already moves; the same frame spends the motion's share (`ChatView::layout_at`, at the frame's instant, a body's height at most ever owed) into the anchor's `dy` before `settle` takes it up, and `State` keeps frames coming while `ChatView::moving` (`layout_drawer_px`'s `mark_dirty`). With a zero length the frame spends all of it, as before. The motion ends where another rule sets the place or an edge is met: `settle` finding the newest wholly in view (to `FOLLOW_SLACK_PX`, the float noise of the sums, so a scroll that lands on the foot is following) or the oldest record's top at the body's top with older still owed, `chat.latest` and a row change (`latest`, `reset`), a thread's open (`park`: the parked view keeps nothing asked or owed, so it comes back at rest) and its close, a mark key that moves the view with a zero length (a mark already in view leaves the glide alone), and the drawer being hidden; an arrival while following moves at once, and one while anchored moves nothing. A first frame that spends nothing, or only the slack (at the key's own instant or within microseconds of it), does not end it (`view_tests::a_page_is_spent_over_frames_and_an_arrival_moves_nothing`, `following_the_newest_or_reaching_the_oldest_drops_what_is_owed`, `a_move_by_another_rule_ends_the_motion_where_it_is`, `a_position_within_the_float_noise_of_the_newest_is_following`, `the_clock_is_the_first_keys_and_no_more_than_a_body_is_owed`, `thread_tests::a_thread_opening_or_closing_leaves_nothing_owed`; the State glue by the chat witness, which sets its own 150 ms for the wheel (through `mouse_wheel`), Alt+Up and End, clears the pacer before each frame so that the frame's own `mark_dirty` in `layout_drawer_px` is what it sees, and takes frames until the motion rests before each check of where it landed; the keys it presses go through `chat_apply`, but Alt+Up's call in `scroll_line_chords` needs a winit key event the witness cannot make, so the witness retypes it and that call site rests on reading). Alt+Up and Alt+Down reach the chat through `line_scroll_target` (focus in the drawer, Chat shown). Limits: a reader parked on the oldest held record stays on it while the store passes 256, but only to 276 (`CEILING`); past that the oldest go and the reader moves by the rule for an anchor no longer held; a delete or an edit that brings the newest wholly into view returns the reader to following, which can move the text by at most the height lost; a record taller than the body shows its end.
  The message mark (B5o): `ChatView::mark` (`Option<Ts>`, the marked record by its time) is always a held record in view. `chat.mark_older` and `chat.mark_newer` (ArrowUp, ArrowDown, `Scope::Chat`, so every other pane keeps its ArrowUp and ArrowDown and Alt+Up and Alt+Down stay the scroll's) are queued in order by `ChatView::mark` and spent by the next frame in `ChatView::layout`, which folds them one at a time, each with its clamp (limit: keys pressed before one frame apply the scroll first and the mark keys after, so a mark key then shows the mark where it was, not where the scroll left it); with no mark a key marks the newest, `mark_newer` on the newest and `mark_older` on the oldest stay. A mark moved out of the body moves the position: a record crossing or above the top puts its top at the body's top, one crossing or below the foot its bottom at the foot (the newest wholly in view gives `None` by `settle`). A record taller than the body is read through: reached from a newer record, or from no mark, it shows its end, from an older one its top, and a key moves the view within it by PageUp's and PageDown's step until its top (`mark_older`) or its end (`mark_newer`) is in view, and only the next key moves the mark (`view_tests::a_marked_record_taller_than_the_body_is_read_through`). Each key is judged where the ones before it leave the view at rest, also while a mark key's glide is still arriving (`keys_inside_a_tall_record_ease_and_rest_where_they_rest_at_once`). That move eases: the frame asks the view's `ScrollMotion` for the way from where the view is to that place (`distance`) less what it still owes, with the first mark key's instant and length (`ChatDrawer::mark`, from `State::scroll_ask`), so it rests where the move at once rests and a run of presses carries on from where the view is; with a zero length it moves at once, and until the motion rests (`marking`, cleared by a scroll's ask) the mark stays where the key put it, outside the clamp below (`view_tests::an_arrow_that_marks_out_of_view_eases_there`, `a_move_by_another_rule_ends_the_motion_where_it_is`). "In view" is the record's first line inside the body (top at or below the body's top, its one line at or above the foot, measured from where its band starts, below its divider, each to `FOLLOW_SLACK_PX`, so a glide whose spends land a hair past a record's top keeps the mark on it), or any part of a marked record taller than the body: a frame that leaves the mark's first line outside the body (a scroll, an arrival, a resize) moves it to the nearest placed record whose first line is inside, and when none is (a tall record crosses the top and the next one's first line is below the foot) to the first placed record, the one crossing the top, which covers all of the body but at most one line (`view_tests::the_marks_first_line_is_inside_the_body`, `mark_keys_fold_one_at_a_time`). A body or a text scale that changed (the prompt's rows, the panel's height, a resize, the text size) never hides the end of the marked record: where the last frame showed that end and this one would not, the record's bottom is put at the foot; a view that follows the newest keeps the newest's end there by `place`, and a reader scrolled up with the mark's end out of view stays put (`view_tests::a_prompt_that_grows_covers_no_end_that_was_in_view`). Each frame finds the mark by its time as the anchor is found (one function, `find`), so a mark no longer held (a resync, the trim; a live delete keeps a tombstone held) passes to the nearest newer held record or to none, in that one place. A row change clears the mark and its keys with the position (`ChatView::reset`, from `ChatDrawer::tick`); End does not, and the frame then moves the mark into view. The mark is drawn as a full-width band with a bar at its left edge (`backs`), not as a style of the record's spans, so it is no part of the span cache's key and a move restyles and reshapes nothing (`view_tests::the_mark_is_a_band_and_moving_it_keeps_the_selection`, `the_mark_is_a_held_record_and_in_view`, `a_row_change_clears_the_mark`, `the_keys_and_the_wheel_reach_the_view_only_in_the_chat_tenant`). The draft edits on typed text, Space, Backspace, `chat.newline` and paste only, so the arrows never edit it.
  The thread view (B5p): `chat.thread_open` (ArrowRight, `Scope::Chat`) opens the marked message's thread (`ChatDrawer::open_thread`, only with a mark and no thread open): `thread.rs`'s `Thread` keeps its own copy of the parent (with its deleted flag, so a deleted parent shows `(message deleted)`), the replies and the channel's parked `ChatView` (position, mark, shaped buffers), which returns at close; `ChatDrawer::thread` is the one switch for which collection the drawer shows, `ChatDrawer::layout` places the thread's records instead of the channel's, so the thread has a view of its own and the same view code. The thread is read whole: `chat.history {target, thread: parent, limit: 20}` and its `next` cursor, one read at a time through the reads-in-flight set; a reply is taken only while it equals the read in flight for that host (replies are matched by value, so one for a closed thread or another's changes nothing), and only records whose `thread_ts` is the parent's join, sorted by time with repeats by `ts` dropped (within a page and across pages), the parent once, as the thread's copy. A thread closed and opened again while its first read is in flight waits for the old read to leave the set, and the old reply fills nothing (`close_thread` abandons it). A refused read is asked again after `PACE`, or `LIMITED_PACE` for `limited`, by `tick`, and the title names the code. The thread holds at most `HELD` = 156 records, parent included, and shares the drawer's 256 with the channel: `ChatOwner::reserve` tells the owner how many the thread holds, the channel's store keeps `KEPT - reserved` (so its oldest give way, its newest 100 never), a channel page in flight joins only within that share (`a_reserve_takes_room_from_the_channels_oldest_and_gives_it_back`, at the owner), and while a thread is open the owner holds no anchor and asks for no page. Past `HELD` the walk stops and the title says `the rest of this thread is not shown` (the newest replies are not shown). A channel snapshot never touches the thread's replies. A restart (a link's return, or the reread after a post) clears the replies and shows the parent until the first page returns: a limit. Escape closes it first (`drawer/keys.rs`, then focus returns to the nav on the next Escape), and so does `chat.thread_close` (ArrowLeft, `Scope::Chat`) while the shown row's draft is empty (`ChatDrawer::leave_thread`; with any draft text, or no thread open, it does nothing and closes nothing: `thread_tests::left_closes_the_thread_only_over_an_empty_draft`); a row switch (`tick`'s row change) and hiding the drawer (`hide`, also Help opened over the chat) close it; a link's end leaves it open while the re-resolve finds the same channel (another channel, unmapped or a refusal closes it, as the watch stops) and its walk starts again at `Connected`. The title reads ` chat · <channel> · thread `, then the thread's words (a refusal, `Ship of Tools on <computer> has no chat: update it` for an unsupported reply, the cut), then the words of the link and the watch (not connected, a gap, a refusal), which stay over a thread, each phrase separated by ` · `; the channel's older-pages words and `no messages` are not shown while a thread is. A draft begun in an open thread is that thread's: it posts there with the channel as its target, its compose line reads `reply in thread of h:mm AM` (the parent's time by `project::when`, with its date before it for a parent from another day), and the destination survives a close, a row switch, a reconnect and the thread closing with its channel's watch (the draft's own thread wins in `Compose::edit`: `thread_tests::a_draft_posts_to_the_destination_it_was_begun_in` drives the close, the reconnect, a row switch and a refused re-resolve; the thread's own closing by a row switch and a watch change is `thread_tests::thread_view_compose_and_back_keep_target` and `a_thread_closes_when_its_channels_watch_changes_or_stops`); with no draft the line names where the next would go (the open thread's parent), and a channel draft stays the channel's when a thread opens (`thread_tests::a_draft_posts_to_the_destination_it_was_begun_in`). After the person's own `posted` for a post into the open thread (`Thread::is`, by the Slack thread's identity: host, workspace, channel and parent, whatever row posted; only a `posted` reply, `thread_tests::{only_a_posted_reply_rereads_and_an_empty_draft_names_the_open_thread, a_thread_is_the_one_posted_to_by_host_workspace_channel_and_parent}`), `ChatDrawer::restart_thread` reads it again whole, from its first page (the one restart, also the link's return: it gives up the read in flight first, so an equal reply still coming is dropped and the reread goes out behind it, `thread_tests::a_post_while_the_first_page_is_in_flight_is_read_again_once_it_is_answered`), so the replies are cleared until the first page returns (CHAT-THREAD-REREAD-CLEARS); a post to the channel or to another thread reads nothing. A thread lives only under its channel's watch: `owner_outs` closes it when the watch's target changes or the watch stops (a re-resolve to another channel or to unmapped). Every give-up of a thread read is explicit: `give_up_read` (the link's end, and the first step of `restart_thread`) and `close_thread` abandon the read in flight, so a read held behind an equal one is cancelled and its reply dropped, and `thread_outs` gives up nothing (`thread_tests::{a_reply_repeated_in_a_page_or_across_pages_shows_once, a_thread_closes_when_its_channels_watch_changes_or_stops, a_thread_read_held_behind_an_equal_one_is_cancelled_by_a_link_change, the_threads_title_keeps_its_phrases_apart_and_says_an_unsupported_reply}`). At close the channel's mark is on the parent, or, if a resync dropped the parent, the view's one `find` passes it on (`thread_tests::{thread_view_compose_and_back_keep_target, a_thread_is_read_whole_and_its_replies_match_by_value, a_thread_shares_the_bound_with_the_channel_and_says_what_it_leaves_out}`; Escape's route through `drawer/keys.rs` rests on reading).
  The channel picker (`picker.rs`, `chat.setup`): a row whose resolve answers `unmapped` opens the picker by itself in `ChatDrawer::tick`, and asks `chat.workspaces`, then `chat.channels` of the workspace it opens on, once, only while the drawer has the keys (`State::tick_chat` sets `ChatDrawer::set_focused`), so scanning rows with the drawer shown spends no list read; once per row (Escape, `dismiss_picker`, keeps it closed until the row changes, and so does a project just set to none; a link change does not reopen it). Enter over an unmapped row with nothing typed (`ChatDrawer::send`) and `chat.setup` (`Primary+Shift+k`, `Scope::Chat`, taken in `chat_key`, `State::open_chat_picker`) open it too, the chord for a mapped row as well, where the list also offers `No channel for this project`, after the workspaces (`chat.pair` with no channel); any other stand says its words on the status line, and the picker is never opened for it (`ChatDrawer::open_picker`). While it is open it holds the drawer's one modal slot (above): the channel's view is parked behind it, as a thread parks it, and an open thread and the name prompt are closed (the thread's Left key would give the channel's view back under the picker), so the body holds no record, the title is ` chat · choose this project's channel`, then `  filter: <typed>`, and no compose foot shows (`a_mapped_channels_records_return_when_the_picker_closes`, which pins the thread and the prompt). The list is a tree in the picker's own `TreeView`, drawn by `nav::format_tree_row` as the nav pane draws its trees (`the_channel_list_draws_its_entries_as_the_nav_tree_draws_its_rows`, `the_channel_list_is_a_tree_of_its_workspaces_with_their_channels_beneath`): every running workspace of `chat.workspaces` is a depth-0 row in the daemon's order (by name; `v` open, `>` closed; its name, `workspace <ID>` with none, and `your connected Slack workspace` for an older computer's one); beneath an open workspace come its channels at depth 1 (`>   . #name`, the caret on the cursor's row), case-insensitively narrowed by typing (a leading `#` is ignored; the filter narrows the open workspaces only), each with its mark after its label with ` · ` (a public channel the app is not in: `your Slack app joins it when you pick it`; a private one: `private; your Slack app is in it`), or a note row while there is no channel to show: `reading its channels…`, `could not list its channels`, `no channel your Slack app can see`, `no channel matches`, and last, where Slack's list was cut at its bound, `More channels exist than are listed: paste a channel's link to pick one.` (`a_workspaces_rows_say_what_its_list_holds`); then at depth 0 `No channel for this project` (a mapped row, over an empty filter) and `Connect a Slack workspace` (over an empty filter: `add a Slack workspace, or give one new Slack codes`, which opens the Connect step; `Connect Slack again` for an older computer). A row's id is `chat-ws:<workspace>` (the workspace empty for an older computer), `chat-ws:<workspace>/<channel>`, `chat-ws:<workspace>/(note)`, `chat-ws:<workspace>/(more)`, `chat:none` or `chat:connect`, and Enter reads the cursored row's kind and payload (`Picker::pick_of`). The picker holds the set of open workspaces (`Picker::open`) and rebuilds the whole tree from it and the held lists at each change (`rows`, `install`), marking each open row expanded first so that `TreeView::set_flat` keeps its channels. **Workspaces open in place** (`Picker`'s `Places`): the workspace the picker opens on is open at the start and the cursor begins on its row: the row's own workspace (`RowChannel::workspace`, the last answer's), or the one a connect just made, when that runs, else the default, else the first. The keys (`picker_key` through the pure `picker_arrow`, which no held key moves and which leaves every other key to the prompt, so none falls through to the thread keys: `the_pickers_keys_open_close_and_choose_as_the_nav_trees_do`): Up and Down move the cursor over every row; ArrowRight (`ChatDrawer::picker_open`) opens the closed workspace under the cursor and does nothing on any other row; ArrowLeft (`picker_close`) closes an open workspace under the cursor, goes from a row beneath one to its workspace's row, and does nothing on a row at the top; Enter picks a channel, `No channel for this project` or the Connect step, opens a closed workspace as Right does, and does nothing on an open workspace or a note. Each workspace's list is kept from its ask (`Picker::lists`: one per workspace this picker asked, so at most the hub's 8, dropped with the picker). A list is asked at the opening (for the workspace the picker opens on), when a closed workspace with no list is opened, and when one whose list failed is opened again (so once more at each opening while it keeps failing); it is not asked when a workspace whose list is held or still being read is opened, which shows that list at once or reading. A list answered while its workspace is closed is kept and not shown, and its opening shows it with no read (`a_list_for_a_closed_workspace_is_kept_and_shown_at_its_opening_with_no_ask`); a list answered for a workspace this picker never asked is dropped, and a second `chat.workspaces` answer is ignored. Opening and closing are allowed while a pair is in flight: the pair's answer is read against the workspace of the row it was picked on (`Picker::sent`), whichever row the cursor is on then (`left_and_right_move_while_a_pair_is_answered_and_its_words_name_its_own_workspace`). A pick names the workspace of its row; a pasted id, and a Copy link, which names none, pair in the workspace the cursor is in, else the one the picker opened on; a link that names a running workspace pairs in it; `No channel for this project` unpairs in the project's own workspace when it runs, else the one the picker opened on; an older computer's daemon is named none (`a_pick_and_a_paste_name_their_own_workspace`). The head starts with the words of each list that was refused (`could not list the channels of the Slack workspace <name>: <why>`, `Ship of Tools on <computer> is too old to list channels: update it`, an older computer's `could not list the channels: <why>`), then, for a mapped row whose project's own workspace has a whole list (not one cut at its bound) that lacks the row's channel, whichever row the cursor is on (`Picker::current`, `missing_words`), that channel, why it is missing, how to keep it and how to change it (`your Slack app` is said what it is once, at its first use: there, else in the head's first sentence), then, with several workspaces, that these are the n Slack workspaces the chat on the computer is connected to, each with the channels your Slack app can see in it, and Connect a Slack workspace is at the end, and with one, whose channels these are and how to add another; what `your Slack app` is (the bot you make for yourself in each workspace, which reads only the channels it is in; picking a public one adds it there), and that a private channel is listed only once someone in it invites the app, with what to type in Slack, naming the Slack app of the cursor's workspace (with several workspaces, `For <workspace>:` says whose) and to press Esc and open the list again, since closing and opening a workspace shows the list it holds (`private_words`, in the head, which a short drawer shows before the guide; `the_trees_words_name_its_workspaces_and_its_keys`, `the_missing_channel_is_said_only_of_a_whole_list_of_its_own_workspace`). The guide says that typing narrows the channels of the open workspaces, and names Right to open a Slack workspace and Left to close it. None running (a race) says so with the log pointer and offers the Connect step alone; a `chat.workspaces` refused says why and offers it alone (`the_picker_opens_on_the_rows_workspace_and_says_each_place`). An older computer's daemon answers `chat.workspaces` `Unsupported`: the picker has its one workspace row open and asks its list, the head says that Ship of Tools there is too old to connect more than one Slack workspace and who can update it, the last row is `Connect Slack again` (`connect again with new Slack codes (same workspace)`), and the guide ends by pointing at the manual page `Setting up Slack`, F1 then Enter, for moving the chat to another workspace. Below the rows the guide; the screens win over the plan's members-first order, so the channels are alphabetical; `Body::rows` is the one layout: the head, a window of the rows that keeps the cursor in view (three rows at least) and the guide, wrapped, cut at the drawer's height, each row with its `Tone` (`Words` in the default style; `Row` and `Cursor` through `chrome::nav_body::tree_row_style`, the one style function the nav's plain rows share: light yellow on the cursor's row, dim on every other; `chrome::view_tests::the_channel_lists_rows_take_the_nav_trees_cursor_and_plain_styles`), and `Body::lines`, for the tests, is its texts (`the_picker_lists_channels_by_name_with_their_marks_and_says_how_a_private_one_appears`, `the_body_draws_the_choice_in_view_and_the_guide_below_it`). `No channel for this project` shows only over an empty filter, so a narrowed list never unpairs. The cursor begins on the opened workspace's row, and when that workspace's list first arrives it goes to its first channel, unless a key moved it first (`Picker::land`: set when the workspaces are answered, cleared by an Up or Down that moves the cursor, by an edit, and by that first list; `the_cursor_lands_on_a_channel_and_never_falls_on_no_channel_for_this_project`); a workspace opened by Right keeps the cursor on its row; a row that goes (a note replaced by channels) sends the cursor to its workspace's row; an edit puts it on the first channel shown, else on the first row; otherwise it stays on its row by id (`a_list_answered_again_keeps_the_cursor_on_its_channel`). The first row is a workspace row whenever one runs, so the cursor never falls on `No channel for this project` and Enter pressed first never unpairs; with no workspace running, or `chat.workspaces` refused, Connect is the only row and the cursor is on it. The keys: the drawer's two prompts, the posting name and the picker's filter, share one machine (`prompt_step`, `PromptStep`, `prompt_key` in `mod.rs`: Enter, Escape, paste, the draft's edits, a held Enter, Escape or paste taken and ignored; a reading key is not a prompt's), each caller only saying what the step does, so a third prompt (a token step) adds an `act` closure, not a copy (`compose_tests::prompt_step_says_what_each_key_is_to_a_prompt`, `picker_tests::a_prompt_takes_the_keys_that_edit_and_close_it_and_leaves_the_rest_to_the_drawer`); `picker_key` runs before the name prompt and takes ArrowUp and ArrowDown too, and every other key reaches the drawer. Enter sends one `chat.pair {row, workspace, channel}`, in the workspace of the picked row (none for an older computer's); a paste is a channel id or a link whose last path segment is one, in Slack's shape (`C` or `G`, then capitals and digits, eight characters at least, so a word or a secret that begins with C or G is no channel), picked the same way, in the workspace the segment before it names (`T` or `E`, the same shape: the browser's `app.slack.com/client/T.../C...`) when that one runs, refused with words when it names one that does not, and in the workspace the cursor is in when it names none (Slack's Copy link, `<domain>.slack.com/archives/C...`); a paste is refused while the picker still reads which workspaces run and when none runs, since its workspace could not be told from the cursor's (`a_pick_and_a_paste_name_their_own_workspace`), and any other paste is refused on the status line and goes nowhere (`typing_filters_and_enter_pairs_once`, `a_pasted_channel_link_pairs_its_id_and_any_other_paste_goes_nowhere`). One pair is in flight at a time, held by the drawer (`ChatDrawer::pair_sent`), not the picker: Escape and a reopened picker cannot send a second, and a reply for an older pick never closes a newer picker, which closes only on the pair it sent (`one_pair_is_in_flight_across_escape_and_a_reopened_picker_is_never_closed_by_an_older_reply`). Any pair reply, and a pair that may have been made (`PairUnknown`), makes the row resolve again at once (`RowChannel::resolve_again`); a pair made closes the picker, and a refusal leaves the list and says why on the status line, only while the pair's row is the one shown (`a_late_refusal_for_another_row_says_nothing`): `not_in_channel` says to invite the app, for a private channel (by the list of the workspace the pair went to) and, with the words that the app could not join, for a public one, the app being that workspace's (`Picker::pair_app`); `no_such_channel` names the workspace the pair went to and, with several, that Right on another workspace in the list shows its channels, and says that a private channel the app is not in is refused alike, with the invite (`Picker::no_such_channel`). A request that could not be queued is told it was refused `unavailable` through one table (`drawer::never_written`, fed to `on_evt` by `with_chat`, for a post, a pair, a channel list and the workspaces read), so the picker and the post are never left waiting (`picker_tests::a_request_that_could_not_be_queued_is_told_it_was_refused_unavailable`, which reaches the table and the picker, not `State::with_chat`'s call, which needs a window). `a_pair_reply_resolves_the_row_again_and_not_in_channel_says_to_invite`, `the_setup_chord_offers_no_channel_after_the_workspaces_on_a_mapped_row`, `the_picker_belongs_to_its_row_and_link_and_opens_by_itself_once_while_the_drawer_has_the_keys`. The unmapped row's title is ` chat · no channel ` and its body says `this project has no channel: press Enter to pick one`. The foot under an empty draft says `> type a message and press Enter to post it` and, until this computer's first post, under it, how the post appears and the chord that changes the channel (`ComposeText::Hint`, `compose_tests::an_empty_draft_shows_what_to_type_and_the_chord_that_changes_the_channel`); the chord is the default's, `Cmd` on macOS, whatever it is rebound to. The Chat hint bar names `chat.setup` after the draft's keys and names nothing of them while the picker is open (`help::Context::chat_picking`, `keybindings_tests::the_chat_border_names_the_chord_and_goes_quiet_while_the_picker_is_open`). The invite line names the person's own app (`slack_app_name`, the Connect step's). PageUp, PageDown, the wheel, Alt+Up and Alt+Down scroll its body as any modal's (above). Limits: End does nothing in the list; a held list is not read again while the picker stays open (closing and opening a workspace shows it as it was), so a channel made in Slack meanwhile, or a workspace that stopped, shows only when the list is closed and opened again, and a workspace whose answer never comes reads until then; the channels are sorted again at each install of the rows (a list answer, an edit, an opening or closing); the plain rows are dim on the drawer's ground, which no person has seen in a window (contrast 4.5 to 1 by arithmetic).
  `compose.rs` holds the draft (`Compose`, one `Draft` per canonical row; `compose_tests::the_draft_keeps_its_destination_and_its_escaped_bound`). It holds only what wire's `post_text_fits` admits (the escaped form within 8 KiB, so the post reads back whole): a typed key or a paste past it is refused whole, with a status line, and the draft is as it was (an oversized first paste begins none). Its destination (target and thread) is the channel the title names (`ChatDrawer::draft_target`, the one rule of where a draft begins: the watched channel, or until the row's resolve is answered the channel drawn from memory, as the first-frame rule says), and the thread open if any, at the first character and kept through any change of view; an emptied draft is dropped and follows the view again. Typing and pasting make CR LF and CR into LF, keep tab and drop every other control character (C0, DEL and C1), which is exactly what the drawer cannot show. `draft_edit` says which key edits it: a typed character or Space only where `chord_types_text` (`input/mod.rs`, also the editor's) says the chord types (AltGr does, Ctrl+a does not) and only when the key resolved to no action, Backspace (also with Ctrl) deleting one character, and `chat.newline` (Shift+Enter); `chat.send` (Enter, Chat scope) posts. In the Chat tenant (`DrawerInput::Chat`) `chat_key` sends a key or a paste to `ChatDrawer::edit`, which is given the row the chat shows at that key (`wanted_row`), not the last frame's, and begins a draft in `draft_target`'s channel for that row, only when it is the row the frame follows (`compose_tests::the_wired_draft_is_the_shown_rows_and_begins_in_its_own_watch`, `open_tests::a_key_for_another_row_never_begins_a_draft_in_the_drawn_channel`); a refusal goes to the status line. A listing's retired rows drop their drafts (`ChatDrawer::retire`, called from `reconcile_pending_results`). The compose rows sit at the foot of the drawer (`compose_rows`, over `ComposeText` that `ChatDrawer::compose_text` builds once a frame and only while Chat is shown): `> ` and the draft's last three rows, each line of the draft (through `cell_lines`) wrapped to the drawer's width with `wrap_status`, a cursor block ending the last while the drawer has focus, then at most one row, for what the title does not say, with how many rows are not shown: `reply in thread of h:mm AM` for a draft begun in a thread (and, with no draft, for an open thread), followed by ` in <channel>` when the draft's channel is not the one the title names, or `to <channel>` for a channel draft while a thread is open or when its channel is not the one the title names; the channel the foot names is the one the title names, spelled `#name` when the answer named it and by its id otherwise (the title also names the workspace, and with its short name spells the channel without the `#`). The row says nothing of the destination only when the draft has no thread, none is open and its channel is the one the title names (`thread_tests::the_foot_is_silent_only_when_the_title_shows_the_drafts_destination`, over draft kind, view and a remapped row; `the_foot_names_the_channel_the_title_names`), so the foot is at most four rows, and as few as the draft's own rows when nothing is said and none is hidden (`need_row`); in a drawer shorter than that, when that row is needed, it keeps one draft row fewer than its height, counting the rows it dropped, and that row is the last dropped (`compose_tests::a_foot_with_no_destination_has_a_row_only_for_what_it_cannot_show`); none while no channel is known (`compose_tests::the_compose_rows_show_the_draft_wrapped_to_the_drawer_and_counted`, which also asserts the draft's exact text; `chrome::view::tests::the_chat_drawer_draws_its_compose_rows_at_its_foot_and_no_other_drawer_does`). The chrome draws them and reports their number (`ChromeView::chat_foot`, kept by `ChatDrawer::set_foot`), and the records' body is that many rows shorter (`layout_drawer_px`). Limits, each needing a window: the keys hook's paste branch (the clipboard read), `chat_key`'s `last_key` and `edit_chat_draft`'s status line, the call from the listing to `retire`, the editor's call of `chord_types_text`, the records' body being shorter by the compose rows (`layout_drawer_px`), the cursor block shown only while the drawer has focus, and the compose text built only while Chat is shown (both in `draw_chrome`); the draft is kept in memory only.
  Posting (B5m): `chat.send` (Enter) reaches `chat_key`, which calls `State::send_chat_draft`, then `ChatDrawer::send` with `Settings::chat_name` (`[chat] name`; unset or blank is `None`, the one check of the name, and the window holds no copy of the door's rule; the name is asked for and sent only when the post goes out under it: a hub whose hello says `posts_as_person` reads none, so Enter there asks for no name, whatever is saved, and sends an empty `name`, as a file's post does, while an older hub's Enter with no name opens the foot's prompt: `compose_tests::enter_posts_with_no_prompt_and_no_name_when_the_daemon_posts_as_the_person`, `enter_with_no_name_opens_the_prompt_and_sends_nothing_until_the_next_enter`). It sends one `chat.post` (the draft's target and thread, `kind: person`, the name, the plain draft as `text`, which the window never escapes: the door does) only for a non-blank draft, with no post waiting and no `limited` wait running (`compose_tests::compose_retains_refused_limited_and_unknown_drafts`). While it waits the owner holds it, the draft refuses edits and a second Enter with `posting…` on the status line, and only `ChatOwner::on_posted` for the post it awaits, when the reply is `posted`, returns the row whose draft the drawer clears; a `posted` reply's `mentioned` and `unlinked` (chat guarantee 35) are said on the status line, `posted` and wire's `told_words` (`; mentioned <n>: <entries>; not linked: <name> (<reason>[, <n>: <candidates>])`, entries printed as the daemon made them, in double quotes, which are always structure, a count before each list; `drawer::told`), and after a file's `shared <name> to <channel>` (`compose_tests::a_post_made_names_whom_it_mentioned_and_what_was_not_linked`). Every other outcome keeps the draft and says why on the status line: the owner reports each outcome it takes (`take_report`, so a repeated one is said again) and `ChatDrawer::take_notice`, taken in `with_chat`, carries the words. A refused `bad_request` says the chat name is not valid and names `[chat] name` (the window checks `post_text_fits`, so the name is the door's reason), `limited` says the seconds left (`about` while the wait is a guess) and the owner refuses Enter until it ends, `unknown` says to check the channel before sending again, and `PostNotSent` (fe-net: the connection's hello did not say `posts_plain_text`) says to update Ship of Tools on the computer that runs the agents. Enter and Shift+Enter resolve in the Chat alone to `chat.send` and `chat.newline` and keep every other pane's action, and the Chat border names Enter (`keybindings_tests::enter_and_shift_enter_resolve_in_every_context_and_the_chat_border_names_them`). A post `send_to` refuses is reported to the owner as `Refused(Unavailable)` by `with_chat`. The native fixture pins Enter's resolution in the Chat pane and `send_chat_draft`'s one `ChatPost` (thread `None`). Posting a file (goal 3 of the figures plan): `chat.post_file` (`Primary+u`, Chat scope) reaches `State::send_chat_file`, which hands `ChatDrawer::send_file` the installed preview's node (`InstalledPreviewSource::node_id`; the chat's row and the preview's are both the selected row), and it sends one `chat.post_file` of kind `person` (no name: the person's own token names them) with the draft's text as `comment` (none for a blank or no draft), into the draft's destination, else the watched channel and the open thread. Neither post key posts while the picker, the Connect step or the name prompt holds the drawer (`ChatDrawer::may_post`, asked first by `send` and `send_file`: `compose_tests::no_post_key_posts_behind_the_picker_or_the_name_prompt`), and a held key never posts, opens a screen, copies or pastes again (`chat_chord`, the pure choice `chat_key` acts on: `a_held_chat_chord_never_posts_again`); a held post key would otherwise post the same file at every reply. Both kinds take the owner's one post slot (`Posting`) and settle through one outcome table (`PostReply`, `ChatOwner::on_posted`, `ChatDrawer::settle`: `thread_tests::a_post_of_either_kind_settles_by_one_table`): `posted` (a file's with or without a `ts`) alone clears the draft and reads an open thread again, `no_user_token` opens the Connect step, and a file's share says `shared <name> to <channel>` on the status line, since its draft may have been empty; a file post's `bad_request` names the file's name, never `[chat] name`, and its unknown-op answer ends that request alone, never marking the host. A preview with no node, a hub whose hello does not say `posts_as_person`, and a row with no watched channel send nothing and say so (`compose_tests::the_previewed_file_posts_once_with_the_draft_as_its_comment`, `a_preview_with_no_node_posts_nothing`, `thread_tests::a_file_with_no_draft_goes_to_the_open_thread_and_a_blank_draft_is_no_comment`). `State::send_chat_file` tells `send_file` what the preview shows (`Previewed`): the installed node; a picture installed with no node (the raster shown over an installed source: a picture opened from the chat, which is no file of the project); or nothing, which is also the window's start-up picture (a raster with no installed source, shown until a preview installs) and a preview with no node and no picture (the connect preamble's folder). Over the chat's picture the words say what the preview shows, that it is not a file of this project, and to show a file in the preview, then press the key, named by its binding's label; with nothing they say `not posted: the preview shows no file` (`NO_FILE_WORDS`). Both are in `connect_tests::no_project_word_reaches_a_screen` (`compose_tests::a_picture_opened_from_the_chat_posts_nothing_and_says_what_to_do`; the native fixtures `primary_u_over_a_chat_picture_keeps_its_words_through_a_relist_until_the_hold_ends`, which drives `send_chat_file` over an opened picture and checks those words, and `primary_u_over_the_start_picture_says_the_preview_shows_no_file`, run first, over the start-up picture). Limit: `chat_key`'s dispatch of `chat_chord`'s choice needs a key event and no test drives it. Name prompt: Enter with a draft and no `Settings::chat_name` makes `ChatDrawer::send` open `asking` (sending nothing, the draft untouched), and `name_key` (before the reading keys and Escape in `drawer_pane_key`, only while asking) sends keys to `edit_name`, Enter to `State::save_chat_name` and Escape to `cancel_name`; the foot is one row, `Your name for chat posts (saved in settings.toml): <name>`, ending in its tail (`ComposeText::asking`; `compose_tests::enter_with_no_name_asks_for_it_and_sends_nothing_until_the_next_enter`). The prompt's lifetime is the draft's view: each frame `tick` cancels it while the row is not mapped (a changed row, a hidden drawer, no mapping), and `hide` and a link change cancel it, the draft kept (`compose_tests::the_prompt_ends_where_the_view_it_asked_in_ends_and_keeps_the_draft`); reading keys (scroll, mark, thread) still act while it is open. Keys are routed by the pure `name_step` (`name_step_says_what_each_key_is_to_the_prompt`) and the save by `apply_name` (`apply_name_saves_closes_the_prompt_and_the_next_enter_posts_under_it`, on a temporary settings file); `edit_name` refuses a paste with a control character and a name past `MAX_NAME` bytes whole. A refused name or a failed write goes to the status line and the prompt stays open. Name write: `persist::chat_name::save_chat_name` checks the name (`check_chat_name`: trimmed, not empty, no control character, no quote or backslash so the quoted string reads the same in the window's parser, which does not unescape, and the daemon's strict one, and within wire's `MAX_NAME` bytes, which is all the daemon's post refuses), then writes `[chat] name` into `Settings::source` (the file loaded) or platform's per-user `settings.toml`, making the folder, with `write_durable`, every other byte kept (`with_chat_name`: an existing line replaced in place, with its comment and line end but not its indentation, else under an existing `[chat]`, else a new table at the end; a line it adds ends in LF; a leading byte order mark stays), and sets `chat_name` at once. The strict reader is the truth (`checked_text`): the new text is written only when `toml` parses it and its `chat.name` is the name, so a file whose `[chat]` is spelled some way the line scan does not see (quoted, dotted, inline), that names `[chat]` or `name` twice, or that is not valid TOML is refused with words that say how to add the name by hand, and nothing is written. A symlinked file is written through to its target and stays a link; an unreadable file, or one that is not UTF-8, is left as it is; a failure leaves the file and the setting as they were (`chat_name::tests`, each of these a test). The file is the one the window loaded, which may be a `.sot/settings.toml` found from the working directory, so a name written there is read at the next start from that file. Limits: two windows saving at once on one home: the last write wins and a write racing another can fail (platform's `write_durable` names its temporary file by the target); the window's own reader (`merge_text`) is a lenient line scan and is not the strict one; and, each needing a window or a key event: `name_key`'s glue (its order before the reading keys in `drawer_pane_key`, the clipboard read, `last_key`), `State::save_chat_name`'s status line, `chat_key`'s own branch for Enter, the status line showing the words, and `with_chat`'s handling of a post `send_to` refuses (`mod.rs`), which only State reaches and no test drives, and the window wake of fe-net's `answer_locally` (the steady tests' window ignores redraws).
- `drawer/terminal/`: the Terminal tenant (local pty, vt100 helpers).
- `preview/`: PreviewRequests owns request clocks, the fired target, concept follow, driven holds and the crop,
  save and aim transactions; InstalledPreviewSource owns the installed source; State coordinates preview installation,
  shaping and transport (fetch, replies, layout, concept, open).
- `preview/image/`: bitmap previews as quads: figures, overlays, view, ROI, and `words.rs`, a PDF page's words.
- `preview/markdown/`: markdown and source text shaped into cosmic-text buffers; `source_lines.rs` maps a rendered buffer's text to the file lines it came from.
- `preview/editor/`: the in-pane edit buffer.
- `control/`: the fe.command route, its dispatch, the reply bar (`reply_bar.rs`, with State's side in `reply_dispatch.rs`),
  the nav envelope and the file channel.
- `persist/`: settings, config discovery and the resume snapshot.
- `init/`: `State::new` and the field defaults at launch.
- Outside ui/, fe-ui also owns rust/frontend/src/main.rs (argument parsing, the connection set, the `App` build) and
  cli.rs (the `Cli` flags).

## Files
- `mod.rs`: `State` and the module declarations (over 800 lines under standing exemption E11).
- `events.rs`: drain_events routes each IncomingEvt variant to its owner (a `Connected`'s REPL runs still running, with what its hello carried they printed, to the REPL drawer's `on_repl_running`, the rest of it to the session's `on_connected`), forwarding result-tree attempt identities unchanged to the navigation reply handler; event-service scheduling remains owned by the app.
- `connections.rs`: the window's view of its connection set: `send`, `send_to`, `default_host`, `ordered_hosts`.
- `page_proxy.rs`: arming a local listener so a remote daemon's page opens, at a port of the window's own for a page a
  daemon op served, and the URL that opens it (`ensure_proxy_for_url`, `PageSource`, `bind_proxy_listener`).
- `agent_pane/`: the agent pane (its own page).
- `app/`: the winit application and exit path (its own page).
- `chrome/`: the pane chrome (its own page).
- `control/`: agent control of the window (its own page).
- `drawer/`: the bottom drawer (its own page).
- `init/`: building the window's state at launch (its own page).
- `input/`: FocusPrompts, LayoutHelp, their behavior tests, key bindings, help rendering and paste (its own page).
- `nav/`: the navigation pane's trees (its own page).
- `persist/`: settings, discovery and resume state (its own page).
- `preview/`: the preview pane (its own page).
- `render/`: the window's pixels (its own page).
- `session/`: which session row the window is on (its own page).

## Start here
`State` in mod.rs for view state; `app/handler.rs` for the event loop; `app/frame.rs` for one frame; `events.rs` for a
wire reply (then the `on_<variant>` it names); `input/keypress.rs` for a key. Each folder's page says its own rules.
