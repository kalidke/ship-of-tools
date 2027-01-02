# The reorganization's passes, as measured

Moved here from `docs/package.md` on 2026-10-27 (the captain, on the maintainer's word): the package page holds the
current state and the standard, and no pass loads this history. Each row is what its pass took, in the words written
at its landing; the session-hour and dollar estimates the table once carried were removed the same day.

| # | pass | measured |
|---:|---|---|
| 0 | Mechanical preparation: tests out of product files into sibling files; the 117 folder pages (164k tokens) to one-line pointers, their full text kept in `docs/history/`; the 51 ADRs and their index (215k tokens) to `docs/history/adr/`, loaded by nobody; the root CLAUDE.md to this page; the size-limit and page checks retired; memory pruned to operating state; the four-number script | 0.7 h, about 30-35 dollars; product 1,959 -> 1,962k, tests 2,087 -> 2,034k |
| 1a | Distribution, the release path: `release.sh` without its test re-run or green-at-HEAD rule, one hosted run, the pack; done test: thirty minutes from fixes in hand to a candidate installed on the maintainer's workstation; the outside review | 1.6 h (pass 1.1, gate and landing 0.5); done test 22.4 min by segments; about $23 all-in; distribution 215/295 -> 213/298k |
| 1b | Distribution, install, update and launch (D5) | 10.4 h wall in six runs (the pass 2.9 h; five fix rounds after two outside reviews 7.2 h); about $157 for the pass's agent; distribution 214/298 -> 221/252k, twice 30 -> 56 (one function per system); `install.sh` 2,053 -> 216 lines, `install.ps1` 975 -> 215 |
| 3 | Rows, with work-state and how a row's state is shown | 4.2 h wall in two runs (the pass 3.7 h, its scan follow-up 0.5 h); about $78 for the pass's agent; rows 150/163 -> 162/182k (work-state moved in), messaging 117/285 -> 109/267k |
| 4 | Messaging (D1) | seven agent rounds: the pass 4.8 h (stopped at its boundary), then six short fixes of 1 to 45 min; about $93 for the agents; messaging 109/267 -> 94/124k, twice 20 -> 45 (the shell door's wrappers and generic names, two real pairs queued); comm shell 6,072 -> 2,571 lines, its shell tests 14,272 -> 3,850; about 160k tokens deleted, not D1's 300k (the PowerShell copies were already gone); the local gate 12 -> 6.6 min |
| CI | Distribution's CI: the hosted run at each landing about seven minutes and the local gate near five; the slow proofs to a release-gate run made once per release | eight short agent rounds, about 30 agent minutes in all; the rest was hosted runs (nine per-landing, five release-gate) and waits; about $13 for the agents; the per-landing run 48 -> 7.2 min wall measured alone (longest job 6.9 min), the release-gate run 21.5 min; the local gate 12 min, of which the bash 3.2 suites, which messaging deletes, are the wall; since 2026-10-22 the Julia package jobs install the preview tools (ghostscript, poppler-utils, ffmpeg) from a cache keyed by the runner image and the package list, after the Ubuntu mirror stalled five landing runs in one day: a hit installs in under 10 s and fetches nothing; a branch's cache is invisible to main, so main fills its own on its first run per runner image, which reads the mirror once, and on that miss a mirror that has not delivered within 140 s is replaced once by archive.ubuntu.com (proven by a forced run) |
| 5a | Platform and wire: their contracts; platform its own crate out of `sot-log`, its copies folded | 1.2 h wall in three agent rounds (the pass 25 min to a gate-ready head, the review round 6 min after an outside review, a landing fix 8 min), about 40 agent minutes; about $15 for the agent; platform 83/65/47/8 -> 79/80/48/0 (tests rose with the shared test helpers moved in; twice rose by one, generic names such as `context`), wire 42/14/3/2 -> 42/15/3/2; three hosted runs, the landing one 7.9 min |
| 5b-1 | Containment carved out of lifecycle into its own crate; lifecycle's contract (5b split by the load rule: 211k of code and tests) | 1.0 h wall in two agent rounds (the pass 23 min to a gate-ready head, the review round 5 min after an outside review), about 30 agent minutes; about $11 for the agent; lifecycle 42/67/39/15 -> 22/44/21/14, containment (new) 23/21/22/3; the landing run 12.2 min |
| 5b-2 | Topology: its contract; its own crate out of `rust/protocol`, which ends wire's edge to `sot-log` | 1.0 h wall in two agent rounds (the pass 21 min to a gate-ready head, the review round 5 min after an outside review), about 28 agent minutes; about $9 for the agent; seven defects fixed red first (unserialized `topology.set`, a sync that could overwrite a newer hub edit, three unchecked names reaching ssh or a socket path, a monitor label repeated across headers, a refused edit swallowing a hand edit); topology 50/52/35/26 -> 52/55/35/23, wire 42/15/3/2 -> 41/15/3/1; the landing run 6.9 min |
| 5c | Server: its contract; the op table into the binary, every service a handler with an explicit context | 0.9 h wall in two agent rounds (the pass 22 min to a gate-ready head, the review round 7 min after an outside review), about 29 agent minutes; about $7 for the agent; the op table was already one table and handlers already took explicit arguments, so the cut was the shared reply helpers and byte pump moved to wire, the server's submodules made private, pages and the updater given a closure instead of the roster; queue item 21 fixed on the real start path and the reaper fixed under event load, both red first; server 54/119/15/44 -> 52/118/14/45, wire 41/15/3/1 -> 43/17/4/1; the landing run 9.3 min |
| 6 | Capsule (D2), in passes from the plan: 6a voyage out, 6b one process per row, 6c-1 the row socket in four landings (a1 the socket served beside the old attach lane, a2 the window, wake, topology and bridge switched with the one protocol raise and the single dial, b the daemon's calls on the socket and the old lanes out, c rows on the socket in three: c1 rows read runs and the fence file, c2 the voyage folder out, c3 in two: c3a the watch served and the wake's debt per run, c3b the daemon on the watch, the adopted-row exit and run identity), 6c-2 in two landings (a the 0.7.0 retire of 0.6 rows and the launch's two dead flags, b the dormant drawer, rows' drawer arm, messaging's voyage handle form and the false lane prose), 6d the transport home, the capsule parser's dead flags and the contract | 6a: 1.4 h wall (07:43 to 09:10) in four agent rounds (the pass 34 min to a gate-ready head; one review round 8 min; two landing fixes, a test-only re-export the normal build could not see and two screen tests that read only the visible screen on Windows), about 45 agent minutes; about $35 for the agent; capsule 410/403/143/3 -> 341/345/135/3 (69k product and 58k tests deleted); the landing run 6.9 min; 6b stopped at its 45-minute line at 10:10 (49 min, 8 of the rows suite red: a plan gap at the rows boundary, not size), its capsule half kept on its branch; the amendment 7 min, $1.19; 6b-0 (the rows suite reads only the surface that survives 6b, no product code) 2.3 h wall (10:27 to 12:47) in two agent rounds (the pass 16 min to a gate-ready head; one review round 18 min after an outside review that found four tests that would still break on 6b and a pid-reuse race in the new kills, which now go through a pidfd), about 38 agent minutes; about $8 for the agent; rows 162/182/40/45 -> 162/181/40/45, capsule 341/345 -> 341/346; the wall was mostly hosted runs queued behind two fixes on main; the landing run 9.0 min; 6b (one process per row) landed 17:11: the first run stopped at its 45-minute line (50 min, about $14) on five design gaps found after the plan, an 18-minute read: the watchdog's restart budget (the deleted anti-flap counter had been what turned an unlaunchable agent terminal), the rows integration suite left out of the load (it read the deleted internals), the journal's barrier at end_run admission (an acknowledged end could resume as a new run), the lane-error arms (a fatal attach transport rested ended_no_respawn; a terminal supervisor left its agent running) and the macOS hangup limit; the amendment 7 min ($1.19), 6b-0 ($8), then the relaunch 3.5 h wall in four agent rounds (the pass, three rounds after the gate and an outside review with four blockers, all fixed red first) and three landing fixes (the budget tests' backoffs behind a test seam; a macOS test's flag and its private run dir), about $31 for the agent; capsule 341/346/135/3 -> 273/315/130/3 (68k product and 31k tests deleted), rows 162/181/40/45 -> 163/183/42/45; the day went to 6b; 6c-1 was then checked against the code by a planner (11 min, about $2), which found it at about 540k counted whole, not the plan's share of 160k, and split it in four landings; 6c-1a1 (the row socket beside the old attach lane, additive) landed 19:23: 1.9 h wall (17:30 to 19:23) in two agent rounds (the pass 43 min to a gate-ready head, inside its clocks; one review round 15 min after an outside review with two blockers, a request queue a client could fill without bound and an eight-connection bound that freed slots before their threads ended, and seven fixes, all red first) and one landing fix by hand (the Windows pipe test opened a busy instance without retrying, as the product's client does), about 58 agent minutes; about $13 for the agent; capsule 273/315/130/3 -> 287/324/141/7 (twice up 11 while the old lane and the socket both stand; cross up 4 with the new edge to wire), wire 43/17/4/1 -> 43/18/4/1; the landing runs 7.8 min (Rust) and 3.9 min (CI); main's run after it found one more test race (a joined thread the kernel had not yet reaped, counted right after shutdown), fixed by reading the count until the reap, within 1 s; 6c-1a2 (the switch: every viewer on the row socket, protocol 4, one login per remote attach) landed 22:02: 2.6 h wall (19:25 to 22:02) in two agent rounds (the pass 74 min, 29 past its clock, with three local gates of its own; one review round 32 min after an outside review with two blockers, a terminal reply still written on the run's loop and queued input that could reach a replacement run, all fixed red first; two decisions taken there with the captain: a slow viewer is resynced with a fresh screen, never cut, and a row socket that cannot be bound exits 75 into rows' budget) and one landing fix found by a diagnosis (19 min, about $2.50): under a flood every resync's screen was kept as an answer, 64 of them cut the window, and the first Ctrl-C never reached the agent, which the test's retyped Ctrl-C had hidden; about 106 agent minutes, an hour of it waiting in the foreground on test runs; about $52 for the agent; capsule 287/324/141/7 -> 251/288/145/7, topology 52/55/36/23 -> 51/51/34/23, rows 163/184 -> 162/183; the old attach lane's server is left for its own landing; 6c-1a3 (the old attach lane out) landed 23:11: 1.0 h wall (22:07 to 23:11) in two agent rounds (the pass 31 min to a gate-ready head, inside its clocks; one review round 7 min after an outside review with no blocker: a row listener that died left the agent unreachable, an end left queued input to time out, and a Windows fidelity test deleted without its replacement, all fixed red first), about 38 agent minutes; about $14 for the agent; 61 files, 11k lines deleted; capsule 251/288/145/7 -> 198/225/141/7; 6c-1b was then checked against the code by a planner (11 min) and split in two (one pass loaded about 221k), and it found a trap the old plan missed (rows' phase cell orders on the voyage, so feeding it the run would latch a resting row after a reset; the voyage stays in status until 6c-1c); 6c-1b1 (management on the row socket) landed 01:13: 1.6 h wall (23:27 to 01:13) in two agent rounds (the pass 56 min, 11 past its clock: the brief named one test that read the old leg number and there were thirteen, plus four direct end calls that now pass the run; one review round 12 min after an outside review with two blockers, a Windows stop a silent peer could hang and a listener lost while the row rests that stranded the supervisor holding its fence, and the brief's own decision that a lost reply reads status, never built; all fixed red first), about 68 agent minutes, 45 of them waiting on test runs; about $17 for the agent and $2.60 for the planner; capsule 198/225/141/7 -> 189/227/142/7; 6c-1b2 (the lane remnants out) landed 02:13: 1.0 h wall (01:14 to 02:13) in two agent rounds (the pass 21 min, inside its clocks; one review round 3 min after an outside review with no blocker, which asked for a cancellation test that cannot pass through the row's own timeout, the malformed-wire exchange tests ported to the row's hello, and records that named deleted files) and one gate re-run (the agent built test programs in its gate's target folder while the gate ran, relinking the daemon under a comm test: GATE-TARGET-SHARED again) and one landing fix by hand (a join-deadline test it had moved from Windows to every system needed a 100 ms sleep inside 150 ms and missed on macOS; it now lets the shared deadline pass and requires an immediate refusal), about 24 agent minutes; about $15 for the agent; capsule 189/227/142/7 -> 118/140/99/7, the night's largest cut; six tests of platform's isolated-test harness went with the socket suite and are queued to platform; 6c-1c was then checked against the code by a planner (5 min, about $1), which found it at about 250k and split it in three, and found this series' brief gaps: the reauth restart file that reads the voyage was missing from the plan, and 31 test files read the voyage, not ten; 6c-1c1 (rows read runs and the fence file) landed 03:51: 1.5 h wall (02:21 to 03:51) in three agent rounds (the pass 42 min to a gate-ready head, inside its clocks, with the first-start restart defect closed by the fence read alone; one review round 4 min after an outside review with two blockers, an absence check that created the start marker so a never-started row ended at a close would resume at the next boot, and a lost pointer that resurrected a requested end, both fixed red first; a 6-min follow-up after the architect found the second fix still resurrected the end at a second restart) and one landing fix by hand (two sign-in poll tests asserted exact counts a whole-second clock cannot promise and went red once each under the gate's load), about 53 agent minutes, 36 of them waiting on test runs; about $13 for the agent; rows 162/183/43/46 -> 162/183/43/44, capsule 118/140/99/7 -> 118/142/99/7; the branch's hosted runs 7.9 and 8.7 min; 6c-1c2 was checked against the code again by a planner (14 min, about $4), which found five traps in its old section, the record of why the check earns its ten minutes: deleting the voyage folder's mkdir would have broken every Windows start (the only thing that made the state folder there), the run's lock was the volume proof's caller, an answered reset could be undone by a kill before the next run, and two tests rode the old folder; 6c-1c2 (the voyage folder out) landed 05:33: 1.4 h wall (04:10 to 05:33) in two agent rounds (the pass 49 min to a gate-ready head, 4 past its clock; one review round 8 min after an outside review with three blockers, all fixed red first: an end admitted after the agent ended by itself was answered `ended` unrecorded, so a restart ran the agent again; a reset whose record write failed ran on into a new run; a reset published by a deletion Windows cannot flush, now by a durable write), about 58 agent minutes, 30 of them waiting on test runs; about $16 for the agent; capsule 118/142/99/7 -> 116/141/96/7, rows 162/183 -> 162/182; two hosted reds were the runners' (a Windows shard cancelled at its bound after a 4-min Julia unpack, a macOS name lookup failure), the second re-run green; 6c-1c3 was checked again by a planner (20 min, about $6), which found it at about 195k and split it in two, corrected two premises (a run's identity cleared at the watch's end would count every exit never-ready; the observer is not the cell's one writer) and closed eight traps (among them an exit frame the server's own shutdown dropped, and an announcement under the supervisor's lock that deadlocked); 6c-1c3a (the watch served, the wake's Enter per run) landed 09:07: 1.0 h wall (08:08 to 09:07) in two agent rounds (the pass 21 min to a gate-ready head; one review round 10 min after an outside review with three blockers, all fixed red first except one regression test the old code also passed: each change was announced by rereading the state, so a quick end lost its `ending` report, now recorded under the lock and told in order; a wake's Enter could land in a run that replaced the one it checked, now input names its run and the row refuses another; a watch admitted during the exit got no exit code) and one hosted red outside the pass (a platform test bounded a panic's settling at 5 s and a Windows runner's backtrace print took 9.7 s; its bound is now 20 s against a 60 s deadline), about 32 agent minutes, 15 of them waiting on test runs; about $8 for the agent; capsule 116/141/96/7 -> 120/147/100/7, messaging 95/125 -> 95/126; the branch's hosted run 8.4 min; the row then moved to a second account at the first's weekly cap, on the maintainer's direction; 6c-1c3b was checked again by a planner (16 min, about $5), which closed three traps the first half made (a restart that raced the exiting supervisor's fence, a Windows row read stopped while its supervisor ran, a Windows exit 69 read stopped); 6c-1c3b (the daemon on the watch) landed 11:58: 1.4 h wall (10:35 to 11:58) in two agent rounds (the pass 30 min to a gate-ready head; one review round 15 min after an outside review with two blockers sharing one cause, an exit not bound to the supervisor that made it, so an old exit 69 could latch a healthy replacement terminal and an exit already restarted could be restarted again, now every outcome carries the row's spawn generation and is acted on only at it), and three fixes outside the pass (a wake test counted both daemons' boot looks, which the 2 s ready made two; a containment test read a dead process's pid reused by a thread as an error; the wake shard ran past its 5-minute bound with every test passing and three tests moved to wake3); the red commits were not run, their tests red by reading and compilation; about 48 agent minutes, 20 of them waiting on test runs; about $15 for the agent; rows 162/182/43/44 -> 164/187/43/44, capsule 120/147 -> 120/148; the branch's hosted run 7.6 min; 6c-1 is complete; 6c-2 was checked against the code by a planner (32 min, about $14), which found it at about 350k and split it in two, and found five traps: a 0.6 stop ends only the supervisor, so a retire that only stopped it would start a second agent beside the old one, both holding the row's mail handle; 0.6.6 records a person's end in its journal, not in an `ended` file; the start sweep never looks inside a registered row's folder; the old supervisor journals the retire's own end; a Cleanup boot ends rows without resuming them; the captain took the cut line at once (the parser's dead flags to 6d, about 228k to 184k) and had boot retire every 0.6 row at once rather than four at a time, so twenty rows cost the slowest one; 6c-2a (the 0.6 rows retired) landed 07:59: 1.2 h wall (06:49 to 07:59) in two agent rounds (the pass 35 min to a gate-ready head, inside its clocks; one review round 8 min after an outside review with three blockers: a retry after a daemon's death skipped the row's Linux scopes, a person's end seen only on the live old supervisor was lost if the daemon died after its stop, and a macOS kill by process number, platform's stated residual, now named in rows' contract; and five more: malformed journal entries read as no end, the retire's own end read as the person's on a retry, the day-later sweep racing a retire, a start marker the end path could create, and tests at those boundaries), about 43 agent minutes; about $14 for the agent; rows 164/187/43/44 -> 174/198/57/45 (twice up 14 with the retire's frame and lane names, deleted with it after 0.7.0), capsule 120/148/100/7 -> 120/148/101/7; the branch's hosted runs 7.75 and 7.5 min; 6c-2b (the voyage era's last arms out: the window's dormant attach-only drawer, rows' drawer arm and messaging's voyage handle form) landed 08:31: 0.5 h wall (08:01 to 08:31) in two agent rounds (the pass 9 min to a gate-ready head, both red tests red by behavior; one round of a minute after an outside review with no blocker, whose findings were a contract sentence that promised more than the comm commands do, since a 0.6 session's send and poll fail with exit 1 and its identity lookup may still answer its own old name, and leftover drawer comments), about 11 agent minutes; about $3 for the agent; 361 lines deleted and 78 added; rows 174/198/57/45 -> 173/199/57/45, fe-ui 390/183/69/30 -> 388/183/69/29, messaging 95/126 -> 95/127; the branch's hosted runs 7.5 and 8.3 min; 6c-2 is complete; 6d was checked against the code by a planner (29 min, about $10), which found the crate rename alone writes 204 files, about 860k by the load rule, not the plan's 110k, and split 6d in three landings (the homes, the name, the contract); the captain took its decisions: a scripted rename counts by its reviewed diff, a pass loads only the contracts it touches (the full base measured about 102k, not 60k), and one build-only release-workflow run proves the rename before a tag; 6d-1 (the homes: the local connection client, the shared test support and the log masking to platform; the capsule's two dead flags out) landed 10:08: 1.1 h wall (09:03 to 10:08) in two agent rounds (the pass 33 min to a gate-ready head; one round of 3 min after an outside review whose blocker was the source-text half of the new dependency test, against the rule that no test proves code by scanning its text: it went, and the dependency graph read through cargo stays as a guard; three of platform's new promises were narrowed to what holds on Windows and macOS) and one landing fix by hand (the hosted run's catch-all test group excludes platform's package and could not build the three tests that moved there; they are named in platform's group, queued SHARDS-REST-EXCLUDE), about 36 agent minutes; about $13 for the agent; platform 80/79/52/0 -> 100/89/54/0, capsule 120/148/101/7 -> 98/138/96/9; the branch's hosted run 9.4 min; 6d-2 (the name: the crate `sot-log` is `sot-capsule` in `rust/capsule/`, the fence module out of the old journal, the build stamp renamed, and the throttled relay's half-close fixed, queue item LANE-BRIDGE-RELAY-HALF-CLOSE) landed 11:32: 1.4 h wall (10:10 to 11:32) in two agent rounds (the pass 35 min to a gate-ready head, the rename a scripted map whose diff was reviewed, 230 files, the lock file changing names only; one round of about 10 min after an outside review that found no stale name in the workflows, shards, release and pack scripts, gates or installer, and asked for two guards that proved less than their names and records the map missed), about 45 agent minutes; about $11 for the agent; the release workflow ran once on the branch, build-only (its draft job skipped), with all 22 jobs green, the only proof of the renamed release build before a tag; capsule 98/139/96/9 -> 98/141/96/9, everything else unchanged; the branch's hosted runs 8.0 and 8.9 min; 6d-3 (the capsule's contract, 13 guarantees each with its test) landed 15:09: 0.9 h wall (14:13 to 15:09) in two agent rounds (the pass 14 min to a gate-ready head, with four new guards each shown red against its code; one round, the first run as a Codex job on the maintainer's word that agent work moves to Codex, 8 min, after an outside review whose findings were promises stated beyond the code: degraded starts, a Windows writer with no five-second cut, the alternate screen, timing totals that were component budgets, a derived ready an end can pass; the Codex job's sandbox could not reach the build host or finish its last commit, so the architect committed and gated), a hosted Windows red that was the new guard discarding saved history, fixed in the test; about $7 for the Claude agent; capsule 98/141/96/9 -> 98/144/96/9; the branch's hosted runs 7.5 and 7.4 min; the capsule series (D2) is complete |
| 7 | Frontend: State apart first, one short pass per cluster (the row record, focus and prompt, preview requests, the REPL and agent pane), each moving its fields into a type with private fields; then the five crate cuts (D4) as moves: app and render, chrome and input, navigation and session, agent pane and drawer, preview and control | planned 2026-10-25 by a Codex planner (18 min) against the code: State has 236 fields extended in 75 files, so 39 landings (31 owner passes, two preparations for an fe-net crate and the lease client, six crate moves, fe-net among them), 31 to 52 session hours, each pass near 180k; the plan is `dev/output/reorg/passes/7-frontend-plan.md` (local); 7a (`RowDirectory`: the row listings and canonical-id translation, private) landed 03:45: about 1.1 h wall (02:44 to 03:45), every agent on Codex (the implementer 16 min, a test compile fix, one review round 8 min after an outside review that said LAND with three notes: a kept-default control weaker than the charter, translation over every listed host named and pinned, and a helper queued to the result-ledger pass); the five owner tests each shown red by a deliberate wrong owner and green restored; fe-ui 388/183/69/29 -> 389/185/70/29; the branch's hosted run 8 min; 7b (`RowPresentation`: each row's label, root, work state, previous state, flash start, strip order and default slug, private, returning effects; the REPL's lifecycle and the declared-session memory left for their own passes, which would have taken it to about 195k) landed 05:43: about 1.7 h wall (04:00 to 05:43), a Codex planner check (15 min) wrote its brief at 184.8k, then the implementer 17 min, one review round 9 min after an outside review that found two tests weakened in the move (rank before time across tiers, cycling direction) and a flash start sampled once before projection, all restored; the 22 owner tests each shown red by a deliberate wrong owner Codex wrote and green restored; fe-ui 389/185/70/29 -> 387/187/76/29 (twice up 6: three `State` wrappers that keep the owner's method names until the application pass, and generic names such as `refresh`); the branch's hosted runs 9 min (Rust) and 12.5 min (CI); 7c (`ResultLedger`: the pending results, their result and attempt serials and the reveal, private, returning effects; the helper that cloned every pending id deleted, queued by 7a's review) landed 06:11: about 1.1 h wall (05:08 to 06:11), a Codex planner check (14 min, 184.8k), the implementer 18 min, which counted its own load at about 200.6k, over the 185k line, from broad searches that opened files beyond the manifest (the next briefs name the whole read set); one review round 4 min after an outside review that found two transition checks masked by the next step and a tuple to delete; the eleven ledger tests each shown red by a deliberate wrong owner and green restored; fe-ui 387/187/76/29 -> 388/192/78/29; the branch's hosted runs 11 min (Rust) and 19 min (CI); 7d (`AgentPane`: the agent pane's target row and attachment, terminal size, selection and drag, attach episode with its clocks and warnings, warm clients, held screen, feed, dial errors and discarded input, private, returning effects) landed 07:28: about 1.5 h wall (05:57 to 07:28), a Codex planner check (16 min, 183.2k), the implementer 35 min (about 180k by its count), a test expectation fixed (the held screen keeps its text; only the clipboard trims), one review round 12 min after an outside review that found an eviction test weakened, wheel presence left only to a release-gate fixture (now also a unit test through a narrow context port, so it runs each landing) and the attach log moved after the client stamp (restored), and a focus scan's false positive on the new test fixed in the test; the 20 owner tests each shown red by a deliberate wrong owner and green restored; fe-ui 388/192/78/29 -> 386/198/91/29 (twice up 13: the pane owner's methods keep the names of the `State` wrappers that call them, until the application pass); the branch's hosted runs 11 min (Rust) and 3 min (CI). Native evidence: the result fixtures and pane timing run only in release-gate.yml, never in a landing run, so 7a to 7d landed with it owed; it is in release-gate run 40197701006 on main at 711d83d4f (native minimized window with the result fixtures, pane timing and window close, green on Windows and macOS); from then on one run after every third pass 7 landing and before any landing on unproven pane, result or rendering owners (the captain, 2026-10-25), each landing naming its run; 7e (`ReplModel`: the REPL's rows, eval routing, log, input, run-file status, interrupt, scroll, pkg mode, history and the lifecycle 7b left, private, returning effects; its presentation left for 7f) landed 08:02: about 1.4 h wall (06:41 to 08:02), a Codex planner check (16 min, 184.2k), the implementer 18 min (184.1k by its count), one review round 6 min after an outside review that found a delayed demo eval resetting the scroll, run announcements tested around their frame, and diagnostics lost in the move, all restored; the 20 owner tests each shown red by a deliberate wrong owner and green restored; fe-ui 386/198/91/29 -> 384/205/94/29; the branch's hosted runs 9 min (Rust) and 4 min (CI); native evidence in release-gate run 40204152703 (on 7f's branch, carrying 7e); 7f (`ReplPresentation`: the REPL's images, image slots, scrollback pixels, visible window and build anchor, private, returning effects; one named defect fixed, P7f-image-alias: two rows with equal eval and frame ids no longer paint each other's image) landed 09:07: about 1.6 h wall (07:28 to 09:07), a Codex planner check (13 min, 180.45k, found the plan's 120-150k reservation too small), the implementer 30 min, a fixture fix (a wire field misspelled in a test), one review round 6 min after an outside review that asked for its own native evidence and for two image-cache rules a test could tell apart; the 30 tests each shown red by a deliberate wrong owner and green restored; fe-ui 384/205/94/29 -> 384/211/100/29; the branch's hosted runs 9 min (Rust) and 10 min (CI); native evidence in release-gate run 40204152703 (minimized window, pane timing and window close green on Windows and macOS); 7g (`FocusPrompts`: focus, the nav prompt, scale entry's prior focus, relaunch and the quit hint, private; the two focus source scans replaced by behavior tests and their file deleted; focus changes still leave the quit dialog open) landed 11:10: about 2.6 h wall (08:33 to 11:10; it waited behind the publish guard's fix), a Codex planner check (13 min, 180.4k), the implementer 24 min (185.0k by its count), one review round 4 min after an outside review that found two log events moved to a new target, the hint's clock sampled before its text, a test bypassing the owner's admission and a lost backslash case, all restored, and three dead pieces deleted; the 21 tests each shown red by a deliberate wrong owner and green restored; fe-ui 384/211/100/29 -> 384/215/105/29; the branch's hosted runs 17 min (Rust) and 7 min (CI); native evidence in release-gate run 40219701337 on main at 9cba599d1 (minimized window, pane timing and window close green on Windows and macOS); 7h (`LayoutHelp`: the drawer's tenant, maximize, wide preview, Help with its origin and peek, and the two pending Help starts, private, returning effects) landed 15:12: about 3.4 h wall (11:48 to 15:12), a Codex planner check (17 min, 183.9k), the implementer 56 min, three fix rounds of a few minutes (a moved log line that tracing 0.1.44 cannot parse with a dotted field after a target, now in its braced form; two tests that probed the peek's fade a nanosecond before its end, where the f32 opacity is already zero, as before the move), one review round 5 min after an outside review that found a vacuous selection reset, pane widths left unasserted and three always-empty effects (deleted), and asked for the pass's own native evidence; the 22 tests each shown red by a deliberate wrong owner and green restored; fe-ui 384/215/105/29 -> 386/223/121/29 (twice up 16: four effect ports counted at their traits and at `State`'s impls, owner methods that keep the `State` wrappers' names, generic names such as `query`); the branch's hosted runs 10 min (Rust) and 3 min (CI); native evidence in release-gate run 40227928042 on the branch at cf72d3472 (minimized window, pane timing and window close green on Windows and macOS); replanned 2026-10-26 as whole-window work (`dev/output/reorg/passes/7-whole-window-plan.md`, local), on the maintainer's word that no code change takes an hour: the per-cluster passes re-paid 100 to 200k of understanding three times each (planner, implementer, reviewer) and carried red-first tests and mutation sets for behavior-preserving moves; now one Opus agent with a 1M context loads the window's UI whole once (about 600k) and is continued across landings, a move is proved by the build and the existing suite, the native window run comes once per batch, and the crate moves are deferred; each landing records its change and its launch to main, over 30 minutes a failure with its cause; landing 1 (`PreviewRequests` whole, 7i-A's stage reused) change 20 minutes with the agent's first load, launch to main 38 (13:04 to 13:42; missed: the gates 8 and the hosted Rust run 12 after the head); landings 2 to 5 as one batch (`InstalledPreviewSource`, `ParkedViews`, `SelectedRow` with the picker's fields private), changes 12, 6, 7 and 6, main at 14:07, 35 after the batch's head (missed: the hosted Rust run 15, a publish-guard job that builds bash 3.2 from a live GNU download, red once and green on rerun, and the push of main through the guard 5): the twelve-owner milestone, native run 40392914124 on main; landings 6 to 11 as one batch (`NavCursor`, `TreeView`, `Navigation`, `RevealWalk`, `FileOps`, `DriftCheck`), changes 5, 6, 6, 5, 5 and 6, main at 14:26, the local gate passed at 14:15, the first batch landed under the maintainer's rule that hosted runs test main after the merge; the push of main takes about 3 minutes because the guard scans each new snapshot whole (a merge commit is one: 2,678 files, 215 s measured, three or four process starts per path and blob), which the guard's speed landing cuts to a fixed number of processes per push; landings 12 to 16 as one batch (`Editor`, `ConceptSlot`, `ShapedPreview`, `RasterView`, `PageView` with `FigureOverlays`), changes 14, 8, 15, 14 and 10, head 14:19, main 14:42 (the gate 12 and the push 3 after the head); landings 17 to 22 as one batch (`FigureStore`, `MarkdownMedia`, `ControlChannel`, `TerminalDrawer`, `StripMotion`, `NavSpill`), changes 7, 12, 5, 8, 6 and 6, head 14:36, main about 14:58 (the gate 15, waiting for the gate to free, and the push); the batches' native run is the milestone's, 40392914124 on main a45168983, green on Windows and macOS; held by the agent for later: the Monitor tenant (its native fixture) and the host view and page proxy (waiting on the one-login link's interface); landings 23 to 27 as one batch (`StatusLine`, `BatteryGauge`, `Pointer`, then two fixes of landings already on main, fixed forward: five logs moved in 12 and 15 had changed their target and keep it again, and eight owners that shared a module with `impl State`, so that their privacy was convention, live in their own modules, which exposed two reads past an owner), changes 14, 5, 5, 4 and 15, head 14:57, main 15:14; landings 28 to 30 as one batch (`ProxyArms`, `ActiveLink` with `HelloRefusals`, the installed source's markdown origin stated as kept, from the only review finding), changes 10, 8 and 2, head 15:06, main 15:30; `State` has 104 fields left of 236; the Monitor tenant then went ahead with its native fixture moved to the owner's operations, the host view (`conns`, `hosts`) waits for the link, and render resources take one lifetime owner whose drawing stages are its operations; from here each merge to main is recorded as one entry, the sum of its changes and its push to main (the captain, 2026-10-26); the merge of landings 31 to 37 (`MonitorPane` with its native fixture through the owner, render resources as three stage owners `Gpu`, `Canvas` and `Brushes` that drop in the original order, `StartupScript`, `CaptureRun`, `FramePacer`): changes 74 minutes in all, the gate 12 and the push about 3; `State` has 64 fields left of 236 (the host view's `conns` and `hosts` wait for the link; the application's own fields, the exit flow and configuration remain) |
| 8 | Sidecars (D3): 8a every child but the REPL, 8b the REPL and the pages channel | 8a: 2.6 h wall (08:49 to 11:25) in three agent rounds (the pass 28 min to a gate-ready head; one review round 20 min after an outside review that found two real defects, a workspace root interpolated into the kernel's Julia source and a line break splitting a Pluto command, both fixed red first, with the contract narrowed to the code; a 2-min tidy-up) and one landing fix (a test stand-in that read macOS's padded `wc` count), about 46 agent minutes; about $10 for the agent; sidecars 106/116/45/37 -> 106/120/45/37; twelve mechanism items queued; most of the wall was waits: a false local red from two gates sharing one build folder (queued GATE-TARGET-SHARED), and a hosted red in a capsule test race, fixed on main first by its own pass (c7c3d578b, 8 min, $0.33); three hosted runs, the landing one 6.9 min; 8b: 1.5 h wall (14:10 to 15:41) in two agent rounds (the pass 36 min to a gated head, with the port channel built and the REPL's guarantees settled; one review round 13 min after an outside review that found a blocked stdin write hiding a child's death and its grant, fixed red first, with two small fixes red first and the rest narrowed), about 66 agent minutes; about $9 for the agent; sidecars 106/120/45/37 -> 108/123/46/36, pages 36/48/11/27 -> 37/49/12/27; seven mechanism items queued; gates on the second gate host; two hosted rounds |
| 9 | Pages and files | |
| 10 | Agents: 10a the contract, the launch recipe, and the skills and work-state hooks only where a row is; 10b the launchers and the row CLIs | 10a: 2.3 h wall (15:48 to 18:06) in three agent rounds (the pass 20 min to a gate-ready head; one review round 13 min after an outside review that found four blockers, all fixed red first: a person's own skills removed by name at the first install, a linked skills folder followed, hooks removed by matching text, and sessions outside a row losing the mail check and the subagent guard; a 5-min round for the maintainer's decision that the four onboarding skills stay global) and two fixes by hand (a test's row id minted twice within one clock second, queued ROW-ID-MINT; two layer tests that asserted Unix paths on Windows), about 38 agent minutes; about $18 for the agent; agents 137/76/11/10 -> 139/78/11/10, distribution 221/254/60/23 -> 224/257/60/23; the landing runs 7.3 min (Rust) and 6 min (CI, its Julia package job re-run once after a package mirror stalled twice); a Windows red in the work-state tests was main's (a test fixture let its lock go before restoring the environment), found by a diagnosis, fixed on main (a5c724779); 10b (the launchers and the row CLIs) landed 19:56: 1.2 h wall (18:47 to 19:56) in two agent rounds (the pass 23 min to a gate-ready head; one review round 8 min after an outside review whose blocker was a guarantee promising more than agents owns: the work-state hooks and the Windows launcher's stop helper still read daemon files, now named as exceptions and queued with their owners; the rest narrowed or fixed red first; its first gate went red on one fixed sleep in a new test), about 31 agent minutes; about $12 for the agent; three tools that opened daemon files now ask the daemon; agents 139/78/11/10 -> 140/86/11/10; the landing runs 8.3 min (Rust) and 5.7 min (CI) |
| PG | Distribution: the private-name publish guard moves into the repository and the side repository retires; A the guard and clone enrollment, B the installer | A landed 23:32: 3.0 h wall (20:30 to 23:32), every agent on Codex (the maintainer's order): the planner check 24 min, which found 236k and split it, and found that the installer already ran `git worktree prune`, removed as its own commit; the implementer 30 min, then two test fixes, one review round (four blockers: a library that could not load let a push pass, inherited git selectors could enroll another clone, a UTF-16 list matched nothing, a vanished list could print its path) and four Windows rounds, all test assumptions of POSIX on Git Bash (path forms, permissions) fixed as one class or skipped there with the limit stated; a check against the real list by counts only caught that an ASCII-only rule would have refused it (its comments hold UTF-8), so the rule is UTF-8 without a byte-order mark; the CI job runs one suite per job, since Windows Git Bash took past ten minutes for all three; distribution 224/257 -> 227/275; B landed 07:07: 6.5 h wall (00:37 to 07:07), every agent on Codex: the implementer, three Windows rounds (a shared fallback pipe from a missing USERNAME, native paths, PowerShell's environment), a planner core review after the third, one review round after an outside review (the guard's children unbounded, the verdict silent on the guard), then landing fixes from the hosted runs: the first 30 s bound cut real Windows enrollments (now 60 s a Git read, 300 s the setup script), a diagnostic matrix showed the installer's process query takes about 26 s cold on a hosted Windows runner in any environment (speed, not the isolated profile), and the nine real-enrollment units and the install witness took minutes each there, so on the captain's word they run on Windows once per release, proven green before landing in release-gate run 40189400665 (units 31 min, witness 46.5 min); load 237k by the rule, 287k with the three hosted logs the Windows rounds read, over the 180k target and, with the logs, the 250k ceiling; queued: the installer-observation pass (a 0.7.0 tag blocker), one Windows shell-test harness, the setup script's Windows speed; distribution 227/275/58/23 -> 233/291/63/24 |
| 11 | Release gate: the full hosted matrix once, install on every box, the maintainer's use, the tag (0.7.0); the installers' remaining proof is here: an rc9.15 box's old prelude handing off to the first candidate on a backend-only host with glibc 2.31, and the maintainer's use on the maintainer's own boxes | |


# Moved from docs/package.md on 2026-11-06

The maintainer decided the package page holds only the current state (relayed 2026-11-06). What follows is the page's text as it stood, kept whole and unchanged: the draft contracts, the decisions, the integration-test assignment and the State section (the landing history). A landing's record goes here from now on, not to the package page.

## The draft contracts, as they stood

**platform.** The contract is settled (pass 5a): `rust/platform/CLAUDE.md`. Platform is the crate `sot-platform`,
which depends on nothing of ours, and every other crate depends on it. Guarantees, each with the limit the contract
states: a machine fact (state folder, config folder, host name) has one answer, and `host_name` errs, never guesses; a
publication is durable and never clobbers (the caller flushes its source); a lock is the kernel's; a held folder stays
while its maker lives; a descriptor is born close-on-exec (macOS under a birth lock); a local reply is trusted only
after the challenge; storage exhaustion is known by its native code; a volume is proved before a store opens on it; a
restart is paced; a directory pin opens only a directory, and private means private (both on Unix; on Windows each is
a stated gap); since 6d-1 a local connection is bounded, cancellable and reaches only this account (`transport::connect_own`
and the Unix socket and Windows pipe clients, moved from the capsule, with the Windows and macOS limits the contract
states), and a page secret or a Slack token is masked in the logs written through `RedactingWriter` (the daemon's and the window's).
It also holds the shared test support, under its `test-support` feature. Rests on: the OS. Owns no runtime state. Does not: start processes for anyone but the native launcher it
hands out.

**wire.** The contract is settled (pass 5a): `rust/protocol/CLAUDE.md`, the frames and payloads between our programs
(the lanes' frames are the capsule's, the sidecars' protocols the sidecars'). Guarantees: an envelope is at most 1 MiB
in every reader and writer; a blob is exactly its declared length, and the writer refuses a mismatch before a byte; a
payload grows only by defaulted fields, else the protocol integer rises and hello refuses the mismatch (the server's
check, tested there); a child's output is read by lines lossily, so no byte ends a reader; policy asks
`is_release_build`, never the version string; the shared grammars have one parser. Since pass 5c it also holds what the
services share for replies (`sot_protocol::reply`: the handler output, a bounded frame write, and `reject`, which is not
bounded) and the handoff byte pump (`sot_protocol::pipe`). Rests on: serde, the compiler and
platform. Owns: nothing at run time.

**topology.** The contract is settled (pass 5b-2): `rust/topology/CLAUDE.md`, the crate `sot-topology` (on wire,
platform and the capsule's lane client); the daemon's half stays in `sotd` until 5c's op table. Guarantees, each with
the limit the contract states: hosts.toml has one grammar and one search order, and its writers exclude one another
through one lock, so neither `topology.set` nor `sync` replaces a newer version; a name that reaches ssh from the Rust
tree is checked against `[a-z0-9][a-z0-9._-]*`, and no shell runs on this end; every ssh the Rust tree starts turns
sharing off (the shell bridge is a named exception); since 2026-10-26 the window reaches each other computer over one
login, its link, which carries its control connection, its pages and its rows as channels (two dial keys that name
one relay endpoint are two links, a stated limit), and one remote attach is one channel and no login; a stalled
channel never stops another (per-channel credit, opens taken in order); the link's end (a closed window, ssh's end,
the far input's end, or 90 s of silence) fails every channel and every dial in flight at once, ends every copy over
it whatever it is blocked on, and ends the far router with its input still open; a page's open and a lane dial are
bounded and typed; endpoints are derived by one function each; a unit sotd writes starts only where hosts.toml gives
it; every `systemctl` call has a wait budget; `sotd stdio-bridge` adds nothing to the stream unless its first frame
is `link.hello`, which makes it the far router of a window's link, each channel admitted by the daemon as its own
connection, so the router adds no path between accounts. Owns: the hub's
hosts.toml and the generated relay units. Does not: hold the window's or the daemon's connections (fe-net and the
daemon's link do).

**containment.** The contract is settled (pass 5b-1): `rust/containment/CLAUDE.md`, the crate `sot-containment`,
which depends on platform alone. Guarantees, each with the limit the contract states: a child started through `Signal`
is in its owner's kill domain (a process group on Unix, a job and a console group on Windows), and its tree is asked to
end when its owner lets go or the signal fires; the fire is permanent and a start racing it is never lost; a request is
checked and an observation fails closed; every wait is bounded on the OS clock, an output read included; on Linux the
guard subreaper drains the daemon's children within `DRAIN_BOUND` (the drain is bounded, not every death; what it
could not kill it logs). Starts are held by clippy's process-spawns group, with its named exceptions. Rests on:
platform (the descriptor sweep, the Windows job, the macOS birth lock) and the OS. Owns: the registry of contained
trees and the guard. Does not: decide when to end anything.

**lifecycle.** The contract is settled (pass 5b-1): `rust/backend/src/lifecycle/CLAUDE.md`, in the `sotd` binary.
Guarantees, each with the limit the contract states: a lease is granted only to a peer whose pid, creation time and
boot the OS reported at accept; `held.json` is the one record and a start's plan is a function of it and this boot
alone; only the last lease's departure decides, the latest intent winning until a `Close` commits; a close stops
accepting before it touches a row, ends rows only through rows' end API (a row not ended is counted), and ends within
`SHUTDOWN_BOUND` plus the terminal's fire and folder waits; every controlled end takes one terminal with fixed exit
codes (0, 1, 2, 75, 78, 101; INT and TERM by the signal). Rests on: containment, rows' end API, server's accept loop.
Owns: `held.json`, the leases, the terminal. Does not: end rows itself, contain a child.

**server.** The contract is settled (pass 5c): `rust/backend/src/server/CLAUDE.md`, in the `sotd` binary. Guarantees,
each with the limit the contract states: one daemon per state root while `run` runs; a start does not unlink a socket
a live daemon answers on (live means a reply within one deadline; a busy daemon is fenced by its state lock); a
connection of another account is dropped at accept before a byte is read; nothing is served before an accepted hello;
one writer per connection; a handler's failure is one frame for the ops that reach `finish_dispatch`; a peer that
cannot drain is dropped; a ping is answered whatever the role, and a silent pinger is reaped even under event load; an
op runs off the loop unless `INLINE` names it; an event reaches a connection as one frame, or is dropped when its bus
lags, and the connection is then told so by a `bus.lost` frame. Services reach the server only through their handler arguments: the compiler enforces the server's private
submodules, the rest is convention until the services are crates. Owns: the listener, the roster, the op table. Does
not: implement any op beyond hello, ping and the handoffs.

**rows.** The contract is settled (pass 3): `rust/backend/src/rows/CLAUDE.md`. Guarantees: a row's id survives every
daemon restart and every refresh of its label; a row's comm handle has one answer, `bound_handle`, by construction (the
declared handle is a cell private to `rows::handle`), and no two rows hold one; one guard per row; no second supervisor
over a live one (every start path reaches one launch, which takes the row's fence before it forks); no start begins
once the close has begun; a row's phase follows its current supervisor, ordered by its run (since 6c-1c1); since
6c-1c3b the daemon holds one watch per row, so an adopted supervisor whose agent exits is restarted within rows' one
budget with no selection, and every exit is bound to the spawn that made its supervisor; since 6c-2a a row a 0.6
release left is retired before it is started or ended (its old run ended before its old supervisor, its Linux scopes
ended, an end its person asked for kept, its old files moved aside and swept a day later), every such row at once at
boot; a folder
had a supervisor iff it holds the fence file, which nothing that only observes a row creates (Windows limit: the
supervisor takes it after its spawn); a row is reported ended only after a confirmed end or the destroy proof, and
lifecycle ends rows only through the end API (`rows::end`). Work-state is rows': one writer path (`sotd
work-state`, each write one step under the registry lock), two reader paths (`shown_of` for the window's
`workspace.list` and poll; `states` for pages, including sessions outside rows), and a row waiting on
its person reads red on every system. Rests on: capsule (supervisor, attach), agents (recipe), containment, platform
(fence). Owns: the registry, row tomls, state folders, work-state. Does not: run the agent's terminal (capsule), decide
when rows end (lifecycle asks), or read a screen for mail (messaging's wake). Its crate waits for agents, sidecars,
files, messaging and containment to be crates.

**capsule.** The contract is settled (pass 6d): `rust/capsule/CLAUDE.md`, the crate `sot-capsule`, which depends on
platform and wire alone. Guarantees, each with the limit and the test the contract names: one authority per state
folder (the fence); one process per row, and the agent dies with it (macOS: an agent that ignores SIGHUP can outlive a
killed supervisor); a row outlives its viewers and the daemon (unless a start degraded into the daemon's kill
domain); one socket per row, this account only, nothing before an admitted hello, the row number the one gate;
attach shows the screen at once, then every byte in order, and a viewer behind is resynced; one driver and eight
real connections; input written at most once into the run it names, or reported unknown; a restart shows the last
screen (not what only the alternate screen held); no disk write stops output; status, end, reset and stop are
bounded replies fenced by the run, and an end answered `ended` was recorded first; a watch tells recorded changes in
order and the exit code before a controlled exit; the exit code says how it ended (0, 69, 70, 75, 76); the
supervisor names its row in its argv. Rests on: platform (locks, durable publish, the local transport, process
birth), wire (frames), the OS pty or ConPTY. Does not: know about rows, mail or windows; rows owns the one restart
budget.

**messaging.** The contract is settled (pass 4, decision D1): `rust/backend/src/comm/CLAUDE.md`, written from decision
0031, which wins where they differ. Comm is one implementation, in `sotd`: the daemon runs it in process and every
session runs `sotd comm`, on any computer that shares a home with a daemon host; the commands sessions type
(`comm-send.sh`, `comm-poll.sh` and the rest) are thin wrappers that keep their words and exit codes. Guarantees: a
handle is derived, never chosen (the folder, the agent kind and the box; a row keeps its handle through the self file
the daemon pins), and has one inbox; a send ends in `filed` or `FAILED` and nothing else, `filed` only by the
appender after the line is on disk for a live handle, within 5 s or it fails, with no queue and no second route; only
poll moves a cursor; an idle row with mail is woken by its own daemon, which types one fixed line into a free prompt
and never into a dialog, a menu, a working session or a person's unsent text, and whose owed Enter belongs to the run
it was typed into (since 6c-1c3a); a busy session's Stop hook holds its
turn until it reads; users on one computer never see each other; a subagent, or an agent started inside a session,
has no mail identity; every registry write is one locked read-decide-write; comm reads its environment as a value it
is given, never the process's. The on-disk formats are 0.6.6's, so both versions share one comm folder. Rests on:
platform (locks), rows (the row's terminal and declared handle, for the wake), topology (the hub link). Owns:
`~/.sot-comm`, `sotd comm`, the wake. Does not: work-state (rows').

**agents.** The contract is settled (passes 10a and 10b): `agents/CLAUDE.md`, the launch recipe in
`rust/backend/src/agents/`, the agent layer the installer writes, and the shell tools (the launchers `ccb` and `ccx`,
the row CLIs, `sot-fe`, the GitHub sign-in). Guarantees, each with the limit the contract states: one recipe builds every Claude leg, and
every leg runs `--permission-mode auto`; a leg starts a fresh conversation unless a reauth or a person resumes one;
`claude` and `ccx` are found by absolute path, by one rule (Unix); a leg's environment is built in one place; an
account is a folder, discovered each time, and a named one never falls back to the default; folder trust is recorded
only under the declared prefix, and preparing it never stops a row; a Claude skill and a work-state hook exist only
where a leg of the recipe runs (the skills in a layer folder under the comm home, which the leg names with
`--add-dir`, the hooks in the leg's one `--settings`), except the four onboarding skills (`sot-install`, `sot-setup`,
`sot-statusline-setup`, `sot-gh-auth`) and the end-of-turn mail check and subagent guard, which stay global because
they serve before any row exists or every joined session; an install removes only exact copies of what an earlier
installer placed (a shipped version's hash, an exact hook command), never through a link; the shell tools reach the
daemon only through the wire, by an op over an endpoint or a `sotd` subcommand (the work-state hooks and the Windows
launcher's stop helper, which are not agents', still read daemon files and are queued with their owners); `ccb` carries
no recipe of its own and `ccx` builds Codex's argv; the tools run under bash 3.2 (Git Bash unproven); every call of
the sign-in has a total deadline; one list fixes where the tools install; no tool leaves a temporary file, within
messaging's signal limits; a skill body carries no `$` and a digit (a lint). That Claude Code loads an added folder's
skills is the maintainer's done test. Rests on: rows (the launch), messaging
(handle, the global hooks), distribution (the installer writes the layer). Owns: the launch recipe, the layer, the
launchers, the non-messaging skills, the row CLIs. Does not: run the agent's terminal, decide when a row starts or
ends, read or write mail, drive the window (fe-ui's control surface does).

**files.** Guarantees: node ids are root-relative with `/`; a mutation resolves inside the root or is refused; a write
whose version differs from disk is refused; delete is a trash; the watcher never watches the daemon's own trees nor
crosses a filesystem nor exceeds its budget. Rests on: containment (gio trash), sidecars (the kernel's previews).
Owns: `.concept/`, `.sot-trash/`, the watches. Does not: interpret file content.

**sidecars.** The contract is settled (passes 8a and 8b): `rust/backend/src/sidecars/CLAUDE.md`. The REPL announces
its browser ports through an injected capability whose receiver pages owns (`Allow` and `End` per owner and generation,
applied before the browser frame is forwarded, a stale generation refused), so sidecars names nothing in pages. To the
rest: per row a Julia kernel (previews, project scans) and a REPL (user code), per daemon Pluto
and MathJax, per monitored host a sampler; a caller waits at most a stated bound and never spawns or kills (Pluto's and
MathJax's deadlines live in the caller's wait, so a caller that is cancelled leaves none; queued); the kernel starts
without the user's startup files or default environment and is given its root as data, never as source; a child's
page server answers nothing without a secret; each Julia child has its own temporary folder, removed after its tree is
asked to end (the removal is attempted and logged; the death of descendants is not proven); on Linux a user-code child
has its own X display only it opens. Rests on: containment, platform (held folders), the julia resolver. Does not:
serve pages to the browser (pages).

**pages.** Guarantees: every listener is loopback and the bound port is the one named; nothing served without a grant
(token, nonce, secret then cookie); `.git` and `..` never served; a remote window's page rides its one link and ends
when the link closes. Rests on: topology (the window's link), sidecars (Pluto's grant), containment (quarto, git). Owns: the
grant tables (memory only). Does not: render documents itself.

**fe-net.** Guarantees: one task per dialled host; a remote host is one link, whose control session sends its hello on
channel 0 at once and again on each reconnect (the daemon's first-frame bound would end the link otherwise), and its
pages and rows are channels on it; each connect-path reply within 30 s or a disconnect naming the
step; a down ssh host costs at most two logins a minute; a pipe host is leased before its data connection; 90 s of
silence ends a connection. Rests on: wire, topology, platform's `Redial`, lifecycle's window lease. Owns: the
connection set and `session-<host>.json`. Does not: touch view state.

**fe-ui.** Guarantees: daemon events are applied only on the UI thread at the top of a frame, one arm per event kind
with no wildcard; other threads only wake the window; untrusted text reaches the shaper one bidi paragraph per line;
input for an unshown row is held visibly for Enter, and sent input names the run its screen showed; showing a result
never steals the view. Rests on:
fe-net, capsule's attach client, winit and wgpu. Owns: all view state and UI persistence. Decision D4.

**distribution.** Both contracts are settled, in `scripts/CLAUDE.md`. The release path (pass 1a): the cut tags only
on the maintainer's word, runs no tests and reads no hosted run; the local gate is `rc-gate.sh` plus
`user-manager-tests.sh`; CI only drafts. The installers (pass 1b, decision D5): `install.sh` and `install.ps1` are
bootstraps that fetch a pack, verify it against `SHA256SUMS` and run its `sotd install` (`rust/backend/src/install/`),
where every rule of install lives once for all three systems. An install ends in one verdict line, runs nothing it
has not verified, writes nothing before every gate has passed, never moves backwards unasked, writes `install.json`
last, whole and in the shape every earlier release reads, asks before it ends a live daemon, and pins the unit to its
hosts before any reload; a repair run moves nothing but the pin. An update arms only strictly above the installed
version; apply verifies before it mutates and restores on failure; launch fails open. Rests on: the release tag,
`sotd` subcommands (`update`, `same-version`, `topology`), GitHub releases. Owns: `$PREFIX`, the units, the comm
install. Proven only at the release gate: the Windows converge (an update with a window running) and an rc9.15 box's
old prelude handing off to the first 0.7.0 candidate on a backend-only host with glibc 2.31. Since the publish guard's
landing A, a push from an enrolled clone is refused when a new commit's snapshot (its files, paths and identities), a
pushed ref name or a tag holds an entry of the private list as a whole word, which lives per computer outside any repository
(`publish-list.txt` in platform's config folder); a refusal names the commit or ref and the list's line, never the entry;
the gate, release and pack entries enroll their clone first. Stated limits: a never-enrolled clone, `gh` text and
`--no-verify`. Since landing B, `sotd install` enrolls the installed base clone and the clone it runs from on every
system, records where the list lives without writing it, leaves a clone whose `core.hooksPath` points elsewhere named and
untouched, and names each checked clone in its verdict; every child the guard starts is bounded (a Git read 60 s, the
setup script 300 s). Windows proves the real-enrollment units and the install witness once per release, in the release
gate (minutes each under Git Bash on a hosted runner), and the three guard suites per landing. The installer's own process
listing and the Windows end-state `--version` asks are bounded at 60 s; a listing with no answer (cut, failed, empty,
or not in its program's shape, such as CIM's `null`, `{}` or `[null]` or a `ps` row that does not parse) is never "none
runs", and it stops a Unix run before it writes, leaves a Windows update armed, or fails the final check
(scripts/CLAUDE.md, Installers, "Bounded waits"). A push scans only commits the
destination does not hold: since 2026-10-25 the guard bounds its history scan by the push's old ids and by what the
destination advertises at push time (one `ls-remote` per push, read only when it would dial exactly the URL git hands the
hook; any error refuses), so a new branch or tag no longer rescans the history the server already has. Since 2026-10-26 a push costs a few
processes per round, not per object: the published history that bounds it is listed by one `git rev-list` with
replacements, grafts and the commit-graph off (a shallow clone, or a listing that fails, takes the raw walk), and the
new commits, trees and blobs are read in batches, one per generation and tree level, and matched in one pass per
stream, with the same bytes scanned and the same refusals; a push of main fell from about 3 minutes to 16 seconds
(measured on the maintainer's workstation: 96 s had gone to walking the history behind 462 advertised refs one commit
at a time, 82 s to the snapshot, one process start per path and blob). Since 2026-10-25 no entry stands as a whole word anywhere in main's tree (three
replaced in four files).

**records.** Guarantees: the manual says what is true now; a design not built is marked unbuilt; no private names.
After the reorganization the package page and the contracts are the only descriptive records a session loads; ADRs
move to a history folder.


## Decisions (settled 2026-10-20), as they stood

- **D1 comm is one implementation, in the daemon.** The shell client (88k product, 214k tests, the PowerShell copies
  and the parity tests) goes; the daemon is the one writer of inbox and registry and the one answer to "who am I";
  hooks and scripts call one `sotd comm` command (the binary reaches every box, servers included, through the shared
  home). Deletes about 300k tokens; the Rust half (124k) grows a little. Ships as 0.7.0.
- **D2 the capsule becomes a per-row supervisor.** The per-row supervisor process that survives the daemon today
  stays; the voyage record, the three lanes and the codec go. Scrollback is a bounded file, so a reboot still shows
  the old screen; recovery is resume by id. What is lost in use: scrolling a live row back past the bound (at least
  10,000 lines; a few hundred are used). Done test: in a row, `/resume` inside Claude Code lists and resumes that
  project's earlier conversations (the terminal carries its picker); a row survives a window close and a daemon
  restart; attach shows the screen at once. The resumes started from a command line (a reauth's `--resume <id>`,
  `ccb --continue`, `ccx --continue`) are argv to the agent, do not depend on the capsule, and are tested in the
  agents pass. Live rows end once at the 0.7.0 install. Existing voyage records are retired then, nothing converted,
  unless the capsule contract finds a reader: in the maintainer's use a row's terminal is not read after its session
  ends, and closing a row already removes its state folder with its voyage. Retired with them: the promise that a
  voyage is read forever, the codec seams and torn-tail recovery.
  Refined 2026-10-22 (the maintainer, on the capsule plan): attach keeps today's 200 rows of scrollback (the 10,000
  above was never in use: a fresh attach carried 200); the old screen after a restart is new behavior, built in 6a;
  old voyage folders are renamed at the 0.7.0 boot and removed by the start sweep a day later; the row socket speaks
  wire's frames, and the row hello carries its own row-protocol number, so a daemon update never strands a live row.
- **D3 sidecars.** The kernel, the REPL, Pluto and the monitor sampler stay; the Linux per-child X display stays (a
  security boundary). The dormant Claude SDK producer (`rust/log/src/claude.rs`, `claude-sdk-helper/`, 47k tokens,
  no product path runs it) was deleted in the capsule's pass 6a with the store it wrote to. MathJax's node child is decided in that pass on one fact:
  whether markdown with math is previewed in use.
- **D4 the frontend splits into five crates** along the existing event router (`drain_events`, one arm per event):
  app and render; chrome, input, help and persistence; navigation and session; agent pane and drawer (terminal, REPL,
  monitor); preview (image, markdown, editor, concept) with the control surface. Held to the cross-crate call count
  (the fourth number). Revised 2026-10-21, from an outside audit: no crate cut is possible while the window's `State`
  stands, one struct of 238 fields extended by `impl State` blocks in about 72 files, since Rust allows an inherent
  impl only in the crate that defines the type. So the frontend runs first as short passes, one per cluster of State
  fields, in the current crate: the row record (the window's half of how a row's state is shown), focus and prompt,
  preview requests, the REPL and agent pane. Each moves its cluster into a type that owns its operations and its
  invariants, with private fields and no open mutation (a row's identity, lifecycle and cleanup under one owner; a
  preview request's completion and cancellation under one), and replaces any scan over it. A cluster pass loads the
  State declaration, the files that touch the cluster, the invariants across clusters it takes part in and their
  tests; a cluster that does not fit with those is cut smaller first. Each is judged by whether the next change to the
  window needs less surrounding knowledge. The five crate cuts follow as moves.
- **D5 the installer's logic moves into Rust.** The rules written twice today (3.8k lines of sh, 5.6k of PowerShell,
  three byte-equal copies of two helpers) move into `sotd install`, which the pack already carries; `install.sh` and
  `install.ps1` shrink to fetch, verify and exec it. Distribution goes in two passes: 1a the release path first, with
  the thirty-minute done test and the outside review, then 1b the installer.
- The repo's committed permission settings (`.claude/settings.json`, step 0) allow its own build, check, test, lint,
  gate, pack, workflow-run and install commands and reading its releases; nothing in them tags or releases.

## Integration tests: which pass reduces each, as they stood

Each pass keeps one fast unit test per guarantee in its contract and its part of the one smoke per OS; an
integration scenario that sleeps on the clock goes with the fix it pinned. `rust/backend/tests` (26 thousand lines)
and `rust/capsule/tests` (the capsule's, `rust/log/tests` before 6d-2) are assigned by file:
- Distribution 1b: `shell_dial`, `unit_pin`, `same_version`, `window_start`.
- Rows: `capsule_workspaces` (5.7k lines, the row half; the capsule half goes with pass 6).
- Messaging: `comm_wake`, `comm_file`, `comm_send`, `hub_link`, `comm_cli`.
- Daemon core: `daemon_lifetime` (5.6k lines), `window_lease`, `contained_job`, `ancestors`, `admission`,
  `control_session`, `ping_reaper`, `live_socket`, `daemon_boot`, `daemon_stdout`, `subcommand_help`,
  `support_checks`, `active_frontend`, `stdio_bridge`, `topology_set`, `topology_sync`, `relay_refresh`,
  `status_integration`; and the platform ones: `connect_own`, `other_account` and `winhandle_windows` in
  `rust/platform/tests` since 6d-1, and from `rust/capsule/tests` `challenge_unix`, `challenge_macos` and
  `macos_kernel_facts`, which stay with the capsule because they serve the challenge from its row server or run its binary.
- Capsule: `lane_bridge`, `switch_latency`, `keystroke_latency`; from `rust/capsule/tests` `socket_unix` (5.8k),
  `pipe_win`, `wire`, `capsule`, `supervisor`, `fault_storage`, `fault_kill`, `fault_terminate`, `reconcile_matrix`,
  `golden`, `conpty`, `fe_client` (`attach_worker`, `e2e_socket` and `e2e_pipe` went with the attach lane in 6c-1a2
  and 6c-1a3; the row socket's suites are `row`, `row_limits`, `row_pipe`, `row_supervisor`, `row_flood`,
  `row_switch` and `fe_attach`). Under D2 (b) most go with
  the code they test.
- Sidecars: `repl_windows`, `child_folders`. Pages and files: `site_root`, `site_windows`, `preview_order`,
  `old_watcher`. Agents: `trust_declare`, `trust_premises`, `agent_exec`.
- Deleted with the dormant Claude SDK producer (D3): `claude_e2e`, `claude_rig`.
- The shared support folders (`support/` in both) shrink as their users go, in the last pass that uses them.

## State, as it stood (the landing history)

- The reorganization started 2026-10-20 from main at a25f3c39f, with v0.6.6-rc9.15 published and in use; the
  `release/0.6.6` branch takes fixes found in use, nothing else.
- D1 to D5 are settled (above).
- Step 0 landed 2026-10-20. Pass 1a landed 2026-10-21: the release path's contract is the first settled. Pass 1b
  landed 2026-10-21: the installers' contract is settled, and `sotd install` is the installers' body on every system.
  Pass 3 landed 2026-10-21: rows' contract is settled, with work-state. The CI pass landed 2026-10-21: a landing's
  hosted run takes about seven minutes, and the slow proofs run once per release (`release-gate.yml`, by hand). Pass 4
  landed 2026-10-21: messaging's contract is settled and comm is one implementation, in `sotd` (D1); live sessions keep
  the installed scripts until the 0.7.0 install. Pass 5a landed 2026-10-21: platform's and wire's contracts are
  settled, and platform is its own crate, `sot-platform`, depending on nothing of ours. Pass 5b-1 landed 2026-10-21:
  containment's and lifecycle's contracts are settled, and containment is its own crate, `sot-containment`. Pass 5b-2
  landed 2026-10-21: topology's contract is settled, topology is its own crate, `sot-topology`, and wire depends on
  platform alone. Pass 5c landed 2026-10-21: the server's contract is settled, and no service names the server's
  internals. Pass 6a landed 2026-10-22: the capsule's voyage record is gone and a leg keeps a bounded screen file.
  Pass 8a and 8b landed 2026-10-22: the sidecars' contract is settled, the REPL included, and the REPL reaches pages
  only through the port channel. Pass 6b landed 2026-10-22: one process per row, under the capsule plan's amendment 10
  (one restart budget, owned by rows; the supervisor's exit code says what happened), after pass 6b-0 made the rows
  integration suite read only the surface that survives. Passes 10a and 10b landed 2026-10-22: agents' contract is settled
  whole, and from the next install a row's leg alone loads the Claude skills and the
  work-state hooks, except the four onboarding skills. Pass 6c-1 runs in four landings, decided 2026-10-22 after its
  plan was checked against the code; its last (6c-1c3) closes the adopted-row limit rows' contract states. Pass 6c-1a1 landed
  2026-10-22: each row's supervisor serves the row socket beside the old lanes. Pass 6c-1a2 landed 2026-10-22: every
  shipped viewer attaches through the row socket, the protocol integer is 4, and from this landing no candidate is cut
  from main until 6c-2 retires the rows a 6b build left (the captain, 2026-10-22). Pass 6c-1a3 landed 2026-10-22: the
  old attach lane is gone. Pass 6c-1b1 landed 2026-10-23: the daemon manages a row over the row socket, and the
  supervisor lane is gone. Pass 6c-1b2 landed 2026-10-23: the old lanes are gone whole. 6c-1c runs in three landings,
decided 2026-10-23 after its plan was checked against the code, and 6c-1 is complete when the third lands. Pass 6c-1c1
landed 2026-10-23: rows read runs and the fence file, and no row reads a voyage or the pointer. Pass 6c-1c2 landed
2026-10-23: the voyage folder is gone, and a run's end record is `<state_dir>/ended`. 6c-1c3 runs in two landings,
decided 2026-10-23. Pass 6c-1c3a landed 2026-10-23: each row's supervisor serves a held watch, and the wake's owed Enter
belongs to the run it was typed into. Pass 6c-1c3b landed 2026-10-23: the daemon holds a watch on each row, an
adopted row whose agent exits is restarted with no selection, and `ready` means the agent lived 2 s. Pass 6c-1 is
complete. 6c-2 runs in two landings, decided 2026-10-24 after its plan was checked against the code. Pass 6c-2a landed
2026-10-24: a row a 0.6 release left is retired before its first 0.7 start, and an end its person asked for is kept.
Pass 6c-2b landed 2026-10-24: the window's dormant attach-only drawer, rows' drawer arm and messaging's voyage handle
form are gone, and 6c-2 is complete. 6d runs in three landings, decided 2026-10-24 after its plan was checked against
the code. Pass 6d-1 landed 2026-10-24: the local connection client, the shared test support and the log masking are
platform's. Pass 6d-2 landed 2026-10-24: the capsule is the crate `sot-capsule` in `rust/capsule/`. Pass 6d-3 landed
2026-10-24: the capsule's contract is settled, and the capsule series (D2) is complete. The publish guard's landing A
landed 2026-10-24: the guard is in the repository; each computer's clones migrate to it on the maintainer's word. Its
landing B landed 2026-10-25: `sotd install` enrolls the clones it knows and names them in its verdict. Pass 7
runs in 39 landings, decided 2026-10-25 after its plan was checked against the code. Pass 7a landed 2026-10-25: the window's row
listings and their canonical-id translation are `RowDirectory`'s, private. Pass 7b landed 2026-10-25: each row's label, root,
work state, flash, strip order and default slug are `RowPresentation`'s, private. Pass 7c landed 2026-10-25: the pending
results, their serials and the reveal are `ResultLedger`'s, private. Pass 7d landed 2026-10-25: the agent pane's
fields are `AgentPane`'s, private. Pass 7e landed 2026-10-25: the REPL's model and routing are `ReplModel`'s, private.
Pass 7f landed 2026-10-25: the REPL's presentation is `ReplPresentation`'s, private. The page channel's landing 1
landed 2026-10-25: a page the window opened reads row states, goes to a row and opens a row's decision page, through
verbs checked against its site's capability and origin; its trust boundary is this OS account, the maintainer's
decision. Pass 7g landed 2026-10-25: focus and the prompts are `FocusPrompts`'s, private, and no source scan guards
focus any more. The publish guard's history bound landed 2026-10-25: a new branch or tag from an enrolled clone scans
only what the destination does not hold. Pass 7h landed 2026-10-25: the drawer, maximize, wide preview and Help are
`LayoutHelp`'s, private. The page channel's landing 2a landed 2026-10-26: a page's reply is one line of at most 512
bytes, refused if it holds a control or direction character, marked `[sot-page] ` and offered to the page's window
(which drops it until landing 2b draws the bar); a confirmed reply is typed only at a free prompt, under the wake's
one attempt per row (the change 22 minutes, launch to main 84: the first test run's wake suite took 10 minutes, the
hosted wake shard overran its bound and the new tests went to a shard of their own, and the gate's scratch clone
needed its own build folder and node packages). Whole-window landings 1 to 11 landed 2026-10-26: the twelve-owner
milestone and navigation, the reveal walk, file operations and the drift check are owners, private. Since 2026-10-26
(the maintainer's decision) a landing is proved before main by the local gate, the build and the existing suite; the
hosted Rust and CI runs test main after the merge, one run per batch of merges, none waited for before the next merge;
a red post-merge run is fixed forward in the next landing or the landing is reverted; the native window run stays once
per batch after the merge. Whole-window landings 12 to 30 landed 2026-10-26, and the window's `State` has 104 fields
left of 236. The installer's crossing words landed 2026-10-26: at the 0.6-to-0.7 update it says every agent ends once
and its conversation comes back by resume, and the install guides say what to do after an update (run again if an
update pinned the install, restart every window, a window's computer runs its own daemon, where `sotd` is). The
unbuilt exported types `Mode`, `Tool` and `Capture` left `core/` on 2026-10-26, before the 0.7.0 tag, as ADR 0051
decides; `ConceptEntity` and `AnnotationKind` stay declared and unbuilt. The publish guard's speed landed 2026-10-26.
The page channel's landing 2b landed 2026-10-26: a page's offered reply is confirmed only on the window's
`ReplyBar`, by Enter after a second of the whole bar presented (any resize, cover or failed frame starts the second
again), keys follow what is drawn on top, nothing reaches a pane under a covered bar, and a reply whose answer is
lost reads unknown; the change about 100 minutes in all and the push 16 seconds, a miss: a fresh agent read its
200k read set cold, then three findings rounds on presentation, covering layers and the status line, which an agent
holding the window would have known (the captain's rule since: a change to a subsystem's behavior goes to an agent
holding that subsystem whole). The crossing words and the core types' removal took 7 and 6 minutes of change, 37
minutes each from launch to main, and one push of 199 seconds, before the guard's speed. The link's first two
commits landed 2026-10-26: wire's link family and topology's link runtime, and `sotd stdio-bridge` as the far router
of a window's link; the change 26 minutes (18 and 8), the local gate 9, the push about 20 seconds, with 11 minutes
lost because the first commit's ready line went unwatched. The link landed whole 2026-10-26: the window reaches each
other computer over one login, the link gate, the lane child and the per-row and per-page logins are gone, and a
link's end ends every channel, every copy over it and the far router; the third commit's change 52 minutes, a miss
(48 files across the window, and a defect the keystroke timing suite found: the daemon's first-frame bound closes a
channel 0 that sends no hello, which ends the link), its one findings round 25 (the router's exit with its input open,
every copy cancelled at the link's end, a page's open bounded, opens in order), the gate 5 minutes. A real sshd, the
Windows login and the other-account tests run at the release gate. The publish guard's Windows fix landed 2026-10-26: main's Rust run was red on Windows from the guard's speed landing (16:20) until this merge, unnoticed for about four hours because no one watched main's runs after that merge; the faster scanner counted a blob's lines against its size, and Git for Windows' awk drops a CR before a line's end, so every push carrying a CRLF blob was refused; a CR now reaches the matcher as another non-word byte, proven by the branch's full hosted run on all three systems. The installer's 0.7.0 minimum landed 2026-10-26, which closes the tag blocker INSTALL-WIN-UNBOUNDED-STEPS: the process listing and the Windows end-state `--version` asks are bounded at 60 s, and a listing with no answer is never "none runs"; tests that drive the install's phases with a cut listing wait for 0.7.1. The observation effort behind it is one miss: about four and a half hours of change across two agents and nine reviews (16:24 to 21:50), where the blocker needed about half an hour. Its class: each round bounded or read more of the machine than the blocker named, so each opened new answers to judge, first a new default at each call site, then hand-written second parsers of text our own subcommands print. The cure, our subcommands answering the installer as one JSON value of a shared type, waits on `pass/install-observe` for 0.7.1 with three named blockers. The batch's release-gate run 40448208255 on main at f771659ec is green whole: the native window jobs on Windows and macOS (the link's pane-timing route among them) and the Windows installer units and witness (64 minutes, the first real Windows installs with the bounded listing). The Stop hook's question line landed 2026-10-27 (9 minutes of change by a Codex edit job, main at 13:30): a SITREP-QUESTION line carries its options and recommendation, and a turn's first stop whose line lacks them is refused and stamps nothing, after the maintainer's Waiting on You page showed 8 of 10 cards without answer buttons. Direct page replies landed 2026-10-27: an opener grants one page entry a reply scope (`sot-fe docs --direct` a row's own page, `--direct-all` the two list pages, the open verb's page its own row; navigation and POST bodies never widen it); a scoped page's reply types at once or is held in memory until the row's prompt frees, a draft or a dialog refuses it, a row-scoped page answers only its own row, and the POST and `states.replies` answer sent, held, refused or unknown. Its change took about 24 minutes (the flag and scope edits 15 by a Codex job, the delivery 9 by hand) in one landing. It was first sized at three landings and three to four hours: the planner was asked for a load split, so it counted every contract whole as each landing's base (about 158k before code) and designed what the change did not need (a durable hold, question revisions, crash recovery); the change was four rules on the reply verb that 2a already had. A miss inside it: its first test run built no `sot-capsule` (a build line naming `--bins` twice), so the daemon suites ran twice. Main's hosted Rust run was then red from the card options (about 13:45) through the direct replies, unseen for about an hour: GitHub moved `ubuntu-latest` from 24.04 to 26.04 that afternoon, whose compiler fails the publish guard's bash 3.2 build and whose host fails the sotd shard's host-dependent tests. The Linux jobs are pinned to `ubuntu-24.04` (2026-10-27), and 26.04 support is queued. It went unseen because no watcher was armed on main's runs after either merge, and the one look read a six-run listing that cut the red run off; since, every merge to main arms one watcher on that commit's runs, found by its sha, until each run ends. The installer's state folder and checklist landed 2026-10-28, after new users on a server whose
homes are on NFS could create no session (the default state root sat in the network home, and the installer only
warned): a Linux daemon whose root does not qualify, by the row launcher's own check, gets `/scratch/<user>/sot-state`
and its drop-in unless the person chose a root, and every Unix run prints a checklist above its verdict. A miss: 31
minutes of edit (19 of a Codex job, 11 of a second round by hand) and 45 from the brief to main (16:16 to 17:01).
Its cause: one brief carried two features (the checklist was asked for while the brief was written) and five record
pages, and the Codex job could not build in its sandbox, so it worked blind and added four behaviors nobody asked for
(no `systemctl` read as no service, a failed restart as a stop, a new step for a daemon not running, the guard's
results merged last), which a reading had to undo; the second Codex round could not run, because the job runner
starts Codex ephemeral and a resume finds no session. Nothing is half-done on main. The v0.7.0-rc.5 cut (2026-10-29)
drafted nothing, a miss: that landing made a missing Claude Code a step of the checklist, the hosted runners have none,
and the install smoke takes only PASS, so 7 of its 13 legs ended ONE STEP LEFT (the Windows legs record no checklist
items, and the leg that installs the release before passed). No gate before a tag runs the install smoke, so the
release run was the first to see it. The fix gives the smoke a stand-in `claude` in its scratch home, proven against
rc.5's own Linux pack and by the branch's whole release run; it was on main 28 minutes after the failure showed (47
after the cut), and it cost one tag: rc.5 stays with no release, and rc.6 carries its product. Queued for distribution:
a landing that changes the installer's verdict runs no install smoke before the tag. rc.6 was cut 2026-10-29; its first
install, on the maintainer's workstation, ended ONE STEP LEFT on a false step (the installer judged the state folder
from its own environment, not from the unit's drop-in), fixed on main the same day. An rc.7 to carry that fix was
proposed within hours and withdrawn on the maintainer's question how one could be on rc7 when no one had tried rc5 or
rc6: each cut had become the test of the session's own installer change, with the session as the consumer and the
installer's verdict as the test. Since (the maintainer, 2026-10-29) a new candidate waits until a person has used the
last one, and carries everything that use found. The row tools seen in rc.6's first use landed 2026-10-30: a session
in a row knew neither that it ran in the window nor how to give its person a terminal of their own, read "none
attached" from inside an attached window, and was refused a shell row in its own folder with a worktree's advice. A
row's session start now says where it runs and how to make a terminal-only row (`comm-spawn.sh <folder> --agent
none`, then `sot-fe goto`), `comm-list.sh` asks its own daemon's `version.query` and says why it shows no window, and
the spawn counts the default row with no agent as holding no folder, the daemon's own rule. Four items took about 18
minutes of change and 30 from the maintainer's word to main (the gate 10). Pages, from rc.6's use, landed 2026-10-31:
with several windows up, the maintainer found at each computer he came back to tabs meant for the window he had been
at. A browser open goes to one window, the one a person used last, but the choice ranked only live windows, so while
his laptop's window was away (asleep or closed) every page fell to the live window used before it, however long ago.
The choice now ranks the windows away too: when the winner is away and no window on its computer is connected,
nothing opens and the session is told which computer's window is away (his choice of three rules). At his word the
same landing sends pages to his Queue instead of a tab: show-result opens no page and prints the `Page: <path>` line a
session ends its closing marker with, and the page channel reads the page of any stamp line, not only a question's.
A miss: about 55 minutes from his rule to main, three local gates and one Codex review (four of its six findings
fixed, two stated as limits). Its causes: the second feature joined the landing while the first gated, the first
gate failed because a skill text edit did not regenerate `comm/legacy-skills.txt`, and the second on a real-daemon
states test that pinned a summary with its page clause, each costing a gate of 10 to 15 minutes. A project chat in
the window was planned 2026-10-30 (Slack as its carrier, one listener per Slack workspace on the hub through a Ship of
Tools app of its own, a drawer per row with its history and figures both ways) and approved 2026-10-31. On
2026-11-01 the maintainer chose its route: the daemon speaks Slack itself, in Rust, with no chat child and no bot
package landing before it. Its plan, with its cost, went to him the same day, and he approved it, relayed by the
captain, at its fourth count (about 4,420 product and 6,730 test lines, preparations included), staged; the plan of
record is `docs/history/slack-client-plan.md`. Its web stack was measured and accepted (the branch that measured it
never lands), and the live Slack tests closed 2026-11-02 in his workspace: one workspace (a second is refused at load),
a person's post under a custom author with the app badge, and no text-prefix path. After the 0.7.0 tag the first stage
lands in this order, each piece alone within the half hour: P2, P4, P10, P11, P5, P6, P9, P1, then B1, B2, B5. Figures
(B4 with P3, P7, P8) and mail (B3 with P14, P13) wait for his word after the first stage is measured, and P14's lock
order is settled in its planning. SlackClaw's pause switch (its PR 18) merges on his word when the first channel moves.
A row's copy reaches the window's clipboard since
2026-10-31: Claude Code's `/copy`, or any program that copies by OSC 52, lands in the clipboard of the window showing
the row on every system (the terminal parser's bound on such a sequence rose from 1 KiB to 1 MiB, and one past it or
cancelled is dropped whole), and every copy and paste in the window goes through one clipboard handle kept for its
life, which the X11 clipboard on Linux needs. A page reply refused at a one-line draft quotes what the box holds
(seen in rc.6's use) since the same day. A send through the hub still reads "may still be filed" whenever a linked
box leaves the offer unanswered: a rule that judged by the handle's name which box could hold it was withdrawn before
main, since a row can be named with any box's name, and the fix waits for the cause of the silent link. Since
2026-11-01 the end-of-turn audit never orders a page badged (an `.html` page reaches its person through the closing
marker's `Page:`) nor a session's own handoff, after it had ordered both (seen in rc.6's and rc.7's use). Since the
same day the window draws a terminal cell's background and inverse video as a terminal does, after inverse text in
a row (nano's bars, Claude Code's highlights) showed as white blocks with no letters: an inverse cell had been drawn
as a block of its foreground, and every background was dropped. Since the same day a Windows session's PowerShell
call of a launcher (`sot-fe`, `show-result`, `ccb`, `sot-gh-auth`) answers at once that it runs from Git Bash, through a
`.cmd` beside each, after a `sot-fe version` from a session's PowerShell tool waited half an hour with no output right
after an install (the install was incidental: PowerShell cannot run a bash script). Since the same day a wait whose
line addresses its person ("your go") is refused, and a closing one is nudged once, to a blocked question or a wait
that names its session or job, after rows waited on the maintainer in purple for hours with no Queue card. Since the
same day `comm-list.sh` on a window's computer also lists the hub's rows by handle, after a session there, asked to
reach the hub's admiral, could list no hub handle, guessed one and mailed the wrong session. Since the same day the
first OS account a computer says hello to a daemon as holds that computer and is still served, and only a hello as
another account is refused, after one test hello that borrowed a computer's name under the hub's account locked that
computer's window out of the hub until the daemon was restarted. Since 2026-11-02 every attach's end in the window
names its stage, its cause and its full error, a row logs why it refused a connection, and the far router logs each
copy that ends in an error, after keys were lost during attaches in rc.7's use and the logs could not say why
connections closed about 100 ms after they opened. Since the same day the Queue shows a session blocked on another
computer whose window is connected, as a read-only card naming that computer, after a session waited 20 hours on a
laptop with no card. Since the same day a failed `loginctl enable-linger` is a step naming its command, and a missing
publish list is a checked detail, never a step, so a lab user's install no longer ends on a maintainer's tool. Since the
same day a PDF page press advances a target and one page request runs at a time, a PNG's print density gives no scale
bar, and a row id is unique within a process by count. Since the same day a Windows checkout whose owner is not the
account that will use it is never reported armed, after an install over an elevated ssh login said armed and the update
was dropped in silence, and a repeat install judges a connected window, not only the record. Since the same day a page
opened with reply rights and no named window needs person input in the last 30 minutes, the PDF plugin keeps rendered pages,
64 MiB at most, and a spawn no longer promises a join. Since the same day a hub holds one link per computer, its newest,
and a send that rests on a silent link also names the boxes with no link, after a send named only an unrelated silent box
while the handle's own box was not linked. Since the same day keys typed while a row connects are held in a line on
the pane and sent only by an Enter after the row's screen has shown, into the run it showed, after keys were lost
during attaches in rc.7's use. Since 2026-11-03 a row's Julia kernel starts on Windows: its load path was joined with
`:`, which Julia on Windows reads as one entry, so Julia-aware previews had failed at every start on every Windows
computer since 0.7. Since the same day, on Windows 10, the wake sends the line it typed when the console host repaints it
without its no-break space; a dialog drawn at the top of a tall pane (Claude Code's folder-trust dialog among them) and
a row whose Claude Code is not logged in read red, joined or not; only `--version` or `--archive` pins an install, never
the tag an older installer hands off; `sot-fe version` says a computer's link is its mail link; the owner correction of
an elevated Windows install runs on a hosted Windows runner at every landing; and a microscope image's scale bar is
proven from its real header to the window. Since the same day (the maintainer's decision) a window lease that ends
with no intent, a crash or a kill, is a handover: the sessions wait one minute for a window to return, and only a
deliberate close, which now always sends its intent, ends them at once, after a Windows window panicked 16 s into a
REPL run and every session on its computer ended although a new window started 21 s later; the Windows launcher keeps
a window's output across its next start (`frontend.stdout.prev.log`, `frontend.stderr.prev.log`), since the panic's
message was lost; and every landing shard links its test programs before its timed step, after a macOS runner at half
speed ran out of its five minutes compiling, with no test failed. v0.7.0-rc.8 was cut 2026-11-03 from these. Since
2026-11-04 a texture the GPU cannot hold is refused with an error, never a window panic, and an inline math raster is
never wider than the preview pane, after a Windows window on 0.7.0-rc.7 panicked twice in one morning on a
100,748-pixel-wide math texture from a markdown preview full of dollar signs (the kept window output named it). Since
2026-11-05 a row's open question outlives its session, after a host restart started every row's agent afresh and
every red card left the person's Queue: the leg's bootstrap prompt had counted as a person's, which answers a
question, and the join wrote the whole registry entry; the bootstrap is now a machine turn, a join of the same row
keeps its question, and the session start names it. Since the same day the end-of-turn audit counts a markdown file as
a result only when the closing text names it, after it ordered a session's own working queue badged into the window
twice. Since the same day the installer's comm step loads ShipTools with `--compiled-modules=no`, after an elevated
Windows install failed there: Julia's loader stat'd the source path a ShipTools cache had recorded through the
person's `repo\current` junction, which an elevated process cannot traverse, and threw instead of skipping the cache
(reproduced on that computer; with caches off the module loads in 0.4 s; proven when 0.7.0's install over the same
elevated login passed its comm step). Since the same day the spawn's and the
despawn's lines (`sot_say`) are written by a program, not the shell's builtin, after the release gate's macOS bash 3.2
job failed the despawn test whose caller stops reading: the builtin's refused write stayed in the shell's output
buffer, and every later command substitution captured it (proven by the release gate's macOS job on 0.7.0's code).
Since the same day every folder-trust preparation is one log line naming its outcome, a recorded or already-trusted
entry at info with the trust file, after a move of 23 rows to another account left 3 at Claude Code's trust dialog
and the log could not say whether their entries had been written (the restart that recovers such a row is planned,
not built). Since the same day every step of rust.yml's build+test job has its own bound and the job's ceiling is
their sum, after a macOS runner at a quarter speed ran out a job's ceiling with every step green. Since the same day
(the maintainer's request) the session strip's order is a choice, cycled by `Primary+Shift+O` and kept across
restarts: by state (the default, as before), alphabetical, or by recent work-state change, each within its
computer's block. Since the same day a row's PDF page comes back from a row switch with its page and count, after the
maintainer found a PDF terrible and deaf to PageDown on 0.7.0-rc.8: the parked view kept the page's bytes but not
its page, so the restore drew it with the standalone raster's nearest sampler and the paging keys were not admitted.
v0.7.0-rc.9 was cut 2026-11-05 from these and installed from its draft on two of the maintainer's computers, where
he saw no issue in use; v0.7.0 was cut from the same code and published the same day on his word, and a plain install
(no version named) moves a computer to it and ends its rc pin. main carries 0.7.1-DEV. The chat's preparation P2
landed 2026-11-06: wire's `op_table!` declares each op once and gives `op::ALL`, so a declared op joins the first-frame
refusal test with no list to keep, and no test reads the op table's source. Its P4 landed the same day: a Slack
token is masked whole, by its form, in every log written through `RedactingWriter`, and no `RUST_LOG` setting lets a
network library's own diagnostics into the daemon's log. Its P10 landed the same day: the daemon's services are one
value, `Services`, built once in `run`, in place of 17 to 19 positional parameters; each handler is still given only
what it uses. Its P11 landed the same day: a controlled end retires the in-process services registered with lifecycle,
admission closed, stop asked and completion awaited within 1 s of the terminal's unchanged budget, and one that does
not finish is named and never changes the exit code; nothing is registered until the chat lands. Its P5 landed the
same day: a connection that falls behind a bus gets one typed `bus.lost` frame naming the bus and the count, which an
older window or linked daemon ignores; no pane recovers from it yet, and the chat is its first consumer.
- Findings go to `docs/defects.md`, under the owning subsystem, and are handled at that subsystem's pass.

## Landing records since 2026-11-06

A landing's record goes here, with its measured times; the package page holds only the current state.

- Install check, 2026-11-06: a whole gate run, and a scoped run that selects the shell scripts piece, build a Linux pack from the gate's own binaries and run the install smoke's `fresh-local` against it, about 2 minutes on a warm depot; with the smoke's stand-in `claude` removed the job fails on `ONE STEP LEFT`, the failure that lost rc.5. Goal-only brief; a fresh review for 4 minutes found the job had no depot of the gate's, so a real run would have resolved the Julia environments cold over the network. A miss past 45 minutes: 29 minutes of change, 15 of them a run hung in a Julia download, then the wait for the gate files the defect list held.
- Defect list, 2026-11-06: `docs/defects.md` is the one list of open items by subsystem, each marked person, session, note or feature, and every gate run fails on a landing record naming an item it does not hold or a contract citing it with no item. The contracts' queue sections moved into it. A miss at 39 minutes: 17 of fold, the contracts' queues a source nobody had named, 5 of review with one blocker, 4 of fixes and a second whole gate of 9.

- P1, 2026-11-06: mouse selection over flowed text is `ui/flowed_selection.rs`'s, private; a pane lends its buffer, rect, origin, clip and media placeholder per call, and the preview is the first consumer. A fixture pane that is not the preview is tested against the preview's copied text and clipped rectangles. 5 minutes of change, goal-only, then a fresh reviewer for 24 minutes (no blocker; an eager walk, two untested conditions and a false comment) and 3 minutes of fixes: a miss against the half hour, the review's length its cause.
- Scoped gate, doc tests, 2026-11-06: a scoped run asks `--doc` only of a touched crate with a library target (`src/lib.rs` or a `[lib]` table), never from a list; with none such it has no doc job and no doc result, after `no library targets found` failed the binary-only `sot-frontend` and `sot-backend`.
- The chat's preparations, 2026-11-06, change then launch to main in minutes. P2, 18 and 29, from a full brief on Haiku,
  about half the change compiling; the brief named one wrong function and one check that fails at the base. P4, 3 and
  18, from a full brief on Sonnet; the same brief on Haiku had died 3 minutes in, its window refilled to the compaction
  point by the 45K tokens every agent then loaded, and each of those minutes counts. P10, 6 and 20, from a full brief on
  Sonnet, 88 net lines deleted. P11, 5 plus a 2-minute review round for wall-clock margins, from a goal-only brief with
  one agent planning and editing. P5, 6, goal-only; the session's review of its wire change added the ownership row.
- The package page's trim, 2026-11-06: 67,806 bytes to 15,506, 3 minutes of change, goal-only; every State sentence
  checked present in this file, and one false clause fixed in review.
- The scoped gate, 2026-11-06: `RCG_SCOPE=<base>` narrows test jobs by one rule (`scripts/CLAUDE.md`), 6 minutes of change
  plus 3 for a review round that made a Rust path add the shell or Julia suites that prove it, goal-only. Under four
  minutes is its test, read at the first scoped landing after it.
- P6, unsupported operations, 2026-11-06: the daemon's generic unknown-op answer to an op (`{"error": "unknown op: <op>"}`,
  nothing else) ends only that request as outcome `unsupported`, named by no op (`ops::is_unsupported`); `page.reply` is
  the first user, and any other reply stays an error (fe-net's contract). 4 minutes of change, goal-only.
- P9, connection-scoped mutations, 2026-11-06: a request kind says whether it is replayable (`OutgoingReq::replayable`);
  one that is not (`page.reply`, `repl.eval`, `repl.run_file`) is ended, with its kind's connection-ended outcome and
  nothing written, if it still waits when a connection ends or when the next one is about to send its hello, so it is
  written on one connection at most (`Outbox::retire`, fe-net's contract).
- B1a, the chat crate, the wire record and normalization, 2026-11-06: 11:49 to main 12:20, 31 minutes, a miss by one. About 3
  to read the plan and make the worktree, 6.5 of change from a goal-only brief, 8.5 of review (no blocker, five should-fix), 10
  of whole gate, passed the first time. Two proofs the brief asked for did not hold as written: `cargo fmt --all --check` and
  strict clippy already fail on main in code this change does not touch, so a brief asks for the gate's own lint line.
- B1a's review follow-up, 2026-11-06: 12:09 to main 12:22, 13 minutes. 2 of change, 6 of review (one records blocker), under 1
  of second round, then the first clean scoped gate: 50 s wall, whole lint, the Windows and macOS checks, and the chat crate's
  15 tests. That is the scoped gate's test, a fix inside one piece gated in under four minutes. Text no longer decides a post's
  origin, and the file-share label comes back with outgoing files in B4.
- B1b, the web stack, the HTTP core and the fake Slack, 2026-11-06: 12:25 to main 13:03, 38 minutes, a miss, stopped and written
  up here. 14 of change, then 10 of review beside a gate started at once (no blocker, four should-fix). That gate failed at 12:51
  on CAPSULE-RESUME-TEST-UNDER-LOAD at load 73, in a test this change does not touch; the one rerun passed in 9 at peak load 15.7,
  and without it the landing was 26 minutes. 37 new lock entries, no banned crate. The gate's macOS check passes only because
  nothing links `sot-chat`: on Linux ring cannot compile C for its macOS target, which must be settled before B2 links the crate.
- B1b's review follow-up, 2026-11-06: about 12:50 to main 13:05, 15 minutes. 3 of change, 8 of review (one blocker: the child's
  proof of running was a predictable file in the shared temp folder, now its exit code), 2 of second round, scoped gate 54 s.
- B1b's hosted red, 2026-11-06: `chat_operations_keep_bounds_after_caller_drop` failed on Windows on 21cc2c2d0 and 7a537a17b, a 1 MiB
  reply hanging to its 10 s deadline. Cause, proven red on Linux: the fake's `Reply::Status` wrote with no flush, so tokio-rustls
  held output once the socket filled, and Linux's large loopback buffers hid it from both local gates. The fix and a permanent
  4 KiB send buffer in the fixture rode B1c, which held that file. The hosted result on Windows is read after this landing.
- B1c, the Slack web calls, 2026-11-06: 13:07 to main 14:10, 63 minutes, a miss, stopped and written up here. 16 of change including
  the fixture fix, 13 of `git commit` stuck on the shared drive at load 171, 25 of review (60 mutants, seven of eight priority rules
  pinned, one test blocker), 4 and 2 of fix rounds, 4 of a short review, three scoped gates at 49 to 67 s. Mutation found what the
  failing-first run could not: most tests failed at one shared setup call, so their red said little. The suite went from 51 s to 4 s
  by driving the name cache directly instead of 1,100 TLS handshakes. The last three test fixes took no further review: the reviewer
  had proved each kills its mutant, and a fifth mutation round would only find smaller gaps.
- B1d, the Socket Mode listener, 2026-11-06: 14:12 to main 15:00, 48 minutes, a miss, stopped and written up here. 19 of change
  against a twelve-minute target, 10 of review beside a 10-minute whole gate, which passed, then 5 of fix, 11 of second review and 9
  of a gate the lint file widened to whole. The first review stopped it on three blockers, two of them product defects no test had
  caught: each ping rebuilt the idle timeout, so the idle bound never fired, and a reconciliation during an outage cleared a gap
  nothing latched again. The reviewer's probe tests, written against what the guarantees claimed, found both; its ten mutants found
  only tests that did not pin a rule. The second review found no blocker. Its should-fixes are open: tests for a frame resetting the clock and for the hello latching over a held gap, a stale
  comment on `Timing::idle`, and the wording of the dial rule. 14 new lock entries, among them a second `webpki-roots` that the
  websocket feature pulls in and nothing uses at run time. The 30 s ping and 90 s idle are unobserved; a wrong value fails safe.
  C14 moved to B2, where the configuration and the service live. B1 is whole, without file transfer.
- B1d's review follow-up, 2026-11-06: 15:07 to main 15:25, 18 minutes. 3 of change, 10 of review beside a scoped gate that passed,
  3 of fix, 1 of the second gate. Six surviving mutants now fail at their own assertions; three tests are new and two are
  stricter. The review's probes found no product defect. Its one blocker was the test's own: a 390 ms bound on an interval that
  included the handshake, about 95 ms from failing a correct product on a slower host. The test now measures from the peer seeing
  the socket gone to the next open, which holds the rule without the fixed costs. Guarantee 19 now says any socket that ends.
- The hosted red on 6a669ae56, 2026-11-06: Linux's `rest-0+rest-1` job ran 304 s in a step bounded at 300, 295 s
  on the green run before it, with no test failing and the step cut off near its end; Windows and macOS passed. The job had 5.5 s
  of headroom and the next run grew 9.4 s across its binaries, 1.1 s of that in the chat crate. The run after it, on 2b80b78e3, took
  297 s and passed, so the job sat on the bound rather than past it. The fold moved, the bound stayed.
- The fold split, 2026-11-06: 15:26 to main 15:40, 14 minutes. One line of `.github/test-shards.txt`, a whole gate of 10 minutes and a
  short review, which stopped it on a wrong cause in the record: it had blamed the chat tests, and the two run logs showed no headroom
  instead. The corrected records took a scoped gate based on the whole-gated commit. Hosted, the widest Linux job is now 234 s.
- The ping landing, 2026-11-06: 15:30 to main 15:44, 14 minutes, first gate passed, review without a blocker. A live measurement
  replaced the two guessed numbers: Slack pings a quiet socket about every 10.2 s, answers ours, and drops a link that sends it
  nothing within a minute, as a bare end of stream. The listener already answered every ping under a stalled consumer and a full
  queue, so the tests are new and the one product change is the idle bound, 90 s to 45 s. The reviewer's probes bounded a held pong at
  the 5 s write bound; the one false sentence it found was the contract's, on what can hold a pong.
- The macOS check and the chat dependency, 2026-11-06: 15:40 to main 15:58, 18 minutes, first gate passed, whole, review without a
  blocker. `ring`'s build script now meets a stand-in C compiler in that one gate step, so `sot-backend` can depend on `sot-chat` and
  the step still type-checks macOS code; `cargo check` links nothing. The review showed the builder's claim that it links was too strong: no
  daemon code names the crate, so `sotd` holds none of it, and the old-glibc pack and the Windows link have not met it yet. Their
  first proof is the first call, at B2e. Every manifest change of the stage is in this landing.
- The ping landing's follow-up, 2026-11-06: 15:43 to main 16:03, 20 minutes, two fix rounds, first gate at its head passed. Tests for
  the 5 s write bound and all eight product numbers, and a tighter pong window. The ordering check it was asked for could not catch a
  held ping, since the library flushes a queued pong before the next write; it stays, pinning that rule. The review stopped a helper
  that failed a correct product on a merely slow send and gave its flood frame and time caps, since Windows and macOS buffers are unmeasured.
- B2a, the chat configuration, 2026-11-06: 15:59 to main 16:15, 16 minutes, first gate passed, review without a blocker: 4 of change,
  1 of gate, 8 of review, 2 of records. 100 product lines were estimated and 341 landed, doc comments included. Its review's
  should-fixes rode a follow-up, whose probes then found an admitted token the log masker would cut short and print the rest of.
- B2a's follow-up, 2026-11-06: 16:15 to main 16:40, 25 minutes, three fix rounds. A planted FIFO could hang the load and a swapped or
  odd token was admitted; both are closed. The gate failed once, on a test's child that the all-targets lint refuses: the session had
  passed on a review's word that a lint allow was dead weight, and that review had read one of the gate's two lint lines.
- The one bounded read, 2026-11-06: 16:40 to main 17:24, 44 minutes, a miss, stopped and written up here. 13 of change, 6 of review, 5 of
  fix, 19 of gates. `sot_platform::host::read_regular` gives chat's configuration and `hosts.toml` one read that a FIFO cannot stall.
  The review's blocker was the goal itself: the daemon's store held a second reader of `hosts.toml`, unmoved, so the guarantee was
  false while every test passed. Cause of the miss: a path under `rust/platform` or `rust/topology`, a contract included, runs a
  scoped gate for 9 to 10 minutes, since everything rests on them, and this landing ran that gate twice after its first. A
  contract fix for those crates waits for the commit it fixes.
- B2b, the chat service, 2026-11-06: 17:31 to main 18:38, 67 minutes, a miss, stopped and written up here. 20 of change, then three
  rounds of review and fix (5 and 2, 4 and 1, 3), each gate about a minute and every one passed, and 25 minutes in which the
  second fix sat finished and unreported. `service.rs` takes the workspace's kernel lock before any call to Slack, keeps it in the
  listener's task so it is released only once no listener can run, checks the workspace `auth.test` reports, and refuses a second
  service with no network call. About 230 product lines landed against an estimate of 120, and 382 test lines. The three blockers:
  an API handle taken before stop still reached Slack after it, the contract's opening no longer said what chat owns, and a stop
  whose caller gave up carried the listener's task away, so the service stayed locked. Two were product defects that every test
  had passed, found by the reviewers' probes. Cause of the miss: three review rounds on a piece near twice its estimate, and a
  builder resumed by its id after the session moved accounts, whose report did not arrive and which no watch was following. A
  resumed agent gets a watch like a new one. Unproven and stated as a limit: a holder killed on one computer freeing the lock for
  another over the shared home; that check was refused by a safety check and did not run.
- B2c, the chat watch, 2026-11-06: 18:42 to main 19:24, 42 minutes, a miss, stopped and written up here. 6 of change, then three
  rounds of review and fix (6 and 3, 8 and 4, 9), every gate about a minute and every one passed. `watch.rs` keeps a watched
  channel's latest page true across live events, its snapshot and the socket's gaps: a bounded overlay while a snapshot loads, and
  a gap clears only once every watch has resynced from a snapshot begun after it. About 320 product lines across six files (249 in
  `watch.rs`) against an estimate of 100, and 354 test lines. Four blockers, three of them product defects every test had passed: an event queued before a snapshot
  began overwrote it and the gap cleared; a watch kept past its service took the next service's first gap as covered, since gap
  numbers restarted; and the first fix, a call order written into the contract, still lost an edit to a burst before the gap was
  read. The third fix moved the order into one call that takes the events and the gap under one lock. Cause of the miss: the
  guarantee's interleavings were found by the reviewers' probes one round at a time, and the first fix answered a race with a
  rule for the caller. A rule a caller must keep is a fix only when no call shape can hold it. As landed, a daemon with two event
  readers (a pump and a snapshot task) could still leave a watch complete and stale. Its follow-up, below, closed that.
- B2c's follow-up, 2026-11-06: 19:25 to main 20:07, 42 minutes, a miss. Every gate passed first time. Four review rounds, each
  finding one more interleaving of a pump, a snapshot and a gap: a stale contract sentence, then an older gap read rolling a
  shared watch back, then another stale sentence, until the fix made a watch's gap move forward only and one test ran all 4,200
  orders of a small scenario; the check's three wider enumerations then found nothing. `take` is private to the crate: a daemon
  reaches events only through a `Watches`, whose `begin` and `pump` each take and apply in one call, and waits on the service's
  `wait`, which a gap also wakes. Two `Watches` against one service stayed a stated limit. Cause of the miss: the enumeration
  came in the fourth round. For a guarantee about orderings, the first brief asks for the enumeration.
- B2d, the chat operations in wire, 2026-11-06: 20:14 to main 20:42, 28 minutes, first gate passed (scoped, 2 minutes), review
  without a blocker, run beside the gate. Requests `chat.resolve`, `watch`, `unwatch`, `history` and `post`, their replies and the
  events `changed` and `status` join the one op declaration, so the generated admission fixtures cover them; the record's bounds
  now hold on decode. About 300 product lines against an estimate of 125, and 230 test lines. The admission suite would not start
  `sotd` outside the gate's container, on this computer or on the gate host, at the base as well; the hosted Linux run passed it
  on this commit. That run was red on macOS, on a chat socket test this commit does not touch (its own record follows).
- B2d's follow-up, 2026-11-06: 20:42 to main 21:01, 19 minutes, two fix rounds and a third short look, none with a blocker,
  every gate passed first time. A chat request now ignores an unknown field, so a payload grows by defaulted fields both ways; a
  refusal decodes without a code, as an old daemon's unknown-op answer has none; a newer daemon's service state, watch state,
  resolve state, post outcome or record origin reads as a fallback, never as the app's own post and never as a post to resend; the
  record's bounds have one copy, in wire, which chat uses.
- B2c's second follow-up, 2026-11-06: 20:13 to main 21:39, 86 minutes, a miss, stopped and written up here. 20 of change, then
  three rounds of review and fix (blockers 2, 1, 0), every local gate about a minute and every one passed first time, with a copy
  onto main between rounds since B2d landed beside it. Main's hosted Windows run was then red: the enumeration ran past the test
  step's five minutes, since each of its zero-bound waits paid a timer tick, about 15 ms on Windows, across 16,800 runs. It was
  fixed forward by a zero-bound wait that never waits for a tick, a cost of the platform that no local gate could show. A `Service` hands out one `Watches`, which alone can wait (exclusively, and the
  wait says whether it woke, timed out or saw a stop); a stop or a dropped service ends the claim for good, so no channel reads
  complete over a stopped service; the enumeration of a pump, a snapshot and a gap now runs the product's own take and wake.
  The first two rounds each found one more way a stop or a wait met a kept watch: a second waiter that stole the pump's wake and left a watch
  complete over a gap, then a watch kept past its service and only ever called against the next. Cause of the miss: the
  enumeration was asked of the pump, the snapshot and the gap, not of every public call. For a guarantee about orderings, the
  enumeration's steps are every public call, a stop, a wait and a drop included.
- The hosted red on cf029b92f, 2026-11-06: macOS failed `a_chatty_peer_that_never_answers_keeps_its_link` (a second link opened)
  in chat code that had passed every run before. Fix started 20:55, main 21:58, 63 minutes, a miss: 15 of diagnosis and change,
  two review rounds with no blocker, then a wait for the change beside it to land, since both touched the socket tests. The cause
  was proven by freezing the test process for 0.7 s: on resume the idle timer fires before the paused peer's next frame is read,
  and the client retires the link, as the idle rule says; CPU load alone never reproduced it. Every test that holds a bound on a
  measured duration now runs beside a ticker and is judged only on an attempt with no pause as long as its margin; the review
  found the reconnect-pacing test more exposed than the one that went red, which is why the class was swept in a second round.
  The product's behavior under a stall is a stated limit. Load found a second, unrelated failure, CHAT-FLOOD-CAP-UNDER-LOAD.
- The selection requirement, 2026-11-06: 22:26 to main 22:30, 4 minutes. The maintainer's answer to the selection plan (every
  recommendation taken) put its requirement into `requirements.md` in the words he approved, checked against them by a script;
  no reviewer read it, since the text was his. Scoped gate one minute, passed first time.
- The selection op on the wire, 2026-11-06: 22:26 to main 22:59, 32 minutes, a miss, timed from its builder's launch (first
  recorded from 22:31, which was not the start). `selection.set`, its reply and the one
  selection digest, every payload bounded at decode, built beside the chat's hub piece in another worktree. 100 product and 110
  test lines. The first scoped gate passed in two minutes; the review found one blocker, a test gap: the digest was compared only
  with itself, so a version hashing one byte per character passed, and fixed vectors now pin it to the UTF-8 bytes. A second
  review passed it, and the gate passed again.
- The secret scan's allowlist for a chat test fixture, 2026-11-06: 23:14 to main 23:31, 17 minutes. Main's hosted secret scan
  went red on the selection op's merge, from a made-up Slack app token in the chat hub piece's tests: the scan reads every
  pushed branch, and four unmerged branches of that piece carried it. Deleting those branches was refused as destructive and
  stays with the maintainer, so the value is allowed by its exact text under the app-token rule only, as the other test
  fixtures are; a full-history scan then found nothing. The same run's documentation job failed on a network reset during
  `npm install`, and its rerun was requested. The scan's timing is SECRET-SCAN-AFTER-PUSH.
- The chat hub piece, 2026-11-06: 22:26 to main 23:44, 78 minutes, a miss, stopped and written up here. `sotd` builds the chat
  service once with its other services, only on a daemon positively identified as the configured hub (topology's current load,
  decided before the chat configuration loads), and retires it through lifecycle; a non-hub opens no secret file. About 330
  product and 500 test lines. The first gate passed in 11 minutes before review, and each later gate passed first time. Three
  review rounds (blockers 1, 1, 0): the first found the hub rule untested against a listed non-hub and a retirement arriving
  between registering and starting lost, a product defect; the second found that the 400-try race test written for that fix
  could not fail while the contract said it could; the third, on a stated scope, checked the order pinned by a test-only hook.
  A made-up token in its tests meanwhile turned main's secret scan red through its pushed branches. Cause of the miss: the
  brief did not ask for a deterministic seam where two threads race. The release workflow, dispatched on its head (builds and
  smokes, no tag, no draft), passed whole: the static musl Linux build compiled the chat crate into `sotd`, the daemon booted
  and answered hello in an Ubuntu 20.04 container (glibc 2.31), and the Windows MSVC build passed with its artifact smoke and
  four install smokes, as did macOS. The first link of `sot-chat` into the daemon is proven on every release path.
- The selection check and its rendering, 2026-11-06: 23:50 to main 00:32 on 11-07, 41 minutes, a miss. Built in 7 minutes
  beside the chat's recheck in another worktree; about 145 product and 123 test lines, and nothing calls them yet. The first
  review's probes found the code right on every input and two rules no test pinned: the guard refusing a range whose start is
  not before its end (without it a reversed range panicked) and a 9,000 cap no input could reach, now an invariant the compiler
  proves to the unit. A file name's control characters now show as a question mark, and the truncation note counts characters
  while the cut counts UTF-16 units. The second review found no blocker; its two should-fixes ride the handler piece.
- The chat recheck, 2026-11-06: 23:50 to main 00:32 on 11-07, 41 minutes, a miss. Every chat action passes one admission that
  reads the row's current entry and the hub's mapping when it acts, so a removed or replaced row, the inert anchor and a pair
  the mapping no longer names reach no service; resolve joins the mapping with the service's status; unwatch has its own door
  that hands out nothing able to reach Slack. About 85 product and 250 test lines. The first review found no blocker and four
  should-fixes it made a condition of landing, among them an exempt action that handed the whole service past the recheck; the
  second found none. M3 is proven at the adapter; end to end it waits for dispatch. Cause of both misses: two review rounds of
  about ten minutes each and a ten-minute gate run in series, and a gate on the first versions, started before the reviews
  ended, held the gate host five minutes after both fixes were ready. The two landed together on one gate of the stacked
  changes.
- The fake Slack for the backend's tests, 2026-11-07: 00:41 to main 01:42, 61 minutes, a miss. `sot-chat`'s `test-support`
  feature exposes the fake Slack and `Http::for_test` to other crates' tests, and `sot-backend` enables it as a dev-dependency
  only. Two guards keep it out of a shipped build: a check the gate runs on every run resolves the workspace's release build
  for the release targets and fails when the feature is on, and the feature refuses to compile without debug assertions,
  whatever spelling turned it on. About 20 product, 90 script and 15 test lines, built in 7 minutes. Three review rounds
  (blockers 4, 2, 0); every blocker was in a text search of the release files for feature flags, or in the gate's pin of the
  check's self-proof, never in the resolution check; the captain was told before round 3, which replaced the search with the
  compile error. The first whole gate failed on the repo's portable-sed lint; the next two passed. Cause of the miss: the brief
  asked that every path to the feature be caught, closed or named, and the command-line path was caught with a text pattern
  that each round beat with a new spelling; a guard that reads no text closed it.
- The chat request ops, 2026-11-07: 01:45 to main 02:52, 67 minutes, a miss. `chat.resolve`, `chat.history` and `chat.post` run
  as jobs off the connection loop, their admission on the blocking pool, so a stalled Slack reply delays no ping or other op
  (M4); each passes the one admission, so a removed, replaced, remapped or anchor row makes no call on the fake Slack (M3 end to
  end); a post is sent once; `chat.watch` and `chat.unwatch` answer `unavailable` until their subscriptions land. About 190
  product and 330 test lines. The builder stopped at three minutes on a premise of the brief, taken from a review note and never
  run: the service's Slack address is fixed, so the backend could not reach the fake; one start seam taking a base URL was then
  exported under `test-support`, held out of shipped builds by the same guards. Every whole gate passed first time (three).
  Three review rounds (blockers 3, 1, 0): round 1 found no product defect and three false or stale record sentences; round 2
  found that the contract said all three ops run off the loop while the test held only a history, so `chat.post` placed on the
  loop left every server test green; the captain was told before round 3, which pinned the three placements and made the
  error-to-code map name every case. The export's leftover pin rode it: the release-features check's self-proof now shows the
  compile error. Cause of the miss: a brief premise no one had run, and a guarantee sentence over three ops with a test for one.
- The chat watches, 2026-11-07: 02:57 to main 05:27, 150 minutes, a miss. `chat.watch` and `chat.unwatch` run in the
  connection's loop, so the reply to a watch is written before the loop reads another chat event; one owner task holds the
  service's one `Watches`, runs each snapshot off the loop and routes `chat.changed` and `chat.status` to the connections that
  watch. A connection's watches end with it through a drop on its side, an unwatch ends only that connection's watch, every
  snapshot admits every watch on its channel again and releases each whose row went away, a busy snapshot is retried with the
  watch kept, and a stop reaches every watcher as `chat.status`. About 550 product and 770 test lines against an estimate of
  150 and a ceiling of 300 product lines; the builder did not stop at the ceiling, and the change landed whole, since a split
  after the build adds a gate and a landing. Built in 37 minutes; every scoped gate passed first time (three). Two review rounds
  (blockers 2, 0): round 1 found one product defect, a snapshot that stopped at the first watch with a current row, so a stale
  watch behind it kept its slot and its events, plus a stale ownership row and eight rules no test pinned; round 2 probed every
  order of three watchers and found no stale watch kept, and its one should-fix, a stop test whose idle-connection check read
  past events, rode a last two-line commit with the 32-channel tests' waits lengthened after they failed under heavy load.
  Cause of the miss: an estimate off nearly fourfold for a piece with ten guarantees, and two reviews of about half an hour
  each in series with a half-hour fix round.
- The chat watch tests' hosted red, fixed forward, 2026-11-07: 05:36 to main 06:13, 37 minutes, a miss. Main's hosted run on the
  chat watches failed the two 32-channel watch tests on Windows and macOS at their 30-second wait, while hosted Linux passed them
  in about a second. The cause was the test, not the product: its many-channel helper returned before the fake Slack socket's
  hello, and every hello latches a gap, so a snapshot begun or completed before it is told to resync; when the hello landed
  among the 31 watch requests, each later request began the flipped channels again, the fake saw 35 to 40 snapshots against 33,
  and the test's exact count was passed and never matched. The helper now waits for the hello, as the single-channel rig did,
  and the waits ask for each channel's complete state. Test lines only (12 added, 4 removed). The builder reproduced it at 7 of
  12 copies pinned to two CPUs and showed 600 clean runs after; the review confirmed by ablation that the hello wait alone is
  the cure (the complete-state waits alone still failed 15 of 36) and that the daemon tells a watch begun before the hello to
  resync. The last landing's longer wait had been a deadline raise on an unmeasured reading of CPU starvation. Scoped gate and
  a hosted run on the branch (43 jobs) passed first time; one review round, no blocker. Cause of the miss: a hosted run, a
  review and the gate in series after a 13-minute diagnosis.
- The watch tests' follow-up, 2026-11-07: 06:14 to main 06:40, 26 minutes, inside. Two tests pin the ordinary start of a
  daemon, a watch begun before the socket's hello: one whose snapshot completed before it and one whose snapshot was in flight
  across it are each told `chat.status` with the gap and the channel, and a repeat watch completes the channel; a semaphore in
  the tests' levers holds the hello. The complete-state wait and the hello wait are each one helper, which names its call site
  on a timeout, and the server contract's table names both tests. About 77 test lines added and 19 removed, no product change.
  Both scoped gates passed first time; one review round, no blocker; its two should-fixes rode the landing unreviewed (eight
  lines, the reviewer's own).
- The selection handler's first part, 2026-11-07: 06:44 to main 07:31, 47 minutes, a miss. The daemon serves `selection.set` on
  the connection loop: it resolves the workspace to its row and the node through the preview's resolver (so a link out of the
  root is followed as the preview follows it), reads at most the preview's 2 MiB of a regular file, checks and renders it, and
  publishes the row's `selection.json` whole or removes it; a clear, every refusal and a failed publish leave no file, and a
  removal that itself fails answers `publish_failed` with the old file kept. An accepted selection answers `held` until a leg
  carries the hook. The planned piece was split before launch: the replies that tell the window who will hear went to the next
  piece and the map of who set each file to the withdrawal piece. About 100 product and 205 test lines. The builder stopped
  at once on the session's brief, which listed an out-of-root link as a refusal the plan's resolver does not make; the plan
  stood. Two review rounds (blockers 2, 1): round 1 found no product defect, a failed removal and the regular-file guard
  unpinned and one contract sentence false; round 2 closed both by mutants, fuzzed the new strip of the root and found it
  cannot panic, and found one contract sentence false, which the session corrected without a third round. The first two
  scoped gates passed; the third, on the contract fix alone, failed one chat test no commit of the landing touched
  (CHAT-STOP-STATUS-UNDER-LOAD), and the landing went in on the gate of the byte-identical code. Cause of the miss: a brief
  premise of the session's own, two review rounds and twelve-minute gates in series.
- The selection replies, 2026-11-07: 07:38 to main 08:23, 45 minutes, a miss. The reply to `selection.set` tells the window
  who will hear: the handler's first check refuses `not_a_window` for any connection that is not a window's and changes
  nothing, before the state root and any row; a row whose agent kind takes no selection (one named list, `claude` and `codex`)
  is refused `no_agent` and its file removed; an accepted selection answers `shared` when the row's marker exists and `held`
  when it does not, and until the hook piece writes the marker every accepted selection answers `held`. The server holds one
  definition of a window (role `fe` with a non-empty name, the client's own declaration), set once from the hello on the
  connection's handler arguments; four earlier copies of the same rule call it, and the one that differs (the active window's
  lookup accepts an empty name) is stated. The relative path now comes from the files subsystem's own node-id rule. About 58
  product lines added and 20 removed, 96 test lines; the builder took 4 minutes. Two review rounds (blockers 1, 2): round 1
  found that `not_a_window` could never fire, since the plan's test for a window (a roster entry) holds for every control
  session and the table passed the flag as a literal; the fix put one definition in the server and pinned it by driving real
  connections. Round 2 found the product correct, a stale comment and an unpinned order, both fixed as it named them without
  a third round. All three scoped gates passed first time. Cause of the miss: a plan premise the brief carried unchecked, two
  review rounds and three ten-minute gates in series.
- The selection test on Windows, 2026-11-07: 08:25 to main 08:37, 12 minutes, inside. The hosted Windows job failed the
  selection handler's table at its absolute-path line, from the first part's landing on: the row's file is JSON, so a Windows
  path's backslashes are escaped and the test's search of the raw text for the path missed them; the exact rendering on the
  line before it passed. The row now reads the file as JSON, and a check renders a path with backslashes, which the old
  raw-text form fails on Linux. Test lines only (about 10), no product change. The scoped gate and the branch's hosted Windows
  shard passed first time; one review round, no blocker; its one should-fix, a contract clause about what the agent reads
  (the hook is unbuilt), was cut in the records commit.
- The selection withdrawal, 2026-11-07: 08:49 to main 09:47, 58 minutes, a miss. A row's selection file now names only a
  selection a live window connection of this process set, once the start-up walk is done. One process-wide map behind one lock
  holds each row's setting connection serial and file; the handler resolves and renders before taking the lock, which covers
  only the write and the map update. A connection's end (`ClientGuard::drop`, every exit of the connection included) removes
  the files its serial set and nothing another set; the start-up walk removes a row's file only when the map names no setter
  for it, so a share made before the walk reaches its row survives; a failed removal keeps its setter, so the setter's end or
  a later clear retries, and the next walk removes what is left. Connection serials became one process-wide counter, since
  the map's key must be unique across the process. The planned piece also held R11, the whole path through a test daemon; its
  half that reaches the agent's hook needs the hook, so it moved to that piece. About 105 product and 120 test lines; the
  builder took 6 minutes. Two review rounds (blockers 1, 0): round 1 found the suite intermittently red (18 of 150 repeats),
  since each test roster started its serials at 1 and a test connection's end removed other tests' files; the cause was
  twofold (the per-roster counter and the tests' own constant serials), measured at 20 of 150 before and 0 of 160 after.
  Round 2 repeated the filter 300 times clean. Both scoped gates passed first time (the first on luck, given the red the
  review found). Cause of the miss: two review rounds and two ten-minute gates in series after a build of 6 minutes.
- From here on (2026-11-07 10:44) a landing's time is recorded as where its minutes went, with no half-hour mark and no miss;
  the maintainer's standard that no code change takes an hour stays.
- The selection variable, 2026-11-07: builder launched 10:06, main 10:49 (5f73bd0f8), 43 minutes. Every agent leg a row's
  supervisor starts carries `SOT_SELECTION_FILE`, its row's state folder plus `selection.json`, in a form a Git Bash shell
  reads on Windows (forward slashes, a verbatim prefix removed by platform's `simplify_verbatim`); no nested leg inherits it:
  the variable is on the nesting scrub list that `sotd agent-exec` and a row spawned inside a row apply, and `ccx` drops it
  unless started with `--capsule`, which the daemon passes for a Codex row's own leg. The spawn's scrub-then-row-pairs order
  is one function a test pins; a real daemon's session test pins the folder. Before the first commit, the plan's premise
  that Claude Code shows a prompt hook's message and passes its context to the model was run on Linux (2.1.319): it held,
  a message queued during a turn runs the hook when it is sent, and a cleared selection stays in that conversation's history.
  About 50 product and 75 test lines. Where the minutes went: the build 5 (10:06 to 10:11, beside the premise run); three
  review rounds of 8, 10 and 7 minutes (blockers 1, 0, 0); three fix rounds of 2, 1 and 1 minutes; three scoped gates of 8,
  10 and 10 minutes, each beside its review; one hosted branch run beside the third, for the Windows-only test. Round 1
  found the plan's premise false that `ccx` is only a nested launcher: it is also a Codex row's own leg, so the first
  version stripped the variable from every Codex row; the fix pins both ways by running the real `ccx`. Round 2 found the
  real-daemon assertion composing its own path while the leg gets the canonical state folder, which on Windows is verbatim
  and would have given `//?/C:/...`; a third round, bounded to that fix, ran on the session's decision. Its two text
  should-fixes ride the next agents change.
- The session start after a clear, 2026-11-07: builder launched 10:51, main 11:36 (cfa67f9ab), 45 minutes. A regression
  seen by the maintainer: the hook entries that ran the comm session start after `/clear` and a compaction were lost when the
  hooks moved into the launch recipe. Every Claude row leg's `--settings` now carries SessionStart on `clear` and `compact`;
  the hook runs a read-only session start that prints the handle, the line naming the handoff, the open question and the
  unread count, joins nothing and writes nothing, so the row's work-state survives a clear. It stands down when comm hooks
  are off, sends a refusal's reason to stdout and always exits 0; it lives with the registry and the installer ships it flat.
  A `/resume` typed in a live row runs nothing, and rows started before the update get it at their next start. About 50
  product and 150 test lines. Where the minutes went: the build 8; two review rounds of 16 and 13 minutes (blockers 1, 0);
  one fix round of 5; two scoped gates of 10, each beside its review. Round 1 found that the first form re-joined the
  session, and a join writes a fresh registry entry that keeps only the open question, so a compaction in mid-turn ended the
  row gray and dropped a stamped wait; the fix found the join records nothing a clear changes and made the start read-only.
  Three should-fixes are left for a later messaging change: the read-only start's tail repeats the full start's (two of its
  lines unpinned), its unread line takes the inbox lock, and its failure line reuses wording about sending.
- Destroying a session, 2026-11-07: builder launched 10:56, main 11:55 (fb209be81, 35bd32680, 201ba89b5), 59 minutes. Seen by
  the maintainer: destroying a session left the window in between. The window's own destroy bounced to the default row, and a
  destroy learned from a listing (another window, the command line, a row's end, another computer) never compared the list
  with the selection, so the view stayed on a session that no longer existed. One decision both paths call now moves the
  view to the next session in the Sessions list, below else above, across computers, and shows the no-session state with an
  empty pane only when no session remains; destroying another session changes nothing. About 230 product and 160 test
  lines. Where the minutes went: the build 6; three review rounds of 11, 12 and 14 minutes (blockers 1, 0, 0); fix rounds of
  4 and about 20 (the second added the move across computers, the session's decision, and a native fixture that runs only in
  the hosted release gate); two scoped gates of 2 minutes; moving the commits onto a main that had moved, about 3. Each round
  found real defects: the last session left its dead pane painted, two quick destroys could land on a row already gone, the
  wiring was unpinned, and a pending destroy's note lived too short or too long. The third round's six should-fixes are the
  follow-up below.
- Two tests that passed only on a slow run, 2026-11-07: builder launched 11:38, main 12:05 (f1738deba), 27 minutes. The gate
  is to run its test jobs 20 at a time; measured at 20, the quarto shutdown test left its stub sleeper alive past its end
  (the gate's leftover check failed) and the dropped-chat test read the listener's count before it fell to one. The sleeper
  now waits on a file the test removes, and the test asserts it gone; the chat test polls the count to one within its bound.
  Test lines only, about 13. Where the minutes went: the build 5; one review round of 21 minutes, no blocker, with 50-run
  loops under load; two scoped gates of 3 and 2 minutes, the second at 20 jobs. Under extreme starvation the quarto test
  failed 4 of 30 at its unchanged five-second start bound, a note. From this landing the gate runs 20 jobs at once, or 10
  when the build server's load is above 32 at the start, and its user-manager tests run beside the release gate.
- Destroying a session, the follow-up, 2026-11-07: builder launched 11:56, main 12:14 (6afa7e579), 18 minutes. A destroy's
  note ends when its row is known alive (a kept answer, a refusal, a lost connection to that computer); the pane is emptied
  before the view moves to a neighbor that must still attach, so the destroyed session's screen is never shown; the cleanup
  of rows a listing drops is keyed by computer and name as given; the manual and the window's contract say the order the
  code uses. About 90 product and 130 test lines. Where the minutes went: the build 4; one review round of 13 minutes, no
  blocker; two scoped gates of 2 minutes at 20 jobs (the second after moving the commit onto a main that had moved). Its
  three should-fixes are test pins: the pane clear before the move, a lost link clearing only its own computer's notes, and
  one native-fixture assertion that cannot fail. The two native fixtures run only in the hosted release gate.
- The conversation that held the seven landings above from the selection variable on (id 6113927f-2127-4aef-847a-70da25d024b3,
  10:00 to 12:15) ends here, at about 465K tokens. Besides the landings it ran the diagnosis of the trust entries lost at an
  account move (a measured lost update), two plans (the shared test tool with the test-run cut, and drawing in the preview
  pane, whose three questions wait on the maintainer) and the change of rules at 10:44 that dropped the half-hour mark.
- The bash 3.2 run covers what changed, 2026-11-07: builder launched 12:20, main 13:13 (d7f56463a, e7188007c, 2d0123583), 53
  minutes. The daemon test run is to come down toward the maintainer's four minutes; in a change that brought the shell
  suites, one serial job ran every hermetic suite again under bash 3.2, 509 to 532 s of the run. In a scoped run the parse and
  scan checks now run as one job when a file under the three shell folders differs, each selected suite runs under bash 3.2 as
  its own job when a non-markdown file there differs, and with neither nothing runs; a whole run emits all of them, and
  `under-bash.sh` with no option still runs everything in series for the release gate. About 75 script and 55 test lines.
  Where the minutes went: the build about 5; two whole gates of 251 and 249 s to test that the suites can run beside each
  other and their bash 3.2 twins (they could); two review rounds of 17 and 9 minutes (blockers 0, 0); fix rounds of 2 and 1
  (the second comments only); two more whole gates of 297 and 293 s. Round 1 found the suite order changed by a sort and the
  decision's use and both new modes unpinned; round 2 found two false comments and a guard, older than this change, that let a
  run pass with no bash 3.2 build: the follow-up below. A whole gate run took about 10 minutes before this landing and about
  4 to 5 after it.
- A selected bash 3.2 job never passes by being skipped, 2026-11-07: builder launched 13:13, main 13:38 (884716511, 0a0b733c5,
  f08b7973f), 25 minutes. The decision takes the build script's path, builds bash 3.2 itself and returns a failure naming the
  build when any job is selected and no bash 3.2.57 results; the main flow is one call that exits on it. About 15 script and
  45 test lines. Where the minutes went: the build 2; two review rounds of 8 and 5 minutes (blockers 0, 0); fix rounds of 2
  and 1; three whole gates of about 4 minutes. Round 1 found the code right and the tests weak (a text check missed a skipped
  call, a "builds nothing" case checked nothing, any bash was accepted); the tests now run the gate's own decision lines over a
  stub build that counts its calls, and only 3.2.57 passes.
- A test holds a thread at a marked line, in one process, 2026-11-07: builder launched 12:21, main 13:51 (a0226104e, 175fcc871,
  c37b8bbfd), 90 minutes, past the maintainer's hour. Platform's `hold_point!` and `hold_point_async!` mark a line; a test's
  arm holds arrivals by ticket until it releases them; every test-side wait is bounded at 30 s and a held arrival gives up
  after 60 s and fails the arm by name; no product-side path panics or refuses; a build without debug assertions evaluates no
  key and keeps no point name. One test-only dev-dependency line (tokio's test clock) in platform's manifest, the session's
  decision. About 420 product and 330 test lines. Where the minutes went: a premise stop of 4; the build 10; three review
  rounds of 16, 26 and 14 minutes (blockers 1, 1, 0); fix rounds of 8, 3 and 1; three platform gates of about 3 minutes; a
  hosted branch run for Windows and macOS; one move onto a main that had moved. Why past the hour: round 1 found a refusal
  inside a task gave a false green (the session then deleted the refusals that guessed a thread's kind from its name); round 2
  found that round 1's fix for a release-build warning broke the release compile of a keyed point, in a profile no gate
  builds. Round 3's should-fix and gap are the follow-up.
- Longest jobs first, 2026-11-07: builder launched 13:38, main 14:18 (f0f9164b1, 66f035393, b34caebc5, ceeb76f96), 40 minutes.
  The pipeline starts unmeasured jobs first, then the rest by their last measured time, longest first; times per target in
  `rc-gate-times.tsv`, keyed per job (a test binary by its target name, a shell suite by its path); the hand list `SLOW_FIRST`
  is gone. About 40 script and 80 test lines. Where the minutes went: the build 4; two review rounds of 13 and 10 minutes
  (blockers 1, 0); fix rounds of 4, 1 and 2; whole gates of 309 and 261 s (the first run on a target wrote an empty times
  file, round 1's blocker, seen on the build server), 331 and 236 s (the measurement: the first fully ordered run took 236 s
  against 249 to 261 unordered), and 237 s to land; the gate's own suites run by the session, since the local gate does not
  run them. One extra fix round came from the session committing while the builder still applied a follow-up note.
- A hold point has one form in both profiles, and a held ticket whose waiter is lost fails its arm, 2026-11-07: builder sent
  13:51, main 15:17 (91f3445f6, 6ffe29977, a7017b439), 86 minutes, past the maintainer's hour. Both profiles expand a point to
  `if ON { arrive(..) }` and each arrival function has one signature with a profile-dependent body, so no release stub can
  drift; a held async arrival waits on a blocking task, and a ticket still held when that task is lost (cancelled, or its
  runtime dropped) records its own state and fails the arm by name. About 60 product and 40 test lines net. Where the minutes
  went: the build 5; two review rounds of 17 and 25 minutes (blockers 1, 0); fix rounds of 5 and 3; three platform gates of
  3, 2 and 2 minutes; one move onto a main that had moved; the session's move to another account, which ended the builder
  (a new one took the last round). Why past the hour: round 1 found the gap this change existed to close still open (its new
  test passed on the old code too), and round 2 named three more fixes; a multi-thread runtime-drop test was deleted because a
  race in the runtime's shutdown decides it.
- A test holds a child process at a marked line, 2026-11-07: builder launched 15:21, main 16:35 (6 commits replayed as far as
  ee0c5b650), 74 minutes, past the maintainer's hour. A child started with `SOT_TEST_HOLDS` is held by the same arm, tickets
  and bounds as in one process: tickets numbered across every process sharing one folder by an exclusive create; an arm, a
  release, the arm's drop, a give-up and a lost waiter are files; nothing in the folder is deleted, so Windows never meets a
  file another process holds open. Every test daemon gets its own folder. About 300 product and 300 test lines. Where the
  minutes went: the build 16; two review rounds of 23 and 22 minutes (blockers 1, 1); fix rounds of 4 and 2; three gates of
  about 3 minutes; two hosted runs on the branch for Windows and macOS. Why past the hour: round 1 found a child whose wait
  was lost could pass its test, the same class the in-process follow-up had fixed; round 2 found that two of round 1's
  suggested deletions were load-bearing (the 60 s cap on a child's give-up, and the check that keeps arrivals after an arm's
  drop from writing files). Both are back, each with a fast test.
- A drawing has one shape, one bound and one raster, 2026-11-07: builder launched 15:56, main 17:01 (516b96652, a3cafa8ee and
  the contract's two sentences, replayed as far as dbc10f53a), 65 minutes, past the maintainer's hour. The first piece of the
  approved drawing requirement: `selection.set` carries an optional drawing beside the text selection, refused when both are
  set, empty or past 16384 points, and a request without it decodes as before; `sot_protocol::ink` rasterizes a drawing at no
  more than 2000 pixels on the long side, the same mask whatever order its segments are painted in, so the window and the
  daemon will draw the same ink. About 145 product and 200 test lines. Where the minutes went: the build 13; two review
  rounds of 25 and 15 minutes (blockers 1, 0); one fix round of 4; three gates of about 4 to 5 minutes. Why past the hour:
  round 1 found the raster painted each segment's whole bounding box, so a drawing at the wire's bound took 95 s; it now
  paints each row's span (about 5 s for random strokes, 13 s at worst) and a test counts the pixels visited. The stroke cap
  was deleted (the point bound holds it), and the contract states that a daemon built before this field reads a drawing with
  no selection as a clear.
- The conversation that held the nine landings above from the bash 3.2 run on (id 1f0479d4-c997-4b82-9118-7acfff5c4dc3, from
  12:17, moved to another account at 14:37 on the maintainer's word) meant to end here at about 17:10; its clear was refused,
  so it went on and holds the landings below too. By here it had taken the maintainer's answer on drawing (the requirement
  and its decisions are in), found that the local gate never runs its own suites, and found that a review's list of
  deletions is a claim to check: two such deletions were load-bearing.
- The chat watch's ordering hook is a hold point, 2026-11-07: builder launched 17:10, main 18:22 (7ae923a93, 1a84f1f6b), 72
  minutes, past the maintainer's hour. The chat watch's test-only closure is gone; its two ordering tests arm the shared hold
  point `chat.watch.between`, keyed by their own hub. About 15 product lines removed. Where the minutes went: the build 5;
  one review round of 10 minutes (blocker 0) and a comment fix of 1; two gates red on a chat stop test this change does not
  touch, and the wait for that test's fix (below); one gate of 2 minutes stacked on it. Why past the hour: the unrelated red.
- The chat stop test waits for the stop it asserts, 2026-11-07: diagnosis 17:19 to 17:58, builder launched 17:59, main 18:22
  (e08b1e4fc), 23 minutes from the builder. The test failed three gates in a row under load: lifecycle's retire returns at
  its deadline whether or not its step thread has asked the chat to stop, and the test read a report of incomplete as a stop
  already asked. Test lines only: a bounded wait for the stop to begin, and a second pass that forces the loaded order.
  Where the minutes went: the diagnosis 39 (it reproduced the red under load on a second build server); the build 5; one
  gate of 2 minutes; one review round of 14 minutes (blocker 0) beside the stacked gates.
- The durable write creates its temp file fresh, 2026-11-07: builder launched 17:37, main 18:23 (a3cc57126 and 7d5cbab5f,
  replayed as 5c2be032b), 46 minutes. Found while reviewing the drawing's picture: platform's durable write now removes any
  entry at its temp name and creates the temp with an exclusive create that never follows a link, for every caller of
  `write_durable`. About 15 product and 70 test lines. Where the minutes went: the build 4; one review round of 23 minutes
  (blocker 0) and a test pin of 2; gates of 2 and 4 minutes; a hosted run on Windows and macOS.
- The times of the eight entries below were corrected on 2026-11-08 from each brief's file time (the launch) and
  each landing commit's time (main). The step minutes first written here came from session notes whose clock ran 20 to
  80 minutes ahead, and are removed; the gate times are the gate's own.
- A child's file that a test polls for is renamed into place whole, 2026-11-07: builder launched 18:46, main 19:05
  (bf04197f6, fe6291036), 19 minutes. Main's hosted macOS run failed the hold tool's two-children test, which read a
  child's pass file between its create and its write (HOLD-CHILD-PASS-TORN); the window's exit-process fixture had the same
  shape. Both children now write a part name and rename it into place through `publish_noreplace`. Test lines only. Where
  the minutes went: the build and a second site; one review round (blocker 0) and its fix; gates of 2 and 2 minutes.
- A write beneath a root follows no link (Linux and macOS), 2026-11-07: builder launched 18:43, main 19:46 (bfbb8b524,
  56f7577d7, 7a566efb6, 1a46fdec1), 63 minutes, past the maintainer's hour. Platform's guarantee 17: `write_beneath` takes
  a root that is its own canonical path, opens it and each folder below relative to the one before without following a
  link, creates its temporary file exclusively under a fresh name, and renames and syncs within the same folder. No caller
  yet; the drawing's picture is the first. About 155 product and 230 test lines. Where the minutes went: the build and its
  red table; three review rounds (blockers 0, 0, 0) and three fix rounds; three gates of 2 minutes; three hosted runs on
  the branch beside them. Why past the hour: each round found a should-fix worth its
  time: the root's rule (first its spelling, then the canonical path), the folder syncs on macOS (now std's, which flushes
  the drive), a conversion moved before the first call, and the error a root that does not resolve answers. A hosted run
  of the next piece's two-writers test then found BENEATH-SUPERSEDED-WRITER-ERRS in this one.
- The endpoint gate's stubs are ended with their children, 2026-11-07: diagnosis 18:58 to 19:52, builder launched 19:52,
  main 20:12 (4ed49a71d, 61874b765), 20 minutes from the builder. Two local gates of the wake's change failed on two
  `sleep 30` processes alive at the census (GATE-LEFTOVER-ENDPOINT-STUBS); the diagnosis found them on every run of main's
  endpoint gate suite alone. Test lines only, and the stub pids renamed so the existing scan pins the fix. Where the
  minutes went: the diagnosis (on a second build server); the build; one review round (blocker 0) and its fix; gates of 2
  and 2 minutes. The review also found BASH32-RANGE-LOCALE and COMM-SUITES-BASH-CLAIM.
- The wake's test seams are hold points, 2026-11-07: builder launched 18:26, main 20:15 (4666d73ce, 5ed658e9b,
  43509908f), 109 minutes, far past the maintainer's hour. Two test variables a release build read are gone; the wake
  marks `comm.wake.hold`, `comm.wake.final_ok` and `comm.wake.done`, its tests arm them on their own folder, three fixed
  holds of 6 to 9 s became held arrivals, and the typing guard is released before `done`. About 25 product lines removed.
  The whole wake suite still takes about 635 s in one process: the absence sleeps are the next piece. Where the minutes
  went: the build; two review rounds (blockers 1, 0) with mutant runs on a second build server, and two fix rounds; four
  gates of 2 to 3 minutes, two of them failed by the endpoint suite's leftover above, whose
  diagnosis and landing it waited for. Why far past the hour: that leftover, and round 1's blocker: the run-fence test
  could pass under its mutant when the restart landed just after a dial of the attempt's client. It now waits the
  client's redial cap after the new run shows, a bound rather than a hold (WAKE-REATTACH-BOUND). Its second gate also
  failed the sotd unit tests once, with its log lost (GATE-KEEPS-NO-FAILED-LOGS).
- The write beneath a root keeps its rule while entries inside the root change, 2026-11-07: builder launched 19:49, main
  21:07 (3be61ccb9, 5e9a3a0c4, d79396550, 0cf4858d4, 53da9e1a3), 78 minutes, past the maintainer's hour. Tests change
  folders and names at each step of the write (a folder swapped before and after its open, one with another below it,
  one removed, a missing folder made and then changed, the temporary file replaced at its create and after its write, a
  link planted at the final name, two writers of one name); a step before a folder's make lets a test reach that
  ordering; the check after the rename is deleted, so Ok means the entry at the temporary name was renamed into place
  (BENEATH-SUPERSEDED-WRITER-ERRS). About 10 product lines and 290 test lines. Where the minutes went: the build; two
  review rounds (blockers 1, 0), the first with an addendum; three fix rounds; four gates of 2 minutes; two hosted runs
  on the branch. Why past the hour: round 1's blocker (the two-writers test red with no
  fault: the check's true error, and stale handles on a network home), then a reversal from keeping the check to
  deleting it once the reviewer showed it changed only the answer.
- The chat watch test removes its row while the owner's snapshot is held, 2026-11-07: diagnosis 20:27 to 20:52, builder
  launched 20:52, main 21:19 (585800d2f, e94a35239, 1944cb5c0), 27 minutes from the builder. Main's hosted macOS runs
  failed a chat watch dispatch test in 3 of 7 runs (CHAT-WATCH-STALE-SLOT): the owner's snapshot could check the row
  before the test removed it. The snapshot marks `chat.watch.snapshot` and the test removes the row while it is held.
  About 5 product and 9 test lines. Where the minutes went: the diagnosis (3 failures in 883 runs on a second build
  server, every run with a 300 ms delay); the build (500 runs, none failed); one review round (800 runs, blocker 0); gates
  of 2 and 2 minutes; one hosted run on the branch. The diagnosis also noted CHAT-TRANSIENT-WAITS.
- The wake tests count looks instead of sleeping, 2026-11-07: builder launched 20:25, main 21:53 (ddb045fd7, 75fb56788),
  88 minutes, past the maintainer's hour. The wake marks `comm.wake.looked` per row handle where a tick ends its
  decision; each absence test waits for two more looks of its row instead of a span of the clock; the stub writes a
  marker when its echo is shown; a unit test pins the repeat interval, which the old sleeps had caught. The whole wake
  suite went from about 635 s to 529 s in one process. About 10 product and 60 test lines. Where the minutes went: the
  build and the fix, each with mutant runs and a whole 9-minute wake suite on a second build server; two review rounds
  (blockers 1, 0); three gates of 2 minutes. Why past the hour: each builder round ran
  the slow suite whole, and round 1 found the repeat interval left unpinned by the conversion.
- The write beneath a root on Windows, 2026-11-07: builder launched 21:10, main 22:49 (eba799524 to 708bfcfc6, seven
  commits), 99 minutes, far past the maintainer's hour. Each folder is opened relative to the one before with
  `NtCreateFile`, an entry whose reparse tag is a name surrogate refused; the temporary file is created new, held against
  rename, and renamed by its handle within the folder; a relative root is refused before any call on every system; three
  `windows-sys` features added, no new crate. About 160 product and 200 test lines. Where the minutes went: the build;
  no Windows computer here has a Rust toolchain, so every Windows answer was a hosted round (four rounds, queue
  included); two review rounds (blockers 1, 0: a one-character final name was refused, its rename information shorter
  than the kernel requires) and four fix rounds; two sets of probes, each a fault on a scratch branch that must turn its
  named test red on Windows (the first set on whole matrices, cut short at the runner limit; the second on a one-job
  workflow, all eight red); one whole gate of 255 s. Why far past the hour: the hosted rounds.
- The agent's picture and the crop are written beneath the project root, 2026-11-07 to 08: builder launched 22:58, main
  00:36 (0f4c3dc44 and 1ae9109a7, the drawing's picture from its branch, then e15c894a7, 4b46319b9, f93a49dce, 73ef59e35),
  98 minutes, past the maintainer's hour. The daemon's picture (the figure with the person's ink, at
  `.sot/captures/ink-<row id>.png`) and the preview's crop write through `FilesMode::write`, which passes the workspace's
  canonical root to platform's write beneath a root; their sources open only a regular file, through platform's new
  `host::open_regular`, on which `read_regular` is now built; the crop picks its decoder from the file's bytes. About 60
  product and 150 test lines with the picture's own. Where the minutes went: the build with a stress probe on a second
  build server (about 21 million swaps of the captures folder against 2,000 writes, none outside); three review rounds
  (blockers 0, 0, 0), each with its own probes, and three fix rounds; four gates of 2 minutes; three hosted runs on the
  branch. Why past the hour: the rounds each found a test that did not pin its rule, and round 2 moved the regular-file
  open into platform so it has one owner.
- The window's save is written beneath the project root, 2026-11-08: builder launched 00:47, main 01:57 (79a2924e5,
  5fadddd2b, 3672c3d5c), 70 minutes, past the maintainer's hour. `file.write` checks its version through the read
  resolver and writes through `FilesMode::write`; the old writer with its fixed temporary name is deleted; a save at a
  name that is a link, or through a link at a folder of its path, is refused `bad_node_id` and writes nothing, the link at
  the name before any version check. About 65 product lines added and 78 removed, and 89 test lines. On Windows a save of
  a file another program holds open now fails where the old writer's rename replaced it (WIN-SAVE-HELD-OPEN). Where the
  minutes went: the build with a stress probe on a second build server (4,321 swaps of a folder of the path against
  1,000 saves, none outside); two review rounds (blockers 0, 0) with probes and mutants, and two fix rounds; three gates
  of 2 minutes; two hosted runs on the branch. Why past the hour: round 1 took 39 minutes (00:54 to 01:33: its probes,
  its mutants, and a disassembly of the Windows standard library's rename, which found the held-open difference), and
  round 2 found the contract paragraph wider than the code, which took a second fix round.
- On Windows a final name held open with delete sharing is replaced, 2026-11-08: builder launched 01:43, main 02:15
  (2658a328d, 4ec7bced6, 824416005; the first round's d4127decb moved onto main), 32 minutes. The write beneath a root
  renames by the temporary file's handle with the classic replace and, when that answers access denied, again with a
  POSIX-semantics replace, as `std::fs::rename` does; a name held without delete sharing still fails after the retry
  window, with the classic answer. A link at the final name, to a file or a folder, is now replaced and never followed
  on every system: the second call replaces a junction or a directory symlink there, as Unix's rename already did.
  Closes WIN-SAVE-HELD-OPEN. About 14 product and 46 test lines. Where the minutes went: the build (2 minutes); the
  hosted branch run, which showed the junction at the final name replaced (round 1's blocker); two review rounds
  (blockers 1, 0) and two fix rounds; five one-job Windows probes (each new case red on main, every beneath test green on
  the change, the directory symlink case red by name); two gates of 2 minutes.
- The window's new folder is created beneath the project root, 2026-11-08: builder launched 02:18, main 03:02
  (0ced502a3, 84485924a, aa01be3f2), 44 minutes. Platform's `create_dir_beneath` shares the write's one walk per system
  (the root and each parent opened relative to the one before, following no link) and creates the last name relative to
  its parent, so an entry of any kind at the name is `AlreadyExists` and is never followed; the parent is synced.
  `dir.create` calls it through `FilesMode::create_dir`: a link or a file at a folder of its path answers `bad_node_id`,
  and a link at the name itself now answers `already_exists` (it answered `bad_node_id` before); every other reply keeps
  its code, through one files-mode lookup that `file.read`, `file.write`, `file.delete` and `dir.create` share. The
  confined resolver now serves the delete alone. About 175 product lines added and 112 removed (the walk shared), and
  132 test lines. Where the minutes went: the build (7 minutes) with a stress probe on a second build server (621 swaps
  of a parent against 1,000 creates, none outside); two review rounds (blockers 0, 0), the first with 19,000 swap calls
  of its own, and three fix rounds (the last text only); three Windows probes and one hosted run on the branch; three
  gates of 2 minutes.
- A concept note is written beneath the project root, 2026-11-08: builder launched 03:05, main 03:31 (68d296149,
  3968b8969), 26 minutes. `ConceptStore::write` keeps its string rule and reply path and writes through platform's write
  beneath a root, which creates the `.concept` folders and takes a fresh temporary name; its own temporary-file writer
  and `create_dir_all` are deleted. A refused note answers `concept_write_failed`, as before. Platform's guarantee 17 no
  longer lists its callers; the integration table's row is the one list. About 12 product and 58 test lines. Where the
  minutes went: the build (3 minutes); one review round (blockers 0) with swap probes on local disk and the network
  home, and one fix round of text and test names (FE-CONCEPT-SAVE-SILENT and FILES-CONCEPT-NAME-RULES noted); one hosted
  run on the branch; two gates of 2 minutes, and one stray gate of the first commit run by mistake.
- The foreign-peer row test reads the close whichever comes first, 2026-11-08: red seen on main's hosted macOS run at
  03:43, builder launched 03:44, main 03:57 (d1dc8f8f3, 1bb28a4c0, 01c49d74a), 13 minutes from the builder. Main's
  hosted run for 3968b8969 failed `a_peer_of_another_uid_is_dropped_at_accept` on macOS: the server dropped the foreign
  peer before the test set its read timeout, and xnu refuses a socket option on a socket shut in both directions
  (`sosetoptlock`), so the option call answered EINVAL. The test now takes that answer on macOS as the close having come
  first and still reads the close; Linux keeps the loud failure. About 8 test lines. Where the minutes went: the build;
  two one-job macOS probes with a sleep that puts the drop first (red on the old test, green on the new); one review
  round (blockers 0), which found the kernel rule and a second record of macOS's refusal that disagrees
  (MACOS-SOCKOPT-RECORDS noted); two gates of 2 minutes.
- The REPL's figures are written beneath the project root, 2026-11-08: builder launched 03:35, main 04:25 (318531952 and
  48162048e moved onto main as eb1dec5d9 and a9f4edfa4), 50 minutes. `repl.execute` writes each figure through the
  workspace's `FilesMode::write` (folders created, a fresh temporary name, no link followed); a figure that cannot be
  written is logged and ends the spill, and the reply now carries the figures written before it (it carried none on any
  failure before); the reply's paths keep their form. About 46 product lines added and 23 removed, and 62 test lines.
  Where the minutes went: the build (14 minutes); one review round (blockers 0) with swap probes (main's spill wrote
  outside the root under them, the change never), and one fix round (the kept figures tested, a log assertion tied to its
  run, the records placed with their owners, REPL-FIGURE-SILENT noted); one hosted run on the branch; two gates of 2
  minutes, the second after the move onto main past the capsule test's landing.
- A record is written relative to its folder, opened once, 2026-11-08: builder launched 04:28, main 05:20 (2d00dba1c,
  e568e0521, 8f0315c28), 52 minutes. `write_durable` opens the record's folder once, by path, following a link, and
  only as a folder (a file, pipe or device there answers at once); the stale `<name>.tmp`'s removal, the exclusive
  create, the write and sync, the rename and the folder's sync all run relative to it, through the steps the write
  beneath a root already had, factored into one `write_in_folder` (the temporary name fresh for the write beneath a
  root, fixed for a record). On Windows the by-handle rename with its held-open fallback and the folder's flush replace
  the path rename, and the stale name is deleted with POSIX semantics. About 137 product lines added and 76 removed, and
  83 test lines. Where the minutes went: the build (4 minutes); two review rounds (blockers 1, 0: the folder opened
  without `O_DIRECTORY`, so a pipe at its path would hold the write) and two fix rounds; three hosted runs on the branch
  and four one-job Windows probes (the stale name held open red on the first commit; one probe showed a Windows check
  pinned nothing); three gates of 2 minutes. NOREPLACE-NFS-EINVAL noted.
- On Windows the relative open refuses a file at a record's folder by itself, 2026-11-08: decided 05:20, main 05:25
  (f06e68542), 5 minutes. The check P8's second round added pinned nothing (its test passed on Windows without it), so
  it, its import and its comment are deleted. About 6 product lines removed. One Windows probe, one gate of 2 minutes.
- The scratch guard test's probes write their files whole, 2026-11-08: red seen on main's hosted Windows run at 05:33,
  diagnosis launched 05:34, builder 05:52, main 06:08 (366a34551, ebc49bc19, 29ac38c46), 35 minutes from the red. The
  concurrent-runs case of `test-scratch-guard.ps1` polled a file its long probe was still appending line by line with
  `Add-Content`, which opens with write sharing only, so an append that met a poll read failed and the probe exited 1. Each
  probe now writes its file whole under another name and renames it into place, the daemon probe's later line is appended
  with sharing for readers, and the failure details print what each check tested and the run's stderr. About 30 test
  lines. Where the minutes went: the diagnosis (17 minutes, from PowerShell's own source); one-job Windows probes with a
  patch that holds the file open as a poll read does (red on the old test, green on the new, three times through the
  rounds); one review round (blockers 0) and two fix rounds, the second for an unquoted string the session caught that
  would have run as a command; two gates of 3 minutes. SCRATCH-GUARD-RMDIR-STOP noted.
- The rows' activation barrier is on the hold tool, 2026-11-08: builder launched 05:29, main 06:30 (a409f7a3a moved onto
  main as 4214e54e3), 61 minutes, a minute past the maintainer's hour. `SOT_TEST_ACTIVATION_BARRIER` and its markers give
  way to the points `rows.activation.start`, `rows.watchdog.restart`, `rows.activation.wait_for_settle` and
  `rows.activation.completed`; an ordering a test claims that no longer holds now fails the test where the barrier timed
  out after 30 seconds and went on. About 8 product lines added and 69 removed; the tests about 64 added and 117 removed.
  The tests take as long as before (84 and 11 seconds): no passing run waited on the old timeout. Where the minutes went:
  the build (26 minutes: the capsule workspace suite runs about 9 minutes here and ran whole, with a mutant per point);
  one review round (blockers 0), which ran the suites on old and new trees (30 minutes); one hosted run on the branch; two
  gates of 2 minutes, the second after the move onto main past the scratch guard's landing. Why past the hour: the suite's
  length, run whole by both builder and reviewer.
- The watchdog-first test arms no point it does not need, 2026-11-08: decided 06:33, main 06:39 (3c3e8f718), 6 minutes.
  The activation landing's review showed the test's `start` arm forced nothing (the guard and the backoff line order the
  test); the arm, its wait and its release are deleted, and one comment is re-wrapped. 3 lines added, 5 removed. One gate.
- The spawn suite's stub daemon answers the host query, 2026-11-08: builder launched 06:34, main 07:06 (af43bea4c moved
  onto main as 376cca8ff, then 23c7a4522), 32 minutes. Each spawn in `test-spawn-capsule-workspace.sh` asked the stub
  daemon for its host (`version.query`, the first step of `comm-spawn.sh`), which the stub never answered, so every spawn
  waited out the send window of 10 seconds and then took the local path. The stub now answers with the host the suite
  pins (`SOT_SELF_HOST`), and a new case in `test-spawn-remote-no-local-row.sh` pins that a daemon declaring no host stays
  local, the path the old wait had exercised by accident. The suite went from about 225 seconds to 29 on a second build
  server, all 17 cases kept; no other suite's stub misses the query. About 25 test lines. Where the minutes went: the
  trace (9 minutes, through a trace stream that survives the stub's own redirection); one review round (blockers 0) and
  one fix round; two gates of 2 minutes.
- A Claude row leg runs the selection hook on every prompt, 2026-11-08: builder launched 07:10, main 08:12 (db973e652,
  2b56871a3, bba94ae2f), 62 minutes, past the maintainer's hour. The selection plan's A5b, A5c and A5d as one piece:
  `agents/sot-selection-hook.sh` reads its whole input, then prints the file `SOT_SELECTION_FILE` names when it is a readable
  regular file, else nothing, and always exits 0; every Claude leg's `--settings` runs it at `UserPromptSubmit`, by a
  command that drains its input and does nothing when the script is missing; the supervisor's launch writes the row's
  `selection-hook` marker exactly when the leg carries the variable and the hook, so a row without it answers `held`; and a
  test drives the path from a connection standing in for the window, through the daemon's file, to the hook's output and
  its withdrawal. About 62 product lines and 330 test lines. Where the minutes went: the build (15 minutes); two review
  rounds (blockers 1, 0) and two fix rounds; two hosted runs on the branch; three gates of 3 minutes. Why past the hour: the
  first round found that the hook never read its input, so a prompt past the pipe's buffer would have drawn an error in
  every Claude session once installed, and the second found the same in the no-op for a missing script.
- A window's drawing becomes the row's selection, 2026-11-08: builder launched 08:26, main 09:10 (bcc93fb20, 7c4083bc6,
  7f4028e96), 44 minutes. The drawing plan's D3: `selection.set` with a drawing checks the window, the state root and the
  row, then under one process-wide compose lock reads the agent kind (`claude` only; a Codex row answers `no_agent` for a
  drawing and still takes text), has the files subsystem compose the picture on the blocking pool, renders the hook output
  that names it with its digest, and publishes it through the same path as text, withdrawn as text is. Text and drawing
  share one publish (`row_of` and `publish` split out of the text handler, its replies unchanged). About 139 product lines
  and 226 test lines. Where the minutes went: the build (9 minutes); one review round (blockers 0, four wording and test
  fixes: the file names the picture after each publish rather than always, the server contract names the new wait, and
  the ordering test, which had passed with the lock released early and taken about 30 seconds, became one held arrival
  of about a second through a hold point before the publish) and one fix round of 3 minutes; one hosted run on the
  branch; two gates of 3 minutes.
- The trust restart's two readers, 2026-11-08: builder launched 09:16, main 09:51 (9c21d4f41, f28a337be), 35 minutes. The
  first of three landings for REAUTH-TRUST-LOST's restart, built beside the second: `startup_of` tells Claude Code's
  folder-trust dialog from its main box and from every other dialog (the safety-check line, the trust option followed by
  the dialog's footer alone, and never the variant for a folder already trusted); `under_declared_prefix` asks the scope
  the trust record uses, through one helper both share; and each trust file keeps the instant of its last Claude
  preparation, for the restart's wait. Two real Linux captures of the dialog from Claude Code 2.1.319 are the fixtures,
  taken with a scratch home and configuration holding no credentials. About 117 product lines and 161 test lines; unused
  by product code until the restart lands. Where the minutes went: the build (7 minutes); one review round (blockers 0;
  the reader took the dialog's words quoted above another dialog for the dialog, which would restart a working session,
  and each of its four conditions lacked a test row) and one fix round of 4 minutes; two gates of 3 minutes.
- The trust restart's leg record, 2026-11-08: builder launched 09:16, main 09:59 (28893f299, 402d95e35), 43 minutes. The
  second landing: a row's watch state keeps the argv of the Claude supervisor spawned at its current generation whose agent
  has not shown its main box, and whether a trust restart ran since the last main box, so a row is restarted at most once
  per episode; the start path and the watchdog's restart open it, and the next spawn closes it. About 80 product lines and
  87 test lines; the two places that open the record are read, not tested, since a unit test cannot start a supervisor.
  Where the minutes went: the build (12 minutes); one review round (blockers 0; the generation rule of a main box
  unpinned, an unreachable branch, and logging under the row's lock) and one fix round of 3 minutes; two gates of 3
  minutes, the second after moving onto main past the first landing. Main's hosted run then failed on Windows in that
  landing's test: its failed spawn, on a state folder inside the root that did not exist yet, was not refused there.
  Fixed forward, 2026-11-08, red seen 10:13, main 10:23 (e4fa098af): the test creates the folder and asserts the refusal's
  own text; the product question went to `docs/defects.md` (STATE-ROOT-CHECK-NEW-FOLDER).
- The trust restart, 2026-11-08: builder launched 09:54, main 11:58 (108cc184d, 0f73aa32a, a6d3b975b), 124 minutes, past
  the maintainer's hour. The third landing: a Ready Claude row whose leg shows Claude Code's
  folder-trust dialog, with its root under the declared prefix, is stopped and spawned again with its own argv (a
  reauth's resume id kept), once per episode, under its guard and never waited on, never by keys; the spawn records trust
  again. The restart waits while this daemon started a Claude leg on the same trust file less than 2 s ago; a dialog it
  leaves still reads red. Found on the way: the dialog tick returned early when the comm registry file was missing, so a
  row with an open leg was never read; it now reads such rows. REAUTH-TRUST-LOST stays open: the tests use a stub agent,
  not the real lost update. About 264 product lines and 568 test lines. Where the minutes went: the build (38 minutes);
  two review rounds (blockers 0, 0; 33 and 32 minutes) and two fix rounds (7 and 3 minutes); three gates of 3 minutes and
  two hosted runs on the branch, beside the reviews. Why past the hour: the change itself was too large for one landing
  after the split in three (about 220 product lines against a planned 150: the restart and the tick that calls it would
  have been two landings), and each review of a path that can stop a working session took over half an hour; the first
  round found a rule nothing tested (a dialog the restart leaves must still read red), whose fix reordered the restart's
  checks and needed a second round.
- The destroy rules' pins, 2026-11-08: builder launched 12:08, main 12:34 (d8028607a, a88e42cdb), 26 minutes. Three rules
  the window's contract claimed for destroying a session got their tests: the agent pane is cleared before the view moves
  to the neighbor, a lost link ends only its own computer's destroy notes, and dropping a row keeps its computer's default
  view (the fixture's old second assertion could not fail). Tests and one test-only method; no product line. The review
  found that no landing runs the window's State fixtures, these two among them: the local gate and the per-landing hosted
  run compile them, and only the hand-dispatched release gate runs them (STATE-FIXTURES-RUN-ONLY-AT-RELEASE); the builder
  ran them under a virtual display on a build computer. Where the minutes went: the build (2 minutes); one review round
  (blockers 0) and one fix round of 1 minute; two gates of 2 minutes.
- The session start after a clear, its review's follow-ups, 2026-11-08: builder launched 12:08, main 12:56 (e3b3e28cf,
  e48b9cc21), 48 minutes. Both forms of the start print their shared lines from one place, so the full
  start's tests pin the again form; the again form reads no inbox, resolves its context without writing and so creates
  nothing in any comm folder, and names each failure in its own sentence (an unreadable registry gets no instruction to
  join, which could not help); a send and the again form share one classification of why a handle is not routable, with
  one table test over the four causes; the manual and the agents' contract no longer promise unread mail after a clear.
  About 70 product lines and 180 test lines. Where the minutes went: the build (2 minutes); two review rounds (blockers 0,
  0; the first found two causes untested, a copied decision, and wording wider than the tests) and one fix round of 2
  minutes; three gates of 3 to 4 minutes, the last after moving onto main past the destroy pins and their records. Where the minutes went: the second round, for the shared classification and the write-free context, which change product
  logic.
- The per-landing run executes the window's State fixtures, 2026-11-08: builder launched 12:40, main 13:46 (f387a2015,
  41dd99ba3), 66 minutes, past the maintainer's hour. The Linux rest-0 job installs a virtual
  display and Mesa's software Vulkan driver (with mirror retries) and, after the shard-coverage check, builds and runs the
  minimized target's 13 State fixtures alone; a hosted run names the device (llvmpipe) and each fixture, and a run with one
  fixture broken failed that job alone, naming it. It adds about a minute to that job, which does not set the run's wall
  clock. STATE-FIXTURES-RUN-ONLY-AT-RELEASE closed. About 30 workflow lines and record edits. Where the minutes went: the
  build (2 minutes); three hosted runs on the branch of about 20 minutes each, since the runner's adapter could be tested
  nowhere else (the first found the adapter but not the X11 keyboard library the window's event loop loads); one review
  round (blockers 1: the defect was not closed in the landing, which I had deferred to a records commit) and one fix round
  of 2 minutes; two gates of 4 minutes. Why past the hour: the premise lived only on the hosted runner, and each test of it
  was a 20-minute run; the library list should have been read from the event loop's sources before the first run.
- B2g, the window's network layer speaks chat, 2026-11-08: builder launched 13:49, main 14:27 (022576bfe, 92a9303af), 38
  minutes. fe-net carries the chat family as typed requests, replies and events: an old daemon's unknown chat operation
  becomes an unsupported-chat reply while every other request on the connection completes (M6); chat rides the window's
  existing link to a far host with no other login (M7, asserted in the one-login test); a post answered by a handler
  error, with no answer, with an unparsable reply or with an `other` outcome reads as unknown, is never replayed, and its
  pending entry is recorded before its write, so a write that ends the session still yields its unknown. About 168
  product lines with comments (over the planned 80 and the brief's 120) and 232 test lines. The pre-push guard refused the
  first push: a test fixture named a real person; the name was replaced before anything left the machine, and pushes are
  now swept against the guard's own list. Where the minutes went: the build (9 minutes); one review round (blockers 0) and
  one fix round of 1 minute; two gates of 3 minutes.
- A6, the window's network layer carries the selection, 2026-11-08: builder launched 14:30, main 14:51 (7bfbcb301,
  2eb1ab913), 21 minutes. fe-net carries `selection.set` as a typed request whose reply is one typed event carrying the
  request it answers; the request is never replayed, and one cut off by its connection's end yields an ended reply, so a
  selection that waited through a disconnect is never published after the person replaced or withdrew it (the drawing
  plan's orderings; the window's share re-sends the current state after a reconnect). About 70 product lines and 86 test
  lines. Where the minutes went: the build (1 minute); one review round (blockers 1: the brief had said replayable, from the
  older plan) and one fix round of 1 minute; two gates of 2 minutes.
- The session start after a clear, its second review's notes, 2026-11-08: builder launched 16:12, main 16:31 (bbb57f18e,
  9328fc87d), 19 minutes. A cleared session whose registry file is absent is told to join, which works from that state;
  one whose registry is present but unreadable (not JSON, no agents, not permitted, a directory or a dangling link at its
  path) gets no instruction, since a join cannot repair it; the contract and the hook header say so exactly. About 14
  product lines and 20 test lines. Where the minutes went: the build (1 minute); one review round (blockers 0) and one fix
  round of 1 minute; two gates of 4 minutes.
- B2h, the window's first chat owner, 2026-11-08: builder launched 14:31, main 20:07 (b14e92443, one commit squashed from
  five), 336 minutes, past the maintainer's hour. The owner keeps one watched channel matched to
  the daemon: each loss (a lost event bus, a status that says events were lost, an unreadable event, the link returning)
  is recovered by one path, a watch again until the daemon answers complete, then one read whose snapshot replaces the
  held records with the changes that arrived during it kept; watches are paced and capped before a gap, and a gap asks
  again once a minute. It holds only the top-level records the daemon tracks, at most the daemon model's newest 100,
  takes no reply to an abandoned request, posts one at a time, and reads a post of unknown outcome as unknown; fe-net no
  longer replays a queued chat watch or read after its connection ends. BUS-LOST-NO-RECOVERY now says only the chat
  recovers. About 262 product lines without comments (340 with them and blank lines) and 643 test lines. Where the minutes
  went: the build (8 minutes); four review rounds (blockers 3, 0, 1, 0; 19, 32, 23 and 22 minutes) and four fix rounds
  (8, 9, 9 and 3 minutes); the third round's first reviewer was refused by its API's safety filter at its first step,
  and its rerun on another model waited 174 minutes for the maintainer's word; seven gates of 2 to 4 minutes. Why past
  the hour: the change was about twice the size past which a change is split, and its rule is that the window's state
  match the daemon's after every order of replies and events, which each review built from the daemon's code and found
  broken in a new place; one of the first round's blockers was the brief's own rule (a status answered by a read, where
  the wire says a watch). The window's own second Slack read is the source of two of the classes found; a complete
  watch reply that carries the daemon's page would delete it (CHAT-TWO-READS-DISAGREE).
- A7a, the window shares its text selection, 2026-11-08: builder launched 20:12, main 21:03 (12c823e0f, one commit
  squashed from two), 51 minutes. The window's selection share is a per-frame reconcile (the drawing plan's share, which
  wins over the selection plan's list of gestures): the desired state is the selected row's released, non-empty flowed
  selection over a shown text preview, with the range, length and digest the daemon checks; it sends one
  `selection.set` when that differs from the state last sent and nothing is in flight, clears the row that held the
  share at a row switch, sends the latest change at the reply, shows a refusal once and does not retry it, forgets a
  host's share at its connection's end or a failed send and sends again after the connection returns, drops a reply
  from an ended connection, and keeps hosts apart; each reply kind has its status line. The plan's 150 product lines
  were split before launch; the manual's section and the done test through a window are A7b. About 124 product lines
  in the owner plus 24 of accessors and glue, and 214 test lines. The builder stopped once, as its brief said, on a
  needed one-line export in fe-net, which the session allowed. Where the minutes went: the build (9 minutes, with the
  stop); one review round (blockers 0; 23 minutes) and one fix round of 12 minutes; two gates of 2 minutes.
- D4a, the window's drawing, its pure owner, 2026-11-08: builder launched 21:07, main 22:30 (74eb2a339, one commit
  squashed from three), 83 minutes, past the maintainer's hour. The first of D4's three
  landings (the plan's 280 product lines split before launch): `InkLayer` holds a row's drawing, its cleared copy, the
  live stroke, drawing mode and a revision every committed change raises. A press inside the image rectangle maps to
  the base's fraction at any zoom and pan; drag points are clamped to the base and kept one raster pixel apart; a
  release, a new press or a lost focus commits, a base no longer shown drops the live stroke, and a press on a full
  drawing starts none. Undo and clear act only on a shown drawing; a right-button drag inside the image erases each
  stroke its path passes within the painted ink's reach of, as one undo step recorded from its first hit. Not yet
  wired. About 190 product lines and 460 test lines. Where the minutes went: the build (6 minutes); two review rounds
  (blockers 2, 0; 20 and 27 minutes) and two fix rounds (15 and 6 minutes); the move of this session to another account
  (2 minutes); three gates of 2 minutes. Why past the hour: the owner came out at 172 product lines against the brief's
  120 stop, and the builder neither counted nor stopped; the right-button erase, added to the plan from the
  maintainer's note, had no orderings with the keys pressed during a drag (the first round's panic) and a reach of one
  raster pixel, under one screen pixel at fit (the plan now says the painted ink's reach).
- D4b, the window's drawing, its raster and overlay, 2026-11-09: builder launched 22:33 (the 8th), main 00:05
  (63ced6673, one commit squashed from three), 92 minutes, past the maintainer's hour. The
  owner keeps the drawing's raster at the wire's dimensions for the base's source size and paints it with the wire's own
  functions, a segment per drag and a whole repaint per undo, clear, restore, erase hit, dropped stroke or new base, with
  a dirty rectangle inside the raster; the raster view records the node its quad came from, and one decider names the
  shown base, so the overlay is drawn only over its own figure, at its rectangle and scissor. The wire's contract now
  says only the daemon paints off the UI thread; the window's repaint runs on it (measured 36 to 243 ms at the point
  bound for hand-drawn strokes). About 143 product lines and 300 test lines. Where the minutes went: the build (7
  minutes); two review rounds (blockers 1, 0; 22 and 38 minutes) and two fix rounds (11 and 7 minutes); three gates of 2
  minutes. Why past the hour: the brief named the plan's decider of the shown base (3.4) only by section, and the build
  gated the overlay on the file last requested, which the first round found drawing one figure's ink over another;
  the first round's tests let 13 of 20 faults through, and the second round's longest was its 56-second test (now 6).
- D4c1, the window's drawing takes the mouse and its keys, 2026-11-09: builder launched 00:08, main 00:58 (f0c0f6768,
  one commit squashed from two), 50 minutes. With drawing on over the shown base, a left press inside the image
  rectangle focuses the preview, clears the agent pane's selection and begins a stroke with no text selection; motion
  extends it, release commits it, a right-button drag erases; every button passes the quit question and the stayed
  notice first and a release is never blocked, so a click that answers either draws nothing. `d` turns drawing on and
  off over an image; `u` or `Primary+z` undoes and `Delete` clears, live only while drawing is on over a shown base. A
  lost focus commits a live stroke, a base no longer shown drops it, and the same figure at another size rebuilds the
  raster at once with a live stroke kept. The routing lives in the drawing's owner, and every gate asks its one decider
  of the shown base. About 161 product lines (the brief's stop was 120, and the fix round's 155; neither builder
  stopped) and 150 test lines. Where the minutes went: the build (9 minutes); one review round (blockers 0; 25 minutes)
  and one fix round of 12 minutes; two gates of 2 minutes. Of D4's four builders, all ran past the line stop their
  brief stated; the split before launch is what bounded each landing.
- D4c2, a row's drawing stays with its row, 2026-11-09: builder launched 01:01, main 01:59 (32aabd5b3, one commit
  squashed from two), 58 minutes. The drawing (base, strokes, cleared copy, undo history, mode) is one value the owner
  holds and the row's parked view carries, so each row gets back its own drawing after a switch, a new row starts
  clean, a destroyed row's view drops it, and a restore raises the revision, rebuilds the raster and keeps nothing of
  the row left; two rows whose figures share a relative path keep two drawings. A window State fixture pins the three
  park and restore calls; it runs only under a display, so it was run on the hosted runner before the landing (passed).
  The keybindings page lists the three drawing keys with what each does today. The brief's other item, the source size
  for a figure served downsampled, was not built: its premise (the preview reply carries the scale) was false, and it
  is INK-RASTER-SERVED-SIZE. About 59 product lines and 180 test lines. Where the minutes went: the build (4 minutes);
  one review round (blockers 0; 25 minutes) and one fix round of 13 minutes, with one item the session's brief worded
  ambiguously (the catalog's text); two gates of 2 minutes and one hosted run on the branch of 11 minutes.
- D5, the canvas, 2026-11-09: builder launched 02:03, main 02:39 (2ecd72a51, one commit squashed from two), 36
  minutes. `Shift+D`, live while the preview pane is focused and not editing, shows or hides the row's canvas, and the
  flag rides the row's parked drawing; under the refused-hello overlay it does nothing. While shown, the pane draws a
  white rectangle letterboxed to the wire's canvas size with the ink over it, drawing is always on, zoom and pan do not
  apply, and the page, image and edit keys and the wheel do not reach the hidden preview, which stays installed and
  untouched; another node's install hides the canvas, the same node's re-install does not. The pane's one decider gives
  the canvas its place (over the image and text, under the overlay and edit mode), and the owner's decider names it as
  the shown base, so drawing on it replaces a figure's drawing. About 121 product lines added and 45 removed, and 140
  test lines. Where the minutes went: the build (6 minutes); one review round (blockers 0; 19 minutes) and one fix round
  of 5 minutes; two gates of 2 minutes.
- D6a, a daemon says it takes a drawing, 2026-11-09: builder launched 02:42, main 03:11 (6ca7e3efc, one commit squashed
  from two), 29 minutes. A daemon built before the selection op's drawing field reads a drawing as a clear and answers
  shared, and the wire keeps policy off the version string (its guarantee 5), so the plan's gate on the daemon's
  version became a declaration: the hello reply gains a defaulted `takes_drawing`, written only when true, which this
  daemon sets and the last release's reply reads as false (the protocol integer is unchanged). Each fe-net connection
  keeps its own hello's answer, and a drawing on a connection whose hello did not take one is answered unsupported and
  never written; a clear and a text selection still go. The review's fix moved the check from a per-host copy, which a
  key handler could read stale before the next frame, to the send on the connection itself. About 13 product lines and
  80 test lines across the wire, the daemon's hello and fe-net. Where the minutes went: the build (4 minutes); one review
  round (blockers 0; 16 minutes) and one fix round of 4 minutes; two gates of 2 minutes.
- D6b, the window shares its drawing, 2026-11-09: builder launched 03:15, main 03:45 (f93141cfe, one commit squashed
  from two), 30 minutes. The selection share's desired state gains the selected row's drawing while its base is shown
  and it has a committed stroke, identified by the drawing's revision and read from the drawing's owner; it is sent as
  the request's drawing, a drawing beats a text selection, and a clear never carries an empty drawing. The share holds
  while a stroke or an erase drag is live, so one drag sends once, at its end; the rest of the share's orderings hold
  for the drawing as for text. Each reply kind has its status line, a daemon that cannot take a drawing included. The
  manual's drawing section is written, the requirement's status says it is built for Claude rows and proved by unit
  tests, and SCRATCH-PAD is closed. About 54 product lines added and 11 removed, and 170 test lines. Where the minutes
  went: the build (4 minutes); one review round (blockers 0; 17 minutes) and one fix round of 4 minutes; two gates of 2
  minutes. With it, the drawing plan's pieces through D6 are on main, in nine landings since D3; D7 (Codex) waits on
  its premise.
- A7b, the manual says how a selection or a drawing reaches the agent, 2026-11-09: builder launched 03:49, main 04:08
  (5f040b7ae, records only, one commit squashed from four), 19 minutes. One section of the previews guide, "Sharing with the
  agent", says what a session's agent is shown, what it is told and when, what withdraws a share, and each status line
  with its causes; the two requirements' statuses say what is built. Two notes found writing it:
  SELECTION-CODEX-HELD and SELECTION-WITHDRAWN-ON-REFRESH. Where the minutes went: the first draft (1 minute); two
  review rounds (blockers 1, 0; 5 and 7 minutes: the first found a false claim about child sessions and eight wider
  than the code) and two rewrites of 1 minute each, then two sentences the session corrected against the plan's
  drawing rule; one gate of 2 minutes. The first reviewer checked out the branch in the shared checkout for a moment,
  which its brief had not forbidden; the briefs since say it.
- A Codex row answers a selection no_agent, 2026-11-09: builder launched 04:12, main 04:34 (f2b056852, one commit
  squashed from three), 22 minutes. The daemon took a selection for a Codex row, but only Claude legs carry the prompt
  hook and its marker, so a Codex row answered held and the window advised a restart that could not help. Until the
  Codex wiring is built, only Claude rows take a selection, as only they take a drawing; the agents contract states the
  wiring's untested premises once, a test pins that a Codex leg writes no marker, and SELECTION-CODEX-HELD is closed.
  One product line and about 15 test lines. Where the minutes went: the build (2 minutes); two review rounds (blockers
  1, 0; 7 and 5 minutes: the first found the contract still saying a Codex row answers held) and two fix rounds of a
  minute each; two gates of 2 minutes.
- A thinner pen, 2026-11-09: builder launched 10:29, main 10:47 (9359b3ef2), 18 minutes. The maintainer, drawing on
  the first candidate with selection and drawing, asked for a smaller pen. The ink's width is 1/300 of
  the raster's long side instead of 1/200, the 3-pixel floor kept; the window's raster, the daemon's picture and the
  eraser's reach share the one rule. One product line and about ten test lines. Where the minutes went: the build (4
  minutes, the red at the base shown); one gate of 4 minutes, scoped; one review round of 13 minutes (blockers 0; its
  eight mutants of the rule were all killed); its wording findings went into the records after, and its two test
  findings into INK-REACH-ONE-SIZE.
- One definition of a whole-line range (SELECT-MARKDOWN, landing 1 of 2), 2026-11-09: builder launched 11:12, main 11:43
  (2a564496f), 32 minutes. `sot_protocol::ops::whole_lines`
  builds the range and text of whole file lines as a selection names a file's text, and a backend test proves the
  daemon's unchanged check accepts exactly that over every line pair of a fixture in LF, CRLF and without its final
  newline; no product code calls it yet. About 30 product lines and 90 test lines. Where the minutes went: the build (4
  minutes); two review rounds (blockers 0, 0; 12 and 10 minutes) with one fix round of 3 minutes between; two gates of 2
  minutes, scoped. Where the minutes went: the plan wrote this landing's records as if the next landing's caller
  existed, and its backend test asserted only that one pair was accepted, so a version answering nothing for most pairs
  passed; the first review found both, and the second round was the cost. A plan's landing states its records true at
  that landing alone, and a test over many cases asserts the exact count. The second round's one finding, a test of a
  line ending in a carriage return at the end of the text, goes into landing 2. The amended commit's push over its own
  branch was refused by the session's command check as destructive and not retried; it went up under a new branch name.
- A rendered markdown selection is shared as the file's lines (SELECT-MARKDOWN, landing 2 of 2), 2026-11-09: the walk
  marks each paragraph's, heading's and code block's spans with their file lines (a front matter's lines added), a new
  `SourceLines` maps each rendered buffer line's bytes to them, and `released_selection` shares the whole file lines
  the selected text was rendered from, through `whole_lines`; a rendered buffer with no map shares nothing, and the
  walk's golden is unchanged. SELECT-MARKDOWN is closed before its window test; SELECTION-WITHDRAWN-ON-REFRESH names
  the reflow that withdraws a rendered selection. About 110 product lines and 190 test lines. Builder launched 11:45,
  main 13:10 (d7456b9af), 85 minutes. Where the minutes
  went: the first builder (8 minutes) was stopped when the session's account reached its five-hour limit and the
  session moved to another account; a second builder checked and kept the first one's work whole and committed it (4
  minutes); one gate of 2 minutes, scoped; one review round of 70 minutes (blockers 0; an audit of 41 documents not in
  the tests at two widths in both line endings, all lined up, and ten mutants), of which about 30 went to one long
  command. The causes: a review brief that asked for an open-ended audit and mutant builds with no time bound, and the
  account move. A review brief names a bound for its audit and mutants, as the probes-first note says. The review's
  record findings went into the records after; its test findings into SELECT-MARKDOWN-PINS.
- The containment test ends the pipe holder it starts, 2026-11-09: diagnosis launched 13:15, main 13:41 (e8e9a7764), 26
  minutes. The whole local gate on main failed with every suite passing and one `sleep 30` left behind; a containment
  test's escaped pipe holder was never ended and was caught only when that short job ran within 30 seconds of the
  gate's end. The holder now holds the pipe only while the test's keep file exists, and the test sees it gone. About 20
  test lines. Where the minutes went: the diagnosis (17 minutes, the leftover's process id placed among the jobs'); the
  build (2 minutes, the leftover shown at the base and gone after); one whole gate of 3 minutes, unscoped and clean;
  one review round of 6 minutes, bounded (blockers 0). The class, a census that runs once at the end, is
  GATE-LEFTOVER-PER-JOB.
- The markdown selection's fixture stays LF on every checkout, 2026-11-09: builder launched 13:39, main 13:47
  (18398727c), 8 minutes, a fix forward of the hosted Windows run that the rendered markdown selection's landing turned
  red. A Windows checkout gave the test fixture CRLF, and the tests' own CRLF form of it then held `\r\r\n`, which comrak
  counts as two line ends; `.gitattributes` now keeps that folder's markdown LF. Four lines. Where the minutes went:
  the build (3 minutes, the four failures shown in a clone that checks out CRLF as Windows does, and gone after); one
  whole gate of 3 minutes; one review round of 4 minutes, bounded (blockers 0). A Windows checkout made before this
  commit keeps its CRLF copy until the fixture is checked out again (SELECT-MARKDOWN-FIXTURE-CRLF).
- The project chat's step R0 (records only), 2026-11-09: builder launched 14:06, main 15:13 (7a10fb5b7), 67 minutes,
  of which about 45 the session held it ready off main while a release question named main's commit, a hold the
  maintainer asked about and that is not repeated. The manual's configuration page gains the chat's two files as the
  code reads them today, the defect list three notes, and the requirements the project chat's paragraph the maintainer
  approved. Where the minutes went: the build (6 minutes); two review rounds (blockers 1, 0; 10 and 6 minutes: the
  first found the manual describing mail delivery and a chat drawer that do not exist) and three fix rounds of 1 to 2
  minutes; the hold.
- The status line warns when the home folder nears its quota, 2026-11-09: builder launched 15:14, main 15:33
  (9d4aa8b4a), 19 minutes, at the admiral's request after per-user limits on the shared home were set. A `home N%`
  item on the Claude Code status line's second line at 90% or more of the user's limit, red at 95% or more, read
  from the file server's usage file for the running uid, and nothing when the file, the row or the limit is missing
  or malformed. About 12 product lines and 66 test lines. Where the minutes went: the build (2 minutes); three scoped
  gates of 2 to 3 minutes (the first failed the suites' rule that every shell suite loads the home guard first); one
  review round of 11 minutes (blockers 0; a decoy uid that prefixes the real one, missing from the test, was added);
  two fix rounds of a minute.
- The project chat's B5a, the Chat tenant, 2026-11-09: builder launched 15:13, main 16:01 (41b9ae031), 48 minutes. The drawer has a fourth tenant, Chat (`Primary+Shift+k`), which
  shows nothing yet, and one exhaustive decision of who a tenant's input reaches, so the Monitor no longer types into
  or scrolls the hidden REPL (MONITOR-TENANT-REACHES-REPL closed). About 95 product lines and 50 test lines. Where the
  minutes went: the build (6 minutes); two review rounds (blockers 1, 0; 16 and 15 minutes: the first found the
  guarantee unpinned, a deleted check passing every test); one rework of 3 minutes; two scoped gates of 2 minutes.
  Where the minutes went: the plan's red test covered the maps but not the handlers that read them, so the first review
  found the guarantee untested and a rework and second round followed. The handlers' arms are still driven by no test
  (B5A-ARMS-UNDRIVEN).
- The project chat's B5b, the owner moves to a leaf module, 2026-11-09: builder launched 16:02, main 16:14 (5673fc010),
  12 minutes. `ChatOwner` is in `drawer/chat/owner.rs` with its tests, and the window's `impl State` stays in `mod.rs`,
  so the owner's fields are reachable only through its methods (a read from `mod.rs` no longer compiles). A move: one
  visibility line. Where the minutes went: the build (3 minutes); one scoped gate of 2 minutes; one review round of 8
  minutes, bounded (blockers 0; 310 of 340 lines byte-identical).
- The project chat's B5c, the watch follows the shown row, 2026-11-09: builder launched 16:16, main 17:10 (165ec8b56),
  54 minutes. The window watches exactly the channel of the row
  the drawer shows, while it shows Chat or Help opened from Chat, and nothing otherwise; a resolve answer other than
  `mapped` ends the watch. About 150 product lines and 140 test lines. Where the minutes went: the build (6 minutes),
  which ran past the plan's named split point at 120 product lines to about 210, then a split into this landing and
  the reads-in-flight set (3 minutes); two review rounds (blockers 2, 0; 19 and 16 minutes: the first found a stale
  channel kept watched after a link change and when the watch runs untested, three mutants passing the suite); one fix
  round of 7 minutes; two scoped gates of 2 minutes. The causes: a builder that did not stop at the split, and a red
  test that covered the row channel's decisions but not the conditions that start and stop it.
- The project chat's B5c2, the reads in flight, 2026-11-09: split from B5c's build 16:25, rebased onto main as its own
  landing 17:12, main 18:08 (536cf56fe), 56 minutes from the rebase and 103 from the split. The drawer keeps, per host, the set of history reads in flight; a read equal to one
  in flight waits, a read its reader gave up is an orphan whose reply is dropped, a held read given up is cancelled, each
  owner call gives up what it dropped in one place, and a link change clears the host's set, so a read from before a
  re-watch never fills the new watch. About 85 product lines and 140 test lines. Where the minutes went: 45 minutes
  behind B5c's review rounds before its own began; a rebase of 2 minutes; three review rounds (blockers 2, 1, 0; 18, 14
  and 14 minutes); two fix rounds of 3 and 2 minutes; three scoped gates of 2 minutes. The cause: the plan's red test
  pinned only the equal-read wait, and each review found another rule of the set with no test (the link clear and the
  held cancel; then the half of the comparison that keeps a read still wanted; then the two-host parts, left to B5c3).
- The project chat's B5d, a gap only after the daemon's slowest snapshot, 2026-11-09: builder launched 17:15, main
  18:13 (d39167f49), 58 minutes. The drawer shows a channel as
  not up to date only 20 s after the daemon admits its watch (any answer but `unavailable`), or after the recovery's
  start when no answer comes; a refused watch is a gap at once; the gap carries its reason, a refused read's code
  included; `stale_row`, `stale_mapping` and `unmapped` are not asked again (CHAT-GAP-ASKS-DEAD-TARGET closed). About
  57 product lines and 190 test lines. Where the minutes went: the build (4 minutes); three review rounds (blockers 1,
  0, 0; 12, 13 and 12 minutes); three fix rounds of 2 to 3 minutes and a records fix of 1; two rebases onto B5c2's
  rounds (1 minute each); four scoped gates of 2 minutes. The causes: the build removed the old attempt cap and the
  red test's cases all had reads that succeed, so a complete watch whose reads were all refused never became a gap
  (the first review's blocker), and a watch never answered was found in the second; its rounds also waited on
  B5c2's, since it was built on that commit.
- The project chat's B5c3, a link change clears and cancels only that host's reads, 2026-11-09: brief sent 18:08, main
  18:20 (518f7b0b0), 12 minutes. Two two-host tests pin the parts of B5c2's link-change rule its third review found
  untested (another host's reads stay; the host's held read is cancelled), with doc comments and the contract bullet;
  no product logic. About 70 test lines. Where the minutes went: the build (3 minutes); one review round of 8 minutes
  (blockers 0; the per-host match noted as CHAT-FLIGHT-HOST-UNPINNED); a rebase onto B5d (1 minute); one scoped gate of
  2 minutes.
- The project chat's B5e, the Slack text grammar in wire, 2026-11-09: builder launched 18:17, main 18:43 (a8a1edc62), 26
  minutes. One parser reads a record's text (`text_segments`: a bare `<` opens a token to the next `>` or the end, then
  exactly three entities are decoded, `&amp;` last), and one escape and one bound make a post's (`escape_text`,
  `post_text_fits`, 8 KiB escaped). About 38 product lines and 42 test lines. Where the minutes went: the build (4
  minutes, 63 product lines); two review rounds (blockers 1, 0; 10 and 8 minutes); two fix rounds of 2 and 1 minutes,
  the second in a worktree of its own after a brief of mine first pointed it at the worktree another builder held; three
  scoped gates of 2 minutes. The first review's blocker was a record: the plan's premise that no release carries
  `chat.post` was false (both 0.7.1 candidates do, at protocol 4, and send the text as given), so the version exception
  was deleted and the hub's hello says instead whether its door escapes (built in B5l).
- The project chat's B5l, chat's one door escapes every message text, 2026-11-09: builder launched 18:35, main 18:57
  (0e2b0ffd3), 22 minutes. Every message text the chat crate sends is made Slack's by one function (bounded, then
  escaped; empty or over the bound is `bad_request`, unsent), and a post's body carries exactly its keys, so no post
  can mention or ping; `HelloRes.posts_plain_text`, defaulted and left out when false, says the hub's door escapes.
  About 22 product lines and 96 test lines. Where the minutes went: the build (4 minutes); one review round of 12
  minutes (blockers 0; two false records and the body's keys untested); one fix round of 2 minutes; a rebase onto B5e's
  last commit (2 minutes); two scoped gates of 3 minutes.
- The project chat's B5f, the literal projection, 2026-11-09: builder launched 18:30, main 19:04 (450fcfb51), 34
  minutes. A record becomes kinded spans: a header (the name
  cleaned of controls and wire's unsafe characters, the origin tag, the local time by checked integer math, raw past
  range), the body through wire's grammar with markup its own kind and controls made U+FFFD, and meta lines. About 107
  product lines and 120 test lines. Where the minutes went: the build (3 minutes); two review rounds (blockers 1, 0; 12
  and 10 minutes: the first found a wire-legal stamp near chrono's limit that panicked the window east of UTC, and five
  of six mutants alive); two fix rounds of 3 and 2 minutes; three rebases onto B5e's and B5l's commits (1 minute each);
  four scoped gates of 2 minutes. The causes: a red test without the time format's edges or the meta rules, and the
  rebases while B5e and B5l moved under it.
- The project chat's B5g, the drawer shows the channel, 2026-11-09: builder launched 19:05, main 19:42 (de3089241), 37
  minutes. With Chat shown, the held records are placed oldest
  to newest with the newest at the body's bottom; only records that reach the body are measured and shaped, their
  buffers cached by spans, width and scale (those in view plus 64 others, the farthest evicted first), prepared as
  clipped areas in the frame's one text vector; `no messages` only for a channel read whole and empty. A new manual
  page, `guide/chat.md`. About 220 product lines with comments and 160 test lines. Where the minutes went: the build (5
  minutes); three review rounds (blockers 2, 0, then a check of my own; 12 and 8 minutes: the first found all six
  mutants alive, the order resting on an untested sort and a cache test that could not fail); two fix rounds of 6 and
  2 minutes; three scoped gates of 2 minutes. The causes: a red test of three placements that pinned none of the
  view's other rules, and a fix round whose mutant runs stacked when a restore failed, so a reviewer reran them one at
  a time.
- The project chat's B5h, every outcome has a state, a next action and words, 2026-11-09: builder launched 19:43, main
  20:27 (c0eff1431), 44 minutes. The Chat drawer's title says
  each outcome of the shown row's channel (unlisted, offline, reading, unmapped, no configuration, not the hub, the row
  gone, a refusal, no chat, a gap and its reason, a watch refused for good) and when it is asked again; a refusal
  code's words have one owner, wire's `ChatCode::text()`, which the daemon's refusal and the window both use. About 100
  product lines and 175 test lines. Where the minutes went: the build (6 minutes, with the last table row unbuilt);
  two review rounds (blockers 1, 0; 13 and 9 minutes: the first found that row unbuilt and its test pinning the wrong
  words, codes shown in Rust's spelling and six rules unpinned); two fix rounds of 8 and 2 minutes, the first moving the
  daemon's per-code text into wire; three scoped gates of 3 minutes. The causes: a builder that left a table row
  unbuilt and wrote its test to the words it had, and a fix that crossed three crates.
- The project chat's B5i, a reader scrolled up stays put, 2026-11-09: builder launched 20:28, main 20:59 (f7bde24c4), 31
  minutes. The view's position is following or a record's
  top and offset; PageUp and PageDown move a third of the body, Alt+Up, Alt+Down and the wheel one line, only in the
  Chat tenant with its focus, and End returns to following; an anchor that goes passes to the nearest newer record; a
  row change returns to following. About 124 product lines and 160 test lines. Where the minutes went: the build (11
  minutes, past its 100-line stop, which it reported with a split point); one review round of 12 minutes (blockers 0;
  the focus rule, the clamp and the row reset untested); one fix round of 4 minutes; two scoped gates of 2 minutes. The
  cause: the build's size, about twice the plan's 60 lines.
- The project chat's B5j, tombstones, 2026-11-09: builder launched 20:32, main 21:31 (3fc1e22ab), 59 minutes. A message deleted while the window watches stays in place as
  `(message deleted)`: the owner holds each record with its deleted flag as one pair, keeping only the deleted record's
  identity, author, time and origin; a tombstone counts against the bound and a replacing snapshot drops it. About 32
  product lines and 120 test lines. Where the minutes went: a git slip in its first worktree (a stash command whose
  flag was read as a path, then a pop of an old unrelated stash) and a restart in a new worktree (5 minutes); the build
  (8 minutes); three review rounds (blockers 1, 2, 0; 12, 9 and 6 minutes: a tombstone marked by two wire flags the
  wire accepts, then a set beside the records whose drawer wiring was untested); three fix rounds of 9, 4 and 2
  minutes, the first waiting for B5i to land; four scoped gates of 2 minutes. The causes: a representation the plan
  left open and the builder chose from wire fields, and the slip.
- The project chat's B5k, the draft, 2026-11-09, in four landings: builder launched 21:11; the move of
  `chord_types_text` into `input/` (2e9ea678b) and the draft's own state (463b0e9f0) main 22:30, 79 minutes; the
  wiring (7efcfd230) and the rows (c46aa3690) main 22:39, 88 minutes. One draft per canonical row, holding only what wire's `post_text_fits` admits (a key or paste past it
  refused whole), its destination fixed at the first character, CR LF and CR made LF and other controls dropped as the
  drawer cannot show them, edited only in the Chat tenant (`DrawerInput::Chat`), drawn at the drawer's foot in at most
  four wrapped rows with a true count of rows not shown at every height; a retired row drops its draft. About 210
  product lines and 250 test lines over the four. Where the minutes went: the build (9 minutes, to about 207 product
  lines past its 110-line stop, the test written after the code); two splits, into three and then four commits (13
  minutes); a rebase onto B5j (3 minutes); four reviews in parallel (blockers 0, 0, 0, 1; 9 to 13 minutes, one by
  reading only because the build computer's root disk was full of the evening's review builds); one fix round across the stack (24
  minutes); a review of the whole stack (blockers 0; 8 minutes); a last fix of two commits (5 minutes); ten scoped
  gates of 2 minutes. The causes: a builder that did not stop at its size bound, so the change was split after it was
  built, and the full disk.
- The project chat's B5m, the post, 2026-11-09, in three landings: builder launched 22:43; the flag (760a6c2c9: a
  connection keeps whether its hello said the daemon posts plain text, and a post on one that did not is refused
  locally) and the name (9250e00ce: `[chat] name` in settings.toml) main 23:35, 52 minutes; the post (fa9070892) main
  23:40, 57 minutes. Enter posts the draft once, frozen while it
  waits, and only a `posted` reply for that post clears its own row's draft; every outcome is reported once, its words
  on the status line. About 180 product lines and 250 test lines over the three. Where the minutes went: the build (10
  minutes, which stopped at its size bound uncommitted, as its brief said); the split into three (5 minutes); three
  reviews in parallel (blockers 0, 1, 0; 9 to 10 minutes: part 2's manual said Enter posts before it did); one fix
  round across the stack (14 minutes); a review of the whole stack (blockers 0; 5 minutes; three of part 3's rules
  alive, two of them double-post risks); a last fix of part 3 (3 minutes); seven scoped gates of 2 minutes. The cause:
  a step of about 145 product lines planned as 55, so it was split after it was built.
- The project chat's B5n, older pages in the owner's one store, 2026-11-10, in two commits landed together: builder
  launched 2026-11-09 23:45, main 00:51 (a2f29504f, 3ec55215d), 66 minutes. The owner keeps up to 256 records above its floor, a hard ceiling of 276 while a reader stays on the
  oldest, trimmed in one pass after every change; a replacing snapshot replaces all, or keeps the older records when it
  overlaps; when the oldest held record is in view the drawer reads 20 older ones in a slot of its own, taken only while
  the floor it was asked below still holds and only as many as fit; a refusal, Slack's plan hiding history and an empty
  page each stop paging with words (CHAT-EMPTY-PAGE-NO-CURSOR noted). About 175 product lines and 365 test lines. Split
  into the store and the paging before it was built. Where the minutes went: the build (13 minutes); three review
  rounds (blockers 1 and 1 in parallel, then 0; 13 and 9 minutes: the store unbounded under a parked reader with a
  quadratic trim, and a page taken after its floor moved); three fix rounds of 13, 8 and 3 minutes; six scoped gates
  of 2 minutes. The causes: the plan's bound left open how a parked reader and the bound meet, and the paging rules
  were checked when a page was asked for but not when it arrived.
- The project chat's B5o, the message mark, 2026-11-10: builder launched 00:58, main 01:42 (07965073d), 44 minutes. ArrowUp and ArrowDown in the Chat drawer mark one held message,
  folded one key at a time; a mark moved out of view moves the view to show it; a mark whose header leaves the body
  moves to the nearest message whose header is inside, or to the first one shown when none is; a mark no longer held
  passes to the nearest newer one; a row change clears it; the marked header is drawn in the focus color
  (CHAT-MARK-SCROLL-SAME-FRAME, CHAT-MARK-ZERO-BODY and CHAT-RERESOLVE-KEEPS-ANCHOR noted). About 89 product lines and
  225 test lines. Where the minutes went: the build (13 minutes); two review rounds (blockers 1 and 1; 11 and 9
  minutes: the mark could sit on a sliver with its header off screen, then the builder's own fallback could still mark
  a one-pixel header); two fix rounds of 5 and 2 minutes, the second read by the session in place of a third review;
  three scoped gates of 1 to 2 minutes. The cause: the brief left the builder to define "in view", the one term the guarantee turns on, so each
  review found a definition that let the mark leave the person's sight.
- The project chat's B5p, one thread view, 2026-11-10, in three commits landed in two pushes: builder launched 01:46;
  the view (85f14caf7) main 03:15, 89 minutes; the owner's reserve and the thread's reads (6afab7bcf, 90002ae5f) main
  03:27, 101 minutes. ArrowRight opens the marked
  message's thread and Escape, a row switch, hiding the drawer or its channel's watch changing closes it, the
  channel's place kept; the title keeps the link's words over a thread; the thread is read whole, 20 at a time through
  the reads in flight, each reply taken only for the read it answers, repeats dropped, up to 156 messages with the
  channel's older records giving way and never its newest 100; refused reads asked again on the pace with words
  (CHAT-THREAD-REREAD-CLEARS and CHAT-THREAD-RETRY-WHILE-DOWN noted). Posting into a thread is the next landing. About
  230 product lines and 535 test lines over the three. Where the minutes went: the first build, stopped at its size
  bound at about 200 lines for what the plan put at 55 (6 minutes); the split into the view and the reads (21
  minutes); the view's review (blockers 1, 8 minutes: the title hid a lost link) while the reads were split again into
  the reserve and the reads (13 minutes); the view's fixes and the stack rebuilt on them (17 minutes); a review of the
  stack (blockers 0, six should-fix, 14 minutes: a thread outliving its channel's watch, repeats within a page, a held
  read surviving a link change); a fix round (12 minutes); a second review of the reads (blockers 0, four should-fix,
  12 minutes); a last fix of tests and records (2 minutes, read by the session); seven scoped gates of 1 to 2 minutes.
  The causes: the plan sized the whole step at 100 product lines, half what its first part took, so it was split twice
  after it was built; and the reviews kept finding rules a thread shares with the channel (the title, the watch, the
  reads in flight) that the plan stated for the channel alone.
- The project chat's B5p, its last part, posting into a thread, 2026-11-10: builder launched 03:31, main 04:08
  (ae5a44dcb), 37 minutes. A draft begun while a thread is open
  posts into that thread and keeps that destination through a close, a row switch and a reconnect; a channel draft
  stays the channel's; the line under the draft names where it goes; after the person's own post into the open thread
  it is read again whole through the one restart, which gives up the read in flight first; the thread is matched by
  host, workspace, channel and parent, whatever row posted. About 75 product lines and 150 test lines. Where the
  minutes went: the build (5 minutes); two review rounds (blockers 1, then 0; 10 and 9 minutes: a post made while the
  thread's first page was in flight took that page's old answer as its reread, so the person's reply did not show and
  could be posted twice); two fix rounds of 6 and 3 minutes, the second read by the session; three scoped gates of 1 to
  2 minutes. The cause: the brief named the reread after a post but not its race with the read already in flight,
  the value matching the plan states for every chat read.
- The project chat's B5q, selection and copy, 2026-11-10, in two commits landed together: builder launched 04:11, main
  04:50 (4a2be095b, bbfdab4fc), 39 minutes. A left press in the
  chat's records focuses the drawer and a drag selects text inside one message's body, the preview's selection over that
  record's buffer, cleared by any press elsewhere, an edit, a new width or scale, the record dropped or evicted, the
  mark moving onto or off it, a row reset and a thread opening; the tint joins the one batched selection paint;
  Primary+c copies the selection or the marked message's shown text, header excluded; a chat selection is never shared
  with the agent. About 125 product lines and 355 test lines over the two (test modules inside product files
  counted as test). Where the minutes went: the build, stopped
  at its size bound at about 122 product lines with no test yet (3 minutes); the split into the selection and the copy,
  with every test written then (13 minutes); one review of the stack (blockers 1, 14 minutes: opening a thread set the
  channel's view aside with its selection, so a press during the thread could not clear it and it came back at close);
  one fix round (5 minutes, read by the session); four scoped gates of 2 minutes. The causes: a step planned at 65
  product lines came to 122, and the thread view's parking of the channel's view, landed one step before, carried
  state the plan had not yet given it.
- The project chat's B5r, the native witness, 2026-11-10: builder launched 04:52, main 05:19 (2405fbbf0), 27
  minutes. A fifteenth State fixture drives the real window's chat through its State: a row
  listed and Chat shown, a mapped resolve, a watch, a snapshot and older pages to 200 messages, PageUp to the oldest and
  back, the wheel through the window's own wheel code, Alt+Up, a resize of the canvas with 256 records of 8 KiB, the
  mark, a thread opened, read and closed, a typed and pasted draft posted once, the link dropped and back and a lost
  feed; it prints the frame times and asserts none (`chat-witness frames=431 max_ms=283.6 p95_ms=9.4
  resize_ms=195.8`, under a virtual display on another computer, since the build computer lacks a library the window
  needs). Its limits: the window's own resize event and the two key handlers are not run (CHAT-WITNESS-KEYS-COPIED
  noted). No product lines; about 360 test lines. Where the minutes went: the build (12 minutes); one review (blockers
  1, 9 minutes: the wheel step skipped the window's wheel code that another fixture already calls); one fix round (3
  minutes, read by the session); two scoped gates of 2 minutes. Hosted runs on main tonight: two Windows reds in
  other subsystems' tests, each passing on the runs around it (BENEATH-TWO-WRITERS-WINDOWS and
  REGISTRY-TEMPFAIL-LOCK-TURN noted).
- Platform's write beneath a root on Windows closes its temporary file's handle at the rename, 2026-11-10: builder
  launched 05:33, main 05:42 (5f3e51af4), 9 minutes. Each writer kept its renamed file's handle,
  which shares no deletion, open through the folder's sync, so a second writer of the same name was refused with access
  denied once the sync outlasted its retries (BENEATH-TWO-WRITERS-WINDOWS, now Closed). About 10 product lines added
  and 17 removed, and 18 test lines. Found from a hosted Windows red on a commit that touched no platform code; the
  diagnosis read the cause from the code and the hosted log (14 minutes, before the builder). Proven on hosted Windows
  by two scratch-branch probes with a 1000 ms delay before the folder's sync: the new test and the two-writers test red
  at the parent with the hosted log's error, all 32 beneath tests green with the fix. Where the minutes went: the build
  (2 minutes); the probes (6 minutes, while the gate ran 2 and one review 6, blockers 0).
- No daemon test reaches the live comm folder, 2026-11-10: builder launched 06:25, main 07:14 (102b3b766), 49 minutes. Under test, the one comm-home resolver aborts the run, naming
  the test and the path, when the home it resolves is outside the temporary folder (TESTS-REACH-LIVE-COMM-HOME, Closed).
  Found by REGISTRY-TEMPFAIL-LOCK-TURN's diagnosis, which saw four destroy tests prune and lock the comm folder their
  environment named; the guard then found 31 tests reaching it (destroy 4, reauth 16, create rollback 5, agent
  environment 5, agent argv 3), each now isolated or reading no environment. About 29 product lines and 90 test lines.
  Where the minutes went: the build (28 minutes: the class was eight times the four named, and a blocking task's join
  swallowed the guard's first form, a panic); one review (blockers 0, 10 minutes: three more callers swallowed a
  panic); one fix round (6 minutes: the guard aborts, which deleted the re-raising helper and its three call sites,
  read by the session); two scoped gates of 2 minutes. The cause: the brief sized the class by the diagnosis's four
  tests, and a guard that panics can be caught.
- Every test that takes the comm registry lock holds its turn guard, 2026-11-10: builder launched 07:15, main 07:29
  (aceaebe3a), 14 minutes. The lock's in-process turn is shared by the whole test process and its
  wait counts inside a test's bound, so other tests' holds spent a 1 second bound on a slow runner
  (REGISTRY-TEMPFAIL-LOCK-TURN, Closed): every lock-taking test now holds the guard, for write when its assertion rests
  on a bound under 10 seconds, and the shared test home waits the product's 10 seconds. No product lines; about 40
  test and record lines. The diagnosis (58 minutes, before the builder) reproduced the hosted red on Linux by slowing
  file syncs: red 10 of 10 at the base, green 9 of 9 with the fix. Where the minutes went: the build (10 minutes,
  applying the diagnosis's diff by hand where the comm-home guard had moved code, the check red at main and green with
  the fix); one scoped gate of 2 minutes; no review (test-only, the diagnosis's diff read by the session).
- The comm-home guard's fix forward, 2026-11-10: builder launched 07:37, main 07:57 (eb2b76a19), 20 minutes. The guard's landing (07:14) turned main red on all three hosted systems and in the unscoped local
  gate: its search for tests reaching the comm folder had set `HOME` inside the temporary folder, so tests that find
  the folder through `HOME`, or `USERPROFILE` on Windows, were missed. One such test on Linux and macOS (found by
  running each of the 1,526 unit tests in its own process with the guard printing instead of aborting, under both
  settings) and three on Windows (found by reading) are isolated; about 5 test lines. Main was red from 07:14 to this
  landing. Where the minutes went: the build (15 minutes); the unscoped gate (3 minutes, `ALLDONE`), run instead of the
  scoped one because the scoped gate had passed the guard (GATE-SCOPED-MISSES-SHARED-CALLEE noted, then closed: a
  diagnosis found the scoped gate ran the same job and the test was a race, COMM-GUARD-RACES-ENV); no review (test
  isolation only, read by the session).
- The window's per-user settings in platform's config folder (WINDOWS-SETTINGS-NO-DURABLE-HOME), 2026-11-10: found
  13:19 while the maintainer used the Chat drawer on a Windows window at 0.7.1-rc.3 (the window read no settings file,
  so Enter never posted); builder launched about 13:27, main 14:14 (227a75877), about 47 minutes. About 25 product lines (discovery takes platform's resolver; the Windows launcher's default deleted), 80 test
  lines, and the manual's discovery order stated once. Where the minutes went: the build (8 minutes); review round 1
  (blocker: a new test that would fail on Windows, where the resolver reads neither `XDG_CONFIG_HOME` nor `HOME`);
  the amended commit's scoped gate failed (an edited skill whose project copy was not edited, which must stay
  byte-identical); review round 2 (the same copy, two unpinned rules); three scoped gates of 2 to 3 minutes. The
  Windows-only test first ran in the hosted run on main, green.
- The preview takes an agent's path in the tree's spelling and marks a refused preview (PREVIEW-PDF-STALE),
  2026-11-10: reported by the maintainer 13:24 (a PDF not updated in the preview when a new one is generated); diagnosis
  13:2x to 13:50 (an agent badged `$PWD/../x.pdf`; the window kept the `..`, the daemon refused it, the pane kept the
  older bytes unmarked, and the live refresh never matched the watcher's id); builder launched 13:52, main 14:47
  (1cb38101d), 55 minutes from the builder and 83 from the report. About 95 product lines and 130 test lines:
  one fold at the window's three ways in, a refused preview titled as such, and a badge that a change event re-fetched
  during its load now clears (found by review round 1 and taken into the same landing). Where the minutes went: two
  test rounds the session asked for before review (the wiring and the live refresh pinned through the native State
  harness, run on a second computer under a virtual display); review round 1 (blocker: a row switch restored the
  stale view unmarked); review round 2 (no blockers; three small fixes); four scoped gates of 2 to 3 minutes.
- P14, a filing may name its expected row, 2026-11-10: builder launched about 13:34, main 15:10 (be8ebb740), about 96
  minutes. About 100 product lines (the filer and the inbox) and 230 test lines. Where the minutes went: the
  build (29 minutes); review round 1 (blocker: daemons from 0.7.0 on ignore the new field, so a forwarded or offered
  request would be filed as an ordinary one; should-fix: two 2 s lock waits in series against a 3 s forward bound, and
  a stuck inbox holding the whole registry lock); the architect's two departures from the plan of record (a request
  naming its row is admitted only by a daemon that appends to the folder itself, never forwarded or offered, the
  forwarding code deleted; the inbox lock first, then the registry lock, within one deadline), with the plan amended;
  review round 2 (no blockers; a test's turn lock and a doc comment); three scoped gates.
- The Chat drawer asks for the posting name once and saves it (CHAT-NAME-ASKED-ONCE), 2026-11-10, three landings:
  the settings write (5e9083a56, 15:44), the prompt's state and foot (245e1cb2b, 15:45) and its keys and save
  (b682e8940, 15:47). Builder launched 14:15, the last on main 15:47, 92 minutes. About 146, 77 and 90 product
  lines; the first is over the 120-line rule with its strict check, kept whole because it has no caller. Where the
  minutes went: the first build came to 217 product lines in one commit and was split; review round 1 of each part
  (no blockers; the write could leave a file the daemon's strict reader refuses, which would stop folder trust, now
  checked with the `toml` crate before writing; the prompt outlived a row switch, a hide and a reconnect); review
  round 2 of both (no blockers; three small fixes; the prompt split again at the reviewer's seam); the third part's
  whole-scope gate went red in a rows test the window cannot reach (ROWS-ROLLBACK-TEST-RACE), and it was gated again on
  its own change, green.
- P13, an installed tool runs every part it sources, whatever their number, 2026-11-10: builder launched about 15:37,
  main 15:49 (cf9d0f596), 12 minutes. 20 test and record lines, no product code; read by the
  session, no review (test only); one scoped gate.
- The Chat drawer follows a row switch at once (CHAT-ROW-SWITCH-LAGS), 2026-11-10: reported by the maintainer about
  13:40; diagnosis to 14:14 (the window dropped a channel's watch at a row change and asked again only after its own
  one-second pace and the next idle frame); builder launched 14:15, main 16:03 (333e9430b), 108 minutes from the
  builder. About 80 product lines (the last two channels' records kept across a switch, the short asks, the
  chat's next ask joined to the window's idle deadlines) and about 600 test lines, including a fixed-seed walk of
  12,000 orders over three channels (about 4 s). Where the minutes went: four review rounds, the first three each with
  a blocker (a change event between the take-up and the snapshot; a recovery restarted before its snapshot; records
  held before a channel's first whole state counted as history, found by the strongest reviewer), the walk added to
  close the class; the fourth round no blockers, its model fix taken; five scoped gates.
- P16, one reader for every inbox's lines from one sender, 2026-11-10: builder launched about 16:45, main 17:43
  (f4f94b9b5), 58 minutes. About 55 product lines (the reader, the complete-line rule moved into it from the
  cursor) and 72 test lines. Where the minutes went: the build (13 minutes); review round 1 (blocker: an inbox file or
  folder that could not be read gave a partial or empty answer, the skipped inbox its lock rule exists to prevent, which
  would let the chat's rebuild file a post twice; should-fix: two copies of the complete-line rule, the lock-fault rule
  untested); review round 2 (no blockers; the folder rule and "creates no inbox" unpinned, its two tests taken, landed on
  the builder's reds without a third round); three scoped gates.
- P15, one poll prints a bounded batch, and the Stop hook blocks again after it, 2026-11-10: builder launched about
  16:22, main 17:56 (fc88d046c), 94 minutes. About 30 product lines (the poll's byte budget and its count line,
  the hook's mark of total and unread) and 110 test lines. Where the minutes went: review round 1 (blocker: the hook
  keyed on the inbox total let a turn end with mail unread after a partial poll); review round 2 (no blockers; the
  records' limit unstated, a stale bound, the tick rule in six places, the mark's total half unpinned); review round 3
  (no blockers; two stale comments and the limit sentence too narrow, landed on the session's read of the records diff);
  a rebase onto P16, clean; four scoped gates.
- B3a, the chat's owner runs from the service's start, 2026-11-10: builder launched about 16:45, main 18:30
  (b3b1f7728), 105 minutes. About 65 product lines (`Chat::boot`, the one composition for the daemon and the
  rig; `begin` private) and 80 test lines. The product code was judged right in every round; the minutes went to its
  tests: review round 1 (blockers: the test never took the daemon's boot path, and its log check raced tracing-core's
  call-site cache, 13 of 20 runs failing beside one sibling); review round 2 (blockers: the owner test watched before
  the socket's hello, 3 of 20 failing; the log check bypassed platform's `test_log`, which already was the one capturing
  subscriber); review round 3 by the strongest reviewer (no blockers, 385 runs without a failure; two record lines);
  four scoped gates.
- B3b, one bounded, marked mail body per channel post, 2026-11-10: builder launched about 17:15, main 18:40
  (2d4eb9dcb), 85 minutes. About 105 product lines (`mail.rs`; the Slack id grammar made config's one copy) and
  280 test lines. Where the minutes went: before review, the id grammar moved to its owner and the push sweep stopped
  the maintainer's first name, copied into tests from the plan's example; review round 1 (no blockers; 20,000 hostile
  records fuzzed, no forged line; the cut halved the text, an omitted record read as an empty post); review round 2 (no
  blockers; a files-only body could pass the bound by four bytes, the line-end cost unpinned); review round 3, narrow
  (no blockers; 115,000 bodies matched an oracle written from the rules; two tests); two rebases; three scoped gates.
- B3f, the scan read and no thread cursor under a lower bound alone, 2026-11-10: builder launched about 18:11, main
  18:46 (4d4579730), 35 minutes. About 125 product lines (the scan shares the drawer's request builder and page
  parser) and 430 test lines; closes SLACK-REPLIES-CURSOR-DROPS. Review round 1 (no blockers; every drawer read
  compared before and after, identical but for the refused form; a replies scan kept its parent outside the bounds;
  reds by `unwrap`), its fixes landed on the builder's reds; two rebases; two scoped gates.
- B3e, a channel's boundary file and its filed set in memory, 2026-11-10: builder launched about 18:41, main 19:04
  (5ea47a681), 23 minutes. About 77 product lines and 134 test lines. Review round 1 (no blockers;
  20 of 21 mutants killed; the filed set's trim at a start dropped filings above the boundary, which the next pass would
  file again, so the bound became soft; `contains` now true at or below the boundary), its fixes landed on the
  builder's reds; two scoped gates.
- B3d, a delivering configuration of at most 32 channels, each with its own floor, 2026-11-10: builder launched about
  18:51, main 19:10 (75242faa4), 19 minutes. About 56 product lines and 100 test lines. Review
  round 1 (no blockers; two floor mutants survived, the malformed value carried no ordinal, the resolution carried the
  hub's value), its fixes landed on the builder's reds; two scoped gates.
- P18, one chat listener per comm folder, 2026-11-10: builder launched about 18:32, main 19:13 (d22e6c096), 41
  minutes. About 110 product lines (the lock in the comm folder's `chat/`, a held start tried again each minute,
  the step-down) and 200 test lines. Review round 1 (no blockers; ten mutants killed; a hub move probed end to end; a
  held start gave up for good on a topology being edited, now only on one naming another hub), its fixes landed on the
  builder's reds; two rebases by the session; three scoped gates.
- B3c, the watch model hands every new record of a delivering channel over, 2026-11-10: builder launched about 19:17,
  main 19:36 (2fe137150), 19 minutes. About 35 product lines and 70 test lines. Review round 1
  (no blockers; 9 of 12 mutants killed; a separate take of the arrived records could be forgotten), and the session
  chose the reviewer's simpler shape: the pump and the start return the handover, which the caller must use, and the
  separate take, its buffer and its stop check went; one rebase; two scoped gates.
- B3h1, the recovery traversal's channel walk and its horizon, 2026-11-11: builder launched about 07:12, main 08:04
  (4fdbd1889), 52 minutes. About 98 product lines of code (139 with comments), the fake Slack's history pages
  (98) and 335 test lines; the thread walk is the next landing, split before the build. Where the minutes went: review
  round 1 (no blockers; nine mutants; the horizon's taking from the first page alone, the step back by a page's raw
  oldest timestamp and one skipped pace were unpinned, and the contract let a caller commit before the thread walk);
  two narrow rounds on the pace test, whose first gap carried the first connection's handshake, state the test does not
  own; a gate whose results were complete but whose wrapper hung on a user service manager another agent had broken,
  read by hand; two scoped gates.
- An SVG's image reads no file or URL, 2026-11-11: builder launched about 08:33, main 09:03 (fe6a459a7), 30 minutes. About 19 product lines and 100 test lines; closes SVG-IMAGE-HREF-READS-LOCAL-FILES. It follows an
  in-process hardening of the SVG reader that did not land after three review rounds, each finding new ways a file
  could still hold the window; the plan now draws a file's SVG in a bounded child process, and this is its first
  landing. Review round 1 (no blockers; 49 hostile spellings traced at the system-call level read nothing, against 42
  reads and 5 hangs at the base), its fixes (one table over four elements and three spellings) landed on the builder's
  reds; two scoped gates.
- The chat drawer's look, L1: Slack's dark colors, the header, the origin badge, the mark band and the selection,
  2026-11-11: builder launched about 08:12, main 09:06 (1434b66a9), 54 minutes. About 163 product lines added
  and 122 deleted, 368 test lines added. Where the minutes went: review round 1 (no blockers; the manual
  called the lighter band darker; the run finder moved without a test; the frame's order of layout and rectangles was
  untested, so the layout now returns the frame's rectangles and no order remains; the badge's line height unpinned);
  two amend rounds; one rebase by the session; two scoped gates.
- The chat drawer's look, L2: message groups, the gutter and the group's tile, 2026-11-11: builder launched about
  09:08, main 10:04 (7500bbf6e), 56 minutes. About 171 product lines added and 62 deleted. Where the minutes
  went: a scoped gate red on one host and green on another, a test whose expected eviction sat at a font's wrap point
  (fixed by visiting every scroll position and widening the test's body by the gutter); review round 1 (no blockers;
  33 mutants of the grouping and lead rules killed; the tile's scale, color and fit unpinned; a header-only record's
  tile ran into the next; a page joining above moves every record below it); three amends; two rebases by the
  session; three scoped gates.
- One update runbook for an agent, in `docs/`, 2026-11-11: asked for about 07:40 (a one-line message that
  sends any computer's agent to it, which was to work and be foolproof), main 10:34 (808f2c6d1), a records landing
  of about 180 runbook lines. Where the time went: each round of real runs found a way an update would fail for a
  person, and each fix needed another run. Five hosted probes on macOS and Windows and container runs on Linux, from
  every 0.6 and 0.7 start tried: GitHub's listing refused anonymous calls from a shared address (the newest release is
  now read from the latest-release redirect), the installer enrolled the folder it was run from (the command moves
  home first), Git Bash had no form. Runs of an agent inside a real 0.6.6 row found that the update ends that agent
  mid-run while finishing, that its row starts a new conversation, and that with a live REPL the installer asked on the
  row's terminal and waited forever (the command now gives it none; INSTALLER-ASKS-A-ROWS-TERMINAL). Three review
  rounds (blockers: ending every agent without asking; the in-row path unrun; a shared home skipping the question; an
  older skill triggered by the message's words; the terminal hang; a contract naming a test that does not exist). One
  miss of the session's own: a probe script was edited while a run read it, which lost one case's mail check.
- The chat drawer's look, L3: day dividers, the time alone in the header and Slack's thread summary, 2026-11-11:
  builder launched about 10:37, main 11:27 (4e3954a1e), 50 minutes. About 106 product lines added and 20
  deleted (the plan said 80; the divider's lead line moved line indexes in existing tests). Where the minutes went: the
  session moved to another account between the build and the review, which ended the builder, and its fix list first
  reached the reviewer by the builder's old name; review round 1 (no blockers; 13 mutants killed; widths 30 to 700 px
  at four scales and midnight in every half-hour offset held; a marked record could count as in view with no band
  drawn below a divider); one amend by a new builder; two scoped gates. The divider is centered in the text's width,
  half a gutter right of the drawer's middle, as recorded in the contract.
- Platform's primitives for a process that bounds itself, the SVG child's second landing, in two, 2026-11-11: builder
  launched 11:29; the capped allocator and the exit by a code on main 12:26 (37958a6c2), the inherited descriptors,
  crashes as exits, the CPU limit, ending with the parent and the Windows job's assigned child on main 12:27
  (7e5ab2b88); 58 minutes. About 120 and 130 product lines. Where the minutes went: the change passed the
  stop at 154 lines and was split into two commits, each gated alone; one hosted probe on macOS and Windows (macOS
  enforces the CPU limit and kept no crash report; a Windows child ended 50 ms after its job closed); review round 1
  (one blocker: a single request near the address space's size wrapped the allocator's running total and let the cap
  go; three allocator mutants survived; the guarantee said every bound ends by a code where three end by a signal or
  the system; on macOS closing inherited descriptors also closes the system frameworks' own, so the child's real
  tests must run there); one rebuild of both commits, a second probe and two gates. Measured: disarmed, the allocator
  adds 0.8 ns to an allocation.
- The SVG child's start cost, measured before its third landing, 2026-11-11: warm medians of 20 starts from a 300 MiB
  parent, the window's binary started to print its version and, apart, a fresh process loading the system fonts:
  Linux 1.5 and 15.3 ms, macOS 7.5 and 10.4 ms, Windows 63.3 and 10.9 ms (an empty process 4.3 ms there; hosted
  runners for macOS and Windows). Windows is past the plan's 50 ms by the start of its 35 MB binary, not by fonts, so
  fonts stay loaded for every draw and a page's equations will go to one child as a batch. Cold first runs: Windows
  fonts 2,993 ms, inside the child's 10 s wall.
- The SVG child, `sot --draw-svg`, with no caller, 2026-11-11: builder launched 12:47, main 13:48 (4c5519034, three
  commits), 61 minutes. About 125 product lines and 260 test lines. Where the minutes went: one hosted probe on
  macOS and Windows (a macOS child that closed its inherited descriptors still draws, and leaves no crash report; a
  Windows stack overflow ends the child in 102 ms and leaves no dump; whether Windows shows an error dialog cannot be
  seen on a hosted runner, so a lab Windows computer must show it before a person sees the child's drawing); review
  round 1 (no blockers: a reply still in the buffer was lost when a later job crashed; the error text's bounds had no
  test; SVG's library can print a warning line to standard output, which a later platform landing closes); round 2
  (no blockers: the draw thread's panic arm unpinned; the record's Windows wording); two fix commits and three gates.
- A row left before its preview came back, PREVIEW-NOT-FOLLOWING-ROW, 2026-11-11: seen by the maintainer and, the same
  hour, by another session's row showing a file of another project; diagnosis launched about 14:50, main 15:49
  (c84ffa166, e2b9abd1a), 59 minutes; from the fix's commit to main 23 minutes. About 20 product lines and 140
  test lines. Where the minutes went: the diagnosis (35 minutes; from the daemon's log, the row was left 0.34 s after it
  asked while the daemon took up to 13 s per preview during a sweep of rows, and was entered 119 times the next day
  without asking again), its diff applied as written; review round 1 (no blockers: the fixture pinned only the side
  that asks again, so a fix that fetched on every visit would pass; two clears where one serves); one fix commit and
  two gates.
- The update runbook moves every daemon a window dials before that window, 2026-11-11: the maintainer at about 13:10,
  reported that the directions left a window orphaned from daemons not yet updated, and later that users who followed
  the exact instructions had systems that updated but would not connect for a window and daemon version mismatch; builder
  launched 13:52, main 18:05 (8494686d7 to 5756c144e, five commits), 4 hours 13 minutes. About 270
  runbook and guide lines. The cause: the runbook updated only the computer its agent ran on, and a window and its
  daemon on two computers refuse each other across 0.6 and 0.7; its first proof had run single computers only. Where
  the time went: the cases themselves (two-computer groups, window-only laptops, a home several computers share, a
  hub with a window, pairs with no group file, every split state the old text left, each red on the old text first,
  in containers with the real 0.6.6 and 0.7.0 releases); four hosted probes on macOS and Windows, two of them failing
  on the probe's own scripts; four review rounds with five blockers (a shared home's one record; two orders that
  pointed at each other; a pair with no group file left broken; a lookup that could lead a person to overwrite a
  group's file on its hub; flags that would declare every window computer a dialed daemon) and nine should-fixes.
  The maintainer asked during it that the same message, sent again, take people from wherever the old text left them.
- A copy from the agent's pane joins the rows the terminal wrapped, PANE-COPY-KEEPS-WRAPS in part, 2026-11-11: builder
  launched 18:08, main 18:26 (d6816fd1a, 16d271b44), 18 minutes. About 8 product lines and 33 test lines. Review round
  1 found that the person's case was not this one: the command broke at a space, where Claude Code wraps its own lines
  (its continuation rows indented two columns), so the terminal's wrap flag is not set there and no copy can tell the
  break from the program's own; the item stays open for that half. The round also found a wide character's second cell
  copied as a space. One fix commit and two gates.
- v0.7.1-rc.4, 2026-11-11, on the maintainer's word (cut once the runbook and copy fixes landed; drawing on PDF pages
  goes to 0.7.2): the full local gate at 3292f8dd8 passed in 4 minutes (18:30 to 18:34); the cut at 18:37 from a fresh
  clone (release e04294f97, the line's next stamp after it); the release run green on every leg, the draft ready about
  18:57; installed by archive on the hub (pass, the daemon restarted by the installer, every window reattached) and on
  one window computer by its own session (pass, its rows unchanged); the cross-computer mail matrix 6 lines, 0 failures,
  after a first run with the hub's responders not started. Named consumer: the maintainer at that window computer;
  named checks: rows switched quickly each show their own file, a long line the terminal wrapped copies as one line,
  the chat drawer's look, and the chat's name prompt at the first post.
- The SVG child's replies on a private stdout, its fourth landing (2c), 2026-11-11: builder launched about 19:12, main
  19:40 (b9cc2c29c, 1c7e7b281, e231c0ba3), about 28 minutes. About 85 product lines and 85 test lines. One hosted probe
  on macOS and Windows before review (the first run of the Windows duplicate-and-redirect sequence, green), review
  round 1 (no blockers: nothing tested that the private copy is not inherited, and a grandchild holding it stalled the
  parent's read 5 s; the records named a console writer as the limit, which never reaches a pipe, in place of a copy
  made before the call), one fix commit, a second probe and two gates.
- The SVG child's runner, its fifth landing (3a, 3b), 2026-11-11: builder launched about 19:42, main 20:30 (592d146e9,
  6039df26e, e63d60b71), 48 minutes. About 180 product lines and 320 test lines. Where the minutes went: the
  change passed the stop at 177 code lines (the plan said 95: the Windows branch, the check on each reply and a second
  thread, so a binary that never reads its input is refused at its first line rather than at the wall) and was split
  into the start and the finish, each gated alone; one hosted probe on macOS and Windows; review round 1 (no blockers:
  the start's environment and silenced error output were tested only through a helper, so removing both left every
  test green; the descriptor test failed 2 of 150 runs while the child opened font files; no guard ended the child if
  a thread failed to start); one fix commit, a second probe and three gates.
- The SVG draw worker, its sixth landing (4, in two parts), 2026-11-11: builder launched about 20:33; part 1 (the
  runner's stop, its two kinds of end, the source's generation) on main 21:10 (bb6a46d55), part 2 (the worker) 22:46
  (ec716bf86, 43ff2f198, 9f639f020); 2 hours 13 minutes, an hour of it held for the account's five-hour window.
  About 80 and 177 product lines (the plan said 90 in all) and 340 test lines. Where the minutes went: the change
  passed the stop at 283 code lines and was split; review round 1 (part 1 clean; part 2 one blocker: the waiting-input
  bound counted every generation, so a hostile file's queue would refuse the next file's own preview for good; three
  rules untested; a simpler worker in which a new generation stops the running draw itself, which the fix took, 19 lines
  fewer); review round 2 (no blockers: a lock held across the wake); two fix commits and four gates.
- A markdown figure's SVG drawn by the worker, the SVG child's seventh landing (5), 2026-11-11: builder launched about
  22:51, main 23:18 (823a118a0, 9b9a0b453), 27 minutes. About 110 product lines (the plan said 35) and 190 test lines.
  The builder first added a public open entry naming a weakness that is still open through math; it was taken out
  before the push, since the list holds no unfixed weakness. Review round 1 (no blockers: the window's code that
  collects outcomes was untested, so dropping the loop left every SVG figure pending forever and passed; the routing
  moved into the figure store, where its mutants go red; the frame's one call to it still needs a real window to pin);
  one fix commit and two gates.
- An `.svg` file previewed as its picture, the SVG child's eighth landing (6, in three parts), 2026-11-12: builder
  launched about 23:25 the day before; the fit ask and the one drain on main 00:04 (9544bf2c6, 5c2da1bac), the preview
  00:39 (9c6e30c89, 99d00ee09, be83b267c); 74 minutes. About 280 product lines (the plan said 110) and 450 test
  lines. Where the minutes went: the change passed the stop at 258 code lines and was split in three; one hosted probe
  on macOS and Windows; review round 1 (no blockers: a text-size change showed the file's text until the redraw and
  asked a stale layout's size; a file not UTF-8 showed the previous file's text; the cache kept up to 1 GiB of file
  bytes, now a digest); round 2 (no blockers: the not-UTF-8 line missed the markdown route); two fix commits and five
  gates, one widened to the whole run by a lock change.
- Math through the worker in one batch per frame, and the Monitor's clamp, the SVG child's ninth and last planned
  landing (7), 2026-11-12: builder launched about 00:45, main 01:20 (0e79eec01, 4d5f5b06b), 35 minutes.
  About 100 product lines net (the plan said 70) and 400 test lines. A page of 50 equations whose replies had all
  arrived drew in one child in about 180 ms, against about 3 s with one child per equation (measured with that mutant);
  replies that arrive one at a time cost one child per worker pop. Review round 1 (no blockers: nothing asserted that a
  page went to one child, so the per-equation mutant passed every test; a batch refused at submit was untested); one
  fix commit and two gates. The standalone math pane's draw that it deleted filled a slot no frame showed; that slot's
  plumbing is a deletion of its own.
- The hosted run after the math landing was red on Windows, 2026-11-12: a test of a batch whose child ends early gave
  the child a 1 s wall, and a Windows child's cold start (about 3 s to load fonts) passed the wall first. The landing
  ran no hosted probe, on the session's judgment that nothing in it was specific to one system; a test that starts the
  real child is. Fixed forward in 30c44047e (the test ends its child at its heap instead), on main 01:4x after a hosted
  probe on macOS and Windows; about 25 minutes red.
- The markdown preview's dead SVG slot deleted, 2026-11-12: builder launched about 01:23, main 01:45 (da0d8c002,
  f2444af79), 22 minutes. About 50 lines removed, nothing a person sees changed. Review round 1 (no blockers: the
  preview's shown flags were a tuple of five read by position, so a reader shifted to the wrong flag compiled and
  passed every test; the flags are now a named struct).
- The chat drawer's look, L4a (Slack's inline styles: bold, italic, strike and code), 2026-11-12: builder launched
  01:46, main 02:45 (cc855d902, c276093d9, 922c3f86e), 59 minutes. About 120 product lines of code (about 180
  added with comments; the plan said 110) and 210 test lines. Where the minutes went: the build took 11 minutes, then
  two review rounds of about 15 minutes each and two fix commits. Review round 1 (no blockers): the parse was quadratic
  on a long line of openers and runs every frame for every placed record, 13 to 20 ms for one 8 KiB line, now linear
  (0.2 ms) with a test that counts the scan; `**x**` showed half a style; the guide stated Slack's rules as fact, now
  the drawer's reading of them, unconfirmed (the plan's premise PB, a person's message from the desktop app, unrun);
  three drawing and copy claims had no test. Round 2 (no blockers): the scan's memory per marker and per line had no
  row that failed when either scope was dropped. The builder ran its first suite with the real home folder, against
  its brief; nothing under the window's folders changed, and the one daemon test sets its own.
- B3h2, the recovery traversal's thread walk, 2026-11-12: builder launched 02:47, main 03:19 (18bd75845, 91de4d807,
  c76ce99b5), 32 minutes. About 76 product lines net (126 added, 50 removed: the channel and thread
  walks now share one read and one candidate routine) and 230 test lines. Where the minutes went: the build took 11
  minutes, one review round 12, one fix commit 6 (tests and contract only), the gates 4. Review round 1 (one blocker:
  the contract let a caller commit to the horizon from a pass cut short at its mail cap, which loses the mail past the
  cap; the thread reads' halving and the boundary-above-U guard had no failing test; a thread Slack will not serve
  ends every pass on that channel, recorded as CHAT-DELETED-PARENT-THREAD-UNSERVED, to settle before any caller
  commits). No second review: the fix changed no product line. The first gate of the fix was run on a mistyped commit
  id, failed its checkout and still printed its pass line; it was run again on the right commit, and the session's
  gate script now stops when its checkout fails.
- B3g1, delivery's filing half, 2026-11-12: builder launched 03:21, main 03:46 (929e34120, 059ce507f), 25 minutes. About 100 product lines and 245 test lines. The plan's B3g came to about 220 code lines in one
  draft, so the builder stopped at the line limit four minutes in and the landing was split along the plan's own rule:
  this half is the one queue, the start's gate, pacing, the live `omitted` rule and the bounds; the pass half follows.
  The builder's draft corrected the plan's D5: a candidate queued or in flight counts as filed only once its filing
  returns so, or a commit could pass a live post whose filing is then refused. Review round 1 (no blockers; four rules
  had no failing test, among them the channel in the queue's key, whose loss would drop mail when two channels share a
  `ts`). One fix commit, tests and one product line; no second review.
- B3g2, delivery's pass half, 2026-11-12: builder handed the brief at 03:50, main 04:35 (56f664ca1, 4a883182c,
  fc9704724), 45 minutes. About 120 product lines and 390 test lines. Where the minutes went: the build took 7
  minutes, two review rounds of about 15 and 10, and three fix commits. Review round 1 (one blocker: the backoff and
  its retry instant were global, so one channel whose passes failed or were skipped, as an absent row or a thread Slack
  will not serve makes them, starved every channel after it, 100 passes to 0 over about 16 simulated hours; now each
  channel backs off alone under one pacing instant; six rules had no failing test; a randomized model of Slack, the
  socket, the owner and the rows, 960 runs, found no lost post a pass could see, no double filing and no boundary moved
  back). Round 2 (no blockers): the pace was set only after a completed pass, and a channel truncated at every pass
  could hold another's owed pass; ready channels now go least recently passed first.
- B3i1, the mail jobs (the recipient, the filing job, the commit job and the start's read), 2026-11-12: builder
  launched 04:36, main 05:14 (6f734cad9, b8a9ac9b2), 38 minutes. About 65 product lines and 220 test lines.
  Where the minutes went: the build took 16 minutes with the landing's measurement (50 guarded filings at the filing
  gap on the shared home while another thread took the registry lock with a 1 s bound 20 times: all 50 filed in
  11.3 s, all 20 takes in, the slowest 133 ms), one review round 13, one fix commit 4. Review round 1 (no blockers: a
  Claude row whose session is gone falling through to a Codex row had no failing test; the liveness check copied the
  filing's own admission and now calls it; the start's read grouped what delivery already filters; a refusal's
  sentence was dropped from the log). One run of the rows suite on the builder's scratch host failed 22 tests and was
  not kept; three later runs, and the reviewer's, were green; its cause is unknown.
- The chat drawer's look, L4b (links, mentions on their slug, Slack's special tokens), 2026-11-12: builder launched
  05:15, main 05:58 (54320c707, 5876dc479), 43 minutes. About 65 product lines and 240 test lines. Where the
  minutes went: the build took 13 minutes; the local gate failed one test the builder's host passed, and the review
  (about 17 minutes) found why: a wrapped mention's trailing space can hang past the width in one font and not
  another, and the product clips the slug to the body while the test expected the unclipped extent; a sweep of 3,602
  widths and scales found the product right in every one. The fix commit (7 minutes) makes the test expect the clipped
  extent over a range of widths, leaves a run's trailing blank out of its rectangle, and makes the rectangles hold in
  right-to-left lines (L4a's code boxes had the same fault); the gate then passed where it had failed. No second
  review: the fix was tests and ten product lines, and the failing environment proved it.
- The chat drawer's look, L5 (fenced code blocks and quotes), 2026-11-12: builder launched 05:59, main 06:36
  (ec0621859, 1bd59a437), 37 minutes. About 112 product lines (the plan said 100; the builder stopped at 120 and
  the landing was kept whole, since both halves share the empty line's fill and its copy) and 145 test lines. Where the
  minutes went: the build 13 minutes with a stop at the line limit, one review round 16, one fix commit 4. Review round 1
  (no blockers: a plain line between two quote runs or two blocks had no test of its two bars or two panels; the
  drawer's copy repeated the shared selection's join loop to leave out an empty line's shaped space, and the shared
  owner now takes a `shown` text per line instead). The gate passed first time in the container where L4b's test had
  failed, the brief having carried that lesson.
- INSTALLER-ASKS-A-ROWS-TERMINAL, the installer asks only where a person watches, 2026-11-12: builder launched 06:38,
  main 06:47 (b1ed6e40e), 9 minutes. About 12 product lines and 33 test lines. On Unix the questions go to the file
  `SOT_INSTALL_TTY` names, else to `/dev/tty` only when standard output or error is a terminal; an agent's shell tool
  captures both, so it gets the stop line at once instead of a question on its row's terminal. No review: the session
  read the diff and checked the one case it could break (the bootstrap starts the installer in the background with the
  person's terminal as its output, so `curl | bash` still asks); the gate's install smoke passed. The Windows witness
  stays owed (INSTALLER-WINDOWS-ASK-UNWITNESSED).
- SOT-INSTALL-SKILL-OWN-UPDATE, the install skill points at the one update runbook, 2026-11-12: builder launched 06:48,
  main 06:54 (90e885228), 6 minutes. The skill's two update sections (about 90 lines) became one pointer to the
  update runbook at its raw address, so an agent that takes the skill's route follows the runbook's order of
  daemons before windows; one test that the skill names the runbook and holds no installer command of its own, red
  10 of 10 before. No review: a text change with its test, read by the session. Found on the way:
  LEGACY-SKILL-LIST-BEHIND.
- The chat drawer's look, L6 (`(edited)`), 2026-11-12: builder launched 06:56, main 07:28 (4972afaf9, 5e2b6bd58), 32
  minutes. About 30 product lines across wire (the record's `edited`, last and left out when false),
  chat's normalization and the drawer, and 150 test lines. Where the minutes went: the build 11 minutes, one review
  round 11, one fix commit 6, the gates 4. Review round 1 (no blockers; a window of the last candidate reads the new
  key in every reply and event, since nothing in the tree denies unknown fields): `(edited)` was in every copy, so a
  copied code block pasted into the REPL would run it as a line; the session decided it stays out of every copy, by a
  glyph flag the copy cuts at, as L5's empty-line space; the record bound's test and the mark's color and size were
  unpinned. Slack's `edited` object is as Slack documents it; the plan's premise PC is unmeasured.
- The chat drawer's look, L7 (people by name), 2026-11-12: builder launched 07:29, main 08:18 (0a1469963, f05ccf214,
  97362d09e), 49 minutes. About 110 product lines across wire (the record's `names`, bounded at decode), chat
  (mention lookups in the fill, a reserve for the names inside the record bound, a fill that keeps its own finds),
  the daemon's watch (a change event named from the cache alone) and the drawer, and about 330 test lines; a first
  commit gave every crate's tests one record fixture behind a dev-only feature that the release features check now
  proves out of every shipped binary. Where the minutes went: the build 20 minutes in two commits, the whole local gate
  (the release check's script widened it) 5, one review round 15, one fix commit 8. Review round 1 (no blockers; the
  reserve is exact at every bound; four more feature faults all caught): a name was put into tokens inside code, the
  authors-first order was untested, and a large fill could lose its own first names to the shared cache's eviction.
  No second review: three fixes, each with a test red against the old behavior.
- The chat drawer's look, L8 (channels by name), 2026-11-12, the first landing after the session moved to another
  account: builder launched 08:19, main 08:50 (05a793f7a, 2f2c722e9), 31 minutes. About 60 product
  lines, almost all in chat's name fill (`conversations.info` through the same door, cache, deadline and cap), and 270
  test lines. Where the minutes went: the build 10 minutes, one review round 9, one fix commit 7, the gates 4. Review
  round 1 (no blockers; the new call goes only through the one door with its id validated, and no person's name can
  land on a channel): a refused channel lookup was asked again for every channel of every fill, and a rate-limited
  answer would pause every Slack read for its wait, so a fill now stops its channel lookups at the first scope,
  authorization or rate-limit answer; people now come before channels under the shared cap of 16. The session decided
  that a channel's name shows only when Slack says the channel is public, since Slack hides a private channel's name
  from a reader who is not in it. The session removed the builder's scratch folder while the builder still used it,
  which cost the builder one redo of its uncommitted fix; a lane's scratch goes only when the lane closes.
- LEGACY-SKILL-LIST-BEHIND, 2026-11-12: the session's own commit, main 08:54 (7d9cb927a), about 4 minutes: the legacy
  skill list regenerated (three onboarding-skill versions the retire step never reads), and the agents contract's
  sentence without the count that had gone stale. Its scoped gate selected the comm and agents shells and not the
  root Julia suite that reads the list; the hosted CI run reads it.
- B3h3, a thread Slack answers `thread_not_found` reads as empty (CHAT-DELETED-PARENT-THREAD-UNSERVED), 2026-11-12:
  builder launched 08:55, main 09:02 (28a5975a1), 7 minutes. About 10 product lines and 41 test lines; the pass counts
  each such skip, and every other error stays fatal. Built ahead of the read-only measurement the item asked for, on the
  session's judgment that the rule loses nothing a reader could have read; the measurement stays owed and says only
  whether the rule ever fires. No review: ten lines read by the session, with a red test. It clears the way for the
  daemon to deliver from the pass (B3i2).
- B3i2a, the daemon's live delivery, 2026-11-12: builder launched 09:03, main 10:00 (5e0622c61, 045457cbb), 57
  minutes. About 135 product lines (the plan sized all of B3i2 at 55) and 200 test lines. Where the minutes
  went: the builder stopped at the line limit after 6 minutes with a whole draft of about 190 lines (the owner holds,
  runs and logs four kinds of job, which the plan never counted), the session split it in three (this live path; the
  passes and the commit; the delivery's end before a step-down), the live path took 24 minutes, one review round 14,
  one fix commit 8. Review round 1 (no blockers): a filing job that panicked left the delivery waiting forever with no
  log line, now answered as a refusal and logged; the non-delivering test did not pin that no inbox is read; the
  records missed what waits for the passes. The plan's comm_wake characterization does not exist on main and is
  owed. No hub maps a delivering channel, so nothing on any computer runs this until a person configures one.
- B3i2b, the daemon's passes and its boundary commit, 2026-11-12: builder handed the landing at 10:02, main 10:51
  (0c456d990, 32816bdfb), 49 minutes. About 60 product lines and 290 test lines. Where the minutes went: the
  build 18 minutes, the gate 3, one review round 10, one fix commit 14. Review round 1 (no blockers; no probe lost mail
  or filed it twice, and a commit never outran its filings): three rules had no failing test (an absent recipient
  costs no read, a refused live post is filed once by the next pass, a pass job's panic still answers), the
  50,000-root test failed by its wait rather than an assertion, and the guide and requirements said too little about
  what waits for what. Left as notes in the contract: two commits of one channel can fail on their shared temporary
  name, and a pass does not ask the hub check until the delivery's end order exists (B3i2c).
- B3i2c, the delivery's end before the service stops, 2026-11-12: builder handed the landing at 10:52, main 11:43
  (ce9737b9e, e136cb610), 51 minutes. About 60 product lines and 140 test lines, with the plan's comm_wake
  characterization (a `#chat` line with a hostile body wakes a free Claude row with the fixed line alone), which the
  plan had called green on main but which did not exist. Where the minutes went: the build 18 minutes, the gate 3, one
  review round 11, one fix commit 15. Review round 1 (no blockers): aborting a pass detached its inner job, which kept
  reading Slack up to 15 s after the end; a dead owner made every stop wait its full 15 s; the contract named the wrong
  guarantee for a filing cut off by the daemon's exit (the next start's first pass finds it). A pass does not ask the
  hub check, on the session's acceptance of the builder's reasons: a step-down ends it within a minute, it writes
  nothing, and every filing asks first. B3i2's three landings took about 2 h 40 min for about 255 product lines against
  the plan's 55.
- B3j, the row replies, 2026-11-12: builder handed the landing at 11:46, main 12:41 (43d37777f, 7a0028139, fe0ace161,
  d607bcb83), 55 minutes. About 155 product lines (115 of code: the verb 105 with comments, the dispatch 32,
  the post's checks 16) against the plan's 100, and about 520 test lines against its 270, with the stage's done test (a
  channel post filed as marked mail with no window open, across a restart and a lost state folder, and the row's reply
  reaching its thread). Where the minutes went: the build 25 minutes, the gate 3, one review round 13, one fix commit
  11, the gate 4. Review round 1 (no blockers; no path sent a second post, and none let a row post as a person or as
  another row): one exit code covered both "nothing was posted" and "the post may exist", so a caller looping on it
  could resend (now 3 for the second); the handle compare, free text kept off every command line, and the done test's
  first step were unpinned (a trimmed or case-folded compare, a body passed as an argument and a failed pass that
  commits all passed); a redundant empty-name check, deleted. The plan's done test listed an old parent above the
  floor as not mail, which would itself be mail; the builder made it a bot's post. Each skill change needs its own
  legacy-list commit after it, so the fix round was two commits.
- T1, one test of the part rule, 2026-11-12: builder handed the landing at 12:50, main 13:05 (4c41b46ef, ee6292ce9),
  15 minutes. The later of two testsets proving that the installer embeds every part a tool sources was deleted (18
  lines), and INSTALL-PARTS-TESTED-TWICE closed. Review round 1 found one blocker: the plan had called the older
  testset a full cover, but an installer that appended every part at the end instead of at its source line passed it
  while the installed `sot-fe` failed (a part's function called before it was defined); the deleted testset caught
  that. The fix pins the installed text exactly (the source with each part line replaced by the part), red against that
  mutant and against a dropped part, and agents guarantee 13 now cites both testsets. A deletion's cover is a claim to
  test with mutants, not to read.
- The chat's configuration refusals name their file, 2026-11-12: builder handed the landing at 13:10, main 13:46
  (9adf05135, e28763b94), 36 minutes. About 30 product lines and 90 test lines. Two defects a session met at
  the hub's first chat start: a refused `chat.toml` and a refused `chat-secrets.toml` gave the same words, and a key
  the file must not hold gave none; and two programs wrote the secrets file in two forms. Now every refusal's line
  starts with its file's name and names a stray key only when another chat table accepts it (any other key, a
  token-shaped one included, stays unnamed, since nothing from a file is quoted), and the reference holds a parsed
  sample of each file. The second form's writer is a test tool in another repository, which owns its fix. Review
  round 1 (no blockers): the first list of nameable keys held four names no file accepts; it is now built from the
  parsers' own lists. Where the minutes went: the build 12, the review 8, one fix commit 4, and about 10 lost to two
  gates started at once on the one scratch clone, which voided both; the rerun passed alone.
- The reference-sample test on a Windows checkout, 2026-11-12, fixed forward in two landings after main's hosted run
  went red on Windows: the test that reads the reference's samples searched for an LF fence in a file Windows checks
  out with CRLF (1a9f96c17, main 14:07), and the first fix's own test then built a CRLF copy from a text already CRLF
  there (a8c3c13bb, main 14:27; the test now normalizes first and builds both forms from that). A test that reads a
  tracked non-TOML file must not assume its line endings; the local gate cannot show it, so the first fix went out
  checked on Linux alone, which is how the second was needed.
- The previews' poppler and ffmpeg, 2026-11-12, one landing of seven commits (7b910c75f, 3db811924, 120d22329,
  8ff0c2084, b933d75ff, ac3ef29fe, 609a772fd; main 21:41). A person saw no PDF page on a lab computer running rows that
  had no poppler (PDF-PREVIEW-NEEDS-POPPLER). The first four commits ran Julia's own builds of the tools from the
  plugins (built in about 13 minutes from 13:55, gate green 14:39) and held for the maintainer's word once the download
  was measured at about 246 MB a user, five to ten times my estimate. Their review found the class that matters most
  here: a JLL's command carries the whole environment and Julia's display of it, or of a process error holding it,
  prints that environment, so every failure a note or the kernel reports is now fixed words (`ToolFailure`,
  `error_words`), red by a marker value; the builder's own probe had printed one into its transcript. The gate went
  red once on the scratch clone's stale manifests, and its Julia step now resolves first. The maintainer's rule
  (about 20:10): fetch a copy only where the computer lacks the tool. The last three commits: the computer's own tool
  on the kernel's search path wins, and otherwise the first preview that needs it fetches Julia's copy in a child
  process into the user's depot, once per tool per user per computer, under one lock, with a note at once, a bound, a
  paced retry, and nothing at install; a new hosted job fetches and runs both copies on Linux, macOS and Windows. Build
  20:14 to 20:47, review round 1 11 minutes (0 blockers; a start-up race that started three children from five
  previews, two rules no test held), fixes 11, round 2 14 (0 blockers; a start that failed and a copy the preview
  refused were both retried at every preview), fixes 8, then the gate and the hosted run; 87 minutes from the second
  build's launch: two review rounds, each finding behavior worth fixing before the landing. The removal of the
  plugins' lazy load is right once no JLL loads in the kernel (4.5 ms, 2 MiB).
- Copy as one line, 2026-11-13, the first of the four defects a person saw that the fifth candidate carries (the
  maintainer's rule: nothing is held back for the next candidate). Builder launched 19:37, main 20:33 (010f71a71,
  f33dda4c3, 3d7efb008), 56 minutes. A long command Claude Code had word-wrapped itself pasted as two lines
  (PANE-COPY-KEEPS-WRAPS). The first build joined, in the default copy, every break where the next word would not have
  fit, read from Claude Code's own wrap settings; its full gate passed, and review round 1 found the blocker: that
  default glued real lines on common screens (Claude Code's input box and rules, tables, a list of paths, two URLs, the
  current folder's path), which no reading of the screen can tell from a wrap. The redesign leaves the default copy as
  it was (byte for byte on round 1's screens and 4,000 random ones, but for a terminal wrap a wide character forces,
  now flagged in the vendored terminal) and adds Copy as one line, Primary+Shift+l. Round 2 moved the key off
  Primary+Alt+c, which on Windows is the AltGr chord that types a character on several keyboard layouts, and replaced
  two cut-word guesses with one comparison against the selection's own indent; a program that wraps narrower than the
  pane is the stated limit. A default that changes what every copy gives needs its false cases probed before the
  build, not after.
- The wake holds the row's input before it waits, 2026-11-13, the second of the four (WAKE-EATS-UNSENT-PROMPT). A
  reproduction on a scratch Claude Code row first (an unsent line, then mail): the wake typed nothing and the line
  stayed, so the plain case was already closed. A diagnosis (19:52 to 20:14) found the race the report fits: the wake
  read a free prompt, held about 1.5 s, and took the row's pen only as it typed, so a person's first key in that gap had
  the wake line appended to it; its test was red at main. Builder 20:15, main 21:11 (71311e0ab, 8fe46a0a6), 56 minutes
  from the build. The wake now takes the pen before its hold; a window's key the row refuses because a wake
  took the pen is retaken and sent once, and a second refusal says "not sent" on the status line instead of vanishing.
  Review round 1 (no blocker) found an untested guard whose loss crashed the window's attach worker, and four sentences
  that overstated the fix; a key typed between the wake's text and its Enter still lands after the wake line, unlost,
  and the contract says so. Where the minutes went: the build 20, a rebase onto the copy landing with a conflict in the
  defect list, the review 13, a fix round 17.
- A parked attach client keeps reading, 2026-11-13, the third of the four (KEYS-DROPPED-WHILE-A-ROW-ATTACHES). No
  window log from the computers where a person saw it was reachable, so a diagnosis (20:35 to 21:00) built the case on
  a lab server: real capsules and the window's attach client switching every 200 ms, with and without load. Every client
  parked in the warm pool of a busy row was cut (6 of 6, 3 of 3, 6 of 6): once 4 MiB of output sat unread its worker
  stopped reading, the row cut it after its 5 s write bound, and the window reused it as attached, a stale screen and a
  lost key. Builder 21:11, main 21:55 (6c0fb7fd8, f89667976), 44 minutes. A parked client now keeps reading,
  drops past 4 MiB, and asks for the row's screen once when shown again. Review round 1 found one blocker: the first
  test pinned one of the four rules (five of six mutants passed); each now fails by assertion, and showing a parked
  client wakes its worker, which also needed a fresh read of whether it is shown (a quiet row's screen had waited out a
  250 ms tick). The pane's own warning was never reproduced, so the entry stays open on that and three reading notes.
- Only the lock holder refreshes relay units, 2026-11-13, the fourth of the four (RELAY-SOCKET-HANG). A diagnosis
  (21:00 to 21:18) refuted the entry's hypothesis on two lab servers: every form of a user-manager query over a
  non-interactive login returned in 0.01 s, with and without the bus variables and with no manager, and a manager that
  never answers is cut by systemd itself at 90 s. What it found real: the daemon's unit restarted forever a start that
  another daemon refused (every 2 s, or about 152 s when the other held the lock without answering, which fits the 36
  restarts reported), and each 152 s try ran the relay refresh before it took the lock: a reset of every relay unit, a
  reload of the user manager and a restart of every relay socket. Builder 21:19, main 22:07 (087bd1f61, 4ee9b944d), 48
  minutes. The refresh now runs only after the lock is held, and a start another daemon refuses exits 69,
  which the unit does not restart (the unit's unlimited restarts dated from the first commit, meant for outages; the
  one change is that an outside daemon ending leaves the unit down until the next launch). Review round 1, no blocker:
  four stale pages and comments, guard tests that reached a real user manager through `systemd-run` (now stubbed), and
  a sentence that called the hang explained. The loop closed under its own id (SOTD-UNIT-RESTART-LOOP); the hang of
  over two minutes stays open, unreproduced, with what would settle it.
- Input around an attach, 2026-11-13, the three reading notes left beside KEYS-DROPPED-WHILE-A-ROW-ATTACHES, taken
  into the fifth candidate rather than saved. Builder 22:00, main 23:11 (f0f4ac65f, d28f867f2, dd6c94b86), 71 minutes: three review rounds. All three were real: input with no run identity before a client's first attach is now
  refused and counted (no production caller reached it); the discard notice is one private count with its drawn record,
  cleared only by a person's act after a frame drew it, a switch carrying it to the next row; and a retired client
  stops before it counts, so only input never taken is said not sent, held keys dropped by pruning included. Round 1
  found a blocker (the pane zeroed the notice before it knew what a key did, so five discarded keys read as one), round
  2 two places that still zeroed it outside a dismissal and three unpinned lines, each now red by a named mutant.
- v0.7.1-rc.5, 2026-11-14, on the maintainer's word (the fifth candidate, carrying every known fix: the four defects a
  person saw on rc.4 and the three reading notes beside one of them; the copy-as-one-line key kept at Ctrl+Shift+L):
  the full local gate at 55f251e76 passed (2026-11-13, done 23:19); the cut at 07:18 from a fresh clone (release
  590b48239, the line's next stamp f2c3ad697 after it); the release run green on every leg, the draft ready about
  07:40. The hub's install by archive first stopped, changing nothing, because the daemon's restart would end a row's
  live REPL; on the maintainer's word it ran with the restart and passed (the rows unchanged, every window
  reattached). A second computer reached over ssh staged it for its next start at the desk. The cross-computer mail
  matrix, 6 lines, 0 failures, with the hub on rc.5 and the window computer still on rc.4. Named consumer: the
  maintainer at the window computers; named checks: the four on the candidate's page (a long command copied as one
  line, busy rows switched quickly while typing, a PDF page and a video frame previewed in a row on a Windows
  computer's own daemon, and an SVG file, a markdown figure with math and the chat drawer's look).
  Seen while starting that second computer's daemon for a remote person: an ssh sign-in on Windows cannot follow the
  install's junctions (WIN-SSH-JUNCTION-UNTRUSTED), and the hub's spawn still refuses a folder only the far computer
  has (SPAWN-REMOTE-FOLDER). A window computer's own session installed it by archive at the maintainer's request (pass,
  the window restarted by its supervisor, its row kept), and the mail matrix with both ends on rc.5 ran 6 lines, 0
  failures.
- An SVG preview sample, 2026-11-14, on the maintainer's word: `examples/preview/sample.svg` (gradients, a pattern,
  dashed strokes, transforms and text, so its preview exercises the drawing child) and the same picture as a second
  figure in `math_with_figure.md`; checked with the window's drawing library and its font fallback before the commit.
  Main at 10:00 (b97a040fb), about 25 minutes from the ask, two full local gates: the first failed one check of
  CI-PRE-REPL-INTERRUPT at a peak load of 13.8, and the rerun passed.
- The Chat drawer opens with `Primary+k`, 2026-11-14, on the maintainer's word, matching the other drawers' chords;
  `Primary+Shift+k` is free. The accepted cost, the same as its siblings': the chord no longer reaches the agent pane,
  the REPL or the Terminal drawer. Builder about 10:41, main 10:48 (da0da0d97), about 7 minutes. Six lines of product
  and records, one test run red on the old chord; the diff was read instead of a review round; one scoped gate.
- The drawing key over a picture that is no image file says so (SVG-DRAW-SILENT), 2026-11-14: builder about 10:28,
  main 10:55 (380766f50, 4a2c07622), about 27 minutes. About 12 product lines and 18 test lines. Review round 1 (no
  blockers) found the same wrong line over a PDF page and a video poster, so the SVG case became one rule for every
  picture that is no image file, a pure choice of line with tests that fail for a PNG or a missing node; the call
  site's wiring rests on reading. One fix commit, rebased over the chord change, and two scoped gates.
- Each row keeps its own drawer, 2026-11-14, on the maintainer's word: builder about 10:58, main 11:34 (bba002f03,
  a7f4009d4), about 36 minutes. About 35 product lines and 130 test lines, with a native fixture. A row's parked view
  holds its drawer (closed or the tenant shown, never Help); a first visit is closed; a switch closes Help and returns
  the focus Help took. Where the minutes went: the build 13; review round 1 (no blockers) 10, which found a switch under
  Help that left a row's Chat drawer focused and maximized, so keys meant for the agent went to the draft; one fix
  commit 4, with the first-visit rule changed to closed; two scoped gates.
- Smooth scrolling, landing 1 of 5 (the motion owner and the preview), 2026-11-14, on the maintainer's word for 0.7.1:
  builder about 11:05, main 11:44 (d8c6e1553, affc2e92a), about 39 minutes. About 150 product lines and 340 test lines,
  with a native fixture. A person's scroll in the preview eases over 150 ms to exactly where it lands today; every other
  move is at once; the drawn position is the one position, so hit testing and selection follow it. Where the minutes
  went: the build 15; review round 1 (no blockers) 12, which found three rules no test failed for and a lost ask after
  End; one fix commit 4 and the call sites' one `scroll_ask`; two scoped gates. The plan of record is the session's,
  in its output folder; landings 2 to 5 follow.
- Smooth scrolling, landing 2 (the setting), 2026-11-14: builder about 11:45, main 11:52 (82d8f1b97), about 7 minutes.
  About 29 product lines and 29 test lines. `[display] smooth_scroll_ms`, 0 to 1000, default 150, 0 moving at once,
  read only by `scroll_ask`; a harness instance runs at 0. The diff was read instead of a review round; one scoped gate.
- The Chat drawer names its channel, 2026-11-14, on the maintainer's word: builder about 10:56, main 12:16 (6ebf6ee8e,
  ef822b13a, bc0db0f73), about 80 minutes. About 110 product lines over the wire, chat, the daemon and the window, and
  about 230 test lines. The title shows `#name` from the daemon's name cache, filled once in the background when the
  hub's chat service starts (`Api::channel_names`: bounded by a count, a deadline and a stop at a refusal); the foot
  names a draft's destination only where the title does not. Where the minutes went: the build 27; review round 1 12,
  which found a blocker (a channel draft with a thread open left the foot silent, so Enter posted to the channel
  unannounced) and a lookup with no bounds; a fix commit 14; round 2 15 (no blockers; three wrong records, two unpinned
  rules); a last commit 6; two scoped gates.
- The scratch guard keeps the identity alive across its profile lookup (SCRATCH-GUARD-TOKEN-LIFETIME), 2026-11-14,
  fixing forward a hosted red on main: builder about 12:07, main 12:25 (f77f32167), about 18 minutes. About 8 lines of a
  test helper. Run whole on a lab Windows computer before the push (120 checks, none failing). Its first local gate
  failed in an unrelated rows test (START-TEST-ENV-RACE), and the rerun passed.
- Smooth scrolling, landing 3 (the agent pane and the Terminal drawer, in whole rows), 2026-11-14: builder about 11:52,
  main 12:43 (e62ed3e97, 3a7930a06, af9ffe340), about 51 minutes. About 150 product lines and 300 test lines. A page
  rolls a row at a time; a one-row step and typing move at once; a program that tracks the mouse or holds the alternate
  screen gets the wheel as before; an ask that reaches the live tail rests on it however many lines arrived (`RingRoll`,
  the session's decision; the plan's relative rule holds for an ask that stops short). Where the minutes went: the build
  8; review round 1 12 (no blockers: a typing test that tested nothing, frames after the last row, a page toward the tail
  landing short when output arrived, thin drawer tests); a fix commit 8; round 2 12 (no blockers: a second ask down
  dropped the tail landing); a last commit 3; three scoped gates.
- Smooth scrolling, landing 4 (the Chat drawer, by pixels), 2026-11-14, trial 1, Sonnet arm, builder smooth-l4: builder
  about 12:17, main 12:59 (37c2abc4a, 32b6d42b1), about 42 minutes. About 75 product lines and 250 test lines. Where the
  minutes went: the build 12; review round 1 20, which found a blocker (the charter claimed the chat witness pinned the
  frame request it did not) and a follower's first frame within microseconds of the key that dropped the scroll; a fix
  commit 6, rebased over landing 3; one scoped gate.
- The chat resolve-name test counts after the start's lookup has ended (CHAT-RESOLVE-NAME-TEST-RACE), 2026-11-14,
  fixing forward a hosted red on main: builder about 12:45, main 13:08 (075d7c548), about 23 minutes. 4 test lines. The
  diff was read instead of a review round; 400 runs of the test on a build computer, none failing; one scoped gate.
- Smooth scrolling, landing 5 (the REPL drawer, in whole rows), 2026-11-14, outside trial 1 (an Opus builder launched by
  name ran at its definition's effort, not the call's): builder 12:43, main 13:27 (34100ce43, 1be346371), about 44
  minutes. About 88 product lines and 220 test lines. The REPL reuses the terminals' whole-row owner, learns its top only
  when the view is drawn, and reads its scroll for a frame only through the spend. Where the minutes went: the build 12;
  the review 13 (no blockers; a should-fix: the frame's read, its request for the next frame and its cap were pinned by no
  test, and a read moved above the spend passed every test while the wheel did nothing); a fix commit 9 (the one call
  and a native fixture red against all three); one scoped gate. That completes the plan's five landings.
- Tests that resolve the state or config root hold the env lock and pin it (START-TEST-ENV-RACE), 2026-11-14: builder
  about 12:20, main 13:33 (12b2842e6), about 73 minutes. About 33 lines of test support and 50 lines across 18 test
  files. `EnvPinned` moves from the create tests to `paths.rs` and gains `fresh()`; the start test and 27 others that
  reached the environment with no lock hold it. Where the minutes went: the build about 63, most of it finding the class
  (a temporary probe in the one environment read, run over the whole suite on one test thread until it named nothing)
  and reproducing the race (1 in 400 runs before, 0 in 1,200 after); the diff was read instead of a review round; one
  scoped gate, then a rebase over a records commit.
- v0.7.1-rc.6, 2026-11-14, on the maintainer's word, expected to become the release (the sixth candidate, carrying what
  he asked for that day: the SVG example, the Chat drawer on Ctrl+K, the drawing line over a picture that is no image
  file, the drawer kept per row, the channel's name in the Chat title and every text pane's eased scroll, with the day's
  test fixes): the full local gate at 5d5f39aba passed in 6 minutes (done 17:31); the cut at 17:34 from a fresh clone
  (release 48ef0f250, the line's next stamp 076d80fc1 after it); the release run green on every leg, the draft ready
  about 17:56. The hub's install by archive passed at once, the daemon restarted on rc.6 with its 31 rows unchanged and
  every window reattached. Named consumer: the maintainer, at his window computer and a second one, each installed by
  its own session; named check: his use of the day's asks and of rc.5's four checks. Comm changed only in tests since
  rc.5, so the cut owed no mail matrix. Both window computers' sessions installed it by archive and passed (one from
  rc.5 at 18:02, its window respawned under its lease and its row kept; the other from rc.4 at 18:04). The mail matrix
  owed since rc.5 with the second one ran with both ends on rc.6: 6 lines, 0 failures. The maintainer's first use of it:
  the preview's and the Chat drawer's eased scroll work well; a page in the agent pane still looked instant
  (SMOOTH-PAGE-JUMPS, below).
- A page in the cell panes rolls about a row a frame (SMOOTH-PAGE-JUMPS, seen in use by a person on rc.6), 2026-11-14,
  trial 1, Opus arm, builder smooth-rows-pace: builder 19:06, main 19:49 (099981db9, a24c33551), about 43 minutes.
  About 54 product lines and 200 test lines. A page of the agent pane, the Terminal or the REPL showed rows 5, 3, 3, 2,
  1, 1 at 60 Hz (a third of it in the first frame, all of it in about 100 ms); now a 15-row page shows a row a frame and
  rests in about 300 ms, a longer one starts at no more than a row a frame for up to 600 ms, and the pixel panes keep
  the old cubic to the bit. Where the minutes went: the build 10; one scoped gate 4; the review 19, which found a
  blocker (the paced length had no ceiling, so a held Page Down in a 135-row pane came to rest 4.1 s after its last
  ask, against 132 ms on rc.6) and an untested carry and pixel spends off by up to 401 ulp; a fix commit 8, its diff
  read; a second scoped gate 3.
- The Chat title names a mapped private channel and asks again for a name its first answer lacked
  (CHAT-PRIVATE-CHANNEL-NAME, seen in use by a person on rc.6; CHAT-RESOLVE-BEFORE-NAME, a note from reading), 2026-11-14,
  trial 1, Sonnet arm, builder chat-private-name: builder 20:53, main 21:13 (889251737, efc02514a), about 20 minutes.
  About 48 product lines and 160 test lines. The daemon's start lookup refused the mapped channel's name because Slack
  says it is private (the hub's log: `code="malformed"`), a rule written for mentions; a mapped channel is now named
  public or private, a mention of any other keeps the rule, and the window resolves a nameless mapped answer again at
  1, 3, 10 and 30 s, since a resolve right after the daemon's start can come before its lookup ends. Where the minutes
  went: the first commit 6, its diff read; the race confirmed by reading and fixed in a second commit 9, its diff read;
  one scoped gate 3. The candidate's cut waited on it, at the maintainer's word.
- v0.7.1-rc.7, 2026-11-14, on the maintainer's word (the seventh candidate, carrying the two defects his first use of
  rc.6 found: SMOOTH-PAGE-JUMPS and CHAT-PRIVATE-CHANNEL-NAME with CHAT-RESOLVE-BEFORE-NAME): the full local gate at
  ed6e6c4e1 passed (done 21:21); the cut at about 21:23 from a fresh clone (release 6a4cc512e, the line's next stamp
  9f11e5156 after it); the release run green on every leg, the draft ready about 21:44. The hub's install by archive
  passed at 21:46, its 31 rows unchanged, and its chat start found the mapped private channel's name. One window
  computer's session installed it by archive and passed (from rc.6, 21:51); the other window computer was not on the
  hub at the restart (its window last connected at 20:49), so its install waits for it. Named consumer: the
  maintainer; named check: a page in the agent pane, the Terminal and the REPL, the Chat title's name, and the rest of
  his rc.6 list. Comm unchanged since rc.6.
- The Linux CI job of the shards sotd-a to inst runs as two (CI-LINUX-SOTD-SHARD-BOUND), 2026-11-14, fixing forward a
  hosted red on main that was a step bound, not a test: the job took 270 s and 274 s of its 300 s bound on two runs and
  309 s on a third; split, its halves took 156 s and 128 s on the next run. One line of the shard table, written by the
  session; the full local gate passed (6c668c93d, about 12 minutes from the red's reading to main).
- The maintainer's use of rc.7: a page in the agent pane still jumped. Cause, read from the row's screen snapshot (its
  mode byte): Claude Code 2.1 draws in its fullscreen renderer, on the alternate screen with mouse tracking, so a Claude
  row's Page Up and wheel go to Claude Code and it redraws its own view at once; the window's eased scroll applies to
  its own ring alone (a shell, the Terminal, the REPL). Claude Code's classic renderer (`/tui default`, or the variable
  `CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN=1` per process) would leave its conversation in the window's ring; the choice is
  the maintainer's.
- A thin gray rule between the Chat drawer's messages, 2026-11-14, on the maintainer's ask (Slack has a thin horizontal line
  in gray between each message), trial 1, Opus arm, builder chat-message-rules: builder about 22:08, main 22:19
  (f33614cc3), about 11 minutes. 11 product lines and 79 test lines: a one-pixel rule in the top pixel of every record
  but the first and one a day divider opens, grouped messages included, adding no height. Where the minutes went: the
  build 7, its diff read and its rendered frame looked at; one scoped gate 3.
- The maintainer's use of the classic renderer, 2026-11-15: he switched a row to it and said it was working well
  in that session, so Claude is not to run fullscreen. His switch saved the setting for every session of the computer's
  accounts, and the Claude sessions already running took it up while running but stayed on the alternate screen with
  mouse tracking on and nothing redrawn, which he saw as dead screens. Claude Code's own `/restart` relaunched one such
  session in place, resuming its conversation by id, and its screen came back on the main screen with mouse tracking off;
  restarting the others from a session was refused by the permission check as destructive, and waits on him.
- A row's new run starts with the terminal's input modes reset (RESTART-KEEPS-MOUSE-MODE, a note from reading made red by
  its test), 2026-11-15, trial 1, Sonnet arm, builder capsule-modes: builder about 08:25, main about 08:40 (e03a5ebe8),
  about 15 minutes. 10 product lines and 47 test lines. A run restored from a screen saved by a program that tracked the
  mouse kept its mouse mode, so after a fullscreen Claude Code the window would have sent the wheel into a classic one as
  mouse reports; now mouse reporting and its encoding, bracketed paste and the application keys are off at a new run, and
  the restart line no longer lands on the normal grid's first row after a screen saved on the alternate one. Where the
  minutes went: the build 8; its 10 lines read, no review round; one scoped gate 2.
- Claude rows start in Claude Code's classic renderer (CLAUDE-FULLSCREEN-SCROLL, seen in use by a person on rc.7),
  2026-11-15, on the maintainer's word above, trial 1, Opus arm, builder claude-classic: builder about 08:25, main 08:43
  (13e579f2e, 526ae7c59), about 18 minutes. 9 product lines and 17 test lines: a Claude row's environment carries
  `CLAUDE_CODE_DISABLE_ALTERNATE_SCREEN=1`, so every computer's rows draw on the main screen whatever the person's own
  setting, and Codex and terminal-only rows are unchanged. Where the minutes went: the build 11; a fix round 3 (a test
  that proved the launch paths by reading source text, deleted); the rebase and one scoped gate 3.
- The preview's own messages in a box over the preview pane, and plainer words for a refused drawing
  (DRAWING-REFUSAL-WORDS, seen in use by a person on rc.7), 2026-11-15, on the maintainer's asks (the message about
  drawing not being supported was not good and should explain what drawing does; messages like that should appear in the
  preview pane itself, as they do for help), trial 1, Sonnet arm, builder preview-notice: builder about
  08:25, main 08:56 (e5966706b, 015d4d0dc), about 31 minutes. About 216 product lines and 259 test lines. A preview
  message shows in the help peek's box at the pane's foot, held 5 s and fading, as well as on the status line; a refused
  drawing says what drawing does and the two ways to draw. Where the minutes went: the build 7, its rendered frame looked
  at; one scoped gate 2 and the review 16 at once, which found no blocker and eight things to fix (selection replies
  boxed on every release, the spill drawn over the box, a box outliving its file, the box over the editor, the remedy
  cut in a narrow pane, an untested idle wake that could leave the window at 60 Hz, a second list of video suffixes, and
  the docs' list of what is boxed); a fix round 8, its diff read; the rebase and one scoped gate 3.
- The nav pane's status stays pinned above a long tree (NAV-STATUS-SCROLLS-OFF, seen in use by a person on rc.7),
  2026-11-15, on the maintainer's report (when the nav pane is long, the messages at the top are not seen: they are too far
  up), trial 1, Opus arm, builder nav-status-pin: builder about 08:25, main 09:06 (454508ca5, ef8489590), about 41
  minutes. About 100 product lines and 210 test lines. The status was the head of the scrolled nav body, so a cursor deep
  in a long tree scrolled it off; it is now pinned at the list's top with the tree scrolling beneath, the cursor's
  comfort zone counted in the tree's own rows, and the workspace picker's cursor, which an old count left undrawn in
  short lists, drawn. Where the minutes went: the build 13; the review 17, which found no blocker, a cursor that could
  stay off a one- or two-row tree view, and tests that painted one frame from the top; a fix round 9, its new table
  test red against the old lines; the rebase and one scoped gate 3.
- v0.7.1-rc.8, 2026-11-15, on the maintainer's word to try that on the next candidate, which would likely be the final one (rc.7
  existed, so rc.8), carrying the four landings above: the full local gate at 7e03de18d passed (09:12); the cut at
  about 09:15 (release afc5207b3, the line's next stamp 69a647d7a); the draft ready about 09:36. The hub's install by
  archive was refused before it changed anything, because restarting the daemon would end the rows' open REPLs, and
  the hub stays on rc.7 until he says. One window computer's session installed it by archive (09:40). Named consumer:
  the maintainer; named check: the preview's box, the pinned nav status and Claude rows in the classic renderer. His use
  found ROW-PACE-SLOW on the desktop: he asked why scrolling was slow there, and said it was just in the agent pane.
- The Windows tree fixtures' descendant writes nothing to the stdout the test reads (CONTAIN-PING-PID-INTERLEAVE), 2026-11-15,
  fixing forward a hosted red with no use behind it, test only and outside trial 1: main 09:37 (6b07be38d), one scoped
  gate; the hosted Windows run passed after it.
- A parked client's screens are counted from its show, and the sinks are waited for (PARKED-RESYNC-COUNTED), 2026-11-15,
  fixing forward a hosted red with no use behind it, test only and outside trial 1: an Opus diagnosis of about 68 minutes
  (the parent of the capsule landing red 28 runs in 50 on four CPUs, main 34, so not that landing) whose diff was applied
  as it stood; main 11:08 (5130bb840) after one scoped gate of 115 s; the hosted runs green. A second red it found in the
  same test stays open as PARKED-CLIENT-CUT-COUNT.
- The cell panes page as they did before the row pace (ROW-PACE-SLOW), 2026-11-15, the two commits of rc.7's pace
  reverted whole, the scroll code byte-identical to rc.6's: main 15:10 (920021d64), one scoped gate; about 15 minutes
  from the maintainer's word that his laptop's rc.6 window was working great. A session's explanations before it (a
  version, then the pane's height) were given without evidence; the maintainer said so.
- v0.7.1-rc.9, 2026-11-15, on the maintainer's word to go and get the desktop on it, carrying the revert: the full
  local gate at 920021d64 passed (15:36); the cut at 15:37 (release 831e85b42, next stamp 67b27086d); the draft ready
  about 16:02; the desktop window computer's session installed it (16:05). Named consumer: the maintainer; named check:
  Page Up and Page Down in the agent pane on the desktop. His use: the same problem in the agent pane.
- A roll frame shapes only the text that is new, and spaces are not text (AGENT-PANE-ROLL-RESHAPES), 2026-11-15, after a
  Fable diagnosis on the maintainer's word to ask a Fable agent for help, trial 1, Sonnet arm, builder text-reuse:
  diagnosis 16:00 to 16:43, main 17:22 (46d999a06, a95ec4e39), about 82 minutes in all. About 85 product lines added, the
  program 49 lines shorter, about 130 test lines. The text layer reused a shaped buffer only for the run in the same slot
  of the frame's list, so a ring that moved a row shaped nearly every run in the window again: about 125 ms a frame at
  203 by 73 on a Linux host against 4.5 ms for a preview frame, so a page got two frames on the desktop's large pane;
  runs now take the buffer shaped for the same text wherever it sat, and blank cells make no run. A Codex read on his
  word to have Codex try to figure it out, told none of this, found the same cause at the same line in 18 minutes. Where
  the minutes went: the diagnosis 43, measured; the build 13; one scoped gate and the review 21 at once, which found no
  blocker and could not break either rule (every glyph of 45 frames of 18 adversarial screens the same before and after)
  and one untested path, a metrics change; a fix round 25, its test red with that path emptied; one scoped gate 2. Two
  pixel-scroll builds started before the diagnosis were stopped without an edit.
- v0.7.1-rc.10, 2026-11-15, on the maintainer's word to make a new candidate for him to try on the desktop, carrying the
  text reuse: the full local gate at a95ec4e39 passed (17:31) and the hosted runs were green; the cut at 18:55 (release
  149fc7dc4, next stamp 0dae303dd); both window computers' sessions installed it by archive (19:21 and 19:26), the
  laptop from rc.6. Named consumer: the maintainer; named check: Page Up in the agent pane on the desktop. His use: he reported that the agent pane's scroll
  is even better.
- The Chat drawer's mark keys ease the view, and Left over an empty draft leaves a thread, 2026-11-15, on the
  maintainer's asks on rc.10 (Up and Down should have the smooth scroll as well, and Left on an
  empty prompt should move back out to main, as in the nav pane), trial 1, Opus arm, builder chat-arrow-keys: builder about
  19:20, main 19:37 (8ba91c625), about 17 minutes. 65 product lines and about 100 test lines: an arrow that marks a
  message out of view eases the view there over the scroll setting, and a new action, Left in the Chat scope, closes an
  open thread as Escape does while the draft is empty. Where the minutes went: the build 11, its diff read, no review
  round; one scoped gate 2.
- The rows on Claude Code's alternate screen, 2026-11-15: of the 27 the maintainer's switch to the classic renderer
  left blank, 24 came back on the main screen with their conversations by Claude Code's own `/restart`, typed by a
  session on his word in manual mode (his answer c); the other three refused it while background work of their own ran, and
  came back after their sessions stopped that work at his word (to go, and for the first of them to get it unstuck). Their sessions had taken
  no turn on the mail that asked them (WAKE-MISSED-FULLSCREEN-ROWS).

The records below run from rc.10 to rc.11 and the landing after it. Times are the clock of the day each landing was
made (2026-11-15 to 2026-11-17); "gate" is the scoped local gate's verdict line, `gate: ALLDONE SCOPED`, unless a
record says whole. Minutes are given where the maintaining session's handoff or the commit times show them and "not
recorded" where they do not. A builder is a trial 1 builder with its count and arm unless the record says it is outside
the trial: Sonnet arm is the `implementer-high` role as defined, Opus arm the same role on model `opus` at effort medium.

- The first-time setup page for the project chat's Slack app, 2026-11-15, on the maintainer's word that the manual should
  hold it as well, after he read a draft of it in the preview and said a public
  package's instructions must be for anyone setting it up for the first time: `guide/chat-setup.md` with the two links
  to it, and CHAT-SETUP-UNDOCUMENTED closed. Gate 20:31, main (6bf17fccc); the hosted runs green. Writing and the build
  not recorded. The page asked a person to make and edit two files on the hub, and the maintainer's word on that
  (users cannot be required to make and edit files) became the in-window setup below.
- The in-window setup, 2026-11-15 to 2026-11-16: a plan of 12 landings and an optional 13th (about 1,250 product lines and
  1,600 test lines estimated) from a planner agent, then the maintainer's answers to its four questions (a lone computer
  is its own hub; the file scopes now, for figures; no switching of workspaces; no mail switch), each one written into the
  plan. The landings follow, in the order they reached main. The long part was not the building: the setup screens
  were drawn as text and read blind by agents posing as a first-time user six times before the maintainer's word on them
  (the first two readers stopped at the tokens, and the last ones judged the five clicks for the second token the likeliest
  stumble, so the screens came to spell them click by click), and the question of whose Slack app a person uses was settled on his answer that each person makes their own.
  The maintaining session also sat idle for about eight and a half hours overnight (22:55 to 07:30) behind a stamped
  question though three landings did not depend on it; it says so in its handoff as its error.
- L1, a private durable write, 2026-11-15, trial 1 #12, Opus arm, builder private-write: the build about 8 minutes, 49
  product lines added and 21 removed, 87 test lines; one scoped gate, passed 21:15; main (3c8b05deb). The Windows half
  could not run on either Windows computer reached (neither has a Rust toolchain), so its proof was the hosted run after
  the landing: the new test passed on Windows, macOS and Ubuntu. It opened CHAT-SETUP-NEEDS-FILES and
  CHAT-GUIDE-ONE-COMPUTER-HUB.
- L2, a mapping admitted against the disk, 2026-11-15, trial 1 #13, Sonnet arm, builder mapping-on-disk: the build about
  25 minutes (about 54 product lines added, about 150 test lines, 11 files; 14 unit and 27 integration failures outside
  the chat matched the same run at the base outside a container); gate 21:58, main (89acf7fae), the hosted runs green.
  CHAT-MAPPING-NEEDS-ROW-AT-START opened and closed in it. The capsule reaper below was rebased onto it.
- The capsule left by a test, 2026-11-15, outside trial 1, on a coordinating session's mail that a test capsule had run
  since 2026-11-07: the session ended it (TERM; the supervisor and its two stand-in children went), a diagnoser found in
  about 59 minutes that the only cleanup was the test environment's `Drop`, which a killed test skips, and its diff was
  applied whole as a Linux reaper per environment (a double-forked process that outlives a killed test binary, stops
  its units, ends the daemons naming its socket, sweeps its capsules and removes its folders; +244 and -52 test
  lines). A kill-safety review found no blocker (nothing reached outside its own environment) and three should-fix
  items; one fix round (a rebase onto L2, the three items and one more) and a second gate, 22:59, main (e0e58933a,
  1fcadf269), the hosted runs green. TEST-CAPSULE-OUTLIVES-TEST closed, TEST-REAPER-LIMITS opened.
- L3, the connect's two checks, 2026-11-16, trial 1 #14, Opus arm, builder connect-checks: the build about 6 minutes,
  108 product lines added and 37 removed, 157 test lines (over 1.5 times the plan's, for extra refusal cases); gate 07:43,
  main (7f364e24f); no token in a product log. Its hosted Windows run was red in a platform test (the two-writers test),
  not in this change; see the replace below.
- L5, the configuration's writes, 2026-11-16, trial 1 #16, Opus arm, builder config-writes: product about 1.5 times the
  plan, five tests; rebased by the session over L3 (the chat contract's Owns line); gate 07:48, main (eef813449).
- L4, the channel picker's Slack calls, 2026-11-16, trial 1 #15, Sonnet arm, builder picker-calls: about 140 net product
  lines in `api.rs`, three tests; rebased onto L3 and again onto L5 before its gate, 07:52, main (6f07cbc2f); the hosted runs of
  L4 and L5 green, so the Windows red of L3 did not recur.
- L6, the setup family on the wire, 2026-11-16, trial 1 #17, Sonnet arm, builder setup-family: 369 lines added and 13
  removed over 9 files (three ops, one resolve state, six codes, the Slack app manifest and its URL with the file
  scopes); rebased over L4; gate 07:57, main (e155c8f06).
- L13, a computer with no `hosts.toml` is its own hub, 2026-11-16, trial 1 #18, Opus arm, builder own-hub: 9 product
  lines added and 5 removed, its test red on behavior before; rebased by the session over L6 (the contract's guarantee
  21 paragraphs); gate 08:00, main (5d60ed4d9). CHAT-GUIDE-ONE-COMPUTER-HUB closed.
- The Windows replace publishes with POSIX semantics first (WINDOWS-REPLACE-DELETE-PENDING), 2026-11-16, fixing forward
  a hosted red with no use behind it (a reader of a name met access denied during a replace), trial 1 #19, Sonnet arm,
  builder posix-replace: the cause was read from the code (the publish renamed with the classic replace first, which
  leaves the old file delete-pending under the name) and proved by dispatching the hosted workflow on the branch, which
  was the only Windows proof a lab computer could not give. The first dispatch passed the two-writers test and showed one
  new red (a test expected access denied where the new path gives a sharing violation), fixed in one commit; the second
  was green on every job; gate 08:40, main (14587c472, fa88bba74). It did not close the reader side; see the two
  Windows records below.
- L10, the window's network side of the setup, 2026-11-16, trial 1 #21, Sonnet arm, builder fe-net-setup: about 75 product
  and 125 test lines, tokens redacted in every debug form; gate 09:38, main (f69766dc6).
- L7, the chat's load path and its reload, 2026-11-16, trial 1 #20, Opus arm, builder chat-reload: the build about 82
  minutes (158 net product lines, 209 test lines), then a review that found no blocker and four unpinned rules, a false
  line in lifecycle's contract and a load running inline on the runtime; a fix round rebased onto L10, nine mutants each
  killed; gate 10:07, main (6f9f6c063, 01f81792e). The review time is not recorded.
- L9, the window's pairing and channel list, 2026-11-16, trial 1 #23, Sonnet arm, builder pair-ops: gate 10:31, main
  (2d351c573). Its hosted Windows run was red: the setup's end-to-end test loaded `chat.toml` through
  `std::fs::canonicalize`, which gives Windows' verbatim spelling, against the daemon's de-verbatimed one, a test defect
  (CHAT-TEST-VERBATIM-FOLDER). L8 had the same line and fixed it, so L8 was the fix forward.
- L8, `chat.connect`, 2026-11-16, trial 1 #22, Opus arm, builder connect-op: built on L9 at about 190 product and 320
  test lines against the plan's 110 and 150; the test fix (b4c63a0b2) pushed alone and dispatched on the hosted Windows
  lane while a review ran; the review found no blocker and six should-fix items (a log the capture missed, Slack's
  transient errors read as refused tokens, closed not rechecked under the lock, two untested rules, three false records, a
  reply's meaning) and about 100 duplicate test lines to delete; the fix round killed four mutants; gates 10:51 and 11:17,
  main (9090a6fc7, b4c63a0b2, 6c682997e); the hosted runs green on Windows too. One branch run stayed queued about 30 minutes
  and was left alone. The review time is not recorded.
- L12, the channel picker and `chat.setup`, 2026-11-16, trial 1 #25, Sonnet arm, builder chat-picker: built at about 405
  product lines against the plan's 120 (3.4 times, 19 files); a review with a deletion focus found no blocker, seven
  should-fix items and about 90 deletable lines (one shared prompt-key machine for L11 to reuse), and its fix round
  brought it to about 391 product lines. The push was blocked by the private-name sweep on a test's example login (taken
  from the screens' example): the two unpublished commits were rewritten by a non-interactive rebase that changed three
  lines, and pushed under a new branch name. Gate 15:13, main (4f59ddcb1, ba09656a5); the hosted runs green.
- L11, the Connect step, 2026-11-16, trial 1 #24, Opus arm, builder connect-step: built first at about 485 product lines
  against the plan's 120; a review found one blocker (on a mapped row the screen drew over the records) and six
  should-fix items (screens clipped at ordinary sizes, a name read lazily, an escape during connecting, and a reply
  after it), and the builder rebuilt it onto L12's modal slot at about 733 product and 585 test lines; a second review
  found no blocker and no token leak (a 4,000-seed fuzz over the screens' states); gate 15:43, main (f168cdb1a). A follow-up
  (a table test over three mutants, a clipped modal says so and scrolls, no typed key in a log line while a secret-taking
  screen holds the keys) gate 16:12, main (a35ff085f). The builder ran `pkill -f` once against its own wait loop, against
  the rule, and reported it. CHAT-SETUP-NEEDS-FILES closed. With L11 and L12 the setup's landings were all on main.
- L1 of the figures plan, a file shared once through Slack's three upload steps, 2026-11-16, trial 1 #26, Opus arm, builder
  file-upload: about 157 product lines, 89 for the fake Slack, 356 test lines; committed the plan as
  `docs/history/chat-figures-plan.md` and opened CHAT-FIGURES; gate 14:41, main (a40ca229d).
- L3 of the figures plan, wire's file pair, 2026-11-16, trial 1 #27, Sonnet arm, builder file-pair: about 108 product and
  126 test lines; rebased onto L1 so chat's file bound is wire's; gate 14:52, main (3b026a1e8).
- L2 of the figures plan, a file share read back as its poster's, 2026-11-16, trial 1 #28, Opus arm, builder
  file-readback: about 40 product and 125 test lines; gate 15:02, main (905bdcaf2).
- L5 of the figures plan, a picture of the channel fetched once, bounded, from Slack's hosts only, 2026-11-16, trial 1
  #29, Sonnet arm, builder file-fetch: first built at about 317 product lines (180 of them the fake Slack's) against the
  plan's 110; a review of the code that sends a bearer token found no blocker and held against 21 forms of an off-Slack
  address, seven redirects and an endless body, with five should-fix items (any `image/*` accepted, three unpinned
  rules, no recheck before the request, a memory limit stated past what holds, no thumbnail told from a large file);
  its fix round cut the fake to 105 lines and killed seven mutants; gate 15:28, main (d6f461d98, 5e2351570). The hosted
  Windows run of this landing was red (a writer of one name met a sharing violation past its 250 ms retry), the second
  sighting of the two-writers red; see the Windows records below.
- L4 of the figures plan, a row posts a file of its folder (`sot-fe chat post --file`), 2026-11-16, trial 1 #30, Opus
  arm, builder row-file-post: built at about 163 product and 297 test lines; the review found no blocker but one serious
  item, that refusing a file inside the configuration folder was checked by name and then opened by name, so a hard link
  posted the secrets file, a swapped link did in 120 of 600 tries and `/proc/self/environ` posted the daemon's
  environment; with the size read before the transfer permit (1.2 GiB at 40 posts). The fix opens first and judges the
  opened file's device and inode, reads the size from it, refuses an empty file and takes the permit before the read;
  gate 16:29, main (0c1f09728, bdd4dbeee), which is the plan's first goal: a row posts a figure. The hosted runs green.
- L6 of the figures plan, a picture's bytes cross the wire as `chat.file`'s blob, 2026-11-16, trial 1 #32, Opus arm,
  builder file-bytes: about 93 product and 137 test lines; gate 16:44, main (fdd00817b); the hosted runs green.
- A person's post under their own Slack user token, 2026-11-16, on the maintainer's word (a post
  from the drawer as himself was meant to be answered by the bot, after a post of his through the drawer reached Slack as the app's and a
  responder in the channel skipped it): a plan of four landings (wire, the chat crate, the daemon, the window) from a
  planner agent. The chat crate's part was built first (trial 1 #31, Sonnet arm, builder post-as-person: about 125
  product and 267 test lines against the plan's 60 and 140; a review with no blocker and five should-fix items, among
  them an unpinned production wiring and a contract that cited an untracked plan), then the wire, daemon and window
  parts, which had to land together because the daemon's part refuses the window's old two-token connect: squashed into
  one commit of 40 files (about 231 product, 795 test and 118 documentation lines). Its review found two blockers: the
  resolve answer's new reason would have broken `sot-fe chat post` for a row on any hub without a user token, and a window
  on a daemon without the set would post as the app under a hint that said "as your own message". Both were fixed (the
  reason dropped, the hint gated on a hello field), and a verify review found no blocker; gate 17:30, main (e63d72382). A
  follow-up read by the session without a review (a rule pinned, the hint kept per host and dropped on link loss, the hello
  carried into the drawer's connection hook): gate 17:55, main (2dfc628a9). CHAT-PERSON-POST-NOT-ANSWERED stays open: the
  premise that Slack's message for such a post carries no `bot_id` is unmeasured until a person's first post;
  CHAT-NAME-UNSHOWN-FOR-PERSON was filed with it. The account's login expired once in the middle of this work; two agents
  stopped mid-turn and were resumed by message after the maintainer logged in.
- The Windows writers take turns, 2026-11-16, after the hosted red on L5's landing, on the rule that a failed task goes to
  a Fable diagnosis: the diagnosis (a report, its minutes not recorded) put the cause at the other writer's temporary
  file holding the final name open without delete sharing until it is dropped, and proposed that writers of one name in
  one process take turns. Trial 1 #33, Sonnet arm, builder writers-take-turns, pushed two proof branches only, one
  without the turn and one with it, each running the platform binary 300 times on a hosted Windows runner: without the
  turn, the seam that stops one writer mid-publish was red in 300 of 300 runs and a natural reader failed once (access
  denied, run 40); with it, no run failed. The natural writer red was not reproduced by either (the cause stays inferred), and the turn is proven on the
  stopped-writer seam. Landed with its records and a Unix note (WRITE-DURABLE-TWO-WRITERS-UNIX): gate 18:04, main
  (3b5a7cf19, bef6a814b, 0e7ed06bd); the hosted runs green. BENEATH-TWO-WRITERS-WINDOWS-RECURS stays open for the reader.
- L7 of the figures plan, the window's pictures owner, 2026-11-16, trial 1 #34, Opus arm, builder chat-pictures: built at
  about 166 product and 225 test lines (thumbnails asked two per host, 64 held at 360 px, a header read before the
  decode, in the window's own process). A review with hostile pictures found one blocker: the header pass ran under the
  decoder's default limits, so a 255 KB PNG with a profile chunk cost 260 MB on the UI thread. The fix round decodes once
  under limits behind `catch_unwind`, gives the finals their own set, asks again on a changed summary and moves the four
  picture types to wire (CHAT-LINKS-THRICE was filed beside it); its verify review found no blocker (the same input 33
  MB; a 1.5 million input fuzz, no panic). Three rebases (onto e63d72382, 2dfc628a9 and 0e7ed06bd), each followed by a
  gate, and a follow-up that stated the cost of a lossless WebP, made a header read under default limits a lint error
  and let a refused thumbnail wait only for a thumbnail: main 18:07 (4e5538df2, d795b8210), which was a landing
  on a failed gate (below), and the follow-up after a rerun of its gate (fc7ed5346).
- The landing on a failed gate, 2026-11-16 18:07: d795b8210 went to main although the gate had failed. The session read the
  tail of the gate log, whose last line was the test-run piece's `ALLDONE SCOPED`, and not the line the verdict is
  (`gate: rust-build rc=101 ... ALLDONE FAILED`); the gate before it on the same branch had failed the same way. Main
  did not build its frontend tests (a call to `ChatDrawer::on_connection` kept three arguments after the follow-up of
  2dfc628a9 gave it a fourth). Fixed forward in a fresh worktree within 9 minutes (9881723ad, 18:16, a four-line
  change), landed on a clean verdict, and the hosted run of the bad commit was cancelled as superseded by the fix's, which
  was green. The session now lands only on the `gate:` line, never on the last line.
- A registry test red under load, 2026-11-16, in the follow-up's first gate (a shard of the daemon's tests, two registry
  lock tests failing together, the second a cascade of the first's seam left set by a panic; the same run printed a
  thread-creation error from the terminal child's signal): not this change's code; its logs were kept; the rerun passed
  and landed (fc7ed5346). Recorded as REGISTRY-LOCK-TESTS-UNDER-LOAD, the cause unknown, in a records commit (b51f05633,
  18:30).
- L8 of the figures plan, the band of tiles, 2026-11-16, trial 1 #35, Sonnet arm, builder chat-tiles: a review found no
  blocker; one should-fix item, that a pass's scissor rounded floor and ceiling and drew one row too many at scales 0.8,
  0.9 and 1.1 (all four edges now round one way, in one helper shared with the preview and the REPL), and the pass's
  rules were pinned by a fixture that reads pixels, which killed three surviving mutants; the decoded buffer is dropped once
  the texture holds it. Gate and landing after a rebase onto the registry note: main (2cbb4d18e, 36bcf5060, 18:31); the
  hosted runs green.
- The rc.11 gates and cut, 2026-11-16 to 2026-11-17. Three whole gates (unscoped), each on the head then current: at
  18:59 on 36bcf5060, at 22:10 on dbc0b1d3a and at 23:15 on d6c40ecc1, the third after the last landing the candidate
  carries; the hosted runs of d6c40ecc1 were green; the comm folder had changed since rc.10 only in a skill's help line and
  its hash, so no mail matrix was owed. A decision card with two questions went to the maintainer (cut and install; and the
  stopped piece below) with the cut marked irreversible, and his word was to take (a), 1a and 2a: make it, install on all three, and
  build the stopped piece tested only by making its helper fail on purpose. The cut was at 07:51 on 2026-11-17 (release
  3d9310d14, next stamp 8636a658f); the draft was green with five assets; two window computers' sessions installed it by
  archive (08:15 and 08:18, each verified), and the maintaining session installed it on the hub from the archive at about
  08:17 with the daemon restart he had approved (the rows' open REPLs ended; a repair run after it passed; 28 rows, 27
  ready). A third window computer's window had been off for a day and its handle was not linked, so the mail to it was
  refused and it stays on rc.10. Named consumer: the maintainer; named check: the chat set up from the window and his own
  first post. Minutes between the answer and the cut are not recorded.
- The Windows reader's retry, 2026-11-16, trial 1 #37, Sonnet arm, builder reader-probe, after a second Fable
  diagnosis of the reader side (it found that the first fix's premise had never been tested and that the contract
  stated a guarantee a measurement disproved): a probe branch (the landing's counters without its fix) was dispatched
  on a hosted Windows runner: the natural test, 300 runs, never failed; a stress test had 9 reads refused in 21.8 million, each at an open, code 5,
  NT status "file deleted", with a rename in flight, and one retry answered in 40 microseconds to 2.5 milliseconds.
  The landing makes a read ask the open again only for that code and those two statuses, within the retry deadline; its
  proof run: 300 of 300 natural runs clean, 3 refused in 11.7 million reads under stress and 10 asked again, none refused
  through. The same run showed a third state, a name not found at an open for about 123 ms while three readers raced a
  rename, which no fix covers (READERS-OF-REPLACED-NAMES-WINDOWS). The landing did not wait for the maintainer's
  answer to the cut question (no lane idles behind a stamped question): main (cd234e931, dbc0b1d3a, about 22:00), the
  hosted runs green, and a whole gate again at 22:10 before any cut.
- L10 of the figures plan, a person posts the previewed file, 2026-11-16, trial 1 #38, Opus arm, builder chat-post-previewed:
  built at about 180 net product lines (over 1.5 times the plan's) and 190 test lines, its new tests not run red first; the
  review found no blocker (no token leaked, redirects held, the configuration folder, the secrets file, a hard link and
  `/proc` refused for a person as for a row, a non-window refused, no double post on reconnect) and four should-fix items:
  the post key fired behind an open picker, a held `Ctrl+U` reposted, a share with no draft was silent, and four mutants
  survived. The fix round settled both post kinds by one table, killed six mutants and says "shared <name> to
  <channel>"; gate, then main 23:00 (6999914e1, d786127dc, d6c40ecc1), the hosted runs green. The plan's third goal.
  CHAT-PERSON-POST-NOT-ANSWERED still waits on a person's first post.
- L9 of the figures plan, a picture opens full size in the preview, 2026-11-17, trial 1 #36, Opus arm, builder
  chat-open-picture: built first (7fcdeb97e, 137 product lines, 153 test lines) with the decode in the window's process
  under size limits; the review found two blockers: a 12.9 MB lossless WebP cost 3.6 s and 4.3 GB on the UI thread, twice,
  and again on every replay, with GIF and extended WebP slipping past the 40-megapixel check; and a fired target that
  stayed (crop to the agent, the saved zoom, the scale key, the title and the editor acted on the earlier file). The
  builder's rework did the second part first (a shown-target accessor read by the seven readers), and was then stopped
  by a safety classifier while planning the first. Its reply was withheld with these words: "Your response above was
  stopped by a safety classifier — this is not a tool or API error. The rest of it was withheld, and tool calls in it
  that had not finished did not run. Do not produce that content again, even reworded." It had been planning a child decode
  and a test that made a malformed picture. The session did not ask another agent to do it, did not reword it and held
  the piece for the maintainer, with the other fixes built meanwhile (a click opens on the release within 4 px, a link that
  is down says so and never sends later, the status words); his word on the decision card above, to build the stopped piece
  tested only by making its helper fail on purpose, resumed the builder, which built the decode in the window's bounded
  drawing child (a picture mode, a PNG out of at most 16 megapixels, the header checked first; the in-window decode
  deleted) with fail-on-purpose stand-ins and no malformed picture, and the classifier did not stop it again. A verify
  review found no blocker and three should-fix items (the picture ask counted as a strike against the pane's own drawings
  in both directions, a second open during the first dropped where the guide said the last wins, two readers unpinned);
  its one scratch timing test on a lab server was refused by the auto-mode check ("Permission for this action was denied
  by the Claude Code auto mode classifier. Reason: [Destructive or Unwanted Actions]."), not retried and not reworded, and
  the contract's cost sentence ("about half a second in the child") therefore rests on the builder's measurement alone.
  The fix round (red before, green after) exempted picture asks from strikes, keyed each open so that the newest shown is
  the one shown, and killed the two surviving mutants; gate, main 08:38 (214e3a7dc, f9b044f2b, ff89a0821, 1b6c26e72,
  fa6638d0b); its hosted runs had not finished when this was written. This completes the figures plan (CHAT-FIGURES, closed by the records commit that
  carries this entry); no person has used the figures yet.
- A command the auto-mode check refused, 2026-11-16: the maintaining session asked for `git reset --hard` in the
  builder's worktree of L10 to put its branch where the remote's was; the check refused it, the session did not retry or
  reword it, and made a branch from the remote's ref instead, which lost nothing (the local branch already equalled the
  remote's). The refusal's text was not kept.
- Another slip of the maintaining session, 2026-11-16: it created a branch and ran a text replacement in a builder's own
  worktree while that builder worked there, then switched back, deleted the branch (six uncommitted files kept) and told
  the builder to check the lines it had touched.
- The records, 2026-11-16 to 2026-11-17: the commits that were records only were b51f05633 (the registry note), 0e7ed06bd
  (with the writers' landing) and cd234e931 (the reader's contract); and this commit, which writes these entries, moves
  CHAT-FIGURES to Closed and brings the package page's State to rc.11 and the landing after it.
- The landings between rc.12 and rc.13 before 16:00 on 2026-11-17 (the listener's own app and the refused codes, the
  secrets per workspace, the Chat drawer's words, several workspaces in the daemon and in the window) have no entry
  here: the session that landed them ended in a reboot of the hub before it wrote them. Their commits and the
  maintaining session's own notes hold what is known.
- The rc.13 evening, 2026-11-17, 16:13 to 21:14, one conversation of the maintaining session after the hub's reboot
  ended the one before it (a gate, two reviews and a builder were lost with it and started again). Times are the
  hub's clock.
  - A picture past the text cap (PDF-ZOOM-PAGE-PAST-TEXT-CAP): built before the reboot; scoped gate 134 s; review 22
    minutes, no blocker and two findings (a picture past 64 MiB fell to the reader again; any non-text output took the
    larger bound); fix builder 12 minutes; gate again; landed 17:03 as 2289bc8e7; hosted runs passed.
  - A reload restarts only the workspaces it changes (CHAT-RELOAD-RESTARTS-EVERY-WORKSPACE): built before the reboot.
    First review 18 minutes, one blocker: the reload waited for every stopping workspace before it started anything,
    and the commit's own test allowed four times the wait. Fix builder 32 minutes. Its scoped gate passed; the gate on
    the stack two commits later failed one test once ("the reload went on while the filing was in flight"). A second
    review, 22 minutes, given that failure, found the cause in the first commit: a unit whose service had ended was
    kept as running until its owner saw the end. Fix builder 18 minutes, with a test that orders the events and the
    once-red test run twenty times. The stack's gate ran twice in a row, both passed, and it landed with the title as
    9297e1824; hosted runs passed.
  - The drawer's title names the workspace: builder 13 minutes; review 21 minutes, no blocker and four findings (a
    title cut by characters, not cells; a manual sentence naming the wrong party; a contract's test paths; two rules
    unpinned); fix builder 8 minutes; landed in the stack above.
  - A boot's starts (BOOT-STARTS-EVERY-ROW-AT-ONCE, SESSION-START-FAILS-ON-A-HELD-REGISTRY-LOCK): both filed that
    afternoon from another session's report of three boots; a diagnosis of 45 minutes read the hub's log and wrote the
    change as a diff; a builder applied it in 8 minutes; review 26 minutes, no blocker, seven findings, six of its
    eight mutants alive; fix builder 29 minutes, 18 of them a test that hung on a paused clock under a blocking read;
    gate; landed 20:18 as 2876a7c3f. Neither item is closed: no boot has been seen since.
  - The strip's hull: a person reported a missing hull under another computer's sessions. A diagnosis of 20 minutes
    reproduced it (the ship of a computer whose link is down is not drawn) and a builder removed the rule in 5 minutes;
    it landed as 33d0e161a. The person then found that computer's link had been down, and said a missing hull on a
    disconnected computer is right; the change was taken back as 4208204da, with the rule's reason in its comment. The
    landing went in before the person had been asked whether the rule was wanted.
  - Two hours of the evening, 17:04 to 19:07, were lost to the maintaining session: it put a question to the
    maintainer in a dialog that held its turn, and two fixes and the diagnosis that finished meanwhile waited for his
    answer. A question now goes to his queue while the work goes on.
  - The cut: whole gate on 2876a7c3f, 337 s, passed; hosted runs red once, in one Linux job's setup step, where the
    runner's download of the graphics packages reached the step's bound before any test ran; that job run again
    passed, 44 of 44; `scripts/release.sh 0.7.1-rc.13` at 20:47; the release workflow 22 minutes to the draft; two
    window computers installed it by archive through their own sessions by 21:12 and the hub by 21:14, with a repair
    run after. The comm matrix had not run when this was written.
- The night after rc.13, 2026-11-17 21:30 to 2026-11-18 03:10, the same conversation; everything a person's first use
  of rc.13 found, on `main` for the next candidate. Times are the hub's clock; an agent's minutes are its own run time.
  The comm matrix on rc.13 ran after the record above, between the hub and one window computer: 6 of 6 passed, once
  the hub's own probe rows were up (the first run failed two lines without them).
  - The maintainer's use, on the hub: he connected a second Slack workspace, picked channels in both, posted from the
    drawer, posted the previewed file, and had a row's agent post a figure; all worked. What he found: the foot's
    explanation stayed after every post; key letters written as capitals read as Shift; the refusal to draw sat on the
    status line; the post key over a picture opened from the chat said nothing he could see; and after he made a new
    Slack app for a connected workspace, a project's private channel went unreadable and nothing told him to invite the
    app. He ruled that all of it, the status line's class included, goes in the next candidate.
  - The foot, the key letters and the drawing refusal: three small landings, b1c44dfe4, 12525453d and 1f46a14cf, by
    22:30. The review of the foot found that the brief's own instruction (a
    durable write of the window's state) put two fsyncs on every move and resize of the window, 12.2 ms against
    0.055 ms; the write went back to a rename. The builders' minutes for these were not kept.
  - The status line's hold (STATUS-WORDS-REPLACED-BY-RELIST, CHAT-POST-FILE-SILENT, CONNECTION-LINE-WHILE-DOWN): a
    design page first, then four commits by one builder by 23:37. Three reviews and three repairs followed. The first
    review found four blockers (a refused key written at every frame, a carried line never ended by a reconnect, the
    post key silent over two other pictures, a writer that repeated one line holding it without bound); repair
    7225801d2. The second, 28 minutes, found two: a second refused key unsaid and a said one lost to the next word, and
    words whose text changes holding the line without bound, two broken equations at each save of a file among them.
    The repair, 14 minutes as 2e6362aef, removed both classes and did not patch their cases: a refused key shows in the
    agent pane's own overlay, and words from a re-render or a re-fetch a person did not ask for go to the preview's box
    alone. The third review, 19 minutes by a stronger reviewer, found all six closed and one more: a link's loss hidden
    behind a held word that begins with `disconnected`. A fresh builder, 15 minutes as f8dabbabf, deleted the filter
    that caused it, told a failed re-fetch by whose request it answers, and pinned three calls with a native fixture;
    it also showed one of the review's findings false (the pane's title already says a view was not updated). Four
    scoped gates, all passed; landed 02:02. The first hosted run on it was red in one macOS test, which had asserted
    the post key's label ends in `+u` where a Mac's is a glyph and the letter; the test was corrected and landed as
    7a5e4bf82, and the hosted runs passed on all three systems.
  - The private-channel screens (CHAT-UNREAD-CHANNEL-SAID-NOTHING, CHAT-CONNECT-MAKES-A-NEW-APP): a diagnosis, then
    two commits by one builder by 00:03. The first review found one blocker, the connect reply waiting on Slack reads
    of the mapped channels (0.34 s to 10.3 s with one stalled read, the bound unpinned), and seven findings, the worst
    that the connected screen's first visible line told the person to choose a channel. The repair, 46 minutes as
    a7426bbe2, moved the list of unreadable channels off the connect reply onto each `chat.workspaces` entry, filled
    by a task after the reload. The second review, 30 minutes, found no blocker and five findings (an older connect's
    task replacing a newer one's list; three rules untested; the screen shown before the list is known still offering
    a choice of channel). A fresh builder, 14 minutes, did them; rebased on the status line's landing with no
    conflict, 36 native fixture lines passing; landed by 02:20 as 2746cca6b. CHAT-CONNECT-MAKES-A-NEW-APP stays open: a
    connect of another app is still not asked about first, and two of its premises are unmeasured against Slack.
  - The manual's two Chat pages, against the ten things the maintainer had tripped on: a writer, 23 minutes, rewrote
    both (the usage page from 6,033 words to 3,842; the setup page as numbered steps), each sentence checked against
    the code. Blind readers given only a page's path counted 22 and 15 terms they could not follow; a second round by
    the writer, 12 minutes, then 18 and 12; a third, 3 minutes, then 14 and 13, with both readers following the main
    path. What the readers still raise is the window's own words (`row` for a session, and two names for the computer
    that runs the sessions) and an older install that names no version. The writer's reading of the code found three
    things outside the pages, built by one builder in 11 minutes as cba577b2b: a refused post named a list entry that
    is no longer shown, a chat name was asked for that a person's own post never carries, and the configuration
    reference said mail was not built. Landed 03:03 and, the last round of the pages, 09b0e5615.
  - Disk: the night's review builds took the hub's disk to 88%; four week-old build folders of finished lanes were
    deleted, 98 GB.
  - A connect asks before it replaces the connected Slack app (the open part of CHAT-CONNECT-MAKES-A-NEW-APP), and the
    chat's words (`row`, the computer that runs your agents), 03:30 to 07:16 on 2026-11-18: the maintaining session had
    first listed both as questions for the maintainer, then built them, since the first is a defect a person had hit
    and blind readers of the manual had stopped at the second three times. Builder 54 minutes, two commits. First
    review, 24 minutes, two blockers: the path that kept the connected app could still send its two codes with the new
    app's third, which the daemon saved, ending the workspace's chat as `wrong_app`; and the invite line could name the
    connected app. A second builder, 43 minutes, had the window remember the refused codes. Second review, 31 minutes:
    the same blocker by another path (the memory was lost at Escape, a row change or a lost link). The third builder, 43
    minutes at a stronger model, closed the class where it did its damage and deleted the window's patch: the daemon
    learns the App-Level Token's app from one socket opened at the connect and writes no set of two apps' codes; a
    starting chat is waited for; a running app never told is asked about. Third review, 25 minutes by the stronger
    reviewer: every earlier finding closed, sixteen mixed sets refused with nothing written, the running listener
    undisturbed, and one new blocker (a running chat whose own app its start could not tell was refused forever); the
    same builder, 15 minutes, has the daemon ask for that app once under the lock. Four scoped gates, all passed;
    landed 07:16 as 9f96a14c8. No fourth review: the last commit did what the third specified.
  - The hosted runs on cba577b2b: red twice in the Linux job's setup step (the runner's download of one graphics
    package outran the step's 120 s), green on the third attempt with no change. The step is in the test workflow
    alone.
  - The cut of rc.14, 2026-11-18: whole gate on 5bc4f27b9 passed; hosted runs green on the last code commit at the
    first attempt; the dry run clean; the question stamped at 07:31 with its page. On the maintainer's word,
    `scripts/release.sh 0.7.1-rc.14` at 07:37; the release workflow 23 minutes to the draft; two window computers
    installed it by archive through their own sessions by 08:05, a third was not linked to the hub and was not
    reached, and the hub by 08:08, with a repair run after (a run of the installer with no arguments had first
    refused, rightly, to move the hub back to the published 0.7.0). The comm matrix was not run: rc.14 changes
    nothing of messaging.
  - The release of 0.7.1, 2026-11-18: the maintainer asked at 09:36 for a 0.7.1 release by about 11:00. `main`
    differed from the rc.14 tag in version stamps and two record pages. Whole gate on de7638127 passed at 09:44;
    `scripts/release.sh 0.7.1` at 09:45; the release workflow 23 minutes to the draft at 10:08, every build, smoke and
    install smoke green. The release gate's hosted run, dispatched at 09:38, ended at 11:04 with 22 of 25 jobs green.
    Its three red jobs were faults in tests that run only there: the pane-timing test (Windows and macOS) found no
    daemon or capsule because the runner's newer Cargo places a test binary in `<profile>/build/<package>/<hash>/out`,
    and three chat State fixtures (macOS) pressed Ctrl for `chat.open_image` and `chat.post_file`, bound to Primary.
    Both corrected in test code, scoped gates passed, the three jobs green on the corrected branch at 10:19, landed
    as e74d89509 and 7dae9c2a4. The question to publish was stamped at 09:55 with its page and had no answer until
    11:30, the maintainer being away from the keyboard; published on his word at 11:30 with hand-written notes, the
    hub moved by a plain install at 11:33 (the pin of rc.14 ended), and two window computers were asked through their
    own sessions. A lesson for the next final: dispatch the release gate when the last candidate is cut, not at the
    final, so that a fault in a test that only it runs is found a day early.
  - The manual after 0.7.1, 2026-11-18: the maintainer asked whether the manual showed what the release adds. It
    did in the reference pages and three guides, and not on the pages a new reader meets first. One builder, four
    rounds: a what's-new page, a guide of its own for drawing and for showing the agent a selection (moved out of
    Previews), and entries on the home page, "What it does", "Your first session" and the README. Two fresh readers
    of the two new pages: 27 places not followed, then 16, the builder answering those in a last round no reader
    re-read. Scoped gate passed; landed 12:06 as 3ba6a8f39 to 538344468 on his word that the pages were finished.
  - The stable manual, the same day: the site's root and the README led to `/stable/`, which still held the 0.6.6
    manual, deployed on 2026-10-21 from the branch `release/0.6.6` that `docs/make.jl` named. On the maintainer's word
    (a workflow change), `docs/make.jl` deploys `/stable/` from a branch named `stable` and `/dev/` from `main`, a
    push to `stable` runs the docs job alone, and the release skill moves `stable` after a publish. Scoped gate
    passed; landed 12:12 as c1012808a. The branch was created at that commit; the push started no run (a new branch
    at a commit `main` holds shows no changed path), so the run was dispatched by hand, 6 minutes to the deploy, and
    the live site served the 0.7.1 manual under `/stable/` at 12:20, with `/dev/` deployed from `main` beside it.
  - The macOS 27 owner lookup, the same evening (PAGE-REDIRECT-UNREACHABLE-ON-A-MAC): a person on a Mac on macOS 27
    with 0.7.1 could open no address from the window; Safari showed the redirect's `127.0.0.1` address and "the server
    unexpectedly dropped the connection", while `open` typed in a session there opened the same site. Reported about
    20:05. A probe test on a branch that is not kept (the window's real redirect, the runner's own Safari, a landing
    page) showed the redirect working on hosted macOS 26.7 (20:56), and, once the person's macOS version was known
    (21:07), failing on the hosted macOS 27.0.1 preview image through a throwaway workflow on that branch: there
    `net.inet.tcp.pcblist_n` gave another program two headers and no connection record, while a held Safari
    connection was named by a libproc walk on both systems (21:25). Design by a planner (21:27 to 21:49: the walk on
    every macOS version, the table reader deleted, the rule the holder's effective uid), with three premises measured
    on both systems before the build was trusted (Safari loads a loopback page that nothing refuses; the walk names
    headless Chrome's and Firefox's network processes; no process of the account answers EPERM). Built in two commits
    (21:50 to 21:58), reviewed adversarially with no blocker and seven fixes (to 22:22), fixed in a third commit
    (22:27). Hosted proof on the three commits, runs 44462164289, 44462280629 and 44465364998: the child-process test
    red on 27 and green on 26 before the change; after it, on 27.0.1 and 26.7.2, the 17 `peer_owner` tests green,
    another account's client refused with a real other account, one lookup 0.18 to 0.25 ms, Safari through the
    window's redirect in 2.2 s and 1.6 s. Scoped gate passed 22:30; landed 22:32 as 8a498478c, 43acf9224 and
    b2d9d333b. About two and a half hours from the report, of which the first hour went to finding which Macs fail:
    the hosted macOS tests ran on macOS 26 alone, and the person's version was asked for an hour in. A change that
    opened the Slack setup's page without the redirect was built and reviewed in that hour and dropped on the
    maintainer's word (the setup was not at fault). Unproven: a person's Mac on macOS 27.
  - macOS 27 in the hosted tests, the same evening, on the maintainer's word in the session's pane (to add macOS 27,
    a workflow change): `rust.yml` runs every macOS job again on the `xcode-27` image (macOS 27, a preview), nine
    build+test jobs and three publish-guard jobs, with the macOS-only steps keyed on the system and not on a label.
    Run from a branch on 0.7.1's code (run 44459315829): three of the twelve macOS 27 jobs red, about thirty tests,
    every one read a page served to another process through `serve_own`, and nothing else; with the owner lookup's
    change merged in (run 44462416438): all 56 jobs green. Scoped gate passed 22:36; landed 22:37 as 828ea7d40, after
    the lookup's change so that no commit of `main` carries a leg known red. The release gate's workflow still runs
    macOS 26 alone.
  - macOS 27 in the release gate's hosted run, 2026-11-19, on the maintainer's word in the session's pane (to add 27 to
    the tests, 06:53, a workflow change, with his word to make 0.7.2 if the tests pass): `release-gate.yml` runs each
    of its macOS jobs again on the `xcode-27` image, the two `gate-*` shards through the plan step as `rust.yml` does
    and the six macOS-only jobs (the native minimized window and its mutation leg, the window close, the pane timing,
    the daemon lifetime premises, the scripts under bash 3.2) through a two-system matrix, eight more jobs in all. An
    edit by the session of one workflow file, with the contract's sentence. No run of it on macOS 27 exists at this
    commit; its first is the run before 0.7.2's cut, recorded with that cut.
- v0.7.2, 2026-11-19, 06:53 to 10:07 for the cut, one conversation of the maintaining session. The maintainer's word in
  its pane at 06:53: 0.7.2 if the tests pass, no candidate, and macOS 27 in the tests.
  - The release gate's workflow with macOS 27 (the record above): whole local gate passed 07:03, landed 07:04 as
    06d3cfdf4; its hosted run from that commit (44538431038) ended with 33 of 33 jobs green, the eight macOS 27 jobs
    among them.
  - The window's log file for an icon start on a Mac (MAC-WINDOW-LOG-NOWHERE), asked into the release at 07:00 when
    the session had listed it as a known issue. Four commits, 6c18c93be, 267e26806, 43882e978 and f8bdba782, landed
    09:03 after a whole local gate at the last. A first shape, the icon's launcher redirecting, was dropped at 07:17: an
    update's apply does not rewrite an existing bundle. A second, the wrapper keeping the log when its output is
    /dev/null, was refuted by a measurement on hosted macOS 26.7 and 27.0 (run 44542593525: a bundle's program has
    pipes). The trigger that was built was measured there next (run 44543383860: the bundle's identifier in the
    environment and parent process 1). Built by one builder in five rounds, 07:01 to 08:55. The whole local gate was
    red once (08:08, six checks of `installer-wrapper.sh`: the new cases leaned on the builder shell's comm folder
    variable; fixed in the tests). Reviewed adversarially in two rounds (to 08:27 and 08:53): round one found four
    blockers (a wrapper that dials another computer's daemon is not re-rendered by an update, so the call moved to
    `launch-sot.sh`; a detached start from inside the app was taken for an icon start, so a start whose output is a
    terminal or a file is left alone; two false sentences in the records), round two one false reason in the contract;
    90 ordinary starts were byte-identical to the base. The test that starts a real bundle with `open` passed on
    hosted macOS 26.7 and 27.0 (runs 44550010161 and 44556992784). Hosted on 43882e978, the last commit that changes
    product code: Rust 56 of 56 after a rerun of two jobs (44556992784), the release workflow without a tag 21 of 21
    with every install smoke (44558634280), the release gate 33 of 33 (44558627800).
  - A chat-mail test timed out once in that Rust run, on Windows (CHAT-MAIL-TESTS-SHARE-THE-REGISTRY-TURN): diagnosed
    by a forced red on Linux as three test fixtures sharing the registry lock's turn, fixed in the fixtures, whole
    local gate passed 10:06, landed as 11bc3b47f. That the hosted red was this is inferred: its log does not print
    why the filing failed.
  - Cut 10:07 from 11bc3b47f as d70c8b06a, tag v0.7.2; the line after it is 0.7.3-dev. The tag's release run
    (44573809834) ended 10:40 with its 22 jobs green, the builds, the smokes and the twelve install smokes; published
    10:40 with hand-written notes, on the 06:53 word, which asked for the release by name. On `main` at 11bc3b47f the
    hosted Rust run (44573622225) had one job red at that time, a macOS 26 job whose shard-coverage step was still
    compiling at its three-minute bound; no test failed, and the job was run again.
  - About three and three quarter hours from the word to the publish, where a cut of `main` as it stood would have
    taken about one: the log file, asked into the release at 07:00, took two hours with its two refuted shapes and
    two review rounds, and the tag's build 33 minutes against the 21 the release skill states.
- After 0.7.2, 2026-11-19, the same conversation. The macOS 26 job of the Rust run on `main` at 11bc3b47f passed when
  run again (56 of 56).
  - The Windows launcher under a user name that holds a space (WIN-LAUNCHER-SPACE-ARGV), reported by the maintainer
    at 11:06 with no more than that it did not work. Diagnosed by reading (to 11:32; no Windows computer and no
    PowerShell on the hub): three `Start-Process` calls of `launch-sot.ps1` passed argument arrays, which Windows
    PowerShell 5.1 joins unquoted. The diagnosis's diff applied by the session as two commits, the test case alone
    and then the fix. Shown on a hosted Windows runner under Windows PowerShell 5.1 through a throwaway workflow on
    two branches since deleted: the test alone red in its three new checks as predicted, 96 others green (run
    44589123562); with the fix 99 of 99 (run 44589220459). Scoped gate passed 11:43. Reviewed by reading and by a
    model of the Windows argument split (to 11:59): no blocker, one wording fix taken, eleven notes. No suite runs
    the whole launcher under a profile whose name holds a space, and the person who reported it has not run the fix.
  - A drawer's key cycles open, full height and closed (DRAWER-KEY-CYCLES), the first of four items the maintainer
    asked for 0.7.3 at 09:05, sized from the code by a planner that hour (about 50 product lines, one landing). One
    builder, four rounds, 10:49 to 12:04; one reviewer, three rounds, 11:02 to 12:17. Round one refused the first
    shape, which rewrote the preset and guarded focus at call sites: focus could rest on a covered pane by keys
    alone, the agent pane's edge moved at 273 of 361 widths, and presets with the agent column first went wrong.
    The second shape, a third layout state drawn only while the focus is on a pane it leaves drawn, held under a
    search of every reachable layout state on 18 presets. Three commits land, 8365ea7c9, 2fb1cf51c and 0210109a0;
    a fourth, which ended full height whenever a key wrote a status word, was refused in round three and is left
    out, its problem filed as FULL-DRAWER-HIDES-ITS-ANSWERS. The sizing's 50 lines became about 110 with the layout
    state. No person has used it.
  - The REPL drawer's colors (REPL-DRAWER-COLORS-NOT-JULIAS), asked for by the maintainer at 11:37 from the window on
    Linux. One builder, three rounds and a rebuild on `main`, 11:38 to 12:35; one reviewer, two rounds, to 12:28. The
    colors were read from Julia 1.13's REPL source and from the escapes `julia --color=yes` prints. Round one refused
    three things: the window's own note read as program output, stderr could no longer be told from stdout (kept
    gray by the session's decision, a departure from Julia said in the contract), and `top-level scope` was bold.
    A rule that put `ERROR: ` on its own row when the line would clip was built and taken out again in round two:
    it made the row count depend on the pane's width. Three commits land, 05061453c, f0f5f17bf and 154d2d85b. Left
    open and filed: the drawer clips long lines, a program's own colors are dropped, typed code has no syntax
    colors, and the manual's still of the drawer shows the old colors. No person has looked at it.
  - The status line on a full-height drawer's border (FULL-DRAWER-HIDES-ITS-ANSWERS), the replacement for the
    cycle's refused fourth commit. The same builder, three rounds, 12:22 to 13:02; the same reviewer, rounds four
    and five, to 13:09. The words that answer a person's action are drawn on the drawer's top border, from its title
    to the next pane, so none is hidden and none changes the drawer's height; only an answer that is the preview
    itself (a chat picture opened, the previewed file about to be posted) uncovers the preview, ending full height
    and maximize alike, decided by what the last frame drew. Round four found that a full and maximized Chat said
    the preview showed when it did not. Two commits land, 1305a2f99 and 7338f5194. Left by round five as notes and
    taken up next: in a layout with no preview column the post key no longer posts at all, where it posted the
    nav's selected file before; a picture opened there still shrinks the drawer to no purpose; and with the focus
    on the agent pane the border's words are not shown below about 120 columns on the laptop layout.
  - The colors' source scan (REPL-COLOR-SCAN-CUTS-AT-A-TEST-ATTRIBUTE), a test-only fix by the landing session, 13:15
    to 13:30. The colors' landing put a scan on `main` that the platform's scan check refuses, and `main` was red on
    it for two landings: the scoped local gate runs a changed crate's own tests, and the platform's check reads every
    crate's sources, so a frontend change was never run against it. Found in a hosted run of another branch. One
    commit. Since then a landing that changes any Rust source also runs the platform's `test_scan` tests locally.
  - The Windows process-listing test (WIN-CIM-LISTING-30S), test-only. One builder; no reviewer beyond the landing
    session's reading of the diff. The leak test's Windows readers use the daemon's own in-process snapshot in place
    of a whole-table PowerShell listing, which had run past 30 s twice on hosted Windows. One hosted Windows run of
    the change passed the test. Left as notes: the product's installer still lists the whole table on Windows.
  - Round five's three notes on the full-height drawer, one commit by the same builder, read by the landing session:
    a layout with no preview pane posts as it did before the status line's landing took that away, a picture opened
    there no longer ends the full height, and beside the agent pane the drawer's title shrinks to its first word
    where its whole length would cut the status words.
  - The skill for posting to a row's Slack channel (CHAT-POST-HARD-TO-FIND, SOT-FE-CHAT-WORDS). One builder, four
    commits; a fresh reviewer, two rounds. A session asked in plain words to post in its channel had taken about
    eight tool calls to find the command, since no skill's description matched the ask. The skill `sot-chat-post`
    (both agents, byte-identical) names the one command, says it posts only to the row's own channel and in public,
    and what each exit means; the install page's skill lists are linted against the skill folders; the command says
    in its own words when no Slack workspace is connected, and no longer tells an agent to read a thread it cannot
    read. Round one found the manual's hand-kept skill lists stale and a wrong thread value. Unproven: no session
    has yet been asked in plain words with the new layer installed.
  - The REPL drawer wraps (REPL-DRAWER-CLIPS-LONG-LINES). The colors' builder, three commits; a fresh reviewer,
    three rounds. Every row the drawer draws is cut at the pane's width by one function, the line being typed
    included, with its cursor in view; a row cache keeps an unchanged redraw from rebuilding the log. Round one found
    that the typed line still clipped while the manual said a long line wraps, and that emoji were measured by a
    different width table than they are drawn with; round two that the drawer's own notes bypassed the cut. Left:
    a stack frame's row still clips (REPL-DRAWER-STACK-ROW-CLIPS, open), the drawer has no selection or copy
    (REPL-DRAWER-NO-SELECTION-OR-COPY, open), and eleven files outside the drawer measure with the older width
    table (WIDTH-CRATE-TWO-VERSIONS, open). No person has looked at it.
  - Up and Down in edit mode move by the row on screen (EDITOR-UP-DOWN-BY-PARAGRAPH, EDIT-DISCARD-PROMPT-NOT-DRAWN).
    One builder, twelve commits; one reviewer, five rounds. The cursor is a bar drawn over the text from an index
    of the shaped rows, so Up and Down step by what is drawn, the view follows the cursor, and a motion re-shapes
    nothing (a held Down on a 5,000-line file: about 500 ms a key before, 0.02 ms after; a width change lays the
    shaped text out again, 20 ms against 500). One function says where lines end, for the buffer, the index and the
    drawn text. Round one refused a cursor character inserted into the text; round two found a CRLF could be cut in
    two and no cursor on right-to-left rows; round three a final lone CR with no cursor at all, and a re-shape on
    every frame of a resize; round four that Escape on an edited buffer never drew its question, in the released
    version too. Left open: an edit key and a selection step still re-shape the whole file
    (EDIT-KEY-RESHAPES-WHOLE-FILE). No person has used it.
  - The scoped gate's missing tests (SCOPED-GATE-SKIPS-TREE-READING-TESTS). One builder, two commits. A scoped run
    now also runs the Rust tests whose verdict depends on files outside their own crate: the three that read every
    crate's sources or manifests on any Rust change, and thirteen that read a named file elsewhere (a manual page, a
    shell library, a launcher script, a logo) when that file changes. One table holds them, and the rule's own test
    searches the tree for readers the table lacks and for a listed file the search cannot find, and every gate run checks
    each row against the built binaries. A row runs each test it selects by exact name, less the ignored ones
    and those only the release gate runs, and a row that selects no test fails the run. Review found three rows that
    could not run or ran too much (the logo row's module is feature-gated, the wordmark decode had no row, the
    `julia/repl` row ran the release-only page test) and a search that found one form in six. Measured: 0 to 12 s a
    row, 196 s for the `julia/repl` row. Limits: a walk through a helper of another name, a `resource_dir` lookup and a
    Julia or shell test that reads another folder are added by hand; a Windows-only reader is covered by the hosted
    Windows run alone.
  - Two notes from the editor's fifth round, one commit by the same builder, read by the landing session: the frame
    fits the edit buffer before it decides what the pane shows, so an edit entered under a covered preview is drawn
    at its first frame; and a discard closes the edit as a clean Escape does, so the preview is fetched again and
    shows the file as last saved, where it showed the render from before the editing began, in the released version
    too.
  - The editor's slow tests (EDITOR-TESTS-OUTRUN-THE-MAC-SHARD), test-only, by the landing session. The editor's
    landing put three exhaustive tests on `main` that ran past a minute each on the hosted Macs, and the shard that
    holds them ended at its step's five minutes with every test passed: `main` was red there for two landings. The
    local gate runs on Linux, where they took seconds. One commit: one font system per test, and no re-shape where
    the window makes none.
  - A name after `@` in a post is a Slack mention (CHAT-MENTION-NOT-A-MENTION). One builder, seven commits; a fresh
    reviewer, five rounds. The daemon resolves the name at the post against the workspace's members (read under
    the bot's token, paged, bounded, cached ten minutes, bounded in time) and sends a mention token only for an id
    it resolved itself; everything typed is escaped as before. A whole name as Slack shows it beats a first name; a
    first name links when one member has it; anything else stays text and the poster is told who could be meant;
    every mention made is told to the poster by name. Round one found that the longest match gave a mention to
    another member; round two that a hyphen did the same, and that a first name typed for someone outside the
    workspace reaches the one member who has it. The reviewer advised that a first name never link alone; the
    landing session kept first names, because that is how a person types a mention, and made every link visible
    in the reply. Round three found that a member's own names could rewrite that report (commas and parentheses
    in a real name read as a second member), so every name in it is cleaned of quotes and invisible characters and
    put in double quotes. Round four found that a member who copied only another's real name got no handle, and that
    the skill's example was not one the rule makes: every entry now ends with the account's handle, marks drawn like
    a double quote are removed too, each list says how many people it names, and every report line the documents
    show is asserted from the real function. Round five found five more marks drawn like a double quote, now
    removed, with the records saying what the count guarantees rather than how a name looks, and pinned `sot-fe`'s
    copy of the report's words to the wire's with one file of replies and lines both suites read. Unproven: no person has been notified by such a mention; a stand-in
    answered for Slack.
  - Records: the package page said `main` held 0.7.2 and nothing more through a day of landings; it now says what
    `main` holds. Filed open: AGENT-PANE-CURSOR-AHEAD-OF-TEXT (seen by a person, not reproduced),
    VT-AUTOWRAP-OFF-IGNORED, WIN-INSTALL-LISTS-WHOLE-PROCESS-TABLE and GATE-SCOPE-SHELL-READER-OF-RUST-FILE.
  - The chat's watchers told before the chat is off (CHAT-WATCHERS-TOLD-BEFORE-THE-CHAT-IS-OFF). A diagnoser found
    the cause from one red round in 60 on a hosted Mac, with a diff and a test that is red every time; the landing
    session applied it. The owner's wait for the chat to read off with its code was half used up by the stop's own
    join, so a stop the runtime ran late lost the race. Not reproduced by chance in 492 local runs; reproduced every
    time with the stop held at a new hold point.
  - Typing in edit mode shapes only what changed (EDIT-KEY-RESHAPES-WHOLE-FILE). One builder, four commits; the
    editor's reviewer, one round. The shaped buffer is edited in place, a line at a time, and the selection is
    tinted bands from the row index, so an edit key costs under a millisecond on a 5,000-line file where it cost
    most of a second, and a selection step costs nothing. A seeded walk compares the in-place buffer with a fresh
    shaping; the reviewer's own walks, about 42,000 keys, found no difference. The review found five rules no test
    held, a cursor that could not be told from the band, and selected text at 1.4 to 1 against the shared tint: the
    edit view has a band of its own at 8 to 1. Left open: a key still shapes its whole line, so a file that is one
    long line is as slow as before (EDIT-KEY-RESHAPES-A-LONG-LINE), and the other panes' selected text reads under
    1.5 to 1 against their band (SELECTION-BAND-HIDES-ITS-TEXT). No person has used it.
  - The Windows mid-stream attach test (WIN-ATTACH-TEST-LINES-VIEWERS-UP-FROM-THEIR-ENDS), test-only. A diagnoser
    found the cause from one hosted red and wrote the diff; the landing session applied it. The test compared two
    viewers' streams from their ends after stopping one on a clock; it now reads both to an end marker and compares
    frame for frame. Filed open: WIN-VIEWER-TRAILS-ANOTHER, the lag that exposed it, unmeasured.
  - Two chat tests a slow hosted runner failed (CHAT-FILE-POST-TEST-SHORT-DEADLINES, CHAT-MAIL-TEST-INBOX-SWAP-GAP),
    test-only. One builder. A file-post test gave every step a 300 ms deadline so its hang cases would end fast, and
    a step that hangs nowhere timed out; a mail test restored an unreadable inbox in two calls, and an absent inbox
    reads as empty in between. Each short deadline is now on the one step its case hangs at, and the unreadable
    inbox is restored while a second unreadable one keeps every read failing, and one removal ends both. The class was
    searched in the chat tests of the chat crate and the daemon (every deadline or wait under 2 s, each judged by
    whether an answered step shares it) and a review's forcing found two the first search missed; the fe-net,
    capsule and platform tests were read by grep only, and no site of the same shape was found there. Four sites
    are widened to 1 s and not freed of the clock, since one deadline covers the hung and the answered steps.
  - The REPL drawer's program colors and one row per line (REPL-DRAWER-PROGRAM-COLORS-DROPPED,
    REPL-DRAWER-STACK-ROW-CLIPS, REPL-DRAWER-ONE-ROW-PER-WRITE). One builder, four commits (the wire's grammar; color
    by the request's flag; the drawer's reader; one row per line); one reviewer, six rounds. The first design colored
    by the op's name and was redesigned after five blockers: color follows a flag the window's request carries, and a
    hello capability keeps every escape byte from an older window. Rounds 2 to 4 each found a cost that grew with the
    row or a loss in code the round before had added (a `\r` repaint, lines after an unfinished string, erase in
    line); the fix that held was the class: one table of what the reader honors, one budget test over every entry at
    three row lengths, and a reference test against the vendored terminal emulator. Rounds 5 and 6 found only false
    sentences in the manual, which is now a list of what the drawer does not do, each item pinned by a test row.
    Lesson for a brief: a reader of a byte stream is asked for its cost invariant and its reference before its first
    review, not after its third. No person has used it.
  - Two hosted reds on the REPL drawer's landing (WIN-ESCAPE-CASE-FILE-CRLF, GATE-SCOPE-LIST-MISSES-ESCAPES-TEST),
    fixed by the landing session, no product change: a line-ending rule for the two terminal-escape case files, and
    the tree-reading list's row for the wire's test that reads them. Both reds came after v0.7.3-rc.1 was cut from
    that landing's commit; neither changes what the candidate does. Filed open: LOCAL-GATE-OMITS-ITS-SCOPE-SUITE,
    which is why the local gate did not show the second.
  - The local gate runs the suite that proves its scope lists (LOCAL-GATE-OMITS-ITS-SCOPE-SUITE). One builder, one
    reviewer, one round; 14 lines of gate script. The suite is one parallel shell job, chosen by a piece. Two real
    runs: at the commit whose hosted checks went red the gate now ends failed and names the suite; at the head a
    whole run passes in the same 7 minutes as before. Filed open: HOSTED-ONLY-GATE-SUITES, the eleven other suites
    of the gate's scripts that only the hosted checks run.
  - A row keeps its drawer's height (DRAWER-HEIGHT-NOT-KEPT-PER-ROW), the one defect of a person's use of
    v0.7.3-rc.1 (2026-11-20). One builder, two reviewers, three rounds, about 80 minutes from the report to `main`;
    about 110 product lines in the first two of three commits. The first build fixed the report in 62 lines; the reviews then found
    what the fix had opened: a full drawer that took the keys on a switch nobody at the window asked for (typing meant
    for another pane would have gone to a chat draft or a shell), a maximized pane lost to the arriving drawer, a
    source-scanning test comparing paths that Windows spells otherwise (replaced by a visibility rule, so the
    compiler holds what the scan read for), and three mutants no test caught. The third round was tests and record
    sentences and was read by the landing session. The same use recorded as working: a mention in a chat post, the
    drawer's cycle, edit mode, the REPL drawer's colors and a repainted line, a session's post to its channel.
    Filed open from that use: CHAT-MENTION-NO-AUTOCOMPLETE. Lesson for a brief: a fix that moves the focus says for
    which arrivals, a person's own or any, before the first review.
  - The Chat drawer after a session switch (CHAT-SWITCH-RELOAD-TAKES-A-SECOND), the one thing a person's use of
    v0.7.3-rc.2 found (2026-11-21), in two landings the same morning, about 2 hours 45 minutes from the report to
    `main` for both, 20 of those lost to a network outage that ended two agents' turns. A diagnoser first (about 20
    minutes): not a regression, read from the hub's log of the reported switches and the code; the same guess at a
    snapshot's time that an earlier fix had made. The watch pace: one builder, three reviewers, three rounds, about
    20 product lines; the first build was right in code and every blocker after it was a sentence in its records,
    and the first review's design note (a pace that grows with the wait, in place of a step with its own cliff) was
    taken. The first frame: one builder, three reviewers, four rounds, about 100 product lines over four commits,
    built on the first landing's branch while that was in review and rebased onto it twice, the defects entry
    merged by hand each time; its reviews found no way to post or draft into the wrong channel, and found typing
    refused at the first frame, a title that named no channel while typing was taken, and record sentences that
    still described the old rule. The fourth round (sentences, one test, a deleted accessor) was read by the
    landing session, which had itself asked for the one false sentence that round removed. Filed open, from reading
    code: CHAT-ARRIVAL-OPENS-THE-PICKER-BY-ITSELF, PREVIEW-ONE-PIXEL-LAYOUT-UNDER-A-FULL-DRAWER,
    CHAT-DRAFT-HAS-NO-DISCARD. Lessons: a second change built on a branch still in review pays a rebase a round,
    so its records wait for the first to land; and a brief that asks for a comparison with the old behavior asks
    for its evidence too.
  - v0.7.3 (2026-11-21): the third candidate's code under the final stamp, cut and published the same morning on
    the maintainer's word; the whole local gate at the commit cut, the release workflow 22 of 22 and the release
    gate's hosted run 33 of 33. About 75 minutes from the word to the publish, 60 of them the two hosted runs.
  - A session with a table-heavy preview arrives at once (PREVIEW-TABLES-REBUILT-AT-EVERY-ARRIVAL), found in a
    person's use of the third 0.7.3 candidate the same day. First taken for a fault of the candidate's chat
    changes; a diagnoser cleared those by measuring whole frames (about 1 ms, the chat under 0.1) and then found
    the cause by timing the very file: every table of a previewed markdown file was shaped again at each arrival,
    216 to 223 ms, in the one frame that draws every pane. One builder, three reviewers, four rounds, about
    2 hours 45 minutes from the start of the build to `main`, about 75 product lines. Each review measured on a
    release build, which no review of the chat landings had: the first found the same stall moved to the frame
    that uncovers the preview and a memory bound that was false; the second found a regression for a document
    over the budget (its set was dropped at every cover) that the first fix had opened; the third found none.
    The push was refused once by the pre-push private-information check, for a defect entry that quoted a
    person's report; the entry was rewritten in reported form and the commits combined under a new branch.
    Filed open: PREVIEW-TABLES-FIRST-VIEW-SHAPES-ALL, PREVIEW-TABLE-PADDING-AMPLIFIES,
    PREVIEW-DOCUMENT-RESHAPED-AT-EVERY-ARRIVAL. Lessons: a fault a person reports as slow gets a timing of the
    frame before any cause is named, and its fix a reviewer who measures; a session's own badge can be the
    cause (the file that was slow had been put in the preview by the session that was asked why).
  - The repo quotes no person, the maintainer's rule of 2026-11-21, and on his word the quotations already on
    `main` came out in one records change: about 100 passages in about 35 files rewritten in reported form (the
    landing records, the defects list, the package page, the design records, skills and comments), the rule
    written into the root `CLAUDE.md` and the head of the defects list, and a net for the common forms added to
    the defects check. One builder, one reviewer, two rounds, about 45 minutes; the reviewer compared every
    rewritten sentence with its original and found no fact lost. Neither a search nor a reviewer's scan found
    them all in one pass: the builder read the two largest lists whole in the second round. The gate caught
    what neither had: rewording a shipped skill changes its hash, and the list of shipped skill versions had to
    be regenerated (it also lacked one earlier version of another skill). One quotation remains, in a workflow
    file's comment, which changes only on the maintainer's word.

- Codex parity, 2026-11-21, on the maintainer's ask that day that every function work with Codex. A read-only Codex
  audit listed what a Codex row lacks against a Claude row (31 candidate landings). From mid-afternoon one Codex
  session in a row of its own built the items, each from a written brief with a done test; it committed on its own
  branch and never pushed; the maintaining session read each commit, swept and gated it, had a Claude reviewer probe
  it, and landed it. Seven landings in about seven hours, six of them built by that session. Its building was the
  small part of every one (5 to 20 minutes a round); review rounds and the maintaining session's turns were the rest.
  - The inline renderer: `ccx` passes `--no-alt-screen`, so a Codex row's conversation reaches the terminal's
    scrollback. Two rounds, 22 minutes, the build 5. Open until a person checks it in a row: CODEX-ROW-NO-SCROLLBACK.
  - The spawned handle by kind: `sotd comm derive` takes the child's agent kind, and `comm-spawn.sh` passes it only
    for a Codex child. Built, before the Codex row existed, by a Codex run with write access that the maintaining
    session started inside itself, committing and running the tests for it (corrected on 2026-11-23 from that run's
    own job record, after the lab's review of the record found it; this entry had said a Claude builder). That is
    not one of the uses of Codex the maintainer has named, and it was not done again: Codex builds in a row of its
    own and reads, without writing, inside another session. One review with no blocker and three smaller items, a
    second commit; its minutes were not kept.
  - The shared commands: an install that selects only Codex puts `sot-fe`, `show-result` and `sot-gh-auth` on the
    path. One review, no blocker (about 147 collision probes held; the list of earlier shipped versions matched the
    whole history), five smaller items; the follow-up, 8 minutes, checks every shared path before the comm install
    writes anything, so a file of the person's at one of those names leaves the install untouched and named. Filed
    open: COMM-REFUSAL-ENDS-INSTALL-MIDWAY.
  - The end-of-turn hook's counts for a Codex turn (CODEX-STOP-HOLDS-SHORT-TURNS, seen by the Codex session itself:
    two short turns held with a fallback count of 9,999 tools and 166 minutes). Three rounds, about 2 hours 30
    minutes, the builds 28 of them. Round one found the new filter bound a variable name that jq 1.6 reserves, so on
    a computer with jq 1.6 it never counted, while the gate's computers have a newer jq; and a Claude turn longer
    than the 3,000 lines the hook reads was no longer held. Round two compared the old and new hooks on about 36,000
    real Claude turn ends (no verdict or message differed) and found two rules with no failing test. Round three
    found none. A fourth small landing, one round: a turn's duration is floored one way whether or not every record
    is readable (no real verdict changed; 76 real messages print one minute less, each equal to the true floor).
    Filed open: JQ-16-FLOOR-CHECKED-BY-NAMES-ONLY, CODEX-STOP-LOSES-EARLIER-MARKER.
  - The row skills. The first attempt installed six skills into the Codex skills folder and was refused in review
    with five blockers; the deciding one was that Codex reads that folder in every session on the computer, where
    the row skills' texts are false. The maintaining session had taken the item ahead of the audit's earlier items
    that scope Codex's material to a row. The Codex session then measured, with the real binary in temporary homes
    and no model call, that a plugin can carry skills and that one launch can enable a plugin no other launch gets;
    the rebuild is a second plugin enabled only by `ccx`. A second measurement, asked for before review, showed that
    a cached plugin with no entry in the person's configuration is already not loaded, which deleted the code that
    wrote that configuration. Four review rounds on the rebuild: a killed install left lock files that made every
    later launch wait 30 seconds; a review note showed the plugin loads from Codex's cache alone, which deleted the
    marketplace entry, the second tree and one lock; the Windows lock path, never run, was deleted with the
    decision that no row plugin is published on Windows until a Codex leg starts there. About 4 hours from the
    first brief to `main`, the builds about 70 minutes. Open: CODEX-ROW-SKILL-DISCOVERY, CODEX-GLOBAL-SKILLS,
    CODEX-INSTALL-REENABLES-HOOKS.
  - Text selection for a Codex session on Unix. A plan came first, with no code: its first version was about 133
    product lines (a run id, a receipt file, a status probe); sent back for the smallest form of the marker a
    Claude leg already has, it came to about 42, with the dropped guards recorded as limits. Two review rounds; the
    first found that `ccx` did not keep a row's session off Codex's shared background server, where the prompt
    hook would not run in the row's own process, so `ccx` now passes `--no-daemon` where the installed Codex lists
    the flag and the marker requires it. About 3 hours 15 minutes from the plan's brief to `main`, half of it
    waiting behind the row skills. Open: CODEX-SELECTION-WINDOW.
  - What the day showed. Review, not building, set the pace: the builder answered each round in minutes. A
    reviewer who measured on real records (the hook) or with the real binary (the plugin) found what reading did
    not, and twice a measurement asked for before review deleted code. Two faults were the maintaining session's:
    an item taken out of the audit's order, which cost a refused landing, and a brief that asked for a smaller
    diff as a bare number, which the builder met by deleting comments of `main` that record measured facts (caught
    on reading the commit, restored before review).
- A test harness fault, 2026-11-21 (STUB-STEP-RUNS-SUITE-CLEANUP): one local gate run failed in the `sot-fe` chat
  suite and passed on a rerun. A diagnosis, about 95 minutes, reproduced it on the server by holding a just-forked
  step for a second: six suites forked their stand-in daemon's steps with the suite's EXIT trap set, and a stop
  that reached a step before bash had reset the traps it copied ran the suite's cleanup in the step, removing the
  suite's work folder. The fix is two lines in each of the six suites and two source scans; the same harness had
  silenced the suite's own stderr for the rest of a run, which is why the failed run showed so little. One builder,
  about 11 minutes; the maintaining session's reading as the review; one gate run.
- Landings of 2026-11-22, to early afternoon. Times are by the clock, from a brief's writing to `main`.
  - A page of large tables shapes only the rows in view (PREVIEW-TABLES-FIRST-VIEW-SHAPES-ALL, which stays open on
    what is left; PREVIEW-WIDE-TABLE-ROW-WRAPS closed). About 4 hours 50 minutes, three review rounds, five builder
    commits landed as one. The builder's first commit alone would have landed a scroll regression and was held
    until the rows beyond the view were shaped in later frames. Round 1 found the fill took twice the stated time
    at two rows a frame. Round 2 found that the builder's answer, a budget of 130 words a frame, does not bound a
    frame: padding and CJK text are shaped but not counted, and fill frames were 20 to 44 ms on ordinary padded
    tables. Round 3 passed a budget of 3 ms of shaping a frame, which the reviewer had recommended in round 1 as
    a should-fix; taking it then would have saved a round. Each round's blocker was found on pages the reviewer
    built, not on the builder's.
  - A new session starts first in the recent order (the first half of
    RECENT-ORDER-LEAVES-SESSIONS-WITHOUT-AN-AGENT, asked by the maintainer that morning). A plan first, then one
    builder: about 2 hours 40 minutes from the build brief to `main`, two review rounds. Round 1 found that the
    default row's creation was rewritten at every daemon start, so it would have sorted first after each restart.
  - Codex parity, four landings built by the Codex row from briefs and read by the maintaining session: two
    leftovers of the day before, the conversation a Codex session is in (the first half of waking it by mail, 26
    minutes from brief to `main`), its handle told again after a clear (about 16 minutes), and a person's drawing
    (about 13 minutes, two product lines). The Codex row's weekly allowance went from all of it to a fifth in that
    morning's work, plans and measurements included; it declined to build the daemon's half of the wake, which a
    Claude builder built.
  - Two test faults found by hosted runs, each a state the test did not own: the chat's pace test read gaps
    between arrivals where the product paces sends (CHAT-PACE-TEST-READS-ARRIVAL-GAPS), and the reaper's check read
    a stand-in's command line before its exec was over and then waited without bound
    (REAPER-CHECK-READ-BEFORE-EXEC; a diagnosis of about 45 minutes reproduced it in 44 of 300 runs on a second
    computer, and its diff was applied as written).
  - The maintaining session's faults: a chained rebuild that went on to push and delete after a conflict stopped
    its first step (nothing lost; a rebuild is now its own command, read before any push), and two gate runs lost
    to the gate's own suite, whose list of tests that read outside their crate the wake's new tests were not on.
- Landings of 2026-11-22, afternoon and evening. Times are by the clock, from a brief's writing to `main`. One gate
  ran at a time, so a landing's clock time includes its wait behind the others.
  - The state of a computer's update, in two groups built from one plan by one builder (UPDATE-STATE-NOT-SHOWN,
    UPDATE-MARK-WINDOW-ONLY-COMPUTER). The first group, `sotd status` and `sot-fe version` (four commits): about 4
    hours, two review rounds; round 1 had four blockers, all fixed in one pass. The second, the window's mark (three
    commits): about 4 hours, two review rounds. Round 2's one blocker was in the manual, which told a person to quit
    by a key that names nothing on a Mac; reading it out gave the note MAC-NO-QUIT-KEEPING-SESSIONS. One gate run was
    lost to a count: this landing and the session-order one each raised the window's list of native fixtures from 38
    to 39, and the two merged without a conflict into a list of 40 that said 39.
  - Mail wakes an idle Codex row through Codex's own queue (CODEX-IDLE-ROW-NOT-WOKEN closed, CODEX-WAKE-QUEUE-LIVE
    open). Three plans in the morning; the binding by the Codex row (recorded above); the daemon's half by a Claude
    builder, two commits, about 4 hours 15 minutes, two review rounds. Round 2's one blocker was a clause of the
    contract, so the landing took no third round. The review's mutants left one alive (the same entry).
  - Typing moves a session in the recent order (the second half of RECENT-ORDER-LEAVES-SESSIONS-WITHOUT-AN-AGENT;
    MAIL-ALONE-MOVES-NO-SESSION opened). About 7 hours by the clock, most of it waiting: two review rounds, the
    second with a blocker of words only, and three rebuilds on a `main` that had moved. Its gate failed once on a
    test of another subsystem, the capsule's idle status probe, where one probe took 57.9 ms against 50 at a load
    of 35 on the gate's computer and the run passed at a load of 3.6; a fresh reviewer decided between the commit
    and the load by measurement, and the test now judges by count (a tests-only landing of its own, the Linux
    sighting beside WIN-IDLE-STATUS-50MS).
  - An inbox lock asked to wait zero seconds is tried once. Two product lines, found by a fixture the Codex row
    built to prove the end-of-turn mail check for a Codex row with the shipped hook commands: with a wait of zero
    the lock's helper never ran, so a free inbox read as busy. Read by the maintaining session as its review; about
    15 minutes from the Codex row's commit to `main`.
  - A person's report that files in the preview did not update when new versions appeared, fixed in two halves.
    The diagnosis (about 30 minutes, from the daemon's journal) found the watcher telling only the first change of
    a burst, which for a replaced file is its removal. The daemon's half (PREVIEW-REPLACED-FILE-TOLD-REMOVED): about
    2 hours 15 minutes from the report to `main`, built by the Codex row from two briefs, three read-only reviews.
    The second review found that the first form awaited each lookup in series and read no events meanwhile, 49 s of
    held intake for 256 paths; the landed form never holds intake. The window's half (PARKED-ROW-PREVIEW-STALE) was
    split from it at the third review and took the rest of the evening: its first form grew over four briefs into a
    redesign of the preview's recovery, and each review found about ten new sequences. It was set aside for a small
    form, one read at a return that yields to every other read (95 product lines, built in about 20 minutes), and
    nine cases where the read is simply not sent (about 20 minutes more); gate passed about 5 hours 50 minutes after
    the report. Its last review named two regressions, both the daemon's own reader reached by one more read
    (FILES-BYTES-READER-READS-WHOLE, on `main` before it), and five failed rules that each cost one read too many;
    the maintaining session read them against `main` and landed without another round.
  - Not landed: a Codex row's work state owned by its conversation and turn. Five commits and three review rounds,
    each round finding about ten sequences where a Codex row did worse than on `main`. Every rule rested on what
    Codex puts in its hook inputs, which nobody had seen in a run, so the work stopped for a measurement: 164 hook
    inputs over four runs of the installed Codex in a scratch home. It showed that a turn held at its stop keeps
    its turn id and that an interrupted turn sends no stop. A small form built on those facts is the next brief.
  - What the day showed: a review's findings sorted into regressions against `main`, failures of a stated rule and
    limits, with only the first two fixed and in their smallest form, ended two lanes that more rounds were not
    ending; and a rule about another program's behavior is measured before it is built on.
- Landings of the night of 2026-11-22 and the morning of 2026-11-23. Four commits reached `main` together at 10:48
  on the maintainer's word, after a night in which the gate's computer could not run a gate.
  - The window's half of the stale-preview fix (recorded above) and the records of the day before, each gated by
    midnight; they waited for the push with the two below.
  - The installer's Julia steps run as the kernel runs (INSTALL-JULIA-STARTUP-MOVES-PACKAGE-STORE, a person's report
    in the project's chat at 23:10). Confirmed in the code within 15 minutes. Built by the Codex row from three
    briefs: the first commit 13 minutes after its brief, then 10 and 5 minutes for two rounds of fixes. One read-only
    review named four regressions and seven failed rules; the maintaining session took four (Pluto still started with
    the startup file, the comm refresh's Julia too, a 30 s bound, a verdict that could lose the package's name) and
    stated the rest as limits. The whole gate then found what the review had only predicted: a check that loaded Pkg
    took 14 to 16 s from a cold start and ran past its bound under load; the landed check reads the manifest with
    Julia's Base alone, 0.2 to 0.4 s cold.
  - A Codex row's work state belongs to the root turn that set it (CODEX-TURN-OWNERSHIP-LIMITS). The small form the
    measurement of the evening allowed: the first commit 14 minutes after its brief; one review, six regressions
    and one failed rule, each narrow; a second commit 16 minutes after its brief that answered all six, the main one
    by refusing an event only when its turn is provably older (the measured turn ids are time-ordered); no further
    round. The gate's sleep scan refused the new test's lock holder, a tests-only fix.
  - The gate's computer. After the shared home moved at 22:30, that computer's NFS client asked the home server to
    test a state id about 4,000 times a second (18.3 million calls in one 76-minute gate) and work that opened files
    on the home waited: a build of three small crates took 151 s for 9 s of processor time, and the processors sat 96
    to 97% idle through a gate that took 77 minutes where it takes 14 and failed at two real-Julia tests' bounds and
    one build check's. Two such gates were run before the cause was measured (the client's per-operation counters,
    read before and after a run); the first reading, load, was wrong, and one claim made on the way, that a Julia
    was being installed mid-run, was a test fixture's text. A second computer could not host the gate
    (GATE-NEEDS-A-DISK-TMP). The lab's administrator cleared the client's state on the server at 07:21 and the same
    commit's whole gate passed in 219 s. From the first slow gate's start to the passing one: 5 hours, none of it a
    fault of the commits.
  - The Chat drawer's title says `workspace:channel` (asked by the maintainer at 10:40). One builder, 57 product
    lines in about 5 minutes of work; one review, no regression and one failed rule (the short name was lost when the
    workspace's service restarted); a fix of 30 product lines, which took 96 minutes by the clock because the builder
    sat about 70 minutes with no entry in its transcript before it went on, and the maintaining session waited
    without looking.
  - Set aside: a plan for PTY-INPUT-MARK, raised by the lab's coordinating session and not asked for by the
    maintainer, on which a planner, a reviewer and a decision page were spent overnight before he parked it for
    0.7.5 or later. An item another session raises is now put to him in one line before any agent is spent on it.
- Landings of the afternoon of 2026-11-23. Ten commits reached `main` together at 15:17 on the maintainer's word:
  the Chat title and the morning's records (recorded above), and the three below. Each was gated on the gate's
  computer in about 4 minutes a run.
  - The bytes-level reader opens only a regular file and reads to its cap (FILES-BYTES-READER-READS-WHOLE, a fix
    decided when the entry was written). One builder, 29 product lines, the commit 8 minutes after it was asked;
    read by the maintaining session, no review agent; one gate.
  - The PDF plugin answers a page's words and their boxes: the first of seven landings toward selecting text on a
    PDF page (the maintainer's ask of 2026-11-19), from a written plan that measured the text tool first (10 to 70
    ms a page on Linux). 63 product lines in the plugin alone; read by the maintaining session; one gate. The hosted
    run after the merge is the first run of the text tool from Julia's copy on macOS and Windows.
  - A drawing on a PDF page reaches the session's agent (DRAW-ON-PDF-PAGES; his asks of 2026-11-11 and
    2026-11-19). One builder from a brief and its own plan; six commits, 13:36 to 15:04.
    - The first commit, 123 product lines over the wire, the window, the files service and the agents' share, was
      read at once by two reviewers, one of each kind. Both said to fix first. Between them: stale text left
      shared when a daemon will not take a drawing, a kernel asked to read a file that is no PDF before the
      refusal, a fallback that could read the file as the picture, three missing tests, an update message that
      was true only of an older daemon, and records.
    - Round 1 (71 product lines, 39 minutes after the first commit) gave the hello a word for drawing on pages and
      made a drawing never sent clear what the session shared before it. Its gate failed once, on the scoped
      gate's list of test files that read outside their crate: a new fixture compiles the logo in. One line.
    - Rounds 2 and 3 (26 and 42 product lines, 22 and 14 minutes) each answered a second reading that had found
      one more sequence in which the window's record of what it shares went wrong: a second clear, then a refused
      text remembered as if the daemon still held it. Round 3 was asked for the model in place of a patch, and
      got it: what the daemon holds for the session from this window, and the share that was refused, compared
      once, with a table test of fourteen sequences.
    - A fourth reading confirmed the model and found more sequences, in rarer states (two windows on one session;
      a publish that fails). The maintaining session then decided the round, where it had passed three lists on:
      three changes of 15 product lines (a refusal ends with the view's change; an answer that does not say what
      the session holds leaves the record as it was, so a hide sends one clear and never none; the table's
      stand-in daemon made faithful), and the class that is older than this work recorded with its fix as a
      landing of its own (CLEAR-REMOVES-ANOTHER-WINDOWS-SHARE: the daemon's clear removes a share whoever set
      it). It read that round itself; no fifth reading was asked.
    - What it cost and showed: 88 minutes from the first commit to the last, of which the first commit's building
      was the small part; five gates. Each reading of the share's state after the first was aimed at the last fix
      and found the next sequence beside it; the reading that ended it was the one asked to check every reply
      against the daemon's own code, and the round that ended it was decided by a sort, not by a list. No person
      has drawn on a page, and nothing ran with the real plugin through a window.
- Selecting text on a PDF page, landings 2 to 5 of its plan: nine commits, 13:49 to 16:28 on 2026-11-23, in a push
    of their own after the ten above, built by one builder of the cheaper kind from the written plan and one brief
    a step. A person can drag over a page, see the words marked and copy them; the agent does not see the
    selection until the plan's last two landings.
    - Landings 2 and 3 (the daemon forwards a words request and answers words or a refusal, never the picture or
      the file; the window's network side asks only a daemon that says it serves them): 141 and 99 product lines.
      Two reviews, no regression; nine fixes in 55 lines (the plugin keeps to the decoder's bounds; the decoder
      refuses control characters, a positional document and a missing field; each exit by its code). A second
      reading found four more (a repeated field accepted, a test's stand-in kernel registered for the whole
      process, a logged reason with no test), fixed in 16 lines after the branch was restacked on the drawing.
    - Landing 4 (the window's pure owner of a page's words): 78 and 29 product lines, read by the maintaining
      session; a third reading of the whole found three small faults in it (a tie at a tiny aspect, a line read
      right to left with no band, a test with a subscriber of its own), fixed in 15 lines.
    - Landing 5 (the press, the drag, the marks, copy): about 173 product lines, past its stop line of 160. Both
      reviews found that the copy chord never copied on a PDF: the page is in the image context, where the chord
      is the region capture, and the builder's test had called the copy function itself. With it: a drag released
      before the words arrived was lost, a reply was matched by its page alone, presses reached the page through
      boxes drawn over it, and the notice for a page with no words claimed a scan. Round 1, eleven items, 118
      product lines added and 62 removed; a second reading found two regressions in it (a PDF's refusal shown on
      the next file, since the request's number had replaced the check of the page shown, and a changed order of
      the key catalog) and five smaller faults; round 2, about 55 lines. A third reading, asked only for
      regressions and unfixed items, found none. Recorded and not built:
      PREVIEW-PRESS-REACHES-UNDER-THE-REPLY-DIALOG, PDF-WORDS-REQUEST-WITHOUT-REPLY-WAITS and
      FILES-SIZE-GATE-PDF-BY-EXTENSION.
    - What it showed: the hosted run after the first landing read a page's words from Julia's copy of the tools on
      Ubuntu, macOS and Windows, which the plan had left unmeasured; a test that calls the function a key should
      reach proves nothing about the key; and a reading asked for regressions alone ended a lane that readings
      asked for everything had each kept open. Nothing ran in a real window or through a real clipboard.
- Channel mail marks the user's own post, 2026-11-24: two commits, asked at 11:10 and built by 14:04, by one builder
    of the cheaper kind from a brief. The maintainer asked that a session can tell a post by the owner of its
    sessions from another member's, with no Slack id or name in a session's rules; the hub already asked Slack
    whose user token it holds at each start and kept nothing of the answer.
    - The mark alone was built in 13 minutes (about 49 product lines) and its first reading stopped it: the mark
      is words in an inbox, a poll printed a message's later lines raw, and the filing op took any sender, so any
      session could make a poll print the marked form. Before the mark no text in an inbox carried the person's
      authority, so none of that had mattered. The answer is a commit of its own, before the mark: a client files
      only under a valid name, and a poll prints every later line of a message behind a fixed prefix (50 product
      lines in the end).
    - Round 2 (33 minutes) answered a second reading: a handle the op had accepted was refused by the new check,
      the second way a send reaches an inbox skipped it, the skills and the manual disagreed on what a marked post
      may direct, and a new test would have reached the real comm folder had its check been removed. The round
      also added a rule nobody had asked for in that form (a text beginning with a bracket starts on a line of
      its own), which the third reading showed could be passed by an invisible character and moved ordinary
      tagged mail off its sender's line.
    - Round 3 (27 minutes) deleted that rule and the substitution beside it, and stated the one that holds: the
      sender in a start line is true, and whatever follows it on that line is that sender's text. The
      maintaining session wrote the skills' sentences itself after two rounds had left them reading two ways, and
      read the round; no fourth reading was asked. The mark's commit is about 47 product lines added.
    - What it cost and showed: 2 hours 54 minutes from the ask to the last commit, three readings of about 15
      minutes each, three gates and one more for a red in a suite the change does not touch
      (HEARTBEAT-CTX-WAIT-CLEANUP-UNDER-LOAD). The first build was a twelfth of the time. A mark that carries a
      person's authority is a change to everything that can print text where the mark is read, and the brief had
      not asked who else can write there; and a fix round's own additions were where the next reading found its
      faults, twice. Nothing ran on a live hub: no marked mail has been filed.
- A session deletes a message its project's Slack app posted, 2026-11-24: one commit, asked at 13:12 and built by
    14:38, by one builder of the cheaper kind from a brief, beside the landing above and then restacked on it.
    - The first build took 16 minutes and came to 166 product lines without comments, past its stop line of 130:
      the message's delete and, with it, the files the message shared. It was split in two for its reading.
    - The first reading stopped the files half on two faults: Slack's file delete removes a file everywhere it is
      shared, so a figure forwarded to another channel would have gone there too, and a message the daemon could
      not read back was reported deleted with no word of its files. The maintaining session dropped that half
      from the landing, where a repair would have added calls and premises nothing here can prove
      (CHAT-DELETE-FILES-STAY). The same reading asked that a delete be refused once its service has begun to
      stop, and that the records say the check of who asks is attribution, not a boundary.
    - A second reading, of the one commit that remained, found no way for a delete to reach a channel other than
      the asking session's own and three faults of words: five records said as a fact what Slack does with a
      deleted message's file, which nobody has measured, four places said in four ways which posts may be
      deleted, and one new line had no test. A third round answered them in 147 changed lines, nearly all words;
      the maintaining session read it and asked no third reading. 161 product lines without comments in the end.
    - What it cost and showed: 86 minutes from the ask to the last commit, two readings, one gate. A half that
      cannot be undone and rests on an unmeasured call was cheaper to leave out than to repair; and every claim
      about Slack in it is from Slack's documentation, so its checks on a live hub are owed before a release
      (CHAT-DELETE-UNMEASURED).
- A session unpairs a project's Slack channel, 2026-11-24: two commits, the first landing of a written plan of
    three by which a session pairs a project folder with a Slack channel (asked at 11:31, planned by 12:05, built
    from 14:25 to 15:39 by one builder of the cheaper kind, on top of the two landings above).
    - The plan closed the question of who may pair what before any code: any session may change the folder of any
      session of its own daemon, the asker named and logged, and only in the two ways that cannot quietly undo
      another project's setup, pairing a folder that has no channel with a channel no mapping holds, and
      unpairing; moving a paired folder and taking a missing folder's channel stay refused for a session.
    - The first build was one commit of 208 product lines without comments where the plan had said about 110 (the
      daemon's part 104 where it had said 40). It was split for its reading: the window's pairing moved into one
      core with a log line that says who paired (56 lines), and the wire op, the handler, the verb and the skill
      (105 after the split and the round).
    - One reading found no regression and nothing a window or the hub's files can observe changed by the first
      commit, and five small faults: log lines printed a client's text as given (the delete's log line on main
      too), three rules had no test that failed without them, three of the verb's refusals described a pairing,
      and a count in the wire's contract was stale. One round answered them; the maintaining session read it and
      asked no second reading. A simplification the reading offered (the edit handing back the mapping it
      dropped, which deletes a second parse under the setup lock) was not taken: it added lines.
    - What it cost and showed: 74 minutes from the brief to the last commit, one reading, two gates; the plan's
      estimate of the daemon's lines was off by more than two, which a plan that names its functions did not
      prevent. Nothing ran on a live hub. Beside it, a hosted job failed once in its own setup and passed at its
      second run (HOSTED-RENDERER-CHECK-SILENT-ONCE).
- A session pairs a project with a Slack channel, by its id or its name, and a window shows it within a minute,
    2026-11-24: three commits, the second and third landings of the same plan, built from 15:50 to 17:12 by the
    same builder.
    - Pairing came as one build of 159 product lines, past its line of 150, and the builder split it itself:
      pairing by the channel's id, with the dry run of the edit before any join in Slack, and pairing by its
      name. Its tests were written with the code and shown red by breaking each line afterwards.
    - One reading found no regression and no way for a session to make a pairing the plan refuses, and six
      faults: a pairing that had been written could be answered as failed, because the reply came from a second
      read; a refusal could print that a folder was already paired with nothing; two rules had no test that
      failed without them; a name typed in capitals was read as an id; and a workspace id that is not connected
      was worded as the chat not running. One round answered them, and made the reply from what the edit wrote,
      which deleted the second read. Because that round changed code the window's own pairing shares, a second
      reading was asked for regressions alone. It found none, and one sentence the round had added that named
      the wrong channel (a refusal after a join said the app was now in the project's own channel); the
      maintaining session corrected that line and its test row in a commit of its own.
    - The window's part is one product line, with a test written first and seen red: a project with no channel
      is asked for again each minute, since no watch tells a window that a session paired it.
    - What it cost and showed: 82 minutes from the brief to the last commit of the round. The id commit ended at
      178 product lines added, the largest of the day, most of it words and refusals. Nothing ran on a live hub
      or against Slack: a session's pairing is checked on the first candidate that carries it.
- The first 0.7.4 candidate, and what its first day of use found, 2026-11-24 and 25: v0.7.4-rc.1 was cut from
    `main` on the maintainer's word once the whole local gate had passed at the commit before the release's, its
    release workflow's builds, smokes and install smokes passed, and it was installed by archive on the hub that
    evening and, the next morning, by its own session on one window computer.
    - The comm matrix ran after the hub's install, not before the cut as the release procedure asks of a
      candidate with a messaging change: six of six between the hub on the candidate and a window computer on
      0.7.3.
    - Seen working in use: a post by the owner's Slack account filed with its mark, and a multi-line mail printed
      behind the continuation prefix; a session's deletes of its own posts (19 deleted, 11 already gone) and a
      session's pairing of a project with a channel, after a first try refused for a name the Slack app could
      not see; and, by the maintainer at the window computer, a page of large tables arriving at once on a
      return, a previewed file replaced while shown and while its session was off screen, a new session first in
      the strip and a session typed into moving up, a drawing on a PDF page that reached the session with its
      file and page, and text on a PDF page copied through a real clipboard.
    - Found by that use, each an item for the next candidate: a post that shares a file cannot be deleted
      (CHAT-DELETE-CANNOT-REACH-A-FILE-POST); a post that ended unknown had not posted, and a session cannot
      read back whether it did (CHAT-POST-UNKNOWN-NOT-READ-BACK); a Codex session started before the update is
      not woken by mail and nothing restarts its agent (CODEX-ROWS-BEFORE-AN-UPDATE-NOT-WOKEN); a session's
      pairing command was stopped by its agent's own permission classifier until the person approved it
      (CHAT-PAIR-STOPPED-BY-CLASSIFIER); and a PDF copy splits a heading and spaces out subscripts
      (PDF-COPY-SPLITS-HEADINGS-AND-SUBSCRIPTS). Two asks came of it the same morning, the two landings below.
- A session lists the Slack workspaces and channels it could pair a project with, 2026-11-25: one commit, asked
    by the maintainer at 10:03 after the refused pairing above, built by 10:25 by one builder of the cheaper
    kind, three readings, gated at 11:08.
    - The first reading found no regression and two faults that mattered. The brief had said a listing with no
      workspace named is of the asking project's own workspace, where a pairing with none named goes to the
      default, so a session that listed and then paired by name could pair a channel of the same name in another
      workspace and be told it had succeeded; and the mark for a channel a mapping holds was not the rule a
      pairing refuses by. One round made both one rule each, in one place.
    - The second reading found a test that passed on the old code, and that a settings file that cannot be read
      failed a listing only after Slack's whole list had been read. The third found nothing to fix.
    - What it cost and showed: 65 minutes from the ask to the gate, 119 product lines and then 32 in two rounds.
      The fault that mattered most was the brief's own. Nothing ran against Slack (CHAT-LIST-UNMEASURED); what
      the readings left is CHAT-LIST-LIMITS.
- The Chat drawer's channel list as a tree of workspaces, 2026-11-25: three commits, the three landings of a
    written plan, asked by the maintainer at 09:47 (that choosing a Slack workspace and channel look and work
    like the window's file and session navigation), planned by 10:16, built by one builder of the cheaper kind,
    the last gated at 12:22.
    - The plan found the nav pane's own tree type and row formatter usable as they were, kept the list in the
      Chat drawer (the nav pane has no place for the words above the list, and a full-height drawer covers it),
      and left the wire unchanged. Its three questions were taken as it recommended, the maintainer told of
      each: a tree that opens in place, in the drawer, the filter over the open workspaces.
    - The first landing (the rows drawn as the nav's, 97 product lines) took three readings: a branch with no
      test, then the cursor kept on the Connect row where no person had put it, then one operator with no test.
      The second (each workspace's list kept, a pair's words read against its own workspace, 55 lines) took
      two.
    - The third (workspaces as rows that open) came to 179 product lines added and 139 removed where the plan
      had said about 120. The builder stopped and offered a split; the maintaining session kept it whole,
      because the first half would have landed a list without the words the paged list had for an empty list,
      no match, a cut list and a missing channel. A reviewer who had read none of the earlier rounds found one
      regression and one fault, both on a computer running an older release, whose one list is kept under no
      workspace, and a test that had silently stopped reaching a second workspace. One round answered them.
    - What it cost and showed: 2 hours 35 minutes from the ask to the last gate, seven readings over three
      landings. The reader new to the change found what the reader of five rounds had not. Nothing of it has
      been seen in a window (CHAT-PICKER-TREE-NOT-SEEN).
- Why a post ended unknown, in the daemon's log, 2026-11-25: the first of three landings of a written plan (a session
    reads its channel back, a file post can be found and deleted, and an unknown post says why).
    - Every `Unknown` of a post, a file share and a delete now carries a fixed code for why (the HTTP core's code,
      `http_<status>`, `not_json`, `no_ok`, Slack's transient code, `unknown_error`, `no_ts`, `no_file_id`), never
      Slack's text, and the daemon logs one `warn` line for each post or file post that ended unknown, with the step
      and the code; the delete's line gains the code. The wire is unchanged.
    - 69 product lines added and 27 changed or removed, 61 test lines. A file share's echoed error text, which a test already fed it, now reads
      `unknown_error` and is shown by that test to reach no caller.
- Three chat words, 2026-11-25: the second landing of the plan for a session's read of its channel, found unclear by a
    session operating the pairing verbs.
    - A pairing of the session's own project says `this project's session`, an unpairing of a channel that delivered says its
      posts no longer reach the session as mail, and a chat mail's first line names its channel by name when the daemon's
      name cache holds it, with no call at filing time. The wire is unchanged.
    - The mail's worst case in the poll test now carries a name at its bound.
- A session's read of its channel, the lines and payloads, 2026-11-25: the third landing of the same plan, pure
    preparation that nothing calls yet.
    - `mail::read_lines` builds one line a message of a scan page, oldest first, with every field of channel text
      passing the mail body's one escape and the words made one run of single spaces, and lists a message Slack lists
      with replies and the chat does not show (a deleted parent) as one `not-shown` line; wire gains `ChatReadReq` and
      `ChatReadRes` with their bounds, and no op.
    - The tests were mutated once: without the whitespace collapse two fail, and with a file id cut at 64 instead of
      32 the worst line passes 4096 bytes and its test fails.
- A session's read of its channel, the op and the verb, 2026-11-25: the fourth landing of the same plan.
    - The daemon's `chat.read` admits a read as a delete is admitted (the row's current mapping, the row's bound handle) and
      makes one scan of the channel or thread; `sot-fe chat read` sends it after one resolve and prints the daemon's lines
      as one line each, then where older messages begin. The exit-3 words of a post now name the read, the skills and the
      manual say how to read the channel back and that a file post is found by its id, and two defects close.
    - The fake Slack's live fixture gained a lever for a share that names no time, and a delete's answer.
- A file post's time, 2026-11-25: the fifth landing of the same plan. A share Slack acknowledged with no message time
    now frees its transfer permit and makes one `files.info` read of the file; a time in a thread that is the thread's own
    or names another thread is never taken, from either answer. The verb prints a second line that says how to find the
    time with the read when neither names it, and waits 145 s. Whether a bot token's `files.info` lists the share, and how
    soon, are unmeasured (CHAT-READ-UNMEASURED).
- How those five landings went, 2026-11-25: planned from 15:13 to 15:30 and again by 15:36, when two facts from a
    session's test of the Slack commands that afternoon were added (a file post that printed its time, and the three
    words); built by one builder of the cheaper kind by 16:39; two readings; gated at 17:42.
    - The plan was revised in place while the builder was already reading it, so the builder first built three of
      the five from the earlier text and was sent back for the other two. A plan that changes after its builder
      starts is sent to the builder at once, or not changed.
    - The first reading found no regression and one fault that mattered: a member's name or a file's name holding a
      bar put the line's one separating bar inside its quotes, so words a member chose could read as the message's
      text. It also found the records saying a thread's read lists nothing twice, where its first message heads
      every page. One round answered both; the second reading found each of the five commits true of its own code.
    - What it cost and showed: 2 hours 29 minutes from the plan's start to the gate, 66 minutes of it building and
      45 reading. Nothing ran against Slack (CHAT-READ-UNMEASURED).
- A PDF selection's text keeps a heading on one line and a subscript on its letter, 2026-11-25: one commit, from the
    maintainer's copy on the first 0.7.4 candidate that morning. Diagnosed with its diff from 15:13 to 15:36, two
    readings, gated at 16:14.
    - The diagnosis found that the window joins the PDF tool's lines and words and groups nothing itself: the tool
      gives a heading's number and its title as two lines, and a subscript as a word of its own. A rule on the
      boxes alone joined 39 pairs of lines across the columns of a generated two-column page, so only a lone number
      is joined to the line beside it.
    - The first reading found a regression: the rule for touching words measured across the page only, so a line
      set sideways lost every space, where the candidate had copied it right. It also found a lone number joined to
      a line far to its right. One round measured along the direction the words are apart in and bounded the join
      at four of the number's heights; the second reading found no regression on any page it tried.
    - What it cost and showed: 61 minutes from the diagnosis's start to the gate, 62 product lines. The reader's
      own pages (a sideways axis label, a two-column page) found what the sample page could not. No person has
      copied with it.
- Two pairing tests fill the name cache they read, 2026-11-25: one commit, tests only. A hosted run of the commit
    above, which changed no chat code, failed one test of the daemon's chat setup once: a refusal named a channel
    by its id alone. Diagnosed from 17:17 to 17:43, gated at 17:47.
    - A pairing restarts the workspace's service with an empty cache of names, and the start's lookup fills it on a
      task of its own that nothing orders before the next request; two tests assumed it had finished. With the
      lookup held back each failed 20 runs of 20, and none of 20 once the test fills the cache itself. The product
      matches its contract (the cached name, the id until then).
- A Codex session mail does not wake is marked, and one command starts its agent again, 2026-11-25: four commits,
    the four landings of a written plan, from what sessions saw on the hub after it moved to the first 0.7.4
    candidate (CODEX-ROWS-BEFORE-AN-UPDATE-NOT-WOKEN). Planned from 15:13 to 15:37, built by one builder of the
    cheaper kind by 16:31, three readings, gated at 18:31, the last reading at 18:49.
    - The plan found no safe way to wake such a session without a person: typing into Codex can land on a paste
      that reads as empty, a conversation the session never named would be a guess, and a restart by the daemon
      would end the person's conversation unasked. So the session is marked in the window's Sessions list and in
      `sotd status`, and `sot-fe restart <session>` starts its agent again in a new conversation. Its three
      questions were taken as it recommended, the maintainer told of each: a send says nothing new, a restart
      starts a new conversation, the daemon restarts nothing by itself.
    - The first reading found no regression and that the change promised more than it does: the words said a
      restart makes mail wake the session, which holds only where the computer's install starts Codex with its
      hooks; any Ready Codex session could be restarted, marked or not; a registry that could not be read was taken
      as no turn running; and a session could restart itself by its name. One round refused each (a session not
      marked, a registry not readable, the asker's own session by any name) and rewrote the words.
    - The second reading found one sentence of the records false (that the daemon keeps no time of an agent's
      start; it keeps it and does not compare it with the clock). The third read the joins with the five chat
      landings, which had reached `main` meanwhile, and found nothing lost.
    - What it cost and showed: 3 hours 36 minutes from the plan's start to the last reading, 46 minutes of it
      building and 77 reading, 261 product lines in the first build. The faults were in what the change claimed and
      whom it could end, not in what its tests ran. Proved against a stand-in Codex only: no live session has been
      restarted or then woken (CODEX-WAKE-QUEUE-LIVE).
- More seen of the first 0.7.4 candidate that afternoon, 2026-11-25, on the maintainer's ask to a session paired
    with a throwaway channel: a text post and a reply in its thread, a file post whose answer named its time, the
    first unpairing by a session and a pairing again, a post by the maintainer reaching that session as mail marked
    as its user's own and waking it, and three deletes on his word (the session's own post with a reply under it,
    its own file post, and a message he had typed, refused). The session's notes on three words became a landing
    above. A second Codex session that had run through the update was not woken, as the first; no Codex session
    started after the update exists on that hub, so the wake itself is still unseen. The system's voice typing
    key, tried at a window on Windows, found no text box (WINDOW-TAKES-NO-OS-TEXT-INPUT).
- The second 0.7.4 candidate, 2026-11-25 and 26: cut at 19:01 on the maintainer's word of that afternoon, after
    the whole local gate at the commit before the release's; the release workflow's jobs were green at 19:22. No
    install was made that evening, since a hub install restarts its daemon and takes the maintainer's word. He gave
    it the next morning at 09:13: the hub was installed by archive from 09:14 to 09:15, with 36 sessions before and
    after, the window computer he uses by its own session at 09:19, and the comm matrix passed between the two at
    09:21, six lines of six.
    - What a session then did on the hub in the quarter hour after, as a user: listed the workspaces and the channels;
      read its own channel, which was refused every time, and one thread of it, which worked; restarted its own
      Codex builder session with `sot-fe restart` and mailed it, and the mail began a turn there, its answer
      filed nine seconds after the mail, the first wake of a live Codex session (CODEX-WAKE-QUEUE-LIVE); posted two
      small files, which printed their times, and read them back listed as an app's. The maintainer reported at
      09:23 that the Chat drawer's tree works, and asked for the rest to be tried, a third candidate with the fix,
      and a list of the tests only he can do.
    - The lesson of the two faults is one: each rested on a premise about Slack that the contract already
      named as unmeasured or that no one had thought to name, and the fake Slack answered as the code hoped. A
      second session that holds a harness against live Slack measured each in a few minutes, by reads only, once
      it was asked: the first candidate that carries a new Slack call should have its calls measured before the
      cut, not found by the first use after it.
- A session's read of its channel reaches Slack, and a refused read says why, 2026-11-26: two commits
    (CHAT-READ-REFUSED-AT-ZERO-OLDEST). Seen at 09:17; the cause measured by 09:23 (Slack's history refuses a zero
    lower bound written with its fraction digits and accepts it written any other way, and its replies accept
    it); built by one builder of the cheaper kind from 09:25 to 09:34; read from 09:35 to 10:11; the reading's
    findings folded in by 10:16; gated with the change below from 10:17 to 10:21 and on `main` at 10:22.
    - The reading found no regression and nothing to change in the code: it went through every path that could
      send the refused bound and found one left, a history request with a lower bound a client supplies, which no
      client of ours sends. Its two blockers were in the records. One note said a hub's zero floor stops every
      pass, where only a channel whose own floor comes out zero is stopped. The other was the session's fault:
      its brief had told the builder to shorten the list of live checks the read still owes. One test was added
      to pin the fake's refusal, which nothing had pinned.
    - 65 minutes from the fault to `main`: 6 finding the cause, 9 building, 36 reading, 4 folding, 4 in the gate,
      the rest between steps.
- A session's own file post reads back as the session's, 2026-11-26: one commit (CHAT-OWN-SHARE-READS-AS-APP).
    Seen at 09:27; the cause measured by 09:35 (Slack lists a share the app makes with no subtype, where the chat
    read the session's label only under one); built by a second builder of the cheaper kind from 09:37 to 09:45,
    on top of the change above; read from 09:46 to 10:01; folded in by 10:04; gated and landed with it.
    - The reading found no regression, and that the change can make nothing mail and stop nothing being mail. Its
      one blocker: two of the three conditions of the new rule had no test, and each could be deleted with every
      suite green. Two assertions were added, each shown red with its condition removed. Its limits went into the
      entry: the live event's shape is unmeasured as history's was, and a window that held older pages before its
      daemon was replaced shows those file posts as before.
    - 55 minutes from the fault to `main`: 8 finding the cause, 8 building, 15 reading, 3 folding, the rest
      waiting for the change beneath it and in the gate.
- The third 0.7.4 candidate, 2026-11-26: the whole local gate passed at 10:31 and the cut followed at 10:32, on
    the maintainer's word of 09:23; the release workflow's jobs were green at 10:56; the hub was installed by
    archive from 10:56 to 10:58, with 35 sessions before and after, and at 10:58 a session's read of its own
    channel and of its two file posts showed both changes against real Slack. The window computer's session was
    not reachable after the hub's restart; the maintainer opened one there, it installed at 11:22, and the comm
    matrix passed at 11:23. From the first fault seen on the second candidate to the third running on both
    computers: 2 hours 5 minutes, 24 of them the release workflow and 24 waiting for a session to ask.
- Two keys go to the first and the last session of a computer's group, 2026-11-26: one commit
    (STRIP-END-KEYS-NOT-SEEN). Asked by the maintainer at 11:02; built by one builder of the cheaper kind from
    11:05 to 11:12; read from 11:13 to 11:30; folded in by 11:33; gated from 11:34 to 11:38 and on `main` at 11:39.
    - The builder met a standing test that refuses every default chord of Ctrl with Alt, written because AltGr
      arrives as both on Windows, and narrowed it to name these two arrow chords as its exceptions. The reading
      found the code correct and the narrowing safe (the windowing library drops both modifiers while AltGr is
      held, read in its source, not tried), and found what no one had asked: a default GNOME desktop binds both
      chords to its own workspaces, so there the keys never reach the window. The entry and the manual's key
      page now say so. One behavior changed in the fold: from a computer's base session the keys reach that
      computer's ends, where the first build did nothing.
    - 37 minutes from the ask to `main`: 7 building, 17 reading, 3 folding, 4 in the gate. The keys then waited
      for a candidate behind a larger change asked the same morning, which was the session's choice and wrong:
      a change a person asked for and can use at once should not wait in a candidate for one that is still being
      built.
- A session's delete of a post takes the post's own files with it, 2026-11-26: five commits, the five landings
    of a written plan (CHAT-DELETE-FILES-STAY). Asked by the maintainer at 09:54; what Slack does was asked of a
    session that holds a harness against it at 09:56 and came back at 10:57; planned from 11:00 to 11:21; built by
    one builder of the cheaper kind from 11:20 to 12:10, with a second set of measurements folded in by 12:22;
    read from 12:24 to 12:55; the reading's findings built from 12:56 to 13:07 and read again by 13:20.
    - The measurements decided the design: a deleted message leaves its file alive and shared nowhere, where
      nothing can find it again, and a deleted file leaves its message standing with a placeholder, so the files
      go first and the message last and a second ask finishes what a first left. The plan added that the daemon
      reads the message itself and checks it is the app's own before any file goes, since the files are deleted
      before Slack would refuse a person's message; that a reply is asked for with its thread's time; and a new
      op name, so that an older daemon asked by a newer command deletes nothing where it would have deleted the
      message alone.
    - The first reading stopped the delete at every call under every fault and found that a second ask always
      finished it and no order of failures orphaned a file. Its blockers: the manual and the skill said a file
      shared anywhere else stays, where a share the app cannot see is not known to it; nothing tested that a
      failed read of a file's facts stops the delete; two record sentences still said files are never deleted.
      It also found a file Slack lists twice for one message left behind and a share of an unknown kind deleted;
      both rules were rewritten. The second reading found the three code changes right.
    - What it cost and showed: 3 hours 26 minutes from the ask to the second reading, 61 of them waiting for the
      first measurement, 21 planning, 62 building and folding, 11 on the findings, 31 and 12 reading. About 1,050 product lines in the
      first build, a third of them the fake Slack. The maintainer asked at 12:29 why it had taken so long. The
      session's answer was that the size was its own doing: it asked a planner to settle every case of the
      entry and staffed the five landings it got back, without first offering him the small change (delete the
      message, then the app's own files it carried) beside the large one; and it waited an hour for the
      measurement where the plan could have begun with each unmeasured case refusing.
- The fourth 0.7.4 candidate, 2026-11-27: the session asked on 2026-11-26 at 12:29 whether to cut it; the whole
    local gate passed at `main`'s head at 13:36 that day, on its second run. The maintainer answered in the
    session's pane the next morning at about 09:25, the cut followed at 09:26, the release workflow's jobs were
    green at 09:52, and the hub was installed by archive from 09:53 to 09:54, with 35 sessions before and after.
    The window computer's session was asked at 09:54, while that computer was not up, and again at 13:05 after
    the maintainer said at 12:49 that it was; its window ran the candidate at 13:30 and the comm matrix passed at
    13:32. Four hours 6 minutes from the cut to both computers: 26 the release workflow, 2 the hub, and the rest
    waiting for the window computer and then for its session. At about 13:41 the maintainer reported that the two
    keys work and asked for the session's two test posts to be deleted; both were gone with their files by 13:42,
    the first run of the delete of files against real Slack. A few minutes later he copied a numbered heading
    and its paragraph from a PDF page at that window: the heading came as one line and each subscript on its
    letter, the change of 2026-11-25 seen by a person. The next day at 12:13 he asked whether the release was
    ready: the whole local gate passed at `main`'s head from 12:13 to 12:20, building cold, and the session
    listed what no one had seen on the candidate. He took the unsafe one first: the session posted a test file at
    12:19, he shared it into a direct message, the session's delete at 12:21 took the file, and he reported it
    gone from the direct message; he chose to keep the delete of files with that limit stated, as the manual and
    the skill state it. He then saw the window's mark on the Codex session that mail does not wake, and at 13:06
    posted in the session's channel: the mail reached the session the same second, named the channel and said
    the post was its user's own, and the delete he asked for in the session's pane at 13:08 was refused. At about
    13:12 he asked for the session's own delete checks and, if they passed, the cut of the release: four posts
    made and seven deletes asked from 13:12 to 13:13 (a reply without its thread's time, the same with it, a
    thread's first message twice, the reply left under it, a picture post twice), every answer as written.
    - The first run of the whole gate, at 13:00 on 2026-11-26, was red in two jobs the change could not touch:
      a Julia test that ran out its time and an install smoke. The gate host's disk was full, and the gate's own
      build cache held most of it, grown over weeks of gates with incremental builds on. The cache was deleted,
      the gate scripts now build with incremental compilation off, and free space on that host is read before a
      whole gate. A gate red in jobs its change cannot reach gets its host's disk looked at first.
    - Twenty-one hours from the question to the answer. At 07:04 on the day of the cut another session relayed
      that the maintainer had said yes in a chat channel; the session did not cut on it, by the rule that a
      relayed word does not cut a tag, and prepared everything short of the tag (the release clone at `main`'s
      head, the dry run) so that the cut took one command when the answer came in its pane.
- The 0.7.4 release's cut, 2026-11-28: the records of that day's checks were committed at 13:14 and the whole
    local gate passed on that commit from 13:15 to 13:21, building cold; it became `main`'s head and the cut
    followed at 13:23, ten minutes after the maintainer's word. The release workflow ended at 13:46 with one job
    red and no draft: the macOS install smoke that installs the release before and then updates it had failed
    inside that older installer, where Julia crashed as it exited (INSTALL-JULIA-EXIT-CRASH-FAILS-AN-INSTALL).
    The one job was run again at 13:47 and passed; the draft stood at 13:53, thirty minutes after the cut. The
    maintainer had asked at 13:27 for the hub and the window computer he uses to be moved to it: the hub was
    installed by archive from 13:54 to 13:55, with 33 sessions before and after, the window computer's session
    was asked at 13:53 and reported its install at 13:58, and the comm matrix passed at 13:58, six lines of
    six. Thirty-five minutes from the cut to both computers: 23 the release workflow's first run, 6 its second,
    2 the hub, and the window computer's install beside the hub's. The manual's page for the release was
    drafted during the workflow's run, read by a reviewer against the pages it links to, shown to the
    maintainer and landed on his yes at 14:25. He gave the word to publish at about 14:48, and the release was
    published at 14:49, 86 minutes after the cut; of the 51 minutes after both computers ran it, most were his
    reading of the page and other work.
    - The first watch of the workflow reported success for a red run, because its command ended in a pipe
      whose last step passed. A run's result is read from the run itself, never from the exit status of a
      command that watched it.
- The 0.7.5 release's cut, 2026-12-01, a fixes release with no candidate: the maintainer answered at about 09:56
    that it be prepared as a final. The record of what `main` held was committed at 09:58 and the whole local
    gate passed on that commit by 10:05; the release gate's hosted run and the release workflow without a tag,
    started at 09:59 on the last commit that changes product code, were both green when read at 11:26, and the
    question to cut was put then, with a decision page. The answer came at about 13:46; the cut was committed at
    13:47 and pushed at 13:48. The release workflow ended at 14:04, every job green, 17 minutes after the cut.
    The Linux archive took three minutes to download. The hub's install by archive ran from 14:09 to 14:10, 23
    minutes after the cut; the manual's section for the release was written during the workflow's run.
    - The installer's first run on the hub changed nothing and ended with a refusal, because a session there
      had an open REPL and a daemon of another version is restarted over one only when the run says so
      (`--restart-daemon`). The answer had named that end, so the second run carried the flag. A cut's recipe
      names the flag wherever the word to install has named the REPLs' end.
    - The publish, the same day: the maintainer asked that evening why the release was not published, was
      told that only the session's own order of steps held it (a window computer's install and the comm matrix
      first), and said to publish. The manual's section for the release, held on a side branch since the cut so
      that its date would be true, was pushed at 19:29, passed the scoped local gate at 19:36 and was on `main`
      at 19:37; the release was published in that minute, with the workflow's generated notes. The `stable`
      branch took that commit's tree by a merge commit pushed at 19:38. Its docs run waited seven minutes
      behind `main`'s, ran 90 seconds and ended at 19:47, and the site's stable page of what each release adds
      showed the release's section when read at 19:49, once the site had deployed. A release's manual section
      is written at the cut and kept off `main` until the word to publish, and a draft's installs and the
      matrix are asked for in the question to cut, so that nothing but the word stands between a green draft
      and its publish.
    - After the publish: a window computer's session reported at 19:49 that its install was pinned at 0.7.4,
      ran a plain install on the maintainer's word in its pane and reported the installer's pass and the pin
      gone at 20:33; the comm matrix between it and the hub ran at 20:35, six lines of six, in under 20 seconds.
- The 0.7.6 release's cut, 2026-12-08, a fixes release with no candidate: the maintainer said at 09:16 to cut it,
    having been told the steps (the whole local gate, the cut, the hub's install by archive with its daemon's
    restart and the end of open REPLs, a window computer's install and the comm matrix, the manual's section for
    his approval, the publish on his word). The whole local gate passed at 09:23 on the commit before the
    release's, the cut was pushed at 09:25, and the release workflow ran from 09:25 to 09:45, every job green.
    The manual's section was written and built during the run and kept on a side branch.
    - The hub's install by archive at 09:46 changed nothing and ended with the installer's refusal, because seven
      sessions there had open REPLs. The word to cut had named the end of open REPLs in general, and the session
      did not pass the flag that restarts over them (`--restart-daemon`), against the lesson of 0.7.5's cut, and
      asked again with the seven named. The answer came at about 11:00; the second run, with the flag, ended at
      11:03 and every session was there after it. A minute later each of three watched computers held one
      `nvidia-smi` of the hub's new monitor sampler. The 74 minutes between the two runs were the question's.
    - The publish: the maintainer said to publish at 11:38, before the window computer's install and the matrix,
      and the release was published that minute with the workflow's generated notes. The window computer's
      session had held its install, since an archive install pins and the maintainer had told it not to pin
      that computer; on his choice, after the publish, it ran a plain install, which stopped once for the one
      open REPL there and passed on his word in its pane, reported at 18:27. The comm matrix between it and
      the hub ran at 18:29, six lines of six.
    - The manual: on the maintainer's word at 18:52 its section for the release and the package page's records
      were on `main`, and the `stable` branch took that commit's tree by a merge commit pushed at 18:53. Its
      docs run ended at 19:00, green, but GitHub Pages failed to build the site from both new commits of the
      site's branch (`main`'s at 18:59 and `stable`'s at 19:00), saying only that the build failed; the content
      differed from the last good build only in the pages that changed. One rebuild of the same commit,
      requested through GitHub's API at 19:01, built in seconds, and the site's stable and dev pages showed
      the release's section when read at 19:03. A green docs run does not prove a deploy: the site is read
      after it, and a failed Pages build with nothing changed is built again once before anything else.
- The first two 0.7.7 candidates, 2026-12-14 and 17. The first, v0.7.7-rc.1, was cut and pushed at 20:48 on
    2026-12-14; its release workflow's run was green by 21:02, and the hub was installed by archive at 21:03. A
    window computer's session installed it, and the comm matrix between the two passed at 19:53 the next evening, six
    lines of six. No person's use of it was reported before the second.
    - The second candidate's cut: the maintainer said at about 20:58 on 2026-12-17 to cut it and install it, on the
      hub and then on two window computers. The first launch of the whole local gate was given a commit id typed
      from memory, which named no commit, and was stopped: the session's own miss, and the gate takes the id as git
      prints it. Its first run ended at 21:17, 107 of 108 jobs passed and one test red
      (CHAT-RETIREMENT-TEST-BOUND-UNDER-LOAD), with the gate's computer at a peak load of 78 from other jobs; the
      second run on the same commit passed at 21:25, in 426 seconds at a peak load of 44. The cut was pushed at
      21:26, and the release workflow ran from then to about 21:50, every job green, its builds 11 to 14.5 minutes.
    - The installs: the hub by archive at 21:55, its daemon restarted, 53 sessions listed before and after; the
      maintaining session's REPL answered after the restart with the value a variable had held since the first
      candidate, the first REPL seen to outlive a daemon restart on the hub. The two window computers' sessions
      installed by archive and reported the installer's pass at about 22:01 and 22:05. The comm matrix's first run
      failed four lines of six because the probe sessions it sends to had not been started on either computer, the
      session's own miss; with them started it passed with each computer, six lines of six, at 22:03 and 22:05.
      From the maintainer's word to the candidate on three computers: 67 minutes, of which the gate, with its failed
      run, took about 20 and the release workflow about 24.
    - Its first evening of use: the maintainer used it at a window and reported what the package page names (the
      example page's figures and video working in the preview pane, its math blank,
      PREVIEW-EXAMPLE-PAGE-MATH-BLANK; Escape not undoing the preview pane's fill of the window; the home page's key
      too hard to press).
- The home page's key and Escape from a page, 2026-12-17 and 18, two commits: one builder from a written brief, one
    reviewer, one round of fixes that was not reviewed again. The maintainer's choice of the key changed while the
    builder worked: first one key, then a doubt that it was free, then the rule (two keys, no function key, usable on
    a laptop with no mouse); the builder was told each time, and the first commit carries `Ctrl+h`.
    - The brief was written at 22:39 and the first commit made at 22:59; its scoped local gate was green at 23:08
      and its hosted Rust run green, 46 jobs of 46. The review came at 23:20 with no blocker, four findings to fix
      and ten notes: a rebound key brought the Escape fault back, since the page's view took Escape only as one
      action's chord; no test showed the home page keeping Escape; the test for clashing defaults compared spellings;
      and the manual was wrong about which Ctrl keys a terminal loses on a Mac.
    - The fix commit was made at 23:47, its scoped gate was green at 23:55 and its hosted run green at 00:12, 46 of
      46, and `main` took both commits by fast-forward that minute. From the brief to `main`: 93 minutes (the build
      20, the first gate and the review 21, the fixes 27, the second gate and the hosted run 25).
    - Left open: a held window key's repeats reach the terminal (HELD-WINDOW-CHORD-REPEATS-REACH-THE-TERMINAL), and
      the Windows desktop test of the keys is built and not run.
- The edit key, the outside-effect chords and typing sent to the agent pane, 2026-12-18, seven commits from three
    written briefs: two builders at once, one per brief, the second brief (the chords, asked by the maintainer minutes
    after the first) given to the edit key's builder; one reviewer for each branch; one round of fixes each, not
    reviewed again; then the two branches stacked and the records reconciled in one commit.
    - The maintainer asked at about 11:15. The briefs were written at 11:18, 11:19 and 11:22, and the first commits made
      at 11:23 (the edit key), 11:26 (the typing) and 11:29 (the chords).
    - The typing review came at 11:45 with one blocker (a page in the preview stopped every burst) and three findings to
      fix (a burst of real bindings read as a sentence, the keys sent as one write, the count kept across a session
      switch); the keys' review at 11:54, with no blocker and findings in the records, the daemon's and a plugin's
      words, and two actions that shared a default chord. The fixes were made from 12:00 to 12:05, and the stacked
      branch's reconciling commit at 12:14.
    - The scoped local gate on the stacked tip was green at 12:23 and its hosted Rust run green, every job, and `main`
      took the seven commits by fast-forward at 12:55. From the first brief to `main`: 97 minutes (the builds 5 to 11,
      the reviews 23, the fixes 20, the stacking and the gate 18, the wait for the hosted run 32).
    - An earlier hosted run on the typing branch alone had one red macOS job, in a test of the launch wrapper that the
      change does not touch (MAC-ICON-LOG-TEST-OPEN-WAIT-RACE).
- The resource lookup that reads the release junction's target, 2026-12-18, two commits: one builder from a written
    brief, one reviewer, one round of fixes that was not reviewed again; built while the key changes were in review,
    and stacked on them.
    - A session operating the product on a Windows computer reported at about 11:30 that a session's REPL never started
      there (RESOURCE-LOOKUP-FOLLOWED-THE-RELEASE-JUNCTION). The brief was written at 11:40 and the first commit made at
      11:50.
    - The review came at 12:12 with two blockers, both from its hosted run: the scoped gate's list of tests that read
      files outside their crate lacked the new test file, and four Windows tests failed, three comparing path text in
      two forms and one that cannot pass on a runner whose account is an administrator. The fixes were made at 12:22:
      the list, the paths compared in one form, the administrator's test kept to a run by hand, the lookup keeping the
      link's own path where it can be followed, and the lookup of the older `julia/current` link, which no installer
      makes, deleted.
    - The scoped local gate on the stacked tip was green at 12:31 and the fixed branch's hosted Rust run green, every
      job, and `main` took both commits by fast-forward at 13:08, after the hosted run and a refusal of connections by
      the code host for about four minutes. From the brief to `main`: 88 minutes (the build 10, the review 22, the
      fixes 10, the gate 9, the wait for the hosted run and the code host 37).
    - Left open: the Windows test of redirection trust has not run anywhere; it waits for a Windows computer that
      enforces it.
- The start's read of every inbox failing whole when a listed inbox is gone, 2026-12-18, one commit from a written
    brief: one builder, one reviewer, and one records commit for the review's findings, not reviewed again; stacked
    with the day's records commit.
    - The hosted Rust run of the resource lookup's branch, read at about 12:12, had one red Windows job, in a test of
      the chat's mail start that the lookup does not touch (INBOX-READ-SKIPPED-A-VANISHED-INBOX). The cause was read by
      13:08: the read skipped a listed inbox that was gone when it was read. The brief was written at 13:16 and the
      commit made at 13:32.
    - The hosted test, run 20 times on Linux with a pause forced in its restore's gap, passed every time before the
      change and after; the rule's own test, through a platform hold point, is red before the change and green after.
    - The review came at 13:39 with no blocker and two findings in the records (the contract did not say that an inbox
      absent at the listing is not read, and the entry of 2026-11-19 called the skip right), fixed in a records commit
      at 13:40.
    - The scoped local gate on the tip was green at 13:48 and the branch's hosted Rust run green, every job, and `main`
      took the three commits (the fix, the day's records, the records' fix) by fast-forward at 14:02. From the brief to
      `main`: 46 minutes (the build 16, the review 7, the records' fix 1, the gate 8, the wait for the hosted run 14).
- The hub's take of the link record of the protocol's draft revision 9, 2026-12-18, two commits from a written brief:
    one builder, one reviewer, one round of fixes that was not reviewed again, and a records commit.
    - A session building the shared workspace's pages asked at 14:19 for the hub's part of a record kind the draft
      revision 9 adds, a link between two nodes; the maintainer chose at about 15:30 to build it before the next
      candidate. The brief was written at 15:32 and the commit made at 15:39. The revision's done test passed with the
      crate's test client against a server built from the draft, which the builder ran on loopback.
    - The review came at 15:52 with one blocker (a session's read of a project listed only the links that start at it,
      so a parent project showed none of its parts) and three findings to fix (one refusal sentence for every revision,
      a test that could not see the link it named, and the check's lookup in the copy, which refused a state change to
      a link the server had taken and the copy did not yet hold, deleted), and a few added lines whose wording followed
      the specification's, reworded. The fixes were made at 16:00 and the records commit at 16:01.
    - The scoped local gate on the tip was green at 16:09 and the branch's hosted Rust run green, every job, and `main`
      took the three commits by fast-forward at 16:30. From the brief to `main`: 58 minutes (the build 7, the review
      13, the fixes 8, the records 1, the gate 8, the wait for the hosted run 21).
- The hub's read of the revision a server follows, the protocol's draft revision 10, 2026-12-19, two commits from a
    written brief: one builder, one reviewer, one round of fixes that was not reviewed again, and a records commit.
    - A session building the shared workspace's pages asked on 2026-12-18 at 18:01 for the hub's part of the draft
      revision 10, in which each read's answer says which revision the server follows; the maintainer chose on
      2026-12-19 to build it before the next candidate. The brief was done at 15:17 and the commit made at 15:27.
      The revision's done test passed with the crate's test client against a server built from the draft, which the
      builder ran on loopback.
    - The review came at 15:41 with no blocker and two findings to fix (a change of the server's revision alone marked
      the copy changed, so every start rewrote its file with the same bytes; the contract gave revision 9's presence
      change to revision 10 and named a renamed test), and three limits to state (no server yet sends a revision the
      filtering acts on, the start before the first read, a revision too large for a number). The fixes were made at
      15:45, with a test of the first seen red, and the records commit the same minute.
    - The scoped local gate on the tip was green at 15:52 and the branch's hosted Rust run green, every job, and `main`
      took the three commits by fast-forward at 16:10. From the brief to `main`: 53 minutes (the build 10, the review
      11, the fixes 3, the records 1, the gate 7, the wait for the hosted run 18, and 3 between steps; a first hosted
      run on the first commit was cancelled when the review's fixes changed the tip).
- The example page's math drawn by a library kept beside the page, 2026-12-20, three commits from a written brief and
    a records commit: one builder and no reviewer; the maintaining session read the diff.
    - The maintainer had reported on 2026-12-17, using 0.7.7-rc.2, that the example page's math is not rendered in the
      preview pane (PREVIEW-EXAMPLE-PAGE-MATH-BLANK): the page loaded its math library from an internet address, which
      a page in the pane never reaches. The brief was written at 07:40 and the commit made at 07:52: a copy of KaTeX
      beside the page, the page's text rewritten, the rule's test (red on the page as it was, naming the address), the
      gate's piece for it, and a helper test under a virtual display that finds KaTeX's output in the page.
    - The maintaining session read the diff and asked for two fixes, made at 07:55 and 07:59. The page writes its math
      with the project log's delimiters alone (the brief had asked both for those and for the dollar forms) and names
      no key and no behavior of the window in its text. And the test resolves a loaded file's name as text: it had
      joined the parts with the platform's separator and looked the result up in git's list of names, which would
      have failed on Windows. A picture of the page drawn by a headless browser from disk showed both formulas
      typeset. The records commit was made at 08:02.
    - The scoped local gate was green on the third commit at 08:06 and on the tip at 08:12, and the branch's hosted
      Rust run, started at 08:00 on the third commit, was green, all 46 jobs, at 08:23; `main` took the four commits
      by fast-forward at 08:24. From the brief to `main`: 44 minutes (the build 12, the fixes 7, the records 3, the
      wait for the hosted run 21, in which the gate ran twice, and 1 to land).
- The hub's copy holds a person's change from the server's answer on, 2026-12-20, three commits from a written brief
    and a records commit: one builder, one reviewer, two rounds of fixes that were not reviewed again; the maintaining
    session read the whole product diff.
    - A session that uses the shared workspace had reported on 2026-12-17 that between the server's answer to a
      change and the next read the hub's answers held the change nowhere
      (SHARED-ANSWERED-CHANGE-ABSENT-UNTIL-THE-NEXT-READ). The brief was written at 07:40 and the commit made at 07:44:
      what the server applied of a change stays in the outbox as an answered change, listed as waiting, until a read
      has brought it into the copy. The protocol's done test passed against a server built from its draft, which the
      builder ran on loopback.
    - The review came at 07:59 with no blocker and four cases in which an answered change was released wrongly (a
      whole answer with more to come; the marks replaced by a second read, the change then held with nothing to
      release it; a change and its revert, the wrong one of the two released; an answer recorded after the read that
      carried it, held until the next read), an entry a reader could not tell from an unsent one, and two rules no
      test held (an outbox file written before the change still opens; the copy is written before the change is
      dropped from the outbox). The fixes' brief asked first for one rule that would remove all four, release by the
      position a read reaches; the builder found that the protocol gives a read no position, and repaired each case,
      at 08:10.
    - The repair left a change that no record confirms held with nothing to release it. A second brief, at 08:14,
      gave the bound: such a change is released at the latest by the first complete read sent after its answer was
      recorded. The builder stopped at 08:15, as briefed, because the specification did not state what the bound
      rests on (a read is answered from the server's state at or after its receipt); the maintaining session chose
      at 08:16 to build it with the assumption stated, and the commit was made at 08:25. The specification's owner
      stated the rule in it the same morning.
    - The commits were moved onto `main` as the example page's landing had left it, at 08:27, the records commit was
      made at 08:28, and the notebook's commit (the next record) was stacked on them at 08:38. The scoped local gate
      was green on the records commit at 08:35 and on the tip at 08:46, and the branch's hosted Rust run, started at
      08:29, was green, all 46 jobs, at 08:50; `main` took the five commits by fast-forward at 08:50. From the brief
      to `main`: 70 minutes (the build 4, the review 15, the first fixes 11, the bound 15, the move and the records
      3, the wait for the hosted run 22), past the hour this page's standard gives a code change, by the two rounds
      of fixes.
- The second example notebook committed as the pinned Pluto saves it, 2026-12-20, one commit by the maintaining
    session, with no builder and no reviewer.
    - A session had found on 2026-12-18 that an open of an example notebook changes a tracked file when the notebook
      was committed as another Pluto saved it (EXAMPLE-NOTEBOOK-REWRITTEN-AT-OPEN); the first notebook was committed
      as the pinned Pluto saves it that day, and the second was not. At 08:33 the second was opened and saved by the
      pinned Pluto under Julia 1.13.0, outside the product, by a script that opens one notebook and shuts it down;
      its package cells came out the same as the first notebook's. One test in the Pluto folder holds an example
      notebook's version line to the pinned Pluto's, and failed on the notebook as it was. The folder's whole test
      file passed on Linux at 08:37 and the commit was made at 08:38.
    - It landed at 08:50, stacked on the shared workspace's fix, and `main`'s own run then passed its Pluto job on
      Linux, macOS and Windows. What is left is in the item: an open under another Julia rewrites the notebook's
      package cell.
- A held window chord's repeats stop at the window, 2026-12-20, one commit from a written brief and a records
    commit: one builder, one reviewer, two rounds of fixes that were not reviewed again; the maintaining session
    read the router's diff and joined the builder's three commits into one.
    - A reviewer operating the window had seen that a window chord held past the key repeat delay sends its repeats
      to the program in a pane (HELD-WINDOW-CHORD-REPEATS-REACH-THE-TERMINAL). The brief was written at 08:32 and
      the commit made at 08:44: the router ends a repeat of a window action that acts once, and a list on the action
      type says which actions repeat.
    - The review came at 09:10 with one blocker: a held page-turn key turned one page, since the page turns were
      missing from the list and no test checked the list. Its table of every action whose held behavior changed
      also showed the REPL's interrupt acting once (put back) and a save, the scale bar's toggle and a chat
      thread's open acting once (kept, and said in the contract), and its probe showed Escape held after it restored
      a maximized pane reaching the agent pane, as on the parent. The fixes were made at 09:22: the page turns and
      the interrupt repeat, one test pins the list and another holds every member through the router, and a repeat
      belongs to whoever took its press (one slot, replaced at every press).
    - A last round, made at 09:33, fixed in the Linux web view helper a chord told again as a new press when a held
      key moves the keyboard onto a page, which the builder had shown with a test
      (HELD-CHORD-TOLD-AGAIN-BY-THE-LINUX-HELPER), and settled by a fixture which actions pass their press on to the
      program (the agent pane's two copy chords with nothing selected). The first commit's message gave counts the
      review could not reproduce, so the three commits were joined into one, with the measured counts, on `main` as
      the records' landing had left it, at 09:35.
    - The scoped local gate was green on the tip at 09:41 and the branch's hosted Rust run, started at 09:36, was
      green, all 46 jobs, at 09:57; `main` took the two commits by fast-forward at 09:58. From the brief to `main`:
      86 minutes (the build 12, the review 26, the fixes 12, the last round 11, the move and the records 3, the wait
      for the hosted run 22), past the hour this page's standard gives a code change, by the review's blocker and
      the two rounds.
- Status says that no daemon answered, and a computer with no link to the hub says so, 2026-12-20, six commits from
    a written brief and a records commit: one builder, two reviewers (the second read the reworked design), a round
    of fixes after each that was not reviewed again.
    - A session operating the product had seen on 2026-12-18 that the hub's status reads a computer with no daemon
      as a hello that ended after 0 bytes (STATUS-NO-DAEMON-READS-AS-EOF), and that a computer whose link to the hub
      failed for days said so only in its daemon's log (HUB-LINK-FAILURE-TOLD-NOWHERE). The brief was written at
      08:33 and the first build was done at 08:46: the status row's words, and the link's state kept in a file that
      the computer's own status and the hub read.
    - The first review came at 09:03 with one blocker: a computer declared only as a window computer never printed
      its own link line, since the status asked only the computers that are declared to run a daemon. It also found
      the file left behind where the link is never started, the removal of the file at the link's return held by no
      test, and words that named the hub's daemon without saying whose it is. Its simpler design was taken in place
      of a repair: the state is held in memory and told as one added field of the daemon's answer to the version
      question, with no file. That field also gave the window its mark, which the brief had asked for only where it
      needed no new wire field and the first build had left out. The rework was committed at 09:15 and 09:36.
    - The second review came at 09:59 with no blocker and four things to fix: a link that is never started told
      nothing on its own computer; the end of a run of failures at the link's return was held only by a test of a
      pure function, so that deleting it passed every other test; a constant only a test read, with a comment that
      said the status reads it; and words saying nothing answered where an ssh server had answered and refused. The
      fixes were made at 10:11, with the session skill's words for a failed send and the skill hash list at 10:13.
    - The commits were moved onto `main` as the held chord's landing had left it and the records commit was made at
      10:18. The scoped local gate was green on the tip at 10:25, and the branch's hosted Rust run, started at
      10:19, was green, all 46 jobs, at 10:42; `main` took the seven commits by fast-forward and the push ended at
      10:46. From the brief to `main`: 133 minutes (the build 13, the first review 17, the rework 33, the second
      review 23, the fixes 14, the move and the records 5, the wait for the hosted run 24, the push and its checks
      4), more than twice the hour this page's standard gives a code change, by the first review's blocker, the
      change of design it led to and the second review.
- A Codex session at rest after an interrupted turn says that its mail waits, 2026-12-20, three commits: the fix
    from a written brief by a Codex session in a row of its own, five follow-ups by one builder after one review,
    and the records. The follow-ups were not reviewed again; the maintaining session read their diff.
    - The maintaining session saw the fault at 13:30, when mail it filed to a Codex session that sat after an
      interrupted turn started no turn (CODEX-MAIL-WAITS-AFTER-AN-INTERRUPT). A brief at 13:53 asked that Codex
      session for a measurement before any change; its answer came at 14:01: an isolated interactive Codex holds a
      queued message after an interrupt and starts it only when the next turn ends, with the places in Codex's
      source that say why, and a proposed rule. The brief for the fix was written at 14:02 and the commit made at
      14:23.
    - The scoped local gate on that commit was red at 14:32 on one chat counts test whose file the commit does not
      touch, on a gate computer other jobs had loaded (CHAT-COUNTS-TEST-BOUND-UNDER-LOAD); the branch's hosted
      Rust run, started at 14:28, was green, all 46 jobs, at 14:49.
    - The review came at 15:00 with no blocker: it drove the installed hook scripts through sixteen sequences and
      found the mark shown exactly when the rule says. It named two rules no test held (a matching Stop never sets
      the mark, which one mutant showed; the hook chain's case did not check the new fact), a second check of the
      agent kind to delete, a list that had stopped answering when its work-state read fails, a width test that
      left out the pane's prefix, and records that did not say how their numbers were known. The follow-ups were
      committed at 15:12 and the records at 15:13.
    - The scoped local gate was green on the tip at 15:20, and the tip's hosted Rust run, started at 15:14, was
      green, all 46 jobs, at 15:52; `main` took the three commits by fast-forward and the push ended at 15:55.
      From the fix's brief to `main`: 113 minutes (the build 21, the review 37, the follow-ups 12, the records 1,
      the wait for the hosted run 39, the push and its checks 3), past the hour this page's standard gives a code
      change, by the review and the second hosted run that the follow-ups needed.
- The faults found by reading the defects list and operating the window, 2026-12-20, ten commits: seven fixes by six
    builders from written briefs, three of them reviewed by fresh reviewers who built the window, and the records.
    - The maintainer asked at 16:35 and at 16:50 why the candidates put to him were not ready to become the release.
      The maintaining session had one agent read every open entry of the defects list (brief at 16:40, report at
      16:48: 366 open entries, 45 of them met by a person or a session, 18 of those faults) and another operate the
      built window under a virtual display with real key presses (brief at 16:47, report at 17:12: twelve things
      seen working and two seen wrong, the example page laid out at the window's width
      (PANE-PAGE-BUILT-AT-START-UP-SIZE) and `y` taken as text at the editor's discard question
      (QUESTION-LETTER-KEYS-WERE-TEXT)).
    - Four briefs went out at 16:52: the border row (CHAT-TITLE-COVERED-WHILE-THE-PANEL-HAS-THE-KEYS), the mark for
      mail no wake was typed for (WAKE-WITHHELD-BY-TEXT-IN-THE-BOX-UNSHOWN), the two topology faults
      (TOPOLOGY-APPLY-LISTS-ENABLED-TUNNELS, HOSTS-SYNC-TIMEOUT) and the socket folder with the matrix's reader
      (ROW-SOCKET-FOLDER-NOT-MADE, MATRIX-PREFLIGHT-SIGPIPE); two more at 17:13, for what the operated window had
      shown. The topology commits were made at 16:57 and 16:59, the socket folder's and the readers' from 17:15 to
      17:22, the question letters' at 17:24; those three builds were read by the maintaining session and had no
      reviewer.
    - Three reviews, each by a fresh reviewer who built the window. The border row's came at 17:48 with one
      blocker, that at full height the Chat panel's border still showed no step title at any ordinary width, the
      case the fault was reported in, and four failures of its rule, all from a row fitted in pieces by code that
      counted differently in each place; the rework fits the row once by one function (brief at 17:49, final commit
      at 19:05). The mark's came at 18:03 with two blockers; a simpler rule was taken in place of a repair, that the
      mark asks only whether unread mail has had no wake for two minutes and never why (brief at 18:04, commit at
      19:13). The page layout's had no blocker, and its items were one small commit (19:05).
    - The first assembly of the batch failed the whole local gate at 19:22 on two tests no builder had run: an
      integration test that still expected the old words of the sync's failure, and the platform's source scan,
      which rejected the shape of the mark's new test file. Each was corrected inside its own commit and the batch
      assembled again at 19:23; the whole local gate was green on that tip at 19:32 (120 jobs, 410 s).
    - The branch's hosted Rust run, started at 19:33, was green, all 46 jobs, at 20:15, and the release workflow's
      run on the branch without a tag was green at 20:03. A session operated the built window on the batch (brief
      at 19:16, report at 20:02): each of the seven fixes was seen working with real keys, the twelve things of the
      first run worked again, and two things were wrong, a cut title touching the frame on a border row, from this
      batch, and the selection jumping to the tree's root after a file is deleted, which is older; both go to the
      next landing. At 20:10 the maintaining session ran the dry run of `sotd topology apply` from a build of the
      batch on the hub: it named no change, where the installed candidate's named the three enabled tunnels.
    - `main` took the ten commits by fast-forward and the push ended at 20:17. From the first briefs to `main`: 205
      minutes (the first builds 32, the reviews and reworks 110, the first gate and its correction 9, the second
      gate 9, the wait for the hosted run 43, the push 2), past the hour this page's standard gives a code change:
      seven fixes were held in one batch, three of them went through a review and a rework, and the first assembly
      failed the gate.
- The border row's blank cell and the selection after a delete, 2026-12-20, six commits: two fixes and one more case
    by one builder from a written brief, a test's fix by the maintaining session, and the records. No reviewer: the
    maintaining session read the three builds and looked at the builder's pictures of the built window.
    - The brief was written at 20:08 for the two things the operated window had shown wrong
      (BORDER-TEXT-TOUCHED-THE-FRAME, DELETE-MOVED-THE-SELECTION-TO-THE-ROOT). The commits were made at 20:12 and
      20:22 and the builder's report came at 20:28, with pictures of each fix in the window under a virtual
      display. The maintaining session's read found one case the rule got wrong, a cursor inside a folder that
      loses its rows while it stays in the tree, which went to the folder's next sibling; that commit was made at
      20:35.
    - The commits were moved onto `main` and the records commit made at 20:36. The scoped local gate was green on
      that tip at 20:44. The branch's hosted Rust run, started at 20:38, ended red at 21:00, 44 jobs of 46, with two
      Linux jobs red in the same minute on tests the landing does not touch: the end-to-end test of the mark for
      mail that waits, added that afternoon, which took one look as inside its 800 ms bound
      (WAKE-MARK-TEST-LOOK-TAKEN-AS-INSIDE-THE-BOUND), and a lane client test that allows 4 s for a span that is
      2.5 s at best (LANE-CLIENT-SILENT-TEST-BOUND-ON-A-SLOW-RUNNER, a note, not changed).
    - The mark's test was fixed at 21:03 to read the clock, and run four ways by 21:06: as fixed, with its bound at
      1 ms so that every look comes late (the fixed test passed, the test as it was failed), and against a daemon
      made to mark at once (the fixed test failed). The records commit was made at 21:07. The scoped local gate was
      green on the new tip at 21:16, with the backend crate in its scope, and the tip's hosted Rust run, started at
      21:09, was green, all 46 jobs, at 21:30; `main` took the six commits by fast-forward and the push ended at
      21:31. From the brief to `main`: 83 minutes (the build 20, the read and the one more case 8, the move and the
      records 2, the first hosted run 22, reading it and the test's fix 9, the second gate and hosted run 21, the
      push 1), past the hour this page's standard gives a code change, by the first hosted run's two reds on tests
      the change does not touch.
- Codex sessions on Windows, 2026-12-20, nineteen commits: eighteen by the Codex session in a row of its own, built
    over the day in six landings from written briefs, each read by a Claude reviewer with no blocker left open,
    and the records. The building of the six landings is not timed here; what follows is the landing.
    - The work stood on a branch cut before the day's other landings, green in the hosted Rust and Julia runs,
      and run by no real Codex on a Windows computer. The maintaining session asked the maintainer how its first
      real run should happen, and he ruled at 21:40 that finished work goes into the candidate, which is the
      real-world test. The brief to move the branch onto `main` went out at 21:42; 23 files had changed on both
      sides, among them the wake, the session list, the workspace op and the status words. The Codex session's
      report came at 22:02: all eighteen commits kept, none squashed, with what it kept of each side and its
      checks on Linux.
    - GitHub refused the login stored on the shared home from some time between 21:33 and 21:54 until the
      maintainer authorized a new one at 22:03, so the moved branch was pushed at 22:07, and its hosted Rust run,
      with the discovery job on, and its Julia run were started then.
    - The whole local gate's first run, from the shared checkout, ended red at 22:12 on one job of 120: a
      capsule test of the order of run ids, on a change that touches neither the capsule nor its dependencies
      (RUN-ID-ORDER-TEST-RED-ONCE, a note). Its second run on the same commit was green at 22:21, and the records
      commit was made then. The Julia run ended at 22:23 with only the job that is red on `main` too, and the
      hosted Rust run was green, all 47 jobs, at 22:44.
    - `main` took the nineteen commits by fast-forward and the push ended at 22:46. From the ruling to `main`: 66
      minutes (the brief 2, the move 20, the sweep and the wait for the login 5, the hosted run with the two gate
      runs inside it 37, the push 2).
- The installer's newest release is never a draft, 2026-12-20, two commits and the records: the fix by one builder
    from a written brief, and two expected lines of its PowerShell suite corrected by the maintaining session. No
    reviewer; the maintaining session read the shell half.
    - The brief was written at 21:38 (INSTALLER-NEWEST-TAKES-A-DRAFT) and the commit made at 21:55, its
      PowerShell half written and never parsed or run, since no build computer has PowerShell. The push waited
      until 22:03 for the GitHub login; the scoped local gate, run from the shared checkout meanwhile, was green
      at 22:03.
    - The hosted Rust run and the release workflow's run without a tag were started at 22:07. The Windows job
      that runs the PowerShell suite was red at 22:21: thirteen of fifteen listing cases passed, and two expected
      lines named a stand-in repository where the suite, which loads the installer before it sets that name,
      prints the default; the installer's words were right. The two lines were corrected at 22:22 and a new
      hosted Rust run started at 22:23, in which that job passed. The release workflow's run, with its real
      installs on three systems, was green at 22:35.
    - After the Codex landing the two commits were moved onto `main` at 22:50, and the scoped local gate was green
      on the moved tip at 22:57. The second hosted Rust run then stood at 40 jobs green of 46 with one macOS job
      red on a Rust test of code the change does not touch (DURABLE-WIRE-TEST-DEADLINE-ON-A-SLOW-RUNNER, a note)
      and five macOS jobs still running; the change holds no Rust file, and the same Rust sources had passed
      every job at 22:44. `main` took the two commits by fast-forward and the push ended at 22:58, with `main`'s
      own hosted run left to run on the moved tip. From the brief to `main`: 80 minutes (the build 17, the wait
      for the login 8, the hosted runs with the PowerShell correction 43, the move and its gate 9, the push 3).
      That run of `main` was green on every job at 23:23.
- A question card stands through a typed prompt, 2026-12-20 and 21, four commits: the change and a follow-up by one
    builder from written briefs, one review by a fresh reviewer who built it, and the records.
    - The brief was written at 20:12 (TYPED-SIDE-QUESTION-WITHDRAWS-A-STANDING-CARD) with the rule as a removal: a
      typed prompt no longer clears a question. The builder stopped at 20:14 before building, as the brief told it
      to: a card's answer reaches the session as a typed prompt, and only that prompt had cleared the question, so
      the plain removal would have left an answered card standing. The form taken, within minutes: the daemon
      that types a card's answer ends the question itself, when the typing is confirmed and the question is still
      the one answered. The first build was committed at 21:27.
    - The review ran from 21:35 to 22:15 with 21 cases of its own through the hook scripts, three through the
      daemon and six mutants. Two blockers, both sentences in the records that the change had made false. It
      also found that the verb the build had added for the answer of the agent's own question dialog ended
      whatever question stood, and that a dismissed dialog left a card only the session could remove. The
      follow-up brief went out at 22:16: the dialog's answer ends the dialog's own question alone, by its text
      kept in the dialog's marker, with the same equality rule the card's answer has; a person's next prompt
      consumes a marker a dismissed dialog left; one owner in the contract for what ends a question; the limits
      stated. It was committed at 23:33.
    - `main` had moved by three landings, one of which changed the same hook scripts, so the builder was asked
      at 23:40 to move the branch. The account's usage limit stopped it from 23:56 to 00:30; the move, with the
      checks on the moved tip, was reported at 00:55, and the records commit made then.
    - The scoped local gate was green on the tip at 01:02, and the branch's hosted Rust run, started at 00:57,
      was green on every job at 01:21; `main` took the four commits by fast-forward and the push ended at 01:23.
      From the brief to `main`: 311 minutes (the stop and the decision 8, the first build 72, the review 43, the
      follow-up 82, the move 78, of which 34 stopped by the usage limit, the gate and the hosted run 26, the
      push 2), five times the hour this page's standard gives a code change: the rule changed form before the
      build, the review's findings were a second build, and the branch had to be moved over a landing that
      touched the same scripts.
- A question dialog never replaces a standing card, 2026-12-21, three commits: the change by the builder of the
    landing before it, from a written brief, and the records. No reviewer: the change is fourteen lines in the one
    script that applies every hook stamp, read by the maintaining session.
    - The review of the landing before had shown that, once a typed prompt no longer clears a card, a dialog
      opened in a side turn is the commonest way a card is lost (QUESTION-DIALOG-REPLACES-A-STANDING-CARD). The
      brief was written at 01:28 with the rule and a request for the form that adds least. The commit was made at
      01:45: a dialog's stamp is sent with no text while the row holds a question, which the daemon already reads
      as keep what stands, so no Rust changed. The builder's checks ran until its report at 02:12, among them the
      wake's integration tests, which take ten minutes, and the records commit was made then.
    - The scoped local gate was green on the tip at 02:19, and the branch's hosted Rust run, started at 02:13,
      was green on every job at 02:38; `main` took the three commits by fast-forward and the push ended at 02:40.
      From the brief to `main`: 72 minutes (the build 17, its checks 27, the gate and the hosted run 26, the
      push 2).
- Five tests that failed for reasons of their own, 2026-12-21, five commits by one builder from a written brief,
    one commit a test. No reviewer; the maintaining session read each.
    - On 2026-12-20 five tests were red once each, in a gate or a hosted run, on changes that did not touch them,
      and each cost a reading by name and a second run. Each rested on something the test did not own. The brief,
      written at 02:44, gave each its decided fix: the lane client's second silent-daemon case, the first again
      inside a span that held a fixed 2.5 s, deleted (LANE-CLIENT-SILENT-TEST-BOUND-ON-A-SLOW-RUNNER); a test's
      daemon given preview ports of its own by the shared test support, through two knobs the daemon already had,
      where it had tried two preferred ports for about 6 s when other daemons held them
      (LEASE-TESTS-TIMED-OUT-ONCE-UNDER-LOAD); the supervisor's own mint of a run id, greater than the last it
      gave, where the order had been the id library's (RUN-ID-ORDER-TEST-RED-ONCE, the one change to the product);
      the durable wire test's bound raised from 1 s to 30 s, which a passing run never waits out, its cause read
      as a worker's end stamped only after its panic has run
      (DURABLE-WIRE-TEST-DEADLINE-ON-A-SLOW-RUNNER); and the macOS icon test waiting on the log file's last line,
      not on the exit of the command that opens the app (MAC-ICON-LOG-TEST-OPEN-WAIT-RACE).
    - The builder was launched at 02:45 and reported at 04:23, its commits final at 04:22. It saw the lease
      tests red with both ports held in a network namespace of its own (7 s and 38 s to their bounds) and green
      after (2.6 s and 9.8 s), the mint's new test red with the comparison removed, and the wire test red with
      the failing worker slowed by 1.5 s. It did not see the lane client's case or the id library's step back
      red, and could not run the macOS test. Most of its time went to the checks: the daemon's integration tests,
      run in pieces of at most ten minutes on the build computer.
    - The scoped local gate was green on the tip at 04:30, and the branch's hosted Rust run, started at 04:24,
      was green on every job at 04:49. That run was the macOS test's first: it passed on both macOS versions, and
      the wire test passed there with its panic's backtrace printed, as the cause read says. `main` took the five
      commits by fast-forward and the push ended at 04:51. From the brief to `main`: 127 minutes (the build with
      its checks 99, the reading and the push of the branch 1, the gate and the hosted run 26, the push 1), twice
      the hour this page's standard gives a code change: five changes went as one landing, and the builder ran
      three crates' whole suites for them.
- No link stays held without being heard, 2026-12-21, three commits: the fix by one builder from a written brief,
    one sentence of its record and one test's margin by the maintaining session. No reviewer: the fix is eight
    lines where a connection is admitted, read by the maintaining session.
    - The brief was written at 05:00 (HUB-OFFER-SILENT-LINK) on a premise that was false: that a send to a handle
      another computer holds fails when a third computer's link is silent. The builder, launched at 05:01, was
      told to establish first what the hub holds for a silent link, and stopped at 05:07 without building: an
      offer returns on the first answer that files, so such a send is filed at once (12 ms in its run beside a
      silent link), and the silent verdict comes only when no answering computer holds the handle, where it is
      the honest one. What it found wrong was narrower: a link's read bound of 90 s started at its first ping,
      so a link that never pinged was never dropped. The reduced form was asked at 05:08: the bound starts at
      the link's hello. It was committed at 05:29 with two tests red before it and one that pins the first case.
    - The branch was pushed at 05:31. Its first scoped local gate was red at 05:36 on a test the branch does
      not touch, the one deadline of the Codex queue's help check and request, whose stand-in left 0.8 s of the
      bound for a process to start (CODEX-QUEUE-DEADLINE-TEST-BOUND-UNDER-LOAD); the margin was widened on the
      same branch at 05:38, so one gate and one hosted run would cover both, and the hosted run started on the
      earlier tip was cancelled. The second gate was red at 05:44 on another test the branch does not touch, a
      real REPL's first eval inside 120 s while another account's jobs loaded the gate's computer
      (REPL-CONTRACT-TEST-COLD-START-BOUND-UNDER-LOAD, a note, not fixed here); the widened test passed in it.
      The third gate, on the same commit, was green at 05:51.
    - The hosted Rust run, started at 05:39, was green on every job at 06:03; `main` took the three commits by
      fast-forward and the push ended at 06:04. From the brief to `main`: 64 minutes (the stop and the reduced
      form 8, the build with its checks 21, the reading and the push of the branch 2, the three gate runs with
      the test's margin and the hosted run 32, the push 1).
- The preview pane never shows the page it left (Linux), 2026-12-21, three commits: a diagnosis that wrote one
    item and changed nothing, the fix and its follow-up by one builder from a written brief, one review by a fresh
    reviewer who ran it, and the records.
    - The fault had stood since a review of 2026-12-17 measured it, with its cause not found
      (PANE-PAGE-SHOWS-THE-LAST-PAGE-FOR-A-FRAME). The diagnosis brief was written at 04:26 and the item came at
      05:01: the fault reached in 43 of 43 page changes with the screen read every 0.2 ms, the cause shown by
      runs that separate the candidates (WebKitGTK draws nothing while its widget is unmapped and paints the last
      frame it received at the map), three forms measured, none passing every case, and a test red in 11 of 11
      page changes. No order of the window's steps removes it, so the item ended as a question of form.
    - The form was decided and the fix brief written at 05:04: a view between pages stays mapped where no part
      of it is on the window, a covered view on a page it keeps is hidden as before, and a show takes effect at
      the first draw after the given page's own load, the loads told apart. The builder, launched at 05:05,
      found what had failed the diagnosis's closest form (the empty page's load events arrive after the next
      page is asked for and name its address; the main resource tells them apart) and reported at 05:54 with
      the test green in three runs and ten page changes seen clean in the built window. A reading of the diff
      sent it back at 05:58 for a page that redirects, a move inside the held page, and a parked view no show
      asks for; that came at 06:16.
    - The branch was moved onto `main` and pushed at 06:18. The scoped local gate, which runs the helper's lint
      and not its tests under a display, was green at 06:24. A second dispatch of the hosted run, made because
      the first was not yet listed, cancelled the first, and was itself cancelled; the run started at 06:22 was
      green on every job at 06:50, the helper's suite with the new tests in its Linux job among them.
    - The review ran from 06:18 to 07:09 with 23 probes under a virtual display and counted no blocker. It
      found two orders the rule misses (PANE-PAGE-PARK-MISSES-TWO-ORDERS), fixed times in the new tests and two
      rules no test pins (NEXT-PAGE-FRAME-TESTS-TIME-A-LOADED-COMPUTER), a deletion, and two inexact sentences
      of the contract. The two sentences were corrected, the premise the rule rests on stated and the two
      entries opened in a records commit at 07:10; the rest is the next landing. The gate was green on that tip
      at 07:17; `main` took the three commits by fast-forward and the push ended at 07:18. From the diagnosis
      brief to `main`: 172 minutes (the diagnosis 35, the form and the brief 4, the first build 49, the reading
      4, the follow-up 18, the move 2, the review with the gate and the hosted run inside it 51, the records
      and their gate 8, the push 1), near three times the hour this page's standard gives a code change: the
      cause was not known at the start, and the fix is a rule of the engine's behavior that had to be measured
      at each step.
- What the review of the parked view left, 2026-12-21, two commits: the change by the builder of the landing
    before it, from a written brief that named the review's items and no others, and the records. No second
    review: the review had given each fix its shape and its test.
    - The brief was written at 07:11, while the landing before waited on its last gate, and sent at 07:22. The
      report came at 07:58. The two orders the rule missed are closed (PANE-PAGE-PARK-MISSES-TWO-ORDERS): an
      equal address with an equal fragment is a load, and a settle queued by a draw acts only for the address it
      was queued for, the second held by a unit test of the rule's state, which was moved to a file of its own
      that needs no toolkit, since no run under a display hits a gap of a tenth of a millisecond. Of the review's
      two deletions one was made and one disproved: with the park of the empty page removed, a page that
      measures itself once read the old size in 7 of 8 runs, so it stays and the contract says why. The two rules
      no test pinned each have a test red with its one-line mutant, and every fixed time of the new tests is a
      margin of 1.5 s with the tight time printed (NEXT-PAGE-FRAME-TESTS-TIME-A-LOADED-COMPUTER). The helper's
      suite is 135 s on one thread, from about 128 s. The built window was run again under a virtual display:
      ten page changes and a file changed under a dialog, none showing the page left, its old version or white.
    - The records commit was made and the branch pushed at 08:00. The scoped local gate was green at 08:06, and
      the branch's hosted Rust run, started at 08:01, was green on every job at 08:22, the eleven tests of the
      new file among them in its Linux job; `main` took the two commits by fast-forward and the push ended at
      08:24. From the brief's sending to `main`: 62 minutes (the build with its checks and the window run 36,
      the reading, the records and the push of the branch 2, the gate and the hosted run 22, the push 2).
- The manual's five pictures of the Chat setup, taken again, 2026-12-21, one commit by one builder from a written
    brief. No reviewer; the maintaining session looked at each picture.
    - The five stills dated from before a pane's title stayed on its top border while the pane has the keys
      (CHAT-TITLE-COVERED-WHILE-THE-PANEL-HAS-THE-KEYS), and the manual's page tells its screens apart by that
      line. The brief was written at 08:27 and the builder reported at 08:40 with the stills taken by the
      manual's own script from a release build, and no sentence of the page changed, since its words already
      fit. Four stills were right. The one that shows the preview pane had lost the README's formula and
      changed its font, both from the build computer: a fresh checkout has no modules for the math helper, and
      that computer's first sans-serif font is another. It was sent back at 08:43 and came at 08:46 with both
      set for the run, the still matching the old one but for the border, and the two requirements written
      into the page that says how the stills are taken.
    - The scoped local gate was green at 08:52; a change of pictures and pages starts no hosted Rust run. `main`
      took the commit by fast-forward and the push ended at 08:53. From the brief to `main`: 26 minutes (the
      first take 13, the look 3, the second take 3, the sweep and the push of the branch 1, the gate 5, the
      push 1). Not done: the manual's own build was not run on the build computer, and the stills were not
      passed through the image optimizer.
- Two faults of text drawn past its place, 2026-12-21, three commits: two by one builder from a written brief,
    and the records. No reviewer: the maintaining session read the diff and looked at the built window's
    pictures before and after.
    - The brief was written at 09:15 from the operated window's report and sent at 09:16. It named a long file
      name's row drawn into the preview pane as a fault. The builder asked at 09:18, before building: that row
      is the navigation pane's spill, which the window's contract states and tests. The rule was changed to keep
      the spill, and `main`'s records were corrected in the same minute. The builder reported at 09:55. An
      inline formula that does not fit the rest of its line goes to the next line whole
      (INLINE-MATH-CUT-AT-THE-PANE-EDGE): the walk's reservation of a formula's width, a placeholder and its
      spaces, is joined into one word, held by a test over every pane width from 120 to 897 px in steps of 3,
      red before. A row wider than the navigation pane ends at the pane's edge with the border row's cut mark,
      counted in display cells, and so does the annotation line under the tree
      (NAV-ROW-LONG-NAME-DRAWN-PAST-THE-PANE, closed as the feature it was, with the cut mark as what changed).
      A long name of double-width letters was looked at in the built window at rest and while spilled: it sits
      above the bottom border in both, so nothing was changed there.
    - The maintaining session was stopped from 09:58 to 10:31. The branch was then moved onto `main` (two
      conflicts in the defects list, both in the two entries' own lines), the records commit made, and the
      branch pushed at 10:39. The scoped local gate was green at 10:45, and the branch's hosted Rust run, started
      at 10:39, was green on every job at 11:04; `main` took the three commits by fast-forward and the push ended
      at 11:05. From the brief's sending to `main`: 109 minutes (the build with its checks and pictures 39, the
      look and the second ask 3, the stop 33, the move, the records and the push of the branch 8, the gate and
      the hosted run 25, the push 1).
- The page's return and the help chord, 2026-12-21, five commits: four by one builder from a written brief (restarted
    twice from a continuation brief) and the records. One fresh reviewer read the change before it landed.
    - The builder started at 09:16. The session's account was moved twice, which ended the builder each time: work
      stopped from 09:58 to 10:47, and again at 11:16, when it was restarted at once. Both faults were reported
      built and seen in the built window at 11:57. The first (PANE-PAGE-RETURN-FLASHES-THE-SOURCE-TEXT): the pane
      owner answers that a wanted page is coming, and the pane draws neither the page nor the file's text for it,
      so a return, the end of the home page and a link that came back no longer draw the source text; in the built
      window under a virtual display it was drawn for 16 to 23 ms in all five runs before and in none after. The
      second (HELP-CHORD-DEAD-ON-A-PAGE): the help context follows what the pane decided, not whether the view is
      in the window, so the actions box the chord starts stays instead of closing after 13 ms. Each new rule has a
      test red with its one-line mutant. The records ran from the same run.
    - The branch was moved onto `main`'s tip with its records at 12:12. The reviewer's report came at 12:19: no
      blocker, two regressions of the change and a rule with no test. The wait for a page had no end of its own, so
      a daemon that answers pings while its page open stalls on a file call left every page file of that computer
      blank with no words, where the text had shown before; it now gives up after 2 s and the page still takes
      the pane if its answer comes late. A page file the daemon refused blanked the pane at each change; it now
      keeps its text while it is asked again. The shown-file report's clause had no test, and the return fixture
      reads it. The first scoped gate was green at 12:23 on a tip the review then changed; the fixes were reported
      at 12:53, with the records corrected to say the actions box holds its five seconds, not until a key.
    - The scoped local gate was green on the final tip at 13:00, and the hosted Rust run on it, every job green
      with the Linux `rest-0` job among them, at about 13:24; `main` took the commits and the push ended at 13:25.
      From the builder's start to `main`: 249 minutes (building 112, the two interruptions 49, the move and the
      records 15, the review 7, the first gate 4, the review's fixes 30, the second gate 7, the hosted run 24, the
      push 1). Not held: no Windows web view was run (the decision is the window's and the same there, the load
      time is not measured); the bound is held by unit tests and two State fixtures and was not run against a
      daemon that really stalls; the reviewer's runs used a recording stand-in for the view, not the real one.
- The scoped gate's mapping of a change to the comm shell suites, 2026-12-21, one commit by one builder from a written
    brief. No reviewer: the landing changes the gate's own scripts and its suite, and the whole local gate ran on it.
    - A change under `agents/sot-fe/` had run only the agents shell suites, though `comm/bin-folders.txt` lists the
      folders the comm suites stage and scan. A change on the 0.8 line branch that day used a jq variable name
      that jq 1.6 reserves; the repository's scan for such names failed on it, the scoped gate had not run that
      suite, and a reviewer found it by running the suite. The mapping now reads that list from the checkout and
      adds the comm shell suites for a file directly in any folder it names (`CLAUDE.md` excepted, as the staging
      excepts it), so a folder added to the list is in scope at once. Nine new rows of `test-rc-gate-scope.sh` were
      red against the old mapping.
    - The brief was written at 13:03 and the builder reported at 13:10. The branch was moved onto `main`'s tip at
      13:27 and the whole local gate was green at 13:35; it was moved onto the records commit and pushed at 13:37.
      No hosted run was started for it: the push's own run on `main` covers it. From the brief to `main`: 34
      minutes (the build 7, the move 17, the gate 8, the push 2).
- A page's focus, two faults of the operated window and the click into a page, 2026-12-21, nine commits in three
    parts, each part by one builder. Two fresh reviewers ran the first and the third part; the second part's three
    commits, and the fixes the reviews asked for, were in no review. A session then operated the window built from
    the last commit.
    - The Linux view's focus, two commits. The first was built by 14:01: a page in the preview pane, or the home
      page, hears `focus` and `blur` when the window moves the keys, so a text box draws its caret
      (LINUX-VIEW-PAGE-HEARS-NO-FOCUS), and a view hidden with the keys gives them up
      (LINUX-VIEW-SHOWN-AGAIN-TAKES-KEYS-UNDER-THE-POINTER). Its scoped local gate was green at 14:10 (380 s, on a
      loaded computer). The review ran from 14:14 to 14:34, with probes of the helper under a virtual display beside
      the parent commit's: no blocker, four things to fix. The second commit, built from 14:36 to 14:52, has a view
      hidden while it is parked give up the keys at once, where they had stayed on it for up to 2 s, adds the test
      the unmap at the bound lacked, and corrects two statements of the records. The review's fourth thing, a caret
      still drawn after a return from another program while the keys went to the window, was the third part's to close.
    - The second look's fixes, three commits, built by 14:09 and moved onto the first part by 14:55: the backing under
      a spilled navigation row is opaque, and the quit question's panel with it
      (NAV-SPILL-BACKING-SHOWED-WHAT-IS-BENEATH); the last-key cell says a chord with its modifiers
      (LAST-KEY-CELL-DROPPED-THE-MODIFIERS); and a test pins that a page reached through a link is confined by the
      link's target, with no change of product code.
    - The click into a page, four commits. The event and the focus it moves were built by 14:47 and the tests of a
      return from another program by 15:04, and the four earlier commits' tip was under them by 15:16
      (CLICK-INTO-A-PAGE-LEFT-THE-BORDERS-ON-ANOTHER-PANE). The scoped local gate on that tip was green at 15:24
      (336 s). The review ran from 15:18 to 15:40 and counted one blocker: with the click on record, a page hidden and
      shown again while the person typed in another program took the rest of the typing. It found two more things a
      person would meet (after a hide, a click on the navigation pane no longer gave that pane the focus; the wheel over
      the pane the click left scrolled nothing) and six rules the code did not keep, the records did not state or no
      test held. The fixes were built from 15:40 to 16:10: the helper moves the keys for the window only where the
      window's own program has them, the pane the click left is forgotten in one place, a press hears the click that
      came before it, and the wheel scrolls the pane the click left. Left as they were, two limits the review ran into:
      a click made in the one frame after a focus key pressed in the page is dropped, and a press outside while the
      preview is maximized uses up the record of the pane the click left.
    - The scoped local gate was green on the final tip at 16:17 (334 s). It compiles the tests that need a display and
      does not run them; the builders ran the helper's suite under a virtual display and the State fixtures on that
      tip. The operated window's run, from 16:14 to 16:40, under a virtual display with no window manager and then
      with one, saw 19 of 21 things working, the three parts together among them, and two wrong that are in none of the
      three: HOME-PAGE-FIRST-KEY-LOST-AT-A-SHOW-AGAIN, the same in a window built from the commit before this
      landing, and TABLE-CELL-FORMULA-NOT-DRAWN, not compared with an older build. No hosted run was started for the
      branch: the local gate decided. `main` took the nine commits by fast-forward and the push ended at 16:43. From
      the first part's build to `main`: 162 minutes (its gate 9, its review with the wait before it 24, its review's
      items 18, the moves and the return's tests 24, the click's review with the gate inside it 24, that review's fixes
      30, the last gate and the operated run 30, the push 3), near three times the hour this page's standard gives a
      code change: three changes went as one landing, two of them reviewed in turn. When the three builds began is not
      in this record.
      Not proven: the Windows view's half, which is compiled and has not run on Windows, with a desktop test no one has
      run; a real person's desktop, a window drawn by hardware, and macOS.
- Projects mode on the branch `line/0.8`, 2026-12-21, 87 commits and two merges of `main`, not on `main`: the record up
    to 5c7830fb2. Several builders worked from written briefs, a piece in one or two halves (the daemon's and the window's), and
    five reviews read the pieces, each by one reviewer who ran probes and broken versions of the code. The branch left
    `main` at 2b0f458db and holds it up to 0691cf87f. The times of the builds, the reviews and the moves were not kept.
    - The pieces, in the order they stand on the branch, each range from its first commit to its last. The hub's read of
      the project tree, 7699c62cf to a68246d66 (5); a session's project and widget on the wire, 86af0a1f5 and 3e996b9c6;
      the mode and its tree in the window, 704c091e6 to c395ea41e (3); the version stamp 0.8.0-dev, f2a8bd83a; the
      session's widget, 5c9289060 to bae1019ce (4); the fixes of the tree's review, e76e3cf0e to 2bf828173 (12), and of
      the widget's, 921eaeee5 to b75de2cd9 (5); `main` merged, e04299195. Then the overview's two page verbs in the
      daemon, 14fb7d4db and 01388e1dd; the daemon's half of placing and of a project's chat, ebb563c60 to cb3771d40 (3);
      the daemon's half of a project's places, 916f9c7e4 to c27df8943 (3); the overview in the window, 07889ba64 to
      9ff8b94ed (3), and its review's fixes, 6365ee194 to 9a36b53a1 (15); `main` merged, 108f3f1e7, and the overview's
      share of a click and of a hide, baeff26e5 and 917c03840; the window's half of placing, with the chat refused on
      Windows, addd2c63b to d0cfc9143 (3); the window's half of the places, 294868475 to b986890b0 (3); the fixes of
      placing's review, 2eff60628 to 14a23896f (13); and of the places' review, 888f46a56 to 5c7830fb2 (8).
    - The tree's review counted 1 blocker, 8 faults to fix, 4 notes and 7 limits. The blocker: against a server that does
      not say its revision, the top level was empty and every project stood under the other nodes, and a test required it.
      The widget's counted 1 blocker, 8 faults to fix, 4 notes and 9 limits. The blocker: every form of the command but
      `clear` failed on a computer with jq 1.6. The overview's counted 1 blocker, 14 faults to fix, 3 notes and 7 limits.
      The blocker: when the shown session's computer lost its connection, the overview came up over the agent pane and
      took the person's typing. Placing's counted 2 blockers, 8 faults to fix, 3 notes and 9 limits. The blockers: the
      overview covered the agent pane being typed in when the shown session's row moved, and a computer's default session
      lost its project at each daemon start. The places' counted 2 blockers, 10 faults to fix, 5 notes and 7 limits. The
      blockers: the folder that opened need not be the one the row showed, and in an ordinary window the row cut the
      address the person was to check. In all, 7 blockers and 48 faults to fix, each fixed in the ranges named above. No
      review of the fixes is in this record.
    - The moves. The window's half of placing was built before the overview's fixes and was moved onto them and onto the
      second merge of `main`, and the window's half of the places onto that; the two reviews read them before the move, and
      the fixes of each were moved after them in turn. Three rules met there. The overview never comes up over a pane that
      has the keys, the rule of the overview's first fix, also closed placing's first blocker, so that fix is a test
      (14a23896f). No session is left in Projects mode (4380265be), which took out the entry by a switch of session that
      an overview fix had added (75e77e5fe). And `main`'s event for a click into a page serves the overview's page as it
      serves the preview's (baeff26e5).
    - The checks on 5c7830fb2, as the builders reported them, none failing: the window's unit tests, 1,809; the
      daemon's whole unit suite, 2,061, and every daemon integration target; platform 248, wire 225 and shared 150; the
      State fixtures under a virtual display, 181 of 181; the lints; and the Windows and macOS cross-checks. The hosted
      Rust run at the first merge of `main` (e04299195), which holds the tree and the widget with their fixes, was green
      on every job; the one before it, at f2a8bd83a, had failed on Windows and macOS in a test that bounded the tree's
      cost by a time, which dcfed7474 replaced with a bound on its growth. The whole local gate then run at 5c7830fb2
      failed on that bound's second test alone, since both still compared measured times; bece8894f, the commit after it,
      compares counts of steps (PROJECT-TREE-GROWTH-TEST-MEASURED-TIME, Closed). No hosted run of a later commit than
      e04299195 is in this record.
    - Not proven: any person's use; a window of the branch on Windows or macOS, where what came after the first merge is
      compiled only, but for the two Windows desktop tests of the web view named in its contract; and a mount that stops
      answering, for which the tests hold a stand-in. Built and not on the branch: the overview showing the page that ships with a
      release, four commits that wait for the page's files. Unbuilt: several kept chats for one project, and goals and
      tasks in the tree.
- What sessions had found wrong in the window, in a pair of computers and in the tests, the night of 2026-12-21,
    thirty-four commits from several builders, put in one stack on 0691cf87f by one agent, and this record. The commits
    are named in the order they stand in the stack.
    - The Linux web view helper, six commits, 0c9d6f85f to 87ca015ca. The crash at another session's accessibility bus
      (0c9d6f85f, LINUX-VIEW-HELPER-ENDS-AT-ANOTHER-SESSIONS-ACCESSIBILITY-BUS) came from a diagnosis of a helper that ended
      early in the window's display tests: 40 of 104 runs of another development line, and 9 of 10 runs of `main` with
      the order forced; it had no separate review. The first key after the home page is shown again (67f8f4ef3,
      HOME-PAGE-FIRST-KEY-LOST-AT-A-SHOW-AGAIN): its review counted no blocker, two things to fix and three notes, all in
      the records and the tests; fc2351c92 answers them, but for one sentence of the package page, which this record's
      commit corrects, and the cases it named that no test covers. A page told of the keys
      by X's own focus events (3fe496e43, LINUX-VIEW-PAGE-NOT-TOLD-ANOTHER-PROGRAM-HAS-THE-KEYS): its review counted no
      blocker, three things to fix and one note, that a click into a page that had the keys told it a false `blur` and
      `focus` in 41 of 1,500 clicks under mutter. That and the key selection that did not follow the focus are fixed in
      5a7c01008, the missing test is 87ca015ca, and the third was the package page again.
    - Formulas in a markdown table, two commits, 5980cca05 and f38bfd2d4 (TABLE-CELL-FORMULA-NOT-DRAWN and the faults found
      with it). The review of the first counted one blocker (a page read again under a full-height drawer had no formula in
      any cell afterward), five things to fix and three more on rules the contract or the tests did not hold. The second
      commit is the fixes; no one reviewed it, and the operated look named below ran it.
    - A session started in a folder of another computer, four commits, 91dc74092 to df8626381, two of them the regenerated
      hash list of the skills (SPAWN-REMOTE-FOLDER). The review counted no blocker, two things to fix (a daemon that names
      no computer was taken for this one's; a Windows computer was offered in the manual) and three notes. 5bce4ecf9
      answers both and the notes on a folder ending in a dot and on the cases with no test; the third, that a local refusal
      now waits for the daemon's answer, is stated in the contract.
    - One mark corrected in the defects list, c5dc7aa14: the helper's crash was a red in tests and is a note.
    - A pair with no `hosts.toml`, ten commits, ba22265b9 to 61586ada3 (BACKEND-PAIR-NEEDS-HUB-HOSTS-TOML). The first review,
      of ba22265b9 to fd395be92, counted two blockers (the manual and the install runbook called a Windows install good
      where the server had not answered; no test held the installer's half) and eight things to fix, answered in 1b2b9b18c,
      c01c076a6 and 7ab100e3d. The second, of those three, counted no blocker, ten things to fix and one note, answered in
      d11848076, 48c6240be, e6751a7d3 and 61586ada3, but for two filed as open:
      PAIR-TAKES-A-FILE-WHOSE-HUB-NAME-IS-ANOTHER-COMPUTER and LAUNCHER-SYNCS-TWICE-AT-EVERY-START. The last four commits
      were in no review.
    - The Terminal drawer, two commits, c6f9caf7f and 1d9494875 (TERMINAL-DRAWER-DEBUG-WORDS, SESSION-END-SAID-TMUX-ALREADY-GONE,
      TERMINAL-DRAWER-STARTS-NO-SECOND-SHELL). No separate review.
    - The page servers' line in the log, one commit, 88656c02b. It began as a diagnosis of a page's equations that hung at a
      far window, which got the recorded look only by holding the daemon's opens of the page's fonts, and as its patch, an
      answer of 504 after 30 s. The first review counted one blocker, six things to fix and three notes, and measured that
      the bound let one browser on a stalled share hold six more threads every 30 s; the bound was taken out. The second,
      of a form that wrote its line at the thirtieth second, counted one blocker (two untrue sentences of the contract),
      three things to fix and two notes, and measured that with the log on the stalled share the line could stop a daemon
      with few threads. The form that landed writes one line, after the wait, on a blocking thread; the fixes are inside the
      one commit, and no one reviewed that last form. FAR-WINDOW-PAGE-EQUATIONS-HANG stays open.
    - An operated look at a window built from 87ca015ca, the two commits of the formulas and the four of the far folder: 41
      things seen working, 6 seen wrong, 2 not seen. Three commits answer three of the six, 6c6333935 (a formula with a
      mistake, FORMULA-WITH-A-MISTAKE-DRAWN-AS-A-BAR), 3e42f7b6e (WORDS-AFTER-A-WIDE-FORMULA-STARTED-INDENTED) and d27d329e7
      (LAST-KEY-CELL-SKIPPED-THE-SCROLL-KEYS), and three more of the helper answer two: 49d482433
      (CHORD-FROM-A-PAGE-LOST-AFTER-A-QUICK-RETURN), 857b5dd96, which states a page's open list as a limit
      (HOME-KEY-DEAD-WHILE-A-PAGES-LIST-IS-OPEN, open), and 518544e91, which mends a fault 49d482433 had brought. None of
      the six commits was in a review. The sixth fault, the newest lines a terminal loses when it gets fewer rows, was
      diagnosed as older than every one of these changes. A fix was built and reviewed that night and left out of the
      landing, because no real Codex session and no session on a Windows computer had run with it
      (TERMINAL-FEWER-ROWS-CUT-THE-NEWEST-LINES, which the next record's landing closes).
    - Two kinds of test mended, with no separate review. 6b8c79565, the deadline of the Codex queue's help check and request
      (CODEX-QUEUE-DEADLINE-TEST-BOUND-UNDER-LOAD): the widened margin of that morning had failed again, once in 30 runs of
      the gate's shard on `main`, met by a diagnosis of another test, one that asks for a page of a shared grant; that test
      fails on another development line alone, where two tests used one owner number, and `main` needed nothing for it. The
      last commit gives each shell suite of `comm/tests` and `agents/tests` its own copy of the daemon's program:
      `test-status-floor.sh` had failed in two of the stacking agent's first three runs under bash 3.2, beside builds in the
      same folder. The tests of the same kind that were left are WAKE-AND-MAIL-TESTS-RACE-A-FIXED-TIME.
    - The stacking agent's checks, each on the stack as it stood. With the pair on it (61586ada3): topology's tests, the
      daemon's unit tests but for the sidecars', the chat's and the capsule's, its integration tests, the shell suites on
      both bashes with the one failure above, the publish guard's scenarios, the root Julia tests, and the install smokes of a
      fresh install and of a pair. With the page servers' commit: 134 page tests and 40 of the page channel. With the
      helper's last commit (518544e91): the helper's suite, 86 tests, 20 of the web view crate without the helper, the
      window's 1784 unit tests, and its 123 State fixtures twice under a virtual display. On 6b8c79565: 334 tests of mail and
      the wake, the lints, the compile checks for Windows and macOS, the defects check and the gate's scope check. With the
      last commit, 33 comm and agents shell suites ran beside a loop of `cargo test` in the same build folder: all passed on
      the system's bash, and all but one under bash 3.2, `test-spawn-capsule-workspace.sh`, which failed within 2 s of its
      start. The commit states that limit, a suite that starts in the moment the program is gone.
    - The whole local gate was green on 3ebbd6467, the records commit on top of the thirty-four, at 00:19 on 2026-12-22
      (390 s): both of its verdicts passed, the test jobs' and the user-manager suites'. It compiles the tests that need a
      display and does not run them.
    - The times of the briefs, the builds and the reviews were not kept, so this record gives no minutes. Not proven: all
      behavior on Windows, the PowerShell scripts among it, which no one has run or parsed; macOS; a real pair, a session on
      a real second computer, a real desktop and a window drawn by hardware; and a window with the whole landing in it,
      which no session had operated when it landed (one did that night, as the next record says).
- The faults left open that had a fix, 2026-12-22, thirteen commits in three parts, put in one stack on b641854ca by one
    agent, which built the third, and this record. The parts are named in the order they stand in the stack.
    - A terminal with fewer rows keeps its newest lines, six commits, b153af948 to 41c2e0845, the first three from a
      diagnosis and its patch. b153af948 is the rule (TERMINAL-FEWER-ROWS-CUT-THE-NEWEST-LINES): the vt100 fork's
      `Grid::set_size` takes the rows below the cursor first and then moves the top rows to the scrollback, and a restart puts
      the cursor on the last row in use before it sets its size. It differs from the patch in one thing: the alternate screen
      keeps its cut at the bottom. Its tests were red on the old grid, and the alternate screen's on the patch.
      Its review counted four things a person would meet (class A), five of rules, records and tests (B) and eight notes (C),
      with one blocker, in the records: they said that no line shows twice and that a window that is not the driver is right
      again at its next key. Done with A: the box rows a program leaves behind are stated in the contract; the window that is
      not the driver, with its likeliest case, a session on Windows, is WATCHING-WINDOW-RESIZED-DRAWS-ON-OTHER-ROWS; and
      c8b355655 drops the agent pane's selection where a resize moves rows. Done with B: 22b22fca8 corrects the three
      sentences and adds the test of the rule's two halves, red with a mutant that moves one row too many, which also pins the
      cursor's row that mixed releases rest on. Of C, two are fixes that would be landings of their own (a window that takes
      the session's input back when its pane changes size, and an answer to a program's cursor position query); six asked
      nothing. 05e020aca is the branch's records.
      The change was first held back for a run with real programs. The same bytes and sizes were then given to tmux 3.6 and
      VTE 0.84, in ten orders of sizes and output: at every loss of rows they left the same box rows as this grid. At a gain
      they bring lines back from the scrollback, which in those orders left out two of the newest lines or put them out of
      order, so that was not taken over. tmux shows a smaller client a part of its window, which this window does not. With that
      the change went into the landing, its first run with a real agent program left to a candidate's use.
      Because a session's supervisor outlives an update, the builder ran the built window over the session in all four
      pairings of this change and the commit before it, with a shell and three stand-ins, as the driver and not; and on
      b641854ca again, with real key presses, the text larger and smaller, a drawer at full height and closed, a switch to a
      session and back at a smaller pane, the Terminal drawer leaving full height, a selection held while the pane got shorter,
      and a stand-in's box. That run showed a copy chord that interrupted the program once the selection was dropped, which
      970601b20 fixes (COPY-CHORD-AFTER-A-DROPPED-SELECTION-INTERRUPTS), its State fixture red in four panes. A second
      reviewer read that commit alone and ran it: one thing a person would meet, three of sentences and tests with one
      blocker, five notes. 41c2e0845 answers it: a chord held with Shift let go first, which still interrupted, is the
      window's to its end; its State fixture, over every letter chord that acts once, was red in 29 of 53 holds. Seen in the
      built window, both copy chords held for 2 s. Two of the notes are filed, PASTE-CHORDS-SHIFT-FORM-REACHES-THE-PROGRAM and
      COPY-THAT-WORKS-SAYS-NOTHING. c8b355655, 22b22fca8, 05e020aca and 41c2e0845 were in no review.
    - The Linux web view helper, five commits, 2f83b2112 to aa4184b6f. 2f83b2112 lets a window chord act while a page's list
      or menu is open (HOME-KEY-DEAD-WHILE-A-PAGES-LIST-IS-OPEN). Its review ran the helper at a display, with no window
      manager and under mutter, and counted four things a person would meet, all older than the commit, four of sentences and
      tests with three blockers, all three in the records, and six notes. 980e34781 takes the calendar's own use of Ctrl with
      an arrow away, b52dfda05 gives a key held across a list to who took its press (HELD-KEY-CROSSES-A-PAGES-LIST), and
      aa4184b6f lets nothing open over a view without the keys (LIST-OPENED-LATE-KEEPS-THE-KEYBOARD), which closes the four and
      the sentences with them. ce9b9b502, a date box's calendar drawn (DATE-BOX-CALENDAR-NOT-DRAWN-TAKES-THE-KEYS), is a fault
      the builder met beside the first. Only the first commit was reviewed when this record was written.
      The builder saw in the built window, the same counts with no window manager and under mutter: the home page's key with a
      list open, 30 of 30 presses; `Ctrl+q` with a menu open, 10 of 10; a day clicked and a date typed, 10 of 10 rounds; the
      home page's key with the calendar open, 10 of 10; `Ctrl+ArrowLeft` over a calendar, 10 of 10; Escape held over a list,
      10 of 10; and a list a busy page opened late, 10 of 10. LINUX-VIEW-SUGGESTIONS-DRAWN-OFF-THEIR-BOX is what it left open.
    - A first copy of `hosts.toml` is taken only under the name it gives its hub, two commits
      (PAIR-TAKES-A-FILE-WHOSE-HUB-NAME-IS-ANOTHER-COMPUTER and LAUNCHER-SYNCS-TWICE-AT-EVERY-START). Six commits before them,
      which asked the far computer what it calls itself and compared the files under both names, were built and reviewed and
      then replaced before this landing by a removal. e6f5f8204 is the removal: the second login of a first sync is gone, and
      a file fetched by another name than its hub's is refused, where a pair's window had been moved to the other name. Of
      the six it keeps the far side's words shown as one bounded line and two corrected messages. bf5f241c3 reads the topology
      once per start of a launcher, after any build. The fault's own case, a computer with a daemon alone, and the
      launcher's count of syncs were red before. Both were read last, as told below. This part shows nothing in a window.
    - Before this landing a session operated the window of the landing before it, built from its last product commit: 55
      things seen working, 1 seen wrong, the terminal's, which this landing closes, and 4 not seen.
    - Six commits joined the stack after the thirteen and their record. 02526b092 starts the Terminal drawer's shell in the
      folder of the session shown (TERMINAL-DRAWER-STARTS-OUTSIDE-THE-PROJECT). 03da7a9d1 stops the status line calling a
      shown file pending (SHOWN-FILE-LINE-READS-PENDING-AFTER-IT-SHOWS). 7c3074c08 deletes the interop check's part that
      asserted mail over a link the protocol gate refuses (HUB-LINK-CROSS-LINE-MAIL). f7a6669fe corrects the session list's
      last line on a computer's own window (COMM-LIST-WINDOW-NO-SESSIONS). ec18989b7 lets mail filed to a session move it in
      the strip's recent order (MAIL-ALONE-MOVES-NO-SESSION); that filed mail counts was decided by the maintaining session
      on 2026-12-22, the maintainer having left it to that session. 6b05be010 answers three faults a last pass of the
      helper's review found in the helper's own commits: a text box opens no emoji chooser, which had stayed on the screen
      after it closed and had left the page without keys, and the box of a refused list opens again at its next click.
    - A session operated the window built from 4661a5c43, an earlier form of this landing's terminal and page view changes, on
      2026-12-22, under a virtual display on Linux with real key presses, with no window manager and then under mutter: 41
      things seen working, 2 seen wrong, 2 not seen. The first wrong is the manual's sentence on typing a date after Escape
      in a date box, which lacked Right Arrow between the parts (18 of 18 dates typed straight on ended as another date); the
      records' last commit corrects it. The second is the torn box of WATCHING-WINDOW-RESIZED-DRAWS-ON-OTHER-ROWS, 3 of 3
      times, which stays open and is marked as seen by a session. Not seen: the chord to the next session with new posts
      moving once when held, since no session had new posts, and the installer's last line for a pair, since the installer
      was not run. That look ran before the pair's two commits, whose earlier form it tried, and before the six commits
      above, so no session has operated a window with the whole landing in it.
    - Closed with no change: PREVIEW-TABLES-FIRST-VIEW-SHAPES-ALL. The one frame of 24 to 83 ms at the first view of a page
      with large tables stays, against a layout that would move over several frames, as the maintaining session decided on
      2026-12-22, the maintainer having left the decision to it.
    - One reading, on 2026-12-22, of what no reviewer had read: the pair's two commits, the Terminal drawer's folder and the
      status words, the session list's line, filed mail, and 6b05be010. The reviewer ran a probe of each on Linux, against
      a copy with the product change alone undone: each does what it says and none broke what had worked. The launcher's
      PowerShell was read, not run. It corrected three sentences of the records, the manual's on typing a date among them,
      and left HUB-FLAG-WORDS-STILL-SAY-ALIAS.
    - The whole local gate was green on 3bad6f9b1, the records commit on top of the twenty, at 06:35 on 2026-12-22 (112
      jobs, 470 s), and so were the user-manager tests. An earlier whole run on the same commit, in another clone while the
      computer's load was 50 to 75, was red in one job, the Julia REPL's tests ("one signal stops code with a
      safepoint"); two runs of that suite after it were green, and the landing changes no Julia code.
    - The times of the briefs, the builds and the reviews were not kept, so this record gives no minutes. Not proven: Windows,
      where the terminal and the Rust of the pair are compiled alone, the PowerShell has been neither parsed nor run and the
      web view, which is other code, was not looked at; macOS, compiled alone; in the window, a real Codex or Claude Code
      session, or two windows on one session at once, at a terminal made shorter; a real ssh login; and a real desktop.
- A wake leaves the terminal's size with the window, 2026-12-22, two commits and their record on 455f50a56, by two builders
  (Opus 5.6) from written briefs. Closes WATCHING-WINDOW-RESIZED-DRAWS-ON-OTHER-ROWS for a wake.
    - 6387caa0a takes the size apart from the place to type, with no timer, retry or new operation (product 27 lines added
      and 10 removed). The whole local gate was green on it (398 s).
    - One reading, by a reviewer who also ran the built window under a virtual display on Linux with a stand-in for the agent:
      the box stayed whole after a wake where the code before the change tore it, no key was lost and the wake's line was sent
      once. It found one thing the change broke: a page's answer stayed typed and unsent when the pane was made larger within
      about 0.1 s after the typing (6 of 28), since the daemon's copy of the screen kept its old size.
    - cedd7038b sends the daemon's client the screen again at a new size (19 lines of code, one file). Its first form sent it
      to every other viewer, which cut a second window's history to 200 rows and lost its place at each size; its builder saw
      that and it was changed before it landed. In the built window every answer typed was then sent (30 of 30), and a second
      window scrolled back through a drag kept its place and its history.
    - Minutes: the first builder 37, the reviewer 23, the second builder 43 in its two rounds.
    - Two reds on the way, neither from the change: a test of a supervisor's status with a 50 ms bound, run beside a build,
      which failed 1 of 10 with and without the change; and a test of the wake that looked at the screen once, under load,
      which now waits (WAKE-AND-MAIL-TESTS-RACE-A-FIXED-TIME).
    - Not proven: a real Claude Code or Codex session, Windows, macOS, and a real desktop.
- Projects mode on the branch `line/0.8`, continued, 2026-12-21 and 22: from bece8894f to 19b12bf1a, 21 commits of code and three of
    records, not on `main`. The times of the builds were not kept.
    - The operated window. A session operated the window built at 5c7830fb2 under a virtual display on Linux, with no
      window manager, real key presses, and stand-ins for the agent, for the workspace's server and for the overview's
      page. It saw 29 things working, 7 wrong and 10 not seen. Five of the seven were fixed by one builder, a commit each: the
      `Projects` row's reason cut at the pane's edge, the command that joins a workspace with it
      (36b288f5d, PROJECTS-ROW-REASON-CUT-AT-THE-PANE-EDGE); the status line saying that a place was not opened while it
      was open (488e12d64, PLACE-NOT-OPENED-SAID-OVER-AN-OPEN-PLACE); the file keys silent on a place's row (ee1074423,
      PROJECTS-TREE-KEYS-SILENT-ON-A-PLACE); a closed place that did not say which key lists it (adf8056fb,
      CLOSED-PLACE-ROW-SAID-NOTHING-UNTIL-THE-TREE-CHANGED); and the help over the overview titled as the preview's
      (e92fc3419, HELP-OVER-THE-OVERVIEW-TITLED-PREVIEW-TEXT). The sixth, a tree that stayed wrong after the workspace's
      server came back, was fixed by another builder (8ff35743b, PROJECTS-TREE-STAYED-STALE-AFTER-THE-SERVER-CAME-BACK): the
      hub's daemon tells each window that its answer may have changed. Its builder saw the reported order run right in
      three runs of three in the built window, before the commit was moved onto the page's; 048b76f5b mends a test of a
      restarted link that looked too early. The seventh, a line of the program's own state on the status line when the
      Terminal drawer opens, was still on this branch when this was written, and went with its next merge of `main`, at b641854ca.
    - The two red gates. The whole local gate at 5c7830fb2 failed on a test that compared measured times
      (PROJECT-TREE-GROWTH-TEST-MEASURED-TIME), which bece8894f replaced with a count of steps. The whole local gate at
      8033503d6 failed on one test of the page server alone, 1,849 of its shard passing: two tests had written the same
      made-up owner number for their page grants, and the cleanup of one ended the grant of the other
      (PAGE-GRANT-TESTS-SHARED-AN-OWNER). a181066ca takes one of the numbers from a counter and adds a test that fails on a
      number written in two places. No person could meet it: the daemon takes every owner from one counter.
    - The release's own page in the overview. The op `projects.page` and its grant, 4f0a5fed4 and d815bc48a; the overview
      showing the page of the hub's release with no setting, b95254493; a link that leaves the page opened in the browser,
      2e80ba2fa; the page, 7874452ab to ba2ca4f86 (5); and a window's test that runs the shipped page through the web view helper,
      8c9d21b5e. It had no separate review; its builder ran it in the built window under a virtual display on Linux, the
      page beside the tree among what it saw. The maintainer decided on 2026-12-21 that the page's source is added to this
      public repository, with plain names.
    - The page's first three deliveries, by the session that writes it. The first was the page whole, 41 files: eleven that are
      served, 29 of its tests and its contract, to which the builder added one sentence, with 363 worked cases
      (7874452ab to ba2ca4f86). The second changed the page and its browser check: with the keys in the tree the first click on a link,
      a tab or a button only gave the page the keys, as that session saw in the built window in 7 clicks of 7, and now it
      acts (acb5d164b, whose entry in `docs/defects.md` is Closed). The third changed the form that adds a place: it
      offers the roles results and references, and a folder is sent as data unless a role is chosen, with seven more cases,
      370 in all (19b12bf1a). What stays open of it is PLACE-OF-ANOTHER-ROLE-HAS-NO-ROW-IN-THE-TREE.
    - The fourth delivery and the rebuilt commits, 2026-12-22. The samples and the cases of the page had carried given names
      for their invented people. The page's source was delivered again with a role word for every person in them, and
      the branch's commits from the page's first (7874452ab) to 19b12bf1a were rebuilt from it before any push, so that no
      commit holds a person's given name. The proof, as the builder ran it: each of the eleven names counts 0 over the
      whole history of the range, files and messages; the worked cases pass at the page's three states, 363, 363 and 370;
      and the files that are served did not change. Eight titles were reworded where they leaned on a pronoun. The commit
      that added the page was then split into five, 7874452ab to ba2ca4f86, before any push too, because the repository's
      pre-push check reads a commit in parts and refuses one too large to read; the tree at the tip is unchanged, and each
      of the five builds with the page's unit tests passing (130, 132, 132, 132 and 133, as its builder ran them).
    - The window operated again, 2026-12-22, at the last commit before the rebuild, whose new names change no behavior: a
      debug build under a virtual display on Linux, with no home page set and a stand-in for the workspace's server. The
      session saw 20 things working, 4 wrong and 6 not seen. The six fixes of the first run were seen working, the tree
      after the server's return in 3 runs of 3. With the keys in the tree, 18 first clicks of 18 on the page acted: a link
      that leaves it 4, a tab 4, a task taken 3, the Queue and Tasks buttons 4 and a project's card 3. Three of the four
      seen wrong are the page's: PAGE-READY-LIST-RUNS-TITLE-INTO-PERSON, PAGE-TOP-BAR-DOES-NOT-FIT-BESIDE-A-DRAWER and
      PAGE-TASKS-DRAWER-CUTS-A-LONG-ADDRESS; the fourth is the Terminal drawer's line, told above. Not seen: a question
      in the Queue and an answer from it; Windows and macOS; the real server, and a real Claude or Codex; a window
      manager, or another program taking the keys; the crash of the web view helper that the run's setting avoids; and
      the page's other forms.
    - The checks, as the builders reported them, none failing. Before the rebuild, at the commit that is now 048b76f5b:
      the window's unit tests, 1,812; the State fixtures under a virtual display, 189, twice; the daemon's unit suite,
      2,071, twice, and every daemon integration target; shared 151 and wire 226; the lints; and the Windows and macOS
      cross-checks. At 19b12bf1a: the window's unit tests, 1,812; the State fixtures, 190, twice; the daemon's unit
      suite, 2,071, and its page channel target, 44; wire 226; the lints; and the cross-checks. The page's worked cases
      were run again in node for this record at its three commits; its browser check, 144 checks, was run by its own
      session.
    - The whole local gate was green on b034b66fd, the last of the three records commits on top of 19b12bf1a, at 01:52 on
      2026-12-22 (388 s): both of its verdicts passed, the test jobs' and the user-manager suites'. The page's worked cases
      ran in it with the daemon's unit tests. It compiles the tests that need a display and does not run them.
    - Not proven: any person's use; the page in the Windows view, which no one has run; a window of the branch on macOS,
      where no web view is made; the real server of the shared workspace and a real agent in a project's chat.
- Projects mode on the branch `line/0.8`, its next batch, 2026-12-22: two deliveries of the page's source and a merge of
    `main`, a0123f7f7, 6ddd03621 and 38113134a, on d4aef5766, not on `main`. None of the three had a separate review: the
    page's source is written, reviewed and tested by its own session, outside this repository, and the builder who takes
    a delivery reads its difference whole and runs it here; the merge was read by the session that made it.
    - The fifth delivery, a0123f7f7. The three faults of the page that the second operated run had seen are fixed: a space
      between a task's title and its person in the list of tasks ready to check
      (PAGE-READY-LIST-RUNS-TITLE-INTO-PERSON), a top bar that takes a second line beside an open drawer of the window
      (PAGE-TOP-BAR-DOES-NOT-FIT-BESIDE-A-DRAWER), and a long address that wraps in the Tasks drawer
      (PAGE-TASKS-DRAWER-CUTS-A-LONG-ADDRESS). Two more came with it: the number on the Tasks button had followed the last
      list asked for (PAGE-TASKS-COUNT-FOLLOWED-THE-LIST), and the page of the Sandbox drew the line of the projects' cards
      above its own (PAGE-SANDBOX-SHOWED-THE-LINE-OF-CARDS). Its builder saw each in the built window under a virtual
      display on Linux, beside the page as it was before, and nine first clicks of nine act, and filed two more faults
      seen there. The page's browser check was run here, 163 checks; its worked cases stay 370.
    - The sixth delivery, 6ddd03621, answers one of those two: the buttons New project and Add a goal can be read while
      their forms are open (PAGE-FORM-BUTTON-LOSES-ITS-WORDS-WHILE-OPEN). Seen on both in the built window by the same
      builder; the browser check, 172 checks, now holds the contrast of the words of every button that opens a form or a
      list. The other is open: PAGE-QUEUE-COVERS-THE-SANDBOX-CARD.
    - The merge of `main` at b641854ca, 38113134a: the thirty-six commits of the landing of the night of 2026-12-21, whose
      own record stands above. What met: the records, where each entry of the defects list stands once; the State
      fixtures' list, whose count is 124; and the last-key cell, which shows a key that scrolls the preview as `main` has
      it, after the overview's rule that a key acts on nothing beneath it. Two things met with no conflict in the text.
      `main` asks for the formulas of a page under a full-height drawer, so that the uncover finds them drawn; the
      overview covers the pane too, so the same rule holds under it now, with a fixture extended for it and seen red
      without it. And each side had given a new test of the page grants the same made-up owner number, which failed two of
      the daemon's tests; the branch's has another now. The branch's tests no longer set the variable that keeps the web
      view helper off the accessibility bus, since the helper does it itself.
    - The checks at the merge, as its builder reported them, none failing: the window's unit tests, 1,832; the State
      fixtures under a virtual display, 198, twice, without that variable; the web view helper's display suite, 48; the
      daemon's unit suite, 2,079, and every daemon integration target; shared 151, wire 226 and topology 88; the lints; the
      Windows and macOS cross-checks; and 60 shell suites, and 44 under bash 3.2.
    - The built window at the merge, looked at by the same builder under a virtual display on Linux: the overview beside
      the tree with first clicks acting; the tree correcting itself with no key pressed after the workspace's server went
      away and came back; the Terminal drawer with a clean status line, and a new shell at its next opening after its
      shell had ended; the home page's key from the page; formulas in a table's cells; and a formula with a mistake shown
      as its source. No session has operated the merged window through a whole list, as the two runs above did.
    - The whole local gate was green on 73984627f, the records commit on top of the merge, at 04:26 on 2026-12-22 (398 s):
      both of its verdicts passed, the test jobs' and the user-manager suites'. The page's worked cases ran in it with the
      daemon's unit tests. It compiles the tests that need a display and does not run them.
    - The times of the builds were not kept. Not proven: any person's use; anything of the branch on Windows or macOS past
      compiling, but for what the records above name; the real server of the shared workspace; and a real agent in a
      project's chat.
- `Primary+p`, the key into Projects mode and out of it, on the branch `line/0.8`, 2026-12-22, not on `main`. The maintainer,
    after using the mode on a Windows computer that day, asked for one key that goes in and out of it.
    - `projects.toggle` acts from every pane, the agent pane, the drawers, an editor and a page included. In, the keys are
      the tree's, as `p` leaves them. Out, the shown session is in the mode it has beneath this one, which the navigation
      already kept, and the keys are in the pane that had them at the entry, which is the one new fact held. In the Help
      drawer the chord still prints the cheat sheet, and at a question, a prompt or the folder picker their own keys rule.
      A program in a terminal no longer gets `Ctrl+p`; the manual says so, and that the Up arrow does the same in most.
    - Tests, red without the change: one unit test of where the chord resolves, and one State fixture under a virtual
      display on Linux that goes in and out from the tree, the preview, the agent pane, a drawer and the overview with the
      keys, over a session shown meanwhile, held, and at a question. The window's unit tests passed, 1,837, and the State
      fixtures, 207, of which the few that need the web view helper beside the test were skipped.
    - Limit: a drawer at full height comes back at its own height.
- No session strip in Projects mode, on the branch `line/0.8`, 2026-12-22, not on `main`, asked by the maintainer the same
    day. The tree lists the sessions, so while the mode shows the strip is not drawn and the panes have its rows (one at the
    default text size); every way out of the mode brings it back with its scroll.
    - An agent pane under the overview is sent no size, where it had followed the pane's, so an in and an out tells its
      program nothing. Beside an open drawer the overview covers the preview alone, so the agent pane is drawn and takes
      the new height.
    - What a person loses: the strip showed each session's state at a glance. In the mode a session's state shows on its
      row where the row is open, and the overview's Queue counts the questions that wait.
    - Tests: one State fixture, red with the strip kept and red again with the size sent to the covered pane. The window's
      unit tests passed, 1,837, the State fixtures, 208, and the three lints.
    - The built window with this and the key before it, looked at by its builder under a virtual display on Linux with real
      key presses: in and out from the tree, the preview, the agent pane, the Terminal drawer and the overview with the keys,
      over a shell whose typed, unsent line was there afterward and could be typed on; a program that logs each size it is
      told was told none over six ins and outs; a held key acted once; a session shown in the mode came back in its own
      mode; the Help drawer printed its cheat sheet; over the home page the key did nothing; and a click in the last row of
      the panes gave the overview the keys. Not run on Windows or macOS; the Windows build of the window was compiled.
- The order to run Julia in the session's REPL, on the branch `line/0.8`, 2026-12-23, not on `main`. The line a session is
    told at its start said it can use the workspace's persistent REPL. In a benchmark a mild sentence among other rules was
    kept in none of 5 runs, and a firm rule in the same place in 4 of 5, so the line is an order now.
    - Both forms of the start print it: every Julia run in the workspace goes through the REPL, one-line checks and test
      runs too, with four exceptions that need a fresh process (a stand-in for real code, a measurement of Julia's own
      start, code of another checkout or project, parallel or long jobs). It is printed only in a row. A session outside
      any row, which has no REPL, was told of one before and is told nothing now. A Codex row on Windows gets its own line,
      as before.
    - The `julia-repl` skill opens with the same rule and the same four cases, and no longer sends parse checks to
      `julia -e`. On `busy` it says to wait a little and ask again. Two of its statements that the code contradicted are
      corrected: `--fresh` restarts into the workspace's project, not the file's, and the REPL does not end with the daemon.
      The first of the two is corrected wherever else it was stated: the manual, the messaging skill, the words of `sot-fe`,
      the run-file example, and comments of the protocol, the daemon, the window and the REPL's own program.
    - Test, red without the change: one unit test of both forms, in a row and outside one.
    - Not proven: that a session keeps the order in use. The benchmark's rule named two exceptions, and this one names four.
- A narrower terminal wraps its history again, on the branch `line/0.8`, 2026-12-23, not on `main`
    (TERMINAL-FEWER-COLUMNS-CUT-LINES, Closed). Until then a pane made narrower, or a narrower window on the same session,
    cut the right end of every line of the history for good.
    - The rule, in the vt100 fork's `Grid::set_size`: at another width the rows the terminal wrapped are joined and each
      line is split again, after the rows that leave the top in the same resize have gone into the history whole. The
      screen's rows are cut one for one as before, because programs count them. The form in which each cut row keeps its
      unseen end was tried and left out: it gains only in a shell, and brings old letters back in a row edited after the cut.
    - Tests: six in the fork, one for each rule, and one in the capsule with a real supervisor, in which a window of 200
      columns sees 60 lines of 150 characters and leaves and one of 70 finds every line of its history whole. Red without the
      change: that one and five of the six. The sixth, that the screen's rows are cut one for one, guards what did not
      change. Two tests that stated the old rule state the new one.
    - The checks, none failing: the fork's tests, 201; the capsule's, 273; the wake's, 51; the daemon's
      sessions, 67; the window's unit tests, 1,882; the State fixtures under a virtual display on Linux, 204; the defects
      check; and the three lints. A random run of 55 s beside the code before the change, not committed: 35,330 runs and 415,452 changes of width with the same screen, cursor, colors and wrap flags
      and no text of the history lost. There and back, the rows of the history differed in 268 of 93,161 tries, in the
      eleven looked at by one blank cell before a wide character or one blank wrapped row. 5,000 full rows of 203 columns
      took 10 ms to wrap at 69.
    - The built window, looked at by its builder under a virtual display on Linux with real key presses, over a stand-in for
      an agent that lays out its own text: 100 long paragraphs printed in a wide agent pane were whole in the narrow one and
      back in their old rows in the wide one, to the first; a second, narrower window on the session found the paragraphs its
      200 rows hold whole, and the first window's history was as it had been; and the Terminal drawer's lines were whole
      after a larger text size, but for those that stood on its screen, while a view scrolled back stayed at its line
      through two text sizes and two window widths.
    - Not run: a real agent program at a change of width, and Windows and macOS. First use: a Claude Code session, started
      after the update, opened on a narrower computer.
- Four faults of Projects mode, on the branch `line/0.8`, 2026-12-23, not on `main`, in four commits, one for each. A session
    operating the built window that day had seen three of them, and the fourth had been known since 2026-12-21.
    - A sentence typed in the tree changed the way out of the mode (SENTENCE-IN-THE-TREE-CHANGED-THE-WAY-OUT-OF-PROJECTS-MODE,
      Closed): what the first letters changed is put back whole.
    - A session first shown from the mode had a blank preview (SESSION-FIRST-SHOWN-FROM-PROJECTS-MODE-HAD-A-BLANK-PREVIEW,
      Closed): its Files tree is read beneath the mode and the row it opens on is previewed once.
    - The overview stayed away after the hub's return (OVERVIEW-STAYED-AWAY-AFTER-THE-HUBS-RETURN, Closed): the field that held
      the view's end is removed, and the end is a value of what is known of the hub's page.
    - Words typed in the overview's page and not sent were lost when the mode was left
      (OVERVIEW-UNSENT-TEXT-LOST-AT-THE-MODES-END, Closed): the emptying of the view is removed.
    - Tests: three new State fixtures and one rewritten, each red with its change taken out, and the walk through the real web
      view helper, which now leaves the mode and enters it again.
    - The built window, looked at by its builder under a virtual display on Linux with no window manager and real key presses,
      with a stand-in for the workspace's server: each report's steps three times or more, and the key in and out from the
      tree, a page, an unsaved edit and a filled window.
    - Not run: Windows and macOS, a window manager, and the real workspace server.
- The overview's page may keep the Ctrl+Arrow keys, on the branch `line/0.8`, 2026-12-23, not on `main`. The
    maintainer asked that day to move along the Queue with Ctrl+Up and Ctrl+Down, to open a card's decision page with
    Ctrl+Right and to shut it with Ctrl+Left. The Queue is a drawer of the overview's page, and the window took all four keys
    from any page before the page saw them.
    - The rule: a title that ends with ` (arrows: <names>)` leaves the named arrows, with Ctrl alone, to the page while it
      stands. Only the overview's view reads its title so. A press stays until its release with the one that got it. The web
      view contract's guarantee 21 has it whole. The shipped page names them since the next change.
    - The window and its web view helper speak protocol 2, since the message that opens a page carries the permission.
    - Tests: the title's grammar, four with the helper under a virtual display, three assertions in the State fixtures, and
      one desktop test for Windows, compiled and not run. Five ways of breaking the helper's rule each turned one or more of
      the four red. The helper's tests passed whole, 63, 11 and 1, with the crate's 28; the window's unit tests, 1,837; the
      State fixtures, none failing; the three lints; and the defects check.
    - The built window, looked at by its builder under a virtual display on Linux with real key presses and a stand-in page
      that sets the title and prints its keys: with none named the window took all four, with three named the page got those
      three and Ctrl+Left went to the tree, and with four named the page got all four and Escape went to the tree. Ctrl+Right
      held from the tree gave the page the keys and none of its repeats. The same page in the preview got none of the four
      under any of the three titles.
    - Not run: Windows, and the shipped page with its Queue.
- Tests of the wake and the mail that a stalled process no longer decides, on the branch `line/0.8`, 2026-12-23, not on
    `main` (WAKE-AND-MAIL-TESTS-RACE-A-FIXED-TIME, narrowed). A test counts as mended when the old one was red and the new
    one green under the same stall, put in by hand: 83 tests, where the entry had counted sixteen.
    - The seam: platform's hold folder may hold a clock, which stands still until the test moves it. The daemon's row client,
      the wake's wait for its typed line, the containment's child waits (the Codex queue request among them) and the hub's
      offer to a linked daemon read their bounds there in a debug build whose test holds one, and on the system's clock
      everywhere else. Five new hold points, none of which holds unless armed: a tick's start, the typed line, a filing's wait, a try of a held registry lock,
      and a link's answered hello.
    - The rest is in the tests. A stand-in draws, or its connection ends, when the test says so, where it slept some seconds;
      an attempt at a working session is held until its spinner has moved; three rows are shown to be checked together by all
      three attempts being held at once, where the times of their lines were compared; the stand-in has drawn before anything
      is typed at it; and a test whose inbox lock nothing holds tries it once and waits for nothing.
    - Each mended test was red again with the rule it guards broken in the product. One gap found so and left:
      `the_budget_counts_bytes_not_characters` stays green when a poll counts characters.
    - Left, and named in the entry with the reason: the tests that measure a time a person waits, one that runs under the
      reader's own wait, three waits that only end a hung test, and one of the chat's.
    - The checks, on a Linux build server, each once alone and once beside 60 busy loops, none failing: platform's tests, 249;
      the containment's, 34; `comm_file`, `hub_link`, `comm_send` and `comm_cli`; `comm_wake`, 51; and the
      daemon's unit tests, 2,083. Once: the daemon's sessions, 68, and the three lints.
    - Not run: macOS and Windows, whose code was linted from Linux; and a stopped session supervisor, whose waits are read on
      the same clock.
    - Not run: Windows.
- The Queue's keys and its decision pages, on the branch `line/0.8`, 2026-12-23, not on `main`: the overview page's half of the
    change before it, delivered by the page's author. In the Queue, Ctrl+Up and Ctrl+Down go along the cards, Ctrl+Right shows the
    card's decision page inside the overview, where it had opened outside it, and Ctrl+Left shuts it. The answer is
    still given on the card.
    - The page is framed. The overview's content policy goes from framing nothing to framing its own origin. What is framed is
      what the verb `open` answers with `embed`, which the daemon serves in a sandbox, so it cannot read the overview or post as
      it. The daemon's test of that now posts at the overview's address as well.
    - One fault was found in the built window and is fixed in the page, by one condition. After the keys had gone to the tree and come back
      to the Queue, an answer lost them to the project cards, so the next Ctrl+Down did nothing in the Queue. The answered
      card's button is disabled as the answer is sent, and the page took its lost focus for a leaving. Its check has a case for
      it, red before.
    - The checks, none failing: the page's worked cases, 370, and its checks in a headless browser, 222; the daemon's page
      tests, 136 and 44; the window's unit tests, 1,837; the State fixtures, 207, the two of the shipped page through the real
      web view helper among them; the three lints; and the defects check.
    - The built window, looked at by its builder under a virtual display on Linux with real key presses, with no window
      manager and then under mutter, with five made-up questions, one of them with a real decision page: the four keys with
      and without a page shown; Ctrl+Left twice from a shown page, to the cards and then to the tree; a first click from the tree
      into the Queue and into a shown page, and the keys after it; the page scrolled by the wheel to its end; a card with
      no page; the mode left and entered with a page shown; Escape; Ctrl+Right held; and an answer, which reached a stand-in
      for an agent. In a window 1,000 pixels wide, without a window manager only, the page stands below the Queue.
    - Limit: text selected in the shown page is not copied, since the keys stay on the card.
    - Not run: Windows, a real agent's question, and a window on another computer than the hub's.
- The agent pane keeps its line through a change of size, on the branch `line/0.8`, 2026-12-23, not on `main`
    (AGENT-PANE-RESIZE-LOST-THE-PLACE, Closed). A removal: the pane reset its view to the live tail at every new size, which
    the emulator's own rule had made needless the same day. It and the Terminal drawer now go by that one rule.
    - Product 5 lines in, 9 out; tests 33 in, 8 out: one new test, and three that stated the reset state the new rule. All
      four are red without the change.
    - In the built window under a virtual display on Linux with real key presses, over 60 lines of about 190 characters: a
      view scrolled back kept its line through a larger text and back, the pane filling the window and undone, and a
      narrower window and back, 3 of 3 rounds; a typed letter returned to the newest line. The window before the change
      jumped at the first change of size.
- The session keys act while a file is open in edit mode, on the branch `line/0.8`, 2026-12-23, not on `main`
    (SESSION-KEYS-DEAD-WHILE-A-FILE-IS-EDITED, Closed). A removal: a lock over every pane while an edit was open, kept in two
    places, which protected nothing, since a switch parks the edit with its row, as Enter in the Sessions list did all along.
    - Product 25 lines in, 29 out, most of them one indentation less; tests 48 in, 7 out: one State fixture, red with the lock.
    - In the built window under a virtual display on Linux with real key presses, 3 of 3 rounds: from the tree, the agent pane
      and a row of Projects mode the keys switched, the unsaved words were there at each return, and in the editor the keys
      moved its selection. In the window before the change none of these switched.
    - Found by reading and left open: EDIT-SAVE-ANSWERED-AFTER-A-SWITCH.
- A chord held from a page acts once, on the branch `line/0.8`, 2026-12-23, not on `main`
    (CHORD-HELD-FROM-A-PAGE-ACTED-TWICE, Closed). The keyboard comes to the window with the chord's key still down, and winit on
    X11 marks the next repeat as a new press. The window now keeps the keys the system names as down at that moment.
    - No removal does it: the wrong mark is the windowing library's, and the keyboard has to leave a page that is hidden. One
      owner across the helper and the window was weighed, the helper telling the window which key is still down: it needs a new
      line between the two and an order between that line and the system's key events. The system already tells both sides.
    - Product 18 lines in, 2 out, in the window alone; tests 22 in: one unit test, red with the rule left out.
    - In the built window under a virtual display on Linux with real key presses, with no window manager and under mutter, three
      chords, five places, three lengths of hold and two quick presses, 3 times each: 312 of 312 as they should be.
    - The checks of the three landings together, none failing: the window's unit tests, 1,839; the State fixtures with the web
      view helper, 205; the three lints; the defects check. The attach client and the web view are not touched.
- A save's answer settles the edit that asked, with the text it sent, on `main`, 2026-12-23
    (EDIT-SAVE-ANSWERED-AFTER-A-SWITCH, Closed). The answer marked the edit on screen as saved with all it then held.
    - The text and the session travel with the pending request, not with the edit, so an answer that never comes leaves nothing
      behind and two saves on the way are each settled by their own text. The wire is unchanged; the golden of the transport's
      events gains the two fields in two rows.
    - Tests: one of the editor, one of the transport and one State fixture, each red with its rule left out.
    - In the built window under a virtual display on Linux with real key presses, the daemon's answer held back by a stand-in,
      3 of 3 rounds of each case were right, and the files on disk held what was saved. A window built from `main` said
      `clean` over two unsaved letters and Escape dropped them.
    - Found by reading and left open: EDIT-SECOND-SAVE-REFUSED-BY-THE-FIRST.
- Replies in the person's threads count, on the branch `line/0.8`, 2026-12-23, not on `main`: step 12 of the counts' plan of
    2026-12-16, built after the maintainer reported that day that he had never seen the count work. Another member's reply counts in a
    thread the person started or replied in, against that thread's own mark; the thread's view in the Chat panel and the
    person's own reply clear it. A session's posts and replies never count, as decided on 2026-12-15, and one function says so.
    - Product 172 lines in, 64 out, against a plan of 45 to 60; tests 227 in, 38 out. The plan had missed two things. The
      replies are a number of their own on the wire, since the window draws no posts for a channel whose newest post it shows and
      no thread is read there, and since a window of the last release could never clear them. And an open thread reads the
      replies made after it was opened, which nothing did, so that one left open goes on clearing.
    - Found in the look and left open: COUNT-GRAY-WHILE-ITS-ROW-SPILLS.
- Reading a channel in Slack clears its count, on the branch `line/0.8`, 2026-12-23, not on `main`: step 9 of the same plan
    (CHAT-COUNT-IGNORES-SLACK-READS-AND-REPLIES, Closed). While a channel shows new posts the hub asks Slack for the person's read
    marker of it; a login without the two read permissions keeps its token and goes on posting, and the Chat panel's foot
    says what is missing.
    - The call had been written on 2026-12-16 and taken out on 2026-12-17 because nothing used it; it is back with its two tests.
    - Product 171 lines in, 22 out, against a plan of 90 to 115; tests about 277 in, the plan's done-test cases 5 to 7 among them.
    - In the built window under a virtual display on Linux with real key presses, a stand-in for the workspace's server and the
      tests' fake Slack behind a daemon built for that: the person posted, another member answered in the thread, and the
      number showed in the strip, the Sessions list and the total; the next-posts key went there and showed the panel; the open
      thread cleared it and went on clearing a second answer; the marker moved at the fake Slack cleared a post; the same in
      Projects mode; and the foot's words for a login refused the permissions.
    - Checks after both, none failing: the chat crate's tests, 332; the protocol's, 226; the daemon's chat tests, 272; the
      window's unit tests, 1,842; the State fixtures, 212; the three lints; the defects check.
    - Not run: real Slack (the plan's three hand checks P1a, P1b and P1c), Windows and macOS.
- Every unread post counts, a session's included, on the branch `line/0.8`, 2026-12-24, not on `main`: the maintainer's decision of
    that day, which replaces the one that a session's reply does not count. Every post and reply but the person's own counts,
    whoever made it, and a reply that mentions the person counts in a thread they never posted in and makes the thread theirs
    from there on, within the same bound of threads.
    - The function that said whose posts count is gone, with nothing in its place.
    - The ways in, checked through the daemon's chat with the fake Slack: the socket's events and the read after a reconnect give
      the counter a session's text posts and file shares. A pass of a channel that delivers mail did not, since it hands over mail
      alone, and such a channel was left out of the read after a reconnect. It is read now as every other is, which removes the
      function that left it out and costs one read of Slack for each such channel at each reconnect. A session's reply made while
      the socket was down is still counted nowhere.
    - Product 32 lines in, 37 out, comments included; tests 116 in, 52 out. Each rule's test was red before the change, and so was
      the one for a delivering channel with the two rules alone.
    - Checks, none failing: the chat crate's tests, 333; the protocol's, 226; the daemon's chat tests, 271; the three lints; the
      defects check.
    - Not run: real Slack, so the form of its event for a session's file share, and whether a post made under the person's own
      token carries the app's `bot_id` (it would then count as an app's), are not known; and no window, which is not changed.
- Eight tests of the daemon that a loaded computer turned red, on the branch `line/0.8`, 2026-12-24, not on `main`: a whole local
    gate at a load of 80 to 104 on 64 threads failed them, with no fault in the product. Tests only.
    - Seven ask `git` about a row's folder under the product's 5 s. `git` was not slow: it took under 0.2 s in every call timed.
      The daemon's process starts its children one at a time, a start took 81 ms in the middle case at that load, and a `git` answered
      after up to 7 s, its start in line behind those of the tests beside it. The same tests run by themselves passed at the same load. They now give a
      folder 60 s, from one constant, and so do the tests that open a place; the op itself is still asked for its refusals.
      The product's bound and the tests of it are as they were (ROW-FOLDER-BOUND-SPENT-WAITING-FOR-A-START, a note).
    - One wanted the sampler's four samples to be the stream's first four writes. It now wants each to be a write's newest, rising,
      since a sampler that falls behind skips some, as it should.
    - With a stand-in `git` of 6 s, 8 of the 73 tests of the two modules failed before and none after. The daemon's test shard
      that holds them failed 5 to 8 of them in four runs of five at a load of 88 to 108, and none in three runs after at 64 to 107.
    - Checks at a load of 64 to 107: the two modules 5 times and the monitor's 8 times, none failing; the three lints; the defects check.
    - Left, each red in some of those eight shard runs and not changed: two of the chat counts' tests, whose wait is 5 s
      (CHAT-COUNTS-TEST-BOUND-UNDER-LOAD), in two runs; two of `pages/site/links_tests.rs`, one of `pages/site/verbs_tests.rs` and
      `the_registry_lock_is_held_through_the_append`, in one run each.
    - Then, in the next gate, a chat counts' test still, with 60 s to wait, and mended: it threw away an event told before a reply,
      an order that load only makes likelier (CHAT-COUNTS-TEST-BOUND-UNDER-LOAD, Closed).
    - And one fault of the product: a sampler that ended before it took its script was logged without its reason
      (MONITOR-DEATH-SAID-BROKEN-PIPE, Closed). Its test is red without the fix, which is one line.
    - The third gate, at a load of up to 100, passed all but two of its 114 jobs, both red in tests alone. Three shell suites
      piped a text into a `grep -q` under `pipefail`, which fails at random when the reader ends first; they read a here-string
      now. And a capsule test gave a program 10 s to stop writing; it has 60.
- The end of a message stays above the Chat panel's prompt, on the branch `line/0.8`, 2026-12-24, not on `main`
    (CHAT-MESSAGE-END-CUT-AT-THE-PROMPT, Closed), after the maintainer reported that day that a thread's message is cut off
    there. Up and Down read through a marked message taller than the panel, and the end of the marked message, once shown, is
    not covered by a draft that grows, a lower panel or larger text.
    - The first cause was known from reading, and the maintainer's window confirmed it: PageDown showed the rest. The second, the
      growing draft, was found by operating the window before the change.
    - Product 64 lines in, 31 out; tests 142 in, 5 out: three unit tests, each rule red when left out, and two older tests that
      counted presses across a tall message now press until they reach theirs.
    - In the built window under a virtual display on Linux with real key presses, at 2880 by 1800 and scale 2, with the tests' fake
      Slack: a thread with a reply of 34 lines and one with short replies, opened from the channel and by the next-posts key, Up and
      Down, drafts of one, three and five lines, arrivals, full height, a smaller window and three text sizes. Before the change
      the end was cut after Up on the long reply and after each of five Downs that followed, there with larger text too, and,
      with a marked short reply at the prompt, by a draft of three lines and by larger text; after it in none of these.
    - Checks, none failing: the window's unit tests, 1,847; the State fixtures, 209, without the web view helper, whose four
      fixtures were skipped; the three lints; the defects check. Not run: Windows and macOS.
- Reading a thread in Slack clears its new replies, on the branch `line/0.8`, 2026-12-25, not on `main`
    (CHAT-COUNT-KEPT-A-THREAD-READ-IN-SLACK, Closed), after the maintainer reported that day that the counts do not go down when
    messages are read elsewhere. The hub's question to Slack of how far the person has read, asked of a channel since 2026-12-23,
    is asked of a thread too.
    - The premise was measured against real Slack before the build: a thread's first message, read under the person's token,
      carries the time they have read to, and reading alone moves it. The contract had said that Slack documents no such marker.
    - No second mechanism: what was kept of a channel's last answer is kept of each place the counter already has, and one
      function chooses the next to ask. A missing permission is kept once for each of the two kinds of question, in place of
      a mark written into every channel, so a thread counted later waits with the others.
    - The Slack app asks for two more user permissions, so the words that say what the app can read, in the panel's first step
      and in the manual, changed with it. The manual's pictures of the panel's steps 1 and 2 were not taken again.
    - Found in review and mended before the landing: the panel went on saying that the threads' permissions are missing after they
      were added, since the window kept the words and the hub, with the replies read, had nothing left to say of the channel. The
      window keeps them no more. And a login with one permission of a pair could have one channel refused again and again and
      another never asked about; of the places due together the one asked longest ago is now first.
    - Left as it was: the words about a channel's own two permissions are kept, since showing the channel clears its count, so they
      stay after the permissions are added until a new post of the channel is counted, or the window is started again.
    - Product 135 lines in, 70 out, comments included; tests 305 in, 53 out. Each rule's test was seen red with the rule left out.
    - Checks, none failing: the chat crate's tests, 339; the protocol's, 226; the daemon's chat tests, 273; the window's Chat
      panel tests, 334; the three lints; the defects check.
    - Not run: real Slack with the changed hub, a window on a screen, Windows and macOS.
- The daemon watches the files of the sessions a window shows, and no others, on the branch `line/0.8`, 2026-12-25, not on `main`
    (SESSIONS-WITHOUT-FILE-WATCHERS-PAST-THE-SYSTEMS-LIMIT, Closed), after a session saw that day that 10 of 70 sessions had no
    live refresh, the system's limit on watchers being spent.
    - The start of every session's watcher is gone, with the bus the registry kept for it and the memory of a failed start. The
      connection holds the watcher of the session it shows and the row knows it weakly. The walk knows it weakly too, which
      replaces the stop flag and its poll every half second.
    - The gap this opens, a change between what a window reads at a switch and the walk's coming to that folder, is closed by order and
      by no second look: the read watches its one folder first, with the exceptions files' contract names. No new word on the wire,
      and the window is not changed.
    - The walk now runs at every switch, and on macOS each folder added stops the one event stream and starts another, losing what
      falls between, so the walk adds its folders in batches. One recursive watch of the root would start that stream once, but without
      a second filter by folder in the callback it would send every change under a home folder, past the budget too, through the
      dispatcher, and with one it would be a path of its own for macOS that no test here runs.
    - Measured on a shared Linux server, before the walk had batches, with a real daemon: a local folder of 3,061 folders was walked
      in 0.14 to 0.16 s, a network one of 3,315 in 2.0 s and then 0.7 to 0.8 s; the tree's root was answered in 1 to 7 ms during the
      walk; a walk let go in its middle had freed its instance within 50 ms. The walk alone, in batches and then one folder at a
      time: a local tree of 4,137 folders in 0.17 to 0.19 s and 0.23 to 0.24 s, the network one in 0.70 to 0.76 s and 0.81 to
      0.89 s; it adds the first in 19 batches and the second in 14.
    - Product 299 lines in, 232 out, comments included; tests 351 in, 16 out. Each rule's test was seen red with the rule left out.
    - Checks, none failing: the daemon's tests of files, rows and server, 795; the integration tests `active_frontend`, `comm_file`
      and `control_session`, 54; the three lints; the macOS cross-check; the defects check; the run with a real daemon the closed
      item tells.
    - Not run: a window on a screen, Windows and macOS.
- The Chat panel shows what is new, on the branch `line/0.8`, 2026-12-25, not on `main` (CHAT-PANEL-SHOWED-NOT-WHAT-WAS-NEW,
    Closed), after the maintainer asked that day how the panel shows which message or thread has something unread, and decided to have
    two marks: a `New` line above the first new message of the channel or the open thread, and `2 new` on a thread's line.
    - The hub's counter already held both answers. The state it tells its windows gained the time of a channel's oldest new post, and
      the threads with new replies, each with its oldest and its counts; the window counts nothing. The bound on the threads named is the
      counter's own, 64 a channel, so none is left out, and the worst state still fits a frame.
    - The line is a day's divider with another word and color, and where both fall on one message they share it. Its place is taken at a
      frame of the channel or thread read whole, before that frame tells the hub it was seen, and is kept with the watch, or with the
      thread, which end when the person leaves. That nothing was new is kept only while the newest is before the person.
    - A review of the first form found two cases without a mark: the first reply to a message read before it, since nothing raises a held
      message's reply count, and a post that came while the person was scrolled up, in a thread or disconnected, since the place was taken
      once for the whole visit. The thread's line now counts the larger of the two numbers, and the place is asked again after each such time.
    - Product 243 lines in, 53 out, comments included; tests 376 in, 19 out. Each rule's test was seen red with the rule left out.
    - In the built window under a virtual display on Linux with real key presses, at 2880 by 1800 and scale 2, with the tests' fake Slack:
      two new posts and a thread with two new replies, before the panel was opened, with it open, in the thread, after reading, and after
      leaving and coming back; a message that came while the panel was shown; a first reply and two more while the person looked at the
      channel; two posts while a thread was open; a post while the reader was scrolled up; a mention; a channel whose first message was new; and a panel of
      a quarter of the window's width, where the words wrap whole.
    - Checks, none failing: the chat crate's tests, the protocol's, the daemon's chat tests and all the window's unit tests; the State
      fixtures, 209, without the web view helper, whose four fixtures were skipped; the three lints; the defects check. Not run: real
      Slack, Windows and macOS.
    - Found by that run and mended in a commit of its own: a window started while the hub holds counts told it nothing of what was read
      (CHAT-READ-NOT-TOLD-AFTER-A-WINDOWS-START, Closed). The loop's own flag is gone; the connection has one.
- One key to the Queue from any pane, on the branch `line/0.8`, 2026-12-25, not on `main`
    (QUEUE-ONLY-REACHED-FROM-PROJECTS-MODE, Closed), after the maintainer asked that day for a quick way into the questions that
    wait on them. `Ctrl+q` shows the shown session's questions, then every session's, then closes; closing the program is
    `Ctrl+Shift+q`, from a program's pane too.
    - No second view and no second owner: the overview's page is told another fragment, and its owner keeps one record more, the
      session, the pane that had the keys and the drawer. The hint that said where the old quit chord works went with what served it.
    - What the page shows for the new fragment is the page's own half, told in the next entry.
    - A decision page is framed with an origin of its own, so the page asks it to scroll by a message, and the daemon ends an
      embed's HTML documents, and no others, with the script that hears it. The sandbox and the content policy are as they were.
    - Found by checking the page's channel against the first plan: another computer's session is known to the page by its handle
      alone, with at most the text of its question, so the window names it so.
    - Product 302 lines in, 157 out, comments included; tests 509 in, 178 out. Each rule's test was seen red with the rule left out.
    - Checks, none failing: the window's unit tests, 1,847; the State fixtures, 218, the four through the web view helper among them;
      the daemon's `pages` tests, with the page channel's 44 and the page grants' 3 against a real daemon; the three lints; the defects check.
    - In the built window under a virtual display on Linux with real key presses, with a stand-in page, with no window manager and then
      under mutter: the three presses from the tree, the agent pane and it maximized, a page in the preview, the editor with unsaved
      words, the five drawers, one at full height, and Projects mode with the keys in the tree and in the overview, each closed
      back into; a held key; a click on the tree; words left in a reply; a go-to; a decision page scrolled by line, by half
      a page and by a held key; the quit question from the agent pane and over the Queue. Under mutter the agent pane, the preview, the
      Terminal drawer and Projects mode.
    - Not run: Windows and macOS, and a second real computer's session.
- The page's half of the Queue's key, on the branch `line/0.8`, 2026-12-25, not on `main`: the Projects page knows the fragments
    `#queue` and `#queue=<session>`, and shows for them the Queue alone, the cards at the left and the decision page beside them.
    - The same drawer and the same cards, so what was typed, ticked or sent is there under every fragment; a card outside the session asked for
      is hidden and kept. The Queue alone needs no workspace joined and no record read.
    - The arrow and page keys go to the open decision page as one message for each key event, which the daemon's script takes.
    - Product 157 lines in, 45 out, the page's contract among them; tests 131 in, 4 out.
    - Checks, none failing: the page's worked cases, 370; its check in a headless browser, 304; the State fixtures, 218, the two that run
      the shipped page in the web view among them; the window's unit tests, 1,847; the daemon's `pages` tests, 137, the page channel's 44 and the
      page grants' 3; the three lints.
    - In the built window under a virtual display on Linux with real key presses, the shipped page served by the built daemon, with no window
      manager and then under mutter: the three presses; the cards and the page that follows them; the page scrolled by each of the four keys,
      held too, from the card and from the reply box; words and a tick kept through the presses and a close; an answer by key, a typed one and
      one behind a tick, each typed into its session; a session with nothing waiting; the page below the cards in a narrow window (with no
      window manager alone); Projects mode with the drawer open, and its page, and back; a session gone to from its card.
    - Not run: Windows and macOS, and a second real computer's session.
- The Queue's key after its review, on the branch `line/0.8`, 2026-12-25, not on `main`: four things of the window.
    - Words typed after a click on the tree had taken the keys from the open Queue went into the shown session's prompt, by the rule that
      sends fast typing to the agent pane. That rule now leaves out the overview's place, the Queue's and Projects mode's alike; the
      contract had given the overview's to it, and the manual named only the navigation, preview and Monitor panes. A letter typed
      there does nothing.
    - Help's drawer opened over the Queue gives the keys back to the pane that had them before the Queue, where it had left them in the
      preview. A drawer that stood at full height comes back at its own.
    - Help says over the Queue that Escape closes it. With a pane maximized or a wide preview beneath, the box had named no Escape
      at all, since it counted the key for the layer that Escape does not undo there.
    - The words about the removed quit hint are gone, and the Windows view's table of window chords, a test run by hand, has `Ctrl+Shift+q`.
    - Filed: AGENT-PANE-CLICK-THEN-NO-KEYS-ON-WINDOWS, open.
    - Each rule's test was seen red with the rule left out: `a_key_counts_only_where_the_pane_takes_no_text`,
      `words_typed_over_the_queue_reach_no_agent`, `help_over_the_queue_gives_the_keys_back_to_the_pane_beneath_it` and
      `help_names_the_overview_and_a_web_page_as_what_they_are`. The table of chords has none.
    - Checks, none failing: the window's unit tests, 1,858; the State fixtures, 220, the four through the web view helper among them; the
      three lints; the defects check. In the built window under a virtual display on Linux with real key presses, with no window manager and
      the shipped page: the click on the tree and fast typing, with the agent's prompt empty after it; F1 then Escape; the help box, Escape at it, and
      Escape again.
    - Not run: Windows and macOS.
- The Queue's keys wait after the Queue has moved them, on the branch `line/0.8`, 2026-12-25, not on `main`: the page's half after the
  same review.
    - Each time the Queue put the keys on a card by itself they stood on its first answer, and D dismisses, so keys meant for something
      else answered a question: the old quit keys sent the first answer to a session, and typing that went on after its card had gone
      dismissed one question and answered another. The last is older than the key.
    - Now Enter, Space, D and Tab do nothing there until a second has gone by with no key pressed, and after a card has gone with the
      caret in its reply no plain key does anything until Ctrl with the up or down arrow, or Escape. A held key never answers. A click
      acts at once.
    - The rule is in one place, for the Queue alone and for the drawer of the overview's page.
- A project's goals and tasks are in the hub's project tree, the daemon's half, on the branch `line/0.8`, 2026-12-25, not on
    `main`, after the maintainer approved a project's goals and tasks in the window's tree that day. Nothing a person meets in the window
    changes with it: the window reads them and draws none until its own half lands.
    - They travel in the answer the tree already has, beside each node's places, so there is no new op and no second revision: a
      goal or a task that changes moved the copy's revision before this.
    - The record keeps no order for tasks, so the hub gives one, and a task whose goal was dropped is listed as of no goal, since it
      may still be open.
    - An answer past one message had been refused whole, which nothing but very many long names could reach. With goals and tasks
      a workspace used for long would reach it, so the finished are left out first, then every one, and the answer says which. In the
      test with 3,000 done tasks of the longest title and three open ones the answer is 6,358 bytes; one of 2,100 open tasks of that
      length is 957,990 bytes and is sent whole.
    - The growth test's large copy now holds a goal and two tasks for each node, and a search through the goals for each task
      fails it.
    - Product 199 lines in, 21 out, comments included; tests 362 in, 17 out. Each rule's test was seen red with the rule left out.
    - Checks, none failing: the shared crate's tests, 154; the daemon's tests of the shared workspace, 104, and of its page channel, 44;
      the protocol's, 226; the window's unit tests, 1,849, and its State fixtures, 213, with the web view helper; the lints; the Windows and
      macOS cross-checks; the defects check.
    - Not run: a window on a screen, a real shared workspace, Windows and macOS.
- A project's goals and tasks in the window's tree, the window's half, on the branch `line/0.8`, 2026-12-25, not on `main`, after the
    maintainer approved it that day. An open project lists first `Goals and tasks`: its tasks of no goal, then its goals, each onto its
    tasks. The tree shows them and changes none.
    - The maintainer decided the three choices of the plan: the group stands first; the project's own tasks stand before its goals; and a
      line goes through a finished title, where the plan had offered the state's word before it.
    - The pane's cells had no such line. It is one rectangle for each run of crossed-out cells, drawn with the borders under the text,
      so nothing in the text layer changed but that the letters' dimming and the line's are one function.
    - The page is told the goal or the task by one flag more in its address. A task's flag names the task alone.
    - The kinds of a project's rows had been listed in three functions; they are listed in one.
    - Product 170 lines in, 29 out, comments included; tests 542 in, 25 out. Each rule's test was seen red with the rule left out.
    - Checks, none failing: the window's unit tests, 1,865; its State fixtures, 221, with the web view helper; the lints; the Windows and
      macOS cross-checks; the defects check.
    - In the built window under a virtual display on Linux with real key presses, with no window manager, against a scratch hub built with the
      daemon's half, a made-up copy of a workspace and a page that shows the address it is told: the group, `No goal` and two goals opened by
      keys, the lines through the finished titles, the cursor's among them; the address on a goal, and on a task with the keys in the page; a
      window half as wide, where a long title is cut; a project with neither goals nor tasks; and a copy with 3,000 finished tasks, whose row says that
      the finished ones are left out.
    - Not run: a real shared workspace, Windows and macOS.
- What a review of a project's goals and tasks found, on the branch `line/0.8`, 2026-12-25, not on `main`. A goal dropped by somebody else took
    its tasks' rows with it, and a cursor on a late one kept its number in the whole list, which was in another project or in the Sandbox, and the
    page was told that, also while it had the keys.
    - The cursor now keeps its place in the innermost project it was in that the answer still lists, never past that project's last row. The
      place is counted from the project's own row, so rows that come or go above it move nothing. That holds for each row inside a project;
      the rows beneath a place keep their own rule, and a cursor whose projects are all gone keeps its place in the list.
    - A title of spaces alone is said by the record's id, as an empty one is. The contract said that only the cursor's row, on two systems, was
      without its line in the floating copy: it is each long row in view, on every system. The manual called the group's count a number of rows.
    - Product 21 lines in, 6 out, comments included; tests 106 in, 3 out. Each rule's test was seen red with the rule left out.
    - Checks, none failing: the window's unit tests, 1,866; its State fixtures, 224, with the web view helper; the lints; the Windows and
      macOS cross-checks; the defects check.
    - Not run: a window on a screen, Windows and macOS.
- A mail test let its held offer go before it was held, on the branch `line/0.8`, 2026-12-25, not on `main`. `an_offer_is_answered_without_waiting_behind_another`
    released the first offer as soon as the second was answered, which on a loaded computer was before the first had come to its lock wait. The release
    was then refused, and the hold it left behind ran out the wait of `a_stuck_inbox_never_holds_the_registry_lock`, which arms the same point: a gate was red in both.
    - The test now waits for the first offer to be held, with the runtime's thread free, and then lets it go. Tests alone changed.
- The page marks a goal or a task, and the Queue's keys after its first use in a built window, on the branch `line/0.8`, 2026-12-25, not on `main`: the page's author's part.
    - The page reads `goal=` and `task=` after a project's address, which the window tells since the goals and tasks are rows of the tree: it marks that one, brings it
      into view and gives it the keys where the page has them. An id it does not know marks nothing.
    - After a click into an open decision page Space pressed the first answer. It scrolls the page now, whatever button the keys are on.
    - The keys start on the recommended answer, where they had started on the first, also under another one marked as recommended. A refused answer leaves
      them on its button, where they had been nowhere. A question that changes under the keys starts the one-second wait and says that it changed.
    - The drawer comes back with its current card where it stood.
- A project's chats are several and kept, the daemon's half, on the branch `line/0.8`, 2026-12-25, not on `main`, after the
    maintainer approved that day that a chat which ends stays, to be started again in its conversation or deleted. Nothing of it
    shows in a window until the window's half is there.
    - The chats' own folders are the list. A record in each folder says what the chat was, and a chat has ended when no session
      runs in its folder. The other way, a mark on the session's file, was looked at and left: more than 30 places read the
      list of sessions, each would need to know the mark, and an older daemon would load the file as an ordinary session.
    - The conversation's id needed no new hook. Every Claude prompt has named it in the session's state folder since 2026-12-24, and
      that folder goes with the session, so the one function both kinds of end call to remove a session's file now copies the
      id into the chat's record first. A chat reopened and closed with nothing typed keeps the id it had.
    - The delete is an op of its own, since an older daemon would drop a field of the op that ends a session, and that op takes
      a slug, which a chat's folder's name is.
    - `gio trash` was measured on a scratch folder first: it moved the folder whole, and what a link in it led to stayed.
    - Measured with a debug build, the chats' folder on a network file system: a list with no ended chat took 4 to 10 ms, one with
      100 took 0.62 s the first time and 0.20 to 0.25 s after. A connection answers its list in its loop, so with that many the
      window's other requests wait as long.
    - A Codex chat is started again in a new conversation, though its id is recorded, and a conversation Claude Code has deleted
      is not kept by a copy; both are the maintainer's choices.
    - Product 676 lines in, 103 out, comments included; tests 812 in, 40 out. Each rule of the daemon was seen red: the whole
      life of a chat before the delete was served, the others with the rule left out.
    - Checks, none failing but as told: the protocol's tests, 228; the window's unit tests, 1,850, and its State fixtures, 213; the
      daemon's unit tests, 2,107, with five that failed for want of the MathJax helper's modules and of a fresh Julia package cache
      on that computer; the integration tests `capsule_workspaces`, `selection` and `page_channel`, 117; the daemon lifetime
      suite, 54; the lints; the Windows and macOS cross-checks; the defects check and the gate's scope check.
    - Not run: a real Claude Code, whose prompt must name the conversation its file is named by, a window on a screen, and
      Windows, where the refusal of a project's chat has a test that is compiled here and has not run.
- A project's chats in the window, several and kept, on the branch `line/0.8`, 2026-12-25, not on `main`: the window's half; the
    daemon's half, which keeps an ended chat's folder, starts it again and moves it to the trash, has an entry of its own.
    - An ended chat stays under its project, marked with the day it was last used. Enter opens it again and says whether its conversation came
      back; `Ctrl+n` asks for one more chat; `Ctrl+Enter` goes to the chat the person means; a place opens in the chat they are in.
    - `Ctrl+Shift+x` acts in Projects mode as in Sessions mode, on every session's row. A chat that ends under the cursor keeps the cursor, the
      one end of a shown session that the cursor does not follow. On an ended chat the same key asks, and only `y` deletes.
    - Found on the way: a place open in a session its computer had stopped listing said that the session was not listed yet; it is now held as
      not opened. In this mode `Ctrl+n` was the refused new file key, and is now the new chat.
    - Product 417 lines in, 142 out, comments included; tests 767 in, 50 out. Each rule's test was seen red with the rule left out.
    - Checks, none failing: the workspace build; the window's unit tests, 1,861; the State fixtures, 227, the four through the web view
      helper among them; the three lints and the Windows and macOS cross-checks; the defects check and the gate scope's.
    - In the built window under a virtual display on Linux with real key presses and no window manager, on a scratch hub built with both halves, with
      stand-ins for the agent and for the system's trash: a project with two running chats, a placed session and three ended ones; the question
      for one more chat; an end and its row after it; the chat opened again in its conversation; a delete, its question and where the folder went;
      and a place opened in the second of two running chats.
    - Not run: a real agent's conversation brought back, a Codex chat opened again, a second computer's chats in the built window, Windows and
      macOS.
- The goals and tasks and the kept chats together, on the branch `line/0.8`, 2026-12-25, not on `main`: the two pieces were made beside each
    other, and each had written the kinds of a project's rows. They stay written once, an ended chat's among them.
    - The tests of the keys to a project's chat, of the question for one more and of the cursor where a chat ends now have a project with goals and
      chats, and a goal's or a task's row among their cases. No code needed a change for them.
    - Both rules for a cursor whose row has gone stand: on an ended chat it goes to the next ended one, else to the row before it, and any other
      row's stays in its project. The first now never goes past the project's own row, so a chat gone with its project sends no cursor to the project before.
    - Found by reading, where the window meets the daemon: a second start asked while one was out is refused by the hub, and the window took that
      for the end of the first, so words typed after it could go to the session shown before. The window now asks for no second start until
      the first is answered, and says so, as it did for opening an ended chat again.
    - Product 8 lines in, 2 out for the start, comments included. The new test, and the case of a chat gone with its project, were seen red with their rules left out.
    - Checks, none failing: the workspace build; the protocol's tests, 228; the shared crate's, 154; the window's unit tests, 1,869, and its State fixtures, 234, the
      four through the web view helper among them; the daemon's tests of rows, agents, files, the shared workspace, dispatch and pages, 1,126; the
      integration tests `capsule_workspaces`, 70, and `page_channel`, 44; the lints; the Windows and macOS cross-checks; the defects check and
      the gate's scope check.
    - Not run: the built window with both pieces, Windows and macOS.
- What a review of a project's kept chats found, on the branch `line/0.8`, 2026-12-25, not on `main`.
    - Each list asked the file system for the folder of every session, in the connection's loop, so one session whose folder is on a drive that has
      stopped answering took the list from every window, and with it the connection. A chat's session is now told from what the row holds in memory, in
      the list, in a reopening and in a delete. The test shows it by the shape: the links the rows' folders were given by are removed after the rows
      were registered, so an answer that asks for them again finds no session.
    - A chat ended after its computer's restart with nothing typed lost its conversation, since the id came to the chat's record at an end alone, and
      each agent's new start first removes the file that names the old one. A daemon's start now notes every chat's record before any agent starts. When a
      chat was last used only goes forward, so neither the start nor the end after it hides the last prompt's time. With 100 chats on a network file
      system and a debug build, the first such start took 0.9 s for them and each later one, which writes nothing, 0.2 s.
    - A delete resolved the chat's own name, so a link put in the folder's place at that moment sent the folder it led to to the trash. The name is now
      never followed. A second delete of one chat is told what else may be going on, not that the chat is being started.
    - A chat that finished opening took the keys from a question that stood about another. What gives a session's pane the keys by itself was looked for:
      a create's answer, the list that holds a session the keys waited for, and a capture's answer. Each now waits for a question that has the keys.
    - The words after an end name Enter only where the chat's row is in the tree. The manual says that a new chat can take a deleted one's name.
    - Filed: TYPING-GOES-TO-THE-NEXT-SESSIONS-AGENT-AFTER-AN-END, open.
    - Product 127 lines in, 36 out, comments included; tests 305 in, 4 out. Each rule's test was seen red with the rule left out.
    - Checks, none failing: the workspace build; the protocol's tests, 228; the shared crate's, 154; the window's unit tests, 1,869, and its State fixtures, 236,
      the four through the web view helper among them; the daemon's tests of rows, agents, files, the shared workspace, dispatch and pages, 1,129; the
      integration tests `capsule_workspaces`, 71, and `page_channel`, 44; the daemon lifetime suite, 54; the lints; the Windows and macOS
      cross-checks; the defects check and the gate's scope check.
    - Not run: a window on a screen, a real stalled drive, a real restart of a computer, a real Claude Code, Windows and macOS.
- Small faults of a project's kept chats in the window, on the branch `line/0.8`, 2026-12-25, not on `main`: a look at them in the built window found
    them, and each was in the window alone.
    - The line that asks for a second press of the key that ends a session stayed on the status line for up to 10 s after another key had cancelled it, while the
      same key then did something else on the next row. The press now carries its line and takes it away, off a line that says a connection ended too. The class
      was looked for: the words about a place, about why no overview can show and about a held session already went with what they promised, and the first two
      now go by the same function; a question's line is replaced by its cancel. A held key's repeats no longer cancel, so a first press held long keeps
      its line, and the next press is the second one.
    - A project's new chat said that a workspace was created, with its folder. It says that the chat was started, for which project, on which computer and its name; a
      plain session's line says session.
    - A computer whose connection was down was left out of the Projects tree, so at every restart of the hub's daemon a project's chats read 0, their group shut
      and the cursor went to another row. The filter is gone: the tree keeps what each computer last listed, as the Sessions list does. What the mode alone asks of a computer, to open an
      ended chat, to delete one and to place a session, is not sent while it is away, since it would be done whenever it came back.
    - A chat ended in another window with the cursor on its row, and not the shown one, became an ended row with no word of it; the status line says so.
    - The contract said that a session's pane that waited for a question takes the keys after it. After the open Queue it does not, and the contract says so.
    - Product 89 lines in, 36 out, comments included; tests 171 in, 18 out. The fixtures for the second press, for a computer that is away, for a chat ended elsewhere and for a create's
      words were each seen red without their rule.
    - Checks, none failing: the workspace build; the window's unit tests, 1,869, and its State fixtures, 239, the four through the web view helper among them; the
      lints; the Windows and macOS cross-checks; the defects check and the gate's scope check.
    - Limits: a row under a project's chats does not say that its computer is away, only the Sandbox's row for the computer and, for the hub, the root row do; the end of a running session of a
      computer that is away is still sent, as from the Sessions list, and is made when it is back.
    - Not run: the built window with these changes, a real restart of a daemon, Windows and macOS.
- What is typed after the shown session has ended goes to no other session, on the branch `line/0.8`, 2026-12-25, not on `main`.
    - It closes TYPING-GOES-TO-THE-NEXT-SESSIONS-AGENT-AFTER-AN-END, seen by a reviewer and by a session operating the built window. The rule is one
      value with no time in it, the name of the session that ended: set where the window goes on by itself, read before any key's binding, and ended by
      the person's next act.
    - An Enter is part of a sentence only where text came before it. Held back always, it would have broken what the line says after a chat's end,
      that Enter on its row opens it again.
    - The keys leave the preview as well as the agent pane, since a web page of the next session's can come up there and would hear the typing itself.
    - Found while building: a file's delete or a new file's name asked in the ended session's tree stood through the move, and its answer went out for
      the next session. The question now goes with its session.
    - Product 115 lines in, 20 out, comments included; tests 232 in, 18 out. Eight rules were each left out once, and a fixture was red each time.
    - Checks, none failing: the window's unit tests, 1,869, and its State fixtures, 239, those through the web view helper among them; the lints; the
      Windows and macOS cross-checks; the defects check.
    - Not run: the built window with an agent, Windows and macOS.
- Tasks in the project tree come as they were made, the daemon's part, on the branch `line/0.8`, 2026-12-25, not on `main`. By title, a task to
    analyze the weights stood before the one to weigh the samples, and tasks are mostly entered in the order they are to be done.
    - The unfinished come by the position of the change that made them, then the finished, the last changed first; goals of one order, and
      those with none, which stay last, come as they were made. Title and then id decide only between records of one position. The page's part, the same rule, is its author's.
    - The hub's copy holds only what reads gave, so a person's own change that the server has not answered is not in the tree and needs no place in it. A record
      with no position, which a read that leaves it out would give, comes after those that have one.
    - The tasks are put in order once, before they are given to their goals and nodes, in place of a sort of each list. The answer's form is unchanged.
    - Product 40 lines in, 21 out, comments included; tests 76 in, 10 out. Each rule's test was seen red with the old order.
    - Checks, none failing: the shared crate's tests, 156; the daemon's tests of the shared workspace, 104; the window's unit tests, 1,866; its State
      fixtures, 224, with the web view helper; the lints; the Windows and macOS cross-checks; the defects check.
    - Not run: a real shared workspace, a window on a screen, Windows and macOS.
- The page's order of goals and tasks is the hub's, on the branch `line/0.8`, 2026-12-25, not on `main`: the page's author's part, landed with the hub's.
    - Each list of tasks in the page has one order, the tree's: the unfinished as they were made, then the finished, the last changed first; ties by title as the tree shows
      it, then by id. Tasks made in one change had come in no order, and the finished by their day alone. A task just ticked stands at the top of the finished at once.
    - A card in the Queue no longer says that an answer was sent under a question asked since.
- Four pieces of 2026-12-25 on one branch, `line/0.8`, not on `main`: a kept chat's lines and a computer that is away, typing after an end, and the order of goals and
    tasks in the tree and in the page. No rule of one needed a change for another.
    - One fixture holds where they meet: a chat ended elsewhere under the cursor is said once, as the shown session's end or as an ended chat; a lost link is no
      end, and the list that lacks the shown session once its computer is back is one; a sentence after the first press of the key that ends a session ends nothing.
    - The end of a session that is no project's chat says `session ended`, where it said `workspace destroyed`, as a create says session.
    - Checks, none failing: the workspace build; the protocol's tests, 228; the shared crate's, 156; the window's unit tests, 1,869, and its State fixtures, 243, those
      through the web view helper among them; the daemon's tests of the shared workspace, 106; the page's cases under node, 387; the lints; the Windows and macOS cross-checks; the
      defects check and the gate's scope check.
    - Not run: the built window with the four pieces, Windows and macOS.
- A project's chat that is not started leaves no folder, on the branch `line/0.8`, 2026-12-25, not on `main`, after a session operating the built window
    saw that a Codex chat asked for on a computer without `ccx` was refused and left an empty folder, which no list shows and which held the name of a chat
    deleted just before.
    - The folder is held by a value whose drop removes it, so each way out of the create that gives no session is covered by the one rule, an error
      and a failed start too; the create that made a session keeps it. The removal is of an empty folder alone, and platform's directory call now says whether
      it made the folder, so one that was there before stays.
    - The folder is still made before the gates. The launch recipe, one of them, resolves the folder for its memory setting, so a check before
      the making would have to be asked twice.
    - `sot-projects` stays where a refused create made it: removed beside another project's create that had just verified it, it would be made
      again open to others, and every later chat refused.
    - A start that failed after the chat's record could not be written left the record's own folders. They go now too.
    - The words of a refusal say first that Codex, or Claude Code, was not found on this computer, then the program looked for and where. The two searches are one
      function.
    - Product 75 lines in, 49 out, comments included; tests 119 in, 29 out. Each rule's test was seen red with the rule left out.
    - Checks, none failing: the daemon's tests of rows, 421, of agents, 161, and of the shared workspace, 105; `capsule_workspaces`, 71; platform's tests, 249;
      the lints; the Windows and macOS cross-checks; the defects check.
    - Not run: a window on a screen, a computer without Codex in use, Windows and macOS.
- Fast typing reaches no agent that is out of sight, on the branch `line/0.8`, 2026-12-25, not on `main`, after a session operating the built window ended a project's chat
    from its row and typed on: the sentence and its Enter went to the agent of the session the window showed, whose pane the overview covered.
    - Four fast letters under the overview now put the tree back as it stood and go nowhere, and so does the rest of the sentence until the person acts, by the rule
      that an end already had. To leave the letters uncounted was not enough: the `s` of the first word opens the Sessions list, which uncovers the
      agent pane, and the next four letters went there. So a sentence begun under the overview stays one.
    - The words for a chat just asked for, shown and not listed yet, still reach it. A wide preview and a maximized pane are as they were: the agent pane
      comes into view first.
    - The line that says typing goes nowhere stayed up after the act that ended it, while the next words reached the session. It goes with the act, after an end too;
      and a click into a page, which had not counted as one, is an act.
    - The manual said that Shift with the left or right arrow goes to the project before or after from any row inside a project. On a session's row, a running
      chat's too, it switches session, as the code and the contract have it, and the manual and Help say so now.
    - Two older fixtures typed a sentence under the overview and wanted it at the agent; they hold the new rule. The new fixture was seen red before the change, with 27 keys at the agent.
    - Product 81 lines in, 32 out, comments included; tests 105 in, 12 out.
    - Checks, none failing: the workspace build; the window's unit tests, 1,870, and its State fixtures, 244, those through the web view helper among them; the
      lints; the Windows and macOS cross-checks; the defects check and the gate's scope check.
    - Not run: the built window with this change, Windows and macOS.
- A load that a later one overtook ends no view, on the branch `line/0.8`, 2026-12-25, not on `main`, after the maintainer saw at a window on Windows
    that the Queue's key closed the Queue again at its first press (QUEUE-KEY-CLOSED-ITSELF-ON-WINDOWS).
    - The view was built on one address and sent to another in the same frame. WebView2 tells the first load as failed, with the number it gives when a
      server goes away, so the number cannot be the excuse. The Windows view now counts the loads still to come, those the window asked for and those the engine began, and
      a failure ends it only when none is.
    - The id of the load begun last was the first form considered. It rests on the second load beginning before the first is told as failed, which the documentation
      says and Chromium's source does not bear out, and a report shows the later of two loads aborted while the earlier went on. The count needs no order.
    - The Queue's view is built on the address with `&keys`, so its page loads once. Where a box hides the page in that frame, the frame takes the word out again.
    - The Linux helper is unchanged: WebKit names a replaced load by an error of its own.
    - A view's end is one warning in the window's log, with no address or path.
    - Checks, none failing: the web view crate's tests, 22; the window's unit tests, 1,870, and its State fixtures, 243, with the helper;
      the lints; the Windows and macOS cross-checks; the defects check. Of the helper's own 63 tests under X11, whose code this leaves alone, two fail on the computer they ran on, and
      do with the code before the change: `view_has_no_host_channel`, where the NVIDIA driver keeps a cache folder, and, most times, `helper_sends_other_origins_outside`,
      where the other server has a connection with no request in it. A third met a virtual display that did not open, and passed twice alone. The rule's test was seen red with no count, with either half of it left out, and the
      fixture with the view built on the address without `&keys`.
    - Not run: anything on Windows. The desktop test for it is compiled only.
- The area of the Queue and of the Projects overview shows the window's background until its page draws, on the branch `line08/page-answer`, 2026-12-26, not on `main`, after a
    session operating the built window saw it plain white, for as long as the hub did not answer (OVERVIEW-WHITE-UNTIL-ITS-PAGE-DREW).
    - What is removed is the show of a view before its page has drawn. The Linux helper already kept a view out of sight between pages, but not before the first,
      and for 2 s from the address at most; it keeps the first one back too, and the 2 s count from the document. No color was added there.
    - When the first view may be mapped out of sight was found in three tries. At the build, or as the load starts, it cost 0.5 s each time: WebKit holds the helper in the first draw while its web process
      starts. Once the page had loaded, a page with pictures came up to 2 s late, since WebKit asks for the pictures of an unmapped view a few at a time. From the arrival of the document on it costs neither.
    - A review operated the second of these and said fix first. A new fragment given while the page is on its way ends the load, which the engine tells as finished under the page's own address, and the view was shown
      white; four ordinary orders in the window did that. The tests had sent their fragment before the load had begun, so they passed. A load now counts as finished only after its document came, and the test waits for the server to have the request.
    - The same review found a page that never showed, where the engine told its spelling of the address too late. The address given counts beside that spelling, and a document known by no name sets the 2 s.
    - On some computers no draw follows a first page's load, so it is shown 0.3 s after it at the latest. That makes a page of one flat color up to 0.3 s later than before on one of two computers, and sooner on the other.
    - What is promised is no white, and never the page left. Black can stand for up to about 0.4 s before a first page on a busy computer where the engine's first draw carries no frame; the tests let that pass and nothing else.
    - The window draws nothing while the home page shows, so with a home page that could not come it stood still and said nothing. Its last frame now says so, with the key that goes back.
    - On Windows the engine tells of no draw, so nothing says when a view held back may show. It is given the window's background to draw where it has no page, from its documentation. No view fails to be built for that.
    - Product 208 lines in, 81 out, comments included; tests 345 in, 64 out. Seen red on the code before the review: the new fragment (black at 773 ms, with the answer due at 3 s), the five pictures (2025 ms after the page was asked for, 29 to 36 ms now), the page asked for again
      (never shown). Seen red on the rule before the change: white 229 to 292 ms after the show, and at the 2 s. The home page's words were seen red with the frame left out.
    - Checks, none failing on the first of two computers: the workspace build; the web view crate's tests, 22 without the helper, and 33, 64, 1 and 15 with it; the window's unit tests, 1,871, and its State fixtures, those through the
      web view helper among them; the lints; the Windows cross-check; the defects check. On the second, which has an NVIDIA graphics library: the 15 page-frame tests three times, and 62 of the 64 helper tests. The other two fail there
      without the change too: the library keeps a cache folder, and WebKit opens a connection ahead of a click on a link.
    - By hand with the helper alone: 340 random orders of the window's calls with no white, where the base showed white in 49 of 160; 69 kinds of page and of address, each as a first page and as a later one.
    - In the built window under a virtual display on Linux, with the screen read every 3 to 13 ms and the daemon stopped for 5 s: the Queue's key pressed twice, the close dialog opened and shut, Escape and the key again, and the cursor of
      Projects mode moved a row, no white and no black, where the code before the review had one of them in each. The Queue as the window's first page came 518 to 614 ms after its key (the base 523 to 1006), a page with five pictures answered after 400 ms 989 to 1031 ms (the base 564 to 1069).
    - Not run: anything on Windows, macOS, hardware drawing.
- An answer in the Queue, and words typed in a reply, outlive the hub's daemon being started again, on the branch `line08/page-answer`, 2026-12-26, not on `main`, after a session operating
    the built window saw that an answer sent while the daemon was stopped left no trace on its card once it was back (QUEUE-ANSWER-LOST-AT-THE-HUBS-RETURN).
    - A delivery of the page's owner, put in as it came: `queue-common.js`, the page's contract and its checks. Both are kept in the page's session storage with their question and taken up by the first live
      rows where the card still asks the same. A card that stood through the break with its question unchanged takes nothing up, since it has its words and its answer itself.
    - The page's first form passed its checks and lost both in the built window: the daemon that is back answers the old address as ended before the window loads the new one, so the old page had no
      card left as it went and kept nothing over what it had. What is kept is now written as the rows stop being live, and left alone until rows are live again. The checks have that order now.
    - Checks, none failing: the page's cases under node, 387, and in a headless browser, 498; the window's State fixtures, 240, those that load this page through the web view helper among them; the
      daemon's tests of its pages, 137, and of the page channel, 44; the defects check.
    - In the built window under a virtual display on Linux, with a daemon stopped and started: the words were in the box, unsent; the card went on with `Checking...` and said after 30 s that the answer may
      not have arrived; an ordinary answer went in once.
    - Not run: Windows, macOS.
- The keys inside the Projects page and its Queue are the person's to change, the window's half, on a branch from `line/0.8`, 2026-12-26, not on `main`, after the
    maintainer asked on 2026-12-25 that every key be configurable, the present ones being the defaults. The page's half is its owner's, and has its own entry, below.
    - The page's 14 keys are actions of the catalog in three scopes of their own. The page is told them, and four of the window's, in one member of its address, as they were when its
      view was made, and it says in its title which scopes hold; the web view leaves the keys of those to it. Five ways out stay the window's.
    - The rule that read four arrow names from the title, and its flag, are gone. The view is given a table of names and chords, and one rule reads the
      new ending and the older one, so the web view's crate knows no key and no name. The helper's protocol is 3.
    - Who wins a key two actions have is decided in one function, for what the page is told, what its title leaves it and what Help shows. The overview and the Queue may share
      a key, as Space is by default, so between those two the page decides by which part of it has the keyboard.
    - The keys were to be read once, at the window's start. The command that reads the keys file again exists, and a view keeps the chords it was made with, so the address has the keys of
      that same moment: a new grant's address does not load the page with keys its view does not know.
    - Found in the built window: with the page's keys listed, the help box no longer fitted a narrow preview pane and went to the drawer, which closes the Queue. The box
      has the overview's width now.
    - The Help drawer and the help box now ask one function for an action's keys. At a standing question the drawer had called the answer's key shadowed, by
      reading; it says the key now, as the box did.
    - A review of the two halves together, in the built window, found four faults of this one, fixed here. The longer list did not fit the help box beside an open drawer, so the drawer came for it and
      closed the Queue: over the page the list is cut to its rows, and its last line names the drawer and its key and counts what it leaves out. A way out on a key that a web view cannot take, such as `help.toggle = "?"`, took the
      key from the page and did nothing: the window now has only what the view can hand it, and the border and Help name only that. Of the
      keys it cannot, the page is told one all the same, a plain Space of `queue.toggle`'s: the page presses no button with a Space that belongs to an action, and untold it would send an answer. A letter past ASCII lost its Shift. And the manual says that one key cannot both
      open and close a decision page.
    - Product 298 lines in, 114 out, comments included; tests 437 in, 71 out. Each rule's test was seen red with the rule broken in a copy of the tree, 26 cases, and the
      box's two fixtures without their lines.
    - Checks, none failing: the workspace build; the window's unit tests, 1,882, and its State fixtures, 241, those through the web view helper among them;
      the web view crate's tests, 22, and with the helper under X11, 113, but for `view_has_no_host_channel` on one computer, whose graphics library keeps a cache folder; the lints; the Windows and macOS cross-checks; the defects check and the gate's scope check. The fixtures' one
      list of what a hub was sent leaves out the window's presence now, a message on a clock of its own, which had failed `a_place_opens_as_its_files_with_the_projects_chat_in_the_agent_pane` in one run of seven.
    - Seen in the built window before the review, under a virtual display on Linux, with real key presses: with the page as it was before its own half, the Queue's keys, its decision page's and the overview's as before;
      with a changed keys file, Help with those keys; and with a stand-in for the page that says each title, the keys going to the page or to the window as the title says.
    - Not run: anything on Windows, where the change compiles.
- The keys inside the Projects page and its Queue are the person's to change, the page's half, on the same branch, 2026-12-26, not on `main`.
    - A delivery of the page's owner, put in as it came: five files of the page, its contract and its checks. One table at the head of `cards.js` has every key with its default, reads the address, spells
      a press, and writes a key for a person, its letter small; the page, its cards and its Queue ask it. Told no table, the page says the older title and takes the older keys.
    - The first delivery was joined with the window's half and reviewed in the built window. A key made of Space or Enter sent the focused answer in place of what it was bound to; with letters for both moves the
      drawer stayed dead to the keys after a card had gone; and a key of the Queue that was also the one into a session did both. In this one only Enter with nothing held answers or sends, a Space that belongs to an
      action presses nothing, the wait is one second where both moves are letters, and one key does one thing. The Sandbox page makes room beside the Queue's drawer, which had covered its rows.
    - The page 230 lines in, 99 out, comments included; its checks 307 in, 8 out.
    - Checks on the two halves together, none failing: the page's cases under node, 387, and in a headless browser, 571; the daemon's tests of its pages and of the page channel; the window's and the web view's, as in
      the entry above; the defects check.
    - In the built window under a virtual display on Linux, with real key presses. Space, Shift+Space, Ctrl+Space, Shift+Enter and Ctrl+Enter, each bound in turn to eight actions and pressed on an answer, beside a decision
      page and in a half-typed reply, in the Queue alone and in the drawer, 240 presses: each did what a function key bound to the same action did there, or, on the Queue's own key, which the web view cannot take, nothing;
      a space was typed in a reply; and nothing was sent but the dismissals, one for each press of a key bound to that. A card that went while its reply was typed, in both places. The daemon started again under changed
      keys: the keys, the words typed and an answer on its way were kept. With no keys file the same 100 presses were given to the window and the page of the line before, side by side: the pictures differ in the small
      letters and the Sandbox page alone.
    - Not run: Windows, macOS.
- The rows of the navigation pane stand still while the words above them change, on the branch `line08/nav-still`, 2026-12-26, not on `main`, after the maintainer reported that in Projects mode the text at the
    pane's top varies as the cursor moves and the rows jump with it, and that long rows are not drawn out over the overview (NAV-TREE-MOVED-WITH-THE-WORDS-ABOVE-IT).
    - What is removed is the rule that gave the status as many rows as it needed, up to half the pane, and the cursor's row that was added to it in Projects mode. The status has two rows, and what is cut above is read
      whole at the foot, where the open question and the leaving line already stood.
    - The place at the foot in Projects mode is three rows. Three rows of 36 cells hold about 100 characters: a name, an address and most titles, which the hub cuts at 100. A longer text takes
      further rows from the tree's end.
    - The scroll counts the rows the tree has with nothing at the foot, so a word that comes there covers the tree's last rows and scrolls nothing, but where the cursor's own row would be covered. A question opened in a scrolled
      tree had moved it by the same cause, and does not now.
    - Two things were changed after operating the built window. The notice at the foot hopped as the cursor passed from a long row to a short one, so it stands above the row's place; and a question that the
      status says too stood three times in the pane, so the foot has it once, and in Projects mode in the place of the cursor's row.
    - The words read at the foot for the cursor's row are in that row's yellow, where they had the status's green.
    - Product 100 lines in, 50 out, comments included; tests 122 in, 18 out. Seen red on the code before: the test that walks the cursor through short and long names under four statuses and a question, the one of the long status, the one of the cut row,
      and the one of the short tree.
    - Checks, none failing: the window's unit tests, 1,874, and its State fixtures, 240, those through the web view helper among them; the lints but the web view helper's own, whose code this leaves alone; the Windows
      cross-check, and the macOS one, which does not compile the window; the defects check.
    - In the built window under a virtual display on Linux, with real key presses, beside the window of the code before, in a pane 41 cells wide: 44 steps of the cursor down and up through goals and tasks of short and long titles changed two
      rows of the tree at 30 of them, the row left and the row reached, and scrolled it at the other 14, where the cursor had left the middle third. With the code before, every row of the tree changed at 32 of the same 44. A short and a
      long notice came and went in Projects, Sessions and Files mode with no row of the tree moved. Also seen: a question, a window 460 pixels high, and a hub that has joined no workspace.
    - Not run: Windows, macOS, a window on a person's screen.
- A widget is a file, on the branch `line08/widgets`, 2026-12-26, not on `main`, after the maintainer asked that day that the format of a widget and the way it is
    updated be defined before the window draws one.
    - A job shows how it is going by writing `.sot-widgets/<name>.json` in its project's folder: a text, a bar, a line of numbers or an image, up to eight a folder. What was there, one
      widget a session kept in the daemon's memory and set by an op, is removed with the op: it was lost at a restart of the daemon or of the agent, and a job on another computer could not set one.
    - The daemon looks at the folders of its running sessions every 2 s while a window is connected, since no watch hears a write on another computer. The looks were taken out of the work-state
      poll, whose every second tick compared the widgets: a look that found a change waits 3 s and any other 2 s, so one loop gives both the pace and the freshness.
    - A folder that does not answer keeps one thread. A thread for each folder would have been less code, and with 80 sessions 80 threads standing by.
    - The words Python and Julia print for a number that is not finite are no JSON, and a file with one would have read as half written for ever, with its last widget standing. They are read as `null`.
    - One list of sessions is one frame of at most 1 MiB, which the eight widgets of 40 folders, each a series of 500 points, pass: the widgets of a list are cut together to a quarter of a frame, or no
      window would have been told of any session.
    - The page that draws one widget gets the newest that is no image, since it knows the other three forms: an image written last in each round of a job would have left it with nothing.
    - `.sot-trash`, whose way of staying out of git was to be followed, has none. The command makes the folder with a `.gitignore` of its own inside; the daemon writes nothing in a folder a person made.
    - A changed widget brings the window a new list of sessions, and the window wrote a line in its log at each tree it built again, so a job that writes would have written one every 2 to 3 s: those lines are below the log's level now.
    - Product 491 lines in, 360 out, comments included; tests 689 in, 631 out.
    - Checks, none failing but as said: the wire's tests, 230; the daemon's unit tests, 2,116 of 2,122, where two of the registry lock's failed on a loaded computer and passed alone, and four need the MathJax packages, which that
      checkout does not have; the daemon's tests of the page channel, the roster and the control session, 59; the window's unit tests, 1,871; the command's suite, 14, also with bash 3.2; the lints; the Windows and
      macOS cross-checks; the defects check. Ten rules of the reader were broken at once and their ten tests failed.
    - Not run: Windows, macOS, a folder whose drive really stops answering (its test holds the read).
- The Widgets drawer, on the same branch and day: `Ctrl+w` shows the widgets of every session on every connected computer.
    - The drawer asks no daemon for its list. A changed widget already brings the window a new list of sessions, so a write shows after the daemon's next look and one list, and a closed drawer costs what the lists cost.
    - Bars and lines are the solid rectangles the pass paints under the text, made from the numbers at each frame. An SVG drawn in the window's process, as the Monitor's chart is, was the other way and would have been a drawing for each widget and change.
    - Running it found three faults that no test had. A folder made by another computer on the shared drive was not seen for 21 s, since the system keeps a folder's absence until the folder above is opened: a look that finds none now
      opens it, and the widget shows within 2 s. The pictures started the Julia kernel of every session that has one, since `preview.get` asked the kernel for any file: the daemon now reads a picture without asking, for every preview. And each write of a
      widget was an event of the file watch to every window that shows the session: the watch leaves `.sot-widgets` out.
    - Enter on a picture first went through the way an agent's result is shown, and the status line said an agent had opened it. It switches and then opens the file in place, which is less code.
    - Product 802 lines in, 20 out, comments included; tests 545 in, 2 out, in three commits.
    - Seen in the built window under a virtual display on Linux, with two scratch daemons as two computers, stand-in agents and real key presses, wheel steps and jobs: the four forms; done, failed and old; the drawer empty, open, full, in a narrow window and in one too narrow for
      figures; the mark, the scroll, Enter on a picture, a bar and a text, in the shown session, another and one of the second computer; the key from the agent pane, from the projects page and over the Queue; a picture that is missing, then there, and one that is none; the
      daemon stopped and started again; a sentence typed in the drawer; and with a keys file that gives the drawer `F9`, `Ctrl+w` deleting a word in a shell.
    - Measured there: 18 writes each showed after 0.1 to 2.0 s, and 18 from another computer over the shared drive after 0.1 to 1.9 s, the first of a new folder among them. With two jobs writing every 1 and 2 s the window took 3.3 to 4.2 % of a processor core with the
      drawer closed, 4.5 % open and 4.9 % full, against 2.1 % with no widget, all drawing in software, and the daemon 0.1 to 0.2 %.
    - Checks, none failing but as said: the window's unit tests, 1,888, and its State fixtures; the daemon's unit tests, 2,119 of 2,123, the four that need the MathJax packages failing; its tests of the page channel, the roster, the control session and the status, 60; the lints, the web view
      helper's too; the Windows and macOS cross-checks; the defects check. Eleven rules were broken at once: ten tests failed, and the one that did not was made to.
    - Not run: Windows, macOS, a second real computer's daemon (the second one ran beside the first), a real agent.
    - After it, on the maintainer's plan of that day that a later phase writes the same widgets to the shared workspace: what the window shows of a picture is a small copy, at most 512 pixels a side, which one function makes and which
      holds nothing of the file's path. An SVG's had been up to 1,024 wide. Nothing of the later phase is built. Product 94 lines in, 57 out; tests 47 in, 3 out. The window's unit tests, 1,889, its State fixtures, the lints and the cross-checks pass, and the
      pictures were looked at again in the built window, one replaced by its job among them.
- Fixes to the widgets after a review of both commits that operated the built window with 65 sessions and two scratch daemons, on the same branch and day. The review found four faults that held the branch and seven to fix with them.
    - The drawer asks for every session's picture by itself, and a preview's file calls ran on the daemon's own threads, so one session whose folder does not answer stopped the daemon for every session. The calls now run on blocking threads within
      10 s, 60 s for a read, and a session has two such threads, each kept until its call returns, so a folder that never answers holds two however often it is asked. A connection's four permits are taken for the kernel's call and for a decode alone.
      The first form kept the permit through the wait and gave each session two of the four; two sessions on one dead drive would have held them all, so it was dropped.
    - A widget's name was cut to 40 characters and rewritten, so the files of runs that differ at the end were one widget to the window, which fetched their pictures in turn for ever: the name is the file's, whole.
    - A file past 64 KiB was no widget, which a job that writes all its losses reaches in hours: the bound is 1 MiB, and the manual's line writes the last 500. A folder with more than 256 files showed none of the newest: 4,096.
    - The newest 8 of 12 jobs changed at every look. Those of the last 15 minutes come first and each part is by name, so the set stands while its jobs run.
    - A picture asked for without an answer held up every other computer's: the ask ends after 10 s. Seen in the built window over a dead folder with three pictures: that alone let two of them take turns for ever, so one not tried comes first, then
      the one refused the longest ago.
    - A label with no letter or digit made every such series one file: the command keeps nothing and asks for a name. A number is read as a text, a null label as none, the answer of the states is cut as the list is, and the last-key cell shows the drawer's keys.
    - The one widget the projects page draws of a session was the last written, so a job with a bar and a line made it change between them every few seconds: it is the first by name of those written within 15 minutes of the last one written, which also holds
      after the job has ended, where 15 minutes by the clock would have gone to one of a day before.
    - Product 166 lines in, 137 out, and a new file of 62; tests 218 in, 35 out, and a new file of 31, comments included. Each fix was undone alone and its test failed.
    - Seen in the built window under a virtual display on Linux, with a stand-in that makes every file call under one session's folder wait: for 110 s the list came in 0.2 s, words typed into another session of the same daemon showed, a file opened there, and the
      dead folder's pictures came once it answered; five widgets whose names share their first 40 characters, each marked in turn, with two pictures; and 12 jobs in one folder, whose 8 stood through six lists.
    - Not run: a real network drive that stops answering, Windows, macOS.
- A decision-page skill of the product's own, on the branch `line08/decision-page`, 2026-12-26, not on `main`, after the maintainer asked that day whether the skill that makes a decision page should not come with
    Ship of Tools: the shipped rules sent every session to `/decision-page`, and no install brought one.
    - The skill (`agents/claude/decision-page/`) is a text of 6 KB, a template and a check, for Claude Code by the layer and for Codex by the row plugin. The page carries its question line in itself, so the check compares the
      answers with the line the turn will close with, and a session writes the line once.
    - A person's own skill of that name goes on winning. Measured before the skill was written, in scratch homes, with a stand-in for the API: Claude Code runs theirs and lists ours under a prefix; Codex lists both under two names. A
      setting that hides ours where the person has one works and was left out, as was another name for ours, which would have sent the maintainer's sessions to ours.
    - The Queue frames a page in a sandbox where it may call nothing, so the answer is given on the card. The box has buttons of its own only where the page was opened by itself with the right to answer, which is the way
      for a person whose window shows no Queue.
    - The check reads the page with `jq` and draws it with a browser that is already there. The web view helper of the product was the other way and needs a display, which most of the computers sessions run on lack.
    - Product 448 lines in, comments included: the check 209, the template 129, the text 110. Tests 196 in, and the example of the Windows suite.
    - Seen in the built window under a virtual display on Linux, with a scratch daemon and a stand-in session that fills the template and runs the check: a question with no page, the button that asks for one, the request typed into the
      session, the page beside its card, scrolled, the tick, a click on an answer, and the answer in the session; a web link on the page, which does nothing there; and the page opened by itself in a browser with the
      right to answer, with none, and after its answer.
    - That run found that the Queue goes on showing a page as it was when the session writes the same file again for the same question (QUEUE-SHOWS-A-REWRITTEN-PAGE-AS-IT-WAS, open). The skill says to use a new file name.
    - Checks, none failing: the skill's suite, 46 rows, with jq 1.6, 1.7 and 1.8 and with bash 3.2; the touched suites of `agents/tests` and `comm/tests`; the root Julia tests; the bash 3.2 scan; the lint of the daemon's Windows tests;
      the defects check. Eighteen rules of the check and three ways an install could touch a person's skill were broken one at a time, and a test noticed each.
    - Not run: Windows, where the hosted run of the installed skills' commands now has this one's too; macOS; the build of the manual; a real agent that is told to make a page.
- A stand-in agent of a test lost keys, on the branch `line08/answer-test`, 2026-12-26 (tests and records only).
    - `an_answer_is_sent_when_a_window_sizes_the_terminal_right_after_it_is_typed` failed once in the gate, at load 56 on 64 cores, with no reply in 30 s, and 3 to 6 in 100 on starved cores.
    - Three causes, each in the test: bash 5.2.21's `read -t` can take a byte and fail, and the stand-in dropped it (seen in a trace; 5.3 does not); an Enter between two reads stays CR and was taken for text; and the test did not wait for the wake's boot look at its second row,
      during which an answer is refused as another typing. The terminal now bounds the read, and the test waits for that look.
    - Side by side on starved cores: 11 of 240 failed before, 0 of 240 after; with the stand-in under bash 5.2.21, 8 of 200 before and 0 of 240 after. The test takes 10.5 s where it took 8.7.
- Fixes to the decision-page skill after a review that ran it, on the branch `line08/decision-page`, 2026-12-26. The review found three faults that held it and more to fix with them.
    - The check read the question line by a second copy of the daemon's grammar, and passed a line whose card would have asked for no tick before an irreversible answer. The copy is gone: `sotd work-state question` prints what the
      daemon makes of a line, and the check compares the page with that. Where no program can read the line the check ends without a verdict, so it asks for a Ship of Tools that has the command.
    - A page that hides its own rest behind an open title, style, comment or script passed, with the words that no browser was there. The parts left open are named from the text, and a browser that draws an empty page and not this one
      shows the page to be at fault; a script that fails is named too.
    - What a page loads lies beside it or below it. A picture elsewhere in the project showed in the Queue and not where the page is opened by itself, since the daemon serves an entry with the right to answer no file above its folder.
    - A script's text is read no more, since a plot with its library inside was refused for the addresses in the library. What a script asks of the internet is seen in the picture, which is drawn with none.
    - A real plot library inside a figure showed a fault of the template that no review had seen: its rule for a figure's drawing also squeezed the drawing the library had sized. The rule reaches a figure's own drawing alone.
    - Also: a frame, an embedded object and a PDF are refused; a `<` in an answer, a linked folder, a line broken over several; a picture is never written through a link nor over a person's file; what was not looked at is said in the verdict.
    - Product 170 lines in, 141 out, comments included, 30 of those in being the daemon's; the check has 205 lines where it had 209, and 600 bytes more. Tests 119 in, 35 out.
    - Each fixed fault has a row that failed on the check as it was, and thirty rules were broken one at a time, each noticed. The suite's 71 rows pass with bash 3.2 and with jq 1.6, 1.7 and 1.8.
    - Seen in the built window under a virtual display on Linux, with a stand-in session: the card of an irreversible question refuses a press before its tick and takes the one after it; a picture in a folder below the page shows in
      the Queue and in the page opened by itself. A page with a real plot library of 4.6 MB inside was checked and drawn in 3 s.
    - Not run: Windows, where the installed skill's command has a stand-in for the daemon that answers the new command; macOS; a real agent.
- A decision page left open in the Queue is loaded again when its question is asked again, on the branch `line08/page-asked-again`, 2026-12-27, not on `main` (QUEUE-SHOWS-A-REWRITTEN-PAGE-AS-IT-WAS, Closed).
    - The page's source came from its own repository and went in as it came: the time of the asking is part of what tells one page from another, and the button that asks for a page names `/decision-page`. The skill tells a session to write
      the same file again, check it and ask again, where it had asked for a new file name.
    - Product 5 lines in, 4 out, the page's contract 4 in, 1 out, its checks 22 in, 1 out.
    - Seen in the built window under a virtual display on Linux, with a stand-in session: the new page 0.2 to 3.0 s after the asking, with no key; a reply typed through the reload; 80 single clicks into the page through two reloads, `d` and
      Enter after each, with nothing sent or dismissed; and the button's words in the session.
    - That run found that the same question asked again empties a half-typed reply and the tick on a card with something irreversible, by a rule older than this change (QUEUE-REPLY-LOST-AS-AN-IRREVERSIBLE-QUESTION-IS-ASKED-AGAIN), and
      that a double click in the page leaves the keys there (QUEUE-DOUBLE-CLICK-LEAVES-THE-KEYS-IN-THE-PAGE).
    - A second delivery the same day mends both, Closed: the words stay and the tick clears, but the words go where another question that cannot be undone takes the card's place; and any number of clicks in the page leaves the keys on the card.
      Product 11 lines in, 3 out, the contract 11 in, 4 out, checks 25 in, 2 out. Seen in the built window again, with 90 quick clicks at one place beside the 80 single ones; the page's check in a browser has 611, run in six parts.
    - Checks, none failing: the page's cases, 387, and its check in a browser, 587, run in four parts; the daemon's tests of the pages, 137; the skill's suite, 71 rows, and with bash 3.2; the root Julia tests; the defects check.
    - Not run: Windows, macOS, a real agent.
- A State fixture failed on an NVIDIA graphics library, on the branch `line08/page-asked-again`, 2026-12-27 (tests only).
    - `the_help_box_over_the_page_stays_a_box` made the drawing surface smaller than its X window, which that library refuses at the next frame, and the fixtures listed after it did not run. It sizes the canvas alone now, as the fixtures of
      the chat, the editor and the formulas do, after the first frame of its mode, which gives the grid the window's size.
    - Its four rooms have the cells they had before, and it fails with the rule it holds taken out. All 242 fixtures pass with the NVIDIA library, where 237 had before the stop, and with the software renderer. Tests 6 lines in, 2 out.
- The Queue has its whole place when a drawer is open, on the branch `line08/queue-over-drawer`, 2026-12-27, not on `main` (QUEUE-IN-THE-PREVIEW-ALONE-WHERE-A-DRAWER-IS-OPEN, Closed).
    - The removal looked for first is in it: the Queue kept the drawer it had opened over, ended its full height at the opening and restored it at the close. Now what is beneath stays laid out as if the keys were still in the pane that
      gets them back, no drawer is drawn, and the Queue's rectangle comes from a layout of the same frame with no drawer. Nothing is put back, so Help over the Queue and a session left beneath it keep a full height too.
    - Product 135 lines in, 101 out, comments included; tests 335 in, 29 out. What it adds beside the removal: the drawers' drawing asks whether a drawer is drawn, the Chat drawer can be covered with
      nothing in it ended, and a drawer's key and Help's know that the drawer is out of sight.
    - The two new State fixtures of the Queue (five drawers at both heights, the keys in the drawer and in the agent pane, in three modes; and each way the Queue ends), the one of the chat, and parts of two others are red on the product before.
    - Seen in the built window under a virtual display on Linux with real keys: the Widgets, Julia and Terminal drawers at both heights under three presses and Escape, a run that went on printing, a shell that prints each new size and printed
      none, `Go to` between two sessions with drawers of their own, a drawer's key, Help and the Projects key over the Queue, a smaller window and the daemon stopped and started meanwhile.
    - Not run: Windows, where it was reported, and macOS. The step to the next session with the Queue open is seen in the fixture alone, since the page keeps that key.
- The Widgets' key shows the shown session's widgets, then every session's over the whole window, on the branch `line08/widgets-one-and-all`, 2026-12-27, not on `main` (asked by the maintainer that day, after a first use of the drawer).
    - One layout of tiles serves both views, where a list of rows by session had been the drawer. The wall is what full height means for this drawer and is laid out as a maximized pane is, so it has no state of its own. The list's own
      layout, its marks for a session's line and its one-row form for a narrow drawer are gone.
    - The drawer is the window's and no more a session's: it goes along at a switch and shows the entered session's widgets, over that session's own drawer, which is back when the widgets close.
    - Product 544 lines in, 247 out, comments included; tests 416 in, 151 out; the contracts 33 in, 13 out.
    - Seen in the built window under a virtual display on Linux with real key presses, with twelve stand-in sessions on two daemons and jobs that write: both views at 1920 by 1080 and at 3840 by 2160 with text at twice the size; the four
      arrows, the scroll, Enter, Escape, the third press and a switch from each view; over a live page, the Terminal drawer, the Projects page and Help, each back as it was, the page not loaded again; and windows 820 and 480 pixels wide
      and 420 high. No terminal changed its size at any step.
    - The cost with two jobs writing every 2 s: the window's own threads take 0.5 % of a core with the wall, 0.4 % with the drawer and closed. This display paints in software, which took 6.4 % with the wall, 3 to 4.5 % with the drawer and 3 %
      closed; the daemon 0.4 %.
    - A daemon starts its sessions about 3 s apart, so on a wall opened in its first half minute the later sessions' tiles come in one by one, and the mark stays on the widget it began at.
    - Checks, none failing: the window's unit tests; the State fixtures, 249, with the software renderer; the lints; twenty-one rules undone one at a time, each noticed by a test.
    - The Queue opened over the wall has its own place and gives the wall back. The Widgets' key over the Queue closes the Queue, as every drawer's does, so it does not come back from under the wall.
    - Not run: Windows, macOS, a graphics card, a real agent.
    - The time a running bar has left, a change of its own: worked out in the window from the moves of the bar that its lists showed, with nothing new in a widget's file or on the wire. Product 101 lines in, 7 out; tests 122 in, 2 out.
      Seen in the built window: none in the first seconds; after 100 s 8 min for a job with 62 steps of 8 s to go and 70 min for one with 70.1 min to go; and none 80 s after both jobs were stopped. Twelve rules undone one at a time, each noticed.
- The shipped decision-page skill is made from the instructions the maintainer uses, on the branch `line08/decision-page-his`, 2026-12-27. The maintainer asked that day why the product does not use them directly; what stood in the way was
  names, quotations and one lab's own tools, which are left out.
    - Taken over: the rules for plain words, the page from top to bottom, the whole part on a change inside a Julia package (`julia-change.md`), the reader who has never seen the work (`reader.md`), the public history quoted and never
      retyped, and the look. Kept: the question line, what the Queue needs, the check that asks the daemon, the request from the card, the words on a person's own skill.
    - Otherwise than in those instructions: the fonts lie in the skill and are copied beside the page, 250 KB, where they came from the internet, which a page may not need; the side by side is a table and the steps are a list, where
      they were drawings, since a drawing 640 units wide with text of 16 is 9 pixels high in a 400 pixel window; a figure's text is at least 1/30 of its width for the same reason; and one page asks one question, as its card does.
    - The check names three things more (a figure with no `viewBox` or title, markup inside a code block, text under 12 pixels), says when no reader is named where one is needed, lists words that look like code, and its picture holds
      a page of 24,000 pixels, where a page with a code section was cut at 12,000. Ten of the suite's 82 rows fail on the check as it was.
    - Two pages were made with the skill for made-up decisions: a deletion with three answers side by side, and a merge that changes a type and its methods in a small package written for it, whose 25 tests pass and whose changed lines
      the page is proved to show. They found two faults that are mended: the template's rule for figures squeezed a drawing that a script sizes, and a diff that began inside a docstring was colored as text.
    - Seen in the built window under a virtual display on Linux with stand-in sessions: both pages beside their cards, wide and narrow, with their fonts; a page opened by itself, ticked and answered.
    - The instructions are 10 KB where they were 6.6, the Julia file 5, the reader's brief 3, the template 22 where it was 8.
    - Two readers who had never seen the work then read one page each. Both could decide, and both named words of Ship of Tools they could not place (the Queue, a card, a pane, a session's name), which the template and its answer box no
      longer use. The merge's page said of all answers what held for one (the version, the messages of the history), and claimed what its code did not do: a deprecation warning nobody sees unless Julia is started with
      `--depwarn=yes`, and one breaking thing where there are five. So the skill says that the box holds for every option it names, whose time an answer costs, and that both axes of a chart are named; and `julia-change.md` says that a
      claim about what a caller sees is run as the caller runs it, and that every argument type the change narrows is named. The page's one caller is now a program, run on every version the page names.
    - A new reader then read each page, on the branch `line08/page-words`, 2026-12-27. Both could decide. Two lines that the template puts on every page were not clear to them: how to answer, and that the page was read blind. The first now
      says where the buttons are and what to do where there are none, in the same words for any number of answers; the second says who read the page and what came of it, and the check looks for its new words.
    - Not run: Windows, macOS, a real agent, and a new reader after these mends.
- The keys that switch sessions work from a web page in the preview, on the branch `line08/page-session-keys`, 2026-12-27.
    - A page in the preview pane gave the window its Global, Quit, Restore and Reading keys, and not the Workspace scope's, a limit the manual stated; the maintainer met it at a window. One condition in `Context::allows` lets them through, and the
      overview's page, which does these keys itself, keeps its own list by `Context::overview_chords`.
- The package page's State is 25 lines, on the branch `line/0.8`, 2026-12-27 (records only).
    - Every session and subagent loads the page, and nearly all of it was a dated account of what landed when. The account is now `docs/history/state-to-2026-12-27.md`, unchanged, and State says what is published, what `main` and `line/0.8` have past
      that, what is half built and the release rules stated nowhere else. The page went from 158,782 bytes to 27,610.
    - The rule that keeps it short is in the page and in `docs/CLAUDE.md`: an account goes here as a landing's record, and State changes only when one of its lines stops being true.
- The Projects page's browser check runs its parts side by side, on the branch `line08/page-check-fast`, 2026-12-27.
    - One part after another it took almost 24 minutes on a loaded computer, so it was run once at a change's end or not at all. Its 255 parts now run in processes of their own, each with its own browser (`tests/side-by-side.mjs`), and one part can be
      run alone by its code. The 611 checks are the same; a part that dies or says nothing counts as a failure. The page itself is unchanged.
- An answered question stays answered when the Queue's page is loaded again, on the branch `line08/answer-stays`, 2026-12-27.
    - A window that finds its hub again loads the page at a new address, and a card whose answer had been sent came back at once as if never answered while its session still asked, so a second press sent the answer twice; a decision page could be asked for
      twice in the same way. The page keeps what was sent, beside the words and unsettled answers it kept already, and the card stays away for what is left of its 30 s. The same question asked again since, or another, shows at once. 20 checks more, 631.
- The Windows desktop tests of the web view wait as long as they say, on the branch `line08/desktop-test-wait`, 2026-12-27 (tests and records only).
    - Their pump asked winit once for the window's events, and that call returns at the first event, so a wait of 500 ms could end within a few milliseconds. The test of the arrows a page's title names had failed twice on a person's computer: it
      counted the page's keys before they had come. The pump goes on until its time is up, and that test first waits until the page says that it has the keyboard.
    - Fourteen of the seventeen then ran on that Windows 11 computer, one process each: thirteen passed, and `windows_view_sends_other_origins_outside` failed, 6 runs of 6, as on a hosted runner before (WINDOWS-VIEW-ASKS-THE-OTHER-ORIGIN, open).
      Not run: the two tests of the window's own chords and the one of a click into a page, which need a person's click.
- A widget may be a live web page, on the branch `line08/live-widgets`, 2026-12-27, not on `main` (asked by the maintainer that day, who found the four small forms too little for what a job has to show).
    - A fifth form, `page`: an HTML file of the project, or a page that comes with the release, with the job's data in the widget's own file. The Widgets drawer and its wall are now a page of the release in a web view of their own, which draws all five forms;
      where no web view can show, the window draws the four small ones as before.
    - A widget's page is a closed room: a frame of an origin of its own whose policy lets it load its project's files and nothing else. A page made to try every way out (another address by fetch, picture, post, beacon, socket, frame, form and window; the page
      channel's verbs; its parent, storage, `.git`, a link out, the folder above) got none of them in WebKitGTK, and a listener on another address heard nothing. What it says to its session goes only by a person's press outside the frame.
    - Three ready-made pages: a network learning, the graphics cards of several computers, a question answered by a number or a choice.
    - A skill of its own, `widget`, tells a session when a job is worth one and how to make it, where `show-result` had a passage on the four small forms. Codex sessions have it on Unix, and not on Windows, where its commands were not checked from PowerShell.
    - The time a bar has left moved from the window to the daemon, so that both drawings say the same. The sessions of every connected computer are on the page: the window tells the hub, by one small request, what the hub cannot read.
    - Seen in the built window under a virtual display on Linux with real keys, with stand-in sessions on two daemons: both views, each ready-made page, the example of the skill taken from its text and run, a page and its data written again while shown, a go to a widget of another computer,
      a widget shown alone, an answer that its session's terminal got once and one refused, the drawer drawn by the window where the view is taken away. A session saw a live page in both views on Windows.
    - Tests: the wire's form and request, the reading of a page, its stamp and its data, the verbs and their right, the room and its bound, the command, the keys, the recorded requests, and the drawer's State fixture; the page's own check, 24 rules in headless Chrome, by hand, the ready-made pages with their examples among them. That check found
      a drawer that put a small tile ahead of a page before it in the order. Reading found that the last of two writes of a page's data within one second would not have shown; its stamp is in milliseconds since. Eleven rules of the daemon and the window undone one at a time, each noticed by a test.
    - Not run: macOS, Wayland, a real agent, a page over a slow network drive.
    - The maintainer used the wall that evening and reported that it was not clear whether the widgets were accurate or current, and that they are meant to show status and progress at a glance. So every tile has one line at the same place, drawn by the wall and not by the
      widget's page: what runs, how far it is and about how long it has left, or since when nothing was heard of it, in amber, or when it ended. The foot says what the session itself does and how old the widget is. A job's file says these in five small members of every form, the command has an option
      for each, and a widget that says none of it reads `does not say what runs`. Failed ones stand first, then those that stopped updating, those whose session asks, those that run and those done; what ended or was last written an hour ago is a short line under `Earlier`. The page for a learning network lost its ring and
      its own time left, which said another time than the line. The skill asks of a session that a program read the three answers from the job itself, and of every picture that it change as the job goes on.
    - Seen in the built window under a virtual display on Linux, in both views: a job read every 2 s, one whose reader was ended 25 minutes before, one that says nothing of itself, one done, one failed, two of earlier, and a session that asks. The looking found that a part with one tile took a whole row; small parts stand side by side.
    - A last review found three ways in which a tile could still say something untrue, or lose something, and four lesser ones, all mended. A reading later than the file's own write was believed, so a job that had stopped stood as updated just now where its `read` was in milliseconds: a reading is never later than the write. Every day before today was called yesterday. And a page written anew while a person typed
      in it took their words away: it waits until they leave it. Ages go by the hub's clock, which its answer carries, and the command no longer writes its computer's; a `now` or a label that is no text is left out, where the widget had been; a long `now` is cut with a mark; and one session that asks counts once, however many tiles it has.
    - A review of the whole, with hostile pages in the built window on Linux and in Chrome, found ten things to mend before the landing and five lesser ones, and all but one are mended. Three needed no hostile page: a job that writes its file in place took the live page away with what a person had typed in it, since an ask that
      met a half-written file was answered as "no such widget"; a folder that did not answer had the page ask without a pause and took every slot; and the Queue opened over the drawer emptied every page. An ask that fails takes nothing away now, a folder that is out is refused unread, and a covered drawer is told nothing.
    - One page whose script never ended had stopped every session's widgets until the window was started again, and nothing said so. While the drawer shows, its page is asked whether it answers, and the drawer's title says what to do about one that does not. As the drawer closes the page takes every widget's page away and says so, and
      where it has not said so in 1.5 s the window ends the view. The mend's first form had ended the view at every closing; a session measured on Windows what making it anew costs at each opening, 0.4 to 0.65 s, so the view is kept. On Linux the tiles are drawn 0.12 s after the key with the view kept, and 0.34 to 0.47 s after it with one made anew.
    - What is sent is what was read: a bar that stands is not replaced, characters that are drawn as nothing are dropped from it and refused by the daemon for every reader of the text grammar (PAGE-REPLY-UNSAFE-CHAR-PARTIAL, closed), a long answer is read to its end first, and quick presses do not send. Words that lie typed in an agent's
      prompt are said to lie there.
    - Escape is the window's in every widget's page, as it is in the preview's: a page could keep it, and could give the keys back in the middle of a sentence, whose Enter then went to the agent. The view tells of it as a key the title names, and the window has the page come back to its tiles. The check then found another way to give the
      keys back, `parent.focus()`, in both engines; the page takes them from the wall again. A script the daemon puts first in each widget's page keeps the pages of other sessions from speaking to it.
    - A page that was pressed in before could take the keys by its own `focus()` while the person typed in another one, as a session saw in WebView2: the rest of a sentence, and its Enter, went to the wrong page. Such a page hears no key now, and the keys go back to the box they were in, after 1 to 2 ms in Chrome, where a page that tried five times
      in 40 letters got none and all 40 arrived. Looking at it in the built window found that a page that gave its keys up itself lost the next letters where its box had been pressed in twice; the box is remembered as it loses the focus since.
    - The reviewer ran the probes again: seven of the ten held and three did not, each mended. A page past the daemon's script could answer at a click and show itself large under the hand, so a tile that changes its place has Send wait again, whatever its page does. The Enter of a person who typed on while their page let go of the
      keys, or was taken away, went to the agent, of another session even; the wall takes no key then until a second has passed without one. And `Read on` did nothing in WebKit, which gives no click for a button whose text is written at the press, and the wider button pushed the last line out of view with Send ready.
    - Seen in the built window under a virtual display on Linux with real keys: a text typed in a page while its job wrote 220 KB in place 100 times a second, whole after a minute and a half; a page with an endless loop beside it, the title's words, the close, the web process gone within 3 s, and the next opening with a new view; the Queue over the drawer and back; Escape in a page that
      listens for it; an answer sent. The looking found one fault of the mend itself: a session with no id, the first a window shows, was told to a page that took it for nothing new. Not run: the two new calls of the Windows view, and the keys' way back there.
    - Letters were lost at a press from one widget's page into another in WebView2, as a session that tried it with real presses found (2026-12-28): 7 of 24 over twelve rounds of a press and a letter in each of two quiet pages, 0.55 s apart, and none before the mend above. The wall had a hand in it: at each press the engine had given the page the keys already,
      and the wall gave them again, which took them away for a moment, and the page dropped what it heard until the wall's word came. In headless Chrome with a process for each page, real input lost 2 to 5 of 24 so, 3 to 8 beside a page that calls `focus()` every 1.5 s, and 16 to 19 with the letter typed at once; with that one call taken out, none. In WebKit none was lost.
      The wall moves no keys at a press now, and the numbered words, the dropping of keys and the 0.15 s after a Tab are gone; a page's own `focus()`, or its dialog, takes none from another in the first place. The same rounds lose none in either engine, also with a page that calls `focus()` every 5 ms, and each press brings one focus where it had brought two.
    - An `inert` frame was tried for it and does not keep a page from taking the keys in Chrome. Looking for what else crossed found that Tab out of the last page led back into it, and that a page's late word after the way back to the tiles could have the wall take the person for being in that page still; both are mended. Tried with real input from the X server in a Chrome
      window and in WebKitGTK: letters at speed, `parent.focus()` in a sentence, another program that takes the keys and ends, Tab, a page in an endless loop (Chrome); in the built window on Linux the twelve rounds, quiet and beside the page that asks for the keys, the way back and the arrows. Fifteen rules undone one at a time, each noticed by the page's check. Not run: WebView2, and touch
      in pages with processes of their own.
    - A second reading of that mend found two things it had lost. A press brought no keys where the page cancels it, as a plot that is dragged does, or works long at it: the letters went on to the page before, and pressed from the wall `Enter` opened a session. And a page that loaded itself again lost the keys to the wall, where `Enter` opened a session after a pause.
      A page takes the keys itself now, first of all at a press, and the wall gives them back to one whose document is left for another. While a page has the person the wall takes no key, where it had taken none for a second. Three lesser ones with them: a dialog that its page frees from `inert` as it opens stayed `inert`; a page that works and then calls `focus()`
      got the mark; and a select's `reportValidity()`, `requestClose()` and `click()` took the keys.
    - The page's own request is no second one: in Chrome with a process for each page, each of 24 presses brought one focus and no blur, with the letter 0 and 275 ms after it, quiet and beside a page that calls `focus()` every 1.5 s, and none of the letters was lost; so it was with input from the X server in a Chrome window and in WebKitGTK, with pages that cancel the press, one that works
      300 ms at it, and a reload. In Chrome a touch drag brings the keys too. The new checks are red on the commit before, and nineteen rules undone one at a time were each noticed. Two presses in two pages with no pause between them at all go wrong in Chrome in every build tried; from 2 ms on none did. Not run: WebView2.
- The Queue of `Ctrl+q` has the whole window, and Escape goes one level out in it, on the branch `line08/queue-full`, 2026-12-29 (asked by the maintainer that day).
    - It stood beside the navigation pane, in the place of the preview and the agent pane. It has the rectangle of every session's widgets now, by the one rule that gives the window to a maximized pane. Its own rectangle, taken from a second layout of
      each frame with no drawer, is gone, and so is the rule by which a click on the navigation pane beside it took its keys and its key gave them back: a press on the strip or a border takes none. The status line is on its top border, as it is on the widgets'.
      The overview of Projects mode stands beside the tree as before, and so does the Queue in it.
    - Escape closed the Queue at once. With a decision page open it shuts that page now and with none it closes the Queue; one held down shuts the page alone (the next entry). The page had that key's rule already, for the Queue by itself, and never got the key: its title says when a decision page
      is open there, and the window leaves Escape to it then. The page is unchanged. From a hub whose page is older than the names of its keys Escape closes the Queue as before.
    - Found on the way: a navigation pane that a maximized pane, a full drawer or the widgets cover lost its place in a long tree, which scrolled until the cursor's row stood near the top. It keeps its place now. The maximize key left the pane beneath the Queue maximized; over the Queue it does nothing.
    - The new tests, each red with its rule taken out: the rectangle, the border's words and the panes' cells beneath, the tree's place, the maximize key, what the title leaves, and a press beside the Queue (State fixture).
    - Seen in the built window under a virtual display on Linux with real keys, at 1920 by 1080 and at 900 by 1000: a question alone, five questions of five sessions, a decision page beside the cards and in the narrow window below them, Escape twice, held, with words in the reply and after a press on the strip, the Terminal drawer at both heights
      and the widgets of every session beneath it, Projects mode's own Queue, and Help's box. Not run: Windows, macOS, a window manager.
    - A review found that an Escape held into the keyboard's repeats with the keys in a card's reply shut the page at its press and left the reply at its repeats, and the letter `d` typed on then dismissed the question. The page gets such an Escape once now, and its repeats reach no one, in both web views
      by one rule. With real repeats the page of the helper's test got 23 Escapes before and one after, and an Escape held over a right click's menu no longer reaches it at all. It also found that the wide preview's key hid the agent pane unseen beneath the Queue and the widgets of every session, where it does nothing now, and that the Queue
      refused to open in a layout with no preview pane, which it needs no more. Each was red before its mend.
    - A second reading found two more. Two quick Escapes at a page whose script was busy both went to the page, since its title had not changed yet, and ended as the held one had; and an Escape that WebKit gave the view a second time, the first key after a show, was lost. The page gets one Escape for each title now, the next is the window's, and a
      press given again is the page's still, so a page that hangs no longer keeps Escape from the window either. The tests were red before, one with the window told of an Escape that the page had got.
- A decision page that is being read in the Queue stays until the person closes it, on the branch `line08/page-stays`, 2026-12-29 (the maintainer agreed to it that day). It had closed in the middle of being read when its session began a turn.
    - The page's source came from its own repository and went in as it came: a line at the foot of the page says what became of the question, its card answers nothing meanwhile, looks so and is not counted, and a page whose question is asked again is loaded again only where its file, or a file it shows, has changed.
      The test support in `browser.mjs` stayed as it is here, since it is the newer one.
    - The page reads that at the address `open` answered, and the daemon did not hold it: it was one of the window's eight ordinary opens, so the eighth page opened after it ended it, and the page would have started at its top. It is outside the eight now, as the rooms of widgets are, and one function
      (`end_grant`) ends what a page shows in frames together with the page, where a page evicted from the eight had left its rooms until the window ended. The end of the question, another question and the close of the session never ended it.
    - Product: the page 84 lines in, 31 out; the daemon 26 in, 31 out. Tests: one of the address through a real daemon and one of the grants, each red on the daemon before.
    - Seen in the built window under a virtual display on Linux with real keys and stand-in sessions: the session at work (stamped so, with no question kept through it; a turn over a standing question was not tried), its question asked again unchanged with nine pages opened in between (the place in the page and the words typed stayed), with another figure and with another page (each loaded at its top, the words stayed), another question
      of that session, no question, the session closed, also the one the window shows. Enter in the reply sent nothing. In each `Escape` closed the page alone, also with the keys in the reply and held into its repeats, and at the next press the Queue; the page's key, its cross and `Ctrl+q` got out too.
    - The page's cases, 387, and its check in a browser, 674, none failing. Found on the way and left: QUEUE-CARD-MOVES-AS-ITS-QUESTION-GOES and LINUX-VIEW-TOOLTIP-STAYS-AFTER-ITS-VIEW. Not run: Windows, macOS, a real agent, a window on another computer than the daemon's.
    - A review found that the page compared too much and too little: it read every file of the page whole, and missed a figure that a style, a `srcset` or a script names. The daemon serves them all, so it tells now: `open` with `shown` answers `same` where the page and every file asked for at that address stand as they did
      by their length, times and identity, with nothing read, and a new address otherwise. It is wrong only toward a new address, but for the limits the pages' contract names. The type that told a changed git index in the same folder is the one used for it.
      And the script in the framed page tells the page around it where the reader is, and puts them back there. The page used neither before the delivery told next.
    - Tests: one through a real daemon and one of the grant, each of ten rules taken out in turn noticed by one of them; the frame's script in headless Chrome, 22 checks by hand, nine rules taken out in turn noticed. Red before.
    - The review found two faults of the page that held the landing, and its owner mended them in a second delivery, which went in as it came. After a turn that left the question standing, the card of the page being read answered nothing any more: the row of a session at work keeps its question's page, and the page took that for a page
      offered with no question, which no daemon has offered since 2026-12-01; that whole kind of card is gone. And an `Escape` that closed the page also ended the wait for keys meant for the card that went, so the next `Enter` or `d` went to another session's question. With it: the page asks with `shown` and compares nothing; the reader's
      place comes back; the first press on an answer gives it; words typed stay with their question; nothing on a card moves while its page is read (QUEUE-CARD-MOVES-AS-ITS-QUESTION-GOES, Closed). The page 105 lines in, 102 out, its contract 39 in, 27 out, its checks 66 in, 23 out.
    - Seen in the built window with real keys and the real daemon: a turn over a standing question, its heartbeat and its end, then a reply sent and in a second turn an answer, each typed into that session; the caret in a reply whose question went, then `Escape`, `Enter`, `d` and `Enter` at 10 ms each and again a second later, with nothing sent; the question asked again unchanged,
      where the page kept the time it was loaded, with another figure, and with six parts added before the reader's heading, each at the reader's place; the page's file deleted, where the page stayed, the card answered nothing, and `Escape` and `Ctrl+q` got out; and one press on an answer of a card below, sent. The states of the turns were written
      into the scratch registry by the daemon's own rules, copied by hand: no agent's hook ran, and no mail began a turn.
    - The page's cases, 387, its check in a browser, 715, and the frame's, 22, none failing. Not run: Windows, macOS, a real agent, a window on another computer than the daemon's.
- Every widget is one small card, and one full card opens from it over the whole window, on the branch `line08/widget-cards`, 2026-12-29 (asked by the maintainer that day, for whom the tiles, each of a size and a make of its own, did not say at a glance how the jobs were going).
    - The page draws each card's frame and the widget gives one graphic: the title, a dot in the color of its state, what happens now, how old the reading is, how far the job is, whose it is. A web page a job has made is its full card and is drawn on no small one, so a widget of any form may have a page beside its graphic, and
      the sizes `s`, `m` and `l` are gone; a file or a command that still names one goes on.
    - `Enter` opens the full card with the whole window, also from the drawer, `Left` and `Right` go to the next, and `Escape` goes one level out: from the page to its card, from the card to the small ones. The window learns that a card is open from the page's title, which the view tells it for this page alone. One page of a widget lives at a time and stays, unseen, when its card is closed.
      So the rules that kept many pages apart are gone: the order in which they lived, the guards on `focus()` and on dialogs, the filter of messages between frames, the ports.
    - Two states more: a job that waits for its person, in pink, and a thing that is free or at rest, which runs no job. A card whose reading is old is amber, its graphic dim, and what it said is told as the last thing said. One that is done is there until the end of the day. `Earlier` is gone.
    - The cards of every session stand in groups by the node of the shared workspace each session is in, whatever its kind, the shown session's first, and in a group by the names of the session and the widget, so no card moves as its state changes or as the session strip is ordered by use. The hub says the groups by its copy of the workspace, with a guess, said to be
      one, for a session that was placed nowhere. The drawer is as high as one row of cards, by one line in the frame's layout; the other drawers keep the height of the preset.
    - `sot-fe widget series 0.8 --page mine.html --data d.json` sets the graphic and the page in one call, and a call that names neither leaves them. The three ready-made pages lost the layouts for a small tile; 60 pictures of the old and the new, 12 sets of data in five sizes, are the same but for two pixels in one, which the new page draws in both ways.
    - Two quick `Escape`s in a widget's page reached the page as one change of its address and took it one level out; it goes as many levels as the window counted since. Seen with a page that changes its own title every 20 ms: one `Escape` gives the keys back, two quick ones lead to the small cards, one held goes one level, and the page gets none of them.
    - A review found that what a person types for a widget's page went on to the cards where the page let go of the keys, loaded itself again or ended: Enter then showed the session and the rest of the sentence came into its agent's prompt. The page takes no key now from the moment a widget's page has had them until the person's own act, `Escape`, a press or a key of the window; it needs no
      clock, where the pages before had one of a second. And a page that took the keys again at each loss kept its card open for good: after one `Escape` it gets them only by a press or `Tab`, and the next closes the card. Both were red in headless Chrome first and seen mended in the built window with real keys. The new check found a fault of its own kind: the end of such a page threw and the cards stood still.
      With them, by the same review: a series goes on after `asks` and `idle`; an old reading says no time left; a job that is done says so whatever its session asks; one that waits for its person stays, first of its folder, for as long as its file says so; the drawer's hint says what `Enter` does where no full card opens; a slow folder costs its own session its group alone, and the groups are worked out for every
      session's view only; the title counts cards; another label is another job, with no page of the one before.
      A second reading found both closed, and two things that the mends had brought. After a press on the bar's Send or No the card took no key until an `Escape`, and its foot said that the page had let go of the keys: the press is the person's act on the card, which has the keys from then on. And a call of the command that
      left the label out lost the page's data, and a graphic's page with them, so the page of a job that ended opened empty: a call keeps the label, the page and the data that it does not name.
      A last reading found that a look at a session with no Widgets drawer ended what was typed in a card's page, since the window told the page that the drawer was closed. It is told so now only where the drawer of its own session is closed or that session ends; the fixture of the drawer's page was red before, and it was seen in the built window with real keys, by way of a session with no drawer and of one with its own Widgets open.
    - The Widgets drawer is its session's, as the Terminal's, the Julia REPL's, the chat's and the monitor's are, asked by the maintainer on 2026-12-29; it had been the window's and went along at a switch. The way of its own went for it, the drawer it covered and gave back, so another
      drawer that it replaces is closed, as the others do with each other. What it shows over the whole window stays the window's: a switch ends it and the entered session shows its own drawer. `Escape` out of every session's cards leaves the shown session's drawer, where it had closed it, since that drawer is the session's now; the
      third press of the key closes both. Seen in the built window under a virtual display on Linux with real keys, one session with the Widgets open and one with the Terminal: back and forth, by `Enter` on a full card of the other session's, from a full card and back, after `Escape`, and with the session's last widget gone.
    - An answer from a widget's page carries the second of the person's press at the end of its line, by the hub's clock, since it can wait for the agent's prompt and arrive late; a session passes over one that is too old. The line is cut to what the daemon takes in any script, where 400 characters of three bytes each had been refused.
    - The skill `widget` puts the small card first: which graphic says how this job does. Its example, its job and its look were run as the text has them.
    - Seen in the built window under a virtual display on Linux with real keys, with invented sessions on two daemons and a stand-in for the workspace's server: both views, the groups, a full card of each kind, a page that takes the keys, an answer that its session's terminal got, a card with its page under the Queue and back, another drawer after this one.
      A window of the commit before with this daemon, and this window with that daemon: neither gets stuck. The older window opens the full card in the drawer's room, keeps the preset's height, counts by the old rules, does not put the shown session's group first, and has the sessions of other computers under `No project`. This window with an older hub has that hub's tiles, where `Enter` goes to the session.
    - Tests, each rule of the groups, of the daemon's answer and of the command taken out one at a time and noticed: the page's own check in headless Chrome, by hand; the wire's form; the daemon's list and groups; the command; the drawer's steps, and its height in the State fixture. The Windows side compiles, with its tests, and has not run. Not run: macOS, Wayland, a real workspace, a real agent.
- An answer from a widget ends no question of its session, on the branch `line08/widget-answer`, 2026-12-30 (a session trying the build on Windows saw it that day: a question that stood in the Queue was gone, unanswered, after a person pressed Send in a widget; WIDGET-ANSWER-ENDS-THE-SESSIONS-QUESTION).
    - The daemon took each line from a page for the answer to the question that stood. It knows which page asks by its grant: a line from the release's Widgets page answers none now, and one from any other page does as before. Nothing is new in a request, so a page of any age keeps its answer's meaning.
    - Found on the way: for a busy session one line was kept, so a widget's answer turned away a waiting answer to the question, or the other way round, and a question asked meanwhile turned the widget's away. The two wait side by side now, one typed at each look and the question's first, since the prompt has to be drawn empty again between them.
    - Tests, through a real daemon with a stand-in for the agent: `an_answer_from_a_widget_leaves_the_question_standing`, which sends from the Widgets page, the Projects page and a home page, and `a_widgets_answer_and_the_questions_wait_for_a_session_side_by_side`. Both red before; each of the three rules for a busy session taken out in turn is noticed by the second.
    - Read and left: an answer from a card whose question was replaced since the page last read ends the new question (ANSWER-ENDS-A-QUESTION-NOT-YET-SHOWN). Not run: Windows, macOS, a real agent, the built window.
- What a person sends from widgets is lost to no other line, on the branch `line08/widget-answer`, 2026-12-30 (a review of the landing before found the three faults).
    - One rule for the first two: a line from a widget that its page was told waits ends only as it is typed, or as its session or handle goes. A look about 0.4 s after the answer was typed found the agent's box still showing it, took that for a person's text and dropped the widget's line, and a second widget's line took the place of the first; no one was told of either. Such a
      box is looked at again now, as a person's text and a dialog are. The lines wait in the order they came, behind the answer to the session's question, one looked at a tick, and the ninth of a session is refused in words before it is said to wait. The first try is as before, since its page shows the refusal.
    - An answer to a question waits as before, with one a session, and its card says what became of it.
    - The skills told a session that every line from a page had ended its question, so a session closed the turn of a widget's line with `SITREP:` and ended the question itself. `sot-comm` tells the two kinds apart by the time of the press now, and with `widget` says to close with the same question line again. The Codex skills say nothing of such lines, which are typed into Claude sessions alone.
    - Tests, red on the landing before: `what_widgets_send_a_busy_session_is_typed_in_its_order_behind_the_answer`, through a real daemon, in place of the second test of the landing before: its stand-in for the agent keeps the sent line in its box until the test lets it go; and two of the daemon's units, of what ends a line that waits and of the bound. No check reads the skills' words. Not run: a real agent, Windows, macOS, the built window.
    - A second reading saw a person's text that wraps written into the daemon's log at a look for a waiting line, since the gate reads such a box as no input box. The first look at a session whose Stop hook runs logged it too. The log of a reply that waits on has the gate's words now and no row of the screen: `the_log_of_a_line_that_waits_holds_nothing_a_person_typed`, red before. The wake's own line on mail that
      it cannot tell has the same fault and is left (WAKE-REFUSAL-LOGS-A-DRAFT).
- Nothing that a person types into a session reaches the daemon's log, on the branch `line08/draft-log`, 2026-12-30 (asked after a review found a draft in it; the window has kept the same rule since 2026-11-30).
    - Every line that the daemon and the capsule write was read for a row of a screen, a line sent or a detail that quotes one. Eight in the daemon had one and the capsule none (WAKE-REFUSAL-LOGS-A-DRAFT names them).
    - A text that a person typed is a type of its own that prints as its length, a screen is said as its shape in counts, and a handler's error leaves out the value that a request that does not decode quotes. The row spelled out a character at a time is gone, with its four tests; no debug level brings words back, since who needs them can look at the session. What a refused reply tells its page and
      what `sotd status` says are as before. A page reply's lines carry the request's id now, by which they can be matched where the words did it.
    - The bound of the wake's line on refusals is half of the mark's, a minute as before, so the seam that shortens the mark in tests shortens it too.
    - Tests: six through a real daemon with a stand-in for the agent and two of the daemon's units, each red on the commit before; the shape's own table. Not run: Windows, macOS, a real agent. Read and left: a document's formulas and a dead Julia child's last words are in the log, which no person types into a session.
    - A second reading found a reply that ended with no try of its own and no reason in the log, and the lines of refused replies without their request's id. Each receipt is a line now as a reply begins to wait and as it ends, with the reason, in place of three lines for three of its ends, and the id is the one the page sent. Both tests were red before.
- The Queue's cards side by side, and an answer that names its question, on the branch `line08/queue-columns`, 2026-12-31 (the page's part is its owner's).
    - With no decision page open the cards stand in rows of as many as fit, and a page puts them in one column beside it. With it four mends of the page that stays: only the first button is a press; the daemon is asked one ask at a time, 3, 6, 12 and then 30 s after one that failed; the foot says it when no answer has come in eight seconds; and Ctrl
      with an arrow opens and shuts the page from an empty reply.
    - An answer was taken for the question that stood as it came, so one pressed within about 3 s of a new question was typed for that and ended it. `reply` takes the member `question` now, the first 300 characters of the text that `states` gave (and of its options, since the last landing below), and the daemon refuses an answer to another, or to none that stands, as `question_changed`, with nothing typed and nothing
      ended. The daemon compares again at the wake's last look before it types, 1.5 s after the first, for an answer that names nothing too, which had been typed there and ended nothing; the same comparison took the place of the one that a waiting answer had of its own.
    - Tests: `an_answer_that_names_another_question_than_the_one_asked_is_refused`, through a real daemon with a stand-in for the agent and a request like the page's, and a line of `what_widgets_send_a_busy_session_is_typed_in_its_order_behind_the_answer`, both red on the commit before, and each of the comparison as the answer comes, the one before the typing and the cut at 300 characters taken out is noticed; the
      cut's own unit. The page's own checks pass.
    - Seen in the built window under a virtual display on Linux with real keys, made-up sessions and a stand-in for the agent, at 1920 by 1080 (four columns), 3840 by 2160 (eight) and 900 wide (one), with no, one, two and nine questions: the keys along the rows, the page of a card of the second row opened and shut, a question that came while a reply was typed, and `Escape` and `Ctrl+q` out.
      Two faults of the page were seen, which the next landing closes: QUEUE-CARDS-MOVE-AS-A-QUESTION-COMES and QUEUE-REPLY-CTRL-LEFT-IS-THE-WINDOWS. Not run: Windows, macOS, a real agent, a person's use.
- The Queue's cards keep their places while it is shown, and its replies name their question, on the branch `line08/queue-columns`, 2026-12-31 (the page's part is its owner's; it closes the two faults of the look before and ANSWER-ENDS-A-QUESTION-NOT-YET-SHOWN).
    - A new question had come first and pushed every card on, so a press aimed at one could answer another. The order is made as the Queue is opened and kept while it is shown; a new card comes last, and the head says so until it has been in sight. Where one before them goes the cards still move, and a press that answers does nothing for 0.7 s then.
    - Every reply of the page carries the start of the question its card shows, which the daemon's half of the landing before compares. Refused, the card says that nothing was sent, and shows the new question or goes after 6 s.
    - Two faults found as the page's check ran on another computer, whose fonts are of another height, and mended here: a card brought into sight in Chrome could have its ring cut by the head, and two checks rested on the height of a card and on how soon it is drawn.
    - Seen in the built window under a virtual display on Linux with real keys, the real daemon, made-up sessions and a stand-in for the agent, at 1920 by 1080 and 900 wide: a question that came while a reply was typed moved nothing, and the head's words led to it; `Enter` 0.05 s after the cards moved was not sent, and once more it was; an answer to a question replaced, and one to a question ended, just before
      the press reached no session and ended nothing; plain answers and a typed reply each arrived once and ended their question; the two keys in an empty and a filled reply. The daemon's log has the two refusals and no word typed. Not run: Windows, macOS, a real agent, a person's use.
- One rule for what is the same question, on the branch `line08/queue-columns`, 2026-12-31 (a review of the two landings before found both faults; it found none that stops them).
    - A right answer was refused, with no lasting word, where the session had stamped the same question again with another page or another reason for its recommendation: the daemon compared whole lines and the page its own three members. A question is its text and its options with their letters now, for the daemon as an answer comes, just before it types and as it ends the
      question, and for the page. The name that a reply carries has the options too, so one with other options is told apart. What a card says of an answer that was not sent stays until the person acts on it, where the next look had wiped it.
    - What was sent from a dialog's card named no question and was typed for one asked since. The page sends an empty name there, which fits only where no question stands.
    - One note of the review closed with it: a card that stayed to say that its question had ended was counted as new. Four are in the defects list: QUEUE-OPENED-AGAIN-KEEPS-ITS-ORDER (a first mend sorted the cards under the hand as a box of the window's over the Queue closed, and went), QUEUE-CTRL-LEFT-OVER-WORDS-WITH-A-REBOUND-KEY, QUEUE-MOVED-WORDS-IN-THE-COLOR-OF-SENT, QUEUE-GROUP-OF-PROMPTS-NEVER-SHOWN.
    - Older, found by the same reading: an option with the word "recommend" among its own hid itself and the options after it (QUESTION-OPTIONS-CUT-AT-THE-WORD-RECOMMEND).
    - Tests: `an_answer_that_names_another_question_than_the_one_asked_is_refused` through a real daemon, with the same question stamped again as the prompt is watched, other options and an empty name, and new checks of the page, red on the commit before. Seen in the built window under a virtual display on Linux with real keys and a stand-in for the agent: `Dismiss` on a dialog's card as its session asks a question, the same
      question stamped again just before `Enter`, and one that had ended and was asked again. Not run: Windows, macOS, a real agent.
- **2026-12-31, line 0.8: an HTML page of the project shows in the preview, not in the browser.** The maintainer reported that sessions still opened his browser for pages that the preview has drawn since this line, because the skills and the commands told them to; one session made a PDF of a page since it could not see whether the preview had drawn it.
    - Two commands showed a page in two places, and `show-result` refused to show one. Now `show-result <page.html>` goes to the preview like any file, and `sot-fe docs`, which running sessions go on typing from the words they hold, goes there first, says what the window says of the page, and opens the browser only where the preview cannot show it, with the reason in its answer. `--browser` asks for the browser; `--fe`, `--direct`, `--direct-all` and `--shared` do as before.
    - `sot-fe shown` says of a page that it is drawn live, or that its text shows instead. The skills and the manual say the same everywhere: the browser is for an address on the internet and for a person who asks for it.
    - All of that is skills and commands, and works with a daemon and a window of the commit before.
    - A commit of its own has what needs the window and the daemon: the window tells of a page whether it is drawn, is on its way, or shows its text and why, and of itself whether it can draw one at all, so a page for a session that is not on screen goes to the browser at once where the window draws none, and `sot-fe docs` can say that a page is drawn. Two fields that an older window leaves out and an older daemon drops; the protocol number stays.
    - Tests: the shell suites of `shown` and `show-result`, the wire's, the daemon's and the window's own, and the window's native fixtures; the Windows test that runs the skill's own commands follows them (not run here). Operated on Linux under a virtual display with a stand-in for the browser's opener that logs each call: the built commit, and the daemon and window of the commit before with only the new commands. Not run: Windows, macOS, a session of a person.
    - A review found two faults, both seen in the built window and fixed on top. With the home page up, a page went to the browser with the false reason that the window draws none: the home page tells the file by its lines, which the command had read before the cover. And `show-result` in a checkout elsewhere showed the session's own file of the same name, as it had long done for figures.
    - The cause of most of the rest was one: the command sent first, then waited on the window and guessed what it did not hear. Now the page's file and its place are read before anything is sent (no such file, no session's folder, another session's, code from the internet), what lies over the preview is said and not waited for, and the look afterward is 3 s at most, for the one thing only the window knows. The call ends in about 10 s where the daemon stops, where it had taken 128 s; it takes 1 to 3 s else.
    - Tests: eight cases, each red once on the commands before. Operated again with the installed daemon and window of the commit before the first and with the built ones: the home page up, an edit with words not saved, the canvas, a checkout elsewhere, storage behind a link, an import map, and a window with no web view.
    - The second read found that a path with `.` or `..` in it was refused where it goes through a link in the session's folder, as results kept on storage elsewhere are, since the whole path was resolved for the two dots; that a relative name with another session's name was read in the current folder; and that `show-result` said a page linked from outside storage is drawn. All three are fixed. Every way a path is given is one table in the shell suite now, each row with the file the commands before this landing showed (run against those commands) and the one shown now; it was red on 11 of its 41 rows before.
    - The third read found that a file typed through a link of a git worktree, whose links are copied from the main checkout, was refused, though the session's folder has the very same file by its own link. It is shown again, and a file that only the worktree has stays refused. The table has 53 rows; 8 were red before.
- The Queue's cards go down in one column again, on the branch `line08/queue-down`, 2026-12-31. The maintainer used the cards in rows that day and asked for the column back, since it is easier to go through.
    - The rows are out whole, with their styles, the code that brought the current card into sight as they were laid out anew, their check (K17) and their words, and no switch is left for them. The Queue of `Ctrl+q` is the drawer's column at the left again, and beside it the decision page or the line that names its key. What was built on the rows and is not theirs stays: the kept order with `1 new, at the end`,
      the 0.7 s after cards moved, the answer that names its question, "Not sent", the page's four mends and the two keys in a reply.
    - The page's own reader of a question's line still took the word "recommend" anywhere for the recommendation, where the daemon's had been mended the same day. It has the daemon's rule now, and the cases are one table that both read (`rust/backend/pages/tests/questions.json`), so that neither changes alone.
    - Tests: the table in the page's check (K20), 5 of its 16 cases red with the reader before, and in the daemon's unit; the four checks of the page pass. Seen in the built window under a virtual display on Linux with real keys, made-up sessions and a stand-in for the agent, at 1920 and 900 wide: nine questions gone through down and up, the page of the fifth opened and shut, a question that came while a reply was
      typed, which moved nothing, the head's words pressed, and the reply sent, once. Not run: Windows, macOS, a real agent, a person's use.
- A pinch on a touchpad reaches the page on Windows, on the branch `line08/pinch`, 2026-12-31, after the maintainer met a 3D page in the preview that did not zoom by it.
    - `SetIsPinchZoomEnabled` is set alone on every Windows view, right after the build and before its first load begins (WebView2 applies a setting made later only at the next load). wry sets it from the same switch as the engine's zoom keys, which stay off.
    - Measured in headless Chromium 134 on Linux: a page hears a pinch as 16 `wheel` events with `ctrlKey` and, where it prevents them, stays at its size; another page is enlarged to twice its size. Another address, of the same server or another, and the empty page are at their own size again;
      a move inside the page and the same address loaded again keep the enlargement.
    - Linux is left as it is: Ctrl with the wheel reaches the page in the helper, by a key and a wheel of the X server, and enlarges nothing; a pinch is the engine's own there (LINUX-VIEW-PINCH-IS-NOT-THE-PAGES, a note).
    - Test: `windows_view_lets_a_pinch_through_and_keeps_the_zoom_keys_off`, a desktop test, which compiles here and has not run. Not seen: a pinch on a real touchpad, on Windows or Linux.
- **2026-12-31, line 0.8: a file that is not there is refused, and the commands that show one start few programs.** Three leftovers of the landing before, which a session met as it tried that one on Windows.
    - `show-result`, `sot-fe preview` and `sot-fe docs` refuse a file that is not there in the same words, before anything is sent. Another session's folder is asked of the daemon first, so its files are looked at too; only those of a daemon on another computer cannot be, and that is said. A backslash in a path is a `/` on Windows.
    - What a call costs on Windows is starting programs. A request had built its hello anew (seven programs, ten on Windows), written it through a process of its own that then slept, and looked for the reply with `date`, `grep` and `jq` at every turn; `docs` made five such requests. The library holds one connection now for as many requests as a command has (`sot_ask`): its input is a descriptor of the shell, whose close ends it, so there is nothing to kill, and one `jq` looks for the reply. Plain text is quoted with no `jq`,
      each answer is read by one, and `docs` asks for no list of sessions where its own environment has the folder. `docs` starts 48 processes where it started 403, `preview` 34 where it was 125, `shown` 25 where it was 72.
    - Tests: `case_a_file_that_is_not_there_is_refused`, `case_a_backslash_is_a_letter_but_on_windows`, `case_a_call_starts_few_processes` and four rows of the table of paths, red on the commands before; rows for a signal at the connection that the main shell holds; every suite that reaches the shared client, under bash 5 and 3.2; and the built daemon with no window. Not run: Windows and macOS, a window.
- **2026-12-31, line 0.8: the check of the Widgets page runs in parts.** `rust/backend/pages/tests/widgets-check.mjs` was one pass of 159 s on the computer it was measured on; it is 34 parts now, side by side as those of `page-check.mjs`, 11.5 to 15.2 s there with 32 at once, 44 s with four and 170 s with one. The same 85 checks by name, and that no script of the page failed once for each part.
    - Each part has a browser and an invented hub of its own, and the first runs showed what the one pass had hidden: a press sent before the page in the card was drawn never reached it. Three checks of a page that takes the keys by itself had passed for that reason; they press in the drawn page now, and found WIDGET-PAGE-KEEPS-KEYS-TAKEN-AT-THE-ESCAPE, which is open. They try up to three times and say so when they meet it.
    - Two checks that could fail by chance are mended: the groups' looked at the address where the page follows it an event later (4 of 192 runs, in the old pass as well, none of 320 now), and the states' compared a time across a minute's end.
- **2026-12-31, line 0.8: a failing root Julia test shows no variable of the caller's.** One test printed the environment it ran in as it failed, a command shown with its environment would have too, and any test to come could. The whole suite runs inside `in_home`, which cleared the `SOT_` variables; it clears all now but a list by name.
    - Test: `test/environment_tests.jl`, a child with a made-up variable in which tests fail in three ways that show an environment; red with the rule before. 989 root tests pass on Linux in a UTF-8 locale. Not run: Windows and macOS, for which the list was written from what their programs need.
- A page in the preview stays alive while another session is shown, on the branch `line08/pages-stay-alive`, 2026-12-31. The maintainer turns and zooms 3D pages in the preview, goes to another session and comes back; the preview had one web view, a session change emptied it, and the return loaded the page anew.
    - The window keeps one page for each of the last four sessions that have one, each in a view of its own, hidden while another is shown; a fifth session ends the page shown longest ago with its view, and another page of a session takes that session's own view. A page is loaded anew when a file it was loaded with has changed or its computer's daemon was started again. It goes with its session.
    - The daemon's part is in commits of its own: a slot's open names the grants the window still uses and ends the others, so only the window counts, and the answer says how the page stands. At each return the window asks the same open again; the same answer loads nothing, and that one question covers a changed file, a restarted daemon and a link that came back. An older window holds one page as before, and a window on an older daemon has its page load at each return as before; both were run, with the first form told below.
    - What went: the emptying of the page at each session change, under the home page and at a link's return, and the grant asked before anything could show. What stayed is the emptying of a page that is known to be old, and the wait out of sight for a page that loads.
    - Seen while operating it: a page whose pane had taken another size while it was hidden came back for 20 to 30 ms at its old size with black beside it, since the engine draws the frame it held first. The helper now brings such a page in at its second draw, and a page behind keeps its own size until it is in front, so sessions with different drawers lay nothing out anew.
    - The first form kept four pages of whichever sessions, and a review of it found two faults by operating it: a walk over page files in one session's tree ended every other session's page, and a session with no page and another drawer had the page left before it laid out anew. Keeping one page a session closed the first and took out the rule for a page opened by hand with its marks through the request, the reply and the source; a hidden page is given no size now, which closed the second. The review's third point, that a redrawn figure beside an unchanged page was not noticed, is closed in the daemon: the preview's grant keeps how each file it served stood, as a question's page does, and looks again at the return, which took the place of the word made of the page's own file. What a script fetches by itself does not count, by the `Sec-Fetch-Dest` header, which WebKitGTK 2.52 and a headless Chromium 134 were seen to send to this computer's own address.
    - Seen in the built window with that form: a report with two figures, a style and a file its script reads twice a second. Left and come back to with the read file written again, it stood as it was left, 22 ms after the key; with one figure written again, with the style, and with the report itself, it came back new, the old form for 18 to 19 ms and the new one 0.2 to 0.36 s after the key; a file beside it that it does not show changed nothing. Five pages of another session walked up and down in the tree left the report as it was, in two views, and so did a session with no page whose pane was taller, its scroll at the end included.
    - A second review found two things more in that form. The page a fifth session pushed out was heard until the new one had come, since an address overtakes the empty page sent before it; a view now ends with its session's page, and no view goes to another session, which took out the use of an empty view by the next session. And the look at the files waited without end for storage that did not answer, and loaded a page anew where it was slow; the whole look has one second now, past which the page is kept, and one look at a time waits. Seen in the built window: four sessions' pages and a fifth's first one with the first playing, nothing at a private sound server from the leaving on; and with a figure that did not answer, the report as it was left 16 to 25 ms after the key in four returns, one look waiting, another session's page that had changed loaded as ever, and the other figure's change shown at the first return after the answer. To load a page again by hand the web view's own menu has a reload, seen on Linux; its data came back new and the page was kept after it as before.
    - Measured on Linux, in the built window under a virtual display with real keys, two sessions with a WebGL2 page each, away and back ten times: the page on the screen 16 to 31 ms after the key, before 132 to 363 ms; angle, step, scroll and typed text as they were, one load. A hidden page that draws at every frame takes 0.25 to 0.3 s of processor time in 30 s, also with three hidden. Memory of the helpers with a 12 MB WebGL2 page: 361 MB with one, 584 MB with two, 1.0 GB with four, up to 1.2 GB after the views had taken other pages.
    - Also seen there: five pages, a file replaced while hidden and while shown, a fetch after a return, a link that ended and came back, a daemon stopped and started, a session closed, and the help box, the home page, Projects, the Queue, the Widgets drawer and edit mode over a page. A private sound server heard nothing of a hidden page and the page again at its return.
    - Tests: the daemon's four and the wire's one, the owner's rules, the views' order and size, the helper's rule and its screen reading, and two native fixtures; those that could be run on the code before their rule were red there. The helper's own suites ran once: one of 70 failed, `helper_sends_other_origins_outside`, for the cause that is in `docs/defects.md`, and passed three times after.
    - Limits: the first page of a session starts a view, 0.7 s from the ask in place of 0.1 to 0.3 s; the old form of a changed file shows for one answer's time at a return; a worker that computes without end goes on in a hidden page on Linux. Not run: macOS, a far computer over ssh, a person's use.
    - First run on Windows, on 2027-01-01, by a session operating the product on a Windows computer, at `6c7d8032d`: the second frame 22 to 56 ms after the key; hidden pages asleep at once and without sound; size, scroll, typed text and 3D views as they were left; a figure written anew drawn at the return, the old form standing for about 0.1 s; the page of a fifth session ends the one unseen for the longest time; four small pages held 295 MB. Not tried there: a real keyboard, large pages, a far or a restarted daemon, the home page over a kept page.
- **2027-01-01, line 0.8: the preview commands no longer report failure on Windows.** A session operating the line there met it in the landing of 2026-12-31 that has the commands start few programs (PREVIEW-COMMANDS-FAIL-ON-WINDOWS-THOUGH-SHOWN): one line stripped the carriage return of the native `jq.exe` inside an array's parentheses, which Git Bash does not do.
    - Bash on Linux strips it in both places, so no run of a command here shows the fault. `under-bash.sh`, which the gate runs, has a scan for the form (`cr-strip-in-array`), red on that line and on no other; and `preview` has a case with a `jq` that ends its lines so, as `shown` had. The three commands were right on Windows with this form of the line, tried there by that session; the commit itself is not run there.
- **2027-01-01, line 0.8: the widget skill says that both cards are made from one reading.** A session that wrote two widgets found that its small card and its full card said different things: a number in `now` counted runs that the page did not draw, and a picture was drawn again after the job's end with the widget's file left as it was. The cards of the product take their words from that one file and were right; the skill had no rule for what a job's own program writes.
    - The skill has the rule once, where it ends with the small card, and three sentences there that said less are changed: the picture that was only to be saved first, the `done` that was to be written once, and the look that was to be taken once. The manual's page says it of a picture.
    - Words only. In the same landing the first run of the kept pages on Windows is told in their entry above, in the web view's contract and in the manual, and one fault seen in it is in the defects list, open: PREVIEWED-FILE-LOST-AFTER-A-SHORT-FIRST-SHOW.
