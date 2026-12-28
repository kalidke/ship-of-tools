# codex state-nav hooks — why `hooks.json` looks like that

Companion to `hooks.json` in this directory (ADR 0031). The documentation lives
here and **not** inside the JSON, for a reason given below that cost the project
weeks of silently-missing session colours.

`hooks.json` wires codex lifecycle events to the shared `comm-status-*.sh`
scripts, so a codex session reports its work-state into the state-nav exactly
like a Claude Code session does:

| event               | script                     | state            |
|---------------------|----------------------------|------------------|
| `UserPromptSubmit`  | `comm-status-working.sh`   | working / green  |
| `PostToolUse`       | `comm-status-heartbeat.sh` | working / green  |
| `Stop`              | `comm-status-idle.sh`      | closing marker → done/blocked/waiting; else done (blue, human-started turn) / idle |
| `Interrupt`         | `codex-status-interrupted.sh` | matching root turn releases its floor and permission wait |
| `PermissionRequest` | `codex-status-blocked.sh`  | dialog / red until the call returns |

On Windows the installer derives the cache plugin's `commandWindows` from this table and leaves
the global plugin alone. A row enables only the cache plugin. Windows PowerShell 5.1 runs Git Bash by
absolute path, passing the dispatcher path and script name as data. No PowerShell pipeline reads the
hook's input or output. Without a Codex row the command exits before running Bash.
[Messaging](../../../rust/backend/src/comm/CLAUDE.md) decides when a failed identity check returns a
[hook warning](https://developers.openai.com/codex/hooks/#common-output-fields) (`systemMessage`).
A nested session
can run with `SOT_COMM_HOOKS=off`. Otherwise check that the process runs under the right row.
How Codex displays the warning still needs a live check (`CODEX-WINDOWS-PANE`).
In `/hooks` expect the five commands above plus four row commands. Both `SessionStart` and
`UserPromptSubmit` run `sot-codex-binding-hook.sh` for the current root conversation. An invalid
or child event leaves the file alone. `SessionStart` also runs `sot-codex-session-start-hook.sh`.
Only clear, compact and resume return the successful read-only bootstrap as context. A session that
loads a conversation without a start event refreshes its binding on the next prompt. The daemon
requires a binding newer than this run. Global registration and `ccx` below describe Unix.

The third `UserPromptSubmit` command runs `sot-selection-hook.sh`. It drains the prompt, then
prints the file named by `SOT_SELECTION_FILE` through Git Bash. PowerShell receives only the
script name as a dispatcher argument. A drawing supplies the path to its PNG. While the
selection stands, the hook prints it once per prompt, including after a reset or resume.
Only a Ready Windows Codex session with a fresh binding earns `shared`. Without that evidence
the selection stays in the file and the answer is `held`. Clearing removes the file. The
Windows fixture checks the installed commands' output. A live model opening the PNG is unverified.

In a row, a root prompt records its conversation and turn ids with its working state. A late permission,
tool return or Stop with a UUIDv7 timestamp earlier than the recorded turn leaves the current turn alone. A held Stop keeps the owner
until the matching Stop finishes. A matching Interrupt ends the working state and permission wait and preserves
the session's declarations. A root prompt missing either id clears the previous owner. Child events follow the ordinary hook behavior.
Codex 0.171.0 in a scratch home supplied the same ids to both Stops across a hold, sent Interrupt without a
following Stop on Escape, identified child events with `agent_id`, and resumed an already-loaded thread without
SessionStart. The row's state hooks read no binding file.

`PermissionRequest` maps to the `dialog` fact (red) because a permission prompt
is codex's nearest "needs the USER to act". Its payload carries a top-level
`tool_name`, which is why `codex-status-blocked.sh` can name the asking tool in
the summary. The red clears when the approved call's `PostToolUse` reaches the
shared heartbeat script, and at the latest at the turn's Stop or the next
prompt; the hook no longer ends the turn. The heartbeat finds an open dialog by
`state/dialog-<SOT_WORKSPACE_ID>.marker` (codex sets no session id the scripts
read), so a codex session with no `SOT_WORKSPACE_ID` writes no marker: a dialog
it raised reads red until its Stop or its next prompt. Every row's session has
one.

Because these are the same bin scripts the Claude adapter uses (the payloads
share the field names that matter — notably `prompt`), a codex row is a set
of FACTS reduced the same way (ADR 0044 amendment, 2026-09-19): `dialog`
(red, set by the `PermissionRequest` hook above), `floor` (green, set by the
`prompt` event to the origin), `question` (red), `waiting` (purple), `done`
(blue) and `note`. The display picks the highest priority fact present —
dialog, then question-with-no-floor, then floor, then waiting, then done, else
idle — recomputed on every write. Every script self-gates on
the pane's registry row, so codex sessions **outside** Ship of Tools are
silent no-ops.

On Unix `ShipTools.update_comm()` deploys the file into the sot-comm plugin under
`$CODEX_HOME` (`codex plugin add` re-copies it on every run, so a repo edit does
propagate — verified).

## Row skills on Windows

The cache plugin carries its hooks and the seven skills named by `WINDOWS_ROW_SKILLS` in
`src/codex.jl`. That list is a subset of the eight entries in `agents/codex/shared-skills.txt`.
Only the row supplies the enable flag. A default plain launch gets none of those skills.
The installer copies each directory from `agents/claude`, including its resources. Add
a skill to `WINDOWS_ROW_SKILLS` only when its entire command list works. Windows PowerShell
runs the absolute `SOT_GIT_BASH`. The dispatcher reads text from files, using `--stdin-file`
for standard input and `--text-file` for the final argument.

| Skill | Command inventory and Windows route |
|---|---|
| `decision-page` | `Copy-Item -Recurse` copies the template and its fonts. Git Bash runs the skill's `check.sh` by absolute path with the page's as its one argument. The script asks the installed `comm-context.sh` for the session's name and the row's `sotd` for the parts of the question line, reads the page with `jq`, `sed` and `tr`, and draws it with Chrome or Edge where one answers (`cygpath` spells the paths for it). Not run on Windows yet. |
| `julia-repl` | `sot-fe repl eval --stdin` replaces inline `--code`. The same dispatcher runs `run` with timeout, label from a file or `--fresh`, `status` with and without an id, `interrupt` with and without `--force`, and `show-result` for a figure. Standalone `julia -e` and `julia --project` use a script file. Open a separate row for a second persistent kernel. |
| `project-log` | Git Bash runs the setup (`git rev-parse` or `pwd`), `titleize` and `slugify`, then `init`, `add-experiment`, `add-journal` or `update-assets`. The blocks use shell tests, `printf`, `echo`, `tr`, `awk`, `sed`, `grep`, `date`, `basename`, `dirname`, `mkdir`, `cp`, `mktemp`, `mv`, `rm`, `find`, `sort` and `cat`. Keep the two line-matched resources at LF. |
| `sitrep` | No shell commands. The session writes the closing marker in its reply. |
| `sot-shared` | `sot-fe shared read` takes no argument, `.` or a name from a file. `shared change --stdin` reads JSON from a file. Git Bash uses `od` and `tr` for random ids (Unix also uses `head`), `git remote get-url origin` and `git rev-parse --show-prefix`. A local pipe gets the native folder path. |
| `sot-status` | The dispatcher calls the row's daemon for `status`, `status --json` and `topology status`, and the installed `sot-fe` for `version`. |
| `show-result` | The dispatcher runs the wrapper with and without `--caption`, `sot-fe preview`, `shown`, `docs` (including `--fe`), `open-url`, `reveal` and `notify`. Captions, addresses and notices come from files. Run the preview after saving in Julia. The Windows clipboard fallback is a reply and `/copy`. The Unix terminal loop has no ConPTY equivalent. |
| `widget` (held) | Its commands (`sot-fe widget` with free text and data on standard input, a page's file, a browser for the look) were not run from PowerShell. `docs/src/guide/widgets.md` says how a job writes the file itself. |
| `worktree` (held) | `comm-worktree-new.sh` can run `git worktree add` before `comm-spawn.sh` receives an invalid folder-derived handle. Git Bash can copy a link's contents in place of the link. `comm-worktree-status.sh` and `git worktree list` can show the checkout. `comm-worktree-sync.sh` cannot find that family and `comm-worktree-clean.sh` needs a successful despawn unless told to keep the session. Manual `git worktree remove` and `git branch -d` can remove a merged checkout. `comm-despawn.sh` still needs a valid session. |

On Linux `test/codex_publisher.jl` checks each installed skill for a PowerShell form, except
the command-free `sitrep`. The suites in `agents/tests` cover CRLF output from jq
(`test-sot-fe-shown.sh`), the native path sent over a pipe (`test-sot-fe-shared.sh`)
and the row's daemon path, arguments and status (`test-hook-commands.sh`).

`rust/backend/tests/codex_windows.rs` runs the installed examples through Windows PowerShell
and Git Bash with a decoy Bash on PATH, a project path with spaces and an accented letter,
and recorded daemon replies. The separate manual `codex-discovery` job runs the offline
CLI renderer with the row's launch overrides and with plain launches before and after.
Selection by a model and discovery on resume still need live checks.

## Unix hooks in the row plugin

The separate `sot-row` plugin uses `agents/codex/row-hooks.json`. On `SessionStart` and `UserPromptSubmit` it
saves the root conversation UUID from the event's `session_id` in the file named by the Codex leg.
A successful binding writes silently. The prompt event also runs the selection command, which prints the
window's selection. A separate session-start command wraps the shared read-only bootstrap on clear, compaction and
resume. It puts the handle, handoff and any open question in `hookSpecificOutput.additionalContext` for the model.
Startup already gets the launcher prompt. Forks and child starts receive no recovery text. The launcher checks both
event definitions before marking selection available.

## The two rules this file must obey

Measured against codex-cli **0.146.0** using codex's own `/hooks` TUI panel,
which reports an `Installed` and `Active` count per event, and corroborated
against the 0.142.4/0.142.5 binaries and the `codex-rs` source.

**1. Only `"hooks"` may appear at the TOP level.** The hooks config struct is
`deny_unknown_fields`, so a single unrecognized top-level key makes codex reject
the **entire file** — every event drops to `Installed = 0`, with no error printed
anywhere: not at startup, not in a log, not to the session. This file used to
carry a `"_comment"` key holding the notes now in this README, and that one key
was enough to disable state reporting for the whole codex fleet. Verified by
deleting only that key from an otherwise byte-identical file (`Installed` 0 → 1
on all four events) and reproduced with a differently-named key (`_note`).
**Do not put prose back into `hooks.json` — it belongs here.** `install_comm`
now fails loudly if a stray top-level key reappears.

Note the asymmetry: unknown keys *inside* the `hooks` object are ignored
harmlessly; only the top level is fatal.

**2. Event keys are PascalCase.** `UserPromptSubmit`, `PostToolUse`, `Stop`,
`PermissionRequest`. The Rust config uses `serde(rename = "PermissionRequest")`
with **no alias**, in 0.142.5 and 0.146 alike, so a snake_case key is simply an
unrecognized inner key and is dropped in silence.

### The misdiagnosis worth remembering

An earlier revision of this file used snake_case keys, under a comment asserting
that snake_case was "verified against the codex 0.142 binary" and that PascalCase
was "silently ignored — the original silent-no-color bug". **That was wrong, and
it inverted the truth for weeks.** Running the actual 0.142.4 and 0.142.5
binaries shows they accept PascalCase only; no released version has ever accepted
snake_case. The likely story: hooks were not firing because of the fatal
`_comment` key (rule 1), the investigation reached for the event-key case
instead, "confirmed" it by finding snake_case strings in the binary — those are
codex's *internal canonical* names, which is also what the `[hooks.state]` trust
keys use — and changed the file to a spelling that never worked. The original
defect was untouched, and the file now had two.

The lesson is not "snake_case bad". It is that **a strings-grep is not a test**,
and that both failure modes here are invisible: nothing anywhere reports a
rejected file or a dropped key. The `/hooks` panel is the only instrument that
tells the truth, and checking it takes five seconds.

A dual-spelling file registering both cases was considered and rejected: it buys
nothing today (snake_case is dropped either way), and if snake_case were ever
added as a serde alias, having both keys would be a **fatal duplicate-field
parse error** — turning a hypothetical future compatibility win into the exact
total-silent-failure this file keeps falling into.

## Hook trust

A newly-defined hook is untrusted until reviewed: `/hooks`, then press `t`. Trust
is persisted in `$CODEX_HOME/config.toml` under `[hooks.state]`, keyed per hook by
a `trusted_hash` of its **definition** — the command and timeout, *not* the event
key spelling. (Measured: freshly trusting the corrected PascalCase file produced
`trusted_hash` values byte-identical to those recorded when the file still used
snake_case keys, and the trust keys themselves are snake_case in both cases. So
correcting the key case does **not** invalidate existing trust; changing a hook's
command does.)

`ccx` passes `--dangerously-bypass-hook-trust`, and per the codex hook-discovery
implementation a hook runs when `bypass_hook_trust || trusted` — so that flag
genuinely does execute an untrusted hook. A `/hooks` panel showing `Active = 0`
reflects *persisted* trust and does not predict what happens under the flag.
Trusting once per machine is still worth doing, because sessions started without
`ccx` get no bypass.

`$CODEX_HOME` may be **machine-local** (a host can point it at a local path, as
this one once did to keep codex's `flock()` off an NFS `$HOME`), in which case
trust, plugin enablement and the plugin cache are per-machine and a shared
`$HOME` does not cover them — `update_comm` has to run on each machine. Unset,
the home is `~/.codex`: on a shared `$HOME` all three are shared too and one
`update_comm` covers every machine.

`[features] hooks = true` was needed by an older codex; on 0.146 hooks install
without it, so its absence from a config is not a fault.

## What this does NOT fix

`ccx` launches with `--dangerously-bypass-approvals-and-sandbox`, which skips all
confirmation prompts — so a ccx-launched session never emits a
`PermissionRequest` at all and will never go red from this hook. That is correct
(such a session genuinely never blocks on permission), but it means red appears
only for plain or resumed codex sessions. Do not read its absence under `ccx` as
this wiring being broken again.

## Re-check after any codex upgrade

Both failure modes above are silent. After upgrading codex, open `/hooks` and
confirm the registered events supported by that version read `Installed = 1` and `Active = 1`. The repo's test
suite checks the file's shape, but only the running binary can tell you whether
*this* codex still accepts it.
