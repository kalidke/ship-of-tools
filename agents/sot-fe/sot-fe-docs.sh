# sot-fe's `docs`: an HTML page of a project shown to the person, in the preview where the window draws it live, and in
# the browser only where the preview cannot show it or a flag asks for the browser. Sourced by sot-fe; defines functions
# only.

# Why the page is opened in the browser, once _docs_in_preview has returned 1; empty where the send itself says it.
_DOCS_WHY=""

# What in the page file $1 no window's preview can show, in words; nothing for a page it can, or a file this computer
# does not hold. A `href` or `src` that starts with one `/` in the first 512 KiB is what the daemon refuses in the
# preview's place (pages' `root_relative_links`). A script or a stylesheet from the internet is never reached from there; a
# font's is let pass, since the page reads without it.
_docs_unshowable() {
    [ -f "$1" ] && [ -r "$1" ] || return 0
    LC_ALL=C awk 'BEGIN { RS = "<" }
        (seen += length($0) + 1) <= 524288 && $0 ~ "(href|src)=[\042\047]/([^/]|$)" {
            print "a link of the page starts with /, and in the preview every link must be relative"; exit
        }
        {
            tag = tolower(substr($0, 1, 4096)); sub(/>.*/, "", tag)
            if (tag !~ /^script[ \t\r\n]/ && !(tag ~ /^link[ \t\r\n]/ && tag ~ /stylesheet/)) next
            if (!match(tag, "(src|href)[ \t\r\n]*=[ \t\r\n]*[\042\047]?(https?:)?//")) next
            host = substr(tag, RSTART + RLENGTH); sub(/[^a-z0-9.-].*/, "", host)
            if (host == "" || host == "127.0.0.1" || host ~ /^fonts\./) next
            print "the page loads a " (tag ~ /^script/ ? "script" : "style") " from " host ", and the preview reaches no internet address: keep the file beside the page to show it there"; exit
        }' "$1" 2>/dev/null || true
}

# How the window in use shows the file $2 of the session $1, from the answer in SHOWN: `elsewhere` (another session, or
# none), `other` and what the preview holds, or `page_state`'s word (sot-fe-shown.sh), with a tab and the window's words
# after `text`, and `covered` after a page behind a cover.
_docs_state() {
    { printf '%s\n' "$SHOWN"; sot_json_escape "files:$2"; } | sot_jq -nr --arg id "$1" "$_SHOWN_JQ_DEFS"'
        input as $res | input as $node | $res.payload.row as $r
        | if $r == null or $r.workspace_id != $id then "elsewhere"
          elif $r.preview.kind != "file" then "other\t\($r.preview.kind|n)"
          elif $r.preview.node_id != $node then "other\t\($r.preview.node_id|ltrimstr("files:")|clean)"
          else ($r.preview | page_state($r.covered)) as $state
            | if $state == "none" then "other\tthe file being edited" else $state + "\t" + (if $state == "text" then $r.preview.web_page.why|clean elif $r.covered then "covered" else "" end) end end' 2>/dev/null
}

# _docs_in_preview WORKSPACE PAGE: shows the page PAGE (absolute, as the caller wrote it) in the preview, says where it
# went and returns 0; returns 1 with _DOCS_WHY set where the preview cannot show it, for the browser. Exits 2 where the
# window keeps showing something else.
_docs_in_preview() {
    local ws="$1" page="${2%/}" row="" id="" slug="" rel="" window n out rc state="" last="" same=0 detail=""
    export SEND_TIMEOUT="${TIMEOUT:-10}"
    row="$(_ws_row "$ws" 2>/dev/null)" || row=""
    if [ -z "$row" ]; then
        _DOCS_WHY="this computer's Ship of Tools names no session '$ws', whose preview could show the page"; return 1
    fi
    { read -r id; read -r slug; } <<<"$(printf '%s' "$row" | sot_jq -r '.workspace_id, .slug')"
    rel="$(sot_relative_to "$(printf '%s' "$row" | sot_jq -r '.project_root')" "$page")" \
        || rel="$(sot_relative_to "$(printf '%s' "$row" | sot_jq -r '.canonical_root // empty')" "$page")" || rel=""
    case "/$rel/" in
        //|*/../*) _DOCS_WHY="the page is outside the folder of session $slug, and the preview shows a session's own files"; return 1 ;;
    esac
    case "$(printf '%s' "$rel" | tr '[:upper:]' '[:lower:]')" in
        *.html|*.htm) ;;
        *)  # a built site's folder: its first page
            if [ ! -f "$page/index.html" ]; then _DOCS_WHY="it names no .html file"; return 1; fi
            page="$page/index.html"
            if [ "$rel" = . ]; then rel=index.html; else rel="$rel/index.html"; fi ;;
    esac
    _DOCS_WHY="$(_docs_unshowable "$page")"
    [ -z "$_DOCS_WHY" ] || return 1

    # What the window in use can do. One connected a moment ago has told nothing yet.
    for n in 1 2 3; do
        _read_shown
        [ "$SHOWN_CODE" = no_report ] && [ "$n" -lt 3 ] || break
        sleep 1
    done
    case "$SHOWN_CODE" in
        "") ;;
        no_window|away) return 1 ;;   # the browser's own send goes to no window either, and says so
        no_report) _DOCS_WHY="the window in use runs an older Ship of Tools, which draws no web page in its preview"; return 1 ;;
        *) _DOCS_WHY="what the window shows is not known: $SHOWN_WORDS"; return 1 ;;
    esac
    window="$(printf '%s' "$SHOWN" | sot_jq -r "$_SHOWN_JQ_DEFS"'.payload.window | clean')"
    if [ "$(printf '%s' "$SHOWN" | sot_jq -r '.payload.draws_web_pages')" = false ]; then
        _DOCS_WHY="$window draws no web page in its preview"; return 1
    fi

    # The path reaches jq on stdin (comm-lib-base.sh, free text and jq).
    out="$(send_fe_command preview "$(printf '%s' "$rel" | jq -Rsc --arg w "$slug" '{workspace:$w, path:.}')" 2>&1)" \
        || { rc=$?; printf '%s\n' "$out" >&2; exit "$rc"; }

    # Whether it is drawn. A window that does not say so (`seems_`) tells a page still on its way, for up to 2 s, as one
    # drawn, and the text of a page refused before may still show for a moment, so either counts once it has held longer.
    for n in 1 2 3 4 5 6 7 8 9 10 11 12; do
        sleep 0.5
        _read_shown
        state="$(_docs_state "$id" "$rel")" || state=""
        if [ "$state" = "$last" ]; then same=$((same + 1)); else last="$state" same=1; fi
        case "$state" in
            seems_*|text*) [ "$same" -lt 5 ] || break ;;
            drawn*|hidden*|elsewhere) [ "$same" -lt 2 ] || break ;;
        esac
    done
    case "$state" in *$'\t'*) detail="${state#*$'\t'}" ;; esac
    local browser="Nothing opened in the browser; for a person who asks for it: sot-fe docs $slug \"$page\" --browser"
    case "$state" in
        text*) _DOCS_WHY="the preview on $window shows the text of the page instead: ${detail:-it was refused there}"; return 1 ;;
        seems_text*) _DOCS_WHY="the preview on $window shows the text of the page instead, since that window draws no web page there (macOS, Wayland, no web view installed)"; return 1 ;;
        drawn*|seems_drawn*)
            if [ "$detail" = covered ]; then
                echo "in the preview of session $slug on $window, drawn live, behind what covers the preview there now: $rel"
            else
                echo "shown in the preview of session $slug on $window, drawn live: $rel"
            fi ;;
        hidden*)
            echo "in the preview of session $slug on $window, behind what covers the preview there now: $rel" ;;
        elsewhere)
            echo "sent to the preview of session $slug: $rel. $window shows another session now, so the page is badged on session $slug and is drawn when your person opens that; 'sot-fe shown' says then whether it is." ;;
        coming*|"")
            echo "sent to the preview of session $slug on $window: $rel. It is not drawn yet; 'sot-fe shown' says when it is." ;;
        *)
            echo "NOT SHOWN: $rel was sent to the preview of session $slug, and $window still shows ${detail:-something else} there. A file being edited keeps its place, and so does one where the new file cannot be read." >&2
            echo "  Look again with 'sot-fe shown', or tell your person in your reply." >&2
            exit 2 ;;
    esac
    echo "  $browser"
}

# `docs`: WORKSPACE and PAGE as typed. A flag that names a window or a right (--fe, --direct, --direct-all, --shared) and
# --browser go to the browser, as they always have.
send_docs() {
    local ws="$1" page="$2" sent args
    _need_endpoint
    if [ "$BROWSER$SHARED$DIRECT" = falsefalsenone ] && [ -z "$FE" ]; then
        if _docs_in_preview "$ws" "$page"; then return 0; fi
    fi
    # The daemon stats the path as sent, inside a JSON payload, where Git Bash converts
    # nothing: a pipe: daemon, a native Windows process, gets its own spelling
    # (sot_daemon_path); any other daemon gets the path as written.
    sent="$(sot_daemon_path "$page")" \
        || { echo "ERROR: cannot give the path in the spelling of the daemon at $ENDPOINT (cygpath failed)" >&2; exit 1; }
    # A path reaches jq on stdin (comm-lib-base.sh, free text and jq).
    args="$(printf '%s' "$sent" | jq -Rsc --arg w "$ws" --arg scope "$DIRECT" --argjson shared "$SHARED" \
        '{workspace:$w, path:., direct: (if $scope == "row" then {scope:$scope, workspace_id:$w} else {scope:$scope} end), shared:$shared}')"
    send_fe_command docs "$args"
    [ -z "$_DOCS_WHY" ] || echo "  opened in the browser, not the preview: $_DOCS_WHY"
}
