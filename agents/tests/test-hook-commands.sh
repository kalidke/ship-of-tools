#!/usr/bin/env bash
# test-hook-commands.sh — the layer's hook commands run in a shell. The argv and the JSON are proved in Rust
# (`argv::tests::the_layer_rides_the_recipe_and_a_plain_claude_has_none`); this proves what those tests cannot: each hook
# command `sotd agent-exec claude` hands claude, run by the shell claude runs it with, starts its script, with a comm
# folder whose name holds a space and a quote. A stand-in `claude` records its arguments; the scripts are stand-ins that
# leave a mark. The shell is whichever bash this suite runs under: the hosted runs of `scripts/tests/under-bash.sh` give it
# bash 3.2 on macOS and on Linux, and bash 5 runs it here; it is skipped on Windows, so Git Bash is not tested.
#
# HERMETIC: its own HOME and comm folder, no daemon, no real claude.
#
# Usage: agents/tests/test-hook-commands.sh     Exit: 0 if every case PASSes, 1 if any FAILs.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-home-guard.sh" || exit 2   # never the live comm home

WORK="$(mktemp -d "${TMPDIR:-/tmp}/hook-commands-test-XXXXXX")"
if [ -z "$WORK" ] || [ ! -d "$WORK" ]; then
    echo "FATAL: mktemp did not produce a usable work directory (got: '$WORK')" >&2
    exit 1
fi
WORK="$(cd "$WORK" && pwd -P)" || exit 1
trap 'rm -rf "${WORK:?}"' EXIT
guard_fresh_home "$WORK"
case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) echo "SKIP: sotd agent-exec is Unix only"; exit 0 ;; esac
[ -n "${GUARD_SOTD:-}" ] || { echo "FATAL: no built sotd (set SOT_TEST_SOTD or CARGO_TARGET_DIR)" >&2; exit 2; }
command -v jq > /dev/null 2>&1 || { echo "FATAL: jq is needed to read the settings" >&2; exit 2; }

COMM="$WORK/comm folder it's"   # a space and a quote: the quoting is what is under test
mkdir -p "$COMM/bin" "$COMM/claude-layer/.claude/skills/sot-session-start" "$HOME/.local/bin"
printf -- '---\nname: sot-session-start\n---\n' > "$COMM/claude-layer/.claude/skills/sot-session-start/SKILL.md"
MARKS="$WORK/marks"; mkdir -p "$MARKS"
for s in comm-status-working comm-status-blocked comm-status-heartbeat comm-session-start-hook sot-selection-hook; do
    printf '#!/usr/bin/env bash\n: > "%s/%s"\n' "$MARKS" "$s" > "$COMM/bin/$s.sh"
    chmod +x "$COMM/bin/$s.sh"
done
ARGS="$WORK/claude.args"
printf '#!/bin/sh\nprintf "%%s\\n" "$@" > "%s"\n' "$ARGS" > "$HOME/.local/bin/claude"
chmod +x "$HOME/.local/bin/claude"

PASS=0
FAIL=0
check() {
    local desc="$1" fn="$2"
    if "$fn"; then echo "PASS: $desc"; PASS=$((PASS + 1)); else echo "FAIL: $desc"; FAIL=$((FAIL + 1)); fi
}

case_every_hook_command_starts_its_script() {
    local settings cmds cmd name
    ( cd "$WORK" && env -i HOME="$HOME" PATH="/usr/bin:/bin" SOT_COMM_HOME="$COMM" "$GUARD_SOTD" agent-exec claude ) \
        > "$WORK/exec.out" 2>&1 || { echo "  agent-exec failed: $(cat "$WORK/exec.out")"; return 1; }
    [ -s "$ARGS" ] || { echo "  the stand-in claude was not run: $(cat "$WORK/exec.out")"; return 1; }
    settings="$(sed -n '/^--settings$/{n;p;}' "$ARGS")"
    [ -n "$settings" ] || { echo "  no --settings in: $(cat "$ARGS")"; return 1; }
    cmds="$(printf '%s' "$settings" | jq -r '.hooks[][].hooks[].command')" || { echo "  unreadable settings: $settings"; return 1; }
    [ "$(printf '%s\n' "$cmds" | grep -c .)" -eq 6 ] || { echo "  want six hook commands: $cmds"; return 1; }
    while IFS= read -r cmd; do
        bash -c "$cmd" > "$WORK/hook.out" 2>&1 || { echo "  '$cmd' failed: $(cat "$WORK/hook.out")"; return 1; }
    done <<< "$cmds"
    for name in comm-status-working comm-status-blocked comm-status-heartbeat comm-session-start-hook sot-selection-hook; do
        [ -e "$MARKS/$name" ] || { echo "  $name never ran; commands: $cmds"; return 1; }
    done
}
check "each hook command in the leg's --settings starts its script from a comm folder with a space and a quote" \
    case_every_hook_command_starts_its_script

# The selection hook's command is a no-op when its script is not installed (an older release's install prunes it from under
# a live leg): exit 0, nothing on either stream, where the other commands would exit 127.
case_a_missing_selection_script_is_a_silent_no_op() {
    local settings cmd
    settings="$(sed -n '/^--settings$/{n;p;}' "$ARGS")"
    cmd="$(printf '%s' "$settings" | jq -r '.hooks[][].hooks[].command | select(contains("sot-selection-hook"))')"
    [ -n "$cmd" ] || { echo "  no selection hook command in: $settings"; return 1; }
    rm -f "$COMM/bin/sot-selection-hook.sh"
    bash -c "$cmd" > "$WORK/hook.out" 2>&1 || { echo "  '$cmd' exited $?: $(cat "$WORK/hook.out")"; return 1; }
    [ ! -s "$WORK/hook.out" ] || { echo "  printed: $(cat "$WORK/hook.out")"; return 1; }
    # and it reads the whole prompt the host writes, so a long one meets no closed pipe
    head -c 1048576 /dev/zero | tr '\0' a | bash -c "$cmd" > "$WORK/hook.out" 2>&1
    local st=("${PIPESTATUS[@]}")
    [ "${st[*]}" = "0 0 0" ] || { echo "  1 MiB on stdin: statuses ${st[*]}"; return 1; }
}
check "a selection hook command whose script is not installed exits 0 and prints nothing" \
    case_a_missing_selection_script_is_a_silent_no_op

case_codex_silent_without_script_or_selection() {
    local cmd mode sel script="$COMM/bin/sot-selection-hook.sh"
    cmd=$(jq -er '.hooks.UserPromptSubmit[0].hooks[0].command' "$(dirname "${BASH_SOURCE[0]}")/../codex/row-hooks.json") || return 1
    for mode in missing-script no-row; do
        sel="$WORK/selection.json"
        if [ "$mode" = no-row ]; then
            printf '#!/bin/sh\necho unexpected invocation >&2\nexit 1\n' > "$script"
            chmod +x "$script"
            sel=
        else
            rm -f "$script"
        fi
        ( export SOT_COMM_HOME="$COMM" SOT_SELECTION_FILE="$sel"
          [ -n "$sel" ] || unset SOT_SELECTION_FILE
          head -c 1048576 /dev/zero | bash -c "$cmd" > "$WORK/out" 2> "$WORK/err"
        ) && [ ! -s "$WORK/out" ] && [ ! -s "$WORK/err" ] || return 1
    done
}
check "the serialized Codex command drains stdin silently without a row or an installed script" case_codex_silent_without_script_or_selection

staged=$(guard_stage_bin "$WORK") || exit 2
cat > "$WORK/native" <<'SH'
#!/usr/bin/env bash
exec -a codex bash -c '"$@"; exit $?' _ "$@"
SH
chmod +x "$WORK/native" || exit 2

case_binding_follows_native_ancestry() (
    local id=12345678-1234-4567-8123-123456789abc
    export SOTD_BIN="$GUARD_SOTD" SOT_WORKSPACE_ID=own SOT_AGENT_KIND=codex SOT_COMM_HOOKS=on
    export SOT_CODEX_THREAD_FILE="$WORK/thread"
    printf '{"hook_event_name":"SessionStart","session_id":"%s"}\n' "$id" > "$WORK/event"
    in_row own "$WORK/native" "$staged/sot-codex-binding-hook.sh" < "$WORK/event" || exit 1
    [ "$(cat "$SOT_CODEX_THREAD_FILE")" = "$id" ] || exit 1
    printf 'previous\n' > "$SOT_CODEX_THREAD_FILE"
    in_row own "$WORK/native" "$WORK/native" "$staged/sot-codex-binding-hook.sh" < "$WORK/event" >/dev/null &&
        in_row other "$WORK/native" "$staged/sot-codex-binding-hook.sh" < "$WORK/event" >/dev/null &&
        SOT_COMM_SELF_FILE="$WORK/host__other.txt" in_row other "$WORK/native" "$staged/sot-codex-binding-hook.sh" < "$WORK/event" >/dev/null &&
        [ "$(cat "$SOT_CODEX_THREAD_FILE")" = previous ]
)
check "the local ancestry check admits the row's Codex and rejects a nested Codex or a different capsule" case_binding_follows_native_ancestry

case_codex_hook_refusals() (
    local hook row reason
    export SOTD_BIN="$GUARD_SOTD" SOT_WORKSPACE_ID=own SOT_AGENT_KIND=codex SOT_COMM_HOOKS=on
    export SOT_COMM_HOME="$WORK/refused" SOT_COMM_SELF_FILE="$WORK/testhost__own.txt" SOT_CODEX_THREAD_FILE="$WORK/thread-refused"
    mkdir "$SOT_COMM_HOME" && ln -s "$staged" "$SOT_COMM_HOME/bin" || exit 1
    printf '{"agents":{}}\n' > "$SOT_COMM_HOME/registry.json"
    printf 'unused\n' > "$SOT_COMM_SELF_FILE"
    printf '{"hook_event_name":"SessionStart","source":"resume","session_id":"12345678-1234-4567-8123-123456789abc","turn_id":"t"}' > "$WORK/event"
    # Every command can be first. The remaining commands share one warning.
    local first=12345678-1234-4567-8123-123456789abc second=98765432-1234-4567-8123-123456789abc
    run_hook() {
        set -- "$WORK/native" "$staged/$1.sh"
        [ "$row" != own ] || set -- "$WORK/native" "$@"
        in_row "$row" "$@" < "$WORK/event" > "$WORK/out" 2> "$WORK/err" && [ ! -s "$WORK/err" ]
    }
    for row in other own; do
        reason="parent processes"
        [ "$row" != own ] || reason="nested agent"
        for hook in comm-status-working codex-status-blocked codex-status-interrupted comm-status-idle comm-status-heartbeat \
                    sot-codex-binding-hook sot-codex-session-start-hook; do
            run_hook "$hook" &&
                jq -se --arg why "$reason" 'length == 1 and (.[0] | keys == ["systemMessage"] and (.systemMessage | contains($why)))' "$WORK/out" >/dev/null ||
                { echo "  $row $hook did not issue one warning"; cat "$WORK/out" "$WORK/err"; exit 1; }
            for again in comm-status-working sot-codex-binding-hook sot-codex-session-start-hook comm-status-heartbeat comm-status-heartbeat; do
                run_hook "$again" && [ ! -s "$WORK/out" ] || { echo "  $again repeated $hook"; exit 1; }
            done
            # A successful gate in the same session lets a subsequent failure explain itself again.
            in_row own "$WORK/native" "$staged/sot-codex-binding-hook.sh" < "$WORK/event" > "$WORK/out" &&
                [ ! -s "$WORK/out" ] && [ "$(cat "$SOT_CODEX_THREAD_FILE")" = "$first" ] || exit 1
            rm "$SOT_CODEX_THREAD_FILE"
        done
    done
    row=other
    run_hook comm-status-working && [ -s "$WORK/out" ] || exit 1
    sed "s/$first/$second/g" "$WORK/event" > "$WORK/event2" && mv "$WORK/event2" "$WORK/event" || exit 1
    # The host may run both SessionStart commands at once, with no turn id.
    jq -c 'del(.turn_id)' "$WORK/event" > "$WORK/start" || exit 1
    in_row other "$WORK/native" "$staged/sot-codex-binding-hook.sh" < "$WORK/start" > "$WORK/bind" &
    local pid=$!
    in_row other "$WORK/native" "$staged/sot-codex-session-start-hook.sh" < "$WORK/start" > "$WORK/recover" || exit 1
    wait "$pid" && jq -se 'length == 1 and (.[0] | keys == ["systemMessage"])' "$WORK/bind" "$WORK/recover" >/dev/null || exit 1
    run_hook comm-status-heartbeat && [ ! -s "$WORK/out" ] || exit 1
    [ ! -e "$SOT_CODEX_THREAD_FILE" ] && [ ! -e "$SOT_COMM_HOME/state" ] &&
        [ "$(cat "$SOT_COMM_HOME/registry.json")" = '{"agents":{}}' ]
)
check "one warning per refused Codex session until identity succeeds, from any hook" case_codex_hook_refusals

# Linux has the same absolute shell path as Git Bash. Pin the dispatcher's lifetime
# independently of the native process walk in the Windows ConPTY suite.
if [ "$(uname -s)" = Linux ]; then
    case_windows_dispatcher_waits() (
        local hook dispatcher rc
        export SOT_COMM_HOME="$WORK/dispatcher with spaces" SOT_AGENT_KIND=codex
        mkdir -p "$SOT_COMM_HOME/bin" || exit 1
        printf 'hook input\n' > "$WORK/event"
        for hook in comm-status-working codex-status-blocked sot-codex-binding-hook; do
            printf 'echo "$PPID"\ncat\nexit 23\n' > "$SOT_COMM_HOME/bin/$hook.sh"
            bash "$staged/comm-windows.sh" "$hook.sh" < "$WORK/event" > "$WORK/observed" &
            dispatcher=$!
            rc=0; wait "$dispatcher" || rc=$?
            [ "$rc" -eq 23 ] && { echo "$dispatcher"; cat "$WORK/event"; } | cmp - "$WORK/observed" || exit 1
        done
    )
    check "the Windows dispatcher stays the parent and returns the hook bytes and status" case_windows_dispatcher_waits
fi

echo ""
echo "$PASS passed, $FAIL failed"
[ "$FAIL" -eq 0 ]
