#!/usr/bin/env bash
# test-sot-fe-widget.sh: hermetic suite for `sot-fe widget`. A session shows how a job is going with ONE `session.widget`:
# `value`, `progress`, `series` or `clear`, for the row it runs in ($SOT_WORKSPACE_ID, the request's one name). The verb
# prints nothing and exits 0 whenever its arguments were well formed, also when no widget was kept (an older daemon, a
# refusal, no answer, no session row), and then says why in one line on standard error; it exits 2 with the usage for
# arguments it cannot read and sends nothing. It never sends a request twice: a series adds its points to the one before.
#
# No real daemon: a STUB unix-socket daemon (the harness of test-sot-fe-shown.sh) answers `session.widget` with a canned
# reply and logs every request line, so each case can count and read what was sent. Never touches a real ~/.sot-comm (a
# temp $SOT_COMM_HOME) or any real daemon socket.
#
# Usage: agents/tests/test-sot-fe-widget.sh
# Exit: 0 if every case PASSes, 1 if any FAILs.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-home-guard.sh" || exit 2   # never the live comm home
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-wait.sh" || exit 2

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

WORK="$(mktemp -d "${TMPDIR:-/tmp}/sot-fe-widget-test-XXXXXX")"
if [ -z "$WORK" ] || [ ! -d "$WORK" ]; then
    echo "FATAL: mktemp did not produce a usable work directory (got: '$WORK')" >&2
    exit 1
fi

export SOT_COMM_HOME="$WORK/home"
guard_fresh_home "$WORK"; guard_refuse_live_home "$SOT_COMM_HOME"
SCRIPTS_DIR="$(guard_stage_bin "$WORK")" || exit 2
export SOTD_BIN="$(guard_bridge_stub "$WORK/bridge")"
[ -x "$SOTD_BIN" ] || exit 2
SOT_FE="$SCRIPTS_DIR/sot-fe"
mkdir -p "$SOT_COMM_HOME"

STUB_NC_PID=""
STUB_WATCHER_PID=""
cleanup() {
    end_group "$STUB_WATCHER_PID"
    end_group "$STUB_NC_PID"
    { exec 3>&-; } 2>/dev/null || true
    rm -rf "${WORK:?}"
}
trap cleanup EXIT

PASS=0
FAIL=0
SKIP=0

# check DESC FN: FN prints diagnostics and returns 0 = pass, 2 = SKIP, anything else = fail.
check() {
    local desc="$1" fn="$2"
    local rc
    "$fn"
    rc=$?
    case "$rc" in
        0) echo "PASS: $desc"; PASS=$((PASS + 1)) ;;
        2) echo "SKIP: $desc"; SKIP=$((SKIP + 1)) ;;
        *) echo "FAIL: $desc"; FAIL=$((FAIL + 1)) ;;
    esac
}

contains() { case "$1" in *"$2"*) return 0 ;; *) return 1 ;; esac; }

# --- the stub daemon (see test-sot-fe-restart.sh for how it works) ------------------------------------------------
declare -A STAGED_REPLY
stage_reply() {
    STAGED_REPLY["$1"]="$2"
}

SOCK=""
STUBN=0
start_stub_daemon() {
    STUBN=$((STUBN + 1))
    SOCK="$WORK/stub-$STUBN.sock"
    local fifo="$WORK/resp-$STUBN.fifo"
    local reqlog="$WORK/req-$STUBN.log"
    local repliesdir="$WORK/replies-$STUBN"
    mkfifo "$fifo"
    : > "$reqlog"
    mkdir -p "$repliesdir"

    local op
    for op in "${!STAGED_REPLY[@]}"; do
        printf '%s' "${STAGED_REPLY[$op]}" > "$repliesdir/$op.json"
    done

    exec 3<>"$fifo"
    trap - EXIT; set -m   # each step leads a process group of its own, which end_group (lib-wait.sh) ends whole
    nc -klU "$SOCK" < "$fifo" >> "$reqlog" &
    STUB_NC_PID=$!

    ( tail -n +1 -F "$reqlog" 2>/dev/null | while IFS= read -r line; do
        op="$(printf '%s' "$line" | jq -r '.op // empty' 2>/dev/null)"
        replyfile="$repliesdir/$op.json"
        [ -n "$op" ] && [ -f "$replyfile" ] && printf '%s\n' "$(cat "$replyfile")" >&3
    done ) &
    STUB_WATCHER_PID=$!
    set +m; trap cleanup EXIT

    await test -S "$SOCK" || echo "stub daemon socket never appeared: $SOCK" >&2
}

stop_stub_daemon() {
    end_group "$STUB_WATCHER_PID"
    end_group "$STUB_NC_PID"
    { exec 3>&-; } 2>/dev/null || true
    STUB_NC_PID=""
    STUB_WATCHER_PID=""
    STAGED_REPLY=()
}

# --- helpers ---------------------------------------------------------------

# run_widget ENVSPEC... -- ARGS...: run sot-fe widget against the stub with only the given SOT_ vars.
SH_OUT=""; SH_ERR=""; SH_RC=0
run_widget() {
    local envs=()
    while [ "$1" != "--" ]; do envs+=("$1"); shift; done; shift
    SH_OUT="$(env -u SOT_WORKSPACE_ID "${envs[@]}" "$SOT_FE" widget --endpoint "unix:$SOCK" --timeout 3 "$@" 2>"$WORK/stderr")"
    SH_RC=$?
    SH_ERR="$(cat "$WORK/stderr")"
}
sent_widget() { grep -c '"op":"session.widget"' "$WORK/req-$STUBN.log"; }
# the payload of the first widget request, as sorted compact JSON
last_payload() { grep '"op":"session.widget"' "$WORK/req-$STUBN.log" | head -1 | jq -S -c '.payload'; }

reply() { printf '{"v":1,"id":3,"kind":"res","op":"session.widget","payload":%s}' "$1"; }
OK_REPLY='{"ok":true}'
ROW_ID=ws-alpha-1a2b

# --- cases -----------------------------------------------------------------

# Each form is one request with the asker's row as its one name, the label (empty when none) and the form's own members;
# nothing is printed and the exit is 0. A time is never sent.
case_each_form_is_one_request_naming_only_the_askers_row() {
    local bad=0 n got want
    local cases=(
        'value ok --unit GB --label disk|{"by":{"row":"ws-alpha-1a2b"},"set":{"form":"value","label":"disk","text":"ok","unit":"GB"}}'
        'value ok|{"by":{"row":"ws-alpha-1a2b"},"set":{"form":"value","label":"","text":"ok"}}'
        'progress 3 10 --label epoch|{"by":{"row":"ws-alpha-1a2b"},"set":{"form":"progress","label":"epoch","of":10,"value":3}}'
        'progress 0.5 100|{"by":{"row":"ws-alpha-1a2b"},"set":{"form":"progress","label":"","of":100,"value":0.5}}'
        'series 1 -2.5 3 .5 --unit nm --label loss|{"by":{"row":"ws-alpha-1a2b"},"set":{"form":"series","label":"loss","points":[1,-2.5,3,0.5],"unit":"nm"}}'
        'series -4|{"by":{"row":"ws-alpha-1a2b"},"set":{"form":"series","label":"","points":[-4]}}'
        'clear|{"by":{"row":"ws-alpha-1a2b"},"clear":true}'
    )
    local c args
    for c in "${cases[@]}"; do
        args="${c%%|*}"; want="${c#*|}"
        stage_reply session.widget "$(reply "$OK_REPLY")"; start_stub_daemon
        # shellcheck disable=SC2086
        run_widget SOT_WORKSPACE_ID=$ROW_ID -- $args; n="$(sent_widget)"; got="$(last_payload)"; stop_stub_daemon
        [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && [ -z "$SH_OUT" ] && [ -z "$SH_ERR" ] && [ "$got" = "$(printf '%s' "$want" | jq -S -c .)" ] \
            || { echo "$args: rc=$SH_RC sent=$n out=$SH_OUT err=$SH_ERR got=$got"; bad=1; }
    done
    # An exponent is a number too; the daemon reads it as JSON does.
    stage_reply session.widget "$(reply "$OK_REPLY")"; start_stub_daemon
    run_widget SOT_WORKSPACE_ID=$ROW_ID -- progress 1e2 2.5E-1; n="$(sent_widget)"; got="$(last_payload)"; stop_stub_daemon
    [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && [ "$(printf '%s' "$got" | jq -r '.set | .value == 100 and .of == 0.25')" = true ] \
        || { echo "exponent: rc=$SH_RC sent=$n err=$SH_ERR got=$got"; bad=1; }
    [ "$bad" = 0 ]
}

# A text, a label and a unit are free text: quotes, backslashes, a newline, a dollar sign and a leading dash (after `--`)
# reach the daemon as they were typed.
case_free_text_arrives_as_typed() {
    local text label n got
    text=$'a "quoted" \\ back\nline $(not run) `nor this`'
    label='-lab $HOME'
    stage_reply session.widget "$(reply "$OK_REPLY")"; start_stub_daemon
    run_widget SOT_WORKSPACE_ID=$ROW_ID -- value --label "$label" --unit '"u"' -- "$text"; n="$(sent_widget)"; got="$(grep '"op":"session.widget"' "$WORK/req-$STUBN.log" | head -1)"; stop_stub_daemon
    [ "$SH_RC" = 0 ] && [ "$n" = 1 ] \
        && [ "$(printf '%s' "$got" | jq -r '.payload.set.text')" = "$text" ] \
        && [ "$(printf '%s' "$got" | jq -r '.payload.set.label')" = "$label" ] \
        && [ "$(printf '%s' "$got" | jq -r '.payload.set.unit')" = '"u"' ] || { echo "rc=$SH_RC sent=$n got=$got err=$SH_ERR"; return 1; }
    stage_reply session.widget "$(reply "$OK_REPLY")"; start_stub_daemon
    run_widget SOT_WORKSPACE_ID=$ROW_ID -- value -- -3 ; n="$(sent_widget)"; got="$(last_payload)"; stop_stub_daemon
    [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && [ "$(printf '%s' "$got" | jq -r '.set.text')" = "-3" ] || { echo "dash: rc=$SH_RC got=$got err=$SH_ERR"; return 1; }
}

# Arguments the verb cannot read are exit 2 with the usage on standard error, nothing on standard output and nothing sent.
case_arguments_it_cannot_read_are_exit_2_and_send_nothing() {
    local bad=0 n args
    stage_reply session.widget "$(reply "$OK_REPLY")"; start_stub_daemon
    while IFS= read -r args; do
        [ -n "$args" ] || continue
        # shellcheck disable=SC2086
        run_widget SOT_WORKSPACE_ID=$ROW_ID -- $args
        [ "$SH_RC" = 2 ] && [ -z "$SH_OUT" ] && contains "$SH_ERR" "usage: sot-fe widget value <text>" \
            || { echo "'$args': rc=$SH_RC out=$SH_OUT err=$SH_ERR"; bad=1; }
    done <<'ARGS'
value
value one two
progress 3
progress 1 2 3
progress 1 2 --unit GB
series
clear now
clear --label l
frobnicate 1
--unit nm
value ok --color red
value ok --unit
value ok --timeout abc
ARGS
    run_widget SOT_WORKSPACE_ID=$ROW_ID --
    [ "$SH_RC" = 2 ] && contains "$SH_ERR" "name a form" || { echo "no form: rc=$SH_RC err=$SH_ERR"; bad=1; }
    n="$(sent_widget)"; stop_stub_daemon
    [ "$n" = 0 ] || { echo "sent $n request(s)"; bad=1; }
    [ "$bad" = 0 ]
}

# No argument at all is a form missing (exit 2, the usage), and -h is the usage with exit 0; neither needs a daemon.
case_no_argument_and_help_need_no_daemon() {
    local rc err
    err="$(env -u SOT_WORKSPACE_ID "$SOT_FE" widget 2>&1 >/dev/null)"; rc=$?
    [ "$rc" = 2 ] && contains "$err" "name a form" && contains "$err" "usage: sot-fe widget value" || { echo "bare: rc=$rc err=$err"; return 1; }
    err="$(env -u SOT_WORKSPACE_ID "$SOT_FE" widget -h 2>&1)"; rc=$?
    [ "$rc" = 0 ] && contains "$err" "sot-fe widget value" || { echo "help: rc=$rc err=$err"; return 1; }
}

# What a job measured is content, never a reason to end it: a word that is not a finite number in a series is left out (the
# daemon's own rule for a point), a progress with one is not kept, an empty text is not sent; each exits 0 with at most one
# line on standard error. A text is any text, `nan` and `inf` included. Table: args | requests sent | stderr | points sent.
case_what_a_job_measured_never_ends_it() {
    local bad=0 row args want_n want_err want_pts n got
    local q="'"
    local rows=(
        'value ""|0|widget not kept: the text is empty.|'
        'value nan|1||'
        'value inf --label x|1||'
        "progress 5 inf|0|widget not kept: a progress takes two finite numbers, and ${q}inf${q} is not one.|"
        "progress x 3|0|widget not kept: a progress takes two finite numbers, and ${q}x${q} is not one.|"
        'progress 1 1e999|0|widget not kept: a progress takes finite numbers, and a number outside the range of a double is not one.|'
        "series nan inf|0|widget not kept: a series takes finite numbers, and ${q}nan${q} is not one.|"
        'series 1e999|0|widget not kept: a series takes finite numbers, and a number outside the range of a double is not one.|'
        "series 1 nan 3|1|widget kept without 1 word(s) that are not finite numbers (the first is ${q}nan${q}).|[1,3]"
        "series 1 two 3 -inf|1|widget kept without 2 word(s) that are not finite numbers (the first is ${q}two${q}).|[1,3]"
        "series 0x10 2|1|widget kept without 1 word(s) that are not finite numbers (the first is ${q}0x10${q}).|[2]"
        'series 1 1e999 2|1||[1,2]'
    )
    for row in "${rows[@]}"; do
        args="${row%%|*}"; row="${row#*|}"; want_n="${row%%|*}"; row="${row#*|}"; want_err="${row%%|*}"; want_pts="${row#*|}"
        stage_reply session.widget "$(reply "$OK_REPLY")"; start_stub_daemon
        eval "run_widget SOT_WORKSPACE_ID=$ROW_ID -- $args"
        n="$(sent_widget)"; got="$(last_payload | jq -c '.set.points // empty' 2>/dev/null)"; stop_stub_daemon
        [ "$SH_RC" = 0 ] && [ -z "$SH_OUT" ] && [ "$n" = "$want_n" ] && [ "$SH_ERR" = "$want_err" ] && [ "$got" = "$want_pts" ] \
            || { echo "$args: rc=$SH_RC sent=$n (want $want_n) err=$SH_ERR (want $want_err) points=$got (want $want_pts)"; bad=1; }
    done
    # Under set -e a job survives them.
    stage_reply session.widget "$(reply "$OK_REPLY")"; start_stub_daemon
    ( set -e
      env SOT_WORKSPACE_ID=$ROW_ID "$SOT_FE" widget --endpoint "unix:$SOCK" --timeout 3 series 1 nan 2 2>/dev/null
      env SOT_WORKSPACE_ID=$ROW_ID "$SOT_FE" widget --endpoint "unix:$SOCK" --timeout 3 value "" 2>/dev/null
      echo survived ) > "$WORK/errexit" 2>&1
    stop_stub_daemon
    [ "$(cat "$WORK/errexit")" = survived ] || { echo "a job under set -e ended: $(cat "$WORK/errexit")"; bad=1; }
    [ "$bad" = 0 ]
}

# One jq process turns all the numbers into the request, however many there are, and only the last 120 are sent (the daemon
# keeps no more). A shim in front of jq counts the calls that read numbers.
case_many_numbers_cost_one_jq_process_and_the_last_120_are_sent() {
    local shim="$WORK/jqshim" count="$WORK/jqcount" nums n got calls
    mkdir -p "$shim"; : > "$count"
    cat > "$shim/jq" <<SH
#!/usr/bin/env bash
case "\$*" in *tonumber*) echo call >> "$count" ;; esac
exec "$(command -v jq)" "\$@"
SH
    chmod +x "$shim/jq"
    nums="$(seq 1 150 | tr '\n' ' ')"
    stage_reply session.widget "$(reply "$OK_REPLY")"; start_stub_daemon
    # shellcheck disable=SC2086
    run_widget SOT_WORKSPACE_ID=$ROW_ID PATH="$shim:$PATH" -- series $nums --label many
    n="$(sent_widget)"; got="$(last_payload | jq -c '.set.points | [length, .[0], .[-1]]')"; stop_stub_daemon
    calls="$(wc -l < "$count" | tr -d ' ')"
    [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && [ "$calls" = 1 ] && [ "$got" = "[120,31,150]" ] || { echo "rc=$SH_RC sent=$n jq calls=$calls points=$got err=$SH_ERR"; return 1; }
}

# An older daemon, a refusal and a reply nobody understands each print one line on standard error and exit 0; the daemon's
# words are cleaned of control bytes; one request each.
case_a_widget_that_was_not_kept_says_why_and_exits_0() {
    local bad=0 n lines
    stage_reply session.widget "$(reply '{"error":"unknown op: session.widget"}')"; start_stub_daemon
    run_widget SOT_WORKSPACE_ID=$ROW_ID -- value ok; n="$(sent_widget)"; stop_stub_daemon
    [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && [ -z "$SH_OUT" ] \
        && [ "$SH_ERR" = "widget not kept: the computer that runs your sessions runs an older Ship of Tools, which has no widget." ] \
        || { echo "older: rc=$SH_RC sent=$n err=$SH_ERR"; bad=1; }
    stage_reply session.widget "$(reply '{"error":"no session runs in this row, so there is no widget to set","code":"not_running"}')"; start_stub_daemon
    run_widget SOT_WORKSPACE_ID=$ROW_ID -- progress 1 2; n="$(sent_widget)"; stop_stub_daemon
    [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && [ "$SH_ERR" = "widget not kept: no session runs in this row, so there is no widget to set" ] \
        || { echo "refused: rc=$SH_RC sent=$n err=$SH_ERR"; bad=1; }
    stage_reply session.widget "$(reply '{"error":"bad\u001b[31m\nwords"}')"; start_stub_daemon
    run_widget SOT_WORKSPACE_ID=$ROW_ID -- clear; stop_stub_daemon
    lines="$(printf '%s\n' "$SH_ERR" | wc -l | tr -d ' ')"
    [ "$SH_RC" = 0 ] && [ "$lines" = 1 ] && [ "$SH_ERR" = "widget not kept: bad [31m words" ] || { echo "control: rc=$SH_RC err=$SH_ERR"; bad=1; }
    stage_reply session.widget "$(reply '"not an object"')"; start_stub_daemon
    run_widget SOT_WORKSPACE_ID=$ROW_ID -- clear; stop_stub_daemon
    [ "$SH_RC" = 0 ] && contains "$SH_ERR" "widget not kept: the daemon's answer was not understood." || { echo "odd: rc=$SH_RC err=$SH_ERR"; bad=1; }
    [ "$bad" = 0 ]
}

# Whatever fails prints exactly one line, with a reason that is true, and exits 0. No answer is one request (a series would add
# its points twice if it were sent again); a dead socket fails at once and says so, not "within 3 s"; a row the daemon does
# not know is named in plain words; outside a session nothing is sent at all.
case_every_failure_is_one_true_line_and_exit_0() {
    local bad=0 n lines t0 t1 dead
    start_stub_daemon   # nothing staged: the stub never answers
    run_widget SOT_WORKSPACE_ID=$ROW_ID -- series 1 2; n="$(sent_widget)"
    [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && [ "$SH_ERR" = "widget not kept: no answer from the computer that runs your sessions within 3 s (via unix:$SOCK)." ] \
        || { echo "no answer: rc=$SH_RC sent=$n err=$SH_ERR"; bad=1; }
    run_widget --  value ok; n="$(sent_widget)"
    [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && contains "$SH_ERR" "widget not kept: SOT_WORKSPACE_ID is unset" || { echo "outside: rc=$SH_RC sent=$n err=$SH_ERR"; bad=1; }
    stop_stub_daemon
    # A socket nobody listens on, and a path under no folder: one line, at once, naming where it looked.
    for dead in "unix:$WORK/nobody-listens.sock" "unix:$WORK/no/such/folder/x.sock"; do
        t0=$SECONDS
        run_widget SOT_WORKSPACE_ID=$ROW_ID -- value ok --endpoint "$dead"
        t1=$SECONDS
        lines="$(printf '%s\n' "$SH_ERR" | wc -l | tr -d ' ')"
        if [ "$SH_RC" = 0 ] && [ -z "$SH_OUT" ] && [ "$lines" = 1 ] && [ $((t1 - t0)) -lt 3 ] \
            && contains "$SH_ERR" "widget not kept: could not reach the daemon at $dead: " && ! contains "$SH_ERR" "within"; then :; else
            echo "dead $dead: rc=$SH_RC lines=$lines took=$((t1 - t0)) err=$SH_ERR"; bad=1
        fi
    done
    # A row the daemon does not know, in the daemon's own plain words.
    stage_reply session.widget "$(reply '{"error":"unknown workspace: ws-nope","code":"unknown_workspace"}')"; start_stub_daemon
    run_widget SOT_WORKSPACE_ID=ws-nope -- value ok; stop_stub_daemon
    [ "$SH_RC" = 0 ] && [ "$SH_ERR" = "widget not kept: unknown workspace: ws-nope" ] || { echo "unknown row: rc=$SH_RC err=$SH_ERR"; bad=1; }
    [ "$bad" = 0 ]
}

# Native jq.exe writes CRLF: a carriage return left on a number or on the reply changes neither the request nor the verdict.
case_widget_with_native_jq() {
    local n got
    mkdir "$WORK/windows" || return 1
    cat > "$WORK/windows/jq" <<'SH'
#!/usr/bin/env bash
set -o pipefail
"$REAL_JQ" "$@" | awk '{printf "%s\r\n", $0}'
SH
    chmod +x "$WORK/windows/jq" || return 1
    stage_reply session.widget "$(reply "$OK_REPLY")"; start_stub_daemon
    run_widget SOT_WORKSPACE_ID="$ROW_ID" REAL_JQ="$(command -v jq)" PATH="$WORK/windows:$PATH" -- series 1 2.5 --label l
    n="$(sent_widget)"; got="$(last_payload | tr -d '\r')"; stop_stub_daemon
    [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && [ -z "$SH_ERR" ] && [ "$(printf '%s' "$got" | jq -S -c '.set.points')" = "[1,2.5]" ] ||
        { echo "rc=$SH_RC sent=$n err=$SH_ERR got=$got"; return 1; }
}

check "each form is one request naming only the asker's row"                     case_each_form_is_one_request_naming_only_the_askers_row
check "free text arrives as typed"                                               case_free_text_arrives_as_typed
check "arguments it cannot read are exit 2 and send nothing"                     case_arguments_it_cannot_read_are_exit_2_and_send_nothing
check "no argument is exit 2 and -h is the usage"                               case_no_argument_and_help_need_no_daemon
check "a widget that was not kept says why and exits 0"                          case_a_widget_that_was_not_kept_says_why_and_exits_0
check "what a job measured never ends it"                                        case_what_a_job_measured_never_ends_it
check "many numbers cost one jq process and the last 120 are sent"               case_many_numbers_cost_one_jq_process_and_the_last_120_are_sent
check "every failure is one true line and exit 0"                                case_every_failure_is_one_true_line_and_exit_0
check "native jq line endings change nothing"                                    case_widget_with_native_jq

echo ""
echo "$PASS passed, $FAIL failed, $SKIP skipped"
[ "$FAIL" -eq 0 ]
