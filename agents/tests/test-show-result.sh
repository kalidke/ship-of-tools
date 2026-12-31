#!/usr/bin/env bash
# test-show-result.sh — hermetic suite for which `sot-fe` verb `show-result` asks for. Every file badges through
# `preview`, an .html page like any other, and never through `docs`, which can open a browser; after a page it also says where
# a report and a decision page belong. An absolute path under the row's folder (SOT_WORKSPACE_ROOT) is sent relative to it.
# A stand-in sot-fe in a temporary HOME records its arguments; nothing reaches a daemon or the live comm home.
#
# Usage: agents/tests/test-show-result.sh
# Exit: 0 if every case PASSes, 1 if any FAILs.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-home-guard.sh" || exit 2   # never the live comm home

SHOW="$(cd "$(dirname "${BASH_SOURCE[0]}")/../claude/bin" && pwd)/show-result"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/show-result-test-XXXXXX")"
if [ -z "$WORK" ] || [ ! -d "$WORK" ]; then
    echo "FATAL: mktemp did not produce a usable work directory (got: '$WORK')" >&2
    exit 1
fi
trap 'rm -rf "${WORK:?}"' EXIT

FAKE_HOME="$WORK/home"
mkdir -p "$FAKE_HOME/.sot-comm/bin" "$WORK/row/dev/output" "$WORK/elsewhere"
ROW="$(cd "$WORK/row" && pwd -P)"
ELSEWHERE="$(cd "$WORK/elsewhere" && pwd -P)"
ARGS="$WORK/args"
# The stand-in records its arguments, one per line, and fails as STUB_RC says.
cat > "$FAKE_HOME/.sot-comm/bin/sot-fe" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$@" >> "$STUB_ARGS"
exit "${STUB_RC:-0}"
STUB
chmod +x "$FAKE_HOME/.sot-comm/bin/sot-fe"

PASS=0
FAIL=0
check() {
    if "$2"; then echo "PASS: $1"; PASS=$((PASS + 1)); else echo "FAIL: $1"; FAIL=$((FAIL + 1)); fi
}

# run PATH [ENV=VALUE...] — show-result from inside the row's folder, as a row's session runs it; its output in $OUT
# and its exit code in $RC.
OUT="$WORK/out"
run() {
    local path="$1"; shift
    rm -f "$ARGS"
    (cd "$ROW" && env HOME="$FAKE_HOME" SOT_WORKSPACE=row-slug SOT_WORKSPACE_ROOT="$ROW" STUB_ARGS="$ARGS" "$@" \
        bash "$SHOW" "$path") >"$OUT" 2>&1
    RC=$?
}
got() { tr '\n' ' ' < "$ARGS" 2>/dev/null | sed 's/ $//'; }
expect() {
    local want="$1"
    [ "$(got)" = "$want" ] || { echo "  sot-fe got: '$(got)'"; echo "  wanted:     '$want'"; return 1; }
}

case_an_image_badges_through_preview() {
    run fig.png && expect "preview row-slug fig.png"
}
# A page goes to the preview, by its path in the row's folder however it was typed, with one call; the words about the
# project log and the question's line are a hint, and a page of the project log needs none.
case_a_page_badges_through_preview_with_a_hint() {
    local path want
    for path in dev/output/r.html "$ROW/dev/output/r.html" project-log/r.HTM; do
        want="${path#"$ROW"/}"
        run "$path"
        expect "preview row-slug $want" && [ "$RC" -eq 0 ] || { echo "  exit $RC: $(cat "$OUT")"; return 1; }
        case "$path" in
            project-log/*) ! grep -q . "$OUT" || { echo "  a hint for a page of the log: $(cat "$OUT")"; return 1; } ;;
            *) grep -qF "project-log/" "$OUT" && grep -qF "Page: <its absolute path>" "$OUT" || { echo "  no hint: $(cat "$OUT")"; return 1; } ;;
        esac
    done
}
# What sot-fe refuses is show-result's exit, with no hint after it.
case_a_refusal_of_sot_fe_is_the_exit() {
    run "$ELSEWHERE/report.html" STUB_RC=1
    expect "preview row-slug $ELSEWHERE/report.html" && [ "$RC" -eq 1 ] && ! grep -q "project-log/" "$OUT" || { echo "  exit $RC: $(cat "$OUT")"; return 1; }
}

check "an image badges through preview, unchanged" case_an_image_badges_through_preview
check "a page badges through preview, with a hint of where it belongs" case_a_page_badges_through_preview_with_a_hint
check "what sot-fe refuses is show-result's exit" case_a_refusal_of_sot_fe_is_the_exit

echo
echo "$PASS passed, $FAIL failed"
[ "$FAIL" -eq 0 ]
