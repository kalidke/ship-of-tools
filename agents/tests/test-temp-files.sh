#!/usr/bin/env bash
# test-temp-files.sh — no agents script leaves a file in its temporary folders ($TMPDIR and $XDG_RUNTIME_DIR), on
# success, on failure, killed, or ended by a signal, once or twice; a signal ends `sot-gh-auth.sh poll`, and a shell
# that runs comm-spawn.sh stops on a Ctrl-C, its rollback's outcome said. The method is comm/tests/lib-temp-files.sh;
# the messaging scripts' rows are comm/tests/test-temp-files.sh. It also holds the cleanup-trap rows of the two tools
# outside agents that follow the rule: scripts/install.sh, run from this checkout, and a copy of
# docs/tools/docs-media.sh in a folder of its own.
#
# HERMETIC: a temp $SOT_COMM_HOME, a stand-in daemon on a socket of the suite's own, the agents scripts from the staged
# bin; stand-in curl, gh and sleep for the sign-in, curl for the installer, ffprobe, ffmpeg and pkill for the media
# tool.
#
# Usage: agents/tests/test-temp-files.sh
# Exit: the count of failed rows.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-home-guard.sh" || exit 2   # never the live comm home
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-wait.sh" || exit 2
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-temp-files.sh" || exit 2

WORK="$(mktemp -d "${TMPDIR:-/tmp}/sot-temp-files-XXXXXX")"
[ -n "$WORK" ] && [ -d "$WORK" ] || { echo "FATAL: mktemp failed" >&2; exit 1; }
guard_fresh_home "$WORK"
SCRIPTS_DIR="$(guard_stage_bin "$WORK")" || exit 2
INSTALLER="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)/scripts/install.sh"
tf_setup "$WORK" || exit 2
# The comm home's path carries the mark, so comm-probe.sh's row root (under it) does.
export SOT_COMM_HOME="$WORK/home-$TF_MARK" SOT_COMM_TEST_HOST=testhost
guard_refuse_live_home "$SOT_COMM_HOME"
trap 'tf_daemon_stop; rm -rf "${WORK:?}"' EXIT
tf_daemon_start || exit 2
cd "$WORK" || exit 2
FE=("$SCRIPTS_DIR/sot-fe")
EP=(--endpoint "unix:$TF_SOCK")

echo "test-temp-files.sh (agents): $(bash --version | head -n 1)"

# --- sot-fe: each free-text value, ok, fail, kill --------------------------------------------------------------------
tf_table '{"pty.input":{"ok":true,"bytes":1,"runtime":"capsule","enter":"sent"},
           "fe.command.send":{"ok":true,"delivered_to":1,"resolved_target":"fe@testhost"},
           "repl.execute":{"outcome":"ok","run_id":1,"elapsed_ms":1},
           "repl.run_file":{"project_dir":"/p","project_source":"test","accepted":true},
           "workspace.list":{"workspaces":[{"workspace_id":"ws-1","slug":"t1","label":"t1","project_root":"'"$WORK"'/row"}]}}'
mkdir -p "$WORK/row/rel" && : > "$WORK/row/rel/a.png" || exit 2
for p in ok fail kill; do
    # The text goes out as base64, plain text that no jq call carries; the origin's rows fail and hang the same command.
    [ "$p" != ok ] || tf_row "A1 sot-fe type (the text)" "$p" "${FE[@]}" type ws-1 "$TF_SENT" --origin o "${EP[@]}"
    tf_row "A2 sot-fe notify" "$p" "${FE[@]}" notify "$TF_SENT" "${EP[@]}"
    tf_row "A3 sot-fe docs (the path)" "$p" "${FE[@]}" docs ws-1 "$TF_SENT" --direct-all "${EP[@]}"
    tf_row "A4 sot-fe preview (the caption)" "$p" "${FE[@]}" preview ws-1 rel/a.png --caption "$TF_SENT" "${EP[@]}"
    tf_row "A5 sot-fe repl run (the path)" "$p" "${FE[@]}" repl run ws-1 "$TF_SENT" "${EP[@]}"
    tf_row "A6 sot-fe repl run --fresh (the path)" "$p" "${FE[@]}" repl run ws-1 "$TF_SENT" --fresh "${EP[@]}"
    tf_row "A7 sot-fe repl eval (the code)" "$p" "${FE[@]}" repl eval ws-1 --code "$TF_SENT" "${EP[@]}"
    tf_row "A8 sot-fe repl eval (the origin)" "$p" "${FE[@]}" repl eval ws-1 --code x --origin "$TF_SENT" "${EP[@]}"
    tf_row "A9 sot-fe type (the origin)" "$p" "${FE[@]}" type ws-1 x --origin "$TF_SENT" "${EP[@]}"
done

# --- the row CLIs ------------------------------------------------------------------------------------------------------
# comm-spawn.sh: a root that carries the mark (the provisional row), then a label that does (the create request).
tf_table '{"version.query":{"daemon":{"host":"testhost"}},"workspace.list":{"workspaces":[]}}'
mkdir -p "$WORK/$TF_MARK/repo" "$WORK/repo2"
for p in fail kill; do
    tf_row "A10a comm-spawn (a root that carries the mark)" "$p" "$SCRIPTS_DIR/comm-spawn.sh" "$WORK/$TF_MARK/repo" \
        --agent none "${EP[@]}"
    tf_row "A10b comm-spawn (a label that carries the mark)" "$p" "$SCRIPTS_DIR/comm-spawn.sh" "$WORK/repo2" \
        --agent none --label "repo2-\"$TF_MARK" "${EP[@]}"
done

# comm-probe.sh up: the row root, then the typed line (sot_pty_input), then a join the stand-in never shows (exit 1).
tf_table '{"workspace.list":{"workspaces":[]},"workspace.create":{"workspace_id":"ws-9"},
           "pty.input":{"ok":true,"bytes":1,"runtime":"capsule","enter":"sent"}}'
for p in ok fail kill; do
    TF_WANT_RC=1 tf_row "A11 comm-probe up (the row root)" "$p" env SOT_SOCKET="$TF_SOCK" SOT_PROBE_READY_WAIT=0 \
        "$SCRIPTS_DIR/comm-probe.sh" up
done

# comm-bootstrap.sh: the nudge it types (sot_pty_input) carries the comm folder's bin path, which holds the mark.
env SOT_COMM_SELF_FILE="$WORK/self-boot" "$SCRIPTS_DIR/comm-join.sh" > /dev/null 2>&1 \
    || { echo "FATAL: the bootstrap's sender could not join" >&2; exit 2; }
tf_table '{"workspace.list":{"workspaces":[{"workspace_id":"ws-1","slug":"t1","label":"t1","agent":"claude"}]},
           "pty.input":{"ok":true,"bytes":1,"runtime":"capsule","enter":"sent"}}'
for p in ok fail kill; do
    tf_row "A12 comm-bootstrap (the nudge)" "$p" env SOT_COMM_SELF_FILE="$WORK/self-boot" SOT_SPAWN_ENDPOINT="unix:$TF_SOCK" \
        "$SCRIPTS_DIR/comm-bootstrap.sh" t1
done

# --- a request waiting on the daemon, ended by a signal ----------------------------------------------------------------
tf_table '{"pty.screen":"silent"}'
for s in TERM HUP INT; do tf_signal "A13 sot-fe screen (a request the daemon never answers)" "$s" "${FE[@]}" screen ws-1 "${EP[@]}"; done
# `shown`, `docs` and `preview` hold their connection in the main shell, not in a subshell of the request.
tf_table '{"fe.shown.read":"silent"}'
for s in TERM HUP INT; do tf_signal "A13b sot-fe shown (the connection of the main shell)" "$s" "${FE[@]}" shown "${EP[@]}"; done
TF_HOLD='sot-oneshot-*' tf_signal "A13c sot-fe shown (the signal twice)" HUP "${FE[@]}" shown "${EP[@]}"

# --- sot-gh-auth.sh poll -----------------------------------------------------------------------------------------------
# Stand-ins: gh is never signed in; sleep returns at once; curl answers the device-code request with the row's
# interval and expiry, and on a token call records how it got the device code, then blocks (TF_GH=block: the daemon's
# silent mark is its signal) or fails as a network error does (TF_GH=down).
GH="$WORK/gh-stub"; mkdir -p "$GH"
TF_SLEEP="$(command -v sleep)" && export TF_SLEEP || exit 2
printf '#!/bin/sh\ncase "$*" in *"auth status"*) exit 1 ;; esac\nexit 0\n' > "$GH/gh"
printf '#!/bin/sh\nexit 0\n' > "$GH/sleep"
cat > "$GH/curl" <<'CURL'
#!/usr/bin/env bash
url="" dc=""
for a in "$@"; do case "$a" in https://*) url="$a" ;; device_code@*) dc="${a#device_code@}" ;; esac; done
case "$url" in
    */login/device/code)
        printf '{"device_code":"DC-FAKE-0000","user_code":"ABCD-1234","verification_uri":"https://example.invalid/device","interval":1,"expires_in":3}' ;;
    */login/oauth/access_token)
        echo x >> "$TF_DIR/token-calls"
        if [ "$dc" = - ]; then cat > "$TF_DIR/dc-stdin"; else printf '%s\n' "$dc" > "$TF_DIR/dc-file"; fi
        case "$TF_GH" in
            block) : > "$TF_DIR/silent"; exec "$TF_SLEEP" 600 ;;
            *) exit 7 ;;
        esac ;;
esac
CURL
chmod +x "$GH"/*
gh_request() {
    env PATH="$GH:$PATH" bash "$SCRIPTS_DIR/sot-gh-auth.sh" request > /dev/null 2>&1 \
        || { echo "FATAL: sot-gh-auth.sh request failed" >&2; exit 2; }
    rm -f -- "$TF_DIR/token-calls" "$TF_DIR/dc-stdin" "$TF_DIR/dc-file"
}
gh_check() {  # the state file is gone, one token call per lap (from $1 to ${2:-$1}), the code came on stdin whole
    local bad=0 n
    [ ! -e "$SOT_COMM_HOME/gh-device-auth.json" ] || { echo "    the state file is still there"; bad=1; }
    [ "$(cat "$TF_DIR/dc-stdin" 2>/dev/null)" = DC-FAKE-0000 ] \
        || { echo "    curl did not read the device code whole from stdin (a file: $(cat "$TF_DIR/dc-file" 2>/dev/null))"; bad=1; }
    n=$(wc -l < "$TF_DIR/token-calls" | tr -d ' ')
    [ "$n" -ge "$1" ] && [ "$n" -le "${2:-$1}" ] || { echo "    $n token calls, want ${1}${2:+ to $2}"; bad=1; }
    return "$bad"
}
for s in TERM HUP INT; do
    gh_request
    tf_signal "G1 sot-gh-auth poll (a signal ends it)" "$s" env PATH="$GH:$PATH" TF_GH=block bash "$SCRIPTS_DIR/sot-gh-auth.sh" poll
    gh_check 1 || { echo "FAIL: G1 sot-gh-auth poll (a signal ends it) $s: after the signal"; TF_FAILED=$((TF_FAILED + 1)); }
done
gh_request
# The poll counts the code's age on the shell's whole-second clock (bash 3.2 has no finer one), and a lap whose request
# crosses a second boundary counts a second it did not spend, so a 3 s code gives up after two laps or three.
g2_check() {
    grep -q "timed out" "$TF_DIR/err" || { echo "    no 'timed out' line"; return 1; }
    gh_check 2 3
}
TF_WANT_RC=7 TF_CHECK=g2_check tf_row "G2 sot-gh-auth poll (the network down)" ok env PATH="$GH:$PATH" TF_GH=down \
    bash "$SCRIPTS_DIR/sot-gh-auth.sh" poll

# --- the same signal twice: a cleanup trap's rm must survive the second ------------------------------------------------
# As comm/tests/test-temp-files.sh's C9-C14: each row holds the trap's rm of its file (TF_HOLD) until the signal has
# reached the group a second time; the file must still go, and the script still ends by the signal. A row whose
# command needs a folder of stand-ins first on PATH puts it before the row's own PATH (FIRST), never the suite's: the
# held rm is on the row's.
FIRST=(sh -c 'PATH="$0:$PATH"; export PATH; exec "$@"')
gh_request
g3_check() {
    [ ! -e "$SOT_COMM_HOME/gh-device-auth.json" ] && return 0
    echo "    the state file is still there"; rm -f -- "${SOT_COMM_HOME:?}/gh-device-auth.json"; return 1
}
TF_HOLD=gh-device-auth.json TF_CHECK=g3_check tf_signal "G3 sot-gh-auth poll's trap (the signal twice)" HUP \
    "${FIRST[@]}" "$GH" env TF_GH=block bash "$SCRIPTS_DIR/sot-gh-auth.sh" poll
# The rows marked "at once" send the signal twice, back to back (TF_AT_ONCE): the second comes while the shell acts on
# the first, and bash 5.2.14 and later end a shell that leaves the signal to bash there (comm/lib/comm-lib-base.sh,
# cleanup traps).
gh_request
TF_AT_ONCE=1 TF_CHECK=g3_check tf_signal "G4 sot-gh-auth poll's trap (the signal twice at once)" HUP \
    "${FIRST[@]}" "$GH" env TF_GH=block bash "$SCRIPTS_DIR/sot-gh-auth.sh" poll

# comm-spawn.sh's rollback: a daemon on this box (its declared host is this shell's), so the provisional row is
# written; the create request is never answered; the rollback's conditional delete leaves no registry lock.
tf_table '{"version.query":{"daemon":{"host":"testhost"}},"workspace.list":{"workspaces":[]},"workspace.create":"silent"}'
mkdir -p "$WORK/repo3"
a14_check() {
    local bad=0
    if [ -e "$SOT_COMM_HOME/.registry.lock" ]; then
        echo "    left: .registry.lock in the comm home"; rm -f -- "${SOT_COMM_HOME:?}/.registry.lock"; bad=1
    fi
    if jq -e '[.agents[] | select(.status == "spawning")] | length > 0' "$SOT_COMM_HOME/registry.json" > /dev/null; then
        echo "    the provisional row is still there"; bad=1
        # Removed, as every check removes what it reports, so the next row starts clean.
        jq '.agents |= with_entries(select(.value.status != "spawning"))' "$SOT_COMM_HOME/registry.json" \
            > "$WORK/registry.json" && mv -- "$WORK/registry.json" "$SOT_COMM_HOME/registry.json"
    fi
    return "$bad"
}
# The rollback's registry write is one sotd call, which holds and releases the registry lock itself: no rm of the lock
# runs in the trap to hold, so A14 is the signal once.
TF_CHECK=a14_check tf_signal "A14 comm-spawn's rollback trap (a hangup)" HUP \
    env SOT_SELF_HOST=testhost "$SCRIPTS_DIR/comm-spawn.sh" "$WORK/repo3" --name t-roll "${EP[@]}"
TF_AT_ONCE=1 TF_CHECK=a14_check tf_signal "A15 comm-spawn's rollback trap (the signal twice at once)" HUP \
    env SOT_SELF_HOST=testhost "$SCRIPTS_DIR/comm-spawn.sh" "$WORK/repo3" --name t-roll2 "${EP[@]}"
# A Ctrl-C stops the caller too: a bash that waits on comm-spawn.sh goes on if it exits normally, and stops if it ends
# by INT.
TF_CHECK=a14_check tf_signal "A16 comm-spawn ends by a Ctrl-C (its caller stops)" INT bash -c '"$@"; exit 7' _ \
    env SOT_SELF_HOST=testhost "$SCRIPTS_DIR/comm-spawn.sh" "$WORK/repo3" --name t-roll3 "${EP[@]}"
# The provisional row changes while the create waits, as a join or another claim changes it, so the rollback's
# conditional delete returns 2: the rollback must say it left the row, under a Ctrl-C (A17: the caller still stops) and on a
# failed create (A18: the request times out; exit 1, the spawn's own status). The check then clears the row.
a17_before() {
    jq '.agents |= with_entries(if .value.status == "spawning" then .value.nonce = "someone-else" else . end)' \
        "$SOT_COMM_HOME/registry.json" > "$WORK/registry.json" && mv -- "$WORK/registry.json" "$SOT_COMM_HOME/registry.json"
}
a17_check() {
    local bad=0
    grep -q "did NOT roll back" "$TF_DIR/err" || { echo "    no \"did NOT roll back\" report"; bad=1; }
    if [ -e "$SOT_COMM_HOME/.registry.lock" ]; then
        echo "    left: .registry.lock in the comm home"; rm -f -- "${SOT_COMM_HOME:?}/.registry.lock"; bad=1
    fi
    jq '.agents |= with_entries(select(.value.status != "spawning"))' "$SOT_COMM_HOME/registry.json" \
        > "$WORK/registry.json" && mv -- "$WORK/registry.json" "$SOT_COMM_HOME/registry.json"
    return "$bad"
}
TF_BEFORE=a17_before TF_CHECK=a17_check tf_signal "A17 comm-spawn's rollback finds its row changed, then a Ctrl-C" INT \
    bash -c '"$@"; exit 7' _ env SOT_SELF_HOST=testhost "$SCRIPTS_DIR/comm-spawn.sh" "$WORK/repo3" --name t-roll4 "${EP[@]}"
TF_BEFORE=a17_before TF_WANT_RC=1 TF_CHECK=a17_check tf_row "A18 comm-spawn's rollback finds its row changed" ok \
    env SOT_SELF_HOST=testhost SOT_SEND_TIMEOUT=2 "$SCRIPTS_DIR/comm-spawn.sh" "$WORK/repo3" --name t-roll5 "${EP[@]}"

# scripts/install.sh, from this checkout: the prelude's copy of the tag's installer, then the body's download folder,
# each while its first curl call waits (a stand-in that touches the silent mark). The prelude runs on every host. The
# body passes its preflight only on the release matrix, Linux x86_64 and macOS arm64, and stops before its download
# folder exists anywhere else, Git Bash included.
IS="$WORK/install-stub"; mkdir -p "$IS"
printf '#!/bin/sh\n: > "%s"\nexec "%s" 600\n' "$TF_DIR/silent" "$TF_REAL_SLEEP" > "$IS/curl"; chmod +x "$IS/curl"
TF_HOLD='tmp.*' tf_signal "I1 install.sh's copy of the tag's installer (the signal twice)" HUP \
    "${FIRST[@]}" "$IS" bash "$INSTALLER" --version v0.0.1
TF_AT_ONCE=1 tf_signal "I5 install.sh's copy of the tag's installer (the signal twice at once)" HUP \
    "${FIRST[@]}" "$IS" bash "$INSTALLER" --version v0.0.1
case "$(uname -s)-$(uname -m)" in
    Linux-x86_64|Darwin-arm64)
        TF_HOLD='sot-install.*' tf_signal "I2 install.sh's download folder (the signal twice)" HUP \
            "${FIRST[@]}" "$IS" env SOT_INSTALL_TAG=v0.0.1 bash "$INSTALLER" --version v0.0.1
        TF_AT_ONCE=1 tf_signal "I6 install.sh's download folder (the signal twice at once)" HUP \
            "${FIRST[@]}" "$IS" env SOT_INSTALL_TAG=v0.0.1 bash "$INSTALLER" --version v0.0.1 ;;
esac

# docs/tools/docs-media.sh (Linux only, as the tool is), a copy in a repository layout of the row's own (the script
# finds its repository from its own path): `agent-cut` with one recorded take waits in its first ffprobe call.
# Stand-ins: ffprobe (touches the silent mark and waits) and pkill (does nothing: the cleanup kills by its work
# folder's path, and a test kills nothing by pattern). The tool needs bash 4 (`declare -A`): it runs on the suite's
# own bash ("$BASH"), not the bash on PATH, which a 3.2 run of the scripts puts first, and only when that is 4 or later.
if [ "$(uname -s)" = Linux ] && [ "${BASH_VERSINFO[0]}" -ge 4 ]; then
    DM="$WORK/dm"; mkdir -p "$DM/docs/tools" "$DM/dev/output/docs-media-agent" "$DM/stub"
    cp "${INSTALLER%/scripts/install.sh}/docs/tools/docs-media.sh" "${INSTALLER%/scripts/install.sh}/docs/tools/docs-media-stage.sh" \
        "$DM/docs/tools/"
    printf 'T_PROMPT=1\n' > "$DM/dev/output/docs-media-agent/times.sh"
    printf '#!/bin/sh\n: > "%s"\nexec "%s" 600\n' "$TF_DIR/silent" "$TF_REAL_SLEEP" > "$DM/stub/ffprobe"
    printf '#!/bin/sh\nexit 1\n' > "$DM/stub/pkill"
    chmod +x "$DM/stub/ffprobe" "$DM/stub/pkill"
    for s in HUP TERM; do
        TF_HOLD='sot-docs-media.*' tf_signal "D1 docs-media.sh's cleanup trap (the signal twice)" "$s" \
            "${FIRST[@]}" "$DM/stub" "$BASH" "$DM/docs/tools/docs-media.sh" agent-cut
        TF_AT_ONCE=1 tf_signal "D3 docs-media.sh's cleanup trap (the signal twice at once)" "$s" \
            "${FIRST[@]}" "$DM/stub" "$BASH" "$DM/docs/tools/docs-media.sh" agent-cut
    done
    # A Ctrl-C while a foreground child catches INT and exits 0: the tool must still end, with 130 (bash waits for such
    # a child and would go on). The stand-ins here let agent-cut reach its first foreground ffmpeg: ffprobe answers a
    # duration, ffmpeg's banner pass (output `-`) prints nothing, and the cut itself touches the silent mark, waits,
    # and on INT ends its sleep and exits 0.
    mkdir -p "$DM/stub-int"
    printf 'T_FIG=5\n' >> "$DM/dev/output/docs-media-agent/times.sh"
    printf '#!/bin/sh\necho 10\n' > "$DM/stub-int/ffprobe"
    cat > "$DM/stub-int/ffmpeg" <<EOF
#!/bin/sh
for a in "\$@"; do [ "\$a" = - ] && exit 0; done
trap 'kill "\$p" 2>/dev/null; exit 0' INT
: > "$TF_DIR/silent"
"$TF_REAL_SLEEP" 600 &
p=\$!
wait "\$p"
EOF
    cp "$DM/stub/pkill" "$DM/stub-int/pkill"
    chmod +x "$DM/stub-int/ffprobe" "$DM/stub-int/ffmpeg"
    tf_signal "D2 docs-media.sh under a Ctrl-C its child catches" INT \
        "${FIRST[@]}" "$DM/stub-int" "$BASH" "$DM/docs/tools/docs-media.sh" agent-cut
fi

tf_report
