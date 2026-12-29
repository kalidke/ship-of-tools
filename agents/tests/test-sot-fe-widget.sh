#!/usr/bin/env bash
# test-sot-fe-widget.sh: hermetic suite for `sot-fe widget`, which shows how a job is going by writing the widget's file,
# `.sot-widgets/<name>.json` in the project's folder (value, progress, series, image, page), or takes widgets away (clear). The verb
# prints nothing and exits 0 whenever its arguments were well formed, also when no widget was kept, and then says why in one
# line on standard error; it exits 2 with the usage for arguments it cannot read and writes nothing. It asks no daemon.
#
# Each case has a project folder of its own under a temp $SOT_COMM_HOME. Never touches a real ~/.sot-comm.
#
# Usage: agents/tests/test-sot-fe-widget.sh
# Exit: 0 if every case PASSes, 1 if any FAILs.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/../../comm/tests/lib-home-guard.sh" || exit 2   # never the live comm home

WORK="$(mktemp -d "${TMPDIR:-/tmp}/sot-fe-widget-test-XXXXXX")"
if [ -z "$WORK" ] || [ ! -d "$WORK" ]; then
    echo "FATAL: mktemp did not produce a usable work directory (got: '$WORK')" >&2
    exit 1
fi
trap 'chmod -R u+w "${WORK:?}"; rm -rf "${WORK:?}"' EXIT

export SOT_COMM_HOME="$WORK/home"
guard_fresh_home "$WORK"; guard_refuse_live_home "$SOT_COMM_HOME"
SCRIPTS_DIR="$(guard_stage_bin "$WORK")" || exit 2
SOT_FE="$SCRIPTS_DIR/sot-fe"
mkdir -p "$SOT_COMM_HOME"

PASS=0
FAIL=0
SKIP=0

# check DESC FN: FN prints diagnostics and returns 0 = pass, 2 = SKIP, anything else = fail.
check() {
    local desc="$1" fn="$2"
    local rc
    new_project
    "$fn"
    rc=$?
    case "$rc" in
        0) echo "PASS: $desc"; PASS=$((PASS + 1)) ;;
        2) echo "SKIP: $desc"; SKIP=$((SKIP + 1)) ;;
        *) echo "FAIL: $desc"; FAIL=$((FAIL + 1)) ;;
    esac
}

contains() { case "$1" in *"$2"*) return 0 ;; *) return 1 ;; esac; }

# A new project folder, $ROOT; DIR is its widgets' folder, which nothing has made yet.
N=0; ROOT=""; DIR=""
new_project() { N=$((N + 1)); ROOT="$WORK/project-$N"; DIR="$ROOT/.sot-widgets"; mkdir "$ROOT"; }

# widget [VAR=VALUE...] -- ARGS...: run the verb in the session of $ROOT, from another folder.
SH_OUT=""; SH_ERR=""; SH_RC=0
widget() {
    local envs=()
    while [ "$1" != "--" ]; do envs+=("$1"); shift; done; shift
    SH_OUT="$(cd "$WORK" && env SOT_WORKSPACE_ROOT="$ROOT" ${envs[@]+"${envs[@]}"} "$SOT_FE" widget "$@" 2>"$WORK/stderr")"
    SH_RC=$?
    SH_ERR="$(cat "$WORK/stderr")"
}
quiet() { [ "$SH_RC" = 0 ] && [ -z "$SH_OUT" ] && [ -z "$SH_ERR" ]; }
said() { echo "rc=$SH_RC out=$SH_OUT err=$SH_ERR"; }
# the file of the widget $1 as sorted compact JSON
file_of() { jq -S -c . "$DIR/$1.json" 2>/dev/null; }
points() { jq -c .points "$DIR/$1.json" 2>/dev/null; }

# --- cases -----------------------------------------------------------------

# Each form is one file, named for its label (or `main`), with the form's own members and no time; nothing is printed.
case_each_form_is_one_file() {
    local bad=0 c args name want
    mkdir "$ROOT/out"; : > "$ROOT/out/fit.png"
    local cases=(
        'value ok --unit GB --label disk|disk|{"form":"value","label":"disk","text":"ok","unit":"GB"}'
        'value ok|main|{"form":"value","text":"ok"}'
        'progress 3 10 --label epoch|epoch|{"form":"progress","label":"epoch","of":10,"value":3}'
        'progress 1e2 -.5 --name p --state failed|p|{"form":"progress","of":-0.5,"state":"failed","value":100}'
        'series 1 -2.5 3 .5 --unit nm --label loss|loss|{"form":"series","label":"loss","points":[1,-2.5,3,0.5],"unit":"nm"}'
        "image $ROOT/out/fit.png --label fit --state done|fit|{\"file\":\"out/fit.png\",\"form\":\"image\",\"label\":\"fit\",\"state\":\"done\"}"
    )
    for c in "${cases[@]}"; do
        args="${c%%|*}"; c="${c#*|}"; name="${c%%|*}"; want="${c#*|}"
        # shellcheck disable=SC2086
        widget -- $args
        quiet && [ "$(file_of "$name")" = "$want" ] || { echo "$args: $(said) file=$(file_of "$name")"; bad=1; }
    done
    [ "$(ls "$DIR" | wc -l | tr -d ' ')" = 6 ] || { echo "files: $(ls -a "$DIR")"; bad=1; }
    [ "$bad" = 0 ]
}

# A job that waits for its person says so, as does a thing that is idle, and a label or a `now` past the 40 characters a card shows is kept whole and said in one line,
# counted in characters whatever the locale; 40 are not.
case_a_card_shows_40_characters_and_a_job_may_wait_for_its_person() {
    local e40 e41 loc bad=0
    e40="$(printf '\303\251%.0s' $(seq 40))"; e41="${e40}x"
    widget -- value ok --name w --state asks --label "$e40" --now "$e40"
    quiet && [ "$(jq -r .state "$DIR/w.json")" = asks ] || { said; bad=1; }
    widget -- value free --name i --state idle
    quiet && [ "$(jq -r .state "$DIR/i.json")" = idle ] || { said; bad=1; }
    for loc in C C.UTF-8; do
        widget LC_ALL=$loc -- value ok --name w --label "$e41" --now "$e41$e40"
        [ "$SH_RC" = 0 ] && [ -z "$SH_OUT" ] && [ "$SH_ERR" = "widget kept; its card shows 40 characters: --label has 41, --now has 81." ] \
            && [ "$(jq -r .now "$DIR/w.json")" = "$e41$e40" ] || { echo "$loc: $(said)"; bad=1; }
    done
    [ "$bad" = 0 ]
}

# The folder the verb makes is not seen by git, and no file of the project is changed for it.
case_the_folder_is_kept_out_of_git() {
    git -C "$ROOT" init -q || return 2
    widget -- value ok
    quiet && [ -f "$DIR/main.json" ] && [ -z "$(git -C "$ROOT" status --porcelain)" ] || { said; git -C "$ROOT" status --porcelain; return 1; }
}

# In a session the folder is the session's, wherever the job runs; outside one, or where the session's folder is not there, it is
# the folder the verb is run in.
case_the_project_is_the_sessions_folder_or_the_one_it_is_run_in() {
    local here="$WORK/elsewhere"
    mkdir "$here"
    ( cd "$here" && SOT_WORKSPACE_ROOT="$ROOT" "$SOT_FE" widget value in ) && [ -f "$DIR/main.json" ] && [ ! -e "$here/.sot-widgets" ] || return 1
    ( cd "$here" && env -u SOT_WORKSPACE_ROOT "$SOT_FE" widget value out ) && [ "$(jq -r .text "$here/.sot-widgets/main.json")" = out ] || return 1
    ( cd "$here" && SOT_WORKSPACE_ROOT="$WORK/none" "$SOT_FE" widget value again ) && [ "$(jq -r .text "$here/.sot-widgets/main.json")" = again ]
}

# A text, a label and a unit are free text: quotes, backslashes, a newline, a dollar sign and a leading dash (after `--`)
# reach the file as they were typed; the name keeps what a name may have.
case_free_text_arrives_as_typed() {
    local text label got
    text=$'a "quoted" \\ back\nline $(not run) `nor this`'
    label='-lab $HOME: é 2.5'
    widget -- value --label "$label" --unit '"u"' -- "$text"
    got="$DIR/lab-HOME-2.5.json"
    quiet && [ "$(jq -r .text "$got")" = "$text" ] && [ "$(jq -r .label "$got")" = "$label" ] && [ "$(jq -r .unit "$got")" = '"u"' ] \
        || { said; ls "$DIR"; return 1; }
    widget -- value -- -3
    quiet && [ "$(jq -r .text "$DIR/main.json")" = "-3" ] || { said; return 1; }
}

# A name is the label's or --name's, whole, so two labels are two files, and `main` with neither. A label that leaves no name
# keeps nothing and says to give one: every such label would be one file.
case_a_name_is_made_of_the_label() {
    local bad=0 c
    local run=train_lr0.001_bs64_hidden256_dropout0.1_seed
    for c in "latest fit|latest-fit" "../../etc|etc" "|main" "${run}1|${run}1" "${run}2|${run}2"; do
        widget -- value ok --label "${c%%|*}"
        [ "$SH_RC" = 0 ] && [ -z "$SH_OUT" ] && [ -f "$DIR/${c#*|}.json" ] || { echo "$c: $(said) $(ls "$DIR")"; bad=1; }
    done
    widget -- value ok --label "a label" --name a..b_1
    quiet && [ "$(jq -r .label "$DIR/a..b_1.json")" = "a label" ] || { said; bad=1; }
    widget -- value ok --name "$run-of-the-second-computer"
    quiet && [ -f "$DIR/$run-of-the-second-computer.json" ] || { said; bad=1; }
    rm -f "$DIR/main.json"
    for c in "σ" "χ²" "--"; do
        widget -- series 0.1 --label "$c"
        [ "$SH_RC" = 0 ] && [ -z "$SH_OUT" ] && [ ! -e "$DIR/main.json" ] && contains "$SH_ERR" "give one with --name" || { echo "$c: $(said)"; bad=1; }
    done
    [ "$(find "$WORK" -name etc.json | wc -l | tr -d ' ')" = 1 ] || bad=1
    [ "$bad" = 0 ]
}

# Arguments the verb cannot read are exit 2 with the usage on standard error, nothing on standard output and no file.
case_arguments_it_cannot_read_are_exit_2_and_write_nothing() {
    local bad=0 args
    while IFS= read -r args; do
        [ -n "$args" ] || continue
        # shellcheck disable=SC2086
        widget -- $args
        [ "$SH_RC" = 2 ] && [ -z "$SH_OUT" ] && contains "$SH_ERR" "usage: sot-fe widget value <text>" || { echo "'$args': $(said)"; bad=1; }
    done <<'ARGS'
value
value one two
progress 3
progress 1 2 3
progress 1 2 --unit GB
series
image
image a.png b.png
image a.png --unit GB
page
page a.html b.html
page a.html --unit GB
page a.html --page b.html
page a.html --data d.json --stdin
image a.png --data d.json
value ok --page
clear --page a.html
clear --stdin
clear now
clear --state done
clear --now fitting
progress 1 2 --value 3
progress 1 2 --of 3
value ok --now
value ok --every
frobnicate 1
--unit nm
value ok --color red
value ok --unit
value ok --state resting
value ok --name ../up
value ok --name ..
value ok --name .hidden
ARGS
    widget --
    [ "$SH_RC" = 2 ] && contains "$SH_ERR" "name a form" || { echo "no form: $(said)"; bad=1; }
    widget -- -h
    [ "$SH_RC" = 0 ] && contains "$SH_OUT$SH_ERR" "sot-fe widget value" || { echo "help: $(said)"; bad=1; }
    [ ! -e "$DIR" ] || { echo "wrote $(ls -a "$DIR")"; bad=1; }
    [ "$bad" = 0 ]
}

# What runs, how far it is, when that was read and how often is said beside every form. A reading is the caller's to give: the file's own time says when
# the command ran. A word that is no number is left out and said; and a job that ends with none of it keeps what it last said.
case_every_form_says_what_runs_and_how_far() {
    local bad=0 form
    facts() { jq -S -c '{now, value, of, read, every}' "$DIR/$1.json" 2>/dev/null; }
    : > "$ROOT/fit.png"; : > "$ROOT/own.html"
    for form in "value ok" "series 1 2" "image $ROOT/fit.png" "page $ROOT/own.html"; do
        # shellcheck disable=SC2086
        widget -- $form --name f --now 'fitting "block" 4' --value 4 --of 12 --read 1798430400.5 --every 60
        quiet && [ "$(facts f)" = '{"every":60,"now":"fitting \"block\" 4","of":12,"read":1798430400.5,"value":4}' ] || { echo "$form: $(said) $(facts f)"; bad=1; }
    done
    widget -- value ok --name a --now fitting; widget -- value ok --name b --value 3; widget -- progress 3 10 --name c
    for form in a b c; do
        [ "$(jq -c 'has("read")' "$DIR/$form.json")" = false ] || { echo "$form: $(facts "$form")"; bad=1; }
    done
    widget -- value ok --name d --every 5
    [ "$(facts d)" = '{"every":5,"now":null,"of":null,"read":null,"value":null}' ] || { echo "d: $(facts d)"; bad=1; }
    widget -- value ok --name e --now fitting --value nan --of 3 --read 5
    [ "$SH_RC" = 0 ] && [ "$SH_ERR" = "widget kept without --value: that takes a finite number." ] && [ "$(facts e)" = '{"every":null,"now":"fitting","of":3,"read":5,"value":null}' ] || { echo "e: $(said) $(facts e)"; bad=1; }
    widget -- image "$ROOT/fit.png" --name g --now "fitting block 5" --value 5 --of 12; widget -- image "$ROOT/fit.png" --name g --state failed
    quiet && [ "$(jq -S -c . "$DIR/g.json")" = '{"file":"fit.png","form":"image","now":"fitting block 5","of":12,"state":"failed","value":5}' ] || { echo "ended: $(said) $(cat "$DIR/g.json")"; bad=1; }
    widget -- value ok --name g --state done --now "all blocks"
    [ "$(jq -c '[.now, .value, .state]' "$DIR/g.json")" = '["all blocks",null,"done"]' ] || { echo "ended with words: $(cat "$DIR/g.json")"; bad=1; }
    [ "$bad" = 0 ]
}

# What a job measured is content, never a reason to end it: a word that is not a finite number in a series is left out, a
# progress with one is not kept, nor is an empty text; each exits 0 with at most one line on standard error. A text is any text,
# `nan` and `inf` included. Table: args | stderr | the file.
case_what_a_job_measured_never_ends_it() {
    local bad=0 row args want_err want
    local q="'"
    local rows=(
        'value ""|widget not kept: the text is empty.|'
        'value nan||{"form":"value","text":"nan"}'
        "progress 5 inf|widget not kept: a progress takes two finite numbers, and ${q}inf${q} is not one.|"
        "progress x 3|widget not kept: a progress takes two finite numbers, and ${q}x${q} is not one.|"
        'progress 1 1e999|widget not kept: a progress takes finite numbers, and a number outside the range of a double is not one.|'
        "series nan inf|widget not kept: a series takes finite numbers, and ${q}nan${q} is not one.|"
        'series 1e999|widget not kept: a series takes finite numbers, and a number outside the range of a double is not one.|'
        "series 1 two 3 -inf|widget kept without 2 word(s) that are not finite numbers (the first is ${q}two${q}).|{\"form\":\"series\",\"points\":[1,3]}"
        'series 1 1e999 2||{"form":"series","points":[1,2]}'
    )
    for row in "${rows[@]}"; do
        args="${row%%|*}"; row="${row#*|}"; want_err="${row%%|*}"; want="${row#*|}"
        rm -rf "$DIR"
        eval "widget -- $args"
        [ "$SH_RC" = 0 ] && [ -z "$SH_OUT" ] && [ "$SH_ERR" = "$want_err" ] && [ "$(file_of main)" = "$want" ] \
            || { echo "$args: $(said) (want $want_err) file=$(file_of main) (want $want)"; bad=1; }
    done
    # Under set -e a job survives them.
    ( set -e; export SOT_WORKSPACE_ROOT="$ROOT"
      "$SOT_FE" widget series 1 nan 2 2>/dev/null
      "$SOT_FE" widget value "" 2>/dev/null
      echo survived ) > "$WORK/errexit" 2>&1
    [ "$(cat "$WORK/errexit")" = survived ] || { echo "a job under set -e ended: $(cat "$WORK/errexit")"; bad=1; }
    [ "$bad" = 0 ]
}

# A series adds its numbers to its file's under the same label and unit, keeping the last 500; another label or unit, another
# form, an ended series, a clear and a file that does not read start a new one; a state alone ends the one there is.
case_a_series_goes_on_until_it_ends() {
    local bad=0 step args want
    local steps=(
        'series 1 2 --unit nm|[1,2]' 'series 3 --unit nm|[1,2,3]' 'series 9 --unit um|[9]' 'series 8|[8]' 'series 7 --label ask|[7]' 'series 6 --label ask --state asks|[7,6]'
        'series 5 --label ask --state idle|[7,6,5]' 'series 4 --label ask|[7,6,5,4]' 'series 7 --label other|[7]'
        'series 6 --label other|[7,6]' 'series --label other --state done|[7,6]' 'series --label other --state failed|[7,6]'
        'series 5 --label other|[5]' 'value x|null' 'series 4|[4]' 'clear|' 'series 3|[3]'
    )
    for step in "${steps[@]}"; do
        args="${step%%|*}"; want="${step#*|}"
        # shellcheck disable=SC2086
        widget -- $args --name s
        quiet && [ "$(points s)" = "$want" ] || { echo "$args: $(said) $(file_of s) want $want"; bad=1; }
    done
    widget -- series --name none --state done
    [ "$SH_RC" = 0 ] && [ "$SH_ERR" = "widget not kept: there is no series of this label and unit to end." ] && [ ! -e "$DIR/none.json" ] || { said; bad=1; }
    printf '{"form":"series","points":[1,2' > "$DIR/s.json"
    widget -- series 2 --name s
    quiet && [ "$(points s)" = "[2]" ] || { echo "broken: $(said) $(file_of s)"; bad=1; }
    printf '{"form":"series","points":[1,null,"x",2]}' > "$DIR/s.json"
    widget -- series 3 --name s
    quiet && [ "$(points s)" = "[1,2,3]" ] || { echo "a job's own file: $(said) $(file_of s)"; bad=1; }
    [ "$bad" = 0 ]
}

# One jq process reads all the numbers, however many there are, and the last 500 are kept, also of those added. A shim in front
# of jq counts the calls that read numbers.
case_many_numbers_cost_one_jq_process() {
    local shim="$WORK/jqshim" count="$WORK/jqcount" nums
    mkdir -p "$shim"; : > "$count"
    cat > "$shim/jq" <<SH
#!/usr/bin/env bash
case "\$*" in *tonumber*) echo call >> "$count" ;; esac
exec "$(command -v jq)" "\$@"
SH
    chmod +x "$shim/jq"
    nums="$(seq 1 550 | tr '\n' ' ')"
    # shellcheck disable=SC2086
    widget PATH="$shim:$PATH" -- series $nums --label many
    quiet && [ "$(wc -l < "$count" | tr -d ' ')" = 1 ] && [ "$(jq -c '.points | [length, .[0], .[-1]]' "$DIR/many.json")" = "[500,51,550]" ] || { said; return 1; }
    widget -- series 551 552 --label many
    quiet && [ "$(jq -c '.points | [length, .[0], .[-1]]' "$DIR/many.json")" = "[500,53,552]" ] || { said; return 1; }
}

# An image is a picture in the project's folder, named from there whatever folder the job runs in; one that is outside, also by a
# link, one that is not there and one that is no picture by its name are not kept.
case_an_image_is_a_file_of_the_project() {
    local bad=0 c path want
    mkdir -p "$ROOT/out/deep" "$ROOT/scripts" "$WORK/far"
    : > "$ROOT/out/fit.png"; : > "$ROOT/a.SVG"; : > "$ROOT/notes.txt"; : > "$WORK/far/x.png"
    ln -s "$WORK/far" "$ROOT/results"; ln -s "$ROOT/out" "$ROOT/inside"
    for c in "../out/fit.png|out/fit.png" "../a.SVG|a.SVG" "$ROOT/out/fit.png|out/fit.png" "../inside/fit.png|out/fit.png" \
             "../results/x.png|" "$WORK/far/x.png|" "../out/none.png|" "../nowhere/fit.png|" "../notes.txt|"; do
        path="${c%%|*}"; want="${c#*|}"
        rm -rf "$DIR"
        SH_OUT="$(cd "$ROOT/scripts" && SOT_WORKSPACE_ROOT="$ROOT" "$SOT_FE" widget image "$path" 2>"$WORK/stderr")"; SH_RC=$?; SH_ERR="$(cat "$WORK/stderr")"
        if [ -n "$want" ]; then
            quiet && [ "$(jq -r .file "$DIR/main.json")" = "$want" ] || { echo "$path: $(said) $(file_of main)"; bad=1; }
        else
            [ "$SH_RC" = 0 ] && [ ! -e "$DIR/main.json" ] && contains "$SH_ERR" "widget not kept: '$path' is not a " || { echo "$path: $(said)"; bad=1; }
        fi
    done
    [ "$bad" = 0 ]
}

# A page is an HTML file of the project's folder, named from there, or the bare name of one of the release's; its name is its own where no
# label says another. Its data is one JSON object, from a file or standard input; with none given, the data its file had
# stays. A size is of no use any more and in no one's way. What cannot be a page, or its data, is not kept, and the widget that was there stands.
case_a_page_keeps_its_data_until_it_is_given_other() {
    local bad=0 c args want
    mkdir "$ROOT/w"; : > "$ROOT/w/run.html"; : > "$ROOT/a.txt"; : > "$WORK/out.html"
    echo '{"loss": [1, 2]}' > "$WORK/one.json"; echo '[1]' > "$WORK/list.json"; printf '{"loss":' > "$WORK/half.json"; : > "$WORK/empty.json"
    local steps=(
        "page $ROOT/w/run.html"'|run|{"form":"page","page":"w/run.html"}'
        "page $ROOT/w/run.html --data $WORK/one.json --size l"'|run|{"data":{"loss":[1,2]},"form":"page","page":"w/run.html"}'
        "page $ROOT/w/run.html --state done"'|run|{"data":{"loss":[1,2]},"form":"page","page":"w/run.html","state":"done"}'
        "page training --data $WORK/one.json --label net"'|net|{"data":{"loss":[1,2]},"form":"page","label":"net","page":"training"}'
    )
    for c in "${steps[@]}"; do
        args="${c%%|*}"; c="${c#*|}"; want="${c#*|}"
        # shellcheck disable=SC2086
        widget -- $args
        quiet && [ "$(file_of "${c%%|*}")" = "$want" ] || { echo "$args: $(said) $(file_of "${c%%|*}")"; bad=1; }
    done
    SH_OUT="$(cd "$WORK" && echo '{"loss": [3]}' | SOT_WORKSPACE_ROOT="$ROOT" "$SOT_FE" widget page "$ROOT/w/run.html" --stdin 2>"$WORK/stderr")"; SH_RC=$?; SH_ERR="$(cat "$WORK/stderr")"
    quiet && [ "$(file_of run)" = '{"data":{"loss":[3]},"form":"page","page":"w/run.html"}' ] || { echo "stdin: $(said) $(file_of run)"; bad=1; }
    want="$(file_of run)"
    for args in "$WORK/out.html" "$ROOT/a.txt" "$ROOT/w/none.html" "../run" "$ROOT/w/run.html --data $WORK/list.json" "$ROOT/w/run.html --data $WORK/half.json" \
                "$ROOT/w/run.html --data $WORK/empty.json" "$ROOT/w/run.html --data $WORK/none.json"; do
        # shellcheck disable=SC2086
        widget -- page $args --name run
        [ "$SH_RC" = 0 ] && [ -z "$SH_OUT" ] && [ "$(printf '%s\n' "$SH_ERR" | wc -l | tr -d ' ')" = 1 ] && contains "$SH_ERR" "widget not kept: " && [ "$(file_of run)" = "$want" ] \
            || { echo "$args: $(said) $(file_of run)"; bad=1; }
    done
    { printf '{"a":"'; head -c 1000100 /dev/zero | tr '\0' x; printf '"}'; } > "$WORK/large.json"
    widget -- page "$ROOT/w/run.html" --data "$WORK/large.json"
    [ "$SH_RC" = 0 ] && contains "$SH_ERR" "larger than 1 MB" && [ "$(file_of run)" = "$want" ] || { echo "large: rc=$SH_RC $SH_ERR"; bad=1; }
    [ "$bad" = 0 ]
}

# Any graphic takes a page beside it, which a card opens, by the rules of a page's own form. A call that names neither the page nor its data
# leaves them as the file had them, so a job writes the graphic often and the page now and then; a series goes on under both. One that names no
# label leaves that too, and only another label begins a widget anew.
case_a_graphic_has_a_page_beside_it() {
    local bad=0 c args want
    : > "$ROOT/mine.html"; : > "$ROOT/fit.png"; echo '{"a": 1}' > "$WORK/one.json"; echo '{"a": 2}' > "$WORK/two.json"; echo '[1]' > "$WORK/list.json"
    local steps=(
        "series 0.9 --name s --page $ROOT/mine.html --data $WORK/one.json"'|s|{"data":{"a":1},"form":"series","page":"mine.html","points":[0.9]}'
        'series 0.8 --name s|s|{"data":{"a":1},"form":"series","page":"mine.html","points":[0.9,0.8]}'
        "series 0.7 --name s --page $ROOT/mine.html --data $WORK/two.json"'|s|{"data":{"a":2},"form":"series","page":"mine.html","points":[0.9,0.8,0.7]}'
        'series 0.6 --name s --page training|s|{"data":{"a":2},"form":"series","page":"training","points":[0.9,0.8,0.7,0.6]}'
        'series --name s --state done|s|{"data":{"a":2},"form":"series","page":"training","points":[0.9,0.8,0.7,0.6],"state":"done"}'
        'progress 3 10 --name p --page training|p|{"form":"progress","of":10,"page":"training","value":3}'
        "image $ROOT/fit.png --name i --page training --data $WORK/one.json"'|i|{"data":{"a":1},"file":"fit.png","form":"image","page":"training"}'
        "value 0.9 --name l --label loss --page $ROOT/mine.html --data $WORK/one.json"'|l|{"data":{"a":1},"form":"value","label":"loss","page":"mine.html","text":"0.9"}'
        'value 0.8 --name l|l|{"data":{"a":1},"form":"value","label":"loss","page":"mine.html","text":"0.8"}'
        "page $ROOT/mine.html --name l --state done"'|l|{"data":{"a":1},"form":"page","label":"loss","page":"mine.html","state":"done"}'
        'value 0.7 --name l --label loss|l|{"data":{"a":1},"form":"value","label":"loss","page":"mine.html","text":"0.7"}'
        "value ok --name v --page training --data $WORK/one.json"'|v|{"data":{"a":1},"form":"value","page":"training","text":"ok"}'
    )
    for c in "${steps[@]}"; do
        args="${c%%|*}"; c="${c#*|}"; want="${c#*|}"
        # shellcheck disable=SC2086
        widget -- $args
        quiet && [ "$(file_of "${c%%|*}")" = "$want" ] || { echo "$args: $(said) $(file_of "${c%%|*}")"; bad=1; }
    done
    want="$(file_of v)"
    for args in "--page $ROOT/none.html" "--page ../run" "--page training --data $WORK/list.json"; do
        # shellcheck disable=SC2086
        widget -- value new --name v $args
        [ "$SH_RC" = 0 ] && contains "$SH_ERR" "widget not kept: " && [ "$(file_of v)" = "$want" ] || { echo "$args: $(said) $(file_of v)"; bad=1; }
    done
    widget -- progress 1 5 --name v --label "another job"
    quiet && [ "$(file_of v)" = '{"form":"progress","label":"another job","of":5,"value":1}' ] || { echo "another job's page: $(said) $(file_of v)"; bad=1; }
    printf '{"form": "series", "poi' > "$DIR/s.json"
    widget -- series 1 --name s --page training --data "$WORK/one.json"
    quiet && [ "$(file_of s)" = '{"data":{"a":1},"form":"series","page":"training","points":[1]}' ] || { echo "over a torn file: $(said) $(file_of s)"; bad=1; }
    [ "$bad" = 0 ]
}

# clear takes one widget away by its name, or every one of the folder, and nothing else there; none there is no error.
case_clear_takes_one_or_all() {
    widget -- clear; quiet || { said; return 1; }
    widget -- value a --name a; widget -- value b --name b; widget -- value c --name c; echo mine > "$DIR/notes.txt"
    widget -- clear --name b
    quiet && [ "$(ls "$DIR")" = "$(printf 'a.json\nc.json\nnotes.txt')" ] || { said; ls "$DIR"; return 1; }
    widget -- clear
    quiet && [ "$(ls "$DIR")" = notes.txt ] || { said; ls "$DIR"; return 1; }
}

# The file is written beside and renamed, so a reader that has it open reads the whole old one; nothing is left beside it.
case_a_write_replaces_the_file_whole() {
    widget -- value first
    exec 4< "$DIR/main.json"
    widget -- value second
    [ "$(jq -r .text <&4)" = first ] && [ "$(jq -r .text "$DIR/main.json")" = second ] && [ "$(ls -A "$DIR")" = "$(printf '.gitignore\nmain.json')" ]
    local rc=$?
    exec 4<&-
    return $rc
}

# A folder that cannot be written is one line that says so, exit 0, and nothing is left behind.
case_a_folder_that_cannot_be_written_is_one_true_line() {
    [ "$(id -u)" != 0 ] || return 2
    chmod a-w "$ROOT"
    widget -- value ok
    [ "$SH_RC" = 0 ] && [ "$SH_ERR" = "widget not kept: could not write $DIR/main.json: Permission denied." ] || { said; return 1; }
    chmod u+w "$ROOT"
    widget -- value ok
    chmod a-w "$DIR"
    widget -- value more
    [ "$SH_RC" = 0 ] && [ "$SH_ERR" = "widget not kept: could not write $DIR/main.json: Permission denied." ] || { said; return 1; }
    widget -- clear
    [ "$SH_RC" = 0 ] && contains "$SH_ERR" "widget not cleared: " && [ "$(printf '%s\n' "$SH_ERR" | wc -l | tr -d ' ')" = 1 ] || { said; return 1; }
    [ "$(jq -r .text "$DIR/main.json")" = ok ]
}

# Native jq.exe writes CRLF: a carriage return left on a number or at the file's end changes nothing.
case_widget_with_native_jq() {
    mkdir "$WORK/windows" || return 1
    cat > "$WORK/windows/jq" <<'SH'
#!/usr/bin/env bash
set -o pipefail
"$REAL_JQ" "$@" | awk '{printf "%s\r\n", $0}'
SH
    chmod +x "$WORK/windows/jq" || return 1
    widget REAL_JQ="$(command -v jq)" PATH="$WORK/windows:$PATH" -- series 1 2.5 --label l
    widget REAL_JQ="$(command -v jq)" PATH="$WORK/windows:$PATH" -- series 3 --label l
    quiet && [ "$(cat "$DIR/l.json")" = '{"form":"series","label":"l","points":[1,2.5,3]}' ] || { said; cat "$DIR/l.json"; return 1; }
}

check "each form is one file"                                                    case_each_form_is_one_file
check "a card shows 40 characters, and a job may wait for its person"          case_a_card_shows_40_characters_and_a_job_may_wait_for_its_person
check "the folder is kept out of git"                                            case_the_folder_is_kept_out_of_git
check "the project is the session's folder or the one it is run in"              case_the_project_is_the_sessions_folder_or_the_one_it_is_run_in
check "free text arrives as typed"                                               case_free_text_arrives_as_typed
check "a name is made of the label"                                              case_a_name_is_made_of_the_label
check "arguments it cannot read are exit 2 and write nothing"                    case_arguments_it_cannot_read_are_exit_2_and_write_nothing
check "what a job measured never ends it"                                        case_what_a_job_measured_never_ends_it
check "every form says what runs and how far"                                     case_every_form_says_what_runs_and_how_far
check "a series goes on until it ends"                                           case_a_series_goes_on_until_it_ends
check "many numbers cost one jq process and the last 500 are kept"               case_many_numbers_cost_one_jq_process
check "an image is a file of the project"                                        case_an_image_is_a_file_of_the_project
check "a page keeps its data until it is given other"                             case_a_page_keeps_its_data_until_it_is_given_other
check "a graphic has a page beside it"                                          case_a_graphic_has_a_page_beside_it
check "clear takes one or all"                                                   case_clear_takes_one_or_all
check "a write replaces the file whole"                                          case_a_write_replaces_the_file_whole
check "a folder that cannot be written is one true line"                         case_a_folder_that_cannot_be_written_is_one_true_line
check "native jq line endings change nothing"                                    case_widget_with_native_jq

echo ""
echo "$PASS passed, $FAIL failed, $SKIP skipped"
[ "$FAIL" -eq 0 ]
