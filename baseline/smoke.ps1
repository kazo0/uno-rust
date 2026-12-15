#Requires -Version 7
<#
.SYNOPSIS
  End-to-end check of baseline/run.ps1 on the chefs-untrimmed cell (no ILLink, so minutes).
  Restores baseline/results.json and removes chefs-untrimmed traces afterwards.

.EXAMPLE
  pwsh -NoProfile -File baseline/smoke.ps1
#>
$ErrorActionPreference = 'Stop'

$BaselineDir = $PSScriptRoot
$RepoRoot = Split-Path $BaselineDir -Parent
$RunPs1 = Join-Path $BaselineDir 'run.ps1'
$ResultsPath = Join-Path $BaselineDir 'results.json'
$TracesDir = Join-Path $BaselineDir 'traces'
$Work = Join-Path $BaselineDir '.work'
$OutRoot = Join-Path $Work 'out'
$Backup = Join-Path $Work 'smoke-results.json.bak'
$Sha = 'd3591606dae2e5f4892ab4872a8dd94c2fc9e211'
$Cell = 'chefs-untrimmed'
$SizeStamp = Join-Path $OutRoot "$Cell.stamp.json"
$TracedStamp = Join-Path $OutRoot "$Cell-traced.stamp.json"

function Get-DataStatus { & git -C $RepoRoot status --porcelain -- baseline/results.json baseline/traces }
function Get-CellTraces { @(Get-ChildItem $TracesDir -File -Filter "$Cell-*" -ErrorAction SilentlyContinue) }
function Assert { param([bool]$Condition, [string]$Message) if (-not $Condition) { throw "ASSERT FAILED: $Message" } }

function Invoke-Run {
    param([string[]]$Extra)
    & pwsh -NoProfile -File $RunPs1 -App chefs -Config untrimmed -Sha $Sha @Extra | Out-Host
    return $LASTEXITCODE
}

function Get-Cell {
    $all = Get-Content $ResultsPath -Raw | ConvertFrom-Json -AsHashtable -DateKind String
    Assert $all.Contains($Cell) "results.json has no $Cell cell"
    return $all[$Cell]
}

if (Get-DataStatus) {
    Write-Host 'smoke.ps1: baseline/results.json or baseline/traces has uncommitted changes; refusing to start.'
    exit 2
}
if ((Get-CellTraces).Count) {
    Write-Host "smoke.ps1: baseline/traces/$Cell-* exists; refusing to start."
    exit 2
}

New-Item -ItemType Directory -Force -Path $Work | Out-Null
Copy-Item $ResultsPath $Backup -Force
# Start from no publish so every case below exercises the same path on any machine.
Get-ChildItem $OutRoot -ErrorAction SilentlyContinue | Where-Object { $_.Name -like "$Cell*" } |
    Remove-Item -Recurse -Force

$failed = $false
try {
    # 3 s, not 15 s: with a warm NuGet cache the untrimmed Chefs publish completes in ~12 s.
    Write-Host '== Case A: publish capped by a 3 s timeout'
    $code = Invoke-Run @('-Runs', '1', '-PublishTimeoutMinutes', '0.05', '-SampleSeconds', '1')
    Assert ($code -ne 0) 'case A exit non-zero'
    $c = Get-Cell
    Assert ($c['status'] -eq 'not_completed') "case A status '$($c['status'])'"
    Assert ($c['failure']['reason'] -eq 'timeout') "case A failure.reason '$($c['failure']['reason'])'"
    Assert (@($c['failure']['samples']).Count -ge 1) 'case A at least one sample'
    Start-Sleep -Seconds 10
    $workPath = Join-Path $Work 'chefs'
    $publishPid = [int]$c['failure']['publish_pid']
    $survivors = @(Get-CimInstance Win32_Process | Where-Object {
            ($_.CommandLine -and $_.CommandLine.Contains($workPath, [StringComparison]::OrdinalIgnoreCase)) -or
            ($_.ParentProcessId -eq $publishPid)
        })
    Assert ($survivors.Count -eq 0) "case A surviving processes: $(($survivors | ForEach-Object { "$($_.ProcessId) $($_.Name)" }) -join ', ')"
    Write-Host 'Case A PASS'

    Write-Host '== Case B: first publish, 1 run'
    $code = Invoke-Run @('-Runs', '1')
    Assert ($code -eq 0) "case B exit $code"
    $c = Get-Cell
    Assert ($c['status'] -eq 'measured') "case B status '$($c['status'])'"
    Assert (-not $c.Contains('failure')) 'case B cell has no failure key'
    Assert (@($c['previous_attempts']).Count -eq 1 -and @($c['previous_attempts'])[0]['reason'] -eq 'timeout') 'case B previous_attempts holds the case A timeout'
    Assert ($c['publish_stats']['size']['wall_s'] -gt 0) 'case B publish_stats.size.wall_s > 0'
    Assert ($c['publish_bytes'] -gt 0) 'case B publish_bytes > 0'
    Assert (@($c['runs']).Count -eq 1) "case B expected 1 run, got $(@($c['runs']).Count)"
    Assert (@($c['runs'])[0]['app_sha'] -eq $Sha) 'case B run app_sha equals the pin'
    Assert ([bool]@($c['runs'])[0]['dotnet_sdk']) 'case B run dotnet_sdk non-empty'
    Assert (Test-Path (Join-Path $TracesDir "$Cell-1.nettrace")) 'case B trace 1 present'
    Assert ((Test-Path $SizeStamp) -and (Test-Path $TracedStamp)) 'case B both stamps present'
    $sizeTime = (Get-Item $SizeStamp).LastWriteTimeUtc
    $tracedTime = (Get-Item $TracedStamp).LastWriteTimeUtc
    Write-Host 'Case B PASS'

    Write-Host '== Case C: reuse publish, append to 2 runs'
    $code = Invoke-Run @('-Runs', '2')
    Assert ($code -eq 0) "case C exit $code"
    $c = Get-Cell
    Assert (@($c['runs']).Count -eq 2) "case C expected 2 runs, got $(@($c['runs']).Count)"
    Assert ((Get-Item $SizeStamp).LastWriteTimeUtc -eq $sizeTime) 'case C size stamp unchanged (no republish)'
    Assert ((Get-Item $TracedStamp).LastWriteTimeUtc -eq $tracedTime) 'case C traced stamp unchanged (no republish)'
    Write-Host 'Case C PASS'

    Write-Host '== Case D: -Force resets the cell'
    $code = Invoke-Run @('-Force', '-Runs', '1')
    Assert ($code -eq 0) "case D exit $code"
    $c = Get-Cell
    Assert (@($c['runs']).Count -eq 1) "case D expected 1 run, got $(@($c['runs']).Count)"
    Assert (-not (Test-Path (Join-Path $TracesDir "$Cell-2.nettrace"))) 'case D trace 2 removed'
    Write-Host 'Case D PASS'
}
catch {
    $failed = $true
    Write-Host $_
}
finally {
    Copy-Item $Backup $ResultsPath -Force
    Get-CellTraces | Remove-Item -Force
}

if (Get-DataStatus) {
    Write-Host 'smoke.ps1: baseline data not clean after restore:'
    Get-DataStatus | Out-Host
    exit 1
}
if ($failed) { exit 1 }
Write-Host 'SMOKE PASS'
