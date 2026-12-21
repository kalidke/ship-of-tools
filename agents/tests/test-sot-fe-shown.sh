#!/usr/bin/env bash
# test-sot-fe-shown.sh: hermetic suite for `sot-fe shown`. The verb asks the daemon what the window in use shows
# with ONE `fe.shown.read` and prints the answer as lines: the window and the ages of its input and report, the
# session, whether a drawer or a maximized pane covers the preview, then the file, its path, whether it is pinned
# and the part in view. Exit 0 when the window shows the asking session (outside a session: any session of this
# computer), 3 when it shows another session or none, 2 for a refusal (the daemon's own words, the verb's
# `unsupported` for an older daemon, and no answer), 1 for usage with nothing sent. Every string the daemon
# sends prints with each control byte made a space.
#
# No real daemon: a STUB unix-socket daemon (the harness of test-sot-fe-restart.sh) answers `fe.shown.read` with a
# canned reply and logs every request line, so each case can count what was sent. Never touches a real
# ~/.sot-comm (a temp $SOT_COMM_HOME) or any real daemon socket.
#
# Usage: agents/tests/test-sot-fe-shown.sh
# Exit: 0 if every case PASSes, 1 if any FAILs.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-home-guard.sh" || exit 2   # never the live comm home
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-wait.sh" || exit 2

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

WORK="$(mktemp -d "${TMPDIR:-/tmp}/sot-fe-shown-test-XXXXXX")"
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

# run_shown ENVSPEC... -- ARGS...: run sot-fe shown against the stub with only the given SOT_ vars.
SH_OUT=""; SH_ERR=""; SH_RC=0
run_shown() {
    local envs=()
    while [ "$1" != "--" ]; do envs+=("$1"); shift; done; shift
    SH_OUT="$(env -u SOT_WORKSPACE_ID "${envs[@]}" "$SOT_FE" shown "$@" --endpoint "unix:$SOCK" --timeout 3 2>"$WORK/stderr")"
    SH_RC=$?
    SH_ERR="$(cat "$WORK/stderr")"
}
sent_read() { grep -c '"op":"fe.shown.read"' "$WORK/req-$STUBN.log"; }
sent_any() { grep -c '"kind":"req"' "$WORK/req-$STUBN.log"; }

reply() { printf '{"v":1,"id":2,"kind":"res","op":"fe.shown.read","payload":%s}' "$1"; }

ROW_ID=ws-alpha-1a2b
IMAGE_ROW='{"workspace_id":"ws-alpha-1a2b","slug":"alpha","covered":false,"preview":{"kind":"file","node_id":"files:figs/a.png","pinned":true,"view":{"kind":"image","zoom":2.5,"region":{"width":400,"height":300,"x":10,"y":20,"w":100,"h":50}}},"path":"/p/figs/a.png","in_project":"figs/a.png"}'
WINDOW_HEAD='"window":"fe@desk","why":"last-used","used_s":4,"report_s":2'
shown_of() { reply "{$WINDOW_HEAD,\"row\":$1}"; }
# the row with its preview replaced by $1, a JSON object
row_with() { printf '%s' "$IMAGE_ROW" | jq -c --argjson p "$1" '.preview = $p | del(.path, .in_project)'; }

# --- cases -----------------------------------------------------------------

# The window shows this session's file: every line, in order, and exit 0; one request. A page, a picture, text with
# lines, text with none, an edited file and the other previews each print their own line.
case_the_window_shows_this_session() {
    local bad=0 n want
    stage_reply fe.shown.read "$(shown_of "$IMAGE_ROW")"; start_stub_daemon
    run_shown SOT_WORKSPACE_ID=$ROW_ID -- ; n="$(sent_read)"; stop_stub_daemon
    want="window fe@desk (last-used; used 4 s ago); reported 2 s ago
session alpha (ws-alpha-1a2b): this session
preview file figs/a.png
path /p/figs/a.png
pinned
image 400x300 px; zoom 2.5; region x=10 y=20 w=100 h=50"
    [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && [ "$SH_OUT" = "$want" ] || { echo "image: rc=$SH_RC sent=$n out=$SH_OUT err=$SH_ERR"; bad=1; }

    local file='{"kind":"file","node_id":"files:docs/b.pdf","pinned":false,"view":%s}' view tail_want
    while IFS='|' read -r view tail_want; do
        [ -n "$view" ] || continue
        stage_reply fe.shown.read "$(shown_of "$(row_with "$(printf "$file" "$view")")")"; start_stub_daemon
        run_shown SOT_WORKSPACE_ID=$ROW_ID --; n="$(sent_read)"; stop_stub_daemon
        want="window fe@desk (last-used; used 4 s ago); reported 2 s ago
session alpha (ws-alpha-1a2b): this session
preview file docs/b.pdf
$tail_want"
        [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && [ "$SH_OUT" = "$want" ] || { echo "$view: rc=$SH_RC sent=$n out=$SH_OUT"; bad=1; }
    done <<'VIEWS'
{"kind":"page","page":2,"pages":9,"zoom":1.5,"region":{"width":800,"height":1000,"x":0,"y":100,"w":800,"h":400}}|page 2 of 9; zoom 1.5; region x=0 y=100 w=800 h=400 of 800x1000 px
{"kind":"page","page":3,"pages":9,"zoom":1}|page 3 of 9; zoom 1; no region: nothing of it is drawn now
{"kind":"image","zoom":2}|image; zoom 2; no region: nothing of it is drawn now
{"kind":"picture"}|picture: an SVG, a video frame or a plugin's picture; no region
{"kind":"lines","first":12,"last":40}|lines 12-40
{"kind":"text"}|lines unknown
{"kind":"editing"}|editing: the text on screen may differ from the file
VIEWS

    local pv pwant
    while IFS='|' read -r pv pwant; do
        [ -n "$pv" ] || continue
        stage_reply fe.shown.read "$(shown_of "$(row_with "$pv")")"; start_stub_daemon
        run_shown SOT_WORKSPACE_ID=$ROW_ID --; n="$(sent_read)"; stop_stub_daemon
        want="window fe@desk (last-used; used 4 s ago); reported 2 s ago
session alpha (ws-alpha-1a2b): this session
$pwant"
        [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && [ "$SH_OUT" = "$want" ] || { echo "$pv: rc=$SH_RC sent=$n out=$SH_OUT"; bad=1; }
    done <<'PREVIEWS'
{"kind":"empty"}|preview empty
{"kind":"canvas"}|preview canvas
{"kind":"chat_picture"}|preview chat-picture
{"kind":"other"}|preview other: not a file of the project
PREVIEWS

    # a covered preview says so; a window with no input seen says so; a file the daemon did not resolve is named by its node
    local covered unseen
    covered="$(printf '%s' "$IMAGE_ROW" | jq -c '.covered = true')"
    stage_reply fe.shown.read "$(reply "{\"window\":\"fe@desk\",\"why\":\"last-connected\",\"report_s\":0,\"row\":$covered}")"; start_stub_daemon
    run_shown SOT_WORKSPACE_ID=$ROW_ID --; stop_stub_daemon
    unseen="window fe@desk (last-connected; no input seen); reported 0 s ago
session alpha (ws-alpha-1a2b): this session
covered: the window draws no preview pane (a drawer at full height, a maximized pane or a layout with none)"
    [ "$SH_RC" = 0 ] && [ "$(printf '%s' "$SH_OUT" | head -3)" = "$unseen" ] || { echo "covered: rc=$SH_RC out=$SH_OUT"; bad=1; }
    local unresolved
    unresolved="$(printf '%s' "$IMAGE_ROW" | jq -c 'del(.slug, .path, .in_project)')"
    stage_reply fe.shown.read "$(shown_of "$unresolved")"; start_stub_daemon
    run_shown SOT_WORKSPACE_ID=$ROW_ID --; stop_stub_daemon
    [ "$SH_RC" = 0 ] && contains "$SH_OUT" "session ws-alpha-1a2b (not known to this computer): this session" \
        && contains "$SH_OUT" "preview file figs/a.png" && ! contains "$SH_OUT" "path " || { echo "unresolved: rc=$SH_RC out=$SH_OUT"; bad=1; }

    # outside a session, any session of this computer is an exit 0
    stage_reply fe.shown.read "$(shown_of "$IMAGE_ROW")"; start_stub_daemon
    run_shown --; n="$(sent_read)"; stop_stub_daemon
    [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && contains "$SH_OUT" "session alpha (ws-alpha-1a2b): a session of this computer" || { echo "outside: rc=$SH_RC out=$SH_OUT"; bad=1; }
    [ "$bad" = 0 ]
}

# Native jq.exe writes CRLF. A carriage return left on the id changes the comparison and exit status.
case_shown_with_native_jq() {
    local n
    mkdir "$WORK/windows" || return 1
    cat > "$WORK/windows/jq" <<'SH'
#!/usr/bin/env bash
set -o pipefail
"$REAL_JQ" "$@" | awk '{printf "%s\r\n", $0}'
SH
    chmod +x "$WORK/windows/jq" || return 1
    stage_reply fe.shown.read "$(shown_of "$IMAGE_ROW")"; start_stub_daemon
    run_shown SOT_WORKSPACE_ID="$ROW_ID" REAL_JQ="$(command -v jq)" PATH="$WORK/windows:$PATH" --
    n="$(sent_read)"; stop_stub_daemon
    [ "$SH_RC" = 0 ] && [ "$n" = 1 ] && contains "$SH_OUT" "this session" ||
        { echo "rc=$SH_RC sent=$n out=$SH_OUT err=$SH_ERR"; return 1; }
}

# Another session, or none, is exit 3 with the lines printed.
case_another_session_or_none_is_exit_3() {
    local bad=0 n
    stage_reply fe.shown.read "$(shown_of "$IMAGE_ROW")"; start_stub_daemon
    run_shown SOT_WORKSPACE_ID=ws-beta-9z -- ; n="$(sent_read)"; stop_stub_daemon
    [ "$SH_RC" = 3 ] && [ "$n" = 1 ] && contains "$SH_OUT" "session alpha (ws-alpha-1a2b): another session" \
        && contains "$SH_OUT" "image 400x300 px; zoom 2.5; region x=10 y=20 w=100 h=50" || { echo "another: rc=$SH_RC sent=$n out=$SH_OUT"; bad=1; }
    stage_reply fe.shown.read "$(reply "{$WINDOW_HEAD}")"; start_stub_daemon
    run_shown SOT_WORKSPACE_ID=$ROW_ID --; n="$(sent_read)"; stop_stub_daemon
    [ "$SH_RC" = 3 ] && [ "$n" = 1 ] && [ "$SH_OUT" = "window fe@desk (last-used; used 4 s ago); reported 2 s ago
session none: the window shows a session of another computer, this computer's default session, or none" ] || { echo "none: rc=$SH_RC sent=$n out=$SH_OUT"; bad=1; }
    stage_reply fe.shown.read "$(reply "{$WINDOW_HEAD}")"; start_stub_daemon
    run_shown --; stop_stub_daemon
    [ "$SH_RC" = 3 ] || { echo "none outside a session: rc=$SH_RC out=$SH_OUT"; bad=1; }
    [ "$bad" = 0 ]
}

# Each refusal prints `refused <code>: <the daemon's words>` (the words as the daemon sent them), exit 2, one request.
REFUSALS="no_window|no window is connected to this computer's Ship of Tools
away|the window used last, on laptop, is not connected now
no_report|the window in use, fe@desk, has not said what it shows: it runs an older Ship of Tools or connected less than a second ago
not_a_window|only a window reports what it shows
handler_error|the daemon failed"
case_each_refusal_has_its_words_and_exit_2() {
    local code words n bad=0
    while IFS='|' read -r code words; do
        [ -n "$code" ] || continue
        stage_reply fe.shown.read "$(reply "$(jq -nc --arg e "$words" --arg c "$code" '{error:$e, code:$c}')")"; start_stub_daemon
        run_shown SOT_WORKSPACE_ID=$ROW_ID --; n="$(sent_read)"; stop_stub_daemon
        [ "$SH_RC" = 2 ] && [ "$n" = 1 ] && [ "$SH_ERR" = "refused $code: $words" ] && [ -z "$SH_OUT" ] \
            || { echo "$code: rc=$SH_RC sent=$n out=$SH_OUT err=$SH_ERR"; bad=1; }
    done <<<"$REFUSALS"
    [ "$bad" = 0 ]
}

case_an_older_daemon_is_refused_unsupported() {
    stage_reply fe.shown.read "$(reply '{"error":"unknown op: fe.shown.read"}')"; start_stub_daemon
    run_shown SOT_WORKSPACE_ID=$ROW_ID --; local n; n="$(sent_read)"; stop_stub_daemon
    [ "$SH_RC" = 2 ] && [ "$n" = 1 ] \
        && [ "$SH_ERR" = "refused unsupported: the computer that runs your sessions runs an older Ship of Tools, which cannot tell what a window shows." ] \
        || { echo "rc=$SH_RC sent=$n err=$SH_ERR"; return 1; }
}

case_no_answer_is_one_request_and_exit_2() {
    start_stub_daemon   # nothing staged: the stub never answers
    run_shown SOT_WORKSPACE_ID=$ROW_ID --; local n; n="$(sent_read)"; stop_stub_daemon
    [ "$SH_RC" = 2 ] && [ "$n" = 1 ] && [ "$SH_ERR" = "refused: no answer within 3 s." ] || { echo "rc=$SH_RC sent=$n err=$SH_ERR"; return 1; }
}

# A control byte in any string the daemon sent, a line break and an escape among them, prints as a space, so a name
# cannot forge a line or move the terminal; a reply that is not what the verb expects is a refusal, not a stack trace.
case_a_control_byte_prints_as_a_space() {
    local bad=0 row
    row="$(printf '%s' "$IMAGE_ROW" | jq -c '.slug = "al\u001b[31mpha\nsession none" | .in_project = "fi\u0007gs/a.png" | .path = "/p/\u007fa.png"')"
    stage_reply fe.shown.read "$(reply "{\"window\":\"fe@d\\u0000esk\",\"why\":\"last\\nused\",\"used_s\":1,\"report_s\":1,\"row\":$row}")"; start_stub_daemon
    run_shown --; stop_stub_daemon
    [ "$SH_RC" = 0 ] && [ "$(printf '%s\n' "$SH_OUT" | wc -l | tr -d ' ')" = 6 ] \
        && contains "$SH_OUT" "window fe@d esk (last used; used 1 s ago)" \
        && contains "$SH_OUT" "session al [31mpha session none (ws-alpha-1a2b)" \
        && contains "$SH_OUT" "preview file fi gs/a.png" && contains "$SH_OUT" "path /p/ a.png" \
        && [ "$(printf '%s' "$SH_OUT" | LC_ALL=C tr -d '\000-\011\013-\037\177' | wc -c | tr -d ' ')" = "$(printf '%s' "$SH_OUT" | wc -c | tr -d ' ')" ] \
        || { echo "rc=$SH_RC out=$SH_OUT"; bad=1; }
    stage_reply fe.shown.read "$(reply '{"error":"bad\u001b\ncode","code":"x\ny"}')"; start_stub_daemon
    run_shown --; stop_stub_daemon
    [ "$SH_RC" = 2 ] && [ "$SH_ERR" = "refused x y: bad  code" ] || { echo "refusal: rc=$SH_RC err=$SH_ERR"; bad=1; }
    stage_reply fe.shown.read "$(reply '"not an object"')"; start_stub_daemon
    run_shown --; stop_stub_daemon
    [ "$SH_RC" = 2 ] && contains "$SH_ERR" "refused: the daemon's answer was not understood." || { echo "odd: rc=$SH_RC err=$SH_ERR"; bad=1; }
    [ "$bad" = 0 ]
}

# A C1 control (U+0080 to U+009F, the next-line mark U+0085 and the control sequence introducer U+009B among them) and the
# line and paragraph separators (U+2028, U+2029) print as a space too, since a terminal or a reader may treat each as a line
# break or an escape; the no-break space (U+00A0) next to them, and ordinary non-ASCII text, print as they are.
case_a_c1_control_and_a_line_separator_print_as_a_space() {
    local row want nbsp=$'\xc2\xa0'
    row="$(printf '%s' "$IMAGE_ROW" | jq -c '.path = "/p/a\u0085b\u009bc\u2028d\u2029e\u009ff\u0080g\u00a0h\u00e9\u4e2d.png"')"
    stage_reply fe.shown.read "$(shown_of "$row")"; start_stub_daemon
    run_shown SOT_WORKSPACE_ID=$ROW_ID --; stop_stub_daemon
    want="path /p/a b c d e f g${nbsp}h"$'\xc3\xa9\xe4\xb8\xad'".png"
    [ "$SH_RC" = 0 ] && contains "$SH_OUT" "$want" || { echo "rc=$SH_RC out=$SH_OUT"; return 1; }
}

case_usage_sends_nothing() {
    stage_reply fe.shown.read "$(shown_of "$IMAGE_ROW")"; start_stub_daemon
    local bad=0 n args
    for args in "extra" "--fe desk" "--thread 1700000000.000100" "--stdin"; do
        # shellcheck disable=SC2086
        run_shown SOT_WORKSPACE_ID=$ROW_ID -- $args
        [ "$SH_RC" = 1 ] && contains "$SH_ERR" "usage: sot-fe shown [--timeout <s>]" || { echo "'$args': rc=$SH_RC err=$SH_ERR"; bad=1; }
    done
    n="$(sent_any)"; stop_stub_daemon
    [ "$n" = 0 ] || { echo "sent $n request(s)"; bad=1; }
    [ "$bad" = 0 ]
}

check "the window shows this session: the lines in order and exit 0"                 case_the_window_shows_this_session
check "native jq line endings preserve the session id"                              case_shown_with_native_jq
check "another session or none is exit 3"                                           case_another_session_or_none_is_exit_3
check "each refusal has the daemon's words and exit 2"                              case_each_refusal_has_its_words_and_exit_2
check "an older daemon is refused as unsupported"                                   case_an_older_daemon_is_refused_unsupported
check "no answer is one request and exit 2"                                         case_no_answer_is_one_request_and_exit_2
check "a control byte prints as a space"                                            case_a_control_byte_prints_as_a_space
check "a C1 control and a line separator print as a space"                          case_a_c1_control_and_a_line_separator_print_as_a_space
check "usage sends nothing"                                                         case_usage_sends_nothing

echo ""
echo "$PASS passed, $FAIL failed, $SKIP skipped"
[ "$FAIL" -eq 0 ]
