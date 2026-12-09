"""
    AgentsView

The agents view, the first mod of ADR 0051: each row's work-state and current tool, and its subagents, from
`Event{:rows}` (rows' `workspace.list`) and `Event{:agent}` (one line of the agent record each). Lines are placed by
their `t`, never by arrival, so a line that arrives late lands where it belongs. The mod host that loads it, and the
record it reads, are not built.
"""
module AgentsView

using ConceptExplorerCore
import ConceptExplorerCore: react, tree_children

const WINDOW_MS = 2 * 3_600_000   # what ended this long before now is dropped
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

end # module
