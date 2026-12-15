# Part of ../test-status-floor.sh: new mail at the turn boundary, closing markers, effort against exchange.
# The permission hook must leave the caller's open input untouched when disabled.
case_codex_hook_input_and_stamps() {
    local mode="$1" d="$WORK/codex-hook-$1" rc rest expected
    mkdir -p "$d/bin"
    cat > "$d/bin/comm-status.sh" <<'RECORDER'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$SOT_COMM_HOME/calls"
RECORDER
    chmod +x "$d/bin/comm-status.sh"
    printf '{"tool_name":"fixture-tool"}\n' > "$d/input"
    exec 7< "$d/input"
    if [ "$mode" = unset ]; then
        env -u SOT_COMM_HOOKS SOT_COMM_HOME="$d" bash "$HOOKS_DIR/codex-status-blocked.sh" <&7 > "$d/out" 2> "$d/err"
    elif [ "$mode" = crlf ]; then
        # A native Windows jq ends each line with CR: the stamp must not carry it.
        mkdir -p "$d/crlf"
        printf '#!/usr/bin/env bash\n"%s" "$@" | sed "s/$/\\r/"\n' "$(command -v jq)" > "$d/crlf/jq"; chmod +x "$d/crlf/jq"
        PATH="$d/crlf:$PATH" SOT_COMM_HOME="$d" bash "$HOOKS_DIR/codex-status-blocked.sh" <&7 > "$d/out" 2> "$d/err"
    else
        SOT_COMM_HOOKS="$mode" SOT_COMM_HOME="$d" bash "$HOOKS_DIR/codex-status-blocked.sh" <&7 > "$d/out" 2> "$d/err"
    fi
    rc=$?; rest="$(cat <&7)"; exec 7<&-
    [ "$rc" -eq 0 ] && [ ! -s "$d/out" ] && [ ! -s "$d/err" ] || return 1
    if [ "$mode" = off ]; then
        [ "$rest" = '{"tool_name":"fixture-tool"}' ] || { echo "    off hook consumed caller input"; return 1; }
        [ ! -e "$d/calls" ] || { echo "    off hook called status"; return 1; }
    else
        expected='dialog codex permission request: fixture-tool'
        [ -z "$rest" ] && [ "$(cat "$d/calls")" = "$expected" ] || { echo "    $mode hook did not consume input and stamp the dialog"; return 1; }
    fi
}
case_codex_hook_off_without_home() {
    local rc
    env -u HOME -u SOT_COMM_HOME SOT_COMM_HOOKS=off bash "$HOOKS_DIR/codex-status-blocked.sh" < /dev/null > "$WORK/codex-no-home.out" 2> "$WORK/codex-no-home.err"
    rc=$?
    [ "$rc" -eq 0 ] && [ ! -s "$WORK/codex-no-home.err" ] || { echo "    off hook expanded HOME before standing down"; return 1; }
}
check "Codex off hook leaves input and status untouched" case_codex_hook_input_and_stamps off
check "Codex off hook exits before HOME expansion" case_codex_hook_off_without_home
check "Codex unset hook consumes input and stamps the dialog" case_codex_hook_input_and_stamps unset
check "Codex on hook consumes input and stamps the dialog" case_codex_hook_input_and_stamps on
check "Codex hook under a CRLF jq stamps no CR" case_codex_hook_input_and_stamps crlf

# ---- new mail at the turn boundary (2026-09-26) ----
# The inbox IS the delivery path, so a turn must not end while directed mail
# sits unread: the hook reads this handle's own inbox and blocks with "run
# comm-poll.sh". Three facts make that safe to do on every Stop -- it fires,
# it fires once per remainder (the messaging contract's tick rule), and a broadcast never fires it.
_mail_reset() {
    mkdir -p "$SOT_COMM_HOME/inbox" "$SOT_COMM_HOME/read" "$SOT_COMM_HOME/state"
    : > "$SOT_COMM_HOME/inbox/$NAME.jsonl"
    rm -f "${SOT_COMM_HOME:?}/read/$NAME.cursor" "${SOT_COMM_HOME:?}"/state/mail-*.tick
}
_mail_line() {  # TO [FROM] -> one inbox line, stamped now
    jq -nc --arg to "$1" --arg from "${2:-peer}" --arg ts "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
        '{from:$from,to:$to,repo:"r",msg:"look at this",ts:$ts}' >> "$SOT_COMM_HOME/inbox/$NAME.jsonl"
}
case_pending_mail_blocks_naming_comm_poll() {
    seed idle; _mail_reset; _mail_line "$NAME"
    local out; out="$(IT 'all done.')"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason|test("comm-poll"))' >/dev/null \
        || { echo "    no mail block: '$out'"; return 1; }
}
case_second_stop_in_the_same_turn_does_not_block_again() {
    seed idle; _mail_reset; _mail_line "$NAME"
    local first second
    first="$(IT 'all done.')"
    [ -n "$first" ] || { echo "    the first stop did not block at all"; return 1; }
    second="$(IT 'all done.')"
    [ -z "$second" ] || { echo "    blocked twice for the same pending mail: '$second'"; return 1; }
}
# A bounded poll prints part of a batch and moves the cursor over that part alone: the lines left over are announced once
# more, and a turn ends only when the poll has read them all.
case_a_partial_poll_leaves_the_turn_blocked_until_the_rest_is_read() {
    seed idle; _mail_reset; _mail_line "$NAME"; _mail_line "$NAME"; _mail_line "$NAME"
    local out
    [ -n "$(IT 'all done.')" ] || { echo "    the first stop did not block"; return 1; }
    printf '%s' "1" > "$SOT_COMM_HOME/read/$NAME.cursor"
    out="$(IT 'all done.')"
    [ -n "$out" ] || { echo "    two lines left unread after a partial poll, and the stop did not block"; return 1; }
    [ -z "$(IT 'all done.')" ] || { echo "    blocked twice for the same remainder"; return 1; }
    printf '%s' "3" > "$SOT_COMM_HOME/read/$NAME.cursor"
    out="$(IT 'all done.')"
    [ -z "$out" ] || { echo "    blocked with everything read: '$out'"; return 1; }
}
case_new_mail_after_a_full_read_is_announced_with_the_same_unread_count() {
    seed idle; _mail_reset; _mail_line "$NAME"
    [ -n "$(IT 'all done.')" ] || { echo "    the first stop did not block"; return 1; }
    printf '%s' "1" > "$SOT_COMM_HOME/read/$NAME.cursor"
    _mail_line "$NAME"
    [ -n "$(IT 'all done.')" ] || { echo "    new mail with the same unread count was not announced"; return 1; }
}
case_broadcast_only_inbox_never_blocks() {
    seed idle; _mail_reset; _mail_line ""
    local out; out="$(IT 'all done.')"
    [ -z "$out" ] || { echo "    a broadcast blocked the stop: '$out'"; return 1; }
}
case_self_echo_never_blocks() {
    seed idle; _mail_reset; _mail_line "$NAME" "$NAME"
    local out; out="$(IT 'all done.')"
    [ -z "$out" ] || { echo "    a self-echo frame blocked the stop: '$out'"; return 1; }
}
# H1, H2: the hook counts by the wake's rule (sotd comm unread), so a line the wake
# never wakes for never holds a turn: one addressed to another handle, or one
# whose `to` is not a string.
case_a_line_to_another_handle_never_blocks() {
    seed idle; _mail_reset; _mail_line "someone-else"
    local out; out="$(IT 'all done.')"
    [ -z "$out" ] || { echo "    a line to another handle blocked the stop: '$out'"; return 1; }
}
case_a_line_with_a_numeric_to_never_blocks() {
    seed idle; _mail_reset
    jq -nc '{from:"peer",to:5,repo:"r",msg:"look at this"}' >> "$SOT_COMM_HOME/inbox/$NAME.jsonl"
    local out; out="$(IT 'all done.')"
    [ -z "$out" ] || { echo "    a line with a numeric to blocked the stop: '$out'"; return 1; }
}
case_offset_cursor_covering_the_inbox_never_blocks() {
    seed idle; _mail_reset; _mail_line "$NAME"
    # The cursor is a LINE OFFSET: one line filed, one line read.
    printf '%s' "1" > "$SOT_COMM_HOME/read/$NAME.cursor"
    local out; out="$(IT 'all done.')"
    [ -z "$out" ] || { echo "    mail the cursor already covers blocked the stop: '$out'"; return 1; }
}
case_same_second_frame_is_still_announced() {
    seed idle; _mail_reset
    # TWO frames stamped in the SAME second, one of them read. A timestamp
    # cursor cannot tell them apart -- every comparison was strictly-greater, so
    # the second frame was announced to nobody while its sender was told it had
    # landed. The offset can: line 2 is pending.
    local ts="2026-01-01T00:00:00Z" i
    for i in 1 2; do
        jq -nc --arg to "$NAME" --arg ts "$ts" --arg m "frame $i" \
            '{from:"peer",to:$to,repo:"r",msg:$m,ts:$ts}' >> "$SOT_COMM_HOME/inbox/$NAME.jsonl"
    done
    printf '%s' "1" > "$SOT_COMM_HOME/read/$NAME.cursor"
    local out; out="$(IT 'all done.')"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason|test("comm-poll"))' >/dev/null \
        || { echo "    the same-second frame was never announced: '$out'"; return 1; }
}
case_torn_line_does_not_silence_pending_mail() {
    seed idle; _mail_reset
    # A partial append ahead of the real message. Slurping the inbox as JSON
    # failed outright on one of these, which read as "no mail" at every turn end
    # from then on -- a handle permanently deaf while senders printed success.
    printf '{"from":"peer","to":"%s","msg":"half a li\n' "$NAME" >> "$SOT_COMM_HOME/inbox/$NAME.jsonl"
    _mail_line "$NAME"
    local out; out="$(IT 'all done.')"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason|test("comm-poll"))' >/dev/null \
        || { echo "    a torn line silenced the announcement: '$out'"; return 1; }
}
case_offset_past_the_end_still_announces() {
    seed idle; _mail_reset; _mail_line "$NAME"
    # The inbox was cleared/truncated by hand; the cursor still names the longer
    # file's offset. Left alone, this handle is never told about mail again.
    printf '%s' "99" > "$SOT_COMM_HOME/read/$NAME.cursor"
    local out; out="$(IT 'all done.')"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block"' >/dev/null \
        || { echo "    a stale offset silenced the announcement: '$out'"; return 1; }
}
case_unwritable_tick_fails_open() {
    seed idle; _mail_reset; _mail_line "$NAME"
    # With no tick there is no bound, and a filesystem that refuses this write
    # refuses comm-poll.sh's cursor write too -- so a block here would return at
    # every turn end with nothing the session could do about it. Fail open.
    chmod 000 "$SOT_COMM_HOME/state" 2>/dev/null
    local out; out="$(IT 'all done.')"
    chmod 755 "$SOT_COMM_HOME/state" 2>/dev/null
    [ -z "$out" ] || { echo "    blocked with no way to record the bound: '$out'"; return 1; }
}
case_mail_older_than_the_cursor_never_blocks() {
    seed idle; _mail_reset
    jq -nc '{from:"peer",to:"'"$NAME"'",repo:"r",msg:"old",ts:"2020-01-01T00:00:00Z"}' \
        >> "$SOT_COMM_HOME/inbox/$NAME.jsonl"
    printf '%s' "2026-01-01T00:00:00Z" > "$SOT_COMM_HOME/read/$NAME.cursor"
    local out; out="$(IT 'all done.')"
    [ -z "$out" ] || { echo "    mail the cursor already covers blocked the stop: '$out'"; return 1; }
}

# ---- closing markers (2026-09-09): the marker line stamps the row ----
case_marker_done_stamps_blue_with_headline() {
    seed idle; W "$GENUINE"
    IT $'Some prose.\n\nSITREP: the docs failure is a silent unarmed proxy\n\nThe chain...' >/dev/null
    expect done/-/-/-/d state && [ "$(summ)" = "the docs failure is a silent unarmed proxy" ] || { echo "    summary '$(summ)'"; return 1; }
}
case_marker_question_stamps_red() {
    seed idle; W "$GENUINE"
    local question='which box did you press W on? Options: (a) this one; (b) another one. Recommend (a).'
    IT "**SITREP-QUESTION: $question**"$'\n\nContext...' >/dev/null
    expect blocked/-/q/-/- state && [ "$(summ)" = "$question" ] || { echo "    summary '$(summ)'"; return 1; }
}
# The shape refusal keeps every row fact (apart from the Stop mark). These
# cases observe the real hook and registry, including a correction or bounded
# continuation after the refusal; each catches the old unconditional stamp.
question_shape_block() {
    [ -n "$1" ] && printf '%s' "$1" | jq -e '.decision=="block" and (.reason | contains("SITREP-QUESTION: <question> Irreversible: <what happens>. Options: (a) ...; (b) .... Recommend (a). Page: <absolute path>"))' >/dev/null \
        || { echo "    no question-shape block: '$1'"; return 1; }
}
case_incomplete_question_marker_is_refused() {
    seed idle; W "$RELAY"
    local before out; before="$(row_all)"
    out="$(IT "SITREP-QUESTION: $1")"
    question_shape_block "$out" || return 1
    # the cause: the options and the recommendation are on the marker line itself, not in the body below it
    printf '%s' "$out" | jq -e '.reason | contains("needs, on that line itself, Options:")' >/dev/null \
        || { echo "    the shape hold does not say the options go on the marker line: '$out'"; return 1; }
    [ "$(row_all)" = "$before" ] || { echo "    the deficient marker changed the row"; return 1; }
}
hold_bare_question() {
    seed idle; W "$RELAY"
    LT_NEW 'please choose a port'
    LT_REPLY $'SITREP-QUESTION: which port?\n\nOptions: (a) 8080; (b) 8081. Recommend (a).'
    local before out; before="$(row_all)"
    out="$(LT_STOP)"
    question_shape_block "$out" || return 1
    [ "$(row_all)" = "$before" ] || { echo "    the bare marker changed the row"; return 1; }
    LT_BLOCKED "$out"
}
case_bare_question_marker_is_refused() {
    hold_bare_question || return 1
    expect working/machine/-/-/- unstamped
}
case_deficient_question_keeps_the_declared_question() {
    seed idle; W "$RELAY"; "$ST" blocked "$PORT_QUESTION" >/dev/null
    local before out; before="$(row_all)"
    out="$(IT 'SITREP-QUESTION: which port?')"
    question_shape_block "$out" || return 1
    [ "$(row_all)" = "$before" ] || { echo "    the full declaration was overwritten"; return 1; }
}
case_question_grammar_boundaries_are_refused() {
    local question
    for question in \
        'which port? Options: (a) 8080. Recommend (a). (b) 8081.' \
        'which port? Recommend (a). Options: (a) 8080; (b) 8081.' \
        'which port? Options: (a) 8080; (b) 8081. Recommended.' \
        'which port? Options: (a) 8080; (b) 8081. Page: /project/Recommend(a)' \
        'which port? Page: /project/Options:(a)(b) Recommend (a).' \
        'which port? Options: (a) 8080. Recommend (a). Options: (b) 8081.'; do
        case_incomplete_question_marker_is_refused "$question" || return 1
    done
}
case_corrected_question_stamps_the_whole_line() {
    local question out
    # The second is an older line: its retired Pane only: clause still passes and stamps whole.
    for question in "$PORT_QUESTION" \
        'Land it? Irreversible: the change is merged. Pane only: approve here. Options: (a) merge; (b) wait. Recommend (a). Page: /project/decision.html' \
        'which port? Page: /project/decision.html. Options: (a) 8080; (b) 8081. Recommended: b' \
        'which port? Options: (A) 8080; (B) 8081. Recommend: (B).' \
        'which port? Options: (a) 8080; (b) 8081. Recommend: 7; Recommended b'; do
        hold_bare_question || return 1
        out="$(LT_STOP true)"
        [ -z "$out" ] || { echo "    the continuation blocked: '$out'"; return 1; }
        W "$GENUINE"; LT_NEW 'please choose a port with the full question line'
        LT_REPLY "**SITREP-QUESTION: $question**"$'\n\nContext to answer cold.'
        out="$(LT_STOP)"
        [ -z "$out" ] || { echo "    the corrected marker blocked: '$out'"; return 1; }
        expect blocked/-/q/-/- stamped || return 1
        jq -e --arg n "$NAME" --arg q "$question" '.agents[$n] | .question == $q and .summary == $q' "$REGISTRY" >/dev/null \
            || { echo "    the complete question was not kept: '$(summ)'"; return 1; }
    done
}
case_bare_question_continuation_stamps() {
    hold_bare_question || return 1
    LT_REPLY 'SITREP-QUESTION: which port?'
    local out; out="$(LT_STOP true)"
    [ -z "$out" ] || { echo "    the continuation blocked: '$out'"; return 1; }
    expect blocked/-/q/-/- stamped && [ "$(summ)" = 'which port?' ]
}
# A question that owes a decision page (rows' question::page_owed: an Irreversible one with no Page:) is not stamped
# at a turn's first stop: the hook asks for the page and keeps the row; its continuation stamps the line as written.
IRREV_QUESTION='Merge it? Irreversible: main moves. Options: (a) merge; (b) wait. Recommend (a).'
case_a_question_owing_a_page_is_nudged_then_stamped() {
    seed idle; W "$RELAY"
    local before out; before="$(row_all)"
    out="$(IT "SITREP-QUESTION: $IRREV_QUESTION")"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason | contains("owes a decision page") and contains("/decision-page") and contains("Irreversible") and (contains("stamp discarded") | not))' >/dev/null \
        || { echo "    no page nudge: '$out'"; return 1; }
    [ "$(row_all)" = "$before" ] || { echo "    the nudged question changed the row"; return 1; }
    out="$(IT "SITREP-QUESTION: $IRREV_QUESTION" true)"
    [ -z "$out" ] || { echo "    the continuation blocked: '$out'"; return 1; }
    expect blocked/-/q/-/- stamped && [ "$(summ)" = "$IRREV_QUESTION" ] || { echo "    summary '$(summ)'"; return 1; }
}
# An explicit blocked stamp that owes a page is refused, rc 2, naming why and the fix; with its page it stamps.
case_a_blocked_stamp_owing_a_page_is_refused() {
    seed idle
    local q='Tag v9.9.9? Irreversible: the tag is published. Options: (a) tag; (b) wait. Recommend (a).'
    local before err rc=0; before="$(row_all)"
    err="$("$ST" blocked "$q" 2>&1 >/dev/null)" || rc=$?
    [ "$rc" = 2 ] || { echo "    rc $rc (want 2): '$err'"; return 1; }
    case "$err" in *"blocked refused:"*"/decision-page"*) ;; *) echo "    stderr: '$err'"; return 1 ;; esac
    case "$err" in *"needs its text"*) echo "    the refusal was named as missing text: '$err'"; return 1 ;; esac
    [ "$(row_all)" = "$before" ] || { echo "    the refused stamp changed the row"; return 1; }
    "$ST" blocked "$q Page: /project/decision.html" >/dev/null || { echo "    the stamp with its page failed"; return 1; }
    jq -e --arg n "$NAME" --arg q "$q Page: /project/decision.html" '.agents[$n].question == $q' "$REGISTRY" >/dev/null \
        || { echo "    the paged question was not kept: '$(row_all)'"; return 1; }
}
# A closing wait whose line addresses the person (rows' question::addresses_person) is not stamped at a turn's first
# stop: the hook nudges once, saying a wait names a job or a session and a decision that parks work is raised by ending the turn with a
# question line (never to stamp blocked); its continuation stamps it.
case_a_wait_on_the_person_is_nudged_then_stamped() {
    seed idle; W "$RELAY"
    local before out; before="$(row_all)"
    out="$(IT "SITREP-WAITING: rc.8 is ready, your go to cut it")"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason | contains("waits on your person") and contains("SITREP-QUESTION:"))' >/dev/null \
        || { echo "    no wait nudge: '$out'"; return 1; }
    # the nudge says what a wait names and what a decision that parks work is raised with, never to stamp blocked
    printf '%s' "$out" | jq -e '.reason | contains("SITREP-WAITING: for a job or a session") and (test("[Ss]tamp blocked|status[.]sh blocked|stamp discarded") | not)' >/dev/null \
        || { echo "    the wait nudge says to stamp blocked, or not what a wait names: '$out'"; return 1; }
    # it relays the refusal's phrase, and says how to close again in each of the three cases, each with a marker
    printf '%s' "$out" | jq -e '.reason | contains("(\"your\")") and contains("SITREP-WAITING: for a job or a session") and contains("SITREP-QUESTION: for a decision that parks work") and contains("SITREP: for anything else")' >/dev/null \
        || { echo "    the wait nudge does not name the phrase or the three ways to close: '$out'"; return 1; }
    [ "$(row_all)" = "$before" ] || { echo "    the nudged wait changed the row"; return 1; }
    out="$(IT "SITREP-WAITING: rc.8 is ready, your go to cut it" true)"
    [ -z "$out" ] || { echo "    the continuation blocked: '$out'"; return 1; }
    expect waiting/-/-/w/- stamped && [ "$(summ)" = "rc.8 is ready, your go to cut it" ] || { echo "    summary '$(summ)'"; return 1; }
}
# An explicit wait that addresses the person is refused, rc 2, naming why and the fix; one that names its job stamps.
case_an_explicit_wait_on_the_person_is_refused() {
    seed idle
    local before err rc=0; before="$(row_all)"
    err="$("$ST" waiting "your answer on the merge" 2>&1 >/dev/null)" || rc=$?
    [ "$rc" = 2 ] || { echo "    rc $rc (want 2): '$err'"; return 1; }
    case "$err" in *"waiting refused:"*"Options:"*) ;; *) echo "    stderr: '$err'"; return 1 ;; esac
    case "$err" in *"names the job or the session"*) ;; *) echo "    the refusal does not say what a wait names: '$err'"; return 1 ;; esac
    case "$err" in *[Ss]"tamp blocked"*|*"status.sh blocked"*) echo "    the refusal says to stamp blocked: '$err'"; return 1 ;; esac
    case "$err" in *"needs its text"*) echo "    the refusal was named as missing text: '$err'"; return 1 ;; esac
    [ "$(row_all)" = "$before" ] || { echo "    the refused stamp changed the row"; return 1; }
    "$ST" waiting "the local gate on the branch head" >/dev/null || { echo "    a wait on a job failed"; return 1; }
    expect waiting/-/-/w/- state || return 1
}
case_mail_outranks_the_question_shape_nudge() {
    hold_bare_question || return 1
    seed idle; W "$RELAY"; _mail_reset; _mail_line "$NAME"
    LT_NEW 'please choose a port'; LT_REPLY 'SITREP-QUESTION: which port?'
    local before out; before="$(row_all)"
    out="$(LT_STOP)"
    [ "$out" = "$MAIL_BLOCK" ] || { echo "    mail did not block first: '$out'"; return 1; }
    [ "$(row_all)" = "$before" ] || { echo "    the mail-blocked marker changed the row"; return 1; }
    poll_mail || return 1
}
case_marker_waiting_stamps_purple() {
    seed idle; W "$GENUINE"
    IT $'SITREP-WAITING:\n\nTwo FE peers, their launch argv; 15 min fallback.' >/dev/null
    expect waiting/-/-/w/- state && [ "$(summ)" = "Two FE peers, their launch argv; 15 min fallback." ] || { echo "    summary '$(summ)'"; return 1; }
}
case_marker_in_continuation_still_stamps() {
    seed idle; W "$GENUINE"; "$ST" blocked "q?" >/dev/null
    local out; out="$(IT "SITREP-QUESTION: $PORT_QUESTION" true)"
    [ -z "$out" ] || { echo "    unexpected output '$out'"; return 1; }
    expect blocked/-/q/-/- state && [ "$(summ)" = "$PORT_QUESTION" ]
}
# 2026-09-14 live incident: a long reply's closing SITREP-WAITING: line was
# missed and nudged as "no closing marker" -- the reply streamed across two
# assistant transcript records and only the LAST record was ever searched.
case_marker_split_across_assistant_records_still_stamps() {
    seed idle; W "$GENUINE"
    local out
    out="$(IT2 $'Some analysis of the failure...\n\nSITREP-WAITING: the suite is rerunning in the background' \
        'One more thing: will report back once it lands.')"
    [ -z "$out" ] || { echo "    unexpected nudge: '$out'"; return 1; }
    expect waiting/-/-/w/- state && [ "$(summ)" = "the suite is rerunning in the background" ] || { echo "    summary '$(summ)'"; return 1; }
}
case_marker_only_in_stop_payload_still_stamps() {
    seed idle; W "$GENUINE"
    local out
    out="$(ITL 'Working on it.' 'SITREP-WAITING: the build is running')"
    [ -z "$out" ] || { echo "    unexpected nudge: '$out'"; return 1; }
    expect waiting/-/-/w/- state && [ "$(summ)" = "the build is running" ] || { echo "    summary '$(summ)'"; return 1; }
}
case_parked_user_turn_blocked_without_marker_is_nudged_once() {
    seed idle; W "$GENUINE"; "$ST" blocked "q?" >/dev/null
    expect working/user/q/-/- pre-stop
    local out; out="$(STOP_LAM= IT 'I will ask now.')"
    question_shape_block "$out" || return 1
    expect working/user/q/-/- untouched || return 1
    out="$(IT 'still nothing' true)"
    [ -z "$out" ] || { echo "    re-nudged in continuation: '$out'"; return 1; }
    expect blocked/-/q/-/- end
}
case_parked_user_turn_done_without_marker_is_nudged_once() {
    seed idle; W "$GENUINE"; "$ST" done "shipped it" >/dev/null
    expect working/user/-/-/d pre-stop
    local out; out="$(STOP_LAM= IT 'all set.')"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason|test("SITREP: "))' >/dev/null || { echo "    no nudge: '$out'"; return 1; }
    expect working/user/-/-/d untouched || return 1
    out="$(IT 'still nothing' true)"
    [ -z "$out" ] || { echo "    re-nudged in continuation: '$out'"; return 1; }
    expect done/-/-/-/d end
}
case_parked_machine_turn_without_marker_is_not_nudged() {
    seed idle; W "$RELAY"; "$ST" blocked "q?" >/dev/null
    local out; out="$(IT 'ack received')"
    [ -z "$out" ] || { echo "    nudged a machine turn: '$out'"; return 1; }
    expect blocked/-/q/-/- end
}
# 2026-09-15: the prompt hook missed this wake entirely (a harness-injected
# machine message that never fired UserPromptSubmit) -- the registry still
# says floor=user from the earlier genuine prompt, but the transcript's own
# last prompt record is machine-shaped. The Stop hook must classify it
# itself: no nudge, and the registry's floor gets corrected too (so a later
# turn floors gray, not blue).
case_parked_row_with_missed_prompt_hook_is_not_nudged() {
    seed idle; W "$GENUINE"; "$ST" blocked "q?" >/dev/null
    local out
    out="$(ITP 'Another Claude session sent a message: <teammate-message teammate_id=x>report</teammate-message>' 'ack, noted.')"
    [ -z "$out" ] || { echo "    nudged despite a machine-shaped prompt record: '$out'"; return 1; }
    expect blocked/-/q/-/- end
}
# Same shape, but the transcript's last prompt record IS a genuine human
# prompt -- checks that ITP itself (unlike IT) doesn't accidentally suppress
# a real nudge.
case_parked_row_with_genuine_last_prompt_is_still_nudged() {
    seed idle; W "$GENUINE"; "$ST" blocked "q?" >/dev/null
    local out; out="$(STOP_LAM= ITP 'please keep going' 'I will ask now.')"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason|contains("Close with a block that opens with: SITREP-QUESTION: ") and contains(", then the context to answer it cold below it."))' >/dev/null || { echo "    no nudge: '$out'"; return 1; }
    expect working/user/q/-/- end
}
case_plain_user_turn_without_marker_floors_blue_unnudged() {
    seed idle; W "$GENUINE"
    local out; out="$(IT 'It is 14:00.')"
    [ -z "$out" ] || { echo "    nudged a plain answer: '$out'"; return 1; }
    expect done/-/-/-/d end
}

# ---- effort vs exchange (2026-09-10): a long green turn is asked once ----
# The stager follows comm/bin-folders.txt, including extensionless commands.
# Inspect jq and its two shell wrappers. Join continued option lines first.
jq16_names() {
    perl -0777 -ne '
        BEGIN { $kw = qr/(?:and|as|break|catch|def|elif|else|end|foreach|if|import|include|label|module|or|reduce|then|try)\b/ }
        sub reject { print "$ARGV: reserved jq 1.6 variable $_[0]\n"; $bad = 1 }
        if ($ARGV =~ /\.jq$/) { reject($1) if /\$($kw)/; next }
        s/^[ \t]*\#[^\n]*//mg;
        s/\\\r?\n/ /g;
        while (/(?:^|[\s\$(|;&])(?:jq|sot_jq|jqget)[ \t]+((?:[^\x27"\n]++|"[^"\n]*"|\x27[^\x27]*\x27)*)/g) {
            my $args = $1;
            reject($1) if $args =~ /--(?:arg|argjson|slurpfile|rawfile|argfile)\s+["\x27]?($kw)/;
            reject($1) if $args =~ /\\\$($kw)/;
            while ($args =~ /\x27([^\x27]*)\x27|"([^"\n]*)"/g) {
                my $literal = $1;
                reject($1) if defined $literal && $literal =~ /\$($kw)/;
            }
        }
        END { exit($bad ? 1 : 0) }
    ' "$@"
}
case_jq16_keywords() {
    local probe="$WORK/keyword-probe" out rc=0
    cat > "$probe" <<'JQ_PROBE'
sot_jq -n --arg v 'data' \
    '1 as $end | $v'
jqget '$then'
jq -n --argjson if 0 '.'
JQ_PROBE
    out="$(jq16_names "$probe")" || rc=$?
    [ "$rc" -eq 1 ] && [ "$out" = "$probe: reserved jq 1.6 variable end
$probe: reserved jq 1.6 variable then
$probe: reserved jq 1.6 variable if" ] || { echo "    scanner probe failed: $out"; return 1; }
    jq16_names "$SCRIPTS_DIR"/*
}
# Synthetic Codex rollout. The older turn, outputs, and command-completion events
# must not inflate the number of calls made by the model in the current turn.
codex_rollout() {  # TOOLS SECONDS
    jq -nc --argjson calls "$1" --argjson secs "$2" '
        def record($s; $type; $p): {timestamp: ((1760000000+$s)|todate|sub("Z$";".125Z")), type:$type, payload:$p};
        def start($s; $id): record($s; "event_msg"; {type:"task_started",turn_id:$id,started_at:(1760000000+$s)});
        start(-3600; "older"), record(-1; "response_item"; {type:"function_call", call_id:"old"}),
        start(0; "current"), record(0; "turn_context"; {turn_id:"current"}),
        (range($calls) as $i | (if $i%2==0 then "function_call" else "custom_tool_call" end) as $kind
         | record(1; "response_item"; {type:$kind,call_id:($i|tostring)}),
           record(1; "event_msg"; {type:"item_completed",turn_id:"current",item:{type:"CommandExecution"}}),
           record(1; "response_item"; {type:($kind+"_output"),call_id:($i|tostring)})),
        record($secs; "response_item"; {type:"message",role:"assistant",phase:"final_answer",content:[]})' > "$WORK/codex.jsonl"
}
codex_stop() {  # TRANSCRIPT FINAL-TEXT [ACTIVE]
    printf '%s' "$1" | jq -Rsc --arg text "$2" --argjson active "${3:-false}" '{
        transcript_path:(if .=="" then null else . end), session_id:"session", turn_id:"current",
        last_assistant_message:$text, stop_hook_active:$active, hook_event_name:"Stop"}' | bash "$HOOKS_DIR/comm-status-idle.sh"
}
case_codex_effort() {  # TOOLS SECONDS [EXPECTED REASON PREFIX]
    local out tr="$WORK/codex.jsonl"
    seed idle; W "$GENUINE"; codex_rollout "$1" "$2" || return 1
    out="$(codex_stop "$tr" "")" || return 1
    if [ -n "${3:-}" ]; then
        printf '%s' "$out" | jq -e --arg prefix "$3" '.decision=="block" and (.reason|startswith($prefix))' >/dev/null &&
            expect working/user/-/-/- held || { echo "    wrong effort block: $out"; return 1; }
        out="$(codex_stop "$tr" "" true)" || return 1
    fi
    [ -z "$out" ] && expect done/-/-/-/d end || { echo "    unexpected hold: $out"; return 1; }
}
case_unknown_effort() {  # TRANSCRIPT CONDITION
    local tr="$WORK/unknown.jsonl" out
    seed idle; W "$GENUINE"; _mail_reset
    case "$1" in
        missing) rm -f "$tr" ;;
        null) tr="" ;;
        empty) : > "$tr" ;;
        malformed) printf '{\n' > "$tr" ;;
        other) printf '{"type":"unrecognized"}\n' > "$tr" ;;
        stale) codex_rollout 10 600 && sed 's/"current"/"older"/g' "$WORK/codex.jsonl" > "$tr" || return 1 ;;
    esac
    out="$(codex_stop "$tr" "")" || return 1
    [ -z "$out" ] && expect done/-/-/-/d end || { echo "    unknown effort held: $out"; return 1; }
    seed idle; W "$GENUINE"; _mail_line "$NAME"
    out="$(codex_stop "$tr" "SITREP: Complete")" || return 1
    printf '%s' "$out" | jq -e '.decision=="block" and (.reason|contains("comm-poll"))' >/dev/null &&
        expect working/user/-/-/- mail-first || return 1
    printf '1' > "$SOT_COMM_HOME/read/$NAME.cursor"
    out="$(codex_stop "$tr" "SITREP: Complete" true)" || return 1
    [ -z "$out" ] && expect done/-/-/-/d marked && [ "$(summ)" = Complete ]
}
case_codex_tail_without_boundary() {  # conflicting-id or missing-id
    local tr="$WORK/codex.jsonl" out
    seed idle; W "$GENUINE"; codex_rollout 1000 361 || return 1
    if [ "$1" = conflicting-id ]; then
        printf '%s\n' '{"type":"event_msg","payload":{"type":"item_completed","turn_id":"older"}}' >> "$tr"
        out="$(codex_stop "$tr" "")" || return 1
    else
        out="$(jq -nc --arg p "$tr" '{transcript_path:$p,last_assistant_message:""}' | bash "$HOOKS_DIR/comm-status-idle.sh")" || return 1
    fi
    [ -z "$out" ] && expect done/-/-/-/d end || { echo "    unexpected hold: $out"; return 1; }
}
case_claude_without_turn_boundary() {  # RECORDS [codex]
    local tr="$WORK/claude-tail.jsonl" out
    seed idle; W "$GENUINE"
    jq -nc --argjson n "$1" 'range($n) | {type:"assistant",timestamp:((1760000000+.)|todate),
        message:{content:[{type:"tool_use"}]}}' > "$tr" || return 1
    if [ "${2:-}" = codex ]; then out="$(codex_stop "$tr" "")" || return 1
    else out="$(jq -nc --arg p "$tr" '{transcript_path:$p}' | bash "$HOOKS_DIR/comm-status-idle.sh")" || return 1; fi
    [ -z "$out" ] && expect done/-/-/-/d end || { echo "    missing prompt produced a hold: $out"; return 1; }
}
case_partial_call_count() {  # codex, claude-block, or claude-message
    local tr="$WORK/partial.jsonl" out
    seed idle; W "$GENUINE"
    if [ "$1" = codex ]; then
        codex_rollout 9 61 || return 1
        jq -c 'if .payload.type=="message" then .payload.type=42 else . end' "$WORK/codex.jsonl" > "$tr" || return 1
        out="$(codex_stop "$tr" "")" || return 1
    else
        jq -nc --arg shape "$1" '{type:"user",timestamp:"2026-01-01T00:00:00Z",message:{content:"go"}},
            (([range(9)|{type:"tool_use"}]) as $calls
             | (if $shape=="claude-block" then {content:($calls+[42])} else {content:$calls}, 42 end)
             | {type:"assistant",timestamp:"2026-01-01T00:01:01Z",message:.})' > "$tr" || return 1
        out="$(jq -nc --arg p "$tr" '{transcript_path:$p}' | bash "$HOOKS_DIR/comm-status-idle.sh")" || return 1
    fi
    effort_message "$out" "at least 9 tool calls over at least 1 min"
}
case_claude_measurement() {  # NUMBER-OF-CALLS START-TIMESTAMP END-TIMESTAMP EXPECTED-MEASURE [UNREADABLE]
    local tr="$WORK/claude-measured.jsonl" out
    seed idle; W "$GENUINE"
    jq -nc --argjson n "$1" --arg t0 "$2" --arg t1 "$3" --argjson unreadable "${5:-false}" '
        {type:"user", timestamp:$t0, message:{content:"go"}},
        (range($n) | {type:"assistant", timestamp:$t1, message:{content:[{type:"tool_use"}]}}),
        (select($unreadable) | {type:"assistant", timestamp:$t1, message:{content:null}})' > "$tr" || return 1
    out="$(printf '%s' "$tr" | jq -Rsc '{transcript_path:.}' | bash "$HOOKS_DIR/comm-status-idle.sh" 2>&1)" || return 1
    if [ -z "$4" ]; then
        [ -z "$out" ] && expect done/-/-/-/d end || { echo "    unexpected output: $out"; return 1; }
    else
        effort_message "$out" "$4"
    fi
}
effort_message() {
    [ -n "$1" ] && printf '%s' "$1" | jq -e --arg m "$2" '
        .decision=="block" and (.reason|startswith("Long turn (" + $m + "), no closing line."))' >/dev/null &&
        expect working/user/-/-/- held || { echo "    expected '$2', got '$1'"; return 1; }
}
case_full_tail() {  # AGENT
    local tr="$WORK/long.jsonl" out
    seed idle; W "$GENUINE"
    if [ "$1" = codex ]; then
        codex_rollout 1000 361 || return 1
        printf '%s\n' '{"type":"response_item","payload":{"type":"reasoning"}}' >> "$WORK/codex.jsonl"
        out="$(codex_stop "$WORK/codex.jsonl" "")"
        effort_message "$out" "at least 999 tool calls over at least 6 min"
    else
        jq -nc '{type:"user",message:{content:"go"}},
            (range(3002) as $i | {type:"assistant", timestamp:(if $i==3000 then "2026-01-01T00:06:00.125Z"
                 elif $i==3001 then null else "2026-01-01T00:00:00.125Z" end), message:{content:[{type:"tool_use"}]}})' > "$tr" || return 1
        out="$(printf '%s' "$tr" | jq -Rsc '{transcript_path:.}' | bash "$HOOKS_DIR/comm-status-idle.sh")"
        effort_message "$out" "at least 3000 tool calls over at least 6 min"
    fi
}
case_quiet_full_tail() {
    local tr="$WORK/quiet-tail.jsonl" out
    seed idle; W "$GENUINE"
    jq -nc --arg agent "$1" '
        (if $agent=="codex" then {type:"event_msg",payload:{type:"task_started",turn_id:"current"}}
         else {type:"user",message:{content:"go"}} end),
        (range(3000) as $i
         | (if $agent=="codex" then {type:"event_msg",payload:{type:"item_completed",turn_id:"current",item:{type:"Reasoning"}}}
            else {type:"progress"} end)
         + {timestamp:(if $i==2999 then "2026-01-01T00:05:00.625Z" else "2026-01-01T00:00:00.625Z" end)})' > "$tr" || return 1
    if [ "$1" = codex ]; then out="$(codex_stop "$tr" "")"
    else out="$(printf '%s' "$tr" | jq -Rsc '{transcript_path:.}' | bash "$HOOKS_DIR/comm-status-idle.sh")"; fi
    effort_message "$out" "at least 0 tool calls over at least 5 min"
}
case_codex_skips_claude_slice() {
    local tr="$WORK/wrong-shape.jsonl" out
    seed idle; W "$GENUINE"
    printf '%s\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"SITREP-WAITING: prior job"}]}}' > "$tr"
    out="$(codex_stop "$tr" "")"
    [ -z "$out" ] && expect done/-/-/-/d end
}
case_effort_user_turn_without_marker_gets_one_soft_nudge() {
    seed idle; W "$GENUINE"
    local out; out="$(STOP_LAM= ITX 10 60 'Fixed it; all green.')"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block" and (.reason|contains("Closed an effort: end with SITREP:.")) and (.reason|contains("A step in a conversation: end with an empty reply."))' >/dev/null || { echo "    no soft nudge: '$out'"; return 1; }
    expect working/user/-/-/- untouched || return 1
    out="$(ITX 10 60 'That was a step in our exchange.' true)"
    [ -z "$out" ] || { echo "    re-nudged in continuation: '$out'"; return 1; }
    expect done/-/-/-/d end
}
case_long_quiet_user_turn_is_an_effort_by_duration() {
    seed idle; W "$GENUINE"
    local out; out="$(STOP_LAM= ITX 1 400 'Done after a long build.')"
    [ -n "$out" ] && printf '%s' "$out" | jq -e '.decision=="block"' >/dev/null || { echo "    no nudge: '$out'"; return 1; }
}
case_short_exchange_turn_is_never_nudged() {
    seed idle; W "$GENUINE"
    local out; out="$(STOP_LAM= ITX 3 40 'Changed the label as you asked.')"
    [ -z "$out" ] || { echo "    nudged an exchange step: '$out'"; return 1; }
    expect done/-/-/-/d end
}
case_effort_machine_turn_is_not_nudged() {
    seed idle; W "$RELAY"
    local out; out="$(ITX 10 60 'peer handled')"
    [ -z "$out" ] || { echo "    nudged a machine turn: '$out'"; return 1; }
}
case_marker_variants_bold_after_and_heading_still_stamp() {
    seed idle; W "$GENUINE"
    IT $'**SITREP-WAITING**: the checks are rerunning\n\nOne job...' >/dev/null
    expect waiting/-/-/w/- bold-after && [ "$(summ)" = "the checks are rerunning" ] || { echo "    summary '$(summ)'"; return 1; }
    seed idle; W "$GENUINE"
    IT $'## SITREP: the loop is built\n\nThe chain...' >/dev/null
    expect done/-/-/-/d heading && [ "$(summ)" = "the loop is built" ] || { echo "    summary '$(summ)'"; return 1; }
}
case_turn_with_a_block_is_never_nudged_twice() {
    seed idle; W "$GENUINE"
    local out; out="$(STOP_LAM= ITX 12 600 $'SITREP-WAITING: the suite is running in `bg`\n\n- a bullet')"
    [ -z "$out" ] || { echo "    nudged a turn that had its block: '$out'"; return 1; }
    expect waiting/-/-/w/- stamped
}

# ---- a typed turn with a visible reply is sent back for nothing but mail (2026-12-15) ----
# The visible reply is the text the person sees last: the Stop payload's last_assistant_message when the payload has the
# key as a string (an empty or whitespace-only one is no reply, whatever earlier records held), else the last assistant
# text of the turn's slice. Every other send-back is skipped on a typed turn with one; a machine-started turn and a typed
# turn that ended with no visible reply keep them all (the cases above and the ones below). TYPED_LONG TOOLS SECS
# LAST-TEXT writes a transcript of a typed turn that made TOOLS calls over SECS seconds and ends in the visible text
# 'Fixed it.' and then LAST-TEXT, as a streaming harness can write them; the payload carries no message unless STOP_LAM is set.
TYPED_LONG() {
    local tr="$WORK/transcript.jsonl" i
    { jq -nc '{type:"user",timestamp:"2026-09-10T12:00:00.000Z",message:{content:"go"}}'
      for ((i=0; i<$1; i++)); do
        jq -nc --arg i "$i" '{type:"assistant",timestamp:"2026-09-10T12:00:01.000Z",message:{content:[{type:"tool_use",id:("t"+$i),name:"Bash",input:{command:"ls"}}]}}'
        jq -nc --arg i "$i" '{type:"user",message:{content:[{type:"tool_result",tool_use_id:("t"+$i),content:"ok"}]}}'
      done
      jq -nc --argjson s "$2" '{type:"assistant",timestamp:(("2026-09-10T12:00:00Z"|fromdateiso8601)+$s|todate),message:{content:[{type:"text",text:"Fixed it."}]}}'
      jq -nc --arg t "$3" --argjson s "$2" '{type:"assistant",timestamp:(("2026-09-10T12:00:00Z"|fromdateiso8601)+$s|todate),message:{content:[{type:"text",text:$t}]}}'; } > "$tr"
    jq -nc --arg p "$tr" '{transcript_path:$p, stop_hook_active:false}' | stop_lam | bash "$HOOKS_DIR/comm-status-idle.sh"
}
case_a_typed_turn_over_the_effort_line_with_a_visible_reply_is_not_sent_back() {
    local out
    seed idle; W "$GENUINE"
    out="$(ITX 10 60 'Fixed it; all green.')"
    [ -z "$out" ] || { echo "    tool calls: '$out'"; return 1; }
    expect done/-/-/-/d tools || return 1
    seed idle; W "$GENUINE"
    out="$(ITX 1 400 'Done after a long build.')"
    [ -z "$out" ] || { echo "    seconds: '$out'"; return 1; }
    expect done/-/-/-/d secs || return 1
    seed idle; W "$GENUINE"; codex_rollout 10 600 || return 1
    out="$(codex_stop "$WORK/codex.jsonl" "Finished.")"
    [ -z "$out" ] || { echo "    a Codex turn: '$out'"; return 1; }
    expect done/-/-/-/d codex
}
# The parked-row nudge, the question-mark reminder and the auditor's findings (a result never shown, a background job
# armed with no wait) are skipped on such a turn too, with the auditor's stub judge finding something in each.
case_a_typed_turn_with_a_visible_reply_gets_no_reminder_or_audit_finding() {
    local out
    seed idle; W "$GENUINE"; "$ST" done "shipped it" >/dev/null
    out="$(IT 'all set.')"
    [ -z "$out" ] || { echo "    the parked-done nudge: '$out'"; return 1; }
    seed idle; W "$GENUINE"; "$ST" blocked "q?" >/dev/null
    out="$(IT 'I will ask now.')"
    [ -z "$out" ] || { echo "    the parked-blocked nudge: '$out'"; return 1; }
    expect blocked/-/q/-/- parked-end || return 1
    seed idle; W "$GENUINE"
    out="$(SOT_TURN_AUDITOR=0 IT 'Which port do you want, 8080 or 8081?')"
    [ -z "$out" ] || { echo "    the question-mark reminder: '$out'"; return 1; }
    seed idle; W "$GENUINE"; rm -f "${SOT_COMM_HOME:?}/state/auditor-$NAME"
    out="$(PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"artifact","message":"badge /tmp/plot.png"},{"kind":"question","message":"which port"}]}' \
        ITT "Write:::/tmp/plot.png" 'The plot is at /tmp/plot.png, which size do you want?')"
    [ -z "$out" ] || { echo "    the auditor's findings: '$out'"; return 1; }
    expect done/-/-/-/d end
}
# A marker still stamps its line on such a turn, as a stop-hook continuation does: a question with no options, a question
# that owes a decision page and a wait that addresses the person are stamped as written, and the artifact audit is not run.
case_a_typed_marker_turn_stamps_its_line_as_written_and_is_not_held() {
    local out
    seed idle; W "$GENUINE"
    out="$(IT "SITREP-QUESTION: $IRREV_QUESTION")"
    [ -z "$out" ] || { echo "    a question owing a page: '$out'"; return 1; }
    expect blocked/-/q/-/- page && [ "$(summ)" = "$IRREV_QUESTION" ] || { echo "    summary '$(summ)'"; return 1; }
    seed idle; W "$GENUINE"
    out="$(IT 'SITREP-QUESTION: which port?')"
    [ -z "$out" ] || { echo "    an incomplete question: '$out'"; return 1; }
    expect blocked/-/q/-/- shape && [ "$(summ)" = 'which port?' ] || { echo "    summary '$(summ)'"; return 1; }
    seed idle; W "$GENUINE"
    out="$(IT 'SITREP-WAITING: rc.8 is ready, your go to cut it')"
    [ -z "$out" ] || { echo "    a wait on the person: '$out'"; return 1; }
    expect waiting/-/-/w/- wait && [ "$(summ)" = 'rc.8 is ready, your go to cut it' ] || { echo "    summary '$(summ)'"; return 1; }
    seed idle; W "$GENUINE"; rm -f "${SOT_COMM_HOME:?}/state/auditor-$NAME"
    out="$(PATH="$CLAUDE_STUB_DIR:$PATH" SOT_TEST_CLAUDE_FINDINGS='{"findings":[{"kind":"artifact","message":"badge /tmp/brief.md"}]}' \
        ITT "Write:::/tmp/brief.md" $'SITREP: wrote the design brief\n\nThe plan is in /tmp/brief.md.')"
    [ -z "$out" ] || { echo "    the artifact audit: '$out'"; return 1; }
    expect done/-/-/-/d audit
}
# What counts as visible, pinned: the payload's message wins over the transcript when it is a string, so an empty or
# whitespace-only one is no reply even with visible text earlier in the turn, and a visible one is a reply even when the
# transcript ends in whitespace; with no message in the payload the transcript's last assistant text decides.
case_the_visible_reply_is_the_payloads_message_else_the_transcripts_last_text() {
    local out
    seed idle; W "$GENUINE"
    out="$(STOP_LAM= ITX 10 60 'Fixed it; all green.')"
    printf '%s' "$out" | jq -e '.decision=="block" and (.reason|startswith("Long turn"))' >/dev/null \
        || { echo "    an empty message: '$out'"; return 1; }
    seed idle; W "$GENUINE"
    out="$(STOP_LAM=$' \n\t ' ITX 10 60 'Fixed it; all green.')"
    printf '%s' "$out" | jq -e '.decision=="block" and (.reason|startswith("Long turn"))' >/dev/null \
        || { echo "    a whitespace-only message: '$out'"; return 1; }
    seed idle; W "$GENUINE"
    out="$(STOP_LAM='Done.' TYPED_LONG 10 60 '  ')"
    [ -z "$out" ] || { echo "    a visible message over a blank transcript end: '$out'"; return 1; }
    seed idle; W "$GENUINE"
    out="$(TYPED_LONG 10 60 $' \n ')"
    printf '%s' "$out" | jq -e '.decision=="block" and (.reason|startswith("Long turn"))' >/dev/null \
        || { echo "    no message and a blank last text: '$out'"; return 1; }
    seed idle; W "$GENUINE"
    out="$(TYPED_LONG 10 60 'Closing words.')"
    [ -z "$out" ] || { echo "    no message and a visible last text: '$out'"; return 1; }
}
# A typed turn that ends with no visible reply keeps the long-turn nudge and the parked-row nudge.
case_a_typed_turn_ending_with_an_empty_reply_over_the_effort_line_is_nudged() {
    local out
    seed idle; W "$GENUINE"
    out="$(STOP_LAM= ITX 10 60 'Fixed it; all green.')"
    printf '%s' "$out" | jq -e '.decision=="block" and (.reason|contains("Closed an effort: end with SITREP:."))' >/dev/null \
        || { echo "    no long-turn nudge: '$out'"; return 1; }
    expect working/user/-/-/- held || return 1
    seed idle; W "$GENUINE"; "$ST" done "shipped it" >/dev/null
    out="$(STOP_LAM= IT 'all set.')"
    printf '%s' "$out" | jq -e '.decision=="block" and (.reason|test("SITREP: "))' >/dev/null \
        || { echo "    no parked-row nudge: '$out'"; return 1; }
}
# Unread mail still blocks a typed turn with a visible reply, once, as before.
case_a_typed_turn_with_a_visible_reply_and_unread_mail_is_held_for_the_mail() {
    seed idle; W "$GENUINE"; _mail_reset; _mail_line "$NAME"
    local out; out="$(ITX 10 60 'Fixed it; all green.')"
    [ "$out" = "$MAIL_BLOCK" ] || { echo "    no mail block: '$out'"; return 1; }
    expect working/user/-/-/- held || return 1
    poll_mail || return 1
    out="$(ITX 10 60 'Fixed it; all green.' true)"
    [ -z "$out" ] || { echo "    the turn end after the poll blocked: '$out'"; return 1; }
    expect done/-/-/-/d end
}
