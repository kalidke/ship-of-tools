#!/usr/bin/env bash
# comm-status.sh — write one fact about this session's turn into the sot-comm
# registry. Backbone of the window's row colors: the window shows each row's
# .agents[<handle>].{state, summary}, aged by status_at. The contract is rows'
# (rust/backend/src/rows/CLAUDE.md, work-state); the write itself is rows' one
# work-state write, `sotd work-state`, which this script runs (below).
#
# Usage:
#   comm-status.sh <verb> ["text"]
#
# Six verbs are EVENTS, sent by hooks and the join, never by the model:
#   prompt   a turn is starting. COMM_STATUS_ORIGIN=user|machine (default
#            machine) names who started it: sets `floor` to the origin; a
#            USER prompt also clears `done` (reading the result) and leaves
#            a standing `question` as it is (the daemon ends a question it
#            typed the answer to, `sotd`'s page reply); a machine prompt clears
#            nothing, and leaves a `user` floor as it is (a notification
#            queued into a person's running turn is no new turn: inferred
#            from one probe, not confirmed); it still ends a dialog.
#            COMM_STATUS_MACHINE_TURN=1 with a machine prompt says the turn
#            that runs is a machine's whatever the floor read: the join and
#            the Stop hook's correction of a stale `user` floor send it.
#            Row or no row, it writes the turn mark (below).
#   answered ["q"] the owner answered the question Claude Code's question dialog
#            asked (the heartbeat hook's AskUserQuestion branch sends it with
#            the question's text from the dialog's marker, which proves the
#            dialog was this row's; a person's next prompt sends it for a
#            dialog that was dismissed): clears the `question` that stands only
#            if it is "q", and with no text clears nothing. A typed prompt
#            leaves a question alone.
#   stop     a turn just ended (sent by the Stop that lets the turn end, after
#            any marker stamp below has already run; a Stop that blocks sends
#            none): sets `done` when `floor` was `user` and neither `question`
#            nor `waiting` is set, then clears `floor` and the Stop hook's
#            `stop_at` mark. Row or no row, it removes the turn mark.
#   dialog "T"  the agent shows a dialog that waits on a person (Codex's
#            PermissionRequest hook sends it; for a Claude row the daemon sets
#            it in its own process): sets `dialog` to T, which reads red;
#            no text is refused (rc 2). With SOT_WORKSPACE_ID or
#            CLAUDE_CODE_SESSION_ID set, its write also creates
#            state/dialog-<id>.marker, the cheap test the heartbeat makes on
#            every tool return.
#   resumed  the dialog is gone (the heartbeat sends it when it finds that
#            marker): clears `dialog`. `prompt`
#            and `stop` clear it too: it never outlives its turn. All three
#            remove the marker once their write has committed.
#   join     the session has just written its row (comm-join.sh sends it):
#            with a turn mark of its own session under five minutes old, sets
#            `floor` to machine as a machine `prompt` does; else writes nothing.
#
# SOT_COMM_ROW_HANDLE, the entry an older daemon used to stamp a Claude row's
# dialog through this script, is refused (rc 2): the daemon writes in its own
# process now.
#
# The turn mark, $COMM_HOME/state/turn-<the self slot's path>, holds the time
# of the session's last `prompt` (epoch seconds) and its session
# ($CLAUDE_CODE_SESSION_ID, empty under Unix Codex, codex: and the JSON turn
# pair under Windows Codex) until its `stop`. The turn that
# joins starts before its row: its `prompt` found no row (a first start) or
# set a floor that the join's new row replaced (a resume, a provisional row).
# So the join starts that turn's floor from the mark, and the turn's Stop ends
# it. A session whose hooks are off or missing sends no `prompt`, so it has no
# mark and its join starts nothing: no floor without a Stop to end it. The
# self slot keys the mark: it is the one name a session has before its handle,
# and the place its join writes that handle (the daemon pins one per row). The
# no-pane slot, shared by every shell outside a row on the box, gets no mark.
# A turn that ends through its Stop takes its mark with it. One that ends with
# no Stop (an interrupt, a failed request, a killed process) leaves it: the
# session in it keeps a join from no session (ccx before codex starts, a probe
# row) or from another session from taking it, and five minutes bounds it for
# its own; the joins it serves (the launcher's /sot-session-start, a resume,
# the bootstrap nudge) come in a turn's first minute. The floor is machine
# whatever the turn's origin: a turn that joins ends gray, as it did with no
# floor, never blue.
#
# Five verbs are DECLARATIONS — the model's own word (the Stop hook's marker
# stamp and the two yield hooks send these too, on the model's behalf):
#   working | idle     clear `question`, `waiting` and `done`
#   blocked ["q"]       sets `question` (keeps `waiting` — red outranks
#                       purple; the wait returns when the answer turn ends);
#                       no text keeps the question's own text, and with none
#                       of its own the stamp is refused (rc 2, nothing written).
#                       With $SOT_COMM_ASKQ_ID set (the AskUserQuestion hook
#                       passes its tool_use_id) it also creates, once the stamp
#                       is written, state/askq-<id>.marker holding the row's
#                       name and the question's text: the proof that the
#                       matching PostToolUse is THIS dialog's answer, and the
#                       question that answer ends; a manual `blocked` sets no
#                       variable and writes no marker. A dialog's stamp never
#                       replaces a question that stands: it is sent with no
#                       text, the standing question is kept as it is, and the
#                       marker holds no text, so the dialog's answer or
#                       dismissal ends nothing
#   waiting ["s"]       sets `waiting` and clears `question` (a wait says
#                       nothing needs the user); no text keeps the wait's own
#                       text, and with none of its own the stamp is refused,
#                       like blocked
#   done                sets `done`, clears `question` and `waiting`
#   TEXT omitted keeps the prior declaration line (`note`); pass "" to clear
#   it (working, idle and done only: blocked and waiting never clear a text).
#
# The registry row is a set of FACTS, not one state (ADR 0044 amendment,
# 2026-09-19: "the row is a set of facts reduced by display priority").
# `state` and `summary` are a REDUCTION over those facts, recomputed on every
# write by `sotd work-state` (rows' `work_state::reduce`), by priority:
#   dialog set                   -> blocked   summary = dialog
#   question set, floor absent  -> blocked   summary = question
#   floor present                -> working   summary = note
#   waiting set                  -> waiting   summary = waiting
#   done set                     -> done      summary = note
#   otherwise                    -> idle      summary = note
# `note` holds the last working/idle/done line so the summary can return to it
# once red or purple lifts; a blocked or waiting stamp WITH text deletes it.
# `dialog` is an event fact: only its setters (a Codex hook, the daemon for a
# Claude row) write it, and it touches no `question`, `waiting`, `done`, `note`
# or `floor`.
#
# READ-DECIDE-WRITE IS ONE CRITICAL SECTION (Codex review, #223): `sotd
# work-state` applies the verb, deletes legacy keys, reduces and stamps under
# the registry lock on a fresh read, so a writer that commits between another
# reader's read and write cannot be overwritten by a decision made against a
# stale row. Its exit status is this script's exit status.
#
# Self-gating: a session with no registry row (not a joined comm agent — e.g.
# a plain human session where a global hook also fires) is a silent no-op for
# an EVENT (rc 0), the turn mark aside; a DECLARATION with nowhere to land
# fails loudly — the model meant it, and a stamp run from the wrong cwd
# resolved no identity and vanished with rc 0 once (field report, 2026-09-18).
# Merges into the existing row; never clobbers host/workspace_id/repo/expertise/
# status/joined.
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=comm-lib.sh
source "$SCRIPT_DIR/comm-lib.sh"

VERB="${1:-}"
case "$VERB" in
    prompt|answered|stop|interrupt|join|dialog|resumed|working|idle|blocked|done|waiting) ;;
    "") echo "usage: comm-status.sh <prompt|answered|stop|interrupt|join|dialog|resumed|working|idle|blocked|done|waiting> [\"text\"]" >&2; exit 2 ;;
    *)  echo "comm-status.sh: invalid verb '$VERB' (want prompt|answered|stop|interrupt|join|dialog|resumed|working|idle|blocked|done|waiting)" >&2; exit 2 ;;
esac

if [ -n "${SOT_COMM_ROW_HANDLE:-}" ]; then
    echo "comm-status.sh: SOT_COMM_ROW_HANDLE is no entry any more; the daemon writes a row's dialog itself -- stamp discarded" >&2; exit 2
fi

# The gate precedes context and every write. Codex hooks relay a warning when refused.
if [ "${SOT_AGENT_KIND:-}" = codex ] && [[ "$VERB" =~ ^(prompt|dialog|interrupt|resumed|stop)$ ]]; then
    sot_codex_hook_gate || exit 0
elif ! _why="$(sot_require_agent)"; then
    case "$VERB" in prompt|answered|stop|interrupt|join|dialog|resumed) exit 0 ;; esac
    echo "comm-status.sh: $_why" >&2; exit 1
fi
if [ "$VERB" = dialog ] && [ -z "${2-}" ]; then
    echo "comm-status.sh: dialog needs its text -- stamp discarded" >&2; exit 2
fi
eval "$("$SCRIPT_DIR/comm-context.sh")"

# The turn mark (header), kept before the row check: the turn that joins has no
# row when it starts. `join` ends here or goes on as a machine `prompt`.
TURN_MARK=""
case "${SELF_FILE:-}" in
    ""|*__nopane.txt) ;;
    *) TURN_MARK="$COMM_HOME/state/turn-$(printf '%s' "$SELF_FILE" | tr -c 'A-Za-z0-9._-' '_')" ;;
esac
# Windows Codex joins inside its first prompt. Carry that prompt's JSON pair through the
# mark so an Interrupt can release even the bootstrap turn, without a second state write.
mark_owner="${CLAUDE_CODE_SESSION_ID:-}"
if [ "${SOT_AGENT_KIND:-}" = codex ] && _sot_is_windows; then
    mark_owner="codex:${SOT_CODEX_TURN:-}"
fi
case "$VERB" in
    prompt) [ -z "$TURN_MARK" ] || { mkdir -p "$COMM_HOME/state" \
                && printf '%s %s\n' "$(date +%s)" "$mark_owner" > "$TURN_MARK"; } 2>/dev/null || true ;;
    stop)   [ -z "$TURN_MARK" ] || rm -f "$TURN_MARK" 2>/dev/null || true ;;
    join)
        { read -r MARK_AT MARK_SESSION < "$TURN_MARK"; } 2>/dev/null || exit 0
        case "$MARK_AT" in ''|*[!0-9]*) exit 0 ;; esac
        [ "$(( $(date +%s) - MARK_AT ))" -le 300 ] || { rm -f "$TURN_MARK" 2>/dev/null; exit 0; }
        if [ "${SOT_AGENT_KIND:-}" = codex ] && _sot_is_windows; then
            case "$MARK_SESSION" in codex:*) export SOT_CODEX_TURN="${MARK_SESSION#codex:}" SOT_CODEX_PROMPT=1 ;; *) exit 0 ;; esac
        else
            [ "$MARK_SESSION" = "$mark_owner" ] || exit 0
            COMM_STATUS_MACHINE_TURN=1
        fi
        VERB=prompt COMM_STATUS_ORIGIN=machine ;;
esac

# Self-gate: only a joined comm agent (a session with a self row) reports.
# NAME comes from comm-context (the pane-keyed self file); empty / no row →
# no-op for an EVENT, a loud failure for a DECLARATION.
_no_row() {
    case "$VERB" in prompt|answered|stop|interrupt|dialog|resumed) exit 0 ;; esac
    echo "comm-status.sh: no registry row for '${NAME:-<no identity>}' from cwd $PWD -- stamp discarded; run it from the session's project root" >&2
    exit 1
}
# An unreadable registry is no evidence either way: every verb FAILs.
UNREADABLE="FAILED: the registry could not be read; stamp discarded"
[ -n "${NAME:-}" ] || _no_row
rc=0; ENTRY="$(sot_registry_read "$NAME")" || rc=$?
case "$rc" in 0) ;; 1) _no_row ;; *) echo "$UNREADABLE" >&2; exit 1 ;; esac
# ${2+set}: distinguish an omitted text (keep the prior note) from an
# explicit "" (clear it).
HAVE=0; [ "${2+set}" = set ] && HAVE=1
SUM="${2-}"
ORIGIN="${COMM_STATUS_ORIGIN:-machine}"
# A question dialog never replaces a standing question (the row holds one): the dialog's stamp then carries no text, which
# `blocked` reads as keep what stands, and its marker, written from the same text, ends nothing. The row's own entry,
# read just above, is the fact; the daemon's write takes the text as it finds it under its lock.
if [ "$VERB" = blocked ] && [ -n "${SOT_COMM_ASKQ_ID:-}" ] && [ -n "$(printf '%s' "$ENTRY" | jq -r '.question // empty' 2>/dev/null)" ]; then
    HAVE=1; SUM=""
fi

# The write: rows' one work-state write, `sotd work-state`. Free text reaches it
# on stdin, never as an argument (Git Bash rewrites an argument that starts with
# `/` for a native program). Its rc 2 is a question or a wait with no text, a
# question that owes a decision page and names none, or a wait whose line
# addresses the person (sotd prints why and how); COMM_STATUS_PAGE_NUDGED=1,
# which only the Stop hook sets, once it has nudged the session or on a turn a
# person typed that ends with a visible reply (which it may not nudge), lets
# that question or wait through so its closing line is never left unstamped.
SOTD="$(sot_sotd)" || { echo "comm-status.sh: no sotd found (SOTD_BIN, PATH, the install paths) -- stamp discarded" >&2; exit 1; }
set -- work-state "$VERB" --handle "$NAME" --origin "$ORIGIN" --lock-wait "$SOT_LOCK_WAIT_SECS"
[ "${COMM_STATUS_PAGE_NUDGED:-}" = 1 ] && set -- "$@" --page-nudged
{ [ "$VERB" != prompt ] || [ "${COMM_STATUS_MACHINE_TURN:-}" != 1 ]; } || set -- "$@" --machine-turn
rc=0
if [ "$HAVE" = 1 ]; then printf '%s' "$SUM" | "$SOTD" "$@" --text || rc=$?; else "$SOTD" "$@" </dev/null || rc=$?; fi
[ "$rc" != 3 ] || exit 0  # another turn owns the row; its dialog marker stays
if [ "$rc" = 2 ] && [ -z "$SUM" ]; then
    case "$VERB" in blocked|waiting) echo "comm-status.sh: $VERB needs its text -- stamp discarded" >&2 ;; esac
fi

# The AskUserQuestion answer marker, after the `blocked` that committed the dialog's question (a refused stamp leaves
# none): the row's name on its first line and the question's text after it (the id is sanitized: it becomes a filename).
# The dialog's answer, or the row's next typed prompt if the dialog was dismissed, ends that question and no other
# (`answered`, below and in comm-status-heartbeat.sh). A `blocked` with no text kept the question already standing, which
# is no dialog's: the marker then carries no text, and ends nothing.
if [ "$rc" = 0 ] && [ "$VERB" = blocked ] && [ -n "${SOT_COMM_ASKQ_ID:-}" ]; then
    mkdir -p "$COMM_HOME/state" 2>/dev/null || true
    printf '%s\n%s' "$NAME" "$SUM" > "$COMM_HOME/state/askq-$(printf '%s' "$SOT_COMM_ASKQ_ID" | tr -c 'A-Za-z0-9._-' '_').marker" 2>/dev/null || true
fi

# A person's next prompt consumes the markers its row's dismissed dialogs left (a dialog that was answered consumed its
# own in the heartbeat; no prompt is typed while one is open): each ends its own question if it still stands, read from
# the marker and never from what the person typed. Only the prompt hook asks for it (COMM_STATUS_SWEEP_DIALOGS=1): the
# heartbeat's `prompt` for one dialog's answer must leave the marker of a second dialog still open.
if [ "$rc" = 0 ] && [ "$VERB" = prompt ] && [ "$ORIGIN" = user ] && [ "${COMM_STATUS_SWEEP_DIALOGS:-}" = 1 ]; then
    for _m in "$COMM_HOME"/state/askq-*.marker; do
        [ -f "$_m" ] || continue
        [ "$(head -n 1 "$_m" 2>/dev/null)" = "$NAME" ] || continue
        _asked="$(tail -n +2 "$_m" 2>/dev/null)"
        rm -f "${_m:?}" 2>/dev/null || true
        [ -z "$_asked" ] || "$SCRIPT_DIR/comm-status.sh" answered "$_asked" >/dev/null 2>&1 || true
    done
fi

# The dialog marker follows the fact, after the write that commits it: `dialog`
# creates it, and `resumed`, `prompt` and `stop` remove it. The heartbeat only
# tests it, so a write that failed leaves the marker as the fact is. The key is
# sanitized (it becomes a filename); with no key there is no marker, and the
# `prompt` or `stop` that ends the turn clears the fact.
DIALOG_KEY="${SOT_WORKSPACE_ID:-${CLAUDE_CODE_SESSION_ID:-}}"
if [ "$rc" = 0 ] && [ -n "$DIALOG_KEY" ]; then
    DIALOG_MARKER="$COMM_HOME/state/dialog-$(printf '%s' "$DIALOG_KEY" | tr -c 'A-Za-z0-9._-' '_').marker"
    case "$VERB" in
        dialog) { mkdir -p "$COMM_HOME/state" && : > "$DIALOG_MARKER"; } 2>/dev/null || true ;;
        resumed|prompt|stop) rm -f "$DIALOG_MARKER" 2>/dev/null || true ;;
    esac
fi
exit "$rc"
