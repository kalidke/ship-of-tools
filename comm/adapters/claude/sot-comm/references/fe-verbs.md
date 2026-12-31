# `sot-fe` — the rarer verbs and flags

`sot-fe --help` is the source of truth (it grows with the binary). This is a
shorter tour of the ones worth knowing before you need them.

## `repl run` / `repl eval`

Runs a `.jl` file (or evals code) in a workspace's persistent REPL and
returns the COLLECTED output (stdout/stderr/value/error + figure paths). A
real request/response op (`repl.execute`): blocks until done or `--timeout`
(120s default), non-destructive — runs in the REPL's *current* project, no
reset. `--fresh` on `repl run` instead RESTARTS the REPL first
(`repl.run_file`, `fresh:true`), in the workspace's own project, or the one
nearest above the file where the root has no `Project.toml`. Use it to clear
a STALE kernel (e.g. after a struct/field change Revise can't hot-reload); it's
fire-and-forget, the include's output streams to the FE drawer instead of
being collected.

Using it well (field lessons, 2026-09-17):

- Read the outcome block from stdout in the foreground. Never pipe it
  through `tail`/`head` and never background it; a run that seems stuck for
  exactly `--timeout` means stale comm scripts on that box — reinstall
  (`/sot-install`) before building any workaround.
- A line or two goes in `--code`. Anything longer goes in a `.jl` file
  inside the workspace root (`repl run` refuses paths outside it; the
  julia-repl skill keeps them in `dev/output/repl/`), run with `repl run`.
  Its errors carry the file's line numbers, and the owner can read what
  ran. A heavily quoted `--code` string fails at Julia's parser instantly,
  and a fast completion leaves NO daemon log line — only slow ones are
  logged.
- Edits not taking effect: Revise tracks only packages loaded after
  `using Revise`; for a file loaded before that, `include` it again into
  its module. A binding created by `include` inside an eval is not visible
  to a closure in that same eval (world age): read it in the next eval.
- Right after a daemon restart the workspace may read `unknown` until the
  frontend re-registers; wait for `repl status` to list it.

## `repl interrupt`

Stops the RUNNING eval, keeps the kernel (compiled packages intact) — the
least destructive recovery rung. Try this before `repl run --fresh` (which
re-pays minutes of precompile) and long before any manual `kill`.
Workspace-wide: it interrupts whatever eval is running there, regardless of
who started it. Lands at the eval's next yield point; a tight non-yielding
loop with a safepoint is stopped by the one interrupt signal the daemon sends,
within about two seconds. Code with no safepoint ignores that signal and the
interrupt is answered with an error saying so: `--force` forces it (under heavy
CPU load it may not, and its answer says so), and forcing can crash or hang the
REPL inside C code, compiling or garbage collection, so `--fresh` is the safer
escalation. On Julia 1.12, 1 of 20 interrupts of a loop that ends on its own at that very moment was answered with an error (`InterruptException`, code `repl_exception`) while the REPL kept running and kept its state; a signal that arrives as the REPL idles between evaluations can end it on 1.12, which only a synthetic signal has produced. Exit 0 = interrupted; 3 = nothing to interrupt; refuses (exit 3)
when the REPL is `not_started`/`dead` (sending would spawn a kernel) or
`starting` (a boot isn't a wedge).

## `repl status`

The daemon's own view of a workspace's REPL: lifecycle
(`not_started | starting | ready | dead`) + workspace root. Run this BEFORE
any ps/ss archaeology — `dead` needs no cleanup, the next eval respawns it.
An unreachable daemon reports as a TRANSPORT failure, distinct from any REPL
verdict — the two look identical from a failing command but point at
opposite fixes.

## `restart`

`sot-fe restart <session>` starts the Codex agent of a session that Sessions
mode marks `[not woken by mail]`, or that `sotd status` lists as not woken by
mail, again under this computer's Ship of Tools, in a new conversation that
begins by reading its handoff and its mail. Mail wakes the session afterward
only if this computer's install starts Codex with its hooks: look at the mark
again, and if it is still there, run the installer on that computer and check
that its Codex accepts `--no-daemon`; running restart again helps nothing and
ends another conversation. It ends the session's Codex program (text typed in
its input and not sent is lost). It is refused for a session that is not so
marked, for your own session by any name, and while the session is in a turn:
run it when the session is at rest, since the turn check reads the session's
registry entry, which an agent started before the update may not reach (a
running turn would then end with it) or may keep set after an Escape (the
session then reads as in a turn until another turn ends). Run it only when your
person asks, naming the session. Exit 0 restarted; 2 nothing changed; 3
something changed or may have: look at the session before you run it again.

## `shown`

`sot-fe shown` tells what the window your person used last shows in its
preview: the session, the file, and the part in view (an image's region, a
PDF's page and region, the lines of a text file), or, for an `.html` file,
whether the page is drawn live or its text is shown instead, and why. Run it
after you showed a page and must know that it is drawn, and when your person asks
you to look at what they have open; the `show-result` skill's section "What
your person is looking at" says how to read its lines and exit codes.

## `docs`

`sot-fe docs <workspace> <abs-path>` shows an HTML page, or a built site's
folder, in the preview pane, where the window draws it live, and says what the
window said of it. It opens the browser only where the preview cannot show the
page (a window that draws no web pages, a page of another session's folder, a
link that starts with `/`, a script, a module or a style from the internet, as
the sites that Documenter builds have), and its last line says why.
`--browser` asks for the browser, for a person who asks for it; `--fe <host>`,
`--direct`, `--direct-all` and `--shared` open the browser too, since a page in
the preview has no right to answer. `show-result <page.html>` and `sot-fe
preview` show a page the same way and never open a browser. The three show the
very file you name: one outside the session's folder is refused by the last
two with exit 2 and what can be done.

## `preview` / `reveal` flags

- `--roi x,y,w,h` — aim the viewport at a source-image-pixel rect (ADR 0022
  vocabulary, round-trippable); the FE clamps to image bounds.
- `--caption <text>` — a figure caption drawn under the image (images only,
  ≤300 chars). **Sticky** to that (workspace, file): survives switches and
  re-previews. Re-previewing the same file WITHOUT `--caption` clears it, so
  pass the new caption when you regenerate with different parameters.
