---
name: widget
description: "Give a job a live widget in the window's Widgets drawer (`Ctrl+w`) and on its wall: a small picture, or a live web page, that says at a glance what runs now, how far it is and how old that reading is. Read it before you start a job that runs for more than a few minutes (a training run, a scan, a batch of files), and when a running job has a question for your person. Use it when they say \"make a widget\", \"make a live widget for this run\", \"show this on the wall\", \"put it in Ctrl+w\" or \"/widget\". Not for a finished result (skill `show-result`), and not for a decision that parks the work (skill `decision-page`)."
---

# widget: status and progress at a glance

A widget answers three questions in two seconds. Your file says them, and the window draws them over every tile, in one line at the same place:

1. **What runs now**, or that nothing runs, that it is stuck, or that it waits for your person.
2. **How far it is**: so many of so many, and about how long it has left.
3. **How old this reading is.**

```json
{"form": "page", "label": "Nine networks", "now": "training network 2, 4Pi learned", "value": 255, "of": 700, "read": 1798430400, "every": 60, "page": "...", "data": {}}
```

`now`: what runs, in at most 60 characters; it has the room first, so put what matters at its start. `value`, `of`: how far; the time left is worked out from
how they move. `read`: the Unix second, not the millisecond, at which the job's own files were read (or, where they are older, when the job last wrote them). `every`: how many seconds
lie between two readings. The line then reads `training network 2, 4Pi learned   255 of 700   about 6 h left`, and `updated just now` stands below. When
nothing was heard for three times `every`, and at least a minute (without `every`, 15 minutes), it says `no update since 9:11 PM` in amber instead, with no time left.
A widget that gives neither `now` nor `value` reads `does not say what runs`. All forms take them.

**A program reads the answers from the job itself**, its files, its log or its process, again and again for as long as the job runs. Never
type one by hand: such a line is wrong as soon as the work moves on, and your person cannot tell. What no program can read is no widget; say it
in your pane. A program that reads an old file gives that file's age as `read`, not the time of its own writing.

**Then pictures and plots, as many as help, of the task that goes on now.** They are what makes a widget worth looking at: the latest image
the job made beside the one before it, the loss so far against the last run, the cells of the plate lighting up as they are read, the drift found up
to this frame, the coverslip in work and those to come. The test for each is one question: does it change as this job goes on, and would your
person see in it how the job does? One that does not, however beautiful (a finished result, a design to turn, a comparison from yesterday), belongs in the
project log or goes up with skill `show-result`. When the session takes up another task, its widget shows that one.

**When the job ends**, write `"state": "done"` or `"failed"` once: the line says `done 9:08 PM`, or `failed` in red. An hour later a done one is a line under
`Earlier`; a failed one stays until it is written again or taken away. When you go on to other work, take the widget away
(`sot-fe widget clear --name NAME`): the wall is for what goes on now.

Your person has many jobs in many sessions and looks at the wall (`Ctrl+w`: this session's; again: every session's) to see which goes well,
which is stuck and which needs them. Before you start a job of more than a few minutes, give it one.

**One line, for the simplest.** A widget is a small JSON file in your project's folder, `.sot-widgets/<name>.json`, that the job
writes again and again, in any language, on any computer that has the folder. `sot-fe widget` writes the same file:

```bash
~/.sot-comm/bin/sot-fe widget progress 3 10 --label epoch     # {"form": "progress", "label": "epoch", "value": 3, "of": 10}
~/.sot-comm/bin/sot-fe widget series 0.91 0.84 --label loss   # {"form": "series", "label": "loss", "points": [0.91, 0.84]}; adds to the line there is
~/.sot-comm/bin/sot-fe widget value "fitting" --label stage   # {"form": "value", "label": "stage", "text": "fitting"}
~/.sot-comm/bin/sot-fe widget image dev/output/fit.png        # {"form": "image", "file": "dev/output/fit.png"}; save the picture first
~/.sot-comm/bin/sot-fe widget series 0.91 --label loss --now "network 2 of 9" --value 255 --of 700 --every 60
```

Each takes `--now`, `--value`, `--of`, `--read` and `--every`; without a `--read` the time of the call counts. `progress` has its value and
its whole as its two numbers.

**A ready-made page**, for what many jobs have in common. You send only its data, one JSON object; `references/widgets.md`, beside
this file, says what each takes:

- `training`, size `l`: a network learning, its loss against earlier runs, ahead or behind, its pictures.
- `computers`, size `m`: the graphics cards of your computers, who holds which, which is free, now and back in time.
- `control`, size `s`: a question to your person, answered by a number on a scale or a choice, with what the number would do shown
  before it is sent. Use it when a running job needs their eye.

```bash
echo '{"epoch": 3, "epochs": 120, "loss": [0.91, 0.62, 0.48]}' | ~/.sot-comm/bin/sot-fe widget page training --stdin --size l --label "Denoiser" --now "network 2 of 9" --every 60
```

A live page, ready-made or your own, shows only for a session on the hub, the computer marked `hub` in `sotd status` (skill `sot-status`);
for a session on another computer the tile says so in words. The four one-line forms work from anywhere, so there use those.

**A page of your own** is the picture of the task that goes on, below the line that says the three answers: one HTML file with everything
in it (no library, nothing from the internet, which it cannot reach), and a JSON file that names it and holds its data. Write the page once; the job then writes only the JSON. This one works as it stands. Save it as
`.sot-widgets/files.html`:

```html
<!doctype html><meta charset="utf-8"><title>Reading the plates</title>
<style>
  body { margin: 0; height: 100vh; box-sizing: border-box; padding: 12px 16px; display: flex; flex-direction: column; gap: 10px; overflow: hidden;
    background: radial-gradient(circle at 30% 20%, #14213d, #090e19); color: #eaf0fb; font: 600 20px/1.2 system-ui, sans-serif }
  body.large { font-size: 40px } canvas { flex: 1; min-height: 0 }
</style>
<div id="what">Waiting for the first file</div><canvas id="c"></canvas>
<script>
const what = document.getElementById('what'), c = document.getElementById('c'), g = c.getContext('2d');
let d = null, lit = 0, frame = 0;                                     // the data as it last came, and how many files are lit
addEventListener('message', ({ data: m, source }) => {
  if (source !== parent) return;                                      // the wall alone is heard
  if ('large' in m) document.body.className = m.large ? 'large' : '';
  if (m.widget) {
    if (!d || lit > m.widget.done) lit = m.widget.done;
    d = m.widget;
    what.textContent = d.failed.length ? `${d.failed.length} could not be read` : 'every file read so far is good';
    what.style.color = d.failed.length ? '#ffc06a' : '';
  }
  draw();
});
addEventListener('resize', draw);
function draw() {                                                     // a cell for each file; new ones light up, and then all stands still
  const w = c.clientWidth, h = c.clientHeight; if (!d || !w || !h) return;
  c.width = w * devicePixelRatio; c.height = h * devicePixelRatio; g.scale(devicePixelRatio, devicePixelRatio);
  let across = Math.ceil(Math.sqrt(d.of * w / h)); while (Math.ceil(d.of / across) * w / across > h) across++;
  const size = w / across;
  for (let i = 0; i < d.of; i++) {
    const on = Math.min(1, Math.max(0, lit - i)), hue = 215 - 40 * i / d.of;
    g.fillStyle = !on ? '#1b253b' : d.failed.includes(i + 1) ? '#ffc06a' : `hsl(${hue} 85% ${on * 25 + 35}%)`;
    g.fillRect(i % across * size + 1, Math.floor(i / across) * size + 1, size - 2, size - 2);
  }
  cancelAnimationFrame(frame);
  if (lit < d.done) { lit = Math.min(d.done, lit + 0.2 + (d.done - lit) / 20); frame = requestAnimationFrame(draw); }
}
</script>
```

and in the job, here in Julia, one write for each step:

```julia
mkpath(".sot-widgets"); write(".sot-widgets/.gitignore", "*\n")
files = ["plate_$i.tif" for i in 1:240]; failed = Int[]
for (i, file) in enumerate(files)
    sleep(0.5); i % 61 == 0 && push!(failed, i)                       # the job's own work, and what went wrong in it
    says = """"label": "Reading the plates", "now": "reading $file", "value": $i, "of": $(length(files)), "read": $(time()), "every": 1"""
    ended = i == length(files) ? ", \"state\": \"done\"" : ""
    data = """{"done": $i, "of": $(length(files)), "failed": [$(join(failed, ", "))]}"""
    write(".sot-widgets/files.json", """{"form": "page", $says$ended, "page": ".sot-widgets/files.html", "size": "m", "data": $data}""")
end
```

What the page can count on, and what it owes:

- Its data comes by `message` as `{ widget: <data> }`, whole each time, at its start and within about 5 seconds of a write. So it draws
  everything from that one object and keeps nothing it could not do without: it is ended when its tile goes out of sight or the drawer
  closes, and starts anew when it is back. `{ large: true }` says it is shown alone, as large as the window: show more there.
- It is told what the line above it says, too, as `{ status: { now, value, of, left, read, every, state, old } }`: `old` is true once nothing was heard for too long, so
  a page that says anything of now stops saying it.
- It is a closed room: it loads files of your project beside it (a picture, a script, by a relative path), and no address, no storage, and no other widget's
  page reaches it. Written again, it is loaded again, or, while your person is in it, once they have left it.
- `size`: the page of an `s` has about 360 by 200 pixels, of an `m` 720 by 200, of an `l` 720 by 480, and none is lower than 200.
- It can ask your person: `parent.postMessage({ answer: 'gain 300' }, '*')` shows them those words with a button, and only their press
  sends them to you, as a line that starts with `[sot-page]`. The page then gets `{ sent: true }`, or `{ sent: false }` if they said no
  or it did not arrive, with the words as `answer`. While one answer waits for their press no other takes its place, so ask one thing at a time.
- It has the keys when your person presses in it, not by its own `focus()`. `Escape` is never the page's: it gives the keys back to the wall. Give
  the page another way to close or undo what it opens.
- Its script comes to an end each time it runs. All pages of the wall run together, so one that loops for ever stops every session's.

What makes one good:

- It is a picture of the task that goes on, and says in a few large words only what the line above cannot: `behind by 21%`, `3 could not be read`. What the line says
  is not said twice. What is wrong is amber, and calm when nothing is.
- Every number comes from the job, with its unit or its words beside it. A number the data does not hold is left out, never made up.
- What moves means something, and stands still when nothing changes. No spinner.
- It is never empty: before the first data it says what it waits for.

**Look at it once yourself**, before you tell your person that it is there: with its first data and with an error in it. Then compare
its words, and those of the file, with the job. Where this computer has
a Chrome, Chromium or Edge (name yours in the last line; one that a test tool fetched, under `~/.cache/puppeteer`, does too), this draws the page with the data its file holds now, here at the size of an `m`:

```bash
(cd .sot-widgets && { echo "<body style='margin:0'><iframe id=f src='files.html' style='border:0;width:720px;height:200px'></iframe>
<script>f.onload = () => f.contentWindow.postMessage({ widget: "; jq -c .data files.json; echo "}, '*')</script>"; } > look.html &&
google-chrome --headless --hide-scrollbars --window-size=720,300 --virtual-time-budget=5000 --screenshot="$PWD/look.png" "file://$PWD/look.html")
```

Then read `.sot-widgets/look.png`. Without a browser, and for a ready-made page, say that you have not seen it and ask your person how it looks.

What holds for every widget:

- When the job ends, write it once more with `"state": "done"` or `"failed"` (`--state done`; with no `--now` it keeps what the file last said), or take it away
  (`sot-fe widget clear --name epoch`; with no `--name`, every one of the folder). One that was not written for an hour is a line under `Earlier`, after a day nothing.
- A folder shows 8: first those written in the last 15 minutes, then the others, each by name. The name is `--name`, else the label's
  letters and digits; a label with none, such as `σ`, needs a `--name`. Each process keeps a file of its own.
- `sot-fe widget` prints nothing and exits 0 when it was called right, also when nothing was kept (it says why in one line on standard
  error), so call it in the job's loop and go on; exit 2 is a command line it could not read. A `nan` or `inf` is left out of a series. A
  file is at most 1 MiB, data and all.
- In a Windows row the command is `& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe widget progress 3 10`, with numbers and
  one-word labels only; a page is best written as its two files.
