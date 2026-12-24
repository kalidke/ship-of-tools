# Part of ../test-status-floor.sh: the reduction cases and the lifecycle built on it.
# ==== the reduction (comm-status.sh's status_txn), one case per table row ===
# For a floor-absent row, `stop` changes no fact but still recomputes
# state/summary (every verb does) — a neutral vehicle for asserting the
# reduction alone. For the floor row, `W RELAY` (floor=machine, clears
# nothing) is the vehicle; asserted before any stop.
case_reduction_question_no_floor_is_blocked() {
    seed_facts '{"question":"which port?"}'
    "$ST" stop >/dev/null
    expect blocked/-/q/-/- reduced && [ "$(summ)" = "which port?" ]
}
case_reduction_floor_outranks_question_waiting_done() {
    seed_facts '{"question":"q?","waiting":"job","done":true,"note":"finishing up"}'
    W "$RELAY" >/dev/null
    expect working/machine/q/w/d reduced && [ "$(summ)" = "finishing up" ]
}
case_reduction_waiting_outranks_done() {
    seed_facts '{"waiting":"the build","done":true,"note":"stale"}'
    "$ST" stop >/dev/null
    expect waiting/-/-/w/d reduced && [ "$(summ)" = "the build" ]
}
case_reduction_done_alone() {
    seed_facts '{"done":true,"note":"shipped it"}'
    "$ST" stop >/dev/null
    expect done/-/-/-/d reduced && [ "$(summ)" = "shipped it" ]
}
case_reduction_nothing_is_idle() {
    seed_facts '{"note":"last thing I said"}'
    "$ST" stop >/dev/null
    expect idle/-/-/-/- reduced && [ "$(summ)" = "last thing I said" ]
}

# ==== lifecycle, built on the reduction =====================================
case_user_turn_ends_blue() {
    seed idle; W "$GENUINE"; expect working/user/-/-/- start && I && expect done/-/-/-/d end
}
case_machine_turn_ends_gray() {
    seed idle; W "$RELAY"; expect working/machine/-/-/- start && I && expect idle/-/-/-/- end
}
case_teammate_report_is_a_machine_turn() {
    seed idle; W "$TEAMMATE"; expect working/machine/-/-/- start && I && expect idle/-/-/-/- end
}
case_stop_hook_sendback_is_a_machine_turn() {
    seed idle; W "$STOPBACK"; expect working/machine/-/-/- start && I && expect idle/-/-/-/- end
}
case_blue_survives_machine_wake() {
    seed idle; W "$GENUINE"; I; expect done/-/-/-/d after-user-turn || return 1
    W "$RELAY"; expect working/machine/-/-/d wake && I && expect done/-/-/-/d end
}
case_blue_cleared_by_next_user_prompt() {
    seed idle; W "$GENUINE"; I; expect done/-/-/-/d after-user-turn || return 1
    W "$GENUINE"; expect working/user/-/-/- no-d
}
# Claude Code is inferred (one probe, not confirmed) to run the prompt hook for a notification it queues into a person's
# running turn; that is no new turn, so the floor keeps naming the person and the turn still ends blue. A machine prompt with no floor starts a machine turn.
case_a_machine_prompt_in_a_persons_turn_leaves_it_the_persons() {
    local note='{"prompt":"<task-notification>\\n<task-id>a1</task-id><status>killed</status>\\n</task-notification>"}'
    seed idle; W "$GENUINE"; W "$note"; expect working/user/-/-/- notification || return 1
    W "$RELAY"; W "$STOPBACK"; expect working/user/-/-/- relay-and-sendback || return 1
    I && expect done/-/-/-/d end || return 1
    W "$note"; expect working/machine/-/-/d no-floor || return 1
    I && expect done/-/-/-/d machine-end
}
# Besides the join, the writer that takes a person's floor back is the Stop hook's origin correction, which reads the turn's own prompt
# record: after an interrupt left `user`, the typed mail line and a task notification that start a turn both read as a
# machine's there. A person's prompt after either takes the turn back.
case_a_stale_persons_floor_is_corrected_by_the_stop_hook() {
    local p
    for p in '[sot-comm] you have mail from @peer' '<task-notification><status>completed</status></task-notification>' \
        '[relay] from peer: ack'; do
        seed idle; W "$GENUINE"; W "{\"prompt\":\"$p\"}"; expect working/user/-/-/- "stale: $p" || return 1
        ITP "$p" 'ok.' >/dev/null; expect idle/-/-/-/- "corrected: $p" || return 1
    done
    seed idle; W "$GENUINE"; W "$RELAY"; W "$GENUINE"; expect working/user/-/-/- "person's prompt after a machine's"
}
case_question_during_running_turn_is_green() {
    seed idle; W "$GENUINE"
    "$ST" blocked "the question?" >/dev/null
    # Summary is NOT the question here: mid-turn state is `working` (floor
    # outranks it), and blocked no longer aliases .note to the question text
    # (fix 2 — the alias was the reason a dead question used to survive as
    # the summary long after it was answered). With no note set, summary is
    # blank until the row actually reduces to `blocked` below, where the
    # question comes from .question directly, not from .note.
    expect working/user/q/-/- mid-turn && [ "$(summ)" = "" ] || return 1
    # A single marker-less Stop here is a NUDGE (a human turn owes its
    # closing block for a parked row), not a floor — floor_now runs the
    # nudge-then-continuation pair a real turn produces.
    floor_now; expect blocked/-/q/-/- end && [ "$(summ)" = "the question?" ]
}
case_machine_wake_on_red_goes_green_returns_at_stop() {
    seed idle; W "$GENUINE"; "$ST" blocked "the question?" >/dev/null; floor_now
    expect blocked/-/q/-/- parked || return 1
    W "$RELAY"; expect working/machine/q/-/- wake || return 1
    IT "ack, noted." >/dev/null; expect blocked/-/q/-/- end
}
# A declaration that carries text supersedes the older note: a woken or
# answered row never falls back to a line written before it.
case_declared_text_supersedes_an_old_note() {
    local v want
    for v in blocked waiting; do
        seed idle; "$ST" idle "old" >/dev/null; "$ST" "$v" "new" >/dev/null
        [ "$v" = blocked ] && want=working/machine/q/-/- || want=working/machine/-/w/-
        W "$RELAY"; expect "$want" "$v, then a machine prompt" || return 1
        [ "$(summ)" = "" ] || { echo "    $v, then a machine prompt: summary '$(summ)'"; return 1; }
        W "$GENUINE"
        [ "$(summ)" = "" ] || { echo "    $v, then a user prompt: summary '$(summ)'"; return 1; }
    done
}
# A declaration without text keeps the fact's own text (the AskUserQuestion
# hook stamps blocked bare right after the model's `blocked "Q"`).
case_a_blank_declaration_keeps_its_own_text() {
    local v
    for v in blocked waiting; do
        seed idle; "$ST" idle "old" >/dev/null; "$ST" "$v" "Q" >/dev/null; "$ST" "$v" >/dev/null
        [ "$(summ)" = "Q" ] || { echo "    $v, then $v bare: summary '$(summ)'"; return 1; }
        # No text of its own to keep: refused, and nothing is written.
        seed idle; "$ST" idle "n" >/dev/null; local rc=0; "$ST" "$v" >/dev/null 2>&1 || rc=$?
        [ "$rc" = 2 ] && [ "$(summ)" = "n" ] || { echo "    $v bare over a note: rc $rc, summary '$(summ)'"; return 1; }
    done
}
# `waiting` is the model's word that nothing needs the user: it clears an open
# question, silently.
case_waiting_clears_an_open_question() {
    seed_facts '{}'; "$ST" blocked "q?" >/dev/null
    local err; err="$("$ST" waiting "the job" 2>&1 >/dev/null)"; local rc=$?
    [ "$rc" = 0 ] || { echo "    waiting rc $rc"; return 1; }
    expect waiting/-/-/w/- cleared || return 1
    [ -z "$err" ] || { echo "    stderr '$err'"; return 1; }
    [ "$(summ)" = "the job" ] || { echo "    summary '$(summ)'"; return 1; }
}
# `waiting` prints nothing, whether or not a question was pending.
case_waiting_without_a_question_is_silent() {
    local seed rc err
    for seed in '{}' '{"waiting":"old"}'; do
        seed_facts "$seed"; rc=0
        err="$("$ST" waiting "x" 2>&1 >/dev/null)" || rc=$?
        [ "$rc" = 0 ] || { echo "    $seed: rc $rc"; return 1; }
        [ -z "$err" ] || { echo "    $seed: stderr '$err'"; return 1; }
    done
}
# Under a CRLF-emitting jq (a native jq.exe on Windows) `waiting` still prints
# nothing, and a bare `waiting` over a row with no text is still refused.
case_waiting_under_a_crlf_jq() {
    local real_jq stub rc=0 err
    real_jq="$(command -v jq)" || { echo "    jq not found"; return 1; }
    stub="$WORK/crlf-stubbin"; mkdir -p "$stub"
    cat > "$stub/jq" <<STUB
#!/usr/bin/env bash
"$real_jq" "\$@" | sed \$'s/\$/\r/'
exit "\${PIPESTATUS[0]}"
STUB
    chmod +x "$stub/jq"
    seed_facts '{"question":"q?"}'
    err="$(PATH="$stub:$PATH" "$ST" waiting "x" 2>&1 >/dev/null)" || rc=$?
    [ "$rc" = 0 ] || { echo "    waiting rc $rc"; return 1; }
    [ -z "$err" ] || { echo "    stderr '$err'"; return 1; }
    expect waiting/-/-/w/- crlf || return 1
    seed_facts '{}'; rc=0
    PATH="$stub:$PATH" "$ST" waiting >/dev/null 2>&1 || rc=$?
    [ "$rc" = 2 ] || { echo "    bare waiting rc $rc"; return 1; }
    expect /-/-/-/- crlf-refused
}
# Text made only of newlines is no text: a bare declaration over it is refused.
case_newline_only_text_is_refused() {
    local v fact rc
    for v in blocked waiting; do
        fact=question; [ "$v" = waiting ] && fact=waiting
        seed_facts "$(jq -cn --arg f "$fact" '{($f): "\n\n"}')"; rc=0
        "$ST" "$v" >/dev/null 2>"$WORK/err" || rc=$?
        [ "$rc" = 2 ] || { echo "    $v: rc $rc"; return 1; }
        grep -qx "comm-status.sh: $v needs its text -- stamp discarded" "$WORK/err" \
            || { echo "    $v: stderr '$(cat "$WORK/err")'"; return 1; }
        jq -e --arg f "$fact" '.agents | to_entries[0].value[$f] == "\n\n"' "$REGISTRY" >/dev/null \
            || { echo "    $v: row changed"; return 1; }
    done
}
# A blocked or waiting with no text and no text of its own on the row is
# refused: a question or wait always carries readable text.
case_textless_blocked_or_waiting_is_refused() {
    local v arg rc
    for v in blocked waiting; do
        for arg in none empty; do
            seed_facts '{"note":"n"}'; rc=0
            if [ "$arg" = none ]; then "$ST" "$v" >/dev/null 2>"$WORK/err" || rc=$?
            else "$ST" "$v" "" >/dev/null 2>"$WORK/err" || rc=$?; fi
            [ "$rc" = 2 ] || { echo "    $v ($arg): rc $rc"; return 1; }
            expect /-/-/-/- "$v ($arg)" || return 1
            [ "$(summ)" = "prior" ] || { echo "    $v ($arg): summary '$(summ)'"; return 1; }
            grep -qx "comm-status.sh: $v needs its text -- stamp discarded" "$WORK/err" \
                || { echo "    $v ($arg): stderr '$(cat "$WORK/err")'"; return 1; }
        done
    done
}
case_askq_hook_carries_the_question() {
    seed_facts '{"floor":"machine"}'
    printf '%s' '{"tool_use_id":"t1","tool_input":{"questions":[{"question":"Ship it?"}]}}' \
        | bash "$HOOKS_DIR/comm-status-blocked.sh"
    expect blocked/-/q/-/- askq || return 1
    [ "$(summ)" = "Ship it?" ] || { echo "    summary '$(summ)'"; return 1; }
}
# A refused marker stamp must not stop the turn either: the floor stays.
case_marker_question_without_text_leaves_the_floor() {
    seed_facts '{"floor":"machine"}'
    IT $'SITREP-QUESTION:' true >/dev/null
    expect /machine/-/-/- floor-kept
}
# Only the refusal (rc 2) skips the floor: any other stamp failure falls
# through to the turn's `stop`, as before. A stub comm-status.sh fails every
# declaration with rc 1 and hands `stop` to the real script.
case_non_refusal_stamp_failure_still_floors() {
    local stub="$WORK/stub-bin" f; mkdir "$stub"
    for f in "$SCRIPTS_DIR"/*; do [ "${f##*/}" = comm-status.sh ] || ln -s "$f" "$stub/${f##*/}"; done
    printf '#!/bin/bash\n[ "$1" = stop ] && exec "%s" "$@"\nexit 1\n' "$SCRIPTS_DIR/comm-status.sh" > "$stub/comm-status.sh"
    chmod +x "$stub/comm-status.sh"
    ln -sfn "$stub" "$SOT_COMM_HOME/bin"
    seed_facts '{"floor":"machine"}'
    IT $'SITREP: all done' >/dev/null
    ln -sfn "$SCRIPTS_DIR" "$SOT_COMM_HOME/bin"
    expect idle/-/-/-/- floor-dropped
}
# The refusal writes no temp file: TMPDIR stays empty.
case_refused_stamp_leaves_no_temp_file() {
    local v td rc
    for v in blocked waiting; do
        td="$WORK/tmp-$v"; mkdir -p "$td"; seed_facts '{"note":"n"}'; rc=0
        TMPDIR="$td" "$ST" "$v" >/dev/null 2>&1 || rc=$?
        [ "$rc" = 2 ] || { echo "    $v: rc $rc"; return 1; }
        [ -z "$(ls -A "$td")" ] || { echo "    $v: left $(ls -A "$td")"; return 1; }
    done
}
# A question stands through a prompt a person types (the card's answer ends it, in the daemon that types it, rows'
# `Event::Answered`): the row shows working while the turn runs, and when the turn ends with neither a marker line nor a
# stamp the question is as it was. Only the session's own act, a stamp or a closing marker, ends or replaces it.
QUESTION_LINE='which port? Options: (a) 8080; (b) 8081. Recommend (a).'
case_a_typed_prompt_leaves_a_standing_question() {
    seed idle; W "$GENUINE"; "$ST" blocked "the question?" >/dev/null; floor_now
    expect blocked/-/q/-/- parked || return 1
    W "$GENUINE"; expect working/user/q/-/- typed || return 1
    floor_now; expect blocked/-/q/-/- plain-reply || return 1
    [ "$(summ)" = "the question?" ] || { echo "    summary '$(summ)'"; return 1; }
    W "$GENUINE"; floor_now; W "$GENUINE"; floor_now
    expect blocked/-/q/-/- two-typed-prompts && [ "$(summ)" = "the question?" ]
}
case_a_typed_prompt_then_the_sessions_own_act_ends_the_question() {
    seed idle; W "$GENUINE"; "$ST" blocked "the question?" >/dev/null; floor_now
    W "$GENUINE"; "$ST" working "on it" >/dev/null; floor_now
    expect done/-/-/-/d stamp || return 1
    seed idle; W "$GENUINE"; "$ST" blocked "the question?" >/dev/null; floor_now
    W "$GENUINE"; IT $'SITREP: shipped\n\nIt is in.' >/dev/null
    expect done/-/-/-/d sitrep || return 1
    seed idle; W "$GENUINE"; "$ST" blocked "the question?" >/dev/null; floor_now
    W "$GENUINE"; IT "SITREP-QUESTION: $QUESTION_LINE"$'\n\nContext.' >/dev/null
    expect blocked/-/q/-/- new-question && [ "$(summ)" = "$QUESTION_LINE" ]
}
case_red_over_purple() {
    seed idle
    "$ST" waiting "the job" >/dev/null
    "$ST" blocked "the question?" >/dev/null
    expect blocked/-/q/w/- question-over-wait && [ "$(summ)" = "the question?" ] || return 1
    W "$GENUINE"; expect working/user/q/w/- typed || return 1
    floor_now; expect blocked/-/q/w/- end && [ "$(summ)" = "the question?" ]
}
case_purple_survives_user_and_machine_turns() {
    seed idle
    "$ST" waiting "the job" >/dev/null
    W "$GENUINE"; I; expect waiting/-/-/w/- after-user-turn || return 1
    W "$RELAY"; I; expect waiting/-/-/w/- after-machine-turn
}
case_explicit_working_clears_waiting_and_question() {
    # A declaration never sets `floor` (only the `prompt` EVENT does), so a
    # floor must already be running for the cleared row to display
    # `working` rather than trivially `idle`.
    seed idle; W "$GENUINE"
    "$ST" waiting "the job" >/dev/null; "$ST" blocked "the question?" >/dev/null
    "$ST" working >/dev/null; expect working/user/-/-/- cleared
}
case_explicit_idle_clears_waiting_and_question() {
    seed idle
    "$ST" waiting "the job" >/dev/null; "$ST" blocked "the question?" >/dev/null
    "$ST" idle >/dev/null; expect idle/-/-/-/- cleared
}
case_explicit_done_clears_waiting_and_question() {
    seed idle
    "$ST" waiting "the job" >/dev/null; "$ST" blocked "the question?" >/dev/null
    "$ST" done >/dev/null; expect done/-/-/-/d cleared
}
case_explicit_done_then_stop_stays_done() {
    seed idle; "$ST" done "shipped" >/dev/null; "$ST" stop >/dev/null
    expect done/-/-/-/d stays
}
case_explicit_idle_then_stop_stays_idle() {
    seed idle; "$ST" idle >/dev/null; "$ST" stop >/dev/null
    expect idle/-/-/-/- stays
}
# The turn that joins. The launcher's /sot-session-start turn starts before
# the session has a row, so its prompt event finds none; on a resume (ccb
# --continue, a reauth leg) it sets a floor that the join's fresh row replaces.
# Either way that prompt left the turn mark, the join starts the turn's floor
# from it (machine), and that turn's Stop ends it gray: a row opened with a
# task reads working until then.
case_the_joining_turn_is_green_until_its_stop() {
    local rc=0
    jq -n '{agents:{}}' > "$REGISTRY"
    W '{"prompt":"/sot-session-start"}'
    [ "$(jq -r --arg n "$NAME" '.agents[$n] // "none"' "$REGISTRY")" = none ] || { echo "    the prompt event made a row"; return 1; }
    "$SCRIPTS_DIR/comm-session-start.sh" >/dev/null 2>&1
    expect working/machine/-/-/- joined || rc=1
    "$ST" working "the task" >/dev/null
    expect working/machine/-/-/- declared || rc=1
    I; expect idle/-/-/-/- end || rc=1
    return "$rc"
}
# A row's open question outlives its session (seen 2026-11-05, when a host restart cleared every red card): the
# leg's bootstrap prompt is a machine turn that answers nothing, the same row's join keeps the question, and the
# turn's end leaves the row blocked on it with the question as its summary.
case_a_restarted_legs_session_keeps_its_rows_question() {
    local rc=0 host; host="$("$SCRIPTS_DIR/comm-context.sh" 2>/dev/null | sed -n 's/^HOST=//p')"
    seed_facts "$(jq -cn --arg h "$host" --arg r "$PROJECT_ROOT" '{host:$h, workspace_id:"", root:$r, question:"old?", note:"old"}')"
    W '{"prompt":"/sot-session-start"}'; expect working/machine/q/-/- prompt || rc=1
    "$SCRIPTS_DIR/comm-session-start.sh" >/dev/null 2>&1
    expect working/machine/q/-/- joined || rc=1
    I; expect blocked/-/q/-/- end || rc=1
    [ "$(summ)" = "old?" ] || { echo "    summary: want 'old?', got '$(summ)'"; rc=1; }
    return "$rc"
}
# A floor needs the Stop that ends it, so a join starts one only from a turn
# mark its own session's prompt left. Each case below first ends any turn an
# earlier case left running (a stop with no row removes the mark).
case_a_join_with_hooks_off_starts_no_floor() {
    local rc=0
    jq -n '{agents:{}}' > "$REGISTRY"; "$ST" stop >/dev/null
    SOT_COMM_HOOKS=off W '{"prompt":"/sot-session-start"}'
    SOT_COMM_HOOKS=off "$SCRIPTS_DIR/comm-session-start.sh" >/dev/null 2>&1
    expect /-/-/-/- joined || rc=1
    "$ST" working "the task" >/dev/null
    expect idle/-/-/-/- declared || rc=1
    return "$rc"
}
# A resume finds the floor its predecessor left if it died mid-turn (the
# reauth and watchdog restarts follow such deaths). A row's floor names no
# turn, so the join keeps none of it: a session with its hooks off drops that
# floor and, with no mark of its own, starts none.
case_a_hooks_off_resume_drops_a_dead_turns_floor() {
    jq -n '{agents:{}}' > "$REGISTRY"; "$ST" stop >/dev/null
    seed_facts '{"floor":"user","state":"working"}'
    SOT_COMM_HOOKS=off W '{"prompt":"/sot-session-start"}'
    SOT_COMM_HOOKS=off "$SCRIPTS_DIR/comm-session-start.sh" >/dev/null 2>&1
    expect /-/-/-/- joined
}
# No hooks installed, or a join no turn runs (ccx before codex starts, a probe
# row): no prompt event, so no mark.
case_a_join_with_no_prompt_event_starts_no_floor() {
    jq -n '{agents:{}}' > "$REGISTRY"; "$ST" stop >/dev/null
    "$SCRIPTS_DIR/comm-session-start.sh" >/dev/null 2>&1
    expect /-/-/-/- joined
}
# A turn that ended before any join is never floored by a later one. Through
# its Stop: the Stop took the mark, so not even its own session's join (a
# resume with its hooks off) finds one.
case_a_join_after_its_turns_stop_starts_no_floor() {
    jq -n '{agents:{}}' > "$REGISTRY"; "$ST" stop >/dev/null
    CLAUDE_CODE_SESSION_ID=sess-a W '{"prompt":"/sot-session-start"}'; CLAUDE_CODE_SESSION_ID=sess-a I
    CLAUDE_CODE_SESSION_ID=sess-a SOT_COMM_HOOKS=off "$SCRIPTS_DIR/comm-session-start.sh" >/dev/null 2>&1
    expect /-/-/-/- joined
}
# With no Stop (an interrupt, a failed request, a killed process) the mark
# stays, but it names its session: a join from no session (ccx before codex
# starts, a probe row) or from another session takes nothing from it; only its
# own session's join does.
case_a_dead_turns_mark_is_never_applied_by_another_join() {
    local rc=0
    jq -n '{agents:{}}' > "$REGISTRY"; "$ST" stop >/dev/null
    CLAUDE_CODE_SESSION_ID=sess-dead W '{"prompt":"/sot-session-start"}'
    "$SCRIPTS_DIR/comm-join.sh" >/dev/null 2>&1
    expect /-/-/-/- ccx-or-probe-join || rc=1
    CLAUDE_CODE_SESSION_ID=sess-next SOT_COMM_HOOKS=off "$SCRIPTS_DIR/comm-session-start.sh" >/dev/null 2>&1
    expect /-/-/-/- another-sessions-join || rc=1
    CLAUDE_CODE_SESSION_ID=sess-dead "$SCRIPTS_DIR/comm-join.sh" >/dev/null 2>&1
    expect working/machine/-/-/- its-own-sessions-join || rc=1
    I; return "$rc"
}
# And five minutes on (the next day a fortiori), not even its own session's
# join takes it: the join removes it and starts nothing.
case_a_stale_turn_mark_starts_no_floor() {
    local rc=0 m t sid
    jq -n '{agents:{}}' > "$REGISTRY"; "$ST" stop >/dev/null
    CLAUDE_CODE_SESSION_ID=sess-a W '{"prompt":"/sot-session-start"}'
    set -- "$SOT_COMM_HOME"/state/turn-*
    [ -e "$1" ] || { echo "    the prompt event left no turn mark"; return 1; }
    for m in "$@"; do read -r t sid < "$m"; printf '%s %s\n' "$(( t - 301 ))" "$sid" > "$m"; done
    CLAUDE_CODE_SESSION_ID=sess-a "$SCRIPTS_DIR/comm-session-start.sh" >/dev/null 2>&1
    expect /-/-/-/- joined || rc=1
    set -- "$SOT_COMM_HOME"/state/turn-*
    [ ! -e "$1" ] || { echo "    the stale mark was kept"; rc=1; }
    return "$rc"
}
# The bootstrap nudge (agents/spawn/comm-bootstrap.sh) asks an unjoined session
# to run comm-join.sh by hand, under the handle it suggests: the nudge's prompt
# left the mark in the session's slot, so that join starts the floor of the
# row it writes, whatever handle the prompt event found, and the Stop ends it.
case_a_nudged_join_is_green_until_its_stop() {
    local rc=0 suite="$NAME"
    local NAME=nudged-handle
    jq -n '{agents:{}}' > "$REGISTRY"; "$ST" stop >/dev/null
    W "$(jq -nc '{prompt:"[sot-comm bootstrap from @peer] You have the sot-comm skill but are not joined. Please join and reply."}')"
    # The handle the join takes: the one this session's self file names.
    write_self "$SOT_COMM_SELF_FILE" "$NAME" "$REPO" "$PROJECT_ROOT" >/dev/null 2>&1 \
        || { echo "    could not write the session's self-file"; return 1; }
    "$SCRIPTS_DIR/comm-join.sh" >/dev/null 2>&1
    expect working/machine/-/-/- joined || rc=1
    I; expect idle/-/-/-/- end || rc=1
    write_self "$SOT_COMM_SELF_FILE" "$suite" "$REPO" "$PROJECT_ROOT" >/dev/null 2>&1 \
        || { echo "    could not restore the suite's self-file"; rc=1; }
    return "$rc"
}
# A teammate's or subagent's tool call sharing this session id can land
# moments before the owner answers, leaving the heartbeat's 10s throttle
# tick fresh right when the answer's PostToolUse fires (review finding
# 2026-09-19). HB sets that tick and B never touches it, so by the time HBQ
# runs the tick is still well under 10s old — HBQ deliberately does NOT
# clear it (unlike HB) so this proves the AskUserQuestion branch fires
# before that throttle check, not because the test cleared the obstacle.
case_ask_user_question_within_throttle_window() {
    seed idle; W "$GENUINE"
    HB
    B
    expect blocked/-/q/-/- mid-turn-red || return 1
    HBQ
    expect working/user/-/-/- answered || return 1
    I; expect done/-/-/-/d end
}
# A parked question was cleared by a PostToolUse that treated ANY completed
# AskUserQuestion as this row's own answer (badge showed idle with a real
# question still open — field report, 2026-09-27). The row here is parked
# via a plain self-report `blocked`, so no PreToolUse ever ran for it and no
# marker exists; a bare HBQ (fix 1's marker check fails to find one) must
# answer nothing.
case_parked_question_survives_a_foreign_askuserquestion_answer() {
    seed idle; W "$GENUINE"; "$ST" blocked "the question?" >/dev/null; floor_now
    expect blocked/-/q/-/- parked || return 1
    HBQ                                   # a dialog this row never opened
    expect blocked/-/q/-/- after-foreign-answer && [ "$(summ)" = "the question?" ]
}
# The dialog's marker carries its row's name and its question, and its answer ends that question: the card the session
# stamped before it and the dialog replaced is gone either way, so what is checked is the marker and the consumption.
askq_markers() { ls "$SOT_COMM_HOME"/state/askq-*.marker 2>/dev/null | wc -l | tr -d ' '; }
askq_clean() { rm -f "$SOT_COMM_HOME"/state/askq-*.marker; }   # markers earlier cases left behind
question_text() { jq -r --arg n "$NAME" '.agents[$n].question // ""' "$REGISTRY"; }
case_a_dialogs_answer_ends_only_its_own_question() {
    askq_clean
    seed idle; W "$GENUINE"; B askq-1 "Which file?"
    [ "$(cat "$SOT_COMM_HOME/state/askq-askq-1.marker")" = "$NAME"$'\n'"Which file?" ] \
        || { echo "    marker holds '$(cat "$SOT_COMM_HOME/state/askq-askq-1.marker")'"; return 1; }
    # The session replaced the dialog's question with its own card before the answer arrived.
    "$ST" blocked "the card?" >/dev/null
    HBQ askq-1
    [ "$(question_text)" = "the card?" ] || { echo "    the card is '$(question_text)'"; return 1; }
    [ "$(askq_markers)" = 0 ] || { echo "    the answered dialog's marker stays"; return 1; }
}
# With no question standing, a stamp the row refuses (a question owing a decision page and naming none) or a payload with
# no question text writes no question and leaves no marker that ends anything; a marker an older script wrote holds
# nothing at all, and the answer that finds it removes it and ends nothing.
case_a_refused_or_textless_dialog_ends_nothing() {
    askq_clean
    local irrev='Tag it? Irreversible: the tag is public. Options: (a) tag; (b) wait. Recommend (a).'
    seed idle; W "$GENUINE"
    B askq-6 "$irrev"
    [ "$(askq_markers)" = 0 ] && [ -z "$(question_text)" ] || { echo "    a refused stamp left a marker or a question"; return 1; }
    HBQ askq-6
    B askq-5 ""
    [ "$(askq_markers)" = 0 ] && [ -z "$(question_text)" ] || { echo "    a textless dialog left a marker or a question"; return 1; }
    HBQ askq-5
    seed idle; W "$GENUINE"; "$ST" blocked "the card?" >/dev/null; floor_now
    : > "$SOT_COMM_HOME/state/askq-askq-old.marker"
    HBQ askq-old
    [ "$(question_text)" = "the card?" ] && [ "$(askq_markers)" = 0 ] || { echo "    an empty marker ended or stayed"; return 1; }
}
# A question dialog never replaces the question that stands (the row holds one): the card is unchanged, byte for byte, while
# the dialog is open, after its answer, and after its dismissal and the next typed prompt; its marker holds no text.
CARD='Land it? Irreversible: the change is merged. Options: (a) merge; (b) wait. Recommend (a). Page: /project/decision.html'
card_facts() { jq -c --arg n "$NAME" '.agents[$n] | [.question, .summary, .state]' "$REGISTRY"; }
case_a_dialog_leaves_a_standing_card_through_its_answer() {
    askq_clean
    seed idle; W "$GENUINE"; "$ST" blocked "$CARD" >/dev/null; floor_now
    local before; before="$(card_facts)"
    expect blocked/-/q/-/- card || return 1
    B askq-1 "Which file?"
    [ "$(card_facts)" = "$before" ] || { echo "    the open dialog changed the card: $(card_facts)"; return 1; }
    expect blocked/-/q/-/- dialog-open || return 1
    [ "$(wc -c < "$SOT_COMM_HOME/state/askq-askq-1.marker" | tr -d ' ')" = "$((${#NAME} + 1))" ] \
        || { echo "    marker holds '$(cat "$SOT_COMM_HOME/state/askq-askq-1.marker")'"; return 1; }
    HBQ askq-1
    [ "$(question_text)" = "$CARD" ] && [ "$(askq_markers)" = 0 ] || { echo "    the answer ended the card or left its marker"; return 1; }
    # The answer's own turn runs (working), the question is the card as it was.
    expect working/user/q/-/- answered || return 1
}
case_a_dismissed_dialog_leaves_a_standing_card() {
    askq_clean
    seed idle; W "$GENUINE"; "$ST" blocked "$CARD" >/dev/null; floor_now
    B askq-1 "Which file?"
    W "$GENUINE"
    [ "$(question_text)" = "$CARD" ] && [ "$(askq_markers)" = 0 ] || { echo "    the card is '$(question_text)', markers $(askq_markers)"; return 1; }
    expect working/user/q/-/- typed || return 1
}
case_two_dialogs_leave_a_standing_card() {
    askq_clean
    seed idle; W "$GENUINE"; "$ST" blocked "$CARD" >/dev/null; floor_now
    B askq-1 "First?"; B askq-2 "Second?"
    [ "$(question_text)" = "$CARD" ] || { echo "    a dialog replaced the card: '$(question_text)'"; return 1; }
    HBQ askq-1
    [ "$(question_text)" = "$CARD" ] && [ "$(askq_markers)" = 1 ] || { echo "    the first answer ended the card or took the second's marker"; return 1; }
    HBQ askq-2
    [ "$(question_text)" = "$CARD" ] && [ "$(askq_markers)" = 0 ] || { echo "    the second answer ended the card"; return 1; }
}
# A dialog the person dismissed leaves its marker; the row's next typed prompt ends the dialog's question if it still
# stands (the marker is read, never the typed words), and takes only this row's markers and only for a person's prompt.
case_a_dismissed_dialog_ends_at_the_next_typed_prompt() {
    askq_clean
    seed idle; W "$GENUINE"; B askq-1 "Which file?"
    W "$RELAY"
    [ "$(question_text)" = "Which file?" ] && [ "$(askq_markers)" = 1 ] || { echo "    a machine prompt took the marker"; return 1; }
    printf 'someone-else\nWhich file?' > "$SOT_COMM_HOME/state/askq-other.marker"
    W "$GENUINE"
    expect working/user/-/-/- dismissed || return 1
    [ "$(askq_markers)" = 1 ] && [ -f "$SOT_COMM_HOME/state/askq-other.marker" ] \
        || { echo "    another row's marker was taken, or this row's stayed"; return 1; }
    rm -f "$SOT_COMM_HOME/state/askq-other.marker"
    # A card the session stamped after the dialog is not the dialog's question: the prompt consumes the marker and leaves it.
    askq_clean; seed idle; W "$GENUINE"; B askq-2 "Which file?"; "$ST" blocked "the card?" >/dev/null
    W "$GENUINE"
    [ "$(question_text)" = "the card?" ] && [ "$(askq_markers)" = 0 ] || { echo "    the card is '$(question_text)', markers $(askq_markers)"; return 1; }
}
case_tool_call_on_floorless_row_changes_nothing() {
    seed idle
    local before after
    before="$(status_at)"
    HB
    after="$(status_at)"
    expect idle/-/-/-/- unchanged || return 1
    [ "$before" = "$after" ] || { echo "    status_at changed: $before -> $after"; return 1; }
}
case_tool_call_refreshes_old_stamp_only() {
    seed idle; W "$GENUINE"
    jq --arg n "$NAME" --arg t "2026-09-08T00:00:00Z" '.agents[$n].status_at = $t' "$REGISTRY" > "$REGISTRY.tmp" && mv "$REGISTRY.tmp" "$REGISTRY"
    HB
    local at1; at1="$(status_at)"
    [ "$at1" != "2026-09-08T00:00:00Z" ] || { echo "    status_at not refreshed"; return 1; }
    expect working/user/-/-/- floor-kept || return 1
    HB
    local at2; at2="$(status_at)"
    [ "$at1" = "$at2" ] || { echo "    status_at changed on a fresh stamp: $at1 -> $at2"; return 1; }
}
# macOS's date has no -d: the heartbeat reads a stamp's age through sot_epoch, which falls back to BSD's -j -f, so a
# stamp 30 s old is fresh there too and the hook leaves it. On Linux a stand-in date first on PATH is BSD's: it refuses
# -d and answers -j -f and -r through GNU's.
case_a_fresh_stamp_holds_under_a_bsd_date() {
    seed idle; W "$GENUINE"
    local t d="$WORK/bsd-date" g
    t="$(perl -MPOSIX=strftime -e 'print strftime("%Y-%m-%dT%H:%M:%SZ", gmtime(time - 30))')"
    jq --arg n "$NAME" --arg t "$t" '.agents[$n].status_at = $t' "$REGISTRY" > "$REGISTRY.tmp" && mv "$REGISTRY.tmp" "$REGISTRY"
    if [ "$(uname -s)" = Linux ]; then
        g="$(command -v date)"; mkdir -p "$d"
        printf '#!/bin/sh\nfor a in "$@"; do [ "$a" = -d ] && { echo "date: illegal option -- d" >&2; exit 1; }; done\n' > "$d/date"
        printf 'case "$2" in -j) exec %s -u -d "$5" "$6" ;; -r) exec %s -u -d "@$3" "$4" ;; esac\nexec %s "$@"\n' "$g" "$g" "$g" >> "$d/date"
        chmod +x "$d/date"
        PATH="$d:$PATH" HB
    else
        HB
    fi
    [ "$(status_at)" = "$t" ] || { echo "    a 30 s old stamp was rewritten: $t -> $(status_at)"; return 1; }
}
case_headless_child_hooks_stand_down() {
    seed idle; W "$GENUINE"; "$ST" blocked "q?" >/dev/null; floor_now
    expect blocked/-/q/-/- parked || return 1
    SOT_COMM_HOOKS=off W "$GENUINE"; expect blocked/-/q/-/- child-prompt || return 1
    SOT_COMM_HOOKS=off HB; expect blocked/-/q/-/- child-tool || return 1
    printf '{"tool_name":"Bash"}' | SOT_COMM_HOOKS=off bash "$HOOKS_DIR/codex-status-blocked.sh"
    expect blocked/-/q/-/- child-permission || return 1; [ "$(dialog_fact)" = - ] || { echo "    the off permission hook raised a dialog"; return 1; }
    SOT_COMM_HOOKS=off I; expect blocked/-/q/-/- child-stop
}
# The prompt hook writes the event's conversation id beside the file SOT_SELECTION_FILE names, for a Claude row's leg
# alone. Whatever it cannot use or write changes nothing and is silent, and the prompt still starts the turn.
case_a_claude_prompt_names_its_conversation() (
    local dir="$WORK/row state" out input
    local first=12345678-1234-4567-8123-123456789abc second=98765432-1234-4567-8123-123456789abc
    mkdir -p "$dir"; export SOT_AGENT_KIND=claude SOT_SELECTION_FILE="$dir/selection.json"
    named() { [ "$(cat "$dir/claude-session")" = "$1" ] && [ "$(ls -A "$dir")" = claude-session ] || { echo "    $2: $(head "$dir"/*)"; return 1; }; }
    quiet() { out="$(W "$1" 2>&1)" && [ -z "$out" ] || { echo "    '$1' printed: $out"; return 1; }; }
    seed idle
    quiet "{\"prompt\":\"[relay] from peer: ack\",\"session_id\":\"$first\"}" && named "$first" "first prompt" && expect working/machine/-/-/- relay || exit 1
    seed idle
    quiet "{\"prompt\":\"two\\nlines\",\"session_id\":\"$second\"}" && named "$second" "another conversation" && expect working/user/-/-/- typed || exit 1
    for input in "{\"prompt\":\"x\",\"agent_id\":\"child\",\"session_id\":\"$first\"}" "{\"prompt\":\"x\\n$first\"}" \
        '{"prompt":"x","session_id":123}' '{"prompt":"x","session_id":"--continue"}' '{' ''; do
        quiet "$input" && named "$second" "$input" || exit 1
    done
    input="{\"prompt\":\"x\",\"session_id\":\"$first\"}"
    SOT_COMM_HOOKS=off quiet "$input" && SOT_AGENT_KIND=codex quiet "$input" && SOT_AGENT_KIND= quiet "$input" &&
        named "$second" "hooks off, a Codex leg, no row" || exit 1
    seed idle
    SOT_SELECTION_FILE="$dir/missing/selection.json" quiet "$input" && SOT_SELECTION_FILE= quiet "$input" &&
        named "$second" "no folder to write in" && expect working/user/-/-/- unwritten
)
case_pre_field_working_row_floors_gray() {
    seed working user
    I
    expect idle/-/-/-/- end || return 1
    local legacy; legacy="$(jq -r --arg n "$NAME" '.agents[$n] | (has("turn_origin") or has("sticky") or has("sticky_at"))' "$REGISTRY")"
    [ "$legacy" = "false" ] || { echo "    legacy keys survived"; return 1; }
}
case_short_exchange_on_waiting_row_never_nudged() {
    seed idle; "$ST" waiting "the job" >/dev/null; W "$GENUINE"
    local out; out="$(IT 'sure.')"
    [ -z "$out" ] || { echo "    unexpected nudge: '$out'"; return 1; }
    expect waiting/-/-/w/- end
}


# ==== the dialog fact (`dialog`: Codex's PermissionRequest hook sets it; the call's return or any turn boundary clears it) ====
DIALOG_TEXT="codex permission request: Bash"
# D: the `dialog` event, as its setter sends it.
D() { "$ST" dialog "$DIALOG_TEXT" >/dev/null; }
dialog_fact() { jq -r --arg n "$NAME" '.agents[$n].dialog // "-"' "$REGISTRY"; }
# DR: D, then the proof that it raised the dialog (a boundary case means nothing otherwise).
DR() { D; [ "$(dialog_fact)" != - ] || { echo "    the dialog was not raised"; exit 1; }; }
dialog_marker() { ls "$SOT_COMM_HOME/state/dialog-$SOT_WORKSPACE_ID.marker" 2>/dev/null; }
# A row has SOT_WORKSPACE_ID; the marker is keyed by it.
case_a_dialog_is_red_over_a_running_turn() (
    export SOT_WORKSPACE_ID=dlg-red
    seed idle; W "$GENUINE"; D
    expect blocked/user/-/-/- red || exit 1
    [ "$(summ)" = "$DIALOG_TEXT" ] || { echo "    summary '$(summ)'"; exit 1; }
    [ -n "$(dialog_marker)" ] || { echo "    no marker"; exit 1; }
)
case_a_tool_return_ends_the_dialog() (
    export SOT_WORKSPACE_ID=dlg-tool
    seed idle; W "$GENUINE"; D; expect blocked/user/-/-/- red || exit 1
    HB; expect working/user/-/-/- after-return || exit 1
    [ "$(dialog_fact)" = - ] && [ -z "$(dialog_marker)" ] || { echo "    dialog or marker left"; exit 1; }
)
case_every_turn_boundary_ends_the_dialog() (
    export SOT_WORKSPACE_ID=dlg-turn
    seed idle; W "$RELAY"; DR; I
    expect idle/-/-/-/- stop || exit 1; [ "$(dialog_fact)" = - ] || { echo "    stop left it"; exit 1; }
    seed idle; W "$RELAY"; DR; W "$RELAY"
    expect working/machine/-/-/- machine-prompt || exit 1; [ "$(dialog_fact)" = - ] || { echo "    machine prompt left it"; exit 1; }
    seed idle; W "$RELAY"; DR; W "$GENUINE"
    expect working/user/-/-/- user-prompt || exit 1; [ "$(dialog_fact)" = - ] || { echo "    user prompt left it"; exit 1; }
    seed idle; W "$RELAY"; DR; "$ST" join
    expect working/machine/-/-/- join || exit 1; [ "$(dialog_fact)" = - ] || { echo "    join left it"; exit 1; }
)
case_the_dialog_leaves_a_declared_question_alone() (
    export SOT_WORKSPACE_ID=dlg-q
    seed idle; W "$RELAY"; "$ST" blocked "q" >/dev/null; DR; HB
    expect working/machine/q/-/- after-return || exit 1
    [ "$(jq -r --arg n "$NAME" '.agents[$n].question' "$REGISTRY")" = q ] || { echo "    question lost"; exit 1; }
    I; expect blocked/-/q/-/- stop || exit 1
    [ "$(summ)" = q ]
)
case_a_denied_or_interrupted_dialog_never_comes_back() (
    export SOT_WORKSPACE_ID=dlg-stale
    # A denial fires no hook: the turn goes on or ends, and its Stop clears the red.
    seed idle; W "$RELAY"; DR; I
    expect idle/-/-/-/- denied-stop || exit 1
    W "$GENUINE"; HB; expect working/user/-/-/- next-turn || exit 1
    # An interrupt fires no Stop: the next prompt clears the red.
    DR; W "$GENUINE"; expect working/user/-/-/- interrupted
)
# The marker follows the fact's write: a `resumed` whose registry write fails leaves both, so the next return clears
# them; a `dialog` whose write fails leaves neither (review S1: the marker went before the write, and red stayed).
case_a_failed_write_leaves_the_marker_as_the_fact_is() (
    export SOT_WORKSPACE_ID=dlg-fail
    seed idle; W "$GENUINE"; DR
    mkdir "$REGISTRY.tmp"; HB; rmdir "$REGISTRY.tmp"
    expect blocked/user/-/-/- failed-resumed || exit 1
    [ -n "$(dialog_marker)" ] || { echo "    the marker went with the failed write"; exit 1; }
    HB; expect working/user/-/-/- next-return || exit 1
    [ -z "$(dialog_marker)" ] || { echo "    marker left"; exit 1; }
    mkdir "$REGISTRY.tmp"; "$ST" dialog "$DIALOG_TEXT" >/dev/null 2>&1; rmdir "$REGISTRY.tmp"
    [ "$(dialog_fact)" = - ] && [ -z "$(dialog_marker)" ] || { echo "    a failed dialog left a fact or marker"; exit 1; }
)
# The daemon's old entry (SOT_COMM_ROW_HANDLE, an older daemon's way to stamp a Claude row's dialog) is refused with
# nothing written: the daemon writes a row's dialog in its own process now (rows' work_state::dialog).
case_the_old_daemon_entry_is_refused() (
    export SOT_WORKSPACE_ID=dlg-daemon-old
    seed idle; W "$GENUINE"
    local before rc=0; before="$(jq -c --arg n "$NAME" '.agents[$n]' "$REGISTRY")"
    SOT_COMM_SELF_FILE=/nonexistent SOT_COMM_ROW_HANDLE="$NAME" "$ST" dialog "claude dialog open" 2>/dev/null || rc=$?
    [ "$rc" = 2 ] || { echo "    the old entry got rc $rc"; exit 1; }
    [ "$(jq -c --arg n "$NAME" '.agents[$n]' "$REGISTRY")" = "$before" ] || { echo "    a refused caller wrote"; exit 1; }
)
case_codex_permission_is_red_until_the_tool_returns() (
    export SOT_WORKSPACE_ID=dlg-codex
    seed idle; W "$GENUINE"
    printf '{"tool_name":"Bash"}' | bash "$HOOKS_DIR/codex-status-blocked.sh"
    expect blocked/user/-/-/- red || exit 1
    HB; expect working/user/-/-/- after-return
)
