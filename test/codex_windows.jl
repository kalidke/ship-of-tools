# Only the hosted Windows installer job. in_home is the same guard as the rest of the suite.
snapshot(root) = Dict(relpath(joinpath(d, f), root) => read(joinpath(d, f)) for (d, _, fs) in walkdir(root) for f in fs)
@testset verbose=true "Windows Codex row cache" begin
    mktempdir() do temp
        home = mkdir(joinpath(temp, "home & café"))
        in_home(home) do
            codex = mkpath(ShipTools.codex_home())
            config = joinpath(codex, "config.toml")
            cache = joinpath(codex, "plugins", "cache", "sot-local", "sot-row")
            scratch = joinpath(dirname(cache), ".sot-row.install")
            install() = ShipTools.update_comm(clis = [:codex])
            stamp = joinpath(ShipTools.comm_home(), "VERSION")
            @testset "clean install and identical reinstall leave personal settings alone" begin
                install()
                @test !ispath(config) && !ispath(joinpath(home, ".agents"))
                root = joinpath(cache, only(readdir(cache)))
                @test readdir(root) == [".codex-plugin", "hooks"]
                @test readdir(joinpath(codex, "skills")) == ["sot-chat-pair", "sot-chat-post", "sot-comm", "sot-session-start"]
                first = snapshot(cache)
                personal = "[plugins.\"sot-comm@sot-local\"]\nenabled = true\n"
                write(config, personal)
                old = joinpath(mkpath(joinpath(home, ".agents", "plugins", "sot-comm", "hooks")), "hooks.json")
                broken = replace(read(ShipTools.CODEX_HOOKS_JSON_SRC, String), raw"$HOME" => raw"C:\Users\example")
                write(old, broken)
                @test !success(pipeline(`jq empty $old`; stderr = devnull))
                install()
                @test snapshot(cache) == first && isfile(stamp)
                @test read(config, String) == personal && read(old, String) == broken
            end
            @testset "a folder in place of the cache belongs to the user" begin
                mv(cache, cache * ".saved")
                write(joinpath(mkdir(cache), "mine"), "keep")
                @test_throws ["install INCOMPLETE", "does not belong"] install()
                @test read(joinpath(cache, "mine"), String) == "keep" && !isfile(stamp)
                rm(cache; recursive = true)
                mv(cache * ".saved", cache)
            end
            @testset "foreign staging folder" begin
                saved = snapshot(cache)
                mv(scratch, scratch * ".saved")
                mkdir(scratch)
                @test_throws ["install INCOMPLETE", "staging path"] install()
                @test snapshot(cache) == saved && !isfile(stamp)
                rm(scratch)
                mv(scratch * ".saved", scratch)
            end
            @testset "live publisher refuses a rival and death releases the lock" begin
                saved = snapshot(cache)
                script = raw"""
                    include(ARGS[1])
                    lock = ShipTools._row_lock(joinpath(ARGS[2], "lock"))
                    isnothing(lock) && error("no lock")
                    mkdir(joinpath(ARGS[2], "new"))
                    write(joinpath(ARGS[2], "new", "partial"), "unfinished")
                    sleep(60)
                """
                src = joinpath(ShipTools.REPO_ROOT, "src", "ShipTools.jl")
                child = run(`$(Base.julia_cmd()) --startup-file=no -e $script $src $scratch`; wait = false)
                try
                    partial = joinpath(scratch, "new", "partial")
                    @test timedwait(() -> isfile(partial) || process_exited(child), 30) == :ok
                    @test isfile(partial) && process_running(child)
                    @test_throws ["install INCOMPLETE", "another install"] install()
                    @test snapshot(cache) == saved && !isfile(stamp)
                finally
                    process_running(child) && kill(child)
                    wait(child)
                end
                install()
                @test snapshot(cache) == saved && isfile(stamp)
            end
            @testset "an open file refuses the rename with the previous tree intact" begin
                saved = snapshot(cache)
                hooks = joinpath(cache, only(readdir(cache)), "hooks", "hooks.json")
                write(hooks, "{\"hooks\":{}}")
                previous = snapshot(cache)
                held = ShipTools._row_lock(hooks)
                try
                    @test_throws ["install INCOMPLETE", "rename", "hooks.json"] install()
                finally
                    close(held)
                end
                @test snapshot(cache) == previous && !isfile(stamp)
                install()
                @test snapshot(cache) == saved && isfile(stamp)
            end
        end
    end
end
