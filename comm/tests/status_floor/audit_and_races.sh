# Part of ../test-status-floor.sh: the artifact audit, held marker turns, races and failed mutations.
# ---- artifact audit on a closing marker (2026-09-14) ----
# ITT TOOLSPEC TEXT [stop_hook_active]: like IT, but the turn also ran the
# tool_use calls in TOOLSPEC (comma-separated "NAME:::ARG" entries; ARG
# becomes .input.command for Bash, .input.file_path otherwise) before ending
# on the closing marker TEXT.
ITT() {
    local tr="$WORK/transcript.jsonl" spec="$1" i=0 entry name arg key
    local -a entries=()
    IFS=',' read -ra entries <<< "$spec"
    { jq -nc '{type:"user",message:{content:"go"}}'
      for entry in "${entries[@]}"; do
        name="${entry%%:::*}"; arg="${entry#*:::}"
        [ "$name" = Bash ] && key=command || key=file_path
        jq -nc --arg n "$name" --arg k "$key" --arg v "$arg" --arg id "t$i" \
            '{type:"assistant",message:{content:[{type:"tool_use",id:$id,name:$n,input:({($k):$v})}]}}'
        jq -nc --arg id "t$i" '{type:"user",message:{content:[{type:"tool_result",tool_use_id:$id,content:"ok"}]}}'
        i=$((i+1))
      done
      jq -nc --arg t "$2" '{type:"assistant",message:{content:[{type:"text",text:$t}]}}'; } > "$tr"
    jq -nc --arg p "$tr" --argjson a "${3:-false}" '{transcript_path:$p, stop_hook_active:$a}' | stop_lam | bash "$FLAT_BIN_DIR/comm-status-idle.sh"
}
# A stub `claude` on PATH stands in for the Haiku tier so these stay hermetic and free.
CLAUDE_STUB_DIR="$WORK/claude-stub"; mkdir -p "$CLAUDE_STUB_DIR"
cat > "$CLAUDE_STUB_DIR/claude" <<'STUB'
#!/usr/bin/env bash
cat > "${SOT_TEST_CLAUDE_PROMPT:-/dev/null}"
if [ -n "${SOT_TEST_CLAUDE_FINDINGS:-}" ]; then
    printf '%s' "$SOT_TEST_CLAUDE_FINDINGS"
else
    printf '%s' '{"findings":[]}'
fi
STUB
chmod +x "$CLAUDE_STUB_DIR/claude"
# The auditor skips a background candidate for a row the facts show waiting or blocked, never by its `state` alone: a
# `dialog` fact reads blocked too, and clears within a tick of the dialog closing. AUDIT prints its findings.
AUDIT() {
    local tr="$WORK/audit.jsonl"
    { jq -nc '{type:"user",message:{content:"go"}}'
      jq -nc '{type:"assistant",message:{content:[{type:"tool_use",id:"t0",name:"Monitor",input:{command:"tail -f x"}}]}}'
      jq -nc '{type:"assistant",message:{content:[{type:"text",text:"Watching it."}]}}'; } > "$tr"
    rm -f "${SOT_COMM_HOME:?}/state/auditor-$NAME"
    PATH="$CLAUDE_STUB_DIR:$PATH" SOT_AUDITOR_CHECKS=background \
        SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"background","message":"say what it waits on"}]}' \
        bash "$FLAT_BIN_DIR/comm-turn-auditor.sh" "$NAME" "$tr"
}
case_the_auditor_reads_the_facts_not_the_state() {
    seed_facts '{"state":"blocked","dialog":"claude dialog open"}'
    [ -n "$(AUDIT)" ] || { echo "    a dialog-only row was not audited"; return 1; }
    seed_facts '{"state":"blocked","question":"which?"}'
    [ -z "$(AUDIT)" ] || { echo "    a question row was audited"; return 1; }
    seed_facts '{"state":"waiting","waiting":"the build"}'
    [ -z "$(AUDIT)" ] || { echo "    a waiting row was audited"; return 1; }
}
case_marker_artifact_audit_blocks_unsurfaced_result() {
    seed idle; W "$RELAY"
    local out
    out="$(PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"artifact","message":"badge /tmp/brief.md"}]}' \
        ITT "Write:::/tmp/brief.md" $'SITREP: wrote the design brief\n\nThe plan is in /tmp/brief.md.')"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason|startswith("Turn-end check: [artifact] badge /tmp/brief.md. ")) and (.reason|contains("write no second closing block"))' >/dev/null \
        || { echo "    no artifact-audit block: '$out'"; return 1; }
    expect working/machine/-/-/d state
}
# A marker turn's audit also carries the blind-badge check (the artifact selection enables it): a figure badged and
# never read. Its finding says to read the figure and say what it shows, so the hold must not call the result
# unshown or say to end with an empty reply when the finding is right; it relays the finding and defers to it.
case_marker_audit_blind_badge_finding_is_not_told_to_stay_silent() {
    seed idle; W "$RELAY"; rm -f "${SOT_COMM_HOME:?}/state/auditor-$NAME"
    local out
    out="$(PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"blind-badge","message":"Read-view /tmp/plot.png now and tell the user what they are looking at"}]}' \
        ITT "Bash:::show-result /tmp/plot.png" $'SITREP: made the plot\n\nThe plot is at /tmp/plot.png.')"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason | contains("[blind-badge] Read-view /tmp/plot.png now and tell the user")
        and contains("do what it says") and (contains("Not shown") | not) and (contains("show-result on it") | not))' >/dev/null \
        || { echo "    the blind-badge hold tells the session the figure is unshown, or to stay silent: '$out'"; return 1; }
}
# A marker turn whose artifact audit blocks has not ended: the row keeps its
# floor (and the Stop hook's `stop_at` mark) until the Stop that lets it end,
# which sends `stop` and clears both.
case_marker_audit_block_keeps_the_turn_until_its_last_stop() {
    seed idle; W "$RELAY"
    local out marker=$'SITREP: wrote the third brief\n\nThe plan is in /tmp/brief3.md.'
    out="$(PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"artifact","message":"badge /tmp/brief3.md"}]}' \
        ITT "Write:::/tmp/brief3.md" "$marker")"
    printf '%s' "$out" | jq -e '.decision=="block"' >/dev/null || { echo "    no audit block: '$out'"; return 1; }
    expect working/machine/-/-/d held || return 1
    [[ "$(stop_mark)" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:]{8}Z$ ]] || { echo "    no stop_at after the block: '$(stop_mark)'"; return 1; }
    out="$(PATH="$CLAUDE_STUB_DIR:$PATH" ITT "Write:::/tmp/brief3.md" "$marker" true)"
    [ -z "$out" ] || { echo "    the continuation blocked: '$out'"; return 1; }
    expect done/-/-/-/d ended || return 1
    [ -z "$(stop_mark)" ] || { echo "    stop_at survived the ending Stop: '$(stop_mark)'"; return 1; }
}
case_stop_deletes_the_stop_mark() {
    seed_facts '{"floor":"user","stop_at":"2026-09-08T00:00:00Z"}'
    "$ST" stop >/dev/null
    [ -z "$(stop_mark)" ] || { echo "    stop_at survived stop: '$(stop_mark)'"; return 1; }
}
case_marker_artifact_audit_clean_when_shown() {
    seed idle; W "$RELAY"
    local out
    out="$(PATH="$CLAUDE_STUB_DIR:$PATH" \
        ITT "Write:::/tmp/brief.md,Read:::/tmp/brief.md,Bash:::show-result /tmp/brief.md" \
        $'SITREP: wrote and showed the design brief\n\nDone.')"
    [ -z "$out" ] || { echo "    unexpected block: '$out'"; return 1; }
    expect done/-/-/-/d state
}
# A page written into the project log is read there, and the session's handoff is its own recovery file: the stub
# judge would block either, so the audit must not reach it.
case_marker_artifact_audit_skips_a_page_and_the_handoff() {
    seed idle; W "$RELAY"
    local out
    out="$(PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"artifact","message":"badge it"}]}' \
        ITT "Write:::/tmp/row/project-log/journal/2026-12-01-report.html,Edit:::/tmp/row/dev/output/handoff-$NAME.md" \
        $'SITREP: wrote the report into the project log and the handoff\n\nDone.')"
    [ -z "$out" ] || { echo "    the audit blocked a page or the handoff: '$out'"; return 1; }
    expect done/-/-/-/d state
}
# A markdown record the turn wrote (a queue, a brief for an agent) is a result only when the closing text names it: the
# stub judge would block these two, so the audit must not reach them.
case_marker_artifact_audit_skips_a_markdown_record_the_text_does_not_name() {
    seed idle; W "$RELAY"
    local out
    out="$(PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"artifact","message":"badge it"}]}' \
        ITT "Edit:::/tmp/row/dev/output/queue.md,Write:::/tmp/row/dev/output/briefs/next.md" \
        $'SITREP: queued two items\n\nBoth wait for the next pass.')"
    [ -z "$out" ] || { echo "    the audit blocked a markdown record the text does not name: '$out'"; return 1; }
    expect done/-/-/-/d state
}
case_marker_artifact_audit_skipped_in_continuation() {
    seed idle; W "$RELAY"; "$ST" blocked "q?" >/dev/null
    local out
    out="$(PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"artifact","message":"badge it"}]}' \
        ITT "Write:::/tmp/brief.md" "SITREP-QUESTION: $PORT_QUESTION" true)"
    [ -z "$out" ] || { echo "    nudged a stop-hook continuation: '$out'"; return 1; }
    expect blocked/-/q/-/- state && [ "$(summ)" = "$PORT_QUESTION" ]
}

# ---- the inbox read runs before the closing marker (B1 fix-up 7b) ----
# A marker turn does not end on unread mail: the read and the mail gate come
# before the marker branch, so a turn that closes with a marker while directed
# mail waits blocks with the same "run comm-poll.sh" text, neither stamped from
# its marker nor floored; the turn end that passes stamps. With no unread mail
# a marker turn is exactly as before.
MAIL_BLOCK="{\"decision\":\"block\",\"reason\":\"New mail for @$NAME: run comm-poll.sh, act on it, then end the turn.\"}"
# A Stop that blocks leaves the Stop hook's own `stop_at` mark, so the row is compared without it.
row_all() { jq -c --arg n "$NAME" '.agents[$n] | del(.stop_at)' "$REGISTRY"; }
stop_mark() { jq -r --arg n "$NAME" '.agents[$n].stop_at // ""' "$REGISTRY"; }
poll_mail() { "$SCRIPTS_DIR/comm-poll.sh" >/dev/null 2>&1; }
# ---- a held marker turn keeps its marker (B1 fix-up 8) ----
# The turn end that passes stamps from the LAST marker anywhere in the logical
# turn: the hook's own held-turn notices do not start a new one. The shape is a
# live transcript's (2026-09-30): a block comes back as an isMeta `user` record
# with the opening prompt's promptId and "Stop hook feedback:\n" plus the
# reason, byte for byte. LT_NEW PROMPT starts the turn (and a fresh session:
# no recorded feedback), LT_PROMPT appends a real prompt, LT_REPLY a reply,
# LT_BLOCKED OUT the feedback for the block OUT the hook itself printed, and
# LT_STOP [stop_hook_active] runs the Stop hook over it. Every second or later
# Stop runs with stop_hook_active true.
LT="$WORK/logical.jsonl"; LT_ID=0
LT_PROMPT() {
    LT_ID=$((LT_ID + 1))
    jq -nc --arg p "$1" --arg id "prompt-$LT_ID" '{type:"user",promptId:$id,message:{role:"user",content:$p}}' >> "$LT"
}
LT_NEW() { rm -f "${SOT_COMM_HOME:?}"/state/stop-feedback-*.jsonl; : > "$LT"; LT_PROMPT "$1"; }
LT_REPLY() { jq -nc --arg t "$1" '{type:"assistant",message:{content:[{type:"text",text:$t}]}}' >> "$LT"; }
LT_FEEDBACK() {
    jq -nc --arg r "$1" --arg id "prompt-$LT_ID" \
        '{type:"user",isMeta:true,promptId:$id,message:{role:"user",content:("Stop hook feedback:\n" + $r)}}' >> "$LT"
}
LT_BLOCKED() { LT_FEEDBACK "$(printf '%s' "$1" | jq -r '.reason')"; }
LT_STOP() { jq -nc --arg p "$LT" --argjson a "${1:-false}" '{transcript_path:$p, stop_hook_active:$a}' | stop_lam | bash "$HOOKS_DIR/comm-status-idle.sh"; }
# held_marker_turn REPLY — REPLY closes a human turn while mail waits: the hook
# blocks, unstamped; the model polls and replies "nothing for me"; that turn
# end passes.
held_marker_turn() {
    seed idle; W "$GENUINE"; _mail_reset; _mail_line "$NAME"
    LT_NEW "please do the thing"; LT_REPLY "$1"
    local before out; before="$(row_all)"
    out="$(LT_STOP)"
    [ "$out" = "$MAIL_BLOCK" ] || { echo "    the marker turn did not block on the mail: '$out'"; return 1; }
    [ "$(row_all)" = "$before" ] || { echo "    the blocked marker turn changed the row: $before -> $(row_all)"; return 1; }
    poll_mail || { echo "    comm-poll.sh failed"; return 1; }
    LT_BLOCKED "$out"; LT_REPLY 'nothing for me'
    out="$(LT_STOP true)"
    [ -z "$out" ] || { echo "    the turn end after the poll still blocked: '$out'"; return 1; }
    fb_gone || return 1
}
# The passing Stop removes the session's feedback record (the hook's EXIT trap).
fb_gone() {
    local left; left="$(ls "${SOT_COMM_HOME:?}"/state/stop-feedback-* 2>/dev/null)"
    [ -z "$left" ] || { echo "    the passing Stop left its feedback record: $left"; return 1; }
}
case_a_held_question_turn_ends_red_with_its_question() {
    held_marker_turn "SITREP-QUESTION: $PORT_QUESTION"$'\n\nContext...' || return 1
    expect blocked/-/q/-/- state && [ "$(summ)" = "$PORT_QUESTION" ] || { echo "    summary '$(summ)'"; return 1; }
}
case_a_held_waiting_or_done_turn_ends_as_its_marker() {
    held_marker_turn 'SITREP-WAITING: the build' || return 1
    expect waiting/-/-/w/- waiting && [ "$(summ)" = "the build" ] || { echo "    summary '$(summ)'"; return 1; }
    held_marker_turn $'SITREP: finished the port\n\nThe chain...' || return 1
    expect done/-/-/-/d done && [ "$(summ)" = "finished the port" ] || { echo "    summary '$(summ)'"; return 1; }
}
case_the_last_marker_in_a_held_turn_wins() {
    seed idle; W "$GENUINE"; _mail_reset; _mail_line "$NAME"
    LT_NEW "please do the thing"; LT_REPLY 'SITREP: the first word'
    local out; out="$(LT_STOP)"
    [ "$out" = "$MAIL_BLOCK" ] || { echo "    no mail block: '$out'"; return 1; }
    poll_mail; LT_BLOCKED "$out"; LT_REPLY 'SITREP-WAITING: the second word'
    out="$(LT_STOP true)"
    [ -z "$out" ] || { echo "    the turn end after the poll still blocked: '$out'"; return 1; }
    expect waiting/-/-/w/- state && [ "$(summ)" = "the second word" ] || { echo "    summary '$(summ)'"; return 1; }
}
case_a_turn_held_twice_keeps_its_first_marker() {
    seed idle; W "$GENUINE"; _mail_reset; _mail_line "$NAME"
    LT_NEW "please do the thing"; LT_REPLY "SITREP-QUESTION: $PORT_QUESTION"
    local out; out="$(LT_STOP)"
    [ "$out" = "$MAIL_BLOCK" ] || { echo "    no first block: '$out'"; return 1; }
    LT_BLOCKED "$out"; LT_REPLY 'looking'; _mail_line "$NAME"
    out="$(LT_STOP true)"
    [ "$out" = "$MAIL_BLOCK" ] || { echo "    no second block for the new mail: '$out'"; return 1; }
    poll_mail; LT_BLOCKED "$out"; LT_REPLY 'nothing for me'
    out="$(LT_STOP true)"
    [ -z "$out" ] || { echo "    the third turn end still blocked: '$out'"; return 1; }
    expect blocked/-/q/-/- state && [ "$(summ)" = "$PORT_QUESTION" ] || { echo "    summary '$(summ)'"; return 1; }
}
case_a_real_prompt_after_a_marker_turn_starts_a_new_turn() {
    held_marker_turn "SITREP-QUESTION: $PORT_QUESTION" || return 1
    expect blocked/-/q/-/- asked || return 1
    local out
    W "$GENUINE"; LT_PROMPT "port 8080"; LT_REPLY 'It listens on 8080 now.'
    out="$(LT_STOP)"
    [ -z "$out" ] || { echo "    the answered turn blocked: '$out'"; return 1; }
    expect blocked/-/q/-/- "a typed answer leaves the card standing" && fb_gone
}
case_feedback_the_hook_did_not_record_reads_as_a_prompt() {
    seed idle; W "$GENUINE"; _mail_reset; _mail_line "$NAME"
    LT_NEW "please do the thing"; LT_REPLY "SITREP-QUESTION: $PORT_QUESTION"
    local out; out="$(LT_STOP)"
    [ "$out" = "$MAIL_BLOCK" ] || { echo "    no mail block: '$out'"; return 1; }
    poll_mail; LT_FEEDBACK "$(printf '%s' "$out" | jq -r '.reason') (and another hook's words)"; LT_REPLY 'nothing for me'
    out="$(LT_STOP true)"
    [ -z "$out" ] || { echo "    the turn end blocked: '$out'"; return 1; }
    expect done/-/-/-/d "a loosely matching feedback kept the marker"
}
case_feedback_without_ismeta_reads_as_a_prompt() {
    seed idle; W "$GENUINE"; _mail_reset; _mail_line "$NAME"
    LT_NEW "please do the thing"; LT_REPLY "SITREP-QUESTION: $PORT_QUESTION"
    local out; out="$(LT_STOP)"
    [ "$out" = "$MAIL_BLOCK" ] || { echo "    no mail block: '$out'"; return 1; }
    poll_mail
    # the exact recorded text, pasted by a person: no isMeta
    jq -nc --arg r "$(printf '%s' "$out" | jq -r '.reason')" \
        '{type:"user",message:{role:"user",content:("Stop hook feedback:\n" + $r)}}' >> "$LT"
    LT_REPLY 'nothing for me'
    out="$(LT_STOP true)"
    [ -z "$out" ] || { echo "    the turn end blocked: '$out'"; return 1; }
    expect done/-/-/-/d "the pasted text was taken for the hook's own feedback"
}
case_mail_filed_mid_turn_blocks_the_marker_end() {
    seed idle; _mail_reset; _mail_line "$NAME"; poll_mail
    W "$GENUINE"; _mail_line "$NAME"
    local before out; before="$(row_all)"
    out="$(IT 'SITREP-WAITING: the build')"
    [ "$out" = "$MAIL_BLOCK" ] && [ "$(row_all)" = "$before" ] || { echo "    '$out' $before -> $(row_all)"; return 1; }
}
# A person's turn Esc'd (no Stop, so the floor stays `user`), then the typed mail line wakes the row. A machine prompt
# leaves the person's floor, so the hook corrects it where it reads the turn's origin, before the continuation's guard
# ends the turn (the mail block before it writes nothing): the row ends gray, not blue for a turn no person started.
case_a_machine_turn_after_an_interrupted_persons_turn_ends_gray_through_a_mail_block() {
    local wake='[sot-comm] you have mail from @peer' out
    seed idle; _mail_reset; poll_mail
    W "$GENUINE"; W "{\"prompt\":\"$wake\"}"; _mail_line "$NAME"
    expect working/user/-/-/- "the wake leaves the person's floor" || return 1
    out="$(ITP "$wake" 'ok.')"
    [ "$out" = "$MAIL_BLOCK" ] || { echo "    no mail block: '$out'"; return 1; }
    expect working/user/-/-/- "the mail block comes before the origin is read" || return 1
    poll_mail
    out="$(ITP "$wake" 'ok.' true)"
    [ -z "$out" ] || { echo "    the continuation blocked: '$out'"; return 1; }
    expect idle/-/-/-/- "the continuation ended gray"
}
case_marker_turn_with_read_mail_is_unchanged() {
    seed idle; W "$GENUINE"; _mail_reset; _mail_line "$NAME"; poll_mail
    local out rc=0
    out="$(IT $'SITREP: nothing waiting\n\nDone.')" || rc=$?
    [ "$rc" -eq 0 ] && [ -z "$out" ] || { echo "    rc $rc, '$out'"; return 1; }
    expect done/-/-/-/d state && [ "$(summ)" = "nothing waiting" ] || { echo "    summary '$(summ)'"; return 1; }
}
case_marker_audit_block_with_read_mail_is_byte_identical() {
    seed idle; W "$RELAY"; _mail_reset; _mail_line "$NAME"; poll_mail
    local out
    out="$(PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"artifact","message":"badge /tmp/brief2.md"}]}' \
        ITT "Write:::/tmp/brief2.md" $'SITREP: wrote the second brief\n\nThe plan is in /tmp/brief2.md.')"
    [ "$out" = '{"decision":"block","reason":"Turn-end check: [artifact] badge /tmp/brief2.md. Your closing line already stamped the row, so write no second closing block. If it is right, do what it says; if not, end with an empty reply."}' ] \
        || { echo "    '$out'"; return 1; }
    expect working/machine/-/-/d state && [ "$(summ)" = "wrote the second brief" ] || { echo "    summary '$(summ)'"; return 1; }
}

# ---- races: the read-decide-write decides against the row as it is under the lock ----
# The write is rows' `sotd work-state`, whose read-under-the-lock is its own unit test
# (rust/backend/src/rows/work_state/tests.rs, a_stamp_decides_against_the_row_under_the_lock).

# ---- a failed mutation is a failed script ----
# A directory squatting on the tmp path makes the jq redirect fail; the row
# must be untouched and the exit non-zero, on both write paths.
case_failed_declaration_write_exits_nonzero() {
    seed idle; mkdir "$REGISTRY.tmp"
    local rc=0
    "$ST" working 2>/dev/null || rc=$?
    rmdir "$REGISTRY.tmp"
    [ "$rc" -ne 0 ] || { echo "    exit was 0"; return 1; }
    expect idle/-/-/-/- untouched
}
case_failed_prompt_write_exits_nonzero() {
    seed idle; W "$GENUINE"; "$ST" blocked "q?" >/dev/null; floor_now
    expect blocked/-/q/-/- setup || return 1
    mkdir "$REGISTRY.tmp"
    local rc=0
    COMM_STATUS_ORIGIN=machine "$ST" prompt 2>/dev/null || rc=$?
    rmdir "$REGISTRY.tmp"
    [ "$rc" -ne 0 ] || { echo "    exit was 0"; return 1; }
    expect blocked/-/q/-/- untouched
}

# ---- a card comes only from an explicit question line (2026-12-03) ----
# IQ TEXT: like IT, but through the flat bin folder, where the Stop hook finds the turn auditor beside itself.
IQ() {
    local tr="$WORK/transcript.jsonl"
    { jq -nc '{type:"user",message:{content:"go"}}'
      jq -nc --arg t "$1" '{type:"assistant",message:{content:[{type:"text",text:$t}]}}'; } > "$tr"
    jq -nc --arg p "$tr" '{transcript_path:$p, stop_hook_active:false}' | stop_lam | bash "$FLAT_BIN_DIR/comm-status-idle.sh"
}
# QTURN MODE TEXT: the Stop of a turn ending in TEXT. `audit`: the auditor runs, its stub judge finding a question in
# any reply; `off`: the auditor is switched off, so the legacy `?` reminder is what is left; `absent`: no auditor
# beside the hook, the same fallback.
QUESTION_FINDING='{"findings":[{"kind":"question","message":"the reply asks something"}]}'
QTURN() {
    rm -f "${SOT_COMM_HOME:?}/state/auditor-$NAME"
    case "$1" in
        audit) PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS="$QUESTION_FINDING" IQ "$2" ;;
        off) SOT_TURN_AUDITOR=0 IQ "$2" ;;
        absent) IT "$2" ;;
    esac
}
# A short turn a person started in the pane, whose reply holds a `?`, ends with no block from the hook and no blocked
# stamp, whether the auditor judges it, is off or is absent.
case_a_short_person_turn_with_a_question_mark_gets_no_block_and_no_card() {
    local out mode
    for mode in audit off absent; do
        seed idle; W "$GENUINE"
        out="$(STOP_LAM= QTURN "$mode" 'Which port do you want, 8080 or 8081?')"
        [ -z "$out" ] || { echo "    $mode: a short person turn was blocked: '$out'"; return 1; }
        expect done/-/-/-/d "$mode-end" || return 1
    done
}
# The auditor's other checks still run on that turn: its artifact audit blocks an unsurfaced result as before.
case_a_short_person_turn_is_still_audited_for_an_unsurfaced_result() {
    seed idle; W "$GENUINE"; rm -f "${SOT_COMM_HOME:?}/state/auditor-$NAME"
    local out
    out="$(STOP_LAM= PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"artifact","message":"badge /tmp/plot.png"}]}' \
        ITT "Write:::/tmp/plot.png" 'Here is the plot at /tmp/plot.png, does it look right?')"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason|startswith("Turn-end check: [artifact] badge /tmp/plot.png"))' >/dev/null \
        || { echo "    no artifact finding on a short person turn: '$out'"; return 1; }
}
# A machine-started turn with a `?` is told nothing about stamping blocked from prose. With the auditor on, the turn-end
# check relays the judge's finding whole and says only to do what it says or to end with an empty reply: where the
# question line goes is the judge's wording, which the next case pins in the words the judge is sent. With the
# auditor off or absent, the legacy reminder is the hook's own words and says the question line opens the closing block.
# An effort turn gets only the effort nudge.
case_no_turn_is_told_to_stamp_blocked_from_a_question_mark() {
    local out mode
    for mode in audit off absent; do
        seed idle; W "$RELAY"
        out="$(QTURN "$mode" 'Shall I merge it?')"
        [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block"' >/dev/null \
            || { echo "    machine/$mode: no block: '$out'"; return 1; }
        ! printf '%s' "$out" | jq -e '.reason | test("status[.]sh blocked|RESTATE|restate the exact")' >/dev/null 2>&1 \
            || { echo "    machine/$mode: told to stamp blocked: '$out'"; return 1; }
        # where the question line goes: the closing block opens with it, the context below; never "the last line"
        ! printf '%s' "$out" | jq -e '.reason | test("last line")' >/dev/null 2>&1 \
            || { echo "    machine/$mode: the question line is put last: '$out'"; return 1; }
        if [ "$mode" = audit ]; then
            printf '%s' "$out" | jq -e '.reason | startswith("Turn-end check: [question] the reply asks something. ")' >/dev/null \
                || { echo "    machine/audit: the finding is not relayed whole: '$out'"; return 1; }
        else
            printf '%s' "$out" | jq -e '.reason | contains("a closing block that opens with a SITREP-QUESTION: line")' >/dev/null \
                || { echo "    machine/$mode: the reminder does not say the question line opens the closing block: '$out'"; return 1; }
        fi
    done
    seed idle; W "$GENUINE"
    out="$(STOP_LAM= ITX 9 10 'Shall I merge it?')"
    [ -n "$out" ] && ! printf '%s' "$out" | jq -e '.reason | test("status[.]sh blocked|RESTATE|restate the exact")' >/dev/null 2>&1 \
        || { echo "    effort: no nudge, or told to stamp blocked: '$out'"; return 1; }
    # an effort that reached a decision that parks work is told to close with the question line, never with SITREP:
    printf '%s' "$out" | jq -e '.reason | contains("Parked on a decision: SITREP-QUESTION: <question> Irreversible: <what happens>. Options: (a) ...; (b) .... Recommend (a). Page: <absolute path>") and contains("Closed an effort: end with SITREP:.")' >/dev/null \
        || { echo "    the effort nudge does not send a decision to the question line with its clauses: '$out'"; return 1; }
}
# Every reminder path sends one short line, and a reason with nothing owed ends by saying to end with an empty reply, so
# the session adds no line of its own about why no block is owed (the charter's rule). Each path is driven through the
# hook with the helpers above; the bound is on the whole reason, with the relayed finding or measure in it.
REASON_BOUND=320
reason_is_one_short_line() {  # NAME OUT NOTHING-OWED
    local r
    printf '%s' "$2" | jq -e '.decision=="block"' >/dev/null || { echo "    $1: no block: '$2'"; return 1; }
    r="$(printf '%s' "$2" | jq -r '.reason')"
    case "$r" in *$'\n'*) echo "    $1: the reason has a newline: '$r'"; return 1 ;; esac
    [ "${#r}" -le "$REASON_BOUND" ] || { echo "    $1: ${#r} characters, over $REASON_BOUND: '$r'"; return 1; }
    [ "$3" = owed ] || case "$r" in *"end with an empty reply.") ;; *) echo "    $1: nothing is owed and the reason does not end with the empty-reply instruction: '$r'"; return 1 ;; esac
}
case_every_reminder_is_one_short_line_and_a_quiet_end_says_to_reply_empty() {
    local out
    seed idle; W "$RELAY"
    out="$(IT 'SITREP-QUESTION: which port?')"; reason_is_one_short_line "question shape" "$out" owed || return 1
    seed idle; W "$RELAY"
    out="$(IT "SITREP-QUESTION: $IRREV_QUESTION")"; reason_is_one_short_line "decision page" "$out" owed || return 1
    seed idle; W "$RELAY"
    out="$(IT 'SITREP-WAITING: rc.8 is ready, your go to cut it')"; reason_is_one_short_line "wait on the person" "$out" owed || return 1
    seed idle; W "$GENUINE"; "$ST" done "shipped it" >/dev/null
    out="$(STOP_LAM= IT 'all set.')"; reason_is_one_short_line "parked done" "$out" owed || return 1
    seed idle; W "$GENUINE"; "$ST" blocked "q?" >/dev/null
    out="$(STOP_LAM= ITP 'please keep going' 'I will ask now.')"; reason_is_one_short_line "parked blocked" "$out" owed || return 1
    seed idle; W "$GENUINE"
    out="$(STOP_LAM= ITX 10 60 'Fixed it; all green.')"; reason_is_one_short_line "long turn" "$out" quiet || return 1
    seed idle; W "$RELAY"; rm -f "${SOT_COMM_HOME:?}/state/auditor-$NAME"
    out="$(PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"artifact","message":"badge /tmp/brief4.md"}]}' \
        ITT "Write:::/tmp/brief4.md" $'SITREP: wrote the fourth brief\n\nThe plan is in /tmp/brief4.md.')"
    reason_is_one_short_line "marker turn audit" "$out" quiet || return 1
    seed idle; W "$RELAY"
    out="$(QTURN audit 'Shall I merge it?')"; reason_is_one_short_line "turn-end check" "$out" quiet || return 1
    seed idle; W "$RELAY"
    out="$(QTURN off 'Shall I merge it?')"; reason_is_one_short_line "question-mark reminder" "$out" quiet || return 1
}
# A caller's own SOT_AUDITOR_CHECKS passes through the Stop hook: a machine turn with a `?`, under a caller that
# selected only `artifact`, is not audited for a question. (A guard: the base passes the selection through too.)
case_a_callers_auditor_selection_passes_through_the_stop_hook() {
    local out
    seed idle; W "$RELAY"
    out="$(SOT_AUDITOR_CHECKS=artifact QTURN audit 'Shall I merge it?')"
    [ -z "$out" ] || { echo "    the caller's selection was replaced: '$out'"; return 1; }
    # a person's short turn takes only the question check out of the caller's selection: its artifact check still runs
    seed idle; W "$GENUINE"; rm -f "${SOT_COMM_HOME:?}/state/auditor-$NAME"
    out="$(STOP_LAM= SOT_AUDITOR_CHECKS=question,artifact PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"artifact","message":"badge /tmp/plot.png"}]}' \
        ITT "Write:::/tmp/plot.png" 'The plot is at /tmp/plot.png, which size do you want?')"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason|startswith("Turn-end check: [artifact] badge /tmp/plot.png"))' >/dev/null \
        || { echo "    the caller's artifact check did not run on a person's short turn: '$out'"; return 1; }
}
# The judge is sent no question check when the question check is off, and a question finding it returns anyway is
# dropped; where the question check is on, the words it is sent never say to stamp blocked.
case_the_auditor_sends_its_judge_no_stamp_blocked_words_and_forwards_no_question_finding() {
    local out sent="$WORK/judge-prompt.txt" bad='status[.]sh blocked|RESTATE|restate'
    seed idle; W "$GENUINE"; rm -f "${SOT_COMM_HOME:?}/state/auditor-$NAME" "$sent"
    out="$(STOP_LAM= PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_PROMPT="$sent" \
        SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"question","message":"stamp it"},{"kind":"artifact","message":"badge /tmp/plot.png"}]}' \
        ITT "Write:::/tmp/plot.png" 'The plot is at /tmp/plot.png, which size do you want?')"
    [ -s "$sent" ] || { echo "    the judge was never sent a prompt"; return 1; }
    case "$out" in *"[question]"*) echo "    a question finding was forwarded: '$out'"; return 1 ;; esac
    case "$out" in *"[artifact] badge /tmp/plot.png"*) ;; *) echo "    the artifact finding was dropped with it: '$out'"; return 1 ;; esac
    ! grep -qE '^- question:' "$sent" || { echo "    the judge was sent the question check"; return 1; }
    ! grep -qE '"kind":"[^"]*question' "$sent" || { echo "    the judge's schema lists question"; return 1; }
    ! grep -qE "$bad" "$sent" || { echo "    the judge was told to stamp blocked: $(grep -E "$bad" "$sent")"; return 1; }
    seed idle; W "$RELAY"; rm -f "${SOT_COMM_HOME:?}/state/auditor-$NAME" "$sent"
    out="$(SOT_TEST_CLAUDE_PROMPT="$sent" QTURN audit 'Shall I merge it?')"
    [ -s "$sent" ] || { echo "    the judge was sent nothing for a machine turn"; return 1; }
    grep -qE '^- question:' "$sent" && grep -q 'SITREP-QUESTION' "$sent" || { echo "    the question check words are not the closing line's"; return 1; }
    ! grep -qE "$bad" "$sent" || { echo "    the judge was told to stamp blocked: $(grep -E "$bad" "$sent")"; return 1; }
    # where the line goes: the closing block opens with it, never "the last line of its reply"
    grep -q 'closing block that opens with the' "$sent" && ! grep -q 'last line' "$sent" || { echo "    the judge is told the question line goes last"; return 1; }
}
# SOT_AUDITOR_SKIP is the hook's own: a caller's value never switches a check off. A marker turn's artifact check and an
# unmarked turn's both still run under a caller that exports SOT_AUDITOR_SKIP=artifact.
case_a_callers_skip_cannot_switch_off_the_artifact_check() {
    local out reply
    for reply in 'SITREP: made the plot at /tmp/plot.png' 'The plot is at /tmp/plot.png.'; do
        seed idle; W "$RELAY"; rm -f "${SOT_COMM_HOME:?}/state/auditor-$NAME"
        out="$(SOT_AUDITOR_SKIP=artifact PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"artifact","message":"badge /tmp/plot.png"}]}' \
            ITT "Write:::/tmp/plot.png" "$reply")"
        [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason|startswith("Turn-end check: [artifact] badge /tmp/plot.png"))' >/dev/null \
            || { echo "    a caller's skip switched off the artifact check for '$reply': '$out'"; return 1; }
    done
}
# One finding with a kind that is not a string is dropped; the findings beside it are kept.
case_a_malformed_finding_does_not_lose_its_siblings() {
    local out
    seed idle; W "$RELAY"; rm -f "${SOT_COMM_HOME:?}/state/auditor-$NAME"
    out="$(PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":["artifact"],"message":"x"},"junk",{"kind":"artifact","message":"badge /tmp/plot.png"}]}' \
        ITT "Write:::/tmp/plot.png" 'The plot is at /tmp/plot.png.')"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason|test("badge /tmp/plot.png"))' >/dev/null \
        || { echo "    the valid finding was lost with the malformed ones: '$out'"; return 1; }
}
# The rule's full text is in three places (the start line, the work-state reference and the root AGENTS.md); the kinds
# sentence is the same word for word in each, and in each exactly once.
case_the_kinds_sentence_is_the_same_in_the_three_full_statements() {
    local root="$HOOKS_DIR/../../.." f n
    local kinds="The kinds: a merge, a tag, a release, money, public text, a choice only your person's preference settles."
    for f in rust/backend/src/comm/cli/start.rs comm/adapters/claude/sot-comm/references/work-state.md AGENTS.md; do
        n="$(grep -oF "$kinds" "$root/$f" | wc -l | tr -d ' ')"
        [ "$n" = 1 ] || { echo "    $f holds the kinds sentence $n times"; return 1; }
    done
}
# The typed-prompt sentence and the sentence after it are in the same three places, word for word in each, exactly once,
# once the wrapped lines of AGENTS.md and the reference are joined.
case_the_typed_prompt_sentence_is_the_same_in_the_three_full_statements() {
    local root="$HOOKS_DIR/../../.." f n
    local typed="A prompt your person types leaves your open question standing, so when they type the answer instead of using the card, close that turn with a marker line or stamp a state, or the card stays. If what they typed was a side question and the turn closes with a marker line, close with the same question line again, since any other marker line ends the question."
    for f in rust/backend/src/comm/cli/start.rs comm/adapters/claude/sot-comm/references/work-state.md AGENTS.md; do
        n="$(tr '\n' ' ' < "$root/$f" | tr -s ' ' | grep -oF "$typed" | wc -l | tr -d ' ')"
        [ "$n" = 1 ] || { echo "    $f holds the typed-prompt sentence $n times"; return 1; }
    done
}
