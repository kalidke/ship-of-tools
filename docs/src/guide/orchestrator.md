# Agent Sessions

An agent session is a Claude Code or Codex process running in a workspace on
the **backend daemon**: you describe what you want in the agent pane, and it
reads code, writes code, and runs code in the workspace's [REPL](repl.md) to
get there. For the pane itself, see
[The agent pane](interface.md#The-Agent-Pane).

Each session runs Claude Code, Codex or a plain shell, and brings that agent's
own tools and context management. A session belongs to a workspace on the
backend, so it sits alongside project state and survives a frontend restart.
Several sessions run concurrently, one per workspace, across machines, and
message each other over the [inter-agent communication system](messaging.md).
You start and switch them from [Sessions mode](modes.md). A dedicated
**Agents mode** (tasks, timeline, step detail) is not built.

**On a Windows host**, Ctrl+Enter opens a Codex prompt with scrollback.
Its first turn joins the mail network, reads any handoff and polls once.
With `[Manual mail]` you can ask it to send or check messages. If `[No handle]`
persists, check the pane for a startup error. The row shows its work state
and checks mail before ending a turn. Windows Codex lacks idle wake, row
skills and selection sharing.

## What Ship of Tools adds to the agent

The installer gives each agent CLI a set of skills and hooks (listed under
[What the installer changes](@ref install-footprint)). For Claude Code, a session Ship of Tools starts
adds the row skills and work-state hooks. The four onboarding skills also load globally.

- **Skills** that call small command-line tools: `julia-repl` runs code in the
  session's REPL ([How agents use the REPL](@ref agents-repl)), `show-result`
  puts a file in your preview pane or opens a page in your browser, and
  `sot-comm` sends messages to other sessions. Claude Code gets all of them.
  Codex sessions get `sot-comm`, `sot-session-start`, `sot-chat-post` and `sot-chat-pair`.
  A `ccx` launch also enables the `sot-row` plugin, which includes the REPL and preview skills.
- **Hooks** that report the session's work state (working, blocked, done),
  which is what colours its row. See [Work-state colours](../concepts/work-state.md).

## Permission mode

Sessions created from the window start their agent with:

- **Claude Code**: `claude --permission-mode auto`.
- **Codex** runs with `--dangerously-bypass-approvals-and-sandbox` and
  `--dangerously-bypass-hook-trust`. This disables command approvals and
  sandboxing and allows enabled hooks to run without a trust check.
  `--no-alt-screen` keeps output in the main screen for scrollback.

Claude Code's auto mode is not a bypass. It runs without routine permission
prompts, but a separate classifier model reviews each action before it runs and
blocks anything that goes beyond your request, targets infrastructure it does
not recognize, or looks driven by hostile content; your own `ask` rules still
prompt. See Claude Code's
[permission modes](https://code.claude.com/docs/en/permission-modes).

Folder consent is separate. On Windows the daemon records the selected folder
in `$CODEX_HOME/config.toml` (by default `~/.codex/config.toml`) only under
the declared trusted prefix. It preserves existing entries. If Codex asks
about a folder, decide in the pane. On Linux and macOS the `ccx` launcher
records the session directory as trusted.

The daemon sets the launch flags for Claude Code and Windows Codex. On Unix,
`ccx` sets the Codex flags. Ship of Tools adds no permission
tiers or action gating of its own on top.

## See also

- [The REPL](repl.md) — the session the agent runs code in.
- [Running several agents](agents.md) — creating, switching and watching
  sessions.
