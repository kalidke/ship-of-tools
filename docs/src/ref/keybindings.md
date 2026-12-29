# Keybindings and contextual help

The focused pane's border shows useful actions with their **loaded shortcuts**.
Help and keyboard dispatch use the same action catalog and context checks.

- **Ctrl+?** (`⌘/` on macOS — the bare Cmd+/, not Cmd+Shift+/) shows the current pane's actions for five seconds, followed by a short fade.
- Press it **again** while it is visible to open the same context in the **Help drawer**.
- **F1** opens or closes Help directly. Both shortcuts are rebindable.
- **Escape** dismisses the temporary overlay. Any ordinary command dismisses it and still performs its normal action.
- If the action list cannot fit legibly inside the pane, Help opens in the drawer directly. Over the overview and the Queue it stays where it is, and its last line says how many actions it leaves out.

Help is a view of the existing drawer, alongside Julia, Terminal, Monitor,
Chat and Widgets. Switching to Help leaves Julia running. Escape returns to the previous
drawer and focus; choosing Julia, Terminal, Monitor, Chat or Widgets switches to that view.
Help remembers which pane you asked about while you browse or search it.

In the Help drawer, type to search action names, descriptions or shortcuts;
use arrows to select, Tab to switch between this pane and all panes, and Enter
to open the selected action's manual section. A shadowed shortcut is identified
instead of being advertised as working. Embedded terminal applications own
their own shortcuts, except the window's own keys, which the agent pane and the Terminal drawer lose to the window:
`F1`, `F5`, `F11`, `Alt+=`, `Alt++`, `Shift+ArrowLeft` and `Shift+ArrowRight`, `Ctrl+Alt+ArrowLeft` and
`Ctrl+Alt+ArrowRight`, and the chords spelled `Primary` (Ctrl on Windows and Linux, Cmd on a Mac) for the help, the text
size, the focus moves, the drawers (`Ctrl+j`, `Ctrl+t`, `Ctrl+m`, `Ctrl+k`, `Ctrl+w`), Projects mode (`Ctrl+p`, which a shell and most
other programs read as the previous line; the Up arrow does the same in most of them), the screenshot, the session order and the next
session with new posts. On a Mac those Ctrl forms still reach the program. Three keys are Ctrl on all three systems, so the
program loses them on a Mac too: `Ctrl+h`, the home page (a terminal reads it as a second Backspace; the Backspace key still
deletes); `Ctrl+q`, [the Queue](../guide/modes.md#the-queue) (a shell reads it as `Ctrl+v`, the next key taken literally; and a
terminal ends with it a pause that `Ctrl+s` made, so there `Ctrl+c` ends the pause and interrupts, and `stty -ixon` in the shell's startup file turns such
pauses off); and `Ctrl+Shift+q`, which closes the window. `Escape` is the window's while a maximized pane or the wide preview can be undone.

The copy keys of the agent pane (`Primary+Shift+c`, and `Primary+Shift+l` for one line) never reach a program, also when
they are held and Shift is let go first: with no text selected they copy nothing, and the status line says
`no text is selected, so nothing was copied`. The Terminal and Julia drawers have no text selection, and the keys do the
same there. A selection in the agent pane is dropped when the pane gets fewer rows (a larger text size, a shorter window).
`Ctrl+c` interrupts the program, on every system.

The catalog describes SoT controls around them.
**Primary+p** (`Ctrl+p` on Windows/Linux, `⌘p` on macOS), which goes into [Projects mode](@ref projects-mode) from any other pane, in the Help drawer
writes a printable cheat sheet of the loaded bindings and opens it in the
browser; print it or save it as PDF there.

## Keys from a page in the preview

When the preview shows a web page (an `.html` file), the page has the keys while the preview pane is focused, and a click
into it gives it the keyboard too (measured on Linux; on Windows the code is written and no test has seen it work yet). The
window's own keys still act from inside the page: the Help keys, F5 and F11, the text size keys, the focus moves between
panes, `Alt+=` and `Alt++` for the layout, the screenshot, the session order, the home page key, the Queue, the key into Projects mode, the five drawers, the
quit key and Escape. Each does what it does when typed in the preview pane, and a key that moves the focus (a drawer, a focus move)
takes the keyboard from the page. Every other key is the page's, `Primary+e` too, so an `.html` file shown in the preview cannot be edited from the window while its page shows. A key you rebind to one of these actions moves with it,
unless it is one a page view cannot name (Enter, Tab, Space, Home and the like): that one is not passed on.

The Projects overview (the page that fills the preview and the agent pane in Projects mode, [Modes](../guide/modes.md#The-overview)) takes the same
keys the same way: it has them from the moment you give them until you take them back; `Ctrl+ArrowRight` from the navigation pane gives them to it, as does a click into it,
and `Ctrl+ArrowLeft` or `Escape` gives them back to the tree. The overview's page keeps the keys it has a use for, and you can [change them](#page-keys). While its Queue has
the keys, `Ctrl+ArrowUp` and `Ctrl+ArrowDown` go along the cards, `Ctrl+ArrowRight` shows the card's decision page and `Ctrl+ArrowLeft` shuts it;
with no page shown `Ctrl+ArrowLeft` gives the keys back to the tree, as `Escape` does with a page shown too. Text selected in the shown page is not copied. The two covered panes are one stop for the arrow keys that move the focus, and
while the focus is on the agent pane the overview does not cover it. In [the Queue](../guide/modes.md#the-queue) opened with `Ctrl+q` a `Ctrl+Arrow` key
its page has no use for does nothing, and `Escape` closes the decision page that is open there, or with none open the Queue.

Limits, which a page loses to the window: Ctrl+Arrow (so it does not move the cursor by word in the page's text fields; the overview's page alone can keep it and the window's other keys, as [its keys](#page-keys) say),
F5, Ctrl+`p` (so it does not print the page), and Ctrl+`=`, Ctrl+`-` and Ctrl+`0` (the window's text size, not the page's zoom).
- Escape inside a page is the window's, not the page's: it does what it does typed in the preview pane, undoing the
  maximized pane, then the wide preview, one layer at a time, and with nothing to undo it moves the focus to the
  navigation tree. The home page, which fills the window, keeps Escape. A page therefore never sees Escape while it is in
  the preview pane: it no longer closes the page's own dialog, menu or full-screen video, and no longer cancels typing in an
  input method there. With nothing to undo the keys go to the navigation pane, so the next arrow key moves the selected
  file. The Windows conversion of Escape has not been seen working on Windows, and nothing of this was run on macOS.
- The keys that switch sessions (`Shift+ArrowLeft` and `Shift+ArrowRight`, `Ctrl+Alt+ArrowLeft` and
  `Ctrl+Alt+ArrowRight`, `Primary+Shift+n`) work from a page in the preview too, so there `Shift` with an arrow selects no
  text in a page's own text box. `Primary+o` is not passed from a page: click the navigation pane first.
- Symbol keys (`?`, `=`, `+`, `-`, `_`) are read as the US keyboard layout has them, on Windows and on Linux. On another
  layout a key that is one of those symbols there is taken as a window key and withheld from the page, and a symbol key
  of this table that sits elsewhere reaches the page.
- On Linux, while a list the page opened (a select box's) or a right click's menu is showing, a key of the window's with
  Control, Alt or Super held, or a function key, closes it and acts, the home page's own key too. Every other key is the list's:
  the arrows, Enter and the letters pick an item, and Escape closes the list and does nothing else.
- On Linux, a click into a date's box of a page opens a calendar, which has the keys as a list does: click a day in it, or
  press Escape and type the date in the box, one part at a time. The digits go into the part of the date that was clicked,
  or the month where the click was on none: click the month, or press Left Arrow until you are at it, then type `03`, Right
  Arrow, `05`, Right Arrow, `2027`. Digits typed straight on all go into the same part.
- On Linux, a text box of a page opens no emoji chooser, neither from a right click nor with `Ctrl+.` or `Ctrl+;`: an emoji is pasted.
- A click into the page moves the focus to the preview pane, and its border lights as with a focus key. A click on the
  window outside the page gives the keyboard back to the window, and the focus back to the pane the click into the page
  took it from, where that pane is still on the screen and no key has moved the focus since; otherwise the focus stays
  where it is. Until the focus moves, the wheel outside the page goes on scrolling the pane the click took it from.

## Configuration

Each action maps to one chord or a list of chords in a `[keys]` table:

```toml
[keys]
help.toggle = "Primary+?"
drawer.help = "F1"
files.run_current = "F8"
preview.png.zoom_in = ["Shift+ArrowUp", "+", "="]
```

The first existing configuration file is selected, by `$SOT_KEYBINDINGS`, then `.sot/keybindings.toml`, then the
per-user config folder: the order is the one in
[Discovery order](config.md#settings-discovery-order). Its listed
actions override the defaults; unlisted actions keep their defaults.

Bindings load on frontend startup and again on a `reload_keybindings` command. Invalid entries log a warning and retain the
previous binding. The active Help drawer and pane borders reflect that resolved
result. When two actions share a chord in the same context, catalog order defines
dispatch precedence; Help identifies a shadowed binding.

A chord of the window never reaches the program in a pane, so a program loses the one it uses itself. `Ctrl+w`, which opens the
Widgets drawer on Windows and Linux, is one: a shell and Claude Code delete the word before the cursor with it. To give it back,
give the drawer another chord, and `Ctrl+w` goes to the program again:

```toml
[keys]
drawer.widgets = "F9"
```

### [The keys of the Projects page and its Queue](@id page-keys)

[The overview](../guide/modes.md#The-overview) and [the Queue](../guide/modes.md#the-queue) are one page, and its keys are actions as the
window's are: those whose names begin with `overview.` and `queue.` in the table below. They change in the same file:

```toml
[keys]
overview.tasks = "Ctrl+t"
queue.next = ["Ctrl+ArrowDown", "Ctrl+j"]
queue.page.page_down = "PageDown"
```

- While the overview, the Queue or a decision page has the keys, a key of its actions is the page's, also where it is one of the window's keys
  elsewhere: with the file above `Ctrl+t` opens the task list there, and the Terminal drawer everywhere else. Five actions keep their keys
  in the page too, since they lead out of it: `queue.toggle`, `projects.toggle`, `help.toggle`, `drawer.help` and `quit`. For that the key must be
  one that the window can take from a web page: a function key, or `Ctrl`, `Alt` or `Super` with an arrow, a digit, a letter from a to z or a
  sign of the US keyboard. `?` alone or `Ctrl+Space` stays the page's.
- The page keeps `Enter`, `Escape`, `Tab`, `Shift+Tab` and `Backspace` for itself, and the arrows, `Home` and `End` pressed alone everywhere but
  in the five actions of an open decision page (`queue.page.close` and the four that scroll it). An action of the page is never given one of these: the
  window's log says which action's line had one, the line's other keys count, and where it has no other the action keeps the key it had.
- Of two actions of the Queue on one key, the one higher in the table has it, and so in the overview. The overview and the Queue may use one
  key for two things, as `Space` is by default: it does what belongs to the part that has the keys.
- Opening a decision page and closing it need two keys: with `queue.page.open` and `queue.page.close` on one, it only opens.
- Write a letter small, as `t`. Shift with it is another key, `Shift+t`, which is also what a capital alone, `T`, means.
- The page also follows the keys you give `projects.chat`, `workspace.cycle_next` and `workspace.cycle_prev`.
- The page is told its keys when the window first shows it, so after `reload_keybindings` start the window again. The page of a hub older than
  this has the default keys whatever the file says.

Where a pane takes typed text (agent, terminal, Julia input, the editor,
prompts, Help's search), a binding with no `Ctrl`, `Alt` or `Super` never
fires: the character is typed. Bind such actions with a modifier if they must
work there; Help shows them as unavailable in those panes.

Typing in a pane that takes no text (the navigation pane, the preview pane outside the editor, the Monitor and Widgets drawers) is
almost always meant for the session's agent. When four keys that each type text, with no `Ctrl`, `Alt` or `Super`
(`Shift` and Space count), are pressed in such a pane within one second from the first to the fourth, are not all the same
character, and at least one of them is bound to nothing there, the window puts the navigation pane back to the mode it was
in before the first of them, moves the focus to the shown session's agent pane (ending the wide preview if it was on), and
types the four characters there in order; the fourth key runs no binding, and the keys after it follow the focus. The count
slides, so any four keys within a second can be the burst. An arrow, Enter, Escape, Backspace, a chord, a mouse press, a
switch of the shown session or a pane that takes text between the keys starts the count over, and so do a held key's
repeats; four of one character, such as four `n` to turn PDF pages, and four keys that are all bindings, such as `f`, `m`,
`s`, `h`, are four bindings. Typing slower than four keys in a second keeps today's behavior. With no session shown, keys
act as they do without this rule. In [the overview](../guide/modes.md#The-overview) and [the Queue](../guide/modes.md#the-queue) there is no such
rule: what you type there goes to no session's agent. Nor does a sentence typed in the Projects tree while the overview covers the agent
pane, since you would not see whose agent gets it: the tree stays as it was, the sentence and its `Enter` go nowhere, and the status line says so until you
press an arrow, Escape or a chord, or click. `Ctrl+Enter` goes to the chat of the project the cursor is on. It has no setting. Only the navigation pane's mode and the focus are put back; whatever
the first three keys did stays: a pin, hidden files, or a preview's zoom, page, drawing, canvas or table position. A bare key
never runs a Julia file, downloads, uploads, opens a browser page, copies, captures or ends a session: those actions take a
`Primary` chord (see the table below), so the first keys of a burst can only change the window's view.

When the session you are typing for ends, the window goes on to another session, and the rest of your sentence and its `Enter` go
nowhere: the status line says so until you press an arrow, Escape or a chord, or click. The Terminal drawer, whose shell belongs to the
window, goes on taking what you type.

## Modifiers and keyboard layouts

On Windows the operating system hands the frontend the *unshifted* key while
`Ctrl`, `Alt` or `Win` is held (`Ctrl+Shift+/` arrives as `/`). A chord written
with the shifted symbol, such as the default `Ctrl+?`, is therefore matched
through the US layout's shifted pairs when Shift is held; `Ctrl+/` and `Ctrl+?`
stay distinct. Other layouts see the symbol they actually deliver.

Supported modifier names are `Ctrl`/`Control`, `Alt`/`Option`, `Shift`, and
`Super`/`Cmd`/`Command`/`Win`. The legacy `Meta` alias continues to mean `Alt`.
`Primary` means Command on macOS and Control on Windows/Linux; most defaults
that are app-level chords (not terminal control codes) are spelled with it. The home page key is spelled `Ctrl+h` and
not with it, because `⌘h` hides the application on a Mac and never reaches SoT.
Help and the printable cheat sheet always show the resolved form for the
frontend's own OS (`Ctrl+?` on Windows/Linux, `⌘?` on macOS), never the word
`Primary` itself.

The **frontend OS** determines shortcut notation, including when a Mac frontend
connects to a Linux backend: Control is `⌃`, Command is `⌘`, Option is `⌥`, and
Shift is `⇧`. Explicit Control bindings remain Control; they do not silently
become Command bindings. A Command binding must match the Command modifier.

Letter and named-key bindings match Shift explicitly: `Primary+r` and `Primary+Shift+r` are
different actions, and Shift+ArrowUp does not also pan an image. A bare uppercase
letter is shorthand for its shifted binding. Modified letter spelling is case
insensitive (`Ctrl+s` and `Ctrl+S` mean the same chord).

Character shortcuts use the active keyboard layout. `Ctrl+?` means Control plus
the question-mark character, without assuming its physical key position.
`Ctrl+Shift+/` explicitly binds the shifted slash key in the active layout.
Option-modified keys match the layout's unmodified key on macOS (`Option+=`
delivers `≠` on a US layout; the chord still reads as `=`).
All shortcuts can be reassigned for layouts or OS shortcuts that conflict.

macOS reserves some chords at the system level regardless of what SoT binds:
Control+Arrow switches Spaces or opens Mission Control, and F11 shows the
desktop, which is why pane focus is `⌘Arrow` there and fullscreen also accepts
`Ctrl+Cmd+f` (F11 still works if that system shortcut is off). `⌘q` and `⌘h`
are handled by the OS-level application menu, not by SoT's own key dispatch.
`⇧⌘/` is the system Help-menu shortcut, on by default, and never reaches the
app at all — that is why `help.toggle`'s macOS default is the bare `⌘/`
instead of the cross-platform `Primary+?` pattern. On Mac laptop keyboards
F1/F5/F11 need the fn key unless "Use F1, F2, etc. keys as standard function
keys" is on in System Settings.

On a default GNOME desktop (Ubuntu's included) the desktop takes `Ctrl+Alt+ArrowLeft` and `Ctrl+Alt+ArrowRight` to
switch its own workspaces, so `workspace.first` and `workspace.last` never reach the window there. Rebind the two actions
to chords the desktop leaves alone, as in Configuration above, or free the chords in the desktop's keyboard settings
(the shortcuts that switch to the workspace on the left and on the right).

## Default actions

These are built-in defaults. In-app Help displays the bindings actually loaded.
Normal text entry and terminal-application controls retain their own input handling.

| Action | Default shortcut(s) | Description |
|---|---|---|
| `help.toggle` | `Ctrl+?` (`⌘/` on macOS) | Show actions here for five seconds; press again to browse them in the Help drawer. |
| `drawer.help` | `F1` | Browse and search actions for the pane you were using. Escape restores the previous drawer. |
| `transport.reconnect` | `F5` | Retry backend connections immediately. |
| `view.fullscreen` | `F11` (+ `Ctrl+Super+f` on macOS) | Toggle borderless fullscreen. |
| `font.scale_up` | `Primary+=` / `Primary++` | Increase the frontend font size. |
| `font.scale_down` | `Primary+-` / `Primary+_` | Decrease the frontend font size. |
| `font.scale_reset` | `Primary+0` | Restore the default frontend font size. |
| `focus.pane_left` | `Primary+ArrowLeft` | Move keyboard focus to the pane on the left. |
| `focus.pane_right` | `Primary+ArrowRight` | Move keyboard focus to the pane on the right. |
| `focus.pane_up` | `Primary+ArrowUp` | Move keyboard focus to the pane above. |
| `focus.pane_down` | `Primary+ArrowDown` | Move keyboard focus to the drawer or pane below. |
| `workspace.cycle_next` | `Shift+ArrowRight` | Switch to the next workspace. In Projects mode, with the navigation cursor on a project or on a row inside one that is not a session's, move it to the next project in the tree's order instead. |
| `workspace.cycle_prev` | `Shift+ArrowLeft` | Switch to the previous workspace. In Projects mode, with the navigation cursor on a project or on a row inside one that is not a session's, move it to the previous project in the tree's order instead. |
| `workspace.first` | `Ctrl+Alt+ArrowLeft` | Switch to the first session of the shown session's computer in the session strip, in the order the strip shows. |
| `workspace.last` | `Ctrl+Alt+ArrowRight` | Switch to the last session of the shown session's computer in the session strip, in the order the strip shows. |
| `chat.next_posts` | `Primary+Shift+n` | Switch to the next session in the session strip whose Slack channel has new posts, wrapping round to the shown session last, and show its Chat drawer. |
| `pane.maximize` | `Alt+=` | Fill the window with the focused pane. |
| `pane.restore` | `Escape` | Undo maximization, then wide preview, one layer at a time. |
| `layout.wide_preview` | `Alt++` | Hide or show the agent column to give the preview more room. |
| `view.selfie` | `Primary+Shift+s` | Save a PNG of the whole frontend window. |
| `strip.cycle_order` | `Primary+Shift+o` | Cycle the session strip's order: by state, alphabetical, by recent activity. |
| `home.toggle` | `Ctrl+h` | Show the home page in the window; Enter on a session in it shows that session here. Where the window cannot show a page it opens in the browser, and the status line says why. |
| `projects.toggle` | `Primary+p` | Go into Projects mode from any pane, and out of it again: back to the mode the shown session was in and to the pane that had the keys. In the Help drawer the chord prints the cheat sheet. |
| `queue.toggle` | `Ctrl+q` | Show the questions that wait on you, from any pane: the shown session's, again for every session's, again to close it and give the keys back to the pane that had them. Where the window cannot show the page, the status line says why. |
| `quit` | `Ctrl+Shift+q` | Close the window from any pane, asking whether to keep the daemon and sessions running. |
| `drawer.repl` | `Primary+j` | Show the Julia REPL, again for full height, again to hide it. Changing drawer views keeps Julia running. |
| `drawer.terminal` | `Primary+t` | Show the frontend-local terminal, again for full height, again to hide it. |
| `drawer.monitor` | `Primary+m` | Show host resource charts, again for full height, again to hide them. |
| `drawer.chat` | `Primary+k` | Show the project chat, again for full height, again to hide it. |
| `drawer.widgets` | `Primary+w` | Show how the shown session's jobs are going, from the widgets of its folder, again for every session's over the whole window, again to close them. |
| `widgets.next` | `ArrowRight` | Mark the next widget in the Widgets drawer. |
| `widgets.down` | `ArrowDown` | Mark the widget below in the Widgets drawer. |
| `widgets.up` | `ArrowUp` | Mark the widget above in the Widgets drawer. |
| `widgets.prev` | `ArrowLeft` | Mark the previous widget in the Widgets drawer. |
| `widgets.open` | `Enter` | Show the marked widget's full card over the whole window; on a full card, go to its session, and of a picture to its file in the preview. A window that draws the widgets itself goes to the session at once. |
| `view.scroll_line_up` | `Alt+ArrowUp` | Scroll without moving the input cursor. |
| `view.scroll_line_down` | `Alt+ArrowDown` | Scroll without moving the input cursor. |
| `preview.table_left` | `h` / `ArrowLeft` | Move horizontally through a wide text table. |
| `preview.table_right` | `l` / `ArrowRight` | Move horizontally through a wide text table. |
| `preview.table_reset` | `0` | Return to the left edge of a wide table. |
| `session.create_codex` | `Primary+Enter` | Create a workspace in the selected folder with a Codex agent. |
| `session.create_bare` | `Shift+Enter` | Create a workspace in the selected folder with a shell and no agent. |
| `session.create` | `Enter` | Create a workspace in the selected folder with a Claude Code agent. |
| `session.account_next` | `Tab` | Cycle which login account the new session will use. Hidden when only one account is discovered. |
| `files.copy_path` | `Primary+c` | Copy the selected file's backend path to the clipboard. |
| `files.new` | `Primary+n` | Create a file, or a folder when the name ends with /, in the selected directory. |
| `files.delete` | `Primary+d` | Delete the selected file after confirmation. Directories are refused. The selection moves to the next row in the folder, else the previous one, else the folder. |
| `nav.down` | `ArrowDown` | Select the next row. |
| `nav.up` | `ArrowUp` | Select the previous row. |
| `nav.expand` | `ArrowRight` | Expand the selected node or descend into a folder. |
| `nav.open` | `Enter` | Open the selected node; in Sessions or Hosts, select that target. |
| `nav.collapse` | `ArrowLeft` | Collapse the node or go to its parent. |
| `mode.files` | `f` | Browse project files. |
| `mode.modules` | `m` | Browse Julia modules and methods. |
| `mode.sessions` | `s` | Browse workspaces and agent sessions. |
| `files.pin` | `Shift+p` | Keep the selected file in preview while browsing. Unpin returns to the pinned file. |
| `mode.hosts` | `h` | Browse backend hosts. |
| `mode.projects` | `p` | Browse the shared workspace's projects with your sessions in them, and a Sandbox holding every other session. |
| `projects.place` | `Primary+Shift+p` | Hold the session under the cursor to place it in a project; with one held, place it in the project under the cursor, or on the Sandbox take it out of its project. Escape lets it go. |
| `projects.chat` | `Primary+Enter` | Go to a chat of the project the cursor is on or inside: the one the cursor is on, else the one the window shows, else the first that runs on the hub. Where none runs, open the last ended one again; where it has none, ask to start one. On a place of a project, open the place as files in that chat. |
| `projects.chat_new` | `Primary+n` | Ask to start another chat, on the hub, for the project the cursor is on or inside, beside the ones it has. |
| `files.toggle_hidden` | `.` | Show or hide dotfiles. |
| `session.destroy` | `Primary+Shift+x` | Press twice to destroy the selected session, in Sessions and Projects mode; a project's chat is ended and stays under its project, where it can be opened again. On an ended chat, ask to delete it with its folder. Any other command cancels confirmation. |
| `file.open` | `Primary+o` | Open HTML, video or an interactive document in the browser; Julia files open in Pluto. |
| `file.docs` | `Primary+Shift+w` | Open the built documentation site for this file in the browser. |
| `file.execute` | `Primary+Shift+g` | Render a Quarto document and execute its code chunks. |
| `files.download` | `Primary+Shift+d` | Download the selected file to the frontend machine. |
| `files.upload` | `Primary+u` | Choose local files to upload into the selected directory. |
| `files.run_fresh` | `Primary+r` | Restart Julia in this project and run the selected Julia file. Existing REPL variables are cleared. |
| `files.run_current` | `Primary+Shift+r` | Run the selected Julia file using the current Julia session and its variables. |
| `repl.clear` | `Ctrl+l` | Clear the displayed REPL output; Julia's variables remain. |
| `input.paste` | `Ctrl+v` / `Super+v` / `Shift+Insert` | Paste the clipboard into this pane. |
| `agent.copy` | `Primary+Shift+c` | Copy selected agent output to the clipboard. |
| `agent.copy_line` | `Primary+Shift+l` | Copy selected agent output as one line: a line break the program made becomes a space, a word it cut at the width stays whole. |
| `preview.page_next` | `n` / `PageDown` | Show the next page of the displayed document. |
| `preview.page_prev` | `p` / `PageUp` | Show the previous page of the displayed document. |
| `preview.png.reset` | `r` / `0` | Reset zoom and pan to fit the image in the pane. |
| `preview.png.zoom_in` | `Shift+ArrowUp` / `+` / `=` | Enlarge the displayed image. Fit image restores the overview. |
| `preview.png.zoom_out` | `Shift+ArrowDown` / `-` | Reduce image zoom down to fit-to-pane. |
| `preview.png.pan_left` | `ArrowLeft` | Move across the zoomed image. |
| `preview.png.pan_right` | `ArrowRight` | Move across the zoomed image. |
| `preview.png.pan_up` | `ArrowUp` | Move across the zoomed image. |
| `preview.png.pan_down` | `ArrowDown` | Move across the zoomed image. |
| `preview.scalebar.toggle` | `Primary+s` | Toggle the physical scalebar, or enter the pixel size when scale is unknown. |
| `preview.draw` | `d` | Turn drawing on or off over the shown image. Each row keeps its own drawing and drawing mode while you are in another row; closing the window loses every row's drawing. |
| `preview.canvas` | `Shift+d` | Show or hide the row's canvas: a blank page to draw on. Each row keeps its own canvas and its drawing while you are in another row. |
| `preview.ink_undo` | `u` / `Primary+z` | While drawing is on over the shown image or the canvas is shown: remove the last stroke; right after a clear, bring the cleared strokes back. |
| `preview.ink_clear` | `Delete` | While drawing is on over the shown image or the canvas is shown: clear the drawing. |
| `view.return_nav` | `Escape` | Move focus back to the navigation tree. |
| `preview.copy_code` | `Primary+y` | Copy the displayed markdown code blocks to the clipboard. |
| `preview.copy_selection` | `Primary+c` / `Primary+Shift+c` | Copy selected preview text, or the words selected on a PDF page, to the clipboard. |
| `preview.capture` | `Primary+Shift+a` | Crop the visible image region and attach it to the agent input. |
| `preview.capture_copy` | `Primary+c` | Crop the visible image region and copy a line of text that names the cropped picture (a file on the computer that runs the session) to the clipboard; nothing is sent to the agent. |
| `preview.edit` | `Primary+e` | Edit the displayed file or its concept annotation. |
| `view.page_up` | `PageUp` | Scroll back through this pane. |
| `view.page_down` | `PageDown` | Scroll forward through this pane. |
| `preview.up` | `ArrowUp` | Move up through the displayed text. |
| `preview.down` | `ArrowDown` | Move down through the displayed text. |
| `preview.start` | `Home` | Scroll to the beginning of the displayed text. |
| `chat.latest` | `End` | Return the Chat drawer to the newest message and follow it. |
| `chat.mark_older` | `ArrowUp` | Mark the next older message in the Chat drawer, or the newest when none is marked; the view eases to show it. A marked message taller than the drawer scrolls to its top first. |
| `chat.mark_newer` | `ArrowDown` | Mark the next newer message in the Chat drawer, or the newest when none is marked; the view eases to show it. A marked message taller than the drawer scrolls to its end first. |
| `chat.thread_open` | `ArrowRight` | Open the marked message's thread in the Chat drawer, showing its parent and replies; Escape closes it. |
| `chat.thread_close` | `ArrowLeft` | Close the open thread in the Chat drawer, as Escape does; only while the draft is empty. |
| `chat.open_image` | `Primary+o` | Open the marked message's first picture in the preview pane; a click on a picture opens that one. |
| `chat.copy_selection` | `Primary+c` / `Primary+Shift+c` | Copy the text selected in a Chat message, or the marked message's text when none is selected. |
| `chat.send` | `Enter` | Post the chat draft to its channel as you, from your Slack account (an older Ship of Tools posts it as the Slack app, under the name in settings.toml); the draft stays until the post is made. |
| `chat.post_file` | `Primary+u` | Post the file the preview shows to the chat channel, with the draft as its comment; the draft stays until the file is posted. |
| `chat.setup` | `Primary+Shift+k` | Choose this project's Slack channel from a list, or set it to none; Enter picks, Escape closes. In this Help list, Enter on this action opens the manual page Setting up Slack. |
| `chat.newline` | `Shift+Enter` | Continue the chat draft on another line. |
| `preview.end` | `End` | Scroll to the end of the displayed text. |
| `preview.half_up` | `Ctrl+u` | Scroll up half a pane. |
| `preview.half_down` | `Ctrl+d` | Scroll down half a pane. |
| `help.up` | `ArrowUp` | Previous action in the Help drawer. |
| `help.down` | `ArrowDown` | Next action in the Help drawer. |
| `help.page_up` | `PageUp` | Previous actions in the Help drawer. |
| `help.page_down` | `PageDown` | Next actions in the Help drawer. |
| `help.scope` | `Tab` | This pane or all panes in the Help drawer. |
| `help.manual` | `Enter` | Open manual in the Help drawer. |
| `help.cheatsheet` | `Primary+p` | Write a printable page of every listed action and its loaded shortcuts, and open it in the browser (print or save as PDF there). |
| `help.close` | `Escape` | Return to work in the Help drawer. |
| `files.confirm_delete` | `y` / `Shift+y` | Delete the file named in the confirmation prompt, or the ended chat with its folder. Any other key cancels. |
| `projects.chat_claude` | `Enter` | Start the project's chat with Claude Code. Any key the question does not name cancels. |
| `projects.chat_codex` | `Primary+Enter` | Start the project's chat with Codex. Any key the question does not name cancels. |
| `projects.open_place` | `y` / `Shift+y` | Open the place whose whole address the question shows. Any other key leaves it unopened. |
| `edit.confirm_discard` | `y` / `Shift+y` / `Escape` / `Primary+e` | Discard unsaved edits and close the editor. Another key returns to editing. |
| `edit.reload` | `r` / `Shift+r` | Discard this edit buffer and reload the externally changed file. |
| `edit.keep` | `k` / `Shift+k` | Dismiss the external-change warning and continue editing. |
| `edit.undo` | `Ctrl+z` / `Super+z` | Undo in the editor. |
| `edit.redo` | `Ctrl+y` / `Super+Shift+z` | Redo in the editor. |
| `edit.copy` | `Ctrl+c` / `Super+c` | Copy selection in the editor. |
| `edit.cut` | `Ctrl+x` / `Super+x` | Cut selection in the editor. |
| `edit.paste` | `Ctrl+v` / `Super+v` / `Shift+Insert` | Paste in the editor. |
| `edit.newline` | `Enter` | Insert newline in the editor. |
| `edit.backspace` | `Backspace` | Delete previous character in the editor. |
| `edit.delete` | `Delete` | Delete next character in the editor. |
| `edit.left` | `ArrowLeft` / `Shift+ArrowLeft` | Move the editor cursor. Hold Shift to extend the selection. |
| `edit.right` | `ArrowRight` / `Shift+ArrowRight` | Move the editor cursor. Hold Shift to extend the selection. |
| `edit.up` | `ArrowUp` / `Shift+ArrowUp` | Move the editor cursor up one row as shown on screen, keeping its column across shorter rows. Hold Shift to extend the selection. |
| `edit.down` | `ArrowDown` / `Shift+ArrowDown` | Move the editor cursor down one row as shown on screen, keeping its column across shorter rows. Hold Shift to extend the selection. |
| `edit.home` | `Home` / `Shift+Home` | Move the editor cursor. Hold Shift to extend the selection. |
| `edit.end` | `End` / `Shift+End` | Move the editor cursor. Hold Shift to extend the selection. |
| `edit.page_up` | `PageUp` / `Shift+PageUp` | Move the editor cursor up a third of the pane's rows, by rows as shown on screen. Hold Shift to extend the selection. |
| `edit.page_down` | `PageDown` / `Shift+PageDown` | Move the editor cursor down a third of the pane's rows, by rows as shown on screen. Hold Shift to extend the selection. |
| `edit.start` | `Ctrl+Home` / `Shift+Ctrl+Home` | Move the editor cursor. Hold Shift to extend the selection. |
| `edit.finish` | `Ctrl+End` / `Shift+Ctrl+End` | Move the editor cursor. Hold Shift to extend the selection. |
| `edit.exit` | `Primary+e` | Stop editing as Escape does: the editor closes, or asks first when there are unsaved edits. |
| `edit.save` | `Ctrl+s` / `Super+s` | Save the current file or concept annotation. |
| `input.cancel` | `Escape` | Cancel the current input. Unsaved edits require confirmation. |
| `input.confirm` | `Enter` | Submit the entered filename or value. |
| `repl.interrupt` | `Ctrl+c` | Interrupt the evaluation the drawer shows running (again while the same evaluations still run: force it, which can crash the REPL inside C code; starting another evaluation in between makes it an ordinary interrupt again), or clear the input when Julia is idle. |
| `repl.history_prev` | `ArrowUp` | Recall the previous Julia input. |
| `repl.history_next` | `ArrowDown` | Recall the next Julia input. |
| `picker.parent` | `Backspace` | Go to the parent folder in the new-session picker. |
| `repl.submit` | `Enter` | Evaluate the current Julia input. |
| `repl.newline` | `Shift+Enter` | Continue the Julia input on another line. |
| `overview.queue` | `q` | In the overview: open or close the drawer with the questions that wait on you. |
| `overview.tasks` | `t` | In the overview: open or close the drawer with your tasks. |
| `overview.new_task` | `n` | In the overview: write a new task, in the project shown or in the task list. |
| `overview.keys` | `?` | In the overview: show or hide the page's own list of its keys. |
| `overview.task_done` | `Space` / `x` | In the overview: mark the task that has the keys as done, or a done one as open. |
| `queue.next` | `Ctrl+ArrowDown` | In the Queue: go to the next question's card. |
| `queue.previous` | `Ctrl+ArrowUp` | In the Queue: go to the card of the question before. |
| `queue.page.open` | `Ctrl+ArrowRight` | In the Queue: show the decision page of the card that has the keys. |
| `queue.dismiss` | `d` | In the Queue: dismiss the question that has the keys; its session is told to drop it. |
| `queue.page.close` | `Ctrl+ArrowLeft` | In the Queue: close the decision page. |
| `queue.page.line_down` | `ArrowDown` | In the Queue: scroll the decision page down one line. |
| `queue.page.line_up` | `ArrowUp` | In the Queue: scroll the decision page up one line. |
| `queue.page.page_down` | `PageDown` / `Space` | In the Queue: scroll the decision page down one screen. |
| `queue.page.page_up` | `PageUp` / `Shift+Space` | In the Queue: scroll the decision page up one screen. |
