# Tests for src/install.jl and src/comm_bin.jl: update_comm reporting, pruning, the one-file library and sot-fe, the refusal, and install_comm's publish order and failures.

@testset "install_comm stops before any change when jq is not on PATH" begin
    mktempdir() do home
        stamp = joinpath(home, ".sot-comm", "VERSION")
        mkpath(dirname(stamp))
        write(stamp, "earlier")
        err = mktempdir() do nojq
            in_home(home, "PATH" => nojq) do
                try
                    ShipTools.install_comm(clis = [:claude]); nothing
                catch e
                    e
                end
            end
        end
        @test err isa ErrorException
        @test err.msg == "sot-comm needs jq, which is not on PATH: install it with " *
                         "`$(ShipTools._jq_install_command())`, then run ShipTools.update_comm() again"
        # Nothing changed: the earlier stamp stays, and no script, skill or hook was installed.
        @test read(stamp, String) == "earlier"
        @test readdir(dirname(stamp)) == ["VERSION"]
        @test !ispath(joinpath(home, ".claude"))
    end
    @test ShipTools._jq_install_command(:NT) == "winget install jqlang.jq"
    @test ShipTools._jq_install_command(:Darwin) == "brew install jq"
    @test ShipTools._jq_install_command(:Linux) == "sudo apt-get install jq"
end

@testset "update_comm reports an INCOMPLETE install honestly" begin
    mktempdir() do home
        adapters = first(ShipTools.CLAUDE_SKILL_SRCS)
        skill = first(sort([n for n in readdir(adapters)
                            if isfile(joinpath(adapters, n, "SKILL.md"))]))
        stuckdir = joinpath(home, ".sot-comm", "claude-layer", ".claude", "skills", skill, "SKILL.md")
        mkpath(stuckdir)
        write(joinpath(stuckdir, "marker.txt"), "keepme")
        in_home(home) do
            err = try
                ShipTools.update_comm(clis = [:claude]); nothing
            catch e
                e
            end
            @test err isa ErrorException
            @test occursin("INCOMPLETE", err.msg)
            @test occursin(skill, err.msg)
            # No stamp on a partial run, and later stages were not stranded.
            @test !isfile(joinpath(home, ".sot-comm", "VERSION"))
            @test isfile(joinpath(home, ".sot-comm", "bin", "comm-relay.sh"))
        end
    end
end

@testset "install prunes the comm scripts the release no longer ships" begin
    # The source bytes of one shipped bin file, from whichever listed folder holds it.
    srcbytes(name) = read(joinpath(first(d for (d, n) in ShipTools._comm_bin_files() if n == name), name))
    manifest = ".sot-comm-installed"
    withhome(f) = mktempdir() do home
        bin = joinpath(home, ".sot-comm", "bin")
        mkpath(bin)
        in_home(home) do
            f(home, bin)
        end
    end

    @testset "(a) no manifest yet: every retired helper prunes, nothing else" begin
        withhome() do home, bin
            retired = ["bus.sh", "comm-listen.sh", "comm-wake.sh", "comm-watch.sh",
                       "codex-watch.sh", "comm-postcompact-reminder.sh",
                       "comm-postclear-reminder.sh", "comm-session-skill.sh", "comm-pipe-request.ps1"]
            @test !ispath(joinpath(bin, manifest))
            for name in retired
                write(joinpath(bin, name), "stale")
            end
            write(joinpath(bin, "comm-poll.sh"), "OLD")
            write(joinpath(bin, "my-own-tool.sh"), "mine")
            ShipTools.update_comm(clis = [:claude])
            for name in retired
                @testset "manifestless retirement: $name" begin
                    @test !ispath(joinpath(bin, name))
                end
            end
            @test read(joinpath(bin, "comm-poll.sh")) == srcbytes("comm-poll.sh")
            @test read(joinpath(bin, "my-own-tool.sh"), String) == "mine"
            @test isfile(joinpath(bin, "comm-status-idle.sh"))
            @test isfile(joinpath(bin, manifest))
            @test "comm-poll.sh" in split(read(joinpath(bin, manifest), String), '\n')
        end
    end

    @testset "(b) manifest-driven, no list entry" begin
        withhome() do home, bin
            write(joinpath(bin, "comm-gone.sh"), "stale")
            write(joinpath(bin, manifest), "comm-gone.sh\ncomm-poll.sh\n")
            ShipTools.update_comm(clis = [:claude])
            @test !isfile(joinpath(bin, "comm-gone.sh"))
            @test isfile(joinpath(bin, "comm-poll.sh"))
            @test !("comm-gone.sh" in split(read(joinpath(bin, manifest), String), '\n'))
        end
    end

    @testset "(c) a failed install prunes nothing and keeps the old manifest" begin
        withhome() do home, bin
            adapters = first(ShipTools.CLAUDE_SKILL_SRCS)
            skill = first(sort([n for n in readdir(adapters)
                                if isfile(joinpath(adapters, n, "SKILL.md"))]))
            stuckdir = joinpath(home, ".sot-comm", "claude-layer", ".claude", "skills", skill, "SKILL.md")
            mkpath(stuckdir)
            write(joinpath(bin, "comm-listen.sh"), "stale")
            write(joinpath(bin, "comm-gone.sh"), "stale")
            old = "comm-gone.sh\n"
            write(joinpath(bin, manifest), old)
            @test_throws ErrorException ShipTools.update_comm(clis = [:claude])
            @test read(joinpath(bin, "comm-listen.sh"), String) == "stale"
            @test read(joinpath(bin, "comm-gone.sh"), String) == "stale"
            @test read(joinpath(bin, manifest), String) == old
        end
    end

    @testset "(d) empty record prunes the seed only; a symlink is never removed" begin
        withhome() do home, bin
            write(joinpath(bin, "comm-gone.sh"), "stale")
            write(joinpath(bin, "bus.sh"), "stale")
            write(joinpath(bin, manifest), "")
            target = joinpath(home, "target.txt")
            write(target, "precious")
            symlink(target, joinpath(bin, "comm-listen.sh"))
            ShipTools.update_comm(clis = [:claude])
            @test isfile(joinpath(bin, "comm-gone.sh"))
            @test !isfile(joinpath(bin, "bus.sh"))
            @test islink(joinpath(bin, "comm-listen.sh"))
            @test read(target, String) == "precious"
        end
    end

    @testset "(e) the script the retired bridge loops re-exec is never pruned" begin
        withhome() do home, bin
            write(joinpath(bin, "comm-relay.sh"), "OLD")
            write(joinpath(bin, manifest), "comm-relay.sh\n")
            @test_logs (:info, r"still shipped") match_mode = :any min_level = Base.CoreLogging.Info begin
                ShipTools.update_comm(clis = [:claude])
            end
            @test read(joinpath(bin, "comm-relay.sh")) == srcbytes("comm-relay.sh")
        end
    end
end

@testset "bin folders" begin
    mktempdir() do root
        mkpath(joinpath(root, "a", "sub"))
        mkpath(joinpath(root, "b"))
        write(joinpath(root, "a", "x.sh"), "x")
        write(joinpath(root, "a", "CLAUDE.md"), "page")
        write(joinpath(root, "b", "y.sh"), "y")
        list = joinpath(root, "list.txt")
        # A CRLF list with a blank line: CR is stripped, blanks skipped.
        write(list, "a\r\n\r\nb\r\n")
        folders = ShipTools._comm_bin_folders(list, root)
        @test folders == [joinpath(root, "a"), joinpath(root, "b")]
        files = ShipTools._comm_bin_files(folders)
        @test [n for (_, n) in files] == ["x.sh", "y.sh"]
        @test ShipTools._comm_bin_shipped(files) == ["x.sh", "y.sh"]

        # A listed folder that is not there fails, naming it.
        write(list, "a\nmissing\n")
        err = try ShipTools._comm_bin_folders(list, root); nothing catch e; e end
        @test err isa ErrorException
        @test occursin("missing", err.msg)

        # One name in two folders fails, naming both.
        write(joinpath(root, "b", "x.sh"), "dup")
        err = try ShipTools._comm_bin_files([joinpath(root, "a"), joinpath(root, "b")]); nothing catch e; e end
        @test err isa ErrorException
        @test occursin("x.sh", err.msg)
        @test occursin(joinpath(root, "a"), err.msg) && occursin(joinpath(root, "b"), err.msg)
    end
end

@testset "update_comm installs no CLAUDE.md" begin
    mktempdir() do home
        in_home(home) do
            ShipTools.update_comm(clis = [:claude, :codex])
        end
        @test isfile(joinpath(home, ".sot-comm", "bin", "comm-poll.sh"))
        found = [joinpath(r, f) for (r, _, fs) in walkdir(home) for f in fs if f == ShipTools.NEVER_INSTALLED]
        @test isempty(found)
    end
end

@testset "update_comm puts shared commands on PATH for every adapter selection" begin
    shared = ["show-result", "sot-fe", "sot-gh-auth"]
    jq = realpath(something(Sys.which("jq")))
    where_exe = Sys.iswindows() ? something(Sys.which("where.exe")) : nothing
    snapshot(bin) = Dict(basename(path) => (read(path), filemode(path), mtime(path))
                         for path in readdir(bin; join = true))

    for (clis, names) in ((Symbol[], shared), ([:codex], ["ccx"; shared]), ([:claude], ["ccb"; shared]),
                          ([:claude, :codex], ["ccb"; "ccx"; shared]))
        @testset "$clis" begin
            mktempdir() do home
                bin = joinpath(home, ".local", "bin")
                tools = mkpath(joinpath(home, "tools"))
                # Only jq is needed. A real codex on the caller's PATH must never add a plugin here.
                cp(jq, joinpath(tools, Sys.iswindows() ? "jq.exe" : "jq"))
                in_home(home, "PATH" => tools) do
                    ShipTools.update_comm(; clis)
                    expected = Sys.iswindows() ? sort([names; names .* ".cmd"]) : names
                    found = isdir(bin) ? readdir(bin) : String[]
                    @test found == expected
                    isdir(bin) || return
                    withenv("PATH" => (Sys.iswindows() ? bin : "$bin:/usr/bin:/bin")) do
                        for name in intersect(names, found)
                            path = joinpath(bin, name)
                            adapter = name == "ccx" ? "codex" : "claude"
                            src = joinpath(ShipTools.REPO_ROOT, "agents", adapter, "bin", name)
                            @test read(path) == read(src)
                            @test Sys.isexecutable(path)
                            if Sys.iswindows()
                                matches = readlines(Cmd(`$where_exe $name`; dir = home))
                                @test any(p -> samefile(p, path * ".cmd"), matches)
                                @test read(path * ".cmd", String) == ShipTools._launcher_refusal(name)
                            else
                                @test Sys.which(name) == path
                                @test filemode(path) & 0o777 == 0o755
                                if name in shared
                                    @test occursin(name, read(Cmd(`$name --help`; dir = home), String))
                                end
                            end
                        end
                    end
                    write(joinpath(bin, "my-tool"), "keep this file")
                    before = snapshot(bin)
                    ShipTools.update_comm(; clis)
                    @test snapshot(bin) == before
                    if isempty(clis)
                        # A change to any wrapper must keep both checkout forms recognizable on the next install.
                        for name in shared
                            path = joinpath(bin, name)
                            current = read(path, String)
                            lf = replace(current, "\r\n" => "\n")
                            write(path, lf == current ? replace(lf, "\n" => "\r\n") : lf)
                        end
                        ShipTools.update_comm(; clis)
                        @test all(read(joinpath(bin, name)) == before[name][1] for name in shared)
                    end
                end
            end
        end
    end
end

@testset "a shared command upgrades only shipped copies and reports personal files" begin
    for clis in ([:codex], [:claude], [:claude, :codex])
        @testset "$clis" begin
            mktempdir() do home
                in_home(home) do
                    bin = mkpath(joinpath(home, ".local", "bin"))
                    # An existing two-adapter install keeps both launchers even if only one adapter updates.
                    for (src, name) in ((ShipTools.CLAUDE_LAUNCHER_SRC, "ccb"), (ShipTools.CODEX_LAUNCHER_SRC, "ccx"))
                        chmod(cp(joinpath(src, name), joinpath(bin, name)), 0o755)
                        Sys.iswindows() && ShipTools._install_launcher_refusals(src, bin, [name])
                    end
                    auth = joinpath(bin, "sot-gh-auth")
                    # An earlier shipped wrapper (c8d674cd3), as installed from a CRLF checkout.
                    old = raw"""#!/bin/bash
                    # sot-gh-auth — bare-command wrapper so a human at ANY shell can just type
                    # `sot-gh-auth` (so `gh auth login` is one command from a bare shell). The real script lives in
                    # ~/.sot-comm/bin (not on PATH); this lands in ~/.local/bin (on PATH) via
                    # ShipTools.update_comm(). Full flow, request/poll/status subcommands — see
                    # sot-gh-auth.sh --help.
                    exec "${SOT_COMM_HOME:-$HOME/.sot-comm}/bin/sot-gh-auth.sh" "$@"
                    """
                    write(auth, replace(old, "\n" => "\r\n"))
                    notes = auth * ".stale-notes"
                    write(notes, "keep my notes")
                    marker = auth * ".stale-deadbeef"
                    write(marker, "personal bytes at a marker name")
                    foreign = joinpath(bin, "show-result")
                    source = read(joinpath(ShipTools.CLAUDE_LAUNCHER_SRC, "show-result"), String)
                    lf = replace(source, "\r\n" => "\n")
                    personal = replace(lf, "\n" => "\r\n"; count = 1)
                    write(foreign, personal)
                    fe = joinpath(bin, "sot-fe")
                    if Sys.iswindows()
                        write(fe * ".cmd", "personal shim")
                    else
                        symlink(foreign, fe)
                    end
                    @test_throws "$foreign holds a file that is not a copy this installer shipped" ShipTools.update_comm(; clis)
                    @test read(foreign, String) == personal
                    @test Sys.iswindows() ? read(fe * ".cmd", String) == "personal shim" : islink(fe)
                    @test read(auth, String) == replace(old, "\n" => "\r\n")
                    @test isfile(notes) && read(notes, String) == "keep my notes"
                    @test isfile(marker) && read(marker, String) == "personal bytes at a marker name"
                    @test !ispath(joinpath(home, ".sot-comm", "VERSION"))
                    # Resolve both collisions with a shipped copy and a vacant name, then retry.
                    write(foreign, source == lf ? replace(lf, "\n" => "\r\n") : lf)
                    rm(Sys.iswindows() ? fe * ".cmd" : fe; force = true)
                    ShipTools.update_comm(; clis)
                    @test read(auth) == read(joinpath(ShipTools.CLAUDE_LAUNCHER_SRC, "sot-gh-auth"))
                    @test read(foreign, String) == source
                    @test isfile(fe) && !islink(fe)
                    @test isfile(joinpath(home, ".sot-comm", "VERSION"))
                    names = ["ccb", "ccx", "show-result", "sot-fe", "sot-gh-auth"]
                    Sys.iswindows() && append!(names, names .* ".cmd")
                    @test readdir(bin) == sort([names; basename(notes); basename(marker)])
                end
            end
        end
    end
end

@testset "a shared command collision leaves the entire comm install untouched" begin
    mktempdir() do home
        tools = mkpath(joinpath(home, "tools"))
        cp(realpath(something(Sys.which("jq"))), joinpath(tools, Sys.iswindows() ? "jq.exe" : "jq"))
        in_home(home, "PATH" => tools) do
            ShipTools.update_comm()
            # Make a rewrite or stamp removal observable even on an otherwise current install.
            write(joinpath(ShipTools.comm_home(), "VERSION"), "previous install")
            write(joinpath(ShipTools.comm_home(), "bin", "comm-poll.sh"), "previous script")
            bin = joinpath(home, ".local", "bin")
            file, link, folder = joinpath.(bin, ShipTools.SHARED_LAUNCHERS)
            write(file, "personal command")
            rm(folder); mkdir(folder)
            # The link target is a copy inside this temporary home.
            target = joinpath(home, "shipped copy")
            mv(link, target)
            if Sys.iswindows()
                link *= ".cmd"
                write(link, "personal shim")
            else
                symlink(target, link)
            end
            snapshot() = Dict(relpath(p, home) => (islink(p) ? (:link, readlink(p)) :
                              isdir(p) ? (:dir,) : (:file, read(p), filemode(p)))
                              for (dir, dirs, files) in walkdir(home) for p in joinpath.(dir, [dirs; files]))
            reason = "Nothing was changed by the comm install. Move or rename it and run the install again."
            kinds = ("a file that is not a copy this installer shipped",
                     Sys.iswindows() ? "a file that is not a copy this installer shipped" : "a link", "a folder")
            expected = ["$p holds $k. $reason" for (p, k) in zip((file, link, folder), kinds)]
            refuse() = try
                ShipTools.update_comm()
                ""
            catch err
                sprint(showerror, err)
            end
            before = snapshot()
            @test split(refuse(), '\n') == ["sot-comm install INCOMPLETE"; expected]
            @test snapshot() == before
            if !Sys.iswindows()
                rm(target)
                @test expected[2] in split(refuse(), '\n')
                @test islink(link) && !ispath(link)
            end
        end
    end
end

@testset "shared commands reap partial staging files and keep personal asides" begin
    if Sys.isunix()
        mktempdir() do home
            in_home(home) do
                bin = mkpath(joinpath(home, ".local", "bin"))
                deadpid = readchomp(`sh -c "echo \$\$"`)
                for name in ShipTools.SHARED_LAUNCHERS
                    write(joinpath(bin, "$name.tmp-$(ShipTools._host_tag())-$deadpid-f"), "partial")
                    write(joinpath(bin, "$name.stale-ab"), "personal aside")
                end
                ShipTools.update_comm(; clis = Symbol[])
                for name in ShipTools.SHARED_LAUNCHERS
                    @test !ispath(joinpath(bin, "$name.tmp-$(ShipTools._host_tag())-$deadpid-f"))
                    @test read(joinpath(bin, "$name.stale-ab"), String) == "personal aside"
                end
            end
        end
    end
end

@testset "the launcher digest list includes each current shared command" begin
    hashes = ShipTools._shipped_hashes(ShipTools.LAUNCHER_HASHES)
    for name in ShipTools.SHARED_LAUNCHERS
        lf = replace(read(joinpath(ShipTools.CLAUDE_LAUNCHER_SRC, name), String), "\r\n" => "\n")
        digest = bytes2hex(Base.invokelatest(Base.require(ShipTools._SHA_ID).sha256, lf))
        @testset "append $name $digest to comm/launcher-hashes.txt if missing" begin
            @test digest in get(hashes, name, ())
        end
    end
end

@testset "the library publishes first, and a script started after any rename sources it whole" begin
    files = ShipTools._comm_bin_files()
    lib = first(f for (f, n) in files if n == "comm-lib.sh")
    # With every part inside the file that sources it, comm-lib.sh is the one file a script sources from
    # another, so publishing it first is the whole order rule: no new script runs against the old library.
    @test first(files) == (lib, "comm-lib.sh")
    mktempdir() do dir
        bin = mkpath(joinpath(dir, "bin"))
        home = mkpath(joinpath(dir, "home"))
        # The previous release's bin: the same names, every one older than this tree's.
        foreach(((f, n),) -> write(joinpath(bin, n), n == "comm-lib.sh" ? "old=1\n" : "# previous release\n"), files)
        published = String[]
        bad = String[]
        in_home(home) do
            # install_comm's own loop; after each rename it makes, a script starts and sources the library.
            function rename(src, dst)
                Base.Filesystem.rename(src, dst)
                push!(published, basename(dst))
                Sys.isunix() && !success(`bash -c 'source "$1/comm-lib.sh"' _ $bin`) &&
                    push!(bad, "after $(basename(dst)): comm-lib.sh does not source")
            end
            problems = String[]
            ShipTools._publish_comm_bin!(problems, bin; rename = rename)
            @test isempty(problems)
        end
        @test first(published) == "comm-lib.sh"
        @test sort(published) == sort(last.(files))
        @test bad == String[]
    end
end

@testset "comm-lib.sh and sot-fe install as one file each, and comm-lib.sh defines what the loader defines" begin
    files = ShipTools._comm_bin_files()
    folder_of = Dict(n => f for (f, n) in files)
    parts_of = Dict{String,Vector{String}}()
    for entry in ("comm-lib.sh", "sot-fe")
        f = folder_of[entry]
        parts = [p for p in (ShipTools._comm_part_of(f, l) for l in eachline(joinpath(f, entry))) if p !== nothing]
        parts_of[entry] = parts
        @test !isempty(parts)
        @test !any(p -> haskey(folder_of, p), parts)        # a part does not install on its own
        text = ShipTools._comm_bin_text(f, entry)
        # Each part stands at its own source line, in order: the source text with every part line replaced by the
        # part's bytes (a final newline added when it lacks one). Red against a text that appends the parts at the end.
        expected = join((p = ShipTools._comm_part_of(f, l); p === nothing ? l : let b = read(joinpath(f, p), String)
                             isempty(b) || endswith(b, "\n") ? b : b * "\n" end)
                         for l in readlines(joinpath(f, entry); keep = true))
        @test text == expected
        @test all(l -> ShipTools._comm_part_of(f, l) === nothing, eachline(IOBuffer(text)))
    end
    if Sys.isunix()
        mktempdir() do home
            in_home(home) do
                # A bin an install from this repo's split layout left: the parts as files, and recorded.
                bin = mkpath(joinpath(home, ".sot-comm", "bin"))
                parts = vcat(values(parts_of)...)
                foreach(p -> write(joinpath(bin, p), "# previous release\n"), parts)
                write(joinpath(bin, ShipTools.COMM_MANIFEST), join(parts, "\n") * "\n")
                ShipTools.update_comm(clis = [:claude])
                @test !any(p -> ispath(joinpath(bin, p)), parts)
                # The functions and globals a script gets from the installed file are the repo loader's.
                probe = raw"""export LC_ALL=C; b0="$(compgen -v | sort)"; source "$1" >/dev/null || exit 9; declare -f
                    for v in $(compgen -v | sort | comm -13 <(printf "%s\n" "$b0") -); do declare -p "$v"; done"""
                # LC_ALL: `comm` reads the order `sort` wrote only in one locale on every computer; in another it took each variable of
                # the shell for one of the library's.
                defined(lib) = readlines(`bash -c $probe _ $lib`)
                installed, loader = defined(joinpath(bin, "comm-lib.sh")), defined(joinpath(folder_of["comm-lib.sh"], "comm-lib.sh"))
                @test length(installed) == length(loader) > 100
                @test [a => b for (a, b) in zip(installed, loader) if a != b] == []
                # sot-fe reaches its dispatch: every part it sourced is in the one file.
                @test occursin("sot-fe", read(Cmd(`bash $(joinpath(bin, "sot-fe")) help`; dir = home), String))
                # A script runs on the installed library.
                withenv("SOT_COMM_TEST_HOST" => "pin-host", "SOT_SELF_HOST" => "declared-host") do
                    out = read(Cmd(`bash $(joinpath(bin, "comm-context.sh"))`; dir = home), String)
                    @test occursin(r"(?m)^HOST=declared-host$", out)
                    @test occursin(r"(?m)^HANDLE_HOST=pin-host$", out)
                end
            end
        end
    end
end

@testset "the agents tools install flat from the four listed folders, sot-fe's parts inside it, the launchers by their own stage" begin
    # agents/CLAUDE.md, guarantee 13: the production list, not a test stager's.
    files = ShipTools._comm_bin_files()
    owner = Dict(n => f for (f, n) in files)
    root = ShipTools.REPO_ROOT
    @test Set(ShipTools._comm_bin_folders()) >= Set(joinpath(root, d) for d in ("agents", "agents/sot-fe", "agents/spawn", "agents/worktree"))
    parts = Set(p for l in eachline(joinpath(root, "agents", "sot-fe", "sot-fe"))
                for p in (ShipTools._comm_part_of(joinpath(root, "agents", "sot-fe"), l),) if p !== nothing)
    for d in ("agents", "agents/sot-fe", "agents/spawn", "agents/worktree")
        folder = joinpath(root, d)
        for f in readdir(folder)
            isfile(joinpath(folder, f)) && !endswith(f, ".md") || continue
            if f in parts
                @test !haskey(owner, f)                       # embedded in sot-fe, never a file of its own
            else
                @test get(owner, f, nothing) == folder        # one flat file, from this folder
            end
        end
    end
    for launcher in ("ccb", "ccx", "show-result")
        @test !haskey(owner, launcher)
    end
    @test owner["sot-fe"] == joinpath(root, "agents", "sot-fe")  # the tool, not the PATH wrapper
end

@testset "a source command the installer cannot install whole stops the install" begin
    mktempdir() do root
        lib = mkpath(joinpath(root, "lib"))
        app = mkpath(joinpath(root, "app"))
        loader = "x=1\nsource \"\$(dirname \"\${BASH_SOURCE[0]}\")/lib-a.sh\" || return 1\n"
        write(joinpath(lib, "lib.sh"), loader)
        write(joinpath(lib, "lib-a.sh"), "a() { :; }")       # no final newline: the installed text adds one
        write(joinpath(app, "app.sh"), "source \"\$SCRIPT_DIR/lib.sh\"\n")
        @test ShipTools._comm_bin_files([lib, app]) == [(lib, "lib.sh"), (app, "app.sh")]
        @test ShipTools._comm_bin_text(lib, "lib.sh") == "x=1\na() { :; }\n"
        # A CRLF checkout: the same lines match, and the bytes are kept.
        write(joinpath(lib, "lib.sh"), replace(loader, "\n" => "\r\n"))
        @test ShipTools._comm_bin_files([lib, app]) == [(lib, "lib.sh"), (app, "app.sh")]
        @test ShipTools._comm_bin_text(lib, "lib.sh") == "x=1\r\na() { :; }\n"
        write(joinpath(lib, "lib.sh"), loader)
        # Write `text` into `path`, and say whether `_comm_bin_files` then refuses the folders.
        function refused(path, text)
            old = read(path, String)
            write(path, text)
            try
                ShipTools._comm_bin_files([lib, app])
                return false
            catch e
                return e isa ErrorException && occursin("cannot install", e.msg)
            finally
                write(path, old)
            end
        end
        # A part sourced by any command but its own file's part line, wherever on the line it stands.
        for text in ("source \"\$SCRIPT_DIR/lib-a.sh\"\n",
                     "x=\"\$( . \"\$SCRIPT_DIR/lib-a.sh\"; a )\"\n",
                     "row=\"\$( ( . \"\$(dirname \"\${BASH_SOURCE[0]}\")/lib-a.sh\" || exit 2; a ) )\"\n",
                     "if source \"\$SCRIPT_DIR/lib-a.sh\"; then a; fi\n",
                     "[ -r \"\$D/lib-a.sh\" ] && . \"\$D/lib-a.sh\"\n")
            @test refused(joinpath(app, "app.sh"), text)
        end
        @test refused(joinpath(lib, "lib.sh"), loader * ". \"\$(dirname \"\$0\")/lib-a.sh\"\n")
        @test refused(joinpath(lib, "lib.sh"), loader * "true && . \"\$(dirname \"\${BASH_SOURCE[0]}\")/lib-a.sh\"\n")
        # A part that sources a file.
        @test refused(joinpath(lib, "lib-a.sh"), "source \"\$SCRIPT_DIR/app.sh\"\n")
        # Only the command's path is read: a comment naming a part is no refusal.
        @test !refused(joinpath(app, "app.sh"), "source \"\$SCRIPT_DIR/lib.sh\"   # a() is in lib-a.sh\n")
        # A comment line holds no command, whatever its prose looks like.
        @test !refused(joinpath(app, "app.sh"), "source \"\$SCRIPT_DIR/lib.sh\"\n    # reads `x`. lib-a.sh has it; (. lib-a.sh)\n")
        # Two files may source one part: each holds its text.
        write(joinpath(lib, "lib2.sh"), loader)
        @test ShipTools._comm_bin_files([lib, app]) == [(lib, "lib.sh"), (lib, "lib2.sh"), (app, "app.sh")]
        @test ShipTools._comm_bin_text(lib, "lib2.sh") == "x=1\na() { :; }\n"
    end
end

@testset "a file the scan cannot read stays listed, with every other file of its folder" begin
    mktempdir() do root
        lib = mkpath(joinpath(root, "lib"))
        app = mkpath(joinpath(root, "app"))
        write(joinpath(lib, "lib.sh"), "x=1\n")
        write(joinpath(app, "app.sh"), "y=1\n")
        files = [(lib, "lib.sh"), (app, "app.sh")]
        # The scan lists a file it cannot read (where mode bits are enforced), so only that file's folder fails.
        chmod(joinpath(app, "app.sh"), 0o000)
        unreadable = try read(joinpath(app, "app.sh")); false catch; true end
        unreadable ? (@test ShipTools._comm_bin_files([lib, app]) == files) : (@test_skip false)
        # A folder with two files, one unreadable at the scan: both names stay listed. A shorter list would
        # let the install's prune delete the folder's other scripts from the bin and record the shorter list,
        # when the file reads again at its folder's publish and the install succeeds.
        write(joinpath(app, "app2.sh"), "z=1\n")
        unreadable ? (@test ShipTools._comm_bin_files([lib, app]) == [(lib, "lib.sh"), (app, "app.sh"), (app, "app2.sh")]) : (@test_skip false)
        chmod(joinpath(app, "app.sh"), 0o644)
        @test ShipTools._comm_bin_files([lib, app]) == [(lib, "lib.sh"), (app, "app.sh"), (app, "app2.sh")]
    end
end

@testset "after the library's folder records a problem, no other folder publishes" begin
    mktempdir() do root
        bin = mkpath(joinpath(root, "bin"))
        names = last.(ShipTools._comm_bin_files())
        refuse(name) = (src, dst) -> basename(dst) == name ? error("refused") : Base.Filesystem.rename(src, dst)
        problems = String[]
        files = ShipTools._publish_comm_bin!(problems, bin; rename = refuse("comm-lib.sh"))
        @test length(problems) == 2 && occursin("(not published: the library's folder recorded a problem)", problems[2])
        @test sort(last.(files)) == sort(names)
        @test isempty(readdir(bin))
        # A later folder's problem is its own: the others publish.
        problems = String[]
        ShipTools._publish_comm_bin!(problems, bin; rename = refuse("comm-send.sh"))
        @test length(problems) == 1
        @test sort(readdir(bin)) == sort(filter(!=("comm-send.sh"), names))
    end
end

@testset "a refusal lets go of the file it was reading" begin
    # An error inside a line loop over an open file would hold the file until GC; on Windows a held file cannot be
    # removed. GC stays off, so a leaked stream would still be open at the check.
    held(path) = Sys.iswindows() ? !(try rm(path); true catch; false end) :
        (rp = realpath(path); any(fd -> (try readlink(joinpath("/proc/self/fd", fd)) catch; "" end) == rp, readdir("/proc/self/fd")))
    mktempdir() do root
        list = joinpath(root, "list.txt")
        write(list, "missing\n")
        lib = mkpath(joinpath(root, "lib"))
        write(joinpath(lib, "lib.sh"), "source \"\$(dirname \"\${BASH_SOURCE[0]}\")/part.sh\" || return 1\n")
        part = joinpath(lib, "part.sh")
        write(part, "p=1\n")
        chmod(part, 0o000)
        unreadable = try read(part); false catch; true end
        GC.enable(false)
        try
            @test (try ShipTools._comm_bin_folders(list, root); false catch; true end)
            Sys.isapple() ? (@test_skip false) : (@test !held(list))
            if unreadable && !Sys.isapple()
                @test (try ShipTools._comm_bin_text(lib, "lib.sh"); false catch; true end)
                @test !held(joinpath(lib, "lib.sh"))
            else
                @test_skip false
            end
        finally
            GC.enable(true)
            chmod(part, 0o644)
        end
    end
end

@testset "install_comm makes a new comm folder its user's alone" begin
    # The process mask: set it and get the old one back. Windows has no umask, so its branch is never lowered there.
    @static if Sys.iswindows()
        set_process_umask(mask) = nothing
    else
        set_process_umask(mask) = ccall(:umask, Base.Cmode_t, (Base.Cmode_t,), mask)
    end
    mktempdir() do home
        chmod(home, 0o755)
        # ADR 0049, User isolation: a new folder is 0700 whatever the caller's mask. The mask is process-wide,
        # so it is set around the install only.
        old = set_process_umask(0o022)
        try
            in_home(home) do
                ShipTools.install_comm(clis = Symbol[])
            end
        finally
            old === nothing || set_process_umask(old)
        end
        comm = joinpath(home, ".sot-comm")
        @test isfile(joinpath(comm, "VERSION"))
        if Sys.iswindows()
            @test_skip false
        else
            @test filemode(comm) & 0o777 == 0o700
            @test filemode(joinpath(comm, "bin", "comm-poll.sh")) & 0o777 == 0o755
        end
    end
end
