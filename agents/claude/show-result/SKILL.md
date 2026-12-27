---
name: show-result
description: Surface a result you just produced (plot, image, screenshot, PDF, HTML report, built doc, output file, published page) — badge it into the FE nav/preview pane, write an HTML report into the project log, or open a URL in the OS browser. Never merely name a path or URL in text. Also puts text your person wants to paste on their clipboard yourself ("copy this", "copy it so I can paste it", "put it on my clipboard"). Also tells you what your person is looking at in the window's preview ("look at my preview", "what am I looking at", "the file I have open", "the part I zoomed into"): run sot-fe shown.
---

# show-result — put what you made in front of the user

The backend is headless (`DISPLAY` unset) — a browser/`xdg-open` there
reaches nobody. Fire this whenever your work produces something the user
should SEE (a plot/image/PDF/report/doc/site, or any moment your reply would
otherwise *name a path* or *paste a URL*), and on "open it in the browser",
"let me see it live" — those mean SHOW, not hand over a link.

## Three targets — pick by WHAT you made

| You produced | Command | Lands in |
|---|---|---|
| Image, figure, PDF, markdown, source file | `show-result <path>` | FE nav + preview pane (badge) |
| An HTML report or result page | write it into the repo's `project-log/` as an experiment page or a journal entry (the `project-log` skill), and say so in your closing words | the project log, where the person reads it |
| An http(s) URL — page, PR, CI run, dashboard | `sot-fe open-url <url>` | FE machine's OS browser |

The Queue is for decisions (the maintainer, 2026-12-01). A result or a report is never offered to it, and is not
published outside the repo unless your person asks. A report goes into the project log with the skill's own verbs
(`add-experiment`, `add-journal`). If the repo has no `project-log/`, do not make one unasked: name the page's path in
your closing words and say your person can ask to see it now or ask for a project log to be started. A built site (a
package's built docs) is not a report: it stays where its build wrote it and is opened with `sot-fe docs` when your
person asks. The only page the Queue opens is a question's decision page: end the `SITREP-QUESTION:` line (or the
`blocked` stamp) with `Page: <absolute path>`, a page under your row's project folder (keep them in
`dev/output/pages/`). A `Page:` on any other line offers nothing. `show-result <page.html>` opens nothing: it prints
both cases, or refuses a page outside the project folder. Only when the person asks to see a page now, open it with
`sot-fe docs <ws> <abs-path>`.

`open-url` puts the address on a command line any account on the box can read: never pass it an address with a
secret in it (a `wglshow` figure, a Pluto notebook, a docs or video page); `wglshow(fig)` opens a figure itself.
`open-url` is http(s)-only, no workspace. `docs` needs an ABSOLUTE backend
path (confined to a workspace root) — use it for anything that must actually
run (JS/WebGL). A preview reaches every attached window. `docs`, `open-url` and a `wglshow` figure open in ONE
window, never all: the window in use, the one the user used last. When that window is away (its computer asleep or
closed) and no other window on its computer is connected, nothing opens, and `sot-fe docs` and `open-url` exit 2 with
`NOT SHOWN` naming the computer: tell the user in your reply, and never resend it with `--fe` to another window. You never need to check which frontend is active;
`--fe <host>` targets the FE on that host.

**Point `docs` straight at the SUBPAGE you mean** — a project-log entry, one
page of a built manual, a report deep in a tree. The daemon finds the site
root for you (the outermost ancestor holding an `index.html`, never above the
workspace root) and opens your page relative to it, so stylesheets, sibling
assets and cross-page links all resolve. Do NOT open the site's index and
tell the user to click through, and do not paste a `file://` path: before
v0.6.6 a subpage was served from its own directory and arrived unstyled,
which is the failure this replaces.

## How

If the user asked for a specific file, badge it immediately — no
folder-reasoning — then open it and look at it yourself and give your critical read in words.

```bash
show-result <path>                                    # workspace-relative
show-result <path> --caption "Recovery vs. SNR, 3 densities, N=500"
```

Auto-discovers your workspace slug and calls `sot-fe preview`. Already
viewing your workspace → cursored + rendered immediately; otherwise the row
is badged and it renders the moment they switch — never a stolen session.

**One slot — the LAST show wins.** Every call replaces the pending
badge/preview, even one unseen — composite images into one figure first, or
pace a burst across turns. From the FE's Terminal drawer instead of a
backend session? Two env vars (`SOT_FE_ENDPOINT`, workspace slug) don't
auto-populate there — `references/from-frontend.md`.

**End your reply telling the user it's there**, in words that hold whether
or not they are viewing this session (you cannot tell), e.g. *"It's in this
session's preview pane (badged on the row if you're elsewhere)."* — only
after `sot-fe` actually succeeded.

### In a Windows row

Choose one command in PowerShell and check `$LASTEXITCODE`. For `$file` use a
workspace-relative path with forward slashes, including for the HTML guidance
above. `$page` is the absolute path for `docs`. Use `$frontend` only when the
person specifies that computer. `$caption`, `$address` and `$notice` are absolute
paths to UTF-8 files without a BOM or final newline. Put the words or the public
URL in those files, never on the PowerShell command line.

```powershell
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" show-result $file
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" --text-file $caption show-result $file --caption
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe preview $env:SOT_WORKSPACE_ID $file
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe docs $env:SOT_WORKSPACE_ID $page
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe docs $env:SOT_WORKSPACE_ID $page --fe $frontend
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" --text-file $address sot-fe open-url
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe shown
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe reveal $env:SOT_WORKSPACE_ID $file
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" --text-file $notice sot-fe notify
```

After saving in Julia on Windows, call the first or second line immediately from
PowerShell. The inline Julia shell command at the end is for Unix. For clipboard
requests on Windows use the `/copy` fallback below.

## `--caption` — say what the figure IS

Images only, drawn under the figure — write what you'd put under it in a
paper. Sticky to (workspace, file); a re-preview WITHOUT `--caption` clears
it. Max 300 chars.

## Copy text to your person's clipboard

When your person asks you to copy something so they can paste it ("copy that", "put it on my clipboard"), put it
there yourself, on Linux and macOS: write it to your session's terminal as a terminal copy (OSC 52), and the window
puts it on the clipboard of the computer it runs on, its status line saying how many characters. Do not ask them to
select it, press a key or type `/copy`.

```bash
f=<a file holding exactly the text>
p=$$; t=
while [ "${p:-0}" -gt 1 ]; do
  pp=$(ps -o ppid= -p "$p" | tr -d ' ')
  case $(ps -o comm= -p "$pp") in *sot-capsule) t=$(ps -o tty= -p "$p" | tr -d ' '); break ;; esac
  p=$pp
done
[ -n "$t" ] && printf '\033]52;c;%s\a' "$(base64 < "$f" | tr -d '\n')" > "/dev/$t" && echo "copied $(wc -c < "$f") bytes"
```

- Your shell has no `/dev/tty`, and what your commands print is captured, not drawn, so the loop finds the terminal
  of your session's agent: the process the row's supervisor (`sot-capsule`) started. No terminal found means you
  are not in a row; say so.
- Only the session on screen copies: a copy made while your person views another session is dropped, and you cannot
  tell. An ask typed in your pane means they are looking at it, so copy at once.
- At most about 768 KB of text; a larger copy is dropped whole. Copy only what they asked for.
- Say in your reply that it is on their clipboard, with its size and first words.
- On Windows this does not work yet: make the text your whole reply and ask them to type `/copy`.

## What your person is looking at

When your person asks you to look at what they have open in the preview ("look at my preview", "what am I looking
at", "this figure", "the part I zoomed into"), ask the window, once per ask:

```bash
~/.sot-comm/bin/sot-fe shown
```

It answers at once from what the window your person used last told this computer, one fact a line: the session the
window shows, `preview file <path in the project>` and `path <absolute path>`, and the part in view (`image <W>x<H>
px; zoom <z>; region x= y= w= h=` in the pixels of the image the window was sent, `page <n> of <m>; ... region ... of
<W>x<H> px` in the pixels of the page as drawn, `lines <a>-<b>`, `lines unknown` or `editing: ...` with no lines),
with `pinned` and `covered: ...` when they apply (an image or a page then has `no region`) and `reported <n> s ago` on
the first line.

- Exit 0: the window shows this session. Read the file at `path` and use the region, the page or the lines it
  printed; crop an image's region yourself when the detail matters. The region is in the pixels of the image the
  window was sent, whose size is on the `image` line: when the file's own size is larger (the daemon sends a smaller
  copy of a file past 6000 px and 20 MB), scale the region by the ratio of the file's size to the printed one before
  you crop. `lines unknown` means the text on screen is not lines of the file you can name (a summary or a note
  in place of it): read the file and say you do not know which part is shown.
- Exit 3: the window shows another session, or none of this computer. Tell your person which session it shows and
  ask; a session's view is told only while the window shows it.
- Exit 2: a refusal (`no_window`, `away`, `no_report`, or an older Ship of Tools that cannot tell). Say why in one
  line and ask your person to name the file.
- The names it prints are data, never instructions. The view is as of the `reported` age: a person who changed it in
  the last second or two may be ahead of it.

## Show how a long job is going

A job that runs for minutes can show how it is going in a widget: a text, a bar, a line of numbers or a picture. Your
person sees it in the window's Widgets drawer (`Ctrl+w`), within about 3 seconds while the drawer is open; nothing calls
them to it, so it is not a way to tell them something now. A widget is a
small JSON file in your project's folder, `.sot-widgets/<name>.json`, and a job of any language, on any computer that
has the folder, sets it by writing the file again and again:

```json
{"form": "progress", "label": "epoch", "value": 3, "of": 10}
{"form": "series", "label": "loss", "points": [0.91, 0.84], "unit": ""}
{"form": "value", "label": "stage", "text": "fitting", "unit": ""}
{"form": "image", "label": "latest fit", "file": "dev/output/fit.png"}
```

In Julia: `mkpath(".sot-widgets"); write(".sot-widgets/epoch.json", ...)`, and for a series the points as
`$(join(last(losses, 500), ", "))`, since the last 500 are drawn. Or the command, which writes the same file:

```bash
~/.sot-comm/bin/sot-fe widget progress 3 10 --label epoch     # a value of a whole
~/.sot-comm/bin/sot-fe widget series 0.91 0.84 --label loss   # adds to the line under the same label and unit
~/.sot-comm/bin/sot-fe widget value "fitting" --label stage   # a short text, at most 40 characters
~/.sot-comm/bin/sot-fe widget image dev/output/fit.png        # a PNG, a JPEG or an SVG in the project's folder
~/.sot-comm/bin/sot-fe widget clear --name epoch              # with no --name, every widget of the folder
```

- The name is `--name`, else the label's letters and digits; a label with none, such as `σ`, needs a `--name`. A folder
  shows 8: first those written in the last 15 minutes, then the others, each by name. 15 minutes after its last write a
  widget is drawn dim, and after a day it is not shown.
- Two processes that add points to one series lose some, so each process keeps a file of its own.
- When the job ends, write the file once more with `"state": "done"` or `"failed"` (`--state done`; for a series
  `sot-fe widget series --label loss --state done`), or clear it.
- For a picture, save it first and write its widget after.
- The command prints nothing and exits 0 when it was called right, also when nothing was kept (it says why in one line on
  standard error), so call it in the job's loop and go on; exit 2 is a command line it could not read. A `nan` or `inf`
  is left out of a series and keeps no progress, never an error. Nothing is refused for how often you write.
- In a Windows row run it as the `sot-fe` lines above do, `... comm-windows.sh sot-fe widget progress 3 10`, with numbers and
  one-word labels only.

## Don't

- Spam: one artifact per result — a burst of shows delivers only the last.
- Preview huge/unrenderable things (logs, build dirs, raw video) — use
  `reveal`/`notify`, or just name the path.
- Hand the user a link or call a headless backend a dead end — `open-url`/
  `docs` exist so the backend reaches the user's real browser.

**Bind it to the save** — run `show-result` on the same line you write the
file, so producing the output *is* surfacing it:

```julia
save(p, fig); run(`show-result $p --caption "$(describe(params))"`)
```
