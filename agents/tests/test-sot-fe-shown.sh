#!/usr/bin/env bash
# test-sot-fe-shown.sh: hermetic suite for `sot-fe shown`. The verb asks the daemon what the window in use shows
# with ONE `fe.shown.read` and prints the answer as lines: the window and the ages of its input and report, the
# session, whether a drawer or a maximized pane covers the preview, then the file, its path, whether it is pinned
# and the part in view. Exit 0 when the window shows the asking session (outside a session: any session of this
# computer), 3 when it shows another session or none, 2 for a refusal (the daemon's own words, the verb's
# `unsupported` for an older daemon, and no answer), 1 for usage with nothing sent. Every string the daemon
# sends prints with each control byte made a space. A web page's line says whether it is drawn or its text is shown.
# `sot-fe docs` asks the same way: a page goes to the preview, and to the browser only where the preview cannot show it
# or a flag asks for the browser; its cases are here with the stub they share, and `sot-fe preview`'s of the file it sends.
#
# No real daemon: a STUB unix-socket daemon (the harness of test-sot-fe-restart.sh) answers `fe.shown.read` with a
# canned reply (the k-th request of an op gets the k-th line staged for it, the last line from then on) and logs every request line, so each case can count what was sent. Never touches a real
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
        [ -n "$op" ] && [ -f "$replyfile" ] || continue
        printf x >> "$repliesdir/$op.asked"
        awk -v k="$(wc -c < "$repliesdir/$op.asked")" 'NR <= k { l = $0 } END { print l }' "$replyfile" >&3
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
EITHER="either this window draws no web page in its preview (macOS, Wayland, no web view installed), or the page was refused there (a link of it starts with /, or its file really lies outside every session's folder)"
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

    # a web page: a window that says how it shows it is read as it says, one that does not by its view, and no page leaves a `lines unknown`
    # (the home page covers the preview and stops its page, whose file is then told by lines)
    local rest cover text="page: not drawn, the text of the file is shown instead:"
    while IFS='|' read -r cover rest tail_want; do
        [ -n "$cover" ] || continue
        stage_reply fe.shown.read "$(shown_of "$(row_with "{\"kind\":\"file\",\"node_id\":\"files:docs/B.HTML\",\"pinned\":false,$rest}" | jq -c ".covered = $cover")")"; start_stub_daemon
        run_shown SOT_WORKSPACE_ID=$ROW_ID --; stop_stub_daemon
        [ "$SH_RC" = 0 ] && [ "$(printf '%s\n' "$SH_OUT" | sed '1,/^preview file/d')" = "$(printf '%b' "$tail_want")" ] || { echo "$rest: rc=$SH_RC out=$SH_OUT"; bad=1; }
    done <<PAGES
false|"view":{"kind":"text"}|page: drawn live, as a web page
false|"view":{"kind":"lines","first":1,"last":9}|$text $EITHER\nlines 1-9
true|"view":{"kind":"lines","first":1,"last":9}|page: not known while the preview is covered
true|"view":{"kind":"text"}|page: not known while the preview is covered
true|"view":{"kind":"text"},"web_page":{"drawn":true}|page: drawn live, as a web page
false|"view":{"kind":"text"},"web_page":{"drawn":false}|page: on its way, not drawn yet: ask again in 2 s
false|"view":{"kind":"lines","first":1,"last":9},"web_page":{"drawn":false,"why":"no web view"}|$text no web view\nlines 1-9
PAGES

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
covered: the window draws no preview pane (a drawer at full height, a maximized pane, the home page or a layout with none)"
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

# Native jq.exe writes CRLF. A carriage return left on the id changes the comparison and exit status, and one left on the
# daemon's `ok` makes a preview that was shown a failure. (Git Bash alone leaves one in an array: under-bash.sh's scan.)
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
    SOT_ENV=(SOT_WORKSPACE=alpha "SOT_WORKSPACE_ROOT=$PROJ" "REAL_JQ=$(command -v jq)" "PATH=$WORK/windows:$PATH")
    fe preview r.html; SOT_ENV=()
    went 0 "preview r.html" "cmd=preview target=fe@desk via"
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

# --- docs, and what preview says of a page and of a file outside the session's folder ---------------------------------
# The session `alpha` has the folder $PROJ and `beta` the folder $BETA; $LOOSE is in no session's folder. `fe VERB ARG...`
# runs a verb from the folder $CWD; $SENT is what reached the windows, `<cmd> <path>` a line, and $TOOK its whole seconds.
mkdir -p "$WORK/proj/site/sub" "$WORK/beta" "$WORK/loose"
PROJ="$(cd "$WORK/proj" && pwd -P)" BETA="$(cd "$WORK/beta" && pwd -P)" LOOSE="$(cd "$WORK/loose" && pwd -P)"
for f in "$PROJ/r.html" "$PROJ/site/index.html" "$BETA/r.html" "$LOOSE/r.html" "$LOOSE/fig.png" "$PROJ/fig.png"; do echo '<p>A report</p>' > "$f"; done
ln -s "$LOOSE" "$PROJ/results"
CWD="$PROJ" SENT="" TOOK=0 SOT_ENV=() FAR_ENV=() TRACE=()
fe() {
    local verb="$1" start at; shift
    [ -n "${NO_LIST:-}" ] || stage_reply workspace.list "$(reply "$(jq -nc --arg a "$PROJ" --arg b "$BETA" --arg id "$ROW_ID" '{workspaces:[
        {workspace_id:$id,slug:"alpha",label:"Alpha",project_root:$a,canonical_root:$a}, {workspace_id:"ws-beta",slug:"beta",label:"Beta",project_root:$b,canonical_root:$b}]}')" | sed 's/fe.shown.read/workspace.list/')"
    stage_reply fe.command.send '{"v":1,"id":1,"kind":"res","op":"fe.command.send","payload":{"ok":true,"delivered_to":1,"resolved_target":"fe@desk"}}'
    start_stub_daemon
    start=$SECONDS at="unix:$SOCK"
    [ ${#FAR_ENV[@]} = 0 ] || at=ssh:far
    SH_OUT="$(cd "$CWD" && env -u SOT_WORKSPACE -u SOT_WORKSPACE_ID -u SOT_WORKSPACE_ROOT ${SOT_ENV[@]+"${SOT_ENV[@]}"} ${FAR_ENV[@]+"${FAR_ENV[@]}" "FAR=unix:$SOCK"} ${TRACE[@]+"${TRACE[@]}"} "$SOT_FE" "$verb" alpha "$@" --endpoint "$at" 2>"$WORK/stderr")"
    SH_RC=$? TOOK=$((SECONDS - start))
    SH_ERR="$(cat "$WORK/stderr")"
    SENT="$(jq -r 'select(.op == "fe.command.send") | .payload | .cmd + " " + .args.path' "$WORK/req-$STUBN.log")"
    stop_stub_daemon
}
# a report of the window: the file $1 with the view and the page's state $2 in the session's preview
page_report() { shown_of "$(row_with "{\"kind\":\"file\",\"node_id\":\"files:$1\",\"pinned\":false,$2}")"; }
LINES='"view":{"kind":"lines","first":1,"last":9}' TEXT='"view":{"kind":"text"}'
went() {   # RC SENT WORDS: what the last command did
    [ "$SH_RC" = "$1" ] && [ "$SENT" = "$2" ] && contains "$SH_OUT$SH_ERR" "$3" || { echo "wanted rc=$1 sent='$2' words='$3'"; echo "got rc=$SH_RC sent='$SENT' out=$SH_OUT err=$SH_ERR"; return 1; }
}

# The window shows the session: the page goes to the preview alone, and the words claim what the window said: drawn, or,
# from one that does not say so, no more than that it has the page. A folder is its index.html.
case_docs_shows_a_page_in_the_preview() {
    local bad=0
    stage_reply fe.shown.read "$(page_report a.md "$LINES"; echo; page_report a.md "$LINES"; echo; page_report r.html "$TEXT,\"web_page\":{\"drawn\":true}")"
    fe docs "$PROJ/r.html"; went 0 "preview r.html" "shown in the preview of session alpha on fe@desk, drawn live: r.html" || bad=1
    contains "$SH_OUT" "--browser" || { echo "no word of --browser: $SH_OUT"; bad=1; }
    stage_reply fe.shown.read "$(page_report site/index.html "$TEXT")"
    fe docs "$PROJ/site/sub/../"; went 0 "preview site/index.html" "it is drawn or about to be; 'sot-fe shown' says whether it is drawn" || bad=1
    return "$bad"
}

# The page is not on screen now: another session is, the home page or a drawer lies over the preview (the home page tells the
# file by its lines), a file is being edited. It is sent, it shows later, no browser opens and no time is spent looking.
case_docs_sends_a_page_that_shows_later() {
    local bad=0 report words
    while IFS='|' read -r words report; do
        stage_reply fe.shown.read "$report"
        fe docs "$PROJ/r.html"; went 0 "preview r.html" "$words" || bad=1
        [ "$TOOK" -le 2 ] || { echo "$words: took $TOOK s"; bad=1; }
    done <<LATER
badged on session alpha|$(shown_of "$(printf '%s' "$IMAGE_ROW" | jq -c '.workspace_id = "ws-other"')")
It lies behind a drawer at full height, a maximized pane or the home page|$(shown_of "$(row_with "{\"kind\":\"file\",\"node_id\":\"files:r.html\",\"pinned\":false,$LINES}" | jq -c '.covered = true')")
It lies behind a file being edited|$(page_report a.md '"view":{"kind":"editing"}')
LATER
    # a window that goes on telling another file is not said to have failed
    stage_reply fe.shown.read "$(page_report a.md "$LINES")"
    fe docs "$PROJ/r.html"; went 0 "preview r.html" "The window has not said yet that it shows the page" || bad=1
    return "$bad"
}

# Where the window shows the page's text, or says it draws none, the page goes to the browser and the words say why, as a
# choice of reasons where the window told none.
case_docs_goes_to_the_browser_where_the_window_draws_no_page() {
    local bad=0
    stage_reply fe.shown.read "$(page_report r.html "$LINES")"
    fe docs "$PROJ/r.html"; went 0 "preview r.html
docs $PROJ/r.html" "sent to the browser, not the preview: the preview on fe@desk shows the text of the page instead: $EITHER" || bad=1
    stage_reply fe.shown.read "$(reply "{$WINDOW_HEAD,\"draws_web_pages\":false,\"row\":$IMAGE_ROW}")"
    fe docs "$PROJ/r.html"; went 0 "docs $PROJ/r.html" "fe@desk draws no web page in its preview" || bad=1
    stage_reply fe.shown.read "$(reply '{"error":"unknown op: fe.shown.read"}')"
    fe docs "$PROJ/r.html"; went 0 "docs $PROJ/r.html" "runs an older Ship of Tools" || bad=1
    stage_reply fe.shown.read "$(reply '{"error":"gone","code":"away"}')"
    fe docs "$PROJ/r.html"; went 0 "docs $PROJ/r.html" "cmd=docs" || bad=1
    return "$bad"
}

# A page the preview cannot show, whatever the window: another session's, a link that starts with /, code or a style from
# the internet. A font from there, a link to a page there, a comment and this computer's own address are no reason. `preview`
# sends such a page and says the same.
case_a_page_no_preview_can_show_goes_to_the_browser() {
    local bad=0 html words want drawn
    drawn="$(page_report p.html "$TEXT,\"web_page\":{\"drawn\":true}")"
    stage_reply fe.shown.read "$drawn"
    fe docs "$BETA/r.html"; went 0 "docs $BETA/r.html" "session beta holds it, and sot-fe docs beta" || bad=1
    while IFS='|' read -r html words; do
        [ -n "$html" ] || continue
        printf '<html><body>\n%b</body>' "$html" > "$PROJ/p.html"
        want="docs $PROJ/p.html"; [ "$words" != "drawn live" ] || want="preview p.html"
        stage_reply fe.shown.read "$drawn"
        fe docs "$PROJ/p.html"; went 0 "$want" "$words" || bad=1
    done <<'PAGES'
<a href="/top.html">up</a>|a link of the page starts with /
<SCRIPT defer\n src='https://cdn.example.org/x.js'></script>|the page loads a script from cdn.example.org
<link rel="stylesheet" href="//cdn.example.org/x.css">|the page loads a style from cdn.example.org
<script type="importmap">{"imports": {"three": "https://cdn.example.org/three.js"}}</script>|the page loads a script from cdn.example.org
<script type="module">\nif (1 < 2) go();\nimport * as T from "https://cdn.example.org/three.js";</script>|the page loads a script from cdn.example.org
<script type="module">const T = await import("https://cdn.example.org/three.js");</script>|the page loads a script from cdn.example.org
<style>@import url(https://cdn.example.org/x.css);</style>|the page loads a style from cdn.example.org
<!-- <script src="https://cdn.example.org/x.js"></script> --><link href="https://fonts.example.org/css2?f=x" rel="stylesheet"><link rel="canonical" href="https://example.org/p"><script src="http://127.0.0.1:80/x.js"></script><script src="x.js">// taken from "https://example.org/x"\nlet from = 1;</script><a href="https://example.org/">out</a>|drawn live
PAGES
    printf '<script src="https://cdn.example.org/x.js"></script>' > "$PROJ/p.html"
    fe preview p.html; went 0 "preview p.html" "will not be drawn there as it should be: the page loads a script from cdn.example.org" || bad=1
    fe preview r.html; went 0 "preview r.html" "a page is drawn live there where the window can draw one" || bad=1
    for html in results/r.html "$PROJ/./results/r.html"; do   # behind a link out of every session's folder: the pane shows its text
        fe preview "$html"; went 0 "preview results/r.html" "$PROJ/results/r.html really lies in $LOOSE, outside the folder of every session" || bad=1
        ! contains "$SH_OUT" "drawn live" || { echo "says it is drawn: $SH_OUT"; bad=1; }
    done
    return "$bad"
}

# A file that is not there is refused before anything is sent, in the same words by preview (and show-result, which is one)
# and docs; in the session's own folder no question is asked of the daemon. The files of a daemon on another computer cannot
# be looked at: the page is sent, and that nobody looked is said, never that it is drawn.
case_a_file_that_is_not_there_is_refused() {
    local bad=0 words="that it can read" rest=". Give the path alone, with no # or ? part."
    SOT_ENV=(SOT_WORKSPACE=alpha "SOT_WORKSPACE_ID=$ROW_ID" "SOT_WORKSPACE_ROOT=$PROJ")
    fe docs "$PROJ/absent.html"; went 2 "" "NOT SHOWN: this computer has no file '$PROJ/absent.html' $words$rest" || bad=1
    fe preview "$PROJ/absent.html"; went 2 "" "NOT SHOWN: this computer has no file '$PROJ/absent.html' $words$rest" || bad=1
    fe preview site/absent.html; went 2 "" "NOT SHOWN: this computer has no file 'site/absent.html' $words, neither in the current folder nor in the folder of session alpha ($PROJ)$rest" || bad=1
    fe reveal "r.html#part"; went 2 "" "NOT SHOWN: this computer has no file 'r.html#part' $words" || bad=1
    [ ! -s "$WORK/req-$STUBN.log" ] || { echo "asked the daemon: $(cat "$WORK/req-$STUBN.log")"; bad=1; }
    SOT_ENV=()
    fe preview absent.html; went 2 "" "NOT SHOWN: this computer has no file 'absent.html' $words in the folder of session alpha ($PROJ)$rest" || bad=1

    # a stand-in ssh, which carries the call to the stub daemon
    mkdir -p "$WORK/far" && printf '#!/bin/sh\n[ "$1" != -G ] || exit 1\nexec "%s" stdio-bridge --endpoint "$FAR"\n' "$SOTD_BIN" > "$WORK/far/ssh" && chmod +x "$WORK/far/ssh" || return 1
    FAR_ENV=("PATH=$WORK/far:$PATH")
    fe preview absent.html; went 0 "preview absent.html" "whether that file is there is not known: it is on the computer of ssh:far" || bad=1
    ! contains "$SH_OUT" "drawn live" || { echo "says it is drawn: $SH_OUT"; bad=1; }
    stage_reply fe.shown.read "$(shown_of "$(printf '%s' "$IMAGE_ROW" | jq -c '.workspace_id = "ws-other"')")"
    fe docs "$PROJ/absent.html"; went 0 "preview absent.html" "whether that file is there is not known: it is on the computer of ssh:far" || bad=1
    FAR_ENV=()
    return "$bad"
}

# On Windows, where a `cygpath` is, a `\` between names is a `/`, in the file that is looked for and in the path that is sent;
# elsewhere it is a letter of a name.
case_a_backslash_is_a_letter_but_on_windows() {
    local bad=0
    mkdir -p "$PROJ/sub dir" "$WORK/cyg" && echo '<p>A report</p>' | tee "$PROJ/sub dir/page.html" > "$PROJ/sub dir\\page.html" || return 1
    printf '#!/bin/sh\nfor a; do :; done\nprintf "%%s\\n" "$a"\n' > "$WORK/cyg/cygpath" && chmod +x "$WORK/cyg/cygpath" || return 1
    SOT_ENV=(SOT_WORKSPACE=alpha "SOT_WORKSPACE_ROOT=$PROJ")
    fe preview 'sub dir\page.html'; went 0 'preview sub dir\page.html' "a page is drawn live there" || bad=1
    SOT_ENV+=("PATH=$WORK/cyg:$PATH")
    rm "$PROJ/sub dir\\page.html"
    fe preview 'sub dir\page.html'; went 0 'preview sub dir/page.html' "a page is drawn live there" || bad=1
    CWD="$BETA"; fe preview 'sub dir\page.html'; went 0 'preview sub dir/page.html' "a page is drawn live there" || bad=1
    SOT_ENV=() CWD="$PROJ"
    return "$bad"
}

# Starting programs is what a call costs on Windows, where one takes tens of milliseconds. `docs` of a page in the session's
# own folder asks the daemon for no list and makes all its requests on one connection; and the count of the processes that a
# call starts stays under a bound (it was 376 for docs, with two looks after the send, and 106 for preview).
case_a_call_starts_few_processes() {
    local bad=0 verb most n
    command -v strace > /dev/null 2>&1 && strace -qq -o /dev/null true 2> /dev/null || { echo "no strace here"; return 2; }
    SOT_ENV=(SOT_WORKSPACE=alpha "SOT_WORKSPACE_ID=$ROW_ID" "SOT_WORKSPACE_ROOT=$PROJ")
    for verb in "docs 60" "preview 40"; do
        most="${verb#* }" verb="${verb% *}"
        stage_reply fe.shown.read "$(page_report a.md "$LINES"; echo; page_report r.html "$TEXT,\"web_page\":{\"drawn\":false}"; echo; page_report r.html "$TEXT,\"web_page\":{\"drawn\":true}")"
        TRACE=(strace -f -qq -e "trace=clone,clone3,fork,vfork" -o "$WORK/trace"); fe "$verb" "$PROJ/r.html"; TRACE=()
        went 0 "preview r.html" "drawn live" || bad=1
        n="$(grep -v CLONE_THREAD "$WORK/trace" | grep -cE '= [0-9]+$')"
        [ "$n" -gt 5 ] && [ "$n" -le "$most" ] || { echo "$verb started $n processes, $most at most"; bad=1; }
        n="$(jq -r .op "$WORK/req-$STUBN.log" | grep -cE '^(hello|workspace.list)$')"
        [ "$n" = 1 ] || { echo "$verb: $n of hello and workspace.list: $(jq -r .op "$WORK/req-$STUBN.log" | tr '\n' ' ')"; bad=1; }
    done
    SOT_ENV=()
    return "$bad"
}

# What is not there, and what neither the preview nor the browser is served, is refused with exit 2 and nothing sent.
case_docs_refuses_what_nothing_can_show() {
    local bad=0 page words
    while IFS='|' read -r page words; do
        fe docs "$page"; went 2 "" "$words" || bad=1
    done <<PAGES
$PROJ/absent.html|this computer has no file '$PROJ/absent.html'
$PROJ/r.html#part|with no # or ? part
$PROJ/site/sub|holds no index.html
$LOOSE/r.html|outside the folder of every session
$PROJ/results/r.html|really lies in $LOOSE, outside the folder of every session
PAGES
    return "$bad"
}

# Every way a path is given to `sot-fe preview` (and to show-result, which passes it on as typed), in the session `alpha`,
# whose folder is proj. A row is the folder it is typed in, the session named, the path, the file the window then shows
# with the commands of 74c4576b3, which made a path relative to the current folder's repository, and the file it shows
# with these: `refused` with nothing sent, or `-` where it is sent and the window finds no such file. A row whose two files
# differ says why that is meant. The folders: results and latest are links in proj, to storage outside (loose) and to site;
# far is a link to tree/in; lane and proj/lanes/in are checkouts of their own, as a git worktree is, and lane has the links
# results and explore, which lead where proj's lead, as the /worktree script copies them, and a link data that leads
# elsewhere than proj's; mono/beta is the session `beta`, a folder below its repository's top; via is a link to proj.
PATHS='
proj|alpha|fig.png|proj/fig.png|proj/fig.png
proj|alpha|./fig.png|proj/fig.png|proj/fig.png
proj|alpha|a b/fig 1.png|proj/a b/fig 1.png|proj/a b/fig 1.png
proj|alpha|sub/../fig.png|proj/fig.png|proj/fig.png
proj|alpha|absent.png|-|refused|no such file: said, where it was sent for nothing
proj|alpha|results/fig.png|proj/results/fig.png|proj/results/fig.png
proj|alpha|./results/fig.png|proj/results/fig.png|proj/results/fig.png
proj|alpha|sub/../results/fig.png|proj/results/fig.png|proj/results/fig.png
proj|alpha|results/./deep/../fig.png|proj/results/fig.png|proj/results/fig.png
proj|alpha|latest/index.html|proj/latest/index.html|proj/latest/index.html
proj|alpha|results/../fig.png|proj/fig.png|proj/fig.png
proj|alpha|far/../fig.png|proj/fig.png|refused|the system reads it as tree/fig.png, another file of that name
proj|alpha|$W/proj/fig.png|proj/fig.png|proj/fig.png
proj|alpha|$W/proj/./results/fig.png|proj/results/fig.png|proj/results/fig.png
proj|alpha|$W/proj/a b/fig 1.png|proj/a b/fig 1.png|proj/a b/fig 1.png
proj|alpha|$W/proj//fig.png|-|proj/fig.png|an empty name says nothing
proj|alpha|$W/proj/absent.png|-|refused|the same
proj|alpha|$W/via/fig.png|proj/fig.png|proj/fig.png
proj|alpha|$W/proj/../proj/results/fig.png|-|proj/results/fig.png|the way out of the folder leads back into it
proj|alpha|$W/loose/fig.png|refused|refused
proj|alpha|../loose/fig.png|-|refused|said, where it was sent for nothing
proj/sub|alpha|sub/absent.html|-|refused|the same
proj/sub|alpha|own.png|-|proj/sub/own.png|the file of the current folder, as any command reads a path
proj/sub|alpha|fig.png|proj/fig.png|proj/sub/fig.png|the same: not its namesake at the top
proj/sub|alpha|site/index.html|proj/site/index.html|proj/site/index.html
proj/sub|alpha|../fig.png|-|proj/fig.png|the file that was typed
proj/sub|alpha|../results/fig.png|-|proj/results/fig.png|the file that was typed
proj/sub|alpha|$W/proj/sub/../results/fig.png|proj/results/fig.png|proj/results/fig.png
proj/results|alpha|fig.png|proj/fig.png|proj/results/fig.png|the file that was typed, not its namesake at the top
proj/lanes/in|alpha|$W/proj/lanes/in/fig.png|proj/fig.png|proj/lanes/in/fig.png|the file that was typed, not its namesake at the top
proj/lanes/in|alpha|fig.png|proj/fig.png|proj/lanes/in/fig.png|the same
lane|alpha|$W/lane/fig.png|proj/fig.png|refused|another checkout, whose namesake in proj was shown
lane|alpha|fig.png|proj/fig.png|refused|the same
lane|alpha|only.png|-|refused|a file that only the worktree has: said, where it was sent for nothing
lane|alpha|$W/lane/only.png|-|refused|the same
lane|alpha|results/fig.png|proj/results/fig.png|proj/results/fig.png
lane|alpha|./results/fig.png|proj/results/fig.png|proj/results/fig.png
lane|alpha|$W/lane/results/fig.png|proj/results/fig.png|proj/results/fig.png
lane|alpha|explore/run/plot.png|proj/explore/run/plot.png|proj/explore/run/plot.png
lane|alpha|$W/lane/explore/run/plot.png|proj/explore/run/plot.png|proj/explore/run/plot.png
lane/sub|alpha|../results/fig.png|-|proj/results/fig.png|the file that was typed, which the session has by its own link
lane/sub|alpha|$W/lane/results/fig.png|proj/results/fig.png|proj/results/fig.png
lane/sub|alpha|$W/lane/sub/../explore/run/plot.png|proj/explore/run/plot.png|proj/explore/run/plot.png
lane|alpha|data/fig.png|proj/data/fig.png|refused|the worktree has another file there than proj, whose namesake was shown
lane|alpha|site/index.html|proj/site/index.html|proj/site/index.html
lane|alpha|$W/lane/site/index.html|proj/site/index.html|refused|it names no file: the worktree has no site
lane|alpha|$W/proj/fig.png|refused|proj/fig.png|a file of the session, from wherever it is typed
loose|alpha|$W/proj/fig.png|refused|proj/fig.png|the same, from outside every repository
proj|beta|README.md|mono/beta/README.md|mono/beta/README.md
proj|beta|./README.md|mono/beta/README.md|mono/beta/README.md
proj|beta|fig.png|-|refused|the same, in the folder of the session named
proj|beta|$W/proj/README.md|mono/beta/README.md|refused|a file of alpha, whose namesake in beta was shown
proj|beta|$W/mono/beta/README.md|refused|mono/beta/README.md|the session named holds it
mono/beta|beta|$W/mono/beta/README.md|-|mono/beta/README.md|its folder, not the top of its repository
'
case_every_way_a_path_is_given_shows_the_file_that_was_typed() {
    local W bad=0 rows=0 cwd who typed today now why got sent root log
    mkdir -p "$WORK/paths" && W="$(cd "$WORK/paths" && pwd -P)" || return 1
    mkdir -p "$W/proj/sub" "$W/proj/a b" "$W/proj/site" "$W/proj/lanes/in" "$W/loose/deep/run" "$W/tree/in" "$W/lane/sub" "$W/mono/beta"
    for f in proj/fig.png "proj/a b/fig 1.png" proj/sub/own.png proj/sub/fig.png proj/site/index.html proj/README.md proj/lanes/in/fig.png loose/fig.png loose/deep/run/plot.png tree/fig.png lane/fig.png lane/only.png mono/beta/README.md; do : > "$W/$f"; done
    ln -s site "$W/proj/latest" && ln -s "$W/tree/in" "$W/proj/far" && ln -s proj "$W/via" || return 1
    for f in proj lane; do ln -s "$W/loose" "$W/$f/results" && ln -s "$W/loose/deep" "$W/$f/explore" || return 1; done
    ln -s "$W/loose" "$W/proj/data" && ln -s "$W/tree" "$W/lane/data" || return 1
    for f in proj proj/lanes/in lane mono; do git init -q "$W/$f" || return 1; done
    stage_reply workspace.list "$(reply "$(jq -nc --arg w "$W" '{workspaces:[{workspace_id:"ws-a",slug:"alpha",label:"Alpha",project_root:($w+"/proj"),canonical_root:($w+"/proj")},
        {workspace_id:"ws-b",slug:"beta",label:"Beta",project_root:($w+"/mono/beta"),canonical_root:($w+"/mono/beta")}]}')" | sed 's/fe.shown.read/workspace.list/')"
    stage_reply fe.command.send '{"v":1,"id":1,"kind":"res","op":"fe.command.send","payload":{"ok":true,"delivered_to":1}}'
    start_stub_daemon; log="$WORK/req-$STUBN.log"
    while IFS='|' read -r cwd who typed today now why; do
        [ -n "$cwd" ] || continue
        rows=$((rows + 1)); typed="${typed/\$W/$W}"; : > "$log"
        got="$(cd "$W/$cwd" && SOT_WORKSPACE=alpha SOT_WORKSPACE_ID=ws-a SOT_WORKSPACE_ROOT="$W/proj" "$SOT_FE" preview "$who" "$typed" --endpoint "unix:$SOCK" --timeout 5 2>&1)"
        sent="$(jq -r 'select(.op == "fe.command.send") | .payload.args.path' "$log")"
        if [ -z "$sent" ]; then got=refused; else
            # the window takes `.`, `..` and empty names out by their words, and shows nothing of a path that is rooted or leaves the folder
            root=proj; [ "$who" = alpha ] || root=mono/beta
            got="$(printf '%s' "$sent" | awk -v RS=/ 'NR == 1 && $0 == "" { bad = 1 } $0 == "" || $0 == "." { next } $0 == ".." { if (n-- == 0) { bad = 1; n = 0 } next } { a[++n] = $0 } END { if (!bad) for (i = 1; i <= n; i++) printf "/%s", a[i] }')"
            if [ -n "$got" ] && [ -e "$W/$root$got" ]; then got="$root$got"; else got=-; fi
        fi
        [ "$got" = "$now" ] || { echo "in $cwd, for $who: $typed: wanted $now, got $got"; bad=1; }
        [ "$today" = "$now" ] || [ -n "$why" ] || { echo "$typed differs from 74c4576b3 and the row does not say why"; bad=1; }
    done <<<"$PATHS"
    stop_stub_daemon
    [ "$rows" -gt 30 ] || { echo "read $rows rows"; bad=1; }
    return "$bad"
}

# What a refusal says that a person's agent can do: the session that holds the file, the browser for a page it is served, a copy.
case_a_refused_file_is_told_what_can_be_done() {
    local bad=0
    SOT_ENV=(SOT_WORKSPACE=alpha "SOT_WORKSPACE_ROOT=$PROJ"); CWD="$LOOSE"
    fe preview "$LOOSE/r.html"; went 2 "" "NOT SHOWN: $LOOSE/r.html lies outside the folder of session alpha ($PROJ)" && contains "$SH_ERR" "copy it, with the files beside it" || bad=1
    ! contains "$SH_ERR" "sot-fe docs" || { echo "offers a browser that is served no such page: $SH_ERR"; bad=1; }
    fe preview "$BETA/r.html"; went 2 "" "sot-fe preview beta \"$BETA/r.html\"" && contains "$SH_ERR" "sot-fe docs alpha \"$BETA/r.html\"" || bad=1
    SOT_ENV=() CWD="$PROJ"
    return "$bad"
}

# The whole call ends in about 10 s where the daemon stops answering, at each of its steps, and says what is not known.
case_docs_ends_in_time_where_the_daemon_stops_answering() {
    local bad=0
    NO_LIST=1 fe docs "$PROJ/r.html"; went 1 "" "Nothing was sent, and nothing is known of the page" || bad=1
    [ "$TOOK" -le 12 ] || { echo "no list: $TOOK s"; bad=1; }
    fe docs "$PROJ/r.html"; went 1 "" "what the window shows is not known" || bad=1
    [ "$TOOK" -le 12 ] || { echo "no word of the window: $TOOK s"; bad=1; }
    stage_reply fe.shown.read "$(page_report a.md "$LINES"; echo; echo '{}')"
    fe docs "$PROJ/r.html"; went 0 "preview r.html" "The window has not said yet that it shows the page" || bad=1
    [ "$TOOK" -le 8 ] || { echo "after the send: $TOOK s"; bad=1; }
    return "$bad"
}

# The browser when a flag asks for it, and nothing is asked of the preview: other scripts call these.
case_docs_with_a_flag_goes_to_the_browser_as_before() {
    local bad=0 flag
    for flag in --browser --direct --direct-all --shared "--fe desk"; do
        # shellcheck disable=SC2086
        fe docs "$PROJ/r.html" $flag; went 0 "docs $PROJ/r.html" "cmd=docs" || bad=1
        [ "$(jq -r 'select(.op != "hello") | .op' "$WORK/req-$STUBN.log")" = fe.command.send ] || { echo "$flag asked more: $(cat "$WORK/req-$STUBN.log")"; bad=1; }
    done
    return "$bad"
}

check "the window shows this session: the lines in order and exit 0"                 case_the_window_shows_this_session
check "native jq line endings preserve the session id and the daemon's ok"          case_shown_with_native_jq
check "another session or none is exit 3"                                           case_another_session_or_none_is_exit_3
check "each refusal has the daemon's words and exit 2"                              case_each_refusal_has_its_words_and_exit_2
check "an older daemon is refused as unsupported"                                   case_an_older_daemon_is_refused_unsupported
check "no answer is one request and exit 2"                                         case_no_answer_is_one_request_and_exit_2
check "a control byte prints as a space"                                            case_a_control_byte_prints_as_a_space
check "a C1 control and a line separator print as a space"                          case_a_c1_control_and_a_line_separator_print_as_a_space
check "docs shows a page in the preview, claims what the window said, opens no browser" case_docs_shows_a_page_in_the_preview
check "docs sends a page that shows later: another session, the home page, an edit"  case_docs_sends_a_page_that_shows_later
check "docs goes to the browser where the window draws no page, saying why"         case_docs_goes_to_the_browser_where_the_window_draws_no_page
check "a page no preview can show goes to the browser, saying why"                  case_a_page_no_preview_can_show_goes_to_the_browser
check "a file that is not there is refused, or said not to be known"                case_a_file_that_is_not_there_is_refused
check "a backslash in a path is a letter, but on Windows"                           case_a_backslash_is_a_letter_but_on_windows
check "a call starts few processes, on one connection"                              case_a_call_starts_few_processes
check "docs refuses what nothing can show, sending nothing"                         case_docs_refuses_what_nothing_can_show
check "every way a path is given shows the file that was typed, or is refused"       case_every_way_a_path_is_given_shows_the_file_that_was_typed
check "a refused file is told what can be done with it"                             case_a_refused_file_is_told_what_can_be_done
check "docs ends in time where the daemon stops answering"                          case_docs_ends_in_time_where_the_daemon_stops_answering
check "docs with a flag goes to the browser as before"                              case_docs_with_a_flag_goes_to_the_browser_as_before
check "usage sends nothing"                                                         case_usage_sends_nothing

echo ""
echo "$PASS passed, $FAIL failed, $SKIP skipped"
[ "$FAIL" -eq 0 ]
