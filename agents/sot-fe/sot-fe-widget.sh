# sot-fe's `widget`: a session shows how a job is going on its row, as a value, a progress or a series of numbers, with ONE
# `session.widget`. The daemon keeps the latest in memory and a page that reads `states` draws it; the window itself draws
# none. A job may call this in its loop under `set -e`, so the verb exits 2 only for a command line it cannot read (an
# unknown form or flag, a missing argument) and 0 for everything else: what a job measured is content, never a reason to end
# it. When no widget was kept, or a number was left out, it says why in one line of standard error.
# Sourced by sot-fe; defines functions only.

_widget_usage() {
    {
        [ -z "${1:-}" ] || echo "sot-fe widget: $1"
        echo "usage: sot-fe widget value <text> [--unit <u>] [--label <l>]"
        echo "       sot-fe widget progress <value> <of> [--label <l>]"
        echo "       sot-fe widget series <number>... [--unit <u>] [--label <l>]"
        echo "       sot-fe widget clear"
        echo "       each also takes --endpoint <e> and --timeout <s>; a text that starts with '-' follows --"
    } >&2
    exit 2
}

# One line of standard error and exit 0: the widget was not kept, and why.
_widget_not_kept() {
    echo "widget not kept: $1" >&2
    exit 0
}

# $1 as one short printable word for a message: control bytes are spaces, and a long one is cut.
_widget_word() {
    printf '%s' "$1" | LC_ALL=C tr '\000-\037\177' ' ' | cut -c1-40
}

# `sot-fe widget <form> ...`: $@ is the verb's whole argument list after `widget`. One request, never sent twice (a series
# adds its points to the one before).
send_widget() {
    local form="" label="" unit="" timeout="" endpoint="" flags_done=false arg n
    local args=() good=() left_out=0 first_left=""
    local re='^-?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][+-]?[0-9]+)?$'
    while [ $# -gt 0 ]; do
        arg="$1"
        if [ "$flags_done" = true ]; then
            args+=("$arg"); shift; continue
        fi
        case "$arg" in
            --) flags_done=true; shift ;;
            -h|--help) usage 0 ;;
            --unit|--label|--endpoint|--timeout)
                [ $# -ge 2 ] || _widget_usage "$arg needs a value"
                case "$arg" in
                    --unit) unit="$2" ;;
                    --label) label="$2" ;;
                    --endpoint) endpoint="$2" ;;
                    --timeout)
                        case "$2" in ''|0|*[!0-9]*) _widget_usage "--timeout needs a whole number of seconds" ;; esac
                        timeout="$2" ;;
                esac
                shift 2 ;;
            # A negative number is an argument, not a flag, and so is a measured -inf or -nan: it is content, left out below.
            -[0-9]*|-.[0-9]*|-[iI][nN][fF]|-[iI][nN][fF][iI][nN][iI][tT][yY]|-[nN][aA][nN]) args+=("$arg"); shift ;;
            -?*) _widget_usage "unknown flag '$arg'" ;;
            *) args+=("$arg"); shift ;;
        esac
    done
    form="${args[0]:-}"
    # The shape of the command line is checked before anything else, and a flag a form does not take is refused, not dropped.
    case "$form" in
        value)
            [ "${#args[@]}" -eq 2 ] || _widget_usage "value takes one text" ;;
        progress)
            [ "${#args[@]}" -eq 3 ] || _widget_usage "progress takes a value and the whole it is of"
            [ -z "$unit" ] || _widget_usage "progress takes no --unit" ;;
        series)
            [ "${#args[@]}" -ge 2 ] || _widget_usage "series takes at least one number" ;;
        clear)
            [ "${#args[@]}" -eq 1 ] || _widget_usage "clear takes no argument"
            [ -z "$unit$label" ] || _widget_usage "clear takes no --unit or --label" ;;
        '') _widget_usage "name a form" ;;
        *) _widget_usage "unknown form '$form'" ;;
    esac

    # What a job measured is content. A number word is a plain decimal with an optional exponent; any other word (nan, inf, a
    # text) is not a number: a series leaves it out, as the wire's own rule does for a point that is not finite, and a progress
    # is not kept. The daemon keeps a series' last 120 points, so only the last 120 are sent. Done with no process of its own.
    case "$form" in
        value)
            [ -n "${args[1]}" ] || _widget_not_kept "the text is empty." ;;
        progress)
            for n in "${args[@]:1}"; do
                [[ "$n" =~ $re ]] || _widget_not_kept "a progress takes two finite numbers, and '$(_widget_word "$n")' is not one."
                good+=("$n")
            done ;;
        series)
            for n in "${args[@]:1}"; do
                if [[ "$n" =~ $re ]]; then
                    good+=("$n")
                else
                    [ "$left_out" -gt 0 ] || first_left="$(_widget_word "$n")"
                    left_out=$((left_out + 1))
                fi
            done
            [ "${#good[@]}" -gt 0 ] || _widget_not_kept "a series takes finite numbers, and '$first_left' is not one."
            [ "${#good[@]}" -le 120 ] || good=("${good[@]: -120}") ;;
    esac

    local row="${SOT_WORKSPACE_ID:-}"
    [ -n "$row" ] || _widget_not_kept "SOT_WORKSPACE_ID is unset, so this is not a Ship of Tools session and has no row to show one on."
    [ -z "$timeout" ] || TIMEOUT="$timeout"
    [ -z "$endpoint" ] || ENDPOINT="$endpoint"
    ENDPOINT="$(resolve_endpoint)" \
        || _widget_not_kept "could not find the sotd daemon (set --endpoint unix:/path, ssh:target or pipe:name, or \$SOT_FE_ENDPOINT)."

    # One jq process builds the request. The text, the unit and the label are free text and reach it on stdin, as JSON
    # strings (comm-lib-base.sh, free text and jq); the numbers are words the pattern above holds to digits, signs, a point
    # and an exponent, so they go in as a JSON list of strings and jq reads them as numbers (a number outside the range of a
    # double is not finite, and is left out as the wire's rule leaves it).
    local numbers="[]" req resp
    if [ "${#good[@]}" -gt 0 ]; then
        numbers="$(printf '"%s",' "${good[@]}")"
        numbers="[${numbers%,}]"
    fi
    if [ "$form" = clear ]; then
        req="$(sot_json_escape "$row" | jq -cn 'input as $row | {v:1, id:3, kind:"req", op:"session.widget", payload:{by:{row:$row}, clear:true}}')" \
            || _widget_not_kept "could not build the request (is jq working?)."
    else
        req="$({ sot_json_escape "$row"; sot_json_escape "$label"; sot_json_escape "$unit"; sot_json_escape "${args[1]:-}"; printf '%s\n' "$numbers"; } \
            | jq -cn --arg form "$form" 'input as $row | input as $lab | input as $unit | input as $text | input as $words
                | ($words | map(tonumber | . + 0 | select(isinfinite | not))) as $nums
                | if ($form == "progress" and ($nums | length) != 2) or ($form == "series" and ($nums | length) == 0) then empty else
                  ({label:$lab, form:$form}
                   + (if $form == "value" then {text:$text} elif $form == "progress" then {value:$nums[0], of:$nums[1]} else {points:$nums} end)
                   + (if $unit != "" and $form != "progress" then {unit:$unit} else {} end)) as $set
                  | {v:1, id:3, kind:"req", op:"session.widget", payload:{by:{row:$row}, set:$set}} end')" \
            || _widget_not_kept "could not build the request (is jq working?)."
        [ -n "$req" ] || _widget_not_kept "a $form takes finite numbers, and a number outside the range of a double is not one."
    fi

    # The transport says on standard error why it got no answer; that is kept for the one line instead of printed.
    local errf reason="" parsed err ok
    errf="$(mktemp "${TMPDIR:-/tmp}/sot-fe-widget.XXXXXX" 2>/dev/null)" || errf=/dev/null
    export SEND_TIMEOUT="${TIMEOUT:-10}"
    resp="$(sot_send "$req" session.widget 2>"$errf" || true)"
    if [ "$errf" != /dev/null ]; then
        reason="$(LC_ALL=C tr '\000-\037\177-\377' ' ' < "$errf" | tr -s ' ' | cut -c1-300)"
        reason="${reason%"${reason##*[![:space:]]}"}"
        rm -f "$errf"
    fi
    if [ -z "$resp" ]; then
        case "$reason" in
            *"hello refused: "*) _widget_not_kept "the daemon refused the connection: ${reason#*hello refused: }" ;;
            *[![:space:]]*)
                reason="${reason#sot_oneshot_request: }"
                reason="${reason#"$ENDPOINT": }"
                _widget_not_kept "could not reach the daemon at $ENDPOINT: $reason" ;;
        esac
        _widget_not_kept "no answer from the computer that runs your sessions within ${SEND_TIMEOUT} s (via $ENDPOINT)."
    fi
    # The daemon's words, with each control byte a space, then whether it said ok: one jq process for both.
    parsed="$(printf '%s' "$resp" | sot_jq -r '.payload | ((.error // "") | tostring | explode | map(if . < 32 or . == 127 then 32 else . end) | implode), ((.ok // false) | tostring)' 2>/dev/null || true)"
    err="${parsed%%$'\n'*}"
    ok="${parsed#*$'\n'}"
    if [ -n "$err" ]; then
        case "$err" in
            "unknown op"*) _widget_not_kept "the computer that runs your sessions runs an older Ship of Tools, which has no widget." ;;
            *) _widget_not_kept "$err" ;;
        esac
    fi
    [ "$ok" = true ] || _widget_not_kept "the daemon's answer was not understood."
    # Kept; a series that left out words that are not numbers says so, in one line.
    if [ "$left_out" -gt 0 ]; then
        echo "widget kept without $left_out word(s) that are not finite numbers (the first is '$first_left')." >&2
    fi
    exit 0
}
