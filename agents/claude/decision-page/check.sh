#!/usr/bin/env bash
# check.sh PAGE.html: what would break this decision page for the person who opens it from the Queue. One line for each
# mistake, exit 1; `decision page: OK`, exit 0; 2 when the page or its question line could not be read. The page is read with
# jq, and its line by the installed sotd, as its card reads it. Where the computer has a Chrome, Chromium or Edge the page is
# drawn too, 400 and 1100 pixels wide, to find what spills, and a picture of both is left beside it. What could not be looked at
# is said. It asks nothing of the network. CHROME names a browser to try first; CHROME=none draws nothing. Bash 3.2 safe.
set -u
case "${OSTYPE:-}" in msys*|cygwin*) PATH="/usr/bin:$PATH" ;; esac
[ $# -eq 1 ] && [ -f "$1" ] || { echo "usage: check.sh <page.html>" >&2; exit 2; }
command -v jq > /dev/null || { echo "check.sh: jq is not on the PATH" >&2; exit 2; }
folder="$(cd "$(dirname "$1")" && pwd -P)" || exit 2
page="$folder/$(basename "$1")"
comm="${SOT_COMM_HOME:-$HOME/.sot-comm}/bin"
work="$(mktemp -d "${TMPDIR:-/tmp}/sot-decision-page-XXXXXX")" && [ -d "$work" ] || exit 2
browser_pid=""
cleanup() { [ -z "$browser_pid" ] || kill "$browser_pid" 2> /dev/null; rm -rf "${work:?}"; }
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

# Held here and not in a file, so a full disk loses no mistake.
nl=$'\n' bad="" unseen=""
bad() { bad="${bad:+$bad$nl}- $1"; }
unseen() { unseen="${unseen:+$unseen$nl}not looked at: $1"; }

# --- read ---
# The page as a browser takes it in: a comment, script, style, title or text box runs to its own end, and what is left is markup.
read_page='
def flat: gsub("\\s+"; " ") | sub("^ "; "") | sub(" $"; "");
def attr($n): [match("(?:^|\\s)" + $n + "\\s*=\\s*(?:\"([^\"]*)\"|\u0027([^\u0027]*)\u0027|([^\\s\"\u0027]+))"; "i").captures[] | select(.offset >= 0) | .string][0];
def loads: flat | if . == "" or test("^(#|data:|blob:|about:)"; "i") then empty
  elif test("^/|^[a-z][a-z0-9+.-]*:|(^|/)\\.\\.(/|$)"; "i") then {bad: "it loads \(.), from outside its own folder: keep a copy beside the page, and name that"}
  elif test("\\.pdf([?#]|$)"; "i") then {bad: "it loads \(.), and no PDF shows in a page: make a picture of it"}
  else {file: sub("[?#].*$"; "")} end;
# (?>...) never goes back, so a library of megabytes and a part left open are both read in one pass
"((?>(?:[^>\"\u0027]|\"[^\"]*\"|\u0027[^\u0027]*\u0027)*))>" as $rest
| ("<!--(?>(?:[^-]+|-(?!->))*)-->|<(?<t>script|style|title|textarea)\\b" + $rest + "((?>(?:[^<]+|<(?!/\\k<t>\\b))*))</\\k<t>\\s*>") as $whole
| [match($whole; "gi").captures | select(.[0].string) | {tag: (.[0].string | ascii_downcase), at: .[1].string, text: (.[2].string // "")}] as $inner
# each leaves its mark: <x-title>, or <x-> for a comment
| gsub($whole; "<x-\(.t // "")>"; "i") as $body
| [$body | match("<([a-z][a-z0-9]*)" + $rest; "gi") | {tag: (.captures[0].string | ascii_downcase), at: .captures[1].string}] as $tags
| ([$inner[] | select(.tag == "script" and (.at | attr("id")) == "question-line") | .text][0] // "" | sub("^\\s+"; "") | sub("\\s+$"; "")) as $line
| [$tags[] | . as $t | (.at | attr("src"), attr("poster"), (attr("srcset") // "" | split(",")[] | flat | split(" ")[0]),
      (if $t.tag == "link" or $t.tag == "image" or $t.tag == "use" then attr("href") // attr("xlink:href") else null end)) // empty | loads] as $marked
| [$inner[] | select(.tag == "script") | .at | attr("src") // empty | loads] as $scripts
| [$body, ($inner[] | select(.tag == "style") | .text) | match("(?:url\\(\\s*[\"\u0027]?|@import\\s+[\"\u0027])([^\"\u0027)]*)"; "gi").captures[0].string | loads] as $styled
| [$body | match("<svg\\b" + $rest + "((?>(?:[^<]+|<(?!/svg\\b))*))"; "gi").captures | map(.string)] as $figures
| ($body | gsub("<section\\b[^>]*\\bid=\"(?:code|public-history)\"(?>(?:[^<]+|<(?!/section\\b))*)|<pre\\b(?>(?:[^<]+|<(?!/pre\\b))*)"; " "; "i") | gsub("<[^>]*>"; " ")) as $prose
| ([$body | match("<(!--|(?:script|style|title|textarea)\\b)"; "i").captures[0].string][0] // "") as $open
| {line: $line, open: $open, files: [($marked + $scripts + $styled)[] | .file // empty] | unique,
   boxes: [$tags[] | select((.at | attr("id")) == "answer") | .at | attr("data-handle") // ""],
   words: [$prose | match("\\b[a-z]+_[a-z_]+\\b|\\b[a-z]{2,}[A-Z]\\w*|\\b\\w+\\(\\)|(?<![\\w:]):[a-z_]+\\b|\\b[\\w-]+\\.(?:jl|py|js|rs|sh|toml|md|html)\\b|\\b(?=[0-9a-f]*[a-f])(?=[0-9a-f]*[0-9])[0-9a-f]{7,40}\\b"; "g").string] | unique,
   unread: (($body | test("\\bid=\"(?:irreversible|code)\"")) and ($prose | test("\\bnew to this work\\b"; "i") | not)),
   undone: ([$tags[] | select((.at | attr("id")) == "irreversible")] | length > 0),
   answers: [$body | match("<h3\\b([^>]*)>([\\s\\S]*?)</h3>"; "gi").captures | select(.[0].string | attr("data-answer"))
     | {key: (.[0].string | attr("data-answer") | ascii_downcase), rec: (.[0].string | test("\\sdata-recommended\\b")),
        text: (.[1].string // "" | gsub("<[^>]*>"; ""))}],
   bad: ([(if test("^\\s*<!doctype html"; "i") then empty else "it does not begin with <!doctype html>" end),
     (if $open == "" then empty else "a <\($open) in it is not closed, and hides what comes after it" end),
     ([$body, $line, ($inner[] | select(.tag == "title") | .text)] | join(" ") | [match("\\b(?:REPLACE|PUBLIC-HISTORY)\\b"; "g")] | length
       | if . > 0 then "\(.) of the template\u0027s REPLACE marks are still in it" else empty end),
     ($figures | to_entries[] | "figure \(.key + 1) of the page has no " as $lacks
       | (if .value[0] | attr("viewBox") then empty else $lacks + "viewBox, so it does not shrink with the window" end),
         (if .value[1] | test("<x-title>") then empty else $lacks + "<title> that says what it shows" end)),
     ($body | match("<pre\\b" + $rest + "((?>(?:[^<]+|<(?!/pre\\b))*))"; "gi").captures[1].string | select(test("<(?!/?code\\b)[a-z/!]"; "i"))
       | "a code block in it has markup or a plain <, which is lost there: write &lt;"),
     ($tags[] | .tag | select(test("^(iframe|frame|embed|object)$")) | "it holds an <\(.)>, which stays empty in the Queue: make a picture of what it shows")]
     + [($marked + $scripts + $styled)[] | .bad // empty] | unique)}'

# What the page and its line say of each other. $q is the line as the daemon reads it, or null.
compare='
def flat: gsub("\\s+"; " ") | sub("^ "; "") | sub(" $"; "");
def plain: gsub("&lt;"; "<") | gsub("&gt;"; ">") | gsub("&quot;"; "\"") | gsub("&#39;"; "\u0027") | gsub("&amp;"; "&") | flat;
input as $p | input as $q | input as $handle | $p.answers as $box
| "- " + ($p.bad[],
  (if ($p.boxes | length) != 1 then "it has \($p.boxes | length) answer boxes: keep the template\u0027s one, id=\"answer\""
   elif $p.boxes[0] == "" or ($handle != "" and $p.boxes[0] != $handle) then "the answer box is of the session \"\($p.boxes[0])\", and this session is \"\($handle)\": set its data-handle" else empty end),
  ($box[] | select(.text | test("<[a-z!/]"; "i")) | "answer (\(.key)) has a < in the answer box: write &lt; there, and < on the question line"),
  (if $p.line == "" then "it has no question line: write the line your turn closes with into the script id=\"question-line\"" else
    (if $p.line | test("^SITREP-QUESTION: [^\n]*$") then empty else "the question line is not one line that begins with SITREP-QUESTION:" end) end),
  (if $q == null then empty else ([$q.options[] | {key: (.key | ascii_downcase), text: (.text | flat)}]) as $said
   | ([$box[] | select(.rec) | .key] | if . == [$q.recommend] then empty
      else "the answer box marks (\(join(", "))) as recommended, and the question line recommends (\($q.recommend))" end),
     ($box[] | . as $b | [$said[] | select(.key == $b.key)][0] | if . == null then "the answer box offers (\($b.key)), which the question line does not have"
       elif .text != ($b.text | plain) and ($b.text | test("<[a-z!/]"; "i") | not) then "answer (\($b.key)) is \"\($b.text | plain)\" in the answer box and \"\(.text)\" on the question line" else empty end),
     ($said[] | select(.key as $k | [$box[].key] | index($k) | not) | "the answer box does not have (\(.key)), which the question line offers"),
     (if $q.irreversible != "" then if $p.undone then empty else "the question line says what cannot be undone, and the page does not: keep id=\"irreversible\"" end
      elif $p.line | test("Irreversible:|Pane only:") then "the question\u0027s card would ask for no tick, and one click would answer: write Irreversible: before Options:, and after it what cannot be undone"
      elif $p.undone then "the page says that something cannot be undone, and the question line has no Irreversible: part" else empty end),
     (if $q.page == "" then "the question line has no Page:" else empty end) end))'
found="$(tr -d '\r' < "$page" | jq -Rsc "$read_page" 2> /dev/null)" && [ -n "$found" ] || { echo "check.sh: the page could not be read" >&2; exit 2; }
of() { printf '%s' "$found" | jq -r "$1" | tr -d '\r'; }
handle="$(NAME=; eval "$("$comm/comm-context.sh" 2> /dev/null)" 2> /dev/null; printf '%s' "${NAME:-}")"
[ -n "$handle" ] || unseen "whether the answer box names this session, since this shell is in none"
line="$(of '.line | sub("^SITREP-QUESTION:\\s*"; "")')" parts=null
[ -z "$line" ] || parts="$({ . "$comm/comm-lib.sh" && printf '%s' "$line" | "$(sot_sotd)" work-state question; } 2> /dev/null)"
said="$({ printf '%s\n%s\n' "$found" "$parts"; printf '%s' "$handle" | jq -Rs .; } | jq -nr "$compare" 2> /dev/null)" || parts=""
if [ -z "$parts" ]; then
    echo "decision page: its question line was not read, since no sotd that can read it answers here. Update Ship of Tools, or ask without this check"
    exit 2
fi
bad="${said//$'\r'/}"
[ "$(of .unread)" = false ] || unseen "whether a reader who has never seen the work understands it, since its foot says of none (reader.md beside this check)"
named="$(printf '%s' "$parts" | jq -r '.page // ""' | tr -d '\r')"
case "$named" in "") ;; /*|[A-Za-z]:/*) [ "$named" -ef "$page" ] ;; *) false ;; esac \
    || bad "the question line's Page: names $named, and this page is $page (an absolute path, with no space in it)"
root="$(cd "${SOT_WORKSPACE_ROOT:-/dev/null/none}" 2> /dev/null && pwd -P)"
case "$folder/" in
    "${root:-/none}"/*) ;;
    *) if [ -n "$root" ]; then bad "it is outside this session's project folder, $root, where the Queue cannot open it"
       else unseen "whether the page is in the session's project folder, since this shell names none"; fi ;;
esac
while IFS= read -r one; do
    at="$folder/${one//%20/ }"
    [ -f "$at" ] && [ ! -L "$at" ] && [ "$(cd "${at%/*}" && pwd -L)" = "$(cd "${at%/*}" && pwd -P)" ] \
        || bad "it loads $one, which is no file beside it or in a folder below it (the Queue follows no link)"
done < <(of '.files[]')

# --- drawn ---
# The page with a script at its end is drawn in two frames, and tells the page around them what spills.
native() { if command -v cygpath > /dev/null 2>&1; then cygpath -m "$1"; else printf '%s' "$1"; fi; }
address() { local p; p="$(native "$1")"; p="${p//%/%25}"; p="${p// /%20}"; p="${p//#/%23}"; p="${p//\?/%3F}"; printf 'file:///%s' "${p#/}"; }
failed="<script>addEventListener('error', (e) => { window.sotFailed = window.sotFailed || e.message; });</script>"
cat > "$work/measure.html" << 'MEASURE'
<script>
addEventListener('load', () => setTimeout(() => {
  const wide = document.documentElement.clientWidth, found = [];
  const own = (e) => [...e.childNodes].filter((n) => n.nodeType === 3).map((n) => n.data).join(' ').replace(/\s+/g, ' ').trim();
  const name = (e) => '"' + (own(e) || e.textContent.replace(/\s+/g, ' ').trim() || e.id || e.tagName.toLowerCase()).slice(0, 50) + '"';
  const scrolls = (e) => { for (; e && e !== document.body; e = e.parentElement) if (/auto|scroll/.test(getComputedStyle(e).overflowX)) return true; return false; };
  for (const e of document.body.querySelectorAll('*')) {
    const box = e.getBoundingClientRect(), look = getComputedStyle(e);
    if (!box.width || !box.height || look.visibility === 'hidden') continue;
    const figure = e.ownerSVGElement;
    if (figure) {
      if (e.tagName !== 'text' || !e.textContent.trim()) continue;
      const frame = figure.getBoundingClientRect(), size = parseFloat(look.fontSize) * Math.abs(e.getScreenCTM().a || 1);
      if (box.left < frame.left - 1 || box.right > frame.right + 1 || box.top < frame.top - 2 || box.bottom > frame.bottom + 2) found.push([e, 'the words ' + name(e) + ' run out of their figure']);
      else if (size < 11.9) found.push([e, 'the words ' + name(e) + ' of a figure are ' + size.toFixed(0) + ' pixels high']);
    } else if (box.right > wide + 1 && !scrolls(e.parentElement)) found.push([e, name(e) + ' reaches past the right edge']);
    else if (e.clientWidth && e.scrollWidth > e.clientWidth + 1 && !/auto|scroll/.test(look.overflowX) && e.tagName !== 'svg') found.push([e, name(e) + ' spills out of its box']);
    else if (own(e) && parseFloat(look.fontSize) < 11.9 && !e.closest('sub, sup, .katex')) found.push([e, 'the words ' + name(e) + ' are ' + parseFloat(look.fontSize).toFixed(0) + ' pixels high']);
  }
  const bad = found.filter(([e]) => !found.some(([o]) => o !== e && e.contains(o))).map(([, words]) => words);
  parent.postMessage({ wide, failed: window.sotFailed, high: Math.ceil(document.documentElement.scrollHeight), bad: [...new Set(bad)].slice(0, 6) }, '*');
}, 300));
</script>
MEASURE
cat > "$work/frames.html" << 'FRAMES'
<!doctype html><meta charset="utf-8"><style>body{margin:0;background:#888;display:flex;gap:20px;align-items:flex-start}iframe{flex:none;border:0;background:#fff;height:900px}</style><body><script>
const told = [], put = (wide) => { const f = document.createElement('iframe'); f.width = wide; f.src = 'copy.html'; document.body.append(f); return f; };
const frames = [put(400), put(1100)];
addEventListener('message', ({ data, source }) => {
  told.push(data); frames.find((f) => f.contentWindow === source).style.height = data.high + 'px';
  if (told.length < 2) return;
  const p = document.createElement('p'); p.style.display = 'none';
  p.textContent = 'sot-told:' + btoa(unescape(encodeURIComponent(JSON.stringify(told)))) + ':'; document.body.append(p);
});
</script>
FRAMES

# draw FILE BROWSER FLAG...: FILE in the two frames, by one run of a browser, ended after 30 s; what it told, or nothing.
draw() {
    local n=0
    { printf '<!doctype html><base href="%s/">%s' "$(address "$folder")" "$failed" && cat "$1" "$work/measure.html"; } > "$work/copy.html" || return 1
    shift
    "$@" --headless --disable-gpu --no-first-run --no-default-browser-check --hide-scrollbars --allow-file-access-from-files \
        --host-resolver-rules='MAP * ~NOTFOUND' --user-data-dir="$(native "$work/profile")" --virtual-time-budget=8000 \
        "$(address "$work/frames.html")" > "$work/drawn" 2> /dev/null < /dev/null &
    browser_pid=$!
    while kill -0 "$browser_pid" 2> /dev/null; do
        n=$((n + 1)); [ "$n" -le 150 ] || { kill -9 "$browser_pid" 2> /dev/null; break; }
        sleep 0.2
    done
    wait "$browser_pid" 2> /dev/null; browser_pid=""
    sed -n 's/.*sot-told:\([A-Za-z0-9+\/=]*\):.*/\1/p' "$work/drawn" | jq -Rr '@base64d' 2> /dev/null
}

spills="what spills in a narrow window, since no Chrome, Chromium or Edge drew it here" told="" look=""
if [ -n "$(of .open)" ]; then spills="what spills in a narrow window, since a part of the page hides the rest"
elif [ "${CHROME:-}" != none ]; then
    for browser in "${CHROME:-}" google-chrome google-chrome-stable chrome chromium chromium-browser microsoft-edge \
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" "/Applications/Chromium.app/Contents/MacOS/Chromium" \
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge" \
        "${PROGRAMFILES:-/c/Program Files}/Google/Chrome/Application/chrome.exe" \
        "/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe" "/c/Program Files/Microsoft/Edge/Application/msedge.exe" \
        "$HOME"/.cache/puppeteer/chrome-headless-shell/*/*/chrome-headless-shell; do
        [ -n "$browser" ] && command -v "$browser" > /dev/null 2>&1 || continue
        told="$(draw "$page" "$browser" --dump-dom)"
        [ -z "$told" ] || break
        # A browser that draws an empty page and not this one is no missing browser: the page is at fault.
        [ -z "$(draw /dev/null "$browser" --dump-dom)" ] || { bad "it does not come to an end in a browser: a script in it does not stop, or a part of it hides the rest"; spills=""; break; }
    done
fi
if [ -n "$told" ]; then
    while IFS= read -r one; do bad "${one%$'\r'}"; done < <(printf '%s' "$told" | jq -r '([.[].failed // empty][0] // empty | "a script in it fails, or is not closed: \(.)"), (.[] | .wide as $w | .bad[] | "\(.) in a window \($w) pixels wide")')
    # The picture ends with a word of the check's own, so that only a picture the check made is ever replaced.
    picture="${page%.*}-check.png" spills="" mark=sot-decision-page-check
    printf '%s' "$mark" > "$work/mark"
    if [ -L "$picture" ] || { [ -e "$picture" ] && ! tail -c "${#mark}" "$picture" | cmp -s - "$work/mark"; }; then
        unseen "the picture of the page, since $picture is there and this check did not make it"
    else
        draw "$page" "$browser" --screenshot="$(native "$work/shot.png")" \
            --window-size="1520,$(printf '%s' "$told" | jq -r '[.[].high] | max | if . > 24000 then 24000 else . end' | tr -d '\r')" > /dev/null
        if [ -s "$work/shot.png" ] && cat "$work/shot.png" "$work/mark" > "$picture"; then
            look="look at $picture: the page 400 and 1100 pixels wide, side by side"
        else unseen "the picture of the page, since none could be written"; fi
    fi
fi
[ -z "$spills" ] || unseen "$spills"

if [ -n "$bad" ]; then echo "decision page: $(printf '%s\n' "$bad" | grep -c '') to fix"; printf '%s\n' "$bad"
elif [ -n "$unseen" ]; then echo "decision page: OK, but for what was not looked at"
else echo "decision page: OK"; fi
[ -z "$unseen" ] || printf '%s\n' "$unseen"
[ -z "$look" ] || printf '%s\n' "$look"
code="$(of '.words[:12] | join(", ")')"
[ -z "$code" ] || printf 'read again: these words look like code: %s. Say what each does, unless your person must type it\n' "$code"
[ -z "$bad" ]
