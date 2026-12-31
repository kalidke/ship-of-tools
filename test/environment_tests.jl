# A failing test shows what it compared. A child with one made-up variable runs `in_home` around tests that fail in each way the
# environment can be shown, and the variable's value must not be in what it prints. The child gets the variables of KEPT and the
# made-up one by name, never this process's others, and what it printed is itself never shown: only whether it holds a word.
@testset "a failing test shows no variable of the caller's" begin
    probe = raw"""
        using Test
        include(ARGS[1])
        mktempdir() do home
            in_home(home) do
                @testset "shown" begin
                    @test sprint(show, addenv(`tool`, "ADDED" => "by the test")) == ""
                    Sys.isunix() && @test read(`bash -c 'declare -p; env'`, String) == ""
                    run(addenv(`$(Base.julia_cmd()) --startup-file=no -e 'exit(3)'`, "ADDED" => "by the test"))
                end
            end
        end
        """
    value = "made-up-value-of-no-one"
    env = [k => ENV[k] for k in keys(ENV) if k in KEPT && k != "JULIA_PROJECT"]
    cmd = setenv(`$(Base.julia_cmd()) --startup-file=no -e $probe $(joinpath(@__DIR__, "in_home.jl"))`,
        [filter(p -> first(p) != "JULIA_LOAD_PATH", env); "JULIA_LOAD_PATH" => "@stdlib"; "MADE_UP_TOKEN" => value])
    out = IOBuffer()
    failed = !success(run(pipeline(ignorestatus(cmd); stdout = out, stderr = out)))
    text = String(take!(out))
    has(word) = occursin(word, text)
    # The three failed, and each showed an environment: the pair added by the test, and the shell's own list.
    showed = count("ADDED=by the test", text) >= 2 && (!Sys.isunix() || has("declare -x PATH"))
    @test failed && showed
    leaked = has(value) || has("MADE_UP_TOKEN")
    @test !leaked
end
