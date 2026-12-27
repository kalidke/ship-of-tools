# Showing how a long job is going

A job that runs for minutes or days can show how it is going as a small picture: a text, a bar, a line of numbers or an
image. Such a picture is a *widget*. The job makes one by writing a small file in the folder `.sot-widgets` of its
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
```

- `label` may be left out, and so may `unit`. A `text` may be a number, as in `"text": 0.93`.
- `file` is the path of a PNG, a JPEG or an SVG from the project's folder. A path that leaves the folder is not shown,
  also when it leaves through a link inside the folder.
- Add `"state": "done"` or `"state": "failed"` when the job has ended. A widget with no `state` is of a job that runs.
- A number that is not finite, such as a loss of `NaN`, is left out of a series, whether your language writes it as
  `null` or as `NaN`. A `progress` with one is not shown.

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
```

The file belongs in the project's folder, the one the session runs in. The Julia and Python lines write in the folder the
script runs in, so a script that runs elsewhere, a subfolder of the project too, names the file by its full path, such as
`/home/me/project/.sot-widgets/epoch.json`. An image's `file` is still its path from the project's folder.

A job may write as often as it likes. For an image, save the picture first and write the widget's file after it: the
picture is read again when that file is written. Two processes that add points to one series lose some of them, so give
each process a file of its own.

## The Widgets drawer

`Ctrl+w` (`Cmd+w` on macOS) opens the Widgets drawer with the widgets of the session the window shows, side by side. When you
go to another session the drawer shows that one's. Pressed again, `Ctrl+w` shows the widgets of every session, on every
computer the window is connected to, over the whole window; the strip of sessions stays below them. A third press closes
them, and the keys are back in the pane that had them. A change shows within about 3 seconds of the job's write.

Each widget has a tile with its label: a text with its unit, a bar with `3 of 10`, a line with its last number, or a picture.
One that is done has a check mark, and one that failed is red and says so.

Under the bar of a job that runs stands about how long it has left, such as `about 40 min left`. The window works it out from
the last moves of the bar that it saw, so it comes after two moves that are at least a minute apart, and starts anew when you
open the window again. It says none when the bar goes back, when it stands still for three times its longest recent wait, and when the time is
over and the bar is not full. A job whose steps get slower takes longer than it says.

Over the whole window a tile also has its session's name, its computer's name where that is not the hub, and how long ago it
was written. The tiles are in up to four parts: those that failed, those that run, those that are done, and last, dim, those that
were not written for 15 minutes and say neither. In a part they are in the order of the session strip, so a tile stays in its
place while its job runs. The title counts them.

| Key | What it does |
|-----|--------------|
| the arrows | mark the widget to the right, to the left, below or above |
| `Enter` | go to the marked widget's session, with the keys in its agent pane; for a picture, with the file open in the preview and the keys there. The view of every session is closed for it |
| `PageDown` / `PageUp`, the mouse wheel | scroll |
| `Escape` | in the drawer, give the keys to the navigation pane; in the view of every session, close it |

The agents and shells go on under the view of every session as they were. Going to another session or pane closes it; [the Queue](modes.md#the-queue) and Help
opened over it give it back when they close.

A picture is asked for only while it is in view in the drawer. One that is missing, cannot be decoded or does not come
within 10 seconds says so in its place and is tried again 10 seconds later; a file caught in the middle of a write leaves the picture that was there.
The sessions of a computer the window has lost the connection to are left out until it is back.

## What is shown, and for how long

Ship of Tools looks at the folders of the sessions that run every 2 seconds, and every 3 while something changes, as long
as a window is connected.

- A folder shows 8 widgets: first those written in the last 15 minutes, by name, then the others, by name. So with more
  than 8 jobs in a folder the same 8 stay while they run; delete the files of those you are done with to see others.
- A widget is as old as the last write of its file. After 15 minutes without a write it is drawn dim. After a day it is
  not shown; its file stays, and the next write brings it back. The time is that of the computer that keeps the folder,
  so where its clock is more than 15 minutes behind yours, a widget is dim while its job runs.
- A file that cannot be read as JSON, as when the look falls in the middle of a write, leaves the widget as it last was.
  A file that is JSON and none of the four forms is no widget. Neither says anything, so when a widget does not appear,
  check the file with `jq . .sot-widgets/epoch.json`.
- Longer content is cut: a label at 60 characters, a text at 40, a unit at 16, and a series at its last 500 numbers. A
  file larger than 1 MiB is not shown.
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
- `sot-fe widget clear --name epoch` takes one widget away, and `sot-fe widget clear` every one of the folder.
- It never ends a job that runs it under `set -e` for what the job measured: a `nan` is left out, and where nothing could
  be kept it says why in one line and exits 0. It exits 2, with its usage, only for a command it cannot read.
- The first use makes the folder with a `.gitignore` in it, so git does not list the widgets. For a folder you made
  yourself, run `echo '*' > .sot-widgets/.gitignore`.
