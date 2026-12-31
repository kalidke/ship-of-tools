#!/usr/bin/env bash
# comm-turn-auditor.sh — tiered turn-end auditor (v1, 2026-07-02): a haiku agent parses
# the last output of each session on a hook and checks status, and sends a message back
# if something is missing.
#
# Called by the Stop hook (comm-status-idle.sh) for JOINED comm agents only.
#
#   Tier 1 (deterministic, free): scan the transcript tail for CANDIDATE misses:
#     question    the turn ends on a '?' (a decision parked with no card? A
#                 question that only clarifies is no card: 2026-12-03. The caller
#                 leaves this check out of a short turn a person started.)
#     artifact    an image/doc artifact was produced but never surfaced to the
#                 FE (no show-result / sot-fe preview call) — the user's most
#                 repeated feedback to sessions
#     background  a background task / subagent / watcher was armed but the
#                 registry row isn't waiting/blocked (purple miss)
#   Tier 2 (Haiku, ONLY when tier 1 trips): one headless `claude -p` call
#   judges the candidates against the actual turn content. CONSERVATIVE BY
#   DESIGN — the prompt says drop-when-unsure: a false nudge wakes a big-model
#   turn that costs ~100x this call. Most turns never reach tier 2.
#
# Contract with the caller (comm-status-idle.sh):
#   exit 0, stdout non-empty  → confirmed findings (one line, pre-formatted);
#                               caller wraps them in the Stop decision:block.
#   exit 0, stdout empty      → audited CLEAN — caller skips the legacy grep
#                               nudge (Haiku already judged rhetorical-vs-real).
#   exit 3                    → auditor unavailable/disabled/rate-limited —
#                               caller falls back to the legacy '?' grep nudge.
#   Any internal failure      → exit 3 (fail open to the legacy path). The
#                               auditor must NEVER wedge or delay a turn beyond
#                               its own timeout.
#
# Kill switch: SOT_TURN_AUDITOR=0 (env) or ~/.sot-comm/auditor.off (file).
# Model override: SOT_AUDITOR_MODEL (default claude-haiku-4-5-20251001).
# Rate limit: identical finding-candidates within 30 min are not re-judged.
# Scoped call: SOT_AUDITOR_CHECKS=<comma list> (e.g. `artifact`) restricts
# tier 1 to those candidate kinds only -- `artifact` also enables
# `blind-badge`, since both are about a result being SHOWN -- and the tier 2
# prompt lists only the enabled checks' descriptions. Unset (default) runs
# every check, exactly as before (2026-09-14, the marker-turn artifact audit
# in comm-status-idle.sh calls this scoped). SOT_AUDITOR_SKIP=<comma list> takes
# kinds out of that selection (2026-12-03); the judge is sent the enabled kinds
# only, and a finding of any other kind it returns is dropped.
#
# Source of truth: comm/work_state/comm-turn-auditor.sh in Ship of Tools,
# deployed to ~/.sot-comm/bin by ShipTools.update_comm(). Edit it there.
set -uo pipefail

NAME="${1:-}"; TP="${2:-}"
COMM_HOME="${SOT_COMM_HOME:-$HOME/.sot-comm}"
REGISTRY="$COMM_HOME/registry.json"
# The state folder and the signature file are the comm folder's, so private (ADR 0049, User isolation): 077 from
# here, and the caller's mask back only in the subshell that starts the headless claude.
_caller_umask="$(umask)"
umask 077
STATE_DIR="$COMM_HOME/state"; mkdir -p "$STATE_DIR" 2>/dev/null || true
MODEL="${SOT_AUDITOR_MODEL:-claude-haiku-4-5-20251001}"
CHECKS="${SOT_AUDITOR_CHECKS:-}"
SKIP="${SOT_AUDITOR_SKIP:-}"
# $1: a candidate kind. Empty CHECKS (default) enables every kind, as before.
# A set CHECKS is a comma list; "artifact" also enables "blind-badge". SKIP, also
# a comma list, takes kinds out of whatever CHECKS selected (the Stop hook skips
# `question` on a short turn a person started, 2026-12-03).
checks_enabled() {
    case ",$SKIP," in *",$1,"*) return 1 ;; esac
    [ -z "$CHECKS" ] && return 0
    case ",$CHECKS," in *",$1,"*) return 0 ;; esac
    [ "$1" = blind-badge ] && case ",$CHECKS," in *",artifact,"*) return 0 ;; esac
    return 1
}

[ -n "$NAME" ] && [ -n "$TP" ] && [ -r "$TP" ] || exit 3
[ "${SOT_TURN_AUDITOR:-1}" = 0 ] && exit 3
[ -e "$COMM_HOME/auditor.off" ] && exit 3
CLAUDE_BIN="$(command -v claude || echo "$HOME/.local/bin/claude")"
[ -x "$CLAUDE_BIN" ] || exit 3

# ---- extract the turn tail ---------------------------------------------------
tail_lines="$(tail -n 500 "$TP" 2>/dev/null)" || exit 3

last_text="$(printf '%s\n' "$tail_lines" \
    | jq -r 'select(.type=="assistant") | .message.content[]? | select(.type=="text") | .text' 2>/dev/null \
    | tail -c 2500)"
[ -n "$last_text" ] || exit 3

# Recent tool calls: name + a short arg excerpt (file_path/command/skill),
# + explicit background/monitor markers. This is what grounds the judge.
tools="$(printf '%s\n' "$tail_lines" \
    | jq -r 'select(.type=="assistant") | .message.content[]? | select(.type=="tool_use")
             | .name + "  " + (([.input.file_path, .input.command, .input.skill,
                                 (if .input.run_in_background == true then "RUN_IN_BACKGROUND" else empty end)]
                                | map(select(. != null)) | join(" | ")) | tostring | .[0:200])' 2>/dev/null \
    | tail -n 40)"

# The row's facts, not its `state`: a `dialog` fact reads blocked too, and clears within a tick of the dialog closing.
# comm-lib.sh's sot_registry_read, sourced in a subshell: 0 my row, 1 no row
# (read here as null, "? waiting=-"), 2 unreadable (a lib that cannot be
# sourced is 2 too), which prints nothing.
row_state="$( ( . "$(dirname "${BASH_SOURCE[0]}")/comm-lib.sh" >/dev/null 2>&1 || exit 2; sot_registry_read "$NAME" || { [ $? -eq 1 ] && echo null; } ) | jq -r '(if .question != null then "blocked" elif .waiting != null then "waiting" elif .dialog != null then "dialog" else (.state // "?") end) + " waiting=" + (.waiting // "-")' 2>/dev/null)"
[ -n "$row_state" ] || row_state="unreadable"

# ---- tier 1: candidate filters ----------------------------------------------
# .md is common in tool args that are plain reads (CLAUDE.md, README.md,
# SKILL.md) — the artifact match below is restricted to tool calls that
# WRITE or RUN, so an .md read alone never trips it (2026-09-14).
ARTIFACT_RE='\.(png|svg|jpe?g|gif|pdf|mp4|html|md)\b'
# The paths that can be an unsurfaced result. An .html page is a result a person reads elsewhere (a decision page, a
# project-log page), which may be shown but need not be, and a session's handoff is its own recovery file: neither is a result to badge.
RESULT_RE='[^][:space:]"`()<>|'"'"'[]*\.(png|svg|jpe?g|gif|pdf|mp4|md)'
SHOWN_RE='show-result|sot-fe preview|sot-nav'
candidates=()
results=""

case "$last_text" in *\?*) checks_enabled question && candidates+=("question") ;; esac

if checks_enabled artifact; then
    # A candidate only when the artifact path was WRITTEN (Write/Edit/
    # NotebookEdit), produced via a Bash command, or named in the final
    # text -- a Read of an ARTIFACT_RE path (e.g. CLAUDE.md) does not count
    # (2026-09-14: reads alone must not fire this, now that .md is in scope).
    # A .md file is the exception: it counts only when the final text names
    # it, since a queue or a brief the session wrote for its own work is not a
    # result (2026-11-04: a working queue was badged into the window twice).
    artifact_tools="$(printf '%s' "$tools" | grep -E '^(Write|Edit|NotebookEdit|Bash)  ')"
    results="$({ grep -oE "$RESULT_RE" <<<"$last_text"; grep -oE "$RESULT_RE" <<<"$artifact_tools" | grep -vE '\.md$'; } | grep -vE '(^|/)handoff-[^/]*\.md$' | sort -u)"
    if [ -n "$results" ]; then
        grep -qE "$SHOWN_RE" <<<"$tools" || candidates+=("artifact")
    fi
fi

# Stale waiting: the row carries a `waiting` fact, but this turn CONSUMED a
# background completion (a task-notification in the tail) without re-arming
# anything — the wait likely ended and the fact now paints a false purple
# with a dead summary between turns (a peer session, 2026-07-04).
case "$row_state" in
  *waiting=[!-]*)
    if checks_enabled stale-waiting \
        && grep -qiE "task-notification|completed|finished" <<<"$tools"$'\n'"$last_text" \
        && ! grep -qE 'RUN_IN_BACKGROUND|^Monitor ' <<<"$tools"; then
        candidates+=("stale-waiting")
    fi ;;
esac

# Blind badge: an image WAS surfaced this turn, but no Read/view of an image
# appears in the turn context — the session badged what a filename suggested,
# not what it saw (2026-07-03 incident: three near-black renders in a row).
if checks_enabled blind-badge && grep -E "$SHOWN_RE" <<<"$tools" | grep -iE "$ARTIFACT_RE" >/dev/null; then
    grep -E "^Read " <<<"$tools" | grep -iE "$ARTIFACT_RE" >/dev/null \
        || candidates+=("blind-badge")
fi

if checks_enabled background && grep -qE 'RUN_IN_BACKGROUND|^Monitor |^Agent |^Task ' <<<"$tools"; then
    case "$row_state" in waiting*|blocked*|*waiting=[!-]*) ;; *) candidates+=("background") ;; esac
fi

# Clean at tier 1 → audited clean (empty stdout): cheaper AND stricter than the
# legacy grep (a '?' is a candidate here, not an automatic nudge).
[ ${#candidates[@]} -eq 0 ] && exit 0

# ---- rate limit: don't re-judge the same situation within 30 min -------------
sig="$(printf '%s|%s' "${candidates[*]}" "$last_text" | cksum | awk '{print $1}')"
sigfile="$STATE_DIR/auditor-$NAME"
if [ -f "$sigfile" ]; then
    read -r old_sig old_ts < "$sigfile" || true
    now=$(date +%s)
    if [ "${old_sig:-}" = "$sig" ] && [ $(( now - ${old_ts:-0} )) -lt 1800 ]; then
        exit 0   # same situation, recently judged/nudged — stay quiet
    fi
fi
printf '%s %s\n' "$sig" "$(date +%s)" > "$sigfile" 2>/dev/null || true

# ---- tier 2: one conservative Haiku judgment ---------------------------------
# Each check's full description, looked up by kind; only the ENABLED kinds'
# text reaches the prompt below (SOT_AUDITOR_CHECKS scoping, 2026-09-14), so a
# scoped call (e.g. the marker-turn artifact audit) doesn't hand the judge
# checks it was never asked to run.
describe_check() {
    case "$1" in
    question) cat <<'Q'
- question: the final text parks work on a DECISION only the USER can make (a
  merge, a tag, a release, money, public text, a choice only their preference
  settles) AND the work-state below is not already blocked. A question that
  clarifies what the user meant, or offers a next step that is none of those kinds, a
  next step the session could take or leave without them, a rhetorical one, one already answered and "let me know
  if..." are NOT findings.
  Finding message: tell the session to end the turn with a closing block that opens with the
  SITREP-QUESTION line (the decision, Options: with at least two letter
  choices, and Recommend), the context to answer it cold below that line.
Q
        ;;
    artifact) cat <<'A'
- artifact: the turn produced a clearly NEW user-facing result (fresh plot,
  figure, screenshot, render, PDF, report, design brief, or plan written to a
  file for the user) and it was NOT surfaced in the user's nav/preview pane (no
  show-result / sot-fe preview call). The rule: a new
  result MUST be shown in the nav pane — naming the path in text is not showing
  it. A design brief, report or plan written to a file for the user IS a
  result; CLAUDE.md/README/skill files edited as part of the work are not.
  Intermediate/temp/test files do not count; when clearly a new result, DO
  intervene. Only a path under "Candidate results" below can be a finding: an
  .html page is read elsewhere (a decision page, a project-log page), and a
  session's handoff is its own recovery file. A markdown file the session
  keeps for its own work (a queue, a brief written for an agent, notes) is not
  a result. Finding message: tell the session to badge <path> into the nav pane
  via the show-result skill NOW.
A
        ;;
    background) cat <<'B'
- background: the turn armed a background task/watcher/subagent that is still
  running at turn end, and the work-state below is not waiting/blocked. A task
  whose completion notification already appears in the turn does NOT count.
  Finding message: tell the session to run comm-status.sh waiting "<one clear
  sentence: WHAT is being monitored and what completion looks like>" and to
  state that same sentence to the user in its continuation.
B
        ;;
    stale-waiting) cat <<'S'
- stale-waiting: the registry row carries a wait, but this turn consumed the
  completion of the awaited work (task-notification handled) and armed
  nothing new — the fact is now stale and paints a false purple with a dead
  summary between turns. Finding message: tell the session to run
  comm-status.sh working "<current activity>" (or idle/done) to CLEAR the
  finished wait — or, if it genuinely still waits on something else, to
  re-state it: comm-status.sh waiting "<the actual current wait>".
S
        ;;
    blind-badge) cat <<'BB'
- blind-badge: an image WAS surfaced this turn (show-result / sot-fe preview)
  but no Read/view of an image appears in the turn context — the session
  badged what a filename suggested, not what it saw. NEVER suggest un-showing
  or delaying a badge (showing is unconditional). Finding message: tell the
  session to Read-view the surfaced file NOW and tell the user what they are
  looking at (a one-line critical read of the figure); if a different export
  is the legible one, badge that too and say which is which.
BB
        ;;
    esac
}
check_descriptions=""; enabled_kinds=""
for k in question artifact background stale-waiting blind-badge; do
    if checks_enabled "$k"; then
        check_descriptions="$check_descriptions$(describe_check "$k")"$'\n'
        enabled_kinds="${enabled_kinds:+$enabled_kinds|}$k"
    fi
done

result_lines=""
[ -n "$results" ] && result_lines="Candidate results:"$'\n'"$results"$'\n'
prompt="$(cat <<EOF
You audit the END of a coding-assistant session turn for housekeeping misses.
Be CONSERVATIVE: report a finding ONLY when clearly confident; when unsure, drop
it — a false alarm is much worse than a miss. Output ONLY JSON, no fences:
{"findings":[{"kind":"$enabled_kinds","message":"<one short imperative sentence>"}]}
Empty findings array when clean.

Checks (only these; candidates pre-flagged by cheap filters — judge each):
$(printf -- '- %s\n' "${candidates[@]}")
$check_descriptions
Work-state registry row: $row_state
$result_lines

Recent tool calls (name + arg excerpt):
$tools

Final assistant text:
$last_text
EOF
)"

# The headless claude inherits the account's hooks and this session's comm identity: without SOT_COMM_HOOKS=off its
# prompt hook and Stop hook restamp the parent's row (working, then done) over the marker just written. (No comment
# inside the command substitution: bash 3.2 reads its apostrophes as quotes.)
resp="$(printf '%s' "$prompt" \
    | ( . "$(dirname "${BASH_SOURCE[0]}")/comm-lib.sh" >/dev/null 2>&1 || exit 3   # sot_bounded; sets umask 077
        umask "$_caller_umask"
        unset CLAUDECODE AI_AGENT CLAUDE_CODE_ENTRYPOINT 2>/dev/null || true
        for v in $(env | grep -oE '^CLAUDE_CODE_[A-Z_]*' 2>/dev/null); do unset "$v" 2>/dev/null || true; done
        export SOT_COMM_HOOKS=off
        sot_bounded 45 "$CLAUDE_BIN" -p --model "$MODEL" --max-turns 1 ) 2>/dev/null)" || exit 3

# Strip optional markdown fences, parse findings; any parse failure → fail open.
json="$(printf '%s' "$resp" | sed -e 's/^```json//' -e 's/^```//' -e 's/```$//' | tr -d '\r')"
# Only a kind whose check was enabled is forwarded: a judge that returns another (a question finding on a turn whose
# question check is off) is dropped, and so is one whose kind or message is not a string, with its siblings kept.
findings="$(printf '%s' "$json" | jq -r --arg kinds "$enabled_kinds" '.findings[]? | select(type == "object" and (.kind | type) == "string" and (.message | type) == "string") | select(.kind as $k | ($kinds | split("|") | index($k)) != null) | "[" + .kind + "] " + .message' 2>/dev/null)" || exit 3

[ -z "$findings" ] && exit 0
printf '%s' "$findings" | tr '\n' ' ; '
exit 0
