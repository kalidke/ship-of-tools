#!/usr/bin/env bash
# test-sot-fe-version.sh — hermetic suite for `sot-fe version` (ADR 0030 §8
# decision 31, cross-referenced ADR 0043 decision 31: "every runtime answers
# what build it is"). No bats dependency, no real daemon: a STUB unix-socket
# daemon answers `version.query` / `workspace.list` with canned replies this
# file controls, so every case is deterministic and fast.
#
# The stub is a persistent `nc -klU` listener fed through a FIFO this script
# keeps a writer fd open on for its whole lifetime (so nc's own read side
# never sees a transient EOF between the two requests one `sot-fe version`
# call makes) plus a `tail -F`-driven watcher that inspects each request
# line's `.op` and writes back whichever canned reply that case pre-staged —
# content-addressed, so it needs no assumption about which of the two ops
# `sot-fe version` asks for first. Never touches a real ~/.sot-comm (a temp
# $SOT_COMM_HOME) or any real daemon socket.
#
# Usage: agents/tests/test-sot-fe-version.sh
# Exit: 0 if every case PASSes, 1 if any FAILs.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-home-guard.sh" || exit 2   # never the live comm home
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-wait.sh" || exit 2

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

WORK="$(mktemp -d "${TMPDIR:-/tmp}/sot-fe-version-test-XXXXXX")"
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

# check DESC FN — mirrors test-join-disambiguation.sh's own runner exactly:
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
# stage_reply OP JSON_LINE — pre-stage the canned reply the watcher sends
# back the next time it sees a request whose `.op` is OP. Must be called
# BEFORE start_stub_daemon (the watcher script embeds the staged replies at
# start time — this suite's cases are all "decide the whole conversation up
# front", never mid-flight reconfiguration).
declare -A STAGED_REPLY
stage_reply() {
    STAGED_REPLY["$1"]="$2"
}

# start_stub_daemon — bind $SOCK (fresh path each call) and arm the
# content-addressed watcher over the currently-staged replies. Blocks
# briefly to let nc actually bind before any caller connects.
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

    # Freeze the currently-staged replies as plain files, one per op —
    # a DIRECT write, never shell-quoted code generation, so a reply
    # containing quotes/backslashes (real JSON) can never break the
    # backgrounded watcher below.
    local op
    for op in "${!STAGED_REPLY[@]}"; do
        printf '%s' "${STAGED_REPLY[$op]}" > "$repliesdir/$op.json"
    done

    # Keep a writer fd open on the fifo for nc's whole `-k` lifetime (see
    # this file's header doc) — opened BEFORE nc so nc's own open-for-read
    # never blocks waiting for a first writer.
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

    # Bounded wait for the socket to actually exist (nc binds it near-
    # instantly; this just guards a slow-scheduling CI box).
    await test -S "$SOCK" || echo "stub daemon socket never appeared: $SOCK" >&2
}

stop_stub_daemon() {
    # The watcher is a subshell whose `tail -F | while` members outlive a
    # kill of the subshell alone and keep this script's stdout open — a
    # caller piping the suite (`| tail`) then never sees EOF — so each step
    # ends as the whole process group it leads.
    end_group "$STUB_WATCHER_PID"
    end_group "$STUB_NC_PID"
    { exec 3>&-; } 2>/dev/null || true
    STUB_NC_PID=""
    STUB_WATCHER_PID=""
    STAGED_REPLY=()
}

# run_version [ARGS...] — invoke `sot-fe version --endpoint unix:$SOCK` with
# a short timeout (the stub replies near-instantly; a real hang here means a
# genuine bug, not a slow daemon). Sets VER_OUT / VER_RC.
VER_OUT=""; VER_RC=0
run_version() {
    VER_OUT="$("$SOT_FE" version --endpoint "unix:$SOCK" --timeout 5 "$@" 2>&1)"
    VER_RC=$?
}

# --- cases -----------------------------------------------------------------

case_matching_pair_prints_the_phase_verbatim() {
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0-dev+abc1234","protocol":1,"lane_build":"abc1234def","lane_proto":1},"clients":[{"client_id":"fe-1","app_version":"0.6.0-dev+abc1234","protocol":1,"connected_at":1}]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[{"workspace_id":"ws1","slug":"research","label":"","project_root":"/p","session_name":"t","kernel_running":false,"is_default":false,"runtime":"capsule","state_dir":"/sd","phase":"ready"}]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "unix:$SOCK" || { echo "  daemon row must be labeled by the resolved endpoint: $VER_OUT"; return 1; }
    contains "$VER_OUT" "protocol 1" || { echo "  missing daemon protocol: $VER_OUT"; return 1; }
    contains "$VER_OUT" "client fe-1" || { echo "  missing attached-client row: $VER_OUT"; return 1; }
    contains "$VER_OUT" "row research" || { echo "  missing capsule row: $VER_OUT"; return 1; }
    contains "$VER_OUT" "ready" || { echo "  expected the row's phase printed verbatim: $VER_OUT"; return 1; }
    contains "$VER_OUT" "matches" && { echo "  no derived verdict column expected: $VER_OUT"; return 1; }
    return 0
}

case_current_daemon_prints_no_empty_build_cell() {
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.7.0+abc1234","protocol":4,"lane_build":"","host":"host-a"},"clients":[]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "protocol 4 (host host-a" || { echo "  missing the daemon's protocol and host: $VER_OUT"; return 1; }
    contains "$VER_OUT" "lane proto" && { echo "  obsolete lane field: $VER_OUT"; return 1; }
    return 0
}

case_legacy_daemon_prints_its_wire_protocol() {
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0-dev+abc1234","protocol":1,"lane_build":"abc1234def"},"clients":[]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "protocol 1" || { echo "  missing daemon protocol: $VER_OUT"; return 1; }
    contains "$VER_OUT" "lane proto" && { echo "  obsolete lane field: $VER_OUT"; return 1; }
    return 0
}

case_active_and_idle_frontends_print_their_state() {
    # topology plan §F step 1: a client with a self-reported declared
    # `name` (plus `role`/`host`) gets its own "role@host ... active|idle"
    # row instead of the generic "client <id>" one — the declared handle
    # itself is dropped from the label, `role@host` is what answers "which
    # frontend am I on" without reading a log. No idle AGE (deleted
    # 2026-09-08 review, finding 6): the roster only ever says which one,
    # if any, is active.
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0-dev+abc1234","protocol":1,"lane_build":"abc1234def","lane_proto":1},"clients":[{"client_id":"fe-a","app_version":"0.6.0-dev+abc1234","protocol":1,"host":"host-a","role":"fe","name":"fe@host-a","active":true},{"client_id":"fe-b","app_version":"0.6.0-dev+abc1234","protocol":1,"host":"host-b","role":"fe","name":"fe@host-b","active":false}]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "fe@host-a" || { echo "  missing the active frontend's row: $VER_OUT"; return 1; }
    contains "$VER_OUT" "fe@host-b" || { echo "  missing the idle frontend's row: $VER_OUT"; return 1; }
    contains "$VER_OUT" "active" || { echo "  expected the active frontend marked active: $VER_OUT"; return 1; }
    contains "$VER_OUT" "idle" || { echo "  expected the other frontend marked idle: $VER_OUT"; return 1; }
    return 0
}

case_version_names_the_daemons_own_host() {
    # topology plan §F step 1: `DaemonVersion.host` -- the endpoint row's
    # build cell must name the daemon's OWN declared host (distinct from
    # any client's `.host`), so "which frontend/daemon am I on" is
    # answerable from this one command without reading a log.
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0-dev+abc1234","protocol":1,"lane_build":"abc1234def","lane_proto":1,"host":"hub-host"},"clients":[]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "host hub-host" || { echo "  missing the daemon's own declared host: $VER_OUT"; return 1; }
    return 0
}

case_version_daemon_predating_host_field_prints_a_placeholder() {
    # `#[serde(default)]` on the Rust side: a daemon predating topology
    # plan §F step 1 answers version.query with no `.daemon.host` at all --
    # must still exit 0 with a placeholder, never crash on the missing key.
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0","protocol":1,"lane_build":"xyz","lane_proto":1},"clients":[]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "host ?" || { echo "  expected a host placeholder for a daemon predating the field: $VER_OUT"; return 1; }
    return 0
}

case_untargeted_relaunch_carries_no_target_field_and_exits_2_without_resolved_target() {
    # --fe is OPTIONAL for relaunch. With none given, the wire request must
    # carry NO `target` field at all -- the daemon fills one in from the
    # active frontend, or leaves it absent. This daemon's ack has no
    # `resolved_target` at all (2026-09-08 review, design point E: this is
    # ALSO exactly the shape an old, pre-this-field daemon answers with) --
    # `sot-fe` must fail visibly (exit 2) rather than report success for a
    # relaunch nobody could have executed (every FE refuses an undirected
    # one anyway; this is the old-daemon/no-active-frontend path finding 7
    # and finding 8 both asked for).
    stage_reply "fe.command.send" '{"v":1,"id":1,"kind":"res","op":"fe.command.send","payload":{"ok":true}}'
    start_stub_daemon
    local reqlog="$WORK/req-$STUBN.log"
    local out rc
    out="$("$SOT_FE" relaunch --endpoint "unix:$SOCK" --timeout 5 2>&1)"
    rc=$?
    stop_stub_daemon

    [ "$rc" -eq 2 ] || { echo "  expected exit 2 (no resolved_target -> fail visibly), got $rc. Output:\n$out"; return 1; }
    contains "$out" "--fe" || { echo "  expected a --fe hint in the failure message: $out"; return 1; }
    local req
    req="$(grep '"op":"fe.command.send"' "$reqlog" | tail -n1)"
    [ -n "$req" ] || { echo "  no fe.command.send request reached the stub daemon. Output:\n$out"; return 1; }
    printf '%s' "$req" | jq -e '(.payload | has("target")) | not' >/dev/null \
        || { echo "  an untargeted relaunch must carry no target field: $req"; return 1; }
    return 0
}

case_untargeted_relaunch_with_resolved_target_exits_0() {
    # The happy path this daemon's ack claims: an active frontend WAS
    # resolved, so relaunch went somewhere real -- exits 0 same as any
    # other successfully-delivered verb.
    stage_reply "fe.command.send" '{"v":1,"id":1,"kind":"res","op":"fe.command.send","payload":{"ok":true,"resolved_target":"fe@host-a"}}'
    start_stub_daemon
    local out rc
    out="$("$SOT_FE" relaunch --endpoint "unix:$SOCK" --timeout 5 2>&1)"
    rc=$?
    stop_stub_daemon

    [ "$rc" -eq 0 ] || { echo "  expected exit 0 when resolved_target is present, got $rc. Output:\n$out"; return 1; }
    return 0
}

case_an_open_while_the_window_used_last_is_away_names_that_computer_and_exits_2() {
    # The daemon sent the open to no window: the window the person used last is away (asleep or closed), and the ack
    # names its computer. sot-fe says so, names it, and exits 2, never "sent".
    stage_reply "fe.command.send" '{"v":1,"id":1,"kind":"res","op":"fe.command.send","payload":{"ok":true,"delivered_to":0,"away":"host-laptop"}}'
    start_stub_daemon
    local out rc
    out="$("$SOT_FE" open-url https://example.org/ --endpoint "unix:$SOCK" --timeout 5 2>&1)"
    rc=$?
    stop_stub_daemon

    [ "$rc" -eq 2 ] || { echo "  expected exit 2, got $rc. Output:\n$out"; return 1; }
    contains "$out" "host-laptop" || { echo "  expected the away computer named: $out"; return 1; }
    contains "$out" "is away" || { echo "  expected the reason: $out"; return 1; }
    contains "$out" "fe.command sent" && { echo "  must not report a send: $out"; return 1; }
    return 0
}

case_foreign_row_prints_the_phase_with_no_derived_verdict() {
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0-dev+abc1234","protocol":1,"lane_build":"abc1234def","lane_proto":1},"clients":[]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[{"workspace_id":"ws2","slug":"scratch","label":"","project_root":"/p2","session_name":"t2","kernel_running":false,"is_default":false,"runtime":"capsule","state_dir":"/sd2","phase":"foreign"}]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "row scratch" || { echo "  missing capsule row: $VER_OUT"; return 1; }
    contains "$VER_OUT" "foreign" || { echo "  missing foreign phase in the row: $VER_OUT"; return 1; }
    contains "$VER_OUT" "MISMATCH" && { echo "  no derived MISMATCH column expected -- 'foreign' IS the verdict: $VER_OUT"; return 1; }
    return 0
}

case_legacy_daemon_predating_version_query_prints_unknown_and_exits_0() {
    # The shape a daemon that predates version.query answers with:
    # server/dispatch.rs's generic `other =>` catch-all, the SAME op echoed back on
    # a `res` frame (never a transport failure) — `sot-fe version` must
    # treat this as "daemon predates this op", not a failure.
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"error":"unknown op: version.query"}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0 against a legacy daemon, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "unknown" || { echo "  expected 'unknown' for the daemon's version/build: $VER_OUT"; return 1; }
    return 0
}

case_workspace_list_failure_after_successful_version_query_exits_2() {
    # Codex review, should-fix: unlike version.query's legacy exception, a
    # daemon new enough to answer version.query has no excuse for a failed
    # workspace.list -- capsule rows must never silently vanish into a
    # successful-looking, exit-0 output.
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0","protocol":1,"lane_build":"xyz","lane_proto":1},"clients":[]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"error":"kaboom","code":"internal"}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 2 ] || { echo "  expected exit 2 on a failed workspace.list, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "workspace.list" || { echo "  expected the failed op named in the output: $VER_OUT"; return 1; }
    contains "$VER_OUT" "kaboom" || { echo "  expected the daemon's own error text surfaced: $VER_OUT"; return 1; }
    return 0
}

case_comm_scripts_row_reads_the_installed_version_file() {
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0","protocol":1,"lane_build":"xyz","lane_proto":1},"clients":[]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    printf 'deadbeef9\n' > "$SOT_COMM_HOME/VERSION"
    start_stub_daemon
    run_version
    stop_stub_daemon

    contains "$VER_OUT" "comm scripts" || { echo "  missing comm scripts row: $VER_OUT"; return 1; }
    contains "$VER_OUT" "deadbeef9" || { echo "  comm scripts row didn't read \$SOT_COMM_HOME/VERSION: $VER_OUT"; return 1; }
    return 0
}

case_comm_scripts_row_prints_unknown_when_the_stamp_is_missing() {
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0","protocol":1,"lane_build":"xyz","lane_proto":1},"clients":[]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    rm -f "${SOT_COMM_HOME:?}/VERSION"
    start_stub_daemon
    run_version
    stop_stub_daemon

    contains "$VER_OUT" "comm scripts" || { echo "  missing comm scripts row: $VER_OUT"; return 1; }
    printf '%s\n' "$VER_OUT" | grep -qE '^comm scripts +unknown *$' \
        || { echo "  expected 'unknown' (not 'not installed') with no VERSION file: $VER_OUT"; return 1; }
    return 0
}

case_declared_sessions_print_indented_under_their_fe_row_and_columns_stay_intact() {
    # Session-listing brief decision 2: a client with a non-null
    # `sessions` array gets one INDENTED line per entry immediately under
    # its own three-column row -- and that row's own three columns must
    # stay BYTE-IDENTICAL (anchored regex, nothing appended) to what an
    # older, session-less client's row looks like — the new field must
    # not perturb the existing wire contract this verb's own header
    # comment pins.
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0-dev+abc1234","protocol":1,"lane_build":"abc1234def","lane_proto":1},"clients":[{"client_id":"fe-a","app_version":"0.6.0-dev+abc1234","protocol":1,"host":"host-a","role":"fe","name":"fe@host-a","active":true,"sessions":[{"handle":"agent-1@host-a","state":"working","summary":"reading a brief","status_at":""},{"handle":"agent-2@host-a","state":"idle","summary":"","status_at":""}]}]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    printf '%s\n' "$VER_OUT" | grep -qE '^fe@host-a[[:space:]]+0\.6\.0-dev\+abc1234[[:space:]]+active$' \
        || { echo "  fe@host-a's own three columns must stay byte-identical: $VER_OUT"; return 1; }
    printf '%s\n' "$VER_OUT" | grep -qF '  @agent-1@host-a [working] reading a brief' \
        || { echo "  missing the first declared session's indented line: $VER_OUT"; return 1; }
    printf '%s\n' "$VER_OUT" | grep -qF '  @agent-2@host-a [idle]' \
        || { echo "  missing the second declared session's indented line: $VER_OUT"; return 1; }
    return 0
}

case_absent_sessions_key_prints_the_declares_no_sessions_placeholder() {
    # `sessions` absent entirely (an older frontend, or a frontend box
    # running no daemon at all) must NOT read as "declared, empty" -- the
    # never-declared/declared-empty distinction the brief exists to keep
    # legible, surfaced here as its own indented line.
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0-dev+abc1234","protocol":1,"lane_build":"abc1234def","lane_proto":1},"clients":[{"client_id":"fe-a","app_version":"0.6.0-dev+abc1234","protocol":1,"host":"host-a","role":"fe","name":"fe@host-a","active":true}]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "declares no sessions" \
        || { echo "  expected the never-declared placeholder line: $VER_OUT"; return 1; }
    return 0
}

case_a_mail_link_does_not_claim_its_computer_declares_no_sessions() {
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.7.0","protocol":1},"clients":[{"client_id":"fe-a","app_version":"0.7.0","host":"host-a","role":"fe","name":"fe@host-a","active":true,"sessions":null},{"client_id":"link-a","app_version":"0.7.0","host":"host-a","role":"link","name":"link@host-a","active":false,"sessions":null}]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    local window_detail link_detail
    window_detail="$(printf '%s\n' "$VER_OUT" | awk '/^fe@host-a[[:space:]]/ { getline; print; exit }')"
    link_detail="$(printf '%s\n' "$VER_OUT" | awk '/^link@host-a[[:space:]]/ { getline; print; exit }')"
    contains "$window_detail" "declares no sessions" \
        || { echo "  the window keeps its undeclared-sessions line: $VER_OUT"; return 1; }
    contains "$link_detail" "declares no sessions" \
        && { echo "  a mail link declares no session list: $VER_OUT"; return 1; }
    contains "$link_detail" "mail link; its sessions are listed under its window" \
        || { echo "  the link must explain where to find its sessions: $VER_OUT"; return 1; }
    return 0
}

case_a_window_on_the_daemons_own_computer_points_to_its_list() {
    # A window declares its sessions to every daemon but its own computer's, whose rows they are.
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.7.0","protocol":4,"host":"host-a"},"clients":[{"client_id":"fe-a","app_version":"0.7.0","host":"host-a","role":"fe","name":"fe@host-a","active":true},{"client_id":"fe-b","app_version":"0.6.6","host":"host-b","role":"fe","name":"fe@host-b","active":false}]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    local own_detail far_detail
    own_detail="$(printf '%s\n' "$VER_OUT" | awk '/^fe@host-a[[:space:]]/ { getline; print; exit }')"
    far_detail="$(printf '%s\n' "$VER_OUT" | awk '/^fe@host-b[[:space:]]/ { getline; print; exit }')"
    [ "$own_detail" = "  (the window of this daemon's own computer: comm-list.sh there lists its sessions)" ] \
        || { echo "  the daemon's own computer's window must point to that computer's list: $VER_OUT"; return 1; }
    contains "$far_detail" "declares no sessions" \
        || { echo "  another computer's window keeps its undeclared-sessions line: $VER_OUT"; return 1; }
    return 0
}

case_daemon_uptime_prints_in_the_build_column() {
    # Session-listing brief: `uptime_s` is what makes a daemon restart's
    # forgetting of the disconnected-box map VISIBLE -- 10800s = 3h.
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0-dev+abc1234","protocol":1,"lane_build":"abc1234def","lane_proto":1,"uptime_s":10800},"clients":[]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "up 3h" || { echo "  expected the daemon's uptime in the build column: $VER_OUT"; return 1; }
    return 0
}

case_daemon_predating_uptime_field_prints_no_up_suffix() {
    # `#[serde(default)]` on the Rust side: an absent `uptime_s` must
    # NOT print "up 0" (indistinguishable from a fresh boot) -- omitted
    # entirely, still exit 0.
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0-dev+abc1234","protocol":1,"lane_build":"abc1234def","lane_proto":1},"clients":[]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "up " && { echo "  a daemon predating uptime_s must not print an 'up ...' suffix: $VER_OUT"; return 1; }
    return 0
}

case_the_update_line_prints_what_the_daemon_tells_and_nothing_for_an_older_daemon() {
    # Wire guarantee 16: `DaemonVersion.update_line`, the daemon's own line of the state of its update. One line under
    # the daemon's row prints it as sent: the words are the wire's, never worded again in shell.
    local empty='{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    local daemon line
    update_line_of() {
        stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":'"$1"',"clients":[]}}'
        stage_reply "workspace.list" "$empty"
        start_stub_daemon
        run_version
        stop_stub_daemon
        line="$(printf '%s\n' "$VER_OUT" | grep '^update')"
    }

    update_line_of '{"app_version":"0.7.3","protocol":4,"lane_build":"","host":"host-a","update":{"phase":"ready","version":"0.7.4"},"update_line":"0.7.4 ready: applies when Ship of Tools is next started on that computer"}'
    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    [ "$line" = "update               0.7.4 ready: applies when Ship of Tools is next started on that computer" ] \
        || { echo "  the update line is not the daemon's own words: '$line' in: $VER_OUT"; return 1; }
    printf '%s\n' "$VER_OUT" | grep -A1 "^unix:$SOCK " | tail -n 1 | grep -q '^update ' \
        || { echo "  the update line must sit under the daemon's row: $VER_OUT"; return 1; }

    # The words are the daemon's for every phase: an up-to-date computer reads so, with the check's age, and never
    # the wire's phase name.
    update_line_of '{"app_version":"0.7.3","protocol":4,"lane_build":"","update":{"phase":"none","checked_s":10800},"update_line":"up to date (checked 3 h ago)"}'
    [ "$line" = "update               up to date (checked 3 h ago)" ] || { echo "  expected the daemon's line: $VER_OUT"; return 1; }

    # A daemon is another computer's program: a newline or an escape sequence in what it sends adds no row and
    # reaches the terminal as spaces.
    update_line_of '{"app_version":"0.7.3","protocol":4,"lane_build":"","update_line":"9.9.9 not applied: armed over 9.9.7\nforged-row 9.9.9 up \u001b[2K\u001b[31mRED\r; it no longer fits"}'
    [ "$line" = "update               9.9.9 not applied: armed over 9.9.7 forged-row 9.9.9 up  [2K [31mRED ; it no longer fits" ] \
        || { echo "  a control byte or a second row reached the output: $(printf '%s' "$VER_OUT" | od -c | head -20)"; return 1; }
    [ "$(printf '%s' "$VER_OUT" | LC_ALL=C tr -d -c '\033\015' | wc -c | tr -d ' ')" = 0 ] \
        || { echo "  an escape or a carriage return reached the terminal: $(printf '%s' "$VER_OUT" | od -c | head -20)"; return 1; }
    printf '%s\n' "$VER_OUT" | grep -q '^forged-row' && { echo "  a reason forged a row: $VER_OUT"; return 1; }

    # An older daemon sends no line, and a value that is no line is not printed as one: no update line, exit 0. The
    # state's fields alone are never worded here.
    for daemon in '{"app_version":"0.7.3","protocol":4,"lane_build":""}' \
                  '{"app_version":"0.7.3","protocol":4,"lane_build":"","update":{"phase":"ready","version":"0.7.4"}}' \
                  '{"app_version":"0.7.3","protocol":4,"lane_build":"","update_line":7}' \
                  '{"app_version":"0.7.3","protocol":4,"lane_build":"","update_line":{"phase":"ready"}}' \
                  '{"app_version":"0.7.3","protocol":4,"lane_build":"","update_line":""}'; do
        update_line_of "$daemon"
        [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0 for $daemon, got $VER_RC. Output:\n$VER_OUT"; return 1; }
        [ -z "$line" ] || { echo "  no update line expected for $daemon: $VER_OUT"; return 1; }
        contains "$VER_OUT" "comm scripts" || { echo "  the report must still run to its end for $daemon: $VER_OUT"; return 1; }
    done
    return 0
}

case_a_disconnected_box_prints_its_own_fe_line_with_no_sessions_beneath_it() {
    # Session-listing brief, amendment 2's final form: the box's SESSIONS
    # left with its connection, but the box itself is retained as one
    # "not connected since" line -- its own fe@<host>-prefixed row (so
    # comm-list.sh's `^fe@` extraction still captures it), never grouped
    # under an attached client's three columns, and no indented session
    # lines follow it.
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0-dev+abc1234","protocol":1,"lane_build":"abc1234def","lane_proto":1},"clients":[],"disconnected":[{"identity":"fe@host-b","since_s":720}]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    printf '%s\n' "$VER_OUT" | grep -qE '^fe@host-b +\(frontend not connected since 12m ago; its sessions cannot be listed\)$' \
        || { echo "  missing the disconnected box's own line: $VER_OUT"; return 1; }
    return 0
}

case_a_declared_empty_state_prints_no_state_recorded_not_idle() {
    # ADR 0043 decision 35: on a DECLARED row an empty state means the
    # registry entry was pruned when the run ended, not that the run is
    # quietly idle -- must never degrade to "[idle]".
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0-dev+abc1234","protocol":1,"lane_build":"abc1234def","lane_proto":1},"clients":[{"client_id":"fe-a","app_version":"0.6.0-dev+abc1234","protocol":1,"host":"host-a","role":"fe","name":"fe@host-a","active":true,"sessions":[{"handle":"agent-1@host-a","state":"","summary":"","status_at":""}]}]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "[—] no state recorded" \
        || { echo "  expected the no-state-recorded line, not a degraded [idle]: $VER_OUT"; return 1; }
    contains "$VER_OUT" "[idle]" && { echo "  a declared-empty state must never print as [idle]: $VER_OUT"; return 1; }
    return 0
}

case_declared_empty_sessions_prints_no_sessions_not_nothing() {
    # Review blocker 2 (cut for rc9.8): `.sessions[]` over an empty (but
    # non-null) array yields NO jq output at all, so a box that declared
    # and has nothing to report printed nothing -- indistinguishable from
    # before this feature existed. The brief rules `(no sessions)`.
    stage_reply "version.query" '{"v":1,"id":2,"kind":"res","op":"version.query","payload":{"daemon":{"app_version":"0.6.0-dev+abc1234","protocol":1,"lane_build":"abc1234def","lane_proto":1},"clients":[{"client_id":"fe-a","app_version":"0.6.0-dev+abc1234","protocol":1,"host":"host-a","role":"fe","name":"fe@host-a","active":true,"sessions":[]}]}}'
    stage_reply "workspace.list" '{"v":1,"id":3,"kind":"res","op":"workspace.list","payload":{"workspaces":[]}}'
    start_stub_daemon
    run_version
    stop_stub_daemon

    [ "$VER_RC" -eq 0 ] || { echo "  expected exit 0, got $VER_RC. Output:\n$VER_OUT"; return 1; }
    contains "$VER_OUT" "(no sessions)" \
        || { echo "  a declared-empty box must print '(no sessions)', not nothing: $VER_OUT"; return 1; }
    return 0
}

# --- run ---------------------------------------------------------------

check "a matching pair prints daemon/client rows and the row's phase verbatim, no verdict" case_matching_pair_prints_the_phase_verbatim
check "a current daemon prints its protocol and host, with no empty build cell"           case_current_daemon_prints_no_empty_build_cell
check "an older daemon prints its wire protocol and still exits 0" case_legacy_daemon_prints_its_wire_protocol
check "an active and an idle frontend print their role@host and active|idle state"          case_active_and_idle_frontends_print_their_state
check "the version reply names the daemon's own declared host"                             case_version_names_the_daemons_own_host
check "a daemon predating the host field prints a placeholder and still exits 0"           case_version_daemon_predating_host_field_prints_a_placeholder
check "an untargeted relaunch sends no target and exits 2 without a resolved_target"        case_untargeted_relaunch_carries_no_target_field_and_exits_2_without_resolved_target
check "an untargeted relaunch with a resolved_target in the ack exits 0"                    case_untargeted_relaunch_with_resolved_target_exits_0
check "an open while the window used last is away names that computer and exits 2"         case_an_open_while_the_window_used_last_is_away_names_that_computer_and_exits_2
check "a foreign-phase capsule row prints its phase with no derived verdict column"        case_foreign_row_prints_the_phase_with_no_derived_verdict
check "a daemon that predates version.query prints 'unknown' and still exits 0"            case_legacy_daemon_predating_version_query_prints_unknown_and_exits_0
check "a workspace.list failure after a successful version.query reports it and exits 2"   case_workspace_list_failure_after_successful_version_query_exits_2
check "the comm scripts row reads the installed \$SOT_COMM_HOME/VERSION file"              case_comm_scripts_row_reads_the_installed_version_file
check "the comm scripts row prints 'unknown' when the VERSION stamp is missing"            case_comm_scripts_row_prints_unknown_when_the_stamp_is_missing
check "declared sessions print indented under their fe row, columns stay intact"           case_declared_sessions_print_indented_under_their_fe_row_and_columns_stay_intact
check "an absent sessions key prints the never-declared placeholder line"                  case_absent_sessions_key_prints_the_declares_no_sessions_placeholder
check "a mail link points to its window while the window keeps its missing-sessions line" case_a_mail_link_does_not_claim_its_computer_declares_no_sessions
check "the window of the daemon's own computer points to that computer's list"             case_a_window_on_the_daemons_own_computer_points_to_its_list
check "the daemon's uptime prints in the build column"                                     case_daemon_uptime_prints_in_the_build_column
check "a daemon predating the uptime field prints no 'up' suffix"                          case_daemon_predating_uptime_field_prints_no_up_suffix
check "the update line prints what the daemon tells, and nothing for an older daemon"      case_the_update_line_prints_what_the_daemon_tells_and_nothing_for_an_older_daemon
check "a disconnected box prints its own fe line with no sessions beneath it"               case_a_disconnected_box_prints_its_own_fe_line_with_no_sessions_beneath_it
check "a declared empty state prints 'no state recorded', never degraded to [idle]"        case_a_declared_empty_state_prints_no_state_recorded_not_idle
check "a declared-empty sessions list prints '(no sessions)', not nothing"                 case_declared_empty_sessions_prints_no_sessions_not_nothing

echo ""
echo "$PASS passed, $FAIL failed, $SKIP skipped"
[ "$FAIL" -eq 0 ]
