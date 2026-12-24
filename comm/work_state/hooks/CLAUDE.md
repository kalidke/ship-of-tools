Part of rows: see ../../../rust/backend/src/rows/CLAUDE.md (work-state); the Stop hook's mail gate and comm-subagent-guard.sh are messaging's (../../CLAUDE.md).

The Windows row cache takes its work-state scripts from `comm/adapters/codex/hooks.json` and
adds conversation binding at session start and prompt submission, context recovery at session start
and the standing selection on prompt submission.
Each command runs through Windows PowerShell 5.1 and the absolute Git Bash in the row.
[Messaging](../../../rust/backend/src/comm/CLAUDE.md) owns the identity check and its warning.
A refused session writes no work state. The shared hooks remove native jq's
line-ending CR from identifiers and registry fields. The bootstrap starts with `[sot-comm] ` so
`comm-status-working.sh` treats it as a machine prompt. The held Stop keeps the owner and floor.
Polling moves the cursor, then the next Stop releases the row. Messaging queues the idle wake separately.

On a Claude row's leg `comm-status-working.sh` also writes the event's conversation id to the row's binding file, before
the work-state event and whatever becomes of it (agents' contract, guarantee 7).

`comm-status-idle.sh` checks unread mail before markers. A Codex Stop whose stop-mark write identifies a provably older
root turn exits before either check.

A turn a person typed (the row's `floor` is `user`, after the origin correction below) whose last reply has visible text
is sent back for nothing but mail (the maintainer, 2026-12-15, after a survey of one session's morning found the check
had sent it back four times in 39 minutes of a discussion, each time toward a closing report or a decision card where a
plain reply was what the conversation needed). The unread-mail block and an inbox lock fault's once-block run first and
are unchanged. Everything the hook can send back after them is skipped on such a turn: the long-turn nudge, the
parked-row nudge, the turn auditor's findings (the result-not-shown reminder among them), the `?` reminder and, on a
turn that closed with a marker line, the question-shape, decision-page and wait nudges and the artifact audit. A marker
line still stamps its row from its line, and where the stamp would be refused for a page owed or for a wait that
addresses the person the hook stamps it as written, as a stop-hook continuation does (`COMM_STATUS_PAGE_NUDGED=1`); an
incomplete question stamps as the stamp command takes it. Then the turn is floored as before. The visible reply is the
Stop payload's `last_assistant_message` whenever the payload carries it as a string (an empty or whitespace-only one is no
reply, whatever the turn's earlier records held), and otherwise the last assistant text of the turn's slice. A
machine-started turn, and a typed turn that ended with no visible reply, keep every nudge below. The cost: a long piece
of work a person started can end without a closing report, its reply still there. Pinned by the
`a_typed_turn_*` and `the_visible_reply_*` cases of `comm/tests/status_floor/markers.sh`; every other nudge case runs
on a machine turn or on a typed turn with an empty reply (`STOP_LAM=`).

A blocked closing marker carries this convention on one
line, followed by the context needed to answer cold:

    SITREP-QUESTION: <question> Irreversible: <what happens>. Options: (a) ...; (b) .... Recommend (a). Page: <absolute path>

`Irreversible:` is optional (an older line's `Pane only:` passes the check and stamps as before); `Options:` with at least two `(letter)` choices before a
`Recommend` with a letter is required. Read rows' grammar (`work_state/question.rs`): remove the first `Page:` value,
split at the first `Options:`, then end options at the first valid `Recommend[ed][:] [(]letter[)]`. An incomplete
question blocks once before stamping or flooring, keeping any earlier blocked declaration. A stop-hook continuation
never gets that shape nudge and stamps as usual. A question that owes a decision page (rows' `question::page_owed`:
an `Irreversible:` or `Pane only:` clause with no `Page:`; whether any other question needs one is taught, not
checked) is refused by the stamp; on a turn's first stop the hook turns that refusal into one nudge to make the page and keeps the row, and a
continuation stamps the line as written (`COMM_STATUS_PAGE_NUDGED=1`, which `comm-status.sh` passes as
`--page-nudged`). A closing `SITREP-WAITING:` line that addresses the person (rows' `question::addresses_person`)
is refused by the stamp the same way, and on a turn's first stop becomes one nudge that relays the phrase the refusal quotes (the one that
addressed the person; the nudge's own words never say to stamp blocked) and says how to close again, each way with a marker: `SITREP-WAITING:` for a job or a session,
`SITREP-QUESTION:` for a decision that parks work, `SITREP:` for anything else. A continuation with no marker stamps the
refused line as written (unchanged). Any error while checking passes the stop. A parked blocked turn
without a marker is owed a closing block that opens with this same whole line, the context to answer it cold below it. Language rules stay in the sitrep skill.

A card comes from that line, from a `blocked` stamp the session runs itself, or from Claude Code's question dialog (which
stamps the same fact for any question it carries), for a decision that parks the work; no hook infers one from a `?`. A turn
a person started in the pane that ended with no visible reply and stayed under the effort line (`EFFORT_TOOLS`, `EFFORT_SECS`) gets neither the `?`
reminder nor the auditor's question check: the hook sets `SOT_AUDITOR_SKIP=question` over the selection the caller made with
`SOT_AUDITOR_CHECKS`, which passes through on an unmarked turn. `SOT_AUDITOR_SKIP` is the hook's own, set or cleared on every
call and never a caller's; a closing-marker turn runs the artifact check alone, as before. The auditor sends its judge only
the enabled kinds and drops a finding of any other kind, or whose kind or message is not a string, keeping the rest. The
hook trusts the recorded origin, so a wake of a shape the origin check does not list reads as a person's. The recorded
origin is the row's `floor`, which names who started the running turn: the prompt hook's machine prompt leaves a person's
floor, since Claude Code is inferred (from one probe, not confirmed) to run it for a notification queued into a person's
running turn, and the hook's own origin correction (the transcript's last prompt record read as a machine's, sent as
`COMM_STATUS_MACHINE_TURN=1` with a machine `prompt`) takes a stale `user` floor back, as the join's does for the turn
that joins. The correction runs as soon as the hook has read the turn's origin, after the mail and inbox-lock-fault
blocks and before every exit that follows, so a marker turn and a continuation end gray; a Stop the
mail block holds corrects nothing, a "Stop hook feedback:" record the hook did not record is corrected only at the
parked-row check, and a Codex Stop is never corrected (its prompt record is not read; a Codex Interrupt drops the
floor), rows' work-state having the rule and its limit. A turn whose
length cannot be measured (no transcript path, a tail shorter than the limit with no prompt record, a tail with no Claude
records, a Codex rollout whose start is outside a full tail, an unreadable duration with under eight tool calls) reads as
under the line; a full tail with no prompt record is measured as lower bounds, so the tool count can still trip the effort
nudge. In any other turn the reminder or the finding says only what makes a card, never to stamp blocked, and names the
closing question line (the reminder, in the hook's own words: a closing block that opens with a `SITREP-QUESTION:` line
for a decision that parks work, otherwise an empty reply; the turn-end check relays the judge's finding whole and says to
do what it says or end with an empty reply, and the judge is told to word a question finding as the closing block that
opens with that line, which `comm/tests/status_floor/audit_and_races.sh` pins in the words the judge is sent). The effort nudge sends a
decision that parks work to the question line, not to `SITREP:`, and carries the whole line, so its `Irreversible:` and
`Page:` clauses are in front of the session; the rule that a merge, a tag or a release owes them, and the context below
the line, are in the session's work-state rules, not in the nudge.

Every `reason` the hook sends is one short line, at most 320 characters with a measure or a finding in it (Claude Code
shows each Stop hook's reason in the session's pane, and documents no way to continue a turn silently), so it names what
is owed and no more. The two that relay a finding the judge wrote (the turn-end check, on an unmarked turn and on a
marker turn) are as long as the finding, which the judge is asked to keep to one short sentence; the decision-page hold
names its one cause itself, and the wait hold relays only the phrase that addressed the person, from the binary's
refusal, never the refusal's own words: the rules are the session's
work-state rules (`comm/adapters/claude/sot-comm/references/work-state.md`) and the sitrep skill's. Where nothing is
owed the line ends by telling the session to end with an empty reply, so it adds no line of its own to say why no block
is owed. Only the words differ by reason; when each fires, what it checks and what it stamps are as above. The tests
check each reason's rule through the hook's own words (`comm/tests/status_floor/markers.sh`, `audit_and_races.sh`; the
effort nudge's counts in `comm/tests/test-status-floor.sh`), and one table case drives every path and pins one line, the
bound and the empty-reply ending. Tests: `comm/tests/test-status-floor.sh`.
