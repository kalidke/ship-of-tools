# rust/webview: the system web view (part of fe-ui)

Crate `sot-webview`, a leaf the window (fe-ui's contract, `rust/frontend/src/ui/CLAUDE.md`) will depend on; it depends
on `sot-platform`, `raw-window-handle` and `url`, and nothing of the frontend's. It holds what the window needs to show
a page the daemon granted in the system's own web view (WebView2 on Windows, WebKitGTK on Linux under X11), with no web
engine of ours: the surface the window drives, the events it drains, the rules every view keeps, and a recording fake for
the window's tests. The Windows view is built (`windows`, in the window's own process); on every other platform `open`
answers `Unavailable` with words naming where views work, until the Linux client lands. The desktop tests of the Windows
view have not been run yet (Tests, below).

Owns: the `View` trait (`show`, `hide`, `set_bounds` in physical pixels, `set_zoom` with the window's scale, `navigate`,
`focus_view`, `focus_parent`), the `Event` queue (`Ready`, `Chord(index)`, `Outside(url)`, `Gone(words)`; the window keeps
a clone of `Events` and drains it in its frame upkeep, and every push calls the window's wake), `Spec` (what a view is built
with, hidden), `open`, the origin rule and the fragment rule (`rules`), WebView2's browser arguments and data folder
(`rules`), the neutral chord's data (`chord`), the Windows view (`windows`) and the fake (`fake`).

Rests on: `sot-platform` (the daemon's state folder and the computer's name), wry 0.58.2 on Windows (WebView2: the
runtime is Windows 11's, and a computer without it gets `Unavailable`) and the OS windowing system the window's handle
names.

Does not: decide when a view shows or hides, hold a window's state, build a URL, ask pages for a grant, draw, or log a
URL (a URL carries a grant).

## Guarantees
1. **A view loads only its granted origin.** `Origin::of(url)` takes the scheme, host and port the URL parser reads, so
   `localhost` and `127.0.0.1` differ, a default port equals itself spelled out, and in `http://127.0.0.1:1236@elsewhere/`
   the host is `elsewhere`; a URL with no host-and-port origin (a file, a data URL) has none to grant. A view admits a URL
   only through `Origin::admits`. Test: `admits_only_the_granted_origin`.
2. **A new URL keeps the page's place.** `keep_fragment(current, new)` adds the current URL's fragment to a new URL that
   has none; a fragment the new URL carries is its own. Only the view knows the current URL, since the page moves its own
   fragment, so every view and the fake call it in `navigate`. Test: `a_new_url_keeps_the_current_fragment`.
3. **WebView2 reaches this computer only.** `browser_args()` repeats wry 0.58.2's default arguments, which a given set
   replaces, and adds a proxy that refuses every connection with `127.0.0.1` and `localhost` bypassing it, so a page of
   this computer loads and nothing leaves it. The default arguments are pinned by the test, which reads no wry source; a
   change of wry's version rereads `src/webview2/mod.rs`. Test: `browser_args_keep_wry_defaults_and_add_the_dead_proxy`.
4. **No folder two computers write at once.** `data_folder()` is `<daemon state folder>/webview/<computer's name>`, never
   WebView2's default beside the program, and the name keeps two computers apart where the home folder is shared. Test:
   `the_view_data_folder_is_per_computer`.
5. **A window that cannot show a page says where one can.** `open` on a handle that is not Win32, Xlib or Xcb (AppKit,
   Wayland, anything else) answers `Unavailable(WHERE_VIEWS_WORK)`, whose words name Windows and Linux under X11. Test:
   `open_on_appkit_or_wayland_is_unavailable_with_words`.
6. **A build that fails is a state, not a crash.** A Windows build that fails (no runtime, no data folder) answers
   `Unavailable` with the engine's words (`the system web view could not start: ...`), and the window keeps running. Test:
   `a_failed_build_is_unavailable_with_words`, which tests the words; the engine's error itself is not injected.
7. **The Windows view is a hidden child of the window with no host channel.** `windows::open` builds it hidden, unfocused,
   incognito, with developer tools and the engine's own accelerator keys off, wry's data folder from guarantee 4, the
   arguments of guarantee 3, and no IPC handler, so the page has no `window.ipc`. It queues `Ready` when a page finishes
   loading. A hide and a show keep the page's state, a redraw of the window still arrives while the view covers its client
   area, and a key pressed while wry pumps the window's messages inside the build is delivered after it. `set_zoom` does
   nothing: WebView2 follows the monitor's scale, and bounds are physical pixels. Tests (desktop, `#[ignore]`d, not run
   yet): `windows_view_shows_hides_and_keeps_its_page`, `windows_view_reaches_loopback_only`, `view_has_no_host_channel`,
   `redraw_arrives_under_the_full_view`, `a_key_pressed_during_the_build_is_kept`.
8. **The Windows view takes its chords from the page and sends everything else outside.** The controller's accelerator key
   event, which comes before the page's own key handling, converts a key down to a chord (the virtual key and the
   modifiers held) and, when it is one of `Spec::chords`, sets Handled, so the page does not see it, and queues
   `Chord(index)`. A navigation off the granted origin (`Origin::admits`, moved by `navigate`), a new-window request and a
   download are refused in the view and queued as `Outside(url)`. The engine's handlers run inside wry's message pump on
   the window's thread and only queue an event and wake the window. Tests: `virtual_keys_convert_to_chords` (a virtual key
   and the modifiers to a chord: letters, digits, F1 to F24, the arrows; anything else is `None`); desktop,
   `#[ignore]`d, not run yet: `windows_view_takes_its_chord_before_the_page`, `windows_view_sends_other_origins_outside`,
   `windows_new_window_goes_outside`, `windows_download_goes_outside`.

The neutral chord (`Chord`) is a lowercase letter or another character, F1 to F24 or an arrow, with Ctrl, Alt, Shift and
Super as flags. The window converts its resolved key table's chords to it (the table, and what `Primary` means, are the
window's); a chord the form cannot express is not taken from the page, a stated limit. A view only reports which chord of
`Spec::chords` matched. No test of this crate claims the window's conversion; the Windows view's own, from virtual keys,
is guarantee 8.

Limits: a view takes only the chords of its `Spec`, and the Windows view converts only letters, digits, F1 to F24 and
the arrows, so a chord on punctuation is not taken there. It reads Ctrl, Alt, Shift and the Windows key from the keyboard
state when the event arrives, so a modifier pressed by another program's synthetic input is read as held.

## Tests
`cargo test -p sot-webview --locked` on any computer: every rule is pure or runs on the fake, and on Linux the crate builds
no GTK, WebKit or WebView2 code. The fake (`fake::fake(&spec)`, behind the `fake` feature outside this crate's own tests) records
each call in order in a `Probe` and loads as a view does, with `keep_fragment` applied; a test queues events through the
`Events` it built the `Spec` with.

The Windows view's desktop tests (`src/windows_tests.rs`) need a logged-in Windows 11 session, since an ssh session has no
desktop, and open a window; each is `#[ignore]`d and run by name. They have not been run yet: until a session has run
them on a Windows computer, the Windows view is checked only by `cargo check` and clippy for `x86_64-pc-windows-gnu` and
`x86_64-pc-windows-msvc`, which the local gate's Windows lines run over this crate (`scripts/tests/rc-gate.sh`).
