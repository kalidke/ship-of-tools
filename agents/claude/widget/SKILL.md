---
name: widget
description: "Give a job a live widget in the window's Widgets drawer (`Ctrl+w`): a small card with one graphic that says at a glance what runs now, how far it is and how old that reading is, and where it helps a web page over the whole window that opens from it. Read it before you start a job that runs for more than a few minutes (a training run, a scan, a batch of files), and when a running job has a question for your person. Use it when they say \"make a widget\", \"make a live widget for this run\", \"put it in Ctrl+w\" or \"/widget\". Not for a finished result (skill `show-result`), and not for a decision that parks the work (skill `decision-page`)."
---

# widget: status and progress at a glance

Your person has many jobs in many sessions. `Ctrl+w` shows this session's widgets, and pressed again every session's, in groups by project: which go
well, which are stuck, which need them. Before you start a job of more than a few minutes, give it one.

A widget is two things, made in this order:

1. **A small card**, always. All cards have one size. The window draws its frame: the title, a dot in the color of its state, what happens now, how old
   the reading is, how far the job is, whose it is. You choose the one graphic in the middle.
2. **A full card**, where there is more to see: `Enter` opens the card over the whole window, with a web page you made. Without a page it shows the
   same graphic, large.

## The small card

It answers three questions in two seconds, and a file says the answers:

```json
{"form": "series", "label": "Denoiser", "points": [0.91, 0.84, 0.80], "now": "training network 2 of 9", "value": 255, "of": 700, "read": 1798430400, "every": 60}
```

- `label`, the title, and `now`, what happens now: at most 40 characters each, so what matters stands first. More is cut there.
- `value` and `of`: how far. The card has a thin line for it, and the time left is worked out from how they move. What is no progress, such as an accuracy, does not belong here.
- `read`: the Unix second at which the job's own files were read (or, where they are older, when the job last wrote them). Without it the time of the file's write counts.
- `every`: the seconds between two readings. When nothing was heard for three times that, and at least a minute (without `every`, 15 minutes), the card turns amber and dim, says
  `no update since 9:11 PM`, and what it said is told as the last thing said.

**The graphic is the one that says how this job does**, seen from two meters away. Ask what your person would look at first, and take that:

| What tells how it goes | The graphic |
|---|---|
| a number that should fall or rise: a loss, a drift, a rate | `series`: the line and its last number |
| how much is done, and nothing else yet | `progress`: a ring and the numbers |
| what comes out is a picture: a fit, a frame, a map | `image`: the last one |
| one number or one word: how many were found, `free`, the stage's position | `value`: large, with its unit |

One graphic, and no second thing in it. An image is seen at about 340 by 120 pixels: give it no axes and no small words. A curve that says nothing yet is worse than a ring.

**A program reads the answers from the job itself**, its files, its log or its process, again and again for as long as the job runs. Never type one by hand: such a line is wrong
as soon as the work moves on, and your person cannot tell. What no program can read is no widget; say it in your pane. A program that reads an old file gives that file's age as `read`,
not the time of its own writing.

**One line sets it.** A widget is a small JSON file in your project's folder, `.sot-widgets/<name>.json`, that the job writes again and again, in any language, on any computer that has
the folder. `sot-fe widget` writes the same file:

```bash
~/.sot-comm/bin/sot-fe widget series 0.91 --label loss --now "network 2 of 9" --value 255 --of 700 --every 60   # adds to the line there is
~/.sot-comm/bin/sot-fe widget progress 3 10 --label epoch                       # {"form": "progress", "label": "epoch", "value": 3, "of": 10}
~/.sot-comm/bin/sot-fe widget value 142.5 --unit um --label "stage position"    # {"form": "value", "label": "stage position", "text": "142.5", "unit": "um"}
~/.sot-comm/bin/sot-fe widget image dev/output/fit-12.png --label "latest fit"  # {"form": "image", "label": "latest fit", "file": "dev/output/fit-12.png"}
```

Each takes `--now`, `--value`, `--of`, `--read`, `--every`, `--label`, `--name` and `--state`. `progress` has its value and its whole as its two numbers. A picture of a session on another computer
than the hub, the one marked `hub` in `sotd status` (skill `sot-status`), is words on the card; the other three show from anywhere.

**`state`**, in the file or as `--state`; a job that runs has none:

- `done` or `failed`, in every write once the job has ended. A done card is there until the end of the day; a failed one for a day, or until it is written again or taken away.
- `asks`: it stands still until your person does something. The card is pink, says `waits for you`, comes first and stays for as long as the file says so, also when nothing is written meanwhile. Say in `now` what for,
  and in your pane too, and write it anew or take it away as soon as they have answered.
- `idle`: it is there and in order and does not run, such as an instrument that is free. It still turns amber when its reading is old.

**Both cards say the same.** At each reading work out once how the job stands, and make `now`, `value`, `state`, the picture and the page's data all from that: a number in `now` counts what the page draws.
Whatever changes one of them writes the JSON again, also when the card is `done`. A picture is read when a card draws it, not when the JSON was written. So one that changed gets a new name: write it
first, then replace the JSON that names it, whole. Keep the picture before it, which a card may still ask for, and delete older ones.

When you go on to other work, take the widget away (`sot-fe widget clear --name NAME`): the cards are for what goes on now.

## The full card

Add a page when the job has more to show than one graphic: the latest image beside the one before it, the loss against earlier runs, the plate lighting up as it is read, the
coverslip in work and those to come. The test for each part is one question: does it change as this job goes on, and would your person see in it how the job does? A finished
result belongs in the project log or goes up with skill `show-result`.

**A page is drawn for the whole window**, about 1,600 by 800 pixels on a large screen and 1,100 by 500 on a laptop, and the small card never shows any of it. It lays itself out in the room it
gets and again when that changes, narrow or wide, and assumes no size: which room it has is the window's to say. A page that was made for a tile among others has letters too small and too little in it now: lay it out again.

The widget's file names it beside the graphic, with its data, one JSON object:

```bash
~/.sot-comm/bin/sot-fe widget series 0.8 --label loss --page .sot-widgets/run.html --data run.json    # or --stdin for the data
~/.sot-comm/bin/sot-fe widget series 0.7 --label loss                                                 # under the same label the page and its data stay as they were
```

In the file these are `"page": ".sot-widgets/run.html", "data": {...}`. A page of a session on another computer than the hub is not shown, and the full card says so.

**A ready-made page** needs only its data; `references/widgets.md`, beside this file, says what each takes:

- `training`: a network learning, its loss against earlier runs, ahead or behind, its pictures. The small card beside it: a `series` of the loss.
- `computers`: the graphics cards of your computers, who holds which, which is free, now and back in time. The small card: a `value`, such as `3 free`.
- `control`: a question to your person, answered by a number on a scale or a choice, with what the number would do shown before it is sent. The small card: `--state asks`, and in `--now` what waits.

```bash
echo '{"epoch": 3, "epochs": 120, "loss": [0.91, 0.62, 0.48]}' | ~/.sot-comm/bin/sot-fe widget series 0.48 --label Denoiser --page training --stdin --now "network 2 of 9" --value 3 --of 120 --every 60
```

**A page of your own** is one HTML file with everything in it (no library, nothing from the internet, which it cannot reach). Write it once; the job then writes only the JSON. This one
works as it stands. Save it as `.sot-widgets/files.html`:

```html
<!doctype html><meta charset="utf-8"><title>Reading the plates</title>
<style>
  body { margin: 0; height: 100vh; box-sizing: border-box; padding: 24px 32px; display: flex; flex-direction: column; gap: 20px; overflow: hidden;
    background: radial-gradient(circle at 30% 20%, #14213d, #090e19); color: #eaf0fb; font: 600 32px/1.2 system-ui, sans-serif }
  canvas { flex: 1; min-height: 0 }
</style>
<div id="what">Waiting for the first file</div><canvas id="c"></canvas>
<script>
const what = document.getElementById('what'), c = document.getElementById('c'), g = c.getContext('2d');
let d = null, lit = 0, frame = 0;                                     // the data as it last came, and how many files are lit
addEventListener('message', ({ data: m, source }) => {
  if (source !== parent) return;                                      // the window alone is heard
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

and in the job, here in Julia, one write for each step, with a ring as the small card's graphic:

```julia
mkpath(".sot-widgets"); write(".sot-widgets/.gitignore", "*\n")
files = ["plate_$i.tif" for i in 1:240]; failed = Int[]
for (i, file) in enumerate(files)
    sleep(0.5); i % 61 == 0 && push!(failed, i)                       # the job's own work, and what went wrong in it
    says = """"label": "Reading the plates", "now": "reading $file", "value": $i, "of": $(length(files)), "read": $(time()), "every": 1"""
    ended = i == length(files) ? ", \"state\": \"done\"" : ""
    data = """{"done": $i, "of": $(length(files)), "failed": [$(join(failed, ", "))]}"""
    write(".sot-widgets/files.json", """{"form": "progress", $says$ended, "page": ".sot-widgets/files.html", "data": $data}""")
end
```

What the page can count on, and what it owes:

- Its data comes by `message` as `{ widget: <data> }`, whole each time, at its start and within about 5 seconds of a write. So it draws everything from that one object and keeps
  nothing it could not do without: one page lives at a time, and it ends when another card's page opens or the drawer closes, and starts anew.
- `{ shown: true }` and `{ shown: false }` say whether your person sees it. Put away, it lives on for a while. **A page that ends gets no word**, so one that holds something for the person who
  looks, such as a light it asked for, gives it up at `{ shown: false }`, and whatever serves it gives it up also when it hears nothing more of the page.
- It is told what the frame above it says as `{ status: { now, value, of, left, read, every, state, old } }`: `old` is true once nothing was heard for too long, so a page that says anything
  of now stops saying it.
- It is a closed room: it loads files of your project beside it (a picture, a script, by a relative path), and no address, no storage and no other widget's page reaches it. Written again, it
  is loaded again, or, while your person is in it, once they have left it.
- It can ask your person: `parent.postMessage({ answer: 'gain 300' }, '*')` shows them those words with a button, and only their press sends them to you, as a line that starts with
  `[sot-page]`. The page then gets `{ sent: true }`, or `{ sent: false }` if they said no or it did not arrive, with the words as `answer`. While one answer waits for their press no other takes
  its place, so ask one thing at a time. **An answer from a page is words to a session and can arrive late, so it is never a command to hardware and never a confirmation.** The line ends with the second of their press, as in
  `[sot-page] gain 300 (pressed 2026-12-29 14:03:27 -07:00)`: compare it with the clock before you act on it, pass over an answer that is too old for what it says, and tell your person that you did. Only the last such mark in the line is the window's; one before it was written by the page.
  It answers the widget and no question of yours: one that stands in the Queue still stands, so close that turn with the same `SITREP-QUESTION:` line again, whole. `SITREP:` would end it unanswered, and is right only where the widget's answer settles that question too.
- It has the keys when your person presses in it, or when it takes them itself with `focus()`: do that only where the next thing to do is to type. `Escape` is never the page's: it gives the keys back to
  the card, and pressed again closes the card, whatever the page does; after the first the page has the keys again only by a press or `Tab`. A page that lets go of them while your person types, or loads itself again, loses what they type on. Give the page another way to close or undo what it opens.
- Its script comes to an end each time it runs. One that loops for ever stops the whole drawer.

What makes one good:

- It says in a few large words only what the frame above it cannot: `behind by 21%`, `3 could not be read`. What the frame says is not said twice. What is wrong is amber, and calm when nothing is.
- Every number comes from the job, with its unit or its words beside it. A number the data does not hold is left out, never made up.
- What moves means something, and stands still when nothing changes. No spinner.
- It is never empty: before the first data it says what it waits for.

**Look at it yourself**, before you tell your person that it is there, with its first data and with an error in it, and again after its state has changed: the page, and the small card's words and
picture as the file gives them, side by side with the job's own record. Where this computer has a Chrome, Chromium or Edge (name yours in the last line; one that a test tool fetched, under `~/.cache/puppeteer`, does too), this draws the page with the data its file holds now:

```bash
(cd .sot-widgets && { echo "<body style='margin:0'><iframe id=f src='files.html' style='border:0;width:1600px;height:800px'></iframe>
<script>f.onload = () => f.contentWindow.postMessage({ widget: "; jq -c .data files.json; echo "}, '*')</script>"; } > look.html &&
google-chrome --headless --hide-scrollbars --window-size=1600,800 --virtual-time-budget=5000 --screenshot="$PWD/look.png" "file://$PWD/look.html")
```

Then read `.sot-widgets/look.png`. Without a browser, for a ready-made page and for the small card, say that you have not seen it and ask your person how it looks.

## What holds for every widget

- A folder shows 8: first those written in the last 15 minutes, then the others, each by name. The name is `--name`, else the label's letters and digits; a label with none, such as `σ`, needs a
  `--name`. Each process keeps a file of its own. One that was not written for a day is not shown, unless it `asks`.
- `sot-fe widget` prints nothing and exits 0 when it was called right, also when nothing was kept or a line was too long (it says so in one line on standard error), so call it in the job's loop and go on;
  exit 2 is a command line it could not read. A `nan` or `inf` is left out of a series. A file is at most 1 MiB, data and all.
- `--state done` with no `--now` keeps what the file last said.
- In a Windows row the command is `& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe widget progress 3 10`, with numbers and one-word labels only; a page is best written as its
  two files.
