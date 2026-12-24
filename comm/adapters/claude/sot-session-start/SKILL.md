---
name: sot-session-start
description: Declare a session's sot-comm handle and check its unread mail. Run once, when a session first starts. Activates for "comm session start", "comm bootstrap".
---

# sot-session-start

Run once, when a session first starts:

```bash
~/.sot-comm/bin/comm-session-start.sh
```

It declares this session's handle to the daemon.

**Then read your handoff.** When the call prints a `HANDOFF:` line, read that
file before other work: it is this session's recovery file. A row's agent starts
a fresh conversation when its leg starts, unless one is resumed: by a reauth, by
a person, or because the agent was killed or crashed.

**When the conversation above already holds work**, the agent may have been
started again in it: check which of its background jobs, subagents and waits
still run before you go on.

**What a session is told at start.** `comm-context.sh` prints your handle. Send
with `comm-send.sh @handle 'text'` and read its one result. The start's list of
others shows only this computer's registry. On a window's computer
`comm-list.sh` also lists the hub's rows by handle, so to reach a hub session
(the admiral, a repo's row) find its handle there; never guess one from a
partial name. A session on any other computer is not listed, and a send to its
handle still reaches it through the hub. Judge reach by the send's verdict,
never by a list. When
`[sot-comm] you have mail` appears, or your end-of-turn check says so, run
`comm-poll.sh`. To wait for a reply, end your turn. Run the session-start step
once, when a session first starts — not again on every resume.

This is ADR 0049's design of record: a send's verdict is `filed -> @h` or
`FAILED -> @h: <reason>`, and nothing else. The daemon wakes an idle row by typing
`[sot-comm] you have mail: run comm-poll.sh`, and every session a row starts
runs this bootstrap first, so its handle is declared again. The call above ends with `BOOTSTRAP-ARM … WAKE: daemon`: there is
nothing to arm, own or re-arm. Mail is read with `comm-poll.sh`.

**Identity**: handles are derived, never chosen: the handle the session's
self-file already names for this project (a row's, which the daemon pins and
which keeps the handle the row was created with), otherwise fresh derivation,
`<repo>-<host>`. No argument or variable names a handle. Only a
session holds an identity: a row's own session, whose self-file the daemon
pins, or a session outside any row. Nothing started inside a session (a
subagent, `codex exec`, `claude -p`) joins: it uses no mail (on Claude Code a hook refuses a subagent's sot-comm command).
`identity=MISMATCH` and a `REFUSED` start (`identity=FAIL`) are different problems with different fixes — see
`references/reclaim-handle.md`.

**Work-state (the nav row colour) is yours to stamp** — the script prints the
rule after every outcome. `comm-status.sh waiting "<what>"` (purple) the moment
you launch a background job, subagent, Codex run or hand work to a peer; it is
sticky across turns until you stamp `working`/`idle`/`done` when the job lands.
A background job never makes you idle. `blocked` (red, a card in your person's Queue) is for a decision that parks
the work, and you raise a card by ending the turn with a closing block that opens with this whole marker line, then the context needed
to answer cold and the running jobs below it:

```text
SITREP-QUESTION: <question> Irreversible: <what happens>. Options: (a) ...; (b) .... Recommend (a). Page: <absolute path>
```

`Options:` with at least two `(letter)` choices and `Recommend` with a letter are required. Use `Irreversible:` for
a merge, a tag, a General registration or anything else that cannot be undone, saying what it does (the card requires
acknowledgment before its answer buttons work, and the click types the answer into the pane). A question carries a
decision page (`Page:`, made with `/decision-page`) by default: skip it only when the question and a sentence or two
of background are everything the person needs to decide. An `Irreversible:` question always carries one, and a stamp
of one without a page is refused. On a turn a machine started, an incomplete question gets one Stop nudge before stamping and a
stop-hook continuation passes and stamps its marker; on a turn your person typed that ends with a reply they can read, the
Stop hook sends the turn back only for unread mail and the marker line stamps as written.

What is a decision that parks the work, the test for it, the two examples and what a typed prompt does are in the
work-state line printed below at every start, and in the sot-comm skill's `references/work-state.md`. A question that
clarifies what your person meant, or offers a next step that is none of those kinds, is the reply: no marker, no stamp. `waiting` is for a job or
a peer you await when no decision is owed.

`ccb` launches this skill.
