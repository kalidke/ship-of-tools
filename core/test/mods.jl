# The mod declarations of ADR 0051: core holds them and no host. Subscription is dispatch, so these tests read it as
# the host will: a mod hears kind K when `hasmethod(react, Tuple{M, Event{K}})`.

using Test
using ConceptExplorerCore
import ConceptExplorerCore: react, tree_children, preview

struct SilentMod <: Mod end                       # no react method at all
struct TypedMod <: Mod end                        # one kind
struct EitherMod <: Mod end                       # a Union of two kinds
struct AnyMod <: Mod end                          # an untyped event
struct WhereMod <: Mod end                        # a `where K` method
struct LateMod <: Mod end                         # a method added after load
struct DrawingMod <: Mod end                      # answers tree_children and preview

react(::TypedMod, e::Event{:rows}) = (:rows, e.row)
react(::EitherMod, e::Union{Event{:rows},Event{:tick}}) = e
react(::AnyMod, e::Event) = e
react(::WhereMod, ::Event{K}) where {K} = K

tree_children(::DrawingMod, id::AbstractString) =
    id == "" ? [TreeNode("a", "a node", :mod_node; has_children = true)] : TreeNode[]
preview(::DrawingMod, id::AbstractString, params::AbstractDict) =
    PreviewPayload("text/plain", Vector{UInt8}(codeunits("$id $(params["fit_w"])x$(params["fit_h"])")))

hears(M, K) = hasmethod(react, Tuple{M, Event{K}})

@testset "mod declarations" begin
    @testset "the names: Mod, Event, tree_children and changed exported; react declared and not exported" begin
        @test isabstracttype(Mod)
        for name in (:Mod, :Event, :tree_children, :changed, :preview)
            @test Base.isexported(ConceptExplorerCore, name)
        end
        @test isdefined(ConceptExplorerCore, :react)
        @test !Base.isexported(ConceptExplorerCore, :react)
    end

    @testset "core defines no react and no changed method: the host's and the mods' alone" begin
        @test all(m -> m.module !== ConceptExplorerCore, methods(react))
        @test isempty(methods(changed))
        @test_throws MethodError changed(SilentMod(), "")
    end

    @testset "an event carries its row, its source's time, its data and the drops before it" begin
        e = Event{:agent}("row-1", 1_765_000_000_000, Dict{String,Any}("hook" => "Stop"))
        @test e isa Event{:agent}
        @test e.row == "row-1"
        @test e.t == 1_765_000_000_000
        @test e.data["hook"] == "Stop"
        @test e.dropped == 0
        @test Event{:tick}(nothing, 0, Dict{String,Any}(), 3).dropped == 3
        @test Event{:tick}(nothing, 0, Dict{String,Any}()).row === nothing
        @test_throws ArgumentError Event{1}(nothing, 0, Dict{String,Any}())
    end

    @testset "a mod hears exactly the kinds it has a react method for" begin
        @test !hears(SilentMod, :rows) && !hears(SilentMod, :agent)
        @test hears(TypedMod, :rows) && !hears(TypedMod, :agent) && !hears(TypedMod, :tick)
        @test hears(EitherMod, :rows) && hears(EitherMod, :tick) && !hears(EitherMod, :agent)
        for M in (AnyMod, WhereMod), K in (:rows, :agent, :tick, :__unnamed__)
            @test hears(M, K)
        end
        rows = Event{:rows}("r", 0, Dict{String,Any}())
        @test react(TypedMod(), rows) == (:rows, "r")
        @test react(WhereMod(), Event{:agent}(nothing, 0, Dict{String,Any}())) === :agent
        @test_throws MethodError react(TypedMod(), Event{:agent}(nothing, 0, Dict{String,Any}()))
        @test_throws MethodError react(SilentMod(), rows)
    end

    @testset "a method added after load is heard" begin
        @test !hears(LateMod, :agent)
        @eval react(::LateMod, e::Event{:agent}) = e.row
        @test hears(LateMod, :agent) && !hears(LateMod, :rows)
        @test Base.invokelatest(react, LateMod(), Event{:agent}("late", 0, Dict{String,Any}())) == "late"
    end

    @testset "tree_children: none by default, a mod's own nodes when it answers" begin
        @test tree_children(SilentMod(), "") == TreeNode[]
        @test eltype(tree_children(SilentMod(), "x")) == TreeNode
        kids = tree_children(DrawingMod(), "")
        @test length(kids) == 1 && kids[1].id == "a" && kids[1].has_children
        @test isempty(tree_children(DrawingMod(), "a"))
    end

    @testset "preview: the 3-arg form for a mod's node, with the pane's size; no fallback for a mod" begin
        pp = preview(DrawingMod(), "a", Dict{String,Any}("fit_w" => 640, "fit_h" => 360))
        @test pp.mime == "text/plain"
        @test String(copy(pp.data)) == "a 640x360"
        @test_throws MethodError preview(SilentMod(), "a", Dict{String,Any}("fit_w" => 1, "fit_h" => 1))
    end
end
