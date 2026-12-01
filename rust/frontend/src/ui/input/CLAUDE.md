Part of fe-ui: see ../CLAUDE.md.

Mouse routing focuses the agent pane or flowed text preview before starting its selection. A left press outside
each pane clears that owner's selection; motion extends an active drag to the visible edge and release ends it.
The Chat drawer's records are a third pane: `SelectionContext::chat_hit` is a press in the records area (it focuses the
drawer) and names a record and position only on a body line; `press_chat` follows the agent's and the preview's arms, and a
drawing press calls it with none. The pointer never shares a chat selection with the agent. `chat.copy_selection` is a
`Chat`-scope action, so `Primary+c` resolves to it only in the Chat tenant (`drawer::chat::chat_key` takes it before the draft).
The preview uses ShapedPreview's buffer positions and rect, and is selectable only while flowed text is shown.

Whether a chord that resolved to no action types its character is `chord_types_text` (`input/mod.rs`), the window's one
rule: AltGr (Ctrl with Alt) types, a Ctrl chord and a macOS Command chord do not. The editor and the chat draft call it; the REPL's draft
keeps its own narrower rule (docs/defects.md: REPL-CTRL-CHORD-TYPES). Pinned by `typing_tests`.

A key that types text writes no log line, at any level (no character, no modifier, no repeat flag), and the last-key cell
says `<typed>` for it. `keypress::key_texts` is the one place that decides: it returns the cell's label and the logged form,
`None` for a typed key, and the `key pressed` line (written at debug, so a default log holds no line for any key) and the Help
drawer's key line (debug) write only on `Some`. A key types text by `chord_types_text`, for every key but a named one other
than Space. A key said as itself keeps its debug line, with its modifiers and time: Enter, Escape, Tab, Backspace, the arrows,
and a character pressed with Ctrl and no Alt, or with Command on a Mac. A modifier or a lock key pressed alone (Shift,
Ctrl, Alt, Super, Caps Lock, Num Lock and the like) has no line and does not change the cell: `keypress::is_modifier_or_lock`
is the one check, shared by `input_continuation` and the quit prompt (`a_lock_key_leaves_no_line_and_no_cell`). The quit
prompt (`app/exit.rs`) logs only the steps that keep or close the window, never the step every other key takes. Limits: a
Ctrl character is logged and drawn as itself whatever the pane then does with it, and panes type such a key (the REPL's
draft, REPL-CTRL-CHORD-TYPES; the session panes' encoder for Ctrl with a digit, a symbol or a non-ASCII letter; Ctrl+Space,
logged as Space, which types a space in the session panes, the Terminal drawer and the Help search); an Alt chord (Option
on a Mac) is `<typed>`, and so is a Super chord on Linux and Windows, so a binding on them leaves no line; at debug the
remaining lines' times show how long a password took between Enter presses and where a Backspace fell in it. Pinned by
`keypress::tests::typed_keys_are_never_logged_or_shown` (the rule, one expected value per row, red when a typed key keeps its
line) and `no_log_line_names_a_key_but_through_key_texts`, a tripwire: it fails on a `tracing::` macro that names `logical_key`,
`event.text`, `text_with_all_modifiers` or `Key::Character` with no `key_texts(` call in it, in the line the macro starts on
or in the two lines before that, and it does not catch a renamed variable, a Debug of a whole event, a `format!` first, a print
macro, or a line written once per typed key that names no key. The calls in `route_key_layers` and `help_key` and
`prepare_keyboard_input`'s making of the label (the last-key cell's one source) are read, not run (no winit event), and no
test pins that label.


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
