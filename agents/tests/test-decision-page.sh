#!/usr/bin/env bash
# test-decision-page.sh: the decision-page skill's check (agents/claude/decision-page/check.sh): it passes the template
# filled in, and names each mistake that breaks a page. A page is the template with words in place of its marks; each row
# below makes one mistake in it with sed and reads the check's words. The session's name comes from a stand-in
# comm-context.sh. The rows that need no picture draw none (CHROME=none); how a browser's answer is read is run with a
# stand-in, and what the page itself measures with the computer's own Chrome where there is one (said when there is none).
#
# HERMETIC: writes only under a temp folder of its own; the check asks nothing of the network.
#
# Usage: agents/tests/test-decision-page.sh     Exit: 0 if every row passes, 1 otherwise.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-home-guard.sh" || exit 2   # never the live comm home

SKILL="$(cd "$(dirname "${BASH_SOURCE[0]}")/../claude/decision-page" && pwd -P)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/sot-decision-page-test-XXXXXX")"
[ -n "$WORK" ] && [ -d "$WORK" ] || { echo "FATAL: mktemp failed" >&2; exit 1; }
trap 'rm -rf "${WORK:?}"' EXIT
WORK="$(cd "$WORK" && pwd -P)"
PASS=0
FAIL=0
pass() { echo "PASS: $1"; PASS=$((PASS + 1)); }
fail() { echo "FAIL: $1"; sed 's/^/    /' "$WORK/out"; FAIL=$((FAIL + 1)); }

mkdir -p "$WORK/comm/bin" "$WORK/row/pages" "$WORK/tmp"
printf '#!/usr/bin/env bash\necho NAME=demo-box\n' > "$WORK/comm/bin/comm-context.sh"
printf '#!/usr/bin/env bash\necho NAME=\n' > "$WORK/comm/bin/nobody.sh"
chmod +x "$WORK/comm/bin/"*.sh
PAGE="$WORK/row/pages/page.html"
echo picture > "$WORK/row/pages/here.png"; echo elsewhere > "$WORK/outside.png"
ln -s here.png "$WORK/row/pages/link.png"

# The template as a session leaves it: its line, its two answers, its name, and words for every mark that is left.
sed -e "s|^SITREP-QUESTION: .*|SITREP-QUESTION: Move the clocks? Irreversible: the old times are gone. Options: (a) move them now; (b) wait \&amp; see (a) again. I recommend (a). Page: $PAGE|" \
    -e 's|\(data-answer="a"[^>]*\)>REPLACE|\1>move <b>them</b> now|' -e 's|\(data-answer="b"\)>REPLACE|\1>wait \&amp; see (a) again|' \
    -e 's|data-handle="REPLACE"|data-handle="demo-box"|' -e 's|REPLACE|Words|g' "$SKILL/template.html" \
    | sed '/^SITREP-QUESTION/s/&amp;/\&/' > "$WORK/good.html"

# run [ENV=VALUE...]: the check on $PAGE as a session's shell runs it; its words in $WORK/out, its exit code in $RC.
run() {
    (cd "$WORK/row" && env SOT_COMM_HOME="$WORK/comm" SOT_WORKSPACE_ROOT="$WORK/row" TMPDIR="$WORK/tmp" CHROME=none "$@" \
        bash "$SKILL/check.sh" pages/page.html) > "$WORK/out" 2>&1
    RC=$?
}
# holds NAME SED...: a page with this change is still right.
holds() {
    local name="$1"; shift
    sed "$@" "$WORK/good.html" > "$PAGE"; run
    if [ "$RC" -eq 0 ] && grep -qx 'decision page: OK' "$WORK/out"; then pass "passes $name"; else fail "passes $name"; fi
}
# finds NAME WORDS SED...: a page with this mistake, and no other, is named by these words.
finds() {
    local name="$1" words="$2"; shift 2
    sed "$@" "$WORK/good.html" > "$PAGE"
    if cmp -s "$PAGE" "$WORK/good.html"; then : > "$WORK/out"; fail "finds $name (the change changed nothing)"; return; fi
    run
    if [ "$RC" -eq 1 ] && grep -qx 'decision page: 1 to fix' "$WORK/out" && grep -qF -- "$words" "$WORK/out"; then
        pass "finds $name"
    else fail "finds $name"; fi
}

holds "the template filled in" -e ''
holds "a page saved with CRLF" -e "s/\$/$(printf '\r')/"
holds "a picture beside it, one within it and an address in its words" -e 's|^<h2>Background.*|<img src="here.png?v=2"><img src="data:image/png;base64,AA"><p>see https://example.invalid/a</p><!-- <img src="https://example.invalid/b.png"> -->|'
holds "a script that names the SVG namespace" -e "s|^</main>|</main><script>document.createElementNS('http://www.w3.org/2000/svg', 'g')</script>|"

finds "a mark of the template left in it" "1 of the template's REPLACE marks" -e 's|^<title>.*|<title>REPLACE</title>|'
finds "no doctype" "does not begin with <!doctype html>" -e '1d'
finds "no answer box" "it has no answer box" -e 's/id="answer"/id="box"/'
finds "a box with no session" "names no session" -e 's/data-handle="demo-box"/data-handle=""/'
finds "a box of another session" "is of the session other-box, and this session is demo-box" -e 's/data-handle="demo-box"/data-handle="other-box"/'
finds "an answer the question line does not have" "offers (c), which the question line does not have" -e 's|^<p id="irreversible"|<div class="option"><h3 data-answer="c">do both</h3></div>&|'
finds "an answer the box does not have" "does not have (b), which the question line offers" -e '/data-answer="b"/d'
finds "an answer in other words" 'answer (b) is "wait a year" in the answer box and "wait & see (a) again" on the question line' -e 's|\(data-answer="b"\)>[^<]*|\1>wait a year|'
finds "another answer marked as recommended" "marks (b) as recommended, and the question line (a)" -e 's/ data-recommended>/>/' -e 's/data-answer="b"/& data-recommended/'
finds "no question line" "has no question line" -e '/^SITREP-QUESTION/d'
finds "a line that recommends nothing it offers" "recommends (d), which is none of its answers" -e 's/I recommend (a)/Recommend (d)/'
finds "what cannot be undone, on the line alone" "says what cannot be undone, and the page does not" -e '/id="irreversible"/d'
finds "what cannot be undone, on the page alone" "has no Irreversible: part" -e 's/Irreversible: the old times are gone\. //'
finds "a line with no page" "has no Page:" -e '/^SITREP-QUESTION/s/ Page: .*//'
finds "a line that names another page" "names $WORK/row/pages/other.html" -e '/^SITREP-QUESTION/s/page\.html/other.html/'
finds "a line that names it by a relative path" "names pages/page.html" -e '/^SITREP-QUESTION/s|Page: .*|Page: pages/page.html|'

for row in 'a picture from the internet|<img alt="" src="https://example.invalid/a.png">|https://example.invalid/a.png from the internet' \
    'a style sheet from the internet|<link rel=stylesheet href=//example.invalid/a.css>|//example.invalid/a.css from the internet' \
    'a script from the internet|<script src="https://example.invalid/a.js"></script>|https://example.invalid/a.js from the internet' \
    'a script that asks the internet|<script>fetch("https://example.invalid/a.json")</script>|a script of it names https://example.invalid/a.json' \
    'a font from the internet|<style>@font-face{font-family:x;src:url(https://example.invalid/a.woff2)}</style>|https://example.invalid/a.woff2 from the internet' \
    'styles brought in from the internet|<style>@import "https://example.invalid/a.css";</style>|https://example.invalid/a.css from the internet' \
    'one of several sizes from the internet|<img src="here.png" srcset="here.png 1x, https://example.invalid/b.png 2x">|https://example.invalid/b.png from the internet' \
    'a picture in a figure from the internet|<svg viewBox="0 0 9 9"><image href="https://example.invalid/c.png"/></svg>|https://example.invalid/c.png from the internet' \
    'a path from the top of the site|<img src="/pages/here.png">|starts with /' \
    'a file address|<img src="file:///tmp/here.png">|file:///tmp/here.png, which the Queue cannot open' \
    'a picture that is not there|<img src="gone.png">|gone.png, which is no file beside it' \
    'a picture that is a link|<img src="link.png">|link.png, which is no file beside it' \
    "a picture outside the project|<img src='../../outside.png'>|outside this session's project folder"; do
    name="${row%%|*}" rest="${row#*|}"
    { sed '/^<h2>Background/,$d' "$WORK/good.html"; printf '%s\n' "${rest%|*}"; sed -n '/^<h2>Background/,$p' "$WORK/good.html"; } > "$PAGE"
    run
    if [ "$RC" -eq 1 ] && grep -qx 'decision page: 1 to fix' "$WORK/out" && grep -qF -- "${rest##*|}" "$WORK/out"; then
        pass "finds $name"
    else fail "finds $name"; fi
done

cp "$SKILL/template.html" "$PAGE"; run
if [ "$RC" -eq 1 ] && grep -q "REPLACE marks are still in it" "$WORK/out"; then pass "the template itself does not pass"; else fail "the template itself does not pass"; fi

cp "$WORK/good.html" "$PAGE"
run SOT_WORKSPACE_ROOT="$WORK/comm"
if [ "$RC" -eq 1 ] && grep -qF "outside this session's project folder, $WORK/comm" "$WORK/out"; then pass "finds a page outside the project folder"; else fail "finds a page outside the project folder"; fi

mkdir -p "$WORK/none/bin"; cp "$WORK/comm/bin/nobody.sh" "$WORK/none/bin/comm-context.sh"
run SOT_COMM_HOME="$WORK/none"
if [ "$RC" -eq 0 ] && grep -q "^not checked: whether the answer box names this session" "$WORK/out"; then pass "outside a session it says what it did not check"; else fail "outside a session it says what it did not check"; fi

run
if [ "$RC" -eq 0 ] && grep -q "^not drawn: no Chrome" "$WORK/out"; then pass "with no browser it says that nothing was drawn, and passes the rest"; else fail "with no browser it says that nothing was drawn, and passes the rest"; fi

# A stand-in browser: it prints what two frames told, or writes the picture it is asked for.
told() { printf '%s' "$1" | jq -Rr '"<p>sot-told:" + @base64 + ":</p>"'; }
cat > "$WORK/browser" << 'STUB'
#!/usr/bin/env bash
for a in "$@"; do case "$a" in --screenshot=*) echo picture > "${a#--screenshot=}"; exit 0 ;; esac; done
cat "$(dirname "$0")/told"
STUB
chmod +x "$WORK/browser"
told '[{"wide":400,"high":900,"bad":["\"a long word\" reaches past the right edge"]},{"wide":1100,"high":700,"bad":[]}]' > "$WORK/told"
run CHROME="$WORK/browser"
if [ "$RC" -eq 1 ] && grep -qx -- '- "a long word" reaches past the right edge in a window 400 pixels wide' "$WORK/out" \
    && grep -qF "look at $WORK/row/pages/page-check.png" "$WORK/out" && [ -s "$WORK/row/pages/page-check.png" ]; then
    pass "a spill that a browser tells is a mistake, and the picture is left beside the page"
else fail "a spill that a browser tells is a mistake, and the picture is left beside the page"; fi

# The page's own measure, in a real browser.
real=""
for b in google-chrome google-chrome-stable chromium "$HOME"/.cache/puppeteer/chrome-headless-shell/*/*/chrome-headless-shell; do
    command -v "$b" > /dev/null 2>&1 && { real="$b"; break; }
done
if [ -z "$real" ]; then
    echo "SKIP: no Chrome on this computer: what spills in a narrow window is not measured here"
else
    # drawn NAME WORDS LINE: the page with LINE in it; WORDS of a mistake, or empty for a page that is right.
    drawn() {
        { sed '/^<h2>Background/,$d' "$WORK/good.html"; printf '%s\n' "$3"; sed -n '/^<h2>Background/,$p' "$WORK/good.html"; } > "$PAGE"
        run CHROME="$real"
        if grep -q '^not drawn' "$WORK/out"; then fail "$1 (the browser gave no answer)"
        elif [ -z "$2" ] && [ "$RC" -eq 0 ] && [ -s "$WORK/row/pages/page-check.png" ]; then pass "$1"
        elif [ -n "$2" ] && [ "$RC" -eq 1 ] && grep -qF -- "$2" "$WORK/out" && ! grep -q 'a window 1100 pixels' "$WORK/out"; then pass "$1"
        else fail "$1"; fi
    }
    drawn "drawn: the template filled in spills nowhere" "" ""
    drawn "drawn: a wide table that scrolls by itself is right" "" '<div class="wide"><table><tr><td><pre>a line of seventy characters or so, which no narrow window can hold whole</pre></td></tr></table></div>'
    drawn "drawn: a wide block spills in the narrow window" '"a wide block" reaches past the right edge in a window 400 pixels wide' '<div style="width:600px">a wide block</div>'
    drawn "drawn: a line that does not break spills" 'in a window 400 pixels wide' '<p style="white-space:nowrap">a line of seventy characters or so, which no narrow window can hold whole</p>'
    drawn "drawn: words cut at the end of their box" '"a line of seventy characters or so, which no narro" spills out of its box in a window 400' '<p style="white-space:nowrap;overflow:hidden">a line of seventy characters or so, which no narrow window can hold whole</p>'
    drawn "drawn: a figure's words that shrink out of reading" 'of a figure are 5 pixels high in a window 400' '<svg viewBox="0 0 1000 40" width="100%"><text x="5" y="30" font-size="14">small words</text></svg>'
    { sed '/^<h2>Background/,$d' "$WORK/good.html"; echo '<svg viewBox="0 0 400 40" width="100%"><text x="330" y="30" font-size="14">words that run out</text></svg>'; sed -n '/^<h2>Background/,$p' "$WORK/good.html"; } > "$PAGE"
    run CHROME="$real"
    if [ "$RC" -eq 1 ] && grep -qF 'the words "words that run out" run out of their figure in a window 400' "$WORK/out"; then pass "drawn: words that run out of their figure"; else fail "drawn: words that run out of their figure"; fi
fi

if [ -z "$(ls -A "$WORK/tmp")" ]; then pass "it leaves nothing in the temporary folder"; else ls -A "$WORK/tmp" > "$WORK/out"; fail "it leaves nothing in the temporary folder"; fi

echo "PASS: $PASS  FAIL: $FAIL"
exit $((FAIL > 0))
