"""
    AgentsView

The agents view, the first mod of ADR 0051: each row's work-state and current tool, its subagents, and a timeline of
the last two hours, from `Event{:rows}` (rows' `workspace.list`) and `Event{:agent}` (one line of the agent record
each). Lines are placed by their `t`, never by arrival, so a line that arrives late lands where it belongs. The mod host
that loads it, and the record it reads, are not built.
"""
module AgentsView

using ConceptExplorerCore
import ConceptExplorerCore: react, tree_children, preview

const WINDOW_MS = 2 * 3_600_000   # the timeline's span; what ended before it is dropped
const DIM_MS = 3_600_000          # an ended subagent stays in the tree, dimmed, this long
const AGE_MS = 60_000             # ages are told changed once a minute
const OPEN = -1                   # the end of what has not ended

mutable struct Call
    tool::String
    t0::Int64
    t1::Int64
    outcome::Symbol               # :open, :ok, :failed, :interrupted, :denied, or :closed by its turn's close
    subtype::String               # an Agent call's subagent_type and description
    desc::String
end

mutable struct Turn
    t0::Int64
    t1::Int64
    by::Symbol                    # :person, :subagent (a hand-back) or :system (a task notification)
    last::Int64                   # its last line, where a turn closed by anything but Stop ends
end

mutable struct Lane               # a session's main thread, or one subagent
    kind::Symbol                  # :session or :subagent
    name::String                  # a subagent's, from the Agent call that launched it
    agent_type::String
    t0::Int64
    t1::Int64
    last::Int64
    turns::Vector{Turn}
    calls::Dict{String,Call}      # by tool_use_id
    current::String               # the call a PreToolUse opened and nothing ended, or ""
    handback::String
end
Lane(kind, t) = Lane(kind, "", "", t, OPEN, t, Turn[], Dict{String,Call}(), "", "")

mutable struct Row
    label::String
    state::String                 # rows' work-state
    prompt::String                # the first line of the person's last prompt
    lanes::Dict{String,Lane}      # by session_id, and by agent_id for a subagent
    lines::Int
end

"""
    Agents()

The mod. One instance, fed `:rows`, `:agent` and `:tick` events in arrival order; `now` is the latest time any of them
carried, so every age is the sources' own.
"""
mutable struct Agents <: Mod
    rows::Dict{String,Row}
    listed::Vector{String}        # the rows `:rows` names now
    now::Int64
    aged::Int64
end
Agents() = Agents(Dict{String,Row}(), String[], 0, 0)

str(d, k) = (v = get(d, k, nothing); v isa AbstractString ? String(v) : "")
row!(m, id) = get!(() -> Row(id, "", "", Dict{String,Lane}(), 0), m.rows, id)
lane!(r, id, kind, t) = get!(() -> Lane(kind, t), r.lanes, id)
running(l::Lane) = l.kind == :subagent ? l.t1 == OPEN : !isempty(l.turns) && l.turns[end].t1 == OPEN
firstline(s) = String(strip(first(split(s, '\n'; limit = 2))))
firstlines(s, n = 3) = join(first(split(s, '\n'), n), '\n')

function react(m::Agents, e::Event{:rows})
    m.now = max(m.now, e.t)
    empty!(m.listed)
    for w in get(e.data, "workspaces", Any[])
        id = str(w, "workspace_id")
        isempty(id) && continue
        r = row!(m, id)
        label, slug = str(w, "label"), str(w, "slug")
        r.label = !isempty(label) ? label : !isempty(slug) ? slug : id
        r.state = str(w, "agent_state")
        push!(m.listed, id)
    end
    changed(m, "")
end

function react(m::Agents, e::Event{:agent})
    e.row === nothing && return
    m.now = max(m.now, e.t)
    r = row!(m, e.row)
    record!(r, e.t, e.data)
    (r.lines += 1) % 1000 == 0 && prune!(r, m.now)
    aid = str(e.data, "agent_id")
    isempty(aid) ? changed(m, "", e.row) : changed(m, "", e.row, "$(e.row)/$aid")
end

function react(m::Agents, e::Event{:tick})
    m.now = max(m.now, e.t)
    m.now - m.aged < AGE_MS && return
    m.aged = m.now
    foreach(r -> prune!(r, m.now), values(m.rows))
    changed(m, "", m.listed...)
end

# One record line into its row. A line names its session; a line inside a subagent names it by `agent_id`, and
# `SubagentStart` and `SubagentStop` name the subagent they start and stop.
function record!(r::Row, t::Int64, d)
    hook, sid, aid, tid = str(d, "hook"), str(d, "session_id"), str(d, "agent_id"), str(d, "tool_use_id")
    isempty(sid) && return
    if hook in ("SubagentStart", "SubagentStop")
        isempty(aid) && return
        l = lane!(r, aid, :subagent, t)
        l.agent_type = str(d, "agent_type")
        hook == "SubagentStart" ? (l.t0 = t) : (l.t1 = t; close_calls!(l, t))
        l.last = max(l.last, t)
        return
    end
    l = isempty(aid) ? lane!(r, sid, :session, t) : lane!(r, aid, :subagent, t)
    l.last = max(l.last, t)
    # A line of the turn moves its last line; the lines that close a turn (a prompt, SessionEnd, idle) do not.
    hook in ("PreToolUse", "PostToolUse", "PostToolUseFailure", "PermissionDenied", "PreCompact") &&
        l.kind == :session && running(l) && (l.turns[end].last = max(l.turns[end].last, t))
    if hook == "UserPromptSubmit"
        close_turn!(l)
        p = str(d, "prompt")
        by = startswith(p, "<agent-message") ? :subagent : startswith(p, "<task-notification") ? :system : :person
        push!(l.turns, Turn(t, OPEN, by, t))
        by == :person && (r.prompt = firstline(p))
        from = match(r"^<agent-message from=\"([^\"]+)\">\s*", p)
        from === nothing || (lane!(r, from[1], :subagent, t).handback = firstlines(p[ncodeunits(from.match)+1:end]))
    elseif hook == "PreToolUse"
        haskey(l.calls, tid) && return                          # ended already: a late PreToolUse opens nothing
        l.calls[tid] = Call(str(d, "tool_name"), t, OPEN, :open, str(d, "subagent_type"), str(d, "description"))
        l.current = tid
    elseif hook in ("PostToolUse", "PostToolUseFailure", "PermissionDenied")
        tid = isempty(tid) ? l.current : tid
        dur = get(d, "duration_ms", nothing)
        c = get!(() -> Call(str(d, "tool_name"), t, OPEN, :open, str(d, "subagent_type"), str(d, "description")),
                 l.calls, tid)
        c.t0 = dur isa Integer ? t - dur : c.t0
        c.t1 = t
        c.outcome = hook == "PostToolUse" ? :ok : hook == "PermissionDenied" ? :denied :
                    get(d, "is_interrupt", false) === true ? :interrupted : :failed
        l.current == tid && (l.current = "")
        launched = str(d, "launched_agent_id")
        isempty(launched) || (lane!(r, launched, :subagent, t).name = c.desc)
        c.outcome == :interrupted && close_turn!(l)
    elseif hook in ("Stop", "StopFailure")
        close_turn!(l, t)
    elseif hook == "Notification" && str(d, "notification_type") == "idle_prompt"
        close_turn!(l)
    elseif hook == "SessionEnd"
        close_turn!(l)
        l.t1 = t
    end
end

# A turn closes at `at` (Stop, StopFailure) or else at its last line, and closes the calls left open in it.
function close_turn!(l::Lane, at::Int64 = OPEN)
    running(l) && l.kind == :session || return
    turn = l.turns[end]
    turn.t1 = at == OPEN ? turn.last : at
    close_calls!(l, turn.t1)
end

function close_calls!(l::Lane, t)
    for c in values(l.calls)
        c.t1 == OPEN && (c.t1 = max(t, c.t0); c.outcome = :closed)
    end
    l.current = ""
end

# What ended before the window goes; a row keeps its latest session so it never reads as having no record.
function prune!(r::Row, now)
    cut = now - WINDOW_MS
    latest = latest_session(r)
    filter!(((k, l),) -> running(l) || l.last >= cut || k == latest, r.lanes)
    for l in values(r.lanes)
        filter!(((_, c),) -> c.t1 == OPEN || c.t1 >= cut, l.calls)
        filter!(x -> x.t1 == OPEN || x.t1 >= cut || x === l.turns[end], l.turns)
    end
end

function latest_session(r::Row)
    best, t = "", typemin(Int64)
    for (k, l) in r.lanes
        l.kind == :session && l.last > t && ((best, t) = (k, l.last))
    end
    best
end

age(ms) = (s = max(ms, 0) ÷ 1000; s < 60 ? "$(s)s" : s < 3600 ? "$(s ÷ 60)m" : "$(s ÷ 3600)h")

# A row's tool and its age: its latest session's current tool while that session's turn is open, else the open turn.
function doing(r::Row, now)
    isempty(r.lanes) && return "no record"
    k = latest_session(r)
    isempty(k) && return ""
    l = r.lanes[k]
    running(l) || return ""
    isempty(l.current) && return "turn $(age(now - l.turns[end].t0))"
    c = l.calls[l.current]
    "$(c.tool) $(age(now - c.t0))"
end

# A subagent is named by the Agent call that carried its id back; while it runs without one, by the description of the
# one open Agent call of its type, when exactly one is open; else by its type.
function name(r::Row, l::Lane)
    isempty(l.name) || return l.name
    if l.t1 == OPEN
        calls = [c.desc for s in values(r.lanes) if s.kind == :session for c in values(s.calls)
                 if c.tool == "Agent" && c.t1 == OPEN && c.subtype == l.agent_type]
        length(calls) == 1 && return calls[1]
    end
    isempty(l.agent_type) ? "subagent" : l.agent_type
end

joinparts(parts...) = join(filter(!isempty, collect(parts)), " · ")
shown_subs(r, now) =
    sort!([(k, l) for (k, l) in r.lanes if l.kind == :subagent && (l.t1 == OPEN || now - l.t1 <= DIM_MS)]; by = x -> x[2].t0)

# `<row> · <state> · <tool> <age>`, colored by the row's work-state.
function row_node(m::Agents, k)
    r = m.rows[k]
    TreeNode(k, joinparts(r.label, r.state, doing(r, m.now)), :agents_row; has_children = !isempty(shown_subs(r, m.now)),
             payload = isempty(r.state) ? Dict{String,Any}() : Dict{String,Any}("color" => r.state))
end

function tree_children(m::Agents, id::AbstractString)
    id == "" && return [row_node(m, k) for k in sort(m.listed; by = k -> m.rows[k].label)]
    r = get(m.rows, id, nothing)
    r === nothing && return TreeNode[]
    [TreeNode("$id/$k", joinparts(name(r, l), l.t1 == OPEN ? "running" : "done", "$(max(m.now - l.last, 0) ÷ 60_000)m"),
              :agents_subagent; payload = Dict{String,Any}("color" => l.t1 == OPEN ? "working" : "done",
                                                           "dim" => l.t1 != OPEN))
     for (k, l) in shown_subs(r, m.now)]
end

# A tool's color is fixed by its name, the same in every figure: one hex color for each of the tools Claude Code and
# Codex commonly call, no two alike, and one neutral gray for any other tool, which the legend still names. A tool a
# newer release renamed (`Task` is `Agent`, Codex's `shell` is `Bash`) takes its canonical tool's color.
const TOOL_COLORS = Dict("Bash" => "#E69F00", "Read" => "#0072B2", "Edit" => "#009E73", "Write" => "#D55E00",
                         "Grep" => "#CC79A7", "Glob" => "#56B4E9", "Agent" => "#6A3D9A", "WebFetch" => "#8C564B",
                         "WebSearch" => "#17BECF", "TodoWrite" => "#B2B800", "NotebookEdit" => "#A6761D",
                         "Skill" => "#E7298A", "AskUserQuestion" => "#66A61E", "apply_patch" => "#1F2A7A",
                         "update_plan" => "#F0A0A0", "view_image" => "#1B7837")
const TOOL_ALIAS = Dict("Task" => "Agent", "MultiEdit" => "Edit", "shell" => "Bash", "local_shell" => "Bash",
                        "exec_command" => "Bash", "web_search" => "WebSearch")
const OTHER_TOOL_COLOR = "#999999"

"""
    tool_color(tool) -> String

The hex color a tool's calls are drawn in, by its name alone.
"""
tool_color(tool::AbstractString) = get(TOOL_COLORS, get(TOOL_ALIAS, tool, tool), OTHER_TOOL_COLOR)

"""
    Bar(lane, t0, t1, kind, label, open)

One drawn span of a [`Timeline`](@ref): a turn (`kind` `:person`, `:subagent` or `:system`), a subagent's run
(`:run`) or a tool call (`:call`, `label` its tool), clipped to the window; `open` when it has not ended.
"""
struct Bar
    lane::Int
    t0::Int64
    t1::Int64
    kind::Symbol
    label::String
    open::Bool
end

"""
    Timeline

What a preview draws: a title, the lanes top to bottom, the bars, the window `from`..`to` in milliseconds and, for a
subagent, the first lines of its hand-back.
"""
struct Timeline
    title::String
    lanes::Vector{String}
    bars::Vector{Bar}
    from::Int64
    to::Int64
    note::String
end

"""
    timeline(m, id) -> Union{Timeline,Nothing}

A row's timeline (`id` its workspace id): a lane per session and per subagent, over the last two hours. A subagent's
(`"<row>/<agent_id>"`): its own lane. `nothing` for an id the view does not hold.
"""
function timeline(m::Agents, id::AbstractString)
    rid, sub = occursin('/', id) ? split(id, '/'; limit = 2) : (id, "")
    r = get(m.rows, rid, nothing)
    r === nothing && return nothing
    from, to = m.now - WINDOW_MS, m.now
    ids = isempty(sub) ? sort!([k for (k, l) in r.lanes if running(l) || l.last >= from];
                                by = k -> (r.lanes[k].kind == :subagent, r.lanes[k].t0)) : [String(sub)]
    all(k -> haskey(r.lanes, k), ids) || return nothing
    bars = Bar[]
    bar(i, t0, t1, kind, label) = t1 == OPEN || t1 >= from ?
        push!(bars, Bar(i, max(t0, from), t1 == OPEN ? to : min(t1, to), kind, label, t1 == OPEN)) : nothing
    labels = String[]
    for (i, k) in enumerate(ids)
        l = r.lanes[k]
        push!(labels, l.kind == :session ? "session $(first(k, 8))" : name(r, l))
        l.kind == :subagent && bar(i, l.t0, l.t1, :run, "")
        foreach(x -> bar(i, x.t0, x.t1, x.by, ""), l.turns)
        foreach(c -> bar(i, c.t0, c.t1, :call, c.tool), values(l.calls))
    end
    if isempty(sub)
        title = joinparts(r.label, r.state, doing(r, m.now), r.prompt)
        return Timeline(title, labels, bars, from, to, "")
    end
    l = r.lanes[sub]
    Timeline(joinparts(name(r, l), l.agent_type, l.t1 == OPEN ? "running" : "done"), labels, bars, from, to, l.handback)
end

"""
    draw_png(t::Timeline, w, h) -> Vector{UInt8}

The PNG of a timeline at `w` by `h` pixels. Its method is the CairoMakie extension's, loaded at the first preview.
"""
function draw_png end

const CAIRO = Base.PkgId(Base.UUID("13f3f980-e62b-5c42-98c6-ff1f3baf88f0"), "CairoMakie")
note(s) = PreviewPayload("text/plain", Vector{UInt8}(codeunits(s)), Dict{String,Any}())

function preview(m::Agents, id::AbstractString, params::AbstractDict)
    t = timeline(m, id)
    t === nothing && return note("The agents view holds no node $(repr(id)).")
    if !hasmethod(draw_png, Tuple{Timeline,Int,Int})
        try
            Base.require(CAIRO)
        catch
            return note("CairoMakie could not be loaded, so the timeline is not drawn.")
        end
        changed(m, m.listed...)   # windows asked while it loaded ask again
    end
    w, h = (clamp(round(Int, get(params, k, d)), 120, 8000) for (k, d) in (("fit_w", 800), ("fit_h", 400)))
    PreviewPayload("image/png", Base.invokelatest(draw_png, t, w, h), Dict{String,Any}())
end

end # module
