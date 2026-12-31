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

# The lines for an answer, the first of them the exit status: 0 when the window shows the asking session $own (outside a
# session, any session of this computer), 3 when it shows another session or none.
_SHOWN_LINES='(.payload.row.workspace_id? // "") as $id
        | (if $own == "" then "a session of this computer" elif $id == $own then "this session" else "another session" end) as $who
        | (if $id == "" or $who == "another session" then 3 else 0 end),
        (        .payload as $p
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
          end))'

# _read_shown FILTER [JSON]: one `fe.shown.read`. FIELD holds the lines that FILTER, a jq program with the definitions above,
# makes of the daemon's answer, in which `$own` is this session's id and `$given` the value JSON; and SHOWN_CODE is empty. Or
# SHOWN_CODE says why there is none, with the words in SHOWN_WORDS: a code of the daemon's, `unsupported` for an older
# daemon, `-` where nothing readable came.
SHOWN_CODE="" SHOWN_WORDS=""
_read_shown() {
    SHOWN_CODE="-" SHOWN_WORDS="no answer within ${SEND_TIMEOUT} s."
    _ask '{"v":1,"id":2,"kind":"req","op":"fe.shown.read","payload":{}}' fe.shown.read
    [ -n "$ANSWER" ] || return 0
    SHOWN_WORDS="the daemon's answer was not understood."
    _fields "$ANSWER"$'\n'"${2:-null}" -n --arg own "${SOT_WORKSPACE_ID:-}" "$_SHOWN_JQ_DEFS"'
        input as $answer | input as $given | $answer
        | if .payload.error then "refused", (.payload.code // "?" | clean), (.payload.error | clean) else "", ('"$1"') end' || return 0
    if [ "${FIELD[0]}" != refused ]; then SHOWN_CODE="" SHOWN_WORDS="" FIELD=("${FIELD[@]:1}"); return 0; fi
    SHOWN_CODE="${FIELD[1]}" SHOWN_WORDS="${FIELD[2]}"
    case "$SHOWN_WORDS" in "unknown op"*)
        SHOWN_CODE=unsupported
        SHOWN_WORDS="the computer that runs your sessions runs an older Ship of Tools, which cannot tell what a window shows." ;;
    esac
}

# Asks what the window in use shows: ONE `fe.shown.read`, never a second. Prints the lines (the verb's header says
# them). Exits 0 when the window shows this session (outside a session, any session of this computer), 3 when it shows
# another session or none, 2 for a refusal (the daemon's own words, `unsupported` for an older daemon, no answer).
send_shown() {
    _need_endpoint
    export SEND_TIMEOUT="${TIMEOUT:-10}"
    _read_shown "$_SHOWN_LINES"
    if [ -n "$SHOWN_CODE" ]; then
        [ "$SHOWN_CODE" != - ] && echo "refused $SHOWN_CODE: $SHOWN_WORDS" >&2 || echo "refused: $SHOWN_WORDS" >&2
        exit 2
    fi
    printf '%s\n' "${FIELD[@]:1}"
    exit "${FIELD[0]}"
}
