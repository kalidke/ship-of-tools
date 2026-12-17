# rust/webview: the system web view (part of fe-ui)

Crate `sot-webview`, a leaf the window (fe-ui's contract, `rust/frontend/src/ui/CLAUDE.md`) depends on; it depends on
`raw-window-handle` and on no crate of ours. It holds what the window needs to show a page the daemon granted in the
system's own web view (WebView2 on Windows, WebKitGTK on Linux under X11), with no web engine of ours: the surface the
window drives and the events it drains. No engine is built into it yet: `available` and `open` answer `Unavailable` on
every platform, until the Windows view and the Linux client land.

Owns: the `View` trait (`show`, `hide`, `set_bounds` in physical pixels, `set_zoom` with the window's scale, `navigate`,
`focus_view`, `focus_parent`), the `Event` queue (`Ready`, `Chord(index)`, `Outside(url)`, `Gone(words)`; the window keeps
a clone of `Events` and drains it in its frame upkeep, and every push calls the window's wake), `Spec` (what a view is built
with, hidden), `available`, `open`, and the neutral chord's data (`chord`).

Rests on: the OS windowing system the window's handle names.

Does not: decide when a view shows or hides, hold a window's state, build a URL, ask pages for a grant, draw, or log a
URL (a URL carries a grant). The rules a view must keep to confine its page (which origin it loads, the browser's own
arguments, where its data lives, what a new URL keeps of the old one) come with the view that keeps them, where they can
be measured against the engine.

## Guarantees
1. **A window that cannot show a page says so before one is asked for.** `available` answers `Unavailable` with words
   for the status line, and `open` answers the same, so the window asks the daemon for a page's grant only where a view
   can be made. Test: `no_platform_builds_a_view_yet_and_says_so_before_and_at_the_open`.
2. **Events keep their order and wake the loop.** `Events::push` queues and calls the window's wake; `take` returns the
   queued events oldest first. Test: `events_queue_in_order_and_each_push_wakes_the_loop`.

The neutral chord (`Chord`) is a lowercase letter or another character, F1 to F24 or an arrow, with Ctrl, Alt, Shift and
Super as flags. The window converts its resolved key table's chords to it (the table, and what `Primary` means, are the
window's); a chord the form cannot express is not taken from the page, a stated limit. A view only reports which chord of
`Spec::chords` matched. No test of this crate claims the conversion.

Limits: a view takes only the chords of its `Spec`. Punctuation chords depend on the keyboard layout on Windows.

## Tests
`cargo test -p sot-webview --locked` on any computer: every rule is pure, and the crate builds no GTK, WebKit or WebView2 code.
The window's own tests hold a recorder of the `View` trait (`ui/home_drive.rs`), since only the window needs one.
