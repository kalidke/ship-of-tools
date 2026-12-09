# sot-apply.ps1 -- Windows apply of an armed pending update (ADR 0030 Phase C3).
#
# The Windows half of scripts/sot-apply.sh. The Rust updater has been
# Windows-capable all along -- `identity.rs` emits the `windows-x86_64` target
# and `archive.rs` knows a Windows release carries `sot.exe`/`sotd.exe` -- but
# nothing on this platform ever CONSUMED what it armed: sot-apply.sh bails on
# any `uname` outside Linux-x86_64/Darwin-arm64, and launch-sot.ps1 used to
# look for a literal `updates\pending\sot.exe` that no version of the stager
# has ever written. This script closes that gap.
#
# Consumes <prefix>\updates\pending-windows-x86_64.json (written by the
# stage -> prepare -> arm pipeline in rust/frontend/src/selfupdate.rs):
# re-verifies the staged tree (archive digest, per-file digests, prepared
# worktree commit + cleanliness), swaps binaries keeping .prev, flips the
# repo\current junction, rewrites install.json, records last-good + a
# just-applied health marker, clears the pointer, prunes old versions.
#
# FAIL-OPEN BY CONTRACT (same as the .sh): every problem exits 0 with a
# "sot-apply:" line on stderr. A verification failure BEFORE mutation leaves
# everything untouched (and clears a pointer whose stage is damaged, so the
# updater re-stages instead of looping). A failure AFTER mutation restores the
# previous binaries and junction before exiting. The launcher must never be
# bricked by a broken update path.
#
# Windows differences from the .sh, all deliberate:
#   - JUNCTIONS, not symlinks, for repo\current / julia\current. A symlink
#     needs Developer Mode or an elevated shell; a directory junction needs
#     neither, and the readers only ever traverse it as a directory.
#   - No `install -m 0755` (no POSIX modes) and no xattr/quarantine strip.
#   - The running-exe lock is a non-issue here: launch-sot.ps1 invokes this
#     BEFORE it spawns the frontend, so <prefix>\bin\sot.exe is not in use.
#
# No network, no Julia, no npm -- those all happened at prepare time.

[CmdletBinding()]
param(
    # Restore the last-good transaction after a crash-loop. Invoked by
    # launch-sot.ps1's supervisor, gated there on a FRESH just-applied marker.
    [switch]$Rollback,
    # Exit after the in-lock refusal check, applying nothing: the caller's own question refused the pointer and left the
    # daemon running (sot-freshness.ps1's Invoke-PendingApply).
    [switch]$DropOnly,
    # Install prefix override (tests). Default: the manifest's own prefix,
    # else %LOCALAPPDATA%\sot -- matching updater's legacy_updates_root().
    [string]$Prefix
)

# Never let a throw escape: this runs on the launch path.
$ErrorActionPreference = 'Continue'

# Log on the INFORMATION stream, not stderr and not stdout.
#   - `[Console]::Error.WriteLine` bypasses PowerShell redirection entirely, so
#     `& sot-apply.ps1 2>&1` captures nothing and the launcher's supervisor.log
#     loses every diagnostic -- precisely when an update failed and you need it.
#   - `Write-Output` would be captured, but it merges into the SUCCESS stream,
#     which would corrupt the return value of every function that logs before
#     returning (Set-Junction returns a bool; Read-JsonFile/Get-Sha256 return
#     $null on failure). `if (-not (Set-Junction ...))` would then test an array.
# Write-Host writes to the information stream: captured by the launcher with
# `6>&1`, visible when run by hand, and invisible to function output.
function Write-ApplyLog([string]$msg) { Write-Host "sot-apply: $msg" }

# The release matrix target for this host. Never trust the pointer's word for
# what THIS box is (mirrors the .sh's uname gate).
$TARGET = 'windows-x86_64'

if (-not $Prefix) { $Prefix = Join-Path $env:LOCALAPPDATA 'sot' }
$Updates  = Join-Path $Prefix 'updates'
$BinDir   = Join-Path $Prefix 'bin'
$Pending  = Join-Path $Updates "pending-$TARGET.json"
$LastGood = Join-Path $Updates "last-good-$TARGET.json"
$Marker   = Join-Path $Updates "just-applied-$TARGET"
$InstallJson = Join-Path $Prefix 'install.json'

if (-not (Test-Path -LiteralPath $Updates)) { exit 0 }

# ---- a pointer that no longer fits this install -----------------------------
# Mirror of sot-apply.sh's ptr_refusal: the installed sotd answers (it holds the version comparison, so there is no
# second semver here). `update pointer` exits 3 for a pointer armed over an install that is no longer this one, or
# sitting at or below this install's version, and prints why. Any other answer (0; 1 or 2 from a sotd that predates the
# verb; no sotd at all) is $null: the checks below decide, as before. Asked ABOVE the re-exec that follows, so a
# pointer's own release's script is never handed a pointer the installed one would refuse; the drop waits for the lock.
function Get-PointerRefusal {
    $sotd = Join-Path $BinDir 'sotd.exe'
    if (-not (Test-Path -LiteralPath $sotd)) { return $null }
    try {
        $out = & $sotd update pointer --prefix $Prefix --target $TARGET 2>$null
        if ($LASTEXITCODE -ne 3) { return $null }
        return ([string]($out | Select-Object -First 1) -replace '^refuse: ', '')
    } catch { return $null }
}

# ---- prefer a STAGED release's OWN sot-apply, once --------------------------
# Mirror of sot-apply.sh's "prefer a STAGED release's OWN sot-apply" guard
# (see that script's comment): the INSTALLED copy of this script -- the one
# running right now -- can predate fixes a newer release's own copy carries.
# When a pending update has already prepared a checkout with its own
# scripts\sot-apply.ps1, hand off to it instead of running our own, older
# logic, so a box on an old apply gets the fixed one as soon as it is staged.
# Must happen BEFORE the staging lock below: `& $stageApply` below runs to
# completion (this is PowerShell, not `exec` -- there is no process-image
# replacement to worry about, but re-entering under our own lock would just
# make the staged copy find the dir already there and refuse ("staging lock
# held")), and Exit-Apply/the lock aren't defined yet at this point anyway.
# SOT_APPLY_REEXECED stops this from ever looping (the staged copy sees it
# set and skips straight past this block). Only helps FUTURE upgrades: an
# old box's old apply predates this guard too, so it can never reach it.
if (-not $env:SOT_APPLY_REEXECED -and -not $DropOnly -and (Test-Path -LiteralPath $Pending) -and -not (Get-PointerRefusal)) {
    $stagePtr = $null
    try { $stagePtr = (Get-Content -LiteralPath $Pending -Raw -ErrorAction Stop | ConvertFrom-Json) } catch {}
    if ($stagePtr -and $stagePtr.checkout) {
        $stageApply = Join-Path ([string]$stagePtr.checkout) 'scripts\sot-apply.ps1'
        if (Test-Path -LiteralPath $stageApply) {
            Write-ApplyLog "re-executing the staged sot-apply ($stageApply)"
            # The variable guards the staged copy's own run only: this script also runs in-process in the resident
            # supervisor, which would otherwise carry it for life and skip every later hand-off.
            $env:SOT_APPLY_REEXECED = '1'
            try { & $stageApply @PSBoundParameters; $stageCode = $LASTEXITCODE }
            finally { Remove-Item Env:SOT_APPLY_REEXECED -ErrorAction SilentlyContinue }
            exit $stageCode
        }
    }
}

# ---- staging lock (shared with the Rust updater) ----------------------------
# Directory-creation as mutex, exactly like the .sh's `mkdir` -- arm/apply/
# rollback are one critical section against the stager.
$Lock = Join-Path $Updates '.lock'
try {
    New-Item -ItemType Directory -Path $Lock -ErrorAction Stop | Out-Null
} catch {
    Write-ApplyLog 'staging lock held -- skipping this launch'
    exit 0
}
try {
    Set-Content -LiteralPath (Join-Path $Lock 'owner') -Encoding utf8 `
        -Value "$PID@$env:COMPUTERNAME#ps1" -ErrorAction SilentlyContinue
} catch {}

# Everything from here runs under the lock; release it on every exit path.
function Exit-Apply([int]$code) {
    Remove-Item -LiteralPath (Join-Path $Lock 'owner') -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $Lock -Force -Recurse -ErrorAction SilentlyContinue
    exit $code
}

# ---- helpers ----------------------------------------------------------------
function Read-JsonFile([string]$path) {
    if (-not (Test-Path -LiteralPath $path)) { return $null }
    try { return (Get-Content -LiteralPath $path -Raw -ErrorAction Stop | ConvertFrom-Json) }
    catch { Write-ApplyLog "unparseable JSON at ${path}: $($_.Exception.Message)"; return $null }
}

# Every JSON this script writes goes through Write-Utf8NoBomViaRename (sot-install-layout.ps1, loaded below): UTF-8 with
# no BOM, through a temp file and a rename, so an interrupted write never leaves a cut install.json.

function Get-Sha256([string]$path) {
    try { return (Get-FileHash -LiteralPath $path -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant() }
    catch { return $null }
}

# One definition of "binaries match the stage" -- used both by the
# already-at-tag short circuit below (install.json can say the new tag
# while the binaries are still the old ones: exactly what a failed swap
# under the pre-fix apply left behind) and by the post-install post-check
# further down. A staged binary this release doesn't ship is skipped, same
# policy as the copy loop; a hash that can't be read (missing file, locked
# handle) counts as a mismatch, never a match. Returns $null when every
# staged binary matches, else the name of the first one that doesn't.
function Get-StageMismatch([string]$staged, [string]$binDir) {
    foreach ($b in @('sot.exe', 'sotd.exe', 'sot-capsule.exe')) {
        $src = Join-Path $staged $b
        if (-not (Test-Path -LiteralPath $src)) { continue }
        $dst = Join-Path $binDir $b
        $wantHash = Get-Sha256 $src
        $gotHash  = Get-Sha256 $dst
        if (-not $wantHash -or -not $gotHash -or $wantHash -ne $gotHash) { return $b }
    }
    return $null
}

# Surgical field rewrite, NOT a parse+reserialize: install.json's schema is
# additive by design ("a newer installer can extend the schema"), so a
# round-trip through ConvertTo-Json would silently drop fields this script
# doesn't know about, and reorder the rest.
function Set-JsonField([string]$text, [string]$key, [string]$value) {
    $esc = $value -replace '\\', '\\' -replace '"', '\"'
    # A MatchEvaluator, not a replacement string: .NET reads `$1`, `$&` and `$$` in one, and the value is any text.
    $keep = [System.Text.RegularExpressions.MatchEvaluator]{ param($m) $m.Groups[1].Value + '"' + $esc + '"' }
    return [regex]::Replace($text, "(`"$([regex]::Escape($key))`"\s*:\s*)`"[^`"]*`"", $keep)
}

# Directory junction -- no privilege required, unlike a symlink.
function Set-Junction([string]$link, [string]$target) {
    try {
        if (Test-Path -LiteralPath $link) {
            # Remove the LINK, never its contents: Remove-Item -Recurse on a
            # junction can follow into the target on older PowerShell, so drop
            # the reparse point with the directory API instead.
            [System.IO.Directory]::Delete($link)
        }
        $parent = Split-Path -Parent $link
        if ($parent -and -not (Test-Path -LiteralPath $parent)) {
            New-Item -ItemType Directory -Path $parent -Force | Out-Null
        }
        New-Item -ItemType Junction -Path $link -Target $target -ErrorAction Stop | Out-Null
        return $true
    } catch {
        Write-ApplyLog "junction $link -> ${target} failed: $($_.Exception.Message)"
        return $false
    }
}

# Get-SotComparablePath (a path for COMPARISON: the junction's reported target against the wanted folder, which Windows
# can spell two ways) is sot-install-layout.ps1's, the one owner install.ps1 and the launcher use as well. The file is
# this release's own, from the tree the pointer's digests already vouched for. If it cannot load, the log says so and the
# flip check below compares nothing (a missing function returns nothing for both sides).
try { . (Join-Path $PSScriptRoot 'sot-install-layout.ps1') } catch { Write-ApplyLog "could not load sot-install-layout.ps1: $($_.Exception.Message)" }

function Get-JunctionTarget([string]$link) {
    try {
        $i = Get-Item -LiteralPath $link -Force -ErrorAction Stop
        if ($i.Target) { return @($i.Target)[0] }
    } catch {}
    return ''
}

$curTag = ''
$installText = ''
if (Test-Path -LiteralPath $InstallJson) {
    $installText = Get-Content -LiteralPath $InstallJson -Raw -ErrorAction SilentlyContinue
    $m = Read-JsonFile $InstallJson
    if ($m -and $m.tag) { $curTag = [string]$m.tag }
}

# ---- rollback mode ----------------------------------------------------------
if ($Rollback) {
    $lg = Read-JsonFile $LastGood
    if (-not $lg) { Write-ApplyLog 'rollback requested but no last-good state -- nothing to do'; Exit-Apply 0 }
    $lgTag = [string]$lg.tag
    $lgCheckout = [string]$lg.checkout
    if ($curTag -eq $lgTag) {
        Write-ApplyLog "install already at last-good $lgTag -- nothing to roll back"; Exit-Apply 0
    }
    Write-ApplyLog "ROLLING BACK to $lgTag (marking $curTag bad for $TARGET)"

    # BINARIES FIRST, and NOT gated on having a previous checkout. A missing
    # checkout used to abort the whole rollback here -- which broke exactly the
    # commonest case: on a FIRST Windows release install there is no
    # repo\current junction (install-shortcut.ps1 does not create one), so the
    # apply recorded an empty `checkout` in last-good, and a crash-looping new
    # build was then left in place instead of being reverted. Restoring the
    # binaries is the part that actually rescues the machine; the checkout flip
    # is a nicety that only some layouts have.
    # The REPL hosts the installed sotd started outlive its daemon; a .prev that names another lane (or none) could not
    # reach them, and a row would start a second Julia beside each, so the installed sotd ends them first.
    $sotdNow = Join-Path $BinDir 'sotd.exe'
    $sotdPrev = Join-Path $BinDir 'sotd.exe.prev'
    if ((Test-Path -LiteralPath $sotdPrev) -and (Test-Path -LiteralPath $sotdNow)) {
        try {
            . (Join-Path $PSScriptRoot 'sot-lease.ps1'); . (Join-Path $PSScriptRoot 'sot-hosts.ps1')
            $laneNow = Invoke-SotWithin 30 $sotdNow @('repl-host', '--protocol')
            $lanePrev = Invoke-SotWithin 30 $sotdPrev @('repl-host', '--protocol')
            if ($laneNow.Code -eq 0 -and ($lanePrev.Code -ne 0 -or "$($lanePrev.Stdout)".Trim() -ne "$($laneNow.Stdout)".Trim())) {
                Write-ApplyLog 'the previous sotd cannot reach the REPL hosts of this one: ending the REPL hosts first'
                $ended = Invoke-SotWithin 30 $sotdNow @('repl-host', 'end-all')
                "$($ended.Output)".Trim() -split "`r?`n" | Where-Object { $_ } | ForEach-Object { Write-ApplyLog $_ }
                if ($ended.Code -ne 0) { Write-ApplyLog 'WARNING: not every REPL host was ended; a row may start a second Julia' }
            }
        } catch { Write-ApplyLog "WARNING: could not ask about the REPL hosts: $($_.Exception.Message)" }
    }
    $restored = @()
    foreach ($b in @('sot.exe', 'sotd.exe', 'sot-capsule.exe')) {
        $prev = Join-Path $BinDir "$b.prev"
        if (Test-Path -LiteralPath $prev) {
            Copy-Item -LiteralPath $prev -Destination (Join-Path $BinDir $b) -Force -ErrorAction SilentlyContinue
            $restored += $b
        }
    }
    if ($restored.Count -gt 0) {
        Write-ApplyLog "restored from .prev: $($restored -join ', ')"
    } else {
        Write-ApplyLog 'no .prev binaries to restore -- leaving binaries as they are'
    }

    # Checkout flip only when one was actually recorded and still exists.
    if ($lgCheckout -and (Test-Path -LiteralPath $lgCheckout)) {
        [void](Set-Junction (Join-Path $Prefix 'repo\current') $lgCheckout)
        [void](Set-Junction (Join-Path $Prefix 'julia\current') $lgCheckout)
    } else {
        Write-ApplyLog "no previous checkout recorded ('$lgCheckout') -- binaries rolled back, junctions left alone"
    }
    if ($curTag -match '^v[0-9]') {
        New-Item -ItemType File -Path (Join-Path $Updates "bad-$curTag-$TARGET") -Force | Out-Null
    }
    if ($installText -and $lgTag) {
        $t = Set-JsonField $installText 'version' ($lgTag -replace '^v', '')
        $t = Set-JsonField $t 'tag' $lgTag
        try { Write-Utf8NoBomViaRename $InstallJson $t } catch {
            Write-ApplyLog "could not rewrite install.json during rollback: $($_.Exception.Message)"
        }
    }
    Remove-Item -LiteralPath $Pending, $Marker -Force -ErrorAction SilentlyContinue
    Write-ApplyLog "rollback complete -- running $lgTag"
    Exit-Apply 0
}

# ---- apply ------------------------------------------------------------------
if (-not (Test-Path -LiteralPath $Pending)) { Exit-Apply 0 }

$ptr = Read-JsonFile $Pending
function Remove-Pending { Remove-Item -LiteralPath $Pending -Force -ErrorAction SilentlyContinue }
if (-not $ptr) { Write-ApplyLog 'pending pointer unreadable -- dropping'; Remove-Pending; Exit-Apply 0 }

# Under the lock now: the pointer the question above refused goes (asked again here, for the staged copy that was
# handed a pointer, and for the one that was not).
$refusal = Get-PointerRefusal
if ($refusal) {
    Write-ApplyLog "pending pointer will not apply ($refusal) -- dropping"; Remove-Pending; Exit-Apply 0
}
if ($DropOnly) { Exit-Apply 0 }

$tag       = [string]$ptr.tag
$ptrTarget = [string]$ptr.target
$checkout  = [string]$ptr.checkout
$commit    = [string]$ptr.commit
$asset     = [string]$ptr.asset
$assetSha  = [string]$ptr.asset_sha256

if ($tag -notmatch '^v[0-9]') {
    Write-ApplyLog "pending tag '$tag' fails validation -- dropping pointer"; Remove-Pending; Exit-Apply 0
}
# Reject path material in the tag -- it is used to build directory names below.
if ($tag -match '[\\/]' -or $tag -match '\.\.') {
    Write-ApplyLog "pending tag '$tag' contains path material -- dropping pointer"; Remove-Pending; Exit-Apply 0
}
if ($ptrTarget -ne $TARGET) {
    Write-ApplyLog "pending pointer is for target '$ptrTarget', this host is $TARGET -- dropping"; Remove-Pending; Exit-Apply 0
}
if (-not $checkout -or -not $commit -or -not $asset -or -not $assetSha) {
    Write-ApplyLog 'pending pointer is missing fields -- dropping'; Remove-Pending; Exit-Apply 0
}

# Stage dirs are keyed <tag>-<target> (a shared root serves several platforms).
$ready = Join-Path $Updates "$tag-$TARGET"
$top = $asset -replace '\.zip$', '' -replace '\.tar\.gz$', ''
$staged = Join-Path $ready $top

if ($curTag -eq $tag) {
    # install.json agreeing with the pending tag is not proof the binaries
    # ever landed -- the pre-fix apply flipped the pointers after a failed
    # binary swap, so a box in that state re-armed a pending update that
    # this short circuit then dropped as "already installed" forever. Only
    # drop the pointer when every staged binary actually matches what is
    # in $BinDir; otherwise fall through to the normal install path below,
    # which re-verifies the stage and redoes the swap.
    if (-not (Get-StageMismatch $staged $BinDir)) {
        Write-ApplyLog "install is already at $tag -- clearing stale pending pointer"; Remove-Pending; Exit-Apply 0
    }
    Write-ApplyLog "install.json says $tag but a staged binary differs from the installed one -- installing"
}

# ---- verify the whole transaction BEFORE touching anything ------------------
# A damaged stage clears the pointer AND the stage dir so the next cycle
# re-stages fresh instead of auto-exiting into the same failure forever.
function Stop-Damaged([string]$why) {
    Write-ApplyLog "$why -- dropping pointer and damaged stage so the updater re-stages"
    Remove-Pending
    Remove-Item -LiteralPath $ready -Recurse -Force -ErrorAction SilentlyContinue
    Exit-Apply 0
}

if (-not (Test-Path -LiteralPath (Join-Path $ready 'manifest.json'))) { Stop-Damaged "no ready manifest for $tag" }
if (-not (Test-Path -LiteralPath (Join-Path $staged 'sot.exe')))      { Stop-Damaged 'staged sot.exe missing' }

$got = Get-Sha256 (Join-Path $ready $asset)
if (-not $got -or $got -ne $assetSha.ToLowerInvariant()) { Stop-Damaged 'staged archive digest mismatch' }

# Per-file digests of what we are actually about to install -- the extracted
# tree is mutable independently of the archive it came from.
$filesSha = Join-Path $ready 'files.sha256'
if (Test-Path -LiteralPath $filesSha) {
    foreach ($line in (Get-Content -LiteralPath $filesSha -ErrorAction SilentlyContinue)) {
        if ($line -notmatch '^\s*([0-9a-fA-F]{64})\s+\*?(.+?)\s*$') { continue }
        $want = $Matches[1].ToLowerInvariant()
        $rel  = $Matches[2] -replace '/', '\'
        $have = Get-Sha256 (Join-Path $ready $rel)
        if (-not $have -or $have -ne $want) { Stop-Damaged "staged file digest mismatch: $rel" }
    }
} else {
    Write-ApplyLog 'note: stage has no files.sha256 (pre-C4 stage) -- archive digest only'
}

# Prepared worktree: exact commit, and no modified tracked files.
if (-not (Test-Path -LiteralPath $checkout)) {
    Write-ApplyLog "prepared checkout $checkout missing -- dropping pointer"; Remove-Pending; Exit-Apply 0
}
$headRead = @(git -C $checkout rev-parse HEAD 2>&1)
$headCode = $LASTEXITCODE
$head = ($headRead | Where-Object { $_ -isnot [System.Management.Automation.ErrorRecord] } | Select-Object -First 1)
# PowerShell 5.1 renders a blank stderr line as this type's name.
$gitSaid = (($headRead | ForEach-Object { "$_" } | Where-Object { $_ -ne 'System.Management.Automation.RemoteException' }) -join ' ') -replace '\s+', ' '
if ($headCode -ne 0 -or "$head".Trim() -ne $commit) {
    $head = "$head" -replace '\s+', ' '
    Write-ApplyLog "prepared checkout HEAD ($head) != pinned commit ($commit); git exit ${headCode}: $gitSaid -- dropping pointer"; Remove-Pending; Exit-Apply 0
}
$dirty = (git -C $checkout status --porcelain -uno 2>$null)
if ($dirty) {
    Write-ApplyLog 'prepared checkout has modified tracked files -- dropping pointer'; Remove-Pending; Exit-Apply 0
}

# ---- record last-good (the pre-apply state) for rollback --------------------
$prevCheckout = Get-JunctionTarget (Join-Path $Prefix 'repo\current')
$lgTmp = "$LastGood.tmp"
$lgBody = @"
{
  "tag": "$curTag",
  "checkout": "$($prevCheckout -replace '\\', '\\')"
}
"@
try { Write-Utf8NoBomViaRename $lgTmp $lgBody } catch {
    Write-ApplyLog "could not write last-good state: $($_.Exception.Message)"
}
Move-Item -LiteralPath $lgTmp -Destination $LastGood -Force -ErrorAction SilentlyContinue

# ---- the flip: binaries, then pointers -- all-or-restore ---------------------
# Restore-Previous does NOT exit itself. A function-scope `exit` was
# observed NOT to terminate the script on the launch path (2026-09-18 field
# report): a restore ran mid-transaction, logged its line, and then the
# repo\current junction flip, the install.json rewrite and the APPLIED line
# all ran anyway on TOP of the just-restored binaries -- install.json ended
# up naming the new tag while the binaries on disk were back at the old
# one. The FE updater compares its own binary version against the
# manifest, saw them disagree, and re-staged and re-armed the SAME update
# forever. Restore-Previous now only restores state and marks the
# transaction failed; every call site below checks $script:applyFailed
# immediately after and exits from TOP-LEVEL script scope, which does end
# the script.
$script:applyFailed = $false
function Restore-Previous([string]$why) {
    Write-ApplyLog "$why -- restoring previous binaries and pointers"
    foreach ($r in @('sot.exe', 'sotd.exe', 'sot-capsule.exe')) {
        $prev = Join-Path $BinDir "$r.prev"
        if (Test-Path -LiteralPath $prev) {
            Copy-Item -LiteralPath $prev -Destination (Join-Path $BinDir $r) -Force -ErrorAction SilentlyContinue
        }
    }
    if ($prevCheckout) {
        [void](Set-Junction (Join-Path $Prefix 'repo\current') $prevCheckout)
        [void](Set-Junction (Join-Path $Prefix 'julia\current') $prevCheckout)
    }
    # Pending stays: the stage verified clean, so the failure is local
    # (permissions, disk); retrying at the next launch is safe and fail-open.
    $script:applyFailed = $true
}

# Stale-aside binaries from an earlier apply (below): a copy still pinned
# by a live capsule supervisor at the time fails Remove-Item silently and
# is simply left for next time -- same sweep launch-sot.ps1 runs for its
# dev-tree rebuild (Invoke-FreshnessPass, sot-freshness.ps1).
Get-ChildItem -Path (Join-Path $BinDir '*-stale-*.exe') -ErrorAction SilentlyContinue |
    Remove-Item -Force -ErrorAction SilentlyContinue

if (-not (Test-Path -LiteralPath $BinDir)) { New-Item -ItemType Directory -Path $BinDir -Force | Out-Null }
foreach ($b in @('sot.exe', 'sotd.exe', 'sot-capsule.exe')) {
    $src = Join-Path $staged $b
    if (-not (Test-Path -LiteralPath $src)) { continue }
    $dst = Join-Path $BinDir $b
    if (Test-Path -LiteralPath $dst) {
        Copy-Item -LiteralPath $dst -Destination "$dst.prev" -Force -ErrorAction SilentlyContinue
    }
    try {
        Copy-Item -LiteralPath $src -Destination "$dst.new" -Force -ErrorAction Stop
        Move-Item -LiteralPath "$dst.new" -Destination $dst -Force -ErrorAction Stop
    } catch {
        $firstErr = $_.Exception.Message
        if ((Test-Path -LiteralPath "$dst.new") -and (Test-Path -LiteralPath $dst)) {
            # A live capsule supervisor keeps sot-capsule.exe mapped, and
            # Move-Item's -Force cannot overwrite a mapped image on Windows
            # ("Cannot create a file when that file already exists" -- the
            # 2026-09-18 field report, four live rows on a frontend box).
            # Renaming a mapped image IS allowed though (the running
            # process keeps executing the renamed file until it exits), so
            # free the canonical path that way instead of giving up -- the
            # same move Invoke-FreshnessPass (sot-freshness.ps1) makes for the
            # dev-tree rebuild. .prev already holds a copy taken above, so
            # -Rollback is unaffected.
            $staleName = "$([System.IO.Path]::GetFileNameWithoutExtension($b))-stale-$(Get-Date -Format 'yyyyMMdd-HHmmss').exe"
            try {
                Rename-Item -LiteralPath $dst -NewName $staleName -ErrorAction Stop
                Move-Item -LiteralPath "$dst.new" -Destination $dst -Force -ErrorAction Stop
            } catch {
                Restore-Previous "installing $b failed: $($_.Exception.Message)"
            }
        } else {
            Restore-Previous "installing $b failed: $firstErr"
        }
    }
    if ($script:applyFailed) { break }
}
if ($script:applyFailed) { Exit-Apply 0 }

if (-not (Set-Junction (Join-Path $Prefix 'repo\current') $checkout)) { Restore-Previous 'flipping repo\current failed' }
if ($script:applyFailed) { Exit-Apply 0 }
$flipped = Get-SotComparablePath (Get-JunctionTarget (Join-Path $Prefix 'repo\current'))
$wanted  = Get-SotComparablePath $checkout
if ($flipped -ne $wanted) {
    Restore-Previous "repo\current did not flip (points at '$flipped', wanted '$wanted')"
    if ($script:applyFailed) { Exit-Apply 0 }
}
if (-not (Set-Junction (Join-Path $Prefix 'julia\current') $checkout)) { Restore-Previous 'flipping julia\current failed' }
if ($script:applyFailed) { Exit-Apply 0 }

# ---- rewrite install.json (preserve prefix/config/service) -------------
if ($installText) {
    try {
        $t = Set-JsonField $installText 'version' ($tag -replace '^v', '')
        $t = Set-JsonField $t 'tag' $tag
        $t = Set-JsonField $t 'commit' $commit
        Write-Utf8NoBomViaRename $InstallJson $t
    } catch {
        Restore-Previous "rewriting install.json failed: $($_.Exception.Message)"
    }
}
if ($script:applyFailed) { Exit-Apply 0 }

# ---- post-check: every staged binary now hashes equal to its source -------
# Belt-and-suspenders for the rename-aside path above: confirm the swap
# actually landed before declaring success, instead of trusting that no
# exception means no problem. Same comparison as the already-at-tag short
# circuit above, via Get-StageMismatch.
$mismatch = Get-StageMismatch $staged $BinDir
if ($mismatch) {
    Restore-Previous "post-check: $mismatch hash mismatch after install"
}
if ($script:applyFailed) { Exit-Apply 0 }

# Success: arm the crash-loop health window, clear the pointer. Guarded
# again on $script:applyFailed -- belt-and-suspenders with the early exits
# above (see the Restore-Previous comment for why this script no longer
# trusts a single control-flow path to end it on failure).
if (-not $script:applyFailed) {
    New-Item -ItemType File -Path $Marker -Force | Out-Null
    Remove-Pending
    Write-ApplyLog "APPLIED $tag (previous kept as .prev; rollback marker armed)"
}

# ---- prune: keep the new and previous version dirs --------------------------
$keep = @($tag)
if ($prevCheckout) { $keep += (Split-Path -Leaf $prevCheckout) }
$versions = Join-Path $Prefix 'repo\versions'
if (Test-Path -LiteralPath $versions) {
    foreach ($v in (Get-ChildItem -LiteralPath $versions -Directory -ErrorAction SilentlyContinue)) {
        if ($keep -contains $v.Name) { continue }
        $base = Join-Path $Prefix 'repo\base'
        if (Test-Path -LiteralPath $base) { git -C $base worktree remove --force $v.FullName 2>$null | Out-Null }
        if (Test-Path -LiteralPath $v.FullName) {
            Remove-Item -LiteralPath $v.FullName -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}
# Old stage dirs for THIS target (the archive + extracted tree are large).
foreach ($d in (Get-ChildItem -LiteralPath $Updates -Directory -Filter "v*-$TARGET" -ErrorAction SilentlyContinue)) {
    if ($d.Name -eq "$tag-$TARGET") { continue }
    Remove-Item -LiteralPath $d.FullName -Recurse -Force -ErrorAction SilentlyContinue
}

Exit-Apply 0
