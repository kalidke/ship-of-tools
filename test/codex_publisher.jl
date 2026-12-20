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
