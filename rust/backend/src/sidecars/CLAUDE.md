# rust/backend/src/sidecars: sidecars (contract)

The helper processes the daemon relies on and speaks to over their own stdio: per row a Julia kernel (`Kernel`,
kernel.rs; previews and project scans, never user code) and a Julia REPL (`Repl`, repl/; user code); per daemon one
Pluto (`Pluto`, pluto.rs) and one MathJax node child (`MathJax`, mathjax.rs); per monitored host a sampler
(`MonitorHub`, monitor.rs); and what every child carries (the crate `sot-sidecar-child`, `rust/sidecar-child/`: its temporary
folder, its stderr tail, the julia choice and, on Linux, its own X display); and, for the REPL, the crate
`sot-repl-host` (`rust/repl-host/`, its page beside it: the REPL child's one recipe and the wire of the REPL host's lane). Each child is owned by one daemon task from its spawn to its reap, and callers submit and wait at
a stated bound; they never spawn, kill or retry. `ops.rs` holds the handlers of `kernel.request`, `math.render`,
`pluto.open` and `monitor.*`; the server's op table calls them (`server/dispatch.rs`), as it calls the REPL's.
Two passes wrote and proved this page: pass 8a the kernel, Pluto, MathJax, the monitor, the julia choice, `child/` and
the ops (guarantees 1 to 19); pass 8b the REPL (guarantees R1 to R7, the section "The REPL") and the channel that
announces a browser page's port to pages. Part of the sidecars' subsystem, beside this
folder: `julia/kernel`, `julia/plugins`, `julia/pluto`, `julia/repl`, `julia/mods/AgentsView`, `core/` and
`rust/backend/sidecars/mathjax`.

## Guarantees
Each states what the rest may rely on, the mechanism it rests on and the limit it has. The Tests section holds the test
of each.

1. **One answer for which julia runs, with no bare `julia` from an absolute-path source.** `julia::resolve_bin` takes an
   absolute `SOT_JULIA_BIN`, then juliaup's default channel (the binary in the version's `.app` bundle when one holds
   it, else `bin/julia`; the bundle is looked for on every OS though only macOS installs make one), then a verified PATH
   candidate. Its error is a `JuliaError`: `NotFound` (nothing named, installed or on PATH) or `Refused` (a relative or
   alias override, every PATH candidate refused). The kernel, the REPL, Pluto, quarto (`run_quarto`) and the update
   prepare (`prepare_julia`) all run its answer, the kernel at every generation, Pluto at every start and the REPL at
   every spawn. Limits: a missing explicit absolute path still fails at spawn, not at the choice; a juliaup default
   whose binary is gone falls through to a usable PATH candidate (`rust/sidecar-child/src/julia.rs:84`), it is not refused outright; an empty
   or relative PATH entry can yield a relative answer, because only the tests' entries are absolute (docs/defects.md: JULIA-RELATIVE-PATH); on Windows
   the selected file is inspected through ordinary filesystem links (`IO_REPARSE_TAG_APPEXECLINK` and inspection errors
   are refused; a folder called `WindowsApps` is not evidence of an alias). MathJax does not use it: it runs
   `SOT_NODE_BIN` or the name `node`, a PATH search at spawn (`MathJax::new`).
2. **The kernel is not given the user's startup files or default environment, and its root is data.** It starts as
   `julia --startup-file=no --project=<julia/kernel>` with `JULIA_LOAD_PATH` holding `@` and `@stdlib`, joined with
   the platform's separator (`;` on Windows, `:` elsewhere) by `julia::load_path`, the REPL's builder too. No startup
   file's prints land on its wire and the user's default environment (`@v#.#`) and any inherited `JULIA_LOAD_PATH` are not in its
   load path; the workspace root reaches it as the environment variable `SOT_KERNEL_PROJECT_ROOT`, never as text of the
   Julia source it runs. A kernel whose project folder is missing is dead without a spawn. Limits: the child still
   inherits the rest of the daemon's environment, so the depots and other `JULIA_*` variables are the daemon's; a root
   that is not UTF-8 is refused; the kernel loads the plugins its own project names, and what they do is the plugins'
   (guarantee 19). The Pluto server also starts with `--startup-file=no` so it sees the depot used to prepare its project.
3. **A kernel caller waits at most `KERNEL_REQUEST_TIMEOUT` (10 s), its send included, and never spawns or kills.**
   `Kernel::request` bounds the whole call. A running kernel that does not answer is `KernelUnavailable::NoAnswer` ("the
   running kernel did not answer <op> within 10s"), a starting one `Starting` ("kernel still starting"), a dead one
   `Dead` (the reason it ended or did not start). `kernel.request` answers each as `code: kernel_unavailable` and any
   other failure as `kernel_request_failed` (`kernel_error_payload`); an unknown row is `unknown_workspace` (rows').
   Limits: a request the kernel's queue does not accept within the bound fails at the bound and was not sent; a request
   still queued when its generation dies gets the generic channel error, so `kernel_request_failed`, not
   `kernel_unavailable` (docs/defects.md: KERNEL-QUEUED-DEAD); a caller's timeout does not cancel the kernel's work.
4. **A kernel that is dead or wedged is replaced, on a backoff that a kernel that does not serve cannot reset.**
   `supervisor_loop` respawns after 250 ms, doubling to 30 s (platform's `Redial`), and starts the doubling over only
   after a generation that served `STABLE` (60 s) after its hello: a kernel that never answers, or answers and then
   dies, keeps the doubling however long its precompile ran. A kernel that answers nothing for `KernelBounds::answer`
   (300 s, counted from the later of the oldest request's write and the kernel's last answer) or not its hello for
   `start` (1800 s) is ended with that reason. Limits: a kernel that answers slowly but steadily is kept; the
   generation does not observe the leader's exit, only its pipes and its deadlines, so a dead kernel whose descendant
   holds its stdout, with no request pending, is not replaced until a request arrives or its owner lets go (docs/defects.md: KERNEL-IDLE-EXIT); a
   protocol-version mismatch in the hello is logged, not refused.
5. **A Pluto start belongs to Pluto's supervisor, not to the open that began it, and the waits on it are bounded.**
   The supervisor waits up to `PLUTO_READY_BOUND` (1800 s, the kernel's start bound; both cover a cold precompile)
   for the server's `READY` line, then ends the child and the start fails naming the bound. An open waits on the start
   for at most `PLUTO_START_WAIT` (120 s); past it the open answers `pluto_starting` (not a failure: the window shows
   it without a failure prefix) with the start's age and the child's last stderr lines, and the next open joins the
   same start. A start that fails answers its reason with the same lines. Once the server is ready an open answers
   within `PLUTO_OPEN_BOUND` (30 s, from its submission) or fails naming it, and the server that did not answer is
   ended, since its replies are matched oldest-first; the next open starts a new server (`ensure_supervisor`, which
   also replaces a server that died). Limits: the supervisor's own deadline covers the wait for `READY`, not the
   building of the start before it, and its cleanup awaits an unbounded reap; the open's deadline lives in the caller's
   future, so a caller that is cancelled after its request was accepted leaves the request and the supervisor running
   (docs/defects.md: PLUTO-START-EXIT); before `READY` the supervisor does not observe the leader's exit, so a dead leader whose descendant holds
   stdout reads as starting until the readiness bound (docs/defects.md: PLUTO-START-EXIT); a notebook the server opened by itself, from Pluto's
   home page, is not known to the daemon (guarantee 6).
6. **The daemon knows one fact about Pluto's notebooks: whether its server's supervisor is running.**
   `Pluto::server_up` is true from the server's start (a starting server counts) until the supervisor's channel closes
   or the start fails, and `workspace.list` carries it as `pluto_server_up`, so the update's question covers every
   notebook open in it. Limits: it reports the supervisor's state, not a probe of the server, so before `READY` it can
   read up for a leader that has exited (guarantee 5); Pluto's home page opens and closes notebooks the daemon never
   sees, and the daemon does not know which are open.
7. **Pluto's proxy port is a grant held by one supervisor generation, published only after a loopback `READY`.** The
   grant (`Grant::publish`, read as `bound_pluto_port`) names the port parsed from a loopback `READY` URL
   (`sot_protocol::page_url::loopback_port_from_url`); a `READY` that names another address grants nothing. It is
   released on every supervisor exit or cancellation, before cleanup awaits, and an old generation's release cannot
   erase its replacement's (the generation number). The pages' proxy reads it through `bound_pluto_port`; sidecars call
   nothing in pages for it. Limits: `READY` is the child's own word, so the grant is that of a port the child named, not proof that the listener there is the child's; the grant is a process-wide cell, one Pluto per daemon.
8. **A Pluto submission that is cancelled by the Signal or by the child's death neither hangs nor resends.** Pluto
   polls child exit and its `Signal` during each stdin write and flush; either retires the supervisor, releases its
   grant and closes current, pending and queued replies before checked cleanup; a request pushed after the close is
   answered; a partial `OPEN` line is never resent. Limit: the answer is an error naming the end, not the open's
   result; the cancelling of a submitting caller is not among these (guarantee 5).
9. **A MathJax render waits at most `START_BOUND` (60 s) for the node child's ready line, then `RENDER_BOUND`
   (10 s) for its answer, while its caller waits.** The ready line is `{"ready":true}`, which node writes once its
   modules are loaded, so a cold start is not counted against a render, and renders that arrive during a start share
   it. Past either bound the render is a `mathjax_render_failed` error naming it and its child is ended, even
   mid-write, so the next render starts a fresh one; a child that dies is replaced by the next render
   (`ensure_supervisor`). Limits: the deadlines are the render future's, so a caller cancelled after its request was
   accepted leaves no deadline on the supervisor, and a blocked write to the child is not cancelled by the `Signal` (the
   outer select does not watch it; docs/defects.md: DEADLINES-IN-CALLER); a child's death is seen by its stdout's end, so a descendant holding stdout
   defeats the replacement; every render waiting on a child that ends or is ended fails with it (`mathjax sidecar
   terminated`), and one child serves all renders, so a render behind a slow one spends its own bound waiting.
10. **Decoding a child's output never fails: no invalid byte ends a reader or stops a stderr drain.** Every sidecar
    child's stdout and stderr are read through the wire's `ChildLines`, which decodes each line lossily (an invalid
    sequence becomes U+FFFD); none re-encodes. Limits: a line the kernel or Pluto sends that does not parse is logged
    without its bytes; MathJax ends its generation on a first line that is not exactly its ready line, a lossily
    decoded one included; lines and stderr lines have no byte cap (`child_lines.rs:13`); a lossy line that carried a
    binary payload is no longer that payload, and no child here sends one on a text line.
11. **A child that ends other than by the daemon's shutdown leaves its last 30 stderr lines in the log at warn, one
    event, when it wrote any.** `StderrTail` is held by the owner of a kernel, Pluto, MathJax or REPL child; every
    stderr line is also logged at debug under `<child>.stderr`. A Pluto start that fails or is still going answers with
    the child's last lines (`child::last_lines`, `Start::still_starting`: the start's age and the last five lines), as
    do the REPL's execute timeouts and the display's failed start. The kernel's and MathJax's startup errors carry no
    tail in their answer (`kernel.rs:419`, `mathjax.rs:138`); theirs is in the log. Limits: a child that wrote nothing
    logs no tail (`stderr_tail_tests.rs`: `a_child_s_last_lines_are_logged_at_warn` asserts it); a restart by a
    child's owner (the REPL's) and a kernel's owner's drop are not deaths and log nothing.
12. **Every sidecar child starts through `Signal::spawn` under a caller-supplied `&'static Signal`, whose fire ends
    it where its supervisor polls it.** The kernel, Pluto, MathJax and monitor supervisors take the `Signal` for both
    spawn and shutdown observation; the REPL and MathJax select the daemon's process `Signal` only where their
    production handles are built (`server/mod.rs`, `Workspace::repl`), Pluto in `ensure_supervisor`; the REPL's child is
    its host's, under the host's own `Signal`, and the REPL's fired `Signal` starts no other: it detaches the host,
    which rows' birth puts outside the daemon's kill domain, and ends nothing (R3). After the
    fire no supervisor respawns and the monitor's backoff ends; the kernel's and Pluto's blocked stdin writes do not outlive it.
    Dropping a handle during a start ends the child. Limits: MathJax's blocked write and the monitor's initial script
    write are not polled for the `Signal` (`mathjax.rs:284`, `monitor.rs:731`; docs/defects.md: DEADLINES-IN-CALLER and MONITOR-SCRIPT-DELIVERY); the Pluto handle reads the
    process `Signal` in `ensure_supervisor`, so a test of its shutdown fires the process-wide one and runs in its own
    process (`isolated`).
13. **A sampler that gives no sample is ended and replaced, once it is running.** One sampler per monitored host: a
    local one on Linux only (`without_local_sampler`) and one ssh per declared remote host, built from `SSH_OPTS`, so it
    turns ssh sharing off as the bridges do (`sampler_command`). A sampler that gives no sample for `SAMPLER_SILENT`
    (20 s), silent or printing only lines that do not parse, is ended, shown stale, and started again after
    `RESPAWN_BACKOFF` (5 s); the reason it logs carries the last line it wrote to stderr, which is read to its end (end of file) once its
    stdout ends, however late the words come. A sampler that ends before it takes the script, as an ssh that is refused at once does, is no
    other case: the write that fails is not its reason, its output's end and its words are, and one that closes its stdin and
    stays is silent and ended at `SAMPLER_SILENT`. Only a stderr that never ends is bounded: after `STDERR_END_GUARD` (5 s, equal to
    `RESPAWN_BACKOFF`, which is counted from the stdout's end, so the guard adds no wait) the read stops, the reason says
    its stderr did not end, and the dropped tree is ended. What can hold stderr open: the script's `nvidia-smi` (its EXIT
    trap kills it; after a signal that skips the trap it ends at its next write to the closed pipe, within an
    interval), ssh (until the connection is down) and a hung sampler; the guard bounds each. A sampler that ends
    normally has its stderr closed at its exit and waits for nothing. A repeated reason is
    logged once (`should_log`). A process name reaches the daemon as `/proc` gives it: the awk joins a stat line a `\n`
    in the name split, and the daemon makes control characters spaces before parsing. A sampler reads every GPU from
    one `nvidia-smi` it starts for its life (`-l`, one line per GPU each interval), after one query that lists the
    GPUs' indices (a driver's error text lists none, and the samples carry no GPU), never one a sample: a new one each
    sample starts and stops the GPU where nothing holds it open. The stream paces the loop, which takes the newest
    whole sample when it falls behind, and the CPU, memory and process readings follow each sample. A stream that
    gives no line for 10 s, ends, or writes a line whose index is not the counted GPU's (one added or lost) ends the
    sampler with its reason on stderr, and the sampler's end ends the stream's `nvidia-smi`; the sampler is then
    replaced as above and counts again. A host with no GPU sleeps the interval. Only the hub runs the declared
    `[monitor]` roster, read once at start (`load_hosts`, `sampling_roster`). `monitor.history` answers the retained
    samples by tier (`query`). Limits: the script's delivery to the child (`monitor.rs:731`) has no deadline and is not
    polled for the `Signal`, and the silence clock starts after it, so a stalled ssh start that fills the stdin pipe is
    never replaced (docs/defects.md: MONITOR-SCRIPT-DELIVERY); ending a sampler ends the local ssh process, not proof that the remote sampler ended; the
    roster is read once, so a change needs a restart; macOS and Windows daemons sample nothing of their own; while a
    sampler runs its `nvidia-smi` holds every GPU open, as persistence mode does, so a GPU reset or a driver unload
    on that host is expected to find the GPU in use (from how the driver's clients behave; not tried); a stream that
    fails at every start (a count that works and a stream that does not) is replaced every few seconds and the host's
    other readings show only between; the first sample waits for two starts of the GPU where nothing holds it open;
    each account's daemon on a hub runs its own samplers, so a host two accounts monitor is sampled twice. The sampler
    script avoids here-documents because bash before 5.3 leaks the pipe behind one (`monitor.rs:36`); no test proves it
    (the source scan that did is deleted).
14. **Each Julia child, and each command the updater runs, has a folder of its own, which its owner asks to be
    removed after asking the child's tree to end.** `ChildTmp` makes it in this process's held folder (platform's `HeldDir`), names
    it in the child's environment (`TMPDIR`; `TMP` and `TEMP` on Windows), and its owner's `retire` asks the child's
    tree to end, reaps the direct child, ends its display, then schedules the folder's removal on a thread nothing
    waits for and logs a failure. The held folder is made with the first child folder and removed with the last. A
    daemon's controlled end runs no owner's `retire`, so its terminal removes it (`remove_own`, bounded), and a start
    removes the held folder of every process whose lock is free (a crash, a SIGKILL), never a running one's, whatever
    computer or pid namespace it runs in (`sweep_gone`); a folder kept after a failed kill is in that held folder, so
    the later sweep reaches it once its process has ended. Limits: termination is requested, and the direct child's
    reap is checked where `retire` is awaited; the death of its descendants is not proven (`Contained::kill` has no
    wall-clock ceiling and does not establish it), so a descendant can still write into, or on Windows hold, a folder
    being removed; the updater's cancelled call drops its folder without awaiting the reap (`update.rs:63`); a
    controlled end runs `remove_own` even after a failed or unanswered fire; a folder from before held folders
    (`sot-julia-*`) stays until the OS clears it; a temporary folder two computers share is inside the rule only on a
    file system whose locks every client sees; a descendant that leaves the child's process group on Unix runs on
    without its folder, unless on Linux it holds the child's display (guarantee 15); a program that does not take its
    temporary folder from the environment (macOS's `mktemp` given no template) makes its files outside it.
15. **On Linux each REPL and Pluto child whose display started has an X display of its own that only it opens, and
    ending it signals every process that holds it.** `ChildTmp::for_user_code` starts an Xvfb (`Display::start`) on the lowest free display
    number, with a cookie in the child's folder that is the only way in (`-auth`, no TCP, no unix socket), which
    Pluto's notebook workers inherit. The display ends after the child's reap (`ChildTmp::retire`: a restart, a
    `--fresh`, the child's death, its row's end), at the `Signal`'s fire and with its owner's drop. Every end of a
    display sends SIGKILL to every process of the daemon's account whose environment holds its cookie (`XAUTHORITY`),
    in the child's group or out of it (`holders::end`, through a pidfd, so the signal reaches the process read, never
    a later holder of its pid). A display that ends under a live child ends the child and its group
    (`ChildTmp::display_ended`), because any account can bind an ended display's name: the REPL's evals in flight get
    the reason, and its next eval starts a new REPL with a new display and says first why the old one ended
    (`SOT_PREVIOUS_END`); Pluto's opens in flight get the reason and its next open starts a new server. A start that
    fails says why (the daemon's log, `SOT_NO_DISPLAY`, the REPL's first eval) and the child starts without one, with
    the display variables it inherited left in place (`a_missing_display_names_its_reason_to_the_child`). The kernel
    gets none. Limits: a signal sent is not a death confirmed, and a holder whose environment is unreadable, whose
    pidfd cannot be opened or whose signal fails is logged at most and can outlive the display; a holder is found by its
    start-time environment, so a process that clears or rewrites its `XAUTHORITY` is not found; the walks of the process
    table are bounded in number (`WALKS`, 16), not in time, so a holder that forks faster than they find it can outlive
    them; a process of another account is never signalled; macOS and Windows start no display (GLMakie draws through
    the system's windowing). Not built: a cgroup per child (ADR 0050's containment, docs/defects.md item DISPLAY-HOLDERS-W2-W3).
16. **The page servers the Julia children run answer nothing without a secret from the OS's generator.** They listen on
    127.0.0.1. Pluto serves every path under its session secret (`base_url`), so nothing, not even its own files or
    `/ping`, answers without it; each notebook worker checks the Distributed cluster cookie it read from its stdin
    before it reads a message (`julia/pluto/session_options.jl`); a REPL's `wglshow` page sits behind its secret path
    and its websocket behind its session id (`julia/repl/src/wgl.jl`). Limit: a process of the same account that
    reads the child's environment can read a secret; the guarantee is against another account and against a page that
    guesses.
17. **A notebook is opened only inside a row's root, with Pluto's header on its first line, and with a path the
    server's protocol can carry.** `pluto.open` refuses a notebook in a place of a project (`place_read_only`, files' contract), then canonicalizes the path once and confines it to any registered row's root
    (`canonicalize_within_any_workspace`; else `outside_workspace`); it reads the first 96 bytes and requires
    `### A Pluto.jl notebook ###` somewhere on the first line (else `not_pluto_flavored`); `Pluto::open_notebook`
    refuses a path holding a control character with a `PathRefused` before anything starts or is submitted, since the
    protocol is one command per line; the server takes the path after `OPEN ` with only the line end removed. Limits:
    the header check is a substring of the first line, not an exact line; the validation opens the path without a
    regular-file check or a deadline, so a FIFO inside a row's root parks the op (docs/defects.md: PLUTO-OPEN-VALIDATION); the canonical pathname, not a
    file identity, is what Pluto opens later, so a replacement in between is not detected; a file with Pluto's first
    line is opened whatever else it holds (it is user code in the user's own row).
18. **`math.render` is a stateless transform.** It answers the SVG as a blob (`image/svg+xml`) with its `ex` height and
    the session's current revision, and bumps none; a failure is one `mathjax_render_failed` frame with no blob, never
    a closed connection. A mistake in the LaTeX is such a failure, with MathJax's words for it: the helper
    (`render.mjs`) throws MathJax's error (`formatError`) where MathJax would answer a picture of the source on a
    background that only a browser's style sheet colors. Each formula is a document of its own, so one with a `\label`
    renders each time it is asked for (`a_formula_with_a_mistake_is_a_failed_render_that_says_what_is_wrong`). An
    unknown command is no mistake to MathJax, which sets its name in red. Limit: the success path needs the helper's npm modules (`npm ci` in
    `rust/backend/sidecars/mathjax`) and node, and its test fails without them; the other MathJax unit tests use `sh`
    as node.

19. **The kernel loads only the plugins its own project names, gives a file to the first that matches, and bounds the
    external tools they run.** The kernel's project names the built-in `FileType` plugins as dependencies and
    `ShipToolsKernel.jl` imports them eagerly; the one heavy plugin loads lazily, attempted at most once per kernel (the
    `LAZY_PLUGIN_FOR_EXT` table in `preview.jl`); a file goes to the first `FileType` that matches; a preview answers a
    payload or an error, never an exception to the wire; an external tool a plugin runs has a wall-clock bound.
    The PDF and video plugins run the computer's own `pdftoppm` and `pdfinfo`, or `ffmpeg`, when the kernel's search
    path has all of the tool's programs, and otherwise Julia's copy (`Poppler_jll`, `FFMPEG_jll`), decided at each
    preview by `ConceptExplorerCore.find_tools` and never remembered past a fetch's end or a miss. Nothing is
    downloaded at install or at the kernel's instantiate: neither JLL is a dependency of the kernel or the plugins. The
    first preview that finds no tool starts one fetch and answers at once with the plugin's note (what is downloaded,
    how large, once for this computer, select the file again when it ends); a preview during it says it is still
    running and starts none, including one in the child's start-up (the parent stamps the start before it spawns). The
    fetch never runs inside a request. It is a child `julia` (`core/src/fetch_tool.jl`, its own environment under
    `ship-of-tools/<jll>/` in the user's own depot, loaded with its folder and the standard library only) that holds a
    pidfile lock for its life, so one fetch runs per tool per user per computer across every row's kernel, and a child
    that died holds nothing (its lock is reclaimed once 2 s old; the reclaim logs nothing; the child tries the lock for about half a second before it gives up). It records the programs'
    files and the JLL's library path in `copy.txt`, and the kernel runs each program as its own process with that path
    ahead of its own: no JLL is loaded into the kernel, so no kernel dependency changes version because a copy was
    fetched. A copy whose program file or library folder is gone is fetched again, and the child checks the copy it wrote with the same function (a copy the preview would refuse is the fetch's failure, never a refetch at every preview). A start that never reached the lock (its stamp older than 15 s with no lock held) is a failure with the words "the download did not start". A fetch ends within 600 s; a failure
    leaves one line of fixed words (the download or install failed, the copy would not load, no copy is built for this
    platform, it did not finish within the bound) that every preview shows until 10 minutes have passed, then the next
    preview tries again; Pkg's messages stay in `fetch.log` beside it (appended to, and started afresh by the next fetch once it passes 64 KiB). An age counts only when it is not negative, so a clock stepped back never reads as running or failed for good. The copy exists for the platforms the release
    ships (Linux x86_64, Windows x86_64, macOS aarch64). The bounds fit inside guarantee 3's wait: a request's tools
    share `ConceptExplorerCore.TOOL_WAIT` (8 s; a PDF page's `pdfinfo` and `pdftoppm` together, the poster's `ffmpeg`
    alone), and a request that runs past answers with the plugin's own note (the kernel serves one request at a time,
    so one queued behind it can still wait past the daemon's 10 s). A failed tool is a `ToolFailure` (`read_within`),
    and `ConceptExplorerCore.error_words` is the one way an exception becomes text: the kernel's replies and stderr
    lines and the plugins' notes show a `ToolFailure`'s words (the program's name and what happened: could not start,
    did not finish within the bound, exit code or signal), a fixed sentence for a failed process or an I/O error, and
    the type name of anything else, so none holds a command, an environment (a fetched copy's command carries the
    kernel's whole one) or text taken from one. The PDF plugin keeps rendered pages in memory up to `PAGE_CACHE_LIMIT`
    (64 MiB), evicting the least recently used page first; its keys include the absolute path, mtime, page and render
    size. It reads `pdfinfo` once per path and mtime and never prefetches.
    The PDF plugin answers a page's words, and draws nothing, when the request's `params` hold `words` as `true`
    (the daemon's `preview.get` forwards it when its request says `words`, files' contract, preview; the window sends
    none yet, so every page request runs what it ran): mime `application/vnd.sot.page-words+json`, one JSON document
    `{"page":P,"cut":false,"lines":[[[x0,y0,x1,y1,"text"],...],...]}`. A line is one line of `pdftotext -bbox-layout`,
    in the reading order that tool guesses; a box is the word's rectangle as fractions of the page as `pdftoppm`
    draws it (the media box; the sides swapped for a page turned a quarter, which `pdfinfo -f P -l P` tells), each
    times 65535 and rounded, clamped to the page and put in order; a word's text has the tool's five entities decoded
    and every control character, U+2028 and U+2029 dropped (a byte that is no character is dropped from the tool's
    output before anything is matched), and a word left empty, a word of more than `MAX_WORD_BYTES` (1,024) bytes of
    text and a line left empty are left out, so no word breaks a line or carries an escape. The document is at most
    `MAX_WORDS_BYTES` (512 KiB) and `MAX_WORDS` (16,384) words, cut before the word that would pass either with `cut`
    true. 1,024 bytes a word and 16,384 words a page are wire's decoder's bounds (guarantee 17), which refuses a document
    past them whole, so the plugin keeps to them and its test states the same two numbers as literals; the 512 KiB of
    document is the plugin's own budget, which the decoder does not check. A page with no text is a document with no lines. The text tool is the file beside the
    `pdftoppm` in use with `pdftotext` in its name, run with that program's environment (the copy's library path);
    the tool set stays the two programs, so a copy fetched before this is still a copy. `pdfinfo` and `pdftotext`
    share the request's `TOOL_WAIT`, and each failure (no text tool there, a tool that did not start, ran out of
    time or exited badly, an answer with no page size, a page past the end) is a note of fixed words. Measured on
    Linux with poppler 22.02, 26.01 and Julia's 25.10 copy (10 to 70 ms a page); on macOS and Windows the copy's
    wrappers declare the program and nothing has run it there; the hosted `preview-tools` job's `real_fetch.jl` asks
    the fetched copy for a page's words, on all three systems, at its next run.
    Limits: the words are the tool's (word boxes, no character boxes; its line breaks and its reading order, which
    it gets wrong on some two-column pages; right-to-left and vertical text unmeasured); nothing is kept between
    requests, so each one runs both tools; the tool's whole output is held before it is cut (the plugin holds as much
    XHTML as `pdftotext` writes within the request's bound, which a page of thousands of words makes large). A lazy load that failed is not retried until the kernel restarts; nothing discovers a user's packages as
    plugins (see the root CLAUDE.md); a plugin's own code is the plugin's; `error_words` does not cover an
    `ErrorException` whose message someone built from a command. The fetch's 600 s bound and its lock's refresh are the
    child's own timers on its own event loop, so they are cooperative: a child that never yields is not ended by its
    parent, and a live holder silent for 10 s counts as dead, so a second child can then start in the same folder. The
    child belongs to the kernel's tree and ends with it, a fetch cut short that way is begun again by the next preview,
    and where a platform leaves a child running its kernel's successor says "still running". The real fetch is proved
    only by the hosted `preview-tools` job, on all three systems, not by `Pkg.test`.

## The REPL
The REPL is guarantees R1 to R7 (pass 8b settled them against the code; the Tests table holds each one's test). What it
shares with the other children is guarantees 10, 11, 12, 14, 15 and 16.

R1. **At most one `julia` child per row handle is live at a time, started through its host by the first submission
    that needs one and replaced by the next after its death.** `repl.eval`, `repl.run_file` and `repl.execute` start it
    (`Repl::ensure_supervisor`); `repl.interrupt` never does (`request_if_running`). The `Repl`'s slot serializes
    replacement: what is dead or still retiring is retired and joined before the replacement opens, on every route to a
    spawn, and a death respawn uses the project the last restart chose. The child is its REPL host's (the section "The
    REPL host"), started from one recipe (`sot_repl_host::recipe`, that crate's guarantee 1) and run in the row's project
    with its own temporary folder and, on Linux, its own display when one started (guarantees 14, 15); the shim project
    and the julia binary are resolved on every spawn attempt, so a repaired install is used by the next one. The child's `Main` gets
    from the shim only the names a person's code calls, `browserview`, `BrowserView` and `wglshow`: the shim exports
    nothing else, so no name of its own makes a loaded package's export ambiguous (`julia/repl/test/runtests.jl`,
    `the shim puts only a person's verbs in Main`). Its lifecycle is
    `not_started`, `starting`, `ready`, `dead`, announced as a `lifecycle` frame, written under a spawn generation so a
    retired child's late death never overwrites its replacement's state. The supervisor reads the host's lane and
    watches its escalation while the lane's writer writes a submission, so a child that reads nothing and dies is seen
    to die (`a_blocked_stdin_write_hides_neither_the_childs_death_nor_its_grant`). Limits: the singleton
    holds within R5's limit (a retirement that finished with an error is discarded, so a later restart can start another
    child over a tree whose termination failed); a REPL that nobody submits to after its death stays `dead`; `ready` is
    the child's first stdout line, whatever it holds, not its announcement; a child that writes nothing stays `starting`
    (named by its age and last five stderr lines, never ended by the daemon); with no state folder no REPL starts
    ("the REPL needs this computer's state folder").
R2. **A caller's wait for the child's reply is bounded, and a full queue is refused at once.** Admission is the only
    immediate refusal: 16 queued submissions per child behind at most 16 requests written and not answered (an earlier
    handle's, which the host's hello names, included), then `repl_busy` (`ReplBusy`). `repl.execute` waits at most its `timeout_ms` (default 120 s, clamped to 1 s to 30 min) for the child's
    answer and then answers `timeout`; `repl.interrupt` waits `REPL_INTERRUPT_WAIT` (10 s). That is the reply-wait
    budget and nothing more: acquiring the slot, the spawn (a host's start, `HOST_START_WAIT`, 15 s), a predecessor's
    retirement (R5's bound, only the join) and the spilling of figures have no combined deadline, so the call can take
    longer.
R3. **Every accepted run is closed out when its child ends, and its waiting reply is answered.** A restart, the
    signal, the child's exit, a display's end, its host's end with no record (killed) or its lane taken by another
    connection (`ReplEnded`; a taken lane leaves the REPL `starting`) answers each waiting request with the end and gives each
    streamed run an `error` frame naming it and a `done`, after the `dead` announcement, including a submission that
    arrived after the close began; the window's run is marked ended before its `done` is published (`numbers.rs`). A
    caller's timeout is the end of its wait, not of the eval: the run goes on, its drawer run is closed by a synthetic
    `done`, and the eval's own `done` follows when it ends, so such a run can show two (docs/defects.md: TIMEOUT-DOUBLE-DONE). A
    row's end (its removal, a Close) ends its REPL before the row goes, under the row's guard, whatever handler holds
    the workspace (`Repl::end_for_row`, which rows calls): the supervisor is let go as its owner's (`Stopped`), then the
    host of the REPL's folder, one this daemon never attached included, is ended (`host::end_host`: R5's `Lane::end`,
    or with nothing answering the folder's fence free within `REPL_RESTART_WAIT`); a REPL not proven ended keeps the
    row. The end of the default row's run, which keeps the row, does not end its REPL. On Unix the daemon's signal
    detaches the REPL and ends nothing: the supervisor sends `host.detach`, writes nothing more and reads the host's
    lines until its `host.detached` marker, for at most `DETACH_WAIT` (2 s), each waiting request answered `Detached`
    and each streamed run closed out as above while the eval goes on in the host, its own `done` reaching the ending
    daemon before the marker or the next daemon's attach after it, never neither; after the signal no handle's drop or
    stop ends the host and a restart is refused, and the daemon's terminal waits for every REPL's detach within
    lifecycle's folders wait (`wait_detached`). Limits: a line the host wrote before its marker that the ending daemon
    does not read within `DETACH_WAIT` is lost;
    a run's frames are published on a bounded broadcast bus, so a subscriber that lags loses frames; `repl.execute`
    collects its own frames loss-free.
R4. **An interrupt signals only the eval the child runs, only while it runs, and an eval that never yields is
    reached by the signal, not by the request.** The shim reads requests on the thread that evaluates, so a loop with no
    safepoint cannot read `repl.interrupt`. When the child has said nothing for `QUIET` (1 s) with an interrupt
    unanswered, `Escalation` sends one interrupt signal to the child (`host.interrupt`, which its host sends as
    `Contained::interrupt`: to the process on Unix, to the child's console process group on Windows, descendants
    included), which Julia raises at the next safepoint; a
    forced request (`force: true`) sends them `BURST_GAP` (50 ms) apart for `FORCE_SPAN` (800 ms; 400 on macOS and
    Windows), which Julia forces into code with no safepoint. Any line from the child restarts the quiet, one after a
    signal ends the signals, and the eval's `done` ends the escalation. Never an idle REPL, an eval the request did not
    name, or one after its `done`. The signals stop at `FORCE_SPAN` whether or not the child spoke; when they are over
    and the quiet has passed with no answer the daemon answers the request itself, saying what is left (`--fresh`
    restarts). Limits: this is an interrupt mechanism, not cancellation of every eval: C code, compiling and garbage
    collection take the signal only when they return, forcing inside them can crash or hang the REPL, and on a loaded
    Linux computer five signals count as two or three, so a forced interrupt may not stop the eval, which the answer
    says. Nothing more is built for an interrupt that never reaches an eval that does not yield. The run_shim signal tests of `julia/repl` (`interrupt_child.jl`) run only in the local gate and
    the release gate (`SOT_REPL_SIGNAL_TESTS=1`), because the last of them fails on a loaded computer (docs/defects.md: CI-PRE-REPL-INTERRUPT).
R5. **A retirement is checked, and an unfinished one stays owned.** A restart stops the old supervisor, which closes out
    its work and ends its host (the crate's `Lane::end`: `host.end`, then the folder's fence free within
    `REPL_RESTART_WAIT`, 5 s, else the proven host terminated and the fence waited for as long again; the host retires
    the child and, on Linux, its guard ends what the child detached); the owner joins it for at most twice
    `REPL_RESTART_WAIT` and `HOST_ATTACH_WAIT` (2 s). A live host the handle is not attached to (another connection
    took its lane) is ended the same way before the next starts. A timeout, or a failure the join reports, returns an error and starts no replacement while the
    task has not finished; a retirement that finished with an error is reported once and then dropped, so the next
    restart can start one. Limit: that dropped error is the exception to R1's singleton: the supervisor has finished and
    released its tree, so a termination that really failed does not stop a later replacement (docs/defects.md: RETIREMENT-ERROR-DROPPED); the termination is requested of the tree, not confirmed for every descendant (containment's
    guarantee).
R6. **A browser page's loopback port is granted to the proxy before its frame is forwarded, for one child's life, and an
    older child cannot grant or revoke for a newer one.** A `browser` frame is a child announcing a loopback server
    (`wglshow`, a user's dashboard). The REPL applies `PortEvent::Allow { owner, generation, port }` through its
    `PortGrants` capability and waits for the answer before it publishes the frame; `End { owner, generation }` goes
    when the child's death is applied and when a respawn opens. `owner` is the row's id, `generation` is the child's
    spawn generation, taken from one counter for the process so a row's later REPL handle starts above the last. A
    receiver refuses a generation below the one it holds for the owner (`PortRefused::Stale`) and a port its cap of 16
    per owner would evict at once; a refused or failed `Allow` withholds the frame and puts a `stderr` frame naming the
    reason in its place, so the failure is seen at the run, never silent; an `End` that fails is logged, not retried.
    Pages owns the receiver (`pages::proxy`), the table and the cap; sidecars owns the event type and the capability
    and names nothing of pages. Limits: the daemon installs one receiver for the process (`sidecars::ports::install`,
    at its start), and a REPL without one refuses every `Allow`; a port is granted for the child's life, not for the
    page's, so a port the child freed and another process took stays dialable until the child ends; when the table is
    full a larger port evicts the smallest granted one; the table keeps one empty entry per owner that has ever
    announced, until the daemon ends.
R7. **Output reaches the window as `repl.frame`s, and a collected run's text is capped.** Frames pass through as the
    child wrote them, one per line off its stdout (guarantee 10 for its bytes), except that a `browser` frame whose grant
    was refused is replaced by a `stderr` frame (R6). A `repl.execute` collector keeps every frame until the stdout and
    stderr text it holds reaches `EXEC_TEXT_CAP` (256 KiB), keeps whole the frame that crosses it and drops later text
    frames (`truncated`); value, image, error and done frames are always kept, with no count or aggregate bound. A `value`
    text and the first `error` message are cut at `EXEC_FIELD_CAP` (64 KiB) with a marker, when the report is made, after
    collection; other fields, streamed frames and images are not capped. Limits: the collector stays installed until the
    run's `done` or response, so it goes on collecting after a timed-out caller has returned (docs/defects.md: COLLECTOR-LIFETIME);
    the 1 MiB envelope bounds a reply, and a run whose frames exceed it fails there. A figure that cannot be written is
    logged and ends the spill, and the reply carries the figures written before it (none when the first fails); the
    drawer still shows every image.
    **Color follows who asked for the eval, by the request's own flag.** `ReplEvalReq::color` and `ReplRunFileReq::color`
    (default false) are set only by a window for a person's run; the daemon forwards the payload to the child as it came, so an
    eval that does not carry it runs exactly as it did before color existed, whichever op carried it: `repl.execute` (`sot-fe
    repl eval|run`) never has it, and neither has the `repl.run_file` of `sot-fe repl run --fresh`, which the drawer
    therefore shows uncolored (a client that sets the flag by hand gets color: it asked). Without it the child prints
    nothing differently: streams without `:color`, a value and an error message made without color, nothing held back, and
    the collector keeps and strips nothing, so what an agent reads is what it read (a MethodError keeps its `!Matched::`
    markers, which Julia prints only without color); the stack an agent's code prints is the base's, frame for frame with
    each signature, for the choice is `EVAL_COLOR`, state `handle_eval` and `handle_run_file` set for each eval they accept and
    `stream_eval_frames` reads, in no argument and no type parameter of a frame the user's code runs under (only the lines of the
    shim's frames follow its source; pinned in the child's tests against the base's text for one fixed probe). With it, the streams are
    `IOContext`s of the pipe's write end that say `:color => true` (`julia/repl/src/frames.jl`, `stream_eval_frames`), so the
    logging macros, `printstyled`, `display` (through the shim's `EvalStdout`), `Pkg`'s output (`Pkg.status()` and a pkg-mode
    eval alike) and the packages that ask `get(stdout, :color, false)` print terminal escapes; an error's message and a
    shown value are made with `:color => true` too. No frame ends inside an escape sequence: the child holds back the tail a
    chunk ends in the middle of, found by the grammar's one forward pass (`escape_prefix`, `sot_protocol::escapes::open_tail`:
    an opener inside a whole string is the string's and holds nothing), so the held text is at most `MAX_ESCAPE_SEQUENCE` =
    4096 bytes, and it waits at most `ESCAPE_HOLD_SECONDS` = 0.1 s from when that sequence began to wait: after that it goes
    on as text, so nothing a program prints is delayed by more than a tenth of a second or by 4096 bytes of the stream,
    however often the program writes meanwhile (`stream_pipe: nothing a program prints waits past the hold` (a sequence is the same one while it begins at the same place in the stream: one let go does not shorten the next one's wait)); cases in `julia/repl/test/escape_cases.tsv` and the 3,000
    random ones of `escape_random.tsv`, which wire's tests read too. A window that does not say it reads escapes
    (`HelloReq::reads_terminal_color`, every window of 0.7.2) is sent the same frames with every whole escape sequence taken
    out of `stdout`, `stderr`, `value` and `error` text and any ESC left (one that starts no whole sequence, as `print("a\e[3")`
    leaves) a space, per connection when the frame is written (`repl_frame_for`), so it is sent no ESC byte, and draws what
    v0.7.2's cell rule drew of the same text; so is a connection that is no window. For user code a color eval's `stdout` and
    `stderr` differ in their type (`IOContext{PipeEndpoint}` where there was a `PipeEndpoint`) and in `get(io, :color,
    false)`; readable, `readavailable`, `close`, `displaysize`, `flush`, writes and a nested `redirect_stdout` behave as
    before, and `.handle`, `Base._fd(stdout)` and `uv_status_string(stdout)` do not exist on the wrapper (probed on Julia
    1.13). Limits: a value whose `show` prints other text when it is given color reads that way in the drawer; an eval's own
    process stderr, the startup lines and the stalled-start error's tail are not colored; a sequence a program splits
    across two writes more than 0.1 s apart reaches a connection that does not read escapes as two halves, each cleaned.

Item 41, a row's REPL outlives its daemon, is built on Linux, macOS and Windows (R3's detach, the host's birth below).

### The REPL host
The REPL host is being built in the crate `sot-repl-host` (`rust/repl-host/`, whose page states its guarantees, limits
and tests), `sotd repl-host`: one process per live REPL child that owns the child from its spawn to its reap and
serves one lane to the daemon, one host per REPL folder (a second exits 70). Its child comes from the same recipe as
the daemon's own (that page's guarantee 1). On the lane (newline JSON in the REPL's envelope, its endpoint named from
the REPL folder) `host.end` ends it and `host.interrupt` interrupts the child; every line that is not the host's goes
to the child as it is. It reads its child always: while no daemon reads them, the child's lines wait in one queue of
at most 8 MiB, which never drops a run's `done` or `res`; `host.attach` is answered with a hello that names the
requests the child has not answered and the lines dropped, and after `host.go` the connection gets every queued line in
order. At its end it retires the child and writes `<REPL folder>/ended` (`{at_ms, cause, status, stderr_tail}`).

Every REPL above is a host's child. The REPL's owner gives its folder and how a host is born (`repl/host.rs`
`HostBirth`: on Unix rows' has the durable parent start `sotd repl-host` with the daemon's environment, as it starts a
capsule, so the host is no descendant of the daemon and, under a user manager, outside its unit; on Windows rows'
creates it broken away from the daemon's job where the job allows it, with a process group and a console of its own
and no window, which its Julia shares, so the host's Ctrl+Break reaches it); sidecars never starts a host itself. `host::reach` attaches the folder's live host (the crate's `client::attach`, the challenge proving the
host; nothing answering is no host), else has one born, on a blocking thread, and dials it within `HOST_START_WAIT`, a
birth that finds the folder held (`Contended`, or exit 70) dialing on. The hello's `next_id` numbers the daemon's requests after every one the host gave its child, so no
caller gets an earlier handle's answer; its `in_flight` counts against R2's 16; its `project` is the slot's; its
`ready` makes the REPL ready at once; its `survives` is the REPL's (`Repl::survives`), which `workspace.list` reports
as `repl_survives` so `sotd update repls` names only the REPLs a restart ends (`repl/host_tests.rs`:
`a_repl_survives_its_daemon_as_its_hosts_hello_says`). A `host.stderr` line is the child's stderr (the start's words, the log at debug).
A lane's end is read from the folder (`client::lane_end`): the host's record (the child's death, its display's end, a
spawn that failed), none ("the REPL host ended with no record (killed)"), or the fence still held (another connection
took the lane: the REPL reads `starting`, and its next request takes the lane back). On Unix the host outlives its
daemon however the daemon ends (its signal detaches it, R3; a kill leaves it), and the next daemon attaches it with
the REPL's state at its start when the start resumes (`Repl::attach_live`, which rows' `attach_live_repls` calls before
the listener binds), else at its first request; a Close or a row's removal ends it (R3). A host that ended while no
daemon was attached (its fence free, its record left) is found at that attach or at the next reach: the REPL reads
`dead`, the record is read and removed, and the next child's first eval says why and how long before this daemon found
it, and when by its cause: a host ended by a signal is said to have ended when the computer or its session ended (a
reboot or a logout stops it once its daemon's stop has let it go), any other while the daemon was away (`host::away`; an end that was
asked for and a start that failed say nothing, their asker was told; tests `repl/host_tests.rs`:
`a_repl_that_died_while_no_daemon_listened_is_told_at_the_next_eval`,
`a_repl_ended_by_a_signal_while_no_daemon_listened_is_told_it_ended_with_the_computer`; limit: a signal sent by
anything else, a person's `kill` or a stop of the durable parent's scope, is told the same way). Each daemon's first run
number is drawn at random in [2^40, 2^53 - 2^32), 2^40 when the system gives no random bytes, so a run a host carried
over a restart is unlikely to share its number with one this daemon numbers (`numbers::first`; two daemons' numbers
overlap with a probability of about 2N/2^53 for N runs each; test
`repl/numbers_tests.rs::a_generations_first_run_number_is_random_within_the_bound`).

A run a host carried over a restart is the attaching daemon's to close. Each request of a run a window numbered names
the window beside its envelope (`owner`: the window's declared host and instance and its own number for the run,
`CallerNumbers::owner`; the child never reads it), and the host keeps it in its `in_flight`. At an attach each
`in_flight` entry with an eval id joins the supervisor's runs in the order the host wrote them, so an interrupt and its
escalation reach the one the child runs and its `done` closes it (`numbers::adopt`). An entry with an owner goes back to
that window's numbers (the roster's `Clients::window_numbers`, which makes the window's record, as away, when it has not
connected since the daemon started): every hello of the window names it by the window's number, its frames reach the
window under that number, and the window's Ctrl+C reaches it; until a hello of that window names it, every hello of
another window of the same declared host names it by the daemon's number (a window started again is another instance),
its frames reach that window under that number, and that window's Ctrl+C reaches it. An entry with none is announced once, a `started` frame of
origin `daemon` (`a run that began before the daemon restarted`), and every hello names it by the daemon's number until
its `done` (`numbers::hello_running`). A carried run whose `done` the earlier daemon read is closed at its `res`. The
first run written after an attach is told, as one `stderr` frame before its request is written, that the host runs
another version's REPL code (its hello's `version`) and how many of its child's lines the host dropped while no daemon
read them (`dropped`). What a carried run prints from the attach on (the stdout and stderr text of its frames, the
host's queue of the gap first) is kept, its last 64 KiB from a character's start (`numbers::keep_text`, `KEPT_TEXT`),
until its `done` drops it (`end_then`); a hello that names the run carries it with the run's row (`HelloRes::repl_text`,
by the number the hello names the run by), offered to each window once, at its first hello that names the run, and
never to a connection of no window, so a window whose link ends again is not given what it already shows; one hello's
texts take at most 512 KiB as JSON (`HELLO_TEXT`, against the frame's 1 MiB), and a run past it is given its row with
no text. A window that holds no entry for a carried run a hello names opens one in that row, marked carried (fe-ui's
REPL drawer). Tests:
`tests/daemon_lifetime/updates.rs::a_window_reconnected_after_an_update_restart_reopens_and_interrupts_its_run` and
`a_reconnected_window_is_given_what_its_run_printed_while_the_daemon_was_away`,
`a_window_started_again_after_an_update_restart_is_named_the_run_and_interrupts_it` (a real Julia, the harness job);
`repl/host_tests.rs`: `a_run_no_window_numbered_is_named_in_every_hello_until_its_done`,
`a_repl_older_than_its_daemon_says_so_at_the_next_run`; `contract_tests.rs::the_shim_answers_a_request_that_carries_an_owner`;
`repl/numbers_tests.rs::a_carried_runs_text_is_bounded_and_offered_to_each_window_once`.
Limits: a REPL the start did not attach within its bound gives its runs back when it attaches, so a window whose hello
came first reopens its run only at its next connection; a carried run's images, values, errors and other frames are not
kept, nor its text before the last 64 KiB, and its kept stdout and stderr are one text, drawn as the run's plain output
(an error it printed is not colored as stderr); a run that ends between the attach and its window's first hello that
would name it is named by no hello, so its kept text and its end reach no window that was not connected; a frame published between a hello's subscription and its read of the text
can reach that window twice, and all of the text can reach a window twice that was connected when its REPL was attached
late and whose link then ends (it was written the frames live and is offered the text at its first hello after); what a
window misses while its link is down after its first hello is not given again, as for any run; the windows offered a
run's text are kept with it, one entry each, until its `done`; a run whose `done` the attach reads before any window
connects (it ended while no daemon ran) is named by no hello, so its text and its end reach no window that was not
connected; a window started again on another computer, which declares another host, is not named a run its earlier
instance began, nor is a window of its host that says hello after that instance's; a window's record made for a carried
run is forgotten as any away window's is; the version compared is the
crate's, so two builds of one version are not
told apart; a carried run's own number, numbered again by its window, is the window's no more (`numbers.rs`). A program that cannot reach the hosts
ends them first: the serving daemon's end does when the program now at its path names no lane of its own (asked before
the fire, `host::program_reaches_hosts`; ended after the detach, `host::end_all_hosts`, which calls the crate's
`end_all`; lifecycle's guarantee 6), and the rollback does before it restores an older `sotd` (`sotd repl-host
--protocol` and `end-all`, the crate's guarantee 9; `scripts/CLAUDE.md`). Limits: the host is in the daemon's control
group where the durable parent has no scope of its own (no user manager), so a stop of the daemon's unit there would
end it; on Windows a host is in a job where the daemon's job forbids breakaway, and stays in any job above it that
forbids breakaway, so that job's end would end it (the hello's `survives` says which, false on Windows for a host in
any job); a host left with no daemon after it runs until a later daemon ends or
restarts its REPL, or its child ends; the lane is any process of the account's (the crate's limit).

## Owns
- Per row a `Kernel` and a `Repl` handle (the row builds them lazily, `Workspace::kernel`, `Workspace::repl`); the
  child processes and their supervisors' state: kernel generations and backoff, REPL state and number memory, Pluto's
  server, queue and grant, MathJax's child and queue, the monitor's samplers and their sample history.
- Each child's temporary folder, the process's held folder of them, and each user-code child's display and its cookie.
- The julia choice (`julia::resolve_bin`), the Julia projects the children run (`julia/kernel`, `julia/repl`,
  `julia/pluto`), the `FileType` plugins the kernel loads (`julia/plugins`), `core/` (the plugin ABI the kernel hosts)
  and the MathJax script (`rust/backend/sidecars/mathjax/render.mjs`, which never moves).
- In `core/`, the mod declarations of ADR 0051, declarations only, with no I/O and no wire op: `Mod`, `Event{K}`
  (`row`, `t` in milliseconds, `data`, `dropped`), `react` (no method in core and not exported, so a mod hears exactly
  the kinds it has a method for), `tree_children` (none by default), the three-argument `preview` for a mod's node (no
  fallback) and `changed` (no method in core; the host's). Tested by `core/test/mods.jl`. The mod host that loads mods
  and calls them (`julia/mods/`, its supervisor, its wire) is not built, so nothing calls them yet. `Mode`, `Tool` and
  `Capture` left core before the 0.7.0 tag.
- The agents view (`julia/mods/AgentsView`, its own page), the first mod, against those declarations alone: its
  state, tree and CairoMakie timeline, tested by replaying record lines. No host loads it and no record feeds it yet.
- The wire of each child: kernel NDJSON and `KERNEL_PROTOCOL_VERSION`; Pluto's `READY`, `OPEN`, `URL` and `ERR` lines
  (`julia/pluto/start.jl`); MathJax's `{"ready":true}` and `{id, tex, display}` lines (`render.mjs`); the REPL's frames.
  A shape changes together with its other side.

## Calls in
`sot_containment` (`Signal`, `Signal::spawn`, `Contained`, `Contained::wait_until_exited`, `process`), `sot_platform`
(`HeldDir`, `remove_ended`, `Redial`, `STABLE`, `host_name`, `state_dir_hash`, `resource_dir`, `sot_state_dir`,
`sot_config_dir`, `SSH_OPTS`), `sot_repl_host` (`client::{attach, Lane, lane_end, LaneEnd}`, `end_all::end_all`, `host::{Launch, Ended,
EXIT_CONTENDED}`, `wire::{line, INTERRUPT, STDERR, DETACH, DETACHED}`), `sot_protocol` (`ChildLines`, the op names and payloads,
`page_url::loopback_port_from_url`, `reply::HandlerOutput`), rows (`Workspaces::resolve`, `row_or_reply`,
`capsule_guard`, for the REPL's ops; `Workspace::repl` gives a REPL its folder and its `HostBirth`), files (`canonicalize_within_any_workspace` and `place_read_only`, for `pluto.open`; `FilesMode::write`, for `repl.execute`'s figures) and the server's
`Session` (the revision a reply carries). The REPL names no module of pages: its port announcements go through `ports::PortGrants`, which pages implements and the
daemon installs (R6).

## Calls out
`Kernel::request` (files' previews), `Kernel`, `KernelUnavailable`, `Repl` and `ReplFrameMsg` (rows, files, the server),
the handlers in `ops.rs` and `repl/` (the server's op table), `Pluto::server_up` (rows' `workspace.list`),
`bound_pluto_port` (pages' proxy), `julia::resolve_bin` (pages' quarto, the updater), `child::remove_own`,
`repl::wait_detached`, `repl::host::{program_reaches_hosts, end_all_hosts}` and `child::sweep_gone` (lifecycle's
terminal, the server's start), `repl::host::mark_serving` (the server, once it holds the daemon lock), `child::last_lines` (pages' quarto), `MonitorHub` and
`monitor.tick` (rows' registry, the server's tick bus). One edge stays to undo for the package page's cut: the server's `repl_numbers` handed to the REPL's handlers.
Pages depends on sidecars (`bound_pluto_port`) and implements `PortGrants`; sidecars does not name pages.

## Does not
Run user code in the kernel. Serve a page to the browser (pages). Know a row beyond the workspace id its caller names
(rows). Decide when a daemon or a row ends (lifecycle and rows ask; a child's owner ends it). Discover notebooks. Start
a child outside `Signal::spawn`.

## Platforms
Same on all three except: the per-child display and its holders (Linux only); the sampler of the daemon's own host
(Linux only; a remote host's sampler runs wherever the ssh reaches); the julia choice's app-bundle and `APPEXECLINK`
rules (macOS bundles, Windows aliases); the child folder's variables (`TMPDIR` or `TMP` and `TEMP`); contained groups
(Unix process groups, Windows jobs). The MathJax child needs node on the daemon's PATH or `SOT_NODE_BIN`; where it is
missing a render fails with that reason.

## Files
- `mod.rs`: the modules and `WireRequest`, the request line a kernel or REPL child reads.
- `kernel.rs`: the per-row kernel and its supervisor. `pluto.rs`: the per-daemon Pluto.
  `mathjax.rs`: the per-daemon MathJax child. `monitor.rs`: the host monitor. `ops.rs`: the handlers.
- `child` and `julia` are the crate `sot-sidecar-child` (`rust/sidecar-child/`, its page beside it), re-exported by `mod.rs`: `julia.rs`, which julia
  runs, and `child/`, what each child carries (`tmp.rs`, `stderr_tail.rs`, and `display/` on Linux with its `holders.rs`).
- `repl/`: the per-row REPL (`mod.rs` the handle and slot, `host.rs` the reach of its host and the birth's type,
  `supervisor.rs` the lane's task, `lifecycle.rs`, `escalation.rs`, `execute.rs` and `ops.rs` the handlers, `numbers.rs`
  a window's runs). The child's recipe, the host and its lane are the crate `sot-repl-host` (`rust/repl-host/`).
- `ports.rs`: the port-announcement capability (`PortEvent`, `PortGrants`, `PortSink`) and its one installed receiver.
- `contract_tests.rs`: the fixtures the tests share (the X11 probes, `executable`, `isolated` and `within`, re-exported from the
  crate's `test_support`; `pin_env`) and
  the native observations of the private `Signal` and of the MathJax helper (it listens nowhere); no source-text
  assertions.

## Start here
kernel.rs `run_one_generation` for a kernel's life; `rust/sidecar-child/src/julia.rs` `resolve_bin` for which julia runs; monitor.rs `supervise`
for a sampler's life; `rust/sidecar-child/src/child/tmp.rs` `retire` for how a child ends.

## Rules
- A supervisor uses the `Signal` it was given for spawn and `fired()`; it never selects a different shutdown signal
  inside its service loop.
- A test that finds julia or node through the process environment (`contract_tests::executable`, `julia::resolve_bin`)
  runs its body in `isolated`, or holds `paths::ENV_TEST_LOCK` from that read through its spawn; the ignored Windows
  julia test in `rust/containment/src/contain_tests.rs` instead runs alone (`--test-threads=1`) in its own CI job.
- A Julia child gets its folder and its display from `ChildTmp` and nowhere else.

## Tests
One per guarantee. Paths are under `rust/backend/src/sidecars/` unless they start `julia/`, `rust/` or `tests/`.

| # | guarantee | test |
|---|---|---|
| 1 | julia choice | `rust/sidecar-child/src/julia_tests.rs`: `sot_julia_bin_wins_outright_when_absolute`, `sot_julia_bin_relative_is_a_hard_error`, `falls_back_to_juliaup_default_channel_when_no_override`, `falls_back_to_path_when_juliaup_absent`, `every_path_candidate_rejected_is_an_error_not_a_bare_name_fallback`, `no_julia_anywhere_is_an_error_not_a_bare_name`, `a_juliaup_default_whose_binary_is_gone_is_a_refusal_not_a_miss`, `an_app_bundle_wins_over_bin_when_both_layouts_exist`; Windows: `path_skips_alternate_alias`, `alternate_alias_override_is_refused` |
| 2 | no user environment, root as data | `kernel_tests.rs`: `the_kernel_load_path_is_the_active_project_and_stdlib_on_this_platform` (all systems, splits by the platform's rule), `the_kernel_spawn_passes_startup_file_no`, `missing_kernel_project_reports_dead_without_spawning`; `kernel_root_tests.rs` (a real julia): `the_kernel_s_load_path_holds_no_user_environment` (all systems), `a_workspace_root_reaches_the_kernel_as_data_not_as_source` (Unix: its root contains a quote) |
| 3 | a caller's bound | `kernel_deadline_tests.rs`: `a_full_channel_still_answers_within_the_bound`, `a_wedged_kernel_is_named_and_replaced`; `kernel_tests.rs`: `kernel_unavailable_display_is_composable`; `ops_tests.rs`: `a_kernel_that_is_unavailable_answers_its_own_code_for_each_way_it_is`, `a_kernel_request_that_fails_for_another_reason_is_not_called_unavailable` |
| 4 | replaced on a backoff | `kernel_tests.rs`: `a_kernel_that_answers_and_dies_is_respawned_on_the_doubling_wait`, `a_kernel_whose_precompile_outlasts_stable_without_serving_backs_off`; `kernel_deadline_tests.rs`: `a_kernel_that_never_says_hello_is_replaced`, `a_kernel_answering_slowly_but_steadily_is_kept` |
| 5 | Pluto's start and open bounds | `pluto_open_bound_tests.rs`: `an_open_the_child_never_answers_fails_at_its_bound` (the next open starts a second server), `an_open_whose_server_fails_its_boot_answers_with_its_stderr`, `an_open_behind_a_server_still_starting_says_so_and_the_next_joins_it`; `pluto_port_parse_tests.rs`: `a_pluto_ready_after_the_old_180s_bound_is_served` |
| 6 | the server's one fact | `pluto_open_bound_tests.rs`: `the_server_is_up_from_its_start_until_it_ends`, `the_server_is_up_while_it_is_still_starting` |
| 7 | the proxy grant | `pluto_port_parse_tests.rs`: `death_releases_proxy_grant`, `inherited_stdout_does_not_keep_grant`, `nonloopback_ready_grants_nothing`; pages' side: `src/pages/proxy_tests.rs` `expired_pluto_grant_refuses_its_port` |
| 8 | cancel and stall | `pluto_port_parse_tests.rs`: `blocked_write_death_releases_grant_and_closes_requests`, `flush_blocked_death_releases_grant_and_closes_requests`, `flush_error_releases_grant_and_closes_requests`, `signal_cancels_blocked_pluto_write`, `a_request_pushed_after_the_close_is_answered` |
| 9 | MathJax's bounds | `mathjax_tests.rs`: `a_render_past_its_bound_is_an_error_and_ends_its_child`, `a_child_never_ready_is_ended_at_its_start_bound`, `a_mathjax_child_that_died_is_replaced_by_the_next_render`; `contract_tests.rs`: `a_slow_start_is_not_counted_against_the_first_render` |
| 10 | output is bytes | `kernel_stream_tests.rs`: `a_kernel_reply_holding_an_invalid_byte_keeps_its_generation`, `a_kernel_stderr_line_holding_an_invalid_byte_keeps_its_generation`; `kernel_tests.rs`: `a_kernel_line_that_does_not_parse_is_logged_without_its_bytes`; `pluto_port_parse_tests.rs`: `a_pluto_line_holding_an_invalid_byte_keeps_the_server`; `mathjax_tests.rs`: `a_mathjax_line_that_does_not_parse_is_logged_without_its_bytes`; the REPL's: `repl/ops_interrupt_tests.rs` `a_repl_line_holding_an_invalid_byte_keeps_the_child` |
| 11 | the stderr tail | `rust/sidecar-child/src/child/stderr_tail_tests.rs`: `a_child_s_last_lines_are_logged_at_warn`, `a_starting_child_is_named_with_its_age_and_last_lines`; `kernel_stream_tests.rs`: `a_kernel_that_fails_its_start_logs_its_stderr_at_warn`; `mathjax_tests.rs`: `a_mathjax_child_that_fails_its_start_logs_its_stderr_at_warn`; `pluto_port_parse_tests.rs`: `a_pluto_that_fails_its_boot_logs_its_stderr_at_warn`; `contract_tests.rs`: `a_repl_child_that_fails_its_start_logs_its_stderr_at_warn` |
| 12 | the `Signal` ends every child | `kernel_tests.rs`: `shutdown_kills_the_kernel_child_and_never_respawns`, `blocked_kernel_write_does_not_outlive_shutdown`, `status_channel_reports_closed_once_every_kernel_handle_drops`; `pluto_port_parse_tests.rs`: `shutdown_kills_the_pluto_child_during_the_ready_wait`, `pluto_grandchild_dies_with_shutdown`, `dropping_the_handle_during_a_start_ends_the_child`; `contract_tests.rs`: `mathjax_uses_private_signal`, `repl_uses_private_signal`, `mathjax_helper_tree_listens_nowhere`; `monitor_tests.rs`: `monitor_backoff_returns_on_shutdown` |
| 13 | the sampler | `monitor_tests.rs`: `the_sampler_reads_every_gpu_from_one_nvidia_smi`, `a_gpu_stream_that_ends_or_loses_a_gpu_ends_the_sampler`, `a_driver_error_counts_no_gpu`, `a_sampler_that_ends_is_logged_with_its_last_words`, `a_sampler_that_ends_before_its_script_is_logged_with_its_last_words`, `last_words_that_come_late_are_logged`, `a_stderr_that_never_ends_is_guarded_and_the_sampler_ended`, `a_silent_sampler_is_restarted`, `a_sampler_that_prints_nothing_is_restarted`, `a_sampler_whose_lines_do_not_parse_is_restarted`, `a_remote_sampler_turns_ssh_sharing_off`, `a_process_name_with_any_bytes_keeps_its_host_sampled`, `a_process_name_with_a_newline_is_read_whole`, `only_the_hub_executes_the_monitor_roster`, `only_a_linux_daemon_samples_itself`, `a_box_with_no_hub_declaration_samples_itself`, `a_repeated_failure_reason_is_logged_once`, `query_picks_minute_tier_for_wide_window` |
| 14 | the child's folder | `rust/sidecar-child/src/child/tmp_tests.rs`: `retire_removes_the_folder_after_the_reap`, `the_held_folder_comes_with_the_first_child_folder_and_goes_with_the_last`; `kernel_tests.rs`: `a_generation_removes_its_temporary_folder_after_the_reap`; `pluto_port_parse_tests.rs`: `a_killed_child_leaves_no_temp_files`; `tests/child_folders.rs` (the daemon's start and end) |
| 15 | the display | `rust/sidecar-child/src/child/tmp_tests.rs`: `every_end_of_a_user_code_child_ends_the_processes_that_hold_its_display`; `rust/sidecar-child/src/child/display/tests.rs`: `a_display_opens_only_to_its_cookie_and_ends_with_its_owner`, `a_fired_signal_ends_a_display`, `a_display_whose_server_exits_is_seen_to_end`, `a_display_ends_every_process_that_holds_its_cookie`, `a_missing_display_names_its_reason_to_the_child`; `rust/sidecar-child/src/child/display/holders_tests.rs`: `a_holder_started_after_the_first_listing_still_ends`, `a_live_process_that_holds_no_cookie_is_not_signalled`; `pluto_port_parse_tests.rs`: `pluto_has_its_own_display_which_ends_with_it`, `a_pluto_whose_display_ends_ends_with_it`, `a_pluto_whose_display_ends_before_ready_is_not_served`; the REPL's: `repl/project_tests.rs` `a_repl_child_has_its_own_display_which_ends_with_it`, `a_repl_whose_display_ends_ends_with_it` |
| 16 | a secret before a page | `julia/pluto/test/runtests.jl`: the session secret, the cluster cookie, the stranger's call and `start.jl end to end` testsets; the REPL's `wglshow`: `julia/repl/test/runtests.jl` `wglshow serves its page only on the Bonito line it was built against`; Rust side `repl/project_tests.rs` `repl_page_secret_never_reaches_command_line` |
| 17 | confined, flavored, carriable | `ops_tests.rs`: `pluto_open_outside_every_row_is_refused_and_starts_no_server`, `pluto_open_of_a_file_without_pluto_s_first_line_is_refused_and_starts_no_server`; `pluto_open_bound_tests.rs`: `a_path_with_a_control_character_is_refused_and_reaches_no_child`; `julia/pluto/test/runtests.jl`: `a path ending in a space opens that file, not its trimmed name` |
| 18 | `math.render` | `ops_tests.rs`: `a_failed_math_render_answers_its_code_and_no_blob`; `a_math_render_answers_the_svg_as_a_blob_with_its_ex_height` (the real MathJax child; needs `npm ci`, as `mathjax_uses_private_signal` does) |
| 19 | plugins and core | `core/test/runtests.jl` (the external-tool bound); `core/test/tools.jl` (system tool first and nothing fetched; one fetch across processes and across its start-up; the start stamp; a start that never reached the lock; the failure words, the pace and the bound; a killed fetch; the copy's validity; the child's lock tries; a silent reclaim; the log), with the real `fetch_tool.jl` and a stand-in download; both plugin suites (the system tool, the copy and its library path, the note, no note holding a command or environment); `julia/kernel/test/runtests.jl` (the resolved manifest holds neither JLL); the real fetch only in the hosted `preview-tools` job (`julia/plugins/*/test/real_fetch.jl`); the lazy-load table and the page cache by reading, no test; a page's words, `julia/plugins/pdf-file/test/words.jl`: `a words request answers the page's lines and boxes` (the document byte for byte, one run of each tool for that page, no picture drawn), `a quarter turn swaps the page's sides`, `a word's text is decoded and cleaned`, `the document is cut at a whole word under its bound`, `a page with no text answers no lines`, `the text tool is the one beside pdftoppm, and no text tool is a note`, `a words request that fails is a note of fixed words, inside the one bound`, `a page request runs no text tool`, and `the real tools give a generated page's words where they were drawn` (the system's poppler, an upright page and one turned a quarter) |
| R1 | one child, lazily, replaced | `repl/respawn_after_death_tests.rs`: `submit_after_instant_child_death_respawns`, `submit_survives_a_launcher_that_leaves_a_grandchild`, `spawn_failure_is_returned_immediately`, `repl_project_is_resolved_at_every_spawn`; `repl/restart_tests.rs`: `restart_reaps_before_replacement`, `selected_project_survives_death`; `repl/supervisor_interrupt_guard_tests.rs`: `request_if_running_never_spawns`; `repl/project_tests.rs`: `bare_workspace_is_active`, `repl_child_arguments_and_environment_match_selected_project`; `repl/lifecycle_tests.rs`: `begin_starting_bumps_gen_sets_state_and_announces`, `stale_generation_cannot_stomp_a_respawned_child`, `current_generation_death_is_reported`, `wire_words_match_protocol_vocabulary`; `tests/repl_windows.rs` (Linux only, a shell stand-in for julia: the ops and frames of two windows, not a Windows or real-julia test); `repl/respawn_after_death_tests.rs`: `a_blocked_stdin_write_hides_neither_the_childs_death_nor_its_grant`; through the host, `repl/host_tests.rs`: `a_second_handle_on_a_live_repl_folder_attaches_to_its_host`, `a_reply_to_an_earlier_handles_request_reaches_no_caller`, `a_repl_with_no_state_folder_does_not_start`; `tests/repl_windows.rs`: `the_repl_child_is_its_hosts_child` |
| R2 | stated bounds, a full queue refused | `repl/host_tests.rs`: `a_full_unanswered_count_refuses_the_next_submission`; `repl/ops_busy_tests.rs`: `a_full_queue_is_refused_at_once`, `an_unanswered_interrupt_ends_at_its_bound`; `repl/execute_tests.rs`: `a_run_behind_a_repl_still_starting_says_so`, `a_run_the_child_never_answers_ends_at_its_timeout` |
| R3 | every run closed out once; the daemon's end detaches | `repl/host_tests.rs`: `a_rows_end_ends_its_repl_while_another_handle_holds_it`, `the_daemons_end_detaches_its_repl_and_ends_nothing`; `tests/daemon_lifetime/updates.rs::update_apply_exits_75_keeps_the_repl_and_the_capsule` (a real Julia, the harness job); `tests/repl_host.rs::a_repl_outlives_its_daemon_and_the_next_daemon_reaches_it` (Unix, a shell stand-in); `tests/repl_host_windows.rs` (Windows, a real Julia): `a_windows_repl_host_outlives_its_starter`, `a_windows_repl_host_interrupts_its_child`, `a_windows_repl_host_left_in_a_job_does_not_say_it_survives`, `a_rows_removal_ends_its_repl_before_its_folder_goes`; `tests/daemon_lifetime/gated_end.rs`: `a_rows_removal_ends_a_repl_its_daemon_never_attached`, `ending_the_default_rows_run_keeps_its_repl`, `a_close_ends_the_default_rows_repl`; `tests/daemon_lifetime/workers.rs::every_descendant_of_a_killed_daemon_ends` (the REPL's tree lives on, and the close ends it); `tests/capsule_workspaces/platform.rs` (a user manager): `a_repl_host_survives_a_real_user_service_stop`, `ending_a_rows_run_keeps_its_repl_host`; `tests/child_folders.rs`: `a_stop_leaves_the_repls_folder_with_its_host`, `a_close_removes_its_childrens_folders`; `rows/ops/destroy_tests.rs`: `a_repl_that_will_not_end_keeps_its_row`; `repl/ops_fresh_tests.rs`: `a_run_waiting_when_the_repl_dies_is_answered_died`, `a_run_waiting_when_fresh_restarts_the_repl_is_answered_and_closed`, `a_windows_run_is_named_running_from_its_write_until_its_end`; `repl/restart_tests.rs`: `channel_close_finishes_streamed_runs`, `a_submission_pushed_after_the_close_is_answered`; `repl/respawn_after_death_tests.rs`: `a_child_that_answers_then_exits_still_delivers_its_answer`; `repl/ops_interrupt_tests.rs`: `an_eval_whose_code_is_not_a_string_is_refused_before_it_is_accepted`; `repl/numbers_tests.rs`: `a_run_is_marked_ended_before_its_done_is_published`; `repl/host_tests.rs`: `a_host_killed_without_a_record_closes_its_runs_with_the_reason`, `a_lane_taken_by_another_connection_is_not_taken_back_until_the_next_request` |
| R4 | interrupt reaches only the running eval; non-yielding evals by signal | `repl/escalation_tests.rs`: all (`it_signals_only_the_running_eval_the_request_names`, `a_forced_request_for_the_same_eval_replaces_a_plain_escalation`, `a_forced_burst_ends_at_its_span_or_at_the_childs_first_line`, `each_answer_says_what_is_left`); `repl/interrupt_tests.rs`: `one_interrupt_stops_a_loop_with_a_safepoint`, `a_loop_with_no_safepoint_needs_the_force`, `an_interrupt_naming_another_eval_sends_no_signal`; `repl/ops_busy_tests.rs`: `an_interrupt_the_signal_does_not_stop_says_so`, `an_idle_repl_is_never_signalled`, `no_signal_follows_the_evals_done`; `julia/repl/test/interrupt_child.jl` (local gate and release gate) |
| R5 | checked retirement | `repl/restart_tests.rs`: `restart_timeout_retains_owner_and_starts_no_replacement`, `cleanup_error_prevents_replacement`; `repl/host_tests.rs`: `a_restart_ends_the_host_before_the_next_starts`, `a_restart_ends_a_host_whose_lane_another_connection_took`; the host's terminate, `tests/repl_host.rs`: `a_stopped_host_is_terminated_after_the_restart_wait` |
| R6 | the port channel | `repl/ports_tests.rs`: `an_allow_is_applied_before_its_browser_frame_is_forwarded`, `a_refused_allow_withholds_the_frame_and_says_why`, `an_end_a_receiver_refuses_is_logged_and_changes_nothing`, `an_allow_the_cap_would_evict_at_once_is_refused` (pages), `a_repl_with_no_receiver_refuses_every_allow`, `a_new_repl_handle_starts_above_the_last_generation`; `repl/restart_tests.rs`: `retired_generation_cannot_grant`; pages' side, `src/pages/proxy_tests.rs`: `a_stale_generation_is_refused_by_the_table`, `an_older_childs_end_cannot_erase_its_replacements_grant`, `browser_ports_record_revoke_and_allowlist` |
| R7 | output and its text cap | `repl/execute_tests.rs`: `repl_execute_reports_are_unchanged`, `a_collected_run_keeps_whole_the_frame_that_crosses_the_text_cap`, `a_field_past_its_cap_is_cut_and_marked`, `shell_table::a_run_carries_color_only_when_its_request_does` (called from `repl_execute_reports_are_unchanged`, which pins that an agent's payload carries none); `server/events_tests.rs`: `an_older_window_is_sent_no_escape_and_a_window_that_reads_them_is_sent_all`, `an_older_window_reads_clean_text` (v0.7.2's own stripping code on a Markdown link, a raw OSC 8 and a shrinking repaint), `an_esc_that_starts_no_whole_sequence_is_sent_as_the_space_v072_draws_it_as`; `julia/repl/test/runtests.jl`: `escape_prefix holds what the shared cases say and nothing else`, `escape_prefix: the bound is the grammar's`, `escape_prefix: an opener inside a whole string is the string's, and what never ends is held to the bound`, `stream_pipe: nothing a program prints waits past the hold, and a whole string's opener holds nothing`, `stream_eval_frames: an agent's error report has the frames it had before, a person's is no different`, `serve: the stack an agent's code prints has the shim's frames and signatures it had before color`, `serve: a run of a file takes color only when its request says so`, `stream_pipe: no frame splits a sequence, between writes and at a long cut`, `stream_eval_frames: an eval a person typed takes color; one an agent submitted is as it always was`, `stream_eval_frames: what user code sees of its streams`, `value_frames_for: ordinary values read exactly as they did without color`; `repl/numbers_tests.rs`: the window's-numbers tests; `a_figure_is_written_beneath_the_root_following_no_link` (which also pins the figures kept when a later one fails) |
