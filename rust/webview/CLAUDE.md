# rust/webview: the system web view (part of fe-ui)

Crate `sot-webview`, a leaf the window (fe-ui's contract, `rust/frontend/src/ui/CLAUDE.md`) will depend on; it depends
on `sot-platform`, `raw-window-handle` and `url`, and nothing of the frontend's. It holds what the window needs to show
a page the daemon granted in the system's own web view (WebView2 on Windows, WebKitGTK on Linux under X11), with no web
engine of ours: the surface the window drives, the events it drains, the rules every view keeps, and a recording fake for
the window's tests. No engine is built into it yet: `open` answers `Unavailable` on every platform, with words naming
where views will work, until the Windows view and the Linux client land.

Owns: the `View` trait (`show`, `hide`, `set_bounds` in physical pixels, `set_zoom` with the window's scale, `navigate`,
`focus_view`, `focus_parent`), the `Event` queue (`Ready`, `Chord(index)`, `Outside(url)`, `Gone(words)`; the window keeps
a clone of `Events` and drains it in its frame upkeep, and every push calls the window's wake), `Spec` (what a view is built
with, hidden), `open`, the origin rule and the fragment rule (`rules`), WebView2's browser arguments and data folder
(`rules`), the neutral chord's data (`chord`) and the fake (`fake`).

Rests on: `sot-platform` (the daemon's state folder and the computer's name) and the OS windowing system the window's
handle names.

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

The neutral chord (`Chord`) is a lowercase letter or another character, F1 to F24 or an arrow, with Ctrl, Alt, Shift and
Super as flags. The window converts its resolved key table's chords to it (the table, and what `Primary` means, are the
window's); a chord the form cannot express is not taken from the page, a stated limit. A view only reports which chord of
`Spec::chords` matched. No test of this crate claims the conversion.

Limits: a view takes only the chords of its `Spec`. Punctuation chords depend on the keyboard layout on Windows.

## Tests
`cargo test -p sot-webview --locked` on any computer: every rule is pure or runs on the fake, and the crate builds no GTK,
WebKit or WebView2 code. The fake (`fake::fake(&spec)`, behind the `fake` feature outside this crate's own tests) records
each call in order in a `Probe` and loads as a view does, with `keep_fragment` applied; a test queues events through the
`Events` it built the `Spec` with.
