# The agents view's done list (ADR 0051, Build, item 4): synthetic record lines, shaped as Claude Code's hook inputs
# project into the record, replayed into the view, and the tree, the spans, the timeline and its PNG that come out. No
# host: the tests stand in for it, calling `react` in arrival order and taking `changed` with a method of their own.

using Test
using JSON3
using ConceptExplorerCore
import ConceptExplorerCore: react, tree_children, preview
using AgentsView
using AgentsView: Agents, OPEN, timeline

const CHANGED = Vector{Vector{String}}()
ConceptExplorerCore.changed(::Agents, ids::AbstractString...) = (push!(CHANGED, collect(String, ids)); nothing)

const T0 = 1_765_000_000_000                                   # the record's clock, in milliseconds
const S1 = "5f0c6a52-1111-4000-8000-000000000001"
const S2 = "9a7b3c10-2222-4000-8000-000000000002"
const MIN = 60_000

line(t; kw...) = JSON3.write(Dict{String,Any}("v" => 1, "t" => T0 + t, "agent" => "claude",
                                              (String(k) => v for (k, v) in kw)...))
function replay!(m, row, lines)
    for s in lines
        d = JSON3.read(s, Dict{String,Any})
        react(m, Event{:agent}(row, d["t"], d))
    end
end
rows!(m, t, rows...) = react(m, Event{:rows}(nothing, T0 + t, Dict{String,Any}("workspaces" =>
    [Dict{String,Any}("workspace_id" => id, "label" => label, "agent_state" => st) for (id, label, st) in rows])))
tick!(m, t) = react(m, Event{:tick}(nothing, T0 + t, Dict{String,Any}()))
labels(m, id = "") = [n.label for n in tree_children(m, id)]
prompt(t, s, text) = line(t; hook = "UserPromptSubmit", session_id = s, prompt_id = "p$t", prompt = text)
pre(t, s, tool, id; kw...) = line(t; hook = "PreToolUse", session_id = s, tool_name = tool, tool_use_id = id, kw...)
post(t, s, tool, id, dur; hook = "PostToolUse", kw...) =
    line(t; hook, session_id = s, tool_name = tool, tool_use_id = id, duration_ms = dur, kw...)

hexrgb(h) = Tuple(parse(Int, h[i:i+1]; base = 16) / 255 for i in (2, 4, 6))

# The spans the state holds, relative to T0, `:open` for what has not ended.
at(t) = t == OPEN ? :open : t - T0
lane(m, row, k) = m.rows[row].lanes[k]
calls(m, row, k) = sort!([(c.tool, at(c.t0), at(c.t1)) for c in values(lane(m, row, k).calls)]; by = x -> x[2])
turns(m, row, k) = [(x.by, at(x.t0), at(x.t1)) for x in lane(m, row, k).turns]
outcome(m, row, k, id) = lane(m, row, k).calls[id].outcome

# Two Agent calls, one in the background and one in the foreground, as 2.1.340 sends them: each start before the
# Agent result that names it.
probes() = [prompt(0, S1, "two probes"),
            pre(1000, S1, "Agent", "u1"; description = "bg probe", subagent_type = "general-purpose"),
            pre(1100, S1, "Agent", "u2"; description = "fg probe", subagent_type = "Explore"),
            line(1200; hook = "SubagentStart", session_id = S1, agent_id = "a1", agent_type = "general-purpose"),
            post(1210, S1, "Agent", "u1", 210; description = "bg probe", subagent_type = "general-purpose",
                 launched_agent_id = "a1"),
            line(1300; hook = "SubagentStart", session_id = S1, agent_id = "a2", agent_type = "Explore"),
            pre(2000, S1, "Bash", "s1"; agent_id = "a1", agent_type = "general-purpose"),
            post(2500, S1, "Bash", "s1", 500; agent_id = "a1", agent_type = "general-purpose"),
            pre(2100, S1, "Grep", "s2"; agent_id = "a2", agent_type = "Explore")]
# A session started from the row's shell, in the same row.
nested() = [line(205_000; hook = "SessionStart", session_id = S2, source = "startup"),
            prompt(205_100, S2, "inner"), pre(205_200, S2, "Read", "n1")]
# Both end; the background one's hand-back reaches the main session as a prompt of the subagent's.
handbacks() = [line(299_000; hook = "SubagentStop", session_id = S1, agent_id = "a2", agent_type = "Explore"),
               post(300_000, S1, "Agent", "u2", 298_900; description = "fg probe", subagent_type = "Explore",
                    launched_agent_id = "a2"),
               line(310_000; hook = "SubagentStop", session_id = S1, agent_id = "a1", agent_type = "general-purpose"),
               prompt(311_000, S1, "<agent-message from=\"a1\">\nreport: sub-bg\nsecond line\nthird\nfourth")]
# A turn opened 10 hours before T0, in the previous UTC day's file, still open.
const YESTERDAY = -10 * 60 * MIN
overnight() = [line(YESTERDAY; hook = "SessionStart", session_id = S1, source = "startup"),
               prompt(YESTERDAY + 1000, S1, "the overnight run"),
               pre(YESTERDAY + 2000, S1, "Bash", "u1"; summary = "julia run.jl"),
               line(1000; hook = "PreCompact", session_id = S1, trigger = "auto")]

@testset "agents view: state and tree" begin
    @testset "two rows, and a turn with tool calls" begin
        m = Agents()
        rows!(m, 0, ("rowA", "alpha", "working"), ("rowB", "beta", "idle"))
        @test CHANGED[end] == [""]
        replay!(m, "rowA", [line(0; hook = "SessionStart", session_id = S1, source = "startup"),
                            prompt(1000, S1, "fix the parser\nand its tests"),
                            pre(2000, S1, "Read", "u1"; summary = "src/parse.jl"),
                            post(2100, S1, "Read", "u1", 100),
                            pre(3000, S1, "Bash", "u2"; summary = "make test")])
        @test CHANGED[end] == ["", "rowA"]
        tick!(m, 33_000)
        @test labels(m) == ["alpha · working · Bash 30s", "beta · idle · no record"]
        replay!(m, "rowA", [post(63_000, S1, "Bash", "u2", 60_000), line(64_000; hook = "Stop", session_id = S1)])
        @test labels(m)[1] == "alpha · working"                # the turn is closed: no tool, whatever the work-state
        @test turns(m, "rowA", S1) == [(:person, 1000, 64_000)]
        @test calls(m, "rowA", S1) == [("Read", 2000, 2100), ("Bash", 3000, 63_000)]
        @test m.rows["rowA"].prompt == "fix the parser"
        @test isempty(m.rows["rowB"].lanes)
    end

    @testset "a PostToolUse that arrives before its PreToolUse" begin
        m = Agents()
        rows!(m, 0, ("r", "r", "working"))
        replay!(m, "r", [prompt(0, S1, "go"), post(5000, S1, "Edit", "u1", 4000), pre(1000, S1, "Edit", "u1")])
        @test calls(m, "r", S1) == [("Edit", 1000, 5000)]
        @test outcome(m, "r", S1, "u1") == :ok
        @test labels(m) == ["r · working · turn 5s"]           # the late PreToolUse opened nothing
    end

    @testset "an interrupt during a tool, and one with no next prompt" begin
        m = Agents()
        rows!(m, 0, ("r", "r", "working"))
        replay!(m, "r", [prompt(0, S1, "long job"), pre(2000, S1, "Bash", "u1"),
                         post(8000, S1, "Bash", "u1", 6000; hook = "PostToolUseFailure", is_interrupt = true)])
        @test outcome(m, "r", S1, "u1") == :interrupted
        @test turns(m, "r", S1) == [(:person, 0, 8000)]         # closed at its last line, with no Stop
        replay!(m, "r", [prompt(120_000, S1, "again")])
        @test turns(m, "r", S1)[2] == (:person, 120_000, :open)

        # Headless, an interrupt sends nothing (premises, 2.1.340): the turn and its call stay open and age.
        m = Agents()
        rows!(m, 0, ("r", "r", "idle"))
        replay!(m, "r", [prompt(0, S1, "long job"), pre(2000, S1, "Bash", "u1")])
        tick!(m, 602_000)
        @test labels(m) == ["r · idle · Bash 10m"]
        @test calls(m, "r", S1) == [("Bash", 2000, :open)]
        replay!(m, "r", [prompt(700_000, S1, "are you there")])      # the next prompt closes it at its last line
        @test turns(m, "r", S1)[1] == (:person, 0, 2000)
        @test outcome(m, "r", S1, "u1") == :closed
        # So does an idle_prompt notification, and a SessionEnd.
        replay!(m, "r", [pre(701_000, S1, "Grep", "u2"), line(800_000; hook = "Notification", session_id = S1,
                                                              notification_type = "idle_prompt", message = "waiting")])
        @test turns(m, "r", S1)[2] == (:person, 700_000, 701_000)
        replay!(m, "r", [prompt(900_000, S1, "last"), line(905_000; hook = "SessionEnd", session_id = S1, reason = "other")])
        @test turns(m, "r", S1)[3] == (:person, 900_000, 900_000)
        @test at(lane(m, "r", S1).t1) == 905_000
    end

    @testset "a denied tool call" begin
        m = Agents()
        rows!(m, 0, ("r", "r", "working"))
        replay!(m, "r", [prompt(0, S1, "push it"), pre(1000, S1, "Bash", "u1"),
                         line(1500; hook = "PermissionDenied", session_id = S1, tool_name = "Bash", tool_use_id = "u1")])
        @test outcome(m, "r", S1, "u1") == :denied
        @test calls(m, "r", S1) == [("Bash", 1000, 1500)]
        @test labels(m) == ["r · working · turn 1s"]           # the call ended; the turn goes on
    end

    @testset "a background and a foreground subagent, and a nested session" begin
        m = Agents()
        rows!(m, 0, ("r", "r", "working"))
        replay!(m, "r", probes())
        @test CHANGED[end] == ["", "r", "r/a2"]
        tick!(m, 200_000)
        # The background one by the Agent result that carried its id; the foreground one, still running, by the one
        # open Agent call of its type.
        @test labels(m, "r") == ["bg probe · running · 3m", "fg probe · running · 3m"]
        @test [n.id for n in tree_children(m, "r")] == ["r/a1", "r/a2"]
        @test tree_children(m, "")[1].has_children
        @test calls(m, "r", "a1") == [("Bash", 2000, 2500)]
        # The nested session is a lane of its own, and the row shows the session that acted last.
        replay!(m, "r", nested())
        @test labels(m) == ["r · working · Read 0s"]
        @test Set(keys(m.rows["r"].lanes)) == Set([S1, S2, "a1", "a2"])
        replay!(m, "r", handbacks())
        tick!(m, 320_000)
        @test labels(m, "r") == ["bg probe · done · 0m", "fg probe · done · 0m"]
        @test all(n -> n.payload["dim"], tree_children(m, "r"))
        @test turns(m, "r", S1)[end] == (:subagent, 311_000, :open)
        @test lane(m, "r", "a1").handback == "report: sub-bg\nsecond line\nthird"
        @test (at(lane(m, "r", "a1").t0), at(lane(m, "r", "a1").t1)) == (1200, 310_000)
        @test m.rows["r"].prompt == "inner"                    # a hand-back is not the person's prompt
        @test labels(m)[1] == "r · working · turn 9s"          # the hand-back's session acted last
        tick!(m, 320_000 + 61 * MIN)                            # ended more than an hour ago: out of the tree
        @test isempty(tree_children(m, "r"))
    end

    @testset "a background task's notification opens a turn of the system's" begin
        m = Agents()
        rows!(m, 0, ("r", "r", "idle"))
        replay!(m, "r", [prompt(0, S1, "run it in the background"), line(5000; hook = "Stop", session_id = S1),
                         prompt(34_000, S1, "<task-notification>\n<task-id>b1</task-id>"),
                         line(36_000; hook = "Stop", session_id = S1)])
        @test turns(m, "r", S1) == [(:person, 0, 5000), (:system, 34_000, 36_000)]
        @test m.rows["r"].prompt == "run it in the background"
    end

    @testset "a row with no record" begin
        m = Agents()
        rows!(m, 0, ("r1", "one", "working"), ("r2", "two", ""))
        @test labels(m) == ["one · working · no record", "two · no record"]
        @test tree_children(m, "")[2].payload == Dict{String,Any}()
        @test tree_children(m, "")[1].payload["color"] == "working"
    end

    @testset "a host restart with a turn opened the day before" begin
        live = Agents()
        rows!(live, YESTERDAY, ("r", "r", "working"))
        replay!(live, "r", overnight())
        tick!(live, 2000)
        restarted = Agents()                                    # a fresh host: history from the cursors, then live
        rows!(restarted, 2000, ("r", "r", "working"))
        replay!(restarted, "r", overnight())
        tick!(restarted, 2000)
        @test labels(restarted) == labels(live) == ["r · working · Bash 10h"]
        @test turns(restarted, "r", S1) == [(:person, YESTERDAY + 1000, :open)]
        @test calls(restarted, "r", S1) == [("Bash", YESTERDAY + 2000, :open)]
    end

    @testset "ages are told changed once a minute, and what ended before the window goes" begin
        m = Agents()
        rows!(m, 0, ("r", "r", "idle"))
        replay!(m, "r", [prompt(0, S1, "x"), pre(100, S1, "Read", "u1"), post(200, S1, "Read", "u1", 100),
                         line(300; hook = "Stop", session_id = S1)])
        n = length(CHANGED)
        tick!(m, MIN)
        @test CHANGED[end] == ["", "r"] && length(CHANGED) == n + 1
        tick!(m, MIN + 30_000)
        @test length(CHANGED) == n + 1
        tick!(m, 3 * 60 * MIN)
        @test isempty(lane(m, "r", S1).calls)
        @test labels(m) == ["r · idle"]                         # its latest session kept: never "no record"
    end
end

# A timeline's bars of the given kinds, relative to T0: a call as its tool's name, the rest as their kind.
bars(tl, kinds...) = sort!([(b.kind == :call ? b.label : b.kind, b.t0 - T0, b.t1 - T0, b.open)
                            for b in tl.bars if b.kind in kinds]; by = x -> x[2])

@testset "agents view: timeline and preview" begin
    @testset "a row's timeline: its lane, turns, calls and title over the last two hours" begin
        m = Agents()
        rows!(m, 0, ("rowA", "alpha", "working"), ("rowB", "beta", "idle"))
        replay!(m, "rowA", [prompt(1000, S1, "fix the parser\nand its tests"), pre(2000, S1, "Read", "u1"),
                            post(2100, S1, "Read", "u1", 100), pre(3000, S1, "Bash", "u2")])
        tick!(m, 63_000)
        tl = timeline(m, "rowA")
        @test tl.lanes == ["session 5f0c6a52"]
        @test tl.to == T0 + 63_000 && tl.to - tl.from == 2 * 60 * MIN
        @test bars(tl, :person) == [(:person, 1000, 63_000, true)]          # open: drawn to now
        @test bars(tl, :call) == [("Read", 2000, 2100, false), ("Bash", 3000, 63_000, true)]
        @test tl.title == "alpha · working · Bash 1m · fix the parser"
        @test isempty(timeline(m, "rowB").bars)
        @test timeline(m, "nosuchrow") === nothing && timeline(m, "rowA/nosuchagent") === nothing
    end

    @testset "subagents and a nested session: a lane each, in order, and a subagent's own timeline" begin
        m = Agents()
        rows!(m, 0, ("r", "r", "working"))
        replay!(m, "r", [probes(); nested(); handbacks()])
        tick!(m, 320_000)
        tl = timeline(m, "r")
        @test tl.lanes == ["session 5f0c6a52", "session 9a7b3c10", "bg probe", "fg probe"]
        @test (:person, 0, 300_000, false) in bars(tl, :person)
        @test bars(tl, :subagent) == [(:subagent, 311_000, 320_000, true)]
        @test bars(tl, :run) == [(:run, 1200, 310_000, false), (:run, 1300, 299_000, false)]
        sub = timeline(m, "r/a1")
        @test sub.title == "bg probe · general-purpose · done"
        @test sub.lanes == ["bg probe"]
        @test sub.note == "report: sub-bg\nsecond line\nthird"
        @test [(b.kind, b.label) for b in sub.bars] == [(:run, ""), (:call, "Bash")]
    end

    @testset "a turn opened the day before is drawn open across the whole window" begin
        m = Agents()
        rows!(m, 2000, ("r", "r", "working"))
        replay!(m, "r", overnight())
        tick!(m, 2000)
        tl = timeline(m, "r")
        @test bars(tl, :person) == [(:person, tl.from - T0, 2000, true)]
        @test bars(tl, :call) == [("Bash", tl.from - T0, 2000, true)]
    end

    @testset "what ended before the window is not drawn" begin
        m = Agents()
        rows!(m, 0, ("r", "r", "idle"))
        replay!(m, "r", [prompt(0, S1, "x"), pre(100, S1, "Read", "u1"), post(200, S1, "Read", "u1", 100),
                         line(300; hook = "Stop", session_id = S1)])
        tick!(m, 3 * 60 * MIN)
        @test isempty(timeline(m, "r").bars) && isempty(timeline(m, "r").lanes)
    end

    @testset "a tool's color is fixed by its name" begin
        named = collect(keys(AgentsView.TOOL_COLORS))
        @test length(named) >= 16
        cols = [hexrgb(AgentsView.tool_color(k)) for k in named]
        @test length(unique(AgentsView.tool_color.(named))) == length(named)
        for i in eachindex(cols), j in 1:i-1                   # no two near enough to take for one in a legend
            @test sqrt(sum((cols[i] .- cols[j]) .^ 2)) > 0.2
        end
        other = AgentsView.tool_color("mcp__something__else")
        @test other == AgentsView.tool_color("another one") && !(other in AgentsView.tool_color.(named))
        @test AgentsView.tool_color("Task") == AgentsView.tool_color("Agent")
        @test AgentsView.tool_color("Bash") == AgentsView.tool_color("Bash")   # no state: not by place in a figure
    end

    @testset "the preview: CairoMakie loads at the first one, and the PNG is the pane's size" begin
        m = Agents()
        rows!(m, 0, ("r", "r", "working"))
        replay!(m, "r", [prompt(0, S1, "draw me"), pre(1000, S1, "Bash", "u1"), post(4000, S1, "Bash", "u1", 3000),
                         pre(5000, S1, "Read", "u2"),
                         line(5100; hook = "SubagentStart", session_id = S1, agent_id = "a1", agent_type = "Explore")])
        @test !hasmethod(AgentsView.draw_png, Tuple{AgentsView.Timeline,Int,Int})
        pp = preview(m, "r", Dict{String,Any}("fit_w" => 640, "fit_h" => 360))
        @test CHANGED[end] == ["r"]                             # its rows, told once CairoMakie has loaded
        @test pp.mime == "image/png"
        @test pp.data[1:8] == UInt8[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]
        @test ntoh(reinterpret(UInt32, pp.data[17:20])[1]) == 640
        @test ntoh(reinterpret(UInt32, pp.data[21:24])[1]) == 360
        @test preview(m, "r/a1", Dict{String,Any}("fit_w" => 300, "fit_h" => 200)).mime == "image/png"
        nothere = preview(m, "elsewhere", Dict{String,Any}("fit_w" => 300, "fit_h" => 200))
        @test nothere.mime == "text/plain" && occursin("no node", String(copy(nothere.data)))
    end
end
