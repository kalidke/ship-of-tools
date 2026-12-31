using ShipTools
using Test
include("codex_publisher.jl")

include("in_home.jl")

# The whole suite runs in a home of its own, so a test that sets no home still never writes in the real one.
mktempdir() do suite_home
    in_home(suite_home) do
        if ARGS == ["codex-windows"]
            Sys.iswindows() || error("the native Codex installer tests need Windows")
            include("codex_windows.jl")
            return
        end
        @testset "Ship of Tools" begin
            include("codex_tests.jl")
            include("publish_tests.jl")
            include("skills_tests.jl")
            include("install_tests.jl")
            include("installer_sources_tests.jl")
            include("homes_tests.jl")
            include("claude_hooks_tests.jl")
            include("layer_tests.jl")
            include("protect_tests.jl")
            include("global_skills_tests.jl")
            include("environment_tests.jl")

            @testset "a test sets its home only through in_home" begin
                # No subject file names a home variable as a string: a home is set only through in_home.
                for f in filter(f -> endswith(f, ".jl") && f != "in_home.jl", readdir(@__DIR__))
                    @test !occursin(r"\"(HOME|USERPROFILE|HOMEDRIVE|HOMEPATH)\"", read(joinpath(@__DIR__, f), String))
                end
                # in_home's contract, read back on the suite home: the comm home is the one SOT_ variable left, and
                # codex's home is under the home.
                @test filter(startswith("SOT_"), collect(keys(ENV))) == ["SOT_COMM_HOME"]
                @test get(ENV, "CODEX_HOME", "") == joinpath(homedir(), ".codex")
            end
        end
    end
end
