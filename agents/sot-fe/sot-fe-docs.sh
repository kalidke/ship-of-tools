# sot-fe's `docs`: an HTML page of a project shown to the person, in the preview where the window draws it live, and in
# the browser only where the preview cannot show it or a flag asks for the browser. What the page's file and its place say
# is decided before anything is sent; the window is looked at afterward for a few seconds at most, for what only it can
# say. Sourced by sot-fe; defines functions only.

# Why the page is sent to the browser, once _docs_in_preview has returned 1; empty where the send itself says it.
_DOCS_WHY=""

# What in the page file $1 no window's preview can show, in words; nothing for a page it can, or a file this computer
# does not hold. A `href` or `src` that starts with one `/` in the first 512 KiB is what the daemon refuses in the
# preview's place (pages' `root_relative_links`). The preview reaches no address but 127.0.0.1, so a script, a module's
# import, an import map or a style from another one is missing there; a font's is let pass, since the page reads without
# it, and what a comment holds is not loaded. The first 4 MiB are read.
_page_unshowable() {
    [ -f "$1" ] && [ -r "$1" ] || return 0
    LC_ALL=C awk 'function far(text, before,    host) {   # the address in TEXT after BEFORE, where the preview does not reach it
            if (!match(text, before "(https?:)?//")) return ""
            host = substr(text, RSTART + RLENGTH, 256); sub(/[^a-z0-9.-].*/, "", host)
            return (host == "" || host == "127.0.0.1" || host ~ /^fonts\./) ? "" : host
        }
        function say(what, host) { print "the page loads a " what " from " host ", and the preview reaches 127.0.0.1 alone, never the internet: keep the file beside the page to show it there"; exit }
        BEGIN { RS = "<" }
        (seen += length($0) + 1) <= 524288 && $0 ~ "(href|src)=[\042\047]/([^/]|$)" {
            print "a link of the page starts with /, and in the preview every link must be relative"; exit
        }
        inside == "" && /^!--/ { comment = 1 }
        comment { if (index($0, "-->")) comment = 0; next }
        {
            text = tolower(substr($0, 1, 65536)); tag = text; sub(/>.*/, "", tag)
            if (tag ~ /^\/(script|style)/) inside = ""
            else if (tag ~ /^script([ \t\r\n]|$)/) {
                if ((host = far(tag, "src[ \t\r\n]*=[ \t\r\n]*[\042\047]?")) != "") say("script", host)
                inside = tag ~ /importmap/ ? "map" : "script"
            }
            else if (tag ~ /^style([ \t\r\n]|$)/) inside = "style"
            else if (tag ~ /^link[ \t\r\n]/ && tag ~ /stylesheet/ && (host = far(tag, "href[ \t\r\n]*=[ \t\r\n]*[\042\047]?")) != "") say("style", host)
            host = inside == "map" ? far(text, ":[ \t\r\n]*\042") : inside == "script" ? far(text, "((^|[;}>\n\r])[ \t]*(import|export)[^;()\042\047]*|import[ \t\r\n]*\\([ \t\r\n]*)[\042\047]") : inside == "style" ? far(text, "@import[ \t\r\n]+(url\\()?[\042\047]?") : ""
            if (host != "") say(inside == "style" ? "style" : "script", host)
        }' < <(head -c 4194304 < "$1") 2>/dev/null || true
}

# What `sot-fe preview` says after a page it sent for the session $1.
say_page_note() {
    local why list
    [ -n "$PLACE_FILE" ] || return 0
    # A page behind a link out of the session's folder is served where another session's folder holds it, and else not at all.
    if ! _far_daemon && _through_link "$PLACE_ROOT" "$PLACE_REL" \
        && ! sot_relative_to "$PLACE_ROOT" "$(sot_canonical_path "$PLACE_FILE" 2>/dev/null || printf '%s' "$PLACE_FILE")" > /dev/null \
        && list="$(_ws_list 2>/dev/null)" && [ -z "$(_ws_holder "$list" "$PLACE_FILE")" ]; then
        echo "the page is not drawn there, its text is shown: $(_say_unserved "$PLACE_FILE" "$1")"
        return 0
    fi
    why="$(_page_unshowable "$PLACE_FILE")"
    if [ -n "$why" ]; then
        echo "the page will not be drawn there as it should be: $why. For the browser: sot-fe docs $1 \"$PLACE_FILE\""
    elif ! _far_daemon; then
        echo "a page is drawn live there where the window can draw one; 'sot-fe shown' says whether it is, once your person is on this session."
    fi
}

# Bounds the next request by what is left of the whole call's time, and by $1 seconds.
_DOCS_UNTIL=0
_docs_wait() {
    SEND_TIMEOUT=$((_DOCS_UNTIL - SECONDS - 1))
    [ "$SEND_TIMEOUT" -le "$1" ] || SEND_TIMEOUT="$1"
    [ "$SEND_TIMEOUT" -ge 1 ] || SEND_TIMEOUT=1
    export SEND_TIMEOUT
}

# What `docs` reads of the window for the file $given.node of the session $given.id: the window's name, whether it says that it
# draws no web page (`false`), and how it shows the file, with a tab and more after it: `elsewhere` (another session, or
# none), `behind` and what lies over the preview, `other` (not that file), or `page_state`'s word (sot-fe-shown.sh) and why.
_DOCS_STATE='(.payload.window | clean), (.payload.draws_web_pages | tostring),
        (.payload.row as $r
        | if $r == null or $r.workspace_id != $given.id then "elsewhere\t"
          elif $r.covered then "behind\ta drawer at full height, a maximized pane or the home page"
          elif $r.preview.kind == "canvas" then "behind\ta drawing canvas"
          elif $r.preview.view.kind? == "editing" then "behind\ta file being edited"
          elif $r.preview.kind != "file" or $r.preview.node_id != $given.node then "other\t"
          else ($r.preview | page_state(false) + "\t" + page_why) end)'

# _docs_in_preview WORKSPACE PAGE: shows the page PAGE (absolute) in the preview, says where it went and returns 0;
# returns 1 with _DOCS_WHY set where the preview cannot show it, for the browser. Exits 2 where neither can.
_docs_in_preview() {
    local ws="$1" page="$2" list="" row id slug holder=- window state last="" stop given j_id j_node j_slug j_path
    if ! _far_daemon && _own_session "$ws" && [ -n "${SOT_WORKSPACE:-}" ] && [ -n "${SOT_WORKSPACE_ID:-}" ]; then
        id="$SOT_WORKSPACE_ID" slug="$SOT_WORKSPACE" window="$SOT_WORKSPACE_ROOT"
    else
        _docs_list
        row="$(_ws_pick "$list" "$ws")"
        [ -n "$row" ] || { _DOCS_WHY="no session of that daemon is named '$ws', whose preview could show the page"; return 1; }
        { read -r id; read -r slug; read -r window; } <<<"$(printf '%s' "$row" | sot_jq -r '.workspace_id, .slug, .project_root')"
    fi
    _place "$ws" "$page" "$window"
    page="$PLACE_FILE"
    if [ -d "$page" ]; then   # a built site's folder: its first page
        page="${page%/}/index.html"
        [ -z "$PLACE_REL" ] || { PLACE_REL="${PLACE_REL%/}/index.html"; PLACE_REL="${PLACE_REL#./}"; }
    fi
    # Whose folder really holds the page: another's, or none's, only where it lies outside this one's or behind a link.
    if ! _far_daemon && { [ -z "$PLACE_REL" ] || _through_link "$PLACE_ROOT" "$PLACE_REL"; }; then
        [ -n "$list" ] || _docs_list
        holder="$(_ws_holder "$list" "$page")"
    fi
    if [ -z "$holder" ]; then
        echo "NOT SHOWN: $(_say_unserved "$page" "$slug")" >&2
        exit 2
    fi
    if [ -z "$PLACE_REL" ]; then
        _DOCS_WHY="the page is outside the folder of session $slug, and the preview shows a session's own files"
        [ "$holder" = - ] || _DOCS_WHY="$_DOCS_WHY; session $holder holds it, and sot-fe docs $holder \"$page\" shows it in the preview there"
        return 1
    fi
    _is_page "$PLACE_REL" || { _DOCS_WHY="it is no .html file (show-result shows any other file in the preview)"; return 1; }
    _DOCS_WHY="$(_page_unshowable "$page")"
    [ -z "$_DOCS_WHY" ] || return 1

    # What the window in use can do. One connected a moment ago has told nothing yet.
    _sot_json j_id "$id" && _sot_json j_node "files:$PLACE_REL" && _sot_json j_slug "$slug" && _sot_json j_path "$PLACE_REL" || exit 1
    given="{\"id\":$j_id,\"node\":$j_node}"
    _docs_wait 99; _read_shown "$_DOCS_STATE" "$given"
    if [ "$SHOWN_CODE" = no_report ]; then sleep 1; _docs_wait 99; _read_shown "$_DOCS_STATE" "$given"; fi
    case "$SHOWN_CODE" in
        "") ;;
        no_window|away) return 1 ;;   # the browser's own send goes to no window either, and says so
        no_report) _DOCS_WHY="the window in use runs an older Ship of Tools, which draws no web page in its preview"; return 1 ;;
        -) echo "ERROR: what the window shows is not known: $SHOWN_WORDS Nothing was sent." >&2; exit 1 ;;
        *) _DOCS_WHY="what the window shows is not known: $SHOWN_WORDS"; return 1 ;;
    esac
    window="${FIELD[0]}" state="${FIELD[2]}"
    if [ "${FIELD[1]}" = false ]; then _DOCS_WHY="$window draws no web page in its preview"; return 1; fi

    # No answer is asked for twice, so each has half of what is left.
    _docs_wait 99; SEND_TIMEOUT=$(((SEND_TIMEOUT + 1) / 2))
    FE_QUIET=true; send_fe_command preview "{\"workspace\":$j_slug,\"path\":$j_path}"; FE_QUIET=false

    # Only a session whose preview is on screen has more to say, and it says it within a second or two: the page's text
    # there is a page the window will not draw, for the browser (told twice, since the text of an earlier try may still show).
    stop=$((SECONDS + 3))
    case "$state" in elsewhere*|behind*) stop=0 ;; esac
    while [ "$SECONDS" -lt "$stop" ]; do
        sleep 0.5
        _docs_wait 2; _read_shown "$_DOCS_STATE" "$given"
        state="unknown"; [ -n "$SHOWN_CODE" ] || state="${FIELD[2]}"
        case "$state" in
            text*|seems_text*) [ "$state" != "$last" ] || break ;;
            other*|coming*|unknown|"") ;;
            *) break ;;
        esac
        last="$state"
    done
    local sent="sent to the preview of session $slug on $window: $PLACE_REL" told="'sot-fe shown' says whether it is drawn" more="${state#*$'\t'}"
    case "$state" in
        text*|seems_text*) _DOCS_WHY="the preview on $window shows the text of the page instead: $more"; return 1 ;;
        drawn*) echo "shown in the preview of session $slug on $window, drawn live: $PLACE_REL" ;;
        seems_drawn*) echo "$sent. The window has it, and it is drawn or about to be; $told." ;;
        behind*) echo "$sent. It lies behind $more, and shows when that goes; then $told." ;;
        elsewhere*) echo "$sent. That window shows another session now, so the page is badged on session $slug and shows when your person goes there; then $told." ;;
        *) echo "$sent. The window has not said yet that it shows the page; $told." ;;
    esac
    case "$state" in drawn*|seems_drawn*) ;; *) _say_unseen "  " ;; esac
    echo "  Nothing opened in the browser; for a person who asks for it: sot-fe docs $slug \"$page\" --browser"
}

# The daemon's sessions, in the caller's `list`; exits 1 where it gives none.
_docs_list() {
    _docs_wait 99
    list="$(_ws_list 2>/dev/null)" || { echo "ERROR: the daemon at $ENDPOINT gave no list of its sessions within ${SEND_TIMEOUT} s. Nothing was sent, and nothing is known of the page." >&2; exit 1; }
}

# `docs`: WORKSPACE and PAGE as typed. A flag that names a window or a right (--fe, --direct, --direct-all, --shared) goes
# to the browser with what it always sent; so does --browser, for a page that is there.
send_docs() {
    local ws="$1" page="$2" sent j_ws direct
    _DOCS_UNTIL=$((SECONDS + ${TIMEOUT:-10})) ASK_ALL="${TIMEOUT:-10}"
    _need_endpoint
    if [ "$SHARED$DIRECT" = falsenone ] && [ -z "$FE" ]; then
        # Neither the preview nor the browser can say that a page is not there, so it is said here, where the files are this computer's.
        if ! _far_daemon; then
            _must_be_there "$page" "$page"
            if [ -d "$page" ] && [ ! -r "$page/index.html" ]; then
                echo "NOT SHOWN: the folder $page holds no index.html. Name the page." >&2; exit 2
            fi
        fi
        if [ "$BROWSER" = false ] && _docs_in_preview "$ws" "$page"; then return 0; fi
        _docs_wait 99
    fi
    # The daemon stats the path as sent, inside a JSON payload, where Git Bash converts
    # nothing: a pipe: daemon, a native Windows process, gets its own spelling
    # (sot_daemon_path); any other daemon gets the path as written.
    sent="$(sot_daemon_path "$page")" \
        || { echo "ERROR: cannot give the path in the spelling of the daemon at $ENDPOINT (cygpath failed)" >&2; exit 1; }
    _sot_json sent "$sent" && _sot_json j_ws "$ws" || exit 1
    case "$DIRECT" in row) direct="{\"scope\":\"row\",\"workspace_id\":$j_ws}" ;; *) direct="{\"scope\":\"$DIRECT\"}" ;; esac
    send_fe_command docs "{\"workspace\":$j_ws,\"path\":$sent,\"direct\":$direct,\"shared\":$SHARED}"
    [ -z "$_DOCS_WHY" ] || echo "  sent to the browser, not the preview: $_DOCS_WHY"
    _say_unseen "  "
}
