Part of rows: see ../../../rust/backend/src/rows/CLAUDE.md (work-state); the Stop hook's mail gate and comm-subagent-guard.sh are messaging's (../../CLAUDE.md).

`comm-status-idle.sh` checks unread mail before markers. A Codex Stop whose stop-mark write identifies a provably older
root turn exits before either check. A blocked closing marker carries this convention on one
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
is refused by the stamp the same way, and on a turn's first stop becomes one nudge that relays the refusal (which names the
phrase that addressed the person; the binary's own words say a wait names the job or the session and never say to stamp
blocked) and says how to close again, each way with a marker line: a `SITREP-WAITING:` line that names the job or session,
the question line for a decision that parks work, or a plain `SITREP:` line with a clarifying question in the prose under
it. A continuation with no marker stamps the refused line as written (unchanged). Any error while checking passes the stop. A parked blocked turn
without a marker is owed this same whole line and then its context. Language rules stay in the sitrep skill.

A card comes from that line, from a `blocked` stamp the session runs itself, or from Claude Code's question dialog (which
stamps the same fact for any question it carries), for a decision that parks the work; no hook infers one from a `?`. A turn
a person started in the pane that stayed under the effort line (`EFFORT_TOOLS`, `EFFORT_SECS`) gets neither the `?`
reminder nor the auditor's question check: the hook sets `SOT_AUDITOR_SKIP=question` over the selection the caller made with
`SOT_AUDITOR_CHECKS`, which passes through on an unmarked turn. `SOT_AUDITOR_SKIP` is the hook's own, set or cleared on every
call and never a caller's; a closing-marker turn runs the artifact check alone, as before. The auditor sends its judge only
the enabled kinds and drops a finding of any other kind, or whose kind or message is not a string, keeping the rest. The
hook trusts the recorded origin, so a wake of a shape the origin check does not list reads as a person's. A turn whose
length cannot be measured (no transcript path, a tail shorter than the limit with no prompt record, a tail with no Claude
records, a Codex rollout whose start is outside a full tail, an unreadable duration with under eight tool calls) reads as
under the line; a full tail with no prompt record is measured as lower bounds, so the tool count can still trip the effort
nudge. In any other turn the reminder or the finding says only what makes a card, never to stamp blocked, and tells the
session to end the turn with a closing block that opens with the question line, the context below it. The effort nudge sends a decision that parks
work to the question line, not to `SITREP:`, and names the `Irreversible:` and `Page:` clauses a merge, a tag or a release
owes. Tests: `comm/tests/test-status-floor.sh`.
