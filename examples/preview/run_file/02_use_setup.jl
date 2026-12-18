# Ship of Tools `Ctrl+Shift+r` demo — run this one SECOND, with `Ctrl+Shift+r` in NavTree.
#
# `Ctrl+Shift+r` include()s this file into the EXISTING REPL without resetting it. This
# file deliberately depends on state established by 01_setup.jl — `GREETING`,
# `samples`, and `summarize`. Run it with `Ctrl+Shift+r` after running 01_setup.jl with
# `Ctrl+r` and it picks up right where that left off.
#
# Run it with `Ctrl+r` (or `Ctrl+Shift+r` on a fresh REPL) and it throws UndefVarError on
# `GREETING` — proof that it is consuming live session state, not re-deriving it.

@assert isdefined(Main, :GREETING) "run 01_setup.jl with `Ctrl+r` first, then this with `Ctrl+Shift+r`"

println("[02_use] inherited GREETING = ", GREETING)

# Extend the data the previous file left in the session.
append!(samples, [100, 200, 300])

stats = summarize(samples)
println("[02_use] samples now = ", samples)
println("[02_use] summarize(samples) = ", stats)
println("[02_use] mean moved to ", round(stats.mean; digits = 2), " after appending")
