#!/usr/bin/env bash
# PowerShell passes the installed tool and its arguments separately. Git's tools take precedence only here.
export PATH="/usr/bin:$PATH"
unset SOT_COMM_ROW_HANDLE SOT_SPAWN_ENDPOINT SOT_FE_ENDPOINT
export MSYS2_ENV_CONV_EXCL='SOT_SOCKET;SOT_COMM_HOME;SOT_COMM_BIN;SOT_COMM_SELF_FILE;SOTD_BIN;SOT_GIT_BASH;SOT_CODEX_TURN;SOT_CODEX_THREAD_FILE'
export SOT_COMM_BIN="${SOT_COMM_HOME:?the row did not name its comm folder}/bin"
# Keep free text out of PowerShell source and its native argument conversion. A final
# sentinel keeps command substitution from trimming the text file's trailing newlines.
case "${1:-}" in
    --stdin-file|--text-file)
        [ "$#" -ge 3 ] || { echo "comm-windows: $1 needs a file and a command" >&2; exit 2; }
        if [ "$1" = --stdin-file ]; then
            exec < "$2" || exit 1
            shift 2
        else
            text="$(cat -- "$2" && printf .)" || exit 1
            shift 2
            set -- "$@" "${text%.}"
        fi ;;
esac
case "${1:-}" in
    ''|*/*|*\\*) echo "comm-windows: expected an installed command name" >&2; exit 2 ;;
esac
# The system status skill uses the daemon executable supplied by this leg.
if [ "$1" = sotd ]; then
    shift
    exec "${SOTD_BIN:?the row did not name its daemon}" "$@"
fi
tool="$SOT_COMM_BIN/$1"
if [ "$1" = show-result ]; then
    bin="$(cd "$SOT_COMM_BIN" && pwd)" || exit 1
    PATH="$bin:$PATH"
    tool="$HOME/.local/bin/show-result"
fi
shift
exec /usr/bin/bash "$tool" "$@"
