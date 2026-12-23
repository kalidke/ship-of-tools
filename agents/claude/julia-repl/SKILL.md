---
name: julia-repl
description: Run Julia in the workspace's persistent REPL (`sot-fe repl run|eval|interrupt|status`) instead of spawning `julia` — the packages stay loaded between runs and the call returns real collected output (stdout, stderr, values, errors, figure paths). Every Julia run in the workspace goes through it, one-line checks and test runs too, except in the four cases listed first, which need a fresh `julia` process. Read this before the first call.
---

# julia-repl — the workspace already has a warm Julia

**House rule: every Julia run in this workspace goes through its persistent
REPL. Do not start `julia` yourself.** This holds for the whole session, for
one-line checks and test runs too, and also after an error. A fresh `julia -e`
pays the whole precompile + load bill every time (40 s for a Makie-flavored
package; minutes for a headless test file). The REPL pays it once per workspace.

There are four exceptions, and in each a fresh `julia` process is required:

- code that defines a stand-in for real code, such as a stub module or a
  replaced package function: the REPL is shared, and the stand-in would hide
  the real code from everyone after you;
- a measurement of what someone waits for when starting Julia;
- code of another checkout or project than this workspace's folder: the REPL
  would load this folder's copy;
- parallel or long jobs: the REPL runs one thing at a time.

```bash
sot-fe repl eval "$SOT_WORKSPACE_ID" --code 'using Pkg; Pkg.status()'
```

`$SOT_WORKSPACE_ID` is already in your environment and is the canonical id —
no lookup. `sot-fe repl status` with no argument lists every workspace whose
REPL has been started.

### In Windows PowerShell

Choose one line and check `$LASTEXITCODE`. Use absolute paths for `$code` (one or two lines
of Julia in a UTF-8 file without a BOM), `$file` (a saved Julia script) and `$origin` (an
optional UTF-8 label file without a BOM or final newline). Keep code and labels off the
PowerShell command line. Read the interrupt and reset warnings below before using either.

```powershell
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" --stdin-file $code sot-fe repl eval $env:SOT_WORKSPACE_ID --stdin
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe repl run $env:SOT_WORKSPACE_ID $file --timeout 120
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" --text-file $origin sot-fe repl run $env:SOT_WORKSPACE_ID $file --origin
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe repl status
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe repl status $env:SOT_WORKSPACE_ID
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe repl interrupt $env:SOT_WORKSPACE_ID
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe repl interrupt $env:SOT_WORKSPACE_ID --force
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" sot-fe repl run $env:SOT_WORKSPACE_ID $file --fresh
```

For a returned figure set `$figure` to its workspace-relative path. For a separate process,
put the Julia code in a file, set `$env:PROJECT` and `$env:FILE` to the absolute paths of the
checkout and script and write `exec julia --project="$PROJECT" "$FILE"` to a UTF-8 Bash
file `$fresh` with LF endings. The worktree skill below is Unix only. On Windows use a
separate process for an existing checkout or open that folder in its own row.

```powershell
& $env:SOT_GIT_BASH "$env:SOT_COMM_HOME/bin/comm-windows.sh" show-result $figure
& $env:SOT_GIT_BASH --noprofile --norc $fresh
```

## THE RULE — `Main` is shared and forever

The kernel is the **workspace's**, not yours: the owner's REPL drawer, every
later session and all your subagents eval into the same `Main`. Julia cannot
undefine a module, and a `const` rebind is a one-way door.

- **REPL** for code that reads the loaded world: run the real package's
  tests, call its functions, reproduce a failure, inspect state, iterate on a
  computation.
- **Fresh `julia` process** for anything that *defines a stand-in for real
  code*: stub modules in `Main`, `include_string` with imports redirected,
  method piracy, `const` rebinds, a test-tier `ENV` later runs must not see.
  There, a fresh process is the **correct choice, not a failure to use the
  REPL** — those stubs would shadow the real package for the owner and for
  every run after yours, permanently.

The test: *would the owner's next eval be wrong because of mine?* Yes → fresh
process.

## THE SECOND RULE — one kernel, one eval, no queue

There is **one kernel per workspace** and it runs **one eval at a time**. An
overlapping run is not queued and not retried — it comes straight back as
`outcome: busy` and nothing ran. The owner's REPL drawer is the same kernel,
and so is every subagent you launch.

On `busy`, wait a little and ask again. Work that would keep meeting it is
divided, not retried in a loop:

- **REPL** — the sequential work of ONE agent:
  reproduce a failure, iterate on a function, rerun a suite against
  already-compiled packages, inspect state between runs. This is where the
  40-second package load stops being paid per run.
- **Fresh `julia` processes** — parallel fan-out, always. Twelve subagents
  running tests want isolation anyway (see THE RULE), and pointing them at
  one REPL turns a working parallel run into a stream of `busy` rejections.

If a fan-out must share compiled packages, serialize it through one caller
that owns the REPL, and let the others stay on fresh processes.

## PARALLEL LANES IN WORKTREES — a row per lane, or fresh processes

A REPL belongs to a **row**: its project is the row's folder, and a row has
exactly one. There is no REPL per worktree, per subagent or per session
inside a row. Lanes that each edit their own copy of a package (one git
worktree per lane) choose one of two shapes:

- **A lane that runs Julia again and again is a row of its own.** The
  session makes it with the worktree skill (`comm-worktree-new.sh`): a worktree and a
  row bound to it. That row's REPL runs `--project=<the worktree>`, loads
  that lane's copy of the package once, and keeps it warm. The lane's own
  agent drives it with `sot-fe repl run "$SOT_WORKSPACE_ID" <file>`. The
  session that launches the lanes makes these rows, never a subagent.
- **A lane that is a subagent uses fresh processes:**
  `julia --project=<its worktree> <file>`. Each run pays the load: the
  dependencies' precompiled caches are shared from the depot (paid once per
  computer), but loading them, and recompiling the lane's own edited
  package, is paid on every run. That is the stated price of a subagent lane.

Never point a subagent's `repl run` at a file in its own worktree: it runs in
the **parent row's** kernel, with the parent's project and the parent's copy
of the package (it prints a note and does not switch), so the lane tests the
wrong code, and two lanes collide as `busy`.

**Revise is not needed, and no session installs it.** `repl run` re-includes
the file you run on every call, so what that file defines is always current.
A package's own source is loaded once by `using`; after editing it, `--fresh`
reloads it, or `using Revise` first if the person's own default environment
already has it. No session adds Revise, or any package, to a shared default
environment (`@v1.x`): it is the person's, every Julia process of theirs on
that computer reads it, and a change there reaches all of them.

## HOW TO CALL IT — a line or two, or a file

Every call is one of two shapes, never anything in between:

- **A line or two with `eval --code`.** Read a value, check state, call one
  function: `names(M)`, `stage_position(RIG)`, `length(frames)`.
- **Anything longer goes in a `.jl` file under the workspace root, run with
  `repl run`.** That means a loop, a sequence of hardware steps, a
  multi-line function, or anything you expect to edit and run again.
  Keep these in `dev/output/repl/<purpose>.jl`, one file per purpose, and
  edit it in place between runs.

Why a file wins past two lines:
- **Errors carry the file's line numbers.** An error comes back as
  `in expression starting at …/zstack.jl:14`, not a position inside a
  quoted shell string.
- **No shell quoting.** `$`, quotes and backslashes in Julia code stop
  fighting the shell.
- **The owner can read exactly what ran.** The file is a record of the
  step, and re-running it after an edit is the iteration loop.
- **It is re-runnable.** `repl run` re-`include`s the file, so edited
  definitions take effect without Revise.

`repl run` keeps the kernel's project. If the file sits under a different
`Project.toml`, it runs anyway and prints a note; it never switches. A file
that errors partway leaves everything it defined before the error in `Main`.
Fix the file and run it again; don't patch around the half-state with
evals.

## Commands

| Want | Command |
|---|---|
| Run a `.jl` file, get its output | `sot-fe repl run <ws> <path> [--timeout <s>]` |
| Run a line or two | `sot-fe repl eval <ws> --code '<julia>'` |
| Is there a live kernel? | `sot-fe repl status [<ws>]` |
| Stop a runaway eval, keep the packages | `sot-fe repl interrupt <ws>` |
| Restart the kernel, then run a file in it | `sot-fe repl run <ws> <path> --fresh` |

`<ws>` = workspace id, label or slug. Exit 0 on `outcome: ok`, 2 otherwise.
`--fresh` **destroys `Main`** (it restarts the kernel) and is
fire-and-forget — output goes to the owner's drawer, not to you, so read a
result with a call after it. Use it when you mean to reset, e.g. after a
struct change.

## What you need to know before the first call

**Project.** The kernel runs `--project=<workspace root>`, with the default
load-path entries still on it. A run cannot name a different project, and
`--fresh` restarts into the same one; only where the workspace root has no
`Project.toml` does it take the one nearest above the file. `Pkg.activate`
inside an eval is process-global — it changes the project for the owner and
every later run until a restart, so do package work (`Pkg.add`,
`Pkg.instantiate`) in the workspace's own project and never leave another one
activated.

**ENV.** Same process, so `ENV["X"] = …` persists into the owner's next eval.
Use `withenv(...) do … end` so a test tier cannot leak.

**Detecting busy.** Read the `outcome:` token on the first line of the
output — the exit code does not tell you: 0 only for `ok`, 2 for `busy`,
`error`, `timeout`, `restarted` and `repl_died` alike. `outcome: busy` means **nothing
ran**; your code is fine and someone else's run is in flight. `repl status`
has no busy bit, so a rejected run is the only way to learn it. `outcome:
restarted` means a restart (`--fresh`, or a fresh run from a window) retired your run
before it ended: it did not finish, and the kernel's `Main` is a new one.

**Timeouts.** `--timeout <s>`, default 120 s, clamped to [1 s, 30 min]. A
timeout does **not** cancel: you get `outcome: timeout` with partial output
while the run continues — and the kernel stays busy for the owner and every
other agent until it finishes. Same for a call the tool layer kills on your
side. An overlong eval is therefore not just your problem; keep runs short
enough that the owner is not locked out, and say so if one wedges. Never re-run blindly after either — check the
`run_id` or the drawer first, or you execute the side effects twice. Budget
generously for the first call per workspace (precompile).

**Interrupt.** Lands at the eval's next yield point; an eval that never yields
but has a safepoint (a loop that allocates or calls, such as a `sin` loop) is
stopped by the one interrupt signal the daemon sends while the eval runs, within
about two seconds, and the kernel keeps its state. Code with no safepoint (an
integer loop, `while true end`) ignores that signal and the interrupt
is answered with an error that says so; `--force` forces it (under heavy CPU
load it may not, and its answer says so), and forcing can crash or hang the
REPL inside C code (BLAS), while compiling or collecting garbage, and lose its
state. `--fresh` is the escalation for that and for an eval
that catches `InterruptException`. On Julia 1.12, 1 of 20 interrupts of a loop that ends on its own at that very moment was answered with an error (`InterruptException`, code `repl_exception`) while the REPL kept running and kept its state; a signal that arrives as the REPL idles between evaluations can end it on 1.12, which only a synthetic signal has produced. Never kill the kernel by pid.

**Output.** Collected and returned at the end — nothing streams. stdout+stderr
are capped at 256 KiB combined and the cap keeps the **head**, so a long test
log loses its tail, which is exactly where the failure summary lives
(`[output truncated]` marks it). Values and errors cap at 64 KiB each.
Figures spill to files under `<ws>/.sot/runs/<run_id>/` and you get the
paths — pass them to `show-result`. For a big log, redirect to a file inside
the eval and read the file.

**Display.** On a Linux backend the kernel has an X display of its own, a
private Xvfb that only it can open, so `using GLMakie` works and a GLMakie
figure you return comes back as a figure path, as a CairoMakie one does.
Nothing appears on any screen: return the figure, or `save` it. If that
display ends, the REPL ends with it: your next run starts a new REPL with a new
display, and its stderr says so first (`sot: the REPL before this one was
ended because its own display (Xvfb) ended ...`); what the old one defined or
loaded is gone. A process your code starts, `detach`ed or not, holds that
display too and ends when it does: at a restart, a `--fresh`, the REPL's death
and its row's end. On a host
without Xvfb the kernel's first run says so in its stderr (`sot: this REPL has
no display of its own (...)`); use CairoMakie there. For an interactive figure use WGLMakie and `wglshow(fig)`: it serves the figure on a port the OS assigns, at an
address with a secret in it, so no other account on the box can open it, and one window opens it: the window in use,
the one the user used last (none while that window is away and no other window on its computer is connected; the REPL run is not told). `wglshow(fig; open = "<fe>")`
(the name `sot-fe --fe` takes) opens it on that frontend instead. Never copy a figure's address into a command, `sot-fe open-url` included: every account on the
box can read a command line. Serve every page you want to look at through `wglshow`. A page your own code serves
on a port it opens itself can be opened by any account on that box.

**Revise is not loaded.** A file you `repl run` is re-included each time, so
its edits take effect. An edited package source loaded by `using` does not
change the next run: `--fresh`, or `using Revise` first when the person's
default environment already has it (see PARALLEL LANES; never add it).

**Lifetime.** The kernel outlives your session, a `/compact` and every
subagent. If it has exited, the next call starts a new one. What you leave in
`Main` is what the next session finds.

**Visibility.** Every session run registers an entry in the owner's REPL
drawer, labelled `⟨origin ▸ display⟩` — `--origin <who>` sets the label.
There is no quiet mode.

## Don't

- Pass more than a line or two through `--code`: write the file and
  `repl run` it.
- Define stubs, redirect imports or rebind consts in it — fresh process.
- Drive it from parallel subagents: the second one gets `busy`. A lane that
  needs a warm Julia is a row of its own (see the worktree skill).
- Add Revise or any package to a shared default environment (`@v1.x`).
- Re-run after a timeout or a missing response — the first run is still going.
- Kill a wedged kernel by pid: `interrupt`, then `--fresh`.
- Reach for `--fresh` to "make it clean": it re-pays the whole precompile
  bill, which is the cost this skill exists to avoid.
