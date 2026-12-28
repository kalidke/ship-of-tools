---
name: widget
description: "Give a job a live widget in the window's Widgets drawer (`Ctrl+w`) and on its wall: a small picture, or a live web page, of how the job is going. Read it before you start a job that runs for more than a few minutes (a training run, a scan, a batch of files), and when a running job has a question for your person. Use it when they say \"make a widget\", \"make a live widget for this run\", \"show this on the wall\", \"put it in Ctrl+w\" or \"/widget\". Not for a finished result (skill `show-result`), and not for a decision that parks the work (skill `decision-page`)."
---

# widget: show how a long job is going, live

Before you start a job that runs for more than a few minutes, give it a widget: a small live picture of how it is going, in the
window's Widgets drawer (`Ctrl+w`: this session's; again: every session's on one wall). Your person has many jobs in many
sessions and looks at that wall to see, in two seconds, which goes well, which is stuck and which needs them. Yours is there or it
is not. Nothing calls them to it, so what they must know now you still say.

Anything a web page can draw can be a widget, so do not settle for a bar. The cells of the plate lighting up as they are read,
with the bad ones in amber; the drift as a path on the stage; the sample at this moment beside the last one; the fit closing in on
the data. Draw the thing itself, not a number about it.

**One line, for the simplest.** A widget is a small JSON file in your project's folder, `.sot-widgets/<name>.json`, that the job
writes again and again, in any language, on any computer that has the folder. `sot-fe widget` writes the same file:

```bash
~/.sot-comm/bin/sot-fe widget progress 3 10 --label epoch     # {"form": "progress", "label": "epoch", "value": 3, "of": 10}
~/.sot-comm/bin/sot-fe widget series 0.91 0.84 --label loss   # {"form": "series", "label": "loss", "points": [0.91, 0.84]}; adds to the line there is
~/.sot-comm/bin/sot-fe widget value "fitting" --label stage   # {"form": "value", "label": "stage", "text": "fitting"}
~/.sot-comm/bin/sot-fe widget image dev/output/fit.png        # {"form": "image", "file": "dev/output/fit.png"}; save the picture first
```

**A ready-made page**, for what many jobs have in common. You send only its data, one JSON object; `references/widgets.md`, beside
this file, says what each takes:

- `training`, size `l`: a network learning, its loss against earlier runs, ahead or behind, the time left, its pictures.
- `computers`, size `m`: the graphics cards of your computers, who holds which, which is free, now and back in time.
- `control`, size `s`: a question to your person, answered by a number on a scale or a choice, with what the number would do shown
  before it is sent. Use it when a running job needs their eye.

```bash
echo '{"epoch": 3, "epochs": 120, "loss": [0.91, 0.62, 0.48]}' | ~/.sot-comm/bin/sot-fe widget page training --stdin --size l --label "Denoiser"
```

A live page, ready-made or your own, shows only for a session on the hub, the computer marked `hub` in `sotd status` (skill `sot-status`);
for a session on another computer the tile says so in words. The four one-line forms work from anywhere, so there use those.

**A page of your own**: one HTML file with everything in it (no library, nothing from the internet, which it cannot reach), and a JSON
file that names it and holds its data. Write the page once; the job then writes only the JSON. This one works as it stands. Save it as
`.sot-widgets/files.html`:

```html
<!doctype html><meta charset="utf-8"><title>Reading the files</title>
<style>
  body { margin: 0; height: 100vh; box-sizing: border-box; padding: 14px 18px; display: flex; flex-direction: column; gap: 6px; overflow: hidden;
    background: radial-gradient(circle at 30% 20%, #14213d, #090e19); color: #eaf0fb; font: 500 15px/1.3 system-ui, sans-serif }
  #what { font-size: 26px; font-weight: 600 } #left { color: #93a1ba } canvas { flex: 1; min-height: 0; margin-top: 6px }
  .large { font-size: 22px } .large #what { font-size: 48px }
</style>
<div id="what">Waiting for the first file</div><div id="left"></div><canvas id="c"></canvas>
<script>
const $ = (id) => document.getElementById(id), c = $('c'), g = c.getContext('2d');
let d = null, lit = 0, frame = 0;                                     // the data as it last came, and how many files are lit
addEventListener('message', ({ data: m, source }) => {
  if (source !== parent) return;                                      // the wall alone is heard
  if ('large' in m) document.body.className = m.large ? 'large' : '';
  if (m.widget) { if (!d || lit > m.widget.done) lit = m.widget.done; d = m.widget; words(); }
  draw();
});
addEventListener('resize', draw);
function words() {
  const bad = d.failed.length, minutes = Math.ceil((d.of - d.done) * d.seconds / 60);
  $('what').textContent = bad ? `${bad} of ${d.done} files could not be read` : `${d.done} of ${d.of} files read`;
  $('what').style.color = bad ? '#ffc06a' : '';
  $('left').textContent = d.done === d.of ? 'that is all of them' : `now ${d.name}, about ${minutes} min left`;
}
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
files = ["plate_$i.tif" for i in 1:240]; failed = Int[]; start = time()
for (i, file) in enumerate(files)
    sleep(0.5); i % 61 == 0 && push!(failed, i)                       # the job's own work, and what went wrong in it
    data = """{"done": $i, "of": $(length(files)), "failed": [$(join(failed, ", "))], "seconds": $((time() - start) / i), "name": "$file"}"""
    ended = i == length(files) ? ", \"state\": \"done\"" : ""
    write(".sot-widgets/files.json", """{"form": "page", "label": "Reading the plates", "page": ".sot-widgets/files.html", "size": "m"$ended, "data": $data}""")
end
```

What the page can count on, and what it owes:

- Its data comes by `message` as `{ widget: <data> }`, whole each time, at its start and within about 5 seconds of a write. So it draws
  everything from that one object and keeps nothing it could not do without: it is ended when its tile goes out of sight or the drawer
  closes, and starts anew when it is back. `{ large: true }` says it is shown alone, as large as the window: show more there.
- It is a closed room: it loads files of your project beside it (a picture, a script, by a relative path), and no address, no storage.
  Written again, it is loaded again.
- `size`: the page of an `s` has about 360 by 200 pixels, of an `m` 720 by 200, of an `l` 720 by 450, and none is lower than 200.
- It can ask your person: `parent.postMessage({ answer: 'gain 300' }, '*')` shows them those words with a button, and only their press
  sends them to you, as a line that starts with `[sot-page]`. The page then gets `{ sent: true }`, or `{ sent: false }` if they said no
  or it did not arrive, with the words as `answer`. While one answer waits for their press no other takes its place, so ask one thing at a time.
- It has the keys when your person presses in it, not by its own `focus()`. `Escape` is never the page's: it gives the keys back to the wall. Give
  the page another way to close or undo what it opens.
- Its script comes to an end each time it runs. All pages of the wall run together, so one that loops for ever stops every session's.

What makes one good:

- It says one true thing in two seconds, in words, large: `behind by 21%`, `3 of 139 files could not be read`, `50 min left`. What is wrong is
  amber, and calm when nothing is.
- Every number has its unit or its words beside it. A number the data does not hold is left out, never made up.
- What moves means something, and stands still when nothing changes. No spinner.
- It is never empty: before the first data it says what it waits for.

**Look at it once yourself**, before you tell your person that it is there: with its first data and with an error in it. Where this computer has
a Chrome, Chromium or Edge (name yours in the last line; one that a test tool fetched, under `~/.cache/puppeteer`, does too), this draws the page with the data its file holds now, here at the size of an `m`:

```bash
(cd .sot-widgets && { echo "<body style='margin:0'><iframe id=f src='files.html' style='border:0;width:100vw;height:100vh'></iframe>
<script>f.onload = () => f.contentWindow.postMessage({ widget: "; jq -c .data files.json; echo "}, '*')</script>"; } > look.html &&
google-chrome --headless --hide-scrollbars --window-size=720,200 --virtual-time-budget=5000 --screenshot="$PWD/look.png" "file://$PWD/look.html")
```

Then read `.sot-widgets/look.png`. Without a browser, and for a ready-made page, say that you have not seen it and ask your person how it looks.

What holds for every widget:

- When the job ends, write it once more with `"state": "done"` or `"failed"` (`--state done`), or take it away (`sot-fe widget clear
  --name epoch`; with no `--name`, every one of the folder). 15 minutes after its last write a widget is drawn dim, after a day not at all.
- A folder shows 8: first those written in the last 15 minutes, then the others, each by name. The name is `--name`, else the label's
  letters and digits; a label with none, such as `σ`, needs a `--name`. Each process keeps a file of its own.
- `sot-fe widget` prints nothing and exits 0 when it was called right, also when nothing was kept (it says why in one line on standard
  error), so call it in the job's loop and go on; exit 2 is a command line it could not read. A `nan` or `inf` is left out of a series. A
  file is at most 1 MiB, data and all.
- In a Windows row the command is `& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe widget progress 3 10`, with numbers and
  one-word labels only; a page is best written as its two files.
