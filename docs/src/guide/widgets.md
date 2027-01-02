# Showing how a long job is going

A job that runs for minutes or days can show how it is going on a small card: one graphic, such as a line of numbers, a ring, a picture or a large number, in a frame that says what
happens now, how far the job is and how old that is. Such a card is a *widget*. A widget may also have a web page that draws whatever the job has to show, which opens from the card over the
whole window. The job makes a widget by writing a small file in the folder `.sot-widgets` of its project's folder; writing the file again updates it, and deleting the file takes it away.
The session of that folder shows it while it runs.

The job needs nothing of Ship of Tools to write the file. It may be a script of any language, and it may run on another
computer, such as a compute server, as long as that computer has the project's folder on a shared drive.

A session makes one for you when you ask, with words such as `make a live widget for this run`: its skill `widget` says how, with a whole example that works as it stands.

## The file

The file `.sot-widgets/epoch.json` is the widget named `epoch`. It holds one JSON object, whose `form` says which graphic the card has:

```json
{"form": "progress", "label": "epoch", "value": 3, "of": 10}
{"form": "value", "label": "stage position", "text": "142.5", "unit": "um"}
{"form": "series", "label": "loss", "points": [0.91, 0.84, 0.80], "unit": ""}
{"form": "image", "label": "latest fit", "file": "dev/output/fit-12.png"}
```

- `label` is the card's title. It may be left out, and so may `unit`. A `text` may be a number, as in `"text": 0.93`.
- `file` is the path of a PNG, a JPEG or an SVG from the project's folder. A path that leaves the folder is not shown,
  also when it leaves through a link inside the folder.
- A number that is not finite, such as a loss of `NaN`, is left out of a series, whether your language writes it as
  `null` or as `NaN`. A `progress` with one is not shown.

Every form may also say how the job stands. The card's frame shows it, the same on every card, so that the view of all sessions says at a glance what runs, how far it is and how old that is:

```json
{"form": "series", "label": "loss", "points": [0.91, 0.84], "now": "training network 2", "value": 255, "of": 700, "read": 1798430400, "every": 60}
```

| Member | What it says |
|--------|--------------|
| `now` | what happens now. A small card shows 40 characters of it, and as many of the label |
| `value`, `of` | how far the job is; the time left comes from how they move, so a number that is no progress, such as an accuracy, does not belong here. A `progress` has them already |
| `read` | the second, counted as Unix does, at which the job's own state was read. Without it the time of the file's last write counts, and so it does where `read` is later than that |
| `every` | how many seconds lie between two readings, so that one that has stopped is seen |
| `state` | nothing for a job that runs, else one of the four below |
| `page`, `data` | the web page that opens from the card, and what it draws ([The full card](#The-full-card)) |

A `state` is:

- `done` or `failed`, once the job has ended;
- `asks`, when the job waits for you;
- `idle`, for a thing that is there and in order and does not run, such as an instrument that is free.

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
sot-fe widget value 142.5 --unit um --label "stage position"
sot-fe widget series 0.91 0.84 --label loss
sot-fe widget image dev/output/fit-12.png --label "latest fit"
sot-fe widget series 0.80 --label loss --now "training network 2" --value 255 --of 700 --every 60
```

The file belongs in the project's folder, the one the session runs in. The Julia and Python lines write in the folder the
script runs in, so a script that runs elsewhere, a subfolder of the project too, names the file by its full path, such as
`/home/me/project/.sot-widgets/epoch.json`. An image's `file` is still its path from the project's folder.

A job may write as often as it likes. The picture of an image is read when a card draws it, which can be long after the
widget's file was written, so under an old name a new picture can stand beside old words. Save a picture that changed under a new name, then write
the widget's file that names it, also when the job has ended. Keep the picture before it, which a card may still ask for, and delete older
ones. Two processes that add points to one series lose some of them, so give each process a file of its own.

## The Widgets drawer

`Ctrl+w` (`Cmd+w` on macOS) opens the Widgets drawer with the cards of the session the window shows, side by side, as high as one row of them; more scroll. The drawer is
that session's, as [the other drawers](interface.md#The-bottom-drawer) are: another session has it open only if you opened it there. Pressed again, `Ctrl+w` shows the cards of every session, on every
computer the window is connected to, over the whole window; the strip of sessions stays below them. A third press closes
them and the drawer, and the keys are back in the pane that had them. A change shows within about 5 seconds of the job's write.

Every card has the same size. Its frame says:

| On the card | What it says |
|-------------|--------------|
| at the top | a dot in the color of its state, the title, and below it what happens now |
| in the middle | the graphic: a line with its last number, a ring with how much is done, a picture, or a large number or word |
| at the foot, left | in the view of every session, whose it is, with the computer's name where that is not the hub |
| at the foot, right | how old the reading is, or what is the matter |
| the thin line at the bottom | how far the job is, where the ring does not say so already |

And its color says which need you:

| Color | At the foot | What it means |
|-------|-------------|---------------|
| none, a blue dot | `2 min ago` | the job runs |
| red | `failed 9:08 PM` | it failed. The card stays for a day, or until the file is written again or deleted |
| pink | `waits for you` | the job waits for you, or it goes on and its session asks you something. The card of a job that waits stays for as long as its file says so |
| amber, the graphic dim | `no update since 9:11 PM` | the job may run or not: nothing was heard of it for three times its `every` and at least a minute, or for 15 minutes where it says no `every`. What it said is told as the last thing said |
| none, a gray dot | `idle` | it is there and in order, and does not run |
| green, the card dim | `done 9:08 PM` | it ended. The card is there until the end of that day |

One that says neither what happens now nor how far it is reads `does not say what runs`. A widget that waits for you never turns amber, since its job may say nothing until you come.

In the view of every session the cards stand in groups, one for each project of the [shared workspace](shared-workspace.md) that a session is in: the shown session's first, the others by name, and
last `No project`. A session of the hub that is in no project stands under the one its folder belongs to, and `suggested` says that this is a guess. An instrument or another node a session was placed in has a group in the same way. Without a shared workspace there
are no groups. In a group, and in the drawer, a card stands by the name of its session and then its own, so it keeps its place whatever happens to it. The
line at the top of the window counts what needs you, such as `1 failed · 1 waits for you · 2 stopped updating · 5 running · 1 idle · 1 done`.

| Key | What it does |
|-----|--------------|
| the arrows | mark the card to the right, to the left, below or above; on a full card, Left and Right open the one before and the next |
| `Enter`, a double click | open the marked card over the whole window; on a full card, go to its session, with the keys in its agent pane, or for a picture with the file open in the preview |
| `Escape` | one step back: from a page that has the keys to its card, from the full card to the small ones; then in the drawer give the keys to the navigation pane, and in the view of every session close it, which leaves the session's own drawer |
| `PageDown` / `PageUp`, the mouse wheel | scroll |

The agents and shells go on under the cards as they were. Going to another session closes the view of every session, and that session shows its own drawer as you left it; going to another pane closes it too. [The Queue](modes.md#the-queue) and Help
opened over the view give it back when they close.

## The full card

`Enter` on a card opens it over the whole window. Its top says all the file says: the title, whose it is and what that session does (`working`, `waiting`, `waits for you`, `at rest`), what happens now, how far it is, and the time
left, such as `about 40 min left`. Below stands the web page of the widget, or the card's own graphic, large, where it has none.

The time left is no guess of the job's. The daemon of the session's computer works it out from
the last moves of the value that it saw while a window was connected, so it comes after two moves that are at least a minute apart. There is none when the value goes back, when it stands still for three times its longest recent wait, and when the time is
over and the job is not. A job whose steps get slower takes longer than it says.

A page is named in the widget's file beside the graphic, and gets the file's `data`, one JSON object with whatever the page needs. It is written once, and from then on the job writes only the data:

```json
{"form": "series", "label": "Denoiser", "points": [0.91, 0.62, 0.48], "page": "training", "data": {"epoch": 3, "epochs": 120, "loss": [0.91, 0.62, 0.48]}}
```

```bash
sot-fe widget series 0.48 --label Denoiser --page training --data data.json
```

A widget may also have a page and no graphic, `"form": "page"`; its small card then shows how far the job is, or what happens now.

**Ready-made pages** come with Ship of Tools, and take only data. `page` is then a bare name:

| `page` | What it draws | Its data, at the least |
|--------|---------------|------------------------|
| `training` | a network learning: the loss, ahead of or behind earlier runs, its pictures | `{"loss": [0.91, 0.62]}` |
| `computers` | graphics cards, processors and memory of up to 8 computers, now and back in time, and which card is free | `{"samples": [...]}` |
| `control` | a question of the job, which you answer with a number on a scale or one of a few choices, and what the number would do | `{"question": "...", "from": 0, "to": 1}` |

All that each takes stands in the comment at the top of its file in
[`rust/backend/pages/widgets/ready/`](https://github.com/kalidke/ship-of-tools/tree/main/rust/backend/pages/widgets/ready), beside an
example of its data. A name that is no ready-made page says on its card which there are.

**A page of your own** is an HTML file of the project's folder, and `page` its path from there, such as `.sot-widgets/files.html`:

- It is drawn for the whole window, and lays itself out in the room it gets, whatever its size, as that changes. The small card never shows any of it.
- It gets its data as a message, `{widget: <data>}`, when it starts and after each write of the job:
  `addEventListener('message', (e) => { if (e.source === parent && e.data.widget) draw(e.data.widget); })`. The data comes whole each time. One page lives at a time: it goes on, unseen, when its card is closed and while you are in another session, with what you typed in it, and it ends when the
  page of another card opens, or when you close the Widgets drawer or open another drawer in its place. So it draws all it shows from that one object.
- It is told `{shown: true}` and `{shown: false}` as its card opens, closes, or is covered by the Queue, Help or the home page. A page that ends is told nothing, so one that holds something for the person who looks, such as a light it asked for, gives it up at
  `{shown: false}`, and what serves it gives it up as well when it hears nothing more of the page.
- It is told what the frame above it says, which it can neither change nor leave out, as `{status: {now, value, of, left, read, every, state, old}}`, where `old` says that nothing was heard for too long.
- It is a closed room. It loads files of the project by a relative path, such as a script or a picture beside it; it reaches no
  address on the network, keeps nothing, and cannot act in Ship of Tools, see another widget or send it a message. Put into it all it needs.
- It has the keys when you press in it or go to it with `Tab`, and a page may take them itself while its card is open. Then it has every key you press but Ship of Tools' own chords and `Escape`, which gives the keys back to the card; so a page cannot use
  `Escape` for anything of its own. After that it has them again only when you press in it or go to it, and the next `Escape` closes the card, whatever the page does.
- Where a page lets go of the keys while you type, is loaded again or is gone with its widget, what you type on goes nowhere: neither to the cards nor to a session. The card says so, and `Escape` or a press goes on.
- It may ask you something: `parent.postMessage({answer: 'gain 300'}, '*')` shows the words on its card with a button that names the session. Only your press on
  that button sends them, as a line in the session's agent pane that starts with `[sot-page]` and ends with the second of your press, such as `(pressed 2026-12-29 14:03:27 -07:00)`, so that the session can tell an answer that arrives late. The button waits a moment after your last press, and says `Read on` until you have
  seen a long answer to its end. The page is then told `{sent: true}`, or `{sent: false}` when you said no or they did not arrive, with the words as `answer`. While one answer
  stands there no other takes its place; those that came meanwhile are told as not sent. An answer is words to a session and can arrive late, so it is never a command to an instrument and never a confirmation.
  It does not answer what the session has asked you in [the Queue](modes.md#the-queue): that question still waits there. While the session works, up to eight answers wait for it and are typed in the order you sent them, once its prompt is free; one more is not sent, and you are told so. They
  wait until the session has them, is closed, or its computer's daemon starts again, which drops them.
- A page that was changed is loaded again. While you are in it, the new version waits until you leave it, so that what you typed stays, and the card's foot says so. One that is missing, or that has not loaded after 5 seconds, says so on its card. Where a page runs
  already and its file or its folder cannot be read any more, the page stays and the foot says why it stands still.
- A page whose script never ends stops the drawer, and the drawer's title says so: close the drawer with `Ctrl+w` and open it again, which starts it anew, and take that widget away.

What is not shown there:

- A picture and a page of a session on another computer than the hub: the card says so in words, and its frame says all the rest. `Enter` on the full card opens the picture in the preview.
- On a Mac, under Wayland, and with a hub older than the window, no web page can be shown in the drawer. The window then draws the texts, bars, lines and
  pictures itself, on every computer, as tiles in parts, what needs you first, without the full card, the groups and what happens now; `Enter` goes to the session at once, and a widget with a page and no graphic says that this window cannot show it.

## What is shown, and for how long

Ship of Tools looks at the folders of the sessions that run every 2 seconds, and every 3 while something changes, as long
as a window is connected.

- A folder shows 8 widgets: first those that wait for you, then those written in the last 15 minutes, then the others, each by name. So with more
  than 8 jobs in a folder the same 8 stay while they run; delete the files of those you are done with to see others.
- A widget is as old as its `read` says, else as the last write of its file. A day after the last write it is
  not shown, unless it waits for you; its file stays, and the next write brings it back. Its age is reckoned by the hub's clock, so where the clock of the computer
  the job runs on, or of the one that keeps the folder, is behind that, a widget says too early that it stopped updating. The counts in the title, and all that the window draws itself, go by the clock of the
  window's computer instead, and so does every age where the hub has an older release.
- A file that cannot be read as JSON, as when the look falls in the middle of a write, leaves the widget as it last was.
  A file that is JSON and none of the forms is no widget. Neither says anything, so when a widget does not appear,
  check the file with `jq . .sot-widgets/epoch.json`.
- Longer content is cut: a label and a `now` at 60 characters, of which a small card shows 40, a text at 40, a unit at 16, and a series at its last 500 numbers. A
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
- `series` adds its numbers to those the file has under the same label and unit, and starts over when that series was
  `done` or `failed`. `--state` says how the job stands (`done`, `failed`, `asks` or `idle`), for any form; `sot-fe widget series --label loss --state done`
  ends a series and adds nothing.
- `--page <file.html or name>` gives the widget its page, for any form, and `--data data.json` the page's data, or `--stdin` in place of `--data` with the data on
  standard input. A call that names no label, no page or no data leaves what the file had of it; one with another label is another job's and starts anew. To take the page away, clear the widget and write it again.
  `sot-fe widget page <file.html or name>` sets one with no graphic; with no `--name` and no `--label` it is named for the page.
- `sot-fe widget clear --name epoch` takes one widget away, and `sot-fe widget clear` every one of the folder.
- It never ends a job that runs it under `set -e` for what the job measured: a `nan` is left out, and where nothing could
  be kept, or a label or a `--now` is longer than a card shows, it says so in one line and exits 0. It exits 2, with its usage, only for a command it cannot read.
- The first use makes the folder with a `.gitignore` in it, so git does not list the widgets. For a folder you made
  yourself, run `echo '*' > .sot-widgets/.gitignore`.
