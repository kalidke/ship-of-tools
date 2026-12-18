Part of fe-ui: see ../CLAUDE.md.

Mouse routing focuses the agent pane or flowed text preview before starting its selection. A left press outside
each pane clears that owner's selection; motion extends an active drag to the visible edge and release ends it.
The Chat drawer's records are a third pane: `SelectionContext::chat_hit` is a press in the records area (it focuses the
drawer) and names a record and position only on a body line; `press_chat` follows the agent's and the preview's arms, and a
drawing press calls it with none. The pointer never shares a chat selection with the agent. `chat.copy_selection` is a
`Chat`-scope action, so `Primary+c` resolves to it only in the Chat tenant (`drawer::chat::chat_key` takes it before the draft).
The preview uses ShapedPreview's buffer positions and rect, and is selectable only while flowed text is shown.

Typing in a pane that takes no text goes to the agent pane (`typing_burst.rs`; the maintainer asked on 2026-12-18, after a
sentence begun in the navigation pane ran `s` and the letters after it as bindings). `route_key_layers` calls
`State::burst_key` before any binding runs, for each key that reaches it; a key the quit question, the reply bar, the home
key or the modifier filter takes earlier neither counts nor clears the count. A key counts only when `burst_key_of` reads it
as text: `Context::consumes_text` (the one decider of where a bare key is typed instead of bound; nothing else is asked) is
false, the key is a character or Space with no Ctrl, Alt or Super (Shift counts), it is not a held key's repeat, and
`key_to_pty_bytes` gives its bytes; any other key, a mouse press (`mouse_input`), a pane that takes text and a change of
the shown session clear the count. With a session shown the window keeps the last four counted keys with the time each was
processed, whether it ran no action in its context (`KeyPress::action` is none) and the nav pane's mode before its binding
ran. At the fourth, if it is within `BURST_WINDOW` (1 s) of the first, the four are not all alike, and at least one ran no
action (so fast use of real bindings, `fmsh` or `nnnp`, is not a sentence), the first key's mode is put back
(`enter_mode`, which keeps each mode's own cursor row; no bare key moves a row), `reveal_agent` ends the wide preview and
`set_focus` moves the focus to the agent pane, each key's bytes go through `send_pane_input` in its own call (so a session
still attaching holds one entry per key, as typed keys are held), and the fourth key is `Break`: no binding. Otherwise the
oldest key leaves and the count slides. The numbers are constants; there is no setting and no new word on screen. With no
session shown nothing counts. Limits: slower typing than four keys in a second keeps today's behavior (at 400 ms a key,
`star wars` ran the `s` and typed the rest into the agent pane); keys are timed when the window processes them, so a stalled
UI thread can clump slow keys into a burst; a workspace picker or the Monitor drawer open before the burst stays open; the
burst ends the wide preview; only the nav pane's mode is put back, and what a bare key did elsewhere stays (a pin, hidden
files, a preview's zoom, page, drawing, canvas or table position), which is all a bare key can do: every action that
leaves the window's view (a run, a download, an upload, a browser page, a copy, a capture, an execute, ending a session)
takes a `Primary` chord and no bare key, so no first key of a burst starts one; the first three keys have already run when the fourth arrives, so a person sees them act first. Tests:
`typing_burst_tests.rs` (the count, on explicit instants) and `typing_burst_native_fixture_tests.rs`, State fixtures that
send keys through `page_chord` (the window's key path) in the window_minimized target's `child fixtures`.

Whether a chord that resolved to no action types its character is `chord_types_text` (`input/mod.rs`), the window's one
rule: AltGr (Ctrl with Alt) types, a Ctrl chord and a macOS Command chord do not. The editor and the chat draft call it; the REPL's draft
keeps its own narrower rule (docs/defects.md: REPL-CTRL-CHORD-TYPES). Pinned by `typing_tests`.

A key that types text is never the subject of a log line, at any level (no character, no modifier, no repeat flag), and the
last-key cell says `<typed>` for it. `keypress::key_texts` is the one place that decides, once per key (`prepare_keyboard_input`
returns the label and the logged form together): it returns the cell's label and the logged form, `None` for a typed key, and
the `key pressed` line (debug) and the Help drawer's key line (debug) write only on `Some`. So at the default level the window
writes no line that names a key. A key types text by `chord_types_text` for a character and for Space, and always for the
Compose key (it marks a composed character as a dead key does); a named key other than those is said as itself. A key said as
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
`keypress::tests::typed_keys_are_never_logged_or_shown` (the rule, one expected value per row, red when a typed key keeps its
line), `layout_help_tests::typed_keys_in_the_help_search_write_no_help_line` (the Help drawer's typed path) and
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
(`Repl`, `Terminal`, `Chat`, `Inert`) that `drawer_pane_key`, the wheel and the line-scroll chords (`line_scroll_target`) match;
the first two match it with no wildcard, and `line_scroll_target` keeps two wildcard arms for the focus (Preview, and the rest, which sends a Repl focus on a Terminal or Inert tenant to nowhere). Only `Repl` (the REPL tenant, and a closed drawer that kept focus) reaches the REPL's draft, paste,
scrollback and history. `Chat` takes its reading keys (PageUp, PageDown, End, Alt+Up and Alt+Down, the wheel), `ReturnNav`, ArrowLeft over an empty draft in a thread (`chat.thread_close`), `chat.setup` (`Primary+Shift+k`, taken in `chat_key`), which opens the channel picker, whose keys (`picker_key`, over the drawer's one prompt machine, `prompt_key`) it takes first while it is open, and typing, Backspace, Shift+Enter and paste into its draft; an `Inert` tenant (Monitor, Help) takes nothing but `ReturnNav`, which
Monitor does not resolve (Escape does nothing there), and Help's own keys (search, list
scroll, Escape closing it) are handled before this router. Chat is a tenant (`drawer.chat`, `Primary+k`) that shows the held
records. Pinned by `help_tests::the_chat_drawer_is_a_tenant_whose_keys_reach_no_repl_handler`, which covers both maps
and `line_scroll_target` over all six drawer states; the handlers' matches are exhaustive over `DrawerInput`, but no
test drives the handlers' arms or their call sites: an `Inert` arm that lost its `return`, or a call site handed a
constant, would pass the suite (docs/defects.md: B5A-ARMS-UNDRIVEN).
