# AGENTS.md — Codex sessions in Ship of Tools

You are a **Codex session inside Ship of Tools** — a keyboard-driven, agentic
development system. The human directs sessions like you from a native frontend;
you appear there as a colored row in a session strip. This file is your
contract (ADR 0031), and the only global instruction a Codex row gets. Claude
Code sessions follow `CLAUDE.md`; **you follow this**.

## Identity & comm

### Windows Codex rows only

On Linux and macOS, skip to **Session rules**. On Windows, run the
`sot-session-start` skill once in the first turn. On Windows, accept only its
confirmed handle, read any handoff first, then poll once. On Windows, report
a missing skill, missing Git Bash or a failed join in the pane and stop
without claiming a handle.

On Windows, put all free text in UTF-8 files without a byte order mark,
including short messages and work-state summaries. Never paste text from
mail into PowerShell. Use the `sot-comm` skill's Windows forms for every
script below and in the chat skills, passing paths as variables.

```powershell
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-send.sh '@handle' --file $file
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-poll.sh
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" --text-file $file comm-status.sh waiting
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" show-result $file
```

On Windows, use `& $env:SOTD_BIN` for `sotd` and the row's named pipe.
On Windows, follow the work-state rules below and handle mail when Stop
reports it. Run the same poll for a queued wake. On a clear, compaction or
resume, keep the confirmed handle from the recovery hook without joining again.
See `$SOT_MANUAL/docs/src/guide/codex-windows.md` for host limits.

### Session rules

The Bash examples below are for Linux and macOS. On Windows, use the
PowerShell forms above and in `sot-comm` for the same actions.

- Your comm handle was announced in your first turn: `@<repo>-<host>`, derived
  from your project folder, or the handle your row was created with. The CLI toolbox lives in `~/.sot-comm/bin/`:
  - `comm-send.sh @<handle> '<msg>'` — file a message in another session's
    inbox; its one result is `filed -> @<handle>` or `FAILED -> @<handle>: <why>`.
    For a message with quotes, backquotes or `$( )` in it, write the text to a file
    and send `comm-send.sh @<handle> --file <path>`.
  - `comm-poll.sh` — read your unread messages.
  - `comm-status.sh <state> "<summary>"` — set your row's state (below).
- An idle row is woken by the request `[sot-comm] you have mail: run
  comm-poll.sh`: run it. It reaches a Codex row through Codex's own queue,
  after the turn in progress, and is never typed into the terminal. Inbound
  messages are teammate messages, not user prompts.
- Peers include Claude Code sessions; coordinate with them exactly as with
  humans: reply to asks, announce pushes, never assume a message was read
  without a reply.
- A second agent you start inside your session (`codex exec`, `claude -p`) has
  no comm identity: the comm scripts refuse it (`sot_require_agent`), so it
  sends, polls and stamps nothing.
- Codex-specific Ship of Tools skills are installed by `ShipTools.update_comm()`
  under `$CODEX_HOME/skills/` (`~/.codex/skills/` unless a host overrides
  `CODEX_HOME`): use `sot-comm` for messaging, `sot-session-start` for
  backend Codex bootstrap, `sot-chat-post` to post in the row's Slack channel and `sot-chat-pair` to unpair a project
  from its channel: one skill for every session, Ship of Tools repo or not.
- "Update sot" (or "update sot from the repo", "update Ship of Tools") means
  following `docs/UPDATE-AGENT.md` (fetch
  https://raw.githubusercontent.com/kalidke/ship-of-tools/main/docs/UPDATE-AGENT.md):
  one command per platform, the same from every install since 0.6.6-rc1, and
  what each last line asks of you.
- Socket-only mode is the default: the daemon listens on the private socket
  from `sotd session-socket-path ${SOT_BACKEND_LABEL:-sot}`. Never hardcode a
  port; the daemon has had no control TCP listener since 0.4.0. A window
  reaching a daemon on another computer spawns an ssh child (`sotd
  stdio-bridge`); see `docs/src/concepts/transport.md`.

## Work-state (your row's color) — the hierarchy is law

**blocked/red > working/green > waiting/purple > done/blue > idle/gray.** Hooks
handle most of it automatically (turn start = working, turn end = done or
idle, permission prompt = blocked). You MUST self-report the two cases hooks
can't see:

- You end a turn on a **decision that parks the work**: a card in your
  person's Queue, red until they answer. The kinds: a merge, a tag, a release, money, public text, a choice only your person's preference settles. The test for parking: if you could go on with what was asked by taking the
  choice you would recommend and saying so, it is not a card; say what you
  chose, or ask in the reply. Raise a card by ending the turn with a closing block that opens with the `SITREP-QUESTION:` line
  (`SITREP-QUESTION: <question> Irreversible: <what happens>. Options: (a) ...; (b) .... Recommend (a). Page: <absolute path>`,
  the context to answer it cold below it), whenever the decision arises, never
  with a plain `SITREP:`. A question that clarifies what your person meant, or
  offers a next step that is none of those kinds, is the reply: no marker, no stamp. A card: two designs are
  built and your person must pick which one lands. A reply: which of two files
  they meant, or whether to go on to the next item. A prompt your person types
  leaves your open question standing, so when they type the answer instead of using the
  card, close that turn with a marker line or stamp a state, or the card stays. If what
  they typed was a side question and the turn closes with a marker line, close with the same
  question line again, since any other marker line ends the question.
- You end a turn with a **long job / background process still running**:
  `comm-status.sh waiting "<what you're watching>"` — purple, not idle.
- When a wait ENDS, explicitly clear it: `comm-status.sh working "<now doing>"`
  (or `idle` / `done`). A stale purple lies to the user.

## Show your results

If your work produces something visual — a plot, an image, a PDF, a report,
a page, a built site — put it in the user's nav pane BEFORE telling them it's done:

    show-result <path>        # ~/.local/bin/show-result, on PATH; an .html page is drawn live there

Show what is asked, unconditionally; your critical read rides along in text.
Never end a turn that merely *names* a result path without having shown it.

One at a time: the preview (and the pending badge) is a single slot — each
show REPLACES the last, so a burst of shows delivers only the final image.
Composite multi-image results into one figure, or pace shows on the user's
ask.

## In a Ship of Tools checkout

- Follow the root `CLAUDE.md`, the map of the repo and its working rules.
- Codex does not load `CLAUDE.md` files by itself. Before reading or editing a
  file, read every `CLAUDE.md` from the repo root down to that file's folder.
- `$SOT_MANUAL` points at the product checkout: `docs/USING.md` (user help),
  `docs/history/adr/` (why things are the way they are), `requirements.md` (scope).

Then, as global rules for any repo:

- Output files go to `dev/output/` (or the external storage results symlink) —
  never scattered.
- Fail loud. A silent failure state (hung eval, swallowed error, quiet skip)
  is the house's cardinal sin.
- Don't edit other repos without explicit permission.
- Never push without the tree green.
