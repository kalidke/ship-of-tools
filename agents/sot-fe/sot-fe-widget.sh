# sot-fe's `widget`: a session shows how a job is going on its row, as a value, a progress or a series of numbers, with ONE
# `session.widget`. The daemon keeps the latest in memory and a page that reads `states` draws it; the window itself draws
# none. A job may call this in its loop, so the verb exits 0 whenever its arguments were well formed, also when no widget
# could be kept (it then says why on one line of standard error), and 2 only for arguments it cannot read.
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

# $1 is a number JSON can carry once jq has read it (a sign, digits, a fraction, an exponent): prints its JSON text, else
# returns 1. A name that is not one, or that no finite number holds, is arguments the verb cannot read.
_widget_number() {
    local text="$1" n re='^-?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][+-]?[0-9]+)?$'
    [[ "$text" =~ $re ]] || return 1
    n="$(jq -n --arg v "$text" '$v | tonumber | if (. == . and . != infinite and . != -infinite) then . else error("not finite") end' 2>/dev/null | tr -d '\r')" || return 1
    [ -n "$n" ] || return 1
    printf '%s' "$n"
}

# `sot-fe widget <form> ...`: $@ is the verb's whole argument list after `widget`. One request, never sent twice (a series
# adds its points to the one before).
send_widget() {
    local form="" label="" unit="" timeout="" endpoint="" flags_done=false arg num n
    local args=() nums=()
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
            # A negative number is an argument, not a flag.
            -[0-9]*|-.[0-9]*) args+=("$arg"); shift ;;
            -?*) _widget_usage "unknown flag '$arg'" ;;
            *) args+=("$arg"); shift ;;
        esac
    done
    form="${args[0]:-}"
    # The forms are checked before anything is sent, and a flag a form does not take is refused, not dropped.
    case "$form" in
        value)
            [ "${#args[@]}" -eq 2 ] || _widget_usage "value takes one text"
            [ -n "${args[1]}" ] || _widget_usage "value takes one text, which is not empty" ;;
        progress)
            [ "${#args[@]}" -eq 3 ] || _widget_usage "progress takes a value and the whole it is of"
            [ -z "$unit" ] || _widget_usage "progress takes no --unit"
            for n in "${args[@]:1}"; do
                num="$(_widget_number "$n")" || _widget_usage "'$n' is not a number"
                nums+=("$num")
            done ;;
        series)
            [ "${#args[@]}" -ge 2 ] || _widget_usage "series takes at least one number"
            for n in "${args[@]:1}"; do
                num="$(_widget_number "$n")" || _widget_usage "'$n' is not a number"
                nums+=("$num")
            done ;;
        clear)
            [ "${#args[@]}" -eq 1 ] || _widget_usage "clear takes no argument"
            [ -z "$unit$label" ] || _widget_usage "clear takes no --unit or --label" ;;
        '') _widget_usage "name a form" ;;
        *) _widget_usage "unknown form '$form'" ;;
    esac

    local row="${SOT_WORKSPACE_ID:-}"
    if [ -z "$row" ]; then
        echo "widget not kept: SOT_WORKSPACE_ID is unset, so this is not a Ship of Tools session and has no row to show one on." >&2
        exit 0
    fi
    [ -z "$timeout" ] || TIMEOUT="$timeout"
    [ -z "$endpoint" ] || ENDPOINT="$endpoint"
    if ! ENDPOINT="$(resolve_endpoint)"; then
        echo "widget not kept: could not find the sotd daemon (set --endpoint unix:/path, ssh:target or pipe:name, or \$SOT_FE_ENDPOINT)." >&2
        exit 0
    fi

    # The text, the unit and the label are free text and reach jq on stdin, as JSON strings (comm-lib-base.sh, free text and jq).
    local numbers="[]" req resp err
    if [ "${#nums[@]}" -gt 0 ]; then numbers="$(printf '%s\n' "${nums[@]}" | jq -sc . | tr -d '\r')"; fi
    if [ "$form" = clear ]; then
        req="$(sot_json_escape "$row" | jq -cn 'input as $row | {v:1, id:3, kind:"req", op:"session.widget", payload:{by:{row:$row}, clear:true}}')"
    else
        req="$({ sot_json_escape "$row"; sot_json_escape "$label"; sot_json_escape "$unit"; sot_json_escape "${args[1]:-}"; printf '%s\n' "$numbers"; } \
            | jq -cn --arg form "$form" 'input as $row | input as $label | input as $unit | input as $text | input as $nums
                | ({label:$label, form:$form}
                   + (if $form == "value" then {text:$text} elif $form == "progress" then {value:$nums[0], of:$nums[1]} else {points:$nums} end)
                   + (if $unit != "" and $form != "progress" then {unit:$unit} else {} end)) as $set
                | {v:1, id:3, kind:"req", op:"session.widget", payload:{by:{row:$row}, set:$set}}')"
    fi
    export SEND_TIMEOUT="${TIMEOUT:-10}"
    resp="$(sot_send "$req" session.widget || true)"
    if [ -z "$resp" ]; then
        echo "widget not kept: no answer from the computer that runs your sessions within ${SEND_TIMEOUT} s (via $ENDPOINT)." >&2
        exit 0
    fi
    err="$(printf '%s' "$resp" | sot_jq -r '.payload.error // empty' 2>/dev/null || true)"
    if [ -n "$err" ]; then
        case "$err" in
            "unknown op"*)
                echo "widget not kept: the computer that runs your sessions runs an older Ship of Tools, which has no widget." >&2 ;;
            *)
                echo "widget not kept: $(printf '%s' "$err" | LC_ALL=C tr '\000-\037\177' ' ')" >&2 ;;
        esac
        exit 0
    fi
    [ "$(printf '%s' "$resp" | sot_jq -r '.payload.ok // false' 2>/dev/null || true)" = true ] \
        || echo "widget not kept: the daemon's answer was not understood." >&2
    exit 0
}
