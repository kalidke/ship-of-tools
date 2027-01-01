# sot-fe's daemon request: resolve the endpoint, send one frame, the fe.command verbs, workspace lookup.
# Sourced by sot-fe; defines functions only.

# --- resolve the daemon endpoint ---
resolve_endpoint() {
    sot_daemon_endpoint "${ENDPOINT:-${SOT_FE_ENDPOINT:-${SOT_SPAWN_ENDPOINT:-}}}"
}

# Send a frame to the daemon, return the first response line matching op $2,
# through comm-lib's one-shot (`sot_oneshot_request`), which reaches a unix:,
# ssh: or pipe: endpoint and says hello first: the daemon admits a connection
# only by that first frame (`sot_hello_frame`, comm-lib.sh; ADR 0046 decision 1,
# ADR 0049 `## User isolation`).
# sot_send takes the reply by its op; `sot_oneshot_request` names a refused hello when no reply came.
sot_send() {
    # Delegates to comm-lib's hardened one-shot (poll-file read, writer
    # linger) — the old inline `writer | nc | grep -m1` raced the response
    # on a busy daemon. See sot_oneshot_request in comm-lib.sh.
    local frame="$1" op="$2"
    sot_oneshot_request "$frame" "$op"
}

# _ask FRAME OP: ANSWER is the daemon's answer, empty where none came, with why on stderr. The main shell keeps one connection
# for all its requests and closes it when the run ends (comm-lib's sot_ask), bounded by ASK_ALL seconds where the verb sets
# it; a subshell, which could not close that one, asks on one of its own.
ANSWER="" ASK_ALL="" _ASK_TRAP=""
_ask() {
    local secs="${SOT_SEND_TIMEOUT:-${SEND_TIMEOUT:-10}}"
    if [ "$BASH_SUBSHELL" != 0 ]; then ANSWER="$(sot_send "$1" "$2")" || ANSWER=""; return 0; fi
    if [ -z "$_ASK_TRAP" ]; then
        _ASK_TRAP=1
        trap 'trap "" HUP INT TERM; sot_ask_close; sot_end_by_signal' EXIT
        sot_cleanup_signals
    fi
    sot_ask "$1" "$2" "$secs" "${ASK_ALL:-$secs}" || :
    trap - PIPE
    ANSWER="$SOT_ANSWER"
}

# _fields JSON JQ-ARG...: FIELD holds the lines that one jq prints of JSON, without native jq.exe's carriage returns; rc 1 where
# jq fails. (A here-string: JSON goes in without a process of its own.)
FIELD=()
_fields() {
    local json="$1" out line; shift
    FIELD=()
    out="$(jq -r "$@" <<<"$json" 2>/dev/null)" || return 1
    # The strip is an assignment of its own: inside an array's parentheses Git Bash leaves the carriage return in place.
    while IFS= read -r line; do line="${line%$'\r'}"; FIELD+=("$line"); done <<<"$out"
}

# Frame an `fe.command.send` req from a cmd verb ($1, a literal of the dispatch below) + an args JSON object ($2),
# attaching `target` from --fe when set, and send it to the daemon. With FE_QUIET=true a success prints nothing.
FE_QUIET=false
send_fe_command() {
    local fe_cmd="$1" args_json="$2" target=""
    _need_endpoint
    if [ -n "$FE" ]; then _sot_json target "$FE" || exit 1; target=",\"target\":$target"; fi
    local req="{\"v\":1,\"id\":1,\"kind\":\"req\",\"op\":\"fe.command.send\",\"payload\":{\"cmd\":\"$fe_cmd\",\"args\":$args_json$target}}"
    _ask "$req" fe.command.send
    if [ -z "$ANSWER" ]; then
        # Empty response = the read lost a race (busy daemon, giant
        # broadcast frames queued ahead) — NOT proof of refusal: the daemon
        # broadcasts BEFORE acking, so the command may already have been
        # delivered. Retry once ONLY for idempotent commands (a replayed
        # preview/reveal/goto/mode/notify is a no-op FE-side); open_url and
        # docs.open would open a second tab, so those fail loud with a
        # rerun hint instead (codex review).
        case "$fe_cmd" in
            open_url|docs)
                echo "WARNING: no response — the command may or may not have been delivered." >&2
                echo "  (open commands are not auto-retried: a duplicate would open a second tab." >&2
                echo "   Check the target FE; rerun manually if nothing opened.)" >&2
                ;;
            *)
                echo "note: no response on first attempt — retrying once" >&2
                sleep 1
                _ask "$req" fe.command.send
                ;;
        esac
    fi
    _fields "$ANSWER" '.payload | (.ok == true), has("delivered_to"), (.delivered_to // ""), (.resolved_target // ""), (.away // "")' || FIELD=()
    if [ "${FIELD[0]:-}" != "true" ]; then
        echo "ERROR: fe.command.send ($fe_cmd) failed via $ENDPOINT" >&2
        [ -n "$ANSWER" ] && printf '  daemon said: %s\n' "$ANSWER" >&2
        exit 1
    fi
    # `delivered_to` (2026-09-09 field incident: an untargeted open-url acked
    # ok:true TWICE while landing on a machine other than the one the owner
    # was sitting at) is the daemon's own count of attached frontends this
    # command actually reached — ground truth, not a guess from --fe's
    # string shape. Absent means an old daemon that predates the field; only
    # there do we fall back to the previous blind-ack behaviour.
    local has_delivered="${FIELD[1]:-}" delivered_to="${FIELD[2]:-}" resolved_target="${FIELD[3]:-}" away="${FIELD[4]:-}"
    if [ "$has_delivered" = "true" ]; then
        # The window the person used last is away (asleep or closed): the daemon sent this to no other window.
        if [ "$delivered_to" = "0" ] && [ -n "$away" ]; then
            echo "NOT SHOWN: fe.command.send ($fe_cmd) went to no window: the window your person used last, on $away, is away (asleep or closed), and nothing opens on a computer they left." >&2
            echo "  Tell your person in your reply; a question's page stays reachable from the Queue." >&2
            exit 2
        fi
        # Ground truth, every verb: nothing can act on this send.
        if [ "$delivered_to" = "0" ]; then
            echo "ERROR: fe.command.send ($fe_cmd) reached NO attached frontend${FE:+ (target '$FE' matched nothing)}." >&2
            echo "  'sot-fe version' lists attached frontends (fe@<host> + active|idle)." >&2
            exit 2
        fi
        [ "$FE_QUIET" = false ] || return 0
        if [ -n "$resolved_target" ]; then
            echo "fe.command sent: cmd=$fe_cmd target=$resolved_target via $ENDPOINT"
        else
            echo "fe.command sent: cmd=$fe_cmd broadcast to $delivered_to frontend(s) via $ENDPOINT"
        fi
    else
        # Old daemon (predates delivered_to): relaunch with no --fe keeps
        # its 2026-09-08-review guard as the only signal available.
        # `resolved_target` absent means EITHER "no frontend is active right
        # now" OR "this daemon predates resolved_target" (it still
        # broadcasts the untouched request, and every FE refuses an
        # undirected relaunch -- nothing bounces, but nothing happens
        # either) -- both read identically: fail visibly instead of
        # reporting success for a command nobody executed. A current daemon
        # never reaches this branch -- see the delivered_to rule above.
        if [ "$fe_cmd" = relaunch ] && [ -z "${FE:-}" ] && [ -z "$resolved_target" ]; then
            echo "ERROR: no active frontend to relaunch -- supply --fe <host> ('sot-fe version' lists attached frontends)." >&2
            exit 2
        fi
        [ "$FE_QUIET" = false ] || return 0
        echo "fe.command sent: cmd=$fe_cmd${FE:+ target=$FE} via $ENDPOINT"
    fi
    case "$fe_cmd" in
        preview|reveal)
            echo "note: badges the target workspace row — the user is never yanked; when they visit that workspace the file is cursored in the nav AND rendered in the preview (complete show, always). --urgent --fe <host> is the user-requested focus-capture option." ;;
    esac
}

# Resolve ENDPOINT in the CALLER's shell (never from inside a $( ) subshell), once per run: the dispatcher calls it for
# a verb that needs the endpoint before it sends (`docs`, `repl run`: the path's spelling), and the sender calls it
# again at no cost. An unreachable daemon is reported as its own outcome. That distinction is
# load-bearing: a transport failure and a dead REPL look identical from a
# failing CLI and point at opposite fixes — one is your endpoint, the other is
# the kernel. A stale tcp: endpoint aimed at a dead port lands here.
_ENDPOINT_FOUND=""
_need_endpoint() {
    [ -z "$_ENDPOINT_FOUND" ] || return 0
    if ! ENDPOINT="$(resolve_endpoint)"; then
        echo "ERROR: could not find the sotd daemon — this is a TRANSPORT problem, not a REPL problem. Set --endpoint unix:/path, ssh:target[/host], or (Windows) pipe:name (or \$SOT_FE_ENDPOINT). A stale tcp: endpoint pointing at a dead port fails exactly like this." >&2
        exit 1
    fi
    _ENDPOINT_FOUND=1
}

# Fetch workspace.list once and echo the daemon's answer; no answer, or a refusal, is said and is rc 1.
_ws_list() {
    local resp err=""
    resp="$(SEND_TIMEOUT="${SEND_TIMEOUT:-15}" sot_send '{"v":1,"id":2,"kind":"req","op":"workspace.list","payload":{}}' workspace.list || true)"
    if [ -z "$resp" ]; then
        echo "ERROR: the daemon did not answer workspace.list via $ENDPOINT. TRANSPORT, not the REPL — nothing can be concluded about any kernel." >&2
        return 1
    fi
    # A daemon that REJECTS the request (bad/missing token, protocol skew)
    # answers with the SAME op and a {error, code} payload — which passes the
    # empty check above and then has no .workspaces to iterate. Unguarded,
    # that crashed jq ("Cannot iterate over null") on exactly the recovery
    # verbs a user runs when things are already broken. Surface the daemon's
    # own words instead.
    case "$resp" in *'"error":'*) err="$(jq -r '.payload.error // empty' <<<"$resp" 2>/dev/null)" || err="" ;; esac
    if [ -n "$err" ]; then
        echo "ERROR: the daemon refused workspace.list: $err [$(printf '%s' "$resp" | jq -r '.payload.code // "?"')] — likely a token/auth problem (\$SOT_TOKEN / ~/.config/sot/token), not a REPL problem." >&2
        return 1
    fi
    printf '%s\n' "$resp"
}

# The row of the answer $1 (_ws_list) that $2 names, by workspace_id, label OR slug, as compact JSON; empty when none.
# $2 is an identifier -- id-shaped, same allowlisted category as $WS/$ws_id elsewhere in this file.
_ws_pick() {
    printf '%s' "$1" | jq -c --arg w "$2" \
        'first((.payload.workspaces // [])[] | select(.workspace_id == $w or .label == $w or .slug == $w)) // empty'
}

# Fetch workspace.list once and echo the row matching $1 (_ws_pick).
#
# The daemon's own resolver accepts workspace_id and slug but NOT label, so a
# perfectly reasonable `repl interrupt <Label>` would come back as
# "unknown_workspace" from the daemon. Resolving here instead lets every repl
# verb accept the same three identifiers and fail with a message that names the
# alternatives.
# NOTE: this runs inside $( ) — a SUBSHELL — so it must NOT be the thing that
# resolves ENDPOINT: an assignment here dies with the subshell and the caller
# would send to an empty endpoint. Callers resolve first (see _need_endpoint).
_ws_row() {
    local list
    list="$(_ws_list)" || exit 1
    _ws_pick "$list" "$1"
}

# The session whose folder holds the file $2, by the answer $1 (_ws_list), every link of the file followed as the daemon
# follows them before it serves a page: the slug of the innermost one, `-` for the daemon's own default session, which no
# window lists, or where this computer cannot say; nothing where no session's folder holds it.
_ws_holder() {
    local real fold=false json
    real="$(sot_canonical_path "$2" 2>/dev/null)" && real="$(sot_native_path "$real" 2>/dev/null)" || { echo -; return 0; }
    ! command -v cygpath > /dev/null 2>&1 || fold=true
    _sot_json json "$real" || { echo -; return 0; }
    # The path reaches jq on stdin (comm-lib-base.sh, free text and jq).
    sot_jq -nr --argjson fold "$fold" '
        input as $list | (input | if $fold then ascii_downcase else . end) as $file
        | [($list.payload.workspaces // [])[]
            | ((.canonical_root // .project_root) | if $fold then split("\\") | join("/") | ascii_downcase else . end | rtrimstr("/")) as $root
            | select($file == $root or ($file | startswith($root + "/"))) | {deep: ($root | length), slug, is_default}]
        | sort_by(.deep) | last // empty | if .is_default == true then "-" else .slug end' <<<"$1"$'\n'"$json"
}

# The daemon runs on another computer, whose files this one cannot look at.
_far_daemon() { case "$ENDPOINT" in ssh:*) return 0 ;; *) return 1 ;; esac; }

# WORKSPACE is the session that this command runs in.
_own_session() { [ -n "${SOT_WORKSPACE_ROOT:-}" ] && { [ "$1" = "${SOT_WORKSPACE:-}" ] || [ "$1" = "${SOT_WORKSPACE_ID:-}" ]; }; }

# The folder of the session $1: this session's own from its environment, any other's from the daemon.
_ws_root() {
    local row
    if _own_session "$1"; then printf '%s\n' "$SOT_WORKSPACE_ROOT"; return 0; fi
    row="$(_ws_row "$1")" || return 1
    [ -n "$row" ] || { echo "ERROR: this computer's Ship of Tools has no session named '$1'." >&2; return 1; }
    printf '%s' "$row" | sot_jq -r '.project_root'
}

# The absolute path $1 with its `.`, `..` and empty names taken out by their words, no link looked at.
_fold() {
    local rest="$1/" out="" name
    case "$rest" in /*) ;; *) out="${rest%%/*}" rest="${rest#*/}" ;; esac   # a drive
    while [ -n "$rest" ]; do
        name="${rest%%/*}" rest="${rest#*/}"
        case "$name" in ""|.) ;; ..) out="${out%/*}" ;; *) out="$out/$name" ;; esac
    done
    printf '%s\n' "${out:-/}"
}

# Refuses, with exit 2, a FILE that is not there, before anything is sent: _must_be_there FILE TYPED [WHERE], in one set of
# words for every verb that shows a file. TYPED is the path as given, WHERE the folders it was looked for in.
_must_be_there() {
    [ ! -r "$1" ] || return 0
    echo "NOT SHOWN: this computer has no file '$2' that it can read${3:-}. Give the path alone, with no # or ? part." >&2
    exit 2
}

# Says, after the words $1, that nobody looked whether the file is there, where that is so.
_say_unseen() {
    ! _far_daemon || echo "$1whether that file is there is not known: it is on the computer of $ENDPOINT, whose files this one cannot look at."
}

# _place WORKSPACE PATH [ROOT]: the very file that PATH names, as typed, for a session, whose folder is ROOT where the
# caller knows it. PLACE_FILE is the file, absolute, PLACE_REL its path in that folder, empty where it lies outside it, and
# PLACE_ROOT the folder. A relative PATH is the current folder's file where there is one, as any command reads it, and else a
# path in the session's folder; for another session's name it is always that. A file that is not there is refused. The files
# of a daemon on another computer cannot be looked at (_say_unseen): a relative PATH is then sent as typed, and PLACE_FILE and
# PLACE_ROOT stay empty for it. On Windows a `\` between names is a `/`; elsewhere it is a letter
# of a name. A link in the session's folder is part of the path and is not followed,
# so results kept elsewhere and linked there are the session's; `.` and `..` go by their words, and only where the system
# reads another file there (`..` after a link) is the file's real folder taken. A file outside the folder is still the
# session's where the current checkout is another one, such as a git worktree given the same links, and the session's folder
# has the very same file at its path there; a namesake is not. Every way is a row of the table in
# agents/tests/test-sot-fe-shown.sh.
PLACE_FILE="" PLACE_REL="" PLACE_ROOT=""
_place() {
    local path="$2" plain dir top rel where=""
    PLACE_FILE="" PLACE_REL="" PLACE_ROOT="${3:-}"
    if ! _far_daemon && command -v cygpath > /dev/null 2>&1; then path="${path//\\//}"; fi
    case "$path" in
        /*|[A-Za-z]:[\\/]*) _place_root "$1" ;;
        *)
            if _far_daemon; then PLACE_REL="$path"; return 0; fi
            _place_root "$1"
            if _own_session "$1" && [ -e "$path" ]; then path="$PWD/$path"
            else
                where=" in the folder of session $1 ($PLACE_ROOT)"
                ! _own_session "$1" || where=", neither in the current folder nor$where"
                path="${PLACE_ROOT%/}/$path"
            fi ;;
    esac
    case "$path/" in
        */../*|*/./*|?*//*)
            _sot_native path "$path" || exit 1
            plain="$(_fold "$path")"
            if [ ! -e "$path" ] || [ "$plain" -ef "$path" ]; then path="$plain"
            elif [ -d "$path" ]; then dir="$(_sot_physical_dir "$path")" && path="$dir"
            else dir="$(_sot_physical_dir "${path%/*}")" && path="${dir%/}/${path##*/}"; fi || true ;;
    esac
    _far_daemon || _must_be_there "$path" "$2" "$where"
    PLACE_FILE="$path"
    PLACE_REL="$(sot_relative_to "$PLACE_ROOT" "$path")" || PLACE_REL=""
    if [ -z "$PLACE_REL" ] && top="$(git rev-parse --show-toplevel 2>/dev/null)" && rel="$(sot_relative_to "$top" "$path")" \
        && [ "${PLACE_ROOT%/}/$rel" -ef "$path" ]; then PLACE_REL="$rel"; fi
}
_place_root() {
    if [ -n "$PLACE_ROOT" ]; then return 0; elif _own_session "$1"; then PLACE_ROOT="$SOT_WORKSPACE_ROOT"; else PLACE_ROOT="$(_ws_root "$1")" || exit 1; fi
}

# A name on the way from the folder $1 down to its path $2, or the last, is a link, so the file can really lie elsewhere.
_through_link() {
    local at="${1%/}" rest="$2/"
    while [ -n "$rest" ]; do
        at="$at/${rest%%/*}" rest="${rest#*/}"
        [ ! -L "$at" ] || return 0
    done
    return 1
}

_is_page() { case "$1" in *.[hH][tT][mM][lL]|*.[hH][tT][mM]) return 0 ;; *) return 1 ;; esac; }

# In words, that the page $1 is served to neither the preview nor the browser, for the session $2.
_say_unserved() {
    echo "$1 really lies in $(dirname "$(sot_canonical_path "$1")"), outside the folder of every session, and neither the preview nor the browser is served a page from there."
    echo "  Copy it, with the files beside it that it needs, into the folder of session $2 and show the copy."
}

# The refusal of a file that `_place` found outside the folder of the session $1: what can be done with it. Exits 2.
_refuse_outside() {
    local list holder=""
    echo "NOT SHOWN: $PLACE_FILE lies outside the folder of session $1 ($PLACE_ROOT), and the preview shows a session's own files." >&2
    if list="$(_ws_list 2>/dev/null)"; then
        if _far_daemon; then holder=-; else holder="$(_ws_holder "$list" "$PLACE_FILE")"; fi
    fi
    case "$holder" in ""|-) ;; *) echo "  Session $holder holds it: sot-fe preview $holder \"$PLACE_FILE\" shows it in the preview there." >&2 ;; esac
    if [ -n "$holder" ] && _is_page "$PLACE_FILE"; then echo "  The browser can show the page: sot-fe docs $1 \"$PLACE_FILE\"" >&2; fi
    echo "  Or copy it, with the files beside it that it needs, into that folder and show the copy." >&2
    exit 2
}

# Best-effort id resolution for run/eval: echo $1's canonical workspace_id, or
# $1 UNCHANGED if it cannot be resolved. Strictly additive — every string that
# works today still goes through verbatim — so this can only ADD label support,
# never take away an id/slug that already worked (these verbs are called from
# skills and other scripts; a hard failure here would be a regression). Without
# it `repl status <Label>` would work while `repl eval <Label>` returned
# unknown_workspace, since the daemon's resolver takes id/slug only.
#
# COST DISCIPLINE: this sits on the run/eval hot path, so it must not add a
# round-trip when it cannot help. A canonical `ws-*` id needs no resolution —
# skip the lookup entirely. For everything else the lookup's socket budget is
# capped at min(--timeout, 10)s so a slow daemon cannot burn more of the
# caller's budget pre-flight than the caller allotted overall. A failed lookup
# passes through with one stderr note — silent downgrade would resurface later
# as a misattributed repl.execute failure.
_ws_id_or_passthrough() {
    local want="$1" row="" cap=10
    case "$want" in
        ws-*) printf '%s' "$want"; return 0 ;;
    esac
    if [ -n "$TIMEOUT" ] && [ "$TIMEOUT" -lt "$cap" ]; then cap="$TIMEOUT"; fi
    row="$(SEND_TIMEOUT="$cap" _ws_row "$want" 2>/dev/null || true)"
    if [ -n "$row" ]; then
        printf '%s' "$row" | sot_jq -r '.workspace_id'
    else
        echo "note: could not resolve '$want' via workspace.list (daemon slow, unreachable, or no such workspace) — sending it to the daemon as-is." >&2
        printf '%s' "$want"
    fi
}
