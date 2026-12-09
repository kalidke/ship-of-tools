# What's new

This page lists what each release since 0.7.0 adds to the one before it, newest first. On a Mac, press Cmd where this
page says Ctrl.

## 0.7.6

0.7.6 was released on 2026-12-08. It is 0.7.5 with these changed:

- When a session's agent ends a reply in a conversation you started in its pane with a question to you, it is no
  longer sent back to mark itself as waiting for you: a short turn you typed into is not checked for a question, and
  the check left on a longer turn no longer tells the agent to raise a card. A card in your Queue comes only from a
  decision the agent asks you for ([work state](concepts/work-state.md)).
- In a session's [REPL](guide/repl.md), a package that exports a function named `serve` can be called by that bare
  name again: the REPL's own `serve` is no longer put in `Main`.
- [The monitor drawer](guide/interface.md#The-Monitor-Drawer) reads each watched computer's GPUs from one
  `nvidia-smi` it keeps running, a reading each second, where it started a new `nvidia-smi` for every reading; on a
  computer whose GPUs have persistence mode off, each start had woken the GPU. While a computer is watched its GPUs
  stay open, as persistence mode keeps them, so a GPU reset or a driver unload there can find the GPU in use.
- [The Slack setup page](guide/chat-setup.md) says what the chat is for and shows the setup in pictures.

The first three are changes of the computer that runs your sessions, the monitor's of the hub, so update those; a
computer that only runs a window gains nothing from this update. A computer on 0.7.5 with automatic updates on
downloads 0.7.6 by itself and changes to it the next time Ship of Tools is started there;
[running the installer](guide/updating.md#updating) once updates it without waiting.

## 0.7.5

0.7.5 was released on 2026-12-01. It is 0.7.4 with these changed:

- Through 0.7.4 the window's log held every key you typed in the window, passwords included. The window now writes
  nothing to its log for a key that types text, and the `key:` line
  [under the navigation tree](guide/interface.md#The-lines-around-the-tree) shows `<typed>` for such a key.
  [The troubleshooting page](guide/troubleshooting.md#Where-the-window's-log-is) says what the log still holds of
  the keyboard.
- While the window was connecting to a session, the agent pane showed the keys it was holding as you typed them. It
  now shows one mark for each.
- The instructions installed for a session's agent tell it to write a result or a report into the project's log, and
  to name a page for you to open only with a question it asks you.

After updating, remove the logs that 0.7.4 or an earlier release wrote, on each computer where you ran a window: they
keep what they hold, and no update removes them.
[The troubleshooting page](guide/troubleshooting.md#Where-the-window's-log-is) lists the files for each system.

The first two changes are the window's, so update every computer where a window runs. A computer on 0.7.4 with
automatic updates on downloads 0.7.5 by itself and changes to it the next time Ship of Tools is started there;
[running the installer](guide/updating.md#updating) once updates it without waiting.

## 0.7.4

0.7.4 was released on 2026-11-28. It adds these to 0.7.3:

- On a page of a PDF, dragging the mouse over the text [selects whole words](guide/previews.md) and `Ctrl+c` copies
  them. The session's agent does not see that selection yet.
- A page of a PDF [can be drawn on](guide/drawing.md#Drawing-on-a-page-of-a-PDF), as an image can (`d` with the
  preview focused); the session's agent is given the page with the drawing on it at its next prompt.
- In the session strip, the row of session names above the window's bottom border, `Ctrl+Alt+ArrowLeft` switches to
  the first session and `Ctrl+Alt+ArrowRight` to the last, among
  [the sessions of the same computer](ref/keybindings.md#Default-actions) as the one you are on. These two keys use
  Ctrl on a Mac too. On a default GNOME desktop on Linux the desktop takes both keys to switch its own workspaces;
  [the keys page](ref/keybindings.md#Modifiers-and-keyboard-layouts) says how to rebind them.
- When the session strip is in its [order by recent activity](features.md#Order-of-the-session-strip), one of the
  three orders `Ctrl+Shift+o` steps through, a session you start goes to the front, and a session you type into moves
  to the front when you leave it. A session that was already running when its computer was updated counts typing only
  after it has been ended and started again.
- While the computer the window runs on has found a newer release, is preparing it or has it ready to apply,
  [the window shows a mark](guide/updating.md#What-updates-a-machine) on its bottom border, after the version stamp
  (`fe ... · be ...`). `sotd status`, typed in a terminal, says the same for every computer.
- The Chat drawer's top line shows the Slack workspace's short name before the channel (`chat · acme:lab-general`).
  The [list for choosing a project's channel](guide/chat-setup.md#Choose-a-project's-channel) shows every running
  workspace as a row that Right opens and Left closes, with that workspace's channels under it.
- A session's agent can [read its project's channel back](guide/chat.md#Reading-the-channel-back), to check that a
  post went out. When you ask it to, it can
  [delete a post it made](guide/chat.md#Deleting-a-post-from-the-project's-channel) together with the files posted
  with it (a file you uploaded, or one shared elsewhere in Slack, stays), and it can
  [set a project's channel or remove it](guide/chat.md#Pairing-and-unpairing-a-project's-channel).
- Where posts in a project's channel reach the session's agent as mail,
  [a post from the Slack account that set the chat up](guide/chat.md#Mail-to-the-session) reaches the agent marked
  as that person's own words. The agent acts on it as on the same words typed in the session, except for four kinds
  of request that still need the session's own pane; the linked section lists them.
- For Codex sessions on Linux and macOS: mail from another session
  [starts a turn in an idle Codex session](guide/messaging.md#A-message-wakes-the-recipient), with nothing typed into
  it. A Codex session whose agent was started without what that needs shows `[not woken by mail]` after its name in
  [Sessions mode](guide/interface.md#The-lines-around-the-tree); every Codex session that was running when its
  computer moved to 0.7.4 shows it. `sot-fe restart <session>`, typed in a terminal on the computer that runs the
  session, starts its agent again in a new conversation. Selected text and a drawing
  [reach a Codex session](guide/drawing.md#What-the-agent-receives) too; how they show there has not yet been checked
  in a real Codex session.

Where the window and the sessions run on different computers, update both: selecting and drawing on a PDF page, the
agent's chat commands and the Codex items need 0.7.4 on the computer that runs the sessions.

Fixed:

- A file in the preview did not update when a program replaced it with a new version, and a file that changed while you
  were on another session still showed its old content when you came back.
- A session whose preview showed a page with a few large tables was slow to appear each time you switched to it.
- On a computer whose Julia startup file changes where packages are stored, the previews that use Julia never started,
  after an install that had reported success.

A computer on 0.7.3 with automatic updates on downloads 0.7.4 by itself and shows a notice in the window; the computer
changes to 0.7.4 the next time Ship of Tools is started on it. Closing the last window in the plain way ends that
computer's sessions: to keep them, quit with `Ctrl+q`, answer Yes to the question about keeping the sessions running,
and start Ship of Tools again; [the updating guide](guide/updating.md#What-updates-a-machine) says what else that
restart ends. [Running the installer](guide/updating.md#updating) once updates a computer without waiting for that.

## 0.7.3

0.7.3 was released on 2026-11-21. It adds these to 0.7.2:

- A drawer's own key now cycles it. From closed, `Ctrl+k` opens the Chat drawer, a second press makes it full
  height, and a third closes it; the REPL, Terminal and Monitor drawers do the same with their keys. At full height the status
  line shows on the drawer's top border, and each session keeps its own drawer and its height. See
  [the interface guide](guide/interface.md).
- When you step back to a session, its Chat drawer shows its channel's last messages at once while it reads the
  channel again, and you can type straight away.
- A name after `@` in a chat post [mentions that person in Slack](guide/chat.md#Mentioning-someone), and the status
  line tells you who was mentioned. A first name is enough when only one member of the Slack workspace has it.
- A session's agent can be asked to [post to its project's channel](guide/chat.md#The-agent-in-the-channel) and now
  knows how without being told the command.
- In the preview's edit mode, Up and Down move by the line you see on screen, also inside a long wrapped paragraph.
  Typing in a large file is immediate, and a selection is a dim band with the text readable on it.
- The [REPL drawer](guide/repl.md) uses the colors of Julia's own REPL, wraps long lines, and shows the colors a program
  prints. A progress meter that repaints its line updates in place. The same page lists what the drawer does not do
  with a program's output.

Fixed:

- On Windows, the launcher did not start for a user whose name has a space in it.
- When a workspace's chat stopped by itself, the Chat drawer could show `reading…` for a few seconds where the
  Connect step belongs.
- Escape on an edited file now shows its discard question, and a discard shows the file as last saved.

A computer gets 0.7.3 by [running the installer](guide/updating.md#updating) once.

## 0.7.2

0.7.2 was released on 2026-11-19. It is 0.7.1 with two faults fixed, both on a Mac; Linux and Windows behave as in
0.7.1.

- On a Mac running macOS 27, 0.7.1 opened no page in a browser: the browser showed that the server had dropped the
  connection. Pages open again.
- On a Mac, a window started from the Applications icon left no log to read. It now
  keeps its log in a file; [Troubleshooting](guide/troubleshooting.md) says where.

A Mac on macOS 27 gets both by [running the installer](guide/updating.md#updating) once.

## 0.7.1

0.7.1 was released on 2026-11-18. It adds these to 0.7.0; one feature that 0.7.0 already had is listed too, marked
so.

### Slack

- A project's Slack channel in a [Chat drawer](guide/chat.md#What-the-panel-shows) (`Ctrl+k`): messages, threads,
  posts.
- The chat is [set up from the window](guide/chat-setup.md#Connect-your-first-Slack-workspace) (`Ctrl+Shift+k`); each
  project can use a channel of a [different workspace](guide/chat-setup.md#Connect-another-Slack-workspace).
- A post from the drawer [appears in the channel as the person's own message](guide/chat.md#What-happens-when-you-post),
  from their Slack account.
- [Pictures in the channel](guide/chat.md#Pictures) show in the drawer; a click on one, or `Ctrl+o` in the drawer,
  opens it in the preview.
- From the drawer, `Ctrl+u` [posts the previewed file to the channel](guide/chat.md#Posting-a-file).
- A session's agent, when asked, can
  [post text and files to its project's channel](guide/chat.md#The-agent-in-the-channel).

### Drawing

- An image in the preview [can be drawn on](guide/drawing.md#Drawing-on-an-image) (`d`); a Claude Code session's agent
  is given the image with the drawing on it at the next prompt.
- A [blank canvas](guide/drawing.md#The-canvas) to draw on (`Shift+d`), given to the agent the same way.

### Session ordering

- Already in 0.7.0: the session strip, the row of session names above the window's bottom border, has three
  [orders](ref/keybindings.md#Default-actions), by state, alphabetical and by recent activity; `Ctrl+Shift+o` moves
  to the next.

### Other

- [Smoother scrolling](ref/config.md#display) in the preview, the agent pane and the Terminal and REPL drawers; the
  Chat drawer scrolls the same way.
- [Text selected in the preview](guide/drawing.md#Selecting-text) is given to a Claude Code session's agent at its
  next prompt.
- [SVG files](guide/previews.md#Built-in-file-types) preview as pictures.
- PDF pages and a video's poster frame preview on a computer with no poppler or ffmpeg installed:
  [Julia's copy is downloaded once](guide/previews.md#Built-in-file-types), at the first such preview.

### Fixed

Faults fixed since 0.7.0:

- A new Claude Code session stopped at a question about trusting a folder when Claude Code was at version 2.1.326.
- The agent pane could not scroll [a Claude Code session's conversation](guide/interface.md#The-Agent-Pane) when
  Claude Code used its fullscreen display.
- Keys typed in the agent pane while the window was connecting to a session were lost.
- A long line copied from the agent pane pasted as several lines, broken where the pane had wrapped it.
- When the computer that runs the sessions started up, all its sessions started at once; they now
  [start a few seconds apart](guide/interface.md#The-lines-around-the-tree).
- A zoomed PDF page could show the words "binary file" in place of the page.

### Updating

- Each computer on 0.7.0 [downloads 0.7.1 by itself](guide/updating.md#What-updates-a-machine), and the window shows
  a notice.
- A computer changes to the downloaded version the next time the Ship of Tools window is launched on it, or its
  service is restarted.
- [Running the installer](guide/updating.md#updating) updates a computer without waiting for that.
- Sessions keep running through the update; each session's Julia REPL starts again, without its variables.
- A session started on 0.7.0 is given a drawing or a selection only after it is
  [ended and started again](guide/drawing.md#When-the-window-says-held).
- The chat, a drawing and a selection need 0.7.1 on the computer that runs the sessions and on the computer with the
  window.
- The window's bottom border reads `fe <version> · be <version>`: the window's version, then that of the service that
  runs the shown session.
