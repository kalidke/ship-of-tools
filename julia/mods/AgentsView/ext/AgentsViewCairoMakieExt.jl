# The timeline's drawing, loaded with CairoMakie at the first preview. Minutes before now run left to right; a lane per
# session and subagent runs top to bottom; turns are pale bands, tool calls narrower bars colored by tool, and an open
# call is labeled with its tool and age.
module AgentsViewCairoMakieExt

using AgentsView
using AgentsView: Timeline, age
using CairoMakie

const BAND = Dict(:person => (:steelblue, 0.25), :subagent => (:purple, 0.25), :system => (:gray50, 0.25),
                  :run => (:gray50, 0.15))

function AgentsView.draw_png(t::Timeline, w::Int, h::Int)
    fs = clamp(h / 30, 9, 16)
    fig = Figure(; size = (w, h), fontsize = fs)
    n = max(length(t.lanes), 1)
    span = (t.to - t.from) / 60_000
    ax = Axis(fig[1, 1]; title = t.title, titlealign = :left, titlesize = fs, xlabel = "minutes before now",
              yticks = (1:length(t.lanes), t.lanes), yreversed = true, limits = (-span, 0, 0.4, n + 0.6),
              ygridvisible = false)
    x(ms) = (ms - t.to) / 60_000
    minw = span / w * 2                                    # two pixels, so a short call still shows
    rect(b, half) = Rect2f(x(b.t0), b.lane - half, max(x(b.t1) - x(b.t0), minw), 2half)
    bands = filter(b -> b.kind != :call, t.bars)
    isempty(bands) || poly!(ax, [rect(b, 0.4) for b in bands]; color = [Makie.to_color(BAND[b.kind]) for b in bands])
    calls = filter(b -> b.kind == :call, t.bars)
    tools = unique(b.label for b in calls)
    palette = Makie.wong_colors()
    color(tool) = palette[mod1(findfirst(==(tool), tools), length(palette))]
    isempty(calls) || poly!(ax, [rect(b, 0.22) for b in calls]; color = [color(b.label) for b in calls])
    for b in calls
        b.open && text!(ax, x(b.t1), b.lane; text = "$(b.label) $(age(b.t1 - b.t0)) ", align = (:right, :bottom),
                        fontsize = fs * 0.9)
    end
    isempty(tools) || Legend(fig[1, 2], [PolyElement(; color = color(k)) for k in tools], tools; framevisible = false,
                             labelsize = fs * 0.9)
    isempty(t.note) || Label(fig[2, 1:2], t.note; halign = :left, tellwidth = false, fontsize = fs * 0.9)
    path = tempname() * ".png"
    try
        save(path, fig; px_per_unit = 1)
        read(path)
    finally
        rm(path; force = true)
    end
end

end # module
