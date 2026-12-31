# sot-fe's `shown`: what the window in use shows in its preview, from one `fe.shown.read`, a read of memory that changes
# nothing. `docs` (sot-fe-docs.sh) asks the same way whether the page it sent is drawn. Sourced by sot-fe; defines
# functions only.

# jq's cleaning of what the daemon sent: every C0 byte, DEL, C1 control (U+0080 to U+009F) and the line and paragraph
# separators (U+2028, U+2029) of a string becomes a space (1.6 forms only), so a name cannot start a line of its own or
# move the terminal; `n` does the same to a number's text. `page_state` says how the window shows the web page of the
# file `.` (a `file` preview, `$covered` the row's): a window that tells it (`web_page`) is read as it says, `drawn`, `coming`
# or `text`; one that does not tells a page by its view, no lines for a page and lines for the text shown in its place,
# which is `seems_drawn` (or up to 2 s on its way) and `seems_text`; `hidden` under a cover, where the view says nothing of
# the page: the home page and the Projects overview stop it, and its file is told by lines. `page_why` is why the text shows,
# the window's words or, where it has none, the choice that leaves.
_SHOWN_JQ_DEFS='def clean: if type == "string" then explode | map(if . < 32 or . == 127 or (. >= 128 and . < 160) or . == 8232 or . == 8233 then 32 else . end) | implode else . end;
def n: tostring | clean;
def page_state($covered): if (.web_page | type) == "object" then (if .web_page.drawn == true then "drawn" elif .web_page.why != null then "text" else "coming" end)
    elif .view.kind == "editing" or ((.node_id // "") | ascii_downcase | endswith(".html") or endswith(".htm") | not) then "none"
    elif $covered then "hidden" elif .view.kind == "lines" then "seems_text" else "seems_drawn" end;
def page_why: (.web_page.why? | strings | clean) // "either this window draws no web page in its preview (macOS, Wayland, no web view installed), or the page was refused there (a link of it starts with /, or its file really lies outside every session'"'"'s folder)";
def reg: "x=\(.x|n) y=\(.y|n) w=\(.w|n) h=\(.h|n)";'

# The lines for the reply $1, the asking session's words $2 (`this session`, `another session` or `a session of this
# computer`) in the session line.
_shown_lines() {
    printf '%s' "$1" | jq -r --arg who "$2" "$_SHOWN_JQ_DEFS"'
        .payload as $p
        | "window \($p.window|clean) (\($p.why|clean); \(if $p.used_s == null then "no input seen" else "used \($p.used_s|n) s ago" end)); reported \($p.report_s|n) s ago",
          ($p.row as $r | if $r == null then "session none: the window shows a session of another computer, this computer'"'"'s default session, or none" else
            "session \(if $r.slug == null then "\($r.workspace_id|clean) (not known to this computer)" else "\($r.slug|clean) (\($r.workspace_id|clean))" end): \($who)",
            (if $r.covered then "covered: the window draws no preview pane (a drawer at full height, a maximized pane, the home page or a layout with none)" else empty end),
            ($r.preview as $v | if $v.kind == "file" then
                "preview file \(($r.in_project // ($v.node_id | ltrimstr("files:")))|clean)",
                (if $r.path != null then "path \($r.path|clean)" else empty end),
                (if $v.pinned then "pinned" else empty end),
                ($v | page_state($r.covered)) as $page
                | (if $page == "drawn" or ($page == "seems_drawn" and $p.report_s >= 2) then "page: drawn live, as a web page"
                    elif $page == "seems_drawn" then "page: drawn live, as a web page, or still on its way: ask again in 2 s"
                    elif $page == "coming" then "page: on its way, not drawn yet: ask again in 2 s"
                    elif $page == "hidden" then "page: not known while the preview is covered"
                    elif $page == "text" or $page == "seems_text" then "page: not drawn, the text of the file is shown instead: \($v|page_why)"
                    else empty end),
                (if ["drawn", "seems_drawn", "coming", "hidden"] | index([$page]) then empty else $v.view | (if .kind == "image" and .region == null then "image; zoom \(.zoom|n); no region: nothing of it is drawn now"
                    elif .kind == "image" then "image \(.region.width|n)x\(.region.height|n) px; zoom \(.zoom|n); region \(.region|reg)"
                    elif .kind == "page" and .region == null then "page \(.page|n) of \(.pages|n); zoom \(.zoom|n); no region: nothing of it is drawn now"
                    elif .kind == "page" then "page \(.page|n) of \(.pages|n); zoom \(.zoom|n); region \(.region|reg) of \(.region.width|n)x\(.region.height|n) px"
                    elif .kind == "picture" then "picture: an SVG, a video frame or a plugin'"'"'s picture; no region"
                    elif .kind == "lines" then "lines \(.first|n)-\(.last|n)"
                    elif .kind == "text" then "lines unknown"
                    elif .kind == "editing" then "editing: the text on screen may differ from the file"
                    else "view \(.kind|n)" end) end)
              elif $v.kind == "empty" then "preview empty"
              elif $v.kind == "canvas" then "preview canvas"
              elif $v.kind == "chat_picture" then "preview chat-picture"
              elif $v.kind == "other" then "preview other: not a file of the project"
              else "preview \($v.kind|n)" end)
          end)'
}

# One `fe.shown.read`. SHOWN is the daemon's answer and SHOWN_CODE empty, or SHOWN_CODE says why there is none, with the
# words in SHOWN_WORDS: a code of the daemon's, `unsupported` for an older daemon, `-` where nothing readable came.
SHOWN="" SHOWN_CODE="" SHOWN_WORDS=""
_read_shown() {
    local err
    SHOWN_CODE="-"
    SHOWN="$(sot_send '{"v":1,"id":2,"kind":"req","op":"fe.shown.read","payload":{}}' fe.shown.read || true)"
    if [ -z "$SHOWN" ]; then
        SHOWN_WORDS="no answer within ${SEND_TIMEOUT} s."
    elif ! err="$(printf '%s' "$SHOWN" | jq -r "$_SHOWN_JQ_DEFS"'.payload.error // empty | clean' 2>/dev/null)"; then
        SHOWN_WORDS="the daemon's answer was not understood."
    elif [ -z "$err" ]; then
        SHOWN_CODE=""
    else
        case "$err" in
            "unknown op"*)
                SHOWN_CODE=unsupported
                SHOWN_WORDS="the computer that runs your sessions runs an older Ship of Tools, which cannot tell what a window shows." ;;
            *)
                SHOWN_CODE="$(printf '%s' "$SHOWN" | sot_jq -r "$_SHOWN_JQ_DEFS"'.payload.code // "?" | clean' 2>/dev/null || echo '?')"
                SHOWN_WORDS="$err" ;;
        esac
    fi
}

# Asks what the window in use shows: ONE `fe.shown.read`, never a second. Prints the lines (the verb's header says
# them). Exits 0 when the window shows this session (outside a session, any session of this computer), 3 when it shows
# another session or none, 2 for a refusal (the daemon's own words, `unsupported` for an older daemon, no answer).
send_shown() {
    local id who lines
    _need_endpoint
    export SEND_TIMEOUT="${TIMEOUT:-10}"
    _read_shown
    if [ -n "$SHOWN_CODE" ]; then
        [ "$SHOWN_CODE" != - ] && echo "refused $SHOWN_CODE: $SHOWN_WORDS" >&2 || echo "refused: $SHOWN_WORDS" >&2
        exit 2
    fi
    id="$(printf '%s' "$SHOWN" | sot_jq -r '.payload.row.workspace_id // empty' 2>/dev/null || true)"
    who="another session"
    if [ -z "${SOT_WORKSPACE_ID:-}" ]; then
        who="a session of this computer"
    elif [ "$id" = "$SOT_WORKSPACE_ID" ]; then
        who="this session"
    fi
    if ! lines="$(_shown_lines "$SHOWN" "$who" 2>/dev/null)"; then
        echo "refused: the daemon's answer was not understood." >&2
        exit 2
    fi
    printf '%s\n' "$lines"
    [ -n "$id" ] && [ "$who" != "another session" ] || exit 3
}
