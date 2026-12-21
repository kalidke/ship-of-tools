# The same inventory and resource checks run on Unix and on the native Windows installer.
function check_windows_skills(root)
    names = ["julia-repl", "project-log", "show-result", "sitrep", "sot-shared", "sot-status"]
    @test issubset(names, readlines(ShipTools.CODEX_ROW_SKILL_LIST))
    @test read(joinpath(root, ".codex-plugin", "plugin.json"), String) == ShipTools.ROW_PLUGIN_MANIFEST
    skills = joinpath(root, "skills")
    @test isdir(skills)
    isdir(skills) || return
    @test readdir(skills) == names
    for name in names
        src = joinpath(ShipTools.AGENT_SKILL_SRC, name)
        for (dir, _, files) in walkdir(src), file in files
            rel = relpath(joinpath(dir, file), src)
            @test read(joinpath(skills, name, rel)) == read(joinpath(src, rel))
        end
    end
end

function check_windows_upgrade(root, publish)
    skills = joinpath(root, "skills")
    manifest = joinpath(root, ".codex-plugin", "plugin.json")
    write(manifest, ShipTools.WINDOWS_HOOKS_MANIFEST)
    rm(skills; recursive = true)
    personal = joinpath(mkdir(skills), "mine")
    write(personal, "keep")
    @test_throws "does not belong" publish()
    @test read(personal, String) == "keep"
    rm(skills; recursive = true)
    publish()
    check_windows_skills(root)
    # Lost the publisher after moving the skills, just before replacing the manifest.
    write(manifest, ShipTools.WINDOWS_HOOKS_MANIFEST)
    publish()
    @test read(manifest, String) == ShipTools.ROW_PLUGIN_MANIFEST
    # A five-skill Windows install gains the full result skill, including its reference.
    result = joinpath(skills, "show-result")
    rm(result; recursive = true)
    publish()
    @test isfile(joinpath(result, "references", "from-frontend.md"))
    # A copied Unix cache has the same manifest, but would still offer the held skills.
    other = mkdir(joinpath(skills, "worktree"))
    write(joinpath(other, "SKILL.md"), "personal")
    @test_throws "does not belong" publish()
    @test read(joinpath(other, "SKILL.md"), String) == "personal"
    rm(other; recursive = true)
    file = joinpath(skills, "sitrep", "SKILL.md")
    original = stat(file)
    publish()
    @test Base.Filesystem.samefile(original, stat(file))
    write(file, "outdated")
    write(personal, "keep")
    publish()
    @test read(personal, String) == "keep"
    rm(personal)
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
