#!/usr/bin/env bash
# check.sh PAGE.html -- what would break this decision page for the person who opens it from the Queue. One line for each
# mistake, exit 1; `decision page: OK`, exit 0; 2 when it could not look. The page is read with jq. Where a Chrome,
# Chromium or Edge is on the computer the page is also drawn, 400 and 1100 pixels wide, to find what spills, and a picture
# of both is left beside it; where none runs, the check says so and stands on the rest. It asks nothing of the network.
# CHROME names a browser to try first; CHROME=none draws nothing. Bash 3.2 and Git Bash safe.
set -u
case "${OSTYPE:-}" in msys*|cygwin*) PATH="/usr/bin:$PATH" ;; esac
[ $# -eq 1 ] && [ -f "$1" ] || { echo "usage: check.sh <page.html>" >&2; exit 2; }
command -v jq > /dev/null || { echo "check.sh: jq is not on the PATH" >&2; exit 2; }
folder="$(cd "$(dirname "$1")" && pwd -P)" || exit 2
page="$folder/$(basename "$1")"
work="$(mktemp -d "${TMPDIR:-/tmp}/sot-decision-page-XXXXXX")" && [ -d "$work" ] || exit 2
browser_pid=""
cleanup() { [ -z "$browser_pid" ] || kill "$browser_pid" 2> /dev/null; rm -rf "${work:?}"; }
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

: > "$work/bad"
bad() { printf '%s\n' "- $1" >> "$work/bad"; }
notes=""

# This session's name, as the question line's card carries it.
handle="$(NAME=; eval "$("${SOT_COMM_HOME:-$HOME/.sot-comm}/bin/comm-context.sh" 2> /dev/null)" 2> /dev/null; printf '%s' "${NAME:-}")"
[ -n "$handle" ] || notes="not checked: whether the answer box names this session, since this shell is in none"

# The page and the handle reach jq on its input: a value that begins with / is no argument for a native jq on Windows.
# It prints `BAD <tab> words`, `FILE <tab> an address relative to the page` and `PAGE <tab> the path the line names`.
read_page='
def flat: gsub("\\s+"; " ") | sub("^ "; "") | sub(" $"; "");
def plain: gsub("<[^>]*>"; "") | gsub("&lt;"; "<") | gsub("&gt;"; ">") | gsub("&quot;"; "\"") | gsub("&#39;"; "\u0027") | gsub("&amp;"; "&") | flat;
def attr($n): [match("(?:^|\\s)" + $n + "\\s*=\\s*(?:\"([^\"]*)\"|\u0027([^\u0027]*)\u0027|([^\\s\"\u0027]+))"; "i").captures[] | select(.offset >= 0) | .string][0];
def tags: [match("<([a-z][a-z0-9]*)((?:[^>\"\u0027]|\"[^\"]*\"|\u0027[^\u0027]*\u0027)*)>"; "gi") | {tag: (.captures[0].string | ascii_downcase), at: .captures[1].string}];
def bad: "BAD\t" + .;
# where an address leads: none (nothing is fetched), net, root, file
def kind: flat | if . == "" or test("^(#|data:|blob:|about:)"; "i") then "none" elif test("^file:"; "i") then "other" elif test("^([a-z][a-z0-9+.-]*:)?//"; "i") then "net" elif test("^/") then "root" elif test("^[a-z][a-z0-9+.-]*:"; "i") then "other" else "file" end;
def loads: flat | kind as $k | if $k == "net" then "it loads \(.) from the internet: keep a copy beside the page" | bad
  elif $k == "root" then "it loads \(.) by a path that starts with /: write it relative to the page" | bad
  elif $k == "other" then "it loads \(.), which the Queue cannot open: keep a copy beside the page" | bad
  elif $k == "file" then "FILE\t" + sub("[?#].*$"; "") else empty end;
# the parts of the line as the daemon reads them (rust/backend/src/rows/work_state/question.rs)
def parts: flat | sub("^SITREP-QUESTION: ?"; "") | . as $t
  | ([match("Page:\\s+(\\S+)")][0]) as $p
  | (if $p then $t[:$p.offset] + $t[$p.offset + $p.length:] else $t end) as $r
  | ([$r | match("Options:")][0]) as $o
  | (if $o then $r[$o.offset + 8:] else "" end) as $tail
  | ([$tail | match("recommend(?>(?:ed)?)\\s*:?\\s*\\(?([a-z])"; "i")][0]) as $m
  | (if $m then $tail[:$m.offset] | sub("(?<k>^|[\\s.;])(I|We)\\s*$"; .k; "i") else $tail end) as $body
  | (reduce ($body | match("\\(([a-z])\\)"; "gi")) as $x ([]; ($x.captures[0].string | ascii_downcase) as $c
      | if length == 0 or ($c | explode[0]) == (.[-1].key | explode[0]) + 1 then . + [{key: $c, at: $x.offset}] else . end)) as $marks
  | { page: (if $p then $p.captures[0].string | sub("\\.$"; "") else "" end),
      undone: ($r | test("Irreversible:")),
      recommend: (if $m then $m.captures[0].string | ascii_downcase else "" end),
      options: [range($marks | length) as $i | {key: $marks[$i].key,
        text: ($body[$marks[$i].at + 3 : (if $i + 1 < ($marks | length) then $marks[$i + 1].at else ($body | length) end)]
          | sub("^[\\s;.]+"; "") | sub("[\\s;.]+$"; ""))} | select(.text != "")] };
input as $html | input as $handle
| ($html | gsub("<!--[\\s\\S]*?-->"; "")) as $live
| [$live | match("<script\\b([^>]*)>([\\s\\S]*?)</script>"; "gi") | {at: .captures[0].string, text: (.captures[1].string // "")}] as $scripts
| ($live | gsub("<script\\b[^>]*>[\\s\\S]*?</script>"; ""; "i")) as $body
| ($body | tags) as $tags
| ([$scripts[] | select((.at | attr("id")) == "question-line") | .text][0]) as $line
| ($tags | map(select((.at | attr("id")) == "answer"))) as $boxes
| [$body | match("<h3\\b([^>]*)>([\\s\\S]*?)</h3>"; "gi") | {at: .captures[0].string, text: (.captures[1].string // "" | plain)}
    | select(.at | attr("data-answer")) | {key: (.at | attr("data-answer") | ascii_downcase), text, rec: (.at | test("\\sdata-recommended\\b"))}] as $box
| (if $html | test("^\\s*<!doctype html"; "i") then empty else "it does not begin with <!doctype html>" | bad end),
  ([$live | match("\\bREPLACE\\b"; "g")] | length | if . > 0 then "\(.) of the template\u0027s REPLACE marks are still in it" | bad else empty end),
  (if ($boxes | length) != 1 then "it has \($boxes | length | if . == 0 then "no answer box" else "\(.) answer boxes" end): keep the template\u0027s one, id=\"answer\"" | bad
   else ($boxes[0].at | attr("data-handle") // "") as $h | if $h == "" then "the answer box names no session: set its data-handle" | bad
     elif $handle != "" and $h != $handle then "the answer box is of the session \($h), and this session is \($handle): set its data-handle" | bad else empty end end),
  (if ($line // "" | flat) == "" then "it has no question line: write the line your turn closes with into the script id=\"question-line\"" | bad
   else ($line | parts) as $q
   | (if ($q.options | length) < 2 then "the question line offers fewer than two answers after Options:" | bad else empty end),
     (if $q.recommend == "" then "the question line recommends no answer" | bad
      elif [$q.options[].key] | index($q.recommend) | not then "the question line recommends (\($q.recommend)), which is none of its answers" | bad else empty end),
     ($box[] | . as $b | [$q.options[] | select(.key == $b.key)][0] | if . == null then "the answer box offers (\($b.key)), which the question line does not have" | bad
       elif (.text | flat) != $b.text then "answer (\($b.key)) is \"\($b.text)\" in the answer box and \"\(.text)\" on the question line" | bad else empty end),
     ($q.options[] | select(.key as $k | [$box[].key] | index($k) | not) | "the answer box does not have (\(.key)), which the question line offers" | bad),
     ([$box[] | select(.rec) | .key] | if . == [$q.recommend] or ([$q.options[].key] | index($q.recommend) | not) then empty else "the answer box marks \(if length == 0 then "no answer" else map("(\(.))") | join(" and ") end) as recommended, and the question line (\($q.recommend))" | bad end),
     (($tags | map(select((.at | attr("id")) == "irreversible")) | length > 0) as $said
       | if $q.undone and ($said | not) then "the question line says what cannot be undone, and the page does not: keep id=\"irreversible\"" | bad
         elif $said and ($q.undone | not) then "the page says that something cannot be undone, and the question line has no Irreversible: part" | bad else empty end),
     (if $q.page == "" then "the question line has no Page:" | bad else "PAGE\t" + $q.page end) end),
  ($tags[] | . as $t | (.at | attr("src"), attr("poster"), (if $t.tag == "object" then attr("data") else null end),
      (if $t.tag == "link" or $t.tag == "image" or $t.tag == "use" then attr("href") // attr("xlink:href") else null end)) | select(. != null) | loads),
  ($tags[] | .at | attr("srcset") | select(. != null) | split(",")[] | flat | split(" ")[0] | loads),
  ($scripts[] | .at | attr("src") | select(. != null) | loads),
  ($body | match("url\\(\\s*[\"\u0027]?([^\"\u0027)]*)"; "gi") | .captures[0].string | loads),
  ($body | match("@import\\s+[\"\u0027]([^\"\u0027]*)"; "gi") | .captures[0].string | loads),
  ([$scripts[] | select((.at | attr("id")) != "question-line") | .text | match("[\"\u0027`]((?:https?:|wss?:)?//[a-z0-9][^\"\u0027`\\s]*)"; "gi") | .captures[0].string | select(test("^http://www\\.w3\\.org/") | not)]
    | unique[] | "a script of it names \(.), on the internet: keep what it needs beside the page" | bad)
'
if ! { tr -d '\r' < "$page" | jq -Rs .; printf '%s' "$handle" | jq -Rs .; } | jq -nr "$read_page" > "$work/read" 2> "$work/err"; then
    echo "check.sh: the page could not be read: $(head -1 "$work/err")" >&2; exit 2
fi
root=""
[ -z "${SOT_WORKSPACE_ROOT:-}" ] || root="$(cd "$SOT_WORKSPACE_ROOT" 2> /dev/null && pwd -P)"
outside() { [ -n "$root" ] && case "$1/" in "${root%/}/"*) return 1 ;; esac; }
! outside "$folder" || bad "it is outside this session's project folder, $root, where the Queue cannot open it"
while IFS=$'\t' read -r what said; do
    said="${said%$'\r'}"
    case "$what" in
        BAD) bad "$said" ;;
        PAGE) case "$said" in /*|[A-Za-z]:/*) [ "$said" -ef "$page" ] ;; *) false ;; esac \
            || bad "the question line's Page: names $said, and this page is $page (an absolute path, with no space in it)" ;;
        FILE)
            said="${said//%20/ }"
            if [ -L "$folder/$said" ] || [ ! -f "$folder/$said" ]; then
                bad "it loads $said, which is no file beside it (the Queue follows no link)"
            elif at="$(cd "$(dirname "$folder/$said")" && pwd -P)" && outside "$at"; then
                bad "it loads $said, which is outside this session's project folder"
            fi ;;
    esac
done < "$work/read"

# --- drawn ---
# A copy of the page with a script at its end is drawn in two frames, and tells the page around them what spills.
native() { if command -v cygpath > /dev/null 2>&1; then cygpath -m "$1"; else printf '%s' "$1"; fi; }
address() { local p; p="$(native "$1")"; p="${p//%/%25}"; p="${p// /%20}"; p="${p//#/%23}"; p="${p//\?/%3F}"; printf 'file:///%s' "${p#/}"; }
{
    printf '<!doctype html><base href="%s/">' "$(address "$folder")"
    tr -d '\r' < "$page"
    cat << 'MEASURE'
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
      else if (size < 10.5) found.push([e, 'the words ' + name(e) + ' of a figure are ' + size.toFixed(0) + ' pixels high']);
    } else if (box.right > wide + 1 && !scrolls(e.parentElement)) found.push([e, name(e) + ' reaches past the right edge']);
    else if (e.clientWidth && e.scrollWidth > e.clientWidth + 1 && !/auto|scroll/.test(look.overflowX) && e.tagName !== 'svg') found.push([e, name(e) + ' spills out of its box']);
  }
  const bad = found.filter(([e]) => !found.some(([o]) => o !== e && e.contains(o))).map(([, words]) => words);
  parent.postMessage({ wide, high: Math.ceil(document.documentElement.scrollHeight), bad: [...new Set(bad)].slice(0, 6) }, '*');
}, 300));
</script>
MEASURE
} > "$work/copy.html"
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

# draw BROWSER FLAG... -- one run of a browser, ended after 30 s; its standard output is $work/drawn.
draw() {
    local n=0
    "$@" --headless --disable-gpu --no-first-run --no-default-browser-check --hide-scrollbars --allow-file-access-from-files \
        --host-resolver-rules='MAP * ~NOTFOUND' --user-data-dir="$(native "$work/profile")" --virtual-time-budget=8000 \
        "$(address "$work/frames.html")" > "$work/drawn" 2> /dev/null < /dev/null &
    browser_pid=$!
    while kill -0 "$browser_pid" 2> /dev/null; do
        n=$((n + 1)); [ "$n" -le 150 ] || { kill -9 "$browser_pid" 2> /dev/null; break; }
        sleep 0.2
    done
    wait "$browser_pid" 2> /dev/null; browser_pid=""
}
# What the frames told, or nothing.
told() { sed -n 's/.*sot-told:\([A-Za-z0-9+\/=]*\):.*/\1/p' "$work/drawn" | jq -Rr '@base64d' 2> /dev/null; }

seen=""
if [ "${CHROME:-}" != none ]; then
    for browser in "${CHROME:-}" google-chrome google-chrome-stable chrome chromium chromium-browser microsoft-edge \
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" "/Applications/Chromium.app/Contents/MacOS/Chromium" \
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge" \
        "${PROGRAMFILES:-/c/Program Files}/Google/Chrome/Application/chrome.exe" \
        "/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe" "/c/Program Files/Microsoft/Edge/Application/msedge.exe" \
        "$HOME"/.cache/puppeteer/chrome-headless-shell/*/*/chrome-headless-shell; do
        [ -n "$browser" ] && command -v "$browser" > /dev/null 2>&1 || continue
        draw "$browser" --dump-dom
        seen="$(told)"
        [ -z "$seen" ] || break
    done
fi
if [ -z "$seen" ]; then
    notes="${notes:+$notes
}not drawn: no Chrome, Chromium or Edge answered on this computer, so nobody has looked for text that spills in a narrow window"
else
    printf '%s' "$seen" | jq -r '.[] | .wide as $w | .bad[] | "\(.) in a window \($w) pixels wide"' | tr -d '\r' > "$work/spills"
    while IFS= read -r said; do bad "$said"; done < "$work/spills"
    high="$(printf '%s' "$seen" | jq -r '[.[].high] | max | if . > 12000 then 12000 else . end' | tr -d '\r')"
    picture="${page%.*}-check.png"
    draw "$browser" --screenshot="$(native "$work/shot.png")" --window-size="1520,$high"
    if [ -s "$work/shot.png" ] && cp "$work/shot.png" "$picture"; then
        notes="${notes:+$notes
}look at $picture: the page 400 and 1100 pixels wide, side by side"
    fi
fi

if [ -s "$work/bad" ]; then echo "decision page: $(($(wc -l < "$work/bad"))) to fix"; cat "$work/bad"; else echo "decision page: OK"; fi
[ -z "$notes" ] || printf '%s\n' "$notes"
[ ! -s "$work/bad" ]
