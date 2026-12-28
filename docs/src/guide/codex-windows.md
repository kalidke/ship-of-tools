# Codex on Windows

Press **Ctrl+Enter** in the session picker to start Codex in the selected folder.
The host running the session determines what works, even when the window is on another computer.

## Before you start

A Codex row bypasses command approvals, the sandbox and hook trust. Choose a folder whose
contents you trust. The Windows launcher normally declares your home folder as the trusted
prefix in `%LOCALAPPDATA%\sot\config\settings.toml` under `[trust]`. For a folder inside that
prefix the daemon can record trust in `$CODEX_HOME/config.toml`, normally `~/.codex/config.toml`.
It keeps existing answers. It writes no sandbox setting.

**Read both screens before pressing Enter.** Outside the declared prefix, Codex may first ask
whether you trust the folder. On Windows 11, Codex 0.179.0 with no Windows sandbox setting
then displayed **Set up the Codex agent sandbox**. Enter accepted the first option, which
requests Administrator rights and can change the computer. Check the selected option before
continuing. A test with a prepared trust entry showed neither screen.

## What the row does

Codex opens in the agent pane with scrollback. Its first turn joins the mail network, reads
any UTF-8 handoff and checks mail once. The first poll can leave mail unread
if the inbox is busy or too much arrived for one poll. Ask Codex to poll again.
Sessions shows `[No handle]` until the agent confirms its name.
If that mark persists, read the error in the pane. Check the installed `sot-session-start`
and `sot-comm` skills, Git for Windows and jq.

After the join, Sessions shows the [work state](../concepts/work-state.md) and its reason.
Codex tells the daemon which conversation to wake at session start and on each prompt.
When [mail arrives](messaging.md#A-message-wakes-the-recipient), the daemon asks that conversation
to poll through Codex's queue. Your draft stays in the pane. A busy turn checks mail again at Stop.

Use `/resume` to switch conversations. A clear, compaction or resume can restore the handle,
handoff and open question without joining again. If Codex loads a conversation without a start
event, send a prompt there so the next wake goes to it.

- **`[not woken by mail]`** means the daemon has no readable conversation ID for this run.
  This can be normal for the first few seconds while the session starts and sends its ID.
  Ask the session to check its mail. If the mark persists, check `/hooks` and the requirements
  below. `sot-fe restart` cannot repair this on Windows.
- **`[mail waits]`** means the conversation was interrupted. Type a prompt there. Codex can
  take a stored request when that turn finishes.

## Selections and drawings

[Select text or draw in the preview](drawing.md). Each prompt carries the current selection
once, including the first prompt after a reset or resume. A drawing gives Codex a line asking
it to open the PNG. Whether it opens the picture on its own still needs a live check.

If the window says `held`, send a prompt. A restart also needs a hook to identify
the conversation again. The selection is saved. After the hook runs, the window reports a new
selection as shared. Replacing or
clearing a selection before the next prompt keeps the old one out of it.

## Row skills

A Windows row adds `decision-page`, `julia-repl`, `project-log`, `show-result`, `sitrep`,
`sot-shared` and `sot-status` to the four global Codex skills. Plain Codex with its default settings
leaves out these seven. Ask the row to preview a figure, open a page or tell you which
file is in view. For a clipboard copy, ask for the text as the whole reply and type
`/copy`. Direct copying needs a Unix terminal device.

Some commands take a file for a label, caption or other text. When the skill asks for UTF-8
without a byte order mark or a final newline, set `$path` to the full file name and `$text`
to the exact text. Windows PowerShell 5.1 can write it without adding either.

```powershell
[IO.File]::WriteAllText($path, $text, [Text.UTF8Encoding]::new($false))
```

The `widget` skill is not there yet, since its commands have not been checked from PowerShell. [Its page in this manual](widgets.md)
says the same things, and a job sets a widget by writing its file.

The `worktree` skill remains unavailable. It makes a session handle from the folder
name. Spaces and accented letters can prevent registration after the checkout is
created. Git Bash also cannot guarantee that a copied link stays a link. Open an
existing checkout as a separate row in the picker.

## What the host needs

Install `codex.exe` or install `@openai/codex` globally with npm. Put the program or the
npm shim folder on the daemon's `PATH`. The daemon checks absolute entries in order, including
folders inside the project. It skips empty and relative entries. A stale shim can hide a later
installation. The supported npm layout has `node_modules/@openai/codex` beside the shim, with
`node.exe` beside the shim or elsewhere on the absolute search path.

The daemon checks the package manifest and `bin/codex.js`. Node runs that launcher and stays
as the native Codex program's parent. Ship of Tools adds no launcher process of its own.
If npm omitted the optional platform package, the launcher reports the missing dependency in
the pane. Reinstall with optional dependencies enabled. Use a CLI that accepts `--no-daemon`
and the [launch flags](../start/install.md#How-agent-sessions-are-launched). The flags were
checked with Codex 0.179.0.

Install Git for Windows and put `jq.exe` on the daemon's `PATH`. The daemon looks for
Git Bash through Git's `cmd`, `bin` or `usr/bin` folders on that path, then in
`%ProgramFiles%\Git`. If the daemon cannot find Git Bash, it refuses to create the row.
The skills that run Git commands need `git.exe` on the inherited `PATH` even when the daemon
finds Bash in its standard location. Add Git's `cmd` folder to the daemon's `PATH`. The hooks
require Windows PowerShell 5.1. The row supplies its path in `CODEX_POWERSHELL_PATH`
and refuses to start if the shell is missing. Which shell Codex chooses when pwsh is
also installed remains unverified. In `/hooks` look for two commands for `SessionStart`,
three for `UserPromptSubmit` and one each for `PermissionRequest`, `PostToolUse`, `Stop` and `Interrupt`.
For automatic wake, `codex queue --help` must list `--thread` and `--message`. Delivery in
an installed Windows session still needs a live check.
See [Install details](../start/install.md) for plugin files and removal.
