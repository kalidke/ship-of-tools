---
name: sot-session-start
description: Declare a backend Codex session's sot-comm handle and check its unread mail. Use after a restart or when Codex was not started via ccx.
---

# sot-session-start

## Windows Codex rows only

On Linux and macOS, skip this section entirely. On Windows, run once
in the first turn from the project folder with Windows PowerShell.
If `SOT_GIT_BASH` is empty, report missing Git for Windows Bash and stop
without a handle. Never try bare `bash.exe` or change the identity variables.

```powershell
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-session-start.sh
```

On Windows, check the output even on exit 0. Require one `BOOTSTRAP-ARM`
line with a handle, `identity=ok` and `WAKE: daemon`. The pinned file decides
the handle. An unnamed row can receive its first derived handle here.
On `FAIL`, `MISMATCH`, a missing confirmation or any error, show the reason
in the pane and stop without claiming a handle, switching slots or polling.

On Windows, after confirmation, read any `HANDOFF:` file before other work.
Use the exact path as `$file` and run the following in Windows PowerShell.
Skip the read only if there is no handoff line. Stop on a read error.

```powershell
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Get-Content -LiteralPath $file -Raw -Encoding UTF8 -ErrorAction Stop
```

On Windows, then poll once and handle what it prints.

```powershell
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-poll.sh
```

On Windows, use `sot-comm` for work-state rules, sends and polls. Poll and
handle mail on a queued wake and when Stop reports it. After a clear,
compaction or resume the hook restores this row's identity, handoff and open
question. Do not join again. See `$SOT_MANUAL/docs/src/guide/codex-windows.md` for host limits.

## Linux and macOS

`ccx` normally runs this bootstrap before Codex starts. Run it manually only
when the session was started without `ccx`, or was resumed in an existing
pane.

The handle is derived, never chosen (decision 0031): the one this session's
self-file names (a row keeps the handle it was created with), else
`<repo>-<host>`:

```bash
~/.sot-comm/bin/comm-session-start.sh
```

When the call prints a `HANDOFF:` line, read that file before other work: it is
this session's recovery file (`ccx` puts the same line in a row's first prompt).
A row's agent starts a fresh conversation when its leg starts, unless a person
resumes one or the agent was killed or crashed. When the conversation above
already holds work, the agent was started again in it: its background jobs,
subagents and waits are gone, so check what was running before you go on.

It declares this session's handle to the daemon. `identity=FAIL` with a
`REFUSED:` line means the identity slot already names a different project —
outside a row, re-run with a private `SOT_COMM_SELF_FILE` of this session's own.

**What a session is told at start.** `comm-context.sh` prints your handle. Send
with `comm-send.sh @handle 'text'` and read its one result. When
`[sot-comm] you have mail` appears, or your end-of-turn check says so, run
`comm-poll.sh`. To wait for a reply, end your turn. Run the session-start step
once, when a session first starts — not again on every resume.

This is ADR 0049's design of record, landing in stages: a send's verdict now is
`filed -> @h` or `FAILED -> @h: <reason>`, and nothing else. The daemon wakes an idle Claude row by typing
`[sot-comm] you have mail: run comm-poll.sh`; a Codex row is never typed into:
the daemon puts the same line in Codex's own queue for the row's conversation,
once per batch of unread mail, and the end-of-turn check reads mail that comes
during a turn. Every session a row
starts runs this bootstrap first (`ccx` does it before Codex starts), so its
handle is declared again. The call above ends with `BOOTSTRAP-ARM … WAKE: daemon`:
there is nothing to arm, own or re-arm. Mail is read with `comm-poll.sh`.

Work-state (the nav row colour) is yours to stamp: `comm-status.sh waiting
"<what>"` (purple) the moment you launch a background job or hand work to a
peer — sticky until you stamp `working`/`idle`/`done` when it lands. A
background job never makes you idle. `blocked` (red, a card in your person's
Queue) is for a decision that parks the work, raised by ending the turn with a
closing block that opens with the `SITREP-QUESTION:` line (the sot-comm skill has
its form); a question that clarifies what your person meant, or offers a next
step that is none of those kinds, is the reply: no marker, no stamp. The full
rule, with the test for parking, the two examples and what a typed prompt does,
is in the instructions file a Codex session loads (`AGENTS.md`). `waiting` is for a job or a peer you await
when no decision is owed.
