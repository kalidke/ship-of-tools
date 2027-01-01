# Previews

When you cursor a file in any mode, the preview pane renders it at the fidelity
appropriate to its type. The backend first asks the Julia kernel: a
[`FileType`](@ref) plugin claims the path with [`matches`](@ref) and returns a
[`PreviewPayload`](@ref) from [`preview`](@ref). When no plugin claims it, the
backend reads the file itself; that is how raster images and plain text are
served. The payload's `mime` tells the
frontend which renderer to use; the bytes are opaque to Rust. Adding a format is a
Julia-only change — see [The Dispatch ABI](../extend/abi.md) and
[Writing a FileType Plugin](../extend/filetype.md).

Drag with the left mouse button to select text in a rendered markdown, source or plain text preview, then press
Ctrl+c (Cmd+c on macOS) to copy it. Ctrl+Shift+c (Cmd+Shift+c on macOS) also copies the selection; `Ctrl+y` copies all
fenced code blocks in a markdown preview.

On a page of a PDF the same drag selects whole words, in the order the PDF's text runs, and marks them; Ctrl+c
(Cmd+c on macOS) copies them, the words of a line joined by spaces and the lines by line breaks; a subscript or a
superscript is joined to its letter with no space, and a section's number and the title beside it are one line. A press on a page
focuses the preview. The first press on a page reads that page's words, and a drag you made while it read marks them when
they arrive, even if you let go first. Turning the page, showing another file or session, or the PDF being written again
clears the selection, and so does a press elsewhere and Escape; zooming and panning keep it. A page with no text says
`There is no text to select on this page.` once. If the computer that runs your sessions cannot read a page's text, the
window says so, and if that computer has an older Ship of Tools it says `The computer that runs your sessions has an older
Ship of Tools that cannot select text in a PDF; update it.` once for the connection. With drawing on (`d`) a drag draws
instead. When you let go, the selected words are shared with the session's agent, with the PDF and the page; see
[Selecting text](drawing.md#Selecting-text).

```@raw html
<DemoLoop name="pdf" caption="With the preview focused, n and p page through a PDF, then = zooms in to read it." />
```

```@raw html
<DemoShot name="preview-hdf5" caption="An HDF5 file: groups, datasets, shapes, element types and attributes." />
```

## Built-in file types

These plugins ship under `julia/plugins/` and the kernel loads them at startup.
Each is a built-in that travels the exact same dispatch path a third-party plugin
would.

| Extension | Representation | Fidelity |
|-----------|----------------|----------|
| `.jl` | token spans (kind + text) from `JuliaSyntax.jl` | syntax-highlighted source, no client-side re-tokenizing |
| `.md`, `.markdown` | raw UTF-8 bytes | rendered markdown (comrak + cosmic-text), with its formulas typeset, in table cells too; one that cannot be drawn shows its LaTeX |
| `.toml` | raw UTF-8 bytes | code/text renderer |
| `.json` | raw UTF-8 bytes | plain text today (pretty-print / colour planned) |
| `.txt` | raw UTF-8 bytes | plain text renderer |
| `.pdf` | one rasterized page (poppler) | paged; `n`/`p` turn pages with the preview focused, rasterized backend-side to fit the pane |
| `.mp4`, `.webm`, `.mov`, `.mkv`, `.m4v` | a single poster frame (ffmpeg) | still poster in the pane; `Ctrl+o` opens playback in the browser |

The plugin module and MIME type behind each row are listed under
[Built-in preview plugins](@ref builtin-preview-plugins).

PNG (and other raster images) render directly through the frontend's image quad
path — the same path the PDF and video plugins reuse by returning `image/png`. An SVG file is drawn (resvg) by a
helper process of the window, so a file that is too large or too slow to draw ends only that helper; its text shows until the
picture is drawn, and the picture takes the same path, so it zooms and pans as a PNG does.

A PNG's embedded pHYs density supplies a scale bar only when both axes have the same metre-unit density of at least
100,000 pixels per metre (10 micrometres per pixel at the cutoff). Lower densities, including CairoMakie's print DPI,
give no scale bar. A calibrated `.scale.json` sidecar takes priority; use `Primary+s` to enter the pixel size in nm
when scale is unknown.

A few notes on the table:

- **Julia source** is tokenized on the kernel side into `{spans: [{text, kind}]}`,
  so the frontend colours it without parsing Julia. The token kinds map to the
  frontend's colour set (`keyword`, `comment`, `string`, `number`, `op`, `punct`,
  `type`, `ident`, `text`); concatenating every span reproduces the file
  byte-for-byte.
- **PDF** is the one format whose preview takes a page parameter — the only
  built-in that addresses *which part* of a file to render. Pages rasterize on the
  host where the file lives (poppler's `pdftoppm` / `pdfinfo`), matching the
  backend-side-decode model.
- **Video** deliberately does *not* play in the pane. A native player (HTML5
  `<video>` with hardware decode) beats streaming decoded frames over a socket, so
  the pane shows a poster and `Ctrl+o` pops the real file out to the browser.

The previews use the computer's own poppler and ffmpeg when it has them on its search
path. Where it has none, the first preview that needs one downloads Julia's copy, once
for this computer and this user: about 160 MB for poppler and 210 MB for ffmpeg, with no
administrator rights and nothing installed system-wide. That preview shows a note saying
so, and you select the file again when the download ends. A failed download shows the
reason in the note and is tried again after ten minutes. The copy lives in your Julia
depot (its record in a `ship-of-tools` folder there, the files in the depot's artifacts);
deleting that folder makes the next preview fetch again.
A tool you install later is used from the next preview. When a page or poster cannot be
made (the tool fails or takes longer than its bound of 8 seconds), the plugin returns a
`text/markdown` note explaining why — never a silent blank pane.

## HTML files show as a live page

An `.html` or `.htm` file in the project shows in the preview as the live page, in the
system's own web view, where the window can show web pages inside it: on Windows, and
on Linux under X11 when the helper `sot-webview` stands beside `sot` and
`libwebkit2gtk-4.1-0` is installed (see [The home base](interface.md)). The page is
served by the daemon's page server, so the figure and movie beside it load and a
missing one shows that the page dropped it; a page whose links start with `/` is
refused there, and the preview then shows the file's text with the reason in its
box. A link off the page does nothing in the preview, as a new
window and a download do not; `Ctrl+o` opens the file in the browser. The preview's other messages show on the
status line while a page shows, a help box or the close question over the preview hides
the page until it ends, and the navigation pane's long names are not drawn over it.
Without a web view (macOS, a Wayland window, a daemon older than the window) the
preview shows the file's text as before. `Ctrl+o` opens the file in the browser from the
navigation pane, and in every case where the preview shows text; while a page holds the
preview's keys it is the page's, so click the navigation pane first. A click into the page
gives it the keyboard (measured on Linux; on Windows written and not yet seen working), so a field in
it can be typed in, and the window's own keys still act from the page ([Keybindings](../ref/keybindings.md)
lists which). On Windows a pinch on the touchpad goes to the page, which may zoom by it as a 3D view does; any
other page is enlarged by it until you pinch back or another page shows. On Windows a page that moved its own place in the file (its `#`
part) may not load again when the file changes. A page is laid out at the pane's width and height from
its first view and follows the pane when it changes, and a script that measures the view once, as the page
loads, reads the pane's size (measured on Linux; on Windows not yet known). One that measures before the pane
has taken its rectangle, such as when the window is resized while the page loads, may read the earlier size.

**A page stays as you left it.** Go to another session or to the home base and come back: the page stands as it was, a
figure as you turned and zoomed it, at the same step and scroll, with the text you typed, and nothing is loaded again. Each
session keeps the last page you had in its preview, and the window keeps the pages of the last four sessions that have one,
on whichever computers they are. A fifth session's page ends the one you had not looked at for the longest time, and that one
loads again when you come back to it. Another page opened in the same session takes the first one's place. Closing a session
ends its page, and closing the window ends them all.

A kept page loads again, from its start, when

- its file, or a picture, style, script or other file it was loaded with, has changed since, on your return at the latest (the
  old page can show for a moment, until the session's computer has said so). Data that a script of the page fetches by itself
  does not count, so a page that reads live data stays as you left it;
- you have had another page in the same session since;
- the service (`sotd`) of its computer was started again. A connection that dropped and came back changes nothing.

To load a page again yourself, such as one whose script read its data as it loaded, right-click it and choose **Reload** in
the menu (on Windows **Refresh**, which has not been tried yet). A page that uses the right button itself may show no menu:
open another page of the session and come back. Where storage is slow to say whether a page's files have changed, the page
stays as you left it, and a change shows on a later return.

While it is not on screen a page is quiet: it draws nothing and makes no sound, and it goes on when you come back. On
Windows the window asks the system to put it to sleep, which has not been tried yet. On Linux its timers run once a second,
which costs about one percent of a processor core for a 3D page; only a script that computes in the background without pause,
or fetches without pause, goes on at full speed.
Four pages take memory: four 3D pages of 12 MB each took 1.0 GB on Linux, one of them 0.36 GB. The first page of a session
takes about half a second longer to show than the next ones. With a service older than
the window, one page is held and each return loads it, as before 0.8.

A page that an agent shows you goes to the preview the same way, and no browser tab opens: `show-result <page.html>`,
`sot-fe preview` and `sot-fe docs` all put it there. `sot-fe docs` opens your browser only where the preview cannot show
the page, and tells the agent why: your window draws no web pages (macOS, Wayland, a window before 0.7.7, no web view
installed), the page lies in another session's folder, a link of it starts with `/`, or it loads a script, a module or a
style from the internet, which a page in the preview never reaches (a font from there is only replaced by another). A
package's documentation built by Documenter does so, and opens in the browser. A page that shows later, because you are in
another session, are editing a file or have the home page up, waits in the preview and opens no tab. A file from outside the
session's folder, such as one of another checkout, is never shown in place of the session's own: the agent is told what to do
instead. Ask the agent for the browser and it adds `--browser`. The agent can check that a page is drawn with `sot-fe shown`.

## Opens in the browser, not the pane

Some formats are interactive and belong in a real browser rather than a
static pane. Consistent with the video policy, these are popped out to the OS
browser through the backend connection, local or remote, rather than rendered
in-pane:

- **Pluto notebooks** (`pluto_demo.jl`, `pluto_demo2.jl`) — opened as live Pluto
  sessions in the browser. As `.jl` files they still get a syntax-highlighted
  source preview in the pane.
- **Quarto documents** (`quarto_julia.qmd`) — the rich rendered form opens in the
  browser; the source previews as text in-pane. On Linux the Julia engine server a
  render starts ends when the backend daemon ends; a `quarto render` of your own that
  found and reused that server (Quarto finds it through `XDG_RUNTIME_DIR`) starts a
  new one after that.

These all follow the same "rich/interactive content lives in the browser" policy.

## A page that acts

A page opened in the browser by `Ctrl+Shift+w` or by `sot-fe docs` (with `--browser` or one of the flags below) can read session states and act on rows of the daemon serving it. Its script
posts JSON to its own URL:

```javascript
const response = await fetch(location.pathname + location.search, {
  method: "POST",
  headers: {"Content-Type": "application/json"},
  body: JSON.stringify({verb: "states"})
});
const answer = await response.json();
```

`states` answers `{ok: true, rows: [...]}`, sorted by handle, including sessions outside rows. Each entry has
`handle`, `host`, `repo`, `row`, `state`, `summary`, `question`, `options` (objects with `key` and `text`), `recommend`,
`page`, `waiting`, `status_at` and `last_seen`, and a `widget` and `widgets` while the session's folder has any ([A session's widgets on a page](#A-session's-widgets-on-a-page)). An absent string is empty, and `row` is empty for a session outside any
row. A question's `Options:`, `Recommend` and `Page:` parts are separated into those fields; `page` is only a question's decision page, and a `Page:` on any other line offers nothing. Only this daemon's host
entries are listed, and then each session of another computer that a window connected to both computers declared: its
`host` is that computer, its `row` is empty and it carries no question parts. An unreadable or damaged registry answers 500 `handler_error`; an empty `rows` array means a
successful read found no sessions of this daemon.

Post `{verb: "goto", handle: "session-handle"}` to switch the window that opened the page to that row. Post
`{verb: "open", handle: "session-handle"}` to open the page the row's question names. The daemon reads the question
again and requires an absolute page under that row's project folder. It grants a site rooted at that row and checks
each file request there. Unix grants hold the row folder by identity and open files relative to that held folder;
Windows retains a path-based check/open race. The page
script supplies a handle; it cannot select an arbitrary file. These actions need no confirmation and answer
`202` with `{ok: true}`. They go to the page's own window even when another window is in use, locally and through a
remote window's page proxy. `{verb: "open", handle, embed: true}` instead answers `200` with `{ok: true, url}`, a
path on the calling page's own origin for an `<iframe>`, and opens nothing. The framed page is served sandboxed
(`Content-Security-Policy: sandbox`, see below), so it cannot read its parent and its own requests to the page
channel are refused: it can be read but calls no verb. A page keeps one embed at a time, so a new one replaces the last.

Replies are JSON and never cached. A refusal has `error` (the explanation) and `code`: `not_a_row` (409, including a
foreign session, whose daemon is named), `no_page` (409), `page_outside` (403), or `window_gone` (503). States still
works while the window is away. Missing fields, malformed JSON and unknown verbs answer `bad_request` (400).
Post `{verb: "reply", handle: "session-handle", text: "approve"}` to answer that session. Text trims ASCII spaces,
must be nonempty and fit in 512 UTF-8 bytes, and must contain no controls, line separators or invisible formatting
characters. Invalid text answers 400 `bad_text`, naming the refusal. Accepted text gains the visible `[sot-page] `
mark. Only a page opened with a reply scope answers: `sot-fe docs --direct` gives a session's own page its row,
`--direct-all` gives a list page every row, and a question's page opened by `open` answers its own row. Such a reply
is typed at once at the session's free prompt, or held until the prompt frees, and answers 200 with its receipt:
`sent`, `held`, `refused` with the reason, or `unknown`. A page opened without a scope is refused, 403
`no_reply_scope`, and nothing is typed or offered anywhere. Every reply leaves one line in the daemon's log, whatever
became of it. `sot-fe docs --shared` also admits the page to the shared-workspace verbs, and `states` answers `shared: true` or `false`.
A page opened with a reply scope or this right has them on its entry document alone, the page you opened (a folder and its
index are one entry). Every other document it serves, whether in the same folder, reached by a link out of it or framed
by the page, is shown sandboxed: it has neither, and what it posts is refused. Following a link from the entry therefore
stays at the same address, and a link back to the entry has both again. A sandboxed document can still download, open a
new tab, submit a form, show a dialog and read what the page's server answers it (`fetch`, module scripts, fonts); it
loses `localStorage`, `sessionStorage`, cookies and workers, and on a page served from its own port (one whose links
start with `/`) a reply scope or this right is refused, so such a page has neither. The rights follow the entry document
whatever markup it takes in, so an entry must not insert another document's HTML into itself (it would run with the
entry's rights), nor act on what a sandboxed page sends it (a query, a fragment, a message). A page opened with a
right is served on a port of its own and every other page on the plain one; a browser gives two ports two origins, and
the daemon answers a page address only when it is written `127.0.0.1:<port>`, so a plain page, even one that learns the
entry's address, cannot post with the entry's rights (the daemon refuses its post, and any address written with a name
such as `localhost`), and the entry's address is no page at the plain port. Entries that hold a right still share one
origin with each other, and every page at `127.0.0.1` shares cookies with the others, since a browser ignores the port
for them.
Two pages have it. One is the page that `[home] page`
names in the window's `settings.toml`, by the window's word, and only if that page uses relative URLs; any other page asked for with it is not opened, and the daemon's refusal names relative paths.
The other is the release's own Projects page, which the [overview](modes.md#The-overview) shows, by the daemon's own word: a window asks for it without naming a page or a right. The shared-workspace verbs `shared.read`, `shared.change` and `shared.dismiss` answer a page without that right
403 `no_shared_scope`, and one with it 409 `not_joined` until this computer's daemon has joined a shared workspace with `sotd shared join`; once it has, they read and change the workspace's records.

The typing rechecks the mark and the target handle and uses the wake's free-prompt gate, sharing one typing attempt
per row. It refuses a dialog, a menu, unsent text a person typed (the refusal quotes a one-line draft) and an
unsupported agent, and holds a reply for a
working screen or a running Stop hook; only a Ready Claude capsule row is supported. A line wider than the pane wraps
and is checked across its rows before Enter. A sent line carries the mark in the pane and the transcript.
`typed_not_sent` means text was typed but Enter withheld, and `unknown` means delivery could not be confirmed; inspect
the pane before trying again. An unsent page line is never completed by the wake. A card answer counts as the
person's word, a merge, a tag or a registration in General included, behind the card's acknowledgment of what it
does. The mark is not proof of physical keyboard input, since existing `pty.input` callers can type text.

The channel requires the site's live nonce or explicit pool query secret and a matching browser Origin. Keep
`location.search` in a pool page's POST URL: cookies alone do not authorize verbs, since another open may replace
the browser's cookie while an old tab remains. Other origins and
requests without Origin are refused (403); OPTIONS cannot authorize a cross-origin request (405). POST bodies need a
Content-Length and fit within 4 KiB; valid requests reuse their connection for polling. The last eight prefix pages
opened by a window keep working, so a queue page can open a decision page and keep polling. A site with root-relative
links uses a pool port instead, with one site per window: opening another pool site replaces it.
Decision pages opened by a verb must use relative paths for assets and navigation, such as `assets/app.js`;
root-relative paths such as `/assets/app.js` are unsupported and normally return 404.
All page listeners share separate budgets of four body readers, four states handlers and four action handlers;
stalled actions cannot consume polling slots. Excess requests answer 503 `server_busy`. A handler exceeding five
seconds answers 503 `handler_timeout`; stalled blocking work keeps its class's slot until it ends. These errors have the same
JSON `error` and `code` fields and can be shown by the page.

The fixture at `rust/backend/tests/fixtures/page_channel/index.html` lists states every three seconds and provides
Go to, Context and reply controls for checking the channel in a local or remote window.

A page can also show data that lives outside its repo. When the repo tracks a
symlink to a folder on a mounted share or drive (under `/mnt`, `/media` or, on
macOS, `/Volumes`), images and movies on the page load through that link, and
movies seek; nothing needs to be declared. Write the link as the share's absolute
path, as `ln -s /mnt/<share>/... <name>` does: a relative target, or one that runs
through another link or a `..`, is refused, and so is a symlink inside the share: a
link serves only the files directly under its target folder, by their own names. A file in your home folder, or with a
folder or name below the mount folder, on the file's real path, that starts with `.`,
is never served through a link (a link itself named `.data` still serves).
Anything else is refused with a message saying why, which the browser shows when
the missing file is opened in a tab of its own: a link git does not track (`git
add` it and reload), a linked file that is not under those folders or does not
exist on the computer whose daemon serves the page (is its share mounted?), a
link to `/`, to your home folder or the repository or a folder inside it (in any letter case), to a link whose target is not written as the share's absolute real path, a
`..` in the path, `.git`, a repo file outside the page's site folder (the
outermost folder above it, within its repository, that holds an `index.html`),
or a file that changed while it was being
opened. On macOS, following a link needs git, which means the Command Line
Tools; the daemon picks up tools installed later at its next restart. On Windows
no link is followed, so a page there never shows linked data.

## Pan and zoom images

With the preview focused (`Ctrl+Right`), `=` zooms an image in and the arrow
keys pan it. Same-size images in a directory share zoom and pan, so stepping through a run's plots keeps your
framing.

```@raw html
<DemoLoop name="zoom" caption="With the preview focused, = zooms an image and the arrow keys pan; the next same-size image opens at the same zoom and pan." />
```

## Drawing and selecting for the agent

With the preview focused, `d` draws over an image and `Shift+d` shows a blank canvas to sketch on. The session's agent
is given the drawing, or text selected in a preview, at its next prompt. See
[Drawing and selecting for the agent](drawing.md).

When you return to a session, the preview shows its parked file immediately. Once you settle there, the window asks for the visible file again if the preview is idle. If the file changed while you were away, the preview updates.

## What the session sees of your preview

A session can ask what you are looking at in the preview, so "look at the figure I have open" or "what is in the
part I zoomed into" needs no file name. When asked, the session runs `sot-fe shown`, and it learns the file and the
part in view: for an image, the zoom and the region shown, in the image's pixels; for a PDF, the page and the region;
for text or markdown, the file's lines in view. It is also told whether the preview is pinned, and whether a drawer
at full height or a maximized pane hides it. While you edit a file it is told the file and that you are editing it,
with no lines.

The answer comes from the window you used last (the one whose keys or mouse you used most recently, the same window
that opens a page a session shows you), and describes it as it was within about two seconds of your last change there (half a second once you stop changing it, and at most two seconds behind while it keeps changing, as a file does that a program rewrites several times a second). It
covers the session that window shows: a session you are not looking at is told which session you are looking at
instead. An image larger than 6000 pixels and 20 MB is described in the smaller copy the window was sent, and the session is told to scale the region by the ratio of the file's size to the copy's. Where the window shows a summary or a note in place of the file's text (an HDF5 file's summary, a binary), no lines are told. While a full-height drawer or a maximized pane hides the preview, an image or a PDF page is told with its zoom and no region. A window,
or a computer that runs your sessions, on a release older than this answers that it cannot tell.

## A session's widgets on a page

A job shows how it is going with a [widget](widgets.md), a small file in its project's folder. A page that reads `states`
(see [A page that acts](#A-page-that-acts)) finds the widgets of a running session's folder on the session's entry, and
draws them itself: `widgets`, a list by name, and `widget`, for a page that draws one: of those that are no image and no page and
were written within 15 minutes of the last one written, the first by name. A widget has a `name`, a `label` (empty when none was given), the time of its last write as `at` in Unix seconds, a
`state` (`done`, `failed`, `asks` or `idle`) unless its job runs, `now`, `value`, `of`, `read` and `every` where its job says [how it stands](widgets.md#The-file), a `form`, and the members of its form:

| `form` | members | what it is |
|---|---|---|
| `value` | `text`, and `unit` when one was given | a short text, at most 40 characters |
| `progress` | `value` and `of`, both numbers | how far a job is; `of` may be 0, so a page divides with care |
| `series` | `points`, and `unit` when one was given | the last numbers in the order they came, at most 500 |
| `image` | `file` | a PNG, a JPEG or an SVG, by its path from the session's project folder |
| `page` | none | no graphic: the widget has a web page alone |

For example `{"form": "progress", "name": "epoch", "label": "epoch", "at": 1767225600, "value": 3, "of": 10}`. A later release may add a
form: draw the forms you know and skip a widget whose `form` you do not. A widget of any form may have a `page`, the web page that opens from its card in the Widgets drawer;
what that page draws is not in the entry. An entry has neither key when there is no widget.

For a session on another computer, the entry reaches the hub's `states` only while a window is connected to both computers, and it can be
about 3 seconds behind plus the time of two round trips.

## Messages about the preview

What the preview says about something you just did in it, such as an SVG it could not draw or a crop it refused, shows on the status line and also in a box at the foot of the preview pane, in the look of the help peek. The box stays for 5 seconds and fades; a newer message replaces it, a switch to another row or another file drops it, it does not show while you edit, and a help peek (`Ctrl+?`) shown at that moment takes its place. The status line keeps the message after the box is gone. Some messages are in the box alone, and the status line stays as it was: an equation that could not be drawn, and a file that could not be previewed or drawn again after another program changed it, the window reconnected, or you returned to its session, unless you had asked for the preview meanwhile (selecting the file, turning a page, zooming), when the status line says it too. When a file you are looking at cannot be previewed again, the pane keeps the older content, and its title ends `REFUSED, view not updated` until a preview of it succeeds or another file is shown, long after the box has faded. Some messages are on the status line only: a page or video opened in the browser (and its failures), saving in the editor. The messages about a drawing or a selection are in [Drawing and selecting for the agent](drawing.md#Other-things-the-window-says).

## Capturing a preview region for the LLM

For raster image previews you can zoom in, then, with the preview focused
(`Ctrl+Right`), press `Ctrl+Shift+a` to crop the visible
region and hand it to the session's agent in the agent pane, with a question
such as "what's the artifact here?". The crop is taken from
the source image on the backend and delivered to the agent, so it
sees exactly the region you are looking at.

`Ctrl+c` (`Cmd+c` on macOS) on a picture is a copy instead: the same crop is taken,
and a line of text that names the cropped picture, a file on the computer that
runs the session, is put on your computer's clipboard. The picture itself is not
copied, so the line is useful in a program that can read that computer's files,
such as the agent pane. Nothing is typed into the agent pane and the focus stays
on the picture. The line reaches the clipboard when the crop is ready, which
the status line says with `copied ROI` and the crop's size; a paste before that
pastes what was on the clipboard before. A crop the backend cannot make says so,
for both keys. Where a text file, or words selected on a PDF page, are shown,
`Ctrl+c` still copies the selected text.

## Formats added by external plugins

File types do not have to be built-in. The [HDF5 worked example](../extend/hdf5.md)
ships as a separate package and claims `.h5` (see the `sample.h5` fixture) with no
Rust changes. It is a dependency of the kernel's environment and is registered in
the kernel's lazy-load table (`LAZY_PLUGIN_FOR_EXT`), which loads it on the first
`.h5` preview.

## Adding a new file type

A `FileType` plugin is small: a subtype, a [`matches`](@ref) predicate, and a
[`preview`](@ref) that returns a [`PreviewPayload`](@ref) with the right MIME.

```julia
module CsvPreview

using ConceptExplorerCore

struct CsvFile <: FileType end

ConceptExplorerCore.matches(::Type{CsvFile}, path) =
    endswith(lowercase(path), ".csv")

function ConceptExplorerCore.preview(::Type{CsvFile}, path)
    lines = readlines(path)
    ncols = length(split(lines[1], ","))
    table = String[]
    for (i, line) in enumerate(lines)
        push!(table, "| " * replace(line, "," => " | ") * " |")
        i == 1 && push!(table, "|" * repeat(" --- |", ncols))  # header rule
    end
    PreviewPayload("text/markdown", Vector{UInt8}(join(table, "\n")))
end

end
```

The plugin runs in the kernel, not in your REPL: add the package to the
`julia/kernel` environment (`Pkg.develop` or `Pkg.add`), then add it to the
kernel's `using` list or map its extension in `LAZY_PLUGIN_FOR_EXT`. Today that
works only from a source checkout. No Rust change is needed. See
[Discovery](../extend/discovery.md) for what loads today. For the full contract and discovery rules see
[The Dispatch ABI](../extend/abi.md) and [Writing a FileType Plugin](../extend/filetype.md).
