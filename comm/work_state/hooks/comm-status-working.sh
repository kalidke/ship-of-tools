#!/usr/bin/env bash
# comm-status-working.sh — Claude Code `UserPromptSubmit` hook: tell
# comm-status.sh a turn is starting, and WHO started it.
#
# Carried by a row's leg (and a `ccb` session) in its own `--settings`, built by the daemon's launch
# recipe (rust/backend/src/agents/layer.rs); no settings.json holds it. It fires the INSTANT a turn starts — automatic, deterministic,
# zero model cooperation. This is the event-driven work-state signal that
# replaces pane-scraping: a turn starting IS the agent beginning to work, known
# the moment it happens rather than guessed from the screen 2 seconds later.
#
# Safety rests entirely on comm-status.sh's own self-gating: in any session that
# is NOT a joined comm agent ($NAME empty, or no registry row) the `prompt`
# event is a silent no-op with rc 0. A refused Codex identity emits a warning. Always exit 0 so
# the hook can never block or delay a turn.
#
# Source of truth: comm/work_state/hooks/comm-status-working.sh in Ship of Tools,
# deployed to ~/.sot-comm/bin by ShipTools.update_comm(). Edit it there.
#
# TURN ORIGIN (ADR 0044): this hook is the ONE writer that can tell a genuine
# human prompt from a machine-initiated turn — teammate relay messages,
# task/monitor notifications, system notifications also fire
# UserPromptSubmit. It classifies by prompt shape (stdin is the hook's JSON
# envelope, {"prompt": ...}) and passes COMM_STATUS_ORIGIN=user|machine to the
# `prompt` event: comm-status.sh sets `floor` to that origin, and a `user`
# origin also clears a stale `done` (typing reads it) but leaves an open
# `question` standing: the card's answer ends it, in the daemon that types it
# (rows' `Event::Answered`), or the session's own act. A question dialog that was dismissed leaves its marker, which
# this prompt consumes (comm-status.sh): the dialog's question ends if it still stands. A machine origin clears nothing: the
# reduction (comm-status.sh) puts `floor` above `waiting`, so a purple row
# never needs a hold: a machine wake simply paints green for the turn and the
# closing Stop puts the row back where the still-set facts say it belongs. It
# also leaves a `user` floor as it is: Claude Code is inferred to run this hook
# for a notification it queues into a person's running turn (from one probe, not
# confirmed), and that is not a new turn, so the turn stays the person's (rows'
# work-state, `Event::Prompt`).
set -uo pipefail
# A headless claude launched BY comm tooling (the turn auditor's tier-2 call)
# runs these same hooks under the parent's identity: its prompt hook painted
# the parent's row working and its Stop hook floored it to done, one second
# after the parent's own marker had stamped blocked (field report, 2026-09-18).
# The launcher sets SOT_COMM_HOOKS=off; every status hook stands down on it.
[ "${SOT_COMM_HOOKS:-}" = off ] && exit 0
COMM_HOME="${SOT_COMM_HOME:-$HOME/.sot-comm}"
STATUS="$COMM_HOME/bin/comm-status.sh"
[ -x "$STATUS" ] || exit 0
if [ "${SOT_AGENT_KIND:-}" = codex ] && [ -r "$COMM_HOME/bin/codex-turn.sh" ]; then
    input=$(tr -d '\000')
    . "$COMM_HOME/bin/codex-turn.sh" <<< "$input"
    export SOT_CODEX_PROMPT="${SOT_CODEX_ROOT-${SOT_CODEX_TURN:+1}}"
    exec <<< "$input"
fi
# One read of the event (it consumes hook stdin): the prompt, then the conversation's id on a line of its own, `-` for a
# subagent's event and for one with no id.
event="$(jq -r '(.prompt // ""), ((select(.agent_id == null) | .session_id | strings) // "-")' 2>/dev/null || true)"
prompt="${event%$'\n'*}" id="${event##*$'\n'}" id="${id%$'\r'}"
# A Claude row's leg names the conversation it is in, in the row's state folder (beside the file SOT_SELECTION_FILE
# names): the daemon resumes it when the agent was killed or crashed (agents' contract, guarantee 7). A failure leaves
# the last name and says nothing.
uuid='^[0-9a-f]{8}-([0-9a-f]{4}-){3}[0-9a-f]{12}$'
if [ "${SOT_AGENT_KIND:-}" = claude ] && [ -n "${SOT_SELECTION_FILE:-}" ] && [[ "$id" =~ $uuid ]]; then
    named="${SOT_SELECTION_FILE%/*}/claude-session"
    if tmp="$(mktemp "$named.XXXXXX" 2>/dev/null)"; then
        { printf '%s\n' "$id" > "$tmp" && mv -f -- "$tmp" "$named"; } 2>/dev/null || rm -f -- "$tmp"
    fi
fi
ORIGIN=user
# Twin copy (2026-09-15): comm-status-idle.sh's turn-origin correction
# classifies a transcript prompt record with this same pattern list, kept in
# sync by hand -- both hooks stay standalone, no shared library.
case "$prompt" in
    "[SYSTEM NOTIFICATION"*|*"<task-notification>"*|"[relay] from"*|"[sot-comm] "*|\[*:*\]\ *)   # teammate messages arrive as "[handle:team] ..."
        ORIGIN=machine ;;
    # The harness's own wrappers (decided 2026-09-14): a subagent or
    # peer-session report, a cross-session message, and the Stop hook's own
    # send-back are machine wakes too -- a human typed none of them, so none
    # of them owes a closing block at turn end.
    "Another Claude session sent a message"*|*"<teammate-message"*|*"<agent-message"*|*"<cross-session-message"*|"Stop hook feedback:"*)
        ORIGIN=machine ;;
    # The launcher's bootstrap, typed by no person, answers nothing.
    "/sot-session-start"*|*"<command-name>/sot-session-start</command-name>"*)
        ORIGIN=machine ;;
esac
if [ "${SOT_AGENT_KIND:-}" = codex ]; then
    COMM_STATUS_ORIGIN="$ORIGIN" "$STATUS" prompt 2>/dev/null || true
else
    COMM_STATUS_SWEEP_DIALOGS=1 COMM_STATUS_ORIGIN="$ORIGIN" "$STATUS" prompt >/dev/null 2>&1 || true
fi
exit 0
