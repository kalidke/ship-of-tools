#!/usr/bin/env bash
# PowerShell passes the installed tool and its arguments separately. Git's tools take precedence only here.
export PATH="/usr/bin:$PATH"
unset SOT_COMM_ROW_HANDLE SOT_SPAWN_ENDPOINT
export MSYS2_ENV_CONV_EXCL='SOT_SOCKET;SOT_COMM_HOME;SOT_COMM_BIN;SOT_COMM_SELF_FILE;SOTD_BIN;SOT_GIT_BASH;SOT_CODEX_TURN'
export SOT_COMM_BIN="${SOT_COMM_HOME:?the row did not name its comm folder}/bin"
case "${1:-}" in
    ''|*/*|*\\*) echo "comm-windows: expected an installed command name" >&2; exit 2 ;;
esac
tool="$SOT_COMM_BIN/$1"
if [ "$1" = show-result ]; then
    bin="$(cd "$SOT_COMM_BIN" && pwd)" || exit 1
    PATH="$bin:$PATH"
    tool="$HOME/.local/bin/show-result"
fi
shift
exec /usr/bin/bash "$tool" "$@"
