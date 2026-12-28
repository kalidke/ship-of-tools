# Showing how a long job is going

A job that runs for minutes or days can show how it is going as a small picture: a text, a bar, a line of numbers, an
image, or a live web page that draws whatever the job has to show. Such a picture is a *widget*. The job makes one by writing a small file in the folder `.sot-widgets` of its
project's folder; writing the file again updates the widget, and deleting the file takes it away. The session of that
folder shows it while it runs.

The job needs nothing of Ship of Tools to write the file. It may be a script of any language, and it may run on another
computer, such as a compute server, as long as that computer has the project's folder on a shared drive.

## The file

The file `.sot-widgets/epoch.json` is the widget named `epoch`. It holds one JSON object, whose `form` says what is drawn:

```json
{"form": "progress", "label": "epoch", "value": 3, "of": 10}
{"form": "value", "label": "stage", "text": "fitting", "unit": ""}
{"form": "series", "label": "loss", "points": [0.91, 0.84, 0.80], "unit": ""}
{"form": "image", "label": "latest fit", "file": "dev/output/fit.png"}
{"form": "page", "label": "Denoiser", "page": "training", "size": "l", "data": {"epoch": 3, "epochs": 120, "loss": [0.91, 0.62, 0.48]}}
```

- `label` may be left out, and so may `unit`. A `text` may be a number, as in `"text": 0.93`.
- `file` is the path of a PNG, a JPEG or an SVG from the project's folder. A path that leaves the folder is not shown,
  also when it leaves through a link inside the folder.
- Add `"state": "done"` or `"state": "failed"` when the job has ended. A widget with no `state` is of a job that runs.
- A number that is not finite, such as a loss of `NaN`, is left out of a series, whether your language writes it as
  `null` or as `NaN`. A `progress` with one is not shown.
- `page` and its `data` are described under [Live pages](#Live-pages).

Every form may also say how the job stands. The window draws it in one line over the tile, the same on every one, so that the view of all sessions says at a glance what
runs, how far it is and how old that is:

```json
{"form": "series", "label": "loss", "points": [0.91, 0.84], "now": "training network 2", "value": 255, "of": 700, "read": 1798430400, "every": 60}
```

| Member | What it says |
|--------|--------------|
| `now` | what runs, in at most 60 characters |
| `value`, `of` | how far the job is; the time left comes from how they move, so a number that is no progress, such as an accuracy, does not belong here. A `progress` has them already |
| `read` | the second, counted as Unix does, at which the job's own state was read. Without it the time of the file's last write counts, and so it does where `read` is later than that |
| `every` | how many seconds lie between two readings, so that one that has stopped is seen |

A widget of a running job with neither `now` nor `value` says `does not say what runs`.

## One line for the job

In Julia, run in the project's folder:

```julia
mkpath(".sot-widgets")
write(".sot-widgets/epoch.json", """{"form": "progress", "label": "epoch", "value": $epoch, "of": $epochs}""")
write(".sot-widgets/loss.json", """{"form": "series", "label": "loss", "points": [$(join(last(losses, 500), ", "))]}""")
```

In Python:

```python
import json, os
os.makedirs(".sot-widgets", exist_ok=True)
open(".sot-widgets/epoch.json", "w").write(json.dumps({"form": "progress", "label": "epoch", "value": epoch, "of": epochs}))
```

In a shell, with the command that Ship of Tools installs:

```bash
sot-fe widget progress 3 10 --label epoch
sot-fe widget value "fitting" --label stage
sot-fe widget series 0.91 0.84 --label loss
sot-fe widget image dev/output/fit.png --label "latest fit"
sot-fe widget series 0.80 --label loss --now "training network 2" --value 255 --of 700 --every 60
```

The file belongs in the project's folder, the one the session runs in. The Julia and Python lines write in the folder the
script runs in, so a script that runs elsewhere, a subfolder of the project too, names the file by its full path, such as
`/home/me/project/.sot-widgets/epoch.json`. An image's `file` is still its path from the project's folder.

A job may write as often as it likes. For an image, save the picture first and write the widget's file after it: the
picture is read again when that file is written. Two processes that add points to one series lose some of them, so give
each process a file of its own.

## Live pages

A widget of the form `page` is a small web page, live in its tile: the page is written once, and from then on the job writes only its
`data`, one JSON object with whatever the page needs. A text, a bar and a line say a number; a page can draw the plate whose wells are
being read, the path of the drift, or the sample as it is at this moment.

**Ready-made pages** come with Ship of Tools, and take only data. `page` is then a bare name:

| `page` | `size` | What it draws | Its data, at the least |
|--------|--------|---------------|------------------------|
| `training` | `l` | a network learning: the loss, ahead of or behind earlier runs, its pictures | `{"loss": [0.91, 0.62]}` |
| `computers` | `m` | graphics cards, processors and memory of up to 8 computers, now and back in time, and which card is free | `{"samples": [...]}` |
| `control` | `s` | a question of the job, which you answer with a number on a scale or one of a few choices, and what the number would do | `{"question": "...", "from": 0, "to": 1}` |

All that each takes stands in the comment at the top of its file in
[`rust/backend/pages/widgets/ready/`](https://github.com/kalidke/ship-of-tools/tree/main/rust/backend/pages/widgets/ready), beside an
example of its data. A name that is no ready-made page says in its tile which there are.

**A page of your own** is an HTML file of the project's folder, and `page` its path from there, such as `.sot-widgets/files.html`:

- It gets its data as a message, `{widget: <data>}`, when it starts and after each write of the job:
  `addEventListener('message', (e) => { if (e.source === parent && e.data.widget) draw(e.data.widget); })`. The data comes whole each time, and the page is ended when
  its tile goes out of sight or the drawer is closed and starts anew when it is back, so it draws all it shows from that one object. What you typed in it goes with it; under
  the Queue, Help and the home page, and while the job writes, it stays.
- It is a closed room. It loads files of the project by a relative path, such as a script or a picture beside it; it reaches no
  address on the network, keeps nothing, and cannot act in Ship of Tools, see another widget or send it a message. Put into it all it needs.
- `size` says the tile: `s` is one, `m` two wide, `l` two wide and two high; `m` when it is left out. On a wide window the page of an `s`
  has about 360 by 200 pixels.
- What the job does, how far it is and how old that is stand in the line above the page, which the page can neither change nor leave out. It is told the same, as `{status: {now, value, of,
  left, read, every, state, old}}`, where `old` says that nothing was heard for too long.
- It is told `{large: true}` when it is shown alone, and `{large: false}` when it is back among the others.
- It has the keys when you press in it or go to it with `Tab`, and not by a script of its own: one that calls `focus()` while you type in another page hears nothing, and you go on where you were. Then it has every key you press but Ship of Tools' own chords and `Escape`, which always gives the keys back; so a page cannot use `Escape` for
  anything of its own.
- It may ask you something: `parent.postMessage({answer: 'gain 300'}, '*')` shows the words in its tile with a button that names the session. Only your press on
  that button sends them, as a line in the session's agent pane that starts with `[sot-page]`. The button waits a moment after your last press, and says `Read on` until you have
  seen a long answer to its end. The page is then told `{sent: true}`, or `{sent: false}` when you said no or they did not arrive, with the words as `answer`. While one answer
  stands in the tile no other takes its place; those that came meanwhile are told as not sent.
- A page that was changed is loaded again. While you are in it, the new version waits until you leave it, so that what you typed stays, and the tile's foot says so. One that is missing, or that has not loaded after 5 seconds, says so in its tile. Where a page runs already and its file or its folder
  cannot be read any more, the page stays and the tile's foot says why it stands still.
- All pages run together. One whose script never ends stops the others, and the drawer's title says so: close the drawer with `Ctrl+w` and open it again, which starts them all anew,
  and take that widget away.

A session makes one for you when you ask, with words such as `make a live widget for this run`: its skill `widget` says how, with a whole example that works as it stands.

## The Widgets drawer

`Ctrl+w` (`Cmd+w` on macOS) opens the Widgets drawer with the widgets of the session the window shows, side by side. When you
go to another session the drawer shows that one's. Pressed again, `Ctrl+w` shows the widgets of every session, on every
computer the window is connected to, over the whole window; the strip of sessions stays below them. A third press closes
them, and the keys are back in the pane that had them. A change shows within about 5 seconds of the job's write.

Each widget has a tile: a text with its unit, a ring, a line with its last number, a picture or a live page. The line at its top says what the job does:

| The line | What it means |
|----------|---------------|
| `training network 2`, `255 of 700`, `about 6 h left`, with a thin bar below | the job runs, and this is how far it is. In a narrow tile the time left is left out first, then the numbers |
| `no update since 9:11 PM`, in amber, with the day where that is not today (`yesterday`, `Fri`, or past a week the date alone), and with what was last said behind it | the job may run or not: nothing was heard of it for three times its `every` and at least a minute, or for 15 minutes where it says no `every` |
| `done 9:08 PM`, `failed 9:08 PM` | it ended, and what it was |
| `does not say what runs` | the job runs and its file does not say what it does |

The tile's foot has its label, its session's name, what that session does (`working`, `waiting`, `asks you`, `at rest`, in the colors of the session strip), and how old
the widget is: `updated 2 min ago` by the job's own reading, or `written 2 min ago` by its file. In a narrow tile only the color says what the session does, but for `asks you`.

The time left, such as `about 40 min left`, is no guess of the job's. The daemon of the session's computer works it out from
the last moves of the bar that it saw while a window was connected, so it comes after two moves that are at least a minute apart. There is none when the bar goes back, when it stands still for three times its longest recent wait, and when the time is
over and the bar is not full. A job whose steps get slower takes longer than it says.

A session of another computer than the hub has that computer's name behind its own. Over the whole window the tiles are in parts, what needs you first: those that failed, those that stopped updating, those whose session asks you something, those that run, and those that are done.
Small parts stand side by side. In a part they are in the order of the session strip, so a tile stays in its
place while its job runs. The title counts them, such as `1 failed · 1 stopped updating · 2 ask you · 4 running · 3 done`, and of those that ask it counts the sessions. In the drawer they are in the order of their names.

What goes on no more is no tile but a short line under `Earlier`, last: a job that was done an hour ago, and one that says no end and was not written for an hour, or for ten times its `every`. `Enter`
goes to its session, and `Space` shows it large. One that failed stays a tile until it is written again or its file is deleted. Write `done` once: a file that is written
on says a new time at each write, and does not go to `Earlier`.

| Key | What it does |
|-----|--------------|
| the arrows | mark the widget to the right, to the left, below or above |
| `Enter` | go to the marked widget's session, with the keys in its agent pane; for a picture, with the file open in the preview and the keys there. The view of every session is closed for it |
| `Space`, a double click | show the marked widget alone, as large as the drawer or the window, and back |
| `PageDown` / `PageUp`, the mouse wheel | scroll |
| `Escape` | from a widget shown alone or from inside a live page, back to the tiles with the keys; else in the drawer, give the keys to the navigation pane; in the view of every session, close it |

The agents and shells go on under the view of every session as they were. Going to another session or pane closes it; [the Queue](modes.md#the-queue) and Help
opened over it give it back when they close.

A picture and a live page are asked for only while they are in view. One that cannot be shown says why in its place and is tried again
some seconds later. At most 12 pages live at once, those nearest the middle of what you see, and none while the drawer is closed.
The sessions of a computer the window has lost the connection to are left out until it is back.

What is not shown there:

- A live page and a picture of a session on another computer than the hub: the tile says so in words. `Enter` opens the picture in the preview.
- On a Mac, under Wayland, and with a hub older than the window, no web page can be shown in the drawer. The window then draws the texts, bars, lines and
  pictures itself, on every computer, in the same parts, with when each ended or was last updated, but without what runs, what its session does, the ring and the large view, and a live page says that this window cannot show it.

## What is shown, and for how long

Ship of Tools looks at the folders of the sessions that run every 2 seconds, and every 3 while something changes, as long
as a window is connected.

- A folder shows 8 widgets: first those written in the last 15 minutes, by name, then the others, by name. So with more
  than 8 jobs in a folder the same 8 stay while they run; delete the files of those you are done with to see others.
- A widget is as old as its `read` says, else as the last write of its file. A day after the last write it is
  not shown; its file stays, and the next write brings it back. Its age is reckoned by the hub's clock, so where the clock of the computer
  the job runs on, or of the one that keeps the folder, is behind that, a widget says too early that it stopped updating. The counts in the title, and all that the window draws itself, go by the clock of the
  window's computer instead, and so does every age where the hub has an older release.
- A file that cannot be read as JSON, as when the look falls in the middle of a write, leaves the widget as it last was.
  A file that is JSON and none of the five forms is no widget. Neither says anything, so when a widget does not appear,
  check the file with `jq . .sot-widgets/epoch.json`.
- Longer content is cut: a label at 60 characters, a text at 40, a unit at 16, and a series at its last 500 numbers. A
  file larger than 1 MiB is not shown, and that is with a page's data in it.
- A widget's name is its file's name without `.json`, so two files are always two widgets. A file whose name starts with a
  dot is none.
- Of a folder with more than 4,096 files, some are not seen.
- Where many sessions show long series at once, each series shows fewer of its last numbers.

Two more places show them: the [Projects page](modes.md#projects-mode) has one of a session's texts, bars and lines, the first by name of
those written within 15 minutes of the last one written, and a
[page of your own](previews.md#A-session's-widgets-on-a-page) can read them all.

## The command

`sot-fe widget` writes the same file, and needs no window and no running Ship of Tools. In a session it writes in the session's
folder, wherever the job runs; outside one, in the folder you run it in.

- The widget's name is `--name` (letters, digits, `-`, `_` and `.`), or else its label with a `-` for what a name cannot
  have, or else `main`. A label with nothing a name can have, such as `σ`, needs a `--name`.
- `series` adds its numbers to those the file has under the same label and unit, and starts over when that series had
  ended. `--state done` or `--state failed` says how the job ended, for any form; `sot-fe widget series --label loss --state done`
  ends a series and adds nothing.
- `sot-fe widget page <file.html or name> --data data.json --size l` sets a live page, or `--stdin` in place of `--data` with the data on
  standard input. With neither, the page keeps the data and the size its file had. With no `--name` and no `--label` it is named for the page.
- `sot-fe widget clear --name epoch` takes one widget away, and `sot-fe widget clear` every one of the folder.
- It never ends a job that runs it under `set -e` for what the job measured: a `nan` is left out, and where nothing could
  be kept it says why in one line and exits 0. It exits 2, with its usage, only for a command it cannot read.
- The first use makes the folder with a `.gitignore` in it, so git does not list the widgets. For a folder you made
  yourself, run `echo '*' > .sot-widgets/.gitignore`.
