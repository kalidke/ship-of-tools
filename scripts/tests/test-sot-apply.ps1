# test-sot-apply.ps1 -- regression harness for scripts/sot-apply.ps1.
#
# Builds a synthetic staged update (pointer + ready dir + digests + the prepare's
# record + a real git checkout) in a throwaway prefix and drives the applier through apply,
# damaged-stage, rollback, already-applied, wrong-target, and lock-held.
#
# Run under WINDOWS POWERSHELL 5.1 specifically -- that is the host the .lnk
# launcher uses, and 5.1 decodes BOM-less .ps1 files as cp1252 where pwsh 7
# decodes them as UTF-8, so a file that parses under 7 can still fail under 5.1.
#
# ASCII ONLY (see the same note in sot-apply.ps1).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts	ests	est-sot-apply.ps1
# Runs in a scratch profile of its own and never in the caller's (scratch-guard.ps1 says how); Stop, so a missing guard
# file ends the suite rather than letting it run.
$ErrorActionPreference = 'Stop'
$sotSuite = $PSCommandPath; $sotSuiteArgs = $PSBoundParameters
. (Join-Path $PSScriptRoot 'scratch-guard.ps1')
if ($null -ne $sotScratchExit) { exit $sotScratchExit }
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$apply = Join-Path $repo 'scripts\sot-apply.ps1'
$root = Join-Path $env:TEMP ("sot-apply-test-" + [guid]::NewGuid().ToString('N').Substring(0,8))
$pass = 0; $fail = 0
function Check([string]$name, [bool]$ok, [string]$detail) {
    if ($ok) { $script:pass++; Write-Host "  PASS  $name" -ForegroundColor Green }
    else { $script:fail++; Write-Host "  FAIL  $name -- $detail" -ForegroundColor Red }
}

function New-Fixture([string]$prefix, [string]$curTag, [string]$newTag, [switch]$CorruptDigest) {
    $TARGET = 'windows-x86_64'
    Remove-Item -LiteralPath $prefix -Recurse -Force -ErrorAction SilentlyContinue
    $bin = Join-Path $prefix 'bin'; New-Item -ItemType Directory -Force -Path $bin | Out-Null
    $updates = Join-Path $prefix 'updates'; New-Item -ItemType Directory -Force -Path $updates | Out-Null
    Set-Content -LiteralPath (Join-Path $bin 'sot.exe') -Value 'OLD-BINARY' -NoNewline
    Set-Content -LiteralPath (Join-Path $bin 'sotd.exe') -Value 'OLD-DAEMON' -NoNewline

    # install.json (schema 1) describing the CURRENT install.
    $ij = @"
{
  "schema": 1,
  "daemon": true,
  "frontend": true,
  "prefix": "$($prefix -replace '\\','\\')",
  "config": "C:\\cfg",
  "service": "none",
  "version": "$($curTag -replace '^v','')",
  "tag": "$curTag",
  "commit": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "installed_at": "2026-01-01T00:00:00Z",
  "future_field": "must-survive-the-rewrite"
}
"@
    [System.IO.File]::WriteAllText((Join-Path $prefix 'install.json'), $ij, (New-Object System.Text.UTF8Encoding($false)))

    # A real git worktree for the prepared checkout (the applier verifies
    # HEAD == pinned commit and that it is clean).
    $checkout = Join-Path $prefix "repo\versions\$newTag"
    New-Item -ItemType Directory -Force -Path $checkout | Out-Null
    Push-Location $checkout
    git init -q 2>$null | Out-Null
    git config user.email t@t 2>$null; git config user.name t 2>$null
    Set-Content -LiteralPath (Join-Path $checkout 'f.txt') -Value 'x'
    # A launch-sot.ps1 stand-in carrying the tag in its own text -- docs/history/adr/
    # 0030-versioning-release-and-auto-update.md's 2026-09-17 amendment:
    # repo\current\scripts\launch-sot.ps1 must be THIS tag's file after a
    # flip, not the previous one (that is the whole point of pointing the
    # shortcut at repo\current instead of the clone). See the check in
    # section 2 below.
    New-Item -ItemType Directory -Force -Path (Join-Path $checkout 'scripts') | Out-Null
    Set-Content -LiteralPath (Join-Path $checkout 'scripts\launch-sot.ps1') -Value "# launch-sot.ps1 stand-in for $newTag"
    git add -A 2>$null | Out-Null
    git commit -qm init 2>$null | Out-Null
    $commit = (git rev-parse HEAD).Trim()
    Pop-Location

    # Staged release tree: <tag>-<target>/<top>/sot.exe + manifest + digests.
    $ready = Join-Path $updates "$newTag-$TARGET"
    $top = "sot-$($newTag -replace '^v','')-$TARGET"
    $staged = Join-Path $ready $top
    New-Item -ItemType Directory -Force -Path $staged | Out-Null
    Set-Content -LiteralPath (Join-Path $staged 'sot.exe') -Value 'NEW-BINARY' -NoNewline
    Set-Content -LiteralPath (Join-Path $staged 'sotd.exe') -Value 'NEW-DAEMON' -NoNewline
    Set-Content -LiteralPath (Join-Path $ready 'manifest.json') -Value '{"schema":1}'
    $asset = "$top.zip"
    Set-Content -LiteralPath (Join-Path $ready $asset) -Value 'ARCHIVE-BYTES' -NoNewline
    $assetSha = (Get-FileHash -LiteralPath (Join-Path $ready $asset) -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($CorruptDigest) { $assetSha = ('0' * 64) }
    # files.sha256 over the two staged binaries, relative to $ready.
    $lines = @()
    foreach ($rel in @("$top/sot.exe", "$top/sotd.exe")) {
        $h = (Get-FileHash -LiteralPath (Join-Path $ready ($rel -replace '/','\')) -Algorithm SHA256).Hash.ToLowerInvariant()
        $lines += "$h  $rel"
    }
    Set-Content -LiteralPath (Join-Path $ready 'files.sha256') -Value $lines

    # The record every Rust writer makes of its prepare before it arms (rust/updater/src/prepare.rs); the installed
    # sotd refuses a pointer whose stage has none. A Windows box with no Julia prepares without the environments (its
    # launcher instantiates them at the first start), so this record says so, and an install that runs a daemon still
    # takes it.
    $prepared = @"
{
  "schema": 1,
  "repo": "kalidke/ship-of-tools",
  "tag": "$newTag",
  "version": "$($newTag -replace '^v','')",
  "target": "$TARGET",
  "asset": "$asset",
  "asset_sha256": "$assetSha",
  "checkout": "$($checkout -replace '\\','\\')",
  "commit": "$commit",
  "julia_instantiated": false,
  "mathjax_deps": false,
  "prepared_at": 1
}
"@
    [System.IO.File]::WriteAllText((Join-Path $ready 'prepared.json'), $prepared, (New-Object System.Text.UTF8Encoding($false)))

    $ptr = @"
{
  "tag": "$newTag",
  "target": "$TARGET",
  "checkout": "$($checkout -replace '\\','\\')",
  "commit": "$commit",
  "asset": "$asset",
  "asset_sha256": "$assetSha"
}
"@
    [System.IO.File]::WriteAllText((Join-Path $updates "pending-$TARGET.json"), $ptr, (New-Object System.Text.UTF8Encoding($false)))
    return @{ prefix = $prefix; checkout = $checkout; commit = $commit; ready = $ready; updates = $updates; bin = $bin }
}

Write-Host "`n=== 1. no pending pointer: clean no-op ===" -ForegroundColor Cyan
$p1 = Join-Path $root 'p1'
$f1 = New-Fixture $p1 'v0.5.0' 'v0.6.0'
Remove-Item -LiteralPath (Join-Path $f1.updates 'pending-windows-x86_64.json') -Force
& $apply -Prefix $p1 6>&1 2>&1 | Out-Null
Check 'exit code 0' ($LASTEXITCODE -eq 0) "got $LASTEXITCODE"
Check 'binary untouched' ((Get-Content (Join-Path $f1.bin 'sot.exe') -Raw) -eq 'OLD-BINARY') 'binary changed'
Check 'lock released' (-not (Test-Path (Join-Path $f1.updates '.lock'))) 'lock dir left behind'

Write-Host "`n=== 2. valid pending: applies ===" -ForegroundColor Cyan
$p2 = Join-Path $root 'p2'
$f2 = New-Fixture $p2 'v0.5.0' 'v0.6.0'
$out2 = & $apply -Prefix $p2 6>&1 2>&1
Write-Host ($out2 | ForEach-Object { "    $_" }) -ForegroundColor DarkGray
Check 'sot.exe swapped'  ((Get-Content (Join-Path $f2.bin 'sot.exe') -Raw) -eq 'NEW-BINARY') 'not swapped'
Check 'sotd.exe swapped' ((Get-Content (Join-Path $f2.bin 'sotd.exe') -Raw) -eq 'NEW-DAEMON') 'not swapped'
Check '.prev kept' ((Test-Path (Join-Path $f2.bin 'sot.exe.prev')) -and (Get-Content (Join-Path $f2.bin 'sot.exe.prev') -Raw) -eq 'OLD-BINARY') 'no .prev'
Check 'pointer cleared' (-not (Test-Path (Join-Path $f2.updates 'pending-windows-x86_64.json'))) 'pointer still there'
Check 'just-applied marker' (Test-Path (Join-Path $f2.updates 'just-applied-windows-x86_64')) 'no marker'
Check 'last-good recorded' (Test-Path (Join-Path $f2.updates 'last-good-windows-x86_64.json')) 'no last-good'
$ij2 = Get-Content (Join-Path $p2 'install.json') -Raw
Check 'install.json tag rewritten' ($ij2 -match '"tag":\s*"v0\.6\.0"') 'tag not updated'
Check 'install.json version rewritten' ($ij2 -match '"version":\s*"0\.6\.0"') 'version not updated'
Check 'unknown field preserved' ($ij2 -match 'must-survive-the-rewrite') 'additive field lost'
$jt = @((Get-Item (Join-Path $p2 'repo\current') -Force).Target)
Check 'repo\current junction' ([bool]($jt.Count -gt 0 -and $jt[0])) 'junction missing'
# The flipped launcher is the NEW tag's own file (docs/history/adr/0030's 2026-09-17
# amendment: a shortcut aimed at repo\current must pick up scripts on the
# same transaction as binaries and resources, not lag a launch behind).
Check 'repo\current\scripts\launch-sot.ps1 is the new tags file' `
    ((Get-Content (Join-Path $p2 'repo\current\scripts\launch-sot.ps1') -Raw) -match [regex]::Escape('v0.6.0')) `
    'flipped launcher does not name the new tag'
# install.json stays BOM-less: a BOM made the manifest unreadable to the updater once and the frontend silently stopped
# checking for updates after the FIRST successful apply (the reader now strips one, and no writer here emits one).
# Set-Content -Encoding utf8 on 5.1 emits one; WriteAllText does not.
$b2 = [System.IO.File]::ReadAllBytes((Join-Path $p2 'install.json'))
Check 'install.json has no BOM after apply' `
    (-not ($b2[0] -eq 0xEF -and $b2[1] -eq 0xBB -and $b2[2] -eq 0xBF)) 'BOM written'
$lgb = [System.IO.File]::ReadAllBytes((Join-Path $f2.updates 'last-good-windows-x86_64.json'))
Check 'last-good has no BOM' `
    (-not ($lgb[0] -eq 0xEF -and $lgb[1] -eq 0xBB -and $lgb[2] -eq 0xBF)) 'BOM written'
Check 'lock released' (-not (Test-Path (Join-Path $f2.updates '.lock'))) 'lock dir left behind'

Write-Host "`n=== 2b. the record is replaced by a rename: a handle opened before the apply still reads the old bytes ===" -ForegroundColor Cyan
$p2b = Join-Path $root 'p2b'
$f2b = New-Fixture $p2b 'v0.5.0' 'v0.6.0'
$file2b = Join-Path $p2b 'install.json'
$old2b = [System.IO.File]::ReadAllText($file2b)
$held2b = [System.IO.File]::Open($file2b, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, ([System.IO.FileShare]'ReadWrite,Delete'))
$still2b = ''
try {
    $out2b = & $apply -Prefix $p2b 6>&1 2>&1
    $held2b.Position = 0
    $still2b = (New-Object System.IO.StreamReader($held2b)).ReadToEnd()
} finally { $held2b.Dispose() }
Check 'the apply rewrote install.json for the new tag' ((Get-Content $file2b -Raw) -match '"tag":\s*"v0\.6\.0"') 'not rewritten'
Check 'the handle opened before the apply reads the old record (an in-place write would show the new one)' ($still2b -ceq $old2b) $still2b
Check 'no temp file is left beside install.json' (@(Get-ChildItem -LiteralPath $p2b -Filter 'install.json*' | Where-Object { $_.Name -ne 'install.json' }).Count -eq 0) 'a .new file remains'

Write-Host "`n=== 3. corrupt archive digest: drops pointer + stage, no mutation ===" -ForegroundColor Cyan
$p3 = Join-Path $root 'p3'
$f3 = New-Fixture $p3 'v0.5.0' 'v0.6.0' -CorruptDigest
$out3 = & $apply -Prefix $p3 6>&1 2>&1
Write-Host ($out3 | ForEach-Object { "    $_" }) -ForegroundColor DarkGray
Check 'binary NOT swapped' ((Get-Content (Join-Path $f3.bin 'sot.exe') -Raw) -eq 'OLD-BINARY') 'mutated on a bad stage'
Check 'pointer dropped' (-not (Test-Path (Join-Path $f3.updates 'pending-windows-x86_64.json'))) 'pointer kept'
Check 'damaged stage removed' (-not (Test-Path $f3.ready)) 'stage kept'
Check 'no marker armed' (-not (Test-Path (Join-Path $f3.updates 'just-applied-windows-x86_64'))) 'marker armed on failure'

Write-Host "`n=== 4. rollback after apply ===" -ForegroundColor Cyan
$p4 = Join-Path $root 'p4'
$f4 = New-Fixture $p4 'v0.5.0' 'v0.6.0'
# Give last-good a real directory to point at (the pre-apply checkout).
$oldCheckout = Join-Path $p4 'repo\versions\v0.5.0'
New-Item -ItemType Directory -Force -Path $oldCheckout | Out-Null
New-Item -ItemType Junction -Path (Join-Path $p4 'repo\current') -Target $oldCheckout | Out-Null
& $apply -Prefix $p4 6>&1 2>&1 | Out-Null
$appliedOk = (Get-Content (Join-Path $f4.bin 'sot.exe') -Raw) -eq 'NEW-BINARY'
Check 'applied first' $appliedOk 'apply did not happen'
$out4 = & $apply -Prefix $p4 -Rollback 6>&1 2>&1
Write-Host ($out4 | ForEach-Object { "    $_" }) -ForegroundColor DarkGray
Check 'binary restored' ((Get-Content (Join-Path $f4.bin 'sot.exe') -Raw) -eq 'OLD-BINARY') 'not restored'
$ij4 = Get-Content (Join-Path $p4 'install.json') -Raw
Check 'install.json rolled back' ($ij4 -match '"tag":\s*"v0\.5\.0"') 'tag not rolled back'
Check 'bad marker written' (Test-Path (Join-Path $f4.updates 'bad-v0.6.0-windows-x86_64')) 'no bad marker'
$b4 = [System.IO.File]::ReadAllBytes((Join-Path $p4 'install.json'))
Check 'install.json has no BOM after rollback' `
    (-not ($b4[0] -eq 0xEF -and $b4[1] -eq 0xBB -and $b4[2] -eq 0xBF)) 'BOM written on the rollback path'
Check 'marker cleared' (-not (Test-Path (Join-Path $f4.updates 'just-applied-windows-x86_64'))) 'marker still armed'

Write-Host "`n=== 5. already at tag, binaries match the stage: clears stale pointer ===" -ForegroundColor Cyan
$p5 = Join-Path $root 'p5'
$f5 = New-Fixture $p5 'v0.6.0' 'v0.6.0'
# The installed binaries ARE the staged ones: nothing to do but drop the pointer.
Set-Content -LiteralPath (Join-Path $f5.bin 'sot.exe') -Value 'NEW-BINARY' -NoNewline
Set-Content -LiteralPath (Join-Path $f5.bin 'sotd.exe') -Value 'NEW-DAEMON' -NoNewline
& $apply -Prefix $p5 6>&1 2>&1 | Out-Null
Check 'stale pointer cleared' (-not (Test-Path (Join-Path $f5.updates 'pending-windows-x86_64.json'))) 'pointer kept'
Check 'binary untouched' ((Get-Content (Join-Path $f5.bin 'sot.exe') -Raw) -eq 'NEW-BINARY') 'mutated'
Check 'no marker armed' (-not (Test-Path (Join-Path $f5.updates 'just-applied-windows-x86_64'))) 'marker armed on a no-op'

Write-Host "`n=== 5b. manifest at tag but a binary differs: installs anyway ===" -ForegroundColor Cyan
# The pre-fix apply flipped install.json after a failed binary swap; a
# re-armed pointer for that tag must install, not be dropped as 'already at'.
$p5b = Join-Path $root 'p5b'
$f5b = New-Fixture $p5b 'v0.6.0' 'v0.6.0'
& $apply -Prefix $p5b 6>&1 2>&1 | Out-Null
Check 'exit code 0' ($LASTEXITCODE -eq 0) "got $LASTEXITCODE"
Check 'binary installed' ((Get-Content (Join-Path $f5b.bin 'sot.exe') -Raw) -eq 'NEW-BINARY') 'left the old binary'
Check 'daemon installed' ((Get-Content (Join-Path $f5b.bin 'sotd.exe') -Raw) -eq 'NEW-DAEMON') 'left the old daemon'
Check 'pointer consumed' (-not (Test-Path (Join-Path $f5b.updates 'pending-windows-x86_64.json'))) 'pointer kept'
Check 'marker armed' (Test-Path (Join-Path $f5b.updates 'just-applied-windows-x86_64')) 'no marker'

Write-Host "`n=== 6. wrong-target pointer is refused ===" -ForegroundColor Cyan
$p6 = Join-Path $root 'p6'
$f6 = New-Fixture $p6 'v0.5.0' 'v0.6.0'
$pp = Join-Path $f6.updates 'pending-windows-x86_64.json'
(Get-Content $pp -Raw) -replace '"windows-x86_64"', '"linux-x86_64"' | Set-Content -LiteralPath $pp -NoNewline
& $apply -Prefix $p6 6>&1 2>&1 | Out-Null
Check 'binary untouched' ((Get-Content (Join-Path $f6.bin 'sot.exe') -Raw) -eq 'OLD-BINARY') 'applied a foreign-target update'
Check 'pointer dropped' (-not (Test-Path $pp)) 'pointer kept'

Write-Host "`n=== 7. staging lock held: skips ===" -ForegroundColor Cyan
$p7 = Join-Path $root 'p7'
$f7 = New-Fixture $p7 'v0.5.0' 'v0.6.0'
New-Item -ItemType Directory -Force -Path (Join-Path $f7.updates '.lock') | Out-Null
$out7 = & $apply -Prefix $p7 6>&1 2>&1
Check 'skipped under lock' ((Get-Content (Join-Path $f7.bin 'sot.exe') -Raw) -eq 'OLD-BINARY') 'applied while locked'
Check 'said so' (($out7 -join ' ') -match 'lock held') "log was: $out7"

Write-Host "`n=== 4b. rollback on a FIRST install (no repo\current junction) ===" -ForegroundColor Cyan
# The commonest real layout, and the one test 4 masked by pre-creating a
# junction: install-shortcut.ps1 does NOT create repo\current, so the apply
# records an empty `checkout` in last-good. Rollback must still restore the
# binaries -- that is the part that rescues a crash-looping machine. This
# previously bailed before touching them and left the bad build in place.
$p4b = Join-Path $root 'p4b'
$f4b = New-Fixture $p4b 'v0.5.0' 'v0.6.0'
& $apply -Prefix $p4b 6>&1 2>&1 | Out-Null
Check 'first-install: applied' ((Get-Content (Join-Path $f4b.bin 'sot.exe') -Raw) -eq 'NEW-BINARY') 'apply did not happen'
$lg4b = Get-Content (Join-Path $f4b.updates 'last-good-windows-x86_64.json') -Raw
Check 'first-install: last-good has empty checkout' ($lg4b -match '"checkout":\s*""') "checkout was: $lg4b"
$out4b = & $apply -Prefix $p4b -Rollback 6>&1 2>&1
Write-Host ($out4b | ForEach-Object { "    $_" }) -ForegroundColor DarkGray
Check 'first-install: binary ROLLED BACK' ((Get-Content (Join-Path $f4b.bin 'sot.exe') -Raw) -eq 'OLD-BINARY') 'left on the crash-looping build'
Check 'first-install: sotd rolled back' ((Get-Content (Join-Path $f4b.bin 'sotd.exe') -Raw) -eq 'OLD-DAEMON') 'not restored'
Check 'first-install: bad marker written' (Test-Path (Join-Path $f4b.updates 'bad-v0.6.0-windows-x86_64')) 'no bad marker'
$ij4b = Get-Content (Join-Path $p4b 'install.json') -Raw
Check 'first-install: install.json rolled back' ($ij4b -match '"tag":\s*"v0\.5\.0"') 'tag not rolled back'

Write-Host "`n=== 8. prefix given as an 8.3 short path still applies ===" -ForegroundColor Cyan
# Regression: the post-flip check used to compare the junction target to the
# wanted checkout as raw strings. Windows reports the same directory under both
# the short (PROGRA~1) and long spelling, so a correct junction read as "did not
# flip" and the applier restored instead of completing -- i.e. that machine
# could never accept an update. The CI runner hit it for real: its TEMP is
# C:\Users\RUNNER~1\... while the junction's Target expands to ...\runneradmin\...
$longName = Join-Path $root 'a-deliberately-long-directory-name-for-8dot3'
New-Item -ItemType Directory -Force -Path $longName | Out-Null
$short = $longName
try {
    $fso = New-Object -ComObject Scripting.FileSystemObject
    $short = $fso.GetFolder($longName).ShortPath
} catch {}
if ($short -eq $longName -or $short -notmatch '~') {
    Write-Host "  SKIP  8.3 short names unavailable on this volume" -ForegroundColor Yellow
} else {
    Write-Host "  using short prefix: $short" -ForegroundColor DarkGray
    $p8 = Join-Path $short 'p8'
    $f8 = New-Fixture $p8 'v0.5.0' 'v0.6.0'
    $out8 = & $apply -Prefix $p8 6>&1 2>&1
    Write-Host ($out8 | ForEach-Object { "    $_" }) -ForegroundColor DarkGray
    Check '8.3 prefix: binary swapped' ((Get-Content (Join-Path $f8.bin 'sot.exe') -Raw) -eq 'NEW-BINARY') 'did not apply through a short path'
    Check '8.3 prefix: pointer cleared' (-not (Test-Path (Join-Path $f8.updates 'pending-windows-x86_64.json'))) 'pointer kept'
    Check '8.3 prefix: marker armed' (Test-Path (Join-Path $f8.updates 'just-applied-windows-x86_64')) 'no marker'
}

Write-Host "`n=== 9. a pointer that no longer fits the install is refused (the installed sotd answers) ===" -ForegroundColor Cyan
# The fixture's sotd.exe is text, not a program: cases 1-8 already show an unrunnable sotd leaves today's checks in
# charge (the pointer applies). The question itself needs a real sotd.exe that has the `update pointer` verb:
# this tree's build of it (rust\target\debug, else release), or the one SOT_TEST_SOTD_EXE names; none built, none run.
$realSotd = $env:SOT_TEST_SOTD_EXE
if (-not $realSotd) { $realSotd = Join-Path $repo 'rust\target\debug\sotd.exe' }
if (-not (Test-Path -LiteralPath $realSotd)) { $realSotd = Join-Path $repo 'rust\target\release\sotd.exe' }
if (-not (Test-Path -LiteralPath $realSotd)) {
    Write-Host "  SKIP  no sotd.exe built (cargo build -p sot-backend) and SOT_TEST_SOTD_EXE names none" -ForegroundColor Yellow
} else {
    # The fixture's pointer is the applier's view of the file (tag, target, checkout, commit, asset, asset_sha256). The
    # sotd that answers reads it as the Rust arm wrote it, which also carries schema, repo, version and armed_at; a
    # pointer without them is unreadable to it, and an unreadable pointer is left to the applier's own checks.
    function Add-RustFields([string]$pointerPath, [string]$version, [string]$overVersion, [string]$overCommit) {
        $extra = "  `"schema`": 1,`n  `"repo`": `"kalidke/ship-of-tools`",`n  `"version`": `"$version`",`n  `"armed_at`": 1,`n"
        if ($overVersion) { $extra += "  `"armed_over_version`": `"$overVersion`",`n  `"armed_over_commit`": `"$overCommit`",`n" }
        $text = (Get-Content -LiteralPath $pointerPath -Raw) -replace '(?m)^  "tag"', ($extra + '  "tag"')
        [System.IO.File]::WriteAllText($pointerPath, $text, (New-Object System.Text.UTF8Encoding($false)))
    }
    function Get-SotdExit([string]$sotd, [string]$prefix) {
        & $sotd update pointer --prefix $prefix --target windows-x86_64 2>&1 | Out-Null
        return $LASTEXITCODE
    }
    # Installed v0.7.0, pointer v0.6.0 with no record (armed by a daemon older than the record): below the install.
    $p9 = Join-Path $root 'p9'
    $f9 = New-Fixture $p9 'v0.7.0' 'v0.6.0'
    Copy-Item -LiteralPath $realSotd -Destination (Join-Path $f9.bin 'sotd.exe') -Force
    Add-RustFields (Join-Path $f9.updates 'pending-windows-x86_64.json') '0.6.0' $null $null
    Check 'below the install: the installed sotd refuses the pointer itself (exit 3)' ((Get-SotdExit (Join-Path $f9.bin 'sotd.exe') $p9) -eq 3) 'the sotd did not answer 3: the pointer or install.json is unreadable to it'
    $out9 = & $apply -Prefix $p9 6>&1 2>&1
    Write-Host ($out9 | ForEach-Object { "    $_" }) -ForegroundColor DarkGray
    Check 'below the install: binary untouched' ((Get-Content (Join-Path $f9.bin 'sot.exe') -Raw) -eq 'OLD-BINARY') 'downgraded'
    Check 'below the install: install.json untouched' ((Get-Content (Join-Path $p9 'install.json') -Raw) -match '"tag":\s*"v0\.7\.0"') 'install.json moved'
    Check 'below the install: pointer dropped' (-not (Test-Path (Join-Path $f9.updates 'pending-windows-x86_64.json'))) 'pointer kept'
    Check 'below the install: said why' (($out9 -join ' ') -match 'is not above the installed') "log was: $out9"

    # A record over another install: armed over v0.4.0, the install is v0.5.0.
    $p9b = Join-Path $root 'p9b'
    $f9b = New-Fixture $p9b 'v0.5.0' 'v0.6.0'
    Copy-Item -LiteralPath $realSotd -Destination (Join-Path $f9b.bin 'sotd.exe') -Force
    $pp9b = Join-Path $f9b.updates 'pending-windows-x86_64.json'
    Add-RustFields $pp9b '0.6.0' '0.4.0' 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
    Check 'armed over another install: the installed sotd refuses the pointer itself (exit 3)' ((Get-SotdExit (Join-Path $f9b.bin 'sotd.exe') $p9b) -eq 3) 'the sotd did not answer 3'
    $out9b = & $apply -Prefix $p9b 6>&1 2>&1
    Check 'armed over another install: said why' (($out9b -join ' ') -match 'armed over 0\.4\.0') "log was: $out9b"
    Check 'armed over another install: binary untouched' ((Get-Content (Join-Path $f9b.bin 'sot.exe') -Raw) -eq 'OLD-BINARY') 'applied'
    Check 'armed over another install: pointer dropped' (-not (Test-Path $pp9b)) 'pointer kept'

    # A pointer the sotd cannot read (the fixture's own shape: every field the applier reads, none of schema, repo and
    # version) is dropped, not applied: the applier must not guess at a file the daemon's reader refuses.
    $p9d = Join-Path $root 'p9d'
    $f9d = New-Fixture $p9d 'v0.5.0' 'v0.6.0'
    Copy-Item -LiteralPath $realSotd -Destination (Join-Path $f9d.bin 'sotd.exe') -Force
    Check 'unreadable pointer: the installed sotd refuses it itself (exit 3)' ((Get-SotdExit (Join-Path $f9d.bin 'sotd.exe') $p9d) -eq 3) 'the sotd did not answer 3'
    $out9d = & $apply -Prefix $p9d 6>&1 2>&1
    Check 'unreadable pointer: said so' (($out9d -join ' ') -match 'unreadable pointer') "log was: $out9d"
    Check 'unreadable pointer: binary untouched' ((Get-Content (Join-Path $f9d.bin 'sot.exe') -Raw) -eq 'OLD-BINARY') 'applied'
    Check 'unreadable pointer: pointer dropped' (-not (Test-Path (Join-Path $f9d.updates 'pending-windows-x86_64.json'))) 'pointer kept'

    # A pointer above the install, with no record of the install it was armed over, onto a stage whose prepare left out
    # the Julia environments: applies.
    $p9c = Join-Path $root 'p9c'
    $f9c = New-Fixture $p9c 'v0.5.0' 'v0.6.0'
    Copy-Item -LiteralPath $realSotd -Destination (Join-Path $f9c.bin 'sotd.exe') -Force
    Add-RustFields (Join-Path $f9c.updates 'pending-windows-x86_64.json') '0.6.0' $null $null
    Check 'above the install: the installed sotd lets the pointer through (exit 0)' ((Get-SotdExit (Join-Path $f9c.bin 'sotd.exe') $p9c) -eq 0) 'the sotd did not answer 0'
    & $apply -Prefix $p9c 6>&1 2>&1 | Out-Null
    Check 'above the install: applied' ((Get-Content (Join-Path $f9c.bin 'sot.exe') -Raw) -eq 'NEW-BINARY') 'not applied'

    # The same pointer over a stage with no record of a prepare: no Rust writer arms one, so the sotd refuses it.
    $p9g = Join-Path $root 'p9g'
    $f9g = New-Fixture $p9g 'v0.5.0' 'v0.6.0'
    Copy-Item -LiteralPath $realSotd -Destination (Join-Path $f9g.bin 'sotd.exe') -Force
    Add-RustFields (Join-Path $f9g.updates 'pending-windows-x86_64.json') '0.6.0' $null $null
    Remove-Item -LiteralPath (Join-Path $f9g.ready 'prepared.json')
    Check 'no record of a prepare: the installed sotd refuses the pointer itself (exit 3)' ((Get-SotdExit (Join-Path $f9g.bin 'sotd.exe') $p9g) -eq 3) 'the sotd did not answer 3'
    $out9g = & $apply -Prefix $p9g 6>&1 2>&1
    Check 'no record of a prepare: said why' (($out9g -join ' ') -match 'no record of a prepare') "log was: $out9g"
    Check 'no record of a prepare: binary untouched' ((Get-Content (Join-Path $f9g.bin 'sot.exe') -Raw) -eq 'OLD-BINARY') 'applied'
    Check 'no record of a prepare: pointer dropped' (-not (Test-Path (Join-Path $f9g.updates 'pending-windows-x86_64.json'))) 'pointer kept'

    # -DropOnly: the caller's own question refused the pointer and left the daemon running, so the applier drops one that
    # still does not fit and applies nothing, and a pointer that fits (armed in between) waits for the next start.
    $p9e = Join-Path $root 'p9e'
    $f9e = New-Fixture $p9e 'v0.7.0' 'v0.6.0'
    Copy-Item -LiteralPath $realSotd -Destination (Join-Path $f9e.bin 'sotd.exe') -Force
    Add-RustFields (Join-Path $f9e.updates 'pending-windows-x86_64.json') '0.6.0' $null $null
    & $apply -Prefix $p9e -DropOnly 6>&1 2>&1 | Out-Null
    Check 'drop-only, below the install: pointer dropped' (-not (Test-Path (Join-Path $f9e.updates 'pending-windows-x86_64.json'))) 'pointer kept'
    Check 'drop-only, below the install: binary untouched' ((Get-Content (Join-Path $f9e.bin 'sot.exe') -Raw) -eq 'OLD-BINARY') 'applied'
    $p9f = Join-Path $root 'p9f'
    $f9f = New-Fixture $p9f 'v0.5.0' 'v0.6.0'
    Copy-Item -LiteralPath $realSotd -Destination (Join-Path $f9f.bin 'sotd.exe') -Force
    Add-RustFields (Join-Path $f9f.updates 'pending-windows-x86_64.json') '0.6.0' $null $null
    & $apply -Prefix $p9f -DropOnly 6>&1 2>&1 | Out-Null
    Check 'drop-only, a pointer that fits: kept for the next start' (Test-Path (Join-Path $f9f.updates 'pending-windows-x86_64.json')) 'pointer gone'
    Check 'drop-only, a pointer that fits: binary untouched' ((Get-Content (Join-Path $f9f.bin 'sot.exe') -Raw) -eq 'OLD-BINARY') 'applied'

    # A rollback to a program that cannot reach the REPL hosts the installed sotd started ends them first, with the
    # installed sotd's `repl-host end-all`: a stand-in sotd.exe.prev that answers no lane (the fixture's text) has them
    # ended; one that names the same lane (this tree's sotd) leaves them. The scratch profile holds no REPL folder, so
    # the end-all ends nothing here.
    foreach ($c in @(@('p9h', $null, $true), @('p9i', $realSotd, $false))) {
        $p9r = Join-Path $root $c[0]
        $f9r = New-Fixture $p9r 'v0.5.0' 'v0.6.0'
        & $apply -Prefix $p9r 6>&1 2>&1 | Out-Null
        Copy-Item -LiteralPath $realSotd -Destination (Join-Path $f9r.bin 'sotd.exe') -Force
        if ($c[1]) { Copy-Item -LiteralPath $c[1] -Destination (Join-Path $f9r.bin 'sotd.exe.prev') -Force }
        $out9r = (& $apply -Prefix $p9r -Rollback 6>&1 2>&1) -join ' '
        $what9r = if ($c[2]) { 'a .prev that answers no lane: the REPL hosts are ended first' } else { 'a .prev of the same lane: no REPL host is ended' }
        Check "rollback, $what9r" (($out9r -match 'ending the REPL hosts first') -eq $c[2]) "log was: $out9r"
        $same9r = (Get-FileHash (Join-Path $f9r.bin 'sotd.exe')).Hash -eq (Get-FileHash (Join-Path $f9r.bin 'sotd.exe.prev')).Hash
        Check "rollback ($($c[0])): sotd.exe restored from .prev" $same9r 'not restored'
    }
}

Write-Host "`n=== 10. the hand-off's loop guard does not outlive the staged run ===" -ForegroundColor Cyan
# sot-apply.ps1 runs in-process in the resident supervisor (Invoke-PendingApply, the rollback), so a guard variable left
# set by the first hand-off would skip every later one. A stand-in staged script records what it saw and consumes nothing.
$p10 = Join-Path $root 'p10'
$f10 = New-Fixture $p10 'v0.5.0' 'v0.6.0'
$calls10 = Join-Path $root 'calls10.txt'
$ptr10 = Get-Content -LiteralPath (Join-Path $f10.updates 'pending-windows-x86_64.json') -Raw | ConvertFrom-Json
$stage10 = Join-Path ([string]$ptr10.checkout) 'scripts\sot-apply.ps1'
New-Item -ItemType Directory -Force -Path (Split-Path $stage10) | Out-Null
Set-Content -LiteralPath $stage10 -Value "Add-Content -LiteralPath '$calls10' -Value ('guard=' + `$env:SOT_APPLY_REEXECED); exit 0"
Remove-Item -LiteralPath $calls10 -Force -ErrorAction SilentlyContinue
& $apply -Prefix $p10 6>&1 2>&1 | Out-Null
Check 'the guard is gone after the first hand-off' (-not $env:SOT_APPLY_REEXECED) "SOT_APPLY_REEXECED is '$($env:SOT_APPLY_REEXECED)'"
& $apply -Prefix $p10 6>&1 2>&1 | Out-Null
$got10 = if (Test-Path -LiteralPath $calls10) { (@(Get-Content -LiteralPath $calls10) -join ' ') } else { '' }
Check 'the second apply in the same process hands off too, and the staged copy saw the guard each time' ($got10 -ceq 'guard=1 guard=1') "calls: '$got10'"

# Set-JsonField splices a version, tag or commit into install.json's text: any value lands literally, whatever `$`, `\`,
# `&` or `|` it holds (a .NET replacement string reads `$1` and `$&`).
$parsed = [System.Management.Automation.Language.Parser]::ParseFile($apply, [ref]$null, [ref]$null)
$fn = $parsed.FindAll({ param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -eq 'Set-JsonField' }, $true)[0]
. ([scriptblock]::Create($fn.Extent.Text))
$odd = 'v1.0-$1$&${1}\x|y&z"q'
$out11 = Set-JsonField "{`n  `"tag`": `"v0.5.0`",`n  `"commit`": `"abc`"`n}" 'tag' $odd
$tag11 = ''
try { $tag11 = [string](ConvertFrom-Json $out11).tag } catch {}
Check 'Set-JsonField writes a value holding $, backslash, ampersand and bar byte for byte' ($tag11 -ceq $odd) "got '$tag11' from: $out11"

Write-Host "`n================ $pass passed, $fail failed ================" -ForegroundColor $(if ($fail) { 'Red' } else { 'Green' })
Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue
if ($fail) { exit 1 }
exit 0
