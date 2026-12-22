# lib-home-guard.sh — every test-*.sh under comm/ sources this before any
# command but `set`, and test-rm-guard.sh fails a suite that does not (test code only; never
# deployed). A suite's setup deletes registry.json and inbox files, so a comm
# home that resolved to the live one would wipe the fleet's registry and inboxes.
#
# Sourcing records the live comm homes: $HOME/.sot-comm, the account's own
# home as the system records it plus /.sot-comm (`~name` for `id -un`, which
# reads getpwnam on every platform; a HOME swapped by env -i or by an earlier
# guard is not the live folder; a name not starting [A-Za-z_] or outside [A-Za-z0-9._-] records none), on Windows
# also the account's profile folder plus /.sot-comm from the registry (Git Bash's getpwnam answers with a HOME set
# before bash started, as the box harness sets it: `db_home: env windows …`, hosted run 38387089840),
# and any inherited SOT_COMM_HOME. It then drops the host's comm identity and
# its daemon route: SOT_COMM_HOME, SOT_COMM_NAME, SOT_COMM_SELF_FILE,
# SOT_WORKSPACE_ID, SOT_SOCKET and every exported *_ENDPOINT, plus the host
# session's CLAUDE_CODE_SESSION_ID, which the hooks key their tick files on
# ahead of SOT_WORKSPACE_ID (inherited, it merged a suite's per-run keys into
# one and throttled every run after the first). It then closes the daemon
# discovery routes comm-lib.sh has beyond those variables, so a suite can never
# reach a live daemon by rediscovery (that once sent a test frame to the real
# one): SOTD_BIN and SOT_WORKSPACE are unset, XDG_RUNTIME_DIR (and, once
# guard_fresh_home runs, TMPDIR) point at fresh directories, LOCALAPPDATA is
# under the guard's own directory, and a directory of refusing `sotd`,
# `sotd.exe`, `pgrep`, `powershell.exe`, `pwsh` and `pwsh.exe` stubs (exit 97)
# leads PATH: on Windows the library takes SOTD_BIN or LOCALAPPDATA's sotd.exe and
# probes its pipe through that binary, so LOCALAPPDATA holds a copy of the refusing
# sotd.exe and discovery finds nothing that answers. Every stub sotd, the guard's (those
# stubs and guard_bridge_stub's) and each one a suite writes, carries GUARD_EMPTY_WALK right
# after its #! (a suite's own stand-in for the walk itself, SIMWIN's or a faked Windows
# box's, answers with that walk): it answers one question, `ancestors --from <pid>`, with
# an empty walk and exit 0, and hands two commands, `work-state` and `comm`, to the built sotd
# (GUARD_SOTD: SOT_TEST_SOTD, else $CARGO_TARGET_DIR/debug/sotd, else the tree's
# rust/target/debug/sotd): rows' one work-state write and messaging's commands, which read and
# write only the suite's own comm home and find no daemon (the routes below are closed). From
# guard_fresh_home on, GUARD_SOTD is the suite's own copy: cargo removes and links target/debug/sotd
# again at each cargo test of a daemon test, so a suite beside one met calls that found no sotd. The
# agent-layer walk is the built sotd's own (rust/backend/src/comm/identity/layers.rs).
# `ssh` is not stubbed: it only dials an endpoint
# discovery produced, and suites run them against sockets and hosts of their own.
# A self-test sources the tree's comm-lib.sh and calls sot_daemon_endpoint,
# sot_relay_endpoint and _sot_windows_local_pipe (on every host); if any
# prints or succeeds, or the library does not load, the suite stops with FATAL
# before any test runs. Right after the
# suite makes its mktemp work directory and names its comm home, before any
# other command, it calls:
#   guard_fresh_home WORK            HOME becomes WORK/test-home, fresh, so the
#                                    suite's own cleanup of WORK removes it;
#                                    the discovery guard moves under WORK too,
#                                    with the suite's own copy of the built sotd
#   guard_refuse_live_home HOME_DIR  FATAL and exit 2 when HOME_DIR, the
#                                    suite's comm home, is empty, or equals or
#                                    lies under a recorded live home
#   guard_stage_bin DIR              stage-bin.sh lays the comm scripts flat in
#                                    DIR/staged-bin, in the repo's form
#                                    (comm-lib.sh beside its parts), and prints
#                                    that path; the suite runs its scripts from there
# Paths compare physically (cd -P); the part of a path that does not exist yet
# is kept as written, so a live home that does not exist (as on CI) compares as
# its literal path.
# A suite that pins a row-shaped identity (a self file named <host>__<id>.txt, or
# SOT_WORKSPACE_ID with no self file) runs a gated comm script only beneath that
# row's capsule (PROTOCOL.md's row rule), so the file also defines
#   in_row ID CMD...                 run CMD beneath a stand-in for row ID's capsule
# The path need not exist: the walk reads only the command line. CMD must be an
# executable (a script or a binary), not a shell function of the suite; exported
# variables reach it, unexported ones do not. Linux and macOS only: a Windows walk names the
# executable, which `exec -a` cannot change.
_GUARD_LIVE=("$HOME/.sot-comm")
_GUARD_ACCT="" _GUARD_USER="$(id -un 2>/dev/null)"
case "$_GUARD_USER" in
    ''|[!A-Za-z_]*|*[!A-Za-z0-9._-]*) ;;
    *) eval "_GUARD_ACCT=~$_GUARD_USER" ;;  # the name is checked: no shell syntax, and no ~-, ~+ or ~0 form
esac
case "$_GUARD_ACCT" in /*) _GUARD_LIVE+=("$_GUARD_ACCT/.sot-comm") ;; *) _GUARD_ACCT="" ;; esac
# Windows: the profile folder is the account's ProfileImagePath, keyed by its SID, which Windows' own whoami gives (by
# full path: Git Bash's whoami shadows it). Neither reads HOME or USERPROFILE.
_GUARD_PROFILE=""
if command -v cygpath > /dev/null 2>&1; then
    _guard_sid="$(MSYS2_ARG_CONV_EXCL='*' "$(cygpath -u "${SYSTEMROOT:-C:\Windows}")/System32/whoami.exe" /user /fo csv /nh \
        2>/dev/null | tr -d '\r' | sed -n 's/.*,"\(S-1-[0-9-]*\)"$/\1/p')"
    _guard_pip="/proc/registry/HKEY_LOCAL_MACHINE/SOFTWARE/Microsoft/Windows NT/CurrentVersion/ProfileList/$_guard_sid/ProfileImagePath"
    if [ -n "$_guard_sid" ] && [ -r "$_guard_pip" ]; then
        _GUARD_PROFILE="$(cygpath -u "$(tr -d '\0' < "$_guard_pip")")" && _GUARD_LIVE+=("$_GUARD_PROFILE/.sot-comm")
    fi
fi
[ -z "${SOT_COMM_HOME:-}" ] || _GUARD_LIVE+=("$SOT_COMM_HOME")
unset SOT_COMM_HOME SOT_COMM_NAME SOT_COMM_SELF_FILE SOT_WORKSPACE_ID SOT_SOCKET CLAUDE_CODE_SESSION_ID SOT_HOSTS SOT_BACKEND_LABEL XDG_CONFIG_HOME
for _guard_v in $(compgen -e); do
    case "$_guard_v" in *_ENDPOINT) unset "$_guard_v" ;; esac
done
unset _guard_v

# GUARD_SOTD — the built sotd a stub hands `work-state` to (see above); empty when none is built, and a stub then
# fails that command saying so.
GUARD_SOTD=""
for _guard_c in "${SOT_TEST_SOTD:-}" "${CARGO_TARGET_DIR:+$CARGO_TARGET_DIR/debug/sotd}" \
                "$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/rust/target/debug/sotd"; do
    for _guard_x in "$_guard_c" "$_guard_c.exe"; do
        if [ -n "$_guard_c" ] && [ -f "$_guard_x" ] && [ -x "$_guard_x" ]; then GUARD_SOTD="$_guard_x"; break 2; fi
    done
done
unset _guard_c _guard_x
_GUARD_BUILT="$GUARD_SOTD"
export GUARD_SOTD

# GUARD_EMPTY_WALK — the lines every stub sotd carries right after its #! (see above).
GUARD_EMPTY_WALK='[ "${1:-} ${2:-}" != "ancestors --from" ] || exit 0
case "${1:-}" in work-state|comm) exec "${GUARD_SOTD:?no built sotd for $1: build it or set SOT_TEST_SOTD}" "$@" ;; esac'

# guard_bridge_stub DIR — writes DIR/sotd and DIR/sotd.exe, a suite's stand-in for `sotd stdio-bridge --endpoint` (the
# library opens every local endpoint through that bridge, ADR 0049 User isolation), and prints DIR/sotd. With
# `stdio-bridge --endpoint unix:<path>` it carries stdin to the socket the suite serves at <path> and its replies back,
# and with `pipe:<name>`, on a suite's faked Windows box, it does the same to the socket in GUARD_PIPE_SOCKET. Like the
# real bridge it exits at the end of its input, and it exits 1 with one stderr line when it cannot connect. It checks
# no account: rust/backend/tests/shell_dial.rs pins the real bridge's check. Anything else exits 97, as the guard's
# refusing stubs do.
guard_bridge_stub() {
    mkdir -p "$1" || return 1
    { printf '#!/usr/bin/env bash\n%s\n' "$GUARD_EMPTY_WALK"; cat <<'STUB'
[ "${1:-}" = stdio-bridge ] && [ "${2:-}" = --endpoint ] || exit 97
case "${3:-}" in
    unix:*) sock="${3#unix:}" ;;
    pipe:*) sock="${GUARD_PIPE_SOCKET:-}" ;;
    *) exit 97 ;;
esac
exec python3 -c '
import os, socket, sys, threading
s = socket.socket(socket.AF_UNIX)
try:
    s.connect(sys.argv[1])
except OSError as e:
    sys.stderr.write("sotd stdio-bridge: %s: %s\n" % (sys.argv[1], e))
    sys.exit(1)
def replies():
    while True:
        b = s.recv(65536)
        if not b:
            os._exit(0)
        sys.stdout.buffer.write(b)
        sys.stdout.buffer.flush()
threading.Thread(target=replies, daemon=True).start()
while True:
    b = sys.stdin.buffer.read1(65536)
    if not b:
        os._exit(0)
    s.sendall(b)
' "$sock"
STUB
    } > "$1/sotd" || return 1
    chmod +x "$1/sotd" && cp "$1/sotd" "$1/sotd.exe" || return 1
    printf '%s\n' "$1/sotd"
}

_guard_fatal() { echo "lib-home-guard: FATAL $*" >&2; [ -z "${_GUARD_BOOT:-}" ] || rm -rf "${_GUARD_BOOT:?}"; exit 1; }

# _guard_self_test DIR — the tree's own comm-lib.sh must find no daemon and no hub.
_guard_self_test() {
    local lib fn out rc
    lib="$(dirname "${BASH_SOURCE[0]}")/../lib/comm-lib.sh"
    [ -r "$lib" ] || _guard_fatal "daemon discovery cannot be checked: no $lib"
    for fn in sot_daemon_endpoint sot_relay_endpoint _sot_windows_local_pipe; do
        out="$( export SOT_COMM_HOME="$1/comm"; . "$lib" >/dev/null 2>&1 || exit 99; "$fn" 2>/dev/null )" && rc=0 || rc=$?
        if [ "$rc" -eq 0 ] || [ -n "$out" ] || [ "$rc" -eq 99 ]; then
            _guard_fatal "daemon discovery is reachable ($fn: rc=$rc out='$out')"
        fi
    done
}

# _guard_close_discovery DIR [tmp] — the run's own scratch under DIR, refusing
# stubs first on PATH, then the self-test. Called again by guard_fresh_home.
_guard_close_discovery() {
    local d="$1" s
    mkdir -p "$d/bin" "$d/run" "$d/tmp" "$d/comm" "$d/localappdata" && chmod 700 "$d/run" || _guard_fatal "no scratch directory $d"
    for s in sotd sotd.exe pgrep powershell.exe pwsh pwsh.exe; do
        { printf '#!/bin/sh\n'
          case "$s" in sotd|sotd.exe) printf '%s\n' "$GUARD_EMPTY_WALK" ;; esac
          printf 'echo "lib-home-guard: refused daemon discovery ($0 $*)" >&2\nexit 97\n'; } > "$d/bin/$s" \
            && chmod +x "$d/bin/$s" || _guard_fatal "cannot install the $s stub"
    done
    mkdir -p "$d/localappdata/sot/bin" && cp "$d/bin/sotd.exe" "$d/localappdata/sot/bin/sotd.exe" \
        || _guard_fatal "cannot install LOCALAPPDATA's sotd.exe stub"
    unset SOTD_BIN SOT_SOCKET SOT_WORKSPACE_ID SOT_COMM_SELF_FILE SOT_COMM_NAME SOT_WORKSPACE
    [ -z "${_GUARD_STUBS:-}" ] || PATH="${PATH//$_GUARD_STUBS:/}"
    _GUARD_STUBS="$d/bin"
    export PATH="$_GUARD_STUBS:$PATH" XDG_RUNTIME_DIR="$d/run" LOCALAPPDATA="$d/localappdata"
    [ -z "${2:-}" ] || export TMPDIR="$d/tmp"
    _guard_self_test "$d"
}
_GUARD_BOOT="$(mktemp -d)" || _guard_fatal "no scratch directory"
_guard_close_discovery "$_GUARD_BOOT"

_guard_phys() {  # PATH
    local d="${1%/}" rest=""
    while [ ! -d "$d" ]; do
        case "$d" in */?*) ;; *) printf '%s\n' "$1"; return 0 ;; esac
        rest="/${d##*/}$rest"; d="${d%/*}"
    done
    printf '%s%s\n' "$(cd -P -- "$d" 2>/dev/null && pwd -P || printf '%s' "$d")" "$rest"
}

# _guard_own_sotd DIR: GUARD_SOTD becomes this suite's own name for the built sotd, in DIR: a hard link, which keeps the
# file a build unlinks, or a copy where DIR is on another filesystem. Nothing when no sotd is built.
_guard_own_sotd() {
    local own
    [ -n "$_GUARD_BUILT" ] || return 0
    own="$1/${_GUARD_BUILT##*/}"
    mkdir -p "$1" && { ln -L "$_GUARD_BUILT" "$own" 2>/dev/null || cp "$_GUARD_BUILT" "$own"; } \
        || _guard_fatal "cannot take the suite's own copy of $_GUARD_BUILT"
    GUARD_SOTD="$own"
}

guard_fresh_home() {  # WORK
    [ -n "${1:-}" ] && [ -d "$1" ] && mkdir -p "$1/test-home" \
        || { echo "FATAL: no work directory to hold a fresh HOME (got: '${1:-}')" >&2; exit 2; }
    export HOME="$1/test-home"
    _guard_close_discovery "$1/guard" tmp
    _guard_own_sotd "$1/guard/built"
    [ -z "${_GUARD_BOOT:-}" ] || rm -rf "${_GUARD_BOOT:?}"
    _GUARD_BOOT=""
}

guard_refuse_live_home() {  # HOME_DIR
    local home live
    [ -n "${1:-}" ] || { echo "FATAL: this suite names no comm home of its own" >&2; exit 2; }
    home="$(_guard_phys "$1")"
    for live in "${_GUARD_LIVE[@]}"; do
        case "$home/" in
            "$(_guard_phys "$live")/"*)
                echo "FATAL: the comm home $1 is, or lies under, the live comm home $live — refusing to run" >&2
                exit 2 ;;
        esac
    done
}

guard_stage_bin() {  # DIR : prints DIR/staged-bin, the comm scripts laid out flat
    local out
    out="$(bash "$(dirname "${BASH_SOURCE[0]}")/stage-bin.sh" "$1/staged-bin" 2>&1)" || _guard_fatal "$out"
    printf '%s\n' "$1/staged-bin"
}

in_row() {  # ID CMD... : run CMD beneath a stand-in for row ID's capsule
    local id="$1"; shift
    ( exec -a sot-capsule bash -c 'shift; "$@"; exit $?' _ "/in-row/state/workspaces/$id" "$@" )
}
