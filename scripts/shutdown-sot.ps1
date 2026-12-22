# shutdown-sot.ps1 - deterministic local Ship of Tools teardown.
#
# Ordering is load-bearing (confirmed against the daemon code):
#
#   1. Kill the SUPERVISOR first        - so it can't respawn the FE or race us
#      (launch-sot.ps1)                   by tearing a tunnel on FE exit.
#   2. Kill the FRONTEND (sot.exe)      - a Stop-Process on a LIVE FE makes the
#                                          OS send FIN over every STILL-OPEN
#                                          tunnel; each remote daemon reads
#                                          EOF and drops the client
#                                          (connections=N-1) immediately.
#   3. WAIT ~2s                         - let that FIN propagate + every
#                                          daemon deregister BEFORE the
#                                          tunnels die.
#   4. Kill every TUNNEL (ssh -L :port) - only now, one per configured remote
#                                          (ADR 0042 L2b design E). If a
#                                          tunnel dies before its FIN lands,
#                                          that client is stranded as a
#                                          GHOST until the ADR-0027 keepalive
#                                          reaper fires (~50s). That ghost is
#                                          the bug of the FE not detaching on close.
#   5. Wait for the LOCAL sotd (ADR     - LAST, only after the FE (its only
#      0042 L1c) via                      possible local client) is already
#      sot-local-daemon.ps1 -Stop         gone. This script holds a lease
#                                          and explicitly sends Close, so the daemon
#                                          ends every local session and
#                                          exits by itself; -Stop waits up
#                                          to 150 s for that and kills it
#                                          only after. Delegated to that
#                                          script so the pipe-owner lookup
#                                          (never a command-line match) has
#                                          one home, shared
#                                          with launch-sot.ps1's start path.
#
# The remote `sotd` is LEFT RUNNING on purpose (persistent-backend model, ADR
# 0010/0013): workspaces, tmux sessions, kernel + REPL survive an FE detach so
# a returning window finds them still running. This tears down only the LOCAL frontend + its
# transport - and, per step 5, the LOCAL sotd - never remote state.
#
# The LOCAL sotd's own capsule WORKSPACES end with it: when the frontend's
# lease ends and this script sends Close, the daemon ends every local session and exits, and step 5 waits
# for that (up to 150 s) before forcing anything. The remote sotd and its
# sessions are untouched, as before.
#
# SCOPE: this kills EVERY local sot.exe and every launch-{sot,devenv}.ps1
# supervisor on this machine - the right scope for "shut down everything here."
# If you ever run two FEs to different hosts from one box, this stops both.
#
# This script kills the FE that hosts the calling `claude` session, so it must
# be launched DETACHED (Start-Process) and its result read from the log
# afterward - the /sot-fe-shutdown skill does exactly that. Standalone use:
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\shutdown-sot.ps1

[CmdletBinding()]
param(
    # Codex follow-up, item 8: resolved the SAME way launch-sot.ps1 resolves
    # $tcpPort -- $env:SOT_TCP_PORT first, else 18743 -- so an env-overridden
    # default-host tunnel is still matched and killed here without having to
    # pass -TcpPort explicitly every time. An explicit -TcpPort still wins
    # over both (this is only the PARAMETER's default value).
    [int]$TcpPort = $(if ($env:SOT_TCP_PORT) { [int]$env:SOT_TCP_PORT } else { 18743 }),
    [string]$SshAlias = $(if ($env:SOT_HOST) { $env:SOT_HOST } else { $null }), # host whose sotd we verify the detach against
    [switch]$SkipDaemonVerify   # skip the journal round-trip (offline / faster)
)

if (-not $SshAlias -and -not $SkipDaemonVerify) {
    Write-Host "no backend host configured (set SOT_HOST or pass -SshAlias) - skipping daemon-detach verification"
    $SkipDaemonVerify = $true
}

$ErrorActionPreference = 'Continue'
$log = Join-Path $env:LOCALAPPDATA 'sot\logs\shutdown.log'
New-Item -ItemType Directory -Force -Path (Split-Path $log) | Out-Null
function W([string]$m) { "$(Get-Date -Format o)  $m" | Tee-Object -FilePath $log -Append | Out-Host }

# Match helpers. The supervisor is the pid launcher.pid records (Get-Sup). The
# tunnel match covers BOTH sot tunnel shapes - NOT unrelated ssh sessions:
#   control: "-L <port>:127.0.0.1:<port>" (TCP mode) OR
#            "-L <port>:/run/.../sot.sock" (socket-only mode) - both start
#            "-L <port>:", so match that prefix. The old TCP-shape-only regex
#            never matched socket-mode tunnels: Get-Tun came back empty, nothing
#            was killed, and the post-check printed a FALSE "tunnel=0 / CLEAN"
#            (observed 2026-07-14: a control tunnel survived two "clean"
#            shutdowns and reached age 4 days, silently owning port 18743 so
#            every later launch went aux-only and stacks accreted).
#   aux-only: spawned when the control port was already open; carries the
#            browser forwards and always includes pluto "-L 1234:127.0.0.1:1234"
#            - anchor on that. These are sot-owned and must die with the FE.
#
# ADR 0042 L2b design E: launch-sot.ps1 opens one tunnel per dialable host
# `sotd topology plan` names, not just $TcpPort's -- this script has to
# know every port it might need to kill a tunnel on, or a remote's tunnel
# outlives every "clean" shutdown exactly the way the 2026-07-14 incident
# above describes. Get-SotTopologyPlan (shared with launch-sot.ps1, lane D)
# supplies that list; $TcpPort (env/-TcpPort override) is ALWAYS included
# even with no plan at all (no sotd binary yet), matching the pre-L2b
# single-tunnel contract.
. (Join-Path $PSScriptRoot 'sot-hosts.ps1')
# Start-SotRedirected and Stop-SotTree, which Invoke-SotWithin's remote reads run through (functions only).
. (Join-Path $PSScriptRoot 'sot-lease.ps1')
# The host becomes an argument of ssh, which reads one that begins with `-` as an option.
if (-not $SkipDaemonVerify -and -not (Test-SotPlainHostName $SshAlias)) {
    Write-Host "'$SshAlias' is not a plain host name ([a-z0-9][a-z0-9._-]*) - skipping daemon-detach verification"
    $SkipDaemonVerify = $true
}
$repo = Resolve-Path -Path (Join-Path $PSScriptRoot '..')
$sotdForPlan = $null
foreach ($cand in @((Join-Path $repo 'rust\target\release\sotd.exe'), (Join-Path $env:LOCALAPPDATA 'sot\bin\sotd.exe'))) {
    if (Test-Path -LiteralPath $cand) { $sotdForPlan = $cand; break }
}
$plan = Get-SotTopologyPlan -SotdPath $sotdForPlan
$tunnelPorts = @($TcpPort) + (
    $plan.Tunnels | Where-Object { $_.Port } | ForEach-Object { $_.Port }
) | Sort-Object -Unique
$portAlt = ($tunnelPorts | ForEach-Object { "-L ${_}:" }) -join '|'

$tunRe = "$portAlt|-L 1234:127\.0\.0\.1:1234"

# SCOPE EVERY MATCH TO THIS INSTALL. A shared instrument box runs one sot per
# OS user, each from its own profile, and these matchers claimed the machine:
# `Get-FE` took every `sot.exe` regardless of owner. Run from an elevated
# session it had the authority to act on them, so a teardown here ended
# another user's session too (observed 2026-09-24 on a two-user box: the log
# read `kill FE pid=...` twice and only one was ours).
#
# Path is a STRONGER test than owner for our own binaries: it also ignores a
# second install under the SAME account. `ssh.exe` is a system binary, so
# tunnels fall back to the owner, and a tunnel we cannot attribute is LEFT
# ALONE and logged -- an orphan tunnel is recoverable and visible (this
# script's own header records one reaching four days), whereas killing a
# stranger's is neither.
$ourPrefixes = @((Join-Path $env:LOCALAPPDATA 'sot\'), (Join-Path $repo 'rust\target\release\'))
function Test-OurPath([string]$path) {
    if (-not $path) { return $false }
    foreach ($pre in $ourPrefixes) {
        if ($path.StartsWith($pre, [System.StringComparison]::OrdinalIgnoreCase)) { return $true }
    }
    return $false
}
function Test-OurOwner($proc) {
    try { return ((Invoke-CimMethod -InputObject $proc -MethodName GetOwner).User -eq $env:USERNAME) }
    catch { W ("skip: cannot attribute pid=" + $proc.ProcessId + " (" + $proc.Name + ") -- leaving it alone"); return $false }
}
# The supervisor is the pid launch-sot.ps1 recorded in this account's launcher.pid (ADR 0050), still a launch-sot.ps1
# (a recycled pid is left alone); no command line selects it.
function Get-Sup {
    $pidv = 0
    try { $pidv = [int](Get-Content -LiteralPath (Join-Path $env:LOCALAPPDATA 'sot\logs\launcher.pid') -ErrorAction Stop | Select-Object -First 1) } catch { return }
    if ($pidv -le 0 -or $pidv -eq $PID) { return }
    Get-CimInstance Win32_Process -Filter "ProcessId = $pidv" -ErrorAction SilentlyContinue |
        Where-Object { $_.CommandLine -like '*launch-sot.ps1*' }
}
function Get-FE   { Get-CimInstance Win32_Process -Filter "Name='sot.exe'" | Where-Object { Test-OurPath $_.ExecutablePath } }
function Get-Tun  { Get-CimInstance Win32_Process -Filter "Name='ssh.exe'" | Where-Object { $_.CommandLine -match $tunRe -and (Test-OurOwner $_) } }
# The daemon's last 'frontend disconnected' line in its last $Lines journal lines, read over ssh under a bound on the
# whole call (the tree's SSH_OPTS, the command on stdin to `bash -s`). An empty string is "no such line"; a call that
# outlasts $Seconds throws the helper's words, which each caller's catch logs as a skipped check.
function Get-DaemonDisconnect([string]$Alias, [int]$Lines, [int]$Seconds = 30) {
    $cmd = "journalctl --user -u sotd.service --no-pager -n $Lines | grep -E 'frontend disconnected' | tail -1`n"
    $r = Invoke-SotWithin $Seconds 'ssh' ($SotSshOpts + @($Alias, 'bash', '-s')) $cmd
    if ($r.Code -eq 124) { throw $r.Output }
    return $r.Stdout.Trim()
}

W "=== shutdown-sot start (ports=$($tunnelPorts -join ','), host=$SshAlias) ==="
# Hold the local daemon through teardown, then explicitly Close as its last holder: a lease that ends with no intent
# is a handover. An unanswered request stays open with Close queued behind it; the stop helper below waits for the
# daemon's exit instead of the lease reply. A lease that cannot be held (no local sotd, no daemon running) never
# stops the teardown: a live daemon then ends its sessions when its handover bound passes, inside -Stop's wait.
$LeaseReplyWaitMs = 5000
$HandoverBoundSeconds = 60
if ($null -eq $global:SotLeases) { $global:SotLeases = @() }
if ($null -eq $global:SotLeasesUnanswered) { $global:SotLeasesUnanswered = @() }
function Write-SupLog { param([string]$Message) W $Message }
$pipeQuery = if ($sotdForPlan) { Invoke-SotWithin 5 $sotdForPlan @('session-socket-path', 'local') } else { $null }
if (-not $pipeQuery -or $pipeQuery.Code -ne 0 -or -not $pipeQuery.Stdout.Trim()) {
    W 'WARNING: no local daemon endpoint to send Close to; a live daemon ends its sessions when its handover bound passes'
} else {
    $shutdownLeases = @(Open-SotLease ($pipeQuery.Stdout.Trim()) $sotdForPlan)
    if ($shutdownLeases.Count -eq 0) { W 'WARNING: the local daemon held no lease for this shutdown; a live daemon ends its sessions when its handover bound passes' }
    $global:SotLeases += $shutdownLeases
}
W ("pre: FE=[{0}] supervisor=[{1}] tunnel=[{2}]" -f `
    ((Get-FE | ForEach-Object ProcessId) -join ','),
    ((Get-Sup | ForEach-Object ProcessId) -join ','),
    ((Get-Tun | ForEach-Object ProcessId) -join ','))

# Record the daemon's most recent 'frontend disconnected' line NOW, so the
# post-kill check can distinguish a NEW disconnect (ours) from a stale one - a
# bare `tail -1` would match an old line and read as a false confirmation.
$preDisc = ''
if (-not $SkipDaemonVerify) {
    try {
        $preDisc = Get-DaemonDisconnect $SshAlias 400
        if ($preDisc) { W "daemon last disconnect (pre): $preDisc" } else { W "daemon: no prior disconnect line in tail" }
    } catch { W "daemon pre-check skipped: $($_.Exception.Message)" }
}

# 1. Supervisor first - stop the respawn/race. This script's lease keeps the daemon held throughout.
$feKilled = $false
foreach ($s in Get-Sup) { W "kill supervisor pid=$($s.ProcessId)"; Stop-Process -Id $s.ProcessId -Force -ErrorAction SilentlyContinue; $feKilled = $true }

# 2. Frontend - FIN over the still-open tunnel detaches the daemon client now.
foreach ($f in Get-FE) { W "kill FE pid=$($f.ProcessId)"; Stop-Process -Id $f.ProcessId -Force -ErrorAction SilentlyContinue; $feKilled = $true }

# 3. Let the FIN propagate + the daemon deregister BEFORE the tunnel dies -
#    only meaningful if an FE was actually alive to send a FIN.
if ($feKilled) { Start-Sleep -Seconds 2 } else { W "no live FE to drain; skipping the 2s wait" }

# 4. Verify the daemon saw a NEW disconnect (not the stale pre-line), THEN tear
#    the tunnel.
if (-not $SkipDaemonVerify -and $feKilled) {
    try {
        $postDisc = Get-DaemonDisconnect $SshAlias 60
        if ($postDisc -and $postDisc -ne $preDisc) { W "daemon detach CONFIRMED (new disconnect): $postDisc" }
        elseif ($postDisc -and $postDisc -eq $preDisc) { W "no NEW disconnect line yet (matches pre) - FIN may still be in flight or the client was already gone; ADR-0027 reaper bounds any ghost at ~50s" }
        else { W "daemon detach line not found; ADR-0027 reaper bounds any ghost at ~50s" }
    } catch { W "daemon post-check skipped: $($_.Exception.Message)" }
}

foreach ($t in Get-Tun) { W "kill tunnel pid=$($t.ProcessId)"; Stop-Process -Id $t.ProcessId -Force -ErrorAction SilentlyContinue }

# 5. Send Close to the LOCAL sotd after the FE and supervisor leases are gone. The write is flushed without waiting
#    for the lease reply; -Stop waits for the daemon's own shutdown and exit, including every local capsule row.
Close-SotLeases -Intent close
#    The stop helper's own exit code (0 = confirmed down) is
#    what step 6 reports below, not a second CIM query of the same process.
$sotLocalDaemon = Join-Path $PSScriptRoot 'sot-local-daemon.ps1'
$localDaemonDown = $false
if (Test-Path $sotLocalDaemon) {
    $localOut = & $sotLocalDaemon -Stop -FrontendKilled:$feKilled 6>&1 2>&1
    foreach ($l in @($localOut)) { if ("$l".Trim()) { W "$l" } }
    $localDaemonDown = ($LASTEXITCODE -eq 0)
} else {
    W "sot-local-daemon.ps1 missing at $sotLocalDaemon - cannot stop the local daemon"
}

# 6. Confirm the local surface is clean.
Start-Sleep -Milliseconds 500
$feN = (Get-FE | Measure-Object).Count
$supN = (Get-Sup | Measure-Object).Count
$tunN = (Get-Tun | Measure-Object).Count
$capN = (Get-CimInstance Win32_Process -Filter "Name='sot-capsule.exe'" | Where-Object { Test-OurPath $_.ExecutablePath } | Measure-Object).Count
$localDaemonN = if ($localDaemonDown) { 0 } else { 1 }
W "post: FE=$feN supervisor=$supN tunnel=$tunN capsule=$capN localDaemon=$localDaemonN"
$residue = $feN + $supN + $tunN + $capN + $localDaemonN
if ($residue -eq 0) {
    W "CLEAN - local frontend and local daemon fully torn down; remote sotd left running by design."
} else {
    W "WARNING - residue remains (FE=$feN sup=$supN tun=$tunN cap=$capN localDaemon=$localDaemonN); inspect manually."
}
W "=== shutdown-sot done ==="
# Codex follow-up, item 10: a non-zero exit when residue remains, so a
# caller (the /sot-fe-shutdown skill, or anyone scripting this) can tell
# CLEAN from WARNING without parsing the log.
if ($residue -ne 0) { exit 1 }
exit 0
