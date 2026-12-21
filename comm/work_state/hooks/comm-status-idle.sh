#!/usr/bin/env bash
# comm-status-idle.sh — Claude Code and Codex `Stop` hook for comm agents. Four jobs,
# numbered by topic. They RUN in this order: the inbox read and (2)'s mail
# block, then a lock fault's once-block, on EVERY turn, a marker turn
# included; then (0); then (1) and the other nudges; then (3). While an inbox
# lock fault lasts, every block carries its warning first.
#
# A TURN A PERSON TYPED THAT ENDS WITH A VISIBLE REPLY (2026-12-15) is sent back
# for nothing but mail: after the mail block and the lock fault's once-block,
# which stay as they are, the nudges below (the long-turn nudge, the parked-row
# nudge, the auditor's findings, the `?` reminder and, on a marker turn, the
# question-shape, decision-page and wait nudges and the artifact audit) are all
# skipped, and a marker still stamps its line as written, as a stop-hook
# continuation does. A machine-started turn, and a typed one whose last reply
# is empty or only whitespace, keep every nudge described below.
#
#   (0) CLOSING MARKER (2026-09-09). A turn whose last reply opens a line with
#       `SITREP:` / `SITREP-QUESTION:` / `SITREP-WAITING:` has DECLARED its
#       end state (done / blocked / waiting) and written the report that state
#       demands (sitrep skill). The hook stamps that state EXPLICITLY, with the
#       rest of the marker line as the nav-row summary, so the chat and the
#       row come from one line and cannot disagree. Once the inbox check has
#       let the turn end, a marker ends the hook: no nudge, no auditor.
#       Unread mail, or a lock fault's once-block, holds a marker turn first,
#       unstamped; the turn end that finally passes stamps from the LAST marker
#       anywhere in the turn, because this hook's own held-turn notices do not
#       start a new turn (the slice pass below). Conversely, a HUMAN turn
#       that ends with an explicit blocked / waiting / done row and NO marker
#       gets one nudge naming the shape it owes (a machine wake never does — a
#       relay ack on a parked row is not a report). See sot-comm references/work-state.md.
#       Two refinements (decided 2026-09-10): (a) a HUMAN turn that was an EFFORT — many tool
#       calls or a long wall time — and ends green with no marker gets ONE
#       soft nudge: close with the sitrep block if the turn closed an effort,
#       with the question line if it reached a decision that parks work (never
#       with SITREP:, 2026-12-03), end with an empty reply if it was a step in a live exchange. Before this, only a
#       row the session had already parked was ever nudged, so the sessions
#       that never stamp were never reminded. Short turns are never nudged.
#       (b) WITHDRAWN the same day: a plain-language lint that sent a block
#       carrying identifiers back to be rewritten. A Stop send-back can only
#       APPEND a continuation, so the rewrite landed as a second, different
#       block under the first — the owner saw two waiting reports in a row.
#       The language rules live in the sitrep skill only. A question marker
#       missing its answer choices gets one shape nudge before stamping.
#
#       ARTIFACT AUDIT EXCEPTION (decided 2026-09-14): a session announced a
#       design brief in a file but never showed it. A marker still stamps the
#       row and ends the flow, EXCEPT: before exiting it runs the artifact-only
#       tier of comm-turn-auditor.sh once, and blocks with a show-result
#       reminder if that finds an unsurfaced result -- the row stays stamped
#       from the marker, only the missed badge gets a nudge.
#
#   (1) NUDGE (2026-12-03). A card in the person's Queue comes only from an explicit
#       closing `SITREP-QUESTION:` line with its options and a recommendation, or a
#       `blocked` stamp the session runs itself, for a decision that parks work;
#       no hook infers one from a `?`. So a turn a person started in the pane
#       that stayed under the effort line (EFFORT_TOOLS, EFFORT_SECS below) is
#       never reminded about its `?` or audited for a question (a question that
#       clarifies what they meant, or offers a next step that is none of those
#       kinds, is the reply), and in
#       any other turn, a machine-started one, the reminder or the turn
#       auditor's finding only says what makes a card, never to stamp blocked.
#       It is a REMINDER, never an auto-mark: the MODEL decides. A turn the
#       hook cannot measure reads as under the effort line.
#
#   (2) NEW MAIL. A turn does not end while directed sot-comm mail sits unread:
#       the hook reads this handle's inbox and, when a line newer than that
#       file's read cursor is addressed to it, blocks with "run comm-poll.sh". That is how a BUSY
#       session is reached — no watcher, no keystrokes, no human (2026-09-26). See the branches below for the exact rules.
#
#   (3) TURN END. Otherwise send `stop`: comm-status.sh sets `done` only when
#       `floor` was `user` and neither `question` nor `waiting` is set, then
#       clears `floor` — the row is a set of facts, and the reduction (not
#       this hook) decides blue/gray/red/purple from whatever facts remain
#       (ADR 0044 amendment 2026-09-19).
#
# Wired as a global Stop hook in ~/.claude/settings.json (src/claude_hooks.jl / update_comm).
# It fires at every turn-end in EVERY session. CRITICAL SAFETY: the nudge (which
# BLOCKS the stop / forces a continuation) fires ONLY for a joined comm agent — a
# non-comm session (human shell, etc.) takes the plain idle-floor path and is
# NEVER blocked. Every failure path also falls through to the floor + exit 0, so
# the hook can never wedge a turn; the one exception is a refused marker stamp
# (rc 2), which exits 0 and leaves the running floor in place.
#
# Source of truth: comm/work_state/hooks/comm-status-idle.sh in Ship of Tools,
# deployed to ~/.sot-comm/bin by ShipTools.update_comm(). Edit it there.
set -uo pipefail
# A headless claude launched BY comm tooling (the turn auditor's tier-2 call)
# runs these same hooks under the parent's identity: its prompt hook painted
# the parent's row working and its Stop hook floored it to done, one second
# after the parent's own marker had stamped blocked (field report, 2026-09-18).
# The launcher sets SOT_COMM_HOOKS=off; every status hook stands down on it.
[ "${SOT_COMM_HOOKS:-}" = off ] && exit 0
# Everything this hook writes is the comm folder's, so private (ADR 0049, User isolation): 077 from here, and the
# caller's mask back only where the auditor starts, whose `claude -p` writes the user's own files.
_caller_umask="$(umask)"
umask 077
# audit — the auditor, under the caller's mask: its claude -p writes the user's own files (it sets 077 again for its own writes).
audit() { ( umask "$_caller_umask"; "$AUDITOR" "$NAME" "$tp" ); }
HOME_DIR="${SOT_COMM_HOME:-$HOME/.sot-comm}"
STATUS="$HOME_DIR/bin/comm-status.sh"
SELF_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# comm-lib.sh, deployed layout first, then next to this file. It is only ever
# sourced in a subshell: for the tool list, the registry reads (sot_registry_read)
# and the mail gate below, each a `sotd comm` call (messaging's).
FE_LIB="$HOME_DIR/bin/comm-lib.sh"; [ -r "$FE_LIB" ] || FE_LIB="$SELF_DIR/comm-lib.sh"

# A second agent inside the session (codex exec, claude -p) is not the row's
# agent: no block, floor or stamp. The gate comes before the context call and
# needs only $$. Codex reports a refusal to its hook host. For Claude Code,
# status 1 is a child, silent; any other nonzero (an ancestry
# that cannot be read, a lib too old to hold the gate) says why in a
# systemMessage, and the hook still stands down.
if [ "${SOT_AGENT_KIND:-}" = codex ]; then
    # The warning belongs to this session even when the check refuses the Stop.
    input="$(cat 2>/dev/null || true)"
    [ ! -r "$HOME_DIR/bin/codex-turn.sh" ] || . "$HOME_DIR/bin/codex-turn.sh" <<< "$input"
    ( . "$FE_LIB" && sot_codex_hook_gate ) || exit 0
else
    _why="$( ( . "$FE_LIB" >/dev/null 2>&1 || exit 127; sot_require_agent ) 2>/dev/null )"; _rc=$?
    case "$_rc" in
        0) ;;
        1) exit 0 ;;
        *) [ -n "$_why" ] || _why="could not check whether this process is its own session's agent; comm-lib.sh did not load or lacks the check"
           _why="$(printf '%s' "$_why" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g')"
           printf '{"systemMessage":"sot-comm: %s"}\n' "$_why"
           exit 0 ;;
    esac
fi

# A Stop that lets the turn end sends `stop` (it sets `done` only when `floor`
# was `user` and neither `question` nor `waiting` is set, then clears `floor`);
# a Stop that blocks never does, so `floor` marks the turn until the Stop that
# ends it. A fact already set (by the marker, or an earlier declaration)
# survives untouched. `stop` also deletes `stop_at`, the mark this hook stamps
# at its start for the comm wake (comm/PROTOCOL.md, Waking).
turn_floor() {
    [ -x "$STATUS" ] || return 0
    if [ "${SOT_AGENT_KIND:-}" = codex ]; then
        "$STATUS" stop 2>/dev/null || true
    else
        "$STATUS" stop >/dev/null 2>&1 || true
    fi
}
# Every block this hook prints goes through print_block, which also records
# its exact reason, one JSON string per line, in $fb_file (named below): the
# transcript brings the block back as a "Stop hook feedback:" record, and the
# slice pass knows it by that text as this hook's own, not a new turn. A Stop
# that prints no block removes the file (the EXIT trap below). A failed write
# fails open: that feedback then reads as a prompt, as it did before.
blocked="" fb_file=""
print_block() {  # BLOCK_JSON
    blocked=1
    [ -n "$fb_file" ] || { printf '%s\n' "$1"; return 0; }
    { mkdir -p "$HOME_DIR/state" && printf '%s' "$1" | jq -c '.reason' >> "$fb_file"; } 2>/dev/null || true
    printf '%s\n' "$1"
}
# Every other block (all but the lock fault's own once-block, whose reason is
# the warning) goes through emit_block: while an inbox lock fault lasts, its
# warning ($lock_warn, read below) prefixes the reason. With no fault the JSON
# passes through byte for byte. The warning never begins with `/`, so --arg is
# safe from MSYS2's argv conversion.
# A missing tool ($tool_warn, set below) prefixes the reason the same way.
emit_block() {  # BLOCK_JSON
    local w="${tool_warn:+$tool_warn }${lock_warn:-}"
    w="${w% }"
    if [ -z "$w" ]; then print_block "$1"
    else print_block "$(printf '%s' "$1" | jq -c --arg w "$w" '.reason = $w + " " + .reason')"; fi
}
# The comm library's two cleanup-trap helpers, copied: this script does not load the library
# (comm/lib/comm-lib-base.sh, cleanup traps).
sot_cleanup_signals() {
    local s; _SOT_SIG=""
    for s in HUP:129 INT:130 TERM:143; do trap "trap '' HUP INT TERM; _SOT_SIG=${s%:*}; set +e; exit ${s#*:}" "${s%:*}"; done
}
sot_end_by_signal() { [ -z "${_SOT_SIG:-}" ] || { trap - "$_SOT_SIG"; exec sh -c 'kill -s "$1" "$$"' sh "$_SOT_SIG"; }; }

# Stop-hook input (JSON on stdin). Codex read it for the gate above.
[ "${SOT_AGENT_KIND:-}" = codex ] || input="$(cat 2>/dev/null || true)"
jqget() { printf '%s' "$input" | jq -j "$1" 2>/dev/null || true; }

# Comm-agent gate (the safety line): resolve our handle; ONLY a joined comm agent
# with a registry row is eligible for the nudge. Anyone else → plain idle floor,
# NEVER a block.
NAME=""
# comm-context lives in the comm home's bin (where update_comm deploys every
# script together); next to this file is the deployed layout too, kept as the
# fallback. In the repo checkout the hooks dir holds only hooks.
CTX="$HOME_DIR/bin/comm-context.sh"; [ -x "$CTX" ] || CTX="$SELF_DIR/comm-context.sh"
[ -x "$CTX" ] && eval "$("$CTX" 2>/dev/null)" 2>/dev/null || true
# The tools this hook runs besides sotd: it prints its blocks with jq. A session
# whose jq is missing would never be told of its mail, so the hook SAYS so
# instead of passing, and prints that block by hand. The list, the test and the
# message are comm-lib.sh's (sot_require_tools). A lib that
# cannot be read warns of nothing: the mail read below needs it too.
# shellcheck disable=SC2046
tool_warn="$( . "$FE_LIB" 2>/dev/null || exit 0
    sot_require_tools "check mail at turn end" jq 2>&1 | tr '\n' ' ')"
tool_warn="${tool_warn% }"
# sot_registry_read: 0 a row, 1 no row, 2 unreadable (a lib that cannot be
# sourced is 2 too, never "no row"). Only "no row" ends here; unreadable goes
# on to the mail gate, which reads the inbox files, not the registry.
_reg_rc=0
if [ -n "${NAME:-}" ]; then
    ( . "$FE_LIB" >/dev/null 2>&1 || exit 2; sot_registry_read "$NAME" >/dev/null ) || _reg_rc=$?
fi
if [ -z "${NAME:-}" ] || [ "$_reg_rc" -eq 1 ]; then
    turn_floor; exit 0
fi

# The comm wake holds the row while this mark is under a minute old, and
# `stop` deletes it. It protects the row once it has landed: the 1 s lock
# wait bounds the lock, not the write (on Linux the mark landed about 0.13 s
# after the hook started), so landing inside the daemon's 1.5 s hold is
# likely, not guaranteed.
( . "$FE_LIB" >/dev/null 2>&1 && sot_comm stop-mark "$NAME" ) >/dev/null 2>&1 || {
    [ "$?" != 3 ] || exit 0  # the locked entry named another Codex turn
}

# Clear the heartbeat's own throttle stamp for this session key (same key
# formula as comm-status-heartbeat.sh's _hb_key) so a tick left over from
# the tail of THIS turn can't gate the early-throttle exit on the NEXT
# turn's first tool call, which would otherwise skip the promote-to-working
# flip and leave the row purple/idle through real work.
rm -f "${HOME_DIR:?}/state/hb-$(printf '%s' "${CLAUDE_CODE_SESSION_ID:-${SOT_WORKSPACE_ID:-$PPID}}" | tr -c 'A-Za-z0-9._-' '_').tick" 2>/dev/null

tp="$(jqget '.transcript_path // empty')"
# The session's key for the tick files and the feedback record, which must be
# STABLE for the session: $PPID is not (every hook run is its own process), so
# the transcript path — one file per session — is the fallback before it.
mail_key="${CLAUDE_CODE_SESSION_ID:-${SOT_WORKSPACE_ID:-}}"
[ -n "$mail_key" ] && [ "$mail_key" != "nopane" ] || mail_key="${tp##*/}"
[ -n "$mail_key" ] || mail_key="$PPID"
# With no transcript path the key can fall to $PPID, which no later run shares,
# so nothing could find the record again: record nothing, and remove nothing.
# A missing tool: ONE block per episode, through a tick file keyed like the
# lock fault's (handle and session) and holding the warning, so a new
# tool going missing blocks again; every later block is prefixed by the warning
# (emit_block) and the first turn end with the tools present clears the tick.
# Failing open, like the other ticks, when the tick cannot be recorded. The
# block is printed by hand: jq itself may be the missing tool.
if [ -n "$tp" ]; then
    fb_file="$HOME_DIR/state/stop-feedback-$(printf '%s' "$mail_key" | tr -c 'A-Za-z0-9._-' '_').jsonl"
    # A cleanup trap; this shell does not load the library, so it arms itself (comm-lib-base.sh, cleanup traps).
    trap - HUP INT TERM
    trap 'trap "" HUP INT TERM; [ -n "$blocked" ] || rm -f -- "${fb_file:?}" 2>/dev/null; sot_end_by_signal' EXIT
    sot_cleanup_signals
fi

tool_tick="$HOME_DIR/state/tool-fault-$(printf '%s' "$NAME.$mail_key" | tr -c 'A-Za-z0-9._-' '_').tick"
if [ -z "$tool_warn" ]; then
    rm -f "${tool_tick:?}" 2>/dev/null
else
    echo "$tool_warn" >&2
    # Never inside a stop-hook continuation: with jq missing there may be no
    # stable session key, so the tick could never match and every Stop would
    # block again.
    case "$input" in *'"stop_hook_active":true'*) turn_floor; exit 0 ;; esac
    if [ "$(cat "$tool_tick" 2>/dev/null || true)" != "$tool_warn" ]; then
        mkdir -p "$HOME_DIR/state" 2>/dev/null || true
        if printf '%s' "$tool_warn" 2>/dev/null > "$tool_tick"; then
            print_block "$(printf '{"decision":"block","reason":"%s"}' "$tool_warn")"
            exit 0
        fi
    fi
fi

# The Claude turn's slice: everything after the last HUMAN/machine prompt (a
# `user` record whose content is a string / carries no tool_result -- tool
# results are `user` records too). One jq pass over that slice feeds two
# things: the effort counter (tool calls + wall seconds) and the closing text
# the marker check below searches. A full tail without its prompt gives
# lower bounds only if it contains Claude records. A Codex rollout from a
# Stop without a turn ID cannot establish Claude effort from its span.
# A short tail without a prompt contributes only marker text. To floor elapsed seconds exactly,
# subtract the whole seconds and borrow one if the ending fraction is smaller than the starting fraction.
# The text is EVERY assistant text block in the slice, joined in order, not
# just the last assistant record's (2026-09-14, live incident: a long reply
# opened with SITREP-WAITING: but the hook nudged "no closing marker" anyway).
# A long reply can stream across several assistant transcript records for one
# logical turn, and a marker opening an earlier record was silently dropped
# when only the last record was read.
#
# The turn is the LOGICAL turn: a block this hook printed comes back as a
# `user` record whose content is "Stop hook feedback:\n" plus the block's
# reason, and a record whose content EQUALS that for a reason in $fb_file is
# not a prompt, so the slice starts after the last prompt that is not one of
# them. The marker a held turn closed with therefore still counts at the turn
# end that passes. Any other "Stop hook feedback:" record, one this hook did
# not record, is a prompt (the origin correction below takes it as machine).
# The recorded reasons reach jq on stdin, ahead of the tail and each wrapped
# as {stop_feedback: R}, never through argv: a reason can hold free text, and
# MSYS2 rewrites an argument that looks like a path.
EFFORT_TOOLS=8; EFFORT_SECS=300; TAIL_LINES=3000
counts=""; last_text=""; prompt_text=""; slice_reply=""
# turn_id is the Codex Stop schema's extension. Its marker comes from the
# final message below; its effort is measured only after mail and markers pass.
turn_id="$(jqget '.turn_id | strings')"
if [ -z "$turn_id" ] && [ -n "$tp" ] && [ -r "$tp" ]; then
    turn_json="$( { jq -cR 'fromjson? | strings | {stop_feedback: .}' "$fb_file" 2>/dev/null
                    tail -n "$TAIL_LINES" "$tp" 2>/dev/null; } | jq -sc --argjson limit "$TAIL_LINES" '
        def is_prompt: .type=="user" and ((.message.content|type)=="string"
            or (([.message.content[]? | .type] | index("tool_result")) == null));
        def is_own_feedback($fb): (.message.content) as $c | .isMeta == true and ($c|type)=="string"
            and any($fb[]; "Stop hook feedback:\n" + . == $c);
        def secs: try (capture("^(?<sec>[^.Z]+)(?:\\.(?<frac>[0-9]+))?Z$")
            | [((.sec+"Z")|fromdateiso8601), ((.frac // "")|sub("0+$"; ""))]) catch empty;
        def prompt_of: (.message.content) as $c
            | if ($c|type)=="string" then $c
              else ([$c[]? | select(.type=="text") | .text] | join("\n")) end;
        [.[] | .stop_feedback? // empty] as $fb
        | [.[] | select(.stop_feedback? == null)]
        | ([to_entries[] | select(.value | is_prompt and (is_own_feedback($fb) | not)) | .key] | last) as $h
        | (if $h == null then . else .[$h+1:] end) as $turn
        | ([$turn[] | select(.type=="assistant") | .message.content? | .[]? | select(.type?=="text") | .text] | join("\n")) as $text
        | ([$turn[] | select(.type=="assistant") | .message.content? | .[]? | select(.type?=="text") | .text] | last // "") as $reply
        | if $h == null and (length < $limit or all(.[]; .type!="assistant" and .type!="user" and .type!="progress" and .type!="system"))
          then {text: $text, reply: $reply, prompt: ""}
          else
            [$turn[] | select(.type=="assistant") | (.message.content? // null)
             | if type=="array" then .[] | ((.type? | strings) // null) else null end] as $kinds
            | (if $h==null then [$turn[] | .timestamp | secs]
               else [.[$h].timestamp, ([$turn[] | select(.type=="assistant") | .timestamp // empty] | last)]
                    | map(secs // null) end) as $times
            | ($times[0]) as $t0 | ($times[-1]) as $t1
            | {tools:([$kinds[] | select(.=="tool_use")] | length), lower:($h==null or any($kinds[]; .==null)),
               secs:(if ($times|length)>=2 and $t0!=null and $t1 >= $t0
                     then $t1[0] - $t0[0] - (if $t1[1] < $t0[1] then 1 else 0 end) else null end),
               text:$text, reply:$reply, prompt:(if $h==null then "" else .[$h] | prompt_of end)}
          end' 2>/dev/null)"
    counts="$(printf '%s' "$turn_json" | jq -j '[.lower,.tools,.secs] | join("|")' 2>/dev/null)"
    last_text="$(printf '%s' "$turn_json" | jq -r '.text // ""' 2>/dev/null)"
    slice_reply="$(printf '%s' "$turn_json" | jq -r '.reply // ""' 2>/dev/null)"
    # Last prompt record's own text (2026-09-15, turn-origin correction below):
    # empty when the turn is longer than the tail ($h was null) -- the origin
    # override is skipped in that case, same as before this change.
    prompt_text="$(printf '%s' "$turn_json" | jq -r '.prompt // ""' 2>/dev/null)"
fi
# The Stop payload's own `last_assistant_message` is appended (2026-09-14): the
# hook can fire before the final reply record reaches the transcript, and a
# marker in that unflushed reply was nudged as missing. The transcript slice
# still covers a reply split across records; the payload covers the race.
lam="$(jqget '.last_assistant_message // empty')"
if [ -n "$lam" ]; then
    last_text="${last_text}
${lam}"
fi
# The VISIBLE reply (2026-12-15): the text the person sees last, the one test of
# whether a turn a person typed gets only its mail checks (below). It is the
# Stop payload's last_assistant_message whenever the payload carries it as a
# string (an empty one means the turn ended with nothing to read, even if an
# earlier record held text), else the last assistant text of the turn's slice.
# Only whitespace is no reply.
if printf '%s' "$input" | jq -e '.last_assistant_message | strings' >/dev/null 2>&1; then
    visible_reply="$lam"
else
    visible_reply="$slice_reply"
fi
reply_visible=""
if grep -q '[^[:space:]]' <<<"$visible_reply"; then reply_visible=1; fi

# (0) CLOSING MARKER: the LAST line in the turn opening with
# SITREP[-QUESTION|-WAITING]: (optionally bold-wrapped). State from that
# marker, summary from the rest of its line — or the next non-empty line when
# the marker stands alone.
marker_state=""; marker_summary=""
if [ -n "$last_text" ]; then
    marker_state="$(printf '%s\n' "$last_text" | awk '
        /^[[:space:]]*(#+[[:space:]]*)?(\*\*)?SITREP(-QUESTION|-WAITING)?(\*\*)?:/ {
            m=$0; sub(/^[[:space:]]*(#+[[:space:]]*)?(\*\*)?SITREP/, "", m); gsub(/\*\*/, "", m)
            if (m ~ /^-QUESTION:/) s = "blocked"; else if (m ~ /^-WAITING:/) s = "waiting"; else s = "done" }
        END { if (s != "") print s }')"
    if [ -n "$marker_state" ]; then
        marker_summary="$(printf '%s\n' "$last_text" | awk '
            /^[[:space:]]*(#+[[:space:]]*)?(\*\*)?SITREP(-QUESTION|-WAITING)?(\*\*)?:/ {
                sub(/^[[:space:]]*(#+[[:space:]]*)?(\*\*)?SITREP(-QUESTION|-WAITING)?(\*\*)?:[[:space:]]*/, "")
                sub(/[[:space:]]*(\*\*)?[[:space:]]*$/, "")
                s = $0; found = ($0 !~ /[^[:space:]]/); next }
            found && /[^[:space:]]/ { s = $0; found = 0 }
            END { print s }')"
    fi
fi
# (2) NEW MAIL — delivery to a BUSY session, at the turn boundary (2026-09-26). The inbox is a file this session can read, so nothing
# has to reach into it: a turn does not END while directed mail sits unread. The
# block's reason is fed back to the model, which polls, acts, then ends the
# turn — and polling is what advances the cursor, so this terminates by
# construction. The read runs on EVERY turn, BEFORE the closing marker and
# every nudge below (mail outranks a report or a reminder): a marker turn with
# unread mail blocks too, neither stamped from its marker nor floored, and the
# turn end that finally passes stamps from the turn's last marker. It is
# bounded by a tick file keyed like the heartbeat's, so a model that refuses to poll is
# nudged once, not in a loop; what the tick is keyed on is the messaging contract's rule
# (rust/backend/src/comm/CLAUDE.md, Reading), pinned by test-status-floor.sh.
#
# What counts as mail is messaging's one rule, the wake's (`sotd comm unread`):
# a JSON object whose `to` is a string equal to THIS handle
# (a BROADCAST, to == "", a line to another handle or one with no string `to`
# never fires this), `from` not this handle (self-echo), and the line sitting
# PAST the read cursor. The cursor is a LINE OFFSET (messaging owns the format,
# including the reading of a legacy ts cursor, which is NEVER written back from
# here). Timestamps could not do this job: they are second-resolution
# and every comparison was strictly-greater, so a frame filed in the same second
# as one already read would be announced to nobody while its sender was told it
# had landed. This hook never advances the cursor — only a real comm-poll.sh
# does, which is what keeps "read" an honest word. The count needs jq: with jq
# missing the once-per-episode tool block above is the hook's word on it and no
# count runs. A count that fails with jq present is never a silent 0: it is a
# fault like a lock fault (below), so the session is told to run comm-poll.sh.
# The hook still fails open (a fault blocks once, never loops), and must never
# be able to wedge a turn.
MAIL_INBOX="$HOME_DIR/inbox/$NAME.jsonl"
# Both counters start at 0 OUTSIDE the gate.
mail_total=0; mail_pending=0
# The count is `sotd comm unread`, so this hook sees exactly the offset
# comm-poll.sh does (the cursor's forms, the past-the-end clamp, the line hash)
# and takes the same shared read lock: a line a writer is still syncing is
# never counted and then cut back. Only newline-terminated lines are counted.
# A busy inbox does NOT block the turn: behind a frozen writer that would loop
# forever. The hook says so on stderr and checks again at the next turn end.
# Any other lock fault is not busy: the count comes from an unlocked read, so
# mail is never hidden behind the fault, and the warning ($lock_warn) prefixes
# every block this hook emits while it lasts (emit_block); with no block to
# carry it, the hook blocks once per fault through its own tick file, keyed by
# handle and session so a session relaunched under the handle is told too, and
# the next clean check removes it so a new fault blocks again.
# A missing library yields no mail (fail open).
lock_warn=""
fault_tick="$HOME_DIR/state/lock-fault-$(printf '%s' "$NAME.$mail_key" | tr -c 'A-Za-z0-9._-' '_').tick"
if [ -r "$MAIL_INBOX" ] && command -v jq >/dev/null 2>&1; then
    mail_out="$( ( . "$FE_LIB" >/dev/null 2>&1 || exit 0
        # `<total> <unread>` and the lock fault's warning line; `busy` (75); else `failed <its last stderr line>`.
        # (An if, not a case: bash 3.2 cannot parse a case pattern's `)` inside `$( )`.)
        mail_count="$(sot_comm unread "$NAME" 2>&1)"; mail_rc=$?
        if [ "$mail_rc" -eq 0 ]; then printf '%s\n' "$mail_count"
        elif [ "$mail_rc" -eq 75 ]; then echo busy
        else echo "failed ${mail_count##*$'\n'}"; fi ) 2>/dev/null || true )"
    case "$mail_out" in
        busy) echo "comm-status-idle: the inbox for @$NAME is being written; it will be checked again at the next turn end" >&2 ;;
        failed*)
            { IFS= read -r count_fail; IFS= read -r lock_warn; } <<< "$mail_out" || true
            lock_warn="${lock_warn:+$lock_warn }WARNING: the unread count for @$NAME failed (${count_fail#failed }) — run comm-poll.sh to read your mail" ;;
        *)  { read -r mail_total mail_pending; IFS= read -r lock_warn; } <<< "$mail_out" || true
            [ -n "$lock_warn" ] || [ -z "$mail_out" ] || rm -f "${fault_tick:?}"
            case "$mail_total" in ''|*[!0-9]*) mail_total=0 ;; esac
            case "$mail_pending" in ''|*[!0-9]*) mail_pending=0 ;; esac ;;
    esac
fi
if [ "$mail_pending" -gt 0 ]; then
    # Bounded by a tick file keyed by session; the mark is the messaging contract's tick rule (see the header).
    mail_tick="$HOME_DIR/state/mail-$(printf '%s' "$mail_key" | tr -c 'A-Za-z0-9._-' '_').tick"
    mail_mark="$mail_total:$mail_pending"
    if [ "$(cat "$mail_tick" 2>/dev/null || true)" != "$mail_mark" ]; then
        mkdir -p "$HOME_DIR/state" 2>/dev/null || true
        # FAIL OPEN when the tick cannot be recorded. With no tick there is
        # no bound, and a filesystem that refuses this write refuses
        # comm-poll.sh's cursor write too — so the block would return at
        # every turn end with no way for the session to clear it. A missed
        # announcement is acceptable; an inescapable block is not.
        if printf '%s' "$mail_mark" 2>/dev/null > "$mail_tick"; then
            [ -z "$lock_warn" ] || printf '%s' "$lock_warn" 2>/dev/null > "$fault_tick" || true
            emit_block "$(jq -nc --arg n "$NAME" '{
              decision: "block",
              reason: ("New mail for @" + $n + ": run comm-poll.sh, act on it, then end the turn.")
            }')"
            exit 0
        fi
    fi
fi
# A lock fault with no mail block to carry it: ONE block per fault, failing
# open like the mail tick when the tick cannot be recorded. Never inside a
# stop-hook continuation: the fault waits for the next turn end, as a nudge
# does (the loop guard below).
if [ -n "$lock_warn" ] && [ "$(jqget '.stop_hook_active // false')" != "true" ] \
    && [ "$(cat "$fault_tick" 2>/dev/null || true)" != "$lock_warn" ]; then
    mkdir -p "$HOME_DIR/state" 2>/dev/null || true
    if printf '%s' "$lock_warn" 2>/dev/null > "$fault_tick"; then
        print_block "$(jq -nc --arg w "$lock_warn" '{decision: "block", reason: $w}')"
        exit 0
    fi
fi

# sot_registry_read as above (0 a row, 1 no row, 2 unreadable); only a row
# prints anything, so no row and unreadable are both "|".
row_facts="$( ( . "$FE_LIB" >/dev/null 2>&1 || exit 2; sot_registry_read "$NAME" ) | jq -r '(.floor // "") + "|" + (if .question != null then "blocked" elif .done == true then "done" else "" end)' 2>/dev/null)"
row_facts="${row_facts%$'\r'}" # native jq
[ -n "$row_facts" ] || row_facts="|"
origin="${row_facts%%|*}"; parked="${row_facts#*|}"
stored_origin="$origin"

# TURN ORIGIN CORRECTION (2026-09-15): UserPromptSubmit does not fire for
# every harness-injected wake -- a subagent/peer report or idle notice
# arriving AS a prompt, a cross-session message, this hook's own send-back --
# so $origin above can still be a stale "user" left by the last HUMAN prompt.
# Classify the transcript's own last-prompt-record text the same way
# comm-status-working.sh classifies hook stdin (that script is this check's
# twin -- keep both pattern lists in sync by hand; no shared library, both
# hooks stay standalone by design). $prompt_text is "" when the turn is
# longer than the tail ($h was null above), so this never fires there --
# $origin is left exactly as read, same as before this change. This hook's
# own recorded feedback never lands here (the slice pass skips it), so the
# "Stop hook feedback:" arm now covers only feedback it did not record.
#
# The registry is corrected right here (2026-12-15), before any exit below:
# the plain turn-end `stop` re-reads `floor` fresh, not this script's $origin,
# and a machine prompt now leaves a `user` floor (rows' work-state,
# `Event::Prompt`), so a Stop that read a stale `user` floor would set `done`
# for a turn no person started. A mail block, a marker turn and a stop-hook
# continuation each end the turn before the parked-row check further down,
# where this write used to be the only one. The write is the `MachineTurn`
# event (COMM_STATUS_MACHINE_TURN=1 with a machine `prompt`): it sets `floor`
# and clears nothing else. Not written here: a "Stop hook feedback:" record
# this hook did not record. Such feedback says nothing about who started the
# turn (the person's prompt came before it), so $feedback_only keeps that
# reading to this run's decision and leaves the write to the parked-row
# check below, as before. A Codex Stop is never corrected: its prompt record
# is not read ($prompt_text is "").
feedback_only=""; corrected=""
case "$prompt_text" in
    "[SYSTEM NOTIFICATION"*|*"<task-notification>"*|"[relay] from"*|"[sot-comm] "*|\[*:*\]\ *)
        origin=machine ;;
    "Another Claude session sent a message"*|*"<teammate-message"*|*"<agent-message"*|*"<cross-session-message"*)
        origin=machine ;;
    "Stop hook feedback:"*)
        origin=machine; feedback_only=1 ;;
    # The launcher's bootstrap, typed by no person, answers nothing.
    "/sot-session-start"*|*"<command-name>/sot-session-start</command-name>"*)
        origin=machine ;;
esac
if [ "$origin" = machine ] && [ "$stored_origin" != machine ] && [ -z "$feedback_only" ] && [ -x "$STATUS" ]; then
    corrected=1
    COMM_STATUS_ORIGIN=machine COMM_STATUS_MACHINE_TURN=1 "$STATUS" prompt >/dev/null 2>&1 || true
fi

# A TYPED TURN WITH A VISIBLE REPLY IS NEVER SENT BACK BUT FOR MAIL (2026-12-15).
# A survey of one session's morning found this check had sent it back four times
# in 39 minutes of a discussion, each time toward a closing report or a decision
# card where a plain reply was what the conversation needed. The mail gate and
# the lock fault's once-block above are about delivering mail and stay as they
# are; every other send-back is skipped when a person started the turn and its
# last reply has text: the long-turn nudge, the parked-row nudge, the auditor's
# findings, the `?` reminder and, on a marker turn, the shape, decision-page and
# wait nudges and the artifact audit. A marker still stamps its line as written
# (the continuation's stamp, COMM_STATUS_PAGE_NUDGED), so no closing line goes
# unstamped. A machine-started turn, and a typed one that ended with no visible
# reply, keep every nudge.
quiet=""
[ "$origin" != user ] || [ -z "$reply_visible" ] || quiet=1

question_form='SITREP-QUESTION: <question> Irreversible: <what happens>. Options: (a) ...; (b) .... Recommend (a). Page: <absolute path>'
if [ "$marker_state" = blocked ] && [ -z "$quiet" ] && printf '%s' "$input" | jq -e '.stop_hook_active != true' >/dev/null 2>&1; then
    # Rows' question grammar: remove the first Page value, split at the first
    # Options:, and count letter marks before the first valid recommendation.
    # Only a successful check can refuse; a continuation always stamps below.
    question_shape="$(printf '%s\n' "$marker_summary" | awk '
        {
            text = $0
            if (match(text, /Page:[[:space:]]+[^[:space:]]+/))
                text = substr(text, 1, RSTART - 1) substr(text, RSTART + RLENGTH)
            at = index(text, "Options:")
            if (!at) { print "incomplete"; next }
            options = substr(text, at + 8); search = options; offset = 0; recommend = 0
            while ((at = index(search, "Recommend")) != 0) {
                rest = substr(search, at + 9)
                sub(/^ed/, "", rest)
                sub(/^[[:space:]]*/, "", rest); sub(/^:/, "", rest)
                sub(/^[[:space:]]*/, "", rest); sub(/^\(/, "", rest)
                if (rest ~ /^[A-Za-z]/) {
                    options = substr(options, 1, offset + at - 1); recommend = 1; break
                }
                offset += at + 8; search = substr(search, at + 9)
            }
            if (!recommend || gsub(/\([A-Za-z]\)/, "", options) < 2) print "incomplete"
        }' 2>/dev/null)" || question_shape=""
    if [ "$question_shape" = incomplete ]; then
        if question_block="$(jq -nc --arg f "$question_form" '{
          decision: "block",
          reason: ("Your SITREP-QUESTION line needs, on that line itself, Options: with at least two (letter) choices and Recommend with a letter: " + $f + ". Not stamped yet; write the line again.")
        }' 2>/dev/null)" && [ -n "$question_block" ]; then
            emit_block "$question_block"
            exit 0
        fi
    fi
fi

if [ -n "$marker_state" ]; then
    # Explicit: the marker IS the model's report. `waiting` sets the fact;
    # every other marker clears it (comm-status.sh's declaration reduction).
    # Only rc 2 (a refused stamp: blocked or waiting with no text) ends the hook
    # here, with no `stop`: the running floor stays and no empty question is
    # written. Any other failure falls through to the audit and the floor.
    # A question that owes a decision page (an Irreversible one, or one past two
    # sentences: rows' question::page_owed) is refused by the stamp. On a turn's
    # first stop that refusal becomes one nudge to make the page; a stop-hook
    # continuation stamps the question as written (COMM_STATUS_PAGE_NUDGED), so
    # no question is left unstamped. A wait whose line addresses the person
    # (rows' question::addresses_person) is refused the same way and nudged
    # once: a wait names a job or a session, and a decision that parks work is a question line (never a wait).
    if [ -x "$STATUS" ]; then
        stamp_rc=0
        if { [ "$marker_state" = blocked ] || [ "$marker_state" = waiting ]; } && [ -n "$marker_summary" ] \
            && [ -z "$quiet" ] && [ "$(jqget '.stop_hook_active // false')" != "true" ]; then
            stamp_err="$("$STATUS" "$marker_state" "$marker_summary" 2>&1 >/dev/null)" || stamp_rc=$?
            case "$stamp_rc:$stamp_err" in
                2:*"blocked refused:"*)
                    # A page is owed for one reason only (rows' question::page_owed: an Irreversible: or Pane only: clause).
                    if page_block="$(jq -nc '{
                      decision: "block",
                      reason: "Your question is Irreversible, so it owes a decision page: make it with /decision-page, then close again with the line and its Page:. Not stamped yet."
                    }' 2>/dev/null)" && [ -n "$page_block" ]; then
                        emit_block "$page_block"
                        exit 0
                    fi
                    stamp_rc=0; COMM_STATUS_PAGE_NUDGED=1 "$STATUS" "$marker_state" "$marker_summary" >/dev/null 2>&1 || stamp_rc=$? ;;
                2:*"waiting refused:"*)
                    # Only the phrase that addressed the person is relayed, from the refusal's `addresses its person
                    # ("<word>")`; the hook's own words never say to stamp blocked. Each way out ends in a marker, since a
                    # continuation with no marker stamps the refused line as written (the base's behavior).
                    wait_word="${stamp_err#*addresses its person (\"}"; wait_word="${wait_word%%\"*}"
                    if wait_block="$(jq -nc --arg w "$wait_word" '{
                      decision: "block",
                      reason: ("Your SITREP-WAITING line waits on your person (\"" + $w + "\"). Close again: SITREP-WAITING: for a job or a session, SITREP-QUESTION: for a decision that parks work, SITREP: for anything else.")
                    }' 2>/dev/null)" && [ -n "$wait_block" ]; then
                        emit_block "$wait_block"
                        exit 0
                    fi
                    stamp_rc=0; COMM_STATUS_PAGE_NUDGED=1 "$STATUS" "$marker_state" "$marker_summary" >/dev/null 2>&1 || stamp_rc=$? ;;
            esac
        else
            COMM_STATUS_PAGE_NUDGED=1 "$STATUS" "$marker_state" "$marker_summary" >/dev/null 2>&1 || stamp_rc=$?
        fi
        [ "$stamp_rc" -ne 2 ] || exit 0
    fi

    # ARTIFACT AUDIT EXCEPTION (2026-09-14): the row is already stamped from
    # the marker above -- this only catches a result the closing block named
    # (or produced) but never badged into the nav pane. Loop guard first: a
    # stop-hook continuation never gets a second nudge, and a typed turn with
    # a visible reply is never sent back for it.
    [ -z "$quiet" ] || { turn_floor; exit 0; }
    [ "$(jqget '.stop_hook_active // false')" = "true" ] && { turn_floor; exit 0; }
    AUDITOR="$SELF_DIR/comm-turn-auditor.sh"
    if [ -x "$AUDITOR" ] && [ -n "$tp" ]; then
        # As at the base, a marker turn runs the artifact tier alone: it sets SOT_AUDITOR_CHECKS itself, over a caller's.
        findings="$(SOT_AUDITOR_SKIP= SOT_AUDITOR_CHECKS=artifact audit 2>/dev/null)"; arc=$?
        if [ "$arc" -eq 0 ] && [ -n "$findings" ]; then
            # findings is free text: it reaches jq on stdin, never argv (comm-lib-base.sh, free text and jq; this
            # hook sources no library, so the form is written out here).
            emit_block "$(printf '%s' "$findings" | jq -Rsc '{
              decision: "block",
              reason: ("Turn-end check: " + . + ". Your closing line already stamped the row, so write no second closing block. If it is right, do what it says; if not, end with an empty reply.")
            }')"
            exit 0
        fi
    fi
    turn_floor
    exit 0
fi

# A typed turn with a visible reply is sent back for nothing but mail (above).
[ -z "$quiet" ] || { turn_floor; exit 0; }

# Loop guard: if we are ALREADY in a stop-hook continuation, never re-nudge —
# floor + let the turn end (one nudge per turn, no infinite continue-loop).
[ "$(jqget '.stop_hook_active // false')" = "true" ] && { turn_floor; exit 0; }

# A parked end state without its report. The row shows `blocked` at Stop time
# when the MODEL stamped it this turn or when a question from an earlier turn
# still stands (a typed prompt leaves it), and `done` only when the model
# stamped it; on a HUMAN turn that owes the matching closing block. One nudge, then the continuation's
# marker stamps the row above. A machine wake (relay, Monitor, notification)
# never nudges: floor and end. A `waiting` fact is NEVER nudged here — it is
# not this turn's word, and a wait carried over from an earlier turn would
# otherwise nudge every short exchange on the row (ADR 0044 amendment, a
# deleted arm); a turn that IS newly waiting still declares SITREP-WAITING:
# and the marker path above sets it. $origin and $parked are read above.
#
# The one reading the correction at the origin decision leaves: a "Stop hook
# feedback:" prompt record this hook did not record, on a first Stop with no
# marker, is corrected here as it was before that earlier write existed (the
# write sets `floor` and clears nothing else). A marker turn and a
# continuation end before this.
if [ "$origin" = machine ] && [ "$stored_origin" != machine ] && [ -z "$corrected" ] && [ -x "$STATUS" ]; then
    COMM_STATUS_ORIGIN=machine COMM_STATUS_MACHINE_TURN=1 "$STATUS" prompt >/dev/null 2>&1 || true
fi
case "$parked" in
    blocked|done)
        if [ "$origin" = user ]; then
            case "$parked" in
                blocked) owed="$question_form, then the context to answer it cold below it" ;;
                *)       owed='SITREP: <one-line headline>, then the sitrep in plain words' ;;
            esac
            emit_block "$(jq -nc --arg s "$parked" --arg o "$owed" '{
              decision: "block",
              reason: ("Your row is " + $s + " but your reply has no closing line. Close with a block that opens with: " + $o + ".")
            }')"
            exit 0
        fi
        turn_floor; exit 0 ;;
esac

# An EFFORT that ends green with no marker (2026-09-10): the common shape of a
# session that never stamps. One SOFT nudge — the model decides whether the
# turn closed an effort (owes the sitrep block) or was a step in a live
# back-and-forth (owes nothing). Short turns never trip this, whatever they
# did; the thresholds are the effort/exchange line, not a work detector.
if [ "$origin" = user ] && [ -n "$turn_id" ] && [ -f "$tp" ] && [ -r "$tp" ]; then
    # Rollout calls have no turn id. If the start fell out of a full tail,
    # use that tail only while its turn IDs agree with the Stop payload.
    counts="$(tail -n "$TAIL_LINES" "$tp" | jq -sj --arg id "$turn_id" --argjson limit "$TAIL_LINES" '
        def event($kind): .type=="event_msg" and .payload.type==$kind;
        def seconds: capture("^(?<sec>[^.Z]+)(?<frac>\\.[0-9]+)?Z$")
            | ((.sec+"Z")|fromdateiso8601) + (("0"+(.frac // ""))|tonumber);
        ([to_entries[] | select(.value | event("task_started")) | .key] | last) as $start
        | if $start==null then select(length==$limit and any(.[]; .type=="response_item" or .type=="event_msg" or .type=="turn_context")
                                    and all(.[] | .payload.turn_id? // empty; .==$id))
          else select(.[$start].payload.turn_id==$id) | .[$start:] end
        | (if $start==null then [.[] | .timestamp | try seconds catch empty]
           else [first.timestamp,last.timestamp] | map(try (seconds // null) catch null) end) as $times
        | ((select(($times|length)>=2) | ($times[-1]|numbers) - ($times[0]|numbers) | floor | select(. >= 0)) // null) as $secs
        | [.[] | select(.type=="response_item") | ((.payload.type? | strings) // null)] as $kinds
        | [($start==null or any($kinds[]; .==null)), ([$kinds[] | strings | select(endswith("_call"))] | length), $secs]
        | join("|")' 2>/dev/null)" || counts=""
fi
IFS='|' read -r lower turn_tools turn_secs <<< "$counts"
if [ "$origin" = user ] &&
    { { [ -n "$turn_tools" ] && [ "$turn_tools" -ge "$EFFORT_TOOLS" ]; } ||
      { [ -n "$turn_secs" ] && [ "$turn_secs" -ge "$EFFORT_SECS" ]; }; }; then
    prefix=""; measure=""
    [ "$lower" != true ] || prefix="at least "
    [ -z "$turn_tools" ] || measure="$prefix$turn_tools tool calls"
    [ -z "$turn_secs" ] || measure="${measure:+$measure over }$prefix$((turn_secs / 60)) min"
    emit_block "$(jq -nc --arg measure "$measure" --arg f "$question_form" '{
      decision: "block",
      reason: ("Long turn (" + $measure + "), no closing line. Closed an effort: end with SITREP:. Parked on a decision: " + $f + ". A step in a conversation: end with an empty reply.")
    }')"
    exit 0
fi

# TIERED TURN AUDITOR (v1, 2026-07-02): deterministic pre-filters + a
# conservative Haiku judge (comm-turn-auditor.sh) check the turn for misses —
# a decision parked with no card, user-facing artifact never surfaced
# to the FE (show-result), background task armed w/o waiting. Contract:
#   rc 0 + output → confirmed findings, nudge with them;
#   rc 0 + empty  → audited CLEAN (Haiku judged rhetorical-vs-real etc.) —
#                   skip the legacy grep nudge, plain floor;
#   rc 3          → auditor off/unavailable → legacy '?' grep nudge below.
# A turn a person started in the pane never reaches here over the effort line (the
# effort nudge above ends it), so `origin` user means a short one: its question
# check and the ? reminder are skipped, since a question that clarifies what was typed or offers a next step that is none
# of those kinds is the reply (2026-12-03). The auditor's other checks still run on it, and a caller's own
# SOT_AUDITOR_CHECKS passes through: the turn only sets SOT_AUDITOR_SKIP=question over what the caller selected.
AUDITOR="$SELF_DIR/comm-turn-auditor.sh"
audit_skip=""   # SOT_AUDITOR_SKIP is this hook's own: set or cleared on every call, never a caller's
[ "$origin" != user ] || audit_skip="question"
if [ -x "$AUDITOR" ] && [ -n "$tp" ]; then
    findings="$(SOT_AUDITOR_SKIP="$audit_skip" audit 2>/dev/null)"; arc=$?
    if [ "$arc" -eq 0 ]; then
        if [ -n "$findings" ]; then
            # findings is free text from an LLM judge: it reaches jq on stdin, never argv (comm-lib-base.sh, free text and jq).
            emit_block "$(printf '%s' "$findings" | jq -Rsc '{
                  decision: "block",
                  reason: ("Turn-end check: " + . + ". If it is right, do what it says; if not, end with an empty reply.")
                }')"
            exit 0
        fi
        turn_floor; exit 0
    fi
fi

# LEGACY FALLBACK (auditor disabled/unavailable): grep the last reply for `?`. A turn a person started is never reminded.
# A here-string, not a pipe: grep -q ends at the match, and printf on a full pipe fails under pipefail.
if [ "$origin" != user ] && grep -q '?' <<<"$last_text"; then
    # REMINDER — block the stop once, saying only what makes a card. The model gates.
    emit_block "$(jq -nc '{
      decision: "block",
      reason: "Your reply has a question mark. A decision that parks work needs a closing block that opens with a SITREP-QUESTION: line; otherwise end with an empty reply."
    }')"
    exit 0
fi

# No question → plain idle floor.
turn_floor
exit 0
