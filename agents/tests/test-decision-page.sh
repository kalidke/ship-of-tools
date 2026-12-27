#!/usr/bin/env bash
# test-decision-page.sh: the decision-page skill's check (agents/claude/decision-page/check.sh): it passes the template
# filled in, and names each mistake that breaks a page. A page is the template with words in place of its marks; each row
# below makes one mistake in it with sed and reads the check's words. The session's name comes from a stand-in
# comm-context.sh, and the parts of the question line from the built sotd. The rows that need no picture draw none
# (CHROME=none); how a browser's answer is read is run with a stand-in, and what the page itself measures with the computer's own Chrome where there is one (said when there is none).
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

[ -n "$GUARD_SOTD" ] || { echo "FATAL: no built sotd (set SOT_TEST_SOTD or CARGO_TARGET_DIR)" >&2; exit 1; }
mkdir -p "$WORK/comm" "$WORK/row/pages/below" "$WORK/tmp"
mv "$(guard_stage_bin "$WORK/comm")" "$WORK/comm/bin"
printf '#!/usr/bin/env bash\necho NAME=demo-box\n' > "$WORK/comm/bin/comm-context.sh"
printf '#!/usr/bin/env bash\necho NAME=\n' > "$WORK/comm/bin/nobody.sh"
chmod +x "$WORK/comm/bin/"*.sh
PAGE="$WORK/row/pages/page.html"
for f in row/pages/here.png row/pages/below/here.png row/above.png; do echo picture > "$WORK/$f"; done
ln -s here.png "$WORK/row/pages/link.png"; ln -s below "$WORK/row/pages/linked"
printf '<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="300"><rect width="1200" height="300"/></svg>' > "$WORK/row/pages/wide.svg"
cp -R "$SKILL/fonts" "$WORK/row/pages/"

# The template as a session leaves it: its line, its two answers, its name, and words for every mark that is left.
sed -e "s|^SITREP-QUESTION: .*|SITREP-QUESTION: Move the clocks? Irreversible: the old times are gone. Options: (a) move them now; (b) wait \&amp; see (a) again. I recommend (a). Page: $PAGE|" \
    -e 's|\(data-answer="a"[^>]*\)>REPLACE|\1>move <b>them</b> now|' -e 's|\(data-answer="b"\)>REPLACE|\1>wait \&amp; see (a) again|' \
    -e 's|data-handle="REPLACE"|data-handle="demo-box"|' -e 's/REPLACE\|^PUBLIC-HISTORY$/Words/g' "$SKILL/template.html" \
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
    if [ "$RC" -eq 0 ] && not_all && [ "$(grep -c '' "$WORK/out")" -eq 2 ]; then pass "passes $name"; else fail "passes $name"; fi
}
# The page is right, and something was not looked at, which the same line says.
not_all() { grep -qx "decision page: OK, but for what was not looked at" "$WORK/out"; }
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
holds "pictures beside it, below it and within it, and an address in its words" -e 's|^<p class="foot">.*|&<img src="here.png?v=2"><img src="./below/here.png"><img src="data:image/png;base64,AA"><p>see https://example.invalid/a</p><!-- <img src="https://example.invalid/b.png"> -->|'
ln -s "$WORK/row" "$WORK/by-link"
holds "a page its line names through a link to the project" -e "/^SITREP-QUESTION/s|Page: .*|Page: $WORK/by-link/pages/page.html|"
holds "a plot whose library is in the page, with addresses and marks of its own" -e "s|^</main>|</main><script>/* <img src='/x.png'> */ const cdn = 'https://example.invalid/lib.js', REPLACE = '<iframe src=\"//example.invalid\">';</script>|"
holds "code as text, and a figure of its own size that a script draws" -e "s|^</main>|<pre><code>a \&lt; b</code></pre></main><script>document.body.append('<svg width=9>')</script>|"
holds "four answers with accents, quotes, < and \&" -e '/^SITREP-QUESTION/s/ again\. I/; (c) keep "both" caf\xc3\xa9s where a<b \& c>d; (d) neither. I/' \
    -e 's|^<p id="how"|<div class="option"><h3 data-answer="c">keep \&quot;both\&quot; caf\xc3\xa9s where a\&lt;b \&amp; c\&gt;d</h3></div><div class="option"><h3 data-answer="d">neither</h3></div>&|' -e 's|see (a) again<|see (a)<|'

finds "a mark of the template left in it" "1 of the template's REPLACE marks" -e 's|^<title>.*|<title>REPLACE</title>|'
finds "no doctype" "does not begin with <!doctype html>" -e '1d'
finds "no answer box" "it has 0 answer boxes" -e 's/id="answer"/id="box"/'
finds "a box with no session" 'of the session "", and' -e 's/data-handle="demo-box"/data-handle=""/'
finds "a box of another session" 'of the session "other-box", and this session is "demo-box"' -e 's/data-handle="demo-box"/data-handle="other-box"/'
finds "an answer the question line does not have" "offers (c), which the question line does not have" -e 's|^<p id="irreversible"|<div class="option"><h3 data-answer="c">do both</h3></div>&|'
finds "an answer the box does not have" "does not have (b), which the question line offers" -e '/data-answer="b"/d'
finds "an answer in other words" 'answer (b) is "wait a year" in the answer box and "wait & see (a) again" on the question line' -e 's|\(data-answer="b"\)>[^<]*|\1>wait a year|'
finds "another answer marked as recommended" "marks (b) as recommended, and the question line recommends (a)" -e 's/ data-recommended>/>/' -e 's/data-answer="b"/& data-recommended/'
finds "no question line" "has no question line" -e '/^SITREP-QUESTION/d'
finds "a line that recommends nothing it offers" "marks (a) as recommended, and the question line recommends (d)" -e 's/I recommend (a)/Recommend (d)/'
finds "what cannot be undone, on the line alone" "says what cannot be undone, and the page does not" -e '/id="irreversible"/d'
finds "what cannot be undone, on the page alone" "has no Irreversible: part" -e 's/Irreversible: the old times are gone\. //'
finds "what cannot be undone, after the options" "the question's card would ask for no tick" -e '/^SITREP-QUESTION/{s/ Irreversible: the old times are gone\.//;s/ Page: / Irreversible: the old times are gone. Page: /;}'
finds "what cannot be undone, with no words" "the question's card would ask for no tick" -e 's/Irreversible: the old times are gone\. /Irreversible: /'
finds "a line without its mark" "is not one line that begins with SITREP-QUESTION:" -e 's/^SITREP-QUESTION: //'
finds "a line broken over three" "is not one line that begins with SITREP-QUESTION:" -e '/^SITREP-QUESTION/{s/ Options:/\nOptions:/;s/ I recommend/\nI recommend/;}'
finds "a < in an answer, taken for a tag" "answer (b) has a < in the answer box" -e '/^SITREP-QUESTION/s/wait & see (a) again/where a<b only/' -e 's|\(data-answer="b"\)>[^<]*|\1>where a<b only|'
finds "a line with no page" "has no Page:" -e '/^SITREP-QUESTION/s/ Page: .*//'
finds "a line that names another page" "names $WORK/row/pages/other.html" -e '/^SITREP-QUESTION/s/page\.html/other.html/'
finds "a line that names it by a relative path" "names pages/page.html" -e '/^SITREP-QUESTION/s|Page: .*|Page: pages/page.html|'

# with LINE: the page with LINE in it, before its foot.
with() { { sed '/^<p class="foot"/,$d' "$WORK/good.html"; printf '%s\n' "$1"; sed -n '/^<p class="foot"/,$p' "$WORK/good.html"; } > "$PAGE"; }
own="from outside its own folder"
for row in "a picture from the internet|<img alt='' src='https://example.invalid/a.png'>|https://example.invalid/a.png, $own" \
    "a style sheet from the internet|<link rel=stylesheet href=//example.invalid/a.css>|//example.invalid/a.css, $own" \
    "a script from the internet|<script src='https://example.invalid/a.js'></script>|https://example.invalid/a.js, $own" \
    "a font from the internet|<style>@font-face{font-family:x;src:url(https://example.invalid/a.woff2)}</style>|https://example.invalid/a.woff2, $own" \
    "styles brought in from the internet|<style>@import 'https://example.invalid/a.css';</style>|https://example.invalid/a.css, $own" \
    "one of several sizes from the internet|<img src='here.png' srcset='here.png 1x, https://example.invalid/b.png 2x'>|https://example.invalid/b.png, $own" \
    "a picture in a figure from the internet|<svg viewBox='0 0 9 9'><title>a</title><image href='https://example.invalid/c.png'/></svg>|https://example.invalid/c.png, $own" \
    "a path from the top of the site|<img src='/pages/here.png'>|/pages/here.png, $own" \
    "a file address|<img src='file:///tmp/here.png'>|file:///tmp/here.png, $own" \
    "a picture of the project above the page's folder|<img src='../above.png'>|../above.png, $own" \
    "a picture that is not there|<img src='gone.png'>|gone.png, which is no file beside it" \
    "a picture that is a link|<img src='link.png'>|link.png, which is no file beside it" \
    "a picture in a linked folder|<img src='linked/here.png'>|linked/here.png, which is no file beside it" \
    "a page within the page|<iframe src='here.png'></iframe>|it holds an <iframe>, which stays empty" \
    "an embedded file|<embed src='here.png'>|it holds an <embed>, which stays empty" \
    "an object|<object data='here.png'></object>|it holds an <object>, which stays empty" \
    "a PDF for a picture|<img src='here.pdf'>|here.pdf, and no PDF shows in a page" \
    "a figure with no viewBox|<svg width='90'><title>a</title></svg>|has no viewBox, so it does not shrink" \
    "a figure with no title|<svg viewBox='0 0 9 9'><text>a</text></svg>|has no <title> that says what it shows" \
    "markup in a code block|<pre class='jl'>x::Vector<T></pre>|a code block in it has markup or a plain <" \
    "a script in a code block|<pre><script>1</script></pre>|a code block in it has markup or a plain <" \
    "a public history that nobody quoted|<pre>PUBLIC-HISTORY</pre>|1 of the template's REPLACE marks" \
    "styles that are not closed|<style>p { color: red }|a <style in it is not closed" \
    "a comment that is not closed|<!-- a word|a <!-- in it is not closed"; do
    name="${row%%|*}" rest="${row#*|}"
    with "${rest%|*}"; run
    if [ "$RC" -eq 1 ] && grep -qx 'decision page: 1 to fix' "$WORK/out" && grep -qF -- "${rest##*|}" "$WORK/out"; then
        pass "finds $name"
    else fail "finds $name"; fi
done
sed 's|^</script>$||' "$WORK/good.html" | sed '/^SITREP-QUESTION/a </script>' > "$PAGE"; run
if [ "$RC" -eq 1 ] && grep -qF "a <script in it is not closed" "$WORK/out"; then pass "finds a last script that is not closed"; else fail "finds a last script that is not closed"; fi
sed 's|^\(<title>.*\)</title>|\1|' "$WORK/good.html" > "$PAGE"; run
if [ "$RC" -eq 1 ] && grep -qF "it has 0 answer boxes" "$WORK/out"; then pass "finds a title that is not closed, which hides the page"; else fail "finds a title that is not closed, which hides the page"; fi

with '<section class="block" id="code"><p>it calls <code>read_page()</code></p></section><pre>in page.jl</pre><p>The file page.jl holds read_page() and maxWidth, at 0a1b2c3d.</p>'; run
if [ "$RC" -eq 0 ] && grep -qF "read again: these words look like code: 0a1b2c3d, maxWidth, page.jl, read_page." "$WORK/out"; then pass "words that look like code are listed, those of the code section and of a block left out"; else fail "words that look like code are listed, those of the code section and of a block left out"; fi
for undone in yes no; do
    sed -e 's/new to this work/words/g' -e '/ id="code"/d' "$WORK/good.html" > "$PAGE"
    [ $undone = yes ] || sed -i.bak -e '/id="irreversible"/d' -e 's/Irreversible: the old times are gone\. //' "$PAGE"
    run; name="where no reader is named it says so, for an answer that cannot be undone: $undone"
    if [ "$RC" -eq 0 ] && [ "$(grep -c "^not looked at: whether a reader who has never seen the work" "$WORK/out")" -eq "$([ $undone = yes ] && echo 1 || echo 0)" ]; then pass "$name"; else fail "$name"; fi
done

cp "$SKILL/template.html" "$PAGE"; run
if [ "$RC" -eq 1 ] && grep -q "REPLACE marks are still in it" "$WORK/out"; then pass "the template itself does not pass"; else fail "the template itself does not pass"; fi

cp "$WORK/good.html" "$PAGE"
run SOT_WORKSPACE_ROOT="$WORK/comm"
if [ "$RC" -eq 1 ] && grep -qF "outside this session's project folder, $WORK/comm" "$WORK/out"; then pass "finds a page outside the project folder"; else fail "finds a page outside the project folder"; fi

cp -r "$WORK/comm" "$WORK/none"; cp "$WORK/none/bin/nobody.sh" "$WORK/none/bin/comm-context.sh"
run SOT_COMM_HOME="$WORK/none"
if [ "$RC" -eq 0 ] && not_all && grep -q "^not looked at: whether the answer box names this session" "$WORK/out"; then pass "outside a session it says what it did not check"; else fail "outside a session it says what it did not check"; fi

run SOT_WORKSPACE_ROOT=
if [ "$RC" -eq 0 ] && not_all && grep -q "^not looked at: whether the page is in the session's project folder" "$WORK/out"; then pass "with no project folder named it says so"; else fail "with no project folder named it says so"; fi

run GUARD_SOTD="$WORK/no-sotd"
if [ "$RC" -eq 2 ] && ! grep -q "OK" "$WORK/out" && grep -q "its question line was not read" "$WORK/out"; then pass "where no sotd answers the line is not read, and nothing is OK"; else fail "where no sotd answers the line is not read, and nothing is OK"; fi

# No file can be written: what was found is said all the same.
sed -e 's/data-handle="demo-box"/data-handle="other-box"/' -e '1d' "$WORK/good.html" > "$PAGE"
(cd "$WORK/row" && trap '' XFSZ && ulimit -f 0 && env SOT_COMM_HOME="$WORK/comm" SOT_WORKSPACE_ROOT="$WORK/row" TMPDIR="$WORK/tmp" bash "$SKILL/check.sh" pages/page.html 2>&1; echo "exit $?") | cat > "$WORK/out"
if grep -qx "decision page: 2 to fix" "$WORK/out" && grep -qx "exit 1" "$WORK/out"; then pass "with no room for a file its mistakes are still named"; else fail "with no room for a file its mistakes are still named"; fi
cp "$WORK/good.html" "$PAGE"

run
if [ "$RC" -eq 0 ] && not_all && grep -q "^not looked at: what spills in a narrow window, since no Chrome" "$WORK/out"; then pass "with no browser it says that nothing was drawn, and passes the rest"; else fail "with no browser it says that nothing was drawn, and passes the rest"; fi

# A stand-in browser: it prints what two frames told, or writes the picture it is asked for. With `only-empty` beside it, it is a
# browser that draws an empty page and never comes to the end of this one.
told() { printf '%s' "$1" | jq -Rr '"<p>sot-told:" + @base64 + ":</p>"'; }
cat > "$WORK/browser" << 'STUB'
#!/usr/bin/env bash
for a in "$@"; do case "$a" in --screenshot=*) echo picture > "${a#--screenshot=}"; printf '%s\n' "$@" > "$(dirname "$0")/asked"; exit 0 ;; esac; done
for last in "$@"; do :; done
[ -f "$(dirname "$0")/only-empty" ] && grep -q 'id="answer"' "$(dirname "${last#file://}")/copy.html" && exit 0
cat "$(dirname "$0")/told"
STUB
chmod +x "$WORK/browser"
told '[{"wide":400,"high":900,"bad":["\"a long word\" reaches past the right edge"]},{"wide":1100,"high":700,"bad":[]}]' > "$WORK/told"
run CHROME="$WORK/browser"
if [ "$RC" -eq 1 ] && grep -qx -- '- "a long word" reaches past the right edge in a window 400 pixels wide' "$WORK/out" \
    && grep -qF "look at $WORK/row/pages/page-check.png" "$WORK/out" && [ -s "$WORK/row/pages/page-check.png" ]; then
    pass "a spill that a browser tells is a mistake, and the picture is left beside the page"
else fail "a spill that a browser tells is a mistake, and the picture is left beside the page"; fi
touch "$WORK/only-empty"; run CHROME="$WORK/browser"; rm "$WORK/only-empty"
if [ "$RC" -eq 1 ] && grep -qx 'decision page: 1 to fix' "$WORK/out" && grep -q "does not come to an end in a browser" "$WORK/out" && ! grep -q "no Chrome" "$WORK/out"; then
    pass "a page that a working browser cannot finish is at fault, not the browser"
else fail "a page that a working browser cannot finish is at fault, not the browser"; fi

# The picture: made again over the check's own, and never over another file or through a link.
P="$WORK/row/pages/page-check.png"; told '[{"wide":400,"high":13500,"bad":[]},{"wide":1100,"high":700,"bad":[]}]' > "$WORK/told"
run CHROME="$WORK/browser"
if grep -qx -- '--window-size=1520,13500' "$WORK/asked"; then pass "the picture is as high as a long page"; else fail "the picture is as high as a long page"; fi
if [ "$RC" -eq 0 ] && grep -qx "decision page: OK" "$WORK/out" && grep -q "^look at $P" "$WORK/out"; then pass "the check's own picture is made again"; else fail "the check's own picture is made again"; fi
echo mine > "$P"; run CHROME="$WORK/browser"
if [ "$RC" -eq 0 ] && not_all && [ "$(cat "$P")" = mine ]; then pass "a person's file at the picture's name stays"; else fail "a person's file at the picture's name stays"; fi
echo mine > "$WORK/mine.png"; ln -sf "$WORK/mine.png" "$P"; run CHROME="$WORK/browser"
if [ "$RC" -eq 0 ] && not_all && [ -L "$P" ] && [ "$(cat "$WORK/mine.png")" = mine ]; then pass "a link at the picture's name is not followed"; else fail "a link at the picture's name is not followed"; fi
rm "$P"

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
        with "$3"; run CHROME="$real"
        if grep -q '^not looked at: what spills' "$WORK/out"; then fail "$1 (the browser gave no answer)"
        elif [ -z "$2" ] && [ "$RC" -eq 0 ] && [ -s "$WORK/row/pages/page-check.png" ]; then pass "$1"
        elif [ -n "$2" ] && [ "$RC" -eq 1 ] && grep -qF -- "$2" "$WORK/out" && ! grep -q 'a window 1100 pixels' "$WORK/out"; then pass "$1"
        else fail "$1"; fi
    }
    drawn "drawn: the template filled in spills nowhere" "" ""
    drawn "drawn: a picture of 1200 pixels in a figure is made to fit" "" '<article class="card"><img alt="" src="wide.svg"></article>'
    drawn "drawn: a drawing that a script sized keeps its size" "" '<div class="scroll" id="plot"></div><script>document.getElementById("plot").innerHTML = `<svg width="720" height="90"><text x="650" y="80" font-size="14">the end</text></svg>`</script>'
    drawn "drawn: a wide table that scrolls by itself is right" "" '<div class="scroll"><table><tr><td><pre>a line of seventy characters or so, which no narrow window can hold whole</pre></td></tr></table></div>'
    drawn "drawn: a wide block spills in the narrow window" '"a wide block" reaches past the right edge in a window 400 pixels wide' '<div style="width:600px">a wide block</div>'
    drawn "drawn: a line that does not break spills" 'in a window 400 pixels wide' '<p style="white-space:nowrap">a line of seventy characters or so, which no narrow window can hold whole</p>'
    drawn "drawn: words cut at the end of their box" '"a line of seventy characters or so, which no narro" spills out of its box in a window 400' '<p style="white-space:nowrap;overflow:hidden">a line of seventy characters or so, which no narrow window can hold whole</p>'
    drawn "drawn: a figure's words that shrink out of reading" 'of a figure are 11 pixels high in a window 400' '<svg viewBox="0 0 1000 40"><title>a</title><text x="5" y="30" font-size="30">small words</text></svg>'
    drawn "drawn: words of the page that are too small to read" 'the words "small words" are 10 pixels high in a window 400' '<p style="font-size:2.5vw">small words</p>'
    with '<svg viewBox="0 0 400 40"><title>a</title><text x="330" y="30" font-size="14">words that run out</text></svg>'
    run CHROME="$real"
    if [ "$RC" -eq 1 ] && grep -qF 'the words "words that run out" run out of their figure in a window 400' "$WORK/out"; then pass "drawn: words that run out of their figure"; else fail "drawn: words that run out of their figure"; fi
    with '<script>let a = 1'; run CHROME="$real"
    if [ "$RC" -eq 1 ] && grep -qx 'decision page: 1 to fix' "$WORK/out" && grep -qF 'a script in it fails, or is not closed: ' "$WORK/out"; then pass "drawn: a script that is not closed, before one that is"; else fail "drawn: a script that is not closed, before one that is"; fi
fi

if [ -z "$(ls -A "$WORK/tmp")" ]; then pass "it leaves nothing in the temporary folder"; else ls -A "$WORK/tmp" > "$WORK/out"; fail "it leaves nothing in the temporary folder"; fi

echo "PASS: $PASS  FAIL: $FAIL"
exit $((FAIL > 0))
