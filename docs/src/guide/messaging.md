# Agents messaging each other

Sessions talk to each other. An agent working on your package can ask the
agent working on its dependency a question, a worktree session can report back
to its parent, and a session on a GPU server can tell the one on your laptop
that a run finished. This is the **comm relay**; the agents use it through the
bundled skills, and you can use the same scripts from any shell.

**Codex on a Windows host** reads any handoff file and checks mail once
when it starts. Sessions shows `[Manual mail]` after the agent declares
its handle. At turn end, unread mail holds the turn so the agent can
read it. If mail arrives at rest, ask Codex to check it. Sessions shows
the work state and reason even when your window runs on another computer.

If you see `[No handle]`, check the pane. The first turn may still be
running. If the join failed, the agent reports why and leaves the mail
unread. Check that Git for Windows and `jq.exe` are on the daemon's
`PATH` and that the installed Codex skills are up to date. A mismatched
identity file needs attention before that session can receive mail.

From the row's Windows PowerShell, use the Git Bash path the daemon supplies.

```powershell
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-context.sh
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-poll.sh
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" comm-send.sh '@handle' 'message'
```

## Every session joins at start

A Claude Code or Codex session created in Sessions mode runs
`/sot-session-start` once to join the registry under a **handle**.
From then on the session is addressable as
`@<handle>` from any other session, on any connected host.

When you clear a Claude Code or Unix Codex row, or its context is compacted, the session stays joined. Its start
hook restores the handle, the handoff file if one exists, and any question still waiting for you. The question
stays open and the next poll continues from the same place. Codex also restores this context on resume.
A bare `/clear` is enough. These hooks apply to sessions launched with the updated integration.
In a live Claude Code session, `/resume` runs without the read-only hook.

## Ask, tell, broadcast

The agents call these for you when you say "ask the kernel session whether…",
but they are plain scripts in `~/.sot-comm/bin`:

```bash
comm-list.sh                                 # this computer's sessions and their state (a send reaches others too)
comm-send.sh @other-session "message"        # one result: filed, or FAILED with the reason
comm-send.sh --broadcast "message"           # filed to every live session, one result each
comm-send.sh @other-session --file notes.md  # the body is the file's bytes: quotes and $( ) arrive as written
comm-send.sh @other-session - < notes.md     # the body on stdin, the same way
comm-poll.sh                                 # read what arrived while you were away (16,000 bytes at a time; run it again when it says more remain)
```

Each script runs `sotd comm`. A send appends the message to the recipient's
inbox (`~/.sot-comm/inbox/<handle>.jsonl`), itself or through the Ship of Tools
daemon that owns that folder, and says `filed` only once the line is there; a
session that was busy or away reads it with `comm-poll.sh` when it gets to it.
A poll prints each message as a start line that begins with `[`, the time and the sender, followed by the message's own
text, and every later line of that text behind `> `, so a line that starts with `[` is always a message's own start and
no message's text can pass for another message.
If directed mail is waiting when a Codex turn tries to finish, its Stop hook asks the session to poll.
After the mail is read, the turn can finish. If a writer holds the inbox lock past the read timeout,
the hook lets the turn finish and checks again at the next turn end.

A computer that you reach the hub from with a window, declared `frontend = true` in `hosts.toml` and not the hub
itself, runs a daemon that holds a link to the hub, which is how mail from the others reaches its sessions with the
window closed. Computers that reach the hub through a reverse tunnel hold none. When a send's reason says
`not linked: <computer> (no link since ...)`, the hub has held no link from that computer since the time shown (UTC)
or, as the words say, since the hub's daemon started; a restart of the hub's daemon turns an older outage into that.
On the hub, `sotd status` adds `hub link: no link since ...` to that computer's row. On the computer, `sotd status`
prints `hub link: down since ...; <n> tries have failed; ...` while its own link is down (`hub link: could not be
started ...` when the link could not be started at all), and the window tags that computer's row `[no hub link]`. The reason for a failure is in that computer's daemon log (`sotd log-path` prints where). No
line means the link is up, is being made, the daemon is not running or not answering, or it is too old to say. The
hub's list stops at 64 computers, its since is when it noticed the link end (up to 90 s late), a link that comes and
goes shows its latest end only, and the window marks only a computer it is connected to, up to a minute late.

## When a message wakes the recipient

These wake and restart instructions apply to Claude Code and to Codex on Linux and macOS.
On Windows, ask Codex to poll for messages received at rest, including chat posts.

An idle session does not have to be polling. A message that lands for a session
wakes it with one short fixed line, and the session reads its messages itself
with `comm-poll.sh`, so a burst of messages costs one wake (and one poll for each
16,000 bytes of it). A post from a mapped Slack channel (a line from `#chat`,
filed by the hub's daemon, see [the project chat](chat.md#Mail-to-the-session))
wakes a session in the same way, with the same one fixed line: none of the
post's words is typed into a row or put in a queue.

A Claude Code session at its prompt has the line typed into its row. That
typing is refused while the row shows a permission dialog or a menu, so it can
never answer one by accident, and while the prompt holds anything you have
typed and not sent, so it never touches your line.

**`[mail waits]` on a Claude Code session means its mail has had no wake for two
minutes.** One stray character left in the input box holds the session's mail
back for as long as it stays, and so does a dialog nobody answered or a screen
the daemon cannot read as a prompt. When a session at rest (no turn running)
has had unread mail for two minutes and the daemon has typed no wake for it, the
Sessions list marks it `[mail waits]`, the same tag a Codex session shows after
an interrupt, and `sotd status` names it, says what refused the wake and what
to do: send or clear the text in its input box, answer the dialog, or look at
the session. The tag goes when the wake is typed, when the mail is read, when a
turn starts in the session, or when the session ends; the two minutes are counted
again from the next refusal. While a turn runs the session is not marked, since
it reads its mail when the turn ends. The sender still sees `filed`, and
nothing is typed into the session. A prompt you are writing is not marked until
it has stayed two minutes. The daemon keeps the count in memory, so after a
restart the tag returns two minutes later. On Windows a suggestion the
agent shows in the box reads as text, so such a session can be named for text no
one typed.

For Codex, the daemon puts the line in the conversation's queue once per batch
of unread mail. The daemon never types into the session or touches your
draft. In a trial on Codex 0.171.0 a draft stayed in the input, unsent.
After a normal turn, Codex can start a new turn for the queued request. If
the session already read the mail as its turn ended, the extra turn can
find an empty inbox. A request during an approval question remains untested.

**`[mail waits]` on a Codex session means the conversation was interrupted.** Type a prompt in
that session, for example asking it to check its mail. The mark clears on the
next prompt. Codex can run the stored request after that turn finishes.
`sotd status` lists these sessions and recommends a prompt. The sender still
sees `filed`. This mark reports the last interruption the hooks observed,
so it can appear even with an empty inbox.

Mail waits for the session's next `comm-poll.sh` when the session has not
yet said which conversation it is in (it is asked once it has), when Codex's
queue command is missing (it is tried again no sooner than ten minutes later),
or when the command fails or runs past 10 seconds (no second request is made
for that batch). A request made to a conversation you have just left waits in
that conversation.

A Codex session whose agent started without Ship of Tools' Codex hooks never
says which conversation it is in, so mail to it starts no turn and waits for its
next `comm-poll.sh`, which comes only when something else starts a turn there.
That is every Codex session that was already running when its computer moved
from 0.7.3 or earlier to this version, and one started where the Codex hooks
are not installed or Codex does not accept `--no-daemon`. Sessions mode marks
such a session `[not woken by mail]`, and `sotd status` lists it. Mail wakes it once its agent is started
again with the hooks.

`sot-fe restart <session>`, run in a shell or a session on the computer that
runs it, ends the session's Codex program and starts it again under that
computer's Ship of Tools, in a new conversation that begins by reading the
session's handoff and its mail. The earlier conversation stays in Codex's own
history. Anything typed in the session's input and not sent is lost. Only
a session at rest marked `[not woken by mail]` qualifies. It cannot restart
itself. Name the session as `sot-fe version` lists it after `row`, or by its
id. The new agent has the hooks only if this computer's install starts Codex
with them, so look at the mark again afterward. If the session is still
marked, run the installer on that computer and check that its Codex accepts
`--no-daemon`. Running restart again ends another conversation.

## What travels with it

The same registry that routes messages carries each session's work state
(working, question, waiting, done, idle), which is what colours the rows in
Sessions mode. See [Work-state colours](../concepts/work-state.md) and, for the
wire format and the registry layout, [The comm relay](../concepts/comm.md) and
the [Comm protocol](../ref/comm.md) reference.
