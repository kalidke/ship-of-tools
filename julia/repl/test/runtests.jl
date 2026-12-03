using Test
using Pkg
using Sockets
using ShipToolsRepl

# Reach the non-exported streaming internals under test.
const DR = ShipToolsRepl

include("answer_then_next.jl")

# A case column of escape_cases.tsv: \e is ESC, \a BEL, \t a tab, \\ a backslash.
function unescape_case(col)
    out = IOBuffer()
    chars = collect(String(col))
    i = 1
    while i <= length(chars)
        if chars[i] == '\\'
            i += 1
            write(out, Dict('e' => '\e', 'a' => '\a', 't' => '\t', '\\' => '\\')[chars[i]])
        else
            write(out, chars[i])
        end
        i += 1
    end
    String(take!(out))
end

# An output stream that counts the `write` calls that reach it.
mutable struct CountingIO <: IO
    writes::Int
    bytes::Vector{UInt8}
end
CountingIO() = CountingIO(0, UInt8[])
function Base.unsafe_write(io::CountingIO, p::Ptr{UInt8}, n::UInt)
    io.writes += 1
    append!(io.bytes, unsafe_wrap(Array, p, n))
    return n
end
Base.write(io::CountingIO, b::UInt8) = (io.writes += 1; push!(io.bytes, b); 1)
Base.flush(::CountingIO) = nothing

@testset "ShipToolsRepl streaming" begin

    @testset "the shim puts only a person's verbs in Main" begin
        # The daemon starts a row's child with `using ShipToolsRepl`, so every export is a name in the row's Main.
        @test sort(filter(!=(:ShipToolsRepl), names(ShipToolsRepl))) == [:BrowserView, :browserview, :wglshow]
        # A package with a `serve` of its own keeps the bare name beside the shim.
        other = Module(:OtherPackage)
        Core.eval(other, :(export serve; serve(x) = (:other, x)))
        main = Module(:RowMain)
        Core.eval(main, :(using ShipToolsRepl))
        Core.eval(main, :(const OtherPackage = $other; using .OtherPackage))
        @test Core.eval(main, :(serve(1))) == (:other, 1)
    end

    @testset "utf8_prefix splits on char boundary" begin
        # "é" is 0xC3 0xA9. A buffer ending mid-char must hold the partial byte
        # back so we never emit invalid UTF-8 (json_write would serialize it
        # as garbage on the other side of the pipe).
        full = Vector{UInt8}("aé")              # [0x61, 0xC3, 0xA9]
        s, rest = DR.utf8_prefix(full)
        @test s == "aé"
        @test isempty(rest)

        partial = full[1:2]                     # "a" + leading byte of é
        s2, rest2 = DR.utf8_prefix(partial)
        @test s2 == "a"
        @test rest2 == UInt8[0xC3]
        # Completing the char emits it.
        s3, rest3 = DR.utf8_prefix(vcat(rest2, UInt8[0xA9]))
        @test s3 == "é"
        @test isempty(rest3)
    end

    @testset "an invalid byte holds back no later output" begin
        # Only a character a chunk cut waits for its other bytes; an invalid byte anywhere else goes on at once.
        s, rest = DR.utf8_prefix(UInt8[0x61, 0xff, 0x62])
        @test codeunits(s) == UInt8[0x61, 0xff, 0x62]
        @test isempty(rest)
        s2, rest2 = DR.utf8_prefix(UInt8[0x61, 0xff, 0x62, 0xe3, 0x81])
        @test codeunits(s2) == UInt8[0x61, 0xff, 0x62]
        @test rest2 == UInt8[0xe3, 0x81]
    end

    @testset "write_json_string writes U+FFFD for a malformed character" begin
        # Program output is bytes: every String must serialize, as valid UTF-8.
        @test sprint(DR.write_json_string, String(UInt8[0x61, 0xff, 0x62, 0x01])) == "\"a\ufffdb\\u0001\""
        @test sprint(DR.write_json_string, String(UInt8[0x78, 0xe3, 0x81])) == "\"x\ufffd\""
    end

    @testset "value_frames_for: text/plain for a plain value" begin
        frames = DR.value_frames_for(42)
        @test length(frames) == 1
        @test frames[1][:kind] == "value"
        @test frames[1][:mime] == "text/plain"
        @test strip(frames[1][:text]) == "42"
    end

    @testset "a BrowserView shows its origin, never its secret path (decision 0031)" begin
        # A wrapped BrowserView is rendered as text like any value; that text reaches logs and sot-fe output.
        bv = DR.BrowserView("http://127.0.0.1:41234/0123456789abcdef0123456789abcdef", false)
        for s in (repr(bv), string(bv), sprint(show, MIME"text/plain"(), bv), repr((bv,)),
                  sprint(show, MIME"text/plain"(), [bv]), sprint(show, MIME"text/plain"(), Dict(:fig => bv)))
            @test !occursin("0123456789abcdef", s)
            @test occursin("127.0.0.1:41234", s)
        end
        @test all(f -> !occursin("0123456789abcdef", string(get(f, :text, ""))), DR.value_frames_for((bv,)))
        # A userinfo is dropped whole, even one with a raw `@` in it.
        @test repr(DR.BrowserView("https://alice@password@127.0.0.1:41234/x", false)) ==
              "BrowserView(https://127.0.0.1:41234/…, open = false)"
    end

    @testset "value_frames_for: BrowserView emits a browser frame (ADR 0032)" begin
        url = "http://127.0.0.1:1237/browser-display/abcd"
        frames = DR.value_frames_for(DR.BrowserView(url))
        @test length(frames) == 1
        @test frames[1][:kind] == "browser"
        @test frames[1][:url] == url
        # browserview() is the exported constructor and round-trips identically.
        @test DR.value_frames_for(DR.browserview(url)) == frames
        # Auto-open is on by default; `open = false` (serve-only, or opened on one named
        # frontend with `open = "<name>"`) rides the frame so front-ends can
        # skip the broadcast browser-open.
        @test frames[1][:open] === true
        no_open = DR.value_frames_for(DR.browserview(url; open = false))
        @test length(no_open) == 1
        @test no_open[1][:open] === false
        @test no_open[1][:url] == url
    end

    @testset "stream_eval_frames: stdout then value, in order" begin
        frames = Dict[]
        DR.stream_eval_frames(f -> push!(frames, f)) do
            print("hello")
            21 + 21
        end
        kinds = [f[:kind] for f in frames]
        @test "stdout" in kinds
        @test last(kinds) == "value"          # value comes after stdout
        sout = join(f[:text] for f in frames if f[:kind] == "stdout")
        @test occursin("hello", sout)
        valf = frames[findlast(f -> f[:kind] == "value", frames)]
        @test strip(valf[:text]) == "42"
    end

    @testset "stream_eval_frames: error frame on throw" begin
        frames = Dict[]
        DR.stream_eval_frames(f -> push!(frames, f)) do
            error("boom")
        end
        errs = filter(f -> f[:kind] == "error", frames)
        @test length(errs) == 1
        @test occursin("boom", errs[1][:message])
        @test !isempty(errs[1][:stacktrace])    # captured a backtrace
    end

    # The terminal-escape grammar and its bound are `sot_protocol::escapes`'s; the cases are the same file its tests read.
    cases_of(file) = [
        (unescape_case(c[1]), unescape_case(length(c) >= 3 ? c[3] : ""))
        for c in (split(l, '\t'; keepempty = true) for l in eachline(joinpath(@__DIR__, file)) if !startswith(l, '#'))
        if length(c) >= 1
    ]
    @testset "escape_prefix holds what the shared cases say and nothing else" begin
        # The hand-written table and the 3,000 random texts the Rust side's seeded generator makes: each text, as the end
        # of a chunk, is cut where `sot_protocol::escapes::open_tail` says.
        for (file, least) in (("escape_cases.tsv", 20), ("escape_random.tsv", 3000))
            cases = cases_of(file)
            @test length(cases) >= least
            bad = [input for (input, held) in cases
                   if DR.escape_prefix(input) != (String(codeunits(input)[1:ncodeunits(input)-ncodeunits(held)]), held)]
            @test isempty(bad)
        end
    end

    @testset "escape_prefix: an opener inside a whole string is the string's, and what never ends is held to the bound" begin
        @test DR.escape_prefix("a\e]0;t\eXu\a") == ("a\e]0;t\eXu\a", "")
        @test DR.escape_prefix("p\eXabc") == ("p", "\eXabc")
        # A text that is linear to read: a megabyte of openers, with the cache of where the next terminator is.
        @test @elapsed(DR.escape_prefix("\e]"^(1 << 19))) < 5
    end

    @testset "escape_prefix: the bound is the grammar's" begin
        max = DR.MAX_ESCAPE_SEQUENCE
        @test max == 4096
        # A string that can still be finished within the bound is held, a longer one is data.
        fits = "\e]8;;" * "u"^(max - 6)          # one byte short of the bound: a terminator would make it exactly `max`
        @test DR.escape_prefix("a" * fits) == ("a", fits)
        too_long = "\e]8;;" * "u"^(max - 5)
        @test DR.escape_prefix("a" * too_long) == ("a" * too_long, "")
        # An ESC far back is not examined, and an unfinished CSI is held up to the same bound.
        @test DR.escape_prefix("\e[" * "1"^(max)) == ("\e[" * "1"^(max), "")
        @test DR.escape_prefix("x"^70000 * "\e[1;3") == ("x"^70000, "\e[1;3")
    end

    @testset "stream_pipe: no frame splits a sequence, between writes and at a long cut" begin
        ESC_HOLD = DR.ESCAPE_HOLD_SECONDS[]
        DR.ESCAPE_HOLD_SECONDS[] = 5.0              # a loaded machine must not turn a pause into a release
        for (chunks, whole) in (
            (("a\e[3", "1mred\e", "[39m b \e]8;;ht", "tp://x\e\\link", "\e[0"), "a\e[31mred\e[39m b \e]8;;http://x\e\\link\e[0"),
            (("x"^65236 * "\e]8;;http://example.com/" * "a"^400, "\e\\link\e]8;;\e\\\n"),
             "x"^65236 * "\e]8;;http://example.com/" * "a"^400 * "\e\\link\e]8;;\e\\\n"),
        )
            pipe = Pipe()
            Base.link_pipe!(pipe; reader_supports_async = true, writer_supports_async = true)
            texts = String[]
            reader = @async DR.stream_pipe(pipe, f -> push!(texts, f[:text]), "stdout"; hold = true)
            for chunk in chunks
                write(pipe.in, chunk); flush(pipe.in); sleep(0.05)
            end
            close(pipe.in)
            wait(reader)
            @test join(texts) == whole
            for t in texts[1:end-1]
                @test DR.escape_prefix(t) == (t, "")
            end
        end
        DR.ESCAPE_HOLD_SECONDS[] = ESC_HOLD
        # An eval an agent submitted holds nothing: its frames are cut where the bytes were.
        pipe = Pipe()
        Base.link_pipe!(pipe; reader_supports_async = true, writer_supports_async = true)
        texts = String[]
        reader = @async DR.stream_pipe(pipe, f -> push!(texts, f[:text]), "stdout")
        write(pipe.in, "a\e[3"); flush(pipe.in); sleep(0.1)
        @test texts == ["a\e[3"]
        close(pipe.in); wait(reader)
    end

    @testset "stream_pipe: nothing a program prints waits past the hold, and a whole string's opener holds nothing" begin
        # Output after an opener that never ends: held for the next bytes, released when the program is quiet for the hold.
        pipe = Pipe()
        Base.link_pipe!(pipe; reader_supports_async = true, writer_supports_async = true)
        texts = String[]
        reader = @async DR.stream_pipe(pipe, f -> push!(texts, f[:text]), "stdout"; hold = true)
        t0 = time()
        write(pipe.in, "\e]0;title\eXnot a string\aline 1\n"); flush(pipe.in)   # a whole OSC: nothing is held
        sleep(0.05)
        @test texts == ["\e]0;title\eXnot a string\aline 1\n"]
        write(pipe.in, "\eXnever ends\nline 2\n"); flush(pipe.in)
        for _ in 1:100
            length(texts) >= 2 && break
            sleep(0.01)
        end
        @test texts == ["\e]0;title\eXnot a string\aline 1\n", "\eXnever ends\nline 2\n"]
        @test time() - t0 < 2                       # released by the hold's end, not by the end of the stream
        close(pipe.in); wait(reader)
        # A program that goes on writing does not hold the text longer: the hold's time runs from when the sequence began to wait.
        pipe = Pipe()
        Base.link_pipe!(pipe; reader_supports_async = true, writer_supports_async = true)
        texts = String[]
        reader = @async DR.stream_pipe(pipe, f -> push!(texts, f[:text]), "stdout"; hold = true)
        t0 = time()
        write(pipe.in, "\eP"); flush(pipe.in)
        for i in 1:20
            write(pipe.in, "line $i\n"); flush(pipe.in); sleep(0.03)
        end
        @test !isempty(texts) && startswith(join(texts), "\ePline 1")
        @test time() - t0 < 2
        close(pipe.in); wait(reader)
        @test join(texts) == "\eP" * join("line $i\n" for i in 1:20)
        # After one hold is let go, the next sequence is its own: it keeps its full time, and is not let go with the first's.
        pipe = Pipe()
        Base.link_pipe!(pipe; reader_supports_async = true, writer_supports_async = true)
        texts = String[]
        reader = @async DR.stream_pipe(pipe, f -> push!(texts, f[:text]), "stdout"; hold = true)
        write(pipe.in, "\eXfirst"); flush(pipe.in)
        for _ in 1:100
            isempty(texts) || break
            sleep(0.01)
        end
        @test texts == ["\eXfirst"]                  # the first, let go after its hold
        write(pipe.in, "\e[3"); flush(pipe.in); sleep(0.03)
        write(pipe.in, "2mgreen\n"); flush(pipe.in); sleep(0.05)
        @test texts == ["\eXfirst", "\e[32mgreen\n"]   # not split: the new sequence waited its own time
        close(pipe.in); wait(reader)
        # The bound: past it nothing is held, whatever the program goes on to print.
        pipe = Pipe()
        Base.link_pipe!(pipe; reader_supports_async = true, writer_supports_async = true)
        texts = String[]
        DR.ESCAPE_HOLD_SECONDS[] = 30.0
        reader = @async DR.stream_pipe(pipe, f -> push!(texts, f[:text]), "stdout"; hold = true)
        write(pipe.in, "\eX" * "x"^(DR.MAX_ESCAPE_SEQUENCE - 3)); flush(pipe.in); sleep(0.1)
        @test isempty(texts)
        write(pipe.in, "yz\n"); flush(pipe.in); sleep(0.2)
        @test join(texts) == "\eX" * "x"^(DR.MAX_ESCAPE_SEQUENCE - 3) * "yz\n"
        DR.ESCAPE_HOLD_SECONDS[] = 0.1
        close(pipe.in); wait(reader)
    end

    @testset "stream_eval_frames: an agent's error report has the frames it had before, a person's is no different" begin
        # The shim's frames in an error's stack, from the base this work started on: the closure, `run_user_code`, then
        # `stream_eval_frames` itself, with nothing between (a keyword-argument method adds `#stream_eval_frames#N`).
        for color in (false, true)
            frames = Dict[]
            helper() = error("boom")
            DR.EVAL_COLOR[] = color
            DR.stream_eval_frames(x -> push!(frames, x)) do
                helper()
            end
            names = [replace(string(sf[:fn]), r"#\d+$" => "#N", r"##\d+$" => "##N") for sf in only(f for f in frames if f[:kind] == "error")[:stacktrace]]
            at = findfirst(==("run_user_code"), names)
            @test at !== nothing
            @test names[at-1:at+1] == ["#stream_eval_frames##N", "run_user_code", "stream_eval_frames"]
            @test !any(n -> startswith(n, "#stream_eval_frames#") && !startswith(n, "#stream_eval_frames##"), names)
            @test names[1:2] == ["error", "helper"]
        end
        DR.EVAL_COLOR[] = false
    end

    @testset "stream_eval_frames: an eval a person typed takes color; one an agent submitted is as it always was" begin
        run_eval(color; f) = (frames = Dict[]; DR.EVAL_COLOR[] = color; DR.stream_eval_frames(f, x -> push!(frames, x)); frames)
        body() = begin
            println(get(stdout, :color, false), " ", get(stderr, :color, false))
            printstyled("red"; color = :red)
            @warn "careful"
            ff(x::Int, y::Int) = x; ff(x::Float64, y::String) = x
            try; ff(1, "a"); catch e; Base.showerror(stderr, e); end
            ff(1, "a")
        end
        text(frames, kind) = join(f[:text] for f in frames if f[:kind] == kind)
        colored = run_eval(true; f = body)
        plain = run_eval(false; f = body)
        @test startswith(text(colored, "stdout"), "true true\n")
        @test occursin("\e[31mred\e[39m", text(colored, "stdout"))
        @test occursin("\e[33m\e[1m", text(colored, "stderr")) && occursin("careful", text(colored, "stderr"))
        @test occursin("\e[", only(f for f in colored if f[:kind] == "error")[:message])
        # The agent's eval: no escape anywhere, and the error keeps the `!Matched` markers Julia prints without color.
        @test startswith(text(plain, "stdout"), "false false\n")
        @test !any(f -> any(v -> v isa String && occursin('\e', v), values(f)), plain)
        @test occursin("!Matched::", only(f for f in plain if f[:kind] == "error")[:message])
        @test occursin("!Matched::", text(plain, "stderr"))
        # `display` takes the stream's color, as `show` into it does (the shim's display stack writes to `EvalStdout`).
        struct Hue end
        Base.show(io::IO, ::MIME"text/plain", ::Hue) = printstyled(io, "hue"; color = :green)
        shown(color) = text(run_eval(color; f = () -> display(TextDisplay(DR.EvalStdout()), Hue())), "stdout")
        @test shown(true) == "\e[32mhue\e[39m\n" && shown(false) == "hue\n"
    end

    @testset "stream_eval_frames: what user code sees of its streams" begin
        for color in (false, true)
            frames = Dict[]
            DR.EVAL_COLOR[] = color
            DR.stream_eval_frames(x -> push!(frames, x)) do
                print("abc")
                println(" ", stdout isa IOContext, " ", isreadable(stdout), " ", isopen(stdout), " ", displaysize(stdout))
                flush(stdout)
                redirect_stdout(devnull) do
                    println("swallowed")
                end
                println("back")
                try; readavailable(stdout); catch e; println("readavailable: ", typeof(e)); end
            end
            out = join(f[:text] for f in frames if f[:kind] == "stdout")
            @test startswith(out, "abc $color false true (24, 80)\nback\n")      # nothing an eval printed is swallowed by a read
            @test occursin("readavailable: ", out)
        end
        DR.EVAL_COLOR[] = false
    end

    @testset "value_frames_for: ordinary values read exactly as they did without color" begin
        struct Pt; x::Int; y::Int; end
        for v in (42, 3.5, "hello", "\e[31m", "tab\tand \"quote\"", [1, 2, 3], (a = 1, b = "x"), Pt(1, 2), :sym, nothing, 1:3, Dict(1 => "a"))
            DR.EVAL_COLOR[] = true
            text = DR.value_frames_for(v)[1][:text]
            DR.EVAL_COLOR[] = false
            @test text == sprint(show, MIME"text/plain"(), v)
            @test text == DR.value_frames_for(v)[1][:text]
        end
        struct Hued end
        Base.show(io::IO, ::MIME"text/plain", ::Hued) = printstyled(io, "hued"; color = :green)
        DR.EVAL_COLOR[] = true
        @test DR.value_frames_for(Hued())[1][:text] == "\e[32mhued\e[39m"
        DR.EVAL_COLOR[] = false
        @test DR.value_frames_for(Hued())[1][:text] == "hued"
    end

    @testset "discover_project walks up to Project.toml" begin
        dir, toml, source = DR.discover_project(@__FILE__)
        @test source == :discovered
        @test isfile(joinpath(dir, "Project.toml"))
    end

    # ---- end-to-end: drive serve() over in-memory streams --------------------
    # serve runs the eval on an @async task and streams repl.frame evts, then a
    # terminal res. We feed NDJSON requests and read the envelopes back.
    function drive(requests::Vector{String}; idle_timeout = 20.0)
        bs_in = Base.BufferStream()
        bs_out = Base.BufferStream()
        srv = @async DR.serve(bs_in, bs_out)
        # Watchdog: if serve wedges, unblock the reader so the test fails loud
        # instead of hanging.
        @async begin
            sleep(idle_timeout)
            close(bs_out)
            close(bs_in)
        end
        return bs_in, bs_out, srv
    end

    function read_until_res(bs_out)
        envs = Any[]
        while true
            line = readline(bs_out)            # "" on EOF (watchdog close)
            isempty(line) && (eof(bs_out) ? break : continue)
            env = DR.json_read(line)
            push!(envs, env)
            get(env, :kind, "") == "res" && break
        end
        return envs
    end

    @testset "serve: the stack an agent's code prints has the shim's frames and signatures it had before color" begin
        # The shim's own frames in a backtrace the eval prints itself, signatures included, from the base this work started on
        # (one fixed probe through `repl.eval`; closure numbers and file lines normalized). The color choice is state the eval
        # reads, so it is in no argument and no type parameter of a frame the user's code runs under.
        shim = [
            "#run_eval_streaming##N",
            "(::ShipToolsRepl.var\"#stream_eval_frames##N#stream_eval_frames##N\"{ShipToolsRepl.var\"#run_eval_streaming##N#run_eval_streaming##N\"{Expr}})()",
            "user_signals(f::ShipToolsRepl.var\"#stream_eval_frames##N#stream_eval_frames##N\"{ShipToolsRepl.var\"#run_eval_streaming##N#run_eval_streaming##N\"{Expr}})",
            "run_user_code(f::ShipToolsRepl.var\"#stream_eval_frames##N#stream_eval_frames##N\"{ShipToolsRepl.var\"#run_eval_streaming##N#run_eval_streaming##N\"{Expr}})",
            "stream_eval_frames(f::ShipToolsRepl.var\"#run_eval_streaming##N#run_eval_streaming##N\"{Expr}, emit::ShipToolsRepl.var\"#make_emit##N#make_emit##N\"{Base.BufferStream, Int64, Int64})",
            "run_eval_streaming(emit::ShipToolsRepl.var\"#make_emit##N#make_emit##N\"{Base.BufferStream, Int64, Int64}, mode::String, code::String)",
            "#handle_eval##N",
            "(::ShipToolsRepl.var\"#spawn_eval##N#spawn_eval##N\"{ShipToolsRepl.var\"#handle_eval##N#handle_eval##N\"{String, String}, Base.BufferStream, Int64, Int64, String, Dict{Symbol, Any}})()",
            "held_task(f::ShipToolsRepl.var\"#spawn_eval##N#spawn_eval##N\"{ShipToolsRepl.var\"#handle_eval##N#handle_eval##N\"{String, String}, Base.BufferStream, Int64, Int64, String, Dict{Symbol, Any}})",
        ]
        for color in (false, true)
            bs_in, bs_out, _ = drive(String[])
            payload = Dict(:eval_id => 5, :code => "try; error(\"boom\"); catch; Base.show_backtrace(stdout, catch_backtrace()); end")
            color && (payload[:color] = true)
            write(bs_in, sprint(DR.json_write, Dict(:v => 1, :id => 9, :op => "repl.eval", :payload => payload)) * "\n")
            flush(bs_in)
            envs = read_until_res(bs_out)
            close(bs_in)
            text = replace(join(e[:payload][:frame][:text] for e in envs if get(e, :op, "") == "repl.frame" && e[:payload][:frame][:kind] == "stdout"), r"\e\[[0-9;]*m" => "")
            sigs = [replace(m.captures[1], r"#\d+" => "#N") for m in eachmatch(r"^\s*\[\d+\] (.*)$"m, text)]
            at = findfirst(==(shim[1]), sigs)
            @test at !== nothing
            @test sigs[at:at+length(shim)-1] == shim
        end
    end

    @testset "serve: repl.eval streams frames + terminal res" begin
        bs_in, bs_out, _ = drive(String[])
        req = sprint(DR.json_write, Dict(
            :v => 1, :id => 7, :op => "repl.eval",
            :payload => Dict(:eval_id => 99, :code => "print(\"hi\"); 1+2"),
        ))
        write(bs_in, req * "\n")
        flush(bs_in)
        envs = read_until_res(bs_out)
        close(bs_in)

        evts = [e for e in envs if get(e, :kind, "") == "evt" && e[:op] == "repl.frame"]
        @test !isempty(evts)
        # every evt is correlated to the request + eval
        @test all(e -> e[:id] == 7, evts)
        @test all(e -> e[:payload][:eval_id] == 99, evts)
        framekinds = [e[:payload][:frame][:kind] for e in evts]
        @test "stdout" in framekinds
        @test "value" in framekinds
        @test last(framekinds) == "done"       # done is the terminal frame
        # terminal res ack
        res = envs[end]
        @test res[:kind] == "res"
        @test res[:op] == "repl.eval"
        @test res[:payload][:eval_id] == 99
    end

    @testset "serve: a child says once, at the start of its first eval, why the REPL before it ended and why it has no display" begin
        evals(bs_in, bs_out, ids) = map(ids) do eval_id
            write(bs_in, sprint(DR.json_write, Dict(:v => 1, :id => eval_id, :op => "repl.eval",
                :payload => Dict(:eval_id => eval_id, :code => "1"))) * "\n")
            flush(bs_in)
            [e[:payload][:frame] for e in read_until_res(bs_out) if get(e, :op, "") == "repl.frame"]
        end
        first, second = withenv("SOT_NO_DISPLAY" => "Xvfb is not installed: none on the daemon's PATH") do
            bs_in, bs_out, _ = drive(String[])
            frames = evals(bs_in, bs_out, (1, 2))
            close(bs_in)
            frames
        end
        @test first[1][:kind] == "stderr"
        @test occursin("no display of its own (Xvfb is not installed: none on the daemon's PATH)", first[1][:text])
        @test occursin("CairoMakie and WGLMakie (wglshow) work", first[1][:text])
        @test !any(f -> f[:kind] == "stderr", second)
        # A child with a display says nothing.
        bs_in, bs_out, _ = drive(String[])
        (quiet,) = evals(bs_in, bs_out, (3,))
        close(bs_in)
        @test !any(f -> f[:kind] == "stderr", quiet)
        # A child whose predecessor the daemon ended says why, once, before anything else; with no display as well, it
        # says both in one frame.
        ended = "the REPL before this one was ended because its own display (Xvfb) ended"
        told, after = withenv("SOT_PREVIOUS_END" => ended) do
            bs_in, bs_out, _ = drive(String[])
            frames = evals(bs_in, bs_out, (4, 5))
            close(bs_in)
            frames
        end
        @test told[1][:kind] == "stderr"
        @test told[1][:text] == "sot: $ended.\n"
        @test !any(f -> f[:kind] == "stderr", after)
        (both,) = withenv("SOT_PREVIOUS_END" => ended, "SOT_NO_DISPLAY" => "Xvfb did not start: denied") do
            bs_in, bs_out, _ = drive(String[])
            frames = evals(bs_in, bs_out, (6,))
            close(bs_in)
            frames
        end
        @test count(f -> f[:kind] == "stderr", both) == 1
        @test startswith(both[1][:text], "sot: $ended.\nsot: this REPL has no display of its own (Xvfb did not start: denied)")
    end

    @testset "serve: run_file missing-file failure is VISIBLE (error+done frames)" begin
        # The res-only error was silently dropped for fire-and-forget runs
        # (the supervisor drops untracked res acks by design), making a
        # missing file indistinguishable from a run that never happened —
        # the 2026-07-24 field failure where --fresh include never ran. The
        # failure must stream as error+done frames like any other eval error.
        bs_in, bs_out, _ = drive(String[])
        req = sprint(DR.json_write, Dict(
            :v => 1, :id => 9, :op => "repl.run_file",
            :payload => Dict(:eval_id => 77, :path => "/nonexistent/nope.jl"),
        ))
        write(bs_in, req * "\n")
        flush(bs_in)
        envs = read_until_res(bs_out)
        close(bs_in)
        evts = [e for e in envs if get(e, :kind, "") == "evt" && e[:op] == "repl.frame"]
        framekinds = [e[:payload][:frame][:kind] for e in evts]
        @test "error" in framekinds
        @test last(framekinds) == "done"
        @test all(e -> e[:payload][:eval_id] == 77, evts)
        res = envs[end]
        @test res[:kind] == "res" && res[:op] == "repl.run_file"
        @test occursin("no such file", String(res[:payload][:error]))
    end

    @testset "serve: a run of a file takes color only when its request says so" begin
        path = tempname() * ".jl"
        write(path, "printstyled(\"red\"; color = :red); println(); println(get(stdout, :color, false))\n")
        for color in (true, false)
            bs_in, bs_out, _ = drive(String[])
            payload = Dict(:eval_id => 61, :path => path)
            color && (payload[:color] = true)
            write(bs_in, sprint(DR.json_write, Dict(:v => 1, :id => 12, :op => "repl.run_file", :payload => payload)) * "\n")
            flush(bs_in)
            envs = read_until_res(bs_out)
            # the res comes before the include ends; read on to its done frame
            frames = [e[:payload][:frame] for e in envs if get(e, :op, "") == "repl.frame"]
            while !any(f -> f[:kind] == "done", frames)
                line = readline(bs_out)
                isempty(line) && break
                e = DR.json_read(line)
                get(e, :op, "") == "repl.frame" && push!(frames, e[:payload][:frame])
            end
            close(bs_in)
            text = join(f[:text] for f in frames if f[:kind] == "stdout")
            @test occursin("\e[31mred\e[39m", text) == color
            @test occursin("$color\n", text)
        end
        rm(path; force = true)
    end

    @testset "serve: run_file include announces a browser frame mid-include" begin
        # A --fresh run reaches the shim as a fresh=false run_file after the
        # daemon bounced the child; the include runs INSIDE stream_eval_frames,
        # so a serve in the file (wglshow / a wrapper that swallows the return
        # value) must stream its browser frame like any mid-eval announce.
        path = tempname() * ".jl"
        write(path, """
            ShipToolsRepl.announce_browserview(ShipToolsRepl.BrowserView("http://127.0.0.1:59994/"))
            println("served")
            nothing
            """)
        bs_in, bs_out, _ = drive(String[])
        req = sprint(DR.json_write, Dict(
            :v => 1, :id => 11, :op => "repl.run_file",
            :payload => Dict(:eval_id => 78, :path => path),
        ))
        write(bs_in, req * "\n")
        flush(bs_in)
        envs = read_until_res(bs_out)
        close(bs_in)
        rm(path; force = true)
        evts = [e for e in envs if get(e, :kind, "") == "evt" && e[:op] == "repl.frame"]
        framekinds = [e[:payload][:frame][:kind] for e in evts]
        @test "browser" in framekinds
        @test "stdout" in framekinds
        @test last(framekinds) == "done"
        bf = evts[findfirst(==("browser"), framekinds)][:payload][:frame]
        @test bf[:url] == "http://127.0.0.1:59994/" && bf[:open] == true
        @test all(e -> e[:payload][:eval_id] == 78, evts)
    end

    run_file_line(id, path) = sprint(DR.json_write, Dict(:v => 1, :id => id, :op => "repl.run_file",
        :payload => Dict(:eval_id => id, :path => path))) * "\n"
    # An interrupt request; `eval_ids` names the evals it means, `nothing` none (any eval).
    interrupt_line(id, eval_ids) = sprint(DR.json_write, Dict(:v => 1, :id => id, :op => "repl.interrupt",
        :payload => eval_ids === nothing ? Dict() : Dict(:eval_ids => eval_ids))) * "\n"

    # Every envelope until each request in `ids` has its res (or the stream closes).
    function read_until_answered(bs_out, ids)
        envs = Any[]
        left = Set(ids)
        while !isempty(left)
            line = readline(bs_out)
            isempty(line) && (eof(bs_out) ? break : continue)
            env = DR.json_read(line)
            push!(envs, env)
            get(env, :kind, "") == "res" && delete!(left, get(env, :id, 0))
        end
        return envs
    end
    frames_of(envs, n) = [e[:payload][:frame] for e in envs if get(e, :kind, "") == "evt" && get(e, :id, 0) == n]
    # Reads until request `n` prints `text`, so its user code is running (or the stream closes).
    function read_until_printed(bs_out, n, text)
        while !eof(bs_out)
            env = DR.json_read(readline(bs_out))
            any(f -> f[:kind] == "stdout" && occursin(text, f[:text]), frames_of(Any[env], n)) && return
        end
    end
    res_of(envs, n) = only(e[:payload] for e in envs if get(e, :kind, "") == "res" && get(e, :id, 0) == n)

    # A client sends its next request the moment an answer's done frame arrives. The answered eval is over by then, so
    # the next request is accepted: after an eval, after a run_file, and after an eval whose streaming machinery failed
    # (a `work` that throws, spawned directly), which is answered with an `internal repl error` frame.
    @testset "serve: a request sent the moment $case answers is accepted" for case in
            ("repl.eval", "repl.run_file", "a failed eval")
        path = tempname() * ".jl"
        case == "repl.run_file" && write(path, "1\n")
        bs_in, bs_out = Base.BufferStream(), Base.BufferStream()
        out = AnswerThenNext(bs_out, 1, () -> (write(bs_in, eval_line(2, "40 + 2")); flush(bs_in)))
        @async DR.serve(bs_in, out)
        @async (sleep(60); close(bs_out); close(bs_in))
        if case == "a failed eval"
            # Spawned beside serve, not by it, so it first waits for serve's ready envelope: serve is then reading
            # requests when this eval's done frame goes out. Without the wait, serve's start (its stderr line yields
            # when stderr is a pipe) can leave serve queued for the output lock until this eval's task has ended, and
            # the case would pass whatever the release does.
            DR.json_read(readline(bs_out))[:op] == "repl.ready" || error("setup: serve's first envelope is not ready")
            DR.spawn_eval(_ -> error("the machinery failed"), out, 1, 1, "repl.eval", Dict(:eval_id => 1))
        else
            write(bs_in, case == "repl.eval" ? eval_line(1, "1") : run_file_line(1, path))
            flush(bs_in)
        end
        envs = Any[]
        while true
            line = readline(bs_out)
            isempty(line) && (eof(bs_out) ? break : continue)
            env = DR.json_read(line)
            push!(envs, env)
            get(env, :kind, "") == "res" && get(env, :id, 0) == 2 && break
        end
        close(bs_in)
        rm(path; force = true)
        frames(n) = [e[:payload][:frame] for e in envs if get(e, :kind, "") == "evt" && get(e, :id, 0) == n]
        @test out.fired
        @test !any(f -> f[:kind] == "error", frames(2))
        @test any(f -> f[:kind] == "value" && strip(f[:text]) == "42", frames(2))
        @test any(f -> f[:kind] == "error" && startswith(f[:message], "internal repl error"), frames(1)) ==
              (case == "a failed eval")
    end

    # A child process runs `body` against `serve` with an `AnswerThenNext` output and returns its exit code; the child
    # exits 4 if nothing decides within a minute.
    function child_exit_code(body::String)
        script = """
            using ShipToolsRepl
            include($(repr(joinpath(@__DIR__, "answer_then_next.jl"))))
            bs_in, bs_out = Base.BufferStream(), Base.BufferStream()
            @async (sleep(60); exit(4))
            """ * body
        cmd = `$(Base.julia_cmd()) --startup-file=no --project=$(pkgdir(ShipToolsRepl)) -e $script`
        return run(ignorestatus(cmd)).exitcode
    end

    # The guard still holds one eval at a time: once an answered eval's task has ended, the eval accepted on its answer
    # still holds the guard, so a third request while it runs is refused (0); accepting it (5) would overlap two evals'
    # output capture, which is why this runs in a child. Eval 2 waits on `gate`, which nothing fills, so it is still
    # running when the third request is decided; `answering` is eval 1's task, caught as it writes its done frame.
    @testset "serve: an answered eval's finish leaves the next eval's mark" begin
        @test child_exit_code("""
            gate = Channel{Nothing}(1)
            answering = nothing
            out = AnswerThenNext(bs_out, 1, () -> (global answering = current_task();
                write(bs_in, eval_line(2, "take!(gate); 2")); flush(bs_in)))
            @async ShipToolsRepl.serve(bs_in, out)
            write(bs_in, eval_line(1, "1"))
            flush(bs_in)
            while true
                env = ShipToolsRepl.json_read(readline(bs_out))
                if get(env, :kind, "") == "res" && get(env, :id, 0) == 1
                    wait(answering)
                    write(bs_in, eval_line(3, "3"))
                    flush(bs_in)
                elseif get(env, :id, 0) == 3 && get(env, :kind, "") == "evt" &&
                       occursin("REPL busy", string(get(env[:payload][:frame], :message, "")))
                    exit(0)
                elseif get(env, :id, 0) == 3 && get(env, :kind, "") == "res"
                    exit(5)
                end
            end
            """) == 0
    end

    # The user-facing case: an exit() sent the moment an answer arrives ends the REPL instead of being refused (0, the
    # exit having run; 3, its refusal). In a child, since the eval exits it.
    @testset "serve: an exit() sent the moment an answer arrives ends the REPL" begin
        @test child_exit_code("""
            out = AnswerThenNext(bs_out, 1, () -> (write(bs_in, eval_line(2, "exit(0)")); flush(bs_in)))
            @async ShipToolsRepl.serve(bs_in, out)
            write(bs_in, eval_line(1, "1"))
            flush(bs_in)
            while true
                env = ShipToolsRepl.json_read(readline(bs_out))
                get(env, :kind, "") == "res" && get(env, :id, 0) == 2 && exit(3)
            end
            """) == 0
    end

    @testset "serve: repl.interrupt cancels a running eval" begin
        bs_in, bs_out, _ = drive(String[])
        # A long, yielding eval so the dispatch loop stays responsive to interrupt.
        write(bs_in, eval_line(1, "println(\"started\"); sleep(60)")); flush(bs_in)
        read_until_printed(bs_out, 1, "started")
        intreq = sprint(DR.json_write, Dict(
            :v => 1, :id => 2, :op => "repl.interrupt", :payload => Dict(),
        ))
        write(bs_in, intreq * "\n"); flush(bs_in)

        # Collect envelopes until we see the eval's done frame (id 1) AND the
        # interrupt res (id 2).
        saw_interrupt_res = false
        saw_eval_error = false
        saw_eval_done = false
        deadline = time() + 15
        while time() < deadline && !(saw_eval_done && saw_interrupt_res)
            line = readline(bs_out)
            isempty(line) && (eof(bs_out) ? break : continue)
            env = DR.json_read(line)
            if get(env, :kind, "") == "res" && env[:op] == "repl.interrupt"
                saw_interrupt_res = true
                @test env[:payload][:interrupted] == true
            elseif get(env, :kind, "") == "evt" && env[:op] == "repl.frame" && env[:id] == 1
                k = env[:payload][:frame][:kind]
                k == "error" && (saw_eval_error = true)
                k == "done" && (saw_eval_done = true)
            end
        end
        close(bs_in)
        @test saw_interrupt_res
        @test saw_eval_error        # InterruptException surfaced as an error frame
        @test saw_eval_done         # eval terminated with a done frame
    end

    # An interrupt read in the same batch as the eval it stops reaches that eval before its task first runs. The eval's
    # code never runs, and the eval is still answered: an InterruptException error frame, done and res.
    @testset "serve: an interrupt that arrives before an eval starts stops it, and the eval is answered" begin
        bs_in, bs_out, _ = drive(String[])
        write(bs_in, eval_line(1, "print(\"ran\")") * interrupt_line(2, nothing))
        flush(bs_in)
        envs = read_until_answered(bs_out, [1, 2])
        close(bs_in)
        @test res_of(envs, 2)[:interrupted] == true
        frames = frames_of(envs, 1)
        @test [f[:kind] for f in frames] == ["error", "done"]
        @test occursin("InterruptException", first(frames)[:message])
        @test haskey(res_of(envs, 1), :eval_id)
    end

    # An interrupt reaches an eval only in its user code. One that arrives as the eval writes its value (the moment its
    # value frame is written) finds the code done: it is answered interrupted=false, and the eval's answer stays whole.
    @testset "serve: an interrupt that arrives after an eval's code has run leaves its answer whole" begin
        bs_in, bs_out = Base.BufferStream(), Base.BufferStream()
        out = AnswerThenNext(bs_out, 1, () -> (write(bs_in, interrupt_line(2, nothing)); flush(bs_in)); kind = "value")
        @async DR.serve(bs_in, out)
        @async (sleep(60); close(bs_out); close(bs_in))
        write(bs_in, eval_line(1, "41 + 1"))
        flush(bs_in)
        envs = read_until_answered(bs_out, [1, 2])
        close(bs_in)
        @test out.fired
        @test res_of(envs, 2)[:interrupted] == false
        @test [f[:kind] for f in frames_of(envs, 1)] == ["value", "done"]
    end

    # An interrupt that names evals (`eval_ids`) reaches only an eval among them, as the window's Ctrl+C, which names
    # the evals its drawer shows running, must leave alone an eval accepted after the one it meant.
    @testset "serve: an interrupt naming other evals leaves the running eval alone" begin
        bs_in, bs_out, _ = drive(String[])
        write(bs_in, eval_line(1, "1")); flush(bs_in)
        read_until_answered(bs_out, [1])
        write(bs_in, eval_line(2, "println(\"started\"); wait(Condition())")); flush(bs_in)
        read_until_printed(bs_out, 2, "started")
        write(bs_in, interrupt_line(3, [1])); flush(bs_in)
        missed = read_until_answered(bs_out, [3])
        @test res_of(missed, 3)[:interrupted] == false
        @test isempty(frames_of(missed, 2))
        write(bs_in, interrupt_line(4, [1, 2])); flush(bs_in)
        envs = read_until_answered(bs_out, [4, 2])
        close(bs_in)
        # Eval 2 waits forever, so its error and done frames show the second interrupt reached it.
        frames = frames_of(envs, 2)
        @test [f[:kind] for f in frames] == ["error", "done"]
        @test occursin("InterruptException", first(frames)[:message])
    end

    # The value's display is user code too: an interrupt during a slow `show` stops it, and the eval is answered with the
    # error, not a value.
    @testset "serve: an interrupt during the value's display stops it, and the eval is answered" begin
        bs_in, bs_out, _ = drive(String[])
        code = "struct SlowShow end; " *
            "Base.showable(::MIME\"image/png\", ::SlowShow) = true; " *
            "Base.show(io::IO, ::MIME\"image/png\", ::SlowShow) = (println(\"rendering\"); wait(Condition())); " *
            "SlowShow()"
        write(bs_in, eval_line(1, code)); flush(bs_in)
        read_until_printed(bs_out, 1, "rendering")
        write(bs_in, interrupt_line(2, nothing)); flush(bs_in)
        envs = read_until_answered(bs_out, [1, 2])
        close(bs_in)
        @test res_of(envs, 2)[:interrupted] == true
        kinds = [f[:kind] for f in frames_of(envs, 1)]
        @test last(kinds, 2) == ["error", "done"]
        @test !("image" in kinds) && !("value" in kinds)
        @test occursin("InterruptException", only(filter(f -> f[:kind] == "error", frames_of(envs, 1)))[:message])
    end

    # The daemon's interrupt signal, sent for code that never yields, can land after that code ended. One that lands
    # in the shim's own waits is dropped and the wait goes on: in `serve`'s wait for the next request, in a reader's
    # drain and in the eval's wait for its readers. (`schedule` raises it in each wait as a signal would.)
    @testset "serve: an interrupt in its wait for the next request is dropped" begin
        bs_in, bs_out, srv = drive(String[])
        for _ in 1:100
            yield()
        end
        schedule(srv, InterruptException(); error = true)
        write(bs_in, eval_line(1, "40 + 2")); flush(bs_in)
        envs = read_until_answered(bs_out, [1])
        close(bs_in)
        @test [f[:text] for f in frames_of(envs, 1) if f[:kind] == "value"] == ["42"]
    end

    @testset "stream_pipe: an interrupt does not stop the drain" begin
        pipe = Pipe()
        Base.link_pipe!(pipe; reader_supports_async = true, writer_supports_async = true)
        texts = String[]
        reader = @async DR.stream_pipe(pipe, f -> push!(texts, f[:text]), "stdout")
        write(pipe.in, "a"); flush(pipe.in)
        while isempty(texts)
            sleep(0.01)
        end
        schedule(reader, InterruptException(); error = true)
        write(pipe.in, "b"); close(pipe.in)
        wait(reader)
        @test join(texts) == "ab"
    end

    @testset "stream_eval_frames: an interrupt while it drains its output leaves the answer whole" begin
        frames = Dict[]
        # The reader is slow on its first frame, so the eval, its code done, waits for it.
        slow = Ref(true)
        emit = f -> (f[:kind] == "stdout" && slow[] && (slow[] = false; sleep(1.0)); push!(frames, f))
        t = @async DR.stream_eval_frames(emit) do
            print("x")
            42
        end
        sleep(0.5)
        schedule(t, InterruptException(); error = true)
        wait(t)
        @test [f[:kind] for f in frames] == ["stdout", "value"]
    end

    @testset "revise_loaded: a stray interrupt there stops the eval before its code runs, as an interrupt, not an internal error" begin
        bs_in, bs_out, _ = drive(String[])
        Core.eval(Main, :(Revise = Module(:Revise)))
        Core.eval(Main.Revise, :(revise() = throw(InterruptException())))
        try
            write(bs_in, eval_line(1, "ran = true")); flush(bs_in)
            envs = read_until_answered(bs_out, [1])
            errors = [f[:message] for f in frames_of(envs, 1) if f[:kind] == "error"]
            @test length(errors) == 1 && occursin("InterruptException", only(errors)) && !occursin("internal", only(errors))
            @test !isdefined(Main, :ran)
        finally
            Core.eval(Main, :(Revise = nothing))
        end
        close(bs_in)
    end

    # A wire line is written in one write, so an interrupt cannot leave half of it on the wire.
    @testset "write_envelope: one write per envelope" begin
        io = CountingIO()
        DR.write_envelope(io, "res", 7, "repl.interrupt", Dict(:interrupted => false, :note => "x"))
        @test io.writes == 1
        @test endswith(String(copy(io.bytes)), "\n")
        @test DR.json_read(String(copy(io.bytes)))[:id] == 7
    end

    # An interrupt that lands in an announce is not swallowed: it stops the eval.
    @testset "announce_browserview: rethrows an interrupt" begin
        DR.CURRENT_EMIT[] = _ -> throw(InterruptException())
        empty!(DR.ANNOUNCED_BROWSER_URLS)
        try
            @test_throws InterruptException DR.announce_browserview(DR.BrowserView("http://127.0.0.1:59992/"))
        finally
            DR.CURRENT_EMIT[] = nothing
        end
    end

    @testset "announce_browserview: swallowed serves still emit; returned ones don't double" begin
        # Swallowed: user code announces mid-eval but RETURNS something else
        # (the wrapper-API case) — exactly one browser frame must stream.
        frames = Dict[]
        DR.CURRENT_EMIT[] = f -> push!(frames, f)
        empty!(DR.ANNOUNCED_BROWSER_URLS)
        bv = DR.announce_browserview(DR.BrowserView("http://127.0.0.1:59991/"))
        @test bv isa DR.BrowserView
        @test length(frames) == 1 && frames[1][:kind] == "browser"
        # Idempotent within the eval: announcing the same URL again is a no-op.
        DR.announce_browserview(DR.BrowserView("http://127.0.0.1:59991/"))
        @test length(frames) == 1
        # Returned AND announced: value_frames_for must skip (no second tab).
        @test isempty(DR.value_frames_for(bv))
        # Un-announced BrowserView (plain browserview(url)) still emits via
        # the value path.
        other = DR.BrowserView("http://127.0.0.1:59992/")
        vf = DR.value_frames_for(other)
        @test length(vf) == 1 && vf[1][:kind] == "browser"
        # Policy override (codex review): dedupe is keyed on (url, open), so a
        # no-open serve announce followed by RETURNING an open=true view of
        # the same URL still emits the deliberate open — one allowlist frame,
        # one open frame, never a swallowed policy.
        empty!(DR.ANNOUNCED_BROWSER_URLS)
        empty!(frames)
        silent = DR.announce_browserview(DR.browserview("http://127.0.0.1:59993/"; open = false))
        @test length(frames) == 1 && frames[1][:open] === false
        opened = DR.value_frames_for(DR.browserview("http://127.0.0.1:59993/"))
        @test length(opened) == 1 && opened[1][:open] === true
        # Same policy still dedupes to nothing.
        @test isempty(DR.value_frames_for(silent))
        # Outside a streamed eval the announce is a harmless no-op.
        DR.CURRENT_EMIT[] = nothing
        @test DR.announce_browserview(other) === other
        empty!(DR.ANNOUNCED_BROWSER_URLS)
    end

    @testset "browser frame: opened on one named frontend (decision 0031)" begin
        url = "http://127.0.0.1:1/0123456789abcdef0123456789abcdef"
        f = DR.value_frames_for(DR.browserview(url; open = "laptop"))
        @test length(f) == 1
        @test f[1][:open] === false
        @test f[1][:fe] == "fe@laptop"
        @test DR.value_frames_for(DR.browserview(url; open = "fe@laptop")) == f
        @test !haskey(DR.value_frames_for(DR.browserview(url))[1], :fe)
        @test !haskey(DR.value_frames_for(DR.browserview(url; open = false))[1], :fe)
        @test DR.browser_announce_key(DR.browserview(url; open = "a")) !=
              DR.browser_announce_key(DR.browserview(url; open = "b"))
        @test_throws ArgumentError DR.browserview(url; open = "")
    end

    @testset "serve: ready sentinel is the first stdout envelope (ADR 0009 update)" begin
        out = IOBuffer()
        DR.serve(IOBuffer(""), out)   # empty input: dispatch loop exits immediately
        lines = split(String(take!(out)), '\n'; keepempty = false)
        @test !isempty(lines)
        first_env = DR.json_read(lines[1])
        @test first_env[:kind] == "evt"
        @test first_env[:op] == "repl.ready"
        @test first_env[:payload][:protocol] == 1
        @test first_env[:payload][:julia] == string(VERSION)
        # Nothing else is emitted for empty input — the sentinel is serve's
        # ONLY unsolicited envelope, so old supervisors (first-line trigger)
        # see exactly one boot line and new ones see a designed signal.
        @test length(lines) == 1
    end

    @testset "WGLDisplay: pushed onto the display stack at boot, falls through for non-figures" begin
        # WGLMakie is not a dependency of this test environment (it's a
        # weakdep, loaded only by a consumer that pulls it in), so this only
        # exercises the base package's half: the push at boot, and that
        # `display` on anything else falls through with no method defined —
        # ShipToolsReplWGLMakieExt (loads only once WGLMakie does) is the
        # ONLY place a Makie-figure method is added.
        out = IOBuffer()
        DR.serve(IOBuffer(""), out)   # boot only, same idiom as the sentinel test above
        @test any(d isa DR.WGLDisplay for d in Base.Multimedia.displays)
        @test_throws MethodError display(DR.WGLDisplay(), 42)
        # Claims text/html (keeps Bonito's own display off the top of the
        # stack — see the `Base.displayable` comment) and nothing else.
        @test displayable(DR.WGLDisplay(), MIME("text/html"))
        @test !displayable(DR.WGLDisplay(), MIME("text/plain"))
    end

    @testset "wglshow serves its page only on the Bonito line it was built against (ADR 0049, User isolation)" begin
        for v in (v"5.1.0", v"5.1.1", v"5.2.0")
            @test DR.wgl_bonito_supported(v)
        end
        for v in (v"4.2.0", v"5.0.0", v"6.0.0")
            @test !DR.wgl_bonito_supported(v)
        end
    end

    @testset "ShipToolsRepl is stacked under the user's environment; a registered dependency can be shadowed by the user's manifest (Parsers 3 killed JSON3, 2026-09-18)" begin
        project = Pkg.TOML.parsefile(joinpath(pkgdir(ShipToolsRepl), "Project.toml"))
        deps = get(project, "deps", Dict{String,Any}())
        @test !isempty(deps)   # sanity: the guard isn't vacuously true
        stdlib_uuids = Set(keys(Pkg.Types.stdlibs()))
        for (name, uuid_str) in deps
            @test Base.UUID(uuid_str) in stdlib_uuids
        end
    end

    @testset "json codec: round-trip and RFC 8259 details" begin
        @testset "nested Dict/Vector round-trip" begin
            x = Dict(:a => 1, :b => Any[1, 2.5, "three", true, false, nothing],
                      :c => Dict(:d => "nested"))
            y = DR.json_read(sprint(DR.json_write, x))
            @test y[:a] == 1
            @test y[:b] == Any[1, 2.5, "three", true, false, nothing]
            @test y[:c][:d] == "nested"
        end

        @testset "string escapes read back exactly" begin
            s = "quote\"backslash\\slash/bell\bform\fnewline\nreturn\rtab\t"
            @test DR.json_read(sprint(DR.json_write, s)) == s
            # A control character with no short escape still round-trips via \u00XX.
            @test DR.json_read(sprint(DR.json_write, "\x01\x1f")) == "\x01\x1f"
        end

        @testset "surrogate pair decodes to the real character" begin
            @test DR.json_read("\"\\ud83d\\ude00\"") == "😀"
            # Writing it back out doesn't need to re-escape it — native UTF-8
            # bytes are legal JSON text — but it still round-trips.
            @test DR.json_read(sprint(DR.json_write, "😀")) == "😀"
            @test_throws ArgumentError DR.json_read("\"\\ud83d\"")   # unpaired high
            @test_throws ArgumentError DR.json_read("\"\\ude00\"")  # unpaired low
        end

        @testset "big integers and floats" begin
            @test DR.json_read("9223372036854775807") == typemax(Int64)
            @test DR.json_read("99999999999999999999999999") isa Float64  # overflow -> Float64
            @test DR.json_read("3.5") === 3.5
            @test DR.json_read("1e3") === 1.0e3
            @test DR.json_read("-0.5") === -0.5
        end

        @testset "non-finite floats write as null (serde_json has no NaN/Inf token)" begin
            @test sprint(DR.json_write, NaN) == "null"
            @test sprint(DR.json_write, Inf) == "null"
            @test sprint(DR.json_write, -Inf) == "null"
            @test DR.json_read(sprint(DR.json_write, NaN)) === nothing
        end

        @testset "Symbol keys and NamedTuple objects" begin
            @test sprint(DR.json_write, Dict(:x => 1)) == "{\"x\":1}"
            @test DR.json_read(sprint(DR.json_write, (a = 1, b = "two"))) ==
                  Dict{Symbol,Any}(:a => 1, :b => "two")
        end

        @testset "a real request line parses, a real envelope round-trips" begin
            # Same envelope shape as the fixture in rust/backend/src/sidecars/repl/'s
            # own tests: {"v":1,"id":1,"kind":"res","op":"repl.eval","payload":{"answered":true}}
            line = "{\"v\":1,\"id\":1,\"kind\":\"res\",\"op\":\"repl.eval\",\"payload\":{\"answered\":true}}"
            req = DR.json_read(line)
            @test req[:id] == 1
            @test req[:op] == "repl.eval"
            @test req[:payload][:answered] == true

            env = Dict(:v => 1, :id => UInt64(7), :kind => "res", :op => "repl.eval",
                       :payload => Dict(:eval_id => 99, :mode => "julia", :elapsed_ms => 12))
            out = sprint(DR.json_write, env)
            @test DR.json_read(out) == Dict{Symbol,Any}(
                :v => 1, :id => 7, :kind => "res", :op => "repl.eval",
                :payload => Dict{Symbol,Any}(:eval_id => 99, :mode => "julia", :elapsed_ms => 12),
            )
        end
    end

    include("shim_child.jl")
    include("stray_interrupt.jl")
    # The signal testsets race signals against a forced stop on the clock of the machine they run on, so a loaded hosted
    # runner fails them by placement. They run at the release gate (release-gate.yml) and in the local gate (rc-gate.sh),
    # which set SOT_REPL_SIGNAL_TESTS=1, and not in the per-landing CI.yml job.
    if get(ENV, "SOT_REPL_SIGNAL_TESTS", "") == "1"
        include("interrupt_child.jl")
    else
        @info "interrupt_child.jl skipped: SOT_REPL_SIGNAL_TESTS is not 1"
    end
end
