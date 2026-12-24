#!/usr/bin/env bash
# test-status-floor.sh — hermetic regression suite for the work-state machine:
# comm-status.sh (the reduction) and the Claude hooks that drive it (prompt →
# floor, tool → heartbeat, Stop → floor+marker). ADR 0044 amendment
# (2026-09-19): the registry row is a SET OF FACTS (floor/question/waiting/
# done/note), reduced to one display `state` + `summary` on every write. This
# file is the executable spec of that reduction plus the lifecycle built on
# top of it (turn start/end, closing markers, the nudge, the turn auditor).
# No bats dependency. Runs against a temp $SOT_COMM_HOME with a pinned
# self-file ($SOT_COMM_SELF_FILE) — never touches the real ~/.sot-comm.
#
# Usage: comm/tests/test-status-floor.sh
# Exit: 0 if every case PASSes, 1 if any FAILs.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/lib-home-guard.sh" || exit 2   # never the live comm home
. "$(dirname "${BASH_SOURCE[0]}")/lib-wait.sh"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
HOOKS_DIR="$(cd "$SCRIPT_DIR/../work_state/hooks" && pwd)"

WORK="$(mktemp -d "${TMPDIR:-/tmp}/sot-status-test-XXXXXX")"
[ -n "$WORK" ] && [ -d "$WORK" ] || { echo "mktemp failed" >&2; exit 1; }
trap 'rm -rf "${WORK:?}"' EXIT

export SOT_COMM_HOME="$WORK/home"
guard_fresh_home "$WORK"; guard_refuse_live_home "$SOT_COMM_HOME"
SCRIPTS_DIR="$(guard_stage_bin "$WORK")" || exit 2
SCRIPT_DIR="$SCRIPTS_DIR"
export SOT_COMM_SELF_FILE="$WORK/self.txt"
export SOT_COMM_TEST_HOST="testhost"
unset SOT_COMM_NAME COMM_STATUS_ORIGIN CLAUDE_CODE_SESSION_ID
mkdir -p "$SOT_COMM_HOME"
ln -s "$SCRIPTS_DIR" "$SOT_COMM_HOME/bin"
# shellcheck source=../scripts/comm-lib.sh
source "$SCRIPTS_DIR/comm-lib.sh"
sot_comm ensure-home
NAME="floor-test"
# The self-file must name THIS checkout's repo/root (comm-context discards a
# self-file whose root doesn't match the project it runs in), so let
# comm-context derive both first, then pin the handle against them.
eval "$("$SCRIPTS_DIR/comm-context.sh" 2>/dev/null | grep -E '^(REPO|PROJECT_ROOT)=')"
# write_self FILE NAME REPO ROOT — a self file, in the three-line form messaging reads.
write_self() { printf '%s\nrepo=%s\nroot=%s\n' "$2" "$3" "$4" > "$1"; }
write_self "$SOT_COMM_SELF_FILE" "$NAME" "$REPO" "$PROJECT_ROOT" || { echo "self-file write failed" >&2; exit 1; }
[ "$("$SCRIPTS_DIR/comm-context.sh" | sed -n 's/^NAME=//p')" = "$NAME" ] || { echo "context did not resolve the pinned self-file" >&2; exit 1; }

ST="$SCRIPTS_DIR/comm-status.sh"

# comm-status-heartbeat.sh and comm-status-idle.sh's artifact-audit path
# resolve a sibling script next to THEMSELVES ($SELF_DIR/comm-context.sh,
# $SELF_DIR/comm-turn-auditor.sh) — that only lines up once hooks and
# scripts are deployed flat into one ~/.sot-comm/bin/ (update_comm), not in
# this checkout where the hooks (comm/work_state/hooks/) and the scripts are in
# separate folders.
# Flatten a symlink dir once, up front, so every helper below can use it.
FLAT_BIN_DIR="$WORK/flat-bin"; mkdir -p "$FLAT_BIN_DIR"
ln -s "$HOOKS_DIR/comm-status-heartbeat.sh" "$FLAT_BIN_DIR/comm-status-heartbeat.sh"
ln -s "$HOOKS_DIR/comm-status-idle.sh" "$FLAT_BIN_DIR/comm-status-idle.sh"
ln -s "$SCRIPTS_DIR/comm-turn-auditor.sh" "$FLAT_BIN_DIR/comm-turn-auditor.sh"
ln -s "$SCRIPTS_DIR/comm-context.sh" "$FLAT_BIN_DIR/comm-context.sh"
ln -s "$SCRIPTS_DIR"/comm-lib*.sh "$FLAT_BIN_DIR/"
ln -s "$SCRIPTS_DIR/comm-status.sh" "$FLAT_BIN_DIR/comm-status.sh"

W() { printf '%s' "$1" | bash "$HOOKS_DIR/comm-status-working.sh"; }
I() { printf '{}' | bash "$HOOKS_DIR/comm-status-idle.sh"; }
# stop_lam: the Stop payload, as the Stop-hook helpers below build it, with `last_assistant_message` set to $STOP_LAM when
# that variable is set (`STOP_LAM= IT ...` is a payload whose last message is empty). A typed turn whose reply is visible
# is sent back for nothing but mail, so the cases that test a nudge a typed turn gets run it on a machine turn
# (`W "$RELAY"`) or end the typed turn with an empty message, as this does. Without the variable the payload has no
# such key and the visible reply is the transcript's last assistant text.
stop_lam() {
    if [ "${STOP_LAM+set}" = set ]; then jq -c --arg m "$STOP_LAM" '. + {last_assistant_message:$m}'; else cat; fi
}
# B: the PreToolUse AskUserQuestion hook (sends blocked with the question, then stop). Carries
# a fixed tool_use_id so a paired HBQ call in the SAME test can consume the
# marker it drops; a bare HBQ with no preceding B for that id is exactly the
# "foreign dialog, no marker" case (see the fix-1 cases below).
# B [ID [QUESTION]]: another dialog of the row has its own id and text; an explicit empty QUESTION is a dialog with no text.
B() { jq -nc --arg i "${1:-askq-test}" --arg q "${2-A question?}" '{tool_name:"AskUserQuestion",tool_use_id:$i,tool_input:{questions:[{question:$q}]}}' | bash "$HOOKS_DIR/comm-status-blocked.sh"; }
# HB: a heartbeat tool call (PostToolUse, tool_name=Bash). HBQ: the
# AskUserQuestion ANSWER's PostToolUse. Both route through FLAT_BIN_DIR so
# the hook's own NAME resolution (SELF_DIR/comm-context.sh) succeeds. HB
# clears the 10s early-throttle tick first: each HB call in a test is its
# own tool call in its own right, not a repeat within one live turn. HBQ
# does NOT clear it — the answer branch runs before that throttle check
# (review finding 2026-09-19), so a call must prove it fires even with a
# fresh tick left over from an earlier HB/B call in the same test. HBQ's
# tool_use_id matches B's default, so the two pair up when called together;
# called alone it finds no marker and answers nothing (fix 1).
HB() {
    rm -f "${SOT_COMM_HOME:?}"/state/hb-*.tick 2>/dev/null
    printf '{"tool_name":"Bash"}' | bash "$FLAT_BIN_DIR/comm-status-heartbeat.sh"
}
HBQ() {
    jq -nc --arg i "${1:-askq-test}" '{tool_name:"AskUserQuestion",tool_use_id:$i}' | bash "$FLAT_BIN_DIR/comm-status-heartbeat.sh"
}
# IT TEXT [stop_hook_active]: Stop with a transcript whose last assistant message is TEXT.
# ITL TEXT PAYLOAD_MSG — the transcript holds only an earlier text record; the
# closing reply exists solely as the Stop payload's last_assistant_message
# (the hook fired before the transcript flush).
ITL() {
    local tr="$WORK/transcript.jsonl"
    { jq -nc '{type:"user",message:{content:"go"}}'
      jq -nc --arg t "$1" '{type:"assistant",message:{content:[{type:"text",text:$t}]}}'; } > "$tr"
    jq -nc --arg p "$tr" --arg m "$2" '{transcript_path:$p, stop_hook_active:false, last_assistant_message:$m}' | bash "$HOOKS_DIR/comm-status-idle.sh"
}
IT() {
    local tr="$WORK/transcript.jsonl"
    { jq -nc '{type:"user",message:{content:"go"}}'
      jq -nc --arg t "$1" '{type:"assistant",message:{content:[{type:"text",text:$t}]}}'; } > "$tr"
    jq -nc --arg p "$tr" --argjson a "${2:-false}" '{transcript_path:$p, stop_hook_active:$a}' | stop_lam | bash "$HOOKS_DIR/comm-status-idle.sh"
}
# ITP PROMPT TEXT [stop_hook_active]: like IT, but the transcript's OWN prompt
# record carries PROMPT instead of the literal "go" -- simulates a turn whose
# UserPromptSubmit hook never fired (a harness-injected wake that skipped the
# hook), so the registry's floor is whatever an EARLIER genuine prompt left
# it while the actual prompt record here is machine-shaped.
ITP() {
    local tr="$WORK/transcript.jsonl"
    { jq -nc --arg p "$1" '{type:"user",message:{content:$p}}'
      jq -nc --arg t "$2" '{type:"assistant",message:{content:[{type:"text",text:$t}]}}'; } > "$tr"
    jq -nc --arg p "$tr" --argjson a "${3:-false}" '{transcript_path:$p, stop_hook_active:$a}' | stop_lam | bash "$HOOKS_DIR/comm-status-idle.sh"
}
# IT2 TEXT1 TEXT2 [stop_hook_active]: like IT, but the closing reply is split
# across TWO separate assistant transcript records (TEXT1 then TEXT2), as a
# streaming harness can do for one logical turn.
IT2() {
    local tr="$WORK/transcript.jsonl"
    { jq -nc '{type:"user",message:{content:"go"}}'
      jq -nc --arg t "$1" '{type:"assistant",message:{content:[{type:"text",text:$t}]}}'
      jq -nc --arg t "$2" '{type:"assistant",message:{content:[{type:"text",text:$t}]}}'; } > "$tr"
    jq -nc --arg p "$tr" --argjson a "${3:-false}" '{transcript_path:$p, stop_hook_active:$a}' | stop_lam | bash "$HOOKS_DIR/comm-status-idle.sh"
}
# ITX TOOLS SECS TEXT [stop_hook_active]: Stop with a transcript whose turn ran TOOLS
# tool calls over SECS wall seconds after the human prompt, ending in TEXT.
ITX() {
    local tr="$WORK/transcript.jsonl" n="$1" secs="$2" i
    { jq -nc '{type:"user",timestamp:"2026-09-10T12:00:00.000Z",message:{content:"go"}}'
      for ((i=0; i<n; i++)); do
        jq -nc --arg i "$i" '{type:"assistant",timestamp:"2026-09-10T12:00:01.000Z",message:{content:[{type:"tool_use",id:("t"+$i),name:"Bash",input:{command:"ls"}}]}}'
        jq -nc --arg i "$i" '{type:"user",message:{content:[{type:"tool_result",tool_use_id:("t"+$i),content:"ok"}]}}'
      done
      jq -nc --arg t "$3" --argjson s "$secs" '{type:"assistant",timestamp:(("2026-09-10T12:00:00Z"|fromdateiso8601)+$s|todate),message:{content:[{type:"text",text:$t}]}}'; } > "$tr"
    jq -nc --arg p "$tr" --argjson a "${4:-false}" '{transcript_path:$p, stop_hook_active:$a}' | stop_lam | bash "$HOOKS_DIR/comm-status-idle.sh"
}
GENUINE='{"prompt":"please do the thing"}'
RELAY='{"prompt":"[relay] from peer: ack"}'
TEAMMATE='{"prompt":"Another Claude session sent a message:\\n<teammate-message teammate_id=x>done</teammate-message>"}'
STOPBACK='{"prompt":"Stop hook feedback:\\nYour row ends this turn as waiting"}'
PORT_QUESTION='which port? Options: (a) 8080; (b) 8081. Recommend (a).'

# seed STATE [turn_origin] — a legacy-shaped row (no facts): the pre-amendment
# field names, for the deletion/migration cases. Every OTHER case starts from
# `seed idle`, a facts-free row.
seed() {
    jq -n --arg n "$NAME" --arg st "$1" --arg o "${2-}" \
        '{agents:{($n):({state:$st, summary:"prior", status_at:"2026-09-08T00:00:00Z", repo:"x"} + (if $o != "" then {turn_origin:$o} else {} end))}}' \
        > "$REGISTRY"
}
# seed_facts JSON — a fresh row with the given facts merged in RAW (no
# reduction applied): the reduction cases below run a verb afterward
# specifically to trigger it.
seed_facts() {
    jq -n --arg n "$NAME" --argjson f "$1" \
        '{agents:{($n): ({summary:"prior", status_at:"2026-09-08T00:00:00Z", repo:"x"} + $f)}}' \
        > "$REGISTRY"
}
row() { jq -r --arg n "$NAME" '.agents[$n] | (.state // "") + "/" + (.floor // "-") + "/" + (if .question then "q" else "-" end) + "/" + (if .waiting then "w" else "-" end) + "/" + (if .done then "d" else "-" end)' "$REGISTRY"; }
summ() { jq -r --arg n "$NAME" '.agents[$n].summary // ""' "$REGISTRY"; }
status_at() { jq -r --arg n "$NAME" '.agents[$n].status_at // ""' "$REGISTRY"; }
expect() {  # WANT LABEL — WANT is state/floor/q/w/d ('-' for an absent flag)
    local got; got="$(row)"
    if [ "$got" = "$1" ]; then return 0; fi
    echo "    $2: want '$1', got '$got'"; return 1
}
# floor_now: reach a floored terminal state on a row that may currently be
# parked (question/done set) from a HUMAN turn — a single marker-less Stop
# there is a NUDGE, not a floor (a human turn owes its closing block), so
# this runs the Stop hook twice: the nudge, then a loop-guarded continuation
# (stop_hook_active=true), which floors unconditionally without re-nudging —
# exactly the two calls a real turn produces (nudge, then the model's reply).
floor_now() { IT 'ok.' >/dev/null; IT 'ok.' true >/dev/null; }

PASS=0; FAIL=0
check() {
    local desc="$1"; shift
    if "$@"; then PASS=$((PASS+1)); echo "PASS $desc"; else FAIL=$((FAIL+1)); echo "FAIL $desc"; fi
}

. "$(dirname "${BASH_SOURCE[0]}")/status_floor/reduction.sh"
. "$(dirname "${BASH_SOURCE[0]}")/status_floor/markers.sh"
. "$(dirname "${BASH_SOURCE[0]}")/status_floor/audit_and_races.sh"

check "reduction: a question with no floor is blocked, summary is the question" case_reduction_question_no_floor_is_blocked
check "reduction: a floor outranks question/waiting/done, summary is the note" case_reduction_floor_outranks_question_waiting_done
check "reduction: waiting outranks done, summary is the wait" case_reduction_waiting_outranks_done
check "reduction: done alone, summary is the note" case_reduction_done_alone
check "reduction: no facts is idle, summary is the note" case_reduction_nothing_is_idle
check "dialog: it is red over a running turn" case_a_dialog_is_red_over_a_running_turn
check "dialog: a tool return ends it" case_a_tool_return_ends_the_dialog
check "dialog: every turn boundary ends it" case_every_turn_boundary_ends_the_dialog
check "dialog: it leaves a declared question alone" case_the_dialog_leaves_a_declared_question_alone
check "dialog: a denied or interrupted dialog never comes back" case_a_denied_or_interrupted_dialog_never_comes_back
check "dialog: a failed write leaves the marker as the fact is" case_a_failed_write_leaves_the_marker_as_the_fact_is
check "dialog: the old daemon entry is refused, nothing written" case_the_old_daemon_entry_is_refused
check "dialog: a Codex permission is red until the tool returns" case_codex_permission_is_red_until_the_tool_returns
check "a genuine user turn ends blue" case_user_turn_ends_blue
check "a machine-started turn ends gray" case_machine_turn_ends_gray
check "a harness teammate report is a machine turn" case_teammate_report_is_a_machine_turn
check "a Stop hook send-back is a machine turn" case_stop_hook_sendback_is_a_machine_turn
check "blue survives a machine wake, gray at the next stop" case_blue_survives_machine_wake
check "blue is cleared by the next genuine prompt" case_blue_cleared_by_next_user_prompt
check "a machine prompt queued into a person's turn leaves it the person's; with no floor it starts a machine's" case_a_machine_prompt_in_a_persons_turn_leaves_it_the_persons
check "a stale person's floor is taken back by the Stop hook's correction, for the typed mail line and a task notification" case_a_stale_persons_floor_is_corrected_by_the_stop_hook
check "a question mid-turn is green, red once the turn stops" case_question_during_running_turn_is_green
check "a machine wake on red goes green; a plain answer returns red" case_machine_wake_on_red_goes_green_returns_at_stop
check "declared text supersedes an old note (blocked and waiting)" case_declared_text_supersedes_an_old_note
check "a declaration without text keeps the fact's own text (blocked and waiting)" case_a_blank_declaration_keeps_its_own_text
check "waiting clears an open question silently" case_waiting_clears_an_open_question
check "waiting with no pending question prints nothing" case_waiting_without_a_question_is_silent
check "a bare blocked or waiting over newline-only text is refused" case_newline_only_text_is_refused
check "waiting is silent and refusable under a CRLF jq" case_waiting_under_a_crlf_jq
check "a blocked or waiting with no text is refused, nothing written" case_textless_blocked_or_waiting_is_refused
check "the AskUserQuestion hook carries the question text" case_askq_hook_carries_the_question
check "a SITREP-QUESTION: with no text leaves a running floor and no question" case_marker_question_without_text_leaves_the_floor
check "a stamp failure other than the refusal still floors the turn" case_non_refusal_stamp_failure_still_floors
check "a refused stamp leaves no temp file" case_refused_stamp_leaves_no_temp_file
check "a typed prompt leaves a standing question, through a plain reply and two prompts" case_a_typed_prompt_leaves_a_standing_question
check "after a typed prompt a stamp, a SITREP: or a new question line ends or replaces the question" case_a_typed_prompt_then_the_sessions_own_act_ends_the_question
check "a question outranks a wait, and stands through a typed prompt with the wait behind it" case_red_over_purple
check "a wait survives a user turn and a machine turn" case_purple_survives_user_and_machine_turns
check "explicit working clears an open question and wait" case_explicit_working_clears_waiting_and_question
check "explicit idle clears an open question and wait" case_explicit_idle_clears_waiting_and_question
check "explicit done clears an open question and wait" case_explicit_done_clears_waiting_and_question
check "explicit done then stop stays done" case_explicit_done_then_stop_stays_done
check "explicit idle then stop stays idle" case_explicit_idle_then_stop_stays_idle
check "a row opened with a task reads working from its join until that turn's stop, then idle" case_the_joining_turn_is_green_until_its_stop
check "a restarted leg's bootstrap prompt and join keep the row's open question, which its turn end leaves red" case_a_restarted_legs_session_keeps_its_rows_question
check "with SOT_COMM_HOOKS=off a session's join leaves the row idle, never working" case_a_join_with_hooks_off_starts_no_floor
check "a hooks-off resume drops the floor a dead turn left and starts none" case_a_hooks_off_resume_drops_a_dead_turns_floor
check "a join with no prompt event (no hooks installed, ccx, a probe row) leaves the row idle, never working" case_a_join_with_no_prompt_event_starts_no_floor
check "a turn that ended through its stop before any join is never floored by a later one, its own session's included" case_a_join_after_its_turns_stop_starts_no_floor
check "a turn that ended with no stop is never floored by ccx's, a probe's or another session's join" case_a_dead_turns_mark_is_never_applied_by_another_join
check "a turn mark older than five minutes starts no floor, even for its own session, and is removed" case_a_stale_turn_mark_starts_no_floor
check "a nudged session's hand-run join reads working until its stop, under the handle it takes" case_a_nudged_join_is_green_until_its_stop
check "an AskUserQuestion answer inside the heartbeat throttle window still floors green" case_ask_user_question_within_throttle_window
check "a parked question survives a foreign AskUserQuestion answer with no marker" case_parked_question_survives_a_foreign_askuserquestion_answer
check "a dialog's answer ends its own question and no card the session stamped" case_a_dialogs_answer_ends_only_its_own_question
check "with no card standing, a refused or textless dialog leaves no marker that ends anything" case_a_refused_or_textless_dialog_ends_nothing
check "a dialog leaves a standing card exactly as it is, through its answer" case_a_dialog_leaves_a_standing_card_through_its_answer
check "a dismissed dialog and the next typed prompt leave a standing card" case_a_dismissed_dialog_leaves_a_standing_card
check "two dialogs leave a standing card, each answer ending nothing" case_two_dialogs_leave_a_standing_card
check "a dismissed dialog's question ends at the person's next prompt, and no other row's or card" case_a_dismissed_dialog_ends_at_the_next_typed_prompt
check "a tool call on a floor-less row writes nothing" case_tool_call_on_floorless_row_changes_nothing
check "a tool call refreshes a stale stamp only, not a fresh one" case_tool_call_refreshes_old_stamp_only
check "a fresh stamp holds under a BSD date, which has no -d (macOS)" case_a_fresh_stamp_holds_under_a_bsd_date
check "headless child hooks stand down on SOT_COMM_HOOKS=off" case_headless_child_hooks_stand_down
check "a Claude row's prompt names its conversation in the row's folder, and an event that cannot changes nothing" case_a_claude_prompt_names_its_conversation
check "a pre-amendment working row floors gray and drops its legacy keys" case_pre_field_working_row_floors_gray
check "a short exchange on a waiting row is never nudged" case_short_exchange_on_waiting_row_never_nudged
check "SITREP: stamps blue with the headline as summary" case_marker_done_stamps_blue_with_headline
check "SITREP-QUESTION: (bold-wrapped) stamps red with the question" case_marker_question_stamps_red
check "a bare question marker is refused even with options in its body, with no stamp" case_bare_question_marker_is_refused
check "a deficient question marker preserves an earlier full blocked declaration" case_deficient_question_keeps_the_declared_question
check "a question marker with one option is refused, with no stamp" case_incomplete_question_marker_is_refused 'which port? Options: (a) 8080. Recommend (a).'
check "a question marker without a recommendation is refused, with no stamp" case_incomplete_question_marker_is_refused 'which port? Options: (a) 8080; (b) 8081.'
check "question validation follows Page, first Options and recommendation boundaries" case_question_grammar_boundaries_are_refused
check "a corrected full question stamps red with its entire line and grammar variants" case_corrected_question_stamps_the_whole_line
check "a bare question continuation passes and stamps after its one refusal" case_bare_question_continuation_stamps
check "a question owing a decision page is nudged once, row kept, then its continuation stamps it" case_a_question_owing_a_page_is_nudged_then_stamped
check "an explicit blocked stamp owing a page is refused with its reason, and stamps with its page" case_a_blocked_stamp_owing_a_page_is_refused
check "a closing wait on the person is nudged once, row kept, then its continuation stamps it" case_a_wait_on_the_person_is_nudged_then_stamped
check "an explicit wait on the person is refused with its reason; a wait on a job stamps" case_an_explicit_wait_on_the_person_is_refused
check "unread mail outranks an incomplete question marker" case_mail_outranks_the_question_shape_nudge
check "SITREP-WAITING: alone takes the next line and sets purple" case_marker_waiting_stamps_purple
check "a marker in a stop-hook continuation still stamps, no nudge" case_marker_in_continuation_still_stamps
check "a marker split across two assistant records still stamps, no nudge" case_marker_split_across_assistant_records_still_stamps
check "a marker present only in the Stop payload still stamps, no nudge" case_marker_only_in_stop_payload_still_stamps

# A stable tick key for the mail cases: the block is bounded per SESSION, and
# each IT call is its own short-lived process, so $PPID would differ per call.
export CLAUDE_CODE_SESSION_ID=mail-turn
check "pending directed mail blocks the stop, naming comm-poll" case_pending_mail_blocks_naming_comm_poll
check "a second stop for the same pending mail does not block again" case_second_stop_in_the_same_turn_does_not_block_again
check "a partial poll leaves the turn blocked until the rest is read" case_a_partial_poll_leaves_the_turn_blocked_until_the_rest_is_read
check "new mail after a full read is announced with the same unread count" case_new_mail_after_a_full_read_is_announced_with_the_same_unread_count
check "a broadcast-only inbox never blocks the stop" case_broadcast_only_inbox_never_blocks
check "a self-echo frame never blocks the stop" case_self_echo_never_blocks
check "H1: a line addressed to another handle never blocks the stop" case_a_line_to_another_handle_never_blocks
check "H2: a line with a numeric to never blocks the stop" case_a_line_with_a_numeric_to_never_blocks
check "an offset cursor covering the inbox never blocks the stop" case_offset_cursor_covering_the_inbox_never_blocks
check "a frame filed in the same second as one already read is still announced" case_same_second_frame_is_still_announced
check "a torn inbox line does not silence pending mail" case_torn_line_does_not_silence_pending_mail
check "an offset past the end of the inbox still announces" case_offset_past_the_end_still_announces
check "an unwritable tick fails open instead of blocking every turn" case_unwritable_tick_fails_open
check "a legacy timestamp cursor that covers the inbox never blocks the stop" case_mail_older_than_the_cursor_never_blocks
check "a typed turn with a visible reply and unread mail is still held for the mail, once" case_a_typed_turn_with_a_visible_reply_and_unread_mail_is_held_for_the_mail
unset CLAUDE_CODE_SESSION_ID
check "a human turn parked blocked without a marker is nudged once, row untouched" case_parked_user_turn_blocked_without_marker_is_nudged_once
check "a human turn parked done without a marker is nudged once, row untouched" case_parked_user_turn_done_without_marker_is_nudged_once
check "a machine turn ending parked without a marker is not nudged" case_parked_machine_turn_without_marker_is_not_nudged
check "a parked row whose prompt hook was missed (machine-shaped transcript prompt) is not nudged, floor corrected" case_parked_row_with_missed_prompt_hook_is_not_nudged
check "a parked row with a genuine last prompt record is still nudged" case_parked_row_with_genuine_last_prompt_is_still_nudged
check "a plain human answer without a marker floors blue, no nudge" case_plain_user_turn_without_marker_floors_blue_unnudged
check "an effort turn (many tool calls) ending green with no marker gets one soft nudge, then floors" case_effort_user_turn_without_marker_gets_one_soft_nudge
check "a long quiet turn is an effort by duration" case_long_quiet_user_turn_is_an_effort_by_duration
check "a short exchange step is never nudged" case_short_exchange_turn_is_never_nudged
check "a short Codex turn floors without an effort hold" case_codex_effort 3 40
check "shipped comm and hook filters use jq 1.6 variable names" case_jq16_keywords
check "a Codex turn at the tool threshold is held once with its true counts" case_codex_effort 8 60 "Long turn (8 tool calls over 1 min), no closing line."
check "a quiet Codex turn at the time threshold is held once with its true counts" case_codex_effort 2 300 "Long turn (2 tool calls over 5 min), no closing line."
check "a Codex turn past both thresholds is held once with its true counts" case_codex_effort 10 375 "Long turn (10 tool calls over 6 min), no closing line."
for condition in missing null malformed; do
    check "regression: unknown Codex effort ($condition) still honors mail before the final marker" case_unknown_effort "$condition"
done
for condition in empty other stale; do
    check "unknown Codex effort ($condition) still honors mail before the final marker" case_unknown_effort "$condition"
done
check "a 2999-record Claude tail without a prompt has unknown effort" case_claude_without_turn_boundary 2999
check "a Codex Stop cannot use a full tail of Claude records" case_claude_without_turn_boundary 3000 codex
check "a full Codex tail with a conflicting turn ID establishes no effort" case_codex_tail_without_boundary conflicting-id
check "a Stop with no turn ID cannot use a full tail of Codex records" case_codex_tail_without_boundary missing-id
check "Claude holds a long turn on the measured lower bounds in its tail" case_full_tail claude
check "Codex holds a long turn on the measured lower bounds in its tail" case_full_tail codex
check "Claude holds a full tail of progress records on elapsed time alone" case_quiet_full_tail claude
check "Codex holds a full tail of turn events on elapsed time alone" case_quiet_full_tail codex
check "Claude holds on eight calls with no known duration" case_claude_measurement 8 "" "" "8 tool calls"
check "Claude holds on the duration even when the call blocks are unreadable" case_claude_measurement 0 "2026-01-01T00:00:00Z" "2026-01-01T00:06:00Z" "at least 0 tool calls over at least 6 min" true
for unreadable in false true; do
    prefix=""
    [ "$unreadable" = false ] || prefix="at least "
    check "Claude passes a 299.25-second turn (unreadable record: $unreadable)" case_claude_measurement \
        2 "2026-01-01T00:00:00.875Z" "2026-01-01T00:05:00.125Z" "" "$unreadable"
    check "Claude holds a 300.25-second turn at five minutes (unreadable record: $unreadable)" case_claude_measurement \
        2 "2026-01-01T00:00:00.875Z" "2026-01-01T00:05:01.125Z" "${prefix}2 tool calls over ${prefix}5 min" "$unreadable"
done
check "Claude holds at exactly five minutes when .500 and .5 spell the same fraction" case_claude_measurement \
    2 "2026-01-01T00:00:00.500Z" "2026-01-01T00:05:00.5Z" "2 tool calls over 5 min"
check "Claude reports zero minutes when .500 and .5 spell the same instant" case_claude_measurement \
    8 "2026-01-01T00:00:00.500Z" "2026-01-01T00:00:00.5Z" "8 tool calls over 0 min"
check "Claude prints four minutes for an eight-call turn just under five" case_claude_measurement \
    8 "2026-01-01T00:00:00.000000001Z" "2026-01-01T00:05:00Z" "8 tool calls over 4 min"
check "Claude counts the observed calls alongside unreadable call records" case_partial_call_count claude-block
check "an unreadable assistant message preserves Claude's observed calls" case_partial_call_count claude-message
check "Codex counts the observed calls alongside unreadable response items" case_partial_call_count codex
check "Claude reports zero elapsed minutes for equal timestamps" case_claude_measurement 8 "2026-01-01T00:00:00Z" "2026-01-01T00:00:00Z" "8 tool calls over 0 min"
check "a short turn with unknown duration ends without a numeric comparison error" case_claude_measurement 1 "" "" ""
check "Codex counts eight calls even when the clock runs backwards" case_codex_effort 8 -60 "Long turn (8 tool calls), no closing line."
check "a Codex Stop never stamps a marker from Claude records" case_codex_skips_claude_slice
check "an effort on a machine wake is not nudged" case_effort_machine_turn_is_not_nudged
check "the turn auditor reads the row's facts, not its state" case_the_auditor_reads_the_facts_not_the_state
check "marker variants (bold closing before the colon, a heading) still stamp" case_marker_variants_bold_after_and_heading_still_stamp
check "a turn that already has its block is never nudged, whatever the block says" case_turn_with_a_block_is_never_nudged_twice
check "a typed turn over the effort line with a visible reply passes with no block" case_a_typed_turn_over_the_effort_line_with_a_visible_reply_is_not_sent_back
check "a typed turn with a visible reply gets no parked-row nudge, question-mark reminder or audit finding" case_a_typed_turn_with_a_visible_reply_gets_no_reminder_or_audit_finding
check "a typed marker turn stamps its line as written, unheld, whatever the stamp would have refused" case_a_typed_marker_turn_stamps_its_line_as_written_and_is_not_held
check "the visible reply is the payload's message, else the transcript's last assistant text" case_the_visible_reply_is_the_payloads_message_else_the_transcripts_last_text
check "a typed turn ending with an empty reply over the effort line, or parked, still gets its nudge" case_a_typed_turn_ending_with_an_empty_reply_over_the_effort_line_is_nudged
check "a marker naming an unsurfaced result is blocked by the artifact audit" case_marker_artifact_audit_blocks_unsurfaced_result
check "a marker whose result was read and show-result'd is not blocked" case_marker_artifact_audit_clean_when_shown
check "a marker turn's blind-badge finding is not told the figure is unshown or to stay silent" case_marker_audit_blind_badge_finding_is_not_told_to_stay_silent
check "the artifact audit does not re-fire in a stop-hook continuation" case_marker_artifact_audit_skipped_in_continuation
check "the artifact audit never orders a Page: page or the handoff badged" case_marker_artifact_audit_skips_a_page_and_the_handoff
check "the artifact audit never orders a markdown record the closing text does not name" case_marker_artifact_audit_skips_a_markdown_record_the_text_does_not_name
check "(a) a question turn held on mail ends red with its question" case_a_held_question_turn_ends_red_with_its_question
check "(b) a waiting or done turn held on mail ends as its marker says" case_a_held_waiting_or_done_turn_ends_as_its_marker
check "(c) the last marker in a held turn wins" case_the_last_marker_in_a_held_turn_wins
check "(d) a turn held twice keeps its first marker" case_a_turn_held_twice_keeps_its_first_marker
check "(e) a real prompt after a marker turn starts a new turn and leaves its question standing" case_a_real_prompt_after_a_marker_turn_starts_a_new_turn
check "(f) a feedback record the hook did not record reads as a prompt" case_feedback_the_hook_did_not_record_reads_as_a_prompt
check "(g) the recorded text without isMeta reads as a prompt" case_feedback_without_ismeta_reads_as_a_prompt
check "mail filed mid-turn blocks that turn's marker end" case_mail_filed_mid_turn_blocks_the_marker_end
check "a marker turn's audit block keeps the turn and its stop mark until the Stop that ends it" case_marker_audit_block_keeps_the_turn_until_its_last_stop
check "stop deletes the Stop hook's stop_at mark" case_stop_deletes_the_stop_mark
check "a machine turn after an interrupted person's turn ends gray through a mail block and a continuation" case_a_machine_turn_after_an_interrupted_persons_turn_ends_gray_through_a_mail_block
check "a marker turn with its mail read prints nothing and stamps as before"case_marker_turn_with_read_mail_is_unchanged
check "a marker turn's artifact-audit block is byte-identical with its mail read" case_marker_audit_block_with_read_mail_is_byte_identical
check "a failed declaration write exits non-zero and leaves the row untouched" case_failed_declaration_write_exits_nonzero
check "a failed prompt-event write exits non-zero and leaves the row untouched" case_failed_prompt_write_exits_nonzero
check "a short person-started turn with a question mark gets no block and no card" case_a_short_person_turn_with_a_question_mark_gets_no_block_and_no_card
check "a short person-started turn is still audited for an unsurfaced result" case_a_short_person_turn_is_still_audited_for_an_unsurfaced_result
check "no machine-started or effort turn is told to stamp blocked from a question mark" case_no_turn_is_told_to_stamp_blocked_from_a_question_mark
check "every reminder is one short line, and one with nothing owed ends by saying to reply with nothing" case_every_reminder_is_one_short_line_and_a_quiet_end_says_to_reply_empty
check "a caller's auditor selection passes through the Stop hook" case_a_callers_auditor_selection_passes_through_the_stop_hook
check "the auditor sends its judge no stamp-blocked words and forwards no question finding" case_the_auditor_sends_its_judge_no_stamp_blocked_words_and_forwards_no_question_finding
check "a caller's SOT_AUDITOR_SKIP cannot switch off the artifact check" case_a_callers_skip_cannot_switch_off_the_artifact_check
check "a malformed finding does not lose the findings beside it" case_a_malformed_finding_does_not_lose_its_siblings
check "the kinds sentence is the same in the three full statements of the rule" case_the_kinds_sentence_is_the_same_in_the_three_full_statements
check "the typed-prompt sentence is the same in the three full statements of the rule" case_the_typed_prompt_sentence_is_the_same_in_the_three_full_statements

echo ""
. "$(dirname "${BASH_SOURCE[0]}")/status_floor/codex_turn.sh"
check "the Windows bootstrap prompt owns the floor after join and releases it on Interrupt" case_windows_codex_join
check "Codex Interrupt releases only its root turn and preserves a declared wait" case_codex_interrupt
check "a question stands through a Codex root prompt, a plain stop and an interrupt" case_codex_question_stands_through_a_typed_prompt
check "a late Codex Stop writes nothing and leaves unread mail for its owner" case_codex_late_stop
check "a late Codex tool return or permission leaves the newer dialog intact" case_codex_late_tool
check "the two Codex Stops around a mail hold share one owner" case_codex_held_stop
check "a Codex child's prompt and tool events keep the root owner" case_codex_child_events
check "incomplete Codex ownership, a lost prompt and older sotd keep main's behavior" case_codex_fallbacks
check "a Codex Stop still checks mail when ownership cannot be read or locked" case_codex_uncertain_stop_checks_mail
check "a newer Codex turn works and checks mail after its claim was lost" case_codex_lost_claim_after_unclosed_turn
check "a root prompt missing an id retires the old Interrupt owner" case_codex_unkeyed_root
check "Interrupt leaves the shell dialog marker for the next prompt" case_codex_interrupt_keeps_marker
check "all five Codex hooks fall back quietly when the helper is missing" case_codex_missing_helper
check "a Codex Interrupt ends inside five seconds while a child holds the lock" case_codex_interrupt_lock_budget
check "Codex prompt and permission capture NUL input quietly" case_codex_binary_input

echo "$PASS passed, $FAIL failed"
[ "$FAIL" -eq 0 ]
