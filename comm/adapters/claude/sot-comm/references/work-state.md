# Work-state — mechanics, fixtures, and the turn-end auditor

Read this when the one-paragraph summary in `SKILL.md` isn't enough — e.g.
you're testing the state machinery itself, or a `waiting` row isn't clearing
the way you expect. The contract is rows' (`rust/backend/src/rows/CLAUDE.md`,
work-state); this page is how a session meets it.

## What makes a card, and the user first

This page, the line the daemon prints at every session start and the root
`AGENTS.md` hold the rule's full text; every other place says it in a sentence
and points here.

`blocked` (red, a card in your person's Queue) is for a decision that parks the
work. The kinds: a merge, a tag, a release, money, public text, a choice only your person's preference settles. The
test for parking: if you could go on with what was asked by taking the choice
you would recommend and saying so, it is not a card; say what you chose, or ask
in the reply. Raise a card by ending the turn with a closing block that opens with the question line (`SITREP-QUESTION:` with
the full question convention below on its marker line, the context to answer
it cold and the running jobs below it), whenever the decision arises, never with a
plain `SITREP:` (a done, which makes no card). A question that clarifies what
your person meant, or offers a next step that is none of those kinds, is the reply: no marker, no stamp. A
card: two designs are built and your person must pick which one lands. A reply:
which of two files they meant, or whether to go on to the next item. A prompt
your person types leaves your open question standing, so when they type the answer instead of using the
card, close that turn with a marker line or stamp a state, or the card stays. If what
they typed was a side question and the turn closes with a marker line, close with the same
question line again, since any other marker line ends the question.

A card also comes from a `blocked` stamp you run yourself, and from a question
dialog Claude Code opens, which stamps the same fact for any question it
carries (never over a card that stands: the dialog then leaves it as it is and its
answer ends nothing): ask a clarification in the reply, not through the dialog. No hook
infers a card from a question mark. `waiting` is for a job or a peer you await
when no decision is owed; a purple row that is really waiting on the owner is a
question they never see (decided 2026-09-19).

## The facts, and the reduction that colours them (ADR 0044 amendment, 2026-09-19)

A row is a small SET OF FACTS, not one state you set directly:

| field | value | set by | cleared by |
|---|---|---|---|
| `floor` | `user` \| `machine` | the `prompt` event, to the origin; the `join` event, `machine`, when the join runs inside a turn whose `prompt` came before the row | the `stop` event |
| `question` | the question text | `blocked "<q>"` | the answer to the question, by one of two doors, each ending only the question it answered: the daemon, when it has typed the person's answer through the card or its decision page, and `answered`, when a question dialog was answered (or, if it was dismissed, at the next prompt your person types); `waiting`; explicit `working`/`idle`/`done`. A `prompt` event, a person's or a machine's, leaves it |
| `waiting` | the wait summary | `waiting "<s>"` | explicit `working`/`idle`/`done` |
| `done` | `true` | explicit `done`; `stop` (when `floor` was `user` and nothing else is pending) | a `prompt` event with origin `user`; explicit `working`/`idle`/`blocked`/`waiting`; viewing the row |
| `dialog` | the dialog's text | `dialog "<t>"`: a Codex row's `PermissionRequest` hook; for a Claude row, the daemon, from the row's screen, in its own process | `resumed`; `prompt` and `stop` |
| `note` | the declaration's own line | `working`/`idle`/`done` with a summary | `working`/`idle`/`done` with `""`; `blocked` or `waiting` with text |

A row's question survives its next session: the leg's bootstrap prompt answers nothing, the same row's join keeps the
question, and the session start prints it on an `OPEN QUESTION` line, saying it is already stamped and not to be
stamped again at that start. A prompt your person types leaves the question standing, and a Stop with no
marker leaves it standing too: the row shows working while the turn runs and red again when it ends. Only the card's
answer, the answer to a question dialog (for its own question), or your own marker line or stamp, ends it (the rule above says what to do when your person types the answer
instead). Stamp working, idle or done only once it is answered or moot.

Every write (event or declaration) re-reduces `state` and `summary` from
whatever facts remain, in ONE place, rows' `sotd work-state` (`work_state::reduce`),
which `comm-status.sh` runs:

```
dialog set                     -> blocked   summary = dialog
question set and floor absent  -> blocked   summary = question
floor present                  -> working   summary = note
waiting set                    -> waiting   summary = waiting
done set                       -> done      summary = note
otherwise                      -> idle      summary = note
```

Green (`floor`) and red (`question`) both outrank purple (`waiting`)
*structurally* — a running or answering turn is never held behind a wait —
so "the user comes first" and "a resumed turn is green with jobs in flight"
need no special-case hold logic. `waiting` is cleared only by an explicit
report, never by a timer: a forgotten purple is the session's own word to
retract, the same "no aging" rule blue already follows.

`blocked "<q>"` KEEPS an existing `waiting`: both facts can be true, and
red simply outranks purple in the display until the question is answered,
at which point the wait (if still real) shows again. `waiting "<s>"`
CLEARS `question`: a wait is the session's word that nothing needs the user.
`working`/`idle`/`done` all clear both.

A question or a wait always carries readable text. `blocked` or `waiting`
with no text (no argument, or `""`) keeps the fact's own text when the row
has one; when it has none the stamp is refused: rc 2, stderr
`comm-status.sh: <verb> needs its text -- stamp discarded`, nothing written.
A script that stamped a bare `blocked` or `waiting` now shows that error.

For a blocked question, declare the parts on the same line:

```text
blocked "<question> Irreversible: <what happens>. Options: (a) ...; (b) .... Recommend (a). Page: <absolute path>"
```

`Options:` with at least two `(letter)` choices and `Recommend` with a letter are required. Use `Irreversible:` for
a merge, a tag, a General registration or anything else that cannot be undone, saying what it does; the card requires
acknowledgment of it before its answer buttons work, and the click types the answer into the pane. An older line's
`Pane only:` is still read, and gated as `Irreversible:` is. A question carries a decision page (`Page:`, made with
`/decision-page`) by default: skip it only when the question and a sentence or two of background are everything the
person needs to decide. An `Irreversible:` question always carries one: `blocked` refuses one without a page (rc 2,
naming why), and the Stop hook asks for the page once before it stamps the line as written (not on a turn your person
typed that ends with a reply they can read: it stamps as written at once, below).

Only a question's `Page:` reaches the page channel (the maintainer, 2026-12-01: the Queue is for decisions). A `Page:`
on any other line (a `SITREP:` or `SITREP-WAITING:` marker, or a `waiting`, `done`, `idle` or `working` stamp's text)
offers nothing, and pages' `summary` is that line without the clause. A result or a report goes into the repo's project
log (or, with none, its path is named in the closing words), never to the Queue and never into a browser tab unless the
person asks.

The page channel reads the question, answer keys and texts, recommendation and page separately. Without options a
queue can show a reply box; without a page it has no context button. `Page:` takes one non-space path, with a trailing
period ignored. The daemon opens it only if the absolute path resolves under the row's own project folder; a page
outside your folder, including a link out, is refused. Pages list sessions of the daemon serving them. Sessions
outside rows have no go-to or context action; an action naming a different daemon's session refuses with its name.

A decision page must use relative paths for assets and navigation, for example `assets/app.js` or `next.html`.
Root-relative paths such as `/assets/app.js` are unsupported by decision grants: they escape the page's nonce and
normally return 404, which can leave the page blank or its controls unavailable. Keep the assets under the row's
project folder too.

`AskUserQuestion` (Claude) is the session yielding to the owner while the
harness pauses: its PreToolUse hook sends `blocked` then `stop` — a real turn
end, not a hold. The answer arrives as that tool's PostToolUse, which sends
`prompt` with origin `user` (a typed prompt leaves a standing question alone) and
then `answered` with the dialog's question, kept in a marker the PreToolUse hook
dropped after its stamp: that ends the dialog's own question and no other, and none while a card stands. A
dialog that was dismissed leaves its marker, which the next prompt your person
types consumes the same way.

A permission dialog is the `dialog` fact, which reads red over the running turn
and touches no other fact. On a Codex row its `PermissionRequest` hook sends
`dialog "codex permission request: <tool>"` and no `stop`; the heartbeat finds
`state/dialog-<key>.marker` at the call's PostToolUse and sends `resumed`, and
the turn's `stop` and every `prompt` clear it too. On a Claude row the daemon
reads the screen every 5 seconds, on every OS, and writes `dialog "claude dialog:
<question>"` and `resumed` itself, in its own process; no hook sends it. It reads
every Ready Claude row but one red by its question, a row at rest included, so a
background agent's dialog after the lead's Stop reads red too, and so does a
select menu a person opens (/model, /resume) until it closes.

### Viewing clears the `done` fact and the badge, never `question` or `waiting`

`done` is *unread*, and there are two ways to read a session: type into it,
or look at it. Only the first cleared it, so rows the user read and moved
on from stayed blue forever.

**Switching the frontend's view to a workspace clears that row's `done`.**
The frontend already tells the daemon "my view is now this workspace"
(`workspace.activate`); the switches a **person** performs — Sessions-Enter,
Shift+Left/Right cycling — now carry `read: true` on that same signal. The
daemon removes the `done` fact and, ONLY when `state` was `"done"` (the fact
was the display), flips `state` to `"idle"` too — a `done` fact sitting
under a running `floor` or a `waiting` is still unviewed, and removing it
leaves the reduction consistent because nothing below blue exists. The
summary survives (the row reads `idle · last: …`), and `status_at` is
untouched, so reading a parked row does not make it look recently active.

**Both blues clear the same way.** The floor's `done` and an explicit
`comm-status.sh done "<summary>"` mean the same thing — a result you have
not seen — and the registry does not record which writer set it. `question`,
`waiting` and `floor` are never touched — viewing is not answering, and it
is not finishing a job.

**A 10 s dwell (decided 2026-09-08 evening).** A switch alone does
not count: the frontend arms a mark when a person switches to a row and sends
`read: true` only if that same view is still up ten seconds later. Any other
switch drops the mark, so a blow-through while cycling never reads a row. The
daemon side is unchanged — the flag arrives on the same `activate` it always
did, just later.

**Not the user's every arrival.** An agent driving the view (`sot-fe switch`,
a cross-workspace `show-result`), a `workspace.create` auto-switch, a destroy
bounce and a reconnect re-announce all send `activate` with `read: false`.
The daemon never infers that a person looked.

*No time-based decay still stands.* Only a read clears the `done` fact.

## Closing markers — the turn-end word (2026-09-09)

A reply whose closing block opens a line with `SITREP:`, `SITREP-QUESTION:`
or `SITREP-WAITING:` declares the turn's end state (done / blocked /
waiting) and carries the report that state demands (the `sitrep` skill
holds the three shapes). The `Stop` hook stamps that state **explicitly** —
the matching declaration sets the fact — with the rest of the marker line
as the row summary (the next non-empty line when the marker stands alone).
A complete marker is followed by `stop` as normal, so the fact it just set survives, subject to the marker turn's audit
(the artifact and blind-badge checks only): a finding is held once as a "Turn-end check", and you do what the finding
says (`show-result` on a result never shown; look at a figure you badged unread and say what it shows) or, if it is
wrong, end with an empty reply. The row is already stamped from the marker, so write no second closing block.
The blocked marker carries this whole convention on one line, then the context needed to answer cold below it:

```text
SITREP-QUESTION: <question> Irreversible: <what happens>. Options: (a) ...; (b) .... Recommend (a). Page: <absolute path>
```

Unread mail is checked first. Every hold in this section and the next is for a turn a machine started or a typed turn
that ends with no reply they can read; the typed turn with a reply is below. A question marker missing `Options:` with at least two `(letter)` choices before a
`Recommend` with a letter is refused once, before stamping or flooring, preserving any earlier blocked declaration.
The check reads the same grammar as rows: remove `Page:` and its value first, split at the first `Options:`, then
end options at the first valid `Recommend[ed][:] [(]letter[)]`. An error while checking passes the stop. A stop-hook
continuation is never refused for the shape and stamps from its marker as usual.

A question that owes a decision page (an `Irreversible:` clause with no `Page:`) is held the same way, once: make the
page with `/decision-page`, then close again with the whole line and its `Page:`; the continuation stamps the line as
written. A `SITREP-WAITING:` line that addresses your person is held once too, since waiting on the person is no wait;
close again with `SITREP-WAITING:` for a job or a session, `SITREP-QUESTION:` for a decision that parks work, or a plain
`SITREP:` for anything else, and a continuation with no marker stamps the wait as written. Each of these holds is one
short line that names what to do; when nothing is owed, the line says to end with an empty reply, and you add no line of
your own about why no block is owed.

**A turn your person typed that ends with a reply they can read is sent back only for unread mail** (2026-12-15: a
discussion had been sent back four times in 39 minutes, each time toward a report or a card where a plain reply was
what the conversation needed). The Stop hook's other nudges, those above and below, are skipped on it: the long-turn
nudge, the parked-row nudge, the turn auditor's findings, the `?` reminder and, when you closed with a marker line, the
shape, decision-page and wait holds and the marker turn's audit. A marker line still stamps the row, as written: a
question that owes a page, or has no options, and a wait that addresses your person are stamped as you wrote them, so
write the line right the first time. A turn a machine started, and a typed turn whose last reply is empty, get every
nudge. The cost is that a long piece of work your person started can end without a closing report, your reply still
there: when the work closed an effort, end with the `SITREP:` block yourself.

Without a marker, a **human** turn that ends with no reply they can read, `blocked` / `done`, gets one
Stop nudge naming the shape it owes; the continuation's marker then stamps
the row. A `waiting` fact is NEVER nudged here — it is not this turn's word,
and a wait carried over from an earlier turn would otherwise nudge every
short exchange on the row; a turn that IS newly waiting still declares
`SITREP-WAITING:` and the marker sets it. A machine wake (relay, Monitor,
notification) never nudges — a peer's ack on a parked row is not a report —
and a plain answer with no explicit state floors exactly as before. If the row's state in the nudge is wrong, run
`comm-status.sh` with the right one and still close with the matching marker.

**Effort vs exchange (2026-09-10).** The parked-row nudge only ever reached a
session that had already stamped itself; the sessions that never stamp ended
every turn green and were never reminded. So a **human** turn that was an
effort — at least 8 tool calls, or 5 minutes of wall time since the prompt,
measured from the transcript — and ends green with no marker and an empty last reply gets one SOFT
nudge: close with `SITREP:` if the turn closed an effort, close with the
question line if it reached a decision that parks the work (never with
`SITREP:`, a done), end with an empty reply if it was a step in a live back-and-forth (no closing
report during an exchange; a decision of the kinds above still ends the turn with
the question line). Short turns never trip it, whatever they did.

**No language nudge on a turn that has its block.** A plain-language lint that sent a
block carrying identifiers back to be rewritten lasted one afternoon: a Stop
send-back can only append a continuation, so the rewrite landed as a second,
different report under the first. A complete marker stamps whatever the block says;
the language rules are the skill's, not the hook's. The marker line tolerates
a heading prefix and bold that closes before or after the colon.

## Testing the state machinery — never against your live row

Registering fixture states on your own handle paints real colors on the
user's session strip — a stale test row reads as a real stuck agent. Join a
**scratch handle** for fixtures, and mutate the registry ONLY through
`comm-status.sh`. A raw `jq ... > tmp && mv` skips the registry lock and can
lose writes racing against other hook writers on shared filesystems.

## The turn-end auditor

The `Stop` hook runs a tiered auditor (`comm/work_state/comm-turn-auditor.sh`):
cheap deterministic filters first, then **one** conservative `claude -p`
Haiku judgment only when a filter trips. It checks the ending turn for three
misses:

- a decision that parks the work with no card (checked only on a turn a person
  did not start, or one over the effort line, which the effort nudge ends
  first; a short turn a person started in the pane is never checked for it, so
  what such a turn asks reaches no reminder: the session's own rule is the net),
- a user-facing artifact (plot/PDF/screenshot) never surfaced via
  `show-result` (an `.html` page, which a decision page or a project-log page is, and your
  own handoff never count; a markdown
  file counts only when the closing text names it),
- a background job armed without `waiting` set.

A turn your person typed that ends with a reply they can read is not audited at all. A confirmed finding comes back as a Stop nudge ("Turn-end check: …"); you
still gate on it — do what it says when it is right, and end with an empty reply when it is wrong. The same finding won't re-fire within 30 minutes. For a background job, the act is
`comm-status.sh waiting "<what is being monitored and what completion looks like>"` and the same sentence in your reply.

Kill switch: `SOT_TURN_AUDITOR=0` (env) or `touch ~/.sot-comm/auditor.off`
(falls back to the legacy `?`-grep reminder, which a person's short turn never gets, which fires once a turn and which
says only what makes a card). `SOT_AUDITOR_CHECKS` selects checks and passes through the Stop hook on an unmarked turn; a closing-marker turn
runs the artifact check alone, over a caller's selection.

## Known limits

One red row was seen with an empty question, and the process that wrote the
empty text was never identified. The refusal above means a textless
`blocked` or `waiting` can no longer paint a row, so the fix does not depend
on finding it. If a row ever shows red with text its own session never wrote,
re-open it, unless the text is the daemon's own `claude dialog ...` (a dialog
shows on that row's screen, which is expected; one that closed between the
daemon's read and its write stays red for one more 5-second tick).

Two more limits are known. An AskUserQuestion payload with no question text, or
a stamp that is refused, leaves no marker that ends anything (the marker is
written after the stamp and holds the question's text; real payloads always
carry the text). A textless marker stamp in a stop-hook continuation still gives the model no
feedback: the row simply stays green until the session's next turn stamps it.
