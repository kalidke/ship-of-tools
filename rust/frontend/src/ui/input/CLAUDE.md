Part of fe-ui: see ../CLAUDE.md.

Mouse routing focuses the agent pane or flowed text preview before starting its selection. A left press outside
each pane clears that owner's selection; motion extends an active drag to the visible edge and release ends it.
The Chat drawer's records are a third pane: `SelectionContext::chat_hit` is a press in the records area (it focuses the
drawer) and names a record and position only on a body line; `press_chat` follows the agent's and the preview's arms, and a
drawing press calls it with none. The pointer never shares a chat selection with the agent. `chat.copy_selection` is a
`Chat`-scope action, so `Primary+c` resolves to it only in the Chat tenant (`drawer::chat::chat_key` takes it before the draft).
The preview uses ShapedPreview's buffer positions and rect, and is selectable only while flowed text is shown.

A bare printable chord stays typed text where the pane consumes text, except while a one-line question stands (the discard,
changed-on-disk and delete questions, an ended chat's among them, and the one that shows a place's whole address): `Context::literal_text` is then false, so the letters the question names (`y`,
`r`, `k`) resolve to its actions, and every other key answers it. `Context::resolve` is the one resolution the key path
(`prepare_keyboard_input`) and the tests call; `consumes_text` stays the fast-typing redirect's test, which still reads
these panes as taking text.

Typing in a pane that takes no text goes to the agent pane (`typing_burst.rs`; the maintainer asked on 2026-12-18, after a
sentence begun in the navigation pane ran `s` and the letters after it as bindings). `route_key_layers` calls
`State::burst_key` before any binding runs, for each key that reaches it; a key the quit question, the reply bar, the home
key or the modifier filter takes earlier neither counts nor clears the count. A key counts only when `burst_key_of` reads it
as text: `Context::consumes_text` (the one decider of where a bare key is typed instead of bound) is
false, the keys' place is not the overview's or its Queue's (`Context::overview`: words typed there were for the page), the key is a character or Space with no Ctrl, Alt or Super (Shift counts), it is not a held key's repeat, and
`key_to_pty_bytes` gives its bytes; any other key, a mouse press (`mouse_input`), a pane that takes text and a change of
the shown session clear the count. With a session shown the window keeps the last four counted keys with the time each was
processed, whether it ran no action in its context (`KeyPress::action` is none) and the nav pane's mode before its binding
ran. At the fourth, if it is within `BURST_WINDOW` (1 s) of the first, the four are not all alike, and at least one ran no
action (so fast use of real bindings, `fmsh` or `nnnp`, is not a sentence), the nav pane stands again as it did before the first
key (`Stood`: its mode, through `enter_mode`, which keeps each mode's own cursor row, since no bare key moves a row; and the way out
of Projects mode, which is the shown session's mode beneath it and the pane that had the keys at the entry), `reveal_agent` ends the wide preview and
`set_focus` moves the focus to the agent pane (in Projects mode the cursor then goes to the shown session's first row, under its project or in the Sandbox, as at a switch: `projects_follow_shown_session`, whose test is `a_switch_or_a_typing_burst_in_projects_mode_puts_the_cursor_on_the_shown_sessions_row`; the overview is never over the agent pane while it has the focus), each key's bytes go through `send_pane_input` in its own call (so a session
still attaching holds one entry per key, as typed keys are held), and the fourth key is `Break`: no binding. Otherwise the
oldest key leaves and the count slides. The numbers are constants; there is no setting and no new word on screen. With no
session shown nothing counts. While the start of a project's chat is out (`ProjectsView::starting`) every key that would count is
`Break` and counts for nothing: the words are for a session no pane shows yet, and the shown session and the tree's letters are
both the wrong place (`words_typed_while_a_chat_is_started_reach_no_other_session`); a standing question still takes its answer.

A burst reaches the agent pane only where that pane is in sight. While the overview covers it (`State::agent_out_of_sight`: `overview_wanted` and what
`overview_cells` says it covers, the two answers the chrome draws by), the cursor is on a row that is not the shown session's, so the person does not see
whose agent would get the words: the four go nowhere, the nav pane stands as before the first, the cursor with it, and the rest of the sentence, its Enter too, goes
nowhere until the person acts, as after an end (`Nowhere::OutOfSight`, below); the status line says so and which key goes to a project's chat. A sentence
begun there stays one when its own letter leaves the mode and uncovers the pane, while no two keys are more than `BURST_WINDOW` apart (`Stood::covered`). A chat the
person has just asked for, whose agent pane is about to take the keys, gets the words (`ProjectsView::keys_owed`). In a wide preview, or beside a maximized pane, the
agent pane is hidden too and the burst is as ever, with the overview over that preview or without: it brings the pane into view before the words go, so
the person sees where. Limits: fewer than four letters, or slower ones, are no burst, so they run the tree's bindings and an Enter after them opens the
row it is on; and a sentence for the agent begun within a second of a mode's key pressed under the overview is taken for one begun there. Tests: `a_sentence_reaches_no_agent_that_is_out_of_sight` (State fixture, `nav/chats_native_fixture_tests.rs`: three sentences, each on an ended
chat's row, a project's and the shown session's own), `with_the_projects_row_closed_a_switch_reaches_the_shown_session_and_a_sentence_no_agent`, and
`a_sentence_begun_under_the_overview_stays_covered_when_its_own_letter_uncovers_the_agent` (`typing_burst_tests.rs`).

What is typed after the shown session has ended goes nowhere, whoever ended it, when the window goes on to another by itself (`State::apply_leave`, which tells
`TypingBurst::session_ended`): it was for the session that is gone, and its Enter would send it to an agent that was never asked. In every pane `burst_key` breaks a key of a sentence, which is a key that types
text (`key_types_text`), Backspace, and an Enter where text came since the person's last act, a repeat of any of them too, and the status line says that typing goes nowhere and what ends that. There is no time in it: it ends at the
person's act, and in one place (`State::person_acted`, which also takes that line back where it still stands): any other key pressed, a chord of the window's or a page's among them, a click, one into a page too, or a session the person goes to (`show_workspace`, `person_driven`). That key or click does what it always does; a
held key's repeats are no act. So an Enter pressed right after a chat was ended by its key, with nothing typed, opens the chat again, as the status line says. Where the keys go is fe-ui's (the move off an ended session). Tests (State fixtures,
`nav/chats_native_fixture_tests.rs`): `what_is_typed_after_an_end_reaches_no_other_session` (a table: who ended it, each pane that had the keys, two modes, three acts) and
`an_enter_after_an_end_is_the_persons_act_where_no_text_came_before_it`.
Limits: a question that stood at the end takes its answer, and what is typed after that answer follows the burst's rule as at any time; Backspace in the tree or a drawer does
nothing while the rule holds; and a web page that keeps the keys through the end, the overview's, hears its typing itself.

Limits of the burst: slower typing than four keys in a second keeps today's behavior (at 400 ms a key,
`star wars` ran the `s` and typed the rest into the agent pane); keys are timed when the window processes them, so a stalled
UI thread can clump slow keys into a burst; a workspace picker, the Monitor or the Widgets drawer open before the burst stays open; the
burst ends the wide preview; only how the nav pane stood is put back, and what a bare key did elsewhere stays (a pin, hidden
files, a preview's zoom, page, drawing, canvas or table position), which is all a bare key can do: every action that
leaves the window's view (a run, a download, an upload, a browser page, a copy, a capture, an execute, ending a session, placing a
session in a project, starting a project's chat or another one, deleting an ended one, opening a place of a project)
takes a `Primary` chord and no bare key, so no first key of a burst starts one, but for Enter, which types no text and starts a session at rest from its row and an ended chat from its own; the first three keys have already run when the fourth arrives, so a person sees them act first. Tests:
`typing_burst_tests.rs` (the count, on explicit instants) and `typing_burst_native_fixture_tests.rs`, State fixtures that
send keys through `page_chord` (the window's key path) in the window_minimized target's `child fixtures`.

A repeat follows its press. `HeldPress` (`keypress.rs`, one field of `State`) is one slot, replaced at every press that reaches
`route_key_layers` and never cleared by a release, so nothing can stay stuck: it says whether that press resolved to a window
action. A repeat of that key is the window's whatever the scope has become and whichever modifiers are still held, since the key
is compared without them (`Pressed::base`): a chord whose Shift is let go before its letter comes on as `Ctrl` and the letter,
or the letter alone, and reaches no program. It acts again only if the press's action and the action it resolves to now both
repeat (`Action::repeats`), and otherwise ends in `route_key_layers`, after the help drawer's own keys and before
any chord or pane, reaching no agent pane, Terminal or REPL drawer, text field or page; so Escape held after it restored a
maximized pane does not reach the agent. While Projects mode holds a session for placing, Escape is `input.cancel`, which lets it
go before Escape would undo a layer (`Context::lets_go`; fe-ui's contract, "Projects mode"). A repeat of a key whose press the window did not take, or with no press seen, ends
only if it resolves to a window action that acts once; a key that is no window action there repeats into the program, and so
does a held key whose press went to the program (a held `Ctrl+a` in the agent pane, whose first press goes there). The list of
actions that repeat is pinned by `held_chord_tests::the_actions_that_repeat_are_exactly_these`: scrolls, moves, zoom and pan, page
turns (`PageNext`, `PagePrev`), `ReplInterrupt` (Julia takes repeated interrupts to force one), history, a draft's newline and
the editor's typing and moves. `EditSave`, `PreviewScalebarToggle` and `ChatThreadOpen` repeated before this rule and act once
now, on purpose: a held save, toggle or open has no use. Fixtures (`held_chord_native_fixture_tests.rs`, in the window_minimized
target's `child fixtures`): `held_window_chord_repeats_stop_at_the_window` repeats every chord a web view can take that the
scope's `Context::allows` and `!repeats()` select, through `repeat_chord`, in the agent pane, the Terminal drawer and the REPL
drawer; `held_repeating_actions_act_again` sends a repeat of every member of the list through `send_key` in a scope that allows
it and sees the router not end it; `a_repeat_follows_its_press` (Escape after a restore, a drawer's own key across its scope
change, a held letter); `a_held_key_that_is_no_window_chord_still_repeats`;
`a_chord_held_while_its_modifiers_are_let_go_stays_the_windows` (every letter chord that acts once, in the three program scopes,
its Shift or all its modifiers let go first).

A key that was down when the keyboard came to the window is a press going on, not a new one, until it is let go. A chord a page
tells moves the keyboard to the window with the key still down, and winit on X11 calls the first repeat it then sees a new press
(its own comment says so), so a chord held from a page acted twice. The system says which keys are down as the keyboard comes, a
synthetic press of each: `HeldPress::goes_on`, asked first of every key event in `keyboard_input`, keeps them (`begun_elsewhere`)
and has a later press of one read as a repeat, for the home key and the questions too. It is the same rule as the Linux view's
helper has for the keys that were down when they came to the page (`rust/webview/CLAUDE.md`, guarantee 15); each side reads the
system, and neither tells the other. Test: `a_key_that_was_down_when_the_keyboard_came_is_no_new_press_until_it_is_let_go`.
Limit: the reading is made when the window handles the change, so a chord let go in the page and pressed again before that is
read as held and does nothing (about 25 ms from press to press; none of 120 lost at 60 ms and more).

Limits of the two rules: chords a web view cannot say (Enter, Tab, a
symbol key) are not in the first table; the fixtures start at `route_key_layers`, so `home_native_key`, `observe_reply_bar` and
`input_continuation` are not driven; a press the quit question, the reply bar or the home key takes leaves the slot at the
earlier press.

The Queue's key and the quit chord. `queue.toggle` (`Ctrl+q`, Ctrl on every system as `home.toggle` is) is a Global key that `window_chords`
gives to `State::queue_key` (fe-ui's contract, "The Queue, opened by its key"), so every pane, the editor and a page of the preview or the overview
give it up; only a question, a prompt and the folder picker keep their own keys, as they do from `projects.toggle` (`Context::allows`), and the
home page, which keeps every key but its own. It opens the Queue over the whole window, whatever drawer is open at any height, and the
drawer is back when it closes; over it a drawer's key shows that drawer as it stands and Help's key opens Help, also where Help was open beneath
(`step_drawer`, `LayoutHelp::help_key`). `quit` (`Ctrl+Shift+q`, Ctrl on every system, since Cmd+Shift+q logs a Mac out) is `Scope::Quit`: every
pane, a program's too, but not while a picker, a prompt or the editor has the keys, as before. No program in a terminal can tell that chord from
`Ctrl+q`, so none loses a key by it, and the hint that said where to press the quit chord instead is gone. Both are last in the catalog, the
quit before the Queue: an action a person binds to either chord wins it where that action is allowed, and a keys file that still has
`quit = "Primary+q"`, the default through 0.7, closes the window with it on Linux and Windows and leaves the Queue without a key until the person gives it one. Tests:
`ctrl_q_is_the_queues_key_in_every_pane`, `ctrl_shift_q_quits_from_every_pane`,
`a_keys_file_that_names_either_action_or_either_chord_goes_on_working`, and the State fixture `the_quit_chord_asks_from_a_programs_pane`.

The keys of the Projects page (`page_keys.rs`). The keys that the page of the overview and the Queue takes are actions of the catalog, so a
person rebinds them as any other: `Scope::Overview`, `Scope::Queue` (the Queue alone or in its drawer) and `Scope::QueuePage` (a decision page
the Queue shows). They are the page's to run: `Context::allows` is false for all of them, so no key of the window resolves to one, and Help lists
them where the page may have them (`Context::lists`: all over the overview, whose drawer the window does not see, and the Queue's over the Queue).
The page is told its keys in its address, `KeyBindings::page_bindings`: a JSON object with a member for each of the 14 and for `queue.toggle`,
`projects.chat`, `workspace.cycle_next` and `workspace.cycle_prev`, its value an array of keys, an empty one meaning none; the page names an
action by the first. It is escaped by `%XX` alone, as `decodeURIComponent` reads it, and holds no bare plus sign. A key has one spelling
(`Chord::in_page`): the held modifiers in the order Ctrl, Alt, Shift, Super with `Primary` resolved, then the key, joined by `+`; a letter small
with its Shift named, past ASCII too (`is_letter`, the page's own rule and the one of the window's matching and labels); any other character the one the press types on the US layout, its Shift not named; a named key by its long name in the keys
file (`Space`, `ArrowUp`, `PageDown`, `F5`).
- One rule says who wins a key there (`KeyBindings::page_chords`), for what the page is told, for what its title leaves to it and for Help. The
  window has only the keys that the web view can take from the page (`Chord::to_view` gives a chord: no bare text, no Enter, Tab or Space, no letter past
  ASCII), so `help.toggle = "?"` leaves `?` to the page's own list, and no key of the window's that would do nothing is told or named, but for
  a plain Space of `queue.toggle`'s, told last: the page presses no button with a Space that belongs to an action, and untold it would send the answer the keys rest on. Of
  those, a key that a way out has (`queue.toggle`, `projects.toggle`, `help.toggle`, `drawer.help`, `quit`) is the window's; any other is the first action of
  the scope to have it, the Queue's before its decision page's, whose scope holds only where the Queue's does; then the window's; then the one of
  the three that the page does itself (it only names `queue.toggle`). So the page needs no rule for two actions on one key, but for the overview's and the Queue's, which may
  share one (`Space` by default): it is the one's whose part of the page has the keyboard.
- What the title leaves (`page_by_title`, which the web view reads by its guarantee 21): under `overview`, `queue` and `queue.page` the window's
  chords among the keys told for that scope, and under `up`, `down`, `left` and `right` the arrow with Ctrl whatever the file binds, which is what
  the page of an older hub names; the page names `left` beside `queue` too, while the caret is over words in a reply and no decision page is open, so that the key moves it back. A title of `queue queue.page` and nothing else, which the page has while the Queue of its key shows a decision page, leaves Escape
  too, by an entry of those two names together: the page shuts that page with it. In the overview's own Queue the title names `overview` as well, and Escape stays the window's.
- `Enter`, `Escape`, `Tab`, `Shift+Tab` and `Backspace` are the page's for good, and so are the plain arrows, `Home` and `End` in the overview's
  scope and the Queue's (`page_keys::is_fixed`). `merge_text` drops one bound to an action of these scopes with one warning that names the
  action, and where none is left the action keeps what it had; one bound to an action of the four is not told (`projects.chat` on plain Enter).

The Widgets page is told its keys in the same way (`KeyBindings::widget_bindings`): the actions of the scope `Widgets` and the scroll by a page, each with all its
keys. A chord that is the window's too never reaches the page. By its title, `Widgets (keys: back)`, it names the chords of `view.return_nav` and `pane.restore` (`widgets_by_title`, the name `back`), which would leave the drawer, while a full card
is open. The view takes them from the page all the same and tells them as named (`Spec::named_are_told`), and the window has the page go one level out in place of running them (`run_page_chords`), from the widget's page to its card and from that to the small ones: a widget's page is a frame of
the page and would have a key left to the page before it. Test: `the_widgets_page_is_told_the_drawers_keys_and_keeps_the_way_back`.

Limits: `reload_keybindings` reaches a page's view only when the view is made again, for its keys and its chords alike; the page of a hub older
than this reads no `bindings` and has its default keys. A press with AltGr is its character alone for the page and for the window's own matching,
whose library leaves out the Ctrl and Alt that Windows reports with it (read, not run); the web view on Windows reads the virtual key with the held
Ctrl and Alt, so where a window key is bound to Ctrl+Alt with a letter, AltGr with that letter is that key in a page. No default is such a key.
Tests: `page_keys_tests.rs` (`the_page_is_told_every_one_of_its_keys`,
`the_page_reads_each_key_in_one_spelling`, `an_action_is_told_only_the_keys_it_wins`, `a_title_leaves_the_page_the_chords_its_scopes_win`,
`a_key_the_page_keeps_is_bound_to_none_of_its_actions`), `a_letter_past_ascii_is_a_letter`, `help_lists_the_pages_keys_where_the_page_has_the_keys`,
`the_address_tells_the_page_the_keys_its_view_was_made_with`, `the_page_decodes_its_keys_as_one_component_of_the_address`, and the State fixture
`the_overview_passes_the_preview_pages_chords_and_tab_stays_the_pages`.

Which key opens Help, as the border and the help box's last line name it, is the first of `help.toggle`'s that works where the keys are, else of
`drawer.help`'s, else none (`Context::keys`): bare text is a program's in its pane and the page's over the overview. Over the overview and the Queue the
help box never goes to the drawer for want of room, since the drawer closes the Queue: the list gives up its last rows, its last line names
the drawer and its key and then counts them, and a line too wide is cut (`help::cut_to_the_page`); in every other pane a list that does not fit opens the drawer. Tests:
`help_is_named_by_a_key_that_opens_it_here`, `the_box_over_the_page_is_cut_to_any_room`, and the State fixture `the_help_box_over_the_page_stays_a_box`.

A copy chord never becomes the program's key. A terminal has no Shift or Command form of a Ctrl letter, so `Ctrl+Shift+c` and
`Ctrl+Shift+l` passed on are `Ctrl+c`, which interrupts, and `Ctrl+l`. So `agent.copy` and `agent.copy_line` (`Primary+Shift+c`
and `Primary+Shift+l`: Ctrl on Linux and Windows, Command on a Mac) with nothing selected send nothing in the agent pane, and
the status line says `NOTHING_SELECTED` (`paste.rs`). The Terminal and REPL drawers have no selection and no action for these
chords; `copy_chord_in_a_drawer` takes them there with the same words, where the shell got the control key and the REPL's draft
the letter, and marks the press in `HeldPress` as the window's, so a held one's repeats end in the router, also once Shift is let
go. The preview's copy with nothing selected says the same words, where it was silent; the Chat's has its own, which name
the marked message; the editor's is taken and silent. Plain `Ctrl+c` stays the program's in the agent pane and the Terminal
drawer, also where a person binds `agent.copy` to it and nothing is selected (`KeyPress::is_interrupt`); in the drawers a chord
bound without Shift or Command stays what the drawer makes of it. The paste chords are taken in every pane whatever the clipboard
holds; an empty one writes nothing and says nothing. `Ctrl+Shift+v` is no chord of the window's and reaches a program as
`Ctrl+v` (`16`, run in the built window). On a Mac `Ctrl+Shift+c` is no copy chord and reaches it as `Ctrl+c` (read, not run). Fixtures: `a_copy_chord_with_nothing_selected_reaches_no_program` (every pane, press and
repeat, and the plain `Ctrl+c`), and `the_actions_that_pass_their_key_on`, which presses every action each program scope allows (the agent
pane, the Terminal drawer, the REPL drawer), counts what the pane hands its program, and fails on any (the Terminal's paste is
always taken, and the agent pane's page keys have no action on an alternate screen).

Whether a chord that resolved to no action types its character is `chord_types_text` (`input/mod.rs`), the window's one
rule: AltGr (Ctrl with Alt) types, a Ctrl chord and a macOS Command chord do not. The editor and the chat draft call it; the REPL's draft
keeps its own narrower rule (docs/defects.md: REPL-CTRL-CHORD-TYPES). Pinned by `typing_tests`.

A key that types text is never the subject of a log line, at any level (no character, no modifier, no repeat flag), and the
last-key cell says `<typed>` for it. The cell is the last key the window received, so a step that takes a key sets it, the ones that
scroll the preview and a wide table too (`the_keys_that_scroll_the_preview_show_in_the_last_key_cell`). `keypress::key_texts` is the one place that decides, once per key (`prepare_keyboard_input`
returns the label and the logged form together): it returns the cell's label and the logged form, `None` for a typed key, and
the `key pressed` line (debug) and the Help drawer's key line (debug) write only on `Some`. So at the default level the window
writes no line that names a key. A key types text by `chord_types_text` for a character and for Space, and always for the
Compose key (it marks a composed character as a dead key does); a named key other than those is said as itself. A key said as
itself shows in the cell as the chord, its held modifiers first in the words the key lists use (`keybindings::chord_words`,
the one function that makes them, for a binding's label as well): `Ctrl+=`, `Ctrl+Shift+k`, `Shift+Left`, `Alt+F5`, glyphs with
nothing between them on a Mac; a letter is written small, and with no modifier held the cell is the key alone, as before. Shift
is a modifier of a chord only: a character typed with Shift alone is typed text and says `<typed>`, and `key_texts` takes
Shift for the cell and not for the rule. The log's label is the key alone, the modifiers being fields of its line. A key said as
itself keeps its debug line, with its modifiers and time: Enter, Escape, Tab, Backspace, the arrows and the function keys,
with or without Alt or Super (Alt+Up, Ctrl+Alt+Left), and a character pressed with Ctrl and no Alt, on a Mac as well, or with
Command on a Mac. A modifier, lock or mode key pressed alone has no line and does not change the cell: Control, Shift, Alt,
Super, Meta, AltGraph, Fn, Hyper, ModeChange, Caps Lock, Num Lock, Scroll Lock, Fn Lock and Symbol Lock
(`keypress::is_modifier_or_lock`, shared by `input_continuation` and the quit prompt, which logs no key at all;
`a_lock_key_leaves_no_line_and_no_cell`). Debug logging is `RUST_LOG=debug` in the environment that starts the window.
Limits: a key the window takes as one of its own commands runs that command, and a command may write its own line at the
default level; with the keys on the navigation pane, a letter that switches the pane's mode writes `enter_mode` (`nav/modes.rs`)
and, in Files mode, the letter that runs the selected file writes `→ repl.run_file` (`net/transport/ops/repl.rs`). A Ctrl
character is logged and drawn as itself whatever the pane then does with it, and panes type such a key (the REPL's draft,
REPL-CTRL-CHORD-TYPES; the session panes' encoder for Ctrl with a digit or a symbol, or a non-ASCII letter; Ctrl+Space, logged
as Space, which types a space in the session panes, the Terminal drawer and the Help search). A character pressed with Alt
(Option on a Mac) is `<typed>`, and so with Super on Linux and Windows, so a binding on a character with them leaves no line.
At debug the remaining lines' times show how long a password took between Enter presses and where a Backspace fell in it, and
each key's frame (`text_layer.prepare`) and the presence line (`→ fe.presence`, at most every 5 s) time every key. Pinned by
`keypress::tests::typed_keys_are_never_logged_or_shown` (the rule, one expected value per row, each with and without Shift, red when a typed key keeps its
line), `keypress::tests::the_cell_says_the_whole_chord_of_a_key_that_types_no_text` (what the cell says: typed keys, chords with each
modifier, named keys bare and with modifiers; red when the cell drops the modifiers), `layout_help_tests::typed_keys_in_the_help_search_write_no_help_line` (the Help drawer's typed path) and
`no_log_line_names_a_key_but_through_key_texts`, a tripwire for a log line that names a raw key: it fails on a `tracing::` macro
that names `logical_key`, `event.text`, `text_with_all_modifiers` or `Key::Character` with no `key_texts(` call in it, in the line
the macro starts on or in the two lines before that, and it does not catch a renamed variable, a Debug of a whole event, a
`format!` first, a print macro, or a line written once per typed key that names no key. The compiler holds the rest: what the
last-key cell shows is a `keypress::KeyCell` and what the `key pressed` and Help drawer lines say of a key is a `keypress::KeyLog`,
each with a field private to `keypress.rs`, so only `key_texts` makes either from a key; the one other constructor,
`KeyCell::binding`, takes a keymap and an action and says the keymap's words for that action's chord, for the navigation chord's
label where no key was pressed, and a test makes a cell with `KeyCell::for_test`, which exists only under `cfg(test)`; no `From`,
public field or constructor takes a `String`, a `&str` or a `Key`, so outside tests a cell comes from a pressed key or a keymap
alone. Every handler that carries the label takes the
`KeyCell`. Read, not run (no winit event): the modifiers `prepare_keyboard_input` and the Help drawer's key line hand to `key_texts`.


The drawer's tenant decides who its input reaches. `help::Pane::of_drawer` is the one exhaustive map from `DrawerContent`
to the pane the help context and the dispatch scopes see, and `help::DrawerInput::of` is the one exhaustive decision
(`Repl`, `Terminal`, `Chat`, `Widgets`, `Inert`) that `drawer_pane_key`, the wheel and the line-scroll chords (`line_scroll_target`) match;
the first two match it with no wildcard, and `line_scroll_target` keeps two wildcard arms for the focus (Preview, and the rest, which sends a Repl focus on a Terminal, Widgets or Inert tenant to nowhere). Only `Repl` (the REPL tenant, and a closed drawer that kept focus) reaches the REPL's draft, paste,
scrollback and history. `Chat` takes its reading keys (PageUp, PageDown, End, Alt+Up and Alt+Down, the wheel), `ReturnNav`, ArrowLeft over an empty draft in a thread (`chat.thread_close`), `chat.setup` (`Primary+Shift+k`, taken in `chat_key`), which opens the channel picker, whose keys (`picker_key`, over the drawer's one prompt machine, `prompt_key`) it takes first while it is open, and typing, Backspace, Shift+Enter and paste into its draft; `Widgets` takes its mark (the arrows: `widgets.next`, `widgets.prev`, `widgets.down`, `widgets.up`), Enter (`widgets.open`), PageUp, PageDown and the wheel, and `ReturnNav`, which closes the wall; an `Inert` tenant (Monitor, Help) takes nothing but `ReturnNav`, which
Monitor does not resolve (Escape does nothing there), and Help's own keys (search, list
scroll, Escape closing it) are handled before this router. Chat is a tenant (`drawer.chat`, `Primary+k`) that shows the held
records. Pinned by `help_tests::the_chat_drawer_is_a_tenant_whose_keys_reach_no_repl_handler`, which covers both maps
and `line_scroll_target` over every drawer state; the handlers' matches are exhaustive over `DrawerInput`, but no
test drives the handlers' arms or their call sites: an `Inert` arm that lost its `return`, or a call site handed a
constant, would pass the suite (docs/defects.md: B5A-ARMS-UNDRIVEN).
