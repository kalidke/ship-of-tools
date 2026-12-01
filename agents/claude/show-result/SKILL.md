---
name: show-result
description: Surface a result you just produced (plot, image, screenshot, PDF, HTML report, built doc, output file, published page) — badge it into the FE nav/preview pane, write an HTML report into the project log, or open a URL in the OS browser. Never merely name a path or URL in text.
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

## `--caption` — say what the figure IS

Images only, drawn under the figure — write what you'd put under it in a
paper. Sticky to (workspace, file); a re-preview WITHOUT `--caption` clears
it. Max 300 chars.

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
