# rust/webview: the system web view (part of fe-ui)

Crate `sot-webview`, a leaf the window (fe-ui's contract, `rust/frontend/src/ui/CLAUDE.md`) depends on; it depends
on `sot-platform`, `raw-window-handle`, `url` and serde, and nothing of the frontend's. It holds what the window needs to show
a page the daemon granted in the system's own web view (WebView2 on Windows, WebKitGTK on Linux under X11), with no web
engine of ours: the surface the window drives, the events it drains, the rules every view keeps. The Windows view is built (`windows`, in the window's own process). On Linux under X11 the view is a helper process
of its own, `sot-webview` (the `helper` feature, off by default, so no ordinary build links GTK or WebKit, the window's
included), which the window starts beside its own program and drives through `linux_client`; the Linux release archive
carries it beside `sot` (`scripts/CLAUDE.md`, the release's artifacts), optional everywhere an archive is read. On every
other platform, on a Wayland window and on a Linux window with no helper beside the program, `open` answers `Unavailable`
with words, and `available` says the same before a view is asked for.

Owns: the `View` trait (`show`, `hide`, `set_bounds` with a rectangle of the window's client area in physical pixels (`Bounds`: the view's top left corner and its size), `set_zoom` with the window's scale, `navigate`,
`focus_view`, `focus_parent`), the `Event` queue (`Chord(index)`, `Named(index)`, `Answered`, `TookKeys`, `Outside(url)`, `Gone(words)`; the window keeps
a clone of `Events` and drains it in its frame upkeep, and every push calls the window's wake), `Spec` (what a view is built
with, hidden), `available`, `open`, the origin rule and the fragment rule (`rules`), the dead proxy and WebView2's browser arguments and data folder
(`rules`; only this crate calls them), the neutral chord's data (`chord`), the Windows view (`windows`), the lines between the
window and the helper (`wire`), the Linux view, which is the window's end of the helper (`linux_client`), and the helper
(`helper`, `bin/sot-webview.rs`, `scripts/build-webview-helper.sh`).

Rests on: `sot-platform` (the daemon's state folder and the computer's name), wry 0.58.2 on Windows (WebView2: the
runtime is Windows 11's, and a computer without it gets `Unavailable`), in the helper wry 0.58.2 on GTK 3 and WebKitGTK
4.1 with Xlib, and the OS windowing system the window's handle names.

Does not: decide when a view shows or hides, hold a window's state, build a URL, ask pages for a grant, draw, or log a
URL (a URL carries a grant).

## Guarantees
1. **A window that cannot show a page says so before one is asked for.** `available` answers `Unavailable` with words
   for the status line, or `Ok` where the helper stands (Windows: a Win32 window; Linux: an X window with a `sot-webview`
   file beside the program), so the window asks the daemon for a page's grant only where a view may be made. `Ok` does not
   promise the view: a helper file that is not executable or a missing libwebkit gives `Ok` and then an `open` that answers
   `Unavailable` with the loader's words, and the window then opens the page in the browser. Test: `open_on_appkit_or_wayland_is_unavailable_with_words_and_available_says_the_same`.
2. **Events keep their order and wake the loop.** `Events::push` queues and calls the window's wake; `take` returns the
   queued events oldest first. Test: `events_queue_in_order_and_each_push_wakes_the_loop`.
3. **A view loads only its granted origin.** `Origin::of(url)` takes the scheme, host and port the URL parser reads, so
   `localhost` and `127.0.0.1` differ, a default port equals itself spelled out, and in `http://127.0.0.1:1236@elsewhere/`
   the host is `elsewhere`; a URL with no host-and-port origin (a file, a data URL) has none to grant. A view admits a URL
   only through `Origin::admits`. Test: `admits_only_the_granted_origin`.
4. **A new URL keeps the page's place only on the same page.** `keep_fragment(current, new)` adds the current URL's
   fragment to a new URL that has none and whose path equals the current one's after its first segment (the grant's own, which
   differs between two grants of one page); a fragment the new URL carries is its own. Only the view knows the current URL,
   since the page moves its own fragment, so every view calls it in `navigate`. `navigate(BLANK)` (`about:blank`, which every view
   admits and which names no origin, so the granted origin stays) empties the view: its page stops (no fetch, script or
   sound), and the view stays for the next page, which the window's thread loads with no helper's end or start. In the Linux helper the empty page is the start of a view's time between pages, which guarantee 12a keeps drawn out of the window's sight. The address after `BLANK` takes no fragment: the Windows view may still name the emptied page's address then, so it keeps that itself (`emptied`; from reading, compiled and not run). Test: `a_new_url_keeps_the_current_fragment`.
5. **A page reaches this computer's own address only, and no other.** `browser_args()` repeats wry 0.58.2's default
   arguments, which a given set replaces (its autoplay argument is left out on purpose), and adds the `DEAD_PROXY` (a proxy
   that refuses every connection, which the helper sets too) with `127.0.0.1` the one name that bypasses it, `<-loopback>`
   first so Chromium's own bypass of link-local addresses is gone, and `--webrtc-ip-handling-policy=disable_non_proxied_udp`,
   since the proxy carries http and https and not the UDP of WebRTC. A page of this computer loads (every address the daemon
   serves is `127.0.0.1`), and `localhost`, this computer's other addresses, link-local addresses and a STUN server's
   address do not. A page reaches every service on this computer's loopback, not its own origin alone. The default
   arguments are pinned by the test, which reads no wry source; a change of wry's version rereads `src/webview2/mod.rs`.
   Measured (headless Chrome 134 on Linux, Chromium's flags being WebView2's): a link-local address went to the dead proxy
   with `<-loopback>` first, and went direct without it; WebRTC sent 6 datagrams to a STUN server without the policy and
   none with it, and the `--force-` spelling of the policy did nothing. Not measured: WebView2 itself. Tests:
   `browser_args_keep_wry_default_and_keep_the_page_on_this_computer`; desktop, `windows_view_reaches_loopback_only`.
6. **Nothing of the view is written beside a user's other files.** The Windows view's data folder is
   `<daemon state folder>/webview` (Windows only, so under `%LOCALAPPDATA%` and not shared between computers), never
   WebView2's default beside the program. The Linux view is incognito and keeps no file.
7. **A window that cannot show a page says where one can.** `open` on a handle that is not Win32, Xlib or Xcb (AppKit,
   Wayland, anything else) answers `Unavailable(WHERE_VIEWS_WORK)`, whose words name Windows and Linux under X11. Test:
   `open_on_appkit_or_wayland_is_unavailable_with_words_and_available_says_the_same`.
8. **A build that fails is a state, not a crash.** A Windows build that fails answers `Unavailable` with words: the
   engine's own (`the system web view could not start: ...`), or `this computer has no WebView2 runtime` for the error
   the engine gives when none is installed, and the window keeps running. Test: `no_runtime_is_said_in_words`.
9. **The Windows view is a hidden child of the window with no host channel.** `windows::open` builds it hidden, unfocused,
   incognito, with developer tools and the engine's own accelerator keys off, the data folder of guarantee 6, the
   arguments of guarantee 5, and no IPC handler, so the page has no `window.ipc`. It queues nothing for a page
   that loaded, for a navigation the view itself cancelled (a refusal of guarantee 10, already told as `Outside`) or for a load
   that a later one overtook, and `Gone(words)` for any other failed load, when the engine's browser or render process ends, and when the page closes its own window. It queues `TookKeys` when WebView2 says the view got the focus (the controller's `GotFocus`, `add_GotFocus`):
   at a click into the page, and also after the window's own `focus_view`, which WebView2 does not tell apart; the window drops one for keys it has already recorded there. That callback is compiled and has not been run. A hide and a show keep the page's state, a redraw of the
   window still arrives while the view covers its client area, and a key pressed while wry pumps the window's messages
   inside the build is delivered after it. `set_zoom` does nothing: WebView2 follows the monitor's scale, and bounds are
   physical pixels. Where the view has no page it is the window's own background, and not WebView2's white: the engine draws its background
   color there (`Spec::background`, set right after the build, while the view is hidden, and again as the empty page is given), and from the moment a page's document has been
   read (`DOMContentLoaded`) that color is white again, so a page that sets no background of its own looks as it does in a browser. A
   color and not a show that waits, as on Linux (guarantee 12a), because WebView2 tells of no draw: a show held back would need a bound
   of its own, and what it waits for would be a guess. No view fails for the color's sake: where the runtime does not tell that a document has been read
   (no `ICoreWebView2_2`), or takes no color, the view keeps WebView2's white. None of this has run on Windows; that the engine draws the color before the first page and
   between pages is read from its documentation. Tests (desktop, `#[ignore]`d): `windows_view_shows_hides_and_keeps_its_page` (with `navigate`,
   `set_bounds` and the page's scale), `a_key_pressed_during_the_build_is_kept`, `redraw_arrives_under_the_full_view`,
   `windows_failed_load_is_gone`, `windows_load_overtaken_by_another_is_not_the_views_end`, `windows_browser_process_ended_is_gone`,
   `windows_view_has_the_windows_background_where_it_has_no_page` (the color the engine holds at each of the four moments, not what the screen shows).
   **A pinch is the page's** (`SetIsPinchZoomEnabled`, set right after the build and alone, since wry has one switch for it and for the engine's own zoom keys, which stay off):
   the page hears a touchpad's pinch as `wheel` with `ctrlKey`, one that prevents it keeps its own zoom, and any other is enlarged until another page comes. Two fingers on a
   touchscreen do the same, by the documentation, and the page hears them as touches. Ctrl with the mouse wheel reaches the page and enlarges nothing. The window has no call that ends an enlargement, and it stands
   through a move inside the page, so from the overview to its Queue, and through the same address loaded again, till the person pinches back. Read from WebView2's documentation and
   measured in headless Chromium 134, whose engine WebView2 has; no pinch has been seen in the Windows view. Test (desktop): `windows_view_lets_a_pinch_through_and_keeps_the_zoom_keys_off` (the settings, not a pinch).
9a. **A failed load ends the view only when no other load is still to come.** The engine ends an overtaken load with a failure, and under
   the same number (`CONNECTION_ABORTED`, 9) it gives when a server goes away, so no number excuses one. `rules::Loads` counts what is
   still to come: a load the window asked for from the asking (`open`, `navigate`), and one the engine began (`NavigationStarting`, by its
   `NavigationId`, which a redirect keeps) until it ends (`NavigationCompleted`). A failure with neither outstanding is `Gone`, so where
   a server goes away under two loads the last one tells it. A page that loaded, and a move inside a page (`SourceChanged` with no new
   document; the documentation says such a move begins no load), clear the count, so a load whose end is never told hides no later failure.
   It relies on no order of the two loads' events: the documentation has the second begin before the first's failure is told, Chromium's source ends the first
   before the second begins, and one report has the later of two aborted while the earlier went on, after which the view stands on the earlier page and nothing
   says so. Limits: a page's own script that sends its page on while it loads is excused only in the documented order, since the window
   did not ask; and a page that breaks off after its load was committed, in the moment before a move asked for inside it is told, is not said. The Linux helper needs no count: WebKit gives a load
   that another replaced an error of its own (guarantee 18). Test:
   `a_load_that_a_later_one_overtook_ends_no_view_and_the_last_one_that_fails_does` (the orders above, a redirect, a move inside a page
   that then breaks off, an end never told); on a desktop, `windows_load_overtaken_by_another_is_not_the_views_end`, which passed on a person's Windows 11 computer (the Tests section).
10. **The Windows view takes its chords from the page and sends everything else outside.** The controller's accelerator key
   event, which comes before the page's own key handling, converts a key down to a chord (the virtual key and the
   modifiers held) and, when it is one of `Spec::chords`, sets Handled, so the page does not see it, and queues
   `Chord(index)` for its first press only: every repeat of a held key is Handled and told no more. A navigation off the
   granted origin (`Origin::admits`, moved by `navigate`), a new-window request and a download are refused in the view and
   queued as `Outside(url)`. The engine's handlers run in the window's own loop, after `open` has returned (wry pumps
   messages only while it makes the engine's environment and controller), and only queue an event and wake the window.
   Tests: `virtual_keys_convert_to_chords` (a virtual key and the modifiers to a chord: letters, digits, F1 to F24, the
   arrows, Escape; anything else is `None`); desktop, `#[ignore]`d: `windows_view_takes_its_chord_before_the_page` (with a held
   chord, and `focus_parent`), `windows_view_passes_every_window_chord` (a table of the window's own keys, symbols included, on a US layout; a layout whose symbol keys sit elsewhere tells other chords), `windows_view_sends_other_origins_outside`, `windows_new_window_goes_outside`,
   `windows_download_goes_outside`.

11. **The helper speaks one small protocol.** `wire` has one JSON value to a line: `Command` for each call of `View`
   (`Open` first, with the window's X id, the address, the bounds and the chords; then `Show`, `Hide`, `Bounds`, `Zoom`,
   `Navigate`, `FocusView`, `FocusParent`, `Ask`) on the helper's standard input, which only the window writes, and, on its
   standard output, a `Hello` (`protocol` and the linked WebKitGTK version) as the first line, before GTK starts, and then one `Event` a line.
   A line of JSON the helper cannot read is told on its standard error by the kind of its fault, its column and its length, never by its text (a line can carry a
   grant's address), and skipped; a line that is not UTF-8 ends it. `sot-webview --probe` prints the hello and
   ends, opening no display. Tests: `every_command_and_event_is_one_json_line_that_reads_back`,
   `probe_prints_protocol_and_webkit_version`, `helper_logs_no_address_of_a_line_it_cannot_read`.
12. **The helper's view fills the window's rectangle and is the window's again at any cut.** `Open` builds the view
   hidden, and in the rectangle at no moment before its first page has drawn and a `Show` has asked for it (guarantee 12a; it is built with `with_visible(false)` and hidden the moment the build returns, before anything else is set, because wry maps its container, painted black, at the build; read from the X screen at short intervals from before the helper starts, the rectangle shows nothing but the window's frame), with no page and no host channel (no IPC handler, so no `window.ipc`), as a child X window of the window's
   X window, filling the rectangle given in physical pixels (`Bounds`: offset and size, so a view of a pane can lie where the pane does), and then loads the address. The two X windows the helper moves the keyboard between and sets the backgrounds
   of, wry's container and WebKit's own, are read from GTK, so two helpers built in one window never take each other's.
   Their backgrounds are set to none right after the build: with them black,
   every cut back to the page shows a black frame. With the window presenting
   its frame and then the helper hiding the view, and the view then shown, 40 cuts read from the X screen show no black
   and no mixed frame (the other order, the view hidden and then the frame presented, shows the window's last picture for
   the time between the two). `Bounds` moves the view, and the page is laid out at the rectangle last given, hidden or shown. Three pieces serve that: `Hide` hides the window and leaves WebKit's own widget shown, unmapped under it, because GTK allocates a hidden widget no size, so a rectangle given while the view was hidden never reached the page (a page loaded into the hidden view then measured the size the view had when it was hidden); the build does the same after its first hide, so a rectangle given before the first show reaches the page; and `Show` gives the last rectangle again after the view is shown, because a view built at another rectangle than the one it is shown at has its page laid out at the build's size after the show (measured with the view built at the window's area and given the pane's). A page that sizes itself once, from a script in its head, reads the size of the rectangle the view has when its script first runs, a few milliseconds after a load begins: the rectangle given to `Open`, or the last `Bounds` before a `Navigate`; the window gives the pane's at both (fe-ui's contract). A rectangle that changes after that reaches the page's layout, not a measurement it took already; `Navigate` keeps the current page's fragment (guarantee 4); a view between pages is kept drawing out of the window's sight
   (guarantee 12a);
   `FocusView` and `FocusParent` each give the X input focus to WebKit's window or to the window's own, so the keys go to
   the page or to the window. X gives none to a window that is not mapped, so a view given the keys before the document of its first page has come has them as it
   is shown, unless `FocusParent` or a hide came first (`Live::keys_due`), and the window keeps them until then. The page is told where the keys are, and the view selects keys, by where X says the focus
   is and in one place (`Live::tell_page`), whoever moved it (these two calls, a click, a hide, an unmap, or another program that takes the
   keys). The helper's own X connection selects the focus events of WebKit's window and of the window's own; at any of them it asks the X server where the
   focus is, so an event that is no move (the pointer resting over the view, a grab of the keyboard by a menu or a window manager) changes nothing. The view
   has the keys once the focus is on WebKit's window, and has them no more once the focus is anywhere but there or on the window itself.
   On the window they are on their way: a window manager puts them there at a click into the page that has them, and the press, or the window's
   `FocusView`, gives them back, so the page is told nothing of the round trip, and hears `blur` when the window keeps them
   (`FocusParent`, a hide) or they go on to another program. The events are read after each use of the view, since a call that waits for the X server reads them off the
   socket, and by the main loop when they come at another time; each question the reading itself asks the server may take a later one off, so it goes on until none is left. A change is given to GTK as the one focus change GDK gives a window it made: wry's container is
   a window GDK did not make, and GDK follows the X focus of its own toplevels only, so the X focus alone reaches no part of
   GTK. With the change the GTK window turns active and WebKit's view
   takes the focus, so the page hears `focus` when it is given the keys and `blur` when they leave it (WebKit tells
   `focus` two or three times at once, for the view's focus, its window's activation and the first time its frame, as for
   any window whose activation and focus come in one change). Both calls move the X focus only where the window's own program has it
   (`Live::focus_from_window`, whose one look is `X::focus_from_inside`: the X focus is on the window, on a window inside it, such as
   this view's or another view's, or on none, with the X server held from the look to the move): a person who types in
   another program keeps the keys there whatever the window does with the view meanwhile. There `FocusView` changes nothing and
   `FocusParent` has the view give up what it has, as a hide does; the window gives the keys again when the person comes back to it. A press in
   the page is the person's own move and takes the keys from any program. A view gives up the keys at every hide, a parked view's that
   stays mapped included, and at a parked view's unmap at its bound (it can be given the keys with no show asked): the X
   focus goes to the window where the view has it (X itself leaves it on a parked view, which stays mapped), and stays where it is
   where another program has it; GTK is told of it before the next command, since otherwise GTK gives the page the focus again at a
   show, with the keys at the window; and the key
   selection comes off the view's windows, as at `FocusParent`, so a view shown again takes no key, a pointer resting over
   it included, until the window gives it the keys or a click does. Each key typed at a view that holds the keys, but for the
   window's chords and the keys a script's dialog takes, reaches its page once, the first after a show again included, whenever the page answered the keys before it: WebKitGTK marks its next press as
   the second pass of a key its page did not take, and GTK drops that pass where the view is unmapped by then, so the helper
   gives a press again that WebKit let pass and had not been given before (told by its X time: a press no newer than the newest
   given is a second pass, so of two presses made in one millisecond the second is not given again). When more than
   about 24.8 days pass between two presses at a view, the first key after a show again can be lost as it was before this rule, and is
   never doubled, because the X time is a count of milliseconds in 32 bits that wraps, and a press more than half its range after the newest reads
   as older than it (no test covers the wrap). X gives a key to the deepest window under the pointer that selects it, at or below the focus
   window, so the view's two X windows select key events only while the page is told it has the keys: a
   pointer resting over a view that does not hold the keys takes none of the window's. A press in the page gives the view the keyboard (the
   helper's button-press handler, no window manager needed), as `FocusView` does (the page hears `focus`, its document focused), and the helper says `TookKeys`, once for each press, one while the view has the keys already included, and
   nothing at `FocusView`, so the window's record of which pane has the keys can follow; the window gives the keyboard back with `FocusParent`. The helper ends when its standard input ends (the window's end is the end of its pipe) and
   the rectangle is the window's. Tests (under Xvfb, the Tests section): `helper_embeds_in_a_foreign_window` (which places it at an offset too), `a_page_lays_out_at_the_panes_size_from_its_first_report` (a page that reports its inner size after a view built at the window's area is given the pane's: pins `Show`'s second rectangle, and covers a second page and a return in a moved pane), `a_page_that_measures_itself_once_reads_the_panes_size_in_every_order_of_the_window` (a script in the page's head and its load event read the rectangle given to `Open`, and the one given while hidden before a `Navigate`, with the load finished before the show: pins `Hide`'s shown widget), `a_view_built_at_another_rectangle_has_its_page_measure_the_rectangle_it_is_given_while_hidden` (pins the build's shown widget), 
   `helper_built_hidden_shows_nothing_until_shown`, `helper_navigate_keeps_the_fragment`,
   `helper_focus_calls_move_the_keys`, `keys_given_before_the_first_page_has_loaded_are_the_pages_as_it_shows` (and the window's where they were taken back), `a_view_without_the_keys_takes_none_under_the_pointer` (a view at an offset rectangle, the
   pointer over it, the window's focus, a key), `a_click_into_the_page_gives_it_the_keys`,
   `a_press_in_the_page_tells_the_window_it_took_the_keys_and_focuses_the_page` (none at the window's own calls, one for a press, two for a double click),
   `a_page_clicked_into_takes_the_keys_again_after_the_window_was_given_them_from_outside` (the X focus put on the window, as a window manager does at a return: a key goes to the window until `FocusView`, then to the page),
   `helper_page_hears_focus_and_blur_when_the_window_moves_the_keys` (two rounds of `FocusView` and `FocusParent` and a click
   into the page: each blur heard with the document not focused, each focus with it focused),
   `a_page_hears_another_program_take_the_keys_and_give_them_back` (one `blur` with the document not focused at each taking, and at each return, to the
   window and `FocusView` or straight to the view, what a give of the window's tells),
   `a_page_whose_keys_pass_through_the_window_hears_only_where_they_end` (the keys put on the window and given back by a click or `FocusView`, kept by it, and
   taken from it by another program), `the_view_takes_keys_only_while_its_page_is_told_it_has_them`,
   `a_page_is_told_of_a_move_that_comes_while_the_helper_reads_the_one_before` (60 pairs of moves, up to 0.38 ms apart),
   `a_page_hears_nothing_of_the_pointer_over_it_or_of_a_grab_of_the_keyboard` (and one `blur` for a move made during a grab),
   `a_page_hidden_with_the_keys_hears_blur_and_no_focus_at_the_next_show`,
   `a_page_hidden_and_shown_at_once_hears_one_blur_and_no_focus`,
   `a_view_hidden_with_the_keys_takes_none_under_the_pointer_when_shown_again` (the keys given, a hide with no `FocusParent`, a show,
   the pointer over the view: the window gets the key and the page does not),
   `the_first_key_after_a_show_again_reaches_the_page_that_answered_the_last_one_late` (a page held busy with the `Control` of the
   chord that hides it until its view is unmapped, three rounds), `keys_typed_at_a_busy_page_reach_it_once` (two keys typed before
   the page answers an earlier one),
   `a_view_hidden_while_parked_gives_up_the_keys_at_once` (the page hears `blur`, and the X focus and a typed key are the
   window's, with the view still mapped), `a_hide_leaves_the_keys_with_another_program_that_took_them`,
   `the_windows_calls_leave_the_keys_with_another_program` (a hide, a show and `FocusView`, then `FocusParent`; then a return, another view of the window and a press),
   `a_parked_view_unmapped_at_its_bound_gives_up_the_keys` (the next page loads with its document not focused, and the window
   gets a key typed with the pointer over it), `helper_ends_at_stdin_eof`, `a_page_sent_to_about_blank_stops_fetching_and_the_view_loads_the_next`
   (a hidden page's timers go on, slowed; an emptied one's stop, and the same helper loads the next page).
12a. **A view is in the window only once its page has drawn: never with the page it left, and never with the engine's white.**
   WebKitGTK draws nothing while its widget is unmapped, and when it is mapped it paints the last frame it received, so a view hidden on one page,
   emptied and given the next showed the page it left for 8 to 24 ms, and for as long as the next page's answer took
   (396 ms with the answer held 400 ms; read from the X screen every 0.2 ms; PANE-PAGE-SHOWS-THE-LAST-PAGE-FOR-A-FRAME).
   And a view mapped for the first time, before its first page had loaded, showed WebKit's white, and at times black before it, until the
   page drew (OVERVIEW-WHITE-UNTIL-ITS-PAGE-DREW). So a view that is hidden and is given an address (`Open`'s, `Navigate`'s, the empty page
   included) is parked: a `Show` of it is asked, not done, and the rectangle shows the window's own frame until the page has drawn.
   The guarantee is no white of a view that has no page, and never the page left. Black can stand for the page's first moments, as told below.
   A view is parked mapped, with its container moved to 30000 pixels below the window's top, where no part of it
   is on the window, so the engine goes on drawing. The container is moved
   with the X server before it is mapped, since a move through GTK waits for the map and the map shows the old frame at
   the old place. The empty page parks the view as any address does, and not only the page after it: a rectangle the
   pane gives while the view waits reaches a view that is mapped at once and an unmapped one only at its map, after the
   next page's first script has measured the old one (`a_page_that_measures_itself_once_reads_the_panes_size_in_every_order_of_the_window`
   read the old size in 7 of 8 runs with the empty page left unparked), so a view stays mapped out of sight for the
   bound after an empty page that no page follows. Such a view moves into its rectangle at the first draw of WebKit's widget after the
   load of the address given has finished, in the next turn of the loop and never inside the draw.
   A new helper's view waits unmapped until the document of its first page has come, and is parked mapped from then on. Mapped before that
   it cost half a second: the helper stood still for 0.5 s in its first draw, while WebKit's web process was starting, at each of 20 tries (WebKitGTK 2.52.6). Mapped only
   once the page has loaded, a page with pictures came late: WebKit asks for the pictures of a page in an unmapped view a few at a time. On some computers no draw follows the
   load of a first page, its one frame having come with the map, so the first page moves in 300 ms after its load has finished if no draw has come by then
   (`FIRST_DRAW`). A later page does not, since its view could then show the page it left.
   Black: on a computer with an NVIDIA graphics library, drawing in software on a virtual display, the engine's first draw of a view at times carries no frame, and the
   rectangle is black until the page's comes: none in 10 first pages opened one at a time, and in 13 of 19 with eight opened at once, for 27 to 353 ms. Before
   a first view waited it was black there at every try. On a computer without that library none was seen.
   `Bounds` given to a parked view are kept for the move
   in and placed out of the window meanwhile. A `Hide` of a parked view takes back the ask, and the view is unmapped, as a
   covered page is, once its page has drawn; a view that is not parked (shown, or unmapped on a page it keeps under a
   dialog or a drawer) is shown and hidden as before, where WebKit paints the page it holds, which is the page wanted.
   Whose load an event belongs to: the engine's load events are not told apart by the address they report, since the
   empty page's `Finished` can arrive after the next page was asked for and name that page. A load is the page's when the
   main resource the engine holds at its `Committed` or `Finished` is the address given, the engine's own spelling of it or an address its load was redirected to (the
   engine's `Redirected` event, which carries the view's new address); the empty page has no main resource, so its `Finished`
   moves nothing. The engine's spelling is read from the view once the load is asked, since the engine writes
   some characters another way than the `url` crate does (a `|` or a `^` in a path); at times the view still tells the page before, or the empty page, so the address given counts beside it. Addresses are compared
   without their fragments. A new fragment given while the document is on its way ends the load, which the engine tells as `Finished` under the page's own address, and asks again: a `Finished`
   counts only after its `Committed`, so the page goes on waiting. A document that is known by none of these names sets the 2 s below where the view tells its address, so such a page shows late and not never. An address that is the page the view holds with a new fragment, which
   WebKit moves to inside the page with no load event, is not awaited and parks nothing; the same address with the same
   fragment is a load, and parks as any address does. Every settle of a parked view, the one a draw queues and the
   bound's, carries the count of addresses given when it was queued and does nothing for a later address.
   A parked view is settled by its page's draw or at `PARK_BOUND`, 2 s after the document of the address given came (its `Committed`), one timer for both:
   a page that never finishes loading, an image of it never answered, is moved in as far as it has come at the bound if a
   show asks; a parked view no show asks for is unmapped at the bound, as a settled one is, so a page loaded behind
   a covered pane slows as a hidden page does.
   A view that keeps its page and is given another size while it is hidden is parked at its show too: WebKit holds the frame of the size before, and the
   map draws that first, over a part of the rectangle with black beside it (seen in the built window for 20 to 30 ms). The first draw after the map is of that frame, 0.3 to 1.2 ms
   after it, and the second, 11 to 20 ms after it, is at the new size, for a page that stands still as for one that draws: the view moves in at the second, or 300 ms after the show
   where none comes (`FIRST_DRAW`). Shown at the size it was drawn at, it is mapped in its rectangle at once. A document that has not come has no bound: a view asked to show stays out of the window, which shows its own frame, until it has,
   however long the server takes, and the window's chords still work. A show of a page that never finishes, asked more than 2 s after its document came, finds the
   view unmapped with the empty page's frame or the page as far as it had come, and shows that. A load that fails ends the helper (guarantee 18), so no frame of the
   failed page is shown. Under a virtual display (a debug build), with the rectangle read from the X screen: a page that
   answers at once drew 12 to 23 ms after a show a frame after the grant and 30 to 33 ms after a grant and show together;
   a page that redirects 17 to 27 ms, and 319 ms with the redirect answered after 300 ms; with the answer held 400 ms at
   420 ms; before it the rectangle holds the window's frame. The first page of a new helper (a release build, one flat color, ten tries on each of two computers) was in the rectangle 539 to 609 ms after the show on the one,
   where it had been 258 to 279 ms in six tries and 746 to 776 ms in four, with white for the 7 to 23 ms before it, and 558 to 627 ms on the other, where it had been 748 to 1138 ms with black before it: the 300 ms count in both. With five pictures answered 400 ms after they were asked for
   it was there 466 to 477 ms after the page was asked for on both, where it had been 14 to 179 ms with the pictures still to come.
   The rule rests on a premise: WebKitGTK goes on drawing a widget that is mapped wholly outside its parent's area. It
   held under a virtual display with software drawing; where it does not hold (a compositor that skips a surface wholly
   out of sight), a parked view does not draw, and a view moved in at the bound still shows the page it left. The rule
   is `helper/parking.rs`, pure and tested without GTK; `Live` does what it answers with the view.
   Limits: a redirect the view's policy refuses (another origin) cancels the load, which tells nothing, and an answer that is no page (a
   download, a 204) commits nothing, so the rectangle goes on showing the window's frame, for a first page and a later one; under a home page that has not come that is the
   whole window, whose last frame says so (fe-ui's contract); a
   `Show` after the empty page with no address given for 2 s maps the engine's empty page, an order the window does not
   send; a page whose document has come and whose style sheets are not answered by the bound is moved in as the engine has it, white or black if so; the Windows view does not park
   (guarantee 9 has its color, PANE-PAGE-SHOWS-THE-LAST-PAGE-ON-WINDOWS what is read of the page it left); the keys
   typed while the pane shows the window's frame go to the page that is not in sight (the window's chords still work), but for a first page's until its document has come, which stay the window's, and
   a click there reaches the window under the pane; hardware drawing and a window manager that reparents were not run.
   In the built window, under a virtual display, ten changes of page read from the screen each went from the page left to
   the window's frame and then to the next page, with none of the page left after the frame and no white; and the Queue and the overview opened as the window's first page,
   each read from the press on, went from the window's frame to the page; so did they with the daemon stopped for 5 s, and meanwhile the Queue's key pressed again, the close dialog opened and shut, Escape and the key again, and the
   cursor of Projects mode moved by a row, each of which gives the page on its way a new fragment. Tests, in
   `src/helper/parking_tests.rs` (no GTK): `a_move_inside_the_page_held_needs_a_new_fragment`,
   `a_settle_queued_for_one_address_does_nothing_for_the_next`, `a_bound_set_for_one_address_does_nothing_for_the_next`,
   `the_load_of_another_address_is_not_the_pages`, `a_redirect_of_the_load_makes_its_address_the_pages`,
   `a_view_settles_once_for_each_address`, `a_first_page_waits_out_of_the_window_from_its_document_on_and_briefly_for_its_draw`,
   `a_page_shown_at_another_size_comes_in_at_its_draw_at_that_size`, `the_bound_counts_from_the_document_and_once`, `an_empty_page_no_page_follows_has_a_bound_and_no_draw_that_settles_it`,
   `a_new_fragment_on_the_way_ends_the_load_and_shows_nothing_yet`, `a_page_under_another_name_shows_late_and_not_never`; and in `tests/next_page_frame.rs` (the
   rectangle read from the X screen at short intervals from the show on, with the tight times printed and only the order,
   the absence and a margin of 1.5 s asserted): `the_next_page_shows_no_frame_of_the_page_left` (12 page changes: six in
   the window's order, three with the grant and the show together, two with the next page's answer held 400 ms, one with
   the page given 1 ms after the empty page), `a_page_that_redirects_is_shown_at_its_draw_and_not_at_the_bound` (also
   after 300 ms and with a fragment), `an_address_with_a_fragment_or_another_spelling_is_shown_at_its_draw`,
   `a_view_shown_for_the_first_time_shows_no_white_before_its_page` (answered at once, after 400 ms, after 3 s, and a page that never finishes; black in the last second before the page is let pass),
   `a_page_given_a_new_fragment_on_its_way_is_shown_at_its_draw` (a first page and a later one, the fragment sent once the server has the request),
   `a_first_page_with_pictures_asks_for_them_all_and_is_shown_as_they_come`, `a_page_asked_for_again_on_its_way_comes` (six changes, the address given again 50 ms after it was asked for),
   `a_navigation_inside_the_same_page_is_shown_at_once`, `helper_moves_inside_the_page_on_a_new_fragment` (three moves
   while shown and two while hidden: the page is asked for once, it hears one `hashchange` for each move, a variable it set
   at load is still set and the document is the same one),
   `a_page_kept_while_the_pane_took_another_size_shows_no_frame_at_the_old_one` (four rounds, the row read from the hide on: the window's frame, then the page whole),
   `a_hidden_view_given_the_same_address_and_fragment_shows_the_page_as_it_changed`,
   `a_parked_view_that_no_show_asks_for_is_unmapped_at_the_bound` (counts a page's asks of its server),
   `a_rectangle_given_to_a_parked_view_does_not_bring_it_into_the_window`,
   `a_hidden_view_given_the_next_page_shows_none_of_the_page_it_left` (no empty page between, as a home page's grant that
   changed while cut away, and a return after a link came back),
   `a_view_hidden_while_it_waits_for_its_page_shows_that_page_when_shown_again`,
   `a_page_whose_load_fails_shows_no_frame_of_the_page_left` and
   `a_page_that_never_finishes_is_shown_at_the_bound_and_one_that_has_not_come_is_not`.
13. **A computer with the libraries and not their development packages builds the helper.**
   `scripts/build-webview-helper.sh [CARGO ARGS]` writes stand-in link flags and versions for GTK 3 and WebKitGTK
   4.1 from the installed libraries (the versions from the packages that own them) into `webview-sysroot` under cargo's
   target folder when pkg-config does not know them, replacing that one folder and no other, installs nothing and runs
   cargo with them; where pkg-config knows them it writes nothing. Debian-family computers. Test: `scripts/tests/test-build-webview-helper.sh` (skips with its reason where the runtime is missing).
14. **The helper reaches this computer's own address only.** Before its first address the helper sets `DEAD_PROXY` on the
   view's data manager through WebKitGTK's own API, with `127.0.0.1` the one name exempt, and turns WebRTC off in the
   view's settings, so a page of this computer loads and a request to `localhost`, to this computer's address on its
   network or to a link-local address never leaves it, and no datagram goes to a STUN server. A page reaches every
   service on `127.0.0.1`, other ports and other people's among them, as guarantee 5 says for Windows; closing that is
   the pages subsystem's (a `Content-Security-Policy` on the granted page). wry's own proxy setting gives
   WebKit no exempt names and so breaks the page itself, which is why it is not used. A view that cannot be given the proxy
   is not built: `Gone`. Tests: `helper_reaches_loopback_only` (the same request from outside the view arrives, so it
   can tell) and `helper_reaches_no_link_local_address` (a connection of the test's own to the address shows the computer
   routes it, and the test is skipped, with its reason, where it does not). Not measured: WebRTC with the setting off, and so that no datagram
   reaches a STUN server: the WebKitGTK the tests ran on has no `RTCPeerConnection` with the setting on or off, so no test
   of it can fail, and none is kept.
15. **The helper takes the window's chords from the page and sends outside only what a person started.** GTK's key-press
   handler on the WebKit widget, which runs before WebKit's own, converts a key (GDK's key value and the modifiers held,
   `from_gdk_key`: letters, digits, the US layout's punctuation, F1 to F24, the arrows and Escape; GDK reports a letter held with Shift as its capital and a shifted key as its symbol, which the form names by the unshifted key with Shift held, as the Windows view does) and, when
   it is one of the chords of `Open`, stops it, so the page does not see it, and says `Chord(index)` once while the key is
   held (the X server's repeats are stopped and not said; the release ends the hold, and so does the view's losing the keys, or a
   release that went to the window while the focus passed through it). A key that was down before the view selected key events and still is once the X server has that
   selection was begun elsewhere: a press of it is stopped and not said until its release, so a chord the window took is not taken again by the page it opens.
   Read once, a chord let go between the reading and the selection counted as held, and its next press was taken and told to no one.
   A list the page opened (a select box's) and a right click's menu take GTK's grab and the keyboard's, and a date's calendar GTK's alone, so no press reaches the view while one is
   open. The helper's handler of GDK's events, which runs before GTK gives a press to the grab, reads the presses then: a chord with Ctrl, Alt or Super held, or a function
   key, closes what is open and is said once, as from the page. Every other key stays its own, Escape among them, and so do its repeats once
   the list has closed: a press the list took was begun elsewhere, and is not said until its release. The same handler reads the releases, so a chord let go inside the list is over there too. Only what
   WebKit attached to the page's widget counts, so a file chooser and a script's dialog keep their keys. A view without the keys has nothing open over it: what is open closes when the view loses them (`Hide`, `FocusParent`, another
   program), and a list or a menu that a busy page opens after that is refused before it takes the keyboard, through WebKit's `show-option-menu` and `context-menu` signals, so no key typed meanwhile is lost; a calendar is closed as it opens.
   A refused list is closed in the next turn of the loop, since WebKit opens no list of that box again before.
   A calendar is a popover, which GTK places when it lays the toplevel out; wry's container has no frame clock to do that at, so the helper gives the layout itself while the
   view is mapped and a popover is there, and at no other time, since one just after a show paints black. Without it the calendar has the keys and is not drawn.
   Once Escape has closed it, digits go into one part of the date and Right Arrow moves to the next, as in the system's own WebKitGTK browser: a whole date typed straight on ends as another date.
   The emoji chooser of a page's text box, a popover too, does not open: its item is taken out of a right click's menu, and GTK's two keys for it (Ctrl with `.` and with `;`)
   out of those WebKit reads for a text box. Drawn that way it stayed on the screen after it closed, and the page had no key after the window took them with it open.
   The helper's own `decide-policy` admits a navigation to the granted origin (`Origin::admits`, moved by `Navigate`)
   and a page's own `about:blank` and `about:srcdoc`, which reach no network, and refuses every other navigation and every
   new window; a refusal is said as `Outside(url)` only when WebKit marks it as started by the person (a click), so a
   frame, a script or a redirect that goes elsewhere is refused and says nothing, and a download is said as `Outside`, each only when its address is
   `http` or `https` (a `data` page, a `mailto` link or any other scheme is refused and told to no one).
   Tests: `gdk_keys_convert_to_chords`, `a_symbol_is_its_unshifted_key_with_shift_on_both_engines`, `helper_takes_its_chord_before_the_page`, `helper_passes_every_window_chord`, `helper_tells_a_held_chord_once`,
   `helper_does_not_tell_the_repeats_of_a_chord_the_window_took`, `a_chord_let_go_as_the_view_is_given_the_keys_is_told_at_its_next_press` (90 releases, from none to 0.29 ms after the focus is on the view),
   `a_chord_let_go_while_the_keys_pass_through_the_window_is_told_at_its_next_press`, `a_window_chord_closes_a_pages_list_or_menu_and_is_told_once`,
   `a_pages_list_or_menu_keeps_its_own_keys`, `a_chord_let_go_in_a_pages_list_or_menu_is_told_at_its_next_press`, `an_escape_held_over_a_pages_list_is_not_the_windows`, `a_window_chord_closes_a_dates_calendar_which_keeps_its_own_keys`,
   `a_date_is_entered_in_a_dates_calendar_or_typed_after_it_closes`, `a_form_says_which_box_is_to_be_filled_in`, `a_text_box_opens_no_emoji_chooser`, `a_pages_list_or_menu_opens_from_the_keyboard`,
   `a_list_a_busy_page_opens_late_does_not_take_the_keyboard`, `a_page_hidden_with_its_list_open_lets_go_of_the_keyboard`, `helper_sends_other_origins_outside`, `helper_tells_only_web_addresses_outside`,
   `helper_refuses_what_no_person_started_and_says_nothing`.
16. **The page lays out at the window's scale.** WebKitGTK already lays a page out at the scale of the resource database's
   `Xft.dpi`, so `Zoom(scale)` sets the view's zoom to the scale over `gtk-xft-dpi / 1024 / 96` (a zoom of the scale itself
   doubles the page at any Xft.dpi but 96). The helper holds GDK's window scale to 1 after GTK starts (a desktop's
   scale in its XSETTINGS, or `GDK_SCALE`, would lay the page out at twice the width the window gave it) and removes
   `GDK_DPI_SCALE` from its own environment before GTK starts, which scales the layout and which the window reads
   not. Test: `helper_zoom_follows_the_window_scale` (Xft.dpi 96, 144 and 192, and each variable set).
17. **The helper's page has no host channel.** No IPC handler is set, so `window.ipc`, `window.webkit` and `window.chrome`
   do not exist, and the view is incognito: what a page stores does not outlive the helper, and WebKit writes no file
   under the helper's home, data or cache folders. Limit: the system's GL driver keeps its own cache of compiled shaders
   where it keeps it for every program (Mesa's under the cache folder, which the test turns off; seen on the hosted Linux
   runner). Test: `view_has_no_host_channel`.
18. **The end of the page is told once, and the helper ends.** `Gone(words)` is said, and the helper ends, when the page
   closes its window (WebKit's view is destroyed), when WebKit's web process ends and when a load fails other than by
   being cancelled; the window builds another view. A cancelled load (a refused redirect, one another replaced) says
   nothing. Test: `helper_says_gone_when_the_page_ends`.
19. **The window's end of the helper starts it, drives it and ends it, each failure in words.** `open` on an Xlib or Xcb
   window starts `sot-webview` from the folder of the running program, from the calling thread, with `GDK_BACKEND=x11` and
   the rest of the window's environment, and returns once the helper's first line, its hello, has come within 10 s and
   names this window's protocol, having sent `Open`. The helper says its hello before `gtk::init`, so the hello proves that
   the libraries loaded and the protocol matches and arrives in milliseconds, and a display that is slow to answer delays
   the page and never the window; a GTK that fails to start is told as `Gone` after the hello (`the system web view could
   not start: no display for GTK: ...`), and the helper ends. A helper that is not there, does not start (the last line it
   wrote to its standard error, the loader's when a library is missing, is in the words), speaks another protocol or says
   nothing in 10 s is `Unavailable` with those words and is killed and reaped. Each `View` call is one line to the helper's
   standard input and returns at once while the helper reads its input; the write is blocking, so a helper that is stopped
   and no longer reads (a signal, a debugger, a swap storm) holds the window's thread in its next call until it reads or
   ends; each event line it writes is queued on the window's `Events`; a line that is not of
   the protocol is dropped and never said, since it can carry a grant's address, and nothing of the protocol is logged. A
   helper that ends without having told `Gone` is told as `Gone` in its last line. The helper ends with its view: on
   drop the window closes its input, kills the helper a second later if it has not ended, and reaps it; that end is not
   told as a loss. A Wayland window gets no helper. Tests (`src/linux_client_tests.rs`, stand-in helpers that are shell
   scripts): `a_missing_helper_is_unavailable_with_words`, `a_missing_library_reaches_the_person_as_the_loaders_line`,
   `another_protocol_is_refused_with_words`, `a_silent_helper_is_ended_after_its_bound`,
   `the_helper_ends_with_its_view`, `every_call_is_one_line_to_the_helper_in_order`,
   `what_the_helper_says_reaches_the_events_and_an_unreadable_line_is_dropped_unsaid`,
   `a_helper_that_ends_unasked_is_told_once_in_its_own_words`, `a_wayland_window_gets_no_helper`, and
   `helper_says_hello_before_gtk_starts` (the real helper, a display that never answers and one that refuses),
   `the_helper_is_started_for_x11_and_keeps_the_rest_of_the_windows_environment`,
   `an_x_window_is_available_where_the_helper_stands`; and with the real helper under Xvfb (`tests/linux_client.rs`)
   `the_window_shows_hides_and_ends_a_page_through_the_client`: built hidden shows nothing, shown fills the window to its
   corners, the window's redraws arrive while it does, a hide gives the window's frame back, an emptied view takes the next
   page in the same helper (two navigations returned in under a millisecond on the window's thread and the page was reported
   11 to 15 ms after them), and no helper outlives the view.
20. **No accessibility bus ends the helper.** The Linux helper starts GTK without its accessibility bridge: it sets
   `NO_AT_BRIDGE=1` in its own environment, over any value it was given, before GTK starts and while it has one thread, so the
   rule holds whoever starts it, and WebKit's own processes inherit the setting. The bridge (at-spi2-core 2.60.4) crashes at
   the page's embedding when it could not join the accessibility bus and WebKit's web process could. Two sessions of one
   account on one computer bring that about: the bus's socket has one path for both, `$XDG_RUNTIME_DIR/at-spi/bus` with the
   display's number where the bus was started with one, and the later session's bus takes it, with an id the bridge refuses
   and WebKit joins all the same. Limit: a page in the Linux view is not exposed to assistive technology, so a screen reader
   finds none of it. The rest of the window exposes nothing to a screen reader either, on any system: it draws every pixel
   itself, builds no accessibility tree and depends on no accessibility library. The tests give the helper no such setting of
   their own, so they run it as the window does. Test:
   `a_page_comes_up_where_another_sessions_bus_answers_at_the_accessibility_address`.
21. **A page may keep some of the window's chords by its title, where the window gives it any.** `Spec::by_title` holds, by name, the
   chords of `Spec::chords` that a title can leave to the page. A title that ends with ` (keys: <names>)`, names of that table in any order
   with one space between, leaves those of each to the page while it stands; ` (arrows: <names>)` is read the same way, for the page of a
   hub older than the window; an entry of the table may be a whole list of names, and a title with exactly that list leaves the entry's chords and no others; any other title, and one with a name that is not in the table, leaves none (`rules::left_by_title`). The crate
   knows no name and no key: which chords a name stands for is the window's (input's contract, "The keys of the Projects page"). The window
   gives the table to its overview alone, so no page a person opens keeps the window's keys. The title is read where the engine tells of its change: WebKit's `title` property, which it empties when the next
   page or the empty one is committed, and WebView2's `DocumentTitleChanged`. So the chords end with the page that named them, and
   a next page has those its own title names. A press goes on as it began, whatever the title says before its release: the repeats
   of one the page got are the page's, but for Escape's, which reach no one, and those of one the window took, or that was down when the view was given the keys, never
   reach the page (`Page::chord` in the helper, the accelerator handler on Windows). Of Escape, which closes one thing at a press, the page gets one press for each title (`rules::Left`): another before the
   title changes is the window's, since a busy page may have shut what it had without saying so yet, and would leave a text box at the next, and one that hangs says nothing more. A press that WebKit has the view given a second time is the page's still, and one that a list or a menu takes is not counted. `Open` carries the table, and the
   protocol is 3 since.
   Where the window says so (`Spec::named_are_told`, for the Widgets page alone), a named chord is not left to the page: it is taken as any other and told as `Named(index)` in place of `Chord(index)`. That is for a page that
   holds frames of others: a chord left to the page is given to the frame that has the keys, which can keep it. The protocol is 4 since. There the title itself is told too, at each change (`Titled(text)`), since that page says by it what it shows and has no other word to the window; no other page's title leaves the view. It is that page's own title, which no frame in it can change, and a chord told as named is not counted by titles (`rules::Left::gives` is not asked), so two Escapes under one title are both named. The protocol is 5 since. Test with the helper: `a_named_chord_is_told_as_named_and_reaches_no_frame`; the Windows view's half is compiled and has not run. Tests: `a_title_names_the_chords_it_leaves_to_its_page`, `the_page_gets_one_escape_for_each_title_and_every_press_of_another_chord`; with the helper,
   `a_page_gets_the_chords_its_title_names_while_the_title_stands` (eight titles, the form with Shift, the next page with the
   title and without, the empty page), `a_title_leaves_nothing_to_a_page_that_is_not_allowed_it`,
   `a_held_arrow_stays_with_the_one_that_got_its_press`, `a_held_escape_left_to_the_page_is_the_pages_once` (also after the page has another title, and one held over a menu), `an_escape_held_in_a_text_box_leaves_the_caret_there`,
   `two_escapes_at_a_busy_page_are_one_for_the_page_and_one_for_the_window`, `an_escape_given_to_the_view_again_is_the_pages_press_still`, `an_arrow_that_ends_its_own_name_is_the_pages_once`; desktop,
   `#[ignore]`d, `windows_view_leaves_the_chords_a_title_names_to_the_page`, which passed on a person's Windows 11 computer on 2026-12-27 with one page, Ctrl and the four arrows. Limits: a title reaches the view a
   moment after the page sets it, so a key pressed in that moment goes by the old one.
22. **A page that does not answer can be told from one that does.** `ask` has the engine run one line in the page (`rules::ASKED`) and queues `Answered` when it has run, with whether the page holds a frame, which the line says by failing, so that no engine's value is read; a page, or a frame that shares its process, whose script does not end answers nothing, and the
   engine says nothing of it by itself. The window's chords are told from such a page as before, and the view's end ends it: WebKit's web process ends itself within 1 to 10 s of the helper's end (seen by hand). How long to wait for an answer is the window's to say. The
   helper asks WebKit and not wry, which keeps scripts back until a first page has loaded. Test with the helper: `a_page_whose_script_does_not_end_does_not_answer`. On Windows compiled and not run.
23. **A page kept behind another is quiet, and is itself again when it is shown.** Where the window says so (`Spec::quiet`, for the pages of the
   preview alone), a view makes no sound from its build to its first show and from each hide to the next show, and nothing of the page is
   lost. On Linux the page is muted (`webkit_web_view_set_is_muted`), and WebKit does the rest for any view that is not mapped: no frame is
   drawn or asked of a script, and timers run once a second. Measured with the helper: a page that draws with WebGL2 at every frame
   takes 0.25 to 0.3 s of processor time in 30 s hidden (15 to 20 s shown), alone and with two others hidden beside it; one that plays
   a sound 0.4 to 0.5 s; a timer of 16 ms that asks its server asks it 30 times in 30 s. A page that plays gave a sink of its own nothing
   while hidden, and the level of before at the next show. What WebKit does not stop is a script that waits for no timer: a worker
   that computes without end takes a whole core, and a script that asks for a file as soon as the last one has come goes on at full speed (1.3 cores).
   On Windows the page is muted (`put_IsMuted`) and WebView2 is asked to suspend it (`TrySuspend`, once it is not visible), which by its documentation pauses the
   page's scripts, timers and drawing once a running script has ended, and lets the system take its memory; a show, or an address, resumes it,
   which WebView2 does by itself. It is best effort: a page that plays a sound, or holds a web lock or an open database transaction, is not
   suspended, by the documentation of the browser's sleeping tabs, and is then only muted and slowed; no one is told. Seen on a Windows computer on 2027-01-01, with small pages: hidden ones slept at once and made no sound. A page loaded into a
   hidden view that no show follows, under a drawer over the whole window, is not suspended until its next hide. The protocol is 6 since.
   No test hears the sound; the window's test reads that the preview's views are built so (`a_return_to_a_page_shows_it_as_it_was_left`).


The neutral chord (`Chord`) is a lowercase letter or another character, F1 to F24, an arrow or Escape, with Ctrl, Alt, Shift and
Super as flags. The window converts its resolved key table's chords to it (the table, and what `Primary` means, are the
window's); a chord the form cannot express is not taken from the page, a stated limit. A view only reports which chord of
`Spec::chords` matched. No test of this crate claims the window's conversion; the Windows view's own, from virtual keys,
is guarantee 10, and the helper's, from GDK key values, guarantee 15. Escape is a chord like the others (the window gives it to the view of the preview pane's page only, not to the home page's, which keeps it); WebView2 treats it as an accelerator key, so the Windows view's handler sees it.

Limits of the helper: a shifted digit
or other symbol is not a chord on Linux (GDK reports its symbol). At the return from another program the window gives the page the keys
again where its record says the page has them, given by the window or taken by a click (`TookKeys`). A page that has the keys keeps its caret while a window manager has them on the window and
the window has neither given them back nor kept them, which the window does at the focus it regains or at the press that moved them. A link a person clicks inside a page's own frame, to another
origin, is said as `Outside` like one in the page. Not measured: that WebKitGTK marks a touch or a keyboard activation of a link as started by a person, a window manager
other than mutter 50.1 (as the X window manager of its Xwayland, where a click and Alt+Tab to another program and back told the page as said above, and 2,000 clicks into a page that had the keys told it nothing), the window's own wgpu frame as the frame the cut shows (the client's test draws the window's frame with Xlib), hardware GL, Wayland, a desktop's
XSETTINGS, Ubuntu 22.04 and 24.04.

Limits of the Windows view:
- Frames: the navigation handler sees the main frame only, so a frame's own navigation is not checked against the origin.
- The build holds the window for about 0.4 s, and the preview builds one for each of the first pages it keeps (fe-ui's contract; how long a build takes beside one that stands is not measured): wry pumps its messages in `wait_with_pump`, which has no bound, and it
  converts them as ANSI.
- A page's own downloads: a `blob:` address is refused, and Export in a page does nothing.
- A popup of the engine's own (a menu, a picker) is placed after the window moves only if the view is told
  (`NotifyParentWindowPositionChanged`), which it is not.
- A chord is never seen when it has no Ctrl or Alt and no non-character key (Shift with a letter, the Windows key with a
  letter); AltGr reads as Ctrl and Alt together; punctuation is not converted. The held modifiers are read from the keyboard
  state when the event arrives, so a modifier from another program's synthetic input counts as held.
- A second window of the same program with other browser arguments or another language on the same data folder is refused
  by the engine (`ERROR_INVALID_STATE`).
- A build that fails leaves wry's hidden container window.
- Not known: whether a page loaded into a hidden view is laid out at the rectangle given meanwhile, and so whether a script that measures once reads the pane's size, since the window now gives this view the pane's rectangle while it is hidden and none before a `Show`. The Windows view's code is unchanged; it builds, and has not been run with that.
- The background of a view with no page (guarantee 9) is the one the engine was given: its desktop test reads it back before the first page, under a page and under the empty page, and nothing reads the screen. Not measured: whether any white still shows between the show and the color, or as the first page is drawn; and
  a page that sets no background of its own is drawn on the window's dark one for as long as its document is still being read. A page of the view given an address without the empty page before it (a file that changed while its pane
  was covered) keeps white between the two.
- `TookKeys` is compiled and not run: that WebView2 tells `GotFocus` at a click into the page and at `focus_view` is what the desktop test `windows_view_tells_that_it_took_the_keys` asks, and no one has run it. A `GotFocus` that arrives after the window has taken the keys back (two focus moves across the preview pane faster than WebView2 calls back; how long that takes is not known) moves the window's focus and its border to the preview pane and marks the page as holding the keys, so the keys typed next go to the preview pane until the next press or focus move.
- Whether `focus_view` takes the keyboard from another program, as the Linux helper's does not, is not measured.

## Tests
`cargo test -p sot-webview --locked` on any computer: every rule is pure (the Linux client's too, against stand-in helpers), and on Linux the crate builds
no GTK, WebKit or WebView2 code. The helper's tests (`tests/helper_x11.rs`) need the `helper` feature, Xvfb and a session
bus, and each starts a private X server with no window manager and a stand-in window of another process
(`examples/stand_in_window.rs`, a winit window painting flat frames); the page is a green one with a red and a blue square
that reports back to a loopback server what the view lets it see, the server of `tests/common/server.rs`, which the
Windows view's desktop tests use too. The page-frame tests (`tests/next_page_frame.rs`, about 65 s in all on one thread)
use a server of their own, whose pages are one flat color, answered at once, after a delay, redirected, with a picture that
is never answered, with several answered only once all are asked for, with a script that asks the server every 50 ms, or with the connection closed after the delay. The hosted Linux job (`rust.yml`) installs
`libwebkit2gtk-4.1-dev` and runs them. On a computer without the development packages:
`dbus-run-session -- scripts/build-webview-helper.sh test -p sot-webview --features helper -- --test-threads 1`, which also
runs the client's test with the real helper (`tests/linux_client.rs`: a winit window of the test, the helper linked beside the
test program for its length); the client's stand-in helpers are in `cargo test -p sot-webview` on any Linux computer. The
window's own tests hold a recorder of the `View` trait (`ui/home_drive.rs`), since only the window needs one.

The Windows view's desktop tests (`src/windows_tests.rs`, eighteen) need a logged-in Windows 11 session, since an ssh session has no
desktop, and open a window; each is `#[ignore]`d and run by name, one process each (winit makes one event loop in a process), by hand on a Windows computer: the
gate only compiles them. The first eleven were run
once, by hand, on 2026-12-21, on a hosted Windows runner (build 10.0.26100, WebView2 runtime 158.0.4370.61, an
interactive console session), and eight passed. Fourteen of the first seventeen ran on a person's Windows 11 computer (build 26300, WebView2 runtime 159.0.4402.78) on 2026-12-27, and thirteen passed, the ones written after the first run among them:
`windows_view_has_the_windows_background_where_it_has_no_page` (guarantee 9), `windows_load_overtaken_by_another_is_not_the_views_end` (guarantee 9a),
`windows_view_leaves_the_chords_a_title_names_to_the_page` (guarantee 21: Ctrl with each arrow, told to the window or left to the page as each title says, and at the next page),
`windows_view_moves_inside_the_page_on_a_new_fragment` (a navigate to the held address with a new
fragment, shown and hidden: one `hashchange` for each, the page's variable kept, the same document, no second request) and
`windows_page_hears_focus_and_blur_when_the_window_moves_the_keys`
(the page's `focus` and `blur` at `focus_view` and `focus_parent`; no part of the window's design rests on it). Not run yet: `windows_view_lets_a_pinch_through_and_keeps_the_zoom_keys_off` (guarantee 9), written on 2026-12-31. Not run there, since each needs a person's click: `windows_view_tells_that_it_took_the_keys` (guarantee 9), which no one has run, and two chord tests
(`windows_view_passes_every_window_chord`, `windows_view_takes_its_chord_before_the_page`), which saw no event in their bound on the hosted runner. The tests' pump returned at the first event until 2026-12-27, however long it was given, so
that bound was shorter than it says, which may be the reason; it is not tested. And
`windows_view_sends_other_origins_outside` failed on both: the view told the address outside and stayed on its page, and the other
origin's server had one request for the page (`docs/defects.md`, WINDOWS-VIEW-ASKS-THE-OTHER-ORIGIN). In every gate the
Windows view is checked only by `cargo check` and clippy for `x86_64-pc-windows-gnu`, which the local gate's Windows lines
run over this crate (`scripts/tests/rc-gate.sh`), and by `cargo check` for `x86_64-pc-windows-msvc`.
