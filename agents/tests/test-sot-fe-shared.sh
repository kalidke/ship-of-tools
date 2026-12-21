#!/usr/bin/env bash
# test-sot-fe-shared.sh: hermetic suite for `sot-fe shared read` and `sot-fe shared change`, a session's access to the
# shared workspace of the person whose computer runs it. Each verb works only for the row it runs in ($SOT_WORKSPACE_ID)
# from any folder the session works in, and is refused before an endpoint is found without it. `read` is ONE
# `shared.row_read`; `change --stdin` is ONE `shared.row_change` of the sets on standard input and is never sent a second
# time (a change that may be queued is not sent again, so no answer is one request, not two). The payload carries the row
# as `by`, and no handle and no `via`: the daemon makes both from the row.
# Exit codes of change: 0 every set applied; 1 usage; 2 refused, nothing changed; 3 queued and not answered; 4 answered,
# some sets held back. A read fails with 2 only.
#
# No real daemon: a STUB unix-socket daemon (the harness of test-sot-fe-chat.sh) answers with canned replies and logs
# every request line. The session's comm handle is a stand-in comm-context.sh in the staged copy. Never touches a real
# comm folder (a temp $SOT_COMM_HOME) or any real daemon socket.
#
# Usage: agents/tests/test-sot-fe-shared.sh
# Exit: 0 if every case PASSes, 1 if any FAILs.
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-home-guard.sh" || exit 2   # never the live comm home
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-wait.sh" || exit 2

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

WORK="$(mktemp -d "${TMPDIR:-/tmp}/sot-fe-shared-test-XXXXXX")"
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
# The handle comm-context derives is the case's to set (STUB_NAME; empty is a session that has not joined), and as the real
# one does it names it only where the folder is the row's own root (STUB_ROOT, when a case sets it): a worktree, a data
# folder or a subfolder of the row has none. The shared verbs must not depend on it.
printf '%s\n' '#!/usr/bin/env bash' 'if [ -z "${STUB_ROOT:-}" ] || [ "$(pwd -P)" = "$STUB_ROOT" ]; then printf "NAME=%s\n" "${STUB_NAME:-}"; else printf "NAME=\n"; fi' > "$SCRIPTS_DIR/comm-context.sh"
chmod +x "$SCRIPTS_DIR/comm-context.sh"

# A jq on PATH that logs its argv (NUL-separated, to $JQ_ARGV_LOG when a case sets it) and runs the real one, so a case
# can assert the free text was never on a jq command line.
REAL_JQ="$(command -v jq)"; export REAL_JQ
mkdir -p "$WORK/shim"
printf '%s\n' '#!/usr/bin/env bash' '[ -z "${JQ_ARGV_LOG:-}" ] || printf "%s\0" "$@" >> "$JQ_ARGV_LOG"' 'exec "$REAL_JQ" "$@"' > "$WORK/shim/jq"
chmod +x "$WORK/shim/jq"
PATH="$WORK/shim:$PATH"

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

# check DESC FN: the runner of the other agents suites:
# FN prints diagnostics and returns 0 = pass, 2 = SKIP, anything else = fail.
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

# --- the stub daemon -----------------------------------------------------
#
# stage_reply OP JSON_LINE: pre-stage the canned reply the watcher sends
# back the next time it sees a request whose `.op` is OP. Must be called
# BEFORE start_stub_daemon (the watcher embeds the staged replies at start
# time: every case decides the whole conversation up front).
declare -A STAGED_REPLY
stage_reply() {
    STAGED_REPLY["$1"]="$2"
}

# start_stub_daemon: bind $SOCK (fresh path each call) and arm the
# content-addressed watcher over the currently-staged replies.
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

    # Freeze the currently-staged replies as plain files, one per op: a
    # DIRECT write, never shell-quoted code generation.
    local op
    for op in "${!STAGED_REPLY[@]}"; do
        printf '%s' "${STAGED_REPLY[$op]}" > "$repliesdir/$op.json"
    done

    # Keep a writer fd open on the fifo for nc's whole `-k` lifetime, opened
    # BEFORE nc so nc's own open-for-read never blocks on a first writer.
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
    set +m; trap cleanup EXIT   # the steps are forked with no EXIT trap: a stop that reaches one before bash resets the copy would run cleanup in it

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

# run_shared STDIN ENVSPEC... -- ARGS...: run `sot-fe shared ARGS` against the stub with only the given variables and STDIN as
# its standard input; its output (both streams) is SH_OUT and its exit code SH_RC. It runs in $SH_DIR when a case sets it.
SH_OUT=""; SH_RC=0; SH_DIR=""
run_shared() {
    local input="$1" envs=()
    shift
    while [ "$1" != "--" ]; do envs+=("$1"); shift; done; shift
    SH_OUT="$(cd "${SH_DIR:-.}" && printf '%s' "$input" | env -u SOT_WORKSPACE_ID -u SOT_WORKSPACE_ROOT -u STUB_NAME -u STUB_ROOT JQ_ARGV_LOG="$WORK/jq-argv.log" "${envs[@]}" "$SOT_FE" shared "$@" --endpoint "unix:$SOCK" --timeout 3 2>&1)"
    SH_RC=$?
}
sent() { grep -c "\"op\":\"$1\"" "$WORK/req-$STUBN.log"; }
sent_any() { grep -c '"kind":"req"' "$WORK/req-$STUBN.log"; }
# One field of the logged request of op $1.
req_field() { jq -r "select(.op==\"$1\") | $2" "$WORK/req-$STUBN.log"; }

ROW=ws-self-1a2b
reply() { printf '{"v":1,"id":3,"kind":"res","op":"%s","payload":%s}' "$1" "$2"; }
SETS='{"sets":[{"kind":"goal","id":"e1e2e3e4e5e6e7e8e9eaebecedeeef01","field":"title","expected":null,"value":"Ship it"}]}'
APPLIED='{"ok":true,"change_id":"c1c2c3c4c5c6c7c8c9cacbcccdcecf01","sets":1,"applied":1,"conflicts":[]}'

# --- cases -----------------------------------------------------------------

# A Windows daemon needs the drive path in the request, even when Bash sees a Unix path.
case_pipe_read_uses_native_folder() (
    . "$SCRIPTS_DIR/comm-lib.sh" || exit 1
    . "$SCRIPTS_DIR/sot-fe-shared.sh" || exit 1
    cd "$WORK" || exit 1
    cygpath() { [ "$*" = "-m -l $(pwd -P)" ] && printf '%s\n' 'C:/a folder'; }
    _need_endpoint() { ENDPOINT=pipe:test; }
    sot_send() { printf '%s\n' "$1" > "$WORK/read-request"; reply shared.row_read '{"ok":true}'; }
    SOT_WORKSPACE_ID="$ROW" send_shared_read . >/dev/null || exit 1
    jq -e '.payload.here.folder == "C:/a folder"' "$WORK/read-request" >/dev/null || exit 1
)

case_outside_a_session_both_verbs_are_refused_before_an_endpoint() {
    local bad="" n
    stage_reply shared.row_read "$(reply shared.row_read '{"ok":true}')"; start_stub_daemon
    for args in "read" "change --stdin"; do
        # shellcheck disable=SC2086
        run_shared "$SETS" STUB_NAME=alpha-h -- $args
        { [ "$SH_RC" = 2 ] && contains "$SH_OUT" "SOT_WORKSPACE_ID is unset"; } || bad="$bad [$args no row: rc=$SH_RC out=$SH_OUT]"
    done
    n="$(sent_any)"; stop_stub_daemon
    [ -z "$bad" ] && [ "$n" = 0 ] || { echo "$bad sent=$n"; return 1; }
}

case_a_read_is_one_request_with_the_row_and_handle_and_a_project_only_when_named() {
    stage_reply shared.row_read "$(reply shared.row_read '{"ok":true,"workspace":"w1","me":{"member":"m1","name":"Ann"},"connected":true,"records":[],"names":{},"waiting":[],"conflicts":[],"refused":[]}')"
    start_stub_daemon
    run_shared "" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- read
    local n r h p; n="$(sent shared.row_read)"; r="$(req_field shared.row_read .payload.by.row)"; h="$(req_field shared.row_read '.payload.by | keys | join(",")')"
    p="$(req_field shared.row_read '.payload | has("project")')"
    run_shared "" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- read "Drift project"
    local named; named="$(req_field shared.row_read .payload.project | tail -n 1)"
    stop_stub_daemon
    [ "$n" = 1 ] && [ "$r" = "$ROW" ] && [ "$h" = row ] && [ "$p" = false ] && [ "$named" = "Drift project" ] && [ "$SH_RC" = 0 ] \
        || { echo "n=$n row=$r by_keys=$h has_project=$p named=$named rc=$SH_RC"; return 1; }
}

case_a_read_prints_the_header_then_one_line_for_each_record_and_each_own_change() {
    local payload='{"ok":true,"workspace":"w1","me":{"member":"m1","name":"Ann"},"connected":true,"records":[{"kind":"node","id":"n1","fields":{"name":"Drift"}},{"kind":"goal","id":"g1","fields":{"title":"caf\u00e9"}}],"names":{"m1":"Ann"},"waiting":[{"change_id":"w1"}],"conflicts":[{"change_id":"c1","field":"state"}],"refused":[{"change_id":"r1","words":"no"}]}'
    stage_reply shared.row_read "$(reply shared.row_read "$payload")"; start_stub_daemon
    run_shared "" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- read Drift
    stop_stub_daemon
    local lines; lines="$(printf '%s\n' "$SH_OUT" | wc -l | tr -d ' ')"
    [ "$SH_RC" = 0 ] && [ "$lines" = 6 ] \
        && [ "$(printf '%s\n' "$SH_OUT" | sed -n 1p | jq -r '.workspace + " " + .me.name + " " + (.connected|tostring)')" = "w1 Ann true" ] \
        && [ "$(printf '%s\n' "$SH_OUT" | sed -n 3p | jq -r '.fields.title')" = "café" ] \
        && [ "$(printf '%s\n' "$SH_OUT" | sed -n 4p | jq -r '.waiting.change_id')" = w1 ] \
        && [ "$(printf '%s\n' "$SH_OUT" | sed -n 5p | jq -r '.conflict.field')" = state ] \
        && [ "$(printf '%s\n' "$SH_OUT" | sed -n 6p | jq -r '.refused.words')" = no ] \
        && ! printf '%s' "$SH_OUT" | LC_ALL=C grep -q '[^ -~]' \
        || { echo "rc=$SH_RC lines=$lines out=$SH_OUT"; return 1; }
}

case_a_read_refusal_has_its_words_and_exit_2_and_an_older_daemon_is_told_so() {
    local bad="" payload want
    while IFS='|' read -r payload want; do
        stage_reply shared.row_read "$(reply shared.row_read "$payload")"; start_stub_daemon
        run_shared "" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- read x
        stop_stub_daemon
        { [ "$SH_RC" = 2 ] && [ "$SH_OUT" = "$want" ]; } || bad="$bad [$payload: rc=$SH_RC out=$SH_OUT]"
    done <<'EOF'
{"error":"no active node named \"x\" is in this computer's copy of the workspace; run `sot-fe shared read` with no project to list them"}|refused: no active node named "x" is in this computer's copy of the workspace; run `sot-fe shared read` with no project to list them
{"error":"the shared workspace is not joined here: run sotd shared join"}|refused: the shared workspace is not joined here: run sotd shared join
{"error":"unknown op shared.row_read"}|refused: unsupported: the computer that runs your sessions runs an older Ship of Tools, which gives a session no access to the shared workspace
{"error":"a\u001b[31mred"}|refused: a [31mred
EOF
    [ -z "$bad" ] || { echo "$bad"; return 1; }
}

case_no_answer_to_a_read_is_exit_2_and_nothing_was_changed() {
    start_stub_daemon
    run_shared "" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- read
    stop_stub_daemon
    [ "$SH_RC" = 2 ] && contains "$SH_OUT" "Nothing was changed" || { echo "rc=$SH_RC out=$SH_OUT"; return 1; }
}

case_a_change_is_one_request_with_the_sets_and_no_via() {
    stage_reply shared.row_change "$(reply shared.row_change "$APPLIED")"; start_stub_daemon
    local body='{"verb":"change","via":"someone else","sets":[{"kind":"goal","id":"e1e2e3e4e5e6e7e8e9eaebecedeeef01","field":"title","expected":null,"value":"Ship \"it\" $HOME"}]}'
    run_shared "$body" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- change --stdin
    local n r h v s k; n="$(sent shared.row_change)"; r="$(req_field shared.row_change .payload.by.row)"; h="$(req_field shared.row_change '.payload.by | keys | join(",")')"
    v="$(req_field shared.row_change '.payload | tostring | contains("someone else")')"; s="$(req_field shared.row_change '.payload.sets[0].value')"
    k="$(req_field shared.row_change '.payload | keys | join(",")')"
    stop_stub_daemon
    [ "$SH_RC" = 0 ] && [ "$SH_OUT" = "applied 1 of 1 sets in change c1c2c3c4c5c6c7c8c9cacbcccdcecf01" ] && [ "$n" = 1 ] && [ "$r" = "$ROW" ] \
        && [ "$h" = row ] && [ "$v" = false ] && [ "$s" = 'Ship "it" $HOME' ] && [ "$k" = "by,sets" ] \
        || { echo "rc=$SH_RC out=$SH_OUT n=$n row=$r by_keys=$h via_sent=$v value=$s keys=$k"; return 1; }
}

case_a_conflict_prints_a_line_and_exits_4() {
    local payload='{"ok":true,"change_id":"c1","sets":2,"applied":1,"conflicts":[{"change_id":"c1","kind":"task","id":"t1","field":"state","mine":"done","stored":"open"}]}'
    stage_reply shared.row_change "$(reply shared.row_change "$payload")"; start_stub_daemon
    run_shared "$SETS" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- change --stdin
    stop_stub_daemon
    local want='applied 1 of 2 sets in change c1
conflict task t1 state: you set "done" and the server holds "open"; nothing of this set was changed'
    [ "$SH_RC" = 4 ] && [ "$SH_OUT" = "$want" ] || { echo "rc=$SH_RC out=$SH_OUT"; return 1; }
}

case_each_change_refusal_has_its_words_and_exit_code() {
    local bad="" payload want_rc want
    while IFS='|' read -r payload want_rc want; do
        stage_reply shared.row_change "$(reply shared.row_change "$payload")"; start_stub_daemon
        run_shared "$SETS" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- change --stdin
        local n; n="$(sent shared.row_change)"; stop_stub_daemon
        { [ "$SH_RC" = "$want_rc" ] && [ "$SH_OUT" = "$want" ] && [ "$n" = 1 ]; } || bad="$bad [$payload: rc=$SH_RC out=$SH_OUT sent=$n]"
    done <<'EOF'
{"error":"the server refused it: you may not change that node"}|2|refused: the server refused it: you may not change that node
{"error":"the server refused it: the server is older than this change: ask whoever runs the server to update it"}|2|refused: the server refused it: the server is older than this change: ask whoever runs the server to update it
{"error":"set 1 is not an object with kind, id, field, expected and value"}|2|refused: set 1 is not an object with kind, id, field, expected and value
{"error":"unknown op shared.row_change"}|2|refused: unsupported: the computer that runs your sessions runs an older Ship of Tools, which gives a session no access to the shared workspace
{"error":"the server has not confirmed the change yet; it is queued","queued":true}|3|unconfirmed: the server has not confirmed the change yet; it is queued
EOF
    [ -z "$bad" ] || { echo "$bad"; return 1; }
}

case_no_answer_to_a_change_is_one_request_and_exit_3() {
    start_stub_daemon
    run_shared "$SETS" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- change --stdin
    local n; n="$(sent shared.row_change)"; stop_stub_daemon
    [ "$SH_RC" = 3 ] && contains "$SH_OUT" "do not send it again" && [ "$n" = 1 ] || { echo "rc=$SH_RC sent=$n out=$SH_OUT"; return 1; }
}

case_usage_errors_send_nothing_and_exit_1() {
    local bad="" args input n
    stage_reply shared.row_read "$(reply shared.row_read '{"ok":true}')"; stage_reply shared.row_change "$(reply shared.row_change "$APPLIED")"; start_stub_daemon
    for args in "" "list" "read a b" "read --stdin" "change" "change x --stdin" "change --stdin --thread 1.000000" "read --thread 1.000000" "change --stdin --fe h"; do
        # shellcheck disable=SC2086
        run_shared "$SETS" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- $args
        [ "$SH_RC" = 1 ] || bad="$bad [$args: rc=$SH_RC out=$SH_OUT]"
    done
    # Input that is no object with sets: usage, nothing sent.
    for input in "" "not json" "[]" '{"sets":"x"}' '{"verb":"change"}'; do
        run_shared "$input" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- change --stdin
        [ "$SH_RC" = 1 ] || bad="$bad [input $input: rc=$SH_RC out=$SH_OUT]"
    done
    n="$(sent_any)"; stop_stub_daemon
    [ -z "$bad" ] && [ "$n" = 0 ] || { echo "$bad sent=$n"; return 1; }
}

case_free_text_is_on_no_jq_command_line() {
    stage_reply shared.row_change "$(reply shared.row_change "$APPLIED")"; start_stub_daemon
    : > "$WORK/jq-argv.log"
    run_shared '{"sets":[{"kind":"note","id":"e1e2e3e4e5e6e7e8e9eaebecedeeef04","field":"text","expected":null,"value":"ZQMARKERZ"}]}' SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- change --stdin
    local calls hits; calls="$(tr -cd '\0' < "$WORK/jq-argv.log" | wc -c)"; hits="$(grep -ac ZQMARKERZ "$WORK/jq-argv.log")"
    stop_stub_daemon
    [ "$SH_RC" = 0 ] && [ "$calls" -gt 0 ] && [ "$hits" = 0 ] || { echo "rc=$SH_RC jq_args=$calls argv_lines_with_the_text=$hits"; return 1; }
}

case_a_session_works_from_any_folder_of_its_own_whatever_comm_context_names_there() {
    local root="$WORK/rowroot" bad="" n where args
    git init -q "$root" 2>/dev/null && mkdir -p "$root/plain/sub" "$WORK/data" || return 2
    git -C "$root" -c user.name=t -c user.email=t@example.org commit -q --allow-empty -m x
    git -C "$root" worktree add -q "$WORK/wt" 2>/dev/null || return 2
    stage_reply shared.row_read "$(reply shared.row_read '{"ok":true}')"; stage_reply shared.row_change "$(reply shared.row_change "$APPLIED")"; start_stub_daemon
    root="$(cd "$root" && pwd -P)"
    # The row's root names a handle; a worktree of it, a folder of data and a subfolder that is no checkout do not.
    for where in "$WORK/wt" "$WORK/data" "$root/plain/sub"; do
        for args in "read ." "read Drift" "change --stdin"; do
            SH_DIR="$where"
            # shellcheck disable=SC2086
            run_shared "$SETS" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h STUB_ROOT="$root" -- $args
            [ "$SH_RC" = 0 ] || bad="$bad [$args in $(basename "$where"): rc=$SH_RC out=$SH_OUT]"
        done
    done
    SH_DIR=""
    n="$(sent shared.row_read)+$(sent shared.row_change)"; stop_stub_daemon
    [ -z "$bad" ] && [ "$n" = 6+3 ] || { echo "$bad sent=$n"; return 1; }
}

case_a_dot_sends_where_the_session_is_and_no_project() {
    local repo="$WORK/checkout" top sub n p h f path remotes has_project
    git init -q "$repo" 2>/dev/null && mkdir -p "$repo/docs/guide" || return 2
    git -C "$repo" remote add origin 'git@example.org:acme/widget.git'
    git -C "$repo" remote add mirror 'https://mirror.example.net/acme/widget'
    git -C "$repo" remote set-url --push mirror 'https://push.example.net/not-a-fetch-url'
    stage_reply shared.row_read "$(reply shared.row_read '{"ok":true}')"; start_stub_daemon
    top="$(cd "$repo" && pwd -P)"
    SH_DIR="$repo/docs/guide"
    run_shared "" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- read .
    n="$(sent shared.row_read)"
    f="$(req_field shared.row_read .payload.here.folder)"; path="$(req_field shared.row_read .payload.here.path)"
    remotes="$(req_field shared.row_read '.payload.here.remotes | join(" ")')"; has_project="$(req_field shared.row_read '.payload | has("project")')"
    # The top of the checkout has an empty path; a folder outside git has none and no remotes.
    SH_DIR="$repo"; run_shared "" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- read .
    p="$(req_field shared.row_read .payload.here.path | tail -n 1)"
    SH_DIR="$WORK"; run_shared "" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- read .
    h="$(req_field shared.row_read '.payload.here | [.folder, .path, (.remotes | length)] | join(",")' | tail -n 1)"
    SH_DIR=""
    stop_stub_daemon
    [ "$n" = 1 ] && [ "$f" = "$top/docs/guide" ] && [ "$path" = docs/guide ] && [ "$has_project" = false ] \
        && contains "$remotes" 'git@example.org:acme/widget.git' && contains "$remotes" 'https://mirror.example.net/acme/widget' \
        && ! contains "$remotes" push.example.net && [ -z "$p" ] && [ "$h" = "$(cd "$WORK" && pwd -P),,0" ] \
        || { echo "n=$n folder=$f path=$path project_sent=$has_project remotes=$remotes top_path=$p outside=$h"; return 1; }
}

case_a_dot_with_a_stray_argument_or_no_session_sends_nothing() {
    local n
    stage_reply shared.row_read "$(reply shared.row_read '{"ok":true}')"; start_stub_daemon
    run_shared "" SOT_WORKSPACE_ID=$ROW STUB_NAME=alpha-h -- read . x
    local rc1=$SH_RC
    run_shared "" STUB_NAME=alpha-h -- read .
    n="$(sent_any)"; stop_stub_daemon
    [ "$rc1" = 1 ] && [ "$SH_RC" = 2 ] && [ "$n" = 0 ] || { echo "rc1=$rc1 rc2=$SH_RC sent=$n"; return 1; }
}

case_each_wait_is_past_the_daemons_own_bounds() {
    local svc="$SCRIPT_DIR/../../rust/backend/src/shared_service.rs" shared="$SCRIPT_DIR/../sot-fe/sot-fe-shared.sh" store within change read
    secs() { sed -n "s/^\(pub(crate) \)\{0,1\}const $1: Duration = Duration::from_secs(\([0-9]*\));.*/\2/p" "$svc"; }
    store="$(secs STORE_WAIT)"; within="$(secs ROW_WITHIN)"
    change="$(sed -n '/^send_shared_change()/,/^}/s/.*TIMEOUT:-\([0-9]*\)}.*/\1/p' "$shared")"
    read="$(sed -n '/^send_shared_read()/,/^}/s/.*TIMEOUT:-\([0-9]*\)}.*/\1/p' "$shared")"
    [ -n "$store" ] && [ -n "$within" ] && [ -n "$change" ] && [ -n "$read" ] \
        && [ "$change" -ge $((store + within + store + 5)) ] && [ "$read" -ge $((store + 5)) ] \
        || { echo "store=$store within=$within change_wait=$change read_wait=$read"; return 1; }
}

check "outside a session both verbs send nothing"                                              case_outside_a_session_both_verbs_are_refused_before_an_endpoint
check "a pipe read sends the native project folder"                                            case_pipe_read_uses_native_folder
check "a read is one shared.row_read with the row and the handle, and a project only when named" case_a_read_is_one_request_with_the_row_and_handle_and_a_project_only_when_named
check "a read prints a header, each record and each own change on one ASCII line"             case_a_read_prints_the_header_then_one_line_for_each_record_and_each_own_change
check "a read refusal prints its words with exit 2, and an older daemon is told so"           case_a_read_refusal_has_its_words_and_exit_2_and_an_older_daemon_is_told_so
check "no answer to a read is exit 2, nothing changed"                                         case_no_answer_to_a_read_is_exit_2_and_nothing_was_changed
check "a change is one shared.row_change with the sets and no via"                             case_a_change_is_one_request_with_the_sets_and_no_via
check "a held-back set prints a conflict line and exits 4"                                     case_a_conflict_prints_a_line_and_exits_4
check "each change refusal prints its words and exits with its code"                           case_each_change_refusal_has_its_words_and_exit_code
check "no answer to a change is one request, never two, and exit 3"                            case_no_answer_to_a_change_is_one_request_and_exit_3
check "a usage error or input that is no sets sends nothing and exits 1"                       case_usage_errors_send_nothing_and_exit_1
check "the free text is on no jq command line"                                                 case_free_text_is_on_no_jq_command_line
check "a session works from a worktree, a data folder or a subfolder, whatever comm-context names there" case_a_session_works_from_any_folder_of_its_own_whatever_comm_context_names_there
check "a dot sends the folder, its path in the checkout and every remote, and no project; outside git no remotes" case_a_dot_sends_where_the_session_is_and_no_project
check "a dot with another argument, or outside a session, sends nothing" case_a_dot_with_a_stray_argument_or_no_session_sends_nothing
check "each wait is past the daemon's own bounds, with a margin"                               case_each_wait_is_past_the_daemons_own_bounds

echo ""
echo "$PASS passed, $FAIL failed, $SKIP skipped"
[ "$FAIL" -eq 0 ]
