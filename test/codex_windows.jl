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
                @test readdir(root) == [".codex-plugin", "hooks", "skills"]
                check_windows_skills(root)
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
                check_windows_refresh(root, install)
                @test snapshot(cache) == first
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
                with_live_windows_publisher(cache) do
                    @test_throws ["install INCOMPLETE", "another install"] install()
                    @test snapshot(cache) == saved && !isfile(stamp)
                end
                install()
                @test snapshot(cache) == saved && isfile(stamp)
                @test !ispath(joinpath(scratch, "new"))
            end
            @testset "a locked directory leaves the old tree intact until retry" begin
                saved = snapshot(cache)
                write(joinpath(cache, "obsolete"), "old")
                previous = snapshot(cache)
                # Open the directory itself without FILE_SHARE_DELETE. A child lock need not block a directory move.
                handle = ccall((:CreateFileW, "kernel32"), stdcall, Ptr{Cvoid},
                               (Cwstring, UInt32, UInt32, Ptr{Cvoid}, UInt32, UInt32, Ptr{Cvoid}),
                               cache, 0x80000000, 3, C_NULL, 3, 0x02000000, C_NULL)
                handle == Ptr{Cvoid}(-1) && error("could not open the row plugin directory")
                try
                    @test_throws ["install INCOMPLETE", "rename", "sot-row"] install()
                finally
                    close(ShipTools._RowHandle(handle))
                end
                @test snapshot(cache) == previous && !isfile(stamp)
                install()
                @test snapshot(cache) == saved && isfile(stamp)
            end
        end
    end
end
