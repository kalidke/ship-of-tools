# Work-state colours

With several agents running, the question is always the same: *which one needs
me?* Ship of Tools answers it with colour. Every session row in Sessions mode
and on the bottom session strip is tinted by that agent's current work state,
so you scan one list instead of tabbing through panes.

```@raw html
<DemoShot path="readme/sessions-crop.png" caption="Demo session rows tinted by work state; the bracketed [ready] means the session process is up, and the text after it is the reason sent with the state." />
```

[Codex on Windows](../guide/codex-windows.md) shows its state and reason after the session joins.

## The five states

The colours are the four Julia brand colours plus gray — the same palette as
the helm in the logo.

```@raw html
<table>
  <thead><tr><th>Colour</th><th>State</th><th>Meaning</th><th>What to do</th></tr></thead>
  <tbody>
    <tr><td><span class="sot-state working"></span>green</td><td><strong>working</strong></td><td>a turn is running</td><td>nothing; let it work</td></tr>
    <tr><td><span class="sot-state question"></span>red</td><td><strong>blocked</strong></td><td>waiting for your answer: a <em>card</em> in your Queue, a decision that parks the agent's work (a merge, a tag, a release, money, public text, a choice only your preference settles)</td><td>answer it through the card; typing the answer into the session leaves the card standing, as the paragraph below says</td></tr>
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
always wins. Typing into a session (which starts a turn you own) clears blue and leaves a
standing question as it is: the row shows green while the turn runs and red again when it ends. A card ends when you answer it
through the card or its decision page (or, for a question the agent asked in a question dialog, in that dialog), or when the agent closes a turn with a marker line or stamps a state. If you type the
answer into the pane instead of using the card, the card stays until the agent does one of those, and the agent is told so. No hook makes a card from a
question in a reply: a card comes from a question the agent raises by ending its turn with options and a recommendation, on a line that
opens `SITREP-QUESTION:`, or stamps itself, for a decision that parks its work. An agent that does either for a question
that was only part of the conversation makes one anyway; if a card shows that should not, tell the agent. A Codex session's permission request raises the dialog. For a
Claude Code session, which sends no event when a dialog shows, the backend reads
the session's screen every five seconds, on every system, whether a turn runs or
not: a background agent's permission prompt after the session's turn has ended
reads red too, and so does a menu you open (`/model`, `/resume`) until it closes.

A question carries a decision page unless a sentence or two explain it whole: one HTML page, which [the Queue](../guide/modes.md#the-queue) shows beside
the question's answers. It opens with the question, the agent's recommendation, and for each answer what it changes for you, what it costs and what
cannot be undone. Below that come a figure of what it is about, what fails and how often, the answers side by side, and what happens after yours. For a
change inside a Julia package it shows the new and changed types and methods with the case for them, and for a merge into a repository others can read
the exact text that goes into its history. The agent makes the page with the skill `decision-page` that comes with Ship of Tools, and checks it before it asks. If you have a skill of your own at that name, in your Claude Code
or Codex skills folder or in the project, your sessions use yours for `/decision-page`, and no install changes it. Ours is then listed beside it as
`claude-layer:decision-page` in Claude Code, and in Codex always as `sot-row:decision-page`. If an agent takes ours in place of yours, tell it to use yours.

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
