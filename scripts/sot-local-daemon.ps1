# sot-local-daemon.ps1 -- ensure/stop the per-user LOCAL sotd (ADR 0042 L1c,
# L2b: the pipe name is queried from the daemon itself, and every launch
# mode calls this, not just -Local).
#
# "Local is just another host": every launch ensures a per-user sotd is
# running on a fixed named pipe, so the frontend always has a local daemon
# to talk to. Idempotent: if the pipe already answers, this is a no-op.
# Detached: the daemon outlives this script, the launcher, and every
# frontend relaunch -- it is a persistent per-host daemon exactly like the
# remote one, not a per-session spawn (contrast the old GUID-pipe -Local
# path this replaces).
#
# Binary+capsule resolution: the COMPLETE DEV pair (sotd.exe AND
# sot-capsule.exe both present in <DevBinDir>) wins over the COMPLETE
# install pair (<prefix>\bin\); refuse to START only when NEITHER pair is
# complete. This MATCHES the frontend's own dev-build-first resolution in
# launch-sot.ps1, deliberately: a dev checkout's frontend and this daemon
# (and its capsule runtime) must come from the SAME origin, or a dev
# frontend ends up talking to an older installed sot-capsule.exe -- exactly
# the skew ADR 0041's "same release" rule warns about. "Complete" matters: a
# partial dev build (sotd.exe without a matching sot-capsule.exe, e.g. built
# before that binary existed) is not preferred over a complete install pair
# -- `sot-capsule.exe` MUST be a sibling of whichever sotd.exe is chosen
# (rust/backend/src/rows/spawn/detach.rs resolves it via
# `current_exe().parent()`), so a daemon started from a directory missing
# that file can create workspaces that immediately fail to spawn. Refuse to
# start rather than run degraded.
#
# One resolver (Resolve-SotdExe, below) chooses the sotd.exe for everything
# that reaches the local daemon: its start, the pipe-name query, every probe,
# and, through -Resolve, launch-sot.ps1's own query and lease. -Stop takes
# the same choice first and only then falls back to a lone sotd.exe, dev
# first: it needs a binary to query the pipe name from, and stopping never
# spawns a capsule, so a missing or moved sot-capsule.exe is irrelevant to
# it. A lone dev sotd.exe beside a complete install pair is never chosen: the
# daemon runs the install's, and a bridge from another build may not speak
# the form the probe and the lease use.
#
# Pipe naming (ADR 0042 L2b design C): resolved FIRST (the section above),
# THEN queried from the daemon itself -- `& $daemonExe session-socket-path
# local` -- which prints exactly what `rust/protocol`'s
# `session_socket::session_socket_path("local")` derives (the SAME function
# `sotd --label local` uses for its own `--socket` default), giving
# `\\.\pipe\sot-<user>-local`. This script no longer constructs that name
# itself: a hand-authored copy of a naming rule that also lives in the
# daemon is exactly the kind of two-sources-of-truth bug ADR 0042 L2b design
# A closes. Used for the probe, the spawn argv, AND the `-Stop` match, so
# all three can never diverge. `-PipeName` (tests) skips the query entirely
# -- a `-Stop`-only test doesn't need a real binary on disk to know what
# it's stopping.
#
# --project-root: the user's home (`$env:USERPROFILE`), the same convention
# the backend host uses (deploy/sotd.service, scripts/install.sh: `sotd
# --project-root $HOME --label sot`) -- a persistent daemon's default
# workspace root is the user's home, not this repo checkout.
#
# Liveness = a bounded named-pipe CONNECT probe, not a namespace listing. A
# pipe NAME persists under \\.\pipe\ while any dead client still holds a
# handle to it (and is listed even when every real instance is busy) --
# presence there is not health. Connecting (then immediately closing),
# through sotd's own bridge, which connects only to a pipe this OS account
# serves (ADR 0049, User isolation), is what proves this daemon is actually
# there to accept; the daemon treats an early close as a normal EOF
# (server/conn.rs), so this probe is harmless to a live daemon. Used for the idempotency check, the readiness wait, AND stop
# confirmation (probe fails AND the matched process is gone -- a process
# that's still exiting can leave the pipe briefly unconnectable without
# actually being gone yet).
#
# -Stop first waits (up to $DaemonLockWaitSeconds) for the daemon to finish
# its own shutdown when one is under way -- -FrontendKilled, or held.json
# says closing or cannot be read -- because a kill mid-shutdown cuts it
# short. When held.json names a deadline (a deferred close or a pending
# handover decides only then), it waits until that deadline plus the same
# bound (Get-StopWaitMs). Only a daemon still there after the wait is killed.
#
# -Stop: sotd exposes no clean-stop op, so -Stop ends it with Stop-Process
# -Force, which runs none of the daemon's own end (the Unix daemon's TERM
# handler has no Windows counterpart here). Capsule supervisors
# (sot-capsule.exe) and REPL hosts (`sotd repl-host`) are never touched by
# -Stop: they are separate processes born with CREATE_BREAKAWAY_FROM_JOB, a
# supervisor the one authority over a workspace's live state and a host the
# REPL's Julia; the next daemon re-adopts the supervisors via `--resume`
# (ADR 0042 L1a) and attaches to the hosts. Matched for -Stop by an
# pid the pipe's owner reports (Get-SotPipeOwnerPid), owned by this account --
# never a command-line or name match, which a decoy naming this pipe, or a
# daemon of another account, could satisfy (ADR 0050). A daemon whose pipe is
# gone is not found.
#
# ADR 0042 L2b consequence, not a regression covered elsewhere: because the
# pipe name is now DERIVED (queried from a resolved binary) rather than
# constructed from `$env:USERNAME` alone, `-Stop` with no `-PipeName`
# override now ALSO needs a resolvable dev-or-install pair to know what to
# stop -- previously it could compute the pipe name with no binary present
# at all. In practice this is a non-issue: a running daemon pins its own
# `sotd.exe` as a mapped image while it runs, so if the daemon is up, ITS
# binary is still resolvable at its original location.
#
# A daemon that already answers is kept only when it runs the resolved
# binary's version (`sotd same-version`; exit 3 is another): an apply renames a
# mapped sotd.exe aside, so the process goes on running the old build while
# sotd.exe on disk is the new one. A daemon of another version is ended by
# this script's own -Stop (wait, kill, confirm down) and then started anew.
#
# Spawn hygiene: every start redirects stdout/stderr to files of its own,
# <prefix>\logs\sotd-local.{stdout,stderr}.<yyyyMMdd-HHmmss-fff>Z-<pid>.log
# (UTC start time to the millisecond, then this launcher's pid), so among
# stamped names the newest by name is the current one, across DST. A start
# never truncates, renames or deletes a file another process still holds:
# the previous daemon may still be writing its shutdown lines while this one
# starts. Before each spawn, each stream walks its files oldest first -- the
# old rotation's *.rotating.<pid>.tmp leftovers, then the old fixed names
# (sotd-local.{stdout,stderr}.log.1, then .log), then stamped names -- and
# deletes while it has $LogKeep or more files (the spawn's own log is the last of them)
# or its unprotected total exceeds $LogCapBytes. Protected, never deleted and outside both bounds: the
# newest log (the previous daemon's last words; never a leftover), and any
# file another process holds. A delete is an exclusive DeleteOnClose open, so
# a file with any other handle open, even one that allows delete sharing,
# fails the open and is skipped with one log line naming the real error.
# Known limit: one protected file can exceed the cap. The daemon writes its
# log to stdout only when stdout is not a regular file, so each start's stdout
# file stays empty and its stderr file holds only the daemon's stderr; its own log is <state>\state\sotd.log (rust/backend/src/
# main.rs::open_private_log_file, via paths::state_dir()), which it rolls. If
# the spawned process exits before the pipe comes up, that's logged with its
# exit code and the wait stops early rather than spinning out the full
# bound (unless the pipe answers: a spawn that exits counts as up iff it
# does). A spawn is never killed: when a previous daemon is still shutting
# down, the new one waits on the daemon lock and its own 150 s bound ends it,
# so killing it here would only cut a successor off. The ensure waits up to
# $LaunchWaitSeconds for the pipe and, if it never answers, leaves the
# process running and exits 1.
#
# Standalone + parameterized (mirrors scripts/sot-apply.ps1's own -Prefix
# test-override convention) so this is independently testable without the
# rest of launch-sot.ps1/shutdown-sot.ps1 -- see
# scripts/tests/test-local-daemon.ps1. Called from EVERY launch-sot.ps1
# mode now (ADR 0042 L2b design D; -Local ensures + errors hard on failure,
# the default mode ensures + fails open) and shutdown-sot.ps1 (last, after
# the FE and tunnel are down, -Stop).
#
# ASCII ONLY in string literals (see the same note in launch-sot.ps1): this
# file has no BOM, so Windows PowerShell 5.1 decodes it as cp1252 and a
# non-ASCII byte inside a string literal can mojibake into a phantom quote
# and fail the whole parse.
#
# Exit codes: 0 = the daemon is confirmed answering on the pipe (already was,
# or was just started) -- or, for -Stop, confirmed stopped/was not running.
# 1 = not ready (no complete binary pair to resolve or query, it did not
# come up, or it did not go down within the bound) -- callers treat this as
# their own error path (launch-sot.ps1's -Local shows its existing "not
# found" dialog class; the default mode logs and continues; shutdown-sot.ps1
# logs a WARNING).

[CmdletBinding()]
param(
    [switch]$Stop,
    # Print the sotd.exe a start runs (Resolve-SotdExe, below) and exit: 0 with its path, 1 with nothing when no
    # complete pair exists. Starts, stops, probes and logs nothing. launch-sot.ps1 runs its pipe-name query and its
    # lease's bridge with this binary, so both are always the daemon's own.
    [switch]$Resolve,
    # Install prefix override (tests). Default: %LOCALAPPDATA%\sot, matching
    # sot-apply.ps1's own default and the install layout (ADR 0030 Sec 4).
    [string]$Prefix,
    # Dev checkout's binary dir override (tests; production callers pass the
    # real one they already computed). Default: <repo>\rust\target\release.
    [string]$DevBinDir,
    # --project-root override (tests). Default: $env:USERPROFILE.
    [string]$ProjectRoot,
    # Named-pipe basename override (tests, so a test run never collides with
    # a real per-user daemon, and so a -Stop-only test needs no real binary
    # on disk). Default: queried from the resolved sotd.exe (see header).
    [string]$PipeName,
    # Set by shutdown-sot.ps1 when it just ended the frontend: the daemon is
    # then ending this computer's sessions by itself, and -Stop waits for it.
    [switch]$FrontendKilled,
    # The ensure's replace passes the pids it named before it asked the daemon: -Stop then ends only those, so a launch
    # never ends the successor another launch just started. Empty: every daemon on the pipe.
    [int[]]$OnlyPids
)

# Bounds the launcher and the daemon agree on (rust/protocol/src/ops/lease.rs;
# scripts/tests/installer-state.sh checks both values against it).
$LaunchWaitSeconds = 160        # = ops/lease.rs LAUNCH_WAIT
$DaemonLockWaitSeconds = 150    # = DAEMON_LOCK_WAIT

# Daemon stdout/stderr log bounds, per stream (see "Spawn hygiene" above).
$LogKeep = 5                    # a start leaves at most this many files per stream, its own included (for a keep of 2 or more: the newest closed log is never pruned)
$LogCapBytes = 16MB             # unprotected files go, oldest first, down to this total

$ErrorActionPreference = 'Continue'

if (-not $Prefix) { $Prefix = Join-Path $env:LOCALAPPDATA 'sot' }
if (-not $DevBinDir) {
    $repo = Resolve-Path -Path (Join-Path $PSScriptRoot '..')
    $DevBinDir = Join-Path $repo 'rust\target\release'
}
if (-not $ProjectRoot) { $ProjectRoot = $env:USERPROFILE }

# Start-SotBridge, the one way a launch script starts the bridge (sot-lease.ps1 defines functions only).
. (Join-Path $PSScriptRoot 'sot-lease.ps1')

function Write-LocalDaemonLog {
    param([string]$Message)
    Write-Host "sot-local-daemon: $Message"
    try {
        $logDir = Join-Path $Prefix 'logs'
        New-Item -ItemType Directory -Force -Path $logDir | Out-Null
        "$(Get-Date -Format o)  pid=$PID  $Message" |
            Out-File -FilePath (Join-Path $logDir 'sotd-local.log') -Append -Encoding utf8
    } catch { }
}

# Prune one stream's logs before a spawn (see "Spawn hygiene" in the header).
function Remove-OldDaemonLogs {
    param([string]$Dir, [string]$Stream)
    $all = @(Get-ChildItem -LiteralPath $Dir -File -ErrorAction SilentlyContinue)
    # Oldest first, ordered by kind and not by name: the fixed names sort
    # after every stamp.
    $files = @($all | Where-Object { $_.Name -match "^sotd-local\.$Stream\.log\.rotating\.\d+\.tmp$" } | Sort-Object Name)
    $logs = @()
    foreach ($n in @("sotd-local.$Stream.log.1", "sotd-local.$Stream.log")) {
        $logs += @($all | Where-Object { $_.Name -eq $n })
    }
    $logs += @($all | Where-Object { $_.Name -match "^sotd-local\.$Stream\.\d{8}-\d{6}-\d{3}Z-\d+\.log$" } | Sort-Object Name)
    $files += $logs
    $newest = ''
    if ($logs.Count -gt 0) { $newest = $logs[$logs.Count - 1].FullName }
    $count = $files.Count
    $total = [int64]0
    foreach ($f in $files) { if ($f.FullName -ne $newest) { $total += $f.Length } }
    foreach ($f in $files) {
        if (($count -lt $LogKeep) -and ($total -le $LogCapBytes)) { break }
        if ($f.FullName -eq $newest) { break }
        try {
            $s = [System.IO.FileStream]::new($f.FullName, [System.IO.FileMode]::Open, [System.IO.FileAccess]::ReadWrite,
                [System.IO.FileShare]::None, 4096, [System.IO.FileOptions]::DeleteOnClose)
            $s.Dispose()
        } catch {
            Write-LocalDaemonLog ("kept log {0}: {1}" -f $f.FullName, ($_.Exception.Message -replace '\s*[\r\n]+\s*', ' '))
        }
        # Deleted or held, the file leaves both bounds.
        $count--
        $total -= $f.Length
    }
}

# Bounded connect probe -- see the header for why this replaces a namespace listing. sotd's own bridge makes the
# connection (`stdio-bridge --endpoint`, started by Start-SotBridge, so its input carries no byte this script did not
# write): it opens the pipe at identification level and connects only to a pipe this OS account serves, so a pipe
# another account holds under this name is never this daemon. Its input is closed at once, so a live daemon sees one
# harmless connect-then-EOF. No runnable sotd.exe: not open.
function Test-SotPipeOpen {
    param([string]$Name)
    if (-not $daemonExe -or -not (Test-Path -LiteralPath $daemonExe -PathType Leaf)) { return $false }
    try {
        $p = Start-SotBridge $daemonExe ('\\.\pipe\' + $Name)
        $p.StandardInput.Close()
        if (-not $p.WaitForExit(5000)) { try { $p.Kill() } catch { }; return $false }
        return ($p.ExitCode -eq 0)
    } catch {
        return $false
    }
}

function Test-CompletePair {
    param([string]$Dir)
    (Test-Path (Join-Path $Dir 'sotd.exe')) -and (Test-Path (Join-Path $Dir 'sot-capsule.exe'))
}

# ---- resolve the binary FIRST: the one resolver (see the header) ----------
# The complete dev pair, else the complete install pair. Only -Stop then takes
# a lone sotd.exe, dev first: the daemon it stops is presumably already
# running, with whatever sotd.exe it started from still resolvable at that
# same location (a running process pins its own binary as a mapped image), and
# requiring a sibling sot-capsule.exe would refuse to stop a daemon whose
# capsule binary was since removed or moved, for no safety benefit.
function Resolve-SotdExe {
    param([string]$DevBinDir, [string]$InstallBinDir, [switch]$Stop)
    foreach ($dir in @($DevBinDir, $InstallBinDir)) {
        if (Test-CompletePair $dir) { return (Join-Path $dir 'sotd.exe') }
    }
    if ($Stop) {
        foreach ($dir in @($DevBinDir, $InstallBinDir)) {
            $exe = Join-Path $dir 'sotd.exe'
            if (Test-Path $exe) { return $exe }
        }
    }
    return $null
}

$installBinDir = Join-Path $Prefix 'bin'
$daemonExe = Resolve-SotdExe -DevBinDir $DevBinDir -InstallBinDir $installBinDir -Stop:$Stop
if ($Resolve) {
    if ($daemonExe) { Write-Output $daemonExe; exit 0 }
    exit 1
}

# ---- pipe path: queried from the daemon, not constructed here (design C) ---
# $queriedRaw tracks whether a query was actually attempted and what it
# came back with, verbatim -- so the refusal below can tell "no binary to
# ask" apart from "asked a resolved sotd.exe, got something that is not a
# \\.\pipe\ path" (a STALE pre-0.6 sotd.exe, which predates the Windows
# branch in session_socket_path -- ADR 0042 L1c/L2b -- and so answers with
# a Unix-shaped socket path instead, or nothing at all). A field report hit
# exactly this: a COMPLETE but WEEKS-STALE dev pair took the absent-pair
# branch below, blaming absence when the pair was merely stale.
$queriedRaw = $null
# $queryFailed distinguishes "the process never ran at all" (unexecutable
# placeholder, ACL denial, wrong format -- CreateProcess itself failed) from
# "it ran and printed something that is not a pipe path" (a real pre-0.6
# sotd.exe, which has no Windows branch in session_socket_path yet). Both
# used to collapse into the same empty $queriedRaw; $LASTEXITCODE cannot
# tell them apart either -- it is unset/stale when the process never
# started -- so the catch below sets its own flag instead.
$queryFailed = $false
$queryError = $null
if ($PipeName) {
    $PipePath = '\\.\pipe\' + $PipeName
} elseif ($daemonExe) {
    # try/catch + 2>$null: a stale or unexecutable sotd.exe must yield an
    # EMPTY answer (the diagnostic branch below), not a NativeCommandFailed
    # record -- under a caller whose ErrorActionPreference is Stop (the test
    # harness, any strict launcher) that record is terminating on 5.1 and
    # kills the caller instead of reaching the message.
    try {
        $queried = (& $daemonExe session-socket-path local 2>$null | Select-Object -First 1)
    } catch {
        $queried = $null
        $queryFailed = $true
        $queryError = $_.Exception.Message
    }
    $queriedRaw = if ($queried) { $queried.ToString().Trim() } else { '' }
    $PipePath = if ($queriedRaw) { $queriedRaw } else { $null }
    if ($PipePath -and $PipePath.StartsWith('\\.\pipe\')) {
        $PipeName = $PipePath.Substring(9)
    } else {
        $PipePath = $null
    }
} else {
    $PipePath = $null
}

if (-not $PipePath -or -not $PipeName) {
    if ($queryFailed) {
        # $daemonExe resolved but could not even be LAUNCHED -- distinct
        # from both "no pair found" and the stale-pipe branch below: the
        # file is present but cannot answer the query at all (not a valid
        # Win32 application, an ACL denial, etc.).
        Write-LocalDaemonLog "REFUSED: could not execute $daemonExe ($queryError)"
    } elseif ($null -ne $queriedRaw) {
        # $daemonExe resolved and RAN, but not with a \\.\pipe\ path --
        # distinct from "no pair found" below, and the message the field
        # report needed: the pair is PRESENT, just too old to derive a
        # Windows pipe name.
        Write-LocalDaemonLog "REFUSED: $daemonExe session-socket-path local returned '$queriedRaw' (not a \\.\pipe\ path) - stale sotd.exe (pre-0.6, no Windows pipe derivation) - rebuild the pair"
    } elseif ($Stop) {
        Write-LocalDaemonLog "REFUSED: no sotd.exe found to derive the pipe name (checked dev $DevBinDir and install $installBinDir)"
    } else {
        Write-LocalDaemonLog "REFUSED: no complete sotd.exe+sot-capsule.exe pair found to derive the pipe name (checked dev $DevBinDir and install $installBinDir)"
    }
    exit 1
}

# Whether $Proc (a Win32_Process) belongs to the account $Sid names (ADR 0049, User isolation): another account's
# sotd.exe is never this daemon, to stop or to wait for. An owner that cannot be read is not this account's.
function Test-SotOwnProcess($Proc, [string]$Sid) {
    try { return ((Invoke-CimMethod -InputObject $Proc -MethodName GetOwnerSid -ErrorAction Stop).Sid -eq $Sid) } catch { return $false }
}

# The pid of the process serving pipe $Name, as the operating system reports it for a connection (GetNamedPipeServerProcessId,
# the call the daemon's own peer check makes), or 0 when nothing answers. The connection is at identification level and
# closes at once, the same harmless connect-then-EOF as the probe. No command line or process name is read (ADR 0050).
function Get-SotPipeOwnerPid([string]$Name) {
    if (-not ('SotPipeOwner' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Security.Principal;

public static class SotPipeOwner
{
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool GetNamedPipeServerProcessId(IntPtr pipe, out uint pid);

    public static uint Of(string name, int timeoutMs)
    {
        try
        {
            using (NamedPipeClientStream c = new NamedPipeClientStream(".", name, PipeDirection.InOut, PipeOptions.None, TokenImpersonationLevel.Identification))
            {
                c.Connect(timeoutMs);
                uint pid;
                if (!GetNamedPipeServerProcessId(c.SafePipeHandle.DangerousGetHandle(), out pid)) { return 0; }
                return pid;
            }
        }
        catch (Exception) { return 0; }
    }
}
'@
    }
    return [int][SotPipeOwner]::Of($Name, 500)
}

# This account's daemon: the process serving $PipeName, when this account owns it. Selected by the pipe's owner, never by
# a command line or a name, so a decoy that names this pipe, or a daemon on another pipe, is never returned.
# What a replace of the daemon on pipe $Pipe ends, in words, from `$Exe update repls`: the REPLs whose hosts do not
# outlive it by label and the Pluto server's notebooks, or that its REPLs may restart when the daemon cannot say.
function Get-SotReplaceCost([string]$Exe, [string]$Pipe) {
    $global:LASTEXITCODE = 1
    $lines = @(& $Exe update repls --endpoint "pipe:$Pipe" 2>$null)
    if ($LASTEXITCODE -ne 0 -and $LASTEXITCODE -ne 3) { return 'its rows keep running; their REPLs may restart' }
    $labels = @($lines | Where-Object { "$_".StartsWith('repl ') } | ForEach-Object { "$_".Substring(5) })
    $cost = if ($labels.Count -gt 0) { "its rows keep running; these REPLs restart: $($labels -join ', ')" } else { 'its rows and their REPLs keep running' }
    if (@($lines | Where-Object { "$_" -ceq 'pluto server' }).Count -gt 0) { $cost += '; the Pluto server and its notebooks end' }
    return $cost
}

function Get-LocalDaemonProcess {
    $ownerPid = Get-SotPipeOwnerPid $PipeName
    if ($ownerPid -le 0) { return }
    $sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    Get-CimInstance Win32_Process -Filter "ProcessId = $ownerPid" |
        Where-Object { Test-SotOwnProcess $_ $sid }
}

# How long -Stop waits for the daemon's own shutdown, in ms, from held.json:
# $State is 'missing', 'unreadable' or 'read', $Text the text read, $NowMs
# wall-clock unix ms. Any deadline (hold_until_ms, handover_until_ms, both
# unix ms) waits until it plus DAEMON_LOCK_WAIT; closing, or a record that
# exists but cannot be read or parsed, waits DAEMON_LOCK_WAIT; else 0.
function Get-StopWaitMs([string]$State, [string]$Text, [int64]$NowMs) {
    $boundMs = [int64]$DaemonLockWaitSeconds * 1000
    if ($State -eq 'missing') { return [int64]0 }
    if ($State -ne 'read') { return $boundMs }
    $held = $null
    try { $held = $Text | ConvertFrom-Json -ErrorAction Stop } catch { return $boundMs }
    if ($null -eq $held) { return $boundMs }
    $deadline = $null
    foreach ($name in @('hold_until_ms', 'handover_until_ms')) {
        $v = $held.$name
        if (($null -ne $v) -and (($null -eq $deadline) -or ([int64]$v -gt $deadline))) { $deadline = [int64]$v }
    }
    if ($null -ne $deadline) { return [math]::Max($deadline - $NowMs, [int64]0) + $boundMs }
    if ($held.closing -eq $true) { return $boundMs }
    return [int64]0
}

function Get-StopTargets {
    Get-LocalDaemonProcess | Where-Object { (-not $OnlyPids) -or ($OnlyPids -contains $_.ProcessId) }
}

if ($Stop) {
    $procs = @(Get-StopTargets)
    if ($procs.Count -eq 0) {
        Write-LocalDaemonLog "stop: not running (no sotd.exe with pipe $PipeName)"
        exit 0
    }
    # Is a shutdown under way? held.json lives in the state root the daemon
    # derives (state_dir.rs): LOCALAPPDATA, else USERPROFILE\AppData\Local, plus \sot.
    $stateBase = $env:LOCALAPPDATA
    if (-not $stateBase) { $stateBase = Join-Path $env:USERPROFILE 'AppData\Local' }
    $heldPath = Join-Path (Join-Path $stateBase 'sot') 'held.json'
    $heldState = 'missing'
    $heldText = ''
    if (Test-Path -LiteralPath $heldPath) {
        try {
            $heldText = Get-Content -Raw -LiteralPath $heldPath -ErrorAction Stop
            $heldState = 'read'
        } catch { $heldState = 'unreadable' }
    }
    $waitMs = Get-StopWaitMs $heldState $heldText ([DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds())
    if ($FrontendKilled) { $waitMs = [math]::Max($waitMs, [int64]$DaemonLockWaitSeconds * 1000) }
    if ($waitMs -gt 0) {
        Write-LocalDaemonLog "stop: waiting up to $([math]::Ceiling($waitMs / 1000))s for the daemon to finish its own shutdown (frontendKilled=$([bool]$FrontendKilled) held=$heldState)"
        $waitSw = [System.Diagnostics.Stopwatch]::StartNew()
        while (@(Get-StopTargets).Count -gt 0 -and $waitSw.Elapsed.TotalMilliseconds -lt $waitMs) {
            Start-Sleep -Milliseconds 500
        }
        $procs = @(Get-StopTargets)
        if ($procs.Count -eq 0) {
            Write-LocalDaemonLog "stop: the daemon exited by itself"
            exit 0
        }
    }
    foreach ($p in $procs) {
        Write-LocalDaemonLog "stop: killing pid=$($p.ProcessId)"
        Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue
    }
    # Bounded confirmation the pipe actually went away AND the process is
    # actually gone -- never an unbounded wait; a stubborn process just gets
    # reported, not retried forever.
    $down = $false
    for ($i = 0; $i -lt 8; $i++) {
        Start-Sleep -Milliseconds 250
        if (((@(Get-StopTargets)).Count -eq 0) -and (($OnlyPids) -or (-not (Test-SotPipeOpen $PipeName)))) {
            $down = $true
            break
        }
    }
    if ($down) {
        Write-LocalDaemonLog "stop: confirmed down (pipe unreachable, process gone)"
        exit 0
    } else {
        Write-LocalDaemonLog "stop: still not confirmed down after 2s - may still be tearing down"
        exit 1
    }
}

# ---- ensure-started (default mode) ------------------------------------------

if (Test-SotPipeOpen $PipeName) {
    # The pipe answering says only that some daemon is there. One an update left running on the old binary (an apply
    # renames a mapped sotd.exe aside and installs the new one beside it) is replaced, the way -Stop ends a daemon:
    # `sotd same-version` exits 3 and prints its version when the daemon runs another than $daemonExe (4 when a window holds a lease: kept, with a notice), and any other
    # exit (a sotd.exe that predates the command, a daemon that does not say) keeps it.
    # The daemon is named before it is asked, so the replace ends that one and never a successor another launch started.
    $askedPids = @(Get-LocalDaemonProcess | ForEach-Object { [int]$_.ProcessId })
    $theirs = @(& $daemonExe same-version --endpoint "pipe:$PipePath" 2>$null)
    if ($LASTEXITCODE -eq 4) {
        # Another version, and a window holds a lease (the daemon's own record): the launch keeps it and says so.
        Write-LocalDaemonLog "the daemon on $PipePath runs $($theirs -join ' '), another version than $daemonExe, and a window holds it - keeping it"
        Write-LocalDaemonLog "NOTICE: daemon out of date, restart when ready"
        exit 0
    }
    if ($LASTEXITCODE -ne 3) {
        Write-LocalDaemonLog "already running on $PipePath"
        exit 0
    }
    if ($askedPids.Count -eq 0) {
        Write-LocalDaemonLog "could not find the daemon process on $PipePath to end it (it runs $($theirs -join ' ')) - keeping it"
        exit 0
    }
    $cost = Get-SotReplaceCost $daemonExe $PipePath
    Write-LocalDaemonLog "the daemon on $PipePath runs $($theirs -join ' '), another version than $daemonExe - replacing it ($cost)"
    & $PSCommandPath -Stop -Prefix $Prefix -DevBinDir $DevBinDir -PipeName $PipeName -OnlyPids $askedPids
    if ($LASTEXITCODE -ne 0) {
        Write-LocalDaemonLog "REFUSED: the daemon of another version on $PipePath did not stop"
        exit 1
    }
    Write-LocalDaemonLog "NOTICE: the local daemon ran $($theirs -join ' ') and was replaced; $cost"
    if (Test-SotPipeOpen $PipeName) {
        Write-LocalDaemonLog "a successor already answers on $PipePath"
        exit 0
    }
}

if (-not $daemonExe) {
    Write-LocalDaemonLog "REFUSED: no complete sotd.exe+sot-capsule.exe pair found (checked dev $DevBinDir and install $installBinDir)"
    exit 1
}

$logDir = Join-Path $Prefix 'logs'
New-Item -ItemType Directory -Force -Path $logDir | Out-Null
foreach ($stream in @('stdout', 'stderr')) { Remove-OldDaemonLogs -Dir $logDir -Stream $stream }
$logStamp = '{0}Z-{1}' -f [DateTime]::UtcNow.ToString('yyyyMMdd-HHmmss-fff'), $PID
$daemonStdout = Join-Path $logDir "sotd-local.stdout.$logStamp.log"
$daemonStderr = Join-Path $logDir "sotd-local.stderr.$logStamp.log"

# The daemon's own log of record, asked of the daemon (it owns the path); a stale binary yields a plain description.
function Get-DaemonLogPath {
    try { $q = (& $daemonExe log-path 2>$null | Select-Object -First 1) } catch { $q = $null }
    if ($q) { return $q.ToString().Trim() }
    return 'sotd.log in its state folder'
}

# Single pre-quoted argument STRING, not an array: PowerShell 5.1's
# Start-Process joins an -ArgumentList array with spaces and drops the
# quotes it would otherwise add around an element containing a space, so a
# project root or pipe path with a space silently splits into stray argv.
# A single string is passed through to CreateProcess's command line as-is,
# quotes intact.
# --adopt-legacy-registry: only THE canonical per-user daemon (this script)
# may run the one-time legacy-registry adoption (rows/store/mod.rs); a
# scratch/test daemon must never pass this (field defect).
$daemonArgLine = '--socket "{0}" --project-root "{1}" --label local --adopt-legacy-registry' -f $PipePath, $ProjectRoot
Write-LocalDaemonLog "starting: $daemonExe $daemonArgLine"
try {
    $proc = Start-Process -FilePath $daemonExe -ArgumentList $daemonArgLine `
        -RedirectStandardOutput $daemonStdout -RedirectStandardError $daemonStderr `
        -WindowStyle Hidden -PassThru
} catch {
    Write-LocalDaemonLog "REFUSED: failed to start $daemonExe - $($_.Exception.Message)"
    exit 1
}
Write-LocalDaemonLog "spawned pid=$($proc.Id), stderr in $daemonStderr (its log lines are in $(Get-DaemonLogPath))"

# Wait for the pipe to come up, up to $LaunchWaitSeconds: a previous daemon
# may still be shutting down, and the one just spawned waits on the daemon
# lock behind it. Stops early once the pipe answers, or when the process
# exited without the pipe answering. A spawn is never killed here.
$up = $false
$waitSw = [System.Diagnostics.Stopwatch]::StartNew()
$loggedWait = $false
while ($waitSw.Elapsed.TotalSeconds -lt $LaunchWaitSeconds) {
    Start-Sleep -Milliseconds 250
    if (Test-SotPipeOpen $PipeName) { $up = $true; break }
    $proc.Refresh()
    if ($proc.HasExited) {
        if (Test-SotPipeOpen $PipeName) { $up = $true; break }
        Write-LocalDaemonLog "REFUSED: $daemonExe exited during startup (code=$($proc.ExitCode))"
        exit 1
    }
    if (-not $loggedWait -and $waitSw.Elapsed.TotalSeconds -ge 3) {
        Write-LocalDaemonLog "waiting for the backend (a previous one may still be shutting down)"
        $loggedWait = $true
    }
}
if ($up) {
    Write-LocalDaemonLog "pipe=$PipePath"
    exit 0
} else {
    Write-LocalDaemonLog "did not come up on $PipePath within ${LaunchWaitSeconds}s - leaving pid=$($proc.Id) running; its log lines are in $(Get-DaemonLogPath)"
    exit 1
}
