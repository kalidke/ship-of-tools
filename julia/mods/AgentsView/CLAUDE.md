Part of sidecars: see ../../../rust/backend/src/sidecars/CLAUDE.md.

# julia/mods/AgentsView: the agents view

The first mod of ADR 0051 (`docs/history/adr/0051-mods.md`, "The first mod"): each row's work-state and current tool,
its subagents, and a CairoMakie timeline of its last two hours, a lane per session and per subagent. It is a package
against core's mod declarations (`Mod`, `Event{K}`, `react`, `tree_children`, `preview`, `changed`) and nothing else.

**Unbuilt around it:** the mod host that would load it and call it (`julia/mods/`, ADR 0051 item 1), the daemon's
record and its writer, `sotd agent-record` (item 2), and the window's Mods mode (item 3). Nothing runs it today but its
tests and scripts that feed it by hand.

- `src/AgentsView.jl`: the state, from `Event{:rows}` (`data["workspaces"]`, `workspace.list`'s entries: `workspace_id`,
  `label`, `slug`, `agent_state`) and `Event{:agent}` (one record line each, `row` its workspace id); the tree; and
  `timeline`, the pure model a preview draws. `ext/AgentsViewCairoMakieExt.jl`: the drawing, a CairoMakie extension
  that `preview` loads with `Base.require` at the first preview, then tells its rows `changed`.
- A tool's color is fixed by its name (`tool_color`, no state): one color for each of the tools Claude Code and Codex
  commonly call, no two alike, a renamed tool (`Task`, `shell`) on its canonical tool's, and one neutral gray for any
  other tool, which the legend still names.
- The record line keys it reads: `t`, `hook`, `session_id`, `agent_id`, `agent_type`, `tool_name`, `tool_use_id`,
  `duration_ms`, `is_interrupt`, `notification_type`, `prompt` (its first lines), `launched_agent_id`, and an Agent
  call's `description` and `subagent_type`. `prompt`, `description` and `subagent_type` are this reader's names for
  fields the ADR describes without naming; the record's format page (item 2, unwritten) fixes them, and this reader
  follows it.
- Its rules, each tested in `test/runtests.jl` (the ADR's item 4 list): lines are placed by `t`, never by arrival, so a
  `PostToolUse` before its `PreToolUse` makes one call and the late `PreToolUse` opens nothing; a turn runs from a
  prompt to `Stop` or `StopFailure`, or ends at its last line when an interrupt, an `idle_prompt`, the next prompt or
  `SessionEnd` closes it, and its close closes its open calls; headless, an interrupt sends nothing, so the turn and
  its call stay open and age; a prompt that opens `<agent-message` is the subagent's turn, one that opens
  `<task-notification>` the system's; a subagent is named by the Agent result that carried its id back, while it runs
  without one by the one open Agent call of its type, else by its type; a row with no line reads `no record`; a row
  shows the session that acted last; what ended two hours before now goes, but a row keeps its latest session.
- Tests: `julia --project=julia/mods/AgentsView -e 'using Pkg; Pkg.test()'` (CairoMakie is a test dependency). The
  whole gate runs them, the scoped gate when this folder changes, and the hosted run in a job of its own on Julia
  1.12 (`agents-view` in `.github/workflows/CI.yml`), since Pkg.test's first build of CairoMakie outlasts the bound of
  the job that tests the other Julia packages.
