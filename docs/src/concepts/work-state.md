# Work-state colours

With several agents running, the question is always the same: *which one needs
me?* Ship of Tools answers it with colour. Every session row in Sessions mode
and on the bottom session strip is tinted by that agent's current work state,
so you scan one list instead of tabbing through panes.

```@raw html
<DemoShot path="readme/sessions-crop.png" caption="Demo session rows tinted by work state; the bracketed [ready] means the session process is up, and the text after it is the reason sent with the state." />
```

**Codex on Windows** shows its state and reason once the session has joined.
A prompt turns the row green. A permission request turns it red and names the tool.
The tool's return restores green. Stop checks for mail before releasing the row.
If mail is waiting, the agent gets a request to read it and finish the turn.
`[Manual mail]` means mail arriving while the session is idle needs a prompt.
Windows Codex has no row skills or selection sharing.

## The five states

The colours are the four Julia brand colours plus gray — the same palette as
the helm in the logo.

```@raw html
<table>
  <thead><tr><th>Colour</th><th>State</th><th>Meaning</th><th>What to do</th></tr></thead>
  <tbody>
    <tr><td><span class="sot-state working"></span>green</td><td><strong>working</strong></td><td>a turn is running</td><td>nothing; let it work</td></tr>
    <tr><td><span class="sot-state question"></span>red</td><td><strong>blocked</strong></td><td>waiting for your answer: a <em>card</em> in your Queue, a decision that parks the agent's work (a merge, a tag, a release, money, public text, a choice only your preference settles)</td><td>answer it; typing into the session clears the red</td></tr>
    <tr><td><span class="sot-state waiting"></span>purple</td><td><strong>waiting</strong></td><td>the agent handed off to a peer or a long job and is waiting on the result</td><td>nothing yet; it resumes on its own</td></tr>
    <tr><td><span class="sot-state done"></span>blue</td><td><strong>done</strong></td><td>a turn you started has finished and you have not looked at it</td><td>read the result</td></tr>
    <tr><td><span class="sot-state idle"></span>gray</td><td><strong>idle</strong></td><td>nothing running, nothing pending</td><td>nothing</td></tr>
  </tbody>
</table>
```

One marker sits outside the five states. When an agent opens a result in your
preview pane from a session you are not viewing, that session's row turns
bright white with a leading `●` until you switch to it. The bottom strip orders
the rows on each host red, white, blue, green, purple, then gray, so what needs
you comes first.

A `working` stamp that is not refreshed for a while is dimmed as stale, so a
session that died mid-turn does not look busy forever.

## Where the colours come from

A row's state is not a single value the agent sets; it is a small set of
**facts** reduced by priority:

- hook **events** mark each turn's start and end (and who started it — you, or
  a message from another agent);
- the agent's own **declarations** — `working`, `blocked "question"`,
  `waiting "on what"`, `done`, `idle` — set or clear a question, a wait or a
  done flag. `waiting` clears an open question (it says nothing needs you), and a
  `blocked` or `waiting` with no text, and none of its own already on the row, is refused.

The display picks the highest-priority fact that holds: a dialog that waits on
you is **red**, even while its turn runs; an open question with no turn running
is **red**; otherwise a running turn is **green**; otherwise a wait is
**purple**; otherwise an unread result is **blue**; otherwise **gray**. So red
always wins, and typing into a session (which starts a turn you own) clears both
red and blue, whether or not what you typed answered the question. The agent is told, each time, to end that turn with the
same question line again when what you typed did not answer it, and nothing checks that it does. No hook makes a card from a
question in a reply: a card comes from a question the agent raises by ending its turn with options and a recommendation, on a line that
opens `SITREP-QUESTION:`, or stamps itself, for a decision that parks its work. An agent that does either for a question
that was only part of the conversation makes one anyway; if a card shows that should not, tell the agent. A Codex session's permission request raises the dialog. For a
Claude Code session, which sends no event when a dialog shows, the backend reads
the session's screen every five seconds, on every system, whether a turn runs or
not: a background agent's permission prompt after the session's turn has ended
reads red too, and so does a menu you open (`/model`, `/resume`) until it closes.

When you interrupt a Codex turn whose prompt recorded its conversation and turn ids, the row releases its
working colour and any permission dialog. A declared wait, question or unread result shows again. A late
tool return or Stop leaves the current turn alone when its turn id proves it began earlier. A root prompt missing either id clears the previous owner.
The interruption is remembered until the session's next prompt: Codex holds a request to read mail while a
conversation's last turn was interrupted, so the Sessions list shows `[mail waits]` on that session; see
[Messaging](../guide/messaging.md).

These facts live in the comm registry, next to each session's handle, which is
why another agent — and every frontend attached to the backend — sees the same
colour you do. The declarations are sent with `comm-status.sh`; see
[The comm relay](comm.md).

The per-entity *provenance* colours (who edited this function, is it accepted)
are a separate, not-yet-built layer: see
[Provenance colours (design)](../guide/color-coding.md).
