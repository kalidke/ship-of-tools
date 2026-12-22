# install-manifest.ps1 -- write <prefix>\install.json for a Windows install.
#
# The Windows counterpart to the manifest block at the end of scripts/install.sh
# (schema 1 -- keep the three in sync: that block, rust/updater/src/manifest.rs,
# and this file).
#
# WHY THIS EXISTS: install.sh refuses to run on Windows (it dies on
# MINGW*/MSYS*/CYGWIN*), and it was the ONLY writer of install.json. Without
# that file `InstallManifest::of_current_exe()` is Absent, so
# `spawn_startup_selfcheck()` in rust/frontend/src/selfupdate.rs returns at its
# "not a release install" guard and the frontend never even CHECKS for updates.
# That is why Windows had no auto-update -- not a missing updater, just a
# missing 10-line file the updater looks for.
#
# Called by install-shortcut.ps1 (the step INSTALL-AGENT.md section 2b already
# tells the agent to run), so a Windows install gets it without a new step.
#
# ASCII ONLY, deliberately: Windows PowerShell 5.1 decodes a BOM-less .ps1 as
# Windows-1252, so a non-ASCII character inside a STRING literal (an em-dash,
# say) is mangled into bytes that can break the parse. Comments survive it;
# strings do not. Keep this file 7-bit.

[CmdletBinding()]
param(
    # Install prefix. Must match where the frontend exe actually lives:
    # the manifest is found at <exe>\..\..\install.json, and the launcher
    # stages to <prefix>\bin\sot.exe.
    [string]$Prefix,
    # Repo clone that supplies the launcher + config (not the binaries).
    [string]$Repo,
    # The hub's ssh alias: recorded as "hub" (install.sh writes the same
    # field) and used for the box's first `sotd topology sync --hub`, which
    # creates the hosts.toml the launcher's every-launch self-heal then
    # refreshes. Empty keeps whatever install.json already records.
    [string]$Hub,
    # The commit of a pack install of the line (a '+' version): only the installer, which unpacked the pack and so knows
    # its COMMIT, hands one. Without it a '+' build is a source checkout and gets no record.
    [string]$Commit
)

$ErrorActionPreference = 'Stop'

# Write-Utf8NoBomViaRename: the one writer of install.json for this script and sot-apply.ps1, from this checkout.
. (Join-Path $PSScriptRoot 'sot-install-layout.ps1')
# Test-SotPlainHostName, asked of the hub before it is recorded or handed to sotd (functions only).
. (Join-Path $PSScriptRoot 'sot-hosts.ps1')
if ($Hub -and -not (Test-SotPlainHostName $Hub)) {
    Write-Warning "install-manifest: -Hub takes the name ssh knows the hub by, a plain host name ([a-z0-9][a-z0-9._-]*), not '$Hub' - nothing written."
    exit 1
}

if (-not $Prefix) { $Prefix = Join-Path $env:LOCALAPPDATA 'sot' }
if (-not $Repo)   { $Repo = Resolve-Path -Path (Join-Path $PSScriptRoot '..') | Select-Object -ExpandProperty Path }

$exe = Join-Path $Prefix 'bin\sot.exe'
if (-not (Test-Path -LiteralPath $exe)) {
    Write-Host "install-manifest: no frontend at $exe - nothing to describe yet."
    Write-Host "  Extract the release zip's sot.exe there (INSTALL-AGENT section 2b step 1), then re-run."
    exit 0
}

# Version comes from the binary itself, never from a hardcoded string: the
# manifest must describe what is actually installed. `sot --version` prints
# "sot X.Y.Z (<sha> <date>)", "sot X.Y.Z+src (...)" or
# "sot X.Y.Z+<sha> (...)".
# Collected whole before the first line is taken: `Select-Object -First 1` on the native pipeline ends the command early,
# and its exit code (-1 when the pipe closes first) would then be what this script leaves in $LASTEXITCODE.
$versionLine = @((Invoke-SotNative $exe @('--version')).Out)[0]
if ($versionLine -notmatch '^\s*sot\s+(\S+)') {
    Write-Warning "install-manifest: could not read a version from '$versionLine' - skipping manifest."
    exit 0
}
$version = $Matches[1]

$manifest = Join-Path $Prefix 'install.json'
if (-not $Hub -and (Test-Path -LiteralPath $manifest)) {
    try { $Hub = [string](Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json).hub } catch {}
    # One an older install recorded unchecked is dropped, not carried on.
    if ($Hub -and -not (Test-SotPlainHostName $Hub)) { $Hub = '' }
}

# First topology sync. `sotd topology sync` reads --hub only while no local
# hosts.toml exists; afterwards the copy's own hub wins and the launcher
# refreshes it on every launch. Without this a fresh box launches local-only
# with "no hosts.toml ... yet: pass --hub <alias>" (2026-09-18 field report).
# The record decision and the sync are separate: a '+' build with no commit skips the record, never the sync.
function Sync-Hub([bool]$WarnNoHub) {
    $sotd = Join-Path $Prefix 'bin\sotd.exe'
    if ($Hub -and (Test-Path -LiteralPath $sotd)) {
        # Invoke-SotNative keeps stderr: sotd says why a sync was refused there (the install entry reads that line).
        $sync = Invoke-SotNative $sotd @('topology', 'sync', '--hub', $Hub)
        $syncOut = $sync.All
        $syncCode = $sync.Code
        if ($syncCode -eq 0) {
            Write-Host "install-manifest: topology sync --hub $Hub ok: $syncOut"
        } else {
            Write-Warning "install-manifest: topology sync --hub $Hub failed (exit $syncCode): $syncOut"
            Write-Warning "  The launcher will fall back to a local-only frontend until this succeeds."
        }
    } elseif ($WarnNoHub -and -not $Hub) {
        Write-Warning "install-manifest: no -Hub given and none recorded: this box cannot fetch hosts.toml until you run install-shortcut.ps1 -Hub <alias>."
    }
}

# Only an official release build gets a manifest. Claiming otherwise would
# make install.json describe something untrue, so skip it and say why -- dev
# machines update with git pull + cargo build, which is what the launcher's
# freshness prelude already does.
#
# The test is "is the version BARE", not "does it contain -dev" (ADR 0030 §8
# decision 31c). Only a CI release build prints a bare X.Y.Z; every other
# build carries a '+', either the +<sha> of an ordinary source build or the
# +src of one whose tree sits clean on the release tag. A '-dev' is no marker:
# it is the line's stamp between tags, and a build of it carries a '+' too.
# Matching the '+' rather than enumerating the good shapes keeps this in step
# with app_version() without re-deriving it.
#
# The one exception is a pack install of the line (install.ps1 -Archive of a pack from pack-build.ps1): the installer
# hands the pack's COMMIT, and the record names the '+' version, its tag and that commit, as install.sh writes on Unix and
# as sot-apply.ps1 leaves it after an apply. Such a record claims no release: the updaters still refuse a '+' build.
#
# There is no escape hatch. An -AllowDev switch used to force a manifest for
# a dev build; nothing called it, and since is_release_build() became the
# hard guard it could not buy what it was for -- a dev build with a manifest
# still refuses to update. All it could still do was write a file claiming
# to be a release install that isn't, so it is gone.
if ($version -match '\+' -and $Commit -notmatch '^[0-9a-f]{40}$') {
    # install.ps1 writes the record of a pack of the line before the shortcut step calls this script without the commit:
    # a record for this version is then the one to keep, and the line says so. A source checkout has none to keep.
    $keptCommit = ''
    if (Test-Path -LiteralPath $manifest) {
        try {
            $kept = Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json
            if ([string]$kept.version -eq $version) { $keptCommit = [string]$kept.commit }
        } catch {}
    }
    if ($keptCommit -match '^[0-9a-f]{40}$') {
        Write-Host "install-manifest: $version is a build of the line, not a release; keeping the record that names it at $($keptCommit.Substring(0, 9))."
    } else {
        Write-Host "install-manifest: $version is not a release build - no manifest written."
        Write-Host "  Dev machines update via the launcher's git pull + cargo rebuild, not the release updater."
    }
    Sync-Hub $false
    exit 0
}

$tag = "v$version"
$config = Join-Path $env:APPDATA 'sot'
# The RELEASE commit (what install.sh records), not the clone's HEAD: the
# clone tracks main and its HEAD is usually past the staged binaries.
$commit = $Commit
if (-not $commit) {
    $rev = Invoke-SotNative 'git' @('-C', "$Repo", 'rev-parse', '--verify', '--quiet', "$tag^{commit}")
    if ($rev.Code -eq 0) { $commit = @($rev.Out)[0] }
}
if (-not $commit) { $commit = 'unknown' }

# Minimal JSON string escape, matching install.sh's json_str(): an exotic
# prefix must not be able to produce a manifest that parses wrong, because a
# broken manifest silently redirects the updater's staging root.
function ConvertTo-JsonStr([string]$s) { return ($s -replace '\\', '\\' -replace '"', '\"') }

New-Item -ItemType Directory -Force -Path $Prefix | Out-Null
$sameInstall = $false
$pinLine = ''
if (Test-Path -LiteralPath $manifest) {
    try {
        $before = Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json
        $sameInstall = ([string]$before.version -eq $version) -and ([string]$before.commit -eq $commit)
        # The pin belongs to the run that named the version (install.ps1 sets and removes it); a refresh keeps it.
        if ($before.pinned -eq $true) { $pinLine = ",`n  `"pinned`": true" }
    } catch {
        # A record that is there and cannot be read may hold a pin, and only an installer run decides a pin: an unpinned
        # rewrite would let the next daily check move the install. Pinned keeps automatic updates off; install.ps1
        # clears or sets it after this script.
        $pinLine = ",`n  `"pinned`": true"
    }
}
$body = @"
{
  "schema": 1,
  "prefix": "$(ConvertTo-JsonStr $Prefix)",
  "config": "$(ConvertTo-JsonStr $config)",
  "service": "none",
  "hub": "$(ConvertTo-JsonStr $Hub)",
  "daemon": true,
  "frontend": true,
  "version": "$version",
  "tag": "$tag",
  "commit": "$commit",
  "installed_at": "$( (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ') )"$pinLine
}
"@
# UTF8 without BOM, through a temp file in the same folder and a rename, as install.sh does: an interrupted in-place write
# leaves a cut install.json, which cannot be read, and so keeps automatic updates off until an installer run repairs it.
Write-Utf8NoBomViaRename $manifest $body

Write-Host "install-manifest: wrote $manifest (schema 1, version=$version, hub=$Hub)"

# A new install is a new transaction: a pointer armed over the install this one replaces names a release chosen
# against that install, and would apply onto the new one (a downgrade, when the new one is already past it). A rewrite
# of the same version and commit (the launcher's refresh after an apply) replaces nothing, so it keeps the pointer.
if (-not $sameInstall) {
    Remove-Item -LiteralPath (Join-Path $Prefix 'updates\pending-windows-x86_64.json') -Force -ErrorAction SilentlyContinue
}

Sync-Hub $true
Write-Host "  The frontend will now check for updates at startup and stage them for sot-apply.ps1."
# Explicit, not whatever the last native command left in $LASTEXITCODE: a caller that ends with `exit $LASTEXITCODE`
# (the hosted runner's PowerShell wrapper) would otherwise fail a run that did its work.
exit 0
