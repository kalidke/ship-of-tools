# The same inventory and resource checks run on Unix and on the native Windows installer.
function check_windows_skills(root)
    names = ["decision-page", "julia-repl", "project-log", "show-result", "sitrep", "sot-shared", "sot-status"]
    @test ShipTools.WINDOWS_ROW_SKILLS == names
    @test issubset(names, readlines(ShipTools.CODEX_ROW_SKILL_LIST))
    @test read(joinpath(root, ".codex-plugin", "plugin.json"), String) == ShipTools.ROW_PLUGIN_MANIFEST
    skills = joinpath(root, "skills")
    @test isdir(skills)
    isdir(skills) || return
    @test readdir(skills) == names
    for name in ShipTools.WINDOWS_ROW_SKILLS
        src = joinpath(ShipTools.AGENT_SKILL_SRC, name)
        text = read(joinpath(skills, name, "SKILL.md"), String)
        if name == "sitrep" # reply format only
            @test !occursin("```", text)
        else
            @test occursin(r"(?m)^```powershell\r?\n& \$env:SOT_GIT_BASH ", text)
        end
        for (dir, _, files) in walkdir(src), file in files
            rel = relpath(joinpath(dir, file), src)
            @test read(joinpath(skills, name, rel)) == read(joinpath(src, rel))
        end
    end
end

# Simulate older releases by changing the installed tree. The next publish must match its source.
function check_windows_refresh(root, publish)
    skills = joinpath(root, "skills")
    @testset "removed files, folders and skills" begin
        old = joinpath(skills, "sitrep", "retired.md")
        folder = mkpath(joinpath(skills, "sitrep", "old"))
        write(old, "old")
        publish()
        @test !ispath(old)
        @test !ispath(folder)
        retired = mkpath(joinpath(skills, "retired"))
        write(joinpath(retired, "SKILL.md"), "retired")
        publish()
        @test !ispath(retired)
    end
    @testset "a new file, folder or skill" begin
        for rel in (("sitrep", "SKILL.md"), ("project-log", "resources"), ("sot-status",))
            @testset "$rel" begin
                target = joinpath(skills, rel...)
                rm(target; recursive = true)
                publish()
                @test ispath(target)
            end
        end
    end
    # Missing stage at the second rename. The first rename must be undone before returning.
    @test_throws "cannot rename Windows row plugin" ShipTools._publish_row_tree(identity, dirname(root); windows = true)
    check_windows_skills(root)
end

# Exercise the same publisher on both hosts. A rejected install can leave a populated
# stage. The real publisher clears it under the lock before calling its builder.
function with_live_windows_publisher(f, cache)
    script = raw"""
        include(ARGS[1])
        ShipTools._publish_row_tree(ARGS[2]; windows = true) do stage
            write(joinpath(mkdir(stage), "partial"), "unfinished")
            sleep(120) # bound the child's lifetime if the parent disappears
            error("publisher outlived the test")
        end
    """
    src = joinpath(ShipTools.REPO_ROOT, "src", "ShipTools.jl")
    partial = joinpath(dirname(cache), ".sot-row.install", "new", "partial")
    ispath(partial) && error("publisher readiness marker already exists: $partial")
    cmd = `$(Base.julia_cmd()) --startup-file=no -e $script $src $cache`
    child = run(pipeline(cmd; stderr = stderr); wait = false)
    try
        timedwait(() -> isfile(partial) || process_exited(child), 30) == :ok ||
            error("publisher timed out before writing $partial")
        isfile(partial) && process_running(child) || error("publisher exited before holding the stage: $child")
        f()
        @test isfile(partial) && process_running(child)
    finally
        process_running(child) && kill(child, Base.SIGKILL)
        wait(child)
    end
end
