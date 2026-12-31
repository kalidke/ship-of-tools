# comm-lib-client.sh: the shell client of the daemon's wire: endpoints, ssh bridge, hello frame, one-shot request, pty input.
# Sourced by comm-lib.sh; defines functions and globals only.

# _sot_windows_local_pipe — the LOCAL daemon's named pipe, resolved and
# proven live (ADR 0042 amendment, decision 5, corrected 2026-09-07): asks
# the daemon binary itself for its pipe path — the SAME query
# scripts/sot-local-daemon.ps1 makes (`sotd.exe session-socket-path local`)
# — so this can never derive a different name than the one the launcher's
# own daemon binds. Then proves it through `sot_dial` (`sotd stdio-bridge
# --endpoint`) with empty input, the probe that script's Test-SotPipeOpen also makes: a pipe
# NAME can persist under \\.\pipe\ while a dead client still holds a handle
# to it, so a resolvable name alone is not evidence anything is listening,
# and the bridge connects only to a pipe this OS account serves (ADR 0049,
# User isolation). Prints the \\.\pipe\... path and returns 0 only when both
# checks pass; nothing printed, nonzero return otherwise. Windows-only —
# callers gate with _sot_is_windows first.
# _sot_windows_sotd_exe — the sotd executable on a Windows box: SOTD_BIN when
# set, else the install path. Prints it; 1 when none exists. Never a running
# process's binary: a process list names every account's sotd.exe.
_sot_windows_sotd_exe() {
    local daemon_exe="${SOTD_BIN:-}"
    if [ -z "$daemon_exe" ] || [ ! -f "$daemon_exe" ]; then
        daemon_exe="${LOCALAPPDATA:-}/sot/bin/sotd.exe"
    fi
    [ -f "$daemon_exe" ] || return 1
    printf '%s\n' "$daemon_exe"
}
_sot_windows_local_pipe() {
    local daemon_exe
    daemon_exe="$(_sot_windows_sotd_exe)" || return 1
    local raw
    raw="$("$daemon_exe" session-socket-path local 2>/dev/null | sed -n 1p | tr -d '\r')"
    case "$raw" in
        '\\'*'pipe'*) : ;;
        *) return 1 ;;
    esac
    sot_dial "pipe:$raw" </dev/null >/dev/null 2>&1 || return 1
    printf '%s\n' "$raw"
}

# _sot_is_plain_host_name — the shell twin of `sot_topology`'s Rust grammar
# (`topology::endpoint::is_plain_host_name` / `ssh_bridge::SshRecipe::new`): first
# character an ASCII lowercase letter or digit, the rest lowercase
# letters, digits, `.`, `_`, `-`. Two implementations of one grammar, not
# one shared: a value from THIS shell's own environment never passed
# through the Rust one. A value that DID come from `hosts.toml` always
# passes here too — C2's producer checks it at parse and at apply.
_sot_is_plain_host_name() {
    # The letters are spelled out, since a range follows the locale.
    case "$1" in ''|[!abcdefghijklmnopqrstuvwxyz0123456789]*|*[!abcdefghijklmnopqrstuvwxyz0123456789._-]*) return 1 ;; esac
}

# _sot_emit_endpoint VALUE — since 2026-09-29 every endpoint value
# leaves this file through this ONE gate. Prints VALUE and returns 0 only
# when its scheme is one THIS version can dial -- `unix:`, `pipe:`, `ssh:`
# -- and, for `ssh:`, only when both halves of `ssh:<target>[/<host>]` are
# plain host names (`<target>` is an argv element a bare `ssh` reads --
# a leading `-` would be read as an OPTION; `<host>` is interpolated into
# the remote command STRING a shell on the far end parses). For anything
# else -- an empty value, an unknown scheme, a value this version used to
# speak (`tcp:`) but no longer does, a malformed `ssh:` target/host -- it
# prints NOTHING, writes one line naming the discarded value to stderr,
# and returns nonzero. An empty value is a silent nonzero: that is
# ordinary control flow (no source had an answer), not a fault, so it
# gets no stderr line.
#
# A WHITELIST of what this version dials, not a `tcp:` blacklist -- that
# is what closes the whole class of stale-endpoint bugs rather than one
# member: it also discards a scheme a newer `sotd` invents, a `tunnel`
# line pasted into a variable, and a truncated value. Because this is the
# only `printf` that leaves either resolver below, no source can hand a
# caller an undialable value, and no caller's own scheme switch ever sees
# one.
_sot_emit_endpoint() {
    local value="$1"
    [ -n "$value" ] || return 1
    case "$value" in
        unix:*|pipe:*)
            printf '%s\n' "$value"
            return 0
            ;;
        ssh:*)
            local rest="${value#ssh:}" target host
            case "$rest" in
                */*) target="${rest%%/*}"; host="${rest#*/}" ;;
                *) target="$rest"; host="" ;;
            esac
            if _sot_is_plain_host_name "$target" && { [ -z "$host" ] || _sot_is_plain_host_name "$host"; }; then
                printf '%s\n' "$value"
                return 0
            fi
            ;;
    esac
    printf 'comm-lib: discarding an endpoint this version cannot dial: %s\n' "$value" >&2
    return 1
}

# _sot_live_sotd_exes — the binary of each process of THIS account `pgrep -u <uid> -af sotd` lists whose
# binary (Linux: /proc/<pid>/exe; macOS, which has no /proc: `ps -o comm=`, the absolute path it was started from)
# is named `sotd` or `sotd.exe`, one per line, in pgrep's order; nothing on Windows (no pgrep on a stock git-bash
# PATH). pgrep matches any command line that mentions sotd (`tail -f
# .../sotd.log`, `gdb sotd`, `watch ...`), and both callers below would run or
# return such a process's binary: only a binary named sotd is ever listed.
# Another account's sotd is never this account's daemon (ADR 0049, User isolation).
_sot_live_sotd_exes() {
    _sot_is_windows && return 0
    local line pid exe
    while IFS= read -r line; do
        pid="${line%% *}"
        case "$pid" in ''|*[!0-9]*) continue ;; esac
        if [ "$(uname -s 2>/dev/null)" = Darwin ]; then
            exe="$(ps -o comm= -p "$pid" 2>/dev/null)" || continue
            case "$exe" in /*) ;; *) continue ;; esac
        else
            exe="$(readlink "/proc/$pid/exe" 2>/dev/null)" || continue
        fi
        [ -x "$exe" ] || continue
        case "${exe##*/}" in sotd|sotd.exe) printf '%s\n' "$exe" ;; esac
    done < <(pgrep -u "$(id -u)" -af 'sotd' 2>/dev/null || true)
}

# _sot_sotd_bin — the one binary-finding ladder for a caller that only
# needs `sotd`'s PATH, no live socket: `SOTD_BIN`, `command -v sotd`,
# `~/.local/share/sot/bin/sotd`, `~/.local/bin/sotd` -- a bare `sotd`
# fails silently in a daemon-spawned capsule, whose PATH lacks
# `~/.local/bin`. `sot_daemon_endpoint`'s own `_try_sotd_socket_bin`
# cannot reuse this: its four calls also require `[ -S "$sock" ]` on a
# LIVE socket, a question this ladder's own caller
# (`_sot_planned_relay_endpoint`) does not ask.
_sot_sotd_bin() {
    local candidate
    for candidate in "${SOTD_BIN:-}" "$(command -v sotd 2>/dev/null || true)" \
                      "$HOME/.local/share/sot/bin/sotd" "$HOME/.local/bin/sotd"; do
        [ -n "$candidate" ] && [ -x "$candidate" ] && { printf '%s\n' "$candidate"; return 0; }
    done
    # LAST candidate (BLOCKER 3): a live sotd's own binary, for a source-built
    # box with no install. It is never the local daemon's socket, only a binary
    # asked for the planned relay endpoint (pinned at
    # join_disambiguation/pipe_endpoint.sh).
    IFS= read -r candidate < <(_sot_live_sotd_exes) || candidate=""
    [ -n "$candidate" ] && { printf '%s\n' "$candidate"; return 0; }
    return 1
}

# sot_sotd — this box's sotd for a caller that runs it as a program:
# `_sot_windows_sotd_exe` on Windows, `_sot_sotd_bin`'s ladder elsewhere.
# Prints the path; 1 when there is none.
sot_sotd() {
    if _sot_is_windows; then _sot_windows_sotd_exe; else _sot_sotd_bin; fi
}

# _sot_planned_relay_endpoint — `<sotd> topology relay-endpoint` on BOTH
# platforms, naming its binary through `sot_sotd`.
# Drops the old `2>/dev/null`: `sotd`'s own failure line already names the
# fix ("no hosts.toml at ... run `sotd topology sync --hub <alias>`"), so
# the honest thing is to let it through rather than re-explain it. Exit
# status is `sotd`'s OWN (`${PIPESTATUS[0]}`, `sot_jq`'s own idiom above),
# not `tr`'s, so a caller can tell "no answer" from "answered empty".
_sot_planned_relay_endpoint() {
    local bin
    bin="$(sot_sotd)" || return 1
    "$bin" topology relay-endpoint | sed -n 1p | tr -d '\r'
    return "${PIPESTATUS[0]}"
}

# _sot_ssh_control — this process's own ControlPath, when the
# connection-sharing trio is even worth trying (isolation-plan.md §3 C10): `$XDG_RUNTIME_DIR/sot-comm-ssh-%C` and
# NOTHING else, where `%C` is ssh's own per-target hash. That directory is
# per-uid, private, and on local disk. Prints nothing when
# `XDG_RUNTIME_DIR` is unset -- a fallback under `$HOME` (an earlier draft
# of this helper) is wrong twice over on a shared-home fleet: the home is
# shared across boxes while `%C` hashes only user and target (two boxes
# collide on one path), and a unix socket on a network home is unusable
# for multiplexing anyway. Declining to share beats sharing the wrong
# socket.
_sot_ssh_control() {
    [ -n "${XDG_RUNTIME_DIR:-}" ] && printf '%s/sot-comm-ssh-%%C\n' "$XDG_RUNTIME_DIR"
}

# _sot_ssh_sharing_ok — once per process (cached in $_SOT_SSH_SHARING),
# decides whether this box's ssh build accepts the ControlMaster trio
# WITHOUT a network round trip: `ssh -G` parses the options and prints
# the effective configuration without connecting. On Windows, git-bash's
# MSYS ssh multiplexes but Win32-OpenSSH's support is unverified -- and
# an ssh that REJECTS an unsupported ControlMaster (rather than ignoring
# it) would be a Windows box that cannot mail at all, exactly the outcome
# C10 exists to prevent. So this decides it locally instead of trusting
# either platform's reputation: nonzero here ("Bad configuration option"
# from a build that refuses them) drops the trio for the rest of this
# process; zero passes it. One probe, no network, no guess.
_SOT_SSH_SHARING=""
_sot_ssh_sharing_ok() {
    local control
    control="$(_sot_ssh_control)" || return 1
    [ -n "$control" ] || return 1
    if [ -z "$_SOT_SSH_SHARING" ]; then
        if ssh -G -o ControlMaster=auto -o ControlPath="$control" -o ControlPersist=600 \
               localhost >/dev/null 2>&1; then
            _SOT_SSH_SHARING=1
        else
            _SOT_SSH_SHARING=0
        fi
    fi
    [ "$_SOT_SSH_SHARING" = 1 ]
}

# sot_ssh_bridge TARGET [HOST] [TIMEOUT_SECS] — stdin → that daemon; its
# replies → stdout. The one child every `ssh:` scheme switch spawns
# (C10): `ssh <target> '<PATH prelude>; sotd stdio-bridge
# [--host <host>]'`, the option set and prelude literally the ones the
# hub's own relay unit runs (`rust/topology/src/lib.rs`) and C3
# spawns identically from Rust (`rust/topology/src/ssh_bridge.rs`) -- kept
# as this file's own implementation, not shared code, because shell
# cannot call into that crate. The connection-sharing trio is part of THIS
# helper, not an optional extra: without it "one authentication per host"
# (isolation-plan.md §10) is false as specified, since each send would be
# a full login on every platform rather than only on Windows -- applied
# through this one place so it is written once, not at each call site.
#
# THE BOUND LIVES HERE, not at the call site. `timeout N sot_ssh_bridge …`
# looked right and never ran: `timeout` is coreutils and `execvp`s its
# argument, so it never sees a shell function even after `export -f` --
# every one of the four call sites that tried it died at 127 with no
# output (reproduced: `timeout 1 f` on an exported function). A caller
# that wants a bound passes it as this THIRD POSITIONAL parameter, never
# an environment variable (`VAR=x func` scoping in bash is a quirk nobody
# should have to remember) -- this runs its OWN `ssh` under `sot_bounded`
# when the bound is non-empty, and unbounded, exactly as before, when it
# is empty.
sot_ssh_bridge() {
    local target="$1" host="${2:-}" secs="${3:-}"
    # Asked here too, whoever called: the target is ssh's argument and the host a word of the far shell's command.
    _sot_is_plain_host_name "$target" && { [ -z "$host" ] || _sot_is_plain_host_name "$host"; } \
        || { echo "sot_ssh_bridge: not a plain host name: $target${host:+/$host}" >&2; return 1; }
    local remote='export PATH="$HOME/.local/share/sot/bin:$HOME/.cargo/bin:$HOME/.local/bin:$PATH"; sotd stdio-bridge'
    [ -n "$host" ] && remote="$remote --host $host"
    local opts=(-T -o BatchMode=yes -o ServerAliveInterval=15 -o ServerAliveCountMax=3)
    if _sot_ssh_sharing_ok; then
        opts+=(-o ControlMaster=auto -o ControlPath="$(_sot_ssh_control)" -o ControlPersist=600)
    fi
    if [ -n "$secs" ]; then
        sot_bounded "$secs" ssh "${opts[@]}" "$target" "$remote"
    else
        ssh "${opts[@]}" "$target" "$remote"
    fi
}

# sot_dial ENDPOINT [TIMEOUT_SECS] — stdin to the daemon at ENDPOINT, its replies to stdout (ADR 0049, User isolation):
# every `unix:` or `pipe:` connection this library opens is `sot_dial`'s. A `unix:` or `pipe:` endpoint is opened by
# `sotd stdio-bridge --endpoint`, whose connect is `connect_own`: a socket only when this OS account listens on it,
# a pipe only when this account serves it, else exit 1 and one stderr line saying why. A bare `pipe:<name>` is written
# `pipe:\\.\pipe\<name>`. An `ssh:` endpoint is `sot_ssh_bridge`, whose far end is that box's own bridge. The bridge
# closes the connection when its input ends, so a caller keeps stdin open until it has read what it waits for. The bound
# is a parameter, as `sot_ssh_bridge`'s is: `sot_bounded` runs a program, not a function.
sot_dial() {
    local ep="$1" secs="${2:-}" bin="" rest name
    case "$ep" in
        unix:*|pipe:*)
            if _sot_is_windows; then bin="$(_sot_windows_sotd_exe)" || bin=""; else bin="$(_sot_sotd_bin)" || bin=""; fi
            [ -n "$bin" ] || { echo "sot_dial: no sotd to open $ep with" >&2; return 1; }
            case "$ep" in
                pipe:*) name="${ep#pipe:}"; ep="pipe:\\\\.\\pipe\\${name##*\\}" ;;
            esac
            if [ -n "$secs" ]; then
                MSYS2_ARG_CONV_EXCL='*' sot_bounded "$secs" "$bin" stdio-bridge --endpoint "$ep"
            else
                MSYS2_ARG_CONV_EXCL='*' "$bin" stdio-bridge --endpoint "$ep"
            fi
            ;;
        ssh:*)
            rest="${ep#ssh:}"
            case "$rest" in
                */*) sot_ssh_bridge "${rest%%/*}" "${rest#*/}" "$secs" ;;
                *) sot_ssh_bridge "$rest" "" "$secs" ;;
            esac
            ;;
        *) echo "sot_dial: not an endpoint this version dials: $ep" >&2; return 1 ;;
    esac
}

# sot_relay_endpoint — the endpoint for comm RELAY traffic (send): where the
# HANDLES live. It is whatever `sotd topology relay-endpoint` answers for THIS
# box, through the one gate, and nothing else: no argument and no relay
# variable overrides topology's rule (2026-10-08: an inherited
# SOT_RELAY_ENDPOINT named a socket the hub's daemon did not listen on, and a
# cross-host send from a row failed while the daemon's own SOT_SOCKET was
# right). On the hub topology's answer is the daemon's own endpoint, SOT_SOCKET
# first: a copy the daemon pins into each row at spawn, true while the runtime
# base does not change (rust/platform/CLAUDE.md, Promises). `sotd` always
# has an answer once it exists: on the hub its own endpoint (SOT_SOCKET first),
# on a frontend box `ssh:<hub>`, on any other listed box the reverse-tunnel
# socket, on a box that never declared a topology its own endpoint, and its own
# error line and nothing else on a file that names a hub without this box. On
# a Windows box this is the box's own ssh child to the hub — never the local
# daemon's pipe, which has no route to a handle on another host and drops the
# frame without a word (2026-09-08: every cross-host send from a Windows session
# went dark the day discovery became pipe-first). Workspace ops, spawn and
# sot-fe keep sot_daemon_endpoint's pipe-first order: those really do target
# the local daemon.
#
# NEVER falls through to `sot_daemon_endpoint`: that would silently
# resolve THIS box's own daemon for a question about the hub's, which is
# the 2026-09-08 cross-host regression pinned at
# `case_windows_relay_endpoint_is_never_the_pipe_the_shell_probed` in
# `comm/tests/join_disambiguation/pipe_endpoint.sh` -- a failed
# resolution is no endpoint, never the local daemon, on either platform.
sot_relay_endpoint() {
    _sot_emit_endpoint "$(_sot_planned_relay_endpoint)"
}

# sot_daemon_endpoint [EXPLICIT] — resolve the control socket endpoint used by
# comm relay/spawn/FE commands: the daemon on THIS box, or the one the
# caller named. Explicit endpoints keep their old behavior EXCEPT one
# change main ruled on 2026-09-29: a refused explicit value is FATAL here
# (`return`, not `exit` -- every one of the eight callers reads this
# inside a command substitution, where `exit` would end only the subshell
# and hand the caller an empty string with a status it might not test; all
# eight DO test it and exit 1 with their own message, read line by line,
# not assumed). A session holding a stale `SOT_FE_ENDPOINT`/
# `SOT_SPAWN_ENDPOINT=tcp:...` now fails loudly where it used to succeed
# by accident, reaching this box's own daemon nobody named -- the rule:
# on the control plane a wrong box is worse than a stopped command.
sot_daemon_endpoint() {
    local explicit="${1:-}"
    if [ -n "$explicit" ]; then
        _sot_emit_endpoint "$explicit" && return 0
        printf 'comm-lib: refusing to substitute a local daemon for the endpoint you named: %s\n' "$explicit" >&2
        return 1
    fi
    if [ -n "${SOT_SOCKET:-}" ]; then
        case "$SOT_SOCKET" in
            '\\.\pipe\'*) _sot_emit_endpoint "pipe:$SOT_SOCKET" && return 0 ;;
            *) _sot_emit_endpoint "unix:$SOT_SOCKET" && return 0 ;;
        esac
    fi

    # ADR 0042 amendment (2026-09-07): on a Windows box the LOCAL daemon
    # only ever listens on its named pipe -- discovery asks for it FIRST.
    # A probe miss (no local daemon running) is simply no endpoint (C10):
    # there is no tunnel left to fall back to, and guessing this box's own
    # pipe for what might be a remote question is exactly the 2026-09-08
    # regression `sot_relay_endpoint`'s own doc names.
    if _sot_is_windows; then
        local pipe_path
        if pipe_path="$(_sot_windows_local_pipe)"; then
            _sot_emit_endpoint "pipe:$pipe_path" && return 0
        fi
        return 1
    fi

    # Normal socket-only mode: the daemon may have only --label on argv, so
    # there is no transport flag to scrape. Query the same binary family the
    # installer/launcher uses. The default label is the product backend label;
    # override with SOT_BACKEND_LABEL for a non-default session.
    local label="${SOT_BACKEND_LABEL:-sot}"
    local bin sock
    _try_sotd_socket_bin() {
        local candidate="$1"
        [ -n "$candidate" ] || return 1
        [ -x "$candidate" ] || return 1
        sock="$("$candidate" session-socket-path "$label" 2>/dev/null || true)"
        [ -n "$sock" ] && [ -S "$sock" ] || return 1
        _sot_emit_endpoint "unix:$sock"
    }

    _try_sotd_socket_bin "${SOTD_BIN:-}" && return 0
    bin="$(command -v sotd 2>/dev/null || true)"
    _try_sotd_socket_bin "$bin" && return 0
    _try_sotd_socket_bin "$HOME/.local/share/sot/bin/sotd" && return 0
    _try_sotd_socket_bin "$HOME/.local/bin/sotd" && return 0

    while IFS= read -r bin; do
        _try_sotd_socket_bin "$bin" && return 0
    done < <(_sot_live_sotd_exes)

    return 1
}

# --- live delivery into a workspace row (comm-bootstrap.sh, comm-probe.sh) ---
#
# sot_pty_input WORKSPACE_ID DATA_B64 — one `pty.input` request (enter:true)
# to the daemon at ENDPOINT (caller's scope); prints the response line.
# The daemon types the text into the row's capsule and appends Enter, and
# reports `enter` (sent, not_sent or unknown). This is the only live-delivery path: a message
# reaches a session by its workspace row or stays in the durable inbox.
sot_pty_input() {
    local wsid="$1" data="$2" frame
    sot_require_tools "send text to a session" jq || return 1
    # base64 can begin with "/": it reaches jq on stdin (comm-lib-base.sh, free text and jq).
    frame="$(printf '%s' "$data" | jq -Rsc --arg w "$wsid" \
        '{v:1,id:1,kind:"req",op:"pty.input",payload:{workspace_id:$w,data_b64:.,enter:true}}')" || return 1
    # ~18s is the daemon's own worst case for one enter=true write.
    SOT_SEND_TIMEOUT="${SOT_SEND_TIMEOUT:-20}" sot_oneshot_request "$frame" "pty.input"
}

# sot_pty_screen WORKSPACE_ID — one `pty.screen` request (no scrollback,
# current screen only) to the daemon at ENDPOINT (caller's scope); prints
# the response line. Lifted out of sot-fe's send_pty_screen (ADR 0042
# amendment) so sot-fe and comm-lib callers share the one implementation
# instead of two frame-builders drifting apart.
sot_pty_screen() {
    local wsid="$1" frame
    sot_require_tools "read a session's screen" jq || return 1
    frame="$(jq -nc --arg w "$wsid" '{v:1,id:1,kind:"req",op:"pty.screen",payload:{workspace_id:$w}}')" || return 1
    # No local default here (fixed 2026-09-17): sot_oneshot_request's own
    # fallback chain is SOT_SEND_TIMEOUT -> SEND_TIMEOUT -> 10. Presetting
    # SOT_SEND_TIMEOUT=10 here shadowed a caller-set SEND_TIMEOUT (sot-fe
    # screen --timeout N exports SEND_TIMEOUT, then its own error text quotes
    # SEND_TIMEOUT), so the flag was silently ignored. Let the callee's own
    # fallback apply unmangled.
    sot_oneshot_request "$frame" "pty.screen"
}

# sot_json_escape STR — STR as one JSON-quoted string, surrounding quotes included (S19: `sot_hello_frame`'s
# hand-rolled `"%s"` interpolation produced invalid JSON for a declared value containing a quote or backslash —
# reproduced against a quoted SOT_SELF_HOST override). _sot_json VAR STR is the same in the variable VAR. A STR of the
# characters listed here, which JSON writes as they are, is quoted with no process; any other goes to `jq -Rs .`, which
# reads STR as raw text (R), slurps it into one string even across embedded newlines (s), and prints it as a single
# JSON string literal.
sot_json_escape() { local q=""; _sot_json q "$1" && printf '%s\n' "$q"; }
_sot_json() {
    local _sot_q
    case "$2" in
        *[!abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789\ ./_:@,+=-]*)
            sot_require_tools "write a JSON string" jq || return 1
            _sot_q="$(printf '%s' "$2" | jq -Rs .)" || return 1
            printf -v "$1" '%s' "${_sot_q%$'\r'}" ;;
        *) printf -v "$1" '"%s"' "$2" ;;
    esac
}

# _sot_windows_sid — the process token's user SID under git-bash, the value `own_account_id()` gives Rust on
# Windows. Two probes in turn, the first that prints a SID wins: Windows' own whoami, by full path under SYSTEMROOT
# (in Git Bash a bare `whoami`, and cmd's, is Git's coreutils one: `whoami: extra operand '/user'`), with
# MSYS2_ARG_CONV_EXCL so its `/user` style arguments are not rewritten as paths; then PowerShell's WindowsIdentity, a
# slower start of its own. When neither does, what each printed goes to stderr, so a runner or box where the account
# really cannot be read says why.
_sot_windows_sid() {
    local probe out diag="" last='.*(S-1-[0-9]+(-[0-9]+)+)'
    for probe in whoami powershell; do
        case "$probe" in
            whoami) out="$(MSYS2_ARG_CONV_EXCL='*' "${SYSTEMROOT:-C:\\Windows}/System32/whoami.exe" /user /fo csv /nh 2>&1)" ;;
            powershell) out="$(powershell.exe -NoProfile -NonInteractive -Command '[System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value' 2>&1 </dev/null)" ;;
        esac
        if [[ $out =~ $last ]]; then   # the last one: a user's name comes before the SID, and could look like one
            printf '%s\n' "${BASH_REMATCH[1]}"
            return 0
        fi
        diag="$diag [$probe: $(printf '%s' "$out" | tr '\r\n' '  ' | cut -c1-120)]"
    done
    echo "_sot_windows_sid: no probe printed this process's user SID:$diag" >&2
    return 1
}

# _sot_os_user — this shell's OS account as the operating system issued it, for the hello's `os_user` (ADR 0049
# `## User isolation`; the same value `sot_platform::identity::os_account::own_account_id()` gives the Rust builders):
# `uid:<euid>` on Unix, the process token's user SID on Windows (`_sot_windows_sid`). Cached in
# `_SOT_OS_USER`. Empty means unreadable: it fails, and no hello is sent. Never a name from the environment, and no
# sotd call (an older installed sotd would break every send).
_sot_os_user() {
    if [ -z "${_SOT_OS_USER:-}" ]; then
        if _sot_is_windows; then
            _SOT_OS_USER="$(_sot_windows_sid)"
        else
            _SOT_OS_USER="uid:$(id -u 2>/dev/null)"
            [ "$_SOT_OS_USER" = "uid:" ] && _SOT_OS_USER=""
        fi
    fi
    if [ -z "$_SOT_OS_USER" ]; then
        echo "_sot_os_user: this process's OS account is unreadable -- cannot declare an identity" >&2
        return 1
    fi
    printf '%s\n' "$_SOT_OS_USER"
}

# sot_hello_frame — the ONE hello frame every comm script sends
# before any other op (ADR 0046 decision 1: a connection declares
# `{host, role, name}` once, and the daemon binds it — never recomputed
# downstream). Replaces six pasted copies of this exact literal frame
# (comm-relay.sh, comm-despawn.sh, comm-spawn.sh, sot-fe,
# and the join-disambiguation test's own fixture) that predated `host`/
# `role`/`name` entirely and so declared nothing about the sender.
#
# The role is inferred: "agent" ($SOT_WORKSPACE set — a session running
# inside a daemon-owned workspace) or "cli" (a bare shell invocation, the
# common case for comm-relay.sh/comm-despawn.sh/comm-spawn.sh/sot-fe).
#
# `host`: `sot_host` — works whether or not the caller ran comm-context.sh
# first (comm-despawn.sh doesn't). `name`: `$NAME` when comm-context.sh
# resolved one (empty for a not-yet-joined shell — an anonymous hello,
# exactly today's behavior).
sot_hello_frame() {
    local role
    if [ -n "${SOT_WORKSPACE:-}" ]; then role="agent"; else role="cli"; fi
    local host os_user j_host j_user j_role j_name
    sot_require_tools "build the hello" jq || return 1
    host="$(sot_host)" || return 1
    _sot_os_user >/dev/null || return 1
    os_user="$_SOT_OS_USER"
    # JSON-escape every interpolated string (S19, Codex finding S19): an
    # unescaped quote or backslash in a declared host/name would
    # otherwise produce invalid JSON the daemon's own parser rejects.
    #
    # The `"protocol":4` literal below is sotd's WIRE protocol
    # (`sot_protocol::PROTOCOL_VERSION`, rust/protocol/src/lib.rs) — not
    # the registry's schema version (unrelated). It is bumped by hand with every `PROTOCOL_VERSION`
    # change; sot-protocol's `the_shell_hello_is_this_protocols_hello`
    # test runs this function and fails until the two match.
    # Each value is escaped before the printf: a failure inside one of its
    # arguments would be lost and a malformed frame printed.
    _sot_json j_host "$host" && _sot_json j_user "$os_user" && _sot_json j_role "$role" && _sot_json j_name "${NAME:-}" || return 1
    printf '{"v":1,"id":1,"kind":"req","op":"hello","payload":{"client_id":"sot-comm","last_seen_revision":0,"protocol":4,"app_version":"comm","host":%s,"os_user":%s,"role":%s,"name":%s}}\n' \
        "$j_host" "$j_user" "$j_role" "$j_name"
}

# sot_ask FRAME OP SECS [ALL]: one request to the daemon at ENDPOINT (unix:/path, pipe:name or ssh:target[/host], the
# caller's scope) and its reply, in SOT_ANSWER: rc 0, or 1 with SOT_ANSWER empty and why on stderr, when none came in
# SECS seconds. The first call opens a connection through sot_dial and says hello; the next ones of the same shell use it
# again, until sot_ask_close. Starting a program is what a request costs on Windows, where one takes tens of
# milliseconds, so a command with several requests keeps its connection, and a request starts one jq per look at what
# came and one `sleep` between two looks. ALL bounds the connection as a whole (SECS when absent).
#   - The connection's input is this shell's fd 3. The bridge closes the connection when that ends, so sot_ask_close, or
#     the shell's own end, ends it, and there is no process to kill. The hello is built before the bridge starts.
#   - What the daemon sends goes to a file in the connection's scratch folder, and jq reads it for the reply: a fresh
#     connection receives ALL broadcast evt traffic, multi-MB repl frames queued ahead of the reply among it, and only a
#     line that jq parses is one, since a look can meet a line that is still being written (its op stands before its
#     payload). The reply of the k-th request of an op is the k-th line of that op.
#   - A connection that ended, or a request without a reply, is closed, so the next request has a new one and never takes
#     a late reply for its own.
#   - The caller's EXIT trap runs sot_ask_close, which removes the scratch folder, so HUP, INT and TERM end the call too
#     (comm-lib-base.sh, cleanup traps). The call leaves SIGPIPE ignored, since the bridge can end before it is written to.
SOT_ANSWER="" _SOT_ASK_DIR="" _SOT_ASKED=""
sot_ask() {
    local op="$2" until=$((SECONDS + $3)) k=0 o got="" ended="" refused="" target
    SOT_ANSWER=""
    trap '' PIPE
    [ -z "$_SOT_ASK_DIR" ] || [ ! -s "$_SOT_ASK_DIR/end" ] || sot_ask_close
    [ -n "$_SOT_ASK_DIR" ] || _sot_ask_open "${4:-$3}" || return 1
    _SOT_ASKED="$_SOT_ASKED $op"
    for o in $_SOT_ASKED; do [ "$o" != "$op" ] || k=$((k + 1)); done
    printf '%s\n' "$1" 2>/dev/null >&3 || :
    while :; do
        [ ! -s "$_SOT_ASK_DIR/end" ] || ended=1   # read before the replies, so the last of them is not missed
        [ ! -s "$_SOT_ASK_DIR/out" ] || got="$(jq -nrR --arg op "\"op\":\"$op\"" --argjson k "$k" "$_SOT_ASK_JQ" < "$_SOT_ASK_DIR/out" 2>/dev/null)" || got=""
        got="${got%$'\r'}"
        case "$got" in
            "") ;;
            "{"*) SOT_ANSWER="$got"; return 0 ;;
            # The hello was refused. A daemon of this release closes after any refusal, so no reply is coming; an older one
            # refuses only the protocol and goes on to answer, so that refusal is said when no reply came.
            *) refused="${got#* }"; [ "${got%% *}" = protocol_mismatch ] || break ;;
        esac
        [ -z "$ended" ] && [ "$SECONDS" -le "$until" ] || break
        sleep 0.1
    done
    # The transport's own words, of a refusal or a dying ssh, name the reason; the callers read this name in them.
    target="$ENDPOINT"
    case "$ENDPOINT" in ssh:*) target="${ENDPOINT#ssh:}"; target="${target%%/*}" ;; esac
    [ ! -s "$_SOT_ASK_DIR/err" ] || printf 'sot_oneshot_request: %s: %s\n' "$target" "$(tr '\n' ' ' < "$_SOT_ASK_DIR/err")" >&2
    [ -z "$refused" ] || printf 'sot_oneshot_request: hello refused: %s\n' "$refused" >&2
    sot_ask_close
    return 1
}
# The reply of the k-th request of $op among the raw lines; else the refusal of the hello, its code and its words.
_SOT_ASK_JQ='[inputs | select(contains($op) or contains("\"op\":\"hello\""))]
    | (map(select(contains($op)))[$k - 1] // empty | select((fromjson? | type) == "object"))
      // (.[] | select(contains($op) | not) | fromjson? | .payload | select(.error? != null) | "\(.code // "-") \(.error)")'

# _sot_ask_open ALL: the connection of sot_ask, for ALL seconds at most. A process that cannot name its host or OS
# account sends nothing; the builder says why. The dial's process has no output but the scratch folder's files, so one
# that outlives this shell holds nothing of the caller's open (2026-09-17, two boxes), and it writes the end into a file
# it has open already, never a new one into a folder that is being removed.
_sot_ask_open() {
    local hello
    _SOT_ASKED=""
    _SOT_ASK_DIR="$(mktemp -d "${XDG_RUNTIME_DIR:-/tmp}/sot-oneshot-XXXXXX")" || { _SOT_ASK_DIR=""; return 1; }
    hello="$(sot_hello_frame 2>"$_SOT_ASK_DIR/err")" || {
        printf 'sot_oneshot_request: no hello: %s\n' "$(tr '\n' ' ' < "$_SOT_ASK_DIR/err" | sed 's/ $//')" >&2
        sot_ask_close; return 1; }
    exec 3> >(exec > "$_SOT_ASK_DIR/out" 2> "$_SOT_ASK_DIR/err" 4> "$_SOT_ASK_DIR/end"; sot_dial "$ENDPOINT" "$1" || :; echo ended >&4)
    printf '%s\n' "$hello" 2>/dev/null >&3 || :
}
sot_ask_close() {
    [ -n "$_SOT_ASK_DIR" ] || return 0
    { exec 3>&-; } 2>/dev/null
    rm -rf -- "${_SOT_ASK_DIR:?}"
    _SOT_ASK_DIR=""
}

# sot_oneshot_request FRAME OP — one request on a connection of its own (sot_ask): the reply's line on stdout, or rc 1 and
# why on stderr. Read window: SOT_SEND_TIMEOUT, else the caller's SEND_TIMEOUT (sot-fe's repl paths set --timeout up to
# minutes — the window MUST honor it), else 10 s.
sot_oneshot_request() (
    _SOT_ASK_DIR=""   # a connection of the calling shell is not this one's
    trap 'trap "" HUP INT TERM; sot_ask_close; sot_end_by_signal' EXIT
    sot_cleanup_signals
    sot_ask "$1" "$2" "${SOT_SEND_TIMEOUT:-${SEND_TIMEOUT:-10}}" && printf '%s\n' "$SOT_ANSWER"
)

# sot_native_path PATH — PATH in the one spelling its folder has on this box: in Git Bash (where `cygpath` exists)
# Windows' own with long names, `cygpath -m -l` (C:/...), which git and a native daemon print and to which the /c/...,
# /tmp/..., C:\... and C:/... spellings of one folder all come (the shell's /tmp can be a short 8.3 name,
# C:/Users/RUNNER~1/..., where git prints the long one); elsewhere PATH as written. A path that does not exist has no
# long name to find, and gets `cygpath -m`'s. The library's one cygpath conversion. Prints nothing and returns 1 when
# cygpath fails, after one stderr line naming PATH and cygpath's own words.
sot_native_path() { local p=""; _sot_native p "$1" && printf '%s\n' "$p"; }

# _sot_native VAR PATH: sot_native_path's answer in the variable VAR: one process on Windows and none elsewhere.
_sot_native() {
    local _sot_p _sot_e
    command -v cygpath > /dev/null 2>&1 || { printf -v "$1" '%s' "$2"; return 0; }
    _sot_p="$(cygpath -m -l "$2" 2>/dev/null)" || _sot_p="$(cygpath -m "$2" 2>/dev/null)"
    if [ -z "$_sot_p" ]; then
        _sot_e="$(cygpath -m "$2" 2>&1 >/dev/null)"
        printf 'cygpath cannot convert %s: %s\n' "$2" "${_sot_e//$'\n'/ }" >&2
        return 1
    fi
    printf -v "$1" '%s' "$_sot_p"
}

# _sot_below ROOT PATH: rc 0 when PATH is ROOT or lies in it, both in sot_native_path's spelling, with the part below
# ROOT in SOT_BELOW (`.` for ROOT itself). Where cygpath exists (Windows) the two are compared in any case, since a
# Windows folder answers to its name in any case and the spellings keep different ones (git prints a folder's stored
# case; the shell's pwd and a row's root keep the case they were typed in). Only for comparing: SOT_BELOW is in PATH's own.
SOT_BELOW=""
_sot_below() {
    local root="${1%/}" fold="" rc=0
    if command -v cygpath > /dev/null 2>&1 && ! shopt -q nocasematch; then fold=1; shopt -s nocasematch; fi
    case "$2" in
        "$root") SOT_BELOW=. ;;
        "$root"/*) SOT_BELOW="${2:${#root}+1}" ;;
        *) SOT_BELOW="" rc=1 ;;
    esac
    [ -z "$fold" ] || shopt -u nocasematch
    return "$rc"
}

# sot_same_root A B — rc 0 when A and B name one folder, compared in one spelling (sot_native_path, then _sot_below's
# case): every registry and self-file root is compared this way, since on Windows a root from git (C:/..., which realpath
# keeps) and one from the shell (/c/... or /tmp/...) spell one folder two ways.
sot_same_root() {
    local a b
    [ "$1" = "$2" ] && return 0
    _sot_native a "$1" && _sot_native b "$2" && _sot_below "$a" "$b" && [ "$SOT_BELOW" = . ]
}

# _sot_physical_dir DIR — DIR with every link in it resolved (`pwd -P`), in sot_native_path's spelling; prints nothing
# and returns 1 when DIR is not a folder this shell can enter.
_sot_physical_dir() {
    local p
    p="$(unset CDPATH; cd -P -- "$1" 2>/dev/null && pwd -P)" && [ -n "$p" ] && sot_native_path "$p"
}

# sot_relative_to ROOT PATH — PATH relative to ROOT, the two compared in one spelling (sot_native_path, then
# _sot_below), so git's or a native daemon's C:/... root and the shell's /c/... path agree on Windows, in any case:
# `.` for ROOT itself, the rest of PATH in PATH's own spelling; rc 1 for an absolute PATH outside ROOT, or with no ROOT.
# A relative PATH prints as written. PATH under ROOT as written is answered as written. Otherwise a link above the
# folder can spell it two ways (macOS's /tmp and /var lead into /private, and git prints the physical root), so each
# folder above PATH, from the top, is resolved (_sot_physical_dir) until one is ROOT's folder or lies in it, compared
# the same way; the part of PATH below that folder stays as written, so a link inside ROOT is never resolved.
sot_relative_to() {
    local root path head rest dir
    case "$2" in /*|[A-Za-z]:[\\/]*) ;; *) printf '%s\n' "$2"; return 0 ;; esac
    [ -n "$1" ] && _sot_native root "$1" && _sot_native path "$2" || return 1
    if _sot_below "$root" "$path"; then printf '%s\n' "$SOT_BELOW"; return 0; fi
    root="$(_sot_physical_dir "$root")" || return 1
    head="" rest="$path"
    while [ -n "$rest" ]; do
        case "$rest" in
            */*) head="$head${rest%%/*}/"; rest="${rest#*/}" ;;
            *) head="$path"; rest="" ;;
        esac
        dir="$(_sot_physical_dir "$head")" && _sot_below "$root" "${dir%/}" || continue
        [ "$SOT_BELOW" != . ] || { printf '%s\n' "${rest:-.}"; return 0; }
        printf '%s\n' "$SOT_BELOW${rest:+/$rest}"
        return 0
    done
    return 1
}

# sot_daemon_path PATH — PATH in the spelling of the daemon at ENDPOINT (the
# caller's scope, as sot_oneshot_request reads it). A pipe: daemon is a native
# Windows process: it reads git-bash's /c/Users/... as a folder on the current
# drive and answers no_such_path, and MSYS converts paths only in a native
# program's argv, never inside a JSON payload, so the path goes through
# `cygpath -m` (C:/Users/..., sot_native_path). Every other daemon reads the path as written.
# Keyed on the endpoint, never on this shell: a Windows caller reaching a Unix
# daemon over ssh: sends the path unchanged. Prints nothing and returns 1 when
# the conversion fails.
sot_daemon_path() {
    case "$ENDPOINT" in
        pipe:*) command -v cygpath > /dev/null 2>&1 && sot_native_path "$1" ;;
        *) printf '%s\n' "$1" ;;
    esac
}
