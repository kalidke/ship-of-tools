# test-topology-plan.ps1 -- regression harness for scripts/sot-hosts.ps1's
# Get-SotTopologyPlan (topology plan, lane D: `sotd topology plan --self
# <host>` is the one parser now; this reads its plain-line stdout).
#
# Section 0 syntax-parses every .ps1 this unit touches, same convention as
# test-local-daemon.ps1's own Section 0 (this repo's CI has no
# PSScriptAnalyzer -- only the ParseFile gate in .github/workflows/rust.yml,
# which globs scripts/*.ps1 WITHOUT -Recurse and so never reaches
# scripts/tests/*.ps1).
#
# Sections 1+ exercise Get-SotTopologyPlan against a FAKE `sotd` -- a
# batch stub that echoes fixed lines, so this is pure text processing, no
# real sotd binary, no ssh, no network. rust/topology/src/lib.rs's
# `plan` doc comment is the contract this stub imitates; a reviewer may
# still adjust that format, so this parses it in ONE function
# (Get-SotTopologyPlan) and nowhere else.
#
# ASCII ONLY (see the same note in sot-hosts.ps1 / launch-sot.ps1).
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\tests\test-topology-plan.ps1

# Runs in a scratch profile of its own and never in the caller's (scratch-guard.ps1 says how); Stop, so a missing guard
# file ends the suite rather than letting it run.
$ErrorActionPreference = 'Stop'
$sotSuite = $PSCommandPath; $sotSuiteArgs = $PSBoundParameters
. (Join-Path $PSScriptRoot 'scratch-guard.ps1')
if ($null -ne $sotScratchExit) { exit $sotScratchExit }
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$script = Join-Path $repo 'scripts\sot-hosts.ps1'
$root = Join-Path $env:TEMP ("sot-tunnel-plan-test-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Force -Path $root | Out-Null
$pass = 0; $fail = 0

function Check([string]$name, [bool]$ok, [string]$detail) {
    if ($ok) { $script:pass++; Write-Host "  PASS  $name" -ForegroundColor Green }
    else { $script:fail++; Write-Host "  FAIL  $name -- $detail" -ForegroundColor Red }
}

# A fake sotd: a .cmd stub that just echoes fixed lines, so Get-SotTopologyPlan
# is exercised end-to-end (it really does `& $SotdPath topology plan ...`)
# without a real Rust binary. `%*` swallows `topology plan [--self <host>]`
# unread -- the stub always answers the same fixture, which is all a pure
# parser test needs.
function New-FakeSotd([string]$name, [string[]]$lines) {
    $path = Join-Path $root "$name.cmd"
    $body = "@echo off`r`n" + (($lines | ForEach-Object { "echo $_" }) -join "`r`n") + "`r`n"
    Set-Content -LiteralPath $path -Value $body -Encoding ascii
    return $path
}

try {
    Write-Host "`n=== 0. syntax parse of every .ps1 this unit touches ===" -ForegroundColor Cyan
    foreach ($f in @(
            (Join-Path $repo 'scripts\sot-hosts.ps1'),
            (Join-Path $repo 'scripts\launch-sot.ps1'),
            (Join-Path $repo 'scripts\shutdown-sot.ps1'),
            (Join-Path $repo 'scripts\tests\test-topology-plan.ps1')
        )) {
        $errs = $null
        [void][System.Management.Automation.Language.Parser]::ParseFile($f, [ref]$null, [ref]$errs)
        $detail = ($errs | ForEach-Object { "$($_.Extent.StartLineNumber): $($_.Message)" }) -join '; '
        Check "parses: $(Split-Path $f -Leaf)" ($errs.Count -eq 0) $detail
    }

    . $script

    Write-Host "`n=== 1. a well-formed plan ===" -ForegroundColor Cyan
    $goodSotd = New-FakeSotd 'good' @(
        'self myserver',
        'hub hub-box',
        'relay-endpoint tcp:127.0.0.1:18743',
        'dial hub-box tcp:127.0.0.1:18743',
        'dial otherbox tcp:127.0.0.1:18744'
    )
    $plan = Get-SotTopologyPlan -SotdPath $goodSotd -SelfHost myserver
    Check 'no error' (-not $plan.Error) "got: $($plan.Error)"
    Check 'self parsed' ($plan.Self -eq 'myserver') "got $($plan.Self)"
    Check 'hub parsed' ($plan.Hub -eq 'hub-box') "got $($plan.Hub)"
    Check 'relay-endpoint parsed' ($plan.RelayEndpoint -eq 'tcp:127.0.0.1:18743') "got $($plan.RelayEndpoint)"
    Check 'two dials captured, in order' `
        ((($plan.Dials | ForEach-Object { $_.Host }) -join ',') -eq 'hub-box,otherbox') `
        "got $(($plan.Dials | ForEach-Object { $_.Host }) -join ',')"
    Check 'otherbox dial endpoint carried through' `
        (($plan.Dials | Where-Object { $_.Host -eq 'otherbox' }).Endpoint -eq 'tcp:127.0.0.1:18744') `
        'endpoint mismatch'

    Write-Host "`n=== 2. an endpoint containing a space (Windows pipe path, verbatim username) ===" -ForegroundColor Cyan
    $spaceSotd = New-FakeSotd 'space' @(
        'self myserver',
        'hub myserver',
        'relay-endpoint pipe:\\.\pipe\sot-My User-sot',
        'dial myserver pipe:\\.\pipe\sot-My User-sot'
    )
    $spacePlan = Get-SotTopologyPlan -SotdPath $spaceSotd -SelfHost myserver
    Check 'relay-endpoint keeps its embedded space intact' `
        ($spacePlan.RelayEndpoint -eq 'pipe:\\.\pipe\sot-My User-sot') `
        "got [$($spacePlan.RelayEndpoint)]"
    Check 'dial endpoint keeps its embedded space intact (host not swallowed into it)' `
        (($spacePlan.Dials.Count -eq 1) -and
         ($spacePlan.Dials[0].Host -eq 'myserver') -and
         ($spacePlan.Dials[0].Endpoint -eq 'pipe:\\.\pipe\sot-My User-sot')) `
        "got host=[$($spacePlan.Dials[0].Host)] endpoint=[$($spacePlan.Dials[0].Endpoint)]"

    Write-Host "`n=== 3. an unknown first word is ignored, not an error ===" -ForegroundColor Cyan
    $futureSotd = New-FakeSotd 'future' @(
        'self myserver',
        'hub hub-box',
        'a-future-fact something new here',
        'dial hub-box tcp:127.0.0.1:18743'
    )
    $futurePlan = Get-SotTopologyPlan -SotdPath $futureSotd -SelfHost myserver
    Check 'no error from the unrecognised line' (-not $futurePlan.Error) "got: $($futurePlan.Error)"
    Check 'self/hub/dial still parsed around it' `
        (($futurePlan.Self -eq 'myserver') -and ($futurePlan.Hub -eq 'hub-box') -and ($futurePlan.Dials.Count -eq 1)) `
        'a field was lost'

    Write-Host "`n=== 4. no sotd binary at all ===" -ForegroundColor Cyan
    $missingPlan = Get-SotTopologyPlan -SotdPath (Join-Path $root 'does-not-exist.exe')
    Check 'missing binary yields an empty, errored plan (not a throw)' `
        ($missingPlan.Error -and $missingPlan.Dials.Count -eq 0) `
        "got error=[$($missingPlan.Error)]"

    Write-Host "`n=== 5. Invoke-SotTopologySync: the one side-effecting call ===" -ForegroundColor Cyan
    # A stub that records its own argv and answers with a chosen exit code,
    # so this asserts the exact command line the launcher hands sotd without
    # a real binary, ssh or network -- same hermetic rule as the sections above.
    function New-FakeSyncSotd([string]$name, [string]$argLog, [int]$code, [string]$say) {
        $path = Join-Path $root "$name.cmd"
        $body = "@echo off`r`n" +
                "echo %* > `"$argLog`"`r`n" +
                "echo $say`r`n" +
                "exit /b $code`r`n"
        Set-Content -LiteralPath $path -Value $body -Encoding ascii
        return $path
    }

    $okLog = Join-Path $root 'sync-ok-args.txt'
    $okSotd = New-FakeSyncSotd 'sync-ok' $okLog 0 'synced'
    $okSync = Invoke-SotTopologySync -SotdPath $okSotd -Hub 'hub-box'
    $okArgs = (Get-Content -LiteralPath $okLog -Raw).Trim()
    Check 'a zero exit reports Ok' ($okSync.Ok) "got Ok=$($okSync.Ok) output=[$($okSync.Output)]"
    Check 'sotd is asked for exactly `topology sync --hub <alias>`' `
        ($okArgs -eq 'topology sync --hub hub-box') "got [$okArgs]"
    Check 'the command output is carried back to the caller' `
        ($okSync.Output -match 'synced') "got [$($okSync.Output)]"

    $failLog = Join-Path $root 'sync-fail-args.txt'
    $failSotd = New-FakeSyncSotd 'sync-fail' $failLog 1 'hub unreachable'
    $failSync = Invoke-SotTopologySync -SotdPath $failSotd -Hub 'hub-box'
    Check 'a non-zero exit is a reported failure, never a throw' `
        ((-not $failSync.Ok) -and ($failSync.Output -match 'hub unreachable')) `
        "got Ok=$($failSync.Ok) output=[$($failSync.Output)]"

    # An empty -Hub (no env override) still runs the sync -- plain `topology
    # sync`, no --hub -- so sotd derives the hub from the LOCAL copy itself.
    # This is the fix: sync must not depend on a plan having already
    # succeeded to learn a hub (that's exactly what a stale/unlisted-self
    # file cannot provide).
    $noHubLog = Join-Path $root 'sync-nohub-args.txt'
    $noHubSotd = New-FakeSyncSotd 'sync-nohub' $noHubLog 0 'synced from local hub'
    $noHubSync = Invoke-SotTopologySync -SotdPath $noHubSotd -Hub ''
    $noHubArgs = (Get-Content -LiteralPath $noHubLog -Raw).Trim()
    Check 'no env hub: still runs, with no --hub (sotd reads the local copy)' `
        ($noHubSync.Ok -and ($noHubArgs -eq 'topology sync')) "got Ok=$($noHubSync.Ok) args=[$noHubArgs]"

    Write-Host "`n=== 6. the server a pair's window was installed with goes to the plan as it goes to the sync ===" -ForegroundColor Cyan
    $planLog = Join-Path $root 'plan-args.txt'
    $planSotd = New-FakeSyncSotd 'plan-args' $planLog 0 'self mylaptop'
    foreach ($row in @(@('', 'topology plan'), @('srv', 'topology plan --hub srv'))) {
        $null = Get-SotTopologyPlan -SotdPath $planSotd -Hub $row[0]
        $planArgs = (Get-Content -LiteralPath $planLog -Raw).Trim()
        Check "server '$($row[0])': sotd is asked for exactly ``$($row[1])``" ($planArgs -eq $row[1]) "got [$planArgs]"
    }

    Write-Host "`n=== 7. a start of the launcher reads the topology once, after the freshness pass ===" -ForegroundColor Cyan
    # Read from launch-sot.ps1 as a syntax tree, the supervisor loop's converge pass apart: a read is one sync, an ssh
    # login each, and one before the pass would miss the sotd a first build makes.
    $launch7 = [System.Management.Automation.Language.Parser]::ParseFile((Join-Path $repo 'scripts\launch-sot.ps1'), [ref]$null, [ref]$null)
    function Find-StartCalls7([string]$cmdName) {
        $found7 = @()
        foreach ($call7 in $launch7.FindAll({ param($n) ($n -is [System.Management.Automation.Language.CommandAst]) -and ($n.GetCommandName() -eq $cmdName) }, $true)) {
            $up7 = $call7.Parent
            while ($up7 -and -not ($up7 -is [System.Management.Automation.Language.LoopStatementAst])) { $up7 = $up7.Parent }
            if (-not $up7) { $found7 += $call7 }
        }
        return ,$found7
    }
    $pass7 = Find-StartCalls7 'Invoke-FreshnessPass'
    $read7 = Find-StartCalls7 'Update-SotTopologyPlan'
    $sync7 = Find-StartCalls7 'Invoke-SotTopologySync'
    $dial7 = Find-StartCalls7 'Update-SotRemoteDial'
    Check '7: one freshness pass, one read, one sync in the read, one check of the server' `
        (($pass7.Count -eq 1) -and ($read7.Count -eq 1) -and ($sync7.Count -eq 1) -and ($dial7.Count -eq 1)) `
        "pass $($pass7.Count), read $($read7.Count), sync $($sync7.Count), server $($dial7.Count)"
    if (($pass7.Count -eq 1) -and ($read7.Count -eq 1) -and ($dial7.Count -eq 1)) {
        Check '7: the read follows the pass, and the check of the server the read' `
            (($pass7[0].Extent.StartOffset -lt $read7[0].Extent.StartOffset) -and ($read7[0].Extent.StartOffset -lt $dial7[0].Extent.StartOffset)) 'order is wrong'
    }

    $noBinSync = Invoke-SotTopologySync -SotdPath (Join-Path $root 'does-not-exist.exe') -Hub 'hub-box'
    Check 'no sotd binary: reported, not thrown' `
        ((-not $noBinSync.Ok) -and $noBinSync.Output) "got Ok=$($noBinSync.Ok)"
} finally {
    Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host "`n================ $pass passed, $fail failed ================" -ForegroundColor $(if ($fail) { 'Red' } else { 'Green' })
# Exit explicitly either way. Section 5 runs a stub that exits non-zero on
# purpose, which leaves $LASTEXITCODE at 1; a script that falls off the end
# hands that to its caller, and the CI runner then exits with it -- a red
# step that reports "0 failed".
if ($fail) { exit 1 }
exit 0
