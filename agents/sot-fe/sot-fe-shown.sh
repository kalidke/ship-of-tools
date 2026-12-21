# sot-fe's `shown`: what the window in use shows in its preview, from one `fe.shown.read`, a read of memory that changes
# nothing. Sourced by sot-fe; defines functions only.

# jq's cleaning of what the daemon sent: every C0 byte, DEL, C1 control (U+0080 to U+009F) and the line and paragraph
# separators (U+2028, U+2029) of a string becomes a space (1.6 forms only), so a name cannot start a line of its own or
# move the terminal; `n` does the same to a number's text.
_SHOWN_JQ_DEFS='def clean: if type == "string" then explode | map(if . < 32 or . == 127 or (. >= 128 and . < 160) or . == 8232 or . == 8233 then 32 else . end) | implode else . end;
def n: tostring | clean;
def reg: "x=\(.x|n) y=\(.y|n) w=\(.w|n) h=\(.h|n)";'

# The lines for the reply $1, the asking session's words $2 (`this session`, `another session` or `a session of this
# computer`) in the session line.
_shown_lines() {
    printf '%s' "$1" | jq -r --arg who "$2" "$_SHOWN_JQ_DEFS"'
        .payload as $p
        | "window \($p.window|clean) (\($p.why|clean); \(if $p.used_s == null then "no input seen" else "used \($p.used_s|n) s ago" end)); reported \($p.report_s|n) s ago",
          ($p.row as $r | if $r == null then "session none: the window shows a session of another computer, this computer'"'"'s default session, or none" else
            "session \(if $r.slug == null then "\($r.workspace_id|clean) (not known to this computer)" else "\($r.slug|clean) (\($r.workspace_id|clean))" end): \($who)",
            (if $r.covered then "covered: the window draws no preview pane (a drawer at full height, a maximized pane or a layout with none)" else empty end),
            ($r.preview as $v | if $v.kind == "file" then
                "preview file \(($r.in_project // ($v.node_id | ltrimstr("files:")))|clean)",
                (if $r.path != null then "path \($r.path|clean)" else empty end),
                (if $v.pinned then "pinned" else empty end),
                ($v.view | if .kind == "image" and .region == null then "image; zoom \(.zoom|n); no region: nothing of it is drawn now"
                    elif .kind == "image" then "image \(.region.width|n)x\(.region.height|n) px; zoom \(.zoom|n); region \(.region|reg)"
                    elif .kind == "page" and .region == null then "page \(.page|n) of \(.pages|n); zoom \(.zoom|n); no region: nothing of it is drawn now"
                    elif .kind == "page" then "page \(.page|n) of \(.pages|n); zoom \(.zoom|n); region \(.region|reg) of \(.region.width|n)x\(.region.height|n) px"
                    elif .kind == "picture" then "picture: an SVG, a video frame or a plugin'"'"'s picture; no region"
                    elif .kind == "lines" then "lines \(.first|n)-\(.last|n)"
                    elif .kind == "text" then "lines unknown"
                    elif .kind == "editing" then "editing: the text on screen may differ from the file"
                    else "view \(.kind|n)" end)
              elif $v.kind == "empty" then "preview empty"
              elif $v.kind == "canvas" then "preview canvas"
              elif $v.kind == "chat_picture" then "preview chat-picture"
              elif $v.kind == "other" then "preview other: not a file of the project"
              else "preview \($v.kind|n)" end)
          end)'
}

# Asks what the window in use shows: ONE `fe.shown.read`, never a second. Prints the lines (the verb's header says
# them). Exits 0 when the window shows this session (outside a session, any session of this computer), 3 when it shows
# another session or none, 2 for a refusal (the daemon's own words, `unsupported` for an older daemon, no answer).
send_shown() {
    local req resp err code id who lines
    _need_endpoint
    req='{"v":1,"id":2,"kind":"req","op":"fe.shown.read","payload":{}}'
    export SEND_TIMEOUT="${TIMEOUT:-10}"
    resp="$(sot_send "$req" fe.shown.read || true)"
    if [ -z "$resp" ]; then
        echo "refused: no answer within ${SEND_TIMEOUT} s." >&2
        exit 2
    fi
    if ! err="$(printf '%s' "$resp" | jq -r "$_SHOWN_JQ_DEFS"'.payload.error // empty | clean' 2>/dev/null)"; then
        echo "refused: the daemon's answer was not understood." >&2
        exit 2
    fi
    if [ -n "$err" ]; then
        case "$err" in
            "unknown op"*)
                echo "refused unsupported: the computer that runs your sessions runs an older Ship of Tools, which cannot tell what a window shows." >&2
                exit 2 ;;
        esac
        code="$(printf '%s' "$resp" | jq -r "$_SHOWN_JQ_DEFS"'.payload.code // "?" | clean' 2>/dev/null || echo '?')"
        echo "refused $code: $err" >&2
        exit 2
    fi
    id="$(printf '%s' "$resp" | sot_jq -r '.payload.row.workspace_id // empty' 2>/dev/null || true)"
    who="another session"
    if [ -z "${SOT_WORKSPACE_ID:-}" ]; then
        who="a session of this computer"
    elif [ "$id" = "$SOT_WORKSPACE_ID" ]; then
        who="this session"
    fi
    if ! lines="$(_shown_lines "$resp" "$who" 2>/dev/null)"; then
        echo "refused: the daemon's answer was not understood." >&2
        exit 2
    fi
    printf '%s\n' "$lines"
    [ -n "$id" ] && [ "$who" != "another session" ] || exit 3
}
