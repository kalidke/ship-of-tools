# sot-fe's `widget`: shows how a job is going, as a value, a progress, a series of numbers or a picture on a small card, with a live web
# page as its full card where it has one, by writing the small JSON file `.sot-widgets/<name>.json` in the project's folder: the session's
# ($SOT_WORKSPACE_ROOT), or, outside one, the folder it is run in. Whoever writes such a file sets the widget (rows' contract, Widgets),
# so this needs no daemon and works on any computer that has the folder. A job may call it in its loop under `set -e`, so the verb exits 2
# only for a command line it cannot read (an unknown form or flag, a missing argument) and 0 for everything else: what a job measured is
# content, never a reason to end it. When no widget was kept, or a number was left out, it says why in one line of standard error.
# Sourced by sot-fe; defines functions only.

_widget_usage() {
    {
        [ -z "${1:-}" ] || echo "sot-fe widget: $1"
        echo "usage: sot-fe widget value <text> [--unit <u>]"
        echo "       sot-fe widget progress <value> <of>"
        echo "       sot-fe widget series <number>... [--unit <u>]"
        echo "       sot-fe widget image <file>"
        echo "       sot-fe widget page <file.html | name of a ready-made page> [--data <file.json> | --stdin]"
        echo "       the four before it also take such a page, as what opens from their card: --page <page> [--data <file.json> | --stdin]"
        echo "       each also takes --label <l>, --name <n> and --state done|failed|asks|idle; a text that starts with '-' follows --"
        echo "       and says of its job: --now <what runs>, --value <n> and --of <n> (how far), --read <Unix second>, --every <seconds>"
        echo "       sot-fe widget clear [--name <n>]"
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
    printf '%s' "$1" | LC_ALL=C tr '\000-\037\177' ' ' | cut -c1-"${2:-40}"
}

# The path of the file at $2 from the folder $1, every folder on the way resolved; nothing and 1 when it is not in there.
_widget_file() {
    local dir="." base="${2##*/}"
    case "$2" in */*) dir="${2%/*}/" ;; esac
    dir="$(unset CDPATH; cd -P -- "$dir" 2>/dev/null && pwd -P)" && [ -f "$dir/$base" ] || return 1
    sot_relative_to "$1" "$dir/$base"
}

# `sot-fe widget <form> ...`: $@ is the verb's whole argument list after `widget`.
set_widget() {
    local form="" label="" unit="" name="" state="" page="" data="" had="" flags_done=false arg n
    local now="" value="" of="" read="" every="" facts_out="" long=""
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
            --stdin) [ -z "$data" ] || _widget_usage "the data comes from one place"; data=-; shift ;;
            --unit|--label|--name|--state|--size|--page|--data|--now|--value|--of|--read|--every)
                [ $# -ge 2 ] || _widget_usage "$arg needs a value"
                case "$arg" in
                    --unit) unit="$2" ;;
                    --label) label="$2" ;;
                    --now) now="$2" ;;
                    # what a job measured is content here too: a word that is no number is left out
                    --value|--of|--read|--every)
                        if [[ "$2" =~ $re ]]; then
                            case "$arg" in --value) value="$2" ;; --of) of="$2" ;; --read) read="$2" ;; *) every="$2" ;; esac
                        else facts_out="$facts_out, $arg"; fi ;;
                    --size) ;;   # every card has one size now; a job that still names one goes on
                    --page) page="$2" ;;
                    --data) [ -z "$data" ] || _widget_usage "the data comes from one place"; data="$2" ;;
                    --name)
                        case "$2" in ''|.*|*[!A-Za-z0-9._-]*) _widget_usage "a name is letters, digits, '-', '_' and '.', and starts with no '.'" ;; esac
                        [ "${#2}" -le 200 ] || _widget_usage "a name is at most 200 characters"
                        name="$2" ;;
                    --state)
                        case "$2" in done|failed|asks|idle) state="$2" ;; *) _widget_usage "a state is done, failed, asks (it waits for its person) or idle (in order, and not running); a job with none runs" ;; esac ;;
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
        value) [ "${#args[@]}" -eq 2 ] || _widget_usage "value takes one text" ;;
        progress) [ "${#args[@]}" -eq 3 ] || _widget_usage "progress takes a value and the whole it is of" ;;
        # A state alone ends the series the file has.
        series) [ "${#args[@]}" -ge 2 ] || [ -n "$state" ] || _widget_usage "series takes at least one number" ;;
        image) [ "${#args[@]}" -eq 2 ] || _widget_usage "image takes one file" ;;
        page) [ "${#args[@]}" -eq 2 ] || _widget_usage "page takes one file or the name of a ready-made page" ;;
        clear)
            [ "${#args[@]}" -eq 1 ] || _widget_usage "clear takes no argument"
            [ -z "$unit$label$state$page$data$now$value$of$read$every$facts_out" ] || _widget_usage "clear takes --name alone" ;;
        '') _widget_usage "name a form" ;;
        *) _widget_usage "unknown form '$form'" ;;
    esac
    case "$form" in progress|image|page) [ -z "$unit" ] || _widget_usage "$form takes no --unit" ;; esac
    [ "$form" != progress ] || [ -z "$value$of" ] || _widget_usage "progress has its value and its whole as its two numbers"
    if [ "$form" = page ]; then [ -z "$page" ] || _widget_usage "page names its page itself"; page="${args[1]}"
    else [ -n "$page" ] || [ -z "$data" ] || _widget_usage "--data and --stdin are of a page, which --page names"; fi

    local root="${SOT_WORKSPACE_ROOT:-}"
    [ -n "$root" ] && [ -d "$root" ] || root="$PWD"
    local dir="$root/.sot-widgets" failed
    if [ "$form" = clear ]; then
        # With no name every widget of the folder goes.
        if [ -n "$name" ]; then set -- "$dir/$name.json"; else set -- "$dir"/*.json; fi
        failed="$(LC_ALL=C rm -f -- "$@" 2>&1)" || echo "widget not cleared: $(_widget_word "$failed" 300)" >&2
        exit 0
    fi

    # What a job measured is content. A number word is a plain decimal with an optional exponent; any other word (nan, inf, a
    # text) is not a number: a series leaves it out, as the reader of the file does, and a progress is not kept. A series keeps
    # its last 500 points. Done with no process of its own.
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
            [ "${#good[@]}" -gt 0 ] || [ "$left_out" -eq 0 ] || _widget_not_kept "a series takes finite numbers, and '$first_left' is not one."
            [ "${#good[@]}" -le 500 ] || good=("${good[@]: -500}") ;;
        image)
            case "${args[1]}" in
                *.[pP][nN][gG]|*.[jJ][pP][gG]|*.[jJ][pP][eE][gG]|*.[sS][vV][gG]) ;;
                *) _widget_not_kept "'$(_widget_word "${args[1]}" 200)' is not a PNG, a JPEG or an SVG file by its name." ;;
            esac
            arg="$(_widget_file "$root" "${args[1]}")" \
                || _widget_not_kept "'$(_widget_word "${args[1]}" 200)' is not a file in the project's folder, $root."
            args[1]="$arg" ;;
    esac
    case "$page" in
        *.[hH][tT][mM][lL])
            arg="$(_widget_file "$root" "$page")" || _widget_not_kept "'$(_widget_word "$page" 200)' is not a file in the project's folder, $root."
            page="$arg" ;;
        '') [ "$form" != page ] || _widget_not_kept "the page has no name." ;;
        *[!A-Za-z0-9_-]*) _widget_not_kept "'$(_widget_word "$page" 200)' is neither an .html file nor the name of a ready-made page." ;;
    esac
    [ -z "$data" ] || [ "$data" = - ] || { [ -f "$data" ] && [ -r "$data" ]; } || _widget_not_kept "the data file '$(_widget_word "$data" 200)' cannot be read."

    # The widget's name is its label's, with one '-' for each run of characters a name does not have; with no label a page's own, else `main`.
    # Labels that leave nothing, such as two Greek letters, would all be one file.
    if [ -z "$name" ]; then
        arg=main; if [ "$form" = page ]; then arg="${page##*/}"; arg="${arg%.*}"; fi
        name="$(printf '%s' "${label:-$arg}" | LC_ALL=C tr -cs 'A-Za-z0-9._-' '-' | cut -c1-200)"
        name="${name#"${name%%[!.-]*}"}"
        name="${name%-}"
        [ -n "$name" ] || _widget_not_kept "the label '$(_widget_word "$label")' leaves no name for the file; give one with --name."
    fi
    local file="$dir/$name.json" numbers="[]" json

    # One jq process makes the file. The text, the unit, the label and what runs are free text and reach it on stdin, as JSON
    # strings (comm-lib-base.sh, free text and jq); the numbers are words the pattern above holds to digits, signs, a point
    # and an exponent, so they go in as a JSON list of strings and jq reads them as numbers (a number outside the range of a
    # double is not finite, and is left out as the reader leaves it). Then comes what the file had, and last, where it is given, a page's data,
    # one JSON object. A series goes on with the points its file had, unless that is another series (another label or unit) or one that had
    # ended. A label, a page and its data that are not given stay as the file had them, the page and the data unless the label is another job's. And a job that ends with nothing more
    # to say keeps what its file last said.
    if [ "${#good[@]}" -gt 0 ]; then
        numbers="$(printf '"%s",' "${good[@]}")"
        numbers="[${numbers%,}]"
    fi
    # What the file had is checked by a jq of its own only where data comes after it, which a torn one would take with it.
    if [ -n "$data" ] && [ -f "$file" ]; then had="$(jq -c . "$file" 2>/dev/null)" || had=""; fi
    json="$({ sot_json_escape "$label"; sot_json_escape "$unit"; sot_json_escape "${args[1]:-}"; sot_json_escape "$now"; sot_json_escape "$page"; printf '%s\n' "$numbers"
              if [ -n "$data" ]; then printf '%s\n' "${had:-null}"; if [ "$data" = - ]; then cat; else cat -- "$data"; fi
              elif [ -f "$file" ]; then cat -- "$file" 2>/dev/null || true; fi; } \
        | jq -cn --arg form "$form" --arg state "$state" --arg data "$data" \
            --arg value "$value" --arg of "$of" --arg read "$read" --arg every "$every" 'def finite: if . == "" then null else (tonumber | . + 0 | select(isinfinite | not)) // null end;
            input as $given_lab | input as $unit | input as $text | input as $now | input as $named | input as $words
            | (try input catch null | if type == "object" then . else {} end) as $had | (if $data == "" then null else (try input catch null) end) as $given
            | (if $given_lab == "" then ($had.label | strings) // "" else $given_lab end) as $lab
            | ($words | map(tonumber | . + 0 | select(isinfinite | not))) as $nums
            | (if $had.form == "series" and ($had.label // "") == $lab and ($had.unit // "") == $unit
                  and ($nums == [] or ($had.state != "done" and $had.state != "failed")) then [$had.points[]? | numbers | select(isnan or isinfinite | not)] else [] end) as $before
            | (($had.label // "") == $lab) as $same
            | (if $named != "" then $named elif $same then ($had.page | strings) // "" else "" end) as $page
            | (if $data != "" then $given elif $same then $had.data else null end) as $drawn
            | if $data != "" and ($given | type) != "object" then empty elif $form == "progress" and ($nums | length) != 2 or $form == "series" and $before + $nums == [] then empty else
              {form:$form} + (if $lab == "" then {} else {label:$lab} end)
              + (if $state != "" and $data == "" and $now + $value == "" then $had | {now, value, of} else {now:(if $now == "" then null else $now end), value:($value | finite), of:($of | finite)} end
                 | . + {read:($read | finite), every:($every | finite)} | with_entries(select(.value != null)))
              + (if $form == "value" then {text:$text} elif $form == "progress" then {value:$nums[0], of:$nums[1]}
                 elif $form == "image" then {file:$text} elif $form == "series" then {points:(($before + $nums)[-500:])} else {} end)
              + (if $page == "" then {} else {page:$page} + (if $drawn == null then {} else {data:$drawn} end) end)
              + (if $unit == "" then {} else {unit:$unit} end) + (if $state == "" then {} else {state:$state} end) end' 2>/dev/null)" \
        || _widget_not_kept "could not make the file (is jq working?)."
    json="${json%$'\r'}"
    if [ -z "$json" ]; then
        # Data that is one is not what was wrong.
        [ -z "$data" ] || [ "$form" = progress ] || _widget_not_kept "a page's data is one JSON object, and this is none."
        [ "${#good[@]}" -gt 0 ] || _widget_not_kept "there is no series of this label and unit to end."
        _widget_not_kept "a $form takes finite numbers, and a number outside the range of a double is not one."
    fi

    # The daemon reads no larger file.
    [ "${#json}" -le 1000000 ] || _widget_not_kept "its data is larger than 1 MB; give the page fewer numbers."
    # Written beside and renamed, so no reader meets half a file. The folder holds nothing for git: whoever makes it here says so
    # to git inside it, so no file of the project is changed.
    failed="$({ { [ -d "$dir" ] || { mkdir -- "$dir" && printf '*\n' > "$dir/.gitignore"; } || [ -d "$dir" ]; } \
                && printf '%s\n' "$json" > "$dir/.$name.$$" && mv -f -- "$dir/.$name.$$" "$file"; } 2>&1)" || {
        rm -f -- "$dir/.$name.$$" 2>/dev/null || true
        _widget_not_kept "could not write $file: $(_widget_word "${failed##*: }" 200)."
    }
    # Kept; a series that left out words that are not numbers says so, in one line.
    if [ "$left_out" -gt 0 ]; then
        echo "widget kept without $left_out word(s) that are not finite numbers (the first is '$first_left')." >&2
    fi
    [ -z "$facts_out" ] || echo "widget kept without ${facts_out#, }: that takes a finite number." >&2
    # In characters, whatever the locale: a byte that goes on with one is none of its own.
    for arg in label now; do
        n="$(printf '%s' "${!arg}" | LC_ALL=C tr -d '\200-\277' | wc -c | tr -d ' ')"
        [ "$n" -le 40 ] || long="${long:+$long, }--$arg has $n"
    done
    [ -z "$long" ] || echo "widget kept; its card shows 40 characters: $long." >&2
    exit 0
}
