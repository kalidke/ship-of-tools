# sot-fe's shared workspace verbs, for a session acting for the person whose computer runs it: `shared read`, ONE
# `shared.row_read`, and `shared change --stdin`, ONE `shared.row_change`. The daemon decides by the person's rights and
# records each change as made through this session; nothing here holds a key or an invitation.
# Sourced by sot-fe; defines functions only.

# The row this session runs in ($SOT_WORKSPACE_ID), into SHARED_ROW; refused (exit 2) with nothing sent when it is missing.
# Runs before any endpoint is found. The handle is the daemon's, from the row: a session's folder is any folder it works in
# (a worktree, a data folder, a subfolder), and comm-context names a handle only at the row's own root.
_shared_identity() {
    SHARED_ROW="${SOT_WORKSPACE_ID:-}"
    if [ -z "$SHARED_ROW" ]; then
        echo "refused: SOT_WORKSPACE_ID is unset, so this is not a Ship of Tools session and acts for no person. Nothing was sent." >&2
        exit 2
    fi
}

# A refusal the daemon gave: its words, with every control byte a space, and exit $2 (2: nothing was changed).
_shared_refused() {
    echo "refused: $(printf '%s' "$1" | LC_ALL=C tr '\000-\037\177' ' ')" >&2
    exit "${2:-2}"
}

# The reply $1 (empty for none) of the op $2, whose failure is exit 2 (a read changes nothing): the daemon's `error` words,
# or none. An older daemon does not know the op.
_shared_failed() {
    local resp="$1" err
    if [ -z "$resp" ]; then
        echo "refused: no answer from the computer that runs your sessions within ${SEND_TIMEOUT}s (via $ENDPOINT). Nothing was changed." >&2
        exit 2
    fi
    err="$(printf '%s' "$resp" | jq -r '.payload.error // empty')"
    [ -n "$err" ] || return 0
    case "$err" in
        "unknown op"*) _shared_refused "unsupported: the computer that runs your sessions runs an older Ship of Tools, which gives a session no access to the shared workspace" ;;
    esac
    _shared_refused "$err"
}

# Where this session is, as the daemon matches it to a project: the current folder (links resolved), its path from the top of its
# git checkout ("" at the top and outside one) and the url of every remote of that checkout. Prints the three as JSON strings on
# one line each, the remotes as one JSON list; nothing is read from the shared workspace here, and a folder outside git has no
# remotes. The match is the daemon's (the crate's `owner`).
_shared_here() {
    local folder prefix path remotes
    # A folder pointer is compared by the daemon, which knows C:/... and cannot resolve /c/...
    folder="$(sot_daemon_path "$(pwd -P)")" || return 1
    prefix="$(git rev-parse --show-prefix 2>/dev/null || true)"
    path="${prefix%/}"
    remotes="$(git config --get-regexp '^remote\..*\.url$' 2>/dev/null | sed 's/^[^ ]* //' || true)"
    { sot_json_escape "$folder"; sot_json_escape "$path"; printf '%s' "$remotes" | jq -Rs 'split("\n") | map(select(. != ""))'; }
}

# `sot-fe shared read [<project>]`, $1=the project as typed, "." for the project this session's folder belongs to, or "". One
# `shared.row_read`, which changes nothing, so a failure is exit 2 and there is no exit 3. Prints JSON, one line each, ASCII only
# (`jq -a`, so a record's text cannot move the terminal): the answer without its lists (the workspace, who the person is, whether
# the link is up, the revision the server follows or null, the names of the members the records name), then each record, then each of the person's own changes still
# waiting (one the server has answered and no read has brought into the records says `"answered": true`), each conflict and each refused change, as `{"waiting": ...}`, `{"conflict": ...}` and `{"refused": ...}`.
send_shared_read() {
    local project="$1" req resp
    _shared_identity
    _need_endpoint
    if [ "$project" = . ]; then
        req="$({ sot_json_escape "$SHARED_ROW"; _shared_here; } \
            | jq -cn 'input as $row | input as $folder | input as $path | input as $remotes
                | {v:1, id:3, kind:"req", op:"shared.row_read",
                   payload: {by:{row:$row}, here:{folder:$folder, path:$path, remotes:$remotes}}}')"
    else
        req="$({ sot_json_escape "$SHARED_ROW"; sot_json_escape "$project"; } \
            | jq -cn 'input as $row | input as $project
                | {v:1, id:3, kind:"req", op:"shared.row_read",
                   payload: ({by:{row:$row}} + (if $project == "" then {} else {project:$project} end))}')"
    fi
    # Past the daemon's own bound with a margin: the store's 6 s.
    export SEND_TIMEOUT="${TIMEOUT:-15}"
    resp="$(sot_send "$req" shared.row_read || true)"
    _shared_failed "$resp"
    printf '%s' "$resp" | jq -ac '.payload | del(.ok, .records, .waiting, .conflicts, .refused),
        (.records[]?), (.waiting[]? | {waiting: .}), (.conflicts[]? | {conflict: .}), (.refused[]? | {refused: .})'
}

# `sot-fe shared change --stdin`, $1=the JSON on standard input: an object with `sets`, a list, as the page's shared.change
# takes it (any other member is ignored; `via` is the daemon's). One `shared.row_change`, never sent twice. Exits 0 with
# `applied <n> of <m> sets in change <id>` when the server applied every set; 4 with that line and a `conflict ...` line for
# each set the server held back (its stored value changed meanwhile; the others are applied); 2 with `refused: <words>`
# when nothing was changed; 3 when the change is queued and the server has not answered (do not send it again; read).
send_shared_change() {
    local body="$1" sets req resp err
    if ! sets="$(printf '%s' "$body" | jq -c 'if type == "object" and (.sets | type) == "array" then .sets else error("no sets") end' 2>/dev/null)" || [ -z "$sets" ]; then
        echo "usage: sot-fe shared change --stdin [--timeout <s>]  -- standard input is a JSON object with \`sets\`, a list of sets, as the page's shared.change takes it" >&2
        exit 1
    fi
    _shared_identity
    _need_endpoint
    req="$({ printf '%s\n' "$sets"; sot_json_escape "$SHARED_ROW"; } \
        | jq -cn 'input as $sets | input as $row
            | {v:1, id:3, kind:"req", op:"shared.row_change", payload: {by:{row:$row}, sets:$sets}}')"
    # Past the daemon's own bounds with a margin: the queue's 6 s, the answer's 15 s and the store's 6 s (ROW_WITHIN).
    export SEND_TIMEOUT="${TIMEOUT:-40}"
    resp="$(sot_send "$req" shared.row_change || true)"
    if [ -z "$resp" ]; then
        echo "no answer: the change may be queued, and is then sent when the server answers; do not send it again; read the project with sot-fe shared read to see whether it was applied" >&2
        exit 3
    fi
    err="$(printf '%s' "$resp" | jq -r '.payload.error // empty')"
    if [ -n "$err" ]; then
        # The daemon queued it and the server has not answered: the one error that is not "nothing was changed".
        if [ "$(printf '%s' "$resp" | sot_jq -r '.payload.queued // false')" = true ]; then
            echo "unconfirmed: $(printf '%s' "$err" | LC_ALL=C tr '\000-\037\177' ' ')" >&2
            exit 3
        fi
        _shared_failed "$resp"
    fi
    # No `-a` beside `-r`: jq 1.6 crashes on the pair. A control byte of the server's words is a space; a line break stays.
    printf '%s' "$resp" | jq -r '.payload | "applied \(.applied) of \(.sets) sets in change \(.change_id)",
        (.conflicts[]? | "conflict \(.kind) \(.id) \(.field): you set \(.mine | tojson) and the server holds \(.stored | tojson); nothing of this set was changed")' \
        | LC_ALL=C tr '\000-\011\013-\037\177' ' '
    [ "$(printf '%s' "$resp" | sot_jq -r '.payload.conflicts | length')" = 0 ] || exit 4
}
