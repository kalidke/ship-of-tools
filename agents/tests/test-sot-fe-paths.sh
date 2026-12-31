#!/usr/bin/env bash
# test-sot-fe-paths.sh — an absolute path a session gives `sot-fe preview` or `sot-nav.sh preview` is made relative to
# its root whatever its spelling. On Windows git prints its root as C:/..., a native daemon spells a row's root C:\...,
# and the shell spells a path /c/... or /tmp/..., so the two are compared in the one spelling a folder has on the box:
# comm-lib's sot_relative_to over sot_native_path, the library's one `cygpath -m -l`. Linux has no cygpath, and there the
# paths compare as written. Here a stand-in cygpath (and a git that prints its root through it, as Git for Windows
# does) shows the Windows arm; the real ones ran only in the tmp workflows' hosted steps (W7, W8, W9), and no CI job
# runs this suite on Windows. Sections 4 to 6 read what sot-fe sends from a recording socket in this suite's own work
# directory, never a real ~/.sot-comm.
#
# Usage: agents/tests/test-sot-fe-paths.sh     Exit: 0 if every case PASSes, 1 if any FAILs.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-home-guard.sh" || exit 2   # never the live comm home

WORK="$(mktemp -d "${TMPDIR:-/tmp}/sot-fe-paths-test-XXXXXX")"
if [ -z "$WORK" ] || [ ! -d "$WORK" ]; then
    echo "FATAL: mktemp did not produce a usable work directory (got: '$WORK')" >&2
    exit 1
fi
WORK="$(cd "$WORK" && pwd -P)" || exit 1   # git's spelling: the Windows arm's stand-in C:/ paths follow no link
trap 'rm -rf "${WORK:?}"' EXIT

export SOT_COMM_HOME="$WORK/home"
guard_fresh_home "$WORK"; guard_refuse_live_home "$SOT_COMM_HOME"
SCRIPTS_DIR="$(guard_stage_bin "$WORK")" || exit 2
export SOTD_BIN="$(guard_bridge_stub "$WORK/bridge")"
[ -x "$SOTD_BIN" ] || exit 2
mkdir -p "$SOT_COMM_HOME"

PASS=0
FAIL=0
LAST_OUT="$WORK/last.out"   # what the last child run through lib, sent or probe_root_sent printed: a FAIL line shows it
: > "$LAST_OUT"
ok()  { PASS=$((PASS + 1)); echo "PASS: $1"; }
bad() { FAIL=$((FAIL + 1)); echo "FAIL: $1"; [ ! -s "$LAST_OUT" ] || { echo "  the last child printed:"; sed 's/^/    /' "$LAST_OUT"; }; }
check() { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1 (got '$2', want '$3')"; fi; }
has() { case "$2" in *"$3"*) ok "$1" ;; *) bad "$1 (no '$3' in: $2)" ;; esac; }

# Git Bash's `cygpath -m [-l]` as this suite needs it: \ becomes /; /tmp/X is C:/SHORT~1/X (the mount, as an 8.3 short
# name, as on the hosted runner); /c/X is C:/X; any other /X is C:/G/X (Git's own folder); a C:/X path stays as
# written; -l makes SHORT~1 the long name TempLong. A git whose `--show-toplevel` prints its root long, through it, as
# Git for Windows does; and a realpath that keeps a C:/ path as written, as Git Bash's does (hosted run 38385277932).
WIN="$WORK/win"
mkdir -p "$WIN"
cat > "$WIN/cygpath" <<'EOF'
#!/usr/bin/env bash
long=0
while [ "${1#-}" != "$1" ]; do case "$1" in -l) long=1 ;; -m) ;; *) exit 2 ;; esac; shift; done
p="$(printf '%s' "$1" | tr '\\' /)"
case "$p" in
    /tmp|/tmp/*) p="C:/SHORT~1${p#/tmp}" ;;
    /[a-zA-Z]/*) p="$(printf '%s' "${p:1:1}" | tr a-z A-Z):${p:2}" ;;
    /*) p="C:/G$p" ;;
esac
[ "$long" = 0 ] || p="${p//SHORT~1/TempLong}"
printf '%s\n' "$p"
EOF
REAL_GIT="$(command -v git)"
cat > "$WIN/git" <<EOF
#!/usr/bin/env bash
out="\$("$REAL_GIT" "\$@")" || exit \$?
case " \$* " in *" --show-toplevel "*) cygpath -m -l "\$out" ;; *) printf '%s\n' "\$out" ;; esac
EOF
REAL_REALPATH="$(command -v realpath)"
cat > "$WIN/realpath" <<EOF
#!/usr/bin/env bash
for a in "\$@"; do p="\$a"; done
case "\$p" in [A-Za-z]:/*) printf '%s\n' "\$p" ;; *) exec "$REAL_REALPATH" "\$@" ;; esac
EOF
chmod +x "$WIN/cygpath" "$WIN/git" "$WIN/realpath"
WIN_PATH="$WIN:$PATH"
NATIVE_CYGPATH=0; command -v cygpath > /dev/null 2>&1 && NATIVE_CYGPATH=1

# lib PATH FN ARG... — FN's answer from the staged comm-lib.sh with PATH, or "rc N" when it fails.
lib() {
    local p="$1" out rc; shift
    out="$(PATH="$p" bash -c '. "$1"; shift; "$@"' _ "$SCRIPTS_DIR/comm-lib.sh" "$@" 2> "$LAST_OUT")"; rc=$?
    if [ "$rc" = 0 ]; then printf '%s' "$out"; else printf '%s\n' "$out" >> "$LAST_OUT"; printf 'rc %s' "$rc"; fi
}

# 0. A failing case shows what the child printed: `lib` and `sent` keep the child's output, and a FAIL line carries it.
lib "$PATH" bash -c 'echo hidden-by-lib >&2; exit 3' > /dev/null
has "a failing lib call shows the child's stderr in the FAIL line" "$(bad probe)" "hidden-by-lib"
lib "$PATH" bash -c 'echo diagnosis-on-stdout; exit 3' > /dev/null
has "a failing lib call shows the child's stdout in the FAIL line" "$(bad probe)" "diagnosis-on-stdout"

# 1. The rule, one table: ROOT, PATH and the answer, in each spelling.
while IFS='|' read -r arm root path want; do
    [ -n "$arm" ] || continue
    case "$arm" in
        linux) [ "$NATIVE_CYGPATH" = 0 ] || { echo "SKIP: relative_to $root $path: this box has a cygpath"; continue; }; p="$PATH" ;;
        windows) p="$WIN_PATH" ;;
    esac
    check "relative_to ($arm) '$root' '$path'" "$(lib "$p" sot_relative_to "$root" "$path")" "$want"
done <<'TABLE'
linux|/r/proj|/r/proj/a/b|a/b
linux|/r/proj|/r/proj|.
linux|/r/proj/|/r/proj/a|a
linux|/r/proj|/r/projx/a|rc 1
linux|/r/proj|/o/a|rc 1
linux||/r/proj/a|rc 1
linux|/r/proj|a/b|a/b
linux||a|a
linux|/r/Proj|/r/proj/a|rc 1
windows|C:/r/proj|/c/r/proj/a/b|a/b
windows|C:/r/proj|C:\r\proj\a|a
windows|C:\r\proj|/c/r/proj|.
windows|C:/TempLong/x|/tmp/x/src/a.jl|src/a.jl
windows|C:/SHORT~1/x|C:/TempLong/x/a|a
windows|C:/r/proj|/c/r/projx/a|rc 1
windows|C:/r/proj|src/a|src/a
windows|C:/R/Proj|/c/r/proj/a/b|a/b
windows|c:/r/proj|/c/r/proj/a|a
windows|c:/r/proj|C:/R/Proj/Src/A.jl|Src/A.jl
windows|C:/R/Proj|/c/r/projx/a|rc 1
TABLE

# 1b. The walk's case fold (sot_relative_to, a link above PATH): on Windows `pwd -P` keeps the case a folder was typed in
# where it resolves no link, so ROOT in lower case resolves to itself in lower case, and gives the stored case through a
# junction, so PATH's folder resolves to ROOT's folder in the stored case; only the fold makes the two one. Hosted run
# 38625786065 on a real Windows runner is the proof (green with the fold, `refused` without); this is its model on a
# case-sensitive filesystem: `root` stands for the folder as typed, `Root` for it as stored, `lnk` for the junction, and an
# identity cygpath (the path as written, so the walk can enter it) puts _sot_below's fold in force.
mkdir -p "$WORK/cs/Root" "$WORK/cs/root" "$WORK/winid" && : > "$WORK/cs/Root/a.txt" && ln -s Root "$WORK/cs/lnk" || exit 2
cat > "$WORK/winid/cygpath" <<'EOF'
#!/usr/bin/env bash
for a in "$@"; do p="$a"; done
printf '%s\n' "$p"
EOF
chmod +x "$WORK/winid/cygpath"
check "relative_to (windows): a root typed in lower case, the path through a link to the stored case" \
    "$(lib "$WORK/winid:$PATH" sot_relative_to "$WORK/cs/root" "$WORK/cs/lnk/a.txt")" "a.txt"

# 2. sot_daemon_path keeps its contract on sot_native_path: a pipe: daemon gets cygpath -m -l's spelling, a failed or
# missing cygpath refuses, and any other daemon gets the path as written.
check "daemon_path: a pipe: daemon gets cygpath -m -l's spelling" \
    "$(ENDPOINT='pipe:\\.\pipe\x' lib "$WIN_PATH" sot_daemon_path /tmp/x)" "C:/TempLong/x"
check "daemon_path: a unix: daemon gets the path as written" \
    "$(ENDPOINT=unix:/s lib "$WIN_PATH" sot_daemon_path /tmp/x)" "/tmp/x"
if [ "$NATIVE_CYGPATH" = 0 ]; then
    check "daemon_path: a pipe: daemon with no cygpath refuses" "$(ENDPOINT='pipe:\\.\pipe\x' lib "$PATH" sot_daemon_path /tmp/x)" "rc 1"
else
    echo "SKIP: daemon_path with no cygpath: this box has one"
fi

# 2a. sot_native_path says why when cygpath fails: one stderr line naming the path and cygpath, and nothing on stdout.
mkdir -p "$WORK/badcyg"
printf '#!/usr/bin/env bash\necho "cygpath: no such mount" >&2\nexit 1\n' > "$WORK/badcyg/cygpath"; chmod +x "$WORK/badcyg/cygpath"
np_err="$(PATH="$WORK/badcyg:$PATH" bash -c '. "$1"; sot_native_path "$2" 2>&1 >/dev/null; echo "rc $?"' _ "$SCRIPTS_DIR/comm-lib.sh" /x/y\ z)"
has "native_path: a failing cygpath names the path" "$np_err" "/x/y z"
has "native_path: and cygpath's own words" "$np_err" "no such mount"
has "native_path: and still returns 1" "$np_err" "rc 1"
check "native_path: one line of why, then the status" "2" "$(printf '%s\n' "$np_err" | wc -l | tr -d ' ')"
check "native_path: a working stand-in prints nothing on stderr" "" \
    "$(PATH="$WIN_PATH" bash -c '. "$1"; sot_native_path "$2" 2>&1 >/dev/null' _ "$SCRIPTS_DIR/comm-lib.sh" /tmp/x)"

# 2b. sot_same_root, the one way a registry or self-file root is compared: A, B and its answer ("" is rc 0).
while IFS='|' read -r arm a b want; do
    [ -n "$arm" ] || continue
    case "$arm" in
        linux) [ "$NATIVE_CYGPATH" = 0 ] || { echo "SKIP: same_root $a $b: this box has a cygpath"; continue; }; p="$PATH" ;;
        windows) p="$WIN_PATH" ;;
    esac
    check "same_root ($arm) '$a' '$b'" "$(lib "$p" sot_same_root "$a" "$b")" "$want"
done <<'TABLE'
linux|/r/proj|/r/proj|
linux|/r/proj|/r/other|rc 1
windows|C:/r/proj|/c/r/proj|
windows|C:\r\proj|/c/r/proj|
windows|C:/TempLong/x|/tmp/x|
windows|C:/r/proj|/c/r/other|rc 1
windows|C:/R/Proj|/c/r/proj|
windows|c:/r/proj|C:\R\PROJ|
windows|C:/R/Proj|/c/r/projx|rc 1
linux|/r/Proj|/r/proj|rc 1
TABLE

# The identity's own root compare (a self file's root in the shell's spelling, or in another case) is messaging's, in
# sotd, which no stand-in cygpath reaches: rust/backend/src/comm/identity/paths_tests.rs holds every Windows spelling.

# 3. sot-nav.sh preview: the envelope's path, against a root in the shell's or the daemon's spelling.
nav() {  # PATH ROOT ARG — the envelope's path, or "rc N: <stderr>"
    local out rc
    out="$(PATH="$1" SOT_WORKSPACE=ws SOT_WORKSPACE_ROOT="$2" SOT_NAV_DRY_RUN=1 \
        bash "$SCRIPTS_DIR/sot-nav.sh" preview "$3" 2>"$WORK/nav.err")"; rc=$?
    if [ "$rc" = 0 ]; then printf '%s' "$out" | jq -r '.sot_ui.path'; else printf 'rc %s: %s' "$rc" "$(cat "$WORK/nav.err")"; fi
}
check "nav: an absolute path under the root" "$(nav "$PATH" /r/proj /r/proj/src/a.jl)" "src/a.jl"
check "nav: a relative path passes through" "$(nav "$PATH" /r/proj src/a.jl)" "src/a.jl"
check "nav: a path outside the root is refused" "$(nav "$PATH" /r/proj /o/a.jl)" \
    "rc 1: sot-nav: path '/o/a.jl' is not under workspace root '/r/proj'"
check "nav (windows): the daemon's C:\\ root and the shell's /c/ path" "$(nav "$WIN_PATH" 'C:\r\proj' /c/r/proj/src/a.jl)" "src/a.jl"
check "nav (windows): a C:\\ path under a C:\\ root" "$(nav "$WIN_PATH" 'C:\r\proj' 'C:\r\proj\src\a.jl')" "src/a.jl"
check "nav (windows): the root itself" "$(nav "$WIN_PATH" 'C:\r\proj' /c/r/proj)" "."
check "nav (windows): a root typed in lower case and git's spelling of a path" \
    "$(nav "$WIN_PATH" 'c:\r\proj' C:/R/Proj/src/a.jl)" "src/a.jl"

# 4. sot-fe preview: the path it sends, read by a socket that records what each connection sends until its request
# (the second line, after the hello) and then hangs up without an answer (for at most 300 s); or its refusal of a path
# outside the repo.
mkdir -p "$WORK/repo" "$WORK/elsewhere" && (cd "$WORK/repo" && "$REAL_GIT" init -q && : > a.txt) && : > "$WORK/elsewhere/x" || exit 2
REC="$WORK/rec.sock" RECLOG="$WORK/rec.log"
python3 -c '
import os, signal, socket, sys, threading
signal.alarm(300)
s = socket.socket(socket.AF_UNIX)
s.bind(sys.argv[1])
s.listen(8)
def record(c):
    seen = b""
    while b"fe.command.send" not in seen and seen.count(b"\n") < 2:
        b = c.recv(65536)
        if not b:
            break
        seen += b
        fd = os.open(sys.argv[2], os.O_WRONLY | os.O_APPEND | os.O_CREAT)
        os.write(fd, b)
        os.close(fd)
    c.close()
while True:
    threading.Thread(target=record, args=(s.accept()[0],), daemon=True).start()
' "$REC" "$RECLOG" &
REC_PID=$!
trap 'kill "$REC_PID" 2>/dev/null; rm -rf "${WORK:?}"' EXIT
for _ in $(seq 1 50); do [ -S "$REC" ] && break; sleep 0.1; done
[ -S "$REC" ] || { echo "FATAL: the recording socket did not bind"; exit 2; }
REFUSED="lies outside the folder of session ws"
FE_ROOT="$WORK/repo"
fe() {  # PATH ARG — the path sot-fe preview sends from $FE_CWD (the repo when unset), or "refused" when it refuses ARG
    local err
    : > "$RECLOG"
    err="$(cd "${FE_CWD:-$WORK/repo}" && PATH="$1" SOT_WORKSPACE=ws SOT_WORKSPACE_ROOT="$FE_ROOT" bash "$SCRIPTS_DIR/sot-fe" preview ws "$2" \
        --endpoint "unix:$REC" --timeout 1 2>&1 >/dev/null)"
    case "$err" in *"$REFUSED"*) printf 'refused'; return 0 ;; esac
    jq -r 'select(.op == "fe.command.send") | .payload.args.path' "$RECLOG" 2>/dev/null | head -n 1
}
check "fe: a path under the repo is sent relative" "$(fe "$PATH" "$WORK/repo/a.txt")" "a.txt"
check "fe: a relative path is sent as written" "$(fe "$PATH" a.txt)" "a.txt"
check "fe: a path outside the repo is refused" "$(fe "$PATH" "$WORK/elsewhere/x")" "refused"
check "fe (windows): git's C:/ root and the shell's path" "$(fe "$WIN_PATH" "$WORK/repo/a.txt")" "a.txt"
win_file="$(PATH="$WIN_PATH" cygpath -m "$WORK/repo/a.txt" | tr / '\\')"
# A file that is not there is refused before its path is looked at. Here the stand-in's C:/ path is a relative one, so it
# is made in the repo, where these cases run; and the other case of the folder is a link, where the filesystem tells the two.
f="$WORK/repo/${win_file//\\//}"; [ "$NATIVE_CYGPATH" = 1 ] || { mkdir -p "${f%/*}" && : > "$f"; } || exit 2
[ -e "$WORK/REPO" ] || ln -s repo "$WORK/REPO" || exit 2
check "fe (windows): a C:\\ path under git's C:/ root" "$(fe "$WIN_PATH" "$win_file")" "a.txt"
check "fe (windows): a path outside the repo is refused" "$(fe "$WIN_PATH" "$WORK/elsewhere/x")" "refused"
check "fe (windows): a path in another case than git's root" "$(fe "$WIN_PATH" "$WORK/REPO/a.txt")" "a.txt"

# 5. A path sent to a daemon inside a JSON payload, where Git Bash converts nothing: a pipe: daemon (a native Windows
# process; this suite's pipe goes to the recording socket) gets cygpath -m -l's spelling, a unix: daemon the path as
# written. `sot-fe docs`, `sot-fe repl run` (with and without --fresh) and comm-probe's workspace.create. A --fresh run
# also carries no eval_id, so the daemon numbers it and announces it to every window, and it carries --origin.
export GUARD_PIPE_SOCKET="$REC"
PIPE='pipe:\\.\pipe\sot-paths-test'
sent() {  # OP JQ-PATH PATH CMD... — the value at JQ-PATH of the OP request CMD sends, run from the repo with PATH
    local op="$1" q="$2" p="$3"; shift 3
    : > "$RECLOG"
    (cd "$WORK/repo" && PATH="$p" "$@" > "$LAST_OUT" 2>&1)
    jq -r --arg op "$op" "select(.op == \$op) | $q" "$RECLOG" 2>/dev/null | head -n 1
}
F="$WORK/repo/a.txt"
FW="$(PATH="$WIN_PATH" cygpath -m -l "$F")"
check "docs (windows): a pipe: daemon gets its spelling" \
    "$(sent fe.command.send .payload.args.path "$WIN_PATH" bash "$SCRIPTS_DIR/sot-fe" docs ws "$F" --browser --endpoint "$PIPE" --timeout 1)" "$FW"
check "docs: a unix: daemon gets the path as written" \
    "$(sent fe.command.send .payload.args.path "$PATH" bash "$SCRIPTS_DIR/sot-fe" docs ws "$F" --browser --endpoint "unix:$REC" --timeout 1)" "$F"
for shared_args in "" --shared; do
    want_shared=false; [ -z "$shared_args" ] || want_shared=true
    check "docs: the opener sends ${shared_args:---no-shared} as the shared right through fe.command" \
        "$(sent fe.command.send '.payload.args.shared | tojson' "$PATH" bash "$SCRIPTS_DIR/sot-fe" docs ws "$F" "${shared_args:---browser}" --endpoint "unix:$REC" --timeout 1)" "$want_shared"
done
check "docs: --shared goes with a reply scope and leaves it as sent" \
    "$(sent fe.command.send '[.payload.args.direct.scope, .payload.args.shared] | tojson' "$PATH" bash "$SCRIPTS_DIR/sot-fe" docs ws "$F" --direct-all --shared --endpoint "unix:$REC" --timeout 1)" '["all",true]'
for scope in none row all; do
    direct_args=(--browser)
    case "$scope" in row) direct_args=(--direct) ;; all) direct_args=(--direct-all) ;; esac
    want_scope="$(jq -nc --arg s "$scope" 'if $s == "row" then {scope:$s, workspace_id:"ws"} else {scope:$s} end')"
    check "docs: the opener sends the $scope reply scope through fe.command" \
        "$(sent fe.command.send '.payload.args.direct | tojson' "$PATH" bash "$SCRIPTS_DIR/sot-fe" docs ws "$F" "${direct_args[@]}" --endpoint "unix:$REC" --timeout 1)" "$want_scope"
done
check "repl run --fresh (windows): a pipe: daemon gets its spelling" \
    "$(sent repl.run_file .payload.path "$WIN_PATH" bash "$SCRIPTS_DIR/sot-fe" repl run ws-x "$F" --fresh --endpoint "$PIPE" --timeout 1)" "$FW"
check "repl run --fresh numbers no run: the daemon numbers it and announces it to every window" \
    "$(sent repl.run_file '.payload | has("eval_id")' "$PATH" bash "$SCRIPTS_DIR/sot-fe" repl run ws-x "$F" --fresh --endpoint "unix:$REC" --timeout 1)" "false"
check "repl run --fresh: --origin labels the run" \
    "$(sent repl.run_file .payload.origin "$PATH" bash "$SCRIPTS_DIR/sot-fe" repl run ws-x "$F" --fresh --origin tester --endpoint "unix:$REC" --timeout 1)" "tester"
check "repl run (windows): a pipe: daemon gets its spelling" \
    "$(sent repl.execute .payload.input.path "$WIN_PATH" bash "$SCRIPTS_DIR/sot-fe" repl run ws-x "$F" --endpoint "$PIPE" --timeout 1)" "$FW"
check "repl run: a unix: daemon gets the path as written" \
    "$(sent repl.execute .payload.input.path "$PATH" bash "$SCRIPTS_DIR/sot-fe" repl run ws-x "$F" --endpoint "unix:$REC" --timeout 1)" "$F"
probe_root_sent() {  # PATH ENDPOINT — the project_root comm-probe's workspace.create carries
    PATH="$1" ENDPOINT="$2" bash -c 'log="$2"; . "$1"; probe_request() { printf "%s\n" "$1" > "$log"; return 1; }
        probe_create probe-t > "$3" 2>&1; jq -r .payload.project_root "$log"' _ "$SCRIPTS_DIR/comm-probe.sh" "$WORK/probe-req" "$LAST_OUT"
}
check "probe (windows): a pipe: daemon gets its spelling" \
    "$(probe_root_sent "$WIN_PATH" "$PIPE")" "$(PATH="$WIN_PATH" cygpath -m -l "$SOT_COMM_HOME/probe/probe-t")"
check "probe: a unix: daemon gets the root as written" "$(probe_root_sent "$PATH" "unix:$REC")" "$SOT_COMM_HOME/probe/probe-t"

# 6. A link above the repo gives its folder two spellings: git prints the physical root, while the shell's cwd and a
# row's root keep the link (on macOS /tmp and /var lead into /private). A path in either spelling is sent relative, a
# link inside the repo stays as written, and a link into the repo from outside lands where it leads. The links are
# made here, so every box without a cygpath runs this, whatever its TMPDIR.
if [ "$NATIVE_CYGPATH" = 0 ]; then
    mkdir -p "$WORK/repo/sub" && : > "$WORK/repo/sub/b.txt" && ln -s . "$WORK/via" \
        && ln -s ../elsewhere "$WORK/repo/out" && ln -s repo/sub "$WORK/into" || exit 2
    G="$("$REAL_GIT" -C "$WORK/repo" rev-parse --show-toplevel)" V="$WORK/via/repo"
    check "link: git's root, the shell's path" "$(lib "$PATH" sot_relative_to "$G" "$V/sub/b.txt")" "sub/b.txt"
    check "link: the shell's root, git's path" "$(lib "$PATH" sot_relative_to "$V" "$G/sub/b.txt")" "sub/b.txt"
    check "link: the shell's root, git's root" "$(lib "$PATH" sot_relative_to "$V" "$G")" "."
    check "link: a link inside the repo stays as written" "$(lib "$PATH" sot_relative_to "$G" "$V/out/x")" "out/x"
    check "link: a link into the repo from outside" "$(lib "$PATH" sot_relative_to "$G" "$WORK/into/b.txt")" "sub/b.txt"
    check "link: a path outside the repo" "$(lib "$PATH" sot_relative_to "$G" "$WORK/via/elsewhere/x")" "rc 1"
    check "nav: the root as the row keeps it, git's path" "$(nav "$PATH" "$V" "$G/sub/b.txt")" "sub/b.txt"
    check "nav: git's root, the shell's path" "$(nav "$PATH" "$G" "$V/a.txt")" "a.txt"
    FE_CWD="$V"
    check "fe: from a cwd through the link, its path" "$(fe "$PATH" "$V/a.txt")" "a.txt"
    check "fe: from a cwd through the link, a link inside the repo" "$(fe "$PATH" "$V/out/x")" "out/x"
    check "fe: from a cwd through the link, a path outside" "$(fe "$PATH" "$WORK/via/elsewhere/x")" "refused"
    FE_CWD=""
else
    echo "SKIP: link cases: this box has a cygpath, and Git Bash's ln -s copies a folder"
fi

echo ""
echo "$PASS passed, $FAIL failed"
[ "$FAIL" -eq 0 ]
